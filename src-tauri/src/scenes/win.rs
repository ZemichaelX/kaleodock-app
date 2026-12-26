//! Puts a Scene on. The switch is made in settings.json by its one writer,
//! in one write, and once that is saved, what the file has is what the
//! dock's apps, the widgets, the wallpaper, Do Not Disturb and the pages are
//! given. A switch that can't be saved isn't made: the screen and the file
//! never have two Scenes on.
//!
//! Do Not Disturb from a Scene is Kaleo's own change (`Origin::Auto`):
//! every way out puts it back, unless the user switched it by hand since
//! (docs/decisions.md). Here that also goes for leaving the Scene
//! ([`SceneQuiet`]).

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::Thread;
use std::time::{Duration, Instant};

use kaleo_core::apps::PinnedApp;
use kaleo_core::notifications::{Action, Part, Source};
use kaleo_core::scenes::auto::{Auto, Kind, Move, Playing, Reason, When};
use kaleo_core::scenes::{QuietAsk, QuietNews, SceneId, SceneQuiet, ScenesSettings};
use kaleo_core::settings::{Settings, WriteError};
use kaleo_core::widgets::PlacedWidget;
use kaleo_core::win::apps::shell;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use super::{ScenesChanged, ScenesView, SelfHint};
use crate::ipc::QuietView;

#[derive(Default)]
pub(super) struct Now {
    /// As they are saved.
    pub scenes: ScenesSettings,
    /// The pins of the place that is on, as they are saved.
    pub pins: Vec<PinnedApp>,
    pub auto: Auto,
    pub playing: Option<Playing>,
    /// How often the user changed when Scenes turn on.
    pub edits: u64,
    quiet: SceneQuiet,
    /// The numbers whose key another app has.
    taken: Vec<u8>,
    /// Why the last switch couldn't be saved, so wasn't made.
    unsaved: Option<&'static str>,
    /// A full-screen app is in front: the keys are its own meanwhile.
    pub fullscreen: bool,
    /// The first Scene by key, or by itself, has come and its toast hasn't
    /// ([`take_hint`]).
    hint: Option<Hint>,
    /// The one that waits until no app has the whole screen
    /// ([`say_why`]).
    waits_to_say: Option<Thread>,
}

/// Which first Scene is told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    Key,
    Itself(SceneId, Kind),
}

impl Now {
    /// Whether the switch to what is on in `saved` is a first one that the
    /// user is told of.
    fn first(&self, who: Who, saved: &ScenesSettings) -> Option<Hint> {
        if saved.key_hint && !self.scenes.key_hint {
            return Some(Hint::Key);
        }
        // One that goes back by itself has nothing to go back to.
        let (Who::Kaleo, Some(scene), Some(_)) = (who, saved.on, saved.back) else {
            return None;
        };
        let why = self.auto.kind(Instant::now())?;
        let told = *saved.clone().self_told(why);
        (!told && self.waits_to_say.is_none()).then_some(Hint::Itself(scene, why))
    }
}

/// What the first Scene by key says, and what its two buttons send back.
const HINT: &str = "Alt+0 goes back to your desktop.";
const GO_BACK: &str = "scene-back";
const KEYS_OFF: &str = "scene-keys-off";
/// The same for the first one by itself.
const GO_BEFORE: &str = "scene-before";
const NOT_FOR_GAMES: &str = "scene-not-for-games";
/// And its mode ([`SceneId::mode`]).
const NOT_BY_ITSELF: &str = "scene-not-by-itself-";

/// How often [`say_why`] looks, beside the dock's word that a full-screen
/// app has gone, which can come late or not at all (KD-211).
const LOOK_AT_THE_SCREEN: Duration = Duration::from_secs(5);
/// A game may leave the screen for a moment while it starts, and one that
/// closed takes its Scene with it a moment later (`auto::GONE`): what is said
/// is what is true after both.
const SCREEN_IS_FREE: Duration = Duration::from_secs(4);

/// Listing the Start menu takes milliseconds. After this long the shell
/// hangs, and the next switch may ask it again.
const LIST_AGAIN: Duration = Duration::from_secs(30);

/// Since when the Start menu is being listed.
static LISTING: Mutex<Option<Instant>> = Mutex::new(None);
static NOW: Mutex<Option<Now>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

pub(super) fn with<T>(work: impl FnOnce(&mut Now) -> T) -> T {
    let mut now: MutexGuard<'_, Option<Now>> = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    work(now.get_or_insert_with(Now::default))
}

