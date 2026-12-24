//! Do Not Disturb from the Control Center (decisions in
//! docs/research-system-features.md).
//!
//! Windows' own setting is switched through `taskbar_guard::quiet`, which
//! journals who made each change before it lands. The exit rule (owner,
//! 2026-12-22): a switch by hand (the tile, Windows' own button or
//! Settings) stays as the user left it; only a change Kaleo made on its own
//! is put back, and only if the user hasn't switched it by hand since. Every
//! exit applies it: quit and the panic hook here, crash and kill in the
//! watchdog, the sign-in safety net and the uninstaller through
//! `kaleo-watchdog --restore`, and the next start for anything they all
//! missed. Two things switch it on its own: a Scene that asks for it
//! (`scenes`) and Do not disturb with an end (`local/quiet_until.rs`); the
//! measurement build does on cue (`bench`), so CI can test the put-back.
//!
//! The dock never calls Windows' object itself. It is undocumented and
//! served by another process, and a call to it can wait for minutes (seen
//! on the CI runner; docs/research-system-features.md, "As built"). Each
//! call runs in a short-lived `kaleo-watchdog --quiet-*` helper, and the
//! dock waits for its answer with a time limit, so a call that never
//! returns costs a helper, not a dock thread: the dock keeps answering,
//! can make the next call and can always quit. Meanwhile the tile shows it
//! is waiting (`QuietView::pending`), never a state Windows didn't confirm.
//!
//! Quit applies the rule before the exit begins, on a thread of its own,
//! waiting at most `RESTORE_WAIT` (`crate::quit`); any other ending
//! leaves it to the watchdog, once the dock is gone. A helper that doesn't
//! answer in time keeps going on its own, and the watchdog and the next
//! start check again.
//!
//! The route is undocumented, so it is checked at start-up. Where it is
//! missing the tile switches Kaleo-only quiet instead, says so, and links to
//! Windows' own setting. Windows' object can also fail to answer for a
//! while (its server restarts after a switch); the quiet thread then tries
//! again by itself after 2 s, 15 s and 2 min, and each Control Center open
//! tries again after that. What was switched here until Windows is there is
//! sent to it then, as whoever switched it (`QuietHere`, KD-200): the tile
//! waits, and nobody hears Windows' older state in between. That goes for every read: one that failed after
//! the user's own switch would leave Kaleo believing the state before it.
//!
//! Windows can take two minutes to confirm a switch. Switched back by hand
//! in that time, Do Not Disturb was on and is the user's off, and both are
//! told in that order (`switched_back`): not a switch that failed.
//!
//! The helpers run from a thread of their own ("quiet"), never the tray
//! thread, so a slow answer never stalls the tiles or the Control Center.
//! The tray thread sends it requests and reads the state it leaves. A small
//! thread sleeps on Windows' saved setting and asks for a read when it
//! changes, so a switch made in Windows shows at once without polling, and
//! the read journals it as the user's.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::control::SettingsPage;
use kaleo_core::tray::Wake;
use taskbar_guard::quiet::is_quiet;
use taskbar_guard::windows::quiet::QuietKey;
use taskbar_guard::{Origin, QuietAnswer, QuietCall, QuietHere, QuietRestore};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

use crate::ipc::QuietView;

/// How long quit waits for the exit rule to be applied. Past it the
/// dock exits anyway; the helper carries on and the watchdog, which runs on
/// every exit, checks again.
const RESTORE_WAIT: Duration = Duration::from_secs(2);

/// How long the quiet thread waits for a helper. Longer than Windows' own
/// limit for an unanswered call (two minutes), so a helper is never given
/// up on while Windows may still answer it.
const CALL_WAIT: Duration = Duration::from_secs(150);

/// When the quiet thread tries again by itself after Windows didn't answer,
/// at start-up or later, counted from the last try: its server can be restarting
/// (it does after a switch) or slow to start. After these, each Control
/// Center open tries again, so nothing polls for long.
const TRY_AGAIN: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(15),
    Duration::from_mins(2),
];

