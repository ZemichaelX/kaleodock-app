//! What the battery and sound tiles say on hover (Figma "Dock tiles, hover
//! and tap" 431:24357): two lines, read when the pointer rests on the tile,
//! never kept up to date in the background.

use crate::tray::{Battery, Output, Sound};

/// Windows' power mode (Settings, Power), from its overlay scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    BestPowerEfficiency,
    Balanced,
    BestPerformance,
}

impl PowerMode {
    /// From `PowerGetEffectiveOverlayScheme`'s GUID, as a u128. `None` for
    /// a scheme Windows adds later, so the line just leaves it out.
    #[must_use]
    pub fn from_overlay(guid: u128) -> Option<Self> {
        match guid {
            0x961c_c777_2547_4f9d_8174_7d86_181b_8a7a
            | 0x3af9_b8d9_7c97_431d_ad78_34a8_bfea_439f => Some(Self::BestPowerEfficiency),
            0 => Some(Self::Balanced),
            0xded5_74b5_45a0_4f42_8737_4634_5c09_c238 => Some(Self::BestPerformance),
            _ => None,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::BestPowerEfficiency => "Best power efficiency",
            Self::Balanced => "Balanced",
            Self::BestPerformance => "Best performance",
        }
    }
}

/// What Windows knows about the battery's time, beyond the tile's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatteryTime {
    /// Minutes left on battery, when Windows has an estimate.
    pub left: Option<u32>,
    /// Minutes to full while charging, from the charge rate.
    pub to_full: Option<u32>,
    /// Minutes since midnight now, local time.
    pub now: u32,
    pub hour12: bool,
    pub mode: Option<PowerMode>,
    pub saver: bool,
}

/// The battery tile's two lines: "About 5h 10m left" over "82%, Balanced",
/// or "Full at 23:10" over "82%, charging".
#[must_use]
pub fn battery(battery: Battery, time: BatteryTime) -> (String, String) {
    let percent = battery.percent;
    if battery.charging {
        let title = time.to_full.map_or_else(
            || "Charging".to_owned(),
            |minutes| format!("Full at {}", clock_at(time.now + minutes, time.hour12)),
        );
        return (title, format!("{percent}%, charging"));
    }
    if battery.plugged {
        let title = if percent >= 100 {
            "Fully charged"
        } else {
            "Plugged in, not charging"
        };
        return (title.to_owned(), format!("{percent}%, plugged in"));
    }
    let title = time.left.map_or_else(
        || "Working out the time left".to_owned(),
        |minutes| format!("About {} left", duration(minutes)),
    );
    let mode = if time.saver {
        Some("Battery saver")
    } else {
        time.mode.map(PowerMode::words)
    };
    let detail = mode.map_or_else(
        || format!("{percent}%"),
        |mode| format!("{percent}%, {mode}"),
    );
    (title, detail)
}

/// The sound tile's two lines: the device over its maker's name ("Speakers"
/// over "Realtek(R) Audio"), or for headphones their own name over what
/// they are ("Aura Buds Pro" over "Headphones"). Muted: the second line
/// says so. `device` is Windows' name for the endpoint ("Speakers"),
/// `interface` the adapter's or product's ("Realtek(R) Audio").
#[must_use]
pub fn sound(sound: Sound, device: &str, interface: &str) -> (String, String) {
    let (title, rest) = match sound.output {
        Output::Headphones if !interface.is_empty() => (interface, device),
        _ => (device, interface),
    };
    let detail = if sound.muted {
        "Muted".to_owned()
    } else if rest.is_empty() {
        format!("{}%", sound.volume)
    } else {
        rest.to_owned()
    };
    let title = if title.is_empty() { "Sound" } else { title };
    (title.to_owned(), detail)
}

