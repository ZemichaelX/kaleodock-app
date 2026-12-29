//! An account that is one secret and nothing else: a token or key the user
//! pastes (Vercel, `CoinGecko`), or one a service hands over after a
//! sign-in in the browser (Netlify). It is only ever in memory and in the
//! vault, and goes to its own service alone.

use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Parts;
use super::answer::{Answer, Body, Outcome, Request, sort};
use super::desk::{Desk, Got, Reading};

/// No service's key is anywhere near this long.
const LONGEST: usize = 512;

/// Why connecting didn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The service doesn't know the key.
    Key,
    /// Nobody said yes in the browser in time.
    Expired,
    Offline,
    /// The service said no, or had a fault of its own.
    Refused,
    /// Windows didn't keep the key.
    NotKept,
}

/// Where the account stands: the widgets' Connect states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// Not connected; with why, when a try just failed.
    Out(Option<Why>),
    /// Trying the key, or asking for a sign-in.
    Asking,
    /// Waiting for the user to say yes in the browser.
    Browser,
    In,
    /// Was connected; the service no longer takes the key.
    Ended,
}

enum Phase {
    Unread,
    Out(Option<Why>),
    Asking,
    Browser(String),
    In(String),
    Ended,
}

struct State {
    phase: Phase,
    /// Changes with every try and with Disconnect, so a try that was left
    /// behind keeps nothing.
    attempt: u64,
}

pub struct Account {
    /// The vault's name for the key.
    entry: &'static str,
    parts: Parts,
    state: Mutex<State>,
}

/// What the user pasted, if it can be a key at all. It ends up in a
/// request's header, so a line break or anything else unseen is refused.
#[must_use]
pub fn clean(pasted: &str) -> Option<&str> {
    let key = pasted.trim();
    let good = !key.is_empty() && key.len() <= LONGEST && key.chars().all(|c| c.is_ascii_graphic());
    good.then_some(key)
}

impl Account {
    #[must_use]
    pub const fn new(entry: &'static str, parts: Parts) -> Self {
        Self {
            entry,
            parts,
            state: Mutex::new(State {
                phase: Phase::Unread,
                attempt: 0,
            }),
        }
    }

