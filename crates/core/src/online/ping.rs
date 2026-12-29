//! Latency: how long a server the user picked takes to answer a ping, from
//! this PC. While a Latency widget can be seen it is asked every five
//! seconds, once however many widgets show it, and only it.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::account::Clock;
use super::desk::Reading;
use super::poll::{Health, early};

/// How often a server is asked.
const EVERY: i64 = 5_000;
/// How often one that doesn't answer is.
const SLOWLY: i64 = 30_000;
/// This many in a row without an answer, and it is asked slowly.
const GONE: usize = 5;
/// The trend goes back this far.
const KEPT: i64 = 5 * 60_000;
/// The most servers followed at once.
const MOST: usize = 8;

/// How one ping ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pinged {
    /// The answer took this many ms.
    Back(u32),
    Lost,
    /// No server has this name.
    NotFound,
    /// This PC has no network.
    Offline,
}

/// What sends the pings: Windows in the app.
pub trait Pinger: Send + Sync {
    fn ping(&self, host: &str) -> Pinged;
    /// The name of the network this PC is on.
    fn network(&self) -> Option<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub at: i64,
    /// `None` when no answer came.
    pub ms: Option<u32>,
}

/// The last five minutes of a server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trend {
    /// Oldest first.
    pub samples: Vec<Sample>,
    pub network: Option<String>,
}

/// Whether an address the user typed can be followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Host(String),
    /// Not an address of a server.
    NoAddress,
    /// No server has this name.
    NotFound,
    /// It is there, but doesn't answer pings: many game servers don't.
    Silent,
    Offline,
}

#[derive(Default)]
struct Track {
    samples: VecDeque<Sample>,
    network: Option<String>,
    health: Health,
    updated_ms: i64,
    next_ms: i64,
    /// When `next_ms` was set.
    set_ms: i64,
    used_ms: i64,
}

impl Track {
    fn reading(&self) -> Reading<Trend> {
        Reading {
            value: (self.updated_ms > 0).then(|| Trend {
                samples: self.samples.iter().copied().collect(),
                network: self.network.clone(),
            }),
            updated_ms: self.updated_ms,
            health: self.health,
            next_ms: self.next_ms,
        }
    }

    fn note(&mut self, pinged: Pinged, network: Option<String>, now: i64) {
        self.set_ms = now;
        let ms = match pinged {
            Pinged::Back(ms) => Some(ms),
            Pinged::Lost => None,
            Pinged::NotFound | Pinged::Offline => {
                self.health = if pinged == Pinged::Offline {
                    Health::Offline
                } else {
                    Health::Refused
                };
                self.next_ms = now + SLOWLY;
                return;
            }
        };
        // The PC's clock was put back: these are from no time any more.
        if self.samples.back().is_some_and(|last| last.at > now) {
            self.samples.clear();
        }
        self.samples.push_back(Sample { at: now, ms });
        while self.samples.front().is_some_and(|s| s.at <= now - KEPT) {
            self.samples.pop_front();
        }
        self.network = network;
        self.health = Health::Good;
        self.updated_ms = now;
        let quiet = self.samples.iter().rev().take_while(|s| s.ms.is_none());
        self.next_ms = now + if quiet.count() >= GONE { SLOWLY } else { EVERY };
    }
}

/// The servers the widgets follow.
pub struct Pings {
    pinger: &'static dyn Pinger,
    clock: &'static dyn Clock,
    tracks: Mutex<Option<HashMap<String, Track>>>,
}

