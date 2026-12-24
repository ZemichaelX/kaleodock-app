//! A small file of the user's choices (the Island's `island.json`, Smart
//! moments' `moments.json`) as it is found when the app starts, and what
//! a save may then do to it.
//!
//! A file that can't be read is not an empty one. Taken for empty, the
//! next save writes the defaults over it, and a switch the user turned
//! off comes back on (KD-101). So there are four answers:
//!
//! - **Missing**: no file. The defaults; the first save makes it.
//! - **Read**: the user's choices.
//! - **Held**: another program has it (a virus scanner, a backup) for
//!   longer than the app waits at the start ([`crate::patient`], 3 s).
//!   The defaults for this run, and nothing is written to it this run,
//!   not even once it is free: what the run knows isn't what the user
//!   has.
//! - **Damaged**: it is there and is not choices. The defaults; before a
//!   save writes a new one, the file is kept aside as a copy, so nothing
//!   of the user's is lost to a file that may yet be mended.
//! - **Partly**: it is choices, with a value in it that this build does
//!   not understand (a typo, or a newer build's). That value costs only
//!   itself: its default stands and the rest are the user's (KD-130).
//!   Before a save writes the file anew, without that value, it is kept
//!   aside as a copy like a damaged one.
//!
//! A save writes the whole file beside the old one, flushes it to the
//! disk and swaps it in ([`taskbar_guard::atomic::write`], as the settings
//! are written), so a crash or a power cut leaves the old file or the new
//! one, never half of one.

use std::io;
use std::path::{Path, PathBuf};

/// How the file was found at the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Missing,
    Read,
    Held,
    Damaged,
    /// Read, with a value that was not understood and took its default.
    Partly,
}

/// What came of a save.
#[derive(Debug)]
pub enum Saved {
    Written,
    /// Written, after the damaged or partly understood file was kept
    /// aside here.
    WrittenBeside(PathBuf),
    /// The file was held at the start: nothing is written to it this run.
    LeftAlone,
    /// It could not be written, or the damaged file could not be kept
    /// aside first: the file is as it was.
    NotWritten(io::Error),
}

/// The file and what a save may do to it.
#[derive(Debug)]
pub struct KeptFile {
    path: PathBuf,
    found: Found,
}

impl KeptFile {
    /// What the read at the start (`read`, from
    /// [`crate::patient::read_at_start`]) says of the file at `path`, and
    /// the choices in it when it has them. `parse` gives `None` for text
    /// that is not choices.
    pub fn open<T>(
        path: PathBuf,
        read: io::Result<Vec<u8>>,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> (Self, Option<T>) {
        Self::open_each(path, read, |text| {
            parse(text).map(|choices| (choices, true))
        })
    }

    /// As [`KeptFile::open`], for a file read value by value: `parse`
    /// also says whether it understood every value. If not, the choices
    /// are still the user's ([`Found::Partly`]), and the file is kept
    /// aside as a copy before a save writes it anew.
    pub fn open_each<T>(
        path: PathBuf,
        read: io::Result<Vec<u8>>,
        parse: impl FnOnce(&str) -> Option<(T, bool)>,
    ) -> (Self, Option<T>) {
        let (found, choices) = match read {
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Found::Missing, None),
            // Any other error: it is there and could not be read.
            Err(_) => (Found::Held, None),
            Ok(bytes) => match std::str::from_utf8(&bytes).ok().and_then(parse) {
                Some((choices, true)) => (Found::Read, Some(choices)),
                Some((choices, false)) => (Found::Partly, Some(choices)),
                None => (Found::Damaged, None),
            },
        };
        (Self { path, found }, choices)
    }

    /// How it was found at the start (a damaged one that a save has
    /// since replaced reads as [`Found::Read`]).
    #[must_use]
    pub fn found(&self) -> Found {
        self.found
    }

