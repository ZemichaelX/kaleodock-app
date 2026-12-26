//! The connections in use and how fast they are, for the Network speed and
//! Wi-Fi widgets. Windows counts every adapter's traffic by itself; this
//! only reads the counters when a widget asks, and keeps the last minute
//! of them in memory. No address and no destination is looked at.
//!
//! The network's name, signal and today's total come from Windows' own
//! connection profiles, which need no location access.

use std::collections::VecDeque;

/// How far back the chart goes.
const MINUTE: i64 = 60_000;
/// Two widgets asking at once count as one reading.
const TOGETHER: i64 = 900;
/// Longer apart than this says nothing about the speed now.
const APART: i64 = 10_000;

/// IANA's interface type for Ethernet.
const ETHERNET: u32 = 6;

/// What a connection goes over, told apart as for the Control Center's
/// first tile (`kaleo_core::win::network::internet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Wifi,
    /// What Windows counts as Ethernet.
    Cable,
    /// A phone network: a SIM card or a modem.
    Cellular,
    /// None of them; a VPN's own connection is one.
    Other,
}

impl Over {
    /// From what Windows says of a connection, `kind` its adapter's type.
    const fn of(wifi: bool, phone: bool, kind: u32) -> Self {
        if wifi {
            Self::Wifi
        } else if phone {
            Self::Cellular
        } else if kind == ETHERNET {
            Self::Cable
        } else {
            Self::Other
        }
    }

    /// Whether a router of the user's own is at the other end.
    const fn has_router(self) -> bool {
        matches!(self, Self::Wifi | Self::Cable)
    }
}

/// Which of the connected `networks` to show when the internet goes over
/// `main`: a VPN runs over one of them, and Windows and the Control Center
/// go on naming that one. The same order as there
/// (`kaleo_core::tray::network`): Wi-Fi, else a cable that reaches the
/// internet, by its place in the list. None to show `main` itself.
fn beneath(main: Over, networks: &[(Over, bool)]) -> Option<usize> {
    if main != Over::Other {
        return None;
    }
    let find = |wanted: fn(&(Over, bool)) -> bool| networks.iter().position(wanted);
    find(|(over, _)| *over == Over::Wifi)
        .or_else(|| find(|(over, internet)| *over == Over::Cable && *internet))
}

/// A connection in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub over: Over,
    /// The internet goes over this one, a VPN's included.
    pub main: bool,
    /// The network's name, as Windows shows it.
    pub name: String,
    /// Wi-Fi with encryption; none when Windows doesn't say.
    pub secured: Option<bool>,
    /// Wi-Fi's or a phone network's signal, 0 to 5.
    pub bars: Option<u8>,
    pub internet: bool,
    /// What the adapter agreed on, in bits a second; 0 for one that is only
    /// software, whose figure is made up.
    pub most: u64,
    /// The last minute, oldest first; the last one is now.
    pub trace: Vec<Speed>,
    /// Bytes in and out since the time asked for.
    pub used: Option<u64>,
}

/// Bits a second up to a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed {
    /// Milliseconds since 1970.
    pub at: i64,
    pub down: u64,
    pub up: u64,
}

/// An adapter's counters at a moment, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Count {
    at: i64,
    down: u64,
    up: u64,
}

/// An adapter's last minute.
#[derive(Debug, Default)]
struct Meter {
    counts: VecDeque<Count>,
}

impl Meter {
    fn add(&mut self, count: Count) {
        if let Some(last) = self.counts.back() {
            let since = count.at - last.at;
            if (0..TOGETHER).contains(&since) {
                return;
            }
            // The clock went back, the page slept, or the adapter started over.
            if !(0..=APART).contains(&since) || count.down < last.down || count.up < last.up {
                self.counts.clear();
            }
        }
        self.counts.push_back(count);
        while self
            .counts
            .front()
            .is_some_and(|first| count.at - first.at > MINUTE + APART)
        {
            self.counts.pop_front();
        }
    }

    fn trace(&self) -> Vec<Speed> {
        self.counts
            .iter()
            .zip(self.counts.iter().skip(1))
            .map(|(from, to)| {
                let time = u64::try_from(to.at - from.at).unwrap_or(1).max(1);
                // Eight bits a byte, a thousand milliseconds a second.
                let speed = |bytes: u64| bytes.saturating_mul(8000) / time;
                Speed {
                    at: to.at,
                    down: speed(to.down - from.down),
                    up: speed(to.up - from.up),
                }
            })
            .collect()
    }
}