impl Pings {
    #[must_use]
    pub const fn new(pinger: &'static dyn Pinger, clock: &'static dyn Clock) -> Self {
        Self {
            pinger,
            clock,
            tracks: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<HashMap<String, Track>>> {
        self.tracks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The server's last five minutes, with a new ping when one is due.
    /// May wait for the answer: call it off the UI.
    pub fn read(&self, address: &str) -> Option<Reading<Trend>> {
        let host = host_of(address)?;
        {
            let now = self.clock.now_ms();
            let mut tracks = self.lock();
            let all = tracks.get_or_insert_default();
            if all.len() >= MOST && !all.contains_key(&host) {
                let oldest = all.iter().min_by_key(|(_, track)| track.used_ms);
                if let Some(oldest) = oldest.map(|(host, _)| host.clone()) {
                    all.remove(&oldest);
                }
            }
            let track = all.entry(host.clone()).or_default();
            track.used_ms = now;
            if early(now, track.set_ms, track.next_ms) {
                return Some(track.reading());
            }
            // Another widget that asks meanwhile gets what there is.
            track.set_ms = now;
            track.next_ms = now + EVERY;
        }
        let pinged = self.pinger.ping(&host);
        let network = self.pinger.network();
        let now = self.clock.now_ms();
        let mut tracks = self.lock();
        let track = tracks.get_or_insert_default().entry(host).or_default();
        track.note(pinged, network, now);
        Some(track.reading())
    }

    /// Tries an address before a widget follows it.
    pub fn find(&self, address: &str) -> Found {
        let Some(host) = host_of(address) else {
            return Found::NoAddress;
        };
        for _ in 0..2 {
            match self.pinger.ping(&host) {
                Pinged::Back(_) => return Found::Host(host),
                Pinged::NotFound => return Found::NotFound,
                Pinged::Offline => return Found::Offline,
                Pinged::Lost => {}
            }
        }
        Found::Silent
    }

    /// The network came back: ask at once.
    pub fn back_online(&self) {
        for track in self.lock().iter_mut().flat_map(HashMap::values_mut) {
            track.next_ms = 0;
        }
    }
}

/// The server in what the user typed or pasted: a name or an address,
/// without the rest of a link or a port.
fn host_of(text: &str) -> Option<String> {
    let text = text.trim();
    if let Ok(address) = text.parse::<std::net::IpAddr>() {
        return Some(address.to_string());
    }
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    let text = text.split(['/', '?', '#']).next()?;
    if let Some(inside) = text.strip_prefix('[') {
        let (address, _) = inside.split_once(']')?;
        return address
            .parse::<std::net::Ipv6Addr>()
            .ok()
            .map(|address| address.to_string());
    }
    let host = match text.split_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => host,
        Some(_) => return None,
        None => text,
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let part = |part: &str| {
        (1..=63).contains(&part.len())
            && !part.starts_with('-')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    (host.len() <= 253 && host.split('.').all(part)).then_some(host)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

    use super::*;

    #[test]
    fn finds_the_server_in_what_was_typed() {
        for (text, host) in [
            (" Play.Example.com ", Some("play.example.com")),
            ("https://example.com:8443/a?b#c", Some("example.com")),
            ("203.0.113.7:27015", Some("203.0.113.7")),
            ("router", Some("router")),
            ("2001:DB8::1", Some("2001:db8::1")),
            ("[2001:db8::1]:25565", Some("2001:db8::1")),
            ("example.com.", Some("example.com")),
            ("", None),
            ("two words", None),
            ("me@example.com", None),
            ("a..b", None),
            ("-n.example", None),
            ("example.com:port", None),
        ] {
            assert_eq!(host_of(text).as_deref(), host, "{text}");
        }
    }

    /// Answers what the test says, a second later each time.
    struct Fake {
        now: AtomicI64,
        /// 0 lost, 1 not found, 2 offline, else that many ms.
        next: AtomicU32,
        asked: AtomicU32,
    }

    impl Fake {
        const fn new() -> Self {
            Self {
                now: AtomicI64::new(100_000_000),
                next: AtomicU32::new(24),
                asked: AtomicU32::new(0),
            }
        }
        fn later(&self, ms: i64) {
            self.now.fetch_add(ms, Ordering::SeqCst);
        }
    }

    impl Pinger for Fake {
        fn ping(&self, _: &str) -> Pinged {
            self.asked.fetch_add(1, Ordering::SeqCst);
            match self.next.load(Ordering::SeqCst) {
                0 => Pinged::Lost,
                1 => Pinged::NotFound,
                2 => Pinged::Offline,
                ms => Pinged::Back(ms),
            }
        }
        fn network(&self) -> Option<String> {
            Some("Studio 5G".into())
        }
    }

    impl Clock for Fake {
        fn now_ms(&self) -> i64 {
            self.now.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _: i64) {}
    }

    fn last(reading: Option<&Reading<Trend>>) -> Option<Sample> {
        reading?.value.as_ref()?.samples.last().copied()
    }

    #[test]
    fn widgets_share_a_ping_every_five_seconds() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        let first = pings.read("example.com");
        assert_eq!(last(first.as_ref()).and_then(|s| s.ms), Some(24));
        assert_eq!(pings.read("https://example.com/"), first);
        assert_eq!(FAKE.asked.load(Ordering::SeqCst), 1);
        FAKE.later(EVERY);
        pings.read("example.com");
        assert_eq!(FAKE.asked.load(Ordering::SeqCst), 2);
        assert_eq!(pings.read("two words"), None);
    }

    #[test]
    fn a_server_that_went_quiet_is_asked_less_and_old_answers_go() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        pings.read("example.com");
        FAKE.next.store(0, Ordering::SeqCst);
        let mut read = None;
        for _ in 0..GONE {
            FAKE.later(EVERY);
            read = pings.read("example.com");
        }
        let now = FAKE.now_ms();
        assert_eq!(read.as_ref().map(|r| r.next_ms), Some(now + SLOWLY));
        assert_eq!(read.map(|r| r.health), Some(Health::Good));
        FAKE.later(KEPT);
        let read = pings.read("example.com");
        assert_eq!(read.and_then(|r| r.value).map(|v| v.samples.len()), Some(1));
    }

    #[test]
    fn without_a_network_nothing_counts_as_lost() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        pings.read("example.com");
        FAKE.next.store(2, Ordering::SeqCst);
        FAKE.later(EVERY);
        let away = pings.read("example.com");
        assert_eq!(away.as_ref().map(|r| r.health), Some(Health::Offline));
        assert_eq!(last(away.as_ref()).and_then(|s| s.ms), Some(24));
        FAKE.next.store(30, Ordering::SeqCst);
        pings.back_online();
        let back = pings.read("example.com");
        assert_eq!(last(back.as_ref()).and_then(|s| s.ms), Some(30));
        FAKE.next.store(1, Ordering::SeqCst);
        let unknown = pings.read("nowhere.example");
        assert_eq!(
            unknown.map(|r| (r.value, r.health)),
            Some((None, Health::Refused))
        );
    }

    #[test]
    fn a_clock_that_is_put_back_starts_the_trend_over() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        for _ in 0..3 {
            pings.read("example.com");
            FAKE.later(EVERY);
        }
        FAKE.later(-3 * 3_600_000);
        let read = pings.read("example.com");
        assert_eq!(FAKE.asked.load(Ordering::SeqCst), 4, "asked at once");
        assert_eq!(read.and_then(|r| r.value).map(|v| v.samples.len()), Some(1));
        pings.read("example.com");
        assert_eq!(FAKE.asked.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn tries_an_address_first() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        assert_eq!(
            pings.find("example.com:80"),
            Found::Host("example.com".into())
        );
        assert_eq!(pings.find("what?!"), Found::Host("what".into()));
        assert_eq!(pings.find("two words"), Found::NoAddress);
        for (next, found) in [
            (0, Found::Silent),
            (1, Found::NotFound),
            (2, Found::Offline),
        ] {
            FAKE.next.store(next, Ordering::SeqCst);
            assert_eq!(pings.find("example.com"), found);
        }
    }

    #[test]
    fn follows_no_more_than_a_few() {
        static FAKE: Fake = Fake::new();
        let pings = Pings::new(&FAKE, &FAKE);
        for at in 0..MOST + 3 {
            FAKE.later(1);
            pings.read(&format!("s{at}.example"));
        }
        assert_eq!(pings.lock().as_ref().map(HashMap::len), Some(MOST));
    }
}
