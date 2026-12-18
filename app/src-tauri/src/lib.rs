mod classify;
mod hltb;
mod steam;

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

/// Set while a refresh runs, so two never write the same files at once.
struct Busy(AtomicBool);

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

/// Games marked "Já joguei" (played outside Steam), by app id: where they were played.
#[tauri::command]
fn get_marks(app: AppHandle) -> Result<BTreeMap<String, String>, String> {
    Ok(read_json(&data_dir(&app)?.join("jogados.json")))
}

#[tauri::command]
fn set_mark(app: AppHandle, id: u32, onde: Option<String>) -> Result<(), String> {
    let p = data_dir(&app)?.join("jogados.json");
    let mut m: BTreeMap<String, String> = read_json(&p);
    match onde {
        Some(w) if !w.trim().is_empty() => {
            m.insert(id.to_string(), w);
        }
        _ => {
            m.remove(&id.to_string());
        }
    }
    write_json(&p, &m)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Busy(AtomicBool::new(false)))
        .invoke_handler(tauri::generate_handler![load_games, refresh, play, get_marks, set_mark])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}
