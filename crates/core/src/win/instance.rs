//! One running copy at a time, a clean way to ask it to quit, and an answer
//! for a second launch.
//!
//! A new copy first tries to own the instance lock. If another copy owns it,
//! the new copy sets the Show event and waits for whichever comes first: the
//! lock (the other copy was exiting and released it) or the Shown event (the
//! other copy is running and showed itself). Every wait sleeps in the kernel.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use taskbar_guard::windows::instance::{self, Claim};
use taskbar_guard::{QUIT_EVENT_NAME, SHOW_EVENT_NAME, SHOWN_EVENT_NAME};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, ResetEvent, SetEvent,
    WaitForMultipleObjects,
};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::HSTRING;

pub use taskbar_guard::windows::instance::InstanceLock;

/// What a starting copy should do.
#[derive(Debug)]
pub enum Launch {
    /// This copy is the one that runs. `waited` is how long a copy that was
    /// exiting took to let go (zero if the lock was free).
    Run {
        lock: InstanceLock,
        waited: Duration,
    },
    /// A running copy answered and showed itself; this copy exits.
    Answered,
    /// Another copy holds the lock and did not answer in time (it is
    /// starting or stuck); this copy exits.
    Busy,
}

/// Decides whether this copy runs. Must be called on the thread that will
/// release the lock (the main thread): ownership belongs to a thread.
pub fn launch(patience: Duration) -> windows::core::Result<Launch> {
    if let Claim::Owned(lock) = instance::claim(Duration::ZERO, &[])? {
        return Ok(Launch::Run {
            lock,
            waited: Duration::ZERO,
        });
    }
    let started = Instant::now();
    let shown = NamedEvent::create(SHOWN_EVENT_NAME)?;
    shown.reset();
    // The user just started this copy, so Windows lets it put a window in
    // front. It has none: the running copy may, in its place.
    // SAFETY: a plain call. Refused, the running copy asks as it always does.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    NamedEvent::create(SHOW_EVENT_NAME)?.set();
    Ok(match instance::claim(patience, &[shown.raw()])? {
        Claim::Owned(lock) => Launch::Run {
            lock,
            waited: started.elapsed(),
        },
        Claim::Signalled(_) => Launch::Answered,
        Claim::TimedOut => Launch::Busy,
    })
}

/// A named auto-reset event.
#[derive(Debug)]
pub struct NamedEvent {
    event: OwnedHandle,
}

impl NamedEvent {
    /// Opens the event, creating it unset if it doesn't exist yet.
    pub fn create(name: &str) -> windows::core::Result<Self> {
        let name = HSTRING::from(name);
        // SAFETY: `name` outlives the call; auto-reset, initially unset.
        let handle = unsafe { CreateEventW(None, false, false, &name) }?;
        // SAFETY: `handle` is a fresh handle that nothing else owns.
        let event = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Self { event })
    }

    pub(super) fn raw(&self) -> HANDLE {
        HANDLE(self.event.as_raw_handle())
    }

    pub fn set(&self) {
        // SAFETY: the event handle is open and owned by `self`.
        let _ = unsafe { SetEvent(self.raw()) };
    }

    pub fn reset(&self) {
        // SAFETY: the event handle is open and owned by `self`.
        let _ = unsafe { ResetEvent(self.raw()) };
    }
}

/// Blocks until one of `events` is set and returns its index, or `None` if
/// the wait failed. Costs no CPU.
#[must_use]
pub fn wait_any(events: &[&NamedEvent]) -> Option<usize> {
    let handles: Vec<HANDLE> = events.iter().map(|event| event.raw()).collect();
    // SAFETY: every handle is open for the duration of the wait.
    let result = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
    let index = usize::try_from(result.0.checked_sub(WAIT_OBJECT_0.0)?).ok()?;
    (index < handles.len()).then_some(index)
}

/// The events the running copy listens on.
#[derive(Debug)]
pub struct Signals {
    /// `kaleo-dock.exe --quit` and the uninstaller ask for a clean exit.
    pub quit: NamedEvent,
    /// A second launch asks the running copy to show itself.
    pub show: NamedEvent,
    /// The running copy's answer to a second launch.
    pub shown: NamedEvent,
}

impl Signals {
    /// Created by the copy that runs, right after it owns the lock. A Show
    /// left set by a launch that raced this copy's own start is cleared: the
    /// dock appearing answers it.
    pub fn create() -> windows::core::Result<Self> {
        let signals = Self {
            quit: NamedEvent::create(QUIT_EVENT_NAME)?,
            show: NamedEvent::create(SHOW_EVENT_NAME)?,
            shown: NamedEvent::create(SHOWN_EVENT_NAME)?,
        };
        signals.show.reset();
        Ok(signals)
    }
}

/// Asks a running instance to quit. Returns false if none is running.
#[must_use]
pub fn send_quit() -> bool {
    let name = HSTRING::from(QUIT_EVENT_NAME);
    // SAFETY: `name` outlives the call.
    let Ok(handle) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) }) else {
        return false;
    };
    // SAFETY: `handle` is a fresh handle that nothing else owns.
    let event = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    // SAFETY: the handle is open with EVENT_MODIFY_STATE.
    unsafe { SetEvent(HANDLE(event.as_raw_handle())) }.is_ok()
}
