//! Style (the main way a game plays) and mechanics, from the game's Steam tags.

use crate::hltb::{Entry, MIN_SIM};
use crate::steam::Game;
use serde::Serialize;

/// Order matters: on a tie the earlier, more specific style wins.
pub const STYLES: &[(&str, &str, &[&str])] = &[
    ("souls", "Soulslike e Metroidvania", &["Souls-like", "Metroidvania", "Soulslike"]),
    ("rogue", "Roguelike e Roguelite", &["Roguelike", "Roguelite", "Action Roguelike", "Roguelike Deckbuilder", "Traditional Roguelike", "Bullet Heaven"]),
    ("cards", "Cartas e Tabuleiro", &["Card Game", "Deckbuilding", "Card Battler", "Board Game", "Tabletop", "Trading Card Game", "Chess"]),
    ("jrpg", "JRPG", &["JRPG"]),
    ("crpg", "RPG tático e CRPG", &["CRPG", "Party-Based RPG", "Tactical RPG", "Turn-Based Tactics", "Dungeon Crawler"]),
    ("arpg", "RPG de ação", &["Action RPG", "Hack and Slash", "Looter Shooter", "Loot"]),
    ("rpg", "RPG de mundo aberto", &["RPG", "Open World", "Western RPG"]),
    ("fps", "Tiro em primeira pessoa", &["FPS", "Boomer Shooter", "Hero Shooter", "Arena Shooter", "Tactical"]),
    ("shooter", "Tiro em terceira pessoa e arcade", &["Third-Person Shooter", "Shoot 'Em Up", "Bullet Hell", "Twin Stick Shooter", "Top-Down Shooter", "Shooter"]),
    ("stealth", "Ação e furtividade", &["Stealth", "Action-Adventure", "Character Action Game", "Spectacle fighter"]),
    ("fight", "Luta e beat 'em up", &["Fighting", "Beat 'em up", "2D Fighter", "3D Fighter", "Martial Arts"]),
    ("horror", "Terror e sobrevivência", &["Horror", "Survival Horror", "Psychological Horror"]),
    ("survival", "Sobrevivência e crafting", &["Survival", "Crafting", "Sandbox", "Base Building", "Open World Survival Craft", "Colony Sim"]),
    ("strategy", "Estratégia (RTS, 4X, grande estratégia)", &["RTS", "4X", "Grand Strategy", "Turn-Based Strategy", "Real Time Tactics", "Wargame", "Strategy", "Tower Defense", "Auto Battler"]),
    ("sim", "Simulação e gestão", &["City Builder", "Management", "Automation", "Simulation", "Building", "Farming Sim", "Life Sim", "Economy", "Driving"]),
    ("race", "Corrida e esportes", &["Racing", "Sports", "Football (Soccer)", "Basketball", "Skateboarding", "Golf"]),
    ("platform", "Plataforma", &["Platformer", "Precision Platformer", "3D Platformer", "2D Platformer", "Runner"]),
    ("puzzle", "Puzzle", &["Puzzle", "Puzzle Platformer", "Logic", "Hidden Object", "Escape Room", "Match 3"]),
    ("story", "Narrativa e aventura", &["Visual Novel", "Point & Click", "Walking Simulator", "Interactive Fiction", "Story Rich", "Adventure", "Detective", "Choices Matter"]),
    ("multi", "Multiplayer online", &["MOBA", "Battle Royale", "PvP", "MMORPG", "Massively Multiplayer", "Multiplayer", "Party Game", "Co-op"]),
    ("casual", "Casual e arcade", &["Casual", "Arcade", "Clicker", "Idle", "Rhythm", "Music"]),
];

