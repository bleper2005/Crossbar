//! Saves and other things on USB drives: what is there, and copying it in both directions.
//! Every copy is read back and compared, and nothing is replaced or deleted before a copy of it is in "Save backups".
use crate::{library::{dirs, size_of, unix, Game, Library, Save}, stfs};
use std::{fs::{self, File}, io::Write, path::{Path, PathBuf}, time::SystemTime};

const FOLDER: &str = "Crossbar Saves";
#[derive(Clone, Default, Debug)]
pub struct Drive { pub root: PathBuf, pub name: String, pub free: u64, pub size: u64 }
/// A save on a USB drive: one that a 360 wrote, or one that Crossbar put there.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct UsbSave { pub path: PathBuf, pub id: u32, pub game: String, pub title: String, /** its name for the game */ pub file: String, pub size: u64, pub when: u64, pub console: bool }
#[derive(Clone, Default, Debug)]
pub struct Other { pub path: PathBuf, pub what: &'static str, pub title: String, pub game: String, pub size: u64, pub when: u64, pub big: bool }
/// Something that was kept from a USB drive exactly as it was.
#[derive(Clone, Default, Debug)]
pub struct Kept { pub path: PathBuf, pub title: String, pub sub: String }
#[derive(Clone, Default, Debug)]
pub struct Usb { pub drives: Vec<Drive>, pub saves: Vec<UsbSave>, pub others: Vec<Other>, pub kept: Vec<Kept> }

#[derive(Clone, Debug, PartialEq)]
pub enum Job { /** save, to this drive, delete it here */ ToUsb(Mine, Option<PathBuf>, bool), AllToUsb(Vec<Mine>, Option<PathBuf>), ToPc(UsbSave, bool), AllToPc(Vec<UsbSave>), /** as it is */ Keep(PathBuf), PutBack(PathBuf, Option<PathBuf>), DeleteUsb(PathBuf, bool), DeleteMine(Mine), Backup(Mine), Restore(Mine, PathBuf), /** delete these installed games from USB */ ClearUsb(Vec<PathBuf>) }
impl Job { /// The same for one certain drive.
    pub fn at(mut self, r: &Path) -> Self { if let Job::ToUsb(_, x, _) | Job::AllToUsb(_, x) | Job::PutBack(_, x) = &mut self { *x = Some(r.into()); } self } }
/// A save on this PC.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Mine { pub path: PathBuf, pub id: u32, pub game: String }
#[derive(Debug)]
pub enum Trouble { /** there is another version already: (times of the old and the new one, where) */ Replace(u64, u64, bool), Which(Vec<Drive>), Failed(String) }
type Done = Result<String, Trouble>;
impl From<std::io::Error> for Trouble { fn from(e: std::io::Error) -> Self { Trouble::Failed(match e.raw_os_error() { Some(112 | 39) => "There is not enough space.".into(), Some(19) => "The USB drive is write protected.".into(), Some(3 | 21 | 55 | 1167) => "The USB drive was removed.".into(), _ => format!("{}.", e.to_string().split(" (os error").next().unwrap_or("").trim_end_matches('.')) }) } }
fn failed<T>(s: impl Into<String>) -> Result<T, Trouble> { Err(Trouble::Failed(s.into())) }

/// Where things are on this PC.
#[derive(Clone, Default)]
pub struct Places { /** the folder of the emulator's profile, empty without one */ pub me: PathBuf, /** Crossbar's own folder */ pub home: PathBuf, /** instead of the real drives, for tests */ pub only: Vec<PathBuf>, /** x360iso.exe and the folder with the loaded games */ pub loader: (PathBuf, PathBuf), /** settings of original Xbox games, which may name their engine */ pub engines: std::collections::HashMap<u32, crate::tune::Set> }
impl Places {
    pub fn new(lib: &Library, home: &Path, only: &[PathBuf]) -> Self { Self { me: lib.profile.ancestors().nth(3).filter(|_| !lib.profile.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_default(), home: home.into(), only: only.to_vec(), ..Default::default() } }
    fn who(&self) -> u64 { self.me.file_name().and_then(|n| u64::from_str_radix(&n.to_string_lossy(), 16).ok()).unwrap_or(0) }
    fn kept(&self) -> PathBuf { self.home.join("USB backups") }
    /// Where a save of an original Xbox game belongs: to the engine that runs the game.
    fn old_saves(&self, id: u32) -> PathBuf { let built_in = crate::xbox::all_saves(&self.home); if crate::xemu::chosen(&crate::xemu::find(&self.home), id, self.engines.get(&id), !crate::xbox::saves_in(&built_in, id).is_empty()) { crate::xemu::saves(&self.home) } else { built_in } }
    /// Saves of xemu are also on its virtual hard disk.
    fn settle(&self, save: &Path) -> Result<(), Trouble> { crate::xemu::settle(&self.home, save).map_err(Trouble::Failed) }
    pub fn backups(&self) -> PathBuf { self.home.join("Save backups") }
}

// ---- drives ----
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn space(root: &Path) -> Option<(u64, u64)> { let p = wide(&root.to_string_lossy()); let (mut a, mut b, mut f) = (0, 0, 0); (unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(p.as_ptr(), &mut a, &mut b, &mut f) } != 0).then_some((a, b)) }
fn label(root: &Path) -> String { let p = wide(&root.to_string_lossy()); let mut n = [0u16; 64]; use std::ptr::null_mut; unsafe { windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(p.as_ptr(), n.as_mut_ptr(), 64, null_mut(), null_mut(), null_mut(), null_mut(), 0); } String::from_utf16_lossy(&n).trim_matches('\0').to_string() }
/// External hard disks look like built-in ones, so Windows is asked how the drive is connected.
fn by_usb(letter: char) -> bool {
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::IO::DeviceIoControl}; let p = wide(&format!("\\\\.\\{letter}:"));
    unsafe { let h = CreateFileW(p.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()); if h == INVALID_HANDLE_VALUE { return false; }
        let ask = [0u32; 3]; let mut b = [0u8; 1024]; let mut n = 0; let ok = DeviceIoControl(h, 0x2D1400, ask.as_ptr().cast(), 12, b.as_mut_ptr().cast(), 1024, &mut n, std::ptr::null_mut()); CloseHandle(h); ok != 0 && n >= 32 && b[28] == 7 }
}
pub fn letters() -> Vec<char> { let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() }; (0..26u8).filter(|i| m & 1 << i != 0).map(|i| (b'A' + i) as char).collect() }
pub fn drive(root: PathBuf) -> Option<Drive> { let (free, size) = space(&root)?; let l = label(&root); let t = root.to_string_lossy().trim_end_matches('\\').to_string(); Some(Drive { name: if l.is_empty() { t } else { format!("{t} {l}") }, root, free, size }) }
pub fn usb_drives(only: &[PathBuf]) -> Vec<Drive> {
    if !only.is_empty() { return only.iter().filter_map(|p| drive(p.clone())).collect(); }
    letters().into_iter().filter(|l| *l != 'C').filter(|l| { let r = format!("{l}:\\"); let k = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide(&r).as_ptr()) }; k == 2 || (k == 3 && by_usb(*l)) }).filter_map(|l| drive(format!("{l}:\\").into())).collect()
}

