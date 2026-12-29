//! The keyboard goes from a window of ours straight to its page
//! (`kaleo_core::win::handoff::watch_focus`): once, and without the window
//! library asking Windows for the state of every key on the way.

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use kaleo_core::win::handoff::{self, Focus};
use tauri::{Runtime, WebviewWindow};
use tracing::warn;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, ICoreWebView2Controller,
};
use windows::Win32::Foundation::HWND;

thread_local! {
    /// Each window's web view. UI thread. What is still in it when the
    /// program ends is left alone: letting go of a web view as the thread's
    /// own variables are cleared is too late for Windows (KD-322).
    static PAGES: ManuallyDrop<RefCell<Vec<(HWND, ICoreWebView2Controller)>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

static FOCUS: Focus = Focus {
    page: focus_page,
    gone: forget,
};

/// From now on the page of `window`, just made, gets the focus this way.
pub fn watch<R: Runtime>(window: &WebviewWindow<R>, hwnd: HWND) {
    let hwnd = hwnd.0 as usize;
    let told = window.with_webview(move |webview| {
        let hwnd = HWND(hwnd as *mut _);
        PAGES.with(|pages| pages.borrow_mut().push((hwnd, webview.controller())));
        if !handoff::watch_focus(hwnd, &FOCUS) {
            warn!("page focus: a window kept the library's way");
            forget(hwnd);
        }
    });
    if let Err(err) = told {
        warn!(%err, label = window.label(), "page focus: the web view could not be asked");
    }
}

fn focus_page(hwnd: HWND) -> bool {
    // Taken out first: the call below can come back into our windows.
    let page = PAGES.with(|pages| {
        pages
            .borrow()
            .iter()
            .find(|(window, _)| *window == hwnd)
            .map(|(_, page)| page.clone())
    });
    page.is_some_and(|page| {
        // SAFETY: a COM call on the live web view, on the UI thread, where
        // its window's messages come.
        unsafe { page.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) }.is_ok()
    })
}

fn forget(hwnd: HWND) {
    let gone = PAGES.with(|pages| {
        let mut pages = pages.borrow_mut();
        let at = pages.iter().position(|(window, _)| *window == hwnd)?;
        Some(pages.swap_remove(at))
    });
    // Let go outside the borrow: it can be the last one that held it.
    drop(gone);
}
