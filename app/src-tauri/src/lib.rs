mod arrivals;
mod classify;
mod hltb;
mod marks;
mod owned;
mod steam;

use marks::{Mark, Marks, Shelf, Time};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tauri_plugin_updater::UpdaterExt;

/// Set while a refresh runs, so two never write the same files at once.
struct Busy(AtomicBool);

/// Held while the marks file is read, changed and written back.
struct MarksLock(Mutex<()>);

/// Kept between searches, so each one doesn't look for the endpoint and token again.
struct Searcher(tokio::sync::Mutex<Option<hltb::Client>>);

#[derive(Serialize, Clone)]
struct Progress {
    etapa: String,
    feito: usize,
    total: usize,
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let d = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn read_json<T: serde::de::DeserializeOwned + Default>(p: &PathBuf) -> T {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Writes through a temporary file, so a crash never leaves half a file behind.
fn write_json<T: Serialize>(p: &PathBuf, v: &T) -> Result<(), String> {
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, p).map_err(|e| e.to_string())
}

fn say(app: &AppHandle, etapa: &str, feito: usize, total: usize) {
    let _ = app.emit("progresso", Progress { etapa: etapa.into(), feito, total });
}

/// The games as last built, or null before the first refresh.
#[tauri::command]
fn load_games(app: AppHandle) -> Result<Value, String> {
    let p = data_dir(&app)?.join("games.json");
    Ok(std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null))
}

/// The library as it was last saved: just the number and the name of each game.
fn saved(dir: &Path) -> Vec<owned::Owned> {
    #[derive(Deserialize, Default)]
    struct Saved {
        games: Vec<owned::Owned>,
    }
    read_json::<Saved>(&dir.join("games.json")).games
}

/// Steam's public list of tag names (cached).
async fn tag_names(dir: &PathBuf) -> Result<HashMap<i64, String>, String> {
    let p = dir.join("tags.json");
    let mut list: Vec<Value> = read_json(&p);
    if list.is_empty() {
        list = reqwest::get("https://store.steampowered.com/tagdata/populartags/english")
            .await
            .map_err(|e| format!("não consegui baixar a lista de tags da Steam: {e}"))?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        write_json(&p, &list)?;
    }
    Ok(list.iter().filter_map(|t| Some((t["tagid"].as_i64()?, t["name"].as_str()?.to_string()))).collect())
}

/// Re-reads the Steam cache, looks up HowLongToBeat for games without a time yet, and rebuilds games.json.
/// `alone`: it started because Steam wrote something, and not because the user asked.
#[tauri::command]
async fn refresh(app: AppHandle, busy: State<'_, Busy>, alone: bool) -> Result<Value, String> {
    if busy.0.swap(true, Ordering::SeqCst) {
        return Err("Uma atualização já está em andamento.".into());
    }
    let out = run_refresh(&app, alone).await;
    busy.0.store(false, Ordering::SeqCst);
    out
}

type Times = BTreeMap<String, Option<hltb::Entry>>;

/// The games that need a search on HowLongToBeat. One that failed is tried again when the app opens
/// and when the user asks for a refresh. One that starts by itself (`alone`) leaves it be and only
/// searches the games that were not there `before`: Steam may write often, and the site is not ours.
/// A null in `times` is a game that the search of the versions up to 0.6.2, which was worse, did not
/// find: it is tried again. One that the site really doesn't have is an empty entry, and is left alone.
fn to_search<'a>(games: &'a [steam::Game], times: &Times, before: &HashSet<u32>, alone: bool) -> Vec<&'a steam::Game> {
    let searched = |g: &steam::Game| matches!(times.get(&g.id.to_string()), Some(Some(_)));
    games.iter().filter(|g| !searched(g) && !(alone && before.contains(&g.id))).collect()
}

