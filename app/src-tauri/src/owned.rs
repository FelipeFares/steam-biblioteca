//! "Já tenho?": looks for pasted games in the library, by app id or, without one, by name.

use crate::{hltb::clean, steam::Outside};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// One pasted game. A name typed by hand, or copied from a page without links, has no id.
#[derive(Deserialize)]
pub struct Asked {
    pub id: Option<u32>,
    pub nome: String,
}

/// A game of the library, as saved in games.json.
#[derive(Deserialize)]
pub struct Owned {
    pub i: u32,
    pub n: String,
    #[serde(default)]
    pub y: Option<i32>,
}

/// What the app knows about a pasted game. `r` is one of:
/// - tem: it is in the library, the user's own or the family's;
/// - edicao: the library has another edition of it;
/// - parecido: it can't be sure, but the library has a close name;
/// - licenca: Steam knows a license for it, but the library hasn't shown the game;
/// - outro: not a game, so the app doesn't follow it (`tipo` says what it is);
/// - nao: not found.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Answer {
    pub r: &'static str,
    /// The library games it talks about.
    pub jogos: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<String>,
    /// The other stores that have a game with this very name...
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lojas: Vec<String>,
    /// ...and the ones that have another edition of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edicoes: Vec<String>,
}

impl Answer {
    fn new(r: &'static str, jogos: Vec<u32>) -> Self {
        Answer { r, jogos, ..Default::default() }
    }
}

/// A name in the forms that matter to compare it.
struct Name {
    /// The words together, so that "S.T.A.L.K.E.R." is "STALKER".
    whole: String,
    /// The same without "Remastered", "Deluxe Edition"...
    game: String,
    /// " the witcher 3 wild hunt ": the words of `game` between spaces, to find a name inside another.
    words: String,
    /// "Uncharted" in "Uncharted: Legacy of Thieves", in the form of `words`; empty when there is no subtitle.
    series: String,
}

impl Name {
    fn new(name: &str) -> Self {
        // the store translates "Part I"
        let same_part = |s: String| format!(" {s} ").replace(" parte ", " part ").trim().to_string();
        let whole = same_part(words(name));
        let game = Some(same_part(words(&clean(name)))).filter(|g| !g.is_empty()).unwrap_or_else(|| whole.clone());
        let series = subtitle(name).map_or(String::new(), |(series, _)| format!(" {} ", digits(&words(series))));
        Name { series, whole: whole.replace(' ', ""), game: game.replace(' ', ""), words: format!(" {} ", digits(&game)) }
    }

    /// All the words of `o`, three letters at least, are in this name: "Witcher 3" in "The Witcher 3: Wild Hunt".
    fn has(&self, o: &Name) -> bool {
        o.words.len() >= 3 + 2 && self.words.contains(&o.words)
    }

    /// This name is `o`, four letters at least, and something else, after it ("Portal 2 - Portais Extras" and
    /// "Portal 2") or in the middle, after two words ("Dying Light 2 Stay Human: Reloaded" and "Dying Light 2: Reloaded").
    fn has_more_than(&self, o: &Name) -> bool {
        let in_the_middle = |(at, _): (usize, &str)| {
            o.words[..at].split_whitespace().count() >= 2 && self.words.starts_with(&o.words[..=at]) && self.words.ends_with(&o.words[at..])
        };
        o.words.len() >= 4 + 2
            && self.words.len() > o.words.len()
            && (self.words.starts_with(&o.words) || o.words.match_indices(' ').any(in_the_middle))
    }
}

/// "Uncharted: Legacy of Thieves" in two: the series and the subtitle.
fn subtitle(name: &str) -> Option<(&str, &str)> {
    [": ", " - ", " – ", " — "].iter().filter_map(|s| name.split_once(s)).min_by_key(|(series, _)| series.len())
}

/// The subtitle is in Portuguese, so the library may have the game with another one, in English.
fn translated(name: &str) -> bool {
    subtitle(name).is_some_and(|(_, s)| {
        s.to_lowercase().contains(['ã', 'õ', 'ç']) || words(s).split(' ').any(|w| ["da", "das", "de", "dos", "os", "um", "uma"].contains(&w))
    })
}

