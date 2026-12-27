//! The Settings window (Figma 653:47347): what its page can ask for, and
//! the window itself ([`win`]).
//!
//! The page shows settings.json as it is saved. A change goes where the
//! dock's own menu sends it, the one writer saves it, and the file's change
//! comes back to the page as [`SettingsChanged`], so a toggle never shows
//! what wasn't saved and the menu and the window never disagree.

use kaleo_core::appbar::DockSize;
#[cfg(any(windows, test))]
use kaleo_core::corners::DockCorners;
use kaleo_core::settings::DockHide;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

use crate::glass::{GlassName, ToneName};
use crate::ipc::{CornersChoice, DockEdge, DockSizeName, IslandChoice};

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{
    LABEL, open, open_about, open_library, open_scenes, tell, text_size_changed, windows_changed,
};

/// When the dock hides itself, as the page names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum HideChoice {
    Never,
    Always,
    InTheWay,
}

impl From<DockHide> for HideChoice {
    fn from(hide: DockHide) -> Self {
        match hide {
            DockHide::Never => Self::Never,
            DockHide::Always => Self::Always,
            DockHide::InTheWay => Self::InTheWay,
        }
    }
}

impl From<HideChoice> for DockHide {
    fn from(hide: HideChoice) -> Self {
        match hide {
            HideChoice::Never => Self::Never,
            HideChoice::Always => Self::Always,
            HideChoice::InTheWay => Self::InTheWay,
        }
    }
}

fn dock_size(size: DockSizeName) -> DockSize {
    match size {
        DockSizeName::S => DockSize::S,
        DockSizeName::M => DockSize::M,
        DockSizeName::L => DockSize::L,
    }
}

/// Every setting the window shows, as it is saved.
#[allow(clippy::struct_excessive_bools)] // Independent switches, one each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// The tone the user asked for, or the one picked from what was behind
    /// the window as it opened.
    pub dark: bool,
    pub hide: HideChoice,
    /// "Island": whether it lies over windows (KD-419).
    pub island: IslandChoice,
    /// "Position": the screen edge the dock is on.
    pub edge: DockEdge,
    pub size: DockSizeName,
    /// "Corners": how round the bar's are (KD-464).
    pub corners: CornersChoice,
    /// The slider of "Custom", for the size the dock has.
    pub corner_slider: CornerSlider,
    /// "Keep windows clear of the dock".
    pub reserve: bool,
    pub seconds: bool,
    /// Windows' regional format, and whether its clock is a 12 hour one: the
    /// page writes an example of the clock as the tile does.
    pub locale: String,
    pub hour12: bool,
    /// "Use Kaleo Dock's Alt+Tab".
    pub alt_tab: bool,
    pub start_with_windows: bool,
    pub check_for_updates: bool,
    pub glass: GlassName,
    pub tone: ToneName,
    /// Windows' transparency effects are on. Off, every glass is solid.
    pub transparency: bool,
    /// Energy saver is on, and every glass is solid until it goes off.
    pub energy_saver: bool,
    pub version: String,
    /// The commit this build is of; empty in a release.
    pub commit: String,
}

/// The slider that "Custom" opens. Everything but `depth` in thousandths of
/// it: where the slider begins and ends, where the named choices are on it,
/// and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CornerSlider {
    /// The bar's depth, in DIP.
    pub depth: u32,
    pub least: u16,
    pub slight: u16,
    pub rounded: u16,
    pub pill: u16,
    pub now: u16,
}

impl CornerSlider {
    #[cfg(any(windows, test))]
    fn of(corners: DockCorners, size: DockSize) -> Self {
        Self {
            depth: match size {
                DockSize::S => 48,
                DockSize::M => 62,
                DockSize::L => 76,
            },
            least: kaleo_core::corners::LEAST_SHARE,
            slight: DockCorners::Slight.share(size),
            rounded: DockCorners::Rounded.share(size),
            pill: DockCorners::Pill.share(size),
            now: corners.share(size),
        }
    }
}

