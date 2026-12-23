//! The free trial and the license key (docs/app-kickoff.md item 14; Figma
//! "License - first start and key" 640:46529 and "License - free trial"
//! 687:63642).
//!
//! The trial starts on the first launch, with no key, and the dock takes
//! the taskbar's place right away. When the trial ends with no key, the
//! dock doesn't start: the Windows taskbar stays, and only the license
//! window shows until a key is activated. A key is activated once with the
//! site, then checked offline against the signed token it sent, and again
//! with the site at least daily while the PC is online.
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

use std::process::ExitCode;
use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

use kaleo_core::license::store::{Found, Store};
use kaleo_core::license::{self, Answer, Claims, Devices, Env, Fresh, Refusal, Standing};
use kaleo_core::notifications::{Action, Source};
use kaleo_core::win::{apps::shell, cover, dpapi, http, machine, monitor, popup};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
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
/// After a daily check that left no usable token, the next try.
const RETRY: Duration = Duration::from_hours(1);
/// With the dock held back for a saved key, how often the site is asked
/// again while the license window is open: a network that comes back, or a
/// clock put right, is noticed within this. It is also the pause after any
/// answer that leaves no usable token, so the site is never asked without
/// one.
const RECHECK: Duration = Duration::from_secs(30);
/// After a save that failed, the next try. The site isn't asked again.
const SAVE_AGAIN: Duration = Duration::from_secs(30);
/// How long a saved state that can't be read gets at the start, before the
/// second copy counts.
const READ_PATIENCE: Duration = Duration::from_secs(3);
/// The same for the uninstaller, which waits for little.
const RELEASE_READ_PATIENCE: Duration = Duration::from_millis(500);
/// With neither file readable, how often they are tried again.
const READ_AGAIN: Duration = Duration::from_mins(1);
/// The longest the watcher sleeps: a PC that slept wakes it this late at
/// most, since its timer doesn't count the sleep.
const LONGEST_WAIT_MS: i64 = 60 * 60_000;
/// How long the uninstaller waits for the site to free this PC's spot.
const RELEASE_WITHIN: Duration = Duration::from_secs(4);
/// How long a reinstalled app whose trial is over waits for its spot back
/// before the license window opens instead of the dock.
const TAKE_BACK_WITHIN: Duration = Duration::from_secs(5);
/// The trial's reminder never shows right as the dock starts, and waits
/// for a full-screen app or Do Not Disturb to end.
const REMIND_AFTER_START: Duration = Duration::from_mins(1);
const REMIND_AGAIN: Duration = Duration::from_mins(10);
/// What the reminder's two buttons send back.
const REMIND_BUY: &str = "buy";
const REMIND_KEY: &str = "key";

/// `license.json` in the app's data folder.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Stored {
    trial_started_ms: Option<i64>,
    key: Option<String>,
    token: Option<String>,
    /// The site's last answer to a check, ms since 1970.
    checked_ms: Option<i64>,
    /// Only where Windows' machine GUID can't be read: a device ID made
    /// once on this PC.
    device: Option<String>,
    /// The latest time seen, ms since 1970: this PC's clock at its
    /// latest, or the site's time after a good check.
    high_water_ms: Option<i64>,
    /// How many PCs the key is on, as the site last said.
    devices: Option<Devices>,
    /// The app was uninstalled with this key and its spot was, or may have
    /// been, freed: the next start takes the spot back.
    uninstalled: bool,
    /// The site said this PC was taken off its key, and the key was
    /// forgotten here: the license window says so until a key is typed.
    taken_off: bool,
    /// The trial day its last reminder showed on.
    reminded_day: Option<u32>,
}

