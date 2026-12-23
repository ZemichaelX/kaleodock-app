//! Puts a Scene on. The switch is made in settings.json by its one writer,
//! in one write, and what the file has from then on is what the dock's
//! apps, the widgets, Do Not Disturb and the pages are given.
//!
//! Do Not Disturb from a Scene is Kaleo's own change (`Origin::Auto`):
//! every way out puts it back, unless the user switched it by hand since
//! (docs/decisions.md). Here that also goes for leaving the Scene
//! ([`SceneQuiet`]).

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use kaleo_core::scenes::auto::{Auto, Cause, Move, When};
use kaleo_core::scenes::{QuietAsk, SceneId, SceneQuiet, ScenesSettings};
use kaleo_core::settings::Settings;
use kaleo_core::widgets::PlacedWidget;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use super::{ScenesChanged, ScenesView};

#[derive(Default)]
pub(super) struct Now {
    /// As they are saved.
    pub scenes: ScenesSettings,
    pub auto: Auto,
    /// A game that filled the screen still runs.
    pub playing: bool,
    quiet: SceneQuiet,
    /// The numbers whose key another app has.
    taken: Vec<u8>,
    /// A full-screen app is in front: the keys are its own meanwhile.
    pub fullscreen: bool,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

pub(super) fn with<T>(work: impl FnOnce(&mut Now) -> T) -> T {
    let mut now: MutexGuard<'_, Option<Now>> = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    work(now.get_or_insert_with(Now::default))
}

/// The saved Scenes, read at start.
pub fn configure(scenes: &ScenesSettings) {
    with(|now| now.scenes = scenes.clone());
}

/// The Scene that is on; `None` for the Desktop.
pub fn on() -> Option<SceneId> {
    with(|now| now.scenes.on)
}

/// The widgets put away with the Desktop and the other Scenes.
pub fn away() -> Vec<PlacedWidget> {
    with(|now| now.scenes.elsewhere())
}

pub fn view() -> ScenesView {
    with(|now| ScenesView::new(&now.scenes, &now.taken))
}

/// Takes the keys, and Do Not Disturb if a Scene is still on that wants it.
/// Once, after the tray has started.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    if let Some(scene) = on() {
        info!(?scene, "scenes: on since last time");
    }
    want_quiet();
    hold_keys();
    super::auto::start();
}

/// The user switches to `to`, or to the Desktop for `None`. It stays, also
/// when what turned a Scene on by itself ends. `why` is for the log. Any
/// thread.
pub fn switch(to: Option<SceneId>, why: &'static str) {
    change(why, move |settings, area| {
        with(|now| now.auto.by_hand());
        settings.scenes.back = None;
        settings.switch_scene(to, area)
    });
}

/// Makes the switch that is due by itself, if one still is.
pub(super) fn arrange() {
    change("by itself", |settings, area| {
        let due = with(|now| now.auto.next(settings.scenes.on, settings.scenes.back));
        due.is_some_and(|Move { to, back }| {
            settings.scenes.back = back;
            settings.switch_scene(to, area)
        })
    });
}

/// Changes which Scene is on, in the settings and then on screen: `work`
/// says whether it is another one, with the area the widgets go in.
fn change(
    why: &'static str,
    work: impl FnOnce(&mut Settings, (i32, i32)) -> bool + Send + 'static,
) {
    let Some(app) = APP.get() else {
        return;
    };
    // The widgets, and the area they go in, are the main thread's.
    let asked = app.run_on_main_thread(move || {
        let Some(area) = crate::widgets::area() else {
            warn!("scenes: not switched, the dock isn't placed yet");
            return;
        };
        crate::settings_write::change("scene", move |settings| {
            if work(settings, area) {
                info!(to = ?settings.scenes.on, why, "scenes: switched");
                show(settings);
            } else {
                took(settings);
            }
        });
    });
    if let Err(err) = asked {
        warn!(%err, "scenes: not switched");
    }
}

/// Whether `scene` turns Do Not Disturb on.
pub fn set_quiet(scene: SceneId, on: bool) {
    crate::settings_write::change("scene: Do Not Disturb", move |settings| {
        settings.scenes.scene_mut(scene).quiet = on;
        took(settings);
        want_quiet();
    });
}

/// When `scene` turns on by itself; `None` for never.
pub fn set_when(scene: SceneId, when: Option<When>) {
    crate::settings_write::change("scene: turns on by itself", move |settings| {
        settings.scenes.scene_mut(scene).when = when.map(When::checked);
        edited(settings);
    });
}

