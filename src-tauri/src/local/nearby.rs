//! The Wi-Fi networks in reach, for the Wi-Fi widget at L, and joining one
//! that this PC has joined before.
//!
//! Windows 11 keeps this list behind location access, because the names
//! can tell where a PC is. So it is read only when the user presses for
//! it, never on a timer, and nothing of it is kept or logged.

/// A network in reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub name: String,
    /// 0 to 100.
    pub signal: u8,
    pub secured: bool,
    /// The settings Windows saved for it; empty when it never joined.
    pub profile: String,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nearby {
    /// The strongest first, the connected one at the top.
    Found(Vec<Network>),
    /// Windows keeps the list to itself: location access is off.
    Denied,
    /// No Wi-Fi, or it is off.
    Off,
}

/// Windows lists a network once per profile and once without; hidden ones
/// have no name. One row each, the best of what is said about it.
#[cfg_attr(not(windows), allow(dead_code))]
fn tidy(found: Vec<Network>) -> Vec<Network> {
    let mut list: Vec<Network> = Vec::new();
    for one in found.into_iter().filter(|one| !one.name.is_empty()) {
        match list.iter_mut().find(|other| other.name == one.name) {
            Some(same) => {
                same.signal = same.signal.max(one.signal);
                same.secured |= one.secured;
                if same.profile.is_empty() {
                    same.profile = one.profile;
                }
                same.connected |= one.connected;
            }
            None => list.push(one),
        }
    }
    list.sort_by_key(|one| (!one.connected, std::cmp::Reverse(one.signal)));
    list
}

#[cfg(windows)]
pub use system::{join, read};

#[cfg(windows)]
mod system {
    use std::ffi::c_void;

