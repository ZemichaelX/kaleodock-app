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

/// A connection in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub wireless: bool,
    /// The internet goes over this one.
    pub main: bool,
    /// The network's name, as Windows shows it.
    pub name: String,
    /// Wi-Fi with encryption; none when Windows doesn't say.
    pub secured: Option<bool>,
    /// Wi-Fi's signal, 0 to 5.
    pub bars: Option<u8>,
    pub internet: bool,
    /// What the adapter agreed on, in bits a second.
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

    use super::{Count, Link, Meter};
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
    /// the same. `since` asks for the bytes used since then too. Can take
    /// half a second the first time: not for the main thread.
    pub fn read(since: Option<i64>) -> Vec<Link> {
        let main = NetworkInformation::GetInternetConnectionProfile().ok();
        let main_adapter = main.as_ref().and_then(|profile| adapter(profile).ok());
        let mut profiles: Vec<ConnectionProfile> = main.into_iter().collect();
        if let Some(wifi) = wifi_profile()
            && adapter(&wifi).ok() != main_adapter
        {
            profiles.push(wifi);
        }
        profiles
            .iter()
            .filter_map(|profile| {
                let id = adapter(profile).ok()?;
                link(profile, id, Some(id) == main_adapter, since)
                    .inspect_err(|err| debug!(%err, "network: a connection went away"))
                    .ok()
            })
            .collect()
    }

    fn adapter(profile: &ConnectionProfile) -> Result<GUID> {
        profile.NetworkAdapter()?.NetworkAdapterId()
    }

    /// The Wi-Fi network that is connected.
    fn wifi_profile() -> Option<ConnectionProfile> {
        NetworkInformation::GetConnectionProfiles()
            .ok()?
            .into_iter()
            .find(|profile| {
                profile.IsWlanConnectionProfile() == Ok(true)
                    && profile
                        .GetNetworkConnectivityLevel()
                        .is_ok_and(|level| level != NetworkConnectivityLevel::None)
            })
    }

    fn link(profile: &ConnectionProfile, id: GUID, main: bool, since: Option<i64>) -> Result<Link> {
        let wireless = profile.IsWlanConnectionProfile()?;
        let (first, most) = count(id)?;
        let mut trace = measured(id, first);
        if trace.is_empty() {
            // The first reading has nothing to compare with.
            std::thread::sleep(Duration::from_secs(1));
            trace = measured(id, count(id)?.0);
        }
        Ok(Link {
            wireless,
            main,
            name: profile.ProfileName()?.to_string(),
            secured: if wireless { secured(profile) } else { None },
            bars: wireless
                .then(|| profile.GetSignalBars().and_then(|bars| bars.Value()).ok())
                .flatten(),
            internet: profile.GetNetworkConnectivityLevel()?
                == NetworkConnectivityLevel::InternetAccess,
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
        /// Mtu to `MediaConnectState`.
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
            && std::mem::offset_of!(Row, received) == 1208
            && std::mem::offset_of!(Row, sent) == 1280
    );

    windows::core::link!("iphlpapi.dll" "system" fn ConvertInterfaceGuidToLuid(guid: *const GUID, luid: *mut u64) -> u32);
    windows::core::link!("iphlpapi.dll" "system" fn GetIfEntry2(row: *mut Row) -> u32);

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
        Ok((count, row.receive_speed))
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
    /// network: nothing goes out to the internet. Waits for it: not for the
    /// main thread.
    pub fn router() -> Option<u32> {
        // Held while it asks, so that two widgets ask once.
        let mut kept = ROUTER.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, answer)) = *kept
            && (0..ECHO_EVERY).contains(&(now() - at))
        {
            return answer;
        }
        let answer = gateway().and_then(echo);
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
