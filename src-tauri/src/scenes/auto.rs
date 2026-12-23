//! Notices when a Scene should turn on by itself: an app of one opens or
//! closes, a time comes, or a game fills the screen. The rules are
//! `kaleo_core::scenes::auto`.
//!
//! One thread, asleep until the dock's list of apps changes, a full-screen
//! app comes or goes. Only with a time set does it also look at the clock,
//! once a minute, so a changed clock and a PC that slept need nothing more.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::scenes::ScenesSettings;
use kaleo_core::scenes::auto::{Cause, Playing, causes, timed};
use kaleo_core::win::clock;
use tracing::{info, warn};

use super::win::{arrange, save_turned_down, with};

/// An app that starts may close its first window before the next opens, and
/// a game may leave the screen for a moment: only what stays away this long
/// has ended.
const GONE: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_mins(1);

static THREAD: Mutex<Option<Sender<()>>> = Mutex::new(None);
/// The dock's list of apps has come. Before it, an app that is open looks
/// closed, and what the user turned down with it would count as ended.
static LISTED: AtomicBool = AtomicBool::new(false);

struct Open {
    keys: Vec<String>,
    active: Option<(String, String)>,
}

pub fn start() {
    let (sender, news) = mpsc::channel();
    match std::thread::Builder::new()
        .name("scene auto".into())
        .spawn(move || watch(&news))
    {
        Ok(_) => {
            *THREAD.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
            // The list may have come before this thread.
            look();
        }
        Err(err) => warn!(%err, "scenes: no thread, so none turns on by itself"),
    }
}

/// The dock's list of apps changed, or came for the first time.
pub fn apps_changed() {
    LISTED.store(true, Ordering::SeqCst);
    look();
}

/// Something a Scene may turn on or off with changed.
pub fn look() {
    if !LISTED.load(Ordering::SeqCst) {
        return;
    }
    if let Some(thread) = &*THREAD.lock().unwrap_or_else(PoisonError::into_inner) {
        let _ = thread.send(());
    }
}

/// What holds now, as `scenes` are set. The game that runs is the thread's
/// to know.
pub fn now(scenes: &ScenesSettings, game: Option<&Playing>) -> Vec<Cause> {
    causes(scenes, &open_apps().keys, clock::local_minutes(), game)
}

fn open_apps() -> Open {
    let apps = crate::ipc::APPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let open = || apps.iter().filter(|app| !app.windows.is_empty());
    Open {
        keys: open().map(|app| app.key.clone()).collect(),
        active: open()
            .find(|app| app.active)
            .map(|app| (app.key.clone(), app.name.clone())),
    }
}

/// Whether a game is on: one that filled the screen, until it closes.
fn play(
    playing: Option<Playing>,
    fullscreen: bool,
    open: &Open,
    no_game: &mut Option<String>,
) -> Option<Playing> {
    if !fullscreen {
        *no_game = None;
    }
    let playing = playing.filter(|game| {
        game.key
            .as_ref()
            .map_or(fullscreen, |key| open.keys.contains(key))
    });
    if !fullscreen || playing.as_ref().is_some_and(|game| game.key.is_some()) {
        return playing;
    }
    if let Some((key, name)) = &open.active
        && no_game.as_ref() != Some(key)
    {
        if crate::local::games::is_game(key, name) {
            return Some(Playing {
                key: Some(key.clone()),
            });
        }
        // Not asked again for every new title of a film.
        *no_game = Some(key.clone());
    }
    playing
        .or_else(|| kaleo_core::win::cover::game_has_the_screen().then_some(Playing { key: None }))
}

fn watch(news: &Receiver<()>) {
    // A game the user turned down before the start may still run.
    let mut playing = with(|now| now.playing.clone());
    let mut no_game = None;
    // Since when something that held has been away.
    let mut away: Option<Instant> = None;
    // The dock's first list of apps is the first news.
    let mut wait = None;
    loop {
        let heard = match wait {
            Some(wait) => news.recv_timeout(wait),
            None => news.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if heard == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        // A window's title may change many times a second.
        while news.try_recv().is_ok() {}
        let (fullscreen, scenes, edits) =
            with(|now| (now.fullscreen, now.scenes.clone(), now.edits));
        playing = if scenes.games {
            play(playing, fullscreen, &open_apps(), &mut no_game)
        } else {
            None
        };
        let found = now(&scenes, playing.as_ref());
        let left = if with(|now| now.auto.loses(&found)) {
            GONE.saturating_sub(away.get_or_insert_with(Instant::now).elapsed())
        } else {
            Duration::ZERO
        };
        if left.is_zero() {
            away = None;
            let (due, ended) = with(|now| {
                now.playing.clone_from(&playing);
                // Changed since: `found` is of the old times, and the news
                // of it is on its way here.
                if now.edits != edits {
                    return (false, false);
                }
                now.auto.see(&found);
                let due = now.auto.next(now.scenes.on, now.scenes.back);
                (
                    due.is_some(),
                    now.auto.turned_down() != now.scenes.turned_down,
                )
            });
            if ended {
                save_turned_down();
            }
            if due {
                // Not which app or game it is.
                let found: Vec<_> = found.iter().map(|one| (one.scene, one.kind())).collect();
                info!(?found, "scenes: one turns on or off by itself");
                arrange();
            }
        }
        wait = if left.is_zero() {
            with(|now| timed(&now.scenes)).then_some(LOOK)
        } else {
            Some(left)
        };
    }
}
