//! The File shelf (Figma "File shelf" 930:41220 and "File shelf flyout"
//! 932:41930): files parked for later. Drag files onto it, they wait
//! there, and you drag them out into any app.
//!
//! It keeps **links** to the files, never copies: a path and when it was
//! parked, in one small file on this PC, kept across restarts until
//! cleared. A file that was moved or deleted shows as missing. A file is
//! never opened or read: only its size and whether it is still there.
//!
//! This file is the rule, with no Windows in it, so it is tested on any
//! OS. Paths are Windows paths and are taken apart by hand, so the words
//! come out the same wherever the tests run.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::kept::KeptFile;
use crate::outside;

/// The shelf holds at most this many: parking more lets the oldest go.
pub const MAX: usize = 100;
/// A path longer than this is not a file's.
const PATH_MAX: usize = 32_000;
/// The version of the saved file.
const VERSION: u32 = 1;

/// One parked file: its link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The full path, as Windows gave it.
    pub path: String,
    /// When it was parked, ms since 1970.
    pub added_ms: u64,
}

/// What is on the shelf, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    entries: Vec<Entry>,
    /// How many of the oldest links the last parking took off to stay
    /// within [`MAX`]. None after any other change, and never saved: the
    /// shelf says it once, when it happens (KD-308).
    made_room: usize,
    /// How many of the files of that parking itself found no room: more
    /// than [`MAX`] were parked at once.
    not_fit: usize,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    v: u32,
    files: Vec<Entry>,
}

/// Whether `path` is a full Windows path: a drive ("C:\...") or a share
/// ("\\server\share\..."), with nothing in it that a path can't hold.
#[must_use]
pub fn is_full_path(path: &str) -> bool {
    if path.len() > PATH_MAX
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return false;
    }
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
        && !path[2..].contains(':');
    let share = path.starts_with(r"\\")
        && !path.starts_with(r"\\?\")
        && !path.starts_with(r"\\.\")
        && path[2..]
            .split('\\')
            .filter(|part| !part.is_empty())
            .count()
            >= 2
        && !path.contains(':');
    drive || share
}

/// The same file, however its path is written: Windows ignores case and
/// takes either slash.
fn key(path: &str) -> String {
    path.trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_lowercase()
}

impl Shelf {
    /// Parks `paths`, the first on top. One already there moves to the
    /// top instead of showing twice. What is not a full path is left out.
    /// Returns how many are new.
    pub fn add<'a>(&mut self, paths: impl IntoIterator<Item = &'a str>, now_ms: u64) -> usize {
        let mut new = 0;
        let mut top = Vec::new();
        for path in paths {
            if !is_full_path(path)
                || top
                    .iter()
                    .any(|entry: &Entry| key(&entry.path) == key(path))
            {
                continue;
            }
            let before = self.entries.len();
            self.entries.retain(|entry| key(&entry.path) != key(path));
            if self.entries.len() == before {
                new += 1;
            }
            top.push(Entry {
                path: path.to_owned(),
                added_ms: now_ms,
            });
        }
        // Past the limit the oldest links go. Not without a word: the
        // shelf says how many (`made_room_words`).
        let (parked, held) = (top.len(), self.entries.len());
        top.append(&mut self.entries);
        self.not_fit = parked.saturating_sub(MAX);
        self.made_room = (parked + held).saturating_sub(MAX) - self.not_fit;
        top.truncate(MAX);
        self.entries = top;
        new
    }

    /// How many of the oldest links the last parking took off to make
    /// room.
    #[must_use]
    pub const fn made_room(&self) -> usize {
        self.made_room
    }

    /// How many files of the last parking itself found no room.
    #[must_use]
    pub const fn not_fit(&self) -> usize {
        self.not_fit
    }

    /// Takes one off the shelf. The file itself is never touched.
    pub fn remove(&mut self, path: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| key(&entry.path) != key(path));
        let removed = self.entries.len() != before;
        if removed {
            self.made_room = 0;
            self.not_fit = 0;
        }
        removed
    }

    /// Clear all.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.made_room = 0;
        self.not_fit = 0;
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Whether `path` is on the shelf: only those may be dragged out.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| key(&entry.path) == key(path))
    }

    /// The shelf as it is saved.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(&Saved {
            v: VERSION,
            files: self.entries.clone(),
        })
        .unwrap_or_else(|_| String::from("{\"v\":1,\"files\":[]}"))
    }

    /// The shelf from its saved file. A file that is damaged, from a
    /// newer version, or holds what is not a full path gives what can be
    /// read of it, never an error: an empty shelf is always a safe start.
    /// Such a start must not be saved over the file: see [`loaded`].
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        Self::read_json(text).unwrap_or_default()
    }

    /// The shelf from its saved file, or `None` if the text is not a
    /// shelf this build can read: damaged, or from another version.
    #[must_use]
    pub fn read_json(text: &str) -> Option<Self> {
        let saved = serde_json::from_str::<Saved>(text).ok()?;
        if saved.v != VERSION {
            return None;
        }
        Some(Self::from_saved(saved))
    }

    fn from_saved(saved: Saved) -> Self {
        let mut entries: Vec<Entry> = Vec::new();
        for entry in saved.files {
            if is_full_path(&entry.path)
                && !entries
                    .iter()
                    .any(|kept| key(&kept.path) == key(&entry.path))
            {
                entries.push(entry);
            }
        }
        entries.truncate(MAX);
        Self {
            entries,
            made_room: 0,
            not_fit: 0,
        }
    }

    /// The saved shelf, read late, with what was parked while it could
    /// not be read: the saved links keep their places and the new ones go
    /// on top, as if they had been parked on it.
    #[must_use]
    pub fn joined(mut self, parked_meanwhile: &Self) -> Self {
        // Oldest first, so the newest ends on top.
        for entry in parked_meanwhile.entries.iter().rev() {
            self.add([entry.path.as_str()], entry.added_ms);
        }
        self
    }
}

