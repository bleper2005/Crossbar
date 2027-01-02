//! Games of the original Xbox: what is on their discs, and the engine that runs them (a changed Cxbx-Reloaded, a program of its own).
//! Everything of it lives in the folder "Xbox data" next to Crossbar: the unpacked engine, the saves and its prepared effects.
use crate::{gfx::Image, library::{self, Save}, tune::{self, Set}, update};
use std::{fs::{self, File}, io::{Error, Read, Result, Seek, SeekFrom}, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

/// What the program on the disc says about the game.
pub struct About { pub id: u32, pub name: String }
fn le(b: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?)) }
fn wide_text(b: &[u8]) -> String { let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) }
/// The numbers of the original Xbox games are all below those of the 360 games.
pub fn is_old(id: u32) -> bool { id != 0 && id & 0xFFFF < 0x07D0 }
fn head(f: &mut File) -> Option<(u64, u64, Vec<u8>)> { let (at, size) = library::on_disc(f, "default.xbe")?; let mut b = vec![0u8; (size as usize).min(1 << 16)]; f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut b).ok()?; b.starts_with(b"XBEH").then_some((at, size as u64, b)) }
pub fn about(f: &mut File) -> Option<About> {
    let (_, _, b) = head(f)?; let c = le(&b, 0x118)?.checked_sub(le(&b, 0x104)?)? as usize; Some(About { id: le(&b, c.checked_add(8)?)?, name: wide_text(b.get(c + 12..c + 92)?) })
}
/// Does the game ask the console whether the screen is wide? Only these games draw a wide picture, and not all of them tell the console about it.
pub fn asks_wide(iso: &Path) -> bool {
    let go = || { let mut f = File::open(iso).ok()?; let (at, size, _) = head(&mut f)?; if size > 64 << 20 { return None; } let mut b = vec![0u8; size as usize]; f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut b).ok()?; wide_in(&b) }; go().unwrap_or(false)
}
/// The console function 24 gives its settings, number 8 are the ones of the screen, and the lowest bit of the answer means wide.
fn wide_in(b: &[u8]) -> Option<bool> {
    let base = le(b, 0x104)?; let list = le(b, 0x120)?.checked_sub(base)? as usize; let mut parts = vec![];
    for i in 0..(le(b, 0x11C)? as usize).min(200) { let o = list + i * 56; let (to, from, n) = (le(b, o + 4)?, le(b, o + 12)? as usize, le(b, o + 16)? as usize); if let Some(s) = b.get(from..from.checked_add(n)?) { parts.push((to, s)); } }
    let at = |v: u32| parts.iter().find_map(|(to, s)| s.get(v.checked_sub(*to)? as usize..).filter(|s| !s.is_empty()));
    let table = [0x5B6D40B6u32, 0xEFB1F152].iter().map(|k| le(b, 0x158).unwrap_or(0) ^ k).find(|v| at(*v).is_some())?; let t = at(table)?;
    let slot = (0..400).map_while(|i| le(t, i * 4).filter(|v| *v != 0).map(|v| (i, v))).find(|(_, v)| v & 0xFFFF == 24)?.0 as u32 * 4 + table; let slot = slot.to_le_bytes();
    let near = |to: u32, s: &[u8], m: usize| le(s, m + 1).map(|d| (to + m as u32 + 5).wrapping_add(d)); // where a call goes
    let mut jumps = vec![]; for (to, s) in &parts { for (m, w) in s.windows(6).enumerate() { if w[..2] == [0xFF, 0x25] && w[2..] == slot { jumps.push(to + m as u32); } } }
    let mut asks = vec![];
    for (to, s) in &parts { for m in 2..s.len().saturating_sub(5) { if s[m - 2..m] == [0x6A, 8] && (s[m] == 0xE8 && near(*to, s, m).is_some_and(|v| jumps.contains(&v)) || s[m..m + 2] == [0xFF, 0x15] && s[m + 2..m + 6] == slot) { if let Some(f) = s[m.saturating_sub(40)..m].windows(3).rposition(|w| w == [0x55, 0x8B, 0xEC]) { asks.push(to + (m.saturating_sub(40) + f) as u32); } } } }
    // tests of the lowest bit: test al,1  and al,1  and r32,1  and r8,1
    let bit = |s: &[u8]| s.windows(3).any(|w| matches!(w, [0xA8 | 0x24, 1, _] | [0x83, 0xE0..=0xE7, 1] | [0x80, 0xE0..=0xE3, 1] | [0xF6, 0xC0..=0xC3, 1]));
    Some(parts.iter().any(|(to, s)| (0..s.len().saturating_sub(5)).any(|m| s[m] == 0xE8 && near(*to, s, m).is_some_and(|v| asks.contains(&v)) && bit(&s[m + 5..(m + 53).min(s.len())]))))
}
/// The title picture, which the game also puts next to its saves.
pub fn picture(iso: &Path) -> Option<Image> {
    let mut f = File::open(iso).ok()?; let (at, size, b) = head(&mut f)?; let base = le(&b, 0x104)?; let list = le(&b, 0x120)?.checked_sub(base)? as usize;
    for i in 0..(le(&b, 0x11C)? as usize).min(200) {
        let o = list.checked_add(i * 56)?; let n = le(&b, o + 20)?.checked_sub(base)? as usize; if !b.get(n..)?.starts_with(b"$$XTIMAGE\0") { continue; }
        let (from, len) = (le(&b, o + 12)? as u64, le(&b, o + 16)? as u64); if len > 4 << 20 || from + len > size { return None; }
        let mut p = vec![0u8; len as usize]; f.seek(SeekFrom::Start(at + from)).ok()?; f.read_exact(&mut p).ok()?; return texture(&p);
    }
    None
}
/// A texture as the console keeps it in a file: a header, then the pixels.
fn texture(b: &[u8]) -> Option<Image> {
    if !b.starts_with(b"XPR0") { return None; } let start = le(b, 8)? as usize; let format = le(b, 24)?; let (w, h) = (1usize << (format >> 20 & 15), 1usize << (format >> 24 & 15)); if w > 1024 || h > 1024 { return None; }
    let d = b.get(start..)?; let mut px = vec![255u8; w * h * 4]; let kind = format >> 8 & 255;
    match kind {
        0x0C | 0x0E | 0x0F => { let n = if kind == 0x0C { 8 } else { 16 }; for (i, c) in d.chunks_exact(n).take(w.div_ceil(4) * h.div_ceil(4)).enumerate() { let (x, y) = (i % w.div_ceil(4) * 4, i / w.div_ceil(4) * 4); block(&c[n - 8..], kind == 0x0C, |k, c| { let (x, y) = (x + k % 4, y + k / 4); if x < w && y < h { px[(y * w + x) * 4..][..3].copy_from_slice(&c); } }); } if d.len() < w.div_ceil(4) * h.div_ceil(4) * n { return None; } }
        // 32 bits per pixel: the pixels are in an order that keeps neighbours together
        0x06 | 0x07 => { if d.len() < w * h * 4 { return None; } for y in 0..h { for x in 0..w { let o = swizzled(x, y, w, h) * 4; px[(y * w + x) * 4..][..3].copy_from_slice(&[d[o + 2], d[o + 1], d[o]]); } } }
        0x12 | 0x1E => { if d.len() < w * h * 4 { return None; } for (p, c) in px.chunks_exact_mut(4).zip(d.chunks_exact(4)) { p[..3].copy_from_slice(&[c[2], c[1], c[0]]); } }
        _ => return None,
    }
    Some(Image { w: w as u32, h: h as u32, px })
}
fn block(c: &[u8], three: bool, mut put: impl FnMut(usize, [u8; 3])) {
    let v = |o: usize| u16::from_le_bytes([c[o], c[o + 1]]); let (a, b) = (v(0), v(2)); let rgb = |v: u16| [(v >> 11) as u32 * 255 / 31, (v >> 5 & 63) as u32 * 255 / 63, (v & 31) as u32 * 255 / 31]; let (p, q) = (rgb(a), rgb(b));
    let mix = |m: u32, n: u32| std::array::from_fn(|i| ((p[i] * m + q[i] * n) / (m + n)) as u8); let t: [[u8; 3]; 4] = if a > b || !three { [mix(1, 0), mix(0, 1), mix(2, 1), mix(1, 2)] } else { [mix(1, 0), mix(0, 1), mix(1, 1), [0; 3]] };
    let bits = u32::from_le_bytes([c[4], c[5], c[6], c[7]]); for k in 0..16 { put(k, t[(bits >> (2 * k) & 3) as usize]); }
}
fn swizzled(x: usize, y: usize, w: usize, h: usize) -> usize { let (mut o, mut bit, mut m) = (0, 0, 1); while m < w || m < h { if m < w { o |= usize::from(x & m != 0) << bit; bit += 1; } if m < h { o |= usize::from(y & m != 0) << bit; bit += 1; } m <<= 1; } o }
/// The square title picture in the shape of the other covers. The sides continue the colors of its edges.
pub fn cover(i: &Image) -> Image {
    let (w, h) = (420usize, 320usize); let s = crate::profile::square(i, h as u32); let side = (w - h) / 2; let mut px = vec![255u8; w * h * 4];
    let edge = |y: usize, x: usize| -> [u8; 3] { let (a, b) = (y.saturating_sub(24), (y + 24).min(h - 1)); std::array::from_fn(|c| ((a..=b).map(|y| s.px[(y * h + x) * 4 + c] as usize).sum::<usize>() / (b - a + 1)) as u8) };
    for y in 0..h { let (l, r) = (edge(y, 1), edge(y, h - 2)); for x in 0..w { let c: [u8; 3] = if x < side { l } else if x >= side + h { r } else { s.px[(y * h + x - side) * 4..][..3].try_into().unwrap() }; px[(y * w + x) * 4..][..3].copy_from_slice(&c); } }
    Image { w: w as u32, h: h as u32, px }
}

