//! What a file of the user's in the app's folder says, when it can't be read
//! as well: missing, held and damaged are three different answers, and only
//! the first is an empty list.
//!
//! - [`Found::Missing`]: start with nothing.
//! - [`Found::Held`]: another program has it. This run doesn't know what the
//!   user has, so the widget says so and nothing is written over the file,
//!   not even once it is free.
//! - [`Found::Damaged`]: keep it as a copy ([`set_aside`]) before a new one
//!   is written. Without a copy, it counts as held.
//!
//! [`look_at_start`] tries for three seconds: not on the dock's own thread.
//! New ones are written in one step ([`taskbar_guard::atomic::write`]), so a
//! crash can't cut one off.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::patient;

#[derive(Debug)]
pub enum Found<T> {
    Whole(T),
    /// It isn't there, or has nothing in it.
    Missing,
    Held(io::Error),
    Damaged,
}

/// One look at `path`; `read` makes something of its bytes, or None when
/// they are damaged.
pub fn look<T>(path: &Path, read: impl FnOnce(&[u8]) -> Option<T>) -> Found<T> {
    found(std::fs::read(path), read)
}

/// As [`look`], for up to three seconds while another program holds it.
pub fn look_at_start<T>(path: &Path, read: impl FnOnce(&[u8]) -> Option<T>) -> Found<T> {
    found(patient::read_at_start(path), read)
}

fn found<T>(bytes: io::Result<Vec<u8>>, read: impl FnOnce(&[u8]) -> Option<T>) -> Found<T> {
    match bytes {
        Ok(bytes) if bytes.is_empty() => Found::Missing,
        Ok(bytes) => read(&bytes).map_or(Found::Damaged, Found::Whole),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Found::Missing,
        Err(err) => Found::Held(err),
    }
}

/// Keeps a damaged file beside itself, as `<name>.corrupt-<time>.<ending>`,
/// and says where. For up to a quarter of a second.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let mut ending = format!("corrupt-{}", since.as_millis());
    if let Some(own) = path.extension() {
        ending = format!("{ending}.{}", own.to_string_lossy());
    }
    let aside = path.with_extension(ending);
    patient::patiently(|| std::fs::rename(path, &aside))?;
    Ok(aside)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A list of one number per line.
    fn numbers(bytes: &[u8]) -> Option<Vec<u32>> {
        let text = std::str::from_utf8(bytes).ok()?;
        text.lines().map(|line| line.parse().ok()).collect()
    }

    #[test]
    fn missing_held_and_damaged_are_three_answers() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("list.json");
        assert!(matches!(look(&file, numbers), Found::Missing));
        std::fs::write(&file, "")?;
        assert!(matches!(look(&file, numbers), Found::Missing));
        std::fs::write(&file, "1\n2")?;
        assert!(matches!(look(&file, numbers), Found::Whole(list) if list == [1, 2]));
        std::fs::write(&file, "1\nha")?;
        assert!(matches!(look(&file, numbers), Found::Damaged));
        // A folder is there and can't be read, as a held file is.
        std::fs::remove_file(&file)?;
        std::fs::create_dir(&file)?;
        assert!(matches!(look(&file, numbers), Found::Held(_)));
        Ok(())
    }

    #[test]
    fn a_damaged_one_is_kept_beside_it() -> TestResult {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("list.json");
        std::fs::write(&file, "1\nha")?;
        let aside = set_aside(&file)?;
        assert!(!file.exists());
        assert_eq!(std::fs::read(&aside)?, b"1\nha");
        let name = aside.file_name().ok_or("a name")?.to_string_lossy();
        assert!(name.starts_with("list.corrupt-") && name.ends_with(".json"));
        assert!(set_aside(&file).is_err());
        Ok(())
    }
}
