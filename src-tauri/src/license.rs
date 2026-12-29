//! The free trial and the license key (docs/app-kickoff.md item 14; Figma
//! "License - first start and key" 640:46529 and "License - free trial"
//! 687:63642).
//!
//! The trial starts on the first launch, with no key, and the dock takes
//! the taskbar's place right away. When the trial ends with no key, the
//! dock doesn't start: the Windows taskbar stays, and only the license
//! window shows until a key is activated. A key is activated once with the
//! site, then checked offline against the signed token it sent, and again
//! with the site at least daily while the PC is online. What each answer
//! does to the license is [`kaleo_core::license::held`]'s: only `revoked`,
//! or this PC taken off its key, ends one. A key that was turned off is kept
//! and asked about again, so the dock comes back when it is on again.
//!
//! What goes online, and only to the site's license API: the key and an
//! anonymous device ID, when the user activates or frees a key, and for
//! the daily check of a key already held. The trial never goes online.
//! The key, the token and the device ID are never logged.
//!
//! Uninstalling frees this PC's spot on the key, when the site answers in
//! time ([`release_for_uninstall`]). The key itself stays with the settings
//! unless those go too, so a reinstall takes the spot back by itself.
//!
//! The state (`license.json`, with a second copy beside it) is protected
//! for the Windows user (DPAPI), so it isn't a text file to edit. A file
//! that can't be read or written never costs a paid key
//! ([`kaleo_core::license::store`]), and no new copy of the app starts
//! before the license it needs is in the file.
//!
//! The trial and a token's expiry are judged by the latest time this PC
//! has seen, so days that passed don't come back when the clock is set
//! back. A clock that is held back does stretch them: no more is done
//! about that in version 1. A good check with the site sets the latest
//! time to the site's own.
//!
//! Release builds take "live" tokens only. A build with the
//! `license-sandbox` feature, made for testing activation end to end
//! before launch and never released, takes "sandbox" tokens only.

use std::ops::{Deref, DerefMut};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::Thread;
use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::license::held::{
    Freed, Gone, Held, Hold, LONGEST_WAIT_MS, Next, Now, Reply, Settled, Stored, Trouble, Typed,
    prepare,
};
use kaleo_core::license::store::{Found, Store};
use kaleo_core::license::{self, Answer, Devices, Env, Refusal, Standing};
use kaleo_core::notifications::{Action, Source};
use kaleo_core::win::frameless::{self, Kind};
use kaleo_core::win::{apps::shell, clock, cover, dpapi, http, machine, monitor, popup};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{
    ActivateOutcome, FreeOutcome, LicenseChanged, LicenseDevices, LicenseLink, LicenseStanding,
    LicenseTrouble, LicenseView,
};

pub const LABEL: &str = "license";
const API: &str = "https://kaleodock.com/api/license/";
/// The store this build takes tokens from: "live" in every release build.
#[cfg(not(feature = "license-sandbox"))]
const ENV: Env = Env::Live;
/// A build for testing activation before launch: the site's sandbox keys.
#[cfg(feature = "license-sandbox")]
const ENV: Env = Env::Sandbox;
const BUY: &str = "https://kaleodock.com";
const SUPPORT: &str = "mailto:support@kaleodock.com";
const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);
/// The card, in DIP (Figma 640:46671: 440 wide, corners of 24). Its
/// height comes from the page once it has drawn.
const WIDTH: f64 = 440.0;
const RADIUS: f64 = 24.0;
/// What a card taller than the screen leaves free over and under it.
const MARGIN: f64 = 12.0;
/// After a save that failed, the next try. The site isn't asked again.
const SAVE_AGAIN: Duration = Duration::from_secs(30);
/// A save that takes this long is worth a line in the log.
const SLOW_SAVE: Duration = Duration::from_millis(250);
/// How long a saved state that can't be read gets at the start, before the
/// second copy counts.
const READ_PATIENCE: Duration = Duration::from_secs(3);
/// The same for the uninstaller, which waits for little.
const RELEASE_READ_PATIENCE: Duration = Duration::from_millis(500);
/// With neither file readable, how often they are tried again.
const READ_AGAIN: Duration = Duration::from_mins(1);
/// How long the uninstaller waits for the site to free this PC's spot.
const RELEASE_WITHIN: Duration = Duration::from_secs(4);
/// How long a reinstalled app whose trial is over waits for its spot back
/// before the license window opens instead of the dock.
const TAKE_BACK_WITHIN: Duration = Duration::from_secs(5);
/// The trial's reminder never shows right as the dock starts, and waits
/// for a full-screen app or Do Not Disturb to end.
const REMIND_AFTER_START: Duration = Duration::from_mins(1);
const REMIND_AGAIN: Duration = Duration::from_mins(10);
/// With the window up because the trial is over, how often this PC's clock
/// is looked at again: one that was wrong as Windows started is soon right.
const CLOCK_AGAIN_MS: i64 = 60_000;
/// What the reminder's two buttons send back.
const REMIND_BUY: &str = "buy";
const REMIND_KEY: &str = "key";

