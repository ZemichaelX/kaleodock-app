//! How long Windows has run, for the Uptime widget: since when, and from
//! Windows' own event log when it slept and when it was on this week.
//! Also whether an update waits for a restart. Only read, only when the
//! widget asks, and nothing is kept.

use super::activity::Stretch;
use super::ring;

const HOUR: i64 = 3_600_000;
/// The hours on are for seven days, today among them.
const WEEK: i64 = 7 * 24 * HOUR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uptime {
    /// When Windows started, in milliseconds since 1970.
    pub since: i64,
    /// Windows waits for a restart to finish an update.
    pub restart: bool,
    /// From the event log; none unless it was asked for and could be read.
    pub history: Option<History>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// How often it slept since it started.
    pub sleeps: u32,
    /// When it was on in the last seven days, oldest first.
    pub on: Vec<Stretch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Start,
    Stop,
    Sleep,
    Wake,
}

/// An entry of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark {
    at: i64,
    what: What,
}

impl History {
    /// `marks` oldest first, for a PC running since `since`.
    fn of(marks: &[Mark], since: i64, now: i64) -> Self {
        let first = now - WEEK;
        let mut sleeps = 0;
        let mut on: Vec<Stretch> = Vec::new();
        // On before the first entry, unless that is what turned it on.
        let mut from = match marks.first().map(|mark| mark.what) {
            Some(What::Start | What::Wake) => None,
            Some(What::Stop | What::Sleep) => Some(first),
            None => Some(since),
        };
        for mark in marks {
            match mark.what {
                // Already on after a crash, which logs no end, or when one
                // wake is logged twice.
                What::Start | What::Wake => from = from.or(Some(mark.at)),
                What::Stop | What::Sleep => {
                    let Some(start) = from.take() else { continue };
                    if mark.what == What::Sleep && mark.at >= since {
                        sleeps += 1;
                    }
                    on.push(Stretch {
                        from: start,
                        to: mark.at,
                    });
                }
            }
        }
        if let Some(start) = from {
            on.push(Stretch {
                from: start,
                to: now,
            });
        }
        let on = on
            .into_iter()
            .filter(|one| one.to > first && one.to > one.from)
            .map(|one| Stretch {
                from: one.from.max(first),
                to: one.to,
            })
            .collect();
        Self { sleeps, on }
    }
}

/// What an entry of `source` with this number says, if it is one of ours.
fn what(source: &str, id: u16) -> Option<What> {
    match (source, id) {
        (KERNEL, 12) => Some(What::Start),
        (KERNEL, 13) => Some(What::Stop),
        // 506 and 507: into and out of the sleep of PCs with modern standby.
        (POWER, 42 | 506) => Some(What::Sleep),
        (POWER, 107 | 507) | (WAKES, 1) => Some(What::Wake),
        _ => None,
    }
}

const KERNEL: &str = "Microsoft-Windows-Kernel-General";
const POWER: &str = "Microsoft-Windows-Kernel-Power";
const WAKES: &str = "Microsoft-Windows-Power-Troubleshooter";

/// The log's entries of the last `ms`, as Windows writes such a question.
fn question(ms: i64) -> String {
    format!(
        "*[System[(Provider[@Name='{KERNEL}'] and (EventID=12 or EventID=13) \
         or Provider[@Name='{POWER}'] and (EventID=42 or EventID=107 or EventID=506 or EventID=507) \
         or Provider[@Name='{WAKES}'] and EventID=1) \
         and TimeCreated[timediff(@SystemTime) <= {ms}]]]"
    )
}

