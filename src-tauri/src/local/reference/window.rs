//! The picture on the screen: a window of its own with nothing but the
//! picture in it. It never takes the keyboard's focus. Dragged in the
//! middle it moves, by a corner it gets larger or smaller. While it is
//! hidden there is no window, no thread and no picture in memory.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};

use tauri::AppHandle;
use tracing::{info, warn};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromRect, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GetCursorPos,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, IDC_SIZEALL,
    IDC_SIZENESW, IDC_SIZENWSE, LoadCursorW, MA_NOACTIVATE, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetCursor, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WM_APP, WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use super::picture::Picture;
use super::{Corner, Place, Reference, change, corner, current, first_place, reachable, resized};
use crate::local::com::Com;

/// `current()` changed: look again.
const LOOK: u32 = WM_APP + 1;

/// The window's handle while there is one.
static WINDOW: Mutex<Option<isize>> = Mutex::new(None);

/// What there is to show, if anything.
fn to_show() -> Option<(PathBuf, Reference)> {
    let now = current().filter(|now| now.shown)?;
    Some((now.path.clone()?, now))
}

/// Makes the screen show what `current()` says.
pub fn follow(app: &AppHandle) {
    let mut window = WINDOW.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(handle) = *window {
        // SAFETY: plain values. It is ours: it only goes under this lock.
        let told = unsafe {
            PostMessageW(
                Some(HWND(std::ptr::with_exposed_provenance_mut(
                    handle.cast_unsigned(),
                ))),
                LOOK,
                WPARAM(0),
                LPARAM(0),
            )
        };
        if let Err(err) = told {
            warn!(%err, "reference image: its window doesn't listen");
        }
        return;
    }
    if to_show().is_none() {
        return;
    }
    let (ready, started) = mpsc::channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("reference".into())
        .spawn(move || run(app, &ready));
    if let Err(err) = spawned {
        warn!(%err, "reference image: no thread");
        return;
    }
    *window = started.recv().ok();
}

/// A drag: the corner in hand (none moves all of it), and where it began.
struct Drag {
    corner: Option<Corner>,
    from: (i32, i32),
    was: Place,
}

struct Shown {
    app: AppHandle,
    path: PathBuf,
    picture: Picture,
    place: Place,
    /// The size its pixels were last sent in.
    drawn: Option<(i32, i32)>,
    opacity: u8,
    drag: Option<Drag>,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

fn run(app: AppHandle, ready: &mpsc::Sender<isize>) {
    let _com = Com::enter();
    let window = match make() {
        Ok(window) => window,
        Err(err) => {
            warn!(%err, "reference image: no window");
            return;
        }
    };
    let _ = ready.send(window.0.expose_provenance().cast_signed());
    info!("reference image: shown");
    if look(window, Some(app)) {
        let mut message = MSG::default();
        // SAFETY: a local to fill; 0 is the end and -1 an error.
        while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
            // SAFETY: the message just filled.
            unsafe { DispatchMessageW(&raw const message) };
        }
    }
    let app = SHOWN.take().map(|shown| shown.app);
    *WINDOW.lock().unwrap_or_else(PoisonError::into_inner) = None;
    // SAFETY: made on this thread, and nobody has its handle any more.
    let _ = unsafe { DestroyWindow(window) };
    info!("reference image: hidden");
    // It may be wanted again since the last look.
    if let Some(app) = app {
        follow(&app);
    }
}

fn make() -> windows::core::Result<HWND> {
    // SAFETY: our own module.
    let module = unsafe { GetModuleHandleW(None) }?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: module.into(),
        lpszClassName: w!("KaleoReference"),
        ..Default::default()
    };
    // SAFETY: valid for the call; the second time it is there already.
    unsafe { RegisterClassW(&raw const class) };
    // SAFETY: the class registered above; plain values.
    unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("KaleoReference"),
            w!("Kaleo Dock reference image"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
}

