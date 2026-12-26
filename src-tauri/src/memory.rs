//! WebView2 memory target: Low once none of Kaleo's windows has been used
//! for [`IDLE_AFTER`], Normal while one is.
//!
//! Measured on CI (docs/architecture.md): Low trims the dock's private
//! working set from about 57 MB to about 17 MB. Committed memory stays the
//! same, so this is trimming, not freeing: pages come back on first use. We
//! switch to Normal the moment the pointer arrives so hover stays smooth.
//!
//! Whether that is fast enough is measured, not assumed: the UI reports how
//! long each hover took to reach its first frame, and the log says whether
//! the dock was at Low when the pointer arrived (see docs/architecture.md).
//!
//! Only the dock's web view wakes when the pointer arrives. The others
//! (previews, menus, the tooltip) share its renderer, so waking them then
//! would put their pages' return on the dock's first frame; they wake once
//! that frame is on screen, well before the 400 ms rest that can open one.
//!
//! Going Low trims once: whatever is used afterwards brings its pages back,
//! and only going Low again gives them back. Until KD-406 only the pointer
//! leaving the dock did that, so what a Scene's key or a click in the Island
//! brought back stayed. Now every use counts ([`used`]): a window of
//! Kaleo's shown or hidden (`popup::on_change`), a key, press, wheel or
//! pointer move in a page (`src/used.ts`), a Scene switched. A use also puts
//! web views at Low back at Normal, so the next Low is a change for WebView2
//! and not the level it already has.
//!
//! What stands in memory a moment after Low, and what has come back by the
//! next use, goes to the log ([`crate::at_low`]).
//!
//! Nothing polls. One wait runs from the last use. If something is still in
//! use when it ends ([`Held`]), its end is a use of its own and starts the
//! next wait; only a mouse button held down, which has no such end, is
//! looked at again after another wait.

#[cfg(windows)]
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

/// How long the web views stay at Normal after the last use.
pub const IDLE_AFTER: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct MemoryState {
    /// Bumped on every change, so a pending "go Low" timer can tell it is
    /// stale.
    generation: AtomicU64,
    /// The dock's web view is at Low right now.
    low: AtomicBool,
    /// The other web views are at Low right now.
    others_low: AtomicBool,
    /// The pointer's latest arrival found the web views at Low.
    entered_from_low: AtomicBool,
    /// The dock is on screen and has been told idle once. Before that, a
    /// use starts no wait: a slow start isn't trimmed halfway.
    started: AtomicBool,
    /// The pointer is on the dock, as its page said.
    on_dock: AtomicBool,
}

/// What is still in use when the wait ends, and so keeps memory at Normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))] // Only Windows has them to see.
enum Held {
    /// The pointer on the dock, or a menu, panel, search or previews open:
    /// leaving or closing it is a use, which starts the next wait.
    UntilItEnds,
    /// A drag, or a mouse button held down: nothing says when it ends, so
    /// it is looked at again after another wait.
    LookAgain,
}

/// What the wait's end finds. The pointer and an open popup count first:
/// they end by themselves, also when a button is down.
#[cfg_attr(not(windows), allow(dead_code))]
fn held_by(on_dock: bool, popup: bool, pressed: bool) -> Option<Held> {
    if on_dock || popup {
        Some(Held::UntilItEnds)
    } else if pressed {
        Some(Held::LookAgain)
    } else {
        None
    }
}

#[cfg(windows)]
static APP: OnceLock<AppHandle> = OnceLock::new();

/// From here on, a window of Kaleo's shown or hidden counts as a use.
#[cfg(windows)]
pub fn watch_windows(app: &AppHandle) {
    let _ = APP.set(app.clone());
    kaleo_core::win::popup::on_change(|| {
        if let Some(app) = APP.get() {
            used(app);
        }
    });
}

/// Whether the pointer's latest arrival found the dock at Low memory.
pub fn entered_from_low<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.state::<MemoryState>()
        .entered_from_low
        .load(Ordering::SeqCst)
}

/// The dock is in use (`true`) or idle (`false`).
pub fn set_active<R: Runtime>(app: &AppHandle<R>, active: bool) {
    let state = app.state::<MemoryState>();
    tracing::debug!(active, "dock pointer");
    state.on_dock.store(active, Ordering::SeqCst);
    if active {
        state.generation.fetch_add(1, Ordering::SeqCst);
        let was_low = state.low.swap(false, Ordering::SeqCst);
        state.entered_from_low.store(was_low, Ordering::SeqCst);
        if was_low {
            #[cfg(windows)]
            crate::at_low::over();
            if let Some(dock) = app.get_webview_window(crate::DOCK_LABEL) {
                set_target(&dock, false);
            }
        }
        return;
    }
    state.started.store(true, Ordering::SeqCst);
    wait(app, false);
}

/// Something of Kaleo's was used: web views at Low come back to Normal, and
/// [`IDLE_AFTER`] after the last use they all go Low again. Any thread, and
/// safe from inside a window's own call: nothing happens before it returns.
pub fn used<R: Runtime>(app: &AppHandle<R>) {
    // No state yet: a window shown while the app is still being set up.
    if app
        .try_state::<MemoryState>()
        .is_some_and(|state| state.started.load(Ordering::SeqCst))
    {
        wait(app, true);
    }
}