/// The shelf's file as it is found at start-up, and the shelf it gives
/// ([`crate::kept`], as the Island's and Smart moments' files).
///
/// - Not there: an empty shelf; the first save makes the file.
/// - Read: the shelf.
/// - Held by another program for longer than the start waits (`read` is
///   the answer of [`crate::patient::read_at_start`], 3 s): an empty
///   shelf for this run, and nothing is written over the file this run,
///   not even once it is free. It is not renamed either: the next start
///   reads it (KD-131: after 3 s it was renamed and never read again).
/// - Read and not a shelf this build knows (damaged, or from a newer
///   version): an empty shelf; before a save writes a new file, that one
///   is kept beside it as a copy.
pub fn open(path: std::path::PathBuf, read: std::io::Result<Vec<u8>>) -> (KeptFile, Shelf) {
    let (kept, shelf) = KeptFile::open(path, read, Shelf::read_json);
    (kept, shelf.unwrap_or_default())
}

/// Whether a row may be dragged out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    /// It is on the shelf and the disk has it.
    Yes,
    /// It is on the shelf and the disk no longer has it: nothing is
    /// carried, and the pages are told so the row reads "Moved or
    /// deleted".
    Gone,
    /// It is not on the shelf: a page can never make the dock hand out a
    /// file that was not parked.
    NotParked,
    /// It is there, but its disk took longer than [`IN_HAND`] to say so
    /// ([`DragOut::start`]): nothing is carried.
    TooLate,
}

/// Decides a drag out of `path`, asking the disk now (`find`), not what a
/// page last read.
#[must_use]
pub fn carry(shelf: &Shelf, path: &str, find: impl Fn(&str) -> Option<Found>) -> Carry {
    if !shelf.holds(path) {
        Carry::NotParked
    } else if find(path).is_some_and(|found| found != Found::Away) {
        Carry::Yes
    } else {
        Carry::Gone
    }
}

/// The longest a disk may take to say that a dragged file is there. After
/// that the button may be down for something else, and the file would be
/// dropped where nobody meant it.
pub const IN_HAND: Duration = Duration::from_secs(1);

/// The drags out of the shelf. There is one mouse: one drag at a time.
#[derive(Debug, Default)]
pub struct DragOut {
    under_way: AtomicBool,
}

/// Says the drag is over when its thread ends, however it ends.
struct Over(&'static DragOut);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.under_way.store(false, Ordering::SeqCst);
    }
}

impl DragOut {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            under_way: AtomicBool::new(false),
        }
    }

    /// A drag of `path` was asked for. Returns at once: a share that has
    /// gone away can take 20 seconds to say so, and this is called on the
    /// thread that draws the dock (KD-476). The disk is asked (`find`) and
    /// the drag done (`then`, told what was decided) on a thread of their
    /// own. `parked` is a copy, so whoever keeps the shelf holds no lock.
    ///
    /// Whether it was begun: one asked for while another is under way, or
    /// still waits for its disk, is dropped.
    ///
    /// # Errors
    ///
    /// When there is no thread for it.
    pub fn start(
        &'static self,
        parked: Shelf,
        path: String,
        find: impl Fn(&str) -> Option<Found> + Send + 'static,
        then: impl FnOnce(Carry, &str) + Send + 'static,
    ) -> std::io::Result<bool> {
        if self.under_way.swap(true, Ordering::SeqCst) {
            return Ok(false);
        }
        // Dropped with the closure too, where no thread takes it.
        let over = Over(self);
        std::thread::Builder::new()
            .name("shelf-drag".into())
            .spawn(move || {
                let _over = over;
                let asked = Instant::now();
                let decided = match carry(&parked, &path, find) {
                    Carry::Yes if asked.elapsed() > IN_HAND => Carry::TooLate,
                    decided => decided,
                };
                then(decided, &path);
            })?;
        Ok(true)
    }
}

