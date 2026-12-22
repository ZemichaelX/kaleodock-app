//! Warm screen: Kaleo's own warm tint over the whole screen. It is never
//! called Night light: Windows' Night light has no API, so this is a separate
//! tint through the Magnification API's full-screen colour effect
//! (docs/research-system-features.md).
//!
//! The effect belongs to our process. When the process ends, by any route
//! (quit, crash, kill), Windows drops it, so there is nothing to put back.
//! Owned by the tray thread; nothing is loaded until it is first turned on.

use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{info, warn};
use windows::Win32::UI::Magnification::{
    MAGCOLOREFFECT, MagInitialize, MagSetFullscreenColorEffect, MagUninitialize,
};

/// The strength until a widget sets another: red kept, green to 85%, blue
/// to 60%, the tint tested in the research.
const TESTED: u8 = 40;

/// The tint at a strength of 0 to 100. The strongest keeps a tenth of the
/// blue, so blue on black can still be read.
fn warmth(percent: u8) -> MAGCOLOREFFECT {
    let strength = f32::from(percent.min(100)) / 100.0;
    let green = 1.0 - 0.375 * strength;
    let blue = (1.0 - strength).max(0.1);
    MAGCOLOREFFECT {
        transform: [
            1.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, green, 0.0, 0.0, 0.0, //
            0.0, 0.0, blue, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

static IDENTITY: MAGCOLOREFFECT = MAGCOLOREFFECT {
    transform: [
        1.0, 0.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 0.0, 1.0,
    ],
};

/// Whether it is on, for a reader on another thread.
static ON: AtomicBool = AtomicBool::new(false);

/// Whether the tint is on now.
pub fn on_now() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The tint's state.
#[derive(Debug)]
pub struct Warm {
    on: bool,
    strength: u8,
}

impl Default for Warm {
    fn default() -> Self {
        Self {
            on: false,
            strength: TESTED,
        }
    }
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
        let done = if on { tint(self.strength) } else { clear() };
        if done {
            self.on = on;
            ON.store(on, Ordering::Relaxed);
        }
        info!(on, done, "warm screen: switched");
        done
    }

    /// How warm it is, at once if it is on.
    pub fn set_strength(&mut self, percent: u8) {
        self.strength = percent.min(100);
        if self.on && !show(&warmth(self.strength)) {
            warn!("warm screen: Windows refused the new strength");
        }
    }
}

fn show(effect: &MAGCOLOREFFECT) -> bool {
    // SAFETY: a valid 5 x 5 matrix that outlives the call.
    unsafe { MagSetFullscreenColorEffect(std::ptr::from_ref(effect)) }.as_bool()
}

fn tint(strength: u8) -> bool {
    // SAFETY: loads the magnifier runtime for this process; paired with
    // `MagUninitialize` in `clear`.
    if !unsafe { MagInitialize() }.as_bool() {
        warn!("warm screen: the magnifier runtime did not start");
        return false;
    }
    if show(&warmth(strength)) {
        true
    } else {
        warn!("warm screen: Windows refused the colour effect");
        // SAFETY: undoes the `MagInitialize` above.
        let _ = unsafe { MagUninitialize() };
        false
    }
}

fn clear() -> bool {
    let cleared = show(&IDENTITY);
    // SAFETY: pairs with the `MagInitialize` in `tint`. Ending the runtime
    // drops the effect too, so either one is enough.
    let ended = unsafe { MagUninitialize() }.as_bool();
    cleared || ended
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Green and blue at a strength.
    fn kept(percent: u8) -> (f32, f32) {
        let effect = warmth(percent);
        (effect.transform[6], effect.transform[12])
    }

    fn close((green, blue): (f32, f32), to: (f32, f32)) -> bool {
        (green - to.0).abs() < 1e-4 && (blue - to.1).abs() < 1e-4
    }

    #[test]
    fn the_default_is_the_tint_there_always_was() {
        assert_eq!(Warm::default().strength, 40);
        assert!(close(kept(40), (0.85, 0.6)));
    }

    #[test]
    fn from_no_tint_to_one_that_keeps_some_blue() {
        assert!(close(kept(0), (1.0, 1.0)));
        assert!(close(kept(100), (0.625, 0.1)));
        assert!(close(kept(255), kept(100)));
    }
}
