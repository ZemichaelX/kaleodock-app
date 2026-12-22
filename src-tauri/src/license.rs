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
//! The key and the token are never logged.

use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread::Thread;
use std::time::Duration;

use kaleo_core::license::{self, Answer, Claims, Refusal, Standing};
use kaleo_core::win::{apps::shell, http, machine, monitor, popup};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{ActivateOutcome, LicenseChanged, LicenseLink, LicenseStanding, LicenseView};

pub const LABEL: &str = "license";
const API: &str = "https://kaleodock.com/api/license/";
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
/// The longest the watcher sleeps: a PC that slept wakes it this late at
/// most, since its timer doesn't count the sleep.
const LONGEST_WAIT_MS: i64 = 60 * 60_000;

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
}

struct State {
    stored: Stored,
    device: String,
    public_key: Option<[u8; 32]>,
    api: String,
    /// The trial ended with no key, so the dock didn't start.
    gated: bool,
    /// The last daily check that didn't reach the site.
    tried_ms: Option<i64>,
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

fn save(stored: &Stored) {
    let Ok(bytes) = serde_json::to_vec_pretty(stored) else {
        return;
    };
    if let Err(err) = taskbar_guard::atomic::write(&path(), &bytes) {
        warn!(%err, "license: not saved");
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

fn api() -> String {
    #[cfg(feature = "bench")]
    if let Ok(api) = std::env::var("KALEO_BENCH_LICENSE_API") {
        return api;
    }
    API.to_owned()
}

fn claims(state: &State, now: i64) -> Option<Claims> {
    let token = state.stored.token.as_deref()?;
    let public_key = state.public_key.as_ref()?;
    license::verify(token, public_key, &state.device, now / 1000).ok()
}

fn standing(state: &State, now: i64) -> Standing {
    license::standing(
        claims(state, now).is_some(),
        state.stored.trial_started_ms.unwrap_or(now),
        now,
    )
}

/// Reads the trial and the key, and starts the trial on the first launch.
/// Returns whether the dock may start: `false` once the trial is over
/// with no key.
pub fn load() -> bool {
    let now = now_ms();
    let mut stored: Stored = std::fs::read(path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut changed = false;
    if stored.trial_started_ms.is_none() {
        stored.trial_started_ms = Some(now);
        changed = true;
        info!("license: the free trial starts today");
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
    let mut state = State {
        stored,
        device,
        public_key,
        api: api(),
        gated: false,
        tried_ms: None,
    };
    let standing = standing(&state, now);
    state.gated = standing == Standing::TrialEnded;
    match standing {
        Standing::Licensed => info!("license: active on this PC"),
        Standing::Trial { day, .. } => info!(day, "license: free trial"),
        Standing::TrialEnded => {
            info!(
                "license: the trial is over with no key; the taskbar stays and the license window opens"
            );
        }
    }
    let gated = state.gated;
    let _ = STATE.set(Mutex::new(state));
    !gated
}

/// Whether the dock stays off: the trial ended with no key.
pub fn gated() -> bool {
    state().is_some_and(|state| state.gated)
}

/// Keeps the app's handle; with the dock running, starts the watcher
/// that ends the trial on time and checks the key daily. Returns whether
/// the dock stays off.
pub fn start(app: &AppHandle) -> bool {
    let _ = APP.set(app.clone());
    if gated() {
        open(app);
        return true;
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
    false
}

/// The dock menu's entry: the key while the trial runs, else the license.
pub fn menu_label() -> &'static str {
    if state().is_some_and(|state| standing(&state, now_ms()) == Standing::Licensed) {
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
    };
    LicenseView {
        standing,
        day,
        days_left,
        key_hint: held.as_ref().and(state.stored.key.as_deref()).map(mask),
        max: held.map_or(0, |claims| claims.max),
        gated: state.gated,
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

/// Sends `key` and the device ID to the site's `action`.
fn ask(action: &str, key: &str) -> Option<Answer> {
    let (api, device) = {
        let state = state()?;
        (state.api.clone(), state.device.clone())
    };
    let url = format!("{api}{action}");
    match http::post_json(&url, USER_AGENT, &license::request_body(key, &device)) {
        Ok(response) => Some(license::answer(response.status, &response.body)),
        Err(err) => {
            warn!(%err, action, "license: the site wasn't reached");
            None
        }
    }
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
    let token = match ask("activate", &key) {
        None => return ActivateOutcome::Offline,
        Some(Answer::Token(token)) => token,
        Some(Answer::Done) => {
            warn!("license: the site activated with no token");
            return ActivateOutcome::Offline;
        }
        Some(Answer::Refused(refusal)) => {
            info!(?refusal, "license: the site refused the key");
            return refused(refusal);
        }
    };
    let now = now_ms();
    {
        let Some(mut state) = state() else {
            return ActivateOutcome::Offline;
        };
        let Some(public_key) = state.public_key else {
            return ActivateOutcome::Offline;
        };
        match license::verify(&token, &public_key, &state.device, now / 1000) {
            Ok(claims) => info!(max = claims.max, "license: activated on this PC"),
            Err(err) => {
                warn!(%err, "license: the site's token didn't check out");
                return ActivateOutcome::WrongKey;
            }
        }
        state.stored.key = Some(key);
        state.stored.token = Some(token);
        state.stored.checked_ms = Some(now);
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
    save(&state.stored);
}

/// "Free this PC": the site takes this PC off the key, and the key is
/// forgotten here. `false` when the site wasn't reached: the key stays.
pub fn free() -> bool {
    let Some(key) = state().and_then(|state| state.stored.key.clone()) else {
        return true;
    };
    let freed = match ask("deactivate", &key) {
        None => false,
        Some(Answer::Token(_) | Answer::Done) => true,
        // The site doesn't have this PC on the key: nothing to free there.
        Some(Answer::Refused(refusal)) => refusal.ends_license(),
    };
    if !freed {
        return false;
    }
    if let Some(mut state) = state() {
        forget(&mut state);
    }
    info!("license: this PC was freed from the key");
    tell();
    if let Some(watcher) = WATCHER.get() {
        watcher.unpark();
    }
    true
}

/// The daily check of a held key. A key the site turned off is
/// forgotten; a site that can't be reached changes nothing.
fn check(key: &str) {
    let answer = ask("validate", key);
    let now = now_ms();
    let Some(mut state) = state() else {
        return;
    };
    match answer {
        None
        | Some(Answer::Refused(Refusal::RateLimited | Refusal::Unavailable | Refusal::Other(_))) => {
            state.tried_ms = Some(now);
        }
        Some(Answer::Done) => {
            state.stored.checked_ms = Some(now);
            state.tried_ms = None;
            save(&state.stored);
        }
        Some(Answer::Token(token)) => {
            let good = state.public_key.is_some_and(|public_key| {
                license::verify(&token, &public_key, &state.device, now / 1000).is_ok()
            });
            if good {
                state.stored.token = Some(token);
            } else {
                warn!("license: the site's new token didn't check out; the old one stays");
            }
            state.stored.checked_ms = Some(now);
            state.tried_ms = None;
            save(&state.stored);
        }
        Some(Answer::Refused(refusal)) => {
            if refusal.ends_license() {
                info!(?refusal, "license: the site turned the key off on this PC");
                forget(&mut state);
            } else {
                state.tried_ms = Some(now);
            }
        }
    }
    drop(state);
    tell();
}

/// What the watcher does next, and how long it waits first.
enum Next {
    Check(String),
    End,
    Wait(i64),
}

fn next(now: i64) -> Next {
    let Some(state) = state() else {
        return Next::Wait(LONGEST_WAIT_MS);
    };
    match standing(&state, now) {
        Standing::TrialEnded => Next::End,
        Standing::Trial { ends_ms, .. } => Next::Wait(ends_ms - now),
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
            let expires =
                claims(&state, now).map_or(i64::MAX, |claims| claims.exp.saturating_mul(1000));
            Next::Wait(at.min(expires) - now)
        }
    }
}

/// Ends the trial on time, and checks a held key daily.
fn watcher() {
    loop {
        match next(now_ms()) {
            Next::Check(key) => check(&key),
            Next::End => {
                info!("license: the trial is over with no key; the taskbar comes back");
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

/// Quits, which puts the taskbar back, and starts a new copy: it waits
/// for this one to end, then starts the dock or, with no key, only the
/// license window.
fn restart() {
    let Some(app) = APP.get() else {
        return;
    };
    match std::env::current_exe() {
        Ok(exe) => {
            if let Err(err) = std::process::Command::new(exe).spawn() {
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
    let _ = app.run_on_main_thread(move || create(&handle));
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
    use super::mask;

    #[test]
    fn the_key_shows_its_ends_only() {
        assert_eq!(mask("KD-7Q4M-2XRT-9HCP-LW3B"), "KD-7Q4M-••••-••••-LW3B");
    }
}
