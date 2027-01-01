//! x360iso: turns Xbox 360 disc installs (made by the console on a USB drive) into ISO files.
//!
//! The console stores an installed disc as an "SVOD" package: a small header file plus a
//! `<name>.data` folder with Data0000, Data0001, ... Every 4 KB block in those files has a SHA-1
//! stored next to it, and the hash tables chain up to a root hash in the header. This tool
//! checks all of them while converting, then reads the finished ISO back from the disk itself
//! (not from the Windows cache) and compares it with what it meant to write.

use sha1::{Digest, Sha1};
use std::alloc::{alloc, dealloc, Layout};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

type Res<T> = Result<T, String>;

const BLOCK: u64 = 0x1000;
const SECTOR: u64 = 0x800;
const SYNC: u64 = 32 << 20;
const BLOCKS_PER_TABLE: u64 = 0xCC;
const TABLES_PER_FILE: u64 = 0xCB;
const BLOCKS_PER_FILE: u64 = BLOCKS_PER_TABLE * TABLES_PER_FILE;
const FULL_FILE: u64 = 0xA29_0000;
const MAGIC: &[u8; 20] = b"MICROSOFT*XBOX*MEDIA";
const HEADER_SECTORS: u64 = 32;
const DEFAULT_OUT: &str = "Games";
const SUMS: &str = "x360iso-checksums.tsv";

/// Set for "load": prints machine readable progress lines, "@w done total" and "@v done total".
static PROGRESS: AtomicBool = AtomicBool::new(false);
fn tick(phase: char, done: u64, total: u64) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    if !PROGRESS.load(Ordering::Relaxed) {
        return;
    }
    let now = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis() as u64).unwrap_or(0);
    if done < total && now - LAST.load(Ordering::Relaxed) < 100 {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    println!("@{phase} {done} {total}");
    io::stdout().flush().ok();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let result = match a.as_slice() {
        ["list", src] => list(Path::new(src)),
        ["convert", src] => convert_all(Path::new(src), Path::new(DEFAULT_OUT)),
        ["convert", src, out] => convert_all(Path::new(src), Path::new(out)),
        ["find", out, also @ ..] => find(Path::new(out), also),
        ["load", path, out] => {
            PROGRESS.store(true, Ordering::Relaxed);
            load(Path::new(path), Path::new(out))
        }
        ["check"] => check(Path::new(DEFAULT_OUT)),
        ["check", out] => check(Path::new(out)),
        _ => {
            println!("x360iso list <usb drive or folder>");
            println!("x360iso convert <usb drive or folder> [output folder]");
            println!("x360iso check [output folder]");
            println!("x360iso find <output folder> [folders to look in instead of the USB drives]   (for Crossbar)");
            println!("x360iso load <game on USB> <output folder>               (one game, for Crossbar)");
            println!("Default output folder: {DEFAULT_OUT}");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("ERROR: {e}");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------- packages

struct Package {
    header: PathBuf,
    name: String,
    title_id: u32,
    media_id: u32,
    content_type: u32,
    disc: u8,
    disc_count: u8,
    enhanced: bool,
    start_block: u64,
    root_hash: [u8; 20],
}

struct Other {
    path: PathBuf,
    name: String,
    title_id: u32,
    content_type: u32,
}

fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes(b[o..o + 4].try_into().unwrap())
}
fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn le16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
fn at(p: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{}: {e}", p.display())
}

fn utf16be(b: &[u8]) -> String {
    let u: Vec<u16> = b
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&u).trim().to_string()
}

fn type_name(t: u32) -> &'static str {
    match t {
        0x0000_0001 => "saved game",
        0x0000_0002 => "add-on or game-installed data",
        0x0000_4000 => "disc install",
        0x0000_5000 => "original Xbox game",
        0x0000_7000 => "Games on Demand",
        0x0001_0000 => "profile",
        0x0002_0000 => "gamer picture",
        0x0003_0000 => "theme",
        0x000B_0000 => "title update",
        0x000D_0000 => "Arcade game",
        _ => "other content",
    }
}

fn scan(root: &Path) -> Res<(Vec<Package>, Vec<Other>)> {
    let (mut games, mut others) = (Vec::new(), Vec::new());
    if !root.exists() {
        return Err(format!("{} does not exist", root.display()));
    }
    let root = if root.is_file() { root.parent().unwrap() } else { root };
    walk(root, 0, &mut games, &mut others)?;
    games.sort_by(|a, b| (&a.name, a.disc).cmp(&(&b.name, b.disc)));
    Ok((games, others))
}

