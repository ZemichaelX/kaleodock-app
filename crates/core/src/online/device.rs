//! Signing in once in the browser with a short code (OAuth 2.0 device
//! flow, RFC 8628). The app holds only a public client ID, never a secret.
//! The tokens that come back are kept in Windows Credential Manager.

use serde::{Deserialize, Serialize};

use super::answer::{Answer, Body, Request, form};
use super::link::on_site;

/// Where a service's device flow lives, and who we are to it.
#[derive(Debug, Clone, Copy)]
pub struct Service {
    pub code_url: &'static str,
    pub token_url: &'static str,
    /// Where its page for the code is, as in `https://github.com/`. No
    /// other site is opened.
    pub site: &'static str,
    pub client_id: &'static str,
    pub user_agent: &'static str,
}

/// A code to type in the browser, and how to ask whether it was.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    /// The device code: whoever holds it gets the token.
    secret: String,
    /// What the user types, like "WDJB-MJHT".
    pub user_code: String,
    pub page: String,
    pub until_ms: i64,
    pub every_ms: i64,
}

/// Without the secret.
impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Code")
            .field("page", &self.page)
            .field("until_ms", &self.until_ms)
            .finish_non_exhaustive()
    }
}

/// What signing in gave: an access token, and the way to a new one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub access: String,
    /// When the access token ends, ms since 1970; `None` never.
    pub access_until_ms: Option<i64>,
    pub refresh: Option<String>,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("access_until_ms", &self.access_until_ms)
            .finish_non_exhaustive()
    }
}

/// A token this close to its end is renewed first.
const MARGIN_MS: i64 = 5 * 60_000;

impl Tokens {
    /// Whether to ask for a new pair before a request. Only the service
    /// says that a sign-in is over: a PC whose clock runs ahead must not
    /// throw one away that is still good.
    #[must_use]
    pub fn needs_renewal(&self, now_ms: i64) -> bool {
        self.refresh.is_some()
            && self
                .access_until_ms
                .is_some_and(|at| at.saturating_sub(MARGIN_MS) <= now_ms)
    }
}

/// How asking for the token went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The user hasn't finished in the browser. Ask again after this, ms.
    Wait(i64),
    Tokens(Tokens),
    /// The user pressed Cancel in the browser.
    Denied,
    /// The code ran out.
    Expired,
    /// The sign-in is over: the service doesn't take the refresh token.
    Ended,
    /// The service refuses the app. No new sign-in works, and one that is
    /// there has not ended by it.
    Failed,
    /// Nothing that counts: a fault on their side, or something between.
    Later,
}

fn post(service: &Service, url: &str, fields: &[(&str, &str)]) -> Request {
    Request {
        url: url.to_owned(),
        headers: vec![
            ("Accept", "application/json".to_owned()),
            ("User-Agent", service.user_agent.to_owned()),
        ],
        body: Body::Form(form(fields)),
    }
}

/// Asks for a code.
#[must_use]
pub fn ask_code(service: &Service, scope: &str) -> Request {
    let mut fields = vec![("client_id", service.client_id)];
    if !scope.is_empty() {
        fields.push(("scope", scope));
    }
    post(service, service.code_url, &fields)
}

#[derive(Deserialize)]
struct CodeAnswer {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: i64,
    interval: Option<i64>,
}

/// Reads the code. The page goes to the browser, so it must be on the
/// service's own site.
#[must_use]
pub fn read_code(service: &Service, answer: &Answer, now_ms: i64) -> Option<Code> {
    let code: CodeAnswer = serde_json::from_str(&answer.body).ok()?;
    if !on_site(&code.verification_uri, service.site) {
        return None;
    }
    Some(Code {
        secret: code.device_code,
        user_code: code.user_code,
        page: code.verification_uri,
        until_ms: now_ms + code.expires_in.clamp(0, 3600) * 1000,
        every_ms: code.interval.unwrap_or(5).clamp(1, 60) * 1000,
    })
}

/// Asks whether the user finished in the browser.
#[must_use]
pub fn ask_tokens(service: &Service, code: &Code) -> Request {
    post(
        service,
        service.token_url,
        &[
            ("client_id", service.client_id),
            ("device_code", &code.secret),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ],
    )
}

