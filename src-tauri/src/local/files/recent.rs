//! The files opened last, from the list Windows itself keeps for the Start
//! menu and File Explorer (a shortcut to each, in `Recent`).

use std::path::PathBuf;
use std::time::SystemTime;

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, FOLDERID_OneDrive, FOLDERID_Profile,
    FOLDERID_Recent, IShellLinkW, SLGP_RAWPATH, ShellLink,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::found::{is_away, known, own_folders};
use super::{File, Files, ROWS, is_own, ms};
use crate::local::com::Com;
use crate::local::registry::{HKEY_CURRENT_USER, number};

/// The shortcuts looked at, the newest first, until `ROWS` are the user's.
const LOOKED: usize = 40;
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

pub fn folder() -> Option<PathBuf> {
    known(&FOLDERID_Recent)
}

pub fn read() -> Files {
    let off = number(HKEY_CURRENT_USER, EXPLORER, "Start_TrackDocs") == Some(0);
    let (Some(dir), Some(profile)) = (folder(), known(&FOLDERID_Profile)) else {
        return Files::default();
    };
    // Those moved to another drive or into OneDrive (KD-167). One on the
    // network is left out: nothing here waits for another PC.
    let mut own = own_folders();
    own.extend(known(&FOLDERID_OneDrive));
    own.retain(|folder| !is_away(folder));
    let mut links: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|file| file.path().extension().is_some_and(|end| end == "lnk"))
        .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.path())))
        .collect();
    links.sort_by(|a, b| b.cmp(a));
    let _com = Com::enter();
    let mut files: Vec<File> = Vec::new();
    for (at, link) in links.into_iter().take(LOOKED) {
        let Some(path) = target(&link) else { continue };
        if !is_own(&path, &profile, &own) || files.iter().any(|one| one.path == path) {
            continue;
        }
        let Ok(data) = path.metadata() else { continue };
        files.push(File {
            folder: data.is_dir(),
            bytes: data.len(),
            at: ms(Ok(at)),
            app: if data.is_dir() {
                Some("Explorer".to_owned())
            } else {
                app(&path)
            },
            path,
            ..File::default()
        });
        if files.len() == ROWS {
            break;
        }
    }
    Files {
        off: off && files.is_empty(),
        list: files,
        ..Files::default()
    }
}

/// Where a shortcut points, as it is written in it: nothing is searched.
fn target(link: &std::path::Path) -> Option<PathBuf> {
    // SAFETY: plain creation on a thread with COM.
    let shortcut: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let file: IPersistFile = shortcut.cast().ok()?;
    let name = HSTRING::from(link.as_os_str());
    // SAFETY: a string that outlives the call.
    unsafe { file.Load(PCWSTR(name.as_ptr()), STGM_READ) }.ok()?;
    let mut path = [0_u16; MAX_PATH as usize];
    // SAFETY: a buffer that outlives the call; no find data is asked for.
    unsafe {
        shortcut.GetPath(
            &mut path,
            std::ptr::null_mut(),
            u32::try_from(SLGP_RAWPATH.0).ok()?,
        )
    }
    .ok()?;
    Some(PathBuf::from(till_zero(&path))).filter(|path| path.is_absolute())
}

/// The app that opens files like this one: "Word", "Photos".
fn app(path: &std::path::Path) -> Option<String> {
    let end = HSTRING::from(format!(".{}", path.extension()?.to_string_lossy()));
    let mut name = [0_u16; 128];
    let mut length = 128;
    // SAFETY: a string and a buffer of the length given, which outlive the
    // call.
    unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_FRIENDLYAPPNAME,
            &end,
            None,
            Some(PWSTR(name.as_mut_ptr())),
            &raw mut length,
        )
    }
    .ok()
    .ok()?;
    Some(till_zero(&name)).filter(|name| !name.is_empty())
}

fn till_zero(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(text.get(..end).unwrap_or_default())
}