fn walk(dir: &Path, depth: u32, games: &mut Vec<Package>, others: &mut Vec<Other>) -> Res<()> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        // Windows keeps folders such as "System Volume Information" locked.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
        Err(e) => return Err(at(dir)(e)),
    };
    for entry in entries {
        let path = entry.map_err(at(dir))?.path();
        if path.is_dir() {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("data")) {
                if !path.with_extension("").is_file() {
                    println!("WARNING: {} has no header file next to it, skipped", path.display());
                }
            } else if depth < 8 {
                walk(&path, depth + 1, games, others)?;
            }
            continue;
        }
        let mut h = Vec::new();
        File::open(&path)
            .and_then(|f| f.take(0x1800).read_to_end(&mut h))
            .map_err(at(&path))?;
        if h.len() < 0x1800 || !matches!(&h[..4], b"LIVE" | b"PIRS" | b"CON ") {
            continue;
        }
        let display = utf16be(&h[0x411..0x511]);
        let title = utf16be(&h[0x1691..0x1711]);
        let title_id = be32(&h, 0x360);
        let content_type = be32(&h, 0x344);
        let name = [display, title, format!("{title_id:08X}")]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap();
        // This disc calls itself "GTA IV" and has the same title number as the original game.
        let name = if (title_id, be32(&h, 0x354)) == (0x5454_07F2, 0x0675_9F9C) {
            "GTA IV - Episodes from Liberty City".to_string()
        } else {
            name
        };
        if data_dir(&path).is_dir() {
            games.push(Package {
                name,
                title_id,
                media_id: be32(&h, 0x354),
                content_type,
                disc: h[0x366],
                disc_count: h[0x367],
                enhanced: h[0x391] & 0x40 != 0,
                start_block: u32::from_le_bytes([h[0x395], h[0x396], h[0x397], 0]) as u64,
                root_hash: h[0x37D..0x391].try_into().unwrap(),
                header: path,
            });
        } else {
            others.push(Other { path, name, title_id, content_type });
        }
    }
    Ok(())
}

fn data_dir(header: &Path) -> PathBuf {
    let mut s = header.as_os_str().to_owned();
    s.push(".data");
    PathBuf::from(s)
}

impl Package {
    fn describe(&self) -> String {
        let disc = if self.disc_count > 1 {
            format!(", disc {} of {}", self.disc, self.disc_count)
        } else {
            String::new()
        };
        format!(
            "{} [{:08X}, media {:08X}{disc}] - {}",
            self.name,
            self.title_id,
            self.media_id,
            type_name(self.content_type)
        )
    }

    fn file_stem(&self) -> String {
        let mut s = String::new();
        for c in self.name.chars() {
            match c {
                '™' | '®' | '©' => {}
                ':' => s.push_str(" -"),
                '<' | '>' | '"' | '/' | '\\' | '|' | '?' | '*' => {}
                c if c.is_control() => {}
                c => s.push(c),
            }
        }
        let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        s = s.trim_end_matches(['.', ' ']).to_string();
        if s.is_empty() {
            s = format!("{:08X}", self.title_id);
        }
        if self.disc_count > 1 {
            s.push_str(&format!(" (Disc {})", self.disc));
        }
        s
    }
}

// ------------------------------------------------- reading the package data

/// The package data with its hash tables taken out, addressed as one long stream.
struct Stream {
    paths: Vec<PathBuf>,
    files: Vec<File>,
    sizes: Vec<u64>,
    len: u64,
}

