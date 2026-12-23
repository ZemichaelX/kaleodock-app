//! Notifications at run time (docs/notifications.md): Kaleo's own, with
//! their toast, and the bell's list, which reads Windows' notifications
//! when it opens and only with the user's notification access on. The
//! rules are `kaleo_core::notifications`; this file holds the one store,
//! asks Windows through the listener the app gives it, and tells the
//! pages what changed.
//!
//! The toast has a window of its own at the dock's end (`window`, below):
//! warm and hidden until a toast is drawn. It is larger than the toast
//! (the shadow needs room), so, like the Island's, it never takes the
//! pointer: a sensor cut to the toast's own box does, and the page is told
//! what the pointer did there (docs/island-hover.md). It never takes the
//! keyboard either, unless the user sends it there.
//!
//! An alarm that rings (the Alarm widgets' core says which) shows as a
//! toast with Snooze and Stop, through Do Not Disturb and quiet hours,
//! until the ring ends (docs/decisions.md, "Alarms").
//!
//! The Notifications widget (Figma 332:37556) shows the same notifications
//! on the desktop. It is not a live mirror: Windows is read when a face
//! comes into sight and after Clear all, never on a timer and never as
//! notifications arrive (`widget`). What that read found is held in
//! memory until the next one; Kaleo's own are added as they are now.
//!
//! Nothing here is written to disk, logged in words, or sent anywhere: a
//! notification's text stays in memory, and the log only counts.

#![allow(
    dead_code,
    reason = "called by the notification commands, which the lead adds (docs/notifications.md)"
)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::island::{Input, Sensor};
use kaleo_core::notifications::{
    Access, Action, Bell, ItemKey, ListReadEnd, ListView, Listener, Note, OpenList, Ringing,
    SNOOZE, Source, Store, Toast, WidgetView, WindowsNote,
};
use kaleo_core::win::apps::shell;
use tauri::AppHandle;
use tracing::{info, warn};

/// What a page is told after a change.
#[derive(Debug, Clone)]
pub enum Told {
    /// The toast to show, or none.
    Toast(Option<Note>),
    /// The bell's state.
    Bell(Bell),
    /// A toast's button was pressed: `action` of note `id`, from `source`.
    Action {
        source: Source,
        id: u64,
        action: String,
    },
    /// An alarm's toast was answered: `widget`'s alarm stops, or (`snooze`)
    /// rings again later. The Alarm widgets' core does it and then says
    /// which alarms still ring.
    Alarm { widget: u32, snooze: bool },
    /// The missed alarms' toast was dismissed: the Alarm widgets' core
    /// forgets them.
    MissedSeen,
    /// What the pointer did on the toast, in physical pixels from its
    /// window's top left.
    Input(Input),
    /// What the Notifications widget shows may have changed: one of
    /// Kaleo's own came or went, Do Not Disturb switched, or a face read
    /// Windows and found something else. A page that shows the widget
    /// asks for its view again, without a new read of Windows.
    Widget,
}

struct Run {
    app: AppHandle,
    tell: fn(&AppHandle, Told),
    listener: Option<Box<dyn Listener>>,
}

static STORE: Mutex<Store> = Mutex::new(Store::new());
static RUN: OnceLock<Run> = OnceLock::new();

/// What Windows held when the Notifications widget last read it, and
/// whether the user's access was on then. In memory only, and replaced
/// whole by each read.
static HELD: Mutex<(Access, Vec<WindowsNote>)> = Mutex::new((Access::Denied, Vec::new()));

fn held() -> MutexGuard<'static, (Access, Vec<WindowsNote>)> {
    HELD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether a Notifications widget is out (`widget_wanted`). While none
/// is, the bell's list copies nothing of Windows' for the widget.
static WIDGET_OUT: AtomicBool = AtomicBool::new(false);

/// What Windows held when the bell's list was opened, and whether the
/// user's access was on then: kept only while the list is open, in memory.
static OPEN: Mutex<OpenList> = Mutex::new(OpenList::new());

