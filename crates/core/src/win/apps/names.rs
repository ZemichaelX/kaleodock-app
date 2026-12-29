//! The name Windows shows for an app the Start menu doesn't list, such as a
//! portable program: the name the app gave its windows (its `AppUserModelID`
//! relaunch name), else its program's description ("Psiphon 3" rather than
//! "psiphon3"). An app the Start menu lists keeps its shortcut's name, which
//! the caller looks up first. Each program is read once and remembered.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_RelaunchDisplayNameResource;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::core::{HSTRING, PCWSTR, w};

use super::windows::property_string;
use crate::apps::{Identity, description_keys, first_name};

/// Names already read, by AUMID and by program.
#[derive(Default)]
pub struct Names {
    by_aumid: HashMap<String, Option<String>>,
    by_exe: HashMap<PathBuf, Option<String>>,
}

impl Names {
    /// The name for a window (`hwnd`) of an app the Start menu doesn't
    /// list, or `None` if Windows has none (the caller then uses the
    /// program's file name).
    pub fn unlisted(&mut self, hwnd: HWND, identity: &Identity) -> Option<String> {
        let relaunch = identity.aumid.as_ref().and_then(|aumid| {
            self.by_aumid
                .entry(aumid.to_lowercase())
                .or_insert_with(|| relaunch_name(hwnd))
                .clone()
        });
        let description = identity.exe.as_ref().and_then(|exe| {
            self.by_exe
                .entry(exe.clone())
                .or_insert_with(|| description(exe))
                .clone()
        });
        first_name([relaunch.as_deref(), description.as_deref()])
    }

    /// Forgets what was read, for when apps are installed or removed.
    pub fn clear(&mut self) {
        self.by_aumid.clear();
        self.by_exe.clear();
    }
}

/// The relaunch name an app set on its window, which may point into a
/// resource ("@C:\app.exe,-101").
fn relaunch_name(hwnd: HWND) -> Option<String> {
    // SAFETY: plain call; the store is released when dropped.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    let text = property_string(&store, &PKEY_AppUserModel_RelaunchDisplayNameResource)?;
    if text.starts_with('@') {
        indirect(&text)
    } else {
        Some(text)
    }
}

fn indirect(source: &str) -> Option<String> {
    let mut out = [0u16; 512];
    // SAFETY: `source` outlives the call and `out` is a valid buffer.
    unsafe { SHLoadIndirectString(&HSTRING::from(source), &mut out, None) }.ok()?;
    let end = out.iter().position(|&c| c == 0).unwrap_or(out.len());
    first_name([Some(String::from_utf16_lossy(&out[..end]).as_str())])
}

/// The program's `FileDescription`, in its own first language.
pub fn description(exe: &Path) -> Option<String> {
    let path = HSTRING::from(exe);
    // SAFETY: `path` outlives the call; no handle is asked for.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut block = vec![0u8; usize::try_from(size).ok()?];
    // SAFETY: `block` holds exactly `size` bytes.
    unsafe { GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()) }.ok()?;
    let translations = query(&block, w!("\\VarFileInfo\\Translation"))
        .map(|(ptr, bytes)| {
            // SAFETY: `ptr` points at `bytes` bytes inside `block`, which
            // holds (language, code page) pairs of u16.
            let words = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), bytes / 2) };
            words.to_vec()
        })
        .unwrap_or_default();
    description_keys(&translations).into_iter().find_map(|key| {
        let key = HSTRING::from(key);
        let (ptr, chars) = query(&block, PCWSTR(key.as_ptr()))?;
        // SAFETY: a string value: `ptr` points at `chars` UTF-16 units
        // inside `block`.
        let text = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), chars) };
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        first_name([Some(String::from_utf16_lossy(&text[..end]).as_str())])
    })
}

/// A value in a version block: its address and its length as Windows
/// gives it (bytes for binary values, characters for strings).
fn query(block: &[u8], key: PCWSTR) -> Option<(*const c_void, usize)> {
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `block` is a version block from GetFileVersionInfoW and the
    // out-pointers are valid; the value stays inside `block`.
    let found = unsafe { VerQueryValueW(block.as_ptr().cast(), key, &raw mut ptr, &raw mut len) };
    (found.as_bool() && !ptr.is_null() && len > 0).then_some((ptr.cast_const(), len as usize))
}