impl Stream {
    fn open(pkg: &Package) -> Res<Stream> {
        let dir = data_dir(&pkg.header);
        let count = fs::read_dir(&dir)
            .map_err(at(&dir))?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("Data"))
            .count();
        if count == 0 {
            return Err("the .data folder has no Data files".into());
        }
        let mut s = Stream { paths: vec![], files: vec![], sizes: vec![], len: 0 };
        for i in 0..count {
            let p = dir.join(format!("Data{i:04}"));
            let f = File::open(&p).map_err(|e| format!("{} is missing or unreadable: {e}", p.display()))?;
            let size = f.metadata().map_err(at(&p))?.len();
            if i + 1 < count && size != FULL_FILE {
                return Err(format!("{} is cut short ({size} bytes, expected {FULL_FILE})", p.display()));
            }
            if size <= 2 * BLOCK || size > FULL_FILE {
                return Err(format!("{} has an impossible size ({size} bytes)", p.display()));
            }
            let tables = (size - BLOCK).div_ceil(BLOCK * (BLOCKS_PER_TABLE + 1));
            s.len += size - BLOCK - tables * BLOCK;
            s.paths.push(p);
            s.files.push(f);
            s.sizes.push(size);
        }
        Ok(s)
    }

    fn read(&mut self, mut pos: u64, len: usize) -> Res<Vec<u8>> {
        if pos + len as u64 > self.len {
            return Err(format!("data at {pos:#x} is past the end of the package"));
        }
        let mut out = vec![0u8; len];
        let mut done = 0;
        while done < len {
            let block = pos / BLOCK;
            let (file, inner) = ((block / BLOCKS_PER_FILE) as usize, block % BLOCKS_PER_FILE);
            let offset = BLOCK + (inner / BLOCKS_PER_TABLE + 1) * BLOCK + inner * BLOCK + pos % BLOCK;
            let n = ((BLOCK - pos % BLOCK) as usize).min(len - done);
            let f = &mut self.files[file];
            f.seek(SeekFrom::Start(offset)).map_err(at(&self.paths[file]))?;
            f.read_exact(&mut out[done..done + n]).map_err(at(&self.paths[file]))?;
            done += n;
            pos += n as u64;
        }
        Ok(out)
    }
}

// ---------------------------------------------------------- game file system

#[derive(Default)]
struct Tree {
    files: u64,
    dirs: u64,
    bytes: u64,
    /// ISO offset -> corrected sector number
    patches: BTreeMap<u64, u32>,
    boot: Option<u64>,
}

/// Walks the game's file table. `read(iso_offset, len)` returns ISO data, `delta` is added to every
/// stored sector number to get the sector inside the ISO.
fn walk_tree(
    read: &mut dyn FnMut(u64, usize) -> Res<Vec<u8>>,
    iso_len: u64,
    delta: i64,
) -> Res<Tree> {
    let vd_off = HEADER_SECTORS * SECTOR;
    let vd = read(vd_off, SECTOR as usize)?;
    if &vd[..20] != MAGIC || &vd[0x7EC..0x800] != MAGIC {
        return Err("no game file table found".into());
    }
    let place = |sector: u32, size: u32, what: &[u8]| -> Res<u32> {
        let s = sector as i64 + delta;
        if s <= HEADER_SECTORS as i64 || s as u64 * SECTOR + size as u64 > iso_len {
            return Err(format!(
                "the package is incomplete: \"{}\" ({size} bytes at sector {sector}) is not inside it",
                String::from_utf8_lossy(what)
            ));
        }
        Ok(s as u32)
    };
    let mut t = Tree::default();
    let (root, root_size) = (le32(&vd, 20), le32(&vd, 24));
    let root_new = place(root, root_size, b"main folder")?;
    t.patches.insert(vd_off + 20, root_new);
    let mut dirs = vec![(root_new, root_size, true)];
    while let Some((sector, size, is_root)) = dirs.pop() {
        if size > 32 << 20 {
            return Err("a folder in the file table is impossibly large".into());
        }
        let base = sector as u64 * SECTOR;
        let padded = (size as u64).next_multiple_of(SECTOR).min(iso_len - base);
        let data = read(base, padded as usize)?;
        let mut seen = std::collections::HashSet::new();
        let mut nodes = vec![0usize];
        while let Some(ordinal) = nodes.pop() {
            let o = ordinal * 4;
            if !seen.insert(ordinal) {
                return Err("the file table loops back on itself".into());
            }
            if o + 14 > data.len() {
                return Err("a file table entry is cut off".into());
            }
            let (left, right) = (le16(&data, o), le16(&data, o + 2));
            if left == 0xFFFF {
                continue; // empty folder
            }
            let (sec, len) = (le32(&data, o + 4), le32(&data, o + 8));
            let (attr, name_len) = (data[o + 12], data[o + 13] as usize);
            if name_len == 0 || o + 14 + name_len > data.len() {
                return Err("a file name in the file table is broken".into());
            }
            let name = &data[o + 14..o + 14 + name_len];
            let is_dir = attr & 0x10 != 0;
            // Empty files and folders have no data, so their sector number means nothing.
            let new = if len == 0 { 0 } else { place(sec, len, name)? };
            t.patches.insert(base + o as u64 + 4, new);
            if is_dir {
                t.dirs += 1;
                if len > 0 {
                    dirs.push((new, len, false));
                }
            } else {
                t.files += 1;
                t.bytes += len as u64;
                if is_root && len > 0
                    && (name.eq_ignore_ascii_case(b"default.xex") || name.eq_ignore_ascii_case(b"default.xbe"))
                {
                    t.boot = Some(new as u64 * SECTOR);
                }
            }
            nodes.extend([left, right].iter().filter(|n| **n != 0).map(|n| *n as usize));
        }
    }
    let boot = t.boot.ok_or("the game has no default.xex")?;
    let magic = read(boot, 4)?;
    if &magic[..] != b"XEX2" && &magic[..] != b"XBEH" {
        return Err("default.xex is not where the file table says it is".into());
    }
    Ok(t)
}

