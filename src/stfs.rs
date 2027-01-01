//! Reads the packages a 360 makes for saves and downloads. Every block is checked against the checksums inside.
use sha1::{Digest, Sha1};
use std::{fs::File, io::Read, path::Path};

fn be32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) }
fn words(b: &[u8]) -> String { char::decode_utf16(b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|c| *c != 0)).map(|c| c.unwrap_or(' ')).filter(|c| !c.is_control()).collect::<String>().trim().to_string() }

/// What the header says.
#[derive(Clone, Default, Debug)]
pub struct Head { pub title: u32, pub kind: u32, /** the name of this save or download */ pub name: String, pub game: String }
fn head_of(b: &[u8]) -> Option<Head> {
    if b.len() < 0x1800 || ![&b"CON "[..], b"LIVE", b"PIRS"].contains(&&b[..4]) { return None; }
    Some(Head { title: be32(b, 0x360), kind: be32(b, 0x344), name: words(&b[0x411..0x511]), game: words(&b[0x1691..0x1791]).replace(['®', '™', '©'], "") })
}
pub fn head(p: &Path) -> Option<Head> { let mut b = vec![]; File::open(p).ok()?.take(0x1800).read_to_end(&mut b).ok()?; head_of(&b) }

const BLOCK: usize = 0x1000; const NONE: usize = 0xFFFFFF;
struct Reader<'a> { b: &'a [u8], base: usize, /** hash tables are stored once or twice */ twice: usize, top: [u8; 20], second: usize, all: usize }
impl Reader<'_> {
    fn block(&self, n: usize) -> Result<&[u8], String> { self.b.get(self.base + n * BLOCK..self.base + (n + 1) * BLOCK).ok_or("the file is cut off".into()) }
    fn table(&self, n: usize, want: &[u8]) -> Result<&[u8], String> { let t = self.block(n)?; if Sha1::digest(t)[..] == *want { Ok(t) } else { Err("a checksum is wrong".into()) } }
    fn place(&self, n: usize) -> usize { n + ((n / 170 + 1) << self.twice) + if n >= 170 { 1 << self.twice } else { 0 } }
    /// The checksum of a block, and the block after it in the same file.
    fn entry(&self, n: usize) -> Result<(&[u8], usize), String> {
        if n >= self.all || n >= 28900 { return Err("a block number is wrong".into()); }
        let first = self.place(n / 170 * 170) - (1 << self.twice);
        let t = if self.all <= 170 { self.table(first + self.second, &self.top)? } else { let up = self.table(170 + (1 << self.twice) + self.second, &self.top)?; let e = &up[n / 170 * 24..n / 170 * 24 + 24]; self.table(first + if self.twice == 1 { (e[20] >> 6 & 1) as usize } else { 0 }, &e[..20])? };
        let e = &t[n % 170 * 24..n % 170 * 24 + 24]; Ok((&e[..20], be32(e, 20) as usize & 0xFFFFFF))
    }
    fn chain(&self, mut n: usize, blocks: usize) -> Result<Vec<u8>, String> {
        let mut v = Vec::with_capacity(blocks * BLOCK);
        for _ in 0..blocks { if n == NONE { return Err("a file inside ends too early".into()); } let (h, next) = self.entry(n)?; let d = self.block(self.place(n))?; if Sha1::digest(d)[..] != *h { return Err("a checksum is wrong".into()); } v.extend_from_slice(d); n = next; } Ok(v)
    }
}
/// All files inside, with their folders.
pub fn files(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    head_of(b).ok_or("this is not a file from a 360")?; if be32(b, 0x3A9) != 0 { return Err("this kind of file can't be unpacked".into()); }
    let v = &b[0x379..]; let once = v[2] & 1 == 1; let all = be32(v, 28) as usize; if all > 28900 { return Err("the save is too big".into()); }
    let r = Reader { b, base: (be32(b, 0x340) as usize + 0xFFF) & !0xFFF, twice: !once as usize, top: v[8..28].try_into().unwrap(), second: if once { 0 } else { (v[2] >> 1 & 1) as usize }, all };
    let list = r.chain(v[5] as usize | (v[6] as usize) << 8 | (v[7] as usize) << 16, u16::from_le_bytes([v[3], v[4]]) as usize)?;
    let (mut names, mut out): (Vec<(String, bool)>, Vec<(String, Vec<u8>)>) = (vec![], vec![]);
    for e in list.chunks_exact(64) {
        if e[0] == 0 { break; } let n: String = e[..(e[0x28] & 0x3F).min(40) as usize].iter().map(|c| *c as char).collect(); let up = i16::from_be_bytes([e[0x32], e[0x33]]);
        if n.is_empty() || n.trim_end_matches(['.', ' ']) != n || n.contains(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c)) { return Err("a file name inside is not allowed".into()); }
        let path = if up < 0 { n } else { match names.get(up as usize) { Some((p, true)) => format!("{p}/{n}"), _ => return Err("a folder inside is missing".into()) } }; let folder = e[0x28] & 0x80 != 0;
        if !folder { let size = be32(e, 0x34) as usize; if size > b.len() { return Err("a file inside has a wrong size".into()); } let mut d = if size == 0 { vec![] } else { r.chain(e[0x2F] as usize | (e[0x30] as usize) << 8 | (e[0x31] as usize) << 16, size.div_ceil(BLOCK))? }; d.truncate(size); out.push((path.clone(), d)); }
        names.push((path, folder));
    }
    if out.is_empty() { return Err("there are no files inside".into()); } Ok(out)
}
/// The emulator keeps this next to an unpacked save, so games see its name and picture. who = the emulator's profile.
pub fn header_for(b: &[u8], who: u64, name: &str) -> Vec<u8> {
    let mut h = b[..0x971A.min(b.len())].to_vec(); h.resize(0x971A, 0); h[4..0x32C].fill(0); h[0x371..0x379].copy_from_slice(&who.to_be_bytes()); h.extend(name.bytes()); h.resize(0xA000, 0); h
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A small package made the way a 360 does it: two copies of every hash table, only one of them valid.
    pub fn package(files: &[(&str, &[u8])], title: u32, second: bool) -> Vec<u8> {
        let mut data: Vec<Vec<u8>> = vec![]; let mut next: Vec<usize> = vec![]; let mut dir = vec![0u8; BLOCK]; data.push(vec![]); next.push(NONE);
        for (i, (n, d)) in files.iter().enumerate() {
            let (up, name) = match n.rsplit_once('/') { Some((f, n)) => (files.iter().position(|x| x.0 == f).unwrap() as i16, n), None => (-1, *n) }; let folder = d.is_empty(); let e = &mut dir[i * 64..i * 64 + 64];
            e[..name.len()].copy_from_slice(name.as_bytes()); e[0x28] = name.len() as u8 | if folder { 0x80 } else { 0 }; e[0x32..0x34].copy_from_slice(&up.to_be_bytes()); e[0x34..0x38].copy_from_slice(&(d.len() as u32).to_be_bytes()); e[0x2F..0x32].copy_from_slice(&(data.len() as u32).to_le_bytes()[..3]);
            let c = d.chunks(BLOCK).count(); for (k, p) in d.chunks(BLOCK).enumerate() { let mut p = p.to_vec(); p.resize(BLOCK, 0); data.push(p); next.push(if k + 1 == c { NONE } else { data.len() }); }
        }
        data[0] = dir; let all = data.len(); let s = second as usize; let at = |n: usize| n + (n / 170 + 1) * 2 + if n >= 170 { 2 } else { 0 }; let mut b = vec![0u8; 0xA000 + (at(all - 1) + 1) * BLOCK]; let sha = |d: &[u8]| -> Vec<u8> { Sha1::digest(d).to_vec() };
        let mut tops = vec![]; for (g, c) in data.chunks(170).enumerate() { let mut t = vec![0u8; BLOCK]; for (i, d) in c.iter().enumerate() { let o = 0xA000 + at(g * 170 + i) * BLOCK; b[o..o + BLOCK].copy_from_slice(d); t[i * 24..i * 24 + 20].copy_from_slice(&sha(d)); t[i * 24 + 20..i * 24 + 24].copy_from_slice(&(0x80000000 | next[g * 170 + i] as u32).to_be_bytes()); }
            let o = 0xA000 + (at(g * 170) - 2 + s) * BLOCK; b[o..o + BLOCK].copy_from_slice(&t); tops.push(sha(&t)); }
        let top = if all <= 170 { tops[0].clone() } else { let mut t = vec![0u8; BLOCK]; for (i, h) in tops.iter().enumerate() { t[i * 24..i * 24 + 20].copy_from_slice(h); t[i * 24 + 20] = 0x80 | (s as u8) << 6; } let o = 0xA000 + (172 + s) * BLOCK; b[o..o + BLOCK].copy_from_slice(&t); sha(&t) };
        b[..4].copy_from_slice(b"CON "); b[0x340..0x344].copy_from_slice(&0x971Au32.to_be_bytes()); b[0x344..0x348].copy_from_slice(&1u32.to_be_bytes()); b[0x360..0x364].copy_from_slice(&title.to_be_bytes());
        b[0x379] = 0x24; b[0x37B] = (s as u8) << 1; b[0x37C] = 1; b[0x381..0x395].copy_from_slice(&top); b[0x395..0x399].copy_from_slice(&(all as u32).to_be_bytes());
        for (o, t) in [(0x411, "A test save"), (0x1691, "Test Game")] { for (i, c) in t.encode_utf16().enumerate() { b[o + i * 2..o + i * 2 + 2].copy_from_slice(&c.to_be_bytes()); } } b
    }
    #[test] fn small_and_big() { let big: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7 >> 5) as u8).collect();
        for second in [false, true] { for big in [&big[..5000], &big[..]] { let b = package(&[("one.bin", b"hello"), ("sub", b""), ("sub/two.bin", big)], 0x4156_0817, second); let f = files(&b).unwrap(); assert_eq!(f.len(), 2); assert_eq!(f[0], ("one.bin".into(), b"hello".to_vec())); assert!(f[1].0 == "sub/two.bin" && f[1].1 == big); let h = head_of(&b).unwrap(); assert_eq!((h.name.as_str(), h.game.as_str(), h.title), ("A test save", "Test Game", 0x4156_0817)); } } }
    #[test] fn damaged() { let b = package(&[("one.bin", &[7; 9000])], 1, false); for at in [0xA000 + 30, 0xA000 + 2 * BLOCK + 5, 0xA000 + 4 * BLOCK + 100] { let mut c = b.clone(); c[at] ^= 1; assert!(files(&c).is_err(), "{at:x}"); } assert!(files(&b[..b.len() - 5000]).is_err()); assert!(files(b"CON ").is_err()); }
    #[test] fn bad_names() { for n in ["..", "a:b", "x\\y"] { assert!(files(&package(&[(n, b"1")], 1, false)).is_err()); } }
}
