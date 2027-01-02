//! The real boxes of the games, as scans from XboxUnity or from Microsoft's own server. They are normal files next to Crossbar: "Box art\\<game file> [number].jpg".
//! Only the title number of a game is sent. A cover that the user chose comes first, see pics.rs.
use crate::{gfx::Image, pics, profile, update};
use std::{fs, io::{Error, Read, Result}, path::{Path, PathBuf}, sync::Mutex, time::Duration};

const LIST: &str = "https://xboxunity.net/Resources/Lib/CoverInfo.php?titleid="; const FRONT: &str = "https://assets.xboxunity.net/api/boxartfront/"; const LIMIT: u64 = 4 << 20;
/// Microsoft's picture has no number. NONE = there is no box for this game, asked again after a week.
const MICROSOFT: &str = "Microsoft"; const NONE: &str = "none";
/// Checked by hand: title number, a word in the name, number of the scan. Discs that share a title number need it, and some games have nicer ones than the best rated.
const PICKS: [(u32, &str, u32); 7] = [(0x45410091, "", 20824), (0x545407F2, "episodes", 212), (0x545407F2, "complete", 4064), (0x545407F2, "", 4333), (0x415608CB, "", 18934), (0x545408B8, "", 9562), (0x4D530064, "", 609)];
/// One at a time, so nothing is asked twice and the server has little work.
static ONE: Mutex<()> = Mutex::new(());

#[derive(Clone)]
pub struct Want { pub iso: PathBuf, pub id: u32, pub old: bool, pub name: String }

