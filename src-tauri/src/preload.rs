//! Makes WebView2's environment as the app starts, on a thread of its own,
//! so the dock's first web view doesn't load WebView2 on the UI thread.
//!
//! The first web view stalled the UI thread for 709 to 2,512 ms on CI
//! runners (the dock's own `surfaces::build`). The stack of one, 1,812 ms
//! in, was loading WebView2's client DLL (`EmbeddedBrowserWebView`, inside
//! `CreateCoreWebView2EnvironmentWithOptions`). Here the same environment
//! is made early, with the same data folder and the options wry gives it,
//! so that loading is done by the time the dock asks. Making it does not
//! start the browser process: that starts with the first web view (the
//! log says whether the environment had one). It is held only until the
//! first web view is built, then let go on its own thread.
//!
//! WebView2 refuses a second set of options for one folder while a browser
//! process runs for it. Should the dock's first web view be refused all the
//! same (a wry update, or the WebView2 runtime updating itself between the
//! two calls), the dock's second try first lets the early environment go
//! and waits for any browser process of its to end ([`let_go_and_wait`]).
//! The dock's first web view waits for the preload to be done, up to five
//! seconds ([`after_ready`]), with the event loop running meanwhile: built
//! while the preload was still inside WebView2, it waited on WebView2's
//! lock on the UI thread instead (1,282 ms in the DND quit job).
//! A Checks test fails when wry in Cargo.lock moves from the version this
//! copies, and the bench's `preload-differs` makes the options differ on
//! purpose, to prove the dock still draws.

use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::core::Interface;

use tracing::{info, warn};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_BROWSER,
    COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT, CreateCoreWebView2EnvironmentWithOptions,
    ICoreWebView2Environment, ICoreWebView2Environment8, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::Win32::Foundation::{E_POINTER, E_UNEXPECTED};
use windows::Win32::Globalization::{
    GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES, MAX_LOCALE_NAME,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HSTRING, PCWSTR};

/// The longest the early environment is held if no web view is ever built
/// (the trial is over, or the dock didn't start).
const HOLD_AT_MOST: Duration = Duration::from_secs(30);

/// How long a let-go waits for the early browser process to end.
const GONE_WITHIN: Duration = Duration::from_secs(5);

/// The longest the dock's web view waits for the early environment. Made
/// beside it, the UI thread waits on WebView2's lock while the preload is
/// inside `CreateCoreWebView2EnvironmentWithOptions` (1,282 ms on a runner);
/// past this the dock is built all the same.
const READY_WITHIN: Duration = Duration::from_secs(5);

/// Whether the preload is still making its environment.
static MAKING: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

fn set_making(making: bool) {
    *MAKING.0.lock().unwrap_or_else(PoisonError::into_inner) = making;
    MAKING.1.notify_all();
}

/// Waits up to `limit` for the preload to be done. Whether it was in time.
fn wait_done(limit: Duration) -> bool {
    let making = MAKING.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (making, _) = MAKING
        .1
        .wait_timeout_while(making, limit, |making| *making)
        .unwrap_or_else(PoisonError::into_inner);
    !*making
}

/// Runs `build` once the early environment is made, or couldn't be, and at
/// most [`READY_WITHIN`] from now: at once when it is done already (or never
/// began), else on the UI thread from a thread that waits, so the event loop
/// runs meanwhile.
pub fn after_ready<F: FnOnce() + Send + 'static>(app: &tauri::AppHandle, build: F) {
    if wait_done(Duration::ZERO) {
        build();
        return;
    }
    let build = Arc::new(Mutex::new(Some(build)));
    let later = Arc::clone(&build);
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("dock-after-preload".into())
        .spawn(move || {
            let begun = Instant::now();
            let in_time = wait_done(READY_WITHIN);
            let waited_ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            if in_time {
                info!(waited_ms, "webview preload: done; the dock is built");
            } else {
                warn!(
                    waited_ms,
                    "webview preload: not done in time; the dock is built all the same"
                );
            }
            let build = later.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(build) = build
                && let Err(err) = app.run_on_main_thread(build)
            {
                warn!(%err, "webview preload: the dock could not be built (the app is ending)");
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "webview preload: no thread to wait on; the dock is built now");
        let build = build.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(build) = build {
            build();
        }
    }
}

