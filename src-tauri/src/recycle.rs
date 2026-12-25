//! Recycles WebView2's page process while nobody can see the dock
//! (docs/architecture.md, Memory).
//!
//! Every page shares one renderer process, and its committed memory grows
//! inside WebView2 over hours (measured: 31 to 55 MB in 5.5 hours of use);
//! the Low memory target trims its working set, not that. So when nobody
//! can see the dock (the rules in [`plan`]: the screen dark for
//! [`plan::HIDDEN_FOR`], or the dock covered and the PC untouched for
//! [`plan::QUIET_FOR`]), nothing is open on the dock, and the process has
//! grown [`plan::RECYCLE_ABOVE`] past where it settled, every page goes to
//! `about:blank` and, once every page has got there ([`page_left`]), the
//! app ends the old process; a page still leaving is never ended. Leaving
//! alone never ends it: a blank page stays in the process it left, and
//! with one shared renderer (`dock::SHARED_RENDERER`) there is no other to
//! move to. Once every page has heard the old process end ([`page_told`]),
//! each loads again in a new process and asks the core for its state, as
//! on any load. Windows stay shown or hidden as they were. WebView2
//! reports the ended process to every web view; only the exact processes
//! the recycle ended, with its exit code, are its own and never count as
//! crashes (`page_crash::recycle_ends`, `kaleo_core::page_crash::whose`).
//! The recycle runs while the screen is dark or the dock covered, and waits
//! until the reloaded dock page has drawn, so the dock is whole before
//! anyone can see it again.
//!
//! If the dock comes back in sight meanwhile, the recycle still finishes
//! (the old process usually exits within [`plan::SEEN_GRACE`]), and what
//! shows is only what the reloading page draws: the blank page draws
//! nothing, and the dock's shadow, a window of its own, stays hidden until
//! the dock page reports a frame drawn (`dock::pages_reloading`).
//!
//! Nothing here polls: the sight's changes are window messages, the old
//! process's exit is a kernel wait, the settled value is read once,
//! [`plan::SETTLE_AFTER`] after start or a recycle, and while the dock
//! stays out of sight a look is a one-off timer, never sooner than
//! [`plan::LOOK_AGAIN_AFTER`] after the last. Whatever fails, every page
//! that left is sent back, and the recycle is logged as skipped.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::recycle::{self as plan, Change, Decision, Held, Lasted, Overrides, Sight};
use tauri::{AppHandle, Manager, Url};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

/// Whether anyone can see the dock, as Windows and the app last said, and
/// since when.
struct Watch {
    sight: Sight,
    dark_since: Option<Instant>,
    covered_since: Option<Instant>,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch {
    sight: Sight {
        locked: false,
        display_off: false,
        fullscreen: false,
        dock_hidden: false,
    },
    dark_since: None,
    covered_since: None,
});
/// Bumped whenever the dock goes dark, covered or back in sight, so a
/// pending look can tell it is stale.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// The page process's committed bytes once it settled. 0: not yet.
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// A recycle is under way.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// While the pages are blank: tells the recycle the dock is back in sight.
static BACK: Mutex<Option<mpsc::UnboundedSender<Ended>>> = Mutex::new(None);
/// While the pages are blank: tells the recycle a web view heard its page
/// process end ([`page_told`]).
static TOLD: Mutex<Option<mpsc::UnboundedSender<String>>> = Mutex::new(None);
/// The pages that went blank and where each was, until they load again.
/// Main thread.
static LEFT: Mutex<Vec<(String, Url)>> = Mutex::new(Vec::new());
/// While the pages are leaving: tells the recycle a page has reached
/// `about:blank` ([`page_left`]).
static LEAVING: Mutex<Option<mpsc::UnboundedSender<String>>> = Mutex::new(None);
/// The pages that have reached `about:blank` this recycle, until they load
/// again: `page_crash` leaves their reports to the recycle.
static BLANK: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The bench's cue: Windows' last input counts as [`plan::QUIET_FOR`] ago
/// until the dock is back in sight.
#[cfg(feature = "bench")]
static BENCH_IDLE: AtomicBool = AtomicBool::new(false);

