//! The two system appearance settings the native parts of the dock follow.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::w;

/// Windows' "choose your app mode" is Dark. The web views follow the same
/// setting through `prefers-color-scheme`. Missing value: light.
pub fn apps_use_dark() -> bool {
    let mut value: u32 = 1;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: static wide strings; `value` and `size` are valid for writes of
    // the declared DWORD size.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    read.is_ok() && value == 0
}

/// A high contrast theme is on. The web views drop their shadows then
/// (`forced-colors`), and the native shadow does too.
pub fn high_contrast() -> bool {
    let mut info = HIGHCONTRASTW {
        cbSize: u32::try_from(size_of::<HIGHCONTRASTW>()).unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: `info` is a correctly sized HIGHCONTRASTW for the call.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cbSize,
            Some((&raw mut info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && info.dwFlags.contains(HCF_HIGHCONTRASTON)
}
