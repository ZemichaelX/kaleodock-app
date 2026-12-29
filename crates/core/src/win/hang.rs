//! The UI thread's own hang detector, on in every build.
//!
//! A hook on the UI thread notes each message the thread takes from its
//! queue. A monitor thread sleeps until the UI thread takes one, then posts
//! a ping, which the UI thread answers the next time it takes a message. If
//! the ping isn't answered within [`STALL_MS`] of the message the thread is
//! busy with (and within `ANSWER_GRACE_MS` of the ping: a thread that
//! finished its last message long ago answers at once), the thread is
//! stuck: the monitor has the watchdog program take
//! the thread's stack (`kaleo-watchdog --stack`), at 250 ms and again at 2 s
//! if it is still stuck, and once the thread answers, logs how long it
//! didn't, with the stacks. A thread still stuck after 5 s is logged then
//! too, so a deadlock leaves its stack in the log.
//!
//! Each report also goes to its own small file (`ui-stalls.log` beside the
//! log), which kaleo.log's rotation never drops: the one to send when the
//! dock froze.
//!
//! Idle, nothing runs: the monitor waits on an event the hook sets only
//! after a message. While the UI is busy, it pings at most four times a
//! second. The stack is taken out of process, as walking a frozen thread
//! from inside its own process can deadlock on a lock it holds.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tracing::{info, warn};
use windows::Win32::Foundation::{HANDLE, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcessId, GetCurrentThreadId, INFINITE, OpenThread, ResumeThread,
    SetEvent, THREAD_SUSPEND_RESUME, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, MSG, PM_REMOVE, PostThreadMessageW, RegisterWindowMessageW,
    SetWindowsHookExW, WH_GETMESSAGE, WM_NULL,
};
use windows::core::{PCWSTR, w};

use crate::hang::{Stall, StallReport};

/// A UI thread busy this long without taking a message is stuck.
pub const STALL_MS: u64 = 250;
/// When a second stack is taken, if the thread is still stuck.
const SECOND_STACK_MS: u64 = 2000;
/// A thread stuck this long is logged before it answers.
const STILL_STUCK_MS: u64 = 5000;
/// While the UI is busy, how often it is pinged.
const RECHECK: Duration = Duration::from_millis(250);
/// A thread waiting for messages takes a ping at once; one that hasn't
/// within this is busy. A ping sent long after the thread's last message
/// is given this long even if that message is already `STALL_MS` old: the
/// thread may have finished it long ago and be waiting.
const ANSWER_GRACE_MS: u64 = 50;
/// The most a stack may take.
const STACK_WAIT: Duration = Duration::from_secs(10);
/// The stall file past this size moves to `.old.log` and starts again.
const STALL_FILE_MAX: u64 = 512 * 1024;

struct Shared {
    ui_tid: u32,
    /// Our ping, a registered message no one else posts.
    ping: u32,
    epoch: Instant,
    /// When the UI thread last took a message other than a ping (µs since
    /// `epoch`).
    took: AtomicU64,
    /// When the UI thread last answered a ping (µs since `epoch`): a stall
    /// ends there, not when the monitor gets round to it (taking a stack
    /// can take a second).
    answered_at: AtomicU64,
    /// `took` as the ping was answered: the message the thread was busy
    /// with, if it took none after the ping was sent.
    answered_after: AtomicU64,
    /// The monitor waits on `wake`: the hook sets it after a message.
    asleep: AtomicBool,
    stopped: AtomicBool,
    wake: Event,
    answered: Event,
    /// The UI thread, to resume it if a stack helper died holding it.
    ui_thread: OwnedHandle,
    watchdog: PathBuf,
    /// Where each report also goes; `None`: only the log.
    stall_file: Option<PathBuf>,
}

impl Shared {
    fn now_us(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(u64::MAX)
    }
}

static SHARED: OnceLock<Shared> = OnceLock::new();

