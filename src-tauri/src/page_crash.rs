//! When WebView2's page process ends (`kaleo_core::page_crash`).
//!
//! Without this, a crashed page process leaves every window of ours empty
//! while the taskbar stays hidden. Each web view hears of it here: the page
//! loads again in a new process, and if that keeps happening, or the
//! browser process itself ends (every web view goes with it), the app quits
//! through its usual exit, which puts the taskbar back.
//!
//! WebView2's report doesn't name the process, so this holds a handle on
//! every page process (taken when WebView2 says its processes changed) and,
//! on each report, looks which exited and with what exit code. Only the
//! exact processes the recycle ended ([`recycle_ends`]), with its exit
//! code, are the recycle's; anything else is a crash and counts. Nothing
//! polls: the handles are only looked at when WebView2 reports.

use std::cell::RefCell;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use kaleo_core::page_crash::{Act, Answer, Reports, Whose, act};
use tauri::{Manager, Runtime, WebviewWindow};
use tracing::{debug, error, info, warn};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2Environment8,
};

/// The page processes held, and what the recycle ended.
struct Tracker {
    /// Each page process and a handle on it (to wait on and read its exit
    /// code), until it is seen exited.
    held: Vec<(u32, isize)>,
    /// The page processes the recycle ended, until they are seen exited.
    recycle_ended: Vec<u32>,
    /// The last [`GONE_KEPT`] page processes seen exited. WebView2 can list
    /// one a moment longer; it is not held again, or its ending would be
    /// judged twice (CI on 503050a: the recycle's ending, seen again by the
    /// next web view, counted as a crash).
    gone: Vec<u32>,
    /// Every report so far, judged (`kaleo_core::page_crash::Reports`).
    reports: Reports,
}

static TRACKER: Mutex<Tracker> = Mutex::new(Tracker {
    held: Vec::new(),
    recycle_ended: Vec::new(),
    gone: Vec::new(),
    reports: Reports::new(),
});

/// How many exited page processes [`Tracker::gone`] remembers.
const GONE_KEPT: usize = 32;

/// How long a report of a page process ending waits for Windows to mark a
/// held one ended, when none is yet. WebView2 can tell of the ending before
/// the process is over (CI 51793807572, KD-361: a new page process killed
/// after a recycle was told with nothing seen exited, and so taken for the
/// recycle's). Short: this is the UI thread.
const END_SEEN_WITHIN: u32 = 40;

thread_local! {
    /// The one WebView2 environment every web view shares. UI thread.
    static ENVIRONMENT: RefCell<Option<ICoreWebView2Environment8>> = const { RefCell::new(None) };
}

fn tracker() -> std::sync::MutexGuard<'static, Tracker> {
    TRACKER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The recycle is about to end `pids` (it holds its own handles on them, so
/// the ids can't be used again meanwhile). Their endings are its own.
pub fn recycle_ends(pids: &[u32]) {
    let mut tracker = tracker();
    for &pid in pids {
        hold(&mut tracker, pid);
        if !tracker.recycle_ended.contains(&pid) {
            tracker.recycle_ended.push(pid);
        }
    }
}

/// The recycle saw every process in `ended` exit and every page hear it:
/// those endings are settled, so they are let go of here. Until then a
/// page process that ends unseen is taken for one of the recycle's; after
/// it, an ending counts (CI 51596017160: a page process killed 19 ms after
/// a recycle, before anything held it, was judged the recycle's).
pub fn recycle_settled(ended: &[u32]) {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};

    let mut tracker = tracker();
    let mut closing = Vec::new();
    tracker.held.retain(|&(pid, raw)| {
        let settled = ended.contains(&pid);
        if settled {
            closing.push(raw);
        }
        !settled
    });
    for raw in closing {
        // SAFETY: the handle was ours (taken in `hold`) and has just left
        // the list, so it is closed once, here.
        let _ = unsafe { CloseHandle(HANDLE(raw as *mut _)) };
    }
    tracker.recycle_ended.retain(|pid| !ended.contains(pid));
    for &pid in ended {
        if tracker.gone.contains(&pid) {
            continue;
        }
        if tracker.gone.len() == GONE_KEPT {
            tracker.gone.remove(0);
        }
        tracker.gone.push(pid);
    }
}

/// The page processes the recycle started: held at once, so one that ends
/// in the next moment is seen with its exit code.
pub fn hold_new(pids: &[u32]) {
    let mut tracker = tracker();
    for &pid in pids {
        hold(&mut tracker, pid);
    }
}