    /// The state, with the key read from the vault the first time.
    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(state.phase, Phase::Unread) {
            state.phase = self
                .parts
                .vault
                .read(self.entry)
                .and_then(|kept| clean(&kept).map(ToOwned::to_owned))
                .map_or(Phase::Out(None), Phase::In);
        }
        state
    }

    #[must_use]
    pub fn stand(&self) -> Stand {
        match &self.state().phase {
            Phase::Unread => Stand::Out(None),
            Phase::Out(why) => Stand::Out(*why),
            Phase::Asking => Stand::Asking,
            Phase::Browser(_) => Stand::Browser,
            Phase::In(_) => Stand::In,
            Phase::Ended => Stand::Ended,
        }
    }

    /// The page the user says yes on, while that is waited for.
    #[must_use]
    pub fn page(&self) -> Option<String> {
        match &self.state().phase {
            Phase::Browser(page) => Some(page.clone()),
            _ => None,
        }
    }

    /// Begins a try. `None` while one is going, and while connected.
    pub fn begin(&self) -> Option<u64> {
        let mut state = self.state();
        if matches!(
            state.phase,
            Phase::Asking | Phase::Browser(_) | Phase::In(_)
        ) {
            return None;
        }
        state.attempt += 1;
        state.phase = Phase::Asking;
        Some(state.attempt)
    }

    /// Whether `attempt` is still the one the user is waiting for.
    #[must_use]
    pub fn waits(&self, attempt: u64) -> bool {
        self.state().attempt == attempt
    }

    /// The try goes on in the browser, on `page`.
    pub fn to_browser(&self, attempt: u64, page: String) -> bool {
        let mut state = self.state();
        let ours = state.attempt == attempt;
        if ours {
            state.phase = Phase::Browser(page);
        }
        ours
    }

    /// Ends a try: keeps the key it got, or says why there is none. A try
    /// that was left behind changes nothing and gives `false`.
    pub fn finish(&self, attempt: u64, got: Result<String, Option<Why>>) -> bool {
        // Held from the check to the end, so that a Disconnect comes before
        // both or after both, and never between.
        let mut state = self.state();
        if state.attempt != attempt {
            return false;
        }
        state.phase = match got {
            Ok(key) if self.parts.vault.write(self.entry, &key) => Phase::In(key),
            Ok(_) => Phase::Out(Some(Why::NotKept)),
            Err(why) => Phase::Out(why),
        };
        true
    }

    /// Stops a try, or forgets the key: it is deleted from this PC.
    pub fn leave(&self) {
        let mut state = self.state();
        state.attempt += 1;
        state.phase = Phase::Out(None);
        self.parts.vault.remove(self.entry);
    }

    /// The service no longer takes `key`. An older key than the one in use
    /// changes nothing.
    fn refused(&self, key: &str) -> bool {
        let mut state = self.state();
        let ours = matches!(&state.phase, Phase::In(now) if now == key);
        if ours {
            state.phase = Phase::Ended;
            self.parts.vault.remove(self.entry);
        }
        ours
    }

    fn key(&self) -> Option<Key> {
        match &self.state().phase {
            Phase::In(key) => Some(Key {
                parts: self.parts,
                secret: key.clone(),
            }),
            _ => None,
        }
    }

    /// Tries the key the user pasted with `check`, on a thread of its own,
    /// and keeps it if the service knows it. `forget` drops what was read
    /// before; the host hears of each step.
    pub fn paste(
        &'static self,
        pasted: &str,
        check: fn(&Key) -> Result<(), Why>,
        forget: impl Fn() + Send + 'static,
    ) {
        let Some(attempt) = self.begin() else {
            return;
        };
        let host = self.parts.host;
        let Some(secret) = clean(pasted).map(ToOwned::to_owned) else {
            self.finish(attempt, Err(Some(Why::Key)));
            host.account_changed();
            return;
        };
        host.account_changed();
        let parts = self.parts;
        host.spawn(Box::new(move || {
            let key = Key { parts, secret };
            let got = check(&key).map(|()| key.secret).map_err(Some);
            forget();
            if self.finish(attempt, got) {
                host.account_changed();
            }
        }));
    }

    /// A reading of `desk`, asked for with the key when it is due. A key
    /// the service refuses ends the account.
    pub fn read<K: Eq + Hash + Clone, V: Clone>(
        &self,
        desk: &Desk<K, V>,
        key: &K,
        every_ms: i64,
        ask: impl FnOnce(&Key) -> Made<V>,
    ) -> Reading<V> {
        desk.read(key, every_ms, &|| self.parts.clock.now_ms(), |_| {
            let Some(key) = self.key() else {
                return Got::none(Outcome::SignedOut);
            };
            match ask(&key) {
                Ok((value, every_ms)) => Got {
                    outcome: Outcome::Fresh,
                    value: Some(value),
                    every_ms,
                    made_ms: None,
                },
                Err(outcome) => {
                    if outcome == Outcome::SignedOut && self.refused(&key.secret) {
                        self.parts.host.account_changed();
                    }
                    Got::none(outcome)
                }
            }
        })
    }
}

/// A reading's value, and how often to ask when that depends on it.
pub type Made<V> = Result<(V, Option<i64>), Outcome>;

/// The key, and what sends with it.
pub struct Key {
    parts: Parts,
    secret: String,
}

impl Key {
    #[must_use]
    pub fn now_ms(&self) -> i64 {
        self.parts.clock.now_ms()
    }

    /// A GET with the key as `Authorization: Bearer`.
    #[must_use]
    pub fn bearer(&self, url: String) -> Request {
        self.with(url, "Authorization", format!("Bearer {}", self.secret))
    }

    /// A GET with the key in a header of its own.
    #[must_use]
    pub fn header(&self, url: String, name: &'static str) -> Request {
        self.with(url, name, self.secret.clone())
    }

    fn with(&self, url: String, name: &'static str, value: String) -> Request {
        Request {
            url,
            headers: vec![
                ("Accept", "application/json".to_owned()),
                (name, value),
                ("User-Agent", self.parts.user_agent.to_owned()),
            ],
            body: Body::None,
        }
    }

    /// Sends, and sorts what comes back. The answer stays beside the
    /// outcome, for a service that says why in it.
    #[must_use]
    pub fn send(&self, request: &Request) -> (Outcome, Option<Answer>) {
        let answer = self.parts.net.send(request);
        (sort(answer.as_ref(), self.now_ms()), answer)
    }
}

/// What a try's outcome means to the user who pasted the key.
#[must_use]
pub fn why(outcome: Outcome) -> Option<Why> {
    match outcome {
        Outcome::Fresh | Outcome::Same | Outcome::Old => None,
        Outcome::SignedOut => Some(Why::Key),
        Outcome::Offline => Some(Why::Offline),
        Outcome::Limited(_) | Outcome::Refused | Outcome::Unreadable | Outcome::Missing => {
            Some(Why::Refused)
        }
    }
}