/// Asks for a new pair. The old pair ends the moment this is answered, so
/// the new one is saved before it is used.
#[must_use]
pub fn ask_renewal(service: &Service, refresh: &str) -> Request {
    post(
        service,
        service.token_url,
        &[
            ("client_id", service.client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ],
    )
}

#[derive(Default, Deserialize)]
struct TokenAnswer {
    access_token: Option<String>,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
    error: Option<String>,
    interval: Option<i64>,
}

/// Reads the answer to [`ask_tokens`] or [`ask_renewal`]. `every_ms` is
/// how often we ask now. GitHub sends its refusals with status 200, so the
/// words decide, and only the ones in its docs: an error it doesn't name
/// says nothing about the sign-in (KD-096).
///
/// <https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app>
#[must_use]
pub fn read_tokens(answer: &Answer, every_ms: i64, now_ms: i64) -> Asked {
    let read = serde_json::from_str::<TokenAnswer>(&answer.body).unwrap_or_default();
    if let Some(access) = read.access_token.filter(|token| !token.is_empty()) {
        let until = |seconds: Option<i64>| seconds.map(|s| now_ms.saturating_add(s * 1000));
        return Asked::Tokens(Tokens {
            access,
            access_until_ms: until(read.expires_in),
            refresh: read.refresh_token.filter(|token| !token.is_empty()),
        });
    }
    let slower = Asked::Wait(
        read.interval
            .map_or(0, |seconds| seconds.clamp(1, 120) * 1000)
            .max(every_ms + 5000),
    );
    // Asked too often, or a fault of theirs: whatever the words are.
    match answer.status {
        429 => return slower,
        500.. => return Asked::Later,
        _ => {}
    }
    match read.error.as_deref() {
        Some("authorization_pending") => Asked::Wait(every_ms),
        Some("slow_down") => slower,
        Some("access_denied") => Asked::Denied,
        Some("expired_token") => Asked::Expired,
        Some("bad_refresh_token" | "unauthorized") => Asked::Ended,
        Some(
            "incorrect_client_credentials"
            | "incorrect_device_code"
            | "bad_verification_code"
            | "device_flow_disabled"
            | "unsupported_grant_type"
            | "unverified_user_email",
        ) => Asked::Failed,
        _ => Asked::Later,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVICE: Service = Service {
        code_url: "https://example.com/code",
        token_url: "https://example.com/token",
        site: "https://example.com/",
        client_id: "app",
        user_agent: "KaleoDock/test",
    };
    const NOW: i64 = 1_000_000;

    fn body(body: &str) -> Answer {
        Answer {
            status: 200,
            headers: Vec::new(),
            body: body.to_owned(),
        }
    }

    fn code() -> Option<Code> {
        read_code(
            &SERVICE,
            &body(
                r#"{"device_code":"dev","user_code":"WDJB-MJHT","verification_uri":"https://example.com/device","expires_in":900,"interval":5}"#,
            ),
            NOW,
        )
    }

    #[test]
    fn reads_the_code_and_asks_with_it() {
        let Some(code) = code() else {
            unreachable!("the code reads")
        };
        assert_eq!(code.user_code, "WDJB-MJHT");
        assert_eq!(code.until_ms, NOW + 900_000);
        assert_eq!(code.every_ms, 5000);
        assert!(!format!("{code:?}").contains("dev\""));
        let ask = ask_tokens(&SERVICE, &code);
        assert_eq!(
            ask.body,
            Body::Form(
                "client_id=app&device_code=dev&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"
                    .into()
            )
        );
    }

    #[test]
    fn a_page_on_another_site_is_refused() {
        for page in [
            "file:///c:/x",
            "http://example.com/device",
            "https://example.com.example.org/device",
            "https://example.com/device --flag",
        ] {
            let answer = body(&format!(
                r#"{{"device_code":"d","user_code":"u","verification_uri":"{page}","expires_in":900}}"#
            ));
            assert_eq!(read_code(&SERVICE, &answer, NOW), None, "{page}");
        }
    }

    #[test]
    fn follows_the_waiting() {
        let read = |text: &str| read_tokens(&body(text), 5000, NOW);
        assert_eq!(
            read(r#"{"error":"authorization_pending"}"#),
            Asked::Wait(5000)
        );
        assert_eq!(read(r#"{"error":"slow_down"}"#), Asked::Wait(10_000));
        assert_eq!(
            read(r#"{"error":"slow_down","interval":20}"#),
            Asked::Wait(20_000)
        );
        assert_eq!(read(r#"{"error":"access_denied"}"#), Asked::Denied);
        assert_eq!(read(r#"{"error":"expired_token"}"#), Asked::Expired);
        assert_eq!(
            read(r#"{"error":"incorrect_client_credentials"}"#),
            Asked::Failed
        );
        assert_eq!(read("<html>"), Asked::Later);
        assert_eq!(read("{}"), Asked::Later);
    }

    #[test]
    fn only_words_from_the_docs_end_a_sign_in() {
        let read = |status, text: &str| {
            let answer = Answer {
                status,
                ..body(text)
            };
            read_tokens(&answer, 5000, NOW)
        };
        let ended = r#"{"error":"bad_refresh_token"}"#;
        assert_eq!(read(200, ended), Asked::Ended);
        assert_eq!(read(401, r#"{"error":"unauthorized"}"#), Asked::Ended);
        for error in [
            "server_error",
            "temporarily_unavailable",
            "Internal Server Error",
            "",
        ] {
            let text = format!(r#"{{"error":"{error}"}}"#);
            for status in [200, 400, 403, 500, 502, 503] {
                assert_eq!(read(status, &text), Asked::Later, "{status} {error}");
            }
        }
        // Whatever a fault of theirs says.
        assert_eq!(read(500, ended), Asked::Later);
        assert_eq!(read(503, ended), Asked::Later);
        assert_eq!(read(429, ended), Asked::Wait(10_000));
    }

    #[test]
    fn tokens_are_renewed_before_they_end_and_then_the_user_signs_in() {
        let Asked::Tokens(tokens) = read_tokens(
            &body(
                r#"{"access_token":"ghu_a","expires_in":28800,"refresh_token":"ghr_b","refresh_token_expires_in":15897600,"token_type":"bearer","scope":""}"#,
            ),
            5000,
            NOW,
        ) else {
            unreachable!("the tokens read")
        };
        assert!(!format!("{tokens:?}").contains("gh"));
        assert!(!tokens.needs_renewal(NOW));
        assert!(tokens.needs_renewal(NOW + 28_600_000));
        let forever = Tokens {
            access: "a".into(),
            access_until_ms: None,
            refresh: None,
        };
        assert!(!forever.needs_renewal(i64::MAX));
    }
}
