//! A file dragged over the dock (round 2E; the rule is
//! `kaleo_core::drag_hold`): rested for about 600 ms on a running app's
//! icon, the app's window comes forward so the file can be dropped in it.
//! With several windows the previews open, and a rest on one picks it.
//!
//! The dock's window hears the drag through a drop target of Kaleo's own
//! (`kaleo_core::win::drop_target`, `take_drops`): the one the web view
//! library registers refuses every file on the dock (run 51684211434), so
//! Tauri's `DragDropEvent` never came. That event is still taken where it
//! does come (`dragged`). Where the icons are is the page's to know, so the
//! page is told where the file is and answers with the app under it, once
//! per change. Over the previews
//! the pointer hook they already have says where the file is. Nothing here
//! runs while no file is dragged over the dock: no timer, no thread.
//!
//! A drop on an icon does nothing yet, and the File shelf's tile keeps its
//! drop (`app.rs` hands every drop to the shelf as before).

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::drag_hold::{Hold, OnApp, Place, Target, Wait, on_app};
use kaleo_core::win::drop_target::{Drag, Taken};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{debug, info, warn};

use crate::ipc::{APPS, DockDragOver, PxRect};

struct State {
    hold: Hold,
    /// A file is being dragged and has been over the dock: until the drop,
    /// or until the mouse button is let go elsewhere.
    dragging: bool,
    /// The drag is over the dock's window now. The dock is told of it as it
    /// is of the pointer, once on the way in and once on the way out.
    over_dock: bool,
    /// Where the page was last told the file is, so a file held still
    /// tells it nothing.
    told: Option<(i32, i32)>,
    /// The icon the file is on: its app and its slot in the dock window.
    icon: Option<(String, PxRect)>,
    /// The app whose previews this drag opened.
    opened: Option<String>,
    /// What the times are counted from.
    start: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    hold: Hold::new(),
    dragging: false,
    over_dock: false,
    told: None,
    icon: None,
    opened: None,
    start: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn now(&mut self) -> u64 {
        let start = *self.start.get_or_insert_with(Instant::now);
        u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The file is over `target` now. Starts the wait for a new one.
    fn over(&mut self, target: Option<Target>) {
        let now = self.now();
        if let Some(wait) = self.hold.over(target, now) {
            wait_for(wait);
        }
    }
}

/// What Tauri says of a drag over the dock's window.
pub fn dragged(app: &AppHandle, drag: &tauri::DragDropEvent) {
    match drag {
        tauri::DragDropEvent::Enter { position, .. } | tauri::DragDropEvent::Over { position } => {
            over_dock(app, position.x, position.y);
        }
        tauri::DragDropEvent::Drop { .. } => left_dock(app, true),
        tauri::DragDropEvent::Leave => left_dock(app, false),
        _ => {}
    }
}

thread_local! {
    /// The windows that take a file drag for Kaleo, by the label of the
    /// surface they belong to: the dock's and the widgets'. Main thread.
    ///
    /// What is still in it when the program ends is left alone. Letting it
    /// go takes the targets off the windows, and as the thread's own
    /// variables are cleared Windows has already put its drag-and-drop
    /// away: every Quit ended in an access violation inside
    /// `RevokeDragDrop` (KD-322, run 51752052594). The end of the program
    /// ends the registrations with it.
    static TAKEN: ManuallyDrop<RefCell<Vec<(&'static str, Taken)>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// Does `work` with the surface `label`'s windows, if they take drags.
fn with_taken(label: &str, work: impl FnOnce(&Taken)) {
    TAKEN.with(|kept| {
        if let Some((_, taken)) = kept.borrow().iter().find(|(have, _)| *have == label) {
            work(taken);
        }
    });
}

/// Keeps `taken` for the surface `label`, in place of any it had.
fn keep(label: &'static str, taken: Taken) {
    TAKEN.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(have, _)| *have != label);
        kept.push((label, taken));
    });
}

