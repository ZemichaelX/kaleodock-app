//! Hears from Windows that something was copied, and reads it if it is text
//! and may be kept. Windows sends word (`AddClipboardFormatListener`), so
//! nothing is polled: between two copies the thread sleeps. There is no
//! thread without a widget.
//!
//! An app may put a promise on the clipboard first and the text a moment
//! later (`OleSetClipboard`, then `OleFlushClipboard`: Office and every .NET
//! app). Asked for the text in between, Windows waits for that app with the
//! clipboard open here, while the app waits for the clipboard: its copy
//! fails. So the clipboard is read once it has been still for `SETTLED`, and
//! not while the app that owns it is too busy to answer and may still owe the
//! text. All the waiting is on this thread, never on the dock's.

use std::sync::{Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tracing::{info, warn};
use windows::Win32::Foundation::{
    ERROR_SUCCESS, ERROR_TIMEOUT, GetLastError, HGLOBAL, HWND, LPARAM, SetLastError, WPARAM,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardOwner,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetMessageW, HWND_MESSAGE, KillTimer, MSG, PostThreadMessageW,
    SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLIPBOARDUPDATE, WM_NULL, WM_QUIT, WM_TIMER,
};
use windows::core::{PCWSTR, w};

use super::{Copied, LONGEST, heard, turn};
use crate::local::ring;

/// `CF_UNICODETEXT`.
const TEXT: u32 = 13;
/// Another app may hold the clipboard for a moment.
const TRIES: u32 = 10;
const AGAIN: Duration = Duration::from_millis(20);
/// How long after the last change the clipboard is read, in ms. A change in
/// that time starts it anew.
const SETTLED: u32 = 150;
/// How long the app that copied may take to answer, in ms. It is asked again
/// `SETTLED` apart, until the copy is as old as `PATIENCE`; then that copy is
/// left out. If the app hands it over later still, Windows tells of that too.
const ANSWER: u32 = 100;
const PATIENCE: Duration = Duration::from_millis(1_800);
/// The one timer of the listening window.
const TIMER: usize = 1;

/// The listening thread.
static THREAD: Mutex<Option<u32>> = Mutex::new(None);

/// Starts with an app to tell, and ends without one.
pub fn set(app: Option<AppHandle>) {
    let mut thread = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = thread.take() {
        // SAFETY: plain values; the thread ends its loop at this message.
        if let Err(err) = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) } {
            warn!(%err, "clipboard history: the listener was gone already");
        }
    }
    let Some(app) = app else {
        return;
    };
    let (ready, started) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || run(&app, &ready));
    if let Err(err) = spawned {
        warn!(%err, "clipboard history: no thread");
        return;
    }
    // It only makes a window first; without one it says nothing and is gone.
    *thread = started.recv().ok();
}

fn run(app: &AppHandle, ready: &mpsc::Sender<u32>) {
    let formats = Formats::register();
    // SAFETY: a system class and static strings; a window only for messages.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Kaleo Dock clipboard"),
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
    };
    let window = match window {
        Ok(window) => window,
        Err(err) => {
            warn!(%err, "clipboard history: no window");
            return;
        }
    };
    // SAFETY: the window made above, on its own thread.
    match unsafe { AddClipboardFormatListener(window) } {
        Ok(()) => {
            info!("clipboard history: listening");
            // SAFETY: takes no arguments.
            let _ = ready.send(unsafe { GetCurrentThreadId() });
            listen(app, window, &formats);
            // SAFETY: added above.
            let _ = unsafe { RemoveClipboardFormatListener(window) };
        }
        Err(err) => warn!(%err, "clipboard history: Windows doesn't tell"),
    }
    // SAFETY: made above, on this thread.
    let _ = unsafe { DestroyWindow(window) };
}

fn listen(app: &AppHandle, window: HWND, formats: &Formats) {
    let mut message = MSG::default();
    let mut since = Instant::now();
    let mut copied_at = turn();
    // SAFETY: a local to fill. 0 is WM_QUIT and -1 an error: both end it.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            WM_CLIPBOARDUPDATE => {
                since = Instant::now();
                copied_at = turn();
                // SAFETY: this thread's own window; a running one starts anew.
                if unsafe { SetTimer(Some(window), TIMER, SETTLED, None) } == 0 {
                    warn!("clipboard history: no timer, so this copy is not read");
                }
            }
            WM_TIMER => {
                let owed = busy_owner() && !handed_over(window, formats);
                if owed && since.elapsed() < PATIENCE {
                    // The timer goes on, and asks again.
                    continue;
                }
                // SAFETY: set above, on this thread.
                let _ = unsafe { KillTimer(Some(window), TIMER) };
                let ms = since.elapsed().as_millis();
                if owed {
                    info!(ms, "clipboard history: not read, its app doesn't answer");
                    continue;
                }
                if let Some(text) = read(window, formats)
                    && heard(text, copied_at, ring::now())
                {
                    crate::ipc::clips_changed(app);
                }
            }
            _ => {}
        }
    }
}

