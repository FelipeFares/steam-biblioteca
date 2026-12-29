//! What the user says about each game: status, where it was played, a score and corrected times.
//! Lives in estante.json, apart from the data that a refresh rebuilds.

use crate::erro::why;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FILE: &str = "estante.json";
const OLD_FILE: &str = "jogados.json";
const VERSION: u32 = 1;
const KEEP: usize = 10;
const PREFIX: &str = "minha-estante-";

/// "joguei" is what the first version's "Já joguei" became: played, without saying whether finished.
pub const STATUSES: [&str; 6] = ["quero", "jogando", "joguei", "zerei", "abandonei", "ignorar"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mark {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onde: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nota: Option<u8>,
    /// The day the game was finished or dropped, as AAAA-MM-DD; none when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quando: Option<String>,
}

impl Mark {
    pub fn check(&self) -> Result<(), String> {
        if !STATUSES.contains(&self.status.as_str()) {
            return Err(format!("status desconhecido: {}", self.status));
        }
        if self.nota.is_some_and(|n| n > 10) {
            return Err("a nota vai de 0 a 10".into());
        }
        // chrono alone would take "2026-1-2", which doesn't sort as text
        if self.quando.as_ref().is_some_and(|d| d.len() != 10 || chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err()) {
            return Err("a data precisa ser como 2026-12-31".into());
        }
        Ok(())
    }
}

pub type Marks = BTreeMap<u32, Mark>;

/// Times in hours that replace HowLongToBeat's automatic match. All empty: the game has no known time.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Time {
    /// The HowLongToBeat game the user picked; none when the hours were typed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hf: Option<f64>,
}

impl Time {
    pub fn check(&self) -> Result<(), String> {
        if [self.h, self.hp, self.hf].into_iter().flatten().any(|h| !(h > 0.0 && h <= 10_000.0)) {
            return Err("as horas precisam ser maiores que zero e no máximo 10.000".into());
        }
        Ok(())
    }
}

/// Everything the user wrote, as saved, backed up and exported.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shelf {
    pub jogos: Marks,
    pub duracoes: BTreeMap<u32, Time>,
}

#[derive(Serialize, Deserialize)]
struct File {
    versao: u32,
    jogos: Marks,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    duracoes: BTreeMap<u32, Time>,
}

pub fn parse(bytes: &[u8]) -> Result<Shelf, String> {
    let f: File = serde_json::from_slice(bytes).map_err(|e| format!("o arquivo não é uma cópia da estante ({e})"))?;
    if f.versao > VERSION {
        return Err("o arquivo é de uma versão mais nova do app".into());
    }
    for (id, m) in &f.jogos {
        m.check().map_err(|e| format!("jogo {id}: {e}"))?;
    }
    for (id, t) in &f.duracoes {
        t.check().map_err(|e| format!("jogo {id}: {e}"))?;
    }
    Ok(Shelf { jogos: f.jogos, duracoes: f.duracoes })
}

/// Writes through a temporary file, so a crash never leaves half a file behind.
pub fn write(path: &Path, shelf: &Shelf) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let file = File { versao: VERSION, jogos: shelf.jogos.clone(), duracoes: shelf.duracoes.clone() };
    let body = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| format!("não consegui gravar {}: {}", path.display(), why(&e)))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("não consegui gravar {}: {}", path.display(), why(&e)))
}

/// What was saved. A damaged file is an error, never an empty list: saving over it would lose everything.
/// The first time, brings over the "Já joguei" marks of version 0.1.
pub fn load(dir: &Path) -> Result<Shelf, String> {
    let read = |p: &Path| match std::fs::read(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("não consegui ler {}: {}", p.display(), why(&e))),
    };
    if let Some(b) = read(&dir.join(FILE))? {
        return parse(&b).map_err(|e| format!("{FILE}: {e}"));
    }
    let Some(b) = read(&dir.join(OLD_FILE))? else { return Ok(Shelf::default()) };
    let old: BTreeMap<u32, String> = serde_json::from_slice(&b).map_err(|e| format!("{OLD_FILE}: {e}"))?;
    let jogos = old
        .into_iter()
        .map(|(id, onde)| (id, Mark { status: "joguei".into(), onde: Some(onde), nota: None, quando: None }))
        .collect();
    let shelf = Shelf { jogos, ..Default::default() };
    save(dir, &shelf)?;
    Ok(shelf)
}

