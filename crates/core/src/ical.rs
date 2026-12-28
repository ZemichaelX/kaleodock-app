//! Reads a read-only calendar feed (the `.ics` link Google Calendar,
//! Outlook and iCloud give out) and lists the events in a time window, for
//! the "Next event" widget.
//!
//! This is the part of RFC 5545 those feeds use: folded lines, VEVENT with
//! RRULE, EXDATE, RDATE and RECURRENCE-ID overrides, and VTIMEZONE, so
//! Outlook's Windows zone names work without a lookup table. Pure Rust, so
//! it is tested on any OS. One pass over the text, and folded lines are the
//! only ones copied.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::outside;

/// The most people kept of one event.
const MAX_GUESTS: usize = 20;
/// Steps one recurring event may take, so a hostile feed can't hang us.
const MAX_STEPS: i64 = 100_000;
/// Recurrences stop at the end of this year.
const MAX_YEAR: i64 = 9999;
const DAY_SECS: i64 = 86_400;
const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

/// A wall-clock time with no zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Civil {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Civil {
    /// It as [`crate::wall`] has a local time.
    #[must_use]
    pub fn wall(self) -> i64 {
        civil_secs(self) * 1000
    }
}

/// Turns a wall-clock time in a named zone into UTC. `tzid` is None for floating times and all-day dates, which mean the PC's own zone.
pub trait Zones {
    /// ms since 1970 UTC, or None when the zone is unknown.
    fn to_utc_ms(&self, tzid: Option<&str>, local: Civil) -> Option<i64>;
}

/// What an event without a title goes by, wherever it is shown.
pub const NO_TITLE: &str = "No title";

/// One occurrence of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub uid: String,
    /// SUMMARY, unescaped; [`NO_TITLE`] if it has none.
    pub title: String,
    /// ms since 1970 UTC.
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub location: Option<String>,
    pub description: Option<String>,
    /// The call's address, where the calendar has a field for it.
    pub conference: Option<String>,
    /// Who was asked, but for the calendar's owner and the rooms.
    pub guests: Vec<Guest>,
}

/// Someone who was asked to an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    /// Their name, or the start of their address.
    pub name: String,
    pub reply: Reply,
}

/// ATTENDEE's PARTSTAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Yes,
    Maybe,
    No,
    /// Not yet.
    None,
}

/// What a feed holds in the asked window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    /// From X-WR-CALNAME.
    pub name: Option<String>,
    pub events: Vec<Event>,
}

/// How much of a feed [`parse`] keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    /// The most occurrences.
    pub most: usize,
    /// Now, in ms since 1970 UTC. Where there are more than `most`, those
    /// that are over by now go first, the oldest before the others.
    pub now_ms: i64,
}

/// Why a feed could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not an iCal calendar")]
    NotCalendar,
}

/// Occurrences that overlap [`from_ms`, `to_ms`), sorted by start then
/// title, as many as `room` has.
pub fn parse(
    text: &str,
    zones: &dyn Zones,
    from_ms: i64,
    to_ms: i64,
    room: Room,
) -> Result<Calendar, Error> {
    let feed = read(text)?;
    let res = Resolver {
        zones,
        feed: &feed.zones,
    };
    let window = Window {
        from: from_ms,
        to: to_ms,
    };
    let mut events = Vec::new();
    let moved = overrides(&feed.events, &res, window, &mut events);
    for raw in &feed.events {
        if raw.recurrence_id.is_none() && !raw.cancelled {
            expand(raw, &res, moved.get(raw.uid.as_str()), window, &mut events);
        }
    }
    // Google names a person's own calendar by their address or their name.
    if let Some(owner) = feed.name.as_deref() {
        let owner = guest_name(owner);
        for event in &mut events {
            event.guests.retain(|guest| guest.name != owner);
        }
    }
    events.sort_by(|a, b| {
        a.start_ms
            .cmp(&b.start_ms)
            .then_with(|| a.title.cmp(&b.title))
    });
    let mut over = events.len().saturating_sub(room.most);
    events.retain(|event| {
        let goes = over > 0 && event.end_ms.max(event.start_ms) <= room.now_ms;
        over -= usize::from(goes);
        !goes
    });
    events.truncate(room.most);
    Ok(Calendar {
        name: feed.name,
        events,
    })
}

// Reading the text.

/// Logical lines: a line that starts with a space or tab continues the one
/// before it. Only folded lines are copied.
struct Lines<'a> {
    parts: std::iter::Peekable<std::str::Split<'a, char>>,
}

impl<'a> Iterator for Lines<'a> {
    type Item = Cow<'a, str>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut line = Cow::Borrowed(trim_cr(self.parts.next()?));
        while let Some(more) = self
            .parts
            .peek()
            .copied()
            .and_then(|next| next.strip_prefix([' ', '\t']))
        {
            line.to_mut().push_str(trim_cr(more));
            self.parts.next();
        }
        Some(line)
    }
}

fn trim_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

fn is(name: &str, expected: &str) -> bool {
    name.eq_ignore_ascii_case(expected)
}

/// One content line: `NAME;PARAM=a;PARAM="b:c":value`.
struct Prop<'l> {
    name: &'l str,
    params: Vec<(&'l str, &'l str)>,
    value: &'l str,
}

/// Splits a content line. The first `:` outside double quotes ends the
/// name and parameters.
fn split_prop(line: &str) -> Option<Prop<'_>> {
    let mut name = None;
    let mut params = Vec::new();
    let mut quoted = false;
    let mut mark = 0;
    for (at, byte) in line.bytes().enumerate() {
        match byte {
            b'"' => quoted = !quoted,
            b';' | b':' if !quoted => {
                let part = line.get(mark..at)?;
                if name.is_none() {
                    name = Some(part.trim());
                } else {
                    params.push(param_pair(part));
                }
                mark = at + 1;
                if byte == b':' {
                    return Some(Prop {
                        name: name?,
                        params,
                        value: line.get(mark..)?,
                    });
                }
            }
            _ => {}
        }
    }
    None
}

fn param_pair(part: &str) -> (&str, &str) {
    let (key, value) = part.split_once('=').unwrap_or((part, ""));
    let value = value
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(value);
    (key.trim(), value)
}

fn param<'p>(params: &[(&str, &'p str)], name: &str) -> Option<&'p str> {
    params
        .iter()
        .find(|(key, _)| is(key, name))
        .map(|(_, value)| *value)
}

/// TEXT with `\n`, `\,`, `\;` and `\\` turned back into what they stand
/// for. None when empty.
fn text(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else if trimmed.len() == out.len() {
        Some(out)
    } else {
        Some(trimmed.to_owned())
    }
}

/// How a time names its zone.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Utc,
    Floating,
    /// An all-day date, in the PC's zone.
    Date,
    Zoned(String),
}

/// A DATE or DATE-TIME value as written.
#[derive(Debug, Clone)]
struct RawTime {
    civil: Civil,
    kind: Kind,
}

/// Reads `20261222T090000Z`, `20261222T090000` (with or without a TZID)
/// or `20261222`. A PERIOD keeps only its start.
fn parse_time(value: &str, params: &[(&str, &str)]) -> Option<RawTime> {
    let value = value.trim();
    let value = value.split_once('/').map_or(value, |(start, _)| start);
    let (body, utc) = match value.strip_suffix(['Z', 'z']) {
        Some(body) => (body, true),
        None => (value, false),
    };
    let (date, time) = match body.split_once(['T', 't']) {
        Some((date, time)) => (date, Some(time)),
        None => (body, None),
    };
    let date_only = time.is_none() || param(params, "VALUE").is_some_and(|v| is(v, "DATE"));
    let [hour, minute, second] = match time {
        Some(time) if !date_only => clock(time)?,
        _ => [0; 3],
    };
    if date.len() != 8 {
        return None;
    }
    let civil = make_civil(
        digits(date.get(..4)?)?,
        digits(date.get(4..6)?)?,
        digits(date.get(6..)?)?,
        hour,
        minute,
        second,
    )?;
    let kind = if date_only {
        Kind::Date
    } else if utc {
        Kind::Utc
    } else {
        zone_kind(param(params, "TZID"))
    };
    Some(RawTime { civil, kind })
}

fn zone_kind(tzid: Option<&str>) -> Kind {
    let tzid = tzid.map_or("", |tzid| tzid.trim().trim_start_matches('/'));
    if tzid.is_empty() {
        Kind::Floating
    } else if ["UTC", "Etc/UTC", "GMT", "Z"]
        .iter()
        .any(|utc| is(tzid, utc))
    {
        Kind::Utc
    } else {
        Kind::Zoned(tzid.to_owned())
    }
}

fn clock(time: &str) -> Option<[i64; 3]> {
    if time.len() != 6 {
        return None;
    }
    let second = digits(time.get(4..)?)?;
    Some([
        digits(time.get(..2)?)?,
        digits(time.get(2..4)?)?,
        second.min(59),
    ])
}

