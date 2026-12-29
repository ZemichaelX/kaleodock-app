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
//! An alarm that rang out with nobody pressing Stop or Snooze, or that was
//! due while the PC slept or was off, was missed (owner, 2026-12-22). It
//! never sounds; it is told until it is dismissed, its widget is removed or
//! the same alarm rings again. So that this survives a restart, the alarms
//! coming and the ones missed are kept in `alarms.json`, written only when
//! they change and gone with the last of them. A start that can't read that
//! file for three seconds goes without and leaves it alone; from a damaged
//! one it takes what is whole, and keeps a copy ([`file`]).
//!
//! The sounds are Windows' own files, played as they are; nothing is
//! installed, and Windows is told of nothing that could outlive the dock.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::widgets::FAR_ABOVE;
use kaleo_core::{found, patient, wall};
use serde::Serialize;
use tauri::AppHandle;
use tracing::{debug, info, warn};

use file::Read;

mod file;

/// How long an alarm rings if nobody stops it (`RINGS_FOR` in alarms.ts).
const RINGS_FOR: i64 = 60_000;
/// A ring this late stays silent: the PC was asleep or off. An alarm was
/// missed then.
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
    /// Which of the widget's alarms; 0 for a timer.
    pub id: u32,
    /// Over and over until it is stopped; otherwise once.
    pub alarm: bool,
    /// What the user called it; may be empty.
    pub name: String,
    /// What the clock shows at `at`, for an alarm that goes by the clock
    /// (`kaleo_core::wall`). A timer or a snoozed one is a stretch of time.
    pub wall: Option<i64>,
}

/// An alarm that rings now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ringing {
    pub widget: u32,
    id: u32,
    pub name: String,
    /// When it was set for.
    pub at: i64,
    until: i64,
}

/// One of a widget's alarms at one time: missed, or still to come.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Due {
    /// When it was set for.
    pub at: i64,
    pub widget: u32,
    id: u32,
    pub name: String,
    /// As [`Ring::wall`], while it is still to come.
    #[serde(skip_serializing_if = "Option::is_none")]
    wall: Option<i64>,
}

impl Due {
    fn is(&self, widget: u32, id: u32) -> bool {
        self.widget == widget && self.id == id
    }
}

impl From<&Ringing> for Due {
    fn from(alarm: &Ringing) -> Self {
        Self {
            at: alarm.at,
            widget: alarm.widget,
            id: alarm.id,
            name: alarm.name.clone(),
            wall: None,
        }
    }
}

/// What `alarms.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
struct Kept {
    coming: Vec<Due>,
    missed: Vec<Due>,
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
    /// The alarms nobody answered, each once, the oldest at the front.
    missed: Vec<Due>,
    /// The alarms that rang and that nobody answered, until the pages were
    /// told: one that rang is over in every time zone.
    rang_out: Vec<Due>,
}

impl Plan {
    fn new(now: i64) -> Self {
        Self {
            done: now,
            ..Self::default()
        }
    }

