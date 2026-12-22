//! RSS feed, Headlines and Read later: reads the feeds and the pages the
//! user follows, and nothing else. No account. The commands in
//! `src-tauri/src/online/feeds.rs` call these one to one.

use std::collections::HashSet;
use std::sync::Arc;

use super::account::Clock;
use super::answer::{Answer, Body, Outcome, Request, sort};
use super::desk::{Desk, Got, Reading};
use super::feed::{self, Feed};
use super::page::{self, Page};
use super::poll::Health;
use super::{Host, Net};

const MINUTE: i64 = 60_000;
/// How often a feed is asked, unless it wants to be asked less.
const EVERY: i64 = 30 * MINUTE;
const LONGEST: i64 = 24 * 60 * MINUTE;
/// The most feeds a widget may follow.
pub const MOST_FEEDS: usize = 30;
/// How many are asked at once.
const TOGETHER: usize = 6;
/// The most stories told, of all feeds.
const MOST_STORIES: usize = 200;
/// How often an address may point to another one.
const HOPS: usize = 5;

/// A feed as last read, and what to say when asking for it again.
#[derive(Clone)]
struct Kept {
    feed: Arc<Feed>,
    etag: Option<String>,
    modified: Option<String>,
}

/// One of the feeds asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    pub url: String,
    pub health: Health,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub title: String,
    pub link: String,
    /// The feed's own name.
    pub source: String,
    /// Which of the feeds.
    pub feed: usize,
    pub at: Option<i64>,
}

/// The feeds of one widget, together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stories {
    pub feeds: Vec<Followed>,
    /// Newest first; those without a date come last.
    pub stories: Vec<Told>,
}

/// What an address the user typed led to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Feed {
        url: String,
        title: String,
    },
    /// Not an address of a web page.
    NoAddress,
    /// The site wasn't reached, or said no.
    NotReached,
    /// A page, without a feed.
    NoFeed,
}

/// A page to read later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub url: String,
    /// `None` when it wasn't reached.
    pub page: Option<Page>,
}

/// An address as typed, as an https one: plain http is never asked.
#[must_use]
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let scheme = ["feed:https://", "feed://", "https://", "http://"]
        .into_iter()
        .find(|scheme| lower.starts_with(scheme))
        .unwrap_or_default();
    let rest = text.get(scheme.len()..)?;
    let host = rest.split(['/', '?', '#']).next()?;
    let fine = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !host.contains([':', '@'])
        && !rest.contains(|one: char| one.is_whitespace() || one.is_control());
    fine.then(|| format!("https://{rest}"))
}

pub struct Feeds {
    net: &'static dyn Net,
    clock: &'static dyn Clock,
    host: &'static dyn Host,
    user_agent: &'static str,
    desk: Desk<String, Kept>,
}

impl Feeds {
    #[must_use]
    pub const fn new(
        net: &'static dyn Net,
        clock: &'static dyn Clock,
        host: &'static dyn Host,
        user_agent: &'static str,
    ) -> Self {
        Self {
            net,
            clock,
            host,
            user_agent,
            desk: Desk::new(3 * MOST_FEEDS),
        }
    }

