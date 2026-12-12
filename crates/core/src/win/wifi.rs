//! The Wi-Fi adapter: off, joining, connected (to which network, how
//! strong) or not. The WLAN service calls back on its own thread when the
//! adapter's state, radio or signal changes, and Windows' network list when
//! connectivity changes; nothing polls.
//!
//! The network's name and signal bars come from the connection profile
//! (`Windows.Networking.Connectivity`), not from the WLAN connection
//! query, which Windows 11 24H2 keeps behind location access.

use std::ffi::c_void;

use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    L2_NOTIFICATION_DATA, WLAN_INTERFACE_INFO_LIST, WLAN_NOTIFICATION_SOURCE_ACM,
    WLAN_NOTIFICATION_SOURCE_MSM, WLAN_RADIO_STATE, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, WlanRegisterNotification,
    dot11_radio_state_off, wlan_intf_opcode_radio_state, wlan_notification_acm_scan_complete,
    wlan_notification_acm_scan_fail, wlan_notification_acm_scan_list_refresh,
};

use crate::tray::{Adapter, Wake, Wifi};

/// The WLAN client version for Windows Vista and later.
const WLAN_API_VERSION: u32 = 2;

/// An open WLAN service handle with its notifications, and the network
/// list watch. Dropped: no more callbacks.
pub struct WifiWatch {
    handle: HANDLE,
    _wake: Box<Wake>,
    network_token: Option<i64>,
}

// SAFETY: the WLAN handle may be used and closed from any thread; the boxed
// wake is Send + Sync.
unsafe impl Send for WifiWatch {}

impl WifiWatch {
    /// `None` when the WLAN service isn't there (a PC without Wi-Fi, or
    /// the service stopped): no tile.
    pub fn new(wake: Wake) -> Option<Self> {
        let mut version = 0;
        let mut handle = HANDLE::default();
        // SAFETY: valid out pointers for the negotiated version and handle.
        let opened =
            unsafe { WlanOpenHandle(WLAN_API_VERSION, None, &raw mut version, &raw mut handle) };
        if opened != ERROR_SUCCESS.0 {
            tracing::info!(opened, "Wi-Fi: no WLAN service, so no Wi-Fi tile");
            return None;
        }
        let wake = Box::new(wake);
        // SAFETY: the boxed wake outlives the registration: the handle is
        // closed in Drop before the box goes, which ends the callbacks.
        let registered = unsafe {
            WlanRegisterNotification(
                handle,
                WLAN_NOTIFICATION_SOURCE_ACM | WLAN_NOTIFICATION_SOURCE_MSM,
                true,
                Some(changed),
                Some(std::ptr::from_ref::<Wake>(&wake).cast()),
                None,
                None,
            )
        };
        if registered != ERROR_SUCCESS.0 {
            tracing::warn!(registered, "Wi-Fi: no change notifications");
        }
        let network_wake = Wake::clone(&wake);
        let network_token = NetworkInformation::NetworkStatusChanged(
            &NetworkStatusChangedEventHandler::new(move |_| {
                network_wake();
                Ok(())
            }),
        )
        .inspect_err(|err| tracing::warn!(%err, "Wi-Fi: no network list notifications"))
        .ok();
        Some(Self {
            handle,
            _wake: wake,
            network_token,
        })
    }

    /// The first Wi-Fi adapter now. `None` when there is none.
    pub fn wifi(&self) -> Option<Wifi> {
        let adapter = self.adapter()?;
        let network = if adapter == Adapter::State(1) {
            connected_network()
        } else {
            None
        };
        Some(Wifi::from_adapter(adapter, network))
    }

    fn adapter(&self) -> Option<Adapter> {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        // SAFETY: valid out pointer; the list is freed below.
        let listed = unsafe { WlanEnumInterfaces(self.handle, None, &raw mut list) };
        if listed != ERROR_SUCCESS.0 || list.is_null() {
            return None;
        }
        // SAFETY: the service filled `list` with at least the header.
        let count = unsafe { (*list).dwNumberOfItems };
        let first = (count > 0).then(|| {
            // SAFETY: `count` > 0, so the first entry is there.
            let info = unsafe { (*list).InterfaceInfo[0] };
            (info.InterfaceGuid, info.isState.0)
        });
        // SAFETY: allocated by WlanEnumInterfaces, freed once here.
        unsafe { WlanFreeMemory(list.cast()) };
        let (guid, state) = first?;
        if self.radio_off(&guid) {
            return Some(Adapter::RadioOff);
        }
        Some(Adapter::State(state))
    }

    fn radio_off(&self, guid: &windows::core::GUID) -> bool {
        let mut size = 0;
        let mut data: *mut c_void = std::ptr::null_mut();
        // SAFETY: valid out pointers; the data is freed below.
        let queried = unsafe {
            WlanQueryInterface(
                self.handle,
                guid,
                wlan_intf_opcode_radio_state,
                None,
                &raw mut size,
                &raw mut data,
                None,
            )
        };
        if queried != ERROR_SUCCESS.0 || data.is_null() {
            return false;
        }
        // SAFETY: the service returned a WLAN_RADIO_STATE for this opcode.
        let radio = unsafe { &*data.cast::<WLAN_RADIO_STATE>() };
        let phys = usize::try_from(radio.dwNumberOfPhys)
            .unwrap_or(0)
            .min(radio.PhyRadioState.len());
        // Off when every radio is off, in software or by the switch.
        let off = phys > 0
            && radio.PhyRadioState[..phys].iter().all(|phy| {
                phy.dot11SoftwareRadioState == dot11_radio_state_off
                    || phy.dot11HardwareRadioState == dot11_radio_state_off
            });
        // SAFETY: allocated by WlanQueryInterface, freed once here.
        unsafe { WlanFreeMemory(data) };
        off
    }
}

impl Drop for WifiWatch {
    fn drop(&mut self) {
        if let Some(token) = self.network_token.take() {
            let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
        }
        // SAFETY: opened in `new`, closed once; this also ends the WLAN
        // notifications before the wake is freed.
        let _ = unsafe { WlanCloseHandle(self.handle, None) };
    }
}

/// The connected Wi-Fi network's name and signal bars, if any.
fn connected_network() -> Option<(String, u8)> {
    let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
    let count = profiles.Size().ok()?;
    (0..count).find_map(|index| {
        let profile = profiles.GetAt(index).ok()?;
        if !profile.IsWlanConnectionProfile().ok()? {
            return None;
        }
        if profile.GetNetworkConnectivityLevel().ok()? == NetworkConnectivityLevel::None {
            return None;
        }
        let name = profile
            .ProfileName()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let bars = profile
            .GetSignalBars()
            .and_then(|bars| bars.Value())
            .unwrap_or(3);
        Some((name, bars))
    })
}

unsafe extern "system" fn changed(data: *mut L2_NOTIFICATION_DATA, context: *mut c_void) {
    if data.is_null() || context.is_null() {
        return;
    }
    // SAFETY: the WLAN service passes a valid notification for the call.
    let notification = unsafe { &*data };
    let scan = [
        wlan_notification_acm_scan_complete.0,
        wlan_notification_acm_scan_fail.0,
        wlan_notification_acm_scan_list_refresh.0,
    ];
    if notification.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM
        && scan
            .iter()
            .any(|code| u32::try_from(*code) == Ok(notification.NotificationCode))
    {
        // Background scans change nothing the tile shows.
        return;
    }
    // SAFETY: `context` is the boxed Wake set in `WifiWatch::new`, alive
    // until the handle is closed.
    let wake = unsafe { &*context.cast::<Wake>() };
    wake();
}
