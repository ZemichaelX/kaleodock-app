//! The calendar link (Figma 478:30087) behind the calendar widgets
//! (Next event 196:426, Calendar - Today, Week agenda, Join meeting) and
//! the Island's Next event (728:113206): a read-only iCal address the user
//! pastes. It stays on this PC, in its own file beside
//! the settings, and is never written to the log. While one is set and
//! something shows it ([`needed`]), the calendar is read every 15 minutes,
//! through Windows' own HTTP stack, and every page hears the events of the
//! next week. A read that fails waits longer each time, as every online
//! widget does (`kaleo_core::online::poll`), and one that found no network
//! is tried again once there is one. The Month widget (196:3269) asks for
//! the month's, their names and times only. Once nothing shows it, nothing
//! is read and the events are forgotten; the link stays until the user
//! removes it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::Thread;
use std::time::Duration;

use kaleo_core::ical;
use kaleo_core::online::answer::{Answer, Outcome, sort};
use kaleo_core::online::kept_link::{Kept, KeptLink, Left, Linked};
use kaleo_core::online::meeting;
use kaleo_core::online::poll::{Health, Timetable};
use kaleo_core::online::windows as net;
use kaleo_core::outside;
use kaleo_core::widgets::{PlacedWidget, WidgetKind, WidgetSize};
use kaleo_core::win::network::NetworkWatch;
use kaleo_core::win::zones::WindowsZones;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{
    AgendaChanged, AgendaEvent, AgendaGuest, AgendaReply, AgendaView, LinkAnswer, LinkLeft,
};

const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);
/// How often a set calendar is read, as the Figma connect card says.
const EVERY_MS: i64 = 15 * 60_000;
/// The events kept: from a day back to a week ahead.
const BACK_MS: i64 = 24 * 3_600_000;
const AHEAD_MS: i64 = 8 * 24 * 3_600_000;
/// The events kept for the Month widget: from the month's first day at the
/// latest to two weeks past its last.
const MONTH_BACK_MS: i64 = 32 * 24 * 3_600_000;
const MONTH_AHEAD_MS: i64 = 46 * 24 * 3_600_000;
/// The most events kept of the week, and of the month's eleven weeks: 25 a
/// day there. The Month widget counts to the second one too (`MOST` in
/// src/widgets/local/month.ts).
const WEEK_MOST: usize = 500;
const MONTH_MOST: usize = 2000;
/// The pages get no more of the week than this many.
const SENT: usize = 200;

/// What can show the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// A widget ([`shown_by`]), on the desktop or in the dock.
    Widgets = 1,
    /// The Island's Next event (lane 4 says when).
    Island = 2,
    /// The Smart moment "Focus when a meeting starts" (lane 4 says when).
    Moments = 4,
}

struct State {
    linked: Linked,
    /// Who shows it, one bit for each [`For`].
    needs: u8,
    name: Option<String>,
    events: Vec<ical::Event>,
    /// The weeks around now, for the Month widget: names and times only.
    month: Vec<AgendaEvent>,
    updated_ms: i64,
    /// When it is read next, and how the last read went.
    table: Timetable,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
/// Rung once the link's file was looked at.
static LOADED: Condvar = Condvar::new();
/// Longer than [`KeptLink::load`] takes at most.
const LOADS_WITHIN: Duration = Duration::from_secs(10);
static APP: OnceLock<AppHandle> = OnceLock::new();
static READER: OnceLock<Thread> = OnceLock::new();

fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| {
            let kept = KeptLink::in_dir(taskbar_guard::paths::data_dir());
            Mutex::new(State::new(Linked::new(kept)))
        })
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// As [`state`], once the link's file was looked at: until then nobody can
/// say whether there is a calendar. That can take seconds, so never on the
/// UI thread.
fn loaded_state() -> MutexGuard<'static, State> {
    LOADED
        .wait_timeout_while(state(), LOADS_WITHIN, |state| !state.linked.is_loaded())
        .unwrap_or_else(PoisonError::into_inner)
        .0
}