    /// Asks for `url`, following it where it moved to, over https only.
    /// The answer and the address it came from.
    fn get(
        &self,
        url: &str,
        extra: &[(&'static str, Option<&String>)],
    ) -> Result<(Answer, String), Outcome> {
        let mut url = url.to_owned();
        for _ in 0..HOPS {
            let mut headers = vec![("User-Agent", self.user_agent.to_owned())];
            headers.extend(
                extra
                    .iter()
                    .filter_map(|(name, value)| Some((*name, (*value)?.clone()))),
            );
            let answer = self.net.send(&Request {
                url: url.clone(),
                headers,
                body: Body::None,
            });
            let moved = answer
                .as_ref()
                .filter(|answer| matches!(answer.status, 301 | 302 | 303 | 307 | 308))
                .and_then(|answer| answer.header("location"))
                .and_then(|to| feed::resolve(&url, to));
            if let Some(to) = moved {
                url = address(&to).ok_or(Outcome::Refused)?;
                continue;
            }
            return match (sort(answer.as_ref(), self.clock.now_ms()), answer) {
                (Outcome::Fresh, Some(answer)) => Ok((answer, url)),
                // Nobody signs in to these: a 401 is a plain no.
                (Outcome::SignedOut, _) => Err(Outcome::Refused),
                (outcome, _) => Err(outcome),
            };
        }
        Err(Outcome::Refused)
    }

    fn read_one(&self, url: &str) -> Reading<Kept> {
        let now = || self.clock.now_ms();
        self.desk.read(&url.to_owned(), EVERY, &now, |last| {
            let asked = self.get(
                url,
                &[
                    ("If-None-Match", last.and_then(|kept| kept.etag.as_ref())),
                    (
                        "If-Modified-Since",
                        last.and_then(|kept| kept.modified.as_ref()),
                    ),
                ],
            );
            let (answer, from) = match asked {
                Ok(got) => got,
                Err(outcome) => return Got::none(outcome),
            };
            let Some(feed) = feed::read(&answer.body, &from) else {
                return Got::none(Outcome::Refused);
            };
            let wants = feed.ttl.map_or(EVERY, |ttl| ttl.saturating_mul(MINUTE));
            let header = |name: &str| answer.header(name).map(str::to_owned);
            Got {
                every_ms: Some(wants.clamp(EVERY, LONGEST)),
                ..Got::fresh(Kept {
                    feed: Arc::new(feed),
                    etag: header("etag"),
                    modified: header("last-modified"),
                })
            }
        })
    }

    /// The stories of `urls`, each asked at most every half hour. May wait
    /// for the network: call it off the UI.
    pub fn stories(&self, urls: &[String]) -> Reading<Stories> {
        let urls: Vec<String> = urls
            .iter()
            .filter_map(|url| address(url))
            .take(MOST_FEEDS)
            .collect();
        let mut readings = Vec::with_capacity(urls.len());
        for some in urls.chunks(TOGETHER) {
            std::thread::scope(|scope| {
                let asked: Vec<_> = some
                    .iter()
                    .map(|url| scope.spawn(|| self.read_one(url)))
                    .collect();
                readings.extend(asked.into_iter().map(|one| one.join().ok()));
            });
        }
        together(urls, readings)
    }

    /// The feed at an address, or the one its page names.
    pub fn find(&self, text: &str) -> Found {
        let Some(url) = address(text) else {
            return Found::NoAddress;
        };
        let Ok((answer, from)) = self.get(&url, &[]) else {
            return Found::NotReached;
        };
        if let Some(feed) = feed::read(&answer.body, &from) {
            return Found::Feed {
                url: from,
                title: feed.title,
            };
        }
        let named = feed::named_by(&answer.body, &from).and_then(|url| address(&url));
        let Some(url) = named else {
            return Found::NoFeed;
        };
        match self.get(&url, &[]) {
            Ok((answer, from)) => match feed::read(&answer.body, &from) {
                Some(feed) => Found::Feed {
                    url: from,
                    title: feed.title,
                },
                None => Found::NoFeed,
            },
            Err(_) => Found::NotReached,
        }
    }

    /// What the page at an address the user typed is called and how long it
    /// takes to read. The page may be away: its address is kept anyway.
    pub fn page(&self, text: &str) -> Option<Saved> {
        let url = address(text)?;
        let page = match self.get(&url, &[]) {
            Ok((answer, from)) => Some(page::read(&answer.body, &from)),
            Err(_) => None,
        };
        // Some sites have no https; the browser says so, and asks.
        let plain = text.trim().to_ascii_lowercase().starts_with("http://");
        let url = match url.strip_prefix("https://") {
            Some(rest) if plain && page.is_none() => format!("http://{rest}"),
            _ => url,
        };
        Some(Saved { url, page })
    }

    /// Opens a web page in the browser, and nothing else.
    pub fn open(&self, url: &str) {
        if url.starts_with("https://") || url.starts_with("http://") {
            self.host.open(url);
        }
    }

    /// Windows is back on the network: those that missed it are asked at once.
    pub fn back_online(&self) {
        self.desk.back_online();
    }
}

/// One reading of them all: good while any is, with what every one that
/// came through has told.
fn together(urls: Vec<String>, readings: Vec<Option<Reading<Kept>>>) -> Reading<Stories> {
    let mut stories = Vec::new();
    let mut feeds = Vec::new();
    let mut seen = HashSet::new();
    let mut read = false;
    let mut updated_ms = 0;
    let mut next_ms = i64::MAX;
    for (feed, (url, reading)) in urls.into_iter().zip(readings).enumerate() {
        let health = reading.as_ref().map_or(Health::Refused, |one| one.health);
        feeds.push(Followed { url, health });
        let Some(reading) = reading else { continue };
        next_ms = next_ms.min(reading.next_ms);
        updated_ms = updated_ms.max(reading.updated_ms);
        let Some(kept) = reading.value else { continue };
        read = true;
        for story in &kept.feed.stories {
            if seen.insert(story.link.clone()) {
                stories.push(Told {
                    title: story.title.clone(),
                    link: story.link.clone(),
                    source: kept.feed.title.clone(),
                    feed,
                    at: story.at,
                });
            }
        }
    }
    stories.sort_by_key(|one| std::cmp::Reverse(one.at));
    stories.truncate(MOST_STORIES);
    let of = |health: Health| feeds.iter().any(|one| one.health == health);
    let health = [
        Health::Good,
        Health::Offline,
        Health::Limited,
        Health::Refused,
    ]
    .into_iter()
    .find(|health| of(*health))
    .unwrap_or(if feeds.is_empty() {
        Health::Good
    } else {
        Health::Waiting
    });
    Reading {
        value: (read || feeds.is_empty()).then_some(Stories { feeds, stories }),
        updated_ms,
        health,
        next_ms: if next_ms == i64::MAX { 0 } else { next_ms },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use super::*;
    use crate::weather::http_or_iso_ms;

    const RSS: &str = include_str!("fixtures/feed-rss.xml");
    const ATOM: &str = include_str!("fixtures/feed-atom.xml");
    const TYPE: &str = "https://type.example/feed";
    const SMALL: &str = "https://small.example/atom.xml";

    /// A small web of pages; what isn't there isn't reached.
    #[derive(Default)]
    struct Web {
        pages: Mutex<HashMap<&'static str, Answer>>,
        sent: Mutex<Vec<Request>>,
        opened: Mutex<Vec<String>>,
        now: AtomicI64,
    }

    fn held<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
        one.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl Net for Web {
        fn send(&self, request: &Request) -> Option<Answer> {
            held(&self.sent).push(request.clone());
            let page = held(&self.pages).get(request.url.as_str()).cloned()?;
            let known = request.headers.iter().any(|(name, value)| {
                *name == "If-None-Match" && page.header("etag") == Some(value)
            });
            Some(if known {
                Answer {
                    status: 304,
                    ..Answer::default()
                }
            } else {
                page
            })
        }
    }

    impl Clock for Web {
        fn now_ms(&self) -> i64 {
            self.now.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _: i64) {}
    }

    impl Host for Web {
        fn open(&self, url: &str) {
            held(&self.opened).push(url.to_owned());
        }
        fn account_changed(&self) {}
        fn spawn(&self, _: Box<dyn FnOnce() + Send>) {}
    }

    fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> Answer {
        Answer {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: body.to_owned(),
        }
    }

    fn feeds(pages: &[(&'static str, Answer)]) -> (Feeds, &'static Web) {
        let web: &'static Web = Box::leak(Box::default());
        held(&web.pages).extend(pages.iter().cloned());
        web.now.store(
            http_or_iso_ms("2026-12-21T21:00:00Z").unwrap_or_default(),
            Ordering::SeqCst,
        );
        (Feeds::new(web, web, web, "KaleoDock/test"), web)
    }

    fn urls(some: &[&str]) -> Vec<String> {
        some.iter().map(|url| (*url).to_owned()).collect()
    }

    #[test]
    fn mixes_the_feeds_newest_first() {
        let (feeds, web) = feeds(&[
            (TYPE, answer(200, &[], RSS)),
            (SMALL, answer(200, &[], ATOM)),
        ]);
        let read = feeds.stories(&urls(&[TYPE, SMALL]));
        assert_eq!(read.health, Health::Good);
        let told: Vec<(usize, String, String)> = read.value.map_or(Vec::new(), |value| {
            value
                .stories
                .into_iter()
                .map(|one| (one.feed, one.source, one.title))
                .collect()
        });
        let line = |feed: usize, source: &str, title: &str| (feed, source.into(), title.into());
        assert_eq!(
            told.get(..3),
            Some(
                &[
                    line(1, "Small Systems", "Why I still keep notes in plain text"),
                    line(0, "Notes on Type", "A field guide to variable fonts"),
                    line(0, "Notes on Type", "Q&A: “small caps” & where they went"),
                ][..]
            )
        );
        assert_eq!(told.last(), Some(&line(0, "Notes on Type", "Untitled")));
        // Again, at once: nobody is asked.
        feeds.stories(&urls(&[SMALL, TYPE]));
        assert_eq!(held(&web.sent).len(), 2);
        // Only the app's name goes along.
        assert!(held(&web.sent).iter().all(|request| request.headers
            == vec![("User-Agent", "KaleoDock/test".to_owned())]
            && request.body == Body::None));
    }

    #[test]
    fn asks_only_for_what_changed_and_no_more_than_a_feed_wants() {
        let (feeds, web) = feeds(&[
            (TYPE, answer(200, &[("ETag", "\"a\"")], RSS)),
            (SMALL, answer(200, &[("Last-Modified", "Mon")], ATOM)),
        ]);
        let first = feeds.stories(&urls(&[TYPE, SMALL]));
        assert_eq!(first.next_ms, web.now_ms() + EVERY);
        web.now.fetch_add(EVERY, Ordering::SeqCst);
        let second = feeds.stories(&urls(&[TYPE, SMALL]));
        // The feed with a ttl of 90 minutes waits.
        assert_eq!(held(&web.sent).len(), 3);
        web.now.fetch_add(2 * EVERY, Ordering::SeqCst);
        let third = feeds.stories(&urls(&[TYPE, SMALL]));
        assert_eq!((&first.value, &second.value), (&third.value, &third.value));
        assert_eq!(third.health, Health::Good);
        let sent = held(&web.sent);
        let said = |name: &str, value: &str| {
            sent.iter().any(|request| {
                request
                    .headers
                    .iter()
                    .any(|(n, v)| *n == name && v == value)
            })
        };
        assert!(said("If-None-Match", "\"a\""));
        assert!(said("If-Modified-Since", "Mon"));
    }

    #[test]
    fn one_feed_in_trouble_leaves_the_others_be() {
        let (feeds, web) = feeds(&[
            (TYPE, answer(200, &[], RSS)),
            ("https://gone.example/feed", answer(404, &[], "Not found")),
            ("https://page.example/", answer(200, &[], "<html></html>")),
            ("https://login.example/", answer(401, &[], "")),
        ]);
        let all = [
            TYPE,
            "https://gone.example/feed",
            "https://page.example/",
            "https://login.example/",
            "https://away.example/",
        ];
        let read = feeds.stories(&urls(&all));
        assert_eq!(read.health, Health::Good);
        let health: Vec<Health> = read
            .value
            .iter()
            .flat_map(|value| value.feeds.iter().map(|feed| feed.health))
            .collect();
        assert_eq!(
            health,
            [
                Health::Good,
                Health::Refused,
                Health::Refused,
                Health::Refused,
                Health::Offline
            ]
        );
        // Offline, with a reading: it stays.
        held(&web.pages).clear();
        web.now.fetch_add(4 * EVERY, Ordering::SeqCst);
        let read = feeds.stories(&urls(&[TYPE]));
        assert_eq!(read.health, Health::Offline);
        assert_eq!(read.value.map(|value| value.stories.len()), Some(4));
        // Offline from the start, and nothing followed.
        assert_eq!(feeds.stories(&urls(&[SMALL])).value, None);
        assert_eq!(feeds.stories(&[]).health, Health::Good);
    }

    #[test]
    fn finds_a_feed_from_what_people_type() {
        let page = r#"<html><head><link rel="alternate" type="application/rss+xml" href="/feed"></head></html>"#;
        let (feeds, web) = feeds(&[
            (
                "https://type.example",
                answer(301, &[("Location", "http://www.type.example/")], ""),
            ),
            ("https://www.type.example/", answer(200, &[], page)),
            (
                "https://www.type.example/feed",
                answer(302, &[("Location", TYPE)], ""),
            ),
            (TYPE, answer(200, &[], RSS)),
            (
                "https://plain.example/a",
                answer(200, &[], "<html><body>Hello</body></html>"),
            ),
            (
                "https://round.example/",
                answer(301, &[("Location", "/")], ""),
            ),
            ("https://no.example/", answer(500, &[], "")),
        ]);
        let found = Found::Feed {
            url: TYPE.into(),
            title: "Notes on Type".into(),
        };
        for typed in [
            " type.example ",
            "http://type.example",
            "feed://type.example/feed",
            TYPE,
        ] {
            assert_eq!(feeds.find(typed), found, "{typed}");
        }
        assert_eq!(feeds.find("plain.example/a"), Found::NoFeed);
        assert_eq!(feeds.find("round.example/"), Found::NotReached);
        assert_eq!(feeds.find("no.example/"), Found::NotReached);
        for typed in [
            "",
            "my notes",
            "localhost",
            "https://",
            "file:///c:/x.xml",
            "a.example:8080",
            "me@a.example",
        ] {
            assert_eq!(feeds.find(typed), Found::NoAddress, "{typed}");
        }
        assert!(
            held(&web.sent)
                .iter()
                .all(|request| request.url.starts_with("https://"))
        );
    }

    #[test]
    fn times_a_page_and_opens_only_web_pages() {
        let page = format!("<title>Tides</title><body>{}", "word ".repeat(300));
        let (feeds, web) = feeds(&[("https://a.example/tides", answer(200, &[], &page))]);
        assert_eq!(
            feeds.page(" http://a.example/tides"),
            Some(Saved {
                url: "https://a.example/tides".into(),
                page: Some(Page {
                    title: "Tides".into(),
                    site: "a.example".into(),
                    minutes: Some(2),
                }),
            })
        );
        let away = |url: &str| {
            Some(Saved {
                url: url.into(),
                page: None,
            })
        };
        assert_eq!(feeds.page("b.example"), away("https://b.example"));
        assert_eq!(feeds.page("http://b.example"), away("http://b.example"));
        assert_eq!(feeds.page("buy milk"), None);
        for url in [
            "https://a.example/",
            "http://a.example/",
            "file:///c:/",
            "calc.exe",
            "ms-settings:",
        ] {
            feeds.open(url);
        }
        assert_eq!(
            *held(&web.opened),
            ["https://a.example/", "http://a.example/"]
        );
    }
}
