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
//!   200 wide above the Island, is there only while the Island is away
//!   with something live, and it never keeps a press from the window
//!   under it: at the pointer's first touch it lets go of everything and
//!   one wait of 250 ms begins. At its end the app looks once: the pointer
//!   still there and no button pressed, the Island comes; the pointer
//!   gone, the strip is back; a button was pressed, the Island does not
//!   come until the pointer has left and returned ([`rest`]). So pushing
//!   the pointer to the top and pressing a tab or a title bar works as
//!   without Kaleo. With the dock on the top edge there is no strip, and
//!   the Island comes when the dock comes. F6 brings it too.
//!
//! What it knows goes to the page as `IslandWay`, each time it changes.
//! The Island's window is shown and hidden as before, on the page's word
//! (`island::live`). Away, the window is hidden and its sensor covers
//! nothing: every click there reaches the window below.
//!
//! All state is on the main thread. The watch and the strip's sensor have
//! threads of their own and only leave a word for this one.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::appbar::Rect;
use kaleo_core::island::{EDGE_REST_MS, Input, IslandMode, Sensor, Wait, keep_time, kept_width};
use kaleo_core::win::in_the_way::{self, InTheWay};
use kaleo_core::win::sensor::PointerSensor;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
};

use crate::ipc::{IslandChoice, IslandTurn, IslandWay};

#[derive(Default)]
struct State {
    app: Option<AppHandle>,
    mode: IslandMode,
    /// The page has something lasting that is live.
    waits: bool,
    /// A window is under the compact Island; `None` while nothing watches.
    covered: Option<bool>,
    watch: Option<InTheWay>,
    /// How wide the compact Island is taken to be, in DIP
    /// (`kaleo_core::island::kept_width`).
    width: Option<f64>,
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
/// The strip at the top edge: its sensor, made the first time it is needed
/// and kept, and where it is wanted now (`None`: nowhere). Held only to
/// read or to give the sensor a word, never across a wait: its own thread
/// takes it too, to let go at the pointer's first touch.
static EDGE: Mutex<Edge> = Mutex::new(Edge {
    sensor: None,
    wanted: None,
});
/// The pointer is on the strip, or was when it was last looked for.
static ON_EDGE: AtomicBool = AtomicBool::new(false);
/// The choice, for those not on the main thread.
static MODE: Mutex<IslandMode> = Mutex::new(IslandMode::Automatic);

struct Edge {
    sensor: Option<PointerSensor>,
    wanted: Option<Rect>,
}

fn edge<T>(work: impl FnOnce(&mut Edge) -> T) -> T {
    work(&mut EDGE.lock().unwrap_or_else(PoisonError::into_inner))
}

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
        *MODE.lock().unwrap_or_else(PoisonError::into_inner) = mode;
        crate::island::calendar_needed();
    }
    settle();
}

/// The choice as it is now. From any thread.
pub fn mode() -> IslandMode {
    *MODE.lock().unwrap_or_else(PoisonError::into_inner)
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
    let now = crate::island::width();
    with(|state| state.width = kept_width(state.width, now, state.covered == Some(true)));
    let under = under();
    with(|state| {
        if let (Some(watch), Some(under)) = (&state.watch, under) {
            watch.set_glass(under);
        }
    });
    settle();
}

