//! Original Xbox games with xemu: a second engine that runs more games. It imitates the whole console, so it needs two files of a real one.
//! They are never part of Crossbar: whoever has them puts copies into the folder "Xbox system files". Without them the built-in engine runs the games.
use crate::{disk, tune::{self, Set}, xbox};
use std::{fs, io::{Error, Result}, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

pub fn folder(home: &Path) -> PathBuf { home.join("Xbox system files") }
/// The two files, found by what is in them, so their names don't matter.
#[derive(Default, Debug, PartialEq)]
pub struct Files { pub boot: Option<PathBuf>, pub bios: Option<PathBuf>, /** a boot ROM with the well-known reading error */ pub bad: bool }
impl Files { pub fn ready(&self) -> bool { self.boot.is_some() && self.bios.is_some() } }
pub fn find(home: &Path) -> Files {
    let mut all: Vec<PathBuf> = vec![]; let mut todo = vec![(folder(home), 0)];
    while let Some((d, deep)) = todo.pop() { for e in fs::read_dir(d).into_iter().flatten().flatten().take(200) { let p = e.path(); if p.is_dir() { if deep < 2 { todo.push((p, deep + 1)); } } else { all.push(p); } } } all.sort();
    let mut f = Files::default();
    for p in all {
        let Ok(size) = fs::metadata(&p).map(|m| m.len()) else { continue };
        if size == 512 { let Ok(b) = fs::read(&p) else { continue }; if b.starts_with(&[0x33, 0xC0]) { if b.ends_with(&[0x02, 0xEE]) { f.boot.get_or_insert(p); } else { f.bad = true; } } }
        else if [1 << 18, 1 << 19, 1 << 20].contains(&size) && f.bios.is_none() { let Ok(b) = fs::read(&p) else { continue }; if b.iter().any(|x| *x != b[0]) { f.bios = Some(p); } }
    }
    f
}
/// For the settings: what is there and what it means.
pub fn words(f: &Files) -> &'static str {
    match (&f.boot, &f.bios) { (Some(_), Some(_)) => "Found. Original Xbox games use xemu", (None, Some(_)) if f.bad => "The boot ROM was not copied right", (None, Some(_)) => "The boot ROM is missing", (Some(_), None) => "The BIOS is missing", _ => "For more original Xbox games" }
}
/// xemu runs a game if the files are there. A game that was already saved in the built-in engine stays there, or its saves would seem lost. The setting of the game decides over both.
pub fn chosen(files: &Files, id: u32, set: Option<&Set>, saved: bool) -> bool { files.ready() && match set.and_then(|s| s.get("old_engine")).map(String::as_str) { Some("xemu") => true, Some(_) => false, None => !saved && !BUILT_IN.contains(&id) } }
/// These run better in the built-in engine. Half-Life 2: 30 FPS, and only 11 to 13 in xemu.
const BUILT_IN: [u32; 1] = [0x45410091];

const PROGRAM: &str = "xemu.exe"; const EMPTY: &str = "empty disk.qcow2"; const DISK: &str = "disk.qcow2"; pub const LOG: &str = "xemu.log";
pub fn place(home: &Path) -> PathBuf { xbox::data(home).join("xemu") }
fn text(p: &Path) -> String { let p = if p.as_os_str().is_empty() { p.to_path_buf() } else { std::path::absolute(p).unwrap_or(p.to_path_buf()) }; format!("\"{}\"", p.to_string_lossy().replace('\\', "/").replace('"', "\\\"")) }
/// The settings file. It is written before every start, so nothing in it has to be changed by hand.
pub fn settings(d: &Path, files: &Files, set: Option<&Set>, size: (u32, u32), mute: bool, wide: bool) -> String {
    let none = PathBuf::new(); let fill = set.and_then(|s| s.get("shape")).is_some_and(|v| v == "fill");
    format!("[general]\nshow_welcome = false\nskip_boot_anim = true\n[general.updates]\ncheck = false\n[input]\nauto_bind = true\nbackground_input_capture = true\n[display]\nrenderer = \"OPENGL\"\nsetup_nvidia_profile = false\n[display.quality]\nsurface_scale = {}\n[display.window]\nvsync = true\n[display.ui]\nfit = \"{}\"\naspect_ratio = \"{}\"\nshow_menubar = false\nshow_notifications = false\n[audio]\nvolume_limit = {}\n[sys.files]\nbootrom_path = {}\nflashrom_path = {}\neeprom_path = {}\nhdd_path = {}\n",
        xbox::times(set, size), if fill { "stretch" } else { "scale" }, if wide { "16x9" } else { "4x3" }, if mute { "0.0" } else { "1.0" }, text(files.boot.as_ref().unwrap_or(&none)), text(files.bios.as_ref().unwrap_or(&none)), text(&d.join("console.bin")), text(&d.join(DISK)))
}
/// The hard disk of the console, with its saves. It starts small and grows.
fn make_disk(d: &Path) -> Result<()> { if !d.join(DISK).is_file() { let p = d.join("disk.new"); fs::copy(d.join(EMPTY), &p)?; fs::rename(p, d.join(DISK))?; } Ok(()) }

