//! The tray tiles' state (Figma "Dock system tiles" 425:22901): battery,
//! Wi-Fi, sound and the clock's format. Windows readers fill it in
//! (`win::power`, `win::audio`, `win::wifi`, `win::clock`); the rules that
//! turn raw readings into what a tile shows live here, so they are tested
//! on any OS.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// Whether energy saver (battery saver before Windows 11 24H2) is on.
/// `flag` is `SystemStatusFlag`, which every Windows has. `level` is what
/// 24H2 and later say: 0 off, 1 standard, 2 high savings. There the flag is
/// left for old apps, and Windows doesn't promise it for standard.
#[must_use]
pub fn saver_on(flag: u8, level: Option<u32>) -> bool {
    flag == 1 || level.is_some_and(|level| level > 0)
}

/// Called from whatever thread Windows reports a change on: the tray
/// service re-reads that part on its own thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The battery, when the PC has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    /// 0 to 100.
    pub percent: u8,
    /// Plugged in and filling: the bolt shows and the liquid moves.
    pub charging: bool,
    /// Plugged in. At 100% and not charging the liquid stays flat.
    pub plugged: bool,
}

impl Battery {
    /// From `SYSTEM_POWER_STATUS`: `ac` is `ACLineStatus`, `flag` is
    /// `BatteryFlag`, `percent` is `BatteryLifePercent`. `None` when there
    /// is no battery (flag 128) or Windows doesn't know (flag 255).
    #[must_use]
    pub fn from_status(ac: u8, flag: u8, percent: u8) -> Option<Self> {
        const CHARGING: u8 = 8;
        const NO_BATTERY: u8 = 128;
        const UNKNOWN: u8 = 255;
        if flag == UNKNOWN || flag & NO_BATTERY != 0 || percent > 100 {
            return None;
        }
        let plugged = ac == 1;
        Some(Self {
            percent,
            charging: plugged && flag & CHARGING != 0,
            plugged,
        })
    }
}

/// How strong the Wi-Fi signal is: the bars the tray glyph fills, 1 to 4
/// (the Kitset Wi-Fi icons' 1 to 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signal(u8);

impl Signal {
    /// From Windows' signal bars (0 to 5), as a share of the signal: 4 bars
    /// from 75%, 3 from 50%, 2 from 25%, 1 below (a connected network
    /// always shows one).
    #[must_use]
    pub fn from_bars(bars: u8) -> Self {
        let percent = u16::from(bars.min(5)) * 20;
        Self(match percent {
            75.. => 4,
            50..75 => 3,
            25..50 => 2,
            _ => 1,
        })
    }

    /// The glyph's bars, 1 to 4.
    #[must_use]
    pub const fn bars(self) -> u8 {
        self.0
    }
}

/// The network tile: the Wi-Fi adapter, or the wired connection when that
/// is the one in use, as Windows shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Wifi {
    /// Wired (Ethernet): Windows' wired glyph and how far it reaches.
    Wired { link: Link },
    /// The radio is off (or airplane mode).
    Off,
    /// On, not connected and not trying.
    Disconnected,
    /// Joining a network.
    Connecting,
    /// Connected to `name`.
    Connected { name: String, signal: Signal },
    /// Online some other way: a phone network, or a connection Windows
    /// counts as neither Wi-Fi nor Ethernet.
    Online { cellular: bool },
}

/// How far a wired connection reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    /// The internet.
    Internet,
    /// The local network only: "No internet".
    Local,
    /// No cable, or nothing at the other end: "Not connected".
    None,
}

/// A wired connection Windows has, from its network list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wired {
    /// Reaches the internet (not just the local network).
    pub internet: bool,
    /// Windows' connection to the internet goes this way.
    pub preferred: bool,
}

/// What Windows' connection to the internet goes over, a cable aside
/// ([`Wired`] is that).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Internet {
    Wifi {
        name: String,
        bars: u8,
    },
    /// A SIM card or a phone network's modem.
    Cellular,
    Other,
}

