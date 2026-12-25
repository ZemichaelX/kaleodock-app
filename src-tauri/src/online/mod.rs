//! The online widgets' commands, one file per service, each with typed
//! questions and answers. They are asked only while such a widget can be
//! seen; with none out, nothing here runs or goes online.

use kaleo_core::online::poll::Health;
use serde::{Deserialize, Serialize};
use specta::Type;

/// How the last try for a reading went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum OnlineHealth {
    /// The first is on its way.
    Waiting,
    Good,
    /// The service wasn't reached.
    Offline,
    /// It asked for fewer requests.
    Limited,
    /// It had a problem, or its answer didn't read.
    Refused,
    /// Its answers have a form this version doesn't know.
    Changed,
    /// It answers with data that was made long ago; `updated_ms` is when.
    Old,
    /// It has no such thing, or doesn't let this account see it.
    Missing,
    SignedOut,
}

impl From<Health> for OnlineHealth {
    fn from(health: Health) -> Self {
        match health {
            Health::Waiting => Self::Waiting,
            Health::Good => Self::Good,
            Health::Offline => Self::Offline,
            Health::Limited => Self::Limited,
            Health::Refused => Self::Refused,
            Health::Changed => Self::Changed,
            Health::Old => Self::Old,
            Health::Missing => Self::Missing,
            Health::SignedOut => Self::SignedOut,
        }
    }
}

/// Milliseconds as the page's numbers.
#[expect(
    clippy::cast_precision_loss,
    reason = "ms since 1970 fit an f64 for 285,000 years"
)]
pub(crate) fn ms(value: i64) -> f64 {
    value as f64
}

/// Whether the PC's clock is wrong, as far as the services have told.
pub(crate) fn clock_wrong() -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        });
    kaleo_core::online::time::wrong(now)
}

/// The latest reading of one thing, and when to ask for the next: a struct
/// for each command, for specta's bindings can't name a generic one yet.
macro_rules! online_reading {
    ($(#[$doc:meta])* $name:ident, $value:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, serde::Serialize, specta::Type)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            /// The last one that came through, however old.
            pub value: Option<$value>,
            /// ms since 1970; 0 never.
            pub updated_ms: f64,
            pub health: $crate::online::OnlineHealth,
            /// ms since 1970; asking before it gives the same.
            pub next_ms: f64,
            /// This PC's clock is wrong, by what a service said.
            pub clock_wrong: bool,
        }

        impl $name {
            fn of<V>(
                reading: kaleo_core::online::desk::Reading<V>,
                view: impl FnOnce(V) -> $value,
            ) -> Self {
                Self {
                    value: reading.value.map(view),
                    updated_ms: $crate::online::ms(reading.updated_ms),
                    health: reading.health.into(),
                    next_ms: $crate::online::ms(reading.next_ms),
                    clock_wrong: $crate::online::clock_wrong(),
                }
            }

            /// Where there is no Windows, or no thread to ask on.
            const fn none() -> Self {
                Self {
                    value: None,
                    updated_ms: 0.0,
                    health: $crate::online::OnlineHealth::Offline,
                    next_ms: 0.0,
                    clock_wrong: false,
                }
            }
        }
    };
}

pub mod deploys;
pub mod feeds;
pub mod github;
pub mod history;
pub mod key;
pub mod latency;
pub mod obs;
#[cfg(windows)]
mod parts;
pub mod rates;
pub mod weather;
