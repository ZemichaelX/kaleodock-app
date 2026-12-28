//! The license this PC holds: what is kept of it, what each answer of the
//! site does to it, and what comes next. No files, no network and no
//! Windows calls, so whole customer lives run in the tests (`lives.rs`).
//!
//! One rule above all (KD-137): a paid key goes only on a word that is
//! about this license. `revoked` turns it off at once, and `not_activated`
//! with support for its reason says that this PC was taken off it.
//! `not_activated` alone doesn't (KD-161): two Windows accounts on one PC
//! share the device ID, so one that uninstalls or releases this PC takes the
//! spot of the other. The other, which released nothing itself, asks for a
//! spot again by itself, and the dock goes off only when other PCs have them
//! all. Everything else, `invalid_key` too, is a
//! site that didn't confirm the key: a restored backup or a wrong database
//! says that to every customer at once. The key and the token stay, the
//! site is asked again, and the token's 30 days run. If they run out, the
//! dock goes off as on a PC too long offline, and the key is still asked
//! for by itself.
//!
//! A key that was turned off stays here without its token: the dock is off,
//! and the site is asked about it once a day, after [`LONG_OFF_MS`] once a
//! week. A bank's dispute that ends well turns the key on again, and then
//! the dock comes back with nothing to type.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use super::{
    Answer, Claims, DAY_MS, Devices, Env, Fresh, REVALIDATE_MS, Refusal, Standing, TRIAL_DAYS,
    TokenError, answer, device_id, devices, http_date_ms, judge_fresh, judged_now, next_day_ms,
    raise_high_water, refunded, released, reminder_due, revalidate_due, standing_with_key,
    taken_off_by_support, trial_start, verify,
};

/// After a daily check that left no usable token, the next try.
pub const RETRY: Duration = Duration::from_hours(1);
/// With the dock held back for a saved key, how often the site is asked
/// again while the license window is open: a network that comes back, or a
/// clock put right, is noticed within this. It is also the pause after any
/// answer that leaves no usable token, so the site is never asked without
/// one.
pub const RECHECK: Duration = Duration::from_secs(30);
/// The longest wait: a PC that slept wakes up this late at most, since a
/// timer doesn't count the sleep.
pub const LONGEST_WAIT_MS: i64 = 60 * 60_000;
/// A key that is off for this long is asked about once a week, no longer
/// once a day.
pub const LONG_OFF_MS: i64 = 90 * DAY_MS;

/// A moment, on two clocks.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    /// This PC's clock, ms since 1970. The user can change it.
    pub ms: i64,
    /// Time that passed since the app started. No clock change moves it.
    pub up: Duration,
}

/// Why a key that was here doesn't count. Kept until a key works: the
/// license window says it, in place of the trial's words and "Buy a license".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Gone {
    /// Support took this PC off its key, says the site.
    TakenOff,
    /// The site turned the key off: a refund, or a payment that was
    /// disputed. The key itself stays, to be asked about again.
    Revoked,
    /// The user released this PC.
    Released,
}

/// What is in the way of a saved key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The site wasn't reached.
    Offline,
    /// The site's token is good by its own time, not by this PC's clock.
    ClockWrong,
    /// Other PCs have every spot of the key.
    DeviceLimit,
    /// The site says that it doesn't know the key, which worked here.
    Unconfirmed,
}

/// `license.json` in the app's data folder.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)] // Each is a field of the file.
pub struct Stored {
    pub trial_started_ms: Option<i64>,
    pub key: Option<String>,
    pub token: Option<String>,
    /// The site's last answer to a check, ms since 1970.
    pub checked_ms: Option<i64>,
    /// Only where Windows' machine GUID can't be read: a device ID made
    /// once on this PC.
    pub device: Option<String>,
    /// The latest time seen, ms since 1970: this PC's clock at its
    /// latest, or the site's time after a good check.
    pub high_water_ms: Option<i64>,
    /// How many PCs the key is on, as the site last said.
    pub devices: Option<Devices>,
    /// The app was uninstalled with this key and its spot was, or may have
    /// been, freed: the next start takes the spot back.
    pub uninstalled: bool,
    /// Why the key that was here doesn't count, until one does.
    pub gone: Option<Gone>,
    /// The site said that the key was turned off for a refund.
    pub refunded: bool,
    /// When the site first said that the key is off, ms since 1970.
    pub off_since_ms: Option<i64>,
    /// [`Gone::TakenOff`] as builds before [`Gone`] kept it. Only read.
    #[serde(skip_serializing)]
    pub taken_off: bool,
    /// The trial day its last reminder showed on.
    pub reminded_day: Option<u32>,
    /// The license window has been on screen for a trial that was over.
    pub end_shown: bool,
}

