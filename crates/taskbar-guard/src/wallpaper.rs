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
//! - A screen's entry stays until that screen has its own again (KD-121).
//!   One that isn't connected holds up nothing: the others get theirs, and
//!   it gets its own when it is back ([`Keeper::screens_changed`], and every
//!   put-back). Until then it may come back with a Scene's, or with another
//!   screen's that Windows gave it; anything else on it is the user's.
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

/// How many pictures are remembered that a screen may come back with.
const MOST: usize = 16;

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
    /// The connected ones. What goes back also has the ones that aren't
    /// connected just now.
    pub screens: Vec<Screen>,
    /// The ones that aren't connected, where Windows still names their
    /// picture.
    #[serde(default)]
    pub detached: Vec<Screen>,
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
    /// The user chose a colour alone in Windows' Settings.
    #[serde(default)]
    pub plain: bool,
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
    /// changes also the one before, as a crash can leave either up. Empty
    /// once the connected screens have their own again and the journal only
    /// waits for the others.
    #[serde(default)]
    ours: Vec<String>,
    /// A put-back has begun, so a screen may show another's own.
    #[serde(default)]
    back: bool,
    /// What the other screens showed while one was away, or while a put-back
    /// ran: Windows may have given it to that one too.
    #[serde(default)]
    others: Vec<Screen>,
    #[serde(default)]
    away: Vec<Away>,
}

/// A screen of the journal's that went, or wasn't there when the Scene came.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Away {
    id: String,
    /// The Scenes' files it may come back with.
    #[serde(default)]
    shown: Vec<String>,
    /// It is back, with a Scene still on: `shown` is now what Windows gave
    /// it, and another picture on it is the user's.
    #[serde(default)]
    here: bool,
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

/// Adds to a list that a screen which never comes back can't make endless.
/// The first ones stay (it went with one of those) and the last (Windows
/// gave it one of those).
fn add<T>(list: &mut Vec<T>, one: T) {
    if list.len() >= MOST {
        list.remove(MOST / 2);
    }
    list.push(one);
}

fn note(files: &mut Vec<String>, file: &str) {
    if !files.iter().any(|one| same(one, file)) {
        add(files, file.to_owned());
    }
}

fn there(file: &str) -> bool {
    !file.is_empty() && Path::new(file).is_file()
}

fn text(file: &Path) -> io::Result<&str> {
    file.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a Unicode path"))
}

impl Background {
    fn has(&self, id: &str) -> bool {
        self.screens.iter().any(|screen| screen.id == id)
    }

    /// What of it can be there while Windows has `now`'s screens.
    fn on(&self, now: &Background) -> Background {
        let screens = self.screens.iter().filter(|screen| now.has(&screen.id));
        Background {
            screens: screens.cloned().collect(),
            detached: now.detached.clone(),
            ..self.clone()
        }
    }

    /// The picture for a screen: its own, or another's while that is gone.
    /// None for the background colour.
    fn best(&self, id: &str) -> Option<&str> {
        let own = self.screens.iter().find(|screen| screen.id == id);
        own.map(|own| own.file.as_str())
            .filter(|file| there(file))
            .or_else(|| self.spare())
    }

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
        now.slides.is_none() && now.screens.iter().all(|screen| self.has_its_own(screen))
    }

    /// Whether `screen` shows its own picture, or what stands in for it. One
    /// whose file is gone may still show Windows' copy of it.
    fn has_its_own(&self, screen: &Screen) -> bool {
        let own = self.screens.iter().find(|own| own.id == screen.id);
        own.is_some_and(|own| same(&own.file, &screen.file))
            || same(&screen.file, self.best(&screen.id).unwrap_or_default())
    }

    fn all_show(&self, file: &str) -> bool {
        self.slides.is_none()
            && !self.screens.is_empty()
            && self.screens.iter().all(|screen| same(&screen.file, file))
    }

    /// Whether a screen has no picture by name, and the user didn't choose
    /// that.
    fn unnamed(&self) -> bool {
        self.slides.is_none()
            && !self.plain
            && self.screens.iter().any(|screen| screen.file.is_empty())
    }

    /// Windows stops naming a picture for each screen a moment after its
    /// file is gone, as with a colour alone. `last` is the last picture it
    /// was given: with that file gone too, it is what the user had.
    pub fn name_gone(&mut self, last: &str) {
        let none = self.screens.iter().all(|screen| screen.file.is_empty());
        if none && self.unnamed() && !last.is_empty() && !there(last) {
            for screen in &mut self.screens {
                last.clone_into(&mut screen.file);
            }
        }
    }

    /// What keeps it from being put back once it was changed.
    #[must_use]
    pub fn trouble(&self) -> Option<Trouble> {
        if self.spotlight {
            return Some(Trouble::Spotlight);
        }
        let gone = if let Some(slides) = &self.slides {
            !slides.items.iter().any(|item| Path::new(item).exists())
        } else {
            // A colour is on every screen: with a picture on another one, a
            // screen without has lost its own.
            let named = |screen: &Screen| !screen.file.is_empty();
            let some = self.screens.iter().any(named);
            self.screens
                .iter()
                .any(|screen| (some || named(screen)) && !there(&screen.file))
        };
        gone.then_some(Trouble::FileGone)
    }
}

