//! The virtual hard disk of xemu: a qcow2 file with the file system of the original Xbox (FATX) in it. The saves are on its data partition.
//! Crossbar reads them from there, and puts a save back when a backup or a copy from USB is wanted.
//! Writing is all or nothing: everything is collected first, what it replaces goes into an undo file, and only then it is written and read back.
use std::{collections::BTreeMap, fs::{self, File}, io::{Error, Read, Result, Seek, SeekFrom, Write}, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, time::{Duration, SystemTime}};

const C: u64 = 1 << 16; const WHERE: u64 = 0x00ff_ffff_ffff_fe00; const OWN: u64 = 1 << 63;
fn bad<T>(s: &str) -> Result<T> { Err(Error::other(s.to_string())) }
fn b64(b: &[u8], o: usize) -> u64 { u64::from_be_bytes(b[o..o + 8].try_into().unwrap()) }
fn b32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) }
fn l32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn l16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) }

/// The qcow2 file in pieces of 64 KB. Changed pieces stay in memory until `commit`.
struct Image { f: File, path: PathBuf, len: u64, size: u64, table: u64, tables: u64, counts: u64, new: BTreeMap<u64, Vec<u8>>, seen: BTreeMap<u64, Vec<u8>> }
fn undo_of(p: &Path) -> PathBuf { p.with_extension("undo") }
impl Image {
    fn open(p: &Path, write: bool) -> Result<Self> {
        // xemu keeps the file open while it runs, then this fails
        let mut f = fs::OpenOptions::new().read(true).write(write).share_mode(if write { 0 } else { 1 }).open(p)?;
        if undo_of(p).is_file() { if !write { drop(f); let mut w = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(p)?; take_back(&mut w, &undo_of(p))?; drop(w); return Self::open(p, write); } take_back(&mut f, &undo_of(p))?; }
        let len = f.metadata()?.len(); let mut h = [0u8; 104]; f.read_exact(&mut h)?;
        // only what the empty disk of xemu is made of: no other file behind it, no encryption, no saved states, not left open by a crash in a special mode
        if &h[..4] != b"QFI\xfb" || b32(&h, 4) != 3 || b64(&h, 8) != 0 || b32(&h, 20) != 16 || b32(&h, 32) != 0 || b32(&h, 60) != 0 || b64(&h, 72) != 0 || b32(&h, 96) != 4 { return bad("the virtual hard disk is in a form that Crossbar does not know"); }
        Ok(Self { f, path: p.into(), len: len.div_ceil(C) * C, size: b64(&h, 24), tables: b32(&h, 36) as u64, table: b64(&h, 40), counts: b64(&h, 48), new: BTreeMap::new(), seen: BTreeMap::new() })
    }
    fn piece(&mut self, at: u64) -> Result<&[u8]> {
        if at % C != 0 || at >= self.len { return bad("the virtual hard disk is damaged"); } if self.new.contains_key(&at) { return Ok(&self.new[&at]); }
        if !self.seen.contains_key(&at) { let mut b = vec![0u8; C as usize]; self.f.seek(SeekFrom::Start(at))?; let mut n = 0; while n < b.len() { match self.f.read(&mut b[n..])? { 0 => break, k => n += k } } if self.seen.len() > 400 { self.seen.clear(); } self.seen.insert(at, b); } Ok(&self.seen[&at])
    }
    fn change(&mut self, at: u64) -> Result<&mut Vec<u8>> { if !self.new.contains_key(&at) { let b = self.piece(at)?.to_vec(); self.new.insert(at, b); } Ok(self.new.get_mut(&at).unwrap()) }
    /// Where a place of the disk is in the file.
    fn find(&mut self, at: u64) -> Result<Option<(u64, u64, usize)>> {
        let i = at / C; let (a, b) = (i / 8192, (i % 8192) as usize * 8); if at >= self.size || a >= self.tables { return bad("outside of the virtual hard disk"); } let l1 = self.table + a * 8; let t = b64(self.piece(l1 / C * C)?, (l1 % C) as usize) & WHERE; if t == 0 { return Ok(None); } Ok(Some((b64(self.piece(t)?, b), t, b)))
    }
    fn read(&mut self, mut at: u64, mut out: &mut [u8]) -> Result<()> {
        while !out.is_empty() { let o = (at % C) as usize; let n = out.len().min(C as usize - o); let e = self.find(at)?.map_or(0, |x| x.0); if e >> 62 & 1 != 0 { return bad("the virtual hard disk is compressed"); } let (now, rest) = out.split_at_mut(n); if e & 1 != 0 || e & WHERE == 0 { now.fill(0); } else { now.copy_from_slice(&self.piece(e & WHERE)?[o..o + n]); } out = rest; at += n as u64; } Ok(())
    }
    /// A new piece at the end of the file, counted as used.
    fn grow(&mut self) -> Result<u64> {
        let at = self.len; self.len += C; self.new.insert(at, vec![0; C as usize]); let i = at / C; let (slot, k) = (self.counts + i / 32768 * 8, (i % 32768) as usize * 2); if slot / C != self.counts / C { return bad("the virtual hard disk is full"); }
        let mut t = b64(self.piece(slot / C * C)?, (slot % C) as usize) & WHERE; if t == 0 { t = self.len; self.len += C; self.new.insert(t, vec![0; C as usize]); self.change(slot / C * C)?[(slot % C) as usize..][..8].copy_from_slice(&t.to_be_bytes()); let j = t / C; if j / 32768 != i / 32768 { return bad("the virtual hard disk is full"); } let k = (j % 32768) as usize * 2; self.change(t)?[k..k + 2].copy_from_slice(&1u16.to_be_bytes()); }
        let b = self.change(t)?; if b[k..k + 2] != [0, 0] { return bad("the virtual hard disk is damaged"); } b[k..k + 2].copy_from_slice(&1u16.to_be_bytes()); Ok(at)
    }
    fn write(&mut self, mut at: u64, mut b: &[u8]) -> Result<()> {
        while !b.is_empty() {
            let o = (at % C) as usize; let n = b.len().min(C as usize - o); let (e, t, k) = match self.find(at)? { Some(x) => x, None => { let t = self.grow()?; let l1 = self.table + at / C / 8192 * 8; self.change(l1 / C * C)?[(l1 % C) as usize..][..8].copy_from_slice(&(t | OWN).to_be_bytes()); (0, t, (at / C % 8192) as usize * 8) } };
            if e >> 62 & 1 != 0 { return bad("the virtual hard disk is compressed"); } let mut p = e & WHERE; if p != 0 && e & OWN == 0 { return bad("the virtual hard disk shares parts with another one"); }
            if p == 0 { p = self.grow()?; } else if e & 1 != 0 { self.change(p)?.fill(0); } if p | OWN != e { self.change(t)?[k..k + 8].copy_from_slice(&(p | OWN).to_be_bytes()); }
            self.change(p)?[o..o + n].copy_from_slice(&b[..n]); b = &b[n..]; at += n as u64;
        } Ok(())
    }
    fn commit(&mut self) -> Result<()> {
        if self.new.is_empty() { return Ok(()); } let real = self.f.metadata()?.len(); let undo = undo_of(&self.path); let new = self.path.with_extension("undo.new");
        { let mut u = File::create(&new)?; let mut t = b"CROSSBAR UNDO 1\n".to_vec(); t.extend(real.to_le_bytes()); let old: Vec<u64> = self.new.keys().copied().filter(|a| *a < real).collect(); t.extend((old.len() as u64).to_le_bytes()); u.write_all(&t)?; for a in old { let n = (real - a).min(C) as usize; let mut b = vec![0u8; n]; self.f.seek(SeekFrom::Start(a))?; self.f.read_exact(&mut b)?; u.write_all(&a.to_le_bytes())?; u.write_all(&(n as u64).to_le_bytes())?; u.write_all(&b)?; } u.sync_all()?; }
        fs::rename(&new, &undo)?;
        let r = (|| -> Result<()> { for (a, b) in &self.new { self.f.seek(SeekFrom::Start(*a))?; self.f.write_all(b)?; } self.f.sync_all()?; for (a, b) in &self.new { let mut c = vec![0u8; b.len()]; self.f.seek(SeekFrom::Start(*a))?; self.f.read_exact(&mut c)?; if c != *b { return bad("the virtual hard disk could not be written"); } } Ok(()) })();
        if let Err(e) = r { take_back(&mut self.f, &undo)?; return Err(e); } fs::remove_file(&undo)?; self.seen.clear(); self.new.clear(); Ok(())
    }
}
/// Puts everything back as it was before a write that did not finish.
fn take_back(f: &mut File, undo: &Path) -> Result<()> {
    let u = fs::read(undo)?; if u.len() < 32 || &u[..16] != b"CROSSBAR UNDO 1\n" { return bad("the undo file is damaged"); } let n = |o: usize| u.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).ok_or_else(|| Error::other("the undo file is damaged")); let (real, many) = (n(16)?, n(24)?); let mut o = 32; let mut v = vec![];
    for _ in 0..many { let (a, k) = (n(o)?, n(o + 8)? as usize); v.push((a, u.get(o + 16..o + 16 + k).ok_or_else(|| Error::other("the undo file is damaged"))?)); o += 16 + k; }
    for (a, b) in v { f.seek(SeekFrom::Start(a))?; f.write_all(b)?; } f.set_len(real)?; f.sync_all()?; f.seek(SeekFrom::Start(0))?; fs::remove_file(undo)
}

