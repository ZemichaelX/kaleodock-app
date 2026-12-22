//! Recently played: the last tracks the user listened to, and how long
//! today, from what Now playing already hears of Windows' media session.
//! Nothing asks Windows again for it.
//!
//! It is kept only while a Recently played widget is on the desktop, in one
//! file on this PC (`played.json`), so a restart doesn't empty the list.
//! Without the widget the file is deleted.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::ring;

/// Less than this is skipping through, not listening.
const LISTENED: i64 = 30_000;
/// The tracks kept; L shows five.
const MOST: usize = 8;
/// The listening times kept: enough for a day that began up to a day ago.
const KEEP: i64 = 48 * 3_600_000;
/// Two times closer together than this are one.
const JOIN: i64 = 5_000;
/// An app may tell the next track a little late.
const LATE: i64 = 10_000;

/// A track as it plays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heard {
    pub title: String,
    pub artist: String,
    pub app: String,
    /// `data:` URLs.
    pub art: Option<String>,
    pub icon: Option<String>,
    pub playing: bool,
    /// Milliseconds to its end; none when the app doesn't say.
    pub left: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub title: String,
    pub artist: String,
    pub app: String,
    /// A small copy of the cover, and the app's icon; `data:` URLs.
    pub art: Option<String>,
    pub icon: Option<String>,
    /// When it was last heard, in milliseconds since 1970.
    pub at: i64,
}

impl Entry {
    fn is(&self, title: &str, artist: &str) -> bool {
        self.title == title && self.artist == artist
    }
}

/// What the widgets show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Played {
    /// The last one first, without the one that plays now.
    pub entries: Vec<Entry>,
    /// When something played, from and to, the oldest first.
    pub times: Vec<(i64, i64)>,
}

/// The track that is on.
#[derive(Debug, Clone)]
struct On {
    track: Heard,
    /// How long it was heard, up to `since`.
    heard: i64,
    /// When it last began to play; none while paused.
    since: Option<i64>,
    /// When it was last heard.
    last: i64,
}

