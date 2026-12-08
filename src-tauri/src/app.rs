//! Start-up, shutdown and the safety nets around them.
//!
//! Order matters here. The watchdog is running before the taskbar is
//! touched; the panic hook restores the taskbar before it logs; every exit
//! path ends in `TaskbarService::restore`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kaleo_core::settings::{DockSettings, LoadOutcome, SettingsStore};
use kaleo_core::taskbar::TaskbarService;
use kaleo_core::win::instance::{InstanceLock, QuitSignal};
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell};
use taskbar_guard::{JournalStore, TaskbarGuard, WATCHDOG_EXE, paths};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tracing::{error, info, warn};

use crate::{dock, ipc, logging, menu};

/// How long a new copy waits for one that is still exiting.
const INSTANCE_PATIENCE: Duration = Duration::from_secs(3);
/// The longest the installer's warm-up may take before it gives up.
const WARM_UP_LIMIT: Duration = Duration::from_secs(30);

pub type Taskbar = TaskbarService<WindowsShell, RunOnceRecovery>;
pub type SharedTaskbar = Arc<Mutex<Taskbar>>;

fn watchdog_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(WATCHDOG_EXE)))
        .unwrap_or_else(|| PathBuf::from(WATCHDOG_EXE))
}

fn new_guard() -> TaskbarGuard<WindowsShell, RunOnceRecovery> {
    TaskbarGuard::new(
        WindowsShell,
        JournalStore::in_dir(&paths::data_dir()),
        RunOnceRecovery::new(&watchdog_exe()),
    )
}

/// Restores the taskbar first, then logs. A panic can happen while the log
/// lock is held, so logging first could deadlock and skip the restore.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let restored = new_guard().restore();
        error!(%info, ?restored, "panic; taskbar restored");
    }));
}

/// Locks a shared service even if a panicking thread poisoned it: the data
/// is still valid, and restoring the taskbar must never be blocked.
pub fn lock(taskbar: &SharedTaskbar) -> std::sync::MutexGuard<'_, Taskbar> {
    taskbar
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn taskbar_status() -> String {
    let journal = JournalStore::in_dir(&paths::data_dir()).read();
    format!(
        "primary visible: {:?}, journal: {journal:?}",
        taskbar_guard::windows::primary_taskbar_visible()
    )
}

pub fn run() -> ExitCode {
    if std::env::args().any(|arg| arg == "--quit") {
        return if QuitSignal::send() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(3)
        };
    }

    let log_path = logging::init();
    if std::env::args().any(|arg| arg == "--warm-up") {
        return warm_up();
    }
    install_panic_hook();

    // A second copy exits before touching anything. A copy that is still
    // exiting (the dock was just quit) gets a moment to finish first.
    let _instance = match InstanceLock::acquire_within(INSTANCE_PATIENCE) {
        Ok(Some((lock, waited))) => {
            if !waited.is_zero() {
                info!(
                    waited_ms = waited.as_millis(),
                    "waited for the previous copy to exit"
                );
            }
            lock
        }
        Ok(None) => {
            info!("Kaleo Dock is already running; this copy exits");
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            warn!(%err, "instance check failed; exiting to be safe");
            return ExitCode::FAILURE;
        }
    };
    info!(version = env!("CARGO_PKG_VERSION"), ?log_path, "starting");

    let (settings, outcome) = SettingsStore::in_dir(&paths::data_dir()).load();
    match &outcome {
        LoadOutcome::Loaded => {}
        other => warn!(outcome = ?other, "settings"),
    }
    let taskbar: SharedTaskbar = Arc::new(Mutex::new(TaskbarService::new(
        new_guard(),
        settings.taskbar.mode,
    )));

    match build_and_run(&taskbar, settings.dock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(%err, "Kaleo Dock could not start");
            let _ = lock(&taskbar).restore();
            ExitCode::FAILURE
        }
    }
}

/// `kaleo-dock.exe --warm-up`, run by the installer: creates the WebView2
/// profile and loads the dock page in a hidden window, then exits. The first
/// real start then finds a warm profile (creating it took seconds on CI).
/// Touches nothing else: no instance lock, no watchdog, no taskbar.
fn warm_up() -> ExitCode {
    // Never hold up the installer, whatever WebView2 does.
    let _ = std::thread::Builder::new()
        .name("warm-up-limit".into())
        .spawn(|| {
            std::thread::sleep(WARM_UP_LIMIT);
            warn!("warm-up timed out");
            std::process::exit(0);
        });
    let started = std::time::Instant::now();
    let app = tauri::Builder::default()
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "warm-up", WebviewUrl::App("index.html".into()))
                .visible(false)
                .skip_taskbar(true)
                .focused(false)
                .data_directory(dock::webview_data_dir())
                .additional_browser_args(&dock::browser_args())
                .on_page_load(move |window, payload| {
                    if payload.event() == PageLoadEvent::Finished {
                        info!(
                            ms = started.elapsed().as_millis(),
                            "WebView2 profile warmed"
                        );
                        window.app_handle().exit(0);
                    }
                })
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => {
            app.run(|_, _| {});
            ExitCode::SUCCESS
        }
        Err(err) => {
            warn!(%err, "warm-up failed; the first start creates the profile");
            ExitCode::SUCCESS
        }
    }
}

fn build_and_run(taskbar: &SharedTaskbar, dock_settings: DockSettings) -> tauri::Result<()> {
    let ipc = ipc::builder();
    let setup_taskbar = Arc::clone(taskbar);
    let exit_taskbar = Arc::clone(taskbar);

    let app = tauri::Builder::default()
        .invoke_handler(ipc.invoke_handler())
        .manage(ipc::PlacementState::default())
        .manage(crate::memory::MemoryState::default())
        .on_menu_event(|app, event| menu::on_event(app, &event))
        .on_window_event(|window, event| {
            // Alt+F4 on the dock must not close it: quit is in its menu.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == dock::LABEL
            {
                api.prevent_close();
            }
        })
        .setup(move |app| {
            ipc.mount_events(app);
            dock::start(app.handle(), setup_taskbar, dock_settings, watchdog_exe())?;
            listen_for_quit(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(move |handle, event| {
        if let RunEvent::Exit = event {
            dock::stop(handle);
            let _ = lock(&exit_taskbar).restore();
            info!("stopped");
        }
    });
    Ok(())
}

/// `kaleo-dock.exe --quit` (and the uninstaller) ask for a clean exit
/// through a named event. The thread sleeps in the kernel until then.
fn listen_for_quit(app: tauri::AppHandle) {
    let signal = match QuitSignal::create() {
        Ok(signal) => signal,
        Err(err) => {
            warn!(%err, "quit signal unavailable");
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("quit-signal".into())
        .spawn(move || {
            if signal.wait() {
                info!("quit requested");
                app.exit(0);
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "quit listener did not start");
    }
}
