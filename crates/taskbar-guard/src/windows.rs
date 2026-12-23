//! The real Windows implementations of the guard's seams.
//!
//! Calls into Explorer use the async or message-based forms where one exists,
//! so a hung Explorer can't hang the dock or the watchdog.

use std::io;
use std::path::Path;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HWND, LPARAM};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE, REG_SZ,
    RRF_RT_REG_BINARY, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindowAsync,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::guard::{GuardError, LogonRecovery, TaskbarShell};

pub mod instance;
pub mod peek;
pub mod quiet;
pub use instance::app_is_running;

/// The primary taskbar, if Explorer is running.
#[must_use]
pub fn primary_taskbar() -> Option<HWND> {
    // SAFETY: FindWindowW only reads the two string pointers, which are
    // static wide literals or null.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()
}

/// Every taskbar window: the primary one, then one per secondary monitor.
fn all_taskbars() -> Vec<HWND> {
    let mut found: Vec<HWND> = primary_taskbar().into_iter().collect();
    let mut after: Option<HWND> = None;
    // Bounded: a PC has far fewer monitors than this.
    for _ in 0..32 {
        // SAFETY: plain window lookup; the class name is a static literal.
        let next =
            unsafe { FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) };
        match next {
            Ok(hwnd) if !hwnd.is_invalid() => {
                found.push(hwnd);
                after = Some(hwnd);
            }
            _ => break,
        }
    }
    found
}

fn show_async(hwnd: HWND, visible: bool) {
    let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
    // SAFETY: ShowWindowAsync posts a message and accepts any window handle,
    // even a stale one. The return value is the previous visibility, not an
    // error, so it is ignored.
    let _ = unsafe { ShowWindowAsync(hwnd, cmd) };
}

/// `APPBARDATA` is a few dozen bytes, so the cast can't truncate.
#[allow(clippy::cast_possible_truncation)]
const APPBARDATA_SIZE: u32 = size_of::<APPBARDATA>() as u32;

fn appbar_state(taskbar: HWND) -> u32 {
    let mut data = APPBARDATA {
        cbSize: APPBARDATA_SIZE,
        hWnd: taskbar,
        ..Default::default()
    };
    // SAFETY: `data` is a valid, initialised APPBARDATA that outlives the call.
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &raw mut data) };
    u32::try_from(state).unwrap_or(0)
}

/// The live Windows taskbar.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsShell;

impl TaskbarShell for WindowsShell {
    fn is_autohide(&self) -> Result<bool, GuardError> {
        let taskbar = primary_taskbar().ok_or(GuardError::ShellUnavailable)?;
        Ok(appbar_state(taskbar) & ABS_AUTOHIDE != 0)
    }

    fn set_autohide(&self, on: bool) -> Result<(), GuardError> {
        let taskbar = primary_taskbar().ok_or(GuardError::ShellUnavailable)?;
        let state = if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP };
        let mut data = APPBARDATA {
            cbSize: APPBARDATA_SIZE,
            hWnd: taskbar,
            lParam: LPARAM(isize::try_from(state).unwrap_or_default()),
            ..Default::default()
        };
        // SAFETY: `data` is a valid, initialised APPBARDATA that outlives the call.
        unsafe { SHAppBarMessage(ABM_SETSTATE, &raw mut data) };
        // ABM_SETSTATE has no useful return value, and the Windows 11
        // taskbar may apply it a moment later: read the state back.
        for _ in 0..SETSTATE_CHECKS {
            if self.is_autohide()? == on {
                return Ok(());
            }
            std::thread::sleep(SETSTATE_CHECK_INTERVAL);
        }
        Err(GuardError::ShellCall {
            call: "ABM_SETSTATE",
        })
    }

    fn saved_autohide(&self) -> Option<bool> {
        let bytes = read_stuck_rects()?;
        bytes
            .get(STUCK_RECTS_STATE_BYTE)
            .map(|state| u32::from(*state) & ABS_AUTOHIDE != 0)
    }

    fn save_autohide(&self, on: bool) -> Result<(), GuardError> {
        let failed = || GuardError::ShellCall {
            call: "save StuckRects3",
        };
        let mut bytes = read_stuck_rects().ok_or_else(failed)?;
        let flag = u8::try_from(ABS_AUTOHIDE).unwrap_or(1);
        let state = bytes.get_mut(STUCK_RECTS_STATE_BYTE).ok_or_else(failed)?;
        if on {
            *state |= flag;
        } else {
            *state &= !flag;
        }
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        // SAFETY: both strings are static literals and `bytes` outlives the call.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                STUCK_RECTS_KEY,
                STUCK_RECTS_VALUE,
                REG_BINARY.0,
                Some(bytes.as_ptr().cast()),
                len,
            )
        }
        .ok()
        .map_err(|_| failed())
    }

    fn hide_primary(&self) -> Result<(), GuardError> {
        let taskbar = primary_taskbar().ok_or(GuardError::ShellUnavailable)?;
        show_async(taskbar, false);
        Ok(())
    }

    fn show_all(&self) -> Result<(), GuardError> {
        let taskbars = all_taskbars();
        if taskbars.is_empty() {
            return Err(GuardError::ShellUnavailable);
        }
        for hwnd in taskbars {
            show_async(hwnd, true);
        }
        Ok(())
    }

    fn primary_visible(&self) -> Option<bool> {
        primary_taskbar_visible()
    }
}

