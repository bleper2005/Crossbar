//! Crossbar: a console style menu for games of the Xbox 360 (in Xenia) and the original Xbox (in Cxbx-Reloaded).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod boxes; mod bridge; mod disk;
mod config; mod gfx; mod icons; mod library; mod live; mod menu; mod patches; mod pics; mod profile; mod report; mod saves; mod shortcut; mod sound; mod stfs; mod text; mod tune; mod update; mod usb; mod xbox; mod xemu;
use config::Config; use gfx::{Batch, Gfx, Image, WHITE}; use library::Library; use menu::{Do, Key, Menu};
use std::{path::{Path, PathBuf}, process::Child, sync::{mpsc, Arc}, time::{Duration, Instant}};
use winit::{application::ApplicationHandler, event::{ElementState, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop}, keyboard::{Key as K, NamedKey}, window::{Fullscreen, Window, WindowId}};
use windows_sys::Win32::{Foundation::*, UI::{Input::{KeyboardAndMouse::{GetAsyncKeyState, SetFocus, VK_HOME}, XboxController::*}, WindowsAndMessaging::*}};

type Art = (PathBuf, Option<Image>, Option<Image>);
enum News { /** the box of a game, and words about it */ Box(PathBuf, Option<Image>, String), Library(Library), Art(Art), /** a file or folder from Windows, and if it has a game */ Dropped(PathBuf, bool), /** a picture for the viewer */ Look(PathBuf, Option<Image>), /** the shortcut is on the desktop */ Shortcut(std::io::Result<PathBuf>), /** the picture of the game was saved */ Snapped(std::io::Result<PathBuf>), Tiles(Vec<(String, Image)>), /** games and saves on USB; true = only to keep the list current */ Usb(Result<Vec<menu::Found>, String>, saves::Usb, bool), Folder(PathBuf, Vec<menu::Entry>), Saves(saves::Job, Result<String, saves::Trouble>), /** patches for a game were fetched */ Patches(Result<usize, String>), /** true = asked for in the menu */ Update(std::io::Result<update::Found>, bool) }

/// The user's own pictures and the ones that come with Crossbar.
fn tiles(folder: &Path) -> Vec<(String, Image)> {
    let mut f: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x)))).collect(); f.sort(); f.truncate(60);
    let mut v: Vec<_> = f.iter().filter_map(|p| Some((p.file_stem()?.to_string_lossy().to_string(), profile::square(&profile::load(p)?, 256)))).collect();
    v.extend((0..profile::OWN.len()).map(|i| (profile::OWN[i].0.to_string(), profile::own(i)))); v
}
fn load_library(cfg: &Config, tx: mpsc::Sender<News>, pictures: PathBuf, online: bool) {
    let (f, x, c, art, home, real) = (cfg.sources(), cfg.data(), cfg.file.clone(), true, cfg.home.clone(), cfg.boxes);
    std::thread::spawn(move || {
        let lib = library::scan(&f, &x, &c); let isos: Vec<_> = lib.games.iter().map(|g| g.iso.clone()).collect(); let all: Vec<_> = if real { lib.games.iter().map(want).collect() } else { vec![] }; let _ = tx.send(News::Library(lib));
        let mut miss = vec![]; for w in all { match boxes::load(&home, &w.iso) { Some(i) => { if tx.send(News::Box(w.iso, Some(i), String::new())).is_err() { return; } } None => miss.push(w) } }
        if tx.send(News::Tiles(tiles(&pictures))).is_err() { return; }
        if art { for iso in isos { let (c, b) = pics::artwork(&home, &iso); if tx.send(News::Art((iso, c, b))).is_err() { return; } } }
        let mut bad = 0; if online { for w in miss { match boxes::fetch(&home, &w) { Ok(Some(i)) => { bad = 0; if tx.send(News::Box(w.iso, Some(i), String::new())).is_err() { return; } } Ok(None) => bad = 0, Err(e) => { println!("box of {:08X}: {e}", w.id); bad += 1; if bad > 2 { return; } } } } } // without internet it stops early
    });
}
fn want(g: &library::Game) -> boxes::Want { boxes::Want { iso: g.iso.clone(), id: g.id, old: g.old, name: g.disc_name.clone() } }
/// The real boxes, by file.
#[derive(Default)]
struct Boxes(Vec<(PathBuf, gfx::TexId)>);
impl Boxes {
    fn set(&mut self, g: &mut Gfx, m: &mut Menu, iso: PathBuf, i: Option<Image>) { let old: Vec<_> = self.0.iter().filter(|b| b.0 == iso).map(|b| b.1).collect(); self.0.retain(|b| b.0 != iso); if let Some(i) = i { self.0.push((iso, g.load(&i, true))); } self.put(m); for t in old { g.drop_tex(t); } }
    fn put(&self, m: &mut Menu) { m.boxes = m.lib.games.iter().map(|g| self.0.iter().find(|b| b.0 == g.iso).map(|b| b.1)).collect(); m.refresh(); }
}
/// The disc's own art, by file, so a new game can't mix them up.
#[derive(Default)]
struct Covers(Vec<(PathBuf, gfx::TexId, gfx::TexId)>, Vec<(PathBuf, Image)>);
impl Covers {
    fn add(&mut self, g: &mut Gfx, a: Art) {
        if self.0.iter().any(|c| c.0 == a.0) { return; } let Some(c) = a.1 else { return };
        self.1.push((a.0.clone(), profile::square(&c, 256))); let c = g.load(&c, true); let b = a.2.map_or(WHITE, |b| g.load(&b, false)); self.0.push((a.0, c, b));
    }
    /// Forgets the artwork of one game, so it can be loaded again.
    fn forget(&mut self, g: &mut Gfx, m: &mut Menu, iso: &Path) { self.1.retain(|c| c.0 != iso); let mut old = vec![]; self.0.retain(|c| { let k = c.0 != iso; if !k { old.extend([c.1, c.2]); } k }); self.put(m); for t in old { g.drop_tex(t); } }
    fn put(&self, m: &mut Menu) { m.covers = m.lib.games.iter().map(|g| self.0.iter().find(|c| c.0 == g.iso).map(|c| (c.1, c.2))).collect(); }
}

/// Pictures to choose from for the profile, and the one in use.
#[derive(Default)]
struct Tiles { own: Vec<(String, Image)>, all: Vec<(String, Image)> }
impl Tiles {
    fn put(&mut self, g: &mut Gfx, m: &mut Menu, c: &Covers) {
        for t in m.tiles.drain(..) { g.drop_tex(t.1); }
        let n = self.own.len().saturating_sub(profile::OWN.len()); self.all = self.own[..n].to_vec();
        self.all.extend(m.lib.games.iter().filter_map(|x| c.1.iter().find(|c| c.0 == x.iso).map(|c| (x.name.clone(), c.1.clone())))); self.all.extend_from_slice(&self.own[n..]);
        m.tiles = self.all.iter().map(|(n, i)| (n.clone(), g.load(i, true))).collect(); Self::me(g, m);
    }
    fn me(g: &mut Gfx, m: &mut Menu) { if let Some(t) = m.me.take() { g.drop_tex(t); } if !m.lib.profile.as_os_str().is_empty() { m.me = profile::load(&m.lib.profile.join("tile_64.png")).map(|i| g.load(&i, true)); } m.refresh(); }
}
/// Applies a new name or picture. Gives back the message to show.
fn change_profile(m: &mut Menu, g: &mut Gfx, t: &Tiles, dir: &Path, d: Do) -> String {
    let p = m.lib.profile.clone();
    match d {
        Do::Rename(n) => match profile::rename(&p, dir, &n) { Ok(()) => { m.lib.gamertag = n; m.refresh(); "Name changed".into() } Err(e) => format!("Name not changed: {e}") },
        Do::Picture(i) => match profile::picture(&p, dir, &t.all[i].1) { Ok(()) => { Tiles::me(g, m); m.cfg.pic = profile::OWN.iter().position(|o| o.0 == t.all[i].0).map_or(0, |n| n as u32 + 1); "Picture changed".into() } Err(e) => format!("Picture not changed: {e}") },
        _ => String::new(),
    }
}

/// What is in a folder: other folders and disc images. Empty = the drives.
fn look_into(p: &Path) -> Vec<menu::Entry> {
    use std::os::windows::fs::MetadataExt; let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    if p.as_os_str().is_empty() {
        let mut v: Vec<menu::Entry> = saves::letters().into_iter().filter_map(|l| saves::drive(format!("{l}:\\").into())).map(|d| menu::Entry { path: d.root, name: d.name, size: d.free, dir: true, game: false }).collect();
        if let Some(h) = std::env::var_os("USERPROFILE") { for n in ["Downloads", "Desktop"] { let p = Path::new(&h).join(n); if p.is_dir() { v.push(menu::Entry { path: p, name: n.into(), size: 0, dir: true, game: false }); } } } return v;
    }
    let mut v: Vec<menu::Entry> = std::fs::read_dir(p).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; let p = e.path(); if m.file_attributes() & 6 != 0 || (!m.is_dir() && !library::is_iso(&p)) { return None; } // not the hidden ones
        Some(menu::Entry { name: if m.is_dir() { name(&p) } else { p.file_stem()?.to_string_lossy().into() }, size: m.len(), dir: m.is_dir(), game: m.is_file() && library::is_game(&p), path: p }) }).collect();
    v.sort_by_key(|e| (!e.dir, e.name.to_lowercase())); v.truncate(2000); v
}
/// Reads the USB drives in the background.
fn look_usb(m: &Menu, dir: &Path, tx: &mpsc::Sender<News>, quiet: bool) {
    let (e, o, a, tx, at, g) = (loader(&m.cfg, dir), m.cfg.folder(0), m.cfg.usb_folders.clone(), tx.clone(), places(m), m.lib.games.clone());
    std::thread::spawn(move || { let s = saves::scan(&at, &g); let _ = tx.send(News::Usb(usb::find(&e, &o, &a), s, quiet)); });
}
fn places(m: &Menu) -> saves::Places { let mut p = saves::Places::new(&m.lib, &m.cfg.home, &m.cfg.usb_folders); p.engines = m.lib.games.iter().filter(|g| g.old).filter_map(|g| Some((g.id, m.cfg.tuned.get(&g.file())?.clone()))).collect(); p }

