//! Whether a file is there, how large it is, and who has it open.
//!
//! Neither question may get in the way of the app that writes the file, so
//! its contents are never opened. The size comes from a handle that may
//! only read attributes: Windows doesn't count one against anybody's
//! sharing. Who has it open comes from Windows Restart Manager, the part
//! that installers use to ask which apps to close; nothing is ever closed.

use std::fs::OpenOptions;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tracing::debug;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SHARING_VIOLATION, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
    FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
    RmStartSession,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{PCWSTR, PWSTR};

use super::tracker::{Eyes, Held, Stat};

pub struct Windows;

/// Written this shortly ago, a file is still at work: nothing opens it.
const AT_WORK: Duration = Duration::from_secs(2);

impl Eyes for Windows {
    fn stat(&self, path: &Path) -> Option<Stat> {
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            // Opens a folder too, to say that it is one.
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(path)
            .ok()?;
        // Of the file itself: a folder's listing lags behind a growing one.
        let data = file.metadata().ok()?;
        let passing = FILE_ATTRIBUTE_DIRECTORY
            | FILE_ATTRIBUTE_HIDDEN
            | FILE_ATTRIBUTE_SYSTEM
            | FILE_ATTRIBUTE_TEMPORARY;
        Some(Stat {
            bytes: data.len(),
            written: crate::local::files::ms(data.modified()),
            hidden: data.file_attributes() & passing.0 != 0,
        })
    }

    fn held(&self, path: &Path) -> Held {
        match holders(path) {
            Ok(pids) if pids.is_empty() => Held::Free,
            Ok(pids) => Held::By(pids.into_iter().map(program).collect()),
            Err(err) => {
                // Never the path: it is the user's.
                debug!(?err, "export progress: Restart Manager didn't say");
                match std::fs::metadata(path).and_then(|data| data.modified()) {
                    Ok(at) if at.elapsed().is_ok_and(|since| since >= AT_WORK) => tried(path),
                    // An app that closes it and opens it again must not find
                    // it taken; it is asked about again in a second.
                    Ok(_) => Held::By(Vec::new()),
                    Err(_) => Held::Free,
                }
            }
        }
    }
}

/// A Restart Manager session. Windows has few, so each one ends whatever
/// happens.
struct Session(u32);

impl Session {
    fn start() -> Result<Self, WIN32_ERROR> {
        let mut session = 0;
        let mut key = [0_u16; CCH_RM_SESSION_KEY as usize + 1];
        // SAFETY: two locals to fill, the key as long as Windows asks.
        unsafe { RmStartSession(&raw mut session, None, PWSTR(key.as_mut_ptr())) }.ok_or()?;
        Ok(Self(session))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: started by `start`, ended once.
        let _ = unsafe { RmEndSession(self.0) };
    }
}

trait OrError {
    fn ok_or(self) -> Result<(), WIN32_ERROR>;
}

impl OrError for WIN32_ERROR {
    fn ok_or(self) -> Result<(), WIN32_ERROR> {
        if self.is_ok() { Ok(()) } else { Err(self) }
    }
}

/// The processes that have the file open.
pub(super) fn holders(path: &Path) -> Result<Vec<u32>, WIN32_ERROR> {
    if !path.exists() {
        return Err(ERROR_FILE_NOT_FOUND);
    }
    let session = Session::start()?;
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let names = [PCWSTR(name.as_ptr())];
    // SAFETY: one name that ends with a zero and outlives the call.
    unsafe { RmRegisterResources(session.0, Some(&names), None, None) }.ok_or()?;
    let mut found = vec![RM_PROCESS_INFO::default(); 8];
    for _ in 0..4 {
        let mut count = u32::try_from(found.len()).unwrap_or(0);
        let (mut needed, mut reasons) = (0, 0);
        // SAFETY: `count` says how many `found` has room for.
        let answer = unsafe {
            RmGetList(
                session.0,
                &raw mut needed,
                &raw mut count,
                Some(found.as_mut_ptr()),
                &raw mut reasons,
            )
        };
        if answer == ERROR_MORE_DATA {
            // Another may open it before the next try.
            found.resize(needed as usize + 4, RM_PROCESS_INFO::default());
            continue;
        }
        answer.ok_or()?;
        found.truncate(count as usize);
        return Ok(found.iter().map(|one| one.Process.dwProcessId).collect());
    }
    Err(ERROR_MORE_DATA)
}

/// The name of a process' program, such as "Resolve.exe"; empty when
/// Windows doesn't tell.
fn program(pid: u32) -> String {
    // SAFETY: plain values; closed below.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
    else {
        return String::new();
    };
    let mut path = [0_u16; 1024];
    let mut length = 1024;
    // SAFETY: a live handle and a local of the length given.
    let read = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    };
    // SAFETY: opened above, closed once.
    let _ = unsafe { CloseHandle(process) };
    if read.is_err() {
        return String::new();
    }
    let path = String::from_utf16_lossy(path.get(..length as usize).unwrap_or_default());
    PathBuf::from(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Only where Restart Manager fails: opens the file for a moment as someone
/// who minds a writer, which Windows refuses while there is one. Nothing is
/// read, and it is closed at once. The app could not open it in that moment,
/// so this is for a file that is not being written.
fn tried(path: &Path) -> Held {
    let opened = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path);
    match opened {
        Err(err) if err.raw_os_error() == i32::try_from(ERROR_SHARING_VIOLATION.0).ok() => {
            Held::By(Vec::new())
        }
        _ => Held::Free,
    }
}