// ------------------------------------------------------------------ convert

fn sha(b: &[u8]) -> [u8; 20] {
    Sha1::digest(b).into()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Reads a range and checks it, trying again a few times in case the USB drive hiccuped.
fn read_checked(f: &mut File, path: &Path, off: u64, buf: &mut [u8], ok: &dyn Fn(&[u8]) -> bool) -> Res<bool> {
    for _ in 0..3 {
        f.seek(SeekFrom::Start(off)).map_err(at(path))?;
        f.read_exact(buf).map_err(at(path))?;
        if ok(buf) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn block_matches(block: &[u8], want: &[u8]) -> bool {
    if sha(block) == want {
        return true;
    }
    // The very last block can be shorter than 4 KB; some tools hash it padded with zeros.
    if block.len() < BLOCK as usize {
        let mut full = block.to_vec();
        full.resize(BLOCK as usize, 0);
        return sha(&full) == want;
    }
    false
}

fn convert(pkg: &Package, part: &Path) -> Res<(u64, [u8; 20], Tree)> {
    let mut s = Stream::open(pkg)?;

    // Console-made packages leave out the 32 empty sectors at the start; others keep them.
    let at_start = s.read(0, 20)? == MAGIC;
    let after_header = !at_start && s.len > 0x10800 && s.read(HEADER_SECTORS * SECTOR, 20)? == MAGIC;
    if !at_start && !after_header {
        return Err("this package does not contain a disc file system".into());
    }
    let prefix = if at_start { HEADER_SECTORS } else { 0 };
    let iso_len = (prefix * SECTOR + s.len).next_multiple_of(SECTOR);
    let skipped = 2 * pkg.start_block as i64;
    let mut deltas = vec![prefix as i64 - skipped];
    if at_start {
        let enhanced = prefix as i64 + 2 - skipped;
        deltas.insert(if pkg.enhanced { 0 } else { 1 }, enhanced);
        deltas.push(0);
    }
    deltas.dedup();

    let mut tree = Err(String::new());
    let raw_len = prefix * SECTOR + s.len;
    for d in deltas {
        let mut read = |off: u64, len: usize| -> Res<Vec<u8>> {
            let start = prefix * SECTOR;
            if off < start {
                return Err("read before the start of the game".into());
            }
            s.read(off - start, len)
        };
        let r = walk_tree(&mut read, raw_len, d);
        if r.is_ok() {
            tree = r;
            break;
        }
        if tree.as_ref().is_err_and(|e: &String| e.is_empty()) {
            tree = r;
        }
    }
    let tree = tree?;

    let free = free_space(part.parent().unwrap());
    if free < iso_len + (64 << 20) {
        return Err(format!("there is not enough free space: it needs {}, only {} free", gb(iso_len), gb(free)));
    }

    let mut out = File::create(part).map_err(at(part))?;
    let mut total = Sha1::new();
    let mut pos = 0u64;
    let mut emit = |data: &mut [u8], pos: &mut u64| -> Res<()> {
        for (o, v) in tree.patches.range(*pos..*pos + data.len() as u64) {
            let i = (o - *pos) as usize;
            data[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        total.update(&*data);
        out.write_all(data).map_err(at(part))?;
        // Wait for the drive now and then, or the progress would only show what Windows has buffered.
        if *pos / SYNC != (*pos + data.len() as u64) / SYNC {
            out.sync_data().map_err(at(part))?;
        }
        *pos += data.len() as u64;
        Ok(())
    };
    if prefix > 0 {
        emit(&mut vec![0u8; (prefix * SECTOR) as usize], &mut pos)?;
    }

    let mut bad_blocks = 0u64;
    let mut expected = pkg.root_hash;
    let mut table_buf = vec![0u8; BLOCK as usize];
    for i in 0..s.files.len() {
        let (path, size) = (s.paths[i].clone(), s.sizes[i]);
        let f = &mut s.files[i];
        let mut master = vec![0u8; BLOCK as usize];
        if !read_checked(f, &path, 0, &mut master, &|b| sha(b) == expected)? {
            return Err(format!("{}: its checksum table is damaged", path.display()));
        }
        let mut off = BLOCK;
        let mut t = 0usize;
        while off < size {
            let want = &master[t * 20..t * 20 + 20];
            if !read_checked(f, &path, off, &mut table_buf, &|b| sha(b) == want)? {
                return Err(format!("{}: checksum table {t} is damaged", path.display()));
            }
            off += BLOCK;
            let n = (size - off).min(BLOCKS_PER_TABLE * BLOCK) as usize;
            let mut data = vec![0u8; n];
            let table = &table_buf;
            let good = |b: &[u8]| {
                b.chunks(BLOCK as usize).enumerate().all(|(k, c)| block_matches(c, &table[k * 20..k * 20 + 20]))
            };
            if !read_checked(f, &path, off, &mut data, &good)? {
                bad_blocks += data
                    .chunks(BLOCK as usize)
                    .enumerate()
                    .filter(|(k, c)| !block_matches(c, &table[k * 20..k * 20 + 20]))
                    .count() as u64;
            }
            off += n as u64;
            emit(&mut data, &mut pos)?;
            tick('w', pos, iso_len);
            t += 1;
        }
        expected = master[4060..4080].try_into().unwrap();
        if !PROGRESS.load(Ordering::Relaxed) {
            print!("\r  converting {:3}%", (i + 1) * 100 / s.files.len());
        }
        io::stdout().flush().ok();
    }
    println!();
    if bad_blocks > 0 {
        return Err(format!(
            "{bad_blocks} blocks do not match the console's own checksums. The install on the USB drive is damaged; delete it on the 360 and install the disc again"
        ));
    }
    if expected != [0u8; 20] {
        return Err("the package says there are more Data files than the folder has".into());
    }
    if pos < iso_len {
        let n = (iso_len - pos) as usize;
        emit(&mut vec![0u8; n], &mut pos)?;
    }
    let digest: [u8; 20] = total.finalize().into();
    out.sync_all().map_err(at(part))?;
    drop(out);

    print!("  reading it back...");
    io::stdout().flush().ok();
    let (len, back) = hash_from_disk(part)?;
    if len != iso_len || back != digest {
        println!();
        return Err("the ISO on disk is different from what was written. The output drive corrupted it".into());
    }
    // Last check: read the finished ISO the way an emulator does.
    let mut iso = File::open(part).map_err(at(part))?;
    let mut read = |off: u64, len: usize| -> Res<Vec<u8>> {
        let mut b = vec![0u8; len];
        iso.seek(SeekFrom::Start(off)).map_err(at(part))?;
        iso.read_exact(&mut b).map_err(at(part))?;
        Ok(b)
    };
    let again = walk_tree(&mut read, iso_len, 0)?;
    if (again.files, again.bytes) != (tree.files, tree.bytes) {
        return Err("the finished ISO lists different files than the package".into());
    }
    println!(" OK");
    Ok((iso_len, digest, tree))
}

/// SHA-1 of a file, bypassing the Windows file cache so the drive itself is what gets tested.
fn hash_from_disk(path: &Path) -> Res<(u64, [u8; 20])> {
    const NO_BUFFERING: u32 = 0x2000_0000;
    const N: usize = 4 << 20;
    let mut f = OpenOptions::new()
        .read(true)
        .custom_flags(NO_BUFFERING)
        .open(path)
        .map_err(at(path))?;
    let layout = Layout::from_size_align(N, 4096).unwrap();
    // Unbuffered reads need an aligned buffer, which Vec does not promise.
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return Err("out of memory".into());
    }
    unsafe { std::ptr::write_bytes(ptr, 0, N) };
    let buf = unsafe { std::slice::from_raw_parts_mut(ptr, N) };
    let (mut h, mut len) = (Sha1::new(), 0u64);
    let total = f.metadata().map_err(at(path))?.len();
    let r = loop {
        match f.read(buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                h.update(&buf[..n]);
                len += n as u64;
                tick('v', len, total);
                if n % 4096 != 0 {
                    break Ok(()); // the end of the file
                }
            }
            Err(e) => break Err(at(path)(e)),
        }
    };
    unsafe { dealloc(ptr, layout) };
    r.map(|_| (len, h.finalize().into()))
}

extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
}

fn free_space(dir: &Path) -> u64 {
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let (mut a, mut t, mut f) = (0, 0, 0);
    if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut a, &mut t, &mut f) } == 0 {
        return u64::MAX; // unknown: let the write itself fail if the drive is full
    }
    a
}