const PART: u64 = 0xABE8_0000; const PART_SIZE: u64 = 0x1_312D_6000; const END: u32 = 0xFFFF_FFFF;
#[derive(Clone, Debug)]
struct Entry { name: String, folder: bool, first: u32, size: u32, when: SystemTime, /** place of its 64 bytes on the disk */ at: u64 }
pub struct Disk { i: Image, unit: u64, fat: Vec<u32>, dirty: std::collections::BTreeSet<usize>, data: u64, free: usize }
/// Days since 1970 of a date, and back (the usual calendar sums).
fn days(y: i64, m: i64, d: i64) -> i64 { let y = if m <= 2 { y - 1 } else { y }; let e = y.div_euclid(400); let yoe = y - e * 400; let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468 }
fn civil(z: i64) -> (i64, i64, i64) { let z = z + 719468; let e = z.div_euclid(146097); let doe = z - e * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 }; (yoe + e * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1) }
fn time_of(t: u16, d: u16) -> SystemTime { let s = days(2000 + (d >> 9) as i64, (d >> 5 & 15).max(1) as i64, (d & 31).max(1) as i64) * 86400 + (t >> 11) as i64 * 3600 + (t >> 5 & 63) as i64 * 60 + (t & 31) as i64 * 2; SystemTime::UNIX_EPOCH + Duration::from_secs(s.max(0) as u64) }
fn words_of(t: SystemTime) -> [u8; 4] { let s = t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() as i64; let (y, m, d) = civil(s / 86400); let s = s % 86400; let t = ((s / 3600) << 11 | (s / 60 % 60) << 5 | s % 60 / 2) as u16; let d = ((y - 2000).clamp(0, 127) << 9 | m << 5 | d) as u16; let (a, b) = (t.to_le_bytes(), d.to_le_bytes()); [a[0], a[1], b[0], b[1]] }

