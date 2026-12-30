//! Start-up, shutdown and the safety nets around them.
//!
//! Order matters here. The watchdog is running before the taskbar is
//! touched; the panic hook restores the taskbar (and puts back Kaleo's own
//! Do Not Disturb change) before it logs; every exit path ends in `TaskbarService::restore`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kaleo_core::first_install;
use kaleo_core::settings::{DockSettings, LoadOutcome, Settings, SettingsStore};
use kaleo_core::taskbar::TaskbarService;
use kaleo_core::win::instance::{self, InstanceLock, Launch, Signals};
use kaleo_core::win::{autostart, starting, startup, watchdog};
use taskbar_guard::settle::{Settle, SettleStep};
use taskbar_guard::windows::process::WatchedProcess;
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell};
use taskbar_guard::{JournalStore, TaskbarGuard, Verify, WATCHDOG_EXE, paths};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, RunEvent, WindowEvent};
use tracing::{error, info, warn};

use crate::{dock, ipc, logging};

/// How long a new copy waits for one that is still exiting, or for a
/// running one to answer.
const INSTANCE_PATIENCE: Duration = Duration::from_secs(3);
/// How long a copy started by the license (the trial's end, "Start Kaleo
/// Dock") waits for the copy that started it to finish quitting.
const PREVIOUS_PATIENCE: Duration = Duration::from_secs(20);
/// The longest the installer's warm-up may take before it gives up.
const WARM_UP_LIMIT: Duration = Duration::from_secs(30);

pub type Taskbar = TaskbarService<WindowsShell, RunOnceRecovery>;
pub type SharedTaskbar = Arc<Mutex<Taskbar>>;

pub fn watchdog_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(WATCHDOG_EXE)))
        .unwrap_or_else(|| PathBuf::from(WATCHDOG_EXE))
}

/// First start: the dock does as the user's taskbar did. With auto-hide on,
/// it hides itself and keeps no room.
fn first_settings(store: &SettingsStore, settings: &mut Settings) {
    let auto_hides = new_guard().user_autohide();
    info!(?auto_hides, "settings: the taskbar at first start");
    if auto_hides == Some(true) {
        settings.dock.like_the_taskbar(true);
        if let Err(err) = store.save(settings) {
            warn!(%err, "settings: the dock's first settings weren't saved");
        }
    }
}

fn new_guard() -> TaskbarGuard<WindowsShell, RunOnceRecovery> {
    TaskbarGuard::new(
        WindowsShell,
        JournalStore::in_dir(&paths::data_dir()),
        RunOnceRecovery::new(&watchdog_exe()),
    )
}

/// With the dock off (the trial is over with no key, or a saved key waits
/// for the site), this copy holds the instance lock for its whole life, so
/// the previous copy's watchdog leaves the restore it started to this copy.
/// On a thread of its own: a journal that still says hidden (the dock and
/// its watchdog were both killed, KD-034) is restored first, as no dock
/// will start here to take it over; then it checks that Windows kept the
/// user's auto-hide setting, and removes the journal. The dock never hides the taskbar in this copy (a key entered
/// here starts a new one), so nothing else changes the journal meanwhile.
/// `then` runs once that is done.
fn verify_restore_later(then: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("verify-restore".into())
        .spawn(move || {
            verify_restore();
            then();
        });
    if let Err(err) = spawned {
        warn!(%err, "the restore check could not start; the next start finishes it");
    }
}

fn verify_restore() {
    let guard = new_guard();
    if matches!(guard.verify(), Ok(Verify::Hidden)) {
        match guard.restore() {
            Ok(report) => info!(
                ?report,
                "the dock stays off; the taskbar a copy left hidden is restored"
            ),
            Err(err) => error!(%err, "the dock stays off, and the taskbar could not be restored"),
        }
    }
    let mut settle = Settle::default();
    let mut delay = settle.delay();
    loop {
        std::thread::sleep(delay);
        let held = match guard.verify() {
            Ok(Verify::Held { .. }) => true,
            Ok(Verify::Reapplied { want, live, saved }) => {
                warn!(want, live, ?saved, "auto-hide did not hold; set it again");
                false
            }
            Ok(Verify::NotShown) => {
                warn!("the taskbar is not on screen; asked again, not verified yet");
                false
            }
            Ok(Verify::Unreadable) => {
                warn!("the taskbar journal can't be read just now; auto-hide left as it is");
                false
            }
            // Nothing left to verify.
            Ok(Verify::Clean | Verify::Hidden) => return,
            Err(err) => {
                warn!(%err, "could not check auto-hide");
                false
            }
        };
        match settle.record(held) {
            SettleStep::Wait(next) => delay = next,
            SettleStep::Verified => {
                match guard.finish() {
                    Ok(()) => info!("auto-hide held; restore verified"),
                    Err(err) => error!(%err, "could not remove the journal"),
                }
                return;
            }
            SettleStep::GiveUp => {
                warn!("auto-hide kept changing back; the journal stays for the next start");
                return;
            }
        }
    }
}