#[cfg(windows)]
pub use system::{read, router};

#[cfg(windows)]
mod system {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use tracing::debug;
    use windows::Foundation::DateTime;
    use windows::Networking::Connectivity::{
        ConnectionProfile, DataUsageGranularity, NetworkAuthenticationType,
        NetworkConnectivityLevel, NetworkInformation, NetworkUsageStates, TriStates,
    };
    use windows::Win32::Foundation::HANDLE;
    use windows::core::{BOOL, GUID, Result};

    use super::{Count, Link, Meter, Over, beneath};
    use crate::local::ring::now;

    /// Between 1601, where Windows' dates start, and 1970, in milliseconds.
    const EPOCH: i64 = 11_644_473_600_000;
    /// Windows' own total is asked for this often.
    const TOTAL_EVERY: i64 = 60_000;
    /// The router is asked this often, and given this long.
    const ECHO_EVERY: i64 = 10_000;
    const ECHO_WAIT: u32 = 400;

    #[derive(Default)]
    struct Adapter {
        meter: Meter,
        /// When the total was read, from when it counts, and the total.
        total: Option<(i64, i64, Option<u64>)>,
    }

    static ADAPTERS: Mutex<Option<HashMap<u128, Adapter>>> = Mutex::new(None);

    /// The connection the internet goes over and Wi-Fi's, which are often
    /// the same. With a VPN on, the network it runs over stands for it: all
    /// its traffic passes there. `since` asks for the bytes used since then
    /// too. Can take half a second the first time: not for the main thread.
    pub fn read(since: Option<i64>) -> Vec<Link> {
        let networks = connected();
        let mut main = NetworkInformation::GetInternetConnectionProfile().ok();
        let reaches = main.as_ref().is_some_and(online);
        if let Some(profile) = &main {
            let known: Vec<_> = networks
                .iter()
                .map(|(over, profile)| (*over, online(profile)))
                .collect();
            if let Some(at) = beneath(over(profile), &known) {
                main = networks.get(at).map(|(_, profile)| profile.clone());
            }
        }
        let main_adapter = main.as_ref().and_then(|profile| adapter(profile).ok());
        let mut profiles: Vec<ConnectionProfile> = main.into_iter().collect();
        if let Some((_, wifi)) = networks.into_iter().find(|(over, _)| *over == Over::Wifi)
            && adapter(&wifi).ok() != main_adapter
        {
            profiles.push(wifi);
        }
        profiles
            .iter()
            .filter_map(|profile| {
                let id = adapter(profile).ok()?;
                let main = Some(id) == main_adapter;
                link(profile, id, main, since)
                    .map(|link| Link {
                        // A VPN may have the internet for itself.
                        internet: link.internet || (main && reaches),
                        ..link
                    })
                    .inspect_err(|err| debug!(%err, "network: a connection went away"))
                    .ok()
            })
            .collect()
    }

    fn adapter(profile: &ConnectionProfile) -> Result<GUID> {
        profile.NetworkAdapter()?.NetworkAdapterId()
    }

    /// The networks that are connected.
    fn connected() -> Vec<(Over, ConnectionProfile)> {
        NetworkInformation::GetConnectionProfiles()
            .into_iter()
            .flatten()
            .filter(|profile| {
                profile
                    .GetNetworkConnectivityLevel()
                    .is_ok_and(|level| level != NetworkConnectivityLevel::None)
            })
            .map(|profile| (over(&profile), profile))
            .collect()
    }

    fn over(profile: &ConnectionProfile) -> Over {
        Over::of(
            profile.IsWlanConnectionProfile().unwrap_or(false),
            profile.IsWwanConnectionProfile().unwrap_or(false),
            profile
                .NetworkAdapter()
                .and_then(|adapter| adapter.IanaInterfaceType())
                .unwrap_or(0),
        )
    }

    fn online(profile: &ConnectionProfile) -> bool {
        profile
            .GetNetworkConnectivityLevel()
            .is_ok_and(|level| level == NetworkConnectivityLevel::InternetAccess)
    }

