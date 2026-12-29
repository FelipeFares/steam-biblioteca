//! HowLongToBeat lookups. HowLongToBeat has no official API: this follows what its own site does
//! (the same flow as the community library `howlongtobeatpy`): find the search endpoint in the
//! site's scripts, get a short-lived token from `<endpoint>/init`, then POST the search.
//! Be gentle: one request at a time with pauses; too many requests get HTTP 429.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BASE: &str = "https://howlongtobeat.com/";
const USER_AGENT: &str = concat!(
    "estante-steam/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/FelipeFares/steam-biblioteca)"
);
/// Below this the names are too different: better no time than a wrong one.
pub const MIN_SIM: f64 = 0.62;

/// One cached result (hltb.json).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Entry {
    pub hltb_id: Option<i64>,
    pub hltb_name: Option<String>,
    pub sim: Option<f64>,
    pub main: Option<f64>,
    pub plus: Option<f64>,
    pub full: Option<f64>,
    pub mp: Option<f64>,
    pub co: Option<f64>,
    /// the site has it as a multiplayer game: its times are not how long it takes to finish
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<bool>,
}

#[derive(Debug)]
pub enum SearchError {
    /// HowLongToBeat asked us to slow down, or the token expired: wait and retry.
    Retry(String),
    /// Refused with a token that had been working: it probably expired, and a new one may be enough.
    Stale(String),
    Fatal(String),
}

struct Token {
    token: String,
    key: Option<String>,
    val: Option<String>,
    at: Instant,
}

pub struct Client {
    http: reqwest::Client,
    search_url: Option<String>,
    token: Option<Token>,
}