struct State {
    stored: Stored,
    device: String,
    public_key: Option<[u8; 32]>,
    api: String,
    /// The dock didn't start: the trial ended with no key, or a saved
    /// key's token ran out and the site hasn't confirmed the key yet.
    gated: bool,
    /// Gated for a saved key to check: the dock starts by itself once the
    /// site confirms it.
    rechecking: bool,
    /// The last answer (or silence) that left no usable token. Time that
    /// passed, never this PC's clock: a clock put right must not stop the
    /// tries.
    tried: Option<Instant>,
    /// What is in the way since then, for the license window.
    trouble: Option<LicenseTrouble>,
    /// The state isn't in the file: when the last save failed.
    unsaved: Option<Instant>,
    /// Neither file can be read: when they were last tried. A trial runs
    /// from memory, the license window asks for the key at every start, and
    /// nothing is written until a file can be read or a key is typed.
    unread: Option<Instant>,
    /// When the trial's reminder was last put off, and for how long.
    remind: (Instant, Duration),
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
static WATCHER: OnceLock<Thread> = OnceLock::new();

fn state() -> Option<MutexGuard<'static, State>> {
    STATE.get()?.lock().ok()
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
    match store().write(&state.stored) {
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
            found.key == state.stored.key
                && found.token == state.stored.token
                && found.trial_started_ms == state.stored.trial_started_ms
        }
        Found::Nothing | Found::Unreadable => false,
    }
}

/// Whether the trial that just ended is one no file knows, so a new copy
/// has to be told ([`license::TRIAL_OVER_ARG`]). Never with a key here or in
/// a file: that is only safe to restart with once it is saved.
fn from_memory(state: &State) -> bool {
    state.stored.key.is_none() && !matches!(read(Duration::ZERO), Found::Saved { .. })
}