/// Listens on `window`'s web view for its processes ending; the first one
/// also follows the environment's page processes. Logs and goes on without
/// it if WebView2 refuses.
pub fn watch<R: Runtime>(window: &WebviewWindow<R>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
    use webview2_com::{ProcessFailedEventHandler, ProcessInfosChangedEventHandler};
    use windows::core::Interface;

    let label = window.label().to_owned();
    let on_failure = window.clone();
    let asked = window.with_webview(move |webview| {
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                failed(&on_failure, &args);
            }
            Ok(())
        }));
        // SAFETY: a COM call on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let core = match unsafe { webview.controller().CoreWebView2() } {
            Ok(core) => core,
            Err(err) => {
                warn!(%err, label, "a web view won't report its page process ending");
                return;
            }
        };
        let mut token = 0i64;
        // SAFETY: as above, on the web view we just obtained; the token is
        // a local.
        if let Err(err) = unsafe { core.add_ProcessFailed(&handler, &raw mut token) } {
            warn!(%err, label, "a web view won't report its page process ending");
        }
        follow_leaving(&core, &label);
        if ENVIRONMENT.with_borrow(Option::is_some) {
            return;
        }
        let environment = core
            .cast::<ICoreWebView2_2>()
            // SAFETY: as above.
            .and_then(|core| unsafe { core.Environment() })
            .and_then(|environment| environment.cast::<ICoreWebView2Environment8>());
        let environment = match environment {
            Ok(environment) => environment,
            Err(err) => {
                warn!(%err, "page processes can't be followed; every ending counts as a crash");
                return;
            }
        };
        let changed = ProcessInfosChangedEventHandler::create(Box::new(|_, _| {
            hold_current();
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: as above, on the environment we just obtained; the token
        // is a local.
        if let Err(err) = unsafe { environment.add_ProcessInfosChanged(&changed, &raw mut token) } {
            warn!(%err, "page processes can't be followed; every ending counts as a crash");
        }
        ENVIRONMENT.set(Some(environment));
        hold_current();
    });
    if let Err(err) = asked {
        warn!(%err, "a web view won't report its page process ending");
    }
}

