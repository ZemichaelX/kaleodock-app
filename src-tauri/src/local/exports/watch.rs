//! Hears from Windows which files change in the folders. Between two
//! changes the thread that waits here sleeps.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, WAIT_EVENT, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ACTION, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED,
    FILE_ACTION_RENAMED_NEW_NAME, FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects,
};
use windows::core::HSTRING;

use super::tracker::Change;

/// Room for the changes between two looks, in 4 bytes each.
const ROOM: usize = 8 * 1024;
/// Where the name starts in Windows' `FILE_NOTIFY_INFORMATION`.
const NAME: usize = 12;

/// An event of Windows'. It stays unset until someone sets it.
pub struct Signal(HANDLE);

// SAFETY: Windows' events may be used from any thread.
unsafe impl Send for Signal {}
// SAFETY: as above; nothing here has a state of its own.
unsafe impl Sync for Signal {}

impl Signal {
    pub fn new() -> windows::core::Result<Self> {
        // SAFETY: plain values; reset by hand, not set yet.
        unsafe { CreateEventW(None, true, false, None) }.map(Self)
    }

    pub fn set(&self) {
        // SAFETY: a live event.
        let _ = unsafe { SetEvent(self.0) };
    }

    fn reset(&self) {
        // SAFETY: a live event.
        let _ = unsafe { ResetEvent(self.0) };
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: made by `new`, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// What Windows writes to while it watches; it may not move, and `room`
/// never grows.
struct Slot {
    call: OVERLAPPED,
    room: Vec<u32>,
}

/// One watched folder: its own files, not those in folders inside it.
pub struct Folder {
    pub path: PathBuf,
    handle: HANDLE,
    told: Signal,
    slot: Box<Slot>,
    /// Whether Windows took the last question. If it refused, no answer will
    /// ever come, and nobody may wait for one.
    asked: windows::core::Result<()>,
    /// The old name of a file whose new one is still to come.
    renamed: Option<PathBuf>,
}

impl Folder {
    pub fn open(path: &Path) -> windows::core::Result<Self> {
        let told = Signal::new()?;
        // SAFETY: a string that outlives the call. Shared in every way, so
        // the folder can still be renamed or deleted.
        let handle = unsafe {
            CreateFileW(
                &HSTRING::from(path.as_os_str()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        }?;
        let mut folder = Self {
            path: path.to_path_buf(),
            handle,
            told,
            slot: Box::new(Slot {
                call: OVERLAPPED::default(),
                room: vec![0; ROOM],
            }),
            asked: Ok(()),
            renamed: None,
        };
        folder.ask();
        folder.asked.clone()?;
        Ok(folder)
    }

    fn ask(&mut self) {
        self.told.reset();
        self.slot.call = OVERLAPPED {
            hEvent: self.told.0,
            ..OVERLAPPED::default()
        };
        // SAFETY: the slot is on the heap and stays there until the call
        // ended: `take` waits for it, and so does the drop.
        self.asked = unsafe {
            ReadDirectoryChangesW(
                self.handle,
                self.slot.room.as_mut_ptr().cast::<c_void>(),
                u32::try_from(size_of_val(self.slot.room.as_slice())).unwrap_or(0),
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_SIZE
                    | FILE_NOTIFY_CHANGE_LAST_WRITE,
                None,
                Some(&raw mut self.slot.call),
                None,
            )
        };
        if self.asked.is_err() {
            // The folder is gone: the next `take` says so.
            self.told.set();
        }
    }

    /// What Windows told, and waits for more. None when there was too much
    /// to tell; an error when the folder is gone.
    pub fn take(&mut self) -> windows::core::Result<Option<Vec<Change>>> {
        self.asked.clone()?;
        let mut length = 0;
        // SAFETY: the call that `ask` made, which has ended.
        unsafe {
            GetOverlappedResult(
                self.handle,
                &raw const self.slot.call,
                &raw mut length,
                true,
            )
        }?;
        let bytes: Vec<u8> = self
            .slot
            .room
            .iter()
            .take((length as usize).div_ceil(4))
            .flat_map(|four| four.to_le_bytes())
            .collect();
        self.ask();
        Ok((length > 0).then(|| self.changes(&bytes)))
    }

    fn changes(&mut self, bytes: &[u8]) -> Vec<Change> {
        let mut changes = Vec::new();
        for (action, name) in entries(bytes) {
            let path = self.path.join(name);
            match action {
                FILE_ACTION_ADDED => changes.push(Change::Added(path)),
                FILE_ACTION_MODIFIED => {
                    // One write is often told twice.
                    let again = Change::Written(path);
                    if changes.last() != Some(&again) {
                        changes.push(again);
                    }
                }
                FILE_ACTION_REMOVED => changes.push(Change::Gone(path)),
                FILE_ACTION_RENAMED_OLD_NAME => self.renamed = Some(path),
                FILE_ACTION_RENAMED_NEW_NAME => changes.push(match self.renamed.take() {
                    Some(from) => Change::Renamed(from, path),
                    None => Change::Added(path),
                }),
                _ => {}
            }
        }
        changes
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if self.asked.is_ok() {
            // SAFETY: the call `ask` made, if it still runs.
            let _ = unsafe { CancelIoEx(self.handle, Some(&raw const self.slot.call)) };
            let mut length = 0;
            // SAFETY: waits until Windows is done with the slot.
            let _ = unsafe {
                GetOverlappedResult(
                    self.handle,
                    &raw const self.slot.call,
                    &raw mut length,
                    true,
                )
            };
        }
        // SAFETY: opened by `open`, closed once.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*four))
}

/// The entries of `FILE_NOTIFY_INFORMATION`: where the next one starts,
/// what happened, how long the name is in bytes, and the name.
fn entries(bytes: &[u8]) -> Vec<(FILE_ACTION, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let (Some(next), Some(action), Some(length)) = (
        number(bytes, at),
        number(bytes, at + 4),
        number(bytes, at + 8),
    ) {
        let start = at + NAME;
        let Some(name) = bytes.get(start..start + length as usize) else {
            break;
        };
        let (units, _) = name.as_chunks::<2>();
        let units: Vec<u16> = units.iter().map(|two| u16::from_le_bytes(*two)).collect();
        found.push((FILE_ACTION(action), String::from_utf16_lossy(&units)));
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    found
}

/// What ended the wait.
#[derive(Debug, PartialEq, Eq)]
pub enum Woken {
    /// Someone set the signal, which is reset by now.
    Signal,
    /// The folder at this place has something to tell.
    Folder(usize),
    /// The time is over.
    Time,
}

/// Sleeps until something happens, or for `time`; without one, for good.
pub fn wait(
    signal: &Signal,
    folders: &[Folder],
    time: Option<Duration>,
) -> windows::core::Result<Woken> {
    let events: Vec<HANDLE> = std::iter::once(signal.0)
        .chain(folders.iter().map(|folder| folder.told.0))
        .collect();
    let time = time.map_or(INFINITE, |time| {
        // Up, not down: less than a millisecond isn't no time at all.
        u32::try_from(time.as_nanos().div_ceil(1_000_000)).unwrap_or(INFINITE - 1)
    });
    // SAFETY: live events, fewer than Windows' most (`FOLDERS`).
    let WAIT_EVENT(woken) = unsafe { WaitForMultipleObjects(&events, false, time) };
    let place = woken.wrapping_sub(WAIT_OBJECT_0.0) as usize;
    if place == 0 {
        signal.reset();
        Ok(Woken::Signal)
    } else if place <= folders.len() {
        Ok(Woken::Folder(place - 1))
    } else if woken == windows::Win32::Foundation::WAIT_TIMEOUT.0 {
        Ok(Woken::Time)
    } else {
        // SAFETY: takes no arguments.
        let error: WIN32_ERROR = unsafe { GetLastError() };
        Err(error.into())
    }
}