impl Disk {
    pub fn open(p: &Path, write: bool) -> Result<Self> {
        let mut i = Image::open(p, write)?; let mut h = [0u8; 16]; i.read(PART, &mut h)?; if &h[..4] != b"FATX" { return bad("there is no data partition on the virtual hard disk"); } let unit = l32(&h, 8) as u64 * 512; if ![4096, 8192, 16384, 32768, 65536].contains(&unit) || l32(&h, 12) != 1 { return bad("the data partition is damaged"); }
        let n = PART_SIZE / unit; let room = (n * 4).div_ceil(4096) * 4096; let mut b = vec![0u8; (n * 4) as usize]; i.read(PART + 4096, &mut b)?; let fat = b.chunks_exact(4).map(|c| l32(c, 0)).collect(); Ok(Self { i, unit, fat, dirty: Default::default(), data: PART + 4096 + room, free: 2 })
    }
    fn place(&self, c: u32) -> u64 { self.data + (c as u64 - 1) * self.unit }
    fn usable(&self) -> usize { self.fat.len().min(((PART_SIZE - (self.data - PART)) / self.unit) as usize) }
    fn chain(&self, first: u32) -> Result<Vec<u32>> { let mut v = vec![]; let mut c = first; while c != 0 && c < 0xFFFF_FFF0 { if c as usize >= self.fat.len() || v.len() > self.fat.len() { return bad("the data partition is damaged"); } v.push(c); c = self.fat[c as usize]; } Ok(v) }
    fn list(&mut self, first: u32) -> Result<Vec<Entry>> {
        let mut v = vec![]; for c in self.chain(first)? { let at = self.place(c); let mut b = vec![0u8; self.unit as usize]; self.i.read(at, &mut b)?;
            for (k, e) in b.chunks_exact(64).enumerate() { match e[0] { 0 | 0xFF => return Ok(v), 0xE5 => {} n if n <= 42 => v.push(Entry { name: e[2..2 + n as usize].iter().map(|c| *c as char).collect(), folder: e[1] & 16 != 0, first: l32(e, 44), size: l32(e, 48), when: time_of(l16(e, 52), l16(e, 54)), at: at + k as u64 * 64 }), _ => return bad("the data partition is damaged") } } } Ok(v)
    }
    fn look(&mut self, path: &[&str]) -> Result<Option<Entry>> { let mut e = Entry { name: String::new(), folder: true, first: 1, size: 0, when: SystemTime::UNIX_EPOCH, at: 0 }; for p in path { if !e.folder { return Ok(None); } match self.list(e.first)?.into_iter().find(|x| x.name.eq_ignore_ascii_case(p)) { Some(x) => e = x, None => return Ok(None) } } Ok(Some(e)) }
    fn file(&mut self, e: &Entry) -> Result<Vec<u8>> { let mut b = vec![0u8; e.size as usize]; let c = self.chain(e.first)?; if (c.len() as u64) * self.unit < e.size as u64 { return bad("a file on the virtual hard disk is damaged"); } for (k, part) in b.chunks_mut(self.unit as usize).enumerate() { self.i.read(self.data + (c[k] as u64 - 1) * self.unit, part)?; } Ok(b) }
    fn set(&mut self, c: u32, to: u32) { self.fat[c as usize] = to; self.dirty.insert(c as usize); }
    fn take(&mut self, n: usize) -> Result<Vec<u32>> {
        let mut v = vec![]; while v.len() < n { if self.free >= self.usable() { return bad("the virtual hard disk is full"); } if self.fat[self.free] == 0 { v.push(self.free as u32); } self.free += 1; } for k in 0..n { let to = v.get(k + 1).copied().unwrap_or(END); self.set(v[k], to); } Ok(v)
    }
    fn add(&mut self, folder: u32, name: &str, sub: bool, b: &[u8], when: SystemTime) -> Result<u32> {
        if name.is_empty() || name.len() > 42 || !name.is_ascii() || name.contains(['/', '\\']) { return bad("a name is too long for an Xbox"); } let n = if sub { 1 } else { b.len().div_ceil(self.unit as usize) }; let c = self.take(n)?;
        if sub { let p = self.place(c[0]); self.i.write(p, &vec![0xFF; self.unit as usize])?; } else { for (k, part) in b.chunks(self.unit as usize).enumerate() { let p = self.place(c[k]); let mut full = part.to_vec(); full.resize(self.unit as usize, 0); self.i.write(p, &full)?; } }
        let first = c.first().copied().unwrap_or(0); let mut e = [0xFFu8; 64]; e[0] = name.len() as u8; e[1] = if sub { 16 } else { 0 }; e[2..2 + name.len()].copy_from_slice(name.as_bytes()); e[44..48].copy_from_slice(&first.to_le_bytes()); e[48..52].copy_from_slice(&(b.len() as u32).to_le_bytes()); for k in 0..3 { e[52 + k * 4..56 + k * 4].copy_from_slice(&words_of(when)); }
        let chain = self.chain(folder)?; for c in &chain { let at = self.place(*c); let mut b = vec![0u8; self.unit as usize]; self.i.read(at, &mut b)?; if let Some(k) = (0..b.len() / 64).find(|k| matches!(b[k * 64], 0 | 0xFF | 0xE5)) {
            // an old end mark of zero would hide what comes after it
            let end = b[k * 64] != 0xE5; self.i.write(at + k as u64 * 64, &e)?; if end && (k + 1) * 64 < b.len() && !matches!(b[(k + 1) * 64], 0 | 0xFF) { self.i.write(at + (k as u64 + 1) * 64, &[0xFF; 64])?; } return Ok(first); } }
        let more = self.take(1)?[0]; self.set(*chain.last().ok_or_else(|| Error::other("the data partition is damaged"))?, more); let p = self.place(more); let mut b = vec![0xFFu8; self.unit as usize]; b[..64].copy_from_slice(&e); self.i.write(p, &b)?; Ok(first)
    }
    fn drop_it(&mut self, e: &Entry) -> Result<()> { if e.folder { for x in self.list(e.first)? { self.drop_it(&x)?; } } for c in self.chain(e.first)? { self.set(c, 0); self.free = self.free.min(c as usize).max(2); } self.i.write(e.at, &[0xE5]) }
    fn commit(&mut self) -> Result<()> { for c in std::mem::take(&mut self.dirty) { let b = self.fat[c].to_le_bytes(); self.i.write(PART + 4096 + c as u64 * 4, &b)?; } self.i.commit() }
    /// The folder on the PC gets the same files as the folder on the disk. What is there already stays untouched, and is not written again.
    fn copy_out(&mut self, first: u32, to: &Path) -> Result<bool> {
        fs::create_dir_all(to)?; let l = self.list(first)?; let mut new = false;
        for e in fs::read_dir(to)? { let e = e?; let n = e.file_name(); if !l.iter().any(|x| n.eq_ignore_ascii_case(&x.name) && x.folder == e.path().is_dir()) { if e.path().is_dir() { fs::remove_dir_all(e.path())?; } else { fs::remove_file(e.path())?; } new = true; } }
        for e in &l { if e.name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || matches!(e.name.as_str(), "." | "..") { continue; } let p = to.join(&e.name); if e.folder { new |= self.copy_out(e.first, &p)?; } else { let b = self.file(e)?; if fs::read(&p).is_ok_and(|x| x == b) { continue; } let mut f = File::create(&p)?; f.write_all(&b)?; f.set_modified(e.when)?; new = true; } } Ok(new)
    }
    fn copy_in(&mut self, from: &Path, folder: u32) -> Result<()> { let mut v: Vec<_> = fs::read_dir(from)?.collect::<Result<_>>()?; v.sort_by_key(|e| e.file_name()); for e in v { let n = e.file_name().to_string_lossy().into_owned(); let when = e.metadata()?.modified()?; if e.path().is_dir() { let c = self.add(folder, &n, true, &[], when)?; self.copy_in(&e.path(), c)?; } else { self.add(folder, &n, false, &fs::read(e.path())?, when)?; } } Ok(()) }
}

