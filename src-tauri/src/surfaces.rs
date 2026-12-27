//! Every window the app makes comes from here (docs/windows.md). A web view
//! window starts from [`builder`]: no decorations, transparent, not
//! resizable, no minimise, maximise or close, always on top, hidden and
//! unfocused. [`build`] then makes its native window
//! frameless before it is ever shown (`kaleo_core::win::frameless`): no
//! caption, no sizing frame, no system menu, all client area, a hit test
//! that never names a frame, and a tool window that a click never
//! activates. Our plain Win32 windows (the shadows, the apps' message
//! window) call `frameless::adopt` the same way, right after they are
//! created.
//!
//! The window library gives an undecorated window a caption, a system menu
//! and an edge and only hides them; Windows then drew that frame on our
//! windows on a hit test, an activation change, a theme change or a region
//! change. A window made any other way would come back with those styles,
//! so nothing else in the app calls `WebviewWindowBuilder` directly.
//!
//! Each page's scale is the monitor's, and Windows' text size on top of it
//! only for the windows a user reads and types in (`crate::page_scale`).
//!
//! No window asks the window library to skip the taskbar: a tool window
//! never has a taskbar button, and the library's way (`ITaskbarList`,
//! again each time Explorer starts) calls into Explorer on the UI thread,
//! which an Explorer that is starting or stuck can hold up.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use kaleo_core::dock_first::{self, Gate, Hold};
use kaleo_core::win::frameless;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing::{info, warn};

/// Web views being made right now. Making one runs other main-thread tasks
/// while it waits, and a web view made inside another's making hangs the
/// UI thread (Explorer restarting while the popups were being made: the
/// dock's place moved the Island, which made its window there).
static BUILDING: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The label [`builder`] was last given, for [`build`] to name.
    static NEXT_LABEL: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// The theme [`builder`] last gave a window, for [`build`] to see
    /// whether the tone changed while the window was made.
    static NEXT_THEME: std::cell::Cell<Option<tauri::Theme>> = const { std::cell::Cell::new(None) };
}

/// The web views being made now, and since when: what a quit that doesn't
/// end waits on (`crate::quit`).
static BUILDING_NOW: std::sync::Mutex<Vec<(String, std::time::Instant)>> =
    std::sync::Mutex::new(Vec::new());

/// The web views being made now, each with how long it has taken so far.
pub fn building() -> Vec<String> {
    BUILDING_NOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|(label, since)| format!("{label} for {} ms", since.elapsed().as_millis()))
        .collect()
}

/// How long a task that landed inside a web view's making waits to try again.
const RETRY: Duration = Duration::from_millis(50);

/// Runs `task` on the main thread as a task of its own, never inside the
/// making of another web view: queued from another thread (on the main
/// thread `run_on_main_thread` runs at once), and queued again if it lands
/// while a web view is being made. For anything that may make a window.
pub fn on_main_when_free<R: Runtime>(app: &AppHandle<R>, task: impl FnOnce() + Send + 'static) {
    queue(app.clone(), Box::new(task), Duration::ZERO);
}

/// What runs once a window that waited has been made: the next one's turn.
type Next = Box<dyn FnOnce() + Send>;

/// A window waiting for the dock, already holding what it runs on; given
/// what comes after it.
type Kept = Box<dyn FnOnce(Next) + Send>;

/// The windows waiting for the dock's first show (`kaleo_core::dock_first`).
static DOCK_FIRST: std::sync::Mutex<Gate<Kept>> = std::sync::Mutex::new(Gate::new());

/// As [`on_main_when_free`], but for a window a start makes on its own (the
/// Island, the widgets on the desktop, a toast): before the dock is first on
/// screen it waits for that, and then comes after it (KD-513). A window the
/// user asks for (Settings, the license) doesn't wait: with no dock it can
/// be all there is.
pub fn after_dock_shown<R: Runtime>(app: &AppHandle<R>, task: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    let send: Kept = Box::new(move |next: Next| {
        let task: Box<dyn FnOnce() + Send> = Box::new(move || {
            task();
            next();
        });
        queue(app, task, Duration::ZERO);
    });
    let held = DOCK_FIRST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .hold(send);
    match held {
        Hold::Go(send) => send(Box::new(|| {})),
        Hold::Kept { first: true } => start_way_out(),
        Hold::Kept { first: false } => {}
    }
}

