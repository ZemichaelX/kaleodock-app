//! Hears when one of Windows' own services starts or stops (sound's
//! `Audiosrv`, Wi-Fi's `WlanSvc`), so what was set up with it is set up
//! again. Windows calls back on its own thread, which only calls the
//! [`Wake`]; nothing polls, and it needs no admin rights: the service is
//! only asked for its state.

use std::ffi::c_void;

use windows::Win32::Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SUCCESS};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, PSC_NOTIFICATION_REGISTRATION,
    QueryServiceStatus, SC_EVENT_STATUS_CHANGE, SC_HANDLE, SC_MANAGER_CONNECT,
    SERVICE_NOTIFY_RUNNING, SERVICE_NOTIFY_STOPPED, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_STATUS, SubscribeServiceChangeNotifications, UnsubscribeServiceChangeNotifications,
};
use windows::core::{HSTRING, PCWSTR, Result};

use crate::tray::Wake;

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by `ServiceWatch::new`, closed once here.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

/// Calls its wake when the service has started or stopped, until dropped.
pub struct ServiceWatch {
    registration: PSC_NOTIFICATION_REGISTRATION,
    // After the registration has ended (`Drop`): the service, then the wake
    // it called.
    service: Handle,
    _wake: Box<Wake>,
}

impl ServiceWatch {
    /// Watches the service with that name (its short one, `Audiosrv`).
    pub fn new(name: &str, wake: Wake) -> Result<Self> {
        // SAFETY: null names mean this PC and its active services.
        let manager =
            Handle(unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }?);
        // SAFETY: a live manager handle and a name that outlives the call.
        let service =
            Handle(unsafe { OpenServiceW(manager.0, &HSTRING::from(name), SERVICE_QUERY_STATUS) }?);
        let wake = Box::new(wake);
        let mut registration = PSC_NOTIFICATION_REGISTRATION::default();
        // SAFETY: the boxed wake and the service handle outlive the
        // registration, which ends in Drop before either goes.
        let subscribed = unsafe {
            SubscribeServiceChangeNotifications(
                service.0,
                SC_EVENT_STATUS_CHANGE,
                Some(changed),
                Some(std::ptr::from_ref::<Wake>(&wake).cast()),
                &raw mut registration,
            )
        };
        if subscribed != ERROR_SUCCESS.0 {
            return Err(windows::Win32::Foundation::WIN32_ERROR(subscribed).into());
        }
        Ok(Self {
            registration,
            service,
            _wake: wake,
        })
    }

    /// Whether the service runs now; one that starts or stops doesn't.
    pub fn runs(&self) -> Result<bool> {
        let mut status = SERVICE_STATUS::default();
        // SAFETY: a live service handle and a valid out pointer.
        unsafe { QueryServiceStatus(self.service.0, &raw mut status) }?;
        Ok(status.dwCurrentState == SERVICE_RUNNING)
    }
}

/// Whether trying again is of no use for what isn't there: its service is
/// stopped, and `watch` hears when it starts, or this PC has no such
/// service. Each try asks Windows some sixty things, which an idle dock
/// shouldn't (KD-219).
#[must_use]
pub fn worth_waiting_for(watch: &Result<ServiceWatch>) -> bool {
    match watch {
        Ok(watch) => matches!(watch.runs(), Ok(false)),
        Err(err) => err.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult(),
    }
}

impl Drop for ServiceWatch {
    fn drop(&mut self) {
        // SAFETY: registered in `new`, ended once. It waits for a callback
        // that runs now, so the wake isn't called after this.
        unsafe { UnsubscribeServiceChangeNotifications(self.registration) };
    }
}

unsafe extern "system" fn changed(what: u32, context: *const c_void) {
    if context.is_null() || ![SERVICE_NOTIFY_RUNNING.0, SERVICE_NOTIFY_STOPPED.0].contains(&what) {
        return;
    }
    // SAFETY: `context` is the boxed Wake set in `ServiceWatch::new`, alive
    // until the registration has ended.
    let wake = unsafe { &*context.cast::<Wake>() };
    wake();
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::Command;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_service_that_isnt_there_is_an_error() {
        let watch = ServiceWatch::new("KaleoNoSuchService", Arc::new(|| {}));
        assert!(watch.is_err());
        assert!(worth_waiting_for(&watch));
    }

    #[test]
    fn a_service_that_runs_is_tried_again() -> Result<()> {
        // Windows doesn't run without this one.
        let watch = ServiceWatch::new("RpcSs", Arc::new(|| {}));
        assert!(!worth_waiting_for(&watch));
        assert!(watch?.runs()?);
        Ok(())
    }

    /// Only on a CI machine: it restarts Windows' sound for real.
    #[test]
    fn a_restarted_service_is_heard() -> Result<()> {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            // Straight to stderr: the test's own output isn't shown when it passes.
            let _ = writeln!(
                std::io::stderr(),
                "NOT JUDGED a_restarted_service_is_heard: only on a CI machine"
            );
            return Ok(());
        }
        let (heard, news) = channel();
        let heard = Mutex::new(heard);
        let watch = ServiceWatch::new(
            "Audiosrv",
            Arc::new(move || {
                if let Ok(heard) = heard.lock() {
                    let _ = heard.send(());
                }
            }),
        )?;
        let net = |what: &str| Command::new("net").args([what, "Audiosrv", "/y"]).output();
        // Running to begin with, whatever this machine had.
        let _ = net("start");
        while news.recv_timeout(Duration::from_secs(3)).is_ok() {}
        for what in ["stop", "start"] {
            let done = net(what);
            assert!(
                news.recv_timeout(Duration::from_secs(30)).is_ok(),
                "{what} wasn't heard: {done:?}"
            );
            assert_eq!(watch.runs()?, what == "start", "after {what}");
        }
        drop(watch);
        Ok(())
    }
}