/// What the site said to one request.
#[derive(Debug, Clone)]
pub struct Reply {
    pub answer: Answer,
    /// The site says that this PC has no spot on the key any more.
    pub released: bool,
    /// The site says that the key is off because it was refunded.
    pub refunded: bool,
    /// The site says that support took this PC off the key.
    pub by_support: bool,
    /// How many PCs the key is on, when the site said.
    pub devices: Option<Devices>,
    /// The site's time, from its `Date` header, ms since 1970.
    pub server_ms: Option<i64>,
}

impl Reply {
    #[must_use]
    pub fn read(status: u16, body: &str, date: Option<&str>) -> Self {
        Self {
            answer: answer(status, body),
            released: released(status, body),
            refunded: refunded(body),
            by_support: taken_off_by_support(body),
            devices: devices(body),
            server_ms: date.and_then(http_date_ms),
        }
    }

    /// Whether this PC, checked, has no spot on its key and may ask for one
    /// by itself: an uninstall or another Windows account gave it up. Never
    /// after support took this PC off.
    #[must_use]
    pub fn may_take_back(&self) -> bool {
        self.answer == Answer::Refused(Refusal::NotActivated) && !self.by_support
    }
}

/// The license as it stands while the app runs.
#[derive(Debug, Clone)]
pub struct Held {
    pub stored: Stored,
    pub device: String,
    pub public_key: Option<[u8; 32]>,
    pub env: Env,
    /// The dock didn't start: the trial ended with no key, or a saved
    /// key's token ran out and the site hasn't confirmed the key yet.
    pub gated: bool,
    /// Gated with a saved key, to check or turned off: the dock starts by
    /// itself once the site confirms it.
    pub rechecking: bool,
    /// The last answer (or silence) that left no usable token, by
    /// [`Now::up`]: a clock put right must not stop the tries.
    pub tried: Option<Duration>,
    /// What is in the way since then, for the license window.
    pub trouble: Option<Trouble>,
}

/// What a check of the saved key did to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// Something to keep: save it.
    Save,
    /// Nothing new; the next try waits.
    Waits,
}

/// How a typed key's token was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    Done(Claims),
    /// Kept, but this PC's clock is wrong by the site's time.
    ClockWrong,
    Bad(TokenError),
}

/// How "Release this PC" went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freed {
    /// This PC has no spot on the key: the key was forgotten here.
    Done,
    Offline,
    Busy,
    /// The site answered, but not that this PC is off the key.
    Unconfirmed,
}

/// What comes next, and how long to wait first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Check(String),
    /// The trial's reminder, on its day `day`.
    Remind {
        day: u32,
        days_left: u32,
        ends_ms: i64,
    },
    /// The dock's end: the trial is over, or the key has to be checked. It
    /// waits while an app has the whole screen ([`Hold`]).
    End,
    /// The same for a trial that no file knows. Only the app can tell.
    EndFromMemory,
    /// A saved key the dock was held back for checked out.
    StartDock,
    Wait(i64),
}

/// While an app has the whole screen, how often the end looks again.
pub const HOLD_LOOK: Duration = Duration::from_mins(1);
/// How long the end waits for that at most.
pub const HOLD_MOST: Duration = Duration::from_hours(4);

/// The dock's end never cuts into a full-screen game, film or slide show: it
/// waits until that is over, for [`HOLD_MOST`] at most (KD-282). Nothing else
/// delays it.
#[derive(Debug, Default, Clone, Copy)]
pub struct Hold {
    /// When the end was first held back, by [`Now::up`].
    since: Option<Duration>,
}