// ---- looking ----
fn what(kind: u32) -> &'static str { match kind { 1 => "Save", 2 => "Downloaded content", 3 => "Shared game data", 0x1000 => "360 title", 0x4000 => "Installed disc", 0x5000 => "Xbox original game", 0x7000 => "Downloaded game", 0x9000 => "Avatar item", 0x10000 => "Profile", 0x20000 => "Gamer pictures", 0x30000 => "Theme", 0x80000 => "Demo", 0x90000 => "Video", 0xB0000 => "Game update", 0xD0000 => "Arcade game", _ => "Other" } }
fn files_of(p: &Path) -> Vec<PathBuf> { let mut v: Vec<PathBuf> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(); v.sort(); v }
fn stem(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into() }
fn data_of(p: &Path) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(".data"); p.with_file_name(n) }
pub fn scan(at: &Places, games: &[Game]) -> Usb {
    let mut u = Usb { drives: usb_drives(&at.only), ..Default::default() }; let known = |id: u32, other: &str| games.iter().find(|g| g.id == id).map(|g| g.name.clone()).unwrap_or(if other.is_empty() { format!("{id:08X}") } else { other.to_string() });
    for d in &u.drives {
        for who in dirs(&d.root.join("Content")) { for title in dirs(&who) { for kind in dirs(&title) { for f in files_of(&kind) {
            let Some(h) = stfs::head(&f) else { continue }; let (mut size, when) = size_of(&f); size += size_of(&data_of(&f)).0; let game = known(h.title, &h.game);
            if h.kind == 1 { u.saves.push(UsbSave { id: h.title, game, title: if h.name.is_empty() { stem(&f) } else { h.name }, file: stem(&f), size, when, console: true, path: f }); }
            else { u.others.push(Other { what: what(h.kind), title: if h.name.is_empty() { stem(&f) } else { h.name }, game, size, when, big: size > 1 << 30 || data_of(&f).exists(), path: f }); }
        } } } }
        for g in dirs(&d.root.join(FOLDER)) { let n = stem(&g); let Some(id) = n.get(..8).and_then(|n| u32::from_str_radix(n, 16).ok()) else { continue }; let game = known(id, n.get(8..).unwrap_or("").trim_start_matches([' ', '-']));
            for s in dirs(&g) { if stem(&s).ends_with(".new") { continue; } let (size, when) = size_of(&s); u.saves.push(UsbSave { id, game: game.clone(), title: crate::xbox::save_name(&s).unwrap_or_else(|| shown(&stem(&s))), file: stem(&s), size, when, console: false, path: s }); } }
    }
    u.saves.sort_by_key(|s| (s.game.clone(), std::cmp::Reverse(s.when))); u.others.sort_by_key(|o| (o.what, o.game.clone(), o.title.clone())); u.kept = kept(&at.kept()); u
}
/// The name of a save as the menu shows it.
pub fn shown(n: &str) -> String { if n == "savegame.svg" { "Campaign".into() } else { n.into() } }
fn kept(base: &Path) -> Vec<Kept> {
    let mut v = vec![]; for who in dirs(&base.join("Content")) { for title in dirs(&who) { for kind in dirs(&title) { for f in files_of(&kind) { if let Some(h) = stfs::head(&f) { v.push(Kept { title: if h.name.is_empty() { stem(&f) } else { h.name }, sub: format!("{}   {}", what(h.kind), h.game), path: f }); } } } } } v
}
/// Backup copies of a save, newest first: (words, folder)
pub fn backups_of(at: &Places, s: &Mine) -> Vec<(String, PathBuf)> {
    let name = stem(&s.path); let mut v: Vec<(u64, String, PathBuf)> = vec![];
    for g in dirs(&at.backups()) { for t in dirs(&g) { let p = t.join(&name); if !p.is_dir() { continue; } let id = stfs::head(&beside(&p)).map(|h| h.title); if id.map_or(stem(&g) == tidy(&s.game), |i| i == s.id) { v.push((fs::metadata(&t).and_then(|m| m.created()).map(unix).unwrap_or(0), stem(&t), p)); } } }
    v.sort_by_key(|x| std::cmp::Reverse(x.0)); v.into_iter().map(|x| (x.1, x.2)).collect()
}

