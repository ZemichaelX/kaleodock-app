//! Smart moments at run time (docs/smart-moments.md): the thread that
//! tells the rules (`kaleo_core::moments`) what happened and does what
//! they say.
//!
//! Nothing is polled. The thread sleeps until the next thing a moment
//! waits for (a meeting's start or end, quiet hours' start or end) and is
//! woken earlier by what the rest of the app hears from Windows: Do Not
//! Disturb changed, the player changed, the microphone or the camera
//! turned on or off, the calendar was read, the PC woke. With every
//! switch off it sleeps for good and the calendar is not looked at.
//!
//! Do Not Disturb is switched through the Control Center's own guarded
//! path, marked as Kaleo's own change (`tray::set_quiet_auto`). That mark
//! is what puts it back on every exit, a crash or a kill included, unless
//! the user has switched it by hand since (`crate::quiet`): this file
//! adds no exit path of its own.
//!
//! The switches are kept in `%LOCALAPPDATA%\KaleoDock\moments.json`.
//! Nothing here goes online, and a meeting's title is never logged.

#![allow(
    dead_code,
    reason = "called by the hooks and commands the lead adds (docs/smart-moments.md)"
)]

use kaleo_core::kept::{Found, KeptFile};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::moments::{
    Action, Booked, Event, Heard, Kept, Meeting, Moments, Press, Said, Switches, TurnedDown,
    clock_text, current, earlier_end, local_minute, next_change, offset_minutes, same_night,
};
use kaleo_core::win::calls::CallWatch;
use kaleo_core::win::clock;
use tauri::AppHandle;
use tracing::{info, warn};

use crate::ipc::QuietView;

/// How long after a switch Windows did not take the next try comes.
const RETRY: Duration = Duration::from_mins(1);
/// How many tries a switch gets before it waits for the next thing that
/// happens. Windows' Do Not Disturb can stay silent for minutes; it is
/// not asked for ever.
const RETRIES: u8 = 3;

/// What the thread is told.
enum Told {
    /// Do Not Disturb as Windows has it, once Windows has answered, and
    /// how many of Kaleo's own asks the tray's thread had handed on when
    /// it said so (`tray::quiet_asks_handed`).
    Quiet(bool, u64),
    /// Windows' Do Not Disturb is there for the first time, on or off
    /// ([`quiet_reached`]).
    QuietReached(bool),
    Music(Heard),
    Call(bool),
    /// The calendar was read again, or the PC woke: look at the time.
    Look,
    Switches(Switches),
    /// A button of the meeting's toast.
    EndFocus,
    KeepFocus,
    /// The Scene that turned Do Not Disturb on is left ([`holds_quiet`]).
    LeftByScene,
}

static THREAD: OnceLock<Sender<Told>> = OnceLock::new();
/// The switches as saved, for the Settings page.
static SWITCHES: Mutex<Option<Saved>> = Mutex::new(None);
/// Do Not Disturb as the tray last showed it.
static QUIET: Mutex<Option<QuietView>> = Mutex::new(None);
/// How many of Kaleo's asks the tray had handed on at the last news of Do
/// Not Disturb.
static QUIET_NEWS_HANDED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// A moment that is on wants Do Not Disturb.
static HOLDS: AtomicBool = AtomicBool::new(false);

/// When Do Not Disturb ends by a moment's doing, ms since 1970; 0 for no
/// such end (off, or the user's own).
static UNTIL_MS: AtomicU64 = AtomicU64::new(0);

/// Keeps the moment's end and tells those who name it when it changed:
/// the Island and the Notifications widget (KD-262).
fn keep_until(moments: &Moments) {
    // On the wall clock, so the nights the clocks change are right (KD-271).
    let until = moments
        .until_ms(now_ms(), crate::local::ring::shown)
        .unwrap_or(0);
    if UNTIL_MS.swap(until, Ordering::SeqCst) != until {
        crate::notifications::quiet_end_changed();
    }
}

