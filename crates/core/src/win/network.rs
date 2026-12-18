//! Windows' network list (`Windows.Networking.Connectivity`): a wake when
//! connectivity changes, and the wired connection for the network tile.
//! The callback runs on Windows' thread and only calls its [`Wake`].

use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
    NetworkStatusChangedEventHandler,
};

use crate::tray::{Wake, Wired};

/// IANA's interface type for Ethernet.
const ETHERNET: u32 = 6;

/// Calls `wake` whenever a connection comes, goes or changes how far it
/// reaches, until dropped.
pub struct NetworkWatch {
    token: Option<i64>,
}

impl NetworkWatch {
    pub fn new(wake: Wake) -> Self {
        let token = NetworkInformation::NetworkStatusChanged(
            &NetworkStatusChangedEventHandler::new(move |_| {
                wake();
                Ok(())
            }),
        )
        .inspect_err(|err| tracing::warn!(%err, "network: no change notifications"))
        .ok();
        Self { token }
    }
}

impl Drop for NetworkWatch {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
        }
    }
}

/// The wired connection Windows has now, if any: the one the internet
/// goes over, else any wired one that reaches at least the local network.
pub fn wired() -> Option<Wired> {
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile()
        && let Some(internet) = wired_reach(&profile)
    {
        return Some(Wired {
            internet,
            preferred: true,
        });
    }
    let profiles = NetworkInformation::GetConnectionProfiles().ok()?;
    let count = profiles.Size().ok()?;
    (0..count).find_map(|index| {
        let profile = profiles.GetAt(index).ok()?;
        wired_reach(&profile).map(|internet| Wired {
            internet,
            preferred: false,
        })
    })
}

/// For a wired profile that is connected: whether it reaches the internet.
fn wired_reach(profile: &ConnectionProfile) -> Option<bool> {
    let kind = profile.NetworkAdapter().ok()?.IanaInterfaceType().ok()?;
    if kind != ETHERNET {
        return None;
    }
    match profile.GetNetworkConnectivityLevel().ok()? {
        NetworkConnectivityLevel::None => None,
        NetworkConnectivityLevel::InternetAccess => Some(true),
        _ => Some(false),
    }
}
