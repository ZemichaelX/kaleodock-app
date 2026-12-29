//! The instance lock: a named mutex that the running app *owns*.
//!
//! Ownership, not existence, is what counts. Any process may open the mutex
//! (the watchdog does, to check on the app) without making a new copy think
//! the app is still running, and no child process can ever hold the lock:
//! ownership belongs to one thread and is never inherited. The owner releases
//! it on purpose at the start of shutdown; if it dies instead, Windows marks
//! the mutex abandoned and the next copy takes it at once.

use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;

use windows::Win32::Foundation::{
    HANDLE, WAIT_ABANDONED_0, WAIT_EVENT, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForMultipleObjects};
use windows::core::HSTRING;

/// The lock, owned by the thread that claimed it. Dropping it releases the
/// lock, and must happen on that same thread (the type is not `Send`).
#[derive(Debug)]
pub struct InstanceLock {
    mutex: OwnedHandle,
    _owned_by_this_thread: PhantomData<*const ()>,
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // SAFETY: this thread owns the mutex (see `claim`); releasing it once
        // here is the matching call. The handle is then closed by OwnedHandle.
        let _ = unsafe { ReleaseMutex(HANDLE(self.mutex.as_raw_handle())) };
    }
}

/// What came of [`claim`].
#[derive(Debug)]
pub enum Claim {
    /// This thread owns the lock now.
    Owned(InstanceLock),
    /// `others[index]` was signalled before the lock came free.
    Signalled(usize),
    /// Another process still owns the lock.
    TimedOut,
}

/// Waits up to `patience` to own the instance lock, or for one of `others`
/// to be signalled, whichever comes first. A zero `patience` only checks.
/// The wait sleeps in the kernel and wakes the moment the owner releases.
pub fn claim(patience: Duration, others: &[HANDLE]) -> windows::core::Result<Claim> {
    claim_named(crate::INSTANCE_MUTEX_NAME, patience, others)
}

/// Waits up to `patience` for the Do Not Disturb helpers' turn
/// ([`crate::QUIET_TURN_MUTEX_NAME`]).
pub fn claim_quiet_turn(patience: Duration) -> windows::core::Result<Claim> {
    claim_named(crate::QUIET_TURN_MUTEX_NAME, patience, &[])
}

/// Waits up to `patience` for the restores' turn
/// ([`crate::RESTORE_TURN_MUTEX_NAME`]).
pub fn claim_restore_turn(patience: Duration) -> windows::core::Result<Claim> {
    claim_named(crate::RESTORE_TURN_MUTEX_NAME, patience, &[])
}

/// Waits up to `patience` for the wallpaper's turn
/// ([`crate::WALLPAPER_TURN_MUTEX_NAME`]).
pub fn claim_wallpaper_turn(patience: Duration) -> windows::core::Result<Claim> {
    claim_named(crate::WALLPAPER_TURN_MUTEX_NAME, patience, &[])
}

/// [`claim`] with zero patience: the lock, or `None` if a copy is running.
pub fn try_claim() -> windows::core::Result<Option<InstanceLock>> {
    claim_within(Duration::ZERO)
}

/// The lock, waiting up to `patience` for a copy that is ending (a killed
/// process lets go of it only once it has fully ended), or `None` if a copy
/// is still running after that.
pub fn claim_within(patience: Duration) -> windows::core::Result<Option<InstanceLock>> {
    Ok(match claim(patience, &[])? {
        Claim::Owned(lock) => Some(lock),
        Claim::Signalled(_) | Claim::TimedOut => None,
    })
}

