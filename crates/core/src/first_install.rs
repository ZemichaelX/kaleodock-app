//! "Start with Windows" is on from a first install (KD-584): once, when the
//! dock has drawn for the first time, Kaleo Dock makes its own `Run` entry.
//! From then on the entry is the user's alone.
//!
//! What says that it is still to do is one empty file in the app's folder.
//! It is made before the first settings are, and only then: a folder with
//! settings or a license in it, from any version, is no first install, so
//! no update and no reinstall that kept them ever turns it on. It stays
//! until a dock has drawn, so a first start that ended before that costs
//! nothing. It goes before the entry is made: whatever comes of that, no
//! later start makes the entry again.

use std::io::{Error, ErrorKind, Result};
use std::path::Path;

use crate::update::UNINSTALL_EXE;

/// There from the first start until the first dock has drawn. Empty.
const MARK: &str = "first-install";

/// Any of these in the folder: Kaleo Dock has been here before.
const BEEN_HERE: [&str; 4] = [
    "settings.json",
    "settings.last-good.json",
    "license.json",
    "license.copy.json",
];

/// What Windows has on Kaleo Dock's start at sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtSignIn {
    /// There is an entry of that name.
    pub entry: bool,
    /// Windows' Startup page or Task Manager has it turned off.
    pub turned_off: bool,
}

/// Before the settings are read or made: marks a first install in `dir`.
///
/// # Errors
/// The mark can't be written. Then this PC starts as Windows does.
pub fn mark(dir: &Path) -> Result<()> {
    // What can't be looked at counts as there.
    let been_here = BEEN_HERE
        .iter()
        .any(|name| dir.join(name).try_exists().unwrap_or(true));
    if been_here {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(MARK), "")
}

/// The dock has drawn: whether `program` is to make its entry now, which is
/// so once in the life of an install. A program no uninstaller lies beside
/// never does, as nothing would take the entry away again.
///
/// # Errors
/// The mark can't be taken away, so nothing may be made.
pub fn take(dir: &Path, program: &Path, windows: AtSignIn) -> Result<bool> {
    let installed = program
        .parent()
        .is_some_and(|folder| folder.join(UNINSTALL_EXE).is_file());
    if !installed || !decided(dir)? {
        return Ok(false);
    }
    Ok(!windows.entry && !windows.turned_off)
}

