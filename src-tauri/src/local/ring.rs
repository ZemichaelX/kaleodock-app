//! Rings the Alarm and Timer widgets' alarms and timers. The page can't:
//! it is let go while nobody can see it (`recycle`), and its timers with
//! it. So the page says when each widget rings next, and this waits.
//!
//! One thread, started by the first ring asked for. With no ring coming it
//! waits without waking. With one, it sleeps until then, looking at the
//! clock at least once a minute, because a wait doesn't count the time the
//! PC sleeps or a clock that is set.
//!
//! An alarm can be stopped or snoozed from its widget, its tile in the dock
//! and Kaleo's toast, and may ring while its widget waits for room or its page
//! is let go. So the answer is given here, and kept until the widget's page
//! has heard it. What an alarm is called is for the screen, never the log.
//!
//! An alarm asks nobody whether it may ring: it sounds with Do Not Disturb
//! on, in a Scene's quiet and in a full-screen game (owner, 2026-12-22).
//! It is no notification, so Windows holds none of it back. Whoever shows
//! it asks [`ringing`] too, because the dock may be out of sight when it
//! begins. Reminders wait for a quiet moment before they come here.
//!
//! The sounds are Windows' own files, played as they are; nothing is
//! installed, and Windows is told of nothing that could outlive the dock.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::AppHandle;
use tracing::{debug, warn};

/// How long an alarm rings if nobody stops it (`RINGS_FOR` in alarms.ts).
const RINGS_FOR: i64 = 60_000;
/// A ring this late is passed over: the PC was asleep.
const TOO_LATE: i64 = 60_000;
const MINUTE: i64 = 60_000;
/// How long a snoozed alarm is quiet, from the start of the minute (`SNOOZE`
/// in alarms.ts).
const SNOOZE: i64 = 10 * MINUTE;
/// The longest wait between two looks at the clock.
const LOOK_AGAIN: i64 = 60_000;
/// The most rings one widget may have coming: four alarms for a week, and more.
const MOST: usize = 64;

/// A sound to come, at `at` milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ring {
    pub at: i64,
    /// Over and over until it is stopped; otherwise once.
    pub alarm: bool,
    /// What the user called it; may be empty.
    pub name: String,
}

/// An alarm that rings now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ringing {
    pub widget: u32,
    pub name: String,
    /// When it was set for.
    pub at: i64,
    until: i64,
}

/// What the user said to a widget's alarm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub widget: u32,
    /// When they said it.
    pub at: i64,
    /// The alarm that rang, by the time it was set for; none if none did.
    pub ring: Option<i64>,
    /// When it rings again, if it was snoozed.
    pub again: Option<i64>,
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
    /// The alarms that ring, one of each widget's, the first to ring at the
    /// front.
    ringing: Vec<Ringing>,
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
        let mut alarms: Vec<Ringing> = Vec::new();
        let mut timer = false;
        for (widget, rings) in &self.rings {
            for ring in rings {
                if ring.at <= self.done || ring.at > now || now - ring.at >= TOO_LATE {
                    continue;
                }
                if !ring.alarm {
                    timer = true;
                    continue;
                }
                alarms.push(Ringing {
                    widget: *widget,
                    name: ring.name.clone(),
                    at: ring.at,
                    until: now + RINGS_FOR,
                });
            }
        }
        self.done = now;
        let rang = !self.ringing.is_empty();
        // The one a widget rings last is the one it shows.
        self.ringing
            .retain(|old| old.until > now && alarms.iter().all(|new| new.widget != old.widget));
        if !alarms.is_empty() {
            alarms.sort_by_key(|alarm| (alarm.widget, std::cmp::Reverse(alarm.at)));
            alarms.dedup_by_key(|alarm| alarm.widget);
            self.ringing.append(&mut alarms);
            return Some(Sound::Over);
        }
        // A timer doesn't cut an alarm short.
        if !self.ringing.is_empty() {
            None
        } else if timer {
            Some(Sound::Once)
        } else {
            rang.then_some(Sound::Silence)
        }
    }

    /// `widget` was removed: it rings no more, and its alarm stops unless
    /// another widget's rings too.
    fn forget(&mut self, widget: u32, now: i64) -> Option<Sound> {
        self.rings.remove(&widget);
        self.quiet(widget).and_then(|_| self.silence(now))
    }

    /// Stops `widget`'s alarm, or lets it ring again in ten minutes.
    fn answer(&mut self, widget: u32, snooze: bool, now: i64) -> (Answer, Option<Sound>) {
        let alarm = self.quiet(widget);
        let answer = Answer {
            widget,
            at: now,
            ring: alarm.as_ref().map(|alarm| alarm.at),
            again: snooze.then_some(now - now.rem_euclid(MINUTE) + SNOOZE),
        };
        let Some(alarm) = alarm else {
            return (answer, None);
        };
        // The widget sends its rings anew once its page hears of this. If
        // the page is let go, this one is what rings.
        if let Some(at) = answer.again {
            self.rings.entry(widget).or_default().push(Ring {
                at,
                alarm: true,
                name: alarm.name,
            });
        }
        (answer, self.silence(now))
    }

    /// Takes `widget`'s alarm out of those that ring.
    fn quiet(&mut self, widget: u32) -> Option<Ringing> {
        let place = self.ringing.iter().position(|one| one.widget == widget)?;
        Some(self.ringing.remove(place))
    }

    /// The sound ends with the last alarm.
    fn silence(&mut self, now: i64) -> Option<Sound> {
        self.ringing.retain(|alarm| alarm.until > now);
        self.ringing.is_empty().then_some(Sound::Silence)
    }

    /// How long until something changes; none when nothing is coming.
    fn wait(&self, now: i64) -> Option<Duration> {
        let next = self
            .rings
            .values()
            .flatten()
            .map(|ring| ring.at)
            .filter(|at| *at > self.done)
            .chain(self.ringing.iter().map(|alarm| alarm.until))
            .min()?;
        let wait = (next - now).clamp(0, LOOK_AGAIN);
        Some(Duration::from_millis(u64::try_from(wait).unwrap_or(0)))
    }
}