/// How long an ending waits for its last log lines to reach the file.
pub const LAST_LINES_WITHIN: std::time::Duration = std::time::Duration::from_millis(500);

/// Restores the taskbar first, then logs: a panic can happen inside the
/// logging itself, and nothing may stand in the way of the restore. Then
/// waits briefly for the line to reach the file, as the process aborts.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let restored = new_guard().restore();
        crate::quiet::restore("panic");
        error!(%info, ?restored, "panic; taskbar restored");
        crate::logging::flush(LAST_LINES_WITHIN);
    }));
}

/// The longest the end of the app waits for the taskbar to come back: a
/// hung Explorer can't hold a quit or a sign-out, and the watchdog puts the
/// taskbar back if this didn't.
const RESTORE_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Puts the taskbar back as the app ends (quit, sign-out or shutdown). The
/// calls still queued for Explorer are dropped, and the restore runs at
/// once on a thread of its own, never behind one stuck on a hung Explorer.
/// The restore returns once the taskbar is seen on screen (`Shown`).
///
/// If a taskbar change is still running (it holds the service), a fresh
/// guard restores from the journal at once, as the panic hook does; that
/// change could still post its hide after, so once it has finished the
/// service restores again, for good (`TaskbarService::end`). A change
/// stuck on a hung Explorer runs past [`RESTORE_WAIT`]: the app ends
/// without it, and the watchdog puts the taskbar back.
pub fn restore_at_the_end(taskbar: &SharedTaskbar) {
    kaleo_core::win::shell_calls::close();
    let taskbar = Arc::clone(taskbar);
    let _ = kaleo_core::win::shell_calls::call_first(
        "put the taskbar back",
        RESTORE_WAIT,
        move || {
            if matches!(taskbar.try_lock(), Err(std::sync::TryLockError::WouldBlock)) {
                warn!(
                    "exit: a taskbar change is still running; restoring from the journal, \
                     then again once it has finished"
                );
                let _ = new_guard().restore();
            }
            let _ = lock(&taskbar).end();
        },
        drop,
    );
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

/// The calling thread runs the UI. From here on, any time it stops taking
/// messages for over 250 ms, the log gets how long and where it was.
fn watch_for_stalls() {
    let stall_file = paths::logs_dir().join("ui-stalls.log");
    if let Err(err) = kaleo_core::win::hang::start(watchdog_exe(), Some(stall_file)) {
        warn!(%err, "ui: hang detector unavailable");
    }
}

/// A start by the user's own hand that takes longer than two seconds says
/// so, until the dock has drawn or the start ends some other way
/// (`kaleo_core::starting`). Before the settings are read: that can take a
/// while too.
fn watch_for_a_slow_start() {
    let data = paths::data_dir();
    // Never started here before, or Windows' web view never has for us.
    // (An uninstall leaves only what widgets hold of its profile.)
    let first = !data.join("settings.json").exists() || !dock::webview_ran_before();
    let by_hand = kaleo_core::starting::by_hand(std::env::args());
    starting::watch(by_hand, first);
    match autostart::after_reinstall(&data) {
        Ok(true) => info!("starts with Windows again, as before the uninstall"),
        Ok(false) => {}
        Err(err) => warn!(%err, "the start with Windows wasn't put back after the uninstall"),
    }
    if let Err(err) = autostart::bring_up_to_date() {
        warn!(%err, "the start with Windows is left as it was");
    }
}

/// The dock has drawn. On a first install Kaleo Dock starts with Windows
/// from now on (KD-584). Off the UI thread: it is a file and the registry.
pub fn first_dock_drawn() {
    let spawned = std::thread::Builder::new()
        .name("first-install".into())
        .spawn(|| match autostart::after_first_dock(&paths::data_dir()) {
            Ok(true) => {
                info!("a first install: starts with Windows from now on");
                crate::settings_window::tell();
            }
            Ok(false) => {}
            Err(err) => warn!(%err, "a first install: the start with Windows wasn't set"),
        });
    if let Err(err) = spawned {
        warn!(%err, "a first install, if it is one, is left to the next start");
    }
}

/// The settings, made on the first start and brought up to date after an
/// update.
fn load_settings() -> Settings {
    // Before there are settings: they are what tells a later start.
    if let Err(err) = first_install::mark(&paths::data_dir()) {
        warn!(%err, "a first install isn't marked; it won't start with Windows by itself");
    }
    let store = SettingsStore::in_dir(&paths::data_dir());
    let (mut settings, outcome) = store.load();
    if outcome == LoadOutcome::CreatedDefaults {
        first_settings(&store, &mut settings);
    }
    crate::settings_write::started(&outcome, &settings);
    match &outcome {
        LoadOutcome::Loaded => {}
        // First run, or an older file brought up to date: nothing is wrong.
        LoadOutcome::CreatedDefaults | LoadOutcome::Migrated { .. } => {
            info!(?outcome, "settings");
        }
        other => warn!(outcome = ?other, "settings"),
    }
    settings
}

pub fn run() -> ExitCode {
    if let Some(code) = crate::update::guard_from_args() {
        return code;
    }
    if std::env::args().any(|arg| arg == "--quit") {
        return if instance::send_quit() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(3)
        };
    }

    let log_path = logging::init();
    if let Some(code) = installer_errand() {
        return code;
    }
    install_panic_hook();
    wait_for_previous_copy();

    // A second copy exits before touching anything, once the running copy
    // has shown itself. A copy that is still exiting (the dock was just quit)
    // releases the lock early in its shutdown, and this copy takes it.
    let instance = match instance::launch(INSTANCE_PATIENCE) {
        Ok(Launch::Run { lock, waited }) => {
            if !waited.is_zero() {
                info!(
                    waited_ms = waited.as_millis(),
                    "waited for the previous copy to exit"
                );
            }
            lock
        }
        Ok(Launch::Answered) => {
            info!("Kaleo Dock is already running; it showed itself and this copy exits");
            return ExitCode::SUCCESS;
        }
        Ok(Launch::Busy) => {
            info!("Kaleo Dock is already running; this copy exits");
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            warn!(%err, "instance check failed; exiting to be safe");
            return ExitCode::FAILURE;
        }
    };
    let signals = match Signals::create() {
        Ok(signals) => Some(signals),
        Err(err) => {
            warn!(%err, "quit and show signals unavailable");
            None
        }
    };
    info!(version = env!("CARGO_PKG_VERSION"), ?log_path, "starting");
    startup::mark("instance_checked");
    watch_for_a_slow_start();
    // WebView2's browser process starts now, beside the rest of the start,
    // not on the UI thread inside the dock's first web view.
    crate::preload::start();
    watch_for_stalls();
    // The watchdog launches in the background while the dock window and
    // WebView2 are created; the taskbar is still only hidden once it runs.
    let watchdog = match watchdog::start(watchdog_exe()) {
        Ok(starting) => Some(starting),
        Err(err) => {
            warn!(%err, "could not start the watchdog thread");
            None
        }
    };

    let settings = load_settings();
    starting::dock_edge(settings.dock.edge);
    // Apps are found while the dock window is created, so the first frame
    // can show them.
    let scale = kaleo_core::win::monitor::primary_monitor().map_or(1.0, |(_, scale)| scale);
    crate::apps::start(
        &settings,
        kaleo_core::apps::icon_px(settings.dock.size.height(), scale),
    );
    let taskbar: SharedTaskbar = Arc::new(Mutex::new(TaskbarService::new(
        new_guard(),
        settings.taskbar.mode,
    )));

    // Once the trial is over with no key, the dock stays off: the taskbar
    // stays, and only the license window opens (`license::start`).
    crate::license::load();
    crate::keep_awake::configure(settings.keep_awake);
    // Before the wallpapers take their part of the settings.
    crate::scenes::configure(&settings);
    crate::wallpapers::configure(settings.wallpapers);
    crate::glass::start(settings.glass);
    crate::shortcut::configure_alt_tab(settings.shortcuts.alt_tab);
    match build_and_run(
        &taskbar,
        settings.dock,
        settings.tray_icons,
        (settings.widgets, settings.taken_out),
        watchdog,
        instance,
        signals,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(%err, "Kaleo Dock could not start");
            starting::over();
            let _ = lock(&taskbar).restore();
            ExitCode::FAILURE
        }
    }
}

