//! The weather: MET Norway's forecast for the cities the weather widgets
//! show, one reading for each city, shared by every widget. No account. As
//! MET's terms ask: the app's name in each request, no more than 4 decimals
//! of a position, and no new request before the last answer runs out, then
//! with `If-Modified-Since`.

use std::sync::Arc;

use super::answer::{Answer, Body, Outcome, Request, sort, unread};
use super::desk::{Desk, Got, Reading};
use super::{Net, account::Clock};
use crate::weather::{Forecast, http_or_iso_ms, parse};

const MINUTE: i64 = 60_000;
/// No sooner than this, whatever `Expires` says.
const LEAST: i64 = 10 * MINUTE;
/// How long an answer lasts that doesn't say.
const USUAL: i64 = 30 * MINUTE;
/// The longest an answer is taken at its word.
const MOST: i64 = 6 * 60 * MINUTE;
/// MET makes a new forecast several times a day. One that is older than
/// this is an old one, however well it was sent.
const OLD: i64 = 24 * 60 * MINUTE;
/// Forecasts kept, one for each city.
const PLACES: usize = 8;

/// A forecast as last read, and what to say when asking for it again.
#[derive(Clone)]
struct Kept {
    forecast: Arc<Forecast>,
    modified: Option<String>,
}

pub struct Met {
    net: &'static dyn Net,
    clock: &'static dyn Clock,
    user_agent: &'static str,
    desk: Desk<String, Kept>,
}

/// After an answer has run out, the PCs ask again over this long. Many a
/// city's answer runs out in the same minute.
const SPREAD: i64 = 10 * MINUTE;

/// How long until the answer runs out, and it is this PC's turn.
fn wait(answer: &Answer, now_ms: i64, later: i64) -> i64 {
    answer
        .header("expires")
        .and_then(http_or_iso_ms)
        .map_or(USUAL, |at| answer.until(at, now_ms))
        .saturating_add(later)
        .clamp(LEAST, MOST)
}

/// How long ago MET made the forecast. One that doesn't say was made by
/// its first hour.
fn age(forecast: &Forecast, answer: &Answer, now_ms: i64) -> i64 {
    let first = forecast.hours.first().map(|hour| hour.time_ms);
    let made = forecast.made_ms.or(first);
    made.map_or(0, |at| answer.until(at, now_ms).saturating_neg())
}

impl Met {
    #[must_use]
    pub const fn new(
        net: &'static dyn Net,
        clock: &'static dyn Clock,
        user_agent: &'static str,
    ) -> Self {
        Self {
            net,
            clock,
            user_agent,
            desk: Desk::new(PLACES),
        }
    }

    /// The forecast for a place. May wait for the network: call it off the
    /// UI.
    pub fn forecast(&self, latitude: f64, longitude: f64) -> Reading<Arc<Forecast>> {
        let at = format!("lat={latitude:.4}&lon={longitude:.4}");
        let now = || self.clock.now_ms();
        let read = self.desk.read(&at, USUAL, &now, |last| {
            let mut headers = vec![("User-Agent", self.user_agent.to_owned())];
            if let Some(since) = last.and_then(|kept| kept.modified.clone()) {
                headers.push(("If-Modified-Since", since));
            }
            let answer = self.net.send(&Request {
                url: format!("https://api.met.no/weatherapi/locationforecast/2.0/complete?{at}"),
                headers,
                body: Body::None,
            });
            let outcome = match sort(answer.as_ref(), now()) {
                // There is no signing in here: a 401 is a plain no.
                Outcome::SignedOut => Outcome::Refused,
                outcome => outcome,
            };
            let (Outcome::Fresh | Outcome::Same, Some(answer)) = (outcome, answer) else {
                return Got::none(outcome);
            };
            let every_ms = Some(wait(&answer, now(), self.clock.part_of(SPREAD)));
            let kept = match last {
                Some(kept) if outcome == Outcome::Same => kept.clone(),
                _ => {
                    let Ok(forecast) = parse(&answer.body) else {
                        return Got::none(unread(&answer));
                    };
                    Kept {
                        forecast: Arc::new(forecast),
                        modified: answer.header("last-modified").map(str::to_owned),
                    }
                }
            };
            let age = age(&kept.forecast, &answer, now());
            let got = if age > OLD {
                Got::old(kept, now() - age)
            } else {
                Got::fresh(kept)
            };
            Got { every_ms, ..got }
        });
        Reading {
            value: read.value.map(|kept| kept.forecast),
            updated_ms: read.updated_ms,
            health: read.health,
            next_ms: read.next_ms,
        }
    }

