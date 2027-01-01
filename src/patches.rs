//! Changes to single games, written by the Xenia community. Nothing of it comes with Crossbar: the file for a game is fetched from their
//! collection on GitHub when somebody asks for it, and every change stays off until it is turned on.
use std::{fs, io::{Error, Result}, path::{Path, PathBuf}};

const LIST: &str = "https://api.github.com/repos/xenia-canary/game-patches/contents/patches";
const FILES: &str = "https://raw.githubusercontent.com/xenia-canary/game-patches/main/patches/";
pub const SOURCE: &str = "github.com/xenia-canary/game-patches";

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Patch { /** file and name: what the settings remember */ pub id: String, pub name: String, pub says: String, pub author: String, /** checksums of the programs it was made for */ pub sums: Vec<String> }

fn folder(home: &Path) -> PathBuf { home.join("Patches") }
fn mine(name: &str, title: u32) -> bool { name.len() > 19 && name.get(..8).is_some_and(|n| n.eq_ignore_ascii_case(&format!("{title:08X}"))) && name.ends_with(".patch.toml") && !name.contains(['/', '\\', ':']) }
fn files(home: &Path, title: u32) -> Vec<PathBuf> { let mut v: Vec<PathBuf> = fs::read_dir(folder(home)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| mine(&n.to_string_lossy(), title))).collect(); v.sort(); v }

/// The text in quotes after "key =", or nothing if this line is about something else.
fn text(line: &str, key: &str) -> Option<String> { let r = line.trim_start().strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start(); let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?; let (mut out, mut skip) = (String::new(), false);
    for c in r[1..].chars() { if skip { out.push(if c == 'n' { ' ' } else { c }); skip = false; } else if c == '\\' && q == '"' { skip = true; } else if c == q { return Some(out); } else { out.push(c); } } None }
fn switch(line: &str) -> bool { line.trim_start().strip_prefix("is_enabled").is_some_and(|r| r.trim_start().starts_with('=')) }
/// All checksums in a line: 16 hexadecimal digits in quotes.
fn sums(line: &str) -> Vec<String> { line.split('#').next().unwrap_or("").split(['"', '\'']).filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())).map(|s| s.to_uppercase()).collect() }

fn read(name: &str, t: &str) -> Vec<Patch> {
    let (mut v, mut all, mut list): (Vec<Patch>, Vec<String>, bool) = (vec![], vec![], false); let mut head = true;
    for l in t.lines() {
        let s = l.trim(); if s.starts_with('#') { continue; }
        if s.starts_with("[[patch]]") { v.push(Patch::default()); head = true; continue; } if s.starts_with("[[") || s.starts_with('[') && !v.is_empty() { head = false; continue; }
        let Some(p) = v.last_mut() else { if s.starts_with("hash") { all.extend(sums(s)); list = s.contains('[') && !s.contains(']'); } else if list { all.extend(sums(s)); if s.contains(']') { list = false; } } continue };
        if !head { continue; } if let Some(t) = text(s, "name") { p.id = format!("{name}|{t}"); p.name = t; } else if let Some(t) = text(s, "desc") { p.says = t; } else if let Some(t) = text(s, "author") { p.author = t; }
    }
    v.retain(|p| !p.name.is_empty()); for p in &mut v { p.sums = all.clone(); } v
}
/// The same file with only these changes turned on.
fn chosen(name: &str, t: &str, on: &[String]) -> String {
    let (mut out, mut block): (String, Vec<&str>) = (String::new(), vec![]);
    let mut put = |b: &mut Vec<&str>| { let id = b.iter().find_map(|l| text(l, "name")).map(|n| format!("{name}|{n}")); let yes = id.is_some_and(|i| on.contains(&i)); for l in b.drain(..) { if switch(l) { out.push_str(&format!("is_enabled = {yes}\n")); } else { out.push_str(l); out.push('\n'); } } };
    for l in t.lines() { if l.trim_start().starts_with("[[patch]]") { put(&mut block); } block.push(l); } put(&mut block); out
}

/// What was fetched for a game. None = nobody asked yet.
pub fn of(home: &Path, title: u32) -> Option<Vec<Patch>> {
    let f = files(home, title); if f.is_empty() { return folder(home).join(format!("{title:08X}.none")).exists().then(Vec::new); }
    Some(f.iter().filter_map(|p| Some(read(&p.file_name()?.to_string_lossy(), &fs::read_to_string(p).ok()?))).flatten().collect())
}
/// Does it belong to this disc? Not known before the game ran once.
pub fn fits(p: &Patch, known: Option<&Vec<String>>) -> Option<bool> { known.filter(|k| !k.is_empty()).map(|k| p.sums.iter().any(|s| k.contains(s))) }