pub fn save(dir: &Path, shelf: &Shelf) -> Result<(), String> {
    write(&dir.join(FILE), shelf)
}

/// Changes the dates of many finished or dropped games (none takes the date out): all of them, or
/// none when one is wrong.
pub fn set_dates(all: &mut Shelf, dates: BTreeMap<u32, Option<String>>) -> Result<(), String> {
    let mut new = all.jogos.clone();
    for (id, quando) in dates {
        if let Some(m) = new.get_mut(&id).filter(|m| matches!(m.status.as_str(), "zerei" | "abandonei")) {
            m.quando = quando;
            m.check()?;
        }
    }
    all.jogos = new;
    Ok(())
}

/// Merges an imported file into what is saved; the file wins where both have the game.
/// What was saved before stays in estante.antes-da-importacao.json.
pub fn import(dir: &Path, bytes: &[u8]) -> Result<usize, String> {
    let new = parse(bytes)?;
    let mut all = load(dir)?;
    write(&dir.join("estante.antes-da-importacao.json"), &all)?;
    let n = new.jogos.keys().chain(new.duracoes.keys()).collect::<std::collections::BTreeSet<_>>().len();
    for (id, mut m) in new.jogos {
        // a copy from before the dates existed says nothing about them
        if let Some(old) = all.jogos.get(&id).filter(|o| m.quando.is_none() && o.status == m.status) {
            m.quando = old.quando.clone();
        }
        all.jogos.insert(id, m);
    }
    all.duracoes.extend(new.duracoes);
    save(dir, &all)?;
    Ok(n)
}

/// One copy per day in the folder the user chose, keeping the last ten.
pub fn backup(dest: &Path, shelf: &Shelf, (y, m, d): (i32, u32, u32)) -> Result<PathBuf, String> {
    if !dest.is_dir() {
        return Err(format!("a pasta {} não está disponível", dest.display()));
    }
    let path = dest.join(format!("{PREFIX}{y:04}-{m:02}-{d:02}.json"));
    write(&path, shelf)?;
    let mut ours: Vec<PathBuf> = std::fs::read_dir(dest)
        .map_err(|e| why(&e))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(is_backup_name))
        .collect();
    ours.sort();
    for old in ours.iter().rev().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

