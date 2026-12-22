//! `--forget-accounts`, run by the uninstaller (never on an update): deletes
//! every Windows Credential Manager entry Kaleo Dock made for the user's own
//! accounts. They are all named with the `KaleoDock/` prefix
//! (docs/decisions.md, 22 Dec), so one enumeration finds them. Names and
//! secrets are never printed or logged; only the count is.

use std::process::ExitCode;

use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_ENUMERATE_FLAGS, CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree,
};
use windows::core::{PCWSTR, w};

/// Deletes every `KaleoDock/*` credential of this user. Exits 0 when none
/// are left to delete (none found counts), 1 when one could not be read or
/// deleted, so the uninstaller's log shows it.
pub fn forget() -> ExitCode {
    let mut count = 0u32;
    let mut list: *mut *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: the filter is a static NUL-terminated string; `count` and `list`
    // are valid out-pointers. On success Windows owns `list` until CredFree.
    let listed = unsafe {
        CredEnumerateW(
            w!("KaleoDock/*"),
            Some(CRED_ENUMERATE_FLAGS(0)),
            &raw mut count,
            &raw mut list,
        )
    };
    if let Err(err) = listed {
        if err.code() == ERROR_NOT_FOUND.to_hresult() {
            println!("accounts: none to forget");
            return ExitCode::SUCCESS;
        }
        eprintln!("accounts: could not list them ({:#x})", err.code().0);
        return ExitCode::FAILURE;
    }
    let mut failed = 0usize;
    if !list.is_null() {
        // SAFETY: CredEnumerateW returned `count` valid pointers in `list`,
        // which stays alive until CredFree below.
        let entries = unsafe { std::slice::from_raw_parts(list, count as usize) };
        for &entry in entries {
            if entry.is_null() {
                failed += 1;
                continue;
            }
            // SAFETY: a non-null entry points to a CREDENTIALW that lives
            // until CredFree.
            let credential = unsafe { &*entry };
            let target = PCWSTR(credential.TargetName.0);
            // SAFETY: `target` is the entry's NUL-terminated name, still alive.
            if unsafe { CredDeleteW(target, credential.Type, None) }.is_err() {
                failed += 1;
            }
        }
    }
    // SAFETY: `list` came from CredEnumerateW and is freed once.
    unsafe { CredFree(list.cast()) };
    println!("accounts: forgot {} of {count}", count as usize - failed);
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
