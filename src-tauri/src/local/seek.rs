//! A new place in the track that plays, as Mini player's bar asks for it.
//! The app that plays may refuse: Windows says so, and nothing moves.
#![cfg(windows)]

use tracing::debug;

/// Moves the track that is shown to `ms`: Now playing's thread asks its
/// player, which need not be the one Windows calls current (KD-420). Waits
/// for the answer: not for the main thread.
pub fn to(ms: f64) -> bool {
    // A track is far shorter than the whole numbers an f64 holds.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let taken = crate::now_playing::seek(ms.max(0.0) as u64);
    if !taken {
        debug!("seek: the app didn't take it");
    }
    taken
}
