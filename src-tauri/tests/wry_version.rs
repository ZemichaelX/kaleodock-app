//! The early WebView2 environment (`src/preload.rs`) is made with the same
//! options wry makes its own with, copied from wry's `create_environment`.
//! WebView2 refuses a second set of options for one data folder, so a wry
//! that builds them differently would make the dock's first web view fail
//! (it recovers on the second try, but every start would pay for it).

/// The wry version `preload.rs` copies.
const COPIED_FROM: &str = "0.58.2";

#[test]
fn wry_is_the_version_the_preload_copies() -> Result<(), Box<dyn std::error::Error>> {
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.lock"))?;
    let versions: Vec<&str> = lock
        .split("[[package]]")
        .filter(|package| package.lines().any(|line| line.trim() == "name = \"wry\""))
        .filter_map(|package| {
            package
                .lines()
                .find_map(|line| line.trim().strip_prefix("version = \""))
                .and_then(|version| version.strip_suffix('"'))
        })
        .collect();
    assert_eq!(
        versions,
        [COPIED_FROM],
        "wry in Cargo.lock is no longer {COPIED_FROM}: compare src-tauri/src/preload.rs \
         (`environment`, `user_language`) with wry's create_environment \
         (src/webview2/mod.rs) again, then change COPIED_FROM here"
    );
    Ok(())
}
