//! Clipboard history (owner, 2026-12-22, docs/decisions.md): the last texts
//! the user copied, while a Clipboard history widget is out.
//!
//! **What was copied is in this process' memory and nowhere else.** It is
//! never written to a file, a setting or a log and never sent. It is gone
//! when the last widget goes or the app ends. What an app marks as not for
//! clipboard histories, as password managers do, isn't read (`listen.rs`).
//! The page gets the start of each text to show, never the rest. A text's
//! memory is overwritten when it goes, not only given back.
//!
//! WebView2 writes a dump of a page's memory when the page crashes, and that
//! could hold what the page showed. Those are deleted (`dumps`).
//!
//! The one thing on disk is an empty file while the user has it paused, so
//! it is still paused after a restart.

#[cfg(windows)]
mod listen;

use std::fmt;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use tracing::{info, warn};
use zeroize::Zeroizing;

/// The longest text kept, in bytes: longer ones are left out, not cut, so a
/// press never pastes half of something.
pub const LONGEST: usize = 200_000;
/// The most kept, and the most that may be pinned.
const MOST: usize = 50;
const MOST_PINNED: usize = 10;
/// The most room for all of them, in bytes.
const ROOM: usize = 4_000_000;
/// What the page gets of a text, in characters.
const SHOWN: usize = 240;
/// The most a quit waits for the files (`end`).
const QUIT: Duration = Duration::from_millis(200);
/// There while it is paused; always empty.
const PAUSED: &str = "clipboard-paused";

/// A copied text. It can't be printed, so it can't slip into a log line,
/// and its memory is overwritten when it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Copied(Zeroizing<String>);

impl Copied {
    fn new(text: String) -> Self {
        Self(Zeroizing::new(text))
    }
}

impl fmt::Debug for Copied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(a copied text)")
    }
}

#[derive(Debug)]
struct Clip {
    id: u32,
    text: Copied,
    /// When it was last copied, in milliseconds since 1970.
    at: i64,
    pinned: bool,
}

/// A clip as the page shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Shown {
    pub id: u32,
    /// Its start, with the line breaks in it.
    pub text: String,
    /// There is more.
    pub cut: bool,
    pub at: i64,
    pub pinned: bool,
}

/// What the page shows, the last one first.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Clips {
    pub paused: bool,
    /// How many are kept, found or not.
    pub kept: usize,
    /// No more can be pinned.
    pub full: bool,
    pub shown: Vec<Shown>,
}

#[derive(Debug, Default)]
struct History {
    /// A widget is out.
    on: bool,
    paused: bool,
    /// The last one first.
    clips: Vec<Clip>,
    next: u32,
    /// Counts each Pause, Resume and Clear.
    turn: u32,
}

impl History {
    const fn new() -> Self {
        Self {
            on: false,
            paused: false,
            clips: Vec::new(),
            next: 0,
            turn: 0,
        }
    }

    /// Something was copied; whether the list changed.
    fn take(&mut self, text: Copied, now: i64) -> bool {
        if !self.on || self.paused || text.0.len() > LONGEST || text.0.trim().is_empty() {
            return false;
        }
        let place = self.clips.iter().position(|clip| clip.text == text);
        let clip = if let Some(place) = place {
            // Copied again: it moves to the top, still pinned.
            Clip {
                at: now,
                ..self.clips.remove(place)
            }
        } else {
            self.next = self.next.wrapping_add(1);
            Clip {
                id: self.next,
                text,
                at: now,
                pinned: false,
            }
        };
        self.clips.insert(0, clip);
        while self.clips.len() > MOST || self.room() > ROOM {
            let Some(oldest) = self.clips.iter().rposition(|clip| !clip.pinned) else {
                break;
            };
            self.clips.remove(oldest);
        }
        true
    }

    fn room(&self) -> usize {
        self.clips.iter().map(|clip| clip.text.0.len()).sum()
    }

    /// Pinned ones stay when newer ones push the others out.
    fn pin(&mut self, id: u32, pinned: bool) -> bool {
        let full = self.full();
        match self.clips.iter_mut().find(|clip| clip.id == id) {
            Some(clip) if clip.pinned != pinned && !(pinned && full) => {
                clip.pinned = pinned;
                true
            }
            _ => false,
        }
    }

    fn full(&self) -> bool {
        self.clips.iter().filter(|clip| clip.pinned).count() >= MOST_PINNED
    }

    fn text(&self, id: u32) -> Option<Copied> {
        self.clips
            .iter()
            .find(|clip| clip.id == id)
            .map(|clip| clip.text.clone())
    }

