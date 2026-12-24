//! How the user's regional format writes the time: its locale and whether
//! the short time is 12-hour. Read at start and when Windows broadcasts a
//! settings change ("intl"). Also how it writes numbers, for Start
//! search's calculation, read each time search opens.

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, LOCALE_SDECIMAL, LOCALE_SSHORTTIME, LOCALE_STHOUSAND,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, FileTimeToSystemTime, GetDynamicTimeZoneInformation,
    SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
};
use windows::core::PCWSTR;

use crate::tray::{ClockFormat, is_12_hour, language_tag};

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
    ClockFormat {
        locale: language_tag(&locale),
        hour12,
    }
}

/// The user's decimal mark and thousands mark (Windows' regional format),
/// or the full stop and comma if Windows can't say.
pub fn number_marks() -> crate::calc::Marks {
    let mut marks = crate::calc::Marks::default();
    let mut name = [0u16; TEXT_MAX];
    // SAFETY: the buffer is valid for writes of its length.
    let written = unsafe { GetUserDefaultLocaleName(&mut name) };
    if text(&name, written).is_none() {
        return marks;
    }
    let mut mark = [0u16; TEXT_MAX];
    // SAFETY: `name` is NUL-terminated (written above); `mark` is valid
    // for writes of its length.
    let written =
        unsafe { GetLocaleInfoEx(PCWSTR(name.as_ptr()), LOCALE_SDECIMAL, Some(&mut mark)) };
    if let Some(decimal) = text(&mark, written) {
        marks.decimal = decimal;
    }
    let mut mark = [0u16; TEXT_MAX];
    // SAFETY: as above.
    let written =
        unsafe { GetLocaleInfoEx(PCWSTR(name.as_ptr()), LOCALE_STHOUSAND, Some(&mut mark)) };
    // A locale may group with nothing at all; then thousands stay apart.
    marks.group = text(&mark, written).unwrap_or_default();
    marks
}

/// Minutes since midnight now, local time.
pub fn minutes_now() -> u32 {
    // SAFETY: no arguments; returns the time by value.
    let now = unsafe { GetLocalTime() };
    u32::from(now.wHour) * 60 + u32::from(now.wMinute)
}

/// Local time now in minutes since the start of 1970, for
/// [`crate::hours::began`].
pub fn local_minutes() -> u32 {
    // SAFETY: no arguments; returns the time by value.
    let now = unsafe { GetLocalTime() };
    let days = crate::ical::days_from_civil(now.wYear.into(), now.wMonth.into(), now.wDay.into());
    // Only a clock set before 1970 isn't one.
    u32::try_from(days * 1440).unwrap_or(0) + u32::from(now.wHour) * 60 + u32::from(now.wMinute)
}

/// From 1601 to 1970 in milliseconds.
const EPOCH_MS: i64 = 11_644_473_600_000;

/// What the PC's clock shows at `at`, ms since 1970, in the time zone it is
/// in now ([`crate::wall`]). UTC's time if Windows can't say.
#[must_use]
pub fn shown(at: i64) -> i64 {
    local(at).unwrap_or(at)
}

fn local(at: i64) -> Option<i64> {
    let ticks = u64::try_from(at + EPOCH_MS).ok()?.checked_mul(10_000)?;
    let utc = FILETIME {
        dwLowDateTime: u32::try_from(ticks & u64::from(u32::MAX)).ok()?,
        dwHighDateTime: u32::try_from(ticks >> 32).ok()?,
    };
    let mut then = SYSTEMTIME::default();
    let mut there = SYSTEMTIME::default();
    let mut wall = FILETIME::default();
    // SAFETY: reads and writes the locals only.
    unsafe { FileTimeToSystemTime(&raw const utc, &raw mut then) }.ok()?;
    // SAFETY: as above; no zone is the one the PC is in.
    unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &raw const then, &raw mut there) }.ok()?;
    // SAFETY: as above.
    unsafe { SystemTimeToFileTime(&raw const there, &raw mut wall) }.ok()?;
    let ticks = (u64::from(wall.dwHighDateTime) << 32) | u64::from(wall.dwLowDateTime);
    Some(i64::try_from(ticks / 10_000).ok()? - EPOCH_MS)
}

/// The time zone the PC is in, and whether it is told not to change the
/// clocks. Only to see that it is another one.
#[must_use]
pub fn zone() -> (Vec<u16>, bool) {
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: writes the struct only.
    let _ = unsafe { GetDynamicTimeZoneInformation(&raw mut zone) };
    (
        zone.TimeZoneKeyName.to_vec(),
        zone.DynamicDaylightTimeDisabled,
    )
}

/// The text a Windows call wrote, `written` counting its NUL.
fn text(buffer: &[u16], written: i32) -> Option<String> {
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    let text = String::from_utf16(buffer.get(..length)?).ok()?;
    (!text.is_empty()).then_some(text)
}
