//! Rings the Alarm and Timer widgets' alarms and timers. The page can't:
//! it is let go while nobody can see it (`recycle`), and its timers with
//! it. So the page says when each widget rings next, and this waits.
//!
//! One thread, started by the first ring asked for. With no ring coming it
//! waits without waking. With one, it sleeps until then, looking at the
//! clock at least once a minute, because a wait doesn't count the time the
//! PC sleeps or a clock that is set.
//!
//! The sounds are Windows' own files, played as they are; nothing is
//! installed, and Windows is told of nothing that could outlive the dock.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tracing::{debug, warn};

/// How long an alarm rings if nobody stops it (`RINGS_FOR` in alarms.ts).
const RINGS_FOR: i64 = 60_000;
/// A ring this late is passed over: the PC was asleep.
const TOO_LATE: i64 = 60_000;
/// The longest wait between two looks at the clock.
const LOOK_AGAIN: i64 = 60_000;
/// The most rings one widget may have coming: four alarms for a week, and more.
const MOST: usize = 64;

/// A sound to come, at `at` milliseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ring {
    pub at: i64,
    /// Over and over until it is stopped; otherwise once.
    pub alarm: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sound {
    Once,
    Over,
    Silence,
}

/// What rings when.
#[derive(Debug, Default)]
struct Plan {
    rings: HashMap<u32, Vec<Ring>>,
    /// Rings up to here have been dealt with, so none sounds twice.
    done: i64,
    ringing_until: Option<i64>,
    /// The widgets whose alarm that is, and when each one's ends.
    ringing: HashMap<u32, i64>,
}

impl Plan {
    fn new(now: i64) -> Self {
        Self {
            done: now,
            ..Self::default()
        }
    }

    fn set(&mut self, widget: u32, mut rings: Vec<Ring>) {
        rings.truncate(MOST);
        if rings.is_empty() {
            self.rings.remove(&widget);
        } else {
            self.rings.insert(widget, rings);
        }
    }

    /// What to play now, if that changes.
    fn turn(&mut self, now: i64) -> Option<Sound> {
        // The clock was set back: what is coming is coming again.
        self.done = self.done.min(now);
        let due: Vec<(u32, bool)> = self
            .rings
            .iter()
            .flat_map(|(widget, rings)| rings.iter().map(|ring| (*widget, *ring)))
            .filter(|(_, ring)| ring.at > self.done && ring.at <= now && now - ring.at < TOO_LATE)
            .map(|(widget, ring)| (widget, ring.alarm))
            .collect();
        let alarm = (!due.is_empty()).then(|| due.iter().any(|(_, alarm)| *alarm));
        self.done = now;
        match alarm {
            Some(true) => {
                let until = now + RINGS_FOR;
                self.ringing_until = Some(until);
                self.ringing.extend(
                    due.iter()
                        .filter(|(_, alarm)| *alarm)
                        .map(|(id, _)| (*id, until)),
                );
                Some(Sound::Over)
            }
            // A timer doesn't cut an alarm short.
            Some(false) if self.ringing_until.is_none_or(|until| until <= now) => {
                self.hush();
                Some(Sound::Once)
            }
            _ if self.ringing_until.is_some_and(|until| until <= now) => self.hush(),
            _ => None,
        }
    }

    /// `widget` was removed: it rings no more, and its alarm stops unless
    /// another widget's rings too.
    fn forget(&mut self, widget: u32, now: i64) -> Option<Sound> {
        self.rings.remove(&widget);
        self.ringing.remove(&widget)?;
        match self.ringing.values().max() {
            Some(until) if *until > now => {
                self.ringing_until = Some(*until);
                None
            }
            _ => self.hush(),
        }
    }

    fn hush(&mut self) -> Option<Sound> {
        self.ringing.clear();
        self.ringing_until.take().map(|_| Sound::Silence)
    }