/// The saved Scenes, read at start, with what held then.
pub fn configure(settings: &Settings) {
    let scenes = &settings.scenes;
    with(|now| {
        now.auto = Auto::new(scenes);
        // It runs for as long as it is open, also behind another window.
        now.playing = scenes.began.iter().find_map(|cause| match &cause.reason {
            Reason::Game { key: Some(key) } => Some(Playing {
                key: Some(key.clone()),
            }),
            _ => None,
        });
        now.scenes = scenes.clone();
        now.pins.clone_from(&settings.apps.pinned);
    });
    crate::glass::scene_on(scenes.on);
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
    with(|now| ScenesView::new(&now.scenes, &now.taken, now.unsaved))
}

/// Takes the keys, and Do Not Disturb if a Scene is still on that wants it.
/// Once, after the tray has started.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    crate::settings_write::look("scene: its first apps", list_apps_if_waited_for);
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
    switched(to, why, false);
}

fn switched(to: Option<SceneId>, why: &'static str, by_key: bool) {
    crate::wallpapers::clicked();
    change(why, Who::User(to), move |settings, area| {
        settings.scenes.back = None;
        // In the same write: a Scene left by hand is left after a restart.
        let (mut auto, playing) = with(|now| (now.auto.clone(), now.playing.clone()));
        auto.by_hand(&super::auto::now(settings, playing.as_ref()));
        auto.note(&mut settings.scenes);
        let made = go(settings, to, area);
        if made && by_key {
            // In the same write, so it never comes twice.
            let goes_back = with(|now| !now.taken.contains(&0));
            settings.scenes.came_by_key(goes_back);
        }
        made
    });
}

/// Whether the toast of the first Scene by key, or by itself, is still to
/// come, once. The wallpaper's thread asks, when it knows whether its own
/// question goes with it: never two toasts for one switch.
pub fn take_hint() -> Option<Hint> {
    with(|now| now.hint.take())
}

/// That toast: how to go back, and `more`, a question that is due at the
/// same moment, in the same toast.
pub fn say_hint(hint: Hint, more: Option<Part>) {
    match hint {
        Hint::Key => {
            let buttons = vec![
                button("Go back", GO_BACK.to_owned()),
                button("Turn these keys off", KEYS_OFF.to_owned()),
            ];
            put(on(), HINT, "", buttons, more);
        }
        Hint::Itself(scene, why) => say_why(scene, why, more),
    }
}

fn button(label: &str, id: String) -> Action {
    Action {
        label: label.to_owned(),
        id,
    }
}

/// A toast about `scene`, with its icon. With no Scene on any more it is one
/// of Kaleo's own like any other.
fn put(scene: Option<SceneId>, title: &str, text: &str, buttons: Vec<Action>, more: Option<Part>) {
    match (scene, more) {
        (Some(scene), more) => {
            crate::notifications::ask_scene(scene, title, text, buttons, more);
        }
        (None, Some(more)) => {
            crate::notifications::ask_both(Source::Trial, title, text, buttons, more);
        }
        (None, None) => crate::notifications::ask(Source::Trial, title, text, buttons),
    }
}