/// Looks at the link's file, which another program may hold for a while,
/// and tells whoever asked meanwhile. The state is free all that time.
fn load() {
    let kept = state().linked.kept();
    let found = kept.load();
    if found.1 == Some(Left::Unread) {
        crate::not_read::tell(crate::not_read::File::Calendar);
    }
    let view = {
        let mut state = state();
        state.linked.loaded(found);
        view(&state)
    };
    LOADED.notify_all();
    tell(view);
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// The link as Windows can fetch it: `webcal://` is `https://`. Anything
/// but an https address is refused, so a secret link never goes out plain.
pub fn normalise(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = text
        .strip_prefix("webcal://")
        .or_else(|| text.strip_prefix("webcals://"))
        .or_else(|| text.strip_prefix("https://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !rest.contains(char::is_whitespace)).then(|| format!("https://{rest}"))
}

/// What one reading of the calendar gave.
struct Read {
    name: Option<String>,
    week: Vec<ical::Event>,
    month: Vec<AgendaEvent>,
}

/// How asking for the calendar ended. The link is all there is to a sign-in
/// here: a server that knows it no longer, or lets nobody in with it, has no
/// such calendar any more.
fn ended(answer: Option<&Answer>, now: i64) -> Outcome {
    match sort(answer, now) {
        Outcome::SignedOut => Outcome::Missing,
        Outcome::Refused
            if answer.is_some_and(|answer| matches!(answer.status, 403 | 404 | 410)) =>
        {
            Outcome::Missing
        }
        // Never asked "changed since?", so there is nothing to be the same as.
        Outcome::Same => Outcome::Refused,
        other => other,
    }
}

/// Reads the calendar at `link` and keeps the next week of it, and the
/// month around it; or how that failed.
fn fetch(link: &str) -> Result<Read, Outcome> {
    ask(link)
        .map_err(|(outcome, _)| outcome)
        .and_then(|answer| events_in(&answer))
}

/// What the server at `link` sent, or how that failed, with its status.
fn ask(link: &str) -> Result<Answer, (Outcome, Option<u16>)> {
    let answer = net::calendar(link, USER_AGENT);
    match (ended(answer.as_ref(), now_ms()), answer) {
        (Outcome::Fresh, Some(answer)) => Ok(answer),
        (outcome, answer) => {
            let status = answer.map(|answer| answer.status);
            warn!(?outcome, ?status, "calendar: not read");
            Err((outcome, status))
        }
    }
}

/// The calendar in what the server sent.
fn events_in(response: &Answer) -> Result<Read, Outcome> {
    let now = now_ms();
    let zones = WindowsZones::default();
    let within = |back, ahead, most| {
        let room = ical::Room { most, now_ms: now };
        ical::parse(&response.body, &zones, now - back, now + ahead, room)
    };
    let read = within(BACK_MS, AHEAD_MS, WEEK_MOST).and_then(|week| {
        let month = within(MONTH_BACK_MS, MONTH_AHEAD_MS, MONTH_MOST)?.events;
        Ok((week, month.into_iter().map(name_and_times).collect()))
    });
    match read {
        Ok((week, month)) => {
            info!(events = week.events.len(), "calendar: read");
            Ok(Read {
                name: week.name,
                week: week.events,
                month,
            })
        }
        Err(err) => {
            warn!(%err, "calendar: the answer didn't read");
            Err(Outcome::Refused)
        }
    }
}

/// All the Month widget needs of an event.
#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
fn name_and_times(event: ical::Event) -> AgendaEvent {
    AgendaEvent {
        title: event.title,
        start_ms: event.start_ms as f64,
        end_ms: event.end_ms as f64,
        all_day: event.all_day,
        location: None,
        notes: None,
        link: None,
        guests: Vec::new(),
    }
}

/// Starts the reader if a calendar is set. Called once at start-up.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let spawned = std::thread::Builder::new()
        .name("calendar".into())
        .spawn(reader);
    match spawned {
        Ok(handle) => {
            let _ = READER.set(handle.thread().clone());
        }
        Err(err) => {
            warn!(%err, "calendar: no thread");
            load();
        }
    }
}

/// Whether one of these widgets shows the user's events. Do Not Disturb has
/// "until the event ends" at M and L.
pub fn shown_by(items: &[PlacedWidget]) -> bool {
    items.iter().any(|item| match item.kind {
        WidgetKind::NextEvent
        | WidgetKind::CalendarToday
        | WidgetKind::WeekAgenda
        | WidgetKind::JoinMeeting
        | WidgetKind::Month => true,
        WidgetKind::DoNotDisturb => item.size != WidgetSize::S,
        _ => false,
    })
}

/// `who` shows the calendar from now on, or no longer. The first one has it
/// read at once; after the last one its events are forgotten.
pub fn needed(who: For, yes: bool) {
    let told = {
        let mut state = state();
        if !state.need(who, yes) {
            return;
        }
        state.linked.link().is_some().then(|| view(&state))
    };
    let Some(view) = told else {
        return;
    };
    info!(?who, yes, "calendar: who shows it changed");
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
    tell(view);
}

impl State {
    fn new(linked: Linked) -> Self {
        Self {
            linked,
            needs: 0,
            name: None,
            events: Vec::new(),
            month: Vec::new(),
            updated_ms: 0,
            table: Timetable::new(EVERY_MS),
        }
    }

    /// Forgets what was read, not the link or who shows it.
    fn forget(&mut self) {
        self.name = None;
        self.events = Vec::new();
        self.month = Vec::new();
        self.updated_ms = 0;
        self.table.reset();
    }

    /// Notes who shows it. True when that starts or ends the reading.
    fn need(&mut self, who: For, yes: bool) -> bool {
        let before = self.needs;
        if yes {
            self.needs |= who as u8;
        } else {
            self.needs &= !(who as u8);
        }
        let turned = (before == 0) != (self.needs == 0);
        if turned && self.needs == 0 {
            self.forget();
        }
        turned
    }

    /// The link to read next and how long from now; none while there is
    /// nothing to read or nobody to show it.
    fn due(&self, now: i64) -> Option<(&str, i64)> {
        let link = self.linked.link().filter(|_| self.needs != 0)?;
        let wait = if self.table.due(now) {
            0
        } else {
            self.table.next_ms() - now
        };
        Some((link, wait))
    }

    /// The last read failed; the events are the ones read before.
    fn failed(&self) -> bool {
        !matches!(self.table.health(), Health::Waiting | Health::Good)
    }
}

/// Looks at the link's file, then sleeps until the next read is due, reads,
/// tells the pages, again. A change of link, or of who shows it, wakes it at
/// once, and so does the network if that was what it waited for.
fn reader() {
    load();
    // From the first read on: without a calendar nothing here listens.
    let mut network = None;
    loop {
        let due = state()
            .due(now_ms())
            .map(|(link, wait)| (link.to_owned(), wait));
        let Some((link, wait)) = due else {
            std::thread::park();
            continue;
        };
        if wait > 0 {
            std::thread::park_timeout(Duration::from_millis(wait.unsigned_abs()));
            continue;
        }
        network.get_or_insert_with(|| NetworkWatch::new(Arc::new(network_changed)));
        let read = fetch(&link);
        let now = now_ms();
        let mut state = state();
        // The link changed while this one was being read, or nothing shows
        // it any more.
        if state.due(now).is_none_or(|(now, _)| now != link) {
            continue;
        }
        keep(&mut state, read, now);
        let view = view(&state);
        drop(state);
        tell(view);
    }
}

/// The PC is in another time zone: an all-day event is another stretch of
/// time there.
pub fn zone_changed() {
    state().table.read_again();
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
}

/// Windows' thread: a connection came or went.
fn network_changed() {
    if !net::is_connected() {
        return;
    }
    state().table.back_online();
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
}

fn keep(state: &mut State, read: Result<Read, Outcome>, now: i64) {
    match read {
        Ok(read) => {
            state.name = read.name;
            state.events = read.week;
            state.month = read.month;
            state.updated_ms = now;
            state.table.note(Outcome::Fresh, now);
        }
        // The last week read stays: an offline PC still shows its day.
        Err(outcome) => state.table.note(outcome, now),
    }
}

fn tell(view: AgendaView) {
    crate::moments::calendar_changed();
    if let Some(app) = APP.get()
        && let Err(err) = AgendaChanged(view).emit(app)
    {
        warn!(%err, "calendar: pages not told");
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
fn view(state: &State) -> AgendaView {
    let now = now_ms();
    AgendaView {
        connected: state.linked.link().is_some(),
        link_left: link_left(state),
        name: state.name.clone(),
        updated_ms: state.updated_ms as f64,
        failed: state.failed(),
        health: Some(state.table.health().into()),
        next_ms: Some(state.table.next_ms() as f64),
        clock_wrong: Some(crate::online::clock_wrong()),
        events: state
            .events
            .iter()
            .filter(|event| event.end_ms.max(event.start_ms) >= now - BACK_MS)
            .take(SENT)
            .map(|event| AgendaEvent {
                title: event.title.clone(),
                start_ms: event.start_ms as f64,
                end_ms: event.end_ms as f64,
                all_day: event.all_day,
                location: event.location.clone().map(outside::words),
                notes: event.description.clone().map(outside::words),
                link: meeting::link(event),
                guests: event.guests.iter().map(guest).collect(),
            })
            .collect(),
    }
}

fn link_left(state: &State) -> Option<LinkLeft> {
    // Not looked at yet: as little is known then.
    let unread = (!state.linked.is_loaded()).then_some(Left::Unread);
    state.linked.left().or(unread).map(|left| match left {
        Left::Unused => LinkLeft::Unused,
        Left::Returns => LinkLeft::Returns,
        Left::Unread => LinkLeft::Unread,
    })
}

fn guest(guest: &ical::Guest) -> AgendaGuest {
    AgendaGuest {
        name: guest.name.clone(),
        reply: match guest.reply {
            ical::Reply::Yes => AgendaReply::Yes,
            ical::Reply::Maybe => AgendaReply::Maybe,
            ical::Reply::No => AgendaReply::No,
            ical::Reply::None => AgendaReply::None,
        },
    }
}

/// The calendar as it stands. For any thread: at the start, before the
/// link's file was looked at, it says that the link is unread, and
/// `AgendaChanged` follows.
#[allow(dead_code, reason = "lane 4's moments and Settings call it")]
pub fn read() -> AgendaView {
    view(&state())
}

/// As [`read`], for a page that (re)loads: waits until the link's file was
/// looked at, so never on the UI thread.
pub fn read_loaded() -> AgendaView {
    view(&loaded_state())
}

/// The events around this month, their names and times and no more. Waits
/// as [`read_loaded`] does.
#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
pub fn month() -> AgendaView {
    let state = loaded_state();
    AgendaView {
        connected: state.linked.link().is_some(),
        link_left: link_left(&state),
        name: state.name.clone(),
        updated_ms: state.updated_ms as f64,
        failed: state.failed(),
        health: Some(state.table.health().into()),
        next_ms: Some(state.table.next_ms() as f64),
        clock_wrong: Some(crate::online::clock_wrong()),
        events: state.month.clone(),
    }
}

/// Why a pasted link isn't kept. A server that is down or asked too often
/// says nothing about the link, so nobody is sent to look for another one.
fn not_kept(outcome: Outcome, status: Option<u16>) -> LinkAnswer {
    match outcome {
        Outcome::Offline => LinkAnswer::NotReached,
        Outcome::Limited(_) => LinkAnswer::Busy,
        _ if status.is_some_and(|status| status >= 500) => LinkAnswer::Busy,
        _ => LinkAnswer::NotLoaded,
    }
}

/// Reads the calendar at `link` and, if it is one, keeps the link and tells
/// the pages. Otherwise nothing changes.
pub fn connect(link: &str) -> LinkAnswer {
    let Some(link) = normalise(link) else {
        return LinkAnswer::NotLoaded;
    };
    let asked = loaded_state().linked.ask();
    let answer = match ask(&link) {
        Ok(answer) => answer,
        Err((outcome, status)) => return not_kept(outcome, status),
    };
    let Ok(read) = events_in(&answer) else {
        return LinkAnswer::NotLoaded;
    };
    let view = {
        let mut state = state();
        match state.linked.keep(asked, link) {
            Kept::Saved => {}
            Kept::NotSaved(err) => {
                warn!(%err, "calendar: link not saved");
                return LinkAnswer::NotSaved;
            }
            Kept::Overtaken => {
                info!("calendar: removed or changed while this one was read");
                return LinkAnswer::Overtaken;
            }
        }
        keep(&mut state, Ok(read), now_ms());
        view(&state)
    };
    info!("calendar: connected");
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
    tell(view);
    LinkAnswer::Connected
}

/// Forgets the link and the events read with it. If the link can't be
/// deleted, the pages hear that ([`AgendaView::link_left`]).
pub fn remove() {
    let view = {
        let mut state = loaded_state();
        state.linked.remove();
        info!(left = ?state.linked.left(), "calendar: removed");
        state.forget();
        view(&state)
    };
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
    tell(view);
}

#[cfg(test)]
mod tests {
    use kaleo_core::widgets::{PlacedWidget, WidgetKind, WidgetSize};

    use super::{
        Answer, EVERY_MS, For, KeptLink, Left, LinkAnswer, LinkLeft, Linked, Outcome, Read, State,
        ended, keep, normalise, not_kept, shown_by, view,
    };
    use crate::online::OnlineHealth;

    /// None of these tests writes the link's file.
    fn state(link: Option<&str>, left: Option<Left>) -> State {
        let mut linked = Linked::new(KeptLink::in_dir("nowhere".into()));
        linked.loaded((link.map(str::to_owned), left));
        State::new(linked)
    }

    fn connected() -> State {
        state(Some("https://example.com/a.ics"), None)
    }

    fn read() -> Read {
        Read {
            name: Some("Fieldnote".into()),
            week: Vec::new(),
            month: Vec::new(),
        }
    }

    #[test]
    fn nothing_is_read_while_nothing_shows_it() {
        let mut state = connected();
        assert_eq!(state.due(0), None);
        assert!(state.need(For::Widgets, true));
        assert_eq!(state.due(0), Some(("https://example.com/a.ics", 0)));
        keep(&mut state, Ok(read()), 1_000);
        assert_eq!(state.due(1_000).map(|(_, wait)| wait), Some(EVERY_MS));
        // The last widget goes: the events too, the link stays.
        assert!(state.need(For::Widgets, false));
        assert_eq!(state.due(i64::MAX), None);
        assert_eq!((state.updated_ms, &state.name), (0, &None));
        assert!(state.linked.link().is_some());
        // Back again: read at once, not when the old wait ends.
        assert!(state.need(For::Widgets, true));
        assert_eq!(state.due(2_000).map(|(_, wait)| wait), Some(0));
    }

    #[test]
    fn a_calendar_that_fails_waits_longer_and_keeps_its_events() {
        const MINUTE: i64 = 60_000;
        let mut state = connected();
        state.need(For::Widgets, true);
        keep(&mut state, Ok(read()), MINUTE);
        let mut waits = Vec::new();
        for _ in 0..7 {
            keep(&mut state, Err(Outcome::Refused), MINUTE);
            waits.push(state.due(MINUTE).map_or(0, |(_, wait)| wait) / 1000);
        }
        assert_eq!(waits, [225, 225, 240, 480, 960, 1920, 3600]);
        let seen = view(&state);
        assert!(seen.failed);
        assert_eq!(seen.health, Some(OnlineHealth::Refused));
        assert_eq!(state.name.as_deref(), Some("Fieldnote"));
        assert_eq!(state.updated_ms, MINUTE, "as old as it is");
        // The network coming back ends a wait for the network, no other.
        state.table.back_online();
        assert!(state.due(MINUTE).is_some_and(|(_, wait)| wait > 0));
        keep(&mut state, Err(Outcome::Offline), MINUTE);
        state.table.back_online();
        assert_eq!(state.due(MINUTE).map(|(_, wait)| wait), Some(0));
    }

    #[test]
    fn a_clock_put_back_holds_no_read_up() {
        let mut state = connected();
        state.need(For::Widgets, true);
        keep(&mut state, Ok(read()), 100 * EVERY_MS);
        assert_eq!(state.due(EVERY_MS).map(|(_, wait)| wait), Some(0));
    }

    #[test]
    fn a_link_the_server_no_longer_knows_is_missing() {
        let end = |status| {
            ended(
                Some(&Answer {
                    status,
                    ..Answer::default()
                }),
                0,
            )
        };
        assert_eq!(end(200), Outcome::Fresh);
        for status in [401, 403, 404, 410] {
            assert_eq!(end(status), Outcome::Missing, "{status}");
        }
        for status in [302, 304, 500, 503, 508] {
            assert_eq!(end(status), Outcome::Refused, "{status}");
        }
        assert_eq!(end(429), Outcome::Limited(None));
        assert_eq!(ended(None, 0), Outcome::Offline);
    }

    /// GitHub's own file server said 503 once, and the widget told to check
    /// the link.
    #[test]
    fn a_server_that_is_down_says_nothing_against_the_link() {
        let said = |status| {
            let answer = Answer {
                status,
                ..Answer::default()
            };
            not_kept(ended(Some(&answer), 0), Some(status))
        };
        for status in [429, 500, 502, 503, 504] {
            assert_eq!(said(status), LinkAnswer::Busy, "{status}");
        }
        for status in [302, 400, 401, 403, 404, 410] {
            assert_eq!(said(status), LinkAnswer::NotLoaded, "{status}");
        }
        assert_eq!(not_kept(ended(None, 0), None), LinkAnswer::NotReached);
    }

    #[test]
    fn a_link_left_is_said_until_a_new_one_is_set() {
        let mut state = state(None, Some(Left::Unused));
        assert!(state.need(For::Widgets, true));
        assert_eq!(state.due(0), None);
        assert!(state.need(For::Widgets, false));
        assert_eq!(state.linked.left(), Some(Left::Unused));
        assert_eq!(view(&state).link_left, Some(LinkLeft::Unused));
    }

    #[test]
    fn it_is_read_until_the_last_one_goes() {
        let mut state = connected();
        assert!(state.need(For::Island, true));
        assert!(!state.need(For::Widgets, true));
        assert!(!state.need(For::Widgets, true));
        assert!(!state.need(For::Island, false));
        assert!(state.due(0).is_some());
        assert!(!state.need(For::Moments, false));
        assert!(state.need(For::Widgets, false));
        assert_eq!(state.due(0), None);
    }

    #[test]
    fn the_calendar_s_widgets_show_it() {
        let widget = |kind, size| PlacedWidget {
            id: 1,
            kind,
            size,
            x: 0,
            y: 0,
        };
        for kind in [WidgetKind::NextEvent, WidgetKind::Month] {
            assert!(shown_by(&[widget(kind, WidgetSize::S)]));
        }
        assert!(shown_by(&[widget(WidgetKind::DoNotDisturb, WidgetSize::M)]));
        assert!(!shown_by(&[widget(
            WidgetKind::DoNotDisturb,
            WidgetSize::S
        )]));
        assert!(!shown_by(&[widget(WidgetKind::Weather, WidgetSize::L)]));
        assert!(!shown_by(&[]));
    }

    #[test]
    fn only_https_links_are_kept() {
        assert_eq!(
            normalise(" webcal://p01-caldav.icloud.com/published/2/abc "),
            Some("https://p01-caldav.icloud.com/published/2/abc".to_owned())
        );
        assert_eq!(
            normalise("https://calendar.google.com/calendar/ical/x/private-y/basic.ics"),
            Some("https://calendar.google.com/calendar/ical/x/private-y/basic.ics".to_owned())
        );
        assert_eq!(normalise("http://example.com/a.ics"), None);
        assert_eq!(normalise("https:///a.ics"), None);
        assert_eq!(normalise("https://a.com/b c.ics"), None);
        assert_eq!(normalise("Design review at 10"), None);
    }
}
