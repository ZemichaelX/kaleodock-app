//! A new place in the track that plays, as Mini player's bar asks for it.
//! The app that plays may refuse: Windows says so, and nothing moves.
#![cfg(windows)]

use tracing::debug;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
use windows::core::Result;

use super::com::Com;

/// Windows counts a track in ticks of 100 nanoseconds.
const TICKS: f64 = 10_000.0;

/// Moves the track Windows calls current to `ms`. Waits for the app's
/// answer: not for the main thread.
pub fn to(ms: f64) -> bool {
    let _com = Com::enter();
    ask(ms)
        .inspect_err(|err| debug!(%err, "seek: the app didn't take it"))
        .unwrap_or_default()
}

fn ask(ms: f64) -> Result<bool> {
    // A track is far shorter than the whole numbers an f64 holds.
    #[allow(clippy::cast_possible_truncation)]
    let ticks = (ms.max(0.0) * TICKS) as i64;
    let session = Manager::RequestAsync()?.join()?.GetCurrentSession()?;
    session.TryChangePlaybackPositionAsync(ticks)?.join()
}
