//! Automatic updates from GitHub: new versions of Crossbar and its engine, and settings that make single games run better.
//! Everything comes over HTTPS from the project's own releases, and a file is only used if its checksum is right.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::{Error, Read, Result}, path::{Path, PathBuf}, time::Duration};

const FEED: &str = "https://github.com/bleper2005/Crossbar/releases/latest/download/update.json";
const FILES: &str = "https://github.com/bleper2005/Crossbar/releases/download/";
const LIMIT: u64 = 200 << 20;

/// The list that comes with every release.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Feed { pub version: String, pub parts: Vec<Part>, pub games: Games }
/// One program file.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Part { /** where it belongs, see place() */ pub name: String, /** address below FILES */ pub file: String, pub sha256: String, pub size: u64 }
/// Settings of the engine per title number.
pub type Games = BTreeMap<String, Fix>;
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Fix { pub name: String, pub note: String, pub set: BTreeMap<String, String> }

/// Only these settings may be changed from outside: they decide how a game is drawn and timed, and nothing else.
const ALLOWED: [&str; 16] = ["readback_resolve", "readback_memexport", "occlusion_query", "render_target_path_d3d12", "mount_cache", "vsync", "framerate_limit", "window_offset_in_edram", "gamma_render_target_as_unorm16", "native_2x_msaa", "depth_float24_round", "depth_float24_convert_in_pixel_shader", "clear_memory_page_state", "smooth_complete_pictures", "async_shader_compilation", "protect_zero"];
fn plain(s: &str) -> bool { s.len() < 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)) }
pub fn arguments(games: &Games, title: u32) -> Vec<String> {
    games.get(&format!("{title:08X}")).into_iter().flat_map(|f| &f.set).filter(|(k, v)| ALLOWED.contains(&k.as_str()) && plain(v)).map(|(k, v)| format!("--{k}={v}")).collect()
}

/// The newest fixes: downloaded ones, or those that came with this version.
pub fn games(dir: &Path) -> Games {
    let own: Feed = serde_json::from_str(include_str!("../games.json")).unwrap_or_default();
    match fs::read_to_string(dir.join("games.json")).ok().and_then(|s| serde_json::from_str::<Feed>(&s).ok()) { Some(f) if !newer(&own.version, &f.version) => f.games, _ => own.games }
}

fn numbers(v: &str) -> Vec<u32> { v.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect() }
pub fn newer(a: &str, b: &str) -> bool { let (mut a, mut b) = (numbers(a), numbers(b)); let n = a.len().max(b.len()); a.resize(n, 0); b.resize(n, 0); a > b }
pub fn hash(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }

/// The only files an update can replace.
fn place(dir: &Path, name: &str) -> Option<PathBuf> {
    match name { "app" => Some(dir.join("Crossbar.exe")), "engine" => Some(dir.join("engine").join("Crossbar Engine.exe")), "loader" => Some(dir.join("engine").join("x360iso.exe")), "xbox" => Some(dir.join("engine").join(crate::xbox::PACK)), _ => None }
}
fn aside(p: &Path, end: &str) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(end); p.with_file_name(n) }

pub fn get(url: &str, limit: u64) -> Result<Vec<u8>> {
    // a folder instead of GitHub, for tests
    if let Some(p) = url.strip_prefix("file:") { return fs::read(p); }
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider}; let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build(); // the encryption of Windows
    let a: ureq::Agent = ureq::Agent::config_builder().https_only(true).tls_config(tls).timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(900))).user_agent(concat!("Crossbar/", env!("CARGO_PKG_VERSION"))).build().into();
    let r = a.get(url).call().map_err(Error::other)?; let mut b = vec![]; r.into_body().into_with_config().limit(limit).reader().read_to_end(&mut b)?; Ok(b)
}

pub enum Found { /** nothing new */ Same, /** only fixes for games */ Games, /** the engine for original Xbox games, ready to use */ Xbox, /** the files are ready and are put in place at the next start */ Ready(String) }