/// A copy the license started (`license::restart`) is told which copy
/// started it, and waits here for that one to finish quitting, with the
/// taskbar back, before it shows anything: the license window never
/// shows beside a dock that is still going. Bounded: a copy that won't
/// quit is left to the instance lock, then the watchdog. The process is
/// matched by its start time too, so a reused process ID is never waited
/// for.
fn wait_for_previous_copy() {
    let Some((pid, created)) = kaleo_core::license::after_from_args(std::env::args()) else {
        return;
    };
    let Some(previous) = WatchedProcess::open(pid, created) else {
        info!("the previous copy had already quit");
        return;
    };
    let started = Instant::now();
    if previous.wait_for_exit_within(PREVIOUS_PATIENCE) {
        info!(
            waited_ms = started.elapsed().as_millis(),
            "the previous copy has quit"
        );
    } else {
        warn!("the previous copy is still quitting; going on");
    }
}

/// What the installer and the uninstaller run this program for: done
/// without a dock, a tray or a trial.
fn installer_errand() -> Option<ExitCode> {
    if std::env::args().any(|arg| arg == "--warm-up") {
        return Some(warm_up());
    }
    if std::env::args().any(|arg| arg == kaleo_core::license::RELEASE_ARG) {
        if let Err(err) = autostart::note_for_reinstall(&paths::data_dir()) {
            warn!(%err, "uninstalling: the start with Windows wasn't noted");
        }
        let code = crate::license::release_for_uninstall();
        crate::logging::flush(LAST_LINES_WITHIN);
        return Some(code);
    }
    None
}

