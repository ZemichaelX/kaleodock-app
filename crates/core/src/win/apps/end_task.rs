//! End task, as the Windows 11 taskbar offers it once the user turns it on
//! (Settings, System, For developers, End task): the app's processes are
//! ended at once, as Task Manager's End task does for an app that isn't an
//! administrator's. Which processes may go is `kaleo_core::end_task`.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::core::{PCWSTR, w};

use super::windows::app_pid;
use crate::end_task::{Keep, may_end, still_parent};
use crate::win::processes::created;

/// Whether the user turned End task on for the taskbar. Read only, each
/// time a menu opens: Windows 11 keeps it in `TaskbarDeveloperSettings`;
/// its first builds with End task kept it in `Advanced` itself.
pub fn enabled() -> bool {
    let read = |key: PCWSTR| -> Option<u32> {
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: `value` holds `size` bytes; both outlive the call.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key,
                w!("TaskbarEndTask"),
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        (status == ERROR_SUCCESS).then_some(value)
    };
    let advanced = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    let developer = w!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings"
    );
    read(developer).or_else(|| read(advanced)) == Some(1)
}

/// What End task did: the processes found for the app's windows, those
/// ended (`gone`), those kept and why (the dock or its own programs, the
/// shell, a program that can't be told), and those Windows didn't let go
/// (an administrator's app). `kept_pids`: the numbers of the kept, for the
/// log; never their names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ended {
    pub found: usize,
    pub gone: usize,
    pub kept: usize,
    pub kept_ours: usize,
    pub kept_shell: usize,
    pub kept_unknown: usize,
    pub kept_pids: Vec<u32>,
    pub refused: usize,
}

/// Ends the processes that own `windows`, except the dock and its own
/// programs, and the shell's.
pub fn end(windows: &[HWND], own_pid: u32) -> Ended {
    let mut pids: Vec<u32> = windows.iter().map(|&hwnd| app_pid(hwnd)).collect();
    pids.sort_unstable();
    pids.dedup();
    let processes = processes();
    let mut ended = Ended {
        found: pids.len(),
        ..Ended::default()
    };
    // A parent counts only if it started before its child: Windows gives an
    // ended process's number to later ones, the dock's among them.
    let parent = |at: u32| {
        let up = processes.get(&at).map(|&(parent, _)| parent)?;
        still_parent(created(at), created(up)).then_some(up)
    };
    for pid in pids {
        let exe = processes.get(&pid).map(|(_, exe)| exe.as_str());
        match may_end(pid, own_pid, exe, parent) {
            Ok(()) if terminate(pid) => ended.gone += 1,
            Ok(()) => ended.refused += 1,
            Err(keep) => {
                ended.kept += 1;
                ended.kept_pids.push(pid);
                match keep {
                    Keep::Ours => ended.kept_ours += 1,
                    Keep::Shell => ended.kept_shell += 1,
                    Keep::Unknown => ended.kept_unknown += 1,
                }
            }
        }
    }
    ended
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Every process now: its parent and program file name, by id.
fn processes() -> HashMap<u32, (u32, String)> {
    let mut out = HashMap::new();
    // SAFETY: plain call; the handle is closed by `Owned`.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let snapshot = Owned(snapshot);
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

/// Ends one process. False when Windows doesn't allow it (an
/// administrator's process) or it is already gone.
fn terminate(pid: u32) -> bool {
    // SAFETY: plain call; the handle is closed by `Owned`.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) }) else {
        return false;
    };
    let process = Owned(handle);
    // SAFETY: a handle opened with PROCESS_TERMINATE above.
    unsafe { TerminateProcess(process.0, 1) }.is_ok()
}
