//! Calls into Explorer, made off the UI thread.
//!
//! A call into Explorer (`SHAppBarMessage`, the taskbar's state) waits until
//! Explorer answers, and a hung Explorer would freeze the dock with it. These
//! calls run on one thread of their own instead, in order, and the UI thread
//! doesn't wait for them ([`send`]).
//!
//! At the very end the taskbar must be back before the process goes. There
//! [`close`] drops every call still queued, and [`call_first`] runs the
//! restore on a thread of its own, never behind a call stuck on a hung
//! Explorer, waiting a bounded time while it handles the messages other
//! programs send the UI thread, as the blocking call itself would.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use tracing::{error, info, warn};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW,
    QS_SENDMESSAGE,
};
use windows::core::PCWSTR;

type Job = Box<dyn FnOnce() + Send>;

/// The Explorer thread's queue, or `None` if the thread couldn't be made
/// (calls are then made where they are asked for).
static WORKER: OnceLock<Option<mpsc::Sender<(&'static str, Job)>>> = OnceLock::new();
/// Set by [`close`]: the app is ending.
static CLOSING: AtomicBool = AtomicBool::new(false);
/// Told if the Explorer thread ever ends while the app runs ([`on_lost`]).
static LOST: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Runs [`LOST`] when the Explorer thread's loop ends. A panic there ends
/// the whole process instead (`panic = "abort"`), after the panic hook has
/// put the taskbar back.
struct Ended;

impl Drop for Ended {
    fn drop(&mut self) {
        if CLOSING.load(Ordering::SeqCst) {
            return;
        }
        error!("the Explorer thread ended; calls into Explorer are made where they are asked for");
        if let Some(lost) = LOST.get() {
            lost();
        }
    }
}

fn worker() -> Option<&'static mpsc::Sender<(&'static str, Job)>> {
    WORKER
        .get_or_init(|| {
            let (jobs, queue) = mpsc::channel::<(&'static str, Job)>();
            std::thread::Builder::new()
                .name("shell-calls".into())
                .spawn(move || {
                    let _ended = Ended;
                    let dropped = AtomicUsize::new(0);
                    for (what, job) in queue {
                        if CLOSING.load(Ordering::SeqCst) {
                            if dropped.fetch_add(1, Ordering::SeqCst) == 0 {
                                info!(what, "exit: calls still queued for Explorer are dropped");
                            }
                            continue;
                        }
                        job();
                    }
                })
                .inspect_err(|err| warn!(%err, "no thread for Explorer calls; making them inline"))
                .ok()?;
            Some(jobs)
        })
        .as_ref()
}

/// `lost` runs, on the Explorer thread, if that thread's loop ever ends
/// while the app runs: the dock then treats it as a lost watchdog and puts
/// the taskbar back. Later calls are made where they are asked for. The
/// first `lost` set stays.
pub fn on_lost(lost: impl Fn() + Send + Sync + 'static) {
    let _ = LOST.set(Box::new(lost));
}

/// The app is ending: calls queued for Explorer and not yet started are
/// dropped, and calls sent from now on each run on a thread of their own,
/// so none waits behind one stuck on a hung Explorer.
pub fn close() {
    CLOSING.store(true, Ordering::SeqCst);
}

/// Runs `job` on a thread of its own, or where it is asked for if no
/// thread can be made.
fn spawn(what: &'static str, job: Job) {
    let job = Arc::new(Mutex::new(Some(job)));
    let mine = Arc::clone(&job);
    let spawned = std::thread::Builder::new()
        .name("shell-call-now".into())
        .spawn(move || {
            if let Some(job) = mine.lock().ok().and_then(|mut job| job.take()) {
                job();
            }
        });
    if let Err(err) = spawned {
        warn!(%err, what, "no thread for an Explorer call; making it inline");
        if let Some(job) = job.lock().ok().and_then(|mut job| job.take()) {
            job();
        }
    }
}

/// Runs `job` on the Explorer thread without waiting for it. Once the app
/// is ending ([`close`]), on a thread of its own instead.
pub fn send(what: &'static str, job: impl FnOnce() + Send + 'static) {
    if CLOSING.load(Ordering::SeqCst) {
        spawn(what, Box::new(job));
        return;
    }
    match worker() {
        Some(worker) => {
            if let Err(mpsc::SendError((_, job))) = worker.send((what, Box::new(job))) {
                job();
            }
        }
        None => job(),
    }
}

/// As [`send`], but a job already queued under `pending` and not yet
/// started stands for this one too.
pub fn send_once(
    pending: &'static AtomicBool,
    what: &'static str,
    job: impl FnOnce() + Send + 'static,
) {
    if pending.swap(true, Ordering::SeqCst) {
        return;
    }
    send(what, move || {
        pending.store(false, Ordering::SeqCst);
        job();
    });
}

/// Where a call's answer goes: to the waiting caller or, once it stopped
/// waiting, to the call's `late`.
enum Slot<T> {
    Waiting,
    Answered(T),
    GaveUp,
}

/// Runs `job` at once on a thread of its own, never behind the calls
/// queued for Explorer, and waits at most `wait` for its answer, handling
/// the messages sent to this thread meanwhile. `None` if it didn't answer
/// in time; its answer then goes to `late`. Logs how long it took.
pub fn call_first<T: Send + 'static>(
    what: &'static str,
    wait: Duration,
    job: impl FnOnce() -> T + Send + 'static,
    late: impl FnOnce(T) + Send + 'static,
) -> Option<T> {
    // SAFETY: plain call; manual-reset, unset, unnamed.
    let Ok(event) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
        return Some(job());
    };
    // SAFETY: a fresh handle that nothing else owns.
    let done = Arc::new(unsafe { OwnedHandle::from_raw_handle(event.0) });
    let slot = Arc::new(Mutex::new(Slot::Waiting));
    let (answer, signal) = (Arc::clone(&slot), Arc::clone(&done));
    let started = Instant::now();
    spawn(
        what,
        Box::new(move || {
            let result = job();
            let Ok(mut slot) = answer.lock() else { return };
            if matches!(*slot, Slot::GaveUp) {
                drop(slot);
                late(result);
            } else {
                *slot = Slot::Answered(result);
                // SAFETY: the event is open while `signal` lives.
                let _ = unsafe { SetEvent(HANDLE(signal.as_raw_handle())) };
            }
        }),
    );
    let answered = wait_handling_sent(&done, wait);
    let explorer_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut slot = slot.lock().ok()?;
    match std::mem::replace(&mut *slot, Slot::GaveUp) {
        Slot::Answered(result) => {
            info!(what, explorer_ms, "Explorer answered");
            Some(result)
        }
        Slot::Waiting | Slot::GaveUp => {
            if answered {
                // Set without an answer: can't happen; treat as late.
                warn!(what, "Explorer call ended without an answer");
            } else {
                warn!(
                    what,
                    wait_ms = wait.as_millis(),
                    "Explorer didn't answer in time; the dock goes on without it"
                );
            }
            None
        }
    }
}

