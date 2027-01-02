//! Finds the games, their official artwork, the profile, achievements and saves. Only reads, never writes to them.
use crate::gfx::Image;
use sha1::{Digest, Sha1};
use std::{fs::{self, File}, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, time::{Duration, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Default)]
pub struct Achievement { /** its number in the game */ pub id: u32, pub name: String, pub text: String, pub score: u32, pub done: bool, pub when: u64, /** only the day is known */ pub day: bool, /** the badge as a PNG, once it was earned */ pub badge: Vec<u8> }
#[derive(Clone, Default)]
pub struct Save { pub name: String, pub path: PathBuf, pub size: u64, pub when: u64 }
#[derive(Clone, Default)]
pub struct Game { /** a game of the original Xbox, see xbox.rs */ pub old: bool, pub name: String, /** the name without the user's own one */ pub disc_name: String, /** another disc has the same title number, like GTA IV and its episodes */ pub shared: bool, pub id: u32, pub iso: PathBuf, pub size: u64, pub achievements: Vec<Achievement>, pub saves: Vec<Save>, pub played: u64, /** the same game in the real Xbox profile */ pub online: Option<XboxGame> }
#[derive(Clone, Default)]
pub struct Library { pub games: Vec<Game>, pub gamertag: String, pub profile: PathBuf, pub xbox: Xbox }
/// What the real Xbox profile shows, kept in xbox.json next to the settings. The emulator's own profile is never changed by it.
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Xbox { pub gamertag: String, pub copied: String, pub games: Vec<XboxGame> }
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct XboxGame { pub name: String, /** title number of the disc, empty = not a 360 game */ pub id: String, pub score: u32, pub max: u32, pub unlocked: usize, pub all: usize, pub last: String, /** the ones whose names are known */ pub earned: Vec<Earned> }
#[derive(Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct Earned { pub name: String, pub when: u64, /** a file in "Xbox badges", then its contents */ pub badge: String, #[serde(skip)] pub png: Vec<u8> }

fn le32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn be32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) }
fn be64(b: &[u8], o: usize) -> u64 { u64::from_be_bytes(b[o..o + 8].try_into().unwrap()) }
fn utf16(b: &[u8]) -> String { char::decode_utf16(b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]))).map(|c| c.unwrap_or(' ')).collect() }
pub fn unix(t: SystemTime) -> u64 { t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs() }
fn filetime(t: u64) -> u64 { (t / 10_000_000).saturating_sub(11_644_473_600) }