    use kaleo_core::outside;
    use tracing::{info, warn};
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS, HANDLE};
    use windows::Win32::NetworkManagement::WiFi::{
        WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_LIST,
        WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
        WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan,
    };
    use windows::core::{GUID, PCWSTR};

    use super::{Nearby, Network, tidy};

    /// The WLAN client version for Windows Vista and later.
    const VERSION: u32 = 2;

    /// The WLAN service and its first adapter. Dropped: closed.
    struct Service {
        handle: HANDLE,
        adapter: GUID,
    }

    impl Service {
        fn open() -> Option<Self> {
            let mut version = 0;
            let mut handle = HANDLE::default();
            // SAFETY: two locals to fill.
            let opened =
                unsafe { WlanOpenHandle(VERSION, None, &raw mut version, &raw mut handle) };
            if opened != ERROR_SUCCESS.0 {
                return None;
            }
            // Closed from here on, whatever happens.
            let mut service = Self {
                handle,
                adapter: GUID::zeroed(),
            };
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            // SAFETY: an open handle and a local to fill; freed below.
            let listed = unsafe { WlanEnumInterfaces(handle, None, &raw mut list) };
            if listed != ERROR_SUCCESS.0 || list.is_null() {
                return None;
            }
            // SAFETY: the service filled at least the header.
            let any = unsafe { (*list).dwNumberOfItems } > 0;
            if any {
                // SAFETY: there is at least one entry.
                service.adapter = unsafe { (*list).InterfaceInfo[0] }.InterfaceGuid;
            }
            // SAFETY: the service made it; freed once.
            unsafe { WlanFreeMemory(list.cast()) };
            any.then_some(service)
        }
    }

    impl Drop for Service {
        fn drop(&mut self) {
            // SAFETY: opened in `open`, closed once.
            let _ = unsafe { WlanCloseHandle(self.handle, None) };
        }
    }

    /// What Windows found around it, and has it look again: ask once more
    /// after a few seconds for what that brings. Windows may ask the user
    /// for location access here.
    pub fn read() -> Nearby {
        let Some(service) = Service::open() else {
            return Nearby::Off;
        };
        // SAFETY: an open handle and its adapter; no filters.
        let _ = unsafe { WlanScan(service.handle, &raw const service.adapter, None, None, None) };
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        // SAFETY: an open handle, its adapter and a local to fill; freed below.
        let listed = unsafe {
            WlanGetAvailableNetworkList(
                service.handle,
                &raw const service.adapter,
                0,
                None,
                &raw mut list,
            )
        };
        if listed == ERROR_ACCESS_DENIED.0 {
            info!("nearby: Windows keeps the networks behind location access");
            return Nearby::Denied;
        }
        if listed != ERROR_SUCCESS.0 || list.is_null() {
            info!(listed, "nearby: no networks from Windows");
            return Nearby::Off;
        }
        // SAFETY: the service filled the header.
        let count = unsafe { (*list).dwNumberOfItems };
        // SAFETY: only the address of the entries, which follow the header.
        let first = unsafe { &raw const (*list).Network }.cast::<WLAN_AVAILABLE_NETWORK>();
        // SAFETY: `count` entries, there until the list is freed.
        let entries =
            unsafe { std::slice::from_raw_parts(first, usize::try_from(count).unwrap_or(0)) };
        let found = entries
            .iter()
            .map(|entry| {
                let ssid = &entry.dot11Ssid;
                let length = usize::try_from(ssid.uSSIDLength)
                    .unwrap_or(0)
                    .min(ssid.ucSSID.len());
                Network {
                    name: outside::words(
                        String::from_utf8_lossy(&ssid.ucSSID[..length]).into_owned(),
                    ),
                    signal: u8::try_from(entry.wlanSignalQuality.min(100)).unwrap_or(100),
                    secured: entry.bSecurityEnabled.as_bool(),
                    profile: text(&entry.strProfileName),
                    connected: entry.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                }
            })
            .collect();
        // SAFETY: the service made it; `found` holds copies.
        unsafe { WlanFreeMemory(list.cast()) };
        Nearby::Found(tidy(found))
    }

    fn text(wide: &[u16]) -> String {
        let end = wide.iter().position(|unit| *unit == 0);
        String::from_utf16_lossy(&wide[..end.unwrap_or(wide.len())])
    }

    /// `WLAN_CONNECTION_PARAMETERS`.
    #[repr(C)]
    struct Join {
        /// 0: by the profile Windows saved.
        mode: i32,
        profile: PCWSTR,
        ssid: *const c_void,
        stations: *const c_void,
        /// 1: an ordinary network with a router.
        kind: i32,
        flags: u32,
    }

    windows::core::link!("wlanapi.dll" "system" fn WlanConnect(handle: HANDLE, adapter: *const GUID, join: *const Join, reserved: *const c_void) -> u32);

    /// Joins a network this PC has joined before, by the settings Windows
    /// saved for it, as Windows' own list does. False when Windows refuses.
    pub fn join(profile: &str) -> bool {
        let Some(service) = Service::open() else {
            return false;
        };
        let profile: Vec<u16> = profile.encode_utf16().chain([0]).collect();
        let join = Join {
            mode: 0,
            profile: PCWSTR(profile.as_ptr()),
            ssid: std::ptr::null(),
            stations: std::ptr::null(),
            kind: 1,
            flags: 0,
        };
        // SAFETY: an open handle, its adapter, and the parameters with the
        // name they point to, all outliving the call.
        let asked = unsafe {
            WlanConnect(
                service.handle,
                &raw const service.adapter,
                &raw const join,
                std::ptr::null(),
            )
        };
        if asked != ERROR_SUCCESS.0 {
            warn!(asked, "nearby: Windows did not join the network");
        }
        asked == ERROR_SUCCESS.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, signal: u8) -> Network {
        Network {
            name: name.into(),
            signal,
            secured: true,
            profile: String::new(),
            connected: false,
        }
    }

    #[test]
    fn a_network_is_listed_once() {
        let known = Network {
            profile: "Studio 5G".into(),
            connected: true,
            ..network("Studio 5G", 80)
        };
        let list = tidy(vec![network("Studio 5G", 82), known, network("", 90)]);
        assert_eq!(list.len(), 1);
        assert!(list[0].profile == "Studio 5G" && list[0].connected);
        assert_eq!(list[0].signal, 82);
    }

    #[test]
    fn the_connected_one_leads_then_the_strongest() {
        let here = Network {
            connected: true,
            ..network("Here", 40)
        };
        let list = tidy(vec![network("Far", 10), network("Near", 90), here]);
        let names: Vec<&str> = list.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["Here", "Near", "Far"]);
    }
}
