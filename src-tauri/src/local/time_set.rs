//! The PC's clock or its time zone was set: a flight, the user, or Windows
//! by itself. Windows says so to every window at once, and the dock's window
//! hands it on here, the one place that tells what waits for a local time.
//!
//! What is planned as a moment is planned again: the alarms, the morning Do
//! not disturb ends, the Scenes' and the Smart moments' hours. The calendar
//! is read again, since an all-day event is a day of the zone it was read
//! in. The pages hear of it last, and plan and draw anew
//! (src/zone/zone.ts).

use std::sync::{Mutex, PoisonError};

use kaleo_core::win::clock;
use tauri::AppHandle;
use tracing::info;

/// The zone last seen, as [`clock::zone`] has it.
static ZONE: Mutex<Option<(Vec<u16>, bool)>> = Mutex::new(None);

/// Whether the zone is another one than at the last look. The first look
/// only sees.
fn changed() -> bool {
    let now = Some(clock::zone());
    let mut zone = ZONE.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = zone.is_some() && *zone != now;
    *zone = now;
    changed
}

/// The app starts in the zone the PC is in.
pub fn start() {
    changed();
}

/// Windows said that the clock or the zone was set.
pub fn heard(app: &AppHandle) {
    tell(app, changed());
}

/// Windows said that something changed, or the PC woke: it may be the zone,
/// which not every program that sets it says as it should.
pub fn look(app: &AppHandle) {
    if changed() {
        tell(app, true);
    }
}

fn tell(app: &AppHandle, zone: bool) {
    info!(zone, "the PC's clock or its time zone was set");
    super::ring::time_set();
    super::quiet_until::time_set();
    crate::scenes::time_set();
    crate::moments::woke();
    crate::island_aside::look_again();
    if zone {
        crate::calendar::zone_changed();
    }
    crate::ipc::time_set(app);
}
