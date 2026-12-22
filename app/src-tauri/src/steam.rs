//! Reads the local Steam client cache: which games are in the library (own licenses and
//! Steam Family), their tags, genres, Metacritic score and the user's playtime.
//! No API key and no sign-in: everything comes from files the Steam client keeps on disk.

use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A value from Steam's KeyValues format (binary or text).
#[derive(Debug, Clone)]
pub enum Kv {
    Map(BTreeMap<String, Kv>),
    Str(String),
    Int(i64),
    Float(f32),
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&Kv> {
        match self {
            Kv::Map(m) => m.get(key).or_else(|| {
                m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
            }),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<String> {
        match self {
            Kv::Str(s) => Some(s.clone()),
            Kv::Int(i) => Some(i.to_string()),
            Kv::Float(f) => Some(f.to_string()),
            Kv::Map(_) => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Kv::Int(i) => Some(*i),
            Kv::Str(s) => s.trim().parse().ok(),
            Kv::Float(f) => Some(*f as i64),
            Kv::Map(_) => None,
        }
    }
    /// The values of a map whose keys are "0", "1", ... in numeric order.
    pub fn list(&self) -> Vec<&Kv> {
        match self {
            Kv::Map(m) => {
                let mut v: Vec<(i64, &Kv)> = m.iter().filter_map(|(k, v)| k.parse().ok().map(|n| (n, v))).collect();
                v.sort_by_key(|(n, _)| *n);
                v.into_iter().map(|(_, v)| v).collect()
            }
            _ => vec![],
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.p).ok_or("fim inesperado do arquivo")?;
        self.p += 1;
        Ok(v)
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let s = self.b.get(self.p..self.p + N).ok_or("fim inesperado do arquivo")?;
        self.p += N;
        Ok(s.try_into().unwrap())
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take::<4>()?))
    }
    fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_le_bytes(self.take::<8>()?))
    }
    fn cstr(&mut self) -> Result<String, String> {
        let end = self.b[self.p..].iter().position(|&c| c == 0).ok_or("texto sem fim")? + self.p;
        let s = String::from_utf8_lossy(&self.b[self.p..end]).into_owned();
        self.p = end + 1;
        Ok(s)
    }
    fn skip(&mut self, n: usize) {
        self.p += n;
    }

    /// Binary KeyValues. `keys` is the string table of appinfo v29, or None for inline keys.
    fn bvdf(&mut self, keys: Option<&[String]>) -> Result<BTreeMap<String, Kv>, String> {
        let mut out = BTreeMap::new();
        loop {
            let t = self.u8()?;
            if t == 0x08 {
                return Ok(out);
            }
            let k = match keys {
                Some(table) => {
                    let i = self.u32()? as usize;
                    table.get(i).cloned().ok_or("chave fora da tabela")?
                }
                None => self.cstr()?,
            };
            let v = match t {
                0x00 => Kv::Map(self.bvdf(keys)?),
                0x01 => Kv::Str(self.cstr()?),
                0x02 => Kv::Int(i32::from_le_bytes(self.take::<4>()?) as i64),
                0x03 => Kv::Float(f32::from_le_bytes(self.take::<4>()?)),
                0x07 | 0x0A => Kv::Int(self.i64()?),
                other => return Err(format!("tipo {other} desconhecido na posição {}", self.p)),
            };
            out.insert(k, v);
        }
    }
}

/// The apps the client knows about: app id -> its "appinfo" section (common, extended, ...).
/// Clients since December 2026 split the cache into appcache/appinfo/appinfo_00..ff.vdf (v42);
/// older ones keep a single appcache/appinfo.vdf (v28/v29).
pub fn read_appinfo(steam: &Path) -> Result<HashMap<u32, Kv>, String> {
    let single = steam.join("appcache/appinfo.vdf");
    let dir = steam.join("appcache/appinfo");
    if dir.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("não consegui ler {}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("appinfo_") && n.ends_with(".vdf")))
            .collect();
        files.sort();
        if !files.is_empty() {
            let mut all = HashMap::new();
            for f in files {
                all.extend(parse_appinfo_shard(&f)?);
            }
            return Ok(all);
        }
    }
    parse_appinfo(&single)
}

