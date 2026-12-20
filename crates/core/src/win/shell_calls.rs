//! Calls into Explorer, made off the UI thread.
//!
//! A call into Explorer (`SHAppBarMessage`, the taskbar's state) waits until
//! Explorer answers, and a hung Explorer would freeze the dock with it. These
//! calls run on one thread of their own instead, in order. The UI thread
//! either waits a bounded time for the answer, handling the messages other
//! programs send it meanwhile as the blocking call itself would, or doesn't
//! wait at all.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use tracing::warn;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW,
    QS_SENDMESSAGE,
};
use windows::core::PCWSTR;

type Job = Box<dyn FnOnce() + Send>;

struct Worker {
    jobs: mpsc::Sender<(&'static str, Job)>,
    epoch: Instant,
    /// When the job running now started (ms since `epoch`, plus one), or 0.
    busy_since: Arc<AtomicU64>,
    /// What it is.
    running: Arc<Mutex<&'static str>>,
}

static WORKER: OnceLock<Option<Worker>> = OnceLock::new();

fn worker() -> Option<&'static Worker> {
    WORKER
        .get_or_init(|| {
            let (jobs, queue) = mpsc::channel::<(&'static str, Job)>();
            let epoch = Instant::now();
            let busy_since = Arc::new(AtomicU64::new(0));
            let running = Arc::new(Mutex::new(""));
            let (busy, now_running) = (Arc::clone(&busy_since), Arc::clone(&running));
            std::thread::Builder::new()
                .name("shell-calls".into())
                .spawn(move || {
                    for (what, job) in queue {
                        if let Ok(mut running) = now_running.lock() {
                            *running = what;
                        }
                        let ms = u64::try_from(epoch.elapsed().as_millis()).unwrap_or(u64::MAX);
                        busy.store(ms.saturating_add(1), Ordering::SeqCst);
                        job();
                        busy.store(0, Ordering::SeqCst);
                    }
                })
                .inspect_err(|err| warn!(%err, "no thread for Explorer calls; making them inline"))
                .ok()?;
            Some(Worker {
                jobs,
                epoch,
                busy_since,
                running,
            })
        })
        .as_ref()
}

impl Worker {
    /// How long the job running now has run, if one is.
    fn busy_for(&self) -> Option<Duration> {
        let since = self.busy_since.load(Ordering::SeqCst);
        let now = u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX);
        (since != 0).then(|| Duration::from_millis(now.saturating_sub(since - 1)))
    }

    fn running(&self) -> &'static str {
        self.running.lock().map_or("", |running| *running)
    }
}

/// Runs `job` on the Explorer thread without waiting for it.
pub fn send(what: &'static str, job: impl FnOnce() + Send + 'static) {
    match worker() {
        Some(worker) => {
            if let Err(mpsc::SendError((_, job))) = worker.jobs.send((what, Box::new(job))) {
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

/// Runs `job` on the Explorer thread and waits at most `wait` for its
/// answer, handling the messages sent to this thread meanwhile. `None` if
/// it didn't answer in time; its answer then goes to `late`, on the
/// Explorer thread. A call queued behind one that has already run longer
/// than `wait` isn't waited for at all.
pub fn call<T: Send + 'static>(
    what: &'static str,
    wait: Duration,
    job: impl FnOnce() -> T + Send + 'static,
    late: impl FnOnce(T) + Send + 'static,
) -> Option<T> {
    let Some(worker) = worker() else {
        return Some(job());
    };
    if let Some(busy) = worker.busy_for()
        && busy > wait
    {
        warn_slow(what, worker.running(), busy);
        // Its answer still comes, late.
        let (job, late) = (job, late);
        send(what, move || late(job()));
        return None;
    }
    // SAFETY: plain call; manual-reset, unset, unnamed.
    let Ok(event) = (unsafe { CreateEventW(None, true, false, PCWSTR::null()) }) else {
        return Some(job());
    };
    // SAFETY: a fresh handle that nothing else owns.
    let done = Arc::new(unsafe { OwnedHandle::from_raw_handle(event.0) });
    let slot = Arc::new(Mutex::new(Slot::Waiting));
    let (answer, signal) = (Arc::clone(&slot), Arc::clone(&done));
    send(what, move || {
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
    });
    let answered = wait_handling_sent(&done, wait);
    let mut slot = slot.lock().ok()?;
    match std::mem::replace(&mut *slot, Slot::GaveUp) {
        Slot::Answered(result) => Some(result),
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

/// Says, at most every 10 s, that a call was skipped behind a slow one.
fn warn_slow(what: &'static str, running: &'static str, busy: Duration) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let now = EPOCH.get_or_init(Instant::now).elapsed().as_secs() + 10;
    let last = LAST.load(Ordering::SeqCst);
    if now >= last + 10
        && LAST
            .compare_exchange(last, now, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    {
        warn!(
            what,
            running,
            busy_ms = busy.as_millis(),
            "Explorer hasn't answered an earlier call; not waiting for this one"
        );
    }
}