/// When Do Not Disturb ends by itself, where Kaleo knows, ms since 1970:
/// the end set by hand for a while (the widget's "30 min") or a moment's
/// (a meeting's end, the end of quiet hours), whichever comes first.
/// `None` when the user or Windows switched it: there is no end to name.
pub fn quiet_until_ms() -> Option<u64> {
    let timed = crate::local::quiet_until::read().and_then(|(_, to)| u64::try_from(to).ok());
    let moment = Some(UNTIL_MS.load(Ordering::SeqCst)).filter(|until| *until != 0);
    earlier_end(timed, moment)
}
/// The microphone and camera watch runs.
static CALLS: OnceLock<()> = OnceLock::new();

struct Saved {
    kept: KeptFile,
    switches: Switches,
    /// What the user turned down by hand, as the file has it (KD-110).
    turned_down: TurnedDown,
}

impl Saved {
    /// Keeps the switches and what was left in the file. `what` names
    /// the change for the log.
    fn write(&mut self, what: &'static str) {
        let text = Kept {
            switches: self.switches,
            turned_down: self.turned_down,
        }
        .to_json();
        match self.kept.save(&text, now_ms()) {
            kaleo_core::kept::Saved::Written => {}
            kaleo_core::kept::Saved::WrittenBeside(_) => {
                info!(
                    "moments: the damaged moments.json was kept aside as a copy; a new one is written"
                );
            }
            // Held at the start: what this run shows isn't what the user
            // had, so it never goes into their file.
            kaleo_core::kept::Saved::LeftAlone => {
                warn!(
                    what,
                    "moments: kept until the dock quits; moments.json was held at the start"
                );
            }
            kaleo_core::kept::Saved::NotWritten(err) => {
                warn!(%err, what, "moments: not saved; kept until the dock quits");
            }
        }
    }
}

/// What the user turned down by hand changed (a switch by hand, "End
/// Focus", "Keep it on", or its reason ended): kept in the file, so it
/// holds over a restart for as long as the reason does (KD-110).
fn keep_turned_down(turned_down: TurnedDown) {
    let mut guard = SWITCHES.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(saved) = guard.as_mut() else {
        return;
    };
    let same = saved.turned_down.meeting == turned_down.meeting
        && match (saved.turned_down.night, turned_down.night) {
            (Some(one), Some(other)) => same_night(one, other),
            (None, None) => true,
            _ => false,
        };
    if same {
        return;
    }
    saved.turned_down = turned_down;
    saved.write("what was turned down by hand");
    info!(
        meeting = turned_down.meeting.is_some(),
        night = turned_down.night.is_some(),
        "moments: what the user turned down by hand is kept"
    );
}