/// Says why `scene` turned on by itself once no app has the whole screen: a
/// game brings it, and what the person then finds with Alt+Tab is another
/// desktop. On a thread of its own, asleep in between. That it was said is
/// saved with the toast, so a PC switched off during the game is told next
/// time.
fn say_why(scene: SceneId, why: Kind, more: Option<Part>) {
    let spawned = std::thread::Builder::new()
        .name("scene why".into())
        .spawn(move || {
            with(|now| now.waits_to_say = Some(std::thread::current()));
            loop {
                if !kaleo_core::win::cover::fullscreen_in_front() {
                    std::thread::sleep(SCREEN_IS_FREE);
                    if !kaleo_core::win::cover::fullscreen_in_front() {
                        break;
                    }
                }
                std::thread::park_timeout(LOOK_AT_THE_SCREEN);
            }
            let (still_on, alt_0) = with(|now| {
                now.waits_to_say = None;
                let scenes = &now.scenes;
                let back = scenes.back.filter(|_| scenes.on == Some(scene));
                (
                    back.is_some(),
                    back.is_some_and(|back| back.to.is_none())
                        && scenes.keys
                        && !now.taken.contains(&0),
                )
            });
            if crate::exiting() {
                return;
            }
            let Some(hint) = SelfHint::new(scene, why, still_on, alt_0) else {
                if let Some(more) = more {
                    crate::notifications::ask(more.source, &more.title, &more.body, more.actions);
                }
                return;
            };
            info!(?why, still_on, "scenes: the first by itself; says why");
            let mut buttons = Vec::new();
            if hint.go_back {
                buttons.push(button("Go back", GO_BEFORE.to_owned()));
            }
            buttons.push(button(
                hint.not_again,
                if why == Kind::Game {
                    NOT_FOR_GAMES.to_owned()
                } else {
                    format!("{NOT_BY_ITSELF}{}", scene.mode())
                },
            ));
            put(Some(scene), &hint.title, hint.text, buttons, more);
            save("scene: told why", move |settings| {
                *settings.scenes.self_told(why) = true;
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "scenes: nobody says why it turned on");
    }
}

/// Leaves a Scene that turned on by itself for what was on before it.
fn go_before(why: &'static str) {
    let back = with(|now| now.scenes.back);
    switch(back.and_then(|back| back.to), why);
}

/// A button of one of Kaleo's toasts: whether it was that toast's.
pub fn answered(button: &str) -> bool {
    match button {
        GO_BACK => {
            switch(None, "the toast's Go back");
        }
        // Alt+0 goes with the other keys: left in the Scene, they would have
        // no key out of it, and most likely pressed one by accident.
        KEYS_OFF => {
            info!("scenes: their keys are turned off from the toast");
            switch(None, "the toast's Turn these keys off");
            set_keys(false);
        }
        GO_BEFORE => go_before("the toast's Go back"),
        // Game goes too, if a game brought it: what brings it no more would
        // not take it away either.
        NOT_FOR_GAMES => {
            info!("scenes: games turn none on, from the toast");
            if with(|now| now.scenes.on == Some(SceneId::Game) && now.scenes.back.is_some()) {
                go_before("the toast's Not for games");
            }
            set_games(false);
        }
        _ => {
            let Some(scene) = button
                .strip_prefix(NOT_BY_ITSELF)
                .and_then(|mode| SceneId::ALL.into_iter().find(|scene| scene.mode() == mode))
            else {
                return false;
            };
            info!(
                ?scene,
                "scenes: it doesn't turn on by itself, from the toast"
            );
            if with(|now| now.scenes.on == Some(scene) && now.scenes.back.is_some()) {
                go_before("the toast's Not by itself");
            }
            set_when(scene, None);
        }
    }
    true
}

/// A reason for a Scene began or ended: the file has them in their order.
/// One that ended goes from it, or it would count as still there, and as
/// turned down if it was, when it has begun again by the next start.
pub(super) fn save_held() {
    // Here already, so a file that can't be written isn't tried at every
    // look.
    with(|now| now.auto.note(&mut now.scenes));
    crate::settings_write::change("scene: what may turn one on", |settings| {
        with(|now| now.auto.note(&mut settings.scenes));
    });
}

/// Makes the switch that is due by itself, if one still is.
pub(super) fn arrange() {
    change("by itself", Who::Kaleo, |settings, area| {
        let due = with(|now| {
            now.auto
                .next(settings.scenes.on, settings.scenes.back, Instant::now())
        });
        due.is_some_and(|Move { to, back }| {
            settings.scenes.back = back;
            go(settings, to, area)
        })
    });
}

fn go(settings: &mut Settings, to: Option<SceneId>, area: (i32, i32)) -> bool {
    let new = to.filter(|_| settings.scenes.first_time(to));
    // Its first widgets' numbers, taken now: one added on screen meanwhile
    // isn't in the file yet.
    let many = new.map_or(0, SceneId::starts_with_many);
    let above = crate::widgets::take_numbers(settings.highest_widget(), many);
    settings.switch_scene(to, area, above)
}

/// Lists the Start menu's apps while a Scene that turned on for the first
/// time waits for its own, on a thread of its own however long Windows
/// takes, and then gives them. A list that didn't come leaves the Scene
/// waiting, for the next switch or the next start.
fn list_apps_if_waited_for(settings: &Settings) {
    if !settings.waits_for_apps() {
        return;
    }
    {
        let mut listing = LISTING.lock().unwrap_or_else(PoisonError::into_inner);
        if listing.is_some_and(|since| since.elapsed() < LIST_AGAIN) {
            return;
        }
        *listing = Some(Instant::now());
    }
    let spawned = std::thread::Builder::new()
        .name("scene apps".into())
        .spawn(|| {
            let (apps, whole) = {
                let _com = crate::local::com::Com::enter();
                shell::list_start_apps()
            };
            *LISTING.lock().unwrap_or_else(PoisonError::into_inner) = None;
            if whole {
                give_apps(apps.into_iter().map(shell::StartApp::pin).collect());
            } else {
                warn!("scenes: the Start menu's apps weren't listed");
            }
        });
    if let Err(err) = spawned {
        *LISTING.lock().unwrap_or_else(PoisonError::into_inner) = None;
        warn!(%err, "scenes: no thread to list the Start menu's apps");
    }
}

/// Gives the Scenes that wait for them their own of `installed`.
fn give_apps(installed: Vec<PinnedApp>) {
    crate::settings_write::change_then(
        "scene: its first apps",
        move |settings| settings.start_pins(&installed),
        |saved| match saved {
            Ok((got, settings)) => {
                info!(?got, "scenes: their first apps");
                took(settings);
                if got.iter().any(|(id, _)| settings.scenes.on == Some(*id)) {
                    crate::apps::set_pins(settings.scenes.on, settings.apps.pinned.clone());
                }
            }
            Err(err) => warn!(%err, "scenes: their first apps weren't saved"),
        },
    );
}

/// Who wants another Scene.
#[derive(Clone, Copy)]
enum Who {
    /// The user, this one.
    User(Option<SceneId>),
    /// Kaleo: one is due by itself.
    Kaleo,
}

/// Changes which Scene is on, in the settings and, once they are saved, on
/// screen: `work` says whether it is another one, with the area the widgets
/// go in.
fn change(
    why: &'static str,
    who: Who,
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
        // Now or not at all: a Scene that comes on by itself once the disk
        // has room is nobody's wish any more.
        crate::settings_write::change_now(
            "scene",
            move |settings| work(settings, area),
            move |saved| match saved {
                Ok((made, settings)) => {
                    if matches!(who, Who::User(_)) {
                        with(|now| now.auto.by_hand(&settings.scenes.turned_down));
                    }
                    if made {
                        with(|now| now.hint = now.first(who, &settings.scenes).or(now.hint));
                        info!(to = ?settings.scenes.on, why, "scenes: switched");
                        // By its key no window of ours was touched, yet every
                        // page draws anew (KD-406).
                        crate::memory::used(app);
                        show(settings);
                        start_timer(settings);
                    } else {
                        took(settings);
                    }
                }
                Err(err) => stay(who, err),
            },
        );
    });
    if let Err(err) = asked {
        warn!(%err, "scenes: not switched");
    }
}