const MECH: &[(&str, &str)] = &[
    ("Turn-Based Combat", "Combate por turnos"), ("Turn-Based", "Por turnos"), ("Real-Time", "Tempo real"),
    ("Open World", "Mundo aberto"), ("Crafting", "Crafting"), ("Base Building", "Construção de base"),
    ("Deckbuilding", "Deckbuilding"), ("Procedural Generation", "Geração procedural"), ("Permadeath", "Morte permanente"),
    ("Stealth", "Furtividade"), ("Exploration", "Exploração"), ("Choices Matter", "Escolhas importam"),
    ("Multiple Endings", "Vários finais"), ("Character Customization", "Personalização"), ("Loot", "Loot"),
    ("Co-op", "Co-op"), ("Online Co-Op", "Co-op online"), ("Local Co-Op", "Co-op local"), ("PvP", "PvP"),
    ("Local Multiplayer", "Multiplayer local"), ("Singleplayer", "Single-player"), ("Physics", "Física"),
    ("Resource Management", "Gestão de recursos"), ("Hack and Slash", "Hack and slash"), ("Parkour", "Parkour"),
    ("Bullet Time", "Bullet time"), ("Time Manipulation", "Manipular o tempo"), ("Puzzle", "Puzzles"),
    ("Tactical", "Tático"), ("Difficult", "Difícil"), ("Grid-Based Movement", "Movimento em grade"),
    ("Hex Grid", "Grade hexagonal"), ("Dungeon Crawler", "Masmorras"), ("Combat", "Combate"),
    ("Driving", "Direção"), ("Building", "Construção"), ("Automation", "Automação"), ("Sandbox", "Sandbox"),
    ("Survival", "Sobrevivência"), ("Investigation", "Investigação"), ("Narration", "Narração"),
    ("Platformer", "Plataforma"), ("Shooter", "Tiro"), ("Card Game", "Cartas"), ("Rhythm", "Ritmo"),
    ("Level Editor", "Editor de fases"), ("Replay Value", "Rejogável"), ("Short", "Curto"),
    ("Nonlinear", "Não linear"), ("Linear", "Linear"), ("Fast-Paced", "Ritmo rápido"), ("Relaxing", "Relaxante"),
    ("Mod", "Mods"), ("Moddable", "Modável"), ("Class-Based", "Classes"), ("Base-Building", "Construção de base"),
    ("Party-Based RPG", "Grupo de heróis"), ("Roguelike", "Roguelike"), ("Roguelite", "Roguelite"),
    ("Metroidvania", "Metroidvania"), ("Souls-like", "Soulslike"), ("Horror", "Terror"), ("Story Rich", "História forte"),
];

const SETTING: &[(&str, &str)] = &[
    ("Sci-fi", "Ficção científica"), ("Fantasy", "Fantasia"), ("Dark Fantasy", "Fantasia sombria"), ("Cyberpunk", "Cyberpunk"),
    ("Post-apocalyptic", "Pós-apocalíptico"), ("Historical", "Histórico"), ("Medieval", "Medieval"), ("Space", "Espaço"),
    ("Anime", "Anime"), ("Pixel Graphics", "Pixel art"), ("Retro", "Retrô"), ("Zombies", "Zumbis"), ("World War II", "2ª Guerra"),
    ("Lovecraftian", "Lovecraft"), ("Western", "Faroeste"), ("Steampunk", "Steampunk"), ("Noir", "Noir"), ("Military", "Militar"),
    ("Cute", "Fofo"), ("Dark", "Sombrio"), ("Comedy", "Comédia"), ("Atmospheric", "Atmosférico"), ("Hand-drawn", "Desenhado à mão"),
];

fn style_index(tag: &str) -> Option<usize> {
    STYLES.iter().position(|(_, _, tags)| tags.contains(&tag))
}

pub fn style_for(tags: &[String]) -> usize {
    let mut best: Option<(f64, usize)> = None;
    for (rank, t) in tags.iter().take(12).enumerate() {
        if let Some(i) = style_index(t) {
            // earlier tags count more; specific styles (lower index) win close ties
            let score = rank as f64 * 3.0 + i as f64 * 0.5;
            if best.map_or(true, |(b, _)| score < b) {
                best = Some((score, i));
            }
        }
    }
    best.map_or(STYLES.len() - 1, |(_, i)| i)
}