fn digits(part: &str) -> Option<i64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// A DURATION in seconds: `PT1H30M`, `P1D`, `P1W`. Negative ones are None.
fn parse_duration(value: &str) -> Option<i64> {
    let value = value.trim();
    let value = value.strip_prefix('+').unwrap_or(value);
    let rest = value.strip_prefix(['P', 'p'])?;
    let mut total: i64 = 0;
    let mut number: Option<i64> = None;
    let mut in_time = false;
    let mut any = false;
    for c in rest.chars() {
        if let Some(digit) = c.to_digit(10) {
            let so_far = number.unwrap_or(0).checked_mul(10)?;
            number = Some(so_far.checked_add(i64::from(digit))?);
            continue;
        }
        let unit = match (c.to_ascii_uppercase(), in_time) {
            ('T', false) => {
                in_time = true;
                continue;
            }
            ('W', false) => 7 * DAY_SECS,
            ('D', false) => DAY_SECS,
            ('H', true) => 3600,
            ('M', true) => 60,
            ('S', true) => 1,
            _ => return None,
        };
        total = total.checked_add(number.take()?.checked_mul(unit)?)?;
        any = true;
    }
    (any && number.is_none()).then_some(total)
}

/// A UTC offset like `+0100`, `-0500` or `+0530`, in seconds.
fn parse_offset(value: &str) -> Option<i64> {
    let value = value.trim();
    let (sign, rest) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value.strip_prefix('+').unwrap_or(value)),
    };
    let seconds = match rest.len() {
        4 => 0,
        6 => digits(rest.get(4..)?)?,
        _ => return None,
    };
    let hours = digits(rest.get(..2)?)?;
    let minutes = digits(rest.get(2..4)?)?;
    Some(sign * (hours * 3600 + minutes * 60 + seconds))
}

// The component tree.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comp {
    Calendar,
    Event,
    Zone,
    ZoneRule,
    Other,
}

/// A VEVENT as written, before recurrence.
#[derive(Debug, Default)]
struct RawEvent {
    uid: String,
    summary: Option<String>,
    location: Option<String>,
    description: Option<String>,
    conference: Option<String>,
    guests: Vec<Guest>,
    start: Option<RawTime>,
    end: Option<RawTime>,
    duration: Option<i64>,
    cancelled: bool,
    rule: Option<Rule>,
    exdates: Vec<RawTime>,
    rdates: Vec<RawTime>,
    recurrence_id: Option<RawTime>,
}

/// A STANDARD or DAYLIGHT part of a VTIMEZONE as written.
#[derive(Debug, Default)]
struct RawZoneRule {
    start: Option<Civil>,
    from: Option<i64>,
    to: Option<i64>,
    rule: Option<Rule>,
    rdates: Vec<Civil>,
}

impl RawZoneRule {
    fn finish(self) -> Option<ZoneRule> {
        let to = self.to?;
        Some(ZoneRule {
            start: self.start?,
            from: self.from.unwrap_or(to),
            to,
            rule: self.rule.filter(|rule| rule.freq == Freq::Yearly),
            rdates: self.rdates,
        })
    }
}

/// One onset rule of a feed's own time zone.
#[derive(Debug)]
struct ZoneRule {
    /// The first onset, local, in the old offset.
    start: Civil,
    /// Offsets east of UTC in seconds, before and after each onset.
    from: i64,
    to: i64,
    /// A yearly rule, or None for onsets only at `start` and `rdates`.
    rule: Option<Rule>,
    rdates: Vec<Civil>,
}

struct Feed {
    name: Option<String>,
    events: Vec<RawEvent>,
    zones: HashMap<String, Vec<ZoneRule>>,
}

#[derive(Default)]
struct Reader {
    stack: Vec<Comp>,
    seen: bool,
    name: Option<String>,
    events: Vec<RawEvent>,
    zones: HashMap<String, Vec<ZoneRule>>,
    event: RawEvent,
    zone_id: String,
    zone_rules: Vec<ZoneRule>,
    zone_rule: RawZoneRule,
}

fn read(text: &str) -> Result<Feed, Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader::default();
    let lines = Lines {
        parts: text.split('\n').peekable(),
    };
    for line in lines {
        if let Some(prop) = split_prop(&line) {
            reader.line(&prop);
        }
    }
    if !reader.seen {
        return Err(Error::NotCalendar);
    }
    Ok(Feed {
        name: reader.name,
        events: reader.events,
        zones: reader.zones,
    })
}

impl Reader {
    fn line(&mut self, prop: &Prop<'_>) {
        if is(prop.name, "BEGIN") {
            self.begin(prop.value.trim());
            return;
        }
        if is(prop.name, "END") {
            self.end();
            return;
        }
        match self.stack.last() {
            Some(Comp::Calendar) if is(prop.name, "X-WR-CALNAME") => {
                self.name = text(prop.value).map(outside::words);
            }
            Some(Comp::Event) => event_prop(&mut self.event, prop),
            Some(Comp::Zone) if is(prop.name, "TZID") => {
                prop.value
                    .trim()
                    .trim_start_matches('/')
                    .clone_into(&mut self.zone_id);
            }
            Some(Comp::ZoneRule) => zone_rule_prop(&mut self.zone_rule, prop),
            _ => {}
        }
    }

    fn begin(&mut self, what: &str) {
        let comp = match self.stack.last() {
            None if is(what, "VCALENDAR") => {
                self.seen = true;
                Comp::Calendar
            }
            Some(Comp::Calendar) if is(what, "VEVENT") => {
                self.event = RawEvent::default();
                Comp::Event
            }
            Some(Comp::Calendar) if is(what, "VTIMEZONE") => {
                self.zone_id.clear();
                self.zone_rules.clear();
                Comp::Zone
            }
            Some(Comp::Zone) if is(what, "STANDARD") || is(what, "DAYLIGHT") => {
                self.zone_rule = RawZoneRule::default();
                Comp::ZoneRule
            }
            _ => Comp::Other,
        };
        self.stack.push(comp);
    }

    fn end(&mut self) {
        match self.stack.pop() {
            Some(Comp::Event) => self.events.push(std::mem::take(&mut self.event)),
            Some(Comp::Zone) => {
                let rules = std::mem::take(&mut self.zone_rules);
                let id = std::mem::take(&mut self.zone_id);
                if !rules.is_empty() && !id.is_empty() {
                    self.zones.insert(id, rules);
                }
            }
            Some(Comp::ZoneRule) => {
                if let Some(rule) = std::mem::take(&mut self.zone_rule).finish() {
                    self.zone_rules.push(rule);
                }
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Uid,
    Summary,
    Location,
    Description,
    Conference,
    Attendee,
    Start,
    End,
    Duration,
    Status,
    Rule,
    ExDate,
    RDate,
    RecurrenceId,
    OffsetFrom,
    OffsetTo,
}

const KEYS: [(&str, Key); 18] = [
    ("UID", Key::Uid),
    ("SUMMARY", Key::Summary),
    ("LOCATION", Key::Location),
    ("DESCRIPTION", Key::Description),
    ("CONFERENCE", Key::Conference),
    ("X-GOOGLE-CONFERENCE", Key::Conference),
    ("X-MICROSOFT-SKYPETEAMSMEETINGURL", Key::Conference),
    ("ATTENDEE", Key::Attendee),
    ("DTSTART", Key::Start),
    ("DTEND", Key::End),
    ("DURATION", Key::Duration),
    ("STATUS", Key::Status),
    ("RRULE", Key::Rule),
    ("EXDATE", Key::ExDate),
    ("RDATE", Key::RDate),
    ("RECURRENCE-ID", Key::RecurrenceId),
    ("TZOFFSETFROM", Key::OffsetFrom),
    ("TZOFFSETTO", Key::OffsetTo),
];

fn key(name: &str) -> Option<Key> {
    KEYS.iter()
        .find(|(known, _)| is(name, known))
        .map(|(_, key)| *key)
}

/// Every time in a comma list, each with the line's parameters.
fn times<'v>(prop: &'v Prop<'_>) -> impl Iterator<Item = RawTime> + 'v {
    prop.value
        .split(',')
        .filter_map(|part| parse_time(part, &prop.params))
}

fn guest(prop: &Prop<'_>) -> Option<Guest> {
    let param = |name| param(&prop.params, name);
    if param("CUTYPE").is_some_and(|kind| is(kind, "RESOURCE") || is(kind, "ROOM")) {
        return None;
    }
    let address = prop.value.trim();
    let address = address.split_once(':').map_or(address, |(_, rest)| rest);
    let name = param("CN").map(str::trim).filter(|name| !name.is_empty());
    let name = guest_name(name.unwrap_or(address));
    let reply = match param("PARTSTAT") {
        Some(reply) if is(reply, "ACCEPTED") => Reply::Yes,
        Some(reply) if is(reply, "TENTATIVE") => Reply::Maybe,
        Some(reply) if is(reply, "DECLINED") => Reply::No,
        _ => Reply::None,
    };
    (!name.is_empty()).then(|| Guest {
        name: outside::words(name.to_owned()),
        reply,
    })
}

/// An address where a name should be: what comes before its @.
fn guest_name(name: &str) -> &str {
    match name.split_once('@') {
        Some((start, rest)) if !rest.contains(' ') => start,
        _ => name,
    }
}

fn event_prop(event: &mut RawEvent, prop: &Prop<'_>) {
    let value = prop.value;
    match key(prop.name) {
        Some(Key::Uid) => value.trim().clone_into(&mut event.uid),
        Some(Key::Summary) => event.summary = text(value),
        Some(Key::Location) => event.location = text(value),
        Some(Key::Description) => event.description = text(value),
        Some(Key::Conference) if event.conference.is_none() => event.conference = text(value),
        Some(Key::Attendee) if event.guests.len() < MAX_GUESTS => event.guests.extend(guest(prop)),
        Some(Key::Start) => event.start = parse_time(value, &prop.params),
        Some(Key::End) => event.end = parse_time(value, &prop.params),
        Some(Key::Duration) => event.duration = parse_duration(value),
        Some(Key::Status) => event.cancelled = is(value.trim(), "CANCELLED"),
        Some(Key::Rule) if event.rule.is_none() => event.rule = parse_rule(value),
        Some(Key::ExDate) => event.exdates.extend(times(prop)),
        Some(Key::RDate) => event.rdates.extend(times(prop)),
        Some(Key::RecurrenceId) => event.recurrence_id = parse_time(value, &prop.params),
        _ => {}
    }
}

fn zone_rule_prop(rule: &mut RawZoneRule, prop: &Prop<'_>) {
    let value = prop.value;
    match key(prop.name) {
        Some(Key::Start) => rule.start = parse_time(value, &[]).map(|time| time.civil),
        Some(Key::OffsetFrom) => rule.from = parse_offset(value),
        Some(Key::OffsetTo) => rule.to = parse_offset(value),
        Some(Key::Rule) => rule.rule = parse_rule(value),
        Some(Key::RDate) => rule.rdates.extend(times(prop).map(|time| time.civil)),
        _ => {}
    }
}

// Recurrence rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// An RRULE. Weekdays count from Monday = 0.
#[derive(Debug)]
struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<u32>,
    until: Option<RawTime>,
    /// (ordinal, weekday); ordinal 0 means every such weekday.
    by_day: Vec<(i64, i64)>,
    by_month_day: Vec<i64>,
    by_month: Vec<i64>,
    by_set_pos: Vec<i64>,
    week_start: i64,
}

/// None for a rule with no FREQ, or one finer than a day.
fn parse_rule(value: &str) -> Option<Rule> {
    let mut freq = None;
    let mut rule = Rule {
        freq: Freq::Daily,
        interval: 1,
        count: None,
        until: None,
        by_day: Vec::new(),
        by_month_day: Vec::new(),
        by_month: Vec::new(),
        by_set_pos: Vec::new(),
        week_start: 0,
    };
    for part in value.trim().split(';') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = parse_freq(value),
            "INTERVAL" => {
                rule.interval = value
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .map_or(1, i64::from);
            }
            "COUNT" => rule.count = value.parse().ok(),
            "UNTIL" => rule.until = parse_time(value, &[]),
            "BYDAY" => rule.by_day = value.split(',').filter_map(parse_by_day).collect(),
            "BYMONTHDAY" => rule.by_month_day = numbers(value, 31),
            "BYMONTH" => {
                rule.by_month = numbers(value, 12).into_iter().filter(|m| *m > 0).collect();
            }
            "BYSETPOS" => rule.by_set_pos = numbers(value, 366),
            "WKST" => rule.week_start = weekday_index(value).unwrap_or(0),
            _ => {}
        }
    }
    rule.freq = freq?;
    Some(rule)
}