/// How many answers the bell's list has given (`Listed::made`).
static MADE: AtomicU32 = AtomicU32::new(0);

fn open_list() -> MutexGuard<'static, OpenList> {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The store, even after a panic elsewhere left the lock poisoned: the
/// notifications are still good.
fn store() -> MutexGuard<'static, Store> {
    STORE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Starts notifications: `tell` is how the pages hear of a change,
/// `listener` reads Windows' notifications (none: only Kaleo's own show),
/// and `sensor` takes the pointer on the toast (none: the toast shows but
/// can't be pressed). Called once at start-up, on the app's own thread.
pub fn start(
    app: &AppHandle,
    tell: fn(&AppHandle, Told),
    listener: Option<Box<dyn Listener>>,
    sensor: Option<Box<dyn Sensor>>,
) {
    window::start(app, sensor);
    let run = Run {
        app: app.clone(),
        tell,
        listener,
    };
    if RUN.set(run).is_err() {
        warn!("notifications: started twice, the first start stands");
    }
}

fn told(what: Told) {
    if let Some(run) = RUN.get() {
        (run.tell)(&run.app, what);
    }
}

/// Tells the pages what `toast` asks for, and the bell's state after it.
fn apply(toast: Toast, bell: Bell) {
    match toast {
        Toast::Show(note) => told(Told::Toast(Some(note))),
        Toast::Hide => told(Told::Toast(None)),
        Toast::Keep => {}
    }
    told(Told::Bell(bell));
    told(Told::Widget);
}

/// Posts one of Kaleo's own notifications: listed at once, and shown as
/// a toast unless it is quiet.
pub fn post(source: Source, title: &str, body: &str, actions: Vec<Action>) {
    let (toast, bell) = {
        let mut store = store();
        let toast = store.post(source, title, body, actions, now_ms());
        (toast, store.bell())
    };
    info!(?source, "notifications: posted one of Kaleo's own");
    apply(toast, bell);
}

/// The bell's list as it was at one moment. `made` counts the answers in
/// the order they were made, so a page keeps the newest whichever order
/// they reach it in.
pub struct Listed {
    pub made: u32,
    pub view: ListView,
}

/// The bell's list. With `read`, Windows is asked now, and only with the
/// user's access on: the list was opened, or the user closed a group or
/// pressed Clear all in it. Without, Windows is left alone: the list is
/// what that read found, with Kaleo's own as they are now, so one of
/// Kaleo's that arrives while the list is open shows without a new read.
///
/// Until Windows has answered the first read, a call without `read` gives
/// Kaleo's own and says nothing about access (`access` is `None`): it is
/// never "off" for want of an answer.
///
/// What Windows held is kept only while the list is open (`list_closed`
/// drops it), and a read that comes back after the list closed is dropped
/// whole. Never called on a timer. Call it off the UI thread: Windows can
/// take a moment.
pub fn list(read: bool) -> Listed {
    let started = std::time::Instant::now();
    if read {
        let began = open_list().begin();
        let listener = RUN.get().and_then(|run| run.listener.as_deref());
        let access = listener.map_or(Access::Denied, Listener::access);
        let theirs = match (access, listener) {
            (Access::Allowed, Some(listener)) => listener.read(),
            _ => Vec::new(),
        };
        let widget_out = WIDGET_OUT.load(Ordering::SeqCst);
        let ended = open_list().finish(began, access, theirs, widget_out);
        match ended {
            ListReadEnd::Dropped => {
                info!("notifications: a read that came back after the list closed was dropped");
            }
            // A Notifications widget that is out shows the same read,
            // without one of its own. With none out, nothing is copied.
            ListReadEnd::Kept {
                for_widget: Some(theirs),
            } => {
                let changed = {
                    let mut held = held();
                    let changed = held.0 != access || held.1 != theirs;
                    *held = (access, theirs);
                    changed
                };
                if changed {
                    told(Told::Widget);
                }
            }
            ListReadEnd::Kept { for_widget: None } => {}
        }
    }
    let (listed, before, after) = {
        let open = open_list();
        let (access, theirs) = open.held();
        let mut store = store();
        let before = store.bell();
        // The list is in front of the user: nothing in it is unread.
        if open.is_open() {
            store.opened();
        }
        let view = store.list(access, theirs, now_ms());
        // Counted while both are held: the count is the order the views
        // were taken in.
        let made = MADE.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        (Listed { made, view }, before, store.bell())
    };
    // Counts only: nothing of a notification's words reaches the log.
    // `ms` is how long this answer took, Windows' read included: beside
    // "panels: shown" it says what the list's opening waited for.
    info!(
        access = ?listed.view.access,
        read,
        groups = listed.view.groups.len(),
        ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "notifications: the list was read"
    );
    // Only when this changed the bell: a page that asks again on the
    // bell's word would otherwise be told for ever.
    if before != after {
        told(Told::Bell(after));
    }
    listed
}