    /// How long until something changes; none when nothing is coming.
    fn wait(&self, now: i64) -> Option<Duration> {
        let next = self
            .rings
            .values()
            .flatten()
            .map(|ring| ring.at)
            .filter(|at| *at > self.done)
            .chain(self.ringing_until)
            .min()?;
        let wait = (next - now).clamp(0, LOOK_AGAIN);
        Some(Duration::from_millis(u64::try_from(wait).unwrap_or(0)))
    }
}

enum Ask {
    Set(u32, Vec<Ring>),
    Forget(u32),
    Once,
    Hush,
}

static BELL: Mutex<Option<Sender<Ask>>> = Mutex::new(None);

/// The rings `widget` has coming, in place of the ones it had.
pub fn set(widget: u32, rings: Vec<Ring>) {
    let idle = rings.is_empty();
    ask(Ask::Set(widget, rings), !idle);
}

/// `widget` was removed: nothing of it rings, now or later.
pub fn forget(widget: u32) {
    ask(Ask::Forget(widget), false);
}

/// Sounds once now, unless an alarm is ringing.
pub fn nudge() {
    ask(Ask::Once, true);
}

/// Sends `what` to the thread, started for it if `start`.
fn ask(what: Ask, start: bool) {
    let mut bell = BELL.lock().unwrap_or_else(PoisonError::into_inner);
    if bell.is_none() {
        if !start {
            return;
        }
        let (ask, asked) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("rings".into())
            .spawn(move || run(&asked));
        if let Err(err) = thread {
            warn!(%err, "rings: no thread, alarms stay silent");
            return;
        }
        *bell = Some(ask);
    }
    if let Some(ask) = bell.as_ref() {
        let _ = ask.send(what);
    }
}

/// Stops the sound that is ringing.
pub fn hush() {
    ask(Ask::Hush, false);
}

/// Milliseconds since 1970.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

fn run(asked: &Receiver<Ask>) {
    let mut plan = Plan::new(now());
    loop {
        let ask = match plan.wait(now()) {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(wait) => asked.recv_timeout(wait),
        };
        let change = match ask {
            Ok(Ask::Set(widget, rings)) => {
                plan.set(widget, rings);
                plan.turn(now())
            }
            Ok(Ask::Forget(widget)) => plan.forget(widget, now()),
            Ok(Ask::Once) => plan.ringing_until.is_none().then_some(Sound::Once),
            Ok(Ask::Hush) => plan.hush(),
            Err(RecvTimeoutError::Timeout) => plan.turn(now()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(sound) = change {
            debug!(?sound, "rings");
            play(sound);
        }
    }
}

#[cfg(windows)]
fn play(sound: Sound) {
    use windows::Win32::Media::Audio::{
        PlaySoundW, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_NODEFAULT,
    };
    use windows::core::{HSTRING, PCWSTR};

    let (file, flags) = match sound {
        Sound::Over => (
            "Alarm01.wav",
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT | SND_LOOP,
        ),
        Sound::Once => (
            "Windows Notify Calendar.wav",
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
        ),
        Sound::Silence => {
            // SAFETY: no name and no module stops what this process plays.
            let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_ASYNC) };
            return;
        }
    };
    let Some(windows) = std::env::var_os("SystemRoot") else {
        warn!("rings: no Windows folder");
        return;
    };
    let path = HSTRING::from(
        std::path::Path::new(&windows)
            .join("Media")
            .join(file)
            .as_os_str(),
    );
    // SAFETY: a file's path, which PlaySound reads before it returns.
    if !unsafe { PlaySoundW(&path, None, flags) }.as_bool() {
        warn!(file, "rings: the sound didn't play");
    }
}

#[cfg(not(windows))]
fn play(_: Sound) {}

#[cfg(test)]
mod tests {
    use super::*;

    const ALARM: bool = true;
    const TIMER: bool = false;

    fn ring(at: i64, alarm: bool) -> Ring {
        Ring { at, alarm }
    }