/// `kaleo-dock.exe --warm-up`, run by the installer: creates the WebView2
/// profile and loads the dock page in a hidden window, then exits. The first
/// real start then finds a warm profile (creating it took seconds on CI).
/// Touches nothing else: no instance lock, no watchdog, no taskbar.
/// An installer run as administrator starts it as the user and waits for
/// this window by its title (`KALEO_WARM_UP_AS_USER` in nsis/hooks.nsh).
fn warm_up() -> ExitCode {
    // Never hold up the installer, whatever WebView2 does.
    let _ = std::thread::Builder::new()
        .name("warm-up-limit".into())
        .spawn(|| {
            std::thread::sleep(WARM_UP_LIMIT);
            warn!("warm-up timed out");
            crate::logging::flush(LAST_LINES_WITHIN);
            std::process::exit(0);
        });
    let started = std::time::Instant::now();
    let app = tauri::Builder::default()
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .setup(move |app| {
            crate::surfaces::build(
                crate::surfaces::builder(app, "warm-up", "index.html", "Kaleo Dock warm-up")
                    .on_page_load(move |window, payload| {
                        if payload.event() == PageLoadEvent::Finished {
                            info!(
                                ms = started.elapsed().as_millis(),
                                "WebView2 profile warmed"
                            );
                            window.app_handle().exit(0);
                        }
                    }),
            )?;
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

/// Logs the raw input devices this process has registered, once: none,
/// with the device event filter at Always.
#[cfg(windows)]
fn log_raw_input() {
    use windows::Win32::UI::Input::{GetRegisteredRawInputDevices, RAWINPUTDEVICE};
    let size = u32::try_from(std::mem::size_of::<RAWINPUTDEVICE>()).unwrap_or(u32::MAX);
    let mut count = 0;
    // SAFETY: asks for the count only; `count` outlives the call.
    unsafe { GetRegisteredRawInputDevices(None, &raw mut count, size) };
    let mut devices = vec![RAWINPUTDEVICE::default(); count as usize];
    if count > 0 {
        // SAFETY: `devices` holds `count` entries and outlives the call.
        unsafe { GetRegisteredRawInputDevices(Some(devices.as_mut_ptr()), &raw mut count, size) };
    }
    let listed: Vec<String> = devices
        .iter()
        .take(count as usize)
        .map(|d| format!("{}/{} flags {:#x}", d.usUsagePage, d.usUsage, d.dwFlags.0))
        .collect();
    tracing::info!(count, devices = ?listed, "raw input: devices registered by this process");
}

/// Starts the Island and gives it its pointer sensor. The Island's window
/// never takes the pointer; the sensor takes it on the visible surface
/// only, and the page is told what the pointer did there. Its panel hears
/// when it loses the keyboard.
#[cfg(windows)]
fn start_island(app: &tauri::AppHandle) {
    crate::island::start(app);
    // The Island's window never takes the pointer. The sensor does, on
    // the visible surface only, from a thread of its own, and the page is
    // told what the pointer did there.
    let sensor = kaleo_core::win::sensor::PointerSensor::start(crate::island::pointer_input);
    match sensor {
        Ok(sensor) => crate::island::watch_pointer(Box::new(sensor), |app, input| {
            let told = tauri_specta::Event::emit_to(
                &crate::ipc::IslandInput::from(input),
                app,
                crate::island::LABEL,
            );
            if let Err(err) = told {
                tracing::warn!(%err, "island: the page was not told what the pointer did");
            }
        }),
        Err(err) => {
            tracing::warn!(%err, "island: no pointer sensor, so the Island only shows");
        }
    }
    // A click elsewhere while the panel has the keyboard closes it.
    crate::island::watch_panel(|app| {
        let told =
            tauri_specta::Event::emit_to(&crate::ipc::IslandPanelClosed, app, crate::island::LABEL);
        if let Err(err) = told {
            tracing::warn!(%err, "island: the page was not told its panel lost the keyboard");
        }
    });
}

/// Loads the File shelf's links. Every page that shows the shelf hears
/// when it changes, and reads it again.
#[cfg(windows)]
fn start_shelf(app: &tauri::AppHandle) {
    crate::shelf::start(app, |app| {
        tracing::debug!("shelf: changed");
        if let Err(err) = tauri_specta::Event::emit(&crate::ipc::ShelfChanged, app) {
            tracing::warn!(%err, "shelf: a page was not told");
        }
    });
}

/// Starts what the hidden taskbar was the only place to show: the dots for
/// a camera, microphone or location in use, and the input language. Both
/// follow Windows' own notices; nothing is polled.
#[cfg(windows)]
fn start_tray_extras(app: &tauri::AppHandle) {
    crate::privacy::start(app, |app, view| {
        let told = crate::ipc::PrivacyChanged(view.into());
        if let Err(err) = tauri_specta::Event::emit(&told, app) {
            tracing::warn!(%err, "privacy: the dock was not told");
        }
    });
    crate::language::start(app, |app, view| {
        let told = crate::ipc::LanguageChanged(view.into());
        if let Err(err) = tauri_specta::Event::emit(&told, app) {
            tracing::warn!(%err, "language: the pages were not told");
        }
    });
}

/// Starts Kaleo's own notifications, the bell's list and the toast. The
/// toast's window never takes the pointer: a sensor of its own takes it
/// on the toast only, and the toast's page is told what the pointer did.
#[cfg(windows)]
fn start_notifications(app: &tauri::AppHandle) {
    use crate::notifications::Told;
    let sensor = kaleo_core::win::sensor::PointerSensor::start(crate::notifications::pointer_input)
        .map_err(|err| {
            tracing::warn!(%err, "toast: no pointer sensor, so a toast can't be pressed");
        })
        .ok()
        .map(|sensor| Box::new(sensor) as Box<dyn kaleo_core::island::Sensor>);
    crate::notifications::start(
        app,
        |app, told| {
            let sent = match told {
                Told::Toast(note) => tauri_specta::Event::emit_to(
                    &crate::ipc::NotificationToast(note.map(Into::into)),
                    app,
                    crate::notifications::TOAST,
                ),
                Told::Input(input) => tauri_specta::Event::emit_to(
                    &crate::ipc::ToastInput(input.into()),
                    app,
                    crate::notifications::TOAST,
                ),
                // The Alarm widgets' core answers the alarm; it then says
                // which still ring (`notifications::alarms_ringing`).
                Told::Alarm { widget, snooze } => {
                    answer_alarm(app, widget, snooze);
                    Ok(())
                }
                // The Alarm widgets' core forgets the alarms that were
                // missed, and then says there are none.
                Told::MissedSeen => {
                    tracing::info!("alarms: the missed ones were dismissed from the toast");
                    crate::local::ring::seen();
                    Ok(())
                }
                Told::Widget => crate::ipc::notifications_changed(app),
                // The tray's bell shows it, and an open list asks again.
                Told::Bell(bell) => {
                    tauri_specta::Event::emit(&crate::ipc::NotificationBell(bell.into()), app)
                }
                Told::Action {
                    source: kaleo_core::notifications::Source::Trial,
                    action,
                    ..
                } => {
                    if !crate::scenes::answered(&action) && !crate::wallpapers::answered(&action) {
                        crate::license::answered(app, &action);
                    }
                    Ok(())
                }
                // A button of a moment's toast: "End Focus" or "Keep it on".
                Told::Action {
                    source: kaleo_core::notifications::Source::Moment,
                    action,
                    ..
                } => {
                    crate::moments::button(&action);
                    Ok(())
                }
                // Any other button: whoever posted it hears of it, nobody yet.
                Told::Action { .. } => Ok(()),
            };
            if let Err(err) = sent {
                tracing::warn!(%err, "notifications: a page was not told");
            }
        },
        Some(Box::new(kaleo_core::win::notifications::WindowsListener)),
        sensor,
    );
    crate::settings_write::say_if_not_kept();
}

/// Stop or Snooze in an alarm's toast. The Alarm widgets' core (lane 2,
/// `crate::local::ring::answer`) does it and then says which alarms still
/// ring. The log says which widget and which answer, never the alarm's
/// name or its time.
#[cfg(windows)]
fn answer_alarm(app: &tauri::AppHandle, widget: u32, snooze: bool) {
    let answer = if snooze { "snooze" } else { "stop" };
    tracing::info!(
        widget,
        answer,
        "alarms: an alarm was answered from the toast"
    );
    crate::local::ring::answer(app, widget, snooze);
}

/// Windows' web view was taken off the PC, or never came: the installer
/// gets it (`Section WebView2` in nsis/installer.nsi).
const NO_WEBVIEW2: &str = "Kaleo Dock needs WebView2 from Microsoft, and this PC doesn\u{2019}t \
    have it. Run the Kaleo Dock installer again while you\u{2019}re online: it gets it for you. \
    Your Windows taskbar is back.";

/// Kaleo could not start: without this the user who started it would see
/// nothing happen. One plain Windows message box (no web view, since that
/// is what failed) with OK, and the same in the log. It names WebView2 if
/// that is what the PC doesn't have, and what to do. The measurement
/// build, which runs with nobody there to press OK, only logs it.
fn say_it_could_not_start() {
    let why = if tauri::webview_version().is_err() {
        NO_WEBVIEW2
    } else {
        taskbar_guard::COULD_NOT_START
    };
    tracing::error!("{why}");
    #[cfg(all(windows, not(feature = "bench")))]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW,
        };
        use windows::core::{HSTRING, w};
        // SAFETY: plain strings that outlive the call; no owner window.
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(why),
                w!("Kaleo Dock"),
                // In front (KD-320): no window of ours is there to own it,
                // and a start by Windows or the installer may not be given
                // the foreground, so it stays above the others regardless.
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
            );
        }
    }
}

