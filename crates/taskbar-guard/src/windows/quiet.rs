//! Windows' quiet-hours setting: the shell object Windows' own Do Not
//! Disturb button uses (`IQuietHoursSettings`). Undocumented; tested from a
//! standard user on build 26100 (docs/research-system-features.md). Only its
//! first two methods are declared and called: read and set the profile by
//! name. Call on a thread that initialised COM.

use std::time::Duration;

use windows::Win32::Foundation::{CO_E_SERVER_EXEC_FAILURE, FILETIME, HANDLE, WIN32_ERROR};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_SAM_FLAGS,
    RRF_RT_REG_BINARY, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegNotifyChangeKeyValue,
    RegOpenKeyExW,
};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, interface, w};

use crate::quiet::{QuietError, QuietHours, ask_or_saved, saved_profile, why_no_name};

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

/// `RPC_S_SERVER_UNAVAILABLE`: the object's server is gone for a moment.
const SERVER_UNAVAILABLE: HRESULT = WIN32_ERROR(1722).to_hresult();

/// `RPC_S_CALL_FAILED` and `RPC_S_CALL_FAILED_DNE`: its server went away
/// with the call under way (CI job 159097823844: a read right after the
/// setting was switched in Windows).
const CALL_FAILED: HRESULT = WIN32_ERROR(1726).to_hresult();
const CALL_FAILED_DNE: HRESULT = WIN32_ERROR(1727).to_hresult();

/// How many times a call asks Windows for the object before it gives up
/// when its server didn't start in Windows' own two minutes.
const TRIES: u32 = 2;

/// How many times a call asks again while the object's server is gone for
/// a moment. It restarts after a switch (seen in CI's own client, right
/// after a helper's switch, and in the design job, whose dock read
/// Windows' setting a second after the script switched it): four tries a
/// second apart are what CI's own client needs.
const TRIES_WHILE_RESTARTING: u32 = 4;

/// How long a call waits before it asks again.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(1);

/// Whether Windows never handed the object over, so nothing was called and
/// asking again is safe: its server didn't start in Windows' own two
/// minutes (`CO_E_SERVER_EXEC_FAILURE`), or was gone for a moment.
fn not_reached(err: &windows::core::Error) -> bool {
    err.code() == CO_E_SERVER_EXEC_FAILURE || restarting(err)
}

/// Whether the object's server went away for a moment, before the call or
/// during it.
fn restarting(err: &windows::core::Error) -> bool {
    [SERVER_UNAVAILABLE, CALL_FAILED, CALL_FAILED_DNE].contains(&err.code())
}

/// How many tries an error allows: a server that is restarting answers in
/// a second or two, one that didn't start has already cost two minutes.
fn tries_for(err: &windows::core::Error) -> u32 {
    if restarting(err) {
        TRIES_WHILE_RESTARTING
    } else {
        TRIES
    }
}

/// The object, asked for again once if Windows didn't hand it over. On the
/// CI runner the object's server sometimes holds a request for two minutes
/// and then fails it, and a request a second later is answered at once (CI
/// run 51027694307: every retry of the CI script's own client answered).
fn settings() -> Result<IQuietHoursSettings, QuietError> {
    let mut tried = 1;
    loop {
        // SAFETY: plain COM creation; fails cleanly if the class or the
        // interface is gone.
        match unsafe { CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_ALL) } {
            Ok(settings) => return Ok(settings),
            Err(err) if tried < tries_for(&err) && not_reached(&err) => {
                tried += 1;
                std::thread::sleep(TRY_AGAIN_AFTER);
            }
            Err(err) => return Err(unavailable(&err)),
        }
    }
}

/// Windows' quiet-hours setting through the shell's own object.
#[derive(Debug, Clone, Copy)]
pub struct ShellQuietHours {
    /// Hears what Windows said when it wasn't a profile's name, and what
    /// became of the name it saved.
    pub log: fn(&str),
    /// How long it waits before it asks Windows again after that
    /// ([`crate::quiet::QuietCall::garbled_wait`]).
    pub wait: Duration,
}

impl QuietHours for ShellQuietHours {
    fn profile(&self) -> Result<String, QuietError> {
        ask_or_saved(ask, saved, || std::thread::sleep(self.wait), self.log)
    }

    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        let settings = settings()?;
        let profile = HSTRING::from(profile);
        // SAFETY: `profile` is NUL-terminated and outlives the call.
        unsafe { settings.put_UserSelectedProfile(PCWSTR(profile.as_ptr())) }
            .ok()
            .map_err(|err| unavailable(&err))
    }

    fn note(&self, line: &str) {
        (self.log)(line);
    }
}

