//! Shows a Scene's wallpaper and puts the user's own back (the owner's
//! ruling, 23 Dec 2026, docs/wallpapers.md):
//!
//! - One the user picks for the desktop, in Kaleo or in Windows, is the
//!   user's: it stays after every ending.
//! - A Scene's is Kaleo's. What was there before goes to a journal on disk
//!   *before* the first change, so any process can put it back: the app at
//!   Alt+0 and at quit, the watchdog after a crash, the uninstaller.
//! - The same facts are in a second file, written before the journal, which
//!   takes over when the journal can't be read. Both go only once Windows
//!   was seen to show the user's own again. While neither can be read no
//!   Scene touches the wallpaper: a journal that can't be read never means
//!   that nothing was changed (KD-094).
//! - What the user changed meanwhile wins, screen by screen, and is what
//!   the next put-back returns to.
//!
//! The rules are here and pure; [`windows`] is Windows' documented
//! `IDesktopWallpaper`. The app has them as `kaleo_core::wallpapers::back`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::atomic;
use crate::journal::{READ_WITHIN, patiently};

#[cfg(windows)]
pub mod windows;

/// Windows' "Fill" (`DWPOS_FILL`): how Kaleo shows a picture.
pub const FILL: i32 = 4;

const VERSION: u32 = 1;
const JOURNAL: &str = "wallpaper-journal.json";
/// The second copy. Every version of Kaleo reads it, so its shape only ever
/// gains fields, and its `version` isn't looked at.
const COPY: &str = "wallpaper-before.json";
const PICKED: &str = "wallpaper-picked.json";

/// How long Windows has to show what was put back.
const SEEN_WITHIN: Duration = Duration::from_secs(2);

/// What one screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// Windows' own id for it.
    pub id: String,
    /// The picture's file; empty for the background colour alone.
    pub file: String,
}

/// Windows' own slideshow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slides {
    /// One folder, or some files of one.
    pub items: Vec<String>,
    pub shuffle: bool,
    pub every_ms: u32,
}

/// Everything Windows has set for the desktop's background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Background {
    /// The connected ones.
    pub screens: Vec<Screen>,
    /// Fill, fit, stretch and so on, as Windows numbers them.
    pub position: i32,
    /// Behind and around the picture, 0x00BBGGRR. Kaleo never changes it.
    #[serde(default)]
    pub colour: u32,
    pub slides: Option<Slides>,
    /// Windows Spotlight changes the picture. No documented call turns it
    /// on again.
    #[serde(default)]
    pub spotlight: bool,
}

/// Why something can't be put back as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// Windows Spotlight can only be turned on again by the user.
    Spotlight,
    /// The picture's file isn't there any more. Windows shows a copy of its
    /// own, until the wallpaper changes.
    FileGone,
}

