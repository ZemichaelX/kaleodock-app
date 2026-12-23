//! Windows' "Transparency effects" (Settings > Personalization > Colors).
//! Off: every surface (the dock, its tiles, the popups, a dragged app) is
//! drawn solid in surface/cover, and the popups lose Windows' blur behind
//! them. On: the Clear glass, with the tone rule and glass/guard as before.
//!
//! Also solid, whatever the setting, where no graphics adapter draws
//! Windows' blur (KD-071, `kaleo_core::adapters`): there the blur comes out
//! black, and a Light menu would be dark text on near-black. That is asked
//! once, at start.
//!
//! Read once at start, then again only when Windows broadcasts a settings
//! change, which is how the switch arrives (`WM_SETTINGCHANGE`, which the
//! dock already hears for the tone). No thread, no timer, no polling: at
//! idle this costs nothing. A change goes to every page at once
//! (`SolidChanged`), so what is on screen switches without a restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use kaleo_core::win::theme;
use tauri::AppHandle;
use tracing::{info, warn};

/// What the pages were last told.
static SOLID: AtomicBool = AtomicBool::new(false);
/// No graphics adapter here draws the blur: solid whatever the setting.
static NO_BLUR: AtomicBool = AtomicBool::new(false);

/// Reads the setting, and whether the blur can be drawn here, before the
/// first page starts.
pub fn start() {
    let started = Instant::now();
    let drawn = blur_drawn();
    let ms = started.elapsed().as_millis();
    match drawn {
        Some(true) => info!(ms, "graphics: an adapter here draws the blur"),
        Some(false) => info!(
            ms,
            "graphics: no adapter here draws the blur (only Microsoft's basic ones); surfaces solid"
        ),
        None => warn!(
            ms,
            "graphics: Windows didn't list the adapters; the blur is taken as drawn"
        ),
    }
    NO_BLUR.store(drawn == Some(false), Ordering::SeqCst);
    let solid = wanted();
    SOLID.store(solid, Ordering::SeqCst);
    info!(solid, "transparency effects: {}", describe(solid));
}

/// Whether surfaces are solid now: transparency effects off, or no blur.
fn wanted() -> bool {
    !theme::transparency_on() || NO_BLUR.load(Ordering::SeqCst)
}

/// Whether the blur can be drawn here. With `KALEO_BLUR=off` (screenshots
/// on a PC with no GPU, `dock::blur_off_asked`) the glass stays, without
/// the blur, so CI still tests the glass and the switch to solid.
fn blur_drawn() -> Option<bool> {
    if crate::dock::blur_off_asked() {
        info!("graphics: KALEO_BLUR=off, glass without the blur");
        return Some(true);
    }
    theme::blur_drawn()
}

/// Windows' transparency effects are off: surfaces are solid.
pub fn is_solid() -> bool {
    SOLID.load(Ordering::SeqCst)
}

/// Windows changed a setting: if it was transparency effects, every page
/// and the popups' window follow. Main thread.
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

fn describe(solid: bool) -> &'static str {
    match (solid, NO_BLUR.load(Ordering::SeqCst)) {
        (false, _) => "on, surfaces glass",
        (true, false) => "off, surfaces solid",
        (true, true) => "surfaces solid, as no adapter here draws the blur",
    }
}
