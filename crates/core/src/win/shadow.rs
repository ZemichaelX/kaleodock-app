//! The shared glass shadow's window, under the dock and under each popup
//! (menus, window previews, the tooltip): a layered, click-through window
//! that never takes focus and has no web view. It shows one bitmap from
//! [`crate::shadow::render`], handed to the compositor with
//! `UpdateLayeredWindow`. Our copy of the pixels is freed right after: the
//! compositor keeps its own, so at idle the window costs no CPU and almost
//! no memory in our process.

use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HTTRANSPARENT, RegisterClassW, SW_HIDE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WM_NCHITTEST, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::appbar::Rect;
use crate::shadow::{ShadowBitmap, ShadowSpec, render};

/// What a redraw cost, for the log and the CI measurements.
#[derive(Debug, Clone, Copy)]
pub struct Redraw {
    pub render_us: u128,
    pub bytes: usize,
}

pub struct ShadowWindow {
    hwnd: HWND,
    /// What is on screen now, and where the glass sits inside the bitmap.
    drawn: Option<(ShadowSpec, i32, i32)>,
}

unsafe extern "system" fn shadow_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Never hit: a click on the shadow goes to the window under it. The
    // TRANSPARENT and LAYERED styles already do that for other apps'
    // clicks; this covers hit tests from our own thread too.
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    // SAFETY: default handling for every other message; arguments pass
    // through.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl ShadowWindow {
    /// The dock's shadow.
    pub fn create() -> windows::core::Result<Self> {
        Self::create_as(w!("KaleoDockShadow"), w!("Kaleo Dock shadow"))
    }

    /// A popup's shadow ([`SurfaceShadow`]).
    fn create_for_popup() -> windows::core::Result<Self> {
        Self::create_as(w!("KaleoGlassShadow"), w!("Kaleo Dock popup shadow"))
    }

    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    fn create_as(class_name: PCWSTR, title: PCWSTR) -> windows::core::Result<Self> {
        // SAFETY: no arguments; the module handle of our own exe.
        let instance = unsafe { GetModuleHandleW(None) }?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(shadow_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        // SAFETY: `class` is valid for the call. A second registration
        // fails harmlessly (the class exists), so the result is not needed.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: the class is registered above; all other arguments are
        // plain values. Click-through (TRANSPARENT), never activated.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                class_name,
                title,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }?;
        super::frameless::adopt(hwnd)?;
        Ok(Self { hwnd, drawn: None })
    }

    /// Puts the shadow around `glass` (screen pixels). Draws a new bitmap
    /// only when `spec` differs from what is on screen; otherwise it just
    /// moves the window. Returns what a redraw cost.
    pub fn update(
        &mut self,
        spec: ShadowSpec,
        glass: Rect,
    ) -> windows::core::Result<Option<Redraw>> {
        if let Some((drawn, x, y)) = self.drawn
            && drawn == spec
        {
            // SAFETY: our live window; position only.
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    None,
                    glass.left - x,
                    glass.top - y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
            }?;
            return Ok(None);
        }
        let started = Instant::now();
        let bitmap = render(&spec);
        let bytes = bitmap.pixels.len();
        self.present(&bitmap, glass)?;
        self.drawn = Some((spec, bitmap.glass_x, bitmap.glass_y));
        Ok(Some(Redraw {
            render_us: started.elapsed().as_micros(),
            bytes,
        }))
    }

    fn present(&self, bitmap: &ShadowBitmap, glass: Rect) -> windows::core::Result<()> {
        let surface = Surface::new(bitmap)?;
        let blend = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or_default(),
            SourceConstantAlpha: 255,
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
            ..Default::default()
        };
        let at = POINT {
            x: glass.left - bitmap.glass_x,
            y: glass.top - bitmap.glass_y,
        };
        let size = SIZE {
            cx: bitmap.width,
            cy: bitmap.height,
        };
        let origin = POINT::default();
        // SAFETY: every pointer is to a local that outlives the call; the
        // DC holds a 32-bit premultiplied bitmap of exactly `size`.
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&raw const at),
                Some(&raw const size),
                Some(surface.dc),
                Some(&raw const origin),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
    }

    /// Fades the whole shadow to `alpha` (255: as drawn), on the
    /// compositor: the pixels it already has are not sent again.
    pub fn set_alpha(&self, alpha: u8) {
        let blend = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or_default(),
            SourceConstantAlpha: alpha,
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
            ..Default::default()
        };
        // SAFETY: `blend` outlives the call; with no source DC, position or
        // size, Windows only changes how the bitmap it has is blended.
        let _ = unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                None,
                None,
                None,
                None,
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        };
    }

    /// Shows the shadow directly below the dock window in the z-order.
    pub fn show_below(&self, dock: HWND) {
        // SAFETY: both windows are ours and alive; z-order and visibility only.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(dock),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
    }

    pub fn hide(&self) {
        // SAFETY: our live window. The return value is the old visibility.
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}

