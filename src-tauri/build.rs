fn main() {
    // Only the commands listed here exist for the UI, and each one must also
    // be granted to a window in capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "click_app",
        "dock_ready",
        "dock_settled",
        "get_app_icons",
        "get_apps",
        "get_dock_placement",
        "launch_app",
        "open_app_menu",
        "open_dock_menu",
        "report_hover_frame",
        "set_dock_active",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap_or_else(
        |err| {
            println!("cargo::error=tauri build step failed: {err}");
        },
    );
}