/// Waits for `event` at most `wait`, handling messages other threads send
/// this one (as `SendMessage` does while it waits). Posted messages stay
/// queued. True if the event was set.
fn wait_handling_sent(event: &OwnedHandle, wait: Duration) -> bool {
    let handles = [HANDLE(event.as_raw_handle())];
    let deadline = Instant::now() + wait;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let ms = u32::try_from(left.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `handles` holds one open event for the call's duration.
        let result =
            unsafe { MsgWaitForMultipleObjectsEx(Some(&handles), ms, QS_SENDMESSAGE, MWMO_NONE) };
        if result == WAIT_OBJECT_0 {
            return true;
        }
        if result.0 != WAIT_OBJECT_0.0 + 1 {
            return false;
        }
        let mut msg = MSG::default();
        // SAFETY: `msg` is a valid out-pointer; with PM_QS_SENDMESSAGE this
        // only delivers sent messages and removes nothing.
        let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call stuck on a hung Explorer holds the queue; the restore at the
    /// end still runs at once, beside it.
    #[test]
    fn the_restore_never_waits_behind_a_stuck_call() {
        let (release, stuck) = mpsc::channel::<()>();
        let (started, has_started) = mpsc::channel::<()>();
        send("a call Explorer never answers", move || {
            let _ = started.send(());
            let _ = stuck.recv_timeout(Duration::from_secs(10));
        });
        assert!(has_started.recv_timeout(Duration::from_secs(5)).is_ok());
        send("a call queued behind it", || {});
        let asked = Instant::now();
        let answer = call_first("put the taskbar back", Duration::from_secs(3), || 7, drop);
        assert_eq!(answer, Some(7));
        assert!(asked.elapsed() < Duration::from_millis(500));
        let _ = release.send(());
    }

    /// A restore that outlasts its wait gives up in time; its answer goes
    /// to `late`.
    #[test]
    fn a_restore_that_hangs_is_given_up_in_time() {
        let (release, stuck) = mpsc::channel::<()>();
        let (told, late) = mpsc::channel::<u8>();
        let asked = Instant::now();
        let answer = call_first(
            "put the taskbar back",
            Duration::from_millis(200),
            move || {
                let _ = stuck.recv_timeout(Duration::from_secs(10));
                9
            },
            move |late| {
                let _ = told.send(late);
            },
        );
        assert_eq!(answer, None);
        assert!(asked.elapsed() < Duration::from_secs(1));
        let _ = release.send(());
        assert_eq!(late.recv_timeout(Duration::from_secs(5)), Ok(9));
    }
}