/// Starts Smart moments. A moment's words are one of Kaleo's own
/// notifications: its toast shows, and its buttons come back through the
/// toast's answer (`start_notifications`).
#[cfg(windows)]
fn start_moments(app: &tauri::AppHandle) {
    use kaleo_core::notifications::{Action, Source};
    crate::moments::start(app, |_, said| {
        let buttons = said
            .buttons
            .iter()
            .map(|button| Action {
                label: button.label.clone(),
                id: button.id.clone(),
            })
            .collect();
        crate::notifications::post(Source::Moment, &said.title, &said.body, buttons);
    });
}

/// The rest of the start, once the dock's web view may be built: the dock,
/// then what needs it.
fn start_dock(
    app: &tauri::AppHandle,
    taskbar: SharedTaskbar,
    dock_settings: DockSettings,
    watchdog: Option<watchdog::Starting>,
    signals: Option<Signals>,
) {
    #[cfg(feature = "bench")]
    crate::bench::hang_if_asked();
    let held = Arc::clone(&taskbar);
    if let Err(err) = dock::start(app, taskbar, dock_settings, watchdog) {
        // No dock, after two tries. Windows' taskbar must not be left
        // hidden behind nothing (one a killed copy left hidden, KD-065),
        // and a failed start is not a crash: the taskbar is restored before
        // the message, which waits for OK, then Kaleo ends the way a quit
        // does.
        error!(
            %err,
            "dock: its web view could not be made, twice; the taskbar is restored and Kaleo ends"
        );
        let restored = lock(&held).restore();
        info!(
            ?restored,
            "dock: the taskbar restored before saying Kaleo couldn't start"
        );
        // The start is over: the watchdog mustn't end this copy while its
        // message waits for OK, and then say it again.
        watchdog::settled();
        starting::over();
        say_it_could_not_start();
        app.exit(1);
        return;
    }
    startup::mark("setup_done");
    crate::shortcut::start(app);
    crate::scenes::start(app);
    crate::wallpapers::start(app, crate::scenes::on().into());
    crate::update::start(app);
    if let Some(signals) = signals {
        listen(app.clone(), signals);
    }
}