impl Hold {
    /// The end is due. How long it still waits before the next look; `None`
    /// is now.
    pub fn wait(&mut self, up: Duration, fullscreen: bool) -> Option<Duration> {
        if !fullscreen {
            return None;
        }
        let since = *self.since.get_or_insert(up);
        let left = HOLD_MOST.saturating_sub(up.saturating_sub(since));
        (!left.is_zero()).then(|| left.min(HOLD_LOOK))
    }

    /// Whether the end is held back at the moment.
    #[must_use]
    pub fn on(&self) -> bool {
        self.since.is_some()
    }
}

/// Brings a state that was read, or a new one, up to `now_ms`: the latest
/// time seen, the trial's start and this PC's device ID, from `machine` or,
/// without one, made once from `made`. Returns the device ID, and whether
/// the state changed.
pub fn prepare(
    stored: &mut Stored,
    now_ms: i64,
    machine: Option<&str>,
    made: &str,
) -> (String, bool) {
    let before = stored.clone();
    if std::mem::take(&mut stored.taken_off) && stored.key.is_none() {
        stored.gone = stored.gone.or(Some(Gone::TakenOff));
    }
    stored.high_water_ms = Some(raise_high_water(stored.high_water_ms, now_ms));
    let start = trial_start(
        stored.trial_started_ms,
        judged_now(now_ms, stored.high_water_ms),
    );
    match stored.trial_started_ms {
        None => info!("license: the free trial starts today"),
        Some(saved) if saved != start => {
            warn!("license: the trial's start was in the future; it counts from now");
        }
        Some(_) => {}
    }
    stored.trial_started_ms = Some(start);
    let device = if let Some(machine) = machine {
        device_id(machine)
    } else if let Some(device) = stored.device.clone() {
        device
    } else {
        let device = device_id(made);
        stored.device = Some(device.clone());
        warn!("license: no machine GUID; this PC has a device ID of its own");
        device
    };
    let changed = *stored != before;
    (device, changed)
}

impl Held {
    #[must_use]
    pub fn new(stored: Stored, device: String, public_key: Option<[u8; 32]>, env: Env) -> Self {
        Self {
            stored,
            device,
            public_key,
            env,
            gated: false,
            rechecking: false,
            tried: None,
            trouble: None,
        }
    }

    /// Whether the dock may start, decided as the app starts.
    pub fn gate(&mut self, now_ms: i64) -> Standing {
        let standing = self.standing(now_ms);
        self.gated = matches!(standing, Standing::TrialEnded | Standing::KeyToCheck);
        self.rechecking =
            standing == Standing::KeyToCheck || (self.gated && self.off_key().is_some());
        standing
    }

    /// The time to judge the trial and the token by.
    fn judged(&self, now_ms: i64) -> i64 {
        judged_now(now_ms, self.stored.high_water_ms)
    }

    /// Moves the latest time seen up to `now_ms`. Returns whether it moved.
    pub fn observe(&mut self, now_ms: i64) -> bool {
        let high = Some(raise_high_water(self.stored.high_water_ms, now_ms));
        let moved = self.stored.high_water_ms != high;
        self.stored.high_water_ms = high;
        moved
    }

    /// What the saved token says, if it can be used.
    #[must_use]
    pub fn claims(&self, now_ms: i64) -> Option<Claims> {
        let token = self.stored.token.as_deref()?;
        let key = self.public_key.as_ref()?;
        let at = self.judged(now_ms).div_euclid(1000);
        verify(token, key, &self.device, self.env, at).ok()
    }

    /// The saved key, when the site turned it off.
    #[must_use]
    pub fn off_key(&self) -> Option<&str> {
        let off = self.stored.gone == Some(Gone::Revoked);
        self.stored.key.as_deref().filter(|_| off)
    }

    /// The key our uninstaller marked, when its spot has to be taken back
    /// before the dock can start.
    #[must_use]
    pub fn key_to_take_back(&self, now_ms: i64) -> Option<String> {
        let waits = self.off_key().is_some() && self.off_left(now_ms) > 0;
        let key = self.stored.key.clone()?;
        (self.gated && self.stored.uninstalled && !waits).then_some(key)
    }

