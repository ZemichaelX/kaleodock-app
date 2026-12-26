//! The Island steps aside for windows (KD-419, docs/island-and-music.md).
//!
//! With "Island" on Automatic, the Island's page shows its lasting states
//! (a song, a timer, an event, Do Not Disturb) only while no window of
//! another app is under the compact Island, when one of them calls it for
//! a few seconds, or when the user brings it by hand
//! (src/island/aside.ts has that rule). This file is what the page can't
//! know by itself:
//!
//! - **Whether a window is under it.** The dock's own watch
//!   (`win::in_the_way`), a second one on the Island's place: one rule for
//!   both, nothing that polls. It runs only while the choice is Automatic
//!   and the page says something lasting is live. A window the user drags
//!   or sizes counts once it is let go.
//! - **Brought by hand.** A strip at the screen's top edge, 2 px high and
//!   200 wide above the Island, takes the pointer only while the Island is
//!   away with something live: the pointer resting there 250 ms brings
//!   the Island, crossing it brings nothing. With the dock on the top edge
//!   there is no strip, and the Island comes when the dock comes. F6 brings
//!   it too.
//!
//! What it knows goes to the page as `IslandWay`, each time it changes.
//! The Island's window is shown and hidden as before, on the page's word
//! (`island::live`). Away, the window is hidden and its sensor covers
//! nothing: every click there reaches the window below.
//!
//! All state is on the main thread. The watch and the strip's sensor have
//! threads of their own and only leave a word for this one.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use kaleo_core::island::{EDGE_REST_MS, Input, IslandMode, Sensor};
use kaleo_core::win::in_the_way::{self, InTheWay};
use kaleo_core::win::sensor::PointerSensor;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};

use crate::ipc::{IslandChoice, IslandWay};

#[derive(Default)]
struct State {
    app: Option<AppHandle>,
    mode: IslandMode,
    /// The page has something lasting that is live.
    waits: bool,
    /// A window is under the compact Island; `None` while nothing watches.
    covered: Option<bool>,
    watch: Option<InTheWay>,
    /// The strip at the top edge. Made the first time it is needed and
    /// kept; it covers nothing while it is not.
    edge: Option<PointerSensor>,
    by: ByHand,
    told: Option<IslandWay>,
}

/// Brought by hand: the pointer rested on the strip and is still there, a
/// dock on the top edge has come in, or F6 asked.
#[derive(Default, Clone, Copy)]
struct ByHand {
    edge: bool,
    dock: bool,
    keys: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
}

/// For the strip's sensor, which tells on its own thread.
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
/// The pointer is on the strip.
static ON_EDGE: AtomicBool = AtomicBool::new(false);
/// Which visit to the strip this is: a rest that ends counts for its own.
static VISIT: AtomicU64 = AtomicU64::new(0);

/// Keeps the app's handle. Main thread, at start-up.
pub fn start(app: &AppHandle) {
    with(|state| state.app = Some(app.clone()));
    *APP.lock().unwrap_or_else(PoisonError::into_inner) = Some(app.clone());
}

/// `KALEO_ISLAND` in the environment (`automatic`, `always` or `off`)
/// stands in for the choice in Settings, in any build, as `KALEO_LOG`
/// does for the log: the CI checks that judge the Island's pointer, its
/// look and its place over a window were written for an Island that stays
/// there, and run with `always` (scripts/ci/Kaleo.ps1). Nothing is saved
/// by it.
fn forced() -> Option<IslandMode> {
    static FORCED: OnceLock<Option<IslandMode>> = OnceLock::new();
    *FORCED.get_or_init(|| {
        let asked = std::env::var("KALEO_ISLAND").ok()?;
        let mode = match asked.to_ascii_lowercase().as_str() {
            "automatic" => IslandMode::Automatic,
            "always" => IslandMode::Always,
            "off" => IslandMode::Off,
            _ => return None,
        };
        info!(
            ?mode,
            "island: KALEO_ISLAND stands in for the choice in Settings"
        );
        Some(mode)
    })
}

/// The choice in Settings, at start-up and whenever it changes. Main
/// thread.
pub fn set_mode(mode: IslandMode) {
    let mode = forced().unwrap_or(mode);
    let changed = with(|state| std::mem::replace(&mut state.mode, mode) != mode);
    if changed == Some(true) {
        info!(?mode, "island: the choice for windows under it");
    }
    settle();
}

/// The page has something lasting that is live (`true`), or nothing any
/// more. Main thread.
pub fn waits(waits: bool) {
    with(|state| state.waits = waits);
    settle();
}

/// What the page is told, as it is now. Main thread.
pub fn way() -> IslandWay {
    with(|state| state.way()).unwrap_or(IslandWay {
        mode: IslandChoice::Always,
        covered: None,
        called: false,
    })
}

/// The Island's place changed: the dock moved, another scale, or the
/// compact surface rests somewhere else. Main thread.
pub fn placed() {
    with(|state| {
        if let (Some(watch), Some(under)) = (&state.watch, crate::island::under()) {
            watch.set_glass(under);
        }
    });
    settle();
}

/// A dock on the top edge came in after it had been away (`true`), or
/// went. There the Island has no edge of its own and comes with the dock.
/// Main thread.
pub fn dock_came(on: bool) {
    with(|state| state.by.dock = on);
    settle();
}

