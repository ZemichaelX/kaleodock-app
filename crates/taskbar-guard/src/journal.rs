//! The restore journal: the taskbar state from before Kaleo Dock changed it.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::atomic;

/// Current journal format version.
pub const JOURNAL_VERSION: u32 = 1;

/// What the taskbar looked like before we touched it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// Format version, for future migrations.
    pub version: u32,
    /// Whether the user had taskbar auto-hide on before Kaleo Dock started.
    pub original_autohide: bool,
    /// The taskbar was given back, but Windows hasn't yet been seen to keep
    /// the auto-hide setting. The journal stays until it has, so the next
    /// start still knows the user's real setting.
    #[serde(default)]
    pub restored: bool,
}

impl Journal {
    /// The journal for a hide.
    #[must_use]
    pub fn new(original_autohide: bool) -> Self {
        Self {
            version: JOURNAL_VERSION,
            original_autohide,
            restored: false,
        }
    }

    /// The same original, marked as given back and waiting to be verified.
    #[must_use]
    pub fn restored(original_autohide: bool) -> Self {
        Self {
            restored: true,
            ..Self::new(original_autohide)
        }
    }
}

/// How long [`JournalStore::read_patiently`] keeps trying a journal that
/// can't be read: another program (a backup, an antivirus scan) may hold it
/// for a moment, as one did at a quit (KD-080).
pub const READ_WITHIN: Duration = Duration::from_secs(1);

/// How often [`JournalStore::read_patiently`] tries again.
const READ_AGAIN_AFTER: Duration = Duration::from_millis(50);

/// Result of reading the journal. A corrupt journal is a real state, not an
/// error: it still means "the taskbar was changed and must be restored".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalRead {
    Missing,
    Valid(Journal),
    /// Read, and broken: not JSON, or a version this build doesn't know.
    Corrupt,
    /// There, but Windows wouldn't give its bytes (held by another program,
    /// or no access). Says nothing about the user's setting, so nothing may
    /// be decided from it (KD-080).
    Unreadable,
}

/// The journal file on disk.
#[derive(Debug, Clone)]
pub struct JournalStore {
    path: PathBuf,
}

impl JournalStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The standard location: `<data dir>\taskbar-journal.json`.
    #[must_use]
    pub fn in_dir(data_dir: &Path) -> Self {
        Self::new(data_dir.join("taskbar-journal.json"))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn read(&self) -> JournalRead {
        match std::fs::read(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => JournalRead::Missing,
            Err(_) => JournalRead::Unreadable,
            Ok(bytes) => match serde_json::from_slice::<Journal>(&bytes) {
                Ok(journal) if journal.version == JOURNAL_VERSION => JournalRead::Valid(journal),
                _ => JournalRead::Corrupt,
            },
        }
    }

    /// Reads the journal, trying again for up to [`READ_WITHIN`] while it
    /// can't be read. Whatever it reads last is the answer, `Unreadable`
    /// included.
    #[must_use]
    pub fn read_patiently(&self) -> JournalRead {
        patiently(
            || self.read(),
            |found| *found == JournalRead::Unreadable,
            READ_WITHIN,
        )
    }

    pub fn write(&self, journal: &Journal) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(journal).map_err(io::Error::other)?;
        atomic::write(&self.path, &bytes)
    }

    /// Deletes the journal. Deleting a missing journal is fine.
    pub fn remove(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// Calls `read` until what it gives isn't `unreadable`, or `within` has
/// passed. Shared by both journals: the taskbar's and Do Not Disturb's.
pub(crate) fn patiently<T>(
    mut read: impl FnMut() -> T,
    unreadable: impl Fn(&T) -> bool,
    within: Duration,
) -> T {
    let begun = Instant::now();
    loop {
        let found = read();
        if !unreadable(&found) || begun.elapsed() >= within {
            return found;
        }
        std::thread::sleep(READ_AGAIN_AFTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> io::Result<(tempfile::TempDir, JournalStore)> {
        let dir = tempfile::tempdir()?;
        let store = JournalStore::in_dir(dir.path());
        Ok((dir, store))
    }

    #[test]
    fn round_trips() -> io::Result<()> {
        let (_dir, store) = store()?;
        assert_eq!(store.read(), JournalRead::Missing);
        store.write(&Journal::new(true))?;
        assert_eq!(store.read(), JournalRead::Valid(Journal::new(true)));
        store.remove()?;
        assert_eq!(store.read(), JournalRead::Missing);
        store.remove()?;
        Ok(())
    }

    #[test]
    fn garbage_and_unknown_versions_read_as_corrupt() -> io::Result<()> {
        let (_dir, store) = store()?;
        std::fs::write(store.path(), b"{not json")?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        std::fs::write(store.path(), br#"{"version":99,"original_autohide":true}"#)?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        std::fs::write(store.path(), b"")?;
        assert_eq!(store.read(), JournalRead::Corrupt);
        // A journal from before `restored` existed is a hide in progress.
        std::fs::write(store.path(), br#"{"version":1,"original_autohide":true}"#)?;
        assert_eq!(store.read(), JournalRead::Valid(Journal::new(true)));
        Ok(())
    }

    #[test]
    fn a_journal_that_cannot_be_read_is_not_called_broken() -> io::Result<()> {
        let (_dir, store) = store()?;
        // A directory in its place: there, and no bytes to be had.
        std::fs::create_dir(store.path())?;
        assert_eq!(store.read(), JournalRead::Unreadable);
        let begun = Instant::now();
        assert_eq!(store.read_patiently(), JournalRead::Unreadable);
        assert!(begun.elapsed() >= READ_WITHIN);
        Ok(())
    }

    #[test]
    fn a_patient_read_takes_the_journal_once_it_is_free() {
        let mut tries = 0;
        let found = patiently(
            || {
                tries += 1;
                if tries < 4 {
                    JournalRead::Unreadable
                } else {
                    JournalRead::Valid(Journal::new(true))
                }
            },
            |found| *found == JournalRead::Unreadable,
            READ_WITHIN,
        );
        assert_eq!(found, JournalRead::Valid(Journal::new(true)));
        assert_eq!(tries, 4);
    }

    #[test]
    fn a_patient_read_answers_at_once_when_nothing_holds_the_journal() {
        for answer in [
            JournalRead::Missing,
            JournalRead::Corrupt,
            JournalRead::Valid(Journal::restored(false)),
        ] {
            let mut tries = 0;
            let found = patiently(
                || {
                    tries += 1;
                    answer
                },
                |found| *found == JournalRead::Unreadable,
                READ_WITHIN,
            );
            assert_eq!((found, tries), (answer, 1));
        }
    }
}