    #[must_use]
    pub fn standing(&self, now_ms: i64) -> Standing {
        let at = self.judged(now_ms);
        standing_with_key(
            self.claims(now_ms).is_some(),
            self.stored.key.is_some() && self.off_key().is_none(),
            trial_start(self.stored.trial_started_ms, at),
            at,
        )
    }

    /// Whether the trial is over only by a time that this PC's clock was at
    /// once and isn't any more: it had jumped, and the seven days may not
    /// have passed (KD-288).
    #[must_use]
    pub fn ended_by_a_jump(&self, now_ms: i64) -> bool {
        let start = trial_start(self.stored.trial_started_ms, self.judged(now_ms));
        self.standing(now_ms) == Standing::TrialEnded && now_ms < next_day_ms(start, TRIAL_DAYS)
    }

    /// Whether this PC holds a paid license, or has held one: nothing here
    /// offers to sell another.
    #[must_use]
    pub fn paid(&self) -> bool {
        self.stored.key.is_some() || self.stored.gone.is_some()
    }

    /// The license window is on screen. Whether that is news to keep: the
    /// first time it says that the trial is over to who never had a key.
    pub fn window_shown(&mut self) -> bool {
        let first = self.gated && !self.paid() && !self.stored.end_shown;
        self.stored.end_shown |= first;
        first
    }

    /// Whether this start has nothing to show and ends by itself: Windows
    /// made it at sign-in, the trial is over, and the window has said so
    /// once. Never with a key, or after one: the site may still have to be
    /// asked, or the window has more to say than that.
    #[must_use]
    pub fn ends_quietly(&self, at_sign_in: bool) -> bool {
        at_sign_in && self.gated && !self.paid() && self.stored.end_shown
    }

    /// Judges a token the site just sent. A good token's site time becomes
    /// the latest time seen, even if it is earlier: a clock that was once
    /// set far ahead can't lock the PC for good.
    fn take_token(&mut self, token: &str, server_ms: Option<i64>, now_ms: i64) -> Fresh {
        let Some(public_key) = self.public_key.as_ref() else {
            return Fresh::Bad(TokenError::Signature);
        };
        let high = self.stored.high_water_ms;
        let fresh = judge_fresh(
            token,
            public_key,
            &self.device,
            self.env,
            now_ms,
            high,
            server_ms,
        );
        if matches!(fresh, Fresh::Good(_)) && server_ms.is_some() {
            self.stored.high_water_ms = server_ms;
        }
        fresh
    }

    /// An answer, or none, that left no usable token: the next try waits,
    /// and the license window says what is in the way.
    fn stuck(&mut self, now: Now, trouble: Option<Trouble>) -> Settled {
        self.tried = Some(now.up);
        self.trouble = trouble;
        Settled::Waits
    }

    fn confirmed(&mut self, now: Now) -> Settled {
        self.stored.checked_ms = Some(now.ms);
        self.tried = None;
        self.trouble = None;
        Settled::Save
    }

    /// The site turned the key off. It stays without its token, and with
    /// the mark of a reinstall: on again, that takes its spot back.
    fn turn_off(&mut self, refunded: bool, now: Now) -> Settled {
        self.stored.token = None;
        self.stored.gone = Some(Gone::Revoked);
        self.stored.refunded = refunded;
        self.stored.off_since_ms.get_or_insert(now.ms);
        self.confirmed(now)
    }

    /// The key counts again.
    fn turn_on(&mut self) {
        self.stored.gone = None;
        self.stored.refunded = false;
        self.stored.off_since_ms = None;
    }

    fn forget(&mut self, why: Gone) -> Settled {
        self.turn_on();
        self.stored.key = None;
        self.stored.token = None;
        self.stored.checked_ms = None;
        self.stored.uninstalled = false;
        self.stored.gone = Some(why);
        self.tried = None;
        self.trouble = None;
        Settled::Save
    }