fn gb(b: u64) -> String {
    format!("{:.2} GB", b as f64 / 1e9)
}

// ----------------------------------------------------------------- commands

struct Sum {
    file: String,
    size: u64,
    sha1: String,
    media: String,
}

fn read_sums(out: &Path) -> Res<Vec<Sum>> {
    let p = out.join(SUMS);
    if !p.exists() {
        return Ok(vec![]);
    }
    let mut v = vec![];
    for line in BufReader::new(File::open(&p).map_err(at(&p))?).lines().skip(1) {
        let line = line.map_err(at(&p))?;
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() >= 5 {
            v.push(Sum {
                file: c[0].into(),
                size: c[1].parse().unwrap_or(0),
                sha1: c[2].into(),
                media: c[4].into(),
            });
        }
    }
    Ok(v)
}

fn list(src: &Path) -> Res<()> {
    let (games, others) = scan(src)?;
    println!("{} game(s) that can become an ISO:", games.len());
    for g in &games {
        println!("  {}\n      {}", g.describe(), g.header.display());
    }
    report_others(&others);
    Ok(())
}

fn report_others(others: &[Other]) {
    if others.is_empty() {
        return;
    }
    println!("Other things on the drive (not converted):");
    for o in others {
        println!("  {} [{:08X}] - {}\n      {}", o.name, o.title_id, type_name(o.content_type), o.path.display());
    }
}