/// How long a main-thread step may take before the recycle gives up on it.
const UI_WAIT: Duration = Duration::from_secs(2);
/// How long the new page process gets before its memory is read.
const AFTER_WAIT: Duration = Duration::from_secs(3);
/// How long the recycle waits for the reloaded dock page to draw.
const DRAW_WAIT: Duration = Duration::from_secs(10);
/// How long, once the old process is gone, the recycle waits for every page
/// that left to hear it end before the pages load again.
const TOLD_WAIT: Duration = Duration::from_secs(2);
/// How long the recycle waits for every page to reach `about:blank`. One
/// that hasn't by then: the old process is not ended, the pages load again.
const LEFT_WAIT: Duration = Duration::from_secs(2);

/// What the wait for the old process heard.
#[derive(Debug, Clone, Copy)]
enum Ended {
    Gone,
    Seen,
}

impl Watch {
    /// Starts or ends the clocks for what `before` became.
    fn mark(&mut self, before: Sight, now: Instant) {
        if !self.sight.dark() {
            self.dark_since = None;
        } else if !before.dark() {
            self.dark_since = Some(now);
        }
        if !self.sight.covered() {
            self.covered_since = None;
        } else if !before.covered() {
            self.covered_since = Some(now);
        }
    }

    fn lasted(&self, now: Instant) -> Lasted {
        let since = |at: Option<Instant>| at.map_or(Duration::ZERO, |at| now.duration_since(at));
        Lasted {
            dark: since(self.dark_since),
            covered: since(self.covered_since),
            idle: input_idle(),
        }
    }
}

fn watch() -> MutexGuard<'static, Watch> {
    WATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The sight now and how long each part of it has lasted.
fn sight_now() -> (Sight, Lasted) {
    let watch = watch();
    (watch.sight, watch.lasted(Instant::now()))
}

/// How long since Windows heard any input in this session, the dock's
/// included. Read when a look wakes, never on a timer of its own. Zero if
/// Windows doesn't say: then the PC counts as in use.
fn input_idle() -> Duration {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).unwrap_or(0),
        dwTime: 0,
    };
    // SAFETY: `info` is a local LASTINPUTINFO with its size set, as the call
    // requires.
    let read = unsafe { GetLastInputInfo(&raw mut info) }.as_bool();
    // SAFETY: takes no arguments.
    let now = unsafe { GetTickCount() };
    let idle = if read {
        plan::idle_for(now, info.dwTime)
    } else {
        Duration::ZERO
    };
    #[cfg(feature = "bench")]
    if BENCH_IDLE.load(Ordering::SeqCst) {
        return idle.max(plan::QUIET_FOR);
    }
    idle
}

/// Reads the settled value [`plan::SETTLE_AFTER`] from now.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(plan::SETTLE_AFTER).await;
        if let Some(bytes) = renderers(&app).await.and_then(|pids| committed(&pids)) {
            SETTLED.store(bytes, Ordering::SeqCst);
            info!("memory: page process settled at {} MB", plan::mb(bytes));
        } else {
            warn!("memory: page process memory unread; no recycle until the next");
        }
    });
}