    /// Windows is back on the network: the next question is asked at once.
    pub fn back_online(&self) {
        self.desk.back_online();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicU16, Ordering};
    use std::sync::{Mutex, PoisonError};

    use super::super::poll::Health;
    use super::*;

    const ONE_HOUR: &str = r#"{"properties":{"timeseries":[{"time":"2026-12-21T21:00:00Z","data":{"instant":{"details":{"air_temperature":4.2}},"next_1_hours":{"summary":{"symbol_code":"cloudy"},"details":{"precipitation_amount":0}}}}]}}"#;

    /// MET on 21 December 2026 at 21:00 by its own clock, whatever the PC
    /// says.
    struct Fake {
        now: AtomicI64,
        /// 0 is no network, 1 a web page, 2 a forecast in another form,
        /// 3 one that was made three days before.
        status: AtomicU16,
        sent: Mutex<Vec<Request>>,
    }

    impl Fake {
        const fn new() -> Self {
            Self {
                now: AtomicI64::new(1_797_886_800_000),
                status: AtomicU16::new(200),
                sent: Mutex::new(Vec::new()),
            }
        }
        fn met(&'static self) -> Met {
            Met::new(self, self, "KaleoDock/test")
        }
        fn sent(&self) -> Vec<Request> {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
        fn says(&self, status: u16) {
            self.status.store(status, Ordering::SeqCst);
        }
        fn later(&self, ms: i64) {
            self.now.fetch_add(ms, Ordering::SeqCst);
        }
    }

    impl Net for Fake {
        fn send(&self, request: &Request) -> Option<Answer> {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(request.clone());
            let status = self.status.load(Ordering::SeqCst);
            let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
            (status != 0).then(|| Answer {
                status: if status < 4 { 200 } else { status },
                headers: vec![
                    header("Date", "Mon, 21 Dec 2026 21:00:00 GMT"),
                    header("Expires", "Mon, 21 Dec 2026 21:32:00 GMT"),
                    header("Last-Modified", "Mon, 21 Dec 2026 20:55:00 GMT"),
                ],
                body: match status {
                    200 => ONE_HOUR.into(),
                    2 => ONE_HOUR.replace("timeseries", "series"),
                    3 => ONE_HOUR.replace(
                        "\"timeseries\"",
                        "\"meta\":{\"updated_at\":\"2026-12-18T21:00:00Z\"},\"timeseries\"",
                    ),
                    _ => "<html>Maintenance</html>".into(),
                },
            })
        }
    }

    impl Clock for Fake {
        fn now_ms(&self) -> i64 {
            self.now.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _: i64) {}
    }

    #[test]
    fn asks_as_mets_terms_say() {
        static FAKE: Fake = Fake::new();
        let met = FAKE.met();
        let first = met.forecast(40.712_345, -74.006);
        assert_eq!(first.health, Health::Good);
        assert_eq!(first.next_ms, FAKE.now_ms() + 32 * MINUTE);
        assert_eq!(first.value.as_ref().map(|one| one.hours.len()), Some(1));
        FAKE.later(31 * MINUTE);
        assert_eq!(met.forecast(40.712_345, -74.006), first);
        assert_eq!(
            FAKE.sent(),
            [Request {
                url: "https://api.met.no/weatherapi/locationforecast/2.0/complete?lat=40.7123&lon=-74.0060".into(),
                headers: vec![("User-Agent", "KaleoDock/test".into())],
                body: Body::None,
            }]
        );
        // Nothing new: the same forecast, good for as long again.
        FAKE.later(MINUTE);
        FAKE.says(304);
        let same = met.forecast(40.712_345, -74.006);
        assert_eq!((&same.value, same.health), (&first.value, Health::Good));
        assert_eq!(same.updated_ms, FAKE.now_ms());
        assert_eq!(same.next_ms, FAKE.now_ms() + 32 * MINUTE);
        assert_eq!(
            FAKE.sent()
                .last()
                .and_then(|one| one.headers.last().cloned()),
            Some(("If-Modified-Since", "Mon, 21 Dec 2026 20:55:00 GMT".into()))
        );
    }