impl Client {
    pub fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .cookie_store(true)
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Client { http, search_url: None, token: None })
    }

    /// The search endpoint, read from the site's JavaScript (it moves now and then).
    async fn search_url(&mut self) -> String {
        if let Some(u) = &self.search_url {
            return u.clone();
        }
        let mut found = None;
        if let Ok(r) = self.http.get(BASE).header("Referer", BASE).send().await {
            if let Ok(html) = r.text().await {
                let src = Regex::new(r#"<script[^>]+src="([^"]*/_next/static/chunks/[^"]+)""#).unwrap();
                let post = Regex::new(
                    r#"(?is)fetch\s*\(\s*["']/api/([a-zA-Z0-9_/]+)[^"']*["']\s*,\s*\{[^}]*method:\s*["']POST["'][^}]*\}"#,
                )
                .unwrap();
                for c in src.captures_iter(&html) {
                    let u = c[1].to_string();
                    let url = if u.starts_with("http") { u } else { format!("{}{}", BASE.trim_end_matches('/'), u) };
                    let Ok(r) = self.http.get(&url).header("Referer", BASE).send().await else { continue };
                    let Ok(js) = r.text().await else { continue };
                    if let Some(m) = post.captures(&js) {
                        found = Some(format!("api/{}", m[1].trim_end_matches('/')));
                        break;
                    }
                }
            }
        }
        let u = found.unwrap_or_else(|| "api/s".to_string());
        self.search_url = Some(u.clone());
        u
    }

    async fn token(&mut self) -> Result<(String, Option<String>, Option<String>), SearchError> {
        if let Some(t) = &self.token {
            if t.at.elapsed() < Duration::from_secs(240) {
                return Ok((t.token.clone(), t.key.clone(), t.val.clone()));
            }
        }
        let url = format!("{BASE}{}/init", self.search_url().await);
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
        let r = self
            .http
            .get(&url)
            .query(&[("t", ms.to_string())])
            .header("Referer", BASE)
            .send()
            .await
            .map_err(|e| SearchError::Retry(e.to_string()))?;
        if !r.status().is_success() {
            return Err(SearchError::Retry(format!("token: HTTP {}", r.status())));
        }
        let j: Value = r.json().await.map_err(|e| SearchError::Retry(e.to_string()))?;
        let mut t = Token { token: j["token"].as_str().unwrap_or_default().to_string(), key: None, val: None, at: Instant::now() };
        if let Some(o) = j.as_object() {
            for (k, v) in o {
                let s = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                let l = k.to_lowercase();
                if l.contains("key") {
                    t.key = Some(s);
                } else if l.contains("val") {
                    t.val = Some(s);
                }
            }
        }
        let out = (t.token.clone(), t.key.clone(), t.val.clone());
        self.token = Some(t);
        Ok(out)
    }

    /// Raw search results (the "data" array of HowLongToBeat's answer).
    pub async fn search(&mut self, name: &str) -> Result<Vec<Value>, SearchError> {
        let (token, key, val) = self.token().await?;
        let mut payload = json!({
            "searchType": "games",
            "searchTerms": name.split_whitespace().collect::<Vec<_>>(),
            "searchPage": 1,
            "size": 20,
            "searchOptions": {
                "games": {
                    "userId": 0, "platform": "", "sortCategory": "popular", "rangeCategory": "main",
                    "rangeTime": {"min": 0, "max": 0},
                    "gameplay": {"perspective": "", "flow": "", "genre": "", "difficulty": ""},
                    "rangeYear": {"max": "", "min": ""},
                    "modifier": ""
                },
                "users": {"sortCategory": "postcount"},
                "lists": {"sortCategory": "follows"},
                "filter": "", "sort": 0, "randomizer": 0
            },
            "useCache": true
        });
        if let (Some(k), Some(v)) = (&key, &val) {
            payload[k] = json!(v);
        }
        let url = format!("{BASE}{}", self.search_url().await);
        let mut req = self
            .http
            .post(&url)
            .header("Referer", BASE)
            .header("Origin", BASE)
            .header("x-auth-token", token);
        if let (Some(k), Some(v)) = (key, val) {
            req = req.header("x-hp-key", k).header("x-hp-val", v);
        }
        let r = req.json(&payload).send().await.map_err(|e| SearchError::Retry(e.to_string()))?;
        if !r.status().is_success() {
            // measured from when the token was made
            let used = self.token.take().is_some_and(|t| t.at.elapsed() > Duration::from_secs(30));
            if used && matches!(r.status().as_u16(), 401 | 403) {
                return Err(SearchError::Stale(format!("HTTP {}", r.status())));
            }
            if r.status().as_u16() == 404 {
                self.search_url = None; // the endpoint moved: look for it again
            }
            return Err(SearchError::Retry(format!("HTTP {}", r.status())));
        }
        let j: Value = r.json().await.map_err(|e| SearchError::Fatal(e.to_string()))?;
        Ok(j["data"].as_array().cloned().unwrap_or_default())
    }
}

/// Edition words dropped before searching ("Game of the Year Edition", "Remastered"...).
pub fn clean(n: &str) -> String {
    let n: String = n.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    static EDITION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)\s*[-:–—]?\s*\(?(game of the year|goty|definitive|complete|enhanced|remastered|director['’]?s cut|anniversary|deluxe|ultimate|gold|special|collector'?s|legendary|premium|standard)( edition)?\)?\s*$",
        )
        .unwrap()
    });
    EDITION.replace(&n, "").trim().to_string()
}

/// The name without its notes in brackets: "(2007)", "(RU)", "[Master Collection]". What the name
/// starts with is no note, nor is a part of a word: "[PROTOTYPE] 2", "(Dis)assemble".
fn without_notes(name: &str) -> String {
    static NOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\S)(?:\s*[(\[][^)\]]*[)\]]\B)+").unwrap());
    NOTES.replace_all(name.trim(), "$1").to_string()
}