/// Where a file of the top folder is in a disc image: (place, size).
pub fn on_disc(f: &mut File, want: &str) -> Option<(u64, u32)> {
    let mut h = [0u8; 28];
    let base = [0u64, 0xFD90000, 0x2080000, 0x18300000].into_iter().find(|b| f.seek(SeekFrom::Start(b + 0x10000)).is_ok() && f.read_exact(&mut h).is_ok() && &h[..20] == b"MICROSOFT*XBOX*MEDIA")?;
    let mut d = vec![0u8; (le32(&h, 24) as usize).min(1 << 20)];
    f.seek(SeekFrom::Start(base + le32(&h, 20) as u64 * 2048)).ok()?; f.read_exact(&mut d).ok()?;
    let mut o = 0usize;
    for _ in 0..64 {
        if o + 14 > d.len() { return None; }
        let (l, r, n) = (u16::from_le_bytes([d[o], d[o + 1]]), u16::from_le_bytes([d[o + 2], d[o + 3]]), d[o + 13] as usize);
        if l == 0xFFFF || o + 14 + n > d.len() { return None; }
        let name = String::from_utf8_lossy(&d[o + 14..o + 14 + n]).to_uppercase(); let w = want.to_uppercase();
        if w == name { return Some((base + le32(&d, o + 4) as u64 * 2048, le32(&d, o + 8))); }
        let next = if w < name { l } else { r }; if next == 0 { return None; } o = next as usize * 4;
    }
    None
}
/// Reads one of these files.
fn from_disc(f: &mut File, want: &str, limit: usize) -> Option<Vec<u8>> { let (at, size) = on_disc(f, want)?; let mut b = vec![0u8; (size as usize).min(limit)]; f.seek(SeekFrom::Start(at)).ok()?; f.read_exact(&mut b).ok()?; Some(b) }
/// Title number from the game's program header.
fn title_id(f: &mut File) -> Option<u32> {
    let x = from_disc(f, "default.xex", 1 << 18)?; if x.len() < 0x18 || &x[..4] != b"XEX2" { return None; } // Halo 4 has a header of 28 KB
    (0..(be32(&x, 0x14) as usize).min(200)).map(|i| 0x18 + i * 8).filter(|o| o + 8 <= x.len()).find(|o| be32(&x, *o) == 0x40006).and_then(|o| { let e = be32(&x, o + 4) as usize; (e + 16 <= x.len()).then(|| be32(&x, e + 12)) })
}
/// Reads a file out of the small signed package that holds the official dashboard artwork.
fn from_package(b: &[u8], want: &str) -> Option<Vec<u8>> {
    if b.len() < 0x400 { return None; }
    let base = (be32(b, 0x340) as usize + 0xFFF) & !0xFFF; let v = &b[0x379..]; let shift = if v[2] & 1 == 1 { 0 } else { 1 };
    let tables = u16::from_le_bytes([v[3], v[4]]) as usize; let first = v[5] as usize | (v[6] as usize) << 8 | (v[7] as usize) << 16;
    let off = |n: usize| { let mut x = n + ((n / 170 + 1) << shift); if n >= 170 { x += (n / 28900 + 1) << shift; } base + x * 0x1000 };
    let next = |n: usize| { let o = off(n / 170 * 170) - (0x1000 << shift) + (n % 170) * 24 + 21; b.get(o..o + 3).map(|e| (e[0] as usize) << 16 | (e[1] as usize) << 8 | e[2] as usize) };
    for t in 0..tables { for i in 0..64 {
        let o = off(first + t) + i * 64; let e = b.get(o..o + 64)?; if e[0] == 0 { continue; }
        if &e[..(e[0x28] & 0x3F) as usize] != want.as_bytes() { continue; }
        let mut n = e[0x2F] as usize | (e[0x30] as usize) << 8 | (e[0x31] as usize) << 16; let size = be32(e, 0x34) as usize; let mut d = Vec::with_capacity(size + 0x1000);
        while d.len() < size { let o = off(n); d.extend_from_slice(b.get(o..o + 0x1000)?); n = if e[0x28] & 0x40 != 0 { n + 1 } else { next(n)? }; }
        d.truncate(size); return Some(d);
    } }
    None
}
pub fn jpeg(b: &[u8]) -> Option<Image> {
    use zune_jpeg::{zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}, JpegDecoder};
    let mut d = JpegDecoder::new_with_options(ZCursor::new(b), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA)); let px = d.decode().ok()?; let i = d.info()?;
    Some(Image { w: i.width as u32, h: i.height as u32, px })
}
/// (cover, background) from the disc.
pub fn artwork(iso: &Path) -> (Option<Image>, Option<Image>) {
    let p = File::open(iso).ok().and_then(|mut f| from_disc(&mut f, "nxeart", 16 << 20)).unwrap_or_default();
    if p.is_empty() { return (crate::xbox::picture(iso).map(|i| crate::xbox::cover(&i)), None); }
    (from_package(&p, "nxeslot.jpg").and_then(|b| jpeg(&b)), from_package(&p, "nxebg.jpg").and_then(|b| jpeg(&b)))
}

