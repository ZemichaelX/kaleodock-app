//! Peek's windows (docs/windows.md, `crate::peek` for the geometry). Two
//! windows of our own, made when Peek starts and destroyed when it ends,
//! so Peek costs nothing at idle:
//!
//! - the surface (`KaleoPeek`): covers the peeked window's monitor with
//!   what is behind Peek, as it looks now: the wallpaper, and every other
//!   window faded to 15% (`win::peek_scene`). No dark layer: the
//!   wallpaper shows as it is. It fades in and out with its layered alpha;
//! - the lens (`KaleoPeekWindow`): at the peeked window's own place and
//!   size, right above the surface. DWM draws a live thumbnail of the
//!   window into it; the rest of the lens is a colour key, so it shows
//!   nothing.
//!
//! The peeked window has a window of its own so the surface's fade never
//! fades it. Both are layered, transparent to the pointer
//! (`WS_EX_TRANSPARENT` and `HTTRANSPARENT`), tool windows that are never
//! activated, topmost and directly below the dock, so the dock and the
//! previews stay above. Other windows, the peeked one included, are only
//! read: never moved, restored, activated, faded or changed. Documented
//! APIs only (`DwmRegisterThumbnail`, layered windows).

use windows::Win32::Foundation::{COLORREF, E_FAIL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GWLP_USERDATA,
    GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowPlacement, HTTRANSPARENT, HWND_TOPMOST,
    KillTimer, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, LWA_COLORKEY, RegisterClassW, SW_HIDE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WINDOWPLACEMENT, WM_ERASEBKGND, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT,
    WM_TIMER, WNDCLASSW, WPF_RESTORETOMAXIMIZED, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::appbar::Rect;
use crate::peek::{FADE_TICK, fade_step, place, restored};
use crate::win::monitor::{bounds, from_win};
use crate::win::peek_scene::{self, window_rect};
use crate::win::thumbnail::Thumbnail;

const SURFACE_CLASS: PCWSTR = w!("KaleoPeek");
const LENS_CLASS: PCWSTR = w!("KaleoPeekWindow");
/// The lens's own colour, which its colour key makes see-through: only
/// the thumbnail shows. Never seen.
const KEY: COLORREF = COLORREF(0x00FF_00FF);
/// The surface's fade timers, on the surface itself.
const FADE_IN: usize = 1;
const FADE_OUT: usize = 2;

/// Peek on screen. Dropping it ends Peek: the thumbnail and the lens go at
/// once and the surface fades out (at once with animation effects off).
pub struct Peek {
    surface: Option<Overlay>,
    lens: Overlay,
    thumb: Option<Thumbnail>,
    fade: bool,
}

impl Peek {
    /// Shows `target` (another app's window) full size where it is, or
    /// where it restores to if `minimized`, with the other windows on its
    /// monitor faded over the wallpaper, directly below `below` (the dock)
    /// when that is a topmost window. `fade`: Peek fades in and out
    /// (Windows' animation effects).
    ///
    /// # Errors
    /// The windows could not be made, the target is gone or off every
    /// monitor, or DWM refused its thumbnail.
    pub fn show(
        target: HWND,
        minimized: bool,
        below: Option<HWND>,
        fade: bool,
    ) -> windows::core::Result<Self> {
        let lens = Overlay::create(LENS_CLASS, w!("Kaleo Dock peek window"), KEY)?;
        lens.layered(KEY, 255, LWA_COLORKEY)?;
        // Black only under the desktop's thumbnail, which covers it.
        let surface = Overlay::create(SURFACE_CLASS, w!("Kaleo Dock peek"), COLORREF(0))?;
        surface.layered(COLORREF(0), if fade { 0 } else { u8::MAX }, LWA_ALPHA)?;
        let mut peek = Self {
            surface: Some(surface),
            lens,
            thumb: None,
            fade,
        };
        peek.aim(target, minimized, below)?;
        if fade
            && let Some(surface) = &peek.surface
            && !surface.start_timer(FADE_IN)
        {
            // No timer for the fade: the surface shows as it ends up.
            surface.layered(COLORREF(0), u8::MAX, LWA_ALPHA)?;
        }
        Ok(peek)
    }

    /// Peeks at another window instead: the lens moves to it, and the
    /// surface to its monitor, with the windows behind it read again; no
    /// new fade.
    ///
    /// # Errors
    /// As [`Self::show`]; Peek should then end.
    pub fn aim(
        &mut self,
        target: HWND,
        minimized: bool,
        below: Option<HWND>,
    ) -> windows::core::Result<()> {
        let fail = || windows::core::Error::from_hresult(E_FAIL);
        let rect = if minimized {
            restored_rect(target)
        } else {
            window_rect(target)
        }
        .ok_or_else(fail)?;
        let (monitor, _) = bounds(rect).ok_or_else(fail)?;
        // The last window's thumbnail goes before the next one starts.
        self.thumb = None;
        let thumb = Thumbnail::register(self.lens.0, target)?;
        let size = if minimized { None } else { thumb.source_size() };
        let at = place(rect, monitor, size).ok_or_else(fail)?;
        thumb.show_part(at.dest, at.source, true)?;
        self.thumb = Some(thumb);
        let first = below
            .filter(|hwnd| is_topmost(*hwnd))
            .unwrap_or(HWND_TOPMOST);
        self.lens.put(Some(first), at.lens)?;
        if let Some(surface) = &self.surface {
            if peek_scene::stage(surface.0, monitor, target) {
                surface.put(Some(self.lens.0), monitor)?;
            } else {
                // Nothing to show behind the window but a colour: the
                // lens alone, over the screen as it is.
                surface.hide();
            }
        }
        Ok(())
    }

    /// Another program's window closed (`closed`, its handle): its
    /// thumbnail goes, if Peek shows one.
    pub fn forget(&self, closed: isize) {
        if let Some(surface) = &self.surface
            && !peek_scene::forget(surface.0, closed)
        {
            surface.hide();
        }
    }

    /// Ends Peek with no fade: for the dock's exit.
    pub fn end_now(mut self) {
        self.fade = false;
    }
}

impl Drop for Peek {
    fn drop(&mut self) {
        self.thumb = None;
        if let Some(surface) = self.surface.take()
            && self.fade
        {
            // Its scene, thumbnails and all, goes with its window.
            surface.fade_out();
        }
        // The lens is destroyed right after, with the struct.
    }
}

/// One of Peek's windows; destroyed when dropped.
struct Overlay(HWND);

impl Overlay {
    fn create(class_name: PCWSTR, title: PCWSTR, colour: COLORREF) -> windows::core::Result<Self> {
        // SAFETY: no arguments; the module handle of our own exe.
        let instance = unsafe { GetModuleHandleW(None) }?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(peek_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        // SAFETY: `class` is valid for the call. A second registration
        // fails harmlessly (the class exists), so the result is not needed.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: the class is registered above; all other arguments are
        // plain values. Click-through (LAYERED and TRANSPARENT), never
        // activated, out of Alt+Tab, topmost; hidden until placed.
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
        let window = Self(hwnd);
        // SAFETY: our own window's user data: the colour it paints.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::try_from(colour.0).unwrap_or(0)) };
        super::frameless::adopt(hwnd)?;
        Ok(window)
    }

    fn layered(
        &self,
        key: COLORREF,
        alpha: u8,
        flags: LAYERED_WINDOW_ATTRIBUTES_FLAGS,
    ) -> windows::core::Result<()> {
        // SAFETY: our live window; plain values.
        unsafe { SetLayeredWindowAttributes(self.0, key, alpha, flags) }
    }

    /// Moves the window to `rect` (screen pixels), directly below `after`,
    /// and shows it without activating it.
    fn put(&self, after: Option<HWND>, rect: Rect) -> windows::core::Result<()> {
        // SAFETY: our live window; Windows checks `after`.
        unsafe {
            SetWindowPos(
                self.0,
                after,
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        }
    }

    fn hide(&self) {
        // SAFETY: our live window; hiding it changes nothing else.
        let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
    }

    fn start_timer(&self, id: usize) -> bool {
        let tick = u32::try_from(FADE_TICK.as_millis()).unwrap_or(20);
        // SAFETY: a timer on our own window; WM_TIMER reaches `peek_proc`.
        unsafe { SetTimer(Some(self.0), id, tick, None) != 0 }
    }

    /// Fades the window out and lets it destroy itself when it is clear
    /// (`fade`), or destroys it now if the fade can't start.
    fn fade_out(self) {
        // SAFETY: our own timer on our own window; it may not be running.
        let _ = unsafe { KillTimer(Some(self.0), FADE_IN) };
        if self.start_timer(FADE_OUT) {
            // From here the window is the fade's: it destroys itself on
            // its last step, on this thread. Nothing else holds the handle.
            std::mem::forget(self);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: our window, destroyed once, on the thread that made it.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

unsafe extern "system" fn peek_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // Never hit: a click goes to the window under Peek.
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            peek_scene::release(hwnd);
            // SAFETY: default handling; arguments pass through.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER if wparam.0 == FADE_IN || wparam.0 == FADE_OUT => {
            fade(hwnd, wparam.0);
            LRESULT(0)
        }
        // SAFETY: default handling for every other message; arguments
        // pass through.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Paints the surface's wallpaper picture, when it has one; else fills the
/// window with its colour (its user data).
fn paint(hwnd: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: our window, in its WM_PAINT; `paint` outlives the call.
    let dc = unsafe { BeginPaint(hwnd, &raw mut paint) };
    if peek_scene::paint(hwnd, dc) {
        // SAFETY: ends the BeginPaint above.
        let _ = unsafe { EndPaint(hwnd, &raw const paint) };
        return;
    }
    // SAFETY: reading our own window's user data.
    let colour = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
    let colour = COLORREF(u32::try_from(colour).unwrap_or(0));
    // SAFETY: plain value; the brush is freed below.
    let brush = unsafe { CreateSolidBrush(colour) };
    let area: RECT = paint.rcPaint;
    // SAFETY: the DC from BeginPaint, a rectangle that outlives the call
    // and our brush.
    unsafe { FillRect(dc, &raw const area, brush) };
    // SAFETY: ours, no longer used.
    let _ = unsafe { DeleteObject(brush.into()) };
    // SAFETY: ends the BeginPaint above.
    let _ = unsafe { EndPaint(hwnd, &raw const paint) };
}

/// One step of the surface's fade; the last step of a fade-out destroys it.
fn fade(hwnd: HWND, timer: usize) {
    let mut alpha = 0u8;
    // SAFETY: our live window; `alpha` outlives the call.
    let _ = unsafe { GetLayeredWindowAttributes(hwnd, None, Some(&raw mut alpha), None) };
    let to = if timer == FADE_IN { u8::MAX } else { 0 };
    let next = fade_step(alpha, to);
    // SAFETY: our live window; plain values.
    let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), next, LWA_ALPHA) };
    if next != to {
        return;
    }
    // SAFETY: our own timer on our own window.
    let _ = unsafe { KillTimer(Some(hwnd), timer) };
    if timer == FADE_OUT {
        // SAFETY: a surface handed to its fade-out (`Overlay::fade_out`),
        // which nothing else holds; destroyed once, on its own thread.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}

fn is_topmost(hwnd: HWND) -> bool {
    // SAFETY: reads a window's style; Windows checks the handle.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    ex & isize::try_from(WS_EX_TOPMOST.0).unwrap_or(0) != 0
}

/// Where a minimised window restores to, in screen pixels.
pub(super) fn restored_rect(hwnd: HWND) -> Option<Rect> {
    let mut placement = WINDOWPLACEMENT {
        length: u32::try_from(size_of::<WINDOWPLACEMENT>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `placement` is sized for the call and outlives it; Windows
    // checks the handle.
    unsafe { GetWindowPlacement(hwnd, &raw mut placement) }.ok()?;
    let normal = from_win(placement.rcNormalPosition);
    let (monitor, work) = bounds(normal)?;
    // SAFETY: reads a window's style; Windows checks the handle.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let tool = ex & isize::try_from(WS_EX_TOOLWINDOW.0).unwrap_or(0) != 0;
    let maximized = placement.flags.contains(WPF_RESTORETOMAXIMIZED);
    Some(restored(normal, monitor, work, tool, maximized))
}