#[derive(Clone)]
struct State {
    held: Held,
    api: String,
    /// The state isn't in the file: when the last save failed.
    unsaved: Option<Instant>,
    /// Neither file can be read: when they were last tried. A trial runs
    /// from memory, the license window asks for the key at every start, and
    /// nothing is written until a file can be read or a key is typed.
    unread: Option<Instant>,
    /// When the trial's reminder was last put off, and for how long.
    remind: (Instant, Duration),
    /// The dock's end, held back while an app has the whole screen.
    hold: Hold,
    /// The latest time seen, as the last save for its sake has it.
    seen_ms: i64,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
static WATCHER: OnceLock<Thread> = OnceLock::new();

/// What [`state`] left behind last, for the UI thread ([`seen`]).
static SEEN: Mutex<Option<State>> = Mutex::new(None);

/// The state, to change it. Whoever has it may be saving it, and a slow disk
/// or Windows' sealing can take seconds: never on the UI thread, which asks
/// [`seen`].
fn state() -> Option<Taken> {
    STATE.get()?.lock().ok().map(Taken)
}

/// [`STATE`] while it is taken. Given back, [`seen`] has what it is now.
struct Taken(MutexGuard<'static, State>);

impl Deref for Taken {
    type Target = State;
    fn deref(&self) -> &State {
        &self.0
    }
}

impl DerefMut for Taken {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.0
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        leave(&self.0);
    }
}

fn leave(state: &State) {
    let now = state.clone();
    *SEEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
}

/// Asks the state as it was last given back. It never waits for a save: a
/// menu's label and a window's text are asked for on the UI thread.
fn seen<T>(ask: impl FnOnce(&State) -> T) -> Option<T> {
    let seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    seen.as_ref().map(ask)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The state's file and its second copy, sealed for this Windows user.
/// Never plain: if Windows can't seal it, it isn't saved.
fn store() -> Store {
    let dir = taskbar_guard::paths::data_dir();
    Store {
        main: dir.join("license.json"),
        copy: dir.join("license.copy.json"),
        seal: |bytes| dpapi::protect(bytes).map_err(|err| err.to_string()),
        unseal: |bytes| dpapi::unprotect(bytes).map_err(|err| err.to_string()),
    }
}

fn read(patience: Duration) -> Found<Stored> {
    store().read(patience, |stored: &Stored| stored.key.is_some())
}

/// Writes the state. Returns whether it is in the file; if not, the
/// watcher tries again ([`SAVE_AGAIN`]) and the license window says so.
fn save(state: &mut State) -> bool {
    if state.unread.is_some() {
        return false;
    }
    let began = Instant::now();
    let written = store().write(&state.held.stored);
    let took = began.elapsed();
    if took >= SLOW_SAVE {
        info!(ms = took.as_millis(), "license: a slow save");
    }
    match written {
        Ok(()) => {
            if state.unsaved.take().is_some() {
                info!("license: saved at last");
            }
            true
        }
        Err(err) => {
            warn!(%err, "license: not saved; trying again in a while");
            state.unsaved = Some(Instant::now());
            false
        }
    }
}

/// Whether a new copy of the app would find this license in the file.
fn in_file(state: &State) -> bool {
    match read(Duration::ZERO) {
        Found::Saved { state: found, .. } => {
            found.key == state.held.stored.key
                && found.token == state.held.stored.token
                && found.trial_started_ms == state.held.stored.trial_started_ms
        }
        Found::Nothing | Found::Unreadable => false,
    }
}

/// Whether the trial that just ended is one no file knows, so a new copy
/// has to be told ([`license::TRIAL_OVER_ARG`]). Never with a key here or in
/// a file: that is only safe to restart with once it is saved.
fn from_memory(state: &State) -> bool {
    state.held.stored.key.is_none() && !matches!(read(Duration::ZERO), Found::Saved { .. })
}

/// What is left of `pause` since `at`, in ms; 0 when it is over or never
/// began.
fn left(at: Option<Instant>, pause: Duration) -> i64 {
    at.map_or(0, |at| {
        i64::try_from(pause.saturating_sub(at.elapsed()).as_millis()).unwrap_or(i64::MAX)
    })
}

/// This PC's clock, and the time since the first call here.
fn now() -> Now {
    static UP: OnceLock<Instant> = OnceLock::new();
    Now {
        ms: now_ms(),
        up: UP.get_or_init(Instant::now).elapsed(),
    }
}

/// The key that checks the site's tokens. The owner supplies it at build
/// time; a build without it can't activate a key, and says so in the log.
/// The measurement build takes a test key from its environment, for CI.
fn public_key() -> Option<[u8; 32]> {
    #[cfg(feature = "bench")]
    if let Ok(text) = std::env::var("KALEO_BENCH_LICENSE_PUBLIC_KEY") {
        return license::public_key(&text);
    }
    option_env!("KALEO_LICENSE_PUBLIC_KEY").and_then(license::public_key)
}

/// The site's license API. A sandbox build may be pointed at one of the
/// site's preview deployments (only those sell sandbox keys) with
/// `KALEO_LICENSE_SANDBOX_API` at build time; else it asks the same site.
fn api() -> String {
    #[cfg(feature = "bench")]
    if let Ok(api) = std::env::var("KALEO_BENCH_LICENSE_API") {
        return api;
    }
    #[cfg(feature = "license-sandbox")]
    if let Some(api) = option_env!("KALEO_LICENSE_SANDBOX_API")
        .map(str::trim)
        .filter(|api| api.starts_with("https://"))
    {
        return if api.ends_with('/') {
            api.to_owned()
        } else {
            format!("{api}/")
        };
    }
    API.to_owned()
}

/// Moves the latest time seen up to `now`, and saves it about once an hour,
/// however often the watcher looks. A save that already waits for its next
/// try takes it along.
fn observe(state: &mut State, now: i64) {
    let moved = state.held.observe(now);
    if moved && state.unsaved.is_none() && now - state.seen_ms >= LONGEST_WAIT_MS {
        state.seen_ms = now;
        save(state);
    }
}

/// When a trial that ends at `ends_ms` does so, by this PC's clock.
fn ends(ends_ms: i64, now: i64) -> license::Ends {
    license::ends(
        clock::shown(now),
        clock::shown(ends_ms),
        clock::format().hour12,
    )
}

/// [`prepare`], with this PC's machine GUID.
fn prepared(stored: &mut Stored, now: i64) -> (String, bool) {
    let made = format!("{now}/{}", std::process::id());
    prepare(stored, now, machine::guid().as_deref(), &made)
}

/// Reads the trial and the key, and starts the trial on the first launch.
/// Returns whether the dock may start: `false` once the trial is over
/// with no key, or with a saved key the site has to check first.
pub fn load() -> bool {
    let now = now_ms();
    // A file that can be read knows better than what the last copy said.
    let unsaved = || Stored {
        trial_started_ms: std::env::args()
            .any(|arg| arg == license::TRIAL_OVER_ARG)
            .then(|| license::trial_over_start(now)),
        ..Stored::default()
    };
    let (mut stored, rewrite, unread) = match read(READ_PATIENCE) {
        Found::Saved { state, rewrite } => (state, rewrite, None),
        Found::Nothing => (unsaved(), true, None),
        Found::Unreadable => {
            warn!(
                "license: the saved state can't be read; the license window asks for the key, and nothing is written until it is typed or a file can be read"
            );
            (unsaved(), false, Some(Instant::now()))
        }
    };
    let (device, changed) = prepared(&mut stored, now);
    let public_key = public_key();
    if public_key.is_none() {
        warn!("license: this build has no public key, so it can't activate a key");
    }
    if ENV == Env::Sandbox {
        info!("license: a build for testing; it takes sandbox tokens only, never live ones");
    }
    let mut state = State {
        held: Held::new(stored, device, public_key, ENV),
        api: api(),
        unsaved: None,
        unread,
        remind: (Instant::now(), REMIND_AFTER_START),
        hold: Hold::default(),
        seen_ms: now,
    };
    if rewrite || changed {
        save(&mut state);
    }
    let mut standing = state.held.gate(now);
    let back = state.held.key_to_take_back(now);
    let off = state.held.off_key().is_some();
    leave(&state);
    let _ = STATE.set(Mutex::new(state));
    if let Some(key) = back {
        standing = taken_back(key).unwrap_or(standing);
    }
    match standing {
        Standing::Licensed => info!("license: active on this PC"),
        Standing::Trial { day, .. } => info!(day, "license: free trial"),
        Standing::TrialEnded if off => {
            info!(
                "license: the site turned the key off; the taskbar stays and the license window opens"
            );
        }
        Standing::TrialEnded => {
            info!(
                "license: the trial is over with no key; the taskbar stays and the license window opens"
            );
        }
        Standing::KeyToCheck => {
            info!(
                "license: the saved key's token can't be used; the site checks the key, then the dock starts"
            );
        }
    }
    !gated()
}

/// A reinstalled app with its key still here but its trial over: takes
/// this PC's spot back before the start is decided, for a short while at
/// most. Returns where this PC stands then.
fn taken_back(key: String) -> Option<Standing> {
    let (done, answered) = mpsc::channel();
    std::thread::Builder::new()
        .name("license-back".into())
        .spawn(move || {
            check(&key);
            let _ = done.send(());
        })
        .ok()?;
    if answered.recv_timeout(TAKE_BACK_WITHIN).is_err() {
        warn!("license: the site didn't give this PC's spot back in time");
    }
    let mut state = state()?;
    Some(state.held.gate(now_ms()))
}

/// Whether the dock stays off: the trial ended with no key, or a saved
/// key waits for the site.
pub fn gated() -> bool {
    seen(|state| state.held.gated).unwrap_or(false)
}

/// Keeps the app's handle and starts the watcher: with the dock running
/// it ends the trial on time and checks the key daily; with the dock held
/// back for a saved key, it checks that key until the site answers. With
/// the dock off, or with license files that can't be read, the license
/// window opens, but not at every sign-in ([`Start::Quiet`]).
pub fn start(app: &AppHandle) -> Start {
    let _ = APP.set(app.clone());
    let gated = gated();
    let unread = seen(|state| state.unread.is_some()).unwrap_or(false);
    let at_sign_in = kaleo_core::starting::at_sign_in(std::env::args());
    let quiet = !unread && seen(|state| state.held.ends_quietly(at_sign_in)).unwrap_or(false);
    if (gated || unread) && !quiet {
        open(app);
    }
    match std::thread::Builder::new()
        .name("license".into())
        .spawn(watcher)
    {
        Ok(handle) => {
            let _ = WATCHER.set(handle.thread().clone());
        }
        Err(err) => warn!(%err, "license: no watcher thread"),
    }
    match (gated, quiet) {
        (false, _) => Start::Dock,
        (true, false) => Start::Window,
        (true, true) => Start::Quiet,
    }
}

/// How a start goes on ([`start`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Dock,
    /// The dock stays off; the license window opens.
    Window,
    /// The dock stays off, and Windows started this copy after a trial whose
    /// end the user has already read about: nothing shows, and it quits once
    /// nothing is left to put back ([`end_quietly`]).
    Quiet,
}

/// Quits a [`Start::Quiet`], unless the user started Kaleo Dock meanwhile:
/// then the license window is there, and stays.
pub fn end_quietly(app: &AppHandle) {
    let handle = app.clone();
    crate::surfaces::on_main_when_free(app, move || {
        if handle.get_webview_window(LABEL).is_none() {
            info!("license: the trial is over, as shown before; this start with Windows ends");
            crate::quit(&handle);
        }
    });
}

/// The dock menu's entry: the key while the trial runs, else the license.
pub fn menu_label() -> &'static str {
    let has_key = seen(|state| {
        matches!(
            state.held.standing(now_ms()),
            Standing::Licensed | Standing::KeyToCheck
        )
    });
    if has_key.unwrap_or(false) {
        "License"
    } else {
        "Enter license key"
    }
}