fn start(iso: &Path) -> String { format!("{} [", iso.file_stem().unwrap_or_default().to_string_lossy()) }
/// The file of a game and its number.
fn file(home: &Path, iso: &Path) -> Option<(PathBuf, String)> { let s = start(iso); fs::read_dir(home.join("Box art")).ok()?.flatten().map(|e| e.path()).find_map(|p| { let n = p.file_name()?.to_str()?.strip_prefix(&s)?.strip_suffix("].jpg")?.to_string(); (!n.contains('[')).then_some((p, n)) }) }
/// The box that is already here.
pub fn load(home: &Path, iso: &Path) -> Option<Image> { if pics::own(home, iso, false).is_some() { return None; } let (p, n) = file(home, iso)?; if n == NONE { return None; } front(&fs::read(p).ok()?) }
/// Only something in the shape of a box.
fn front(b: &[u8]) -> Option<Image> { profile::decode(b).filter(|i| i.h >= 200 && (0.6..0.86).contains(&(i.w as f32 / i.h as f32))) }
fn keep(home: &Path, iso: &Path, n: &str, b: &[u8]) -> Result<()> { let d = home.join("Box art"); fs::create_dir_all(&d)?; let t = d.join("new.tmp"); fs::write(&t, b)?; while let Some((p, _)) = file(home, iso) { fs::remove_file(p)?; } fs::rename(&t, d.join(format!("{}{n}].jpg", start(iso)))) }
/// Scans that are marked as the official box: first the well rated ones. (number, rating)
fn official(b: &[u8]) -> Result<Vec<(u32, f32)>> {
    let v: serde_json::Value = serde_json::from_slice(b).map_err(Error::other)?; let text = |x: &serde_json::Value| x.as_str().map_or_else(|| x.to_string(), str::to_string);
    let mut l: Vec<(u32, f32)> = v["Covers"].as_array().into_iter().flatten().filter(|x| text(&x["Official"]) == "1").filter_map(|x| Some((text(&x["CoverID"]).parse().ok()?, text(&x["Rating"]).parse().unwrap_or(-1.)))).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0))); Ok(l)
}
fn pick(w: &Want) -> Option<u32> { let n = format!("{} {}", w.name, w.iso.display()).to_lowercase(); PICKS.iter().find(|p| p.0 == w.id && n.contains(p.1)).map(|p| p.2) }
/// The server says "later" if it is asked too often.
fn get(u: &str) -> Result<Vec<u8>> { let mut n = 0; loop { match update::get(u, LIMIT) { Err(e) if n < 3 && !e.to_string().contains("404") => { n += 1; std::thread::sleep(Duration::from_millis(1500 * n)); let _ = e; } r => return r } } }
fn scan(n: u32) -> Result<(String, Vec<u8>)> { let b = get(&format!("{FRONT}{n}"))?; if front(&b).is_none() { return Err(Error::other("not a picture of a box")); } Ok((n.to_string(), b)) }
/// This server has no encryption. It only ever gives one small picture. None = it does not know the game.
fn microsoft(id: u32) -> Result<Option<(String, Vec<u8>)>> {
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).max_redirects(0).user_agent(concat!("Crossbar/", env!("CARGO_PKG_VERSION"))).build().into();
    match a.get(format!("http://download.xbox.com/content/images/66acd000-77fe-1000-9115-d802{id:08x}/1033/boxartlg.jpg")).call() { Ok(r) => { let mut b = vec![]; r.into_body().into_with_config().limit(LIMIT).reader().read_to_end(&mut b)?; Ok(front(&b).map(|_| (MICROSOFT.into(), b))) } Err(ureq::Error::StatusCode(404)) => Ok(None), Err(e) => Err(Error::other(e)) }
}
fn find(w: &Want) -> Result<Option<(String, Vec<u8>)>> {
    if let Some(r) = pick(w).and_then(|n| scan(n).ok()) { return Ok(Some(r)); }
    let l = get(&format!("{LIST}{:08X}", w.id)).and_then(|b| official(&b)); if let Ok(l) = &l { for n in l.iter().filter(|x| x.1 >= 4.).take(2) { if let Ok(r) = scan(n.0) { return Ok(Some(r)); } } }
    if !w.old { if let Some(r) = microsoft(w.id)? { return Ok(Some(r)); } } // without a good rating, Microsoft's own picture is safer
    for n in l?.iter().take(2) { if let Ok(r) = scan(n.0) { return Ok(Some(r)); } } Ok(None)
}
/// Gets the box of a game that has none yet.
pub fn fetch(home: &Path, w: &Want) -> Result<Option<Image>> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); if w.id == 0 || pics::own(home, &w.iso, false).is_some() { return Ok(None); }
    if let Some((p, n)) = file(home, &w.iso) { if n != NONE { return Ok(load(home, &w.iso)); } if fs::metadata(p)?.modified()?.elapsed().is_ok_and(|t| t.as_secs() < 7 * 86400) { return Ok(None); } }
    let r = find(w)?; std::thread::sleep(Duration::from_millis(250)); match r { Some((n, b)) => { keep(home, &w.iso, &n, &b)?; Ok(front(&b)) } None => { keep(home, &w.iso, NONE, &[])?; Ok(None) } }
}
/// The next official one. Gives the picture and "2 of 5".
pub fn next(home: &Path, w: &Want) -> Result<(Image, String)> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let mut l: Vec<String> = official(&get(&format!("{LIST}{:08X}", w.id))?)?.iter().map(|x| x.0.to_string()).collect(); if !w.old { l.push(MICROSOFT.into()); }
    let now = file(home, &w.iso).and_then(|f| l.iter().position(|x| *x == f.1)); let all = l.len();
    for k in 1..=all { let i = match now { Some(n) => (n + k) % all, None => k - 1 }; if Some(i) == now { break; } let r = if l[i] == MICROSOFT { microsoft(w.id)? } else { scan(l[i].parse().unwrap_or(0)).ok() }; if let Some((n, b)) = r { keep(home, &w.iso, &n, &b)?; return Ok((front(&b).ok_or_else(|| Error::other("not a picture"))?, format!("{} of {all}", i + 1))); } }
    Err(Error::other("there is no other box for this game"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn boxes() {
        let l = official(br#"{"Covers":[{"CoverID":"9","Official":"0","Rating":"5"},{"CoverID":"7","Official":"1","Rating":null},{"CoverID":"3","Official":"1","Rating":"4"},{"CoverID":"2","Official":"1","Rating":"5"}]}"#).unwrap(); assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), [2, 3, 7]); assert!(official(b"<html>").is_err());
        let w = |id, n: &str| Want { iso: format!("X:/{n}.iso").into(), id, old: false, name: n.into() }; assert_eq!(pick(&w(0x545407F2, "GTA IV - Episodes from Liberty City")), Some(212)); assert_eq!(pick(&w(0x545407F2, "GTA IV")), Some(4333)); assert_eq!(pick(&w(0x545407F2, "GTA IV Complete Edition")), Some(4064)); assert_eq!(pick(&w(1, "x")), None);
        let h = std::env::temp_dir().join(format!("crossbar-boxes-{}", std::process::id())); let _ = fs::remove_dir_all(&h); let i = Image { w: 220, h: 300, px: vec![200; 220 * 300 * 4] }; let b = profile::png(&i); let (a, c) = (Path::new("X:/Halo.iso"), Path::new("X:/Halo [2].iso"));
        keep(&h, a, "5", &b).unwrap(); keep(&h, c, "6", &b).unwrap(); assert_eq!(file(&h, a).unwrap().1, "5"); assert_eq!(file(&h, c).unwrap().1, "6"); keep(&h, a, "8", &b).unwrap(); assert_eq!(file(&h, a).unwrap().1, "8"); assert!(load(&h, a).is_some()); keep(&h, a, NONE, &[]).unwrap(); assert!(load(&h, a).is_none() && load(&h, c).is_some());
        assert!(fetch(&h, &Want { iso: a.into(), id: 5, old: false, name: String::new() }).unwrap().is_none()); let wide = Image { w: 420, h: 320, px: vec![9; 420 * 320 * 4] }; assert!(front(&profile::png(&wide)).is_none()); let _ = fs::remove_dir_all(&h);
    }
    #[test] #[ignore] fn real_boxes() { let h = std::env::temp_dir().join("crossbar-real-boxes"); let _ = fs::remove_dir_all(&h); for (id, old, n) in [(0x545407F2, false, "GTA IV - Episodes from Liberty City"), (0x5454000E, true, "Grand Theft Auto III"), (0x4D5307E6, false, "Halo 3"), (0x11111111, false, "Nothing")] { let w = Want { iso: format!("X:/{n}.iso").into(), id, old, name: n.into() }; let r = fetch(&h, &w).unwrap(); println!("{n}: {:?} {:?}", r.map(|i| (i.w, i.h)), file(&h, &w.iso).map(|f| f.1)); } let w = Want { iso: "X:/Halo 3.iso".into(), id: 0x4D5307E6, old: false, name: "Halo 3".into() }; println!("next: {}", next(&h, &w).unwrap().1); }
}