/// Whether `scene` turns Do Not Disturb on.
pub fn set_quiet(scene: SceneId, on: bool) {
    save("scene: Do Not Disturb", move |settings| {
        settings.scenes.scene_mut(scene).quiet = on;
        // Asked for again: what they did by hand before is over.
        if settings.scenes.on == Some(scene) {
            settings.scenes.quiet_off = false;
        }
    });
}

/// When `scene` turns on by itself; `None` for never.
pub fn set_when(scene: SceneId, when: Option<When>) {
    edit("scene: turns on by itself", move |scenes| {
        let before = scenes.scene_mut(scene).when.take();
        let mut when = when.map(When::checked);
        // The same app again: what its last pin knew stays known.
        if let (
            Some(When::App { key, pin, .. }),
            Some(When::App {
                key: old, pin: was, ..
            }),
        ) = (&mut when, before)
            && *key == old
        {
            *pin = was;
        }
        scenes.scene_mut(scene).when = when;
    });
}

/// Whether Game turns on by itself with a full-screen game.
pub fn set_games(on: bool) {
    edit("scene: full-screen games", move |scenes| scenes.games = on);
}

/// The user changes when Scenes turn on by themselves. What is on stays on,
/// for good if the reason for it was taken away.
fn edit(what: &'static str, change: impl FnOnce(&mut ScenesSettings) + Send + 'static) {
    crate::settings_write::change_then(
        what,
        move |settings| {
            change(&mut settings.scenes);
            let (mut auto, playing) = with(|now| (now.auto.clone(), now.playing.clone()));
            let found = super::auto::now(settings, playing.as_ref());
            auto.edited(&found);
            auto.note(&mut settings.scenes);
            let due = auto.next(settings.scenes.on, settings.scenes.back, Instant::now());
            if due.is_some_and(|due| due.back.is_none()) {
                settings.scenes.back = None;
            }
            auto
        },
        |saved| {
            if let Ok((auto, settings)) = saved {
                // Both at once: a new time must not look as if it had just
                // come.
                with(|now| {
                    now.auto = auto;
                    now.scenes = settings.scenes.clone();
                    now.edits += 1;
                });
                took(settings);
                super::auto::look();
            } else {
                // The page shows it as it still is.
                tell();
            }
        },
    );
}