/// Windows' wallpaper. A seam, so the rules are tested on any OS.
pub trait Walls {
    /// What is there, once a change that is on its way has come.
    ///
    /// # Errors
    /// Windows doesn't say.
    fn read(&self) -> io::Result<Background>;
    /// Shows a file on one screen, or on all of them, also ones that are
    /// connected later. This ends a slideshow. Comes back when it is up,
    /// as do the others.
    ///
    /// # Errors
    /// Windows refused, or doesn't show it in time.
    fn show(&self, screen: Option<&str>, file: &str) -> io::Result<()>;
    /// Shows the background colour alone, on every screen.
    ///
    /// # Errors
    /// As [`Walls::show`].
    fn show_colour(&self) -> io::Result<()>;
    /// # Errors
    /// As [`Walls::show`].
    fn set_position(&self, position: i32) -> io::Result<()>;
    /// # Errors
    /// As [`Walls::show`].
    fn start_slides(&self, slides: &Slides) -> io::Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Journal {
    version: u32,
    /// What goes back.
    before: Background,
    /// The files Kaleo showed for a Scene: the last one, and while it
    /// changes also the one before, as a crash can leave either up.
    #[serde(default)]
    ours: Vec<String>,
}

/// What the journal and its copy say together.
enum Kept {
    /// No Scene has changed the wallpaper.
    Nothing,
    Known(Journal),
    /// The journal is damaged or from another version. This is the copy's.
    Copy(Journal),
    /// Another program holds the journal. The copy's, if that can be read.
    Held(Option<Journal>),
    /// Something was changed, and neither file says what was there.
    Lost,
}

/// Whether a file can't be read just now, unlike one whose contents are no use.
fn held<T>(read: &io::Result<T>) -> bool {
    matches!(read, Err(err) if err.kind() != io::ErrorKind::InvalidData)
}

/// Windows' paths don't care about case.
fn same(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

fn there(file: &str) -> bool {
    !file.is_empty() && Path::new(file).is_file()
}

fn text(file: &Path) -> io::Result<&str> {
    file.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a Unicode path"))
}

impl Background {
    /// The picture for screens whose own is gone: another screen's.
    fn spare(&self) -> Option<&str> {
        let mut files = self.screens.iter().map(|screen| screen.file.as_str());
        files.find(|file| there(file))
    }

    fn slides_there(&self) -> Option<&Slides> {
        let there = |slides: &&Slides| slides.items.iter().any(|item| Path::new(item).exists());
        self.slides.as_ref().filter(there)
    }

    /// Whether this is what Windows shows, as near as it can be shown.
    fn is_up(&self, now: &Background) -> bool {
        if self.slides_there().is_some() {
            return now.slides.is_some();
        }
        now.slides.is_none()
            && now.screens.iter().all(|screen| {
                let own = self.screens.iter().find(|own| own.id == screen.id);
                let file = own
                    .map(|own| own.file.as_str())
                    .filter(|file| there(file))
                    .or_else(|| self.spare())
                    .unwrap_or_default();
                same(&screen.file, file)
            })
    }

    fn all_show(&self, file: &str) -> bool {
        self.slides.is_none()
            && !self.screens.is_empty()
            && self.screens.iter().all(|screen| same(&screen.file, file))
    }

    /// What keeps it from being put back once it was changed.
    #[must_use]
    pub fn trouble(&self) -> Option<Trouble> {
        if self.spotlight {
            return Some(Trouble::Spotlight);
        }
        let gone = match &self.slides {
            Some(slides) => !slides.items.iter().any(|item| Path::new(item).exists()),
            None => self
                .screens
                .iter()
                .any(|screen| !screen.file.is_empty() && !there(&screen.file)),
        };
        gone.then_some(Trouble::FileGone)
    }
}

impl Journal {
    fn is_ours(&self, file: &str) -> bool {
        self.ours.iter().any(|ours| same(ours, file))
    }

    /// Whether every screen still shows what Kaleo put there.
    fn all_ours(&self, now: &Background) -> bool {
        now.slides.is_none() && now.screens.iter().all(|screen| self.is_ours(&screen.file))
    }

    /// What to return to while Windows shows `now`: everything from before,
    /// but for what the user changed since.
    fn owed(&self, now: &Background) -> Background {
        // A slideshow or a picture on every screen: nothing here is Kaleo's.
        if now.slides.is_some() || !now.screens.iter().any(|screen| self.is_ours(&screen.file)) {
            return now.clone();
        }
        let position = if now.position == FILL {
            self.before.position
        } else {
            now.position
        };
        if self.all_ours(now) {
            return Background {
                position,
                colour: now.colour,
                ..self.before.clone()
            };
        }
        // One screen has the user's own by now, which no slideshow can keep:
        // the others get the picture they had.
        let screens = now
            .screens
            .iter()
            .map(|screen| {
                if !self.is_ours(&screen.file) {
                    return screen.clone();
                }
                let had = self
                    .before
                    .screens
                    .iter()
                    .find(|had| had.id == screen.id)
                    // Connected since.
                    .or(self.before.screens.first());
                Screen {
                    id: screen.id.clone(),
                    file: had.map(|had| had.file.clone()).unwrap_or_default(),
                }
            })
            .collect();
        Background {
            screens,
            position,
            colour: now.colour,
            slides: None,
            spotlight: false,
        }
    }
}

/// What came of showing a Scene's wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Yes,
    /// Nothing was changed: what is there can't be put back as it was, and
    /// the user hasn't said to go on.
    Asks(Trouble),
    /// Nothing was changed: the user has picked another meanwhile.
    Theirs,
    /// Nothing was changed: what the user had couldn't be read, so what is
    /// up stays.
    Left,
}

/// What a put-back did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// No Scene had changed it.
    Nothing,
    Done,
    /// As near as Windows lets: Spotlight stays off, or a file is gone.
    Nearly(Trouble),
    /// The user picked another since. It stays.
    Theirs,
    /// Neither the journal nor its copy says what was there, so what is up
    /// stays.
    Lost,
}

/// The wallpaper, with its journal in `dir`.
#[derive(Debug)]
pub struct Keeper<W> {
    walls: W,
    dir: PathBuf,
}

/// Where the app keeps the journal. The uninstaller deletes the folder, but
/// only after the put-back.
#[must_use]
pub fn journal_dir() -> PathBuf {
    crate::paths::data_dir().join("wallpapers")
}

/// Whether there may be something to put back, without asking Windows.
#[must_use]
pub fn owes(dir: &Path) -> bool {
    dir.join(JOURNAL).exists() || dir.join(COPY).exists()
}

impl<W: Walls> Keeper<W> {
    pub const fn new(walls: W, dir: PathBuf) -> Self {
        Self { walls, dir }
    }