// ---- starting and ending games ----
fn engine(cfg: &Config, dir: &Path) -> PathBuf { if cfg.engine.as_os_str().is_empty() { dir.join("engine").join("Crossbar Engine.exe") } else { cfg.engine.clone() } }
fn loader(cfg: &Config, dir: &Path) -> PathBuf { engine(cfg, dir).with_file_name("x360iso.exe") }
/// With a host window the emulator draws inside of it and never has a window of its own.
/// A second start writes the game of its shortcut into this file, for the Crossbar that is already open.
const ASKED: &str = "start.txt";
/// Starts the game with this file, or says that it is gone.
fn begin(m: &mut Menu, p: &str) -> Option<(usize, Instant)> {
    let same = |a: &Path| std::path::absolute(a).is_ok_and(|a| a.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&p.replace('/', "\\")));
    match m.lib.games.iter().position(|g| same(&g.iso)).and_then(|i| m.start(i)) { Some(Do::Play(i)) => Some((i, Instant::now())), _ => { m.say("This game is not in Crossbar any more"); None } }
}
/// All settings for a game, in the words of the emulator.
fn extras(m: &Menu, i: usize) -> Vec<String> {
    let g = &m.lib.games[i]; let f = g.file(); let own = m.cfg.tuned.get(&f); let mut v = update::arguments(&m.fixes, g.id); v.extend(tune::arguments(own)); v.extend(tune::pad_argument(own, &m.cfg.pad));
    match m.cfg.patched.get(&f).map(|on| patches::arguments(&m.cfg.home, g.id, on)) { Some(Ok(a)) => v.extend(a), Some(Err(e)) => println!("patches: {e}"), None => {} } v
}
fn start_game(cfg: &Config, iso: &Path, dir: &Path, host: usize, cheats: bool, better: &[String]) -> std::io::Result<Child> {
    let e = engine(cfg, dir); let data = cfg.data(); std::fs::create_dir_all(&data)?;
    if !e.is_file() { return Err(std::io::Error::other(format!("{} is missing", e.display()))); }
    let mut c = std::process::Command::new(&e); c.current_dir(e.parent().unwrap_or(dir)).arg(format!("--storage_root={}", data.display())).arg(format!("--host_window={host}"));
    c.arg("--fullscreen=false").arg("--guide_button=false").arg(format!("--cheat_menu={cheats}")).arg("--first_profile_name=Player").args(better).args(&cfg.extra_args).arg(iso).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().inspect(tie)
}
/// Starts a game with the engine of its console.
fn launch(m: &Menu, i: usize, dir: &Path, host: usize, size: (u32, u32), pads: usize) -> std::io::Result<xbox::Proc> {
    let g = &m.lib.games[i]; if !g.old { let mut more = extras(m, i); if m.live.joined && m.cfg.tuned.get(&g.file()).is_some_and(|s| s.contains_key("online")) { bridge::prepare(&m.cfg.home, &m.live); more.extend(["--local_live=true".into(), format!("--live_folder={}", bridge::folder(&m.cfg.home).display())]); } return start_game(&m.cfg, &g.iso, dir, host, m.cheats(i), &more).map(|c| xbox::Proc::new(c, false)); }
    let s = xbox::Start { home: &m.cfg.home, pack: &dir.join("engine").join(xbox::PACK), iso: &g.iso, id: g.id, name: &g.name, host, size, pads, set: m.cfg.tuned.get(&g.file()), all: &m.cfg.pad, more: &m.cfg.extra_args_xbox }; let f = xemu::find(&m.cfg.home);
    if xemu::chosen(&f, s.id, s.set, !xbox::saves_in(&xbox::all_saves(s.home), s.id).is_empty()) { xemu::start(&s, &f).map(|c| xbox::Proc::new(c, false).patient()) } else { xbox::start(&s).map(|c| xbox::Proc::new(c, true)) }
}
/// What friends see: the game and the picture.
fn here(m: &Menu, game: Option<usize>) -> live::Here { live::Here { playing: game.and_then(|i| m.lib.games.get(i)).map(|g| live::Playing { id: g.id, name: g.disc_name.clone() }), pic: m.cfg.pic, motto: m.cfg.motto.clone(), hidden: false } }
/// All achievements, also the ones of the real Xbox profile. Names that the person gave their games stay here.
fn earned(m: &Menu) -> Vec<live::Game> {
    let mut v: Vec<live::Game> = vec![]; for g in &m.lib.games { let p = g.points(); if p.3 == 0 || v.iter().any(|x| x.id == g.id) { continue; } v.push(live::Game { id: g.id, name: g.disc_name.clone(), total: p.3 as u32, max: p.1, played: g.played as i64, got: g.achievements.iter().filter(|a| a.done).map(|a| (a.id, a.score, a.when as i64)).collect(), done: p.2 as u32, score: p.0 }); }
    for x in &m.lib.xbox.games { if let Ok(id) = u32::from_str_radix(&x.id, 16) { if x.all > 0 && !v.iter().any(|g| g.id == id) { v.push(live::Game { id, name: x.name.clone(), total: x.all as u32, max: x.max, done: x.unlocked as u32, score: x.score, ..Default::default() }); } } } v
}
/// The whole screen the window is on, or a window.
fn whole(window: bool) -> Option<Fullscreen> { (!window).then_some(Fullscreen::Borderless(None)) }
/// Opens the folder of a file in Windows, with the file selected.
fn show_file(p: &Path) -> bool { use std::os::windows::process::CommandExt; std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().is_ok() }
/// A text file about one game for the Discord server.
fn make_report(m: &Menu, i: usize, dir: &Path, graphics: String, ended: String) -> std::io::Result<PathBuf> {
    let g = &m.lib.games[i]; let var = |n: &str| std::env::var(n).unwrap_or_default(); let mut lines = vec![("Crossbar", VERSION.to_string()), ("Graphics", graphics)]; lines.extend(report::pc()); let own = m.cfg.names.get(&g.file()).map(|_| g.disc_name.clone()).unwrap_or(g.name.clone());
    lines.extend([("Menu style", menu::style(m.dash_no()).to_string()), ("Game settings", Some(tune::words(m.cfg.tuned.get(&g.file()))).filter(|w| !w.is_empty()).unwrap_or("normal".into())), ("Controller", Some(tune::pad_words(m.cfg.tuned.get(&g.file()), &m.cfg.pad)).filter(|w| !w.is_empty()).unwrap_or("normal".into())), ("Patches", m.cfg.patched.get(&g.file()).map_or("none".into(), |v| v.join("; "))), ("Console", if g.old { "original Xbox" } else { "Xbox 360" }.into()), ("Settings that come with Crossbar", update::arguments(&m.fixes, g.id).join(" ")), ("Extra words for the engine", if g.old { &m.cfg.extra_args_xbox } else { &m.cfg.extra_args }.join(" ")), ("Last ended", ended)]);
    let secret = vec![var("USERNAME"), var("COMPUTERNAME"), var("USERDOMAIN"), m.lib.gamertag.clone(), m.lib.xbox.gamertag.clone()]; let now = menu::date(library::unix(std::time::SystemTime::now()), true).replace("  ", " ").replace('/', "-").replace(':', ".");
    let log = if g.old { xbox::log(&m.cfg.home, g.id).map(|l| report::plain_log(&l, &secret)) } else { report::log_of(&engine(&m.cfg, dir).with_file_name("xenia.log"), g.id, &secret) };
    report::write(&m.cfg.home.join("Problem reports"), log, &report::About { game: own, title: g.id, lines, secret }, &now)
}
/// If this program ever crashes, Windows also ends the emulator, so it can't stay behind unseen.
static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
pub(crate) fn tie(c: &Child) {
    use windows_sys::Win32::System::JobObjects::*; use std::os::windows::io::AsRawHandle;
    let j = *JOB.get_or_init(|| unsafe { let j = CreateJobObjectW(std::ptr::null(), std::ptr::null()); let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed(); i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as *const _, size_of_val(&i) as u32); j as usize });
    if unsafe { AssignProcessToJobObject(j as HANDLE, c.as_raw_handle() as HANDLE) } == 0 { println!("the emulator could not be tied to this program"); }
}
/// Another running program with this name that one of ours has started.
pub(crate) fn also_tied(not: u32, name: &str) -> Option<(u32, std::os::windows::io::OwnedHandle)> {
    use windows_sys::Win32::System::{JobObjects::*, Threading::*}; use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle}; let j = *JOB.get()?; let mut b = [0usize; 130]; // two numbers of 4 bytes, then the list
    if unsafe { QueryInformationJobObject(j as HANDLE, JobObjectBasicProcessIdList, b.as_mut_ptr().cast(), size_of_val(&b) as u32, std::ptr::null_mut()) } == 0 { return None; }
    b[1..].iter().take((b[0] >> 32).min(129)).map(|p| *p as u32).filter(|p| *p != not).find_map(|p| unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, p); if h.is_null() { return None; } let h = OwnedHandle::from_raw_handle(h as _); let (mut n, mut l) = ([0u16; 1024], 1024u32); if QueryFullProcessImageNameW(h.as_raw_handle() as _, 0, n.as_mut_ptr(), &mut l) == 0 || WaitForSingleObject(h.as_raw_handle() as _, 0) == 0 { return None; }
        String::from_utf16_lossy(&n[..l as usize]).rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(name)).then_some((p, h)) })
}
/// The emulator's part of our window.
fn part_of(host: HWND, pid: u32) -> Option<HWND> {
    unsafe extern "system" fn f(h: HWND, p: LPARAM) -> i32 { unsafe {
        let d = &mut *(p as *mut (u32, HWND)); let mut id = 0; GetWindowThreadProcessId(h, &mut id);
        if id == d.0 { d.1 = h; return 0; } 1 } }
    let mut d: (u32, HWND) = (pid, std::ptr::null_mut()); unsafe { EnumChildWindows(host, Some(f), &mut d as *mut _ as LPARAM); } (!d.1.is_null()).then_some(d.1)
}
/// The emulator writes its picture rate into the title once the game draws.
fn draws(h: HWND) -> bool { let t = title(h); t.trim_end().strip_suffix(" FPS").and_then(|t| t.rsplit(' ').next()?.parse::<f32>().ok()).is_some_and(|f| f > 0.5) }
fn title(h: HWND) -> String { let mut b = [0u16; 400]; let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), 400) }.max(0) as usize; String::from_utf16_lossy(&b[..n]) }
/// The Xbox button. Windows leaves it out of the normal controller functions; number 100 of the same library has it.
#[derive(Default)]
struct Button { presses: std::sync::atomic::AtomicU32, /** any button is held */ down: std::sync::atomic::AtomicBool }
fn watch_button(wake: winit::event_loop::EventLoopProxy<()>) -> Arc<Button> {
    use {std::sync::atomic::Ordering::Relaxed, windows_sys::Win32::System::LibraryLoader::*}; let b = Arc::new(Button::default()); let out = b.clone();
    std::thread::spawn(move || unsafe {
        let n: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect(); let lib = LoadLibraryExW(n.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32); let get = if lib.is_null() { None } else { GetProcAddress(lib, 100 as *const u8) }; let get: Option<unsafe extern "system" fn(u32, *mut u32) -> u32> = std::mem::transmute(get);
        let (mut on, mut was, mut home, mut look) = ([false; 4], [0u32; 4], false, Instant::now() - Duration::from_secs(9));
        loop {
            let all = look.elapsed().as_secs() >= 3; if all { look = Instant::now(); } let mut down = false; let mut hit = false; // asking for missing controllers is slow
            if let Some(get) = get { for i in 0..4 { if !on[i] && !all { continue; } let mut s = [0u32; 8]; on[i] = get(i as u32, s.as_mut_ptr()) == 0; let w = if on[i] { s[1] & 0xFFFF } else { 0 }; down |= w != 0; hit |= w & 0x400 != 0 && was[i] & 0x400 == 0; was[i] = w; } }
            let h = GetAsyncKeyState(VK_HOME as i32) < 0; hit |= h && !home; home = h; b.down.store(down, Relaxed);
            if hit { b.presses.fetch_add(1, Relaxed); if wake.send_event(()).is_err() { return; } } std::thread::sleep(Duration::from_millis(12));
        }
    }); out
}
/// What the window shows now, with the game in it.
fn picture_of(h: HWND, w: i32, he: i32) -> Option<Image> {
    use windows_sys::Win32::{Graphics::Gdi::*, Storage::Xps::PrintWindow};
    unsafe {
        let dc = GetDC(h); let m = CreateCompatibleDC(dc); let b = CreateCompatibleBitmap(dc, w, he); let old = SelectObject(m, b); let ok = PrintWindow(h, m, 2 | 1); SelectObject(m, old); // 1 = without a frame, 2 = also what the graphics card drew
        let mut i: BITMAPINFO = std::mem::zeroed(); i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -he, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut px = vec![0u8; (w * he * 4) as usize];
        let n = GetDIBits(m, b, 0, he as u32, px.as_mut_ptr().cast(), &mut i, DIB_RGB_COLORS); DeleteObject(b); DeleteDC(m); ReleaseDC(h, dc); if ok == 0 || n == 0 { return None; }
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); p[3] = 255; } Some(Image { w: w as u32, h: he as u32, px })
    }
}
/// Back and Start together on any Xbox controller, also while another window has the focus.
fn quit_buttons() -> bool { (0..4).any(|i| unsafe { let mut s: XINPUT_STATE = std::mem::zeroed(); XInputGetState(i, &mut s) == 0 && s.Gamepad.wButtons as u32 & 0x30 == 0x30 }) }