/// Exactly minha-estante-AAAA-MM-DD.json, so no other file in the folder is ever deleted.
fn is_backup_name(n: &str) -> bool {
    n.strip_prefix(PREFIX).and_then(|r| r.strip_suffix(".json")).is_some_and(|d| {
        d.len() == 10 && d.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("estante-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn mark(status: &str, nota: Option<u8>) -> Mark {
        Mark { status: status.into(), onde: None, nota, quando: None }
    }

    fn shelf<const N: usize>(m: [(u32, Mark); N]) -> Shelf {
        Shelf { jogos: Marks::from(m), ..Default::default() }
    }

    #[test]
    fn brings_over_old_marks() {
        let t = Tmp::new("migra");
        std::fs::write(t.0.join(OLD_FILE), r#"{"70":"Antes de ter Steam","501300":"PS5"}"#).unwrap();
        let m = load(&t.0).unwrap();
        assert_eq!(m.jogos[&501300], Mark { status: "joguei".into(), onde: Some("PS5".into()), nota: None, quando: None });
        assert_eq!(m.jogos.len(), 2);
        // from then on only the new file counts
        std::fs::write(t.0.join(OLD_FILE), "{}").unwrap();
        assert_eq!(load(&t.0).unwrap(), m);
    }

    #[test]
    fn damaged_file_is_an_error() {
        let t = Tmp::new("quebrado");
        assert!(load(&t.0).unwrap() == Shelf::default());
        std::fs::write(t.0.join(FILE), "{\"versao\":1,\"jog").unwrap();
        assert!(load(&t.0).is_err());
    }

    #[test]
    fn import_merges_and_keeps_a_copy() {
        let t = Tmp::new("importa");
        save(&t.0, &shelf([(1, mark("quero", None)), (2, mark("zerei", Some(9)))])).unwrap();
        let file = br#"{"versao":1,"jogos":{"2":{"status":"abandonei"},"3":{"status":"zerei","nota":10}},"duracoes":{"3":{"h":4.5},"9":{}}}"#;
        assert_eq!(import(&t.0, file).unwrap(), 3);
        let m = load(&t.0).unwrap();
        assert_eq!((m.jogos[&1].status.as_str(), m.jogos[&2].status.as_str(), m.jogos[&3].nota), ("quero", "abandonei", Some(10)));
        assert_eq!((m.duracoes[&3].h, &m.duracoes[&9]), (Some(4.5), &Time::default()));
        let before = parse(&std::fs::read(t.0.join("estante.antes-da-importacao.json")).unwrap()).unwrap();
        assert_eq!(before.jogos[&2], mark("zerei", Some(9)));
        for bad in [r#"{"games":[]}"#, r#"{"versao":1,"jogos":{"1":{"status":"x"}}}"#, r#"{"versao":1,"jogos":{"1":{"status":"zerei","nota":11}}}"#, r#"{"versao":1,"jogos":{},"duracoes":{"1":{"h":0}}}"#] {
            assert!(import(&t.0, bad.as_bytes()).is_err(), "{bad}");
        }
        assert_eq!(load(&t.0).unwrap(), m);
    }

    #[test]
    fn dates_are_kept() {
        let t = Tmp::new("datas");
        let dated = |status, d: &str| Mark { quando: Some(d.into()), ..mark(status, None) };
        save(&t.0, &shelf([(1, dated("zerei", "2026-12-31")), (2, dated("zerei", "2019-05-03")), (3, dated("zerei", "2020-02-29"))])).unwrap();
        // a file from a version without dates: the date stays while the status is the same
        import(&t.0, br#"{"versao":1,"jogos":{"1":{"status":"zerei","nota":8},"2":{"status":"quero"},"3":{"status":"zerei","quando":"2021-01-01"}}}"#).unwrap();
        let m = load(&t.0).unwrap().jogos;
        assert_eq!((m[&1].quando.as_deref(), m[&1].nota), (Some("2026-12-31"), Some(8)));
        assert_eq!((m[&2].quando.as_deref(), m[&3].quando.as_deref()), (None, Some("2021-01-01")));
        for bad in ["2026-02-30", "2026-1-2", "31/12/2026", "", "2026-12-31T00"] {
            assert!(dated("zerei", bad).check().is_err(), "{bad}");
        }
    }

    #[test]
    fn many_dates_go_in_at_once_or_not_at_all() {
        let mut all = shelf([(1, mark("zerei", Some(8))), (2, mark("abandonei", None)), (3, mark("quero", None))]);
        let day = |d: &str| Some(d.to_string());
        let before = all.clone();
        assert!(set_dates(&mut all, BTreeMap::from([(1, day("2019-05-03")), (2, day("2019-13-03"))])).is_err());
        assert_eq!(all, before);
        // 3 is not finished, and 9 has no mark: a date alone makes none
        set_dates(&mut all, BTreeMap::from([(1, day("2019-05-03")), (2, day("2021-02-01")), (3, day("2020-01-01")), (9, day("2020-01-01"))])).unwrap();
        assert_eq!(all.jogos[&1], Mark { quando: day("2019-05-03"), ..mark("zerei", Some(8)) });
        assert_eq!((all.jogos[&2].quando.clone(), all.jogos[&3].quando.clone(), all.jogos.len()), (day("2021-02-01"), None, 3));
        set_dates(&mut all, BTreeMap::from([(1, None), (2, None)])).unwrap();
        assert_eq!(all, before);
    }

    #[test]
    fn backup_keeps_ten_and_touches_nothing_else() {
        let t = Tmp::new("copia");
        std::fs::write(t.0.join("minha-estante-notas.json"), "x").unwrap();
        for d in 1..=12 {
            backup(&t.0, &shelf([(d, mark("quero", None))]), (2026, 1, d)).unwrap();
        }
        let mut n: Vec<_> = std::fs::read_dir(&t.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        n.sort();
        assert_eq!(n.len(), 11);
        assert_eq!(n[0], "minha-estante-2026-01-03.json");
        assert!(n.contains(&"minha-estante-notas.json".to_string()));
        assert!(backup(&t.0.join("sumiu"), &Shelf::default(), (2026, 1, 1)).is_err());
    }
}