/// The shared glass shadow under a popup surface: made the first time the
/// surface shows, drawn again only when its size, corners or tone change,
/// and hidden with the surface.
#[derive(Default)]
pub struct SurfaceShadow {
    window: Option<ShadowWindow>,
    /// The window could not be made: the popup shows without a shadow.
    failed: bool,
}

impl SurfaceShadow {
    /// Puts the shadow under `owner` (ours, on screen), around its glass
    /// at `glass` (screen pixels) with corners of `radius_dip`.
    pub fn show(&mut self, owner: HWND, glass: Rect, radius_dip: f64, scale: f64, dark: bool) {
        self.show_faded(owner, glass, radius_dip, scale, dark, 255);
    }

    /// As [`Self::show`], at `alpha` from its first frame (0: not seen
    /// yet, for a surface that fades in; see [`Self::set_alpha`]).
    pub fn show_faded(
        &mut self,
        owner: HWND,
        glass: Rect,
        radius_dip: f64,
        scale: f64,
        dark: bool,
        alpha: u8,
    ) {
        if self.window.is_none() && !self.failed {
            match ShadowWindow::create_for_popup() {
                Ok(window) => self.window = Some(window),
                Err(err) => {
                    self.failed = true;
                    tracing::warn!(%err, "no popup shadow window; popups show without it");
                }
            }
        }
        let Some(window) = &mut self.window else {
            return;
        };
        let spec = ShadowSpec::glass(glass.width(), glass.height(), radius_dip, scale, dark);
        match window.update(spec, glass) {
            Ok(Some(redraw)) => tracing::debug!(
                render_us = redraw.render_us,
                bytes = redraw.bytes,
                "popup shadow drawn"
            ),
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(%err, "popup shadow not drawn");
                return;
            }
        }
        window.set_alpha(alpha);
        window.show_below(owner);
    }

    /// Fades the shown shadow to `alpha`.
    pub fn set_alpha(&self, alpha: u8) {
        if let Some(window) = &self.window {
            window.set_alpha(alpha);
        }
    }

    pub fn hide(&self) {
        if let Some(window) = &self.window {
            window.hide();
        }
    }
}

impl Drop for ShadowWindow {
    fn drop(&mut self) {
        // SAFETY: our window, destroyed once, on the thread that made it.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// A memory DC holding a DIB with the shadow's pixels; freed on drop.
pub(super) struct Surface {
    pub(super) dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

impl Surface {
    pub(super) fn new(source: &ShadowBitmap) -> windows::core::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
                biWidth: source.width,
                biHeight: -source.height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: no arguments; a DC compatible with the screen.
        let dc = unsafe { CreateCompatibleDC(None) };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the bitmap; `bits` receives its pixels.
        let bitmap = match unsafe {
            CreateDIBSection(
                Some(dc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        } {
            Ok(bitmap) => bitmap,
            Err(err) => {
                // SAFETY: the DC was created above and is not selected into anything.
                let _ = unsafe { DeleteDC(dc) };
                return Err(err);
            }
        };
        let len = source.pixels.len();
        // SAFETY: the DIB holds width * height 32-bit pixels, which is
        // exactly `len` bytes, and nothing else refers to it yet.
        unsafe { std::ptr::copy_nonoverlapping(source.pixels.as_ptr(), bits.cast::<u8>(), len) };
        // SAFETY: selecting our new bitmap into our new DC.
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Self {
            dc,
            bitmap,
            previous,
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: puts the DC's original object back before freeing ours.
        unsafe { SelectObject(self.dc, self.previous) };
        // SAFETY: the bitmap is no longer selected; freed once.
        let _ = unsafe { DeleteObject(self.bitmap.into()) };
        // SAFETY: our DC, freed once.
        let _ = unsafe { DeleteDC(self.dc) };
    }
}
