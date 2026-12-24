//! When the keyboard and mouse were in use today, and the nudges that
//! follow from it: Break reminder, Stand up and Eye rest. The page can't
//! keep it, for the same reason as [`super::ring`].
//!
//! Only times are kept, never what was typed or where, only in memory and
//! only for a day. Windows has no event for "nobody is here", so while one
//! of these widgets is on the desktop a thread asks twice a minute when the
//! last input was. With none of them it waits without waking.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tracing::{debug, warn};

use super::ring;

const MINUTE: i64 = 60_000;
/// How often it looks.
const LOOK: i64 = 30_000;
/// No input for this long is time away.
const AWAY: i64 = MINUTE;
/// How much is kept.
const KEEP: i64 = 24 * 60 * MINUTE;

/// The PC in use from one time to another, in milliseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub from: i64,
    pub to: i64,
}

/// A sound after `every` of use without `rest` away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nudge {
    /// Milliseconds of use.
    pub every: i64,
    /// Milliseconds away that start it again.
    pub rest: i64,
    /// Sounds again after each further `every` without that rest (Stand up).
    pub again: bool,
    /// How long the pause it asks for is. After that it sounds again and
    /// starts over by itself (Eye rest). 0 waits for the user.
    pub lasts: i64,
    /// The last break, stand or rest the user took by hand; 0 for none.
    pub from: i64,
    /// Snoozed at the first time until the second.
    pub snoozed: Option<(i64, i64)>,
    /// Or only keep the times, silently.
    pub sound: bool,
}

/// The day so far.
#[derive(Debug, Default)]
struct Log {
    stretches: VecDeque<Stretch>,
    looked: Option<i64>,
    nudges: HashMap<u32, Nudge>,
    /// The nudge last sounded for each widget, by when it was due.
    sounded: HashMap<u32, i64>,
}

impl Log {
    /// A look at `now`, `idle` after the last input.
    fn look(&mut self, now: i64, idle: i64) {
        let last = now - idle.max(0);
        let looked = self.looked.replace(now);
        // The clock was set back: what is after it never was.
        while self.stretches.back().is_some_and(|one| one.from > now) {
            self.stretches.pop_back();
        }
        while self
            .stretches
            .front()
            .is_some_and(|one| one.to < now - KEEP)
        {
            self.stretches.pop_front();
        }
        if idle >= AWAY {
            return;
        }
        let Some(open) = self.stretches.back_mut() else {
            self.stretches.push_back(Stretch {
                from: last,
                to: last,
            });
            return;
        };
        // Since the last look there was no input until then, or it would
        // have been the last one then. Longer ago, the PC was asleep.
        let back = match looked {
            Some(at) if now - at <= 3 * LOOK => at.max(open.to).min(last),
            _ => last,
        };
        if back - open.to >= AWAY {
            self.stretches.push_back(Stretch {
                from: back,
                to: last,
            });
        } else {
            open.to = open.to.max(last).min(now);
        }
    }

    /// When the use going on now began, with no time away of `rest` since.
    fn began(&self, rest: i64) -> Option<i64> {
        let mut began = None;
        let mut next: Option<i64> = None;
        for one in self.stretches.iter().rev() {
            if next.is_some_and(|from| from - one.to >= rest) {
                break;
            }
            next = Some(one.from);
            began = next;
        }
        began
    }

    /// The sound `nudge` is at by `now`, if one has come, and the next one.
    fn sounds(&self, nudge: &Nudge, now: i64) -> (Option<i64>, Option<i64>) {
        let Some(began) = self.began(nudge.rest) else {
            return (None, None);
        };
        let since = began.max(nudge.from);
        if nudge.lasts > 0 {
            let every = nudge.every.max(MINUTE);
            let slot = since + (now - since).max(0) / every * every;
            let over = slot + nudge.lasts;
            return match (slot > since, now >= over) {
                (false, _) => (None, Some(since + every)),
                (true, false) => (Some(slot), Some(over)),
                // One that nobody was there for is let go.
                (true, true) => ((now - over < 2 * LOOK).then_some(over), Some(slot + every)),
            };
        }
        let due = match nudge.snoozed {
            Some((at, until)) if at >= since => until,
            _ => since + nudge.every,
        };
        if due > now {
            return (None, Some(due));
        }
        if !nudge.again {
            return (Some(due), None);
        }
        let every = nudge.every.max(MINUTE);
        let slot = due + (now - due) / every * every;
        (Some(slot), Some(slot + every))
    }

