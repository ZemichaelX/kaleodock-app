//! WebView2 memory target: Low while the dock sits idle, Normal while the
//! pointer is on it.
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

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

/// How long the dock stays at Normal after the pointer leaves.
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
    let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    tracing::debug!(active, "dock pointer");
    if active {
        let was_low = state.low.swap(false, Ordering::SeqCst);
        state.entered_from_low.store(was_low, Ordering::SeqCst);
        if was_low && let Some(dock) = app.get_webview_window(crate::DOCK_LABEL) {
            set_target(&dock, false);
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(IDLE_AFTER).await;
        if app.state::<MemoryState>().generation.load(Ordering::SeqCst) == generation {
            go_low(&app);
        }
    });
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

/// The dock sat idle: every web view to Low.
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