    #[test]
    fn waits_for_nothing_with_no_ring_coming() {
        let mut plan = Plan::new(0);
        assert_eq!(plan.wait(0), None);
        plan.set(1, vec![ring(500, TIMER)]);
        assert_eq!(plan.wait(0), Some(Duration::from_millis(500)));
        plan.set(1, vec![]);
        assert_eq!(plan.wait(0), None);
    }

    #[test]
    fn a_timer_sounds_once_even_when_it_is_told_again() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(500, TIMER)]);
        assert_eq!(plan.turn(499), None);
        assert_eq!(plan.turn(501), Some(Sound::Once));
        // The page still lists a timer that has ended.
        plan.set(1, vec![ring(500, TIMER), ring(9_000, TIMER)]);
        assert_eq!(plan.turn(600), None);
        assert_eq!(plan.wait(600), Some(Duration::from_millis(8_400)));
    }

    #[test]
    fn an_alarm_rings_a_minute_or_until_it_is_stopped() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM), ring(200_000, ALARM)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        assert_eq!(plan.wait(1_000), Some(Duration::from_mins(1)));
        assert_eq!(plan.turn(61_000), Some(Sound::Silence));
        assert_eq!(plan.turn(200_000), Some(Sound::Over));
        assert_eq!(plan.hush(), Some(Sound::Silence));
        assert_eq!(plan.hush(), None);
        assert_eq!(plan.wait(200_001), None);
    }

    #[test]
    fn a_removed_widget_rings_no_more_and_leaves_another_ringing() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM), ring(5_000, ALARM)]);
        plan.set(2, vec![ring(1_000, ALARM)]);
        plan.set(3, vec![ring(4_000, TIMER)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        assert_eq!(plan.forget(3, 1_000), None);
        assert_eq!(plan.forget(1, 1_000), None, "the other one still rings");
        assert_eq!(plan.forget(2, 1_000), Some(Sound::Silence));
        assert_eq!(plan.wait(1_000), None);
    }

    #[test]
    fn a_timer_leaves_a_ringing_alarm_alone() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.set(2, vec![ring(2_000, TIMER)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        assert_eq!(plan.turn(2_000), None);
        assert_eq!(plan.turn(61_000), Some(Sound::Silence));
    }

    #[test]
    fn what_passed_while_the_pc_slept_stays_silent() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        assert_eq!(plan.turn(3_600_000), None);
        assert_eq!(plan.wait(3_600_000), None);
    }

    #[test]
    fn a_removed_widget_isn_t_kept_ringing_by_one_whose_minute_is_up() {
        // The first one's minute ends as the second rings, or just after.
        for second in [1_000 + RINGS_FOR, 1_000 + RINGS_FOR - 5] {
            let mut plan = Plan::new(0);
            plan.set(1, vec![ring(1_000, ALARM)]);
            plan.set(2, vec![ring(second, ALARM)]);
            assert_eq!(plan.turn(1_000), Some(Sound::Over));
            assert_eq!(plan.turn(second), Some(Sound::Over));
            assert_eq!(plan.forget(2, second + 10), Some(Sound::Silence));
        }
    }

    #[test]
    fn a_ring_ends_with_its_own_minute_once_the_later_one_is_removed() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.set(2, vec![ring(31_000, ALARM)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        assert_eq!(plan.turn(31_000), Some(Sound::Over));
        assert_eq!(plan.forget(2, 32_000), None, "the first one still rings");
        assert_eq!(plan.turn(61_000), Some(Sound::Silence));
    }

    #[test]
    fn looks_at_the_clock_every_minute_and_minds_one_set_back() {
        let mut plan = Plan::new(100_000);
        plan.set(1, vec![ring(10_000_000, ALARM), ring(50_000, ALARM)]);
        assert_eq!(plan.wait(100_000), Some(Duration::from_mins(1)));
        // The clock goes back a minute and a half: 50 s is ahead again.
        assert_eq!(plan.turn(10_000), None);
        assert_eq!(plan.turn(50_000), Some(Sound::Over));
    }
}
