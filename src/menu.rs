//! The crossbar: what is in it, how it moves and how it is drawn.
//! Sizes and speeds were measured from a 1280x720 recording of a PS3 (unit = 1 of 720 lines).
use crate::{saves::{self, Job, Trouble}, config::Config, gfx::*, pics, tune::{self, OPTS}, library::{Game, Library}, text::{Art, PAD}};
use std::{cell::RefCell, collections::HashMap, path::PathBuf};
#[path = "dash.rs"] mod dash; use dash::{DASHES, SHOWN};
#[path = "shelf.rs"] mod shelf; use shelf::Shelf;
#[path = "friends.rs"] mod friends;
#[path = "guide.rs"] mod guide; pub use guide::Shot; use guide::Guide;
#[path = "setup.rs"] mod setup; pub use setup::{PadNow, ALL}; use setup::Setup;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Up, Down, Left, Right, Enter, Back, Options, TabLeft, TabRight, Erase, Done, /** the Xbox or PS button */ Guide }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snd { Move, Enter, Back, Panel, No, Start, Launch, /** another tab, channel or blade */ Tab, /** a page opens */ Page }
#[derive(Clone, Copy, PartialEq)]
pub enum Set { Dash, Colour, Daylight, Sparkles, Music, Sounds, Cheats, Clock, Intro, Window, Updates, Order, Backups, Boxes }
#[derive(Clone, PartialEq)]
pub enum Act { None, /** the next scan of this game's box */ NextBox(usize), /** look into a folder; empty = all drives */ Browse(PathBuf), IsoMenu(PathBuf), CopyIso(PathBuf), AddIso(PathBuf), DropIso(PathBuf), UseFolder(PathBuf), DropFolder(PathBuf), OpenFolder, /** the page with the friends */ Live, /** of the original Xbox, for xemu */ SystemFiles, SystemInfo, SystemFolder, Update, Discord, /** copies or deletes saves; true = the question was answered */ Job(Box<Job>, bool), UsbSave(usize), UsbOther(usize), Kept(usize), Restores(usize, usize), /** asks first: what happens, the button, then this */ Sure(&'static str, &'static str, Box<Act>), Open, Play(usize), Setting(Set), GameInfo(usize), SaveInfo(usize, usize), TrophyInfo(usize, usize), XboxGame(usize), Profile, EditName, EditMotto, RenameGame(usize), /** the settings of a game; one of them; the choice for it */ Tune(usize), TuneOf(usize, usize), TuneTo(usize, usize, usize), TuneReset(usize), Report(usize), /** all buttons and keys */ Controls, /** the page of a game; play it from there */ GamePage, Start(usize), /** controller settings of a game or ALL; one of them; the choice (none = like all games) */ Pads(usize), PadOf(usize, usize), PadTo(usize, usize, Option<usize>), PadReset(usize), Buttons(usize), ButtonOf(usize, usize), ButtonTo(usize, usize, Option<usize>), PadTest, /** cheats and patches of a game */ Patches(usize), PatchGet(usize), Patch(usize, usize), CheatFor(usize), /** the questions of the first start */ Welcome, /** a favorite or not */ Fav(usize), /** the pictures taken in a game; what to do with the one that is shown */ Pics(usize), AllPics, /** on the Windows desktop */ Shortcut(usize), PicUse(bool), PicFile, PicDelete, /** the disc's artwork again */ ArtBack(usize), Snap, Picture(usize), Usb, Load(usize), Quit, Pick(Set, usize), /** only in the Guide */ Resume, Stay, Ask(Box<Act>), CheatsNow, Leave, Switch(usize), TurnOff }
#[derive(Clone, Copy, PartialEq)]
pub enum Pic { Icon(&'static str), Cover(usize), Tile(usize), Me, /** the picture of an earned achievement: game, number */ Badge(usize, usize), /** the same for a game that is only in the Xbox profile */ Online(usize) }
#[derive(Clone)]
pub struct Item { /** stays the same when the words change */ pub id: String, pub pic: Pic, pub title: String, pub sub: String, pub act: Act, pub kids: Vec<Item>, pub options: Vec<(String, Act)> }
impl Item { fn new(pic: Pic, title: impl Into<String>, sub: impl Into<String>, act: Act) -> Self { let title = title.into(); Self { id: title.clone(), pic, title, sub: sub.into(), act, kids: vec![], options: vec![] } }
    fn id(mut self, s: impl Into<String>) -> Self { self.id = s.into(); self }
    fn named(mut self, s: &str) -> Self { self.title = s.into(); self } }
#[derive(Clone, Default)]
struct List { items: Vec<Item>, sel: usize, pos: f32 }
struct Cat { name: &'static str, icon: &'static str, list: List }
struct Panel { title: String, pos: f32, rows: Vec<(String, Act)>, sel: usize, now: Option<usize>, a: f32, open: bool, before: usize, /** where Back leads to */ up: Option<Act> }
struct Info { pic: Pic, rows: Vec<(String, String)>, text: String, a: f32, open: bool }
// short enough for the two lines of the 360 menus
const KEPT: [&str; 3] = ["It stays on this PC. For the 360 you need the disc again.", "They stay on this PC. For the 360 you need the discs again.", "The 360 did not finish it. Delete it and install it again."];
const ORDERS: [&str; 3] = ["Last Played", "Name", "Time Played"];
/// How well this game was tested, in a word and a sentence. The same list is on the website.
fn tested(g: &Game) -> Option<(&'static str, String)> {
    static ALL: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new(); let v = ALL.get_or_init(|| serde_json::from_str(include_str!("../compatibility.json")).unwrap_or_default()); let id = format!("{:08X}", g.id);
    // GTA IV has the number of its episodes, but only they were tested
    let x = v["games"].as_array()?.iter().find(|x| x["id"] == id.as_str() && (g.id != 0x545407F2 || g.disc_name.contains("Episodes")))?; Some((match x["state"].as_str()? { "green" => "Perfect", "yellow" => "Smaller issues", _ => "Does not work well" }, x["text"].as_str()?.into()))
}
/// The pictures of one or all games, one at a time over the whole screen.
#[derive(Default)]
struct View { /** file and name */ games: Vec<(PathBuf, String)>, /** file, time, which game */ files: Vec<(PathBuf, u64, usize)>, at: usize, tex: Option<(TexId, f32)>, a: f32, open: bool }
#[derive(Clone, Copy, PartialEq)]
enum Phase { Intro, Menu, Leaving, Gone, Returning }

/// What the main program has to do after input or time passed.
pub enum Do { Play(usize), NextBox(usize), Browse(PathBuf), OpenFolder, SystemFolder, Update, Discord, Report(usize), /** load this picture for the viewer */ Look(PathBuf), /** use a picture as cover (false) or background (true) of a game, or none = the disc's */ Art(PathBuf, Option<(PathBuf, bool)>), ShowFile(PathBuf), Shortcut(usize), /** get the patches for this title number */ Patches(u32), DeletePic(PathBuf), /** save the picture of the running game */ Snap, Job(Job, bool), Rename(String), Picture(usize), UsbFind, UsbLoad(Vec<Found>), UsbCancel, Quit, Saved, /** back into the game, and open the cheat menu there */ Resume(bool), /** end the game, then perhaps start this one */ Leave(Option<usize>), TurnOff }

/// A game on a USB drive.
#[derive(Clone)]
pub struct Found { pub path: std::path::PathBuf, pub name: String, pub size: u64, pub have: bool, /** the 360 did not finish installing it */ pub bad: bool, /** installed by a 360, so not an .iso file */ pub disc: bool }
/// Something in a folder: another folder, or a disc image.
#[derive(Clone)]
pub struct Entry { pub path: PathBuf, pub name: String, pub size: u64, pub dir: bool, /** the emulator can start it */ pub game: bool }
/// What the progress page shows.
pub struct Loading { pub name: String, pub at: usize, pub of: usize, pub bar: f32, pub left: Option<f32>, pub checking: bool }

/// The keyboard on the screen.
struct Typing { title: &'static str, text: String, max: usize, row: usize, col: usize, shift: bool, name: bool, game: Option<String>, /** for Crossbar Live */ live: Option<friends::Field>, error: String, a: f32, open: bool }
const KEYS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.!"];
/// Last row: name, first column, columns wide
const WIDE: [(&str, usize, usize); 4] = [("Shift", 0, 2), ("Space", 2, 4), ("Delete", 6, 2), ("Done", 8, 2)];

pub struct Menu {
    cats: Vec<Cat>, cat: usize, cat_pos: f32, stack: Vec<List>, old: Option<List>, depth: f32, panel: Panel, info: Info,
    phase: Phase, clock: f32, pub time: f32, pub lib: Library, pub covers: Vec<Option<(TexId, TexId)>>, /** real boxes, in the order of the games */ pub boxes: Vec<Option<TexId>>, art_now: Option<usize>, art_a: f32, still: f32,
    pub live: crate::live::Shared, /** questions for the server */ pub asks: Vec<crate::live::Ask>, page_live: friends::Page,
    pub sounds: Vec<Snd>, pub cfg: Config, pub pad: &'static str, colour: [f32; 3], light: f32, leaving: usize, list_a: f32, typing: Typing, pub me: Option<TexId>, pub tiles: Vec<(String, TexId)>, pub playing: bool, found: Vec<Found>, pub usb: saves::Usb, /** saves are being copied */ pub moving: bool, walk: Vec<(PathBuf, Vec<Entry>)>, slow: Option<f32>, pub fixes: crate::update::Games, /** a game that stopped by itself, until the menu tells it */ pub broke: Option<PathBuf>, looking: bool, pub loading: Option<Loading>, page: bool, page_a: f32, sure: bool, pub note: String, note_a: f32, note_t: f32,
    /// the menu that is shown now, and the change to another one
    pub dash: usize, /** the PS3 style with the boxes of the games, number 9 */ cov: bool, shelves: Vec<Shelf>, shelf: usize, shelf_pos: f32, sw: Option<f32>, inside: bool, page_in: f32, dialog: f32, tile_a: f32, tile_at: (usize, usize), badges: RefCell<HashMap<(u32, String), TexId>>, disk: RefCell<HashMap<&'static str, Option<(u64, u64)>>>, disk_t: f32,
    pub guide: Guide, pub setup: Setup, view: View, /** textures nobody shows any more */ pub trash: Vec<TexId>,
}

/// The name of a menu style.
pub fn style(dash: usize) -> &'static str { DASHES[dash.min(DASHES.len() - 1)].0 }
/// (name, colour). The first one follows the month.
pub const COLOURS: [(&str, [f32; 3]); 14] = [("By month", [0.; 3]), ("Silver", [0.62, 0.64, 0.67]), ("Gold", [0.80, 0.64, 0.14]), ("Lime", [0.46, 0.68, 0.16]), ("Pink", [0.85, 0.42, 0.56]), ("Green", [0.10, 0.52, 0.20]),
    ("Violet", [0.48, 0.32, 0.74]), ("Sky", [0.10, 0.60, 0.72]), ("Blue", [0.12, 0.26, 0.76]), ("Purple", [0.42, 0.16, 0.60]), ("Amber", [0.86, 0.52, 0.10]), ("Brown", [0.46, 0.29, 0.15]), ("Red", [0.76, 0.12, 0.12]), ("Black", [0.05, 0.05, 0.06])];

fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
fn ease(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }
/// Same curve as the original: 23% of the remaining way per 60th of a second.
fn go(v: &mut f32, to: f32, dt: f32) { *v += (to - *v) * (1. - (-15.7 * dt).exp()); if (to - *v).abs() < 0.0004 { *v = to; } }

pub struct Now { pub month: u32, pub day: u32, pub hour: u32, pub minute: u32 }
pub fn now() -> Now { let t = unsafe { let mut t = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); t }; Now { month: t.wMonth as u32, day: t.wDay as u32, hour: t.wHour as u32, minute: t.wMinute as u32 } }
fn clock(h: u32, m: u32, c24: bool) -> String { if c24 { format!("{h}:{m:02}") } else { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) } }
fn earned(unix: u64, c24: bool, day: bool) -> String { let d = date(unix, c24); if unix == 0 { "Yes, the date is not public".into() } else if day { d.split("  ").next().unwrap_or("").to_string() } else { d } }
/// Day and time for a file name, in the right order when sorted.
pub fn stamp() -> String { let t = unsafe { let mut t = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); t }; format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
fn v_empty(v: &View) -> bool { v.files.is_empty() }
/// Local date and time of a moment.
pub fn date(unix: u64, c24: bool) -> String {
    if unix == 0 { return "Never".into(); }
    use windows_sys::Win32::{Foundation::FILETIME, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let t = (unix + 11_644_473_600) * 10_000_000; let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    unsafe { let mut u = std::mem::zeroed(); let mut l = std::mem::zeroed(); FileTimeToSystemTime(&f, &mut u); SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l); format!("{}/{}/{}  {}", l.wMonth, l.wDay, l.wYear, clock(l.wHour as u32, l.wMinute as u32, c24)) }
}
pub fn size(b: u64) -> String { let k = b as f64; if k >= 1e9 { format!("{:.2} GB", k / 1e9) } else if k >= 1e6 { format!("{:.1} MB", k / 1e6) } else { format!("{:.0} KB", (k / 1e3).ceil()) } }
fn wait_text(s: f32) -> String { if s < 50. { "Less than a minute".into() } else { let m = (s / 60.).round().max(1.) as u32; if m >= 60 { format!("About {} h {} min", m / 60, m % 60) } else if m == 1 { "About 1 minute".into() } else { format!("About {m} minutes") } } }
fn spent(s: u64) -> String { match s { 0..=59 => "Less than a minute".into(), 60..=3599 => format!("{} min", s / 60), _ => format!("{} h {} min", s / 3600, s / 60 % 60) } }

impl Menu {
    pub fn new(cfg: Config, lib: Library) -> Self {
        let intro = cfg.intro; let (dash, cov) = Self::dash_of(&cfg); let cat = Self::home(dash);
        let mut m = Self { cats: vec![], cat, cat_pos: cat as f32, stack: vec![], old: None, depth: 0., panel: Panel { title: String::new(), pos: 0., rows: vec![], sel: 0, now: None, a: 0., open: false, before: 0, up: None },
            info: Info { pic: Pic::Icon("disc"), rows: vec![], text: String::new(), a: 0., open: false }, phase: if intro { Phase::Intro } else { Phase::Menu }, clock: if intro { 0. } else { 9. }, time: 40., lib, covers: vec![], boxes: vec![], art_now: None, art_a: 0., still: 0.,
            sounds: if intro { vec![Snd::Start] } else { vec![] }, live: Default::default(), asks: vec![], page_live: Default::default(), cfg, pad: "xbox", colour: [0.; 3], light: 1., leaving: 0, list_a: 1., typing: Typing { title: "", text: String::new(), max: 15, row: 1, col: 0, shift: true, name: true, game: None, live: None, error: String::new(), a: 0., open: false }, me: None, tiles: vec![], playing: false, found: vec![], usb: saves::Usb::default(), moving: false, walk: vec![], slow: None, fixes: Default::default(), broke: None, looking: false, loading: None, page: false, page_a: 0., sure: false, note: String::new(), note_a: 0., note_t: 0., dash, cov, shelves: vec![], shelf: 0, shelf_pos: 0., sw: None, inside: false, page_in: 1., dialog: 0., tile_a: 1., tile_at: (0, 0), badges: Default::default(), disk: Default::default(), disk_t: 0., guide: Guide::default(), setup: Setup::default(), view: View::default(), trash: vec![] };
        m.setup.open = !m.cfg.greeted; m.names(); m.build(); m.colour = m.target_colour().0; m.light = m.target_colour().1; m
    }
    fn dash_of(c: &Config) -> (usize, bool) { let d = c.dash.min(DASHES.len() - 1); if d == 9 { (0, true) } else { (d, false) } }
    /// The number of the style that is shown.
    pub fn dash_no(&self) -> usize { if self.cov { 9 } else { self.dash } }
    /// Where a menu starts: at the games.
    fn home(dash: usize) -> usize { match dash { 0 => 2, 1 => 1, _ => 0 } }
    /// Puts in the names the user gave.
    fn names(&mut self) { for g in &mut self.lib.games { let f = g.file(); g.name = self.cfg.names.get(&f).unwrap_or(&g.disc_name).clone(); if g.shared || g.old { g.played = self.cfg.last.get(&f).copied().unwrap_or(0); } } self.lib.games.sort_by_key(|g| (std::cmp::Reverse(g.played), g.name.clone())); }
    /// Puts new games in after the folder changed, without losing the place in the menu.
    pub fn set_library(&mut self, lib: Library) {
        let now = self.lib.games.get(self.leaving).map(|g| g.iso.clone()); self.lib = lib; self.names(); if let Some(i) = now.and_then(|p| self.lib.games.iter().position(|g| g.iso == p)) { self.leaving = i; } self.build();
        if self.panel.open && !matches!(self.panel.rows[self.panel.sel].1, Act::Pick(..)) { self.panel.open = false; } // its numbers may mean another game now
        if let Some(i) = self.broke.take().and_then(|p| self.lib.games.iter().position(|g| g.iso == p)) { if self.panel.open || self.info.open || self.typing.open || self.page { self.say("The game stopped by itself"); } else { self.choose("The Game Stopped by Itself", vec![("Start It Again".into(), Act::Play(i)), ("Save a Problem Report".into(), Act::Report(i))]); } }
    }
    /// The USB drives were read.
    pub fn usb_found(&mut self, r: Result<Vec<Found>, String>, usb: saves::Usb, quiet: bool) {
        if quiet { self.usb = usb; if let Ok(v) = r { if self.loading.is_none() { self.found = v; } } self.build(); return; }
        self.looking = false; self.note_t = 0.; self.usb = usb; let r = match r { Ok(v) if !self.usb.drives.is_empty() || !v.is_empty() => Ok(Some(v)), Ok(_) => Ok(None), Err(e) if !self.usb.drives.is_empty() => { self.say(&e); Ok(Some(vec![])) } Err(e) => Err(e) }; let here = self.item().act == Act::Usb && !self.info.open && !self.panel.open && !self.busy();
        match r { Ok(Some(v)) => { self.found = v; self.build(); if here { self.enter(); } }
            Ok(_) if here => self.show(Pic::Icon("usb"), vec![("USB", "No drive found".into())], "Plug in a USB drive and try again. It can have games and saves from your Xbox 360, or .iso files.".into()),
            Err(e) if here => self.show(Pic::Icon("usb"), vec![("USB", "Not readable".into())], e), _ => {} }
    }
    /// Opens the folder that is chosen.
    fn enter(&mut self) { let k = self.item().kids.clone(); if k.is_empty() { self.sounds.push(Snd::No); return; } self.stack.push(List { items: k, sel: 0, pos: 0. }); self.page_in = 0.; self.old = None; self.sounds.push(Snd::Page); }
    /// A folder was read.
    pub fn walked(&mut self, p: PathBuf, v: Vec<Entry>) {
        self.looking = false; if self.slow.take().is_none() { self.note_t = 0.; } if self.item().act != Act::Browse(p.clone()) || self.info.open || self.panel.open || self.typing.open || self.busy() { return; }
        let level = if p.as_os_str().is_empty() { 0 } else { match self.walk.iter().position(|w| w.1.iter().any(|e| e.path == p)) { Some(i) => i + 1, None => return } }; self.walk.truncate(level); self.walk.push((p, v)); self.build(); self.enter();
    }
    /// The folders that were opened one in another, as menu entries.
    fn walk_items(&self, level: usize) -> Vec<Item> {
        let Some((here, list)) = self.walk.get(level) else { return vec![] }; let mut v = vec![]; let used = |p: &PathBuf| (0..self.cfg.game_folders.len()).position(|i| self.cfg.folder(i) == *p);
        if level == 0 {
            v.push(Item::new(Pic::Icon("game"), "Open the Games Folder in Windows", format!("Put your .iso files there: {}", self.cfg.folder(0).display()), Act::OpenFolder).id("open"));
            for i in 1..self.cfg.game_folders.len() { let p = self.cfg.folder(i); v.push(Item::new(Pic::Icon("folder"), p.display().to_string(), "Its games are in Crossbar. Press to stop using it.", Act::Sure("Its games leave the menu. No file is deleted.", "Stop Using It", Box::new(Act::DropFolder(p.clone())))).id(format!("used {}", p.display()))); }
        } else if let Some(i) = used(here) { v.push(if i == 0 { Item::new(Pic::Icon("game"), "This Is Your Games Folder", "Everything in it is in Crossbar", Act::None) } else { Item::new(Pic::Icon("game"), "Stop Using This Folder", "Its games leave the menu. No file is deleted.", Act::DropFolder(here.clone())) }.id("use")); }
        else { let n = list.iter().filter(|e| e.game).count(); if n > 0 { v.push(Item::new(Pic::Icon("game"), "Use This Folder", format!("{} here, and everything you add later", if n == 1 { "The game".into() } else { format!("All {n} games") }), Act::UseFolder(here.clone())).id("use")); } }
        v.extend(list.iter().map(|e| { let mut it = if e.dir { Item::new(Pic::Icon(if level == 0 && e.size > 0 { "screen" } else { "folder" }), e.name.clone(), if level == 0 && e.size > 0 { format!("{} free", size(e.size)) } else { String::new() }, Act::Browse(e.path.clone())) } else { let have = self.lib.games.iter().any(|g| g.iso == e.path);
            Item::new(Pic::Icon("disc"), e.name.clone(), if have { "Already in Crossbar".into() } else if e.game { size(e.size) } else { "Not an Xbox game".into() }, Act::IsoMenu(e.path.clone())) }.id(e.path.display().to_string());
            if e.dir && self.walk.get(level + 1).is_some_and(|w| w.0 == e.path) { it.kids = self.walk_items(level + 1); } it }));
        if v.is_empty() { v.push(Item::new(Pic::Icon("folder"), "Nothing here", "No folders and no .iso files", Act::None)); } v
    }
    /// A small menu on the side.
    fn choose(&mut self, title: impl Into<String>, mut rows: Vec<(String, Act)>) { rows.push(("Cancel".into(), Act::Stay)); self.panel = Panel { title: title.into(), pos: 0., rows, sel: 0, now: None, a: self.panel.a, open: true, before: 0, up: None }; self.sounds.push(Snd::Panel); }
    /// Copying or deleting saves is over.
    pub fn job_over(&mut self, j: Job, r: Result<String, Trouble>) {
        self.moving = false; self.note_t = 0.; let c24 = self.cfg.clock24;
        match r { Ok(t) => { self.say(&t); if !self.busy() { self.sounds.push(Snd::Enter); } } Err(_) if self.busy() => {}
            Err(Trouble::Replace(old, new, here)) => { self.typing.open = false; self.info.open = false; self.say(&format!("{} is from {}. The one you are copying is from {}.", if here { "The save on this PC" } else { "The one on the USB drive" }, date(old, c24), date(new, c24))); self.note_t = 30.; self.choose("Replace It?", vec![("Replace It (a backup is kept)".into(), Act::Job(Box::new(j), true))]); }
            Err(Trouble::Which(d)) => { self.typing.open = false; self.info.open = false; let rows = d.iter().map(|d| (d.name.clone(), Act::Job(Box::new(j.clone().at(&d.root)), false))).collect(); self.say("Which USB drive?"); self.choose("Which USB Drive?", rows); }
            Err(Trouble::Failed(e)) => { self.panel.open = false; self.typing.open = false; self.show(Pic::Icon("usb"), vec![(if matches!(j, Job::ClearUsb(_)) { "USB" } else { "Saves" }, "Not done".into())], e); self.sounds.push(Snd::No); } }
    }
    pub fn mine(&self, i: usize, k: usize) -> saves::Mine { let g = &self.lib.games[i]; saves::mine(g, &g.saves[k]) }
    /// Everything about USB drives.
    fn usb_item(&self) -> Item {
        let c24 = self.cfg.clock24; let need = |b: u64| (b as f64 / self.cfg.usb_speed.max(1e5) + b as f64 / self.cfg.usb_check.max(1e5)) as f32; let job = |j: Job| Act::Job(Box::new(j), false); let count = |n: usize, t: &str| format!("{n} {t}{}", if n == 1 { "" } else { "s" });
        let mut u = Item::new(Pic::Icon("usb"), "USB Drive", match &self.loading { Some(l) => format!("Loading {}", l.name), None => "Load games, copy saves and more".into() }, Act::Usb).id("usb"); if self.usb.drives.is_empty() && self.found.is_empty() { return u; }
        let mut add = |icon, t: &str, id: &str, sub: String, kids: Vec<Item>| if !kids.is_empty() { let mut i = Item::new(Pic::Icon(icon), t, sub, Act::Open).id(id); i.kids = kids; u.kids.push(i); };
        let new: Vec<&Found> = self.found.iter().filter(|f| !f.have && !f.bad).collect(); let sum: u64 = new.iter().map(|f| f.size).sum(); let mut k = vec![];
        if new.len() > 1 { k.push(Item::new(Pic::Icon("folder"), "Load All", format!("{} games   {}   {}", new.len(), size(sum), wait_text(need(sum))), Act::Load(usize::MAX))); }
        let mut list: Vec<(usize, &Found)> = self.found.iter().enumerate().collect(); list.sort_by_key(|(_, f)| (f.bad, f.have)); // new ones first
        k.extend(list.into_iter().map(|(i, f)| Item::new(Pic::Icon("disc"), f.name.clone(), if f.have { "Already on this PC".into() } else if f.bad { "Unfinished. Install the disc again on the 360.".into() } else { format!("{}   {}", size(f.size), wait_text(need(f.size))) }, Act::Load(i)).id(format!("u{i}"))));
        let old: Vec<&Found> = self.found.iter().filter(|f| f.have && f.disc).collect(); if !old.is_empty() { let t = format!("{}   {}", count(old.len(), "game"), size(old.iter().map(|f| f.size).sum())); k.push(Item::new(Pic::Icon("usb"), "Delete Loaded Games", format!("{t}   {} on this PC", if old.len() == 1 { "It stays" } else { "They stay" }), Act::Sure(KEPT[(old.len() > 1) as usize], "Delete from USB", Box::new(job(Job::ClearUsb(old.iter().map(|f| f.path.clone()).collect()))))).id("uclear")); }
        add("disc", "Load Games from USB", "ug", if new.is_empty() { "Nothing new".into() } else { format!("{} new", new.len()) }, k);
        let s = &self.usb.saves; let cover = |id: u32| self.lib.games.iter().position(|g| g.id == id).map_or(Pic::Icon("saves"), Pic::Cover); let mut k = vec![];
        if s.len() > 1 { k.push(Item::new(Pic::Icon("folder"), "Copy All to This PC", "Newer saves on this PC stay", job(Job::AllToPc(s.clone())))); }
        k.extend(s.iter().enumerate().map(|(i, s)| { let it = Item::new(cover(s.id), s.game.clone(), format!("{}   {}   {}", s.title, date(s.when, c24), if s.console { "from a 360" } else { "from Crossbar" }), Act::UsbSave(i)); it.id(format!("s{}", s.path.display())) })); add("saves", "Saves on USB", "us", count(s.len(), "save"), k);
        let g = &self.lib.games; let all: Vec<(usize, usize)> = g.iter().enumerate().filter(|(i, x)| !g[..*i].iter().any(|y| y.id == x.id)).flat_map(|(i, x)| (0..x.saves.len()).map(move |k| (i, k))).collect(); let mut k = vec![];
        if all.len() > 1 { k.push(Item::new(Pic::Icon("folder"), "Copy All to USB", "Newer saves on the USB drive stay", job(Job::AllToUsb(all.iter().map(|(i, k)| self.mine(*i, *k)).collect(), None)))); }
        k.extend(all.iter().map(|(i, k)| { let x = &g[*i].saves[*k]; let mut it = Item::new(Pic::Cover(*i), g[*i].name.clone(), format!("{}   {}   {}", saves::shown(&x.name), date(x.when, c24), size(x.size)), job(Job::ToUsb(self.mine(*i, *k), None, false))).id(format!("p{}", x.path.display())); it.options = vec![("Copy to USB".into(), it.act.clone()), ("Move to USB".into(), job(Job::ToUsb(self.mine(*i, *k), None, true)))]; it })); add("folder", "Copy Saves to USB", "uc", count(all.len(), "save") + " on this PC", k);
        let o = &self.usb.others; add("list", "Other Things on USB", "uo", count(o.len(), "file"), o.iter().enumerate().map(|(i, o)| Item::new(Pic::Icon("list"), o.title.clone(), format!("{}   {}   {}", o.what, o.game, size(o.size)), Act::UsbOther(i)).id(format!("o{}", o.path.display()))).collect());
        let b = &self.usb.kept; add("clock", "Backups from USB", "uk", count(b.len(), "file") + " on this PC", b.iter().enumerate().map(|(i, b)| Item::new(Pic::Icon("list"), b.title.clone(), b.sub.clone(), Act::Kept(i)).id(format!("b{}", b.path.display()))).collect());
        u.kids.extend(self.usb.drives.iter().map(|d| Item::new(Pic::Icon("usb"), d.name.clone(), format!("{} free of {}", size(d.free), size(d.size)), Act::None).id(format!("d{}", d.root.display())))); u
    }
    pub fn usb_started(&mut self) { self.page = true; self.sure = false; self.found.clear(); self.old = None; self.build(); }
    /// Finished, failed or cancelled.
    pub fn usb_over(&mut self, r: Result<String, String>) {
        self.loading = None; self.page = false; self.build(); match r { Ok(t) => { self.say(&t); if !self.busy() { self.sounds.push(Snd::Enter); } } Err(t) if self.busy() => self.say(&t), Err(t) => { self.panel.open = false; self.typing.open = false; self.show(Pic::Icon("usb"), vec![("USB", "Not loaded".into())], t); self.sounds.push(Snd::No); } }
    }
    fn build(&mut self) {
        let c24 = self.cfg.clock24; let on = |b: bool| if b { "On" } else { "Off" }.to_string(); let vol = |v: u32| if v == 0 { "Off".into() } else { v.to_string() };
        let g = &self.lib.games; let all = |f: fn(&Game) -> u32| g.iter().map(f).sum::<u32>();
        let done = self.score().0; let total = all(|g| g.points().1).max(done);
        let mut user = vec![]; if !self.lib.gamertag.is_empty() { let me = if self.me.is_some() { Pic::Me } else { Pic::Icon("user") };
            let mut it = Item::new(me, self.lib.gamertag.clone(), if self.cfg.motto.is_empty() { format!("Gamerscore {done} of {total}") } else { self.cfg.motto.clone() }, Act::Open);
            let mut pic = Item::new(me, "Picture", "Your own: put them into Crossbar\\Pictures", Act::Open).id("picture"); pic.kids = self.tiles.iter().enumerate().map(|(i, t)| Item::new(Pic::Tile(i), t.0.clone(), "", Act::Picture(i)).id(format!("t{i}"))).collect(); if pic.kids.is_empty() { pic.act = Act::None; }
            it.kids = vec![Item::new(Pic::Icon("pen"), "Name", self.lib.gamertag.clone(), Act::EditName).id("name"), pic, Item::new(Pic::Icon("words"), "Motto", if self.cfg.motto.is_empty() { "None" } else { &self.cfg.motto }, Act::EditMotto).id("motto"), Item::new(Pic::Icon("info"), "Information", format!("Gamerscore {done} of {total}"), Act::Profile).id("info")]; it.id = "me".into();
            let x = &self.lib.xbox; if !x.games.is_empty() { let mut f = Item::new(Pic::Icon("gold"), "Xbox Profile", format!("{}   {} games", x.gamertag, x.games.len()), Act::Open).id("xbox"); f.kids = x.games.iter().enumerate().map(|(i, x)| { let own = u32::from_str_radix(&x.id, 16).ok().and_then(|id| g.iter().position(|g| g.id == id)); Item::new(own.map_or(if x.earned.first().is_some_and(|e| !e.png.is_empty()) { Pic::Online(i) } else { Pic::Icon("disc") }, Pic::Cover), x.name.clone(), format!("{} of {} G", x.score, x.max), Act::XboxGame(i)).id(format!("x{i}")) }).collect(); it.kids.push(f); }
            let mut t: Vec<(u64, usize)> = g.iter().enumerate().filter(|(i, x)| x.shared || !g[..*i].iter().any(|y| y.id == x.id)).filter_map(|(i, x)| self.cfg.played.get(&x.time_key()).map(|t| (*t, i))).collect(); t.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            let mut f = Item::new(Pic::Icon("clock"), "Play Time", if t.is_empty() { "Counted from now on".into() } else { spent(t.iter().map(|x| x.0).sum()) }, if t.is_empty() { Act::None } else { Act::Open }).id("time"); f.kids = t.iter().map(|(s, i)| Item::new(Pic::Cover(*i), g[*i].name.clone(), spent(*s), Act::GameInfo(*i)).id(format!("t:{}", g[*i].file()))).collect(); it.kids.push(f);
            it.kids.push(Item::new(Pic::Icon("camera"), "All Pictures", "Taken in your games", Act::AllPics).id("pics"));
            user.push(it); } user.push(Item::new(Pic::Icon("friends"), "Crossbar Live", self.live_words(), Act::Live).id("live"));
        user.push(Item::new(Pic::Icon("power"), "Close Crossbar", "Back to Windows", Act::Quit).id("close"));
        let s = |i, t: &str, v: String, s| Item::new(Pic::Icon(i), t, v, Act::Setting(s));
        let settings = vec![s("screen", "Dashboard", DASHES[self.dash_no()].0.into(), Set::Dash), s("colour", "Color", COLOURS[self.cfg.colour.min(13)].0.into(), Set::Colour), s("sun", "Brightness Follows the Time of Day", on(self.cfg.daylight), Set::Daylight), s("sparkle", "Sparkles", on(self.cfg.sparkles), Set::Sparkles),
            s("music", "Menu Music", vol(if self.dash > 0 { self.cfg.music360 } else { self.cfg.music }), Set::Music), s("speaker", "Menu Sounds", vol(self.cfg.sounds), Set::Sounds), 
            s("cheat", "Cheat Menu in Games", if self.cfg.cheat_menu { "On (Back + D-pad up)".into() } else { "Off".into() }, Set::Cheats), s("clock", "Clock", if c24 { "24 hours" } else { "12 hours" }.into(), Set::Clock), s("play", "Opening Animation", on(self.cfg.intro), Set::Intro), s("shield", "Automatic Save Backups", on(self.cfg.backups), Set::Backups), s("order", "Order of Games", ORDERS[self.cfg.order.min(2)].into(), Set::Order), s("game", "Box Art", if self.cfg.boxes { "Real boxes from the internet" } else { "Made from the disc" }.into(), Set::Boxes), s("window", "Screen", if self.cfg.window { "Window" } else { "Full Screen" }.into(), Set::Window), s("update", "Automatic Updates", on(self.cfg.updates), Set::Updates), Item::new(Pic::Icon("info"), "Check for Updates", format!("Version {}", env!("CARGO_PKG_VERSION")), Act::Update).id("check"), Item::new(Pic::Icon("console"), "Original Xbox System Files", crate::xemu::words(&crate::xemu::find(&self.cfg.home)), Act::SystemFiles).id("system"), Item::new(Pic::Icon("game"), "Controller Setup", Some(tune::pad_words(None, &self.cfg.pad)).filter(|w| !w.is_empty()).unwrap_or("Buttons, sticks and vibration".into()), Act::Pads(ALL)).id("pads"), Item::new(Pic::Icon("info"), "Controls", "All buttons and keys", Act::Controls).id("controls"), Item::new(Pic::Icon("play"), "Setup", "The questions of the first start", Act::Welcome).id("setup"), Item::new(Pic::Icon("words"), "Discord Server", "For questions, problems and ideas", Act::Discord).id("discord")];
        let mut games: Vec<Item> = g.iter().enumerate().map(|(i, x)| { let mut it = Item::new(Pic::Cover(i), x.name.clone(), { let t = if x.played == 0 { "Not played yet".into() } else { format!("Last played {}", date(x.played, c24)) }; if self.cfg.favorites.contains(&x.file()) { format!("Favorite   {t}") } else { t } }, Act::Play(i)).id(x.file());
            it.options = vec![("Start".into(), Act::Play(i)), ("Game Page".into(), Act::GamePage), (if self.cfg.favorites.contains(&x.file()) { "Remove from Favorites" } else { "Add to Favorites" }.into(), Act::Fav(i)), ("Rename".into(), Act::RenameGame(i)), ("Desktop Shortcut".into(), Act::Shortcut(i)), ("Problem Report".into(), Act::Report(i))]; if self.boxes.get(i).is_some_and(Option::is_some) { it.options.insert(4, ("Other Box Art".into(), Act::NextBox(i))); } if [false, true].iter().any(|b| pics::own(&self.cfg.home, &x.iso, *b).is_some()) { it.options.push(("Original Artwork".into(), Act::ArtBack(i))); } if self.cfg.isos.contains(&x.iso) { it.options.push(("Remove from Crossbar".into(), Act::Sure("It leaves the menu. The file is not deleted.", "Remove It", Box::new(Act::DropIso(x.iso.clone()))))); } it }).collect();
        let mut saves: Vec<Item> = g.iter().enumerate().filter(|(i, x)| !x.saves.is_empty() && !g[..*i].iter().any(|y| y.id == x.id)).map(|(i, x)| { let mut it = Item::new(Pic::Cover(i), x.name.clone(), format!("{} {}", x.saves.len(), if x.saves.len() == 1 { "save" } else { "saves" }), Act::Open);
            it.kids = x.saves.iter().enumerate().map(|(k, s)| { let mut it = Item::new(Pic::Icon("saves"), saves::shown(&s.name), format!("{}   {}", date(s.when, c24), size(s.size)), Act::SaveInfo(i, k));
                let job = |j: Job| Act::Job(Box::new(j), false); let m = self.mine(i, k); it.options = vec![("Copy to USB".into(), job(Job::ToUsb(m.clone(), None, false))), ("Move to USB".into(), job(Job::ToUsb(m.clone(), None, true))), ("Make a Backup Copy".into(), job(Job::Backup(m.clone()))), ("Restore a Backup".into(), Act::Restores(i, k)), ("Delete".into(), Act::Sure("The save leaves the game. A backup copy is kept.", "Delete It", Box::new(job(Job::DeleteMine(m))))), ("Information".into(), Act::SaveInfo(i, k))]; it }).collect(); it }).collect();
        if saves.is_empty() { saves.push(Item::new(Pic::Icon("folder"), "No saves yet", "Saves from a USB drive are under USB Drive", Act::None)); }
        let mut trophies: Vec<Item> = g.iter().enumerate().filter(|(i, x)| !x.achievements.is_empty() && !g[..*i].iter().any(|y| y.id == x.id)).map(|(i, x)| { let p = x.points(); let mut it = Item::new(Pic::Cover(i), x.name.clone(), format!("{} of {} achievements", p.2, p.3), Act::Open);
            it.kids = x.achievements.iter().enumerate().map(|(k, a)| Item::new(if a.badge.is_empty() { Pic::Icon(if a.done { "gold" } else { "locked" }) } else { Pic::Badge(i, k) }, a.name.clone(), if a.done { format!("{} G   {}", a.score, a.text) } else { format!("{} G", a.score) }, Act::TrophyInfo(i, k))).collect(); it }).collect();
        if trophies.is_empty() { trophies.push(Item::new(Pic::Icon("locked"), "No achievements yet", "They appear after you have played a game", Act::None)); }
        // every game has a page with all that belongs to it
        for it in &mut games { let Act::Play(i) = it.act else { continue }; let x = &g[i]; let p = x.points(); let mut k = vec![Item::new(if self.cov { Pic::Icon("play") } else { Pic::Cover(i) }, "Play", self.cfg.played.get(&x.time_key()).map_or("Not played yet".into(), |t| format!("Played for {}", spent(*t).to_lowercase())), Act::Start(i))];
            if let Some(t) = trophies.iter().find(|t| t.pic == Pic::Cover(i) || matches!(t.pic, Pic::Cover(o) if g[o].id == x.id)) { let mut a = Item::new(Pic::Icon("gold"), "Achievements", format!("{} of {}   {} G", p.2, p.3, p.0), Act::Open).id("ach"); a.kids = t.kids.clone(); k.push(a); }
            if let Some(t) = saves.iter().find(|t| matches!(t.pic, Pic::Cover(o) if g[o].id == x.id)) { let mut a = Item::new(Pic::Icon("saves"), "Saved Games", t.sub.clone(), Act::Open).id("sav"); a.kids = t.kids.clone(); k.push(a); }
            let set = self.cfg.tuned.get(&x.file()); k.extend([Item::new(Pic::Icon("camera"), "Pictures", "Taken in this game", Act::Pics(i)), Item::new(Pic::Icon("game"), "Controller", if tune::pad_own(set) { Some(tune::pad_words(set, &self.cfg.pad)).filter(|w| !w.is_empty()).unwrap_or("Normal".into()) } else { "Like all games".into() }, Act::Pads(i)), Item::new(Pic::Icon("list"), "Cheats and Patches", self.patch_words(i), Act::Patches(i)), Item::new(Pic::Icon("settings"), "Game Settings", Some(tune::words(set)).filter(|w| !w.is_empty()).unwrap_or("Normal".into()), Act::Tune(i)), Item::new(Pic::Icon("info"), "Information", "Size, file and more", Act::GameInfo(i))]); if x.old { k.retain(|i| !matches!(i.act, Act::Patches(_))); } it.kids = k; }
        // "Play ..." on the 360 dashboards stays the last played game, the lists follow the chosen order
        let recent = games.clone(); games.sort_by_key(|it| { let Act::Play(i) = it.act else { return (true, std::cmp::Reverse(0), String::new()) }; let x = &g[i]; (!self.cfg.favorites.contains(&x.file()), std::cmp::Reverse(if self.cfg.order == 2 { self.cfg.played.get(&x.time_key()).copied().unwrap_or(0) } else { 0 }), if self.cfg.order == 1 { x.name.to_lowercase() } else { String::new() }) });
        if games.is_empty() { let mut i = Item::new(Pic::Icon("disc"), "No games yet", "Press here to add your own .iso files", Act::Browse(PathBuf::new())).id("none"); i.kids = self.walk_items(0); games.push(i); }
        else { let mut i = Item::new(Pic::Icon("folder"), "Add Your Own Games", "Copies of discs you own, as .iso files", Act::Browse(PathBuf::new())).id("add"); i.kids = self.walk_items(0); games.push(i); }
        let u = self.usb_item();
        let new: Vec<(&'static str, &'static str, Vec<Item>)> = if self.dash == 0 { games.push(u); if self.lib.gamertag.is_empty() { user.insert(0, Item::new(Pic::Icon("user"), "No profile yet", "Start any Xbox 360 game once to get one", Act::None)); } vec![("Users", "user", user), ("Settings", "settings", settings), (if self.cov { "Games" } else { "Game" }, "game", games), ("Saves", "saves", saves), ("Achievements", "trophies", trophies)] } else { self.arrange(user, settings, games, recent, u, saves, trophies) };
        let ids: Vec<String> = self.cats.iter().map(|c| c.list.items[c.list.sel].id.clone()).collect(); let inner: Vec<String> = self.stack.iter().map(|l| l.items[l.sel].id.clone()).collect(); let old = std::mem::take(&mut self.cats);
        self.cats = new.into_iter().enumerate().map(|(i, (name, icon, items))| { let was = old.get(i).map_or(0, |c: &Cat| c.list.sel); let sel = ids.get(i).and_then(|k| items.iter().position(|x| x.id == *k)).unwrap_or(was).min(items.len() - 1); Cat { name, icon, list: List { pos: old.get(i).map_or(sel as f32, |c| if sel == was { c.list.pos } else { sel as f32 }), items, sel } } }).collect(); self.cat = self.cat.min(self.cats.len() - 1); self.make_shelves();
        // opened folders get their new contents too
        let l = &self.cats[self.cat].list; let mut kids = l.items[l.sel].kids.clone();
        for i in 0..self.stack.len() { if kids.is_empty() { self.stack.truncate(i); break; } let l = &mut self.stack[i]; let sel = kids.iter().position(|x| x.id == inner[i]).unwrap_or(l.sel).min(kids.len() - 1); if sel != l.sel { l.pos = sel as f32; } l.sel = sel; l.items = kids; kids = l.items[l.sel].kids.clone(); }
    }
    /// The same entries, sorted the way the chosen dashboard had them.
    fn arrange(&self, user: Vec<Item>, settings: Vec<Item>, games: Vec<Item>, recent: Vec<Item>, usb: Item, saves: Vec<Item>, trophies: Vec<Item>) -> Vec<(&'static str, &'static str, Vec<Item>)> {
        let n = self.lib.games.len(); let folder = |icon, t: &str, id: &str, sub: String, kids: Vec<Item>| { let mut i = Item::new(Pic::Icon(icon), t, sub, Act::Open).id(id); i.kids = kids; i };
        let close = user.last().unwrap().clone(); let online = user.iter().find(|i| i.act == Act::Live).unwrap().clone(); let user: Vec<Item> = user.into_iter().filter(|i| i.act != Act::Live).collect(); let mut me = user[0].kids.iter().cloned(); let none = |t| Item::new(Pic::Icon("user"), t, "Start an Xbox 360 game once to get a profile", Act::None);
        let (name, pic, motto, info) = if user.len() > 1 { (me.next().unwrap().named("Gamertag"), me.next().unwrap().named("Gamer Picture"), me.next().unwrap(), me.next().unwrap().named("Gamer Profile")) } else { (none("Gamertag"), none("Gamer Picture"), none("Motto"), none("Gamer Profile")) };
        let (updates, check) = (settings.iter().find(|i| i.act == Act::Setting(Set::Updates)).unwrap().clone(), settings.iter().find(|i| i.act == Act::Update).unwrap().clone()); let set = |w: Set| settings.iter().find(|i| i.act == Act::Setting(w)).unwrap().clone(); let (order, safe) = (set(Set::Order), set(Set::Backups)); let keys = settings.iter().find(|i| i.act == Act::Controls).unwrap().clone(); let padset = settings.iter().find(|i| i.act == Act::Pads(ALL)).unwrap().clone(); let setup = settings.iter().find(|i| i.act == Act::Welcome).unwrap().clone(); let (wide, dash, music, sound, cheat, clock, intro) = (set(Set::Window), set(Set::Dash), set(Set::Music), set(Set::Sounds), set(Set::Cheats).named("Cheat Menu"), set(Set::Clock), set(Set::Intro).named("Startup Animation"));
        let sum = |f: &dyn Fn(&Item) -> usize, v: &[Item]| v.iter().map(f).sum::<usize>(); let ns = sum(&|i| i.kids.len(), &saves); let na = self.score().2;
        let play = |i: usize| recent.get(i).filter(|g| matches!(g.act, Act::Play(_))).map(|g| { let mut g = g.clone(); g.title = format!("Play {}", g.title); g.id = format!("play:{}", g.id); g });
        let lib = folder("game", "My Games", "games", format!("{n} {}", if n == 1 { "game" } else { "games" }), games.clone()); let ach = folder("trophies", "Achievements", "achievements", format!("{na} earned"), trophies.clone()); let sav = folder("saves", "Saved Games", "saves", format!("{ns} {}", if ns == 1 { "save" } else { "saves" }), saves.clone());
        let all = vec![dash.clone(), cheat.clone(), music.clone(), sound.clone(), intro.clone(), clock.clone(), order.clone(), safe.clone(), wide.clone(), updates.clone(), check.clone(), settings.iter().find(|i| i.act == Act::SystemFiles).unwrap().clone(), padset.clone(), keys.clone(), setup.clone(), settings.iter().find(|i| i.act == Act::Discord).unwrap().clone()]; let sys = folder("console", "System Settings", "settings", "Dashboard, sounds and more".into(), all.clone()); let with = |mut v: Vec<Item>, x: Option<Item>| { v.extend(x); v };
        let xbox = user[0].kids.iter().find(|i| i.id == "xbox").cloned(); let more: Vec<Item> = std::iter::once(online.clone()).chain(user[0].kids.iter().filter(|i| i.id == "time" || i.id == "pics").cloned()).collect(); let add = |mut v: Vec<Item>| { v.extend(more.iter().cloned()); v }; let tile = xbox.clone().map_or(info.clone(), |x| x.id("info"));
        match self.dash {
            1 => vec![("Xbox Live", "user", with(add(with(vec![info, name, pic, motto], xbox)), play(0))), ("Games", "game", with(vec![lib, ach, sav, usb], play(0))), ("Media", "music", with(vec![music, sound, intro], play(0))), ("System", "console", with(vec![dash, padset, cheat, clock, order, safe, keys, updates, check, setup, close], play(0)))],
            2 | 3 | 6 => { let mut first: Vec<Item> = play(0).into_iter().collect(); first.extend([info.clone(), lib.clone(), ach.clone(), online, sys.clone(), close.clone()]); let mut g = games.clone(); g.push(usb.clone()); let mut prof = vec![info, name, pic, motto]; prof.extend(xbox.clone()); prof.push(ach.clone()); let system = vec![dash, padset, cheat, music, sound, intro, clock, order, safe, keys, updates, check, setup, close];
                if self.dash == 6 { vec![("Library", "game", add(with(vec![lib, ach, sav, prof[0].clone()], xbox))), ("Utilities", "usb", vec![usb, prof[1].clone(), prof[2].clone(), prof[3].clone()]), ("Setup", "settings", system)] } else { vec![("My Xbox", "user", first), ("My Games", "game", g), ("My Profile", "user", { let mut p = prof; p.push(sav); add(p) }), ("System", "settings", system)] } }
            4 | 5 => { let two = play(1).or(play(0)); let dash2 = dash.clone(); let set8 = vec![dash, { let mut i = info.clone(); i.id = "info2".into(); i.named("Profile") }, cheat.clone(), clock.clone(), music, sound, folder("settings", "More Settings", "more", "Controller, play time and more".into(), with(add(vec![padset, order, safe, keys, wide, intro, updates, check, setup]), Some(motto))), close.clone().named("Turn Off")]; let social = vec![name, pic.clone(), online, tile];
                let home = if self.dash == 4 { vec![lib.clone(), ach.clone(), play(0).unwrap_or(games[0].clone()), sav.clone(), usb.clone()] } else { vec![lib.clone(), ach.clone(), sav.clone(), play(0).unwrap_or(games[0].clone()), play(1).unwrap_or(sys.clone()), play(2).unwrap_or(cheat), pic, usb.clone(), dash2] };
                vec![("home", "game", home), ("social", "user", social), ("games", "game", vec![lib, usb, two.unwrap_or(games[0].clone()), ach, sav]), ("settings", "settings", set8)] }
            7 => vec![("Games", "game", games), ("Profile", "user", add(with(vec![info, name, pic, motto], xbox))), ("Achievements", "trophies", trophies), ("Saved Games", "saves", saves), ("Content", "usb", vec![usb]), ("Settings", "settings", all), ("System", "console", vec![close])],
            _ => vec![("Game", "game", games), ("Usb0", "usb", vec![usb]), ("Save", "saves", saves), ("Profile", "user", add(with(vec![info, name, pic, motto, ach], xbox))), ("Config", "settings", with(all, Some(close)))],
        }
    }
    fn list(&mut self) -> &mut List { if self.stack.is_empty() { &mut self.cats[self.cat].list } else { self.stack.last_mut().unwrap() } }
    fn item(&self) -> &Item { let l = self.stack.last().unwrap_or(&self.cats[self.cat].list); &l.items[l.sel] }
    pub fn busy(&self) -> bool { matches!(self.phase, Phase::Leaving | Phase::Gone) }
    /// True when nothing needs to be drawn because a game is running.
    pub fn asleep(&self) -> bool { self.phase == Phase::Gone && self.playing && !self.guide.seen() }
    /// Builds the menu again after the profile, picture or motto changed.
    pub fn refresh(&mut self) { self.build(); }
    pub fn typing(&self) -> bool { self.typing.open }
    pub fn quiet(&self) -> bool { self.note_t <= 0. }
    pub fn say(&mut self, s: &str) { self.note = s.into(); self.note_t = 4.5; }
    /// Keeps the message until the opening animation is over.
    pub fn hold_note(&mut self) { self.note_t += 4.; }
    pub fn game_over(&mut self) { self.guide.end(); self.phase = Phase::Returning; self.clock = 0.; self.playing = false; self.sounds.push(Snd::Back); }
    pub fn music_level(&self) -> f32 { match self.phase { Phase::Leaving | Phase::Gone => 0., Phase::Intro if self.clock < 2.6 => 0., _ => 1. } }