/// A file dragged over or dropped on one of the windows.
#[cfg(windows)]
fn on_drag(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::DragDrop(drag) = event else {
        return;
    };
    // Over the dock: a rest on a running app's icon brings its window
    // forward (`drag_hold.rs`). The drop itself is the File shelf's, below,
    // as before.
    if window.label() == dock::LABEL {
        crate::drag_hold::dragged(window.app_handle(), drag);
    }
    let tauri::DragDropEvent::Drop { paths, position } = drag else {
        return;
    };
    // Files dropped on the widgets: Pinned files takes them.
    if window.label() == crate::widgets::LABEL {
        crate::local::files::dropped(window.app_handle(), paths, position.x, position.y);
    }
    // And the File shelf, on the desktop or as a tile in the dock: the one
    // under the drop takes them.
    if window.label() == crate::widgets::LABEL || window.label() == dock::LABEL {
        crate::shelf::dropped(
            window.app_handle(),
            window.label(),
            paths,
            position.x,
            position.y,
        );
    }
}

/// The license keeps the dock off in this run, so the taskbar is never
/// hidden: the start is over as far as the watchdog goes.
fn without_a_dock(app: &tauri::AppHandle, start: crate::license::Start, signals: Option<Signals>) {
    watchdog::settled();
    starting::over();
    let handle = app.clone();
    verify_restore_later(move || {
        if start == crate::license::Start::Quiet {
            crate::license::end_quietly(&handle);
        }
    });
    // No Scenes either: one an ended run left up goes.
    crate::wallpapers::left_over();
    crate::update::started();
    if let Some(signals) = signals {
        listen(app.clone(), signals);
    }
}