// ---- the window ----
/// Messages to the emulator: hold the game or go on, and open the cheat menu.
const HOLD: u32 = WM_APP + 0x50; const CHEATS: u32 = WM_APP + 0x51;
const VERSION: &str = env!("CARGO_PKG_VERSION");
struct App {
    live: live::Live, live_rev: u64, /** last look at what the game wants */ bridged: Instant, /** shown over the game as soon as it is on the screen */ words: String, dir: PathBuf, /** updates come from here instead of GitHub, for tests */ from: String, cfg: Config, win: Option<Arc<Window>>, gfx: Option<Gfx>, art: text::Art, batch: Batch, menu: Option<Menu>, covers: Covers, boxes: Boxes, /** may ask the internet for boxes */ online: bool, /** the switch as it was */ real: bool, sound: sound::Sound, silent: bool, hidden: bool,
    rx: mpsc::Receiver<News>, tx: mpsc::Sender<News>, last: Instant, /** which game ended last, and how */ ended: Option<(PathBuf, String)>, /** the game's picture behind the open Guide */ snap: Option<Image>, /** games that ended since the library was last read */ played: Vec<PathBuf>, /** the game of the shortcut that started Crossbar */ begin: Option<String>, /** last look for a shortcut */ asked: Instant, pads: Option<gilrs::Gilrs>, held: Option<(Key, Instant)>, stick: Option<Key>, focus: bool,
    game: Option<(xbox::Proc, usize, Instant)>, want: Option<(usize, Instant)>, combo: Option<Instant>, isos: Vec<PathBuf>, look: Instant, end: Option<Instant>, frames: u32, stop_after: Option<Instant>, cursor: Instant, quit_after: Option<f32>, press: Option<Instant>, tiles: Tiles, part: Option<usize>, closing: bool, first: u32, job: Option<usb::Job>, start: Instant, told: u64, keys: Vec<(f32, Key)>,
    /// the Xbox button, and the way back into the game: (with the cheat menu, since)
    button: Option<Arc<Button>>, back: Option<(bool, Instant)>, /** pictures drawn since the Guide opened; then the game can be hidden */ over: Option<(u32, Instant)>, loud: Instant, seen: Instant, next: Option<usize>, leave: Option<Instant>,
}
impl App {
    fn dropped(&self, p: PathBuf) { let tx = self.tx.clone(); std::thread::spawn(move || { let game = if p.is_dir() { look_into(&p).iter().any(|e| e.game) } else { library::is_iso(&p) && library::is_game(&p) }; let _ = tx.send(News::Dropped(p, game)); }); }
    fn key(&mut self, k: Key, held: bool) {
        if self.end.is_some() { return; } let Some(m) = &mut self.menu else { return };
        match m.press(k, held) {
            Some(Do::Play(i)) => self.want = Some((i, Instant::now())),
            Some(Do::Browse(p)) => { let tx = self.tx.clone(); std::thread::spawn(move || { let v = look_into(&p); let _ = tx.send(News::Folder(p, v)); }); }
            Some(d @ (Do::OpenFolder | Do::SystemFolder)) => { let p = if matches!(d, Do::SystemFolder) { xemu::folder(&m.cfg.home) } else { m.cfg.folder(0) }; let _ = std::fs::create_dir_all(&p); if !self.hidden { if let Err(e) = std::process::Command::new("explorer.exe").arg(&p).spawn() { m.say(&format!("Windows could not open it: {e}")); } else if let Some(w) = &self.win { w.set_minimized(true); } } }
            Some(Do::Job(j, yes)) => { let (mut at, tx) = (places(m), self.tx.clone()); at.loader = (loader(&m.cfg, &self.dir), m.cfg.folder(0)); std::thread::spawn(move || { let r = saves::run(&at, &j, yes); let _ = tx.send(News::Saves(j, r)); }); }
            Some(Do::Update) => self.look_for_updates(0, true),
            Some(Do::Look(p)) => { let tx = self.tx.clone(); std::thread::spawn(move || { let i = profile::load(&p); let _ = tx.send(News::Look(p, i)); }); }
            Some(Do::Shortcut(i)) => { let g = &m.lib.games[i]; let (tx, home, iso, name, program, to) = (self.tx.clone(), m.cfg.home.clone(), g.iso.clone(), g.name.clone(), self.dir.join("Crossbar.exe"), self.hidden.then(|| m.cfg.home.clone()));
                std::thread::spawn(move || { let iso = std::path::absolute(&iso).unwrap_or(iso); let _ = tx.send(News::Shortcut(shortcut::make(&program, &home, &iso, &name, to))); }); }
            Some(Do::DeletePic(p)) => { let gone = std::fs::remove_file(&p); if let Err(e) = gone { m.say(&format!("The picture could not be deleted: {e}")); } if let Some(Do::Look(p)) = m.viewed() { let tx = self.tx.clone(); std::thread::spawn(move || { let i = profile::load(&p); let _ = tx.send(News::Look(p, i)); }); } }
            Some(Do::ShowFile(p)) => if !self.hidden { show_file(&p); if let Some(w) = &self.win { w.set_minimized(true); } }
            Some(Do::Art(iso, from)) => { let home = m.cfg.home.clone(); let r = match &from { Some((p, back)) => pics::choose(&home, &iso, p, *back), None => pics::reset(&home, &iso, None) };
                match r { Ok(()) => { m.say(match &from { Some((_, false)) => "This is the cover now", Some(_) => "This is the background now", None => "The artwork of the disc is back" }); if let Some(g) = &mut self.gfx { self.covers.forget(g, m, &iso); if m.cfg.boxes { self.boxes.set(g, m, iso.clone(), boxes::load(&home, &iso)); } } m.refresh(); let tx = self.tx.clone(); std::thread::spawn(move || { let (c, b) = pics::artwork(&home, &iso); let _ = tx.send(News::Art((iso, c, b))); }); } Err(e) => m.say(&format!("That did not work: {e}")) } }
            Some(Do::Snap) => if let (Some(i), Some((_, n, _))) = (self.snap.take(), &self.game) { let (tx, home, iso) = (self.tx.clone(), m.cfg.home.clone(), m.lib.games[*n].iso.clone()); m.snapped(); std::thread::spawn(move || { let _ = tx.send(News::Snapped(pics::save(&home, &iso, &i))); }); } else { m.sounds.push(menu::Snd::No); }
            Some(Do::Report(i)) => { let r = make_report(m, i, &self.dir, self.gfx.as_ref().map(|g| g.adapter.clone()).unwrap_or_default(), self.ended.as_ref().filter(|e| e.0 == m.lib.games[i].iso).map(|e| e.1.clone()).unwrap_or_default());
                match r { Ok(p) => { m.say("Saved. Post the file on the Discord server, under Help."); m.hold_note(); if !self.hidden { if show_file(&p) { if let Some(w) = &self.win { w.set_minimized(true); } } } println!("report: {}", p.display()); } Err(e) => m.say(&format!("The report could not be saved: {e}")) } }
            Some(Do::Patches(id)) => { let (h, tx) = (m.cfg.home.clone(), self.tx.clone()); std::thread::spawn(move || { let _ = tx.send(News::Patches(patches::fetch(&h, id, &update::get).map_err(|e| e.to_string()))); }); }
            Some(Do::Discord) => if !self.hidden { if let Err(e) = std::process::Command::new("explorer.exe").arg("https://discord.gg/CGwVmkdeP6").spawn() { m.say(&format!("Windows could not open it: {e}")); } else if let Some(w) = &self.win { w.set_minimized(true); } }
            Some(Do::Quit) => self.end = Some(Instant::now()),
            Some(d @ (Do::Rename(_) | Do::Picture(_))) => if let Some(g) = &mut self.gfx { let t = change_profile(m, g, &self.tiles, &self.dir, d); m.cfg.save(); m.say(&t); },
            Some(Do::UsbFind) => look_usb(m, &self.dir, &self.tx, false),
            Some(Do::UsbLoad(v)) => match usb::Job::start(&loader(&m.cfg, &self.dir), &m.cfg.folder(0), v, m.cfg.usb_speed, m.cfg.usb_check) { Ok(j) => { self.job = Some(j); self.load(); if let Some(m) = &mut self.menu { m.usb_started(); } } Err(e) => m.usb_over(Err(e)) },
            Some(Do::UsbCancel) => { if let Some(mut j) = self.job.take() { j.cancel(); } m.cfg.unfinished = PathBuf::new(); m.cfg.save(); m.usb_over(Ok("Loading cancelled".into())); }
            Some(Do::NextBox(i)) => { let (w, home, tx) = (want(&m.lib.games[i]), m.cfg.home.clone(), self.tx.clone()); std::thread::spawn(move || { let _ = tx.send(match boxes::next(&home, &w) { Ok((i, t)) => News::Box(w.iso, Some(i), format!("Box {t}")), Err(e) => News::Box(w.iso.clone(), boxes::load(&home, &w.iso), format!("No other box: {e}")) }); }); }
            Some(Do::Saved) => { if self.real != m.cfg.boxes { self.real = m.cfg.boxes; if self.real { load_library(&m.cfg, self.tx.clone(), self.dir.join("Pictures"), self.online); } else { for p in self.boxes.0.iter().map(|b| b.0.clone()).collect::<Vec<_>>() { if let Some(g) = &mut self.gfx { self.boxes.set(g, m, p, None); } } } } m.cfg.save(); if let (Some(w), false) = (&self.win, self.hidden) { if w.fullscreen().is_none() != m.cfg.window { w.set_fullscreen(whole(m.cfg.window)); } } self.look = Instant::now() - Duration::from_secs(60); }
            Some(Do::Resume(c)) => self.back = Some((c, Instant::now())),
            Some(Do::Leave(n)) => { self.next = n; self.leave = Some(Instant::now()); self.close_game(); }
            Some(Do::TurnOff) => { self.end = Some(Instant::now()); if self.game.is_some() { self.closing = true; self.close_game(); } }
            None => {}
        }
    }
    fn look_for_updates(&self, wait: u64, asked: bool) { let (dir, from, tx) = (self.dir.clone(), self.from.clone(), self.tx.clone()); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(wait)); let _ = tx.send(News::Update(update::check(&dir, &from), asked)); }); }
    /// Questions for Crossbar Live and its news.
    fn friends(&mut self) {
        let Some(m) = &mut self.menu else { return }; if let Some(s) = self.live.news(self.live_rev) { self.live_rev = s.rev; for (t, _) in &s.say { println!("live: {t}"); } if let Some((_, i, _)) = &self.game { let g = m.lib.games.get(*i); if g.is_some_and(|g| !g.old) { if let Some((t, false)) = s.say.last() { self.words = t.clone(); } } if bridge::folder(&m.cfg.home).is_dir() { bridge::share(&m.cfg.home, &s); } } let new = s.joined && !m.live.joined; m.live_news(s); if new { self.live.ask(live::Ask::Earned(earned(m))); } }
        if self.game.is_none() { self.words.clear(); } else if let (Some(p), false, true) = (self.part, self.words.is_empty(), m.asleep()) { bridge::words(p as HWND, &std::mem::take(&mut self.words)); }
        if self.part.is_some() && m.live.joined && self.bridged.elapsed().as_millis() > 40 { self.bridged = Instant::now(); bridge::look(&m.cfg.home, &self.live); }
        for a in std::mem::take(&mut m.asks) { self.live.ask(a); } self.live.here(here(m, self.game.as_ref().filter(|_| self.part.is_some()).map(|g| g.1)), m.live_open());
    }
    fn front(&self) -> bool { self.hidden || unsafe { GetForegroundWindow() == self.hwnd() } }
    fn guide_open(&self) -> bool { self.menu.as_ref().is_some_and(|m| m.guide.open) }
    /// The Xbox button: over a game or over the menu.
    fn guide(&mut self) {
        if self.hidden { println!("Xbox button: game shown {}, menu asleep {}, going back {}", self.part.is_some(), self.menu.as_ref().is_some_and(|m| m.asleep()), self.back.is_some()); }
        if !self.front() || self.end.is_some() || self.back.is_some() { return; }
        if !(self.part.is_some() && self.menu.as_ref().is_some_and(|m| m.asleep())) { if self.game.is_none() || self.guide_open() { self.key(Key::Guide, false); } return; }
        let host = self.hwnd(); let t = Instant::now(); let (Some(g), Some(m), Some(p), Some((_, i, _))) = (&mut self.gfx, &mut self.menu, self.part, &self.game) else { return };
        let old = m.lib.games.get(*i).is_some_and(|g| g.old); if old { let _ = std::fs::remove_file(xbox::held(&m.cfg.home)); }
        unsafe { PostMessageW(p as HWND, HOLD, 1, 0); } let mut keep = None; let shot = old.then(|| xbox::held_picture(&m.cfg.home)).flatten().or_else(|| picture_of(host, g.size.0 as i32, g.size.1 as i32)).map(|i| { let t = menu::Shot(g.load(&i, false)); keep = Some(i); t }); self.snap = keep; let got = shot.is_some();
        if let Some(o) = m.guide_over(*i, shot) { g.drop_tex(o); } self.sound.sleep(false); self.over = Some((0, Instant::now())); self.held = None; self.stick = None; self.last = Instant::now(); if !self.hidden { unsafe { SetFocus(host); } } println!("guide opened, game picture: {got}, {} ms", t.elapsed().as_millis());
    }
    /// Back into the game, once nothing is held that the game would notice.
    fn resume(&mut self) {
        let (Some(g), Some(m)) = (&mut self.gfx, &mut self.menu) else { return }; if let (Some(t), None) = (m.guide.take_shot(), self.over) { g.drop_tex(t); } for t in m.trash.drain(..) { g.drop_tex(t); } if m.guide.done() { self.snap = None; }
        let Some((cheats, t)) = self.back else { return }; let Some(p) = self.part else { self.back = None; return }; let held = self.button.as_ref().is_some_and(|b| b.down.load(std::sync::atomic::Ordering::Relaxed)) && t.elapsed().as_millis() < 1500;
        if !m.guide.done() || held { return; } self.back = None; self.over = None; self.held = None; self.loud = Instant::now(); let front = self.front(); let p = p as HWND; unsafe { ShowWindow(p, SW_SHOWNA); PostMessageW(p, HOLD, 0, 0); if cheats { PostMessageW(p, CHEATS, 0, 0); } if front && !self.hidden { SetFocus(p); } } println!("back in the game");
    }
    fn down(&mut self, k: Key) { self.key(k, false); self.held = Some((k, Instant::now() + Duration::from_millis(330))); }
    fn up(&mut self, k: Key) { if self.held.is_some_and(|h| h.0 == k) { self.held = None; } }
    fn pads(&mut self) {
        use gilrs::{Axis, Button::*, EventType::*};
        let mut todo = vec![]; let mut guide = false;
        if let Some(p) = &mut self.pads { while let Some(e) = p.next_event() {
            let ps = p.connected_gamepad(e.id).is_some_and(|g| g.vendor_id() == Some(0x054C)); let map = |b| Some(match b { DPadUp => Key::Up, DPadDown => Key::Down, DPadLeft => Key::Left, DPadRight => Key::Right, South => Key::Enter, Start => Key::Done, West => Key::Erase, LeftTrigger | LeftTrigger2 => Key::TabLeft, RightTrigger | RightTrigger2 => Key::TabRight, East => Key::Back, North => Key::Options, _ => return None });
            match e.event { ButtonPressed(Mode, _) if ps => guide = true, ButtonPressed(b, _) => { if let Some(k) = map(b) { todo.push((Some(k), true, ps)); } } ButtonReleased(b, _) => { if let Some(k) = map(b) { todo.push((Some(k), false, ps)); } }
                AxisChanged(Axis::LeftStickX | Axis::LeftStickY, ..) => { let g = p.gamepad(e.id); let (x, y) = (g.value(Axis::LeftStickX), g.value(Axis::LeftStickY)); let far = if self.stick.is_some() { 0.4 } else { 0.6 };
                    let k = if x.abs().max(y.abs()) < far { None } else if x.abs() > y.abs() { Some(if x > 0. { Key::Right } else { Key::Left }) } else { Some(if y > 0. { Key::Up } else { Key::Down }) };
                    if k != self.stick { if let Some(o) = self.stick { todo.push((Some(o), false, ps)); } if k.is_some() { todo.push((k, true, ps)); } self.stick = k; } }
                _ => {} }
        } }
        if let Some(m) = &mut self.menu { if m.wants_pad() { m.setup.pad = self.pads.as_ref().and_then(pad_now); } }
        if guide { self.guide(); } let on = if self.game.is_none() { self.focus } else { self.guide_open() && self.front() };
        for (k, d, ps) in todo { let k = k.unwrap(); if !d { self.up(k); } else if on { if let Some(m) = &mut self.menu { m.pad = if ps { "ps" } else { "xbox" }; } self.down(k); } }
    }
    fn news(&mut self) {
        while let Ok(n) = self.rx.try_recv() { let (Some(g), Some(m)) = (&mut self.gfx, &mut self.menu) else { return }; match n { News::Box(iso, i, words) => { if m.cfg.boxes || i.is_none() { self.boxes.set(g, m, iso, i); } if !words.is_empty() { m.say(&words); } } News::Library(l) => { let (played, at) = (std::mem::take(&mut self.played), saves::Places::new(&l, &m.cfg.home, &m.cfg.usb_folders)); let v: Vec<saves::Mine> = l.games.iter().filter(|g| m.cfg.backups && played.contains(&g.iso)).flat_map(|g| g.saves.iter().filter(|s| s.size < 300_000_000).map(|s| saves::mine(g, s))).collect();
                if !v.is_empty() { std::thread::spawn(move || for s in v { match saves::automatic(&at, &s, 8) { Ok(true) => println!("save backed up: {}", s.game), Ok(false) => {} Err(saves::Trouble::Failed(e)) => println!("automatic backup: {e}"), Err(_) => {} } }); }
                // the numbers of the games may change
            let now = |i: usize, m: &Menu| m.lib.games.get(i).map(|g| g.iso.clone()); let (a, b) = (self.game.as_ref().and_then(|g| now(g.1, m)), self.want.and_then(|w| now(w.0, m))); m.set_library(l); self.boxes.put(m); if m.live.joined { self.live.ask(live::Ask::Earned(earned(m))); } let find = |p: Option<PathBuf>, m: &Menu| p.and_then(|p| m.lib.games.iter().position(|g| g.iso == p));
            if let (Some(i), Some(g)) = (find(a, m), &mut self.game) { g.1 = i; } if let (Some(i), Some(w)) = (find(b, m), &mut self.want) { w.0 = i; } } News::Art(a) => { self.covers.add(g, a); self.covers.put(m); self.tiles.put(g, m, &self.covers); } News::Dropped(p, game) => { if m.dropped(p, game) { m.cfg.save(); self.look = Instant::now() - Duration::from_secs(60); } } News::Look(p, i) => { let t = i.map(|i| (g.load(&i, true), i.w as f32 / i.h.max(1) as f32)); m.look(&p, t); } News::Shortcut(r) => match r { Ok(p) => { println!("shortcut: {}", p.display()); m.say("The shortcut is on your desktop"); } Err(e) => { println!("shortcut: {e}"); m.say(&format!("The shortcut could not be made: {e}")); } }, News::Snapped(r) => { match &r { Ok(p) => println!("picture saved: {}", p.display()), Err(e) => { println!("picture: {e}"); m.say(&format!("The picture could not be saved: {e}")); } } } News::Usb(r, s, quiet) => m.usb_found(r, s, quiet), News::Folder(p, v) => m.walked(p, v),
            News::Saves(j, r) => { let ok = r.is_ok(); println!("saves: {r:?}"); m.job_over(j, r); if ok { load_library(&m.cfg, self.tx.clone(), self.dir.join("Pictures"), self.online); if !m.usb.drives.is_empty() { look_usb(m, &self.dir, &self.tx, true); } } }
            News::Patches(r) => m.patches_over(r),
            News::Update(r, asked) => { println!("update: {}", match &r { Ok(update::Found::Same) => "nothing new".into(), Ok(update::Found::Games) => "game settings".into(), Ok(update::Found::Xbox) => "the engine for original Xbox games".into(), Ok(update::Found::Ready(v)) => format!("{v} is ready"), Err(e) => format!("{e}") }); m.fixes = update::games(&self.dir);
                match r { Ok(update::Found::Ready(v)) => m.say(&format!("Crossbar {v} is ready. Close Crossbar and open it again to use it.")), Ok(update::Found::Games) => m.say("New settings for your games were added"), Ok(update::Found::Xbox) => m.say("Crossbar can play original Xbox games now"), Ok(update::Found::Same) if asked => m.say("You have the newest version"), Err(_) if asked => m.say("Crossbar could not look for updates. Is the internet on?"), _ => {} } } News::Tiles(t) => { self.tiles.own = t; self.tiles.put(g, m, &self.covers); } } self.covers.put(m); }
    }
    /// Keeps the progress bar going.
    fn load(&mut self) {
        let (Some(j), Some(m)) = (&mut self.job, &mut self.menu) else { return };
        match j.step() {
            usb::Step::Going => { let (bar, left) = j.estimate(); let (at, of) = j.count(); m.loading = Some(menu::Loading { name: j.name().into(), at, of, bar, left, checking: j.checking() });
                if let Some(p) = &j.part { if *p != m.cfg.unfinished { m.cfg.unfinished = p.clone(); m.cfg.save(); } } }
            s => { (m.cfg.usb_speed, m.cfg.usb_check) = j.speeds(); m.cfg.unfinished = PathBuf::new(); m.cfg.save(); self.job = None; self.look = Instant::now() - Duration::from_secs(60); m.usb_over(match s { usb::Step::Failed(e) => Err(e), usb::Step::Finished(t) => Ok(t), _ => unreachable!() }); }
        }
    }
    fn stop_loading(&mut self) { if let Some(mut j) = self.job.take() { j.cancel(); if let Some(m) = &mut self.menu { m.cfg.unfinished = PathBuf::new(); m.cfg.save(); } } }
    fn hwnd(&self) -> HWND {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle}; match self.win.as_ref().and_then(|w| w.window_handle().ok()).map(|h| h.as_raw()) { Some(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND, _ => std::ptr::null_mut() }
    }
    /// The emulator's picture always fills the window.
    fn fit(&self) { if let (Some(p), Some(g)) = (self.part, &self.gfx) { unsafe { SetWindowPos(p as HWND, std::ptr::null_mut(), 0, 0, g.size.0 as i32, g.size.1 as i32, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); } } }
    fn close_game(&self) { if let Some(p) = self.game.as_ref().and_then(|g| part_of(self.hwnd(), g.0.id())) { unsafe { PostMessageW(p, WM_CLOSE, 0, 0); } } }
    fn game(&mut self, el: &ActiveEventLoop) {
        let host = self.hwnd();
        // show the game once it draws; after 75 seconds in any case, so messages can be read
        if self.part.is_none() { if let Some((c, _, t)) = &self.game { if let Some(p) = part_of(host, c.id()) { if (draws(p) && t.elapsed().as_millis() > 1200) || t.elapsed().as_secs() > if title(p).contains("Preloading") { 300 } else { 75 } {
            println!("game picture shown after {:.1} s", t.elapsed().as_secs_f32()); self.part = Some(p as usize); self.seen = Instant::now(); self.fit(); unsafe { ShowWindow(p, SW_SHOWNA); if !self.hidden && GetForegroundWindow() == host { SetFocus(p); } } if let Some(m) = &mut self.menu { m.playing = true; }
        } } } }
        if self.closing && self.game.is_some() && self.end.is_some_and(|e| e.elapsed().as_secs() > self.game.as_ref().map_or(0, |g| g.0.time).max(32) - 20) { el.exit(); return; }
        let close = matches!((&self.game, self.quit_after), (Some(g), Some(q)) if g.2.elapsed().as_secs_f32() > q) || quit_buttons();
        let press = if self.game.is_none() || !close { self.combo = None; false } else { self.combo.get_or_insert_with(Instant::now).elapsed().as_millis() > 1500 };
        if press { self.close_game(); self.combo = Some(Instant::now() + Duration::from_secs(3600)); } // once per press
        self.resume(); let time = self.game.as_ref().map_or(20, |g| g.0.time); if let (Some(t), true, Some(m)) = (self.leave, time > 20, &mut self.menu) { if t.elapsed().as_secs() >= 4 && m.quiet() { m.say("Writing to the virtual hard disk. This can take a moment"); } }
        if self.leave.is_some_and(|t| t.elapsed().as_secs() > time) { self.leave = None; if let Some((c, ..)) = &mut self.game { println!("the game did not close by itself"); c.kill(); } }
        let Some(m) = &mut self.menu else { return };
        if let Some((i, t)) = self.want { if t.elapsed().as_millis() > 750 { self.want = None; let pads = self.pads.as_ref().map_or(1, |p| p.gamepads().count()); match launch(m, i, &self.dir, host as usize, self.gfx.as_ref().map_or((1280, 720), |g| g.size), pads) { Ok(c) => { println!("started {} as {}", m.lib.games[i].name, c.id()); self.game = Some((c, i, Instant::now())) } Err(e) => { m.game_over(); m.say(&format!("The game could not be started: {e}")); } } } }
        if let Some((c, i, t)) = &mut self.game {
            let (code, other) = c.ended(); if other { println!("the game goes on as {}", c.id()); self.part = None; m.playing = false; }
            if let Some(code) = code {
                println!("game ended after {} s, {code}, {} pictures drawn so far", t.elapsed().as_secs(), self.frames);
                let s = t.elapsed().as_secs(); let x = &m.lib.games[*i]; *m.cfg.played.entry(x.time_key()).or_default() += s; m.cfg.last.insert(x.file(), library::unix(std::time::SystemTime::now())); let old = x.old; let sums = if old { vec![] } else { std::fs::read(engine(&m.cfg, &self.dir).with_file_name("xenia.log")).map(|b| patches::sums_in(&String::from_utf8_lossy(&b))).unwrap_or_default() }; if !sums.is_empty() { let v = m.cfg.sums.entry(x.file()).or_default(); for s in sums { if !v.contains(&s) { v.push(s); } } } m.cfg.save(); self.played.push(x.iso.clone()); let short = s < 6;
                let broke = (!code.success() || short) && self.leave.is_none(); self.ended = Some((x.iso.clone(), format!("after {s} s, {code}"))); if broke && self.next.is_none() { m.broke = Some(x.iso.clone()); } self.game = None; self.part = None; self.combo = None; if self.closing { el.exit(); return; } self.sound.sleep(false); m.game_over(); if let (true, Some(t)) = (old && broke, xbox::said(&m.cfg.home)) { println!("the engine says: {t}"); m.say(&t); m.hold_note(); } self.back = None; self.over = None; self.leave = None;
                match self.next.take().and_then(|i| m.start(i)) { Some(Do::Play(i)) => self.want = Some((i, Instant::now())), _ => load_library(&m.cfg, self.tx.clone(), self.dir.join("Pictures"), self.online) } self.held = None; self.last = Instant::now();
                if let (Some(w), false) = (&self.win, self.hidden) { unsafe { if GetForegroundWindow() == host { SetFocus(host); } } w.focus_window(); }
            }
            if m.asleep() && self.loud.elapsed().as_millis() > 1200 { self.sound.sleep(true); }
        }
        if self.asked.elapsed().as_millis() >= 400 { self.asked = Instant::now(); let f = m.cfg.home.join(ASKED); // a shortcut was opened while Crossbar is open; a running game is never closed for it
            if let Ok(p) = std::fs::read_to_string(&f) { let _ = std::fs::remove_file(&f); println!("asked to start {p}"); if self.game.is_none() && self.want.is_none() { if self.job.is_some() { m.say("Wait until the games from the USB drive are loaded"); } else { self.want = begin(m, &p); } } } }
        if self.look.elapsed().as_secs() >= 5 && self.game.is_none() { self.look = Instant::now(); let l = library::iso_list(&m.cfg.sources()); if l != self.isos { self.isos = l; load_library(&m.cfg, self.tx.clone(), self.dir.join("Pictures"), self.online); } }
        if (self.game.is_none() && !m.moving && self.end.is_some_and(|e| e.elapsed().as_millis() > 450)) || self.stop_after.is_some_and(|t| Instant::now() > t) { m.cfg.save(); el.exit(); }
    }
}
/// What the controller does now: the one that was used last, or else the first one.
fn pad_now(p: &gilrs::Gilrs) -> Option<menu::PadNow> {
    use gilrs::{Axis::*, Button::*}; let (_, g) = p.gamepads().max_by_key(|(_, g)| g.state().buttons().map(|b| b.1.timestamp()).chain(g.state().axes().map(|a| a.1.timestamp())).max())?;
    let b = |b| g.button_data(b).map_or(0., |d| d.value()); let all = [South, East, West, North, LeftTrigger, RightTrigger, LeftTrigger2, RightTrigger2, LeftThumb, RightThumb, Select, Start, DPadUp, DPadDown, DPadLeft, DPadRight];
    Some(menu::PadNow { name: g.name().into(), down: all.map(|x| g.is_pressed(x)), sticks: [LeftStickX, LeftStickY, RightStickX, RightStickY].map(|a| g.value(a)), triggers: [b(LeftTrigger2), b(RightTrigger2)] })
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.win.is_some() { return; }
        let mut a = Window::default_attributes().with_title("Crossbar").with_visible(false).with_window_icon(icon());
        a = if self.hidden { a.with_inner_size(winit::dpi::PhysicalSize::new(1920, 1080)).with_position(winit::dpi::PhysicalPosition::new(-9000, -9000)).with_decorations(false).with_active(false) } else { a.with_inner_size(winit::dpi::LogicalSize::new(1280, 720)).with_fullscreen(whole(self.cfg.window)) };
        let w = Arc::new(el.create_window(a).unwrap()); let s = w.inner_size(); let g = match Gfx::new(Some(w.clone()), (s.width.max(1), s.height.max(1))) { Ok(g) => g, Err(e) => { eprintln!("graphics: {e}"); el.exit(); return; } };
        println!("{} {}x{}", g.adapter, s.width, s.height); w.set_visible(true); w.set_cursor_visible(false); self.gfx = Some(g); self.win = Some(w); self.isos = library::iso_list(&self.cfg.sources());
        let lib = library::scan(&self.cfg.sources(), &self.cfg.data(), &self.cfg.file); if !self.cfg.unfinished.as_os_str().is_empty() { usb::clean(&self.cfg.unfinished); self.cfg.unfinished = PathBuf::new(); }
        let old = std::mem::replace(&mut self.cfg.version, VERSION.into()); let mut m = Menu::new(self.cfg.clone(), lib); m.cfg.save(); m.fixes = update::games(&self.dir); if !old.is_empty() && update::newer(VERSION, &old) { m.say(&format!("Crossbar was updated to version {VERSION}")); m.hold_note(); } if self.cfg.updates && (!self.hidden || !self.from.is_empty()) { self.look_for_updates(6, false); } load_library(&m.cfg, self.tx.clone(), self.dir.join("Pictures"), self.online); 
        let _ = std::fs::remove_file(m.cfg.home.join(ASKED)); if let Some(p) = self.begin.take() { m.sounds.clear(); self.want = begin(&mut m, &p); }
        self.menu = Some(m); self.last = Instant::now();
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => { if let Some(m) = &self.menu { m.cfg.save(); } if self.game.is_some() { self.closing = true; self.end = Some(Instant::now()); self.close_game(); } else if self.menu.as_ref().is_some_and(|m| m.moving) { self.end = Some(Instant::now()); } else { el.exit(); } } // the game first
            WindowEvent::Resized(s) => if let Some(g) = &mut self.gfx { g.resize(s.width, s.height); self.fit(); },
            WindowEvent::DroppedFile(p) => self.dropped(p),
            WindowEvent::Focused(f) => { self.focus = f; self.held = None; if let (true, Some(p), false) = (f, self.part, self.menu.as_ref().is_some_and(|m| m.guide.seen())) { unsafe { SetFocus(p as HWND); } } }
            WindowEvent::CursorMoved { .. } => { self.cursor = Instant::now(); if let Some(w) = &self.win { w.set_cursor_visible(true); } }
            WindowEvent::KeyboardInput { event, .. } if (self.game.is_none() || self.guide_open()) && self.menu.as_ref().is_some_and(|m| m.typing()) && event.state == ElementState::Pressed && !matches!(event.logical_key, K::Named(NamedKey::Escape | NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::ArrowLeft | NamedKey::ArrowRight)) => match &event.logical_key {
                K::Named(NamedKey::Backspace) => self.key(Key::Erase, false), K::Named(NamedKey::Enter) => self.key(Key::Done, false),
                _ => if let (Some(m), Some(t)) = (&mut self.menu, &event.text) { for c in t.chars().filter(|c| !c.is_control()) { m.type_char(c); } } },
            WindowEvent::KeyboardInput { event, .. } if !event.repeat && (self.game.is_none() || self.guide_open()) => {
                let k = match &event.logical_key { K::Named(NamedKey::ArrowUp) => Key::Up, K::Named(NamedKey::ArrowDown) => Key::Down, K::Named(NamedKey::ArrowLeft) => Key::Left, K::Named(NamedKey::ArrowRight) => Key::Right, K::Named(NamedKey::Enter) => Key::Enter,
                    K::Named(NamedKey::Escape | NamedKey::Backspace) => Key::Back, K::Named(NamedKey::Tab) => Key::Options, K::Named(NamedKey::PageUp) => Key::TabLeft, K::Named(NamedKey::PageDown) => Key::TabRight,
                    K::Named(NamedKey::Delete) => Key::Erase, K::Character(c) => match c.to_lowercase().as_str() { "a" => Key::Enter, "b" => Key::Back, "x" => Key::Erase, "y" => Key::Options, _ => return }, // like the button hints
                    K::Named(NamedKey::F11) if event.state == ElementState::Pressed => { if let Some(w) = &self.win { let on = w.fullscreen().is_some(); w.set_fullscreen(whole(on)); if let Some(m) = &mut self.menu { m.cfg.window = on; m.cfg.save(); m.set_library(m.lib.clone()); } } return; } _ => return };
                if event.state == ElementState::Pressed { self.down(k); } else { self.up(k); }
            }
            WindowEvent::RedrawRequested => {
                let dt = self.last.elapsed().as_secs_f32().min(0.05); self.last = Instant::now(); let end = self.end; let silent = self.silent; let focus = self.focus || self.hidden;
                let (Some(g), Some(m)) = (&mut self.gfx, &mut self.menu) else { return }; m.tick(dt); self.art.tidy(g);
                let fade = end.map_or(1., |e| 1. - (e.elapsed().as_secs_f32() / 0.4).min(1.)); let v = |x: u32| (x as f32 / 10.).powf(1.5);
                self.sound.update(v(if m.dash > 0 { m.cfg.music360 } else { m.cfg.music }) * m.music_level() * fade * if focus { 1. } else { 0. }, v(m.cfg.sounds) * 1.3, silent); for s in std::mem::take(&mut m.sounds) { self.sound.play(s, m.dash); }
                let gl = m.draw(g, &mut self.art, &mut self.batch); if fade < 1. { self.batch.add(WHITE, [0., 0., 9000., 720.], gfx::Look::color([0., 0., 0., 1. - fade])); }
                if g.frame(&gl, &self.batch, m.cfg.sparkles) { self.frames += 1; if let Some(o) = &mut self.over { o.0 += 1; } } else { std::thread::sleep(Duration::from_millis(10)); }
                // the game's last picture is on the screen now, so the game itself can go out of the way
                if self.over.is_some_and(|o| o.0 >= 2 || o.1.elapsed().as_millis() > 250) { self.over = None; if let Some(p) = self.part { unsafe { ShowWindowAsync(p as HWND, SW_HIDE); } } }
                if self.cursor.elapsed().as_secs() >= 2 { if let Some(w) = &self.win { w.set_cursor_visible(false); } }
            }
            _ => {}
        }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) { self.stop_loading(); self.live.close(); }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let shown = self.part.is_some(); while self.keys.first().is_some_and(|k| if k.0 < 1000. { self.start.elapsed().as_secs_f32() > k.0 } else { shown && self.seen.elapsed().as_secs_f32() > k.0 - 1000. }) { let k = self.keys.remove(0); if k.1 == Key::Guide { self.guide(); } else { self.key(k.1, false); } }
        if self.button.as_ref().is_some_and(|b| b.presses.swap(0, std::sync::atomic::Ordering::Relaxed) > 0) { self.guide(); }
        if self.hidden && self.job.is_some() && self.told != self.start.elapsed().as_secs() { self.told = self.start.elapsed().as_secs(); if let Some(l) = self.menu.as_ref().and_then(|m| m.loading.as_ref()) { println!("{} s: {} {:.1}% left {:?} checking {}", self.told, l.name, l.bar * 100., l.left.map(|x| x.round()), l.checking); } }
        if self.press.is_some_and(|p| Instant::now() > p) { self.press = None; for _ in 0..self.first { self.key(Key::Down, false); } self.key(Key::Enter, false); }
        self.pads(); self.news(); self.friends(); self.load(); self.game(el);
        if let Some((k, t)) = self.held { if Instant::now() >= t { self.held = Some((k, Instant::now() + Duration::from_millis(85))); self.key(k, true); } }
        let asleep = self.menu.as_ref().is_none_or(|m| m.asleep()); let small = self.win.as_ref().is_some_and(|w| w.is_minimized() == Some(true));
        // while a game runs nothing is drawn; in the background only a few pictures per second
        let wait = if self.back.is_some() && asleep { Some(8) } else if asleep || small { Some(200) } else if self.game.is_some() && !self.menu.as_ref().is_some_and(|m| m.guide.seen()) { Some(16) } else if !self.focus && !self.hidden { Some(66) } else { None };
        match wait { Some(ms) => { el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(ms))); if !asleep && !small { if let Some(w) = &self.win { w.request_redraw(); } } } None => { el.set_control_flow(ControlFlow::Poll); if let Some(w) = &self.win { w.request_redraw(); } } }
    }
}
fn icon() -> Option<winit::window::Icon> { let i = text::svg(&icons::svg("game"), 64); winit::window::Icon::from_rgba(i.px, i.w, i.h).ok() }