/// What is left of `pause` since `at`, in ms; 0 when it is over or never
/// began.
fn left(at: Option<Instant>, pause: Duration) -> i64 {
    at.map_or(0, |at| {
        i64::try_from(pause.saturating_sub(at.elapsed()).as_millis()).unwrap_or(i64::MAX)
    })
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

/// The time to judge the trial and the token by (`license::judged_now`).
fn judged(state: &State, now: i64) -> i64 {
    license::judged_now(now, state.stored.high_water_ms)
}

/// Moves the latest time seen up to `now`; saves when it moved. A save
/// that already waits for its next try takes it along.
fn observe(state: &mut State, now: i64) {
    let high = license::raise_high_water(state.stored.high_water_ms, now);
    if state.stored.high_water_ms != Some(high) {
        state.stored.high_water_ms = Some(high);
        if state.unsaved.is_none() {
            save(state);
        }
    }
}

fn verify(state: &State, token: &str, at: i64) -> Option<Claims> {
    let public_key = state.public_key.as_ref()?;
    license::verify(token, public_key, &state.device, ENV, at / 1000).ok()
}

fn claims(state: &State, now: i64) -> Option<Claims> {
    verify(state, state.stored.token.as_deref()?, judged(state, now))
}

fn standing(state: &State, now: i64) -> Standing {
    let at = judged(state, now);
    license::standing_with_key(
        claims(state, now).is_some(),
        state.stored.key.is_some(),
        license::trial_start(state.stored.trial_started_ms, at),
        at,
    )
}

/// Brings a state that was read, or a new one, up to `now`: the latest
/// time seen, the trial's start and this PC's device ID. Returns the
/// device ID, and whether the state changed.
fn prepare(stored: &mut Stored, now: i64) -> (String, bool) {
    let before = stored.clone();
    stored.high_water_ms = Some(license::raise_high_water(stored.high_water_ms, now));
    let start = license::trial_start(
        stored.trial_started_ms,
        license::judged_now(now, stored.high_water_ms),
    );
    match stored.trial_started_ms {
        None => info!("license: the free trial starts today"),
        Some(saved) if saved != start => {
            warn!("license: the trial's start was in the future; it counts from now");
        }
        Some(_) => {}
    }
    stored.trial_started_ms = Some(start);
    let device = if let Some(guid) = machine::guid() {
        license::device_id(&guid)
    } else if let Some(device) = stored.device.clone() {
        device
    } else {
        let device = license::device_id(&format!("{now}/{}", std::process::id()));
        stored.device = Some(device.clone());
        warn!("license: no machine GUID; this PC has a device ID of its own");
        device
    };
    let changed = *stored != before;
    (device, changed)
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
    let (device, changed) = prepare(&mut stored, now);
    let public_key = public_key();
    if public_key.is_none() {
        warn!("license: this build has no public key, so it can't activate a key");
    }
    if ENV == Env::Sandbox {
        info!("license: a build for testing; it takes sandbox tokens only, never live ones");
    }
    let mut state = State {
        stored,
        device,
        public_key,
        api: api(),
        gated: false,
        rechecking: false,
        tried: None,
        trouble: None,
        unsaved: None,
        unread,
        remind: (Instant::now(), REMIND_AFTER_START),
    };
    if rewrite || changed {
        save(&mut state);
    }
    let mut standing = standing(&state, now);
    state.gated = matches!(standing, Standing::TrialEnded | Standing::KeyToCheck);
    state.rechecking = standing == Standing::KeyToCheck;
    let back = state
        .stored
        .key
        .clone()
        .filter(|_| state.gated && state.stored.uninstalled);
    let _ = STATE.set(Mutex::new(state));
    if let Some(key) = back {
        standing = taken_back(key).unwrap_or(standing);
    }
    match standing {
        Standing::Licensed => info!("license: active on this PC"),
        Standing::Trial { day, .. } => info!(day, "license: free trial"),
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
    let standing = standing(&state, now_ms());
    state.gated = matches!(standing, Standing::TrialEnded | Standing::KeyToCheck);
    state.rechecking = standing == Standing::KeyToCheck;
    Some(standing)
}

/// Whether the dock stays off: the trial ended with no key, or a saved
/// key waits for the site.
pub fn gated() -> bool {
    state().is_some_and(|state| state.gated)
}

/// Keeps the app's handle and starts the watcher: with the dock running
/// it ends the trial on time and checks the key daily; with the dock held
/// back for a saved key, it checks that key until the site answers. With
/// the dock off, or with license files that can't be read, the license
/// window opens. Returns whether the dock stays off.
pub fn start(app: &AppHandle) -> bool {
    let _ = APP.set(app.clone());
    let gated = gated();
    if gated || state().is_some_and(|state| state.unread.is_some()) {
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
    gated
}

/// The dock menu's entry: the key while the trial runs, else the license.
pub fn menu_label() -> &'static str {
    if state().is_some_and(|state| {
        matches!(
            standing(&state, now_ms()),
            Standing::Licensed | Standing::KeyToCheck
        )
    }) {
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
    let held = claims(state, now);
    let (standing, day, days_left) = match standing(state, now) {
        Standing::Licensed => (LicenseStanding::Licensed, 0, 0),
        Standing::Trial { day, days_left, .. } => (LicenseStanding::Trial, day, days_left),
        Standing::TrialEnded => (LicenseStanding::Ended, license::TRIAL_DAYS, 0),
        Standing::KeyToCheck => (LicenseStanding::Check, 0, 0),
    };
    let shown_key = held.is_some() || standing == LicenseStanding::Check;
    LicenseView {
        standing,
        day,
        days_left,
        key_hint: state.stored.key.as_deref().filter(|_| shown_key).map(mask),
        max: held.map_or(0, |claims| claims.max),
        devices: state.stored.devices.map(|devices| LicenseDevices {
            used: devices.used,
            max: devices.max,
        }),
        gated: state.gated,
        trouble: trouble(state),
    }
}

/// What the license window has to say about the key.
fn trouble(state: &State) -> Option<LicenseTrouble> {
    if state.unread.is_some() {
        return Some(LicenseTrouble::Unreadable);
    }
    if state.stored.key.is_none() {
        return state.stored.taken_off.then_some(LicenseTrouble::TakenOff);
    }
    if state.unsaved.is_some() {
        return Some(LicenseTrouble::NotSaved);
    }
    state.trouble
}

pub fn view() -> LicenseView {
    state().map_or_else(LicenseView::default, |state| view_of(&state, now_ms()))
}

fn tell() {
    let Some(app) = APP.get() else {
        return;
    };
    if let Err(err) = LicenseChanged(view()).emit(app) {
        warn!(%err, "license: the window wasn't told");
    }
}

/// What the site said to one request.
struct Reply {
    answer: Answer,
    /// How many PCs the key is on, when the site said.
    devices: Option<Devices>,
    /// The site's time, from its `Date` header, ms since 1970.
    server_ms: Option<i64>,
}

/// Sends `key` and the device ID to the site's `action`.
fn ask(action: &str, key: &str) -> Option<Reply> {
    let (api, device) = {
        let state = state()?;
        (state.api.clone(), state.device.clone())
    };
    let url = format!("{api}{action}");
    match http::post_json(&url, USER_AGENT, &license::request_body(key, &device)) {
        Ok(response) => Some(Reply {
            answer: license::answer(response.status, &response.body),
            devices: license::devices(&response.body),
            server_ms: response.date.as_deref().and_then(license::http_date_ms),
        }),
        Err(err) => {
            warn!(%err, action, "license: the site wasn't reached");
            None
        }
    }
}

/// Judges a token the site just sent. A good token's site time becomes the
/// latest time seen, even if it is earlier: a clock that was once set far
/// ahead can't lock the PC for good.
fn take_token(state: &mut State, token: &str, server_ms: Option<i64>, now: i64) -> Fresh {
    let Some(public_key) = state.public_key.as_ref() else {
        return Fresh::Bad(license::TokenError::Signature);
    };
    let high = state.stored.high_water_ms;
    let fresh = license::judge_fresh(token, public_key, &state.device, ENV, now, high, server_ms);
    if matches!(fresh, Fresh::Good(_)) && server_ms.is_some() {
        state.stored.high_water_ms = server_ms;
    }
    fresh
}

/// An answer, or none, that left no usable token: the next try waits, and
/// the license window says what is in the way.
fn stuck(state: &mut State, trouble: Option<LicenseTrouble>) {
    state.tried = Some(Instant::now());
    state.trouble = trouble;
}

fn refused(refusal: Refusal) -> ActivateOutcome {
    match refusal {
        Refusal::DeviceLimit => ActivateOutcome::DeviceLimit,
        Refusal::Revoked => ActivateOutcome::Refunded,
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
    if state().is_none_or(|state| state.public_key.is_none()) {
        warn!("license: this build can't check a key");
        return ActivateOutcome::Offline;
    }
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
                state.stored.devices = reply.devices;
                save(&mut state);
                drop(state);
                tell();
            }
            return refused(refusal);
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
    let now = now_ms();
    let fresh = take_token(state, &token, server_ms, now);
    if let Fresh::Bad(err) = &fresh {
        warn!(%err, "license: the site's token didn't check out");
        return ActivateOutcome::WrongKey;
    }
    state.stored.key = Some(key);
    state.stored.token = Some(token);
    state.stored.devices = devices;
    state.stored.uninstalled = false;
    state.stored.taken_off = false;
    // Typed by the user: from here on the files are this key's.
    state.unread = None;
    let outcome = if let Fresh::Good(claims) = fresh {
        info!(max = claims.max, "license: activated on this PC");
        state.stored.checked_ms = Some(now);
        state.tried = None;
        state.trouble = None;
        ActivateOutcome::Done
    } else {
        warn!("license: activated, but this PC's clock is wrong by the site's time");
        stuck(state, Some(LicenseTrouble::ClockWrong));
        ActivateOutcome::ClockWrong
    };
    let saved = save(state);
    let outcome = if saved {
        outcome
    } else {
        ActivateOutcome::NotSaved
    };
    // Done, the user presses "Start Kaleo Dock"; else it starts by itself.
    state.rechecking = state.gated && outcome != ActivateOutcome::Done;
    outcome
}

fn wake() {
    if let Some(watcher) = WATCHER.get() {
        watcher.unpark();
    }
}

fn forget(state: &mut State, taken_off: bool) {
    state.stored.key = None;
    state.stored.token = None;
    state.stored.checked_ms = None;
    state.stored.uninstalled = false;
    state.stored.taken_off = taken_off;
    state.tried = None;
    state.trouble = None;
    save(state);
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
        Ok(Ok(response)) => match license::answer(response.status, &response.body) {
            Answer::Token(_) | Answer::Done => {
                stored.token = None;
                stored.checked_ms = None;
                stored.devices = license::devices(&response.body);
                keep(&stored);
                info!("license: uninstalling; this PC's spot was freed");
            }
            Answer::Refused(refusal) => {
                info!(
                    ?refusal,
                    "license: uninstalling, and the site freed no spot"
                );
            }
        },
        Ok(Err(err)) => warn!(%err, "license: uninstalling, and the site wasn't reached"),
        Err(_) => warn!("license: uninstalling, and the site didn't answer in time"),
    }
    ExitCode::SUCCESS
}

/// "Release this PC": the site takes this PC off the key, and the key is
/// forgotten here. If the site can't say so now, the key stays.
pub fn free() -> FreeOutcome {
    let Some(key) = state().and_then(|state| state.stored.key.clone()) else {
        return FreeOutcome::Done;
    };
    let Some(reply) = ask("deactivate", &key) else {
        return FreeOutcome::Offline;
    };
    match reply.answer {
        Answer::Token(_) | Answer::Done => {}
        // The site doesn't have this PC on the key: nothing to free there.
        Answer::Refused(refusal) if refusal.ends_license() => {}
        Answer::Refused(refusal) => {
            info!(?refusal, "license: the site didn't free this PC");
            return if refusal.from_elsewhere() {
                FreeOutcome::Offline
            } else {
                FreeOutcome::Busy
            };
        }
    }
    if let Some(mut state) = state() {
        // What's left on the key, to show once this PC is off it.
        state.stored.devices = reply.devices;
        forget(&mut state, false);
    }
    info!("license: this PC was freed from the key");
    tell();
    wake();
    FreeOutcome::Done
}

/// The daily check of a held key, and the check of a saved key whose
/// token can't be used. The key goes only when the site revoked it, doesn't
/// know it, or took this PC off it; then the user types a key to come back.
/// Only a key our own uninstaller marked is activated again by itself: that
/// takes back the spot the uninstall freed. After any other answer, or
/// none, the key stays and the site is asked again later.
fn check(key: &str) {
    let back = state().is_some_and(|state| state.stored.uninstalled);
    let reply = ask(if back { "activate" } else { "validate" }, key);
    if let Some(mut state) = state() {
        settle(&mut state, key, back, reply, now_ms());
    }
    tell();
}

/// "Try again": asks the site now.
pub fn check_now() {
    let key = state().and_then(|mut state| {
        // The watcher doesn't ask too in the meantime.
        state.tried = Some(Instant::now());
        state.stored.key.clone()
    });
    if let Some(key) = key {
        check(&key);
    }
    wake();
}

/// Takes the site's answer to a check of `key`. Every answer that leaves
/// no usable token goes through [`stuck`], so the next one waits.
fn settle(state: &mut State, key: &str, back: bool, reply: Option<Reply>, now: i64) {
    if state.stored.key.as_deref() != Some(key) {
        info!("license: another key was typed meanwhile; this answer doesn't count");
        return;
    }
    let Some(reply) = reply else {
        stuck(state, Some(LicenseTrouble::Offline));
        return;
    };
    state.stored.devices = reply.devices.or(state.stored.devices);
    match reply.answer {
        Answer::Refused(Refusal::NotActivated) if !back => {
            info!("license: this PC was taken off the key; the key is forgotten here");
            forget(state, true);
        }
        Answer::Refused(refusal @ (Refusal::Revoked | Refusal::InvalidKey)) => {
            info!(?refusal, "license: the site turned the key off");
            state.stored.devices = reply.devices;
            forget(state, false);
        }
        Answer::Refused(refusal) => {
            info!(
                ?refusal,
                "license: the site didn't confirm the key; asking again later"
            );
            let full = refusal == Refusal::DeviceLimit;
            stuck(state, full.then_some(LicenseTrouble::DeviceLimit));
        }
        Answer::Token(token) => match take_token(state, &token, reply.server_ms, now) {
            Fresh::Good(_) => {
                if back {
                    info!("license: reinstalled; this PC has its spot back");
                }
                state.stored.token = Some(token);
                state.stored.uninstalled = false;
                confirmed(state, now);
            }
            Fresh::ClockWrong => {
                warn!("license: this PC's clock is wrong by the site's time; asking again later");
                stuck(state, Some(LicenseTrouble::ClockWrong));
            }
            Fresh::Bad(err) => {
                warn!(%err, "license: the site's new token didn't check out; asking again later");
                stuck(state, None);
            }
        },
        // An activation always comes with a token, and a check without one
        // is worth no more than the token already here.
        Answer::Done if !back && claims(state, now).is_some() => confirmed(state, now),
        Answer::Done => {
            warn!("license: the site sent no token; asking again later");
            stuck(state, None);
        }
    }
}

fn confirmed(state: &mut State, now: i64) {
    state.stored.checked_ms = Some(now);
    state.tried = None;
    state.trouble = None;
    save(state);
}

/// What the watcher does next, and how long it waits first.
enum Next {
    Check(String),
    /// The trial's reminder, on its day `day`.
    Remind {
        day: u32,
        days_left: u32,
    },
    End,
    /// The same for a trial that no file knows.
    EndFromMemory,
    /// A saved key the dock was held back for checked out.
    StartDock,
    Wait(i64),
}

/// What to do next. A new copy of the app reads its license from the file,
/// so none starts before the file has it: until then this waits for the
/// next save, or it would restart for ever.
fn next(now: i64) -> Next {
    let Some(mut state) = state() else {
        return Next::Wait(LONGEST_WAIT_MS);
    };
    let state = &mut *state;
    let next = match plan(state, now) {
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
    Next::Wait(wait)
}

/// Before each step: the latest time seen, a save that waits for its next
/// try, and files that couldn't be read. Returns whether what the license
/// window shows changed.
fn upkeep(now: i64) -> bool {
    let Some(mut state) = state() else {
        return false;
    };
    let state = &mut *state;
    let before = view_of(state, now);
    if state.unread.is_some() && left(state.unread, READ_AGAIN) == 0 {
        match read(Duration::ZERO) {
            Found::Unreadable => state.unread = Some(Instant::now()),
            found => {
                info!("license: the saved state can be read again");
                state.unread = None;
                if let Found::Saved { state: stored, .. } = found {
                    state.stored = stored;
                    state.device = prepare(&mut state.stored, now).0;
                    // With the dock off, it starts by itself if this license
                    // allows it.
                    state.rechecking = state.gated;
                }
                save(state);
            }
        }
    }
    observe(state, now);
    if state.unsaved.is_some() && left(state.unsaved, SAVE_AGAIN) == 0 {
        save(state);
    }
    view_of(state, now) != before
}

fn plan(state: &State, now: i64) -> Next {
    let key = state.stored.key.clone();
    let retry = left(state.tried, RETRY);
    match standing(state, now) {
        // With the dock off, the window waits for a key.
        Standing::TrialEnded if state.gated => Next::Wait(LONGEST_WAIT_MS),
        Standing::TrialEnded => Next::End,
        Standing::KeyToCheck => match key {
            Some(key) => plan_key_check(key, state.gated, state.tried.map(|tried| tried.elapsed())),
            None => Next::Wait(LONGEST_WAIT_MS),
        },
        // A trial: the files can be read again, and theirs still runs.
        Standing::Trial { .. } | Standing::Licensed if state.gated && state.rechecking => {
            Next::StartDock
        }
        Standing::Trial {
            day,
            days_left,
            ends_ms,
        } => {
            let at = judged(state, now);
            let ends = ends_ms - at;
            // A saved key whose token can't be used is checked during the
            // trial too, so it never runs into the trial's end.
            if let Some(key) = key {
                return if retry > 0 {
                    Next::Wait(ends.min(retry))
                } else {
                    Next::Check(key)
                };
            }
            // With the files unreadable these are no known trial's days: the
            // key in them may be a paid one.
            if state.unread.is_none() && license::reminder_due(day, state.stored.reminded_day) {
                let (since, pause) = state.remind;
                return match left(Some(since), pause) {
                    0 => Next::Remind { day, days_left },
                    wait => Next::Wait(wait.min(ends)),
                };
            }
            let start = license::trial_start(state.stored.trial_started_ms, at);
            Next::Wait(
                license::next_reminder_ms(start, day).map_or(ends, |next| (next - at).min(ends)),
            )
        }
        Standing::Licensed => {
            let due =
                state.stored.uninstalled || license::revalidate_due(state.stored.checked_ms, now);
            let Some(key) = key else {
                return Next::Wait(LONGEST_WAIT_MS);
            };
            if due && retry == 0 {
                return Next::Check(key);
            }
            // Never sooner than a retry: a check that can't be made yet
            // must not spin the watcher.
            let check = if due {
                retry
            } else {
                state.stored.checked_ms.unwrap_or(now) + license::REVALIDATE_MS - now
            };
            let expires = claims(state, now).map_or(i64::MAX, |claims| {
                claims
                    .exp
                    .saturating_mul(1000)
                    .saturating_sub(judged(state, now))
            });
            Next::Wait(check.min(expires))
        }
    }
}

/// A saved key whose token can't be used, `since_tried` the last answer
/// that didn't help. Held back, the dock waits while the site is asked
/// every [`RECHECK`]. Running, the site is asked once straight away; if
/// that doesn't help, the app restarts into the license window, which
/// keeps asking.
fn plan_key_check(key: String, gated: bool, since_tried: Option<Duration>) -> Next {
    match since_tried.map(|since| RECHECK.saturating_sub(since)) {
        Some(left) if !left.is_zero() && gated => {
            Next::Wait(i64::try_from(left.as_millis()).unwrap_or(LONGEST_WAIT_MS))
        }
        Some(left) if !left.is_zero() => Next::End,
        _ => Next::Check(key),
    }
}

/// Shows the trial's reminder as Kaleo's own toast (Figma "Trial toast"
/// 687:63708), once for its day. Not over a full-screen app or while Do
/// Not Disturb is on: a toast nobody sees doesn't count, so it tries again.
fn remind(day: u32, days_left: u32) {
    let quiet = crate::tray::current().is_some_and(|tray| tray.quiet.on);
    if quiet || cover::shell_sees_fullscreen() {
        if let Some(mut state) = state() {
            state.remind = (Instant::now(), REMIND_AGAIN);
        }
        info!(day, "license: the trial's reminder waits for a better time");
        return;
    }
    let (title, text) = license::reminder_words(days_left);
    let button = |label: &str, id: &str| Action {
        label: label.to_owned(),
        id: id.to_owned(),
    };
    crate::notifications::post(
        Source::Trial,
        &title,
        text,
        vec![
            button("Buy a license", REMIND_BUY),
            button("Enter license key", REMIND_KEY),
        ],
    );
    if let Some(mut state) = state() {
        state.stored.reminded_day = Some(day);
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

/// Ends the trial on time, reminds of its end, checks a held key daily, and checks a saved key
/// whose token can't be used until the site answers.
fn watcher() {
    loop {
        if upkeep(now_ms()) {
            tell();
        }
        match next(now_ms()) {
            Next::Check(key) => check(&key),
            Next::StartDock => {
                info!("license: the site confirmed the key; the dock starts");
                restart(false);
                return;
            }
            Next::Remind { day, days_left } => remind(day, days_left),
            end @ (Next::End | Next::EndFromMemory) => {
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
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Ok(hwnd) = window.hwnd() {
            popup::take_foreground(hwnd);
        }
        return;
    }
    let handle = app.clone();
    crate::surfaces::on_main_when_free(app, move || create(&handle));
}

fn create(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    let builder =
        crate::surfaces::builder(app, LABEL, "index.html?view=license", "Kaleo Dock license")
            .focused(true);
    if let Err(err) = crate::surfaces::build(builder) {
        warn!(%err, "license: no window");
    }
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

/// The page drew its card `height` CSS pixels tall: the window takes that
/// size in the middle of the main screen, its glass rounded to the card,
/// and shows with the keyboard.
pub fn sized(height: u32) {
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
    let width = px(WIDTH, scale);
    let height = px(f64::from(height), scale);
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
    popup::round(hwnd, width, height, px(RADIUS, scale));
    popup::blur_behind(hwnd);
    let first = !window.is_visible().unwrap_or(false);
    if first {
        if let Err(err) = window.show() {
            warn!(%err, "license: not shown");
        }
        popup::take_foreground(hwnd);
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
    use super::{ActivateOutcome, Duration, Next, RECHECK, RETRY, Refusal};
    use super::{mask, plan_key_check, refused};

    #[test]
    fn a_refused_key_gets_the_true_reason() {
        for (refusal, outcome) in [
            (Refusal::InvalidKey, ActivateOutcome::WrongKey),
            (Refusal::Revoked, ActivateOutcome::Refunded),
            (Refusal::DeviceLimit, ActivateOutcome::DeviceLimit),
            (Refusal::RateLimited, ActivateOutcome::Busy),
            (Refusal::Unavailable, ActivateOutcome::Busy),
            (Refusal::Other(500), ActivateOutcome::Busy),
            // A Wi-Fi login page answered in the site's place.
            (Refusal::Other(200), ActivateOutcome::Offline),
        ] {
            assert_eq!(refused(refusal), outcome, "{refusal:?}");
        }
    }

    #[test]
    fn a_key_to_check_is_asked_for_straight_away_then_again_while_held_back() {
        let plan = |gated: bool, since: Option<Duration>| {
            plan_key_check("KD-AAAA-BBBB-CCCC-DDDD".to_owned(), gated, since)
        };
        let ago = |seconds: u64| Some(Duration::from_secs(seconds));
        assert!(matches!(plan(true, None), Next::Check(_)));
        assert!(matches!(plan(true, ago(10)), Next::Wait(20_000)));
        assert!(matches!(plan(true, Some(RECHECK)), Next::Check(_)));
        // Running: asked once; if that didn't help, into the window.
        assert!(matches!(plan(false, None), Next::Check(_)));
        assert!(matches!(plan(false, ago(1)), Next::End));
        // A failed daily check long ago doesn't skip the first try.
        assert!(matches!(plan(false, Some(RETRY)), Next::Check(_)));
    }

    #[test]
    fn the_key_shows_its_ends_only() {
        assert_eq!(mask("KD-7Q4M-2XRT-9HCP-MW3B"), "KD-7Q4M-••••-••••-MW3B");
    }
}
