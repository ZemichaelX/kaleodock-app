//! Do Not Disturb from the Control Center (decisions in
//! docs/research-system-features.md).
//!
//! Windows' own setting is switched through `taskbar_guard::quiet`, which
//! journals the user's profile before the first change. Every exit puts it
//! back: quit and the panic hook here, crash and kill in the watchdog, the
//! sign-in safety net and the uninstaller through `kaleo-watchdog --restore`,
//! and the next start for anything they all missed.
//!
//! The dock never talks to Windows' setting itself. Each call runs in a
//! short-lived `kaleo-watchdog --quiet-*` helper that always ends normally:
//! Windows serves the setting from a shell process that can stop answering
//! everyone for minutes after a caller is killed, and the dock is the
//! process a user ends with End task. (On the CI runner one killed dock
//! left every new caller waiting about two minutes, for about twelve.)
//!
//! The route is undocumented, so it is checked at start-up. Where it is
//! missing the tile switches Kaleo-only quiet instead, says so, and links to
//! Windows' own setting. Windows' object can also fail to answer for a
//! while; each Control Center open then tries again.
//!
//! The helpers run from a thread of their own ("quiet"), never the tray
//! thread, so a slow answer never stalls the tiles or the Control Center.
//! The tray thread sends it requests and reads the state it leaves; until it
//! answers the tile shows Kaleo-only quiet. A small thread sleeps on Windows'
//! saved setting and asks for a read when it changes, so a switch made in
//! Windows shows at once without polling.

use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::control::SettingsPage;
use kaleo_core::tray::Wake;
use taskbar_guard::quiet::is_quiet;
use taskbar_guard::windows::quiet::QuietKey;
use taskbar_guard::{QuietAnswer, QuietCall};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

use crate::ipc::QuietView;

/// How long quit waits for the user's setting to be put back. Past it the
/// dock exits anyway; the helper carries on and the watchdog, which runs on
/// every exit, checks again.
const RESTORE_WAIT: Duration = Duration::from_secs(2);

/// How long the quiet thread waits for a helper. Longer than Windows' own
/// limit for an unanswered call (two minutes), so a helper is never given
/// up on while Windows may still answer it.
const CALL_WAIT: Duration = Duration::from_secs(150);

/// Runs one call in a helper and waits up to `wait` for its answer. A helper
/// that takes longer is left to finish on its own, never killed: killing a
/// caller mid-call is what makes Windows' server stall.
fn ask_windows(call: QuietCall, wait: Duration) -> Result<QuietAnswer, String> {
    let child = Command::new(crate::app::watchdog_exe())
        .args(call.args())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("no helper: {err}"))?;
    let (done, answered) = channel();
    std::thread::Builder::new()
        .name("quiet-helper".into())
        .spawn(move || {
            let _ = done.send(child.wait_with_output());
        })
        .map_err(|err| format!("no thread to wait on the helper: {err}"))?;
    let output = answered
        .recv_timeout(wait)
        .map_err(|_| format!("no answer in {} s", wait.as_secs()))?
        .map_err(|err| format!("the helper failed: {err}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.trim()).map_err(|err| {
        format!(
            "the helper ended {} without an answer: {err}",
            output.status
        )
    })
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
    let windows = reach(state, "start-up");
    let on = state.lock().unwrap_or_else(PoisonError::into_inner).on;
    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(windows, on, ms, "quiet: ready");
    changed();
    let mut reached = windows;
    let mut watching = reached && watch(watcher);
    while let Ok(request) = requests.recv() {
        if !reached {
            // Windows' object didn't answer before (its server can fail to
            // start): each Control Center open tries again.
            reached = reach(state, "a later try");
            if reached {
                info!("quiet: Windows' Do Not Disturb reached");
                watching = watch(watcher);
                changed();
            }
            continue;
        }
        let call = match request {
            Request::Read => QuietCall::Read,
            Request::Set(on) => QuietCall::Set(on),
        };
        match ask_windows(call, CALL_WAIT) {
            Ok(answer) => {
                if let Request::Set(on) = request {
                    match &answer.set_error {
                        None => info!(on, "quiet: Do Not Disturb switched"),
                        Some(err) => {
                            warn!(on, %err, "quiet: Do Not Disturb not switched");
                            crate::tray::open_page(SettingsPage::DoNotDisturb);
                        }
                    }
                }
                match (&answer.profile, &answer.read_error) {
                    (Some(profile), _) => {
                        state.lock().unwrap_or_else(PoisonError::into_inner).on = is_quiet(profile);
                    }
                    (None, err) => {
                        warn!(?err, "quiet: could not read Windows' Do Not Disturb");
                    }
                }
            }
            Err(err) => warn!(%err, "quiet: Windows' Do Not Disturb didn't answer"),
        }
        watching = watching || watch(watcher);
        changed();
    }
}

/// Puts back a setting an earlier run left changed, then reads Windows'
/// own, into `state`. Returns whether Windows answered.
fn reach(state: &Mutex<QuietView>, why: &'static str) -> bool {
    let answer = ask_windows(QuietCall::Check, CALL_WAIT);
    let profile = match &answer {
        Ok(answer) => {
            log_restore(why, answer);
            if let Some(err) = &answer.read_error {
                warn!(why, %err, "quiet: Windows' Do Not Disturb didn't answer; Kaleo-only quiet for now");
            }
            answer.profile.as_deref()
        }
        Err(err) => {
            warn!(why, %err, "quiet: Windows' Do Not Disturb didn't answer; Kaleo-only quiet for now");
            None
        }
    };
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    state.windows = profile.is_some();
    // Kaleo-only quiet switched meanwhile stays.
    state.on = profile.map_or(state.on, is_quiet);
    state.windows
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
/// `RESTORE_WAIT`: the helper keeps going after the dock has gone, and the
/// watchdog checks again.
pub fn restore(why: &'static str) {
    match ask_windows(QuietCall::Restore, RESTORE_WAIT) {
        Ok(answer) => log_restore(why, &answer),
        Err(err) => warn!(
            why,
            %err,
            "quiet: putting Do Not Disturb back is slow; the helper and the watchdog finish it"
        ),
    }
}

fn log_restore(why: &str, answer: &QuietAnswer) {
    if let Some(done) = &answer.restored {
        info!(
            why,
            done, "quiet: the user's Do Not Disturb setting is back"
        );
    }
    if let Some(err) = &answer.restore_error {
        // The journal stays for the watchdog or the next start.
        warn!(why, %err, "quiet: could not put Do Not Disturb back");
    }
}
