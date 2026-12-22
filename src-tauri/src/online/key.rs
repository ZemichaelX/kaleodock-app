//! Where an account that is one key stands, as the pages see it: Vercel's
//! and `CoinGecko`'s pasted ones, and Netlify's after its sign-in. The key
//! itself never goes to a page.

use kaleo_core::online::key::{Stand, Why};
use serde::{Deserialize, Serialize};
use specta::Type;

/// Why connecting didn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeyFailure {
    /// The service doesn't know the key.
    Key,
    /// Nobody said yes in the browser in time.
    Expired,
    Offline,
    Refused,
    /// Windows didn't keep the key.
    NotKept,
    /// This build has no app ID for the service.
    NotSetUp,
}

/// Where the account stands: the widgets' Connect states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum KeyAccount {
    Out {
        failure: Option<KeyFailure>,
    },
    Asking,
    /// Waiting for the user to say yes in the browser.
    Browser,
    In,
    /// The service no longer takes the key.
    Ended,
}

impl From<Stand> for KeyAccount {
    fn from(stand: Stand) -> Self {
        match stand {
            Stand::Out(why) => Self::Out {
                failure: why.map(|why| match why {
                    Why::Key => KeyFailure::Key,
                    Why::Expired => KeyFailure::Expired,
                    Why::Offline => KeyFailure::Offline,
                    Why::Refused => KeyFailure::Refused,
                    Why::NotKept => KeyFailure::NotKept,
                }),
            },
            Stand::Asking => Self::Asking,
            Stand::Browser => Self::Browser,
            Stand::In => Self::In,
            Stand::Ended => Self::Ended,
        }
    }
}
