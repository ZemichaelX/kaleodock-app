//! Reads the folders. A listing is kept until the folder changes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use kaleo_core::outside;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_AppCaptures, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
    FOLDERID_Pictures, FOLDERID_Screenshots, FOLDERID_Videos, KF_FLAG_DEFAULT,
    SHGetKnownFolderPath,
};
use windows::core::{GUID, HSTRING};

use super::{Coming, File, Files, Growth, MINUTE, Which, is_part, listed, ms, part_name, whole};
use super::{pins, recent};
use crate::local::ring;

/// A folder that didn't change is still listed again after this long.
const AGAIN: i64 = 5 * MINUTE;
/// Pinned files are looked at this often: they can be on a drive that
/// answers slowly.
const PINS: i64 = 30_000;
/// The whole folder is counted this often, and up to this many files.
const COUNT: i64 = 10 * MINUTE;
const COUNTED: usize = 50_000;
/// By then a new file is written.
const WRITTEN: i64 = 10_000;

struct Kept {
    at: i64,
    /// When the folders last changed, or how often the pins did; and the
    /// day it was read on.
    stamp: (Vec<i64>, i64),
    files: Files,
}

#[derive(Default)]
struct State {
    kept: HashMap<Which, Kept>,
    /// Folder sizes, and when they were last asked for.
    sizes: HashMap<Which, (i64, Option<(u64, bool)>)>,
    growth: Growth,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One of the user's folders, wherever they moved it to.
pub fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: a static id; the string is ours to free.
    let raw = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
    // SAFETY: a string from Windows, which ends with a zero.
    let path = unsafe { raw.to_string() }.ok();
    // SAFETY: made by COM for us, freed once.
    unsafe { CoTaskMemFree(Some(raw.0.cast_const().cast())) };
    path.map(PathBuf::from)
}

/// The user's folders of what they wrote, made or fetched.
pub fn written_folders() -> Vec<PathBuf> {
    [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads]
        .into_iter()
        .filter_map(known)
        .collect()
}

/// Those a camera or a player fills.
pub fn media_folders() -> Vec<PathBuf> {
    [&FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos]
        .into_iter()
        .filter_map(known)
        .collect()
}

/// The folders Windows keeps the user's own files in, wherever they or
/// `OneDrive` moved them to.
pub fn own_folders() -> Vec<PathBuf> {
    let mut all = written_folders();
    all.extend(media_folders());
    all
}

/// Whether `folder` is on another PC: asking for a file there can wait for
/// the network.
pub fn is_away(folder: &Path) -> bool {
    /// `GetDriveTypeW`: a drive letter for a folder on the network.
    const REMOTE: u32 = 4;
    let Some(drive) = folder.ancestors().last() else {
        return true;
    };
    let drive = HSTRING::from(drive.as_os_str());
    // SAFETY: a string that outlives the call.
    drive.to_string_lossy().starts_with(r"\\") || unsafe { GetDriveTypeW(&drive) } == REMOTE
}

/// The folders a list is made of. Game Bar keeps its screenshots with its
/// recordings.
pub fn folders(which: Which) -> Vec<PathBuf> {
    match which {
        Which::Downloads => known(&FOLDERID_Downloads).into_iter().collect(),
        Which::Screenshots => [known(&FOLDERID_Screenshots), known(&FOLDERID_AppCaptures)]
            .into_iter()
            .flatten()
            .collect(),
        Which::Recent => recent::folder().into_iter().collect(),
        Which::Pinned => Vec::new(),
    }
}