/// "III" as "3": the store writes one, and people type the other.
fn digits(words: &str) -> String {
    const ROMAN: [&str; 16] =
        ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv", "xvi"];
    let digit = |w| ROMAN.iter().position(|r| *r == w).map_or(String::from(w), |i| (i + 1).to_string());
    words.split(' ').map(digit).collect::<Vec<_>>().join(" ")
}

/// Lowercase words, without accents, punctuation or ™.
fn words(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().replace('&', " and ").chars() {
        match c {
            '\'' | '’' | '™' | '®' | '©' => {}
            'á' | 'à' | 'â' | 'ã' | 'ä' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => out.push('u'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            c if c.is_alphanumeric() => out.push(c),
            _ if out.ends_with(' ') => {}
            _ => out.push(' '),
        }
    }
    out.trim().to_string()
}

/// The ids that the library doesn't have, to look up in Steam's files.
pub fn missing(asked: &[Asked], library: &[Owned]) -> HashSet<u32> {
    let have: HashSet<u32> = library.iter().map(|g| g.i).collect();
    asked.iter().filter_map(|a| a.id).filter(|id| !have.contains(id)).collect()
}

/// One answer for each pasted game, in the same order. `outside` covers the ids of `missing`.
pub fn check(asked: &[Asked], library: &[Owned], outside: &HashMap<u32, Outside>) -> Vec<Answer> {
    let names: Vec<(u32, Name)> = library.iter().map(|g| (g.i, Name::new(&g.n))).collect();
    // an answer about the library games whose name passes the test, if there is any
    let found = |r: &'static str, same: &dyn Fn(&Name) -> bool| {
        let jogos: Vec<u32> = names.iter().filter(|(_, n)| same(n)).map(|(i, _)| *i).take(3).collect();
        (!jogos.is_empty()).then(|| Answer::new(r, jogos))
    };
    let answer = |a: &Asked| {
        let name = Name::new(&a.nome);
        let same = |n: &Name| !name.whole.is_empty() && n.whole == name.whole;
        let edition = || found("edicao", &|n| !name.game.is_empty() && n.game == name.game);
        match a.id {
            Some(id) if library.iter().any(|g| g.i == id) => Some(Answer::new("tem", vec![id])),
            // the very same name is another game, not an edition: Prey came out in 2006 and in 2017
            Some(id) => outside.get(&id).and_then(by_steam).or_else(|| found("parecido", &same)).or_else(edition),
            None => found("tem", &same)
                .or_else(edition)
                .or_else(|| found("parecido", &|n| n.has(&name)))
                .or_else(|| {
                    // the closest one: "The Witcher 3", and not "The Witcher"
                    let most = names.iter().filter(|(_, n)| name.has_more_than(n)).map(|(_, n)| n.words.len()).max()?;
                    found("parecido", &|n| n.words.len() == most && name.has_more_than(n))
                })
                .or_else(|| found("parecido", &|n| translated(&a.nome) && name.series.len() >= 4 + 2 && n.series == name.series)),
        }
    };
    asked.iter().map(|a| answer(a).unwrap_or_else(|| Answer::new("nao", vec![]))).collect()
}

/// What Steam's files tell about an id that the library doesn't have; none when they don't help.
fn by_steam(known: &Outside) -> Option<Answer> {
    match known.kind.as_str() {
        "" | "game" if !known.licensed => None,
        // shown: it arrived after the last refresh
        "" | "game" => Some(Answer::new(if known.shown { "tem" } else { "licenca" }, vec![])),
        kind => Some(Answer { tipo: Some(kind.into()), ..Answer::new("outro", vec![]) }),
    }
}