async fn run_refresh(app: &AppHandle, alone: bool) -> Result<Value, String> {
    let dir = data_dir(app)?;
    say(app, "Lendo o cache da Steam", 0, 0);
    let tags = tag_names(&dir).await?;
    let (games, steam_ts) = tauri::async_runtime::spawn_blocking(move || {
        let s = steam::steam_path()?;
        // taken first: what Steam writes in the meantime is not in this reading
        let ts = steam::licenses_time(&s);
        steam::read_library(&s, &tags).map(|games| (games, ts))
    })
    .await
    .map_err(|e| e.to_string())??;
    let before: HashSet<u32> = saved(&dir).iter().map(|g| g.i).collect();
    let seen = arrivals::update(&dir, before.iter().copied(), games.iter().map(|g| g.id), now() as u64)?;

    let out = dir.join("games.json");
    let build = |cache: &Times| {
        let rows: Vec<_> = games
            .iter()
            .map(|g| {
                let time = cache.get(&g.id.to_string()).and_then(|e| e.as_ref());
                classify::row(g, time, seen.get(&g.id).copied())
            })
            .collect();
        json!({ "styles": classify::styles_json(), "updated_ts": now(), "steam_ts": steam_ts, "games": rows })
    };

    let cache_path = dir.join("hltb.json");
    let mut cache: Times = read_json(&cache_path);
    cache.retain(|_, v| !v.as_ref().is_some_and(|e| e.error == Some(true)));
    let todo = to_search(&games, &cache, &before, alone);
    if !todo.is_empty() {
        // The search can take long, so the new games show up before it, still without a time. Not on
        // the very first run: without any time there would be little to see.
        if out.exists() {
            write_json(&out, &build(&cache))?;
            let _ = app.emit("biblioteca", ());
        }
        let mut client = hltb::Client::new()?;
        let total = todo.len();
        for (n, g) in todo.iter().enumerate() {
            say(app, "Buscando duração dos jogos", n, total);
            let mut site = Patient { client: &mut client, tell: |why: String| say(app, &why, n, total) };
            match first_match(&mut site, &hltb::library_queries(&g.name), |rs| hltb::pick(rs, &g.name, g.year)).await {
                // not found: an empty entry, so it is not searched again
                Ok(e) => {
                    cache.insert(g.id.to_string(), Some(e.unwrap_or_default()));
                }
                // a game that kept failing stays as it was in the cache, so the next refresh tries it again
                Err(why) => say(app, &format!("{why}; pulando {}", g.name), n, total),
            }
            if (n + 1) % 25 == 0 {
                write_json(&cache_path, &cache)?;
            }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        write_json(&cache_path, &cache)?;
    }

    say(app, "Gerando os dados", 0, 0);
    let data = build(&cache);
    write_json(&out, &data)?;
    Ok(data)
}

/// Where a name is searched for: HowLongToBeat, or a made-up site in the tests.
trait Site {
    fn ask(&mut self, query: &str) -> impl Future<Output = Result<Vec<Value>, String>> + Send;
}

/// The search of a refresh, which can wait as long as the site asks. `tell` says why it is waiting.
struct Patient<'a, F> {
    client: &'a mut hltb::Client,
    tell: F,
}

impl<F: Fn(String) + Send + Sync> Site for Patient<'_, F> {
    async fn ask(&mut self, query: &str) -> Result<Vec<Value>, String> {
        let mut wait = 15;
        for _ in 0..5 {
            match self.client.search(query).await {
                Ok(rs) => return Ok(rs),
                Err(hltb::SearchError::Fatal(e)) => return Err(format!("Resposta estranha do HowLongToBeat ({e})")),
                Err(hltb::SearchError::Retry(e)) => {
                    (self.tell)(format!("O HowLongToBeat pediu uma pausa ({e}); tentando de novo"));
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    wait *= 2;
                }
            }
        }
        Err("O HowLongToBeat não respondeu".into())
    }
}

/// The search that the user is waiting for, which gives up soon.
struct Quick<'a>(&'a mut hltb::Client);

impl Site for Quick<'_> {
    async fn ask(&mut self, query: &str) -> Result<Vec<Value>, String> {
        let mut last = String::new();
        // the first failure may be just an expired token
        for wait in [0, 2] {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            match self.0.search(query).await {
                Ok(rs) => return Ok(rs),
                Err(hltb::SearchError::Retry(e) | hltb::SearchError::Fatal(e)) => last = e,
            }
        }
        Err(format!("o HowLongToBeat não respondeu ({last}); tente de novo daqui a pouco"))
    }
}

/// Changes whenever Steam writes something that a refresh would read.
#[tauri::command]
async fn steam_stamp() -> Result<String, String> {
    Ok(steam::stamp(&steam::steam_path()?))
}