// ---- saves ----
pub fn data(home: &Path) -> PathBuf { home.join("Xbox data") }
/// The folder with the saves of all games, a folder for each title number.
pub fn all_saves(home: &Path) -> PathBuf { data(home).join("EmuDisk").join("partition1").join("UDATA") }
/// The name the game gave a save.
pub fn save_name(save: &Path) -> Option<String> {
    let b = fs::read(save.join("SaveMeta.xbx")).ok()?; let t = if b.starts_with(&[0xFF, 0xFE]) { wide_text(&b[2..]) } else { String::from_utf8_lossy(&b).into() };
    t.lines().find_map(|l| l.trim().strip_prefix("Name=").map(|n| n.trim().to_string())).filter(|n| !n.is_empty())
}
/// The ones of both engines.
pub fn saves(home: &Path, id: u32) -> Vec<Save> { let (mut a, b) = (saves_in(&all_saves(home), id), saves_in(&crate::xemu::saves(home), id)); if !a.is_empty() && !b.is_empty() { for s in &mut a { s.name += " (built-in engine)"; } } a.extend(b); a }
pub fn saves_in(all: &Path, id: u32) -> Vec<Save> {
    library::dirs(&all.join(format!("{id:08x}"))).into_iter().filter(|d| d.join("SaveMeta.xbx").is_file()).map(|d| { let (size, when) = library::size_of(&d); Save { name: save_name(&d).unwrap_or_else(|| d.file_name().unwrap_or_default().to_string_lossy().into()), path: d, size, when } }).collect()
}