/// The name without the edition and the notes in brackets that the stores add to it, for two stores
/// that sell the same game in different editions. Wider than `clean`, which also decides what is
/// searched on HowLongToBeat. A year in brackets stays, and so does "Classic": they may be telling
/// the first game from the one made again years later.
fn base(name: &str) -> String {
    static CUTS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
        [
            r"(?i)(\S)\s*[(\[][^)\]]*[^\d)\]][^)\]]*[)\]]\s*$",
            r"(?i)(\S)[\s:,–—-]+(?:the\s+)?(?:(?:legacy|complete|sovereign|extended|enhanced(?:\s+plus)?|final|expanded|digital|launch|royal|platinum|gold|deluxe|ultimate|definitive|special|standard|premium)\s+)+(?:edition|cut|pack|collection|complete)\s*$",
            r"(?i)(\S)[\s:,–—-]+(?:\d+\s+year\s+celebration|re-?elected)\s*$",
        ]
        .map(|r| Regex::new(r).unwrap())
    });
    let mut name = name.to_string();
    // one may come after the other: "Game: Legacy Edition (Beta)"
    loop {
        let less = clean(&CUTS.iter().fold(name.clone(), |n, cut| cut.replace(&n, "$1").to_string()));
        if less == name || less.is_empty() {
            return name;
        }
        name = less;
    }
}

/// "DOOM (2016)" in two: the name and the year.
pub fn with_year(name: &str) -> Option<(&str, i32)> {
    let (game, year) = name.trim().strip_suffix(')')?.rsplit_once('(')?;
    let year = year.parse().ok().filter(|y| (1970..2100).contains(y))?;
    Some((game.trim(), year)).filter(|(game, _)| !game.is_empty())
}

/// Finds many names fast: the same name first and, without one, another edition of the game.
pub struct Index<T> {
    whole: HashMap<String, Vec<T>>,
    game: HashMap<String, Vec<T>>,
}

