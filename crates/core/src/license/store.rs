//! The license state on disk: `license.json` and a second copy of it.
//!
//! Three rules keep a paid key from getting lost:
//! - Only a file that isn't there is a new install. A file that can't be
//!   read (locked, cut short, not unsealed) is tried again for a few
//!   seconds, then the copy counts.
//! - When neither can be read, [`Found::Unreadable`] says so, and nothing
//!   may be written until one can, or until a key is typed.
//! - A write counts only once the file reads back as what was written. The
//!   copy is written after it.
//!
//! Sealing is the caller's (DPAPI on Windows), so all of this runs in
//! tests anywhere.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Between two tries at a file that can't be read.
const READ_PAUSE: Duration = Duration::from_millis(250);

/// Seals or unseals bytes; the error is for the log.
pub type Seal = fn(&[u8]) -> Result<Vec<u8>, String>;

/// What the two files hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found<T> {
    /// No file: a new install.
    Nothing,
    Saved {
        state: T,
        /// Write it back: it came from the copy, there is no copy yet, or
        /// it is from before the state was sealed.
        rewrite: bool,
    },
    /// There is a file, and neither it nor the copy can be read.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    #[error("not sealed: {0}")]
    Seal(String),
    #[error("not written: {0}")]
    Write(String),
    #[error("it doesn't read back as written")]
    ReadBack,
}

/// One file, read once.
enum File<T> {
    Missing,
    Good { state: T, plain: bool },
    Bad(String),
}

/// Where the state is kept, and how it is sealed.
#[derive(Debug, Clone)]
pub struct Store {
    pub main: PathBuf,
    pub copy: PathBuf,
    pub seal: Seal,
    pub unseal: Seal,
}

impl Store {
    /// Reads the state, giving a file that can't be read `patience` to
    /// come back before the copy counts. `keeps` says whether a state is
    /// worth taking from the copy when the file itself is missing: one
    /// with a key is, a bare trial isn't.
    pub fn read<T: DeserializeOwned>(
        &self,
        patience: Duration,
        keeps: impl Fn(&T) -> bool,
    ) -> Found<T> {
        let started = Instant::now();
        let missing = loop {
            match self.file(&self.main) {
                File::Good { state, plain } => {
                    return Found::Saved {
                        state,
                        rewrite: plain || !self.copy.exists(),
                    };
                }
                File::Missing => break true,
                File::Bad(why) if started.elapsed() >= patience => {
                    tracing::warn!(%why, "license: the saved state can't be read");
                    break false;
                }
                File::Bad(_) => std::thread::sleep(READ_PAUSE.min(patience)),
            }
        };
        match self.file(&self.copy) {
            File::Good { state, .. } if !missing || keeps(&state) => {
                tracing::warn!(
                    missing,
                    "license: the second copy of the saved state is used"
                );
                Found::Saved {
                    state,
                    rewrite: true,
                }
            }
            File::Good { .. } | File::Missing if missing => Found::Nothing,
            File::Bad(why) => {
                tracing::warn!(%why, "license: the second copy can't be read either");
                Found::Unreadable
            }
            _ => Found::Unreadable,
        }
    }

    /// Writes the state and reads it back, then writes the copy. An error
    /// means the state isn't safely in the file. A copy that can't be
    /// written is only logged: the file itself is good.
    ///
    /// # Errors
    /// When the state can't be sealed or written, or doesn't read back.
    pub fn write<T: Serialize>(&self, state: &T) -> Result<(), SaveError> {
        let json = serde_json::to_vec(state).map_err(|err| SaveError::Seal(err.to_string()))?;
        let sealed = (self.seal)(&json).map_err(SaveError::Seal)?;
        taskbar_guard::atomic::write(&self.main, &sealed)
            .map_err(|err| SaveError::Write(err.to_string()))?;
        let back = std::fs::read(&self.main).map_err(|_| SaveError::ReadBack)?;
        if (self.unseal)(&back).ok().as_deref() != Some(json.as_slice()) {
            return Err(SaveError::ReadBack);
        }
        if let Err(err) = taskbar_guard::atomic::write(&self.copy, &sealed) {
            tracing::warn!(%err, "license: the second copy wasn't written");
        }
        Ok(())
    }