    #[test]
    fn trouble_says_why_waits_longer_each_time_and_keeps_the_old_one_with_its_age() {
        static FAKE: Fake = Fake::new();
        let met = FAKE.met();
        let read = || met.forecast(1.0, 2.0);
        let first = read();
        for (status, health, wait) in [
            (0, Health::Offline, 8),
            (503, Health::Refused, 8),
            (401, Health::Refused, 8),
            (1, Health::Refused, 8),
            (429, Health::Limited, 16),
            (0, Health::Offline, 32),
            (0, Health::Offline, 60),
            (0, Health::Offline, 60),
        ] {
            FAKE.says(status);
            FAKE.later(60 * MINUTE);
            let old = read();
            assert_eq!(old.health, health, "{status}");
            assert_eq!(old.value, first.value);
            assert_eq!(old.updated_ms, first.updated_ms);
            assert_eq!(old.next_ms, FAKE.now_ms() + wait * MINUTE, "{status}");
        }
        // Back on the network: at once.
        FAKE.says(200);
        met.back_online();
        assert_eq!(read().health, Health::Good);
        assert_eq!(FAKE.sent().len(), 10);
    }

    #[test]
    fn a_wrong_clock_changes_neither_the_pace_nor_the_asking() {
        const YEAR: i64 = 365 * 24 * 60 * MINUTE;
        static FAKE: Fake = Fake::new();
        let met = FAKE.met();
        FAKE.later(-YEAR);
        let behind = met.forecast(1.0, 2.0);
        assert_eq!(behind.next_ms, FAKE.now_ms() + 32 * MINUTE);
        FAKE.later(2 * YEAR);
        let ahead = met.forecast(1.0, 2.0);
        assert_eq!(ahead.next_ms, FAKE.now_ms() + 32 * MINUTE);
        FAKE.later(-YEAR);
        met.forecast(1.0, 2.0);
        assert_eq!(FAKE.sent().len(), 3, "asked at once when it was put right");
    }

    #[test]
    fn a_new_form_keeps_the_last_forecast_and_says_so_once_it_stays() {
        static FAKE: Fake = Fake::new();
        let met = FAKE.met();
        let first = met.forecast(1.0, 2.0);
        FAKE.says(2);
        for health in [Health::Refused, Health::Refused, Health::Changed] {
            FAKE.later(60 * MINUTE);
            let read = met.forecast(1.0, 2.0);
            assert_eq!(read.health, health);
            assert_eq!(read.value, first.value);
            assert_eq!(read.updated_ms, first.updated_ms);
        }
        FAKE.says(200);
        FAKE.later(60 * MINUTE);
        assert_eq!(met.forecast(1.0, 2.0).health, Health::Good);
    }

    #[test]
    fn a_forecast_made_days_ago_is_as_old_as_it_is_however_wrong_the_clock() {
        const DAY: i64 = 24 * 60 * MINUTE;
        static FAKE: Fake = Fake::new();
        let met = FAKE.met();
        FAKE.later(-300 * DAY);
        FAKE.says(3);
        let read = met.forecast(1.0, 2.0);
        assert_eq!(read.health, Health::Old);
        assert_eq!(read.updated_ms, FAKE.now_ms() - 3 * DAY);
        // MET's own pace, not that of a fault.
        assert_eq!(read.next_ms, FAKE.now_ms() + 32 * MINUTE);
        // Nothing new since is no fresher.
        FAKE.says(304);
        FAKE.later(32 * MINUTE);
        let same = met.forecast(1.0, 2.0);
        assert_eq!((same.health, same.value), (Health::Old, read.value));
    }

    #[test]
    fn asks_a_little_after_the_answer_runs_out_and_never_before() {
        let answer = Answer {
            status: 200,
            headers: vec![
                ("Date".into(), "Mon, 21 Dec 2026 21:00:00 GMT".into()),
                ("Expires".into(), "Mon, 21 Dec 2026 21:32:00 GMT".into()),
            ],
            body: String::new(),
        };
        let now = http_or_iso_ms("2026-12-21T21:00:00Z").unwrap_or(0);
        assert_eq!(wait(&answer, now, 0), 32 * MINUTE);
        assert_eq!(wait(&answer, now, 7 * MINUTE), 39 * MINUTE);
    }
}
