//! Whole customer lives: a PC with its trial, its key and its nights, and
//! the site beside it, which now and then gives a wrong answer of any kind,
//! once, for a day or for 40 days (KD-137). The answers go through the same
//! reading as the real ones, and the PC does what `Held` says.

use std::collections::BTreeSet;

use super::*;
use crate::license::{DAY_MS, device_hash, sign};

const KEY: &str = "KD-7Q4M-2XRT-9HCP-MW3B";
const SECRET: [u8; 32] = [7; 32];
const HOUR_MS: i64 = 3_600_000;
/// 21 September 2026.
const START_MS: i64 = 1_790_000_000_000;

/// A small random source (xorshift), so a life that fails can be lived
/// again from its number.
struct Dice(u64);

impl Dice {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 11) % (n as u64)).unwrap_or(0)
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    fn ms(&mut self, from: i64, to: i64) -> i64 {
        from + i64::try_from(self.below(usize::try_from(to - from).unwrap_or(1))).unwrap_or(0)
    }
}

/// What can come in place of the site's true answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wrong {
    NoAnswer,
    /// A status and a body.
    Says(u16, &'static str),
    /// 200 with a token: signed by another key, for another PC, one that
    /// ran out, and one from the site's test store.
    OtherSigner,
    OtherPc,
    Old,
    Sandbox,
}