impl On {
    /// Until when it has played, if it does. An app that was closed or a PC
    /// that slept can't say it stopped, so no longer than the track.
    fn until(&self, now: i64) -> Option<(i64, i64)> {
        let from = self.since?;
        let end = self
            .track
            .left
            .map_or(now, |left| now.min(from + left + LATE));
        (end > from).then_some((from, end))
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Log {
    entries: Vec<Entry>,
    times: Vec<(i64, i64)>,
    #[serde(skip)]
    on: Option<On>,
}

fn joined(times: &mut Vec<(i64, i64)>, (from, to): (i64, i64)) {
    match times.last_mut() {
        Some(last) if from - last.1 <= JOIN => last.1 = last.1.max(to),
        _ => times.push((from, to)),
    }
}

impl Log {
    /// What plays now. Whether there is something new to save.
    fn hear(
        &mut self,
        track: Option<Heard>,
        now: i64,
        small: impl Fn(&str) -> Option<String>,
    ) -> bool {
        let track = track.filter(|track| !track.title.is_empty());
        let stretch = self.on.as_ref().and_then(|on| on.until(now));
        if let (Some(on), Some((from, to))) = (&mut self.on, stretch) {
            on.heard += to - from;
            on.last = to;
            joined(&mut self.times, (from, to));
            self.times.retain(|(_, to)| *to > now - KEEP);
        }
        let same = matches!((&self.on, &track), (Some(on), Some(track)) if on.track.title == track.title && on.track.artist == track.artist);
        let stopped = !same || !track.as_ref().is_some_and(|track| track.playing);
        let saved = stretch.is_some() && stopped && self.keep(small);
        self.on = track.map(|track| {
            let was = self.on.take().filter(|_| same);
            On {
                since: track.playing.then_some(now),
                heard: was.as_ref().map_or(0, |on| on.heard),
                last: was.as_ref().map_or(now, |on| on.last),
                track,
            }
        });
        saved
    }

    /// The track that is on goes to the top of the list, if it was heard
    /// long enough.
    fn keep(&mut self, small: impl Fn(&str) -> Option<String>) -> bool {
        let Some(on) = self.on.as_ref().filter(|on| on.heard >= LISTENED) else {
            return false;
        };
        let track = &on.track;
        self.entries
            .retain(|one| !one.is(&track.title, &track.artist));
        self.entries.insert(
            0,
            Entry {
                title: track.title.clone(),
                artist: track.artist.clone(),
                app: track.app.clone(),
                art: track.art.as_deref().and_then(small),
                icon: track.icon.clone(),
                at: on.last,
            },
        );
        self.entries.truncate(MOST);
        true
    }

    fn read(&self, now: i64) -> Played {
        let mut times = self.times.clone();
        let playing = self.on.as_ref().filter(|on| on.since.is_some());
        if let Some(stretch) = playing.and_then(|on| on.until(now)) {
            joined(&mut times, stretch);
        }
        let entries = self
            .entries
            .iter()
            .filter(|one| !playing.is_some_and(|on| one.is(&on.track.title, &on.track.artist)))
            .cloned()
            .collect();
        Played { entries, times }
    }
}

/// None while no widget wants it.
static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn log() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file() -> PathBuf {
    taskbar_guard::paths::data_dir().join("played.json")
}

/// Whether a Recently played widget is on the desktop. Without one the
/// list is forgotten.
pub fn wanted(yes: bool) {
    let mut log = log();
    if yes && log.is_none() {
        let saved = std::fs::read(file())
            .ok()
            .and_then(|text| serde_json::from_slice::<Log>(&text).ok());
        *log = Some(saved.unwrap_or_default());
    }
    if !yes {
        *log = None;
        match std::fs::remove_file(file()) {
            Ok(()) => info!("recently played: forgotten"),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => warn!(%err, "recently played: the list stayed"),
        }
    }
}

/// Now playing has news.
#[cfg(windows)]
pub fn hear(view: Option<&crate::ipc::NowPlayingView>) {
    // Times well inside the whole numbers an f64 holds.
    #[allow(clippy::cast_possible_truncation)]
    let left = |view: &crate::ipc::NowPlayingView| {
        (view.duration_ms > 0.0).then(|| (view.duration_ms - view.position_ms).max(0.0) as i64)
    };
    let track = view.map(|view| Heard {
        title: view.title.clone(),
        artist: view.artist.clone(),
        app: view.app.clone(),
        art: view.art.clone(),
        icon: view.app_icon.clone(),
        playing: view.playing,
        left: left(view),
    });
    let mut log = log();
    let Some(log) = log.as_mut() else { return };
    if !log.hear(track, ring::now(), super::cover::small) {
        return;
    }
    let saved = serde_json::to_vec(log)
        .map_err(std::io::Error::other)
        .and_then(|text| std::fs::write(file(), text));
    if let Err(err) = saved {
        warn!(%err, "recently played: not saved");
    }
}

pub fn read() -> Played {
    // The first question starts Now playing's thread. What was on before
    // the list was wanted, `hear` wasn't told.
    #[cfg(windows)]
    {
        let view = crate::now_playing::read();
        let missed = log().as_ref().is_some_and(|log| log.on.is_none());
        if missed && view.is_some() {
            hear(view.as_ref());
        }
    }
    log()
        .as_ref()
        .map(|log| log.read(ring::now()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: i64 = 1_000;

    fn track(title: &str, playing: bool) -> Heard {
        Heard {
            title: title.into(),
            artist: "Mara Ilse".into(),
            app: "Spotify".into(),
            playing,
            ..Heard::default()
        }
    }

    impl Log {
        fn on(&mut self, title: &str, playing: bool, now: i64) -> bool {
            self.hear(Some(track(title, playing)), now, |_| None)
        }

        fn off(&mut self, now: i64) -> bool {
            self.hear(None, now, |_| None)
        }
    }

    fn titles(played: &Played) -> Vec<&str> {
        played
            .entries
            .iter()
            .map(|one| one.title.as_str())
            .collect()
    }

    #[test]
    fn a_track_is_listed_once_the_next_one_plays() {
        let mut log = Log::default();
        assert!(!log.on("One", true, 0));
        assert_eq!(titles(&log.read(100 * SECOND)), Vec::<&str>::new());
        assert!(log.on("Two", true, 200 * SECOND));
        let played = log.read(210 * SECOND);
        assert_eq!(titles(&played), ["One"]);
        assert_eq!(played.entries[0].at, 200 * SECOND);
        assert_eq!(played.times, [(0, 210 * SECOND)]);
        // Skipped after ten seconds.
        assert!(!log.on("Three", true, 210 * SECOND));
        assert!(log.on("One", true, 260 * SECOND));
        // The one that plays isn't one that was played.
        assert_eq!(titles(&log.read(270 * SECOND)), ["Three"]);
        assert!(log.off(300 * SECOND));
        assert_eq!(titles(&log.read(400 * SECOND)), ["One", "Three"]);
    }

    #[test]
    fn a_paused_track_counts_what_was_heard() {
        let mut log = Log::default();
        log.on("One", true, 0);
        assert!(!log.on("One", false, 20 * SECOND));
        assert!(!log.on("One", true, 100 * SECOND));
        assert!(log.on("One", false, 115 * SECOND));
        let played = log.read(500 * SECOND);
        assert_eq!(played.entries[0].at, 115 * SECOND);
        assert_eq!(
            played.times,
            [(0, 20 * SECOND), (100 * SECOND, 115 * SECOND)]
        );
        // Closed much later: it was last heard at the pause.
        log.off(900 * SECOND);
        assert_eq!(log.read(900 * SECOND).entries[0].at, 115 * SECOND);
    }

    #[test]
    fn a_pc_that_slept_didnt_play() {
        let mut log = Log::default();
        let one = Heard {
            left: Some(60 * SECOND),
            ..track("One", true)
        };
        log.hear(Some(one), 0, |_| None);
        log.off(9_000 * SECOND);
        let played = log.read(9_000 * SECOND);
        assert_eq!(played.times, [(0, 70 * SECOND)]);
        assert_eq!(played.entries[0].at, 70 * SECOND);
    }

    #[test]
    fn it_keeps_the_last_ones_and_two_days() {
        let mut log = Log::default();
        for at in 0..20 {
            log.on(&at.to_string(), true, at * 40 * SECOND);
        }
        assert_eq!(log.entries.len(), MOST);
        assert_eq!(log.entries[0].title, "18");
        log.off(800 * SECOND);
        log.on("Late", true, 3 * KEEP);
        log.off(3 * KEEP + 40 * SECOND);
        assert_eq!(log.times, [(3 * KEEP, 3 * KEEP + 40 * SECOND)]);
    }

    #[test]
    fn it_reads_what_it_saved() {
        let mut log = Log::default();
        log.on("One", true, 0);
        log.on("Two", true, 90 * SECOND);
        let text = serde_json::to_vec(&log).unwrap_or_default();
        let back: Log = serde_json::from_slice(&text).unwrap_or_default();
        assert_eq!(back.entries, log.entries);
        assert_eq!(back.times, log.times);
    }
}