fn convert_all(src: &Path, out: &Path) -> Res<()> {
    let (games, others) = scan(src)?;
    if games.is_empty() {
        report_others(&others);
        return Err(format!("no disc installs found in {}", src.display()));
    }
    convert_games(&games, &others, out)
}

fn convert_games(games: &[Package], others: &[Other], out: &Path) -> Res<()> {
    fs::create_dir_all(out).map_err(at(out))?;
    let mut failed = vec![];
    let mut made = 0;
    for (i, g) in games.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, games.len(), g.describe());
        let sums = read_sums(out)?;
        let media = format!("{:08X}", g.media_id);
        let mut file = format!("{}.iso", g.file_stem());
        if out.join(&file).exists() {
            if sums.iter().any(|s| s.file == file && s.media == media) {
                println!("  already converted, skipped");
                continue;
            }
            file = format!("{} [{media}].iso", g.file_stem());
            if out.join(&file).exists() {
                println!("  already converted, skipped");
                continue;
            }
        }
        let part = out.join(format!("{file}.part"));
        if PROGRESS.load(Ordering::Relaxed) {
            println!("@part {}", part.display());
        }
        let result = convert(g, &part).and_then(|r| {
            fs::rename(&part, out.join(&file)).map_err(at(&part))?;
            Ok(r)
        });
        match result {
            Ok((size, digest, tree)) => {
                let disc = format!("{}/{}", g.disc, g.disc_count);
                add_sum(out, &file, size, &digest, &format!("{:08X}", g.title_id), &media, &disc)?;
                println!("  done: {file} ({}, {} files in {} folders)", gb(size), tree.files, tree.dirs);
                made += 1;
            }
            Err(e) => {
                println!("  FAILED: {e}");
                let _ = fs::remove_file(&part);
                failed.push(g.describe());
            }
        }
    }
    println!("\n{made} ISO(s) made in {}", out.display());
    report_others(others);
    if !failed.is_empty() {
        return Err(format!("{} failed:\n  {}", failed.len(), failed.join("\n  ")));
    }
    Ok(())
}