/// The name without what Steam adds to it and HowLongToBeat doesn't have: notes in brackets,
/// editions, remasters, expansions ("+ ..."), loose dashes and curly quotes.
fn short(name: &str) -> String {
    static CUTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r"\s\+\s+[^\d\s].*$", // "+ Re Mind"; "Pro Skater 3 + 4" stays
            r"(?i)[\s:,–—-]+(?:(?:steam|maximum)\s+edition|gold\s+pack)$",
            r"(?i)[\s:,–—-]+(?:(?:4k|full|hd|&)\s+)*remaster(?:ed)?$",
        ]
        .map(|r| Regex::new(r).unwrap())
        .into()
    });
    // what is left of "- The Definitive Edition" and "- Steam Special Edition" without the known words
    static LEFT_OVER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:[:,]|\s[–—-])\s*(?:the|steam)?$").unwrap());
    // an edition with a name of its own: ": Reloaded Edition", "— The Pristine Cut"
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(.+)(?:[:,]|\s[–—-])\s*(?:(?:[^:,]*\s)?edition|the\s[^:,]*\scut)$|^(.+)\sedition$").unwrap()
    });
    static LOOSE_DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)[–—-]+|[–—-]+(?:\s|$)").unwrap());

    let mut n = without_notes(&name.replace(['’', '‘'], "'"));
    for cut in CUTS.iter() {
        n = cut.replace_all(&n, "").trim().to_string();
    }
    n = LEFT_OVER.replace(&clean(&n), "").to_string();
    n = NAMED.replace(&n, "$1$2").to_string();
    LOOSE_DASH.replace_all(&n, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drops the empty ones and the repeated ones.
fn distinct(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out = vec![];
    for n in names {
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// What to search for, in order: the name as typed, then without edition words and symbols, then
/// without anything that Steam adds to it. Each one is for when the ones before found nothing.
pub fn queries(name: &str) -> Vec<String> {
    distinct([name.trim().to_string(), clean(name), short(name)])
}

/// The same for the games of the library, which are many: skips the name as Steam writes it.
pub fn library_queries(name: &str) -> Vec<String> {
    let q = distinct([clean(name), short(name)]);
    if q.is_empty() {
        return queries(name); // a game called just "Ultimate"
    }
    q
}

/// Only the letters and digits, to compare names.
fn plain(n: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());
    OTHER.replace_all(&n.to_lowercase(), " ").trim().to_string()
}

fn norm(n: &str) -> String {
    plain(&clean(n))
}

/// The numbers in a name, which tell the games of a series apart: "2" and "II" are the same one.
fn numbers(n: &str) -> Vec<String> {
    const ROMAN: [&str; 19] = [
        "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv", "xvi", "xvii", "xviii", "xix", "xx",
    ];
    norm(n)
        .split(' ')
        .filter_map(|w| match ROMAN.iter().position(|r| *r == w) {
            Some(i) => Some((i + 2).to_string()),
            None => w.bytes().all(|b| b.is_ascii_digit()).then(|| w.to_string()).filter(|w| !w.is_empty()),
        })
        .collect()
}

/// Ratcliff/Obershelp similarity, like Python's difflib.SequenceMatcher.ratio().
fn ratio(a: &[char], b: &[char]) -> f64 {
    fn matched(a: &[char], b: &[char]) -> usize {
        if a.is_empty() || b.is_empty() {
            return 0;
        }
        // longest common substring
        let (mut best, mut ai, mut bi) = (0, 0, 0);
        let mut prev = vec![0usize; b.len() + 1];
        for i in 1..=a.len() {
            let mut cur = vec![0usize; b.len() + 1];
            for j in 1..=b.len() {
                if a[i - 1] == b[j - 1] {
                    cur[j] = prev[j - 1] + 1;
                    if cur[j] > best {
                        best = cur[j];
                        ai = i - best;
                        bi = j - best;
                    }
                }
            }
            prev = cur;
        }
        if best == 0 {
            return 0;
        }
        best + matched(&a[..ai], &b[..bi]) + matched(&a[ai + best..], &b[bi + best..])
    }
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    2.0 * matched(a, b) as f64 / total as f64
}

/// Case- and punctuation-insensitive similarity; a full prefix match (subtitle added) counts as close.
pub fn sim(a: &str, b: &str) -> f64 {
    let (a, b) = (norm(a), norm(b));
    let mut s = ratio(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>());
    if !a.is_empty() && (b.starts_with(&format!("{a} ")) || a.starts_with(&format!("{b} "))) {
        s = s.max(0.8);
    }
    s
}

fn hours(r: &Value, k: &str) -> Option<f64> {
    r[k].as_f64().map(|x| (x / 360.0).round() / 10.0).filter(|x| *x > 0.0)
}

/// A search result for the user to choose from.
#[derive(Debug, Serialize)]
pub struct Found {
    pub nome: String,
    pub ano: Option<i64>,
    pub dlc: bool,
    pub h: Option<f64>,
    pub hp: Option<f64>,
    pub hf: Option<f64>,
}

/// Not a DLC nor a mod. The games that are mostly multiplayer have a type of their own.
fn is_game(r: &Value) -> bool {
    matches!(r["game_type"].as_str().unwrap_or("game"), "game" | "multi")
}

pub fn found(results: &[Value]) -> Vec<Found> {
    results
        .iter()
        .filter_map(|r| {
            Some(Found {
                nome: r["game_name"].as_str()?.to_string(),
                ano: r["release_world"].as_i64().filter(|y| *y > 0),
                dlc: !is_game(r),
                h: hours(r, "comp_main"),
                hp: hours(r, "comp_plus"),
                hf: hours(r, "comp_100"),
            })
        })
        .collect()
}

/// The year that Steam wrote in the name: "Resident Evil 4 (2005)", "(Classic, 2005)".
fn year_in(name: &str) -> Option<i32> {
    static YEAR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[(\[][^)\]]*\b((?:19|20)\d\d)\b[^)\]]*[)\]]").unwrap());
    YEAR.captures(name)?[1].parse().ok()
}