/// Alt+1 to Alt+7 and Alt+0, on or off.
pub fn set_keys(on: bool) {
    save("scene: keys", move |settings| settings.scenes.keys = on);
}

/// Changes how Scenes are set, and goes by it once it is saved.
fn save(what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
    crate::settings_write::change_then(what, change, |saved| {
        if let Ok(((), settings)) = saved {
            let keys = with(|now| now.scenes.keys) != settings.scenes.keys;
            took(settings);
            want_quiet();
            if keys {
                hold_keys();
            }
        } else {
            // The page shows it as it still is.
            tell();
        }
    });
}

/// A switch couldn't be saved: what was on stays on, and the user hears
/// why. One due by itself is tried again at the next look, up to every
/// minute, and only told once.
fn stay(who: Who, err: &WriteError) {
    let (due, told) = with(|now| {
        let due = now
            .auto
            .next(now.scenes.on, now.scenes.back, Instant::now());
        (due.map(|due| due.to), now.unsaved.is_some())
    });
    let (to, told) = match (who, due) {
        (Who::User(to), _) => (to, false),
        (Who::Kaleo, Some(to)) => (to, told),
        (Who::Kaleo, None) => return,
    };
    let title = to.map_or_else(
        || "Can\u{2019}t go back to Desktop".to_owned(),
        |scene| format!("Can\u{2019}t switch to {}", scene.name()),
    );
    let why = match err {
        WriteError::NewerVersion(_) => {
            "Your settings are from a newer Kaleo Dock. Update Kaleo Dock, then try again."
        }
        WriteError::NotRead => {
            "Kaleo Dock can\u{2019}t read your settings right now. Quit and start it again."
        }
        WriteError::Settings(_) => {
            "Kaleo Dock can\u{2019}t save your settings. Check that the disk isn\u{2019}t full."
        }
    };
    warn!(?to, %err, "scenes: not switched, it couldn't be saved");
    with(|now| now.unsaved = Some(why));
    if told {
        return;
    }
    tell();
    // Kaleo's own word: `Trial` is the source headed "Kaleo Dock".
    crate::notifications::post(Source::Trial, &title, why, Vec::new());
}

/// Puts what is in `settings`, and in the file, on screen. The writer's
/// thread.
fn show(settings: &Settings) {
    crate::apps::set_pins(settings.scenes.on, settings.apps.pinned.clone());
    let widgets = crate::widgets::FromFile::new(settings);
    let scene = settings.scenes.on;
    let pins = settings.apps.pinned.clone();
    // Takes a moment, on a thread of its own: it starts with the switch.
    crate::wallpapers::scene(scene.into());
    if let Some(app) = APP.get() {
        let shown = app.run_on_main_thread(move || {
            crate::menu::put_away();
            // First: the dock and the widgets look at it as they come.
            crate::glass::scene_on(scene);
            crate::widgets::show_scene(widgets);
            crate::edit::scene_on(scene, &pins);
        });
        if let Err(err) = shown {
            warn!(%err, "scenes: the widgets stay as they were");
        }
    }
    took(settings);
    want_quiet();
    list_apps_if_waited_for(settings);
}

/// Focus and Create run a focus timer: the Island's page starts it
/// (`docs/island-scene-timer.md`). Only as the Scene comes on: one that was
/// on when Kaleo quit starts nothing at the next start, and leaving it stops
/// nothing.
fn start_timer(settings: &Settings) {
    let Some((minutes, focus_widget)) = settings.scene_timer() else {
        return;
    };
    if let Some(app) = APP.get() {
        info!(minutes, ?focus_widget, "scenes: asks for its timer");
        crate::island::start_timer(app, minutes, focus_widget);
    }
}

