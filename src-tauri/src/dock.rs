//! The dock window and its place on screen.
//!
//! `DockController` lives on the UI thread (window handles are not
//! thread-safe) and reacts to shell events: it claims the AppBar band, keeps
//! the taskbar hidden, steps aside for full-screen apps and recovers after an
//! Explorer restart.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use kaleo_core::appbar::{DockLayout, Edge};
use kaleo_core::settings::DockSettings;
use kaleo_core::taskbar::TaskbarState;
use kaleo_core::win::appbar::AppBar;
use kaleo_core::win::monitor::primary_monitor;
use kaleo_core::win::rehide::RehideHook;
use kaleo_core::win::shell_window::{self, APPBAR_CALLBACK, ShellEvent};
use kaleo_core::win::watchdog;
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::app::{SharedTaskbar, lock};
use crate::ipc::{DockPlacement, publish_placement};

pub const LABEL: &str = "dock";

/// Two AppBars that keep moving each other could loop forever. Past this
/// many placements in one window we stop reacting to the shell's "position
/// changed" until the window passes, so a fight can't burn CPU.
const MAX_PLACEMENTS: u32 = 30;
const PLACEMENT_WINDOW: Duration = Duration::from_secs(10);

/// Tauri's default WebView2 switches, which we keep.
const BASE_BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

/// Every Kaleo surface shares one renderer process. Measured on CI, a second
/// web view costs about 4 MB this way instead of about 19 MB. The trade-off:
/// a renderer crash takes every surface down at once, so they are reloaded
/// together.
const SHARED_RENDERER: &str = "--renderer-process-limit=1";

pub fn browser_args() -> String {
    #[cfg(feature = "bench")]
    let shared = crate::bench::renderer_limit();
    #[cfg(not(feature = "bench"))]
    let shared = true;
    if shared {
        format!("{BASE_BROWSER_ARGS} {SHARED_RENDERER}")
    } else {
        BASE_BROWSER_ARGS.to_owned()
    }
}

/// Every Kaleo web view shares one WebView2 profile in our data folder, so
/// they share one browser process and uninstall removes one folder.
pub fn webview_data_dir() -> PathBuf {
    taskbar_guard::paths::data_dir().join("WebView2")
}

struct DockController {
    app: AppHandle,
    window: WebviewWindow,
    hwnd: HWND,
    taskbar: SharedTaskbar,
    appbar: Option<AppBar>,
    rehide: Option<RehideHook>,
    edge: Edge,
    settings: DockSettings,
    placements: u32,
    placement_window_start: Instant,
}

thread_local! {
    static DOCK: RefCell<Option<DockController>> = const { RefCell::new(None) };
}

/// Runs `f` on the dock controller, if it exists and isn't busy.
fn with_dock(f: impl FnOnce(&mut DockController)) {
    DOCK.with(|cell| {
        if let Ok(mut dock) = cell.try_borrow_mut() {
            if let Some(dock) = dock.as_mut() {
                f(dock);
            }
        } else {
            warn!("dock controller busy; event skipped");
        }
    });
}

/// Creates the dock window (hidden), then starts the watchdog. The taskbar
/// is hidden and the dock shown only once the watchdog is running.
pub fn start(
    app: &AppHandle,
    taskbar: SharedTaskbar,
    settings: DockSettings,
    watchdog_exe: PathBuf,
) -> tauri::Result<()> {
    #[cfg(feature = "bench")]
    let page = crate::bench::dock_page();
    #[cfg(not(feature = "bench"))]
    let page = "index.html";
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(page.into()))
        .title("Kaleo Dock")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .data_directory(webview_data_dir())
        .additional_browser_args(&browser_args())
        .build()?;
    let hwnd = window.hwnd()?;
    DOCK.set(Some(DockController {
        app: app.clone(),
        window,
        hwnd,
        taskbar,
        appbar: None,
        rehide: None,
        edge: Edge::Bottom,
        settings,
        placements: 0,
        placement_window_start: Instant::now(),
    }));
    shell_window::attach(
        hwnd,
        Box::new(|event| with_dock(|dock| dock.on_shell_event(event))),
    )
    .map_err(|err| tauri::Error::Anyhow(err.into()))?;

    #[cfg(feature = "bench")]
    crate::bench::start(app);

    let handle = app.clone();
    std::thread::Builder::new()
        .name("watchdog".into())
        .spawn(move || {
            let ready = handle.clone();
            watchdog::supervise(
                &watchdog_exe,
                move |running| {
                    let _ = ready.run_on_main_thread(move || {
                        with_dock(|dock| dock.on_watchdog_ready(running));
                    });
                },
                move || {
                    let _ =
                        handle.run_on_main_thread(|| with_dock(DockController::on_watchdog_lost));
                },
            );
        })?;
    Ok(())
}

