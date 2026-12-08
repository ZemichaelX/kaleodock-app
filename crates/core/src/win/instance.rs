//! One running copy at a time, and a clean way to ask it to quit.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;

use taskbar_guard::{INSTANCE_MUTEX_NAME, QUIT_EVENT_NAME};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::core::HSTRING;

/// Held for the life of the app. Restorers check for it so they never undo
/// the hide of a live instance.
#[derive(Debug)]
pub struct InstanceLock {
    _mutex: OwnedHandle,
}

impl InstanceLock {
    /// Returns `None` if another instance already holds the lock.
    pub fn acquire() -> windows::core::Result<Option<Self>> {
        let name = HSTRING::from(INSTANCE_MUTEX_NAME);
        // SAFETY: `name` outlives the call; default security, no ownership.
        let handle = unsafe { CreateMutexW(None, false, &name) }?;
        // SAFETY: GetLastError reads thread-local state set by CreateMutexW.
        let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        // SAFETY: `handle` is a fresh handle that nothing else owns.
        let mutex = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok((!existed).then_some(Self { _mutex: mutex }))
    }

    /// Like [`Self::acquire`], but gives a copy that is still exiting up to
    /// `patience` to finish, so starting the dock right after quitting it
    /// works. Returns the lock and how long it waited (zero if it was free),
    /// or `None` if another copy still holds it.
    pub fn acquire_within(patience: Duration) -> windows::core::Result<Option<(Self, Duration)>> {
        let started = std::time::Instant::now();
        let mut first = true;
        loop {
            if let Some(lock) = Self::acquire()? {
                let waited = if first {
                    Duration::ZERO
                } else {
                    started.elapsed()
                };
                return Ok(Some((lock, waited)));
            }
            first = false;
            if started.elapsed() >= patience {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// A named event the running app waits on. `kaleo-dock.exe --quit` and the
/// uninstaller set it to ask for a clean exit.
#[derive(Debug)]
pub struct QuitSignal {
    event: OwnedHandle,
}

impl QuitSignal {
    pub fn create() -> windows::core::Result<Self> {
        let name = HSTRING::from(QUIT_EVENT_NAME);
        // SAFETY: `name` outlives the call; auto-reset, initially unset.
        let handle = unsafe { CreateEventW(None, false, false, &name) }?;
        // SAFETY: `handle` is a fresh handle that nothing else owns.
        let event = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Self { event })
    }

    /// Blocks until someone asks the app to quit. Costs no CPU.
    #[must_use]
    pub fn wait(&self) -> bool {
        // SAFETY: the event handle is open and owned by `self`.
        let result = unsafe { WaitForSingleObject(HANDLE(self.event.as_raw_handle()), INFINITE) };
        result == WAIT_OBJECT_0
    }

    /// Asks a running instance to quit. Returns false if none is running.
    #[must_use]
    pub fn send() -> bool {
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
}