fn mask(key: &str) -> String {
    key.split('-')
        .enumerate()
        .map(|(at, part)| {
            if at == 0 || at == 1 || at == 4 {
                part.to_owned()
            } else {
                "\u{2022}".repeat(part.chars().count())
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

fn view_of(state: &State, now: i64) -> LicenseView {
    let claims = state.held.claims(now);
    let (standing, day, days_left) = match state.held.standing(now) {
        Standing::Licensed => (LicenseStanding::Licensed, 0, 0),
        Standing::Trial { day, days_left, .. } => (LicenseStanding::Trial, day, days_left),
        Standing::TrialEnded => (LicenseStanding::Ended, license::TRIAL_DAYS, 0),
        Standing::KeyToCheck => (LicenseStanding::Check, 0, 0),
    };
    let ends = match state.held.standing(now) {
        Standing::Trial {
            days_left: 1,
            ends_ms,
            ..
        } => ends(ends_ms, now).soon,
        _ => None,
    };
    let shown_key =
        claims.is_some() || standing == LicenseStanding::Check || state.held.off_key().is_some();
    LicenseView {
        standing,
        day,
        days_left,
        ends,
        clock_jumped: state.held.ended_by_a_jump(now),
        key_hint: state
            .held
            .stored
            .key
            .as_deref()
            .filter(|_| shown_key)
            .map(mask),
        max: claims.map_or(0, |claims| claims.max),
        devices: state.held.stored.devices.map(|devices| LicenseDevices {
            used: devices.used,
            max: devices.max,
        }),
        gated: state.held.gated,
        trouble: trouble(state),
        paid: state.held.paid() || state.unread.is_some(),
    }
}

/// What the license window has to say about the key.
fn trouble(state: &State) -> Option<LicenseTrouble> {
    if state.unread.is_some() {
        return Some(LicenseTrouble::Unreadable);
    }
    let stored = &state.held.stored;
    if stored.key.is_none() || stored.gone.is_some() {
        return stored.gone.map(|gone| match gone {
            Gone::TakenOff => LicenseTrouble::TakenOff,
            Gone::Revoked if stored.refunded => LicenseTrouble::Refunded,
            Gone::Revoked => LicenseTrouble::Revoked,
            Gone::Released => LicenseTrouble::Released,
        });
    }
    if state.unsaved.is_some() {
        return Some(LicenseTrouble::NotSaved);
    }
    state.held.trouble.map(|trouble| match trouble {
        Trouble::Offline => LicenseTrouble::Offline,
        Trouble::ClockWrong => LicenseTrouble::ClockWrong,
        Trouble::DeviceLimit => LicenseTrouble::DeviceLimit,
        Trouble::Unconfirmed => LicenseTrouble::Unconfirmed,
    })
}

pub fn view() -> LicenseView {
    seen(|state| view_of(state, now_ms())).unwrap_or_default()
}

fn tell() {
    let Some(app) = APP.get() else {
        return;
    };
    if let Err(err) = LicenseChanged(view()).emit(app) {
        warn!(%err, "license: the window wasn't told");
    }
}

/// Sends `key` and the device ID to the site's `action`.
fn ask(action: &str, key: &str) -> Option<Reply> {
    let (api, device) = {
        let state = state()?;
        (state.api.clone(), state.held.device.clone())
    };
    let url = format!("{api}{action}");
    match http::post_json(&url, USER_AGENT, &license::request_body(key, &device)) {
        Ok(response) => Some(Reply::read(
            response.status,
            &response.body,
            response.date.as_deref(),
        )),
        Err(err) => {
            warn!(%err, action, "license: the site wasn't reached");
            None
        }
    }
}

/// Why a typed key wasn't taken. `saved`: it is the one this PC has, so
/// it worked here once.
fn refused(refusal: Refusal, refunded: bool, saved: bool) -> ActivateOutcome {
    match refusal {
        Refusal::InvalidKey if saved => ActivateOutcome::Unconfirmed,
        Refusal::DeviceLimit => ActivateOutcome::DeviceLimit,
        Refusal::Revoked if refunded => ActivateOutcome::Refunded,
        Refusal::Revoked => ActivateOutcome::Revoked,
        Refusal::InvalidRequest | Refusal::InvalidKey | Refusal::NotActivated => {
            ActivateOutcome::WrongKey
        }
        Refusal::RateLimited | Refusal::Unavailable | Refusal::Other(_) => {
            if refusal.from_elsewhere() {
                ActivateOutcome::Offline
            } else {
                ActivateOutcome::Busy
            }
        }
    }
}

/// Activates what the user typed. Blocks on the site: call it off the UI.
pub fn activate(text: &str) -> ActivateOutcome {
    let Some(key) = license::normalise_key(text) else {
        info!("license: that isn't a key");
        return ActivateOutcome::WrongKey;
    };
    if state().is_none_or(|state| state.held.public_key.is_none()) {
        warn!("license: this build can't check a key");
        return ActivateOutcome::Offline;
    }
    let saved = state().is_some_and(|state| state.held.stored.key.as_ref() == Some(&key));
    let Some(reply) = ask("activate", &key) else {
        return ActivateOutcome::Offline;
    };
    let token = match reply.answer {
        Answer::Token(token) => token,
        Answer::Done => {
            warn!("license: the site activated with no token");
            return ActivateOutcome::Busy;
        }
        Answer::Refused(refusal) => {
            info!(?refusal, "license: the site refused the key");
            if reply.devices.is_some()
                && let Some(mut state) = state()
            {
                state.held.stored.devices = reply.devices;
                save(&mut state);
                drop(state);
                tell();
            }
            return refused(refusal, reply.refunded, saved);
        }
    };
    let outcome = match state() {
        Some(mut state) => keep(&mut state, key, token, reply.devices, reply.server_ms),
        None => return ActivateOutcome::Offline,
    };
    tell();
    wake();
    outcome
}

/// Takes the token of a key that was just typed. The key is kept even when
/// this PC's clock is wrong or the state can't be saved yet: once that is
/// put right, the dock starts by itself.
fn keep(
    state: &mut State,
    key: String,
    token: String,
    devices: Option<Devices>,
    server_ms: Option<i64>,
) -> ActivateOutcome {
    let outcome = match state.held.typed(key, token, devices, server_ms, now()) {
        Typed::Bad(_) => return ActivateOutcome::WrongKey,
        Typed::Done(_) => ActivateOutcome::Done,
        Typed::ClockWrong => ActivateOutcome::ClockWrong,
    };
    // Typed by the user: from here on the files are this key's.
    state.unread = None;
    let saved = save(state);
    let outcome = if saved {
        outcome
    } else {
        ActivateOutcome::NotSaved
    };
    // Done, the user presses "Start Kaleo Dock"; else it starts by itself.
    state.held.rechecking = state.held.gated && outcome != ActivateOutcome::Done;
    outcome
}

fn wake() {
    if let Some(watcher) = WATCHER.get() {
        watcher.unpark();
    }
}

/// `kaleo-dock.exe --release-license`, run by the uninstaller once the dock
/// is closed and the taskbar is back: the site takes this PC off its key.
/// Best effort: with no key nothing goes online, and a site that doesn't
/// answer within [`RELEASE_WITHIN`] changes nothing. It never fails the
/// uninstall. The key stays in the saved state, marked, for a reinstall.
pub fn release_for_uninstall() -> ExitCode {
    let Found::Saved {
        state: mut stored, ..
    } = read(RELEASE_READ_PATIENCE)
    else {
        info!("license: uninstalling, and there is no saved state");
        return ExitCode::SUCCESS;
    };
    let keep = |stored: &Stored| {
        if let Err(err) = store().write(stored) {
            warn!(%err, "license: uninstalling, and the state wasn't saved");
        }
    };
    let device = machine::guid()
        .map(|guid| license::device_id(&guid))
        .or_else(|| stored.device.clone());
    let (Some(key), Some(device)) = (stored.key.clone(), device) else {
        info!("license: uninstalling, and there is no key to free");
        return ExitCode::SUCCESS;
    };
    // Marked first: an answer that comes too late has still freed the spot.
    stored.uninstalled = true;
    keep(&stored);
    let url = format!("{}deactivate", api());
    let body = license::request_body(&key, &device);
    let (done, answered) = mpsc::channel();
    let asked = std::thread::Builder::new()
        .name("license-free".into())
        .spawn(move || {
            let _ = done.send(http::post_json(&url, USER_AGENT, &body));
        });
    if let Err(err) = asked {
        warn!(%err, "license: uninstalling, and this PC's spot wasn't freed");
        return ExitCode::SUCCESS;
    }
    match answered.recv_timeout(RELEASE_WITHIN) {
        Ok(Ok(response)) if license::released(response.status, &response.body) => {
            stored.token = None;
            stored.checked_ms = None;
            stored.devices = license::devices(&response.body);
            keep(&stored);
            info!("license: uninstalling; this PC's spot was freed");
        }
        Ok(Ok(response)) => info!(
            status = response.status,
            "license: uninstalling, and the site didn't say that it freed this PC's spot"
        ),
        Ok(Err(err)) => warn!(%err, "license: uninstalling, and the site wasn't reached"),
        Err(_) => warn!("license: uninstalling, and the site didn't answer in time"),
    }
    ExitCode::SUCCESS
}

/// "Release this PC": the site takes this PC off the key, and the key is
/// forgotten here. Unless the site clearly says so, the key stays.
pub fn free() -> FreeOutcome {
    let Some(key) = state().and_then(|state| state.held.stored.key.clone()) else {
        return FreeOutcome::Done;
    };
    let reply = ask("deactivate", &key);
    let Some(mut state) = state() else {
        return FreeOutcome::Offline;
    };
    let freed = state.held.free(&key, reply);
    if freed == Freed::Done {
        save(&mut state);
    }
    drop(state);
    match freed {
        Freed::Done => {
            tell();
            wake();
            FreeOutcome::Done
        }
        Freed::Offline => FreeOutcome::Offline,
        Freed::Busy => FreeOutcome::Busy,
        Freed::Unconfirmed => FreeOutcome::Unconfirmed,
    }
}

/// The daily check of a held key, and the check of a saved key whose
/// token can't be used or that is off. The key goes only when support took
/// this PC off it; then the user types a key to come back.
/// A PC that has no spot and that support didn't take off asks for one
/// again: an uninstall freed it, or another Windows account of this PC, which
/// has the same device ID (KD-161). After any other answer, or none, the key
/// stays and the site is asked again later.
fn check(key: &str) {
    let mut reply = ask("validate", key);
    let back = reply.as_ref().is_some_and(Reply::may_take_back);
    if back {
        info!("license: this PC has no spot on the key; asking for one");
        reply = ask("activate", key);
    }
    if let Some(mut state) = state()
        && state.held.settle(key, back, reply, now()) == Settled::Save
    {
        save(&mut state);
    }
    tell();
}

/// "Try again": asks the site now.
pub fn check_now() {
    let key = state().and_then(|mut state| {
        // The watcher doesn't ask too in the meantime.
        state.held.tried = Some(now().up);
        state.held.stored.key.clone()
    });
    if let Some(key) = key {
        check(&key);
    }
    wake();
}

/// What to do next. A new copy of the app reads its license from the file,
/// so none starts before the file has it: until then this waits for the
/// next save, or it would restart for ever.
fn next(now: Now) -> Next {
    let Some(mut state) = state() else {
        return Next::Wait(LONGEST_WAIT_MS);
    };
    let state = &mut *state;
    let plan = state.held.plan(
        now,
        state.unread.is_some(),
        left(Some(state.remind.0), state.remind.1),
    );
    if matches!(plan, Next::Wait(_) | Next::Remind { .. }) {
        // A key was activated meanwhile: no end is due any more.
        state.hold = Hold::default();
    }
    let next = match plan {
        restart @ (Next::End | Next::StartDock) => {
            if in_file(state) || (state.unsaved.is_none() && save(state)) {
                return restart;
            }
            // Its save may never happen, and the trial has to end.
            if matches!(restart, Next::End) && from_memory(state) {
                return Next::EndFromMemory;
            }
            info!("license: the file doesn't have this license yet; no restart until it does");
            Next::Wait(LONGEST_WAIT_MS)
        }
        next => next,
    };
    let Next::Wait(mut wait) = next else {
        return next;
    };
    if state.unsaved.is_some() {
        wait = wait.min(left(state.unsaved, SAVE_AGAIN));
    }
    if state.unread.is_some() {
        wait = wait.min(left(state.unread, READ_AGAIN));
    }
    match state.held.standing(now.ms) {
        // The last day's "tomorrow" is "today" from midnight on.
        Standing::Trial { days_left: 1, .. } => {
            wait = wait.min(license::DAY_MS - clock::shown(now.ms).rem_euclid(license::DAY_MS));
        }
        Standing::TrialEnded if state.held.gated => wait = wait.min(CLOCK_AGAIN_MS),
        _ => {}
    }
    Next::Wait(wait)
}

/// The dock's end is due: how long it still waits, because an app has the
/// whole screen (KD-282).
fn held_back() -> Option<Duration> {
    let fullscreen = cover::fullscreen_in_front();
    let mut state = state()?;
    let before = state.hold.on();
    let wait = state.hold.wait(now().up, fullscreen);
    if wait.is_some() && !before {
        info!("license: the end waits for the full-screen app");
    }
    wait
}

/// Before each step: the latest time seen, a save that waits for its next
/// try, and files that couldn't be read.
fn upkeep(now: i64) {
    let Some(mut state) = state() else {
        return;
    };
    let state = &mut *state;
    if state.unread.is_some() && left(state.unread, READ_AGAIN) == 0 {
        match read(Duration::ZERO) {
            Found::Unreadable => state.unread = Some(Instant::now()),
            found => {
                info!("license: the saved state can be read again");
                state.unread = None;
                if let Found::Saved { state: stored, .. } = found {
                    state.held.stored = stored;
                    state.held.device = prepared(&mut state.held.stored, now).0;
                    // With the dock off, it starts by itself if this license
                    // allows it.
                    state.held.rechecking = state.held.gated;
                }
                save(state);
            }
        }
    }
    observe(state, now);
    if state.unsaved.is_some() && left(state.unsaved, SAVE_AGAIN) == 0 {
        save(state);
    }
}

/// Shows the trial's reminder as Kaleo's own toast (Figma "Trial toast"
/// 687:63708), once for its day. Not over a full-screen app or while Do
/// Not Disturb is on: a toast nobody sees doesn't count, so it tries again.
fn remind(day: u32, days_left: u32, ends_ms: i64) {
    let quiet = crate::tray::current().is_some_and(|tray| tray.quiet.on);
    if quiet || cover::fullscreen_in_front() {
        if let Some(mut state) = state() {
            state.remind = (Instant::now(), REMIND_AGAIN);
        }
        info!(day, "license: the trial's reminder waits for a better time");
        return;
    }
    // A key was here once: the reminder asks for it, and sells nothing.
    let paid = state().is_some_and(|state| state.held.paid());
    let (title, text) = license::reminder_words(days_left, &ends(ends_ms, now_ms()), paid);
    let button = |label: &str, id: &str| Action {
        label: label.to_owned(),
        id: id.to_owned(),
    };
    crate::notifications::post(
        Source::Trial,
        &title,
        &text,
        if paid {
            vec![button("Enter license key", REMIND_KEY)]
        } else {
            vec![
                button("Buy a license", REMIND_BUY),
                button("Enter license key", REMIND_KEY),
            ]
        },
    );
    if let Some(mut state) = state() {
        state.held.stored.reminded_day = Some(day);
        save(&mut state);
    }
    info!(day, days_left, "license: the trial's reminder shows");
}

/// One of the reminder's buttons was pressed.
pub fn answered(app: &AppHandle, action: &str) {
    match action {
        REMIND_KEY => open(app),
        // Off this thread: the shell can take a moment.
        REMIND_BUY => {
            std::thread::spawn(|| open_link(LicenseLink::Buy));
        }
        _ => {}
    }
}

/// Ends the trial on time, or once no app has the whole screen, reminds of
/// its end, checks a held key daily, and checks a saved key whose token can't
/// be used until the site answers.
fn watcher() {
    let mut shown = view();
    loop {
        upkeep(now_ms());
        // A new day, an hour that is now today's, a clock that was set right.
        let view = view();
        if view != shown {
            shown = view;
            tell();
        }
        match next(now()) {
            Next::Check(key) => check(&key),
            Next::StartDock => {
                info!("license: the site confirmed the key; the dock starts");
                restart(false);
                return;
            }
            Next::Remind {
                day,
                days_left,
                ends_ms,
            } => remind(day, days_left, ends_ms),
            end @ (Next::End | Next::EndFromMemory) => {
                if let Some(wait) = held_back() {
                    std::thread::park_timeout(wait);
                    continue;
                }
                info!(
                    "license: no usable license (the trial is over, or the key couldn't be checked); the taskbar comes back"
                );
                restart(matches!(end, Next::EndFromMemory));
                return;
            }
            Next::Wait(ms) => {
                let ms = ms.clamp(1000, LONGEST_WAIT_MS);
                std::thread::park_timeout(Duration::from_millis(u64::try_from(ms).unwrap_or(1000)));
            }
        }
    }
}

/// Quits, which puts the taskbar back, and starts a new copy. The new
/// copy is told which process this is (`--after pid:created`), and waits
/// for it to finish quitting, taskbar back, before it shows anything: then
/// it starts the dock or, with no key, only the license window. `trial_over`
/// tells it what no file says ([`license::TRIAL_OVER_ARG`]).
fn restart(trial_over: bool) {
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(app) = APP.get() else {
        return;
    };
    // The watcher and "Start Kaleo Dock" can both ask: one new copy only.
    if ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    match std::env::current_exe() {
        Ok(exe) => {
            let mut command = std::process::Command::new(exe);
            if let Some(created) = taskbar_guard::windows::process::current_creation_time() {
                command
                    .arg(license::AFTER_ARG)
                    .arg(license::after_value(std::process::id(), created));
            } else {
                warn!("license: the new copy can't be told to wait for this one");
            }
            if trial_over {
                command.arg(license::TRIAL_OVER_ARG);
            }
            if let Err(err) = command.spawn() {
                warn!(%err, "license: no new copy; the taskbar comes back with the quit");
            }
        }
        Err(err) => warn!(%err, "license: no path to this program"),
    }
    crate::quit(app);
}

/// Opens the license window, or brings it forward.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    crate::surfaces::on_main_when_free(app, move || match handle.get_webview_window(LABEL) {
        Some(window) => come_forward(&window),
        None => create(&handle),
    });
}

/// Kaleo Dock was started again: an open license window comes to the front,
/// from behind the browser too. With no dock it is all there is to show, so
/// it opens then if it isn't there. The page puts the cursor in the key box.
pub fn started_again(app: &AppHandle) {
    if gated() || app.get_webview_window(LABEL).is_some() {
        open(app);
    }
}

/// In front, with the keyboard in the page. Before it first shows
/// (`sized`), nothing: then it comes so by itself.
fn come_forward(window: &WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    if popup::take_foreground(hwnd) {
        info!("license: the window came to the front");
    } else {
        warn!("license: Windows kept the keyboard elsewhere");
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "license: the page could not take the keyboard");
    }
}

