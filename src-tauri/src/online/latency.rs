//! Latency: pings to a server the user picked. How often and what is kept
//! is `kaleo_core::online::ping`.

use kaleo_core::online::ping::{Found, Sample, Trend};
use serde::Serialize;
use specta::Type;

use super::ms;

/// The last five minutes of a server.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LatencyTrend {
    /// Oldest first.
    pub samples: Vec<LatencySample>,
    /// The name of the network this PC is on.
    pub network: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LatencySample {
    /// ms since 1970.
    pub at: f64,
    /// How long the answer took; `None` when none came.
    pub ms: Option<u32>,
}

impl From<Trend> for LatencyTrend {
    fn from(trend: Trend) -> Self {
        Self {
            samples: trend
                .samples
                .into_iter()
                .map(|Sample { at, ms: took }| LatencySample {
                    at: ms(at),
                    ms: took,
                })
                .collect(),
            network: trend.network,
        }
    }
}

/// Whether an address the user typed can be followed.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum LatencyFound {
    Host {
        host: String,
    },
    /// Not an address of a server.
    NoAddress,
    /// No server has this name.
    NotFound,
    /// It is there, but doesn't answer pings.
    Silent,
    Offline,
}

impl From<Found> for LatencyFound {
    fn from(found: Found) -> Self {
        match found {
            Found::Host(host) => Self::Host { host },
            Found::NoAddress => Self::NoAddress,
            Found::NotFound => Self::NotFound,
            Found::Silent => Self::Silent,
            Found::Offline => Self::Offline,
        }
    }
}

online_reading!(LatencyReading, LatencyTrend);

/// The server's last five minutes, with a new ping when one is due.
#[tauri::command]
#[specta::specta]
pub async fn latency_trend(host: String) -> LatencyReading {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            PINGS.read(&host).map_or(LatencyReading::none(), |reading| {
                LatencyReading::of(reading, Into::into)
            })
        })
        .await
        .unwrap_or(LatencyReading::none())
    }
    #[cfg(not(windows))]
    {
        drop(host);
        std::future::ready(LatencyReading::none()).await
    }
}

/// Tries an address the user typed, with one or two pings.
#[tauri::command]
#[specta::specta]
pub async fn latency_find(address: String) -> LatencyFound {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || PINGS.find(&address).into())
            .await
            .unwrap_or(LatencyFound::Offline)
    }
    #[cfg(not(windows))]
    {
        drop(address);
        std::future::ready(LatencyFound::Offline).await
    }
}

/// Windows is back on the network: the next ping goes at once.
#[tauri::command]
#[specta::specta]
pub fn latency_back_online() {
    #[cfg(windows)]
    PINGS.back_online();
}

#[cfg(windows)]
static PINGS: kaleo_core::online::ping::Pings = kaleo_core::online::ping::Pings::new(
    &kaleo_core::online::icmp::WindowsPinger,
    &super::parts::Now,
);