impl<T: Clone + PartialEq> Index<T> {
    pub fn new<'a>(names: impl Iterator<Item = (&'a str, T)>) -> Self {
        let mut index = Index { whole: HashMap::new(), game: HashMap::new() };
        for (name, value) in names {
            let (whole, game) = (Name::new(name).whole, Name::new(&base(name)).game);
            for (map, key) in [(&mut index.whole, whole), (&mut index.game, game)] {
                let list: &mut Vec<T> = map.entry(key).or_default();
                if !list.contains(&value) {
                    list.push(value.clone());
                }
            }
        }
        index
    }

    /// The ones with this very name, and the ones that are another edition of it.
    pub fn find(&self, name: &str) -> (Vec<T>, Vec<T>) {
        let (whole, game) = (Name::new(name).whole, Name::new(&base(name)).game);
        let get = |map: &HashMap<String, Vec<T>>, key: &str| if key.is_empty() { vec![] } else { map.get(key).cloned().unwrap_or_default() };
        let same = get(&self.whole, &whole);
        let other = get(&self.game, &game).into_iter().filter(|x| !same.contains(x)).collect();
        (same, other)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_index_tells_the_same_name_from_another_edition() {
        let index = Index::new([("Jogo Bom™", 1), ("JOGO BOM: Deluxe Edition", 2), ("Outro", 3), ("Outro", 3), ("???", 4)].into_iter());
        assert_eq!(index.find("Jogo Bom"), (vec![1], vec![2]));
        assert_eq!(index.find("Jogo Bom Remastered"), (vec![], vec![1, 2]));
        assert_eq!(index.find("Outro"), (vec![3], vec![]));
        assert_eq!(index.find("!!!"), (vec![], vec![]));
    }

    #[test]
    fn the_index_knows_the_editions_of_the_other_stores() {
        let index = Index::new([("Jogo Bom", 1), ("Outro: Extended Edition", 2), ("Final Cut", 3), ("Edition", 4)].into_iter());
        for end in [
            " - The Final Cut", ": Legacy Edition", " The Complete Edition", ": 20 Year Celebration", ": Re-Elected", " Sovereign Edition",
            " Enhanced Plus Edition", " Complete Pack", " (DKO)", " (Beta)", ": Legacy Edition [Beta]", " Deluxe",
        ] {
            assert_eq!(index.find(&format!("Jogo Bom{end}")), (vec![], vec![1]), "{end}");
        }
        assert_eq!(index.find("Outro"), (vec![], vec![2]));
        // other games, or the whole name
        for name in ["Jogo Bom 2", "Jogo Bom Racing Pack", "Jogo Bom (2016)", "Jogo Bom Classic Complete", "Jogo Bom Classic Edition", "Jogo Bom: Collection of Tales", "Jogo"] {
            assert_eq!(index.find(name), (vec![], vec![]), "{name}");
        }
        assert_eq!((index.find("Final Cut").0, index.find("Edition").0), (vec![3], vec![4]));
    }

    #[test]
    fn a_year_is_told_apart_from_the_name() {
        assert_eq!(with_year("DOOM (2016)"), Some(("DOOM", 2016)));
        for name in ["DOOM", "DOOM (Beta)", "(2016)", "FIFA 20 (20)", "2016"] {
            assert_eq!(with_year(name), None, "{name}");
        }
    }

    use super::*;

    fn library() -> Vec<Owned> {
        [
            (10, "Ori and the Blind Forest"),
            (20, "Don’t Starve"),
            (30, "DARK SOULS: REMASTERED"),
            (40, "The Witcher 3: Wild Hunt"),
            (50, "S.T.A.L.K.E.R.: Shadow of Chernobyl"),
            (60, "Pokémon & Friends"),
            (70, "東方"),
            (80, "Portal 2"),
            (90, "DARK SOULS™ III"),
            (100, "The Last of Us™ Part I"),
        ]
        .map(|(i, n)| Owned { i, n: n.into(), y: None })
        .into()
    }

    fn by_id(id: u32, nome: &str) -> Asked {
        Asked { id: Some(id), nome: nome.into() }
    }

    fn by_name(nome: &str) -> Asked {
        Asked { id: None, nome: nome.into() }
    }

    fn one(asked: Asked, outside: &[(u32, Outside)]) -> Answer {
        let outside = outside.iter().cloned().collect();
        check(&[asked], &library(), &outside).remove(0)
    }

    fn answer(r: &'static str, jogos: &[u32]) -> Answer {
        Answer { r, jogos: jogos.into(), ..Default::default() }
    }

    #[test]
    fn the_id_decides_whatever_the_name() {
        assert_eq!(one(by_id(10, "Outro nome"), &[]), answer("tem", &[10]));
        assert_eq!(one(by_id(99, "Hades"), &[]), answer("nao", &[]));
        // the next game of a series is not another edition
        assert_eq!(one(by_id(99, "Portal"), &[]), answer("nao", &[]));
    }

    #[test]
    fn same_game_under_another_id_is_another_edition() {
        assert_eq!(one(by_id(99, "Dark Souls"), &[]), answer("edicao", &[30]));
        assert_eq!(one(by_id(99, "Ori and the Blind Forest - Deluxe Edition"), &[]), answer("edicao", &[10]));
    }

    #[test]
    fn names_match_without_case_accents_or_punctuation() {
        for (name, id) in [
            ("ori and the blind forest", 10),
            ("Dont Starve", 20),
            ("dark souls remastered", 30),
            ("STALKER Shadow of Chernobyl", 50),
            ("pokemon and friends", 60),
            ("東方", 70),
        ] {
            assert_eq!(one(by_name(name), &[]), answer("tem", &[id]), "{name}");
        }
        assert_eq!(one(by_name("Dark Souls"), &[]), answer("edicao", &[30]));
    }

    #[test]
    fn a_close_name_is_a_doubt_and_not_an_answer() {
        assert_eq!(one(by_name("The Witcher 3"), &[]), answer("parecido", &[40]));
        assert_eq!(one(by_name("Portal 2 - Portais Extras"), &[]), answer("parecido", &[80]));
        assert_eq!(one(by_name("Dark Souls: Prepare To Die Edition"), &[]), answer("parecido", &[30]));
        assert_eq!(one(by_name("Port"), &[]), answer("nao", &[])); // only whole words
        assert_eq!(one(by_name("???"), &[]), answer("nao", &[]));
    }

    #[test]
    fn a_name_typed_without_its_start_or_its_end_is_a_doubt() {
        for (name, id) in [
            ("Witcher 3", 40),
            ("wild hunt", 40),
            ("Witcher 3 GOTY", 40), // the edition doesn't get in the way
            ("Ori", 10),
            ("Blind Forest", 10),
            ("Dark Souls 3", 90), // the store writes III
            ("Last of Us Part 1", 100),
        ] {
            assert_eq!(one(by_name(name), &[]), answer("parecido", &[id]), "{name}");
        }
        // whole words, and in the same order
        for name in ["itcher 3", "Hunt Wild", "Witcher 4", "Portal 3", "Or"] {
            assert_eq!(one(by_name(name), &[]), answer("nao", &[]), "{name}");
        }
    }

    #[test]
    fn a_name_the_store_translates_is_found() {
        let library = [
            (1, "The Last of Us™ Part I"),
            (2, "The Last of Us™ Part II Remastered"),
            (3, "UNCHARTED™: Legacy of Thieves Collection"),
            (4, "GWENT: Rogue Mage"),
        ]
        .map(|(i, n)| Owned { i, n: n.into(), y: None });
        let ask = |n: &str| check(&[by_name(n)], &library, &HashMap::new()).remove(0);
        assert_eq!(ask("The Last of Us™ Parte I"), answer("tem", &[1]));
        assert_eq!(ask("The Last of Us™ Parte II Remastered"), answer("tem", &[2]));
        assert_eq!(ask("The Last of Us™ Parte II"), answer("edicao", &[2]));
        assert_eq!(ask("UNCHARTED™: Coleção Legado dos Ladrões"), answer("parecido", &[3]));
        // another subtitle in English is another game
        assert_eq!(ask("GWENT: The Witcher Card Game"), answer("nao", &[]));
    }

    #[test]
    fn the_closest_of_the_series_is_the_one_shown() {
        let library = [(1, "Dying Light"), (2, "Dying Light 2: Reloaded Edition"), (3, "The Witcher: Enhanced Edition"), (4, "The Witcher 3: Wild Hunt"), (5, "The Last Game")]
            .map(|(i, n)| Owned { i, n: n.into(), y: None });
        let ask = |n: &str| check(&[by_name(n)], &library, &HashMap::new()).remove(0);
        assert_eq!(ask("Dying Light 2 Stay Human: Reloaded Edition"), answer("parecido", &[2])); // more words in the middle
        assert_eq!(ask("The Witcher 3: Wild Hunt — Songs of the Past"), answer("parecido", &[4]));
        assert_eq!(ask("Dying Light: The Beast"), answer("parecido", &[1]));
        assert_eq!(ask("The Best Last Game"), answer("nao", &[])); // one word in common before the gap is not enough
    }

    #[test]
    fn another_game_with_the_same_name_is_a_doubt_and_not_an_edition() {
        // Prey (2006) and Prey (2017) are different games
        let library = [Owned { i: 480490, n: "Prey".into(), y: None }];
        let both = check(&[by_id(3970, "PREY"), by_id(480490, "Prey")], &library, &HashMap::new());
        assert_eq!(both, [answer("parecido", &[480490]), answer("tem", &[480490])]);
    }

    #[test]
    fn what_steam_knows_about_the_ones_missing() {
        let steam = |kind: &str, licensed, shown| [(99, Outside { kind: kind.into(), licensed, shown })];
        let dlc = one(by_id(99, "Ori and the Blind Forest - Deluxe Edition"), &steam("dlc", true, false));
        assert_eq!(dlc, Answer { r: "outro", jogos: vec![], tipo: Some("dlc".into()), ..Default::default() });
        assert_eq!(one(by_id(99, "Hades"), &steam("game", true, false)), answer("licenca", &[]));
        assert_eq!(one(by_id(99, "Hades"), &steam("", true, false)), answer("licenca", &[]));
        assert_eq!(one(by_id(99, "Hades"), &steam("game", false, true)), answer("nao", &[]));
        // arrived after the last refresh
        assert_eq!(one(by_id(99, "Hades"), &steam("game", true, true)), answer("tem", &[]));
    }

    #[test]
    fn only_unknown_ids_need_steam() {
        let asked = [by_id(10, "Ori and the Blind Forest"), by_id(99, "Hades"), by_name("Celeste")];
        assert_eq!(missing(&asked, &library()), HashSet::from([99]));
    }
}