/// How long `set_autohide` gives the taskbar to apply the change.
const SETSTATE_CHECKS: u32 = 20;
const SETSTATE_CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);

/// Where Explorer saves the taskbar's settings for the user, and reads them
/// back at sign-in or when it reloads them. Byte 8 of `Settings` holds the
/// same `ABS_*` flags as `ABM_GETSTATE`.
const STUCK_RECTS_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StuckRects3");
const STUCK_RECTS_VALUE: PCWSTR = w!("Settings");
const STUCK_RECTS_STATE_BYTE: usize = 8;

fn read_stuck_rects() -> Option<Vec<u8>> {
    let mut size = 0u32;
    // SAFETY: both strings are static literals; this call only asks the size.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            STUCK_RECTS_KEY,
            STUCK_RECTS_VALUE,
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&raw mut size),
        )
    }
    .ok()
    .ok()?;
    let mut bytes = vec![0u8; usize::try_from(size).ok()?];
    // SAFETY: `bytes` holds `size` bytes and outlives the call.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            STUCK_RECTS_KEY,
            STUCK_RECTS_VALUE,
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    }
    .ok()
    .ok()?;
    bytes.truncate(usize::try_from(size).ok()?);
    (bytes.len() > STUCK_RECTS_STATE_BYTE).then_some(bytes)
}

/// Whether the primary taskbar window is visible right now.
#[must_use]
pub fn primary_taskbar_visible() -> Option<bool> {
    // SAFETY: IsWindowVisible accepts any handle and only reads window state.
    primary_taskbar().map(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
}

const RUN_ONCE_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce");
const RUN_ONCE_VALUE: PCWSTR = w!("KaleoDockTaskbarRestore");

/// Sign-in safety net: a per-user `RunOnce` value that runs
/// `kaleo-watchdog.exe --restore` at the next sign-in. Windows deletes the
/// value before it runs, and we delete it on every clean restore, so it only
/// exists while the taskbar is actually hidden.
#[derive(Debug, Clone)]
pub struct RunOnceRecovery {
    command: HSTRING,
}

impl RunOnceRecovery {
    #[must_use]
    pub fn new(watchdog_exe: &Path) -> Self {
        let command = format!("\"{}\" --restore", watchdog_exe.display());
        Self {
            command: HSTRING::from(command),
        }
    }
}

/// An open registry key, closed on drop.
struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: the key was opened by RegCreateKeyExW and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl LogonRecovery for RunOnceRecovery {
    fn arm(&self) -> io::Result<()> {
        let mut key = HKEY::default();
        // SAFETY: the key path is a static literal and `key` receives the handle.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                RUN_ONCE_KEY,
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &raw mut key,
                None,
            )
        }
        .ok()?;
        let key = RegKey(key);
        let wide: &[u16] = &self.command;
        // REG_SZ data is the UTF-16 string including its terminating null.
        let bytes: Vec<u8> = wide
            .iter()
            .chain(std::iter::once(&0u16))
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        // SAFETY: `key` is open with KEY_SET_VALUE and `bytes` outlives the call.
        unsafe { RegSetValueExW(key.0, RUN_ONCE_VALUE, None, REG_SZ, Some(&bytes)) }.ok()?;
        Ok(())
    }

    fn disarm(&self) -> io::Result<()> {
        // SAFETY: both strings are static literals.
        let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_ONCE_KEY, RUN_ONCE_VALUE) };
        if result.is_ok() || result == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(result.0.cast_signed()))
        }
    }
}