/// The first letters of the commit this build is of, as git and GitHub show
/// it. Every build of ours says the same version until the release does.
#[cfg(any(windows, test))]
fn commit_of(whole: Option<&str>) -> String {
    whole.unwrap_or_default().trim().chars().take(8).collect()
}

#[cfg(windows)]
pub fn commit() -> String {
    commit_of(option_env!("KALEO_COMMIT"))
}

/// A setting was saved, by this window or anywhere else.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SettingsChanged(pub SettingsView);

/// One setting and its new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SettingChange {
    Hide(HideChoice),
    Island(IslandChoice),
    Edge(DockEdge),
    Size(DockSizeName),
    Corners(CornersChoice),
    /// The slider of "Custom" is being dragged: the dock shows these
    /// corners and nothing is saved. `Corners` ends it, and so does the
    /// window closing.
    TryCorners(u16),
    Reserve(bool),
    Seconds(bool),
    AltTab(bool),
    StartWithWindows(bool),
    CheckForUpdates(bool),
    Glass(GlassName),
    Tone(ToneName),
}

/// The settings as they are saved; then the page follows
/// [`SettingsChanged`]. `None` if the file can't be read now.
#[tauri::command]
#[specta::specta]
pub async fn read_settings() -> Option<SettingsView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(win::view)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Applies and saves one setting.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn change_setting(app: tauri::AppHandle, change: SettingChange) {
    #[cfg(windows)]
    win::change(&app, change);
    #[cfg(not(windows))]
    let _ = (app, change);
}

/// The page drew its first frame: the window shows.
#[tauri::command]
#[specta::specta]
pub fn settings_drawn() {
    #[cfg(windows)]
    win::drawn();
}

/// The title bar was pressed (`start`), or the pointer moved with it.
#[tauri::command]
#[specta::specta]
pub fn drag_settings(start: bool) {
    #[cfg(windows)]
    win::drag(start);
    #[cfg(not(windows))]
    let _ = start;
}

/// A press on the window while another one has the keyboard.
#[tauri::command]
#[specta::specta]
pub fn settings_pressed() {
    #[cfg(windows)]
    win::come_forward();
}

/// The minus button: the window goes, its page stays, and Settings in the
/// dock's menu brings it back as it was.
#[tauri::command]
#[specta::specta]
pub fn minimise_settings() {
    #[cfg(windows)]
    win::minimise();
}

#[tauri::command]
#[specta::specta]
pub fn close_settings() {
    #[cfg(windows)]
    win::close();
}

/// "Copy diagnostics", as in the dock's menu.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn copy_diagnostics(app: tauri::AppHandle) {
    crate::diagnostics::copy_to_clipboard(&app);
}

/// "Quit Kaleo Dock", as in the dock's menu: the taskbar comes back.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn quit_from_settings(app: tauri::AppHandle) {
    tracing::info!("quit from Settings");
    crate::quit(&app);
}

/// "Send feedback": an email to support in the user's own mail app, with
/// this version and Windows' filled in. Nothing is sent from here. Returns
/// whether a mail app answered; if none did, Settings shows the address.
#[tauri::command]
#[specta::specta]
pub async fn write_feedback() -> bool {
    // Off the calling thread: the shell can take a moment.
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            use kaleo_core::win::apps::shell;
            let version = env!("CARGO_PKG_VERSION");
            let commit = commit();
            let version = if commit.is_empty() {
                version.to_owned()
            } else {
                format!("{version} ({commit})")
            };
            let email = kaleo_core::feedback::email(&version, &kaleo_core::win::version::name());
            if let Err(err) = shell::open(&email, None, false) {
                tracing::warn!(%err, "feedback: no email opened");
                return false;
            }
            // Windows' own "pick an app" counts as opened, too.
            let answered = shell::has_app_for("mailto");
            if !answered {
                tracing::info!("feedback: no mail app on this PC");
            }
            answered
        })
        .await
        .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Copy, under "Write an email" when no mail app answered: puts support's
