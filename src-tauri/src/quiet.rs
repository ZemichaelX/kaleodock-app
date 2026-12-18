//! Do Not Disturb from the Control Center (decisions in
//! docs/research-system-features.md).
//!
//! Windows' own setting is switched through `taskbar_guard::quiet`, which
//! journals the user's profile before the first change. Every exit puts it
//! back: quit and the panic hook here, crash and kill in the watchdog, the
//! sign-in safety net and the uninstaller through `kaleo-watchdog --restore`,
//! and the next start for anything they all missed.
//!
//! The route is undocumented, so it is checked at start-up. Where it is
//! missing the tile switches Kaleo-only quiet instead, says so, and links to
//! Windows' own setting.
//!
//! Lives on the tray thread (COM, MTA). A small thread sleeps on Windows'
//! saved setting and wakes the tray thread when it changes, so a switch made
//! in Windows shows at once without polling.

use kaleo_core::tray::Wake;
use taskbar_guard::quiet::{QuietError, QuietHours};
use taskbar_guard::windows::quiet::{QuietKey, ShellQuietHours};
use taskbar_guard::{QuietGuard, QuietRestore, QuietStore, paths};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

use crate::ipc::QuietView;

fn guard() -> QuietGuard<ShellQuietHours> {
    QuietGuard::new(ShellQuietHours, QuietStore::in_dir(&paths::data_dir()))
}

/// Do Not Disturb's state, owned by the tray thread.
pub struct Quiet {
    /// Windows' own setting can be read and switched.
    windows: bool,
    /// Windows' setting as last read, or Kaleo-only quiet.
    on: bool,
    /// Wakes the tray thread when Windows' setting changes.
    changed: Wake,
    watching: bool,
}

impl Quiet {
    /// Puts back a setting an earlier run left changed (its watchdog may not
    /// have run), checks the route and starts watching Windows' setting.
    /// Call on a thread with COM initialised.
    pub fn start(changed: Wake) -> Self {
        log_restore("start-up", guard().restore());
        let read = guard().is_on();
        if let Err(err) = &read {
            warn!(%err, "quiet: Windows' Do Not Disturb can't be switched here; Kaleo-only quiet");
        }
        let mut quiet = Self {
            windows: read.is_ok(),
            on: read.unwrap_or(false),
            changed,
            watching: false,
        };
        info!(windows = quiet.windows, on = quiet.on, "quiet: ready");
        quiet.watch();
        quiet
    }

    pub fn view(&self) -> QuietView {
        QuietView {
            on: self.on,
            windows: self.windows,
        }
    }

    /// Reads Windows' setting again: it changed, or the Control Center
    /// opened (Windows may only now have saved it for the first time).
    pub fn reread(&mut self) {
        if !self.windows {
            return;
        }
        match ShellQuietHours.profile() {
            Ok(profile) => self.on = taskbar_guard::quiet::is_quiet(&profile),
            Err(err) => warn!(%err, "quiet: could not read Windows' Do Not Disturb"),
        }
        self.watch();
    }

    /// The tile: switches Windows' Do Not Disturb, or Kaleo-only quiet.
    /// Returns false when Windows refused, so its own page opens instead.
    pub fn set(&mut self, on: bool) -> bool {
        if !self.windows {
            self.on = on;
            info!(on, "quiet: Kaleo-only quiet switched");
            return true;
        }
        let result = guard().set(on);
        self.reread();
        match result {
            Ok(()) => {
                info!(on, "quiet: Do Not Disturb switched");
                true
            }
            Err(err) => {
                warn!(on, %err, "quiet: Do Not Disturb not switched");
                false
            }
        }
    }

    /// Starts the watcher once Windows has a saved setting to watch.
    fn watch(&mut self) {
        if self.watching || !self.windows {
            return;
        }
        let Some(key) = QuietKey::open() else {
            // Windows saves it the first time it is switched; until then
            // each Control Center open reads it again.
            return;
        };
        let changed = self.changed.clone();
        let spawned = std::thread::Builder::new()
            .name("quiet-watch".into())
            .spawn(move || watch_key(&key, &changed));
        match spawned {
            Ok(_) => self.watching = true,
            Err(err) => {
                warn!(%err, "quiet: no watcher; changes made in Windows show at the next open");
            }
        }
    }
}

/// Sleeps until Windows' saved setting changes, then wakes the tray thread.
/// Runs for the life of the process; it never polls.
fn watch_key(key: &QuietKey, changed: &Wake) {
    // SAFETY: an unnamed auto-reset event, closed below.
    let event = match unsafe { CreateEventW(None, false, false, None) } {
        Ok(event) => event,
        Err(err) => {
            warn!(%err, "quiet: no event for the watcher");
            return;
        }
    };
    loop {
        if let Err(err) = key.notify(event) {
            warn!(%err, "quiet: Windows stopped reporting changes");
            break;
        }
        // SAFETY: a live event handle owned by this thread.
        if unsafe { WaitForSingleObject(event, INFINITE) } != WAIT_OBJECT_0 {
            break;
        }
        changed();
    }
    // SAFETY: the event was created above and is closed once.
    let _ = unsafe { CloseHandle(event) };
}

/// Puts the user's own Do Not Disturb setting back if Kaleo changed it. For
/// quit and the panic hook; any thread.
pub fn restore(why: &str) {
    // SAFETY: COM for this thread before the quiet-hours object is made. A
    // thread already in another apartment keeps it, and the call still works.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    log_restore(why, guard().restore());
}

fn log_restore(why: &str, restored: Result<QuietRestore, QuietError>) {
    match restored {
        Ok(QuietRestore::Nothing) => {}
        Ok(done) => info!(
            why,
            ?done,
            "quiet: the user's Do Not Disturb setting is back"
        ),
        // The journal stays for the watchdog or the next start.
        Err(err) => warn!(why, %err, "quiet: could not put Do Not Disturb back"),
    }
}