/// settings.json changed, maybe by hand: the dock shows the pins it has for
/// the Scene that is on. Read on the writer's thread, so never as they were
/// before a switch. Which Scene is on is only read at start.
pub fn pins_changed() {
    crate::settings_write::look("pinned apps", |settings| {
        if settings.scenes.on == on() {
            crate::apps::set_pins(settings.scenes.on, settings.apps.pinned.clone());
            with(|now| now.pins.clone_from(&settings.apps.pinned));
            super::auto::look();
        }
    });
}

/// Pins were changed in the dock and are saved: an app may go by another
/// key now.
pub fn pins_saved(settings: &Settings) {
    took(settings);
    super::auto::look();
}

/// Apps to choose from, each by the key a Scene that turns on with it has.
pub fn known_by_rules(apps: &mut Vec<super::SceneApp>) {
    let (scenes, pins) = with(|now| (now.scenes.clone(), now.pins.clone()));
    let open = super::auto::open(&scenes, &pins);
    for app in apps.iter_mut() {
        let mut rules = scenes
            .scenes
            .values()
            .filter_map(|scene| scene.when.as_ref());
        let same = rules.find_map(|when| match when {
            When::App { key, name, .. } if open.same_app(&app.key, key) => Some((key, name)),
            _ => None,
        });
        if let Some((key, name)) = same {
            app.key.clone_from(key);
            app.name.clone_from(name);
        }
    }
    let mut seen = std::collections::HashSet::new();
    apps.retain(|app| seen.insert(app.key.clone()));
}

/// Keeps what is saved now, and tells the pages.
fn took(settings: &Settings) {
    with(|now| {
        now.scenes = settings.scenes.clone();
        now.pins.clone_from(&settings.apps.pinned);
        now.unsaved = None;
    });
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
    let news = quiet_now();
    ask(with(|now| {
        let wanted = now.scenes.quiet();
        now.quiet.want(now.scenes.on, wanted, news)
    }));
}

const fn quiet_news(quiet: QuietView) -> QuietNews {
    QuietNews {
        on: quiet.on,
        pending: quiet.pending,
        windows: quiet.windows,
    }
}

fn quiet_now() -> QuietNews {
    // Not read yet is as good as not answered yet.
    let unread = QuietNews {
        pending: true,
        ..QuietNews::default()
    };
    crate::tray::current().map_or(unread, |tray| quiet_news(tray.quiet))
}

/// The tray thread has news of Do Not Disturb.
pub fn heard_quiet(quiet: QuietView) {
    // On the way out Kaleo puts back its own change: not the user's.
    if crate::exiting() {
        return;
    }
    let (heard, scene) = with(|now| (now.quiet.heard(quiet_news(quiet)), now.scenes.on));
    if heard.left_off {
        keep_off(scene);
    }
    ask(heard.ask);
}

/// Windows' Do Not Disturb is there for the first time, on or off: until
/// now it was Kaleo's own quiet (KD-200).
pub fn quiet_reached(windows_on: bool) {
    with(|now| now.quiet.reached(windows_on));
}

/// The Smart moment that turned Do Not Disturb on is over. Whether the
/// Scene that is on wants it too: then it stays on, and is the Scene's.
pub fn take_over_quiet() -> bool {
    with(|now| now.quiet.take_over())
}

/// The user switched Do Not Disturb to `on`, or gave it an end: it is
/// theirs, and leaving the Scene leaves it as it is.
pub fn by_hand(on: bool) {
    let news = quiet_now();
    let (left_off, scene) = with(|now| (now.quiet.by_hand(on, news), now.scenes.on));
    if left_off {
        keep_off(scene);
    }
}

/// The user switched Do Not Disturb off by hand in `scene`: it stays off
/// until they leave it, also after a restart.
fn keep_off(scene: Option<SceneId>) {
    info!(
        ?scene,
        "scenes: Do Not Disturb is off by hand, until it is left"
    );
    save("scene: Do Not Disturb off by hand", move |settings| {
        if settings.scenes.on == scene {
            settings.scenes.quiet_off = true;
        }
    });
}

fn ask(what: Option<QuietAsk>) {
    let Some(what) = what else {
        return;
    };
    if what == QuietAsk::Off && crate::moments::holds_quiet() {
        info!("scenes: Do Not Disturb stays on for a Smart moment");
        with(|now| now.quiet.kept_by_moment());
        crate::moments::left_by_scene();
        return;
    }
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
        if !open {
            with(|now| {
                if let Some(waits) = &now.waits_to_say {
                    waits.unpark();
                }
            });
        }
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
                        switched(to, "its key", true);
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
