//! A Windows power request (`PowerCreateRequest`): keeps the PC, and the
//! screen if asked, from sleeping while it is held. Windows drops it when
//! the handle closes, and closes the handle when the process ends, however
//! it ends, so a request never outlives the dock.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Power::{
    POWER_REQUEST_TYPE, PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired,
    PowerRequestSystemRequired, PowerSetRequest,
};
use windows::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
use windows::Win32::System::Threading::{
    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
};
use windows::core::PWSTR;

use crate::keep_awake::Hold;

/// What `powercfg /requests` shows for us.
const REASON: &str = "Kaleo Dock: Keep awake is on";

pub struct PowerRequest {
    handle: HANDLE,
    held: Hold,
}

// SAFETY: a power request handle is a kernel handle, usable from any thread.
unsafe impl Send for PowerRequest {}

impl PowerRequest {
    /// A request that holds nothing yet.
    pub fn new() -> windows::core::Result<Self> {
        let mut reason: Vec<u16> = REASON.encode_utf16().chain(Some(0)).collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: PWSTR(reason.as_mut_ptr()),
            },
        };
        // SAFETY: `context` and the string it points to live across the
        // call; Windows copies the reason.
        let handle = unsafe { PowerCreateRequest(&raw const context) }?;
        Ok(Self {
            handle,
            held: Hold::default(),
        })
    }

    /// Holds what `hold` asks for and lets go of the rest.
    pub fn set(&mut self, hold: Hold) -> windows::core::Result<()> {
        self.one(PowerRequestSystemRequired, self.held.system, hold.system)?;
        self.held.system = hold.system;
        self.one(PowerRequestDisplayRequired, self.held.display, hold.display)?;
        self.held.display = hold.display;
        Ok(())
    }

    fn one(&self, kind: POWER_REQUEST_TYPE, was: bool, now: bool) -> windows::core::Result<()> {
        if was == now {
            return Ok(());
        }
        if now {
            // SAFETY: `handle` is our open power request.
            unsafe { PowerSetRequest(self.handle, kind) }
        } else {
            // SAFETY: `handle` is our open power request.
            unsafe { PowerClearRequest(self.handle, kind) }
        }
    }
}

impl Drop for PowerRequest {
    fn drop(&mut self) {
        let _ = self.set(Hold::default());
        // SAFETY: `handle` came from PowerCreateRequest and closes once.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}
