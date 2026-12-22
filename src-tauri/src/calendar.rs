//! The calendar link (Figma 478:30087) behind the calendar widgets
//! (Next event 196:426, Calendar - Today, Week agenda, Join meeting) and
//! the Island's Next event (728:113206): a read-only iCal address the user
//! pastes. It stays on this PC, in its own file beside
//! the settings, and is never written to the log. While one is set the
//! calendar is read every 15 minutes, through Windows' own HTTP stack, and
//! every page hears the events of the next week. The Month widget
//! (196:3269) asks for the month's, their names and times only.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::Thread;
use std::time::Duration;

use kaleo_core::ical;
use kaleo_core::online::meeting;
use kaleo_core::win::{http, zones::WindowsZones};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{AgendaChanged, AgendaEvent, AgendaGuest, AgendaReply, AgendaView};

const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);
/// How often a set calendar is read, as the Figma connect card says.
const EVERY_MS: i64 = 15 * 60_000;
/// After a failed read, sooner.
const RETRY_MS: i64 = 2 * 60_000;
/// The events kept: from a day back to a week ahead.
const BACK_MS: i64 = 24 * 3_600_000;
const AHEAD_MS: i64 = 8 * 24 * 3_600_000;
/// The events kept for the Month widget: from the month's first day at the
/// latest to two weeks past its last.
const MONTH_BACK_MS: i64 = 32 * 24 * 3_600_000;
const MONTH_AHEAD_MS: i64 = 46 * 24 * 3_600_000;
/// The pages get no more than this many.
const SENT: usize = 200;

#[derive(Default)]
struct State {
    link: Option<String>,
    loaded: bool,
    name: Option<String>,
    events: Vec<ical::Event>,
    /// The weeks around now, for the Month widget.
    month: Vec<ical::Event>,
    updated_ms: i64,
    next_ms: i64,
    failed: bool,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();
static READER: OnceLock<Thread> = OnceLock::new();

fn state() -> MutexGuard<'static, State> {
    STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

#[derive(Serialize, Deserialize)]
struct Stored {
    link: String,
}

fn path() -> PathBuf {
    taskbar_guard::paths::data_dir().join("calendar.json")
}

fn load(state: &mut State) {
    if state.loaded {
        return;
    }
    state.loaded = true;
    state.link = std::fs::read(path())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
        .map(|stored| stored.link);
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
    month: Vec<ical::Event>,
}

/// Reads the calendar at `link` and keeps the next week of it, and the
/// month around it.
fn fetch(link: &str) -> Option<Read> {
    let response = match http::get(link, USER_AGENT, None) {
        Ok(response) => response,
        Err(err) => {
            warn!(%err, "calendar: not reached");
            return None;
        }
    };
    if response.status != 200 {
        warn!(status = response.status, "calendar: the server said no");
        return None;
    }
    let now = now_ms();
    let zones = WindowsZones::default();
    let within = |back, ahead| ical::parse(&response.body, &zones, now - back, now + ahead);
    let read = within(BACK_MS, AHEAD_MS)
        .and_then(|week| Ok((week, within(MONTH_BACK_MS, MONTH_AHEAD_MS)?.events)));
    match read {
        Ok((week, month)) => {
            info!(events = week.events.len(), "calendar: read");
            Some(Read {
                name: week.name,
                week: week.events,
                month,
            })
        }
        Err(err) => {
            warn!(%err, "calendar: the answer didn't read");
            None
        }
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
        Err(err) => warn!(%err, "calendar: no thread"),
    }
}

/// Sleeps until the next read is due, reads, tells the pages, again. A
/// change of link wakes it at once.
fn reader() {
    loop {
        let (link, wait) = {
            let mut state = state();
            load(&mut state);
            (state.link.clone(), state.next_ms - now_ms())
        };
        let Some(link) = link else {
            std::thread::park();
            continue;
        };
        if wait > 0 {
            std::thread::park_timeout(Duration::from_millis(wait.unsigned_abs()));
            continue;
        }
        let read = fetch(&link);
        let now = now_ms();
        let mut state = state();
        // The link changed while this one was being read.
        if state.link.as_deref() != Some(link.as_str()) {
            continue;
        }
        keep(&mut state, read, now);
        let view = view(&state);
        drop(state);
        tell(view);
    }
}

fn keep(state: &mut State, read: Option<Read>, now: i64) {
    if let Some(read) = read {
        state.name = read.name;
        state.events = read.week;
        state.month = read.month;
        state.updated_ms = now;
        state.failed = false;
        state.next_ms = now + EVERY_MS;
    } else {
        // The last week read stays: an offline PC still shows its day.
        state.failed = true;
        state.next_ms = now + RETRY_MS;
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
        connected: state.link.is_some(),
        name: state.name.clone(),
        updated_ms: state.updated_ms as f64,
        failed: state.failed,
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
                location: event.location.clone(),
                notes: event.description.clone(),
                link: meeting::link(event),
                guests: event.guests.iter().map(guest).collect(),
            })
            .collect(),
    }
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

/// The calendar as it stands, for a page that (re)loads.
pub fn read() -> AgendaView {
    let mut state = state();
    load(&mut state);
    view(&state)
}

/// The events around this month, their names and times and no more.
#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
pub fn month() -> AgendaView {
    let mut state = state();
    load(&mut state);
    AgendaView {
        connected: state.link.is_some(),
        name: state.name.clone(),
        updated_ms: state.updated_ms as f64,
        failed: state.failed,
        events: state
            .month
            .iter()
            .map(|event| AgendaEvent {
                title: event.title.clone(),
                start_ms: event.start_ms as f64,
                end_ms: event.end_ms as f64,
                all_day: event.all_day,
                location: None,
                notes: None,
                link: None,
                guests: Vec::new(),
            })
            .collect(),
    }
}

/// Reads the calendar at `link` and, if it is one, keeps the link. `None`
/// when it didn't load: nothing changes then.
pub fn connect(link: &str) -> Option<AgendaView> {
    let link = normalise(link)?;
    let read = fetch(&link)?;
    let bytes = serde_json::to_vec(&Stored { link: link.clone() }).ok()?;
    if let Err(err) = taskbar_guard::atomic::write(&path(), &bytes) {
        warn!(%err, "calendar: link not saved");
        return None;
    }
    info!("calendar: connected");
    let view = {
        let mut state = state();
        state.loaded = true;
        state.link = Some(link);
        keep(&mut state, Some(read), now_ms());
        view(&state)
    };
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
    tell(view.clone());
    Some(view)
}

/// Forgets the link and the events read with it.
pub fn remove() {
    if let Err(err) = std::fs::remove_file(path())
        && err.kind() != std::io::ErrorKind::NotFound
    {
        warn!(%err, "calendar: link file kept");
    }
    info!("calendar: removed");
    let view = {
        let mut state = state();
        *state = State {
            loaded: true,
            ..State::default()
        };
        view(&state)
    };
    if let Some(reader) = READER.get() {
        reader.unpark();
    }
    tell(view);
}

#[cfg(test)]
mod tests {
    use super::normalise;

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