impl Journal {
    fn new(before: Background) -> Self {
        Self {
            version: VERSION,
            before,
            ours: Vec::new(),
            back: false,
            others: Vec::new(),
            away: Vec::new(),
        }
    }

    /// Whether it only waits for screens that aren't there: no Scene has the
    /// wallpaper.
    const fn waits(&self) -> bool {
        self.ours.is_empty()
    }

    /// Whether `screen` has its picture from Kaleo, or from Windows by what
    /// Kaleo did. Never one the user picked on it.
    fn is_ours(&self, screen: &Screen) -> bool {
        let among = |files: &[String]| files.iter().any(|file| same(file, &screen.file));
        // The last one it had itself is its own, whoever else had it.
        let another_s = || {
            let its_last = self.others.iter().rfind(|one| one.id == screen.id);
            let is_it = |one: &Screen| same(&one.file, &screen.file);
            !its_last.is_some_and(is_it) && self.others.iter().any(is_it)
        };
        let away = self.away.iter().find(|away| away.id == screen.id);
        among(&self.ours)
            || (self.back || away.is_some_and(|away| !away.here)) && another_s()
            || away.is_some_and(|away| among(&away.shown))
    }

    /// Whether every screen still shows what Kaleo put there.
    fn all_ours(&self, now: &Background) -> bool {
        now.slides.is_none() && now.screens.iter().all(|screen| self.is_ours(screen))
    }

    /// The entries of the screens that aren't there now. What the user gave
    /// one of them meanwhile is known where Windows names it.
    fn missing(&self, now: &Background) -> Vec<Screen> {
        let entries = self.before.screens.iter();
        entries
            .filter(|entry| !now.has(&entry.id))
            .map(|entry| {
                let named = now.detached.iter().find(|one| one.id == entry.id);
                named
                    .filter(|one| !one.file.is_empty() && !self.is_ours(one))
                    .unwrap_or(entry)
                    .clone()
            })
            .collect()
    }

