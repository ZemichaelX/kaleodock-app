//! Recycles WebView2's page process while nobody can see the dock
//! (docs/architecture.md, Memory).
//!
//! Every page shares one renderer process, and its committed memory grows
//! inside WebView2 over hours (measured: 31 to 55 MB in 5.5 hours of use);
//! the Low memory target trims its working set, not that. So when the
//! session locks or the display goes off, stays so for
//! [`plan::HIDDEN_FOR`], nothing is open on the dock, and the process has
//! grown [`plan::RECYCLE_ABOVE`] past where it settled, every page goes to
//! `about:blank`. The old process then holds no page and exits; each page
//! loads again in a new one and asks the core for its state, as on any
//! load. Windows stay shown or hidden as they were.
//!
//! Nothing here polls: the screen's changes are window messages, the old
//! process's exit is a kernel wait, and the settled value is read once,
//! [`plan::SETTLE_AFTER`] after start or a recycle. Whatever fails, every
//! page that left is sent back, and the recycle is logged as skipped.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::recycle::{self as plan, Decision, Held, Screen};
use tauri::{AppHandle, Manager, Url};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};

/// Whether anyone can see the dock, as Windows last said.
static SCREEN: Mutex<Screen> = Mutex::new(Screen {
    locked: false,
    display_off: false,
});
/// Bumped whenever the screen hides or comes back, so a pending start can
/// tell it is stale.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// The page process's committed bytes once it settled. 0: not yet.
static SETTLED: AtomicU64 = AtomicU64::new(0);
/// A recycle is under way.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// While the pages are blank: tells the recycle the screen came back.
static BACK: Mutex<Option<mpsc::UnboundedSender<Ended>>> = Mutex::new(None);
/// The pages that went blank and where each was, until they load again.
/// Main thread.
static LEFT: Mutex<Vec<(String, Url)>> = Mutex::new(Vec::new());

/// How long a main-thread step may take before the recycle gives up on it.
const UI_WAIT: Duration = Duration::from_secs(2);
/// How long the new page process gets before its memory is read.
const AFTER_WAIT: Duration = Duration::from_secs(3);

/// Why the wait for the old process ended.
#[derive(Debug, Clone, Copy)]
enum Ended {
    Gone,
    ScreenBack,
}

/// Reads the settled value [`plan::SETTLE_AFTER`] from now.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(plan::SETTLE_AFTER).await;
        if let Some(bytes) = renderers(&app).await.and_then(|pids| committed(&pids)) {
            SETTLED.store(bytes, Ordering::SeqCst);
            info!("memory: page process settled at {} MB", plan::mb(bytes));
        } else {
            warn!("memory: page process memory unread; no recycle until the next");
        }
    });
}

/// Windows said the session locked or unlocked, or the display went off
/// or on (`None`: that one didn't change). Any thread.
pub fn screen_changed(app: &AppHandle, locked: Option<bool>, display_on: Option<bool>) {
    let (before, after) = {
        let mut screen = SCREEN.lock().unwrap_or_else(PoisonError::into_inner);
        let before = *screen;
        if let Some(locked) = locked {
            screen.locked = locked;
        }
        if let Some(on) = display_on {
            screen.display_off = !on;
        }
        (before, *screen)
    };
    if before.hidden() == after.hidden() {
        return;
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if after.hidden() {
        start_after(app, plan::HIDDEN_FOR, generation, false);
        return;
    }
    // Back: blank pages load their own again now, not after the wait.
    let back = BACK.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(back) = back {
        let _ = back.send(Ended::ScreenBack);
    }
}

/// The bench build's `recycle-now`: acts as if the session locked and
/// recycles `after` from now, whatever the memory. The bench build's
/// unlock is [`screen_changed`].
#[cfg(feature = "bench")]
pub fn force(app: &AppHandle, after: Duration) {
    SCREEN.lock().unwrap_or_else(PoisonError::into_inner).locked = true;
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    info!("memory: bench recycle asked");
    start_after(app, after, generation, true);
}

fn start_after(app: &AppHandle, wait: Duration, generation: u64, forced: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if RUNNING.swap(true, Ordering::SeqCst) {
            info!("memory: recycle skipped (one is under way)");
            return;
        }
        let result = recycle(&app, forced).await;
        RUNNING.store(false, Ordering::SeqCst);
        if let Err(reason) = result {
            info!("memory: recycle skipped ({reason})");
        }
    });
}

