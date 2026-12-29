//! Auto-update: a quiet look at most once a day, a download in the
//! background, and a restart only when the user asks. How an update is checked,
//! installed and undone is `kaleo_core::update`; this is the app's side.
//!
//! The owner turns updates on at build time with `KALEO_UPDATE_URL` (where
//! the manifest is) and `KALEO_UPDATE_PUBLIC_KEY` (what `tauri signer` made).
//! A build without both has no updates: nothing here goes online, and the
//! Settings window doesn't mention them.
//!
//! What goes online: a request for the manifest, the same for everyone, and
//! the download of a newer version. Nothing about the user or the PC.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[cfg(windows)]
mod request;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{guard_from_args, ready, restart, start, started, turned_on};

/// Where updates stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum UpdatePhase {
    /// This build has no updates.
    #[default]
    Off,
    /// Not looked yet since the start.
    Waiting,
    Looking,
    /// This is the latest version.
    Latest,
    /// Downloaded and checked: installed when the user restarts.
    Ready,
    /// The look or the download failed.
    Unreachable,
    /// The restart was asked for and could not begin. Nothing changed.
    Refused,
}

/// What stood in the way of an update that was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpdateRefusal {
    NoRoom {
        mb: u32,
    },
    /// Another program holds one of the files.
    Held,
}

/// A version that was tried and isn't there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFailure {
    pub version: String,
    /// It installed and didn't start; otherwise it didn't install.
    pub installed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    pub phase: UpdatePhase,
    /// The version that is ready.
    pub version: Option<String>,
    pub failed: Option<UpdateFailure>,
    /// With [`UpdatePhase::Refused`], when it is known.
    pub refusal: Option<UpdateRefusal>,
}

/// Updates stand differently now.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct UpdateChanged(pub UpdateView);

/// Where updates stand; then the page follows [`UpdateChanged`].
#[tauri::command]
#[specta::specta]
pub async fn read_update() -> UpdateView {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(win::view)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        UpdateView::default()
    }
}

/// "Check now".
#[tauri::command]
#[specta::specta]
pub async fn check_update() {
    #[cfg(windows)]
    win::look_now().await;
}

/// "Restart to update".
#[tauri::command]
#[specta::specta]
pub fn restart_to_update() {
    #[cfg(windows)]
    win::restart();
}
