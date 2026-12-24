//! "Já tenho?": looks for pasted games in the library, by app id or, without one, by name.

use crate::{hltb::clean, steam::Outside};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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
}

/// What the app knows about a pasted game. `r` is one of:
/// - tem: it is in the library, the user's own or the family's;
/// - edicao: the library has another edition of it;
/// - parecido: no number to be sure, but the library has a close name;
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
}

impl Answer {
    fn new(r: &'static str, jogos: Vec<u32>) -> Self {
        Answer { r, jogos, tipo: None }
    }
}

/// A name in the forms that matter to compare it.
struct Name {
    /// Lowercase words, without accents, punctuation or ™.
    words: String,
    /// The words together, so that "S.T.A.L.K.E.R." is "STALKER".
    whole: String,
    /// The same without "Remastered", "Deluxe Edition"...
    game: String,
}

impl Name {
    fn new(name: &str) -> Self {
        let words = words(name);
        let whole = words.replace(' ', "");
        let game = self::words(&clean(name)).replace(' ', "");
        Name { game: if game.is_empty() { whole.clone() } else { game }, words, whole }
    }

    /// One name is the start of the other, up to the end of a word.
    fn close_to(&self, o: &Name) -> bool {
        let starts = |long: &str, short: &str| short.chars().count() > 3 && long.starts_with(&format!("{short} "));
        starts(&self.words, &o.words) || starts(&o.words, &self.words)
    }
}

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
        let edition = || found("edicao", &|n| !name.game.is_empty() && n.game == name.game);
        match a.id {
            Some(id) if library.iter().any(|g| g.i == id) => Some(Answer::new("tem", vec![id])),
            Some(id) => outside.get(&id).and_then(by_steam).or_else(edition),
            None => found("tem", &|n| !name.whole.is_empty() && n.whole == name.whole)
                .or_else(edition)
                .or_else(|| found("parecido", &|n| n.close_to(&name))),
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

#[cfg(test)]
mod tests {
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
        ]
        .map(|(i, n)| Owned { i, n: n.into() })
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
        Answer { r, jogos: jogos.into(), tipo: None }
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
        assert_eq!(one(by_name("Port"), &[]), answer("nao", &[])); // only whole words
        assert_eq!(one(by_name("???"), &[]), answer("nao", &[]));
    }

    #[test]
    fn what_steam_knows_about_the_ones_missing() {
        let steam = |kind: &str, licensed, shown| [(99, Outside { kind: kind.into(), licensed, shown })];
        let dlc = one(by_id(99, "Ori and the Blind Forest - Deluxe Edition"), &steam("dlc", true, false));
        assert_eq!(dlc, Answer { r: "outro", jogos: vec![], tipo: Some("dlc".into()) });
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