fn parse_freq(value: &str) -> Option<Freq> {
    match value.to_ascii_uppercase().as_str() {
        "DAILY" => Some(Freq::Daily),
        "WEEKLY" => Some(Freq::Weekly),
        "MONTHLY" => Some(Freq::Monthly),
        "YEARLY" => Some(Freq::Yearly),
        _ => None,
    }
}

/// `MO`, `1MO`, `-1FR`, `+2TU`.
fn parse_by_day(item: &str) -> Option<(i64, i64)> {
    let item = item.trim();
    let split = item.len().checked_sub(2)?;
    let weekday = weekday_index(item.get(split..)?)?;
    let ordinal = item.get(..split)?;
    let ordinal = if ordinal.is_empty() {
        0
    } else {
        ordinal.parse::<i64>().ok().filter(|n| n.abs() <= 53)?
    };
    Some((ordinal, weekday))
}

fn weekday_index(name: &str) -> Option<i64> {
    let index = WEEKDAYS.iter().position(|day| is(name.trim(), day))?;
    i64::try_from(index).ok()
}

/// A comma list of non-zero numbers no bigger than `limit` either way.
fn numbers(value: &str, limit: i64) -> Vec<i64> {
    value
        .split(',')
        .filter_map(|n| n.trim().parse::<i64>().ok())
        .filter(|n| *n != 0 && n.abs() <= limit)
        .collect()
}

/// Calls `visit` with each local start after `start`, in order, until it
/// returns false, COUNT is used up (`start` is the first), or the step
/// budget runs out.
fn occurrences(rule: &Rule, start: Civil, mut visit: impl FnMut(Civil) -> bool) {
    let used_up = |count: u32| rule.count.is_some_and(|limit| count >= limit);
    let mut count: u32 = 1;
    if used_up(count) {
        return;
    }
    let mut steps = 0;
    for period in 0..MAX_STEPS {
        let Some(days) = period_days(rule, start, period) else {
            return;
        };
        steps += 1 + i64::try_from(days.len()).unwrap_or(MAX_STEPS);
        if steps > MAX_STEPS {
            return;
        }
        for day in days {
            let Some(local) = at_day(day, start) else {
                continue;
            };
            if local <= start {
                continue;
            }
            count = count.saturating_add(1);
            if !visit(local) || used_up(count) {
                return;
            }
        }
    }
}

/// The days (since 1970) the rule picks in its `period`th period from
/// `start`, sorted. None once past year 9999.
fn period_days(rule: &Rule, start: Civil, period: i64) -> Option<Vec<i64>> {
    let step = period.checked_mul(rule.interval)?;
    let year = i64::from(start.year);
    let month = i64::from(start.month);
    let start_day = days_from_civil(year, month, i64::from(start.day));
    let mut days = match rule.freq {
        Freq::Daily => {
            let day = start_day.checked_add(step)?;
            in_range(civil_from_days(day).0)?;
            if day_matches(rule, day) {
                vec![day]
            } else {
                Vec::new()
            }
        }
        Freq::Weekly => {
            let week = start_day - (weekday(start_day) - rule.week_start).rem_euclid(7)
                + step.checked_mul(7)?;
            in_range(civil_from_days(week).0)?;
            weekly_days(rule, week, start_day)
        }
        Freq::Monthly => {
            let index = (year * 12 + month - 1).checked_add(step)?;
            let (year, month) = (index.div_euclid(12), index.rem_euclid(12) + 1);
            in_range(year)?;
            if rule.by_month.is_empty() || rule.by_month.contains(&month) {
                monthly_days(rule, year, month, i64::from(start.day))
            } else {
                Vec::new()
            }
        }
        Freq::Yearly => {
            let year = year.checked_add(step)?;
            in_range(year)?;
            yearly_days(rule, year, start)
        }
    };
    days.sort_unstable();
    days.dedup();
    Some(set_pos(rule, days))
}

fn in_range(year: i64) -> Option<()> {
    (year <= MAX_YEAR).then_some(())
}

/// BYMONTH, BYMONTHDAY and plain BYDAY as filters, for DAILY.
fn day_matches(rule: &Rule, day: i64) -> bool {
    let (year, month, date) = civil_from_days(day);
    let length = days_in_month(year, month);
    (rule.by_month.is_empty() || rule.by_month.contains(&month))
        && (rule.by_month_day.is_empty()
            || rule
                .by_month_day
                .iter()
                .any(|n| month_day(*n, length) == Some(date)))
        && weekday_matches(rule, day)
}

fn weekday_matches(rule: &Rule, day: i64) -> bool {
    rule.by_day.is_empty() || rule.by_day.iter().any(|(_, wd)| *wd == weekday(day))
}

/// BYMONTHDAY `n` (negative counts from the end) in a month of `length`
/// days, or None when the month is too short.
fn month_day(n: i64, length: i64) -> Option<i64> {
    let date = if n > 0 { n } else { length + 1 + n };
    (1..=length).contains(&date).then_some(date)
}

fn weekly_days(rule: &Rule, week: i64, start_day: i64) -> Vec<i64> {
    let picked: Vec<i64> = if rule.by_day.is_empty() {
        vec![weekday(start_day)]
    } else {
        rule.by_day.iter().map(|(_, wd)| *wd).collect()
    };
    picked
        .into_iter()
        .map(|wd| week + (wd - rule.week_start).rem_euclid(7))
        .filter(|day| {
            let month = civil_from_days(*day).1;
            rule.by_month.is_empty() || rule.by_month.contains(&month)
        })
        .collect()
}

/// The days a MONTHLY rule (or a YEARLY one, month by month) picks.
fn monthly_days(rule: &Rule, year: i64, month: i64, default_date: i64) -> Vec<i64> {
    let first = days_from_civil(year, month, 1);
    let length = days_in_month(year, month);
    let mut days = Vec::new();
    if !rule.by_month_day.is_empty() {
        for n in &rule.by_month_day {
            if let Some(date) = month_day(*n, length) {
                let day = first + date - 1;
                if weekday_matches(rule, day) {
                    days.push(day);
                }
            }
        }
    } else if !rule.by_day.is_empty() {
        for (ordinal, wd) in &rule.by_day {
            weekdays_in(first, length, *ordinal, *wd, &mut days);
        }
    } else if let Some(date) = month_day(default_date, length) {
        days.push(first + date - 1);
    }
    days
}