/// Where a window is under the Island, in physical pixels; none before the
/// dock is placed.
fn under() -> Option<Rect> {
    let width = with(|state| state.width).flatten();
    crate::island::beside().map(|beside| beside.under(width))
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
    let under = under();
    let wanted = with(|state| state.mode == IslandMode::Automatic && state.waits) == Some(true);
    let watching = with(|state| state.watch.is_some()) == Some(true);
    match (wanted, watching, under) {
        (true, false, Some(under)) => {
            // One look now: the page must not show the Island over a
            // window and then take it away.
            let covered = in_the_way::over_now(under);
            let handle = app.clone();
            let watch = InTheWay::start_at_rest(under, covered, move |over| {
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

/// The strip is there only while the Island is away with something live,
/// and never with the dock on the top edge.
fn strip() {
    let wanted = with(|state| state.watch.is_some() && state.covered == Some(true)) == Some(true);
    let place = crate::island::edge_strip().filter(|_| wanted);
    let behind = crate::island::window();
    let made = edge(|edge| edge.sensor.is_some());
    if place.is_some() && !made {
        match PointerSensor::start(on_edge) {
            Ok(sensor) => edge(|edge| edge.sensor = Some(sensor)),
            Err(err) => warn!(%err, "island: no strip at the top edge; F6 still brings it"),
        }
    }
    let news = edge(|edge| {
        let news = edge.wanted != place;
        edge.wanted = place;
        news
    });
    if !news {
        return;
    }
    ON_EDGE.store(false, Ordering::SeqCst);
    EDGE_BROUGHT.store(false, Ordering::SeqCst);
    with(|state| state.by.edge = false);
    edge(|edge| {
        let Some(sensor) = edge.sensor.as_mut() else {
            return;
        };
        match place {
            Some(strip) => {
                sensor.place(strip, behind);
                sensor.cover(&[strip]);
            }
            None => sensor.cover(&[]),
        }
    });
}

/// Whether the strip takes the pointer (`true`) or lets everything
/// through. From any thread.
fn take_pointer(take: bool) {
    edge(|edge| {
        let Some(strip) = edge.wanted else {
            return;
        };
        if let Some(sensor) = edge.sensor.as_mut() {
            sensor.cover(if take {
                std::slice::from_ref(&strip)
            } else {
                &[]
            });
        }
    });
}

/// Whether a mouse button is down now, or went down since this was last
/// asked.
fn pressed() -> bool {
    let mut pressed = false;
    // Every button is asked, never only up to the first that was pressed:
    // each one's "since it was last asked" starts anew with the asking.
    for button in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2] {
        // SAFETY: a plain read of one key's state.
        let state = unsafe { GetAsyncKeyState(i32::from(button.0)) };
        pressed |= state != 0;
    }
    pressed
}

/// What the pointer does on the strip. On the sensor's own thread: it
/// waits for nothing.
fn on_edge(input: Input) {
    match input {
        Input::Move { touch: false, .. } => {
            if ON_EDGE.swap(true, Ordering::SeqCst) {
                return;
            }
            // Brought by this edge already: the strip stays, to tell when
            // the pointer leaves.
            if EDGE_BROUGHT.load(Ordering::SeqCst) {
                return;
            }
            // The first touch: from here on a press goes to the window
            // under the strip, and one wait begins.
            take_pointer(false);
            let _ = pressed();
            std::thread::spawn(rest);
        }
        // While it lets go, the strip itself reads as left; only a strip
        // that takes the pointer again says the pointer has gone.
        Input::Leave if EDGE_BROUGHT.swap(false, Ordering::SeqCst) => {
            ON_EDGE.store(false, Ordering::SeqCst);
            on_main(|| by_edge(false));
        }
        // A finger does not rest; a press there is no call.
        _ => {}
    }
}

/// The Island is on screen because the pointer rested on the strip.
static EDGE_BROUGHT: AtomicBool = AtomicBool::new(false);

/// The longest wait between two looks after a press ([`rest`]).
const AFTER_PRESS: Duration = Duration::from_secs(1);
/// How long after the strip is back it is made sure that it has the pointer.
const TAKEN_BACK: Duration = Duration::from_millis(60);

/// One wait after the pointer touched the strip, and one look at its end:
/// still there and nothing pressed, the Island comes; gone, the strip is
/// back.
///
/// A button pressed meanwhile was meant for the window under the strip. The
/// Island does not come then for as long as the pointer stays, and the strip
/// stays out of the way for the next press. Windows says nothing of a
/// pointer that is over another program's window, so whether it has gone is
/// looked at again after 0.5 s and then once a second: only while the
/// pointer stands in those 200 by 2 px where it has pressed.
///
/// On a thread of its own, which ends with the look that settles it.
fn rest() {
    let mut wait = Duration::from_millis(EDGE_REST_MS);
    let mut spent = false;
    loop {
        std::thread::sleep(wait);
        let Some(strip) = edge(|edge| edge.wanted) else {
            // The strip is no longer wanted at all.
            ON_EDGE.store(false, Ordering::SeqCst);
            return;
        };
        let there = || {
            let (x, y) = kaleo_core::win::popup::pointer();
            strip.contains(x, y)
        };
        spent |= pressed();
        if !there() {
            ON_EDGE.store(false, Ordering::SeqCst);
            take_pointer(true);
            return;
        }
        if spent {
            wait = (wait * 2).min(AFTER_PRESS);
            continue;
        }
        // It rested: the Island comes, and the strip takes the pointer
        // again so that its leaving is told.
        EDGE_BROUGHT.store(true, Ordering::SeqCst);
        on_main(|| by_edge(true));
        take_pointer(true);
        // It may have left before the strip was back, and then nothing
        // tells: one look, or the Island would stay for good.
        std::thread::sleep(TAKEN_BACK);
        if !there() && EDGE_BROUGHT.swap(false, Ordering::SeqCst) {
            ON_EDGE.store(false, Ordering::SeqCst);
            on_main(|| by_edge(false));
        }
        return;
    }
}

/// To the one thread that keeps the time for the page
/// (`kaleo_core::island::keep_time`), made at the page's first ask and
/// kept.
static KEEPER: OnceLock<Sender<Wait>> = OnceLock::new();

/// The page asks to be told when `at_ms` (ms since 1970) has come, in
/// place of any moment before; `None`: none any more. Nothing runs while
/// nothing is asked for. From any thread.
pub fn wake_at(at_ms: Option<f64>) {
    let keeper = KEEPER.get_or_init(|| {
        let (say, heard) = mpsc::channel();
        let made = std::thread::Builder::new()
            .name("island-time".into())
            .spawn(move || keep_time(&heard, now_ms, tell_moment));
        if let Err(err) = made {
            warn!(%err, "island: nothing keeps the time for the page; its own timers may be a minute late");
        }
        say
    });
    let _ = keeper.send(Wait::For(at_ms));
}

/// The PC woke or its clock was set: the moment the page waits for may
/// have come meanwhile, and a wait does not count the time asleep. Nothing
/// where no moment is waited for. From any thread.
pub fn look_again() {
    if let Some(keeper) = KEEPER.get() {
        let _ = keeper.send(Wait::Look);
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}

fn tell_moment() {
    let app = APP.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some(app) = app
        && let Err(err) = IslandTurn.emit_to(&app, crate::island::LABEL)
    {
        warn!(%err, "island: the page was not told its moment has come");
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