fn claim_named(name: &str, patience: Duration, others: &[HANDLE]) -> windows::core::Result<Claim> {
    let name = HSTRING::from(name);
    // SAFETY: `name` outlives the call; default security, not inheritable,
    // not owned at creation (ownership is taken by the wait below).
    let handle = unsafe { CreateMutexW(None, false, &name) }?;
    // SAFETY: `handle` is a fresh handle that nothing else owns.
    let mutex = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    let mut handles = Vec::with_capacity(others.len() + 1);
    handles.push(HANDLE(mutex.as_raw_handle()));
    handles.extend_from_slice(others);
    let ms = u32::try_from(patience.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: every handle is open for the duration of the wait.
    let result = unsafe { WaitForMultipleObjects(&handles, false, ms) };
    Ok(match outcome(result, handles.len()) {
        Wait::Signalled(0) | Wait::Abandoned(0) => Claim::Owned(InstanceLock {
            mutex,
            _owned_by_this_thread: PhantomData,
        }),
        // An event is never abandoned; count it as signalled all the same.
        Wait::Signalled(index) | Wait::Abandoned(index) => Claim::Signalled(index - 1),
        Wait::TimedOut => Claim::TimedOut,
        Wait::Failed => return Err(windows::core::Error::from_thread()),
    })
}

enum Wait {
    Signalled(usize),
    Abandoned(usize),
    TimedOut,
    Failed,
}

fn outcome(result: WAIT_EVENT, count: usize) -> Wait {
    let index = |base: WAIT_EVENT| {
        result
            .0
            .checked_sub(base.0)
            .and_then(|offset| usize::try_from(offset).ok())
            .filter(|offset| *offset < count)
    };
    if result == WAIT_TIMEOUT {
        Wait::TimedOut
    } else if result == WAIT_FAILED {
        Wait::Failed
    } else if let Some(offset) = index(WAIT_ABANDONED_0) {
        Wait::Abandoned(offset)
    } else if let Some(offset) = index(WAIT_OBJECT_0) {
        Wait::Signalled(offset)
    } else {
        Wait::Failed
    }
}

/// Whether a Kaleo Dock copy owns the instance lock right now. Takes the
/// lock for a moment to find out; a starting copy waits for it, so the check
/// never turns a copy away.
#[must_use]
pub fn app_is_running() -> bool {
    matches!(claim(Duration::ZERO, &[]), Ok(Claim::TimedOut))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Instant;

    use windows::Win32::System::Threading::{
        CreateEventW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent,
    };

    use super::*;

    fn unique_name(tag: &str) -> String {
        format!("Local\\KaleoDock.Test.{tag}.{}", std::process::id())
    }

    fn try_named(name: &str) -> bool {
        matches!(claim_named(name, Duration::ZERO, &[]), Ok(Claim::Owned(_)))
    }

    #[test]
    fn only_one_thread_owns_the_lock_and_release_frees_it_at_once()
    -> Result<(), Box<dyn std::error::Error>> {
        let name = unique_name("own");
        let (held_tx, held_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let owner_name = name.clone();
        let owner = std::thread::spawn(move || {
            let claimed = claim_named(&owner_name, Duration::ZERO, &[]);
            let _ = held_tx.send(matches!(claimed, Ok(Claim::Owned(_))));
            // Keep the lock until told to drop it, then keep the thread alive
            // a little longer, like an app that is still exiting: the release
            // has to free the lock, not the end of the thread.
            let lock = claimed;
            let _ = release_rx.recv();
            drop(lock);
            std::thread::sleep(Duration::from_millis(500));
        });
        assert!(held_rx.recv()?, "the first claim owns the lock");
        assert!(!try_named(&name), "a second claim is turned away");

        // A process that only opens the mutex (like the watchdog) does not
        // hold the lock.
        let wide = HSTRING::from(name.as_str());
        // SAFETY: `wide` outlives the call.
        let peek = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &wide) }?;
        // SAFETY: `peek` is a fresh handle we close once.
        let _peek = unsafe { OwnedHandle::from_raw_handle(peek.0) };

        let started = Instant::now();
        release_tx.send(())?;
        let claimed = claim_named(&name, Duration::from_secs(2), &[])?;
        assert!(matches!(claimed, Claim::Owned(_)), "released lock is free");
        assert!(
            started.elapsed() < Duration::from_millis(400),
            "free while the old owner's thread and handles still exist"
        );
        drop(claimed);
        owner.join().map_err(|_| "owner thread panicked")?;
        Ok(())
    }

    #[test]
    fn an_abandoned_lock_is_taken_at_once() -> Result<(), Box<dyn std::error::Error>> {
        let name = unique_name("abandoned");
        let owner_name = name.clone();
        std::thread::spawn(move || {
            // Leak the lock: the thread ends while owning it.
            if let Ok(Claim::Owned(lock)) = claim_named(&owner_name, Duration::ZERO, &[]) {
                std::mem::forget(lock);
            }
        })
        .join()
        .map_err(|_| "owner thread panicked")?;
        assert!(try_named(&name), "an abandoned lock goes to the next claim");
        Ok(())
    }

    #[test]
    fn a_signalled_event_ends_the_wait() -> Result<(), Box<dyn std::error::Error>> {
        let name = unique_name("signal");
        let (held_tx, held_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let owner_name = name.clone();
        let owner = std::thread::spawn(move || {
            let claimed = claim_named(&owner_name, Duration::ZERO, &[]);
            let _ = held_tx.send(());
            let _ = done_rx.recv();
            drop(claimed);
        });
        held_rx.recv()?;
        // SAFETY: anonymous manual-reset event, set before the wait.
        let event = unsafe { CreateEventW(None, true, false, None) }?;
        // SAFETY: `event` is a fresh handle we close once.
        let event = unsafe { OwnedHandle::from_raw_handle(event.0) };
        let raw = HANDLE(event.as_raw_handle());
        // SAFETY: the event is open.
        unsafe { SetEvent(raw) }?;
        let claimed = claim_named(&name, Duration::from_secs(2), &[raw])?;
        assert!(matches!(claimed, Claim::Signalled(0)));
        done_tx.send(())?;
        owner.join().map_err(|_| "owner thread panicked")?;
        Ok(())
    }

    #[test]
    fn wait_results_map_to_outcomes() {
        assert!(matches!(outcome(WAIT_OBJECT_0, 2), Wait::Signalled(0)));
        assert!(matches!(
            outcome(WAIT_EVENT(WAIT_OBJECT_0.0 + 1), 2),
            Wait::Signalled(1)
        ));
        assert!(matches!(outcome(WAIT_ABANDONED_0, 2), Wait::Abandoned(0)));
        assert!(matches!(outcome(WAIT_TIMEOUT, 2), Wait::TimedOut));
        assert!(matches!(outcome(WAIT_FAILED, 2), Wait::Failed));
        assert!(matches!(
            outcome(WAIT_EVENT(WAIT_OBJECT_0.0 + 2), 2),
            Wait::Failed
        ));
    }
}