fn create(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    // Not above every other window, as Settings isn't: a person may have to
    // look the key up in another one.
    let builder =
        crate::surfaces::builder(app, LABEL, "index.html?view=license", "Kaleo Dock license")
            .always_on_top(false)
            .focused(true);
    let hwnd = match crate::surfaces::build(builder) {
        Ok((_, hwnd)) => hwnd,
        Err(err) => {
            warn!(%err, "license: no window");
            // The menu it was chosen in kept the keyboard for it.
            crate::apps::return_keyboard();
            return;
        }
    };
    kaleo_core::win::apps::add_work_window(hwnd);
    // Other windows cover it, so it has to be found again: by a click on
    // what shows of it, and while no dock runs on Windows' own taskbar and
    // in its Alt+Tab. With the dock, that taskbar isn't there: the dock's
    // menu and a second start bring it forward.
    let kind = if gated() {
        Kind::OnTaskbar
    } else {
        Kind::Window
    };
    if let Err(err) = frameless::adopt_as(hwnd, kind) {
        warn!(%err, "license: the window may be hard to find behind others");
    }
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

/// The card's height as the page last gave it, in CSS pixels.
static CARD: AtomicU32 = AtomicU32::new(0);

/// Windows' text size changed: an open window grows or shrinks with it.
pub fn text_size_changed() {
    let height = CARD.load(Ordering::SeqCst);
    if height > 0 {
        sized(height);
    }
}

/// The page's card is `height` CSS pixels tall: the window takes that size
/// in the middle of the main screen, or as much of it as the screen has
/// (the card's middle scrolls then), its glass rounded to the card, and
/// shows with the keyboard.
pub fn sized(height: u32) {
    CARD.store(height, Ordering::SeqCst);
    let Some(app) = APP.get() else {
        return;
    };
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let Some((monitor_rect, scale)) = monitor::primary_monitor() else {
        return;
    };
    let area = monitor::work_area(monitor_rect).unwrap_or(monitor_rect);
    let margin = 2 * px(MARGIN, scale);
    let scale = crate::page_scale::on(LABEL, scale, area);
    let width = px(WIDTH, scale).min(area.width());
    let height = px(f64::from(height), scale).min(area.height() - margin);
    let size = PhysicalSize::new(
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    if let Err(err) = window.set_size(size) {
        warn!(%err, "license: not sized");
    }
    let x = area.left + (area.width() - width) / 2;
    let y = area.top + (area.height() - height) / 2;
    if let Err(err) = window.set_position(PhysicalPosition::new(x, y)) {
        warn!(%err, "license: not placed");
    }
    crate::page_scale::apply(&window);
    let first = !window.is_visible().unwrap_or(false);
    if first {
        let rect = Rect {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        crate::popup_blur::behind_license(rect, scale);
        // As Settings: on screen behind its veil first, then the blur, then
        // the shape that lifts the veil. Made before the window was on
        // screen, the blur came out black on some PCs (KD-343).
        popup::veil(hwnd);
        match window.show() {
            Ok(()) => note_shown(),
            Err(err) => warn!(%err, "license: not shown"),
        }
        popup::settle();
    }
    crate::dock::popup_blur(hwnd);
    popup::round(hwnd, width, height, px(RADIUS, scale));
    // At rest it is seen whether that blur is one (KD-371).
    crate::popup_blur::ask_window(app, hwnd, crate::popup_blur::LICENSE);
    if first {
        popup::take_foreground(hwnd);
    }
}

/// The window is on screen: keeps that it has said that the trial is over.
/// On a thread of its own, as a save can take a while.
fn note_shown() {
    let spawned = std::thread::Builder::new()
        .name("license-shown".into())
        .spawn(|| {
            if let Some(mut state) = state()
                && state.held.window_shown()
            {
                save(&mut state);
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "license: the next sign-in shows the window again");
    }
}

/// The close button: with the dock off, that quits (the taskbar is
/// already there); else the window goes.
pub fn close() {
    let Some(app) = APP.get() else {
        return;
    };
    if gated() {
        info!("license: closed with no key; Kaleo Dock quits");
        crate::quit(app);
    } else if let Some(window) = app.get_webview_window(LABEL)
        && let Err(err) = window.destroy()
    {
        warn!(%err, "license: window not closed");
    }
}

/// "Start Kaleo Dock" after activation: with the dock off, a new copy
/// starts it; else the window goes. The button only shows once the key is
/// saved, so the new copy finds it.
pub fn start_dock() {
    if gated() {
        info!("license: activated; the dock starts");
        restart(false);
    } else {
        close();
    }
}

pub fn open_link(link: LicenseLink) {
    let target = match link {
        LicenseLink::Buy => BUY,
        LicenseLink::Support => SUPPORT,
    };
    if let Err(err) = shell::open(target, None, false) {
        warn!(%err, ?link, "license: link not opened");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ActivateOutcome, Duration, Env, Held, Instant, Mutex, REMIND_AFTER_START, Refusal, STATE,
        State, Stored, gated, leave, mask, menu_label, refused, state, view,
    };

    #[test]
    fn a_refused_key_gets_the_true_reason() {
        for (refusal, outcome) in [
            (Refusal::InvalidKey, ActivateOutcome::WrongKey),
            (Refusal::Revoked, ActivateOutcome::Revoked),
            (Refusal::DeviceLimit, ActivateOutcome::DeviceLimit),
            (Refusal::RateLimited, ActivateOutcome::Busy),
            (Refusal::Unavailable, ActivateOutcome::Busy),
            (Refusal::Other(500), ActivateOutcome::Busy),
            // A Wi-Fi login page answered in the site's place.
            (Refusal::Other(200), ActivateOutcome::Offline),
        ] {
            assert_eq!(refused(refusal, false, false), outcome, "{refusal:?}");
        }
        assert_eq!(
            refused(Refusal::Revoked, true, true),
            ActivateOutcome::Refunded
        );
        // The key that is saved here worked once.
        assert_eq!(
            refused(Refusal::InvalidKey, false, true),
            ActivateOutcome::Unconfirmed
        );
    }

    /// A save on a slow disk held the UI thread for 1.7 s as the dock's menu
    /// opened: its label asked for the state that was being saved.
    #[test]
    fn a_menu_and_a_window_never_wait_for_a_save() {
        let first = State {
            held: Held::new(Stored::default(), String::new(), None, Env::Live),
            api: String::new(),
            unsaved: None,
            unread: None,
            remind: (Instant::now(), REMIND_AFTER_START),
            hold: super::Hold::default(),
            seen_ms: 0,
        };
        leave(&first);
        assert!(STATE.set(Mutex::new(first)).is_ok());
        let saving = state();
        assert!(saving.is_some());
        let (done, answered) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send((menu_label(), view().gated, gated()));
        });
        let asked = answered.recv_timeout(Duration::from_secs(10));
        assert_eq!(asked, Ok(("Enter license key", false, false)));
        // Given back, they have what it is now.
        if let Some(mut saving) = saving {
            saving.held.gated = true;
        }
        assert!(gated() && view().gated);
    }

    #[test]
    fn the_key_shows_its_ends_only() {
        assert_eq!(mask("KD-7Q4M-2XRT-9HCP-MW3B"), "KD-7Q4M-••••-••••-MW3B");
    }
}
