//! Pictures taken in games, and covers the user chose. Everything is a normal file next to Crossbar:
//! "Game pictures\\<game file>\\<day and time>.png", "Covers\\<game file>.png" and "Covers\\<game file> background.png" (or .jpg).
use crate::{gfx::Image, library, menu, profile};
use std::{fs, io::{Error, Result}, path::{Path, PathBuf}};

fn stem(iso: &Path) -> String { iso.file_stem().unwrap_or_default().to_string_lossy().into() }
fn is_picture(p: &Path) -> bool { p.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x))) }
pub fn folder(home: &Path, iso: &Path) -> PathBuf { home.join("Game pictures").join(stem(iso)) }
/// The pictures of a game, the newest first, with their time.
pub fn list(home: &Path, iso: &Path) -> Vec<(PathBuf, u64)> {
    let mut v: Vec<_> = fs::read_dir(folder(home, iso)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_picture(p)).map(|p| { let t = library::size_of(&p).1; (p, t) }).collect(); v.sort_by(|a, b| (b.1, &b.0).cmp(&(a.1, &a.0))); v
}
/// Saves a picture under a name that is not used yet.
pub fn save(home: &Path, iso: &Path, i: &Image) -> Result<PathBuf> {
    let d = folder(home, iso); fs::create_dir_all(&d)?; let t = menu::stamp(); let p = (1..1000).map(|n| d.join(if n == 1 { format!("{t}.png") } else { format!("{t} {n}.png") })).find(|p| !p.exists()).ok_or_else(|| Error::other("too many pictures"))?;
    fs::write(&p, profile::png(i))?; Ok(p)
}
/// The user's own file for a cover or a background.
pub fn own(home: &Path, iso: &Path, back: bool) -> Option<PathBuf> { let s = stem(iso) + if back { " background" } else { "" }; ["png", "jpg", "jpeg"].iter().map(|e| home.join("Covers").join(format!("{s}.{e}"))).find(|p| p.is_file()) }
/// (cover, background): the user's own ones, otherwise those of the disc.
pub fn artwork(home: &Path, iso: &Path) -> (Option<Image>, Option<Image>) {
    let mine = |b| own(home, iso, b).and_then(|p| profile::load(&p)); let (c, b) = (mine(false).map(|i| cover(&i)), mine(true)); if c.is_some() && b.is_some() { return (c, b); } let d = library::artwork(iso); (c.or(d.0), b.or(d.1))
}
/// The middle of a picture in the shape of a 360 cover.
fn cover(i: &Image) -> Image { let w = i.w.min(840); profile::fill(i, w, w * 320 / 420) }
/// Uses a picture for a game.
pub fn choose(home: &Path, iso: &Path, from: &Path, back: bool) -> Result<()> {
    let i = profile::load(from).ok_or_else(|| Error::other("the picture could not be read"))?; let b = if back { fs::read(from)? } else { profile::png(&cover(&i)) };
    reset(home, iso, Some(back))?; let d = home.join("Covers"); fs::create_dir_all(&d)?; let e = if back { from.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase() } else { "png".into() }; fs::write(d.join(format!("{}{}.{e}", stem(iso), if back { " background" } else { "" })), b)
}
/// Back to the artwork of the disc. The user's own files are kept in "Covers\\Old", because they may be the only copy.
pub fn reset(home: &Path, iso: &Path, only: Option<bool>) -> Result<()> {
    for back in [false, true] { if only.is_some_and(|o| o != back) { continue; } while let Some(p) = own(home, iso, back) { let d = home.join("Covers").join("Old"); fs::create_dir_all(&d)?; fs::rename(&p, d.join(format!("{} {}", menu::stamp(), p.file_name().unwrap_or_default().to_string_lossy())))?; } } Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pictures_and_covers() {
        let h = std::env::temp_dir().join(format!("crossbar-pics-{}", std::process::id())); let _ = fs::remove_dir_all(&h); let iso = Path::new("X:/g/My Game.v1.iso"); let i = Image { w: 64, h: 36, px: (0..64 * 36).flat_map(|n| [n as u8, 9, 200, 255]).collect() };
        assert!(list(&h, iso).is_empty()); let a = save(&h, iso, &i).unwrap(); let b = save(&h, iso, &i).unwrap(); assert!(a != b && list(&h, iso).len() == 2 && a.starts_with(h.join("Game pictures/My Game.v1")));
        assert!(own(&h, iso, false).is_none()); choose(&h, iso, &a, false).unwrap(); choose(&h, iso, &a, true).unwrap(); let (c, k) = artwork(&h, iso); let (c, k) = (c.unwrap(), k.unwrap()); assert_eq!((c.w, c.h, k.w, k.h), (64, 48, 64, 36)); assert_eq!(k.px, i.px);
        reset(&h, iso, None).unwrap(); assert!(own(&h, iso, false).is_none() && own(&h, iso, true).is_none() && fs::read_dir(h.join("Covers/Old")).unwrap().count() == 2); fs::remove_dir_all(&h).unwrap();
    }
}
