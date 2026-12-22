//! Kaleo Dock app shell: wires the core services to Tauri windows. Logic
//! lives in `kaleo-core`; this crate only connects things.
//!
//! The crate also builds on Linux, only so CI can type-check the IPC contract
//! and regenerate its bindings there; the Windows wiring is unused on Linux.
#![cfg_attr(not(windows), allow(dead_code))]

mod diagnostics;
mod ipc;
mod local;
mod logging;
mod memory;
mod online;

/// The dock window's label, here so the parts that also build on Linux
/// (the memory levels) can name it.
const DOCK_LABEL: &str = "dock";

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod apps;
#[cfg(all(windows, feature = "bench"))]
mod bench;
#[cfg(windows)]
mod calendar;
#[cfg(windows)]
mod dock;
#[cfg(windows)]
mod flyout;
#[cfg(windows)]
mod icon_drag;
#[cfg(windows)]
mod island;
#[cfg(windows)]
mod keep_awake;
mod library;
#[cfg(windows)]
mod license;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod now_playing;
#[cfg(windows)]
mod page_crash;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod popups;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod quiet;
#[cfg(windows)]
mod recycle;
#[cfg(windows)]
mod search;
mod settings_window;
#[cfg(windows)]
mod settings_write;
#[cfg(windows)]
mod shortcut;
#[cfg(windows)]
mod solid;
#[cfg(windows)]
mod surfaces;
#[cfg(windows)]
mod switcher;
#[cfg(windows)]
mod tone;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod tray_icons;
mod update;
#[cfg(windows)]
mod warm;
#[cfg(windows)]
mod weather;
#[cfg(windows)]
mod widget_data;
#[cfg(windows)]
mod widgets;

use std::process::ExitCode;

/// Runs the app and returns its exit code.
pub fn run() -> ExitCode {
    #[cfg(windows)]
    {
        let code = app::run();
        logging::flush(app::LAST_LINES_WITHIN);
        code
    }
    #[cfg(not(windows))]
    {
        eprintln!("Kaleo Dock runs on Windows 10 and 11.");
        ExitCode::FAILURE
    }
}

/// Set once shutdown has begun. A copy that is exiting no longer answers a
/// second launch, so that launch waits for the instance lock and becomes the
/// dock instead.
static EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn begin_exit() {
    EXITING.store(true, std::sync::atomic::Ordering::SeqCst);
    // A UI thread busy shutting down is not a hang.
    #[cfg(windows)]
    kaleo_core::win::hang::stop();
}

fn exiting() -> bool {
    EXITING.load(std::sync::atomic::Ordering::SeqCst)
}

/// How long the event loop has to end once asked.
#[cfg(windows)]
const EXIT_AT_MOST: std::time::Duration = std::time::Duration::from_secs(5);
/// The exit code when the event loop didn't end in time.
#[cfg(windows)]
const EXIT_STALLED: u32 = 3;

/// Every quit goes through here.
///
/// Do Not Disturb's exit rule runs first (Kaleo's own change put back, a
/// switch by hand kept), on a thread of its own that waits at most 2 s for
/// Windows, so the window keeps answering meanwhile and a slow
/// Windows can't hold up the exit; the helper finishes the put-back on its
/// own if Windows takes longer. Then the exit begins.
///
/// A quit always ends the app. The event loop can be held in a wait of
/// WebView2's (a web view whose page process ended while it was being
/// made), and then never comes to the exit. If the app still runs
/// [`EXIT_AT_MOST`] after the ask, this thread ends it, and the watchdog
/// puts the taskbar back, as after End task.
fn quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    begin_exit();
    #[cfg(windows)]
    {
        let handle = app.clone();
        let spawned = std::thread::Builder::new()
            .name("quit".into())
            .spawn(move || {
                quiet::restore("quit");
                local::sleep::settle();
                local::clips::end();
                tracing::info!("exit: asking the event loop to end");
                handle.exit(0);
                std::thread::sleep(EXIT_AT_MOST);
                end_stalled();
            });
        if spawned.is_ok() {
            return;
        }
    }
    app.exit(0);
}

/// The event loop didn't end: the app ends here, and the watchdog restores.
#[cfg(windows)]
fn end_stalled() {
    use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    tracing::warn!(
        secs = EXIT_AT_MOST.as_secs(),
        "exit: the event loop didn't end; ending the app, the watchdog puts the taskbar back"
    );
    // SAFETY: a plain call; the pseudo handle of this process needs no
    // closing.
    let me = unsafe { GetCurrentProcess() };
    // SAFETY: this process's own pseudo handle, from above.
    let ended = unsafe { TerminateProcess(me, EXIT_STALLED) };
    if let Err(err) = ended {
        tracing::error!(%err, "exit: the app couldn't end itself");
    }
}

/// What has to happen before the dock is on screen: the core has shown the
/// window (after the watchdog is up), and the UI has drawn a frame while it
/// was shown (`dock::frame_drawn`), which is also when the taskbar hides.
#[derive(Clone, Copy, Debug)]
enum StartupStep {
    Painted = 1,
    Shown = 2,
}

/// Records a step; the one that completes the pair logs the start-up time,
/// whichever order they come in.
fn startup_step(step: StartupStep) {
    use std::sync::atomic::{AtomicU8, Ordering};
    static DONE: AtomicU8 = AtomicU8::new(0);
    let bit = step as u8;
    let before = DONE.fetch_or(bit, Ordering::SeqCst);
    if before & bit != 0 {
        return;
    }
    // Each step's own time shows which one a slow start waited for.
    #[cfg(windows)]
    kaleo_core::win::startup::mark(match step {
        StartupStep::Painted => "painted",
        StartupStep::Shown => "shown",
    });
    if before | bit == 3 {
        if let Some(ms) = startup_age_ms() {
            tracing::info!(dock_visible_ms = ms, "startup");
        } else {
            tracing::info!("startup: dock visible");
        }
        #[cfg(windows)]
        {
            // The previews' window, then the menus' (preview.rs).
            preview::create_later();
        }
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