/// The bell's list was closed: what Windows held when it opened is
/// dropped, and a read still on its way will be.
pub fn list_closed() {
    open_list().close();
    info!("notifications: the list was closed");
}

/// A Notifications widget is out (on the desktop or in the dock), or the
/// last one went. With none out, what Windows held for the widget is
/// dropped, and the bell's list copies nothing for it. Called where the
/// widgets are published (`widgets::publish`), as the other widgets'
/// `wanted` are, once the Notifications widget's kind is in.
pub fn widget_wanted(out: bool) {
    let was = WIDGET_OUT.swap(out, Ordering::SeqCst);
    if !out {
        *held() = (Access::Denied, Vec::new());
    }
    if was != out {
        tracing::debug!(
            out,
            "notifications: whether a Notifications widget is out changed"
        );
    }
}

/// The bell's state now, for the tray's tile when its page loads.
pub fn bell() -> Bell {
    store().bell()
}

/// The Notifications widget's view. With `read`, Windows is asked now, and
/// only with the user's access on: a face came into sight (the desktop
/// was uncovered, the dock tile's flyout opened, Kaleo started) or Clear
/// all was pressed. Without, Windows is left alone: the view is what the
/// last read found, with Kaleo's own as they are now. Never called on a
/// timer. Call it off the UI thread: Windows can take a moment.
///
/// Clear all sends `dismiss` the keys of the view the user pressed it on,
/// so nothing that came since is cleared unseen.
pub fn widget(read: bool) -> WidgetView {
    if read {
        let listener = RUN.get().and_then(|run| run.listener.as_deref());
        let access = listener.map_or(Access::Denied, Listener::access);
        let theirs = match (access, listener) {
            (Access::Allowed, Some(listener)) => listener.read(),
            _ => Vec::new(),
        };
        let changed = {
            let mut held = held();
            let changed = held.0 != access || held.1 != theirs;
            *held = (access, theirs);
            changed
        };
        // Another face (the dock's tile beside the flyout's list) shows
        // the same without reading again.
        if changed {
            told(Told::Widget);
        }
    }
    let view = {
        let held = held();
        // Kaleo's own quiet hours will say when they end; a switch by the
        // user or by Windows has no end to name.
        store().widget(held.0, &held.1, None)
    };
    // Counts only: nothing of a notification's words reaches the log.
    info!(
        access = ?view.access,
        read,
        count = view.rows.len(),
        "notifications: the widget was read"
    );
    view
}

/// Dismisses notifications: Kaleo's own from the store, Windows' from
/// Windows' own list (as its close button there does).
pub fn dismiss(keys: &[ItemKey]) {
    let listener = RUN.get().and_then(|run| run.listener.as_deref());
    let mut shown = Toast::Keep;
    for key in keys {
        match *key {
            ItemKey::Kaleo(id) => {
                // The missed alarms' toast: all of them are dismissed, and
                // the Alarm widgets' core hears that they were seen.
                let missed = store().is_missed(id);
                let toast = if missed {
                    told(Told::MissedSeen);
                    store().missed(&[])
                } else {
                    store().dismiss(id)
                };
                if toast != Toast::Keep {
                    shown = toast;
                }
            }
            ItemKey::Windows(id) => {
                if let Some(listener) = listener {
                    listener.remove(id);
                }
                // The widget no longer shows it, before its next read,
                // nor does an open list.
                held().1.retain(|note| note.id != id);
                open_list().forget(id);
            }
        }
    }
    let bell = store().bell();
    apply(shown, bell);
}

