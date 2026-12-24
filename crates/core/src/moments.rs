//! Smart moments, v1 (docs/decisions.md; Figma "Smart moments settings"
//! 476:30609 and "Smart moment toast" 476:30686): small things Kaleo does
//! on its own, one switch each.
//!
//! - **Focus when a meeting starts**: Do Not Disturb goes on for the
//!   length of a calendar event, then off.
//! - **Pause music when a call starts**: the player pauses when the mic or
//!   the camera turns on, and plays again when the call ends.
//! - **Quiet hours**: Do Not Disturb at night, between two times.
//!
//! The rule they share (docs/decisions.md): a change Kaleo makes on its
//! own is put back when its moment ends, and on exit, **unless the user
//! has switched it by hand since**. From that switch on it is theirs, and
//! Kaleo leaves it alone until the next moment. Kaleo never turns off
//! what it did not turn on.
//!
//! Every Smart moment speaks through a toast from the dock, never the
//! Island. This file is the rule, with no Windows and no clock in it, so
//! it is tested on any OS: the caller says what happened and does what it
//! is told.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::ical::NO_TITLE;

/// The switches (Settings > Smart moments). All off until the user turns
/// one on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Switches {
    pub meeting_focus: bool,
    pub pause_on_call: bool,
    pub quiet_hours: bool,
    /// Quiet hours start, in minutes after midnight (22:00 is 1320).
    pub quiet_from: u16,
    /// Quiet hours end, in minutes after midnight (07:00 is 420).
    pub quiet_to: u16,
}

type Fields = serde_json::Map<String, serde_json::Value>;

/// A switch at `key`: its default where the file has none, and where what
/// it has is not a switch (`whole` is then cleared).
fn switch_at(fields: &Fields, key: &str, default: bool, whole: &mut bool) -> bool {
    match fields.get(key) {
        None => default,
        Some(serde_json::Value::Bool(on)) => *on,
        Some(_) => {
            *whole = false;
            default
        }
    }
}

/// A time of day at `key`, in minutes after midnight: its default where
/// the file has none, and where what it has is not a minute of the day.
fn minute_at(fields: &Fields, key: &str, default: u16, whole: &mut bool) -> u16 {
    let Some(value) = fields.get(key) else {
        return default;
    };
    match value.as_u64().and_then(|minute| u16::try_from(minute).ok()) {
        Some(minute) if minute < 1440 => minute,
        _ => {
            *whole = false;
            default
        }
    }
}

/// A moment in ms since 1970 at `key`, or none.
fn moment_at(fields: &Fields, key: &str, whole: &mut bool) -> Option<u64> {
    match fields.get(key) {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => value.as_u64().or_else(|| {
            *whole = false;
            None
        }),
    }
}

impl Switches {
    /// The names the switches are kept under.
    const KEYS: [&'static str; 5] = [
        "meetingFocus",
        "pauseOnCall",
        "quietHours",
        "quietFrom",
        "quietTo",
    ];

    /// The switches in `text`, or `None` when it is not switches: the
    /// file is damaged, which is not the same as the user having switched
    /// nothing (`crate::kept`). A switch a file lacks is its default.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        // An object and nothing else: a list would otherwise read as the
        // defaults, one by one.
        Some(Self::from_fields(value.as_object()?, &mut true))
    }

    /// The switches among `fields`, each read by itself: one that is not
    /// what its place takes (a word where a switch is, a time past the
    /// day's end) costs only itself. Its default stands, `whole` is
    /// cleared, and the others are the user's (KD-130: one such value
    /// used to cost every switch).
    fn from_fields(fields: &Fields, whole: &mut bool) -> Self {
        let default = Self::default();
        Self {
            meeting_focus: switch_at(fields, "meetingFocus", default.meeting_focus, whole),
            pause_on_call: switch_at(fields, "pauseOnCall", default.pause_on_call, whole),
            quiet_hours: switch_at(fields, "quietHours", default.quiet_hours, whole),
            quiet_from: minute_at(fields, "quietFrom", default.quiet_from, whole),
            quiet_to: minute_at(fields, "quietTo", default.quiet_to, whole),
        }
    }
}

impl Default for Switches {
    fn default() -> Self {
        Self {
            meeting_focus: false,
            pause_on_call: false,
            quiet_hours: false,
            quiet_from: 22 * 60,
            quiet_to: 7 * 60,
        }
    }
}

/// What the user turned down by hand, with the reason Do Not Disturb was
/// on for, kept in `moments.json` so that it holds over a restart
/// (KD-110). The owner's rule: a switch by hand wins until the reason
/// has ended and begun again. So each is kept with what names that one
/// time the reason held, and at the start it counts only while the same
/// reason still holds: the same meeting is still on, or it is still the
/// same night.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TurnedDown {
    /// A meeting, by its start (ms since 1970).
    pub meeting: Option<u64>,
    /// Quiet hours, by the start of that night (ms since 1970).
    pub night: Option<u64>,
}

/// `moments.json`: the switches, and what the user turned down by hand.
/// The switches lie at the top of the file, as they did before `turnedDown`
/// was kept, so an older file reads whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Kept {
    #[serde(flatten)]
    pub switches: Switches,
    pub turned_down: TurnedDown,
}

impl Kept {
    /// What `text` keeps, or `None` when it is not this file: it is
    /// damaged, which is not the user having switched nothing
    /// (`crate::kept`).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_each(text).map(|(kept, _)| kept)
    }

    /// What `text` keeps, value by value, and whether every value in it
    /// was understood. One that was not costs only itself: its default
    /// stands and the rest are the user's (KD-130). A name this build
    /// does not know (a newer build's) is not understood either, and is
    /// left out. `None` only when `text` is not this file at all.
    #[must_use]
    pub fn parse_each(text: &str) -> Option<(Self, bool)> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let fields = value.as_object()?;
        let mut whole = true;
        let switches = Switches::from_fields(fields, &mut whole);
        let turned_down = match fields.get("turnedDown") {
            None => TurnedDown::default(),
            Some(serde_json::Value::Object(down)) => {
                whole &= down.keys().all(|key| key == "meeting" || key == "night");
                TurnedDown {
                    meeting: moment_at(down, "meeting", &mut whole),
                    night: moment_at(down, "night", &mut whole),
                }
            }
            Some(_) => {
                whole = false;
                TurnedDown::default()
            }
        };
        whole &= fields
            .keys()
            .all(|key| key == "turnedDown" || Switches::KEYS.contains(&key.as_str()));
        Some((
            Self {
                switches,
                turned_down,
            },
            whole,
        ))
    }

    /// As it is kept.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned())
    }
}

/// When the quiet hours that are on at `now_ms` began (ms since 1970):
/// what names one night. `minute` is the local minute of the day at
/// `now_ms`, `from` the hours' start. Only meaningful inside the hours.
#[must_use]
pub fn night_start(now_ms: u64, minute: u16, from: u16) -> u64 {
    let since = (minute % 1440 + 1440 - from % 1440) % 1440;
    (now_ms / 60_000 * 60_000).saturating_sub(u64::from(since) * 60_000)
}

/// Whether two starts name the same night. They are worked out from the
/// clock, which a summer-time change moves by an hour in the middle of
/// a night; the next night starts a day later, so two hours apart is
/// still the same one.
#[must_use]
pub fn same_night(one: u64, other: u64) -> bool {
    one.abs_diff(other) <= 2 * 3_600_000
}

/// Whether `minute` of the day is inside quiet hours `from` to `to`. They
/// may run over midnight (22:00 to 07:00). The same time twice is no
/// hours at all.
#[must_use]
pub fn in_hours(minute: u16, from: u16, to: u16) -> bool {
    let (minute, from, to) = (minute % 1440, from % 1440, to % 1440);
    match from.cmp(&to) {
        Ordering::Less => (from..to).contains(&minute),
        Ordering::Greater => minute >= from || minute < to,
        Ordering::Equal => false,
    }
}

/// When the clock on the wall next shows minute `to` of the day, in ms
/// since 1970, seen from `now_ms`: the end of quiet hours. `shown` is
/// what the PC's clock shows at a moment ([`crate::wall`]). A whole day
/// ahead when it shows `to` right now.
///
/// The moment is looked up on the clock, never counted in minutes from
/// now: on the two nights the clocks change a day has 23 or 25 hours, and
/// counting said "Until 08:00" in March and "Until 06:00" in October for
/// hours that end at 07:00 (KD-271).
#[must_use]
pub fn hours_end(now_ms: u64, to: u16, shown: impl Fn(i64) -> i64) -> u64 {
    const MINUTE: i64 = 60_000;
    const DAY: i64 = 1440 * MINUTE;
    let now = i64::try_from(now_ms).unwrap_or(i64::MAX);
    let wall = shown(now);
    let today = wall - wall.rem_euclid(DAY) + i64::from(to % 1440) * MINUTE;
    // Today's, or tomorrow's when today's has passed. A day after that
    // only stands in for a clock that gives no later moment at all.
    [today, today + DAY, today + 2 * DAY]
        .into_iter()
        .flat_map(|at| crate::wall::moments(at, &shown))
        .find(|at| *at > now)
        .and_then(|at| u64::try_from(at).ok())
        .unwrap_or(now_ms)
}

/// The earlier of two ends of Do Not Disturb: the one set by hand for a
/// while (the widget's "30 min") and the one of a moment. Either may be
/// missing.
#[must_use]
pub fn earlier_end(timed: Option<u64>, moment: Option<u64>) -> Option<u64> {
    match (timed, moment) {
        (Some(timed), Some(moment)) => Some(timed.min(moment)),
        (one, other) => one.or(other),
    }
}

/// The calendar event that is on now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    pub title: String,
    pub start_ms: u64,
    pub end_ms: u64,
    /// When it ends, in the user's clock format: "15:00".
    pub until: String,
}