/// Runs one call in a helper; see `QuietAnswer::ask`.
fn ask_windows(call: QuietCall, wait: Duration) -> Result<QuietAnswer, String> {
    let begun = Instant::now();
    let answer = QuietAnswer::ask(&crate::app::watchdog_exe(), call, wait);
    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(?call, ms, answered = answer.is_ok(), "quiet: helper");
    answer
}

enum Request {
    /// Windows' setting changed, or the Control Center opened (Windows may
    /// only now have saved it for the first time).
    Read,
    /// A read the quiet thread asks for itself, after one that failed.
    Again,
    Set(bool, Origin),
}

/// Do Not Disturb as the tray thread sees it.
pub struct Quiet {
    /// What the quiet thread last found: Kaleo-only quiet until it answers.
    state: Arc<Mutex<QuietView>>,
    /// The last switch asked for while Windows had not answered the one
    /// before: sent once it has (KD-106). The last one wins.
    wanted: Arc<Mutex<Option<(bool, Origin)>>>,
    /// What was switched while Windows was out of reach. Only locked with
    /// `state` held.
    here: Arc<Mutex<QuietHere>>,
    requests: Option<Sender<Request>>,
}

impl Quiet {
    /// Starts the quiet thread: it puts back a setting an earlier run left
    /// changed (its watchdog may not have run), checks the route and
    /// watches Windows' setting. `changed` wakes the tray thread whenever
    /// the state moves. A switch Windows refuses opens its own page.
    pub fn start(changed: Wake) -> Self {
        let state = Arc::new(Mutex::new(QuietView {
            pending: true,
            ..QuietView::default()
        }));
        let wanted = Arc::new(Mutex::new(None));
        let here = Arc::new(Mutex::new(QuietHere::default()));
        let (sender, requests) = channel();
        let shared = Arc::clone(&state);
        let later = Arc::clone(&wanted);
        let kept = Arc::clone(&here);
        let watcher = sender.clone();
        let spawned = std::thread::Builder::new()
            .name("quiet".into())
            .spawn(move || work(&shared, &later, &kept, &requests, &watcher, &changed));
        if let Err(err) = &spawned {
            warn!(%err, "quiet: no thread; Kaleo-only quiet");
        }
        Self {
            state,
            wanted,
            here,
            requests: spawned.ok().map(|_| sender),
        }
    }

    pub fn view(&self) -> QuietView {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks for Windows' setting again (the Control Center opened), or, if
    /// Windows didn't answer yet, tries to reach it again.
    pub fn read(&self) {
        self.ask(Request::Read);
    }

    /// Switches Windows' Do Not Disturb on the quiet thread, or Kaleo-only
    /// quiet here: by hand (the tile) or, for `Origin::Auto`, Kaleo on its
    /// own. While Windows hasn't answered the last call, the tile shows
    /// it is waiting, and the switch is kept as the last one wanted: it is
    /// sent once Windows has answered. Dropped, a moment that ended
    /// before Windows answered to its beginning left Do Not Disturb on
    /// for good (KD-106).
    pub fn set(&self, on: bool, origin: Origin) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.pending {
            info!(on, %origin, "quiet: still waiting for Windows; the switch is sent after its answer");
            *self.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some((on, origin));
            return;
        }
        if state.windows {
            state.pending = true;
            drop(state);
            self.ask(Request::Set(on, origin));
            return;
        }
        switch_here(&mut state, &self.here, on, origin);
    }

    fn ask(&self, request: Request) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(request);
        }
    }
}

/// Switches Kaleo-only quiet, and keeps the switch for Windows.
fn switch_here(state: &mut QuietView, here: &Mutex<QuietHere>, on: bool, origin: Origin) {
    state.on = on;
    here.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .switch(on, origin);
    info!(on, %origin, "quiet: Kaleo-only quiet switched");
}

