//! License and trial: key input, the signed activation token, the site's
//! answers and where the trial stands. Pure logic, no network and no
//! Windows calls; the app does the requests and the storage.
//!
//! The site's code is the contract (docs/decisions.md; kaleodock-site,
//! `src/lib/server/license.ts`). A token is `body.signature`: `body` is
//! base64url of the JSON of [`Claims`], and `signature` is base64url of the
//! Ed25519 signature of the `body` TEXT, as JWS does
//! (`sign(null, Buffer.from(body))`). base64url is written without
//! padding. `dev` is the hash of the device ID ([`device_hash`]): the site
//! keeps only the hash. `crates/core/tests/license-vector.json`, made by
//! `scripts/license-vector.mjs` the site's way, checks both.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;
use ed25519_dalek::{Signature, VerifyingKey};

pub mod held;
pub mod store;

/// Length of the free trial.
pub const TRIAL_DAYS: u32 = 7;
/// One day in milliseconds.
pub const DAY_MS: i64 = 86_400_000;
/// Re-validate when the last good check is older than this.
pub const REVALIDATE_MS: i64 = DAY_MS;
/// How far behind the latest time seen the clock may be before the latest
/// time counts instead (a clock set back). Small corrections pass.
pub const CLOCK_MARGIN_MS: i64 = 10 * 60_000;
/// The characters a key is made of, as the site has them: no 0, 1, I, L,
/// O or U, so nothing can be misread.
pub const KEY_ALPHABET: &str = "23456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Characters in a key after "KD", dashes left out.
const KEY_CHARS: usize = 16;
/// The only token version this build reads.
const TOKEN_VERSION: u32 = 1;
/// Salt for [`device_id`], so the ID is ours alone.
const DEVICE_SALT: &str = "kaleo-dock/device/v1:";
/// What the site puts before the device ID it hashes for `dev`.
const DEVICE_HASH_PREFIX: &str = "device:";

/// `KD-7Q4M-2XRT-9HCP-MW3B` from what the user typed or pasted.
///
/// Trims, drops spaces, upper-cases and puts the dashes back: 16 key
/// characters ([`KEY_ALPHABET`]), with or without the "KD" prefix and the
/// dashes. Dashes from word processors count as dashes, invisible marks that
/// a mail or a web page copies along are left out, and full-width letters
/// (as a Japanese or Chinese keyboard types them) count as the plain ones
/// (KD-169). None when it can't
/// be a key, which includes any 0, 1, I, L, O or U: the site has no such
/// key.
pub fn normalise_key(text: &str) -> Option<String> {
    let mut chars = String::with_capacity(KEY_CHARS + 2);
    for c in text.chars().map(plain) {
        if c.is_whitespace() || is_dash(c) || is_invisible(c) {
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        chars.push(c.to_ascii_uppercase());
    }
    let body = match chars.len() {
        KEY_CHARS => chars.as_str(),
        n if n == KEY_CHARS + 2 => chars.strip_prefix("KD")?,
        _ => return None,
    };
    if !body.chars().all(|c| KEY_ALPHABET.contains(c)) {
        return None;
    }
    let mut key = String::from("KD");
    for (i, c) in body.chars().enumerate() {
        if i % 4 == 0 {
            key.push('-');
        }
        key.push(c);
    }
    Some(key)
}

/// A full-width character (U+FF01 to U+FF5E) as its ASCII one.
fn plain(c: char) -> char {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
        _ => c,
    }
}

/// Characters that show nothing: control characters, the soft hyphen, the
/// marks for writing direction and joining, the byte order mark and the
/// variation selectors.
fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{180b}'..='\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
        )
}

/// ASCII hyphen-minus and the Unicode hyphens and dashes (U+2010 to U+2015,
/// U+2212) that pasted text brings along.
fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')
}

/// The site's store a token comes from. Real keys are "live"; the site's
/// previews sell test keys from Paddle's sandbox, "sandbox".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Env {
    Live,
    Sandbox,
}

impl Env {
    /// As the token's `env` has it.
    pub fn as_str(self) -> &'static str {
        match self {
            Env::Live => "live",
            Env::Sandbox => "sandbox",
        }
    }
}

/// What a signed activation token says.
///
/// `iat` and `exp` are Unix time in seconds, as in a JWT.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Claims {
    /// Token format version. This build reads 1.
    pub v: u32,
    /// License ID on the site.
    pub lic: String,
    /// [`device_hash`] of the device ID the token was issued to.
    pub dev: String,
    /// Store environment: "live", or "sandbox" for test keys.
    pub env: String,
    /// Devices allowed on the key.
    pub max: u32,
    /// Issued at, Unix seconds.
    pub iat: i64,
    /// Expires at, Unix seconds.
    pub exp: i64,
}

/// Why a token was not accepted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("token is not two base64url parts")]
    Malformed,
    #[error("signature does not match")]
    Signature,
    #[error("unknown token version")]
    Version,
    #[error("token is for another PC")]
    Device,
    #[error("token is for another store")]
    Store,
    #[error("token has expired")]
    Expired,
}

/// Checks a token offline and returns what it says.
///
/// The signature must cover the first part's base64url text exactly as
/// received (JWS style), not the JSON it decodes to. Then: `v` is 1, `dev`
/// is [`device_hash`] of `device_id`, `env` is `env` and `now_s` (Unix
/// seconds) is before `exp`.
pub fn verify(
    token: &str,
    public_key: &[u8; 32],
    device_id: &str,
    env: Env,
    now_s: i64,
) -> Result<Claims, TokenError> {
    let mut parts = token.trim().split('.');
    let (Some(payload_b64), Some(sig_b64), None) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(TokenError::Malformed);
    };
    let payload = decode(payload_b64).ok_or(TokenError::Malformed)?;
    let sig_bytes = decode(sig_b64).ok_or(TokenError::Malformed)?;
    let sig = Signature::from_slice(&sig_bytes).map_err(|_| TokenError::Malformed)?;
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| TokenError::Signature)?;
    key.verify_strict(payload_b64.as_bytes(), &sig)
        .map_err(|_| TokenError::Signature)?;

    let version: VersionOnly =
        serde_json::from_slice(&payload).map_err(|_| TokenError::Malformed)?;
    if version.v != TOKEN_VERSION {
        return Err(TokenError::Version);
    }
    let claims: Claims = serde_json::from_slice(&payload).map_err(|_| TokenError::Malformed)?;
    if claims.dev != device_hash(device_id) {
        return Err(TokenError::Device);
    }
    if claims.env != env.as_str() {
        return Err(TokenError::Store);
    }
    if now_s >= claims.exp {
        return Err(TokenError::Expired);
    }
    Ok(claims)
}

/// What a token the site just sent is good for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fresh {
    Good(Claims),
    /// Good by the site's own time, or just made with no site time given,
    /// and expired by this PC's clock: the clock is wrong, not the key.
    ClockWrong,
    Bad(TokenError),
}

/// Judges a token the site just sent, at `server_ms`, the site's time from
/// its `Date` header, when it gave one. `now_ms` is this PC's clock and
/// `high_water_ms` the latest time seen, which counts only without the
/// site's time: a clock that was once set far ahead can't lock the PC for
/// good.
pub fn judge_fresh(
    token: &str,
    public_key: &[u8; 32],
    device_id: &str,
    env: Env,
    now_ms: i64,
    high_water_ms: Option<i64>,
    server_ms: Option<i64>,
) -> Fresh {
    let at = |ms: i64| verify(token, public_key, device_id, env, ms.div_euclid(1000));
    match at(judged_now(now_ms, server_ms.or(high_water_ms))) {
        Ok(claims) => Fresh::Good(claims),
        Err(TokenError::Expired) if server_ms.is_none_or(|ms| at(ms).is_ok()) => Fresh::ClockWrong,
        Err(err) => Fresh::Bad(err),
    }
}

/// Just the version, read before the rest so a newer shape says so.
#[derive(serde::Deserialize)]
struct VersionOnly {
    v: u32,
}

