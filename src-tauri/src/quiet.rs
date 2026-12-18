//! Do Not Disturb from the Control Center (decisions in
//! docs/research-system-features.md).
//!
//! Windows' own setting is switched through `taskbar_guard::quiet`, which
//! journals the user's profile before the first change. Every exit puts it
//! back: quit and the panic hook here, crash and kill in the watchdog, the
//! sign-in safety net and the uninstaller through `kaleo-watchdog --restore`,
//! and the next start for anything they all missed.
//!
//! The route is undocumented, so it is checked at start-up. Where it is
//! missing the tile switches Kaleo-only quiet instead, says so, and links to
//! Windows' own setting. Windows' object can also fail to answer for a
//! while (its server failing to start); each Control Center open then tries
//! again.
//!
//! Every call to Windows' setting runs on a thread of its own ("quiet"),
//! never on the tray thread: the route is undocumented, and if it ever stalls
//! the tiles and the Control Center must not stall with it. The tray thread
//! sends it requests and reads the state it leaves; until it answers the tile
//! shows Kaleo-only quiet. A small thread sleeps on Windows' saved setting and
//! asks for a read when it changes, so a switch made in Windows shows at once
//! without polling.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::control::SettingsPage;
use kaleo_core::tray::Wake;
use taskbar_guard::quiet::{QuietError, QuietHours};
use taskbar_guard::windows::quiet::{QuietKey, ShellQuietHours};
use taskbar_guard::{QuietGuard, QuietRestore, QuietStore, paths};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

use crate::ipc::QuietView;

/// How long quit waits for the user's setting to be put back. Past it the
/// dock exits anyway and the watchdog, which runs on every exit, finishes.
const RESTORE_WAIT: Duration = Duration::from_secs(2);

fn guard() -> QuietGuard<ShellQuietHours> {
    QuietGuard::new(ShellQuietHours, QuietStore::in_dir(&paths::data_dir()))
}

enum Request {
    /// Windows' setting changed, or the Control Center opened (Windows may
    /// only now have saved it for the first time).
    Read,
    Set(bool),
}

/// Do Not Disturb as the tray thread sees it.
pub struct Quiet {
    /// What the quiet thread last found: Kaleo-only quiet until it answers.
    state: Arc<Mutex<QuietView>>,
    requests: Option<Sender<Request>>,
}

impl Quiet {
    /// Starts the quiet thread: it puts back a setting an earlier run left
    /// changed (its watchdog may not have run), checks the route and
    /// watches Windows' setting. `changed` wakes the tray thread whenever
    /// the state moves. A switch Windows refuses opens its own page.
    pub fn start(changed: Wake) -> Self {
        let state = Arc::new(Mutex::new(QuietView::default()));
        let (sender, requests) = channel();
        let shared = Arc::clone(&state);
        let watcher = sender.clone();
        let spawned = std::thread::Builder::new()
            .name("quiet".into())
            .spawn(move || work(&shared, &requests, &watcher, &changed));
        if let Err(err) = &spawned {
            warn!(%err, "quiet: no thread; Kaleo-only quiet");
        }
        Self {
            state,
            requests: spawned.ok().map(|_| sender),
        }
    }

    pub fn view(&self) -> QuietView {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks for Windows' setting again (the Control Center opened), or, if
    /// Windows didn't answer yet, tries to reach it again.
    pub fn read(&self) {
        self.ask(Request::Read);
    }

    /// The tile: switches Windows' Do Not Disturb on the quiet thread, or
    /// Kaleo-only quiet here.
    pub fn set(&self, on: bool) {
        if self.view().windows {
            self.ask(Request::Set(on));
            return;
        }
        self.state.lock().unwrap_or_else(PoisonError::into_inner).on = on;
        info!(on, "quiet: Kaleo-only quiet switched");
    }

    fn ask(&self, request: Request) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(request);
        }
    }
}