    /// The ones with all the words of `search` in them.
    fn view(&self, search: &str) -> Clips {
        let search = search.to_lowercase();
        let words: Vec<&str> = search.split_whitespace().collect();
        let fits = |clip: &&Clip| {
            words.is_empty() || {
                let text = Zeroizing::new(clip.text.0.to_lowercase());
                words.iter().all(|word| text.contains(word))
            }
        };
        Clips {
            paused: self.paused,
            kept: self.clips.len(),
            full: self.full(),
            shown: self.clips.iter().filter(fits).map(shown).collect(),
        }
    }
}

fn shown(clip: &Clip) -> Shown {
    let text = clip.text.0.trim();
    let start: String = text.chars().take(SHOWN).collect();
    Shown {
        id: clip.id,
        cut: start.len() < text.len(),
        text: start,
        at: clip.at,
        pinned: clip.pinned,
    }
}

static HISTORY: Mutex<History> = Mutex::new(History::new());

/// Held only for work in memory, never for a file: a quit waits for it.
fn history() -> MutexGuard<'static, History> {
    HISTORY.lock().unwrap_or_else(PoisonError::into_inner)
}

fn paused_file() -> PathBuf {
    folder().join(PAUSED)
}

#[cfg(not(test))]
fn folder() -> PathBuf {
    taskbar_guard::paths::data_dir()
}

/// The tests leave the pause of whoever runs them alone.
#[cfg(test)]
fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("kaleo-clips-{}", std::process::id()))
}

/// Whether a widget is out. The first one starts it; with the last one the
/// texts are forgotten.
#[cfg(windows)]
pub fn wanted(app: &tauri::AppHandle, yes: bool) {
    if switch(yes) {
        listen::set(yes.then(|| app.clone()));
    }
}

/// Whether that is news.
fn switch(yes: bool) -> bool {
    let paused = yes && paused_file().exists();
    {
        let mut kept = history();
        if kept.on == yes {
            return false;
        }
        *kept = History {
            on: yes,
            paused,
            ..History::new()
        };
    }
    if yes {
        // From the last time, if a page crashed after the last copy.
        dumps::delete(&dumps::folder());
        info!(paused, "clipboard history: on");
    } else {
        forget_pause();
        dumps::delete(&dumps::folder());
        info!("clipboard history: off, the texts are forgotten");
    }
    true
}

fn forget_pause() {
    if let Err(err) = std::fs::remove_file(paused_file())
        && err.kind() != std::io::ErrorKind::NotFound
    {
        warn!(%err, "clipboard history: the pause file stayed");
    }
}

/// Which Pause, Resume or Clear was the last. A text is read a moment after
/// it was copied: one from before any of them isn't kept after it.
#[cfg_attr(not(windows), allow(dead_code, reason = "Windows tells of a copy"))]
fn turn() -> u32 {
    history().turn
}

/// Something was copied, at that [`turn`]. Whether the list changed.
fn heard(text: Copied, copied_at: u32, now: i64) -> bool {
    dumps::delete(&dumps::folder());
    let mut kept = history();
    kept.turn == copied_at && kept.take(text, now)
}

pub fn read(search: &str) -> Clips {
    history().view(search)
}

/// Puts one back on the clipboard.
#[cfg(windows)]
pub fn copy(id: u32) -> bool {
    let Some(text) = history().text(id) else {
        return false;
    };
    // The error says what Windows answered, never the text.
    match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text.0.as_str())) {
        Ok(()) => true,
        Err(err) => {
            warn!(%err, "clipboard history: not copied");
            false
        }
    }
}

pub fn pin(id: u32, pinned: bool) -> bool {
    history().pin(id, pinned)
}

pub fn paused() -> bool {
    history().paused
}

/// While it is paused nothing new is kept; what is there stays.
pub fn pause(paused: bool) {
    let mut kept = history();
    if !kept.on || kept.paused == paused {
        return;
    }
    kept.paused = paused;
    kept.turn = kept.turn.wrapping_add(1);
    drop(kept);
    if !paused {
        forget_pause();
    } else if let Err(err) = std::fs::write(paused_file(), b"") {
        warn!(%err, "clipboard history: paused only until the app ends");
    }
    info!(paused, "clipboard history: paused or resumed");
}

/// Forgets all of them, the pinned ones too.
pub fn clear() {
    {
        let mut kept = history();
        kept.clips = Vec::new();
        kept.turn = kept.turn.wrapping_add(1);
    }
    dumps::delete(&dumps::folder());
    info!("clipboard history: cleared");
}

