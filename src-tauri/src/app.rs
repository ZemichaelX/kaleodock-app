//! Start-up, shutdown and the safety nets around them.
//!
//! Order matters here. The watchdog is running before the taskbar is
//! touched; the panic hook restores the taskbar before it logs; every exit
//! path ends in `TaskbarService::restore`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use kaleo_core::settings::{DockSettings, LoadOutcome, SettingsStore};
use kaleo_core::taskbar::TaskbarService;
use kaleo_core::win::instance::{InstanceLock, QuitSignal};
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell};
use taskbar_guard::{JournalStore, TaskbarGuard, WATCHDOG_EXE, paths};
use tauri::{RunEvent, WindowEvent};
use tracing::{error, info, warn};

use crate::{dock, ipc, logging, menu};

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
    install_panic_hook();

    // A second copy exits before touching anything.
    let _instance = match InstanceLock::acquire() {
        Ok(Some(lock)) => lock,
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