/// What the network tile shows. Like Windows: the wired glyph when the
/// internet goes over the cable (also with Wi-Fi connected too), the Wi-Fi
/// states otherwise, and on a PC without Wi-Fi the wired glyph whatever
/// the cable does. While there is internet some other way it never says
/// there is no connection. `wifi` is `None` on a PC without a Wi-Fi
/// adapter, or while Windows' Wi-Fi service doesn't answer.
#[must_use]
pub fn network(wifi: Option<Wifi>, wired: Option<Wired>, internet: Option<Internet>) -> Wifi {
    let link = |wired: Wired| Wifi::Wired {
        link: if wired.internet {
            Link::Internet
        } else {
            Link::Local
        },
    };
    let connected = matches!(wifi, Some(Wifi::Connected { .. }));
    match (wifi, wired, internet) {
        (_, Some(wired), _) if wired.preferred => link(wired),
        (Some(wifi), _, _) if connected => wifi,
        (_, Some(wired), _) if wired.internet => link(wired),
        (_, _, Some(Internet::Cellular)) => Wifi::Online { cellular: true },
        (_, _, Some(Internet::Other)) => Wifi::Online { cellular: false },
        // The adapters say more about Wi-Fi: this is without their answer.
        (None, _, Some(Internet::Wifi { name, bars })) => Wifi::Connected {
            name,
            signal: Signal::from_bars(bars),
        },
        (_, Some(wired), _) => link(wired),
        (Some(wifi), _, _) => wifi,
        (None, _, _) => Wifi::Wired { link: Link::None },
    }
}

/// What the WLAN service says about the adapter, before it becomes a
/// [`Wifi`] state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adapter {
    /// The radio is switched off (in software or by a hardware switch).
    RadioOff,
    /// `WLAN_INTERFACE_STATE`, as Windows reports it.
    State(i32),
}

impl Adapter {
    const CONNECTED: i32 = 1;
    const ASSOCIATING: i32 = 5;
    const AUTHENTICATING: i32 = 7;

    /// Of the PC's Wi-Fi adapters, the one the tile is about: connected
    /// before joining, before one that is on, before one that is off.
    pub fn in_use(adapters: impl IntoIterator<Item = Self>) -> Option<Self> {
        adapters.into_iter().min_by_key(|adapter| match adapter {
            Self::State(Self::CONNECTED) => 0,
            Self::State(Self::ASSOCIATING | Self::AUTHENTICATING) => 1,
            Self::State(_) => 2,
            Self::RadioOff => 3,
        })
    }
}

impl Wifi {
    /// The tile's state. `network` is the connected Wi-Fi profile's name and
    /// signal bars, when Windows has one.
    #[must_use]
    pub fn from_adapter(adapter: Adapter, network: Option<(String, u8)>) -> Self {
        match adapter {
            Adapter::RadioOff => Self::Off,
            Adapter::State(Adapter::CONNECTED) => {
                let (name, bars) = network.unwrap_or_else(|| (String::new(), 3));
                Self::Connected {
                    name,
                    signal: Signal::from_bars(bars),
                }
            }
            // Discovering (6) also comes with the background scans of an
            // adapter that is not joining anything: not shown as joining.
            Adapter::State(Adapter::ASSOCIATING | Adapter::AUTHENTICATING) => Self::Connecting,
            Adapter::State(_) => Self::Disconnected,
        }
    }
}

/// Where the sound goes: the tile's glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Output {
    Speakers,
    Headphones,
}

impl Output {
    /// From the endpoint's `PKEY_AudioEndpoint_FormFactor`: headphones (3)
    /// and headsets (5) are headphones, everything else speakers.
    #[must_use]
    pub fn from_form_factor(form: u32) -> Self {
        if matches!(form, 3 | 5) {
            Self::Headphones
        } else {
            Self::Speakers
        }
    }
}

/// The default playback device, when there is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    /// 0 to 100, as Windows' volume flyout shows it.
    pub volume: u8,
    pub muted: bool,
    pub output: Output,
}