/// Windows or the app said something about whether the dock can be seen:
/// the session locked or unlocked, the display went off or on, a
/// full-screen app opened or closed in front of the dock, or the app hid
/// or showed the dock window. Any thread.
///
/// Whoever hides the dock window (auto-hide) feeds [`Change::DockHidden`],
/// and must show it again only once the dock page has drawn after a
/// recycle, as the dock's shadow does (`dock::pages_reloading`).
pub fn sight_changed(app: &AppHandle, change: Change) {
    let (before, after, lasted) = {
        let mut watch = watch();
        let now = Instant::now();
        let before = watch.sight;
        watch.sight = before.with(change);
        watch.mark(before, now);
        (before, watch.sight, watch.lasted(now))
    };
    if before.dark() == after.dark() && before.covered() == after.covered() {
        return;
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(due) = plan::due_in(after, lasted) {
        #[cfg(feature = "bench")]
        let overrides = if crate::bench::recycle_on_lock() && after.dark() {
            forced()
        } else {
            Overrides::default()
        };
        #[cfg(not(feature = "bench"))]
        let overrides = Overrides::default();
        look_after(app, due, generation, overrides);
        return;
    }
    // Back in sight: a recycle under way finishes, without waiting long.
    #[cfg(feature = "bench")]
    BENCH_IDLE.store(false, Ordering::SeqCst);
    let back = BACK.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(back) = back {
        let _ = back.send(Ended::Seen);
    }
}

/// The bench build's `recycle-now`: acts as if the session locked
/// [`plan::HIDDEN_FOR`] ago and recycles `after` from now, whatever the
/// memory. The bench build's unlock is [`sight_changed`].
#[cfg(feature = "bench")]
pub fn force(app: &AppHandle, after: Duration) {
    let generation = bench_out_of_sight(Change::Locked(true), plan::HIDDEN_FOR);
    info!("memory: bench recycle asked");
    look_after(app, after, generation, forced());
}

/// The bench build's hidden-and-idle cue: acts as if the app hid the dock
/// window ([`Change::DockHidden`], auto-hide's input) [`plan::QUIET_FOR`]
/// ago and Windows heard no input since, and recycles `after` from now,
/// whatever the memory. The bench's show cue is [`sight_changed`].
#[cfg(feature = "bench")]
pub fn hidden_and_idle(app: &AppHandle, after: Duration) {
    BENCH_IDLE.store(true, Ordering::SeqCst);
    let generation = bench_out_of_sight(Change::DockHidden(true), plan::QUIET_FOR);
    info!(
        "memory: bench: the dock hidden and idle for {} minutes",
        plan::QUIET_FOR.as_secs() / 60
    );
    look_after(app, after, generation, forced());
}

#[cfg(feature = "bench")]
fn forced() -> Overrides {
    Overrides {
        any_memory: true,
        ..Overrides::default()
    }
}

/// Applies `change` as if it happened `ago`, and returns the new
/// generation.
#[cfg(feature = "bench")]
fn bench_out_of_sight(change: Change, ago: Duration) -> u64 {
    let mut watch = watch();
    let now = Instant::now();
    let before = watch.sight;
    watch.sight = before.with(change);
    watch.mark(before, now);
    let since = Some(now.checked_sub(ago).unwrap_or(now));
    if matches!(change, Change::Locked(_) | Change::Display(_)) {
        watch.dark_since = since;
    } else {
        watch.covered_since = since;
    }
    GENERATION.fetch_add(1, Ordering::SeqCst) + 1
}

/// The bench build's `recycle-at-threshold`: once a minute, recycles if the
/// page process has grown `above` past where it settled, whether or not
/// anyone can see the dock (never while something is open on it), so a
/// long run can show what recycling does to memory.
#[cfg(feature = "bench")]
pub fn at_threshold(app: &AppHandle, above: u64) {
    let app = app.clone();
    info!(
        "memory: bench: recycle at {} MB over settled",
        plan::mb(above)
    );
    let overrides = Overrides {
        any_sight: true,
        above: Some(above),
        ..Overrides::default()
    };
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(plan::LOOK_AGAIN_AFTER).await;
            match attempt(&app, overrides).await {
                Ok(()) | Err("under the threshold" | "not settled yet") => {}
                Err(reason) => info!("memory: recycle skipped ({reason})"),
            }
        }
    });
}

/// Looks `wait` from now and, while the dock stays out of sight the same
/// way (`generation`), again: at the moment it is due, then
/// [`plan::RETRY_AFTER`] after each attempt. `overrides` count for the
/// first attempt only.
fn look_after(app: &AppHandle, wait: Duration, generation: u64, overrides: Overrides) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (mut wait, mut overrides) = (wait, overrides);
        loop {
            tokio::time::sleep(wait).await;
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let (sight, lasted) = sight_now();
            let Some(due) = plan::due_in(sight, lasted) else {
                return;
            };
            if !due.is_zero() {
                wait = plan::look_again_in(due);
                continue;
            }
            if let Err(reason) = attempt(&app, overrides).await {
                info!("memory: recycle skipped ({reason})");
            }
            overrides = Overrides::default();
            wait = plan::RETRY_AFTER;
        }
    });
}

/// One recycle unless one is under way. `Err`: why it was skipped.
async fn attempt(app: &AppHandle, overrides: Overrides) -> Result<(), &'static str> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("one is under way");
    }
    let result = recycle(app, overrides).await;
    RUNNING.store(false, Ordering::SeqCst);
    result
}

