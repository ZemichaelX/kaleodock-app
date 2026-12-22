//! When WebView2's page process ends on its own (`kaleo_core::page_crash`).
//!
//! Without this, a crashed page process leaves every window of ours empty
//! while the taskbar stays hidden. Each web view hears of it here: the page
//! loads again in a new process, and if that keeps happening, or the
//! browser process itself ends (every web view goes with it), the app quits
//! through its usual exit, which puts the taskbar back. The recycle ends the
//! page process on purpose (`recycle`); its reports never count
//! (`kaleo_core::page_crash::whose`).

use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use kaleo_core::page_crash::{Answer, Crashes, Whose, whose};
use tauri::{Manager, Runtime, WebviewWindow};
use tracing::{debug, error, info, warn};

static CRASHES: Mutex<Crashes> = Mutex::new(Crashes::new());

/// Listens on `window`'s web view for its processes ending. Logs and goes on
/// without it if WebView2 refuses the listener.
pub fn watch<R: Runtime>(window: &WebviewWindow<R>) {
    use webview2_com::ProcessFailedEventHandler;

    let label = window.label().to_owned();
    let on_failure = window.clone();
    let asked = window.with_webview(move |webview| {
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                failed(&on_failure, &args);
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: a COM call on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let added = unsafe { webview.controller().CoreWebView2() }
            // SAFETY: as above, on the web view we just obtained; the token
            // is a local.
            .and_then(|core| unsafe { core.add_ProcessFailed(&handler, &raw mut token) });
        if let Err(err) = added {
            warn!(%err, label, "a web view won't report its page process ending");
        }
    });
    if let Err(err) = asked {
        warn!(%err, "a web view won't report its page process ending");
    }
}

/// One report from WebView2. On the UI thread.
fn failed<R: Runtime>(
    window: &WebviewWindow<R>,
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ProcessFailedEventArgs,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        COREWEBVIEW2_PROCESS_FAILED_REASON, ICoreWebView2ProcessFailedEventArgs2,
    };
    use windows::core::Interface;

    let label = window.label();
    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
    // SAFETY: on the arguments WebView2 just passed us; the out pointer is
    // a local.
    if unsafe { args.ProcessFailedKind(&raw mut kind) }.is_err() {
        return;
    }
    let (mut reason, mut exit_code) = (COREWEBVIEW2_PROCESS_FAILED_REASON::default(), 0);
    if let Ok(more) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
        // SAFETY: as above.
        let _ = unsafe { more.Reason(&raw mut reason) };
        // SAFETY: as above.
        let _ = unsafe { more.ExitCode(&raw mut exit_code) };
    }
    let (kind_n, reason_n) = (kind.0, reason.0);

    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
        let (ended_ago, reloaded) = crate::recycle::ended_lately();
        match whose(ended_ago, reloaded, exit_code) {
            Whose::Recycle => {
                debug!(label, exit_code, "page process ended by the recycle");
                return;
            }
            Whose::AfterRecycle => {
                info!(
                    label,
                    exit_code,
                    "page process ended just after a recycle; the page loads again, not counted"
                );
                load_again(window);
                return;
            }
            Whose::Crash => {}
        }
        match CRASHES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ended(Instant::now())
        {
            Answer::LoadAgain => {
                warn!(
                    label,
                    reason = reason_n,
                    exit_code,
                    "page process ended on its own; the page loads again"
                );
                load_again(window);
            }
            Answer::Quit => {
                error!(
                    label,
                    reason = reason_n,
                    exit_code,
                    "page process keeps ending; quitting so the taskbar comes back"
                );
                quit(window);
            }
        }
    } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
        error!(
            label,
            reason = reason_n,
            exit_code,
            "WebView2's browser process ended; quitting so the taskbar comes back"
        );
        quit(window);
    } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
        warn!(label, "page process not answering");
    } else {
        // GPU, utility and other helper processes: WebView2 starts them
        // again on its own.
        info!(
            label,
            kind = kind_n,
            reason = reason_n,
            exit_code,
            "a WebView2 helper process ended"
        );
    }
}

/// The page that was in `window` loads again, after this report is done.
fn load_again<R: Runtime>(window: &WebviewWindow<R>) {
    let Ok(page) = window.url() else {
        warn!(
            label = window.label(),
            "the page's address is unknown; it can't load again"
        );
        return;
    };
    if window.label() == crate::DOCK_LABEL {
        crate::dock::pages_reloading();
    }
    let later = window.clone();
    let queued = window.run_on_main_thread(move || {
        if let Err(err) = later.navigate(page) {
            warn!(%err, label = later.label(), "the page did not load again");
        }
    });
    if let Err(err) = queued {
        warn!(%err, "the page could not be loaded again");
    }
}

/// Quits through the app's usual exit, once.
fn quit<R: Runtime>(window: &WebviewWindow<R>) {
    if crate::exiting() {
        return;
    }
    crate::quit(window.app_handle());
}