/// A mouse button, as Windows names the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

/// The physical button that does a drag: the left one, or the right one
/// where the user swapped the buttons in Windows' mouse settings.
/// `swapped` is that setting. Windows reports a held button by its
/// physical side, so the side has to be asked for.
#[must_use]
pub fn drag_button(swapped: bool) -> MouseButton {
    if swapped {
        MouseButton::Right
    } else {
        MouseButton::Left
    }
}

/// What the disk says about a path: there, as a file of this size or as a
/// folder. `None` from the caller's lookup means it is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    File(u64),
    Folder,
    /// Its drive isn't there now: a network drive while the network is
    /// away, or a stick that was pulled out. The file may well be.
    Away,
}

/// Which picture stands for a file where it has no thumbnail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Glyph {
    File,
    Text,
    Zip,
    Image,
    Folder,
    /// Moved or deleted, or on a drive that isn't there.
    Missing,
}

/// One file as the shelf draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// The link: sent back to remove it or drag it out.
    pub path: String,
    /// "Pitch deck v3.pdf".
    pub name: String,
    /// "4.8 MB", or empty for a folder or a missing file.
    pub size: String,
    /// "PDF, 4.8 MB, Downloads", "Moved or deleted" or "Drive not
    /// connected".
    pub detail: String,
    pub glyph: Glyph,
    pub missing: bool,
}

/// The shelf as the widget and the flyout draw it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfView {
    /// Newest first.
    pub items: Vec<Item>,
    /// "4 files", "1 file", "No files".
    pub count: String,
    /// "24.9 MB in 4 files" (L's foot): what is there, not what is missing.
    pub total: String,
    /// "3 files here, 1 missing" (the flyout's foot), or "4 files here".
    pub summary: String,
    /// The shelf's own file could be neither read nor set aside, so
    /// nothing is saved while the dock runs: what is parked now is gone
    /// after a restart, and the shelf says so in one line. The app sets
    /// it; the rules here know nothing of the file.
    pub not_kept: bool,
    /// "The 3 oldest files came off the shelf to make room.", when the
    /// last parking went past the 100 the shelf holds; empty otherwise.
    pub made_room: String,
}

/// The one line the shelf shows when parking went past [`MAX`]: what
/// happened and how many, in plain words. `gone` of its oldest links came
/// off, and `not_fit` of the files just parked found no room (more than
/// the shelf holds were parked at once). The files themselves are never
/// touched, and "came off the shelf" says as much. Empty for none.
#[must_use]
pub fn made_room_words(gone: usize, not_fit: usize) -> String {
    match (gone, not_fit) {
        (0, 0) => String::new(),
        (1, 0) => "The oldest file came off the shelf to make room.".to_owned(),
        (gone, 0) => format!("The {gone} oldest files came off the shelf to make room."),
        (0, not_fit) => format!("The shelf holds {MAX} files. {not_fit} of these did not fit."),
        // The longest of them, so the shortest words that still say all
        // three numbers: with more it ran 15 px past the large shelf's
        // line (KD-315).
        (gone, not_fit) => {
            format!("The shelf holds {MAX} files: {gone} came off, {not_fit} did not fit.")
        }
    }
}

/// A path's last part: the file's name.
#[must_use]
pub fn name_of(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed)
}

/// The folder a file is in, by name ("Downloads"), or the drive ("C:")
/// for a file at its root.
#[must_use]
pub fn from_of(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let mut parts = trimmed.rsplit(['\\', '/']).filter(|part| !part.is_empty());
    parts.next();
    parts.next().unwrap_or("")
}

/// A file's extension, as its kind: "PDF", "ZIP". Empty without one.
#[must_use]
pub fn kind_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 5
                && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            ext.to_uppercase()
        }
        _ => String::new(),
    }
}

fn glyph_of(kind: &str) -> Glyph {
    match kind {
        "ZIP" | "RAR" | "7Z" | "GZ" | "TAR" | "CAB" => Glyph::Zip,
        "PNG" | "JPG" | "JPEG" | "GIF" | "WEBP" | "BMP" | "SVG" | "HEIC" | "TIF" | "TIFF"
        | "ICO" => Glyph::Image,
        "PDF" | "TXT" | "MD" | "DOC" | "DOCX" | "RTF" | "ODT" | "XLS" | "XLSX" | "CSV" | "PPT"
        | "PPTX" => Glyph::Text,
        _ => Glyph::File,
    }
}

/// A size in the words Explorer uses: "312 KB", "4.8 MB", "1.2 GB". One
/// decimal under 100, none from there.
#[must_use]
pub fn size_words(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    // Tenths of the unit, rounded, in whole numbers: no float is needed.
    let mut tenths = (u128::from(bytes) * 10 + 512) / 1024;
    let mut unit = 0;
    while tenths >= 10_240 && unit < UNITS.len() - 1 {
        tenths = (tenths + 512) / 1024;
        unit += 1;
    }
    if tenths >= 1000 {
        format!("{} {}", (tenths + 5) / 10, UNITS[unit])
    } else {
        format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit])
    }
}

