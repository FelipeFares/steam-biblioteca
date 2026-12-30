//! The games of the other stores, read from what Epic Games Launcher and GOG Galaxy keep on this PC.
//! Nothing is written there, and no account is asked for.

use crate::{erro::why, steam::year_of};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const EPIC: &str = "epic";
pub const GOG: &str = "gog";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Game {
    pub loja: String,
    pub id: String,
    pub n: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    /// the critics' score that GOG shows, from 0 to 100
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nota: Option<i64>,
    /// hours played in the store's program
    #[serde(default)]
    pub p: f64,
    /// the same game on Steam, by the store itself, whether or not the user has it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steam: Vec<u32>,
    /// what Epic calls it when opening it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abre: Option<String>,
}

/// The games of each store as last read (lojas.json). They stay if the program is uninstalled.
pub type Known = BTreeMap<String, Vec<Game>>;

/// Reads each store that is on this PC and keeps the others as they were. The messages tell what could not be read.
pub fn update(known: &mut Known, program_data: Option<&Path>) -> Vec<String> {
    let Some(dir) = program_data else { return vec![] };
    let mut errors = vec![];
    for (store, name, read) in [(EPIC, "Epic", epic(dir)), (GOG, "GOG", gog(dir))] {
        match read {
            Ok(Some(games)) => {
                known.insert(store.into(), tidy(games));
            }
            Ok(None) => {}
            Err(e) => errors.push(format!("Não consegui ler os jogos da {name}: {e}")),
        }
    }
    errors
}

/// By name, and each name once: the stores keep a few games twice.
fn tidy(mut games: Vec<Game>) -> Vec<Game> {
    let key = |g: &Game| g.n.to_lowercase();
    games.sort_by(|a, b| key(a).cmp(&key(b)).then(b.p.total_cmp(&a.p)));
    games.dedup_by(|a, b| key(a) == key(b));
    games
}

fn epic_data(dir: &Path) -> PathBuf {
    dir.join("Epic/EpicGamesLauncher/Data")
}

/// None when the launcher is not here, or nobody signed in yet.
fn epic(dir: &Path) -> Result<Option<Vec<Game>>, String> {
    let bytes = match std::fs::read(epic_data(dir).join("Catalog/catcache.bin")) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(why(&e)),
    };
    epic_games(&bytes).map(Some).ok_or_else(|| "o arquivo está num formato que não conheço".into())
}

fn epic_games(bytes: &[u8]) -> Option<Vec<Game>> {
    let list: Vec<Value> = serde_json::from_slice(&STANDARD.decode(bytes.trim_ascii()).ok()?).ok()?;
    let game = |v: &Value| {
        let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let is_game = v["categories"].as_array()?.iter().any(|c| c["path"] == "games");
        // an add-on says which game it belongs to
        if !is_game || text(&v["mainGameItem"]["id"]).is_some() {
            return None;
        }
        // phones and Macs have their own copy of some games
        let on_windows = |r: &&Value| r["platform"].as_array().is_some_and(|p| p.iter().any(|p| p == "Windows" || p == "Win32"));
        let release = v["releaseInfo"].as_array()?.iter().find(on_windows)?;
        let (id, app) = (text(&v["id"])?, text(&release["appId"]));
        let abre = app.and_then(|app| Some(format!("{}:{id}:{app}", text(&v["namespace"])?)));
        Some(Game { loja: EPIC.into(), n: text(&v["title"])?, id, abre, ..Default::default() })
    };
    Some(list.iter().filter_map(game).collect())
}

fn gog(dir: &Path) -> Result<Option<Vec<Game>>, String> {
    let file = dir.join("GOG.com/Galaxy/storage/galaxy-2.0.db");
    if !file.exists() {
        return Ok(None);
    }
    gog_games(&file).map(Some).map_err(|e| format!("o banco do GOG Galaxy não abriu ({e})"))
}

fn open(file: &Path) -> rusqlite::Result<Connection> {
    let wal = PathBuf::from(format!("{}-wal", file.display()));
    let db = if wal.metadata().is_ok_and(|m| m.len() > 0) {
        // Galaxy is open, or didn't close well: part of the data is still in the other file
        Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?
    } else {
        // closed: `immutable` leaves no file of ours beside it
        let path = file.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('?', "%3f").replace('#', "%23");
        let uri = format!("file:{}{path}?immutable=1", if path.starts_with('/') { "" } else { "/" });
        Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)?
    };
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(db)
}