fn build_and_run(
    taskbar: &SharedTaskbar,
    dock_settings: DockSettings,
    tray_icons: kaleo_core::tray_places::TrayPlaces,
    widgets: (
        kaleo_core::widgets::WidgetLayout,
        Vec<kaleo_core::widgets::TakenOut>,
    ),
    watchdog: Option<watchdog::Starting>,
    instance: InstanceLock,
    signals: Option<Signals>,
) -> tauri::Result<()> {
    let events = ipc::event_mounts();
    let setup_taskbar = Arc::clone(taskbar);
    let exit_taskbar = Arc::clone(taskbar);

    let app = tauri::Builder::default()
        // No raw input. tao registers the keyboard and mouse for raw input
        // unless told not to, and a process with raw keyboard input in
        // front keeps low-level keyboard hooks from running, ours included:
        // a Windows key's release then gets past the dock and opens Start.
        // Nothing here reads device events.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(ipc::handler())
        .manage(ipc::PlacementState::default())
        .manage(crate::memory::MemoryState::default())
        .on_window_event(|window, event| {
            // Alt+F4 on the dock must not close it: quit is in its menu.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == dock::LABEL
            {
                api.prevent_close();
            }
            #[cfg(windows)]
            on_drag(window, event);
        })
        .setup(move |app| {
            startup::mark("tauri_setup");
            // No WebView2 on the PC (taken off since the install): asked for
            // a web view, Tauri would first show its own box, with no owner
            // and maybe behind other windows, and wait for OK; the dock's
            // start then hangs until the watchdog ends it, and the user
            // reads only that Kaleo couldn't start (run 51767329297). So no
            // web view is asked for: the taskbar stays, and the user is told
            // what is missing and what to do, as when the dock can't be made.
            if tauri::webview_version().is_err() {
                error!("WebView2 isn't on this PC; no web view is asked for, and Kaleo ends");
                let restored = lock(&setup_taskbar).restore();
                info!(
                    ?restored,
                    "the taskbar restored before saying Kaleo couldn't start"
                );
                watchdog::settled();
                starting::over();
                say_it_could_not_start();
                // Ends the way a quit does, as in `start_dock`: an error
                // from here would be a panic in Tauri, not a plain end.
                app.handle().exit(1);
                return Ok(());
            }
            // Before any surface's window is made: the first drop target a
            // program registers is slow, and must not be the UI thread's.
            #[cfg(windows)]
            kaleo_core::win::drop_target::warm();
            #[cfg(windows)]
            log_raw_input();
            events.mount_events(app);
            crate::page_scale::start(app.handle());
            // Before the license window too, which asks what is solid.
            crate::popup_blur::start();
            let start = crate::license::start(app.handle());
            if start != crate::license::Start::Dock {
                without_a_dock(app.handle(), start, signals);
                return Ok(());
            }
            crate::apps::attach(app.handle());
            crate::preview::attach(app.handle());
            crate::memory::watch_windows(app.handle());
            crate::menu::attach(app.handle());
            crate::panel::attach(app.handle());
            crate::search::attach(app.handle());
            crate::edit::attach(app.handle());
            crate::icon_drag::attach(app.handle());
            crate::flyout::attach(app.handle());
            crate::switcher::attach(app.handle());
            crate::solid::start(app.handle());
            crate::tone::start(app.handle());
            crate::tray::start(app.handle(), dock_settings);
            crate::tray_icons::start(app.handle(), tray_icons);
            crate::keep_awake::attach(app.handle());
            crate::now_playing::attach(app.handle());
            crate::local::sleep::recover();
            crate::widgets::start(app.handle(), widgets.0, widgets.1);
            // Before the Island says whether it needs the calendar: on Off
            // it doesn't, not even once at the start (KD-433).
            crate::island_aside::set_mode(dock_settings.island);
            start_island(app.handle());
            start_notifications(app.handle());
            start_shelf(app.handle());
            start_tray_extras(app.handle());
            crate::calendar::start(app.handle());
            start_moments(app.handle());
            // The dock's web view waits for the early environment
            // (`preload`): built beside it, the UI thread would wait on
            // WebView2's lock for as long as the preload holds it.
            let handle = app.handle().clone();
            crate::preload::after_ready(app.handle(), move || {
                start_dock(&handle, setup_taskbar, dock_settings, watchdog, signals);
            });
            Ok(())
        })
        .build(tauri::generate_context!())?;

    // Left to the process's own end, the lock would live until Windows tore
    // the process down, after the web view (about 2 s on CI). It is released
    // by the exit's steps instead, on the main thread that owns it.
    EXIT_PARTS.with(|parts| {
        *parts.borrow_mut() = Some(ExitParts {
            taskbar: exit_taskbar,
            instance,
        });
    });
    app.run(move |handle, event| match event {
        RunEvent::ExitRequested { code, .. } => {
            EXIT_CODE.store(code.unwrap_or(0), std::sync::atomic::Ordering::SeqCst);
            crate::begin_exit();
        }
        RunEvent::Exit => {
            exit_steps(handle, "the event loop");
            end_after_the_steps(handle);
        }
        _ => {}
    });
    Ok(())
}

/// What the exit's steps need, kept on the UI thread until they run.
struct ExitParts {
    taskbar: SharedTaskbar,
    instance: InstanceLock,
}

thread_local! {
    static EXIT_PARTS: std::cell::RefCell<Option<ExitParts>> = const { std::cell::RefCell::new(None) };
}

/// Set once the exit's steps have begun, from either path.
static EXIT_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the exit's steps have begun.
pub fn exit_started() -> bool {
    EXIT_STARTED.load(std::sync::atomic::Ordering::SeqCst)
}