fn save_png(i: &Image, p: &Path) { let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(p).unwrap()), i.w, i.h); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight); let px: Vec<u8> = i.px.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect(); e.write_header().unwrap().write_image_data(&px).unwrap(); }
fn save_rgba(i: &Image, p: &Path) { let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(p).unwrap()), i.w, i.h); e.set_color(png::ColorType::Rgba); e.write_header().unwrap().write_image_data(&i.px).unwrap(); }
/// Test without a window or sound: plays key presses and saves pictures.
/// steps: u d l r a b y = keys, w<seconds> = wait, s:<name> = picture, f:<name>:<count> = pictures of the next frames, g = game ended, p = Guide over a running game (--shot picture), h = the Xbox button
/// --film <file.mp4>: every frame of the waits at 60 per second, and the sounds with their frame (needs ffmpeg)
fn pictures(server: Option<String>, cfg: Config, settings: &Path, dir: &Path, size: (u32, u32), steps: &str, shot_of: Option<PathBuf>, film: Option<String>) {
    let mut g = Gfx::new(None, size).unwrap(); println!("{}", g.adapter); let mut lib = library::scan(&cfg.sources(), &cfg.data(), settings); if film.is_some() { for x in &mut lib.games { x.played = cfg.last.get(&x.file()).copied().unwrap_or(0); } }
    for x in &lib.games { println!("{} | {:08X} | {} achievements, {} done | {} saves", x.name, x.id, x.achievements.len(), x.achievements.iter().filter(|a| a.done).count(), x.saves.len()); }
    println!("gamertag found: {}", !lib.gamertag.is_empty() && lib.gamertag != "Player"); let cfg_home = cfg.home.clone(); let mut c = Covers::default(); for x in &lib.games { let (a, b) = pics::artwork(&cfg_home, &x.iso); println!("art {:?} {:?}", a.as_ref().map(|a| (a.w, a.h)), b.as_ref().map(|a| (a.w, a.h))); c.add(&mut g, (x.iso.clone(), a, b)); }
    let mut m = Menu::new(cfg, lib); m.fixes = update::games(dir); c.put(&mut m); let mut bx = Boxes::default(); if m.cfg.boxes { for w in m.lib.games.iter().map(want).collect::<Vec<_>>() { let i = boxes::load(&m.cfg.home, &w.iso); if i.is_some() { bx.set(&mut g, &mut m, w.iso, i); } } } let mut ti = Tiles { own: tiles(&dir.join("Pictures")), all: vec![] }; ti.put(&mut g, &mut m, &c); let mut a = text::Art::new(1.); let mut b = Batch::default(); 
    let mut film = film.map(|f| std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", size.0, size.1), "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "10", "-threads", "2", "-pix_fmt", "yuv420p", &f]).stdin(std::process::Stdio::piped()).spawn().unwrap()); let mut frame = 0;
    let mut look = |m: &Menu, g: &mut Gfx| { let gl = m.draw(g, &mut a, &mut b); g.picture(&gl, &b, m.cfg.sparkles) };
    let mut live = server.map(|s| live::Live::new(&cfg_home, &s)); let mut rev = 0;
    for s in steps.split_whitespace() {
        if let ("n", Some(l)) = (s, &mut live) { for a in std::mem::take(&mut m.asks) { println!("asks {a:?}"); l.ask(a); } l.ask(live::Ask::Earned(earned(&m))); l.here(here(&m, None), false); l.ask(live::Ask::Now); let t = Instant::now(); while !l.idle() && t.elapsed().as_secs() < 20 { std::thread::sleep(Duration::from_millis(10)); } if let Some(s) = l.news(rev) { rev = s.rev; println!("live says {:?}, joined {}, ok {}", s.say, s.joined, s.ok); m.live_news(s); } continue; }
        let k = match s { "u" => Key::Up, "d" => Key::Down, "l" => Key::Left, "r" => Key::Right, "a" => Key::Enter, "b" => Key::Back, "y" => Key::Options, "lt" => Key::TabLeft, "rt" => Key::TabRight, "x" => Key::Erase, "st" => Key::Done, "h" => Key::Guide, "P" => { m.setup.pad = Some(menu::PadNow { name: "Xbox Wireless Controller".into(), down: std::array::from_fn(|i| i == 0 || i == 5), sticks: [0.07, -0.04, 0., 0.9], triggers: [0., 0.62] }); continue; } "g" => { m.game_over(); continue; }
            "p" => { m.playing = true; if !m.asleep() { println!("no game is running"); } let t = shot_of.as_ref().and_then(|p| profile::load(p)).map(|i| menu::Shot(g.load(&i, false))); m.guide_over(0, t); continue; }
            _ => { if let Some(t) = s.strip_prefix("z:") { let (seed, n) = t.split_once(':').unwrap(); random_keys(&mut m, &mut g, seed.parse().unwrap(), n.parse().unwrap()); } else if let Some(t) = s.strip_prefix('w') { for _ in 0..(t.parse::<f32>().unwrap() * 60.).round() as u32 { m.tick(1. / 60.); if let Some(f) = &mut film { use std::io::Write; f.stdin.as_mut().unwrap().write_all(&look(&m, &mut g).px).unwrap(); for s in m.sounds.drain(..) { println!("sound {frame} {s:?}"); } frame += 1; } } } else if let Some(n) = s.strip_prefix("s:") { save_png(&look(&m, &mut g), &dir.join(format!("{n}.png"))); } else if let Some(n) = s.strip_prefix("f:") { let (n, c) = n.split_once(':').unwrap(); for i in 0..c.parse::<u32>().unwrap() { m.tick(1. / 60.); save_png(&look(&m, &mut g), &dir.join(format!("{n}{i:02}.png"))); } } continue; } };
        match m.press(k, false) { Some(Do::Play(i)) => { let g = &m.lib.games[i]; println!("would start {} {:?} {}", g.iso.display(), extras(&m, i), if g.old { xbox::settings(m.cfg.tuned.get(&g.file()), size, 1) } else { String::new() }) }, Some(Do::Browse(p)) => { let v = look_into(&p); println!("folder {}: {} entries", p.display(), v.len()); m.walked(p, v); } Some(Do::SystemFolder) => println!("would open {}", xemu::folder(&m.cfg.home).display()), Some(Do::OpenFolder) => println!("would open the games folder"), Some(Do::Discord) => println!("would open the Discord server"), Some(Do::Look(p)) => { let i = profile::load(&p); let t = i.map(|i| (g.load(&i, true), i.w as f32 / i.h.max(1) as f32)); m.look(&p, t); } Some(Do::ShowFile(p)) => println!("would show {}", p.display()), Some(Do::DeletePic(p)) => println!("would delete {}", p.display()), Some(Do::Snap) => { println!("would save a picture"); m.snapped(); } Some(Do::Shortcut(i)) => println!("would make a shortcut for {}", m.lib.games[i].name), Some(Do::Patches(id)) => { let r = patches::fetch(&m.cfg.home.clone(), id, &update::get).map_err(|e| e.to_string()); println!("patches: {r:?}"); m.patches_over(r); }
            Some(Do::Art(iso, from)) => { let h = m.cfg.home.clone(); let r = match &from { Some((p, b)) => pics::choose(&h, &iso, p, *b), None => pics::reset(&h, &iso, None) }; println!("artwork: {r:?}"); c.forget(&mut g, &mut m, &iso); let (a, b) = pics::artwork(&h, &iso); c.add(&mut g, (iso, a, b)); c.put(&mut m); m.refresh(); } Some(Do::Report(i)) => { let p = make_report(&m, i, dir, g.adapter.clone(), String::new()); println!("report: {p:?}"); } Some(Do::Update) => m.say("You have the newest version"),
            Some(Do::Job(j, yes)) => { let mut at = places(&m); at.loader = (loader(&m.cfg, dir), m.cfg.folder(0)); let r = saves::run(&at, &j, yes); println!("saves: {r:?}"); let ok = r.is_ok(); m.job_over(j, r); if ok { let l = library::scan(&m.cfg.sources(), &m.cfg.data(), settings); m.set_library(l); let s = saves::scan(&places(&m), &m.lib.games); let v = usb::find(&loader(&m.cfg, dir), &m.cfg.folder(0), &m.cfg.usb_folders); m.usb_found(v, s, true); } }
            Some(d @ (Do::Rename(_) | Do::Picture(_))) => { let t = change_profile(&mut m, &mut g, &ti, dir, d); println!("{t}"); m.say(&t); } Some(Do::UsbFind) => { let v = usb::find(&loader(&m.cfg, dir), &m.cfg.folder(0), &m.cfg.usb_folders); println!("usb: {:?}", v.as_ref().map(|v| v.iter().map(|f| (f.name.clone(), f.size, f.have)).collect::<Vec<_>>())); let s = saves::scan(&places(&m), &m.lib.games); println!("saves on usb: {:?}", s.saves.iter().map(|s| (&s.game, &s.title, s.console)).collect::<Vec<_>>()); m.usb_found(v, s, false); }
            Some(Do::UsbLoad(v)) => { println!("would load {}", v.len()); m.loading = Some(menu::Loading { name: v[0].name.clone(), at: 1, of: v.len(), bar: 0.37, left: Some(171.), checking: false }); m.usb_started(); } Some(Do::UsbCancel) => { m.usb_over(Ok("Loading cancelled".into())); }
            Some(Do::Quit) => println!("would close"), Some(Do::NextBox(i)) => match boxes::next(&m.cfg.home, &want(&m.lib.games[i])) { Ok((p, t)) => { let iso = m.lib.games[i].iso.clone(); bx.set(&mut g, &mut m, iso, Some(p)); m.say(&format!("Box {t}")); println!("box {t}"); } Err(e) => println!("no other box: {e}") }, Some(Do::Saved) => println!("would save the settings"), Some(Do::Resume(c)) => println!("would go back to the game, cheat menu {c}"), Some(Do::Leave(n)) => println!("would quit the game, next {n:?}"), Some(Do::TurnOff) => println!("would close everything"), None => {} }
        println!("{s}: {:?}", m.sounds); if film.is_none() { m.sounds.clear(); }
    }
    if let Some(mut f) = film { drop(f.stdin.take()); println!("{frame} frames, {}", f.wait().unwrap()); }
}

