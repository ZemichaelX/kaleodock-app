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

/// The site as src/lib/server/licenseStore.ts has it, for one key.
#[derive(Default)]
struct Site {
    revoked: bool,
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
        if action == "validate" && !here {
            return refusal(404, "not_activated");
        }
        if !here && used >= 3 {
            return refusal(409, "device_limit");
        }
        self.spots.insert(device.to_owned());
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
    /// The site itself said that the key is off here, or the user released
    /// this PC.
    told: bool,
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
            told: false,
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
        self.told &= matches!(typed, Typed::Bad(_));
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
            self.told = true;
        }
        freed
    }

    /// The saved key is checked, as `check` in the app does it.
    fn check(&mut self, key: &str) {
        let back = self.held.stored.uninstalled;
        let wrong = self.wrong();
        let reply = self.answers(if back { "activate" } else { "validate" });
        let ends = matches!(&reply, Some(reply) if matches!(
            reply.answer,
            Answer::Refused(Refusal::Revoked | Refusal::NotActivated)
        ));
        let good = matches!(&reply, Some(reply) if matches!(reply.answer, Answer::Token(_)));
        self.asked.push(self.now.ms);
        self.held.settle(key, back, reply, self.now);
        if wrong.is_none() {
            self.told |= ends;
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
            assert_eq!(!has_key, self.told, "the key went without the site's word");
            // The trial's end and "Buy a license" are never this PC's.
            assert!(self.held.paid());
        }
        if has_key {
            assert_ne!(standing, Standing::TrialEnded);
        }
        // The token's 30 days run, whatever the site says meanwhile.
        if has_key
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
    for wrong in EVERY_WRONG {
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
    for wrong in EVERY_WRONG {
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
    for wrong in EVERY_WRONG {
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
            matches!(wrong, Wrong::Says(_, body) if body.contains("invalid_key")),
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

/// Both ways the site does end a license, at once and with their own words.
#[test]
fn a_refund_and_a_pc_taken_off_end_it_at_the_next_check() {
    for (refund, gone) in [(true, Gone::Revoked), (false, Gone::TakenOff)] {
        let mut pc = customer();
        if refund {
            pc.site.revoked = true;
        } else {
            pc.site.spots.clear();
        }
        pc.run(pc.now.ms + DAY_MS + HOUR_MS);
        assert!(pc.held.gated && !pc.held.rechecking);
        assert_eq!(pc.held.stored.key, None);
        assert_eq!(pc.held.stored.gone, Some(gone));
        assert!(pc.held.paid());
        pc.run(pc.now.ms + 3 * DAY_MS);
        assert!(pc.asked.is_empty(), "asked with no key");
        // Typing the key brings a PC that was taken off back, and only that.
        assert_eq!(pc.type_key(), !refund);
        assert_eq!(pc.held.gated, refund);
    }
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
            10 if dice.below(3) == 0 => match dice.below(4) {
                0 => pc.site.revoked = true,
                1 => {
                    let device = pc.held.device.clone();
                    pc.site.spots.remove(&device);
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
    pc.run(pc.now.ms + 3 * DAY_MS);
    let licensed = pc.held.standing(pc.now.ms) == Standing::Licensed;
    let on_key = !pc.site.revoked && pc.site.spots.contains(&pc.held.device);
    assert_eq!(licensed, on_key);
    let full = pc.held.trouble == Some(Trouble::DeviceLimit);
    assert_eq!(pc.held.stored.key.is_some(), on_key || full);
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