    fn link(profile: &ConnectionProfile, id: GUID, main: bool, since: Option<i64>) -> Result<Link> {
        let over = over(profile);
        let (first, most) = count(id)?;
        let mut trace = measured(id, first);
        if trace.is_empty() {
            // The first reading has nothing to compare with.
            std::thread::sleep(Duration::from_secs(1));
            trace = measured(id, count(id)?.0);
        }
        Ok(Link {
            over,
            main,
            name: profile.ProfileName()?.to_string(),
            secured: if over == Over::Wifi {
                secured(profile)
            } else {
                None
            },
            bars: matches!(over, Over::Wifi | Over::Cellular)
                .then(|| profile.GetSignalBars().and_then(|bars| bars.Value()).ok())
                .flatten(),
            internet: online(profile),
            most,
            trace,
            used: since.and_then(|since| used(profile, id, since)),
        })
    }

    fn secured(profile: &ConnectionProfile) -> Option<bool> {
        let kind = profile
            .NetworkSecuritySettings()
            .and_then(|settings| settings.NetworkAuthenticationType())
            .ok()?;
        match kind {
            NetworkAuthenticationType::Unknown => None,
            NetworkAuthenticationType::None | NetworkAuthenticationType::Open80211 => Some(false),
            _ => Some(true),
        }
    }

    /// Runs `with` on what is kept of an adapter.
    fn kept<T>(id: GUID, with: impl FnOnce(&mut Adapter) -> T) -> T {
        let mut adapters = ADAPTERS.lock().unwrap_or_else(PoisonError::into_inner);
        with(
            adapters
                .get_or_insert_default()
                .entry(id.to_u128())
                .or_default(),
        )
    }

    fn measured(id: GUID, count: Count) -> Vec<super::Speed> {
        kept(id, |adapter| {
            adapter.meter.add(count);
            adapter.meter.trace()
        })
    }

    /// Bytes since `since`, from the totals Windows keeps for its own data
    /// usage page.
    fn used(profile: &ConnectionProfile, id: GUID, since: i64) -> Option<u64> {
        let at = now();
        let known = kept(id, |adapter| {
            adapter
                .total
                .filter(|(read, from, _)| *from == since && (0..TOTAL_EVERY).contains(&(at - read)))
        });
        if let Some((_, _, total)) = known {
            return total;
        }
        let total = total(profile, since, at)
            .inspect_err(|err| debug!(%err, "network: no total from Windows"))
            .ok();
        kept(id, |adapter| adapter.total = Some((at, since, total)));
        total
    }

    fn total(profile: &ConnectionProfile, since: i64, until: i64) -> Result<u64> {
        let date = |at: i64| DateTime {
            UniversalTime: (at + EPOCH) * 10_000,
        };
        let states = NetworkUsageStates {
            Roaming: TriStates::DoNotCare,
            Shared: TriStates::DoNotCare,
        };
        let spans = profile
            .GetNetworkUsageAsync(
                date(since),
                date(until),
                DataUsageGranularity::Total,
                states,
            )?
            .join()?;
        spans.into_iter().try_fold(0_u64, |sum, span| {
            Ok(sum
                .saturating_add(span.BytesReceived()?)
                .saturating_add(span.BytesSent()?))
        })
    }

    /// `MIB_IF_ROW2`: Windows' own counters of an adapter.
    #[repr(C)]
    struct Row {
        luid: u64,
        index: u32,
        guid: GUID,
        /// The names and addresses, which nothing here reads.
        names: [u16; 514],
        addresses: [u32; 17],
        /// Mtu to `MediaConnectState`; the eighth holds the flags.
        kinds: [u32; 11],
        network: GUID,
        connection: u32,
        send_speed: u64,
        receive_speed: u64,
        received: u64,
        /// `InUcastPkts` to `InBroadcastOctets`.
        received_kinds: [u64; 8],
        sent: u64,
        /// `OutUcastPkts` to `OutQLen`.
        sent_kinds: [u64; 8],
    }

    // As iphlpapi.h has it: a wrong size would have Windows write past it.
    const _: () = assert!(
        size_of::<Row>() == 1352
            && std::mem::offset_of!(Row, kinds) == 1124
            && std::mem::offset_of!(Row, received) == 1208
            && std::mem::offset_of!(Row, sent) == 1280
    );

