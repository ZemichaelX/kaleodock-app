//! The dock's right-click menu. Native, so it costs no web view.

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

const COPY_DIAGNOSTICS: &str = "copy-diagnostics";
const QUIT: &str = "quit";

pub fn popup<R: Runtime>(window: &WebviewWindow<R>) {
    let built = (|| {
        let app = window.app_handle();
        let copy = MenuItem::with_id(
            app,
            COPY_DIAGNOSTICS,
            "Copy diagnostics",
            true,
            None::<&str>,
        )?;
        let separator = PredefinedMenuItem::separator(app)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit Kaleo Dock", true, None::<&str>)?;
        Menu::with_items(app, &[&copy, &separator, &quit])
    })();
    match built {
        Ok(menu) => {
            if let Err(err) = window.popup_menu(&menu) {
                tracing::warn!(%err, "could not open the dock menu");
            }
        }
        Err(err) => tracing::warn!(%err, "could not build the dock menu"),
    }
}

pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: &MenuEvent) {
    #[cfg(windows)]
    if crate::apps::on_menu_event(event) {
        return;
    }
    match event.id().as_ref() {
        COPY_DIAGNOSTICS => crate::diagnostics::copy_to_clipboard(app),
        QUIT => {
            tracing::info!("quit from the menu");
            crate::quit(app);
        }
        _ => {}
    }
}
