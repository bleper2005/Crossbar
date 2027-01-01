//! Changes the Xbox 360 profile: name and picture. Copies the old files first and checks the result.
use crate::{gfx::Image, library};
use std::{fs, io::{Error, Result}, path::{Path, PathBuf}};

/// What the 360 allows: up to 15 letters, numbers and spaces, starting with a letter.
pub fn good_name(s: &str) -> std::result::Result<String, &'static str> {
    let s = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if s.is_empty() { Err("Please type a name") } else if s.len() > 15 { Err("A name can have 15 characters at most") } else if !s.starts_with(|c: char| c.is_ascii_alphabetic()) { Err("A name must start with a letter") }
    else if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') { Err("Only letters, numbers and spaces work") } else { Ok(s) }
}
fn keep(dir: &Path, backups: &Path, names: &[&str]) -> Result<()> {
    let t = library::unix(std::time::SystemTime::now()); let to = backups.join("Profile backups").join(t.to_string()); fs::create_dir_all(&to)?;
    for n in names { if dir.join(n).exists() { fs::copy(dir.join(n), to.join(n))?; if fs::read(dir.join(n))? != fs::read(to.join(n))? { return Err(Error::other("the backup copy is not identical")); } } } Ok(())
}
/// Writes next to the old file and then swaps, so a power cut can't leave half a file.
fn swap(p: &Path, b: &[u8]) -> Result<()> { let t: PathBuf = p.with_extension("new"); fs::write(&t, b)?; if fs::read(&t)? != b { return Err(Error::other("the file was not written correctly")); } fs::rename(&t, p) }

pub fn rename(dir: &Path, backups: &Path, name: &str) -> Result<()> {
    let old = fs::read(dir.join("Account"))?; let mut a = library::account(&old).ok_or_else(|| Error::other("the profile could not be read"))?;
    // decoded: 8 random bytes, two flags of 4 bytes, then 16 letters of 2 bytes
    for i in 0..16 { let c = name.as_bytes().get(i).copied().unwrap_or(0) as u16; a[16 + i * 2..18 + i * 2].copy_from_slice(&c.to_be_bytes()); }
    let new = library::seal(&a);
    let back = library::account(&new).ok_or_else(|| Error::other("self check failed"))?; if back != a || new.len() != old.len() || library::gamertag(&new).as_deref() != Some(name) { return Err(Error::other("self check failed")); }
    keep(dir, backups, &["Account"])?; swap(&dir.join("Account"), &new)
}
pub fn picture(dir: &Path, backups: &Path, im: &Image) -> Result<()> {
    if !dir.is_dir() { return Err(Error::other("no profile")); }
    keep(dir, backups, &["tile_64.png", "tile_32.png"])?; swap(&dir.join("tile_64.png"), &png(&square(im, 64)))?; swap(&dir.join("tile_32.png"), &png(&square(im, 32)))
}
pub fn png(i: &Image) -> Vec<u8> { let mut v = vec![]; { let mut e = png::Encoder::new(&mut v, i.w, i.h); e.set_color(png::ColorType::Rgba); e.write_header().unwrap().write_image_data(&i.px).unwrap(); } v }
/// Middle square of a picture in the wanted size, every source pixel counted.
pub fn square(a: &Image, n: u32) -> Image { fill(a, n, n) }
/// The same for any shape.
pub fn fill(a: &Image, nw: u32, nh: u32) -> Image {
    let k = (a.w as f32 / nw as f32).min(a.h as f32 / nh as f32); let (ox, oy) = ((a.w as f32 - nw as f32 * k) / 2., (a.h as f32 - nh as f32 * k) / 2.); let mut px = Vec::with_capacity((nw * nh * 4) as usize);
    let part = |i: u32, o: f32, max: u32| { let (f, t) = (o + i as f32 * k, o + (i + 1) as f32 * k); (f.floor() as u32..(t.ceil() as u32).min(max)).map(move |p| (p, ((p + 1) as f32).min(t) - (p as f32).max(f))).filter(|p| p.1 > 0.0001).collect::<Vec<_>>() };
    for y in 0..nh { let ys = part(y, oy, a.h); for x in 0..nw { let xs = part(x, ox, a.w); let mut c = [0f32; 4]; let mut w = 0.;
        for (sy, wy) in &ys { for (sx, wx) in &xs { let o = ((sy * a.w + sx) * 4) as usize; for i in 0..4 { c[i] += a.px[o + i] as f32 * wy * wx; } w += wy * wx; } }
        px.extend(c.map(|v| (v / w).round() as u8)); } }
    Image { w: nw, h: nh, px }
}
pub fn load(p: &Path) -> Option<Image> { decode(&fs::read(p).ok()?) }
pub fn decode(b: &[u8]) -> Option<Image> {
    if b.starts_with(&[0xFF, 0xD8]) { return library::jpeg(b); }
    let mut d = png::Decoder::new(std::io::Cursor::new(b)); d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA); let mut r = d.read_info().ok()?; let mut v = vec![0; r.output_buffer_size()?]; let i = r.next_frame(&mut v).ok()?; v.truncate(i.buffer_size());
    let px = match i.color_type { png::ColorType::Rgba => v, png::ColorType::Rgb => v.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(), png::ColorType::GrayscaleAlpha => v.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), png::ColorType::Grayscale => v.iter().flat_map(|c| [*c, *c, *c, 255]).collect(), _ => return None };
    // on black where it is see-through
    let px = px.chunks_exact(4).flat_map(|c| { let a = c[3] as u32; [(c[0] as u32 * a / 255) as u8, (c[1] as u32 * a / 255) as u8, (c[2] as u32 * a / 255) as u8, 255] }).collect(); Some(Image { w: i.width, h: i.height, px })
}
/// Pictures that come with Crossbar: (name, icon, two colours).
pub const OWN: [(&str, &str, &str, &str); 10] = [("Controller", "game", "#3d62d8", "#13206b"), ("Trophy", "gold", "#6a2b86", "#260c3a"), ("Sparkle", "sparkle", "#1f9aa8", "#083c4d"), ("Disc", "disc", "#4b4e5a", "#16171c"), ("Music", "music", "#d8557f", "#5c1337"),
    ("Sun", "sun", "#e8932a", "#7c2f08"), ("Paint", "colour", "#3f9a4c", "#0d3d22"), ("Memory", "saves", "#c23636", "#4a0a10"), ("Player", "user", "#7a8aa8", "#273044"), ("Power", "power", "#2a2c36", "#08080b")];
pub fn own(i: usize) -> Image {
    let (_, icon, a, b) = OWN[i]; let s = crate::icons::svg(icon);
    let s = s.replacen("</defs>", &format!(r##"<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs><rect width="96" height="96" fill="url(#bg)"/><path d="M0 60C30 42 58 80 96 46V96H0z" fill="#fff" fill-opacity=".10"/><g transform="translate(17 17) scale(.645)">"##), 1).replace("</svg>", "</g></svg>");
    crate::text::svg(&s, 256)
}
