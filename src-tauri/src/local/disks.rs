//! The PC's drives and what fills the main one, for the Disk space widget.
//! The free space is a question Windows answers at once. What fills the
//! drive is counted from the folders that hold apps, photos and videos:
//! only names of folders and sizes are read, no file is opened, and it
//! runs only for a widget that shows it, slowly and out of the way.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// A drive in the PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// "C:"
    pub letter: String,
    /// The name the user gave it, or empty.
    pub name: String,
    pub free: u64,
    pub size: u64,
    /// Windows is on this one.
    pub main: bool,
}

/// What the folders on the main drive hold, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contents {
    pub apps: u64,
    pub media: u64,
}

/// Works this long, then rests the other: about a fifth of one core.
const WORK: Duration = Duration::from_millis(10);
const REST: Duration = Duration::from_millis(40);

/// Paths that are inside another one of the list are counted with it.
fn outermost(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort();
    let mut kept: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !kept.iter().any(|outer| path.starts_with(outer)) {
            kept.push(path);
        }
    }
    kept
}

/// The size of everything under `roots`, without the folders in `except`
/// and without following links to elsewhere. `pause` is called after every
/// [`WORK`]; it says whether to go on.
fn size_under(
    roots: &[PathBuf],
    except: &[PathBuf],
    mut pause: impl FnMut() -> bool,
) -> Option<u64> {
    let mut sum = 0_u64;
    let mut folders: Vec<PathBuf> = roots.to_vec();
    let mut started = std::time::Instant::now();
    while let Some(folder) = folders.pop() {
        if except.contains(&folder) {
            continue;
        }
        // A folder this user may not read is left out.
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            // On Windows this comes with the list: no file is opened.
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if about.is_symlink() || only_online(&about) {
                continue;
            }
            if about.is_dir() {
                folders.push(entry.path());
            } else {
                sum = sum.saturating_add(about.len());
            }
            if started.elapsed() >= WORK {
                if !pause() {
                    return None;
                }
                started = std::time::Instant::now();
            }
        }
    }
    Some(sum)
}

/// `OneDrive` shows files that are not on this PC: they take no room, and
/// looking into such a folder would fetch it.
#[cfg(windows)]
fn only_online(about: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// `FILE_ATTRIBUTE_OFFLINE`, `_RECALL_ON_OPEN` and
    /// `_RECALL_ON_DATA_ACCESS`.
    const ELSEWHERE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    about.file_attributes() & ELSEWHERE != 0
}

#[cfg(not(windows))]
fn only_online(_: &std::fs::Metadata) -> bool {
    false
}

/// The folders on `drive` out of a list that may be on any.
fn on_drive(paths: Vec<PathBuf>, drive: &Path) -> Vec<PathBuf> {
    outermost(
        paths
            .into_iter()
            .filter(|path| path.starts_with(drive))
            .collect(),
    )
}

#[cfg(windows)]
pub use system::{bin, contents, read};

#[cfg(windows)]
mod system {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    use std::sync::{Mutex, PoisonError};