fn yearly_days(rule: &Rule, year: i64, start: Civil) -> Vec<i64> {
    if rule.by_month.is_empty() && rule.by_month_day.is_empty() && !rule.by_day.is_empty() {
        let first = days_from_civil(year, 1, 1);
        let length = days_from_civil(year + 1, 1, 1) - first;
        let mut days = Vec::new();
        for (ordinal, wd) in &rule.by_day {
            weekdays_in(first, length, *ordinal, *wd, &mut days);
        }
        return days;
    }
    let months: Vec<i64> = if !rule.by_month.is_empty() {
        rule.by_month.clone()
    } else if !rule.by_month_day.is_empty() {
        (1..=12).collect()
    } else {
        vec![i64::from(start.month)]
    };
    months
        .into_iter()
        .flat_map(|month| monthly_days(rule, year, month, i64::from(start.day)))
        .collect()
}

/// The `ordinal`th `weekday` in the `length` days from `first` (negative
/// counts from the end), or every one when `ordinal` is 0.
fn weekdays_in(first: i64, length: i64, ordinal: i64, wd: i64, out: &mut Vec<i64>) {
    let last = first + length - 1;
    let first_match = first + (wd - weekday(first)).rem_euclid(7);
    let day = match ordinal {
        0 => {
            out.extend((first_match..=last).step_by(7));
            return;
        }
        1.. => first_match + (ordinal - 1) * 7,
        _ => last - (weekday(last) - wd).rem_euclid(7) - (-ordinal - 1) * 7,
    };
    if (first..=last).contains(&day) {
        out.push(day);
    }
}

/// BYSETPOS: keeps the nth of each period's sorted days.
fn set_pos(rule: &Rule, days: Vec<i64>) -> Vec<i64> {
    if rule.by_set_pos.is_empty() {
        return days;
    }
    let length = i64::try_from(days.len()).unwrap_or(0);
    let mut picked: Vec<i64> = rule
        .by_set_pos
        .iter()
        .filter_map(|pos| {
            let index = if *pos > 0 { pos - 1 } else { length + pos };
            days.get(usize::try_from(index).ok()?).copied()
        })
        .collect();
    picked.sort_unstable();
    picked.dedup();
    picked
}

/// True once a local time (and its UTC, when known) is after UNTIL.
fn past_until(until: &RawTime, local_secs: i64, utc_secs: Option<i64>) -> bool {
    let bound = civil_secs(until.civil);
    match until.kind {
        Kind::Utc => utc_secs.is_some_and(|utc| utc > bound),
        Kind::Date => local_secs >= bound + DAY_SECS,
        Kind::Floating | Kind::Zoned(_) => local_secs > bound,
    }
}

// Time zones.

struct Resolver<'a> {
    zones: &'a dyn Zones,
    feed: &'a HashMap<String, Vec<ZoneRule>>,
}

impl Resolver<'_> {
    /// ms since 1970 UTC for a local time, or None when no zone fits.
    fn to_utc(&self, kind: &Kind, local: Civil) -> Option<i64> {
        let secs = civil_secs(local);
        match kind {
            Kind::Utc => Some(secs * 1000),
            Kind::Floating | Kind::Date => self.zones.to_utc_ms(None, local),
            Kind::Zoned(tzid) => {
                if let Some(rules) = self.feed.get(tzid)
                    && let Some(offset) = offset_at(rules, secs)
                {
                    return Some((secs - offset) * 1000);
                }
                self.zones
                    .to_utc_ms(Some(tzid), local)
                    .or_else(|| self.zones.to_utc_ms(None, local))
            }
        }
    }
}

/// The offset in force at a local time (seconds, as if it were UTC): the
/// one from the latest onset at or before it, or the earliest rule's old
/// offset before any onset.
fn offset_at(rules: &[ZoneRule], local: i64) -> Option<i64> {
    let mut best: Option<(i64, i64)> = None;
    let mut earliest: Option<(i64, i64)> = None;
    for zone_rule in rules {
        let start = civil_secs(zone_rule.start);
        if earliest.is_none_or(|(at, _)| start < at) {
            earliest = Some((start, zone_rule.from));
        }
        let fixed = zone_rule
            .rdates
            .iter()
            .map(|civil| civil_secs(*civil))
            .chain([start])
            .filter(|at| *at <= local)
            .max();
        let from_rule = zone_rule
            .rule
            .as_ref()
            .and_then(|rule| latest_onset(zone_rule, rule, local));
        if let Some(at) = fixed.max(from_rule)
            && best.is_none_or(|(known, _)| at > known)
        {
            best = Some((at, zone_rule.to));
        }
    }
    best.or(earliest).map(|(_, offset)| offset)
}

/// The latest onset of a yearly zone rule at or before a local time.
fn latest_onset(zone_rule: &ZoneRule, rule: &Rule, local: i64) -> Option<i64> {
    let start = civil_secs(zone_rule.start);
    let start_year = i64::from(zone_rule.start.year);
    let time = start.rem_euclid(DAY_SECS);
    let mut last = civil_from_days(local.div_euclid(DAY_SECS)).0;
    if let Some(until) = &rule.until {
        last = last.min(i64::from(until.civil.year) + 1);
    }
    for year in [last, last - 1, last - 2] {
        if year < start_year {
            return None;
        }
        if rule
            .count
            .is_some_and(|count| year - start_year >= i64::from(count))
        {
            continue;
        }
        let found = yearly_days(rule, year, zone_rule.start)
            .into_iter()
            .rev()
            .map(|day| day * DAY_SECS + time)
            .find(|at| {
                *at >= start
                    && *at <= local
                    && rule
                        .until
                        .as_ref()
                        .is_none_or(|until| !past_until(until, *at, Some(*at - zone_rule.from)))
            });
        if found.is_some() {
            return found;
        }
    }
    None
}

// Building occurrences.

#[derive(Debug, Clone, Copy)]
struct Window {
    from: i64,
    to: i64,
}

impl Window {
    /// Overlaps [from, to). A zero-length event counts when it starts inside.
    fn overlaps(self, start: i64, end: i64) -> bool {
        start < self.to && (end > self.from || start >= self.from)
    }
}

/// How long each occurrence lasts.
#[derive(Debug, Clone, Copy)]
enum Span {
    /// Exact ms.
    Exact(i64),
    /// Local seconds, for all-day events, so a day stays a day.
    Local(i64),
}

/// The span from DTEND or DURATION, or None when there is neither.
fn own_span(raw: &RawEvent, start: &RawTime, start_ms: i64, res: &Resolver<'_>) -> Option<Span> {
    let all_day = start.kind == Kind::Date;
    if let Some(end) = &raw.end {
        if all_day {
            let secs = civil_secs(end.civil) - civil_secs(start.civil);
            return Some(Span::Local(if secs > 0 { secs } else { DAY_SECS }));
        }
        let end_ms = res.to_utc(&end.kind, end.civil)?;
        return Some(Span::Exact((end_ms - start_ms).max(0)));
    }
    raw.duration.map(|secs| {
        if all_day {
            Span::Local(secs)
        } else {
            Span::Exact(secs.saturating_mul(1000))
        }
    })
}

fn default_span(all_day: bool) -> Span {
    if all_day {
        Span::Local(DAY_SECS)
    } else {
        Span::Exact(0)
    }
}

fn span_end(span: Span, kind: &Kind, local: Civil, start_ms: i64, res: &Resolver<'_>) -> i64 {
    match span {
        Span::Exact(ms) => start_ms.saturating_add(ms),
        Span::Local(secs) => civil_from_secs(civil_secs(local).saturating_add(secs))
            .and_then(|end| res.to_utc(kind, end))
            .unwrap_or(start_ms),
    }
}

fn make_event(
    raw: &RawEvent,
    master: Option<&RawEvent>,
    start_ms: i64,
    end_ms: i64,
    all_day: bool,
) -> Event {
    let inherit = |own: Option<&String>, get: fn(&RawEvent) -> Option<&String>| {
        own.or_else(|| master.and_then(get)).cloned()
    };
    Event {
        uid: raw.uid.clone(),
        title: inherit(raw.summary.as_ref(), |m| m.summary.as_ref())
            .map(outside::words)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| NO_TITLE.to_owned()),
        start_ms,
        end_ms,
        all_day,
        location: inherit(raw.location.as_ref(), |m| m.location.as_ref()),
        description: inherit(raw.description.as_ref(), |m| m.description.as_ref()),
        conference: inherit(raw.conference.as_ref(), |m| m.conference.as_ref()),
        guests: match master {
            Some(master) if raw.guests.is_empty() => master.guests.clone(),
            _ => raw.guests.clone(),
        },
    }
}

/// Adds the override VEVENTs (those with RECURRENCE-ID) that land in the
/// window, and returns, per UID, the original starts they replace.
fn overrides<'e>(
    events: &'e [RawEvent],
    res: &Resolver<'_>,
    window: Window,
    out: &mut Vec<Event>,
) -> HashMap<&'e str, HashSet<i64>> {
    let masters: HashMap<&str, &RawEvent> = events
        .iter()
        .filter(|raw| raw.recurrence_id.is_none())
        .map(|raw| (raw.uid.as_str(), raw))
        .collect();
    let mut moved: HashMap<&str, HashSet<i64>> = HashMap::new();
    for raw in events {
        let Some(id) = &raw.recurrence_id else {
            continue;
        };
        if let Some(ms) = res.to_utc(&id.kind, id.civil) {
            moved.entry(raw.uid.as_str()).or_default().insert(ms);
        }
        let master = masters.get(raw.uid.as_str()).copied();
        if raw.cancelled || master.is_some_and(|master| master.cancelled) {
            continue;
        }
        let start = raw.start.as_ref().unwrap_or(id);
        let Some(start_ms) = res.to_utc(&start.kind, start.civil) else {
            continue;
        };
        let all_day = start.kind == Kind::Date;
        let span = own_span(raw, start, start_ms, res)
            .or_else(|| {
                let master = master?;
                let first = master.start.as_ref()?;
                own_span(master, first, res.to_utc(&first.kind, first.civil)?, res)
            })
            .unwrap_or(default_span(all_day));
        let end_ms = span_end(span, &start.kind, start.civil, start_ms, res);
        if window.overlaps(start_ms, end_ms) {
            out.push(make_event(raw, master, start_ms, end_ms, all_day));
        }
    }
    moved
}

