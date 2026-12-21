//! The PC's memory and each program's share, read from Windows for the
//! Memory widget. Local only, and only while a Memory widget is out: the
//! page asks, nothing here runs on its own.

use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::ProcessStatus::{
    GetPerformanceInfo, K32EnumProcesses, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION,
    PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

use crate::ram::{ProcessUse, RamSplit};

/// The memory split now, or `None` if Windows didn't say.
#[must_use]
pub fn split() -> Option<RamSplit> {
    let mut info = PERFORMANCE_INFORMATION {
        cb: u32::try_from(std::mem::size_of::<PERFORMANCE_INFORMATION>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is a valid, sized PERFORMANCE_INFORMATION.
    unsafe { GetPerformanceInfo(&raw mut info, info.cb) }.ok()?;
    let page = u64::try_from(info.PageSize).ok()?;
    let pages = |count: usize| {
        u64::try_from(count)
            .ok()
            .map(|count| count.saturating_mul(page))
    };
    Some(RamSplit::from_totals(
        pages(info.PhysicalTotal)?,
        pages(info.PhysicalAvailable)?,
        pages(info.SystemCache)?,
    ))
}

/// The memory fitted in the PC, in bytes, as its specs give it: a little
/// more than Windows can use, since the firmware keeps some.
#[must_use]
pub fn installed() -> Option<u64> {
    let mut kb = 0u64;
    // SAFETY: `kb` is a valid out-pointer for the call.
    unsafe { GetPhysicallyInstalledSystemMemory(&raw mut kb) }.ok()?;
    (kb > 0).then(|| kb.saturating_mul(1024))
}

/// Every process this user may look at, with its program and private
/// working set. Processes Windows keeps to itself (System, protected
/// services) are left out.
#[must_use]
pub fn processes() -> Vec<ProcessUse> {
    process_ids().into_iter().filter_map(process_use).collect()
}

pub(super) fn process_ids() -> Vec<u32> {
    let mut ids = vec![0u32; 1024];
    loop {
        let bytes = u32::try_from(ids.len() * 4).unwrap_or(u32::MAX);
        let mut needed = 0u32;
        // SAFETY: `ids` holds `bytes` bytes and outlives the call.
        let listed = unsafe { K32EnumProcesses(ids.as_mut_ptr(), bytes, &raw mut needed) };
        if !listed.as_bool() {
            return Vec::new();
        }
        // A full buffer may have cut the list short: try again, larger.
        if needed < bytes || ids.len() >= 65_536 {
            ids.truncate(needed as usize / 4);
            return ids;
        }
        ids.resize(ids.len() * 2, 0);
    }
}

/// Closes the process handle when dropped.
pub(super) struct Process(pub(super) HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Opens a process for reading its times, memory and program.
pub(super) fn open(pid: u32) -> Option<Process> {
    if pid == 0 {
        return None;
    }
    // SAFETY: plain call; the handle is closed by `Process`.
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Process)
}

/// The program a process runs.
pub(super) fn exe_of(process: &Process) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    let mut len = u32::try_from(buffer.len()).ok()?;
    // SAFETY: `buffer` holds `len` characters and outlives the call.
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
    }
    .ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..usize::try_from(len).ok()?.min(buffer.len())],
    )))
}

fn process_use(pid: u32) -> Option<ProcessUse> {
    let process = open(pid)?;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: u32::try_from(std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `counters` is a sized PROCESS_MEMORY_COUNTERS_EX2, which
    // begins with PROCESS_MEMORY_COUNTERS as the call expects.
    let read = unsafe {
        K32GetProcessMemoryInfo(
            process.0,
            (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    if !read.as_bool() {
        return None;
    }
    let exe = exe_of(&process)?;
    Some(ProcessUse {
        exe,
        bytes: u64::try_from(counters.PrivateWorkingSetSize).ok()?,
    })
}
