//! WebView2 memory target: Low while the dock sits idle, Normal while the
//! pointer is on it.
//!
//! Measured on CI (docs/architecture.md): Low trims the dock's private
//! working set from about 57 MB to about 17 MB. Committed memory stays the
//! same, so this is trimming, not freeing: pages come back on first use. We
//! switch to Normal the moment the pointer arrives so hover stays smooth.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

/// How long the dock stays at Normal after the pointer leaves.
pub const IDLE_AFTER: Duration = Duration::from_secs(10);

/// Bumped on every change, so a pending "go Low" timer can tell it is stale.
#[derive(Default)]
pub struct MemoryState {
    generation: AtomicU64,
}

/// The dock is in use (`true`) or idle (`false`).
pub fn set_active<R: Runtime>(app: &AppHandle<R>, active: bool) {
    let generation = app
        .state::<MemoryState>()
        .generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    if active {
        apply(app, false);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(IDLE_AFTER).await;
        if app.state::<MemoryState>().generation.load(Ordering::SeqCst) == generation {
            apply(&app, true);
        }
    });
}

fn apply<R: Runtime>(app: &AppHandle<R>, low: bool) {
    #[cfg(feature = "bench")]
    let low = low && !crate::bench::keep_memory_normal();
    for window in app.webview_windows().values() {
        set_target(window, low);
    }
}

#[cfg(windows)]
fn set_target<R: Runtime>(window: &tauri::WebviewWindow<R>, low: bool) {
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
        let result = core
            .and_then(|core| core.cast::<ICoreWebView2_19>())
            // SAFETY: as above, on the interface we just obtained.
            .and_then(|core| unsafe { core.SetMemoryUsageTargetLevel(level) });
        if let Err(err) = result {
            tracing::warn!(%err, "WebView2 memory target not set");
        }
    });
}

#[cfg(not(windows))]
fn set_target<R: Runtime>(_window: &tauri::WebviewWindow<R>, _low: bool) {}
