//! A request and its answer, apart from whatever sends them.

use crate::weather::http_or_iso_ms;

/// What a widget asks of a service. Only https addresses are ever made.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Body,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Body {
    /// A GET.
    None,
    /// A POST of JSON.
    Json(String),
    /// A POST of form fields, already encoded.
    Form(String),
}

/// Its kind alone: a sign-in's form holds the code or a token.
impl std::fmt::Debug for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Json(_) => "Json(..)",
            Self::Form(_) => "Form(..)",
        })
    }
}

/// Without the header values and the body: either can hold a token, and
/// this is what a log line would print.
impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| *name).collect();
        f.debug_struct("Request")
            .field("url", &self.url)
            .field("headers", &names)
            .finish_non_exhaustive()
    }
}

/// What came back.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// As with [`Request`]: a sign-in's answer holds the tokens.
impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Answer")
            .field("status", &self.status)
            .field("headers", &names)
            .finish_non_exhaustive()
    }
}

impl Answer {
    /// A header's value, whatever the case of its name.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    }

    /// The service's own time when it answered, ms since 1970.
    #[must_use]
    pub fn date_ms(&self) -> Option<i64> {
        self.header("date").and_then(http_or_iso_ms)
    }

    /// How long from the answer to a time in it. Both are the service's, so
    /// that a PC whose clock is wrong waits as long as any other; only an
    /// answer without a date is held against the PC's.
    #[must_use]
    pub fn until(&self, at_ms: i64, now_ms: i64) -> i64 {
        at_ms.saturating_sub(self.date_ms().unwrap_or(now_ms))
    }

    /// Where a redirect from `from` leads: to another https address, or to
    /// another path of the same host. Nowhere else, so nothing asked over
    /// https is ever asked again in the clear.
    #[must_use]
    pub fn leads_to(&self, from: &str) -> Option<String> {
        if !matches!(self.status, 301 | 302 | 303 | 307 | 308) {
            return None;
        }
        let to = self.header("location")?;
        if to.starts_with("https://") {
            return Some(to.to_owned());
        }
        if let Some(rest) = to.strip_prefix("//") {
            return Some(format!("https://{rest}"));
        }
        let host = from
            .strip_prefix("https://")?
            .split(['/', '?', '#'])
            .next()?;
        to.starts_with('/').then(|| format!("https://{host}{to}"))
    }

    fn number(&self, name: &str) -> Option<i64> {
        self.header(name)?.parse().ok()
    }
}

/// How a request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// There is a new answer to read.
    Fresh,
    /// Nothing changed since the last answer (304).
    Same,
    /// The service no longer takes the token.
    SignedOut,
    /// Asked too often. Not before this time, ms since 1970, when it said.
    Limited(Option<i64>),
    /// The service said no, or had a fault of its own.
    Refused,
    /// It sent whole data in a form this version doesn't know ([`unread`]).
    Unreadable,
    /// It sent data that was made long ago.
    Old,
    /// What was asked about isn't there, or isn't this account's to see.
    /// Only a reading that knows what a 404 means says so.
    Missing,
    /// The service wasn't reached.
    Offline,
}

/// Sorts an answer; `None` is a service that wasn't reached. A 403 is a
/// limit only when its headers say so: GitHub uses it for both.
#[must_use]
pub fn sort(answer: Option<&Answer>, now_ms: i64) -> Outcome {
    let Some(answer) = answer else {
        return Outcome::Offline;
    };
    let again = again_at(answer, now_ms);
    match answer.status {
        200..=299 => Outcome::Fresh,
        304 => Outcome::Same,
        401 => Outcome::SignedOut,
        429 => Outcome::Limited(again),
        403 if again.is_some() => Outcome::Limited(again),
        _ => Outcome::Refused,
    }
}

