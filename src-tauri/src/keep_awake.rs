//! Keep awake (Figma 101:1220): holds a Windows power request for the time
//! the user picked, on a thread of its own that sleeps until the time is up
//! or something changes (a click, the charger, a lock). Windows drops the
//! request when the dock's process ends, however it ends, so nothing is
//! left behind; a restart of the dock starts with Keep awake off.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::keep_awake::{KeepAwakeOptions, Session, hold};
use kaleo_core::win::power;
use kaleo_core::win::power_request::PowerRequest;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{KeepAwakeChanged, KeepAwakeSwitches, KeepAwakeView};

#[derive(Debug, Clone, Copy)]
enum Command {
    Start(Option<u32>),
    Stop(&'static str),
    Options(KeepAwakeSwitches),
    /// Plugged in or out.
    Power,
    Locked,
    /// The time may be up (the PC woke from sleep).
    Check,
}

struct Shared {
    options: KeepAwakeOptions,
    session: Option<Session>,
    /// On, but on battery with "Only while plugged in".
    paused: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    options: KeepAwakeOptions::DEFAULT,
    session: None,
    paused: false,
});
static APP: OnceLock<AppHandle> = OnceLock::new();
static THREAD: OnceLock<Sender<Command>> = OnceLock::new();

fn shared() -> MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The options saved in settings.json, before the app starts.
pub fn configure(options: KeepAwakeOptions) {
    shared().options = KeepAwakeOptions {
        minutes: KeepAwakeOptions::duration(options.minutes),
        ..options
    };
}

/// The app, to tell the widgets window about changes.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Sends to the thread, starting it on the first use.
fn send(command: Command) {
    let thread = THREAD.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        if let Err(err) = std::thread::Builder::new()
            .name("keep awake".into())
            .spawn(move || run(&rx))
        {
            warn!(%err, "keep awake: no thread");
        }
        tx
    });
    if thread.send(command).is_err() {
        warn!("keep awake: the thread has ended");
    }
}

/// Sends only if the thread runs: news it can ignore while never used.
fn tell(command: Command) {
    if let Some(thread) = THREAD.get() {
        let _ = thread.send(command);
    }
}

pub fn start(minutes: Option<u32>) {
    send(Command::Start(minutes));
}

pub fn stop(why: &'static str) {
    tell(Command::Stop(why));
}

pub fn set_options(switches: KeepAwakeSwitches) {
    send(Command::Options(switches));
}

/// The charger came or went.
pub fn power_changed() {
    tell(Command::Power);
}

/// The user locked the PC.
pub fn locked() {
    tell(Command::Locked);
}

/// The PC woke: the time may have run out while it slept.
pub fn check() {
    tell(Command::Check);
}

fn on_battery() -> bool {
    power::battery().is_some_and(|battery| !battery.plugged)
}

fn run(rx: &Receiver<Command>) {
    let mut request: Option<PowerRequest> = None;
    loop {
        let left = shared().session.and_then(|s| s.left(SystemTime::now()));
        let command = match left {
            Some(left) => match rx.recv_timeout(left) {
                Ok(command) => command,
                Err(RecvTimeoutError::Timeout) => Command::Check,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(command) => command,
                Err(_) => return,
            },
        };
        let save = apply(command);
        let (session, options) = {
            let shared = shared();
            (shared.session, shared.options)
        };
        let battery = options.plugged_only && session.is_some() && on_battery();
        let wanted = hold(session.as_ref(), options, battery);
        if session.is_none() {
            request = None;
        } else if request.is_none() && wanted.system {
            request = PowerRequest::new()
                .inspect_err(|err| warn!(%err, "keep awake: no power request"))
                .ok();
        }
        if let Some(request) = &mut request
            && let Err(err) = request.set(wanted)
        {
            warn!(%err, "keep awake: Windows refused the request");
        }
        shared().paused = session.is_some() && !wanted.system;
        if save {
            crate::settings_write::change("keep awake options", move |settings| {
                settings.keep_awake = options;
            });
        }
        publish();
    }
}

/// Applies `command`; returns whether the options changed (to be saved).
fn apply(command: Command) -> bool {
    let now = SystemTime::now();
    let mut shared = shared();
    match command {
        Command::Start(minutes) => {
            let minutes = KeepAwakeOptions::duration(minutes);
            info!(?minutes, "keep awake: on");
            shared.session = Some(Session::start(now, minutes));
            let save = shared.options.minutes != minutes;
            shared.options.minutes = minutes;
            save
        }
        Command::Stop(why) => {
            if shared.session.take().is_some() {
                info!(why, "keep awake: off");
            }
            false
        }
        Command::Options(switches) => {
            let next = KeepAwakeOptions {
                screen_on: switches.screen_on,
                plugged_only: switches.plugged_only,
                stop_on_lock: switches.stop_on_lock,
                ..shared.options
            };
            let save = next != shared.options;
            shared.options = next;
            save
        }
        Command::Power => false,
        Command::Locked => {
            if shared.options.stop_on_lock && shared.session.take().is_some() {
                info!("keep awake: off, the PC was locked");
            }
            false
        }
        Command::Check => {
            if shared.session.is_some_and(|s| s.over(now)) {
                shared.session = None;
                info!("keep awake: off, the time is up");
            }
            false
        }
    }
}

fn millis(at: SystemTime) -> f64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}

/// What the widget shows.
pub fn view() -> KeepAwakeView {
    let shared = shared();
    KeepAwakeView {
        on: shared.session.is_some(),
        minutes: shared.options.minutes,
        started_ms: shared.session.map(|s| millis(s.started)),
        until_ms: shared.session.and_then(|s| s.until).map(millis),
        switches: KeepAwakeSwitches {
            screen_on: shared.options.screen_on,
            plugged_only: shared.options.plugged_only,
            stop_on_lock: shared.options.stop_on_lock,
        },
        paused: shared.paused,
    }
}

fn publish() {
    let Some(app) = APP.get() else {
        return;
    };
    // Settings shows it for a widget that waits for room.
    for page in [crate::widgets::LABEL, crate::settings_window::LABEL] {
        if let Err(err) = KeepAwakeChanged(view()).emit_to(app, page) {
            warn!(%err, page, "keep awake: a page was not told");
        }
    }
}
