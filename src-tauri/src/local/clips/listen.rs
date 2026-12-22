//! Hears from Windows that something was copied, and reads it if it is text
//! and may be kept. Windows sends word (`AddClipboardFormatListener`), so
//! nothing is polled: between two copies the thread sleeps. There is no
//! thread without a widget.

use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use tauri::AppHandle;
use tracing::{info, warn};
use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetMessageW, HWND_MESSAGE, MSG, PostThreadMessageW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_QUIT,
};
use windows::core::{PCWSTR, w};

use super::{Copied, LONGEST, heard};
use crate::local::ring;

/// `CF_UNICODETEXT`.
const TEXT: u32 = 13;
/// Another app may hold the clipboard for a moment.
const TRIES: u32 = 10;
const AGAIN: Duration = Duration::from_millis(20);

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
    // SAFETY: a local to fill. 0 is WM_QUIT and -1 an error: both end it.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        if message.message == WM_CLIPBOARDUPDATE
            && let Some(text) = read(window, formats)
            && heard(text, ring::now())
        {
            crate::ipc::clips_changed(app);
        }
    }
}

/// The formats an app adds to say what a clipboard history may do.
struct Formats {
    /// Theirs: not for histories. The second is the older name for it.
    keep_out: [u32; 2],
    /// A number: 0 is no.
    may: u32,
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
    let _open = Open::enter(window)?;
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
    fn the_answer_to_a_history_is_a_number() {
        assert_eq!(number(&[0, 0, 0, 0]), Some(0));
        assert_eq!(number(&[1, 0, 0, 0, 9]), Some(1));
        assert_eq!(number(&[1, 0]), None);
    }
}