/// "Já tenho?": one answer for each pasted game, in the same order.
#[tauri::command]
async fn check_owned(app: AppHandle, itens: Vec<owned::Asked>) -> Result<Vec<owned::Answer>, String> {
    let library = saved(&data_dir(&app)?);
    if library.is_empty() {
        return Err("a sua biblioteca ainda está sendo lida pela primeira vez".into());
    }
    let work = move || {
        let ids = owned::missing(&itens, &library);
        // Steam's files take a second to read: only when some game is not in the library
        let outside = if ids.is_empty() { HashMap::new() } else { steam::outside(&steam::steam_path()?, &ids)? };
        Ok(owned::check(&itens, &library, &outside))
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// The picture of a game that Steam keeps on this PC; empty when there is none.
#[tauri::command]
async fn cover(id: u32) -> Result<tauri::ipc::Response, String> {
    let file = steam::cover(&steam::steam_path()?, id);
    Ok(tauri::ipc::Response::new(file.and_then(|p| std::fs::read(p).ok()).unwrap_or_default()))
}

/// Opens the game in the Steam client.
#[tauri::command]
fn play(id: u32) -> Result<(), String> {
    open::that_detached(format!("steam://rungameid/{id}")).map_err(|e| format!("não consegui abrir a Steam: {e}"))
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    backup_dir: Option<PathBuf>,
}

/// Today on the clock of this PC, for the name of the copy.
fn today() -> (i32, u32, u32) {
    use chrono::Datelike;
    let d = chrono::Local::now();
    (d.year(), d.month(), d.day())
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Copies the marks to the user's backup folder, if there is one.
fn run_backup(dir: &PathBuf, shelf: &Shelf) -> Result<(), String> {
    match read_json::<Config>(&dir.join("config.json")).backup_dir {
        Some(dest) => marks::backup(&dest, shelf, today()).map(|_| ()),
        None => Ok(()),
    }
}

/// Status, place and score of each game, by app id.
#[tauri::command]
fn get_marks(app: AppHandle, lock: State<'_, MarksLock>) -> Result<Marks, String> {
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    Ok(marks::load(&data_dir(&app)?)?.jogos)
}

/// Saves one game's mark (none removes it). Returns a warning when it was saved but the backup failed.
#[tauri::command]
fn set_mark(app: AppHandle, lock: State<'_, MarksLock>, id: u32, mark: Option<Mark>) -> Result<Option<String>, String> {
    if let Some(m) = &mark {
        m.check()?;
    }
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    let dir = data_dir(&app)?;
    let mut all = marks::load(&dir)?;
    match mark {
        Some(m) => all.jogos.insert(id, m),
        None => all.jogos.remove(&id),
    };
    marks::save(&dir, &all)?;
    Ok(run_backup(&dir, &all).err())
}

/// The times the user corrected, by app id.
#[tauri::command]
fn get_times(app: AppHandle, lock: State<'_, MarksLock>) -> Result<BTreeMap<u32, Time>, String> {
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    Ok(marks::load(&data_dir(&app)?)?.duracoes)
}

/// Saves a corrected time (none goes back to the automatic one). A refresh never touches it.
#[tauri::command]
fn set_time(app: AppHandle, lock: State<'_, MarksLock>, id: u32, time: Option<Time>) -> Result<Option<String>, String> {
    if let Some(t) = &time {
        t.check()?;
    }
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    let dir = data_dir(&app)?;
    let mut all = marks::load(&dir)?;
    match time {
        Some(t) => all.duracoes.insert(id, t),
        None => all.duracoes.remove(&id),
    };
    marks::save(&dir, &all)?;
    Ok(run_backup(&dir, &all).err())
}

/// Searches HowLongToBeat for the user to pick the right game.
#[tauri::command]
async fn search_times(busy: State<'_, Busy>, searcher: State<'_, Searcher>, name: String) -> Result<Vec<hltb::Found>, String> {
    let some = |rs: &[Value]| Some(hltb::found(rs)).filter(|f| !f.is_empty());
    Ok(search(busy, searcher, &name, some).await?.unwrap_or_default())
}

/// How long a game outside the library takes: the closest match on HowLongToBeat, or none.
#[tauri::command]
async fn time_of(busy: State<'_, Busy>, searcher: State<'_, Searcher>, name: String) -> Result<Option<hltb::Entry>, String> {
    search(busy, searcher, &name, |rs| hltb::pick(rs, &name, None)).await
}

/// Tries each way of writing the name, with a pause in between, until `read` finds something useful
/// in the results. Stops at the first search that fails: "not found" is only for when all worked.
async fn first_match<T>(
    site: &mut impl Site,
    queries: &[String],
    read: impl Fn(&[Value]) -> Option<T>,
) -> Result<Option<T>, String> {
    for (n, query) in queries.iter().enumerate() {
        if n > 0 {
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        let found = read(&site.ask(query).await?);
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

async fn search<T>(
    busy: State<'_, Busy>,
    searcher: State<'_, Searcher>,
    name: &str,
    read: impl Fn(&[Value]) -> Option<T>,
) -> Result<Option<T>, String> {
    if busy.0.load(Ordering::SeqCst) {
        return Err("espere a atualização da biblioteca terminar".into());
    }
    let mut held = searcher.0.lock().await;
    if held.is_none() {
        *held = Some(hltb::Client::new()?);
    }
    let client = held.as_mut().ok_or("sem cliente de busca")?;
    first_match(&mut Quick(client), &hltb::queries(name), read).await
}

#[tauri::command]
fn backup_dir(app: AppHandle) -> Result<Option<PathBuf>, String> {
    Ok(read_json::<Config>(&data_dir(&app)?.join("config.json")).backup_dir)
}

/// A file dialog attached to the main window, so it never opens behind it.
fn file_dialog(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let d = app.dialog().file();
    match app.get_webview_window("main") {
        Some(w) => d.set_parent(&w),
        None => d,
    }
}

/// Asks for the backup folder and makes the first copy there. None when the user cancels.
#[tauri::command]
async fn choose_backup_dir(app: AppHandle, lock: State<'_, MarksLock>) -> Result<Option<PathBuf>, String> {
    let Some(picked) = file_dialog(&app).set_title("Pasta para a cópia de segurança").blocking_pick_folder() else {
        return Ok(None);
    };
    let dest = picked.into_path().map_err(|e| e.to_string())?;
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    let dir = data_dir(&app)?;
    marks::backup(&dest, &marks::load(&dir)?, today())?;
    write_json(&dir.join("config.json"), &Config { backup_dir: Some(dest.clone()) })?;
    Ok(Some(dest))
}

#[tauri::command]
fn stop_backup(app: AppHandle) -> Result<(), String> {
    write_json(&data_dir(&app)?.join("config.json"), &Config::default())
}

/// Saves the marks to a file the user picks. None when the user cancels.
#[tauri::command]
async fn export_marks(app: AppHandle, lock: State<'_, MarksLock>) -> Result<Option<PathBuf>, String> {
    let picked = file_dialog(&app).add_filter("Estante", &["json"]).set_file_name("minha-estante.json").blocking_save_file();
    let Some(picked) = picked else { return Ok(None) };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    marks::write(&path, &marks::load(&data_dir(&app)?)?)?;
    Ok(Some(path))
}

#[derive(Serialize)]
struct Imported {
    jogos: usize,
    aviso: Option<String>,
}

/// Merges a file made by export or backup. None when the user cancels.
#[tauri::command]
async fn import_marks(app: AppHandle, lock: State<'_, MarksLock>) -> Result<Option<Imported>, String> {
    let Some(picked) = file_dialog(&app).add_filter("Estante", &["json"]).blocking_pick_file() else {
        return Ok(None);
    };
    let bytes = std::fs::read(picked.into_path().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    let dir = data_dir(&app)?;
    let jogos = marks::import(&dir, &bytes)?;
    let aviso = run_backup(&dir, &marks::load(&dir)?).err();
    Ok(Some(Imported { jogos, aviso }))
}

/// The version waiting on GitHub, or none when this one is the latest.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    let up = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(up.map(|u| u.version))
}

/// Downloads the new version, checks its signature and runs the installer, which reopens the app.
#[tauri::command]
async fn install_update(app: AppHandle, busy: State<'_, Busy>) -> Result<(), String> {
    if busy.0.load(Ordering::SeqCst) {
        return Err("espere a atualização da biblioteca terminar".into());
    }
    let up = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let up = up.ok_or("o app já está na versão mais nova")?;
    let mut done = 0;
    up.download_and_install(
        |n, total| {
            done += n;
            say(&app, "Baixando a versão nova (KB)", done / 1024, total.unwrap_or(0) as usize / 1024);
        },
        || say(&app, "Instalando a versão nova", 0, 0),
    )
    .await
    .map_err(|e| e.to_string())?;
    app.restart();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Busy(AtomicBool::new(false)))
        .manage(MarksLock(Mutex::new(())))
        .manage(Searcher(tokio::sync::Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            load_games,
            refresh,
            play,
            get_marks,
            set_mark,
            get_times,
            set_time,
            search_times,
            time_of,
            steam_stamp,
            check_owned,
            cover,
            backup_dir,
            choose_backup_dir,
            stop_backup,
            export_marks,
            import_marks,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the date for the test below, which gives it another time zone.
    #[test]
    fn prints_today() {
        println!("today={:?}", today());
    }

    #[test]
    #[cfg(unix)] // Windows ignores TZ
    fn the_copy_has_the_date_of_this_pc_and_not_the_utc_one() {
        let date = |tz| {
            let me = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tests::prints_today", "--nocapture"])
                .env("TZ", tz)
                .output()
                .unwrap();
            String::from_utf8(me.stdout).unwrap().split_once("today=").unwrap().1.lines().next().unwrap().to_string()
        };
        // 25 hours apart: never the same day
        assert_ne!(date("XXX+12"), date("XXX-13"));
    }

    #[test]
    fn a_refresh_by_itself_only_searches_the_games_that_just_arrived() {
        let game = |id| steam::Game { id, name: String::new(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0 };
        let games = [game(10), game(20), game(30)];
        let times = Times::from([("10".into(), Some(hltb::Entry::default()))]); // searched, and the site doesn't have it
        let before = HashSet::from([10, 20]); // the search for 20 failed, and 30 has just arrived
        let ids = |alone| to_search(&games, &times, &before, alone).iter().map(|g| g.id).collect::<Vec<_>>();
        assert_eq!(ids(false), [20, 30]);
        assert_eq!(ids(true), [30]);
    }

    #[test]
    fn what_the_old_search_did_not_find_is_searched_once_more() {
        let game = |id| steam::Game { id, name: String::new(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0 };
        let games = [game(10), game(20)];
        // the way each version writes "not found" in hltb.json
        let old: Times = serde_json::from_str(r#"{"10": null, "20": {"hltb_id": 7, "hltb_name": "Jogo", "sim": 1.0}}"#).unwrap();
        let before = HashSet::from([10, 20]);
        let ids = |times: &Times, alone| to_search(&games, times, &before, alone).iter().map(|g| g.id).collect::<Vec<_>>();
        assert_eq!(ids(&old, false), [10]);
        assert!(ids(&old, true).is_empty()); // not when it starts by itself
        let mut new = old.clone();
        new.insert("10".into(), Some(hltb::Entry::default()));
        let read: Times = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert!(ids(&read, false).is_empty());
    }

    /// Finds "b", fails for "broken" and has nothing else.
    #[derive(Default)]
    struct Fake {
        asked: Vec<String>,
    }

    impl Site for Fake {
        async fn ask(&mut self, query: &str) -> Result<Vec<Value>, String> {
            self.asked.push(query.into());
            match query {
                "b" => Ok(vec![json!("B")]),
                "broken" => Err("HTTP 429".into()),
                _ => Ok(vec![]),
            }
        }
    }

    /// The answer for these names, and the ones that were really searched for.
    fn matched(queries: &[&str]) -> (Result<Option<String>, String>, Vec<String>) {
        let queries: Vec<_> = queries.iter().map(|q| q.to_string()).collect();
        let mut site = Fake::default();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let out = rt.block_on(first_match(&mut site, &queries, |rs| rs.first()?.as_str().map(str::to_string)));
        (out, site.asked)
    }

    #[test]
    fn tries_the_next_way_of_writing_the_name_only_when_the_last_found_nothing() {
        let (found, asked) = matched(&["a", "b", "c"]);
        assert_eq!(found, Ok(Some("B".into())));
        assert_eq!(asked, ["a", "b"]);
        assert_eq!(matched(&["a", "c"]).0, Ok(None));
    }

    #[test]
    fn a_search_that_failed_is_not_the_same_as_not_found() {
        let (found, asked) = matched(&["a", "broken", "b"]);
        assert_eq!(found, Err("HTTP 429".into()));
        assert_eq!(asked, ["a", "broken"]);
    }
}