/// Starts the wait anew: at its end, with nothing in use, all go Low.
fn wait<R: Runtime>(app: &AppHandle<R>, wake_first: bool) {
    let generation = app
        .state::<MemoryState>()
        .generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if wake_first {
            wake(&app);
        }
        tokio::time::sleep(IDLE_AFTER).await;
        if !still(&app, generation) {
            return;
        }
        // What is open is the main thread's to know.
        let main = app.clone();
        let _ = app.run_on_main_thread(move || {
            if still(&main, generation) {
                match held(&main) {
                    None => go_low(&main),
                    Some(Held::UntilItEnds) => {}
                    Some(Held::LookAgain) => wait(&main, false),
                }
            }
        });
    });
}

/// Nothing was used since the wait of this `generation` began.
fn still<R: Runtime>(app: &AppHandle<R>, generation: u64) -> bool {
    app.state::<MemoryState>().generation.load(Ordering::SeqCst) == generation
}

/// Every web view at Low back to Normal. While the pointer has just come
/// onto the dock the others are left to [`hover_drawn`].
fn wake<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<MemoryState>();
    let dock = state.low.swap(false, Ordering::SeqCst);
    let others = (dock || !state.on_dock.load(Ordering::SeqCst))
        && state.others_low.swap(false, Ordering::SeqCst);
    if !dock && !others {
        return;
    }
    #[cfg(windows)]
    crate::at_low::over();
    for (label, window) in app.webview_windows() {
        let low = if label == crate::DOCK_LABEL {
            dock
        } else {
            others
        };
        if low {
            set_target(&window, false);
        }
    }
}

/// What is in use now. Main thread.
#[cfg(windows)]
fn held<R: Runtime>(app: &AppHandle<R>) -> Option<Held> {
    // The page's word alone isn't enough: a page that went while the
    // pointer was on it never says that the pointer left.
    let on_dock =
        app.state::<MemoryState>().on_dock.load(Ordering::SeqCst) && crate::dock::pointer_on_it();
    held_by(
        on_dock,
        crate::popups::open(),
        kaleo_core::win::shelf::drag_button_held() || crate::dock::dragging_now(),
    )
}

#[cfg(not(windows))]
fn held<R: Runtime>(_app: &AppHandle<R>) -> Option<Held> {
    None
}

/// The dock's first frame of a hover is on screen: the other web views
/// come back to Normal now, if the dock is still in use.
pub fn hover_drawn<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<MemoryState>();
    if state.low.load(Ordering::SeqCst) || !state.others_low.swap(false, Ordering::SeqCst) {
        return;
    }
    for (label, window) in app.webview_windows() {
        if label != crate::DOCK_LABEL {
            set_target(&window, false);
        }
    }
}

/// Puts a web view made later (the previews) on the others' current level.
pub fn match_level<R: Runtime>(app: &AppHandle<R>, window: &tauri::WebviewWindow<R>) {
    let low = app.state::<MemoryState>().others_low.load(Ordering::SeqCst);
    set_target(window, low && goes_low(window.label()));
}

/// Nothing was in use for a while: every web view to Low.
fn go_low<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(feature = "bench")]
    let low = !crate::bench::keep_memory_normal();
    #[cfg(not(feature = "bench"))]
    let low = true;
    let state = app.state::<MemoryState>();
    state.low.store(low, Ordering::SeqCst);
    state.others_low.store(low, Ordering::SeqCst);
    for (label, window) in &app.webview_windows() {
        set_target(window, low && goes_low(label));
    }
    // Read by scripts/ci/memory-steps.ps1.
    if low {
        tracing::info!("web views: to Low memory, nothing in use");
        #[cfg(windows)]
        crate::at_low::begun(app);
    }
}

/// Whether this web view follows the others to Low: always, but in a bench
/// run that keeps the desktop widgets' page at Normal.
#[cfg_attr(not(feature = "bench"), allow(unused_variables))]
fn goes_low(label: &str) -> bool {
    #[cfg(feature = "bench")]
    let low = label != crate::widgets::LABEL || !crate::bench::keep_widgets_normal();
    #[cfg(not(feature = "bench"))]
    let low = true;
    low
}

#[cfg(windows)]
fn set_target<R: Runtime>(window: &tauri::WebviewWindow<R>, low: bool) {
    use std::time::Instant;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;

    let level = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = window.with_webview(move |webview| {
        // SAFETY: a COM call on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let core = unsafe { webview.controller().CoreWebView2() };
        let started = Instant::now();
        let result = core
            .and_then(|core| core.cast::<ICoreWebView2_19>())
            // SAFETY: as above, on the interface we just obtained.
            .and_then(|core| unsafe { core.SetMemoryUsageTargetLevel(level) });
        match result {
            Ok(()) => tracing::debug!(
                low,
                memory_level_us = started.elapsed().as_micros(),
                "WebView2 memory target"
            ),
            Err(err) => tracing::warn!(%err, "WebView2 memory target not set"),
        }
    });
}

#[cfg(not(windows))]
fn set_target<R: Runtime>(_window: &tauri::WebviewWindow<R>, _low: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_in_use_goes_low() {
        assert_eq!(held_by(false, false, false), None);
    }

    #[test]
    fn what_ends_by_itself_is_not_looked_at_again() {
        for (on_dock, popup, pressed) in [
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (false, true, true),
        ] {
            assert_eq!(held_by(on_dock, popup, pressed), Some(Held::UntilItEnds));
        }
    }

    #[test]
    fn a_button_held_down_is_looked_at_again() {
        assert_eq!(held_by(false, false, true), Some(Held::LookAgain));
    }
}