/// One recycle, start to end. `Err`: why it was skipped or given up.
async fn recycle(app: &AppHandle, overrides: Overrides) -> Result<(), &'static str> {
    let on_ui = app.clone();
    let held = on_main(app, move || held_now(&on_ui), UI_WAIT)
        .await
        .ok_or("the UI thread did not answer")?;
    let old = renderers(app).await.ok_or("no WebView2 process list")?;
    let before = committed(&old).ok_or("page process memory unread")?;
    let settled = Some(SETTLED.load(Ordering::SeqCst)).filter(|bytes| *bytes != 0);
    let (sight, lasted) = sight_now();
    if let Decision::Skip(reason) = plan::decide(sight, lasted, held, settled, before, overrides) {
        return Err(reason);
    }

    let started = Instant::now();
    let (tell, told) = mpsc::unbounded_channel();
    let (end, ending) = std::sync::mpsc::channel();
    // The kernel wait holds the old processes' handles from here, so a
    // process id used again later can't be mistaken for them.
    watch_exit(&old, tell.clone(), ending)?;
    *BACK.lock().unwrap_or_else(PoisonError::into_inner) = Some(tell);
    let heard = listen_for_reports();
    let leaving = listen_for_leaving();
    let on_ui = app.clone();
    let blanked = on_main(app, move || blank_all(&on_ui), UI_WAIT).await;
    let left = blanked.is_some() && pages_left(leaving).await;
    let waited = match blanked.filter(|()| left) {
        // Every page has reached `about:blank`: the old process ends. In
        // sight already (it came back before the wait was set up): the
        // shorter wait from the start. The bench's any-sight runs are in
        // sight throughout and wait as if not.
        Some(()) => {
            crate::page_crash::recycle_ends(&old);
            let _ = end.send(());
            let seen = !overrides.any_sight && !sight_now().0.unseen();
            let waited = wait_gone(told, seen).await;
            // Settled only once every page has heard: a report still on its
            // way stays the recycle's.
            if waited.gone && reports_heard(heard).await {
                crate::page_crash::recycle_settled(&old);
            }
            Some(waited)
        }
        // A page may not have left: the process isn't ended (dropping
        // `end` lets the wait go).
        None => None,
    };
    if blanked.is_some() && !left {
        // Nothing ended, nothing counted: the blank pages load again, the
        // others stop leaving and stay as they are. Tried again later.
        stop_listening();
        let on_ui = app.clone();
        if app
            .run_on_main_thread(move || stay_or_load(&on_ui))
            .is_err()
        {
            warn!("memory: the pages could not be sent back");
        }
        return Err("a page did not leave its process in time; nothing was ended");
    }
    stop_listening();
    let (drew, drawn) = oneshot::channel();
    *DREW.lock().unwrap_or_else(PoisonError::into_inner) = Some(drew);
    // Every page that left goes back, whatever happened. If the UI thread
    // didn't answer, the blanking runs later, and this after it, in turn.
    let reloading = Instant::now();
    reload_all(app);
    // The page must have drawn before anyone can see the dock again: logged,
    // so a run (and a real lock) shows it did.
    let drawn = tokio::time::timeout(DRAW_WAIT, drawn)
        .await
        .is_ok_and(|drew| drew.is_ok());
    DREW.lock().unwrap_or_else(PoisonError::into_inner).take();
    let drawn_ms = reloading.elapsed().as_millis();
    let drawn_unseen = drawn && sight_now().0.unseen();
    if drawn {
        info!(
            drawn_ms,
            drawn_unseen, "memory: the reloaded dock page drew"
        );
    } else {
        warn!(
            "memory: the reloaded dock page hasn't drawn within {} s",
            DRAW_WAIT.as_secs()
        );
    }

    let Some(waited) = waited.filter(|waited| waited.gone) else {
        return Err(if waited.is_some_and(|waited| waited.seen) {
            "the dock came back in sight before the old page process ended; pages loaded again"
        } else {
            "the old page process stayed; pages loaded again"
        });
    };
    let ms = started.elapsed().as_millis();
    SETTLED.store(0, Ordering::SeqCst);
    start(app);
    tokio::time::sleep(AFTER_WAIT).await;
    let new = renderers(app).await.unwrap_or_default();
    crate::page_crash::hold_new(&new);
    let after = committed(&new).map_or_else(|| "unread".to_owned(), plan::mb);
    info!(
        ?old,
        ?new,
        sight = sight.why(),
        seen_during = waited.seen,
        "memory: recycled page process before={} MB after={after} MB ms={ms}",
        plan::mb(before)
    );
    Ok(())
}

