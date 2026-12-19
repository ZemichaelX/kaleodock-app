//! Warm screen: Kaleo's own warm tint over the whole screen. It is never
//! called Night light: Windows' Night light has no API, so this is a separate
//! tint through the Magnification API's full-screen colour effect
//! (docs/research-system-features.md).
//!
//! The effect belongs to our process. When the process ends, by any route
//! (quit, crash, kill), Windows drops it, so there is nothing to put back.
//! Owned by the tray thread; nothing is loaded until it is first turned on.

use tracing::{info, warn};
use windows::Win32::UI::Magnification::{
    MAGCOLOREFFECT, MagInitialize, MagSetFullscreenColorEffect, MagUninitialize,
};

/// Red kept, green to 85%, blue to 60%: the tint tested in the research.
static WARM: MAGCOLOREFFECT = MAGCOLOREFFECT {
    transform: [
        1.0, 0.0, 0.0, 0.0, 0.0, //
        0.0, 0.85, 0.0, 0.0, 0.0, //
        0.0, 0.0, 0.6, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 0.0, 1.0,
    ],
};

static IDENTITY: MAGCOLOREFFECT = MAGCOLOREFFECT {
    transform: [
        1.0, 0.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 0.0, 1.0,
    ],
};

/// The tint's state.
#[derive(Debug, Default)]
pub struct Warm {
    on: bool,
}

impl Warm {
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Turns the tint on or off. Returns false when Windows refused (another
    /// program holds the screen's colour effect, such as Magnifier); the
    /// tile then stays as it was.
    pub fn set(&mut self, on: bool) -> bool {
        if on == self.on {
            return true;
        }
        let done = if on { tint() } else { clear() };
        if done {
            self.on = on;
        }
        info!(on, done, "warm screen: switched");
        done
    }
}

fn tint() -> bool {
    // SAFETY: loads the magnifier runtime for this process; paired with
    // `MagUninitialize` in `clear`.
    if !unsafe { MagInitialize() }.as_bool() {
        warn!("warm screen: the magnifier runtime did not start");
        return false;
    }
    // SAFETY: a valid 5 x 5 matrix that outlives the call.
    if unsafe { MagSetFullscreenColorEffect(&raw const WARM) }.as_bool() {
        true
    } else {
        warn!("warm screen: Windows refused the colour effect");
        // SAFETY: undoes the `MagInitialize` above.
        let _ = unsafe { MagUninitialize() };
        false
    }
}

fn clear() -> bool {
    // SAFETY: a valid 5 x 5 matrix that outlives the call.
    let cleared = unsafe { MagSetFullscreenColorEffect(&raw const IDENTITY) }.as_bool();
    // SAFETY: pairs with the `MagInitialize` in `tint`. Ending the runtime
    // drops the effect too, so either one is enough.
    let ended = unsafe { MagUninitialize() }.as_bool();
    cleared || ended
}