fn add_sum(out: &Path, file: &str, size: u64, digest: &[u8; 20], title: &str, media: &str, disc: &str) -> Res<()> {
    let p = out.join(SUMS);
    let new = !p.exists();
    let mut f = OpenOptions::new().create(true).append(true).open(&p).map_err(at(&p))?;
    if new {
        writeln!(f, "file\tsize\tsha1\ttitle_id\tmedia_id\tdisc").map_err(at(&p))?;
    }
    writeln!(f, "{file}\t{size}\t{}\t{title}\t{media}\t{disc}", hex(digest)).map_err(at(&p))
}

// ------------------------------------------------------------- for Crossbar

extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
}

/// USB sticks, and other drives the console made its folder on. Never the Windows drive.
fn usb_drives() -> Vec<PathBuf> {
    let mask = unsafe { GetLogicalDrives() };
    let mut v = vec![];
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i) as char);
        let w: Vec<u16> = root.encode_utf16().chain([0]).collect();
        let kind = unsafe { GetDriveTypeW(w.as_ptr()) };
        let p = PathBuf::from(&root);
        if kind == 2 || (kind == 3 && i != 2 && p.join("Content").join("0000000000000000").is_dir()) {
            v.push(p);
        }
    }
    v
}

fn is_iso(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso"))
}

/// One line per game: kind, path, name, size, "have" or "new", separated by tabs.
fn find(out: &Path, also: &[&str]) -> Res<()> {
    let sums = read_sums(out)?;
    // Folders given: a test, so real drives are left alone.
    let roots: Vec<PathBuf> = if also.is_empty() { usb_drives() } else { also.iter().map(PathBuf::from).collect() };
    println!("@drives {}", roots.len());
    let line = |kind: &str, p: &Path, name: &str, size: u64, state: &str| {
        println!("@game\t{kind}\t{}\t{}\t{size}\t{}", p.display(), name.replace('\t', " "), state);
    };
    for root in roots {
        let content = root.join("Content");
        if content.is_dir() {
            match scan(&content) {
                Ok((games, _)) => {
                    // The 360 leaves a data folder without its header file behind when an install fails.
                    for title in fs::read_dir(content.join("0000000000000000")).into_iter().flatten().flatten() {
                        for d in fs::read_dir(title.path().join("00004000")).into_iter().flatten().flatten().map(|e| e.path()) {
                            if !d.is_dir() || !d.extension().is_some_and(|e| e.eq_ignore_ascii_case("data")) || d.with_extension("").is_file() {
                                continue;
                            }
                            let id = title.file_name().to_string_lossy().to_uppercase();
                            let known = games.iter().find(|g| format!("{:08X}", g.title_id) == id);
                            let name = known.map_or(format!("Failed install {id}"), |g| format!("{} (failed install)", g.name.split(" - ").next().unwrap()));
                            line("disc", &d.with_extension(""), &name, 0, "unfinished");
                        }
                    }
                    for g in games {
                        let media = format!("{:08X}", g.media_id);
                        let have = sums.iter().any(|s| s.media == media && s.file.starts_with(&g.file_stem()) && fs::metadata(out.join(&s.file)).is_ok_and(|m| m.len() == s.size));
                        let size = fs::read_dir(data_dir(&g.header)).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
                        line("disc", &g.header, &g.file_stem(), size, if have { "have" } else if finished(&g) { "new" } else { "unfinished" });
                    }
                }
                Err(e) => println!("@problem {e}"),
            }
        }
        // ISO files on the drive itself or in one of its folders
        let mut isos = vec![];
        for e in fs::read_dir(&root).into_iter().flatten().flatten() {
            let p = e.path();
            if is_iso(&p) {
                isos.push(p);
            } else if p.is_dir() {
                isos.extend(fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_iso(p)));
            }
        }
        isos.sort();
        for p in isos {
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let have = p.file_name().is_some_and(|n| fs::metadata(out.join(n)).is_ok_and(|m| m.len() == size));
            line("iso", &p, &p.file_stem().unwrap_or_default().to_string_lossy(), size, if have { "have" } else { "new" });
        }
    }
    Ok(())
}

