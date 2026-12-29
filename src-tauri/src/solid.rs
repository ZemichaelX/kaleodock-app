//! Whether the surfaces are solid: Windows' "Transparency effects" (Settings >
//! Personalization > Colors) are off, or the user's glass is Solid.
//! Solid: every surface (the dock, its tiles, the popups, a dragged app) is
//! drawn solid in surface/cover, and the popups lose Windows' blur behind
//! them. Not: the user's glass, with the tone rule and glass/guard as before.
//!
//! Also solid, whatever the setting, where no graphics adapter draws
//! Windows' blur (KD-071, `kaleo_core::adapters`): there the blur comes out
//! black, and a Light menu would be dark text on near-black. That is asked
//! once, at start.
//!
//! And while energy saver is on (KD-214), as Windows does with its own
//! see-through surfaces: the blur behind ours may come out black then, which
//! is just as unreadable.
//!
//! Read once at start, then again only when Windows broadcasts a settings
//! change, which is how the switch arrives (`WM_SETTINGCHANGE`, which the
//! dock already hears for the tone), or says that energy saver went on or
//! off. No thread, no timer, no polling: at idle this costs nothing. A change goes to every page at once
//! (`SolidChanged`), so what is on screen switches without a restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use kaleo_core::glass::{SolidFor, solid_for};
use kaleo_core::win::power::{self, PowerWatch};
use kaleo_core::win::theme;
use tauri::AppHandle;
use tracing::{info, warn};

use crate::ipc::GlassLook;

/// What the pages were last told.
static SOLID: AtomicBool = AtomicBool::new(false);
/// No graphics adapter here draws the blur: solid whatever the setting.
static NO_BLUR: AtomicBool = AtomicBool::new(false);
/// Hears energy saver for as long as the app runs.
static SAVER: Mutex<Option<PowerWatch>> = Mutex::new(None);

/// Reads the settings, and whether the blur can be drawn here, before the
/// first page starts.
pub fn start(app: &AppHandle) {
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
    let why = why();
    SOLID.store(why.is_some(), Ordering::SeqCst);
    info!(
        solid = why.is_some(),
        "transparency effects: {}",
        describe(why)
    );
    // After the first look: Windows calls straight after registering, and
    // only then says 24H2's levels.
    let app = app.clone();
    let watch = PowerWatch::battery_saver(Arc::new(move || saver_changed(&app)));
    *SAVER.lock().unwrap_or_else(PoisonError::into_inner) = Some(watch);
}

/// What the surfaces should be now: solid with transparency effects off,
/// while energy saver is on, with the user's glass Solid, or where the blur
/// can't be drawn.
pub fn wanted() -> bool {
    why().is_some()
}

fn why() -> Option<SolidFor> {
    solid_for(
        crate::glass::settings().style,
        theme::transparency_on(),
        power::battery_saver(),
        !NO_BLUR.load(Ordering::SeqCst),
    )
}

/// Energy saver went on or off, or Windows says again what it is. On any
/// thread.
pub fn saver_changed(app: &AppHandle) {
    let to = app.clone();
    let told = app.run_on_main_thread(move || {
        if wanted() != is_solid() {
            settings_changed(&to);
            crate::tone::settings_changed();
        }
        crate::settings_window::windows_changed();
    });
    if let Err(err) = told {
        warn!(%err, "energy saver: the surfaces don't follow");
    }
}

/// Whether the blur can be drawn here. With `KALEO_BLUR=off` (screenshots
/// on a PC with no GPU, `dock::blur_off_asked`) the glass stays, without
/// the blur, so CI still tests the glass and the switch to solid.
fn blur_drawn() -> Option<bool> {
    if crate::dock::blur_off_asked() {
        info!("graphics: KALEO_BLUR=off, glass without the blur");
        return Some(true);
    }
    // The test build only: glass, blur and all, whatever the adapters.
    #[cfg(all(windows, feature = "bench"))]
    if crate::bench::glass_anyway() {
        info!("graphics: the test build is asked for glass anyway");
        return Some(true);
    }
    theme::blur_drawn()
}

/// Surfaces are solid, as the pages were last told.
pub fn is_solid() -> bool {
    SOLID.load(Ordering::SeqCst)
}

/// What the pages draw solid now.
pub fn now() -> crate::ipc::Solid {
    let everywhere = is_solid();
    crate::ipc::Solid {
        everywhere,
        windows: everywhere || crate::popup_blur::stays_black(),
    }
}

/// Windows changed a setting or its energy saver, or the user picked another
/// glass: if the
/// surfaces turn solid or back, every page and the popups' window follow.
/// Main thread.
pub fn settings_changed(app: &AppHandle) {
    let why = why();
    let solid = why.is_some();
    if SOLID.swap(solid, Ordering::SeqCst) == solid {
        return;
    }
    info!(solid, "transparency effects changed: {}", describe(why));
    crate::ipc::solid_changed(app, now());
    crate::desktop_names::ask(app);
    crate::popups::effects_changed();
    crate::dock::blur_changed(app);
    // What is open turns solid in place and takes the dock's tone, as
    // anything opened from now on does (`tone::look_behind`).
    let look = crate::tone::OpensFrom::Dock.bare();
    let switcher = crate::switcher::FROM.bare();
    if solid {
        crate::menu::retone(look);
        crate::preview::retone(look);
        crate::flyout::retone(look);
        crate::switcher::retone(switcher);
    } else {
        // Back to glass it stays solid until it closes, by its guard: its
        // look was picked for a solid surface, so over a dark window a Light
        // card would be dark text on dark glass (KD-660), and read again,
        // the screen behind it would be itself. A panel too: Control
        // Center's own Battery saver tile gets here.
        let whole = |look: GlassLook| GlassLook { guard: 100, ..look };
        crate::menu::retone(whole(look));
        crate::panel::retone(whole(look));
        crate::preview::retone(whole(look));
        crate::flyout::retone(whole(look));
        crate::switcher::retone(whole(switcher));
    }
}

/// The design checks read these words. The user's own Solid counts as off.
fn describe(why: Option<SolidFor>) -> &'static str {
    match why {
        None => "on, surfaces glass",
        Some(SolidFor::Chosen) => "off, surfaces solid",
        Some(SolidFor::EnergySaver) => "energy saver on, surfaces solid",
        Some(SolidFor::NoBlur) => "surfaces solid, as no adapter here draws the blur",
    }
}
