//! The user's own files: Downloads, Screenshots, Screenshot, Pinned files
//! and Recent files.
//!
//! Only names, sizes and dates are read, and the pictures of screenshots.
//! Nothing runs between two readings: while one of the widgets can be seen,
//! the shared reading timer asks, and a folder is only listed again when
//! Windows says that it changed.
//!
//! The page never names a file to open: it sends back the id of one it was
//! told about. File names aren't logged.

#[cfg(windows)]
mod act;
#[cfg(windows)]
mod found;
pub mod pins;
#[cfg(windows)]
mod recent;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(windows)]
pub use act::{
    copy, dropped, open, open_folder, pick_folder, pick_picture, picture, pin_dropped, pin_picked,
    show, take_dropped, unpin,
};
#[cfg(windows)]
pub use found::{known, media_folders, own_folders, read, written_folders};

const MINUTE: i64 = 60_000;

/// What a widget asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Which {
    Downloads,
    Screenshots,
    Pinned,
    Recent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct File {
    pub path: PathBuf,
    pub folder: bool,
    pub bytes: u64,
    /// When it came, was opened or was last changed, by what the list is
    /// of; milliseconds since 1970.
    pub at: i64,
    /// The app that opens it, for a recent file.
    pub app: Option<String>,
    /// What a pinned folder holds.
    pub items: Option<usize>,
    /// It isn't there: moved, deleted, or on a drive that is away.
    pub gone: bool,
}

/// A download a browser is still writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coming {
    pub path: PathBuf,
    /// None while the browser hasn't given it a name.
    pub name: Option<String>,
    pub bytes: u64,
    /// Bytes a second.
    pub speed: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Files {
    pub list: Vec<File>,
    pub coming: Vec<Coming>,
    /// How many came today, and their size.
    pub today: usize,
    pub today_bytes: u64,
    /// The size of the whole folder, and whether all of it was counted.
    pub folder: Option<(u64, bool)>,
    /// Windows keeps no list of recent files, by the user's own setting.
    pub off: bool,
}

/// The rows a list gives: L shows four, and Pinned files scrolls.
const ROWS: usize = 5;

/// Files of a folder, the newest first.
fn newest(mut files: Vec<File>) -> Vec<File> {
    files.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.path.cmp(&b.path)));
    files
}

/// The list of a folder from everything in it, `midnight` being the start
/// of today.
fn listed(files: Vec<File>, coming: Vec<Coming>, midnight: i64) -> Files {
    let mut files = newest(files);
    let today: Vec<&File> = files.iter().filter(|file| file.at >= midnight).collect();
    let (count, bytes) = (today.len(), today.iter().map(|file| file.bytes).sum());
    files.truncate(ROWS);
    Files {
        list: files,
        coming,
        today: count,
        today_bytes: bytes,
        ..Files::default()
    }
}

/// The ends browsers give a file while they write it.
const PARTS: [&str; 5] = ["crdownload", "part", "partial", "opdownload", "download"];

fn is_part(path: &Path) -> bool {
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| PARTS.iter().any(|part| end.eq_ignore_ascii_case(part)))
}

/// The name a part will have; none for one a browser hasn't named yet
/// (Chrome's "Unconfirmed 1234", Firefox's random letters).
fn part_name(path: &Path, empty: &[PathBuf]) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    let firefox = path.extension().is_some_and(|end| end == "part");
    if firefox {
        // It keeps an empty file under the real name until the end.
        return match empty {
            [one] => Some(one.file_name()?.to_str()?.to_owned()),
            _ => None,
        };
    }
    let unnamed = stem
        .strip_prefix("Unconfirmed ")
        .is_some_and(|rest| rest.bytes().all(|letter| letter.is_ascii_digit()));
    (!unnamed).then(|| stem.to_owned())
}

/// How a part grew: when it was looked at, and its size then.
#[derive(Debug, Default)]
struct Growth(HashMap<PathBuf, Vec<(i64, u64)>>);

impl Growth {
    /// The speed is over the last ten seconds.
    const SPAN: i64 = 10_000;
    /// One that hasn't grown for this long was given up, or is paused.
    const STILL: i64 = 2 * MINUTE;

