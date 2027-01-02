//! That Windows' blur stays black on this PC, kept from one start to the
//! next (KD-351).
//!
//! It takes two looks at an open menu or panel to find out (`blur`), and
//! until then the popups are near-black. So the finding is written down in
//! the app's own folder, with what it was found with: the app's build, the
//! Windows build and the graphics adapters with their drivers. While all of
//! it is the same, the popups are solid from the first one on. Once any of it
//! changed, the blur may have come right, and it is judged anew.
//!
//! Beside it a doubt (KD-398): the blur was black here once, if only until
//! its glass was made anew. Then the popups that can't be judged before they
//! are read, Kaleo's Alt+Tab and the previews, are solid from the start until
//! another popup's blur is seen to be real. It outlives a new version of the
//! app, and is gone once the blur is real without a new glass.
//!
//! And that the blur was real here (KD-690): one that is black later, as
//! after a night asleep, comes right again, so it is not written down as
//! black for good.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "blur.json";
/// There and empty while there is a doubt.
const DOUBT: &str = "blur-doubt";
/// With which Windows and drivers the blur was last seen to be real.
const REAL: &str = "blur-real.json";

/// What a finding holds for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Here {
    /// The app's version and the commit it was built from.
    pub app: String,
    pub windows: String,
    /// Each graphics adapter with its driver's version.
    pub graphics: Vec<String>,
}

/// What the file says about this start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// The blur was never found black here.
    Nothing,
    /// It stays black with this app, Windows and driver.
    Black,
    /// It was black with another one of the three, or the file can't be
    /// understood: it is judged anew.
    Outdated,
}

fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Looks the finding up. `here` is only asked for where there is one.
#[must_use]
pub fn kept(dir: &Path, here: impl FnOnce() -> Here) -> Kept {
    let text = match std::fs::read(file(dir)) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Kept::Nothing,
        Err(_) => return Kept::Outdated,
    };
    match serde_json::from_slice::<Here>(&text) {
        Ok(then) if then == here() => Kept::Black,
        _ => Kept::Outdated,
    }
}

/// Writes down that the blur stays black with what is `here`.
///
/// # Errors
/// The file can't be written: the next start judges anew.
pub fn keep(dir: &Path, here: &Here) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(here)?;
    taskbar_guard::atomic::write(&file(dir), &text)
}

/// The finding no longer holds.
///
/// # Errors
/// The file is there and can't be deleted.
pub fn forget(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(file(dir)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Writes down that the blur is real with what is `here`.
///
/// # Errors
/// The file can't be written: a black blur is then believed for good.
pub fn saw_real(dir: &Path, here: &Here) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(here)?;
    taskbar_guard::atomic::write(&dir.join(REAL), &text)
}

/// Whether the blur was seen to be real with this Windows and these drivers,
/// whichever version of the app saw it.
#[must_use]
pub fn was_real(dir: &Path, here: &Here) -> bool {
    std::fs::read(dir.join(REAL))
        .ok()
        .and_then(|text| serde_json::from_slice::<Here>(&text).ok())
        .is_some_and(|then| then.windows == here.windows && then.graphics == here.graphics)
}

/// Whether the blur was black here once.
#[must_use]
pub fn doubted(dir: &Path) -> bool {
    dir.join(DOUBT).exists()
}

/// The blur was black here.
///
/// # Errors
/// The file can't be written: the next start doesn't know.
pub fn doubt(dir: &Path) -> io::Result<()> {
    if doubted(dir) {
        return Ok(());
    }
    taskbar_guard::atomic::write(&dir.join(DOUBT), b"")
}

/// The blur is real here without a new glass.
///
/// # Errors
/// The file is there and can't be deleted.
pub fn trust(dir: &Path) -> io::Result<()> {
    match std::fs::remove_file(dir.join(DOUBT)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Here {
        Here {
            app: "1.0.0 (935af6e0)".into(),
            windows: "Windows 11 24H2 (build 26100.4652)".into(),
            graphics: vec![
                "10de:2684 32.0.15.6094".into(),
                "1414:8c 10.0.26100.1".into(),
            ],
        }
    }

    #[test]
    fn a_black_blur_is_known_at_the_next_start() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        assert_eq!(kept(dir.path(), here), Kept::Nothing);
        keep(dir.path(), &here())?;
        assert_eq!(kept(dir.path(), here), Kept::Black);
        forget(dir.path())?;
        assert_eq!(kept(dir.path(), here), Kept::Nothing);
        forget(dir.path())
    }

    #[test]
    fn another_app_windows_or_driver_is_judged_anew() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let was = |change: fn(&mut Here)| {
            let mut was = here();
            change(&mut was);
            was
        };
        for was in [
            was(|was| was.app = "0.9.9 (935af6e0)".into()),
            was(|was| was.app = "1.0.0 (b9a0ced0)".into()),
            was(|was| was.windows = "Windows 11 23H2 (build 22631.1)".into()),
            was(|was| was.graphics[0] = "10de:2684 32.0.15.7000".into()),
            was(|was| was.graphics.truncate(1)),
        ] {
            keep(dir.path(), &was)?;
            assert_eq!(kept(dir.path(), here), Kept::Outdated, "{was:?}");
        }
        std::fs::write(file(dir.path()), "{")?;
        assert_eq!(kept(dir.path(), here), Kept::Outdated);
        Ok(())
    }

    #[test]
    fn a_doubt_outlives_a_finding_that_no_longer_holds() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        assert!(!doubted(dir.path()));
        doubt(dir.path())?;
        doubt(dir.path())?;
        keep(dir.path(), &here())?;
        forget(dir.path())?;
        assert!(doubted(dir.path()));
        trust(dir.path())?;
        assert!(!doubted(dir.path()));
        trust(dir.path())
    }

    #[test]
    fn a_blur_that_was_real_is_known_by_windows_and_the_drivers() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        assert!(!was_real(dir.path(), &here()));
        saw_real(dir.path(), &here())?;
        assert!(was_real(dir.path(), &here()));
        let mut now = here();
        now.app = "1.0.1 (b9a0ced0)".into();
        assert!(was_real(dir.path(), &now));
        now.graphics[0] = "10de:2684 32.0.15.7000".into();
        assert!(!was_real(dir.path(), &now));
        now = here();
        now.windows = "Windows 11 26H2 (build 26300.10251)".into();
        assert!(!was_real(dir.path(), &now));
        std::fs::write(dir.path().join(REAL), "{")?;
        assert!(!was_real(dir.path(), &here()));
        Ok(())
    }

    /// Asking for the driver costs a little: not on a PC with a real blur.
    #[test]
    fn a_pc_with_a_real_blur_is_asked_nothing() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let asked = std::cell::Cell::new(false);
        let found = kept(dir.path(), || {
            asked.set(true);
            here()
        });
        assert_eq!((found, asked.get()), (Kept::Nothing, false));
        Ok(())
    }
}
