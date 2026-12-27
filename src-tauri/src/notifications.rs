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
    Access, Action, Bell, ItemKey, ListReadEnd, ListView, Listener, Note, OpenList, Part, Ringing,
    SNOOZE, Session, Source, Store, Toast, WidgetView, WindowsNote,
};
use kaleo_core::scenes::SceneId;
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
/// whether the user's access was on then: `None` until Windows has
/// answered once, never "off" for want of an answer. In memory only, and
/// replaced whole by each read.
static HELD: Mutex<(Option<Access>, Vec<WindowsNote>)> = Mutex::new((None, Vec::new()));

fn held() -> MutexGuard<'static, (Option<Access>, Vec<WindowsNote>)> {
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
        Toast::Show(note) => {
            // Its window is made for the first toast, unless an alarm
            // about to ring had it made ahead. The page asks for the toast
            // that shows when it loads, so this one is not lost.
            if let Some(run) = RUN.get() {
                window::want(&run.app, window::Why::Toast);
            }
            told(Told::Toast(Some(note)));
        }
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

/// Posts a question about what the user did this moment: as [`post`], but
/// its toast shows though it is quiet.
pub fn ask(source: Source, title: &str, body: &str, actions: Vec<Action>) {
    let (toast, bell) = {
        let mut store = store();
        let toast = store.ask(source, title, body, actions, now_ms());
        (toast, store.bell())
    };
    info!(?source, "notifications: posted a question of Kaleo's own");
    apply(toast, bell);
}

/// As [`ask`], about `scene`: the toast shows that Scene's icon. `more` is
/// a second question in the same toast, as in [`ask_both`].
pub fn ask_scene(
    scene: SceneId,
    title: &str,
    body: &str,
    actions: Vec<Action>,
    more: Option<Part>,
) {
    let (toast, bell) = {
        let mut store = store();
        let toast = store.ask_scene(scene, title, body, actions, more, now_ms());
        (toast, store.bell())
    };
    info!(?scene, second = ?more_source(&toast), "notifications: posted a question about a Scene");
    apply(toast, bell);
}

/// As [`ask`], with a second question in the same toast (`more`), under a
/// hairline: two things to ask at one moment are one toast, never two. A
/// press on one of the second part's buttons is told as that part's
/// source's, so its own answerer hears it as when it asks alone. Any
/// button closes the whole toast.
pub fn ask_both(source: Source, title: &str, body: &str, actions: Vec<Action>, more: Part) {
    let (toast, bell) = {
        let mut store = store();
        let toast = store.ask_both(source, title, body, actions, more, now_ms());
        (toast, store.bell())
    };
    info!(?source, second = ?more_source(&toast), "notifications: posted two questions of Kaleo's own as one");
    apply(toast, bell);
}

/// Whose the second part of a toast is, for the log.
fn more_source(toast: &Toast) -> Option<Source> {
    match toast {
        Toast::Show(note) => note.more.as_ref().map(|part| part.source),
        _ => None,
    }
}

