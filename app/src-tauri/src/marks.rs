//! What the user says about each game: status, where it was played and a score.
//! Lives in estante.json, apart from the data that a refresh rebuilds.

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
}

impl Mark {
    pub fn check(&self) -> Result<(), String> {
        if !STATUSES.contains(&self.status.as_str()) {
            return Err(format!("status desconhecido: {}", self.status));
        }
        if self.nota.is_some_and(|n| n > 10) {
            return Err("a nota vai de 0 a 10".into());
        }
        Ok(())
    }
}

pub type Marks = BTreeMap<u32, Mark>;

#[derive(Serialize, Deserialize)]
struct File {
    versao: u32,
    jogos: Marks,
}

pub fn parse(bytes: &[u8]) -> Result<Marks, String> {
    let f: File = serde_json::from_slice(bytes).map_err(|e| format!("o arquivo não é uma cópia da estante ({e})"))?;
    if f.versao > VERSION {
        return Err("o arquivo é de uma versão mais nova do app".into());
    }
    for (id, m) in &f.jogos {
        m.check().map_err(|e| format!("jogo {id}: {e}"))?;
    }
    Ok(f.jogos)
}

/// Writes through a temporary file, so a crash never leaves half a file behind.
pub fn write(path: &Path, marks: &Marks) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let body = serde_json::to_vec_pretty(&File { versao: VERSION, jogos: marks.clone() }).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
}

/// The saved marks. A damaged file is an error, never an empty list: saving over it would lose everything.
/// The first time, brings over the "Já joguei" marks of version 0.1.
pub fn load(dir: &Path) -> Result<Marks, String> {
    let read = |p: &Path| match std::fs::read(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("não consegui ler {}: {e}", p.display())),
    };
    if let Some(b) = read(&dir.join(FILE))? {
        return parse(&b).map_err(|e| format!("{FILE}: {e}"));
    }
    let Some(b) = read(&dir.join(OLD_FILE))? else { return Ok(Marks::new()) };
    let old: BTreeMap<u32, String> = serde_json::from_slice(&b).map_err(|e| format!("{OLD_FILE}: {e}"))?;
    let marks = old
        .into_iter()
        .map(|(id, onde)| (id, Mark { status: "joguei".into(), onde: Some(onde), nota: None }))
        .collect();
    save(dir, &marks)?;
    Ok(marks)
}

pub fn save(dir: &Path, marks: &Marks) -> Result<(), String> {
    write(&dir.join(FILE), marks)
}

/// Merges an imported file into the saved marks; the file wins where both have the game.
/// What was saved before stays in estante.antes-da-importacao.json.
pub fn import(dir: &Path, bytes: &[u8]) -> Result<usize, String> {
    let new = parse(bytes)?;
    let mut all = load(dir)?;
    write(&dir.join("estante.antes-da-importacao.json"), &all)?;
    let n = new.len();
    all.extend(new);
    save(dir, &all)?;
    Ok(n)
}

/// One copy per day in the folder the user chose, keeping the last ten.
pub fn backup(dest: &Path, marks: &Marks, (y, m, d): (i32, u32, u32)) -> Result<PathBuf, String> {
    if !dest.is_dir() {
        return Err(format!("a pasta {} não está disponível", dest.display()));
    }
    let path = dest.join(format!("{PREFIX}{y:04}-{m:02}-{d:02}.json"));
    write(&path, marks)?;
    let mut ours: Vec<PathBuf> = std::fs::read_dir(dest)
        .map_err(|e| e.to_string())?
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
        Mark { status: status.into(), onde: None, nota }
    }

    #[test]
    fn brings_over_old_marks() {
        let t = Tmp::new("migra");
        std::fs::write(t.0.join(OLD_FILE), r#"{"70":"Antes de ter Steam","501300":"PS5"}"#).unwrap();
        let m = load(&t.0).unwrap();
        assert_eq!(m[&501300], Mark { status: "joguei".into(), onde: Some("PS5".into()), nota: None });
        assert_eq!(m.len(), 2);
        // from then on only the new file counts
        std::fs::write(t.0.join(OLD_FILE), "{}").unwrap();
        assert_eq!(load(&t.0).unwrap(), m);
    }

    #[test]
    fn damaged_file_is_an_error() {
        let t = Tmp::new("quebrado");
        assert!(load(&t.0).unwrap().is_empty());
        std::fs::write(t.0.join(FILE), "{\"versao\":1,\"jog").unwrap();
        assert!(load(&t.0).is_err());
    }

    #[test]
    fn import_merges_and_keeps_a_copy() {
        let t = Tmp::new("importa");
        save(&t.0, &Marks::from([(1, mark("quero", None)), (2, mark("zerei", Some(9)))])).unwrap();
        let file = br#"{"versao":1,"jogos":{"2":{"status":"abandonei"},"3":{"status":"zerei","nota":10}}}"#;
        assert_eq!(import(&t.0, file).unwrap(), 2);
        let m = load(&t.0).unwrap();
        assert_eq!((m[&1].status.as_str(), m[&2].status.as_str(), m[&3].nota), ("quero", "abandonei", Some(10)));
        let before = parse(&std::fs::read(t.0.join("estante.antes-da-importacao.json")).unwrap()).unwrap();
        assert_eq!(before[&2], mark("zerei", Some(9)));
        for bad in [r#"{"games":[]}"#, r#"{"versao":1,"jogos":{"1":{"status":"x"}}}"#, r#"{"versao":1,"jogos":{"1":{"status":"zerei","nota":11}}}"#] {
            assert!(import(&t.0, bad.as_bytes()).is_err(), "{bad}");
        }
        assert_eq!(load(&t.0).unwrap(), m);
    }

    #[test]
    fn backup_keeps_ten_and_touches_nothing_else() {
        let t = Tmp::new("copia");
        std::fs::write(t.0.join("minha-estante-notas.json"), "x").unwrap();
        for d in 1..=12 {
            backup(&t.0, &Marks::from([(d, mark("quero", None))]), (2026, 1, d)).unwrap();
        }
        let mut n: Vec<_> = std::fs::read_dir(&t.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        n.sort();
        assert_eq!(n.len(), 11);
        assert_eq!(n[0], "minha-estante-2026-01-03.json");
        assert!(n.contains(&"minha-estante-notas.json".to_string()));
        assert!(backup(&t.0.join("sumiu"), &Marks::new(), (2026, 1, 1)).is_err());
    }
}
