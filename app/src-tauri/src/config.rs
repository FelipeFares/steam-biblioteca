//! What the user chose in "Configurações" (config.json). Empty means: let the app find out.

use crate::{read_json, write_json};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    pub backup_dir: Option<PathBuf>,
    pub steam_dir: Option<PathBuf>,
    /// the account's folder name under Steam/userdata
    pub account: Option<String>,
    /// more time between the searches on HowLongToBeat
    pub slow: bool,
}

pub fn load(dir: &Path) -> Config {
    read_json(&dir.join("config.json"))
}

/// Changes one choice and keeps the others.
pub fn change(dir: &Path, f: impl FnOnce(&mut Config)) -> Result<(), String> {
    static WRITING: Mutex<()> = Mutex::new(());
    let _held = WRITING.lock().map_err(|e| e.to_string())?;
    let mut c = load(dir);
    f(&mut c);
    write_json(&dir.join("config.json"), &c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_choice_does_not_undo_the_others() {
        let dir = std::env::temp_dir().join(format!("estante-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // as the versions up to 0.6.4 wrote it
        std::fs::write(dir.join("config.json"), r#"{"backup_dir":"/copia"}"#).unwrap();
        change(&dir, |c| c.account = Some("7".into())).unwrap();
        change(&dir, |c| c.slow = true).unwrap();
        change(&dir, |c| c.steam_dir = Some("/steam".into())).unwrap();
        let all = Config { backup_dir: Some("/copia".into()), steam_dir: Some("/steam".into()), account: Some("7".into()), slow: true };
        assert_eq!(load(&dir), all);
        change(&dir, |c| c.backup_dir = None).unwrap();
        assert_eq!(load(&dir), Config { backup_dir: None, ..all });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