    /// Notes the size at `now` of a part last written at `written`: whether
    /// it still grows, and how fast.
    fn look(&mut self, path: &Path, bytes: u64, written: i64, now: i64) -> (bool, Option<u64>) {
        let seen = self.0.entry(path.to_path_buf()).or_default();
        // Kept apart from the speed: the last time it was another size.
        if seen.last().is_none_or(|(_, last)| *last != bytes) {
            let at = if seen.is_empty() {
                written.min(now)
            } else {
                now
            };
            seen.push((at, bytes));
        }
        let last = seen.last().map_or(now, |(at, _)| *at);
        if now - last > Self::STILL {
            return (false, None);
        }
        let old = seen
            .iter()
            .rposition(|(at, _)| now - at >= Self::SPAN)
            .unwrap_or(0);
        seen.drain(..old);
        let (from, had) = seen.first().copied().unwrap_or((now, bytes));
        let span = u64::try_from(now - from).unwrap_or(0);
        let speed =
            (seen.len() > 1 && span >= 1_000).then(|| (bytes - had.min(bytes)) * 1000 / span);
        (true, speed.filter(|speed| *speed > 0))
    }

    fn keep(&mut self, there: &[PathBuf]) {
        self.0.retain(|path, _| there.contains(path));
    }
}

/// The size of everything in `dir`, looking at no more than `most` files;
/// and whether that was all. Links to other places aren't followed.
fn whole(dir: &Path, most: usize) -> (u64, bool) {
    let mut left = vec![dir.to_path_buf()];
    let (mut bytes, mut seen) = (0_u64, 0);
    while let Some(dir) = left.pop() {
        let Ok(files) = std::fs::read_dir(dir) else {
            continue;
        };
        for file in files.flatten() {
            seen += 1;
            if seen > most {
                return (bytes, false);
            }
            // Of the link itself, not of what it points to.
            let Ok(data) = file.metadata() else { continue };
            if data.is_dir() {
                left.push(file.path());
            } else if data.is_file() {
                bytes += data.len();
            }
        }
    }
    (bytes, true)
}

/// Files that run something when they are opened: from Downloads they are
/// shown in their folder instead.
const PROGRAMS: [&str; 24] = [
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "bat",
    "cmd",
    "com",
    "ps1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "hta",
    "scr",
    "reg",
    "lnk",
    "url",
    "jar",
    "cpl",
];

pub fn is_program(path: &Path) -> bool {
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| PROGRAMS.iter().any(|one| end.eq_ignore_ascii_case(one)))
}

/// Whether a recent file is one of the user's own: in their profile, but
/// not among what apps keep there, or in one of their folders, which may be
/// on another drive.
fn is_own(path: &Path, profile: &Path, folders: &[PathBuf]) -> bool {
    let small = |path: &Path| path.to_string_lossy().to_lowercase();
    let path = small(path);
    let within = |folder: &Path| {
        path.strip_prefix(small(folder).trim_end_matches('\\'))
            .and_then(|rest| rest.strip_prefix('\\'))
            .filter(|rest| !rest.is_empty())
            .map(str::to_owned)
    };
    within(profile).is_some_and(|rest| !rest.starts_with("appdata\\"))
        || folders.iter().any(|folder| within(folder).is_some())
}

