//! Says when the wallpaper may have changed, whoever changed it (KD-460).
//!
//! Windows broadcasts a new wallpaper only where the program that set it
//! asks for that. One set through `IDesktopWallpaper` comes without a word:
//! many wallpaper apps do, and so did Kaleo's own (KD-329). But Windows
//! writes each one down under the user's own hive, with how it is laid out,
//! a slideshow's next picture too. The watch is Windows' change notice on
//! that key: nothing is polled, and nothing is written.

use std::time::Instant;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_THREAD_AGNOSTIC,
    RegNotifyChangeKeyValue,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};

use super::privacy::Key;
use crate::looks::Looks;

/// Where Windows keeps the user's wallpaper.
const DESKTOP: &str = r"Control Panel\Desktop";

/// A running watch. Dropping it ends its thread.
pub struct Watch {
    /// The event that tells the thread to end, as a number: a handle is
    /// not sent between threads as a pointer.
    stop: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    /// Starts watching; `look` is called on the watch's own thread, a few
    /// times for one change ([`Looks`]). The key also holds a few settings
    /// that are not the wallpaper's. `None` when Windows gives no event or
    /// no thread.
    #[must_use]
    pub fn start(look: Box<dyn Fn() + Send>) -> Option<Self> {
        // SAFETY: a new unnamed event, manual reset so it stays set once
        // the watch is told to end; closed when the watch is dropped.
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let stop = stop.0 as isize;
        let thread = std::thread::Builder::new()
            .name("wallpaper-watch".into())
            .spawn(move || watch(handle(stop), &look))
            .ok();
        if thread.is_none() {
            close(handle(stop));
            return None;
        }
        Some(Self { stop, thread })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: the event is ours and still open.
        let _ = unsafe { SetEvent(handle(self.stop)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        close(handle(self.stop));
    }
}

fn handle(event: isize) -> HANDLE {
    HANDLE(event as _)
}

fn close(event: HANDLE) {
    // SAFETY: an event this module made, closed once.
    let _ = unsafe { CloseHandle(event) };
}

fn watch(stop: HANDLE, look: &dyn Fn()) {
    let Some(desktop) = Key::open(HKEY_CURRENT_USER, DESKTOP, true) else {
        tracing::info!("wallpaper: Windows has no record to follow, only what it broadcasts");
        return;
    };
    // SAFETY: a new unnamed event, reset by itself each time it is waited
    // on; closed below.
    let Ok(changed) = (unsafe { CreateEventW(None, false, false, None) }) else {
        tracing::warn!("wallpaper: no event for the watch, only what Windows broadcasts");
        return;
    };
    let mut looks = Looks::default();
    while ask(&desktop, changed) {
        // Asked for before the looks, so a change during one is not missed.
        // One notice for each asking, so until it comes only time passes.
        let woke = loop {
            let wait = looks
                .left(Instant::now())
                .map_or(INFINITE, |left| ms(left.as_millis()));
            let woke = wait_for(changed, stop, wait);
            if woke != WAIT_TIMEOUT {
                break woke;
            }
            if looks.quiet(Instant::now()) {
                look();
            }
        };
        if woke != WAIT_OBJECT_0 {
            break;
        }
        if looks.heard(Instant::now()) {
            look();
        }
    }
    close(changed);
}

/// Rounded up, so that a look is due when the wait is over.
fn ms(millis: u128) -> u32 {
    u32::try_from(millis).map_or(INFINITE - 1, |ms| ms.saturating_add(1))
}

/// Asks for one notice on the key's own values.
fn ask(desktop: &Key, changed: HANDLE) -> bool {
    // SAFETY: the key and the event are open, and stay so for as long as
    // the watch waits; the notice isn't tied to this thread's life.
    let asked = unsafe {
        RegNotifyChangeKeyValue(
            desktop.0,
            false,
            REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC,
            Some(changed),
            true,
        )
    };
    if asked != ERROR_SUCCESS {
        tracing::warn!(
            code = asked.0,
            "wallpaper: Windows gives no more notices, only what it broadcasts"
        );
    }
    asked == ERROR_SUCCESS
}

fn wait_for(changed: HANDLE, stop: HANDLE, ms: u32) -> WAIT_EVENT {
    // SAFETY: both are open events of this module.
    unsafe { WaitForMultipleObjects(&[changed, stop], false, ms) }
}