/// Presses random buttons in the menu that is shown. Nothing it asks for is carried out, so no file can change.
fn random_keys(m: &mut Menu, g: &mut Gfx, mut seed: u64, n: u32) {
    use Key::*; let mut art = text::Art::new(1.); let mut b = Batch::default(); let mut next = |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n }; let (mut plays, mut overs, mut quits, mut seen) = (0, 0, 0, [0u32; 10]);
    for i in 0..n {
        let k = [Up, Down, Down, Down, Left, Right, Right, Enter, Enter, Enter, Back, Options, TabLeft, TabRight, Erase, Done, Guide][next(17) as usize]; seen[m.dash_no()] += 1; let held = next(4) == 0;
        match m.press(k, held) { Some(Do::Play(_)) => { plays += 1; for _ in 0..(next(140)) { m.tick(1. / 60.); } m.playing = true;
                if m.asleep() { overs += 1; m.guide_over(next(m.lib.games.len() as u64) as usize, None); for _ in 0..30 { let k = [Up, Down, Down, Left, Right, Enter, Enter, Back, Options, TabLeft, TabRight, Guide][next(12) as usize]; if let Some(Do::Leave(_) | Do::TurnOff) = m.press(k, next(4) == 0) { quits += 1; } for _ in 0..next(20) { m.tick(1. / 60.); } m.draw(g, &mut art, &mut b); art.tidy(g); if m.guide.done() { m.guide_over(0, None); } } } m.game_over(); }
            Some(Do::TurnOff) => m.game_over(),
            Some(Do::Browse(p)) => { let v = if p.as_os_str().is_empty() { (0..3).map(|i| menu::Entry { path: format!("{i}").into(), name: format!("Drive {i}"), size: 5, dir: true, game: false }).collect() } else { (0..next(6)).map(|i| menu::Entry { path: p.join(format!("{i}")), name: format!("Entry {i}"), size: 7 << 30, dir: i < 3, game: i == 4 }).collect() }; m.walked(p, v); }
            Some(Do::Job(j, _)) => { let r = match next(4) { 0 => Ok("Copied".into()), 1 => Err(saves::Trouble::Replace(1, 2, true)), 2 => Err(saves::Trouble::Which(vec![Default::default(), Default::default()])), _ => Err(saves::Trouble::Failed("test".into())) }; m.job_over(j, r); }
            Some(Do::UsbFind) => { let s = match next(3) { 0 => Default::default(), n => saves::Usb { drives: vec![Default::default()], saves: vec![saves::UsbSave::default(); n as usize * 2], others: vec![Default::default()], kept: vec![Default::default()] } }; let quiet = next(5) == 0; m.usb_found(match next(4) { 0 => Err("test".into()), 1 => Ok(vec![]), n => Ok((0..n * 2).map(|i| menu::Found { path: "x".into(), name: format!("Game {i}"), size: 7 << 30, have: i == 1, bad: i == 2, disc: i < 5 }).collect()) }, s, quiet); }
            Some(Do::UsbLoad(v)) => { m.loading = Some(menu::Loading { name: v[0].name.clone(), at: 1, of: v.len(), bar: 0.4, left: None, checking: false }); m.usb_started(); } Some(Do::UsbCancel) => m.usb_over(Ok("Loading cancelled".into())), Some(Do::Patches(_)) => m.patches_over(if next(3) == 0 { Err("test".into()) } else { Ok(0) }), _ => {} }
        if next(60) == 0 { let l = m.lib.clone(); m.set_library(l); } if next(900) == 0 && m.loading.is_some() { m.usb_over(Err("test".into())); }
        for _ in 0..next(24) { m.tick(1. / 60.); } m.draw(g, &mut art, &mut b); if i % 40 == 0 { m.say("A message"); } art.tidy(g); m.sounds.clear();
    }
    println!("{n} random presses, {plays} starts, Guide over {overs} games, {quits} quits, presses per menu {seen:?}");
}