/// When the dock was first on screen (µs since the detector's epoch, at
/// least 1); 0 until then.
static FIRST_SHOWN_US: AtomicU64 = AtomicU64::new(0);

/// The dock is on screen for the first time. A stall that began before
/// this is start time: no one could touch the dock yet, and Windows'
/// taskbar was still there. Its report says so, and the stall file gets
/// this line with how long the start took, which CI holds to the start
/// limit (scripts/ci/ui-stalls.ps1).
pub fn first_shown(start_ms: Option<u64>) {
    let Some(shared) = SHARED.get() else {
        return;
    };
    if FIRST_SHOWN_US
        .compare_exchange(
            0,
            shared.now_us().max(1),
            Ordering::SeqCst,
            Ordering::SeqCst,
        )
        .is_err()
    {
        return;
    }
    let line = start_ms.map_or_else(
        || "dock: first shown".to_owned(),
        |ms| format!("dock: first shown, {ms} ms after the start"),
    );
    let Some(path) = &shared.stall_file else {
        return;
    };
    // On a thread of its own: this is the UI thread, the dock has just come
    // up and Windows' taskbar still stands behind it. Where a virus scanner
    // holds a file it doesn't know, opening one can take seconds (KD-314).
    let write = move || {
        if let Err(err) = add_to_stall_file(path, &line) {
            warn!(%err, "ui: could not write the stall file");
        }
    };
    if let Err(err) = std::thread::Builder::new()
        .name("stall-file".to_owned())
        .spawn(write)
    {
        warn!(%err, "ui: no thread to write the stall file");
    }
}

/// A report of a stall that began (at `start`, µs) before the dock was
/// first on screen says so on its first line.
fn tagged(report: String, start: u64) -> String {
    let shown = FIRST_SHOWN_US.load(Ordering::SeqCst);
    if shown != 0 && start >= shown {
        return report;
    }
    match report.split_once('\n') {
        Some((first, rest)) => format!("{first} (before the dock's first show)\n{rest}"),
        None => format!("{report} (before the dock's first show)"),
    }
}

/// An unnamed auto-reset event.
struct Event(OwnedHandle);

impl Event {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: plain call; auto-reset, unset, unnamed.
        let handle = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }?;
        // SAFETY: a fresh handle that nothing else owns.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(handle.0) }))
    }

    fn set(&self) {
        // SAFETY: the event is open for as long as `self`.
        let _ = unsafe { SetEvent(HANDLE(self.0.as_raw_handle())) };
    }

    /// Whether it was set within `wait` (`None`: no limit).
    fn wait(&self, wait: Option<Duration>) -> bool {
        let ms = wait.map_or(INFINITE, |wait| {
            u32::try_from(wait.as_millis()).unwrap_or(INFINITE - 1)
        });
        // SAFETY: the event is open for as long as `self`.
        let result = unsafe { WaitForSingleObject(HANDLE(self.0.as_raw_handle()), ms) };
        result == WAIT_OBJECT_0
    }
}

