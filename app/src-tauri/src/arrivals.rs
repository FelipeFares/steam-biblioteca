//! When each game was first seen in the library (chegadas.json), to tell the new ones apart.
//! A game is never taken out: one that Steam forgets for a while doesn't come back as new.

use crate::{read_json, write_json};
use std::collections::BTreeMap;
use std::path::Path;

/// App id -> Unix time. Zero: it was already there the first time the app looked.
pub type Arrivals = BTreeMap<u32, u64>;

/// Adds the games never seen before. The first time everything is unknown, so nothing is new.
pub fn note(mut seen: Arrivals, ids: impl Iterator<Item = u32>, now: u64) -> Arrivals {
    let when = if seen.is_empty() { 0 } else { now };
    for id in ids {
        seen.entry(id).or_insert(when);
    }
    seen
}

/// Reads the record, adds this library to it and saves it. `before` is the library as it was last
/// time: without a record (the app came from a version that didn't keep one), those are not new.
pub fn update(
    dir: &Path,
    before: impl Iterator<Item = u32>,
    ids: impl Iterator<Item = u32>,
    now: u64,
) -> Result<Arrivals, String> {
    let p = dir.join("chegadas.json");
    let mut seen: Arrivals = read_json(&p);
    if seen.is_empty() {
        seen = note(seen, before, now);
    }
    let seen = note(seen, ids, now);
    write_json(&p, &seen)?;
    Ok(seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_new_the_first_time() {
        assert_eq!(note(Arrivals::new(), [10, 20].into_iter(), 500), Arrivals::from([(10, 0), (20, 0)]));
    }

    #[test]
    fn only_games_never_seen_are_new() {
        let seen = Arrivals::from([(10, 0), (20, 300)]);
        // 10 is gone for now, and 30 has just arrived
        let seen = note(seen, [20, 30].into_iter(), 500);
        assert_eq!(seen, Arrivals::from([(10, 0), (20, 300), (30, 500)]));
        assert_eq!(note(seen.clone(), [10, 20, 30].into_iter(), 900), seen);
    }

    #[test]
    fn keeps_the_record_on_disk() {
        let dir = std::env::temp_dir().join(format!("estante-chegadas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |before: &[u32], ids: &[u32], now| update(&dir, before.iter().copied(), ids.iter().copied(), now).unwrap();
        // the first run of this version: 30 was not in the library saved by the last one
        assert_eq!(run(&[10, 20], &[10, 20, 30], 500), Arrivals::from([(10, 0), (20, 0), (30, 500)]));
        assert_eq!(run(&[10, 20, 30], &[10, 20, 30, 40], 900)[&40], 900);
        assert_eq!(run(&[], &[10, 20, 30, 40], 950)[&30], 500);
        // a damaged record starts over from the last library, instead of calling everything new
        std::fs::write(dir.join("chegadas.json"), "{\"10\":").unwrap();
        assert_eq!(run(&[10, 20, 30, 40], &[10, 20, 30, 40], 990).values().sum::<u64>(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
        // a new install
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(run(&[], &[10, 20], 990), Arrivals::from([(10, 0), (20, 0)]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