/// The app ends: what is in memory is overwritten before Windows gets it
/// back. Nothing is kept from here on; the pause stays for the next start.
/// A quit waits for this, so a slow disk gets [`QUIT`] and no more; a dump
/// that stays goes when a widget is next out.
pub fn end() {
    let was = std::mem::take(&mut *history());
    if was.on && !within(QUIT, || dumps::delete(&dumps::folder())) {
        warn!("clipboard history: crash dumps not looked through in time");
    }
}

/// Runs `work` on a thread of its own; whether it was done in time.
fn within(most: Duration, work: impl FnOnce() + Send + 'static) -> bool {
    let (done, wait) = mpsc::sync_channel(1);
    let started = std::thread::Builder::new()
        .name("clips end".into())
        .spawn(move || {
            work();
            let _ = done.send(());
        });
    started.is_ok() && wait.recv_timeout(most).is_ok()
}

/// What WebView2 leaves when a page crashes.
mod dumps {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tracing::{info, warn};

    pub fn folder() -> PathBuf {
        // As `dock::webview_data_dir`, with WebView2's own folders in it.
        super::folder()
            .join("WebView2")
            .join("EBWebView")
            .join("Crashpad")
            .join("reports")
    }

    /// One that is still being written stays until the next time.
    pub fn delete(folder: &Path) {
        // Mostly there is no such folder.
        let mut gone = 0;
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|kind| kind == "dmp") {
                match fs::remove_file(&path) {
                    Ok(()) => gone += 1,
                    Err(err) => warn!(%err, "clipboard history: a crash dump stayed for now"),
                }
            }
        }
        if gone > 0 {
            info!(gone, "clipboard history: crash dumps deleted");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn on() -> History {
        History {
            on: true,
            ..History::new()
        }
    }
    fn text(words: &str) -> Copied {
        Copied::new(words.to_owned())
    }
    fn texts(history: &History) -> Vec<String> {
        history
            .view("")
            .shown
            .into_iter()
            .map(|clip| clip.text)
            .collect()
    }

    #[test]
    fn a_slow_disk_does_not_hold_a_quit() {
        let (let_go, held) = mpsc::channel::<()>();
        assert!(!within(Duration::from_millis(20), move || {
            let _ = held.recv();
        }));
        drop(let_go);
        assert!(within(Duration::from_secs(5), || ()));
    }

    #[test]
    fn the_last_one_is_first_and_none_is_there_twice() {
        let mut history = on();
        assert!(history.take(text("one"), 1));
        assert!(history.take(text("two"), 2));
        let one = history.view("").shown.last().map(|clip| clip.id).unwrap();
        assert!(history.pin(one, true));
        assert!(history.take(text("one"), 3));
        assert_eq!(texts(&history), ["one", "two"]);
        let first = history.view("").shown.first().cloned().unwrap();
        assert_eq!((first.id, first.at, first.pinned), (one, 3, true));
    }

    #[test]
    fn nothing_is_kept_without_a_widget_or_while_paused() {
        let mut history = History::new();
        assert!(!history.take(text("one"), 1));
        history.on = true;
        history.take(text("one"), 1);
        history.paused = true;
        assert!(!history.take(text("two"), 2));
        assert_eq!(texts(&history), ["one"]);
    }

    #[test]
    fn blank_and_very_long_texts_are_left_out() {
        let mut history = on();
        assert!(!history.take(text(" \r\n"), 1));
        assert!(!history.take(Copied::new("a".repeat(LONGEST + 1)), 1));
        assert!(history.take(Copied::new("a".repeat(LONGEST)), 1));
        let view = history.view("");
        let clip = view.shown.first().unwrap();
        assert_eq!((clip.text.len(), clip.cut), (SHOWN, true));
    }

    #[test]
    fn the_oldest_go_first_but_never_a_pinned_one() {
        let mut history = on();
        for at in 0..60 {
            history.take(Copied::new(format!("clip {at}")), at);
            if at == 0 {
                assert!(history.pin(1, true));
            }
        }
        let kept = texts(&history);
        assert_eq!(kept.len(), MOST);
        assert_eq!(kept.last().unwrap(), "clip 0");
        assert_eq!(kept.first().unwrap(), "clip 59");
        // The room they take counts too.
        for at in 0..30 {
            history.take(Copied::new(format!("{at}{}", "b".repeat(LONGEST - 2))), at);
        }
        assert!(history.room() <= ROOM);
        assert!(texts(&history).contains(&"clip 0".to_owned()));
        // So many may be pinned, and no more.
        let ids: Vec<u32> = history.view("").shown.iter().map(|clip| clip.id).collect();
        for id in ids {
            history.pin(id, true);
        }
        assert_eq!(
            history.clips.iter().filter(|clip| clip.pinned).count(),
            MOST_PINNED
        );
        assert!(history.view("").full);
    }

    #[test]
    fn a_search_reads_the_whole_text() {
        let mut history = on();
        history.take(Copied::new(format!("{} Needle here", "x ".repeat(400))), 1);
        history.take(text("other"), 2);
        let view = history.view("  NEEDLE x ");
        assert_eq!((view.shown.len(), view.kept), (1, 2));
        assert!(history.view("needle other").shown.is_empty());
    }

    /// The bytes of every file below `folder`, by name.
    fn files(folder: &Path, into: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, into);
            } else {
                into.push((path.clone(), fs::read(&path).unwrap_or_default()));
            }
        }
    }

    fn holds(bytes: &[u8], what: &[u8]) -> bool {
        bytes.windows(what.len()).any(|part| part == what)
    }

    /// Everything the app does with a copied text, with every log line on:
    /// the text is in no line and in no file of the data folder.
    #[test]
    fn no_copied_text_reaches_a_log_or_a_file() {
        let marker = format!("kaleo-marker-{}", std::process::id());
        fs::create_dir_all(folder()).unwrap();
        let log = folder().join("kaleo.log");
        let file = fs::File::create(&log).unwrap();
        let lines = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .finish();
        tracing::subscriber::with_default(lines, || {
            assert!(switch(true));
            pause(false);
            assert!(heard(Copied::new(marker.clone()), turn(), 1));
            assert!(heard(Copied::new(format!("{marker} again")), turn(), 2));
            let view = read(&marker);
            assert_eq!(view.shown.len(), 2);
            let id = view.shown.first().unwrap().id;
            assert!(pin(id, true));
            pause(true);
            assert!(paused_file().exists());
            assert!(!heard(Copied::new(format!("{marker} paused")), turn(), 3));
            pause(false);
            tracing::trace!(history = ?*history(), "all of it, as a careless line would");
            clear();
            assert_eq!(read("").kept, 0);
            heard(Copied::new(marker.clone()), turn(), 4);
            pause(true);
            assert!(switch(false));
            // The last widget took them, and the pause, with it.
            assert!(switch(true));
            let view = read("");
            assert!(!view.paused && view.kept == 0 && !paused_file().exists());
            heard(Copied::new(marker.clone()), turn(), 5);
        });
        // The log works, or this would prove nothing.
        let written = fs::read_to_string(&log).unwrap();
        assert!(written.contains("clipboard history: cleared"));
        assert!(written.contains("(a copied text)"));

        let mut all = Vec::new();
        files(&folder(), &mut all);
        files(&taskbar_guard::paths::data_dir(), &mut all);
        let wide: Vec<u8> = marker.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for (path, bytes) in &all {
            assert!(
                !holds(bytes, marker.as_bytes()) && !holds(bytes, &wide),
                "a copied text is in {}",
                path.display()
            );
        }
        switch(false);

        // A page that crashed: its dump goes with the next copy, with Clear,
        // with the last widget and when the app ends; nothing else does.
        let reports = dumps::folder();
        fs::create_dir_all(&reports).unwrap();
        let (dump, other) = (reports.join("a.dmp"), reports.join("settings.dat"));
        fs::write(&other, b"").unwrap();
        let crash = || fs::write(&dump, &marker).unwrap();
        crash();
        switch(true);
        assert!(!dump.exists());
        crash();
        heard(text("one"), turn(), 1);
        assert!(!dump.exists());
        // Copied before Clear, or in a pause, and read a moment after it.
        let before = turn();
        crash();
        clear();
        assert!(!dump.exists());
        assert!(!heard(text("one"), before, 1));
        pause(true);
        let paused = turn();
        pause(false);
        assert!(!heard(text("one"), paused, 1) && read("").kept == 0);
        crash();
        heard(text("two"), turn(), 2);
        crash();
        pause(true);
        end();
        assert!(!dump.exists() && read("").kept == 0);
        // The pause is for the next start.
        assert!(paused_file().exists() && !heard(text("three"), turn(), 3));
        assert!(other.exists());
        fs::remove_dir_all(folder()).unwrap();
    }
}