fn gog_games(file: &Path) -> rusqlite::Result<Vec<Game>> {
    let db = open(file)?;
    // the database also has the games of other accounts linked to Galaxy: only GOG's own. Right after
    // the first sign-in, part of the rows is still missing.
    let mut owned = db.prepare(
        "SELECT DISTINCT r.releaseKey FROM LibraryReleases r
         LEFT JOIN ReleaseProperties p ON p.releaseKey = r.releaseKey
         LEFT JOIN LicensedReleases l ON l.libraryId = r.id
         WHERE r.releaseKey GLOB 'gog_*' AND COALESCE(p.isDlc, 0) = 0
           AND COALESCE(p.isVisibleInLibrary, 1) = 1 AND COALESCE(l.isOwned, 1) = 1",
    )?;
    let keys: Vec<String> = owned.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;

    let mut pieces: HashMap<(String, String), Value> = HashMap::new();
    let mut q = db.prepare(
        "SELECT g.releaseKey, t.type, g.value FROM GamePieces g JOIN GamePieceTypes t ON t.id = g.gamePieceTypeId
         WHERE g.releaseKey GLOB 'gog_*' AND t.type IN ('title', 'originalTitle', 'meta', 'originalMeta', 'allGameReleases')",
    )?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let value = r.get::<_, Option<String>>(2)?.and_then(|v| serde_json::from_str(&v).ok());
        if let Some(value) = value {
            pieces.insert((r.get(0)?, r.get(1)?), value);
        }
    }
    let mut q = db.prepare("SELECT releaseKey, SUM(minutesInGame) FROM GameTimes WHERE releaseKey GLOB 'gog_*' GROUP BY releaseKey")?;
    let minutes: HashMap<String, f64> = q.query_map([], |r| Ok((r.get(0)?, r.get::<_, Option<f64>>(1)?.unwrap_or(0.0))))?.collect::<Result<_, _>>()?;

    let game = |key: String| {
        let piece = |kind: &str| pieces.get(&(key.clone(), kind.to_string()));
        // what the user changed in Galaxy comes first
        let first = |kinds: [&str; 2], field: &str| kinds.iter().filter_map(|k| piece(k)).map(|v| v[field].clone()).find(|v| !v.is_null());
        let n = first(["title", "originalTitle"], "title")?.as_str().map(str::trim).filter(|s| !s.is_empty())?.to_string();
        let meta = ["meta", "originalMeta"];
        let releases = piece("allGameReleases").and_then(|v| v["releases"].as_array().cloned()).unwrap_or_default();
        Some(Game {
            loja: GOG.into(),
            id: key.strip_prefix("gog_")?.to_string(),
            n,
            y: first(meta, "releaseDate").and_then(|v| v.as_f64()).filter(|t| *t > 0.0).map(|t| year_of(t as i64)),
            nota: first(meta, "criticsScore").and_then(|v| v.as_f64()).map(|v| v.round() as i64).filter(|v| (1..=100).contains(v)),
            p: (minutes.get(&key).copied().unwrap_or(0.0) / 6.0).round() / 10.0,
            steam: releases.iter().filter_map(|r| r.as_str()?.strip_prefix("steam_")?.parse().ok()).collect(),
            abre: None,
        })
    };
    Ok(keys.into_iter().filter_map(game).collect())
}

/// The address that shows the game in the store's own program.
pub fn address(g: &Game, program_data: Option<&Path>) -> String {
    if g.loja == GOG {
        return format!("goggalaxy://openGameView/{}", g.id);
    }
    // Epic has no page for a game that is not installed: then, its library
    match (&g.abre, program_data) {
        (Some(abre), Some(dir)) if installed(dir, abre) => {
            format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", abre.replace(':', "%3A"))
        }
        _ => "com.epicgames.launcher://store/library".into(),
    }
}

