//! ProtonDB: how well each game runs on Linux and on the Steam Deck, by the reports of who plays there.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::future::Future;
use std::time::Duration;

const USER_AGENT: &str = concat!("estante-steam/", env!("CARGO_PKG_VERSION"), " (+https://github.com/FelipeFares/steam-biblioteca)");
/// Between two games: the site is made by volunteers.
const GAP: Duration = Duration::from_secs(1);
/// A rating changes little: each one is asked for again after a month.
const FRESH: i64 = 30 * 24 * 3600;
/// Games in a row that fail before the search ends. The next one goes on from there.
const MAX_FAILED: usize = 3;
/// How many games go by between two moments of showing what came.
const BATCH: usize = 25;

/// One cached answer (proton.json).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    /// None: nobody reported on the game
    pub tier: Option<String>,
    /// when it was asked for (Unix)
    pub at: i64,
}

pub type Ratings = BTreeMap<u32, Rating>;

#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The site asked for a pause: stop now.
    Pause,
    Failed,
}

/// ProtonDB, or a made-up site in the tests.
pub trait Site {
    fn tier(&mut self, id: u32) -> impl Future<Output = Result<Option<String>, Refusal>> + Send;
}

pub struct Client(reqwest::Client);

impl Client {
    pub fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder().user_agent(USER_AGENT).timeout(Duration::from_secs(30)).build();
        http.map(Client).map_err(|e| e.to_string())
    }
}

impl Site for Client {
    async fn tier(&mut self, id: u32) -> Result<Option<String>, Refusal> {
        let url = format!("https://www.protondb.com/api/v1/reports/summaries/{id}.json");
        let r = self.0.get(url).send().await.map_err(|_| Refusal::Failed)?;
        let status = r.status().as_u16();
        read(status, &r.bytes().await.map_err(|_| Refusal::Failed)?)
    }
}

fn read(status: u16, body: &[u8]) -> Result<Option<String>, Refusal> {
    #[derive(Deserialize)]
    struct Summary {
        tier: String,
    }
    match status {
        200 => serde_json::from_slice::<Summary>(body).map(|s| Some(s.tier)).map_err(|_| Refusal::Failed),
        404 => Ok(None),
        403 | 429 => Err(Refusal::Pause),
        _ => Err(Refusal::Failed),
    }
}

/// The games to ask for: first the ones never asked, then the ones whose answer is old.
pub fn to_ask(ids: &[u32], known: &Ratings, now: i64) -> Vec<u32> {
    let new = ids.iter().filter(|id| !known.contains_key(id));
    // an answer from the future: the clock of the PC was wrong
    let old = ids.iter().filter(|id| known.get(id).is_some_and(|r| !(0..FRESH).contains(&(now - r.at))));
    new.chain(old).copied().collect()
}

/// Asks for each game. `save` gets everything known after each answer, so closing the app loses
/// nothing, and whether it is time to show it.
pub async fn update(
    site: &mut impl Site,
    todo: &[u32],
    known: &mut Ratings,
    now: i64,
    mut save: impl FnMut(&Ratings, bool) -> Result<(), String>,
) -> Result<(), String> {
    let mut failed = 0;
    for (n, id) in todo.iter().enumerate() {
        match site.tier(*id).await {
            Ok(tier) => {
                failed = 0;
                known.insert(*id, Rating { tier, at: now });
            }
            Err(Refusal::Pause) => break,
            Err(Refusal::Failed) => failed += 1,
        }
        if failed == MAX_FAILED {
            break;
        }
        if n + 1 < todo.len() {
            save(known, (n + 1) % BATCH == 0)?;
        }
        tokio::time::sleep(GAP).await;
    }
    save(known, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(fn(u32) -> Result<Option<String>, Refusal>, Vec<u32>);

    impl Site for Fake {
        async fn tier(&mut self, id: u32) -> Result<Option<String>, Refusal> {
            self.1.push(id);
            (self.0)(id)
        }
    }

    /// The games asked for, what is known at the end and how many times it was shown.
    fn run(answer: fn(u32) -> Result<Option<String>, Refusal>, todo: &[u32]) -> (Vec<u32>, Ratings, usize) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        let (mut site, mut known, mut saves) = (Fake(answer, vec![]), Ratings::new(), 0);
        rt.block_on(update(&mut site, todo, &mut known, 5, |_, show| {
            saves += usize::from(show);
            Ok(())
        }))
        .unwrap();
        (site.1, known, saves)
    }

    #[test]
    fn reads_what_the_site_answers() {
        let body = br#"{"bestReportedTier":"platinum","confidence":"strong","score":0.72,"tier":"gold","total":2093,"trendingTier":"platinum"}"#;
        assert_eq!(read(200, body), Ok(Some("gold".into())));
        assert_eq!(read(404, b"<!DOCTYPE html>"), Ok(None));
        assert_eq!(read(200, b"<!DOCTYPE html>"), Err(Refusal::Failed));
        assert_eq!(read(429, b""), Err(Refusal::Pause));
        assert_eq!(read(500, b""), Err(Refusal::Failed));
    }

    #[test]
    fn asks_for_the_new_ones_first_and_then_the_old_ones() {
        let at = |at| Rating { tier: None, at };
        let now = 100 * 24 * 3600;
        let known = Ratings::from([(1, at(0)), (2, at(now - 60)), (3, at(now + 3600))]);
        assert_eq!(to_ask(&[1, 2, 3, 4], &known, now), [4, 1, 3]);
    }

    #[test]
    fn a_game_nobody_reported_on_is_an_answer() {
        let (_, known, _) = run(|id| Ok((id == 1).then(|| "gold".into())), &[1, 2]);
        assert_eq!(known, Ratings::from([(1, Rating { tier: Some("gold".into()), at: 5 }), (2, Rating { tier: None, at: 5 })]));
    }

    #[test]
    fn stops_when_the_site_asks_or_is_down() {
        let all: Vec<u32> = (1..=60).collect();
        assert_eq!(run(|id| if id == 2 { Err(Refusal::Pause) } else { Ok(None) }, &all).0, [1, 2]);
        assert_eq!(run(|_| Err(Refusal::Failed), &all).0, [1, 2, 3]);
        // one failure among others doesn't end it, and is not taken as an answer
        let (asked, known, saves) = run(|id| if id % 2 == 0 { Err(Refusal::Failed) } else { Ok(None) }, &all);
        assert_eq!((asked.len(), known.len(), saves), (60, 30, 3));
    }
}
