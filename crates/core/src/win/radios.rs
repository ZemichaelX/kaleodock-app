//! The Wi-Fi and Bluetooth radios (`Windows.Devices.Radios`): their state,
//! a wake when one changes, and switching them. This is the public API
//! Windows' own quick settings use for these two tiles; it needs no admin
//! rights, only "Let apps control device radios" left on in Privacy.
//!
//! Windows calls back on its own threads; the callbacks only call their
//! [`Wake`]. Dropped: no more callbacks.

use windows::Devices::Radios::{
    Radio, RadioAccessStatus, RadioKind as WinKind, RadioState as WinState,
};
use windows::Foundation::TypedEventHandler;
use windows::core::{IInspectable, Result};

use crate::control::{RadioKind, RadioState, combined};
use crate::tray::Wake;

/// The PC's Wi-Fi and Bluetooth radios with their watches.
pub struct Radios {
    radios: Vec<Watched>,
    /// Windows lets this app switch radios.
    allowed: bool,
}

struct Watched {
    radio: Radio,
    kind: RadioKind,
    token: Option<i64>,
}

impl Drop for Watched {
    fn drop(&mut self) {
        if let Some(token) = self.token {
            let _ = self.radio.RemoveStateChanged(token);
        }
    }
}

impl Radios {
    /// Lists the radios and watches each. Blocks while Windows answers
    /// (a few milliseconds): call it on the tray thread.
    pub fn new(wake: &Wake) -> Result<Self> {
        let access = Radio::RequestAccessAsync()?.join()?;
        let allowed = access == RadioAccessStatus::Allowed;
        if !allowed {
            tracing::info!(?access, "radios: Windows doesn't let apps switch radios");
        }
        let mut radios = Vec::new();
        for radio in Radio::GetRadiosAsync()?.join()? {
            let kind = match radio.Kind() {
                Ok(WinKind::WiFi) => RadioKind::Wifi,
                Ok(WinKind::Bluetooth) => RadioKind::Bluetooth,
                _ => continue,
            };
            let changed = Wake::clone(wake);
            let token = radio
                .StateChanged(&TypedEventHandler::<Radio, IInspectable>::new(
                    move |_, _| {
                        changed();
                        Ok(())
                    },
                ))
                .inspect_err(|err| tracing::warn!(%err, ?kind, "radios: no change notifications"))
                .ok();
            radios.push(Watched { radio, kind, token });
        }
        Ok(Self { radios, allowed })
    }

    /// The radios of `kind` together. `None` when the PC has none.
    #[must_use]
    pub fn state(&self, kind: RadioKind) -> Option<RadioState> {
        let states: Vec<RadioState> = self
            .radios
            .iter()
            .filter(|watched| watched.kind == kind)
            .filter_map(|watched| watched.radio.State().ok())
            .filter_map(|state| RadioState::from_winrt(state.0))
            .collect();
        combined(&states)
    }

    /// Switches every radio of `kind`. False when Windows refused (the
    /// privacy setting, a hardware switch, airplane mode): the caller opens
    /// Windows' page instead.
    pub fn set(&self, kind: RadioKind, on: bool) -> bool {
        if !self.allowed {
            return false;
        }
        let wanted = if on { WinState::On } else { WinState::Off };
        let mut all = true;
        for watched in self.radios.iter().filter(|watched| watched.kind == kind) {
            let status = watched
                .radio
                .SetStateAsync(wanted)
                .and_then(|operation| operation.join());
            if status != Ok(RadioAccessStatus::Allowed) {
                tracing::warn!(?kind, on, ?status, "radios: not switched");
                all = false;
            }
        }
        all
    }
}