/// Brings the window in line with `current()`. False once it should go.
fn look(window: HWND, app: Option<AppHandle>) -> bool {
    let Some((path, now)) = to_show() else {
        return false;
    };
    let mut shown = SHOWN.take();
    let new = shown.as_ref().is_none_or(|shown| shown.path != path);
    if new {
        let Some(app) = shown.map(|shown| shown.app).or(app) else {
            return false;
        };
        match Picture::read(&path) {
            Ok(picture) => {
                shown = Some(Shown {
                    app,
                    path,
                    place: placed(&now, (picture.width, picture.height)),
                    picture,
                    drawn: None,
                    opacity: now.opacity,
                    drag: None,
                });
            }
            Err(err) => {
                // Moved or deleted: the widget says so.
                info!(%err, "reference image: it can't be read any more");
                change(|now| now.shown = false);
                crate::ipc::reference_changed(&app);
                return false;
            }
        }
    }
    let Some(mut shown) = shown else {
        return false;
    };
    if shown.drag.is_none() {
        shown.place = placed(&now, (shown.picture.width, shown.picture.height));
    }
    shown.opacity = now.opacity;
    if let Err(err) = draw(window, &mut shown) {
        warn!(%err, "reference image: not drawn");
    }
    SHOWN.set(Some(shown));
    style(window, &now);
    true
}

/// Where it stands: where the user left it, or at its first place.
fn placed(now: &Reference, picture: (i32, i32)) -> Place {
    let Some(place) = now.place else {
        return first_place(picture, free(None));
    };
    // The file may have another picture in it since.
    let high = i64::from(place.width) * i64::from(picture.1) / i64::from(picture.0.max(1));
    let place = Place {
        height: i32::try_from(high.max(1)).unwrap_or(place.height),
        ..place
    };
    reachable(place, &[free(Some(place))])
}

/// The part without a taskbar of the screen nearest to a place, or of the
/// one the pointer is on.
fn free(near: Option<Place>) -> Place {
    let monitor = if let Some(place) = near {
        let place = RECT {
            left: place.left,
            top: place.top,
            right: place.left + place.width,
            bottom: place.top + place.height,
        };
        // SAFETY: a local that outlives the call.
        unsafe { MonitorFromRect(&raw const place, MONITOR_DEFAULTTONEAREST) }
    } else {
        let at = pointer();
        // SAFETY: a plain point.
        unsafe { MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST) }
    };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: a local to fill that says its own size.
    let _ = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
    let work = info.rcWork;
    Place {
        left: work.left,
        top: work.top,
        width: (work.right - work.left).max(1),
        height: (work.bottom - work.top).max(1),
    }
}

fn pointer() -> (i32, i32) {
    let mut at = POINT::default();
    // SAFETY: a local to fill.
    let _ = unsafe { GetCursorPos(&raw mut at) };
    (at.x, at.y)
}

/// Above the others or among them, and whether the mouse goes through it.
fn style(window: HWND, now: &Reference) {
    // SAFETY: our own window.
    let old = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    let through = isize::try_from(WS_EX_TRANSPARENT.0).unwrap_or(0x20);
    let new = if now.through {
        old | through
    } else {
        old & !through
    };
    if new != old {
        // SAFETY: our own window; one of its own bits.
        unsafe { SetWindowLongPtrW(window, GWL_EXSTYLE, new) };
    }
    let on_top = old & 0x8 != 0;
    if now.top != on_top {
        // SAFETY: our own window; it stays unfocused.
        let _ = unsafe {
            SetWindowPos(
                window,
                Some(if now.top {
                    HWND_TOPMOST
                } else {
                    HWND_NOTOPMOST
                }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }
    // SAFETY: our own window; it stays unfocused.
    let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
}

/// Sends its pixels if its size changed, and its place and opacity.
fn draw(window: HWND, shown: &mut Shown) -> windows::core::Result<()> {
    let (width, height) = (shown.place.width, shown.place.height);
    let blend = BLENDFUNCTION {
        BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or_default(),
        SourceConstantAlpha: u8::try_from(u32::from(shown.opacity.min(100)) * 255 / 100)
            .unwrap_or(255),
        AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
        ..Default::default()
    };
    let at = POINT {
        x: shown.place.left,
        y: shown.place.top,
    };
    if shown.drawn == Some((width, height)) {
        // Windows still has the pixels.
        // SAFETY: locals that outlive the call.
        return unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&raw const at),
                None,
                None,
                None,
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        };
    }
    let layout = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
            biWidth: width,
            // Less than nothing: the first line is the top one.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: a layout that outlives the call and a local for the pixels.
    let bitmap = unsafe {
        CreateDIBSection(
            None,
            &raw const layout,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        )
    }?;
    let length = usize::try_from(i64::from(width) * i64::from(height) * 4).unwrap_or(0);
    // SAFETY: Windows made exactly so many bytes, and only we have them.
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), length) };
    let filled = shown.picture.at(width, height, pixels);
    // SAFETY: takes no window: a context of its own.
    let dc = unsafe { CreateCompatibleDC(None) };
    // SAFETY: both made above.
    let old = unsafe { SelectObject(dc, bitmap.into()) };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let start = POINT::default();
    let sent = filled.and_then(|()| {
        // SAFETY: locals that outlive the call; the context holds a
        // premultiplied bitmap of exactly `size`.
        unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&raw const at),
                Some(&raw const size),
                Some(dc),
                Some(&raw const start),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
    });
    // SAFETY: what was there before.
    unsafe { SelectObject(dc, old) };
    // SAFETY: made above; nobody uses it now.
    let _ = unsafe { DeleteDC(dc) };
    // SAFETY: as above. Windows has its own copy of the pixels.
    let _ = unsafe { DeleteObject(bitmap.into()) };
    if sent.is_ok() {
        shown.drawn = Some((width, height));
    }
    sent
}

