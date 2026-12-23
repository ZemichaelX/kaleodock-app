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
//! The state (`license.json`) is protected for the Windows user (DPAPI),
//! so it isn't a text file to edit. The trial and a token's expiry are
//! judged by the latest time this PC has seen, so setting the clock back
//! doesn't stretch them; a good check with the site sets that time to the
//! site's own.
//!
//! Release builds take "live" tokens only. A build with the
//! `license-sandbox` feature, made for testing activation end to end
//! before launch and never released, takes "sandbox" tokens only.

use std::process::ExitCode;
use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::Thread;
use std::time::Duration;

use kaleo_core::license::{self, Answer, Claims, Devices, Env, Refusal, Standing};
use kaleo_core::notifications::{Action, Source};
use kaleo_core::win::{apps::shell, cover, dpapi, http, machine, monitor, popup};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{
    ActivateOutcome, LicenseChanged, LicenseDevices, LicenseLink, LicenseStanding, LicenseView,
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
/// After a daily check that didn't reach the site, the next try.
const RETRY_MS: i64 = 60 * 60_000;
/// With the dock held back for a saved key whose token ran out, how often
/// the site is asked again while the license window is open: a network
/// that comes back is noticed within this.
const RECHECK_MS: i64 = 30_000;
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
const REMIND_AFTER_START_MS: i64 = 60_000;
const REMIND_AGAIN_MS: i64 = 10 * 60_000;
/// The same as on the license window (`PRICE`, src/license/LicenseWindow.tsx).
const PRICE: &str = "$6.99";
/// What the reminder's two buttons send back.
const REMIND_BUY: &str = "buy";
const REMIND_KEY: &str = "key";

/// `license.json` in the app's data folder.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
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
    /// The last daily check that didn't reach the site.
    tried_ms: Option<i64>,
    /// No reminder of the trial before this time.
    remind_from_ms: i64,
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

fn path() -> std::path::PathBuf {
    taskbar_guard::paths::data_dir().join("license.json")
}

/// Writes the state protected for this user. Never plain: if Windows
/// can't protect it, it isn't saved.
fn save(stored: &Stored) {
    let Ok(json) = serde_json::to_vec(stored) else {
        return;
    };
    let bytes = match dpapi::protect(&json) {
        Ok(bytes) => bytes,
        Err(err) => {
            warn!(%err, "license: not protected, so not saved");
            return;
        }
    };
    if let Err(err) = taskbar_guard::atomic::write(&path(), &bytes) {
        warn!(%err, "license: not saved");
    }
}

/// The saved state, and whether it must be written back: a file from
/// before the state was protected (plain JSON) is read once and saved
/// protected. A file that can't be unprotected or read counts as none,
/// as if it had been deleted.
fn read() -> (Stored, bool) {
    let Ok(bytes) = std::fs::read(path()) else {
        return (Stored::default(), false);
    };
    if let Ok(json) = dpapi::unprotect(&bytes) {
        if let Ok(stored) = serde_json::from_slice(&json) {
            return (stored, false);
        }
    } else if let Ok(stored) = serde_json::from_slice::<Stored>(&bytes) {
        info!("license: the saved state was plain; it is protected now");
        return (stored, true);
    }
    warn!("license: the saved state can't be read; it counts as none");
    (Stored::default(), false)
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

/// Moves the latest time seen up to `now`; saves when it moved.
fn observe(state: &mut State, now: i64) {
    let high = license::raise_high_water(state.stored.high_water_ms, now);
    if state.stored.high_water_ms != Some(high) {
        state.stored.high_water_ms = Some(high);
        save(&state.stored);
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

/// Reads the trial and the key, and starts the trial on the first launch.
/// Returns whether the dock may start: `false` once the trial is over
/// with no key.
pub fn load() -> bool {
    let now = now_ms();
    let (mut stored, mut changed) = read();
    let high = license::raise_high_water(stored.high_water_ms, now);
    if stored.high_water_ms != Some(high) {
        stored.high_water_ms = Some(high);
        changed = true;
    }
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
    if stored.trial_started_ms != Some(start) {
        stored.trial_started_ms = Some(start);
        changed = true;
    }
    let device = if let Some(guid) = machine::guid() {
        license::device_id(&guid)
    } else if let Some(device) = stored.device.clone() {
        device
    } else {
        let device = license::device_id(&format!("{now}/{}", std::process::id()));
        stored.device = Some(device.clone());
        changed = true;
        warn!("license: no machine GUID; this PC has a device ID of its own");
        device
    };
    if changed {
        save(&stored);
    }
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
        tried_ms: None,
        remind_from_ms: now + REMIND_AFTER_START_MS,
    };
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
/// the dock off, the license window opens. Returns whether the dock stays
/// off.
pub fn start(app: &AppHandle) -> bool {
    let _ = APP.set(app.clone());
    let gated = gated();
    if gated {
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
        unreached: state.tried_ms.is_some(),
    }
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

/// Checks a token the site just sent, judged by the site's time when it
/// gave one. A good token's site time becomes the latest time seen, even
/// if it is earlier: a clock that was once set far ahead can't lock the
/// PC for good.
fn take_token(state: &mut State, token: &str, server_ms: Option<i64>, now: i64) -> Option<Claims> {
    let high = server_ms.or(state.stored.high_water_ms);
    let claims = verify(state, token, license::judged_now(now, high))?;
    if server_ms.is_some() {
        state.stored.high_water_ms = server_ms;
    }
    Some(claims)
}

fn refused(refusal: Refusal) -> ActivateOutcome {
    match refusal {
        Refusal::DeviceLimit => ActivateOutcome::DeviceLimit,
        Refusal::InvalidRequest
        | Refusal::InvalidKey
        | Refusal::NotActivated
        | Refusal::Revoked => ActivateOutcome::WrongKey,
        Refusal::RateLimited | Refusal::Unavailable | Refusal::Other(_) => ActivateOutcome::Offline,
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
            return ActivateOutcome::Offline;
        }
        Answer::Refused(refusal) => {
            info!(?refusal, "license: the site refused the key");
            if reply.devices.is_some()
                && let Some(mut state) = state()
            {
                state.stored.devices = reply.devices;
                save(&state.stored);
                drop(state);
                tell();
            }
            return refused(refusal);
        }
    };
    let now = now_ms();
    {
        let Some(mut state) = state() else {
            return ActivateOutcome::Offline;
        };
        let Some(claims) = take_token(&mut state, &token, reply.server_ms, now) else {
            warn!("license: the site's token didn't check out");
            return ActivateOutcome::WrongKey;
        };
        info!(max = claims.max, "license: activated on this PC");
        state.stored.key = Some(key);
        state.stored.token = Some(token);
        state.stored.checked_ms = Some(now);
        state.stored.devices = reply.devices;
        state.stored.uninstalled = false;
        save(&state.stored);
    }
    tell();
    if let Some(watcher) = WATCHER.get() {
        watcher.unpark();
    }
    ActivateOutcome::Done
}

fn forget(state: &mut State) {
    state.stored.key = None;
    state.stored.token = None;
    state.stored.checked_ms = None;
    state.stored.uninstalled = false;
    save(&state.stored);
}

/// `kaleo-dock.exe --release-license`, run by the uninstaller once the dock
/// is closed and the taskbar is back: the site takes this PC off its key.
/// Best effort: with no key nothing goes online, and a site that doesn't
/// answer within [`RELEASE_WITHIN`] changes nothing. It never fails the
/// uninstall. The key stays in the saved state, marked, for a reinstall.
pub fn release_for_uninstall() -> ExitCode {
    let (mut stored, _) = read();
    let device = machine::guid()
        .map(|guid| license::device_id(&guid))
        .or_else(|| stored.device.clone());
    let (Some(key), Some(device)) = (stored.key.clone(), device) else {
        info!("license: uninstalling, and there is no key to free");
        return ExitCode::SUCCESS;
    };
    // Marked first: an answer that comes too late has still freed the spot.
    stored.uninstalled = true;
    save(&stored);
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
                save(&stored);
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

/// "Free this PC": the site takes this PC off the key, and the key is
/// forgotten here. `false` when the site wasn't reached: the key stays.
pub fn free() -> bool {
    let Some(key) = state().and_then(|state| state.stored.key.clone()) else {
        return true;
    };
    let Some(reply) = ask("deactivate", &key) else {
        return false;
    };
    let freed = match reply.answer {
        Answer::Token(_) | Answer::Done => true,
        // The site doesn't have this PC on the key: nothing to free there.
        Answer::Refused(refusal) => refusal.ends_license(),
    };
    if !freed {
        return false;
    }
    if let Some(mut state) = state() {
        // What's left on the key, to show once this PC is off it.
        state.stored.devices = reply.devices;
        forget(&mut state);
    }
    info!("license: this PC was freed from the key");
    tell();
    if let Some(watcher) = WATCHER.get() {
        watcher.unpark();
    }
    true
}

/// The daily check of a held key, and the check of a saved key whose
/// token can't be used. Only the site's `revoked` or `invalid_key` makes
/// the key go. A key the site no longer has on this PC, or whose answer
/// leaves no usable token, is activated again on this PC; so is the key of
/// a reinstalled app, whose spot the uninstall freed. A site that can't be
/// reached changes nothing; it is asked again later.
fn check(key: &str) {
    let back = state().is_some_and(|state| state.stored.uninstalled);
    let reply = ask(if back { "activate" } else { "validate" }, key);
    if settle(reply, now_ms()) && !back {
        info!("license: the key isn't usable on this PC as it stands; activating it again");
        let reply = ask("activate", key);
        let _ = settle(reply, now_ms());
    }
    tell();
}

/// Takes the site's answer to a check. Returns whether to activate the key
/// again on this PC.
fn settle(reply: Option<Reply>, now: i64) -> bool {
    let Some(mut state) = state() else {
        return false;
    };
    let back = state.stored.uninstalled;
    let Some(reply) = reply else {
        state.tried_ms = Some(now);
        return false;
    };
    match reply.answer {
        Answer::Refused(Refusal::NotActivated) => true,
        Answer::Refused(refusal) if refusal.ends_key() => {
            info!(?refusal, "license: the site turned the key off");
            state.stored.devices = reply.devices;
            forget(&mut state);
            false
        }
        Answer::Refused(refusal) => {
            info!(
                ?refusal,
                "license: the site didn't confirm the key; asking again later"
            );
            state.stored.devices = reply.devices.or(state.stored.devices);
            state.tried_ms = Some(now);
            false
        }
        // An activation always comes with a token.
        Answer::Done if back => {
            state.tried_ms = Some(now);
            false
        }
        Answer::Done => {
            state.stored.checked_ms = Some(now);
            state.stored.devices = reply.devices.or(state.stored.devices);
            state.tried_ms = None;
            save(&state.stored);
            claims(&state, now).is_none()
        }
        Answer::Token(token) => {
            if take_token(&mut state, &token, reply.server_ms, now).is_some() {
                state.stored.token = Some(token);
                if back {
                    state.stored.uninstalled = false;
                    info!("license: reinstalled; this PC has its spot back");
                }
            } else {
                warn!("license: the site's new token didn't check out; the old one stays");
            }
            state.stored.checked_ms = Some(now);
            state.stored.devices = reply.devices.or(state.stored.devices);
            // Still marked: this PC's spot isn't back, so it tries again,
            // but not at once.
            state.tried_ms = state.stored.uninstalled.then_some(now);
            save(&state.stored);
            claims(&state, now).is_none()
        }
    }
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
    /// A saved key the dock was held back for checked out.
    StartDock,
    Wait(i64),
}

fn next(now: i64) -> Next {
    let Some(mut state) = state() else {
        return Next::Wait(LONGEST_WAIT_MS);
    };
    observe(&mut state, now);
    if state.stored.uninstalled
        && state.tried_ms.is_none_or(|tried| tried + RETRY_MS <= now)
        && let Some(key) = state.stored.key.clone()
    {
        return Next::Check(key);
    }
    match standing(&state, now) {
        // With the dock off, the window waits for a key.
        Standing::TrialEnded if state.gated => Next::Wait(LONGEST_WAIT_MS),
        Standing::TrialEnded => Next::End,
        Standing::KeyToCheck => {
            let Some(key) = state.stored.key.clone() else {
                return Next::Wait(LONGEST_WAIT_MS);
            };
            let tried = state.tried_ms;
            plan_key_check(key, state.gated, tried, now)
        }
        Standing::Licensed if state.gated && state.rechecking => Next::StartDock,
        Standing::Trial {
            day,
            days_left,
            ends_ms,
        } => {
            let at = judged(&state, now);
            let ends = ends_ms - at;
            // A saved key whose token can't be used is checked during the
            // trial too, so it never runs into the trial's end.
            if let Some(key) = state.stored.key.clone() {
                return match state.tried_ms.map(|tried| tried + RETRY_MS) {
                    Some(retry) if retry > now => Next::Wait(ends.min(retry - now)),
                    _ => Next::Check(key),
                };
            }
            if license::reminder_due(day, state.stored.reminded_day) {
                let wait = state.remind_from_ms - now;
                if wait <= 0 {
                    return Next::Remind { day, days_left };
                }
                return Next::Wait(wait.min(ends));
            }
            let start = license::trial_start(state.stored.trial_started_ms, at);
            Next::Wait(
                license::next_reminder_ms(start, day).map_or(ends, |next| (next - at).min(ends)),
            )
        }
        Standing::Licensed => {
            let retry = state.tried_ms.map(|tried| tried + RETRY_MS);
            let due = license::revalidate_due(state.stored.checked_ms, now)
                && retry.is_none_or(|retry| retry <= now);
            let Some(key) = state.stored.key.clone() else {
                return Next::Wait(LONGEST_WAIT_MS);
            };
            if due {
                return Next::Check(key);
            }
            // Never sooner than a retry: a check that can't be made yet
            // must not spin the watcher.
            let at = retry
                .unwrap_or_else(|| state.stored.checked_ms.unwrap_or(now) + license::REVALIDATE_MS);
            let expires = claims(&state, now).map_or(i64::MAX, |claims| {
                claims
                    .exp
                    .saturating_mul(1000)
                    .saturating_sub(judged(&state, now) - now)
            });
            Next::Wait(at.min(expires) - now)
        }
    }
}

/// Shows the trial's reminder as Kaleo's own toast (Figma "Trial toast"
/// 687:63708), once for its day. Not over a full-screen app or while Do
/// Not Disturb is on: a toast nobody sees doesn't count, so it tries again.
fn remind(day: u32, days_left: u32) {
    let quiet = crate::tray::current().is_some_and(|tray| tray.quiet.on);
    if quiet || cover::shell_sees_fullscreen() {
        if let Some(mut state) = state() {
            state.remind_from_ms = now_ms() + REMIND_AGAIN_MS;
        }
        info!(day, "license: the trial's reminder waits for a better time");
        return;
    }
    let (title, text) = license::reminder_words(days_left);
    let button = |label: String, id: &str| Action {
        label,
        id: id.to_owned(),
    };
    crate::notifications::post(
        Source::Trial,
        &title,
        text,
        vec![
            button(format!("Buy, {PRICE}"), REMIND_BUY),
            button("Enter key".to_owned(), REMIND_KEY),
        ],
    );
    if let Some(mut state) = state() {
        state.stored.reminded_day = Some(day);
        save(&state.stored);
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

/// A saved key whose token can't be used. Held back, the dock waits while
/// the site is asked every [`RECHECK_MS`]. Running, the site is asked once
/// straight away; if it can't be reached, the app restarts into the
/// license window, which keeps asking.
fn plan_key_check(key: String, gated: bool, tried_ms: Option<i64>, now: i64) -> Next {
    match tried_ms {
        Some(tried) if gated && tried + RECHECK_MS > now => Next::Wait(tried + RECHECK_MS - now),
        Some(tried) if !gated && now - tried < RECHECK_MS => Next::End,
        _ => Next::Check(key),
    }
}

/// Ends the trial on time, reminds of its end, checks a held key daily, and checks a saved key
/// whose token can't be used until the site answers.
fn watcher() {
    loop {
        match next(now_ms()) {
            Next::Check(key) => check(&key),
            Next::StartDock => {
                info!("license: the site confirmed the key; the dock starts");
                restart();
                return;
            }
            Next::Remind { day, days_left } => remind(day, days_left),
            Next::End => {
                info!(
                    "license: no usable license (the trial is over, or the key couldn't be checked); the taskbar comes back"
                );
                restart();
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
/// it starts the dock or, with no key, only the license window.
fn restart() {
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
/// starts it; else the window goes.
pub fn start_dock() {
    if gated() {
        info!("license: activated; the dock starts");
        restart();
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
    use super::{Next, RECHECK_MS, RETRY_MS, mask, plan_key_check};

    #[test]
    fn a_key_to_check_is_asked_for_straight_away_then_again_while_held_back() {
        let key = || "KD-AAAA-BBBB-CCCC-DDDD".to_owned();
        assert!(matches!(
            plan_key_check(key(), true, None, 0),
            Next::Check(_)
        ));
        assert!(matches!(
            plan_key_check(key(), true, Some(0), 10_000),
            Next::Wait(20_000)
        ));
        assert!(matches!(
            plan_key_check(key(), true, Some(0), RECHECK_MS),
            Next::Check(_)
        ));
        // Running: asked once; if the site wasn't reached, into the window.
        assert!(matches!(
            plan_key_check(key(), false, None, 0),
            Next::Check(_)
        ));
        assert!(matches!(
            plan_key_check(key(), false, Some(0), 1_000),
            Next::End
        ));
        // A failed daily check long ago doesn't skip the first try.
        assert!(matches!(
            plan_key_check(key(), false, Some(0), RETRY_MS),
            Next::Check(_)
        ));
    }

    #[test]
    fn the_key_shows_its_ends_only() {
        assert_eq!(mask("KD-7Q4M-2XRT-9HCP-MW3B"), "KD-7Q4M-••••-••••-MW3B");
    }
}