    /// The widgets with a nudge that is due and hasn't sounded. Nobody away
    /// is nudged; a break they are having comes off the time by itself.
    fn turn(&self, now: i64, idle: i64) -> Vec<(u32, i64)> {
        if idle >= AWAY {
            return Vec::new();
        }
        let due = |(widget, nudge): (&u32, &Nudge)| {
            let at = self.sounds(nudge, now).0?;
            let sounds = nudge.sound && self.sounded.get(widget) != Some(&at);
            sounds.then_some((*widget, at))
        };
        self.nudges.iter().filter_map(due).collect()
    }

    /// Whether what is `due` sounds now. While the user is `busy` it is held,
    /// and asked again at the next look.
    fn sound(&mut self, due: Vec<(u32, i64)>, busy: bool) -> bool {
        if busy {
            debug!("activity: a nudge waits");
            return false;
        }
        self.sounded.extend(due);
        true
    }

    /// How long until the next look: sooner than usual if a sound is due.
    fn wait(&self, now: i64) -> Duration {
        let next = |nudge: &Nudge| self.sounds(nudge, now).1.map(|at| at - now);
        let soonest = self.nudges.values().filter_map(next).min();
        let wait = soonest.unwrap_or(LOOK).clamp(1, LOOK);
        Duration::from_millis(wait.unsigned_abs())
    }

    fn set(&mut self, widget: u32, nudge: Option<Nudge>, now: i64) {
        let Some(nudge) = nudge else {
            self.nudges.remove(&widget);
            self.sounded.remove(&widget);
            return;
        };
        let new = self.nudges.insert(widget, nudge).is_none();
        // A widget just added doesn't begin by saying it is late.
        if let (true, Some(at)) = (new, self.sounds(&nudge, now).0) {
            self.sounded.insert(widget, at);
        }
    }
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
static WAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

fn with<T>(change: impl FnOnce(&mut Log) -> T) -> T {
    let mut log = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    change(log.get_or_insert_default())
}

/// The nudge of `widget`, in place of the one it had, or none.
pub fn set(widget: u32, nudge: Option<Nudge>) {
    with(|log| log.set(widget, nudge, ring::now()));
    let mut wake = WAKE.lock().unwrap_or_else(PoisonError::into_inner);
    if wake.is_none() {
        if nudge.is_none() {
            return;
        }
        let (ask, asked) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("activity".into())
            .spawn(move || run(&asked));
        if let Err(err) = thread {
            warn!(%err, "activity: no thread, no nudges");
            return;
        }
        *wake = Some(ask);
    }
    if let Some(ask) = wake.as_ref() {
        let _ = ask.send(());
    }
}

/// When the PC was in use in the last day, oldest first.
pub fn read() -> Vec<Stretch> {
    with(|log| log.stretches.iter().copied().collect())
}

fn run(asked: &Receiver<()>) {
    loop {
        let now = ring::now();
        let idle = idle();
        let (due, wait) = with(|log| {
            log.look(now, idle);
            let wait = (!log.nudges.is_empty()).then(|| log.wait(now));
            (log.turn(now, idle), wait)
        });
        if !due.is_empty() {
            // Not asked with the log held: it goes through the open windows.
            let busy = busy();
            if with(|log| log.sound(due, busy)) {
                ring::nudge();
            }
        }
        let ask = match wait {
            Some(wait) => asked.recv_timeout(wait),
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if matches!(ask, Err(RecvTimeoutError::Disconnected)) {
            return;
        }
    }
}

/// Milliseconds since the last input, or 0 if Windows doesn't say.
#[cfg(windows)]
pub(super) fn idle() -> i64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).unwrap_or(0),
        dwTime: 0,
    };
    // SAFETY: `info` is a local LASTINPUTINFO with its size set.
    if !unsafe { GetLastInputInfo(&raw mut info) }.as_bool() {
        return 0;
    }
    // SAFETY: takes no arguments.
    let now = unsafe { GetTickCount() };
    // Both are 32-bit milliseconds that wrap together.
    i64::from(now.wrapping_sub(info.dwTime))
}

