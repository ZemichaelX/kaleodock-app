//! License and trial: key input, the signed activation token, the site's
//! answers and where the trial stands. Pure logic, no network and no
//! Windows calls; the app does the requests and the storage.
//!
//! A token is `base64url(payload).base64url(signature)`. The payload is the
//! JSON of [`Claims`]. The site must sign the payload JSON bytes, that is
//! the bytes the first part decodes to, with Ed25519. base64url is written
//! without padding; padding is tolerated when reading.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD_INDIFFERENT;
use ed25519_dalek::{Signature, VerifyingKey};

/// Length of the free trial.
pub const TRIAL_DAYS: u32 = 7;
/// One day in milliseconds.
pub const DAY_MS: i64 = 86_400_000;
/// Re-validate when the last good check is older than this.
pub const REVALIDATE_MS: i64 = DAY_MS;

/// Characters in a key after "KD", dashes left out.
const KEY_CHARS: usize = 16;
/// The only token version this build reads.
const TOKEN_VERSION: u32 = 1;
/// The store tokens must come from.
const LIVE: &str = "live";
/// Salt for [`device_id`], so the ID is ours alone.
const DEVICE_SALT: &str = "kaleo-dock/device/v1:";

/// `KD-7Q4M-2XRT-9HCP-LW3B` from what the user typed or pasted.
///
/// Trims, drops spaces, upper-cases and puts the dashes back: 16 letters or
/// digits, with or without the "KD" prefix and the dashes. Dashes from word
/// processors count as dashes. Letters are kept as typed, so O stays O and
/// 0 stays 0. None when it can't be a key.
pub fn normalise_key(text: &str) -> Option<String> {
    let mut chars = String::with_capacity(KEY_CHARS + 2);
    for c in text.chars() {
        if c.is_whitespace() || is_dash(c) {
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
    let mut key = String::from("KD");
    for (i, c) in body.chars().enumerate() {
        if i % 4 == 0 {
            key.push('-');
        }
        key.push(c);
    }
    Some(key)
}

/// ASCII hyphen-minus and the Unicode hyphens and dashes (U+2010 to U+2015,
/// U+2212) that pasted text brings along.
fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')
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
    /// Device ID the token was issued to.
    pub dev: String,
    /// Store environment, "live" for real keys.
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
    #[error("token is not for the live store")]
    NotLive,
    #[error("token has expired")]
    Expired,
}

/// Checks a token offline and returns what it says.
///
/// The signature must cover the decoded payload JSON bytes (the site must
/// sign exactly the bytes it then base64url-encodes as the first part).
/// Then: `v` is 1, `dev` is `device`, `env` is "live" and `now_s` (Unix
/// seconds) is before `exp`.
pub fn verify(
    token: &str,
    public_key: &[u8; 32],
    device: &str,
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
    key.verify_strict(&payload, &sig)
        .map_err(|_| TokenError::Signature)?;

    let version: VersionOnly =
        serde_json::from_slice(&payload).map_err(|_| TokenError::Malformed)?;
    if version.v != TOKEN_VERSION {
        return Err(TokenError::Version);
    }
    let claims: Claims = serde_json::from_slice(&payload).map_err(|_| TokenError::Malformed)?;
    if claims.dev != device {
        return Err(TokenError::Device);
    }
    if claims.env != LIVE {
        return Err(TokenError::NotLive);
    }
    if now_s >= claims.exp {
        return Err(TokenError::Expired);
    }
    Ok(claims)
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

/// The site's public key, base64url as the owner supplies it, to bytes.
/// None unless it is 32 bytes and a usable Ed25519 key.
pub fn public_key(text: &str) -> Option<[u8; 32]> {
    let bytes: [u8; 32] = decode(text.trim())?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()?;
    Some(bytes)
}

/// Builds a token the way the site must: Ed25519 over the payload JSON
/// bytes, then `base64url(payload).base64url(signature)` without padding.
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

/// Signs any payload bytes; [`sign`] and the tests use it.
#[cfg(any(test, feature = "signing"))]
fn sign_bytes(payload: &[u8], secret: &[u8; 32]) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ed25519_dalek::{Signer as _, SigningKey};
    let sig = SigningKey::from_bytes(secret).sign(payload);
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(payload),
        URL_SAFE_NO_PAD.encode(sig.to_bytes())
    )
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
    /// 403 `revoked`: refunded or blocked.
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
    /// Whether this answer turns a license off: `Revoked`, `InvalidKey`
    /// and `NotActivated` (the site says this PC isn't on the key).
    pub fn ends_license(self) -> bool {
        matches!(
            self,
            Refusal::Revoked | Refusal::InvalidKey | Refusal::NotActivated
        )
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
    /// In the free trial. `day` is 1 to 7; `days_left` is the whole days
    /// after today (day 5 of 7 has 2 left); `ends_ms` is when it ends.
    Trial {
        day: u32,
        days_left: u32,
        ends_ms: i64,
    },
    /// The trial is over and no key is active.
    TrialEnded,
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
        days_left: TRIAL_DAYS - day,
        ends_ms,
    }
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
    use std::fmt::Write as _;
    let hash = Sha256::new()
        .chain_update(DEVICE_SALT)
        .chain_update(machine)
        .finalize();
    let mut id = String::with_capacity(32);
    for byte in hash.iter().take(16) {
        let _ = write!(id, "{byte:02x}");
    }
    id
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
            dev: DEVICE.into(),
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
        let want = Some("KD-7Q4M-2XRT-9HCP-LW3B".to_owned());
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3B"), want);
        assert_eq!(normalise_key("  kd-7q4m-2xrt-9hcp-lw3b \n"), want);
        assert_eq!(normalise_key("KD7Q4M2XRT9HCPLW3B"), want);
        assert_eq!(normalise_key("7Q4M2XRT9HCPLW3B"), want);
        assert_eq!(normalise_key("7q4m-2xrt-9hcp-lw3b"), want);
        assert_eq!(normalise_key("KD 7Q4M 2XRT 9HCP LW3B"), want);
        assert_eq!(
            normalise_key("KD\u{2013}7Q4M\u{2013}2XRT\u{2013}9HCP\u{2013}LW3B"),
            want
        );
        assert_eq!(normalise_key("\tKD-7Q4M-2XRT-9HCP-LW3B\r\n"), want);
    }

    #[test]
    fn keys_keep_letters_and_digits_as_typed() {
        assert_eq!(
            normalise_key("KD-OOOO-0000-IIII-1111"),
            Some("KD-OOOO-0000-IIII-1111".to_owned())
        );
    }

    #[test]
    fn things_that_are_not_keys_are_refused() {
        assert_eq!(normalise_key(""), None);
        assert_eq!(normalise_key("   "), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3BX"), None);
        assert_eq!(normalise_key("XX-7Q4M-2XRT-9HCP-LW3B"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3_"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3\u{df}"), None);
        assert_eq!(normalise_key("KD-7Q4M-2XRT-9HCP-LW3\u{e9}"), None);
        assert_eq!(normalise_key("https://kaleodock.com"), None);
    }

    #[test]
    fn a_good_token_verifies() {
        let token = sign(&claims(), &SECRET);
        assert_eq!(verify(&token, &public(), DEVICE, NOW_S), Ok(claims()));
        assert_eq!(
            verify(&format!("  {token}\n"), &public(), DEVICE, NOW_S),
            Ok(claims())
        );
    }

    #[test]
    fn tokens_are_written_without_padding_but_read_with_it() -> TestResult {
        let token = sign(&claims(), &SECRET);
        assert!(!token.contains('='));
        let (payload, sig) = split(&token)?;
        let padded = format!("{}.{}", pad(payload), pad(sig));
        assert!(padded.contains('='));
        assert_eq!(verify(&padded, &public(), DEVICE, NOW_S), Ok(claims()));
        Ok(())
    }

    #[test]
    fn the_signature_covers_the_payload_json_bytes() -> TestResult {
        let json = concat!(
            r#"{"v":1,"lic":"lic_123","dev":"0123456789abcdef0123456789abcdef","#,
            r#""env":"live","max":3,"iat":1789999940,"exp":1792592000}"#
        )
        .as_bytes();
        let sig =
            ed25519_dalek::Signer::sign(&ed25519_dalek::SigningKey::from_bytes(&SECRET), json);
        let token = format!(
            "{}.{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json),
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sig.to_bytes())
        );
        assert_eq!(verify(&token, &public(), DEVICE, NOW_S), Ok(claims()));
        // Signing the base64url text instead does not verify.
        let (payload, _) = split(&token)?;
        let wrong = ed25519_dalek::Signer::sign(
            &ed25519_dalek::SigningKey::from_bytes(&SECRET),
            payload.as_bytes(),
        );
        let wrong = format!(
            "{payload}.{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(wrong.to_bytes())
        );
        assert_eq!(
            verify(&wrong, &public(), DEVICE, NOW_S),
            Err(TokenError::Signature)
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
            verify(&format!("{longer_payload}.{sig}"), &public(), DEVICE, NOW_S),
            Err(TokenError::Signature)
        );

        let other = token_with(|c| c.lic = "lic_999".into());
        let (_, other_sig) = split(&other)?;
        assert_eq!(
            verify(&format!("{payload}.{other_sig}"), &public(), DEVICE, NOW_S),
            Err(TokenError::Signature)
        );

        let mut flipped = sig.to_owned().into_bytes();
        if let Some(c) = flipped.get_mut(10) {
            *c = if *c == b'A' { b'B' } else { b'A' };
        }
        let flipped = String::from_utf8(flipped)?;
        assert_eq!(
            verify(&format!("{payload}.{flipped}"), &public(), DEVICE, NOW_S),
            Err(TokenError::Signature)
        );

        let stranger = ed25519_dalek::SigningKey::from_bytes(&[9; 32])
            .verifying_key()
            .to_bytes();
        assert_eq!(
            verify(&token, &stranger, DEVICE, NOW_S),
            Err(TokenError::Signature)
        );
        Ok(())
    }

    #[test]
    fn tokens_for_other_pcs_stores_or_versions_are_refused() {
        assert_eq!(
            verify(
                &token_with(|c| c.dev = "ffffffffffffffffffffffffffffffff".into()),
                &public(),
                DEVICE,
                NOW_S
            ),
            Err(TokenError::Device)
        );
        assert_eq!(
            verify(
                &token_with(|c| c.env = "test".into()),
                &public(),
                DEVICE,
                NOW_S
            ),
            Err(TokenError::NotLive)
        );
        assert_eq!(
            verify(&token_with(|c| c.v = 2), &public(), DEVICE, NOW_S),
            Err(TokenError::Version)
        );
        // A newer version with another shape is still a version error.
        assert_eq!(
            verify(
                &sign_bytes(br#"{"v":2,"grant":"x"}"#, &SECRET),
                &public(),
                DEVICE,
                NOW_S
            ),
            Err(TokenError::Version)
        );
    }

    #[test]
    fn tokens_expire_at_exp() {
        let token = sign(&claims(), &SECRET);
        let exp = claims().exp;
        assert!(verify(&token, &public(), DEVICE, exp - 1).is_ok());
        assert_eq!(
            verify(&token, &public(), DEVICE, exp),
            Err(TokenError::Expired)
        );
        assert_eq!(
            verify(&token, &public(), DEVICE, exp + 86_400),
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
                verify(&bad, &public(), DEVICE, NOW_S),
                Err(TokenError::Malformed),
                "{bad:?}"
            );
        }
        // Signed but not the claims JSON.
        for json in [&b"not json"[..], b"[1,2]", br#"{"v":1}"#, br#"{"v":"1"}"#] {
            assert_eq!(
                verify(&sign_bytes(json, &SECRET), &public(), DEVICE, NOW_S),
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

    #[test]
    fn only_the_sites_word_ends_a_license() {
        assert!(Refusal::Revoked.ends_license());
        assert!(Refusal::InvalidKey.ends_license());
        assert!(Refusal::NotActivated.ends_license());
        for keeps in [
            Refusal::InvalidRequest,
            Refusal::DeviceLimit,
            Refusal::RateLimited,
            Refusal::Unavailable,
            Refusal::Other(403),
            Refusal::Other(404),
            Refusal::Other(500),
        ] {
            assert!(!keeps.ends_license(), "{keeps:?}");
        }
    }

    #[test]
    fn request_body_is_exactly_key_and_device() {
        assert_eq!(
            request_body("KD-7Q4M-2XRT-9HCP-LW3B", DEVICE),
            r#"{"key":"KD-7Q4M-2XRT-9HCP-LW3B","deviceId":"0123456789abcdef0123456789abcdef"}"#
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
                days_left: 6,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, start + DAY_MS - 1),
            Standing::Trial {
                day: 1,
                days_left: 6,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, start + 4 * DAY_MS + 5),
            Standing::Trial {
                day: 5,
                days_left: 2,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, ends_ms - 1),
            Standing::Trial {
                day: 7,
                days_left: 0,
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
                days_left: 6,
                ends_ms
            }
        );
        assert_eq!(
            standing(false, start, i64::MIN),
            Standing::Trial {
                day: 1,
                days_left: 6,
                ends_ms
            }
        );
        assert_eq!(standing(false, i64::MIN, i64::MAX), Standing::TrialEnded);
        assert_eq!(
            standing(false, i64::MAX, 0),
            Standing::Trial {
                day: 1,
                days_left: 6,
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
}