/// The exit's steps, on the UI thread, at most once: when the event loop
/// ends, or from the dock's window when the loop is held
/// (`dock::quit_now`). `from` names which. Returns whether they ran now.
pub fn exit_steps(handle: &tauri::AppHandle, from: &'static str) -> bool {
    let Some(parts) = EXIT_PARTS.with(|parts| parts.borrow_mut().take()) else {
        return false;
    };
    EXIT_STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    crate::begin_exit();
    // Each step is logged as it starts, so a quit that stalls names the
    // step it stalled in (the hang detector is off by now).
    info!(from, "exit: peek");
    // Peek is a topmost window over everything: it goes first.
    crate::preview::end_peek_now();
    info!("exit: the dock and its band");
    // From here no call into Explorer waits behind one already queued (a
    // hung Explorer): the band and the taskbar go back at once.
    kaleo_core::win::shell_calls::close();
    // The taskbar and the reserved band are handed back first, so a new
    // copy never sees our band or has its hide undone by us.
    dock::stop(handle);
    info!("exit: the taskbar");
    restore_at_the_end(&parts.taskbar);
    info!("exit: Do not disturb and the wallpaper");
    put_back_the_rest();
    info!("exit: settings");
    crate::settings_write::finish();
    drop(parts.instance);
    info!("stopped; a new copy can start");
    // The popups' glass goes now, on this thread while it still runs; left
    // to the process's own end, Windows failed fast in dcomp.dll and the
    // Quit read as a crash (`backdrop::release`).
    kaleo_core::win::backdrop::release();
    #[cfg(feature = "bench")]
    crate::bench::release();
    crate::logging::flush(LAST_LINES_WITHIN);
    true
}

/// The code the app was asked to exit with (`AppHandle::exit`); 0 for a quit.
static EXIT_CODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Ends the process once the exit's steps are done and its last lines are
/// written (KD-648). Everything Kaleo changed is back by now, so nothing is
/// left for the process to do.
///
/// Tauri would end it with `exit`, and Windows then drops what this thread
/// keeps (`thread_local!`) from inside `ExitProcess`, with the other threads
/// already gone. A window or a visual let go of there calls into parts of
/// Windows that are half taken down: the popups' shadows went through a hook
/// of the touch keyboard and the Quit ended with 0xc000041d, as the popups'
/// glass (0xe0464645 in dcomp.dll) and the bench surface (GDI32) had before.
/// Windows takes a process's windows away by itself.
fn end_after_the_steps(handle: &tauri::AppHandle) {
    // Tauri's own clean-up, which it does after this event: the windows are
    // hidden and its resources let go.
    handle.cleanup_before_exit();
    crate::logging::flush(LAST_LINES_WITHIN);
    crate::end_process(
        EXIT_CODE
            .load(std::sync::atomic::Ordering::SeqCst)
            .cast_unsigned(),
    );
}

/// How long the end of the app waits for Do not disturb and a Scene's
/// wallpaper to be put back, both together. Each also stops waiting at 2 s
/// by itself; what isn't done by then, its helper and the watchdog finish.
const REST_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Puts back what else Kaleo changed on its own, once the taskbar is back:
/// Do Not Disturb (Kaleo's own change undone, a switch by hand kept) and a
/// Scene's wallpaper, side by side, so a slow Windows costs 2 s, not 4.
/// Neither needs this thread: Do not disturb has its helper, the wallpaper
/// its own thread. Waits at most [`REST_WAIT`].
fn put_back_the_rest() {
    let (done, finished) = std::sync::mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("put-back".into())
        .spawn(move || {
            std::thread::scope(|both| {
                both.spawn(|| crate::quiet::restore("exit"));
                both.spawn(|| crate::wallpapers::put_back(REST_WAIT));
            });
            let _ = done.send(());
        });
    if let Err(err) = spawned {
        warn!(%err, "exit: Do not disturb and the wallpaper are left to the watchdog");
        return;
    }
    if finished.recv_timeout(REST_WAIT).is_err() {
        warn!("exit: Do not disturb or the wallpaper is slow; the watchdog finishes it");
    }
}

/// Listens for `kaleo-dock.exe --quit` (and the uninstaller) and for a
/// second launch. The thread sleeps in the kernel until one arrives.
fn listen(app: tauri::AppHandle, signals: Signals) {
    let spawned = std::thread::Builder::new()
        .name("instance-signals".into())
        .spawn(move || {
            loop {
                match instance::wait_any(&[&signals.quit, &signals.show]) {
                    Some(0) => {
                        info!("quit requested");
                        crate::quit(&app);
                        return;
                    }
                    Some(_) => {
                        if crate::exiting() {
                            continue;
                        }
                        info!("second launch; showing the dock");
                        signals.shown.set();
                        ipc::pulse(&app);
                        crate::license::started_again(&app);
                    }
                    None => {
                        warn!(
                            "waiting for signals failed; --quit and a second launch go unanswered"
                        );
                        return;
                    }
                }
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "signal listener did not start");
    }
}