fn tell(told: Told) {
    if let Some(thread) = THREAD.get() {
        let _ = thread.send(told);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// The local minute of the day.
fn minute_now() -> u16 {
    u16::try_from(clock::minutes_now() % 1440).unwrap_or(0)
}

/// Loads the switches and starts the thread. `say` shows a moment's toast
/// (the dock's toast, never the Island). Called once at start-up.
pub fn start(app: &AppHandle, say: fn(&AppHandle, &Said)) {
    let file = taskbar_guard::paths::data_dir().join("moments.json");
    // Missing, held and damaged are three answers (KD-101): only a
    // missing file is the user having switched nothing.
    let read = kaleo_core::patient::read_at_start(&file);
    // Value by value: one that is not understood costs only itself
    // (KD-130).
    let (kept, read) = KeptFile::open_each(file, read, Kept::parse_each);
    let Kept {
        switches,
        turned_down,
    } = read.unwrap_or_default();
    match kept.found() {
        Found::Held => {
            warn!("moments: moments.json is held by another program; left alone for this run");
            crate::not_read::tell(crate::not_read::File::Switches);
        }
        Found::Damaged => {
            warn!("moments: moments.json is damaged; kept aside when the switches are next saved");
        }
        Found::Partly => {
            warn!(
                "moments: a value in moments.json was not understood and took its default; the file is kept aside when the switches are next saved"
            );
        }
        Found::Missing | Found::Read => {}
    }
    info!(
        found = ?kept.found(),
        meeting_focus = switches.meeting_focus,
        pause_on_call = switches.pause_on_call,
        quiet_hours = switches.quiet_hours,
        "moments: loaded"
    );
    *SWITCHES.lock().unwrap_or_else(PoisonError::into_inner) = Some(Saved {
        kept,
        switches,
        turned_down,
    });
    // The calendar is read for "Focus when a meeting starts" only while
    // that moment is on.
    crate::calendar::needed(crate::calendar::For::Moments, switches.meeting_focus);
    let (sender, told) = channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("moments".into())
        .spawn(move || run(&app, say, &told, switches, turned_down));
    match spawned {
        Ok(_) => {
            let _ = THREAD.set(sender);
            if switches.pause_on_call {
                watch_calls();
            }
        }
        Err(err) => warn!(%err, "moments: no thread; Smart moments are off"),
    }
}

/// The switches, for the Settings page.
pub fn switches() -> Switches {
    SWITCHES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(|saved| saved.switches)
        .unwrap_or_default()
}

/// The user changed a switch or the hours: kept, then applied.
pub fn set_switches(switches: Switches) {
    {
        let mut guard = SWITCHES.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(saved) = guard.as_mut() else {
            return;
        };
        if saved.switches == switches {
            return;
        }
        saved.switches = switches;
        saved.write("the switches");
    }
    info!(
        meeting_focus = switches.meeting_focus,
        pause_on_call = switches.pause_on_call,
        quiet_hours = switches.quiet_hours,
        "moments: switches changed"
    );
    crate::calendar::needed(crate::calendar::For::Moments, switches.meeting_focus);
    if switches.pause_on_call {
        watch_calls();
    }
    tell(Told::Switches(switches));
}

/// What a piece of news about Do Not Disturb is to the moments
/// ([`Event::news`]): said while an ask of Kaleo's was still on its way to
/// Windows, it is not the answer.
fn quiet_news(on: bool, handed: u64, made: u64) -> Event {
    let event = Event::news(on, handed, made);
    if event != Event::Quiet(on) {
        info!(
            on,
            handed,
            made,
            "moments: Do Not Disturb as it was before Kaleo's last ask; waiting for its answer"
        );
    }
    event
}

/// The tray's Do Not Disturb, each time the tray tells the dock, and at
/// the end of each of its batches that changed nothing to show. Only a
/// state Windows has confirmed is passed on, and only when it is news: a
/// change, Windows' answer to a switch, or an ask of Kaleo's handed on
/// since the last news. That last one matters when the ask changed
/// nothing Windows shows (on asked for while it is on, with Windows out
/// of reach): no change follows it, and without this the rules would
/// wait for an answer that never comes.
///
/// Called on the tray's thread: the asks handed on so far are the ones
/// this state includes.
pub fn quiet_changed(view: QuietView) {
    use std::sync::atomic::Ordering;
    let was = QUIET
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(view);
    if view.pending {
        return;
    }
    let handed = crate::tray::quiet_asks_handed();
    let moved = QUIET_NEWS_HANDED.load(Ordering::SeqCst) != handed;
    if moved || was.is_none_or(|was| was.pending || was.on != view.on) {
        QUIET_NEWS_HANDED.store(handed, Ordering::SeqCst);
        tell(Told::Quiet(view.on, handed));
    }
}

/// Windows' thread says that a switch of Kaleo's landed (`on`) and that
/// Windows showed something else a moment later: the user's hand, which
/// follows as its own news through the tray. Said first, the rules take
/// the off for the user's and do not ask again.
///
/// Unlike [`quiet_changed`] this is not called on the tray's thread, so
/// the asks handed on by now can be more than this state includes.
/// `more_waiting` says that a later switch of Kaleo's is kept or waiting
/// on Windows' thread: the news is then from before Kaleo's last ask.
pub fn quiet_landed(on: bool, more_waiting: bool) {
    let handed = crate::tray::quiet_asks_handed();
    tell(Told::Quiet(
        on,
        handed.saturating_sub(u64::from(more_waiting)),
    ));
}

/// Windows' Do Not Disturb is there for the first time, on or off: until
/// now it was Kaleo's own quiet. Said before the tray can say how it is, so
/// the difference isn't taken for the user's hand (KD-200).
pub fn quiet_reached(windows_on: bool) {
    tell(Told::QuietReached(windows_on));
}

/// Whether a moment that is on wants Do Not Disturb. A Scene that is left
/// then leaves it on and says so ([`left_by_scene`]).
pub fn holds_quiet() -> bool {
    HOLDS.load(Ordering::SeqCst)
}

/// The Scene that turned Do Not Disturb on is left, and it is still on.
pub fn left_by_scene() {
    tell(Told::LeftByScene);
}

/// The current player changed, or started or stopped.
pub fn music_changed(heard: Heard) {
    tell(Told::Music(heard));
}

/// The calendar was read again, set or removed.
pub fn calendar_changed() {
    tell(Told::Look);
}

/// The PC woke, or its clock was set: a wait that was running is stale.
pub fn woke() {
    tell(Told::Look);
}

/// A button of the meeting's toast: "end" or "keep" (`Button::id`).
pub fn button(id: &str) {
    match id {
        "end" => tell(Told::EndFocus),
        "keep" => tell(Told::KeepFocus),
        _ => warn!("moments: a button nobody knows"),
    }
}

/// Starts the microphone and camera watch, once, the first time "Pause
/// music when a call starts" is on. It sleeps on Windows' own records and
/// never opens either device.
fn watch_calls() {
    if CALLS.set(()).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("moments calls".into())
        .spawn(|| {
            let Some(watch) = CallWatch::open() else {
                warn!("moments: Windows keeps no microphone or camera records here");
                return;
            };
            let mut on = watch.in_use();
            info!(on, "moments: watching the microphone and the camera");
            tell(Told::Call(on));
            while watch.wait() && !crate::exiting() {
                let now = watch.in_use();
                if now != on {
                    on = now;
                    info!(on, "moments: the microphone or the camera changed");
                    tell(Told::Call(on));
                }
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "moments: no thread to watch for calls");
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time in ms since 1970, clamped to zero and up"
)]
fn whole_ms(ms: f64) -> u64 {
    ms.max(0.0) as u64
}

/// The calendar's timed events. Not read at all while "Focus when a
/// meeting starts" is off.
fn booked(switches: Switches) -> Vec<Booked> {
    if !switches.meeting_focus {
        return Vec::new();
    }
    crate::calendar::read()
        .events
        .into_iter()
        .filter(|event| !event.all_day && event.end_ms > event.start_ms)
        .map(|event| Booked {
            title: event.title,
            start_ms: whole_ms(event.start_ms),
            end_ms: whole_ms(event.end_ms),
        })
        .collect()
}

/// The time now and the meeting that is on, as the rules take it.
fn look(booked: &[Booked]) -> Event {
    let (now, minute) = (now_ms(), minute_now());
    let meeting = current(booked, now).map(|event| Meeting {
        title: event.title.clone(),
        start_ms: event.start_ms,
        end_ms: event.end_ms,
        until: clock_text(
            local_minute(event.end_ms, offset_minutes(minute, now)),
            clock::format().hour12,
        ),
    });
    Event::Clock { minute, meeting }
}

/// Which player is current and whether it plays, asked of the player
/// itself: the player's own changes only arrive once something has started
/// its thread.
fn playing() -> Heard {
    crate::now_playing::heard()
}

fn run(
    app: &AppHandle,
    say: fn(&AppHandle, &Said),
    told: &Receiver<Told>,
    saved: Switches,
    turned_down: TurnedDown,
) {
    let mut switches = saved;
    // With what the user turned down by hand before the last quit, for
    // as long as its reason still holds (KD-110).
    let mut moments = Moments::restored(switches, turned_down, now_ms(), minute_now());
    let mut tries = 0u8;
    // The clock first, then Do Not Disturb as the tray already has it (if
    // this started second): the rules must know what time it is before
    // they hear how Do Not Disturb stands, or they take midnight for now.
    let _ = act(app, say, moments.on(look(&booked(switches))));
    let known = *QUIET.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(view) = known.filter(|view| !view.pending) {
        let _ = act(app, say, moments.on(Event::Quiet(view.on)));
    }
    HOLDS.store(moments.holds(), Ordering::SeqCst);
    keep_until(&moments);
    keep_turned_down(moments.turned_down(now_ms(), minute_now()));
    loop {
        let events = booked(switches);
        let mut wait =
            next_change(&switches, &events, now_ms(), minute_now()).map(Duration::from_millis);
        let retry = moments.missed() && tries < RETRIES;
        if retry {
            wait = Some(wait.map_or(RETRY, |wait| wait.min(RETRY)));
        }
        let heard = match wait {
            Some(wait) => told.recv_timeout(wait),
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if crate::exiting() {
            return;
        }
        let event = match heard {
            Ok(Told::Quiet(on, handed)) => quiet_news(on, handed, crate::tray::quiet_asks_made()),
            Ok(Told::QuietReached(on)) => Event::QuietReached(on),
            Ok(Told::Music(heard)) => Event::Music(heard),
            Ok(Told::Call(on)) => {
                if switches.pause_on_call {
                    moments.on(Event::Music(playing()));
                }
                Event::Call(on)
            }
            Ok(Told::Switches(new)) => {
                switches = new;
                Event::Switches(new)
            }
            Ok(Told::EndFocus) => Event::EndFocus,
            Ok(Told::KeepFocus) => Event::KeepFocus,
            Ok(Told::LeftByScene) => Event::LeftByScene,
            Ok(Told::Look) => look(&booked(switches)),
            Err(RecvTimeoutError::Timeout) => {
                if retry {
                    tries += 1;
                }
                look(&events)
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // "End Focus" is the user's word: a Scene doesn't keep it on then.
        let by_hand = event == Event::EndFocus;
        let mut actions = moments.on(event);
        if !by_hand
            && actions.contains(&Action::SetQuiet(false))
            && crate::scenes::take_over_quiet()
        {
            info!("moments: over, and the Scene that is on keeps Do Not Disturb");
            actions.retain(|action| *action != Action::SetQuiet(false));
            actions.extend(moments.on(Event::KeptByScene));
        }
        HOLDS.store(moments.holds(), Ordering::SeqCst);
        keep_until(&moments);
        keep_turned_down(moments.turned_down(now_ms(), minute_now()));
        // What a press did not do comes back as an event of its own.
        for event in act(app, say, actions) {
            let more = moments.on(event);
            let _ = act(app, say, more);
        }
        if !moments.missed() {
            tries = 0;
        }
    }
}

/// Does them, and returns what the rule has to hear of it.
fn act(app: &AppHandle, say: fn(&AppHandle, &Said), actions: Vec<Action>) -> Vec<Event> {
    let mut heard = Vec::new();
    for action in actions {
        match action {
            Action::SetQuiet(on) => {
                info!(on, "moments: switching Do Not Disturb");
                crate::tray::set_quiet_auto(on);
            }
            Action::KeepQuiet => {
                // As the tile's own switch: journaled as the user's, so
                // every exit leaves it on (KD-108).
                info!("moments: Do Not Disturb is the user's now; written down as their switch");
                crate::tray::set_quiet(true);
            }
            // A pause and a play, never the toggle, and to the player that
            // was playing, not to whichever is current now (KD-223).
            Action::PauseMusic(source) => {
                let pressed = crate::now_playing::press(&source, Press::Pause);
                info!(?pressed, "moments: pausing the music for a call");
                if !pressed.pause_is_ours() {
                    // It had stopped by itself: nothing to play again. A
                    // pause without an answer in time is still ours.
                    heard.push(Event::PauseNotSent);
                }
            }
            Action::PlayMusic(source) => {
                let pressed = crate::now_playing::press(&source, Press::Play);
                info!(?pressed, "moments: the call ended; playing the music again");
            }
            Action::Toast(said) => say(app, &said),
        }
    }
    heard
}
