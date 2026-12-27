//! Kaleo Dock app shell: wires the core services to Tauri windows. Logic
//! lives in `kaleo-core`; this crate only connects things.
//!
//! The crate also builds on Linux, only so CI can type-check the IPC contract
//! and regenerate its bindings there; the Windows wiring is unused on Linux.
#![cfg_attr(not(windows), allow(dead_code))]

mod diagnostics;
mod glass;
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
mod desktop_names;
#[cfg(windows)]
mod dock;
#[cfg(windows)]
mod dock_behind;
#[cfg(windows)]
mod drag_hold;
mod edit;
#[cfg(windows)]
mod flyout;
#[cfg(windows)]
mod icon_drag;
#[cfg(windows)]
mod island;
#[cfg(windows)]
mod island_aside;
#[cfg(windows)]
mod keep_awake;
#[cfg(windows)]
mod language;
mod library;
#[cfg(windows)]
mod license;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod moments;
#[cfg(any(windows, test))]
mod not_read;
#[cfg(windows)]
mod notifications;
#[cfg(windows)]
mod now_playing;
#[cfg(windows)]
mod page_crash;
#[cfg(windows)]
mod page_focus;
#[cfg(windows)]
mod page_scale;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod popup_blur;
#[cfg(windows)]
mod popups;
#[cfg(windows)]
mod preload;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod privacy;
#[cfg(windows)]
mod quiet;
#[cfg(windows)]
mod recycle;
mod scenes;
#[cfg(windows)]
mod search;
mod settings_window;
#[cfg(windows)]
mod settings_write;
#[cfg(windows)]
mod shelf;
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
mod wallpapers;
#[cfg(windows)]
mod warm;
#[cfg(windows)]
mod widget_data;
#[cfg(windows)]
mod widgets;
#[cfg(windows)]
mod windows_tray;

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
    #[cfg(windows)]
    kaleo_core::win::starting::over();
}

fn exiting() -> bool {
    EXITING.load(std::sync::atomic::Ordering::SeqCst)
}

/// After this, the event loop not having started the exit, the exit runs
/// from the dock's window instead (`ShellEvent::QuitNow`).
#[cfg(windows)]
const EXIT_FROM_WINDOW_AFTER: std::time::Duration = std::time::Duration::from_secs(2);
/// After this, no exit step having started, the app ends itself.
#[cfg(windows)]
const EXIT_AT_MOST: std::time::Duration = std::time::Duration::from_secs(5);
/// After this, the exit's steps having started but not finished, the app
/// ends itself (putting the taskbar back alone may take 3 s).
#[cfg(windows)]
const EXIT_STEPS_AT_MOST: std::time::Duration = std::time::Duration::from_secs(10);
/// The exit code when the app had to end itself.
#[cfg(windows)]
const EXIT_STALLED: u32 = 3;

/// Every quit goes through here.
///
/// The Windows taskbar comes back first on every way out: the exit's steps
/// hand it back, and only then put back Do not disturb and a Scene's
/// wallpaper, side by side and for at most 2 s (`app::put_back_the_rest`).
///
/// A quit always ends the app, through its usual steps
/// (`app::exit_steps`). The event loop runs them when it ends. It can be
/// held in WebView2's wait while a web view is being made, which has no
/// limit (`surfaces::build`); then, [`EXIT_FROM_WINDOW_AFTER`] on, the
/// steps run from the dock's window, whose messages that wait still
/// delivers. Only if no step has started [`EXIT_AT_MOST`] after the ask
/// (or they haven't finished by [`EXIT_STEPS_AT_MOST`]) does this thread
/// end the app, logged as an error ("exit: stalled"), and the watchdog
/// puts the taskbar back, as after End task.
fn quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    begin_exit();
    #[cfg(windows)]
    {
        let handle = app.clone();
        let spawned = std::thread::Builder::new()
            .name("quit".into())
            .spawn(move || {
                wallpapers::ending();
                local::sleep::settle();
                local::saved::settle();
                local::clips::end();
                let asked = std::time::Instant::now();
                tracing::info!(
                    building = ?surfaces::building(),
                    "exit: asking the event loop to end"
                );
                handle.exit(0);
                std::thread::sleep(EXIT_FROM_WINDOW_AFTER);
                if !app::exit_started() {
                    tracing::warn!(
                        building = ?surfaces::building(),
                        "exit: the event loop hasn't started the exit; it runs from the dock's window"
                    );
                    dock::quit_now(&handle);
                }
                std::thread::sleep(EXIT_AT_MOST.saturating_sub(asked.elapsed()));
                if app::exit_started() {
                    std::thread::sleep(EXIT_STEPS_AT_MOST.saturating_sub(asked.elapsed()));
                }
                end_stalled(asked.elapsed());
            });
        if spawned.is_ok() {
            return;
        }
    }
    app.exit(0);
}

/// Nothing ended the app in time: it ends here, and the watchdog restores.
#[cfg(windows)]
fn end_stalled(after: std::time::Duration) {
    tracing::error!(
        ms = after.as_millis(),
        started = app::exit_started(),
        building = ?surfaces::building(),
        "exit: stalled; ending the app, the watchdog puts the taskbar back"
    );
    logging::flush(std::time::Duration::from_millis(200));
    end_process(EXIT_STALLED);
}

/// Ends this process at once, with `code`.
#[cfg(windows)]
pub(crate) fn end_process(code: u32) {
    use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    // SAFETY: a plain call; the pseudo handle of this process needs no
    // closing.
    let me = unsafe { GetCurrentProcess() };
    // SAFETY: this process's own pseudo handle, from above.
    if let Err(err) = unsafe { TerminateProcess(me, code) } {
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
        let ms = startup_age_ms();
        if let Some(ms) = ms {
            tracing::info!(dock_visible_ms = ms, "startup");
        } else {
            tracing::info!("startup: dock visible");
        }
        #[cfg(windows)]
        {
            kaleo_core::win::hang::first_shown(ms);
            // The windows that waited for the dock (KD-513) come once the
            // taskbar is hidden, or a moment from now.
            surfaces::dock_shown();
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