/// How the wait for the old process ended.
#[derive(Debug, Clone, Copy)]
struct Waited {
    /// The old process exited.
    gone: bool,
    /// The dock came back in sight meanwhile.
    seen: bool,
}

/// Waits for the old process to exit: up to [`plan::GONE_WITHIN`], or
/// [`plan::SEEN_GRACE`] once the dock is back in sight (`seen`: already).
async fn wait_gone(mut told: mpsc::UnboundedReceiver<Ended>, seen: bool) -> Waited {
    let mut seen = seen;
    let now = tokio::time::Instant::now();
    let mut deadline = now
        + if seen {
            plan::SEEN_GRACE
        } else {
            plan::GONE_WITHIN
        };
    loop {
        match tokio::time::timeout_at(deadline, told.recv()).await {
            Ok(Some(Ended::Gone)) => return Waited { gone: true, seen },
            Ok(Some(Ended::Seen)) => {
                if !seen {
                    seen = true;
                    deadline = deadline.min(tokio::time::Instant::now() + plan::SEEN_GRACE);
                }
            }
            Ok(None) | Err(_) => return Waited { gone: false, seen },
        }
    }
}

/// A web view heard its page process end (`page_crash`). While the pages
/// are blank, the recycle waits for every page that left to hear it.
pub fn page_told(label: &str) {
    if let Some(tell) = TOLD.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        let _ = tell.send(label.to_owned());
    }
}

fn listen_for_reports() -> mpsc::UnboundedReceiver<String> {
    let (tell, heard) = mpsc::unbounded_channel();
    *TOLD.lock().unwrap_or_else(PoisonError::into_inner) = Some(tell);
    heard
}

fn stop_listening() {
    BACK.lock().unwrap_or_else(PoisonError::into_inner).take();
    TOLD.lock().unwrap_or_else(PoisonError::into_inner).take();
    LEAVING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
}

/// A web view has reached `about:blank` (`page_crash`). While the pages
/// are leaving, the recycle waits for every page that left to reach it.
pub fn page_left(label: &str) {
    let leaving = LEAVING.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(tell) = leaving.as_ref() else {
        return;
    };
    let mut blank = BLANK.lock().unwrap_or_else(PoisonError::into_inner);
    if !blank.iter().any(|known| known == label) {
        blank.push(label.to_owned());
    }
    let _ = tell.send(label.to_owned());
}

/// Whether the recycle has this page at `about:blank` now.
pub fn is_blank(label: &str) -> bool {
    BLANK
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|known| known == label)
}

fn listen_for_leaving() -> mpsc::UnboundedReceiver<String> {
    let (tell, heard) = mpsc::unbounded_channel();
    BLANK.lock().unwrap_or_else(PoisonError::into_inner).clear();
    crate::page_crash::forget_stopped();
    *LEAVING.lock().unwrap_or_else(PoisonError::into_inner) = Some(tell);
    heard
}

/// Waits, up to [`LEFT_WAIT`], until every page sent away ([`LEFT`]) has
/// reached `about:blank`. Ending the process before (CI on f9eacdf to
/// b914bfd: every page reported "beside a recycle") ends pages mid-way.
async fn pages_left(mut heard: mpsc::UnboundedReceiver<String>) -> bool {
    let mut waiting: Vec<String> = LEFT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(label, _)| label.clone())
        .collect();
    waiting.retain(|label| !is_blank(label));
    let pages = waiting.len();
    let started = Instant::now();
    let deadline = tokio::time::Instant::now() + LEFT_WAIT;
    while !waiting.is_empty() {
        match tokio::time::timeout_at(deadline, heard.recv()).await {
            Ok(Some(label)) => waiting.retain(|left| *left != label),
            Ok(None) | Err(_) => break,
        }
    }
    let ms = started.elapsed().as_millis();
    if waiting.is_empty() {
        info!(pages, ms, "memory: every page has left its process");
        return true;
    }
    warn!(still = ?waiting, ms, "memory: a page did not leave its process; nothing is ended");
    false
}