    /// Takes the site's answer to a check of `key`; `back` when it was an
    /// activation, because the check's own answer was that this PC has no
    /// spot and may take one ([`Reply::may_take_back`]). Every answer that
    /// leaves no usable token goes through [`Held::stuck`], so the next one
    /// waits. Only `revoked` and support's word end the license.
    pub fn settle(&mut self, key: &str, back: bool, reply: Option<Reply>, now: Now) -> Settled {
        if self.stored.key.as_deref() != Some(key) {
            info!("license: another key was typed meanwhile; this answer doesn't count");
            return Settled::Waits;
        }
        let Some(reply) = reply else {
            return self.stuck(now, Some(Trouble::Offline));
        };
        let known = self.stored.devices;
        self.stored.devices = reply.devices.or(known);
        match reply.answer {
            Answer::Refused(Refusal::Revoked) => {
                info!(
                    refunded = reply.refunded,
                    "license: the site turned the key off; it is asked about again later"
                );
                self.stored.devices = reply.devices;
                self.turn_off(reply.refunded, now)
            }
            Answer::Refused(Refusal::NotActivated) if reply.by_support => {
                info!("license: support took this PC off the key; the key is forgotten here");
                self.forget(Gone::TakenOff)
            }
            Answer::Refused(refusal) => {
                info!(
                    ?refusal,
                    "license: the site didn't confirm the key; asking again later"
                );
                let trouble = match refusal {
                    Refusal::DeviceLimit => Some(Trouble::DeviceLimit),
                    Refusal::InvalidKey | Refusal::NotActivated => Some(Trouble::Unconfirmed),
                    refusal if refusal.from_elsewhere() => Some(Trouble::Offline),
                    _ => None,
                };
                self.stuck(now, trouble);
                // This PC has no spot, and there is none left for it. The key
                // works, and is asked for again until a spot is free.
                if back && refusal == Refusal::DeviceLimit {
                    info!("license: other PCs have every spot of the key");
                    self.turn_on();
                    self.stored.token = None;
                    return Settled::Save;
                }
                Settled::Waits
            }
            Answer::Token(token) => match self.take_token(&token, reply.server_ms, now.ms) {
                Fresh::Good(_) => {
                    if back {
                        info!("license: this PC had no spot on the key; it has one again");
                    }
                    if self.off_key().is_some() {
                        info!("license: the site turned the key on again");
                    }
                    self.turn_on();
                    self.stored.token = Some(token);
                    self.stored.uninstalled = false;
                    self.confirmed(now)
                }
                Fresh::ClockWrong => {
                    warn!(
                        "license: this PC's clock is wrong by the site's time; asking again later"
                    );
                    let off = self.off_key().is_some();
                    self.turn_on();
                    self.stuck(now, Some(Trouble::ClockWrong));
                    if off { Settled::Save } else { Settled::Waits }
                }
                Fresh::Bad(err) => {
                    warn!(%err, "license: the site's new token didn't check out; asking again later");
                    self.stuck(now, None)
                }
            },
            // An activation always comes with a token, and a check without
            // one is worth no more than the token already here. After an
            // uninstall it doesn't say that this PC has its spot.
            Answer::Done if !back && !self.stored.uninstalled && self.claims(now.ms).is_some() => {
                self.confirmed(now)
            }
            Answer::Done => {
                warn!("license: the site sent no token; asking again later");
                self.stuck(now, None)
            }
        }
    }

    /// Takes the token of a key that was just typed. The key is kept even
    /// when this PC's clock is wrong: once that is put right, the dock
    /// starts by itself.
    pub fn typed(
        &mut self,
        key: String,
        token: String,
        devices: Option<Devices>,
        server_ms: Option<i64>,
        now: Now,
    ) -> Typed {
        let fresh = self.take_token(&token, server_ms, now.ms);
        if let Fresh::Bad(err) = fresh {
            warn!(%err, "license: the site's token didn't check out");
            return Typed::Bad(err);
        }
        self.stored.key = Some(key);
        self.stored.token = Some(token);
        self.stored.devices = devices;
        self.stored.uninstalled = false;
        self.turn_on();
        if let Fresh::Good(claims) = fresh {
            info!(max = claims.max, "license: activated on this PC");
            self.confirmed(now);
            Typed::Done(claims)
        } else {
            warn!("license: activated, but this PC's clock is wrong by the site's time");
            self.stuck(now, Some(Trouble::ClockWrong));
            Typed::ClockWrong
        }
    }

