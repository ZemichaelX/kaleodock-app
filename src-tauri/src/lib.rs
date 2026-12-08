//! Kaleo Dock app shell: wires the core services to Tauri windows. Logic
//! lives in `kaleo-core`; this crate only connects things.
//!
//! The crate also builds on Linux, only so CI can type-check the IPC contract
//! and regenerate its bindings there; the Windows wiring is unused on Linux.
#![cfg_attr(not(windows), allow(dead_code))]

mod diagnostics;
mod ipc;
mod logging;
mod memory;
mod menu;

#[cfg(windows)]
mod app;
#[cfg(all(windows, feature = "bench"))]
mod bench;
#[cfg(windows)]
mod dock;

use std::process::ExitCode;

/// Runs the app and returns its exit code.
pub fn run() -> ExitCode {
    #[cfg(windows)]
    {
        app::run()
    }
    #[cfg(not(windows))]
    {
        eprintln!("Kaleo Dock runs on Windows 10 and 11.");
        ExitCode::FAILURE
    }
}

/// Milliseconds since the process started.
fn startup_age_ms() -> Option<u64> {
    #[cfg(windows)]
    {
        kaleo_core::win::startup::process_age_ms()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// One-line taskbar state for diagnostics.
fn taskbar_status() -> String {
    #[cfg(windows)]
    {
        app::taskbar_status()
    }
    #[cfg(not(windows))]
    {
        "not on Windows".into()
    }
}