/// Stand-ins for Windows and a service, for the tests of whatever has a key.
#[cfg(test)]
pub(super) mod bench {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};

    use super::super::account::Clock;
    use super::super::{Host, Net, Vault};
    use super::*;

    /// 21 December 2026, 21:39 UTC.
    pub const NOW: i64 = 1_797_889_140_000;

    fn open<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
        held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A service as it was recorded, or in trouble.
    pub struct Recorded {
        answers: fn(&Request) -> Option<Answer>,
        /// Every answer has this status and no body, while it isn't 0.
        pub status: AtomicU32,
        pub away: AtomicBool,
        sent: Mutex<Vec<Request>>,
    }

    impl Recorded {
        pub fn sent(&self) -> Vec<Request> {
            open(&self.sent).clone()
        }
    }

    impl Net for Recorded {
        fn send(&self, request: &Request) -> Option<Answer> {
            open(&self.sent).push(request.clone());
            if self.away.load(Ordering::SeqCst) {
                return None;
            }
            match self.status.load(Ordering::SeqCst) {
                0 => (self.answers)(request),
                status => Some(answer(u16::try_from(status).unwrap_or(500), "")),
            }
        }
    }

    pub fn answer(status: u16, body: &str) -> Answer {
        Answer {
            status,
            headers: Vec::new(),
            body: body.to_owned(),
        }
    }

    #[derive(Default)]
    pub struct Safe {
        kept: Mutex<HashMap<String, String>>,
        pub full: AtomicBool,
    }

    impl Safe {
        pub fn kept(&self) -> HashMap<String, String> {
            open(&self.kept).clone()
        }
    }

    impl Vault for Safe {
        fn read(&self, name: &str) -> Option<String> {
            open(&self.kept).get(name).cloned()
        }
        fn write(&self, name: &str, secret: &str) -> bool {
            if self.full.load(Ordering::SeqCst) {
                return false;
            }
            open(&self.kept).insert(name.into(), secret.into());
            true
        }
        fn remove(&self, name: &str) {
            open(&self.kept).remove(name);
        }
    }

    pub struct Hands(pub AtomicI64);

    impl Clock for Hands {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, ms: i64) {
            self.0.fetch_add(ms, Ordering::SeqCst);
        }
    }

    #[derive(Default)]
    pub struct Dock {
        opened: Mutex<Vec<String>>,
        pub changes: AtomicU32,
        pub gone: AtomicBool,
    }

    impl Dock {
        pub fn opened(&self) -> Vec<String> {
            open(&self.opened).clone()
        }
    }

    impl Host for Dock {
        fn open(&self, url: &str) {
            open(&self.opened).push(url.into());
        }
        fn account_changed(&self) {
            self.changes.fetch_add(1, Ordering::SeqCst);
        }
        fn wanted(&self) -> bool {
            !self.gone.load(Ordering::SeqCst)
        }
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            work();
        }
    }

    pub struct Bench {
        pub parts: Parts,
        pub net: &'static Recorded,
        pub vault: &'static Safe,
        pub clock: &'static Hands,
        pub host: &'static Dock,
    }

    pub fn bench(answers: fn(&Request) -> Option<Answer>) -> Bench {
        let net: &'static Recorded = Box::leak(Box::new(Recorded {
            answers,
            status: AtomicU32::new(0),
            away: AtomicBool::new(false),
            sent: Mutex::default(),
        }));
        let vault: &'static Safe = Box::leak(Box::default());
        let clock: &'static Hands = Box::leak(Box::new(Hands(AtomicI64::new(NOW))));
        let host: &'static Dock = Box::leak(Box::default());
        Bench {
            parts: Parts {
                net,
                vault,
                clock,
                host,
                user_agent: "KaleoDock/test",
            },
            net,
            vault,
            clock,
            host,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::bench::{Bench, answer, bench};
    use super::*;

    const ENTRY: &str = "test/key";

    fn check(key: &Key) -> Result<(), Why> {
        let (outcome, _) = key.send(&key.bearer("https://api.example.com/me".to_owned()));
        why(outcome).map_or(Ok(()), Err)
    }

    /// Takes one key and no other.
    fn service(request: &Request) -> Option<Answer> {
        request.url.strip_prefix("https://api.example.com/")?;
        let known = request
            .headers
            .iter()
            .any(|(name, value)| *name == "Authorization" && value == "Bearer good");
        Some(answer(if known { 200 } else { 401 }, "{}"))
    }

    fn account() -> (&'static Account, Bench) {
        let bench = bench(service);
        (Box::leak(Box::new(Account::new(ENTRY, bench.parts))), bench)
    }

    #[test]
    fn a_pasted_key_is_tried_and_then_kept() {
        let (account, bench) = account();
        assert_eq!(account.stand(), Stand::Out(None));
        account.paste("  good\r\n", check, || {});
        assert_eq!(account.stand(), Stand::In);
        assert_eq!(
            bench.vault.kept().get(ENTRY).map(String::as_str),
            Some("good")
        );
        assert_eq!(bench.host.changes.load(Ordering::SeqCst), 2);
        // The next start of the app finds it there.
        assert_eq!(Account::new(ENTRY, bench.parts).stand(), Stand::In);
        account.leave();
        assert_eq!(account.stand(), Stand::Out(None));
        assert!(bench.vault.kept().is_empty());
    }

    #[test]
    fn a_key_that_doesnt_work_is_not_kept_and_says_why() {
        for (pasted, status, away, full, stand) in [
            ("bad", 0, false, false, Why::Key),
            ("good", 0, true, false, Why::Offline),
            ("good", 500, false, false, Why::Refused),
            ("good", 429, false, false, Why::Refused),
            ("good", 0, false, true, Why::NotKept),
        ] {
            let (account, bench) = account();
            bench.net.status.store(status, Ordering::SeqCst);
            bench.net.away.store(away, Ordering::SeqCst);
            bench.vault.full.store(full, Ordering::SeqCst);
            account.paste(pasted, check, || {});
            assert_eq!(account.stand(), Stand::Out(Some(stand)));
            assert!(bench.vault.kept().is_empty());
        }
    }

    #[test]
    fn what_cant_be_a_key_is_never_sent() {
        for pasted in [
            "",
            "   ",
            "two words",
            "good\r\nX-Other: 1",
            "gööd",
            &"a".repeat(513),
        ] {
            let (account, bench) = account();
            account.paste(pasted, check, || {});
            assert_eq!(account.stand(), Stand::Out(Some(Why::Key)), "{pasted:?}");
            assert!(bench.net.sent().is_empty());
        }
    }

    #[test]
    fn a_try_that_was_left_behind_keeps_nothing() {
        let (account, bench) = account();
        let attempt = account.begin();
        assert_eq!(account.stand(), Stand::Asking);
        // One try at a time.
        assert_eq!(account.begin(), None);
        account.leave();
        let first = attempt.unwrap_or_default();
        assert!(!account.waits(first));
        assert!(!account.to_browser(first, "https://example.com/".to_owned()));
        assert!(!account.finish(first, Ok("good".to_owned())));
        assert_eq!(account.stand(), Stand::Out(None));
        assert!(bench.vault.kept().is_empty());
    }

    #[test]
    fn a_key_the_service_takes_back_ends_the_account_once() {
        let (account, bench) = account();
        account.paste("good", check, || {});
        let desk: Desk<(), u32> = Desk::new(1);
        let ask = |key: &Key| {
            let (outcome, _) = key.send(&key.bearer("https://api.example.com/x".to_owned()));
            why(outcome).map_or(Ok((1, None)), |_| Err(outcome))
        };
        assert_eq!(account.read(&desk, &(), 60_000, ask).value, Some(1));
        bench.net.status.store(401, Ordering::SeqCst);
        bench.clock.0.fetch_add(120_000, Ordering::SeqCst);
        let changes = bench.host.changes.load(Ordering::SeqCst);
        account.read(&desk, &(), 60_000, ask);
        account.read(&desk, &(), 60_000, ask);
        assert_eq!(account.stand(), Stand::Ended);
        assert!(bench.vault.kept().is_empty());
        assert_eq!(bench.host.changes.load(Ordering::SeqCst), changes + 1);
        // Nothing is sent without a key.
        let sent = bench.net.sent().len();
        account.read(&desk, &(), 60_000, ask);
        assert_eq!(bench.net.sent().len(), sent);
    }

    #[test]
    fn a_request_never_prints_its_key() {
        let (_, bench) = account();
        let key = Key {
            parts: bench.parts,
            secret: "good".to_owned(),
        };
        for request in [
            key.bearer("https://api.example.com/".to_owned()),
            key.header("https://api.example.com/".to_owned(), "x-key"),
        ] {
            assert!(!format!("{request:?}").contains("good"));
        }
    }
}
