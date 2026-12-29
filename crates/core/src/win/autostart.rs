//! "Start with Windows": the user's own `Run` entry, which Windows reads at
//! sign-in and lists in Settings > Apps > Startup. There only while the
//! setting is on, and the uninstaller takes it away. No admin rights:
//! everything is under the user's own key.
//!
//! A first install turns it on by itself, once ([`after_first_dock`],
//! `crate::first_install`). Every later change is the user's.
//!
//! The entry starts the dock with [`AT_SIGN_IN_ARG`], so a slow start at
//! sign-in says nothing (`crate::starting`).
//!
//! An uninstall that keeps the settings keeps this one as a note in the
//! app's folder ([`note_for_reinstall`]), and the first start of a reinstall
//! puts the entry back ([`after_reinstall`]).

use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::first_install::{self, AtSignIn};
use crate::starting::AT_SIGN_IN_ARG;

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Where Windows' own Startup page notes an entry the user turned off.
const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const NAME: PCWSTR = w!("Kaleo Dock");
/// There between an uninstall and the next start, if Kaleo Dock started
/// with Windows. Empty.
const NOTE: &str = "start-with-windows";

/// Whether Windows starts Kaleo Dock at sign-in: the entry is there and
/// the user hasn't turned it off in Windows' settings or Task Manager.
#[must_use]
pub fn is_on() -> bool {
    has_entry() && !turned_off()
}

fn has_entry() -> bool {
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
    };
    there == ERROR_SUCCESS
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
        write(&format!("{} {AT_SIGN_IN_ARG}", this_program()?))?;
    } else {
        delete(RUN)?;
    }
    // On: a note that it was turned off no longer holds. Off: nothing of
    // ours stays.
    delete(APPROVED)
}

/// An entry an earlier build made has no [`AT_SIGN_IN_ARG`]: it gets it.
/// Any other entry, and whether the user has it on, stays as it is.
///
/// # Errors
/// As [`set`].
pub fn bring_up_to_date() -> std::io::Result<()> {
    let program = this_program()?;
    if entry().as_deref() != Some(program.as_str()) {
        return Ok(());
    }
    write(&format!("{program} {AT_SIGN_IN_ARG}"))
}

/// Run by the uninstaller, before it takes the entry away: notes in `dir`
/// that it was on. One the user turned off, in Kaleo or in Windows, leaves
/// no note.
///
/// # Errors
/// The note can't be written.
pub fn note_for_reinstall(dir: &Path) -> std::io::Result<()> {
    if is_on() {
        std::fs::write(dir.join(NOTE), "")?;
    }
    Ok(())
}

/// Turns it on again if the uninstall found it on. Says whether it did. The
/// note is taken first: whatever comes of it, no later start turns on what
/// the user has turned off since.
///
/// # Errors
/// The note can't be deleted, and nothing was changed; or as [`set`].
pub fn after_reinstall(dir: &Path) -> std::io::Result<bool> {
    match std::fs::remove_file(dir.join(NOTE)) {
        Ok(()) => set(true).map(|()| true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

/// The dock has drawn: on a first install (`dir` still has its mark) the
/// entry is made. Says whether it was. Windows' own note that it is off is
/// read and never touched.
///
/// # Errors
/// The mark can't be taken away, and nothing was changed; or as [`set`].
pub fn after_first_dock(dir: &Path) -> std::io::Result<bool> {
    let windows = AtSignIn {
        entry: has_entry(),
        turned_off: turned_off(),
    };
    if !first_install::take(dir, &std::env::current_exe()?, windows)? {
        return Ok(false);
    }
    write(&format!("{} {AT_SIGN_IN_ARG}", this_program()?)).map(|()| true)
}

fn this_program() -> std::io::Result<String> {
    Ok(format!("\"{}\"", std::env::current_exe()?.display()))
}

/// What the entry says; none if it isn't there or is longer than any path
/// of ours.
fn entry() -> Option<String> {
    let mut text = [0_u16; 1024];
    let mut size = u32::try_from(size_of_val(&text)).unwrap_or(0);
    // SAFETY: `text` holds `size` bytes and both outlive the call; the
    // names are static.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    let end = text.iter().position(|&one| one == 0)?;
    (read == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..end]))
}

fn write(command: &str) -> std::io::Result<()> {
    let command = HSTRING::from(command);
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
    check(written)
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