/// The mark goes: the entry is made now, or the user has chosen in Settings.
/// Says whether it was there.
///
/// # Errors
/// It is there and can't be taken away.
pub fn decided(dir: &Path) -> Result<bool> {
    match std::fs::remove_file(dir.join(MARK)) {
        Ok(()) => Ok(true),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(err) => Err(Error::new(err.kind(), format!("{MARK}: {err}"))),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{AtSignIn, BEEN_HERE, Path, Result, UNINSTALL_EXE, decided, mark, take};

    const NOTHING: AtSignIn = AtSignIn {
        entry: false,
        turned_off: false,
    };

    /// A PC with Kaleo Dock installed and never started.
    struct Pc {
        _folder: tempfile::TempDir,
        data: PathBuf,
        program: PathBuf,
        windows: AtSignIn,
    }

    impl Pc {
        fn new() -> Result<Self> {
            let folder = tempfile::tempdir()?;
            let program = folder.path().join("program");
            std::fs::create_dir_all(&program)?;
            std::fs::write(program.join(UNINSTALL_EXE), "")?;
            Ok(Self {
                data: folder.path().join("data"),
                program: program.join("kaleo-dock.exe"),
                windows: NOTHING,
                _folder: folder,
            })
        }

        /// A start as far as its settings and its license.
        fn starts(&self) -> Result<()> {
            mark(&self.data)?;
            for name in BEEN_HERE {
                std::fs::write(self.data.join(name), "{}")?;
            }
            Ok(())
        }

        /// The dock of that start has drawn.
        fn draws(&mut self) -> Result<()> {
            if take(&self.data, &self.program, self.windows)? {
                self.windows.entry = true;
            }
            Ok(())
        }

        fn runs(&mut self) -> Result<()> {
            self.starts()?;
            self.draws()
        }

        /// The uninstaller: the entry and Windows' note on it go.
        fn uninstalled(&mut self, settings_too: bool) -> Result<()> {
            self.windows = NOTHING;
            if settings_too {
                std::fs::remove_dir_all(&self.data)?;
            }
            Ok(())
        }

        fn is_on(&self) -> bool {
            self.windows.entry && !self.windows.turned_off
        }
    }

    #[test]
    fn a_first_install_starts_with_windows_once_its_dock_has_drawn() -> Result<()> {
        let mut pc = Pc::new()?;
        pc.starts()?;
        assert!(!pc.is_on(), "not before the dock has drawn");
        pc.draws()?;
        assert!(pc.is_on());
        Ok(())
    }

    #[test]
    fn a_first_start_that_ended_before_the_dock_leaves_it_to_the_next() -> Result<()> {
        let mut pc = Pc::new()?;
        pc.starts()?;
        pc.starts()?;
        pc.runs()?;
        assert!(pc.is_on());

        // Ended between the mark and the first settings.
        let mut pc = Pc::new()?;
        mark(&pc.data)?;
        pc.runs()?;
        assert!(pc.is_on());
        Ok(())
    }

    #[test]
    fn turned_off_it_stays_off() -> Result<()> {
        // In our Settings: no entry. In Windows: the entry with a note.
        for off in [
            NOTHING,
            AtSignIn {
                entry: true,
                turned_off: true,
            },
        ] {
            let mut pc = Pc::new()?;
            pc.runs()?;
            pc.windows = off;
            // A restart, an update.
            pc.runs()?;
            assert_eq!(pc.windows, off);
            pc.uninstalled(false)?;
            pc.runs()?;
            assert!(!pc.is_on(), "after a reinstall that kept the settings");
        }
        Ok(())
    }

    #[test]
    fn an_update_from_a_version_without_the_mark_writes_nothing() -> Result<()> {
        for name in BEEN_HERE {
            let mut pc = Pc::new()?;
            std::fs::create_dir_all(&pc.data)?;
            std::fs::write(pc.data.join(name), "{}")?;
            pc.runs()?;
            assert_eq!(pc.windows, NOTHING, "{name}");
        }
        Ok(())
    }

    #[test]
    fn installed_again_without_its_settings_it_is_a_first_install() -> Result<()> {
        let mut pc = Pc::new()?;
        pc.runs()?;
        pc.windows.entry = false;
        pc.uninstalled(true)?;
        pc.runs()?;
        assert!(pc.is_on());
        Ok(())
    }

    #[test]
    fn what_windows_has_already_stays() -> Result<()> {
        for there in [
            AtSignIn {
                entry: false,
                turned_off: true,
            },
            AtSignIn {
                entry: true,
                turned_off: false,
            },
        ] {
            let mut pc = Pc::new()?;
            pc.starts()?;
            assert!(!take(&pc.data, &pc.program, there)?);
            pc.runs()?;
            assert_eq!(pc.windows, NOTHING, "asked once only");
        }
        Ok(())
    }

    #[test]
    fn a_choice_in_settings_before_that_is_the_users() -> Result<()> {
        let mut pc = Pc::new()?;
        pc.starts()?;
        assert!(decided(&pc.data)?);
        pc.draws()?;
        assert!(!pc.is_on());
        assert!(!decided(&pc.data)?);
        Ok(())
    }

    #[test]
    fn a_program_with_no_uninstaller_makes_no_entry() -> Result<()> {
        let mut pc = Pc::new()?;
        pc.starts()?;
        assert!(!take(
            &pc.data,
            Path::new("elsewhere/kaleo-dock.exe"),
            NOTHING
        )?);
        // The installed one still does.
        pc.runs()?;
        assert!(pc.is_on());
        Ok(())
    }
}