/// What a player says: which app it is (Windows' id for it) and whether
/// it plays. `Heard::default()` is no player at all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heard {
    pub source: String,
    pub playing: bool,
}

/// What Kaleo may send a player for a call (KD-223). Never the toggle:
/// sent to a player that had just stopped by itself, it started the music
/// in the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Pause,
    Play,
}

/// How a player stands when the press is about to go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    Playing,
    Paused,
    /// Stopped, closed, changing, or gone.
    Other,
}

/// Whether the press goes out: a pause only to a player that plays, a
/// play only to one that is paused. Anything else has changed by itself
/// or by the user's hand, and is left as it is.
#[must_use]
pub fn sends(press: Press, stands: Stands) -> bool {
    matches!(
        (press, stands),
        (Press::Pause, Stands::Playing) | (Press::Play, Stands::Paused)
    )
}

/// What came of a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// It went out, and the player took it.
    Sent,
    /// Nothing went out, or the player said no: it stands as it stood.
    NotSent,
    /// It went out, and no answer came in time. The player may still
    /// act on it a moment later.
    NoAnswer,
}

impl Pressed {
    /// Whether a pause that ended this way counts as Kaleo's, so that the
    /// music is played again after the call. One without an answer does:
    /// a player that takes longer than the wait to pause was still paused
    /// by Kaleo, and left paused it would stay off for good (round 2B).
    /// The play after the call only goes out if the player is paused by
    /// then ([`sends`]), so a pause that never took hold starts nothing.
    #[must_use]
    pub const fn pause_is_ours(self) -> bool {
        matches!(self, Self::Sent | Self::NoAnswer)
    }
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The time now: the minute of the day (local) and the meeting that
    /// is on, if any. Sent at start, at each boundary (a meeting's start
    /// or end, quiet hours' start or end) and when the calendar changes.
    Clock {
        minute: u16,
        meeting: Option<Meeting>,
    },
    /// Do Not Disturb as Windows has it now, with every ask of Kaleo's
    /// answered. Sent at start and on every change, whoever made it.
    Quiet(bool),
    /// Do Not Disturb as Windows had it while an ask of Kaleo's was still
    /// on its way there: the answer to an earlier ask, read late. It is
    /// noted and nothing is read into it, neither that the last ask has
    /// landed nor that the user switched by hand; [`Event::Quiet`] follows
    /// once Windows has answered the last ask (KD-106).
    QuietOnTheWay(bool),
    /// Windows' Do Not Disturb is there for the first time, and is on
    /// (`true`) or off. Until now it was Kaleo's own quiet: what a moment
    /// turned on is on its way to Windows (KD-200).
    QuietReached(bool),
    /// The mic or the camera turned on (`true`) or both are off.
    Call(bool),
    /// What the player Windows calls current says now. Sent on every
    /// change.
    Music(Heard),
    /// The pause for a call was not sent: the player had stopped by
    /// itself by then (KD-223). Nothing is Kaleo's to play again.
    PauseNotSent,
    /// The toast's "End Focus".
    EndFocus,
    /// The toast's "Keep it on".
    KeepFocus,
    /// What Kaleo just asked for won't come: the moment is over, but the
    /// Scene that is on keeps Do Not Disturb on, and it is the Scene's now.
    KeptByScene,
    /// The Scene that turned Do Not Disturb on is left while a moment holds
    /// it ([`Moments::holds`]): it stays on, and is the moment's now.
    LeftByScene,
    /// The user changed a switch or the hours.
    Switches(Switches),
    /// The dock is quitting.
    Exit,
}

/// One of a moment's toast buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    pub label: String,
    /// "end" or "keep": sent back as [`Event::EndFocus`] or
    /// [`Event::KeepFocus`].
    pub id: String,
}

/// A moment's toast (Figma 476:30610).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub title: String,
    pub body: String,
    pub buttons: Vec<Button>,
}

impl Event {
    /// What a piece of news about Do Not Disturb is: `on` as Windows had
    /// it when `handed` of Kaleo's own asks had been handed on to it, read
    /// when `made` asks have been made. With an ask made but not handed on
    /// it is the answer to an earlier ask read late: what Windows had on
    /// the way, not where it ends up and not the user's hand. The news
    /// comes again once the last ask is answered (KD-106: three changes
    /// before Windows' first answer was read could leave Do Not Disturb
    /// on).
    #[must_use]
    pub fn news(on: bool, handed: u64, made: u64) -> Self {
        if handed < made {
            Self::QuietOnTheWay(on)
        } else {
            Self::Quiet(on)
        }
    }
}

/// What the caller does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Turn Do Not Disturb on or off (Windows' own, through the same
    /// guarded path as the Control Center's tile).
    SetQuiet(bool),
    /// The user said to keep Do Not Disturb on ("Keep it on"): it is
    /// written down as their own switch at that moment, the way the
    /// Control Center's tile does, so that no exit puts it back
    /// (KD-108). Kaleo turned it on; from here it is the user's.
    KeepQuiet,
    /// Pause this player (its app's id), if it still plays.
    PauseMusic(String),
    /// Play this player again, if it is still paused.
    PlayMusic(String),
    /// Show a toast.
    Toast(Said),
}

/// Why Do Not Disturb is on by Kaleo's doing, for the words that say
/// until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Until {
    /// A meeting's end: "15:00".
    Meeting(String),
    /// Quiet hours' end, in minutes after midnight.
    Hours(u16),
}

/// The moments' state.
#[derive(Debug, Default)]
pub struct Moments {
    switches: Switches,
    minute: u16,
    meeting: Option<Meeting>,
    /// Do Not Disturb as Windows last said. `None` until it has.
    quiet: Option<bool>,
    /// What Kaleo last asked for and Windows has not confirmed yet. Only
    /// the last wish: an ask replaces the one before it, as it does on
    /// its way to Windows.
    asked: Option<bool>,
    /// Do Not Disturb is on because Kaleo turned it on, and the user has
    /// not switched it since.
    ours: bool,
    /// The meeting (by its start) the user said no to: ended Focus, kept
    /// it, or switched by hand. Kaleo leaves that one alone.
    left_meeting: Option<u64>,
    /// The user switched by hand during these quiet hours: Kaleo leaves
    /// them alone until they end.
    left_hours: bool,
    /// The meeting (by its start) whose toast has shown.
    said_meeting: Option<u64>,
    /// Kaleo's last switch did not land.
    missed: bool,
    player: Player,
}

/// The call and the music, for "Pause music when a call starts".
#[derive(Debug, Default)]
struct Player {
    /// The mic or the camera is on.
    call: bool,
    /// What the current player last said.
    heard: Heard,
    /// The player Kaleo paused for this call, while the user has not
    /// played it again since. Another player that plays and stops
    /// meanwhile (a video in the browser) changes nothing (KD-223).
    paused: Option<String>,
}

impl Moments {
    #[must_use]
    pub fn new(switches: Switches) -> Self {
        Self {
            switches,
            ..Self::default()
        }
    }

    /// The moments as the app starts, with what the user turned down by
    /// hand before it quit (`turned_down`, from the file), at `now_ms`, whose
    /// local minute of the day is `minute`. Each counts only while the
    /// same reason still holds (KD-110): quiet hours left that night
    /// stay left until the morning, and no longer. A meeting that was
    /// left is forgotten at the first look at the clock unless it is
    /// still on.
    #[must_use]
    pub fn restored(switches: Switches, turned_down: TurnedDown, now_ms: u64, minute: u16) -> Self {
        let mut moments = Self::new(switches);
        moments.minute = minute % 1440;
        moments.left_meeting = turned_down.meeting;
        moments.left_hours = in_hours(minute, switches.quiet_from, switches.quiet_to)
            && turned_down.night.is_some_and(|night| {
                same_night(night, night_start(now_ms, minute, switches.quiet_from))
            });
        moments
    }

    /// What the user has turned down by hand, to keep in the file: the
    /// meeting by its start, quiet hours by the start of this night.
    /// `minute` is the local minute of the day at `now_ms`.
    #[must_use]
    pub fn turned_down(&self, now_ms: u64, minute: u16) -> TurnedDown {
        TurnedDown {
            meeting: self.left_meeting,
            night: self
                .left_hours
                .then(|| night_start(now_ms, minute, self.switches.quiet_from)),
        }
    }

