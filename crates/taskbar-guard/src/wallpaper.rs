//! Shows a Scene's wallpaper and puts the user's own back (the owner's
//! ruling, 23 Dec 2026, docs/wallpapers.md):
//!
//! - One the user picks for the desktop, in Kaleo or in Windows, is the
//!   user's: it stays after every ending.
//! - A Scene's is Kaleo's. What was there before goes to a journal on disk
//!   *before* the first change, so any process can put it back: the app at
//!   Alt+0 and at quit, the watchdog after a crash, the uninstaller.
//! - What the user changed meanwhile wins, screen by screen, and is what
//!   the next put-back returns to.
//!
//! The rules are here and pure; [`windows`] is Windows' documented
//! `IDesktopWallpaper`. The app has them as `kaleo_core::wallpapers::back`.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::atomic;

#[cfg(windows)]
pub mod windows;

/// Windows' "Fill" (`DWPOS_FILL`): how Kaleo shows a picture.
pub const FILL: i32 = 4;

const VERSION: u32 = 1;
const JOURNAL: &str = "wallpaper-journal.json";
const PICKED: &str = "wallpaper-picked.json";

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
    pub colour: u32,
    pub slides: Option<Slides>,
    /// Windows Spotlight changes the picture. No documented call turns it
    /// on again.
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
    ours: Vec<String>,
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
    /// The journal can't be read, so what is there stays.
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
    dir.join(JOURNAL).exists()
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

    fn forget(&self) -> io::Result<()> {
        match std::fs::remove_file(self.dir.join(JOURNAL)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }

    /// Shows a Scene's wallpaper. `anyway`: the user knows that what is
    /// there can't be put back as it was.
    ///
    /// # Errors
    /// The journal couldn't be written, and then nothing was changed; or
    /// Windows refused, and then what was there is back.
    pub fn scene(&self, file: &Path, anyway: bool) -> io::Result<Shown> {
        let now = self.walls.read()?;
        // One that can't be read tells nothing: what is there now is what
        // can be put back.
        let journal = self.journal().unwrap_or_default();
        self.change(file, anyway, &now, journal)
    }

    /// The Scene's own picture is another one now (its folder turned). It
    /// comes up only where the Scene's last one still is.
    ///
    /// # Errors
    /// As [`Keeper::scene`].
    pub fn scene_turned(&self, file: &Path) -> io::Result<Shown> {
        let now = self.walls.read()?;
        match self.journal()? {
            Some(journal) if journal.all_ours(&now) => self.change(file, true, &now, Some(journal)),
            _ => Ok(Shown::Theirs),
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
        self.save(JOURNAL, &next)?;
        if let Err(err) = self.fill(file) {
            // Half a change is still Kaleo's.
            let _ = self.put_back();
            return Err(err);
        }
        next.ours = vec![file.to_owned()];
        self.save(JOURNAL, &next)?;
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
    /// Windows refused, or it couldn't be noted.
    pub fn pick(&self, file: &Path) -> io::Result<()> {
        let file = text(file)?;
        let now = self.walls.read()?;
        match self.journal() {
            Ok(Some(mut journal)) if journal.all_ours(&now) => {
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
                self.save(JOURNAL, &journal)?;
            }
            _ => {
                self.fill(file)?;
                self.forget()?;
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
    /// Windows doesn't say.
    pub fn has_pick(&self) -> io::Result<bool> {
        let Some(picked) = self.load::<String>(PICKED)? else {
            return Ok(false);
        };
        let now = self.walls.read()?;
        Ok(match self.journal()? {
            Some(journal) => journal.owed(&now),
            None => now,
        }
        .all_show(&picked))
    }

    /// Puts back what was there before the first Scene, but for what the
    /// user changed since. Does nothing the second time.
    ///
    /// # Errors
    /// Windows refused. The journal stays, for the next try.
    pub fn put_back(&self) -> io::Result<Back> {
        if !self.owes() {
            return Ok(Back::Nothing);
        }
        let journal = match self.journal() {
            Ok(Some(journal)) => journal,
            Ok(None) => return Ok(Back::Nothing),
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                self.forget()?;
                return Ok(Back::Lost);
            }
            Err(err) => return Err(err),
        };
        let now = self.walls.read()?;
        let owed = journal.owed(&now);
        if owed == now {
            self.forget()?;
            return Ok(Back::Theirs);
        }
        self.restore(&owed)?;
        self.forget()?;
        Ok(owed.trouble().map_or(Back::Done, Back::Nearly))
    }

    fn restore(&self, owed: &Background) -> io::Result<()> {
        self.walls.set_position(owed.position)?;
        if let Some(slides) = &owed.slides
            && slides.items.iter().any(|item| Path::new(item).exists())
        {
            return self.walls.start_slides(slides);
        }
        // A picture that is gone gives way to another screen's, or to the
        // background colour: a Scene's never stays.
        let Some(spare) = owed.screens.iter().find(|screen| there(&screen.file)) else {
            return self.walls.show_colour();
        };
        self.walls.show(None, &spare.file)?;
        for screen in &owed.screens {
            if there(&screen.file) && !same(&screen.file, &spare.file) {
                self.walls.show(Some(&screen.id), &screen.file)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests;
