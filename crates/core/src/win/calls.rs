//! Whether an app uses the microphone or the camera now, for "Pause music
//! when a call starts" (docs/smart-moments.md).
//!
//! Windows keeps, for the privacy page in Settings, when each app last
//! started and stopped using each one, under the user's own
//! `CapabilityAccessManager\ConsentStore`. An app that has started and not
//! stopped is using it now. Kaleo only reads these and asks to be told
//! when they change (no polling); it never opens the microphone or the
//! camera itself, so Windows' "in use" light never shows for Kaleo.
//!
//! What is not told apart: a call from a voice note or a game's voice
//! chat. Any use of the microphone or the camera counts.

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET,
    REG_NOTIFY_CHANGE_NAME, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// The microphone's and the camera's records.
const STORES: [PCWSTR; 2] = [
    w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone"
    ),
    w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam"
    ),
];

/// Desktop apps are kept one level down, under this key.
const DESKTOP_APPS: &str = "NonPackaged";

/// An open registry key, closed when dropped.
struct Key(HKEY);

impl Key {
    fn open(parent: HKEY, path: PCWSTR) -> Option<Self> {
        let mut key = HKEY::default();
        // SAFETY: a valid parent, a NUL-terminated path and an out pointer
        // that outlives the call; read and notify access only.
        let opened =
            unsafe { RegOpenKeyExW(parent, path, None, KEY_READ | KEY_NOTIFY, &raw mut key) };
        opened.is_ok().then_some(Self(key))
    }

    /// The names of the keys right under this one.
    fn children(&self) -> Vec<Vec<u16>> {
        let mut names = Vec::new();
        for index in 0.. {
            let mut name = [0u16; 256];
            let mut length = u32::try_from(name.len()).unwrap_or(0);
            // SAFETY: `name` holds `length` characters and outlives the
            // call.
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            if let Some(name) = usize::try_from(length)
                .ok()
                .and_then(|length| name.get(..length))
            {
                names.push(name.to_vec());
            }
        }
        names
    }

    /// A 64-bit value of the key `child`.
    fn time(&self, child: &HSTRING, value: PCWSTR) -> Option<u64> {
        let mut time = 0u64;
        let mut size = u32::try_from(std::mem::size_of::<u64>()).unwrap_or(0);
        // SAFETY: `time` is valid for writes of `size` bytes; both
        // outlive the call.
        let status = unsafe {
            RegGetValueW(
                self.0,
                child,
                value,
                RRF_RT_REG_QWORD,
                None,
                Some((&raw mut time).cast()),
                Some(&raw mut size),
            )
        };
        (status == ERROR_SUCCESS).then_some(time)
    }

    /// Whether an app under this key has started and not stopped.
    fn used_now(&self) -> bool {
        self.children().iter().any(|name| {
            let child = HSTRING::from_wide(name);
            if child.to_string_lossy() == DESKTOP_APPS {
                return Key::open(self.0, PCWSTR(child.as_ptr()))
                    .is_some_and(|apps| apps.used_now());
            }
            let started = self.time(&child, w!("LastUsedTimeStart")).unwrap_or(0);
            let stopped = self.time(&child, w!("LastUsedTimeStop"));
            started != 0 && stopped == Some(0)
        })
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// A watch on the microphone's and the camera's records. Lives on the
/// thread that waits on it.
pub struct CallWatch {
    /// Each store with its event.
    stores: Vec<(Key, HANDLE)>,
}

impl CallWatch {
    /// Opens the records. `None` where Windows keeps none (an old Windows
    /// 10, or a PC that has never had either device).
    #[must_use]
    pub fn open() -> Option<Self> {
        let stores: Vec<(Key, HANDLE)> = STORES
            .iter()
            .filter_map(|path| {
                let key = Key::open(HKEY_CURRENT_USER, *path)?;
                // SAFETY: an unnamed auto-reset event, closed on drop.
                let event = unsafe { CreateEventW(None, false, false, None) }.ok()?;
                Some((key, event))
            })
            .collect();
        (!stores.is_empty()).then_some(Self { stores })
    }

    /// Whether an app uses the microphone or the camera now.
    #[must_use]
    pub fn in_use(&self) -> bool {
        self.stores.iter().any(|(key, _)| key.used_now())
    }

    /// Sleeps until a record changes. `false`: Windows stopped telling,
    /// and the watch is over.
    #[must_use]
    pub fn wait(&self) -> bool {
        for (key, event) in &self.stores {
            // SAFETY: the key is open and the event is live; the call
            // returns at once and sets the event at the next change in or
            // under the key. This thread outlives the wait.
            let asked = unsafe {
                RegNotifyChangeKeyValue(
                    key.0,
                    true,
                    REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                    Some(*event),
                    true,
                )
            };
            if asked.is_err() {
                return false;
            }
        }
        let events: Vec<HANDLE> = self.stores.iter().map(|(_, event)| *event).collect();
        // SAFETY: live event handles owned by this watch.
        let woke = unsafe { WaitForMultipleObjects(&events, false, INFINITE) };
        let first = WAIT_OBJECT_0.0;
        let count = u32::try_from(events.len()).unwrap_or(0);
        (first..first + count).contains(&woke.0)
    }
}

impl Drop for CallWatch {
    fn drop(&mut self) {
        for (_, event) in &self.stores {
            // SAFETY: each event was created by `open` and is closed once.
            let _ = unsafe { CloseHandle(*event) };
        }
    }
}