/// Why the early environment is let go.
enum Release {
    /// The first web view was built: it has joined the browser.
    Built,
    /// The first web view was refused: the browser must end before the
    /// next try, which is told whether it did.
    AndWait(mpsc::Sender<bool>),
}

/// Tells the preload thread to let its environment go.
static RELEASE: OnceLock<Mutex<Option<mpsc::Sender<Release>>>> = OnceLock::new();

/// Makes the environment on a thread of its own. Returns at once.
pub fn start() {
    let (release, wait) = mpsc::channel();
    if RELEASE.set(Mutex::new(Some(release))).is_err() {
        return;
    }
    set_making(true);
    let spawned = std::thread::Builder::new()
        .name("webview-preload".into())
        .spawn(move || run(&wait));
    if let Err(err) = spawned {
        set_making(false);
        warn!(%err, "webview preload: no thread; the first web view starts the browser");
    }
}

/// The first web view has been built: the early environment can go.
pub fn first_built() {
    if let Some(release) = take_release() {
        let _ = release.send(Release::Built);
    }
}

/// The first web view was refused: lets the early environment go and waits,
/// up to [`GONE_WITHIN`], for its browser process to end, so the next try
/// starts its own. `None` if no early environment was held (there was none,
/// or it was let go already); else whether the browser ended in time.
pub fn let_go_and_wait() -> Option<bool> {
    let release = take_release()?;
    let (told, answer) = mpsc::channel();
    release.send(Release::AndWait(told)).ok()?;
    let gone = answer
        .recv_timeout(GONE_WITHIN + Duration::from_secs(1))
        .ok()?;
    warn!(
        gone,
        "webview preload: the first web view was refused, so the early browser was let go \
         before the next try (its options may differ from wry's)"
    );
    Some(gone)
}

fn take_release() -> Option<mpsc::Sender<Release>> {
    RELEASE
        .get()?
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

fn run(release: &mpsc::Receiver<Release>) {
    // SAFETY: plain call on a fresh thread; balanced below on success.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if com.is_err() {
        set_making(false);
        warn!(
            code = com.0,
            "webview preload: COM didn't start on its thread"
        );
        return;
    }
    let begun = Instant::now();
    let made = environment();
    #[cfg(feature = "bench")]
    std::thread::sleep(crate::bench::start_slow());
    // Done, made or not: the dock's web view may be built now.
    set_making(false);
    match made {
        Ok(environment) => {
            let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            kaleo_core::win::startup::mark("webview_preloaded");
            let browser = browser_pid(&environment).is_some();
            info!(ms, browser, "webview preload: the environment is made");
            let held = Instant::now();
            let why = release.recv_timeout(HOLD_AT_MOST).ok();
            info!(
                held_ms = u64::try_from(held.elapsed().as_millis()).unwrap_or(u64::MAX),
                built = matches!(why, Some(Release::Built)),
                "webview preload: let go"
            );
            match why {
                Some(Release::AndWait(told)) => {
                    let _ = told.send(drop_and_wait(environment));
                }
                Some(Release::Built) | None => drop(environment),
            }
        }
        Err(err) => {
            // wry makes its own and reports its own error, if any.
            warn!(%err, "webview preload: no early environment");
        }
    }
    // SAFETY: balances the CoInitializeEx above, on the same thread, after
    // every COM object made here has been released.
    unsafe { CoUninitialize() };
}

