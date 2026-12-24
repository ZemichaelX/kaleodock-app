//! Startup timing, measured from the moment Windows created the process.

use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

/// When the last step was marked, in ms since the process was created.
static LAST_MARK_MS: AtomicU64 = AtomicU64::new(0);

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
/// created, and how long it took since the step before (KD-122). Every
/// step uses this one line shape (`startup mark step=.. at_ms=..
/// took_ms=..`) so the perf job can lay the steps of each start side by
/// side and name the one a slow start waited for.
pub fn mark(step: &'static str) {
    let at_ms = process_age_ms();
    let took_ms = at_ms.map(|at| at.saturating_sub(LAST_MARK_MS.swap(at, Ordering::Relaxed)));
    tracing::info!(step, at_ms, took_ms, "startup mark");
}