/// F6 asks for the Island while it is away (`true`), or the keyboard has
/// left it. `true` back where there is something to bring. Main thread.
pub fn keys(on: bool) -> bool {
    let brought = with(|state| {
        state.by.keys = on && state.watch.is_some();
        state.by.keys
    });
    settle();
    brought == Some(true)
}

/// Whether the Island is away with something live that F6 could bring.
pub fn can_be_brought() -> bool {
    with(|state| state.watch.is_some() && state.covered == Some(true)) == Some(true)
}

impl State {
    fn way(&self) -> IslandWay {
        IslandWay {
            mode: self.mode.into(),
            covered: self.covered,
            called: self.by.edge || self.by.dock || self.by.keys,
        }
    }
}

/// Starts or ends the watch and the strip for what is wanted now, and
/// tells the page what changed.
fn settle() {
    let Some(Some(app)) = with(|state| state.app.clone()) else {
        return;
    };
    let under = crate::island::under();
    let wanted = with(|state| state.mode == IslandMode::Automatic && state.waits) == Some(true);
    let watching = with(|state| state.watch.is_some()) == Some(true);
    match (wanted, watching, under) {
        (true, false, Some(under)) => {
            // One look now: the page must not show the Island over a
            // window and then take it away.
            let covered = in_the_way::over_now(under);
            let handle = app.clone();
            let watch = InTheWay::start_at_rest(under, move |over| {
                let _ = handle.run_on_main_thread(move || covered_changed(over));
            });
            match watch {
                Ok(watch) => {
                    info!(covered, "island: watching for a window under it");
                    with(|state| {
                        state.watch = Some(watch);
                        state.covered = Some(covered);
                    });
                }
                Err(err) => {
                    // Nothing can say when a window comes or goes: as if
                    // none ever were, which is the Island as it was.
                    warn!(%err, "island: no watch for windows under it; it stays as on Always");
                    with(|state| state.covered = Some(false));
                }
            }
        }
        (false, true, _) | (true, true, None) => {
            info!("island: no longer watching for a window under it");
            with(|state| {
                state.watch = None;
                state.covered = None;
                state.by.edge = false;
                state.by.keys = false;
            });
        }
        (false, false, _) => {
            with(|state| {
                state.covered = None;
                state.by.edge = false;
                state.by.keys = false;
            });
        }
        (true, _, _) => {}
    }
    strip();
    tell(&app);
}

/// The watch says a window came under the Island (`true`) or the last one
/// went. Main thread.
fn covered_changed(over: bool) {
    let news = with(|state| {
        // A word that was on its way when the watch ended.
        state.watch.is_some() && state.covered.replace(over) != Some(over)
    });
    if news == Some(true) {
        info!(covered = over, "island: a window under it");
        settle();
    }
}

/// The strip takes the pointer only while the Island is away with
/// something live, and never with the dock on the top edge.
fn strip() {
    let wanted = with(|state| state.watch.is_some() && state.covered == Some(true)) == Some(true);
    let place = crate::island::edge_strip().filter(|_| wanted);
    let made = with(|state| state.edge.is_some()) == Some(true);
    if place.is_some() && !made {
        match PointerSensor::start(on_edge) {
            Ok(sensor) => drop(with(|state| state.edge = Some(sensor))),
            Err(err) => warn!(%err, "island: no strip at the top edge; F6 still brings it"),
        }
    }
    with(|state| {
        let Some(sensor) = state.edge.as_mut() else {
            return;
        };
        match place {
            Some(strip) => {
                sensor.place(strip, crate::island::window());
                sensor.cover(&[strip]);
            }
            None => sensor.cover(&[]),
        }
    });
    if place.is_none() {
        ON_EDGE.store(false, Ordering::SeqCst);
        with(|state| state.by.edge = false);
    }
}

/// What the pointer does on the strip. On the sensor's own thread: it
/// waits for nothing.
fn on_edge(input: Input) {
    match input {
        Input::Move { touch: false, .. } => {
            if ON_EDGE.swap(true, Ordering::SeqCst) {
                return;
            }
            let visit = VISIT.fetch_add(1, Ordering::SeqCst) + 1;
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(EDGE_REST_MS));
                // Still there, on the same visit: it rested.
                if ON_EDGE.load(Ordering::SeqCst) && VISIT.load(Ordering::SeqCst) == visit {
                    on_main(|| by_edge(true));
                }
            });
        }
        Input::Leave => {
            ON_EDGE.store(false, Ordering::SeqCst);
            on_main(|| by_edge(false));
        }
        // A finger does not rest; a press there is no call.
        _ => {}
    }
}

fn on_main(work: impl FnOnce() + Send + 'static) {
    let app = APP.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some(app) = app {
        let _ = app.run_on_main_thread(work);
    }
}

fn by_edge(on: bool) {
    let news = with(|state| {
        let on = on && state.watch.is_some();
        std::mem::replace(&mut state.by.edge, on) != on
    });
    if news == Some(true) {
        info!(on, "island: the pointer rests at the top edge");
        settle();
    }
}

fn tell(app: &AppHandle) {
    let Some(Some(way)) = with(|state| {
        let way = state.way();
        (state.told.replace(way) != Some(way)).then_some(way)
    }) else {
        return;
    };
    debug!(?way, "island: the page is told of its place");
    if let Err(err) = way.emit_to(app, crate::island::LABEL) {
        warn!(%err, "island: the page was not told of its place");
    }
}