/// Looks for something new and downloads it. Nothing that is in use changes here.
pub fn check(dir: &Path, from: &str) -> Result<Found> {
    let feed = if from.is_empty() { FEED.to_string() } else { format!("{from}/update.json") }; let b = get(&feed, 4 << 20)?;
    let f: Feed = serde_json::from_slice(&b).map_err(Error::other)?; if f.version.is_empty() || !plain(&f.version) { return Err(Error::other("the update list could not be read")); }
    let mut out = Found::Same;
    let list = serde_json::to_vec_pretty(&Feed { parts: vec![], ..f.clone() }).unwrap(); let p = dir.join("games.json");
    if !newer(env!("CARGO_PKG_VERSION"), &f.version) && serde_json::to_string(&games(dir)).ok() != serde_json::to_string(&f.games).ok() { let t = aside(&p, ".new"); fs::write(&t, &list)?; fs::rename(&t, &p)?; out = Found::Games; }
    let load = |x: &Part| -> Result<Vec<u8>> {
        if x.size > LIMIT { return Err(Error::other("the update is too big")); } if x.file.contains("..") || x.file.contains(':') { return Err(Error::other("a wrong address in the update list")); }
        let b = get(&if from.is_empty() { format!("{FILES}{}", x.file) } else { format!("{from}/{}", x.file) }, x.size + 1)?; if b.len() as u64 != x.size || hash(&b) != x.sha256 { return Err(Error::other("the download is damaged")); } Ok(b)
    };
    if f.version == env!("CARGO_PKG_VERSION") { // versions before 2.1 did not know this file, so an update from them comes without it
        if let Some((x, to)) = f.parts.iter().find(|x| x.name == "xbox").and_then(|x| Some((x, place(dir, "xbox")?))).filter(|x| !x.1.exists()) { let t = aside(&to, ".new"); fs::create_dir_all(dir.join("engine"))?; fs::write(&t, load(x)?)?; fs::rename(&t, &to)?; return Ok(Found::Xbox); }
    }
    if !newer(&f.version, env!("CARGO_PKG_VERSION")) { return Ok(out); }
    let (mut all, mut have) = (vec![], 0);
    for x in &f.parts {
        let Some(to) = place(dir, &x.name) else { continue };
        if fs::read(&to).is_ok_and(|b| hash(&b) == x.sha256) { have += 1; continue; } // already the right one
        let t = aside(&to, ".update"); if !fs::read(&t).is_ok_and(|b| hash(&b) == x.sha256) {
            fs::write(&t, load(x)?)?; }
        all.push((x.name.clone(), x.sha256.clone()));
    }
    if all.is_empty() { return Ok(if have > 0 { out } else { Found::Same }); }
    fs::write(dir.join("update-ready.json"), serde_json::to_vec(&(f.version.clone(), all)).unwrap())?; Ok(Found::Ready(f.version))
}