/// The dock is on screen for the first time. What waited for it comes once
/// Explorer has hidden the taskbar ([`taskbar_hidden`]): made now, its web
/// views would hold the dock's thread while the taskbar goes, and the band,
/// the move of a full-size window and the dock's first read behind it would
/// all come later. Where Explorer doesn't answer, they come
/// [`dock_first::AFTER_SHOW`] after the show all the same.
pub fn dock_shown() {
    if unsaid() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("dock-first-explorer".into())
        .spawn(|| {
            std::thread::sleep(dock_first::AFTER_SHOW);
            release(
                Said::Late,
                "surfaces: Explorer hasn't hidden the taskbar yet; the windows that waited for the dock come anyway",
            );
        });
    if let Err(err) = spawned {
        warn!(%err, "surfaces: no thread for the windows that wait for Explorer");
        release(
            Said::OnTime,
            "surfaces: the dock is on screen; the windows that waited for it follow",
        );
    }
}

/// Explorer has hidden the taskbar at the start, and the dock's look behind
/// it is under way: what waited for the dock comes now.
pub fn taskbar_hidden() {
    if unsaid() {
        return;
    }
    release(
        Said::OnTime,
        "surfaces: the taskbar is hidden; the windows that waited for the dock follow",
    );
}

/// With the measurement build's `dock-shown-unsaid`, only the way out lets
/// them come.
fn unsaid() -> bool {
    #[cfg(feature = "bench")]
    if crate::bench::dock_shown_unsaid() {
        info!("surfaces: the dock is on screen, not said to the windows that wait (bench)");
        return true;
    }
    false
}

/// Whether what waited comes as planned or by a way out.
#[derive(Clone, Copy)]
enum Said {
    OnTime,
    Late,
}

/// Lets what waited go, one after another: each is queued once the one
/// before it has run, so the dock's own messages come between them.
fn release(said: Said, line: &'static str) {
    let kept = open_dock_first();
    if kept.is_empty() {
        return;
    }
    match said {
        Said::OnTime => info!(windows = kept.len(), "{line}"),
        Said::Late => warn!(windows = kept.len(), "{line}"),
    }
    one_after_another(kept);
}

fn one_after_another(mut kept: Vec<Kept>) {
    if kept.is_empty() {
        return;
    }
    let first = kept.remove(0);
    first(Box::new(move || one_after_another(kept)));
}

fn open_dock_first() -> Vec<Kept> {
    DOCK_FIRST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .open()
}

/// A dock that never shows doesn't keep the rest back: [`dock_first::WAY_OUT`]
/// after the first window began to wait, they come anyway.
fn start_way_out() {
    let spawned = std::thread::Builder::new()
        .name("dock-first-way-out".into())
        .spawn(|| {
            std::thread::sleep(dock_first::WAY_OUT);
            release(
                Said::Late,
                "surfaces: the dock isn't on screen yet; the windows that waited for it come anyway",
            );
        });
    if let Err(err) = spawned {
        // No way out: the windows come with the dock's first show alone.
        warn!(%err, "surfaces: no thread for the way out");
    }
}