    /// What to return to while Windows shows `now`: everything from before,
    /// but for what the user changed since. The connected screens first.
    fn owed(&self, now: &Background) -> Background {
        // The user's slideshow is on every screen, also on one that comes
        // back.
        if now.slides.is_some() {
            return now.clone();
        }
        let missing = self.missing(now);
        if !now.screens.iter().any(|screen| self.is_ours(screen)) {
            let mut owed = now.clone();
            owed.screens.extend(missing);
            return owed;
        }
        let position = if now.position == FILL && !self.waits() {
            self.before.position
        } else {
            now.position
        };
        // With the user's own on one screen by now, no slideshow can keep
        // it: the others get the picture they had.
        let all = self.all_ours(now);
        let mut screens: Vec<_> = now
            .screens
            .iter()
            .map(|screen| {
                if !self.is_ours(screen) {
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
        screens.extend(missing);
        Background {
            screens,
            detached: Vec::new(),
            position,
            colour: now.colour,
            slides: self.before.slides.clone().filter(|_| all),
            spotlight: self.before.spotlight && all,
            plain: self.before.plain && all,
        }
    }

    /// Writes down what the user gave a screen that isn't there.
    fn take_named(&mut self, now: &Background) {
        if now.slides.is_some() {
            return;
        }
        for named in self.missing(now) {
            let entry = self
                .before
                .screens
                .iter_mut()
                .find(|one| one.id == named.id);
            if let Some(entry) = entry.filter(|entry| !same(&entry.file, &named.file)) {
                entry.file.clone_from(&named.file);
                self.note_other(&named.id, &named.file);
            }
        }
    }

    /// A screen that was connected while a Scene is on has the Scene's and
    /// none of its own: it gets the first one's.
    fn add_new(&mut self, now: &Background) {
        let file = self.before.screens.first().map(|first| first.file.clone());
        for screen in &now.screens {
            if !self.before.has(&screen.id) && self.is_ours(screen) {
                self.before.screens.push(Screen {
                    id: screen.id.clone(),
                    file: file.clone().unwrap_or_default(),
                });
            }
        }
    }

    /// Notes which of its screens are gone, with what they may show when
    /// they are back.
    fn mark_away(&mut self, now: &Background) {
        for entry in self.before.screens.iter().filter(|one| !now.has(&one.id)) {
            match self.away.iter_mut().find(|away| away.id == entry.id) {
                Some(away) if away.here => {
                    away.here = false;
                    for file in &self.ours {
                        note(&mut away.shown, file);
                    }
                }
                Some(_) => {}
                None => self.away.push(Away {
                    id: entry.id.clone(),
                    shown: self.ours.clone(),
                    here: false,
                }),
            }
        }
    }

    /// Notes which of them are back, with what Windows gave them.
    fn mark_here(&mut self, now: &Background) {
        for screen in &now.screens {
            let ours = self.is_ours(screen);
            let away = self.away.iter_mut().find(|away| away.id == screen.id);
            if let Some(away) = away.filter(|away| !away.here) {
                away.here = true;
                away.shown = ours.then(|| screen.file.clone()).into_iter().collect();
            }
        }
    }

    /// Notes what the other screens show while some are away.
    fn note_others(&mut self, now: &Background) {
        if self.away.is_empty() {
            return;
        }
        for screen in &now.screens {
            let just_back = |away: &Away| away.id == screen.id && !away.here;
            if !self.away.iter().any(just_back) && !self.is_ours(screen) {
                self.note_other(&screen.id, &screen.file);
            }
        }
    }

    /// The last one of each screen comes after its earlier ones.
    fn note_other(&mut self, id: &str, file: &str) {
        let last = self.others.iter().rfind(|one| one.id == id);
        if last.is_some_and(|last| same(&last.file, file)) {
            return;
        }
        self.others
            .retain(|one| one.id != id || !same(&one.file, file));
        let (id, file) = (id.to_owned(), file.to_owned());
        add(&mut self.others, Screen { id, file });
    }

    /// What stays of it once the connected screens have `now`, their own:
    /// the entries of the others. None when there are none.
    fn waiting(&self, owed: &Background, now: &Background) -> Option<Journal> {
        // A slideshow is on a screen that comes back, too.
        if now.slides.is_some() {
            return None;
        }
        let missing: Vec<_> = owed
            .screens
            .iter()
            .filter(|entry| !now.has(&entry.id))
            .cloned()
            .collect();
        if missing.is_empty() {
            return None;
        }
        let mut next = Journal::new(Background {
            screens: missing,
            detached: Vec::new(),
            position: self.before.position,
            colour: self.before.colour,
            slides: None,
            spotlight: false,
            plain: false,
        });
        next.others.clone_from(&self.others);
        next.away = next
            .before
            .screens
            .iter()
            .map(|entry| {
                let was = self.away.iter().find(|away| away.id == entry.id);
                let mut away = was.cloned().unwrap_or(Away {
                    id: entry.id.clone(),
                    shown: Vec::new(),
                    here: false,
                });
                away.here = false;
                for file in &self.ours {
                    note(&mut away.shown, file);
                }
                away
            })
            .collect();
        next.note_others(now);
        Some(next)
    }
}

/// Whether a Scene may change what can't be put back as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum May {
    Yes,
    /// The user is to be asked.
    Ask,
    /// They were, and haven't answered.
    Unanswered,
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
    /// No Scene had changed it, or only screens that aren't connected still
    /// wait for their own.
    Nothing,
    /// Every connected screen has its own again. One that isn't gets it when
    /// it is back: [`owes`] stays true until then, and nothing waits for it.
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
        self.scene_if(file, if anyway { May::Yes } else { May::Ask })
    }

    /// The same for a user who was asked and hasn't answered. Windows stops
    /// naming a picture whose file is gone a moment after it did, which then
    /// reads as the background colour. That is not their answer.
    ///
    /// # Errors
    /// As [`Keeper::scene`].
    pub fn scene_unanswered(&self, file: &Path) -> io::Result<Shown> {
        self.scene_if(file, May::Unanswered)
    }

    fn scene_if(&self, file: &Path, may: May) -> io::Result<Shown> {
        match self.kept() {
            Kept::Nothing => self.change(file, may, &self.walls.read()?, None),
            Kept::Known(journal) => self.change(file, may, &self.walls.read()?, Some(journal)),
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
                if !journal.waits() && journal.all_ours(&now) {
                    self.change(file, May::Yes, &now, Some(journal))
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
        may: May,
        now: &Background,
        journal: Option<Journal>,
    ) -> io::Result<Shown> {
        let file = text(file)?;
        let mut next = journal.unwrap_or_else(|| Journal::new(now.clone()));
        next.take_named(now);
        let before = next.owed(now);
        // A screen that isn't there blocks no Scene.
        let there = before.on(now);
        let unnamed = || (may == May::Unanswered && there.unnamed()).then_some(Trouble::FileGone);
        if may != May::Yes
            && let Some(trouble) = there.trouble().or_else(unnamed)
        {
            return Ok(Shown::Asks(trouble));
        }
        next.before = before;
        // Showing a picture on every screen may reach these, too.
        for one in &now.detached {
            if !next.before.has(&one.id) && !one.file.is_empty() && !next.is_ours(one) {
                next.before.screens.push(one.clone());
                next.away.push(Away {
                    id: one.id.clone(),
                    shown: Vec::new(),
                    here: false,
                });
            }
        }
        next.mark_away(now);
        next.note_others(now);
        next.back = false;
        note(&mut next.ours, file);
        self.keep(&next)?;
        let up = match self.fill(file) {
            Ok(up) => up,
            Err(err) => {
                // Half a change is still Kaleo's.
                let _ = self.put_back();
                return Err(err);
            }
        };
        // The ones that are back have it too now.
        next.away.retain(|away| !up.has(&away.id));
        if next.away.is_empty() {
            next.others.clear();
        }
        // One that went during the change may have either.
        next.mark_away(&up);
        for away in &mut next.away {
            for ours in &next.ours {
                note(&mut away.shown, ours);
            }
        }
        next.add_new(&up);
        next.ours = vec![file.to_owned()];
        // It is up, and what is kept names it already.
        let _ = self.keep(&next);
        Ok(Shown::Yes)
    }

    /// Fills every screen with `file`, and looks that Windows did.
    fn fill(&self, file: &str) -> io::Result<Background> {
        self.walls.show(None, file)?;
        self.walls.set_position(FILL)?;
        let up = self.walls.read()?;
        if up.all_show(file) {
            Ok(up)
        } else {
            Err(io::Error::other("Windows kept another wallpaper"))
        }
    }

    /// A screen came, went or came back. One that is back gets its own,
    /// unless a Scene has the wallpaper or the user picked something on it.
    /// Call it soon after: what a screen has the moment it is back is
    /// Windows' choice and not yet the user's.
    ///
    /// # Errors
    /// As [`Keeper::put_back`].
    pub fn screens_changed(&self) -> io::Result<Back> {
        let Some(was) = self.known() else {
            return Ok(Back::Nothing);
        };
        let now = self.walls.read()?;
        let mut journal = was.clone();
        journal.take_named(&now);
        if now.slides.is_none() {
            journal.mark_away(&now);
            journal.note_others(&now);
        }
        if journal.waits() {
            return self.give_back(&journal, &now);
        }
        journal.add_new(&now);
        if now.slides.is_none() {
            journal.mark_here(&now);
        }
        if journal != was {
            self.keep(&journal)?;
        }
        Ok(Back::Nothing)
    }

    /// The journal, or what its copy says; None when neither can say.
    fn known(&self) -> Option<Journal> {
        match self.kept() {
            Kept::Known(journal) => Some(journal),
            Kept::Copy(journal) => {
                self.set_aside(JOURNAL);
                Some(journal)
            }
            // The next put-back looks again.
            Kept::Nothing | Kept::Held(_) | Kept::Lost => None,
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
            Some(mut journal) if !journal.waits() && journal.all_ours(&now) => {
                journal.mark_away(&now);
                journal.add_new(&now);
                let mut screens = journal.before.screens;
                for screen in &mut screens {
                    file.clone_into(&mut screen.file);
                }
                journal.before = Background {
                    screens,
                    detached: Vec::new(),
                    position: FILL,
                    colour: now.colour,
                    slides: None,
                    spotlight: false,
                    plain: false,
                };
                self.keep(&journal)?;
            }
            journal => {
                let up = self.fill(file)?;
                // For the desktop is for every screen: one that is away gets
                // it when it is back, if a Scene's is on it.
                let waiting = journal.and_then(|mut journal| {
                    for entry in &mut journal.before.screens {
                        file.clone_into(&mut entry.file);
                    }
                    journal.mark_away(&up);
                    journal.waiting(&journal.before, &up)
                });
                self.wait_or_forget(waiting.as_ref());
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
                journal.owed(&now).on(&now)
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
        let mut journal = match self.kept() {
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
        journal.take_named(&now);
        self.give_back(&journal, &now)
    }

    /// Gives every connected screen its own; the entries of the others stay.
    fn give_back(&self, journal: &Journal, now: &Background) -> io::Result<Back> {
        let owed = journal.owed(now);
        let here = owed.on(now);
        if here == *now {
            self.wait_or_forget(journal.waiting(&owed, now).as_ref());
            return Ok(if journal.waits() {
                Back::Nothing
            } else {
                Back::Theirs
            });
        }
        // Ended half way, one screen may have another's, and one the user
        // picked meanwhile is on none.
        let mut begun = journal.clone();
        begun.before.clone_from(&owed);
        begun.back = true;
        for screen in &now.screens {
            begun.note_other(&screen.id, owed.best(&screen.id).unwrap_or_default());
        }
        begun.mark_away(now);
        // Without it the put-back is as good, but for that.
        let _ = self.keep(&begun);
        if journal.waits() {
            self.restore_some(&owed, now)?;
        } else {
            self.restore(&owed, now)?;
        }
        let up = || self.walls.read().ok().filter(|now| owed.is_up(now));
        let Some(up) = patiently(up, Option::is_none, SEEN_WITHIN) else {
            return Err(io::Error::other("Windows doesn't show the user's own"));
        };
        self.wait_or_forget(begun.waiting(&owed, &up).as_ref());
        Ok(here.trouble().map_or(Back::Done, Back::Nearly))
    }

    /// The connected screens have their own.
    fn wait_or_forget(&self, waiting: Option<&Journal>) {
        let Some(waiting) = waiting else {
            return self.forget();
        };
        if self.journal().ok().flatten().as_ref() != Some(waiting) {
            // One that can't be written keeps the last, which says as much.
            let _ = self.keep(waiting);
        }
    }

    fn restore(&self, owed: &Background, now: &Background) -> io::Result<()> {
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
        for screen in &owed.on(now).screens {
            if there(&screen.file) && !same(&screen.file, spare) {
                self.walls.show(Some(&screen.id), &screen.file)?;
            }
        }
        Ok(())
    }

    /// The same for screens that are back, without touching the others.
    fn restore_some(&self, owed: &Background, now: &Background) -> io::Result<()> {
        for screen in now.screens.iter().filter(|one| !owed.has_its_own(one)) {
            match owed.best(&screen.id) {
                Some(file) => self.walls.show(Some(&screen.id), file)?,
                // None has a picture.
                None => return self.walls.show_colour(),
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
