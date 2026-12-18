//! The battery and battery saver: read on demand, and a wake-up when
//! Windows says a power setting changed (the charge moved a percent, the
//! charger went in or out, battery saver or the screen's brightness
//! changed). No polling: Windows calls back on its own thread and the
//! caller re-reads.

use std::ffi::c_void;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, GetSystemPowerStatus, HPOWERNOTIFY,
    PowerSettingRegisterNotification, PowerSettingUnregisterNotification, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS,
    GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;
use windows::core::GUID;

use crate::notes::PowerMode;
use crate::tray::{Battery, Wake};

windows::core::link!("powrprof.dll" "system" fn PowerGetEffectiveOverlayScheme(effectiveoverlaypolicyguid: *mut GUID) -> u32);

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

/// Minutes left on battery, when Windows has an estimate (not while
/// plugged in, nor straight after unplugging).
pub fn minutes_left() -> Option<u32> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid SYSTEM_POWER_STATUS for the call to fill.
    unsafe { GetSystemPowerStatus(&raw mut status) }.ok()?;
    // u32::MAX: unknown.
    (status.BatteryLifeTime != u32::MAX).then_some(status.BatteryLifeTime / 60)
}

/// Minutes until the battery is full at the rate it charges now, from
/// Windows' battery report (`Windows.Devices.Power`).
pub fn minutes_to_full() -> Option<u32> {
    let report = windows::Devices::Power::Battery::AggregateBattery()
        .ok()?
        .GetReport()
        .ok()?;
    let rate = report.ChargeRateInMilliwatts().ok()?.Value().ok()?;
    let full = report
        .FullChargeCapacityInMilliwattHours()
        .ok()?
        .Value()
        .ok()?;
    let now = report
        .RemainingCapacityInMilliwattHours()
        .ok()?
        .Value()
        .ok()?;
    let missing = u32::try_from(full.checked_sub(now)?).ok()?;
    let rate = u32::try_from(rate).ok().filter(|rate| *rate > 0)?;
    Some(missing.saturating_mul(60) / rate)
}

/// Windows' power mode (Settings, Power) now.
pub fn mode() -> Option<PowerMode> {
    let mut overlay = GUID::zeroed();
    // SAFETY: `overlay` is a valid GUID for the call to fill.
    let result = unsafe { PowerGetEffectiveOverlayScheme(&raw mut overlay) };
    if result != ERROR_SUCCESS.0 {
        return None;
    }
    PowerMode::from_overlay(overlay.to_u128())
}

/// Battery saver (energy saver on Windows 11 24H2) is on now.
pub fn battery_saver() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid SYSTEM_POWER_STATUS for the call to fill.
    if unsafe { GetSystemPowerStatus(&raw mut status) }.is_err() {
        return false;
    }
    status.SystemStatusFlag == 1
}

/// Calls `wake` whenever one of its power settings changes, until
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
    /// The charge or the power source: the battery tile.
    pub fn new(wake: Wake) -> Self {
        Self::watch(
            &[GUID_BATTERY_PERCENTAGE_REMAINING, GUID_ACDC_POWER_SOURCE],
            wake,
            "battery",
        )
    }

    /// Battery saver: the Control Center's tile.
    pub fn battery_saver(wake: Wake) -> Self {
        Self::watch(&[GUID_POWER_SAVING_STATUS], wake, "battery saver")
    }

    /// The built-in screen's brightness, however it changed (keys,
    /// Windows' slider, adaptive brightness): the Control Center's slider.
    pub fn brightness(wake: Wake) -> Self {
        Self::watch(&[GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS], wake, "brightness")
    }

    fn watch(guids: &[GUID], wake: Wake, what: &'static str) -> Self {
        let wake = Box::new(wake);
        let params = Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(changed),
            Context: std::ptr::from_ref::<Wake>(&wake).cast_mut().cast(),
        });
        let mut handles = Vec::new();
        for guid in guids {
            let mut handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: `params` and the wake it points to live in boxes that
            // outlive the registration (dropped after unregistering).
            let result = unsafe {
                PowerSettingRegisterNotification(
                    std::ptr::from_ref(guid),
                    DEVICE_NOTIFY_CALLBACK,
                    HANDLE(std::ptr::from_ref(&*params).cast_mut().cast()),
                    &raw mut handle,
                )
            };
            if result == ERROR_SUCCESS {
                handles.push(HPOWERNOTIFY(handle as isize));
            } else {
                tracing::warn!(?result, ?guid, what, "power: no change notifications");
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