/// How an answer ended that gave no reading. Whole data that doesn't read
/// has another form than we know, and stays so. Nothing at all, a web page
/// where data belongs, or data that breaks off is a bad moment of theirs.
#[must_use]
pub fn unread(answer: &Answer) -> Outcome {
    let body = answer.body.trim_start_matches('\u{feff}').trim();
    let whole = if body.starts_with(['{', '[']) {
        serde_json::from_str::<serde::de::IgnoredAny>(body).is_ok()
    } else {
        // The last tag of an XML file closes its first.
        let page = |word: &str| {
            body.get(..word.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(word))
        };
        body.starts_with('<')
            && !page("<!doctype html")
            && !page("<html")
            && body.ends_with('>')
            && body
                .rfind('<')
                .and_then(|at| body.get(at..))
                .is_some_and(|tag| tag.starts_with("</"))
    };
    if whole {
        Outcome::Unreadable
    } else {
        Outcome::Refused
    }
}

/// When the answer says to come back, on the PC's clock: `Retry-After` in
/// seconds or as a date, or the limit's reset time once none are left.
fn again_at(answer: &Answer, now_ms: i64) -> Option<i64> {
    let on_our_clock = |at: i64| now_ms.saturating_add(answer.until(at, now_ms).max(0));
    if let Some(seconds) = answer.number("retry-after") {
        return Some(now_ms.saturating_add(seconds.max(0).saturating_mul(1000)));
    }
    if let Some(at) = answer.header("retry-after").and_then(http_or_iso_ms) {
        return Some(on_our_clock(at));
    }
    if answer.number("x-ratelimit-remaining") == Some(0) {
        return answer
            .number("x-ratelimit-reset")
            .map(|seconds| on_our_clock(seconds.saturating_mul(1000)));
    }
    None
}

/// An answer's bytes as text. Services write UTF-8; a page that doesn't is
/// read as Windows-1252, as browsers do with one that says nothing.
#[must_use]
pub fn text(bytes: Vec<u8>) -> String {
    /// What Windows-1252 has in place of 0x80 to 0x9F.
    const MARKS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    String::from_utf8(bytes).unwrap_or_else(|err| {
        err.as_bytes()
            .iter()
            .map(|byte| match byte {
                0x80..=0x9f => MARKS
                    .chars()
                    .nth(usize::from(byte - 0x80))
                    .unwrap_or(char::from(*byte)),
                _ => char::from(*byte),
            })
            .collect()
    })
}