    /// Takes the site's answer to "Release this PC". The key goes only when
    /// the site clearly says that this PC has no spot on it: `released` in a
    /// good answer (`false` is a PC that had none), or a refusal that ends
    /// the license. An empty 200 says nothing.
    pub fn free(&mut self, key: &str, reply: Option<Reply>) -> Freed {
        let Some(reply) = reply else {
            return Freed::Offline;
        };
        let off = match reply.answer {
            Answer::Refused(Refusal::Revoked) => Some(Gone::Revoked),
            Answer::Refused(Refusal::NotActivated) => Some(Gone::Released),
            Answer::Refused(_) => None,
            Answer::Token(_) | Answer::Done => reply.released.then_some(Gone::Released),
        };
        if let Some(why) = off {
            // Another key was typed meanwhile: that one stays.
            if self.stored.key.as_deref() == Some(key) {
                // What's left on the key, to show once this PC is off it.
                self.stored.devices = reply.devices;
                self.forget(why);
            }
            info!("license: this PC was released from the key");
            return Freed::Done;
        }
        info!(
            answer = said(&reply.answer),
            "license: the site didn't release this PC"
        );
        match reply.answer {
            Answer::Token(_) | Answer::Done | Answer::Refused(Refusal::InvalidKey) => {
                Freed::Unconfirmed
            }
            Answer::Refused(refusal) if refusal.from_elsewhere() => Freed::Offline,
            Answer::Refused(_) => Freed::Busy,
        }
    }

    /// How long until a key that is off is asked about again, ms.
    fn off_left(&self, now_ms: i64) -> i64 {
        let off_for = self.stored.off_since_ms.map_or(0, |since| now_ms - since);
        let every = if off_for >= LONG_OFF_MS {
            7 * DAY_MS
        } else {
            DAY_MS
        };
        match self.stored.checked_ms {
            // A clock that was set back must not put it off for ever.
            Some(last) if last <= now_ms => (last + every - now_ms).max(0),
            _ => 0,
        }
    }

    /// The next ask about a key that is off. Without an answer it is tried
    /// again as any other key is.
    fn plan_off(&self, key: &str, now: Now) -> Next {
        let again = if self.gated && self.trouble == Some(Trouble::Offline) {
            RECHECK
        } else {
            RETRY
        };
        let retry = self
            .tried
            .map_or(0, |tried| ms((tried + again).saturating_sub(now.up)));
        match self.off_left(now.ms).max(retry) {
            0 => Next::Check(key.to_owned()),
            left => Next::Wait(left),
        }
    }

    /// What to do next. `unread`: neither license file can be read.
    /// `remind_left`: how long the trial's reminder is still put off, ms.
    #[must_use]
    pub fn plan(&self, now: Now, unread: bool, remind_left: i64) -> Next {
        let Some(off) = self.off_key() else {
            return self.plan_on(now, unread, remind_left);
        };
        let ask = self.plan_off(off, now);
        match (self.plan_on(now, unread, remind_left), ask) {
            (Next::Wait(wait), Next::Wait(ask)) => Next::Wait(wait.min(ask)),
            // With the dock off, or on in the trial.
            (Next::Wait(_), ask) => ask,
            (next, _) => next,
        }
    }