/// base64url, with or without padding. None for empty or bad input.
fn decode(part: &str) -> Option<Vec<u8>> {
    if part.is_empty() {
        return None;
    }
    URL_SAFE_NO_PAD_INDIFFERENT.decode(part).ok()
}

/// What comes before the 32 bytes of an Ed25519 key in the usual file form
/// (SPKI, DER).
const SPKI: &[u8] = &[
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

/// The site's public key as the owner supplies it, to bytes. Both forms he
/// can have it in: the 32 bytes in base64url, as the site's
/// `/api/license/public-key` gives it, and the "PUBLIC" line of the command
/// that makes the pair, which is the file form in ordinary base64. None
/// unless it is a usable Ed25519 key.
pub fn public_key(text: &str) -> Option<[u8; 32]> {
    let url_safe = text.trim().replace('+', "-").replace('/', "_");
    let bytes = decode(&url_safe)?;
    let bytes: [u8; 32] = bytes.strip_prefix(SPKI).unwrap_or(&bytes).try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()?;
    Some(bytes)
}

/// Builds a token the way the site does: base64url of the claims' JSON,
/// then Ed25519 over that text, `body.signature` without padding.
#[cfg(any(test, feature = "signing"))]
pub fn sign(payload: &Claims, secret: &[u8; 32]) -> String {
    let json = serde_json::json!({
        "v": payload.v,
        "lic": payload.lic,
        "dev": payload.dev,
        "env": payload.env,
        "max": payload.max,
        "iat": payload.iat,
        "exp": payload.exp,
    });
    sign_bytes(json.to_string().as_bytes(), secret)
}

/// Signs any payload bytes the site's way; [`sign`] and the tests use it.
#[cfg(any(test, feature = "signing"))]
fn sign_bytes(payload: &[u8], secret: &[u8; 32]) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ed25519_dalek::{Signer as _, SigningKey};
    let body = URL_SAFE_NO_PAD.encode(payload);
    let sig = SigningKey::from_bytes(secret).sign(body.as_bytes());
    format!("{body}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// How many PCs a key is on, out of how many it allows, as the site says
/// with its answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Devices {
    pub used: u32,
    pub max: u32,
}

/// The `devices` of a site answer, success or refusal: `{"devices":
/// {"used": 2, "max": 3}}`. None when the body has none, or a `max` of 0.
pub fn devices(body: &str) -> Option<Devices> {
    #[derive(serde::Deserialize)]
    struct Body {
        devices: Option<Devices>,
    }
    let devices = serde_json::from_str::<Body>(body).ok()?.devices?;
    (devices.max > 0).then_some(devices)
}

/// Why the site said no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// 400 `invalid_request`.
    InvalidRequest,
    /// 404 `invalid_key`: no such key.
    InvalidKey,
    /// 404 `not_activated`: this PC is not on the key.
    NotActivated,
    /// 403 `revoked`: turned off, by a refund or a disputed payment.
    Revoked,
    /// 409 `device_limit`: the key is on 3 PCs already.
    DeviceLimit,
    /// 429 `rate_limited`.
    RateLimited,
    /// 503 `unavailable`.
    Unavailable,
    /// Any other status, or a 403 or 404 without the site's error code.
    Other(u16),
}

impl Refusal {
    /// Whether something in between answered in the site's place: a Wi-Fi
    /// login page, or a network that sends every request elsewhere. Any
    /// other status is the server's own, busy or broken as it may be.
    pub fn from_elsewhere(self) -> bool {
        matches!(self, Refusal::Other(..400 | 511))
    }

    fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "invalid_request" => Refusal::InvalidRequest,
            "invalid_key" => Refusal::InvalidKey,
            "not_activated" => Refusal::NotActivated,
            "revoked" => Refusal::Revoked,
            "device_limit" => Refusal::DeviceLimit,
            "rate_limited" => Refusal::RateLimited,
            "unavailable" => Refusal::Unavailable,
            _ => return None,
        })
    }

    /// Only statuses that can't end a license map without a code: a proxy
    /// or captive portal can send a bare 403 or 404 too.
    fn from_status(status: u16) -> Self {
        match status {
            400 => Refusal::InvalidRequest,
            409 => Refusal::DeviceLimit,
            429 => Refusal::RateLimited,
            503 => Refusal::Unavailable,
            other => Refusal::Other(other),
        }
    }
}

/// What one site request came back with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A new activation token to verify and store.
    Token(String),
    /// Accepted, no new token (deactivate, or validate with nothing new).
    Done,
    /// The site said no.
    Refused(Refusal),
}

/// One site answer from status and body.
///
/// 2xx with `{"token": "..."}` is [`Answer::Token`]; 2xx with another JSON
/// object or an empty body is [`Answer::Done`]. A 2xx body that is not JSON
/// (a captive portal's page) is `Refused(Other(status))`, so it never
/// counts as a good check. Error statuses map by the body's
/// `{"error": "<code>"}` first, then by status. A license-ending refusal
/// needs the code: a bare 403 or 404 is `Other`. Never panics.
pub fn answer(status: u16, body: &str) -> Answer {
    #[derive(serde::Deserialize)]
    struct Body {
        token: Option<serde_json::Value>,
        error: Option<serde_json::Value>,
    }
    let parsed = serde_json::from_str::<Body>(body).ok();
    if (200..300).contains(&status) {
        return match parsed {
            Some(Body {
                token: Some(serde_json::Value::String(token)),
                ..
            }) if !token.trim().is_empty() => Answer::Token(token.trim().to_owned()),
            Some(_) => Answer::Done,
            None if body.trim().is_empty() => Answer::Done,
            None => Answer::Refused(Refusal::Other(status)),
        };
    }
    let coded = parsed
        .and_then(|b| b.error)
        .and_then(|e| e.as_str().and_then(Refusal::from_code));
    Answer::Refused(coded.unwrap_or_else(|| Refusal::from_status(status)))
}

/// Whether the site's answer to a deactivation says that this PC has no
/// spot on the key: a success with `released`, `true` when it had one until
/// now and `false` when it had none. A success without it says nothing.
pub fn released(status: u16, body: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Body {
        ok: Option<bool>,
        released: Option<bool>,
    }
    (200..300).contains(&status)
        && serde_json::from_str::<Body>(body)
            .is_ok_and(|body| body.ok != Some(false) && body.released.is_some())
}

/// Whether the site says that the key is off because it was refunded:
/// `{"error":"revoked","reason":"refund"}`. `revoked` alone can be a disputed
/// payment too, and nobody is told of a refund they never got.
pub fn refunded(body: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Body {
        error: String,
        reason: String,
    }
    serde_json::from_str::<Body>(body)
        .is_ok_and(|body| body.error == "revoked" && body.reason == "refund")
}

/// Whether the site says that support took this PC off the key:
/// `{"error":"not_activated","reason":"support"}`. `not_activated` alone can
/// be another Windows account of this PC that released it: they share the
/// device ID (KD-161).
pub fn taken_off_by_support(body: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Body {
        error: String,
        reason: String,
    }
    serde_json::from_str::<Body>(body)
        .is_ok_and(|body| body.error == "not_activated" && body.reason == "support")
}

/// The JSON body the site takes: `{"key": key, "deviceId": device}`,
/// nothing else.
pub fn request_body(key: &str, device: &str) -> String {
    format!(
        r#"{{"key":{},"deviceId":{}}}"#,
        serde_json::Value::from(key),
        serde_json::Value::from(device)
    )
}

/// Where this PC stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A verified, unexpired token is held.
    Licensed,
    /// In the free trial. `day` is 1 to 7; `days_left` counts the hours
    /// left in days, rounded up: 7 at the start, 2 with 48 hours left, 1 in
    /// the last 24 (KD-288). `ends_ms` is when it ends.
    Trial {
        day: u32,
        days_left: u32,
        ends_ms: i64,
    },
    /// The trial is over and no key is active.
    TrialEnded,
    /// The trial is over and a key is saved, but its token can't be used
    /// (it ran out after 30 days offline, or it isn't this PC's): the key
    /// must be checked with the site, never taken for "the trial ended".
    /// Only the site's word ends it ([`held`]).
    KeyToCheck,
}