const UNKNOWN_KEY: Wrong = Wrong::Says(404, r#"{"ok":false,"error":"invalid_key"}"#);

const EVERY_WRONG: [Wrong; 27] = [
    UNKNOWN_KEY,
    Wrong::NoAnswer,
    Wrong::OtherSigner,
    Wrong::OtherPc,
    Wrong::Old,
    Wrong::Sandbox,
    Wrong::Says(500, r#"{"ok":false,"error":"invalid_key"}"#),
    Wrong::Says(503, r#"{"ok":false,"error":"unavailable"}"#),
    Wrong::Says(429, r#"{"ok":false,"error":"rate_limited"}"#),
    Wrong::Says(400, r#"{"ok":false,"error":"invalid_request"}"#),
    Wrong::Says(
        409,
        r#"{"ok":false,"error":"device_limit","devices":{"used":3,"max":3}}"#,
    ),
    Wrong::Says(404, r#"{"ok":false,"error":"no_such_thing"}"#),
    Wrong::Says(404, "<html>Not found</html>"),
    Wrong::Says(404, ""),
    Wrong::Says(403, "<html>Blocked</html>"),
    Wrong::Says(403, ""),
    Wrong::Says(401, "{}"),
    Wrong::Says(500, ""),
    Wrong::Says(502, "<html>Bad gateway</html>"),
    Wrong::Says(511, "<html>Sign in</html>"),
    Wrong::Says(302, ""),
    Wrong::Says(200, ""),
    Wrong::Says(204, ""),
    Wrong::Says(200, "{}"),
    Wrong::Says(200, r#"{"ok":true}"#),
    Wrong::Says(200, r#"{"ok":true,"token":"abc"#),
    Wrong::Says(200, "<html>Sign in to the hotel wifi</html>"),
];

/// "This PC has no spot", where it has one. Only a check hears it.
const NO_SPOT: Wrong = Wrong::Says(404, r#"{"ok":false,"error":"not_activated"}"#);

/// Every wrong answer a check of the key can get.
fn every_wrong_check() -> impl Iterator<Item = Wrong> {
    EVERY_WRONG.into_iter().chain([NO_SPOT])
}

/// The site as src/lib/server/licenseStore.ts has it, for one key.
#[derive(Default)]
struct Site {
    revoked: bool,
    /// Support took this PC off the key, and it was not typed since.
    by_support: bool,
    /// The PCs on the key.
    spots: BTreeSet<String>,
}

fn token(device: &str, env: &str, issued_ms: i64, secret: &[u8; 32]) -> String {
    let iat = issued_ms / 1000;
    let claims = Claims {
        v: 1,
        lic: "lives".to_owned(),
        dev: device_hash(device),
        env: env.to_owned(),
        max: 3,
        iat,
        exp: iat + 30 * 86_400,
    };
    sign(&claims, secret)
}

fn with_token(token: &str) -> String {
    format!(r#"{{"ok":true,"token":"{token}","devices":{{"used":1,"max":3}}}}"#)
}

impl Site {
    /// The true answer: a status and a body.
    fn says(&mut self, action: &str, device: &str, now_ms: i64) -> (u16, String) {
        let used = self.spots.len();
        let here = self.spots.contains(device);
        let refusal =
            |status: u16, error: &str| (status, format!(r#"{{"ok":false,"error":"{error}"}}"#));
        if action == "deactivate" {
            self.spots.remove(device);
            return (200, format!(r#"{{"ok":true,"released":{here}}}"#));
        }
        if self.revoked {
            return refusal(403, "revoked");
        }
        if action == "validate" && !here && self.by_support {
            let body = r#"{"ok":false,"error":"not_activated","reason":"support"}"#;
            return (404, body.to_owned());
        }
        if action == "validate" && !here {
            return refusal(404, "not_activated");
        }
        if !here && used >= 3 {
            return refusal(409, "device_limit");
        }
        self.spots.insert(device.to_owned());
        self.by_support = false;
        (200, with_token(&token(device, "live", now_ms, &SECRET)))
    }
}

/// The reply a PC reads: the true one, or a wrong one in its place, which
/// never reaches the site. The site's time comes along unless `dated` is
/// false.
fn reply(
    site: &mut Site,
    wrong: Option<Wrong>,
    action: &str,
    device: &str,
    now_ms: i64,
    dated: bool,
) -> Option<Reply> {
    let (status, body) = match wrong {
        None => site.says(action, device, now_ms),
        Some(Wrong::NoAnswer) => return None,
        Some(Wrong::Says(status, body)) => (status, body.to_owned()),
        Some(Wrong::OtherSigner) => (200, with_token(&token(device, "live", now_ms, &[9; 32]))),
        Some(Wrong::OtherPc) => (200, with_token(&token("another", "live", now_ms, &SECRET))),
        Some(Wrong::Old) => {
            let issued = now_ms - 40 * DAY_MS;
            (200, with_token(&token(device, "live", issued, &SECRET)))
        }
        Some(Wrong::Sandbox) => (200, with_token(&token(device, "sandbox", now_ms, &SECRET))),
    };
    let mut reply = Reply::read(status, &body, None);
    reply.server_ms = dated.then_some(now_ms);
    Some(reply)
}

/// What the site itself, or the user, last made of the key here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    Works,
    /// The site turned it off.
    Off,
    /// Support took this PC off it, or the user released this PC.
    Gone,
}

/// One PC, and everything it is told.
struct Pc {
    held: Held,
    now: Now,
    /// The app runs. Off, only the file is left.
    on: bool,
    site: Site,
    /// The wrong answer the site gives until this moment.
    fault: Option<(Wrong, i64)>,
    dated: bool,
    /// Each ask of a check since the app started, by this PC's clock.
    asked: Vec<i64>,
    /// The last true word about the key.
    word: Word,
    /// The site's last good token.
    good_ms: Option<i64>,
    /// A trial's reminder that asked to buy.
    offers: usize,
}

impl Pc {
    fn new() -> Self {
        let mut stored = Stored::default();
        let (device, _) = prepare(&mut stored, START_MS, Some("a PC"), "made");
        let public = ed25519_dalek::SigningKey::from_bytes(&SECRET)
            .verifying_key()
            .to_bytes();
        let mut held = Held::new(stored, device, Some(public), Env::Live);
        held.gate(START_MS);
        Self {
            held,
            now: Now {
                ms: START_MS,
                up: Duration::ZERO,
            },
            on: true,
            site: Site::default(),
            fault: None,
            dated: true,
            asked: Vec::new(),
            word: Word::Works,
            good_ms: None,
            offers: 0,
        }
    }

    fn wrong(&self) -> Option<Wrong> {
        self.fault
            .filter(|(_, until)| self.now.ms < *until)
            .map(|(wrong, _)| wrong)
    }

    fn answers(&mut self, action: &str) -> Option<Reply> {
        let wrong = self.wrong();
        let device = self.held.device.clone();
        reply(
            &mut self.site,
            wrong,
            action,
            &device,
            self.now.ms,
            self.dated,
        )
    }

    /// The app starts, from what the file has.
    fn start(&mut self) {
        let mut stored = self.held.stored.clone();
        let (device, _) = prepare(&mut stored, self.now.ms, Some("a PC"), "made");
        self.held = Held::new(stored, device, self.held.public_key, Env::Live);
        self.held.gate(self.now.ms);
        self.now.up = Duration::ZERO;
        self.asked.clear();
        self.on = true;
    }

    /// The user types the key, and it is what a person would do: try again
    /// after a wrong answer another day.
    fn type_key(&mut self) -> bool {
        let Some(reply) = self.answers("activate") else {
            return false;
        };
        let Answer::Token(token) = reply.answer else {
            return false;
        };
        let typed = self.held.typed(
            KEY.to_owned(),
            token,
            reply.devices,
            reply.server_ms,
            self.now,
        );
        // Kept with a wrong clock too, to be checked again by itself.
        if !matches!(typed, Typed::Bad(_)) {
            self.word = Word::Works;
        }
        if typed == Typed::ClockWrong {
            self.good_ms = Some(self.now.ms - 40 * DAY_MS);
        }
        let done = matches!(typed, Typed::Done(_));
        if done {
            self.good_ms = Some(self.now.ms);
            self.start();
        }
        done
    }

    fn release(&mut self) -> Freed {
        let reply = self.answers("deactivate");
        let freed = self.held.free(KEY, reply);
        if freed == Freed::Done {
            self.word = Word::Gone;
        }
        freed
    }

    /// The saved key is checked, as `check` in the app does it.
    fn check(&mut self, key: &str) {
        let wrong = self.wrong();
        let mut reply = self.answers("validate");
        let back = reply.as_ref().is_some_and(Reply::may_take_back);
        if back {
            reply = self.answers("activate");
        }
        let said = |refusal: Refusal| matches!(&reply, Some(reply) if reply.answer == Answer::Refused(refusal));
        let revoked = said(Refusal::Revoked);
        let ends = matches!(&reply, Some(reply) if reply.by_support);
        // True or not: the site speaks of a key that works.
        let full = back && said(Refusal::DeviceLimit);
        let was_off = self.word == Word::Off;
        let good = matches!(&reply, Some(reply) if matches!(reply.answer, Answer::Token(_)));
        self.asked.push(self.now.ms);
        self.held.settle(key, back, reply, self.now);
        if full && was_off {
            self.word = Word::Works;
        }
        if wrong.is_none() {
            if revoked {
                self.word = Word::Off;
            } else if ends {
                self.word = Word::Gone;
            } else if good {
                self.word = Word::Works;
            }
            if revoked || full {
                // Its token went with it.
                self.good_ms = self.good_ms.map(|ms| ms.min(self.now.ms - 30 * DAY_MS));
            }
            if good {
                self.good_ms = Some(self.now.ms);
            }
        }
        assert!(
            self.held.tried.is_some()
                || self.held.stored.checked_ms == Some(self.now.ms)
                || self.held.stored.key.is_none(),
            "an answer without a pause"
        );
    }

    /// Runs the app until `until`, by what `plan` says. A PC held back for
    /// its key keeps its window open for five minutes and is started again
    /// the next day.
    fn run(&mut self, until: i64) {
        let mut opened = self.now.ms;
        while self.now.ms < until {
            if !self.on || (self.held.gated && self.now.ms - opened > 5 * 60_000) {
                // The night, or the rest of the day without the dock.
                self.pass((until - self.now.ms).min(DAY_MS));
                self.start();
                opened = self.now.ms;
                continue;
            }
            self.held.observe(self.now.ms);
            self.holds();
            match self.held.plan(self.now, false, 0) {
                Next::Check(key) => {
                    self.check(&key);
                    self.holds();
                }
                Next::End => {
                    assert!(!self.held.gated);
                    self.start();
                    assert!(self.held.gated, "a new copy for nothing");
                    opened = self.now.ms;
                }
                Next::StartDock => {
                    self.start();
                    assert!(!self.held.gated, "the dock was to start");
                }
                Next::Remind { day, .. } => {
                    self.offers += usize::from(!self.held.paid());
                    self.held.stored.reminded_day = Some(day);
                }
                Next::EndFromMemory => unreachable!("only the app says so"),
                Next::Wait(ms) => {
                    assert!(ms <= 7 * DAY_MS, "it sleeps for {ms} ms");
                    self.pass(ms.clamp(1000, (until - self.now.ms).max(1000)));
                }
            }
        }
    }

    fn pass(&mut self, ms: i64) {
        self.now.ms += ms;
        self.now.up += Duration::from_millis(ms.unsigned_abs());
    }

    /// What has to be true at every moment.
    fn holds(&self) {
        let standing = self.held.standing(self.now.ms);
        let has_key = self.held.stored.key.is_some();
        if self.good_ms.is_some() {
            assert_eq!(
                !has_key,
                self.word == Word::Gone,
                "the key went without the site's word"
            );
            // The trial's end and "Buy a license" are never this PC's.
            assert!(self.held.paid());
        }
        assert_eq!(self.held.off_key().is_some(), self.word == Word::Off);
        if self.word == Word::Off {
            assert_eq!(self.held.stored.token, None);
            assert_ne!(standing, Standing::Licensed);
            assert_ne!(standing, Standing::KeyToCheck);
        } else if has_key {
            assert_ne!(standing, Standing::TrialEnded);
        }
        // The token's 30 days run, whatever the site says meanwhile.
        if has_key
            && self.word != Word::Off
            && self
                .good_ms
                .is_some_and(|ms| self.now.ms - ms < 29 * DAY_MS)
        {
            assert_eq!(standing, Standing::Licensed);
            // Held back only until this copy has started the dock.
            assert!(!self.held.gated || self.held.rechecking);
        }
        // And no longer than that: a refund can't be sat out offline.
        if self
            .good_ms
            .is_some_and(|ms| self.now.ms - ms > 31 * DAY_MS)
        {
            assert_ne!(standing, Standing::Licensed);
        }
        if let [.., before, last] = self.asked.as_slice() {
            assert!(
                last - before >= 29_000,
                "asked twice in {} ms",
                last - before
            );
        }
    }
}

/// A PC whose trial is long over, with a key that works, checked today.
fn customer() -> Pc {
    let mut pc = Pc::new();
    assert!(pc.type_key());
    pc.run(START_MS + 20 * DAY_MS);
    assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed);
    pc
}

#[test]
fn one_wrong_answer_of_any_kind_changes_nothing() {
    for wrong in every_wrong_check() {
        let mut pc = customer();
        let asked = pc.asked.len();
        // Until the next check has heard it, and no longer.
        pc.fault = Some((wrong, i64::MAX));
        while pc.asked.len() == asked {
            pc.run(pc.now.ms + 60_000);
        }
        pc.fault = None;
        assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed, "{wrong:?}");
        assert_eq!(pc.held.stored.key.as_deref(), Some(KEY), "{wrong:?}");
        pc.run(pc.now.ms + 3 * DAY_MS);
        assert!(
            pc.good_ms
                .is_some_and(|ms| pc.now.ms - ms <= DAY_MS + HOUR_MS)
        );
        assert_eq!(pc.held.trouble, None, "{wrong:?}");
    }
}

#[test]
fn a_day_of_wrong_answers_never_stops_the_dock() {
    for wrong in every_wrong_check() {
        let mut pc = customer();
        pc.fault = Some((wrong, pc.now.ms + DAY_MS));
        for _ in 0..30 {
            pc.run(pc.now.ms + HOUR_MS);
            assert!(!pc.held.gated, "{wrong:?}");
            assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed, "{wrong:?}");
        }
        pc.run(pc.now.ms + 2 * DAY_MS);
        assert!(
            pc.good_ms
                .is_some_and(|ms| pc.now.ms - ms <= DAY_MS + HOUR_MS)
        );
    }
}

/// The dock runs on for the token's 30 days, then goes off with the key
/// still here, and comes back by itself on the day the site is right again.
#[test]
fn forty_days_of_wrong_answers_never_cost_the_key() {
    for wrong in every_wrong_check() {
        let mut pc = customer();
        let last_good = pc.good_ms.unwrap_or_default();
        let right_again = pc.now.ms + 40 * DAY_MS;
        pc.fault = Some((wrong, right_again));
        pc.run(last_good + 30 * DAY_MS - HOUR_MS);
        assert!(!pc.held.gated, "{wrong:?}");
        pc.run(last_good + 30 * DAY_MS + 60_000);
        assert!(pc.held.gated && pc.held.rechecking, "{wrong:?}");
        assert_eq!(
            pc.held.standing(pc.now.ms),
            Standing::KeyToCheck,
            "{wrong:?}"
        );
        assert_eq!(pc.held.stored.key.as_deref(), Some(KEY), "{wrong:?}");
        assert_eq!(
            pc.held.trouble == Some(Trouble::Unconfirmed),
            matches!(wrong, Wrong::Says(_, body) if body.contains("invalid_key"))
                || wrong == NO_SPOT,
            "{wrong:?}"
        );
        pc.run(right_again + DAY_MS + HOUR_MS);
        assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed, "{wrong:?}");
        assert!(!pc.held.gated, "{wrong:?}");
    }
}

#[test]
fn a_wrong_answer_never_releases_this_pc() {
    for wrong in EVERY_WRONG {
        let mut pc = customer();
        pc.fault = Some((wrong, i64::MAX));
        assert_ne!(pc.release(), Freed::Done, "{wrong:?}");
        assert_eq!(pc.held.stored.key.as_deref(), Some(KEY), "{wrong:?}");
        assert_eq!(pc.site.spots.len(), 1, "{wrong:?}");
        pc.fault = None;
        assert_eq!(pc.release(), Freed::Done);
        assert_eq!(pc.held.stored.key, None);
        assert_eq!(pc.held.stored.gone, Some(Gone::Released));
        assert!(pc.site.spots.is_empty());
    }
}

/// Another Windows account on this PC uninstalled, or released it: both
/// have one device ID, so this account's spot went with it. It released
/// nothing itself, and takes a spot again at its next check with the dock
/// running all along (KD-161).
#[test]
fn another_account_that_releases_this_pc_changes_nothing_here() {
    for reinstalled in [false, true] {
        let mut pc = customer();
        assert!(pc.answers("deactivate").is_some_and(|reply| reply.released));
        pc.held.stored.uninstalled = reinstalled;
        for _ in 0..26 {
            pc.run(pc.now.ms + HOUR_MS);
            assert!(!pc.held.gated);
            assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed);
        }
        assert_eq!(pc.held.stored.key.as_deref(), Some(KEY));
        assert_eq!(pc.site.spots.len(), 1, "it asked for no spot");
        assert_eq!((pc.held.trouble, pc.held.stored.gone), (None, None));
    }
}

/// The same, and other PCs took every spot meanwhile: the dock goes off, the
/// window says why, the key stays, and a free spot brings the dock back with
/// nothing typed.
#[test]
fn without_a_free_spot_the_window_says_so_and_the_key_stays() {
    let mut pc = customer();
    pc.site.spots = ["a", "b", "c"].map(str::to_owned).into();
    pc.run(pc.now.ms + DAY_MS + HOUR_MS);
    assert!(pc.held.gated && pc.held.rechecking);
    assert_eq!(pc.held.standing(pc.now.ms), Standing::KeyToCheck);
    // The window is open, and the site is asked again.
    pc.run(pc.now.ms + 60_000);
    assert_eq!(pc.held.trouble, Some(Trouble::DeviceLimit));
    assert_eq!(pc.held.stored.key.as_deref(), Some(KEY));
    pc.site.spots.remove("b");
    pc.run(pc.now.ms + DAY_MS + HOUR_MS);
    assert!(!pc.held.gated);
    assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed);
}

/// Support took this PC off the key (a lost PC): the key goes at the next
/// check, also after a reinstall, no spot is taken back, and only typing the
/// key brings the dock back.
#[test]
fn a_pc_support_took_off_its_key_types_it_again() {
    for reinstalled in [false, true] {
        let mut pc = customer();
        pc.site.spots.clear();
        pc.site.by_support = true;
        pc.held.stored.uninstalled = reinstalled;
        taken_off_for_good(pc);
    }
}

fn taken_off_for_good(mut pc: Pc) {
    pc.run(pc.now.ms + DAY_MS + HOUR_MS);
    assert!(pc.held.gated && !pc.held.rechecking);
    assert_eq!(pc.held.stored.key, None);
    assert_eq!(pc.held.stored.gone, Some(Gone::TakenOff));
    assert!(pc.held.paid());
    pc.run(pc.now.ms + 3 * DAY_MS);
    assert!(pc.asked.is_empty(), "asked with no key");
    assert!(pc.site.spots.is_empty(), "it took a spot by itself");
    assert!(pc.type_key());
    assert!(!pc.held.gated);
}

/// A customer whose key the site turns off, up to the check that hears it.
fn turned_off() -> Pc {
    let mut pc = customer();
    pc.site.revoked = true;
    pc.run(pc.now.ms + DAY_MS + HOUR_MS);
    pc
}

/// A refund or a dispute ends it at the next check, and typing the key again
/// doesn't help.
#[test]
fn a_key_turned_off_stops_the_dock_and_stays_here() {
    let mut pc = turned_off();
    assert!(pc.held.gated && pc.held.rechecking);
    assert_eq!(pc.held.standing(pc.now.ms), Standing::TrialEnded);
    assert_eq!(pc.held.off_key(), Some(KEY));
    assert_eq!(pc.held.stored.token, None);
    assert!(pc.held.paid());
    assert!(!pc.type_key());
    assert_eq!(pc.held.off_key(), Some(KEY));
    assert!(pc.held.gated);
}

/// The dispute is won: the dock is back the first time the PC is on a day
/// after the last ask, a week after it once 90 days are over, with nothing
/// typed. This PC is turned on once a day.
#[test]
fn a_key_turned_on_again_brings_the_dock_back() {
    for (off_for, within) in [(1, 2), (30, 2), (85, 2), (91, 8), (300, 8)] {
        let mut pc = turned_off();
        pc.run(pc.now.ms + off_for * DAY_MS);
        assert!(pc.held.gated, "{off_for} days");
        pc.site.revoked = false;
        pc.run(pc.now.ms + within * DAY_MS + HOUR_MS);
        assert!(!pc.held.gated, "{off_for} days");
        assert_eq!(pc.held.standing(pc.now.ms), Standing::Licensed);
        assert_eq!(pc.held.stored.gone, None);
        assert_eq!(pc.held.stored.off_since_ms, None);
    }
}

/// Once a day, after 90 days once a week, however often the PC starts, and
/// also where the app runs on.
#[test]
fn a_key_that_is_off_is_asked_about_once_a_day_then_once_a_week() {
    for restarts in [true, false] {
        let mut pc = turned_off();
        let from = pc.now.ms;
        let mut asks = Vec::new();
        let mut last = None;
        while pc.now.ms < from + 160 * DAY_MS {
            if restarts {
                pc.start();
            }
            // Without `run`, which closes the window after five minutes.
            match pc.held.plan(pc.now, false, 0) {
                Next::Check(key) => {
                    pc.check(&key);
                    if let Some(last) = last.replace(pc.now.ms) {
                        asks.push((pc.now.ms - from, pc.now.ms - last));
                    }
                }
                Next::Wait(ms) => pc.pass(ms.clamp(1000, HOUR_MS)),
                next => unreachable!("{next:?}"),
            }
        }
        for (at, gap) in asks {
            let days = if at < 89 * DAY_MS {
                1
            } else if at > 98 * DAY_MS {
                7
            } else {
                continue;
            };
            assert!(
                (days * DAY_MS..days * DAY_MS + 2 * HOUR_MS).contains(&gap),
                "day {}: {} h",
                at / DAY_MS,
                gap / HOUR_MS
            );
        }
    }
}

/// Wrong answers while it is off neither bring the dock back nor cost the
/// key, and the true one still does its work after them.
#[test]
fn a_wrong_answer_about_a_key_that_is_off_changes_nothing() {
    for wrong in every_wrong_check() {
        let mut pc = turned_off();
        pc.fault = Some((wrong, pc.now.ms + 3 * DAY_MS));
        pc.run(pc.now.ms + 3 * DAY_MS);
        assert!(pc.held.gated, "{wrong:?}");
        assert_eq!(pc.held.stored.key.as_deref(), Some(KEY), "{wrong:?}");
        pc.site.revoked = false;
        pc.run(pc.now.ms + 2 * DAY_MS + HOUR_MS);
        assert!(!pc.held.gated, "{wrong:?}");
    }
}

/// In the trial the dock stays, and its days still count.
#[test]
fn a_key_turned_off_in_the_trial_leaves_the_trial() {
    let mut pc = Pc::new();
    assert!(pc.type_key());
    pc.site.revoked = true;
    pc.run(START_MS + 3 * DAY_MS);
    assert!(!pc.held.gated && pc.word == Word::Off);
    assert!(matches!(
        pc.held.standing(pc.now.ms),
        Standing::Trial { day: 4, .. }
    ));
    pc.run(START_MS + 8 * DAY_MS);
    assert!(pc.held.gated && pc.held.rechecking);
    assert_eq!(pc.offers, 0);
}

/// Uninstalled while the key is off, its spot freed: once the key is on
/// again, the spot is taken back with nothing typed.
#[test]
fn a_reinstall_with_a_key_that_is_off_takes_its_spot_back_later() {
    let mut pc = turned_off();
    pc.held.stored.uninstalled = true;
    assert!(pc.answers("deactivate").is_some_and(|reply| reply.released));
    pc.held.stored.token = None;
    pc.held.stored.checked_ms = None;
    pc.start();
    assert_eq!(pc.held.key_to_take_back(pc.now.ms).as_deref(), Some(KEY));
    pc.run(pc.now.ms + 2 * DAY_MS);
    // Not at every start: once a day.
    assert!(pc.held.stored.uninstalled && pc.word == Word::Off);
    pc.start();
    assert_eq!(pc.held.key_to_take_back(pc.now.ms), None);
    pc.site.revoked = false;
    pc.run(pc.now.ms + 2 * DAY_MS + HOUR_MS);
    assert!(!pc.held.gated && !pc.held.stored.uninstalled);
}

/// 200 days with everything that happens to a customer, in any order.
fn live(seed: u64) {
    let mut dice = Dice::new(seed);
    let mut pc = Pc::new();
    pc.dated = dice.below(4) != 0;
    let end = START_MS + 200 * DAY_MS;
    pc.run(START_MS + dice.ms(0, 12 * DAY_MS));
    while !pc.type_key() {
        pc.run(pc.now.ms + HOUR_MS);
    }
    while pc.now.ms < end {
        match dice.below(12) {
            0..5 => {
                let lasts = dice.of(&[
                    60_000,
                    HOUR_MS,
                    DAY_MS,
                    3 * DAY_MS,
                    25 * DAY_MS,
                    40 * DAY_MS,
                ]);
                pc.fault = Some((dice.of(&EVERY_WRONG), pc.now.ms + lasts));
            }
            // The PC is off: a night, a weekend, a long holiday.
            5 => {
                pc.on = false;
                let away = dice.of(&[DAY_MS / 3, 2 * DAY_MS, 35 * DAY_MS]);
                pc.pass(away);
            }
            6 => pc.start(),
            // Other PCs come and go.
            7 => {
                if pc.site.spots.len() < 3 {
                    let name = format!("PC {}", dice.below(4));
                    pc.site.spots.insert(name);
                }
            }
            8 => {
                let device = pc.held.device.clone();
                pc.site.spots.retain(|spot| *spot == device);
            }
            // Uninstalled, its spot freed if the site answers, and back.
            9 if pc.held.stored.key.is_some() => {
                pc.held.stored.uninstalled = true;
                if pc.answers("deactivate").is_some_and(|reply| reply.released) {
                    pc.held.stored.token = None;
                    pc.held.stored.checked_ms = None;
                    pc.good_ms = pc.good_ms.map(|ms| ms - 30 * DAY_MS);
                }
                pc.start();
            }
            10 if dice.below(2) == 0 => match dice.below(5) {
                0 | 1 => pc.site.revoked = !pc.site.revoked,
                // Another account of this PC, or support.
                2 => {
                    let device = pc.held.device.clone();
                    if pc.site.spots.remove(&device) {
                        pc.site.by_support = dice.below(2) == 0;
                    }
                }
                _ => {
                    pc.release();
                }
            },
            _ => {
                if pc.held.stored.key.is_none() {
                    pc.type_key();
                }
            }
        }
        pc.run(pc.now.ms + dice.ms(HOUR_MS, 12 * DAY_MS));
    }
    // In the end the site is right and online: what it says is what is here.
    pc.fault = None;
    pc.run(pc.now.ms + 8 * DAY_MS);
    let licensed = pc.held.standing(pc.now.ms) == Standing::Licensed;
    let on_key = !pc.site.revoked && pc.site.spots.contains(&pc.held.device);
    assert_eq!(licensed, on_key);
    let full = pc.held.trouble == Some(Trouble::DeviceLimit);
    assert_eq!(
        pc.held.stored.key.is_some(),
        on_key || full || pc.word == Word::Off
    );
    assert!(pc.word != Word::Off || pc.site.revoked);
}

#[test]
fn customers_live_through_every_wrong_answer() {
    for seed in 0..24 {
        let lived = std::panic::catch_unwind(|| live(seed));
        assert!(lived.is_ok(), "life {seed}");
    }
}

/// Nobody who holds or held a key is told to buy one in the trial.
#[test]
fn the_trials_reminders_offer_a_key_only_to_who_never_had_one() {
    let mut pc = Pc::new();
    pc.run(START_MS + 7 * DAY_MS + HOUR_MS);
    assert_eq!(pc.offers, 2);
    assert!(pc.held.gated && !pc.held.paid());

    let mut pc = Pc::new();
    assert!(pc.type_key());
    assert_eq!(pc.release(), Freed::Done);
    pc.run(START_MS + 7 * DAY_MS + HOUR_MS);
    assert_eq!(pc.offers, 0);
    assert!(pc.held.gated && pc.held.paid());
}

/// Windows starts the app at sign-in on a PC whose trial is over (KD-584).
#[test]
fn a_trial_that_is_over_is_said_once_at_sign_in_and_then_quietly() {
    let mut pc = Pc::new();
    assert!(!pc.held.window_shown(), "in the trial it says no end");
    pc.run(START_MS + 7 * DAY_MS + HOUR_MS);
    pc.start();
    assert!(!pc.held.ends_quietly(true), "nobody has read it yet");
    assert!(pc.held.window_shown());
    assert!(!pc.held.window_shown(), "kept once");

    pc.start();
    assert!(pc.held.ends_quietly(true));
    assert!(!pc.held.ends_quietly(false), "by hand the window opens");

    // A key brings the dock back, at sign-in too.
    assert!(pc.type_key());
    pc.start();
    assert!(!pc.held.ends_quietly(true));
}

#[test]
fn who_has_or_had_a_key_is_never_passed_over_at_sign_in() {
    // Turned off by the site; the key stays and is asked about.
    let mut off = turned_off();
    // Released by the user, with the trial long over.
    let mut released = Pc::new();
    assert!(released.type_key());
    assert_eq!(released.release(), Freed::Done);
    released.run(START_MS + 8 * DAY_MS);
    // A saved key whose token ran out waits for the site.
    let mut waits = customer();
    waits.held.stored.token = None;
    waits.held.stored.trial_started_ms = Some(START_MS - 30 * DAY_MS);

    for pc in [&mut off, &mut released, &mut waits] {
        // Even if the end of a trial was shown before the key was bought.
        pc.held.stored.end_shown = true;
        pc.start();
        assert!(pc.held.gated);
        assert!(!pc.held.ends_quietly(true));
        assert!(!pc.held.window_shown());
    }
}
