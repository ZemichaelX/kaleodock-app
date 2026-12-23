//! Puts a text on the clipboard, or empties it.
//!
//! Emptying the clipboard sends word to the app that copied last, and Windows
//! waits for its answer with the clipboard open: every other app's copy and
//! paste fails until then, and that app's own does if it is just asking for
//! the clipboard. So an app that is too busy to answer is waited for first,
//! with the clipboard closed.

use std::time::{Duration, Instant};

use tracing::info;
use windows::Win32::Foundation::{
    ERROR_SUCCESS, ERROR_TIMEOUT, GetLastError, HANDLE, HWND, LPARAM, SetLastError, WPARAM,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SendMessageTimeoutW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_NULL,
};
use windows::core::{Error, Result, w};
use zeroize::Zeroizing;

/// `CF_UNICODETEXT`.
pub const TEXT: u32 = 13;
/// How long the app that copied last may take to answer, in ms.
const ANSWER: u32 = 100;
/// The longest an app that doesn't answer, or that has the clipboard open,
/// is waited for. After it the first is asked all the same, as any app's copy
/// does; for the second the copy fails.
const PATIENCE: Duration = Duration::from_millis(1_800);
const AGAIN: Duration = Duration::from_millis(20);

/// A window only for this copy, so that Windows can tell others who has the
/// clipboard open.
struct Window(HWND);

impl Window {
    fn new() -> Result<Self> {
        // SAFETY: a system class and static strings; a window only for messages.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Kaleo Dock copy"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }?;
        Ok(Self(window))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: made in `new`, on this thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// The clipboard, open for this thread.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only made once this thread had it open.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Puts `text` in place of what is there. Waits, so call it off the main
/// thread. The error never has the text.
pub fn put(text: &str) -> Result<()> {
    open_for(|| write(text))
}

/// Leaves nothing on it. Waits, as [`put`] does.
pub fn clear() -> Result<()> {
    // SAFETY: the clipboard is open on this thread.
    open_for(|| unsafe { EmptyClipboard() })
}

fn open_for(work: impl FnOnce() -> Result<()>) -> Result<()> {
    let window = Window::new()?;
    let asked = Instant::now();
    while busy_owner() && asked.elapsed() < PATIENCE {
        std::thread::sleep(AGAIN);
    }
    let open = loop {
        // SAFETY: this thread's own window; closed by `Open`.
        match unsafe { OpenClipboard(Some(window.0)) } {
            Ok(()) => break Open,
            Err(err) if asked.elapsed() >= PATIENCE => return Err(err),
            Err(_) => std::thread::sleep(AGAIN),
        }
    };
    let opened = Instant::now();
    let done = work();
    drop(open);
    let waited = opened.duration_since(asked).as_millis();
    info!(
        waited,
        held = opened.elapsed().as_millis(),
        "clipboard: written"
    );
    done
}

fn write(text: &str) -> Result<()> {
    // With all its room from the start, so no half of it stays in memory that
    // was given back; and it is overwritten when it goes (clips/mod.rs).
    let mut units = Zeroizing::new(Vec::with_capacity(text.encode_utf16().count() + 1));
    units.extend(text.encode_utf16().chain([0]));
    // SAFETY: the clipboard is open on this thread.
    unsafe { EmptyClipboard() }?;
    // SAFETY: plain values. The clipboard takes the memory over below; if it
    // doesn't, a text's worth of memory is lost and nothing else.
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) }?;
    // SAFETY: just allocated.
    let start = unsafe { GlobalLock(memory) }.cast::<u16>();
    if start.is_null() {
        return Err(Error::from_thread());
    }
    // SAFETY: `units.len()` units of room, locked, and nobody else has it.
    unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len()) };
    // SAFETY: locked above. An error only says that nobody holds it now.
    let _ = unsafe { GlobalUnlock(memory) };
    // SAFETY: open, emptied by this thread, and movable memory with a zero
    // at its end, as this format wants.
    unsafe { SetClipboardData(TEXT, Some(HANDLE(memory.0))) }?;
    Ok(())
}

/// Whether the app that copied doesn't answer, so it couldn't hand over what
/// it promised either. No owner, one that is gone, or one Windows doesn't let
/// us ask is not busy.
pub fn busy_owner() -> bool {
    // SAFETY: takes no arguments.
    let Ok(owner) = (unsafe { GetClipboardOwner() }) else {
        return false;
    };
    // SAFETY: a plain value. Cleared first: a hung window may leave it alone.
    unsafe { SetLastError(ERROR_SUCCESS) };
    // SAFETY: plain values: WM_NULL does nothing and carries nothing.
    let answer = unsafe {
        SendMessageTimeoutW(
            owner,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            ANSWER,
            None,
        )
    };
    // SAFETY: takes no arguments.
    let why = unsafe { GetLastError() };
    answer.0 == 0 && (why == ERROR_TIMEOUT || why == ERROR_SUCCESS)
}
