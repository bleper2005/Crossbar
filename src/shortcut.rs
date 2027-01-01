//! A shortcut on the desktop that starts one game, with its cover as the icon.
use crate::{pics, profile, saves};
use std::{fs, io::{Error, Result}, path::{Path, PathBuf}};
use windows::{Win32::{System::Com::*, UI::Shell::*}, core::{HSTRING, Interface}};

/// An .ico file with one picture of 256 x 256 in it.
fn icon(png: &[u8]) -> Vec<u8> { let mut v = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0]; v.extend((png.len() as u32).to_le_bytes()); v.extend(22u32.to_le_bytes()); v.extend(png); v }
fn desktop() -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s.map(PathBuf::from) } }
/// to = another folder instead of the desktop, for tests. Call it in a thread of its own.
pub fn make(program: &Path, home: &Path, iso: &Path, name: &str, to: Option<PathBuf>) -> Result<PathBuf> {
    let to = to.or_else(desktop).ok_or_else(|| Error::other("the desktop was not found"))?; let n = saves::tidy(name);
    let ico = pics::artwork(home, iso).0.and_then(|c| { let d = home.join("Covers").join("Icons"); let p = d.join(format!("{n}.ico")); fs::create_dir_all(&d).ok()?; fs::write(&p, icon(&profile::png(&profile::square(&c, 256)))).ok()?; Some(p) }).unwrap_or_else(|| program.into());
    // never over a file that someone else put there
    let mut p = to.join(format!("{n}.lnk")); if p.exists() { p = to.join(format!("{n} (Crossbar).lnk")); }
    let e = |e: windows::core::Error| Error::other(e.message());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        l.SetPath(&HSTRING::from(program)).map_err(e)?; l.SetArguments(&HSTRING::from(format!("--start \"{}\"", iso.display()))).map_err(e)?; l.SetWorkingDirectory(&HSTRING::from(program.parent().unwrap_or(program))).map_err(e)?;
        l.SetIconLocation(&HSTRING::from(ico.as_path()), 0).map_err(e)?; l.SetDescription(&HSTRING::from("Starts this game in Crossbar")).map_err(e)?; l.cast::<IPersistFile>().map_err(e)?.Save(&HSTRING::from(p.as_path()), true).map_err(e)?;
    } Ok(p)
}