    /// The same with a key that is off left out of it.
    fn plan_on(&self, now: Now, unread: bool, remind_left: i64) -> Next {
        let key = self.stored.key.clone().filter(|_| self.off_key().is_none());
        let since = self.tried.map(|tried| now.up.saturating_sub(tried));
        let retry = since.map_or(0, |since| ms(RETRY.saturating_sub(since)));
        match self.standing(now.ms) {
            // With the dock off, the window waits for a key.
            Standing::TrialEnded if self.gated => Next::Wait(LONGEST_WAIT_MS),
            Standing::TrialEnded => Next::End,
            Standing::KeyToCheck => key.map_or(Next::Wait(LONGEST_WAIT_MS), |key| {
                plan_key_check(key, self.gated, since)
            }),
            // A trial: the files can be read again, and theirs still runs.
            Standing::Trial { .. } | Standing::Licensed if self.gated && self.rechecking => {
                Next::StartDock
            }
            Standing::Trial {
                day,
                days_left,
                ends_ms,
            } => {
                let at = self.judged(now.ms);
                let ends = ends_ms - at;
                // A saved key whose token can't be used is checked during
                // the trial too, so it never runs into the trial's end.
                if let Some(key) = key {
                    return if retry > 0 {
                        Next::Wait(ends.min(retry))
                    } else {
                        Next::Check(key)
                    };
                }
                // With the files unreadable these are no known trial's days:
                // the key in them may be a paid one.
                if !unread && reminder_due(day, self.stored.reminded_day) {
                    return match remind_left {
                        0 => Next::Remind {
                            day,
                            days_left,
                            ends_ms,
                        },
                        wait => Next::Wait(wait.min(ends)),
                    };
                }
                let start = trial_start(self.stored.trial_started_ms, at);
                // Awake at each new day: the next reminder, the end, and
                // an open window counts one less.
                Next::Wait((next_day_ms(start, day) - at).min(ends))
            }
            Standing::Licensed => {
                let Some(key) = key else {
                    return Next::Wait(LONGEST_WAIT_MS);
                };
                let due = self.stored.uninstalled || revalidate_due(self.stored.checked_ms, now.ms);
                if due && retry == 0 {
                    return Next::Check(key);
                }
                // Never sooner than a retry: a check that can't be made yet
                // must not spin the watcher.
                let check = if due {
                    retry
                } else {
                    self.stored.checked_ms.unwrap_or(now.ms) + REVALIDATE_MS - now.ms
                };
                let expires = self.claims(now.ms).map_or(i64::MAX, |claims| {
                    claims
                        .exp
                        .saturating_mul(1000)
                        .saturating_sub(self.judged(now.ms))
                });
                Next::Wait(check.min(expires))
            }
        }
    }
}

/// An answer for the log, without its token.
fn said(answer: &Answer) -> String {
    match answer {
        Answer::Token(_) => "a token".to_owned(),
        Answer::Done => "nothing about this PC".to_owned(),
        Answer::Refused(refusal) => format!("{refusal:?}"),
    }
}

fn ms(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
}

/// A saved key whose token can't be used, `since_tried` the last answer
/// that didn't help. Held back, the dock waits while the site is asked
/// every [`RECHECK`]. Running, the site is asked once straight away; if
/// that doesn't help, the app restarts into the license window, which
/// keeps asking.
fn plan_key_check(key: String, gated: bool, since_tried: Option<Duration>) -> Next {
    match since_tried.map(|since| RECHECK.saturating_sub(since)) {
        Some(left) if !left.is_zero() && gated => Next::Wait(ms(left)),
        Some(left) if !left.is_zero() => Next::End,
        _ => Next::Check(key),
    }
}

