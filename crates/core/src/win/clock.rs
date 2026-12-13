//! How the user's regional format writes the time: its locale and whether
//! the short time is 12-hour. Read at start and when Windows broadcasts a
//! settings change ("intl").

use windows::Win32::Globalization::{GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_SSHORTTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::PCWSTR;

use crate::tray::{ClockFormat, is_12_hour};

/// Room for any locale name (`LOCALE_NAME_MAX_LENGTH`) or short time
/// pattern.
const TEXT_MAX: usize = 85;

pub fn format() -> ClockFormat {
    let mut name = [0u16; TEXT_MAX];
    // SAFETY: the buffer is valid for writes of its length.
    let written = unsafe { GetUserDefaultLocaleName(&mut name) };
    let Some(locale) = text(&name, written) else {
        return ClockFormat::default();
    };
    let mut pattern = [0u16; TEXT_MAX];
    // SAFETY: `name` is NUL-terminated (written by the call above, which
    // counts the NUL); `pattern` is valid for writes of its length.
    let written =
        unsafe { GetLocaleInfoEx(PCWSTR(name.as_ptr()), LOCALE_SSHORTTIME, Some(&mut pattern)) };
    let hour12 = text(&pattern, written).is_some_and(|pattern| is_12_hour(&pattern));
    ClockFormat { locale, hour12 }
}

/// Minutes since midnight now, local time.
pub fn minutes_now() -> u32 {
    // SAFETY: no arguments; returns the time by value.
    let now = unsafe { GetLocalTime() };
    u32::from(now.wHour) * 60 + u32::from(now.wMinute)
}

/// The text a Windows call wrote, `written` counting its NUL.
fn text(buffer: &[u16], written: i32) -> Option<String> {
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    let text = String::from_utf16(buffer.get(..length)?).ok()?;
    (!text.is_empty()).then_some(text)
}
