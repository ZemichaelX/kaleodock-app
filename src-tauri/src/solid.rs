//! Whether the surfaces are solid: Windows' "Transparency effects" (Settings >
//! Personalization > Colors) are off, or the user's glass is Solid.
//! Solid: every surface (the dock, its tiles, the popups, a dragged app) is
//! drawn solid in surface/cover, and the popups lose Windows' blur behind
//! them. Not: the user's glass, with the tone rule and glass/guard as before.
//!
//! Read once at start, then again only when Windows broadcasts a settings
//! change, which is how the switch arrives (`WM_SETTINGCHANGE`, which the
//! dock already hears for the tone). No thread, no timer, no polling: at
//! idle this costs nothing. A change goes to every page at once
//! (`SolidChanged`), so what is on screen switches without a restart.

use std::sync::atomic::{AtomicBool, Ordering};

use kaleo_core::glass::GlassStyle;
use kaleo_core::win::theme;
use tauri::AppHandle;
use tracing::info;

/// What the pages were last told.
static SOLID: AtomicBool = AtomicBool::new(false);

/// What the surfaces should be now, by Windows' setting and the user's.
pub fn wanted() -> bool {
    !theme::transparency_on() || crate::glass::settings().style == GlassStyle::Solid
}

/// Reads the settings before the first page starts.
pub fn start() {
    let solid = wanted();
    SOLID.store(solid, Ordering::SeqCst);
    info!(solid, "transparency effects: {}", describe(solid));
}

/// Surfaces are solid, as the pages were last told.
pub fn is_solid() -> bool {
    SOLID.load(Ordering::SeqCst)
}

/// Windows changed a setting, or the user picked another glass: if the
/// surfaces turn solid or back, every page and the popups' window follow.
/// Main thread.
pub fn settings_changed(app: &AppHandle) {
    let solid = wanted();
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

/// The design checks read these words. The user's own Solid counts as off.
fn describe(solid: bool) -> &'static str {
    if solid {
        "off, surfaces solid"
    } else {
        "on, surfaces glass"
    }
}