/// The quiet thread: every call to Windows' setting, in order.
fn work(
    state: &Mutex<QuietView>,
    wanted: &Mutex<Option<(bool, Origin)>>,
    here: &Mutex<QuietHere>,
    requests: &Receiver<Request>,
    watcher: &Sender<Request>,
    changed: &Wake,
) {
    let begun = Instant::now();
    let mut backlog = VecDeque::new();
    let windows = reach(state, here, &mut backlog, "start-up");
    let on = state.lock().unwrap_or_else(PoisonError::into_inner).on;
    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(windows, on, ms, "quiet: ready");
    changed();
    let mut reached = windows;
    let mut watching = reached && watch(watcher);
    // A switch asked for while the start-up read waited.
    send_wanted(state, wanted, here, &mut backlog, crate::exiting());
    // The tries left while Windows' state isn't known.
    let mut later = TRY_AGAIN.iter();
    let mut known = reached;
    // How the last switch ended isn't known, so the tile waits.
    let mut unsure = false;
    loop {
        let wait = if known { None } else { later.next().copied() };
        let Some(request) = next_within(&mut backlog, requests, wait) else {
            break;
        };
        if !reached {
            // Windows' object didn't answer before (its server can fail to
            // start, or be restarting): a few timed tries, then each
            // Control Center open tries again.
            reached = reach(state, here, &mut backlog, "a later try");
            if reached {
                info!("quiet: Windows' Do Not Disturb reached");
                known = true;
                later = TRY_AGAIN.iter();
                watching = watch(watcher);
                changed();
            }
            continue;
        }
        if crate::exiting() && !matches!(request, Request::Read) {
            // Waiting as the dock began to exit: the exit's own put-back is
            // the last word.
            state.lock().unwrap_or_else(PoisonError::into_inner).pending = false;
            if let Request::Set(on, origin) = request {
                info!(on, %origin, "quiet: the dock is exiting; a switch is not sent");
            }
            continue;
        }
        let call = match request {
            Request::Read | Request::Again => QuietCall::Read,
            Request::Set(on, origin) => QuietCall::Set(on, origin),
        };
        let answer = ask_windows(call, CALL_WAIT);
        report(&request, &answer);
        let answered = answer.is_ok();
        let answer = answer.unwrap_or_default();
        if let Request::Set(on, _) = request
            && answer.switched_back
        {
            // Before the state says otherwise, so nobody hears that first.
            switched_back(on, kaleo_waits(wanted));
        }
        let shows = shown(&request, &answer, answered);
        known = shows.is_some();
        if known || !matches!(request, Request::Again) {
            later = TRY_AGAIN.iter();
        }
        unsure |= matches!(request, Request::Set(..));
        let over = unsure && (known || later.as_slice().is_empty());
        settle(state, shows, over);
        if over || matches!(request, Request::Set(..)) {
            // Another switch asked for meanwhile goes next, and the tile
            // keeps waiting, so nobody is told a state that is already on
            // its way out.
            send_wanted(state, wanted, here, &mut backlog, crate::exiting());
        }
        unsure &= !over;
        watching = watching || watch(watcher);
        changed();
    }
}

/// Whether Do Not Disturb is on after a call, if that is known: as Windows
/// shows it, or as a switch it confirmed left it.
fn shown(request: &Request, answer: &QuietAnswer, answered: bool) -> Option<bool> {
    match (&answer.profile, request) {
        (Some(profile), _) => Some(is_quiet(profile)),
        (None, Request::Set(on, _))
            if answered && answer.set_error.is_none() && !answer.switched_back =>
        {
            Some(*on)
        }
        (None, _) => None,
    }
}

/// What the tile shows after a call: what is known, and whether it still
/// waits, both at once. How a switch ended can be unknown for a while; said
/// to be what it was before, one that landed would count as one that didn't.
fn settle(state: &Mutex<QuietView>, shows: Option<bool>, over: bool) {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    state.on = shows.unwrap_or(state.on);
    state.pending &= !over;
}

