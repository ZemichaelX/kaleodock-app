//! Notifications at run time (docs/notifications.md): Kaleo's own, with
//! their toast, and the bell's list, which reads Windows' notifications
//! when it opens and only with the user's notification access on. The
//! rules are `kaleo_core::notifications`; this file holds the one store,
//! asks Windows through the listener the app gives it, and tells the
//! pages what changed.
//!
//! Nothing here is written to disk, logged in words, or sent anywhere: a
//! notification's text stays in memory, and the log only counts.

#![allow(
    dead_code,
    reason = "called by the notification commands, which the lead adds (docs/notifications.md)"
)]

use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::notifications::{
    Access, Action, Bell, ItemKey, ListView, Listener, Note, Source, Store, Toast,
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
}

struct Run {
    app: AppHandle,
    tell: fn(&AppHandle, Told),
    listener: Option<Box<dyn Listener>>,
}

static STORE: Mutex<Store> = Mutex::new(Store::new());
static RUN: OnceLock<Run> = OnceLock::new();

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

/// Starts notifications: `tell` is how the pages hear of a change, and
/// `listener` reads Windows' notifications (none: only Kaleo's own show).
/// Called once at start-up.
pub fn start(app: &AppHandle, tell: fn(&AppHandle, Told), listener: Option<Box<dyn Listener>>) {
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

/// The bell's list, read now. Windows is asked each time, never ahead of
/// time, and only with the user's access on. Call it off the UI thread:
/// Windows can take a moment.
pub fn list() -> ListView {
    let listener = RUN.get().and_then(|run| run.listener.as_deref());
    let access = listener.map_or(Access::Denied, Listener::access);
    let theirs = match (access, listener) {
        (Access::Allowed, Some(listener)) => listener.read(),
        _ => Vec::new(),
    };
    let (view, bell) = {
        let mut store = store();
        store.opened();
        (store.list(access, &theirs, now_ms()), store.bell())
    };
    info!(
        ?access,
        groups = view.groups.len(),
        "notifications: the list was read"
    );
    told(Told::Bell(bell));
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
                let toast = store().dismiss(id);
                if toast != Toast::Keep {
                    shown = toast;
                }
            }
            ItemKey::Windows(id) => {
                if let Some(listener) = listener {
                    listener.remove(id);
                }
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

/// One of a toast's buttons: the sender hears which, and the toast's turn
/// ends. The notification is dismissed: it has been answered.
pub fn act(id: u64, action: &str) {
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