/// Does something with what is shown, if anything is.
fn with<T>(act: impl FnOnce(&mut Shown) -> T) -> Option<T> {
    SHOWN.with_borrow_mut(|shown| shown.as_mut().map(act))
}

/// The corner under the pointer.
fn corner_under(shown: &Shown) -> Option<Corner> {
    let at = pointer();
    // SAFETY: takes no arguments.
    let dpi = i32::try_from(unsafe { GetDpiForSystem() }).unwrap_or(96);
    corner(
        shown.place,
        (at.0 - shown.place.left, at.1 - shown.place.top),
        20 * dpi / 96,
    )
}

fn drag(window: HWND) {
    let at = pointer();
    // SAFETY: plain values.
    let wide = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    // SAFETY: as above.
    let high = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    with(|shown| {
        let Some(drag) = &shown.drag else { return };
        let moved = (at.0 - drag.from.0, at.1 - drag.from.1);
        shown.place = match drag.corner {
            Some(corner) => resized(drag.was, corner, moved, (wide, high)),
            None => Place {
                left: drag.was.left + moved.0,
                top: drag.was.top + moved.1,
                ..drag.was
            },
        };
        if let Err(err) = draw(window, shown) {
            warn!(%err, "reference image: not drawn");
        }
    });
}

/// The button came up: that is its place from now on.
fn dropped() {
    if let Some(Some(place)) = with(|shown| shown.drag.take().map(|_| shown.place)) {
        change(|now| now.place = Some(place));
    }
}

unsafe extern "system" fn proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return LRESULT(isize::try_from(MA_NOACTIVATE).unwrap_or(3)),
        LOOK | WM_DISPLAYCHANGE => {
            if !look(window, None) {
                // SAFETY: ends this thread's own loop.
                unsafe { PostQuitMessage(0) };
            }
        }
        WM_LBUTTONDOWN => {
            // SAFETY: our own window; let go at the button's end.
            unsafe { SetCapture(window) };
            with(|shown| {
                shown.drag = Some(Drag {
                    corner: corner_under(shown),
                    from: pointer(),
                    was: shown.place,
                });
            });
        }
        WM_MOUSEMOVE => drag(window),
        WM_LBUTTONUP => {
            // SAFETY: takes no arguments.
            let _ = unsafe { ReleaseCapture() };
        }
        // However the drag ended.
        WM_CAPTURECHANGED => dropped(),
        WM_SETCURSOR => {
            let shape = match with(|shown| corner_under(shown)).flatten() {
                Some((right, down)) if right == down => IDC_SIZENWSE,
                Some(_) => IDC_SIZENESW,
                None => IDC_SIZEALL,
            };
            // SAFETY: a system cursor.
            if let Ok(cursor) = unsafe { LoadCursorW(None, shape) } {
                // SAFETY: as above.
                unsafe { SetCursor(Some(cursor)) };
            }
            return LRESULT(1);
        }
        // SAFETY: default handling of what this window was sent.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
