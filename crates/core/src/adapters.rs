//! Whether this machine can draw Windows' blur behind a window (KD-071).
//!
//! The popups' glass is a translucent fill over that blur. Where no
//! graphics adapter draws it, as in a virtual machine or a CI runner with
//! no GPU, Windows draws it black, and a Light menu becomes dark text on
//! near-black. There, every surface is drawn solid instead, as with
//! transparency effects off (`src-tauri/src/solid.rs`).
//!
//! Such a machine lists only Microsoft's own adapters: the software one
//! (WARP, "Microsoft Basic Render Driver") or the basic display driver.
//! Any other adapter is a real GPU, passed through to a virtual machine or
//! not. Read once at start: adapters don't come and go with the session.

/// Microsoft's PCI vendor id: its basic display, basic render and remote
/// display adapters.
pub const MICROSOFT_VENDOR: u32 = 0x1414;

/// One adapter Windows lists, as far as this rule looks at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub vendor: u32,
    /// Windows marks it as software (`DXGI_ADAPTER_FLAG_SOFTWARE`).
    pub software: bool,
}

/// Whether one of `adapters` draws the blur: a hardware adapter that
/// isn't one of Microsoft's basic ones.
#[must_use]
pub fn draw_blur(adapters: impl IntoIterator<Item = Adapter>) -> bool {
    adapters
        .into_iter()
        .any(|adapter| !adapter.software && adapter.vendor != MICROSOFT_VENDOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WARP: Adapter = Adapter {
        vendor: MICROSOFT_VENDOR,
        software: true,
    };
    const BASIC_DISPLAY: Adapter = Adapter {
        vendor: MICROSOFT_VENDOR,
        software: false,
    };
    const INTEL: Adapter = Adapter {
        vendor: 0x8086,
        software: false,
    };

    #[test]
    fn a_runner_with_only_microsofts_adapters_draws_no_blur() {
        assert!(!draw_blur([BASIC_DISPLAY, WARP]));
        assert!(!draw_blur([WARP]));
        assert!(!draw_blur([]));
    }

    #[test]
    fn a_real_gpu_draws_it_whatever_else_is_listed() {
        assert!(draw_blur([INTEL, WARP]));
        assert!(draw_blur([WARP, INTEL]));
        // A GPU passed through to a virtual machine.
        assert!(draw_blur([
            BASIC_DISPLAY,
            Adapter {
                vendor: 0x10DE,
                software: false
            }
        ]));
    }

    #[test]
    fn a_software_adapter_of_any_maker_draws_none() {
        assert!(!draw_blur([Adapter {
            vendor: 0x8086,
            software: true
        }]));
    }
}
