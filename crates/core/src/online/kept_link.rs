//! The calendar link's file, and what happens when it can't be deleted or
//! read. A link the user removed must not come back at the next start: if
//! another program holds the file, it is emptied instead; if that fails too,
//! a mark beside it says the link is removed, and every start tries again.
//! A file that can't be read at the start, after three seconds of tries, is
//! left as it is for the whole run (the rule settings.json has).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::warn;

/// The file the link is in, and the mark of one that was removed.
pub const FILE: &str = "calendar.json";
pub const MARK: &str = "calendar.removed";

/// How often a file another program holds is tried, [`TRY_EVERY`] apart: for
/// a change, and at the start.
const TRIES: u32 = 5;
const TRIES_AT_START: u32 = 60;
const TRY_EVERY: Duration = Duration::from_millis(50);

#[derive(Serialize, Deserialize)]
struct Stored {
    link: String,
}

/// A link that is on the PC and not in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// Removed, and marked so: it is not used again.
    Unused,
    /// Removed, but the mark couldn't be written either: the next start
    /// would use it.
    Returns,
    /// The file couldn't be read at the start. There may be a link in it, so
    /// this run changes nothing.
    Unread,
}

/// Where the link is kept.
#[derive(Debug, Clone)]
pub struct KeptLink {
    dir: PathBuf,
}

