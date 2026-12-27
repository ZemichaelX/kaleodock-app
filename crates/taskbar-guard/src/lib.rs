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
pub mod labels;
pub mod logfile;
pub mod paths;
pub mod peek;
pub mod quiet;
pub mod settle;
pub mod steps;
pub mod wallpaper;
#[cfg(windows)]
pub mod windows;

pub use guard::{
    GuardError, HideMode, HideReport, LogonRecovery, RestoreReport, SHOW_WITHIN, Shown,
    TaskbarGuard, TaskbarShell, Verify,
};
pub use journal::{Journal, JournalRead, JournalStore};
pub use quiet::{Origin, QuietAnswer, QuietCall, QuietGuard, QuietHere, QuietRestore, QuietStore};

/// What the user is told when Kaleo Dock couldn't start, once the taskbar
/// is back: by the app when its dock couldn't be made, by the watchdog
/// when the dock never drew (KD-065).
pub const COULD_NOT_START: &str = "Kaleo Dock couldn\u{2019}t start. Your Windows taskbar is back.";

/// How long a start may take before the watchdog takes it as hung: no dock
/// drawn and no license window by then (KD-065). Counted from when the
/// watchdog begins to watch, which is once this copy holds the instance
/// lock, so a previous copy (the restart after a license key) has ended
/// by then. The Windows taskbar is on screen the whole time, so a slow PC
/// at sign-in loses nothing by the wait: one web view took 9 s on a CI
/// runner (KD-122).
pub const START_LIMIT: std::time::Duration = std::time::Duration::from_mins(1);

/// The same for a start that begins with the taskbar hidden: a dock and
/// its watchdog were both killed, and the journal still says hidden. The
/// user has no taskbar until this start draws its dock or ends, so the
/// limit stays short (KD-065, KD-122).
pub const START_LIMIT_TASKBAR_HIDDEN: std::time::Duration = std::time::Duration::from_secs(20);

/// Name of the mutex the running app owns. Restorers check it so they never
/// undo the hide of a live instance. See [`windows::instance`].
pub const INSTANCE_MUTEX_NAME: &str = "Local\\KaleoDock.Instance";

/// Held by each Do Not Disturb helper call that may change Windows'
/// setting (a switch, a put-back) for the whole call, so such calls run one
/// after another, never interleaved.
pub const QUIET_TURN_MUTEX_NAME: &str = "Local\\KaleoDock.QuietTurn";

/// Owned by a watchdog for the whole of a restore (`--restore`, the watch
/// after a dock ends, the sign-in safety net), so restores run one after
/// another. With it, a busy instance lock is a dock, never a restore: one
/// that finds a restore under way waits for it, then restores and verifies
/// itself, and returns that result.
pub const RESTORE_TURN_MUTEX_NAME: &str = "Local\\KaleoDock.RestoreTurn";

/// Held for each change of the wallpaper and its journal, by the app and by
/// the watchdog's put-back, so the two never interleave: a put-back for a
/// dock that ended can't take down what a new dock has just shown, nor
/// delete the journal the new one goes by.
pub const WALLPAPER_TURN_MUTEX_NAME: &str = "Local\\KaleoDock.WallpaperTurn";

/// Name of the event that asks the running app to quit cleanly.
pub const QUIT_EVENT_NAME: &str = "Local\\KaleoDock.Quit";

/// Name of the event a second launch sets to ask the running app to show
/// that it is there.
pub const SHOW_EVENT_NAME: &str = "Local\\KaleoDock.Show";

/// Name of the event the running app sets to tell a second launch it
/// answered. An app that is exiting stays silent, and the new copy waits for
/// the instance lock instead.
pub const SHOWN_EVENT_NAME: &str = "Local\\KaleoDock.Shown";

/// File name of the watchdog executable, next to the app executable.
pub const WATCHDOG_EXE: &str = "kaleo-watchdog.exe";