/// The part of a name to compare. In a name that is not in our alphabet, the note may be all there is.
fn compared(name: &str) -> String {
    let n = without_notes(name);
    if plain(&n).is_empty() {
        return name.to_string();
    }
    n
}

/// How much this result looks like the game, to choose among the results.
fn score(r: &Value, name: &str, year: Option<i32>) -> f64 {
    let rn = compared(r["game_name"].as_str().unwrap_or_default());
    let mut s = sim(name, &rn);
    let yr = r["release_world"].as_i64().or_else(|| r["release_world"].as_str().and_then(|x| x.parse().ok()));
    if numbers(name) != numbers(&rn) {
        s -= 0.2; // another game of the series, however close its name and its year are
    } else if let (Some(y), Some(ry)) = (year, yr) {
        if (ry - y as i64).abs() <= 1 {
            s += 0.15;
        }
    }
    // `sim` doesn't see edition words, so they decide between names that are otherwise the same
    if plain(&rn) == plain(name) {
        s += 0.05;
    } else if plain(&rn) != norm(&rn) {
        s -= 0.1; // an edition that is not the one in the name
    }
    s
}

/// Picks the result that is this game, or None when no result is close enough. A year in the name
/// wins over `year`: Steam's own is the one of the PC version, which can be much later.
pub fn pick(results: &[Value], name: &str, year: Option<i32>) -> Option<Entry> {
    let year = year_in(name).or(year);
    let name = &compared(name);
    let mut best: Option<(f64, &Value)> = None;
    for r in results.iter().filter(|r| is_game(r)) {
        let s = score(r, name, year);
        if best.map_or(true, |(b, _)| s > b) {
            best = Some((s, r));
        }
    }
    let (_, r) = best?;
    let rn = r["game_name"].as_str().unwrap_or_default();
    let base = sim(name, &compared(rn));
    if base < MIN_SIM {
        return None;
    }
    let h = |k: &str| hours(r, k);
    Some(Entry {
        hltb_id: r["game_id"].as_i64(),
        hltb_name: Some(rn.to_string()),
        sim: Some((base * 100.0).round() / 100.0),
        main: h("comp_main"),
        plus: h("comp_plus"),
        full: h("comp_100"),
        mp: h("invested_mp"),
        co: h("invested_co"),
        multi: r["game_type"] == "multi",
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_matches_python() {
        assert!((sim("FINAL FANTASY XIII", "Final Fantasy XIII") - 1.0).abs() < 1e-9);
        assert!((sim("Wantless", "Wantless: Solace at World's End") - 0.8).abs() < 1e-9);
        let s = sim("FINAL FANTASY XIII", "Lightning Returns: Final Fantasy XIII");
        assert!((s - 0.67).abs() < 0.01, "{s}");
        assert_eq!(clean("Portal 2 - Game of the Year Edition"), "Portal 2");
    }

    /// Talks to the real site. Run with: cargo test live_search -- --ignored
    #[test]
    #[ignore]
    fn live_search() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let mut c = Client::new().unwrap();
            let rs = c.search("Hollow Knight").await.map_err(|e| format!("{e:?}")).unwrap();
            let e = pick(&rs, "Hollow Knight", Some(2017)).expect("Hollow Knight");
            assert_eq!(e.hltb_name.as_deref(), Some("Hollow Knight"));
            assert!(e.main.unwrap() > 20.0, "{e:?}");
            tokio::time::sleep(Duration::from_millis(800)).await;
            let rs = c.search("Celeste").await.map_err(|e| format!("{e:?}")).unwrap();
            assert!(pick(&rs, "Celeste", Some(2018)).is_some());
        });
    }

    #[test]
    fn lists_results_to_choose_from() {
        let r = found(&[
            json!({"game_name": "Ys I", "release_world": 1987, "comp_main": 21600, "comp_plus": 0, "comp_100": 10}),
            json!({"game_name": "Extra", "game_type": "dlc"}),
        ]);
        assert_eq!((r[0].nome.as_str(), r[0].ano, r[0].dlc), ("Ys I", Some(1987), false));
        assert_eq!((r[0].h, r[0].hp, r[0].hf), (Some(6.0), None, None));
        assert!(r[1].dlc && r[1].h.is_none());
    }

    #[test]
    fn retries_without_edition_words() {
        assert_eq!(queries(" Portal 2 "), ["Portal 2"]);
        assert_eq!(queries("Risen™ - Gold Edition"), ["Risen™ - Gold Edition", "Risen"]);
        assert_eq!(queries("Gold Edition"), ["Gold Edition"]);
        assert_eq!(queries("Risen — Remastered"), ["Risen — Remastered", "Risen"]);
        assert_eq!(queries("Risen — Director’s Cut"), ["Risen — Director’s Cut", "Risen"]);
    }

    /// The last thing searched for: the name without what Steam adds to it.
    fn last(name: &str) -> String {
        queries(name).pop().unwrap()
    }

    #[test]
    fn retries_without_what_steam_adds_to_the_name() {
        for (name, short) in [
            ("Mass Effect (2007)", "Mass Effect"),
            ("Mass Effect 2 (2010) Edition", "Mass Effect 2"),
            ("Star Wars: Battlefront 2 (Classic, 2005)", "Star Wars: Battlefront 2"),
            ("Tomb Raider (VI): The Angel of Darkness (2003)", "Tomb Raider: The Angel of Darkness"),
            ("Medal of Honor(TM) Single Player", "Medal of Honor Single Player"),
            ("NINJA GAIDEN 3: Razor's Edge [NINJA GAIDEN: Master Collection]", "NINJA GAIDEN 3: Razor's Edge"),
            ("KINGDOM HEARTS III + Re Mind (DLC)", "KINGDOM HEARTS III"),
            ("Dying Light 2: Reloaded Edition", "Dying Light 2"),
            ("Tropico 3 - Steam Special Edition", "Tropico 3"),
            ("Marvel's Avengers - The Definitive Edition", "Marvel's Avengers"),
            ("Braid, Anniversary Edition", "Braid"),
            ("PICO PARK:Classic Edition", "PICO PARK"),
            ("Slay the Princess — The Pristine Cut", "Slay the Princess"),
            ("DARK SOULS™: Prepare To Die Edition", "DARK SOULS"),
            ("Crysis 2 Maximum Edition", "Crysis 2"),
            ("THE KING OF FIGHTERS XIV STEAM EDITION", "THE KING OF FIGHTERS XIV"),
            ("STAR WARS Empire at War: Gold Pack", "STAR WARS Empire at War"),
            ("Onimusha: Warlords HD Remaster", "Onimusha: Warlords"),
            ("STAR OCEAN - THE LAST HOPE - 4K & Full HD Remaster", "STAR OCEAN THE LAST HOPE"),
        ] {
            assert_eq!(last(name), short, "{name}");
        }
    }

    /// Cutting more than the addition would find another game of the series.
    #[test]
    fn keeps_what_belongs_to_the_game() {
        assert_eq!(last("Divinity: Original Sin Enhanced Edition"), "Divinity: Original Sin");
        assert_eq!(last("Hollow Knight: Silksong Deluxe Edition"), "Hollow Knight: Silksong");
        assert_eq!(last("Captain Tsubasa - Rise of New Champions Ultimate Edition"), "Captain Tsubasa Rise of New Champions");
        assert_eq!(last("Tony Hawk's Pro Skater 3 + 4"), "Tony Hawk's Pro Skater 3 + 4");
    }

    #[test]
    fn the_library_starts_from_the_name_without_edition_words() {
        assert_eq!(library_queries("Risen™ - Gold Edition"), ["Risen"]);
        assert_eq!(library_queries("Tropico 3 - Steam Special Edition"), ["Tropico 3 - Steam", "Tropico 3"]);
        assert_eq!(library_queries("Portal 2"), ["Portal 2"]);
        assert_eq!(library_queries("Gold Edition"), ["Gold Edition"]); // nothing would be left of it
    }

    #[test]
    fn retries_without_loose_dashes_and_curly_quotes() {
        assert_eq!(last("Brothers - A Tale of Two Sons"), "Brothers A Tale of Two Sons");
        assert_eq!(last("Milky Way Prince – The Vampire Star"), "Milky Way Prince The Vampire Star");
        assert_eq!(last("KINGDOM HEARTS -HD 1.5+2.5 ReMIX-"), "KINGDOM HEARTS HD 1.5+2.5 ReMIX");
        assert_eq!(last("Marvel’s Spider-Man Remastered"), "Marvel's Spider-Man");
    }

    #[test]
    fn searches_a_plain_name_only_once() {
        for name in ["Portal 2", "Hector: Ep 1", "(Dis)assemble", "Mount & Blade", "Cut Smash Wrap", "Spider-Man", "[PROTOTYPE] 2"] {
            assert_eq!(queries(name), [name]);
        }
    }

    #[test]
    fn the_year_in_the_name_tells_two_games_apart() {
        let rs = [
            json!({"game_id": 1, "game_name": "Resident Evil 4", "comp_main": 58320, "release_world": 2023}),
            json!({"game_id": 2, "game_name": "Resident Evil 4", "comp_main": 56160, "release_world": 2005}),
        ];
        // Steam's own year is the one of the PC version
        assert_eq!(pick(&rs, "Resident Evil 4 (2005)", Some(2014)).unwrap().hltb_id, Some(2));
        assert_eq!(pick(&rs, "Resident Evil 4", Some(2023)).unwrap().hltb_id, Some(1));
    }

    #[test]
    fn the_year_in_the_name_is_not_a_sequel_number() {
        let rs = [
            json!({"game_id": 1, "game_name": "Left 4 Dead 2", "comp_main": 28800, "release_world": 2009}),
            json!({"game_id": 2, "game_name": "Left 4 Dead", "comp_main": 21600, "release_world": 2008}),
        ];
        assert_eq!(pick(&rs, "Left 4 Dead (2008)", None).unwrap().hltb_id, Some(2));
    }

    /// The name of the one picked among these, given as (name, year).
    fn picked(name: &str, year: Option<i32>, results: &[(&str, i32)]) -> Option<String> {
        let rs: Vec<_> = results.iter().map(|(n, y)| json!({"game_name": n, "release_world": y})).collect();
        pick(&rs, name, year)?.hltb_name
    }

    #[test]
    fn a_note_in_the_name_is_not_a_sequel_number() {
        let all = [("Max Payne 3", 2012), ("Max Payne", 2001), ("Max Payne 2: The Fall of Max Payne", 2003)];
        assert_eq!(picked("Max Payne (RU)", None, &all).as_deref(), Some("Max Payne"));
        assert_eq!(picked("Max Payne 2 (RU)", None, &all[2..]).as_deref(), Some("Max Payne 2: The Fall of Max Payne"));
    }

    #[test]
    fn the_year_does_not_make_a_sequel_win() {
        let all = [("Marvel's Spider-Man 2", 2023), ("Marvel's Spider-Man", 2018), ("Marvel's Spider-Man Remastered", 2020)];
        let name = "Marvel’s Spider-Man Remastered";
        assert_eq!(picked(name, Some(2022), &all).as_deref(), Some("Marvel's Spider-Man Remastered"));
        assert_eq!(picked(name, Some(2022), &all[..2]).as_deref(), Some("Marvel's Spider-Man"));
        // the same number written in another way is not another game
        let all = [("Star Wars: Battlefront", 2004), ("Star Wars: Battlefront II", 2005), ("Star Wars: Battlefront II", 2017)];
        let rs: Vec<_> = all.iter().enumerate().map(|(i, (n, y))| json!({"game_id": i, "game_name": n, "release_world": y})).collect();
        assert_eq!(pick(&rs, "Star Wars: Battlefront 2 (Classic, 2005)", None).unwrap().hltb_id, Some(1));
    }

    #[test]
    fn an_edition_that_the_name_does_not_have_is_the_second_choice() {
        // what the site answers for "Age of Empires II"
        let all = [
            ("Age of Empires II: Definitive Edition", 2019),
            ("Age of Empires II: HD Edition", 2013),
            ("Age of Empires III: Definitive Edition", 2020),
            ("Age of Empires II: The Age of Kings", 1999),
            ("Age of Empires III", 2005),
        ];
        assert_eq!(picked("Age of Empires II (2013)", None, &all).as_deref(), Some("Age of Empires II: HD Edition"));
        assert_eq!(picked("Age of Empires II (2013)", None, &all[..1]).as_deref(), Some("Age of Empires II: Definitive Edition"));
    }

    #[test]
    fn another_number_is_another_game() {
        let all = [("Age of Empires III", 2005), ("Age of Empires II: The Age of Kings", 1999)];
        assert_eq!(picked("Age of Empires II", None, &all).as_deref(), Some("Age of Empires II: The Age of Kings"));
    }

    #[test]
    fn a_note_stays_when_it_is_all_that_can_be_compared() {
        assert_eq!(picked("古剑奇谭三(Gujian3)", Some(2018), &[("Gujian3", 2018)]).as_deref(), Some("Gujian3"));
    }

    #[test]
    fn the_site_may_write_the_year_in_the_name_too() {
        let all = [("Prey", 2017), ("Prey (2006)", 2006)];
        assert_eq!(picked("Prey (2006)", None, &all).as_deref(), Some("Prey (2006)"));
        assert_eq!(picked("Prey", Some(2017), &all).as_deref(), Some("Prey"));
    }

    #[test]
    fn a_multiplayer_game_is_a_game() {
        let rs = [
            json!({"game_id": 1, "game_name": "Helldivers 2", "game_type": "multi", "comp_main": 114120, "release_world": 2024}),
            json!({"game_id": 2, "game_name": "Helldivers 2", "game_type": "mod", "comp_main": 3600}),
        ];
        let e = pick(&rs, "HELLDIVERS 2", Some(2024)).unwrap();
        assert_eq!((e.main, e.multi), (Some(31.7), true));
        assert!(!pick(&[json!({"game_name": "Portal"})], "Portal", None).unwrap().multi);
        assert!(pick(&rs[1..], "HELLDIVERS 2", None).is_none());
        let f = found(&rs);
        assert_eq!((f[0].dlc, f[1].dlc), (false, true));
    }

    #[test]
    fn picks_game_not_dlc() {
        let rs = vec![
            json!({"game_id": 1, "game_name": "Hell Yeah! Wrath of the Dead Rabbit - Virtual Rabbit Missions DLC", "game_type": "dlc", "comp_main": 14400}),
            json!({"game_id": 2, "game_name": "Hell Yeah! Wrath of the Dead Rabbit", "game_type": "game", "comp_main": 27360, "release_world": 2012}),
        ];
        let e = pick(&rs, "Hell Yeah!", Some(2012)).unwrap();
        assert_eq!(e.hltb_id, Some(2));
        assert_eq!(e.main, Some(7.6));
    }
}