/// The quiet thread: every call to Windows' setting, in order.
fn work(
    state: &Mutex<QuietView>,
    requests: &Receiver<Request>,
    watcher: &Sender<Request>,
    changed: &Wake,
) {
    let begun = Instant::now();
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (windows, restore_ms) = reach(state, "start-up");
    let on = state.lock().unwrap_or_else(PoisonError::into_inner).on;
    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(windows, on, ms, restore_ms, "quiet: ready");
    changed();
    let mut reached = windows;
    let mut watching = reached && watch(watcher);
    while let Ok(request) = requests.recv() {
        if !reached {
            // Windows' object didn't answer before (its server can fail to
            // start): each Control Center open tries again.
            reached = reach(state, "a later try").0;
            if reached {
                info!("quiet: Windows' Do Not Disturb reached");
                watching = watch(watcher);
                changed();
            }
            continue;
        }
        if let Request::Set(on) = request {
            match guard().set(on) {
                Ok(()) => info!(on, "quiet: Do Not Disturb switched"),
                Err(err) => {
                    warn!(on, %err, "quiet: Do Not Disturb not switched");
                    crate::tray::open_page(SettingsPage::DoNotDisturb);
                }
            }
        }
        match ShellQuietHours.profile() {
            Ok(profile) => {
                state.lock().unwrap_or_else(PoisonError::into_inner).on =
                    taskbar_guard::quiet::is_quiet(&profile);
            }
            Err(err) => warn!(%err, "quiet: could not read Windows' Do Not Disturb"),
        }
        watching = watching || watch(watcher);
        changed();
    }
}

/// Puts back a setting an earlier run left changed, then reads Windows'
/// own, into `state`. Returns whether Windows answered, and how long the
/// put-back took in ms.
fn reach(state: &Mutex<QuietView>, why: &'static str) -> (bool, u64) {
    let begun = Instant::now();
    log_restore(why, guard().restore());
    let restore_ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    let read = guard().is_on();
    if let Err(err) = &read {
        warn!(why, %err, "quiet: Windows' Do Not Disturb didn't answer; Kaleo-only quiet for now");
    }
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    state.windows = read.is_ok();
    // Kaleo-only quiet switched meanwhile stays.
    state.on = read.unwrap_or(state.on);
    (state.windows, restore_ms)
}

/// Starts the watcher once Windows has a saved setting to watch; false
/// until then (Windows saves it the first time it is switched, and each
/// Control Center open reads it again meanwhile).
fn watch(watcher: &Sender<Request>) -> bool {
    let Some(key) = QuietKey::open() else {
        return false;
    };
    let watcher = watcher.clone();
    let spawned = std::thread::Builder::new()
        .name("quiet-watch".into())
        .spawn(move || watch_key(&key, &watcher));
    if let Err(err) = &spawned {
        warn!(%err, "quiet: no watcher; changes made in Windows show at the next open");
    }
    spawned.is_ok()
}

/// Sleeps until Windows' saved setting changes, then asks the quiet thread
/// to read it. Runs for the life of the process; it never polls.
fn watch_key(key: &QuietKey, watcher: &Sender<Request>) {
    // SAFETY: an unnamed auto-reset event, closed below.
    let event = match unsafe { CreateEventW(None, false, false, None) } {
        Ok(event) => event,
        Err(err) => {
            warn!(%err, "quiet: no event for the watcher");
            return;
        }
    };
    loop {
        if let Err(err) = key.notify(event) {
            warn!(%err, "quiet: Windows stopped reporting changes");
            break;
        }
        // SAFETY: a live event handle owned by this thread.
        if unsafe { WaitForSingleObject(event, INFINITE) } != WAIT_OBJECT_0 {
            break;
        }
        if watcher.send(Request::Read).is_err() {
            break;
        }
    }
    // SAFETY: the event was created above and is closed once.
    let _ = unsafe { CloseHandle(event) };
}

/// Puts the user's own Do Not Disturb setting back if Kaleo changed it. For
/// quit and the panic hook, after the taskbar is back. Waits at most
/// `RESTORE_WAIT`: the watchdog finishes whatever this could not.
pub fn restore(why: &'static str) {
    let (done, finished) = channel();
    let spawned = std::thread::Builder::new()
        .name("quiet-restore".into())
        .spawn(move || {
            // SAFETY: this new thread's first COM call, before the
            // quiet-hours object is made.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            log_restore(why, guard().restore());
            let _ = done.send(());
        });
    match spawned {
        Ok(_) => {
            if finished.recv_timeout(RESTORE_WAIT).is_err() {
                warn!(
                    why,
                    "quiet: putting Do Not Disturb back is slow; the watchdog finishes it"
                );
            }
        }
        Err(err) => {
            warn!(why, %err, "quiet: no thread to put Do Not Disturb back; the watchdog does");
        }
    }
}

fn log_restore(why: &str, restored: Result<QuietRestore, QuietError>) {
    match restored {
        Ok(QuietRestore::Nothing) => {}
        Ok(done) => info!(
            why,
            ?done,
            "quiet: the user's Do Not Disturb setting is back"
        ),
        // The journal stays for the watchdog or the next start.
        Err(err) => warn!(why, %err, "quiet: could not put Do Not Disturb back"),
    }
}