/// One master VEVENT and what it needs to place each occurrence.
struct Series<'a> {
    raw: &'a RawEvent,
    kind: &'a Kind,
    span: Span,
    excluded: HashSet<i64>,
    excluded_dates: Vec<(i32, u8, u8)>,
    moved: Option<&'a HashSet<i64>>,
    res: &'a Resolver<'a>,
    window: Window,
}

impl Series<'_> {
    fn push(&self, local: Civil, start_ms: i64, out: &mut Vec<Event>) {
        if start_ms >= self.window.to
            || self.excluded.contains(&start_ms)
            || self.moved.is_some_and(|moved| moved.contains(&start_ms))
            || self
                .excluded_dates
                .contains(&(local.year, local.month, local.day))
        {
            return;
        }
        let end_ms = span_end(self.span, self.kind, local, start_ms, self.res);
        if self.window.overlaps(start_ms, end_ms) {
            let all_day = *self.kind == Kind::Date;
            out.push(make_event(self.raw, None, start_ms, end_ms, all_day));
        }
    }
}

/// Adds the occurrences of a master VEVENT that land in the window.
fn expand(
    raw: &RawEvent,
    res: &Resolver<'_>,
    moved: Option<&HashSet<i64>>,
    window: Window,
    out: &mut Vec<Event>,
) {
    let Some(start) = &raw.start else {
        return;
    };
    let Some(first_ms) = res.to_utc(&start.kind, start.civil) else {
        return;
    };
    let span =
        own_span(raw, start, first_ms, res).unwrap_or(default_span(start.kind == Kind::Date));
    let mut series = Series {
        raw,
        kind: &start.kind,
        span,
        excluded: HashSet::new(),
        excluded_dates: Vec::new(),
        moved,
        res,
        window,
    };
    for date in &raw.exdates {
        if date.kind == Kind::Date && start.kind != Kind::Date {
            let civil = date.civil;
            series
                .excluded_dates
                .push((civil.year, civil.month, civil.day));
        } else if let Some(ms) = res.to_utc(&date.kind, date.civil) {
            series.excluded.insert(ms);
        }
    }
    series.push(start.civil, first_ms, out);
    for date in &raw.rdates {
        if let Some(ms) = res.to_utc(&date.kind, date.civil)
            && ms != first_ms
        {
            series.push(date.civil, ms, out);
        }
    }
    let Some(rule) = &raw.rule else {
        return;
    };
    if first_ms >= window.to {
        return;
    }
    let reach = match span {
        Span::Exact(ms) => ms,
        Span::Local(secs) => secs.saturating_mul(1000),
    };
    occurrences(rule, start.civil, |local| {
        let local_secs = civil_secs(local);
        // Two days covers any UTC offset, so this one ends before the window
        // and needs no zone lookup.
        let early = local_secs
            .saturating_add(2 * DAY_SECS)
            .saturating_mul(1000)
            .saturating_add(reach)
            < window.from;
        let ms = if early {
            None
        } else {
            series.res.to_utc(series.kind, local)
        };
        if let Some(until) = &rule.until
            && past_until(until, local_secs, ms.map(|ms| ms.div_euclid(1000)))
        {
            return false;
        }
        let Some(ms) = ms else {
            return true;
        };
        if ms >= window.to {
            return false;
        }
        series.push(local, ms, out);
        true
    });
}

// Date math, proleptic Gregorian.

/// Days from 1970-01-01 to a date.
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_cycle - 719_468
}

/// The (year, month, day) of a day counted from 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Monday = 0.
fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    days_from_civil(next_year, next_month, 1) - days_from_civil(year, month, 1)
}

/// Seconds from 1970 to a wall-clock time, as if it were UTC.
fn civil_secs(civil: Civil) -> i64 {
    let days = days_from_civil(
        i64::from(civil.year),
        i64::from(civil.month),
        i64::from(civil.day),
    );
    days * DAY_SECS
        + i64::from(civil.hour) * 3600
        + i64::from(civil.minute) * 60
        + i64::from(civil.second)
}

fn civil_from_secs(secs: i64) -> Option<Civil> {
    let (year, month, day) = civil_from_days(secs.div_euclid(DAY_SECS));
    let time = secs.rem_euclid(DAY_SECS);
    make_civil(year, month, day, time / 3600, time % 3600 / 60, time % 60)
}

/// The day `days` at `start`'s time of day.
fn at_day(days: i64, start: Civil) -> Option<Civil> {
    let (year, month, day) = civil_from_days(days);
    make_civil(
        year,
        month,
        day,
        i64::from(start.hour),
        i64::from(start.minute),
        i64::from(start.second),
    )
}