/// One shard of the v42 cache: a header, a table of entries (app id, offset, size, length of the
/// rest, ...; usually 80 bytes), a string table, then each
/// app's data (a 20-byte hash followed by binary KeyValues whose keys index the string table).
pub fn parse_appinfo_shard(path: &Path) -> Result<HashMap<u32, Kv>, String> {
    let buf = std::fs::read(path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
    let mut r = Reader { b: &buf, p: 0 };
    let magic = r.u32()?;
    if magic != 0x0756_442A {
        return Err(format!("formato desconhecido em {} ({magic:#x})", path.display()));
    }
    let _universe = r.u32()?;
    let _shard = r.u32()?;
    let _shards = r.u32()?;
    let count = r.u32()? as usize;
    let table_size = r.u32()? as usize;
    let nstrings = r.u32()? as usize;
    let string_bytes = r.u32()? as usize;
    const TABLE: usize = 0x2c;
    let strings_at = TABLE + table_size;
    let mut t = Reader { b: &buf, p: strings_at };
    let mut keys = Vec::with_capacity(nstrings);
    for _ in 0..nstrings {
        keys.push(t.cstr()?);
    }
    let base = strings_at + string_bytes;
    let mut apps = HashMap::new();
    let mut e = Reader { b: &buf[..strings_at], p: TABLE };
    for _ in 0..count {
        let appid = e.u32()?;
        let off = e.u32()? as usize;
        let size = e.u32()? as usize;
        let rest = e.u32()? as usize; // usually 64 (an 80-byte entry), but not always
        e.skip(rest);
        let start = base + off;
        if start + size > buf.len() || size < 21 {
            return Err(format!("dados fora do arquivo em {}", path.display()));
        }
        let mut d = Reader { b: &buf[..start + size], p: start + 20 };
        let mut data = d.bvdf(Some(&keys))?;
        let v = data.remove("appinfo").unwrap_or(Kv::Map(data));
        apps.insert(appid, v);
    }
    Ok(apps)
}

/// appcache/appinfo.vdf (v28/v29): app id -> its "appinfo" section.
pub fn parse_appinfo(path: &Path) -> Result<HashMap<u32, Kv>, String> {
    let buf = std::fs::read(path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
    let mut r = Reader { b: &buf, p: 0 };
    let magic = r.u32()?;
    let _universe = r.u32()?;
    let mut table: Option<Vec<String>> = None;
    if magic == 0x0756_4429 {
        // v29: keys live in a string table at the end of the file
        let off = r.i64()? as usize;
        let mut t = Reader { b: &buf, p: off };
        let n = t.u32()?;
        let mut keys = Vec::with_capacity(n as usize);
        for _ in 0..n {
            keys.push(t.cstr()?);
        }
        table = Some(keys);
    } else if magic != 0x0756_4428 {
        return Err(format!("formato de appinfo.vdf desconhecido ({magic:#x})"));
    }
    let mut apps = HashMap::new();
    loop {
        let appid = r.u32()?;
        if appid == 0 {
            break;
        }
        let size = r.u32()? as usize;
        let end = r.p + size;
        // info state, last updated, pics token, sha1, change number, binary sha1
        r.skip(4 + 4 + 8 + 20 + 4 + 20);
        let mut data = r.bvdf(table.as_deref())?;
        let v = data.remove("appinfo").unwrap_or(Kv::Map(data));
        apps.insert(appid, v);
        r.p = end;
    }
    Ok(apps)
}

/// appcache/packageinfo.vdf: every app id that one of the licenses grants.
pub fn parse_package_apps(path: &Path) -> Result<HashSet<u32>, String> {
    let buf = std::fs::read(path).map_err(|e| format!("não consegui ler {}: {e}", path.display()))?;
    let mut r = Reader { b: &buf, p: 0 };
    let magic = r.u32()?;
    let _universe = r.u32()?;
    let mut ids = HashSet::new();
    loop {
        let pid = r.u32()?;
        if pid == 0xFFFF_FFFF {
            break;
        }
        r.skip(20 + 4); // sha1, change number
        if magic != 0x0656_5527 {
            r.skip(8); // pics token (v28+)
        }
        let data = Kv::Map(r.bvdf(None)?);
        let pkg = data.get(&pid.to_string()).cloned().unwrap_or(data);
        if let Some(a) = pkg.get("appids") {
            for v in a.list() {
                if let Some(n) = v.int() {
                    ids.insert(n as u32);
                }
            }
        }
    }
    Ok(ids)
}

/// Text KeyValues (localconfig.vdf, loginusers.vdf).
pub fn parse_text_vdf(s: &str) -> Kv {
    let re = Regex::new(r#""((?:[^"\\]|\\.)*)"|([{}])"#).unwrap();
    let toks: Vec<(Option<String>, bool, bool)> = re
        .captures_iter(s)
        .map(|c| match c.get(1) {
            Some(q) => (Some(q.as_str().to_string()), false, false),
            None => (None, c.get(2).unwrap().as_str() == "{", c.get(2).unwrap().as_str() == "}"),
        })
        .collect();
    fn parse(t: &[(Option<String>, bool, bool)], mut i: usize) -> (BTreeMap<String, Kv>, usize) {
        let mut out = BTreeMap::new();
        while i < t.len() {
            if t[i].2 {
                return (out, i + 1);
            }
            let k = t[i].0.clone().unwrap_or_default();
            i += 1;
            if i >= t.len() {
                break;
            }
            if t[i].1 {
                let (v, j) = parse(t, i + 1);
                out.insert(k, Kv::Map(v));
                i = j;
            } else {
                out.insert(k, Kv::Str(t[i].0.clone().unwrap_or_default()));
                i += 1;
            }
        }
        (out, i)
    }
    Kv::Map(parse(&toks, 0).0)
}

const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// The Steam install folder: STEAM_PATH, the registry, or the usual places.
pub fn steam_path() -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("STEAM_PATH") {
        return Ok(PathBuf::from(p));
    }
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(k) = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(p) = k.get_value::<String, _>("SteamPath") {
                return Ok(PathBuf::from(p));
            }
        }
    }
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    for p in [
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        Path::new(&home).join(".steam/steam"),
        Path::new(&home).join("Library/Application Support/Steam"),
    ] {
        if p.is_dir() {
            return Ok(p);
        }
    }
    Err("Não encontrei a Steam neste computador.".into())
}

