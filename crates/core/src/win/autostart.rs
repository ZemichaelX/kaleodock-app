//! "Start with Windows": the user's own `Run` entry, which Windows reads at
//! sign-in and lists in Settings > Apps > Startup. Off by default, there
//! only while the setting is on, and the uninstaller takes it away. No
//! admin rights: everything is under the user's own key.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Where Windows' own Startup page notes an entry the user turned off.
const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const NAME: PCWSTR = w!("Kaleo Dock");

/// Whether Windows starts Kaleo Dock at sign-in: the entry is there and
/// the user hasn't turned it off in Windows' settings or Task Manager.
#[must_use]
pub fn is_on() -> bool {
    // SAFETY: static names; no buffer, so only the value's presence is
    // looked up.
    let there = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
    } == ERROR_SUCCESS;
    there && !turned_off()
}

/// Windows writes 12 bytes, the first odd where the entry is off.
fn turned_off() -> bool {
    let mut note = [0u8; 12];
    let mut size = u32::try_from(note.len()).unwrap_or(0);
    // SAFETY: `note` holds `size` bytes and both outlive the call; the
    // names are static.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            NAME,
            RRF_RT_REG_BINARY,
            None,
            Some(note.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    read == ERROR_SUCCESS && note[0] & 1 == 1
}

/// Turns starting at sign-in on or off for this program where it is now.
///
/// # Errors
/// Windows refused the change, or this program's path can't be read.
pub fn set(on: bool) -> std::io::Result<()> {
    if on {
        let command = HSTRING::from(format!("\"{}\"", std::env::current_exe()?.display()));
        // The text and its end, in bytes.
        let size = u32::try_from((command.len() + 1) * 2).unwrap_or(0);
        // SAFETY: an HSTRING is NUL-terminated and outlives the call, and
        // `size` counts its end; the names are static.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                size,
            )
        };
        check(written)?;
    } else {
        delete(RUN)?;
    }
    // On: a note that it was turned off no longer holds. Off: nothing of
    // ours stays.
    delete(APPROVED)
}

/// Takes our value off `key`; one that isn't there is fine.
fn delete(key: PCWSTR) -> std::io::Result<()> {
    // SAFETY: static, NUL-terminated names.
    let deleted = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME) };
    if deleted == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(deleted)
}

fn check(result: WIN32_ERROR) -> std::io::Result<()> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(result.0.cast_signed()))
    }
}