const SAVES: &str = "UDATA";
/// Brings the saves of the disk into the folder. True if something is new.
pub fn pull(disk: &Path, folder: &Path) -> Result<bool> { let mut d = Disk::open(disk, false)?; match d.look(&[SAVES])? { Some(e) if e.folder => d.copy_out(e.first, folder), _ => Ok(false) } }
/// Puts one save of the folder onto the disk, in place of the one that is there, or deletes it there if the folder has none.
pub fn push(disk: &Path, folder: &Path, title: &str, save: &str) -> Result<()> {
    let from = folder.join(title).join(save); let mut d = Disk::open(disk, true)?; let now = SystemTime::now(); let u = match d.look(&[SAVES])? { Some(e) => e.first, None => d.add(1, SAVES, true, &[], now)? };
    if let Some(e) = d.look(&[SAVES, title, save])? { d.drop_it(&e)?; }
    if from.is_dir() { let t = match d.look(&[SAVES, title])? { Some(e) => e.first, None => d.add(u, title, true, &[], now)? }; let c = d.add(t, save, true, &[], now)?; d.copy_in(&from, c)?; }
    d.commit()?; drop(d);
    // what is on the disk now must be exactly this save
    let mut d = Disk::open(disk, false)?; let there = d.look(&[SAVES, title, save])?; match (there, from.is_dir()) { (None, false) => Ok(()), (Some(e), true) if d.same(e.first, &from)? => Ok(()), _ => bad("the save on the virtual hard disk is not identical") }
}
impl Disk { fn same(&mut self, first: u32, p: &Path) -> Result<bool> { let l = self.list(first)?; if fs::read_dir(p)?.count() != l.len() { return Ok(false); } for e in &l { let q = p.join(&e.name); if !(if e.folder { q.is_dir() && self.same(e.first, &q)? } else { fs::read(&q)? == self.file(e)? }) { return Ok(false); } } Ok(true) } }

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A small empty disk like the one of xemu.
    pub fn empty(p: &Path) {
        let mut h = vec![0u8; C as usize]; h[..4].copy_from_slice(b"QFI\xfb"); let mut put = |o: usize, b: &[u8]| h[o..o + b.len()].copy_from_slice(b); put(4, &3u32.to_be_bytes()); put(20, &16u32.to_be_bytes()); put(24, &(8u64 << 30).to_be_bytes()); put(36, &16u32.to_be_bytes()); put(40, &(3 * C).to_be_bytes()); put(48, &C.to_be_bytes()); put(56, &1u32.to_be_bytes()); put(96, &4u32.to_be_bytes()); put(100, &104u32.to_be_bytes());
        let mut t = vec![0u8; C as usize]; t[..8].copy_from_slice(&(2 * C).to_be_bytes()); let mut r = vec![0u8; C as usize]; for k in 0..4 { r[k * 2 + 1] = 1; } fs::write(p, [h, t, r, vec![0; C as usize]].concat()).unwrap();
        let mut i = Image::open(p, true).unwrap(); i.write(PART, b"FATX\x01\x02\x03\x04\x20\0\0\0\x01\0\0\0").unwrap(); i.write(PART + 4096, &[0xF8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]).unwrap(); let room = (PART_SIZE / 16384 * 4).div_ceil(4096) * 4096; i.write(PART + 4096 + room, &[0xFF; 16384]).unwrap(); i.commit().unwrap();
    }
    fn bench(n: &str) -> (PathBuf, PathBuf, PathBuf) { let d = std::env::temp_dir().join(format!("crossbar-disk-{n}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("s")).unwrap(); let p = d.join("disk.qcow2"); empty(&p); (d.clone(), p, d.join("s")) }
    #[test] fn saves_go_in_and_out() {
        let (d, p, s) = bench("a"); let a = s.join("4d530064/587C76321326"); fs::create_dir_all(a.join("deep/er")).unwrap(); let big: Vec<u8> = (0..300_001u32).map(|x| (x * 7 >> 3) as u8).collect(); fs::write(a.join("big"), &big).unwrap(); fs::write(a.join("none"), b"").unwrap(); fs::write(a.join("deep/er/x.bin"), b"hello").unwrap(); fs::write(a.join("full"), vec![9u8; 16384]).unwrap();
        for k in 0..300 { fs::write(a.join(format!("deep/f{k}")), format!("{k}")).unwrap(); } // more than one piece of a folder
        push(&p, &s, "4d530064", "587C76321326").unwrap(); let o = d.join("o"); assert!(pull(&p, &o).unwrap()); let b = o.join("4d530064/587C76321326"); assert!(crate::saves::same(&a, &b)); assert!(!pull(&p, &o).unwrap());
        let (x, y) = (fs::metadata(a.join("big")).unwrap().modified().unwrap(), fs::metadata(b.join("big")).unwrap().modified().unwrap()); assert!(x.duration_since(y).unwrap_or_else(|e| e.duration()).as_secs() <= 2);
        // another save next to it, then a newer version, then away: the other one stays as it is, and the file does not keep growing
        fs::create_dir_all(s.join("4d530064/B")).unwrap(); fs::write(s.join("4d530064/B/v"), b"1").unwrap(); push(&p, &s, "4d530064", "B").unwrap(); let n = fs::metadata(&p).unwrap().len(); for k in 0..5 { fs::write(a.join("big"), vec![k; 300_001]).unwrap(); push(&p, &s, "4d530064", "587C76321326").unwrap(); } assert!(fs::metadata(&p).unwrap().len() <= n + 12 * C, "{} {n}", fs::metadata(&p).unwrap().len());
        pull(&p, &o).unwrap(); assert!(crate::saves::same(&s, &o)); fs::remove_dir_all(&a).unwrap(); push(&p, &s, "4d530064", "587C76321326").unwrap(); pull(&p, &o).unwrap(); assert!(crate::saves::same(&s, &o) && !b.exists()); let mut k = Disk::open(&p, false).unwrap(); let used = k.fat.iter().filter(|c| **c != 0).count(); assert_eq!(used, 2 + 4); assert!(k.look(&["UDATA", "4D530064", "b"]).unwrap().is_some()); drop(k); fs::remove_dir_all(d).unwrap();
    }
    #[test] fn a_write_that_stops_is_taken_back() {
        let (d, p, s) = bench("b"); fs::create_dir_all(s.join("1/A")).unwrap(); fs::write(s.join("1/A/v"), b"old").unwrap(); push(&p, &s, "1", "A").unwrap(); let before = fs::read(&p).unwrap();
        // everything as in `commit`, but it stops in the middle
        fs::write(s.join("1/A/v"), vec![1u8; 100_000]).unwrap(); let mut k = Disk::open(&p, true).unwrap(); let e = k.look(&["UDATA", "1", "A"]).unwrap().unwrap(); k.drop_it(&e).unwrap(); let t = k.look(&["UDATA", "1"]).unwrap().unwrap(); let c = k.add(t.first, "A", true, &[], SystemTime::now()).unwrap(); k.copy_in(&s.join("1/A"), c).unwrap(); k.commit().unwrap(); drop(k); let after = fs::read(&p).unwrap(); assert_ne!(before, after);
        let mut u = b"CROSSBAR UNDO 1\n".to_vec(); u.extend((before.len() as u64).to_le_bytes()); let v: Vec<usize> = (0..before.len() / C as usize).filter(|i| before[i * C as usize..][..C as usize] != after[i * C as usize..][..C as usize]).collect(); u.extend((v.len() as u64).to_le_bytes()); for i in v { let a = i * C as usize; u.extend((a as u64).to_le_bytes()); u.extend(C.to_le_bytes()); u.extend(&before[a..a + C as usize]); } fs::write(undo_of(&p), u).unwrap();
        let o = d.join("o"); pull(&p, &o).unwrap(); assert_eq!(fs::read(o.join("1/A/v")).unwrap(), b"old"); assert!(fs::read(&p).unwrap() == before && !undo_of(&p).exists());
        // while xemu has the file open, nothing is written
        let hold = fs::OpenOptions::new().read(true).write(true).share_mode(1).open(&p).unwrap(); assert!(push(&p, &s, "1", "A").is_err()); drop(hold); assert!(fs::read(&p).unwrap() == before); fs::remove_dir_all(d).unwrap();
    }
    /// By hand: takes one save from a real disk (CROSSBAR_FROM) and puts it onto another one (CROSSBAR_TO). CROSSBAR_SAVE = title/save
    #[test] #[ignore] fn real_disks() { let v = |n: &str| std::env::var(n).unwrap(); let d = std::env::temp_dir().join("crossbar-real-disk"); let _ = fs::remove_dir_all(&d); let t = std::time::Instant::now(); pull(v("CROSSBAR_FROM").as_ref(), &d).unwrap(); println!("read in {} ms", t.elapsed().as_millis()); let s = v("CROSSBAR_SAVE"); let (a, b) = s.split_once('/').unwrap(); let t = std::time::Instant::now(); push(v("CROSSBAR_TO").as_ref(), &d, a, b).unwrap(); println!("written in {} ms", t.elapsed().as_millis()); let _ = fs::remove_dir_all(&d); }
    #[test] fn dates() { for t in [0u64, 951_782_400, 1_798_861_234, 4_000_000_000] { let t = SystemTime::UNIX_EPOCH + Duration::from_secs(t.max(946_684_800) & !1); let w = words_of(t); assert_eq!(time_of(l16(&w, 0), l16(&w, 2)), t); } }
}