/// `text` as a form field's value (RFC 3986 unreserved marks stay).
#[must_use]
pub fn encode(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Form fields as a request body.
#[must_use]
pub fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000;

    fn answer(status: u16, headers: &[(&str, &str)]) -> Answer {
        Answer {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: String::new(),
        }
    }

    #[test]
    fn sorts_answers() {
        assert_eq!(sort(None, NOW), Outcome::Offline);
        assert_eq!(sort(Some(&answer(200, &[])), NOW), Outcome::Fresh);
        assert_eq!(sort(Some(&answer(304, &[])), NOW), Outcome::Same);
        assert_eq!(sort(Some(&answer(401, &[])), NOW), Outcome::SignedOut);
        assert_eq!(sort(Some(&answer(500, &[])), NOW), Outcome::Refused);
    }

    #[test]
    fn tells_a_new_form_from_a_bad_moment() {
        let of = |body: &str| {
            unread(&Answer {
                body: body.into(),
                ..answer(200, &[])
            })
        };
        for changed in [
            r#"{"forecast":[]}"#,
            "[]",
            " {}\n",
            "\u{feff}<?xml version='1.0'?>\n<Rates><Rate/></Rates>\n",
        ] {
            assert_eq!(of(changed), Outcome::Unreadable, "{changed}");
        }
        for broken in [
            "",
            " \r\n ",
            r#"{"properties":{"timeseries":[{"ti"#,
            "<!DOCTYPE HTML><html><body>Maintenance</body></html>",
            "\n<HTML><body>Sign in to this network</body></HTML>",
            "<?xml version='1.0'?><Rates><Rate/>",
            "<?xml version='1.0'?><Rates></Ra",
            "Service unavailable",
        ] {
            assert_eq!(of(broken), Outcome::Refused, "{broken}");
        }
    }

    #[test]
    fn a_redirect_stays_on_https() {
        let to = |status, place| {
            answer(status, &[("Location", place)]).leads_to("https://a.example/x/y.ics?z")
        };
        assert_eq!(
            to(302, "https://b.example/c").as_deref(),
            Some("https://b.example/c")
        );
        assert_eq!(to(301, "/c?d").as_deref(), Some("https://a.example/c?d"));
        assert_eq!(
            to(307, "//b.example/c").as_deref(),
            Some("https://b.example/c")
        );
        assert_eq!(to(302, "http://b.example/c"), None);
        assert_eq!(to(302, "file:///c"), None);
        assert_eq!(to(200, "https://b.example/c"), None);
        assert_eq!(answer(302, &[]).leads_to("https://a.example/"), None);
    }

    #[test]
    fn a_403_is_a_limit_only_when_it_says_so() {
        assert_eq!(sort(Some(&answer(403, &[])), NOW), Outcome::Refused);
        let left = answer(
            403,
            &[
                ("X-RateLimit-Remaining", "12"),
                ("X-RateLimit-Reset", "9000"),
            ],
        );
        assert_eq!(sort(Some(&left), NOW), Outcome::Refused);
        let none_left = answer(
            403,
            &[
                ("X-RateLimit-Remaining", "0"),
                ("X-RateLimit-Reset", "9000"),
            ],
        );
        assert_eq!(
            sort(Some(&none_left), NOW),
            Outcome::Limited(Some(9_000_000))
        );
        let later = answer(403, &[("retry-after", "60")]);
        assert_eq!(
            sort(Some(&later), NOW),
            Outcome::Limited(Some(NOW + 60_000))
        );
        assert_eq!(sort(Some(&answer(429, &[])), NOW), Outcome::Limited(None));
    }

    #[test]
    fn a_limit_lasts_as_long_whatever_the_pcs_clock_says() {
        // The service: 21:00:00, and again from 21:10:00.
        let date = ("Date", "Mon, 21 Dec 2026 21:00:00 GMT");
        let reset = http_or_iso_ms("2026-12-21T21:10:00Z").unwrap_or_default() / 1000;
        let limits = [
            vec![
                date,
                ("X-RateLimit-Remaining", "0"),
                (
                    "X-RateLimit-Reset",
                    Box::leak(reset.to_string().into_boxed_str()),
                ),
            ],
            vec![date, ("Retry-After", "Mon, 21 Dec 2026 21:10:00 GMT")],
            vec![date, ("Retry-After", "600")],
        ];
        for headers in limits {
            for now in [0, reset * 1000 - 600_000, reset * 2000] {
                assert_eq!(
                    sort(Some(&answer(429, &headers)), now),
                    Outcome::Limited(Some(now + 600_000)),
                    "{headers:?}"
                );
            }
        }
        // A date in the past is now.
        let past = [date, ("Retry-After", "Mon, 21 Dec 2026 20:00:00 GMT")];
        assert_eq!(
            sort(Some(&answer(503, &past)), NOW),
            Outcome::Refused,
            "not a limit"
        );
        assert_eq!(
            sort(Some(&answer(429, &past)), NOW),
            Outcome::Limited(Some(NOW))
        );
    }

    #[test]
    fn a_request_never_prints_its_token() {
        let request = Request {
            url: "https://api.example.com/".into(),
            headers: vec![("Authorization", "Bearer very-secret".into())],
            body: Body::Form("refresh_token=also-secret".into()),
        };
        let printed = format!("{request:?}");
        assert!(printed.contains("Authorization"));
        assert!(!printed.contains("secret"), "{printed}");
        assert!(!format!("{:?}", request.body).contains("secret"));
        let answer = Answer {
            status: 200,
            headers: vec![("Set-Cookie".into(), "secret=1".into())],
            body: r#"{"access_token":"very-secret"}"#.into(),
        };
        let printed = format!("{answer:?}");
        assert!(printed.contains("200") && printed.contains("Set-Cookie"));
        assert!(!printed.contains("secret"), "{printed}");
    }

    #[test]
    fn reads_bytes_that_arent_utf_8_as_browsers_do() {
        assert_eq!(text("“é”".into()), "“é”");
        assert_eq!(text(vec![0x93, 0xe9, 0x94, b' ', 0x80, 0x9f]), "“é” €Ÿ");
    }

    #[test]
    fn encodes_form_fields() {
        assert_eq!(
            form(&[("grant_type", "urn:ietf:x"), ("a b", "ø&=")]),
            "grant_type=urn%3Aietf%3Ax&a%20b=%C3%B8%26%3D"
        );
    }
}
