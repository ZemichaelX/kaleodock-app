//! Windows' light and dark, for the Dark mode command (owner, 2026-12-22,
//! docs/decisions.md): it writes the two per-user values Windows Settings
//! writes, then tells the open windows. A press is the user's own choice,
//! so it stays when Kaleo Dock ends: no journal, nothing put back.
#![cfg(windows)]

use kaleo_core::win::theme;
use tracing::{info, warn};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::{HSTRING, w};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
/// What apps follow, then what the taskbar and Start follow.
const VALUES: [&str; 2] = ["AppsUseLightTheme", "SystemUsesLightTheme"];
/// The longest wait for one window, in milliseconds.
const WAIT: u32 = 1_000;

/// Whether apps are dark; none with a contrast theme on, which has its own
/// colours and no light or dark.
pub fn dark() -> Option<bool> {
    (!theme::high_contrast()).then(theme::apps_use_dark)
}

/// Makes Windows and its apps dark or light, and whether it did. Waits for
/// the open windows, so not on the main thread.
pub fn set(dark: bool) -> bool {
    if theme::high_contrast() {
        warn!("theme: a contrast theme is on, not switched");
        return false;
    }
    if let Err(err) = write(PERSONALIZE, dark) {
        warn!(%err, "theme: not switched");
        return false;
    }
    info!("theme: {}", if dark { "dark" } else { "light" });
    tell();
    true
}

fn write(path: &str, dark: bool) -> windows::core::Result<()> {
    let light = u32::from(!dark);
    let path = HSTRING::from(path);
    for name in VALUES {
        // SAFETY: strings and a DWORD that outlive the call, with its size.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &path,
                &HSTRING::from(name),
                REG_DWORD.0,
                Some((&raw const light).cast()),
                u32::try_from(size_of::<u32>()).unwrap_or(4),
            )
        };
        written.ok()?;
    }
    Ok(())
}

/// Tells every window, as Windows Settings does. A window that hangs is
/// passed over.
fn tell() {
    let what = w!("ImmersiveColorSet");
    // SAFETY: a static string; the call returns before anything else ends.
    let _ = unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            WAIT,
            None,
        )
    };
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use windows::Win32::System::Registry::RegDeleteTreeW;

    use super::super::registry::number;
    use super::*;

    /// In a key of its own, so the PC's theme stays as it is.
    #[test]
    fn it_writes_both_values() {
        let path = format!(r"Software\KaleoDockTest-{}", std::process::id());
        let read = || VALUES.map(|name| number(HKEY_CURRENT_USER, &path, name));
        write(&path, true).unwrap();
        let after_dark = read();
        write(&path, false).unwrap();
        let after_light = read();
        // SAFETY: a string that outlives the call; the key made above.
        let gone = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&path)) };
        assert_eq!(after_dark, [Some(0), Some(0)]);
        assert_eq!(after_light, [Some(1), Some(1)]);
        gone.ok().unwrap();
        assert_eq!(read(), [None, None]);
    }
}