    windows::core::link!("iphlpapi.dll" "system" fn ConvertInterfaceGuidToLuid(guid: *const GUID, luid: *mut u64) -> u32);
    windows::core::link!("iphlpapi.dll" "system" fn GetIfEntry2(row: *mut Row) -> u32);

    /// `HardwareInterface`, the first of the flags: a real adapter.
    const HARDWARE: u32 = 1;

    /// An adapter's counters now, and the speed it agreed on.
    fn count(id: GUID) -> Result<(Count, u64)> {
        let ok = |code: u32| windows::core::HRESULT::from_win32(code).ok();
        let mut row = Row {
            luid: 0,
            index: 0,
            guid: GUID::zeroed(),
            names: [0; 514],
            addresses: [0; 17],
            kinds: [0; 11],
            network: GUID::zeroed(),
            connection: 0,
            send_speed: 0,
            receive_speed: 0,
            received: 0,
            received_kinds: [0; 8],
            sent: 0,
            sent_kinds: [0; 8],
        };
        // SAFETY: a GUID to read and a number to fill, both on the stack.
        ok(unsafe { ConvertInterfaceGuidToLuid(&raw const id, &raw mut row.luid) })?;
        // SAFETY: the whole structure, its size checked above, naming its
        // adapter.
        ok(unsafe { GetIfEntry2(&raw mut row) })?;
        let count = Count {
            at: now(),
            down: row.received,
            up: row.sent,
        };
        let real = row.kinds[7] & HARDWARE != 0;
        Ok((count, if real { row.receive_speed } else { 0 }))
    }

    /// `MIB_IPFORWARDROW`, whose fourth number is the next hop.
    type Route = [u32; 14];

    windows::core::link!("iphlpapi.dll" "system" fn GetBestRoute(to: u32, from: u32, route: *mut Route) -> u32);
    windows::core::link!("iphlpapi.dll" "system" fn IcmpCreateFile() -> HANDLE);
    windows::core::link!("iphlpapi.dll" "system" fn IcmpCloseHandle(handle: HANDLE) -> BOOL);
    windows::core::link!("iphlpapi.dll" "system" fn IcmpSendEcho(handle: HANDLE, to: u32, data: *const c_void, size: u16, options: *const c_void, reply: *mut c_void, room: u32, wait: u32) -> u32);

    /// When the router was last asked and what it said.
    static ROUTER: Mutex<Option<(i64, Option<u32>)>> = Mutex::new(None);