/// What a widget shows; with `count` the size of the whole folder too.
/// `midnight` is the start of today where the user is.
pub fn read(which: Which, count: bool, midnight: i64) -> Files {
    let now = ring::now();
    let folders = folders(which);
    // Read before the list is, so that a change on the way is seen.
    let changed = if which == Which::Pinned {
        vec![pins::changes()]
    } else {
        folders
            .iter()
            .map(|dir| ms(dir.metadata().and_then(|data| data.modified())))
            .collect()
    };
    let stamp = (changed, midnight);
    let mut held = state();
    let state = held.get_or_insert_default();
    let again = if which == Which::Pinned { PINS } else { AGAIN };
    let fresh = state
        .kept
        .get(&which)
        .filter(|kept| kept.stamp == stamp && (now - kept.at).abs() < again)
        // A file that had just come may not have been all there.
        .filter(|kept| {
            let newest = kept.files.list.first();
            which == Which::Pinned || newest.is_none_or(|file| kept.at - file.at > WRITTEN)
        });
    let mut files = if let Some(kept) = fresh {
        kept.files.clone()
    } else {
        // Without the lock: a drive may take its time.
        drop(held);
        let files = match which {
            Which::Downloads => downloads(&folders, midnight),
            Which::Screenshots => screenshots(&folders, midnight),
            Which::Pinned => Files {
                list: pins::all().iter().map(|path| pinned(path)).collect(),
                ..Files::default()
            },
            Which::Recent => recent::read(),
        };
        held = self::state();
        let kept = Kept {
            at: now,
            stamp,
            files: files.clone(),
        };
        held.get_or_insert_default().kept.insert(which, kept);
        files
    };
    let state = held.get_or_insert_default();
    if which == Which::Downloads {
        grow(&mut files, &mut state.growth, now);
    }
    if count {
        let known = state.sizes.get(&which).copied();
        files.folder = known.and_then(|(_, size)| size);
        if known.is_none_or(|(at, _)| (now - at).abs() >= COUNT) {
            // At once, so that the next reading doesn't start another.
            state.sizes.insert(which, (now, files.folder));
            // It may take a while: the list doesn't wait for it.
            std::thread::spawn(move || {
                let size = folders.first().map(|dir| whole(dir, COUNTED));
                let mut state = self::state();
                state
                    .get_or_insert_default()
                    .sizes
                    .insert(which, (now, size));
            });
        }
    }
    files
}

/// The parts as they are now: the listing is older than they are.
fn grow(files: &mut Files, growth: &mut Growth, now: i64) {
    let there: Vec<PathBuf> = files.coming.iter().map(|part| part.path.clone()).collect();
    growth.keep(&there);
    files.coming.retain_mut(|part| {
        // Of the file itself: a folder's listing is late with sizes.
        let Ok(data) = part.path.metadata() else {
            return false;
        };
        part.bytes = data.len();
        let (grows, speed) = growth.look(&part.path, part.bytes, ms(data.modified()), now);
        part.speed = speed;
        grows
    });
}

/// The entries of `dir` a person sees: no hidden or system files.
fn entries(dir: &Path) -> Vec<(PathBuf, std::fs::Metadata)> {
    use std::os::windows::fs::MetadataExt;

    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|file| Some((file.path(), file.metadata().ok()?)))
        .filter(|(_, data)| data.file_attributes() & HIDDEN_OR_SYSTEM == 0)
        .collect()
}

fn downloads(folders: &[PathBuf], midnight: i64) -> Files {
    let all: Vec<_> = folders.iter().flat_map(|dir| entries(dir)).collect();
    let (parts, done): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|(path, data)| data.is_file() && is_part(path));
    let empty: Vec<PathBuf> = done
        .iter()
        .filter(|(_, data)| !parts.is_empty() && data.is_file() && data.len() == 0)
        .map(|(path, _)| path.clone())
        .collect();
    let coming = parts
        .into_iter()
        .map(|(path, _)| Coming {
            name: part_name(&path, &empty).map(outside::words),
            path,
            bytes: 0,
            speed: None,
        })
        .collect();
    let files = done
        .into_iter()
        .filter(|(path, _)| !empty.contains(path))
        .map(|(path, data)| File {
            path,
            folder: data.is_dir(),
            bytes: if data.is_dir() { 0 } else { data.len() },
            at: ms(data.created()),
            ..File::default()
        })
        .collect();
    listed(files, coming, midnight)
}

fn screenshots(folders: &[PathBuf], midnight: i64) -> Files {
    let files = folders
        .iter()
        .flat_map(|dir| entries(dir))
        .filter(|(path, data)| {
            data.is_file()
                && path.extension().is_some_and(|end| {
                    ["png", "jpg", "jpeg", "jxr"]
                        .iter()
                        .any(|one| end.eq_ignore_ascii_case(one))
                })
        })
        .map(|(path, data)| File {
            path,
            bytes: data.len(),
            at: ms(data.created()),
            ..File::default()
        })
        .collect();
    listed(files, Vec::new(), midnight)
}

fn pinned(path: &Path) -> File {
    let path = path.to_path_buf();
    match path.metadata() {
        Ok(data) => File {
            folder: data.is_dir(),
            bytes: data.len(),
            at: ms(data.modified()),
            items: data.is_dir().then(|| entries(&path).len()),
            path,
            ..File::default()
        },
        Err(_) => File {
            path,
            gone: true,
            ..File::default()
        },
    }
}