fn queue<R: Runtime>(app: AppHandle<R>, task: Box<dyn FnOnce() + Send>, after: Duration) {
    let spawned = std::thread::Builder::new()
        .name("surface-later".into())
        .spawn(move || {
            std::thread::sleep(after);
            let again = app.clone();
            let _ = app.run_on_main_thread(move || {
                if BUILDING.load(Ordering::SeqCst) > 0 {
                    queue(again, task, RETRY);
                } else {
                    task();
                }
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "a window could not be queued");
    }
}
use windows::Win32::Foundation::HWND;

/// A web view window of ours, `page` loaded, titled `title` (what Narrator
/// reads), with every setting every window shares. Size, place and
/// callbacks are the caller's.
pub fn builder<'a, R: Runtime, M: Manager<R>>(
    manager: &'a M,
    label: impl Into<String>,
    page: &str,
    title: &str,
) -> WebviewWindowBuilder<'a, R, M> {
    let label = label.into();
    let args = crate::dock::browser_args();
    let data = crate::dock::webview_data_dir();
    // Every web view shares one browser process, which takes one set of
    // options and one data folder; a second set while the first process
    // lives is refused. So what each window asks for is said, to tell a
    // refusal for that from one for the folder or for rights.
    info!(
        label = %label,
        args,
        data = %data.display(),
        language = "not set",
        exe = %std::env::current_exe().map_or_else(|_| "unknown".into(), |exe| exe.display().to_string()),
        "surfaces: a web view is asked for"
    );
    NEXT_LABEL.with(|next| next.borrow_mut().clone_from(&label));
    let theme = crate::tone::window_theme();
    NEXT_THEME.set(Some(theme));
    WebviewWindowBuilder::new(manager, label, WebviewUrl::App(page.into()))
        .title(title)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .closable(false)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .theme(Some(theme))
        .data_directory(data)
        .additional_browser_args(&args)
        // No redirection surface (KD-007): a web view window has nothing of
        // its own for Windows to paint a caption into, so no pale bar can
        // show at its top. WebView2 draws through DirectComposition, which
        // doesn't need one.
        .no_redirection_bitmap(true)
}

/// Builds the window and makes it frameless. Returns it with its handle.
///
/// # Errors
/// The web view or its window could not be made.
pub fn build<R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'_, R, M>,
) -> tauri::Result<(WebviewWindow<R>, HWND)> {
    BUILDING.fetch_add(1, Ordering::SeqCst);
    let started = std::time::Instant::now();
    let label = NEXT_LABEL.with(|next| std::mem::take(&mut *next.borrow_mut()));
    let theme = NEXT_THEME.take();
    let mut now = BUILDING_NOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    now.push((label.clone(), started));
    drop(now);
    // WebView2 waits in here, pumping messages, until the web view is made,
    // with no limit: the event loop runs nothing else of its own meanwhile.
    let built = builder.build();
    let ms = started.elapsed().as_millis();
    let mut now = BUILDING_NOW
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(at) = now.iter().position(|(one, _)| *one == label) {
        now.remove(at);
    }
    drop(now);
    BUILDING.fetch_sub(1, Ordering::SeqCst);
    if built.is_ok() {
        // The early browser process has been joined: it is let go. A
        // refused first web view lets it go before trying again instead
        // (`dock::build_window`).
        crate::preload::first_built();
    }
    let window = match built {
        Ok(window) => window,
        Err(err) => {
            // The window asked for in the line before this one. The error
            // carries Windows' own code (an HRESULT) where it has one.
            warn!(%err, ms, "surfaces: the web view was not made");
            return Err(err);
        }
    };
    // On the UI thread, so a slow one is a stall: logged to tell a slow
    // web view start (runner CPU, other web views starting) from a nested one.
    info!(label = window.label(), ms, "surfaces: web view built");
    // The making ran other tasks: a tone handed out meanwhile passed this
    // window by (KD-357).
    crate::tone::built(&window, theme);
    crate::page_crash::watch(&window);
    crate::page_scale::follow(&window);
    let hwnd = window.hwnd()?;
    if let Err(err) = frameless::adopt(hwnd) {
        warn!(%err, label = window.label(), "a window kept the frame Windows gave it");
        // Not a tool window, so it could get a taskbar button: the library
        // takes it off instead.
        if let Err(err) = window.set_skip_taskbar(true) {
            warn!(%err, label = window.label(), "a window may show on the taskbar");
        }
    }
    crate::page_focus::watch(&window, hwnd);
    Ok((window, hwnd))
}