pub mod process {
    //! Process handles for the app and the watchdog to watch each other.
    //! Waiting on a process handle costs no CPU: the thread sleeps in the
    //! kernel until the process ends.

    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use std::time::Duration;

    use windows::Win32::Foundation::{FILETIME, HANDLE, STILL_ACTIVE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, INFINITE, OpenEventW,
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        SYNCHRONIZATION_SYNCHRONIZE, SetEvent, TerminateProcess, WaitForMultipleObjects,
        WaitForSingleObject,
    };
    use windows::core::HSTRING;

    /// A process we can wait on, checked against its creation time so a
    /// reused process id can never be mistaken for the one we meant.
    #[derive(Debug)]
    pub struct WatchedProcess {
        handle: OwnedHandle,
    }

    fn creation_time(handle: HANDLE) -> Option<u64> {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: `handle` is open with query rights and all four
        // out-pointers are valid for the duration of the call.
        unsafe {
            GetProcessTimes(
                handle,
                &raw mut created,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        }
        .ok()?;
        Some((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }

    /// Creation time of the current process (100 ns ticks since 1601).
    #[must_use]
    pub fn current_creation_time() -> Option<u64> {
        // SAFETY: the pseudo handle of the current process is always valid
        // and never needs closing.
        creation_time(unsafe { GetCurrentProcess() })
    }

    impl WatchedProcess {
        /// Opens `pid` if it is still the process created at `created`.
        #[must_use]
        pub fn open(pid: u32, created: u64) -> Option<Self> {
            // SAFETY: OpenProcess has no pointer arguments; on success we own
            // the returned handle and wrap it right away.
            let raw = unsafe {
                OpenProcess(
                    PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    pid,
                )
            }
            .ok()?;
            // SAFETY: `raw` is a fresh, open handle that nothing else owns.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            let watched = Self { handle };
            (creation_time(watched.raw()) == Some(created)).then_some(watched)
        }

        /// Opens `pid` without a creation-time check, for a process we just
        /// started ourselves, then reads its creation time.
        #[must_use]
        pub fn open_fresh(pid: u32) -> Option<Self> {
            // SAFETY: as in `open`.
            let raw = unsafe {
                OpenProcess(
                    PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    pid,
                )
            }
            .ok()?;
            // SAFETY: as in `open`.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            Some(Self { handle })
        }

        fn raw(&self) -> HANDLE {
            HANDLE(self.handle.as_raw_handle())
        }

        /// The exit code of a process that has ended, or `None` while it
        /// runs or if Windows won't say.
        #[must_use]
        pub fn exit_code(&self) -> Option<u32> {
            let mut code = 0u32;
            // SAFETY: the handle is open with query rights and `code`
            // outlives the call.
            unsafe { GetExitCodeProcess(self.raw(), &raw mut code) }.ok()?;
            (code != STILL_ACTIVE.0.cast_unsigned()).then_some(code)
        }

        /// Blocks until the process ends. Returns false if the wait failed.
        #[must_use]
        pub fn wait_for_exit(&self) -> bool {
            // SAFETY: the handle is open with SYNCHRONIZE access.
            let result = unsafe { WaitForSingleObject(self.raw(), INFINITE) };
            result == WAIT_OBJECT_0
        }

        /// Blocks until the process ends or `limit` passes. Returns whether
        /// it ended.
        #[must_use]
        pub fn wait_for_exit_within(&self, limit: std::time::Duration) -> bool {
            let ms = u32::try_from(limit.as_millis())
                .unwrap_or(u32::MAX)
                .min(INFINITE - 1);
            // SAFETY: the handle is open with SYNCHRONIZE access.
            let result = unsafe { WaitForSingleObject(self.raw(), ms) };
            result == WAIT_OBJECT_0
        }
    }

    /// How long ago a process created at `created` (100 ns ticks since
    /// 1601) started.
    #[must_use]
    pub fn age(created: u64) -> Duration {
        // SAFETY: no arguments; it only reads the clock.
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
        Duration::from_nanos(now.saturating_sub(created).saturating_mul(100))
    }

    /// Ends `pid` with `code` if it is still the process created at
    /// `created`. Returns whether it was told to end.
    #[must_use]
    pub fn end(pid: u32, created: u64, code: u32) -> bool {
        // SAFETY: OpenProcess has no pointer arguments; on success we own
        // the returned handle and wrap it right away.
        let Ok(raw) = (unsafe {
            OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            )
        }) else {
            return false;
        };
        // SAFETY: `raw` is a fresh, open handle that nothing else owns.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
        let raw = HANDLE(handle.as_raw_handle());
        if creation_time(raw) != Some(created) {
            return false;
        }
        // SAFETY: the handle is open with terminate rights.
        unsafe { TerminateProcess(raw, code) }.is_ok()
    }

    /// The app's word to its watchdog that its start is over (KD-065): the
    /// dock has drawn, or the app runs without one (the license window). A
    /// named event, one per app process, so the watchdog can wait on it
    /// beside the app's process handle without polling.
    #[derive(Debug)]
    pub struct Settled {
        handle: OwnedHandle,
    }

    /// What came of [`WatchedProcess::wait_until_settled`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Waited {
        Ended,
        Settled,
        TimedOut,
        Failed,
    }

    fn settled_name(pid: u32, created: u64) -> HSTRING {
        HSTRING::from(format!("Local\\KaleoDock.Settled.{pid}.{created}"))
    }

    impl Settled {
        /// Made by the app for itself, before its watchdog starts.
        #[must_use]
        pub fn create() -> Option<Self> {
            let created = current_creation_time()?;
            let name = settled_name(std::process::id(), created);
            // SAFETY: `name` outlives the call; a manual-reset event that
            // starts unset.
            let raw = unsafe { CreateEventW(None, true, false, &name) }.ok()?;
            // SAFETY: `raw` is a fresh, open handle that nothing else owns.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            Some(Self { handle })
        }

        /// Opened by the watchdog for the app it watches. `None` for an app
        /// that made none.
        #[must_use]
        pub fn open(pid: u32, created: u64) -> Option<Self> {
            let name = settled_name(pid, created);
            // SAFETY: `name` outlives the call; wait rights only.
            let raw = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &name) }.ok()?;
            // SAFETY: `raw` is a fresh, open handle that nothing else owns.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
            Some(Self { handle })
        }

        /// The start is over. Setting it again does nothing more.
        pub fn set(&self) -> bool {
            // SAFETY: the handle was made by `create`, with every right.
            unsafe { SetEvent(HANDLE(self.handle.as_raw_handle())) }.is_ok()
        }
    }

    impl WatchedProcess {
        /// Blocks until the process ends, `settled` is set, or `limit`
        /// passes, whichever comes first.
        #[must_use]
        pub fn wait_until_settled(&self, settled: &Settled, limit: Duration) -> Waited {
            let ms = u32::try_from(limit.as_millis())
                .unwrap_or(u32::MAX)
                .min(INFINITE - 1);
            let handles = [self.raw(), HANDLE(settled.handle.as_raw_handle())];
            // SAFETY: both handles are open with SYNCHRONIZE access and
            // outlive the call.
            let result = unsafe { WaitForMultipleObjects(&handles, false, ms) };
            if result == WAIT_OBJECT_0 {
                Waited::Ended
            } else if result.0 == WAIT_OBJECT_0.0 + 1 {
                Waited::Settled
            } else if result == WAIT_TIMEOUT {
                Waited::TimedOut
            } else {
                Waited::Failed
            }
        }
    }
}