/// Clear all: Kaleo's own and, with access, Windows' (as Windows' own
/// "Clear all" does).
pub fn clear_all() {
    if let Some(listener) = RUN.get().and_then(|run| run.listener.as_deref())
        && listener.access() == Access::Allowed
    {
        listener.clear();
    }
    held().1.clear();
    open_list().clear();
    let (toast, bell) = {
        let mut store = store();
        (store.clear(), store.bell())
    };
    apply(toast, bell);
}

/// The toast's time ran out or it was closed: the next one shows, if one
/// waits. The notification stays in the list.
pub fn toast_done() {
    let (toast, bell) = {
        let mut store = store();
        (store.toast_done(), store.bell())
    };
    apply(toast, bell);
}

/// The alarms that ring now changed (the first to ring at the front):
/// the Alarm widgets' core says so each time. The front one's toast shows.
pub fn alarms_ringing(alarms: &[Ringing]) {
    let (toast, bell) = {
        let mut store = store();
        (store.ringing(alarms), store.bell())
    };
    // How many, never which or what they are called.
    info!(ringing = alarms.len(), "notifications: alarms ringing");
    apply(toast, bell);
}

/// The alarms that rang out unanswered changed (during a full-screen
/// game, or while the PC slept or was off): the Alarm widgets' core says
/// so each time, with all of them. One toast shows for them, until it is
/// dismissed.
pub fn alarms_missed(alarms: &[Ringing]) {
    let (toast, bell) = {
        let mut store = store();
        (store.missed(alarms), store.bell())
    };
    info!(missed = alarms.len(), "notifications: alarms missed");
    apply(toast, bell);
}

/// The toast that shows now, for its page when it loads.
pub fn toast() -> Option<Note> {
    store().toast()
}

/// One of a toast's buttons: the sender hears which, and the toast's turn
/// ends. The notification is dismissed: it has been answered. An alarm's
/// toast is not dismissed: it goes when the alarm no longer rings.
pub fn act(id: u64, action: &str) {
    let alarm = store().alarm(id);
    if let Some(widget) = alarm {
        told(Told::Alarm {
            widget,
            snooze: action == SNOOZE,
        });
        return;
    }
    let source = store().note(id).map(|note| note.source);
    if let Some(source) = source {
        told(Told::Action {
            source,
            id,
            action: action.to_owned(),
        });
    }
    dismiss(&[ItemKey::Kaleo(id)]);
}

/// Do Not Disturb went on or off (Windows' own, or Kaleo's quiet): on,
/// new ones wait in the list without a toast.
pub fn set_quiet(quiet: bool) {
    let (toast, bell) = {
        let mut store = store();
        (store.set_quiet(quiet), store.bell())
    };
    apply(toast, bell);
}

/// Windows' page with the notification access switch. Kaleo never
/// changes the switch itself.
pub fn open_access() {
    open("ms-settings:privacy-notifications");
}

/// Windows' notification settings.
pub fn open_settings() {
    open("ms-settings:notifications");
}

/// Off the calling thread: the shell can take a moment.
fn open(page: &'static str) {
    std::thread::spawn(move || {
        if let Err(err) = shell::open(page, None, false) {
            warn!(%err, page, "notifications: Windows' page did not open");
        }
    });
}

#[allow(
    unused_imports,
    reason = "focus and keys: for the dock's shortcut, which the lead's shortcut.rs calls (docs/notifications.md)"
)]
pub use window::{
    LABEL as TOAST, area_changed, focus, fullscreen, hit, keys, leave, pointer_input,
};