/// A drag is over a web view's own windows, which belong to the browser
/// process Kaleo started for it. The web view names that process itself,
/// so no other program's window is ever taken for it.
fn name_web_view(window: &tauri::WebviewWindow, label: &'static str) {
    let asked = window.with_webview(move |webview| {
        let mut process = 0u32;
        // SAFETY: COM calls on the live controller, on the UI thread where
        // `with_webview` runs this closure; the out-value is ours.
        let named = unsafe { webview.controller().CoreWebView2() }
            .and_then(|core| unsafe { core.BrowserProcessId(&raw mut process) });
        match named {
            Ok(()) if process != 0 => with_taken(label, |taken| taken.web_view_is(process)),
            Ok(()) => warn!(label, "drag hold: the web view named no browser process"),
            Err(err) => {
                warn!(%err, label, "drag hold: the web view did not name its browser process");
            }
        }
    });
    if let Err(err) = asked {
        warn!(%err, label, "drag hold: the web view could not be asked for its browser process");
    }
}

/// The dock's own windows take a file drag for Kaleo from now on: what a
/// drag does over them is told here, and a drop goes on to the File shelf
/// as Tauri's did (`app.rs`). `dock` is the dock's window and `top` its
/// handle. Main thread.
///
/// Windows calls the target from inside the message loop, where the dock
/// may be in the middle of something of its own. So nothing is done in
/// that call: each step is queued for the main thread, in order, the way
/// Tauri queued its own drag events.
pub fn take_drops(
    app: &AppHandle,
    dock: &tauri::WebviewWindow,
    top: windows::Win32::Foundation::HWND,
) {
    let app = app.clone();
    let taken = Taken::new(top, move |drag| {
        let handle = app.clone();
        if let Err(err) = app.run_on_main_thread(move || told(&handle, drag)) {
            warn!(%err, "drag hold: a step of the drag was not passed on");
        }
    });
    keep(crate::dock::LABEL, taken);
    name_web_view(dock, crate::dock::LABEL);
}

/// The widgets' window takes a file drag for Kaleo too (KD-298): it had
/// the fault the dock had, so Pinned files and the File shelf on the
/// desktop never got a dropped file on Windows. Only the drop matters
/// here: it goes on to both, and the widget under it takes it, as Tauri's
/// drop did (`app.rs`). `top` is the window's handle. Main thread, as the
/// window is made; [`let_go_widgets`] before it is destroyed.
pub fn take_widget_drops(
    app: &AppHandle,
    widgets: &tauri::WebviewWindow,
    top: windows::Win32::Foundation::HWND,
) {
    let app = app.clone();
    let taken = Taken::new(top, move |drag| {
        let handle = app.clone();
        if let Err(err) = app.run_on_main_thread(move || told_widgets(&handle, drag)) {
            warn!(%err, "drag hold: a step of the drag over the widgets was not passed on");
        }
    });
    keep(crate::widgets::LABEL, taken);
    name_web_view(widgets, crate::widgets::LABEL);
}

/// The widgets' window is about to go: Kaleo's targets come off its
/// windows while they are still there. Main thread.
pub fn let_go_widgets() {
    TAKEN.with(|kept| {
        kept.borrow_mut()
            .retain(|(have, _)| *have != crate::widgets::LABEL);
    });
}

/// The widgets' windows can have changed (their page has loaded or has
/// drawn): Kaleo's drop target goes on them again. Main thread.
pub fn widgets_look_again() {
    with_taken(crate::widgets::LABEL, Taken::look_again);
}

/// The widgets' page is loading anew: the new page says where it takes a
/// file. Main thread.
pub fn widgets_page_started() {
    with_taken(crate::widgets::LABEL, |taken| taken.places_are(Vec::new()));
}

/// One step of a drag over the widgets' windows, on the main thread.
fn told_widgets(app: &AppHandle, drag: Drag) {
    match drag {
        Drag::Enter { .. } => {
            if let Err(err) = crate::ipc::DropPlacesAsked.emit_to(app, crate::widgets::LABEL) {
                warn!(%err, "drag hold: the widgets' page was not asked where it takes a file");
            }
        }
        Drag::Over { .. } | Drag::Leave => {}
        Drag::Drop { paths, x, y } => {
            let (x, y) = (f64::from(x), f64::from(y));
            // Pinned files takes them, or the File shelf: the one under
            // the drop.
            crate::local::files::dropped(app, &paths, x, y);
            crate::shelf::dropped(app, crate::widgets::LABEL, &paths, x, y);
        }
    }
}

