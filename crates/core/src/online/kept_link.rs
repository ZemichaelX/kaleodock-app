//! The calendar link's file, and what happens when it can't be deleted: a
//! link the user removed must not come back at the next start. If another
//! program holds the file, it is emptied instead; if that fails too, a mark
//! beside it says the link is removed, and every start tries again.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::warn;

#[derive(Serialize, Deserialize)]
struct Stored {
    link: String,
}

/// A removed link that is still on the PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// Marked as removed: it is not used again.
    Unused,
    /// The mark couldn't be written either: the next start would use it.
    Returns,
}

/// Where the link is kept.
#[derive(Debug, Clone)]
pub struct KeptLink {
    file: PathBuf,
}

impl KeptLink {
    #[must_use]
    pub fn at(file: PathBuf) -> Self {
        Self { file }
    }

    /// There while a removed link's file couldn't be deleted.
    fn mark(&self) -> PathBuf {
        self.file.with_extension("removed")
    }

    /// The link to use, or what is left of a removed one after another try
    /// at deleting it.
    #[must_use]
    pub fn load(&self) -> (Option<String>, Option<Left>) {
        self.load_with(clear)
    }

    fn load_with(&self, clear: impl Fn(&Path) -> io::Result<()>) -> (Option<String>, Option<Left>) {
        // Can't tell counts as marked: better no calendar than a removed one.
        if self.mark().try_exists().unwrap_or(true) {
            return (None, self.remove_with(clear));
        }
        let link = fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
            .map(|stored| stored.link);
        (link, None)
    }

    /// Keeps `link` in place of any other.
    ///
    /// # Errors
    ///
    /// When it isn't saved, or an older link's mark stays and would hide it.
    pub fn save(&self, link: &str) -> io::Result<()> {
        let bytes = serde_json::to_vec(&Stored {
            link: link.to_owned(),
        })?;
        taskbar_guard::atomic::write(&self.file, &bytes).inspect_err(|_| {
            // What was written on the way holds the link too.
            let _ = clear(&self.file.with_extension("tmp"));
        })?;
        gone(fs::remove_file(self.mark()))
    }

    /// Deletes the link. `None` once it is off this PC.
    #[must_use]
    pub fn remove(&self) -> Option<Left> {
        self.remove_with(clear)
    }

    fn remove_with(&self, clear: impl Fn(&Path) -> io::Result<()>) -> Option<Left> {
        // A crash while saving can leave the link in the temporary file.
        let cleared = clear(&self.file).and_then(|()| clear(&self.file.with_extension("tmp")));
        let Err(err) = cleared else {
            // A mark with no link behind it hides nothing.
            if let Err(err) = gone(fs::remove_file(self.mark())) {
                warn!(%err, "calendar: mark kept");
            }
            return None;
        };
        warn!(%err, "calendar: link file kept");
        match fs::write(self.mark(), []) {
            Ok(()) => Some(Left::Unused),
            Err(err) => {
                warn!(%err, "calendar: link not marked as removed");
                Some(Left::Returns)
            }
        }
    }
}

/// No file is as good as a deleted one.
fn gone(deleted: io::Result<()>) -> io::Result<()> {
    deleted.or_else(|err| match err.kind() {
        io::ErrorKind::NotFound => Ok(()),
        _ => Err(err),
    })
}

/// Deletes the file, or else empties it.
fn clear(file: &Path) -> io::Result<()> {
    gone(fs::remove_file(file)).or_else(|_| fs::write(file, []))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://fieldnote.example/secret.ics";

    fn kept() -> io::Result<(tempfile::TempDir, KeptLink)> {
        let dir = tempfile::tempdir()?;
        let kept = KeptLink::at(dir.path().join("calendar.json"));
        kept.save(LINK)?;
        Ok((dir, kept))
    }

    fn held(_: &Path) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }

    #[test]
    fn a_removed_link_is_off_the_pc() -> io::Result<()> {
        let (dir, kept) = kept()?;
        fs::write(dir.path().join("calendar.tmp"), LINK)?;
        assert_eq!(kept.load(), (Some(LINK.to_owned()), None));
        assert_eq!(kept.remove(), None);
        assert_eq!(kept.load(), (None, None));
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        assert_eq!(kept.remove(), None);
        Ok(())
    }

    #[test]
    fn a_link_that_can_t_be_deleted_is_not_used_again() -> io::Result<()> {
        let (dir, kept) = kept()?;
        assert_eq!(kept.remove_with(held), Some(Left::Unused));
        assert!(fs::read_to_string(dir.path().join("calendar.json"))?.contains(LINK));
        // Every start while the file is held.
        assert_eq!(kept.load_with(held), (None, Some(Left::Unused)));
        assert_eq!(kept.load_with(held), (None, Some(Left::Unused)));
        // The first start after that deletes it.
        assert_eq!(kept.load(), (None, None));
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        Ok(())
    }

    #[test]
    fn a_new_link_replaces_a_removed_one() -> io::Result<()> {
        let (_dir, kept) = kept()?;
        assert_eq!(kept.remove_with(held), Some(Left::Unused));
        kept.save("https://fieldnote.example/new.ics")?;
        assert_eq!(
            kept.load(),
            (Some("https://fieldnote.example/new.ics".to_owned()), None)
        );
        Ok(())
    }

    #[test]
    fn a_link_that_can_t_be_saved_leaves_no_copy() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        // A folder in the file's place: nothing can be moved over it.
        fs::create_dir(dir.path().join("calendar.json"))?;
        let kept = KeptLink::at(dir.path().join("calendar.json"));
        assert!(kept.save(LINK).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        assert_eq!(kept.load(), (None, None));
        Ok(())
    }

    #[test]
    fn a_link_that_can_t_be_marked_is_said_to_return() -> io::Result<()> {
        let (dir, kept) = kept()?;
        // A folder in the mark's place: no file can be written there.
        fs::create_dir(dir.path().join("calendar.removed"))?;
        assert_eq!(kept.remove_with(held), Some(Left::Returns));
        Ok(())
    }

    /// Windows itself refusing, as when a backup program has the file open.
    #[cfg(windows)]
    #[test]
    fn a_file_another_program_holds_is_marked_then_deleted() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;

        const FILE_SHARE_READ: u32 = 1;
        let (dir, kept) = kept()?;
        let holder = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(dir.path().join("calendar.json"))?;
        assert_eq!(kept.remove(), Some(Left::Unused));
        assert_eq!(kept.load(), (None, Some(Left::Unused)));
        drop(holder);
        assert_eq!(kept.load(), (None, None));
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        Ok(())
    }
}