/// The toast's window.
mod window {
    use std::cell::RefCell;
    use std::sync::{Mutex, PoisonError};

    use kaleo_core::appbar::Rect;
    use kaleo_core::island::{Input, Part, Sensor, Surface, on_screen};
    use kaleo_core::notifications::ToastKeys;
    use kaleo_core::win::popup;
    use tauri::webview::PageLoadEvent;
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
    use tracing::{info, warn};
    use windows::Win32::Foundation::HWND;

    use super::{Told, told};

    pub const LABEL: &str = "toast";

    /// The window, in DIP (src/notifications/notifications.css keeps the
    /// margin): the toast is 360 wide and as tall as its words, at the
    /// window's lower right, with 32 around it for its shadow.
    const WIDTH: f64 = 424.0;
    const HEIGHT: f64 = 320.0;
    /// Between the toast and the dock (docs/notifications.md).
    const GAP: f64 = 12.0;

    #[derive(Default)]
    struct State {
        app: Option<AppHandle>,
        hwnd: Option<HWND>,
        /// The screen, the dock's glass (physical pixels) and the scale.
        area: Option<(Rect, Rect, f64)>,
        /// The toast's box as the page last gave it (physical pixels from
        /// the window's top left), and whether it is still drawn (fading
        /// out) though the box is given up.
        parts: Vec<Part>,
        fading: bool,
        fullscreen: bool,
        shown: bool,
        /// The window on screen: left, top, width, height.
        frame: Option<(i32, i32, i32, i32)>,
        surface: Surface,
        sensor: Option<Box<dyn Sensor>>,
        /// Whether the user sent the keyboard here and it has not left.
        keys: Keys,
    }

