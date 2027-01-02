//! Crossbar Live inside a running Xbox 360 game. The engine and Crossbar share a folder with small text files, see crossbar_live.h of the engine.
use crate::live::{Ask, Live, Shared};
use std::{fs, path::{Path, PathBuf}};

pub fn folder(home: &Path) -> PathBuf { home.join("Live") }
/// Names can't break the lines.
fn plain(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect() }
pub fn friends(s: &Shared) -> String {
    let Some(t) = &s.state else { return String::new() }; let mut o = format!("{}\t{}\n", t.me.id, plain(&t.me.tag));
    for f in &t.friends { let (id, name) = f.playing.as_ref().map_or((0, String::new()), |p| (p.id, plain(&p.name))); o += &format!("{}\t{}\t{id:x}\t{}\t{}\t{name}\n", f.id, f.online as u8, f.seen.max(0), plain(&f.tag)); } o
}
fn put(p: &Path, t: &str) { let n = p.with_extension("new"); if fs::write(&n, t).is_ok() { let _ = fs::rename(&n, p); } }
/// Before a game starts: nothing old is left, and the friends are there.
pub fn prepare(home: &Path, s: &Shared) { let f = folder(home); for d in ["ask", "answer", "score"] { let _ = fs::create_dir_all(f.join(d)); for e in fs::read_dir(f.join(d)).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "txt" || x == "new") { let _ = fs::remove_file(p); } } } share(home, s); }
pub fn share(home: &Path, s: &Shared) { put(&folder(home).join("friends.txt"), &friends(s)); }
pub fn answer(home: &Path, n: u32, t: &str) { put(&folder(home).join("answer").join(format!("{n}.txt")), t); }

fn number(s: &str) -> Option<i64> { s.parse().ok() }
/// "title view from count who who …"
fn question(t: &str, n: u32) -> Option<Ask> { let v: Vec<&str> = t.trim_end().split('\t').collect(); if v.len() < 4 { return None; } Some(Ask::Board { n, game: u32::from_str_radix(v[0], 16).ok()?, view: v[1].parse().ok()?, from: number(v[2])?, count: number(v[3])?, who: v[4..].iter().filter_map(|x| number(x)).collect() }) }
/// "title view rating column:value …"
fn score(t: &str) -> Option<Ask> { let v: Vec<&str> = t.trim_end().split('\t').collect(); if v.len() < 3 { return None; } Some(Ask::Score { game: u32::from_str_radix(v[0], 16).ok()?, view: v[1].parse().ok()?, rating: number(v[2])?, columns: v[3..].iter().filter_map(|x| x.split_once(':')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect() }) }
/// What the game wrote since the last look.
pub fn look(home: &Path, live: &Live) {
    for (d, ask) in [("ask", true), ("score", false)] { for e in fs::read_dir(folder(home).join(d)).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_none_or(|x| x != "txt") { continue; } let Some(n) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse().ok()) else { continue }; let Ok(t) = fs::read_to_string(&p) else { continue }; let _ = fs::remove_file(&p);
        match if ask { question(&t, n) } else { score(&t) } { Some(a) => { println!("the game: {a:?}"); live.ask(a); } None if ask => answer(home, n, "no\n"), None => {} } } }
}
/// A few words over the picture of the game.
pub fn words(game: windows_sys::Win32::Foundation::HWND, t: &str) {
    let w: Vec<u16> = t.encode_utf16().take(250).chain([0]).collect(); unsafe { let a = windows_sys::Win32::System::DataExchange::GlobalAddAtomW(w.as_ptr()); if a != 0 && windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(game, windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 0x52, a as usize, 0) == 0 { windows_sys::Win32::System::DataExchange::GlobalDeleteAtom(a); } }
}

#[cfg(test)]
mod tests {
    use super::*; use crate::live::{Person, Playing, State};
    #[test] fn files() {
        assert_eq!(question("41560817\t9\t0\t2\t5\t7", 3), Some(Ask::Board { n: 3, game: 0x41560817, view: 9, from: 0, count: 2, who: vec![5, 7] })); assert_eq!(question("x\t9", 3), None);
        assert_eq!(score("41560817\t9\t-5\t65543:12\t3:x"), Some(Ask::Score { game: 0x41560817, view: 9, rating: -5, columns: vec![(65543, 12)] })); assert_eq!(score(""), None);
        let mut s = Shared::default(); s.state = Some(State { me: Person { id: 4, tag: "Me".into(), ..Default::default() }, friends: vec![Person { id: 5, tag: "A\tB".into(), online: true, seen: 9, playing: Some(Playing { id: 255, name: "Halo\n4".into() }), ..Default::default() }], ..Default::default() });
        assert_eq!(friends(&s), "4\tMe\n5\t1\tff\t9\tA B\tHalo 4\n"); let d = std::env::temp_dir().join(format!("crossbar bridge {}", std::process::id())); prepare(&d, &s); answer(&d, 3, "ok\t0\n"); assert_eq!(fs::read_to_string(folder(&d).join("answer/3.txt")).unwrap(), "ok\t0\n"); prepare(&d, &s); assert!(!folder(&d).join("answer/3.txt").exists() && folder(&d).join("friends.txt").exists()); let _ = fs::remove_dir_all(&d);
    }
}
