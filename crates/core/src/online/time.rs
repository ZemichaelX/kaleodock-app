//! Whether the PC's clock is wrong, so that a widget can say so. A clock
//! that is far off makes every secure connection fail: the certificates
//! aren't valid yet, or no more. One that is off by hours still connects,
//! and then every "3 h ago" is wrong. The services say what time it is in
//! each answer; nothing is asked for this.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::answer::Answer;

const MINUTE: i64 = 60_000;
/// Nobody minds less than this.
const OFF: i64 = 10 * MINUTE;

/// Services that answer with the time it is. Not a feed's site, whose own
/// clock may be the wrong one, or a file that was stored on the way.
const CLOCKS: [&str; 6] = [
    "calendar.google.com",
    "api.github.com",
    "github.com",
    "api.met.no",
    "api.netlify.com",
    "api.vercel.com",
];
/// Services whose certificates are looked after: when Windows says that one
/// is out of date, it is the PC's date that is.
const WELL_KEPT: [&str; 4] = [
    "www.ecb.europa.eu",
    "en.wikipedia.org",
    "outlook.live.com",
    "outlook.office365.com",
];

/// What the last answer said about the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// It is between these two, ms since 1970.
    Between(i64, i64),
    /// The certificate isn't valid on the PC's date, which was this.
    OutOfDate(i64),
}

impl Said {
    /// Whether the PC's clock is wrong now, `since` after this was said. So
    /// it stops being wrong the moment the user puts it right.
    fn wrong(self, since: Duration, now_ms: i64) -> bool {
        let since = i64::try_from(since.as_millis()).unwrap_or(i64::MAX);
        match self {
            Self::Between(from, to) => {
                now_ms < from.saturating_add(since) - OFF || now_ms > to.saturating_add(since) + OFF
            }
            Self::OutOfDate(then) => (now_ms - then.saturating_add(since)).abs() < MINUTE,
        }
    }
}

static LAST: Mutex<Option<(Instant, Said)>> = Mutex::new(None);

/// The time in an answer. One that was kept on the way says for how long
/// (`Age`); some are given a new `Date` then, and some keep the old one.
fn said(host: &str, answer: &Answer) -> Option<Said> {
    let from = answer.date_ms().filter(|_| CLOCKS.contains(&host))?;
    let age: i64 = answer
        .header("age")
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(0);
    Some(Said::Between(
        from,
        from.saturating_add(age.max(0).saturating_mul(1000)),
    ))
}

/// `host` answered.
pub fn answered(host: &str, answer: &Answer) {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(said) = said(host, answer) {
        *last = Some((Instant::now(), said));
    } else if WELL_KEPT.contains(&host) && matches!(*last, Some((_, Said::OutOfDate(_)))) {
        *last = None;
    }
}

/// Windows says that `host`'s certificate is out of date.
pub fn out_of_date(host: &str, now_ms: i64) {
    if CLOCKS.contains(&host) || WELL_KEPT.contains(&host) {
        *LAST.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((Instant::now(), Said::OutOfDate(now_ms)));
    }
}

/// Whether the PC's clock is wrong, as far as the services have told.
#[must_use]
pub fn wrong(now_ms: i64) -> bool {
    LAST.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some_and(|(at, said)| said.wrong(at.elapsed(), now_ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::http_or_iso_ms;

    const HOUR: i64 = 60 * MINUTE;

    fn answer(headers: &[(&str, &str)]) -> Answer {
        Answer {
            status: 200,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: String::new(),
        }
    }

    #[test]
    fn a_clock_that_is_off_is_told_until_it_is_put_right() {
        let nine = http_or_iso_ms("2026-12-21T21:00:00Z").unwrap_or_default();
        let date = ("Date", "Mon, 21 Dec 2026 21:00:00 GMT");
        let read = said("api.github.com", &answer(&[date]));
        assert_eq!(read, Some(Said::Between(nine, nine)));
        let wrong = |minutes: u64, now: i64| {
            read.is_some_and(|said| said.wrong(Duration::from_mins(minutes), now))
        };
        assert!(!wrong(0, nine));
        assert!(!wrong(0, nine + 9 * MINUTE) && !wrong(0, nine - 9 * MINUTE));
        assert!(wrong(0, nine + HOUR) && wrong(0, nine - HOUR));
        // Half an hour on, by Windows' own count: right is 21:30.
        assert!(!wrong(30, nine + 30 * MINUTE), "put right");
        assert!(wrong(30, nine + 90 * MINUTE), "still an hour ahead");
    }

    #[test]
    fn an_answer_that_was_kept_on_the_way_is_no_wrong_clock() {
        let date = ("Date", "Mon, 21 Dec 2026 21:00:00 GMT");
        let nine = http_or_iso_ms("2026-12-21T21:00:00Z").unwrap_or_default();
        let read = said("api.met.no", &answer(&[date, ("Age", "7200")]));
        for (now, off) in [
            (nine, false),
            (nine + 2 * HOUR, false),
            (nine + 3 * HOUR, true),
            (nine - HOUR, true),
        ] {
            assert_eq!(
                read.map(|said| said.wrong(Duration::ZERO, now)),
                Some(off),
                "{now}"
            );
        }
        assert_eq!(said("blog.example.com", &answer(&[date])), None);
        assert_eq!(said("api.github.com", &answer(&[])), None);
    }

    #[test]
    fn a_certificate_out_of_date_is_a_wrong_clock_until_the_clock_moves() {
        let said = Said::OutOfDate(5 * HOUR);
        assert!(said.wrong(Duration::ZERO, 5 * HOUR));
        assert!(said.wrong(Duration::from_hours(1), 6 * HOUR));
        assert!(!said.wrong(Duration::from_hours(1), 900 * HOUR));
    }

    #[test]
    fn the_last_answer_counts() {
        // The one test that uses what the app does.
        let now = http_or_iso_ms("2026-12-21T21:00:00Z").unwrap_or_default();
        let good = answer(&[("Date", "Mon, 21 Dec 2026 21:00:00 GMT")]);
        out_of_date("blog.example.com", now);
        assert!(!wrong(now), "a blog may have let its own run out");
        out_of_date("www.ecb.europa.eu", now);
        assert!(wrong(now));
        answered("blog.example.com", &good);
        assert!(wrong(now));
        answered("www.ecb.europa.eu", &good);
        assert!(!wrong(now));
        out_of_date("api.met.no", now);
        answered("api.github.com", &good);
        assert!(!wrong(now));
        assert!(wrong(now + HOUR));
    }
}