/// A checked [`Civil`]: None for Feb 30, hour 24 and the like.
fn make_civil(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> Option<Civil> {
    let valid = (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..60).contains(&second);
    if !valid {
        return None;
    }
    Some(Civil {
        year: i32::try_from(year).ok()?,
        month: u8::try_from(month).ok()?,
        day: u8::try_from(day).ok()?,
        hour: u8::try_from(hour).ok()?,
        minute: u8::try_from(minute).ok()?,
        second: u8::try_from(second).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The PC is in Nairobi (UTC+3); "Etc/Fixed+1" is UTC+1; nothing else
    /// is known.
    struct TestZones;

    impl Zones for TestZones {
        fn to_utc_ms(&self, tzid: Option<&str>, local: Civil) -> Option<i64> {
            let hours = match tzid {
                None => 3,
                Some("Etc/Fixed+1") => 1,
                Some(_) => return None,
            };
            Some((civil_secs(local) - hours * 3600) * 1000)
        }
    }

    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        ((days_from_civil(year, month, day) * 24 + hour) * 60 + minute) * 60_000
    }

    fn feed(lines: &[&str]) -> String {
        let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n");
        for line in lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        text.push_str("END:VCALENDAR\r\n");
        text
    }

    /// Nothing is over yet.
    const ROOM: Room = Room {
        most: 500,
        now_ms: 0,
    };

    fn window(lines: &[&str], from: i64, to: i64) -> Result<Calendar, Error> {
        parse(&feed(lines), &TestZones, from, to, ROOM)
    }

    fn starts(calendar: &Calendar) -> Vec<i64> {
        calendar.events.iter().map(|event| event.start_ms).collect()
    }

    /// KD-170: only a time was left of it.
    #[test]
    fn an_event_without_a_title_says_so() -> TestResult {
        for summary in [
            "DESCRIPTION:x",
            "SUMMARY:",
            "SUMMARY:   ",
            "SUMMARY:\u{200B}",
        ] {
            let lines = [
                "BEGIN:VEVENT",
                "UID:a",
                "DTSTART:20261224T120000Z",
                summary,
                "END:VEVENT",
            ];
            let calendar = window(&lines, utc(2026, 12, 1, 0, 0), utc(2027, 1, 1, 0, 0))?;
            let at = utc(2026, 12, 24, 12, 0);
            assert_eq!(titled(&calendar), [(at, "No title")], "{summary}");
        }
        Ok(())
    }

    fn titled(calendar: &Calendar) -> Vec<(i64, &str)> {
        calendar
            .events
            .iter()
            .map(|event| (event.start_ms, event.title.as_str()))
            .collect()
    }

    const NEW_YORK: [&str; 18] = [
        "BEGIN:VTIMEZONE",
        "TZID:America/New_York",
        "X-LIC-LOCATION:America/New_York",
        "BEGIN:DAYLIGHT",
        "TZOFFSETFROM:-0500",
        "TZOFFSETTO:-0400",
        "TZNAME:EDT",
        "DTSTART:19700308T020000",
        "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU",
        "END:DAYLIGHT",
        "BEGIN:STANDARD",
        "TZOFFSETFROM:-0400",
        "TZOFFSETTO:-0500",
        "TZNAME:EST",
        "DTSTART:19701101T020000",
        "RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU",
        "END:STANDARD",
        "END:VTIMEZONE",
    ];

    #[test]
    fn a_title_of_ten_thousand_letters_is_cut_and_a_link_far_down_the_notes_is_found() -> TestResult
    {
        let long = "a".repeat(10_000);
        let title = format!("SUMMARY:{long}");
        let notes = format!("DESCRIPTION:{long} https://meet.google.com/abc-defg-hij");
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:1",
                "DTSTART:20261222T090000Z",
                &title,
                &notes,
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        let event = calendar.events.first().ok_or("an event")?;
        assert_eq!(event.title.chars().count(), outside::MOST + 1);
        assert_eq!(
            crate::online::meeting::link(event).as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
        Ok(())
    }

    #[test]
    fn date_math_matches_a_known_instant() {
        assert_eq!(utc(2026, 12, 22, 9, 0), 1_797_930_000_000);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(weekday(days_from_civil(2026, 12, 22)), 1);
    }

    #[test]
    fn google_weekly_meeting_keeps_nine_oclock_across_dst() -> TestResult {
        let mut lines = NEW_YORK.to_vec();
        lines.extend([
            "BEGIN:VEVENT",
            "DTSTART;TZID=America/New_York:20260225T090000",
            "DTEND;TZID=America/New_York:20260225T093000",
            "RRULE:FREQ=WEEKLY;BYDAY=WE",
            "UID:standup@google.com",
            "SUMMARY:Standup",
            "END:VEVENT",
        ]);
        let spring = window(&lines, utc(2026, 2, 25, 0, 0), utc(2026, 3, 19, 0, 0))?;
        assert_eq!(
            starts(&spring),
            [
                utc(2026, 2, 25, 14, 0),
                utc(2026, 3, 4, 14, 0),
                utc(2026, 3, 11, 13, 0),
                utc(2026, 3, 18, 13, 0),
            ]
        );
        assert_eq!(
            spring.events.first().map(|e| e.end_ms - e.start_ms),
            Some(30 * 60_000)
        );
        let autumn = window(&lines, utc(2026, 10, 25, 0, 0), utc(2026, 11, 10, 0, 0))?;
        assert_eq!(
            starts(&autumn),
            [utc(2026, 10, 28, 13, 0), utc(2026, 11, 4, 14, 0)]
        );
        Ok(())
    }

    #[test]
    fn long_history_still_lands_on_the_right_hour() -> TestResult {
        let mut lines = NEW_YORK.to_vec();
        lines.extend([
            "BEGIN:VEVENT",
            "UID:walk",
            "SUMMARY:Walk",
            "DTSTART;TZID=America/New_York:20000101T070000",
            "RRULE:FREQ=DAILY;UNTIL=20261231T235959Z",
            "END:VEVENT",
        ]);
        let calendar = window(&lines, utc(2026, 7, 1, 0, 0), utc(2026, 7, 2, 0, 0))?;
        assert_eq!(starts(&calendar), [utc(2026, 7, 1, 11, 0)]);
        let after = window(&lines, utc(2027, 1, 1, 0, 0), utc(2027, 2, 1, 0, 0))?;
        assert_eq!(after.events, []);
        Ok(())
    }

    #[test]
    fn outlook_windows_zone_name_resolves_from_the_feed() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VTIMEZONE",
                "TZID:W. Europe Standard Time",
                "BEGIN:STANDARD",
                "DTSTART:16010101T030000",
                "TZOFFSETFROM:+0200",
                "TZOFFSETTO:+0100",
                "RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10",
                "END:STANDARD",
                "BEGIN:DAYLIGHT",
                "DTSTART:16010101T020000",
                "TZOFFSETFROM:+0100",
                "TZOFFSETTO:+0200",
                "RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3",
                "END:DAYLIGHT",
                "END:VTIMEZONE",
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:Winter",
                "DTSTART;TZID=\"W. Europe Standard Time\":20261222T100000",
                "DTEND;TZID=\"W. Europe Standard Time\":20261222T110000",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:b",
                "SUMMARY:Summer",
                "DTSTART;TZID=W. Europe Standard Time:20260715T100000",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:c",
                "SUMMARY:Before the change",
                "DTSTART;TZID=W. Europe Standard Time:20260329T013000",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:d",
                "SUMMARY:After the change",
                "DTSTART;TZID=W. Europe Standard Time:20260329T033000",
                "END:VEVENT",
            ],
            utc(2026, 1, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 3, 29, 0, 30), "Before the change"),
                (utc(2026, 3, 29, 1, 30), "After the change"),
                (utc(2026, 7, 15, 8, 0), "Summer"),
                (utc(2026, 12, 22, 9, 0), "Winter"),
            ]
        );
        assert_eq!(
            calendar.events.last().map(|e| e.end_ms),
            Some(utc(2026, 12, 22, 10, 0))
        );
        Ok(())
    }

    #[test]
    fn feed_zone_without_rules_uses_its_fixed_offset() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VTIMEZONE",
                "TZID:/India",
                "BEGIN:STANDARD",
                "DTSTART:19700101T000000",
                "TZOFFSETFROM:+0530",
                "TZOFFSETTO:+0530",
                "END:STANDARD",
                "END:VTIMEZONE",
                "BEGIN:VEVENT",
                "UID:a",
                "DTSTART;TZID=/India:20261222T100000",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        assert_eq!(starts(&calendar), [utc(2026, 12, 22, 4, 30)]);
        Ok(())
    }

    #[test]
    fn utc_times_and_name() -> TestResult {
        let text = format!(
            "\u{feff}{}",
            feed(&[
                "X-WR-CALNAME:Work\\, home",
                "BEGIN:VEVENT",
                "UID:u1",
                "SUMMARY:Review",
                "DTSTART:20261222T090000Z",
                "DTEND:20261222T100000Z",
                "END:VEVENT",
            ])
            .replace("\r\n", "\n")
        );
        let calendar = parse(
            &text,
            &TestZones,
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
            ROOM,
        )?;
        assert_eq!(calendar.name.as_deref(), Some("Work, home"));
        assert_eq!(
            calendar.events,
            [Event {
                uid: "u1".to_owned(),
                title: "Review".to_owned(),
                start_ms: 1_797_930_000_000,
                end_ms: 1_797_933_600_000,
                all_day: false,
                location: None,
                description: None,
                conference: None,
                guests: Vec::new(),
            }]
        );
        Ok(())
    }

    #[test]
    fn all_day_events_start_at_local_midnight() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:eve",
                "SUMMARY:Christmas Eve",
                "DTSTART;VALUE=DATE:20261224",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:trip",
                "SUMMARY:Trip",
                "DTSTART;VALUE=DATE:20261228",
                "DTEND;VALUE=DATE:20261231",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:box",
                "SUMMARY:Boxing Day",
                "DTSTART:20261226",
                "END:VEVENT",
            ],
            utc(2026, 12, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        let spans: Vec<(i64, i64, bool)> = calendar
            .events
            .iter()
            .map(|e| (e.start_ms, e.end_ms, e.all_day))
            .collect();
        assert_eq!(
            spans,
            [
                (utc(2026, 12, 23, 21, 0), utc(2026, 12, 24, 21, 0), true),
                (utc(2026, 12, 25, 21, 0), utc(2026, 12, 26, 21, 0), true),
                (utc(2026, 12, 27, 21, 0), utc(2026, 12, 30, 21, 0), true),
            ]
        );
        Ok(())
    }

    #[test]
    fn floating_named_and_unknown_zones() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:Floating",
                "DTSTART:20261222T090000",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:b",
                "SUMMARY:Named",
                "DTSTART;TZID=Etc/Fixed+1:20261222T090000",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:c",
                "SUMMARY:Unknown",
                "DTSTART;TZID=Mars/Olympus:20261222T100000",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 12, 22, 6, 0), "Floating"),
                (utc(2026, 12, 22, 7, 0), "Unknown"),
                (utc(2026, 12, 22, 8, 0), "Named"),
            ]
        );
        Ok(())
    }

    #[test]
    fn folded_lines_and_escaped_text() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY;LANGUAGE=en:Team\\, sync\\; plan",
                " ning",
                "DESCRIPTION:Line one\\nLine two\\Nback\\\\slash and a lo",
                " ng folded tail",
                "LOCATION:Room 4",
                "\tB",
                "ATTENDEE;CN=\"Doe: Jane; PhD\":mailto:jane@example.com",
                "dtstart:20261222T090000Z",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        let event = calendar.events.first();
        assert_eq!(
            event.map(|e| e.title.as_str()),
            Some("Team, sync; planning")
        );
        assert_eq!(
            event.and_then(|e| e.description.as_deref()),
            Some("Line one\nLine two\nback\\slash and a long folded tail")
        );
        assert_eq!(event.and_then(|e| e.location.as_deref()), Some("Room 4B"));
        let prop = split_prop("DTSTART;X=\"a:b;c\";TZID=Etc/Fixed+1:20261222T090000");
        assert_eq!(prop.as_ref().map(|p| p.value), Some("20261222T090000"));
        assert_eq!(
            prop.as_ref().and_then(|p| param(&p.params, "tzid")),
            Some("Etc/Fixed+1")
        );
        Ok(())
    }

    #[test]
    fn durations_set_the_end() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:A",
                "DTSTART:20261222T090000Z",
                "DURATION:PT1H30M",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:b",
                "SUMMARY:B",
                "DTSTART:20261222T090000Z",
                "DURATION:P1W",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:c",
                "SUMMARY:C",
                "DTSTART:20261222T090000Z",
                "DURATION:-PT15M",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:d",
                "SUMMARY:D",
                "DTSTART;VALUE=DATE:20261222",
                "DURATION:P2D",
                "END:VEVENT",
            ],
            utc(2026, 12, 21, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        let ends: Vec<(&str, i64)> = calendar
            .events
            .iter()
            .map(|e| (e.title.as_str(), e.end_ms))
            .collect();
        assert_eq!(
            ends,
            [
                ("D", utc(2026, 12, 23, 21, 0)),
                ("A", utc(2026, 12, 22, 10, 30)),
                ("B", utc(2026, 12, 29, 9, 0)),
                ("C", utc(2026, 12, 22, 9, 0)),
            ]
        );
        assert_eq!(parse_duration("P1DT2H3M4S"), Some(93_784));
        assert_eq!(parse_duration("PT"), None);
        Ok(())
    }

    #[test]
    fn count_and_until_limit_a_daily_rule() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:count",
                "SUMMARY:Count",
                "DTSTART:20261220T090000Z",
                "RRULE:FREQ=DAILY;COUNT=3",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:until",
                "SUMMARY:Until",
                "DTSTART:20261220T100000Z",
                "RRULE:FREQ=DAILY;UNTIL=20261222T100000Z",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:date",
                "SUMMARY:Date",
                "DTSTART;VALUE=DATE:20261220",
                "RRULE:FREQ=DAILY;UNTIL=20261221",
                "END:VEVENT",
            ],
            utc(2026, 12, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 12, 19, 21, 0), "Date"),
                (utc(2026, 12, 20, 9, 0), "Count"),
                (utc(2026, 12, 20, 10, 0), "Until"),
                (utc(2026, 12, 20, 21, 0), "Date"),
                (utc(2026, 12, 21, 9, 0), "Count"),
                (utc(2026, 12, 21, 10, 0), "Until"),
                (utc(2026, 12, 22, 9, 0), "Count"),
                (utc(2026, 12, 22, 10, 0), "Until"),
            ]
        );
        Ok(())
    }

    #[test]
    fn exdate_removes_instances() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:A",
                "DTSTART:20261201T090000Z",
                "RRULE:FREQ=WEEKLY;COUNT=4",
                "EXDATE:20261208T090000Z",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:b",
                "SUMMARY:B",
                "DTSTART;TZID=Etc/Fixed+1:20261201T100000",
                "RRULE:FREQ=WEEKLY;COUNT=4",
                "EXDATE;TZID=Etc/Fixed+1:20261208T100000,20261215T100000",
                "EXDATE;VALUE=DATE:20261222",
                "END:VEVENT",
            ],
            utc(2026, 11, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 12, 1, 9, 0), "A"),
                (utc(2026, 12, 1, 9, 0), "B"),
                (utc(2026, 12, 15, 9, 0), "A"),
                (utc(2026, 12, 22, 9, 0), "A"),
            ]
        );
        Ok(())
    }

    const DAILY_WITH_OVERRIDES: [&str; 27] = [
        "BEGIN:VEVENT",
        "UID:daily",
        "SUMMARY:Daily",
        "LOCATION:Room 1",
        "DTSTART:20261220T090000Z",
        "DTEND:20261220T100000Z",
        "RRULE:FREQ=DAILY;COUNT=5",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:daily",
        "RECURRENCE-ID:20261221T090000Z",
        "SUMMARY:Moved",
        "DTSTART:20261221T150000Z",
        "DTEND:20261221T160000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:daily",
        "RECURRENCE-ID:20261223T090000Z",
        "DTSTART:20270105T090000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:daily",
        "RECURRENCE-ID:20261224T090000Z",
        "STATUS:CANCELLED",
        "DTSTART:20261224T090000Z",
        "END:VEVENT",
        "",
    ];

    #[test]
    fn recurrence_id_moves_one_instance() -> TestResult {
        let december = window(
            &DAILY_WITH_OVERRIDES,
            utc(2026, 12, 20, 0, 0),
            utc(2026, 12, 31, 0, 0),
        )?;
        assert_eq!(
            titled(&december),
            [
                (utc(2026, 12, 20, 9, 0), "Daily"),
                (utc(2026, 12, 21, 15, 0), "Moved"),
                (utc(2026, 12, 22, 9, 0), "Daily"),
            ]
        );
        let moved = december.events.get(1);
        assert_eq!(moved.map(|e| e.end_ms), Some(utc(2026, 12, 21, 16, 0)));
        assert_eq!(moved.and_then(|e| e.location.as_deref()), Some("Room 1"));
        let january = window(
            &DAILY_WITH_OVERRIDES,
            utc(2027, 1, 1, 0, 0),
            utc(2027, 1, 10, 0, 0),
        )?;
        let event = january.events.first();
        assert_eq!(january.events.len(), 1);
        assert_eq!(event.map(|e| e.title.as_str()), Some("Daily"));
        assert_eq!(
            event.map(|e| (e.start_ms, e.end_ms)),
            Some((utc(2027, 1, 5, 9, 0), utc(2027, 1, 5, 10, 0)))
        );
        Ok(())
    }

    #[test]
    fn cancelled_events_are_skipped() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:gone",
                "SUMMARY:Gone",
                "STATUS:CANCELLED",
                "DTSTART:20261222T090000Z",
                "RRULE:FREQ=DAILY",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:gone",
                "RECURRENCE-ID:20261223T090000Z",
                "SUMMARY:Override of a cancelled series",
                "DTSTART:20261223T090000Z",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:kept",
                "SUMMARY:Kept",
                "DTSTART:20261222T120000Z",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 31, 0, 0),
        )?;
        assert_eq!(titled(&calendar), [(utc(2026, 12, 22, 12, 0), "Kept")]);
        Ok(())
    }

    #[test]
    fn monthly_last_friday_and_last_weekday() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:fri",
                "SUMMARY:Friday",
                "DTSTART:20260130T180000Z",
                "RRULE:FREQ=MONTHLY;BYDAY=-1FR",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:weekday",
                "SUMMARY:Weekday",
                "DTSTART:20260130T170000Z",
                "RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
                "END:VEVENT",
            ],
            utc(2026, 1, 1, 0, 0),
            utc(2026, 6, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 1, 30, 17, 0), "Weekday"),
                (utc(2026, 1, 30, 18, 0), "Friday"),
                (utc(2026, 2, 27, 17, 0), "Weekday"),
                (utc(2026, 2, 27, 18, 0), "Friday"),
                (utc(2026, 3, 27, 18, 0), "Friday"),
                (utc(2026, 3, 31, 17, 0), "Weekday"),
                (utc(2026, 4, 24, 18, 0), "Friday"),
                (utc(2026, 4, 30, 17, 0), "Weekday"),
                (utc(2026, 5, 29, 17, 0), "Weekday"),
                (utc(2026, 5, 29, 18, 0), "Friday"),
            ]
        );
        Ok(())
    }

    #[test]
    fn monthly_every_monday_and_weekly_interval() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:mon",
                "SUMMARY:Monday",
                "DTSTART:20261207T070000Z",
                "RRULE:FREQ=MONTHLY;BYDAY=MO",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:gym",
                "SUMMARY:Gym",
                "DTSTART:20261130T080000Z",
                "RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,FR;COUNT=5",
                "END:VEVENT",
            ],
            utc(2026, 11, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 11, 30, 8, 0), "Gym"),
                (utc(2026, 12, 2, 8, 0), "Gym"),
                (utc(2026, 12, 4, 8, 0), "Gym"),
                (utc(2026, 12, 7, 7, 0), "Monday"),
                (utc(2026, 12, 14, 7, 0), "Monday"),
                (utc(2026, 12, 14, 8, 0), "Gym"),
                (utc(2026, 12, 16, 8, 0), "Gym"),
                (utc(2026, 12, 21, 7, 0), "Monday"),
                (utc(2026, 12, 28, 7, 0), "Monday"),
            ]
        );
        Ok(())
    }

    #[test]
    fn yearly_birthday_and_leap_day() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:birthday",
                "SUMMARY:Birthday",
                "DTSTART;VALUE=DATE:19900612",
                "DTEND;VALUE=DATE:19900613",
                "RRULE:FREQ=YEARLY",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:leap",
                "SUMMARY:Leap",
                "DTSTART;VALUE=DATE:20240229",
                "RRULE:FREQ=YEARLY",
                "END:VEVENT",
            ],
            utc(2026, 1, 1, 0, 0),
            utc(2033, 1, 1, 0, 0),
        )?;
        let leap: Vec<i64> = calendar
            .events
            .iter()
            .filter(|e| e.title == "Leap")
            .map(|e| e.start_ms)
            .collect();
        assert_eq!(leap, [utc(2028, 2, 28, 21, 0), utc(2032, 2, 28, 21, 0)]);
        let birthdays: Vec<(i64, i64, bool)> = calendar
            .events
            .iter()
            .filter(|e| e.title == "Birthday")
            .map(|e| (e.start_ms, e.end_ms, e.all_day))
            .collect();
        assert_eq!(birthdays.len(), 7);
        assert_eq!(
            birthdays.first(),
            Some(&(utc(2026, 6, 11, 21, 0), utc(2026, 6, 12, 21, 0), true))
        );
        Ok(())
    }

    #[test]
    fn month_day_31_skips_short_months() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:By day",
                "DTSTART:20260131T120000Z",
                "RRULE:FREQ=MONTHLY;BYMONTHDAY=31",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:b",
                "SUMMARY:Plain",
                "DTSTART:20260131T130000Z",
                "RRULE:FREQ=MONTHLY",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:c",
                "SUMMARY:Last",
                "DTSTART:20260131T140000Z",
                "RRULE:FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3",
                "END:VEVENT",
            ],
            utc(2026, 1, 1, 0, 0),
            utc(2026, 8, 1, 0, 0),
        )?;
        let days = |title: &str| -> Vec<i64> {
            calendar
                .events
                .iter()
                .filter(|e| e.title == title)
                .map(|e| e.start_ms)
                .collect()
        };
        let thirty_firsts = [(1, 31), (3, 31), (5, 31), (7, 31)];
        assert_eq!(
            days("By day"),
            thirty_firsts.map(|(m, d)| utc(2026, m, d, 12, 0))
        );
        assert_eq!(
            days("Plain"),
            thirty_firsts.map(|(m, d)| utc(2026, m, d, 13, 0))
        );
        assert_eq!(
            days("Last"),
            [
                utc(2026, 1, 31, 14, 0),
                utc(2026, 2, 28, 14, 0),
                utc(2026, 3, 31, 14, 0)
            ]
        );
        Ok(())
    }

    #[test]
    fn window_filters_and_sorts() -> TestResult {
        let event = |uid: &'static str, start: &'static str, end: &'static str| {
            ["BEGIN:VEVENT", uid, start, end, "END:VEVENT"]
        };
        let mut lines = Vec::new();
        lines.extend(event(
            "SUMMARY:Beta",
            "DTSTART:20261222T100000Z",
            "DTEND:20261222T110000Z",
        ));
        lines.extend(event(
            "SUMMARY:Alpha",
            "DTSTART:20261222T100000Z",
            "DTEND:20261222T103000Z",
        ));
        lines.extend(event(
            "SUMMARY:Before",
            "DTSTART:20261221T100000Z",
            "DTEND:20261222T000000Z",
        ));
        lines.extend(event(
            "SUMMARY:Across",
            "DTSTART:20261221T230000Z",
            "DTEND:20261222T010000Z",
        ));
        lines.extend(event(
            "SUMMARY:After",
            "DTSTART:20261223T000000Z",
            "DTEND:20261223T010000Z",
        ));
        lines.extend(event(
            "SUMMARY:Zero",
            "DTSTART:20261222T000000Z",
            "X-NONE:1",
        ));
        let calendar = window(&lines, utc(2026, 12, 22, 0, 0), utc(2026, 12, 23, 0, 0))?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 12, 21, 23, 0), "Across"),
                (utc(2026, 12, 22, 0, 0), "Zero"),
                (utc(2026, 12, 22, 10, 0), "Alpha"),
                (utc(2026, 12, 22, 10, 0), "Beta"),
            ]
        );
        Ok(())
    }

    #[test]
    fn at_most_500_events() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:a",
                "SUMMARY:Every day",
                "DTSTART:20200101T090000Z",
                "RRULE:FREQ=DAILY",
                "END:VEVENT",
            ],
            utc(2020, 1, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(calendar.events.len(), ROOM.most);
        assert_eq!(
            calendar.events.last().map(|e| e.start_ms),
            Some(utc(2020, 1, 1, 9, 0) + 499 * DAY_SECS * 1000)
        );
        Ok(())
    }

    /// KD-627: a calendar with many events a day lost the ones still to come,
    /// and Month said that there was nothing else this month.
    #[test]
    fn a_full_calendar_loses_what_is_over_first() -> TestResult {
        let (from, to) = (utc(2026, 12, 1, 0, 0), utc(2026, 12, 31, 0, 0));
        // One that takes the whole month, and one an hour, 720 in all.
        let mut lines = vec![
            "BEGIN:VEVENT".to_owned(),
            "UID:trip".to_owned(),
            "DTSTART:20261201T000000Z".to_owned(),
            "DTEND:20261231T000000Z".to_owned(),
            "END:VEVENT".to_owned(),
        ];
        for hour in 0..24 {
            lines.extend([
                "BEGIN:VEVENT".to_owned(),
                format!("UID:shift-{hour}"),
                format!("DTSTART:20261201T{hour:02}0000Z"),
                format!("DTEND:20261201T{hour:02}5900Z"),
                "RRULE:FREQ=DAILY".to_owned(),
                "END:VEVENT".to_owned(),
            ]);
        }
        let text = feed(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        let kept = |most, now_ms| {
            parse(&text, &TestZones, from, to, Room { most, now_ms })
                .map(|calendar| (calendar.events.len(), starts(&calendar)))
        };
        // The 21st at noon: 228 shifts to come, the one that starts now
        // among them. The trip isn't over, though it began first of all.
        let now = utc(2026, 12, 21, 12, 0);
        let hour = DAY_SECS * 1000 / 24;
        let (count, times) = kept(300, now)?;
        assert_eq!(count, 300);
        assert_eq!(times.first(), Some(&from), "the trip");
        assert_eq!(
            times.get(1),
            Some(&(now - 71 * hour)),
            "the latest past ones"
        );
        assert_eq!(times.last(), Some(&(to - hour)), "the month's last one");
        // Not even room for what is to come: the nearest stay.
        let (count, times) = kept(100, now)?;
        assert_eq!(count, 100);
        assert_eq!(times.get(1), Some(&now));
        assert_eq!(times.last(), Some(&(now + 98 * hour)));
        // Enough room: all of it.
        assert_eq!(kept(721, now)?.0, 721);
        Ok(())
    }

    #[test]
    fn text_without_a_calendar_is_an_error() {
        let window = (utc(2026, 1, 1, 0, 0), utc(2027, 1, 1, 0, 0));
        for text in ["", "<html>Not found</html>", "BEGIN:VEVENT\r\nEND:VEVENT"] {
            assert!(matches!(
                parse(text, &TestZones, window.0, window.1, ROOM),
                Err(Error::NotCalendar)
            ));
        }
    }

    #[test]
    fn nested_and_unknown_components_are_ignored() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VTODO",
                "UID:todo",
                "SUMMARY:Todo",
                "DTSTART:20261222T090000Z",
                "END:VTODO",
                "BEGIN:VEVENT",
                "UID:party",
                "SUMMARY:Party",
                "DESCRIPTION:Real",
                "DTSTART:20261222T180000Z",
                "BEGIN:VALARM",
                "ACTION:DISPLAY",
                "DESCRIPTION:Reminder",
                "TRIGGER:-PT15M",
                "BEGIN:X-INNER",
                "SUMMARY:Deeper",
                "END:X-INNER",
                "END:VALARM",
                "LOCATION:Home",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        let found: Vec<(&str, Option<&str>, Option<&str>)> = calendar
            .events
            .iter()
            .map(|e| {
                (
                    e.title.as_str(),
                    e.description.as_deref(),
                    e.location.as_deref(),
                )
            })
            .collect();
        assert_eq!(found, [("Party", Some("Real"), Some("Home"))]);
        Ok(())
    }

    #[test]
    fn rdate_adds_and_unknown_freq_is_one_instance() -> TestResult {
        let calendar = window(
            &[
                "BEGIN:VEVENT",
                "UID:r",
                "SUMMARY:Extra",
                "DTSTART:20261201T090000Z",
                "RDATE:20261205T090000Z,20261210T090000Z",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:h",
                "SUMMARY:Hourly",
                "DTSTART:20261201T100000Z",
                "RRULE:FREQ=HOURLY;COUNT=5",
                "END:VEVENT",
            ],
            utc(2026, 12, 1, 0, 0),
            utc(2027, 1, 1, 0, 0),
        )?;
        assert_eq!(
            titled(&calendar),
            [
                (utc(2026, 12, 1, 9, 0), "Extra"),
                (utc(2026, 12, 1, 10, 0), "Hourly"),
                (utc(2026, 12, 5, 9, 0), "Extra"),
                (utc(2026, 12, 10, 9, 0), "Extra"),
            ]
        );
        Ok(())
    }

    #[test]
    fn reads_the_call_and_who_was_asked() -> TestResult {
        let calendar = window(
            &[
                "X-WR-CALNAME:mara@fieldnote.example",
                "BEGIN:VEVENT",
                "UID:call",
                "SUMMARY:Call with Alex Morgan",
                "DTSTART:20261222T200000Z",
                "DTEND:20261222T210000Z",
                "X-GOOGLE-CONFERENCE:https://meet.google.com/abc-defg-hij",
                "ATTENDEE;CUTYPE=INDIVIDUAL;PARTSTAT=ACCEPTED;CN=Alex Morgan:mailto:alex@fieldnote.example",
                "ATTENDEE;CN=\"Chen, Sarah\";PARTSTAT=TENTATIVE:mailto:sarah@fieldnote.example",
                "ATTENDEE;PARTSTAT=ACCEPTED;CN=mara@fieldnote.example:mailto:mara@fieldnote.example",
                "ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:daniel@fieldnote.example",
                "ATTENDEE;PARTSTAT=declined;CN=:MAILTO:jo@fieldnote.example",
                "ATTENDEE;CUTYPE=RESOURCE;CN=Room 4:mailto:room@fieldnote.example",
                "END:VEVENT",
            ],
            utc(2026, 12, 22, 0, 0),
            utc(2026, 12, 23, 0, 0),
        )?;
        let event = calendar.events.first();
        assert_eq!(
            event.and_then(|event| event.conference.as_deref()),
            Some("https://meet.google.com/abc-defg-hij")
        );
        let guests: Vec<(&str, Reply)> = event
            .iter()
            .flat_map(|event| &event.guests)
            .map(|guest| (guest.name.as_str(), guest.reply))
            .collect();
        assert_eq!(
            guests,
            [
                ("Alex Morgan", Reply::Yes),
                ("Chen, Sarah", Reply::Maybe),
                ("daniel", Reply::None),
                ("jo", Reply::No),
            ]
        );
        Ok(())
    }

    #[test]
    fn offsets_parse() {
        assert_eq!(parse_offset("+0100"), Some(3600));
        assert_eq!(parse_offset("-0500"), Some(-18_000));
        assert_eq!(parse_offset("+0530"), Some(19_800));
        assert_eq!(parse_offset("+05"), None);
    }
}
