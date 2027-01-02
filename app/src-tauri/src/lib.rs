mod arrivals;
mod classify;
mod config;
mod erro;
mod hltb;
mod lojas;
mod marks;
mod owned;
mod planilha;
mod proton;
mod steam;

use erro::why;
use marks::{Mark, Marks, Shelf, Time};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Tells a running refresh that the Steam folder or the account is another one.
struct Changed(tokio::sync::watch::Sender<()>);

#[derive(Serialize, Clone)]
struct Progress {
    etapa: String,
    feito: usize,
    total: usize,
    /// Goes after the numbers, when there is more to tell.
    dica: &'static str,
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let d = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&d).map_err(|e| format!("não consegui criar a pasta {}: {}", d.display(), why(&e)))?;
    Ok(d)
}

fn read_json<T: serde::de::DeserializeOwned + Default>(p: &PathBuf) -> T {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Writes through a temporary file, so a crash never leaves half a file behind.
fn write_json<T: Serialize>(p: &PathBuf, v: &T) -> Result<(), String> {
    let tmp = p.with_extension("tmp");
    let bytes = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    let failed = |e| format!("não consegui gravar {}: {}", p.display(), why(&e));
    std::fs::write(&tmp, bytes).map_err(failed)?;
    std::fs::rename(&tmp, p).map_err(failed)
}

fn say(app: &AppHandle, etapa: &str, feito: usize, total: usize) {
    let _ = app.emit("progresso", Progress { etapa: etapa.into(), feito, total, dica: "" });
}

/// The search for the times, at the game `n`: the library comes first, and then the games that only the
/// other stores have, each part with its own count.
fn searching(n: usize, library: usize, total: usize) -> Progress {
    let (etapa, feito, total) = if n < library {
        ("Buscando a duração dos jogos", n, library)
    } else {
        ("Buscando a duração dos jogos da Epic e da GOG", n - library, total - library)
    };
    // a few games that have just arrived end before anyone reads this
    let dica = if total > BATCH { ". É só na primeira vez; se fechar, continua de onde parou." } else { "" };
    Progress { etapa: etapa.into(), feito, total, dica }
}

/// The games as last built, or null before the first refresh.
#[tauri::command]
fn load_games(app: AppHandle) -> Result<Value, String> {
    let p = data_dir(&app)?.join("games.json");
    Ok(std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null))
}

/// The library as it was last saved: just the number and the name of each game.
#[derive(Deserialize, Default)]
struct Saved {
    games: Vec<owned::Owned>,
    /// the Steam folder it came from (none up to 0.6.4)
    #[serde(default)]
    pasta: Option<PathBuf>,
}

fn saved(dir: &Path) -> Saved {
    read_json(&dir.join("games.json"))
}

/// Steam's folder: the one the user chose, or the one found on this PC.
fn steam_dir(app: &AppHandle) -> Result<PathBuf, String> {
    steam::steam_path(config::load(&data_dir(app)?).steam_dir.as_deref())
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

/// The Steam library, to find in it the games of the other stores.
struct Twins {
    years: HashMap<u32, Option<i32>>,
    names: owned::Index<u32>,
}

impl Twins {
    fn new<'a>(library: impl Iterator<Item = (&'a str, u32, Option<i32>)> + Clone) -> Self {
        Twins { years: library.clone().map(|(_, id, year)| (id, year)).collect(), names: owned::Index::new(library.map(|(name, id, _)| (name, id))) }
    }

    fn find(&self, g: &lojas::Game) -> Option<u32> {
        // "Jogo Classic Complete", from 1997, is not the one of 2013 with the same name. The other way
        // around is a new edition of an old game: "Definitive", "Remastered".
        let remade = |id| matches!((g.y, self.years.get(&id)), (Some(there), Some(Some(here))) if here - there >= 3);
        // what the store itself says comes before the names
        let by_name = |name: &str| {
            let (same, edition) = self.names.find(name);
            same.into_iter().chain(edition.into_iter().filter(|id| !remade(*id)))
        };
        // "DOOM (2016)" is the DOOM that Steam has only if that one is from 2016 too
        let by_year = || owned::with_year(&g.n).and_then(|(name, year)| by_name(name).find(|id| self.years[id] == Some(year)));
        g.steam.iter().copied().find(|id| self.years.contains_key(id)).or_else(|| by_name(&g.n).next()).or_else(by_year)
    }
}