// ---- copying ----
pub fn tidy(s: &str) -> String { let s: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect(); s.trim().trim_end_matches('.').to_string() }
fn write(p: &Path, b: &[u8], when: Option<SystemTime>) -> std::io::Result<()> { let mut f = File::create(p)?; f.write_all(b)?; if let Some(t) = when { let _ = f.set_modified(t); } f.sync_all()?; drop(f); if fs::read(p)? == b { Ok(()) } else { Err(std::io::Error::other("The copy is not identical, please try again")) } }
fn copy_all(a: &Path, b: &Path) -> std::io::Result<()> { if a.is_dir() { fs::create_dir_all(b)?; for e in fs::read_dir(a)? { let e = e?; copy_all(&e.path(), &b.join(e.file_name()))?; } Ok(()) } else { write(b, &fs::read(a)?, fs::metadata(a)?.modified().ok()) } }
/// The same files with the same contents, in both directions.
pub fn same(a: &Path, b: &Path) -> bool { if a.is_dir() { let n = |p: &Path| fs::read_dir(p).map(|d| d.flatten().count()).ok(); b.is_dir() && n(a) == n(b) && fs::read_dir(a).is_ok_and(|d| d.flatten().all(|e| same(&e.path(), &b.join(e.file_name())))) } else { matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y) } }
/// Virus scanners hold new files for a moment, so this tries again for about two seconds.
fn patient<T>(f: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> { let mut i = 0; loop { match f() { Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33 | 145)) && i < 20 => { i += 1; std::thread::sleep(std::time::Duration::from_millis(100)); } r => return r } } }
fn remove(p: &Path) -> std::io::Result<()> { patient(|| if p.is_dir() { fs::remove_dir_all(p) } else if p.exists() { fs::remove_file(p) } else { Ok(()) }) }
fn rename(a: &Path, b: &Path) -> std::io::Result<()> { patient(|| fs::rename(a, b)) }
/// A new folder for every copy. What a crash left behind goes after an hour.
fn workplace(title: &Path) -> PathBuf {
    const NAME: &str = "Crossbar new save"; for d in dirs(title) { if stem(&d).starts_with(NAME) && fs::metadata(&d).and_then(|m| m.created()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 3600)) { let _ = fs::remove_dir_all(d); } }
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); title.join(format!("{NAME} {}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}
/// Backups and saves on USB keep the emulator's header file next to the folder.
fn beside(p: &Path) -> PathBuf { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(".header"); p.with_file_name(n) }
/// The emulator has it in a folder of its own: title/00000001/name and title/Headers/00000001/name.header
fn header_of(save: &Path) -> PathBuf { let kind = save.parent().unwrap_or(save); kind.parent().unwrap_or(kind).join("Headers").join(kind.file_name().unwrap_or_default()).join(stem(&beside(save))) }
/// Puts a finished folder in the place of another one. The old one only goes once the new one is there.
fn swap(new: &Path, to: &Path) -> std::io::Result<()> {
    if !to.exists() { return rename(new, to); } let mut n = new.file_name().unwrap_or_default().to_os_string(); n.push(".before"); let old = new.with_file_name(n); remove(&old)?;
    rename(to, &old)?; if let Err(e) = rename(new, to) { let _ = rename(&old, to); return Err(e); } let _ = remove(&old); Ok(())
}
/// A copy in "Save backups". Gives back false when this version is already there.
fn backup(at: &Places, game: &str, save: &Path, header: &Path, id: u32) -> Result<bool, Trouble> { backup_as(at, game, save, header, id, "") }
fn backup_as(at: &Places, game: &str, save: &Path, header: &Path, id: u32, mark: &str) -> Result<bool, Trouble> {
    if backups_of(at, &Mine { path: save.into(), id, game: game.into() }).iter().any(|b| same(save, &b.1)) { return Ok(false); }
    let t = crate::menu::date(unix(SystemTime::now()), true).replace('/', "-").replace("  ", " ").replace(':', ".") + mark; let base = at.backups().join(tidy(game)); let mut dir = base.join(&t); let mut i = 2; while dir.exists() { dir = base.join(format!("{t} ({i})")); i += 1; }
    let to = dir.join(stem(save)); let r = (|| -> std::io::Result<()> { fs::create_dir_all(&dir)?; copy_all(save, &to)?; if header.is_file() { copy_all(header, &beside(&to))?; } Ok(()) })(); if r.is_ok() && same(save, &to) { return Ok(true); }
    let _ = fs::remove_dir_all(&dir); r?; failed("The backup copy is not identical, please try again.")
}
const AUTO: &str = " automatic";
/// After a game: a copy if the save changed. Only the newest automatic ones stay, the user's own backups are never removed.
pub fn automatic(at: &Places, s: &Mine, most: usize) -> Result<bool, Trouble> {
    if !s.path.is_dir() || !backup_as(at, &s.game, &s.path, &header_of(&s.path), s.id, AUTO)? { return Ok(false); }
    for (_, p) in backups_of(at, s).into_iter().filter(|b| b.0.contains(AUTO)).skip(most) { let Some(d) = p.parent() else { continue }; remove(&p)?; let _ = remove(&beside(&p)); let _ = fs::remove_dir(d); } Ok(true)
}
/// Console files go to a folder that mirrors the USB drive, so they can be put back in the same place.
fn keep(at: &Places, p: &Path) -> Result<bool, Trouble> {
    let root = p.ancestors().find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Content"))).and_then(|c| c.parent()).ok_or(Trouble::Failed("This file is not in the 360's folder.".into()))?; let to = at.kept().join(p.strip_prefix(root).unwrap());
    if same(p, &to) { return Ok(false); } if to.exists() { let t = crate::menu::date(unix(SystemTime::now()), true).replace(['/', ':'], "-"); let old = at.kept().join("Older").join(format!("{} {t}", stem(&to))); fs::create_dir_all(old.parent().unwrap())?; fs::rename(&to, old)?; }
    fs::create_dir_all(to.parent().unwrap())?; copy_all(p, &to)?; Ok(true)
}
fn time(p: &Path) -> u64 { size_of(p).1 }

struct Source { files: Vec<(String, Vec<u8>)>, header: Vec<u8>, when: SystemTime }
fn read_usb(s: &UsbSave, who: u64) -> Result<Source, Trouble> {
    let when = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s.when);
    if s.console { let b = fs::read(&s.path)?; let files = stfs::files(&b).map_err(|e| Trouble::Failed(format!("This save is damaged: {e}.")))?; return Ok(Source { files, header: stfs::header_for(&b, who, &s.file), when }); }
    fn all(p: &Path, base: &str, v: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> { for e in fs::read_dir(p)? { let e = e?; let n = format!("{base}{}", e.file_name().to_string_lossy()); if e.path().is_dir() { all(&e.path(), &format!("{n}/"), v)?; } else { v.push((n, fs::read(e.path())?)); } } Ok(()) }
    let mut files = vec![]; all(&s.path, "", &mut files)?; if files.is_empty() { return failed("This save is empty."); } let header = fs::read(beside(&s.path)).ok().filter(|h| h.len() > 0x1800).map(|h| stfs::header_for(&h, who, &s.file)).unwrap_or_default(); Ok(Source { files, header, when })
}
fn to_pc(at: &Places, s: &UsbSave, force: Option<bool>) -> Result<bool, Trouble> {
    let old = crate::xbox::is_old(s.id); if old && s.console { return failed("This save of an original Xbox game comes from a 360 and can't be used here."); }
    if !old && at.me.as_os_str().is_empty() { return failed("There is no profile on this PC yet. Start any Xbox 360 game once, then try again."); }
    let src = read_usb(s, at.who())?; let (title, to) = if old { let a = at.old_saves(s.id); let t = a.join(format!("{:08x}", s.id)).join(&s.file); (a, t) } else { let t = at.me.join(format!("{:08X}", s.id)); let to = t.join("00000001").join(&s.file); (t, to) }; let tmp = workplace(&title);
    let r = (|| -> Result<bool, Trouble> {
        for (n, b) in &src.files { let p = tmp.join(n); fs::create_dir_all(p.parent().unwrap())?; write(&p, b, Some(src.when))?; }
        if to.exists() { if same(&tmp, &to) { return Ok(false); } if force.is_none() { return Err(Trouble::Replace(time(&to), s.when, true)); } if force == Some(false) && time(&to) > s.when + 3 { return Err(Trouble::Replace(time(&to), s.when, true)); } backup(at, &s.game, &to, &header_of(&to), s.id)?; }
        fs::create_dir_all(to.parent().unwrap())?; swap(&tmp, &to)?; at.settle(&to)?; if !src.header.is_empty() { let h = header_of(&to); fs::create_dir_all(h.parent().unwrap())?; write(&h, &src.header, None)?; } Ok(true)
    })(); let _ = remove(&tmp); r
}
fn to_usb(at: &Places, s: &Mine, root: &Path, force: Option<bool>) -> Result<bool, Trouble> {
    let base = root.join(FOLDER); let id = format!("{:08X}", s.id); let dir = dirs(&base).into_iter().find(|d| stem(d).to_uppercase().starts_with(&id)).unwrap_or(base.join(format!("{id} {}", tidy(&s.game)))); let to = dir.join(stem(&s.path)); let mut n = to.file_name().unwrap_or_default().to_os_string(); n.push(".new"); let tmp = to.with_file_name(n);
    let need = size_of(&s.path).0; if space(root).is_some_and(|x| x.0 < need + (1 << 20)) { return failed("There is not enough space on the USB drive."); }
    if to.exists() { if same(&s.path, &to) { return Ok(false); } let (old, new) = (time(&to), time(&s.path)); if force.is_none() || (force == Some(false) && old > new + 3) { return Err(Trouble::Replace(old, new, false)); } backup(at, &s.game, &to, &beside(&to), s.id)?; }
    let r = (|| -> Result<bool, Trouble> { remove(&tmp)?; fs::create_dir_all(&dir)?; copy_all(&s.path, &tmp)?; if !same(&s.path, &tmp) { return failed("The copy is not identical, please try again."); } swap(&tmp, &to)?; let h = header_of(&s.path); if h.is_file() { copy_all(&h, &beside(&to))?; } Ok(true) })(); let _ = remove(&tmp); r
}
fn delete_mine(at: &Places, s: &Mine) -> Result<(), Trouble> { let h = header_of(&s.path); backup(at, &s.game, &s.path, &h, s.id)?; remove(&s.path)?; at.settle(&s.path)?; let _ = remove(&h); Ok(()) }
fn one(only: &[PathBuf], root: Option<PathBuf>) -> Result<Drive, Trouble> {
    let mut d = usb_drives(only); if let Some(r) = root { d.retain(|d| d.root == r); } match d.len() { 0 => failed("There is no USB drive. Plug one in and try again."), 1 => Ok(d.remove(0)), _ => Err(Trouble::Which(d)) }
}
fn many(n: usize, same: usize, newer: usize, bad: Vec<String>, place: &str, there: &str) -> Done {
    let mut t = if n == 0 { format!("Nothing new to copy {place}") } else { format!("{n} {} copied {place}", if n == 1 { "save" } else { "saves" }) }; if same > 0 && n > 0 { t += &format!(", {same} already there"); } if newer > 0 { t += &format!(". {newer} {} newer {there} and stayed", if newer == 1 { "is" } else { "are" }); }
    if bad.is_empty() { Ok(t) } else { failed(format!("{t}.  {}", bad.join("  "))) }
}
/// yes: the user already agreed to replace the other version.
pub fn run(at: &Places, j: &Job, yes: bool) -> Done {
    let force = yes.then_some(true);
    match j {
        Job::ToUsb(s, root, mv) => { let d = one(&at.only, root.clone())?; let new = to_usb(at, s, &d.root, force)?; if *mv { delete_mine(at, s)?; return Ok(format!("Moved to {}", d.name)); } Ok(if new { format!("Copied to {}", d.name) } else { format!("This version is already on {}", d.name) }) }
        Job::AllToUsb(v, root) => { let d = one(&at.only, root.clone())?; let (mut n, mut eq, mut newer, mut bad) = (0, 0, 0, vec![]); for s in v { match to_usb(at, s, &d.root, Some(false)) { Ok(true) => n += 1, Ok(false) => eq += 1, Err(Trouble::Replace(..)) => newer += 1, Err(Trouble::Failed(e)) => bad.push(format!("{}: {e}", s.game)), Err(e) => return Err(e) } } many(n, eq, newer, bad, &format!("to {}", d.name), "there") }
        Job::ToPc(s, mv) => { let new = to_pc(at, s, force)?; if *mv { usb_gone(at, &s.path, !s.console, &s.game, s.id)?; return Ok("Moved to this PC".into()); } Ok(if new { "Copied to this PC".into() } else { "This version is already on this PC".into() }) }
        Job::AllToPc(v) => { let (mut n, mut eq, mut newer, mut bad) = (0, 0, 0, vec![]); for s in v { match to_pc(at, s, Some(false)) { Ok(true) => n += 1, Ok(false) => eq += 1, Err(Trouble::Replace(..)) => newer += 1, Err(Trouble::Failed(e)) => bad.push(format!("{}: {e}", s.game)), Err(e) => return Err(e) } } many(n, eq, newer, bad, "to this PC", "here") }
        Job::Keep(p) => Ok(if keep(at, p)? { "Backed up to this PC".into() } else { "This is already backed up".into() }),
        Job::PutBack(p, root) => { let d = one(&at.only, root.clone())?; let to = d.root.join(p.strip_prefix(at.kept()).map_err(|_| Trouble::Failed("This backup was moved.".into()))?); if same(p, &to) { return Ok(format!("This is already on {}", d.name)); }
            if to.exists() { if !yes { return Err(Trouble::Replace(time(&to), time(p), false)); } keep_other(at, &to)?; } fs::create_dir_all(to.parent().unwrap())?; let mut n = to.file_name().unwrap_or_default().to_os_string(); n.push(".new"); let tmp = to.with_file_name(n); let r = copy_all(p, &tmp).and_then(|_| swap(&tmp, &to)); let _ = remove(&tmp); r?; Ok(format!("Put back on {}", d.name)) }
        Job::DeleteUsb(p, big) => { let ours = p.is_dir(); if *big { let d = data_of(p); remove(&d)?; remove(p)?; } else if ours { let id = p.parent().map(|g| stem(g)).and_then(|n| u32::from_str_radix(n.get(..8)?, 16).ok()).unwrap_or(0); let game = p.parent().map(|g| stem(g)).and_then(|n| Some(n.get(8..)?.trim_start_matches([' ', '-']).to_string())).unwrap_or_default(); usb_gone(at, p, true, &game, id)?; } else { usb_gone(at, p, false, "", 0)?; } Ok("Deleted from the USB drive".into()) }
        Job::ClearUsb(v) => crate::usb::find(&at.loader.0, &at.loader.1, &at.only).and_then(|now| crate::usb::clear(&now, v)).map_err(Trouble::Failed), // looks again first
        Job::DeleteMine(s) => { delete_mine(at, s)?; Ok("Deleted. A backup copy was kept.".into()) }
        Job::Backup(s) => Ok(if backup(at, &s.game, &s.path, &header_of(&s.path), s.id)? { "Backup copy made".into() } else { "There is already a backup copy of this version".into() }),
        Job::Restore(s, from) => { if same(from, &s.path) { return Ok("The save is already like this".into()); } let tmp = workplace(s.path.parent().and_then(|p| p.parent()).unwrap_or(&s.path)); let r = (|| -> Result<(), Trouble> { copy_all(from, &tmp)?; if s.path.exists() { backup(at, &s.game, &s.path, &header_of(&s.path), s.id)?; } swap(&tmp, &s.path)?; at.settle(&s.path) })(); let _ = remove(&tmp); r?; if beside(from).is_file() { let h = header_of(&s.path); fs::create_dir_all(h.parent().unwrap())?; copy_all(&beside(from), &h)?; } Ok("The backup copy is in use now".into()) }
    }
}
/// The other version on the USB drive moves out of the way, with its own name in the backups.
fn keep_other(at: &Places, p: &Path) -> Result<(), Trouble> { let t = crate::menu::date(unix(SystemTime::now()), true).replace(['/', ':'], "-"); let to = at.kept().join("Older").join(format!("{} {t}", stem(p))); fs::create_dir_all(to.parent().unwrap())?; copy_all(p, &to)?; Ok(()) }
/// Deletes from USB, after keeping a copy.
fn usb_gone(at: &Places, p: &Path, ours: bool, game: &str, id: u32) -> Result<(), Trouble> {
    if ours { let h = beside(p); backup(at, game, p, &h, id)?; remove(p)?; let _ = remove(&h); if let Some(d) = p.parent() { let _ = fs::remove_dir(d); } } else { keep(at, p)?; remove(p)?; } Ok(())
}
pub fn mine(g: &Game, s: &Save) -> Mine { Mine { path: s.path.clone(), id: g.id, game: g.name.clone() } }

#[cfg(test)]
mod tests {
    use super::*;
    struct Bench { dir: PathBuf, at: Places, stick: PathBuf }
    impl Drop for Bench { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }
    fn bench(n: &str) -> Bench { let dir = std::env::temp_dir().join(format!("crossbar-saves-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&dir); let (me, home, stick) = (dir.join("content/E03000001234ABCD"), dir.join("home"), dir.join("stick")); for d in [&me, &home, &stick] { fs::create_dir_all(d).unwrap(); } Bench { at: Places { me, home, only: vec![stick.clone()], ..Default::default() }, dir, stick } }
    fn save(b: &Bench, text: &[u8], when: u64) -> Mine { let p = b.at.me.join("41560817/00000001/savegame.svg"); fs::create_dir_all(&p).unwrap(); write(&p.join("savegame.svg"), text, Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(when))).unwrap(); let h = header_of(&p); fs::create_dir_all(h.parent().unwrap()).unwrap(); fs::write(h, stfs::header_for(&stfs::tests::package(&[("a", b"1")], 0x41560817, false), 1, "savegame.svg")).unwrap(); Mine { path: p, id: 0x41560817, game: "Game: One".into() } }
    fn text(m: &Mine) -> Vec<u8> { fs::read(m.path.join("savegame.svg")).unwrap() }
    fn console(b: &Bench, text: &[u8]) -> PathBuf { let p = b.stick.join("Content/EB18000000000001/41560817/00000001/savegame.svg"); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, stfs::tests::package(&[("savegame.svg", text)], 0x41560817, true)).unwrap(); p }
    #[test] fn automatic_backups() {
        let b = bench("auto"); let m = save(&b, b"0", 1_700_000_000); assert!(run(&b.at, &Job::Backup(m.clone()), false).is_ok()); assert!(!automatic(&b.at, &m, 3).unwrap(), "the same version is not kept twice");
        for i in 1..=5u64 { save(&b, format!("{i}").as_bytes(), 1_700_000_000 + i * 60); std::thread::sleep(std::time::Duration::from_millis(1100)); assert!(automatic(&b.at, &m, 3).unwrap()); assert!(!automatic(&b.at, &m, 3).unwrap()); }
        let l = backups_of(&b.at, &m); let t: Vec<Vec<u8>> = l.iter().map(|x| fs::read(x.1.join("savegame.svg")).unwrap()).collect(); assert_eq!(t, [b"5", b"4", b"3", b"0"], "{l:?}"); assert!(!l[3].0.contains(AUTO)); assert_eq!(text(&m), b"5");
        assert_eq!(dirs(&dirs(&b.at.backups())[0]).len(), 4, "no empty folders stay");
    }
    #[test] fn there_and_back() {
        let b = bench("a"); let m = save(&b, b"first", 1_700_000_000); assert!(run(&b.at, &Job::ToUsb(m.clone(), None, false), false).unwrap().starts_with("Copied")); assert!(run(&b.at, &Job::ToUsb(m.clone(), None, false), false).unwrap().contains("already"));
        save(&b, b"second", 1_700_000_500); let u = scan(&b.at, &[]); assert_eq!(u.saves.len(), 1); let s = u.saves[0].clone(); assert_eq!((s.id, s.when, s.console, s.game.as_str()), (0x41560817, 1_700_000_000, false, "Game  One"));
        assert!(matches!(run(&b.at, &Job::ToPc(s.clone(), false), false), Err(Trouble::Replace(1_700_000_500, 1_700_000_000, true)))); assert_eq!(text(&m), b"second");
        assert!(run(&b.at, &Job::AllToPc(vec![s.clone()]), false).unwrap().contains("newer here")); assert_eq!(text(&m), b"second");
        run(&b.at, &Job::ToPc(s.clone(), false), true).unwrap(); assert_eq!(text(&m), b"first"); let l = backups_of(&b.at, &m); assert_eq!(l.len(), 1);
        run(&b.at, &Job::Restore(m.clone(), l[0].1.clone()), false).unwrap(); assert_eq!(text(&m), b"second"); assert_eq!(backups_of(&b.at, &m).len(), 2);
        run(&b.at, &Job::ToUsb(m.clone(), None, true), true).unwrap(); assert!(!m.path.exists() && !header_of(&m.path).exists()); let s = scan(&b.at, &[]).saves[0].clone(); run(&b.at, &Job::ToPc(s.clone(), true), false).unwrap(); assert_eq!(text(&m), b"second"); assert!(scan(&b.at, &[]).saves.is_empty()); assert_eq!(size_of(&m.path).1, 1_700_000_500);
        assert_eq!(stfs::head(&header_of(&m.path)).unwrap().title, 0x41560817); assert_eq!(fs::read(header_of(&m.path)).unwrap()[0x371..0x379], 0xE03000001234ABCDu64.to_be_bytes());
    }
    #[test] fn from_a_console() {
        let b = bench("b"); let p = console(&b, b"from the 360"); let before = fs::read(&p).unwrap(); let u = scan(&b.at, &[]); assert_eq!(u.saves.len(), 1); let s = u.saves[0].clone(); assert!(s.console && s.game == "Test Game" && s.title == "A test save");
        run(&b.at, &Job::ToPc(s.clone(), false), false).unwrap(); let m = Mine { path: b.at.me.join("41560817/00000001/savegame.svg"), id: s.id, game: s.game.clone() }; assert_eq!(text(&m), b"from the 360"); assert_eq!(fs::read(&p).unwrap(), before);
        run(&b.at, &Job::DeleteUsb(p.clone(), false), false).unwrap(); assert!(!p.exists()); let k = scan(&b.at, &[]).kept; assert_eq!(k.len(), 1); run(&b.at, &Job::PutBack(k[0].path.clone(), None), false).unwrap(); assert_eq!(fs::read(&p).unwrap(), before);
    }
    #[test] fn original_xbox() {
        let b = bench("x"); let id = 0x5454000E; let p = crate::xbox::all_saves(&b.at.home).join("5454000e").join("0A1B2C3D4E5F"); fs::create_dir_all(&p).unwrap(); let meta: Vec<u8> = [0xFEFFu16].into_iter().chain("Name=My Ünit\r\n".encode_utf16()).flat_map(u16::to_le_bytes).collect(); write(&p.join("SaveMeta.xbx"), &meta, None).unwrap(); write(&p.join("data"), b"one", None).unwrap();
        let l = crate::xbox::saves(&b.at.home, id); assert_eq!(l.len(), 1); assert_eq!(l[0].name, "My Ünit"); let m = Mine { path: l[0].path.clone(), id, game: "An Old Game".into() }; let read = || fs::read(p.join("data")).unwrap();
        assert!(automatic(&b.at, &m, 3).unwrap() && !automatic(&b.at, &m, 3).unwrap()); run(&b.at, &Job::ToUsb(m.clone(), None, false), false).unwrap(); write(&p.join("data"), b"two", None).unwrap(); let c = backups_of(&b.at, &m); assert_eq!(c.len(), 1);
        run(&b.at, &Job::Restore(m.clone(), c[0].1.clone()), true).unwrap(); assert_eq!(read(), b"one"); run(&b.at, &Job::DeleteMine(m.clone()), true).unwrap(); assert!(!p.exists()); let none = Places { me: PathBuf::new(), ..b.at.clone() }; // works without a 360 profile
        let u = scan(&none, &[]); assert_eq!((u.saves.len(), u.saves[0].title.as_str(), u.saves[0].game.as_str()), (1, "My Ünit", "An Old Game")); run(&none, &Job::ToPc(u.saves[0].clone(), false), false).unwrap(); assert_eq!(read(), b"one"); assert_eq!(dirs(&crate::xbox::all_saves(&b.at.home)).len(), 1);
    }
    #[test] fn damaged_changes_nothing() { let b = bench("c"); let m = save(&b, b"good", 1_700_000_000); let p = console(&b, &[9; 20000]); let mut x = fs::read(&p).unwrap(); let n = x.len() - 100; x[n] ^= 1; x[n - 5000] ^= 4; fs::write(&p, x).unwrap(); let s = scan(&b.at, &[]).saves[0].clone(); assert!(matches!(run(&b.at, &Job::ToPc(s.clone(), true), true), Err(Trouble::Failed(_)))); assert_eq!(text(&m), b"good"); assert!(p.exists()); assert!(!dirs(&b.at.me.join("41560817")).iter().any(|d| stem(d).starts_with("Crossbar new"))); }
    #[test] fn saves_of_xemu_are_on_its_disk_too() {
        let b = bench("xemu"); let h = &b.at.home; let d = crate::xemu::place(h); fs::create_dir_all(&d).unwrap(); crate::disk::tests::empty(&d.join("empty disk.qcow2")); let f = crate::xemu::folder(h); fs::create_dir_all(&f).unwrap(); let mut x = vec![7u8; 512]; x[..2].copy_from_slice(&[0x33, 0xC0]); x[510..].copy_from_slice(&[0x02, 0xEE]); fs::write(f.join("a"), &x).unwrap(); let mut x = vec![0u8; 1 << 18]; x[5] = 1; fs::write(f.join("b"), x).unwrap();
        let id = 0x4D530064; let p = crate::xemu::saves(h).join("4d530064").join("AB"); fs::create_dir_all(&p).unwrap(); fs::write(p.join("SaveMeta.xbx"), "Name=Mine\r\n").unwrap(); fs::write(p.join("v"), b"one").unwrap(); crate::xemu::settle(h, &p).unwrap(); let m = Mine { path: p.clone(), id, game: "Old".into() };
        // what the disk has, looked at without the folder
        let on = || { let o = h.join("look"); let _ = fs::remove_dir_all(&o); crate::disk::pull(&d.join("disk.qcow2"), &o).unwrap(); fs::read(o.join("4d530064/AB/v")).ok() }; assert_eq!(on().unwrap(), b"one"); assert_eq!(crate::xbox::saves(h, id).len(), 1);
        run(&b.at, &Job::Backup(m.clone()), false).unwrap(); run(&b.at, &Job::ToUsb(m.clone(), None, false), false).unwrap(); fs::write(p.join("v"), b"two").unwrap(); crate::xemu::settle(h, &p).unwrap(); assert_eq!(on().unwrap(), b"two"); let c = backups_of(&b.at, &m); run(&b.at, &Job::Restore(m.clone(), c[0].1.clone()), false).unwrap(); assert_eq!(on().unwrap(), b"one");
        run(&b.at, &Job::DeleteMine(m.clone()), false).unwrap(); assert!(on().is_none() && crate::xbox::saves(h, id).is_empty()); let u = scan(&b.at, &[]); let s = u.saves.iter().find(|s| s.id == id).unwrap().clone(); run(&b.at, &Job::ToPc(s.clone(), false), false).unwrap(); assert_eq!(on().unwrap(), b"one"); assert_eq!(fs::read(p.join("v")).unwrap(), b"one");
        // a running game holds the disk: nothing changes, not even in the folder
        use std::os::windows::fs::OpenOptionsExt; let hold = fs::OpenOptions::new().read(true).write(true).share_mode(1).open(d.join("disk.qcow2")).unwrap(); assert!(matches!(run(&b.at, &Job::DeleteMine(m.clone()), false), Err(Trouble::Failed(e)) if e.contains("Close"))); drop(hold); crate::xemu::sync(h); assert_eq!(on().unwrap(), b"one"); assert!(p.join("v").exists());
    }
    #[test] fn a_file_is_locked_for_a_moment() { let b = bench("e"); let m = save(&b, b"old", 1_700_000_000); console(&b, b"new"); let s = scan(&b.at, &[]).saves[0].clone(); use std::os::windows::fs::OpenOptionsExt; let f = fs::OpenOptions::new().read(true).share_mode(1).open(m.path.join("savegame.svg")).unwrap();
        let t = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(600)); drop(f); }); run(&b.at, &Job::ToPc(s, false), true).unwrap(); t.join().unwrap(); assert_eq!(text(&m), b"new"); assert_eq!(backups_of(&b.at, &m).len(), 1); }
    #[test] fn several_or_no_drives() { let mut b = bench("d"); let m = save(&b, b"x", 1); let second = b.dir.join("stick2"); fs::create_dir_all(&second).unwrap(); b.at.only.push(second.clone()); assert!(matches!(run(&b.at, &Job::ToUsb(m.clone(), None, false), false), Err(Trouble::Which(d)) if d.len() == 2)); run(&b.at, &Job::ToUsb(m.clone(), Some(second.clone()), false), false).unwrap(); assert!(second.join(FOLDER).is_dir() && !b.stick.join(FOLDER).exists());
        b.at.only = vec![b.dir.join("gone")]; assert!(matches!(run(&b.at, &Job::ToUsb(m.clone(), None, true), false), Err(Trouble::Failed(_)))); assert!(m.path.exists()); b.at.me = PathBuf::new(); }
}