/// Starts the detector for the calling thread, which must be the UI thread
/// (its message loop running for the life of the app). `watchdog` is the
/// watchdog program, which takes the stacks; `stall_file`, a file each
/// report is also added to.
pub fn start(watchdog: PathBuf, stall_file: Option<PathBuf>) -> windows::core::Result<()> {
    // SAFETY: plain call.
    let ui_tid = unsafe { GetCurrentThreadId() };
    // SAFETY: plain call; the handle is owned right below.
    let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, ui_tid) }?;
    // SAFETY: a fresh handle that nothing else owns.
    let ui_thread = unsafe { OwnedHandle::from_raw_handle(thread.0) };
    // SAFETY: a constant name.
    let ping = unsafe { RegisterWindowMessageW(w!("KaleoDock.UiPing")) };
    if ping == 0 {
        return Err(windows::core::Error::from_thread());
    }
    let shared = Shared {
        ui_tid,
        ping,
        epoch: Instant::now(),
        took: AtomicU64::new(0),
        answered_at: AtomicU64::new(0),
        answered_after: AtomicU64::new(0),
        asleep: AtomicBool::new(false),
        stopped: AtomicBool::new(false),
        wake: Event::new()?,
        answered: Event::new()?,
        ui_thread,
        watchdog,
        stall_file,
    };
    if SHARED.set(shared).is_err() {
        return Ok(());
    }
    // SAFETY: `on_message` matches HOOKPROC and lives for the program; the
    // hook is this thread's own (no module needed). It stays for the life of
    // the app.
    unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(on_message), None, ui_tid) }?;
    std::thread::Builder::new()
        .name("hang-detector".into())
        .spawn(monitor)
        .map_err(|_| windows::core::Error::from_thread())?;
    info!(stall_ms = STALL_MS, "ui: hang detector on");
    Ok(())
}

/// The app is ending: a UI thread busy shutting down is not a hang.
pub fn stop() {
    if let Some(shared) = SHARED.get() {
        shared.stopped.store(true, Ordering::SeqCst);
        shared.wake.set();
    }
}

unsafe extern "system" fn on_message(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == i32::try_from(HC_ACTION).unwrap_or(-1)
        && wparam.0 & usize::try_from(PM_REMOVE.0).unwrap_or(0) != 0
        && let Some(shared) = SHARED.get()
    {
        // SAFETY: for WH_GETMESSAGE with HC_ACTION, `lparam` points to the
        // message being taken, which the hook may change.
        if let Some(message) = unsafe { (lparam.0 as *mut MSG).as_mut() } {
            if message.message == shared.ping && message.hwnd.0.is_null() {
                // Answered; no one else needs to see it.
                message.message = WM_NULL;
                shared
                    .answered_after
                    .store(shared.took.load(Ordering::SeqCst), Ordering::SeqCst);
                shared.answered_at.store(shared.now_us(), Ordering::SeqCst);
                shared.answered.set();
            } else {
                shared.took.store(shared.now_us(), Ordering::SeqCst);
                if shared.asleep.swap(false, Ordering::SeqCst) {
                    shared.wake.set();
                }
            }
        }
    }
    // SAFETY: every message goes on to the next hook.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn monitor() {
    let Some(shared) = SHARED.get() else { return };
    let mut checked = 0;
    loop {
        // Asleep until the UI thread takes a message we haven't checked.
        shared.asleep.store(true, Ordering::SeqCst);
        if shared.took.load(Ordering::SeqCst) == checked {
            shared.wake.wait(None);
        }
        shared.asleep.store(false, Ordering::SeqCst);
        if shared.stopped.load(Ordering::SeqCst) {
            return;
        }
        loop {
            let took = shared.took.load(Ordering::SeqCst);
            if !ping(shared, took) {
                return;
            }
            checked = took;
            std::thread::sleep(RECHECK);
            if shared.took.load(Ordering::SeqCst) == checked {
                break;
            }
        }
    }
}

