//! Reads the text on the clipboard, for the Next event widget's "Paste
//! calendar link". Nothing is written to it.

use std::time::Duration;

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// Closes the clipboard when the read is over, however it ends.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only made after OpenClipboard succeeded on this thread.
        let _ = unsafe { CloseClipboard() };
    }
}

fn open() -> Option<Open> {
    // Another app can hold the clipboard for a moment while it writes.
    for _ in 0..4 {
        // SAFETY: no owner window; closed by `Open`'s drop.
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Some(Open);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    None
}

/// The clipboard's text, if it holds any. Call it off the UI thread.
pub fn text() -> Option<String> {
    let format = u32::from(CF_UNICODETEXT.0);
    // SAFETY: a plain query of the clipboard's formats.
    unsafe { IsClipboardFormatAvailable(format) }.ok()?;
    let _open = open()?;
    // SAFETY: the clipboard is open on this thread; the handle stays the
    // clipboard's and is valid until it closes.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let memory = HGLOBAL(handle.0);
    // SAFETY: `memory` is the clipboard's text block, valid while open.
    let bytes = unsafe { GlobalSize(memory) };
    // SAFETY: as above; unlocked below before the clipboard closes.
    let data = unsafe { GlobalLock(memory) }.cast::<u16>();
    if data.is_null() {
        return None;
    }
    // SAFETY: GlobalLock gave `bytes` bytes that stay put until
    // GlobalUnlock, and CF_UNICODETEXT is UTF-16.
    let units = unsafe { std::slice::from_raw_parts(data, bytes / 2) };
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    let text = units.get(..end).map(String::from_utf16_lossy);
    // SAFETY: matches the GlobalLock above.
    let _ = unsafe { GlobalUnlock(memory) };
    text
}