impl KeptLink {
    #[must_use]
    pub fn in_dir(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn file(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// There while a removed link's file couldn't be deleted.
    fn mark(&self) -> PathBuf {
        self.dir.join(MARK)
    }

    /// Where [`taskbar_guard::atomic::write`] puts the link on its way.
    fn on_its_way(&self) -> PathBuf {
        self.file().with_extension("tmp")
    }

    /// The link to use, or what is left of one that isn't. A removed one is
    /// tried again. Takes up to six seconds if another program holds the
    /// files.
    #[must_use]
    pub fn load(&self) -> (Option<String>, Option<Left>) {
        self.load_with(TRIES_AT_START, clear)
    }

    fn load_with(
        &self,
        tries: u32,
        clear: impl Fn(&Path) -> io::Result<()>,
    ) -> (Option<String>, Option<Left>) {
        match patiently(tries, || self.mark().try_exists()) {
            Ok(false) => {}
            Ok(true) => return (None, self.remove_with(clear)),
            Err(err) => {
                warn!(%err, "calendar: can't tell whether the link was removed");
                return (None, Some(Left::Unread));
            }
        }
        match patiently(tries, || fs::read(self.file())) {
            Ok(bytes) => {
                let stored = serde_json::from_slice::<Stored>(&bytes);
                (stored.ok().map(|stored| stored.link), None)
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => (None, None),
            Err(err) => {
                warn!(%err, "calendar: link file can't be read, left alone");
                (None, Some(Left::Unread))
            }
        }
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
        patiently(TRIES, || taskbar_guard::atomic::write(&self.file(), &bytes)).inspect_err(
            |_| {
                // What was written on the way holds the link too.
                let _ = clear(&self.on_its_way());
            },
        )?;
        patiently(TRIES, || gone(fs::remove_file(self.mark())))
    }

    /// Deletes the link. `None` once it is off this PC.
    #[must_use]
    pub fn remove(&self) -> Option<Left> {
        self.remove_with(clear)
    }

    fn remove_with(&self, clear: impl Fn(&Path) -> io::Result<()>) -> Option<Left> {
        // A crash while saving can leave the link in the temporary file.
        let cleared = clear(&self.file()).and_then(|()| clear(&self.on_its_way()));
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

/// What came of [`Linked::keep`].
#[derive(Debug)]
pub enum Kept {
    Saved,
    NotSaved(io::Error),
    /// The user removed the calendar, or asked for another one, while this
    /// one was being read: theirs stands.
    Overtaken,
}

/// The link this run uses, in step with its file. Reading a calendar takes
/// seconds, and the user can remove it or paste another meanwhile, in
/// another widget or in Settings: the last thing they asked for wins.
#[derive(Debug)]
pub struct Linked {
    kept: KeptLink,
    link: Option<String>,
    left: Option<Left>,
    loaded: bool,
    /// Counts what the user asked for.
    asked: u64,
}

impl Linked {
    #[must_use]
    pub fn new(kept: KeptLink) -> Self {
        Self {
            kept,
            link: None,
            left: None,
            loaded: false,
            asked: 0,
        }
    }

    /// The file, to [`KeptLink::load`] without holding this.
    #[must_use]
    pub fn kept(&self) -> KeptLink {
        self.kept.clone()
    }

    /// What the file had at the start.
    pub fn loaded(&mut self, (link, left): (Option<String>, Option<Left>)) {
        self.link = link;
        self.left = left;
        self.loaded = true;
    }

    /// The file was looked at. Until then there is nothing to say.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_deref()
    }

    #[must_use]
    pub fn left(&self) -> Option<Left> {
        self.left
    }

    /// The user pasted a link. Its calendar is read next, then
    /// [`Self::keep`] gets what this returned.
    pub fn ask(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// The calendar at `link` read fine: keeps it, if nothing was asked for
    /// since.
    pub fn keep(&mut self, asked: u64, link: String) -> Kept {
        if asked != self.asked {
            return Kept::Overtaken;
        }
        if self.left == Some(Left::Unread) {
            return Kept::NotSaved(io::ErrorKind::ResourceBusy.into());
        }
        if let Err(err) = self.kept.save(&link) {
            return Kept::NotSaved(err);
        }
        self.link = Some(link);
        self.left = None;
        Kept::Saved
    }

    /// The user removed the calendar. Not in a run that couldn't read it.
    pub fn remove(&mut self) {
        self.asked += 1;
        if self.left != Some(Left::Unread) {
            self.link = None;
            self.left = self.kept.remove();
        }
    }
}

/// Another program (a virus scanner, a backup) may hold a file for a moment.
/// One that isn't there needs no patience.
fn patiently<T>(tries: u32, work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..tries {
        match work() {
            Err(err) if err.kind() != io::ErrorKind::NotFound => thread::sleep(TRY_EVERY),
            done => return done,
        }
    }
    work()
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
    patiently(TRIES, || {
        gone(fs::remove_file(file)).or_else(|_| fs::write(file, []))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://fieldnote.example/secret.ics";

    fn kept() -> io::Result<(tempfile::TempDir, KeptLink)> {
        let dir = tempfile::tempdir()?;
        let kept = KeptLink::in_dir(dir.path().to_owned());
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
        assert_eq!(kept.load_with(1, held), (None, Some(Left::Unused)));
        assert_eq!(kept.load_with(1, held), (None, Some(Left::Unused)));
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
        let kept = KeptLink::in_dir(dir.path().to_owned());
        assert!(kept.save(LINK).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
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

    /// A folder in the file's place: it can't be read, and it is there.
    #[test]
    fn a_file_that_can_t_be_read_is_not_a_missing_one() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let kept = KeptLink::in_dir(dir.path().to_owned());
        assert_eq!(kept.load(), (None, None));
        fs::create_dir(dir.path().join(FILE))?;
        let mut linked = Linked::new(kept.clone());
        linked.loaded(kept.load_with(2, clear));
        assert_eq!(linked.left(), Some(Left::Unread));
        // The run writes nothing to it, whatever is asked.
        fs::remove_dir(dir.path().join(FILE))?;
        kept.save(LINK)?;
        let asked = linked.ask();
        assert!(matches!(
            linked.keep(asked, "https://fieldnote.example/new.ics".into()),
            Kept::NotSaved(_)
        ));
        linked.remove();
        assert_eq!((linked.link(), linked.left()), (None, Some(Left::Unread)));
        // The next start has it.
        assert_eq!(kept.load(), (Some(LINK.to_owned()), None));
        Ok(())
    }

    #[test]
    fn a_file_held_for_a_moment_is_waited_for() -> io::Result<()> {
        assert_eq!(TRY_EVERY * TRIES_AT_START, Duration::from_secs(3));
        let tried = std::cell::Cell::new(0);
        let held_twice = || {
            tried.set(tried.get() + 1);
            if tried.get() < 3 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(LINK)
        };
        assert_eq!(patiently(TRIES, held_twice)?, LINK);
        // One that isn't there is not waited for.
        tried.set(0);
        let missing = || {
            tried.set(tried.get() + 1);
            Err::<(), _>(io::ErrorKind::NotFound.into())
        };
        assert!(patiently(TRIES, missing).is_err());
        assert_eq!(tried.get(), 1);
        Ok(())
    }

    /// KD-073: Remove in Settings while a widget still reads the calendar.
    #[test]
    fn a_calendar_removed_while_it_is_read_stays_removed() -> io::Result<()> {
        let (_dir, kept) = kept()?;
        let mut linked = Linked::new(kept.clone());
        linked.loaded(kept.load());
        assert_eq!(linked.link(), Some(LINK));
        let asked = linked.ask();
        linked.remove();
        let new = "https://fieldnote.example/new.ics";
        assert!(matches!(linked.keep(asked, new.into()), Kept::Overtaken));
        assert_eq!(linked.link(), None);
        assert_eq!(kept.load(), (None, None));
        Ok(())
    }

    #[test]
    fn the_last_link_pasted_wins() -> io::Result<()> {
        let (_dir, kept) = kept()?;
        let mut linked = Linked::new(kept.clone());
        linked.loaded(kept.load());
        let (slow, last) = (linked.ask(), linked.ask());
        let new = "https://fieldnote.example/new.ics";
        assert!(matches!(linked.keep(last, new.into()), Kept::Saved));
        assert!(matches!(linked.keep(slow, LINK.into()), Kept::Overtaken));
        assert_eq!(linked.link(), Some(new));
        assert_eq!(kept.load(), (Some(new.to_owned()), None));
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
