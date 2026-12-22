//! What Commands does at a press, where nothing else in the app does it
//! yet. All of it is built in: no command is typed, and no program is run
//! but File Explorer's own window.
#![cfg(windows)]

use std::sync::Arc;

use kaleo_core::win::apps::shell;
use kaleo_core::win::audio::Microphone;
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::com::Com;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The lock screen, as Win+L.
    Lock,
    Sleep,
    /// Empties the clipboard.
    Forget,
    /// A File Explorer window.
    Explorer,
}

/// Whether Windows took it.
pub fn run(act: Act) -> bool {
    info!(?act, "commands: run");
    let done = match act {
        // SAFETY: takes no arguments.
        Act::Lock => unsafe { LockWorkStation() }.map_err(|err| err.to_string()),
        Act::Sleep => sleep().map_err(|err| err.to_string()),
        Act::Forget => arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.clear())
            .map_err(|err| err.to_string()),
        Act::Explorer => {
            let _com = Com::enter();
            shell::open("shell:MyComputerFolder", None, false).map_err(|err| err.to_string())
        }
    };
    if let Err(err) = &done {
        warn!(%err, ?act, "commands: not done");
    }
    done.is_ok()
}

/// Whether the default microphone is off for every app; none without one.
/// The Control Center only keeps it while it is open.
pub fn muted() -> Option<bool> {
    let _com = Com::enter();
    microphone()?.muted()
}

pub fn mute(muted: bool) {
    let _com = Com::enter();
    if let Some(microphone) = microphone() {
        microphone.set_muted(muted);
    }
}

fn microphone() -> Option<Microphone> {
    Microphone::open(Arc::new(|| {}))
}

/// Sleep, as in the Start menu: nothing is closed, and what wakes the PC by
/// itself still does.
fn sleep() -> windows::core::Result<()> {
    allow()?;
    // SAFETY: plain values.
    if unsafe { SetSuspendState(false, false, false) } {
        Ok(())
    } else {
        Err(windows::core::Error::from_thread())
    }
}

/// Every user may put the PC to sleep, but a program has to say it means to.
fn allow() -> windows::core::Result<()> {
    let mut token = HANDLE::default();
    // SAFETY: takes no arguments.
    let own = unsafe { GetCurrentProcess() };
    let rights = TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY;
    // SAFETY: this process, and a local to fill.
    unsafe { OpenProcessToken(own, rights, &raw mut token) }?;
    let mut luid = LUID::default();
    // SAFETY: a static name, and a local to fill.
    let known = unsafe { LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &raw mut luid) };
    let wanted = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    let allowed = known.and_then(|()| {
        // SAFETY: an open token, and a local that outlives the call.
        unsafe { AdjustTokenPrivileges(token, false, Some(&raw const wanted), 0, None, None) }
    });
    // SAFETY: opened above and not used again.
    let _ = unsafe { CloseHandle(token) };
    allowed
}
