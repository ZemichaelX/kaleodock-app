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
//! - It is owed that only until the user chooses something newer: a picture
//!   on any screen, a colour, a slideshow or Spotlight takes the place of
//!   what a missing screen had (KD-140).
//! - A picture a Scene has shown is never taken for the user's own, not
//!   that of an earlier Scene either (KD-141).
//!
//! The rules are here and pure; [`windows`] is Windows' documented
//! `IDesktopWallpaper`. The app has them as `kaleo_core::wallpapers::back`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::atomic;
use crate::journal::{READ_WITHIN, patiently};
use crate::steps::step;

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

/// How many pictures of the user's are remembered that a screen may come
/// back with.
const MOST: usize = 16;

/// How many of the Scenes' are. A folder of the user's may turn for days.
const MOST_SHOWN: usize = 200;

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
    /// Every file Kaleo has shown for a Scene since the journal began.
    #[serde(default)]
    shown: Vec<String>,
    /// A put-back has begun, so a screen may show another's own.
    #[serde(default)]
    back: bool,
    /// What the other screens showed while one was away, or while a put-back
    /// ran: Windows may have given it to that one too.
    #[serde(default)]
    others: Vec<Screen>,
    #[serde(default)]
    away: Vec<Away>,
    /// What each screen showed at the last look, also the ones Windows names
    /// that aren't there: another one since is somebody's choice.
    #[serde(default)]
    seen: Vec<Screen>,
    /// Whether Spotlight was on at the last look.
    #[serde(default)]
    spotlight: bool,
    /// The user has turned Spotlight on since the last Scene came up. It is
    /// the newest choice, and showing any picture would end it.
    #[serde(default)]
    stays: bool,
}

/// A screen of the journal's that went, or wasn't there when the Scene came.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Away {
    id: String,
    /// What it may have from Windows, or had when it came back, that is not
    /// its own.
    #[serde(default)]
    shown: Vec<String>,
    /// It is back, with a Scene still on, or with a Scene's under Spotlight:
    /// another picture on it than those is the user's.
    #[serde(default)]
    here: bool,
}

/// Since when a screen is back that was away at the last look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Since {
    /// Windows has just told so: what the user has picked is from before.
    JustNow,
    Unknown,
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
fn add<T>(list: &mut Vec<T>, one: T, most: usize) {
    if list.len() >= most {
        list.remove(most / 2);
    }
    list.push(one);
}

fn among(files: &[String], file: &str) -> bool {
    files.iter().any(|one| same(one, file))
}

fn note(files: &mut Vec<String>, file: &str, most: usize) {
    if !among(files, file) {
        add(files, file.to_owned(), most);
    }
}