enum Ask {
    Set(u32, Vec<Ring>),
    Forget(u32),
    Once,
    Answer { widget: u32, snooze: bool },
}

static BELL: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

/// What a page asks for when it loads: an alarm may be ringing, or may have
/// been answered while the page was let go.
struct Board {
    ringing: Vec<Ringing>,
    answers: Vec<Answer>,
}

static BOARD: Mutex<Board> = Mutex::new(Board {
    ringing: Vec::new(),
    answers: Vec::new(),
});

fn board() -> MutexGuard<'static, Board> {
    BOARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The alarms that ring now, the first to ring at the front.
pub fn ringing() -> Vec<Ringing> {
    board().ringing.clone()
}

/// The last answer to `widget`'s alarm since the app started.
pub fn answered(widget: u32) -> Option<Answer> {
    let board = board();
    board
        .answers
        .iter()
        .find(|answer| answer.widget == widget)
        .copied()
}

/// The rings `widget` has coming, in place of the ones it had.
pub fn set(app: &AppHandle, widget: u32, rings: Vec<Ring>) {
    let _ = APP.set(app.clone());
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

/// Stops `widget`'s alarm, or with `snooze` lets it ring again in ten
/// minutes. The thread is started if need be: a page can show an alarm that
/// was due just before the app started, and has to hear of the answer.
pub fn answer(app: &AppHandle, widget: u32, snooze: bool) {
    let _ = APP.set(app.clone());
    ask(Ask::Answer { widget, snooze }, true);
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
        let mut answer = None;
        let change = match ask {
            Ok(Ask::Set(widget, rings)) => {
                plan.set(widget, rings);
                plan.turn(now())
            }
            Ok(Ask::Forget(widget)) => {
                // Its number may be a new widget's one day.
                board().answers.retain(|answer| answer.widget != widget);
                plan.forget(widget, now())
            }
            Ok(Ask::Once) => plan.ringing.is_empty().then_some(Sound::Once),
            Ok(Ask::Answer { widget, snooze }) => {
                let (said, change) = plan.answer(widget, snooze, now());
                answer = Some(said);
                change
            }
            Err(RecvTimeoutError::Timeout) => plan.turn(now()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(sound) = change {
            debug!(?sound, "rings");
            play(sound);
        }
        tell(&plan, answer);
    }
}

/// Shows the pages what changed.
fn tell(plan: &Plan, answer: Option<Answer>) {
    let news = {
        let mut board = board();
        if let Some(answer) = answer {
            board.answers.retain(|old| old.widget != answer.widget);
            board.answers.push(answer);
        }
        let news = board.ringing != plan.ringing;
        if news {
            board.ringing.clone_from(&plan.ringing);
        }
        news
    };
    let Some(app) = APP.get() else { return };
    if let Some(answer) = answer {
        crate::ipc::alarm_answered(app, answer);
    }
    if news {
        crate::ipc::alarms_ringing(app, ringing());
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
        Ring {
            at,
            alarm,
            name: String::new(),
        }
    }

    fn who(plan: &Plan) -> Vec<u32> {
        plan.ringing.iter().map(|alarm| alarm.widget).collect()
    }

    #[test]
    fn no_quiet_holds_an_alarm_back() {
        let code = include_str!("ring.rs");
        let code = code.split("mod tests").next().unwrap_or_default();
        for word in ["quiet::", "fullscreen", "full_screen", "in_call", "busy"] {
            assert!(!code.contains(word), "an alarm asks about {word}");
        }
        // The system sounds have a volume of their own, which may be off.
        assert!(!code.contains("SND_SYSTEM"));
    }

    #[test]
    fn a_page_that_comes_late_still_finds_what_rings() {
        let mut plan = Plan::new(0);
        plan.set(7, vec![ring(1_000, ALARM)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        // Nobody listens yet: there is no app to tell.
        tell(&plan, None);
        let found = ringing();
        assert_eq!(found, plan.ringing);
        assert_eq!(
            found.first().map(|one| (one.widget, one.at)),
            Some((7, 1_000))
        );
        // Stopped from the toast, it is gone for the next one who asks.
        let (answer, sound) = plan.answer(7, false, 5_000);
        assert_eq!(sound, Some(Sound::Silence));
        tell(&plan, Some(answer));
        assert!(ringing().is_empty());
        assert_eq!(answered(7), Some(answer));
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
        let (answer, sound) = plan.answer(1, false, 200_500);
        assert_eq!(sound, Some(Sound::Silence));
        assert_eq!((answer.ring, answer.again), (Some(200_000), None));
        assert_eq!(plan.answer(1, false, 200_501).1, None);
        assert_eq!(plan.wait(200_501), None);
        assert_eq!(plan.turn(261_000), None);
    }

    #[test]
    fn a_snoozed_alarm_rings_again_in_ten_minutes_with_no_page_to_ask_for_it() {
        let mut plan = Plan::new(0);
        let start = 7 * 60 * MINUTE;
        let mut early = ring(start, ALARM);
        early.name = "Early train".into();
        plan.set(4, vec![early]);
        assert_eq!(plan.turn(start), Some(Sound::Over));
        let (answer, sound) = plan.answer(4, true, start + 20_000);
        assert_eq!(sound, Some(Sound::Silence));
        assert_eq!(answer.ring, Some(start));
        assert_eq!(answer.again, Some(start + SNOOZE));
        assert!(plan.ringing.is_empty());
        assert_eq!(plan.turn(start + SNOOZE - 1), None);
        assert_eq!(plan.turn(start + SNOOZE), Some(Sound::Over));
        assert_eq!(plan.ringing[0].name, "Early train");
        // The page is back and lists the same ring: it rings once.
        plan.set(4, vec![ring(start + SNOOZE, ALARM)]);
        assert_eq!(plan.turn(start + SNOOZE + 1), None);
        assert_eq!(plan.ringing[0].name, "Early train");
    }

    #[test]
    fn two_widgets_alarms_are_stopped_one_by_one() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(900, ALARM), ring(1_000, ALARM)]);
        plan.set(2, vec![ring(1_000, ALARM)]);
        assert_eq!(plan.turn(1_000), Some(Sound::Over));
        assert_eq!(who(&plan), [1, 2]);
        let (answer, sound) = plan.answer(1, false, 2_000);
        assert_eq!((answer.ring, sound), (Some(1_000), None));
        assert_eq!(who(&plan), [2]);
        assert_eq!(plan.answer(2, false, 2_000).1, Some(Sound::Silence));
    }

    #[test]
    fn a_snooze_that_comes_too_late_sets_nothing() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.turn(1_000);
        assert_eq!(plan.turn(61_000), Some(Sound::Silence));
        let (answer, sound) = plan.answer(1, true, 61_500);
        assert_eq!((answer.ring, sound), (None, None));
        assert_eq!(plan.wait(61_500), None);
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
