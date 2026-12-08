//! Startup timing, measured from the moment Windows created the process.

use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

/// Milliseconds since this process was created, or `None` if unknown.
#[must_use]
pub fn process_age_ms() -> Option<u64> {
    let created = taskbar_guard::windows::process::current_creation_time()?;
    // SAFETY: no arguments; returns the current time by value.
    let now = unsafe { GetSystemTimePreciseAsFileTime() };
    let now = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
    // FILETIME counts 100 ns ticks.
    Some(now.saturating_sub(created) / 10_000)
}
