//! Starts WebView2's browser process as the app starts, on a thread of its
//! own, so the dock's first web view finds it running instead of starting
//! it on the UI thread.
//!
//! The first web view waited, on the UI thread, for `msedgewebview2.exe` to
//! start: 709 to 2,512 ms on CI runners, a UI stall each time (the dock's
//! own `surfaces::build`). Here the same environment is made early: same
//! data folder and the same options wry gives it, so wry's own environment
//! joins the browser process this one started instead of being refused
//! (WebView2 refuses a second set of options for one folder). It is held
//! only until the first web view is built, then let go on its own thread:
//! held longer it would keep the browser process alive through a page
//! process recycle.

use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tracing::{info, warn};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT, CreateCoreWebView2EnvironmentWithOptions,
    ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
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

/// Told when the first web view has been built.
static FIRST_BUILT: OnceLock<Mutex<Option<mpsc::Sender<()>>>> = OnceLock::new();

/// Starts the browser process on a thread of its own. Returns at once.
pub fn start() {
    let (built, wait) = mpsc::channel();
    if FIRST_BUILT.set(Mutex::new(Some(built))).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("webview-preload".into())
        .spawn(move || run(&wait));
    if let Err(err) = spawned {
        warn!(%err, "webview preload: no thread; the first web view starts the browser");
    }
}

/// The first web view has been built: the early environment can go.
pub fn first_built() {
    let Some(sender) = FIRST_BUILT.get() else {
        return;
    };
    let sender = sender
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(sender) = sender {
        let _ = sender.send(());
    }
}

fn run(first_built: &mpsc::Receiver<()>) {
    // SAFETY: plain call on a fresh thread; balanced below on success.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if com.is_err() {
        warn!(
            code = com.0,
            "webview preload: COM didn't start on its thread"
        );
        return;
    }
    let begun = Instant::now();
    match environment() {
        Ok(environment) => {
            let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
            kaleo_core::win::startup::mark("webview_preloaded");
            info!(ms, "webview preload: the browser process is up");
            let held = Instant::now();
            let built = first_built.recv_timeout(HOLD_AT_MOST).is_ok();
            info!(
                held_ms = u64::try_from(held.elapsed().as_millis()).unwrap_or(u64::MAX),
                built, "webview preload: let go"
            );
            drop(environment);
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

/// The environment wry makes (`wry::webview2::InnerWebView::create_environment`,
/// wry 0.58), with the same folder and options, so the two are one browser.
fn environment() -> webview2_com::Result<ICoreWebView2Environment> {
    let data = HSTRING::from(crate::dock::webview_data_dir().as_path());
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: a setter on a fresh options object of ours, as are the next three.
    unsafe { options.set_additional_browser_arguments(crate::dock::browser_args()) };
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
