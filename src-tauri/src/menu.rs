//! The dock's right-click menus: native, so they cost no web view, and
//! placed beside the dock, a small gap away, so they never cover it.

use tauri::{AppHandle, Runtime};

#[cfg(windows)]
pub use kaleo_core::win::menu::Entry;

#[cfg(windows)]
const COPY_DIAGNOSTICS: u32 = 1;
#[cfg(windows)]
const QUIT: u32 = 2;

/// Opens the dock's own menu. Call it off the IPC callback (see
/// `ipc::off_ipc_callback`).
pub fn open_dock_menu<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(windows)]
    {
        let entries = vec![
            Entry::Item {
                id: COPY_DIAGNOSTICS,
                label: "Copy diagnostics".into(),
            },
            Entry::Separator,
            Entry::Item {
                id: QUIT,
                label: "Quit Kaleo Dock".into(),
            },
        ];
        let handle = app.clone();
        show(app, entries, move |chosen| match chosen {
            COPY_DIAGNOSTICS => crate::diagnostics::copy_to_clipboard(&handle),
            QUIT => {
                tracing::info!("quit from the menu");
                crate::quit(&handle);
            }
            _ => {}
        });
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Shows `entries` beside the dock and hands the chosen item's id to
/// `chosen`. The window previews close first. The menu's loop runs on the
/// main thread, posted to the event loop: from here (never from inside a
/// web view callback, where it would hold the web views up).
#[cfg(windows)]
pub fn show<R: Runtime>(
    app: &AppHandle<R>,
    entries: Vec<Entry>,
    chosen: impl FnOnce(u32) + Send + 'static,
) {
    use tauri::Manager;

    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        crate::preview::hide_now();
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let Some(Ok(owner)) = handle
            .get_webview_window(crate::dock::LABEL)
            .map(|window| window.hwnd())
        else {
            return;
        };
        let at = kaleo_core::menu::place(
            dock.edge,
            dock.glass,
            kaleo_core::win::menu::pointer(),
            dock.scale,
        );
        if let Some(id) = kaleo_core::win::menu::track(owner, &entries, &at) {
            chosen(id);
        }
    });
    if let Err(err) = posted {
        tracing::warn!(%err, "could not open a menu");
    }
}
