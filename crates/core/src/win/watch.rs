//! Wakes up when a file in a folder is written, created or renamed. The
//! thread sleeps in the kernel until then: no polling.

use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows::core::HSTRING;

/// Writes often come in bursts (an editor saves in steps, our own atomic
/// write renames a temp file). One wake-up per burst is enough.
const SETTLE: Duration = Duration::from_millis(200);

struct ChangeHandle(HANDLE);

impl Drop for ChangeHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from FindFirstChangeNotificationW and is
        // closed only here.
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

/// Calls `on_change` after each burst of changes to files directly in `dir`
/// (not its subfolders). Blocks the calling thread; returns only on error.
pub fn watch(dir: &Path, mut on_change: impl FnMut()) -> windows::core::Result<()> {
    let dir = HSTRING::from(dir.as_os_str());
    // SAFETY: `dir` is a valid wide string for the duration of the call.
    let handle = ChangeHandle(unsafe {
        FindFirstChangeNotificationW(
            &dir,
            false,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
        )
    }?);
    loop {
        // SAFETY: waiting on a live handle we own.
        let woke = unsafe { WaitForSingleObject(handle.0, INFINITE) };
        if woke != WAIT_OBJECT_0 {
            return Err(windows::core::Error::from_thread());
        }
        std::thread::sleep(SETTLE);
        // SAFETY: re-arms the same live handle.
        unsafe { FindNextChangeNotification(handle.0) }?;
        on_change();
    }
}