/// `abre` is "namespace:id:app". Epic writes a file for each installed game.
fn installed(dir: &Path, abre: &str) -> bool {
    let plain = abre.chars().all(|c| c.is_ascii_alphanumeric() || ":-_.".contains(c));
    let app = abre.rsplit(':').next();
    let named = |p: PathBuf| {
        let v: Option<Value> = std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok());
        v.is_some_and(|v| v["AppName"].as_str() == app)
    };
    plain && std::fs::read_dir(epic_data(dir).join("Manifests")).is_ok_and(|mut d| {
        d.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "item") && named(e.path())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("estante lojas#{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(epic_data(&d).join("Catalog")).unwrap();
        std::fs::create_dir_all(d.join("GOG.com/Galaxy/storage")).unwrap();
        d
    }

    fn item(id: &str, title: &str, path: &str, main: &str, platform: &str) -> Value {
        json!({ "id": id, "namespace": "ns", "title": title, "categories": [{ "path": "applications" }, { "path": path }],
            "mainGameItem": { "id": main, "namespace": "" }, "releaseInfo": [{ "appId": format!("App{id}"), "platform": [platform] }] })
    }

    fn put_epic(d: &Path, items: Value) {
        std::fs::write(epic_data(d).join("Catalog/catcache.bin"), STANDARD.encode(items.to_string())).unwrap();
    }

    #[test]
    fn epic_has_only_the_games_of_windows() {
        let d = dir("epic");
        put_epic(&d, json!([
            item("1", "Jogo é ™", "games", "", "Windows"), item("2", "Jogo Velho", "games", "", "Win32"),
            item("3", "Uma DLC", "games", "1", "Windows"), item("4", "Só no Mac", "games", "", "Mac"),
            item("5", "Um motor", "engines", "", "Windows"), {"id": "6"}, item("7", "jogo velho", "games", "", "Windows"),
        ]));
        let mut known = Known::new();
        assert!(update(&mut known, Some(&d)).is_empty());
        assert_eq!(known.keys().collect::<Vec<_>>(), [EPIC]);
        assert_eq!(known[EPIC].iter().map(|g| g.n.as_str()).collect::<Vec<_>>(), ["Jogo Velho", "Jogo é ™"]);
        let g = known[EPIC][1].clone();
        assert_eq!(address(&g, Some(&d)), "com.epicgames.launcher://store/library");
        std::fs::create_dir_all(epic_data(&d).join("Manifests")).unwrap();
        std::fs::write(epic_data(&d).join("Manifests/a.item"), r#"{"AppName":"App1"}"#).unwrap();
        assert_eq!(address(&g, Some(&d)), "com.epicgames.launcher://apps/ns%3A1%3AApp1?action=launch&silent=true");
        std::fs::remove_dir_all(&d).unwrap();
    }

    const TABLES: &str = "CREATE TABLE LibraryReleases(id INTEGER PRIMARY KEY, userId, releaseKey);
        CREATE TABLE LicensedReleases(libraryId, isOwned);
        CREATE TABLE ReleaseProperties(releaseKey, isDlc, isVisibleInLibrary, gameId);
        CREATE TABLE GamePieceTypes(id INTEGER PRIMARY KEY, type);
        CREATE TABLE GamePieces(releaseKey, gamePieceTypeId, userId, value, languageId);
        CREATE TABLE GameTimes(userId, releaseKey, minutesInGame);
        INSERT INTO LibraryReleases VALUES (1,9,'gog_10'),(2,9,'gog_20'),(3,9,'gog_30'),(4,9,'gog_40'),(5,9,'gog_50'),(6,9,'steam_70'),(7,9,'gog_60');
        INSERT INTO LicensedReleases VALUES (1,1),(2,1),(3,1),(4,0),(5,1);
        INSERT INTO ReleaseProperties VALUES ('gog_10',0,1,1),('gog_20',1,1,1),('gog_30',0,0,1),('gog_60',NULL,NULL,NULL);
        INSERT INTO GamePieceTypes VALUES (3,'originalTitle'),(8,'title'),(11,'meta'),(12,'originalMeta'),(40,'allGameReleases');
        INSERT INTO GamePieces VALUES
            ('gog_10',3,9,'{\"title\":\"Nome de fábrica\"}',NULL),('gog_10',8,9,'{\"title\":\"Nome meu\"}',NULL),
            ('gog_10',11,9,'{\"criticsScore\":null,\"releaseDate\":null}',NULL),
            ('gog_10',12,9,'{\"criticsScore\":86.4,\"releaseDate\":1514764800}',NULL),
            ('gog_10',40,9,'{\"releases\":[\"gog_10\",\"steam_70\",\"steam_x\",\"epic_a\"]}',NULL),
            ('gog_20',3,9,'{\"title\":\"DLC\"}',NULL),('gog_30',3,9,'{\"title\":\"Escondido\"}',NULL),
            ('gog_40',3,9,'{\"title\":\"Não é meu\"}',NULL),('gog_50',3,9,'{\"title\":\"Sem o resto\"}',NULL),
            ('gog_60',8,9,'{\"title\":null}',NULL),('steam_70',3,9,'{\"title\":\"Da Steam\"}',NULL);
        INSERT INTO GameTimes VALUES (9,'gog_10',90),(9,'steam_70',500);";

    #[test]
    fn gog_has_only_its_own_games() {
        let d = dir("gog");
        let file = d.join("GOG.com/Galaxy/storage/galaxy-2.0.db");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(&format!("PRAGMA journal_mode=WAL; {TABLES}")).unwrap();
        let expected = [
            Game { loja: GOG.into(), id: "10".into(), n: "Nome meu".into(), y: Some(2018), nota: Some(86), p: 1.5, steam: vec![70], abre: None },
            Game { loja: GOG.into(), id: "50".into(), n: "Sem o resto".into(), ..Default::default() },
        ];
        let read = || {
            let mut known = Known::new();
            assert_eq!(update(&mut known, Some(&d)), Vec::<String>::new());
            known.remove(GOG).unwrap()
        };
        assert_eq!(read(), expected); // with Galaxy open: all of it is still in the -wal
        db.close().unwrap();
        assert_eq!(read(), expected);
        assert_eq!(std::fs::read_dir(d.join("GOG.com/Galaxy/storage")).unwrap().count(), 1); // nothing left beside it
        assert_eq!(address(&expected[0], Some(&d)), "goggalaxy://openGameView/10");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_was_known_stays_when_a_store_can_not_be_read() {
        let d = dir("erro");
        let old = Known::from([(EPIC.into(), vec![Game { n: "Antigo".into(), ..Default::default() }])]);
        let mut known = old.clone();
        assert!(update(&mut known, Some(&d)).is_empty() && known == old); // uninstalled
        std::fs::write(epic_data(&d).join("Catalog/catcache.bin"), "???").unwrap();
        std::fs::write(d.join("GOG.com/Galaxy/storage/galaxy-2.0.db"), "isto não é um banco de dados").unwrap();
        assert_eq!(update(&mut known, Some(&d)).len(), 2);
        assert!(known == old && update(&mut known, None).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
