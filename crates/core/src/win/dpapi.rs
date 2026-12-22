//! Data protected for this Windows user (DPAPI): only the same user on the
//! same PC can read it back. For the license state, so it isn't a plain
//! text file to edit. No prompt is ever shown.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// `bytes`, protected for the current user.
///
/// # Errors
/// When Windows can't protect them (too large for a blob, or DPAPI
/// refuses).
pub fn protect(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let input = blob(bytes)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `input` points into `bytes`, which outlives the call and is
    // only read; `output` is a valid out-pointer that Windows fills with a
    // buffer it allocates, which `take` frees.
    unsafe {
        CryptProtectData(
            &raw const input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut output,
        )
    }?;
    Ok(take(output))
}

/// Bytes that [`protect`] made, for the same user, back as they were.
///
/// # Errors
/// When they weren't protected for this user on this PC, or were changed.
pub fn unprotect(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    let input = blob(bytes)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as in `protect`; no description is asked for.
    unsafe {
        CryptUnprotectData(
            &raw const input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut output,
        )
    }?;
    Ok(take(output))
}

/// A read-only blob over `bytes`. Windows takes `*mut` but doesn't write
/// through an input blob.
fn blob(bytes: &[u8]) -> windows::core::Result<CRYPT_INTEGER_BLOB> {
    let len = u32::try_from(bytes.len())
        .map_err(|_| windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG))?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: len,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

/// Copies Windows' output buffer and frees it with `LocalFree`.
fn take(output: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if output.pbData.is_null() {
        return Vec::new();
    }
    let len = usize::try_from(output.cbData).unwrap_or(0);
    // SAFETY: on success Windows set `pbData` to a buffer of `cbData`
    // bytes that stays valid until it is freed below.
    let bytes = unsafe { std::slice::from_raw_parts(output.pbData, len) }.to_vec();
    // SAFETY: `pbData` came from DPAPI, which allocates with LocalAlloc,
    // and is freed once, here, after the copy.
    let _ = unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
    bytes
}