/// One recycle, start to end. `Err`: why it was skipped or given up.
async fn recycle(app: &AppHandle, forced: bool) -> Result<(), &'static str> {
    let on_ui = app.clone();
    let held = on_main(app, move || held_now(&on_ui), UI_WAIT)
        .await
        .ok_or("the UI thread did not answer")?;
    let old = renderers(app).await.ok_or("no WebView2 process list")?;
    let before = committed(&old).ok_or("page process memory unread")?;
    let settled = Some(SETTLED.load(Ordering::SeqCst)).filter(|bytes| *bytes != 0);
    let screen = *SCREEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Decision::Skip(reason) = plan::decide(screen, held, settled, before, forced) {
        return Err(reason);
    }

    let started = Instant::now();
    let (tell, mut told) = mpsc::unbounded_channel();
    // The kernel wait holds the old processes' handles from here, so a
    // process id used again later can't be mistaken for them.
    watch_exit(&old, tell.clone())?;
    *BACK.lock().unwrap_or_else(PoisonError::into_inner) = Some(tell);
    let on_ui = app.clone();
    let blanked = on_main(app, move || blank_all(&on_ui), UI_WAIT).await;
    let ended = match blanked {
        // The screen came back before the wait was set up: go back at once.
        Some(())
            if !SCREEN
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .hidden() =>
        {
            Some(Ended::ScreenBack)
        }
        Some(()) => tokio::time::timeout(plan::GONE_WITHIN, told.recv())
            .await
            .ok()
            .flatten(),
        None => None,
    };
    BACK.lock().unwrap_or_else(PoisonError::into_inner).take();
    // Every page that left goes back, whatever happened. If the UI thread
    // didn't answer, the blanking runs later, and this after it, in turn.
    let on_ui = app.clone();
    if app.run_on_main_thread(move || load_again(&on_ui)).is_err() {
        warn!("memory: the pages could not be sent back");
    }

    match ended {
        Some(Ended::Gone) => {}
        Some(Ended::ScreenBack) => return Err("the screen came back; pages loaded again"),
        None => return Err("the old page process stayed; pages loaded again"),
    }
    let ms = started.elapsed().as_millis();
    SETTLED.store(0, Ordering::SeqCst);
    start(app);
    tokio::time::sleep(AFTER_WAIT).await;
    let new = renderers(app).await.unwrap_or_default();
    let after = committed(&new).map_or_else(|| "unread".to_owned(), plan::mb);
    info!(
        ?old,
        ?new,
        "memory: recycled page process before={} MB after={after} MB ms={ms}",
        plan::mb(before)
    );
    Ok(())
}

/// Runs `work` on the main thread and waits up to `wait` for its answer.
async fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
    wait: Duration,
) -> Option<T> {
    let (tell, told) = oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tell.send(work());
    })
    .ok()?;
    tokio::time::timeout(wait, told).await.ok()?.ok()
}

/// What the dock has open now. Main thread.
fn held_now(app: &AppHandle) -> Held {
    Held {
        menu: crate::menu::showing(),
        panel: crate::panel::current().is_some(),
        previews: crate::preview::showing(),
        drag: crate::dock::dragging_now(),
        keyboard: app
            .get_webview_window(crate::DOCK_LABEL)
            .and_then(|dock| dock.is_focused().ok())
            .unwrap_or(false),
    }
}

/// Sends every web view to `about:blank`, keeping in [`LEFT`] the pages
/// that left and where each was. Main thread.
fn blank_all(app: &AppHandle) {
    let Ok(blank) = Url::parse("about:blank") else {
        return;
    };
    let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
    for (label, window) in app.webview_windows() {
        let Ok(page) = window.url() else {
            warn!(label, "memory: a page's address is unknown; it stays");
            continue;
        };
        match window.navigate(blank.clone()) {
            Ok(()) => left.push((label, page)),
            Err(err) => warn!(%err, label, "memory: a page did not leave"),
        }
    }
}

/// Every page that left ([`LEFT`]) loads again where it was. Main thread.
fn load_again(app: &AppHandle) {
    let pages = std::mem::take(&mut *LEFT.lock().unwrap_or_else(PoisonError::into_inner));
    for (label, page) in pages {
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        if let Err(err) = window
            .navigate(page.clone())
            .or_else(|_| window.navigate(page))
        {
            warn!(%err, label, "memory: a page did not load again");
        }
    }
}