#[cfg(test)]
mod lives;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::license::DAY_MS;

    #[test]
    fn a_key_to_check_is_asked_for_straight_away_then_again_while_held_back() {
        let plan = |gated: bool, since: Option<Duration>| {
            plan_key_check("KD-AAAA-BBBB-CCCC-DDDD".to_owned(), gated, since)
        };
        let ago = |seconds: u64| Some(Duration::from_secs(seconds));
        assert!(matches!(plan(true, None), Next::Check(_)));
        assert!(matches!(plan(true, ago(10)), Next::Wait(20_000)));
        assert!(matches!(plan(true, Some(RECHECK)), Next::Check(_)));
        // Running: asked once; if that didn't help, into the window.
        assert!(matches!(plan(false, None), Next::Check(_)));
        assert!(matches!(plan(false, ago(1)), Next::End));
        // A failed daily check long ago doesn't skip the first try.
        assert!(matches!(plan(false, Some(RETRY)), Next::Check(_)));
    }

    /// KD-282: the end waits for a game, not for ever.
    #[test]
    fn the_end_waits_for_a_full_screen_app_for_four_hours_at_most() {
        let mut hold = Hold::default();
        // Nothing in front: it comes at once, as before.
        assert_eq!(hold.wait(Duration::ZERO, false), None);
        assert!(!hold.on());

        let due = Duration::from_hours(9);
        let mut waited = Duration::ZERO;
        let mut looks = 0;
        while let Some(wait) = hold.wait(due + waited, true) {
            assert!(hold.on() && wait <= HOLD_LOOK && !wait.is_zero());
            waited += wait;
            looks += 1;
        }
        assert_eq!(waited, HOLD_MOST);
        assert_eq!(looks, 240);

        // The game ends: the next look lets it go.
        let mut hold = Hold::default();
        assert_eq!(hold.wait(due, true), Some(HOLD_LOOK));
        assert_eq!(hold.wait(due + HOLD_LOOK, false), None);

        // Another one straight after doesn't start the four hours anew.
        let mut hold = Hold::default();
        assert!(hold.wait(due, true).is_some());
        assert!(hold.wait(due + HOLD_MOST, true).is_none());
    }

    /// KD-288: a clock that was ahead for a moment ended the trial.
    #[test]
    fn a_trial_a_clock_ended_too_early_is_told_from_one_that_ran_out() {
        let start = 100 * DAY_MS;
        let mut stored = Stored::default();
        let (device, _) = prepare(&mut stored, start, Some("guid"), "made");
        let mut held = Held::new(stored, device, None, Env::Live);
        assert!(!held.ended_by_a_jump(start));
        held.observe(start + 365 * DAY_MS);
        // Set right again, on day 2.
        let now = start + DAY_MS;
        assert_eq!(held.standing(now), Standing::TrialEnded);
        assert!(held.ended_by_a_jump(now));
        // Seven days did pass.
        assert!(!held.ended_by_a_jump(start + 7 * DAY_MS));
    }

    /// A state from before [`Gone`] still reads, its key included.
    #[test]
    fn an_older_state_still_reads() -> Result<(), serde_json::Error> {
        let old = r#"{"trialStartedMs":5,"key":"KD-7Q4M-2XRT-9HCP-MW3B","takenOff":false}"#;
        let stored: Stored = serde_json::from_str(old)?;
        assert_eq!(stored.trial_started_ms, Some(5));
        assert!(stored.key.is_some());
        assert_eq!(stored.gone, None);
        // A PC that was taken off its key keeps saying so.
        let mut stored: Stored = serde_json::from_str(r#"{"takenOff":true}"#)?;
        prepare(&mut stored, DAY_MS, Some("guid"), "made");
        assert_eq!(stored.gone, Some(Gone::TakenOff));
        let text = serde_json::to_string(&stored)?;
        assert_eq!(serde_json::from_str::<Stored>(&text)?, stored);
        Ok(())
    }

    /// The words for a refund come only with the site's own word for it, and
    /// follow the last one.
    #[test]
    fn a_refund_is_said_only_when_the_site_says_so() {
        let mut stored = Stored {
            key: Some("KD-7Q4M-2XRT-9HCP-MW3B".to_owned()),
            ..Stored::default()
        };
        let (device, _) = prepare(&mut stored, DAY_MS, Some("guid"), "made");
        let mut held = Held::new(stored, device, None, Env::Live);
        let now = Now {
            ms: DAY_MS,
            up: Duration::ZERO,
        };
        for (body, refund) in [
            (r#"{"ok":false,"error":"revoked"}"#, false),
            (r#"{"ok":false,"error":"revoked","reason":"refund"}"#, true),
            (
                r#"{"ok":false,"error":"revoked","reason":"dispute"}"#,
                false,
            ),
        ] {
            let reply = Reply::read(403, body, None);
            let settled = held.settle("KD-7Q4M-2XRT-9HCP-MW3B", false, Some(reply), now);
            assert_eq!(settled, Settled::Save);
            assert!(held.off_key().is_some());
            assert_eq!(held.stored.refunded, refund, "{body}");
        }
    }

    #[test]
    fn a_trial_of_seven_days_is_what_a_new_pc_gets() {
        let mut stored = Stored::default();
        let (device, changed) = prepare(&mut stored, DAY_MS, Some("guid"), "made");
        assert!(changed);
        assert_eq!(device, device_id("guid"));
        assert_eq!(stored.device, None);
        let mut held = Held::new(stored, device, None, Env::Live);
        assert!(matches!(held.gate(DAY_MS), Standing::Trial { day: 1, .. }));
        assert!(!held.gated && !held.paid());
        assert_eq!(held.gate(8 * DAY_MS), Standing::TrialEnded);
        assert!(held.gated && !held.rechecking);
    }
}
