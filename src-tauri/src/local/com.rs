//! COM on a borrowed thread, for the parts of Windows' shell that want it.
#![cfg(windows)]

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// COM on this thread for as long as it is held.
pub struct Com(bool);

impl Com {
    pub fn enter() -> Self {
        // SAFETY: a plain call, undone when this is dropped.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: entered above, on this same thread.
            unsafe { CoUninitialize() };
        }
    }
}