    /// An alarm rings within `soon`. A timer or a break only sounds, and
    /// never shows a toast; a ring that was dealt with is not coming.
    #[cfg_attr(
        not(windows),
        allow(
            dead_code,
            reason = "only Windows has the toast's window to make ahead"
        )
    )]
    fn alarm_within(&self, now: i64, soon: i64) -> bool {
        self.rings
            .values()
            .flatten()
            .any(|ring| ring.alarm && ring.at > self.done && ring.at - now <= soon)
    }

    /// Takes back what was kept for `widgets`, the Alarm widgets there are,
    /// or for every widget when not all of them are known (`None`): one this
    /// run can't see still has its alarms. What was due since then is dealt
    /// with at the next turn.
    fn open(&mut self, kept: Kept, widgets: Option<&[u32]>) {
        let there = |due: &Due| widgets.is_none_or(|widgets| widgets.contains(&due.widget));
        for due in kept.coming {
            if there(&due) {
                self.rings.entry(due.widget).or_default().push(Ring {
                    at: due.at,
                    id: due.id,
                    alarm: true,
                    name: due.name,
                    wall: due.wall,
                });
            }
        }
        self.missed = kept.missed;
        self.missed.retain(there);
        self.done = 0;
    }

    /// What to keep in case the app ends now. An alarm that rings then is
    /// one nobody answered. A widget that isn't saved keeps none: nobody
    /// could remove its alarm after a restart.
    fn kept(&self) -> Kept {
        let mut coming: Vec<Due> = self
            .rings
            .iter()
            .flat_map(|(widget, rings)| rings.iter().map(move |ring| (*widget, ring)))
            .filter(|(_, ring)| ring.alarm && ring.at > self.done)
            .map(|(widget, ring)| Due {
                at: ring.at,
                widget,
                id: ring.id,
                name: ring.name.clone(),
                wall: ring.wall,
            })
            .collect();
        coming.sort_by_key(|due| (due.at, due.widget, due.id));
        let mut missed = self.missed.clone();
        missed.extend(self.ringing.iter().map(Due::from));
        for dues in [&mut coming, &mut missed] {
            dues.retain(|due| due.widget <= FAR_ABOVE);
        }
        Kept { coming, missed }
    }

    /// `due` was missed: in place of the same alarm's last time.
    fn miss(&mut self, due: Due) {
        info!("rings: an alarm was missed");
        self.missed.retain(|old| !old.is(due.widget, due.id));
        self.missed.push(due);
        self.missed.sort_by_key(|due| (due.at, due.widget, due.id));
    }

    fn set(&mut self, widget: u32, mut rings: Vec<Ring>) {
        rings.truncate(MOST);
        if rings.is_empty() {
            self.rings.remove(&widget);
        } else {
            self.rings.insert(widget, rings);
        }
    }

    /// The PC may be in another time zone, whose clock `shown` is: an alarm
    /// for the clock's 07:00 rings at 07:00 there. One whose time the clock
    /// went past is the page's to plan for another day.
    fn time_set(&mut self, now: i64, shown: impl Fn(i64) -> i64) {
        let done = self.done;
        for rings in self.rings.values_mut() {
            rings.retain_mut(|ring| {
                let Some(wall) = ring.wall.filter(|_| ring.at > done) else {
                    return true;
                };
                match wall::moved(ring.at, wall, now, &shown) {
                    Some(at) => ring.at = at,
                    // One that was due while the PC was off is still missed.
                    None => return ring.at <= now,
                }
                true
            });
        }
    }

    /// What to play now, if that changes.
    fn turn(&mut self, now: i64) -> Option<Sound> {
        // The clock was set back: what is coming is coming again.
        self.done = self.done.min(now);
        let mut alarms: Vec<Ringing> = Vec::new();
        let mut late: Vec<Due> = Vec::new();
        let mut timer = false;
        for (widget, rings) in &self.rings {
            for ring in rings {
                if ring.at <= self.done || ring.at > now {
                    continue;
                }
                let too_late = now - ring.at >= TOO_LATE;
                if !ring.alarm {
                    timer |= !too_late;
                    continue;
                }
                if too_late {
                    late.push(Due {
                        at: ring.at,
                        widget: *widget,
                        id: ring.id,
                        name: ring.name.clone(),
                        wall: None,
                    });
                    continue;
                }
                alarms.push(Ringing {
                    widget: *widget,
                    id: ring.id,
                    name: ring.name.clone(),
                    at: ring.at,
                    until: now + RINGS_FOR,
                });
            }
        }
        self.done = now;
        let rang = !self.ringing.is_empty();
        // The one a widget rings last is the one it shows. Nobody answered
        // the others, nor one whose minute is up. (Two of a widget's due at
        // once are one ring, answered or missed as one.)
        let over =
            self.end(|old| old.until <= now || alarms.iter().any(|new| new.widget == old.widget));
        self.rang_out.extend(over.iter().cloned());
        late.extend(over);
        // The last time an alarm was due is the one that counts.
        late.sort_by_key(|due| due.at);
        for due in late {
            self.miss(due);
        }
        // One that rings again is no longer missed.
        self.missed
            .retain(|due| !alarms.iter().any(|new| due.is(new.widget, new.id)));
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

    /// `widget` was removed: it rings no more, what it missed is gone, and
    /// its alarm stops unless another widget's rings too.
    fn forget(&mut self, widget: u32, now: i64) -> Option<Sound> {
        self.missed.retain(|due| due.widget != widget);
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
                id: alarm.id,
                alarm: true,
                name: alarm.name,
                wall: None,
            });
        }
        (answer, self.silence(now))
    }

    /// Takes `widget`'s alarm out of those that ring.
    fn quiet(&mut self, widget: u32) -> Option<Ringing> {
        let place = self.ringing.iter().position(|one| one.widget == widget)?;
        Some(self.ringing.remove(place))
    }

    /// Takes the alarms that are `over` out of those that ring.
    fn end(&mut self, over: impl Fn(&Ringing) -> bool) -> Vec<Due> {
        let (over, ringing): (Vec<_>, Vec<_>) = std::mem::take(&mut self.ringing)
            .into_iter()
            .partition(over);
        self.ringing = ringing;
        over.iter().map(Due::from).collect()
    }

    /// The sound ends with the last alarm.
    fn silence(&mut self, now: i64) -> Option<Sound> {
        for due in self.end(|alarm| alarm.until <= now) {
            self.rang_out.push(due.clone());
            self.miss(due);
        }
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
    /// The app started, with these Alarm widgets; `None` when the user may
    /// have others.
    Open(Option<Vec<u32>>),
    /// The missed alarms were dismissed.
    Seen,
    Set(u32, Vec<Ring>),
    Forget(u32),
    TimeSet,
    Once,
    Answer {
        widget: u32,
        snooze: bool,
    },
}

static BELL: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
static LEFT_ALONE: AtomicBool = AtomicBool::new(false);

/// What a page asks for when it loads: an alarm may be ringing, or may have
/// been answered while the page was let go.
struct Board {
    ringing: Vec<Ringing>,
    missed: Vec<Due>,
    answers: Vec<Answer>,
}

static BOARD: Mutex<Board> = Mutex::new(Board {
    ringing: Vec::new(),
    missed: Vec::new(),
    answers: Vec::new(),
});