    /// Takes what happened and says what to do.
    pub fn on(&mut self, event: Event) -> Vec<Action> {
        let mut actions = Vec::new();
        match event {
            Event::Clock { minute, meeting } => {
                self.minute = minute % 1440;
                self.meeting = meeting;
                self.forget_ended();
                self.settle(&mut actions);
            }
            Event::Quiet(on) => {
                let changed = self.quiet.is_some_and(|was| was != on);
                self.quiet = Some(on);
                let asked = self.asked.take();
                if asked == Some(on) {
                    self.missed = false;
                } else if changed {
                    // Not what Kaleo asked for, and not what Windows had:
                    // the user switched it by hand. It is theirs from
                    // here.
                    self.missed = false;
                    self.hand_over();
                } else if asked.is_some() {
                    // Windows settled on what it had: Kaleo's switch did
                    // not land (Windows was busy with another switch, or
                    // did not answer). It is Kaleo's doing only if it is
                    // still on. Not asked again here, so a Windows that
                    // keeps refusing is not asked in a loop: the caller
                    // tries again later ([`Moments::missed`]).
                    self.ours = on;
                    self.missed = true;
                    return actions;
                }
                self.settle(&mut actions);
            }
            Event::QuietOnTheWay(on) => {
                // What Windows showed on the way to Kaleo's last ask.
                // Kept, so that the answer to that ask is compared with
                // what Windows really had before it.
                self.quiet = Some(on);
            }
            Event::QuietReached(on) => {
                let sent = self.ours && self.is_on() && !on;
                // On already, it is the user's.
                self.ours = sent;
                self.asked = sent.then_some(true);
                self.quiet = Some(on);
            }
            Event::KeptByScene => {
                self.asked = None;
                self.missed = false;
            }
            Event::LeftByScene => {
                self.ours = self.is_on();
                self.settle(&mut actions);
            }
            Event::Call(on) => self.call_changed(on, &mut actions),
            Event::Music(heard) => {
                // The paused player played again during the call: the
                // user wants it on.
                if heard.playing && self.player.paused.as_deref() == Some(heard.source.as_str()) {
                    self.player.paused = None;
                }
                self.player.heard = heard;
            }
            Event::PauseNotSent => self.player.paused = None,
            Event::EndFocus => {
                let was_ours = self.ours;
                self.hand_over();
                if was_ours && self.is_on() {
                    self.ask(false, &mut actions);
                }
            }
            Event::KeepFocus => {
                // Only what Kaleo turned on needs writing down as the
                // user's: what they had on themselves already is.
                let was_ours = self.ours;
                self.hand_over();
                if was_ours && self.is_on() {
                    actions.push(Action::KeepQuiet);
                }
            }
            Event::Switches(switches) => {
                self.switches = switches;
                self.forget_ended();
                self.settle(&mut actions);
            }
            Event::Exit => {
                // Put back what Kaleo changed on its own, unless it is
                // the user's by now. The music is left as it is: playing
                // it into a call on the way out would be worse.
                if self.ours && self.is_on() {
                    self.ask(false, &mut actions);
                }
                self.ours = false;
            }
        }
        actions
    }

    /// Kaleo's last switch of Do Not Disturb did not land, and nothing
    /// has settled it since. The caller sends the time again in a while
    /// ([`Event::Clock`]), which tries once more.
    #[must_use]
    pub fn missed(&self) -> bool {
        self.missed
    }

    /// Until when Do Not Disturb is on by Kaleo's doing, or `None` when
    /// it isn't (off, or the user's own).
    #[must_use]
    pub fn until(&self) -> Option<Until> {
        if !self.ours {
            return None;
        }
        if self.holds_meeting()
            && let Some(meeting) = &self.meeting
        {
            return Some(Until::Meeting(meeting.until.clone()));
        }
        self.holds_hours()
            .then_some(Until::Hours(self.switches.quiet_to))
    }

    /// When Do Not Disturb ends by Kaleo's doing, in ms since 1970: the
    /// meeting's end, or the next time the clock shows the end of quiet
    /// hours (`shown` is what the PC's clock shows at a moment). `None`
    /// when it isn't Kaleo's. For the Island and the Notifications widget,
    /// which name the time (KD-262: the Island said "Until you turn it
    /// off" through a meeting and quiet hours).
    #[must_use]
    pub fn until_ms(&self, now_ms: u64, shown: impl Fn(i64) -> i64) -> Option<u64> {
        match self.until()? {
            Until::Meeting(_) => self.meeting.as_ref().map(|meeting| meeting.end_ms),
            Until::Hours(to) => Some(hours_end(now_ms, to, shown)),
        }
    }

    /// A moment that is on wants Do Not Disturb, whoever turned it on.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.holds_meeting() || self.holds_hours()
    }

    /// Do Not Disturb is on, or about to be: what Kaleo asked for counts
    /// before Windows has confirmed it.
    fn is_on(&self) -> bool {
        self.asked.or(self.quiet) == Some(true)
    }

    fn holds_meeting(&self) -> bool {
        self.switches.meeting_focus
            && self
                .meeting
                .as_ref()
                .is_some_and(|meeting| self.left_meeting != Some(meeting.start_ms))
    }

    fn holds_hours(&self) -> bool {
        self.switches.quiet_hours
            && !self.left_hours
            && in_hours(
                self.minute,
                self.switches.quiet_from,
                self.switches.quiet_to,
            )
    }

    /// A moment that has ended no longer needs remembering as left.
    fn forget_ended(&mut self) {
        let on = self.meeting.as_ref().map(|meeting| meeting.start_ms);
        if self.left_meeting.is_some() && self.left_meeting != on {
            self.left_meeting = None;
        }
        if !in_hours(
            self.minute,
            self.switches.quiet_from,
            self.switches.quiet_to,
        ) {
            self.left_hours = false;
        }
    }

    /// The user took over: Do Not Disturb is theirs, and Kaleo leaves the
    /// moments that are on now alone.
    fn hand_over(&mut self) {
        self.ours = false;
        if let Some(meeting) = &self.meeting {
            self.left_meeting = Some(meeting.start_ms);
        }
        if in_hours(
            self.minute,
            self.switches.quiet_from,
            self.switches.quiet_to,
        ) {
            self.left_hours = true;
        }
    }

    fn ask(&mut self, on: bool, actions: &mut Vec<Action>) {
        self.missed = false;
        self.asked = Some(on);
        actions.push(Action::SetQuiet(on));
    }

    /// Makes Do Not Disturb what the moments call for.
    fn settle(&mut self, actions: &mut Vec<Action>) {
        // Until Windows has said how it is, nothing is changed.
        let Some(quiet) = self.quiet else {
            return;
        };
        let meeting = self.holds_meeting();
        let wanted = meeting || self.holds_hours();
        // What it is, or is about to be.
        let on = self.asked.unwrap_or(quiet);
        if wanted && !on {
            self.ours = true;
            self.ask(true, actions);
            if meeting {
                self.say_meeting(actions);
            }
        } else if wanted && self.ours && meeting {
            // Already on for quiet hours when a meeting starts: no toast,
            // nothing changes for the user.
        } else if !wanted && self.ours {
            self.ours = false;
            if on {
                self.ask(false, actions);
            }
        }
    }

    /// The meeting's toast, once per meeting.
    fn say_meeting(&mut self, actions: &mut Vec<Action>) {
        let Some(meeting) = &self.meeting else {
            return;
        };
        if self.said_meeting == Some(meeting.start_ms) {
            return;
        }
        self.said_meeting = Some(meeting.start_ms);
        actions.push(Action::Toast(Said {
            title: if meeting.title == NO_TITLE {
                "Focus is on for your meeting".to_owned()
            } else {
                format!("Focus is on for {}", meeting.title)
            },
            body: format!("Until {}. Notifications wait in the list.", meeting.until),
            buttons: vec![
                Button {
                    label: "End Focus".to_owned(),
                    id: "end".to_owned(),
                },
                Button {
                    label: "Keep it on".to_owned(),
                    id: "keep".to_owned(),
                },
            ],
        }));
    }

    fn call_changed(&mut self, on: bool, actions: &mut Vec<Action>) {
        if on == self.player.call {
            return;
        }
        self.player.call = on;
        if on {
            if self.switches.pause_on_call && self.player.heard.playing {
                let source = self.player.heard.source.clone();
                self.player.paused = Some(source.clone());
                actions.push(Action::PauseMusic(source));
            }
        } else if let Some(source) = self.player.paused.take()
            && !self.player.heard.playing
        {
            // Kaleo paused it, nobody has played it since, and nothing
            // else plays now.
            actions.push(Action::PlayMusic(source));
        }
    }
}

/// A timed calendar event (all-day ones are left out by the caller).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub title: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// The event that is on at `now_ms`: the one that started first, so the
/// meeting Kaleo already spoke for stays the one it holds until it ends.
#[must_use]
pub fn current(booked: &[Booked], now_ms: u64) -> Option<&Booked> {
    booked
        .iter()
        .filter(|event| event.start_ms <= now_ms && now_ms < event.end_ms)
        .min_by_key(|event| event.start_ms)
}

/// How long until something a moment waits for: a meeting's start or end,
/// or quiet hours' start or end. `None` when no switch that waits is on,
/// or nothing is ahead. `minute` is the local minute of the day at
/// `now_ms`. The caller sleeps this long (a change of the calendar, the
/// switches or the PC waking wakes it earlier), so nothing is polled.
#[must_use]
pub fn next_change(
    switches: &Switches,
    booked: &[Booked],
    now_ms: u64,
    minute: u16,
) -> Option<u64> {
    let mut next: Option<u64> = None;
    let mut take = |wait: u64| next = Some(next.map_or(wait, |known| known.min(wait)));
    if switches.meeting_focus {
        for at in booked
            .iter()
            .flat_map(|event| [event.start_ms, event.end_ms])
            .filter(|at| *at > now_ms)
        {
            take(at - now_ms);
        }
    }
    if switches.quiet_hours && switches.quiet_from != switches.quiet_to {
        let into_minute = now_ms % 60_000;
        for at in [switches.quiet_from, switches.quiet_to] {
            let mut minutes = (u64::from(at % 1440) + 1440 - u64::from(minute % 1440)) % 1440;
            if minutes == 0 {
                minutes = 1440;
            }
            take(minutes * 60_000 - into_minute);
        }
    }
    next
}

/// The clock's lead over UTC in minutes, from the local minute of the day
/// read next to `now_ms`. Every time zone is a multiple of a quarter hour,
/// so a reading taken across a minute's turn still gives the right one.
/// It may be a whole day out (+13:00 and -11:00 show the same minute),
/// which [`local_minute`] doesn't mind: only the time of day is used.
#[must_use]
pub fn offset_minutes(local_minute: u16, now_ms: u64) -> i32 {
    let utc = i32::try_from((now_ms / 60_000) % 1440).unwrap_or(0);
    let lead = i32::from(local_minute % 1440) - utc;
    let quarters = if lead >= 0 { lead + 7 } else { lead - 7 } / 15;
    quarters * 15
}

