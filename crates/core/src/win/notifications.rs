//! Windows' notifications, read through the documented listener
//! (`Windows.UI.Notifications.Management.UserNotificationListener`), for
//! the bell's list (`crate::notifications`).
//!
//! What this relies on (docs/research-system-features.md, section 3):
//! without package identity the listener still answers a plain exe once
//! the user has turned on Windows' notification access switch, and its
//! change event does not work. So the list is read when it opens, never
//! watched, and Kaleo never asks for access or writes the switch: with
//! access off, `access` says so and `read` returns nothing.
//!
//! Each call can wait on Windows' notification service. Call them off the
//! UI thread.

use windows::ApplicationModel::AppInfo;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

use crate::notifications::{Access, Listener, WindowsNote};
use crate::outside;

/// Windows counts time in 100 ns steps from 1601; this is 1970 in ms from
/// there.
const EPOCH_MS: i64 = 11_644_473_600_000;

/// The listener of this user's session.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsListener;

fn listener() -> windows::core::Result<UserNotificationListener> {
    UserNotificationListener::Current()
}

/// The app's name as Windows shows it, or empty when it has none (an app
/// that is gone, or one without identity).
fn app_name(note: &UserNotification) -> String {
    note.AppInfo()
        .and_then(|app: AppInfo| app.DisplayInfo())
        .and_then(|info| info.DisplayName())
        .map(|name| outside::words(name.to_string()))
        .unwrap_or_default()
}

/// Windows' own id for the app (its `AppUserModelID`), which the app's
/// icon is read by; empty when it has none.
fn app_id(note: &UserNotification) -> String {
    note.AppInfo()
        .and_then(|app: AppInfo| app.AppUserModelId())
        .map(|id| id.to_string())
        .unwrap_or_default()
}

/// One of Windows' notifications as the list takes it: its first line of
/// text is the title, the rest the body. `None` for one that can't be
/// read (it was removed meanwhile).
fn note(note: &UserNotification) -> Option<WindowsNote> {
    let id = note.Id().ok()?;
    let created = note.CreationTime().ok()?;
    let at_ms = u64::try_from(created.UniversalTime / 10_000 - EPOCH_MS).unwrap_or(0);
    let generic = KnownNotificationBindings::ToastGeneric().ok()?;
    let binding = note
        .Notification()
        .ok()?
        .Visual()
        .ok()?
        .GetBinding(&generic)
        .ok()?;
    let mut lines = binding
        .GetTextElements()
        .ok()?
        .into_iter()
        .filter_map(|text| text.Text().ok())
        .map(|text| text.to_string());
    let title = outside::words(lines.next().unwrap_or_default());
    let body = outside::words(lines.collect::<Vec<_>>().join(" "));
    Some(WindowsNote {
        id,
        app: app_name(note),
        app_id: app_id(note),
        title,
        body,
        at_ms,
    })
}

impl Listener for WindowsListener {
    fn access(&self) -> Access {
        match listener().and_then(|listener| listener.GetAccessStatus()) {
            Ok(UserNotificationListenerAccessStatus::Allowed) => Access::Allowed,
            _ => Access::Denied,
        }
    }

    fn read(&self) -> Vec<WindowsNote> {
        let read = listener()
            .and_then(|listener| listener.GetNotificationsAsync(NotificationKinds::Toast))
            .and_then(|reading| reading.join());
        match read {
            Ok(notes) => notes.into_iter().filter_map(|each| note(&each)).collect(),
            Err(err) => {
                // The code only: a notification's words never reach the log.
                tracing::warn!(code = ?err.code(), "notifications: Windows did not give its list");
                Vec::new()
            }
        }
    }

    fn remove(&self, id: u32) {
        if let Err(err) = listener().and_then(|listener| listener.RemoveNotification(id)) {
            tracing::warn!(code = ?err.code(), "notifications: Windows kept the notification");
        }
    }

    fn clear(&self) {
        if let Err(err) = listener().and_then(|listener| listener.ClearNotifications()) {
            tracing::warn!(code = ?err.code(), "notifications: Windows kept its notifications");
        }
    }
}