/// Takes the dock down: unhooks, gives the band back. Called on exit, before
/// the taskbar is restored.
pub fn stop(_app: &AppHandle) {
    DOCK.with(|cell| {
        if let Ok(mut dock) = cell.try_borrow_mut() {
            dock.take();
        }
    });
}

impl DockController {
    fn on_watchdog_ready(&mut self, running: bool) {
        info!(
            startup_age_ms = kaleo_core::win::startup::process_age_ms(),
            running, "watchdog ready"
        );
        let state = lock(&self.taskbar).hide(running);
        if matches!(state, TaskbarState::Hidden { .. }) {
            self.watch_taskbar();
        }
        self.place();
        match &self.appbar {
            Some(appbar) => appbar.show(),
            None => {
                if let Err(err) = self.window.show() {
                    warn!(%err, "could not show the dock");
                }
            }
        }
    }

    fn on_watchdog_lost(&mut self) {
        self.rehide = None;
        let _ = lock(&self.taskbar).restore();
        self.place();
    }

    fn on_shell_event(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::AppBarPositionChanged => {
                if self.within_placement_budget() {
                    self.place();
                }
            }
            ShellEvent::DisplayChanged => self.place(),
            ShellEvent::FullscreenApp(open) => {
                if let Some(appbar) = &self.appbar {
                    appbar.set_topmost(!open);
                }
            }
            ShellEvent::TaskbarCreated => {
                info!("Explorer restarted; claiming the dock band again");
                self.appbar = None;
                lock(&self.taskbar).reassert();
                self.watch_taskbar();
                self.place();
            }
            ShellEvent::Resumed => {
                lock(&self.taskbar).reassert();
                self.place();
            }
            ShellEvent::SessionEnding => {
                // Sign-out or shutdown: put everything back now. The process
                // may be ended as soon as this returns.
                self.rehide = None;
                let _ = lock(&self.taskbar).restore();
            }
        }
    }

    /// Hooks the current taskbar window so we hear when Windows shows it.
    fn watch_taskbar(&mut self) {
        let hidden_full = matches!(
            lock(&self.taskbar).state(),
            TaskbarState::Hidden {
                mode: kaleo_core::HideMode::Full
            }
        );
        self.rehide = None;
        if hidden_full {
            self.rehide = taskbar_guard::windows::primary_taskbar().and_then(RehideHook::install);
        }
    }

    fn within_placement_budget(&mut self) -> bool {
        if self.placement_window_start.elapsed() > PLACEMENT_WINDOW {
            self.placement_window_start = Instant::now();
            self.placements = 0;
        }
        self.placements += 1;
        if self.placements == MAX_PLACEMENTS + 1 {
            warn!("the dock band keeps being moved; pausing for a few seconds");
        }
        self.placements <= MAX_PLACEMENTS
    }

    /// Reserves the band on the primary monitor (if the user wants windows
    /// kept clear) and moves the window onto the dock's place.
    fn place(&mut self) {
        let Some((monitor, scale)) = primary_monitor() else {
            warn!("no primary monitor");
            return;
        };
        if self.appbar.is_none() {
            match AppBar::register(self.hwnd, APPBAR_CALLBACK) {
                Ok(appbar) => self.appbar = Some(appbar),
                Err(err) => warn!(%err, "AppBar registration failed"),
            }
        }
        let Some(appbar) = &self.appbar else {
            return;
        };
        let layout = DockLayout::new(self.settings.size, self.settings.reserve_space, scale);
        let band = appbar.reserve(self.edge, monitor, layout.reserved());
        let window = layout.window(monitor, band, self.edge);
        match appbar.move_window(window) {
            Ok(()) => info!(
                ?band,
                ?window,
                scale,
                reserved = layout.reserved(),
                "dock placed"
            ),
            Err(err) => warn!(%err, "could not place the dock"),
        }
        publish_placement(
            &self.app,
            DockPlacement {
                edge: self.edge.into(),
                size: self.settings.size.into(),
            },
        );
    }
}