/// A timer, a Focus round or a break ran out by itself: Kaleo's toast for
/// it, once for one end however many pages tell it. Through Do Not Disturb
/// it waits in the list without a toast. The log says what kind and for
/// how long, nothing a user typed.
pub fn session_ended(session: &Session) {
    let outcome = store().session_ended(session, now_ms());
    let Some(toast) = outcome else {
        info!(
            kind = ?session.kind,
            "notifications: a session's end was told again or too late; nothing posted"
        );
        return;
    };
    info!(
        kind = ?session.kind,
        minutes = session.minutes,
        "notifications: a session ran out; its toast is posted"
    );
    let bell = store().bell();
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
        #[cfg(feature = "bench")]
        let (access, theirs) =
            crate::bench::slow_notes().map_or((access, theirs), |notes| (Access::Allowed, notes));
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
                    let changed = held.0 != Some(access) || held.1 != theirs;
                    *held = (Some(access), theirs);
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
        *held() = (None, Vec::new());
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
/// was uncovered, the dock tile was pressed, Kaleo started) or Clear
/// all was pressed. Without, Windows is left alone: the view is what the
/// last read found, with Kaleo's own as they are now. Never called on a
/// timer. Call it off the UI thread: Windows can take a moment. `None`
/// while Windows has not answered yet: there is nothing true to show.
///
/// Clear all sends `dismiss` the keys of the view the user pressed it on,
/// so nothing that came since is cleared unseen.
pub fn widget(read: bool) -> Option<WidgetView> {
    if read {
        let listener = RUN.get().and_then(|run| run.listener.as_deref());
        let access = listener.map_or(Access::Denied, Listener::access);
        let theirs = match (access, listener) {
            (Access::Allowed, Some(listener)) => listener.read(),
            _ => Vec::new(),
        };
        let changed = {
            let mut held = held();
            let changed = held.0 != Some(access) || held.1 != theirs;
            *held = (Some(access), theirs);
            changed
        };
        // Another face (the dock's tile beside the desktop's list) shows
        // the same without reading again.
        if changed {
            told(Told::Widget);
        }
    }
    // Do not disturb that Kaleo ends by itself says when: set until a time,
    // or a moment's (a meeting, quiet hours). A switch by the user or by
    // Windows has no end to name.
    let until = crate::moments::quiet_until_ms();
    let view = {
        let held = held();
        store().widget(held.0?, &held.1, until)
    };
    // Counts only: nothing of a notification's words reaches the log.
    info!(
        access = ?view.access,
        read,
        count = view.rows.len(),
        "notifications: the widget was read"
    );
    Some(view)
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

/// An alarm is about to ring, so a toast is wanted at a time already
/// set: its window is made now, and that toast is never late. Any thread;
/// cheap to call again.
pub fn expect() {
    if let Some(run) = RUN.get() {
        window::want(&run.app, window::Why::Armed);
    }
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
    // A button of a toast's second part is its own asker's.
    let source = store().asked_by(id, action);
    if let Some(source) = source {
        told(Told::Action {
            source,
            id,
            action: action.to_owned(),
        });
    }
    dismiss(&[ItemKey::Kaleo(id)]);
}

/// Do not disturb has another end: the widget names it, and the Island
/// (KD-262).
pub fn quiet_end_changed() {
    told(Told::Widget);
    crate::island::quiet_end_changed();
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
    FROM, LABEL as TOAST, area_changed, desk_changed, focus, fullscreen, hit, keys, leave, look,
    look_drawn, pointer_input, text_size_changed,
};

/// The toast's window.
mod window {
    use std::cell::RefCell;
    use std::sync::{Mutex, PoisonError};

    use kaleo_core::appbar::Rect;
    use kaleo_core::island::{
        Due, HeldBack, Input, Part, Sensor, Surface, due, look_again_after_ms, on_screen,
    };
    use kaleo_core::notifications::ToastKeys;
    use kaleo_core::win::behind::BehindWatch;
    use kaleo_core::win::{monitor, popup};
    use tauri::webview::PageLoadEvent;
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
    use tauri_specta::Event;
    use tracing::{info, warn};
    use windows::Win32::Foundation::HWND;

    use super::{Told, told};
    use crate::ipc::{GlassLook, ToastLook};
    use crate::tone::OpensFrom;

    pub const LABEL: &str = "toast";
    /// Whose tone the toast has, whatever is behind it (KD-569).
    pub const FROM: OpensFrom = OpensFrom::Desk;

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
        /// Held back by the toast's own look at the screen (KD-211).
        held_back: HeldBack,
        shown: bool,
        /// The window on screen: left, top, width, height.
        frame: Option<(i32, i32, i32, i32)>,
        surface: Surface,
        sensor: Option<Box<dyn Sensor>>,
        /// Whether the user sent the keyboard here and it has not left.
        keys: Keys,
        /// A toast was asked for and has not shown yet: since when, and
        /// whether its window had to be made for it.
        asked: Option<(std::time::Instant, bool)>,
        /// The look the page was last told: the desk's tone, and how much
        /// guard fill its texts need over what is behind the toast on
        /// screen, which may be another program's window.
        look: LookTold,
        /// How many looks were told: a wait for an older one is over.
        told: u32,
        /// Tells when the window under the toast changes, while it shows.
        behind: Option<BehindWatch>,
    }

    /// The look the page was last told, and whether it has drawn it: the
    /// window shows once it has.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    enum LookTold {
        /// The page knows no look yet.
        #[default]
        Nothing,
        /// Told, not drawn yet.
        Waiting(GlassLook),
        Drawn(GlassLook),
    }

    impl LookTold {
        fn look(self) -> Option<GlassLook> {
            match self {
                Self::Nothing => None,
                Self::Waiting(look) | Self::Drawn(look) => Some(look),
            }
        }
    }

    /// How long the window waits for the page to draw a new look before
    /// it shows anyway: a page that is slow must not keep a toast away.
    const LOOK_WAIT: std::time::Duration = std::time::Duration::from_millis(300);
    /// While the toast shows, what is behind is read this far from its
    /// box and this deep (about one cell of Windows' blur), in DIP: the
    /// nearest place the toast itself does not cover.
    const BESIDE_GAP: f64 = 6.0;
    const BESIDE_DEPTH: f64 = 16.0;

    /// Why the window is wanted.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Why {
        /// A toast is to show now.
        Toast,
        /// An alarm is about to ring: a toast will be wanted on time.
        Armed,
    }

    /// The window is wanted: by a toast, or ahead of one. Until then it is
    /// not made: a web view kept hidden since start cost about 7 MB that
    /// most sessions never use.
    static WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Makes the window if it is not made yet, and for a toast notes when
    /// it was asked for. Any thread.
    pub fn want(app: &AppHandle, why: Why) {
        let first = !WANTED.swap(true, std::sync::atomic::Ordering::SeqCst);
        if !first && why == Why::Armed {
            return;
        }
        let asked = std::time::Instant::now();
        let handle = app.clone();
        // On the main thread, where the window lives.
        let _ = app.run_on_main_thread(move || {
            let Some((made, placed)) = with(|state| {
                let made = state.hwnd.is_some();
                if why == Why::Toast && state.asked.is_none() && !state.shown {
                    state.asked = Some((asked, !made));
                }
                (made, state.area.is_some())
            }) else {
                return;
            };
            if made {
                return;
            }
            info!(?why, "toast: its window is wanted");
            // Before the dock is placed there is nowhere to put it:
            // `area_changed` makes it then.
            if placed {
                make(&handle);
            }
        });
    }

    /// Makes the window, never inside another web view's making (see the
    /// Island's).
    fn make(app: &AppHandle) {
        let handle = app.clone();
        crate::surfaces::on_main_when_free(app, move || {
            if !with(|state| state.hwnd.is_some()).unwrap_or(true) {
                create(&handle);
            }
        });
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
    /// goes to the dock's end. Its window is made here only if it was
    /// wanted before there was a place for it.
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
        } else if WANTED.load(std::sync::atomic::Ordering::SeqCst) {
            make(&app);
        }
    }

    /// Windows' text size changed: the window takes its new size. The page
    /// gives the toast's box again, and that places it.
    pub fn text_size_changed(app: &AppHandle) {
        place(app);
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
        // Kaleo's questions are read here: the page grows with Windows'
        // text size, and its window with it.
        let screen = monitor::work_area(area).unwrap_or(area);
        let page = crate::page_scale::on(LABEL, scale, screen);
        let width = px(WIDTH, page);
        let height = px(HEIGHT, page);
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
            // And its look is told again: the new page knows none.
            state.look = LookTold::Nothing;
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
        info!("toast: window made, hidden until a toast is drawn");
        refresh();
    }

    /// The toast's box on screen (physical pixels), and the scale.
    fn box_on_screen(state: &State) -> Option<(Rect, f64)> {
        let (_, _, scale) = state.area?;
        let (left, top, _, _) = state.frame?;
        let within = bounds(&state.parts)?;
        Some((
            Rect {
                left: left + within.left,
                top: top + within.top,
                right: left + within.right,
                bottom: top + within.bottom,
            },
            scale,
        ))
    }

    /// Where what is behind the toast is read, in physical pixels, and
    /// the scale. Hidden, it is the box's own place: nothing of the toast
    /// is there. Shown, it is a strip beside the box that the toast does
    /// not cover: over it, or under it when the dock lies across the top
    /// and the toast hangs below the dock.
    fn behind_rect(state: &State, shown: bool) -> Option<(Rect, f64)> {
        let (on, scale) = box_on_screen(state)?;
        if !shown {
            return Some((on, scale));
        }
        let (area, glass, _) = state.area?;
        let gap = px(BESIDE_GAP, scale);
        let depth = px(BESIDE_DEPTH, scale);
        let under_a_top_dock =
            glass.width() > glass.height() && glass.top < area.top + area.height() / 2;
        let top = if under_a_top_dock {
            on.bottom + gap
        } else {
            on.top - gap - depth
        };
        Some((
            Rect {
                left: on.left,
                top,
                right: on.right,
                bottom: top + depth,
            },
            scale,
        ))
    }

    /// Reads what is behind the toast and, if its look changed, tells the
    /// page. Returns whether it changed. `shown`: the window is on screen.
    fn look_again(shown: bool) -> bool {
        let Some(Some((rect, scale))) = with(|state| behind_rect(state, shown)) else {
            return false;
        };
        let look = crate::tone::look_behind(rect, scale, "toast", FROM);
        let Some(Some(app)) = with(|state| {
            if state.look.look() == Some(look) {
                return None;
            }
            state.look = LookTold::Waiting(look);
            state.told = state.told.wrapping_add(1);
            state.app.clone()
        }) else {
            return false;
        };
        info!(dark = look.dark, guard = look.guard, shown, "toast: look");
        if let Err(err) = ToastLook(look).emit_to(&app, LABEL) {
            warn!(%err, "toast: the page was not told its look");
        }
        true
    }

    /// The look the page was last told, whether it heard it or not.
    pub fn look() -> Option<GlassLook> {
        with(|state| state.look.look()).flatten()
    }

    /// The page has drawn with the look it was last told: a show that
    /// waited for it goes on.
    pub fn look_drawn() {
        with(|state| {
            if let LookTold::Waiting(look) = state.look {
                state.look = LookTold::Drawn(look);
            }
        });
        refresh();
    }

    /// The wallpaper is another one: Windows says nothing of that to who
    /// watches its windows, and a toast that stands over the bare desktop
    /// would keep the look of the one before (KD-441). Where the desk's tone
    /// is another one too, the toast turns with it at once, as the dock, the
    /// Island and the widgets do; how much glass it needs is read again once
    /// the new picture stands still on the screen. Main thread.
    pub fn desk_changed() {
        const PICTURE_UP: std::time::Duration = std::time::Duration::from_secs(2);
        let app = with(|state| state.app.clone().filter(|_| state.shown)).flatten();
        let Some(app) = app else {
            return;
        };
        if look().is_some_and(|look| look.dark != FROM.bare().dark) {
            look_again(true);
        }
        std::thread::spawn(move || {
            std::thread::sleep(PICTURE_UP);
            let _ = app.run_on_main_thread(|| {
                if with(|state| state.shown) == Some(true) {
                    look_again(true);
                }
            });
        });
    }

    /// Follows the window under the toast while it shows: when that one
    /// changes, what is behind is read again.
    fn watch_behind() {
        let Some(Some((place, app))) = with(|state| {
            let (place, _) = behind_rect(state, false)?;
            if let Some(watch) = state.behind.as_ref() {
                watch.set_place(place);
                return None;
            }
            Some((place, state.app.clone()?))
        }) else {
            return;
        };
        let watch = BehindWatch::start(
            place,
            Box::new(move || {
                // On the main thread, where the toast's state lives.
                let _ = app.run_on_main_thread(|| {
                    if with(|state| state.shown) == Some(true) {
                        look_again(true);
                    }
                });
            }),
        );
        with(|state| state.behind = watch);
    }

    /// An app fills the screen and the dock said nothing of it, so nobody
    /// will say when it has gone: the toast stays away and looks again in
    /// a moment, one look at a time. A toast whose time ran out meanwhile
    /// is in the bell's list.
    fn look_for_room() {
        let Some(Some((app, looks))) = with(|state| {
            let looks = state.held_back.filled()?;
            Some((state.app.clone()?, looks))
        }) else {
            return;
        };
        if HeldBack::first(looks) {
            info!("toast: an app fills the screen and the dock heard of none; the toast waits");
        }
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(look_again_after_ms(looks)));
            let _ = app.run_on_main_thread(|| {
                with(|state| state.held_back.looked());
                refresh();
            });
        });
    }

    /// Shows the window while a toast is drawn and no full-screen app is
    /// in front; hides it otherwise. Before it shows, what is behind is
    /// read (the window is hidden, so nothing of the toast is in it), and
    /// if that gives a look the page has not drawn, the page draws it
    /// first: the toast never shows in one tone and turns to another.
    fn refresh() {
        let Some(Some((hwnd, drawn, fullscreen, shown))) = with(|state| {
            let hwnd = state.hwnd?;
            let drawn = !state.parts.is_empty() || state.fading;
            Some((hwnd, drawn, state.fullscreen, state.shown))
        }) else {
            return;
        };
        // Before the toast comes up it looks at the screen itself where
        // the dock heard of no full-screen app: nothing of Kaleo's over a
        // game (KD-211).
        if drawn
            && !shown
            && due(fullscreen, || crate::island::app_fills_screen_of(hwnd)) == Due::LookAgain
        {
            look_for_room();
            return;
        }
        with(|state| state.held_back.free());
        let show = drawn && !fullscreen;
        if show == shown {
            // Another toast took the first one's place, of another size:
            // the watch follows the box.
            if show {
                watch_behind();
            }
            return;
        }
        if show {
            let new = look_again(false);
            let drawn = with(|state| matches!(state.look, LookTold::Drawn(_))).unwrap_or(true);
            if new || !drawn {
                // Shown anyway after a moment: a slow page must not keep
                // a toast away.
                if let Some(Some((app, told))) =
                    with(|state| Some((state.app.clone()?, state.told)))
                {
                    std::thread::spawn(move || {
                        std::thread::sleep(LOOK_WAIT);
                        let _ = app.run_on_main_thread(move || {
                            let waiting = with(|state| {
                                state.told == told && matches!(state.look, LookTold::Waiting(_))
                            }) == Some(true);
                            if waiting {
                                info!("toast: shown without the page's word on its look");
                                look_drawn();
                            }
                        });
                    });
                }
                return;
            }
        }
        with(|state| state.shown = show);
        if show {
            popup::show(hwnd);
            // How long a toast took from being asked for to its window
            // on screen, and whether the window had to be made for it.
            if let Some((asked, window_made_for_it)) = with(|state| state.asked.take()).flatten() {
                let ms = u64::try_from(asked.elapsed().as_millis()).unwrap_or(u64::MAX);
                info!(ms, window_made_for_it, "toast: shown");
            } else {
                info!("toast: shown");
            }
            // Where its box is on screen, for whoever measures it (CI's
            // contrast case): numbers only.
            if let Some(Some((on, _))) = with(|state| box_on_screen(state)) {
                info!(
                    left = on.left,
                    top = on.top,
                    right = on.right,
                    bottom = on.bottom,
                    "toast: box"
                );
            }
            watch_behind();
        } else {
            popup::hide(hwnd);
            info!("toast: hidden");
            // Nothing is behind a window that is not there.
            drop(with(|state| state.behind.take()));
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