/// A quick look, without reading the game: are all Data files there and complete?
fn finished(pkg: &Package) -> bool {
    let Ok(s) = Stream::open(pkg) else { return false };
    // Every Data file starts with a table that ends in the hash of the next file's table. The last one has none.
    let mut b = [0u8; 20];
    let (Some(mut first), Some(mut last)) = (s.files.first(), s.files.last()) else { return false };
    let mut table = vec![0u8; BLOCK as usize];
    first.read_exact(&mut table).is_ok()
        && sha(&table) == pkg.root_hash
        && last.seek(SeekFrom::Start(4060)).is_ok()
        && last.read_exact(&mut b).is_ok()
        && b == [0u8; 20]
}

fn load(path: &Path, out: &Path) -> Res<()> {
    if is_iso(path) {
        return copy_iso(path, out);
    }
    let dir = path.parent().ok_or("no such game")?;
    let (games, _) = scan(dir)?;
    let games: Vec<Package> = games.into_iter().filter(|g| g.header == path).collect();
    if games.is_empty() {
        return Err("the game is no longer on the USB drive".into());
    }
    if !finished(&games[0]) {
        return Err("the install on the USB drive is not finished. Delete it on the 360 and install the disc again".into());
    }
    convert_games(&games, &[], out)
}

fn copy_iso(path: &Path, out: &Path) -> Res<()> {
    let mut f = File::open(path).map_err(at(path))?;
    let size = f.metadata().map_err(at(path))?.len();
    walk_tree(
        &mut |off, len| {
            let mut b = vec![0u8; len];
            f.seek(SeekFrom::Start(off)).map_err(at(path))?;
            f.read_exact(&mut b).map_err(at(path))?;
            Ok(b)
        },
        size,
        0,
    )
    .map_err(|e| format!("this file is not a complete Xbox 360 game: {e}"))?;
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    if out.join(&name).exists() {
        return Err(format!("{name} is already on this PC"));
    }
    fs::create_dir_all(out).map_err(at(out))?;
    let free = free_space(out);
    if free < size + (64 << 20) {
        return Err(format!("there is not enough free space: it needs {}, only {} free", gb(size), gb(free)));
    }
    let part = out.join(format!("{name}.part"));
    println!("@part {}", part.display());
    let result = (|| {
        let mut o = File::create(&part).map_err(at(&part))?;
        f.seek(SeekFrom::Start(0)).map_err(at(path))?;
        let (mut h, mut done, mut buf) = (Sha1::new(), 0u64, vec![0u8; 1 << 20]);
        loop {
            let n = f.read(&mut buf).map_err(at(path))?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            o.write_all(&buf[..n]).map_err(at(&part))?;
            if done / SYNC != (done + n as u64) / SYNC {
                o.sync_data().map_err(at(&part))?;
            }
            done += n as u64;
            tick('w', done, size);
        }
        o.sync_all().map_err(at(&part))?;
        drop(o);
        let digest: [u8; 20] = h.finalize().into();
        if done != size || hash_from_disk(&part)? != (size, digest) {
            return Err("the copy is different from the original file".to_string());
        }
        fs::rename(&part, out.join(&name)).map_err(at(&part))?;
        add_sum(out, &name, size, &digest, "", "", "")
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn check(out: &Path) -> Res<()> {
    let sums = read_sums(out)?;
    if sums.is_empty() {
        return Err(format!("no checksum list in {}", out.display()));
    }
    let mut bad = 0;
    for s in &sums {
        let p = out.join(&s.file);
        let state = if !p.exists() {
            "missing".to_string()
        } else {
            match hash_from_disk(&p) {
                Ok((len, h)) if len == s.size && hex(&h) == s.sha1 => "OK".into(),
                Ok(_) => "DAMAGED".into(),
                Err(e) => e,
            }
        };
        if state != "OK" {
            bad += 1;
        }
        println!("{state:8} {}", s.file);
    }
    if bad > 0 {
        return Err(format!("{bad} of {} ISOs have a problem", sums.len()));
    }
    println!("All {} ISOs are intact.", sums.len());
    Ok(())
}