fn board() -> MutexGuard<'static, Board> {
    BOARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The alarms that ring now, the first to ring at the front.
pub fn ringing() -> Vec<Ringing> {
    board().ringing.clone()
}

/// The alarms that were missed and not dismissed, the oldest at the front.
pub fn missed() -> Vec<Due> {
    board().missed.clone()
}

/// The missed alarms were dismissed.
pub fn seen() {
    ask(Ask::Seen, false);
}

/// The app started, with these Alarm widgets, or `None` when the user may
/// have others this run doesn't know of: then every alarm that was kept
/// rings and stays kept. What was due while it wasn't running was missed.
/// Without any kept, nothing starts.
pub fn start(app: &AppHandle, widgets: Option<Vec<u32>>) {
    let _ = APP.set(app.clone());
    if !matches!(path().try_exists(), Ok(false)) {
        ask(Ask::Open(widgets), true);
    }
}

/// This run keeps nothing: the app started without the user's settings. Said
/// before [`start`], whose alarms ring all the same; the file they are in
/// stays as it is for the next start.
pub fn leave_kept() {
    LEFT_ALONE.store(true, Ordering::SeqCst);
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

/// The PC's clock or its time zone was set.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn time_set() {
    ask(Ask::TimeSet, false);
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

/// What the PC's clock shows at `at` (`kaleo_core::wall`).
#[cfg(windows)]
pub fn shown(at: i64) -> i64 {
    kaleo_core::win::clock::shown(at)
}

#[cfg(not(windows))]
pub fn shown(at: i64) -> i64 {
    at
}

fn path() -> PathBuf {
    taskbar_guard::paths::data_dir().join("alarms.json")
}

/// The plan, and the file it is kept in.
struct Bell {
    plan: Plan,
    kept: Kept,
    file: PathBuf,
    /// The file was there at the start but couldn't be read, so it is left
    /// as it is: alarms ring in this run and aren't kept.
    not_read: bool,
    /// How the file was read, until a copy of one that isn't whole is kept.
    /// Nothing is written over it before.
    read: Read,
    /// What the clock shows at a moment.
    shown: fn(i64) -> i64,
}

impl Bell {
    fn new(file: PathBuf, now: i64) -> Self {
        Self {
            plan: Plan::new(now),
            kept: Kept::default(),
            file,
            not_read: false,
            read: Read::Whole,
            shown,
        }
    }

    /// Does what was asked, or with `None` what the time asks for. Returns
    /// what to play now, if that changes, and the answer to an alarm.
    fn hear(&mut self, ask: Option<Ask>, now: i64) -> (Option<Sound>, Option<Answer>) {
        let plan = &mut self.plan;
        let sound = match ask {
            Some(Ask::Open(widgets)) => {
                match file::read(&self.file) {
                    Ok((old, read)) => {
                        plan.open(old.clone(), widgets.as_deref());
                        plan.time_set(now, self.shown);
                        self.kept = old;
                        self.read = read;
                    }
                    Err(err) => {
                        warn!(%err, "rings: the file can't be read, it is left alone");
                        self.not_read = true;
                    }
                }
                plan.turn(now)
            }
            Some(Ask::Seen) => {
                plan.missed.clear();
                None
            }
            Some(Ask::Set(widget, rings)) => {
                // After a sleep the page may be first to wake, and no longer
                // lists what was due meanwhile.
                let due = plan.turn(now);
                plan.set(widget, rings);
                plan.turn(now).or(due)
            }
            Some(Ask::Forget(widget)) => {
                // Its number may be a new widget's one day.
                board().answers.retain(|answer| answer.widget != widget);
                plan.forget(widget, now)
            }
            Some(Ask::TimeSet) => {
                // First what was due by the clock as it was.
                let due = plan.turn(now);
                plan.time_set(now, self.shown);
                plan.turn(now).or(due)
            }
            Some(Ask::Once) => plan.ringing.is_empty().then_some(Sound::Once),
            Some(Ask::Answer { widget, snooze }) => {
                let (said, sound) = plan.answer(widget, snooze, now);
                return (sound, Some(said));
            }
            None => plan.turn(now),
        };
        (sound, None)
    }

    /// Writes the file if what is in it changed, unless it is `left_alone`
    /// or couldn't be read. One that can't be written now is tried again at
    /// the next turn. One that wasn't whole goes aside first, and what could
    /// be read is written anew at once, so the next start finds a whole one.
    /// Returns whether a damaged one went aside: the user is to be told.
    fn keep(&mut self, left_alone: bool) -> bool {
        let new = self.plan.kept();
        if left_alone || self.not_read || (new == self.kept && self.read == Read::Whole) {
            return false;
        }
        let was = self.read;
        if was != Read::Whole {
            if let Err(err) = found::set_aside(&self.file) {
                warn!(%err, "rings: the file isn't whole and can't be put aside, it is left alone for now");
                return false;
            }
            warn!(
                ?was,
                "rings: the file wasn't whole; it is put aside for a new one"
            );
            self.read = Read::Whole;
            self.kept = Kept::default();
        }
        if new != self.kept {
            match patient::patiently(|| file::write(&self.file, &new)) {
                Ok(()) => self.kept = new,
                Err(err) => warn!(%err, "rings: not kept for now, a restart forgets them"),
            }
        }
        was == Read::Damaged
    }
}

fn run(asked: &Receiver<Ask>) {
    let mut bell = Bell::new(path(), now());
    loop {
        let ask = match bell.plan.wait(now()) {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(wait) => asked.recv_timeout(wait),
        };
        let (sound, answer) = match ask {
            Ok(ask) => bell.hear(Some(ask), now()),
            Err(RecvTimeoutError::Timeout) => bell.hear(None, now()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(sound) = sound {
            debug!(?sound, "rings");
            play(sound);
        }
        #[cfg(windows)]
        if bell.not_read {
            crate::not_read::tell(crate::not_read::File::Alarms);
        }
        // First what is on screen: the file may take a moment.
        for due in std::mem::take(&mut bell.plan.rang_out) {
            let over = Answer {
                widget: due.widget,
                at: due.at,
                ring: Some(due.at),
                again: None,
            };
            tell(&bell.plan, Some(over));
        }
        tell(&bell.plan, answer);
        // An alarm rings soon: the window of Kaleo's toast is made ahead,
        // so its toast is on time. While a ring is coming this thread
        // looks at the clock at least every `LOOK_AGAIN`, so twice that is
        // never missed. An alarm that is already late (the PC was off)
        // has its window made by its toast.
        #[cfg(windows)]
        if bell.plan.alarm_within(now(), 2 * LOOK_AGAIN) {
            crate::notifications::expect();
        }
        let damaged = bell.keep(LEFT_ALONE.load(Ordering::SeqCst));
        #[cfg(windows)]
        if damaged {
            crate::not_read::tell(crate::not_read::File::DamagedAlarms);
        }
        #[cfg(not(windows))]
        let _ = damaged;
    }
}

/// Shows the pages what changed.
fn tell(plan: &Plan, answer: Option<Answer>) {
    let (news, missed) = {
        let mut board = board();
        if let Some(answer) = answer {
            board.answers.retain(|old| old.widget != answer.widget);
            board.answers.push(answer);
        }
        let news = board.ringing != plan.ringing;
        if news {
            board.ringing.clone_from(&plan.ringing);
        }
        let missed = board.missed != plan.missed;
        if missed {
            board.missed.clone_from(&plan.missed);
        }
        (news, missed)
    };
    let Some(app) = APP.get() else { return };
    if let Some(answer) = answer {
        crate::ipc::alarm_answered(app, answer);
    }
    if news {
        crate::ipc::alarms_ringing(app, ringing());
    }
    if missed {
        crate::ipc::alarms_missed(app, self::missed());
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
#[allow(clippy::unwrap_used, reason = "a failed test may panic")]
mod tests {
    use super::file::write;
    use super::*;
    use std::path::Path;

    fn read(path: &Path) -> std::io::Result<Kept> {
        file::read(path).map(|(kept, _)| kept)
    }

    /// This file and `ring/file.rs`, without their tests.
    fn code() -> String {
        [include_str!("ring.rs"), include_str!("ring/file.rs")]
            .map(|code| code.split("mod tests").next().unwrap_or_default())
            .concat()
    }

    const ALARM: bool = true;
    const TIMER: bool = false;

    fn ring(at: i64, alarm: bool) -> Ring {
        Ring {
            at,
            id: 1,
            alarm,
            name: String::new(),
            wall: None,
        }
    }

    fn who(plan: &Plan) -> Vec<u32> {
        plan.ringing.iter().map(|alarm| alarm.widget).collect()
    }

    #[test]
    fn only_an_alarm_that_rings_soon_wants_the_toasts_window_ahead() {
        const SOON: i64 = 2 * LOOK_AGAIN;
        let mut plan = Plan::new(0);
        // A timer only sounds, even one that is due now.
        plan.set(1, vec![ring(1_000, TIMER)]);
        assert!(!plan.alarm_within(1_000, SOON));
        // An alarm in an hour is not soon.
        plan.set(2, vec![ring(3_600_000, ALARM)]);
        assert!(!plan.alarm_within(0, SOON));
        // The same alarm, a minute before it rings.
        assert!(plan.alarm_within(3_540_000, SOON));
        // Once it has rung it is not coming any more.
        let _ = plan.turn(3_600_000);
        assert!(!plan.alarm_within(3_600_000, SOON));
    }

    #[test]
    fn no_quiet_holds_an_alarm_back() {
        let code = code();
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

    /// Alarm `id`, called `name`.
    fn called(at: i64, id: u32, name: &str) -> Ring {
        Ring {
            at,
            id,
            alarm: ALARM,
            name: name.into(),
            wall: None,
        }
    }

    const HOUR: i64 = 60 * MINUTE;

    /// The clock of a zone so many hours east of UTC.
    fn east(hours: i64) -> impl Fn(i64) -> i64 {
        move |at| at + hours * HOUR
    }

    /// One for the clock's 07:00 on the second day of 1970.
    fn at_seven(zone: i64) -> Ring {
        Ring {
            wall: Some(31 * HOUR),
            ..ring((31 - zone) * HOUR, ALARM)
        }
    }

    #[test]
    fn an_alarm_for_seven_rings_at_seven_wherever_the_pc_is() {
        // In Berlin the evening before, one hour east; then in Tokyo.
        let evening = 20 * HOUR;
        let mut plan = Plan::new(evening);
        plan.set(1, vec![at_seven(1)]);
        // A snoozed one is ten minutes, a timer its length, in any zone.
        plan.set(
            2,
            vec![ring(evening + HOUR, ALARM), ring(evening + HOUR, TIMER)],
        );
        plan.time_set(evening, east(9));
        assert_eq!(plan.rings[&1][0].at, 22 * HOUR);
        assert_eq!(plan.rings[&2][0].at, evening + HOUR);
        assert_eq!(plan.rings[&2][1].at, evening + HOUR);
        assert_eq!(plan.turn(22 * HOUR), Some(Sound::Over));
        assert_eq!(who(&plan), [1]);
        // Back in Berlin it is over: it rang.
        plan.time_set(23 * HOUR, east(1));
        assert_eq!(plan.turn(30 * HOUR), Some(Sound::Silence));
        assert_eq!(who(&plan), Vec::<u32>::new());
    }

    #[test]
    fn one_the_clock_went_past_is_the_pages_to_plan() {
        let mut plan = Plan::new(23 * HOUR);
        plan.set(1, vec![at_seven(1)]);
        plan.time_set(23 * HOUR, east(9));
        assert_eq!(plan.turn(40 * HOUR), None);
        assert_eq!(missed_at(&plan), []);
    }

    #[test]
    fn a_pc_that_starts_in_another_zone_has_its_alarms_there() {
        let evening = 20 * HOUR;
        let mut plan = Plan::new(evening);
        plan.set(1, vec![at_seven(1)]);
        let start = |now: i64, zone: i64| {
            let mut again = Plan::new(now);
            again.open(plan.kept(), Some(&[1]));
            again.time_set(now, east(zone));
            let sound = again.turn(now);
            (again, sound)
        };
        // Past seven in Berlin, but not yet in New York.
        let (mut west, sound) = start(33 * HOUR, -5);
        assert_eq!((sound, missed_at(&west)), (None, vec![]));
        assert_eq!(west.turn(36 * HOUR), Some(Sound::Over));
        // Past it in Berlin, where the PC still is: missed.
        let (home, _) = start(33 * HOUR, 1);
        assert_eq!(missed_at(&home), [(1, 1, 30 * HOUR)]);
        // Not yet seven in Berlin and past it in Tokyo: for another day.
        let (tokyo, sound) = start(25 * HOUR, 9);
        assert_eq!((sound, missed_at(&tokyo)), (None, vec![]));
        assert!(tokyo.kept().coming.is_empty());
    }

    #[test]
    fn the_pages_hear_which_alarm_rang_out() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(HOUR, ALARM), ring(2 * HOUR, ALARM)]);
        let _ = plan.turn(HOUR);
        assert!(plan.rang_out.is_empty());
        let _ = plan.turn(HOUR + RINGS_FOR);
        assert_eq!(plan.rang_out.len(), 1);
        assert_eq!(plan.rang_out[0].at, HOUR);
        // One that was due while the PC slept never rang.
        let _ = plan.turn(5 * HOUR);
        assert_eq!((plan.rang_out.len(), plan.missed.len()), (1, 1));
    }

    fn missed_at(plan: &Plan) -> Vec<(u32, u32, i64)> {
        plan.missed
            .iter()
            .map(|due| (due.widget, due.id, due.at))
            .collect()
    }

    /// The app ends and starts again at `now`, its widgets still `widgets`.
    fn restarted(plan: &Plan, widgets: &[u32], now: i64) -> (Plan, Option<Sound>) {
        let mut next = Plan::new(now);
        next.open(plan.kept(), Some(widgets));
        let sound = next.turn(now);
        (next, sound)
    }

    #[test]
    fn an_alarm_nobody_answers_is_missed_until_it_is_dismissed() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.turn(1_000);
        assert!(plan.missed.is_empty(), "it still rings");
        assert_eq!(plan.turn(61_000), Some(Sound::Silence));
        assert_eq!(missed_at(&plan), [(1, 1, 1_000)]);
        // It stays, and never sounds.
        assert_eq!(plan.turn(9 * RINGS_FOR), None);
        assert_eq!(missed_at(&plan), [(1, 1, 1_000)]);
        assert_eq!(plan.wait(9 * RINGS_FOR), None, "nothing to wake for");
        plan.missed.clear();
        assert_eq!(plan.kept(), Kept::default());
    }

    #[test]
    fn an_alarm_that_was_answered_isn_t_missed() {
        for snooze in [false, true] {
            let mut plan = Plan::new(0);
            plan.set(1, vec![ring(1_000, ALARM)]);
            plan.turn(1_000);
            plan.answer(1, snooze, 2_000);
            plan.turn(62_000);
            assert!(plan.missed.is_empty());
        }
    }

    #[test]
    fn what_passed_while_the_pc_slept_is_missed_and_stays_silent() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.set(2, vec![ring(1_000, TIMER)]);
        assert_eq!(plan.turn(3_600_000), None);
        assert_eq!(missed_at(&plan), [(1, 1, 1_000)], "a timer isn't an alarm");
        assert_eq!(plan.wait(3_600_000), None);
    }

    #[test]
    fn an_alarm_the_pc_fell_asleep_under_is_missed() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.turn(1_000);
        assert_eq!(plan.turn(3_600_000), Some(Sound::Silence));
        assert_eq!(missed_at(&plan), [(1, 1, 1_000)]);
    }

    #[test]
    fn what_was_due_while_the_app_wasn_t_running_is_missed() {
        let mut plan = Plan::new(0);
        plan.set(
            1,
            vec![called(5_000, 1, "Early train"), ring(9_000_000, ALARM)],
        );
        plan.turn(1_000);
        let (plan, sound) = restarted(&plan, &[1], 3_600_000);
        assert_eq!(sound, None);
        assert_eq!(missed_at(&plan), [(1, 1, 5_000)]);
        assert_eq!(plan.missed[0].name, "Early train");
        // Again: it is still there, once. The page may not have come yet.
        let (mut plan, _) = restarted(&plan, &[1], 3_700_000);
        assert_eq!(missed_at(&plan), [(1, 1, 5_000)]);
        assert_eq!(plan.turn(9_000_000), Some(Sound::Over));
        assert!(plan.missed.is_empty(), "the same alarm rings");
    }

    #[test]
    fn an_alarm_due_just_before_the_app_starts_rings() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(5_000, ALARM)]);
        let (plan, sound) = restarted(&plan, &[1], 20_000);
        assert_eq!((sound, who(&plan)), (Some(Sound::Over), vec![1]));
        // Quit while it rings, with nobody answering: missed, not rung anew.
        let (plan, sound) = restarted(&plan, &[1], 30_000);
        assert_eq!((sound, missed_at(&plan)), (None, vec![(1, 1, 5_000)]));
    }

    #[test]
    fn a_widget_that_is_gone_when_the_app_starts_missed_nothing() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(5_000, ALARM), called(9_000_000, 2, "")]);
        plan.turn(3_600_000);
        let (plan, _) = restarted(&plan, &[2], 9_100_000);
        assert_eq!(plan.kept(), Kept::default());
    }

    #[test]
    fn each_alarm_is_missed_once_and_the_last_time_counts() {
        let mut plan = Plan::new(0);
        plan.set(
            1,
            vec![
                called(3_000, 1, ""),
                called(1_000, 1, ""),
                called(2_000, 2, ""),
            ],
        );
        plan.set(2, vec![called(500, 1, "")]);
        assert_eq!(plan.turn(3_600_000), None);
        assert_eq!(
            missed_at(&plan),
            [(2, 1, 500), (1, 2, 2_000), (1, 1, 3_000)]
        );
        // Removing a widget takes its own along.
        plan.forget(1, 3_600_000);
        assert_eq!(missed_at(&plan), [(2, 1, 500)]);
    }

    #[test]
    fn an_alarm_another_one_of_its_widget_cuts_short_is_missed() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![called(60_000, 1, ""), called(120_000, 2, "")]);
        plan.turn(60_020);
        assert_eq!(plan.turn(120_000), Some(Sound::Over));
        assert_eq!(missed_at(&plan), [(1, 1, 60_000)]);
    }

    #[test]
    fn an_alarm_whose_minute_ends_as_another_is_answered_is_missed() {
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(1_000, ALARM)]);
        plan.set(2, vec![ring(1_500, ALARM)]);
        plan.turn(1_000);
        plan.turn(1_500);
        assert_eq!(plan.answer(2, false, 61_200).1, Some(Sound::Silence));
        assert_eq!(missed_at(&plan), [(1, 1, 1_000)]);
    }

    #[test]
    fn what_is_kept_is_written_whole_and_goes_with_the_last_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("alarms.json");
        assert_eq!(read(&path).unwrap(), Kept::default());
        let mut plan = Plan::new(0);
        plan.set(1, vec![ring(5_000, ALARM), ring(6_000, TIMER)]);
        let kept = plan.kept();
        assert_eq!(kept.coming.len(), 1, "the page keeps its timers");
        write(&path, &kept).unwrap();
        assert_eq!(read(&path).unwrap(), kept);
        write(&path, &Kept::default()).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        // Nothing to take away is no error.
        write(&path, &Kept::default()).unwrap();
    }

    /// Settings with `ours`, the Alarm widget this version can see, and one in
    /// a Scene that only a newer version knows of.
    const NEWER: &str = r#"{
        "version": 99,
        "widgets": { "items": [{ "id": 1, "kind": "alarm", "size": "M", "x": 24, "y": 24 }] },
        "scenes": { "scenes": { "night": { "set": { "widgets": { "items": [
            { "id": 5, "kind": "alarm", "size": "M", "x": 24, "y": 24 }
        ] } } } } }
    }"#;

    /// alarms.json in `dir`, with an alarm of widgets 1 and 5.
    fn with_alarms(dir: &Path) -> Bell {
        let mut plan = Plan::new(0);
        plan.set(1, vec![called(50_000, 1, "Early train")]);
        plan.set(5, vec![called(90_000, 2, "Wind down")]);
        let file = dir.join("alarms.json");
        write(&file, &plan.kept()).unwrap();
        Bell::new(file, 0)
    }

    /// KD-063: settings.json was held by another program at the start.
    #[test]
    fn an_alarm_rings_in_a_run_without_the_users_settings_and_its_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        let mut bell = with_alarms(dir.path());
        let before = std::fs::read(&bell.file).unwrap();
        let mut hear = |ask, now| {
            let said = bell.hear(ask, now);
            bell.keep(true);
            assert_eq!(std::fs::read(&bell.file).unwrap(), before);
            (said.0, who(&bell.plan))
        };
        assert_eq!(hear(Some(Ask::Open(None)), 10_000), (None, vec![]));
        assert_eq!(hear(None, 50_000), (Some(Sound::Over), vec![1]));
        let stop = Ask::Answer {
            widget: 1,
            snooze: false,
        };
        assert_eq!(hear(Some(stop), 51_000), (Some(Sound::Silence), vec![]));
        // One set in this run rings too, and isn't kept either.
        let new = Ask::Set(FAR_ABOVE + 1, vec![ring(60_000, ALARM)]);
        assert_eq!(hear(Some(new), 52_000), (None, vec![]));
        assert_eq!(hear(None, 60_000), (Some(Sound::Over), vec![FAR_ABOVE + 1]));
        // The next start has all of it.
        let mut next = Bell::new(bell.file.clone(), 0);
        next.hear(Some(Ask::Open(Some(vec![1, 5]))), 20_000);
        assert_eq!(next.plan.kept(), read(&next.file).unwrap());
        assert_eq!(next.plan.kept().coming.len(), 2);
    }

    /// KD-062 for alarms.json: another program holds it as the app starts.
    /// A folder in its place can't be read either.
    #[test]
    fn a_file_that_cannot_be_read_at_the_start_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mut bell = with_alarms(dir.path());
        let before = std::fs::read(&bell.file).unwrap();
        let aside = dir.path().join("aside");
        std::fs::rename(&bell.file, &aside).unwrap();
        std::fs::create_dir(&bell.file).unwrap();

        bell.hear(Some(Ask::Open(Some(vec![1, 5]))), 10_000);
        assert!(bell.not_read);
        // Free again, and still nothing is written to it. The widget's page
        // says when its alarm rings, and it does.
        std::fs::remove_dir(&bell.file).unwrap();
        std::fs::rename(&aside, &bell.file).unwrap();
        let mut hear = |ask, now| {
            let said = bell.hear(ask, now);
            bell.keep(false);
            assert_eq!(std::fs::read(&bell.file).unwrap(), before);
            (said.0, who(&bell.plan))
        };
        let set = Ask::Set(1, vec![called(50_000, 1, "Early train")]);
        assert_eq!(hear(Some(set), 11_000), (None, vec![]));
        assert_eq!(hear(None, 50_000), (Some(Sound::Over), vec![1]));
        assert_eq!(hear(Some(Ask::Forget(1)), 51_000).1, Vec::<u32>::new());

        // The next start has all of it, and keeps again.
        let mut next = Bell::new(bell.file.clone(), 0);
        next.hear(Some(Ask::Open(Some(vec![1, 5]))), 20_000);
        assert!(!next.not_read);
        assert_eq!(next.plan.kept().coming.len(), 2);
        next.hear(Some(Ask::Forget(1)), 21_000);
        next.keep(false);
        assert_eq!(read(&next.file).unwrap().coming.len(), 1);
    }

    /// The copies of a damaged file in `dir`.
    fn copies(dir: &Path) -> Vec<Vec<u8>> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| {
                let name = entry.file_name().into_string().unwrap();
                name.starts_with("alarms.corrupt-")
            })
            .map(|entry| std::fs::read(entry.path()).unwrap())
            .collect()
    }

    /// KD-127: the next alarm was written over a damaged file.
    #[test]
    fn a_damaged_file_is_kept_as_a_copy_and_what_is_whole_still_rings() {
        let whole = {
            let dir = tempfile::tempdir().unwrap();
            std::fs::read(&with_alarms(dir.path()).file).unwrap()
        };
        let second = whole
            .windows(8)
            .rposition(|at| at == b"\"widget\"")
            .unwrap();
        // Cut short in the second alarm, empty, and only zeros.
        for (bytes, left) in [
            (whole[..second].to_vec(), 1),
            (Vec::new(), 0),
            (vec![0; whole.len()], 0),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let mut bell = with_alarms(dir.path());
            std::fs::write(&bell.file, &bytes).unwrap();
            bell.hear(Some(Ask::Open(Some(vec![1, 5]))), 10_000);
            assert!(bell.keep(false), "the user is told");
            assert_eq!(copies(dir.path()), std::slice::from_ref(&bytes));
            assert_eq!(read(&bell.file).unwrap().coming.len(), left);
            // A new alarm goes beside what was left, and once is enough.
            bell.hear(Some(Ask::Set(5, vec![ring(90_000, ALARM)])), 11_000);
            assert!(!bell.keep(false));
            assert_eq!(read(&bell.file).unwrap().coming.len(), left + 1);
            let mut next = Bell::new(bell.file.clone(), 0);
            next.hear(Some(Ask::Open(Some(vec![1, 5]))), 20_000);
            assert!(!next.keep(false), "the next start finds a whole one");
            assert_eq!(copies(dir.path()), [bytes]);
            if left == 1 {
                assert_eq!(next.hear(None, 50_000).0, Some(Sound::Over));
                assert_eq!(who(&next.plan), [1]);
            }
        }
    }

    #[test]
    fn a_run_without_the_users_settings_leaves_a_damaged_file_too() {
        let dir = tempfile::tempdir().unwrap();
        let mut bell = with_alarms(dir.path());
        std::fs::write(&bell.file, "{").unwrap();
        bell.hear(Some(Ask::Open(None)), 10_000);
        bell.hear(Some(Ask::Set(1, vec![ring(50_000, ALARM)])), 11_000);
        assert!(!bell.keep(true));
        assert_eq!(std::fs::read(&bell.file).unwrap(), b"{");
        assert!(copies(dir.path()).is_empty());
    }

    #[test]
    fn a_newer_versions_file_is_copied_without_a_word() {
        let dir = tempfile::tempdir().unwrap();
        let mut bell = with_alarms(dir.path());
        let newer =
            r#"{"coming":[{"at":50000,"widget":1,"id":1,"name":"","sound":2}],"missed":[]}"#;
        std::fs::write(&bell.file, newer).unwrap();
        bell.hear(Some(Ask::Open(None)), 10_000);
        assert!(!bell.keep(false));
        assert_eq!(copies(dir.path()), [newer.as_bytes()]);
        assert_eq!(read(&bell.file).unwrap().coming.len(), 1);
    }

    #[test]
    fn a_write_that_fails_is_tried_again_at_the_next_turn() {
        let dir = tempfile::tempdir().unwrap();
        let mut bell = Bell::new(dir.path().join("alarms.json"), 0);
        std::fs::create_dir(&bell.file).unwrap();
        bell.hear(Some(Ask::Set(1, vec![ring(50_000, ALARM)])), 10_000);
        bell.keep(false);
        std::fs::remove_dir(&bell.file).unwrap();
        bell.hear(None, 20_000);
        bell.keep(false);
        assert_eq!(read(&bell.file).unwrap().coming.len(), 1);
    }

    /// KD-063: settings.json is from a newer version.
    #[test]
    fn an_alarm_of_a_widget_this_version_cannot_see_survives_a_change_to_another() {
        use kaleo_core::settings::{LoadOutcome, SettingsStore};
        use kaleo_core::widgets::WidgetKind;

        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::in_dir(dir.path());
        std::fs::write(store.path(), NEWER).unwrap();
        let (settings, outcome) = store.load();
        assert!(matches!(outcome, LoadOutcome::NewerVersionKept { .. }));
        let alarms = settings.widgets.items.iter();
        let seen: Vec<u32> = alarms
            .filter(|item| item.kind == WidgetKind::Alarm)
            .map(|item| item.id)
            .collect();
        assert_eq!(seen, [1], "the Scene's own isn't seen");

        let mut bell = with_alarms(dir.path());
        bell.hear(Some(Ask::Open(None)), 10_000);
        bell.keep(false);
        // The user moves the one they see to later, and sets one on a new
        // widget, which is not saved.
        let later = vec![called(70_000, 1, "Early train")];
        bell.hear(Some(Ask::Set(1, later)), 11_000);
        bell.keep(false);
        let new = vec![ring(80_000, ALARM)];
        bell.hear(Some(Ask::Set(FAR_ABOVE + 1, new)), 12_000);
        bell.keep(false);
        let kept = |bell: &Bell| -> Vec<(u32, i64)> {
            let coming = read(&bell.file).unwrap().coming;
            coming.iter().map(|due| (due.widget, due.at)).collect()
        };
        assert_eq!(kept(&bell), [(1, 70_000), (5, 90_000)]);
        // It rings here too, and removing the other leaves it.
        bell.hear(Some(Ask::Forget(1)), 13_000);
        bell.keep(false);
        assert_eq!(kept(&bell), [(5, 90_000)]);
        bell.hear(Some(Ask::Forget(FAR_ABOVE + 1)), 14_000);
        assert_eq!(bell.hear(None, 90_000).0, Some(Sound::Over));
        assert_eq!(who(&bell.plan), [5]);
    }

    #[test]
    fn the_log_never_says_which_alarm() {
        let code = code();
        let said: Vec<&str> = ["info!(", "warn!(", "debug!("]
            .iter()
            .flat_map(|say| code.split(say).skip(1))
            .filter_map(|rest| rest.split(");").next())
            .collect();
        assert!(said.contains(&"\"rings: an alarm was missed\""));
        for line in said {
            for word in ["name", ".at", "due", "widget", "ringing", "missed)"] {
                assert!(!line.contains(word), "the log would say {word}");
            }
        }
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
