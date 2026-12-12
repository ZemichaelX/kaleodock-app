fn main() {
    // Only the commands listed here exist for the UI, and each one must also
    // be granted to a window in capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "click_app",
        "close_window",
        "dock_pressed",
        "dock_ready",
        "dock_settled",
        "drag_app",
        "drag_outside",
        "drag_started",
        "flyout_drawn",
        "focus_window",
        "get_app_icons",
        "get_apps",
        "get_dock_placement",
        "get_drag_threshold",
        "get_flyout",
        "get_menu",
        "get_preview",
        "get_solid",
        "get_tray",
        "hide_preview",
        "hide_tooltip",
        "menu_choose",
        "menu_drawn",
        "open_app_menu",
        "open_clock_menu",
        "open_dock_menu",
        "open_start",
        "open_tray_tile",
        "preview_drawn",
        "report_hover_frame",
        "report_motion",
        "return_keyboard",
        "scroll_preview",
        "set_dock_active",
        "set_muted",
        "set_preview_hovered",
        "set_volume",
        "show_preview",
        "show_tooltip",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap_or_else(
        |err| {
            println!("cargo::error=tauri build step failed: {err}");
        },
    );
}
