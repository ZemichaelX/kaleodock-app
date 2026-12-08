//! Hides the Windows taskbar while Kaleo Dock runs and always brings it back.
//!
//! The crate is shared by the app and the watchdog so both restore the
//! taskbar with exactly the same code. The rules it enforces:
//!
//! - The original taskbar state is written to a journal on disk *before*
//!   anything is changed, so any process can undo the change later.
//! - A journal left by an earlier run is never overwritten: it holds the
//!   user's real state, and the current state may be ours.
//! - Restoring is idempotent and always shows the taskbar first.
//! - If the journal is unreadable, the safe answer is a visible, pinned
//!   taskbar.

pub mod atomic;
mod guard;
pub mod journal;
pub mod logfile;
pub mod paths;
#[cfg(windows)]
pub mod windows;

pub use guard::{
    GuardError, HideMode, HideReport, LogonRecovery, RestoreReport, TaskbarGuard, TaskbarShell,
};
pub use journal::{Journal, JournalRead, JournalStore};

/// Name of the mutex the running app holds. Restorers check it so they never
/// undo the hide of a live instance.
pub const INSTANCE_MUTEX_NAME: &str = "Local\\KaleoDock.Instance";

/// Name of the event that asks the running app to quit cleanly.
pub const QUIT_EVENT_NAME: &str = "Local\\KaleoDock.Quit";

/// File name of the watchdog executable, next to the app executable.
pub const WATCHDOG_EXE: &str = "kaleo-watchdog.exe";