/// Do Not Disturb was switched to `on` by Kaleo and switched back by hand
/// before Windows had confirmed it: whoever asked for it hears first that it
/// was so. The state after it then reads as what it is, the user's own.
/// `more_waiting`: Kaleo has asked for another switch since.
fn switched_back(on: bool, more_waiting: bool) {
    info!(
        on,
        "quiet: switched, and switched back by hand before Windows confirmed it"
    );
    crate::scenes::heard_quiet(QuietView {
        on,
        windows: true,
        pending: false,
    });
    crate::moments::quiet_landed(on, more_waiting);
}

/// Whether a switch Kaleo makes on its own waits for the one under way:
/// while that one waits for Windows, every later one is kept in `wanted`.
fn kaleo_waits(wanted: &Mutex<Option<(bool, Origin)>>) -> bool {
    let wanted = wanted.lock().unwrap_or_else(PoisonError::into_inner);
    matches!(*wanted, Some((_, Origin::Auto)))
}

/// Logs how a call went. A switch by hand that Windows refuses opens its own
/// page; one Kaleo makes on its own never opens a window.
fn report(request: &Request, answer: &Result<QuietAnswer, String>) {
    let answer = match answer {
        Ok(answer) => answer,
        Err(err) => {
            warn!(%err, "quiet: Windows' Do Not Disturb didn't answer");
            return;
        }
    };
    if let Request::Set(on, origin) = request {
        match &answer.set_error {
            None => info!(on, %origin, "quiet: Do Not Disturb switched"),
            Some(err) => {
                warn!(on, %origin, %err, "quiet: Do Not Disturb not switched");
                if *origin == Origin::Manual {
                    crate::tray::open_page(SettingsPage::DoNotDisturb);
                }
            }
        }
    }
    if let Some(err) = &answer.journal_error {
        warn!(%err, "quiet: a switch made in Windows was not journaled");
    }
    if let Some(err) = &answer.read_error {
        warn!(%err, "quiet: could not read Windows' Do Not Disturb");
    }
}

/// The switch asked for while Windows had not answered, if there is one:
/// it is the next call, ahead of what else waits, and the tile shows it
/// is waiting. With Windows out of reach it switches Kaleo-only quiet.
/// Once the dock is exiting, a kept switch is dropped: the exit puts back
/// what Kaleo changed, and a switch sent after that would undo it.
fn send_wanted(
    state: &Mutex<QuietView>,
    wanted: &Mutex<Option<(bool, Origin)>>,
    here: &Mutex<QuietHere>,
    backlog: &mut VecDeque<Request>,
    exiting: bool,
) {
    let Some((on, origin)) = wanted.lock().unwrap_or_else(PoisonError::into_inner).take() else {
        return;
    };
    if exiting {
        info!(on, %origin, "quiet: the dock is exiting; the switch asked for meanwhile is dropped");
        return;
    }
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    if state.windows {
        state.pending = true;
        backlog.push_front(Request::Set(on, origin));
        info!(on, %origin, "quiet: the switch asked for meanwhile is sent");
    } else {
        switch_here(&mut state, here, on, origin);
    }
}