    /// Whether there may be something to put back. Asks Windows nothing.
    #[must_use]
    pub fn owes(&self) -> bool {
        owes(&self.dir)
    }

    fn load<T: DeserializeOwned>(&self, name: &str) -> io::Result<Option<T>> {
        match std::fs::read(self.dir.join(name)) {
            // Cut short or not JSON alike: its contents are no use.
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    fn save<T: Serialize>(&self, name: &str, what: &T) -> io::Result<()> {
        atomic::write(&self.dir.join(name), &serde_json::to_vec_pretty(what)?)
    }

    fn journal(&self) -> io::Result<Option<Journal>> {
        let journal: Option<Journal> = self.load(JOURNAL)?;
        match journal {
            Some(journal) if journal.version != VERSION => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "another version",
            )),
            journal => Ok(journal),
        }
    }

    /// Tries a held journal for a second.
    fn kept(&self) -> Kept {
        let journal = patiently(|| self.journal(), held, READ_WITHIN);
        let copy = || self.load::<Journal>(COPY);
        match journal {
            Ok(Some(journal)) => Kept::Known(journal),
            Ok(None) => match patiently(copy, held, READ_WITHIN) {
                Ok(None) => Kept::Nothing,
                Ok(Some(journal)) => Kept::Known(journal),
                read if held(&read) => Kept::Held(None),
                Err(_) => Kept::Lost,
            },
            journal if held(&journal) => Kept::Held(copy().ok().flatten()),
            Err(_) => match patiently(copy, held, READ_WITHIN) {
                Ok(Some(journal)) => Kept::Copy(journal),
                read if held(&read) => Kept::Held(None),
                _ => Kept::Lost,
            },
        }
    }

    /// Writes what was there, the copy first: at every moment one of the two
    /// is whole.
    fn keep(&self, journal: &Journal) -> io::Result<()> {
        self.save(COPY, journal)?;
        self.save(JOURNAL, journal)
    }

    /// Keeps a file that can't be read beside the others, for a look at it.
    fn set_aside(&self, name: &str) {
        let file = self.dir.join(name);
        // One that stays is met the same way the next time.
        let _ = std::fs::rename(&file, file.with_extension("aside.json"));
    }

    /// The user's own is up. The journal goes last: while it is there the
    /// put-back runs again, and finds nothing to do.
    fn forget(&self) {
        for name in [COPY, JOURNAL] {
            // One that is held is forgotten the next time.
            let _ = std::fs::remove_file(self.dir.join(name));
        }
    }

    /// Shows a Scene's wallpaper. `anyway`: the user knows that what is
    /// there can't be put back as it was.
    ///
    /// # Errors
    /// The journal couldn't be written, and then nothing was changed; or
    /// Windows refused, and then what was there is back.
    pub fn scene(&self, file: &Path, anyway: bool) -> io::Result<Shown> {
        match self.kept() {
            Kept::Nothing => self.change(file, anyway, &self.walls.read()?, None),
            Kept::Known(journal) => self.change(file, anyway, &self.walls.read()?, Some(journal)),
            // The next change has a journal to go by again.
            Kept::Copy(journal) => {
                self.set_aside(JOURNAL);
                self.keep(&journal)?;
                Ok(Shown::Left)
            }
            Kept::Held(_) | Kept::Lost => Ok(Shown::Left),
        }
    }

    /// The Scene's own picture is another one now (its folder turned). It
    /// comes up only where the Scene's last one still is.
    ///
    /// # Errors
    /// As [`Keeper::scene`].
    pub fn scene_turned(&self, file: &Path) -> io::Result<Shown> {
        match self.kept() {
            Kept::Nothing => Ok(Shown::Theirs),
            Kept::Known(journal) => {
                let now = self.walls.read()?;
                if journal.all_ours(&now) {
                    self.change(file, true, &now, Some(journal))
                } else {
                    Ok(Shown::Theirs)
                }
            }
            Kept::Copy(_) | Kept::Held(_) | Kept::Lost => Ok(Shown::Left),
        }
    }

    fn change(
        &self,
        file: &Path,
        anyway: bool,
        now: &Background,
        journal: Option<Journal>,
    ) -> io::Result<Shown> {
        let file = text(file)?;
        let before = journal
            .as_ref()
            .map_or_else(|| now.clone(), |journal| journal.owed(now));
        if let Some(trouble) = before.trouble().filter(|_| !anyway) {
            return Ok(Shown::Asks(trouble));
        }
        let mut next = Journal {
            version: VERSION,
            before,
            ours: journal.map_or_else(Vec::new, |journal| journal.ours),
        };
        next.ours.push(file.to_owned());
        self.keep(&next)?;
        if let Err(err) = self.fill(file) {
            // Half a change is still Kaleo's.
            let _ = self.put_back();
            return Err(err);
        }
        next.ours = vec![file.to_owned()];
        // It is up, and what is kept names it already.
        let _ = self.keep(&next);
        Ok(Shown::Yes)
    }