/// Pings the UI thread busy since `took`; reports it if stuck. False once
/// the detector should end.
fn ping(shared: &Shared, took: u64) -> bool {
    shared.answered.wait(Some(Duration::ZERO));
    // SAFETY: plain call; a thread message the hook takes back.
    if unsafe { PostThreadMessageW(shared.ui_tid, shared.ping, WPARAM(0), LPARAM(0)) }.is_err() {
        // The UI thread has gone (or its queue is full); nothing to watch.
        return false;
    }
    let posted = shared.now_us();
    let busy = posted.saturating_sub(took) / 1000;
    let budget = Duration::from_millis(STALL_MS.saturating_sub(busy).max(ANSWER_GRACE_MS));
    if shared.answered.wait(Some(budget)) {
        return true;
    }
    let mut stall = Stall::new();
    let mut answered = false;
    for at_ms in [STALL_MS, SECOND_STACK_MS, STILL_STUCK_MS] {
        // Until the next mark, unless it answers first.
        let busy = shared.now_us().saturating_sub(took) / 1000;
        if busy < at_ms
            && shared
                .answered
                .wait(Some(Duration::from_millis(at_ms - busy)))
        {
            answered = true;
            break;
        }
        if shared.stopped.load(Ordering::SeqCst) {
            return false;
        }
        if at_ms == STILL_STUCK_MS {
            let ms = shared.now_us().saturating_sub(took) / 1000;
            log(
                shared,
                &tagged(stall.report(StallReport::StillStuck(ms)), took),
            );
        } else {
            let at = shared.now_us().saturating_sub(took) / 1000;
            let lines = take_stack(shared);
            // A thread that answered while its stack was taken may already
            // have moved on: say so.
            let moved_on = shared.answered.wait(Some(Duration::ZERO));
            stall.add_stack(at, lines, moved_on);
            if moved_on {
                answered = true;
                break;
            }
        }
    }
    if !answered {
        shared.answered.wait(None);
    }
    if shared.stopped.load(Ordering::SeqCst) {
        return false;
    }
    // Busy since the message taken at `took` if it took no other before
    // answering; else the stall is what the ping waited.
    let start = if shared.answered_after.load(Ordering::SeqCst) == took {
        took
    } else {
        posted
    };
    let ms = shared
        .answered_at
        .load(Ordering::SeqCst)
        .saturating_sub(start)
        / 1000;
    if ms >= STALL_MS {
        log(
            shared,
            &tagged(stall.report(StallReport::Answered(ms)), start),
        );
    }
    true
}

/// To the log and the stall file.
fn log(shared: &Shared, report: &str) {
    warn!("{report}");
    if let Some(path) = &shared.stall_file
        && let Err(err) = add_to_stall_file(path, report)
    {
        warn!(%err, "ui: could not write the stall file");
    }
}

fn add_to_stall_file(path: &Path, report: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    if std::fs::metadata(path).is_ok_and(|meta| meta.len() > STALL_FILE_MAX) {
        std::fs::rename(path, path.with_extension("old.log"))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    writeln!(file, "[{at}] {report}")
}

/// The UI thread's stack from the watchdog program, one line per frame.
fn take_stack(shared: &Shared) -> Vec<String> {
    // SAFETY: plain call.
    let pid = unsafe { GetCurrentProcessId() };
    match run_stack_helper(&shared.watchdog, pid, shared.ui_tid) {
        Ok(lines) => lines,
        Err(err) => {
            // It may have died with the thread suspended: resume it. On a
            // thread that isn't suspended this does nothing.
            // SAFETY: plain call on our open handle to the UI thread.
            let _ = unsafe { ResumeThread(HANDLE(shared.ui_thread.as_raw_handle())) };
            vec![format!("stack: {err}")]
        }
    }
}

fn run_stack_helper(exe: &Path, pid: u32, tid: u32) -> Result<Vec<String>, String> {
    let child = std::process::Command::new(exe)
        .args(["--stack", &pid.to_string(), &tid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|err| format!("no stack helper: {err}"))?;
    let (done, output) = mpsc::channel();
    std::thread::Builder::new()
        .name("stack-helper".into())
        .spawn(move || {
            let _ = done.send(child.wait_with_output());
        })
        .map_err(|err| format!("no thread to wait on the stack helper: {err}"))?;
    let output = output
        .recv_timeout(STACK_WAIT)
        .map_err(|_| {
            format!(
                "the stack helper didn't answer in {} s",
                STACK_WAIT.as_secs()
            )
        })?
        .map_err(|err| format!("the stack helper failed: {err}"))?;
    let lines: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    if output.status.success() {
        Ok(lines)
    } else {
        Err(lines.join(" / "))
    }
}
