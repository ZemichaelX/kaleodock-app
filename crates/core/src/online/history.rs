//! On this day: what happened on today's date, from the list Wikipedia's
//! editors keep for its front page. Asked once a day, each PC at a time of
//! its own in the day's first hours, not all of them at midnight; until then
//! the list before it stays, with its date. No account.

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
use serde_json::Value;

use super::answer::{Body, Outcome, Request, sort, unread};
use super::desk::{Desk, Got, Reading};
use super::link::on_site;
use super::poll::Health;
use super::{Net, account::Clock};
use crate::outside;

const DAY: i64 = 24 * 3_600_000;
/// The PCs ask for a new day's list over this long after their midnight.
const SPREAD: i64 = 4 * 3_600_000;
/// The most events told.
const MOST: usize = 12;

/// An event of that day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Negative before the year 1.
    pub year: i32,
    pub text: String,
    /// The article it is about.
    pub link: String,
}

/// A list, and the day of any year it is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub month: u32,
    pub day: u32,
    pub events: Vec<Event>,
}

#[derive(Deserialize)]
struct Feed {
    /// Read one by one: an event in a form we don't know is left out.
    selected: Vec<Value>,
}

#[derive(Deserialize)]
struct Raw {
    text: String,
    year: Option<i32>,
    #[serde(default)]
    pages: Vec<Article>,
}

#[derive(Deserialize)]
struct Article {
    content_urls: Option<Urls>,
}

#[derive(Deserialize)]
struct Urls {
    desktop: Option<Url>,
}

#[derive(Deserialize)]
struct Url {
    page: String,
}

/// The day's events, the shortest first: they fit a widget, and are said
/// in one breath. `None` when the answer isn't one, or no event in it reads.
fn read(json: &str, day: &str) -> Option<Vec<Event>> {
    let feed: Feed = serde_json::from_str(json).ok()?;
    let none = feed.selected.is_empty();
    let mut events: Vec<Event> = feed
        .selected
        .into_iter()
        .filter_map(|raw| serde_json::from_value::<Raw>(raw).ok())
        .filter_map(|raw| {
            let link = raw
                .pages
                .into_iter()
                .find_map(|article| Some(article.content_urls?.desktop?.page))
                .filter(|page| on_site(page, "https://en.wikipedia.org/"))
                .unwrap_or_else(|| day.to_owned());
            Some(Event {
                year: raw.year?,
                text: outside::words(plain(&raw.text)),
                link,
            })
        })
        .filter(|event| !event.text.is_empty())
        .collect();
    if events.is_empty() && !none {
        return None;
    }
    events.sort_by_key(|event| event.text.chars().count());
    events.truncate(MOST);
    Some(events)
}

/// Without the notes on a picture the widget doesn't show, such as
/// "(pictured)" and "(wreckage pictured)".
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let (before, from) = rest.split_at(open);
        let Some(close) = from.find(')') else { break };
        let (note, after) = from.split_at(close + 1);
        if note.trim_end_matches(')').ends_with("pictured") {
            out.push_str(before.trim_end());
        } else {
            out.push_str(before);
            out.push_str(note);
        }
        rest = after;
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Wikipedia, and what it said last.
pub struct Wikipedia {
    net: &'static dyn Net,
    clock: &'static dyn Clock,
    user_agent: &'static str,
    desk: Desk<(u32, u32), Vec<Event>>,
    /// The last list with anything on it, and when it came.
    kept: Mutex<Option<(Day, i64)>>,
}