/// The next request, or, if `wait` passes with none, another try: how the quiet
/// thread tries Windows again by itself while it hasn't answered.
fn next_within(
    backlog: &mut VecDeque<Request>,
    requests: &Receiver<Request>,
    wait: Option<Duration>,
) -> Option<Request> {
    let Some(wait) = wait.filter(|_| backlog.is_empty()) else {
        return next(backlog, requests);
    };
    match requests.recv_timeout(wait) {
        Ok(request) => {
            backlog.push_back(request);
            next(backlog, requests)
        }
        Err(RecvTimeoutError::Timeout) => Some(Request::Again),
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

/// The next request. A read answers every read asked before it starts, so
/// the reads queued behind it are dropped: changes Windows reported while
/// the last call waited cost one call, not one each (on the CI runner each
/// call can wait two minutes, and a change made meanwhile showed only after
/// the stale reads ahead of it). Switches, and reads after them, keep their
/// place.
fn next(backlog: &mut VecDeque<Request>, requests: &Receiver<Request>) -> Option<Request> {
    let request = match backlog.pop_front() {
        Some(request) => request,
        None => requests.recv().ok()?,
    };
    if matches!(request, Request::Read) {
        backlog.extend(requests.try_iter());
        while matches!(backlog.front(), Some(Request::Read)) {
            backlog.pop_front();
        }
    }
    Some(request)
}

/// Puts back what an earlier run owes, then reads Windows' own, into
/// `state`. Returns whether Windows answered.
fn reach(
    state: &Mutex<QuietView>,
    here: &Mutex<QuietHere>,
    backlog: &mut VecDeque<Request>,
    why: &'static str,
) -> bool {
    #[cfg(feature = "bench")]
    if crate::bench::quiet_here() {
        state.lock().unwrap_or_else(PoisonError::into_inner).pending = false;
        return false;
    }
    let answer = ask_windows(QuietCall::Check, CALL_WAIT);
    let profile = match &answer {
        Ok(answer) => {
            log_restore(why, answer);
            if let Some(err) = &answer.read_error {
                warn!(why, %err, "quiet: Windows' Do Not Disturb didn't answer; Kaleo-only quiet for now");
            }
            answer.profile.as_deref()
        }
        Err(err) => {
            warn!(why, %err, "quiet: Windows' Do Not Disturb didn't answer; Kaleo-only quiet for now");
            None
        }
    };
    let Some(on) = profile.map(is_quiet) else {
        // Kaleo-only quiet keeps its own state.
        state.lock().unwrap_or_else(PoisonError::into_inner).pending = false;
        return false;
    };
    found(state, here, backlog, on);
    true
}

/// Windows is there and has Do Not Disturb `windows_on`. A switch made here
/// meanwhile is the next call, and the tile waits with what was asked for;
/// with none, Windows' own state counts. Scenes and Smart moments hear it
/// before the tray can say how it is (`state` is held), so neither takes the
/// difference for the user's hand.
fn found(
    state: &Mutex<QuietView>,
    here: &Mutex<QuietHere>,
    backlog: &mut VecDeque<Request>,
    windows_on: bool,
) {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = std::mem::take(&mut *here.lock().unwrap_or_else(PoisonError::into_inner));
    let sent = kept.to_send(windows_on);
    if let Some((on, origin)) = sent {
        info!(on, %origin, windows_on, "quiet: switched while Windows was out of reach; sent now");
        backlog.push_front(Request::Set(on, origin));
    }
    *state = QuietView {
        on: sent.map_or(windows_on, |(on, _)| on),
        windows: true,
        pending: sent.is_some(),
    };
    crate::scenes::quiet_reached(windows_on);
    crate::moments::quiet_reached(windows_on);
}

/// Starts the watcher once Windows has a saved setting to watch; false
/// until then (Windows saves it the first time it is switched, and each
/// Control Center open reads it again meanwhile).
fn watch(watcher: &Sender<Request>) -> bool {
    let Some(key) = QuietKey::open() else {
        return false;
    };
    let watcher = watcher.clone();
    let spawned = std::thread::Builder::new()
        .name("quiet-watch".into())
        .spawn(move || watch_key(&key, &watcher));
    if let Err(err) = &spawned {
        warn!(%err, "quiet: no watcher; changes made in Windows show at the next open");
    }
    spawned.is_ok()
}

/// Sleeps until Windows' saved setting changes, then asks the quiet thread
/// to read it (which journals a switch made in Windows as the user's),
/// unless the dock is exiting. Runs for the life of the
/// process; it never polls.
fn watch_key(key: &QuietKey, watcher: &Sender<Request>) {
    // SAFETY: an unnamed auto-reset event, closed below.
    let event = match unsafe { CreateEventW(None, false, false, None) } {
        Ok(event) => event,
        Err(err) => {
            warn!(%err, "quiet: no event for the watcher");
            return;
        }
    };
    loop {
        if let Err(err) = key.notify(event) {
            warn!(%err, "quiet: Windows stopped reporting changes");
            break;
        }
        // SAFETY: a live event handle owned by this thread.
        if unsafe { WaitForSingleObject(event, INFINITE) } != WAIT_OBJECT_0 {
            break;
        }
        if crate::exiting() || watcher.send(Request::Read).is_err() {
            break;
        }
    }
    // SAFETY: the event was created above and is closed once.
    let _ = unsafe { CloseHandle(event) };
}

/// Applies the exit rule: puts back Kaleo's own automatic change if the
/// user hasn't switched it by hand since; a switch by hand stays. For quit
/// and the panic hook, after the taskbar is back. Waits at most
/// `RESTORE_WAIT`: the helper keeps going after the dock has gone, and the
/// watchdog checks again.
pub fn restore(why: &'static str) {
    // Once: quit and a panic can both ask.
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::SeqCst) {
        return;
    }
    match ask_windows(QuietCall::Restore, RESTORE_WAIT) {
        Ok(answer) => log_restore(why, &answer),
        Err(err) => warn!(
            why,
            %err,
            "quiet: putting Do Not Disturb back is slow; the helper and the watchdog finish it"
        ),
    }
}

fn log_restore(why: &str, answer: &QuietAnswer) {
    match &answer.restored {
        Some(done @ QuietRestore::Restored { .. }) => {
            info!(why, %done, "quiet: the user's Do Not Disturb setting is back");
        }
        Some(done) => info!(why, %done, "quiet: Do Not Disturb left as the user has it"),
        None => {}
    }
    if let Some(err) = &answer.restore_error {
        // The journal stays for the watchdog or the next start.
        warn!(why, %err, "quiet: could not put Do Not Disturb back");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(view: QuietView) -> (Quiet, Receiver<Request>) {
        let (sender, requests) = channel();
        let quiet = Quiet {
            state: Arc::new(Mutex::new(view)),
            wanted: Arc::new(Mutex::new(None)),
            here: Arc::default(),
            requests: Some(sender),
        };
        (quiet, requests)
    }

    fn wanted(quiet: &Quiet) -> Option<(bool, Origin)> {
        *quiet.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[test]
    fn only_a_later_switch_of_kaleos_own_makes_the_news_old() {
        let wanted = |kept| Mutex::new(kept);
        assert!(!kaleo_waits(&wanted(None)));
        assert!(!kaleo_waits(&wanted(Some((false, Origin::Manual)))));
        assert!(kaleo_waits(&wanted(Some((false, Origin::Auto)))));
    }

    #[test]
    fn a_switch_while_waiting_for_windows_is_kept_and_the_last_one_wins() {
        // KD-106: dropped, a moment that ended before Windows answered to
        // its beginning left Do Not Disturb on for good.
        let waiting = QuietView {
            on: false,
            windows: true,
            pending: true,
        };
        let (quiet, requests) = quiet(waiting);
        quiet.set(true, Origin::Auto);
        quiet.set(false, Origin::Auto);
        // Nothing is shown that Windows hasn't confirmed, and no second
        // call starts while the first waits.
        assert_eq!(quiet.view(), waiting);
        assert!(requests.try_recv().is_err());
        assert_eq!(wanted(&quiet), Some((false, Origin::Auto)));
    }

    #[test]
    fn the_switch_kept_goes_next_once_windows_has_answered_and_the_tile_keeps_waiting() {
        let (quiet, _requests) = quiet(QuietView {
            on: true,
            windows: true,
            pending: false,
        });
        *quiet.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some((false, Origin::Auto));
        let mut backlog = VecDeque::from([Request::Read]);
        send_wanted(
            &quiet.state,
            &quiet.wanted,
            &quiet.here,
            &mut backlog,
            false,
        );
        // Ahead of what else waits.
        assert!(matches!(
            backlog.front(),
            Some(Request::Set(false, Origin::Auto))
        ));
        assert_eq!(backlog.len(), 2);
        assert!(
            quiet.view().pending,
            "nobody is told a state on its way out"
        );
        assert_eq!(wanted(&quiet), None);
        // Nothing kept: nothing is sent, and the tile shows Windows' state.
        let mut backlog = VecDeque::new();
        quiet
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pending = false;
        send_wanted(
            &quiet.state,
            &quiet.wanted,
            &quiet.here,
            &mut backlog,
            false,
        );
        assert!(backlog.is_empty());
        assert!(!quiet.view().pending);
    }

    #[test]
    fn a_switch_kept_while_the_dock_exits_is_dropped() {
        let (quiet, _requests) = quiet(QuietView {
            on: false,
            windows: true,
            pending: false,
        });
        *quiet.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some((true, Origin::Auto));
        let mut backlog = VecDeque::new();
        send_wanted(&quiet.state, &quiet.wanted, &quiet.here, &mut backlog, true);
        assert!(
            backlog.is_empty(),
            "nothing is sent after the exit's put-back"
        );
        assert!(!quiet.view().pending);
        assert!(!quiet.view().on);
        assert_eq!(wanted(&quiet), None);
    }

    #[test]
    fn with_windows_out_of_reach_the_switch_kept_switches_kaleo_only_quiet() {
        let (quiet, _requests) = quiet(QuietView {
            on: false,
            windows: false,
            pending: false,
        });
        *quiet.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some((true, Origin::Manual));
        let mut backlog = VecDeque::new();
        send_wanted(
            &quiet.state,
            &quiet.wanted,
            &quiet.here,
            &mut backlog,
            false,
        );
        assert!(backlog.is_empty());
        assert!(quiet.view().on);
    }

    /// KD-200.
    #[test]
    fn what_was_switched_out_of_reach_goes_to_windows_and_the_tile_waits() {
        let away = QuietView::default();
        for origin in [Origin::Manual, Origin::Auto] {
            let (quiet, _requests) = quiet(away);
            quiet.set(true, origin);
            let mut backlog = VecDeque::from([Request::Read]);
            found(&quiet.state, &quiet.here, &mut backlog, false);
            assert!(
                matches!(backlog.front(), Some(Request::Set(true, by)) if *by == origin),
                "the next call, as whoever switched it"
            );
            let view = quiet.view();
            assert!(
                view.on && view.windows && view.pending,
                "nobody hears off in between"
            );
        }
        // Off by hand, and Windows had it on.
        let (quiet, _requests) = quiet(away);
        quiet.set(true, Origin::Auto);
        quiet.set(false, Origin::Manual);
        let mut backlog = VecDeque::new();
        found(&quiet.state, &quiet.here, &mut backlog, true);
        assert!(matches!(
            backlog.front(),
            Some(Request::Set(false, Origin::Manual))
        ));
        assert!(!quiet.view().on && quiet.view().pending);
        // Sent once only.
        assert_eq!(
            *quiet.here.lock().unwrap_or_else(PoisonError::into_inner),
            QuietHere::default()
        );
    }

    #[test]
    fn with_nothing_switched_windows_state_shows() {
        for windows_on in [true, false] {
            let (quiet, _requests) = quiet(QuietView::default());
            let mut backlog = VecDeque::new();
            found(&quiet.state, &quiet.here, &mut backlog, windows_on);
            assert!(backlog.is_empty());
            let view = quiet.view();
            assert!(view.on == windows_on && view.windows && !view.pending);
        }
    }

    #[test]
    fn a_failed_read_says_nothing_and_a_switch_waits_until_it_is_known() {
        let set = Request::Set(true, Origin::Auto);
        let nothing = QuietAnswer::default();
        assert_eq!(shown(&Request::Read, &nothing, true), None);
        assert_eq!(shown(&set, &nothing, false), None, "no answer at all");
        assert_eq!(shown(&set, &nothing, true), Some(true), "it was confirmed");
        let refused = QuietAnswer {
            set_error: Some("no".to_owned()),
            ..QuietAnswer::default()
        };
        assert_eq!(shown(&set, &refused, true), None);
        let off = QuietAnswer {
            switched_back: true,
            profile: Some(taskbar_guard::quiet::UNRESTRICTED.to_owned()),
            ..QuietAnswer::default()
        };
        assert_eq!(shown(&set, &off, true), Some(false));

        let waiting = QuietView {
            on: true,
            windows: true,
            pending: true,
        };
        let state = Mutex::new(waiting);
        let now = || *state.lock().unwrap_or_else(PoisonError::into_inner);
        // Not known: what was, and still waiting.
        settle(&state, None, false);
        assert_eq!(now(), waiting);
        // A read while a switch waits its turn doesn't end the waiting.
        settle(&state, Some(false), false);
        assert!(!now().on && now().pending);
        settle(&state, None, true);
        assert!(!now().on && !now().pending);
    }

    #[test]
    fn a_switch_waits_for_windows_and_shows_it() {
        let (quiet, requests) = quiet(QuietView {
            on: false,
            windows: true,
            pending: false,
        });
        quiet.set(true, Origin::Manual);
        let view = quiet.view();
        assert!(view.pending);
        assert!(!view.on, "nothing Windows hasn't confirmed");
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::Set(true, Origin::Manual))
        ));
        quiet.set(false, Origin::Auto);
        assert!(requests.try_recv().is_err(), "one switch at a time");
        assert_eq!(
            wanted(&quiet),
            Some((false, Origin::Auto)),
            "kept for after the answer"
        );
    }

    #[test]
    fn with_no_answer_yet_a_quiet_wait_becomes_a_try() {
        let (sender, requests) = channel();
        let mut backlog = VecDeque::new();
        let short = Some(Duration::from_millis(10));
        assert!(matches!(
            next_within(&mut backlog, &requests, short),
            Some(Request::Again)
        ));
        sender.send(Request::Set(true, Origin::Manual)).ok();
        assert!(matches!(
            next_within(&mut backlog, &requests, short),
            Some(Request::Set(true, Origin::Manual))
        ));
        backlog.push_back(Request::Set(false, Origin::Auto));
        assert!(
            matches!(
                next_within(&mut backlog, &requests, short),
                Some(Request::Set(false, Origin::Auto))
            ),
            "a waiting request comes first"
        );
        drop(sender);
        assert!(next_within(&mut backlog, &requests, short).is_none());
        assert!(next_within(&mut backlog, &requests, None).is_none());
    }

    #[test]
    fn one_read_answers_the_reads_queued_behind_it() {
        let (sender, requests) = channel();
        let mut backlog = VecDeque::new();
        for request in [
            Request::Read,
            Request::Read,
            Request::Read,
            Request::Set(true, Origin::Auto),
            Request::Read,
            Request::Read,
        ] {
            assert!(sender.send(request).is_ok());
        }
        drop(sender);
        assert!(matches!(next(&mut backlog, &requests), Some(Request::Read)));
        assert!(matches!(
            next(&mut backlog, &requests),
            Some(Request::Set(true, Origin::Auto))
        ));
        assert!(matches!(next(&mut backlog, &requests), Some(Request::Read)));
        assert!(next(&mut backlog, &requests).is_none());
    }

    #[test]
    fn kaleo_only_quiet_switches_at_once() {
        let (quiet, requests) = quiet(QuietView::default());
        quiet.set(true, Origin::Manual);
        assert!(quiet.view().on);
        assert!(!quiet.view().pending);
        assert!(requests.try_recv().is_err());
    }
}