/// One step of a drag over the dock's windows, on the main thread.
fn told(app: &AppHandle, drag: Drag) {
    match drag {
        Drag::Enter { x, y, .. } => {
            // The page says where a dropped file is taken, in case that
            // has moved since it last said.
            if let Err(err) = crate::ipc::DropPlacesAsked.emit_to(app, crate::dock::LABEL) {
                warn!(%err, "drag hold: the dock's page was not asked where it takes a file");
            }
            over_dock(app, f64::from(x), f64::from(y));
        }
        Drag::Over { x, y } => over_dock(app, f64::from(x), f64::from(y)),
        Drag::Leave => left_dock(app, false),
        Drag::Drop { paths, x, y } => {
            left_dock(app, true);
            crate::shelf::dropped(app, crate::dock::LABEL, &paths, f64::from(x), f64::from(y));
        }
    }
}

/// A window's page says where a dropped file is taken on it (physical
/// pixels): the File shelf's tile in the dock, and on the desktop the
/// File shelf and Pinned files. A dragged file is told "copy" there and
/// "no drop" everywhere else on that window (KD-300). Any thread; a
/// window whose drags Kaleo does not take is not heard.
pub fn places(window: &tauri::WebviewWindow, places: Vec<PxRect>) {
    let label = match window.label() {
        crate::dock::LABEL => crate::dock::LABEL,
        crate::widgets::LABEL => crate::widgets::LABEL,
        _ => return,
    };
    let places: Vec<Place> = places
        .into_iter()
        .map(|rect| Place {
            left: rect.x,
            top: rect.y,
            right: rect.x.saturating_add(rect.width),
            bottom: rect.y.saturating_add(rect.height),
        })
        .collect();
    let told = window
        .app_handle()
        .run_on_main_thread(move || with_taken(label, |taken| taken.places_are(places)));
    if let Err(err) = told {
        warn!(%err, label, "drag hold: where the window takes a file was not passed on");
    }
}

/// The dock's page is loading anew: what the old page said about where a
/// file is taken no longer holds, and the new one says so itself. Main
/// thread.
pub fn page_started() {
    with_taken(crate::dock::LABEL, |taken| taken.places_are(Vec::new()));
}

/// The dock's windows can have changed (its page has loaded, the dock has
/// drawn): Kaleo's drop target goes on them again. Main thread; nothing
/// happens before `take_drops`.
pub fn look_again() {
    with_taken(crate::dock::LABEL, Taken::look_again);
}

/// A file is dragged over the dock's window, at this place on its page
/// (physical pixels). The page is told, unless the file hasn't moved.
fn over_dock(app: &AppHandle, x: f64, y: f64) {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a place on a window, in pixels"
    )]
    let at = (x.round() as i32, y.round() as i32);
    let (arrived, moved) = {
        let mut state = state();
        if !state.dragging {
            debug!("drag hold: a file is over the dock");
        }
        state.dragging = true;
        let visit = state.hold.arrived();
        let arrived = !std::mem::replace(&mut state.over_dock, true);
        let moved = state.told != Some(at);
        state.told = Some(at);
        (arrived, moved.then_some(visit))
    };
    if arrived {
        // The page hears no pointer while another program drags, and only
        // the pointer brought a hidden dock out. So the dock is told the
        // file is here as it is told of the pointer: a dock that hides
        // comes out after the same short rest at its edge, and stays while
        // the file is over it (KD-285).
        crate::dock::pointer(app, true);
    }
    if let Some(visit) = moved {
        tell(app, Some((x, y, visit)));
    }
}

/// The drag left the dock's window, or was dropped on it (`dropped`). The
/// wait is over either way; previews this drag opened close soon unless
/// the file is on its way to them.
fn left_dock(app: &AppHandle, dropped: bool) {
    let (was_over, opened) = {
        let mut state = state();
        if !state.dragging {
            return;
        }
        let was_over = std::mem::replace(&mut state.over_dock, false);
        debug!(dropped, "drag hold: the file left the dock");
        state.told = None;
        state.icon = None;
        let now = state.now();
        state.hold.left(now);
        let opened = if dropped {
            state.dragging = false;
            state.opened.take()
        } else {
            state.opened.clone()
        };
        (was_over, opened)
    };
    if was_over {
        // As the pointer leaving: a dock that hides goes again once the
        // pointer is off it and nothing holds it. Not under the state's
        // lock: the dock's rule runs here at once, and the mouse hook asks
        // for the state on this same thread (KD-477).
        crate::dock::pointer(app, false);
    }
    tell(app, None);
    if opened.is_some() {
        crate::preview::hide_soon();
    }
}