/// Windows' master volume scalar (0.0 to 1.0) as the percent its flyout
/// shows.
#[must_use]
pub fn volume_percent(scalar: f32) -> u8 {
    let clamped = if scalar.is_finite() {
        scalar.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // In range 0..=100 after the clamp, so the cast is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = (clamped * 100.0).round() as u8;
    percent
}

/// A percent the UI asked for, as Windows' scalar.
#[must_use]
pub fn volume_scalar(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

/// How the clock reads: the user's regional format, as Windows has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockFormat {
    /// BCP 47 tag of the user's regional format ("en-GB").
    pub locale: String,
    /// 12-hour time with AM/PM, from Windows' short time format.
    pub hour12: bool,
}

/// The language tag in a Windows locale name, as the pages' `Intl` takes it.
/// Windows' name can carry a sort order ("es-ES_tradnl", "de-DE_phoneb"),
/// and a region of the user's own making any name at all; `Intl` throws at
/// both. "en-US" for a name with no language in it.
#[must_use]
pub fn language_tag(name: &str) -> String {
    let name = name.split('_').next().unwrap_or_default();
    let letters = |part: &str| part.chars().all(|ch| ch.is_ascii_alphabetic());
    let plain = |part: &str| part.chars().all(|ch| ch.is_ascii_alphanumeric());
    let mut parts = name.split('-');
    let language = parts.next().unwrap_or_default();
    if !(letters(language) && matches!(language.len(), 2 | 3 | 5..=8)) {
        return "en-US".into();
    }
    let mut tag = vec![language];
    // What may still come: a script, a region, then variants, each once. An
    // extension ("-u-co-phonebk") ends it: the pages add their own.
    let (mut script, mut region) = (false, false);
    for part in parts {
        let first_is_digit = part.starts_with(|ch: char| ch.is_ascii_digit());
        let is_script = part.len() == 4 && letters(part) && !script && !region && tag.len() == 1;
        let is_region = (part.len() == 2 && letters(part)
            || part.len() == 3 && part.chars().all(|ch| ch.is_ascii_digit()))
            && !region
            && tag.len() == 1 + usize::from(script);
        let is_variant = plain(part)
            && (matches!(part.len(), 5..=8) || part.len() == 4 && first_is_digit)
            && !tag.iter().any(|one| one.eq_ignore_ascii_case(part));
        if !(is_script || is_region || is_variant) {
            break;
        }
        script |= is_script;
        region |= is_region;
        tag.push(part);
    }
    tag.join("-")
}

impl ClockFormat {
    /// The locale the pages write dates with: the region's words, and always
    /// the calendar every widget counts its days in. With its name alone a
    /// Persian or Thai region has its own months and years, beside our days:
    /// "23 Mehr 1405" for 23 September 2026.
    #[must_use]
    pub fn page_locale(&self) -> String {
        format!("{}-u-ca-gregory", self.locale)
    }
}

impl Default for ClockFormat {
    fn default() -> Self {
        Self {
            locale: "en-GB".into(),
            hour12: false,
        }
    }
}

/// A Windows time format string ("HH:mm", "h:mm tt") uses a 12-hour
/// clock: it has `h` outside quoted text.
#[must_use]
pub fn is_12_hour(pattern: &str) -> bool {
    let mut quoted = false;
    for ch in pattern.chars() {
        match ch {
            '\'' => quoted = !quoted,
            'h' if !quoted => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_from_power_status() {
        assert_eq!(
            Battery::from_status(0, 1, 82),
            Some(Battery {
                percent: 82,
                charging: false,
                plugged: false
            })
        );
        assert_eq!(
            Battery::from_status(1, 8, 64),
            Some(Battery {
                percent: 64,
                charging: true,
                plugged: true
            })
        );
        // Plugged in at 100%: not charging, so the liquid stays flat.
        assert_eq!(
            Battery::from_status(1, 1, 100),
            Some(Battery {
                percent: 100,
                charging: false,
                plugged: true
            })
        );
        // A desktop PC: no battery tile.
        assert_eq!(Battery::from_status(1, 128, 255), None);
        assert_eq!(Battery::from_status(255, 255, 255), None);
    }

    #[test]
    fn signal_from_bars() {
        let bars = |windows| Signal::from_bars(windows).bars();
        assert_eq!(bars(5), 4);
        assert_eq!(bars(4), 4);
        assert_eq!(bars(3), 3);
        assert_eq!(bars(2), 2);
        assert_eq!(bars(1), 1);
        assert_eq!(bars(0), 1);
        assert_eq!(bars(9), 4);
    }

    #[test]
    fn wifi_from_adapter() {
        let home = Some(("Home".to_owned(), 4));
        assert_eq!(
            Wifi::from_adapter(Adapter::RadioOff, home.clone()),
            Wifi::Off
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(1), home),
            Wifi::Connected {
                name: "Home".into(),
                signal: Signal::from_bars(4)
            }
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(1), Some(("Cafe".into(), 1))),
            Wifi::Connected {
                name: "Cafe".into(),
                signal: Signal::from_bars(1)
            }
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(5), None),
            Wifi::Connecting
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(7), None),
            Wifi::Connecting
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(6), None),
            Wifi::Disconnected
        );
        assert_eq!(
            Wifi::from_adapter(Adapter::State(4), None),
            Wifi::Disconnected
        );
    }

    #[test]
    fn network_tile_follows_windows() {
        let home = || Wifi::Connected {
            name: "Home".into(),
            signal: Signal::from_bars(4),
        };
        let cable = |internet, preferred| {
            Some(Wired {
                internet,
                preferred,
            })
        };
        let wired = |link| Wifi::Wired { link };
        // The internet over the cable wins, even with Wi-Fi connected.
        assert_eq!(
            network(Some(home()), cable(true, true), None),
            wired(Link::Internet)
        );
        // Wi-Fi carries the internet; the cable only reaches a local network.
        assert_eq!(network(Some(home()), cable(false, false), None), home());
        // Wi-Fi off, a cable with the local network only: "No internet".
        assert_eq!(
            network(Some(Wifi::Off), cable(false, false), None),
            wired(Link::Local)
        );
        // No cable: the Wi-Fi state.
        assert_eq!(
            network(Some(Wifi::Disconnected), None, None),
            Wifi::Disconnected
        );
        // A desktop without Wi-Fi.
        assert_eq!(
            network(None, cable(true, true), None),
            wired(Link::Internet)
        );
        assert_eq!(network(None, None, None), wired(Link::None));
    }

    /// KD-218: a SIM card, or a connection of a kind of its own.
    #[test]
    fn with_internet_the_network_tile_never_says_there_is_none() {
        let home = || Internet::Wifi {
            name: "Home".into(),
            bars: 2,
        };
        // Virtual machines leave a cable with the local network only.
        let local = Some(Wired {
            internet: false,
            preferred: false,
        });
        let adapters = [
            None,
            Some(Wifi::Off),
            Some(Wifi::Disconnected),
            Some(Wifi::Connecting),
        ];
        for wifi in &adapters {
            for wired in [None, local] {
                assert_eq!(
                    network(wifi.clone(), wired, Some(Internet::Cellular)),
                    Wifi::Online { cellular: true }
                );
                assert_eq!(
                    network(wifi.clone(), wired, Some(Internet::Other)),
                    Wifi::Online { cellular: false }
                );
            }
        }
        // The Wi-Fi service isn't there yet, the network is.
        let connected = Wifi::Connected {
            name: "Home".into(),
            signal: Signal::from_bars(2),
        };
        assert_eq!(network(None, None, Some(home())), connected);
        // Just switched off: Windows' network list is the last to know.
        assert_eq!(network(Some(Wifi::Off), None, Some(home())), Wifi::Off);
        // Wi-Fi connected beside it stays what is shown, as in Windows.
        assert_eq!(
            network(Some(connected.clone()), None, Some(Internet::Cellular)),
            connected
        );
    }

    #[test]
    fn of_two_wifi_adapters_the_one_in_use_counts() {
        let of = |adapters: &[Adapter]| Adapter::in_use(adapters.iter().copied());
        let (off, on, joining, connected) = (
            Adapter::RadioOff,
            Adapter::State(4),
            Adapter::State(5),
            Adapter::State(1),
        );
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[off]), Some(off));
        assert_eq!(of(&[off, connected]), Some(connected));
        assert_eq!(of(&[connected, off]), Some(connected));
        assert_eq!(of(&[on, joining]), Some(joining));
        assert_eq!(of(&[off, on]), Some(on));
        // Of two alike, Windows' first.
        assert_eq!(of(&[on, Adapter::State(6)]), Some(on));
    }

    #[test]
    fn headphones_and_headsets_are_headphones() {
        assert_eq!(Output::from_form_factor(3), Output::Headphones);
        assert_eq!(Output::from_form_factor(5), Output::Headphones);
        assert_eq!(Output::from_form_factor(1), Output::Speakers);
        assert_eq!(Output::from_form_factor(0), Output::Speakers);
    }

    #[test]
    fn volume_round_trips() {
        assert_eq!(volume_percent(0.64), 64);
        assert_eq!(volume_percent(1.2), 100);
        assert_eq!(volume_percent(-0.1), 0);
        assert_eq!(volume_percent(f32::NAN), 0);
        for percent in 0..=100 {
            assert_eq!(volume_percent(volume_scalar(percent)), percent);
        }
        assert!((volume_scalar(200) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn twelve_hour_patterns() {
        assert!(!is_12_hour("HH:mm"));
        assert!(!is_12_hour("H:mm"));
        assert!(is_12_hour("h:mm tt"));
        assert!(is_12_hour("tt hh:mm"));
        assert!(!is_12_hour("HH'h'mm"));
    }

    #[test]
    fn a_page_gets_a_tag_its_intl_takes() {
        let same = [
            "en-US",
            "sr-Latn-RS",
            "ca-ES-valencia",
            "es-419",
            "haw-US",
            "qps-ploc",
            "de",
            "en-DE",
        ];
        for name in same {
            assert_eq!(language_tag(name), name);
        }
        for (name, tag) in [
            ("es-ES_tradnl", "es-ES"),
            ("de-DE_phoneb", "de-DE"),
            ("hu-HU_technl", "hu-HU"),
            ("ka-GE_modern", "ka-GE"),
            ("zh-CN_stroke", "zh-CN"),
            ("zh-TW_pronun", "zh-TW"),
            ("ja-JP_radstr", "ja-JP"),
            ("de-DE-u-co-phonebk", "de-DE"),
            ("qps-Latn-x-sh", "qps-Latn"),
            // No language, or none Intl would take.
            ("x-IV_mathan", "en-US"),
            ("", "en-US"),
            ("My own region", "en-US"),
            ("_tradnl", "en-US"),
            ("root", "en-US"),
            // Made by the user, around a real one.
            ("en-US-home office", "en-US"),
            ("ca-valencia-valencia", "ca-valencia"),
            ("en-US-GB", "en-US"),
        ] {
            assert_eq!(language_tag(name), tag, "{name}");
        }
    }

    #[test]
    fn the_pages_count_in_our_calendar_in_every_region() {
        let mut format = ClockFormat::default();
        assert_eq!(format.page_locale(), "en-GB-u-ca-gregory");
        format.locale = "fa-IR".into();
        assert_eq!(format.page_locale(), "fa-IR-u-ca-gregory");
    }

    #[test]
    fn energy_saver_is_on_by_either_word_of_windows() {
        // Before 24H2 there is only the flag.
        assert!(!saver_on(0, None));
        assert!(saver_on(1, None));
        // Standard, then high savings, then off again.
        assert!(saver_on(0, Some(1)));
        assert!(saver_on(1, Some(2)));
        assert!(!saver_on(0, Some(0)));
    }
}
