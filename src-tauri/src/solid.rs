//! Windows' "Transparency effects" (Settings > Personalization > Colors).
//! Off: every surface (the dock, its tiles, the popups, a dragged app) is
//! drawn solid in surface/cover, and the popups lose Windows' blur behind
//! them. On: the Clear glass, with the tone rule and glass/guard as before.
//!
//! Read once at start, then again only when Windows broadcasts a settings
//! change, which is how the switch arrives (`WM_SETTINGCHANGE`, which the
//! dock already hears for the tone). No thread, no timer, no polling: at
//! idle this costs nothing. A change goes to every page at once
//! (`SolidChanged`), so what is on screen switches without a restart.

use std::sync::atomic::{AtomicBool, Ordering};

use kaleo_core::win::theme;
use tauri::AppHandle;
use tracing::info;

/// What the pages were last told.
static SOLID: AtomicBool = AtomicBool::new(false);

/// Reads the setting before the first page starts.
pub fn start() {
    let solid = !theme::transparency_on();
    SOLID.store(solid, Ordering::SeqCst);
    info!(solid, "transparency effects: {}", describe(solid));
}

/// Windows' transparency effects are off: surfaces are solid.
pub fn is_solid() -> bool {
    SOLID.load(Ordering::SeqCst)
}

/// Windows changed a setting: if it was transparency effects, every page
/// and the popups' window follow. Main thread.
pub fn settings_changed(app: &AppHandle) {
    let solid = !theme::transparency_on();
    if SOLID.swap(solid, Ordering::SeqCst) == solid {
        return;
    }
    info!(solid, "transparency effects changed: {}", describe(solid));
    crate::ipc::solid_changed(app, solid);
    crate::popups::effects_changed();
    if solid {
        // What is open turns solid in place and takes the dock's tone, as
        // anything opened from now on does (`tone::look_behind`). Back on,
        // it keeps that look until it closes: read again, the screen
        // behind it would be itself.
        let look = crate::ipc::GlassLook {
            dark: crate::tone::current().is_dark(),
            guard: false,
        };
        crate::menu::retone(look);
        crate::preview::retone(look);
        crate::flyout::retone(look);
    }
}

fn describe(solid: bool) -> &'static str {
    if solid {
        "off, surfaces solid"
    } else {
        "on, surfaces glass"
    }
}
