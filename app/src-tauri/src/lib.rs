mod classify;
mod hltb;
mod marks;
mod steam;

use marks::{Mark, Marks, Shelf, Time};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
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
#[tauri::command]
async fn refresh(app: AppHandle, busy: State<'_, Busy>) -> Result<Value, String> {
    if busy.0.swap(true, Ordering::SeqCst) {
        return Err("Uma atualização já está em andamento.".into());
    }
    let out = run_refresh(&app).await;
    busy.0.store(false, Ordering::SeqCst);
    out
}

async fn run_refresh(app: &AppHandle) -> Result<Value, String> {
    let dir = data_dir(app)?;
    say(app, "Lendo o cache da Steam", 0, 0);
    let tags = tag_names(&dir).await?;
    let games = tauri::async_runtime::spawn_blocking(move || {
        let s = steam::steam_path()?;
        steam::read_library(&s, &tags)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cache_path = dir.join("hltb.json");
    let mut cache: BTreeMap<String, Option<hltb::Entry>> = read_json(&cache_path);
    cache.retain(|_, v| !v.as_ref().is_some_and(|e| e.error == Some(true)));
    let todo: Vec<&steam::Game> = games.iter().filter(|g| !cache.contains_key(&g.id.to_string())).collect();
    if !todo.is_empty() {
        let mut client = hltb::Client::new()?;
        let total = todo.len();
        for (n, g) in todo.iter().enumerate() {
            say(app, "Buscando duração dos jogos novos", n, total);
            let query = hltb::clean(&g.name);
            let mut wait = 15;
            let mut found = None;
            for _ in 0..5 {
                match client.search(&query).await {
                    Ok(rs) => {
                        found = Some(hltb::pick(&rs, &g.name, g.year));
                        break;
                    }
                    Err(hltb::SearchError::Fatal(e)) => {
                        say(app, &format!("Resposta estranha do HowLongToBeat ({e}); pulando {}", g.name), n, total);
                        break;
                    }
                    Err(hltb::SearchError::Retry(e)) => {
                        say(app, &format!("O HowLongToBeat pediu uma pausa ({e}); tentando de novo"), n, total);
                        tokio::time::sleep(Duration::from_secs(wait)).await;
                        wait *= 2;
                    }
                }
            }
            // a game that kept failing is left out of the cache, so the next refresh tries it again
            if let Some(e) = found {
                cache.insert(g.id.to_string(), e);
            }
            if (n + 1) % 25 == 0 {
                write_json(&cache_path, &cache)?;
            }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        write_json(&cache_path, &cache)?;
    }

    say(app, "Gerando os dados", 0, 0);
    let rows: Vec<_> = games
        .iter()
        .map(|g| classify::row(g, cache.get(&g.id.to_string()).and_then(|e| e.as_ref())))
        .collect();
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let data = json!({ "styles": classify::styles_json(), "updated_ts": ts, "games": rows });
    write_json(&dir.join("games.json"), &data)?;
    Ok(data)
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

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Copies the marks to the user's backup folder, if there is one.
fn run_backup(dir: &PathBuf, shelf: &Shelf) -> Result<(), String> {
    match read_json::<Config>(&dir.join("config.json")).backup_dir {
        Some(dest) => marks::backup(&dest, shelf, steam::ymd(now())).map(|_| ()),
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
    if busy.0.load(Ordering::SeqCst) {
        return Err("espere a atualização da biblioteca terminar".into());
    }
    let mut held = searcher.0.lock().await;
    if held.is_none() {
        *held = Some(hltb::Client::new()?);
    }
    let client = held.as_mut().ok_or("sem cliente de busca")?;
    for (n, query) in hltb::queries(&name).iter().enumerate() {
        if n > 0 {
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        let found = search_once(client, query).await?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

async fn search_once(client: &mut hltb::Client, query: &str) -> Result<Vec<hltb::Found>, String> {
    let mut last = String::new();
    // the first failure may be just an expired token
    for wait in [0, 2] {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        match client.search(query).await {
            Ok(rs) => return Ok(hltb::found(&rs)),
            Err(hltb::SearchError::Retry(e) | hltb::SearchError::Fatal(e)) => last = e,
        }
    }
    Err(format!("o HowLongToBeat não respondeu ({last}); tente de novo daqui a pouco"))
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
    marks::backup(&dest, &marks::load(&dir)?, steam::ymd(now()))?;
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