/// Gets the files for a game. Gives back how many changes there are.
pub fn fetch(home: &Path, title: u32, get: &dyn Fn(&str, u64) -> Result<Vec<u8>>) -> Result<usize> {
    #[derive(serde::Deserialize)] struct File { name: String }
    let list: Vec<File> = serde_json::from_slice(&get(LIST, 8 << 20)?).map_err(Error::other)?; let dir = folder(home); fs::create_dir_all(&dir)?; let mut new = vec![];
    for f in list.iter().filter(|f| mine(&f.name, title)) { let b = get(&format!("{FILES}{}", address(&f.name)), 2 << 20)?; let t = String::from_utf8(b).map_err(Error::other)?; new.push((f.name.clone(), t)); } // all of them, or nothing changes
    for p in files(home, title) { if !new.iter().any(|n| p.file_name().is_some_and(|f| *f == *n.0)) { fs::remove_file(p)?; } } let none = dir.join(format!("{title:08X}.none")); if new.is_empty() { fs::write(none, "")?; } else { let _ = fs::remove_file(none); }
    let mut n = 0; for (name, t) in new { n += read(&name, &t).len(); let p = dir.join(&name); let part = p.with_extension("part"); fs::write(&part, t)?; fs::rename(part, p)?; } Ok(n)
}
fn address(n: &str) -> String { n.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// Writes the chosen changes for the emulator and gives back its argument, or nothing if none is on.
pub fn arguments(home: &Path, title: u32, on: &[String]) -> Result<Option<String>> {
    let use_ = folder(home).join("In use"); let to = use_.join("patches"); if to.is_dir() { for e in fs::read_dir(&to)?.flatten() { if e.file_name().to_string_lossy().ends_with(".patch.toml") { fs::remove_file(e.path())?; } } }
    let mut any = false; for p in files(home, title) { let name = p.file_name().unwrap().to_string_lossy().to_string(); let t = fs::read_to_string(&p)?; if read(&name, &t).iter().any(|x| on.contains(&x.id)) { fs::create_dir_all(&to)?; fs::write(to.join(&name), chosen(&name, &t, on))?; any = true; } }
    Ok(any.then(|| format!("--patch_folder={}", use_.display())))
}
/// The checksums of the programs of a game, from the log the emulator leaves behind.
pub fn sums_in(log: &str) -> Vec<String> { let mut v: Vec<String> = vec![]; let mut own = false; for l in log.lines() { let s = l.trim(); if s.contains(" Module \\Device\\") || s.starts_with("Module \\Device\\") { own = s.contains(".xex"); } else if let Some(h) = s.strip_prefix("Module Hash: ") { if own && h.len() == 16 && !v.iter().any(|x| x == h) { v.push(h.to_uppercase()); } own = false; } } v }

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "title_name = \"Game\"\ntitle_id = \"41560817\" # AV-1\nhash = [\n    \"A19F21C38721F84F\", # default.xex\n    \"00000000000000ab\"\n]\n#hash = \"1111111111111111\"\n\n[[patch]]\n    name = \"One \\\"x\\\"\"\n    desc = \"Says\" # is_enabled = true\n    author = \"me\"\n    is_enabled = false\n\n    [[patch.be16]]\n        address = 0x8238e61e\n        value = 0x0500\n\n[[patch]]\n    name = \"Two\"\n    is_enabled = true\n    [[patch.string]]\n        address = 1\n        value = \"name = no\"\n";
    const N: &str = "41560817 - Game (TU0).patch.toml";
    #[test] fn reads_and_chooses() {
        let v = read(N, T); assert_eq!(v.len(), 2); assert_eq!((v[0].name.as_str(), v[0].says.as_str(), v[0].author.as_str()), ("One \"x\"", "Says", "me")); assert_eq!(v[1].sums, ["A19F21C38721F84F", "00000000000000AB"]); assert_eq!(read(N, "hash = \"A19F21C38721F84F\" # x\n[[patch]]\nname = \"a\"")[0].sums.len(), 1);
        assert_eq!(fits(&v[0], None), None); assert_eq!(fits(&v[0], Some(&vec!["A19F21C38721F84F".into()])), Some(true)); assert_eq!(fits(&v[0], Some(&vec!["B".into()])), Some(false));
        let on = chosen(N, T, &[v[0].id.clone()]); let l: Vec<&str> = on.lines().filter(|l| l.starts_with("is_enabled")).collect(); assert_eq!(l, ["is_enabled = true", "is_enabled = false"]); assert_eq!(on.lines().count(), T.lines().count()); assert!(chosen(N, T, &[]).lines().all(|l| l != "is_enabled = true"));
    }
    #[test] fn fetches_only_its_own_files() {
        let h = std::env::temp_dir().join(format!("crossbar-patches-{}", std::process::id())); let _ = fs::remove_dir_all(&h); fs::create_dir_all(&h).unwrap(); assert_eq!(of(&h, 0x41560817), None);
        let get = |u: &str, _| -> Result<Vec<u8>> { if u == LIST { return Ok(format!("[{{\"name\":\"{N}\",\"x\":1}},{{\"name\":\"41560818 - Other.patch.toml\"}},{{\"name\":\"41560817/../../x.patch.toml\"}}]").into()); } assert_eq!(u, format!("{FILES}41560817%20-%20Game%20%28TU0%29.patch.toml")); Ok(T.into()) };
        assert_eq!(fetch(&h, 0x41560817, &get).unwrap(), 2); let v = of(&h, 0x41560817).unwrap(); assert_eq!(v.len(), 2); assert!(arguments(&h, 0x41560817, &[]).unwrap().is_none()); let a = arguments(&h, 0x41560817, &[v[1].id.clone()]).unwrap().unwrap(); assert!(a.ends_with("In use"));
        assert!(h.join("Patches/In use/patches").join(N).is_file()); assert!(arguments(&h, 0x41560817, &["gone".into()]).unwrap().is_none() && !h.join("Patches/In use/patches").join(N).exists()); assert_eq!(fetch(&h, 5, &get).unwrap(), 0); assert_eq!(of(&h, 5), Some(vec![])); assert!(fetch(&h, 5, &|_, _| Err(Error::other("no internet"))).is_err()); let _ = fs::remove_dir_all(&h);
    }
    #[test] fn finds_the_checksum() { assert_eq!(sums_in("i> 00003D58 Module \\Device\\Cdrom0\\default.xex:\r\nModule Hash: A19F21C38721F84F\r\n    Module Flags: 1\nModule \\Device\\Cdrom0\\default.xex:\nModule Hash: A19F21C38721F84F\nModule Hash: 1234567890123456"), ["A19F21C38721F84F"]); }
}