    /// Where the keyboard is, as far as the toast knows.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    enum Keys {
        #[default]
        Elsewhere,
        /// On the toast: the user sent it here.
        Here,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
    }

    /// The window's top left on screen, for the sensor's thread.
    static ORIGIN: Mutex<(i32, i32)> = Mutex::new((0, 0));

    fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
        STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
    }

    /// Keeps the app's handle and the sensor; the window comes once the
    /// dock is placed.
    pub fn start(app: &AppHandle, sensor: Option<Box<dyn Sensor>>) {
        with(|state| {
            state.app = Some(app.clone());
            state.sensor = sensor;
        });
    }

    /// The work area is `area` now, the dock's glass at `glass`: the toast
    /// goes to the dock's end, and its window is made the first time.
    pub fn area_changed(area: Rect, glass: Rect, scale: f64) {
        let Some((app, made)) = with(|state| {
            state.area = Some((area, glass, scale));
            state.app.clone().map(|app| (app, state.hwnd.is_some()))
        })
        .flatten() else {
            return;
        };
        if made {
            place(&app);
        } else {
            let handle = app.clone();
            // Never inside another web view's making (see the Island's).
            crate::surfaces::on_main_when_free(&app, move || {
                if !with(|state| state.hwnd.is_some()).unwrap_or(true) {
                    create(&handle);
                }
            });
        }
    }

    #[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
    fn px(dip: f64, scale: f64) -> i32 {
        (dip * scale).round() as i32
    }

    /// Where the toast's box goes on screen, given its size: at the
    /// dock's end, 12 from it, and never off the screen. Under a dock
    /// across the top, over one across the bottom, beside one down a side.
    fn target(area: Rect, glass: Rect, scale: f64, width: i32, height: i32) -> (i32, i32) {
        let gap = px(GAP, scale);
        let across = glass.width() > glass.height();
        let (left, top) = if across {
            let on_top = glass.top < area.top + area.height() / 2;
            let top = if on_top {
                glass.bottom + gap
            } else {
                glass.top - gap - height
            };
            (glass.right - width, top)
        } else {
            let on_left = glass.left < area.left + area.width() / 2;
            let left = if on_left {
                glass.right + gap
            } else {
                glass.left - gap - width
            };
            (left, glass.bottom - height)
        };
        (
            left.clamp(area.left, (area.right - width).max(area.left)),
            top.clamp(area.top, (area.bottom - height).max(area.top)),
        )
    }

    /// Sizes the window and puts it where the toast's box (as the page
    /// last gave it) lands at the dock's end. Without a box it only sizes.
    fn place(app: &AppHandle) {
        let Some(Some((area, glass, scale))) = with(|state| state.area) else {
            return;
        };
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        let width = px(WIDTH, scale);
        let height = px(HEIGHT, scale);
        let size = PhysicalSize::new(
            u32::try_from(width).unwrap_or(0),
            u32::try_from(height).unwrap_or(0),
        );
        if let Err(err) = window.set_size(size) {
            warn!(%err, "toast: not sized");
        }
        // The toast's box within the window.
        let Some(Some(inner)) = with(|state| bounds(&state.parts)) else {
            return;
        };
        let (left, top) = target(area, glass, scale, inner.width(), inner.height());
        let (x, y) = (left - inner.left, top - inner.top);
        if with(|state| state.frame) == Some(Some((x, y, width, height))) {
            return;
        }
        if let Err(err) = window.set_position(PhysicalPosition::new(x, y)) {
            warn!(%err, "toast: not placed");
        }
        *ORIGIN.lock().unwrap_or_else(PoisonError::into_inner) = (x, y);
        with(|state| {
            state.frame = Some((x, y, width, height));
            let frame = Rect {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
            let behind = state.hwnd.map_or(0, |hwnd| hwnd.0 as isize);
            if let Some(sensor) = state.sensor.as_mut() {
                sensor.place(frame, behind);
            }
        });
    }

    /// The rectangle around `parts`, if any.
    fn bounds(parts: &[Part]) -> Option<Rect> {
        let first = parts.first()?;
        let mut all = Rect {
            left: first.x,
            top: first.y,
            right: first.x + first.width,
            bottom: first.y + first.height,
        };
        for part in parts {
            all.left = all.left.min(part.x);
            all.top = all.top.min(part.y);
            all.right = all.right.max(part.x + part.width);
            all.bottom = all.bottom.max(part.y + part.height);
        }
        Some(all)
    }

    /// Has the sensor cover the toast's box where the window is now.
    fn cover() {
        with(|state| {
            let Some((left, top, width, height)) = state.frame else {
                return;
            };
            let on = on_screen(&state.parts, left, top, width, height);
            let parts = state.surface.shape(on).to_vec();
            if let Some(sensor) = state.sensor.as_mut() {
                sensor.cover(&parts);
            }
        });
    }

    /// The page's word: the toast's box covers `parts` (physical pixels
    /// from the window's top left; none while no toast shows). `resting`
    /// with no parts: nothing is drawn any more, not even one fading out.
    pub fn hit(parts: Vec<Part>, resting: bool) {
        let Some(Some(app)) = with(|state| {
            state.fading = parts.is_empty() && !resting;
            state.parts = parts;
            state.app.clone()
        }) else {
            return;
        };
        place(&app);
        cover();
        refresh();
    }

    /// The sensor says what the pointer did on the toast (screen pixels).
    /// Called on the sensor's own thread: the page is told, in pixels from
    /// its window's top left.
    pub fn pointer_input(input: Input) {
        let (left, top) = *ORIGIN.lock().unwrap_or_else(PoisonError::into_inner);
        let within = |at: (i32, i32)| (at.0 - left, at.1 - top);
        told(Told::Input(match input {
            Input::Move { at, touch } => Input::Move {
                at: within(at),
                touch,
            },
            Input::Press { button, at, touch } => Input::Press {
                button,
                at: within(at),
                touch,
            },
            Input::Release { button, at, touch } => Input::Release {
                button,
                at: within(at),
                touch,
            },
            Input::Wheel {
                at,
                delta,
                horizontal,
            } => Input::Wheel {
                at: within(at),
                delta,
                horizontal,
            },
            Input::Leave => Input::Leave,
        }));
    }

    /// What the toast has to do with the keyboard now, for the dock's
    /// shortcut.
    pub fn keys() -> ToastKeys {
        with(|state| match (state.shown, state.keys) {
            (false, _) => ToastKeys::None,
            (true, Keys::Elsewhere) => ToastKeys::Shown,
            (true, Keys::Here) => ToastKeys::Held,
        })
        .unwrap_or(ToastKeys::None)
    }

    /// The user sends the keyboard to the toast (the dock's shortcut,
    /// while a toast shows): its window takes it, and the page puts it on
    /// the first button. Whether Windows agreed, and a toast was there to
    /// take it.
    pub fn focus() -> bool {
        let Some(Some(hwnd)) = with(|state| state.hwnd.filter(|_| state.shown)) else {
            return false;
        };
        let took = popup::take_foreground(hwnd);
        with(|state| state.keys = if took { Keys::Here } else { Keys::Elsewhere });
        info!(took, "toast: the keyboard was sent to it");
        took
    }

    /// Esc on the toast: the keyboard goes back to the app that had it.
    pub fn leave() {
        if with(|state| std::mem::take(&mut state.keys)) == Some(Keys::Here) {
            crate::apps::return_keyboard();
        }
    }

    /// The toast's window stopped being the active one: the keyboard is
    /// where the user put it (a click elsewhere, or the shortcut again).
    fn on_deactivate(_hwnd: HWND) {
        with(|state| state.keys = Keys::Elsewhere);
    }

    /// A full-screen app came to the front (`true`) or left it: the toast
    /// hides meanwhile, and shows when the dock is back if it still has
    /// something to show.
    pub fn fullscreen(open: bool) {
        with(|state| state.fullscreen = open);
        refresh();
    }

    /// The page began to load: at start, or again after a recycle. What it
    /// drew is gone.
    fn page_left() {
        with(|state| {
            state.parts.clear();
            state.fading = false;
            state.surface.reset();
            if let Some(sensor) = state.sensor.as_mut() {
                sensor.cover(&[]);
            }
        });
        refresh();
    }

    fn create(app: &AppHandle) {
        let builder =
            crate::surfaces::builder(app, LABEL, "index.html?view=toast", "Kaleo Dock toast")
                .on_page_load(|window, payload| {
                    if payload.event() == PageLoadEvent::Started {
                        let _ = window.app_handle().run_on_main_thread(page_left);
                    }
                });
        let (window, hwnd) = match crate::surfaces::build(builder) {
            Ok(built) => built,
            Err(err) => {
                warn!(%err, "toast: no window, so no toasts");
                return;
            }
        };
        // For good: the window never takes the pointer (the sensor does,
        // on the toast only).
        if let Err(err) = window.set_ignore_cursor_events(true) {
            warn!(%err, "toast: clicks may stop on the toast's window");
        }
        crate::memory::match_level(app, &window);
        if !popup::watch_deactivate(hwnd, on_deactivate) {
            warn!("toast: the shortcut may not go on to the dock while a toast has the keyboard");
        }
        with(|state| state.hwnd = Some(hwnd));
        place(app);
        info!("toast: window made, warm and hidden");
        refresh();
    }

    /// Shows the window while a toast is drawn and no full-screen app is
    /// in front; hides it otherwise.
    fn refresh() {
        let Some(Some((hwnd, show, changed))) = with(|state| {
            let hwnd = state.hwnd?;
            let show = (!state.parts.is_empty() || state.fading) && !state.fullscreen;
            let changed = show != state.shown;
            state.shown = show;
            Some((hwnd, show, changed))
        }) else {
            return;
        };
        if !changed {
            return;
        }
        if show {
            popup::show(hwnd);
            info!("toast: shown");
        } else {
            popup::hide(hwnd);
            info!("toast: hidden");
            // A toast that goes while it has the keyboard gives it back.
            leave();
        }
        with(|state| {
            let parts = state.surface.shown(show).to_vec();
            if let Some(sensor) = state.sensor.as_mut() {
                sensor.cover(&parts);
            }
        });
    }
}
