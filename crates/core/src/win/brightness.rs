//! The built-in screen's brightness, through the display driver's
//! brightness controls on `\\.\LCD` (`IOCTL_VIDEO_*_DISPLAY_BRIGHTNESS`).
//! A PC without a built-in screen (a desktop, the CI machines) has no such
//! device: no slider. External monitors (DDC/CI) are not covered.
//!
//! [`power::PowerWatch::brightness`](super::power::PowerWatch::brightness)
//! wakes the reader when the level changes; nothing polls.

use std::ffi::c_void;

use windows::Win32::Devices::Display::{
    DISPLAY_BRIGHTNESS, DISPLAYPOLICY_AC, DISPLAYPOLICY_DC, IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
    IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS, IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::w;

use crate::control::BrightnessLevels;
use crate::tray::Battery;

/// The built-in screen's brightness device. Dropped: closed.
pub struct Brightness {
    device: HANDLE,
    levels: BrightnessLevels,
}

// SAFETY: a device handle may be used and closed from any thread.
unsafe impl Send for Brightness {}

impl Brightness {
    /// `None` when the PC has no built-in screen, or its driver has no
    /// brightness levels.
    pub fn open() -> Option<Self> {
        // SAFETY: a constant path; the handle is owned by the result and
        // closed in Drop.
        let device = unsafe {
            CreateFileW(
                w!(r"\\.\LCD"),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .inspect_err(|err| tracing::info!(%err, "brightness: no built-in screen, so no slider"))
        .ok()?;
        let mut supported = [0_u8; 256];
        let mut returned = 0_u32;
        // SAFETY: `supported` is a writable buffer of the size passed.
        let queried = unsafe {
            DeviceIoControl(
                device,
                IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS,
                None,
                0,
                Some(supported.as_mut_ptr().cast::<c_void>()),
                256,
                Some(&raw mut returned),
                None,
            )
        };
        let count = usize::try_from(returned).unwrap_or(0).min(supported.len());
        let levels = queried
            .ok()
            .and_then(|()| BrightnessLevels::new(supported[..count].to_vec()));
        let Some(levels) = levels else {
            tracing::info!("brightness: the screen's driver has no levels, so no slider");
            // SAFETY: opened above and not used again.
            let _ = unsafe { CloseHandle(device) };
            return None;
        };
        Some(Self { device, levels })
    }

    /// The level now (0 to 100), for the power source in use.
    pub fn percent(&self) -> Option<u8> {
        let mut now = DISPLAY_BRIGHTNESS::default();
        let size = u32::try_from(size_of::<DISPLAY_BRIGHTNESS>()).ok()?;
        let mut returned = 0_u32;
        // SAFETY: `now` is a writable DISPLAY_BRIGHTNESS of the size passed;
        // `returned` takes the byte count, as a call without OVERLAPPED needs.
        unsafe {
            DeviceIoControl(
                self.device,
                IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
                None,
                0,
                Some((&raw mut now).cast::<c_void>()),
                size,
                Some(&raw mut returned),
                None,
            )
        }
        .ok()?;
        let on_battery = super::power::battery().is_some_and(|battery: Battery| !battery.plugged);
        Some(if on_battery {
            now.ucDCBrightness
        } else {
            now.ucACBrightness
        })
    }

    /// Sets the screen to the supported level nearest `percent`, for both
    /// power sources, as Windows' slider does. False when the driver
    /// refused: the caller opens Windows' display page instead.
    pub fn set(&self, percent: u8) -> bool {
        let level = self.levels.nearest(percent);
        // The two policy bits together: AC and DC.
        let policy = u8::try_from(DISPLAYPOLICY_AC | DISPLAYPOLICY_DC).unwrap_or(3);
        let wanted = DISPLAY_BRIGHTNESS {
            ucDisplayPolicy: policy,
            ucACBrightness: level,
            ucDCBrightness: level,
        };
        let Ok(size) = u32::try_from(size_of::<DISPLAY_BRIGHTNESS>()) else {
            return false;
        };
        let mut returned = 0_u32;
        // SAFETY: `wanted` is a readable DISPLAY_BRIGHTNESS of the size
        // passed; `returned` takes the byte count (none come back).
        let set = unsafe {
            DeviceIoControl(
                self.device,
                IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
                Some((&raw const wanted).cast::<c_void>()),
                size,
                None,
                0,
                Some(&raw mut returned),
                None,
            )
        };
        if let Err(err) = &set {
            tracing::warn!(%err, level, "brightness: not set");
        }
        set.is_ok()
    }
}

impl Drop for Brightness {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, closed once.
        let _ = unsafe { CloseHandle(self.device) };
    }
}