/// The most recently signed-in account, as its folder name under userdata.
pub fn account_id(steam: &Path) -> Result<String, String> {
    if let Ok(a) = std::env::var("STEAM_ACCOUNT") {
        return Ok(a);
    }
    if let Ok(txt) = std::fs::read_to_string(steam.join("config/loginusers.vdf")) {
        if let Some(Kv::Map(users)) = parse_text_vdf(&txt).get("users").cloned() {
            for (sid, u) in &users {
                if u.get("MostRecent").and_then(|v| v.int()) == Some(1) {
                    if let Ok(n) = sid.parse::<u64>() {
                        return Ok((n - STEAM_ID64_BASE).to_string());
                    }
                }
            }
        }
    }
    let users: Vec<String> = std::fs::read_dir(steam.join("userdata"))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n != "0" && n.chars().all(|c| c.is_ascii_digit()))
        .collect();
    if users.len() == 1 {
        return Ok(users[0].clone());
    }
    Err("Há mais de uma conta Steam neste PC: defina a variável STEAM_ACCOUNT.".into())
}

fn playtimes(steam: &Path, account: &str) -> HashMap<u32, i64> {
    let p = steam.join("userdata").join(account).join("config/localconfig.vdf");
    let Ok(bytes) = std::fs::read(&p) else { return HashMap::new() };
    let v = parse_text_vdf(&String::from_utf8_lossy(&bytes));
    let apps = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]
        .iter()
        .try_fold(&v, |acc, k| acc.get(k));
    let mut out = HashMap::new();
    if let Some(Kv::Map(m)) = apps {
        for (k, a) in m {
            if let (Ok(id), Some(pt)) = (k.parse::<u32>(), a.get("Playtime").and_then(|x| x.int())) {
                out.insert(id, pt);
            }
        }
    }
    out
}

/// Year, month and day of a Unix timestamp (UTC), without a date library.
pub fn ymd(ts: i64) -> (i32, u32, u32) {
    let days = ts.div_euclid(86_400);
    // civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((if m <= 2 { y + 1 } else { y }) as i32, m as u32, d as u32)
}

fn year_of(ts: i64) -> i32 {
    ymd(ts).0
}

#[derive(Debug, Clone)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub tags: Vec<String>,
    pub mc: Option<i64>,
    pub steam_pct: Option<i64>,
    pub year: Option<i32>,
    pub played_min: i64,
}