/// After a recycle that ended nothing: the pages that reached
/// `about:blank` load again; a page still leaving stops and stays as it
/// is, never loaded again while it shows (`page_crash::stop_leaving`).
/// Main thread.
fn stay_or_load(app: &AppHandle) {
    let blank = std::mem::take(&mut *BLANK.lock().unwrap_or_else(PoisonError::into_inner));
    let pages = std::mem::take(&mut *LEFT.lock().unwrap_or_else(PoisonError::into_inner));
    for (label, page) in pages {
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        if !blank.contains(&label) {
            crate::page_crash::stop_leaving(&window, page);
        } else if let Err(err) = window.navigate(page) {
            warn!(%err, label, "memory: a page did not load again");
        }
    }
}

/// Every page that left loads again, on the main thread.
fn reload_all(app: &AppHandle) {
    let on_ui = app.clone();
    if app.run_on_main_thread(move || load_again(&on_ui)).is_err() {
        warn!("memory: the pages could not be sent back");
    }
}

/// Waits, up to [`TOLD_WAIT`], until every page that left has heard its
/// old process end, so each report finds its page still blank and leaves
/// it to the recycle. WebView2 tells the web views on the UI thread some
/// time after the process has gone; loading the pages first (CI on 5b3b640
/// and 503050a) loaded every page twice, and judged each report beside the
/// recycle. Whether every page heard.
async fn reports_heard(mut heard: mpsc::UnboundedReceiver<String>) -> bool {
    let mut waiting: Vec<String> = LEFT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|(label, _)| label.clone())
        .collect();
    let pages = waiting.len();
    let started = Instant::now();
    let deadline = tokio::time::Instant::now() + TOLD_WAIT;
    while !waiting.is_empty() {
        match tokio::time::timeout_at(deadline, heard.recv()).await {
            Ok(Some(label)) => waiting.retain(|left| *left != label),
            Ok(None) | Err(_) => break,
        }
    }
    let ms = started.elapsed().as_millis();
    if waiting.is_empty() {
        info!(pages, ms, "memory: every page heard its old process end");
        true
    } else {
        warn!(
            unheard = ?waiting,
            ms,
            "memory: not every page heard its old process end; the pages load again"
        );
        false
    }
}

/// Runs `work` on the main thread and waits up to `wait` for its answer.
async fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
    wait: Duration,
) -> Option<T> {
    let (tell, told) = oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tell.send(work());
    })
    .ok()?;
    tokio::time::timeout(wait, told).await.ok()?.ok()
}

/// What the dock has open now. Main thread.
fn held_now(app: &AppHandle) -> Held {
    Held {
        menu: crate::menu::showing(),
        panel: crate::panel::current().is_some(),
        previews: crate::preview::showing(),
        drag: crate::dock::dragging_now(),
        keyboard: app
            .get_webview_window(crate::DOCK_LABEL)
            .and_then(|dock| dock.is_focused().ok())
            .unwrap_or(false),
    }
}

/// Sends every web view to `about:blank`, keeping in [`LEFT`] the pages
/// that left and where each was. Once the dock page has left, the dock's
/// shadow stays hidden until it reports a frame drawn again. Main thread.
fn blank_all(app: &AppHandle) {
    let Ok(blank) = Url::parse("about:blank") else {
        return;
    };
    let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
    for (label, window) in app.webview_windows() {
        let Ok(page) = window.url() else {
            warn!(label, "memory: a page's address is unknown; it stays");
            continue;
        };
        match window.navigate(blank.clone()) {
            Ok(()) => {
                if label == crate::DOCK_LABEL {
                    crate::dock::pages_reloading();
                }
                left.push((label, page));
            }
            Err(err) => warn!(%err, label, "memory: a page did not leave"),
        }
    }
}

/// Every page that left ([`LEFT`]) loads again where it was. Main thread.
fn load_again(app: &AppHandle) {
    BLANK.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let pages = std::mem::take(&mut *LEFT.lock().unwrap_or_else(PoisonError::into_inner));
    for (label, page) in pages {
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        if let Err(err) = window
            .navigate(page.clone())
            .or_else(|_| window.navigate(page))
        {
            warn!(%err, label, "memory: a page did not load again");
        }
    }
}

/// The page (renderer) processes of the dock's WebView2 environment.
async fn renderers(app: &AppHandle) -> Option<Vec<u32>> {
    let dock = app.get_webview_window(crate::DOCK_LABEL)?;
    let (tell, told) = oneshot::channel();
    dock.with_webview(move |webview| {
        let _ = tell.send(list_renderers(&webview.controller()));
    })
    .ok()?;
    tokio::time::timeout(UI_WAIT, told).await.ok()?.ok()?
}