fn tell(app: &AppHandle, at: Option<(f64, f64, u32)>) {
    let told = DockDragOver(at.map(|(x, y, visit)| crate::ipc::DragPlace { x, y, visit }));
    if let Err(err) = told.emit_to(app, crate::dock::LABEL) {
        warn!(%err, "drag hold: the dock's page was not told where the file is");
    }
}

/// The dock's page says which app's icon the file is on (`None`: on none),
/// where that icon is in the dock window, and which visit of the file to
/// the dock it speaks of.
pub fn on_icon(icon: Option<(String, PxRect)>, visit: u32) {
    let (close, keep) = {
        let mut state = state();
        // The page answers a moment after it is told where the file is.
        // An answer that comes once the file has left the dock is about
        // a place the file is no longer at: not heard (KD-302). Nor is
        // one about an earlier visit, which can come when the file has
        // left and is back within milliseconds (KD-313).
        if !state.dragging || !state.hold.hears(visit) {
            return;
        }
        let key = icon.as_ref().map(|(key, _)| key.clone());
        state.icon.clone_from(&icon);
        let now = state.now();
        if let Some(wait) = state.hold.on_icon(key.clone(), visit, now) {
            wait_for(wait);
        }
        // Previews this drag opened follow the file as they follow the
        // pointer: back on their app they stay, off it they close soon.
        match (&state.opened, &key) {
            (Some(opened), Some(key)) if opened == key => (false, icon),
            (Some(_), _) => (true, None),
            (None, _) => (false, None),
        }
    };
    if let Some((key, anchor)) = keep {
        crate::preview::show(key, anchor);
    } else if close {
        crate::preview::hide_soon();
    }
}

/// A file is being dragged and its drag has been over the dock. The
/// previews ask before they look where the pointer is. A mouse button let
/// go ends it: the drop, or the drag's end, happened somewhere else.
pub fn dragging() -> bool {
    let mut state = state();
    if state.dragging && !kaleo_core::win::shelf::drag_button_held() {
        debug!("drag hold: the drag ended elsewhere");
        state.dragging = false;
        state.opened = None;
        let now = state.now();
        state.hold.left(now);
    }
    state.dragging
}

/// The file is over the previews' card: on this window's tile, or on none.
pub fn on_tile(tile: Option<String>) {
    let mut state = state();
    // Over the dock the page says what the file is on.
    if state.dragging && state.icon.is_none() {
        state.over(tile.map(Target::Tile));
    }
}

fn wait_for(wait: Wait) {
    let spawned = std::thread::Builder::new()
        .name("drag-hold".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_millis(wait.ms));
            due(wait.turn);
        });
    if let Err(err) = spawned {
        warn!(%err, "drag hold: no thread to wait on, so a rest brings nothing forward");
    }
}

/// The wait is up: the file rested there all that time.
fn due(turn: u64) {
    let (target, anchor) = {
        let mut state = state();
        let now = state.now();
        let Some(target) = state.hold.due(turn, now) else {
            return;
        };
        let anchor = state.icon.as_ref().map(|(_, anchor)| *anchor);
        (target, anchor)
    };
    match target {
        Target::App(key) => {
            let windows: Vec<String> = APPS
                .lock()
                .ok()
                .and_then(|apps| {
                    let app = apps.iter().find(|app| app.key == key)?;
                    Some(app.windows.iter().map(|window| window.id.clone()).collect())
                })
                .unwrap_or_default();
            match (on_app(windows.len()), windows.first(), anchor) {
                (OnApp::Front, Some(window), _) => {
                    // The window itself, never a click on the icon: a click
                    // would minimise one that is in front already.
                    info!("drag hold: a rest on an icon brings its window forward");
                    crate::apps::focus_window(window);
                }
                (OnApp::Previews, _, Some(anchor)) => {
                    info!(
                        windows = windows.len(),
                        "drag hold: a rest on an icon opens its previews"
                    );
                    state().opened = Some(key.clone());
                    crate::preview::show(key, anchor);
                }
                _ => debug!("drag hold: a rest on an app that isn't running does nothing"),
            }
        }
        Target::Tile(window) => {
            info!("drag hold: a rest on a preview brings that window forward");
            state().opened = None;
            crate::preview::focus(&window);
        }
    }
}