/// Every game in the library: licenses known to this client (own and Steam Family) that the
/// library has shown, without demos, test servers and soundtracks.
pub fn read_library(steam: &Path, tag_names: &HashMap<i64, String>) -> Result<Vec<Game>, String> {
    let account = account_id(steam)?;
    let apps = read_appinfo(steam)?;
    let licensed = parse_package_apps(&steam.join("appcache/packageinfo.vdf"))?;
    let libcache: HashSet<u32> = std::fs::read_dir(steam.join("appcache/librarycache"))
        .map_err(|e| format!("não consegui ler a pasta librarycache: {e}"))?
        .filter_map(|e| e.ok()?.file_name().into_string().ok()?.parse().ok())
        .collect();
    let pt = playtimes(steam, &account);
    let bad = Regex::new(
        r"(?i)(public test|test server|experimental server|dedicated server|technical test|\bbeta\b|playtest|test environment|\bPTS\b|\bsdk\b|soundtrack|benchmark)",
    )
    .unwrap();
    let mut games = Vec::new();
    for (id, info) in &apps {
        let Some(c) = info.get("common") else { continue };
        let ty = c.get("type").and_then(|v| v.str()).unwrap_or_default();
        if !ty.eq_ignore_ascii_case("game") || !licensed.contains(id) || !libcache.contains(id) {
            continue;
        }
        let name = c
            .get("name")
            .and_then(|v| v.str())
            .unwrap_or_default()
            .replace(['\u{2122}', '\u{00ae}', '\u{fffd}'], "")
            .trim()
            .to_string();
        if name.is_empty() || bad.is_match(&name) {
            continue;
        }
        let tags = c
            .get("store_tags")
            .map(|t| t.list().iter().filter_map(|v| v.int()).map(|n| tag_names.get(&n).cloned().unwrap_or(n.to_string())).take(20).collect())
            .unwrap_or_default();
        let rel = c
            .get("original_release_date")
            .and_then(|v| v.int())
            .filter(|n| *n > 0)
            .or_else(|| c.get("steam_release_date").and_then(|v| v.int()).filter(|n| *n > 0));
        let positive = |k: &str| c.get(k).and_then(|v| v.int()).filter(|n| *n > 0);
        games.push(Game {
            id: *id,
            name,
            tags,
            mc: positive("metacritic_score"),
            steam_pct: positive("review_percentage"),
            year: rel.map(year_of),
            played_min: *pt.get(id).unwrap_or(&0),
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years() {
        assert_eq!(year_of(0), 1970);
        assert_eq!(year_of(1_514_764_800), 2018); // 2018-01-01
        assert_eq!(year_of(1_514_764_799), 2017);
    }

    #[test]
    fn dates() {
        assert_eq!(ymd(0), (1970, 1, 1));
        assert_eq!(ymd(1_709_164_800), (2024, 2, 29));
        assert_eq!(ymd(1_767_225_599), (2025, 12, 31));
    }

    /// A made-up v42 shard with two games. The first entry is longer than the usual 80 bytes,
    /// as some real ones are.
    fn shard() -> Vec<u8> {
        let keys = ["appinfo", "common", "name", "metacritic_score"];
        let blob = |name: &str, score: u32| {
            let mut b = vec![0u8; 20]; // hash
            for k in [0u32, 1] {
                b.push(0);
                b.extend(k.to_le_bytes());
            }
            b.push(1);
            b.extend(2u32.to_le_bytes());
            b.extend(name.as_bytes());
            b.push(0);
            b.push(2);
            b.extend(3u32.to_le_bytes());
            b.extend(score.to_le_bytes());
            b.extend([8, 8, 8]);
            b
        };
        let blobs = [blob("Jogo Um", 91), blob("Jogo Dois", 72)];
        let (mut table, mut off) = (Vec::new(), 0u32);
        for (i, (id, rest)) in [(100u32, 66u32), (200, 64)].into_iter().enumerate() {
            let size = blobs[i].len() as u32;
            for v in [id, off, size, rest] {
                table.extend(v.to_le_bytes());
            }
            table.extend(vec![0u8; rest as usize]);
            off += size;
        }
        let strings: Vec<u8> = keys.iter().flat_map(|k| k.bytes().chain([0])).collect();
        let mut out = Vec::new();
        for v in [0x0756_442A, 1, 0, 0x100, 2, table.len() as u32, keys.len() as u32, strings.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        out.extend([0u8; 12]);
        out.extend(table);
        out.extend(strings);
        out.extend(blobs.concat());
        out
    }

    #[test]
    fn reads_v42_shards() {
        let steam = std::env::temp_dir().join(format!("estante-v42-{}", std::process::id()));
        let dir = steam.join("appcache/appinfo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("appinfo_00.vdf"), shard()).unwrap();
        let apps = read_appinfo(&steam);
        std::fs::remove_dir_all(&steam).unwrap();
        let apps = apps.unwrap();
        assert_eq!(apps.len(), 2);
        let field = |id: u32, k: &str| apps[&id].get("common").unwrap().get(k).unwrap();
        assert_eq!(field(100, "name").str().unwrap(), "Jogo Um");
        assert_eq!(field(100, "metacritic_score").int(), Some(91));
        assert_eq!(field(200, "name").str().unwrap(), "Jogo Dois");
        assert_eq!(field(200, "metacritic_score").int(), Some(72));
    }

    /// Reads the real library on this PC. Run with: cargo test -- --ignored
    #[test]
    #[ignore]
    fn reads_this_pc() {
        let games = read_library(&steam_path().unwrap(), &HashMap::new()).unwrap();
        println!("{} jogos", games.len());
        assert!(!games.is_empty());
    }

    #[test]
    fn text_vdf() {
        let v = parse_text_vdf(r#""a" { "b" "1" "c" { "d" "x\"y" } }"#);
        assert_eq!(v.get("a").unwrap().get("b").unwrap().int(), Some(1));
        assert_eq!(v.get("a").unwrap().get("c").unwrap().get("d").unwrap().str().unwrap(), r#"x\"y"#);
    }
}