/// The games that only the other stores have, to search for their times: one of each name.
fn only_elsewhere(known: lojas::Known, twins: &Twins) -> Vec<steam::Game> {
    let mut names = HashSet::new();
    known.into_values().flatten().filter(|g| twins.find(g).is_none() && names.insert(g.n.to_lowercase())).map(|g| g.as_steam()).collect()
}

/// Puts what a search found in the cache and on the disk, so closing the app loses nothing. One
/// that can't be written now (an antivirus may be reading the file) goes with the next.
fn keep(path: &PathBuf, cache: &mut Times, id: u32, e: hltb::Entry) {
    cache.insert(id.to_string(), Some(e));
    let _ = write_json(path, cache);
}

/// How many searches go by between two moments of showing what was found.
const BATCH: usize = 25;

async fn run_refresh(app: &AppHandle, alone: bool) -> Result<Value, String> {
    // before the choices are read: from here on, a change in them ends the search
    let mut changed = app.state::<Changed>().0.subscribe();
    let dir = data_dir(app)?;
    say(app, "Lendo o cache da Steam", 0, 0);
    let chosen = config::load(&dir);
    let steam_dir = steam::steam_path(chosen.steam_dir.as_deref())?;
    let tags = tag_names(&dir).await?;
    let (s, d) = (steam_dir.clone(), dir.clone());
    let (games, elsewhere, steam_ts) = tauri::async_runtime::spawn_blocking(move || {
        // taken first: what Steam writes in the meantime is not in this reading
        let ts = steam::licenses_time(&s);
        steam::read_library(&s, chosen.account.as_deref(), &tags).map(|games| {
            // a refresh that starts by itself is about Steam alone
            let elsewhere = if alone { vec![] } else {
                let mut known: lojas::Known = read_json(&d.join("lojas.json"));
                lojas::update(&mut known, &lojas::Places::of_this_pc());
                only_elsewhere(known, &Twins::new(games.iter().map(|g| (g.name.as_str(), g.id, g.year))))
            };
            (games, elsewhere, ts)
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    let last = saved(&dir);
    let before: HashSet<u32> = last.games.iter().map(|g| g.i).collect();
    // in another Steam folder, the games that were not in the last one did not arrive now
    let when = if last.pasta.is_some_and(|p| p != steam_dir) { 0 } else { now() as u64 };
    let seen = arrivals::update(&dir, before.iter().copied(), games.iter().map(|g| g.id), when)?;

    let out = dir.join("games.json");
    let build = |cache: &Times, pending: &HashSet<u32>| {
        let rows: Vec<_> = games
            .iter()
            .map(|g| {
                let time = cache.get(&g.id.to_string()).and_then(|e| e.as_ref());
                classify::row(g, time, seen.get(&g.id).copied()).pending(pending.contains(&g.id))
            })
            .collect();
        json!({ "styles": classify::styles_json(), "updated_ts": now(), "steam_ts": steam_ts, "pasta": steam_dir, "games": rows })
    };

    let cache_path = dir.join("hltb.json");
    let mut cache: Times = read_json(&cache_path);
    cache.retain(|_, v| !v.as_ref().is_some_and(|e| e.error == Some(true)));
    let mut todo = to_search(&games, &cache, &before, alone);
    let library = todo.len();
    todo.extend(to_search(&elsewhere, &cache, &before, alone));
    let mut left = 0;
    if !todo.is_empty() {
        // The search can take long, so the games show up before it, still without a time, and the
        // times come in little by little. `partial` tells the page that this is not the end.
        let mut pending: HashSet<u32> = todo.iter().map(|g| g.id).collect();
        let show = |cache: &Times, pending: &HashSet<u32>, partial: bool| {
            write_json(&out, &build(cache, pending))?;
            let _ = app.emit("biblioteca", partial);
            Ok::<_, String>(())
        };
        show(&cache, &pending, false)?;
        let total = todo.len();
        let at = AtomicUsize::new(0);
        let mut site = Patient {
            client: hltb::Client::new()?,
            tell: |why: String| {
                let _ = app.emit("progresso", Progress { etapa: why, dica: "", ..searching(at.load(Ordering::SeqCst), library, total) });
            },
            gap: || Duration::from_millis(if config::load(&dir).slow { SLOW_GAP } else { GAP }),
            slowed: Duration::ZERO,
            failures: 0,
        };
        let start = |n: usize| {
            at.store(n, Ordering::SeqCst);
            let _ = app.emit("progresso", searching(n, library, total));
        };
        let done = |n: usize, id: u32, e: Option<hltb::Entry>| {
            if let Some(e) = e {
                keep(&cache_path, &mut cache, id, e);
            }
            pending.remove(&id);
            if (n + 1) % BATCH == 0 && n + 1 < total {
                write_json(&cache_path, &cache)?;
                show(&cache, &pending, true)?;
            }
            Ok(())
        };
        // a change in the choices makes the page ask for another refresh, which goes on from here
        let whole = tokio::select! {
            r = search_all(&mut site, &todo, start, done) => { r?; true }
            _ = changed.changed() => false,
        };
        write_json(&cache_path, &cache)?;
        if whole {
            left = todo.iter().filter(|g| !matches!(cache.get(&g.id.to_string()), Some(Some(_)))).count();
        }
    }

    say(app, "Gerando os dados", 0, 0);
    let mut data = build(&cache, &HashSet::new());
    write_json(&out, &data)?;
    data["faltam"] = json!(left);
    Ok(data)
}

/// Searches the time of each game. One that fails stays out, so the next refresh tries it again;
/// after a few in a row the site is not answering, and insisting would only bother it.
async fn search_all(
    site: &mut impl Site,
    todo: &[&steam::Game],
    start: impl Fn(usize),
    mut done: impl FnMut(usize, u32, Option<hltb::Entry>) -> Result<(), String>,
) -> Result<(), String> {
    let mut failed = 0;
    for (n, g) in todo.iter().enumerate() {
        start(n);
        let found = first_match(site, &hltb::library_queries(&g.name), |rs| hltb::pick(rs, &g.name, g.year)).await;
        failed = if found.is_ok() { 0 } else { failed + 1 };
        // not found: an empty entry, so it is not searched again
        done(n, g.id, found.ok().map(|e| e.unwrap_or_default()))?;
        if failed == MAX_FAILED {
            break;
        }
        tokio::time::sleep(site.gap()).await;
    }
    Ok(())
}

/// Milliseconds between two searches, and between them when the user asks to go slowly.
const GAP: u64 = 700;
const SLOW_GAP: u64 = 3000;
/// The longest gap that refusals lead to.
const MAX_GAP: Duration = Duration::from_secs(6);
/// Games in a row that fail before the search ends.
const MAX_FAILED: usize = 3;
/// Seconds to wait after each refusal.
const WAITS: [u64; 4] = [15, 30, 60, 120];

/// Where a name is searched for: HowLongToBeat, or a made-up site in the tests.
trait Site {
    fn ask(&mut self, query: &str) -> impl Future<Output = Result<Vec<Value>, String>> + Send;

    /// How long to wait between two searches.
    fn gap(&self) -> Duration {
        Duration::from_millis(GAP)
    }
}

/// One search, without trying again.
trait Source {
    fn search(&mut self, name: &str) -> impl Future<Output = Result<Vec<Value>, hltb::SearchError>> + Send;
}

impl Source for hltb::Client {
    async fn search(&mut self, name: &str) -> Result<Vec<Value>, hltb::SearchError> {
        hltb::Client::search(self, name).await
    }
}

/// The search of a refresh, which waits when the site refuses and goes slower from then on.
/// `tell` says why it is waiting.
struct Patient<C, F, G> {
    client: C,
    tell: F,
    gap: G,
    slowed: Duration,
    /// games in a row that failed: after the first, the others are not waited for
    failures: usize,
}

impl<C: Source + Send, F: Fn(String) + Send + Sync, G: Fn() -> Duration + Send + Sync> Site for Patient<C, F, G> {
    fn gap(&self) -> Duration {
        (self.gap)().max(self.slowed)
    }

    async fn ask(&mut self, query: &str) -> Result<Vec<Value>, String> {
        let mut waits = WAITS.iter().take(if self.failures == 0 { WAITS.len() } else { 0 });
        let mut renewed = false;
        let why = loop {
            let e = match self.client.search(query).await {
                Ok(rs) => {
                    self.failures = 0;
                    return Ok(rs);
                }
                Err(hltb::SearchError::Fatal(e)) => break format!("Resposta estranha do HowLongToBeat ({e})"),
                // the next search asks for a new token, and that may be all it takes
                Err(hltb::SearchError::Stale(_)) if !renewed => {
                    renewed = true;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    continue;
                }
                Err(hltb::SearchError::Stale(e) | hltb::SearchError::Retry(e)) => e,
            };
            self.slowed = (self.gap() * 2).min(MAX_GAP);
            let Some(wait) = waits.next() else { break "O HowLongToBeat não respondeu".into() };
            (self.tell)(format!("O HowLongToBeat pediu uma pausa ({e}); tentando de novo"));
            tokio::time::sleep(Duration::from_secs(*wait)).await;
        };
        self.failures += 1;
        Err(why)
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
                Err(hltb::SearchError::Retry(e) | hltb::SearchError::Stale(e) | hltb::SearchError::Fatal(e)) => last = e,
            }
        }
        Err(format!("o HowLongToBeat não respondeu ({last}); tente de novo daqui a pouco"))
    }
}

/// Set while the ratings of ProtonDB are being asked for.
struct Asking(AtomicBool);

/// The rating of each game on ProtonDB, as last known: only the ones that have one.
#[tauri::command]
fn get_proton(app: AppHandle) -> Result<BTreeMap<u32, String>, String> {
    let known: proton::Ratings = read_json(&data_dir(&app)?.join("proton.json"));
    Ok(known.into_iter().filter_map(|(id, r)| Some((id, r.tier?))).collect())
}

/// Asks ProtonDB for the ratings that are missing or old, one game at a time. The page hears
/// "proton" when there is something new. Does nothing while another one is running.
#[tauri::command]
async fn refresh_proton(app: AppHandle, asking: State<'_, Asking>) -> Result<(), String> {
    if asking.0.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let out = run_proton(&app).await;
    asking.0.store(false, Ordering::SeqCst);
    out
}

async fn run_proton(app: &AppHandle) -> Result<(), String> {
    let dir = data_dir(app)?;
    let path = dir.join("proton.json");
    let mut known: proton::Ratings = read_json(&path);
    let ids: Vec<u32> = saved(&dir).games.iter().map(|g| g.i).collect();
    let todo = proton::to_ask(&ids, &known, now());
    if todo.is_empty() {
        return Ok(());
    }
    proton::update(&mut proton::Client::new()?, &todo, &mut known, now(), |k, show| {
        write_json(&path, k)?;
        if show {
            let _ = app.emit("proton", ());
        }
        Ok(())
    })
    .await
}

/// Changes whenever Steam writes something that a refresh would read.
#[tauri::command]
async fn steam_stamp(app: AppHandle) -> Result<String, String> {
    Ok(steam::stamp(&steam_dir(&app)?))
}

/// "Já tenho?": one answer for each pasted game, in the same order.
#[tauri::command]
async fn check_owned(app: AppHandle, itens: Vec<owned::Asked>) -> Result<Vec<owned::Answer>, String> {
    let library = saved(&data_dir(&app)?).games;
    let others: lojas::Known = read_json(&data_dir(&app)?.join("lojas.json"));
    if library.is_empty() {
        return Err("a sua biblioteca ainda está sendo lida pela primeira vez".into());
    }
    let steam = steam_dir(&app);
    let work = move || {
        let ids = owned::missing(&itens, &library);
        // Steam's files take a second to read: only when some game is not in the library
        let outside = if ids.is_empty() { HashMap::new() } else { steam::outside(&steam?, &ids)? };
        let mut answers = owned::check(&itens, &library, &outside);
        let stores = owned::Index::new(others.values().flatten().map(|g| (g.n.as_str(), g.loja.clone())));
        for (a, asked) in answers.iter_mut().zip(&itens) {
            (a.lojas, a.edicoes) = stores.find(&asked.nome);
        }
        Ok(answers)
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// A game of another store and the same game in the Steam library, if it is there.
#[derive(Serialize)]
struct Other {
    #[serde(flatten)]
    jogo: lojas::Game,
    na_steam: Option<u32>,
    i: u32,
    h: Option<f64>,
    hp: Option<f64>,
    hf: Option<f64>,
    hn: Option<String>,
    mu: Option<u8>,
    /// its time is still to be searched for
    b: bool,
}

#[derive(Serialize)]
struct Others {
    jogos: Vec<Other>,
    avisos: Vec<String>,
}

/// The games of Epic and GOG: read again from their files on this PC, or as they were last seen.
#[tauri::command]
async fn other_stores(app: AppHandle) -> Result<Others, String> {
    let dir = data_dir(&app)?;
    let work = move || {
        let path = dir.join("lojas.json");
        let mut known: lojas::Known = read_json(&path);
        let old = known.clone();
        let avisos = lojas::update(&mut known, &lojas::Places::of_this_pc());
        if known != old {
            write_json(&path, &known)?;
        }
        let library = saved(&dir).games;
        let twins = Twins::new(library.iter().map(|g| (g.n.as_str(), g.i, g.y)));
        let times: Times = read_json(&dir.join("hltb.json"));
        let other = |jogo: lojas::Game| {
            let i = jogo.number();
            let time = times.get(&i.to_string()).and_then(|e| e.as_ref());
            let classify::Row { h, hp, hf, hn, mu, .. } = classify::row(&jogo.as_steam(), time, None);
            Other { na_steam: twins.find(&jogo), i, h, hp, hf, hn, mu, b: time.is_none(), jogo }
        };
        let jogos = known.into_values().flatten().map(other).collect();
        Ok(Others { jogos, avisos })
    };
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Shows the game in the program of its store.
#[tauri::command]
fn open_other(app: AppHandle, loja: String, id: String) -> Result<(), String> {
    let known: lojas::Known = read_json(&data_dir(&app)?.join("lojas.json"));
    let game = known.get(&loja).and_then(|l| l.iter().find(|g| g.id == id)).ok_or("não achei esse jogo")?;
    open::that_detached(lojas::address(game, &lojas::Places::of_this_pc())).map_err(|e| format!("não consegui abrir a loja: {}", why(&e)))
}

/// The picture of a game that Steam keeps on this PC; empty when there is none.
#[tauri::command]
async fn cover(app: AppHandle, id: u32, wide: bool) -> Result<tauri::ipc::Response, String> {
    let file = steam::cover(&steam_dir(&app)?, id, wide);
    Ok(tauri::ipc::Response::new(file.and_then(|p| std::fs::read(p).ok()).unwrap_or_default()))
}

/// Opens the game in the Steam client.
#[tauri::command]
fn play(id: u32) -> Result<(), String> {
    open::that_detached(format!("steam://rungameid/{id}")).map_err(|e| format!("não consegui abrir a Steam: {}", why(&e)))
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
    match config::load(dir).backup_dir {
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

/// Saves the dates of many games in one go. Returns a warning when they were saved but the backup failed.
#[tauri::command]
fn set_dates(app: AppHandle, lock: State<'_, MarksLock>, dates: BTreeMap<u32, Option<String>>) -> Result<Option<String>, String> {
    let _held = lock.0.lock().map_err(|e| e.to_string())?;
    let dir = data_dir(&app)?;
    let mut all = marks::load(&dir)?;
    marks::set_dates(&mut all, dates)?;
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
            tokio::time::sleep(site.gap()).await;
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

/// What the "Configurações" window shows: the choices and what the app found by itself.
#[derive(Serialize, Debug, PartialEq)]
struct Settings {
    pasta: Option<PathBuf>,
    pasta_escolhida: bool,
    /// why Steam's folder doesn't work
    erro: Option<String>,
    contas: Vec<steam::Account>,
    conta: Option<String>,
    automatica: Option<String>,
    devagar: bool,
    copia: Option<PathBuf>,
    /// what the user has to choose before the library can be read: "pasta" or "conta"
    falta: Option<&'static str>,
}

fn settings_of(c: config::Config) -> Settings {
    let found = steam::steam_path(c.steam_dir.as_deref());
    let steam = found.as_ref().ok().filter(|p| steam::is_steam(p));
    let contas = steam.map(|p| steam::accounts(p)).unwrap_or_default();
    let automatica = steam.and_then(|p| steam::automatic_account(p));
    let conta = c.account.filter(|id| contas.iter().any(|a| a.id == *id));
    let falta = match (steam, conta.as_ref().or(automatica.as_ref())) {
        (None, _) => Some("pasta"),
        (_, None) => Some("conta"),
        _ => None,
    };
    let erro = match (&found, steam) {
        (Err(e), _) => Some(e.clone()),
        (Ok(p), None) => Some(format!("Não encontrei a Steam em {}.", p.display())),
        _ => None,
    };
    Settings {
        pasta_escolhida: c.steam_dir.is_some(),
        pasta: found.ok().or(c.steam_dir),
        erro,
        contas,
        conta,
        automatica,
        devagar: c.slow,
        copia: c.backup_dir,
        falta,
    }
}

#[tauri::command]
async fn settings(app: AppHandle) -> Result<Settings, String> {
    let c = config::load(&data_dir(&app)?);
    tauri::async_runtime::spawn_blocking(|| settings_of(c)).await.map_err(|e| e.to_string())
}

/// Asks for Steam's folder. False when the user cancels.
#[tauri::command]
async fn choose_steam_dir(app: AppHandle, changed: State<'_, Changed>) -> Result<bool, String> {
    let Some(picked) = file_dialog(&app).set_title("Pasta onde a Steam está instalada").blocking_pick_folder() else {
        return Ok(false);
    };
    let p = picked.into_path().map_err(|e| e.to_string())?;
    if !steam::is_steam(&p) {
        return Err(format!("{} não parece ser a pasta da Steam. Escolha a que tem a pasta “appcache” dentro.", p.display()));
    }
    config::change(&data_dir(&app)?, |c| c.steam_dir = Some(p))?;
    changed.0.send_replace(());
    Ok(true)
}

/// Goes back to the folder that the app finds by itself.
#[tauri::command]
fn auto_steam_dir(app: AppHandle, changed: State<'_, Changed>) -> Result<(), String> {
    config::change(&data_dir(&app)?, |c| c.steam_dir = None)?;
    changed.0.send_replace(());
    Ok(())
}

/// Picks the account whose hours are read. None: the last that signed in.
#[tauri::command]
fn set_account(app: AppHandle, changed: State<'_, Changed>, id: Option<String>) -> Result<(), String> {
    config::change(&data_dir(&app)?, |c| c.account = id)?;
    changed.0.send_replace(());
    Ok(())
}

/// A running search reads this before each game, so it doesn't need to start again.
#[tauri::command]
fn set_slow(app: AppHandle, slow: bool) -> Result<(), String> {
    config::change(&data_dir(&app)?, |c| c.slow = slow)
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
    config::change(&dir, |c| c.backup_dir = Some(dest.clone()))?;
    Ok(Some(dest))
}

#[tauri::command]
fn stop_backup(app: AppHandle) -> Result<(), String> {
    config::change(&data_dir(&app)?, |c| c.backup_dir = None)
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

/// Saves the games of the list to an Excel file the user picks. None when the user cancels.
#[tauri::command]
async fn export_sheet(app: AppHandle, linhas: Vec<planilha::Line>) -> Result<Option<PathBuf>, String> {
    let bytes = planilha::build(&linhas)?;
    let (y, m, d) = today();
    let name = format!("minha-estante-{y:04}-{m:02}-{d:02}.xlsx");
    let picked = file_dialog(&app).add_filter("Planilha do Excel", &["xlsx"]).set_file_name(name).blocking_save_file();
    let Some(picked) = picked else { return Ok(None) };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("não consegui gravar {}: {}", path.display(), why(&e)))?;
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
    let bytes = std::fs::read(picked.into_path().map_err(|e| e.to_string())?).map_err(|e| format!("não consegui ler o arquivo: {}", why(&e)))?;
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
    // On the Steam Deck, the page's engine that comes in the AppImage may not get along with the video
    // driver of the system, and the window stays white. These are the safe ways; a choice already made wins.
    #[cfg(target_os = "linux")]
    for (name, value) in [("WEBKIT_DISABLE_DMABUF_RENDERER", "1"), ("GDK_BACKEND", "x11")] {
        if std::env::var_os(name).is_none() {
            std::env::set_var(name, value);
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Busy(AtomicBool::new(false)))
        .manage(Asking(AtomicBool::new(false)))
        .manage(MarksLock(Mutex::new(())))
        .manage(Changed(tokio::sync::watch::channel(()).0))
        .manage(Searcher(tokio::sync::Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            load_games,
            refresh,
            play,
            get_marks,
            set_mark,
            set_dates,
            get_times,
            set_time,
            search_times,
            time_of,
            steam_stamp,
            get_proton,
            refresh_proton,
            check_owned,
            other_stores,
            open_other,
            cover,
            settings,
            choose_steam_dir,
            auto_steam_dir,
            set_account,
            set_slow,
            choose_backup_dir,
            stop_backup,
            export_marks,
            export_sheet,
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
    fn times_are_searched_once_for_what_steam_does_not_have() {
        let game = |loja: &str, id: &str, n: &str, steam: Vec<u32>| lojas::Game { loja: loja.into(), id: id.into(), n: n.into(), steam, ..Default::default() };
        let twins = Twins::new([("Jogo Um", 1, None), ("Outro nome", 2, None), ("Refeito", 3, Some(2016)), ("Antigo", 4, Some(1993))].into_iter());
        let known = lojas::Known::from([
            ("epic".into(), vec![game("epic", "a", "JOGO UM", vec![]), game("epic", "b", "Só fora", vec![])]),
            ("gog".into(), vec![game("gog", "c", "só fora", vec![]), game("gog", "d", "Pelo número", vec![9, 2]), game("gog", "e", "Só na GOG", vec![9])]),
        ]);
        assert_eq!(twins.find(&known["gog"][1]), Some(2));
        let named = |n: &str| twins.find(&game("epic", "x", n, vec![]));
        assert_eq!((named("Refeito (2016)"), named("Antigo (2016)"), named("Refeito: Legacy Edition")), (Some(3), None, Some(3)));
        // the first game, and not the one made again years later; a newer edition of the same one
        let from = |n: &str, y| twins.find(&lojas::Game { y: Some(y), ..game("gog", "x", n, vec![]) });
        assert_eq!((from("Refeito Classic Complete", 1997), from("Refeito Classic Complete", 2014)), (None, Some(3)));
        assert_eq!((from("Antigo Remastered", 2013), from("Refeito", 1997)), (Some(4), Some(3)));
        let names: Vec<_> = only_elsewhere(known, &twins).into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["Só fora", "Só na GOG"]);
    }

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
        let game = |id| steam::Game { id, name: String::new(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0, last_played: None };
        let games = [game(10), game(20), game(30)];
        let times = Times::from([("10".into(), Some(hltb::Entry::default()))]); // searched, and the site doesn't have it
        let before = HashSet::from([10, 20]); // the search for 20 failed, and 30 has just arrived
        let ids = |alone| to_search(&games, &times, &before, alone).iter().map(|g| g.id).collect::<Vec<_>>();
        assert_eq!(ids(false), [20, 30]);
        assert_eq!(ids(true), [30]);
    }

    #[test]
    fn the_search_tells_which_games_it_is_at() {
        let line = |n, library, total| {
            let p = searching(n, library, total);
            (p.etapa.ends_with("da Epic e da GOG"), p.feito, p.total, !p.dica.is_empty())
        };
        assert_eq!(line(0, 40, 690), (false, 0, 40, true));
        assert_eq!(line(39, 40, 690), (false, 39, 40, true));
        assert_eq!(line(40, 40, 690), (true, 0, 650, true));
        assert_eq!(line(689, 40, 690), (true, 649, 650, true));
        // only one of the two, and few games
        assert_eq!(line(2, 3, 3), (false, 2, 3, false));
        assert_eq!(line(1, 0, 2), (true, 1, 2, false));
    }

    #[test]
    fn each_search_is_on_the_disk_at_once() {
        let dir = std::env::temp_dir().join(format!("estante-busca-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, mut cache) = (dir.join("hltb.json"), Times::new());
        for id in 1..=3 {
            keep(&path, &mut cache, id, hltb::Entry { main: Some(7.5), ..Default::default() });
            let disk: Times = read_json(&path);
            assert_eq!(disk.len(), id as usize);
            assert_eq!(disk[&id.to_string()].as_ref().unwrap().main, Some(7.5));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_the_old_search_did_not_find_is_searched_once_more() {
        let game = |id| steam::Game { id, name: String::new(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0, last_played: None };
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

    /// A site that gives these answers in turn, and then works.
    struct Moody {
        answers: std::collections::VecDeque<hltb::SearchError>,
        always: bool,
        asked: usize,
    }

    impl Source for Moody {
        async fn search(&mut self, _: &str) -> Result<Vec<Value>, hltb::SearchError> {
            self.asked += 1;
            if self.always {
                return Err(hltb::SearchError::Retry("HTTP 503".into()));
            }
            self.answers.pop_front().map_or(Ok(vec![]), Err)
        }
    }

    /// Searches this many games: how many asks, how long, which were settled, and the gap at the end.
    fn searched(games: u32, answers: Vec<hltb::SearchError>, always: bool) -> (usize, u64, Vec<bool>, Duration) {
        let games: Vec<_> = (0..games)
            .map(|id| steam::Game { id, name: "Jogo".into(), tags: vec![], mc: None, steam_pct: None, year: None, played_min: 0, last_played: None })
            .collect();
        let todo: Vec<_> = games.iter().collect();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        rt.block_on(async {
            let client = Moody { answers: answers.into(), always, asked: 0 };
            let gap = || Duration::from_millis(GAP);
            let mut site = Patient { client, tell: |_| (), gap, slowed: Duration::ZERO, failures: 0 };
            let (mut settled, start) = (vec![], tokio::time::Instant::now());
            let done = |_, _, e: Option<hltb::Entry>| {
                settled.push(e.is_some());
                Ok(())
            };
            search_all(&mut site, &todo, |_| (), done).await.unwrap();
            (site.client.asked, start.elapsed().as_secs(), settled, site.gap())
        })
    }

    #[test]
    fn a_site_that_is_down_ends_the_search() {
        let (asked, secs, settled, _) = searched(500, vec![], true);
        assert_eq!((asked, settled), (WAITS.len() + 1 + 2, vec![false; 3]));
        assert!(secs < 5 * 60, "{secs}");
    }

    #[test]
    fn one_game_that_fails_does_not_stop_the_others() {
        let broken = (0..5).map(|_| hltb::SearchError::Retry("HTTP 500".into())).collect();
        assert_eq!(searched(4, broken, false).2, [false, true, true, true]);
    }

    #[test]
    fn each_refusal_makes_the_search_slower() {
        let refusals = |n| (0..n).map(|_| hltb::SearchError::Retry("HTTP 403".into())).collect();
        assert_eq!(searched(3, vec![], false).3, Duration::from_millis(700));
        assert_eq!(searched(3, refusals(1), false).3, Duration::from_millis(1400));
        assert_eq!(searched(3, refusals(4), false).3, MAX_GAP);
    }

    #[test]
    fn an_expired_token_is_just_renewed() {
        let stale = || hltb::SearchError::Stale("HTTP 403".into());
        let (asked, secs, settled, gap) = searched(1, vec![stale()], false);
        assert_eq!((asked, settled, gap), (2, vec![true], Duration::from_millis(700)));
        assert!(secs < 5, "{secs}");
        // refused again with the new one: it is a refusal like any other
        assert!(searched(1, vec![stale(), stale()], false).1 >= WAITS[0]);
    }

    #[test]
    fn says_what_is_missing_to_read_the_library() {
        let dir = std::env::temp_dir().join(format!("estante-falta-{}", std::process::id()));
        let of = |account: Option<&str>| settings_of(config::Config { steam_dir: Some(dir.clone()), account: account.map(Into::into), ..Default::default() });
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((of(None).falta, of(None).pasta), (Some("pasta"), Some(dir.clone())));
        assert!(of(None).erro.is_some());
        std::fs::create_dir_all(dir.join("appcache")).unwrap();
        for id in ["5", "6"] {
            std::fs::create_dir_all(dir.join("userdata").join(id)).unwrap();
        }
        assert_eq!((of(None).falta, of(None).contas.len(), of(None).erro), (Some("conta"), 2, None));
        assert_eq!((of(Some("6")).falta, of(Some("6")).conta), (None, Some("6".into())));
        assert_eq!((of(Some("9")).falta, of(Some("9")).conta), (Some("conta"), None)); // not in this folder
        std::fs::remove_dir_all(&dir).unwrap();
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