fn file_of<'a>(screens: &'a [Screen], id: &str) -> Option<&'a str> {
    let one = screens.iter().find(|screen| screen.id == id);
    one.map(|screen| screen.file.as_str())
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
        file_of(&self.screens, id)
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
    /// What the user has, with no Scene on.
    fn new(now: &Background) -> Self {
        let mut new = Self {
            version: VERSION,
            before: Background {
                detached: Vec::new(),
                ..now.clone()
            },
            ours: Vec::new(),
            back: false,
            shown: Vec::new(),
            others: Vec::new(),
            away: Vec::new(),
            seen: Vec::new(),
            spotlight: false,
            stays: now.spotlight,
        };
        new.saw(now);
        new
    }

    /// The user picked `file` in Kaleo, for every screen.
    fn choose(&mut self, file: &str) {
        for entry in &mut self.before.screens {
            file.clone_into(&mut entry.file);
        }
        self.before.position = FILL;
        self.before.slides = None;
        self.before.spotlight = false;
        self.before.plain = false;
        self.stays = false;
    }

    /// Showing a picture on every screen may reach the ones that aren't
    /// there, too: what they have is written down like the others'.
    fn add_named(&mut self, now: &Background) {
        for one in &now.detached {
            if !self.before.has(&one.id) && !self.is_ours(one) {
                self.before.screens.push(one.clone());
            }
        }
        self.mark_away(now);
        self.note_others(now);
    }

    /// Whether it only waits for screens that aren't there: no Scene has the
    /// wallpaper.
    const fn waits(&self) -> bool {
        self.ours.is_empty()
    }

    fn is_away(&self, id: &str) -> bool {
        self.away.iter().any(|away| away.id == id && !away.here)
    }

    /// Whether `screen` was there at the last look, too: a change on it is
    /// not Windows' way with a screen that comes back.
    fn is_settled(&self, screen: &Screen) -> bool {
        self.before.has(&screen.id) && !self.is_away(&screen.id)
    }

    /// Whether `screen` has its picture from Kaleo, or from Windows by what
    /// Kaleo did. Never one the user picked on it.
    fn is_ours(&self, screen: &Screen) -> bool {
        // The last one it had itself is its own, whoever else had it.
        let another_s = || {
            let its_last = self.others.iter().rfind(|one| one.id == screen.id);
            let is_it = |one: &Screen| same(&one.file, &screen.file);
            !its_last.is_some_and(is_it) && self.others.iter().any(is_it)
        };
        // With no Scene on, a screen that has had its own back shows none of
        // Kaleo's: the same file on it is the user's.
        let given = self.away.iter().find(|away| away.id == screen.id);
        let is_known = self.before.has(&screen.id);
        let scene_s = !self.waits() || self.back || given.is_some() || !is_known;
        scene_s && (among(&self.shown, &screen.file) || among(&self.ours, &screen.file))
            || (self.back && is_known || given.is_some_and(|away| !away.here)) && another_s()
            || given.is_some_and(|away| among(&away.shown, &screen.file))
    }

    /// Whether every screen still shows what Kaleo put there.
    fn all_ours(&self, now: &Background) -> bool {
        now.slides.is_none() && !self.stays && now.screens.iter().all(|screen| self.is_ours(screen))
    }

    /// Whether the user has put a picture or a colour on `screen` since the
    /// last look. Also on one that has come or gone since: what it was seen
    /// with, or what it is owed, is no choice.
    fn is_picked(&self, screen: &Screen) -> bool {
        if !self.before.has(&screen.id) || self.is_ours(screen) {
            return false;
        }
        let own = file_of(&self.before.screens, &screen.id);
        let last = file_of(&self.seen, &screen.id);
        let is_it = |file: Option<&str>| file.is_some_and(|file| same(file, &screen.file));
        // Ended half way, a put-back has given some screens their own.
        if self.is_away(&screen.id) && is_it(own)
            || self.back && is_it(Some(self.before.best(&screen.id).unwrap_or_default()))
        {
            return false;
        }
        // One that Windows never named since the user's newest choice may have
        // had it before that.
        let unnamed = last.is_none() && self.is_away(&screen.id);
        !unnamed && !is_it(last.or(own))
    }

    /// Whether the user picked `file` for every screen that was there, be it
    /// the only one. Of a screen that came back with Kaleo closed nobody
    /// knows whether it was there by then: it counts, as one picture too many
    /// goes with a click, and its own would be lost (KD-180).
    fn on_every(&self, picked: &[Screen], file: &str, now: &Background, since: Since) -> bool {
        let has_it = |id: &str| file_of(picked, id).is_some_and(|one| same(one, file));
        let mut there =
            self.before.screens.iter().filter(|one| {
                !self.is_away(&one.id) || since == Since::Unknown && now.has(&one.id)
            });
        there.all(|one| has_it(&one.id))
    }

    /// Takes in what Windows shows `now`: `before` is then what the user has
    /// chosen last, which is what goes back. To be called with everything
    /// Windows says, once.
    fn look(&mut self, now: &Background, since: Since) {
        let picked: Vec<Screen> = {
            // Windows may have no name for the picture of one that is away.
            let named = now.detached.iter().filter(|one| !one.file.is_empty());
            let all = now.screens.iter().chain(named);
            all.filter(|one| self.is_picked(one)).cloned().collect()
        };
        // On one that was away it may be from before that.
        let chosen = |colour: bool| {
            let is_it = |one: &&Screen| self.is_settled(one) && one.file.is_empty() == colour;
            picked.iter().find(is_it).map(|one| one.file.clone())
        };
        // The colour is on every screen, so a picture on one is newer.
        let (picture, colour) = (chosen(false), chosen(true));
        let turned_on = now.spotlight && (!self.spotlight || !picked.is_empty());
        self.stays = now.spotlight && (self.stays || turned_on);
        // The pictures of these two change by themselves.
        let slides_new = now.slides.is_some() && now.slides != self.before.slides;
        let on_all = now.slides.is_some() || self.stays;

        // What screens that aren't there had is over with a choice for the
        // whole desktop, not with a picture on one screen of several. One
        // with a Scene's under Spotlight was given that as Spotlight ended.
        let new_on_all = on_all && (turned_on || slides_new || picture.is_some());
        let whole = new_on_all
            || colour.is_some()
            || picture
                .as_deref()
                .is_some_and(|file| self.on_every(&picked, file, now, since));
        let new = whole || picture.is_some();
        let over = self
            .away
            .iter()
            .filter(|away| if away.here { self.waits() } else { whole });
        let over: Vec<String> = over.map(|away| away.id.clone()).collect();
        let is_over = |id: &str| over.iter().any(|over| over == id);
        if colour.is_some() || new_on_all {
            let settled = || now.screens.iter().find(|one| self.is_settled(one));
            let file = colour
                .filter(|_| !on_all)
                .or_else(|| picture.clone())
                .or_else(|| settled().map(|one| one.file.clone()));
            self.owe(file.as_deref(), |_| true);
        }
        if let Some(file) = picture.as_deref().filter(|_| !on_all) {
            self.owe(Some(file), is_over);
        }
        self.look_at_missing(now);
        if new {
            self.seen.retain(|one| now.has(&one.id) || !whole);
            self.others
                .retain(|one| (now.has(&one.id) || !whole) && !is_over(&one.id));
        }
        if !self.away.is_empty() {
            // Windows may have given one that is back a copy of these.
            for one in &picked {
                if self.is_settled(one) {
                    self.note_other(&one.id, &one.file);
                }
            }
        }
        let ours: Vec<bool> = now.screens.iter().map(|one| self.is_ours(one)).collect();
        let known = now.screens.iter().zip(&ours);
        let theirs = known.filter(|(_, ours)| !**ours).map(|(screen, _)| screen);
        for screen in theirs {
            match self
                .before
                .screens
                .iter_mut()
                .find(|one| one.id == screen.id)
            {
                Some(entry) => entry.file.clone_from(&screen.file),
                None => self.before.screens.push(screen.clone()),
            }
        }
        self.add_new(now);
        // With no Scene on, nobody but the user has ended them.
        if on_all || !picked.is_empty() || self.waits() {
            self.before.slides.clone_from(&now.slides);
            self.before.spotlight = self.stays;
            self.before.plain = now.plain;
        }
        let kaleo_s = ours.contains(&true) && !on_all;
        if self.waits() || now.position != FILL || !kaleo_s {
            self.before.position = now.position;
        }
        self.before.colour = now.colour;
        self.before.detached.clear();
        // The connected ones first: theirs stand in for a file that is gone.
        self.before.screens.sort_by_key(|entry| !now.has(&entry.id));

        self.mark_away(now);
        self.note_others(now);
        if !self.waits() {
            for (screen, ours) in now.screens.iter().zip(ours) {
                let away = self.away.iter_mut().find(|away| away.id == screen.id);
                if let Some(away) = away.filter(|away| !away.here) {
                    away.here = true;
                    away.shown = ours.then(|| screen.file.clone()).into_iter().collect();
                }
            }
        }
        self.saw(now);
    }

    /// The user has chosen `file` since: these screens are owed that now.
    fn owe(&mut self, file: Option<&str>, to: impl Fn(&str) -> bool) {
        let Some(file) = file else {
            return;
        };
        for entry in self.before.screens.iter_mut().filter(|one| to(&one.id)) {
            file.clone_into(&mut entry.file);
        }
    }

    fn saw(&mut self, now: &Background) {
        for screen in now.screens.iter().chain(&now.detached) {
            match self.seen.iter_mut().find(|one| one.id == screen.id) {
                Some(seen) => seen.file.clone_from(&screen.file),
                None => self.seen.push(screen.clone()),
            }
        }
        self.spotlight = now.spotlight;
    }

    /// Writes down what the user gave a screen that isn't there, where
    /// Windows names it.
    fn look_at_missing(&mut self, now: &Background) {
        for named in &now.detached {
            let last = file_of(&self.seen, &named.id);
            let is_new = last.is_none_or(|last| !same(last, &named.file));
            if named.file.is_empty() || !is_new || self.is_ours(named) {
                continue;
            }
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
        let first = self.before.screens.first();
        let file = first.map(|first| first.file.clone()).unwrap_or_default();
        for screen in &now.screens {
            if !self.before.has(&screen.id) {
                self.before.screens.push(Screen {
                    id: screen.id.clone(),
                    file: file.clone(),
                });
            }
        }
    }

    /// Notes which of its screens are gone.
    fn mark_away(&mut self, now: &Background) {
        for entry in self.before.screens.iter().filter(|one| !now.has(&one.id)) {
            match self.away.iter_mut().find(|away| away.id == entry.id) {
                Some(away) => away.here = false,
                None => self.away.push(Away {
                    id: entry.id.clone(),
                    shown: Vec::new(),
                    here: false,
                }),
            }
        }
    }

    /// Notes what the other screens show while some are away.
    fn note_others(&mut self, now: &Background) {
        if self.away.is_empty() {
            return;
        }
        for screen in &now.screens {
            if !self.is_ours(screen) {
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
        add(&mut self.others, Screen { id, file }, MOST);
    }

    /// What stays of it once the connected screens have `up`, their own: it
    /// waits for the others. None when there are none.
    fn waiting(&self, up: &Background) -> Option<Journal> {
        let mut next = self.clone();
        next.ours.clear();
        next.back = false;
        // A Scene's under Spotlight can't go without ending that.
        next.away
            .retain(|away| !up.has(&away.id) || self.stays && self.shows_a_scene_s(&away.id, up));
        next.mark_away(up);
        if next
            .away
            .iter()
            .all(|away| self.needs_nothing(&away.id, up))
        {
            return None;
        }
        for away in &mut next.away {
            away.here = up.has(&away.id);
        }
        // Nothing can be put right under these, so what is there is fine.
        if self.stays || up.slides.is_some() {
            for screen in &up.screens {
                let mut entries = next.before.screens.iter_mut();
                let entry = entries.find(|entry| entry.id == screen.id);
                if let Some(entry) = entry.filter(|_| !among(&self.shown, &screen.file)) {
                    entry.file.clone_from(&screen.file);
                }
            }
        }
        next.before.slides.clone_from(&up.slides);
        next.before.spotlight = self.stays;
        next.before.position = up.position;
        next.note_others(up);
        next.saw(up);
        Some(next)
    }

    /// Whether nobody has to wait for a screen that isn't there: it had the
    /// colour, which can't be given to one alone, and Windows names it
    /// without a Scene's.
    fn needs_nothing(&self, id: &str, up: &Background) -> bool {
        file_of(&self.before.screens, id) == Some("")
            && file_of(&up.detached, id).is_some_and(|file| !among(&self.shown, file))
    }

    fn shows_a_scene_s(&self, id: &str, now: &Background) -> bool {
        file_of(&now.screens, id).is_some_and(|file| among(&self.shown, file))
    }

    /// Whether the connected screens show what the user chose last, so that
    /// nothing is to be changed.
    fn is_right(&self, now: &Background) -> bool {
        if now.slides.is_some() || self.stays {
            return true;
        }
        if self.waits() {
            return now.screens.iter().all(|one| self.before.has_its_own(one));
        }
        let own = |one: &Screen| file_of(&self.before.screens, &one.id) == Some(&one.file);
        self.before.slides.is_none()
            && self.before.spotlight == now.spotlight
            && self.before.position == now.position
            && now.screens.iter().all(own)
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
    /// Hears that a picture is up, before that is written down, and that a
    /// change failed: another may be up by then.
    up: fn(),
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
        Self {
            walls,
            dir,
            up: || {},
        }
    }

    /// The same, and `up` hears each time that Windows shows a new picture
    /// on every screen, before that is written down. It hears once more when
    /// the change fails after all: what is up is to be looked at again.
    #[must_use]
    pub fn telling(self, up: fn()) -> Self {
        Self { up, ..self }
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
        step("journal", || {
            self.save(COPY, journal)?;
            self.save(JOURNAL, journal)
        })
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
        match step("journal_read", || self.kept()) {
            Kept::Nothing => self.change(file, may, &step("looked", || self.walls.read())?, None),
            Kept::Known(journal) => self.change(
                file,
                may,
                &step("looked", || self.walls.read())?,
                Some(journal),
            ),
            // The next change has a journal to go by again.
            Kept::Copy(journal) => {
                self.set_aside(JOURNAL);
                self.keep(&journal)?;
                Ok(Shown::Left)
            }
            Kept::Held(_) | Kept::Lost => Ok(Shown::Left),
        }
    }

    /// What would keep the user's own from being put back after a Scene, with
    /// none on now. Changes nothing.
    ///
    /// # Errors
    /// Windows didn't say what is up.
    pub fn trouble(&self) -> io::Result<Option<Trouble>> {
        let now = self.walls.read()?;
        let unnamed = || now.unnamed().then_some(Trouble::FileGone);
        Ok(now.trouble().or_else(unnamed))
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
                let mut seen = journal.clone();
                seen.look(&now, Since::Unknown);
                if !journal.waits() && seen.all_ours(&now) {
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
        let mut next = journal.unwrap_or_else(|| Journal::new(now));
        next.look(now, Since::Unknown);
        // A screen that isn't there blocks no Scene.
        let there = next.before.on(now);
        let unnamed = || (may == May::Unanswered && there.unnamed()).then_some(Trouble::FileGone);
        if may != May::Yes
            && let Some(trouble) = there.trouble().or_else(unnamed)
        {
            return Ok(Shown::Asks(trouble));
        }
        next.add_named(now);
        next.back = false;
        // From here on Spotlight is off, as the user was told.
        next.stays = false;
        note(&mut next.ours, file, MOST);
        note(&mut next.shown, file, MOST_SHOWN);
        self.keep(&next)?;
        let up = match self.fill(file, now) {
            Ok(up) => up,
            Err(err) => {
                // Half a change is still Kaleo's.
                let _ = self.put_back();
                (self.up)();
                return Err(err);
            }
        };
        // The ones that are back have it too now.
        next.away.retain(|away| !up.has(&away.id));
        if next.away.is_empty() {
            next.others.clear();
        }
        // One that went or came during the change may have either.
        next.mark_away(&up);
        next.add_new(&up);
        next.saw(&up);
        next.ours = vec![file.to_owned()];
        // It is up, and what is kept names it already.
        let _ = self.keep(&next);
        Ok(Shown::Yes)
    }

    /// Fills every screen with `file`, and looks that Windows did.
    fn fill(&self, file: &str, now: &Background) -> io::Result<Background> {
        self.walls.show(None, file)?;
        // Windows draws the desktop once more for this, also when nothing
        // is new (KD-444).
        let place = || step("fill", || self.walls.set_position(FILL));
        if now.position != FILL {
            place()?;
        }
        (self.up)();
        let mut up = step("looked_again", || self.walls.read())?;
        if up.position != FILL {
            place()?;
            up = self.walls.read()?;
        }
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
        journal.look(&now, Since::JustNow);
        if journal.waits() {
            return self.give_back(&journal, &now);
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
        let now = step("looked", || self.walls.read())?;
        let mut journal = match step("journal_read", || self.kept()) {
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
        if let Some(journal) = &mut journal {
            journal.look(&now, Since::Unknown);
        }
        match journal {
            Some(mut journal) if !journal.waits() && journal.all_ours(&now) => {
                journal.choose(file);
                self.keep(&journal)?;
            }
            journal => {
                let up = self.fill(file, &now).inspect_err(|_| (self.up)())?;
                // For the desktop is for every screen: one that is away gets
                // it when it is back, if a Scene's is on it.
                let waiting = journal.and_then(|mut journal| {
                    journal.choose(file);
                    journal.waiting(&up)
                });
                self.wait_or_forget(waiting.as_ref());
            }
        }
        step("noted", || self.save(PICKED, &file))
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
            Kept::Known(mut journal) | Kept::Copy(mut journal) | Kept::Held(Some(mut journal)) => {
                journal.look(&now, Since::Unknown);
                journal.before.on(&now)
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
        let mut journal = match step("journal_read", || self.kept()) {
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
        let now = step("looked", || self.walls.read())?;
        journal.look(&now, Since::Unknown);
        self.give_back(&journal, &now)
    }

    /// Gives every connected screen its own; the entries of the others stay.
    /// `journal` has looked at `now`.
    fn give_back(&self, journal: &Journal, now: &Background) -> io::Result<Back> {
        let owed = &journal.before;
        if journal.is_right(now) {
            let mut right = journal.clone();
            // The Scene ended before it changed anything: it is still on.
            right.stays |= !journal.waits() && now.spotlight;
            self.wait_or_forget(right.waiting(now).as_ref());
            return Ok(if journal.waits() {
                Back::Nothing
            } else {
                Back::Theirs
            });
        }
        // Ended half way, one screen may have another's, and one the user
        // picked meanwhile is on none.
        let mut begun = journal.clone();
        begun.back = true;
        for screen in &now.screens {
            begun.note_other(&screen.id, owed.best(&screen.id).unwrap_or_default());
        }
        // Without it the put-back is as good, but for that.
        let _ = self.keep(&begun);
        if journal.waits() {
            self.restore_some(owed, now)?;
        } else {
            self.restore(owed, now)?;
        }
        let up = || self.walls.read().ok().filter(|now| owed.is_up(now));
        let seen = step("looked_again", || {
            patiently(up, Option::is_none, SEEN_WITHIN)
        });
        let Some(up) = seen else {
            return Err(io::Error::other("Windows doesn't show the user's own"));
        };
        self.wait_or_forget(begun.waiting(&up).as_ref());
        Ok(owed.on(now).trouble().map_or(Back::Done, Back::Nearly))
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
        if now.position != owed.position {
            step("fill", || self.walls.set_position(owed.position))?;
        }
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
