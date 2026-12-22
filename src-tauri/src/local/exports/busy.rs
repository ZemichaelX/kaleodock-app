//! Whether a file is there, how large it is, and who has it open.
//!
//! Neither question may get in the way of the app that writes the file, so
//! its contents are never opened. Both answers come from a handle that may
//! only read attributes: Windows doesn't count one against anybody's
//! sharing. Windows Restart Manager would tell who has it open too, but an
//! app that opened its file again just then was refused.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tracing::debug;
use windows::Wdk::Storage::FileSystem::{
    FileProcessIdsUsingFileInformation, NtQueryInformationFile,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_SHARING_VIOLATION, HANDLE, STATUS_BUFFER_OVERFLOW,
    STATUS_INFO_LENGTH_MISMATCH,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
    FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

use super::tracker::{Eyes, Held, Stat};

pub struct Windows;

/// Written this shortly ago, a file is still at work: nothing opens it.
const AT_WORK: Duration = Duration::from_secs(2);

/// Opens a file only to ask about it, and a folder too, to hear that it is
/// one.
fn peek(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
}

impl Eyes for Windows {
    fn stat(&self, path: &Path) -> Option<Stat> {
        let file = peek(path).ok()?;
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
                debug!(?err, "export progress: Windows didn't say who has it open");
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

/// The processes that have the file open, without this one: it has, to ask.
fn holders(path: &Path) -> std::io::Result<Vec<u32>> {
    let file = peek(path)?;
    // Windows' `FILE_PROCESS_IDS_USING_FILE_INFORMATION`: how many there are,
    // in four bytes, and from the next whole word on their numbers.
    let mut found = vec![0_usize; 64];
    for _ in 0..4 {
        let mut status = IO_STATUS_BLOCK::default();
        // SAFETY: a live handle, and as much room as the call is told.
        let answer = unsafe {
            NtQueryInformationFile(
                HANDLE(file.as_raw_handle()),
                &raw mut status,
                found.as_mut_ptr().cast(),
                u32::try_from(size_of_val(found.as_slice())).unwrap_or(0),
                FileProcessIdsUsingFileInformation,
            )
        };
        if answer == STATUS_INFO_LENGTH_MISMATCH || answer == STATUS_BUFFER_OVERFLOW {
            found.resize(found.len() * 4, 0);
            continue;
        }
        answer.ok().map_err(std::io::Error::other)?;
        let count = found.first().map_or(0, |word| word & 0xFFFF_FFFF);
        return Ok(found
            .iter()
            .skip(1)
            .take(count)
            .filter_map(|pid| u32::try_from(*pid).ok())
            .filter(|pid| *pid != std::process::id())
            .collect());
    }
    Err(std::io::Error::other("too many to tell"))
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

/// Only where Windows doesn't say: opens the file for a moment as someone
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
