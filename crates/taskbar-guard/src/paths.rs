//! Where Kaleo Dock keeps its files. Everything lives under one per-user
//! folder, so uninstall can remove it in one step.

use std::path::PathBuf;

/// Folder name under `%LOCALAPPDATA%`.
pub const APP_DIR_NAME: &str = "KaleoDock";

/// `%LOCALAPPDATA%\KaleoDock`, or a folder under the temp dir if the variable
/// is missing (it never is on a normal Windows session).
#[must_use]
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(APP_DIR_NAME)
}

/// `<data dir>\logs`.
#[must_use]
pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}