/// The page (renderer) processes of the dock's WebView2 environment.
async fn renderers(app: &AppHandle) -> Option<Vec<u32>> {
    let dock = app.get_webview_window(crate::DOCK_LABEL)?;
    let (tell, told) = oneshot::channel();
    dock.with_webview(move |webview| {
        let _ = tell.send(list_renderers(&webview.controller()));
    })
    .ok()?;
    tokio::time::timeout(UI_WAIT, told).await.ok()?.ok()?
}

fn list_renderers(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> Option<Vec<u32>> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2_2,
        ICoreWebView2Environment8,
    };
    use windows::core::Interface;

    // SAFETY: a COM call on the live controller, on the UI thread where
    // `with_webview` runs its closure.
    let core = unsafe { controller.CoreWebView2() }.ok()?;
    // SAFETY: as above, on the web view we just obtained.
    let environment = unsafe { core.cast::<ICoreWebView2_2>().ok()?.Environment() }.ok()?;
    let environment = environment.cast::<ICoreWebView2Environment8>().ok()?;
    // SAFETY: as above, on the environment we just obtained.
    let infos = unsafe { environment.GetProcessInfos() }.ok()?;
    let mut count = 0;
    // SAFETY: on the collection WebView2 just returned; the out pointer is
    // a local.
    unsafe { infos.Count(&raw mut count) }.ok()?;
    let mut pids = Vec::new();
    for index in 0..count {
        let (mut pid, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
        // SAFETY: as above, on an item of that collection.
        let process = unsafe { infos.GetValueAtIndex(index) }.ok()?;
        // SAFETY: as above; the out pointer is a local.
        unsafe { process.ProcessId(&raw mut pid) }.ok()?;
        // SAFETY: as above; the out pointer is a local.
        unsafe { process.Kind(&raw mut kind) }.ok()?;
        if kind == COREWEBVIEW2_PROCESS_KIND_RENDERER {
            pids.push(u32::try_from(pid).ok()?);
        }
    }
    Some(pids)
}

/// The committed (private) bytes of `pids`, summed. `None` if there are
/// none or one can't be read.
fn committed(pids: &[u32]) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    if pids.is_empty() {
        return None;
    }
    let mut total = 0u64;
    for &pid in pids {
        // SAFETY: opens a process by id for reading only; closed below.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).unwrap_or(0);
        // SAFETY: `counters` is a PROCESS_MEMORY_COUNTERS_EX of `size`
        // bytes, which starts with a PROCESS_MEMORY_COUNTERS, as the call
        // allows.
        let read = unsafe {
            GetProcessMemoryInfo(
                process,
                std::ptr::from_mut(&mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                size,
            )
        };
        // SAFETY: the handle is ours (opened above) and closed once.
        let _ = unsafe { CloseHandle(process) };
        read.ok()?;
        total += u64::try_from(counters.PrivateUsage).ok()?;
    }
    Some(total)
}

/// Tells `tell` once every process in `pids` has exited, or never if one
/// is still there after [`plan::GONE_WITHIN`] and a little. A kernel wait
/// on a thread of its own, which ends with it.
fn watch_exit(pids: &[u32], tell: mpsc::UnboundedSender<Ended>) -> Result<(), &'static str> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForMultipleObjects,
    };

    let mut handles = Vec::new();
    for &pid in pids {
        // SAFETY: opens a process by id to wait on only; closed below.
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }) else {
            close_all(&handles);
            return Err("the page process can't be watched");
        };
        handles.push(handle.0 as isize);
    }
    let wait =
        u32::try_from((plan::GONE_WITHIN + Duration::from_secs(1)).as_millis()).unwrap_or(u32::MAX);
    let spawned = std::thread::Builder::new()
        .name("recycle-wait".into())
        .spawn(move || {
            let waited: Vec<HANDLE> = handles
                .iter()
                .map(|handle| HANDLE(*handle as *mut _))
                .collect();
            // SAFETY: every handle is open (opened above) until the loop
            // below closes it.
            let result = unsafe { WaitForMultipleObjects(&waited, true, wait) };
            if result == WAIT_OBJECT_0 {
                let _ = tell.send(Ended::Gone);
            }
            for handle in waited {
                // SAFETY: each handle is ours and closed once.
                let _ = unsafe { CloseHandle(handle) };
            }
        });
    spawned.map(drop).map_err(|_| "no thread to wait on")
}

fn close_all(handles: &[isize]) {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    for handle in handles {
        // SAFETY: each handle is ours and closed once.
        let _ = unsafe { CloseHandle(HANDLE(*handle as *mut _)) };
    }
}