struct Gpd { name: Option<String>, list: Vec<Achievement>, titles: Vec<(u32, u64)> }
fn gpd(p: &Path) -> Option<Gpd> {
    let d = fs::read(p).ok()?; if d.len() < 24 || &d[..4] != b"XDBF" { return None; }
    let (room, n, free) = (be32(&d, 8) as usize, be32(&d, 12) as usize, be32(&d, 16) as usize); let base = 24 + room * 18 + free * 8;
    let mut g = Gpd { name: None, list: vec![], titles: vec![] }; let (mut want, mut badges) = (vec![], std::collections::HashMap::new());
    for i in 0..n {
        let e = d.get(24 + i * 18..42 + i * 18)?; let (ns, id, off, len) = (u16::from_be_bytes([e[0], e[1]]), be64(e, 2), be32(e, 10) as usize, be32(e, 14) as usize);
        let Some(b) = d.get(base + off..base + off + len) else { continue };
        match ns {
            1 if id < 1 << 32 && len > 28 => {
                let s = utf16(&b[28..]); let mut s = s.split('\0'); let (name, done_text, todo) = (s.next().unwrap_or(""), s.next().unwrap_or(""), s.next().unwrap_or(""));
                let fl = be32(b, 16); let done = fl & 0x20000 != 0; want.push(be32(b, 8) as u64); let shown = done || fl & 8 != 0;
                g.list.push(Achievement { id: id as u32, name: if shown { name.into() } else { "Secret achievement".into() }, text: if done { done_text.into() } else if shown { todo.into() } else { "Keep playing to find out".into() },
                    score: be32(b, 12), done, when: filetime(be64(b, 20)), badge: vec![], day: false });
            }
            2 if b.starts_with(b"\x89PNG") => { badges.insert(id, b); }
            4 if len >= 40 => g.titles.push((be32(b, 0), filetime(be64(b, 32)))),
            5 if id == 0x8000 => g.name = Some(utf16(b).trim_matches('\0').to_string()),
            _ => {}
        }
    }
    for (a, w) in g.list.iter_mut().zip(want) { if a.done { a.badge = badges.get(&w).map(|b| b.to_vec()).unwrap_or_default(); } }
    Some(g)
}
fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
fn clean(s: &str) -> String { s.chars().filter(|c| !"®™©".contains(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") }

fn hmac(key: &[u8; 16], data: &[u8]) -> [u8; 20] {
    let pad = |x: u8| { let mut k = [x; 64]; for i in 0..16 { k[i] ^= key[i]; } k };
    let inner = Sha1::new().chain_update(pad(0x36)).chain_update(data).finalize(); Sha1::new().chain_update(pad(0x5C)).chain_update(inner).finalize().into()
}
const KEY: [u8; 16] = [0xE1, 0xBC, 0x15, 0x9C, 0x73, 0xB1, 0xEA, 0xE9, 0xAB, 0x31, 0x70, 0xF3, 0xAD, 0x47, 0xEB, 0xF3];
fn rc4(hash: &[u8], b: &[u8]) -> Vec<u8> {
    let k = hmac(&KEY, hash); let mut s: Vec<u8> = (0..=255).collect(); let mut j = 0usize;
    for i in 0..256 { j = (j + s[i] as usize + k[i % 16] as usize) & 255; s.swap(i, j); }
    let (mut i, mut j) = (0usize, 0usize);
    b.iter().map(|c| { i = (i + 1) & 255; j = (j + s[i] as usize) & 255; s.swap(i, j); c ^ s[(s[i] as usize + s[j] as usize) & 255] }).collect()
}
/// Opens the profile's account file. The first 16 bytes are a checksum of the rest.
pub fn account(b: &[u8]) -> Option<Vec<u8>> { if b.len() < 0x50 { return None; } let d = rc4(&b[..16], &b[16..]); (hmac(&KEY, &d)[..16] == b[..16]).then_some(d) }
pub fn seal(d: &[u8]) -> Vec<u8> { let h = hmac(&KEY, d); let mut v = h[..16].to_vec(); v.extend(rc4(&h[..16], d)); v }
/// 8 random bytes, two flags of 4 bytes, then the name.
pub fn gamertag(b: &[u8]) -> Option<String> {
    let d = account(b)?; let t = utf16(d.get(16..16 + 32)?); let t = t.split('\0').next()?.to_string(); (!t.is_empty() && t.chars().all(|c| c.is_ascii_graphic() || c == ' ')).then_some(t)
}
pub fn size_of(p: &Path) -> (u64, u64) {
    let Ok(m) = fs::metadata(p) else { return (0, 0) }; let t = m.modified().map(unix).unwrap_or(0); if m.is_file() { return (m.len(), t); }
    fs::read_dir(p).into_iter().flatten().flatten().map(|e| size_of(&e.path())).fold((0, 0), |a, b| (a.0 + b.0, a.1.max(b.1)))
}
pub fn dirs(p: &Path) -> Vec<PathBuf> { fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() }

pub fn is_iso(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso")) }
/// True for a disc image that one of the engines can start.
pub fn is_game(p: &Path) -> bool { File::open(p).ok().is_some_and(|mut f| title_id(&mut f).is_some() || crate::xbox::about(&mut f).is_some()) }
pub fn iso_list(folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = folders.iter().flat_map(|f| if is_iso(f) { vec![f.clone()] } else { fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).collect() }).filter(|p| is_iso(p) && p.is_file()).collect();
    v.sort(); v.dedup(); v
}
pub fn scan(folders: &[PathBuf], data: &Path, settings: &Path) -> Library {
    let mut lib = scan_disk(folders, data, settings.parent().unwrap_or(settings)); lib.xbox = fs::read_to_string(settings.with_file_name("xbox.json")).ok().and_then(|s| serde_json::from_str(&s).map_err(|e| eprintln!("xbox.json: {e}")).ok()).unwrap_or_default();
    for e in lib.xbox.games.iter_mut().flat_map(|g| &mut g.earned) { if !e.badge.is_empty() && !e.badge.contains(['/', '\\']) { e.png = fs::read(settings.with_file_name("Xbox badges").join(&e.badge)).unwrap_or_default(); } }
    for g in &mut lib.games { let id = format!("{:08X}", g.id); let Some(x) = lib.xbox.games.iter().find(|x| x.id.eq_ignore_ascii_case(&id)) else { continue };
        for e in &x.earned { if let Some(a) = g.achievements.iter_mut().find(|a| plain(&a.name) == plain(&e.name)) { if !a.done { a.done = true; a.when = e.when; a.day = true; } if a.badge.is_empty() { a.badge = e.png.clone(); } } }
        let l = std::mem::take(&mut g.achievements); g.list_from(l); g.online = Some(x.clone()); }
    lib
}
fn scan_disk(folders: &[PathBuf], data: &Path, home: &Path) -> Library {
    crate::xemu::sync(home); let content = data.join("content"); let mut lib = Library::default(); let mut titles = vec![]; let mut data: Option<PathBuf> = None;
    let profile = dirs(&content).into_iter().find(|p| p.join("FFFE07D1").is_dir());
    if let Some(p) = &profile {
        let id = p.file_name().unwrap().to_owned(); let d = p.join("FFFE07D1/00010000").join(id);
        lib.gamertag = fs::read(d.join("Account")).ok().and_then(|b| gamertag(&b)).unwrap_or_else(|| "Player".into());
        if let Some(g) = gpd(&d.join("FFFE07D1.gpd")) { titles = g.titles; } lib.profile = d.clone(); data = Some(d);
    }
    for iso in iso_list(folders) {
        let Ok(mut f) = File::open(&iso) else { continue }; let mut g = Game { name: iso.file_stem().unwrap_or_default().to_string_lossy().into(), size: f.metadata().map(|m| m.len()).unwrap_or(0), ..Default::default() };
        if let Some(n) = g.name.to_lowercase().strip_suffix(".xiso").map(str::len) { g.name.truncate(n); }
        let Some(id) = title_id(&mut f) else { // not for the 360
            let Some(x) = crate::xbox::about(&mut f) else { continue }; let n = clean(&x.name).replace("Half - Life", "Half-Life"); if !n.is_empty() { g.name = n; } /* the disc says it with spaces */ g.old = true; g.id = x.id; g.iso = iso; g.saves = crate::xbox::saves(home, x.id); g.saves.sort_by_key(|s| std::cmp::Reverse(s.when)); lib.games.push(g); continue;
        }; g.id = id; g.iso = iso;
        if let Some(x) = data.as_ref().and_then(|d| gpd(&d.join(format!("{id:08X}.gpd")))) { if let Some(n) = x.name.map(|n| clean(&n)).filter(|n| !n.is_empty() && !g.name.starts_with(&format!("{n} - "))) { g.name = n; } g.list_from(x.list); }
        if let Some(p) = &profile {
            for s in dirs(&p.join(format!("{id:08X}/00000001"))) { let (size, when) = size_of(&s); g.saves.push(Save { name: s.file_name().unwrap().to_string_lossy().into(), path: s, size, when }); }
        }
        g.saves.sort_by_key(|s| std::cmp::Reverse(s.when));
        g.played = titles.iter().filter(|t| t.0 == id).map(|t| t.1).max().unwrap_or(0);
        lib.games.push(g);
    }
    let ids: Vec<u32> = lib.games.iter().map(|g| g.id).collect();
    for g in &mut lib.games { g.shared = ids.iter().filter(|i| **i == g.id).count() > 1; if g.shared { let s = g.file(); let s = s.trim_end_matches(".iso").trim_end_matches(".ISO"); g.name = s.split(" [").next().unwrap_or(s).to_string(); } g.disc_name = g.name.clone(); }
    lib.games.sort_by_key(|g| (std::cmp::Reverse(g.played), g.name.clone()));
    lib
}
impl Game {
    pub fn file(&self) -> String { self.iso.file_name().unwrap_or_default().to_string_lossy().into() }
    /// (gamerscore, highest gamerscore, earned, all): from the emulator or the Xbox profile, whichever has more.
    pub fn points(&self) -> (u32, u32, usize, usize) {
        let mark = self.achievements.iter().filter(|a| a.done); let (s, n) = (mark.clone().map(|a| a.score).sum::<u32>(), mark.count()); let max = self.achievements.iter().map(|a| a.score).sum::<u32>(); let x = self.online.clone().unwrap_or_default();
        (s.max(x.score), max.max(x.max), n.max(x.unlocked), self.achievements.len().max(x.all).max(x.unlocked))
    }
    /// True when the Xbox profile has more achievements than can be named.
    pub fn nameless(&self) -> bool { self.points().2 > self.achievements.iter().filter(|a| a.done).count() }
    /// Where its play time is kept.
    pub fn time_key(&self) -> String { if self.shared { self.file() } else { format!("{:08X}", self.id) } }
    fn list_from(&mut self, mut l: Vec<Achievement>) { l.sort_by_key(|a| (!a.done, std::cmp::Reverse(a.when))); self.achievements = l; }
}