fn list_renderers(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> Option<Vec<u32>> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2Environment8,
    };
    use windows::core::Interface;

    // SAFETY: a COM call on the live controller, on the UI thread where
    // `with_webview` runs its closure.
    let core = unsafe { controller.CoreWebView2() }.ok()?;
    // SAFETY: as above, on the web view we just obtained.
    let environment = unsafe { core.cast::<ICoreWebView2_2>().ok()?.Environment() }.ok()?;
    crate::page_crash::renderer_pids(&environment.cast::<ICoreWebView2Environment8>().ok()?)
}

/// The committed (private) bytes of `pids`, summed. `None` if there are
/// none or one can't be read.
fn committed(pids: &[u32]) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    if pids.is_empty() {
        return None;
    }
    let mut total = 0u64;
    for &pid in pids {
        // SAFETY: opens a process by id for reading only; closed below.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).unwrap_or(0);
        // SAFETY: `counters` is a PROCESS_MEMORY_COUNTERS_EX of `size`
        // bytes, which starts with a PROCESS_MEMORY_COUNTERS, as the call
        // allows.
        let read = unsafe {
            GetProcessMemoryInfo(
                process,
                std::ptr::from_mut(&mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                size,
            )
        };
        // SAFETY: the handle is ours (opened above) and closed once.
        let _ = unsafe { CloseHandle(process) };
        read.ok()?;
        total += u64::try_from(counters.PrivateUsage).ok()?;
    }
    Some(total)
}

/// While the recycle waits for the reloaded dock page to draw: tells it.
static DREW: Mutex<Option<oneshot::Sender<()>>> = Mutex::new(None);

/// The dock page drew again after the pages left (`dock::on_frame_drawn`).
pub fn dock_drew_again() {
    if let Some(drew) = DREW.lock().unwrap_or_else(PoisonError::into_inner).take() {
        let _ = drew.send(());
    }
}

/// Once `ending` says every page has left, ends every process in `pids`,
/// then tells `tell` once all have exited, or never if one is still there
/// after [`plan::GONE_WITHIN`] and a little. If `ending` is dropped unsent,
/// nothing is ended. A kernel wait on a thread of its own, which ends with
/// it.
fn watch_exit(
    pids: &[u32],
    tell: mpsc::UnboundedSender<Ended>,
    ending: std::sync::mpsc::Receiver<()>,
) -> Result<(), &'static str> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
        WaitForMultipleObjects,
    };

    let mut handles = Vec::new();
    for &pid in pids {
        // SAFETY: opens a process by id to wait on and end; closed below.
        let opened = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) };
        let Ok(handle) = opened else {
            close_all(&handles);
            return Err("the page process can't be watched");
        };
        handles.push(handle.0 as isize);
    }
    let wait =
        u32::try_from((plan::GONE_WITHIN + Duration::from_secs(1)).as_millis()).unwrap_or(u32::MAX);
    let spawned = std::thread::Builder::new()
        .name("recycle-wait".into())
        .spawn(move || {
            let waited: Vec<HANDLE> = handles
                .iter()
                .map(|handle| HANDLE(*handle as *mut _))
                .collect();
            if ending.recv().is_ok() {
                for &handle in &waited {
                    // SAFETY: the handle is open (opened above, with the
                    // right to end the process) until the loop below
                    // closes it.
                    let code = kaleo_core::page_crash::ENDED_CODE;
                    // SAFETY: as above.
                    if let Err(err) = unsafe { TerminateProcess(handle, code) } {
                        warn!(%err, "memory: the old page process could not be ended");
                    }
                }
                // SAFETY: every handle is open (opened above) until the
                // loop below closes it.
                let result = unsafe { WaitForMultipleObjects(&waited, true, wait) };
                if result == WAIT_OBJECT_0 {
                    let _ = tell.send(Ended::Gone);
                }
            }
            for handle in waited {
                // SAFETY: each handle is ours and closed once.
                let _ = unsafe { CloseHandle(handle) };
            }
        });
    spawned.map(drop).map_err(|_| "no thread to wait on")
}

fn close_all(handles: &[isize]) {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    for handle in handles {
        // SAFETY: each handle is ours and closed once.
        let _ = unsafe { CloseHandle(HANDLE(*handle as *mut _)) };
    }
}
