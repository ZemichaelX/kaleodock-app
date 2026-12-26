//! Hears that the order of Explorer's windows changed: Win+D and the like
//! lift the desktop over every window, and put it back (KD-447, KD-461).
//! Another window comes to the front then as a rule, and not always: with
//! the desktop already in front, the order is all that changes.
//!
//! Only Explorer is heard, so the busy "another order" event of every other
//! program costs nothing.

use tracing::debug;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_REORDER, GetDesktopWindow, GetShellWindow, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

use super::apps;

/// A hook on the Explorer that has the desktop. Made, followed and dropped
/// on one thread, which gets the events: that is Windows' rule for hooks.
#[derive(Debug)]
pub(super) struct ShellOrder {
    heard: WINEVENTPROC,
    /// The first event of the range; the last is another order.
    from: u32,
    on: Option<(u32, HWINEVENTHOOK)>,
}

impl ShellOrder {
    /// `heard` gets [`EVENT_OBJECT_REORDER`] ([`is_new_order`] says whether
    /// it is one of top-level windows) and the events before it from `from`.
    pub fn hear(from: u32, heard: WINEVENTPROC) -> Self {
        let mut order = Self {
            heard,
            from,
            on: None,
        };
        order.follow();
        order
    }

    /// Hears the Explorer there is now, if that is another one: it has
    /// started again. To be asked when another window comes to the front.
    pub fn follow(&mut self) {
        // SAFETY: takes no arguments.
        let shell = unsafe { GetShellWindow() };
        // 0 would hear every program.
        let pid = if shell.is_invalid() {
            0
        } else {
            apps::window_pid(shell)
        };
        if pid == 0 || self.on.is_some_and(|(heard, _)| heard == pid) {
            return;
        }
        self.stop();
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let to = EVENT_OBJECT_REORDER;
        // SAFETY: `heard` lives for the program; out-of-context hooks need
        // no DLL and call back on this thread.
        let hook = unsafe { SetWinEventHook(self.from, to, None, self.heard, pid, 0, flags) };
        if hook.is_invalid() {
            debug!("the order of Explorer's windows is not heard");
            return;
        }
        self.on = Some((pid, hook));
    }

    fn stop(&mut self) {
        if let Some((_, hook)) = self.on.take() {
            // SAFETY: it came from SetWinEventHook on this thread and is
            // removed once.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

impl Drop for ShellOrder {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Whether an event says that top-level windows have another order. It is
/// said of the window whose children they are: the root of all.
pub(super) fn is_new_order(event: u32, hwnd: HWND) -> bool {
    // SAFETY: takes no arguments.
    event == EVENT_OBJECT_REORDER && hwnd == unsafe { GetDesktopWindow() }
}