/// Tells the recycle each time this web view has reached `about:blank`
/// (`recycle::page_left`): it ends the old process only once every page
/// has left it, never under a page still leaving. UI thread.
fn follow_leaving(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    label: &str,
) {
    use webview2_com::NavigationCompletedEventHandler;

    let on_done = label.to_owned();
    let handler = NavigationCompletedEventHandler::create(Box::new(move |sender, _| {
        let Some(core) = sender else {
            return Ok(());
        };
        let back = stopped_page(&on_done);
        if source(&core).as_deref() != Some("about:blank") {
            return Ok(());
        }
        match back {
            // Stopped too late (`stop_leaving`): it went blank after all,
            // so its page loads again.
            Some(page) => {
                let page = windows::core::HSTRING::from(page.as_str());
                // SAFETY: a COM call on the live web view, on the UI thread;
                // the address is a local string WebView2 copies.
                if let Err(err) = unsafe { core.Navigate(&page) } {
                    warn!(%err, label = on_done, "a page stopped too late did not load again");
                }
            }
            None => crate::recycle::page_left(&on_done),
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: a COM call on the live web view, on the UI thread; the token
    // is a local.
    if let Err(err) = unsafe { core.add_NavigationCompleted(&handler, &raw mut token) } {
        warn!(%err, label, "a web view won't say when it has left its page; the recycle won't run");
    }
}

/// Pages a skipped recycle asked to stop leaving, with where each was,
/// until each next completes a navigation. UI thread.
static STOPPED: Mutex<Vec<(String, tauri::Url)>> = Mutex::new(Vec::new());

/// A skipped recycle: `window` was still on its way to `about:blank`. Its
/// navigation stops, so the page that shows stays and is not loaded again;
/// if it went blank all the same, it loads `page` again. UI thread.
pub fn stop_leaving<R: Runtime>(window: &WebviewWindow<R>, page: tauri::Url) {
    let label = window.label().to_owned();
    STOPPED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((label.clone(), page));
    let asked = window.with_webview(move |webview| {
        // SAFETY: COM calls on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let stopped = unsafe { webview.controller().CoreWebView2() }
            // SAFETY: as above, on the web view just obtained.
            .and_then(|core| unsafe { core.Stop() });
        if let Err(err) = stopped {
            warn!(%err, label, "a page could not stop leaving");
        }
    });
    if let Err(err) = asked {
        warn!(%err, label = window.label(), "a page could not stop leaving");
    }
}

/// Where `label` was, if a skipped recycle stopped it; forgets it either
/// way, as its navigation has now completed.
fn stopped_page(label: &str) -> Option<tauri::Url> {
    let mut stopped = STOPPED.lock().unwrap_or_else(PoisonError::into_inner);
    let at = stopped.iter().position(|(known, _)| known == label)?;
    Some(stopped.remove(at).1)
}

/// A new recycle starts: no page is waiting from an earlier one.
pub fn forget_stopped() {
    STOPPED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

/// The address the web view shows. UI thread.
fn source(core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2) -> Option<String> {
    let mut uri = windows::core::PWSTR::null();
    // SAFETY: a COM call on the live web view; `uri` is a local it fills,
    // freed by `take_pwstr`.
    unsafe { core.Source(&raw mut uri) }.ok()?;
    Some(webview2_com::take_pwstr(uri))
}

/// The environment a web view belongs to. UI thread.
pub fn environment_of(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> Option<ICoreWebView2Environment8> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
    use windows::core::Interface;

    // SAFETY: a COM call on the live controller, on the UI thread.
    let core = unsafe { controller.CoreWebView2() }.ok()?;
    // SAFETY: as above, on the web view we just obtained.
    let environment = unsafe { core.cast::<ICoreWebView2_2>().ok()?.Environment() }.ok()?;
    environment.cast().ok()
}

/// The environment's processes now, each with its kind. UI thread.
pub fn process_kinds(
    environment: &ICoreWebView2Environment8,
) -> Option<Vec<(u32, COREWEBVIEW2_PROCESS_KIND)>> {
    // SAFETY: a COM call on the live environment, on the UI thread.
    let infos = unsafe { environment.GetProcessInfos() }.ok()?;
    let mut count = 0;
    // SAFETY: on the collection WebView2 just returned; the out pointer is
    // a local.
    unsafe { infos.Count(&raw mut count) }.ok()?;
    let mut kinds = Vec::new();
    for index in 0..count {
        let (mut pid, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
        // SAFETY: as above, on an item of that collection.
        let process = unsafe { infos.GetValueAtIndex(index) }.ok()?;
        // SAFETY: as above; the out pointer is a local.
        unsafe { process.ProcessId(&raw mut pid) }.ok()?;
        // SAFETY: as above; the out pointer is a local.
        unsafe { process.Kind(&raw mut kind) }.ok()?;
        kinds.push((u32::try_from(pid).ok()?, kind));
    }
    Some(kinds)
}

/// The environment's page processes now. UI thread.
pub fn renderer_pids(environment: &ICoreWebView2Environment8) -> Option<Vec<u32>> {
    let kinds = process_kinds(environment)?;
    Some(
        kinds
            .into_iter()
            .filter(|&(_, kind)| kind == COREWEBVIEW2_PROCESS_KIND_RENDERER)
            .map(|(pid, _)| pid)
            .collect(),
    )
}

/// Takes a handle on every page process not held yet. UI thread.
fn hold_current() {
    let pids = ENVIRONMENT.with_borrow(|environment| environment.as_ref().and_then(renderer_pids));
    let Some(pids) = pids else {
        return;
    };
    let mut tracker = tracker();
    for pid in pids {
        hold(&mut tracker, pid);
    }
}

fn hold(tracker: &mut Tracker, pid: u32) {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    if tracker.held.iter().any(|(held, _)| *held == pid) {
        return;
    }
    // SAFETY: opens a process by id to wait on and read its exit code;
    // closed in `exited`.
    let opened = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
    };
    match opened {
        // Seen exited already and still listed: not held again. A new
        // process given the same id is running, so it is held.
        Ok(handle)
            if tracker.gone.contains(&pid) && {
                // SAFETY: a zero wait on the handle just opened, which is ours.
                let waited = unsafe { WaitForSingleObject(handle, 0) };
                waited == WAIT_OBJECT_0
            } =>
        {
            // SAFETY: the handle is ours and closed once, here.
            let _ = unsafe { CloseHandle(handle) };
        }
        Ok(handle) => tracker.held.push((pid, handle.0 as isize)),
        Err(err) => debug!(%err, "a page process can't be held"),
    }
}

/// The held page processes that have exited since the last look, with
/// their exit codes; their handles are closed.
fn exited(tracker: &mut Tracker) -> Vec<(u32, u32)> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

    let mut gone = Vec::new();
    tracker.held.retain(|&(pid, raw)| {
        let handle = HANDLE(raw as *mut _);
        // SAFETY: the handle is ours and open (taken in `hold`); a zero
        // wait only reads whether the process ended.
        if unsafe { WaitForSingleObject(handle, 0) } != WAIT_OBJECT_0 {
            return true;
        }
        let mut code = 0u32;
        // SAFETY: as above; the out pointer is a local.
        let _ = unsafe { GetExitCodeProcess(handle, &raw mut code) };
        // SAFETY: the handle is ours and closed once, here.
        let _ = unsafe { CloseHandle(handle) };
        gone.push((pid, code));
        false
    });
    for &(pid, _) in &gone {
        if tracker.gone.len() == GONE_KEPT {
            tracker.gone.remove(0);
        }
        tracker.gone.push(pid);
    }
    gone
}

/// Waits up to [`END_SEEN_WITHIN`] ms for any held page process to be
/// over. Whether one is.
fn any_ends_soon(tracker: &Tracker) -> bool {
    use windows::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::WaitForMultipleObjects;

    // Windows waits on at most this many at once (MAXIMUM_WAIT_OBJECTS).
    const AT_ONCE: usize = 64;

    let handles: Vec<HANDLE> = tracker
        .held
        .iter()
        .take(AT_ONCE)
        .map(|&(_, raw)| HANDLE(raw as *mut _))
        .collect();
    if handles.is_empty() {
        return false;
    }
    // SAFETY: every handle is ours and open (taken in `hold`, closed only
    // in `exited` and `recycle_settled`, under the same lock we hold).
    let waited = unsafe { WaitForMultipleObjects(&handles, false, END_SEEN_WITHIN) };
    waited != WAIT_TIMEOUT && usize::try_from(waited.0).is_ok_and(|index| index < handles.len())
}

/// What a report of the page process ending comes to: whose it is, and
/// for a crash, what to do. Counts each crash once.
fn judge(label: &str) -> (Whose, Option<Answer>, Vec<(u32, u32)>, bool) {
    hold_current();
    let mut tracker = tracker();
    let running: Vec<u32> = tracker.held.iter().map(|(pid, _)| *pid).collect();
    let mut gone = exited(&mut tracker);
    if gone.is_empty() && any_ends_soon(&tracker) {
        gone = exited(&mut tracker);
    }
    let recycle_ended = tracker.recycle_ended.clone();
    let judged = tracker
        .reports
        .judge(label, Instant::now(), &gone, &running, &recycle_ended);
    tracker
        .recycle_ended
        .retain(|pid| !gone.iter().any(|(exited, _)| exited == pid));
    (judged.whose, judged.answer, gone, judged.counted)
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
        let (mine, answer, gone, counted) = judge(label);
        crate::recycle::page_told(label);
        // Each process found ended, with its exit code: the recycle's line
        // names the processes it ended, to compare.
        let codes: Vec<String> = gone
            .iter()
            .map(|(pid, code)| format!("{pid}:{code:#x}"))
            .collect();
        // Counting may pass a crash over; loading the page again never does
        // (kaleo_core::page_crash::act).
        match (act(answer, blank(window)), mine) {
            (Act::Quit, _) => {
                error!(
                    label,
                    reason = reason_n,
                    exit_code,
                    ?codes,
                    "page process keeps ending; quitting so the taskbar comes back"
                );
                quit(window);
            }
            (Act::LeftToRecycle, _) => debug!(label, "page process ended by the recycle"),
            (Act::LoadAgain, Whose::Recycle) => {
                // Judged as the recycle's on a page the recycle hasn't
                // blanked: not counted (it may be the recycle's, told late),
                // but the page loads again, so the dock is never left blank.
                warn!(
                    label,
                    reason = reason_n,
                    exit_code,
                    ?codes,
                    "page process ended beside a recycle; the page loads again"
                );
                load_again(window);
            }
            (Act::LoadAgain, _) => {
                warn!(
                    label,
                    reason = reason_n,
                    exit_code,
                    ?codes,
                    counted,
                    "page process ended on its own; the page loads again"
                );
                load_again(window);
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

/// Whether the page in `window` is the recycle's `about:blank`: the
/// recycle loads it again. Its own record first, as the address can lag.
fn blank<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    crate::recycle::is_blank(window.label())
        || window
            .url()
            .is_ok_and(|page| page.as_str() == "about:blank")
}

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
