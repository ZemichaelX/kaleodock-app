//! The battery and battery saver: read on demand, and a wake-up when
//! Windows says a power setting changed (the charge moved a percent, the
//! charger went in or out, battery saver or the screen's brightness
//! changed). No polling: Windows calls back on its own thread and the
//! caller re-reads. Also the battery's wear, from its driver, for the
//! Battery widget.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CR_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{
    BATTERY_INFORMATION, BATTERY_QUERY_INFORMATION, BatteryInformation,
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, GUID_DEVICE_BATTERY, GetSystemPowerStatus, HPOWERNOTIFY,
    IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_TAG, POWERBROADCAST_SETTING,
    PowerSettingRegisterNotification, PowerSettingUnregisterNotification, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING, GUID_POWER_SAVING_STATUS,
    GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;
use windows::core::{GUID, PCWSTR};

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

/// Windows 11 24H2's energy saver: off, standard or high savings
/// (`ENERGY_SAVER_STATUS`). The SDK's winnt.h has it in place of
/// `GUID_POWER_SAVING_STATUS`, which stays for older apps; the crate has
/// no name for it yet.
const GUID_ENERGY_SAVER_STATUS: GUID = GUID::from_u128(0x550e_8400_e29b_41d4_a716_4466_5544_0000);

/// The last level Windows said. No call reads it: it only comes with the
/// notification, the first one straight after registering.
static SAVER_LEVEL: AtomicU32 = AtomicU32::new(UNHEARD);
const UNHEARD: u32 = u32::MAX;

/// Windows said its energy saver's level. The test build says it too, on a
/// PC without a battery.
pub fn saver_heard(level: u32) {
    SAVER_LEVEL.store(level, Ordering::SeqCst);
}

/// Battery saver (energy saver on Windows 11 24H2) is on now, at any level.
/// The level is known while a [`PowerWatch::battery_saver`] is there, which
/// the surfaces have for as long as the app runs.
pub fn battery_saver() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid SYSTEM_POWER_STATUS for the call to fill.
    let flag =
        unsafe { GetSystemPowerStatus(&raw mut status) }.map_or(0, |()| status.SystemStatusFlag);
    let level = Some(SAVER_LEVEL.load(Ordering::SeqCst)).filter(|level| *level != UNHEARD);
    crate::tray::saver_on(flag, level)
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

    /// Battery saver or energy saver: the surfaces, and the Control Center's
    /// tile.
    pub fn battery_saver(wake: Wake) -> Self {
        Self::watch(
            &[GUID_ENERGY_SAVER_STATUS, GUID_POWER_SAVING_STATUS],
            wake,
            "battery saver",
        )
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
    setting: *const c_void,
) -> u32 {
    // SAFETY: for a power setting Windows passes a POWERBROADCAST_SETTING,
    // alive for the call.
    let said = unsafe { setting.cast::<POWERBROADCAST_SETTING>().as_ref() };
    let level = said
        .filter(|said| said.PowerSetting == GUID_ENERGY_SAVER_STATUS && said.DataLength >= 4)
        // SAFETY: `DataLength` bytes follow from `Data` on, at any alignment.
        .map(|said| unsafe { (&raw const said.Data).cast::<u32>().read_unaligned() });
    if let Some(level) = level {
        saver_heard(level);
    }
    // SAFETY: `context` is the boxed Wake set in `PowerWatch::new`, alive
    // until the registration is gone.
    let wake = unsafe { &*context.cast::<Wake>() };
    wake();
    0
}

/// The battery's wear: what it holds full against what it held new, and
/// its charge cycles when the driver counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wear {
    /// 0 to 100.
    pub health: u8,
    pub cycles: Option<u32>,
}

/// The first battery's wear, from its driver (the battery class's
/// information query, which needs no admin rights). `None` on a PC
/// without a battery, or when the driver reports no capacities.
#[must_use]
pub fn wear() -> Option<Wear> {
    let path = battery_paths().into_iter().next()?;
    let device = Device::open(&path)?;
    let mut tag = 0u32;
    let wait = 0u32;
    // SAFETY: in, the wait (u32); out, the tag (u32); both outlive the call.
    unsafe {
        DeviceIoControl(
            device.0,
            IOCTL_BATTERY_QUERY_TAG,
            Some((&raw const wait).cast()),
            4,
            Some((&raw mut tag).cast()),
            4,
            None,
            None,
        )
    }
    .ok()?;
    if tag == 0 {
        return None;
    }
    let query = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: BatteryInformation,
        AtRate: 0,
    };
    let mut info = BATTERY_INFORMATION::default();
    let size = |bytes: usize| u32::try_from(bytes).unwrap_or(0);
    // SAFETY: in, the query; out, a BATTERY_INFORMATION; both sized and
    // alive for the call.
    unsafe {
        DeviceIoControl(
            device.0,
            IOCTL_BATTERY_QUERY_INFORMATION,
            Some((&raw const query).cast()),
            size(std::mem::size_of::<BATTERY_QUERY_INFORMATION>()),
            Some((&raw mut info).cast()),
            size(std::mem::size_of::<BATTERY_INFORMATION>()),
            None,
            None,
        )
    }
    .ok()?;
    let health = crate::battery::health(info.DesignedCapacity, info.FullChargedCapacity)?;
    Some(Wear {
        health,
        cycles: (info.CycleCount > 0).then_some(info.CycleCount),
    })
}

/// The present batteries' device paths.
fn battery_paths() -> Vec<Vec<u16>> {
    let class = GUID_DEVICE_BATTERY;
    let mut length = 0u32;
    // SAFETY: `length` and `class` are valid for the call.
    let sized = unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &raw mut length,
            &raw const class,
            PCWSTR::null(),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if sized != CR_SUCCESS || length <= 1 {
        return Vec::new();
    }
    let mut list = vec![0u16; length as usize];
    // SAFETY: `list` holds the `length` characters asked for.
    let listed = unsafe {
        CM_Get_Device_Interface_ListW(
            &raw const class,
            PCWSTR::null(),
            &mut list,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    if listed != CR_SUCCESS {
        return Vec::new();
    }
    // NUL-separated, ending with an empty one.
    list.split(|unit| *unit == 0)
        .filter(|path| !path.is_empty())
        .map(|path| path.iter().copied().chain(std::iter::once(0)).collect())
        .collect()
}

/// An open battery device. Closed when dropped.
struct Device(HANDLE);

impl Device {
    /// `path` ends with a NUL.
    fn open(path: &[u16]) -> Option<Self> {
        // SAFETY: `path` is a NUL-terminated device path that outlives the
        // call; the handle is closed by `Device`.
        unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .ok()
        .map(Self)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateFileW and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
