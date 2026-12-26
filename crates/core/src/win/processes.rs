//! One look at the programs that run, for the CPU and Memory widgets
//! together: each process is opened once a look, not once a widget, and
//! its program is asked for only the first time it is seen. Local only,
//! and only while a widget that lists programs is out.

use std::collections::HashMap;
use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32EnumProcesses, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

use crate::own_memory::{Holds, Role, ours};

/// One process at a look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessNow {
    pub pid: u32,
    pub exe: PathBuf,
    /// Kernel plus user time so far, in 100 ns units.
    pub time: u64,
    /// Its private working set, in bytes, when the look asked for memory.
    pub bytes: Option<u64>,
}

/// The programs seen at the last look, by process. An id Windows has given
/// to another process since has another start time, so it is asked again.
#[derive(Default)]
pub struct Programs {
    seen: HashMap<u32, (u64, PathBuf)>,
}

impl Programs {
    /// Every process this user may look at. Processes Windows keeps to
    /// itself (System, protected services) are left out.
    pub fn look(&mut self, memory: bool) -> Vec<ProcessNow> {
        let mut seen = HashMap::with_capacity(self.seen.len());
        let mut found = Vec::with_capacity(self.seen.len());
        for pid in process_ids() {
            let Some(process) = open(pid) else { continue };
            let Some((created, time)) = times(&process) else {
                continue;
            };
            let known = self
                .seen
                .remove(&pid)
                .filter(|(started, _)| *started == created)
                .map(|(_, exe)| exe);
            let Some(exe) = known.or_else(|| exe_of(&process)) else {
                continue;
            };
            found.push(ProcessNow {
                pid,
                exe: exe.clone(),
                time,
                bytes: if memory {
                    private_bytes(&process)
                } else {
                    None
                },
            });
            seen.insert(pid, (created, exe));
        }
        self.seen = seen;
        found
    }
}

fn process_ids() -> Vec<u32> {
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
struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Opens a process for reading its times, memory and program.
fn open(pid: u32) -> Option<Process> {
    if pid == 0 {
        return None;
    }
    // SAFETY: plain call; the handle is closed by `Process`.
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Process)
}

/// When process `pid` started, in 100 ns ticks since 1601; none if it is
/// gone or can't be opened.
pub(crate) fn created(pid: u32) -> Option<u64> {
    open(pid)
        .and_then(|process| times(&process))
        .map(|(created, _)| created)
}

/// Every process now: its parent and program file name, by id.
pub(crate) fn listed() -> HashMap<u32, (u32, String)> {
    let mut out = HashMap::new();
    // SAFETY: plain call; the handle is closed by `Process`.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let snapshot = Process(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: `entry` is a valid, sized entry that outlives the call.
    let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) }.is_ok();
    while more {
        let end = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let exe = String::from_utf16_lossy(&entry.szExeFile[..end]);
        out.insert(entry.th32ProcessID, (entry.th32ParentProcessID, exe));
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.0, &raw mut entry) }.is_ok();
    }
    out
}

/// Kaleo's own processes now, each with when it started and its role, none
/// for one of `WebView2`'s. One look at every
/// process's name, so not for the main thread.
#[must_use]
pub fn own() -> Vec<(u32, u64, Option<Role>)> {
    ours(std::process::id(), &listed(), created)
        .into_iter()
        .filter_map(|(pid, role)| Some((pid, created(pid)?, role)))
        .collect()
}

/// What the process `pid` that started at `started` holds; none if it has
/// ended, its number given to another or not, or can't be read.
#[must_use]
pub fn holds(pid: u32, started: u64) -> Option<Holds> {
    let process = open(pid)?;
    times(&process).filter(|&(created, _)| created == started)?;
    let counters = counters(&process)?;
    Some(Holds {
        memory: u64::try_from(counters.PrivateWorkingSetSize).ok()?,
        reserved: u64::try_from(counters.PrivateUsage).ok()?,
    })
}

/// When the process started, and its processor time so far.
fn times(process: &Process) -> Option<(u64, u64)> {
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the handle is open and the out-pointers are valid.
    unsafe {
        GetProcessTimes(
            process.0,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .ok()?;
    let ticks =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Some((ticks(created), ticks(kernel).saturating_add(ticks(user))))
}

/// The memory only this process holds, in bytes.
fn private_bytes(process: &Process) -> Option<u64> {
    u64::try_from(counters(process)?.PrivateWorkingSetSize).ok()
}

/// Windows' counts of a process's memory.
fn counters(process: &Process) -> Option<PROCESS_MEMORY_COUNTERS_EX2> {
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
    read.as_bool().then_some(counters)
}

/// The program a process runs.
fn exe_of(process: &Process) -> Option<PathBuf> {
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

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may stop at the first surprise")]
mod tests {
    use super::*;

    #[test]
    fn a_look_finds_this_program_with_its_memory_only_when_asked() {
        let mut programs = Programs::default();
        let me = std::process::id();
        let exe = std::env::current_exe().unwrap();
        let mine = |looked: Vec<ProcessNow>| looked.into_iter().find(|process| process.pid == me);
        let first = mine(programs.look(true)).unwrap();
        assert_eq!(first.exe.file_name(), exe.file_name());
        assert!(first.bytes.unwrap() > 0);
        // The second look knows the program without asking for it again.
        assert_eq!(programs.seen.get(&me).unwrap().1, first.exe);
        let second = mine(programs.look(false)).unwrap();
        assert_eq!(second.exe, first.exe);
        assert_eq!(second.bytes, None);
        assert!(second.time >= first.time);
    }

    #[test]
    fn what_this_process_holds_is_read_and_one_that_ended_is_not() {
        let me = std::process::id();
        let mine = own().into_iter().find(|&(pid, ..)| pid == me).unwrap();
        assert_eq!(mine.2, Some(Role::Dock));
        let read = holds(mine.0, mine.1).unwrap();
        assert!(read.memory > 0 && read.reserved > 0);
        // As if the number had belonged to a process that started earlier.
        assert_eq!(holds(me, mine.1 - 1), None);
    }

    #[test]
    fn a_process_id_used_again_is_asked_for_its_program_again() {
        let mut programs = Programs::default();
        let me = std::process::id();
        let _ = programs.look(false);
        // As if the id had belonged to a process that started earlier.
        programs.seen.insert(me, (1, PathBuf::from("old.exe")));
        let now = programs.look(false);
        let mine = now.iter().find(|process| process.pid == me).unwrap();
        assert_ne!(mine.exe, PathBuf::from("old.exe"));
    }
}