/// Whether the app that copied doesn't answer, so it couldn't hand over what
/// it promised either. No owner, one that is gone, or one Windows doesn't let
/// us ask is not busy.
fn busy_owner() -> bool {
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

/// Whether nothing is owed any more. OLE says whose promise it is in a format
/// of its own, a window, and puts a zero there once it is all handed over
/// (a script that never answers may have done that long ago). Any other
/// promise can't be told from a text that is there: that is a no.
fn handed_over(window: HWND, formats: &Formats) -> bool {
    // SAFETY: this thread's own window.
    if unsafe { OpenClipboard(Some(window)) }.is_err() {
        return false;
    }
    let _open = Open;
    there(formats.promised) && with(formats.promised, no_window).unwrap_or(false)
}

fn no_window(bytes: &[u8]) -> bool {
    bytes
        .get(..size_of::<usize>())
        .is_some_and(|window| window.iter().all(|byte| *byte == 0))
}

/// The formats an app adds to say what a clipboard history may do.
struct Formats {
    /// Theirs: not for histories. The second is the older name for it.
    keep_out: [u32; 2],
    /// A number: 0 is no.
    may: u32,
    /// OLE's: the window that still owes what is on the clipboard, or zero.
    promised: u32,
}

impl Formats {
    fn register() -> Self {
        let format = |name: PCWSTR| {
            // SAFETY: a static string.
            unsafe { RegisterClipboardFormatW(name) }
        };
        Self {
            keep_out: [
                format(w!("ExcludeClipboardContentFromMonitorProcessing")),
                format(w!("Clipboard Viewer Ignore")),
            ],
            may: format(w!("CanIncludeInClipboardHistory")),
            promised: format(w!("DataObject")),
        }
    }
}

/// The clipboard, held open so nobody changes it between two questions.
struct Open;

impl Open {
    fn enter(window: HWND) -> Option<Self> {
        for turn in 0..TRIES {
            if turn > 0 {
                std::thread::sleep(AGAIN);
            }
            // SAFETY: this thread's own window.
            if unsafe { OpenClipboard(Some(window)) }.is_ok() {
                return Some(Self);
            }
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by `enter` on this thread.
        let _ = unsafe { CloseClipboard() };
    }
}

fn there(format: u32) -> bool {
    // SAFETY: a plain value.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// The text on the clipboard, if it is text and may be kept.
fn read(window: HWND, formats: &Formats) -> Option<Copied> {
    let Some(_open) = Open::enter(window) else {
        info!(
            tries = TRIES,
            "clipboard history: not read, another app has it open"
        );
        return None;
    };
    if formats.keep_out.into_iter().any(there) {
        return None;
    }
    // Unreadable is taken for a no.
    if there(formats.may) && with(formats.may, number).flatten().unwrap_or(0) == 0 {
        return None;
    }
    if !there(TEXT) {
        return None;
    }
    with(TEXT, text).flatten()
}

/// Looks at the bytes behind a format, while the clipboard is open.
fn with<T>(format: u32, look: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: the clipboard is open; it keeps the handle.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let memory = HGLOBAL(handle.0);
    // SAFETY: a handle the clipboard just gave.
    let size = unsafe { GlobalSize(memory) };
    // SAFETY: the same handle; unlocked below.
    let start = unsafe { GlobalLock(memory) };
    if start.is_null() {
        return None;
    }
    // SAFETY: locked, `size` bytes long, and nobody writes to it while the
    // clipboard is open.
    let looked = look(unsafe { std::slice::from_raw_parts(start.cast::<u8>(), size) });
    // SAFETY: locked above. An error only says that nobody holds it now.
    let _ = unsafe { GlobalUnlock(memory) };
    Some(looked)
}

fn number(bytes: &[u8]) -> Option<u32> {
    bytes.first_chunk().map(|four| u32::from_le_bytes(*four))
}

/// Up to the first zero; none if it is longer than any that is kept.
fn text(bytes: &[u8]) -> Option<Copied> {
    let (units, _) = bytes.as_chunks::<2>();
    let units = units
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .take_while(|unit| *unit != 0);
    let chars = char::decode_utf16(units.take(LONGEST + 1))
        .map(|one| one.unwrap_or(char::REPLACEMENT_CHARACTER));
    let length: usize = chars.clone().map(char::len_utf8).sum();
    if length > LONGEST {
        return None;
    }
    // With all its room from the start, it never moves and leaves a half of
    // itself in memory that was given back.
    let mut text = String::with_capacity(length);
    text.extend(chars);
    Some(Copied::new(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(words: &str) -> Vec<u8> {
        words.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn a_text_ends_at_its_zero() {
        let read = |bytes: &[u8]| text(bytes).map(|copied| copied.0.to_string());
        assert_eq!(read(&wide("héllo 🎈\0rest")).as_deref(), Some("héllo 🎈"));
        assert_eq!(read(&wide("no zero")).as_deref(), Some("no zero"));
        assert_eq!(read(&[]).as_deref(), Some(""));
        assert_eq!(read(&wide(&"a".repeat(LONGEST + 1))), None);
    }

    #[test]
    fn a_zero_says_that_all_is_handed_over() {
        assert!(no_window(&[0; 8]) && no_window(&[0; 16]));
        assert!(!no_window(&[0, 0, 0x4a, 0, 0, 0, 0, 0]));
        // Too short to say anything.
        assert!(!no_window(&[]) && !no_window(&[0; 4]));
    }

    #[test]
    fn the_answer_to_a_history_is_a_number() {
        assert_eq!(number(&[0, 0, 0, 0]), Some(0));
        assert_eq!(number(&[1, 0, 0, 0, 9]), Some(1));
        assert_eq!(number(&[1, 0]), None);
    }
}
