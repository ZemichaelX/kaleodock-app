//! Measurement build only (`--features bench`, used by CI). Adds surfaces and
//! WebView2 options chosen by the `KALEO_BENCH` variable, so CI can measure
//! what each window architecture costs before we commit to one. Example:
//! `KALEO_BENCH=webviews=1,renderer-limit`.
//!
//! Never shipped, so the Win32 setup below uses grouped unsafe blocks rather
//! than one wrapper per call.
#![allow(clippy::multiple_unsafe_ops_per_block)]

use std::cell::RefCell;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing::{info, warn};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, ICoreWebView2_19,
};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::dock::{browser_args, webview_data_dir};

/// What one bench run turns on. Independent switches, so plain bools.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Scenario {
    /// Extra web view windows, each the size of the Island.
    pub extra_webviews: u32,
    /// Ask WebView2 to keep memory low (`MemoryUsageTargetLevel::Low`).
    pub memory_low: bool,
    /// One renderer process shared by every web view.
    pub renderer_limit: bool,
    /// One native layered window the size of the Island.
    pub native_window: bool,
    /// Fault injection: panic on a worker thread three seconds after start,
    /// to prove the panic hook restores the taskbar.
    pub panic: bool,
}

pub fn parse(spec: &str) -> Scenario {
    let mut scenario = Scenario::default();
    for part in spec.split(',').map(str::trim) {
        match part.split_once('=') {
            Some(("webviews", n)) => scenario.extra_webviews = n.parse().unwrap_or(0),
            None if part == "memory-low" => scenario.memory_low = true,
            None if part == "renderer-limit" => scenario.renderer_limit = true,
            None if part == "native" => scenario.native_window = true,
            None if part == "panic" => scenario.panic = true,
            _ => {}
        }
    }
    scenario
}

fn scenario() -> Scenario {
    std::env::var("KALEO_BENCH")
        .map(|spec| parse(&spec))
        .unwrap_or_default()
}

pub fn extra_browser_args() -> String {
    if scenario().renderer_limit {
        "--renderer-process-limit=1".into()
    } else {
        String::new()
    }
}

const ISLAND_W: i32 = 360;
const ISLAND_H: i32 = 80;

pub fn start(app: &AppHandle) {
    let scenario = scenario();
    info!(?scenario, "bench scenario");
    for index in 0..scenario.extra_webviews {
        let built = WebviewWindowBuilder::new(
            app,
            format!("bench-{index}"),
            WebviewUrl::App("bench.html".into()),
        )
        .title("Kaleo bench surface")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .inner_size(f64::from(ISLAND_W), f64::from(ISLAND_H))
        .position(f64::from(400 + index * 20), 8.0)
        .data_directory(webview_data_dir())
        .additional_browser_args(&browser_args())
        .build();
        if let Err(err) = built {
            warn!(%err, "bench web view failed");
        }
    }
    if scenario.memory_low {
        for window in app.webview_windows().values() {
            set_memory_low(window);
        }
    }
    if scenario.native_window {
        NATIVE.set(NativeSurface::create());
    }
    if scenario.panic {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(3));
            #[allow(clippy::panic)] // Deliberate: this is the fault being tested.
            {
                panic!("bench fault injection");
            }
        });
    }
}

fn set_memory_low(window: &WebviewWindow) {
    let _ = window.with_webview(|webview| {
        // SAFETY: COM calls on the live controller, on the UI thread where
        // `with_webview` runs us.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| windows::core::Interface::cast::<ICoreWebView2_19>(&core))
                .and_then(|core| {
                    core.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW)
                })
        };
        if let Err(err) = result {
            warn!(%err, "memory target not set");
        }
    });
}

thread_local! {
    static NATIVE: RefCell<Option<NativeSurface>> = const { RefCell::new(None) };
}

/// A layered popup window painted once from a 32-bit bitmap: the cheapest
/// possible always-on-top surface, as a baseline against a web view.
struct NativeSurface {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

unsafe extern "system" fn native_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: default handling for every message.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl NativeSurface {
    fn create() -> Option<Self> {
        // SAFETY: each call below gets valid arguments built in this
        // function; every created object is owned by the returned value
        // and released in Drop.
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(native_proc),
                hInstance: instance.into(),
                lpszClassName: w!("KaleoBenchSurface"),
                ..Default::default()
            };
            RegisterClassW(&raw const class);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                w!("KaleoBenchSurface"),
                w!("Kaleo bench surface"),
                WS_POPUP,
                800,
                8,
                ISLAND_W,
                ISLAND_H,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
                    biWidth: ISLAND_W,
                    biHeight: -ISLAND_H,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(dc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
            .ok()?;
            let pixels = usize::try_from(ISLAND_W * ISLAND_H).ok()?;
            // Premultiplied 50% dark grey, BGRA.
            std::slice::from_raw_parts_mut(bits.cast::<u32>(), pixels).fill(0x8010_1010);
            let previous = SelectObject(dc, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: u8::try_from(AC_SRC_OVER).ok()?,
                SourceConstantAlpha: 255,
                AlphaFormat: u8::try_from(AC_SRC_ALPHA).ok()?,
                ..Default::default()
            };
            let size = SIZE {
                cx: ISLAND_W,
                cy: ISLAND_H,
            };
            let origin = POINT::default();
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&raw const size),
                Some(dc),
                Some(&raw const origin),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(Self {
                hwnd,
                dc,
                bitmap,
                previous,
            })
        }
    }
}

impl Drop for NativeSurface {
    fn drop(&mut self) {
        // SAFETY: releases the objects created in `create`, once.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scenarios() {
        assert_eq!(parse(""), Scenario::default());
        assert_eq!(
            parse("webviews=3, memory-low,renderer-limit,native"),
            Scenario {
                extra_webviews: 3,
                memory_low: true,
                renderer_limit: true,
                native_window: true,
                panic: false
            }
        );
        assert_eq!(parse("webviews=x").extra_webviews, 0);
    }
}