impl Wikipedia {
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
            desk: Desk::new(2),
            kept: Mutex::new(None),
        }
    }

    /// What happened on this day of any year, which began at `midnight_ms`
    /// where the PC is. Until this PC's turn, and while Wikipedia doesn't
    /// answer, the last list there was. `None` when there is no such day.
    /// May wait for the network: call it off the UI.
    pub fn on(&self, month: u32, day: u32, midnight_ms: i64) -> Option<Reading<Day>> {
        let name = MONTHS.get(usize::try_from(month).ok()?.checked_sub(1)?)?;
        if !(1..=31).contains(&day) {
            return None;
        }
        let now = || self.clock.now_ms();
        let kept = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let turn = midnight_ms.saturating_add(self.clock.part_of(SPREAD));
        if let Some((last, updated_ms)) = &kept
            && (last.month, last.day) != (month, day)
            && (midnight_ms..turn).contains(&now())
        {
            return Some(Reading {
                value: Some(last.clone()),
                updated_ms: *updated_ms,
                health: Health::Good,
                next_ms: turn,
            });
        }
        let read = self.desk.read(&(month, day), DAY, &now, |_| {
            let answer = self.net.send(&Request {
                url: format!(
                    "https://en.wikipedia.org/api/rest_v1/feed/onthisday/selected/{month:02}/{day:02}"
                ),
                headers: vec![("User-Agent", self.user_agent.to_owned())],
                body: Body::None,
            });
            let outcome = match sort(answer.as_ref(), now()) {
                // There is no signing in here: a 401 is a plain no.
                Outcome::SignedOut => Outcome::Refused,
                outcome => outcome,
            };
            let (Outcome::Fresh, Some(answer)) = (outcome, answer) else {
                return Got::none(outcome);
            };
            let page = format!("https://en.wikipedia.org/wiki/{name}_{day}");
            read(&answer.body, &page).map_or_else(|| Got::none(unread(&answer)), Got::fresh)
        });
        let (value, updated_ms) = match (read.value, kept) {
            (Some(events), _) => {
                let list = Day { month, day, events };
                if !list.events.is_empty() {
                    *self.kept.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some((list.clone(), read.updated_ms));
                }
                (Some(list), read.updated_ms)
            }
            (None, Some((last, at))) => (Some(last), at),
            (None, None) => (None, read.updated_ms),
        };
        Some(Reading {
            value,
            updated_ms,
            health: read.health,
            next_ms: read.next_ms,
        })
    }

    pub fn back_online(&self) {
        self.desk.back_online();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::PoisonError;
    use std::sync::atomic::{AtomicI64, AtomicU16, Ordering};

    use super::super::answer::Answer;
    use super::super::poll::Health;
    use super::*;

    const FIXTURE: &str = include_str!("fixtures/onthisday-12-05.json");
    const PAGE: &str = "https://en.wikipedia.org/wiki/December_5";

    #[test]
    fn reads_the_day_with_the_shortest_first() {
        let events = read(FIXTURE, PAGE).unwrap_or_default();
        let years: Vec<i32> = events.iter().map(|event| event.year).collect();
        assert_eq!(years, [1933, 1952, 1945, 1848, 1492, -63]);
        assert_eq!(
            events.first().map(|event| event.link.as_str()),
            Some("https://en.wikipedia.org/wiki/Prohibition_in_the_United_States")
        );
        // No article of its own, or one that isn't Wikipedia's.
        assert_eq!(events.get(4).map(|event| event.link.as_str()), Some(PAGE));
        assert_eq!(events.get(5).map(|event| event.link.as_str()), Some(PAGE));
        assert_eq!(read("<html>", PAGE), None);
    }

    #[test]
    fn leaves_out_what_is_said_of_a_picture() {
        assert_eq!(
            plain("Flight 19 (bomber pictured) vanished (never found)."),
            "Flight 19 vanished (never found)."
        );
        assert_eq!(plain("An open (bracket"), "An open (bracket");
    }

    struct Fake {
        now: AtomicI64,
        status: AtomicU16,
        asked: Mutex<Vec<String>>,
    }
    impl Net for Fake {
        fn send(&self, request: &Request) -> Option<Answer> {
            self.asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(request.url.clone());
            Some(Answer {
                status: self.status.load(Ordering::SeqCst),
                headers: Vec::new(),
                body: FIXTURE.to_owned(),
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
    fn asks_once_a_day_and_not_for_days_that_arent() {
        static FAKE: Fake = Fake {
            now: AtomicI64::new(0),
            status: AtomicU16::new(200),
            asked: Mutex::new(Vec::new()),
        };
        let wiki = Wikipedia::new(&FAKE, &FAKE, "test");
        for (month, day) in [(0, 5), (13, 5), (12, 0), (12, 32)] {
            assert_eq!(wiki.on(month, day, 0), None);
        }
        let first = wiki.on(12, 5, 0);
        assert_eq!(first.map(|read| read.health), Some(Health::Good));
        FAKE.now.store(DAY - 1, Ordering::SeqCst);
        wiki.on(12, 5, 0);
        FAKE.status.store(429, Ordering::SeqCst);
        let limited = wiki.on(3, 1, 0);
        assert_eq!(limited.map(|read| read.health), Some(Health::Limited));
        let asked = FAKE.asked.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(
            *asked,
            [
                "https://en.wikipedia.org/api/rest_v1/feed/onthisday/selected/12/05",
                "https://en.wikipedia.org/api/rest_v1/feed/onthisday/selected/03/01"
            ]
        );
    }

    #[test]
    fn broken_copies_lose_an_event_or_the_list_and_never_a_year() {
        let count = |from: &str, to: &str| {
            assert!(FIXTURE.contains(from), "{from}");
            read(&FIXTURE.replace(from, to), PAGE).map(|events| events.len())
        };
        assert_eq!(count("\"year\": 1952", "\"year\": \"1952\""), Some(5));
        assert_eq!(count("\"year\": 1952", "\"date\": 1952"), Some(5));
        assert_eq!(count("\"year\"", "\"when\""), None);
        assert_eq!(count("\"text\"", "\"title\""), None);
        assert_eq!(count("\"selected\"", "\"events\""), None);
        assert_eq!(read(r#"{"selected":[]}"#, PAGE), Some(Vec::new()));
        assert_eq!(read("", PAGE), None);
    }

    /// A PC whose turn comes 60% into the time.
    struct Sixth(Fake);

    impl Net for Sixth {
        fn send(&self, request: &Request) -> Option<Answer> {
            self.0.send(request)
        }
    }
    impl Clock for Sixth {
        fn now_ms(&self) -> i64 {
            self.0.now_ms()
        }
        fn sleep_ms(&self, _: i64) {}
        fn turn(&self) -> i64 {
            600
        }
    }

    #[test]
    fn a_new_day_is_asked_for_at_the_pcs_own_time_and_yesterday_stays_with_its_date() {
        static PC: Sixth = Sixth(Fake {
            now: AtomicI64::new(DAY / 2),
            status: AtomicU16::new(200),
            asked: Mutex::new(Vec::new()),
        });
        const TURN: i64 = DAY + 144 * 60_000;
        let asked = || PC.0.asked.lock().map_or(0, |asked| asked.len());
        let at = |now| PC.0.now.store(now, Ordering::SeqCst);
        let wiki = Wikipedia::new(&PC, &PC, "test");
        let of = |day, midnight| {
            let read = wiki.on(12, day, midnight);
            let read = read.unwrap_or_else(|| unreachable!("a day there is"));
            (read.value.map(|list| list.day), read.health, read.next_ms)
        };
        // Nothing kept: at once.
        assert_eq!(of(5, 0).0, Some(5));
        // Midnight: yesterday's, until this PC's turn.
        at(DAY);
        assert_eq!(of(6, DAY), (Some(5), Health::Good, TURN));
        at(TURN - 1);
        assert_eq!(of(6, DAY).0, Some(5));
        assert_eq!(asked(), 1);
        // Its turn, and no answer: still yesterday's, and it says so.
        PC.0.status.store(503, Ordering::SeqCst);
        at(TURN);
        let (day, health, next) = of(6, DAY);
        assert_eq!((day, health), (Some(5), Health::Refused));
        PC.0.status.store(200, Ordering::SeqCst);
        at(next);
        assert_eq!(of(6, DAY).0, Some(6));
        assert_eq!(asked(), 3);
    }
}