// ---- the engine ----
/// The engine comes as one file and is unpacked once, and again after an update. The data next to it stays.
pub const PACK: &str = "Xbox Engine.zip";
const PROGRAM: &str = "cxbxr-ldr.exe";
pub fn unpack(pack: &Path, to: &Path) -> Result<()> {
    let b = fs::read(pack).map_err(|_| Error::other("the part for original Xbox games is missing. Choose Check for Updates in the settings to get it"))?; let sum = update::hash(&b); let mark = to.join("engine.txt");
    if to.join(PROGRAM).is_file() && fs::read_to_string(&mark).is_ok_and(|s| s == sum) { return Ok(()); }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(Error::other)?; fs::create_dir_all(to)?; let _ = fs::remove_file(&mark);
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(Error::other)?; let Some(n) = f.enclosed_name() else { return Err(Error::other("the engine for original Xbox games is damaged")) }; let p = to.join(n); if f.is_dir() { fs::create_dir_all(&p)?; continue; }
        if let Some(d) = p.parent() { fs::create_dir_all(d)?; } let mut v = vec![]; f.read_to_end(&mut v)?; fs::write(&p, v)?;
    }
    fs::write(mark, sum)
}
/// How many times sharper than on the console.
pub fn times(set: Option<&Set>, size: (u32, u32)) -> u32 { set.and_then(|s| s.get("old_resolution")).and_then(|v| v.parse().ok()).filter(|n| (1..=4).contains(n)).unwrap_or(size.1.div_ceil(480).clamp(1, 4)) }
/// The settings file of the engine. It is written before every start, so nothing in it has to be changed by hand.
/// Without VSync: Windows puts the picture on the screen, so nothing tears, and waiting for it cost a third of the speed.
pub fn settings(set: Option<&Set>, size: (u32, u32), pads: usize) -> String {
    let get = |id: &str| set.and_then(|s| s.get(id)).map_or("", |v| v.as_str()); let times = times(set, size); let keep = get("shape") != "fill";
    let mut s = format!("[gui]\r\nCxbxDebugMode = 0x0\r\nDataStorageToggle = 0x1\r\n[core]\r\nRevision = 9\r\nFlagsLLE = 0x0\r\nKrnlDebugMode = 0x0\r\nAllowAdminPrivilege = true\r\nLogLevel = 1\r\nLogPopupTestCase = false\r\n[video]\r\nVideoResolution = {} x {} 32bit x8r8g8b8 (60 hz)\r\nVSync = false\r\nFullScreen = false\r\nMaintainAspect = {keep}\r\nRenderResolution = {times}\r\n[audio]\r\nPCM = true\r\nXADPCM = true\r\nUnknownCodec = true\r\nMuteOnUnfocus = false\r\n[input-general]\r\nIgnoreKbMoUnfocus = true\r\n", size.0, size.1);
    for p in 0..pads.clamp(1, 4) { s += &format!("[input-port-{p}]\r\nType = 0\r\nDeviceName = Crossbar\r\nProfileName = \"\"\r\nTopSlot = -1\r\nBottomSlot = -1\r\n"); } s
}
pub struct Start<'a> { pub home: &'a Path, pub pack: &'a Path, pub iso: &'a Path, pub id: u32, pub name: &'a str, pub host: usize, pub size: (u32, u32), pub pads: usize, pub set: Option<&'a Set>, pub all: &'a Set, pub more: &'a [String] }
/// Nothing of the last start may be taken for something of this one.
pub fn fresh(s: &Start, d: &Path, xemu: bool) -> Result<()> { for n in [SAY, LOG] { let _ = fs::remove_file(d.join(n)); } let _ = fs::remove_file(held(s.home)); fs::create_dir_all(d.join(PICTURES))?; fs::write(d.join(LAST), format!("{:08X}{}", s.id, if xemu { " xemu" } else { "" })) }
pub fn start(s: &Start) -> Result<Child> {
    let d = std::path::absolute(data(s.home))?; unpack(s.pack, &d)?; fs::write(d.join("settings.ini"), settings(s.set, s.size, s.pads))?;
    fresh(s, &d, false)?;
    // short names, because the engine starts in its own folder and does not know the letters of every language
    let disc = format!("disc\\{:08X}", s.id); let mut c = Command::new(d.join(PROGRAM)); c.current_dir(&d).args(["/load", &format!("{disc}\\default.xbe"), "/iso"]).arg(std::path::absolute(s.iso)?).args(["/disc", &disc, "/host", &s.host.to_string(), "/say", SAY, "/pictures", PICTURES, "/dm", "2", "/df", LOG]);
    let name: String = s.name.chars().filter(|c| c.is_ascii() && *c != '"' && !c.is_control()).collect(); c.args(["/name", if name.trim().is_empty() { "Game" } else { name.trim() }]);
    if s.set.and_then(|s| s.get("old_wide")).is_none() && s.size.0 * 3 > s.size.1 * 4 { c.arg("/wide"); } if let Some(p) = tune::pad_argument(s.set, s.all) { c.args(["/pad", p.trim_start_matches("--pad_setup=")]); }
    c.args(s.more).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().inspect(crate::tie)
}
pub const SAY: &str = "messages.txt"; const LOG: &str = "log.txt"; const LAST: &str = "last.txt"; pub const PICTURES: &str = "picture";
/// What the engine had to say, in words for the person who plays.
pub fn said(home: &Path) -> Option<String> { let t = fs::read(data(home).join(SAY)).ok()?; let t = String::from_utf8_lossy(&t); t.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string) }
/// The log of the last start, if it was this game.
pub fn log(home: &Path, id: u32) -> Option<String> { let d = data(home); let last = fs::read_to_string(d.join(LAST)).ok()?; let (n, xemu) = last.strip_suffix(" xemu").map_or((last.as_str(), false), |n| (n, true)); if n != format!("{id:08X}") { return None; } let b = fs::read(if xemu { crate::xemu::place(home).join(crate::xemu::LOG) } else { d.join(LOG) }).ok()?; Some(format!("{}\n{}", fs::read(d.join(SAY)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default(), String::from_utf8_lossy(&b))) }
/// The engine puts the last picture here when the game is held.
pub fn held(home: &Path) -> PathBuf { data(home).join(PICTURES).join("0.bmp") }
/// Waits a moment for that picture.
pub fn held_picture(home: &Path) -> Option<Image> {
    let p = held(home); let t = std::time::Instant::now(); loop { if let Some(i) = fs::read(&p).ok().and_then(|b| bmp(&b)) { let _ = fs::remove_file(&p); return Some(i); } if t.elapsed().as_millis() > 350 { return None; } std::thread::sleep(std::time::Duration::from_millis(6)); }
}
fn bmp(b: &[u8]) -> Option<Image> {
    if !b.starts_with(b"BM") || b.len() < 54 { return None; } let (from, w, h) = (le(b, 10)? as usize, le(b, 18)? as usize, (le(b, 22)? as i32).unsigned_abs() as usize); if w == 0 || h == 0 || w > 16384 || h > 16384 { return None; }
    let px = b.get(from..from + w * h * 4)?; Some(Image { w: w as u32, h: h as u32, px: px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() })
}

/// A running game. Some games end themselves to start another program of their disc; this then follows the new one.
pub struct Proc { child: Child, next: Option<std::os::windows::io::OwnedHandle>, id: u32, old: bool, /** seconds it gets for closing */ pub time: u64 }
impl Proc {
    pub fn new(child: Child, old: bool) -> Self { Self { id: child.id(), child, next: None, old, time: 20 } }
    /// xemu finishes writing its hard disk first, and the saves are on it. That can take a while on a slow drive.
    pub fn patient(mut self) -> Self { self.time = 180; self }
    pub fn id(&self) -> u32 { self.id }
    pub fn kill(&mut self) { use {std::os::windows::io::AsRawHandle, windows_sys::Win32::System::Threading::TerminateProcess}; match &self.next { Some(h) => unsafe { TerminateProcess(h.as_raw_handle() as _, 1); }, None => { let _ = self.child.kill(); } } }
    /// (how it ended, or none while it runs; true = it goes on as another program)
    pub fn ended(&mut self) -> (Option<std::process::ExitStatus>, bool) {
        use {std::os::windows::{io::AsRawHandle, process::ExitStatusExt}, windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject}};
        let e = match &self.next { None => self.child.try_wait().ok().flatten(), Some(h) => unsafe { let h = h.as_raw_handle() as _; if WaitForSingleObject(h, 0) != 0 { None } else { let mut c = 0; GetExitCodeProcess(h, &mut c); Some(std::process::ExitStatus::from_raw(c)) } } };
        if e.is_some() && self.old { if let Some((id, h)) = crate::also_tied(self.id, PROGRAM) { self.id = id; self.next = Some(h); return (None, true); } } (e, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pictures() {
        let mut b = vec![0u8; 2048]; b[..4].copy_from_slice(b"XPR0"); b[8..12].copy_from_slice(&2048u32.to_le_bytes()); b[24..28].copy_from_slice(&(0x00000C29u32 | 3 << 20 | 2 << 24).to_le_bytes()); // 8 x 4
        b.extend([0x00, 0xF8, 0x1F, 0x00, 0, 0, 0, 0]); b.extend([0x00, 0xF8, 0x1F, 0x00, 0x55, 0x55, 0x55, 0x55]); let i = texture(&b).unwrap(); assert_eq!((i.w, i.h), (8, 4)); assert_eq!(i.px[..4], [255, 0, 0, 255]); assert_eq!(i.px[4 * 4..][..4], [0, 0, 255, 255]); let c = cover(&i); assert_eq!((c.w, c.h), (420, 320)); assert!(c.px[0] > 200 && c.px[419 * 4 + 2] > 200);
        b.truncate(2050); assert!(texture(&b).is_none()); assert!(texture(b"XPR0").is_none()); let mut v: Vec<usize> = (0..32).map(|k| swizzled(k % 8, k / 8, 8, 4)).collect(); assert_eq!(v[1], 1); assert_eq!(v[8], 2); v.sort(); assert_eq!(v, (0..32).collect::<Vec<_>>());
    }
    #[test] fn words_for_the_engine() {
        let s = settings(None, (1920, 1080), 0); assert!(s.contains("1920 x 1080 ") && s.contains("RenderResolution = 3\r\n") && s.contains("MaintainAspect = true") && s.contains("[input-port-0]") && !s.contains("[input-port-1]"));
        let mut t = Set::new(); t.insert("old_resolution".into(), "1".into()); t.insert("shape".into(), "fill".into()); let s = settings(Some(&t), (1280, 720), 9); assert!(s.contains("RenderResolution = 1\r\n") && s.contains("MaintainAspect = false") && s.contains("[input-port-3]") && !s.contains("[input-port-4]"));
        assert!(is_old(0x5454000E) && !is_old(0x41560817) && !is_old(0x584107D1) && !is_old(0));
    }
    #[test] fn follows_a_game_that_starts_another_program() {
        let c = Command::new("cmd.exe").args(["/c", "start /b ping.exe -n 2 127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap(); crate::tie(&c); let id = c.id(); let t = std::time::Instant::now(); let mut found = None;
        while found.is_none() && t.elapsed().as_secs() < 5 { found = crate::also_tied(id, "PING.EXE"); std::thread::sleep(std::time::Duration::from_millis(5)); } let (pid, h) = found.unwrap(); assert!(pid != id && crate::also_tied(id, "nothing.exe").is_none());
        let mut p = Proc { child: c, next: Some(h), id: pid, old: true, time: 20 }; assert_eq!(p.ended(), (None, false)); while p.ended().0.is_none() { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(std::time::Duration::from_millis(50)); } assert!(p.ended().0.unwrap().success());
    }
    #[test] fn unpacks_once_and_again_after_an_update() {
        use std::io::Write; let d = std::env::temp_dir().join(format!("crossbar-xbox-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); let (p, to) = (d.join(PACK), d.join("x"));
        let make = |t: &[u8]| { let mut z = zip::ZipWriter::new(File::create(&p).unwrap()); let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated); for n in [PROGRAM, "hlsl/a.txt"] { z.start_file(n, o).unwrap(); z.write_all(t).unwrap(); } z.finish().unwrap(); };
        assert!(unpack(&p, &to).unwrap_err().to_string().contains("Updates")); make(b"one"); unpack(&p, &to).unwrap(); fs::create_dir_all(to.join("EmuDisk")).unwrap(); fs::write(to.join("EmuDisk/save"), b"mine").unwrap(); assert_eq!(fs::read(to.join("hlsl/a.txt")).unwrap(), b"one"); fs::write(to.join("hlsl/a.txt"), b"x").unwrap(); unpack(&p, &to).unwrap(); assert_eq!(fs::read(to.join("hlsl/a.txt")).unwrap(), b"x");
        make(b"two"); unpack(&p, &to).unwrap(); assert_eq!(fs::read(to.join(PROGRAM)).unwrap(), b"two"); assert_eq!(fs::read(to.join("EmuDisk/save")).unwrap(), b"mine"); fs::remove_dir_all(d).unwrap();
    }
}