pub fn ms(at: std::io::Result<SystemTime>) -> i64 {
    at.ok()
        .and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may fail here")]
mod tests {
    use super::*;

    fn file(name: &str, at: i64, bytes: u64) -> File {
        File {
            path: name.into(),
            at,
            bytes,
            ..File::default()
        }
    }

    #[test]
    fn a_folder_lists_the_newest_and_counts_today() {
        let files = (0..8).map(|n| file(&format!("{n}.pdf"), n, 10)).collect();
        let list = listed(files, Vec::new(), 5);
        assert_eq!((list.today, list.today_bytes), (3, 30));
        let names: Vec<_> = list.list.iter().map(|one| one.at).collect();
        assert_eq!(names, [7, 6, 5, 4, 3]);
    }

    #[test]
    fn a_part_has_the_name_it_will_get() {
        let name = |path: &str, empty: &[&str]| {
            let empty: Vec<_> = empty.iter().map(PathBuf::from).collect();
            part_name(Path::new(path), &empty)
        };
        assert!(is_part(Path::new("photos.zip.crdownload")));
        assert!(!is_part(Path::new("photos.zip")));
        assert_eq!(
            name("photos.zip.crdownload", &[]).as_deref(),
            Some("photos.zip")
        );
        assert_eq!(name("Unconfirmed 58213.crdownload", &[]), None);
        assert_eq!(
            name("Unconfirmed plans.pdf.crdownload", &[]).as_deref(),
            Some("Unconfirmed plans.pdf")
        );
        assert_eq!(
            name("aX3dQ9.zip.part", &["photos.zip"]).as_deref(),
            Some("photos.zip")
        );
        assert_eq!(name("aX3dQ9.zip.part", &["a.zip", "b.zip"]), None);
    }

    #[test]
    fn the_speed_is_that_of_the_last_seconds() {
        let mut growth = Growth::default();
        let path = Path::new("a.part");
        assert_eq!(growth.look(path, 100, 0, 0), (true, None));
        assert_eq!(growth.look(path, 4_100, 2_000, 2_000), (true, Some(2_000)));
        for second in 3..=20 {
            growth.look(
                path,
                4_100 + (second - 2) * 500,
                0,
                i64::try_from(second).unwrap() * 1000,
            );
        }
        assert_eq!(growth.look(path, 13_600, 0, 21_000), (true, Some(500)));
        // It stands still: no speed after ten seconds, gone after two minutes.
        assert_eq!(growth.look(path, 13_600, 0, 60_000), (true, None));
        assert_eq!(growth.look(path, 13_600, 0, 200_000), (false, None));
        // It goes on.
        assert!(growth.look(path, 14_000, 0, 201_000).0);
        // One left behind by a browser long ago never shows.
        assert_eq!(
            growth.look(Path::new("old.part"), 9, 0, 9_000_000),
            (false, None)
        );
        growth.keep(&[]);
        assert!(growth.0.is_empty());
    }

    #[test]
    fn a_folder_is_counted_up_to_a_point() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("in")).unwrap();
        std::fs::write(dir.path().join("a"), [0; 10]).unwrap();
        std::fs::write(dir.path().join("in/b"), [0; 5]).unwrap();
        assert_eq!(whole(dir.path(), 10), (15, true));
        assert!(!whole(dir.path(), 1).1);
        assert_eq!(whole(&dir.path().join("none"), 1), (0, true));
    }

    #[test]
    fn programs_are_known_by_their_ending() {
        assert!(is_program(Path::new("setup.EXE")));
        assert!(!is_program(Path::new("exe.pdf")));
        assert!(!is_program(Path::new("exe")));
    }

    #[test]
    fn only_files_from_the_users_folders_are_own() {
        let mut folders = Vec::new();
        let own = |path: &str, folders: &[PathBuf]| {
            is_own(Path::new(path), Path::new("C:\\Users\\sam"), folders)
        };
        assert!(own("c:\\users\\Sam\\Documents\\a.docx", &folders));
        assert!(!own("C:\\Users\\sam\\AppData\\Local\\a.log", &folders));
        assert!(!own("C:\\Users\\samuel\\a.docx", &folders));
        assert!(!own("D:\\a.docx", &folders));
        assert!(!own("C:\\Users\\sam", &folders));
        // KD-167: Documents on another drive, OneDrive too, and a whole
        // drive as Pictures.
        folders.extend(["D:\\Dokumente", "E:\\OneDrive\\", "P:\\"].map(PathBuf::from));
        for path in [
            "d:\\dokumente\\Übersicht.xlsx",
            "E:\\OneDrive\\a\\b.pdf",
            "P:\\2026\\a.jpg",
        ] {
            assert!(own(path, &folders), "{path}");
        }
        for path in [
            "D:\\Dokumente alt\\a.docx",
            "D:\\Games\\a.log",
            "D:\\Dokumente",
        ] {
            assert!(!own(path, &folders), "{path}");
        }
    }
}
