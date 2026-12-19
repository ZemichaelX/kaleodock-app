//! Windows' quiet-hours setting: the shell object Windows' own Do Not
//! Disturb button uses (`IQuietHoursSettings`). Undocumented; tested from a
//! standard user on build 26100 (docs/research-system-features.md). Only its
//! first two methods are declared and called: read and set the profile by
//! name. Call on a thread that initialised COM.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey,
    RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, interface, w};

use crate::quiet::{QuietError, QuietHours};

/// The shell's quiet-hours settings class.
const CLSID_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf533_21fa_34f8_4b7f_b9a3_3618_77cb_94cf);

/// The macro's own code trips three pedantic lints; allowed here only.
#[allow(
    non_snake_case,
    clippy::inline_always,
    clippy::ref_as_ptr,
    clippy::transmute_ptr_to_ptr
)]
mod declared {
    use super::{HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, interface};

    #[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
    pub(super) unsafe trait IQuietHoursSettings: IUnknown {
        pub fn get_UserSelectedProfile(&self, profile: *mut PWSTR) -> HRESULT;
        pub fn put_UserSelectedProfile(&self, profile: PCWSTR) -> HRESULT;
    }
}

use declared::IQuietHoursSettings;

fn unavailable(err: &windows::core::Error) -> QuietError {
    QuietError::Unavailable(format!("{:#010x} {}", err.code().0, err.message()))
}

fn settings() -> Result<IQuietHoursSettings, QuietError> {
    // SAFETY: plain COM creation; fails cleanly if the class or the
    // interface is gone.
    unsafe { CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_ALL) }
        .map_err(|err| unavailable(&err))
}

/// One of Windows' quiet-hours objects, held and never called. A process
/// that changes the setting holds one through the change and for a few
/// seconds after it, as Windows' own button does from the long-lived shell
/// (the watchdog's `quiet_call` says why).
pub struct QuietHold {
    _settings: IQuietHoursSettings,
}

impl QuietHold {
    /// Makes the object. Call on a thread that initialised COM.
    ///
    /// # Errors
    /// When Windows' server doesn't answer or the class is gone.
    pub fn new() -> Result<Self, QuietError> {
        settings().map(|settings| Self {
            _settings: settings,
        })
    }
}

impl std::fmt::Debug for QuietHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("QuietHold")
    }
}

/// Windows' quiet-hours setting through the shell's own object.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShellQuietHours;

impl QuietHours for ShellQuietHours {
    fn profile(&self) -> Result<String, QuietError> {
        let settings = settings()?;
        let mut name = PWSTR::null();
        // SAFETY: `name` is a valid out pointer; on success it holds a
        // string the callee allocated with the COM allocator.
        unsafe { settings.get_UserSelectedProfile(&raw mut name) }
            .ok()
            .map_err(|err| unavailable(&err))?;
        if name.is_null() {
            return Err(QuietError::Unavailable("no profile".to_owned()));
        }
        // SAFETY: a non-null, NUL-terminated string from the call above.
        let text = unsafe { name.to_string() };
        // SAFETY: freed once, with the allocator that made it.
        unsafe { CoTaskMemFree(Some(name.as_ptr().cast())) };
        text.map_err(|err| QuietError::Unavailable(err.to_string()))
    }

    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        let settings = settings()?;
        let profile = HSTRING::from(profile);
        // SAFETY: `profile` is NUL-terminated and outlives the call.
        unsafe { settings.put_UserSelectedProfile(PCWSTR(profile.as_ptr())) }
            .ok()
            .map_err(|err| unavailable(&err))
    }
}

/// Where Windows saves the setting, in the user's `CloudStore`. A change to
/// any value under it, by Windows' own button or by us, wakes a watcher.
const STORE_KEY: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.donotdisturb.quiethourssettings"
);

/// An open handle to Windows' saved quiet-hours setting, to be told when it
/// changes. Closed on drop.
#[derive(Debug)]
pub struct QuietKey(HKEY);

impl QuietKey {
    /// Opens the key for notifications. `None` when Windows has no such key
    /// (Windows 10, or a Windows that never saved the setting).
    #[must_use]
    pub fn open() -> Option<Self> {
        let mut key = HKEY::default();
        // SAFETY: valid root, NUL-terminated path, and an out pointer that
        // outlives the call.
        let opened =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, STORE_KEY, None, KEY_NOTIFY, &raw mut key) };
        opened.is_ok().then_some(Self(key))
    }

    /// Asks Windows to set `event` at the next change under the key. One
    /// change sets it once; call again after each wake.
    pub fn notify(&self, event: HANDLE) -> windows::core::Result<()> {
        // SAFETY: the key is open and `event` is a live event handle; the
        // call returns at once and sets the event later.
        unsafe {
            RegNotifyChangeKeyValue(self.0, true, REG_NOTIFY_CHANGE_LAST_SET, Some(event), true)
        }
        .ok()
    }
}

impl Drop for QuietKey {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

// SAFETY: a registry key handle may be used and closed from any thread.
unsafe impl Send for QuietKey {}