#[cfg(not(windows))]
fn idle() -> i64 {
    0
}

/// A full-screen game, a presentation or a call: not the time to sound.
#[cfg(windows)]
fn busy() -> bool {
    full_screen() || microphone_in_use()
}

/// A film, a game or a presentation fills the screen, by Windows' word or
/// by the window itself: Windows doesn't say so for every game (KD-211).
#[cfg(windows)]
pub(super) fn full_screen() -> bool {
    kaleo_core::win::cover::fullscreen_in_front()
}

#[cfg(not(windows))]
fn busy() -> bool {
    false
}

/// An app is using the microphone, from the list Windows keeps for its own
/// privacy settings. Only read, and only when a nudge is due.
#[cfg(windows)]
fn microphone_in_use() -> bool {
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, REG_QWORD};
    use windows::Win32::System::Registry::{
        RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyW, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

    // Store apps are listed in the key itself, the others one level down.
    [LIST.to_owned(), format!(r"{LIST}\NonPackaged")]
        .iter()
        .any(|list| {
            let mut key = HKEY::default();
            // SAFETY: a path that outlives the call, and a local to fill.
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(list.as_str()),
                    None,
                    KEY_READ,
                    &raw mut key,
                )
            };
            if opened.is_err() {
                return false;
            }
            let mut using = false;
            for index in 0..512 {
                let mut name = [0u16; 512];
                // SAFETY: an open key and a local buffer with its length.
                if unsafe { RegEnumKeyW(key, index, Some(&mut name)) }.is_err() {
                    break;
                }
                let mut stopped = u64::MAX;
                let mut kind = REG_QWORD;
                let mut size = u32::try_from(size_of::<u64>()).unwrap_or(0);
                // SAFETY: `name` ends in a zero, and the value goes into a
                // local of the size given.
                let read = unsafe {
                    RegGetValueW(
                        key,
                        PCWSTR(name.as_ptr()),
                        w!("LastUsedTimeStop"),
                        RRF_RT_REG_QWORD,
                        Some(&raw mut kind),
                        Some((&raw mut stopped).cast()),
                        Some(&raw mut size),
                    )
                };
                // Not stopped yet.
                if read.is_ok() && stopped == 0 {
                    using = true;
                    break;
                }
            }
            // SAFETY: opened above and not used again.
            let _ = unsafe { RegCloseKey(key) };
            using
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nudge(every: i64, rest: i64) -> Nudge {
        Nudge {
            every: every * MINUTE,
            rest: rest * MINUTE,
            again: false,
            lasts: 0,
            from: 0,
            snoozed: None,
            sound: true,
        }
    }

    /// Looks every 30 s from `from` to `to` (minutes), in use throughout.
    fn work(log: &mut Log, from: i64, to: i64) {
        for look in from * 2..=to * 2 {
            log.look(look * LOOK, 1_000);
        }
    }

    /// The same, with no input since `from`.
    fn away(log: &mut Log, from: i64, to: i64) {
        for look in from * 2 + 1..to * 2 {
            log.look(look * LOOK, look * LOOK - from * MINUTE);
        }
    }

    #[test]
    fn use_is_one_stretch_until_a_minute_away() {
        let mut log = Log::default();
        work(&mut log, 100, 110);
        assert_eq!(log.stretches.len(), 1);
        // 50 s of reading isn't time away.
        log.look(110 * MINUTE + LOOK, 31_000);
        log.look(111 * MINUTE, 10_000);
        assert_eq!(log.stretches.len(), 1);
        away(&mut log, 111, 116);
        work(&mut log, 116, 120);
        assert_eq!(log.stretches.len(), 2);
        let gap = log.stretches[1].from - log.stretches[0].to;
        assert!((4 * MINUTE..=6 * MINUTE).contains(&gap), "{gap}");
    }

    #[test]
    fn a_pc_that_slept_was_away() {
        let mut log = Log::default();
        work(&mut log, 100, 110);
        // Woken by a key an hour later: the last input is a second old.
        log.look(170 * MINUTE, 1_000);
        assert_eq!(log.stretches.len(), 2);
        assert_eq!(log.stretches[1].from, 170 * MINUTE - 1_000);
    }

    #[test]
    fn a_nudge_comes_after_enough_use_and_once() {
        let mut log = Log::default();
        log.set(7, Some(nudge(50, 5)), 0);
        work(&mut log, 100, 149);
        assert_eq!(log.turn(149 * MINUTE, 0), []);
        work(&mut log, 149, 150);
        let due = log.turn(150 * MINUTE, 0);
        assert_eq!(due.len(), 1);
        log.sounded.extend(due);
        // The page tells it again; it stays quiet.
        log.set(7, Some(nudge(50, 5)), 0);
        assert_eq!(log.turn(151 * MINUTE, 0), []);
    }

    #[test]
    fn one_held_over_a_game_sounds_once_after_it() {
        let mut log = Log::default();
        log.set(7, Some(nudge(50, 5)), 0);
        work(&mut log, 100, 150);
        for look in 0..20 {
            let due = log.turn(150 * MINUTE + look * LOOK, 0);
            assert_eq!(due.len(), 1);
            assert!(!log.sound(due, true));
        }
        let due = log.turn(160 * MINUTE, 0);
        assert!(log.sound(due, false));
        assert_eq!(log.turn(160 * MINUTE + LOOK, 0), []);
    }

    /// Windows' own word isn't enough: for some games it says nothing
    /// (KD-211). `kaleo_core::win::cover` asks it, and looks for itself.
    #[test]
    fn nothing_here_goes_by_windows_word_for_full_screen_alone() -> std::io::Result<()> {
        let asks = concat!("SHQueryUser", "NotificationState");
        let mut folders = vec![std::path::PathBuf::from("src")];
        let mut files = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "rs") {
                    files += 1;
                    let code = std::fs::read_to_string(&path)?;
                    assert!(!code.contains(asks), "{} asks by itself", path.display());
                }
            }
        }
        assert!(files > 50, "{files} files looked at");
        Ok(())
    }

    /// Stand up: "every hour", also for who sits on through the first one.
    #[test]
    fn one_that_comes_again_does_so_until_a_rest() {
        let mut log = Log::default();
        let from = 100 * MINUTE - 1_000;
        let stand = Nudge {
            again: true,
            ..nudge(60, 2)
        };
        let slot = |minutes: i64| Some(from + minutes * MINUTE);
        log.set(4, Some(stand), 0);
        work(&mut log, 100, 160);
        assert_eq!(
            log.sounds(&stand, from + 60 * MINUTE),
            (slot(60), slot(120))
        );
        let due = log.turn(160 * MINUTE, 0);
        assert_eq!(due.len(), 1);
        log.sounded.extend(due);
        work(&mut log, 160, 219);
        assert_eq!(log.turn(219 * MINUTE, 0), []);
        work(&mut log, 219, 220);
        let due = log.turn(220 * MINUTE, 0);
        assert_eq!(due.len(), 1);
        log.sounded.extend(due);
        // A stand: the hour starts over.
        away(&mut log, 220, 224);
        work(&mut log, 224, 281);
        assert_eq!(log.turn(281 * MINUTE, 0), []);
        work(&mut log, 281, 285);
        assert_eq!(log.turn(285 * MINUTE, 0).len(), 1);
    }

    #[test]
    fn a_snooze_moves_the_ones_after_it_too() {
        let mut log = Log::default();
        work(&mut log, 100, 160);
        let stand = Nudge {
            again: true,
            snoozed: Some((160 * MINUTE, 170 * MINUTE)),
            ..nudge(60, 2)
        };
        assert_eq!(log.sounds(&stand, 165 * MINUTE), (None, Some(170 * MINUTE)));
        assert_eq!(
            log.sounds(&stand, 171 * MINUTE),
            (Some(170 * MINUTE), Some(230 * MINUTE))
        );
    }

    #[test]
    fn a_long_enough_rest_starts_it_again() {
        let mut log = Log::default();
        log.set(1, Some(nudge(50, 5)), 0);
        work(&mut log, 100, 140);
        away(&mut log, 140, 143);
        work(&mut log, 143, 145);
        // Three minutes isn't a break of five.
        assert_eq!(log.began(5 * MINUTE), Some(100 * MINUTE - 1_000));
        away(&mut log, 145, 152);
        work(&mut log, 152, 160);
        let began = log.began(5 * MINUTE).unwrap_or(0);
        assert!((151 * MINUTE..=153 * MINUTE).contains(&began), "{began}");
        assert_eq!(log.turn(160 * MINUTE, 0), []);
    }

    #[test]
    fn a_break_by_hand_and_a_snooze_move_it() {
        let mut log = Log::default();
        let due = |log: &Log, one: &Nudge| log.sounds(one, 150 * MINUTE).1;
        work(&mut log, 100, 150);
        let mut one = nudge(50, 5);
        one.from = 120 * MINUTE;
        assert_eq!(due(&log, &one), Some(170 * MINUTE));
        one.snoozed = Some((150 * MINUTE, 160 * MINUTE));
        assert_eq!(due(&log, &one), Some(160 * MINUTE));
        // A snooze from before the last break is over.
        one.from = 155 * MINUTE;
        assert_eq!(due(&log, &one), Some(205 * MINUTE));
    }

    #[test]
    fn one_told_for_tomorrow_waits_for_it() {
        // Water, its goal met: the page may rest when the day turns.
        let mut log = Log::default();
        let mut water = nudge(75, 360);
        water.from = 1_000 * MINUTE;
        log.set(1, Some(water), 0);
        work(&mut log, 100, 900);
        assert_eq!(log.turn(900 * MINUTE, 0), []);
        // The night, then the next morning's use.
        away(&mut log, 900, 1_400);
        work(&mut log, 1_400, 1_474);
        assert_eq!(log.turn(1_474 * MINUTE, 0), []);
        work(&mut log, 1_474, 1_476);
        assert_eq!(log.turn(1_476 * MINUTE, 0).len(), 1);
    }

    #[test]
    fn nobody_away_or_unasked_is_nudged() {
        let mut log = Log::default();
        work(&mut log, 100, 160);
        log.set(1, Some(nudge(50, 5)), 0);
        assert_eq!(log.turn(161 * MINUTE, 2 * MINUTE), []);
        let quiet = Nudge {
            sound: false,
            ..nudge(50, 5)
        };
        log.set(1, Some(quiet), 0);
        assert_eq!(log.turn(160 * MINUTE, 0), []);
        log.set(1, None, 0);
        assert!(log.nudges.is_empty());
    }

    #[test]
    fn one_with_a_pause_sounds_at_both_ends_and_starts_over() {
        let mut log = Log::default();
        let from = 100 * MINUTE - 1_000;
        let eyes = Nudge {
            lasts: 20_000,
            ..nudge(20, 1)
        };
        log.set(3, Some(eyes), 0);
        work(&mut log, 100, 145);
        let at = |minutes: i64, ms: i64| log.sounds(&eyes, from + minutes * MINUTE + ms);
        let slot = |minutes: i64, ms: i64| Some(from + minutes * MINUTE + ms);
        assert_eq!(at(19, 0), (None, slot(20, 0)));
        assert_eq!(at(20, 5_000), (slot(20, 0), slot(20, 20_000)));
        assert_eq!(at(20, 20_000), (slot(20, 20_000), slot(40, 0)));
        assert_eq!(at(30, 0), (None, slot(40, 0)));
        assert_eq!(at(40, 0), (slot(40, 0), slot(40, 20_000)));
        assert_eq!(log.wait(from + 40 * MINUTE), Duration::from_secs(20));
        assert_eq!(log.wait(from + 41 * MINUTE), Duration::from_secs(30));
    }

    #[test]
    fn a_widget_just_added_is_not_late() {
        let mut log = Log::default();
        work(&mut log, 100, 160);
        log.set(1, Some(nudge(50, 5)), 160 * MINUTE);
        assert_eq!(log.turn(160 * MINUTE, 0), []);
    }

    #[test]
    fn keeps_a_day() {
        let mut log = Log::default();
        work(&mut log, 100, 110);
        work(&mut log, 100 + 26 * 60, 105 + 26 * 60);
        assert_eq!(log.stretches.len(), 1);
    }
}
