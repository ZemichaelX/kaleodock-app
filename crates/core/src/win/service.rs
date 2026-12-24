//! Hears when one of Windows' own services starts or stops (sound's
//! `Audiosrv`, Wi-Fi's `WlanSvc`), so what was set up with it is set up
//! again. Windows calls back on its own thread, which only calls the
//! [`Wake`]; nothing polls, and it needs no admin rights: the service is
//! only asked for its state.

use std::ffi::c_void;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, PSC_NOTIFICATION_REGISTRATION,
    SC_EVENT_STATUS_CHANGE, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_NOTIFY_RUNNING,
    SERVICE_NOTIFY_STOPPED, SERVICE_QUERY_STATUS, SubscribeServiceChangeNotifications,
    UnsubscribeServiceChangeNotifications,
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
    _service: Handle,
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
            _service: service,
            _wake: wake,
        })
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
    use std::process::Command;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_service_that_isnt_there_is_an_error() {
        assert!(ServiceWatch::new("KaleoNoSuchService", Arc::new(|| {})).is_err());
    }

    /// Only on a CI machine: it restarts Windows' sound for real.
    #[test]
    fn a_restarted_service_is_heard() -> Result<()> {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            println!("NOT JUDGED a_restarted_service_is_heard: only on a CI machine");
            return Ok(());
        }
        let (heard, hears) = channel();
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
        while hears.recv_timeout(Duration::from_secs(3)).is_ok() {}
        for what in ["stop", "start"] {
            let done = net(what);
            assert!(
                hears.recv_timeout(Duration::from_secs(30)).is_ok(),
                "{what} wasn't heard: {done:?}"
            );
        }
        drop(watch);
        Ok(())
    }
}