    /// How long the router takes to answer, in milliseconds. It is on this
    /// network: nothing goes out to the internet. With a VPN on or over a
    /// phone network the way out is someone else's machine, which is not
    /// asked. Waits for it: not for the main thread.
    pub fn router() -> Option<u32> {
        // Held while it asks, so that two widgets ask once.
        let mut kept = ROUTER.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, answer)) = *kept
            && (0..ECHO_EVERY).contains(&(now() - at))
        {
            return answer;
        }
        let own = NetworkInformation::GetInternetConnectionProfile()
            .is_ok_and(|profile| over(&profile).has_router());
        let answer = own.then(gateway).flatten().and_then(echo);
        *kept = Some((now(), answer));
        answer
    }

    /// The router's address, from Windows' table of routes.
    fn gateway() -> Option<u32> {
        // An address set aside for documentation: the table is only asked
        // which way it would go, and nothing is sent.
        let to = u32::from_ne_bytes([192, 0, 2, 1]);
        let mut route: Route = [0; 14];
        // SAFETY: a local of the size the table's row has.
        let found = unsafe { GetBestRoute(to, 0, &raw mut route) } == 0;
        let hop = route[3];
        let [a, b, ..] = hop.to_ne_bytes();
        // Only an address of a home or office network: some connections
        // have none, and a provider's machine is not asked.
        let private = a == 10
            || (a == 172 && (16..32).contains(&b))
            || (a == 192 && b == 168)
            || (a == 169 && b == 254);
        (found && private).then_some(hop)
    }

    fn echo(to: u32) -> Option<u32> {
        /// `ICMP_ECHO_REPLY` starts with the address, the status and the
        /// time. It, eight bytes of data and an error have room here.
        const ROOM: usize = 16;
        // SAFETY: no arguments; closed below.
        let handle = unsafe { IcmpCreateFile() };
        if handle.is_invalid() {
            return None;
        }
        let mut reply = [0_u64; ROOM];
        let room = u32::try_from(size_of_val(&reply)).unwrap_or(0);
        // SAFETY: an open handle, no data and no options, and a buffer with
        // its size, all outliving the call.
        let answers = unsafe {
            IcmpSendEcho(
                handle,
                to,
                std::ptr::null(),
                0,
                std::ptr::null(),
                reply.as_mut_ptr().cast(),
                room,
                ECHO_WAIT,
            )
        };
        // SAFETY: opened above, closed once.
        let _ = unsafe { IcmpCloseHandle(handle) };
        let status = reply[0] >> 32;
        (answers > 0 && status == 0).then(|| u32::try_from(reply[1] & 0xFFFF_FFFF).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_goes_over_what_the_control_center_says() {
        assert_eq!(Over::of(true, false, 71), Over::Wifi);
        assert_eq!(Over::of(false, false, ETHERNET), Over::Cable);
        // KD-352: a phone network, whatever type its modem gives itself.
        for kind in [243, 244, ETHERNET, 0] {
            assert_eq!(Over::of(false, true, kind), Over::Cellular, "{kind}");
        }
        // A VPN: Windows' own, WireGuard's, a tunnel.
        for kind in [23, 53, 131, 0] {
            assert_eq!(Over::of(false, false, kind), Over::Other, "{kind}");
        }
    }

    #[test]
    fn a_vpn_is_shown_as_the_network_it_runs_over() {
        let wifi = (Over::Wifi, false);
        let cable = (Over::Cable, true);
        let vpn = (Over::Other, true);
        assert_eq!(beneath(Over::Other, &[vpn, cable, wifi]), Some(2));
        assert_eq!(beneath(Over::Other, &[vpn, cable]), Some(1));
        // A cable to a local network isn't what carries it.
        assert_eq!(beneath(Over::Other, &[vpn, (Over::Cable, false)]), None);
        assert_eq!(beneath(Over::Other, &[vpn, (Over::Cellular, true)]), None);
        for main in [Over::Wifi, Over::Cable, Over::Cellular] {
            assert_eq!(beneath(main, &[wifi, cable]), None, "{main:?}");
        }
    }

    #[test]
    fn only_a_network_of_ones_own_has_a_router_to_ask() {
        assert!(Over::Wifi.has_router() && Over::Cable.has_router());
        assert!(!Over::Cellular.has_router() && !Over::Other.has_router());
    }

    fn count(at: i64, down: u64, up: u64) -> Count {
        Count { at, down, up }
    }

    fn meter(counts: &[Count]) -> Meter {
        let mut meter = Meter::default();
        for one in counts {
            meter.add(*one);
        }
        meter
    }

    #[test]
    fn bytes_become_bits_a_second() {
        let trace = meter(&[count(0, 0, 0), count(2000, 21_050_000, 3_150_000)]).trace();
        assert_eq!(
            trace,
            [Speed {
                at: 2000,
                down: 84_200_000,
                up: 12_600_000
            }]
        );
    }

    #[test]
    fn one_reading_says_nothing_yet() {
        assert!(meter(&[count(0, 500, 500)]).trace().is_empty());
    }

    #[test]
    fn two_widgets_at_once_are_one_reading() {
        let trace = meter(&[count(0, 0, 0), count(2000, 100, 0), count(2003, 5000, 0)]).trace();
        assert_eq!(trace.len(), 1);
        assert_eq!(trace[0].down, 400);
    }

    #[test]
    fn a_pause_or_a_restarted_adapter_starts_over() {
        assert!(
            meter(&[count(0, 0, 0), count(20_000, 9000, 0)])
                .trace()
                .is_empty()
        );
        assert!(
            meter(&[count(0, 9000, 9000), count(2000, 10, 10)])
                .trace()
                .is_empty()
        );
        assert!(
            meter(&[count(5000, 0, 0), count(1000, 10, 10)])
                .trace()
                .is_empty()
        );
    }

    #[test]
    fn it_keeps_about_a_minute() {
        let counts: Vec<Count> = (0..100).map(|at| count(at * 2000, 0, 0)).collect();
        let trace = meter(&counts).trace();
        assert!(trace.len() <= 35, "{}", trace.len());
        assert!(198_000 - trace[0].at >= MINUTE);
    }
}