/// What Windows' object says the profile is, as it gives it: UTF-16,
/// garbage included.
fn ask() -> Result<Vec<u16>, QuietError> {
    let mut name = PWSTR::null();
    let mut tried = 1;
    loop {
        let settings = settings()?;
        // SAFETY: `name` is a valid out pointer; on success it holds a
        // string the callee allocated with the COM allocator.
        match unsafe { settings.get_UserSelectedProfile(&raw mut name) }.ok() {
            Ok(()) => break,
            // The server went away between handing the object over and
            // the read. A read changes nothing, so asking again is safe;
            // a switch is never repeated this way.
            Err(err) if restarting(&err) && tried < TRIES_WHILE_RESTARTING => {
                tried += 1;
                std::thread::sleep(TRY_AGAIN_AFTER);
            }
            Err(err) => return Err(unavailable(&err)),
        }
    }
    if name.is_null() {
        return Err(QuietError::Unavailable("no profile".to_owned()));
    }
    // SAFETY: a non-null, NUL-terminated string from the call above.
    let units = unsafe { name.as_wide() }.to_vec();
    // SAFETY: freed once, with the allocator that made it.
    unsafe { CoTaskMemFree(Some(name.as_ptr().cast())) };
    Ok(units)
}

/// Where Windows saves the setting, in the user's `CloudStore`. A change to
/// any value under it, by Windows' own button or by us, wakes a watcher.
/// Windows 11's key first, then the one Windows 10 keeps Focus assist
/// under (seen on build 20348, CI run 51511914716: no `Store\DefaultAccount\Current`
/// there at all, so a switch made in Windows was never seen).
const STORE_KEYS: [PCWSTR; 2] = [
    w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.donotdisturb.quiethourssettings"
    ),
    w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\Cache\\DefaultAccount\\$$windows.data.notifications.quiethourssettings"
    ),
];

/// An open handle to Windows' saved quiet-hours setting, to be told when it
/// changes. Closed on drop.
#[derive(Debug)]
pub struct QuietKey(HKEY);

/// The profile as Windows saved it: in the value `Data` of the only key
/// under [`STORE_KEYS`]' first one that is there. The way it is saved is
/// undocumented, so anything unexpected is an error, in words for the log:
/// what is there, and when Windows wrote it (Unix time, as the log's lines).
pub fn saved() -> Result<String, String> {
    let key = QuietKey::open_for(KEY_READ).ok_or("Windows has no key for it")?;
    let mut name = [0u16; 256];
    let mut len = 256;
    let mut written = FILETIME::default();
    // SAFETY: the key is open, and `name` and `len` outlive the call, which
    // ends the name with a NUL.
    unsafe {
        RegEnumKeyExW(
            key.0,
            0,
            Some(PWSTR(name.as_mut_ptr())),
            &raw mut len,
            None,
            None,
            None,
            Some(&raw mut written),
        )
    }
    .ok()
    .map_err(|err| format!("nothing under its key ({:#010x})", err.code().0))?;
    let written = unix_seconds(written);
    // Windows' own is a few hundred bytes; a longer one isn't it.
    let mut bytes = [0u8; 4096];
    let mut size = 4096;
    // SAFETY: both strings are NUL-terminated, `bytes` holds `size` bytes,
    // and all of them outlive the call.
    unsafe {
        RegGetValueW(
            key.0,
            PCWSTR(name.as_ptr()),
            w!("Data"),
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    }
    .ok()
    .map_err(|err| {
        format!(
            "no value that can be read ({:#010x}), its key written at {written}",
            err.code().0
        )
    })?;
    let bytes = bytes.get(..size as usize).unwrap_or_default();
    saved_profile(bytes).ok_or_else(|| format!("{}, written at {written}", why_no_name(bytes)))
}

/// A Windows time (100 ns since 1601) in Unix seconds.
fn unix_seconds(time: FILETIME) -> u64 {
    let since_1601 = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (since_1601 / 10_000_000).saturating_sub(11_644_473_600)
}

impl QuietKey {
    /// Opens the key for notifications: the first of [`STORE_KEYS`] this
    /// Windows has. `None` when it has neither (a Windows that never saved
    /// the setting).
    #[must_use]
    pub fn open() -> Option<Self> {
        Self::open_for(KEY_NOTIFY)
    }

    fn open_for(access: REG_SAM_FLAGS) -> Option<Self> {
        STORE_KEYS.into_iter().find_map(|path| {
            let mut key = HKEY::default();
            // SAFETY: valid root, NUL-terminated path, and an out pointer
            // that outlives the call.
            let opened =
                unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, access, &raw mut key) };
            opened.is_ok().then_some(Self(key))
        })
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
