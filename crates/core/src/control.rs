//! The Control Center's state: the Wi-Fi and Bluetooth radios, the screen's
//! brightness, battery saver, the playback devices, and the settings that
//! open Windows' own page. Windows readers fill it in (`win::radios`,
//! `win::brightness`, `win::power`, `win::audio`); the rules live here, so
//! they are tested on any OS.
//!
//! The readers run only while the Control Center is open: a PC that never
//! opens it loads none of them.

use serde::{Deserialize, Serialize};

use crate::tray::Output;

/// A radio the Control Center can switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

/// A radio's state, as `Windows.Devices.Radios` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RadioState {
    On,
    Off,
    /// Off by a hardware switch or by airplane mode: the tile can't turn it
    /// on, and says so.
    Disabled,
}

impl RadioState {
    /// From `Windows.Devices.Radios.RadioState`: 1 on, 2 off, 3 disabled.
    /// `None` for 0 (unknown) and anything newer.
    #[must_use]
    pub fn from_winrt(state: i32) -> Option<Self> {
        match state {
            1 => Some(Self::On),
            2 => Some(Self::Off),
            3 => Some(Self::Disabled),
            _ => None,
        }
    }
}

/// The radios of one kind together: on when any is on, so a PC with a
/// built-in and a USB Bluetooth adapter shows one tile. `None` when the PC
/// has no radio of that kind, and the tile is not shown.
#[must_use]
pub fn combined(states: &[RadioState]) -> Option<RadioState> {
    if states.contains(&RadioState::On) {
        Some(RadioState::On)
    } else if states.contains(&RadioState::Off) {
        Some(RadioState::Off)
    } else {
        states.first().copied()
    }
}

/// The levels the built-in screen supports (0 to 100, from the driver) and
/// which one it is at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrightnessLevels {
    levels: Vec<u8>,
}

impl BrightnessLevels {
    /// From the driver's list: sorted, without repeats or values over 100.
    /// `None` when nothing is left, so the slider is not shown.
    #[must_use]
    pub fn new(mut levels: Vec<u8>) -> Option<Self> {
        levels.retain(|level| *level <= 100);
        levels.sort_unstable();
        levels.dedup();
        if levels.is_empty() {
            None
        } else {
            Some(Self { levels })
        }
    }

    /// The supported level nearest to `wanted` (0 to 100); on a tie the
    /// brighter one, so a slider dragged up always moves.
    #[must_use]
    pub fn nearest(&self, wanted: u8) -> u8 {
        let wanted = wanted.min(100);
        let mut best = self.levels[0];
        for &level in &self.levels {
            if level.abs_diff(wanted) <= best.abs_diff(wanted) {
                best = level;
            }
        }
        best
    }
}

/// A playback device in the Control Center's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDevice {
    /// Windows' endpoint id: what the UI sends back to switch to it.
    pub id: String,
    /// The name Windows shows ("Speakers (Realtek(R) Audio)").
    pub name: String,
    pub output: Output,
    /// Windows' default device now.
    pub default: bool,
}

/// What switching the playback device did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputSwitch {
    /// Windows' default is now the device asked for.
    Switched,
    /// It was already the default.
    Unchanged,
    /// The call failed or did not stick: Windows' sound settings open
    /// instead, so the user can still pick it.
    OpenSettings,
}

/// A quick setting whose tile opens Windows' own page, because Windows has
/// no public way for an app to switch it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPage {
    AirplaneMode,
    DoNotDisturb,
    BatterySaver,
    Sound,
    Bluetooth,
    Wifi,
    Display,
    /// Windows Settings' home: the Control Center's gear.
    Home,
    /// The wired connection's page: the Control Center's Ethernet tile.
    Ethernet,
    /// Network & internet: the tile of a connection that is neither Wi-Fi
    /// nor wired.
    Network,
    /// Windows' own list of Wi-Fi networks (its network flyout), behind
    /// the Wi-Fi tile's chevron. Windows asks for any permission it needs,
    /// not Kaleo.
    Networks,
    /// Windows' Night light, linked from the Warm screen widget.
    NightLight,
    /// Windows Update: the Uptime widget's "Restart pending".
    WindowsUpdate,
    /// What fills the drives, and what may be cleaned up.
    Storage,
    /// Location access, which Windows asks for before it tells an app the
    /// Wi-Fi networks nearby.
    Location,
}

impl SettingsPage {
    /// The page's URI: an `ms-settings:` page, or Windows' network flyout.
    #[must_use]
    pub fn uri(self) -> &'static str {
        match self {
            Self::AirplaneMode => "ms-settings:network-airplanemode",
            Self::DoNotDisturb => "ms-settings:notifications",
            Self::BatterySaver => "ms-settings:batterysaver",
            Self::Sound => "ms-settings:sound",
            Self::Bluetooth => "ms-settings:bluetooth",
            Self::Wifi => "ms-settings:network-wifi",
            Self::Display => "ms-settings:display",
            Self::Home => "ms-settings:",
            Self::Ethernet => "ms-settings:network-ethernet",
            Self::Network => "ms-settings:network-status",
            Self::Networks => "ms-availablenetworks:",
            Self::NightLight => "ms-settings:nightlight",
            Self::WindowsUpdate => "ms-settings:windowsupdate",
            Self::Storage => "ms-settings:storagesense",
            Self::Location => "ms-settings:privacy-location",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_states_from_winrt() {
        assert_eq!(RadioState::from_winrt(1), Some(RadioState::On));
        assert_eq!(RadioState::from_winrt(2), Some(RadioState::Off));
        assert_eq!(RadioState::from_winrt(3), Some(RadioState::Disabled));
        assert_eq!(RadioState::from_winrt(0), None);
        assert_eq!(RadioState::from_winrt(9), None);
    }

    #[test]
    fn radios_of_a_kind_combine() {
        use RadioState::{Disabled, Off, On};
        assert_eq!(combined(&[]), None);
        assert_eq!(combined(&[Off, On]), Some(On));
        assert_eq!(combined(&[Disabled, Off]), Some(Off));
        assert_eq!(combined(&[Disabled]), Some(Disabled));
    }

    #[test]
    fn brightness_snaps_to_supported_levels() -> Result<(), &'static str> {
        let levels =
            BrightnessLevels::new(vec![100, 0, 25, 50, 75, 50, 180]).ok_or("levels expected")?;
        assert_eq!(levels.nearest(0), 0);
        assert_eq!(levels.nearest(30), 25);
        // A tie goes to the brighter level.
        assert_eq!(levels.nearest(62), 50);
        assert_eq!(levels.nearest(63), 75);
        assert_eq!(levels.nearest(250), 100);
        assert_eq!(BrightnessLevels::new(vec![]), None);
        assert_eq!(BrightnessLevels::new(vec![101, 200]), None);
        Ok(())
    }

    #[test]
    fn every_page_is_a_settings_uri_but_the_network_flyout() {
        use SettingsPage::{
            AirplaneMode, BatterySaver, Bluetooth, Display, DoNotDisturb, Ethernet, Home, Network,
            Networks, Sound, Wifi,
        };
        for page in [
            AirplaneMode,
            DoNotDisturb,
            BatterySaver,
            Sound,
            Bluetooth,
            Wifi,
            Display,
            Home,
            Ethernet,
            Network,
        ] {
            assert!(page.uri().starts_with("ms-settings:"), "{page:?}");
        }
        assert_eq!(Networks.uri(), "ms-availablenetworks:");
    }
}