    fn file<T: DeserializeOwned>(&self, path: &std::path::Path) -> File<T> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => return File::Missing,
            Err(err) => return File::Bad(err.to_string()),
        };
        match (self.unseal)(&bytes) {
            Ok(json) => match serde_json::from_slice(&json) {
                Ok(state) => File::Good {
                    state,
                    plain: false,
                },
                Err(err) => File::Bad(err.to_string()),
            },
            // From before the state was sealed: plain JSON, read once.
            Err(why) => serde_json::from_slice(&bytes)
                .map_or(File::Bad(why), |state| File::Good { state, plain: true }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct State {
        key: Option<String>,
    }

    fn state(key: &str) -> State {
        State {
            key: Some(key.to_owned()),
        }
    }

    /// A stand-in for DPAPI: any byte missing or changed, and it refuses.
    #[allow(clippy::unnecessary_wraps)] // It has `Seal`'s shape.
    fn seal(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let sum = bytes.iter().fold(7u8, |sum, byte| sum.wrapping_add(*byte));
        let mut sealed = vec![b'S', sum];
        sealed.extend(bytes.iter().map(|byte| byte ^ 0x5a));
        Ok(sealed)
    }
    fn unseal(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let [b'S', sum, rest @ ..] = bytes else {
            return Err("not sealed".to_owned());
        };
        let plain: Vec<u8> = rest.iter().map(|byte| byte ^ 0x5a).collect();
        let same = plain.iter().fold(7u8, |sum, byte| sum.wrapping_add(*byte)) == *sum;
        same.then_some(plain).ok_or_else(|| "changed".to_owned())
    }

    fn store(dir: &tempfile::TempDir) -> Store {
        Store {
            main: dir.path().join("license.json"),
            copy: dir.path().join("license.copy.json"),
            seal,
            unseal,
        }
    }

    fn read(store: &Store) -> Found<State> {
        store.read(Duration::from_millis(1), |state: &State| {
            state.key.is_some()
        })
    }

    fn saved(key: &str, rewrite: bool) -> Found<State> {
        Found::Saved {
            state: state(key),
            rewrite,
        }
    }

    fn halve(path: &std::path::Path) -> TestResult {
        let bytes = fs::read(path)?;
        fs::write(path, bytes.get(..bytes.len() / 2).unwrap_or_default())?;
        Ok(())
    }

    #[test]
    fn only_a_missing_file_is_a_new_install() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        assert_eq!(read(&store), Found::Nothing);
        store.write(&state("one"))?;
        assert_eq!(read(&store), saved("one", false));
        Ok(())
    }

    #[test]
    fn a_file_cut_in_half_comes_back_from_the_copy() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        store.write(&state("one"))?;
        halve(&store.main)?;
        assert_eq!(read(&store), saved("one", true));
        Ok(())
    }

    #[test]
    fn neither_readable_is_said_and_both_files_stay_as_they_are() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        store.write(&state("one"))?;
        halve(&store.main)?;
        halve(&store.copy)?;
        let before = (fs::read(&store.main)?, fs::read(&store.copy)?);
        assert_eq!(read(&store), Found::Unreadable);
        // With no copy yet (the first start of this version) too.
        assert_eq!((fs::read(&store.main)?, fs::read(&store.copy)?), before);
        fs::remove_file(&store.copy)?;
        assert_eq!(read(&store), Found::Unreadable);
        Ok(())
    }

    #[test]
    fn a_write_over_two_unreadable_files_makes_both_good_again() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        store.write(&state("one"))?;
        halve(&store.main)?;
        halve(&store.copy)?;
        assert_eq!(read(&store), Found::Unreadable);
        store.write(&state("typed"))?;
        assert_eq!(read(&store), saved("typed", false));
        fs::remove_file(&store.main)?;
        assert_eq!(read(&store), saved("typed", true), "the copy has it too");
        Ok(())
    }

    #[test]
    fn a_missing_file_takes_a_key_from_the_copy_but_not_a_bare_trial() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        store.write(&state("one"))?;
        fs::remove_file(&store.main)?;
        assert_eq!(read(&store), saved("one", true));
        store.write(&State { key: None })?;
        fs::remove_file(&store.main)?;
        assert_eq!(read(&store), Found::Nothing);
        Ok(())
    }

    #[test]
    fn a_file_that_comes_back_in_time_is_read() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        store.write(&state("one"))?;
        let good = fs::read(&store.main)?;
        halve(&store.main)?;
        let path = store.main.clone();
        let fixed = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            taskbar_guard::atomic::write(&path, &good)
        });
        let found = store.read(Duration::from_secs(5), |state: &State| state.key.is_some());
        assert_eq!(found, saved("one", false));
        assert!(fixed.join().is_ok_and(|done| done.is_ok()));
        Ok(())
    }

    #[test]
    fn a_plain_or_uncopied_state_is_written_back() -> TestResult {
        let dir = tempfile::tempdir()?;
        let store = store(&dir);
        fs::write(&store.main, r#"{"key":"plain"}"#)?;
        assert_eq!(read(&store), saved("plain", true));
        store.write(&state("one"))?;
        fs::remove_file(&store.copy)?;
        assert_eq!(read(&store), saved("one", true));
        Ok(())
    }

    #[test]
    fn a_write_that_fails_says_so_and_leaves_the_copy() -> TestResult {
        let dir = tempfile::tempdir()?;
        let mut store = store(&dir);
        store.write(&state("one"))?;
        let copy = fs::read(&store.copy)?;
        // The temp file can't be made: what a full disk or a folder that
        // can't be written does.
        fs::create_dir(dir.path().join("license.tmp"))?;
        assert!(matches!(
            store.write(&state("two")),
            Err(SaveError::Write(_))
        ));
        assert_eq!(read(&store), saved("one", false));
        assert_eq!(fs::read(&store.copy)?, copy);
        fs::remove_dir(dir.path().join("license.tmp"))?;
        // Written, but it doesn't read back.
        store.unseal = |_| Err("no".to_owned());
        assert_eq!(store.write(&state("two")), Err(SaveError::ReadBack));
        assert_eq!(fs::read(&store.copy)?, copy);
        Ok(())
    }
}