fn labels(tags: &[String], table: &[(&str, &str)], max: usize) -> Vec<String> {
    tags.iter()
        .filter_map(|t| table.iter().find(|(k, _)| k == t).map(|(_, v)| v.to_string()))
        .take(max)
        .collect()
}

/// One game as the interface reads it (short keys keep games.json small).
#[derive(Serialize)]
pub struct Row {
    i: u32,
    n: String,
    s: usize,
    m: Vec<String>,
    w: Vec<String>,
    mc: Option<i64>,
    st: Option<i64>,
    y: Option<i32>,
    pub(crate) h: Option<f64>,
    pub(crate) hp: Option<f64>,
    pub(crate) hf: Option<f64>,
    /// the HowLongToBeat game the times came from
    pub(crate) hn: Option<String>,
    mp: u8,
    /// 1 when HowLongToBeat has it as a multiplayer game (`mp` comes from Steam's tags)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mu: Option<u8>,
    p: f64,
    /// when it was last played (Unix time)
    #[serde(skip_serializing_if = "Option::is_none")]
    u: Option<i64>,
    /// when it came into the library (Unix time); none for what was there from the start
    #[serde(skip_serializing_if = "Option::is_none")]
    d: Option<u64>,
    /// 1 while its time is still to be searched for
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<u8>,
}

impl Row {
    pub fn pending(self, yes: bool) -> Row {
        Row { b: yes.then_some(1), ..self }
    }
}

/// `since`: when the game came into the library; zero for what was there from the start.
pub fn row(g: &Game, h: Option<&Entry>, since: Option<u64>) -> Row {
    let h = h.filter(|e| e.sim.unwrap_or(1.0) >= MIN_SIM);
    let has = |t: &str, n: usize| g.tags.iter().take(n).any(|x| x == t);
    let mp_only = has("Massively Multiplayer", 8) || (has("Multiplayer", 4) && !g.tags.iter().any(|x| x == "Singleplayer"));
    Row {
        i: g.id,
        n: g.name.clone(),
        s: style_for(&g.tags),
        m: labels(&g.tags, MECH, 6),
        w: labels(&g.tags, SETTING, 3),
        mc: g.mc,
        st: g.steam_pct,
        y: g.year,
        h: h.and_then(|e| e.main),
        hp: h.and_then(|e| e.plus),
        hf: h.and_then(|e| e.full),
        hn: h.and_then(|e| e.hltb_name.clone()),
        mp: mp_only as u8,
        mu: h.filter(|e| e.multi).map(|_| 1),
        p: (g.played_min as f64 / 6.0).round() / 10.0,
        u: g.last_played,
        d: since.filter(|t| *t > 0),
        b: None,
    }
}

pub fn styles_json() -> Vec<[&'static str; 2]> {
    STYLES.iter().map(|(k, n, _)| [*k, *n]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_prefers_early_specific_tags() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(STYLES[style_for(&t(&["Metroidvania", "Action", "Indie"]))].0, "souls");
        assert_eq!(STYLES[style_for(&t(&["Indie", "Casual"]))].0, "casual");
        assert_eq!(STYLES[style_for(&t(&["Nothing", "Known"]))].0, "casual");
        assert_eq!(STYLES[style_for(&t(&["Story Rich", "Visual Novel"]))].0, "story");
    }

    #[test]
    fn row_tells_when_the_time_is_of_a_multiplayer_game() {
        let g = Game { id: 1, name: "Jogo".into(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0, last_played: None };
        let mu = |multi| serde_json::to_value(row(&g, Some(&Entry { multi, ..Entry::default() }), None)).unwrap().get("mu").cloned();
        assert_eq!(mu(true), Some(1.into()));
        assert_eq!(mu(false), None);
    }

    #[test]
    fn row_tells_when_a_new_game_arrived() {
        let g = Game { id: 1, name: "Jogo".into(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0, last_played: None };
        let d = |since| serde_json::to_value(row(&g, None, since)).unwrap().get("d").cloned();
        assert_eq!(d(Some(500)), Some(500.into()));
        assert_eq!(d(Some(0)), None); // there from the start
        assert_eq!(d(None), None);
    }
}