/// The local minute of the day at `at_ms`, for a clock that leads UTC by
/// `offset` minutes.
#[must_use]
pub fn local_minute(at_ms: u64, offset: i32) -> u16 {
    let utc = i64::try_from((at_ms / 60_000) % 1440).unwrap_or(0);
    let minute = (utc + i64::from(offset)).rem_euclid(1440);
    u16::try_from(minute).unwrap_or(0)
}

/// A time of day the way the user's clock writes it: "15:00" or
/// "3:00 PM".
#[must_use]
pub fn clock_text(minute: u16, hour12: bool) -> String {
    let (hour, past) = ((minute % 1440) / 60, minute % 60);
    if !hour12 {
        return format!("{hour:02}:{past:02}");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    let shown = match hour % 12 {
        0 => 12,
        other => other,
    };
    format!("{shown}:{past:02} {half}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_switches_file_is_not_the_user_having_switched_nothing() {
        // KD-101: only what is switches is read as switches.
        let read =
            Switches::parse("{\"meetingFocus\":false,\"quietHours\":true,\"quietFrom\":1380}");
        assert_eq!(
            read,
            Some(Switches {
                meeting_focus: false,
                quiet_hours: true,
                quiet_from: 1380,
                ..Switches::default()
            })
        );
        assert_eq!(Switches::parse("{}"), Some(Switches::default()));
        for damaged in ["", "{\"meetingFocus\": fal", "null", "[]"] {
            assert_eq!(Switches::parse(damaged), None, "{damaged}");
        }
        // A value that is not understood is not a damaged file: it costs
        // only itself (KD-130).
        assert_eq!(
            Switches::parse("{\"quietFrom\":\"late\"}"),
            Some(Switches::default())
        );
    }

    const HOUR: u64 = 3_600_000;
    const START: u64 = 1_800_000_000_000;

    fn all_on() -> Switches {
        Switches {
            meeting_focus: true,
            pause_on_call: true,
            quiet_hours: true,
            ..Switches::default()
        }
    }

    fn review() -> Meeting {
        Meeting {
            title: "Design review".to_owned(),
            start_ms: START,
            end_ms: START + HOUR,
            until: "15:00".to_owned(),
        }
    }

    fn clock(minute: u16, meeting: Option<Meeting>) -> Event {
        Event::Clock { minute, meeting }
    }

    /// Moments with every switch on, at 14:00, Do Not Disturb off.
    fn afternoon() -> Moments {
        let mut moments = Moments::new(all_on());
        assert!(moments.on(clock(14 * 60, None)).is_empty());
        assert!(moments.on(Event::Quiet(false)).is_empty());
        moments
    }

    fn quiet(actions: &[Action]) -> Vec<bool> {
        actions
            .iter()
            .filter_map(|action| match action {
                Action::SetQuiet(on) => Some(*on),
                _ => None,
            })
            .collect()
    }

    fn toasts(actions: &[Action]) -> Vec<&Said> {
        actions
            .iter()
            .filter_map(|action| match action {
                Action::Toast(said) => Some(said),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn hours_may_run_over_midnight() {
        assert!(in_hours(22 * 60, 22 * 60, 7 * 60));
        assert!(in_hours(3 * 60, 22 * 60, 7 * 60));
        assert!(!in_hours(7 * 60, 22 * 60, 7 * 60));
        assert!(!in_hours(12 * 60, 22 * 60, 7 * 60));
        assert!(in_hours(13 * 60, 12 * 60, 14 * 60));
        assert!(!in_hours(14 * 60, 12 * 60, 14 * 60));
        // The same time twice is no hours at all.
        assert!(!in_hours(8 * 60, 8 * 60, 8 * 60));
    }

    #[test]
    fn nothing_happens_with_every_switch_off() {
        let mut moments = Moments::new(Switches::default());
        moments.on(Event::Quiet(false));
        moments.on(player(true));
        assert!(moments.on(clock(23 * 60, Some(review()))).is_empty());
        assert!(moments.on(Event::Call(true)).is_empty());
        assert!(moments.on(Event::Exit).is_empty());
    }

    #[test]
    fn nothing_changes_until_windows_has_said_how_it_is() {
        let mut moments = Moments::new(all_on());
        assert!(moments.on(clock(14 * 60, Some(review()))).is_empty());
        // Then it says: off. The meeting is on, so Focus goes on.
        assert_eq!(quiet(&moments.on(Event::Quiet(false))), [true]);
    }

    #[test]
    fn a_meeting_turns_focus_on_says_so_once_and_turns_it_off_at_its_end() {
        let mut moments = afternoon();
        let actions = moments.on(clock(14 * 60, Some(review())));
        assert_eq!(quiet(&actions), [true]);
        let said = toasts(&actions);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].title, "Focus is on for Design review");
        assert_eq!(said[0].body, "Until 15:00. Notifications wait in the list.");
        let labels: Vec<&str> = said[0].buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["End Focus", "Keep it on"]);
        // Windows confirms. Nothing more to do, and it says until when.
        assert!(moments.on(Event::Quiet(true)).is_empty());
        assert_eq!(moments.until(), Some(Until::Meeting("15:00".to_owned())));
        // KD-262: and in ms, for the Island, which names the time.
        assert_eq!(
            moments.until_ms(START + 60_000, |at| at),
            Some(START + HOUR)
        );
        // The clock moves on inside the meeting: no second toast.
        assert!(moments.on(clock(14 * 60 + 30, Some(review()))).is_empty());
        // The meeting ends: Focus goes off.
        assert_eq!(quiet(&moments.on(clock(15 * 60, None))), [false]);
        assert!(moments.on(Event::Quiet(false)).is_empty());
        assert_eq!(moments.until(), None);
    }

    const MIN: u64 = 60_000;

    /// Berlin in 2027: an hour ahead of UTC, two from 28 March to
    /// 31 October, both at 01:00 UTC.
    fn berlin(at: i64) -> i64 {
        const SUMMER: std::ops::Range<i64> = 1_806_195_600_000..1_824_944_400_000;
        at + if SUMMER.contains(&at) { 2 } else { 1 } * 3_600_000
    }

    #[test]
    fn quiet_hours_end_the_next_time_the_clock_shows_their_end() {
        // 12 January 2027, 23:10 and 20 s in Berlin, quiet until 07:00:
        // 13 January, 06:00 UTC.
        let now = 1_799_791_820_000;
        assert_eq!(hours_end(now, 7 * 60, berlin), 1_799_820_000_000);
        // 03:00, the same night: four hours.
        let night = now + (3 * 60 + 50) * MIN - 20_000;
        assert_eq!(hours_end(night, 7 * 60, berlin), 1_799_820_000_000);
        // An end later the same day: 12:00, until 14:00.
        let noon = 1_799_820_000_000 + 5 * 60 * MIN;
        assert_eq!(hours_end(noon, 14 * 60, berlin), noon + 2 * 60 * MIN);
        // Never "now": in the end's own minute it is a day ahead.
        assert_eq!(
            hours_end(1_799_820_000_000 + 20_000, 7 * 60, berlin),
            1_799_820_000_000 + 1440 * MIN
        );
    }

    #[test]
    fn the_night_the_clocks_go_forward_still_ends_at_seven() {
        // KD-271. 27 March 2027, 23:00 in Berlin (22:00 UTC). The night
        // has seven hours, not eight: 07:00 is 05:00 UTC. Counted in
        // minutes it said "Until 08:00".
        let now = 1_806_184_800_000;
        let end = hours_end(now, 7 * 60, berlin);
        assert_eq!(end, 1_806_210_000_000);
        assert_eq!(end - now, 7 * 60 * MIN);
        let shown = berlin(i64::try_from(end).unwrap_or(0));
        assert_eq!(shown.rem_euclid(1440 * 60_000), 7 * 60 * 60_000);
    }

    #[test]
    fn the_night_the_clocks_go_back_still_ends_at_seven() {
        // KD-271. 30 October 2027, 23:00 in Berlin (21:00 UTC). The night
        // has nine hours: 07:00 is 06:00 UTC. Counted in minutes it said
        // "Until 06:00".
        let now = 1_824_930_000_000;
        let end = hours_end(now, 7 * 60, berlin);
        assert_eq!(end, 1_824_962_400_000);
        assert_eq!(end - now, 9 * 60 * MIN);
        let shown = berlin(i64::try_from(end).unwrap_or(0));
        assert_eq!(shown.rem_euclid(1440 * 60_000), 7 * 60 * 60_000);
    }

    #[test]
    fn an_end_the_clocks_pass_over_is_the_moment_they_do() {
        // Quiet hours until 02:30 on the night the clocks go forward:
        // 02:30 is never shown, the hours end as the clock turns to 03:00
        // (01:00 UTC on 28 March 2027).
        let now = 1_806_184_800_000;
        assert_eq!(hours_end(now, 2 * 60 + 30, berlin), 1_806_195_600_000);
    }

    #[test]
    fn the_island_names_the_end_of_kaleos_own_do_not_disturb_and_none_of_the_users() {
        // KD-262. Quiet hours, on by Kaleo: the time they end.
        let mut moments = Moments::new(all_on());
        moments.on(Event::Quiet(false));
        moments.on(clock(23 * 60, None));
        moments.on(Event::Quiet(true));
        assert_eq!(moments.until(), Some(Until::Hours(7 * 60)));
        // 12 January 2027, 23:00 in Berlin: 13 January, 06:00 UTC.
        assert_eq!(
            moments.until_ms(1_799_791_200_000, berlin),
            Some(1_799_820_000_000)
        );
        // The user's own: no end to name.
        let mut moments = Moments::new(all_on());
        moments.on(clock(12 * 60, None));
        moments.on(Event::Quiet(true));
        assert_eq!(moments.until_ms(1_799_791_200_000, berlin), None);
    }

    #[test]
    fn the_earlier_of_two_ends_is_named() {
        // The widget's "30 min" inside quiet hours ends first.
        assert_eq!(earlier_end(Some(10), Some(50)), Some(10));
        assert_eq!(earlier_end(Some(90), Some(50)), Some(50));
        assert_eq!(earlier_end(None, Some(50)), Some(50));
        assert_eq!(earlier_end(Some(10), None), Some(10));
        assert_eq!(earlier_end(None, None), None);
    }

    #[test]
    fn do_not_disturb_the_user_had_on_is_never_turned_off() {
        let mut moments = Moments::new(all_on());
        moments.on(clock(14 * 60, None));
        moments.on(Event::Quiet(true));
        // A meeting starts and ends: it was on before, it stays on, no toast.
        assert!(moments.on(clock(14 * 60, Some(review()))).is_empty());
        assert!(moments.on(clock(15 * 60, None)).is_empty());
        assert!(moments.on(Event::Exit).is_empty());
        assert_eq!(moments.until(), None);
    }

    #[test]
    fn switched_off_by_hand_it_stays_off_for_that_meeting() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        // The user turns Do Not Disturb off in Windows, mid-meeting.
        assert!(moments.on(Event::Quiet(false)).is_empty());
        // Kaleo doesn't turn it back on for this meeting, or off at its end.
        assert!(moments.on(clock(14 * 60 + 20, Some(review()))).is_empty());
        assert!(moments.on(clock(15 * 60, None)).is_empty());
        // The next meeting gets Focus again.
        let next = Meeting {
            title: "Standup".to_owned(),
            start_ms: START + 2 * HOUR,
            end_ms: START + 3 * HOUR,
            until: "17:00".to_owned(),
        };
        assert_eq!(quiet(&moments.on(clock(16 * 60, Some(next)))), [true]);
    }

    #[test]
    fn switched_by_hand_after_kaleo_it_is_the_users_and_is_not_put_back() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        // Off and on again by hand: on, but theirs now.
        moments.on(Event::Quiet(false));
        moments.on(Event::Quiet(true));
        assert_eq!(moments.until(), None);
        assert!(moments.on(clock(15 * 60, None)).is_empty());
        assert!(moments.on(Event::Exit).is_empty());
    }

    #[test]
    fn end_focus_turns_it_off_and_keep_it_on_makes_it_the_users() {
        let mut ended = afternoon();
        ended.on(clock(14 * 60, Some(review())));
        ended.on(Event::Quiet(true));
        assert_eq!(quiet(&ended.on(Event::EndFocus)), [false]);
        assert!(ended.on(Event::Quiet(false)).is_empty());
        // Not turned on again for the same meeting.
        assert!(ended.on(clock(14 * 60 + 10, Some(review()))).is_empty());

        let mut kept = afternoon();
        kept.on(clock(14 * 60, Some(review())));
        kept.on(Event::Quiet(true));
        // KD-108: it is written down as the user's own at that moment,
        // or Quit would put back what Kaleo turned on.
        assert_eq!(kept.on(Event::KeepFocus), [Action::KeepQuiet]);
        // Windows answers to that (nothing changed): nothing more.
        assert!(kept.on(Event::Quiet(true)).is_empty());
        // The meeting ends and it stays on: the user asked for that.
        assert!(kept.on(clock(15 * 60, None)).is_empty());
        assert!(kept.on(Event::Exit).is_empty());
    }

    #[test]
    fn keep_it_on_writes_nothing_down_for_what_the_user_had_on_themselves() {
        let mut moments = Moments::new(all_on());
        moments.on(clock(13 * 60, None));
        // Their own Do Not Disturb, on before the meeting.
        moments.on(Event::Quiet(true));
        assert!(moments.on(clock(14 * 60, Some(review()))).is_empty());
        assert!(moments.on(Event::KeepFocus).is_empty());
    }

    #[test]
    fn quitting_mid_meeting_puts_do_not_disturb_back() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        assert_eq!(quiet(&moments.on(Event::Exit)), [false]);
        // Once: a second Exit asks for nothing.
        assert!(moments.on(Event::Exit).is_empty());
    }

    #[test]
    fn quitting_before_windows_confirmed_still_puts_it_back() {
        let mut moments = afternoon();
        assert_eq!(quiet(&moments.on(clock(14 * 60, Some(review())))), [true]);
        assert_eq!(quiet(&moments.on(Event::Exit)), [false]);
    }

    #[test]
    fn a_moment_that_ends_before_windows_answered_to_its_beginning_still_ends() {
        // KD-106. Quiet hours begin: Kaleo asks for Do Not Disturb.
        let mut moments = afternoon();
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
        // The user sets the hours to end now, before Windows answered.
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
        // Windows answers to the beginning: on. That is Kaleo's own ask
        // landing while the off is still on its way: not the user's
        // hand, and not the end of the matter.
        assert!(moments.on(Event::QuietOnTheWay(true)).is_empty());
        assert_eq!(moments.until(), None);
        // The off lands; nothing more is asked.
        assert!(moments.on(Event::Quiet(false)).is_empty());
        // And the next night is not taken for one the user left.
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
    }

    /// KD-200: a moment's switch made while Windows was out of reach.
    #[test]
    fn reaching_windows_is_not_the_user_s_hand() {
        let night = || {
            let mut moments = afternoon();
            assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
            assert!(moments.on(Event::Quiet(true)).is_empty());
            moments
        };
        // Off in Windows: sent, confirmed, and off again in the morning.
        let mut moments = night();
        assert!(moments.on(Event::QuietReached(false)).is_empty());
        assert!(moments.holds());
        assert!(moments.on(Event::Quiet(true)).is_empty());
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
        // Refused: tried again later, not left for the night.
        let mut moments = night();
        moments.on(Event::QuietReached(false));
        assert!(moments.on(Event::Quiet(false)).is_empty());
        assert!(moments.missed());
        assert_eq!(quiet(&moments.on(clock(22 * 60 + 1, None))), [true]);
        // On in Windows already: the user's, so the morning leaves it.
        let mut moments = night();
        moments.on(Event::QuietReached(true));
        assert!(moments.on(clock(7 * 60, None)).is_empty());
        // Nothing asked, and on in Windows: not taken for a switch by hand
        // that turns the coming night down.
        let mut moments = afternoon();
        moments.on(Event::QuietReached(true));
        assert!(moments.on(Event::Quiet(true)).is_empty());
        assert!(moments.on(Event::Quiet(false)).is_empty());
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
    }

    /// Windows' Do Not Disturb as the app reaches it (its `tray.rs` and
    /// `quiet.rs`). An ask goes into a queue to the tray's thread, which
    /// hands it on: one call at a time is with Windows, and a switch asked
    /// for while one waits is kept as the last one wanted and sent after
    /// the answer. What Windows then has is news for the moments only
    /// when nothing more is waiting, and that news goes into a queue too.
    /// Each piece of news says how many asks the tray's thread had handed
    /// on when it was made.
    #[derive(Default)]
    struct Windows {
        on: bool,
        /// Asks made, and those the tray's thread has handed on.
        made: u64,
        handed: u64,
        to_tray: std::collections::VecDeque<bool>,
        waiting: Option<bool>,
        wanted: Option<bool>,
        news: std::collections::VecDeque<(bool, u64)>,
        /// Windows turns down every switch from here on (it is busy, or
        /// its service is away).
        refuses: bool,
    }

    impl Windows {
        fn ask(&mut self, actions: &[Action]) {
            for on in quiet(actions) {
                self.made += 1;
                self.to_tray.push_back(on);
            }
        }

        /// The tray's thread takes the next ask.
        fn hand_on(&mut self) {
            let Some(on) = self.to_tray.pop_front() else {
                return;
            };
            self.handed += 1;
            if self.waiting.is_none() {
                self.waiting = Some(on);
            } else {
                self.wanted = Some(on);
            }
        }

        /// The call that waits is answered. News only when no other
        /// switch is sent at once.
        fn answer(&mut self) {
            let Some(on) = self.waiting.take() else {
                return;
            };
            if !self.refuses {
                self.on = on;
            }
            self.waiting = self.wanted.take();
            if self.waiting.is_none() {
                self.news.push_back((self.on, self.handed));
            }
        }

        /// The moments read the next piece of news, as the app passes it
        /// on: with an ask of Kaleo's still on its way when it is read, it
        /// is only what Windows had on the way.
        fn read(&mut self, moments: &mut Moments) {
            let Some((on, handed)) = self.news.pop_front() else {
                return;
            };
            let actions = moments.on(Event::news(on, handed, self.made));
            self.ask(&actions);
        }

        fn idle(&self) -> bool {
            self.to_tray.is_empty() && self.waiting.is_none() && self.news.is_empty()
        }
    }

    /// A run of quiet hours beginning and ending, asks reaching Windows,
    /// Windows answering and the moments reading its news, in an order
    /// drawn from `seed`. Nobody switches by hand. Returns whether Do Not
    /// Disturb is off, and Kaleo knows it, once the hours are over and
    /// everything has been answered and read.
    fn ends_off(seed: u64) -> bool {
        let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let mut draw = |upto: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % upto
        };
        let mut windows = Windows::default();
        // An afternoon with Do Not Disturb off: nothing is asked yet.
        let mut moments = afternoon();
        for _ in 0..(4 + draw(14)) {
            match draw(5) {
                0 => {
                    let actions = moments.on(clock(22 * 60, None));
                    windows.ask(&actions);
                }
                1 => {
                    let actions = moments.on(clock(7 * 60, None));
                    windows.ask(&actions);
                }
                2 => windows.hand_on(),
                3 => windows.answer(),
                _ => windows.read(&mut moments),
            }
        }
        // The hours are over; everything is handed on, answered and read.
        let actions = moments.on(clock(7 * 60, None));
        windows.ask(&actions);
        for _ in 0..64 {
            windows.hand_on();
            windows.answer();
            windows.read(&mut moments);
        }
        !windows.on && windows.idle() && moments.until().is_none() && !moments.missed()
    }

    #[test]
    fn do_not_disturb_never_stays_on_after_a_moment_however_late_windows_answers_are_read() {
        // KD-106: the tester's race left it on in 52 of 13,038 runs, and
        // with three changes before Windows' first answer was read in up
        // to 40 of 60,000.
        let left_on: Vec<u64> = (0..60_000).filter(|seed| !ends_off(*seed)).collect();
        assert!(
            left_on.is_empty(),
            "left on in {} of 60000 runs, first seeds {:?}",
            left_on.len(),
            &left_on[..left_on.len().min(5)]
        );
    }

    #[test]
    fn an_off_by_hand_right_after_kaleos_on_landed_is_the_users_and_is_not_asked_again() {
        // Night: Kaleo asks for on. It lands, and the user switches it off
        // at once. The app says both, in that order.
        let mut moments = afternoon();
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
        assert!(moments.on(Event::Quiet(true)).is_empty());
        assert!(moments.on(Event::Quiet(false)).is_empty());
        // It is the user's: not put down as a switch that did not land,
        // not asked again later that night, and kept as turned down.
        assert!(!moments.missed());
        assert!(moments.on(clock(23 * 60, None)).is_empty());
        assert_eq!(moments.until(), None);
        assert!(moments.turned_down(at(0, 23 * 60), 23 * 60).night.is_some());
        // The next night Kaleo acts again.
        assert!(moments.on(clock(7 * 60, None)).is_empty());
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
    }

    #[test]
    fn an_off_with_no_word_of_kaleos_on_having_landed_reads_as_a_switch_that_did_not_land() {
        // The same, but the app only says the off: by the state alone
        // that is Windows not having switched. It is tried again, which
        // is why the app says the on first when it knows it landed.
        let mut moments = afternoon();
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
        assert!(moments.on(Event::Quiet(false)).is_empty());
        assert!(moments.missed());
        assert_eq!(quiet(&moments.on(clock(22 * 60 + 1, None))), [true]);
    }

    #[test]
    fn news_from_before_kaleos_last_ask_is_on_the_way_and_not_the_answer() {
        // Two asks made, one handed on when the tray spoke.
        assert_eq!(Event::news(true, 1, 2), Event::QuietOnTheWay(true));
        assert_eq!(Event::news(false, 0, 3), Event::QuietOnTheWay(false));
        // Every ask handed on: the answer. At start nothing was asked.
        assert_eq!(Event::news(true, 2, 2), Event::Quiet(true));
        assert_eq!(Event::news(false, 0, 0), Event::Quiet(false));
    }

    #[test]
    fn three_changes_before_windows_first_answer_is_read_end_as_kaleo_last_asked() {
        // The run that was left on. Night: on is asked, handed on and
        // answered, but the answer waits to be read.
        let mut windows = Windows::default();
        let mut moments = afternoon();
        let night = moments.on(clock(22 * 60, None));
        windows.ask(&night);
        windows.hand_on();
        windows.answer();
        // Morning, then night again, before that answer is read: off is
        // asked, lands and is news too; on is asked again.
        let morning = moments.on(clock(7 * 60, None));
        windows.ask(&morning);
        windows.hand_on();
        windows.answer();
        let night = moments.on(clock(22 * 60, None));
        windows.ask(&night);
        // The two answers are read late: "on", then "off". Neither is the
        // user's hand, and neither says the last ask has landed.
        windows.read(&mut moments);
        windows.read(&mut moments);
        assert_eq!(moments.until(), Some(Until::Hours(7 * 60)));
        // The last on lands and is read: Kaleo's own, still.
        windows.hand_on();
        windows.answer();
        windows.read(&mut moments);
        assert!(windows.on);
        // So the morning turns it off.
        let morning = moments.on(clock(7 * 60, None));
        assert_eq!(quiet(&morning), [false]);
    }

    #[test]
    fn a_switch_windows_turned_down_after_others_landed_is_tried_again_not_taken_for_the_users() {
        // On is asked and lands; its answer is read late, after off was
        // asked. Windows turns the off down and stays on.
        let mut windows = Windows::default();
        let mut moments = afternoon();
        let night = moments.on(clock(22 * 60, None));
        windows.ask(&night);
        windows.hand_on();
        windows.answer();
        let morning = moments.on(clock(7 * 60, None));
        windows.ask(&morning);
        windows.read(&mut moments);
        windows.refuses = true;
        windows.hand_on();
        windows.answer();
        windows.read(&mut moments);
        // Still on, and Kaleo knows its off did not land: it is not put
        // down as the user's wish, and it is tried again.
        assert!(windows.on);
        assert!(moments.missed());
        windows.refuses = false;
        // The app looks again a little later, with the clock.
        let again = moments.on(clock(7 * 60, None));
        assert_eq!(quiet(&again), [false]);
    }

    #[test]
    fn quiet_hours_turn_it_on_at_night_and_off_in_the_morning_without_a_toast() {
        let mut moments = afternoon();
        let night = moments.on(clock(22 * 60, None));
        assert_eq!(quiet(&night), [true]);
        assert!(toasts(&night).is_empty());
        moments.on(Event::Quiet(true));
        assert_eq!(moments.until(), Some(Until::Hours(7 * 60)));
        assert!(moments.on(clock(3 * 60, None)).is_empty());
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
    }

    #[test]
    fn turned_off_by_hand_at_night_it_stays_off_until_the_next_night() {
        let mut moments = afternoon();
        moments.on(clock(22 * 60, None));
        moments.on(Event::Quiet(true));
        moments.on(Event::Quiet(false));
        assert!(moments.on(clock(23 * 60, None)).is_empty());
        assert!(moments.on(clock(7 * 60, None)).is_empty());
        // The next night it goes on again.
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
    }

    /// Ms since 1970 at a local minute of day `day` days on, for a PC
    /// whose clock is on UTC.
    fn at(day: u64, minute: u16) -> u64 {
        (20_000 + day) * 86_400_000 + u64::from(minute) * 60_000
    }

    /// The app starts: the file's `turnedDown`, then the clock, then Windows'
    /// Do Not Disturb as it is.
    fn started(
        turned_down: TurnedDown,
        now_ms: u64,
        minute: u16,
        meeting: Option<Meeting>,
        quiet_on: bool,
    ) -> (Moments, Vec<bool>) {
        let mut moments = Moments::restored(all_on(), turned_down, now_ms, minute);
        let mut asked = quiet(&moments.on(clock(minute, meeting)));
        asked.extend(quiet(&moments.on(Event::Quiet(quiet_on))));
        (moments, asked)
    }

    #[test]
    fn switched_off_by_hand_at_night_it_stays_off_after_a_restart_that_night() {
        // KD-110. 23:00: Kaleo's quiet hours are on, the user turns Do
        // Not Disturb off by hand.
        let mut moments = afternoon();
        moments.on(clock(22 * 60, None));
        moments.on(Event::Quiet(true));
        assert!(moments.on(Event::Quiet(false)).is_empty());
        let turned_down = moments.turned_down(at(0, 23 * 60), 23 * 60);
        assert_eq!(turned_down.night, Some(at(0, 22 * 60)));
        // Kaleo is restarted at 01:00 that night: it stays off.
        let (restarted, asked) = started(turned_down, at(1, 60), 60, None, false);
        assert!(asked.is_empty(), "turned on again: {asked:?}");
        // And it is still kept as left, with the same night's start.
        assert_eq!(restarted.turned_down(at(1, 60), 60), turned_down);
    }

    #[test]
    fn the_next_night_the_reason_has_begun_again_and_it_is_on() {
        let turned_down = TurnedDown {
            meeting: None,
            night: Some(at(0, 22 * 60)),
        };
        // The morning after: the hours are over, nothing is asked.
        let (morning, asked) = started(turned_down, at(1, 8 * 60), 8 * 60, None, false);
        assert!(asked.is_empty());
        assert_eq!(
            morning.turned_down(at(1, 8 * 60), 8 * 60),
            TurnedDown::default()
        );
        // Restarted the next night: quiet hours begin as on any night.
        let (_, asked) = started(turned_down, at(1, 23 * 60), 23 * 60, None, false);
        assert_eq!(asked, [true]);
    }

    #[test]
    fn a_night_is_the_same_one_across_a_summer_time_change() {
        // The clock went forward an hour at 02:00: by the new clock the
        // night began at 23:00 the day before, not 22:00.
        let turned_down = TurnedDown {
            meeting: None,
            night: Some(at(0, 22 * 60)),
        };
        let (_, asked) = started(turned_down, at(1, 3 * 60) - 3_600_000, 3 * 60, None, false);
        assert!(asked.is_empty());
        assert!(same_night(at(0, 22 * 60), at(0, 23 * 60)));
        assert!(!same_night(at(0, 22 * 60), at(1, 22 * 60)));
    }

    #[test]
    fn a_meeting_the_user_left_stays_left_after_a_restart_and_the_next_one_does_not() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        moments.on(Event::EndFocus);
        moments.on(Event::Quiet(false));
        let turned_down = moments.turned_down(at(0, 14 * 60 + 5), 14 * 60 + 5);
        assert_eq!(turned_down.meeting, Some(review().start_ms));
        // Restarted while the same meeting is on: Focus stays off.
        let (_, asked) = started(
            turned_down,
            at(0, 14 * 60 + 10),
            14 * 60 + 10,
            Some(review()),
            false,
        );
        assert!(asked.is_empty(), "turned on again: {asked:?}");
        // Restarted into another meeting: Focus is on for that one.
        let later = Meeting {
            start_ms: review().start_ms + 2 * HOUR,
            end_ms: review().end_ms + 2 * HOUR,
            ..review()
        };
        let (other, asked) = started(turned_down, at(0, 16 * 60), 16 * 60, Some(later), false);
        assert_eq!(asked, [true]);
        // And the meeting that is over is no longer kept.
        assert_eq!(other.turned_down(at(0, 16 * 60), 16 * 60).meeting, None);
    }

    #[test]
    fn the_file_keeps_the_switches_where_they_were_and_what_was_left_beside_them() {
        // A file from before `turnedDown` was kept reads whole.
        let old = Kept::parse("{\"quietHours\":true,\"quietFrom\":1380}");
        assert_eq!(
            old,
            Some(Kept {
                switches: Switches {
                    quiet_hours: true,
                    quiet_from: 1380,
                    ..Switches::default()
                },
                turned_down: TurnedDown::default(),
            })
        );
        let kept = Kept {
            switches: all_on(),
            turned_down: TurnedDown {
                meeting: Some(START),
                night: Some(at(0, 22 * 60)),
            },
        };
        let text = kept.to_json();
        // The switches are still at the top of the file.
        assert!(text.contains("\"meetingFocus\":true") && text.contains("\"turnedDown\":{"));
        assert_eq!(Kept::parse(&text), Some(kept));
        for damaged in ["", "[]", "null", "7", "{\"meetingFocus\": tr"] {
            assert_eq!(Kept::parse(damaged), None, "{damaged}");
            assert_eq!(Kept::parse_each(damaged), None, "{damaged}");
        }
    }

    #[test]
    fn one_value_that_is_not_understood_costs_only_itself() {
        // KD-130. The user has Focus for meetings off, Pause on a call on
        // and quiet hours from 23:00; one value in the file is a word.
        let text = r#"{"meetingFocus":false,"pauseOnCall":true,"quietHours":"maybe","quietFrom":1380,"quietTo":360}"#;
        let (kept, whole) = Kept::parse_each(text).unwrap_or_default();
        assert!(!whole);
        assert_eq!(
            kept.switches,
            Switches {
                meeting_focus: false,
                pause_on_call: true,
                // Its default: off.
                quiet_hours: false,
                quiet_from: 23 * 60,
                quiet_to: 6 * 60,
            }
        );
        // A time that is no time of day is its default; the switches stay.
        let text = r#"{"pauseOnCall":true,"quietHours":true,"quietFrom":5000,"quietTo":"seven"}"#;
        let (kept, whole) = Kept::parse_each(text).unwrap_or_default();
        assert!(!whole);
        assert!(kept.switches.pause_on_call && kept.switches.quiet_hours);
        assert_eq!(
            (kept.switches.quiet_from, kept.switches.quiet_to),
            (22 * 60, 7 * 60)
        );
        // What was turned down is read by itself too.
        let text = r#"{"quietHours":true,"turnedDown":7}"#;
        let (kept, whole) = Kept::parse_each(text).unwrap_or_default();
        assert!(!whole && kept.switches.quiet_hours);
        assert_eq!(kept.turned_down, TurnedDown::default());
        let text = r#"{"quietHours":true,"turnedDown":{"meeting":"soon","night":1700000000000}}"#;
        let (kept, whole) = Kept::parse_each(text).unwrap_or_default();
        assert!(!whole && kept.switches.quiet_hours);
        assert_eq!(
            kept.turned_down,
            TurnedDown {
                meeting: None,
                night: Some(1_700_000_000_000),
            }
        );
        // The same through the switches alone.
        assert_eq!(
            Switches::parse(r#"{"meetingFocus":1,"pauseOnCall":true}"#),
            Some(Switches {
                pause_on_call: true,
                ..Switches::default()
            })
        );
    }

    #[test]
    fn a_name_from_a_newer_build_is_not_understood_and_everything_else_is_read() {
        let text = r#"{"meetingFocus":true,"focusOnLaunch":true,"turnedDown":{"night":null}}"#;
        let (kept, whole) = Kept::parse_each(text).unwrap_or_default();
        assert!(!whole);
        assert!(kept.switches.meeting_focus);
        // A file this build wrote itself is understood in full.
        let own = Kept {
            switches: all_on(),
            turned_down: TurnedDown {
                meeting: Some(START),
                night: None,
            },
        };
        assert_eq!(Kept::parse_each(&own.to_json()), Some((own, true)));
        assert_eq!(Kept::parse_each("{}"), Some((Kept::default(), true)));
    }

    #[test]
    fn a_meeting_inside_quiet_hours_changes_nothing_and_says_nothing() {
        let mut moments = afternoon();
        moments.on(clock(22 * 60, None));
        moments.on(Event::Quiet(true));
        assert!(moments.on(clock(22 * 60 + 30, Some(review()))).is_empty());
        // The meeting ends: still night, still on.
        assert!(moments.on(clock(23 * 60 + 30, None)).is_empty());
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
    }

    /// Quiet hours turned it on, Night came on since, and at 7:00 the hours
    /// end: Night keeps it.
    #[test]
    fn a_scene_that_wants_quiet_keeps_it_when_the_moment_ends() {
        let mut moments = afternoon();
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
        moments.on(Event::Quiet(true));
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
        assert!(moments.on(Event::KeptByScene).is_empty());
        assert!(!moments.missed(), "nothing to try again");
        assert!(moments.on(clock(7 * 60 + 1, None)).is_empty());
        // Left later on, the Scene switches it off: not the user's doing
        // for the hours to come.
        moments.on(Event::Quiet(false));
        assert_eq!(quiet(&moments.on(clock(22 * 60, None))), [true]);
    }

    /// Night turned it on, and is left inside quiet hours: they keep it.
    #[test]
    fn a_moment_keeps_quiet_when_the_scene_is_left() {
        let mut moments = afternoon();
        moments.on(Event::Quiet(true));
        assert!(!moments.holds());
        assert!(moments.on(clock(22 * 60, None)).is_empty(), "on already");
        assert!(moments.holds());
        assert!(moments.on(Event::LeftByScene).is_empty());
        assert_eq!(moments.until(), Some(Until::Hours(7 * 60)));
        assert_eq!(quiet(&moments.on(clock(7 * 60, None))), [false]);
        moments.on(Event::Quiet(false));
        // Not one the user has switched by hand.
        moments.on(clock(22 * 60, None));
        moments.on(Event::Quiet(true));
        moments.on(Event::Quiet(false));
        assert!(!moments.holds());
    }

    #[test]
    fn quiet_hours_starting_mid_meeting_keep_it_on_past_the_meeting() {
        let mut moments = afternoon();
        moments.on(clock(21 * 60 + 30, Some(review())));
        moments.on(Event::Quiet(true));
        // 22:00, the meeting still on, then it ends: the night holds it.
        assert!(moments.on(clock(22 * 60, Some(review()))).is_empty());
        assert!(moments.on(clock(22 * 60 + 30, None)).is_empty());
        assert_eq!(moments.until(), Some(Until::Hours(7 * 60)));
    }

    #[test]
    fn turning_a_switch_off_ends_its_moment() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        let off = Switches {
            meeting_focus: false,
            ..all_on()
        };
        assert_eq!(quiet(&moments.on(Event::Switches(off))), [false]);
    }

    #[test]
    fn changing_the_hours_to_include_now_starts_them() {
        let mut moments = afternoon();
        let earlier = Switches {
            quiet_from: 13 * 60,
            quiet_to: 15 * 60,
            ..all_on()
        };
        assert_eq!(quiet(&moments.on(Event::Switches(earlier))), [true]);
    }

    fn music(actions: &[Action]) -> Vec<&Action> {
        actions
            .iter()
            .filter(|action| matches!(action, Action::PauseMusic(_) | Action::PlayMusic(_)))
            .collect()
    }

    const PLAYER: &str = "Spotify.exe";
    const BROWSER: &str = "MSEdge";

    /// The music player says it plays, or doesn't.
    fn player(playing: bool) -> Event {
        said(PLAYER, playing)
    }

    fn said(source: &str, playing: bool) -> Event {
        Event::Music(Heard {
            source: source.to_owned(),
            playing,
        })
    }

    fn pause() -> Action {
        Action::PauseMusic(PLAYER.to_owned())
    }

    fn play() -> Action {
        Action::PlayMusic(PLAYER.to_owned())
    }

    #[test]
    fn a_call_pauses_the_music_and_its_end_plays_it_again() {
        let mut moments = afternoon();
        moments.on(player(true));
        assert_eq!(music(&moments.on(Event::Call(true))), [&pause()]);
        moments.on(player(false));
        // A second "call on" (the camera after the mic) changes nothing.
        assert!(moments.on(Event::Call(true)).is_empty());
        assert_eq!(music(&moments.on(Event::Call(false))), [&play()]);
    }

    #[test]
    fn music_that_was_not_playing_is_not_started_after_a_call() {
        let mut moments = afternoon();
        moments.on(player(false));
        assert!(moments.on(Event::Call(true)).is_empty());
        assert!(moments.on(Event::Call(false)).is_empty());
    }

    #[test]
    fn played_again_by_hand_during_the_call_it_is_left_alone() {
        let mut moments = afternoon();
        moments.on(player(true));
        moments.on(Event::Call(true));
        moments.on(player(false));
        // The user presses play mid-call, then pauses it themselves.
        moments.on(player(true));
        moments.on(player(false));
        assert!(moments.on(Event::Call(false)).is_empty());
    }

    #[test]
    fn the_pause_goes_to_the_player_that_was_playing() {
        // KD-223: it went to whatever player Windows named at that moment.
        let mut moments = afternoon();
        moments.on(said(BROWSER, false));
        moments.on(player(true));
        assert_eq!(music(&moments.on(Event::Call(true))), [&pause()]);
        // By the end of the call Windows names the browser as current.
        moments.on(player(false));
        moments.on(said(BROWSER, false));
        assert_eq!(music(&moments.on(Event::Call(false))), [&play()]);
    }

    #[test]
    fn music_that_stopped_by_itself_as_the_call_began_gets_nothing() {
        // KD-223, case 1. Heard in time: no pause at all.
        let mut moments = afternoon();
        moments.on(player(true));
        moments.on(player(false));
        assert!(moments.on(Event::Call(true)).is_empty());
        assert!(moments.on(Event::Call(false)).is_empty());
        // Heard too late: the pause is not sent to a player that no longer
        // plays, and what was not paused is not played after the call.
        let mut moments = afternoon();
        moments.on(player(true));
        assert_eq!(music(&moments.on(Event::Call(true))), [&pause()]);
        assert!(!sends(Press::Pause, Stands::Paused));
        assert!(!sends(Press::Pause, Stands::Other));
        assert!(moments.on(Event::PauseNotSent).is_empty());
        moments.on(player(false));
        assert!(moments.on(Event::Call(false)).is_empty());
    }

    #[test]
    fn a_video_that_plays_and_stops_during_the_call_is_not_the_user_playing_the_music() {
        // KD-223, case 2: the music stayed off after the call.
        let mut moments = afternoon();
        moments.on(player(true));
        assert_eq!(music(&moments.on(Event::Call(true))), [&pause()]);
        moments.on(player(false));
        moments.on(said(BROWSER, true));
        moments.on(said(BROWSER, false));
        assert_eq!(music(&moments.on(Event::Call(false))), [&play()]);
    }

    #[test]
    fn music_is_not_played_over_something_else_that_plays_when_the_call_ends() {
        let mut moments = afternoon();
        moments.on(player(true));
        moments.on(Event::Call(true));
        moments.on(player(false));
        moments.on(said(BROWSER, true));
        assert!(moments.on(Event::Call(false)).is_empty());
    }

    #[test]
    fn a_pause_whose_answer_came_too_late_is_still_ours() {
        // Round 2B: a player that takes longer than the wait to pause.
        assert!(Pressed::Sent.pause_is_ours());
        assert!(Pressed::NoAnswer.pause_is_ours());
        assert!(!Pressed::NotSent.pause_is_ours());
        // So the rule is not told "not sent", and the play goes to that
        // player after the call.
        let mut moments = afternoon();
        moments.on(player(true));
        assert_eq!(music(&moments.on(Event::Call(true))), [&pause()]);
        // The player pauses a moment after the wait ran out.
        moments.on(player(false));
        assert_eq!(music(&moments.on(Event::Call(false))), [&play()]);
        // And a play only goes out to a player that is paused by then.
        assert!(!sends(Press::Play, Stands::Playing));
    }

    #[test]
    fn a_press_only_goes_to_a_player_it_would_change() {
        assert!(sends(Press::Pause, Stands::Playing));
        assert!(sends(Press::Play, Stands::Paused));
        // Played again by hand, or closed, while the call ran.
        assert!(!sends(Press::Play, Stands::Playing));
        assert!(!sends(Press::Play, Stands::Other));
    }

    #[test]
    fn quitting_mid_call_does_not_play_music_into_the_call() {
        let mut moments = afternoon();
        moments.on(player(true));
        moments.on(Event::Call(true));
        moments.on(player(false));
        assert!(moments.on(Event::Exit).is_empty());
    }

    #[test]
    fn the_switches_are_all_off_until_the_user_turns_one_on() {
        let switches = Switches::default();
        assert!(!switches.meeting_focus && !switches.pause_on_call && !switches.quiet_hours);
        assert_eq!((switches.quiet_from, switches.quiet_to), (1320, 420));
        // A saved file from before the hours could be set still reads.
        let read: Switches = serde_json::from_str(r#"{"quietHours":true}"#).unwrap_or_default();
        assert!(read.quiet_hours);
        assert_eq!(read.quiet_to, 420);
    }

    fn booked(title: &str, start_ms: u64, end_ms: u64) -> Booked {
        Booked {
            title: title.to_owned(),
            start_ms,
            end_ms,
        }
    }

    #[test]
    fn the_event_on_now_is_the_one_that_started_first() {
        let day = [
            booked("Review", 1_000, 5_000),
            booked("Standup", 3_000, 9_000),
        ];
        assert_eq!(current(&day, 999), None);
        assert_eq!(
            current(&day, 1_000).map(|e| e.title.as_str()),
            Some("Review")
        );
        assert_eq!(
            current(&day, 4_000).map(|e| e.title.as_str()),
            Some("Review")
        );
        // An end is not part of the event.
        assert_eq!(
            current(&day, 5_000).map(|e| e.title.as_str()),
            Some("Standup")
        );
        assert_eq!(current(&day, 9_000), None);
    }

    #[test]
    fn nothing_is_waited_for_with_the_switches_off() {
        let switches = Switches {
            meeting_focus: false,
            quiet_hours: false,
            ..Switches::default()
        };
        let day = [booked("Review", 10_000, 20_000)];
        assert_eq!(next_change(&switches, &day, 0, 600), None);
    }

    #[test]
    fn the_next_wait_is_the_nearest_start_or_end() {
        let switches = Switches {
            meeting_focus: true,
            quiet_hours: false,
            ..Switches::default()
        };
        let day = [
            booked("Review", 10_000, 20_000),
            booked("Standup", 15_000, 30_000),
        ];
        assert_eq!(next_change(&switches, &day, 0, 600), Some(10_000));
        assert_eq!(next_change(&switches, &day, 10_000, 600), Some(5_000));
        assert_eq!(next_change(&switches, &day, 25_000, 600), Some(5_000));
        assert_eq!(next_change(&switches, &day, 30_000, 600), None);
    }

    #[test]
    fn quiet_hours_wait_to_the_minute_they_turn() {
        let switches = Switches {
            meeting_focus: false,
            quiet_hours: true,
            quiet_from: 22 * 60,
            quiet_to: 7 * 60,
            ..Switches::default()
        };
        // 21:59 and 20 seconds: 40 seconds to go.
        assert_eq!(
            next_change(&switches, &[], 20_000, 21 * 60 + 59),
            Some(40_000)
        );
        // 22:00 sharp: the end, nine hours on, is next.
        assert_eq!(
            next_change(&switches, &[], 0, 22 * 60),
            Some(9 * 60 * 60_000)
        );
        // 07:00 sharp: the start, fifteen hours on.
        assert_eq!(
            next_change(&switches, &[], 0, 7 * 60),
            Some(15 * 60 * 60_000)
        );
    }

    #[test]
    fn the_clocks_lead_is_read_off_the_local_minute() {
        // 12:00 UTC.
        let noon = 12 * 60 * 60_000;
        assert_eq!(offset_minutes(12 * 60, noon), 0);
        assert_eq!(offset_minutes(15 * 60, noon), 180);
        assert_eq!(offset_minutes(17 * 60 + 30, noon), 330);
        assert_eq!(offset_minutes(4 * 60, noon), -480);
        // +13:00 and -11:00 show the same minute; either gives the same
        // time of day.
        assert_eq!(offset_minutes(60, noon), -660);
        assert_eq!(local_minute(noon, -660), local_minute(noon, 780));
        // Read a minute apart across the turn of a minute.
        assert_eq!(offset_minutes(15 * 60 + 1, noon), 180);
        assert_eq!(offset_minutes(14 * 60 + 59, noon), 180);
    }

    #[test]
    fn a_time_is_shown_on_the_users_clock() {
        let three = 15 * 60 * 60_000;
        assert_eq!(local_minute(three, 0), 15 * 60);
        assert_eq!(local_minute(three, 180), 18 * 60);
        assert_eq!(local_minute(three, -16 * 60), 23 * 60);
        assert_eq!(local_minute(three, 10 * 60), 60);
        assert_eq!(clock_text(15 * 60, false), "15:00");
        assert_eq!(clock_text(7 * 60 + 5, false), "07:05");
        assert_eq!(clock_text(15 * 60, true), "3:00 PM");
        assert_eq!(clock_text(5, true), "12:05 AM");
        assert_eq!(clock_text(12 * 60, true), "12:00 PM");
    }

    #[test]
    fn a_switch_windows_did_not_take_is_tried_again_later_not_at_once() {
        let mut moments = afternoon();
        let actions = moments.on(clock(14 * 60, Some(review())));
        assert!(actions.contains(&Action::SetQuiet(true)));
        // Windows settled on off: the switch did not land.
        assert!(moments.on(Event::Quiet(false)).is_empty());
        assert!(moments.missed());
        assert_eq!(moments.until(), None);
        // The next look at the time tries again, without a second toast.
        assert_eq!(
            moments.on(clock(14 * 60 + 1, Some(review()))),
            [Action::SetQuiet(true)]
        );
        assert!(!moments.missed());
        moments.on(Event::Quiet(true));
        assert!(moments.until().is_some());
    }

    #[test]
    fn a_turn_off_windows_did_not_take_is_still_kaleos_to_finish() {
        let mut moments = afternoon();
        moments.on(clock(14 * 60, Some(review())));
        moments.on(Event::Quiet(true));
        assert_eq!(moments.on(clock(15 * 60, None)), [Action::SetQuiet(false)]);
        // Still on: the turn off did not land.
        assert!(moments.on(Event::Quiet(true)).is_empty());
        assert!(moments.missed());
        assert_eq!(
            moments.on(clock(15 * 60 + 1, None)),
            [Action::SetQuiet(false)]
        );
        moments.on(Event::Quiet(false));
        assert!(!moments.missed());
        assert!(moments.on(clock(15 * 60 + 2, None)).is_empty());
    }
}
