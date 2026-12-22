//! The system appearance settings the native parts of the dock follow.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{HSTRING, w};

/// Windows' "choose your app mode" is Dark. The web views follow the same
/// setting through `prefers-color-scheme`. Missing value: light.
pub fn apps_use_dark() -> bool {
    personalize("AppsUseLightTheme") == Some(0)
}

/// Windows' "Transparency effects" are on. Missing value: on.
pub fn transparency_on() -> bool {
    personalize("EnableTransparency") != Some(0)
}

/// A DWORD from the user's Personalize settings, if it is there.
fn personalize(name: &str) -> Option<u32> {
    let name = HSTRING::from(name);
    let mut value: u32 = 0;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: NUL-terminated wide strings that outlive the call; `value` and
    // `size` are valid for writes of the declared DWORD size.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            &name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    read.is_ok().then_some(value)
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

/// Windows' "Animation effects" are on (`SPI_GETCLIENTAREAANIMATION`), as
/// the web views read `prefers-reduced-motion`. Unreadable: on.
pub fn animations_on() -> bool {
    let mut on = windows::core::BOOL(1);
    // SAFETY: `on` is a BOOL, the type this setting is read into, and
    // outlives the call.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_err() || on.as_bool()
}