    /// Keeps `text` as the file, unless it was held at the start. A
    /// damaged or partly understood file is first kept aside as a copy
    /// named with `now_ms`; if that copy can't be made, nothing is
    /// written. The new file is written beside the old one, flushed to
    /// the disk and swapped in, so a crash or a power cut mid-way leaves
    /// the old file whole.
    pub fn save(&mut self, text: &str, now_ms: u64) -> Saved {
        let beside = match self.found {
            Found::Held => return Saved::LeftAlone,
            Found::Damaged | Found::Partly => match self.keep_aside(now_ms) {
                Ok(beside) => beside,
                Err(err) => return Saved::NotWritten(err),
            },
            Found::Missing | Found::Read => None,
        };
        let written =
            crate::patient::patiently(|| taskbar_guard::atomic::write(&self.path, text.as_bytes()));
        match written {
            Ok(()) => {
                self.found = Found::Read;
                beside.map_or(Saved::Written, Saved::WrittenBeside)
            }
            Err(err) => Saved::NotWritten(err),
        }
    }

    /// Copies the damaged file beside itself. `None` when it has gone
    /// since the start: there is nothing left to keep.
    fn keep_aside(&self, now_ms: u64) -> io::Result<Option<PathBuf>> {
        let beside = aside(&self.path, now_ms);
        match crate::patient::patiently(|| std::fs::copy(&self.path, &beside)) {
            Ok(_) => Ok(Some(beside)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
}

/// Where a damaged file is kept: `island.json` at 1700 is
/// `island.damaged-1700.json`, beside it.
#[must_use]
pub fn aside(path: &Path, now_ms: u64) -> PathBuf {
    let stem = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}.damaged-{now_ms}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A choice as the two files keep theirs: on unless it says off.
    fn parse(text: &str) -> Option<bool> {
        match text.trim() {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        }
    }

    fn place(name: &str) -> io::Result<(PathBuf, PathBuf)> {
        let dir = std::env::temp_dir().join(format!("kaleo-kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let file = dir.join("island.json");
        Ok((dir, file))
    }

    fn held() -> io::Result<Vec<u8>> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "held by another program",
        ))
    }

    #[test]
    fn a_file_that_is_read_gives_the_users_choice_and_a_save_replaces_it() -> TestResult {
        let (dir, file) = place("read")?;
        std::fs::write(&file, "off")?;
        let (mut kept, choice) = KeptFile::open(file.clone(), std::fs::read(&file), parse);
        assert_eq!((kept.found(), choice), (Found::Read, Some(false)));
        assert!(matches!(kept.save("on", 1), Saved::Written));
        assert_eq!(std::fs::read_to_string(&file)?, "on");
        // Nothing is left beside it.
        assert_eq!(std::fs::read_dir(&dir)?.count(), 1);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn no_file_is_the_defaults_and_the_first_save_makes_it() -> TestResult {
        let (dir, file) = place("missing")?;
        let (mut kept, choice) = KeptFile::open(file.clone(), std::fs::read(&file), parse);
        assert_eq!((kept.found(), choice), (Found::Missing, None));
        assert!(matches!(kept.save("off", 1), Saved::Written));
        assert_eq!(std::fs::read_to_string(&file)?, "off");
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_held_file_is_never_written_over_that_run_even_once_it_is_free() -> TestResult {
        // KD-101. The user turned it off; a scanner holds the file as the
        // app starts, for longer than the app waits.
        let (dir, file) = place("held")?;
        std::fs::write(&file, "off")?;
        let (mut kept, choice) = KeptFile::open(file.clone(), held(), parse);
        assert_eq!((kept.found(), choice), (Found::Held, None));
        // The run shows the default (on). A save, now that the file is
        // free again, must not write that over the user's "off".
        assert!(matches!(kept.save("on", 1), Saved::LeftAlone));
        assert!(matches!(kept.save("on", 2), Saved::LeftAlone));
        assert_eq!(std::fs::read_to_string(&file)?, "off");
        assert_eq!(std::fs::read_dir(&dir)?.count(), 1);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_kept_aside_as_a_copy_before_a_save_writes_a_new_one() -> TestResult {
        let (dir, file) = place("damaged")?;
        std::fs::write(&file, "{\"nextEvent\": fal")?;
        let (mut kept, choice) = KeptFile::open(file.clone(), std::fs::read(&file), parse);
        assert_eq!((kept.found(), choice), (Found::Damaged, None));
        // Until a save, it is left as it is.
        assert_eq!(std::fs::read_to_string(&file)?, "{\"nextEvent\": fal");
        let saved = kept.save("off", 1700);
        let Saved::WrittenBeside(beside) = saved else {
            return Err(format!("not kept aside: {saved:?}").into());
        };
        assert_eq!(beside, dir.join("island.damaged-1700.json"));
        assert_eq!(std::fs::read_to_string(&beside)?, "{\"nextEvent\": fal");
        assert_eq!(std::fs::read_to_string(&file)?, "off");
        // The new file is the user's: the next save keeps nothing aside.
        assert_eq!(kept.found(), Found::Read);
        assert!(matches!(kept.save("on", 1800), Saved::Written));
        assert_eq!(std::fs::read_dir(&dir)?.count(), 2);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_damaged_file_that_cant_be_kept_aside_is_not_written_over() -> TestResult {
        let (dir, file) = place("aside")?;
        std::fs::write(&file, "???")?;
        let (mut kept, _) = KeptFile::open(file.clone(), std::fs::read(&file), parse);
        // Something is in the way where the copy would go.
        std::fs::create_dir_all(aside(&file, 5).join("in-the-way"))?;
        assert!(matches!(kept.save("on", 5), Saved::NotWritten(_)));
        assert_eq!(std::fs::read_to_string(&file)?, "???");
        assert_eq!(kept.found(), Found::Damaged);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_partly_understood_file_gives_what_it_has_and_is_kept_aside_before_a_save() -> TestResult {
        // KD-130: one value in it is not understood. The rest is used.
        let (dir, file) = place("partly")?;
        std::fs::write(&file, "off, and a word from a newer build")?;
        let each = |text: &str| text.starts_with("off").then_some((false, text == "off"));
        let (mut kept, choice) = KeptFile::open_each(file.clone(), std::fs::read(&file), each);
        assert_eq!((kept.found(), choice), (Found::Partly, Some(false)));
        // A save writes the file anew, without that word: the old one is
        // kept beside it first.
        let saved = kept.save("off", 900);
        let Saved::WrittenBeside(beside) = saved else {
            return Err(format!("not kept aside: {saved:?}").into());
        };
        assert_eq!(
            std::fs::read_to_string(&beside)?,
            "off, and a word from a newer build"
        );
        assert_eq!(std::fs::read_to_string(&file)?, "off");
        assert_eq!(kept.found(), Found::Read);
        assert!(matches!(kept.save("on", 901), Saved::Written));
        assert_eq!(std::fs::read_dir(&dir)?.count(), 2);
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_save_leaves_no_half_written_file_beside_it() -> TestResult {
        // Written beside, flushed and swapped in: only the file is left.
        let (dir, file) = place("whole")?;
        let (mut kept, _) = KeptFile::open(file.clone(), std::fs::read(&file), parse);
        for round in 0..3 {
            assert!(matches!(
                kept.save(if round % 2 == 0 { "on" } else { "off" }, round),
                Saved::Written
            ));
        }
        let names: Vec<String> = std::fs::read_dir(&dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["island.json"]);
        assert_eq!(std::fs::read_to_string(&file)?, "on");
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn bytes_that_are_not_text_are_damaged_too() {
        let (kept, choice) = KeptFile::open(
            PathBuf::from("island.json"),
            Ok(vec![0xFF, 0xFE, 0x00]),
            parse,
        );
        assert_eq!((kept.found(), choice), (Found::Damaged, None));
        let (kept, choice) = KeptFile::open(PathBuf::from("island.json"), Ok(Vec::new()), parse);
        assert_eq!((kept.found(), choice), (Found::Damaged, None));
    }

    #[test]
    fn the_copy_is_named_after_the_file_and_the_time() {
        assert_eq!(
            aside(Path::new("C:/data/moments.json"), 42),
            Path::new("C:/data/moments.damaged-42.json")
        );
    }
}