    fn value(&self, s: Set) -> usize { let c = &self.cfg; match s { Set::Boxes => !c.boxes as usize, Set::Backups => !c.backups as usize, Set::Order => c.order.min(2), Set::Dash => SHOWN.iter().position(|d| *d == c.dash).unwrap_or(0), Set::Music if self.dash > 0 => c.music360 as usize, Set::Colour => c.colour, Set::Daylight => !c.daylight as usize, Set::Sparkles => !c.sparkles as usize, Set::Music => c.music as usize, Set::Sounds => c.sounds as usize, Set::Updates => !c.updates as usize, Set::Cheats => !c.cheat_menu as usize, Set::Clock => c.clock24 as usize, Set::Intro => !c.intro as usize, Set::Window => c.window as usize } }
    fn apply(&mut self, s: Set, v: usize) { let c = &mut self.cfg; match s { Set::Dash => {} Set::Order => c.order = v, Set::Boxes => c.boxes = v == 0, Set::Backups => c.backups = v == 0, Set::Music if self.dash > 0 => c.music360 = v as u32, Set::Colour => c.colour = v, Set::Daylight => c.daylight = v == 0, Set::Sparkles => c.sparkles = v == 0, Set::Music => c.music = v as u32, Set::Sounds => c.sounds = v as u32, Set::Updates => c.updates = v == 0, Set::Cheats => c.cheat_menu = v == 0, Set::Clock => c.clock24 = v == 1, Set::Intro => c.intro = v == 0, Set::Window => c.window = v == 1 } }
    fn choices(s: Set) -> Vec<String> { match s { Set::Order => ORDERS.iter().map(|o| o.to_string()).collect(), Set::Dash => SHOWN.iter().map(|d| DASHES[*d].0.to_string()).collect(), Set::Colour => COLOURS.iter().map(|c| c.0.to_string()).collect(), Set::Music | Set::Sounds => (0..=10).map(|i| if i == 0 { "Off".into() } else { i.to_string() }).collect(), Set::Clock => vec!["12 hours".into(), "24 hours".into()], Set::Window => vec!["Full Screen".into(), "Window".into()], _ => vec!["On".into(), "Off".into()] } }

