//! Reads single values of Windows' registry. Nothing here writes.
#![cfg(windows)]

use windows::Win32::System::Registry::{
    HKEY, KEY_READ, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyW,
    RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR};

pub use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// The most keys looked through.
const MOST: u32 = 2_000;

/// The names of the keys in `path`.
pub fn children(root: HKEY, path: &str) -> Vec<String> {
    let mut key = HKEY::default();
    // SAFETY: a path that outlives the call, and a local to fill.
    let opened = unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &raw mut key) };
    if opened.is_err() {
        return Vec::new();
    }
    let mut names = Vec::new();
    for index in 0..MOST {
        let mut name = [0_u16; 256];
        // SAFETY: an open key and a local buffer with its length.
        if unsafe { RegEnumKeyW(key, index, Some(&mut name)) }.is_err() {
            break;
        }
        names.push(till_zero(&name));
    }
    // SAFETY: opened above and not used again.
    let _ = unsafe { RegCloseKey(key) };
    names
}

pub fn text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let mut text = vec![0_u16; 1024];
    let mut size = u32::try_from(text.len() * 2).ok()?;
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    // SAFETY: strings that outlive the call, and a buffer of the size given.
    let read = unsafe {
        RegGetValueW(
            root,
            PCWSTR(path.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    read.ok().ok()?;
    Some(till_zero(&text)).filter(|text| !text.is_empty())
}

/// A whole number of 32 or 64 bits.
pub fn number(root: HKEY, path: &str, name: &str) -> Option<u64> {
    let mut value = 0_u64;
    let mut size = u32::try_from(size_of::<u64>()).ok()?;
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    // SAFETY: strings that outlive the call, and a local of the size given.
    // A 32 bit number fills its lower half.
    let read = unsafe {
        RegGetValueW(
            root,
            PCWSTR(path.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD | RRF_RT_REG_QWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    read.ok().ok()?;
    Some(value)
}

fn till_zero(text: &[u16]) -> String {
    let end = text
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(text.len());
    String::from_utf16_lossy(text.get(..end).unwrap_or_default())
}