/// [`standing`], with a saved key: past the trial, a key whose token can't
/// be used is [`Standing::KeyToCheck`], not [`Standing::TrialEnded`].
#[must_use]
pub fn standing_with_key(
    token_good: bool,
    key_saved: bool,
    trial_started_ms: i64,
    now_ms: i64,
) -> Standing {
    match standing(token_good, trial_started_ms, now_ms) {
        Standing::TrialEnded if key_saved => Standing::KeyToCheck,
        other => other,
    }
}

/// Where this PC stands. `licensed`: a verified, unexpired token is held.
/// The trial runs 7 x 24 h from `trial_started_ms`, the first launch. A
/// clock set back before the start counts as day 1; the end never moves.
pub fn standing(licensed: bool, trial_started_ms: i64, now_ms: i64) -> Standing {
    if licensed {
        return Standing::Licensed;
    }
    let ends_ms = trial_started_ms.saturating_add(i64::from(TRIAL_DAYS).saturating_mul(DAY_MS));
    if now_ms >= ends_ms {
        return Standing::TrialEnded;
    }
    let elapsed = now_ms.saturating_sub(trial_started_ms).max(0);
    let day = u32::try_from(elapsed / DAY_MS)
        .unwrap_or(TRIAL_DAYS)
        .saturating_add(1)
        .clamp(1, TRIAL_DAYS);
    Standing::Trial {
        day,
        days_left: TRIAL_DAYS + 1 - day,
        ends_ms,
    }
}

/// The trial days with a reminder (Figma "Trial toast" 687:63708): day 6
/// starts with 48 hours left, and day 7 is the last (KD-288).
const REMIND_ON: [u32; 2] = [6, 7];

/// Whether day `day` of the trial has a reminder that hasn't shown yet.
/// `reminded` is the trial day the last one showed on.
pub fn reminder_due(day: u32, reminded: Option<u32>) -> bool {
    REMIND_ON
        .into_iter()
        .rfind(|on| *on <= day)
        .is_some_and(|on| reminded.is_none_or(|last| last < on))
}

/// When the trial's next day starts, after day `day`, in its own days of
/// 24 h from its start. After the last day that is the trial's end.
pub fn next_day_ms(trial_started_ms: i64, day: u32) -> i64 {
    trial_started_ms.saturating_add(i64::from(day.min(TRIAL_DAYS)).saturating_mul(DAY_MS))
}

/// The hour the trial ends, by the PC's own clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ends {
    /// "today at 18:40" or "tomorrow at 10:42"; `None` on any other day.
    pub soon: Option<String>,
    /// "Friday at 10:42": what still holds when it is read the next day.
    pub on: String,
}

/// [`Ends`] from two moments as the PC's clock shows them, ms since the
/// start of 1970 there.
pub fn ends(now_shown_ms: i64, ends_shown_ms: i64, hour12: bool) -> Ends {
    const WEEKDAYS: [&str; 7] = [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ];
    let day = ends_shown_ms.div_euclid(DAY_MS);
    let minute = u16::try_from(ends_shown_ms.rem_euclid(DAY_MS) / 60_000).unwrap_or(0);
    let time = crate::moments::clock_text(minute, hour12);
    // The first day of 1970 was a Thursday.
    let weekday = usize::try_from(day.rem_euclid(7))
        .ok()
        .and_then(|at| WEEKDAYS.get(at))
        .unwrap_or(&WEEKDAYS[0]);
    Ends {
        soon: match day - now_shown_ms.div_euclid(DAY_MS) {
            0 => Some(format!("today at {time}")),
            1 => Some(format!("tomorrow at {time}")),
            _ => None,
        },
        on: format!("{weekday} at {time}"),
    }
}

/// What the reminder says: its title and its text. A PC that has held a
/// key (`paid`) is asked for a key, never told to buy one. The text names the
/// weekday, since the bell's list still has the reminder the next day.
pub fn reminder_words(days_left: u32, ends: &Ends, paid: bool) -> (String, String) {
    let title = match (&ends.soon, days_left) {
        (Some(soon), 0 | 1) => format!("Your free trial ends {soon}"),
        (None, 0 | 1) => "1 day left in your free trial".to_owned(),
        (_, more) => format!("{more} days left in your free trial"),
    };
    let how = if paid { "Enter" } else { "Buy" };
    let text = format!(
        "Every feature keeps working until {}. {how} a key to keep the dock.",
        ends.on
    );
    (title, text)
}

/// Whether to re-validate now: never checked, the last good check is a day
/// old or more, or it is in the future (the clock moved back).
pub fn revalidate_due(last_check_ms: Option<i64>, now_ms: i64) -> bool {
    match last_check_ms {
        None => true,
        Some(last) => last > now_ms || now_ms.saturating_sub(last) >= REVALIDATE_MS,
    }
}

/// Anonymous device ID from a machine-unique string (the app passes
/// Windows' MachineGuid): the first 32 lowercase hex characters of
/// SHA-256("kaleo-dock/device/v1:" + machine). The machine string can't be
/// read back from it.
pub fn device_id(machine: &str) -> String {
    use sha2::{Digest as _, Sha256};
    let hash = Sha256::new()
        .chain_update(DEVICE_SALT)
        .chain_update(machine)
        .finalize();
    hex(hash.get(..16).unwrap_or_default())
}

