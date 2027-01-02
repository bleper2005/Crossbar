//! Settings and play times, kept in crossbar.json next to the program.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Only for people who already had Xenia: the folder of this program holds the saves and the profile. Empty = "Data" next to Crossbar.
    pub xenia: PathBuf,
    /// Folders with games; the first one also gets the games loaded from USB. Names without a drive letter are next to Crossbar.
    pub game_folders: Vec<PathBuf>, /** single games that stay where they are */ pub isos: Vec<PathBuf>, pub extra_args: Vec<String>, /** the same for the engine of original Xbox games */ pub extra_args_xbox: Vec<String>,
    /// Look for new versions and game settings at the start. version = the one that ran last.
    pub updates: bool, pub version: String, /** the real boxes of the games from the internet, see boxes.rs */ pub boxes: bool,
    /// Which menu is shown, see menu::DASHES. The Xbox menus had no music, so theirs has its own volume.
    pub dash: usize, pub music360: u32,
    /// 0 = changes with the month, 1.. = fixed colour
    pub colour: usize, pub daylight: bool, pub sparkles: bool, pub music: u32, pub sounds: u32,
    pub window: bool, pub cheat_menu: bool, pub clock24: bool, pub intro: bool, pub motto: String, /** the chosen picture, if it is one that comes with Crossbar: 1 = the first */ pub pic: u32,
    /// The built-in emulator. Empty = engine\\Crossbar Engine.exe next to this program.
    pub engine: PathBuf,
    /// Measured speeds of the last load from USB (bytes per second), for the next estimate.
    pub usb_speed: f64, pub usb_check: f64,
    /// An unfinished load, removed at the next start if the program was closed in between.
    pub unfinished: PathBuf,
    /// Folders to look in instead of the USB drives (for tests).
    pub usb_folders: Vec<PathBuf>,
    /// seconds played per title number, counted by this program
    pub played: BTreeMap<String, u64>,
    /// By file name: names given in the menu, and when a game was last started (for discs that share one title number).
    pub names: BTreeMap<String, String>, pub last: BTreeMap<String, u64>, /** file names of the games that come first */ pub favorites: Vec<String>, /** of the game list: 0 = last played, 1 = name, 2 = time played */ pub order: usize, /** keep a copy of changed saves after every game */ pub backups: bool, /** settings of single games, see tune.rs */ pub tuned: BTreeMap<String, crate::tune::Set>,
    /// The controller for all games. By file name: patches that are on, and the checksums of the programs on the disc.
    pub pad: crate::tune::Set, pub patched: BTreeMap<String, Vec<String>>, pub sums: BTreeMap<String, Vec<String>>, /** the questions of the first start were shown */ pub greeted: bool,
    #[serde(skip)] pub file: PathBuf, /** the folder of the settings */ #[serde(skip)] pub home: PathBuf,
}
impl Default for Config {
    fn default() -> Self {
        Self { xenia: PathBuf::new(), game_folders: vec!["Games".into()], isos: vec![], updates: true, version: String::new(), boxes: true, extra_args: vec![], extra_args_xbox: vec![], dash: 9, music360: 0, colour: 0, daylight: true, sparkles: true,
            music: 4, sounds: 7, window: false, cheat_menu: true, clock24: false, intro: true, motto: String::new(), pic: 0, engine: PathBuf::new(), usb_speed: 27e6, usb_check: 200e6, unfinished: PathBuf::new(), usb_folders: vec![], played: BTreeMap::new(), favorites: vec![], order: 0, backups: true, names: BTreeMap::new(), last: BTreeMap::new(), tuned: BTreeMap::new(), pad: BTreeMap::new(), patched: BTreeMap::new(), sums: BTreeMap::new(), greeted: false, file: PathBuf::new(), home: PathBuf::new() }
    }
}
impl Config {
    pub fn load(file: PathBuf) -> Self {
        let mut c: Config = match std::fs::read_to_string(&file) {
            Ok(s) => serde_json::from_str(&s).map(|mut c: Config| { c.greeted |= !s.contains("\"greeted\""); c }).unwrap_or_else(|_| { let _ = std::fs::copy(&file, file.with_extension("broken.json")); Config::default() }),
            Err(_) => Config::default() };
        c.home = file.parent().map(|p| p.to_path_buf()).unwrap_or_default(); c.file = file; if c.game_folders.is_empty() { c.game_folders.push("Games".into()); } c
    }
    /// Where the emulator keeps the profile, the saves and its prepared effects.
    pub fn data(&self) -> PathBuf { if self.xenia.as_os_str().is_empty() { self.home.join("Data") } else { self.xenia.parent().map(|p| p.to_path_buf()).unwrap_or_default() } }
    pub fn folder(&self, i: usize) -> PathBuf { self.game_folders.get(i).map(|p| self.home.join(p)).unwrap_or_default() }
    /// All places with games: folders and single files.
    pub fn sources(&self) -> Vec<PathBuf> { (0..self.game_folders.len()).map(|i| self.folder(i)).chain(self.isos.iter().cloned()).collect() }
    pub fn save(&self) {
        if self.file.as_os_str().is_empty() { return; }
        let tmp = self.file.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap()).is_ok() { let _ = std::fs::rename(&tmp, &self.file); }
    }
}
