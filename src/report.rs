//! A problem report: one text file about one game that can be posted on Discord. It leaves out everything personal.
use std::{fs, io::Read, path::{Path, PathBuf}};

/// What is in the report besides the emulator's own log.
pub struct About { pub game: String, pub title: u32, pub lines: Vec<(&'static str, String)>, /** words that must not be in it: names of the user, the PC and the profile */ pub secret: Vec<String> }

/// Takes out folders, profile numbers and names. "D:\Me\Games\Halo.iso" becomes "Halo.iso".
pub fn clean(line: &str, secret: &[String]) -> String {
    let c: Vec<char> = line.chars().collect(); let mut out = String::new(); let mut i = 0;
    while i < c.len() {
        let drive = i + 2 < c.len() && c[i].is_ascii_alphabetic() && c[i + 1] == ':' && matches!(c[i + 2], '\\' | '/') && (i == 0 || !c[i - 1].is_ascii_alphanumeric()); let share = i + 2 < c.len() && c[i] == '\\' && c[i + 1] == '\\' && c[i + 2].is_alphanumeric();
        if drive || share { let end = (i + 2..c.len()).find(|&k| "\"<>|*?\t".contains(c[k])).unwrap_or(c.len()); let name = (i + 2..end).rev().find(|&k| matches!(c[k], '\\' | '/')).map_or(i, |k| k + 1); out.extend(&c[name..end]); i = end; continue; }
        out.push(c[i]); i += 1;
    }
    // the number of a profile: 16 hex digits that start with E0 or 0009
    while let Some(k) = out.as_bytes().windows(16).position(|w| w.iter().all(|x| x.is_ascii_hexdigit()) && (w.starts_with(b"E0") || w.starts_with(b"0009"))) { out.replace_range(k..k + 16, "(profile number)"); }
    for s in secret.iter().filter(|s| s.chars().count() > 2) { out = replace(&out, s); } out
}
/// Replaces a word, no matter how it is capitalized.
fn replace(t: &str, word: &str) -> String {
    let low = |s: &str| s.chars().map(|c| c.to_ascii_lowercase()).collect::<String>(); let (a, w) = (low(t), low(word)); let (mut out, mut at) = (String::new(), 0);
    while let Some(p) = a[at..].find(&w) { out.push_str(&t[at..at + p]); out.push_str("(name)"); at += p + w.len(); } out.push_str(&t[at..]); out
}

/// The warnings and errors, then the last lines. Tables of the game (they can have spoilers) and the emulator's own settings stay out.
pub fn short_log(log: &str, secret: &[String]) -> String {
    let lines: Vec<&str> = log.lines().filter(|l| l.get(1..2) == Some(">")).collect(); let bad = |l: &str| l.starts_with(['!', 'w', 'E', 'W']); let text = |l: &str| clean(l.get(..400).unwrap_or(l), secret);
    let (mut out, mut before, mut n) = (String::from("Warnings and errors:\n"), String::new(), 0); // the same line over and over counts once
    for l in lines.iter().filter(|l| bad(l)) { let what = l.splitn(3, ' ').nth(2).unwrap_or(l).to_string(); if what == before { continue; } before = what; n += 1; if n <= 250 { out.push_str(&text(l)); out.push('\n'); } } if n == 0 { out.push_str("none\n"); } else if n > 250 { out.push_str(&format!("and {} more\n", n - 250)); }
    out.push_str("\nLast lines:\n"); for l in &lines[lines.len().saturating_sub(200)..] { out.push_str(&text(l)); out.push('\n'); } out
}

/// The log of the 360 engine, if it is about this game.
pub fn log_of(log: &Path, title: u32, secret: &[String]) -> Option<String> { let mut b = vec![]; let _ = fs::File::open(log).and_then(|f| f.take(64 << 20).read_to_end(&mut b)); let l = String::from_utf8_lossy(&b); l.contains(&format!("Title ID: {title:08X}")).then(|| short_log(&l, secret)) }
/// The log of the engine for original Xbox games has no marks for warnings, so this is its beginning and its end.
pub fn plain_log(log: &str, secret: &[String]) -> String {
    let v: Vec<&str> = log.lines().map(str::trim_end).filter(|l| !l.is_empty() && !l.contains("...OK") && !l.ends_with(" successful")).collect(); let text = |l: &str| clean(l, secret).chars().take(400).collect::<String>() + "\n"; let n = v.len();
    if n <= 400 { v.iter().map(|l| text(l)).collect() } else { format!("{}(and {} more)\n{}", v[..200].iter().map(|l| text(l)).collect::<String>(), n - 400, v[n - 200..].iter().map(|l| text(l)).collect::<String>()) }
}

/// Writes the report and returns the file.
pub fn write(folder: &Path, log: Option<String>, a: &About, when: &str) -> std::io::Result<PathBuf> {
    let mut t = format!("Crossbar problem report\n\nGame: {}\nTitle number: {:08X}\n", clean(&a.game, &a.secret), a.title); for (n, v) in &a.lines { if !v.is_empty() { t.push_str(&format!("{n}: {}\n", clean(v, &a.secret))); } }
    t.push('\n'); t.push_str(&log.unwrap_or("The log of the engine belongs to another game or is empty. Start this game once, then save the report again.\n".into()));
    fs::create_dir_all(folder)?; let name: String = a.game.chars().filter(|c| c.is_alphanumeric() || " -.'".contains(*c)).take(60).collect(); let name = if name.trim().is_empty() { format!("{:08X}", a.title) } else { clean(name.trim(), &a.secret) };
    let p = folder.join(format!("{name} {when}.txt")); fs::write(&p, t.replace('\n', "\r\n"))?; Ok(p)
}

/// Windows, processor and memory in one line each.
pub fn pc() -> Vec<(&'static str, String)> {
    use windows_sys::Win32::System::{Registry::*, SystemInformation::*}; let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let read = |k: &str, v: &str| unsafe { let mut b = [0u16; 256]; let mut n = 510u32; if RegGetValueW(HKEY_LOCAL_MACHINE, wide(k).as_ptr(), wide(v).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut n) != 0 { return String::new(); } String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1).min(255)]).trim().to_string() };
    let w = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"; let build = read(w, "CurrentBuildNumber"); let name = if build.parse::<u32>().unwrap_or(0) >= 22000 { "Windows 11" } else { "Windows 10" };
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() }; m.dwLength = size_of::<MEMORYSTATUSEX>() as u32; unsafe { GlobalMemoryStatusEx(&mut m); }
    vec![("Windows", format!("{name}, build {build}")), ("Processor", read(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")), ("Memory", format!("{:.0} GB", m.ullTotalPhys as f64 / (1u64 << 30) as f64))]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn long_lines_are_cleaned_before_they_are_cut() { let l = format!("start: {}:/My Secret Place/{}/x.bin -end", 'D', "a".repeat(500)); let t = plain_log(&l, &[]); assert!(t.contains("x.bin") && !t.contains("Secret"), "{t}"); }
    #[test] fn nothing_personal() {
        let s = vec!["Jane Doe".to_string(), "JANE-PC".into(), "JaneGamer".into()];
        assert_eq!(clean(r"i> 01 Loading C:\Users\Jane Doe\Games\Halo 3.iso", &s), "i> 01 Loading Halo 3.iso"); assert_eq!(clean(r#"a "D:/x/y.bin" b"#, &s), r#"a "y.bin" b"#); assert_eq!(clean(r"\\nas\private\a.iso", &s), "a.iso");
        assert_eq!(clean("Closing User_E03000003C315F59 (x)", &s), "Closing User_(profile number) (x)"); assert_eq!(clean("E03000003C315F59 and 000900000B38D1F1", &s).matches("(profile number)").count(), 2);
        assert_eq!(clean("hello janegamer on jane-pc", &s), "hello (name) on (name)"); assert_eq!(clean("Title: Modern Warfare® 2", &s), "Title: Modern Warfare® 2"); assert_eq!(clean("crc:/abc", &s), "crc:/abc");
    }
    #[test] fn log_is_short() {
        let mut l = String::from("i> 01 Build\n| 97 | Ghost | a spoiler |\nkey = 1\n"); for i in 0..900 { l.push_str(&format!("i> 01 line {i}\n")); } for _ in 0..50 { l.push_str("!> 01 broken\n"); } let t = short_log(&l, &[]);
        assert!(!t.contains("spoiler") && !t.contains("key =")); assert_eq!(t.split("Last lines").next().unwrap().matches("broken").count(), 1); assert!(t.lines().count() < 210);
    }
}
