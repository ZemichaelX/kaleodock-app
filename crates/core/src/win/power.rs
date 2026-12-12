//! The battery: read on demand, and a wake-up when Windows says it changed
//! (the charge moved a percent, the charger went in or out). No polling:
//! Windows calls back on its own thread and the caller re-reads.

use std::ffi::c_void;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, GetSystemPowerStatus, HPOWERNOTIFY,
    PowerSettingRegisterNotification, PowerSettingUnregisterNotification, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;

use crate::tray::{Battery, Wake};

/// The battery now. `None` on a PC without one.
pub fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid SYSTEM_POWER_STATUS for the call to fill.
    unsafe { GetSystemPowerStatus(&raw mut status) }.ok()?;
    Battery::from_status(
        status.ACLineStatus,
        status.BatteryFlag,
        status.BatteryLifePercent,
    )
}

/// Calls `wake` whenever the charge or the power source changes, until
/// dropped. Windows also calls once straight after registering.
pub struct PowerWatch {
    handles: Vec<HPOWERNOTIFY>,
    /// Read by Windows' callback until the handles are unregistered.
    _params: Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>,
    _wake: Box<Wake>,
}

// SAFETY: the handles are plain values Windows hands back for
// unregistering; the boxed wake is Send + Sync.
unsafe impl Send for PowerWatch {}

impl PowerWatch {
    pub fn new(wake: Wake) -> Self {
        let wake = Box::new(wake);
        let params = Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(changed),
            Context: std::ptr::from_ref::<Wake>(&wake).cast_mut().cast(),
        });
        let mut handles = Vec::new();
        for guid in [GUID_BATTERY_PERCENTAGE_REMAINING, GUID_ACDC_POWER_SOURCE] {
            let mut handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: `params` and the wake it points to live in boxes that
            // outlive the registration (dropped after unregistering).
            let result = unsafe {
                PowerSettingRegisterNotification(
                    &raw const guid,
                    DEVICE_NOTIFY_CALLBACK,
                    HANDLE(std::ptr::from_ref(&*params).cast_mut().cast()),
                    &raw mut handle,
                )
            };
            if result == ERROR_SUCCESS {
                handles.push(HPOWERNOTIFY(handle as isize));
            } else {
                tracing::warn!(?result, ?guid, "battery: no change notifications");
            }
        }
        Self {
            handles,
            _params: params,
            _wake: wake,
        }
    }
}

impl Drop for PowerWatch {
    fn drop(&mut self) {
        for handle in self.handles.drain(..) {
            // SAFETY: each handle came from PowerSettingRegisterNotification
            // and is unregistered once; after this Windows calls no more.
            let _ = unsafe { PowerSettingUnregisterNotification(handle) };
        }
    }
}

unsafe extern "system" fn changed(
    context: *const c_void,
    _kind: u32,
    _setting: *const c_void,
) -> u32 {
    // SAFETY: `context` is the boxed Wake set in `PowerWatch::new`, alive
    // until the registration is gone.
    let wake = unsafe { &*context.cast::<Wake>() };
    wake();
    0
}