    pub fn press(&mut self, k: Key, held: bool) -> Option<Do> {
        self.still = 0.; if self.page_live.open { if k != Key::Guide { return self.press_live(k, held); } if held { return None; } self.page_live.open = false; self.typing.open = false; }
        if k == Key::Guide { if !held { return self.guide_button(); } return None; }
        if self.guide.open { return self.press_guide(k, held); } if self.guide.seen() { return None; }
        if self.phase == Phase::Intro { if !held && self.clock > 0.3 && self.clock < 3.0 { self.clock = 3.0; } return None; }
        if self.busy() || self.sw.is_some() { return None; }
        if self.setup.open { return self.press_setup(if k == Key::Done { Key::Enter } else { k }, held); } if self.setup.test && self.info.open { self.press_test(k, held); return None; }
        if self.typing.open { return self.type_key(k, held); }
        if self.page { match k { Key::Back if !held => { self.page = false; self.sounds.push(Snd::Back); } Key::Erase if !held && self.sure => { self.sounds.push(Snd::Back); return Some(Do::UsbCancel); } Key::Erase if !held => { self.sure = true; self.sounds.push(Snd::No); } _ => {} } return None; }
        let k = if k == Key::Done { Key::Enter } else { k };
        if self.info.open { if !held && matches!(k, Key::Back | Key::Enter) { self.info.open = false; self.sounds.push(Snd::Back); } return None; }
        if self.panel.open {
            let n = self.panel.rows.len(); let old = self.panel.sel;
            match k {
                Key::Up if old > 0 => self.panel.sel -= 1, Key::Down if old + 1 < n => self.panel.sel += 1,
                Key::Back | Key::Left if !held && matches!(self.panel.rows[old].1, Act::TuneTo(..)) => { if let Act::TuneTo(i, o, _) = self.panel.rows[old].1 { self.tune(i, o); self.sounds.pop(); self.sounds.push(Snd::Back); } }
                Key::Back | Key::Left if !held && self.panel.up.is_some() => { let a = self.panel.up.take().unwrap(); let n = self.sounds.len(); self.run(a); self.sounds.truncate(n); self.sounds.push(Snd::Back); }
                Key::Back | Key::Left if !held => { if let Act::Pick(s, _) = self.panel.rows[old].1 { let b = self.panel.before; self.apply(s, b); } self.panel.open = false; self.note_t = self.note_t.min(0.); self.sounds.push(Snd::Back); }
                Key::TabLeft | Key::TabRight if !held => { if let Act::Pick(s, _) = self.panel.rows[old].1 { let b = self.panel.before; self.apply(s, b); } self.panel.open = false; return self.press(k, held); }
                Key::Options if !held => { if !matches!(self.panel.rows[old].1, Act::Pick(..)) { self.panel.open = false; self.sounds.push(Snd::Back); } }
                Key::Enter if !held => { self.panel.open = false; let a = self.panel.rows[old].1.clone(); return self.run(a); }
                _ => {}
            }
            if self.panel.sel != old { self.sounds.push(Snd::Move); if let Act::Pick(s, v) = self.panel.rows[self.panel.sel].1 { self.apply(s, v); } self.hint(); } // choices can be seen and heard at once
            return None;
        }
        if self.view.open { return self.press_view(k, held); }
        if self.dash > 0 { return self.press_x(k, held); } if let Some(r) = self.press_shelves(k, held) { return r; }
        match k {
            Key::TabLeft | Key::TabRight => { let to = if k == Key::TabLeft { self.cat.saturating_sub(1) } else { (self.cat + 1).min(self.cats.len() - 1) };
                if to != self.cat { self.old = None; self.stack.clear(); self.cat = to; let l = &mut self.cats[to].list; l.pos = l.sel as f32; self.list_a = 0.; self.sounds.push(Snd::Tab); } }
            Key::Up | Key::Down => { let l = self.list(); let n = l.items.len(); let old = l.sel; if k == Key::Up { l.sel = l.sel.saturating_sub(1); } else { l.sel = (l.sel + 1).min(n - 1); } if l.sel != old { self.sounds.push(Snd::Move); } }
            Key::Left | Key::Right if self.stack.is_empty() => { let old = self.cat; if k == Key::Left { self.cat = old.saturating_sub(1); } else { self.cat = (old + 1).min(self.cats.len() - 1); } if self.cat != old { let l = &mut self.cats[self.cat].list; l.pos = l.sel as f32; self.list_a = 0.; self.sounds.push(Snd::Tab); } }
            Key::Right if !held => { if self.item().act == Act::Open { return self.run(Act::Open); } if matches!(self.item().act, Act::Play(_)) { return self.run(Act::GamePage); } }
            Key::Left | Key::Back if !held && !self.stack.is_empty() => { self.old = self.stack.pop(); self.sounds.push(Snd::Back); }
            Key::Enter if !held => { let a = self.item().act.clone(); return self.run(a); }
            Key::Options if !held => self.options(),
            _ => {}
        }
        None
    }
    fn options(&mut self) { let (o, title) = { let i = self.item(); (i.options.clone(), i.title.clone()) }; if o.is_empty() { self.sounds.push(Snd::No); } else { self.panel = Panel { title, pos: 0., rows: o, sel: 0, now: None, a: self.panel.a, open: true, before: 0, up: None }; self.sounds.push(Snd::Panel); } }
    fn edit(&mut self, title: &'static str, text: String, max: usize, name: bool) { self.typing = Typing { title, shift: text.is_empty(), text, max, row: 1, col: 0, name, game: None, live: None, error: String::new(), a: self.typing.a, open: true }; self.sounds.push(Snd::Panel); }
    /// Also used by a real keyboard.
    pub fn type_char(&mut self, c: char) {
        let t = &mut self.typing; let fine = if t.name { c.is_ascii_alphanumeric() || c == ' ' } else { c.is_ascii_graphic() || c == ' ' };
        if !fine || t.text.len() >= t.max || (t.name && c == ' ' && t.text.is_empty()) { t.error = if fine { String::new() } else { "Only letters, numbers and spaces work".into() }; self.sounds.push(Snd::No); return; }
        t.text.push(c); t.shift = false; t.error.clear(); self.sounds.push(Snd::Move);
    }
    fn type_key(&mut self, k: Key, held: bool) -> Option<Do> {
        let t = &mut self.typing; let wide = |c: usize| WIDE.iter().position(|w| c >= w.1 && c < w.1 + w.2).unwrap();
        match k {
            Key::Up => t.row = (t.row + 4) % 5, Key::Down => t.row = (t.row + 1) % 5,
            Key::Left => t.col = if t.row == 4 { let w = wide(t.col); WIDE[(w + 3) % 4].1 } else { (t.col + 9) % 10 },
            Key::Right => t.col = if t.row == 4 { let w = wide(t.col); WIDE[(w + 1) % 4].1 } else { (t.col + 1) % 10 },
            Key::Erase => { if t.text.pop().is_none() { self.sounds.push(Snd::No); } else { t.error.clear(); if t.text.is_empty() { t.shift = true; } self.sounds.push(Snd::Back); } return None; }
            Key::Options => { self.type_char(' '); return None; }
            Key::Back if !held => { t.open = false; self.sounds.push(Snd::Back); return None; }
            Key::Done if !held => {
                if let Some(f) = t.game.clone() { let n = t.text.trim().to_string(); t.open = false; if n.is_empty() || self.lib.games.iter().any(|g| g.file() == f && g.disc_name == n) { self.cfg.names.remove(&f); } else { self.cfg.names.insert(f, n); } let l = self.lib.clone(); self.set_library(l); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
                if let Some(f) = t.live { let x = t.text.clone(); if let Some(e) = self.typed(f, &x) { self.typing.error = e.into(); self.sounds.push(Snd::No); return None; } self.typing.open = false; self.sounds.push(Snd::Enter); return None; }
                if !t.name { self.cfg.motto = t.text.trim().to_string(); t.open = false; self.build(); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
                match crate::profile::good_name(&t.text) { Ok(n) => { t.open = false; self.sounds.push(Snd::Enter); return (n != self.lib.gamertag).then_some(Do::Rename(n)); } Err(e) => { t.error = e.into(); self.sounds.push(Snd::No); return None; } }
            }
            Key::Enter => {
                if t.row < 4 { let c = KEYS[t.row].as_bytes()[t.col] as char; let c = if t.shift { c.to_ascii_uppercase() } else { c }; self.type_char(c); return None; }
                match wide(t.col) { 0 if !held => { t.shift = !t.shift; self.sounds.push(Snd::Move); } 1 => self.type_char(' '), 2 => return self.type_key(Key::Erase, held), 3 if !held => return self.type_key(Key::Done, held), _ => {} } return None;
            }
            _ => return None,
        }
        self.sounds.push(Snd::Move); None
    }
    /// An .iso file or a folder was dropped onto the window. True = the settings changed.
    pub fn dropped(&mut self, p: PathBuf, game: bool) -> bool {
        let folder = p.is_dir(); let have = if folder { self.cfg.sources().contains(&p) } else { self.lib.games.iter().any(|g| g.iso == p) || self.cfg.isos.contains(&p) };
        if !game || have { self.say(if have { "This is already in Crossbar" } else if folder { "There are no Xbox games in this folder" } else { "This is not an Xbox game" }); self.sounds.push(Snd::No); return false; }
        self.run(if folder { Act::UseFolder(p) } else { Act::AddIso(p) }).is_some()
    }
    fn open_pics(&mut self, games: Vec<(PathBuf, String)>) -> Option<Do> {
        let mut files: Vec<(PathBuf, u64, usize)> = games.iter().enumerate().flat_map(|(i, g)| pics::list(&self.cfg.home, &g.0).into_iter().map(move |f| (f.0, f.1, i))).collect(); files.sort_by(|a, b| (b.1, &b.0).cmp(&(a.1, &a.0)));
        if files.is_empty() { self.show(Pic::Icon("camera"), vec![("Pictures", "None yet".into())], "Press the Xbox button while you play a game, then Take a Picture. On a keyboard it is the Home key. You can also put your own cover into the folder Covers, with the name of the game file.".into()); return None; }
        if let Some(t) = self.view.tex.take() { self.trash.push(t.0); } let p = files[0].0.clone(); self.view = View { games, files, open: true, ..Default::default() }; self.sounds.push(Snd::Page); Some(Do::Look(p))
    }
    fn press_view(&mut self, k: Key, held: bool) -> Option<Do> {
        let n = self.view.files.len(); let to = match k { Key::Left | Key::Up | Key::TabLeft if self.view.at > 0 => self.view.at - 1, Key::Right | Key::Down | Key::TabRight if self.view.at + 1 < n => self.view.at + 1, _ => self.view.at };
        if to != self.view.at { self.view.at = to; self.sounds.push(Snd::Move); return self.viewed(); }
        match k { Key::Back if !held => { self.view.open = false; self.sounds.push(Snd::Back); }
            Key::Options if !held => self.choose("Picture", vec![("Use as Cover".into(), Act::PicUse(false)), ("Use as Background".into(), Act::PicUse(true)), ("Show the File".into(), Act::PicFile), ("Delete".into(), Act::Sure("The picture is deleted for good.", "Delete It", Box::new(Act::PicDelete)))]), _ => {} } None
    }
    /// Asks for the picture that should be seen now.
    pub fn viewed(&self) -> Option<Do> { self.view.files.get(self.view.at).filter(|_| self.view.open).map(|f| Do::Look(f.0.clone())) }
    /// A picture was loaded. Late ones that are not wanted any more go away.
    pub fn look(&mut self, p: &PathBuf, t: Option<(TexId, f32)>) { if self.view.files.get(self.view.at).is_some_and(|f| f.0 == *p) { if let Some(o) = std::mem::replace(&mut self.view.tex, t) { self.trash.push(o.0); } } else if let Some(t) = t { self.trash.push(t.0); } }
    fn draw_view(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, m: f32) {
        let v = &self.view; let a = ease(v.a) * m; if a < 0.004 { return; } let font = std::mem::replace(&mut art.font, 0); b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., a]));
        if let Some((t, shape)) = v.tex { let (mw, mh) = (w, 660.); let (pw, ph) = if shape > mw / mh { (mw, mw / shape) } else { (mh * shape, mh) }; b.add(t, [(w - pw) / 2., (mh - ph) / 2., pw, ph], Look::alpha(a)); }
        if let Some(f) = v.files.get(v.at) { let n = Self::words(g, art, b, &v.games[f.2].1, 60., 690., 17., a, 0.); Self::words(g, art, b, &format!("{}     {} of {}", date(f.1, self.cfg.clock24), v.at + 1, v.files.len()), 60. + n + 24., 690., 14., a * 0.7, 0.); }
        let ps = self.pad == "ps"; let mut x = w - 60.; for (i, t) in [(if ps { "btnCircle" } else { "btnB" }, "Back"), (if ps { "btnTriangle" } else { "btnY" }, "Options")] { let tw = art.width(t, 15.); x -= tw; Self::words(g, art, b, t, x, 690., 15., a, 0.); x -= 27.; let ic = art.icon(g, i); b.add(ic, [x, 680., 20., 20.], Look::alpha(a)); x -= 26.; }
        art.font = font;
    }
    /// The list of settings of a game.
    fn tune(&mut self, i: usize, sel: usize) {
        let set = self.cfg.tuned.get(&self.lib.games[i].file()); let old = self.lib.games[i].old; let sel = if sel < OPTS.len() { OPTS[..sel].iter().filter(|o| tune::fits(o, old)).count() } else { 0 }; let mut rows: Vec<(String, Act)> = OPTS.iter().enumerate().filter(|(_, o)| tune::fits(o, old)).map(|(k, o)| (format!("{}: {}", o.name, o.values[tune::at(set, o)].1), Act::TuneOf(i, k))).collect(); if !tune::words(set).is_empty() { rows.push(("Reset All".into(), Act::TuneReset(i))); } rows.push(("Done".into(), Act::Stay));
        self.panel = Panel { title: "Game Settings".into(), pos: sel as f32, rows, sel, now: None, a: self.panel.a, open: true, before: 0, up: None }; self.sounds.push(Snd::Panel);
    }
    fn show(&mut self, pic: Pic, rows: Vec<(&str, String)>, text: String) { self.info = Info { pic, rows: rows.into_iter().map(|(a, b)| (a.to_string(), b)).collect(), text, a: self.info.a, open: true }; self.sounds.push(Snd::Enter); }
    fn run(&mut self, a: Act) -> Option<Do> {
        let c24 = self.cfg.clock24;
        match a {
            Act::None => self.sounds.push(Snd::No),
            Act::Open | Act::GamePage => self.enter(),
            Act::Start(i) => return self.run(Act::Play(i)),
            Act::Pads(_) | Act::PadOf(..) | Act::PadTo(..) | Act::PadReset(_) | Act::Buttons(_) | Act::ButtonOf(..) | Act::ButtonTo(..) | Act::PadTest | Act::Patches(_) | Act::PatchGet(_) | Act::Patch(..) | Act::CheatFor(_) | Act::Welcome => return self.run_setup(a),
            Act::Browse(p) => { if self.looking { return None; } self.looking = true; self.slow = Some(0.4); return Some(Do::Browse(p)); }
            Act::IsoMenu(p) => { let Some(e) = self.walk.iter().flat_map(|w| &w.1).find(|e| e.path == p).cloned() else { return None };
                if !e.game { self.show(Pic::Icon("disc"), vec![("File", e.name)], "This is not an Xbox game, or the file is damaged. Crossbar plays games of the Xbox 360 and the original Xbox as .iso files.".into()); } else if self.lib.games.iter().any(|g| g.iso == p) { self.say("This game is already in Crossbar"); self.sounds.push(Snd::No); }
                else { self.choose(e.name, vec![("Copy to the Games Folder".into(), Act::CopyIso(p.clone())), ("Play From Where It Is".into(), Act::AddIso(p))]); } }
            Act::CopyIso(p) => { if self.loading.is_some() { self.say("Another game is still loading"); self.sounds.push(Snd::No); return None; } let Some(e) = self.walk.iter().flat_map(|w| &w.1).find(|e| e.path == p).cloned() else { return None }; self.sounds.push(Snd::Enter); return Some(Do::UsbLoad(vec![Found { path: p, name: e.name, size: e.size, have: false, bad: false, disc: false }])); }
            Act::AddIso(p) => { if !self.cfg.isos.contains(&p) { self.cfg.isos.push(p); } self.say("Added to your games"); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::DropIso(p) => { self.cfg.isos.retain(|x| *x != p); self.say("Removed from Crossbar. The file is still there."); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::UseFolder(p) => { self.cfg.game_folders.push(p); self.build(); self.say("The games in this folder are in Crossbar now"); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::DropFolder(p) => { let home = self.cfg.home.clone(); let mut n = 0; self.cfg.game_folders.retain(|x| { n += 1; n == 1 || home.join(x) != p }); self.build(); self.say("Crossbar does not use this folder any more"); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::OpenFolder => { self.sounds.push(Snd::Enter); return Some(Do::OpenFolder); }
            Act::SystemFiles => { self.build(); self.choose("Original Xbox System Files", vec![("Open the Folder in Windows".into(), Act::SystemFolder), ("Which Files".into(), Act::SystemInfo)]); }
            Act::SystemInfo => { let f = crate::xemu::find(&self.cfg.home); let t = |ok: bool, no: &str| if ok { "Found".to_string() } else { no.to_string() };
                self.show(Pic::Icon("console"), vec![("Engine", if f.ready() { "xemu" } else { "Built-in" }.into()), ("Boot ROM", t(f.boot.is_some(), if f.bad { "Not copied right" } else { "Missing" })), ("BIOS", t(f.bios.is_some(), "Missing"))], "xemu runs more original Xbox games, but it needs two files copied from your own console: the boot ROM (512 bytes) and a BIOS that starts unsigned programs. Put them into the folder. Without them the built-in engine runs the games.".into()); }
            Act::SystemFolder => { self.sounds.push(Snd::Enter); return Some(Do::SystemFolder); }
            Act::Controls => { let ps = self.pad == "ps"; let b = |x: &str, p: &str, k: &str| format!("{}     Keyboard: {k}", if ps { p } else { x });
                let mut v = vec![("Select", b("A", "Cross", "Enter")), ("Back", b("B", "Circle", "Esc")), ("Options", b("Y", "Triangle", "Tab")), ("Next Page", b("LB and RB", "L1 and R1", "Page Up, Page Down")), ("Guide", b("Xbox button", "PS button", "Home")), ("Quit a Game", if ps { "Hold Share and Options, or use the Guide" } else { "Hold Back and Start, or use the Guide" }.into())];
                if self.cfg.cheat_menu { v.push(("Cheat Menu", if ps { "Share and D-pad up, in some games" } else { "Back and D-pad up, in some games" }.into())); } v.push(("Full Screen", "Keyboard: F11".into())); if matches!(self.dash, 2..=6) { v.insert(0, ("Controls", "Controller and Keyboard".into())); } self.show(Pic::Icon("pad"), v, String::new()); }
            Act::Live => self.open_live(),
            Act::Discord => { self.sounds.push(Snd::Enter); return Some(Do::Discord); }
            Act::Update => { self.say("Looking for updates…"); self.note_t = 60.; self.sounds.push(Snd::Enter); return Some(Do::Update); }
            Act::Job(..) if self.moving => { self.say("Something else is still being copied or deleted"); self.sounds.push(Snd::No); }
            Act::Job(j, yes) => { self.moving = true; self.say("One moment…"); self.note_t = 600.; self.sounds.push(Snd::Enter); return Some(Do::Job(*j, yes)); }
            Act::Sure(t, yes, a) => { self.say(t); self.note_t = 30.; self.choose("Are You Sure?", vec![(yes.into(), *a)]); self.panel.sel = 1; self.panel.pos = 1.; }
            Act::UsbSave(i) => { let Some(s) = self.usb.saves.get(i).cloned() else { return None }; let job = |j: Job| Act::Job(Box::new(j), false); let mut r = vec![("Copy to This PC".into(), job(Job::ToPc(s.clone(), false))), ("Move to This PC".into(), job(Job::ToPc(s.clone(), true)))];
                if s.console { r.push(("Back Up for the 360".into(), job(Job::Keep(s.path.clone())))); } r.push(("Delete from USB".into(), Act::Sure("It leaves the USB drive. A backup copy is kept on this PC.", "Delete It", Box::new(job(Job::DeleteUsb(s.path.clone(), false)))))); self.choose(s.game, r); }
            Act::UsbOther(i) => { let Some(o) = self.usb.others.get(i).cloned() else { return None }; let job = |j: Job| Act::Job(Box::new(j), false); let mut r = vec![]; if !o.big { r.push(("Back Up to This PC".into(), job(Job::Keep(o.path.clone())))); }
                r.push(("Delete from USB".into(), Act::Sure(if o.big { "It is deleted for good. Install it again on the 360 if you need it." } else { "It leaves the USB drive. A backup copy is kept on this PC." }, "Delete It", Box::new(job(Job::DeleteUsb(o.path.clone(), o.big)))))); self.choose(o.title, r); }
            Act::Kept(i) => { let Some(k) = self.usb.kept.get(i).cloned() else { return None }; self.choose(k.title, vec![("Put Back on USB".into(), Act::Job(Box::new(Job::PutBack(k.path, None)), false))]); }
            Act::Restores(i, k) => { let m = self.mine(i, k); let at = saves::Places::new(&self.lib, &self.cfg.home, &self.cfg.usb_folders); let v = saves::backups_of(&at, &m); if v.is_empty() { self.say("There is no backup copy of this save yet"); self.sounds.push(Snd::No); } else { self.say("The save you have now is backed up first"); self.choose("Restore a Backup", v.into_iter().take(14).map(|(t, p)| (t, Act::Job(Box::new(Job::Restore(m.clone(), p)), false))).collect()); } }
            Act::Play(_) if self.moving => { self.say("A save is still being copied. Try again in a moment."); self.sounds.push(Snd::No); }
            Act::Play(i) => { self.phase = Phase::Leaving; self.clock = 0.; self.leaving = i; self.sounds.push(Snd::Launch); return Some(Do::Play(i)); }
            Act::Setting(s) => { let v = self.value(s); let rows = Self::choices(s).into_iter().enumerate().map(|(i, t)| (t, Act::Pick(s, i))).collect(); self.panel = Panel { title: self.item().title.clone(), pos: v as f32, rows, sel: v, now: Some(v), a: self.panel.a, open: true, before: v, up: None }; self.sounds.push(Snd::Panel); }
            Act::Pick(Set::Dash, v) => { let v = SHOWN[v.min(SHOWN.len() - 1)]; if v == self.dash_no() { self.sounds.push(Snd::Back); return None; } self.cfg.dash = v; self.sw = Some(0.); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::Pick(s, v) => { self.apply(s, v); self.build(); self.sounds.push(Snd::Enter); return Some(Do::Saved); }
            Act::GameInfo(i) => { let g = self.lib.games[i].clone(); let t = self.cfg.played.get(&g.time_key()).copied();
                self.show(Pic::Cover(i), vec![("Title", g.name.clone()), ("Last Played", date(g.played, c24)), ("Time Played", t.map_or("Counted from now on".into(), spent)), (if g.old { "Console" } else { "Achievements" }, if g.old { "Original Xbox".into() } else { format!("{} of {}", g.achievements.iter().filter(|a| a.done).count(), g.achievements.len()) }), ("Size", size(g.size)), ("Compatibility", tested(&g).map_or("Not tested yet".into(), |t| t.0.to_string())), ("Settings", Some(tune::words(self.cfg.tuned.get(&g.file()))).filter(|w| !w.is_empty()).unwrap_or("Normal".into())), ("Title Number", format!("{:08X}", g.id)), ("File", g.iso.display().to_string())], self.fixes.get(&format!("{:08X}", g.id)).map(|f| f.note.clone()).filter(|n| !n.is_empty()).or_else(|| tested(&g).map(|t| t.1)).unwrap_or_default()); }
            Act::SaveInfo(i, k) => { let g = &self.lib.games[i]; let s = g.saves[k].clone(); let n = g.name.clone(); self.show(Pic::Icon("saves"), vec![("Title", n), ("Name", s.name.clone()), ("Changed", date(s.when, c24)), ("Size", size(s.size))], String::new()); }
            Act::TrophyInfo(i, k) => { let g = &self.lib.games[i]; let a = g.achievements[k].clone(); let n = g.name.clone(); let mut r = vec![("Achievement", a.name.clone()), ("Game", n), ("Gamerscore", a.score.to_string())]; if a.done { r.push(("Earned", earned(a.when, c24, a.day))); } else if g.nameless() { r.push(("Earned", "Not known".into())); } self.show(if a.badge.is_empty() { Pic::Icon(if a.done { "gold" } else { "locked" }) } else { Pic::Badge(i, k) }, r, a.text); }
            Act::XboxGame(i) => { let x = self.lib.xbox.games[i].clone(); let pic = self.item().pic; let mut r = vec![("Title", x.name), ("Gamerscore", format!("{} of {}", x.score, x.max)), ("Achievements", format!("{} of {}", x.unlocked, x.all.max(x.unlocked)))]; if !x.last.is_empty() { r.push(("Last Played", x.last)); } r.push(("Copied", self.lib.xbox.copied.clone())); let t = if x.id.is_empty() { x.earned.iter().map(|e| format!("{} ({})", e.name, earned(e.when, c24, true))).collect::<Vec<_>>().join(", ") } else { String::new() }; self.show(pic, r, t); }
            Act::Profile => { let g = &self.lib.games; let (score, _, n) = self.score(); let t: u64 = self.cfg.played.values().sum(); let (tag, count) = (self.lib.gamertag.clone(), g.len());
                self.show(if self.me.is_some() { Pic::Me } else { Pic::Icon("user") }, vec![("Name", tag), ("Motto", if self.cfg.motto.is_empty() { "None".into() } else { self.cfg.motto.clone() }), ("Games", count.to_string()), ("Gamerscore", score.to_string()), ("Achievements", format!("{n} earned")), ("Time Played", if t == 0 { "Counted from now on".into() } else { spent(t) })], String::new()); }
            Act::EditName => { let t = self.lib.gamertag.clone(); self.edit("Name", t, 15, true); }
            Act::RenameGame(i) => { let g = &self.lib.games[i]; let (t, f) = (g.name.clone(), g.file()); self.edit("Name", t, 48, false); self.typing.game = Some(f); }
            Act::Tune(i) => self.tune(i, 0),
            Act::TuneOf(i, k) => { let o = &OPTS[k]; let v = tune::at(self.cfg.tuned.get(&self.lib.games[i].file()), o); let rows = o.values.iter().enumerate().map(|(n, x)| (x.1.to_string(), Act::TuneTo(i, k, n))).collect(); self.say(o.says); self.panel = Panel { title: o.name.into(), pos: v as f32, rows, sel: v, now: Some(v), a: self.panel.a, open: true, before: v, up: None }; self.sounds.push(Snd::Panel); }
            Act::TuneTo(i, k, v) => { let f = self.lib.games[i].file(); let s = self.cfg.tuned.entry(f.clone()).or_default(); tune::put(s, &OPTS[k], v); if s.is_empty() { self.cfg.tuned.remove(&f); } self.build(); self.say("Used from the next start of this game"); self.tune(i, k); return Some(Do::Saved); }
            Act::TuneReset(i) => { let f = self.lib.games[i].file(); if let Some(s) = self.cfg.tuned.get_mut(&f) { s.retain(|k, _| !OPTS.iter().any(|o| o.id == k)); if s.is_empty() { self.cfg.tuned.remove(&f); } } self.build(); self.say("This game has its normal settings again"); self.tune(i, 0); return Some(Do::Saved); }
            Act::Fav(i) => { let f = self.lib.games[i].file(); let on = !self.cfg.favorites.contains(&f); if on { self.cfg.favorites.push(f); } else { self.cfg.favorites.retain(|x| *x != f); } self.cfg.save(); self.build(); let l = self.list(); l.pos = l.sel as f32; self.sounds.push(Snd::Enter); self.say(if on { "Favorites come first in the list" } else { "Not a favorite any more" }); }
            Act::Pics(i) => { let g = &self.lib.games[i]; return self.open_pics(vec![(g.iso.clone(), g.name.clone())]); }
            Act::Shortcut(i) => { self.sounds.push(Snd::Enter); return Some(Do::Shortcut(i)); }
            Act::AllPics => { let v = self.lib.games.iter().map(|g| (g.iso.clone(), g.name.clone())).collect(); return self.open_pics(v); }
            Act::PicUse(back) => { let v = &self.view; let Some(f) = v.files.get(v.at) else { return None }; self.sounds.push(Snd::Enter); return Some(Do::Art(v.games[f.2].0.clone(), Some((f.0.clone(), back)))); }
            Act::PicFile => { let f = self.view.files.get(self.view.at)?.0.clone(); self.sounds.push(Snd::Enter); return Some(Do::ShowFile(f)); }
            Act::PicDelete => { let v = &mut self.view; if v.at >= v.files.len() { return None; } let f = v.files.remove(v.at).0; self.sounds.push(Snd::Back); self.say("The picture was deleted"); if v_empty(&self.view) { self.view.open = false; } else { self.view.at = self.view.at.min(self.view.files.len() - 1); } return Some(Do::DeletePic(f)); }
            Act::Snap => {} // only in the Guide
            Act::NextBox(i) => { self.sounds.push(Snd::Enter); self.say("Looking for another box"); return Some(Do::NextBox(i)); }
            Act::ArtBack(i) => { self.sounds.push(Snd::Enter); return Some(Do::Art(self.lib.games[i].iso.clone(), None)); }
            Act::Report(i) => { self.sounds.push(Snd::Enter); return Some(Do::Report(i)); }
            Act::EditMotto => { let t = self.cfg.motto.clone(); self.edit("Motto", t, 30, false); }
            Act::Picture(i) => { self.sounds.push(Snd::Enter); return Some(Do::Picture(i)); }
            Act::Usb => { if self.loading.is_some() { self.page = true; self.sure = false; self.sounds.push(Snd::Enter); } else if !self.looking { self.looking = true; self.found.clear(); self.build(); self.say("Looking at the USB drives…"); self.note_t = 60.; self.sounds.push(Snd::Enter); return Some(Do::UsbFind); } }
            Act::Load(i) if self.found.get(i).is_some_and(|f| f.disc && (f.bad || f.have)) => { let f = self.found[i].clone(); let t = KEPT[if f.bad { 2 } else { 0 }]; self.say(if f.bad { t } else { "This game is already on this PC" }); self.note_t = 30.;
                self.choose(f.name, vec![("Delete from USB".into(), Act::Sure(t, "Delete from USB", Box::new(Act::Job(Box::new(Job::ClearUsb(vec![f.path])), false))))]); }
            Act::Load(i) => { let v: Vec<Found> = self.found.iter().enumerate().filter(|(k, f)| !f.have && !f.bad && (i == usize::MAX || i == *k)).map(|f| f.1.clone()).collect(); if v.is_empty() { self.say("This game is already on this PC"); self.sounds.push(Snd::No); } else { self.sounds.push(Snd::Enter); return Some(Do::UsbLoad(v)); } }
            Act::Quit if self.loading.is_some() && !self.sure => { self.sure = true; self.say("A game is still loading. Press again to stop it and close."); self.sounds.push(Snd::No); }
            Act::Quit => { self.sounds.push(Snd::Back); return Some(Do::Quit); }
            Act::Stay => { self.note_t = 0.; self.sounds.push(Snd::Back); }
            Act::Resume | Act::Ask(_) | Act::CheatsNow | Act::Leave | Act::Switch(_) | Act::TurnOff => {}
        }
        None
    }

    fn target_colour(&self) -> ([f32; 3], f32) {
        let n = now(); let m = n.month as usize; let c = |m: usize| COLOURS[(m - 1) % 12 + 1].1;
        let col = if self.cfg.colour == 0 { c(m) } else { COLOURS[self.cfg.colour.min(13)].1 };
        let h = n.hour as f32 + n.minute as f32 / 60.; let day = 0.5 - 0.5 * ((h - 1.) / 24. * std::f32::consts::TAU).cos(); // darkest at 1 AM, brightest at 1 PM
        (col, if self.cfg.daylight { mix(0.22, 1., day.powf(0.8)) } else { 1. })
    }
    pub fn tick(&mut self, dt: f32) {
        self.time += dt; self.clock += dt; self.still += dt; self.tick_guide(dt); self.tick_shelves(dt); self.tick_live(dt);
        match self.phase { Phase::Intro if self.clock > 3.0 => { self.phase = Phase::Menu; self.clock = 0.; self.still = 0.; } Phase::Leaving if self.clock > 1.25 => { self.phase = Phase::Gone; self.clock = 0.; } Phase::Returning if self.clock > 0.8 => { self.phase = Phase::Menu; self.clock = 9.; self.still = 0.; } _ => {} }
        if let Some(t) = &mut self.sw { *t += dt; if *t > 0.32 { self.sw = None; self.change_dash(); } }
        // the blades are heavier and show their contents only once they stand still
        let slow = if self.dash == 1 { 0.52 } else if self.dash > 1 { 0.75 } else { 1. }; go(&mut self.cat_pos, self.cat as f32, dt * slow); go(&mut self.depth, self.stack.len() as f32, dt * slow);
        if self.dash == 1 && ((self.cat as f32 - self.cat_pos).abs() > 0.03 || (self.depth - self.stack.len() as f32).abs() > 0.03) { self.list_a = 0.; } self.list_a += (1. - self.list_a) * (1. - (-9. * dt).exp()); if self.list_a > 0.995 { self.list_a = 1.; }
        go(&mut self.page_in, 1., dt * 0.6); go(&mut self.panel.pos, self.panel.sel as f32, dt); go(&mut self.dialog, (self.dash == 7 && self.cat > 0) as u8 as f32, dt * 0.8); let at = (self.cat, self.cats[self.cat].list.sel); if at != self.tile_at { self.tile_at = at; self.tile_a = 0.; } go(&mut self.tile_a, 1., dt * 0.8);
        if let Some(t) = &mut self.slow { *t -= dt; if *t < 0. { self.slow = None; self.say("One moment…"); self.note_t = 60.; } } self.disk_t += dt; if self.disk_t > 20. { self.disk_t = 0.; self.disk.borrow_mut().clear(); }
        let c = self.cat; { let l = &mut self.cats[c].list; go(&mut l.pos, l.sel as f32, dt); } for l in &mut self.stack { go(&mut l.pos, l.sel as f32, dt); }
        if (self.depth - self.stack.len() as f32).abs() < 0.01 { self.old = None; }
        go(&mut self.view.a, self.view.open as u8 as f32, dt); if !self.view.open && self.view.a < 0.004 { if let Some(t) = self.view.tex.take() { self.trash.push(t.0); } }
        go(&mut self.panel.a, self.panel.open as u8 as f32, dt); go(&mut self.info.a, self.info.open as u8 as f32, dt); go(&mut self.typing.a, self.typing.open as u8 as f32, dt); go(&mut self.page_a, (self.page && self.loading.is_some()) as u8 as f32, dt);
        let (tc, tl) = self.target_colour(); let k = 1. - (-5. * dt).exp(); for i in 0..3 { self.colour[i] += (tc[i] - self.colour[i]) * k; } self.light += (tl - self.light) * k;
        // the game's own background appears after resting on it for a moment
        let want = match if self.cov && self.stack.len() == 1 { let l = &self.cats[self.cat].list; l.items[l.sel].pic } else { self.item().pic } { Pic::Cover(i) if self.phase == Phase::Menu && (self.still > 0.75 || self.cov && self.stack.len() == 1 && self.art_now == Some(i)) && self.dash == 0 && self.stack.len() <= self.cov as usize && self.cats[self.cat].icon == "game" && self.covers.get(i).is_some_and(|c| c.is_some_and(|c| c.1 != WHITE)) => Some(i), _ => None };
        let keep = self.phase == Phase::Leaving && self.art_now == Some(self.leaving);
        if want.is_some() && (self.art_a < 0.02 || self.art_now == want) { self.art_now = want; self.art_a = (self.art_a + dt / 0.55).min(1.); } else if !keep { self.art_a = (self.art_a - dt / 0.25).max(0.); }
        go(&mut self.setup.a, self.setup.open as u8 as f32, dt); if self.setup.test { if self.info.open { self.test_rows(); } else { self.setup.test = false; } }
        self.note_t -= dt; go(&mut self.note_a, (self.note_t > 0.) as u8 as f32, dt);
    }

    /// Puts the chosen dashboard in, at the beginning of its menu.
    fn change_dash(&mut self) { (self.dash, self.cov) = Self::dash_of(&self.cfg); self.shelf = 0; self.stack.clear(); self.old = None; self.cats.clear(); self.cat = Self::home(self.dash); self.cat_pos = self.cat as f32; self.depth = 0.; self.inside = false; self.dialog = 0.; self.panel.open = false; self.panel.a = 0.; self.art_a = 0.; self.build(); self.list_a = 0.; self.clock = 0.; self.phase = if self.cfg.intro { self.sounds.push(Snd::Start); Phase::Intro } else { Phase::Menu }; }

    fn pic(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, p: Pic, x: f32, y: f32, s: f32, a: f32) -> f32 {
        // s: 0 = small, 1 = selected, above = selected with the panel open. Gives back half of the width.
        if let Pic::Cover(i) = p { if let Some(Some((t, _))) = self.covers.get(i) { let (w, h) = g.get(*t); let hh = mix(54., 118., s); let ww = hh * w / h; b.add(*t, [x - ww / 2., y - hh / 2., ww, hh], Look { radius: 2., ..Look::alpha(a) }); return ww / 2.; } }
        let own = match p { Pic::Me => self.me, Pic::Tile(i) => self.tiles.get(i).map(|t| t.1), p => self.badge_of(g, p) };
        if let Some(t) = own { let z = mix(48., 100., s); b.add(t, [x - z / 2., y - z / 2., z, z], Look { radius: 3., ..Look::alpha(a) }); return z / 2.; }
        let n = match p { Pic::Icon(n) => n, Pic::Me | Pic::Tile(_) => "user", Pic::Badge(..) => "gold", _ => "disc" }; let z = mix(40., 84., s); let t = art.icon(g, n); b.add(t, [x - z / 2., y - z / 2., z, z], Look::alpha(a)); z / 2.
    }
    fn words(g: &mut Gfx, art: &mut Art, b: &mut Batch, s: &str, x: f32, y: f32, size: f32, a: f32, glow: f32) -> f32 {
        // y = middle of the line
        if s.is_empty() || a < 0.004 { return 0.; }
        let l = art.label(g, s, size); let r = [x - PAD, y - l.h / 2., l.w, l.h];
        b.add(l.glow, [r[0], r[1] + 1., r[2], r[3]], Look::color([0., 0., 0., a * 0.62]));
        if glow > 0. { b.add(l.glow, r, Look { light: true, ..Look::color([0.85, 0.92, 1., a * glow]) }); }
        b.add(l.tex, r, Look::alpha(a)); l.w - PAD * 2.
    }
    fn words_right(g: &mut Gfx, art: &mut Art, b: &mut Batch, s: &str, x: f32, y: f32, size: f32, a: f32) { let w = art.width(s, size); Self::words(g, art, b, s, x - w, y, size, a, 0.); }

    fn draw_list(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, l: &List, level: usize, a: f32) {
        let come = if level == 0 { (self.cat as f32 - self.cat_pos) * 110. } else { 0. };
        let rel = level as f32 - self.depth; if rel > 1.0 || rel < -1.6 { return; }
        let pan = self.panel.a; let home = if level == 0 { if self.cov { 160. } else { 376. } } else if level == 1 && self.cov && self.cats[self.cat].icon == "game" { 440. } else { 413. }; let here = 1. - rel.abs().min(1.); // 1 = this list has the focus
        let x = if rel <= 0. { mix(home, 113., -rel) } else { mix(home, 540., rel) } - pan * mix(20., 62., here) + come; let base = 333.;
        let look = if rel <= 0. { 1. } else { 1. - rel }; let any = l.items.iter().any(|i| !matches!(i.pic, Pic::Icon(_))); let glow = 0.55 + 0.25 * (self.time * 2.6).sin();
        for (i, it) in l.items.iter().enumerate() {
            let d = i as f32 - l.pos; if d < -7. || d > 8. || (self.phase == Phase::Leaving && level == 0 && i == l.sel) { continue; } // the starting game is drawn on its own
            let s = (1. - d.abs()).max(0.); let cover = !matches!(it.pic, Pic::Icon(_)); let step = if any { 60. } else { 53. };
            let up = if level == 0 && !self.cov { 253. } else if cover { 104. } else { 100. }; // the first list jumps over the row of categories
            let y = base + if d > 0. { let f = d.min(1.); f * if any { 112. } else { 108. } + (d - f) * step } else { let f = (-d).min(1.); -f * up - (-d - f) * step };
            let cross = if level == 0 && !self.cov && d < 0. && d > -1. { ((-d - 0.5).abs() * 2.).powi(2) } else { 1. };
            let mut al = a * look * cross * mix(0.70, 1., s); if rel < 0. { al *= mix(mix(0.12, 1., s), 1., 1. + rel.max(-1.)); }
            al *= mix(1., mix(0.35, 1., s), pan * here); let edge = if self.cov { (y - 118.) / 40. } else { (y + 20.) / 60. }.clamp(0., 1.) * ((740. - y) / 60.).clamp(0., 1.); al *= edge;
            if al < 0.004 { continue; }
            let half = self.pic(g, art, b, it.pic, x, y, s * (1. + 0.42 * pan * here), al);
            // the words: only the list with the focus shows them
            let ta = al * (1. + rel.clamp(-1., 0.) * 1.6).max(0.) * mix(1., 0.55, pan); if ta < 0.004 { continue; }
            let wide = cover && half > 0.; let tx = x + if wide { half.max(mix(66., 0., s)) + 18. } else { mix(68., 72., s) };
            let max = g_width(g) - tx - 60.; let dy = if it.sub.is_empty() { 0. } else { 10. };
            let t = art.fit(&it.title, 19., max); Self::words(g, art, b, &t, tx, y - dy, 19., ta * mix(0.86, 1., s), s * s * glow * here);
            let t = art.fit(&it.sub, 13., max); Self::words(g, art, b, &t, tx, y + 11., 13., ta * mix(0.78, 0.95, s), 0.);
        }
    }

    pub fn draw(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch) -> Globals {
        b.clear(); art.set_scale(g, g.tall() / 720.); let w = g_width(g); if let Some(gl) = self.guide_only(g, art, b, w) { return gl; } if self.dash > 0 { return self.draw_x(g, art, b); }
        let (mut wave, menu, mut black, mut slide) = (1., 1., 0., 0.); let mut menu: f32 = menu;
        match self.phase {
            Phase::Intro => { wave = ease((self.clock - 0.15) / 1.6); menu = 0.; black = 1. - ease(self.clock / 1.4); let a = ease((self.clock - 0.9) / 0.8) * ease((3.0 - self.clock) / 0.45);
                let s = 34.; let t = "Crossbar"; let x = w * 0.62 - art.width(t, s) / 2.; Self::words(g, art, b, t, x + (1. - ease((self.clock - 0.9) / 2.2)) * 14., 300., s, a, 0.25 * a); }
            Phase::Menu => { let k = ease(self.clock / 0.55); menu = k; slide = (1. - k) * 70.; }
            Phase::Leaving => { let k = ease(self.clock / 0.4); menu = 1. - k; black = ease((self.clock - 0.55) / 0.65); }
            Phase::Gone => { menu = 0.; black = 1.; }
            Phase::Returning => { menu = ease((self.clock - 0.2) / 0.6); black = 1. - ease(self.clock / 0.6); }
        }
        let inf = ease(self.info.a); let pg = ease(self.page_a) * menu; menu *= (1. - inf) * (1. - pg) * (1. - self.guide.shown()); let c = self.colour; let l = self.light * wave;
        let globals = Globals { view: [w, 720., self.time, wave * mix(0.55, 1., self.light)], low: [c[0] * l, c[1] * l, c[2] * l, 1.], high: [c[0] * l * 0.27, c[1] * l * 0.27, c[2] * l * 0.30, 1.],
            tint: [mix(c[0], 0.86, 0.62), mix(c[1], 0.89, 0.62), mix(c[2], 1., 0.62), if self.cfg.sparkles { 1. } else { 0. }], ..Default::default() };
        // the game's own background
        let aa = ease(self.art_a) * (1. - inf * 0.75);
        if let Some(Some(Some((_, t)))) = self.art_now.map(|i| self.covers.get(i).copied()) {
            let (tw, th) = g.get(t); let k = (w / tw).max(720. / th); let (iw, ih) = (tw * k, th * k); b.add(t, [(w - iw) / 2., (720. - ih) / 2., iw, ih], Look::alpha(aa));
            let sh = aa * if self.phase == Phase::Leaving { 1. - ease(self.clock / 0.4) } else { 1. }; // shade on the left so the menu stays readable
            b.add(WHITE, [0., 0., w * 0.72, 720.], Look { c0: [0., 0., 0., 0.80 * sh], c1: [0., 0., 0., 0.], ..Look::alpha(1.) }); b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., if self.cov { mix(0.18, 0.62, ease(self.depth.min(1.))) } else { 0.18 } * sh]));
        }
        if menu > 0.003 {
            let d1 = self.depth.min(1.); let pan = self.panel.a;
            // the chosen list, then the row of categories over it
            let list = &self.cats[self.cat].list; let box_a = self.cov && self.cats[self.cat].icon == "game"; if box_a { self.draw_shelves(g, art, b, w, menu * self.list_a * (2. - self.depth).clamp(0., 1.), ease(d1)); } else { self.draw_list(g, art, b, list, 0, menu * self.list_a); }
            for (i, l) in self.stack.iter().enumerate() { self.draw_list(g, art, b, l, i + 1, menu); }
            if let Some(o) = &self.old { self.draw_list(g, art, b, o, self.stack.len() + 1, menu); }
            if self.cov { self.draw_top(g, art, b, w, menu); } else { for (i, c) in self.cats.iter().enumerate() {
                let d = i as f32 - self.cat_pos; let s = (1. - d.abs()).max(0.); let gap = |d: f32| { let f = d.abs().min(1.); (f * 141. + (d.abs() - f) * 134.) * d.signum() };
                let x = 376. + gap(d) + slide * (1. + d * 0.35) - d1 * mix(60., 261., s) - pan * 20.; let z = mix(58., 74., s) * mix(1., 0.94, d1); let a = menu * mix(mix(0.62, 0.14, d1), 1., s);
                let t = art.icon(g, c.icon); b.add(t, [x - z / 2., 195. - z / 2., z, z], Look::alpha(a * mix(1., 0.6, pan)));
                let ta = menu * s * s * (1. - d1); let tw = art.width(c.name, 14.); Self::words(g, art, b, c.name, x - tw / 2., 239., 14., ta * mix(1., 0.6, pan), 0.);
            } }
            if d1 > 0.02 { let t = art.icon(g, "arrow"); b.add(t, [if box_a && self.depth < 1.5 { 378. } else { 228. } - 12. + (1. - d1) * 60. - pan * 40., 333. - 12., 24., 24.], Look::alpha(menu * d1 * 0.9)); }
            // clock; hidden while a game's picture (with its logo there) is shown
            if self.cov { self.draw_hints(g, art, b, w, menu); } else { let n = now(); Self::words_right(g, art, b, &format!("{}/{}  {}", n.month, n.day, clock(n.hour, n.minute, self.cfg.clock24)), w - 113., 70., 19., menu * (1. - ease(self.art_a))); }
            // hint for the options
            if !self.cov && !self.item().options.is_empty() { let a = menu * (1. - pan) * 0.9; let x = w - 190.; b.add(WHITE, [x, 635., 108., 27.], Look { c0: [0.45, 0.46, 0.5, 0.34 * a], c1: [0.1, 0.1, 0.12, 0.42 * a], radius: 3., down: true, ..Look::alpha(1.) });
                let t = art.icon(g, if self.pad == "ps" { "btnTriangle" } else { "btnY" }); b.add(t, [x + 10., 640., 17., 17.], Look::alpha(a)); Self::words(g, art, b, "Options", x + 36., 648.5, 14., a, 0.); }
        }
        self.draw_view(g, art, b, w, if self.phase == Phase::Menu { 1. } else { 0. });
        // side panel: grey glass that fades out to the right
        let p = self.panel.a * menu;
        if p > 0.004 {
            let x = w - 395. + (1. - self.panel.a) * 26.; b.add(WHITE, [x, 0., 250., 720.], Look { c0: [0.25, 0.25, 0.275, 0.94 * p], c1: [0.06, 0.06, 0.07, 0.72 * p], ..Look::alpha(1.) });
            b.add(WHITE, [x + 250., 0., 160., 720.], Look { c0: [0.06, 0.06, 0.07, 0.72 * p], c1: [0., 0., 0., 0.45 * p], ..Look::alpha(1.) }); b.add(WHITE, [x, 0., 1.4, 720.], Look::color([0.75, 0.77, 0.82, 0.6 * p]));
            let n = self.panel.rows.len(); let top = (367. - if n > 6 { self.panel.now.unwrap_or(0) as f32 * 27. } else { 0. }).clamp(100., 367.).min(620. - n as f32 * 27.).max(90.);
            for (i, r) in self.panel.rows.iter().enumerate() { let y = top + i as f32 * 27.; let on = i == self.panel.sel; if self.panel.now == Some(i) { b.add(WHITE, [x + 9., y - 3., 6., 6.], Look { radius: 3., ..Look::alpha(p) }); }
                let tx = x + if self.panel.now.is_some() { 24. } else { 12. }; let t = art.fit(&r.0, 17., w - tx - 18.); Self::words(g, art, b, &t, tx, y, 17., p * if on { 1. } else { 0.72 }, if on { 0.8 + 0.2 * (self.time * 2.6).sin() } else { 0. }); }
        }
        // loading from USB: a page with a bar, or a small bar in the corner while the menu is used
        if let Some(l) = &self.loading {
            let title = if l.of > 1 { format!("Loading {}  ({} of {})", l.name, l.at, l.of) } else { format!("Loading {}", l.name) }; let left = match l.left { Some(s) => format!("{} left", wait_text(s)), None => "Working out the time…".into() };
            let bar = |b: &mut Batch, x: f32, y: f32, bw: f32, h: f32, a: f32| { b.add(WHITE, [x, y, bw, h], Look { c0: [0.05, 0.05, 0.06, 0.75 * a], c1: [0.2, 0.2, 0.22, 0.75 * a], radius: h / 2., down: true, ..Look::alpha(1.) });
                b.add(WHITE, [x, y, (bw * l.bar).max(h), h], Look { c0: [0.96, 0.98, 1., a], c1: [0.62, 0.70, 0.84, a], radius: h / 2., down: true, ..Look::alpha(1.) }); let p = (self.time * 0.45).fract() * 1.3 - 0.15; let sx = x + (bw * l.bar).max(h) * p; let w2 = 46.; let (s, e) = (sx.max(x + h / 2.), (sx + w2).min(x + (bw * l.bar).max(h) - h / 2.)); let at = |v: f32| 0.35 * a * (1. - ((v - sx - w2 / 2.) / (w2 / 2.)).abs()).max(0.); let mut q = s; while q < e { let n = (q + 2.).min(e); b.add(WHITE, [q, y + 1., n - q, h - 2.], Look { light: true, ..Look::color([1., 1., 1., at((q + n) / 2.)]) }); q = n; } };
            if pg > 0.004 {
                b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., 0.35 * pg])); let m = w / 2.;
                for y in [132., 585.] { b.add(WHITE, [0., y, m, 1.2], Look { c0: [1., 1., 1., 0.05 * pg], c1: [1., 1., 1., 0.4 * pg], ..Look::alpha(1.) }); b.add(WHITE, [m, y, m, 1.2], Look { c0: [1., 1., 1., 0.4 * pg], c1: [1., 1., 1., 0.05 * pg], ..Look::alpha(1.) }); }
                self.pic(g, art, b, Pic::Icon("usb"), m, 235. + (1. - self.page_a) * 40., 1., pg); let bw = 520.; let x = m - bw / 2.; let t = art.fit(&title, 19., bw); let tw = art.width(&t, 19.); Self::words(g, art, b, &t, m - tw / 2., 325., 19., pg, 0.3);
                bar(b, x, 362., bw, 14., pg); Self::words(g, art, b, &format!("{:.0}%", (l.bar * 100.).floor()), x, 400., 16., pg, 0.); Self::words_right(g, art, b, &left, x + bw, 400., 16., pg);
                let t = if l.checking { "Checking that the copy is perfect" } else { "Copying to your games folder. Leave the drive plugged in." }; let tw = art.width(t, 14.); Self::words(g, art, b, t, m - tw / 2., 446., 14., pg * 0.75, 0.);
                let ps = self.pad == "ps"; let (t1, t2) = ("Keep Loading in the Background", if self.sure { "Press again to cancel" } else { "Cancel" }); let all = 52. + art.width(t1, 15.) + 40. + art.width(t2, 15.); let mut x = m - all / 2.;
                for (i, t) in [(if ps { "btnCircle" } else { "btnB" }, t1), (if ps { "btnSquare" } else { "btnX" }, t2)] { let ic = art.icon(g, i); b.add(ic, [x, 602., 20., 20.], Look::alpha(pg)); x += 26. + Self::words(g, art, b, t, x + 26., 612., 15., pg, 0.) + 40.; }
            }
            let a = (1. - pg) * (1. - inf) * (1. - black) * (1. - self.note_a) * (1. - ease(self.panel.a)) * if self.phase == Phase::Menu { 1. } else { 0. };
            if a > 0.004 { let x = w - 113. - 214.; b.add(WHITE, [x - 14., 93., 242., 42.], Look { c0: [0.30, 0.30, 0.33, 0.88 * a], c1: [0.12, 0.12, 0.14, 0.88 * a], radius: 10., down: true, ..Look::alpha(1.) }); let n = art.fit(&format!("Loading {}", l.name), 13., 170.); Self::words(g, art, b, &n, x, 106., 13., a, 0.); Self::words_right(g, art, b, &format!("{:.0}%", (l.bar * 100.).floor()), x + 214., 106., 13., a); bar(b, x, 119., 214., 7., a); }
        }
        // information screen between two thin lines
        if inf > 0.004 {
            b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., 0.35 * inf]));
            for y in [132., 585.] { let m = w / 2.; b.add(WHITE, [0., y, m, 1.2], Look { c0: [1., 1., 1., 0.05 * inf], c1: [1., 1., 1., 0.4 * inf], ..Look::alpha(1.) }); b.add(WHITE, [m, y, m, 1.2], Look { c0: [1., 1., 1., 0.4 * inf], c1: [1., 1., 1., 0.05 * inf], ..Look::alpha(1.) }); }
            let x = w / 2. - 95.; self.pic(g, art, b, self.info.pic, x, 232. + (1. - self.info.a) * 60., 1., inf); let t2 = ease((self.info.a - 0.6) / 0.4) * inf; let mut y = 332.;
            for (k, v) in &self.info.rows { Self::words_right(g, art, b, k, x - 10., y, 16., t2 * 0.8); let v = art.fit(v, 16., w - x - 90.); Self::words(g, art, b, &v, x + 14., y, 16., t2, 0.); y += 27.; }
            if !self.info.text.is_empty() { y += 10.; for l in art.wrap(&self.info.text, 16., 520.) { Self::words(g, art, b, &l, x + 14., y, 16., t2, 0.); y += 25.; } }
            let t = art.icon(g, if self.pad == "ps" { "btnCircle" } else { "btnB" }); b.add(t, [w / 2. - 36., 602., 20., 20.], Look::alpha(inf)); Self::words(g, art, b, "Back", w / 2. - 8., 612., 16., inf, 0.);
        }
        let over = self.page_live.a > 0.; if !over { self.draw_typing(g, art, b, w, ease(self.typing.a) * menu); }
        if self.note_a > 0.004 && self.page_live.a < 0.5 { let a = self.note_a * (1. - black); let tw = art.width(&self.note, 15.); let x = w - 100. - tw; b.add(WHITE, [x - 18., 93. - (1. - self.note_a) * 12., tw + 36., 36.], Look { c0: [0.36, 0.36, 0.39, 0.92 * a], c1: [0.15, 0.15, 0.17, 0.92 * a], radius: 18., down: true, ..Look::alpha(1.) }); Self::words(g, art, b, &self.note, x, 111. - (1. - self.note_a) * 12., 15., a, 0.); }
        if black > 0.002 { b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., black])); }
        if let Some(t) = self.sw { b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., ease(t / 0.28)])); }
        self.draw_start(g, art, b, w); self.draw_setup(g, art, b, w); self.draw_guide(g, art, b, w); if over { self.draw_live(g, art, b, w); self.draw_typing(g, art, b, w, ease(self.typing.a)); } globals
    }
    fn draw_typing(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32, k: f32) {
        if k > 0.004 {
            let t = &self.typing; b.add(WHITE, [0., 0., w, 720.], Look::color([0., 0., 0., 0.58 * k])); let (kw, kh, gap) = (58., 44., 6.); let bw = 10. * kw + 9. * gap; let x0 = (w - bw) / 2.; let y0 = 298. + (1. - self.typing.a) * 40.;
            b.add(WHITE, [x0 - 26., y0 - 116., bw + 52., 430.], Look { c0: [0.23, 0.23, 0.26, 0.93 * k], c1: [0.07, 0.07, 0.08, 0.93 * k], radius: 8., down: true, ..Look::alpha(1.) });
            Self::words(g, art, b, t.title, x0, y0 - 88., 16., k * 0.85, 0.); let c = format!("{} / {}", t.text.len(), t.max); Self::words_right(g, art, b, &c, x0 + bw, y0 - 88., 13., k * 0.7);
            b.add(WHITE, [x0, y0 - 70., bw, 44.], Look { radius: 4., ..Look::color([0., 0., 0., 0.55 * k]) }); let mut shown = t.text.as_str(); while art.width(shown, 21.) > bw - 34. { shown = &shown[1..]; } let tw = if shown.is_empty() { 0. } else { Self::words(g, art, b, shown, x0 + 14., y0 - 48., 21., k, 0.); art.width(shown, 21.) };
            if (self.time * 1.8).fract() < 0.55 { b.add(WHITE, [x0 + 15. + tw, y0 - 61., 1.6, 26.], Look::alpha(k)); }
            let glow = 0.8 + 0.2 * (self.time * 2.6).sin();
            let mut key = |g: &mut Gfx, art: &mut Art, b: &mut Batch, s: &str, x: f32, y: f32, kw: f32, on: bool, lit: bool| { let z = if on { [0.80, 0.84, 0.92, 0.95 * k * glow] } else if lit { [0.42, 0.50, 0.70, 0.9 * k] } else { [0.36, 0.36, 0.40, 0.75 * k] };
                b.add(WHITE, [x, y, kw, kh], Look { c0: z, c1: [z[0] * 0.72, z[1] * 0.72, z[2] * 0.76, z[3]], radius: 4., down: true, ..Look::alpha(1.) }); let sz = if s.len() > 1 { 15. } else { 19. }; let tw = art.width(s, sz);
                if on { let l = art.label(g, s, sz); b.add(l.tex, [x + (kw - tw) / 2. - PAD, y + kh / 2. - l.h / 2., l.w, l.h], Look::color([0., 0., 0., k])); /* dark on the bright key */ let l = art.label(g, s, sz); b.add(l.tex, [x + (kw - tw) / 2. - PAD, y + kh / 2. - l.h / 2., l.w, l.h], Look::color([0.02, 0.03, 0.08, k])); } else { Self::words(g, art, b, s, x + (kw - tw) / 2., y + kh / 2., sz, k, 0.); } };
            for (r, row) in KEYS.iter().enumerate() { for (c, ch) in row.chars().enumerate() { let s = if t.shift { ch.to_ascii_uppercase() } else { ch }.to_string(); key(g, art, b, &s, x0 + c as f32 * (kw + gap), y0 + r as f32 * (kh + gap), kw, t.row == r && t.col == c, false); } }
            for (i, (s, c, n)) in WIDE.iter().enumerate() { key(g, art, b, s, x0 + *c as f32 * (kw + gap), y0 + 4. * (kh + gap), *n as f32 * (kw + gap) - gap, t.row == 4 && t.col >= *c && t.col < c + n, i == 0 && t.shift); }
            if t.error.is_empty() { let ps = self.pad == "ps"; let mut x = x0; for (i, s) in [(if ps { "btnSquare" } else { "btnX" }, "Delete"), (if ps { "btnTriangle" } else { "btnY" }, "Space"), (if ps { "btnCircle" } else { "btnB" }, "Cancel")] { let ic = art.icon(g, i); b.add(ic, [x, y0 + 266., 18., 18.], Look::alpha(k)); x += 26. + Self::words(g, art, b, s, x + 25., y0 + 275., 14., k * 0.9, 0.) + 22.; }
                Self::words_right(g, art, b, if ps { "Options button = Done" } else { "Start = Done" }, x0 + bw, y0 + 275., 14., k * 0.7); } else { Self::words(g, art, b, &t.error, x0, y0 + 275., 15., k, 0.4); }
        }
    }
    fn draw_start(&self, g: &mut Gfx, art: &mut Art, b: &mut Batch, w: f32) {
        // the chosen game's cover comes to the middle while everything else goes dark
        if self.phase == Phase::Leaving { let k = ease(self.clock / 0.7); let out = 1. - ease((self.clock - 0.85) / 0.4); let s = 1. + k * 1.1; if self.cov { self.draw_box_start(g, art, b, w, k, out); } else { self.pic(g, art, b, Pic::Cover(self.leaving), mix(if self.dash == 0 { 376. } else { w / 2. }, w / 2., k), mix(333., 340., k), s, out * if self.dash == 0 { 1. } else { k }); } }
        if self.phase == Phase::Gone { let a = ease(self.clock / 0.8); let t = format!("Starting {}", self.lib.games.get(self.leaving).map_or("", |g| &g.name)); let tw = art.width(&t, 17.); Self::words(g, art, b, &t, (w - tw) / 2., 360., 17., a * 0.8, 0.);
            let a2 = ease((self.clock - 6.) / 1.5) * 0.6; let t = "Preparing the graphics. This takes longest the first time."; let tw = art.width(t, 13.); Self::words(g, art, b, t, (w - tw) / 2., 424., 13., a2, 0.);
            for i in 0..3 { let p = 0.25 + 0.75 * (0.5 + 0.5 * (self.time * 4.2 - i as f32 * 0.9).sin()).powi(2); b.add(WHITE, [w / 2. - 19. + i as f32 * 16., 392., 6., 6.], Look { radius: 3., ..Look::alpha(a * p * 0.85) }); } }
    }
}
fn g_width(g: &Gfx) -> f32 { 720. * g.size.0 as f32 / g.tall() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tested_games() { let g = |id, n: &str| Game { id, disc_name: n.into(), ..Default::default() }; assert_eq!(tested(&g(0x4D530919, "Halo 4")).unwrap().0, "Perfect"); assert_eq!(tested(&g(0x41560855, "")).unwrap().0, "Smaller issues"); assert!(tested(&g(0x545407F2, "GTA IV")).is_none() && tested(&g(0x545407F2, "GTA IV - Episodes from Liberty City")).is_some() && tested(&g(1, "x")).is_none()); }
}
