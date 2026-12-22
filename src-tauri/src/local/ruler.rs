//! Ruler: the user drags over anything on the screen, and it is that many
//! pixels wide and high.
//!
//! While they measure, a window that can't be seen lies over every screen
//! and takes the mouse, so the drag doesn't move what is under it. Nothing
//! on the screen is read or copied. It never takes the keyboard's focus, so
//! an open menu stays open. Esc or the right button ends it, and so does a
//! minute without a drag.

use std::sync::{Mutex, PoisonError};

/// What was measured last, in the screen's own pixels. It is forgotten with
/// the last widget and when the app ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub width: u32,
    pub height: u32,
}

static LAST: Mutex<Option<Measure>> = Mutex::new(None);

pub fn last() -> Option<Measure> {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

fn keep(measure: Option<Measure>) {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = measure;
}

/// The box between two pixels, both in it: left, top and its size.
fn between(from: (i32, i32), to: (i32, i32)) -> (i32, i32, Measure) {
    (
        from.0.min(to.0),
        from.1.min(to.1),
        Measure {
            width: from.0.abs_diff(to.0) + 1,
            height: from.1.abs_diff(to.1) + 1,
        },
    )
}

/// The box's four sides around it, each `thick`: left, top, width, height.
/// What is measured stays free.
fn sides(left: i32, top: i32, size: Measure, thick: i32) -> [(i32, i32, i32, i32); 4] {
    let width = i32::try_from(size.width).unwrap_or(i32::MAX);
    let height = i32::try_from(size.height).unwrap_or(i32::MAX);
    let wide = width.saturating_add(2 * thick);
    [
        (left - thick, top - thick, wide, thick),
        (left - thick, top.saturating_add(height), wide, thick),
        (left - thick, top, thick, height),
        (left.saturating_add(width), top, thick, height),
    ]
}

/// Where the words go: below and right of the pointer, or on its other side
/// where the screen (left, top, right, bottom) ends.
fn beside(at: (i32, i32), size: (i32, i32), gap: i32, screen: (i32, i32, i32, i32)) -> (i32, i32) {
    let place = |at: i32, size: i32, end: i32| {
        if at + gap + size <= end {
            at + gap
        } else {
            at - gap - size
        }
    };
    (
        place(at.0, size.0, screen.2).max(screen.0),
        place(at.1, size.1, screen.3).max(screen.1),
    )
}

#[cfg(windows)]
pub use over::{hold, measure, wanted};

#[cfg(windows)]
mod over {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};

    use tauri::AppHandle;
    use tracing::{info, warn};
    use windows::Win32::Foundation::{
        COLORREF, HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CLEARTYPE_QUALITY, CreateFontW, CreateRoundRectRgn, CreateSolidBrush,
        DEFAULT_CHARSET, DeleteObject, EndPaint, FW_SEMIBOLD, FillRect, GetDC, GetMonitorInfoW,
        GetTextExtentPoint32W, HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
        SetWindowRgn, TRANSPARENT, TextOutW,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_ESCAPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetCursorPos, GetMessageW, GetSystemMetrics, HWND_TOPMOST, IDC_CROSS, LWA_ALPHA,
        LoadCursorW, MA_NOACTIVATE, MSG, PostQuitMessage, RegisterClassW, RemovePropW,
        SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetPropW, SetTimer,
        SetWindowPos, ShowWindow, WM_DISPLAYCHANGE, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows::core::{PCWSTR, w};

    use super::{Measure, beside, between, keep, sides};
    use crate::shortcut::{WidgetKey, widget_key};

    /// Red over anything, as measuring tools have it: `#E8477F` as Windows
    /// writes a colour, blue first.
    const LINE: COLORREF = COLORREF(0x007F_47E8);
    /// The words' own: `#16191D` under `#F4F2EC`.
    const UNDER: COLORREF = COLORREF(0x001D_1916);
    const INK: COLORREF = COLORREF(0x00EC_F2F4);
    const HINT: &str = "Drag to measure, Esc to stop";
    /// Nobody measures: the mouse is given back after this, in ms.
    const IDLE: u32 = 60_000;

    /// Someone measures now.
    static BUSY: AtomicBool = AtomicBool::new(false);

    /// Whether a Ruler is out. With the last one its shortcut and what it
    /// measured go.
    pub fn wanted(yes: bool) {
        if !yes {
            widget_key(WidgetKey::Ruler, None);
            keep(None);
        }
    }

    /// The shortcut on or off; whether it works.
    pub fn hold(app: &AppHandle, on: bool) -> bool {
        let app = app.clone();
        widget_key(
            WidgetKey::Ruler,
            on.then(|| Box::new(move || measure(&app)) as _),
        )
    }

    /// Lets the user measure once. A second press while they do is nothing.
    pub fn measure(app: &AppHandle) {
        if BUSY.swap(true, Ordering::AcqRel) {
            return;
        }
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name("ruler".into())
            .spawn(move || {
                match run() {
                    Ok(Some(measure)) => {
                        keep(Some(measure));
                        crate::ipc::ruler_changed(&app, measure);
                        info!("ruler: measured");
                    }
                    Ok(None) => info!("ruler: stopped"),
                    Err(err) => warn!(%err, "ruler: no window"),
                }
                BUSY.store(false, Ordering::Release);
            });
        if let Err(err) = spawned {
            warn!(%err, "ruler: no thread");
            BUSY.store(false, Ordering::Release);
        }
    }

    /// What the windows' own procedure needs, on the ruler's thread.
    struct Over {
        sides: [HWND; 4],
        words: HWND,
        font: HFONT,
        text: Vec<u16>,
        from: Option<(i32, i32)>,
        got: Option<Measure>,
    }

    thread_local! {
        static OVER: RefCell<Option<Over>> = const { RefCell::new(None) };
    }

    /// Ends every window of a measuring, however it ends.
    struct Windows(Vec<HWND>);

    impl Windows {
        fn make(&mut self, class: PCWSTR, seen: bool) -> windows::core::Result<HWND> {
            let styles = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let styles = if seen {
                styles | WS_EX_LAYERED | WS_EX_TRANSPARENT
            } else {
                styles | WS_EX_LAYERED
            };
            // SAFETY: a class registered before; plain values.
            let window = unsafe {
                CreateWindowExW(
                    styles,
                    class,
                    w!("Kaleo Dock ruler"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
            }?;
            self.0.push(window);
            // The one that takes the mouse is there, but can't be seen.
            // SAFETY: our own window.
            unsafe {
                SetLayeredWindowAttributes(
                    window,
                    COLORREF(0),
                    if seen { 255 } else { 1 },
                    LWA_ALPHA,
                )
            }?;
            Ok(window)
        }
    }

    impl Drop for Windows {
        fn drop(&mut self) {
            for window in &self.0 {
                // SAFETY: made on this thread by `make`.
                let _ = unsafe { DestroyWindow(*window) };
            }
        }
    }

    fn register(class: PCWSTR, colour: COLORREF) -> windows::core::Result<()> {
        // SAFETY: our own module.
        let module = unsafe { GetModuleHandleW(None) }?;
        // SAFETY: a system cursor.
        let cursor = unsafe { LoadCursorW(None, IDC_CROSS) }?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            lpszClassName: class,
            hCursor: cursor,
            // SAFETY: a plain colour. The class keeps it as long as we run,
            // and is only made once.
            hbrBackground: unsafe { CreateSolidBrush(colour) },
            ..Default::default()
        };
        // SAFETY: valid for the call. Zero the second time: it is there.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            // SAFETY: made above, and no class took it.
            let _ = unsafe { DeleteObject(class.hbrBackground.into()) };
        }
        Ok(())
    }

    fn metric(index: windows::Win32::UI::WindowsAndMessaging::SYSTEM_METRICS_INDEX) -> i32 {
        // SAFETY: a plain value.
        unsafe { GetSystemMetrics(index) }
    }

    fn pointer() -> (i32, i32) {
        let mut at = POINT::default();
        // SAFETY: a local to fill.
        let _ = unsafe { GetCursorPos(&raw mut at) };
        (at.x, at.y)
    }

    fn put(window: HWND, (left, top, width, height): (i32, i32, i32, i32)) {
        // SAFETY: one of our own windows; it stays unfocused.
        let _ = unsafe {
            SetWindowPos(
                window,
                Some(HWND_TOPMOST),
                left,
                top,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
    }

    fn run() -> windows::core::Result<Option<Measure>> {
        register(w!("KaleoRulerMouse"), COLORREF(0))?;
        register(w!("KaleoRulerLine"), LINE)?;
        register(w!("KaleoRulerWords"), UNDER)?;
        let mut windows = Windows(Vec::new());
        let mouse = windows.make(w!("KaleoRulerMouse"), false)?;
        // It covers every screen, but it is no full-screen app: nothing should
        // step aside for it.
        // SAFETY: our own window; taken off again below.
        let _ = unsafe {
            SetPropW(
                mouse,
                w!("NonRudeHWND"),
                Some(HANDLE(std::ptr::dangling_mut())),
            )
        };
        let mut lines = [HWND::default(); 4];
        for line in &mut lines {
            *line = windows.make(w!("KaleoRulerLine"), true)?;
        }
        let words = windows.make(w!("KaleoRulerWords"), true)?;
        // SAFETY: plain values and a static name.
        let font = unsafe {
            CreateFontW(
                -scaled(13),
                0,
                0,
                0,
                i32::try_from(FW_SEMIBOLD.0).unwrap_or(600),
                0,
                0,
                0,
                DEFAULT_CHARSET,
                windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
                windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        };
        OVER.set(Some(Over {
            sides: lines,
            words,
            font,
            text: Vec::new(),
            from: None,
            got: None,
        }));
        // SAFETY: our own window; it is given back below.
        let escape =
            unsafe { RegisterHotKey(Some(mouse), 1, MOD_NOREPEAT, u32::from(VK_ESCAPE.0)) };
        if let Err(err) = &escape {
            // The right button still ends it.
            info!(%err, "ruler: Esc is taken");
        }
        // SAFETY: our own window; the timer ends with it.
        unsafe { SetTimer(Some(mouse), 1, IDLE, None) };
        put(
            mouse,
            (
                metric(SM_XVIRTUALSCREEN),
                metric(SM_YVIRTUALSCREEN),
                metric(SM_CXVIRTUALSCREEN),
                metric(SM_CYVIRTUALSCREEN),
            ),
        );
        say(HINT);

        let mut message = MSG::default();
        // SAFETY: a local to fill; 0 is the end and -1 an error.
        while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
            // SAFETY: the message just filled.
            unsafe { DispatchMessageW(&raw const message) };
        }
        // SAFETY: put on above.
        let _ = unsafe { RemovePropW(mouse, w!("NonRudeHWND")) };
        if escape.is_ok() {
            // SAFETY: registered above.
            let _ = unsafe { UnregisterHotKey(Some(mouse), 1) };
        }
        drop(windows);
        // SAFETY: made above, and no window uses it any more.
        let _ = unsafe { DeleteObject(font.into()) };
        Ok(OVER.take().and_then(|over| over.got))
    }

    /// As many pixels as so many at 100%.
    fn scaled(size: i32) -> i32 {
        // SAFETY: takes no arguments.
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
        size * i32::try_from(dpi).unwrap_or(96) / 96
    }

    /// The words beside the pointer.
    fn say(text: &str) {
        let Some((words, font)) = OVER.with_borrow_mut(|over| {
            let over = over.as_mut()?;
            over.text = text.encode_utf16().collect();
            Some((over.words, over.font))
        }) else {
            return;
        };
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: our own window; given back below.
        let dc = unsafe { GetDC(Some(words)) };
        // SAFETY: a live font.
        let old = unsafe { SelectObject(dc, font.into()) };
        // SAFETY: a local to fill.
        let _ = unsafe { GetTextExtentPoint32W(dc, &text, &raw mut size) };
        // SAFETY: what was there before.
        unsafe { SelectObject(dc, old) };
        // SAFETY: got above.
        unsafe { ReleaseDC(Some(words), dc) };

        let at = pointer();
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: a plain point.
        let on = unsafe { MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST) };
        // SAFETY: a local to fill that says its own size.
        let _ = unsafe { GetMonitorInfoW(on, &raw mut monitor) };
        let screen = monitor.rcMonitor;
        let (width, height) = (size.cx + 2 * scaled(10), size.cy + 2 * scaled(5));
        let (left, top) = beside(
            at,
            (width, height),
            scaled(14),
            (screen.left, screen.top, screen.right, screen.bottom),
        );
        let round = scaled(12);
        // SAFETY: plain values.
        let shape = unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, round, round) };
        // SAFETY: our own window, which owns the shape from here on.
        unsafe { SetWindowRgn(words, Some(shape), false) };
        put(words, (left, top, width, height));
        // SAFETY: our own window.
        let _ = unsafe { InvalidateRect(Some(words), None, true) };
    }

    fn paint(window: HWND) {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: a paint message's own window and a local to fill.
        let dc = unsafe { BeginPaint(window, &raw mut paint) };
        OVER.with_borrow(|over| {
            let Some(over) = over.as_ref().filter(|over| over.words == window) else {
                return;
            };
            let mut whole = windows::Win32::Foundation::RECT::default();
            // SAFETY: a local to fill.
            let _ = unsafe { GetClientRect(window, &raw mut whole) };
            // SAFETY: a plain colour, freed below.
            let brush = unsafe { CreateSolidBrush(UNDER) };
            // SAFETY: a live device context and brush.
            unsafe { FillRect(dc, &raw const whole, brush) };
            // SAFETY: made above.
            let _ = unsafe { DeleteObject(brush.into()) };
            // SAFETY: a live font.
            let old = unsafe { SelectObject(dc, over.font.into()) };
            // SAFETY: a plain colour.
            unsafe { SetTextColor(dc, INK) };
            // SAFETY: a plain value.
            unsafe { SetBkMode(dc, TRANSPARENT) };
            // SAFETY: text that outlives the call.
            let _ = unsafe { TextOutW(dc, scaled(10), scaled(5), &over.text) };
            // SAFETY: what was there before.
            unsafe { SelectObject(dc, old) };
        });
        // SAFETY: begun above.
        let _ = unsafe { EndPaint(window, &raw const paint) };
    }

    /// The box and its size, up to where the pointer is.
    fn follow() -> Option<Measure> {
        let to = pointer();
        let (lines, from) =
            OVER.with_borrow(|over| over.as_ref().map(|over| (over.sides, over.from)))?;
        let Some(from) = from else {
            say(HINT);
            return None;
        };
        let (left, top, size) = between(from, to);
        for (line, place) in lines.iter().zip(sides(left, top, size, scaled(2).max(1))) {
            put(*line, place);
        }
        say(&format!("{} x {}", size.width, size.height));
        Some(size)
    }

    fn start() {
        let at = pointer();
        OVER.with_borrow_mut(|over| {
            if let Some(over) = over {
                over.from = Some(at);
            }
        });
    }

    /// The button came up: done, or only a click, and they may try again.
    fn done() {
        let size = follow().filter(|size| size.width > 2 || size.height > 2);
        let lines = OVER.with_borrow_mut(|over| {
            let over = over.as_mut()?;
            over.from = None;
            over.got = size;
            Some(over.sides)
        });
        if size.is_some() {
            stop();
            return;
        }
        for line in lines.into_iter().flatten() {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(line, SW_HIDE) };
        }
        say(HINT);
    }

    fn stop() {
        // SAFETY: ends this thread's own loop.
        unsafe { PostQuitMessage(0) };
    }

    unsafe extern "system" fn proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_MOUSEACTIVATE => return LRESULT(isize::try_from(MA_NOACTIVATE).unwrap_or(3)),
            WM_LBUTTONDOWN => {
                // SAFETY: our own window; let go at the button's end.
                unsafe { SetCapture(window) };
                start();
                follow();
            }
            WM_MOUSEMOVE => {
                follow();
            }
            WM_LBUTTONUP => {
                // SAFETY: takes no arguments.
                let _ = unsafe { ReleaseCapture() };
                done();
            }
            WM_RBUTTONUP | WM_HOTKEY | WM_DISPLAYCHANGE => stop(),
            // Not in the middle of a drag.
            WM_TIMER => {
                if OVER.with_borrow(|over| over.as_ref().is_none_or(|over| over.from.is_none())) {
                    stop();
                }
            }
            WM_PAINT => paint(window),
            // SAFETY: default handling of what this window was sent.
            _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ends_are_in_the_box() {
        let size = |width, height| Measure { width, height };
        assert_eq!(between((10, 10), (10, 10)), (10, 10, size(1, 1)));
        // From any corner to the other, also left of the first screen.
        for (from, to) in [
            ((-5, 20), (338, 183)),
            ((338, 183), (-5, 20)),
            ((338, 20), (-5, 183)),
        ] {
            assert_eq!(between(from, to), (-5, 20, size(344, 164)));
        }
    }

    #[test]
    fn the_sides_stand_around_what_is_measured() {
        let all = sides(
            100,
            50,
            Measure {
                width: 30,
                height: 20,
            },
            2,
        );
        assert_eq!(
            all,
            [
                (98, 48, 34, 2),
                (98, 70, 34, 2),
                (98, 50, 2, 20),
                (130, 50, 2, 20)
            ]
        );
    }

    #[test]
    fn the_words_stay_on_the_screen() {
        let screen = (0, 0, 1000, 800);
        assert_eq!(beside((100, 100), (80, 20), 10, screen), (110, 110));
        assert_eq!(beside((980, 790), (80, 20), 10, screen), (890, 760));
        // A screen left of the first one.
        assert_eq!(
            beside((-1915, 5), (80, 20), 10, (-1920, 0, 0, 800)),
            (-1905, 15)
        );
    }

    #[test]
    fn the_last_one_is_kept_until_it_is_forgotten() {
        let one = Measure {
            width: 3,
            height: 4,
        };
        keep(Some(one));
        assert_eq!(last(), Some(one));
        keep(None);
        assert_eq!(last(), None);
    }
}