/// Whether Game turns on by itself with a full-screen game.
pub fn set_games(on: bool) {
    crate::settings_write::change("scene: full-screen games", move |settings| {
        settings.scenes.games = on;
        edited(settings);
    });
}

/// The user changed when Scenes turn on by themselves. What is on stays on,
/// for good if the reason for it was taken away.
fn edited(settings: &mut Settings) {
    let playing = with(|now| {
        now.scenes = settings.scenes.clone();
        now.playing
    });
    let found: Vec<Cause> = super::auto::now(playing);
    let due = with(|now| {
        now.auto.edited(&found);
        now.auto.next(settings.scenes.on, settings.scenes.back)
    });
    if due.is_some_and(|due| due.back.is_none()) {
        settings.scenes.back = None;
    }
    took(settings);
    super::auto::look();
}

/// Alt+1 to Alt+7 and Alt+0, on or off.
pub fn set_keys(on: bool) {
    crate::settings_write::change("scene: keys", move |settings| {
        settings.scenes.keys = on;
        took(settings);
        hold_keys();
    });
}

/// Puts what is in `settings` on screen. The writer's thread.
fn show(settings: &Settings) {
    crate::apps::set_pins(settings.apps.pinned.clone());
    let (scene, layout) = (settings.scenes.on, settings.widgets.clone());
    let away = settings.scenes.elsewhere();
    if let Some(app) = APP.get() {
        let shown = app.run_on_main_thread(move || {
            // One open now is for an app or a widget that may be gone.
            crate::menu::close_now();
            crate::widgets::show_scene(scene, layout, away);
        });
        if let Err(err) = shown {
            warn!(%err, "scenes: the widgets stay as they were");
        }
    }
    took(settings);
    want_quiet();
}

/// Keeps what is saved now, and tells the pages.
fn took(settings: &Settings) {
    with(|now| now.scenes = settings.scenes.clone());
    tell();
}

fn tell() {
    if let Some(app) = APP.get()
        && let Err(err) = ScenesChanged(view()).emit(app)
    {
        warn!(%err, "scenes: the pages were not told");
    }
}

fn want_quiet() {
    // Not read yet is as good as not answered yet.
    let (on, pending) =
        crate::tray::current().map_or((false, true), |tray| (tray.quiet.on, tray.quiet.pending));
    ask(with(|now| {
        let wanted = now.scenes.quiet();
        now.quiet.want(wanted, on, pending)
    }));
}

/// The tray thread has news of Do Not Disturb.
pub fn heard_quiet(on: bool, pending: bool) {
    ask(with(|now| now.quiet.heard(on, pending)));
}

/// The user switched Do Not Disturb, or gave it an end: it is theirs, and
/// leaving the Scene leaves it as it is.
pub fn by_hand() {
    with(|now| now.quiet.by_hand());
}

fn ask(what: Option<QuietAsk>) {
    let Some(what) = what else {
        return;
    };
    info!(?what, "scenes: Do Not Disturb");
    crate::tray::set_quiet_auto(what == QuietAsk::On);
}

/// A full-screen app came or went. Its Alt keys are its own: games use
/// Alt with a number too, and the dock isn't there to show a switch.
pub fn fullscreen(open: bool) {
    let changed = with(|now| std::mem::replace(&mut now.fullscreen, open) != open);
    if changed {
        hold_keys();
        super::auto::look();
    }
}

/// Holds the keys or gives them back, as it should be now. On a thread of
/// its own: the one that holds them may take a moment to answer.
fn hold_keys() {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let spawned = std::thread::Builder::new()
        .name("scene keys".into())
        .spawn(|| {
            let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
            let (keys, hold) = with(|now| {
                let keys = now.scenes.keys;
                (keys, keys && !now.fullscreen)
            });
            let mut taken = Vec::new();
            for number in 0..=7 {
                let press = move || {
                    if let Some(to) = SceneId::of_key(number) {
                        switch(to, "its key");
                    }
                };
                let works = crate::shortcut::scene_key(number, hold.then(|| Box::new(press) as _));
                if hold && !works {
                    taken.push(number);
                }
            }
            info!(hold, ?taken, "scenes: Alt+1 to Alt+7 and Alt+0");
            // Given back for a while, what is known of them stays.
            let news = (hold || !keys)
                && with(|now| {
                    let news = now.taken != taken;
                    now.taken = taken;
                    news
                });
            if news {
                tell();
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "scenes: no thread for their keys");
    }
}