    /// Fills every screen with `file`, and looks that Windows did.
    fn fill(&self, file: &str) -> io::Result<()> {
        self.walls.show(None, file)?;
        self.walls.set_position(FILL)?;
        if self.walls.read()?.all_show(file) {
            Ok(())
        } else {
            Err(io::Error::other("Windows kept another wallpaper"))
        }
    }

    /// The user picked `file` for the desktop. With a Scene on it is what
    /// comes back after it; else it comes up now, and stays.
    ///
    /// # Errors
    /// Windows refused, or it couldn't be noted. While the journal is held
    /// nothing is changed.
    pub fn pick(&self, file: &Path) -> io::Result<()> {
        let file = text(file)?;
        let now = self.walls.read()?;
        let journal = match self.kept() {
            Kept::Nothing => None,
            Kept::Known(journal) => Some(journal),
            Kept::Copy(journal) => {
                self.set_aside(JOURNAL);
                Some(journal)
            }
            // The user's new one takes the place of the lost one.
            Kept::Lost => {
                self.set_aside(JOURNAL);
                None
            }
            Kept::Held(_) => return Err(unreadable()),
        };
        match journal {
            Some(mut journal) if journal.all_ours(&now) => {
                journal.before = Background {
                    screens: now
                        .screens
                        .iter()
                        .map(|screen| Screen {
                            id: screen.id.clone(),
                            file: file.to_owned(),
                        })
                        .collect(),
                    position: FILL,
                    colour: now.colour,
                    slides: None,
                    spotlight: false,
                };
                self.keep(&journal)?;
            }
            _ => {
                self.fill(file)?;
                self.forget();
            }
        }
        self.save(PICKED, &file)
    }

    /// The file the user last picked in Kaleo.
    #[must_use]
    pub fn picked(&self) -> Option<PathBuf> {
        self.load(PICKED).ok().flatten()
    }

    /// Whether the desktop still has it: not once another was picked in
    /// Windows. With a Scene on, whether it comes back after it.
    ///
    /// # Errors
    /// Windows doesn't say, or what was there can't be read.
    pub fn has_pick(&self) -> io::Result<bool> {
        let Some(picked) = self.load::<String>(PICKED)? else {
            return Ok(false);
        };
        let now = self.walls.read()?;
        Ok(match self.kept() {
            Kept::Nothing => now,
            Kept::Known(journal) | Kept::Copy(journal) | Kept::Held(Some(journal)) => {
                journal.owed(&now)
            }
            Kept::Held(None) | Kept::Lost => return Err(unreadable()),
        }
        .all_show(&picked))
    }

    /// Puts back what was there before the first Scene, but for what the
    /// user changed since. Does nothing the second time.
    ///
    /// # Errors
    /// Windows refused or doesn't show it, or neither file can be read just
    /// now. Both stay, for the next try.
    pub fn put_back(&self) -> io::Result<Back> {
        let journal = match self.kept() {
            Kept::Nothing => return Ok(Back::Nothing),
            Kept::Known(journal) | Kept::Held(Some(journal)) => journal,
            Kept::Copy(journal) => {
                self.set_aside(JOURNAL);
                journal
            }
            Kept::Held(None) => return Err(unreadable()),
            Kept::Lost => {
                self.set_aside(JOURNAL);
                self.set_aside(COPY);
                return Ok(Back::Lost);
            }
        };
        let now = self.walls.read()?;
        let owed = journal.owed(&now);
        if owed == now {
            self.forget();
            return Ok(Back::Theirs);
        }
        self.restore(&owed)?;
        let up = || self.walls.read().is_ok_and(|now| owed.is_up(&now));
        if !patiently(up, |up| !up, SEEN_WITHIN) {
            return Err(io::Error::other("Windows doesn't show the user's own"));
        }
        self.forget();
        Ok(owed.trouble().map_or(Back::Done, Back::Nearly))
    }

    fn restore(&self, owed: &Background) -> io::Result<()> {
        self.walls.set_position(owed.position)?;
        if let Some(slides) = owed.slides_there() {
            return self.walls.start_slides(slides);
        }
        // A picture that is gone gives way to another screen's, or to the
        // background colour: a Scene's never stays.
        let Some(spare) = owed.spare() else {
            return self.walls.show_colour();
        };
        self.walls.show(None, spare)?;
        for screen in &owed.screens {
            if there(&screen.file) && !same(&screen.file, spare) {
                self.walls.show(Some(&screen.id), &screen.file)?;
            }
        }
        Ok(())
    }
}

fn unreadable() -> io::Error {
    io::Error::other("what the user had can't be read now")
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests;