/// Lets `environment` go and waits, up to [`GONE_WITHIN`], for its browser
/// process to end. Whether it did; `true` if there was none to wait for.
fn drop_and_wait(environment: ICoreWebView2Environment) -> bool {
    let begun = Instant::now();
    let browser = browser_pid(&environment);
    // SYNCHRONIZE only, to wait on it.
    let handle = browser.and_then(|pid| {
        // SAFETY: plain call; the handle is closed below.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok()
    });
    drop(environment);
    let Some(handle) = handle else {
        return true;
    };
    let wait_ms = u32::try_from(GONE_WITHIN.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: `handle` is open until the CloseHandle below.
    let gone = unsafe { WaitForSingleObject(handle, wait_ms) } == WAIT_OBJECT_0;
    // SAFETY: opened above, closed once.
    let _ = unsafe { CloseHandle(handle) };
    info!(
        gone,
        ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX),
        "webview preload: the early browser process ended"
    );
    gone
}

/// The process id of `environment`'s browser process.
fn browser_pid(environment: &ICoreWebView2Environment) -> Option<u32> {
    let environment = environment.cast::<ICoreWebView2Environment8>().ok()?;
    // SAFETY: a live environment of ours.
    let infos = unsafe { environment.GetProcessInfos() }.ok()?;
    let mut count = 0;
    // SAFETY: `count` outlives the call.
    unsafe { infos.Count(&raw mut count) }.ok()?;
    (0..count).find_map(|index| {
        // SAFETY: `index` is below the count just read.
        let info = unsafe { infos.GetValueAtIndex(index) }.ok()?;
        let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
        // SAFETY: `kind` outlives the call.
        unsafe { info.Kind(&raw mut kind) }.ok()?;
        if kind != COREWEBVIEW2_PROCESS_KIND_BROWSER {
            return None;
        }
        let mut pid = 0;
        // SAFETY: `pid` outlives the call.
        unsafe { info.ProcessId(&raw mut pid) }.ok()?;
        u32::try_from(pid).ok()
    })
}

/// The environment wry makes (`wry::webview2::InnerWebView::create_environment`,
/// wry 0.58), with the same folder and options, so the two are one browser.
fn environment() -> webview2_com::Result<ICoreWebView2Environment> {
    let data = HSTRING::from(crate::dock::webview_data_dir().as_path());
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: a setter on a fresh options object of ours, as are the next three.
    unsafe { options.set_additional_browser_arguments(arguments()) };
    // SAFETY: as above.
    unsafe { options.set_are_browser_extensions_enabled(false) };
    // SAFETY: as above.
    unsafe { options.set_language(user_language()) };
    // SAFETY: as above.
    unsafe { options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT) };
    let options = ICoreWebView2EnvironmentOptions::from(options);
    let (sender, made) = mpsc::channel();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |code, environment| {
            let result = code
                .and_then(|()| environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            sender
                .send(result)
                .map_err(|_| windows::core::Error::from(E_UNEXPECTED))
        },
    ));
    // SAFETY: every pointer is to a live object of ours for the call; the
    // handler is kept alive by WebView2 until it has been called.
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, &options, &handler) }
        .map_err(webview2_com::Error::WindowsError)?;
    webview2_com::wait_with_pump(made)?.map_err(webview2_com::Error::WindowsError)
}

/// The browser arguments the web views get; with the bench's
/// `preload-differs`, one more, so WebView2 refuses the dock's own
/// environment and the second try has to recover.
fn arguments() -> String {
    let arguments = crate::dock::browser_args();
    #[cfg(feature = "bench")]
    if crate::bench::preload_differs() {
        return format!("{arguments} --kaleo-preload-differs");
    }
    arguments
}

/// The user's language as wry gives it, to the letter: the whole buffer,
/// trailing zeros included, so the options are the same.
fn user_language() -> String {
    let mut language = [0_u16; MAX_LOCALE_NAME as usize];
    // SAFETY: plain call, no arguments.
    let lcid = unsafe { GetUserDefaultUILanguage() };
    // SAFETY: the buffer is ours and outlives the call.
    unsafe {
        LCIDToLocaleName(
            u32::from(lcid),
            Some(&mut language),
            LOCALE_ALLOW_NEUTRAL_NAMES,
        )
    };
    String::from_utf16_lossy(&language)
}