/// What the site keeps of a device ID, and what a token's `dev` holds:
/// lowercase hex SHA-256 of "device:" + the device ID the app sent.
pub fn device_hash(device_id: &str) -> String {
    use sha2::{Digest as _, Sha256};
    let hash = Sha256::new()
        .chain_update(DEVICE_HASH_PREFIX)
        .chain_update(device_id)
        .finalize();
    hex(&hash)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The time the trial and a token's `exp` are judged by: `now_ms`, or, if
/// the clock was set back more than [`CLOCK_MARGIN_MS`] behind the latest
/// time seen (`high_water_ms`), that time less the margin.
pub fn judged_now(now_ms: i64, high_water_ms: Option<i64>) -> i64 {
    high_water_ms.map_or(now_ms, |high| {
        now_ms.max(high.saturating_sub(CLOCK_MARGIN_MS))
    })
}

/// The latest time seen, after seeing `now_ms`: it only moves forward.
/// (Only the site's own time, after a good check, may move it back.)
pub fn raise_high_water(high_water_ms: Option<i64>, now_ms: i64) -> i64 {
    high_water_ms.map_or(now_ms, |high| high.max(now_ms))
}

/// When the trial started, never after `now_ms` (the judged time): a start
/// in the future would make the trial endless. None is the first launch,
/// which starts it now.
pub fn trial_start(stored_ms: Option<i64>, now_ms: i64) -> i64 {
    stored_ms.map_or(now_ms, |start| start.min(now_ms))
}

/// An HTTP `Date` header (IMF-fixdate, `Sun, 06 Nov 1994 08:49:37 GMT`) in
/// ms since 1970. None for anything else, or a year before 1970.
pub fn http_date_ms(text: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = text.split_ascii_whitespace();
    let (Some(weekday), Some(day), Some(month), Some(year), Some(time), Some("GMT"), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    if weekday.len() != 4 || !weekday.ends_with(',') {
        return None;
    }
    let day = digits(day, 2)?;
    let month = i64::try_from(MONTHS.iter().position(|name| *name == month)? + 1).ok()?;
    let year = digits(year, 4)?;
    let mut clock = time.split(':');
    let (Some(hour), Some(minute), Some(second), None) =
        (clock.next(), clock.next(), clock.next(), clock.next())
    else {
        return None;
    };
    let (hour, minute, second) = (digits(hour, 2)?, digits(minute, 2)?, digits(second, 2)?);
    if year < 1970
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

/// Exactly `count` ASCII digits as a number.
fn digits(text: &str, count: usize) -> Option<i64> {
    if text.len() != count || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar
/// (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The argument a copy started by the trial's end (or by "Start Kaleo
/// Dock") gets: it waits for the copy that started it, `pid` created at
/// `created` (Windows' 100 ns ticks), to finish quitting first.
pub const AFTER_ARG: &str = "--after";

/// The argument the uninstaller runs this program with, once the dock is
/// closed: frees this PC's spot on the key, if there is a key.
pub const RELEASE_ARG: &str = "--release-license";

/// The argument a copy started by the trial's end gets when the trial ran
/// from memory: no file says that it is over, so the new copy is told.
pub const TRIAL_OVER_ARG: &str = "--trial-over";

/// The start of a trial that is just over at `now_ms`.
pub fn trial_over_start(now_ms: i64) -> i64 {
    now_ms.saturating_sub(i64::from(TRIAL_DAYS).saturating_mul(DAY_MS))
}

/// The value that goes with [`AFTER_ARG`].
pub fn after_value(pid: u32, created: u64) -> String {
    format!("{pid}:{created}")
}

/// The copy to wait for, from this program's arguments: the value after
/// [`AFTER_ARG`]. None when there is none or it doesn't read.
pub fn after_from_args<I>(args: I) -> Option<(u32, u64)>
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    let mut args = args.into_iter();
    args.find(|arg| arg.as_ref() == AFTER_ARG)?;
    let value = args.next()?;
    let (pid, created) = value.as_ref().split_once(':')?;
    Some((pid.parse().ok()?, created.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const SECRET: [u8; 32] = [7; 32];
    const DEVICE: &str = "0123456789abcdef0123456789abcdef";
    const NOW_S: i64 = 1_790_000_000;

    fn public() -> [u8; 32] {
        ed25519_dalek::SigningKey::from_bytes(&SECRET)
            .verifying_key()
            .to_bytes()
    }

    fn claims() -> Claims {
        Claims {
            v: 1,
            lic: "lic_123".into(),
            dev: device_hash(DEVICE),
            env: "live".into(),
            max: 3,
            iat: NOW_S - 60,
            exp: NOW_S + 30 * 86_400,
        }
    }

    fn token_with(change: impl FnOnce(&mut Claims)) -> String {
        let mut c = claims();
        change(&mut c);
        sign(&c, &SECRET)
    }

    fn split(token: &str) -> Result<(&str, &str), &'static str> {
        token.split_once('.').ok_or("no dot")
    }

    fn pad(part: &str) -> String {
        let n = (4 - part.len() % 4) % 4;
        format!("{part}{}", "=".repeat(n))
    }

    #[test]
    fn keys_are_normalised_from_what_people_type() {
        let want = Some("KD-7Q4M-2XRT-9HCP-MW3B".to_owned());
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3B"), want);
        assert_eq!(normalise_key("  kd-7q4m-2xrt-9hcp-mw3b \n"), want);
        assert_eq!(normalise_key("KD7Q4M2XRT9HCPMW3B"), want);
        assert_eq!(normalise_key("7Q4M2XRT9HCPMW3B"), want);
        assert_eq!(normalise_key("7q4m-2xrt-9hcp-mw3b"), want);
        assert_eq!(normalise_key("KD 7Q4M 2XRT 9HCP MW3B"), want);
        assert_eq!(
            normalise_key("KD\u{2013}7Q4M\u{2013}2XRT\u{2013}9HCP\u{2013}MW3B"),
            want
        );
        assert_eq!(normalise_key("\tKD-7Q4M-2XRT-9HCP-MW3B\r\n"), want);
    }

    /// What a mail, a web page or an East Asian keyboard puts in it (KD-169).
    #[test]
    fn a_key_with_marks_nobody_sees_or_full_width_letters_is_the_key() {
        const KEY: &str = "KD-7Q4M-2XRT-9HCP-MW3B";
        for mark in [
            '\u{200e}', '\u{200f}', '\u{200b}', '\u{200d}', '\u{feff}', '\u{ad}', '\u{2060}',
            '\u{202a}', '\u{202c}', '\u{2066}', '\u{2069}', '\u{fe0f}', '\0',
        ] {
            let around = format!("{mark}{KEY}{mark}");
            let within: String = KEY.chars().flat_map(|c| [c, mark]).collect();
            for text in [around, within] {
                assert_eq!(normalise_key(&text).as_deref(), Some(KEY), "{mark:?}");
            }
        }
        let wide = |text: &str| -> String {
            text.chars()
                .map(|c| char::from_u32(u32::from(c) + 0xfee0).unwrap_or(c))
                .collect()
        };
        for text in [KEY.to_owned(), KEY.to_lowercase(), KEY.replace('-', "")] {
            assert_eq!(normalise_key(&wide(&text)).as_deref(), Some(KEY), "{text}");
        }
        // One no key has is refused in that width too.
        assert_eq!(normalise_key(&wide("KD-7Q4M-2XRT-9HCP-MW3O")), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3\u{e9}"), None);
        assert_eq!(normalise_key("\u{200b}"), None);
    }

    #[test]
    fn keys_with_characters_the_site_never_uses_are_refused() {
        for c in ['0', '1', 'I', 'L', 'O', 'U', 'i', 'l', 'o', 'u'] {
            let text = format!("KD-7Q4M-2XRT-9HCP-MW3{c}");
            assert_eq!(normalise_key(&text), None, "{text}");
        }
        assert_eq!(normalise_key("KD-OOOO-0000-IIII-1111"), None);
        // Every character of the alphabet is fine.
        assert_eq!(
            normalise_key("23456789ABCDEFGH"),
            Some("KD-2345-6789-ABCD-EFGH".to_owned())
        );
        assert_eq!(
            normalise_key("jkmnpqrstvwxyz22"),
            Some("KD-JKMN-PQRS-TVWX-YZ22".to_owned())
        );
    }

    #[test]
    fn only_an_answer_from_elsewhere_means_the_site_was_not_reached() {
        for elsewhere in [0, 200, 302, 511] {
            assert!(Refusal::from_status(elsewhere).from_elsewhere());
        }
        for own in [400, 403, 404, 409, 418, 429, 500, 502, 503, 504] {
            assert!(!Refusal::from_status(own).from_elsewhere(), "{own}");
        }
    }

    #[test]
    fn things_that_are_not_keys_are_refused() {
        assert_eq!(normalise_key(""), None);
        assert_eq!(normalise_key("   "), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3BX"), None);
        assert_eq!(normalise_key("XX-7Q4M-2XRT-9HCP-MW3B"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3_"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3\u{df}"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-MW3\u{e9}"), None);
        assert_eq!(normalise_key("https://kaleodock.com"), None);
    }

    #[test]
    fn a_good_token_verifies() {
        let token = sign(&claims(), &SECRET);
        assert_eq!(
            verify(&token, &public(), DEVICE, Env::Live, NOW_S),
            Ok(claims())
        );
        assert_eq!(
            verify(&format!("  {token}\n"), &public(), DEVICE, Env::Live, NOW_S),
            Ok(claims())
        );
    }

    #[test]
    fn tokens_are_written_without_padding() -> TestResult {
        let token = sign(&claims(), &SECRET);
        assert!(!token.contains('='));
        let (payload, sig) = split(&token)?;
        // A padded signature part still reads.
        let padded_sig = format!("{payload}.{}", pad(sig));
        assert!(padded_sig.contains('='));
        assert_eq!(
            verify(&padded_sig, &public(), DEVICE, Env::Live, NOW_S),
            Ok(claims())
        );
        // Padding the payload changes the text the site signed.
        let padded = format!("{}.{sig}", pad(payload));
        if padded.contains('=') {
            assert_eq!(
                verify(&padded, &public(), DEVICE, Env::Live, NOW_S),
                Err(TokenError::Signature)
            );
        }
        Ok(())
    }

    #[test]
    fn the_signature_covers_the_base64url_text() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use ed25519_dalek::{Signer as _, SigningKey};
        let json = format!(
            concat!(
                r#"{{"v":1,"lic":"lic_123","dev":"{}","#,
                r#""env":"live","max":3,"iat":1789999940,"exp":1792592000}}"#
            ),
            device_hash(DEVICE)
        );
        let body = URL_SAFE_NO_PAD.encode(&json);
        let key = SigningKey::from_bytes(&SECRET);
        // As the site: sign(null, Buffer.from(body)).
        let sig = key.sign(body.as_bytes());
        let token = format!("{body}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()));
        assert_eq!(
            verify(&token, &public(), DEVICE, Env::Live, NOW_S),
            Ok(claims())
        );
        // Signing the decoded JSON bytes instead does not verify.
        let wrong = key.sign(json.as_bytes());
        let wrong = format!("{body}.{}", URL_SAFE_NO_PAD.encode(wrong.to_bytes()));
        assert_eq!(
            verify(&wrong, &public(), DEVICE, Env::Live, NOW_S),
            Err(TokenError::Signature)
        );
    }

    /// The vector made the site's way (scripts/license-vector.mjs): if the
    /// app and the site drift on the signature, the device hash or the
    /// claims, this fails.
    #[test]
    fn the_sites_test_vector_verifies() -> TestResult {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Vector {
            public_key: String,
            device_id: String,
            token: String,
            now_s: i64,
            claims: Claims,
        }
        let vector: Vector = serde_json::from_str(include_str!("../tests/license-vector.json"))?;
        let key = public_key(&vector.public_key).ok_or("the vector's public key")?;
        let got = verify(
            &vector.token,
            &key,
            &vector.device_id,
            Env::Live,
            vector.now_s,
        )?;
        assert_eq!(got, vector.claims);
        assert_eq!(got.v, 1);
        assert_eq!(got.lic, "7d4f2c1a-3b5e-4f6a-8c9d-0e1f2a3b4c5d");
        assert_eq!(got.dev, device_hash(&vector.device_id));
        assert_eq!(
            got.dev,
            "c41241f7ac602464df1bd1952f8fb0f516f6134527ab2d4a1d45d4c255c888c4"
        );
        assert_eq!(got.env, "live");
        assert_eq!(got.max, 3);
        assert_eq!(got.iat, 1_790_000_000);
        assert_eq!(got.exp, 1_790_000_000 + 30 * 86_400);
        // The raw device ID is not what the token holds.
        assert_ne!(got.dev, vector.device_id);
        // Another PC, the sandbox store, and after exp: all refused.
        assert_eq!(
            verify(
                &vector.token,
                &key,
                "6f2b8c1e9a7d4e3f8b6a0c2d4e6f8a1b",
                Env::Live,
                vector.now_s
            ),
            Err(TokenError::Device)
        );
        assert_eq!(
            verify(
                &vector.token,
                &key,
                &vector.device_id,
                Env::Sandbox,
                vector.now_s
            ),
            Err(TokenError::Store)
        );
        assert_eq!(
            verify(&vector.token, &key, &vector.device_id, Env::Live, got.exp),
            Err(TokenError::Expired)
        );
        Ok(())
    }

    #[test]
    fn tampering_breaks_the_signature() -> TestResult {
        let token = sign(&claims(), &SECRET);
        let (payload, sig) = split(&token)?;

        let longer = token_with(|c| c.exp += 365 * 86_400);
        let (longer_payload, _) = split(&longer)?;
        assert_eq!(
            verify(
                &format!("{longer_payload}.{sig}"),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Signature)
        );

        let other = token_with(|c| c.lic = "lic_999".into());
        let (_, other_sig) = split(&other)?;
        assert_eq!(
            verify(
                &format!("{payload}.{other_sig}"),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Signature)
        );

        let mut flipped = sig.to_owned().into_bytes();
        if let Some(c) = flipped.get_mut(10) {
            *c = if *c == b'A' { b'B' } else { b'A' };
        }
        let flipped = String::from_utf8(flipped)?;
        assert_eq!(
            verify(
                &format!("{payload}.{flipped}"),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Signature)
        );

        let stranger = ed25519_dalek::SigningKey::from_bytes(&[9; 32])
            .verifying_key()
            .to_bytes();
        assert_eq!(
            verify(&token, &stranger, DEVICE, Env::Live, NOW_S),
            Err(TokenError::Signature)
        );
        Ok(())
    }

    #[test]
    fn tokens_for_other_pcs_stores_or_versions_are_refused() {
        assert_eq!(
            verify(
                &token_with(|c| c.dev = device_hash("ffffffffffffffffffffffffffffffff")),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Device)
        );
        // The raw device ID, not its hash, is another PC too.
        assert_eq!(
            verify(
                &token_with(|c| c.dev = DEVICE.into()),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Device)
        );
        // The hash is lowercase hex, as the site writes it.
        assert_eq!(
            verify(
                &token_with(|c| c.dev = device_hash(DEVICE).to_uppercase()),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Device)
        );
        assert_eq!(
            verify(
                &token_with(|c| c.env = "test".into()),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Store)
        );
        assert_eq!(
            verify(
                &token_with(|c| c.v = 2),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Version)
        );
        // A newer version with another shape is still a version error.
        assert_eq!(
            verify(
                &sign_bytes(br#"{"v":2,"grant":"x"}"#, &SECRET),
                &public(),
                DEVICE,
                Env::Live,
                NOW_S
            ),
            Err(TokenError::Version)
        );
    }

    #[test]
    fn live_builds_take_live_tokens_and_sandbox_builds_sandbox_ones() {
        let live = sign(&claims(), &SECRET);
        let sandbox = token_with(|c| c.env = "sandbox".into());
        assert!(verify(&live, &public(), DEVICE, Env::Live, NOW_S).is_ok());
        assert_eq!(
            verify(&sandbox, &public(), DEVICE, Env::Live, NOW_S),
            Err(TokenError::Store)
        );
        assert_eq!(
            verify(&sandbox, &public(), DEVICE, Env::Sandbox, NOW_S).map(|c| c.env),
            Ok("sandbox".to_owned())
        );
        assert_eq!(
            verify(&live, &public(), DEVICE, Env::Sandbox, NOW_S),
            Err(TokenError::Store)
        );
    }

    #[test]
    fn a_fresh_token_a_clock_far_ahead_refuses_says_the_clock_is_wrong() {
        let site = NOW_S * 1000;
        let token = token_with(|_| {});
        let judge = |now: i64, high: Option<i64>, server: Option<i64>| {
            judge_fresh(&token, &public(), DEVICE, Env::Live, now, high, server)
        };
        assert!(matches!(judge(site, None, Some(site)), Fresh::Good(_)));
        // 60 days ahead: past the 30 the token is good for.
        let ahead = site + 60 * DAY_MS;
        assert_eq!(judge(ahead, Some(ahead), Some(site)), Fresh::ClockWrong);
        // Put right, the time the clock once had doesn't count.
        assert!(matches!(
            judge(site, Some(ahead), Some(site)),
            Fresh::Good(_)
        ));
        // A few hours ahead is no trouble.
        assert!(matches!(
            judge(site + DAY_MS / 5, None, Some(site)),
            Fresh::Good(_)
        ));
        // No site time: a token that was just made and has already expired
        // still says it is the clock.
        assert_eq!(judge(ahead, None, None), Fresh::ClockWrong);
        // Expired by the site's time too: not the clock.
        let old = token_with(|claims| claims.exp = NOW_S - 1);
        assert_eq!(
            judge_fresh(&old, &public(), DEVICE, Env::Live, ahead, None, Some(site)),
            Fresh::Bad(TokenError::Expired)
        );
        // Another PC's token isn't the clock's fault.
        assert_eq!(
            judge_fresh(
                &token,
                &public(),
                "other",
                Env::Live,
                ahead,
                None,
                Some(site)
            ),
            Fresh::Bad(TokenError::Device)
        );
    }

    #[test]
    fn tokens_expire_at_exp() {
        let token = sign(&claims(), &SECRET);
        let exp = claims().exp;
        assert!(verify(&token, &public(), DEVICE, Env::Live, exp - 1).is_ok());
        assert_eq!(
            verify(&token, &public(), DEVICE, Env::Live, exp),
            Err(TokenError::Expired)
        );
        assert_eq!(
            verify(&token, &public(), DEVICE, Env::Live, exp + 86_400),
            Err(TokenError::Expired)
        );
    }

    #[test]
    fn garbage_is_malformed() -> TestResult {
        let token = sign(&claims(), &SECRET);
        let (payload, sig) = split(&token)?;
        for bad in [
            String::new(),
            ".".to_owned(),
            "abc".to_owned(),
            payload.to_owned(),
            format!("{payload}."),
            format!(".{sig}"),
            format!("{token}.{sig}"),
            format!("{payload}.{sig}!"),
            format!("{payload}.AAAA"),
            format!("{payload}+.{sig}"),
            "\u{1f600}.\u{1f600}".to_owned(),
        ] {
            assert_eq!(
                verify(&bad, &public(), DEVICE, Env::Live, NOW_S),
                Err(TokenError::Malformed),
                "{bad:?}"
            );
        }
        // Signed but not the claims JSON.
        for json in [&b"not json"[..], b"[1,2]", br#"{"v":1}"#, br#"{"v":"1"}"#] {
            assert_eq!(
                verify(
                    &sign_bytes(json, &SECRET),
                    &public(),
                    DEVICE,
                    Env::Live,
                    NOW_S
                ),
                Err(TokenError::Malformed)
            );
        }
        Ok(())
    }

    #[test]
    fn public_keys_are_read_from_base64url() {
        let key = public();
        let text = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key);
        assert_eq!(public_key(&text), Some(key));
        assert_eq!(public_key(&format!(" {text}=\n")), Some(key));
        assert_eq!(public_key(""), None);
        assert_eq!(public_key("not a key"), None);
        assert_eq!(public_key(&text[..20]), None);
        assert_eq!(public_key(&format!("{text}AAAA")), None);
    }

    /// The site's docs have the owner make the pair with a command that
    /// prints this form.
    #[test]
    fn a_public_key_is_read_from_the_line_that_made_it() {
        use base64::engine::general_purpose::STANDARD;
        let mut seen = String::new();
        for seed in 0..32 {
            let key = ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                .verifying_key()
                .to_bytes();
            let text = STANDARD.encode([SPKI, &key].concat());
            assert_eq!(public_key(&text), Some(key), "{text}");
            seen.push_str(&text);
        }
        assert!(seen.contains('+') && seen.contains('/'), "ordinary base64");
        assert_eq!(public_key(&STANDARD.encode(SPKI)), None);
    }

    #[test]
    fn site_answers_with_a_token_or_done() {
        assert_eq!(
            answer(200, r#"{"token":"abc.def"}"#),
            Answer::Token("abc.def".into())
        );
        assert_eq!(answer(200, r#"{"ok":true}"#), Answer::Done);
        assert_eq!(answer(200, "{}"), Answer::Done);
        assert_eq!(answer(200, r#"{"token":null}"#), Answer::Done);
        assert_eq!(answer(200, r#"{"token":""}"#), Answer::Done);
        assert_eq!(answer(200, r#"{"token":42}"#), Answer::Done);
        assert_eq!(answer(204, ""), Answer::Done);
        assert_eq!(
            answer(200, "<html>Sign in to the hotel wifi</html>"),
            Answer::Refused(Refusal::Other(200))
        );
    }

    #[test]
    fn site_error_codes_map_to_refusals() {
        for (status, code, want) in [
            (400, "invalid_request", Refusal::InvalidRequest),
            (404, "invalid_key", Refusal::InvalidKey),
            (404, "not_activated", Refusal::NotActivated),
            (403, "revoked", Refusal::Revoked),
            (409, "device_limit", Refusal::DeviceLimit),
            (429, "rate_limited", Refusal::RateLimited),
            (503, "unavailable", Refusal::Unavailable),
        ] {
            let body = format!(r#"{{"error":"{code}"}}"#);
            assert_eq!(answer(status, &body), Answer::Refused(want), "{code}");
            // The code wins over the status.
            assert_eq!(answer(500, &body), Answer::Refused(want), "{code}");
        }
    }

    #[test]
    fn bodies_without_a_code_map_by_status() {
        for (status, want) in [
            (400, Refusal::InvalidRequest),
            (409, Refusal::DeviceLimit),
            (429, Refusal::RateLimited),
            (503, Refusal::Unavailable),
            (403, Refusal::Other(403)),
            (404, Refusal::Other(404)),
            (500, Refusal::Other(500)),
            (302, Refusal::Other(302)),
            (0, Refusal::Other(0)),
        ] {
            for body in [
                "",
                "garbage",
                "<html>Forbidden</html>",
                "{}",
                r#"{"error":"something_new"}"#,
                r#"{"error":7}"#,
                "[\"revoked\"]",
                "{\"error\":",
            ] {
                assert_eq!(
                    answer(status, body),
                    Answer::Refused(want),
                    "{status} {body}"
                );
            }
        }
    }

    /// KD-288: the reminder comes with 48 hours left, and once more with 24.
    #[test]
    fn the_trial_reminds_with_48_hours_left_and_on_the_last_day() {
        let due = |day, reminded| reminder_due(day, reminded);
        for day in 1..=5 {
            assert!(!due(day, None), "day {day}");
        }
        assert!(due(6, None));
        // Once a day with a reminder, however often the dock starts.
        assert!(!due(6, Some(6)));
        assert!(due(7, Some(6)));
        // Off on day 6: the last day has its own.
        assert!(due(7, None));
        assert!(!due(7, Some(7)));
        // A build before this one reminded on day 5.
        assert!(due(6, Some(5)));

        let start = 1_000;
        let ends_ms = start + 7 * DAY_MS;
        let day = |left_ms| match standing(false, start, ends_ms - left_ms) {
            Standing::Trial { day, .. } => day,
            _ => 0,
        };
        assert!(!due(day(48 * 60 * 60_000 + 1), None));
        assert!(due(day(48 * 60 * 60_000), None));
    }

    #[test]
    fn the_trials_next_day_is_when_its_count_changes() {
        let start = 1_000;
        let mut at = start;
        for day in 1..=TRIAL_DAYS {
            let left = TRIAL_DAYS + 1 - day;
            for at in [at, next_day_ms(start, day) - 1] {
                assert!(
                    matches!(
                        standing(false, start, at),
                        Standing::Trial { day: on, days_left, .. }
                            if on == day && days_left == left
                    ),
                    "day {day}"
                );
            }
            at = next_day_ms(start, day);
        }
        assert_eq!(standing(false, start, at), Standing::TrialEnded);
    }

    /// The words against the hours really left (KD-288).
    #[test]
    fn the_days_left_are_the_hours_left_rounded_up() {
        const HOUR_MS: i64 = 60 * 60_000;
        let ends_ms = 7 * DAY_MS;
        for hours in 1..=7 * 24 {
            let left = match standing(false, 0, ends_ms - hours * HOUR_MS) {
                Standing::Trial { days_left, .. } => i64::from(days_left),
                _ => 0,
            };
            assert_eq!(left, (hours + 23) / 24, "{hours} hours left");
        }
    }

    #[test]
    fn the_end_is_said_by_the_pcs_clock() {
        // Thursday the 24th of December 2026, 10:42.
        let day = 20_811 * DAY_MS;
        let ends_ms = day + (10 * 60 + 42) * 60_000;
        let soon = |now, hour12| ends(now, ends_ms, hour12).soon;
        assert_eq!(soon(day, false).as_deref(), Some("today at 10:42"));
        assert_eq!(soon(day - 1, false).as_deref(), Some("tomorrow at 10:42"));
        assert_eq!(soon(day - 1, true).as_deref(), Some("tomorrow at 10:42 AM"));
        // A clock that was set back: no day is named that isn't so.
        assert_eq!(soon(day - 2 * DAY_MS, false), None);
        assert_eq!(soon(day + DAY_MS, false), None);
        assert_eq!(ends(day, ends_ms, false).on, "Thursday at 10:42");
        let evening = ends(day, day + (18 * 60 + 40) * 60_000 + 59_999, false);
        assert_eq!(evening.soon.as_deref(), Some("today at 18:40"));
    }

    #[test]
    fn the_reminder_says_when_the_trial_ends() {
        let at = |soon: Option<&str>| Ends {
            soon: soon.map(ToOwned::to_owned),
            on: "Friday at 10:42".to_owned(),
        };
        let later = at(None);
        assert_eq!(
            reminder_words(2, &later, false),
            (
                "2 days left in your free trial".to_owned(),
                "Every feature keeps working until Friday at 10:42. Buy a key to keep the dock."
                    .to_owned()
            )
        );
        assert_eq!(
            reminder_words(1, &at(Some("tomorrow at 10:42")), false).0,
            "Your free trial ends tomorrow at 10:42"
        );
        // 48 hours before an end at 00:10, the end is two dates on.
        assert_eq!(
            reminder_words(2, &at(Some("tomorrow at 23:59")), false).0,
            "2 days left in your free trial"
        );
        assert_eq!(
            reminder_words(1, &later, false).0,
            "1 day left in your free trial"
        );
        for left in 1..=2 {
            for paid in [false, true] {
                let (title, text) = reminder_words(left, &later, paid);
                assert!(!format!("{title}{text}").contains(['!', '\u{2014}']));
                assert_eq!(text.contains("Buy"), !paid);
            }
        }
    }

    #[test]
    fn support_took_this_pc_off_only_when_the_site_says_so() {
        let support = r#"{"ok":false,"error":"not_activated","reason":"support"}"#;
        assert_eq!(answer(404, support), Answer::Refused(Refusal::NotActivated));
        assert!(taken_off_by_support(support));
        for other in [
            r#"{"ok":false,"error":"not_activated"}"#,
            r#"{"ok":false,"error":"not_activated","reason":"released"}"#,
            r#"{"ok":false,"error":"revoked","reason":"support"}"#,
            "",
        ] {
            assert!(!taken_off_by_support(other), "{other}");
        }
    }

    #[test]
    fn request_body_is_exactly_key_and_device() {
        assert_eq!(
            request_body("KD-7Q4M-2XRT-9HCP-MW3B", DEVICE),
            r#"{"key":"KD-7Q4M-2XRT-9HCP-MW3B","deviceId":"0123456789abcdef0123456789abcdef"}"#
        );
        assert_eq!(
            request_body("a\"b", "c\\d"),
            r#"{"key":"a\"b","deviceId":"c\\d"}"#
        );
    }

    #[test]
    fn the_trial_counts_days() {
        let start = 1_700_000_000_000;
        let ends_ms = start + 7 * DAY_MS;
        assert_eq!(standing(true, start, start), Standing::Licensed);
        assert_eq!(standing(true, start, ends_ms + DAY_MS), Standing::Licensed);
        assert_eq!(
            standing(false, start, start),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, start + DAY_MS - 1),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, start + 4 * DAY_MS + 5),
            Standing::Trial {
                day: 5,
                days_left: 3,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, ends_ms - 1),
            Standing::Trial {
                day: 7,
                days_left: 1,
                ends_ms
            }
        );
        assert_eq!(standing(false, start, ends_ms), Standing::TrialEnded);
        assert_eq!(standing(false, start, ends_ms + 1), Standing::TrialEnded);
    }

    #[test]
    fn a_clock_set_back_is_day_one_and_odd_times_never_panic() {
        let start = 1_700_000_000_000;
        let ends_ms = start + 7 * DAY_MS;
        assert_eq!(
            standing(false, start, start - 30 * DAY_MS),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, i64::MIN),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms
            }
        );
        assert_eq!(standing(false, i64::MIN, i64::MAX), Standing::TrialEnded);
        assert_eq!(
            standing(false, i64::MAX, 0),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms: i64::MAX
            }
        );
        assert_eq!(standing(false, i64::MAX, i64::MAX), Standing::TrialEnded);
    }

    #[test]
    fn revalidates_daily_and_after_the_clock_moves_back() {
        let now = 1_700_000_000_000;
        assert!(revalidate_due(None, now));
        assert!(!revalidate_due(Some(now), now));
        assert!(!revalidate_due(Some(now - REVALIDATE_MS + 1), now));
        assert!(revalidate_due(Some(now - REVALIDATE_MS), now));
        assert!(revalidate_due(Some(now - 10 * DAY_MS), now));
        assert!(revalidate_due(Some(now + 1), now));
        assert!(revalidate_due(Some(i64::MIN), i64::MAX));
        assert!(!revalidate_due(Some(i64::MIN), i64::MIN));
    }

    #[test]
    fn device_ids_are_stable_short_hex() {
        let guid = "6f1d2c4e-8a3b-4c5d-9e7f-0a1b2c3d4e5f";
        let id = device_id(guid);
        assert_eq!(id, "eb11751abef80307d700806fe0fcf735");
        assert_eq!(id, device_id(guid));
        assert_eq!(id.len(), 32);
        assert!(id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        assert!(!id.contains(&guid[..8]));
        assert_ne!(id, device_id("6f1d2c4e-8a3b-4c5d-9e7f-0a1b2c3d4e50"));
        assert_eq!(device_id("").len(), 32);
    }

    #[test]
    fn device_id_is_salted_sha256() {
        // SHA-256 of "kaleo-dock/device/v1:machine", not of "machine"
        // (bc020a35b7f9cb1382e7b534c68e3c53).
        assert_eq!(device_id("machine"), "c94d38e1113a16b9505b675018805745");
    }

    #[test]
    fn the_device_hash_is_the_sites() {
        // sha256("device:abc12345"), lowercase hex, as the site's deviceHash.
        assert_eq!(
            device_hash("abc12345"),
            "0174a9fffb044b29ad1c14065bac9c370ecf139d5ee7d051b53ed7adf38e4296"
        );
        let hash = device_hash(DEVICE);
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
        assert_ne!(hash, device_hash("0123456789abcdef0123456789abcdee"));
    }

    #[test]
    fn site_answers_in_the_sites_shapes() {
        let activate = r#"{"ok":true,"token":"abc.def","expiresAt":"2027-01-21T00:00:00.000Z","devices":{"used":2,"max":3}}"#;
        assert_eq!(answer(200, activate), Answer::Token("abc.def".into()));
        assert_eq!(devices(activate), Some(Devices { used: 2, max: 3 }));
        let deactivate = r#"{"ok":true,"released":true,"devices":{"used":1,"max":3}}"#;
        assert_eq!(answer(200, deactivate), Answer::Done);
        assert_eq!(devices(deactivate), Some(Devices { used: 1, max: 3 }));
        let limit = r#"{"ok":false,"error":"device_limit","devices":{"used":3,"max":3}}"#;
        assert_eq!(answer(409, limit), Answer::Refused(Refusal::DeviceLimit));
        assert_eq!(devices(limit), Some(Devices { used: 3, max: 3 }));
        let revoked = r#"{"ok":false,"error":"revoked"}"#;
        assert_eq!(answer(403, revoked), Answer::Refused(Refusal::Revoked));
        assert_eq!(devices(revoked), None);
        assert!(!refunded(revoked));
        let refund = r#"{"ok":false,"error":"revoked","reason":"refund"}"#;
        assert_eq!(answer(403, refund), Answer::Refused(Refusal::Revoked));
        assert!(refunded(refund));
        assert!(!refunded(r#"{"error":"revoked","reason":"dispute"}"#));
        assert!(!refunded(r#"{"error":"invalid_key","reason":"refund"}"#));
    }

    /// Only a clear answer frees this PC: `released`, of either kind.
    #[test]
    fn a_pc_is_released_only_when_the_site_says_so() {
        for (body, want) in [
            (
                r#"{"ok":true,"released":true,"devices":{"used":1,"max":3}}"#,
                true,
            ),
            // It had no spot any more: the last answer was lost on its way.
            (r#"{"ok":true,"released":false}"#, true),
            (r#"{"ok":true}"#, false),
            (r#"{"ok":false,"released":true}"#, false),
            (r#"{"released":"yes"}"#, false),
            ("{}", false),
            ("", false),
            ("<html>", false),
        ] {
            assert_eq!(released(200, body), want, "{body}");
            assert!(!released(500, body), "{body}");
        }
    }

    #[test]
    fn odd_devices_are_left_out() {
        for body in [
            "",
            "<html>",
            "{}",
            r#"{"devices":null}"#,
            r#"{"devices":{"used":1}}"#,
            r#"{"devices":{"used":-1,"max":3}}"#,
            r#"{"devices":{"used":1.5,"max":3}}"#,
            r#"{"devices":{"used":"1","max":3}}"#,
            r#"{"devices":{"used":0,"max":0}}"#,
        ] {
            assert_eq!(devices(body), None, "{body}");
        }
        assert_eq!(
            devices(r#"{"devices":{"used":0,"max":3,"more":1}}"#),
            Some(Devices { used: 0, max: 3 })
        );
    }

    #[test]
    fn a_clock_set_back_is_judged_by_the_latest_time_seen() {
        let high = 1_800_000_000_000;
        assert_eq!(judged_now(high, None), high);
        // Ahead of the latest time: now counts.
        assert_eq!(judged_now(high + 5, Some(high)), high + 5);
        // A little behind, within the margin: now counts.
        assert_eq!(judged_now(high - 60_000, Some(high)), high - 60_000);
        assert_eq!(
            judged_now(high - CLOCK_MARGIN_MS, Some(high)),
            high - CLOCK_MARGIN_MS
        );
        // Far behind: the latest time less the margin.
        assert_eq!(
            judged_now(high - 3 * DAY_MS, Some(high)),
            high - CLOCK_MARGIN_MS
        );
        assert_eq!(judged_now(i64::MIN, Some(i64::MIN)), i64::MIN);
        assert_eq!(judged_now(0, Some(i64::MAX)), i64::MAX - CLOCK_MARGIN_MS);
    }

    #[test]
    fn the_latest_time_seen_only_moves_forward() {
        assert_eq!(raise_high_water(None, 5), 5);
        assert_eq!(raise_high_water(Some(10), 5), 10);
        assert_eq!(raise_high_water(Some(10), 15), 15);
    }

    #[test]
    fn days_seen_to_pass_dont_come_back_with_the_clock() {
        let start = 1_800_000_000_000;
        let real_now = start + 6 * DAY_MS + 23 * 3_600_000;
        // The PC saw `real_now`, then its clock went back three days.
        let high = raise_high_water(Some(start), real_now);
        let set_back = real_now - 3 * DAY_MS;
        let judged = judged_now(set_back, Some(high));
        assert!(matches!(
            standing(false, start, judged),
            Standing::Trial { day: 7, .. }
        ));
        let an_hour_later = judged_now(set_back + 3_600_000, Some(high));
        // Still judged by the latest time, which hasn't moved: the trial
        // can't get days back that were already seen to pass. (A clock
        // held back all along does stretch it: KD-041, accepted for v1.)
        assert_eq!(an_hour_later, high - CLOCK_MARGIN_MS);
        let past_the_end = raise_high_water(Some(high), start + 7 * DAY_MS + CLOCK_MARGIN_MS);
        assert_eq!(
            standing(false, start, judged_now(set_back, Some(past_the_end))),
            Standing::TrialEnded
        );
    }

    #[test]
    fn a_trial_start_in_the_future_is_now() {
        let now = 1_800_000_000_000;
        assert_eq!(trial_start(None, now), now);
        assert_eq!(trial_start(Some(now - DAY_MS), now), now - DAY_MS);
        assert_eq!(trial_start(Some(now + 365 * DAY_MS), now), now);
        assert_eq!(trial_start(Some(i64::MAX), now), now);
        // Clamped, the trial is on day 1 with 6 to go, not endless.
        assert_eq!(
            standing(false, trial_start(Some(i64::MAX), now), now),
            Standing::Trial {
                day: 1,
                days_left: 7,
                ends_ms: now + 7 * DAY_MS
            }
        );
    }

    #[test]
    fn http_dates_are_read() {
        assert_eq!(http_date_ms("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(
            http_date_ms("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(784_111_777_000)
        );
        assert_eq!(
            http_date_ms("Tue, 22 Dec 2026 10:15:30 GMT"),
            Some(1_797_934_530_000)
        );
        assert_eq!(
            http_date_ms("Thu, 29 Feb 2024 23:59:59 GMT"),
            Some(1_709_251_199_000)
        );
        assert_eq!(
            http_date_ms("  Tue, 22 Dec 2026 10:15:30 GMT\r\n"),
            Some(1_797_934_530_000)
        );
    }

    #[test]
    fn odd_http_dates_are_none() {
        for text in [
            "",
            "yesterday",
            "Tue, 22 Dec 2026 10:15:30",
            "Tue, 22 Dec 2026 10:15:30 UTC",
            "Tue, 22 Dec 2026 10:15:30 GMT extra",
            "Tuesday, 22-Dec-26 10:15:30 GMT",
            "Tue Dec 22 10:15:30 2026",
            "Tue, 2 Dec 2026 10:15:30 GMT",
            "Tue, 22 Dez 2026 10:15:30 GMT",
            "Tue, 32 Dec 2026 10:15:30 GMT",
            "Tue, 29 Feb 2026 10:15:30 GMT",
            "Tue, 00 Dec 2026 10:15:30 GMT",
            "Tue, 22 Dec 1969 10:15:30 GMT",
            "Tue, 22 Dec 2026 24:00:00 GMT",
            "Tue, 22 Dec 2026 10:60:00 GMT",
            "Tue, 22 Dec 2026 10:15:61 GMT",
            "Tue, 22 Dec 2026 10:15 GMT",
            "Tue, 22 Dec 2026 10:15:30:00 GMT",
            "Tue, 22 Dec +026 10:15:30 GMT",
            "Tue, 22 Dec 2026 1a:15:30 GMT",
        ] {
            assert_eq!(http_date_ms(text), None, "{text}");
        }
    }

    #[test]
    fn a_new_copy_told_the_trial_is_over_starts_with_it_over() {
        let now = NOW_S * 1000;
        let start = trial_start(Some(trial_over_start(now)), now);
        assert_eq!(
            standing_with_key(false, false, start, now),
            Standing::TrialEnded
        );
        assert_eq!(
            standing_with_key(false, false, start, now + DAY_MS),
            Standing::TrialEnded
        );
    }

    #[test]
    fn the_copy_to_wait_for_is_read_from_the_arguments() {
        let value = after_value(4242, 133_800_000_000_000_000);
        assert_eq!(value, "4242:133800000000000000");
        assert_eq!(
            after_from_args(["kaleo-dock.exe", AFTER_ARG, value.as_str()]),
            Some((4242, 133_800_000_000_000_000))
        );
        assert_eq!(after_from_args(["kaleo-dock.exe"]), None);
        assert_eq!(after_from_args(["kaleo-dock.exe", AFTER_ARG]), None);
        for bad in ["4242", "x:1", "1:x", "-1:5", "1:2:3", ""] {
            assert_eq!(
                after_from_args(["kaleo-dock.exe", AFTER_ARG, bad]),
                None,
                "{bad}"
            );
        }
    }

    #[test]
    fn a_saved_key_with_a_token_that_ran_out_is_checked_not_ended() {
        let start = 1_000 * DAY_MS;
        let ends_ms = start + i64::from(TRIAL_DAYS) * DAY_MS;
        // 31 days on: the 30-day token ran out, the trial long over.
        let later = ends_ms + 31 * DAY_MS;
        assert_eq!(
            standing_with_key(false, true, start, later),
            Standing::KeyToCheck
        );
        assert_eq!(
            standing_with_key(false, false, start, later),
            Standing::TrialEnded
        );
        assert_eq!(
            standing_with_key(true, true, start, later),
            Standing::Licensed
        );
        // Inside the trial a saved key changes nothing: the dock runs.
        assert!(matches!(
            standing_with_key(false, true, start, start + DAY_MS),
            Standing::Trial { .. }
        ));
    }
}