/// "5h 10m", "45 min", "2h": the one way the app writes a length of time
/// (`src/island/length.ts`, KD-277).
fn duration(minutes: u32) -> String {
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// The time of day `minutes` after midnight (wrapping past it), as the
/// clock tile writes it: "23:10", or "11:10 PM".
fn clock_at(minutes: u32, hour12: bool) -> String {
    let minutes = minutes % (24 * 60);
    let (hour, minute) = (minutes / 60, minutes % 60);
    if hour12 {
        let half = if hour < 12 { "AM" } else { "PM" };
        let hour = match hour % 12 {
            0 => 12,
            hour => hour,
        };
        format!("{hour}:{minute:02} {half}")
    } else {
        format!("{hour:02}:{minute:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(percent: u8, charging: bool, plugged: bool) -> Battery {
        Battery {
            percent,
            charging,
            plugged,
        }
    }

    #[test]
    fn battery_lines_match_figma() {
        let time = BatteryTime {
            left: Some(310),
            to_full: Some(103),
            now: 21 * 60 + 27,
            hour12: false,
            mode: Some(PowerMode::Balanced),
            saver: false,
        };
        assert_eq!(
            battery(at(82, false, false), time),
            ("About 5h 10m left".into(), "82%, Balanced".into())
        );
        assert_eq!(
            battery(at(82, true, true), time),
            ("Full at 23:10".into(), "82%, charging".into())
        );
    }

    #[test]
    fn battery_lines_without_estimates() {
        let unknown = BatteryTime::default();
        assert_eq!(
            battery(at(40, false, false), unknown),
            ("Working out the time left".into(), "40%".into())
        );
        assert_eq!(
            battery(at(40, true, true), unknown),
            ("Charging".into(), "40%, charging".into())
        );
        assert_eq!(
            battery(at(100, false, true), unknown),
            ("Fully charged".into(), "100%, plugged in".into())
        );
        assert_eq!(
            battery(at(80, false, true), unknown).0,
            "Plugged in, not charging"
        );
        let saver = BatteryTime {
            left: Some(45),
            saver: true,
            mode: Some(PowerMode::Balanced),
            ..unknown
        };
        assert_eq!(
            battery(at(12, false, false), saver),
            ("About 45 min left".into(), "12%, Battery saver".into())
        );
    }

    #[test]
    fn full_at_wraps_midnight_and_follows_the_clock() {
        let late = BatteryTime {
            to_full: Some(90),
            now: 23 * 60,
            hour12: true,
            ..BatteryTime::default()
        };
        assert_eq!(battery(at(50, true, true), late).0, "Full at 12:30 AM");
        assert_eq!(clock_at(13 * 60 + 5, true), "1:05 PM");
        assert_eq!(clock_at(9 * 60 + 5, false), "09:05");
        assert_eq!(duration(120), "2h");
    }

    #[test]
    fn power_modes_from_overlay_schemes() {
        assert_eq!(PowerMode::from_overlay(0), Some(PowerMode::Balanced));
        assert_eq!(
            PowerMode::from_overlay(0xded5_74b5_45a0_4f42_8737_4634_5c09_c238),
            Some(PowerMode::BestPerformance)
        );
        assert_eq!(PowerMode::from_overlay(7), None);
    }

    #[test]
    fn sound_lines_match_figma() {
        let speakers = Sound {
            volume: 64,
            muted: false,
            output: Output::Speakers,
        };
        assert_eq!(
            sound(speakers, "Speakers", "Realtek(R) Audio"),
            ("Speakers".into(), "Realtek(R) Audio".into())
        );
        let buds = Sound {
            volume: 30,
            muted: true,
            output: Output::Headphones,
        };
        assert_eq!(
            sound(buds, "Headphones", "Aura Buds Pro"),
            ("Aura Buds Pro".into(), "Muted".into())
        );
        assert_eq!(
            sound(
                Sound {
                    muted: false,
                    ..buds
                },
                "Headphones",
                "Aura Buds Pro"
            )
            .1,
            "Headphones"
        );
        assert_eq!(sound(speakers, "", ""), ("Sound".into(), "64%".into()));
    }
}
