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

/// Logs one step of the start-up path with its time since the process was
/// created. Every step uses this one line shape (`startup mark step=..
/// at_ms=..`) so the perf job can lay the steps of each start side by side
/// and name the one a slow start waited for.
pub fn mark(step: &'static str) {
    tracing::info!(step, at_ms = process_age_ms(), "startup mark");
}