    use tracing::{debug, warn};
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_Pictures, FOLDERID_ProgramData, FOLDERID_ProgramFiles,
        FOLDERID_ProgramFilesX86, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    };
    use windows::core::{GUID, HSTRING};

    use super::{Contents, Disk, REST, on_drive, size_under};
    use crate::local::com::Com;
    use crate::local::ring::now;

    /// `DRIVE_FIXED`: built in, or a big external one.
    const FIXED: u32 = 3;
    /// Counted again after this long.
    const COUNT_EVERY: i64 = 6 * 3_600_000;
    /// The count stops once no widget has asked for this long.
    const WANTED: i64 = 90_000;

    /// "C:\", where Windows is.
    fn main_drive() -> String {
        std::env::var("SystemDrive").map_or_else(|_| "C:\\".to_owned(), |drive| drive + "\\")
    }

    /// The drives, Windows' own first.
    pub fn read() -> Vec<Disk> {
        // SAFETY: takes no arguments.
        let present = unsafe { GetLogicalDrives() };
        let main = main_drive();
        let mut disks: Vec<Disk> = ('A'..='Z')
            .enumerate()
            .filter(|(bit, _)| present & (1 << bit) != 0)
            .filter_map(|(_, letter)| disk(&format!("{letter}:\\"), &main))
            .collect();
        disks.sort_by_key(|disk| !disk.main);
        disks
    }

    fn disk(root: &str, main: &str) -> Option<Disk> {
        let path = HSTRING::from(root);
        // SAFETY: a string that outlives the call.
        if unsafe { GetDriveTypeW(&path) } != FIXED {
            return None;
        }
        let (mut free, mut size) = (0, 0);
        // SAFETY: a string and two locals, all outliving the call. A locked
        // drive answers with an error.
        unsafe { GetDiskFreeSpaceExW(&path, Some(&raw mut free), Some(&raw mut size), None) }
            .ok()?;
        let mut name = [0_u16; 64];
        // SAFETY: a string and room for the name.
        let named =
            unsafe { GetVolumeInformationW(&path, Some(&mut name), None, None, None, None) };
        let end = name.iter().position(|unit| *unit == 0).unwrap_or(0);
        Some(Disk {
            letter: root.trim_end_matches('\\').to_owned(),
            name: named.map_or_else(
                |_| String::new(),
                |()| String::from_utf16_lossy(&name[..end]),
            ),
            free,
            size,
            main: root.eq_ignore_ascii_case(main),
        })
    }

    /// What the Recycle Bin holds, on every drive.
    pub fn bin() -> Option<u64> {
        let _com = Com::enter();
        kaleo_core::win::recycle_bin::totals().map(|(bytes, _)| bytes)
    }

    static COUNTED: Mutex<Option<(i64, Contents)>> = Mutex::new(None);
    static COUNTING: AtomicBool = AtomicBool::new(false);
    static ASKED: AtomicI64 = AtomicI64::new(0);

    /// What fills Windows' drive, or none until it is counted once. Asking
    /// starts the count, which takes a minute or so.
    pub fn contents() -> Option<Contents> {
        let at = now();
        ASKED.store(at, Ordering::Relaxed);
        let counted = *COUNTED.lock().unwrap_or_else(PoisonError::into_inner);
        let due = counted.is_none_or(|(counted, _)| !(0..COUNT_EVERY).contains(&(at - counted)));
        if due && !COUNTING.swap(true, Ordering::AcqRel) {
            let started = std::thread::Builder::new()
                .name("disk-count".into())
                .spawn(|| {
                    if let Some(contents) = count() {
                        debug!("disks: counted");
                        *COUNTED.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some((now(), contents));
                    }
                    COUNTING.store(false, Ordering::Release);
                });
            if let Err(err) = started {
                warn!(%err, "disks: no thread to count on");
                COUNTING.store(false, Ordering::Release);
            }
        }
        counted.map(|(_, contents)| contents)
    }

    fn count() -> Option<Contents> {
        // The disk answers everyone else first. The thread ends after this.
        // SAFETY: takes no arguments; this handle needs no closing.
        let thread = unsafe { GetCurrentThread() };
        // SAFETY: this thread's own handle.
        let _ = unsafe { SetThreadPriority(thread, THREAD_MODE_BACKGROUND_BEGIN) };
        let drive = PathBuf::from(main_drive());
        let pause = || {
            std::thread::sleep(REST);
            (0..WANTED).contains(&(now() - ASKED.load(Ordering::Relaxed)))
        };
        let media = on_drive(
            [folder(&FOLDERID_Pictures), folder(&FOLDERID_Videos)]
                .into_iter()
                .flatten()
                .collect(),
            &drive,
        );
        let local = folder(&FOLDERID_LocalAppData);
        let apps = on_drive(
            [
                folder(&FOLDERID_ProgramFiles),
                folder(&FOLDERID_ProgramFilesX86),
                folder(&FOLDERID_ProgramData),
                local.as_ref().map(|local| local.join("Programs")),
                local.as_ref().map(|local| local.join("Packages")),
                // Games that install outside the usual folders.
                Some(drive.join("SteamLibrary")),
                Some(drive.join("XboxGames")),
                Some(drive.join("Riot Games")),
                Some(drive.join("Epic Games")),
            ]
            .into_iter()
            .flatten()
            .collect(),
            &drive,
        );
        Some(Contents {
            media: size_under(&media, &[], pause)?,
            // A photo library inside an app's folder counts once.
            apps: size_under(&apps, &media, pause)?,
        })
    }

    fn folder(id: &GUID) -> Option<PathBuf> {
        // SAFETY: a constant's address; the answer is freed below.
        let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
        // SAFETY: a string Windows made, ended with a zero.
        let text = unsafe { path.to_string() };
        // SAFETY: made for this call by Windows, freed once.
        unsafe { CoTaskMemFree(Some(path.as_ptr().cast())) };
        text.ok().map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_folder_inside_another_counts_once() {
        assert_eq!(
            outermost(paths(&["/d/videos/films", "/d/videos", "/d/videos2"])),
            paths(&["/d/videos", "/d/videos2"])
        );
    }

    #[test]
    fn only_the_folders_on_the_drive_count() {
        assert_eq!(
            on_drive(paths(&["/c/pictures", "/d/videos"]), Path::new("/c")),
            paths(&["/c/pictures"])
        );
    }

    #[test]
    fn sizes_add_up_without_links_and_left_out_folders() {
        let dir = std::env::temp_dir().join(format!("kaleo-disks-{}", std::process::id()));
        let inner = dir.join("a").join("b");
        let out = dir.join("photos");
        std::fs::create_dir_all(&inner).unwrap_or_default();
        std::fs::create_dir_all(&out).unwrap_or_default();
        for (path, size) in [
            (dir.join("one"), 1000),
            (inner.join("two"), 200),
            (out.join("three"), 30),
        ] {
            std::fs::write(path, vec![0; size]).unwrap_or_default();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&dir, inner.join("round")).unwrap_or_default();
        let all = size_under(std::slice::from_ref(&dir), &[], || true);
        let some = size_under(std::slice::from_ref(&dir), &[out], || true);
        std::fs::remove_dir_all(&dir).unwrap_or_default();
        assert_eq!((all, some), (Some(1230), Some(1200)));
    }
}