/// `history` reads the event log too.
pub fn read(history: bool) -> Uptime {
    let now = ring::now();
    let since = system::since(now);
    let back = (now - since).max(WEEK);
    Uptime {
        since,
        restart: system::restart_waits(),
        history: history
            .then(|| system::marks(&question(back)))
            .flatten()
            .map(|marks| History::of(&marks, since, now)),
    }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::sync::{Mutex, PoisonError};

    use tracing::warn;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW,
    };
    use windows::Win32::System::SystemInformation::GetTickCount64;
    use windows::core::{BOOL, HSTRING, PCWSTR, w};

    use super::{Mark, what};

    // The event log's reader. Declared here because the app has no other
    // use for Win32_System_EventLog.
    windows::core::link!("wevtapi.dll" "system" fn EvtQuery(session: isize, path: PCWSTR, query: PCWSTR, flags: u32) -> isize);
    windows::core::link!("wevtapi.dll" "system" fn EvtNext(results: isize, size: u32, events: *mut isize, timeout: u32, flags: u32, returned: *mut u32) -> BOOL);
    windows::core::link!("wevtapi.dll" "system" fn EvtCreateRenderContext(count: u32, paths: *const PCWSTR, flags: u32) -> isize);
    windows::core::link!("wevtapi.dll" "system" fn EvtRender(context: isize, event: isize, flags: u32, size: u32, buffer: *mut c_void, used: *mut u32, count: *mut u32) -> BOOL);
    windows::core::link!("wevtapi.dll" "system" fn EvtClose(object: isize) -> BOOL);

    /// `EvtQueryChannelPath`; the entries come oldest first.
    const CHANNEL: u32 = 1;
    /// `EvtRenderContextValues` and `EvtRenderEventValues`.
    const VALUES: u32 = 0;
    const WAIT_MS: u32 = 2_000;
    /// A log this busy is cut short: a year of sleeping many times a day.
    const MOST: usize = 10_000;
    /// Milliseconds from 1601, where Windows' file times start, to 1970.
    const EPOCH: i64 = 11_644_473_600_000;

    /// `EVT_VARIANT`: eight bytes of value, then its count and kind.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Variant {
        value: u64,
        count: u32,
        kind: u32,
    }

    const STRING: u32 = 1;
    const U16: u32 = 6;
    const FILE_TIME: u32 = 17;

    /// A handle of the event log. Dropped: closed.
    struct Handle(isize);

    impl Handle {
        fn new(handle: isize, what: &'static str) -> Option<Self> {
            if handle == 0 {
                let err = windows::core::Error::from_thread();
                warn!(%err, what, "uptime: the event log can't be read");
                return None;
            }
            Some(Self(handle))
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: opened by the event log, closed once.
            let _ = unsafe { EvtClose(self.0) };
        }
    }

    /// When Windows started. The first answer stands while it is about
    /// right, so the minute shown doesn't change from read to read.
    pub fn since(now: i64) -> i64 {
        static SINCE: Mutex<Option<i64>> = Mutex::new(None);
        // SAFETY: takes no arguments.
        let ran = unsafe { GetTickCount64() };
        let since = now - i64::try_from(ran).unwrap_or(0);
        let mut kept = SINCE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = *kept
            && (kept - since).abs() < 60_000
        {
            return kept;
        }
        *kept = Some(since);
        since
    }

    /// Windows has an update that a restart finishes: the two keys it
    /// makes for that and removes afterwards.
    pub fn restart_waits() -> bool {
        [
            w!(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"
            ),
            w!(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending"
            ),
        ]
        .into_iter()
        .any(|path| {
            let mut key = HKEY::default();
            // SAFETY: a constant path and a local to fill.
            let opened =
                unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path, None, KEY_READ, &raw mut key) };
            if opened.is_err() {
                return false;
            }
            // SAFETY: opened above, closed once.
            let _ = unsafe { RegCloseKey(key) };
            true
        })
    }

    /// The entries the question finds, oldest first.
    pub fn marks(question: &str) -> Option<Vec<Mark>> {
        let question = HSTRING::from(question);
        // SAFETY: strings that outlive the call.
        let results = unsafe { EvtQuery(0, w!("System"), PCWSTR(question.as_ptr()), CHANNEL) };
        let results = Handle::new(results, "query")?;
        let paths = [
            w!("Event/System/Provider/@Name"),
            w!("Event/System/EventID"),
            w!("Event/System/TimeCreated/@SystemTime"),
        ];
        // SAFETY: three constant strings and their count.
        let context = unsafe { EvtCreateRenderContext(3, paths.as_ptr(), VALUES) };
        let context = Handle::new(context, "context")?;
        let mut marks = Vec::new();
        while marks.len() < MOST {
            let mut events = [0_isize; 64];
            let mut returned = 0;
            // SAFETY: room for 64 handles and a count; both outlive the call.
            let more = unsafe {
                EvtNext(
                    results.0,
                    64,
                    events.as_mut_ptr(),
                    WAIT_MS,
                    0,
                    &raw mut returned,
                )
            };
            if !more.as_bool() {
                break;
            }
            let count = usize::try_from(returned).unwrap_or(0).min(events.len());
            let events: Vec<Handle> = events[..count].iter().copied().map(Handle).collect();
            marks.extend(events.iter().filter_map(|event| mark(&context, event)));
        }
        Some(marks)
    }

    fn mark(context: &Handle, event: &Handle) -> Option<Mark> {
        // Three values, and after them the source's name.
        let mut values = [Variant::default(); 64];
        let mut used = 0;
        let mut count = 0;
        let size = u32::try_from(size_of_val(&values)).ok()?;
        // SAFETY: a buffer of the size given, aligned for its values.
        let done = unsafe {
            EvtRender(
                context.0,
                event.0,
                VALUES,
                size,
                values.as_mut_ptr().cast(),
                &raw mut used,
                &raw mut count,
            )
        };
        let [source, id, time, ..] = values;
        if !done.as_bool()
            || count != 3
            || (source.kind, id.kind, time.kind) != (STRING, U16, FILE_TIME)
        {
            return None;
        }
        let name = PCWSTR(usize::try_from(source.value).ok()? as *const u16);
        // SAFETY: a string's address inside `values`, which Windows ended
        // with a zero.
        let name = unsafe { name.to_string() }.ok()?;
        // The value's low bytes hold the number.
        let id = u16::try_from(id.value & 0xFFFF).ok()?;
        Some(Mark {
            at: i64::try_from(time.value / 10_000).ok()? - EPOCH,
            what: what(&name, id)?,
        })
    }
}