/// address on the clipboard. The page can't choose the text.
#[tauri::command]
#[specta::specta]
pub fn copy_support_address() {
    #[cfg(windows)]
    copy_address_with(crate::search::copy);
}

#[cfg(any(windows, test))]
fn copy_address_with(copy: impl FnOnce(String)) {
    copy(kaleo_core::feedback::ADDRESS.to_owned());
}

/// "Enter key": the license window, where a key is typed.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn open_license(app: tauri::AppHandle) {
    #[cfg(windows)]
    crate::license::open(&app);
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_support_address_is_copied() {
        let mut copied = Vec::new();
        copy_address_with(|text| copied.push(text));
        assert_eq!(copied, ["support@kaleodock.com"]);
    }

    #[test]
    fn a_build_says_its_commit_and_a_release_none() {
        let whole = "71dc554508dee45ba1ce3cb2ae79f3aea9747bd1";
        assert_eq!(commit_of(Some(whole)), "71dc5545");
        assert_eq!(commit_of(Some("")), "");
        assert_eq!(commit_of(None), "");
    }

    #[test]
    fn a_change_reads_as_the_page_sends_it() -> serde_json::Result<()> {
        for (sent, change) in [
            (
                r#"{"hide":"always"}"#,
                SettingChange::Hide(HideChoice::Always),
            ),
            (
                r#"{"island":"off"}"#,
                SettingChange::Island(IslandChoice::Off),
            ),
            (r#"{"size":"l"}"#, SettingChange::Size(DockSizeName::L)),
            (
                r#"{"corners":"pill"}"#,
                SettingChange::Corners(CornersChoice::Pill),
            ),
            (
                r#"{"corners":{"custom":322}}"#,
                SettingChange::Corners(CornersChoice::Custom(322)),
            ),
            (r#"{"tryCorners":322}"#, SettingChange::TryCorners(322)),
            (r#"{"altTab":true}"#, SettingChange::AltTab(true)),
            (
                r#"{"startWithWindows":false}"#,
                SettingChange::StartWithWindows(false),
            ),
            (
                r#"{"glass":"frost"}"#,
                SettingChange::Glass(GlassName::Frost),
            ),
            (
                r#"{"tone":"windows"}"#,
                SettingChange::Tone(ToneName::Windows),
            ),
        ] {
            assert_eq!(serde_json::from_str::<SettingChange>(sent)?, change);
        }
        Ok(())
    }

    #[test]
    fn the_slider_has_the_named_choices_where_the_dock_has_them() {
        for size in [DockSize::S, DockSize::M, DockSize::L] {
            let slider = CornerSlider::of(DockCorners::Slight, size);
            assert!((f64::from(slider.depth) - size.height()).abs() < f64::EPSILON);
            assert_eq!(slider.now, slider.slight);
            assert!(slider.least < slider.slight);
            assert!(slider.slight < slider.rounded && slider.rounded < slider.pill);
            assert_eq!(CornerSlider::of(DockCorners::Custom(322), size).now, 322);
        }
    }

    #[test]
    fn choices_go_both_ways() {
        for hide in [DockHide::Never, DockHide::Always, DockHide::InTheWay] {
            assert_eq!(DockHide::from(HideChoice::from(hide)), hide);
        }
        for island in kaleo_core::island::IslandMode::ALL {
            let shown = IslandChoice::from(island);
            assert_eq!(kaleo_core::island::IslandMode::from(shown), island);
        }
        for corners in DockCorners::ALL
            .into_iter()
            .chain([DockCorners::Custom(322)])
        {
            let shown = CornersChoice::from(corners);
            assert_eq!(DockCorners::from(shown), corners);
        }
        for size in [DockSize::S, DockSize::M, DockSize::L] {
            assert_eq!(dock_size(DockSizeName::from(size)), size);
        }
    }
}