/// At the start, before anything is in use: swaps in what was downloaded. The old files stay as *.old until the next update.
/// Either all files are swapped or none. Gives back the new version when Crossbar has to start again.
pub fn install(dir: &Path) -> Option<String> {
    let r = dir.join("update-ready.json"); let (version, all): (String, Vec<(String, String)>) = serde_json::from_slice(&fs::read(&r).ok()?).ok()?; let _ = fs::remove_file(&r);
    let files: Vec<PathBuf> = all.iter().filter_map(|x| place(dir, &x.0)).collect(); if files.len() != all.len() { return None; }
    if !files.iter().zip(&all).all(|(p, x)| fs::read(aside(p, ".update")).is_ok_and(|b| hash(&b) == x.1)) { return None; }
    let mut done: Vec<&PathBuf> = vec![];
    for p in &files {
        let old = aside(p, ".old"); let _ = fs::remove_file(&old); let had = p.exists();
        if had && fs::rename(p, &old).is_err() { back(&done); return None; }
        if fs::rename(aside(p, ".update"), p).is_err() { if had { let _ = fs::rename(&old, p); } back(&done); return None; } done.push(p);
    }
    all.iter().any(|x| x.0 == "app").then_some(version)
}
fn back(done: &[&PathBuf]) { for p in done { let _ = fs::rename(p, aside(p, ".update")); let _ = fs::rename(aside(p, ".old"), p); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("crossbar-test-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("engine")).unwrap(); d }
    /// A stand-in for the release: (folder, its address)
    fn release(n: &str, version: &str, app: &[u8], engine: &[u8], spoil: bool) -> (PathBuf, String) {
        let d = folder(n); fs::write(d.join("a.exe"), app).unwrap(); fs::write(d.join("e.exe"), if spoil { b"something else" } else { engine }).unwrap();
        let part = |n: &str, f: &str, b: &[u8]| Part { name: n.into(), file: f.into(), sha256: hash(b), size: b.len() as u64 };
        let mut games = Games::new(); games.insert("4D530919".into(), Fix { name: "Halo 4".into(), note: String::new(), set: [("vsync".to_string(), "true".to_string())].into() });
        fs::write(d.join("update.json"), serde_json::to_vec(&Feed { version: version.into(), parts: vec![part("app", "a.exe", app), part("engine", "e.exe", engine)], games }).unwrap()).unwrap(); let a = format!("file:{}", d.display()); (d, a)
    }
    fn installed(n: &str) -> PathBuf { let d = folder(n); fs::write(d.join("Crossbar.exe"), b"old app").unwrap(); fs::write(d.join("engine/Crossbar Engine.exe"), b"old engine").unwrap(); d }
    /// Needs the internet: cargo test -- --ignored
    #[test] #[ignore] fn real_download() { let b = get("https://github.com/rust-lang/rust/releases/latest/download/nothing.json", 1 << 20); assert!(b.unwrap_err().to_string().contains("404")); assert!(get("https://api.github.com/zen", 1 << 20).unwrap().len() > 5); assert!(get("http://github.com/", 1 << 20).is_err()); assert!(get("https://expired.badssl.com/", 1 << 20).is_err()); }
    #[test] fn versions() { assert!(newer("1.10", "1.9.3")); assert!(!newer("1.0", "1.0.0")); assert!(newer("v2", "1.9")); }
    #[test] fn whole_update() {
        let (r, a) = release("r1", "99.0", b"new app", b"new engine", false); let d = installed("i1");
        assert!(matches!(check(&d, &a).unwrap(), Found::Ready(v) if v == "99.0")); assert_eq!(fs::read(d.join("Crossbar.exe")).unwrap(), b"old app");
        assert_eq!(install(&d).as_deref(), Some("99.0")); assert_eq!(fs::read(d.join("Crossbar.exe")).unwrap(), b"new app"); assert_eq!(fs::read(d.join("engine/Crossbar Engine.exe")).unwrap(), b"new engine"); assert_eq!(fs::read(d.join("Crossbar.exe.old")).unwrap(), b"old app");
        assert!(install(&d).is_none()); assert_eq!(arguments(&games(&d), 0x4D530919), ["--vsync=true"]); let _ = (fs::remove_dir_all(r), fs::remove_dir_all(d));
    }
    #[test] fn damaged_download() { let (r, a) = release("r2", "99.0", b"new app", b"new engine", true); let d = installed("i2"); assert!(check(&d, &a).is_err()); assert!(install(&d).is_none()); assert_eq!(fs::read(d.join("Crossbar.exe")).unwrap(), b"old app"); let _ = (fs::remove_dir_all(r), fs::remove_dir_all(d)); }
    #[test] fn changed_after_download() { let (r, a) = release("r3", "99.0", b"new app", b"new engine", false); let d = installed("i3"); check(&d, &a).unwrap(); fs::write(d.join("engine/Crossbar Engine.exe.update"), b"bad").unwrap(); assert!(install(&d).is_none()); assert_eq!(fs::read(d.join("Crossbar.exe")).unwrap(), b"old app"); let _ = (fs::remove_dir_all(r), fs::remove_dir_all(d)); }
    #[test] fn the_engine_for_xbox_games_comes_later() { // an update from 2.0 brings only the files that version knew
        let d = installed("i5"); let r = folder("r5"); let z = b"a zip".to_vec(); fs::write(r.join("x.zip"), &z).unwrap(); let feed = |sum: String| fs::write(r.join("update.json"), serde_json::to_vec(&Feed { version: env!("CARGO_PKG_VERSION").into(), parts: vec![Part { name: "app".into(), file: "none.exe".into(), sha256: "0".into(), size: 1 }, Part { name: "xbox".into(), file: "x.zip".into(), sha256: sum, size: 5 }], games: games(&d) }).unwrap()).unwrap(); let a = format!("file:{}", r.display());
        feed("0".into()); assert!(check(&d, &a).is_err() && !d.join("engine").join(crate::xbox::PACK).exists()); feed(hash(&z)); assert!(matches!(check(&d, &a).unwrap(), Found::Xbox)); assert_eq!(fs::read(d.join("engine").join(crate::xbox::PACK)).unwrap(), z); assert!(matches!(check(&d, &a).unwrap(), Found::Same)); assert_eq!(fs::read(d.join("Crossbar.exe")).unwrap(), b"old app"); let _ = (fs::remove_dir_all(r), fs::remove_dir_all(d));
    }
    #[test] fn older_release() { let (r, a) = release("r4", "0.0.1", b"x", b"y", false); let d = installed("i4"); assert!(matches!(check(&d, &a).unwrap(), Found::Same)); assert!(!d.join("games.json").exists()); let _ = (fs::remove_dir_all(r), fs::remove_dir_all(d)); }
    #[test] fn only_known_settings() { let mut g = Games::new(); g.insert("00000001".into(), Fix { set: [("storage_root".to_string(), "x".to_string()), ("vsync".to_string(), "a b".to_string()), ("mount_cache".to_string(), "true".to_string())].into(), ..Default::default() }); assert_eq!(arguments(&g, 1), ["--mount_cache=true"]); }
}