/// Held as long as this program runs, so there is only one.
static ONLY: std::sync::atomic::AtomicPtr<std::ffi::c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let get = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default(); let mut cfg = Config::load(get("--config").map(PathBuf::from).unwrap_or(dir.join("crossbar.json")));
    if let Some(out) = get("--pictures") { let mut f = PathBuf::from(&out); std::fs::create_dir_all(&f).unwrap(); let s = get("--size").and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1920, 1080)); if let Some(c) = get("--dash") { cfg.dash = c.parse().unwrap(); } if let Some(c) = get("--colour") { cfg.colour = c.parse().unwrap(); cfg.daylight = false; } cfg.intro = args.iter().any(|a| a == "--intro"); let real = std::mem::take(&mut cfg.file); f = f.canonicalize().unwrap(); pictures(get("--live"), cfg, &real, &f, s, &get("--steps").unwrap_or("w1 s:menu".into()), get("--shot").map(PathBuf::from), get("--film")); return; }
    if let Some(p) = get("--icon") { let b = icons::svg("game").replace("</defs>", r##"</defs><rect width="96" height="96" rx="20" fill="#1b2f86"/><path d="M0 62C30 40 60 78 96 48V76a20 20 0 0 1-20 20H20A20 20 0 0 1 0 76z" fill="#4a6be0"/><path d="M0 70C34 50 62 82 96 58" fill="none" stroke="#a9bcff" stroke-width="2"/>"##); save_rgba(&text::svg(&b, 256), Path::new(&p)); return; }
    if args.iter().any(|a| a == "--check") { // silent: opens the sound output at volume 0 and lists controllers
        let mut s = sound::Sound::new(false); s.update(0., 0., false); std::thread::sleep(Duration::from_millis(1200)); println!("sound output: {}", s.state());
        if let Ok(mut g) = gilrs::Gilrs::new() { std::thread::sleep(Duration::from_millis(500)); while g.next_event().is_some() {} for (_, p) in g.gamepads() { println!("controller: {}", p.name()); } }
        println!("xbox controllers for Back + Start: {}", (0..4).filter(|i| unsafe { let mut s: XINPUT_STATE = std::mem::zeroed(); XInputGetState(*i, &mut s) == 0 }).count()); return; }
    let hidden = args.iter().any(|a| a == "--hidden");
    let ask = || if let Some(p) = get("--start") { let f = cfg.home.join(ASKED); let t = cfg.home.join("start.new"); if std::fs::write(&t, p).is_ok() { let _ = std::fs::rename(&t, &f); } };
    if args.iter().any(|a| a == "--second") { ask(); return; } // test: what a second start does, without the window
    if !hidden { unsafe { // a second start only brings the first one to the front and tells it which game to start
        let n: Vec<u16> = "Crossbar.OnlyOne\0".encode_utf16().collect(); ONLY.store(windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, n.as_ptr()), std::sync::atomic::Ordering::Relaxed);
        if GetLastError() == ERROR_ALREADY_EXISTS { ask(); let t: Vec<u16> = "Crossbar\0".encode_utf16().collect(); let h = FindWindowW(std::ptr::null(), t.as_ptr()); if !h.is_null() { SetForegroundWindow(h); } return; } } }
    let from = get("--update-from").unwrap_or_default(); if !hidden || !from.is_empty() { if let Some(v) = update::install(&dir) { // the new program takes over
        println!("installed {v}"); let h = ONLY.load(std::sync::atomic::Ordering::Relaxed); if !h.is_null() { unsafe { CloseHandle(h); } }
        if std::process::Command::new(dir.join("Crossbar.exe")).args(&args).spawn().is_ok() { return; } } }
    let _ = std::fs::create_dir_all(cfg.folder(0));
    let (tx, rx) = mpsc::channel(); let now = Instant::now();
    let mut app = App { live: live::Live::new(&cfg.home, &get("--live").unwrap_or(live::SERVER.into())), live_rev: 0, bridged: Instant::now(), words: String::new(), dir, from, cfg, win: None, gfx: None, art: text::Art::new(1.), batch: Batch::default(), menu: None, covers: Covers::default(), boxes: Boxes::default(), online: !hidden || get("--boxes").is_some(), real: true, sound: sound::Sound::new(hidden), silent: hidden, hidden, rx, tx, last: now, ended: None, snap: None, played: vec![], begin: get("--start"), asked: now, pads: gilrs::GilrsBuilder::new().with_default_filters(false).build().ok(), held: None, stick: None, focus: true,
        game: None, want: None, combo: None, isos: vec![], look: now, end: None, frames: 0, stop_after: get("--seconds").and_then(|s| s.parse().ok()).map(|s| now + Duration::from_secs_f32(s)), cursor: now, quit_after: None, press: None, tiles: Tiles::default(), part: None, closing: false, first: get("--game").and_then(|s| s.parse().ok()).unwrap_or(0), job: None, start: now, told: 0, keys: get("--keys").iter().flat_map(|s| s.split_whitespace()).filter_map(|s| { let (t, k) = s.split_once(':')?; Some((t.parse().ok()?, match k { "u" => Key::Up, "d" => Key::Down, "a" => Key::Enter, "b" => Key::Back, "x" => Key::Erase, "l" => Key::Left, "r" => Key::Right, "y" => Key::Options, "h" => Key::Guide, _ => return None })) }).collect(),
        button: None, back: None, over: None, loud: now, seen: now, next: None, leave: None }; // --keys "5:d 6:a 1003:h": test key presses at those seconds, from 1000 on counted from the game's first picture
    if let (true, Some(p)) = (hidden, get("--drop")) { for p in p.split('|') { app.dropped(p.into()); } }
    if let (true, Some(q)) = (hidden, get("--play")) { app.press = Some(now + Duration::from_secs(5)); app.quit_after = q.parse().ok(); } // test: start the first game, close it after some seconds
    let el = EventLoop::new().unwrap(); if !hidden { app.button = Some(watch_button(el.create_proxy())); } el.run_app(&mut app).unwrap(); println!("{} pictures in {:.1} s", app.frames, now.elapsed().as_secs_f32());
}