#[cfg(not(windows))]
mod system {
    pub fn since(now: i64) -> i64 {
        now
    }

    pub fn restart_waits() -> bool {
        false
    }

    pub fn marks(_: &str) -> Option<Vec<super::Mark>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * HOUR;
    /// "Now", ten days in.
    const NOW: i64 = 10 * DAY;

    fn marks(list: &[(i64, What)]) -> Vec<Mark> {
        list.iter()
            .map(|(hour, what)| Mark {
                at: hour * HOUR,
                what: *what,
            })
            .collect()
    }

    fn hours(history: &History) -> Vec<(i64, i64)> {
        history
            .on
            .iter()
            .map(|one| (one.from / HOUR, one.to / HOUR))
            .collect()
    }

    #[test]
    fn on_from_each_start_to_each_end() {
        let list = marks(&[
            (200, What::Start),
            (210, What::Sleep),
            (220, What::Wake),
            (225, What::Stop),
            (230, What::Start),
            (232, What::Sleep),
            (234, What::Wake),
        ]);
        let history = History::of(&list, 230 * HOUR, NOW);
        assert_eq!(
            hours(&history),
            [(200, 210), (220, 225), (230, 232), (234, 240)]
        );
        // Only the one since the restart.
        assert_eq!(history.sleeps, 1);
    }

    #[test]
    fn a_wake_or_a_sleep_logged_twice_counts_once() {
        let list = marks(&[
            (200, What::Start),
            (210, What::Sleep),
            (210, What::Sleep),
            (212, What::Wake),
            (212, What::Wake),
        ]);
        let history = History::of(&list, 200 * HOUR, NOW);
        assert_eq!(hours(&history), [(200, 210), (212, 240)]);
        assert_eq!(history.sleeps, 1);
    }

    #[test]
    fn a_crash_logs_no_end() {
        let list = marks(&[(200, What::Start), (205, What::Start)]);
        assert_eq!(hours(&History::of(&list, 205 * HOUR, NOW)), [(200, 240)]);
    }

    #[test]
    fn only_the_last_seven_days() {
        // 240 - 168 = 72.
        let list = marks(&[
            (10, What::Start),
            (20, What::Sleep),
            (30, What::Wake),
            (80, What::Sleep),
            (90, What::Wake),
        ]);
        let history = History::of(&list, 10 * HOUR, NOW);
        assert_eq!(hours(&history), [(72, 80), (90, 240)]);
        assert_eq!(history.sleeps, 2);
    }

    #[test]
    fn a_log_that_says_nothing_or_begins_late() {
        assert_eq!(hours(&History::of(&[], 100 * HOUR, NOW)), [(100, 240)]);
        assert_eq!(hours(&History::of(&[], 0, NOW)), [(72, 240)]);
        let list = marks(&[(100, What::Sleep), (110, What::Wake)]);
        assert_eq!(hours(&History::of(&list, 0, NOW)), [(72, 100), (110, 240)]);
    }

    #[test]
    fn knows_its_own_entries() {
        assert_eq!(what(KERNEL, 12), Some(What::Start));
        assert_eq!(what(POWER, 506), Some(What::Sleep));
        assert_eq!(what(WAKES, 1), Some(What::Wake));
        assert_eq!(what(KERNEL, 1), None);
        assert!(question(5).ends_with("<= 5]]]"));
    }
}