fn files(count: usize) -> String {
    match count {
        0 => "No files".to_owned(),
        1 => "1 file".to_owned(),
        _ => format!("{count} files"),
    }
}

/// The shelf as it is drawn. `find` says what the disk holds at a path
/// (`None`: nothing, the file was moved or deleted).
#[must_use]
pub fn view(shelf: &Shelf, find: impl Fn(&str) -> Option<Found>) -> ShelfView {
    let mut bytes: u64 = 0;
    let mut here = 0;
    let items: Vec<Item> = shelf
        .entries
        .iter()
        .map(|entry| {
            let name = outside::words(name_of(&entry.path).to_owned());
            let from = from_of(&entry.path);
            match find(&entry.path) {
                gone @ (None | Some(Found::Away)) => Item {
                    path: entry.path.clone(),
                    name,
                    size: String::new(),
                    detail: if gone.is_some() {
                        "Drive not connected"
                    } else {
                        "Moved or deleted"
                    }
                    .to_owned(),
                    glyph: Glyph::Missing,
                    missing: true,
                },
                Some(Found::Folder) => {
                    here += 1;
                    Item {
                        path: entry.path.clone(),
                        name,
                        size: String::new(),
                        detail: [Some("Folder"), (!from.is_empty()).then_some(from)]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(", "),
                        glyph: Glyph::Folder,
                        missing: false,
                    }
                }
                Some(Found::File(size)) => {
                    here += 1;
                    bytes = bytes.saturating_add(size);
                    let kind = kind_of(&name);
                    let size = size_words(size);
                    let detail = [
                        (!kind.is_empty()).then_some(kind.as_str()),
                        Some(size.as_str()),
                        (!from.is_empty()).then_some(from),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ");
                    Item {
                        path: entry.path.clone(),
                        glyph: glyph_of(&kind),
                        name,
                        size,
                        detail,
                        missing: false,
                    }
                }
            }
        })
        .collect();
    let missing = items.len() - here;
    let count = files(items.len());
    let total = if here == 0 {
        String::new()
    } else {
        format!("{} in {}", size_words(bytes), files(here).to_lowercase())
    };
    let summary = match (here, missing) {
        (0, 0) => String::new(),
        (_, 0) => format!("{} here", files(here)),
        (0, _) => format!("{missing} missing"),
        _ => format!("{} here, {missing} missing", files(here)),
    };
    ShelfView {
        items,
        count,
        total,
        summary,
        not_kept: false,
        made_room: made_room_words(shelf.made_room, shelf.not_fit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;
    const DECK: &str = r"C:\Users\Ada\Downloads\Pitch deck v3.pdf";
    const SHOT: &str = r"C:\Users\Ada\Desktop\hero-shot.png";
    const ZIP: &str = r"C:\Users\Ada\Downloads\Q4 invoices.zip";

    fn shelf(paths: &[&str]) -> Shelf {
        let mut shelf = Shelf::default();
        // Parked one after the other, so the last is on top.
        for (at, path) in paths.iter().enumerate() {
            shelf.add([*path], NOW + at as u64);
        }
        shelf
    }

    fn paths(shelf: &Shelf) -> Vec<&str> {
        shelf
            .entries()
            .iter()
            .map(|entry| entry.path.as_str())
            .collect()
    }

    #[test]
    fn only_full_windows_paths_are_parked() {
        for path in [
            DECK,
            r"D:\a",
            "C:/Users/Ada/file.txt",
            r"\\server\share\folder\file.txt",
        ] {
            assert!(is_full_path(path), "{path}");
        }
        for path in [
            "",
            "file.txt",
            r"..\file.txt",
            r"\Users\Ada\file.txt",
            "C:file.txt",
            r"C:\a\b:stream",
            r"\\server",
            r"\\?\C:\file.txt",
            r"\\.\pipe\name",
            "C:\\a\nb",
            r"C:\what?.txt",
            "https://example.com/file.pdf",
            "shell:Downloads",
        ] {
            assert!(!is_full_path(path), "{path}");
        }
        let long = format!(r"C:\{}", "a".repeat(PATH_MAX));
        assert!(!is_full_path(&long));
    }

    #[test]
    fn the_newest_is_on_top_and_nothing_shows_twice() {
        let mut shelf = shelf(&[DECK, SHOT]);
        assert_eq!(paths(&shelf), [SHOT, DECK]);
        // Several at once keep their order, on top.
        assert_eq!(shelf.add([ZIP, r"C:\notes.txt"], NOW + 9), 2);
        assert_eq!(paths(&shelf), [ZIP, r"C:\notes.txt", SHOT, DECK]);
        // One already there moves to the top: same file, other case and slashes.
        assert_eq!(
            shelf.add(["c:/users/ada/downloads/pitch deck v3.pdf"], NOW + 10),
            0
        );
        assert_eq!(shelf.entries().len(), 4);
        assert_eq!(key(&shelf.entries()[0].path), key(DECK));
        // Twice in one drop is once; what is not a path is left out.
        assert_eq!(
            shelf.add([r"C:\a.txt", r"C:\A.TXT", "nonsense"], NOW + 11),
            1
        );
        assert_eq!(shelf.entries().len(), 5);
    }

    #[test]
    fn the_shelf_holds_a_hundred() {
        let mut shelf = Shelf::default();
        for at in 0..110u64 {
            shelf.add([format!(r"C:\files\{at}.txt").as_str()], NOW + at);
        }
        assert_eq!(shelf.entries().len(), MAX);
        assert_eq!(shelf.entries()[0].path, r"C:\files\109.txt");
        assert_eq!(shelf.entries()[MAX - 1].path, r"C:\files\10.txt");
    }

    #[test]
    fn the_shelf_says_how_many_of_the_oldest_went_to_make_room() {
        // KD-308: past a hundred the oldest links went without a word.
        let mut shelf = Shelf::default();
        let first: Vec<String> = (0..98).map(|at| format!(r"C:\files\{at}.txt")).collect();
        shelf.add(first.iter().map(String::as_str), NOW);
        assert_eq!(shelf.made_room(), 0);
        assert_eq!(view(&shelf, |_| None).made_room, "");
        // Five more: three of the oldest go.
        let more: Vec<String> = (98..103).map(|at| format!(r"C:\files\{at}.txt")).collect();
        shelf.add(more.iter().map(String::as_str), NOW + 1);
        assert_eq!(shelf.entries().len(), MAX);
        assert_eq!(shelf.made_room(), 3);
        assert_eq!(
            view(&shelf, |_| None).made_room,
            "The 3 oldest files came off the shelf to make room."
        );
        // One more: one goes, and the line says one.
        shelf.add([r"C:\files\103.txt"], NOW + 2);
        assert_eq!(
            view(&shelf, |_| None).made_room,
            "The oldest file came off the shelf to make room."
        );
        // A file already there only moves to the top: nothing went.
        shelf.add([r"C:\files\50.txt"], NOW + 3);
        assert_eq!(shelf.made_room(), 0);
        assert_eq!(view(&shelf, |_| None).made_room, "");
    }

    #[test]
    fn the_line_about_making_room_goes_with_the_next_change_and_is_not_saved() {
        let full = || {
            let mut shelf = Shelf::default();
            let paths: Vec<String> = (0..100).map(|at| format!(r"C:\files\{at}.txt")).collect();
            shelf.add(paths.iter().map(String::as_str), NOW);
            let more: Vec<String> = (100..104).map(|at| format!(r"C:\files\{at}.txt")).collect();
            shelf.add(more.iter().map(String::as_str), NOW + 1);
            assert_eq!(shelf.made_room(), 4);
            shelf
        };
        let mut shelf = full();
        assert!(shelf.remove(r"C:\files\103.txt"));
        assert_eq!(shelf.made_room(), 0);
        // Taking off a link that is not there changes nothing.
        let mut shelf = full();
        assert!(!shelf.remove(r"C:\files\nowhere.txt"));
        assert_eq!(shelf.made_room(), 4);
        shelf.clear();
        assert_eq!(shelf.made_room(), 0);
        assert_eq!(made_room_words(0, 0), "");
    }

    #[test]
    fn more_files_at_once_than_the_shelf_holds_says_how_many_did_not_fit() {
        // 104 files let go on an empty shelf: none of the oldest went,
        // four of these found no room.
        let mut shelf = Shelf::default();
        let paths: Vec<String> = (0..104).map(|at| format!(r"C:\files\{at}.txt")).collect();
        assert_eq!(shelf.add(paths.iter().map(String::as_str), NOW), 104);
        assert_eq!(shelf.entries().len(), MAX);
        assert_eq!((shelf.made_room(), shelf.not_fit()), (0, 4));
        assert_eq!(
            view(&shelf, |_| None).made_room,
            "The shelf holds 100 files. 4 of these did not fit."
        );
        // The same on a shelf that held two: those went too.
        let mut shelf = shelf_of_two();
        shelf.add(paths.iter().map(String::as_str), NOW);
        assert_eq!((shelf.made_room(), shelf.not_fit()), (2, 4));
        assert_eq!(
            view(&shelf, |_| None).made_room,
            "The shelf holds 100 files: 2 came off, 4 did not fit."
        );
        assert_eq!(
            made_room_words(1, 3),
            "The shelf holds 100 files: 1 came off, 3 did not fit."
        );
    }

    #[test]
    fn every_line_about_making_room_is_short_enough_for_the_large_shelf() {
        // KD-315: the sentence for both at once had 84 letters and ran
        // 15 px past the large shelf's line, which so holds about 80. At
        // their largest numbers every line now stays under 60, with room
        // for wide letters.
        for line in [
            made_room_words(1, 0),
            made_room_words(MAX, 0),
            made_room_words(0, 9_999),
            made_room_words(1, 1),
            made_room_words(MAX, 9_999),
        ] {
            assert!(line.chars().count() < 60, "{line}");
            assert!(!line.contains('!') && !line.contains('\u{2014}'), "{line}");
        }
    }

    fn shelf_of_two() -> Shelf {
        let mut shelf = Shelf::default();
        shelf.add([r"C:\held\a.txt", r"C:\held\b.txt"], NOW - 1);
        shelf
    }

    #[test]
    fn remove_and_clear_take_links_off_the_shelf() {
        let mut shelf = shelf(&[DECK, SHOT, ZIP]);
        assert!(shelf.holds(SHOT));
        assert!(shelf.remove(&SHOT.to_uppercase()));
        assert!(!shelf.holds(SHOT));
        assert!(!shelf.remove(SHOT));
        shelf.clear();
        assert!(shelf.entries().is_empty());
    }

    use crate::kept::{Found as FileFound, Saved as KeptSaved};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn place(name: &str) -> std::io::Result<(std::path::PathBuf, std::path::PathBuf)> {
        let dir = std::env::temp_dir().join(format!("kaleo-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let file = dir.join("shelf.json");
        Ok((dir, file))
    }

    fn names(dir: &std::path::Path) -> std::io::Result<Vec<String>> {
        let mut names: Vec<String> = std::fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        Ok(names)
    }

    #[test]
    fn only_a_missing_file_is_an_empty_shelf_that_may_be_saved() -> TestResult {
        // KD-057: every read error was an empty shelf, and the next drop
        // wrote over the list.
        let (dir, file) = place("missing")?;
        let (mut kept, found) = open(file.clone(), std::fs::read(&file));
        assert_eq!(
            (kept.found(), &found),
            (FileFound::Missing, &Shelf::default())
        );
        let parked = shelf(&[DECK]);
        assert!(matches!(
            kept.save(&parked.to_json(), 1),
            KeptSaved::Written
        ));
        // And it is read back whole.
        let (kept, read) = open(file.clone(), std::fs::read(&file));
        assert_eq!((kept.found(), read), (FileFound::Read, parked));
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_held_shelf_file_is_left_alone_for_the_run_not_renamed_and_read_at_the_next_start()
    -> TestResult {
        // KD-131. Two files are parked; a scanner holds shelf.json for
        // longer than the start waits.
        let (dir, file) = place("held")?;
        let parked = shelf(&[DECK, SHOT]);
        std::fs::write(&file, parked.to_json())?;
        for kind in [
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::TimedOut,
            std::io::ErrorKind::Other,
        ] {
            let held = Err(std::io::Error::new(kind, "held by another program"));
            let (mut kept, found) = open(file.clone(), held);
            assert_eq!((kept.found(), &found), (FileFound::Held, &Shelf::default()));
            // A file is dropped on the shelf meanwhile: the save writes
            // nothing, now or once the file is free again.
            let dropped = shelf(&[ZIP]);
            assert!(matches!(
                kept.save(&dropped.to_json(), 7),
                KeptSaved::LeftAlone
            ));
            assert!(matches!(
                kept.save(&dropped.to_json(), 8),
                KeptSaved::LeftAlone
            ));
        }
        // The file is where it was, under its own name, with nothing
        // beside it: it was neither renamed nor copied.
        assert_eq!(names(&dir)?, ["shelf.json"]);
        // The next start reads the two files again.
        let (kept, read) = open(file.clone(), std::fs::read(&file));
        assert_eq!((kept.found(), read), (FileFound::Read, parked));
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_damaged_shelf_file_or_one_from_a_newer_version_is_kept_as_a_copy() -> TestResult {
        for (name, text) in [
            ("empty", ""),
            ("damaged", "not json"),
            (
                "newer",
                r#"{"v":2,"files":[{"path":"C:\\a.txt","addedMs":1,"pinned":true}]}"#,
            ),
        ] {
            let (dir, file) = place(name)?;
            std::fs::write(&file, text)?;
            let (mut kept, found) = open(file.clone(), std::fs::read(&file));
            assert_eq!(
                (kept.found(), &found),
                (FileFound::Damaged, &Shelf::default()),
                "{name}"
            );
            // Until something is parked the file stays as it is.
            assert_eq!(std::fs::read_to_string(&file)?, text);
            let dropped = shelf(&[ZIP]);
            let saved = kept.save(&dropped.to_json(), 1700);
            assert!(
                matches!(saved, KeptSaved::WrittenBeside(_)),
                "{name}: {saved:?}"
            );
            // The copy holds what the file held, the file the new shelf.
            assert_eq!(names(&dir)?, ["shelf.damaged-1700.json", "shelf.json"]);
            assert_eq!(
                std::fs::read_to_string(dir.join("shelf.damaged-1700.json"))?,
                text
            );
            let (_, read) = open(file.clone(), std::fs::read(&file));
            assert_eq!(read, dropped);
            std::fs::remove_dir_all(dir)?;
        }
        Ok(())
    }

    #[test]
    fn what_was_parked_while_the_file_could_not_be_read_joins_it() {
        let saved = shelf(&[DECK, SHOT]);
        let mut meanwhile = Shelf::default();
        meanwhile.add([ZIP], NOW + 10);
        meanwhile.add([DECK], NOW + 11);
        let joined = saved.joined(&meanwhile);
        // The new ones on top, newest first, and nothing twice.
        assert_eq!(paths(&joined), [DECK, ZIP, SHOT]);
    }

    #[test]
    fn a_file_that_is_gone_is_not_carried_and_one_not_parked_never_is() {
        // KD-055: a parked file deleted in Explorer could still be dragged.
        let shelf = shelf(&[DECK, SHOT]);
        let disk = |path: &str| (path == DECK).then_some(Found::File(1));
        assert_eq!(carry(&shelf, DECK, disk), Carry::Yes);
        assert_eq!(carry(&shelf, SHOT, disk), Carry::Gone);
        assert_eq!(carry(&shelf, DECK, |_| Some(Found::Away)), Carry::Gone);
        assert_eq!(
            carry(&shelf, ZIP, |_| Some(Found::File(1))),
            Carry::NotParked
        );
        // And the view says so for the one that is gone.
        let view = view(&shelf, disk);
        let gone = view.items.iter().find(|item| item.path == SHOT);
        assert_eq!(
            gone.map(|item| item.detail.as_str()),
            Some("Moved or deleted")
        );
        assert_eq!(gone.map(|item| item.missing), Some(true));
        assert_eq!(gone.map(|item| item.size.as_str()), Some(""));
    }

    #[test]
    fn the_drag_s_button_follows_swapped_mouse_buttons() {
        // KD-056: with the buttons swapped no drag started.
        assert_eq!(drag_button(false), MouseButton::Left);
        assert_eq!(drag_button(true), MouseButton::Right);
    }

    #[test]
    fn the_saved_file_comes_back_as_it_was() {
        let shelf = shelf(&[DECK, SHOT, ZIP]);
        let saved = shelf.to_json();
        assert!(saved.starts_with("{\"v\":1,\"files\":["));
        assert_eq!(Shelf::from_json(&saved), shelf);
    }

    #[test]
    fn a_damaged_or_foreign_saved_file_is_an_empty_or_partial_shelf() {
        assert_eq!(Shelf::from_json(""), Shelf::default());
        assert_eq!(Shelf::from_json("not json"), Shelf::default());
        assert_eq!(Shelf::from_json(r#"{"v":2,"files":[]}"#), Shelf::default());
        // What is not a full path is dropped, and so is a second copy.
        let text = r#"{"v":1,"files":[
            {"path":"C:\\a.txt","addedMs":1},
            {"path":"relative.txt","addedMs":2},
            {"path":"c:\\A.TXT","addedMs":3},
            {"path":"shell:Downloads","addedMs":4}
        ]}"#;
        assert_eq!(paths(&Shelf::from_json(text)), [r"C:\a.txt"]);
    }

    #[test]
    fn names_kinds_and_folders_read_from_the_path() {
        assert_eq!(name_of(DECK), "Pitch deck v3.pdf");
        assert_eq!(from_of(DECK), "Downloads");
        assert_eq!(name_of(r"C:\Users\Ada\Projects\"), "Projects");
        assert_eq!(from_of(r"C:\notes.txt"), "C:");
        assert_eq!(from_of(r"\\server\share\file.txt"), "share");
        assert_eq!(kind_of("Pitch deck v3.pdf"), "PDF");
        assert_eq!(kind_of("archive.tar.gz"), "GZ");
        assert_eq!(kind_of("README"), "");
        assert_eq!(kind_of(".gitignore"), "");
        assert_eq!(kind_of("odd.name with spaces"), "");
    }

    #[test]
    fn sizes_read_as_explorer_writes_them() {
        assert_eq!(size_words(0), "0 B");
        assert_eq!(size_words(1023), "1023 B");
        assert_eq!(size_words(1024), "1.0 KB");
        assert_eq!(size_words(312 * 1024), "312 KB");
        assert_eq!(size_words(4_800_000 + 233_216), "4.8 MB");
        assert_eq!(size_words(18_600_000 + 903_000), "18.6 MB");
        assert_eq!(size_words(1_288_490_189), "1.2 GB");
        assert_eq!(size_words(u64::MAX), "16777216 TB");
    }

    #[test]
    fn the_view_names_each_file_and_counts_what_is_there() {
        let shelf = shelf(&[ZIP, r"C:\Users\Ada\Documents\Lease draft.pdf", SHOT, DECK]);
        let view = view(&shelf, |path| match name_of(path) {
            "Pitch deck v3.pdf" => Some(Found::File(5_033_165)),
            "hero-shot.png" => Some(Found::File(1_258_291)),
            "Lease draft.pdf" => Some(Found::File(319_488)),
            _ => None,
        });
        let details: Vec<&str> = view.items.iter().map(|item| item.detail.as_str()).collect();
        assert_eq!(
            details,
            [
                "PDF, 4.8 MB, Downloads",
                "PNG, 1.2 MB, Desktop",
                "PDF, 312 KB, Documents",
                "Moved or deleted",
            ]
        );
        assert_eq!(view.items[0].name, "Pitch deck v3.pdf");
        assert_eq!(view.items[0].size, "4.8 MB");
        assert_eq!(view.items[0].glyph, Glyph::Text);
        assert_eq!(view.items[1].glyph, Glyph::Image);
        assert_eq!(view.items[3].glyph, Glyph::Missing);
        assert!(view.items[3].missing);
        assert_eq!(view.count, "4 files");
        assert_eq!(view.total, "6.3 MB in 3 files");
        assert_eq!(view.summary, "3 files here, 1 missing");
    }

    #[test]
    fn the_words_for_none_one_and_folders() {
        let empty = view(&Shelf::default(), |_| None);
        assert_eq!(empty.count, "No files");
        assert_eq!(empty.total, "");
        assert_eq!(empty.summary, "");
        // KD-175: on a drive that is away it isn't deleted, but can't be used.
        let away = view(&shelf(&[DECK, ZIP]), |_| Some(Found::Away));
        assert!(away.items.iter().all(|item| item.missing));
        assert_eq!(away.items[0].detail, "Drive not connected");
        assert_eq!(away.summary, "2 missing");
        let one = view(&shelf(&[r"C:\Users\Ada\Projects"]), |_| Some(Found::Folder));
        assert_eq!(one.count, "1 file");
        assert_eq!(one.items[0].detail, "Folder, Ada");
        assert_eq!(one.items[0].glyph, Glyph::Folder);
        assert_eq!(one.total, "0 B in 1 file");
        assert_eq!(one.summary, "1 file here");
        let gone = view(&shelf(&[DECK]), |_| None);
        assert_eq!(gone.summary, "1 missing");
        assert_eq!(gone.total, "");
    }

    /// What a drag ended with, one word for each.
    type Said = std::sync::mpsc::Receiver<Carry>;

    /// Starts a drag of `DECK` whose disk answers as `find` does.
    fn drag(
        out: &'static DragOut,
        find: impl Fn(&str) -> Option<Found> + Send + 'static,
    ) -> Result<(bool, Said), std::io::Error> {
        let (say, said) = std::sync::mpsc::channel();
        let begun = out.start(shelf(&[DECK]), DECK.to_owned(), find, move |decided, _| {
            let _ = say.send(decided);
        })?;
        Ok((begun, said))
    }

    #[test]
    fn a_drag_never_waits_for_the_disk_and_a_second_one_meanwhile_is_dropped() -> TestResult {
        // KD-476: a share that has gone away took 21 s to say so, on the
        // thread that draws the dock.
        static OUT: DragOut = DragOut::new();
        let limit = Duration::from_secs(5);
        let (answer, silent) = std::sync::mpsc::channel::<Option<Found>>();
        let silent = std::sync::Mutex::new(silent);
        let asked = Instant::now();
        let (begun, said) = drag(&OUT, move |_| {
            let silent = silent.lock().ok()?;
            silent.recv_timeout(limit).ok()?
        })?;
        assert!(begun);
        assert!(asked.elapsed() < Duration::from_millis(250));
        // The next one, on a disk that would answer at once.
        let (begun, dropped) = drag(&OUT, |_| Some(Found::File(1)))?;
        assert!(!begun);
        assert!(dropped.recv_timeout(limit).is_err());
        assert!(said.try_recv().is_err());
        answer.send(None)?;
        assert_eq!(said.recv_timeout(limit)?, Carry::Gone);
        // Then drags are begun again, once the first one's thread is over.
        let since = Instant::now();
        loop {
            let (begun, said) = drag(&OUT, |_| Some(Found::File(1)))?;
            if begun {
                assert_eq!(said.recv_timeout(limit)?, Carry::Yes);
                return Ok(());
            }
            assert!(since.elapsed() < limit);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_disk_that_answers_late_begins_no_drag() -> TestResult {
        static OUT: DragOut = DragOut::new();
        let (_, said) = drag(&OUT, |_| {
            std::thread::sleep(IN_HAND + Duration::from_millis(50));
            Some(Found::File(1))
        })?;
        assert_eq!(said.recv_timeout(Duration::from_secs(10))?, Carry::TooLate);
        Ok(())
    }
}