/// The saves are inside of the virtual hard disk. This folder has the same ones as normal files, so they can be seen, backed up and copied like all others.
pub fn saves(home: &Path) -> PathBuf { place(home).join("saves") }
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); const STAMP: &str = "saves.txt";
fn stamp(d: &Path) -> Option<String> { let m = fs::metadata(d.join(DISK)).ok()?; Some(format!("{} {}", m.len(), m.modified().ok()?.duration_since(std::time::SystemTime::UNIX_EPOCH).ok()?.as_nanos())) }
/// After a game: brings the saves into that folder. Does nothing if the disk did not change, or while a game has it open.
pub fn sync(home: &Path) { let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let d = place(home); let Some(s) = stamp(&d) else { return }; if fs::read_to_string(d.join(STAMP)).is_ok_and(|x| x == s) && saves(home).is_dir() { return; } bring(home, &d); }
fn bring(home: &Path, d: &Path) { match disk::pull(&d.join(DISK), &saves(home)) { Ok(_) => { if let Some(s) = stamp(d) { let _ = fs::write(d.join(STAMP), s); } } Err(e) => println!("saves on the virtual hard disk: {e}") } }
/// A save in that folder was replaced or deleted: does the same on the virtual hard disk. If that is not possible, the folder goes back to what the disk has.
pub fn settle(home: &Path, save: &Path) -> std::result::Result<(), String> {
    let all = saves(home); let Ok(p) = save.strip_prefix(&all) else { return Ok(()) }; let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let d = place(home); let v: Vec<String> = p.iter().map(|x| x.to_string_lossy().into_owned()).collect(); let [title, name] = &v[..] else { return Err("This save is in an unknown place.".into()) };
    let r = make_disk(&d).and_then(|_| disk::push(&d.join(DISK), &all, title, name)); if let Err(e) = r { let _ = fs::remove_file(d.join(STAMP)); bring(home, &d); return Err(if matches!(e.raw_os_error(), Some(32 | 33)) { "Close the original Xbox game first, then try again.".into() } else if e.kind() == std::io::ErrorKind::NotFound { "Start an original Xbox game once, then try again.".into() } else { format!("{e}.") }); }
    if let Some(s) = stamp(&d) { let _ = fs::write(d.join(STAMP), s); } Ok(())
}
pub fn start(s: &xbox::Start, files: &Files) -> Result<Child> {
    let data = std::path::absolute(xbox::data(s.home))?; xbox::unpack(s.pack, &data)?; let d = data.join("xemu"); if !d.join(PROGRAM).is_file() { return Err(Error::other("the part for original Xbox games is missing. Choose Check for Updates in the settings to get it")); }
    make_disk(&d)?;
    let wide = s.set.and_then(|s| s.get("old_wide")).is_none() && s.size.0 * 3 > s.size.1 * 4 && xbox::asks_wide(s.iso); // wide for the game and on the screen, or neither
    let more = s.more; let after = |w: &str| more.iter().position(|m| m == w).and_then(|i| more.get(i + 1)); fs::write(d.join("xemu.toml"), settings(&d, files, s.set, s.size, more.iter().any(|m| m == "/mute"), wide))?; xbox::fresh(s, &data, true)?; let _ = fs::remove_file(d.join(LOG));
    let name = s.name.trim();
    let mut c = Command::new(d.join(PROGRAM)); c.current_dir(&d).arg("-config_path").arg(d.join("xemu.toml")).arg("-dvd_path").arg(std::path::absolute(s.iso)?).args(["-crossbar_host", &s.host.to_string(), "-crossbar_video", if wide { "0x90000" } else { "0x80000" }, "-crossbar_name", if name.is_empty() { "Game" } else { name }]).arg("-crossbar_say").arg(data.join(xbox::SAY)).arg("-crossbar_pictures").arg(data.join(xbox::PICTURES));
    if let Some(p) = tune::pad_argument(s.set, s.all) { c.args(["-crossbar_pad", p.trim_start_matches("--pad_setup=")]); } if let Some(k) = after("/keys") { c.args(["-crossbar_keys", k]); }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().inspect(crate::tie)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn finds_the_system_files_by_their_content() {
        let d = std::env::temp_dir().join(format!("crossbar-xemu-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let f = folder(&d); assert_eq!(find(&d), Files::default()); fs::create_dir_all(f.join("bios")).unwrap();
        let mut b = vec![7u8; 512]; b[..2].copy_from_slice(&[0x33, 0xC0]); fs::write(f.join("a.bin"), &b).unwrap(); assert!(find(&d).bad && find(&d).boot.is_none()); b[510..].copy_from_slice(&[0x02, 0xEE]); fs::write(f.join("Ünï.bin"), &b).unwrap(); let x = find(&d); assert_eq!(x.boot, Some(f.join("Ünï.bin"))); assert!(!x.ready() && !chosen(&x, 7, None, false) && words(&x).contains("BIOS"));
        fs::write(f.join("bios/empty.bin"), vec![0u8; 1 << 18]).unwrap(); assert!(!find(&d).ready()); let mut b = vec![0u8; 1 << 20]; b[9] = 1; fs::write(f.join("bios/x.rom"), b).unwrap(); let x = find(&d); assert!(x.ready() && words(&x).starts_with("Found")); assert!(chosen(&x, 7, None, false) && !chosen(&x, 7, None, true));
        let mut s = Set::new(); s.insert("old_engine".into(), "xemu".into()); assert!(chosen(&x, 7, Some(&s), true)); s.insert("old_engine".into(), "built_in".into()); assert!(!chosen(&x, 7, Some(&s), false)); s.insert("old_engine".into(), "xemu".into()); assert!(chosen(&x, 0x45410091, Some(&s), false) && !chosen(&x, 0x45410091, None, false)); s.insert("shape".into(), "fill".into()); let t = settings(Path::new("C:\\A \"b\""), &x, Some(&s), (1920, 1080), true, true); assert!(t.contains("surface_scale = 3\n") && t.contains("\"16x9\"") && t.contains("\"stretch\"") && t.contains("volume_limit = 0.0") && t.contains("Ünï.bin\"\n") && !t.contains('\\') || t.contains("\\\"b")); fs::remove_dir_all(d).unwrap();
    }
}
