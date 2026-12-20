//! The dock's AppBar registration. While registered, Windows keeps maximised
//! windows out of the band the dock reserves. Dropping the value unregisters it, and
//! Windows also drops the band by itself if our window is destroyed.
//!
//! Every AppBar message goes to Explorer and waits for it to answer, so they
//! are sent from the Explorer thread ([`shell_calls`]): a hung Explorer
//! costs the dock at most [`ANSWER_WAIT`], then it goes on with the band it
//! had.

use std::cell::Cell;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_ACTIVATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, ABM_WINDOWPOSCHANGED, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BOTTOM, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use super::monitor::{from_win, to_win};
use super::shell_calls;
use crate::appbar::{Edge, Rect, fit_band, proposed_band};

#[derive(Debug, thiserror::Error)]
pub enum AppBarError {
    #[error("Windows refused the AppBar registration")]
    Register,
    #[error("could not move the dock window")]
    Move(#[source] windows::core::Error),
}

fn edge_code(edge: Edge) -> u32 {
    match edge {
        Edge::Bottom => ABE_BOTTOM,
        Edge::Top => ABE_TOP,
        Edge::Left => ABE_LEFT,
        Edge::Right => ABE_RIGHT,
    }
}

/// The longest the UI waits for Explorer to answer an AppBar message.
pub const ANSWER_WAIT: Duration = Duration::from_millis(500);

/// A window handle that can go to the Explorer thread. Window handles are
/// global: any thread may name our window to Explorer.
#[derive(Clone, Copy)]
struct Window(isize);

impl Window {
    fn of(hwnd: HWND) -> Self {
        Self(hwnd.0 as isize)
    }

    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut core::ffi::c_void)
    }
}

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: u32::try_from(size_of::<APPBARDATA>()).unwrap_or_default(),
        hWnd: hwnd,
        ..Default::default()
    }
}

/// Tells the shell our window was activated or moved, from the Explorer
/// thread, without waiting. Several of one kind queued at once go as one:
/// only the window's latest state matters to Explorer.
pub fn notify(hwnd: HWND, message: Notify) {
    static ACTIVATED: AtomicBool = AtomicBool::new(false);
    static MOVED: AtomicBool = AtomicBool::new(false);
    let (code, pending, what) = match message {
        Notify::Activated => (
            ABM_ACTIVATE,
            &ACTIVATED,
            "tell Explorer the dock was activated",
        ),
        Notify::WindowPosChanged => (ABM_WINDOWPOSCHANGED, &MOVED, "tell Explorer the dock moved"),
    };
    let window = Window::of(hwnd);
    shell_calls::send_once(pending, what, move || {
        let mut msg = data(window.hwnd());
        // SAFETY: `msg` is a valid APPBARDATA for the duration of the call.
        unsafe { SHAppBarMessage(code, &raw mut msg) };
    });
}

#[derive(Debug, Clone, Copy)]
pub enum Notify {
    Activated,
    WindowPosChanged,
}

#[derive(Debug)]
pub struct AppBar {
    hwnd: HWND,
    /// The band last sent with `ABM_SETPOS` and what Windows granted. Every
    /// `ABM_SETPOS` makes the shell tell AppBars their position changed,
    /// so sending an unchanged band again would answer our own echo forever.
    last: Cell<Option<(u32, Rect, Rect)>>,
}

impl AppBar {
    /// Registers `hwnd` as an AppBar. Shell notifications arrive at the
    /// window as `callback_message`.
    pub fn register(hwnd: HWND, callback_message: u32) -> Result<Self, AppBarError> {
        let window = Window::of(hwnd);
        let registered = shell_calls::call(
            "register the dock with Explorer",
            ANSWER_WAIT,
            move || {
                let mut msg = data(window.hwnd());
                // A registration that answered too late to be waited for
                // may stand: it goes first, or Explorer refuses this one.
                // SAFETY: `msg` is a valid APPBARDATA; removing an unknown
                // AppBar is a no-op.
                unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut msg) };
                msg.uCallbackMessage = callback_message;
                // SAFETY: as above.
                unsafe { SHAppBarMessage(ABM_NEW, &raw mut msg) }
            },
            drop,
        );
        if registered.unwrap_or(0) == 0 {
            return Err(AppBarError::Register);
        }
        Ok(Self {
            hwnd,
            last: Cell::new(None),
        })
    }

    /// Reserves a band `thickness_px` deep on `edge` of `monitor` (0 keeps
    /// the AppBar registered, so we still hear about full-screen apps, but
    /// takes no space) and returns the band Windows granted. If Explorer
    /// doesn't answer in time, the band it granted last (or, before it ever
    /// answered, the band asked for).
    pub fn reserve(&self, edge: Edge, monitor: Rect, thickness_px: i32) -> Rect {
        let window = Window::of(self.hwnd);
        let last = self.last.get();
        let code = edge_code(edge);
        let proposed = proposed_band(monitor, edge, thickness_px);
        let answer = shell_calls::call(
            "reserve the dock band",
            ANSWER_WAIT,
            move || {
                let mut msg = data(window.hwnd());
                msg.uEdge = code;
                msg.rc = to_win(proposed);
                // SAFETY: `msg` is valid; QUERYPOS adjusts `msg.rc` in place.
                unsafe { SHAppBarMessage(ABM_QUERYPOS, &raw mut msg) };
                let wanted = fit_band(from_win(msg.rc), edge, thickness_px);
                if let Some((last_code, sent, granted)) = last
                    && last_code == code
                    && sent == wanted
                {
                    return (code, wanted, granted);
                }
                msg.rc = to_win(wanted);
                // SAFETY: as above; SETPOS reserves the (possibly adjusted)
                // `msg.rc`.
                unsafe { SHAppBarMessage(ABM_SETPOS, &raw mut msg) };
                (code, wanted, from_win(msg.rc))
            },
            drop,
        );
        match answer {
            Some(answer) => {
                self.last.set(Some(answer));
                answer.2
            }
            None => last.map_or_else(|| fit_band(proposed, edge, thickness_px), |last| last.2),
        }
    }

    /// Moves the dock window to `rect`, above other windows.
    pub fn move_window(&self, rect: Rect) -> Result<(), AppBarError> {
        // SAFETY: `self.hwnd` is our live dock window; values only otherwise.
        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_NOACTIVATE,
            )
        }
        .map_err(AppBarError::Move)
    }

    /// Moves and sizes the dock window to `rect` where it is in the
    /// z-order, so a menu opened over it stays on top.
    pub fn resize_window(&self, rect: Rect) -> Result<(), AppBarError> {
        // SAFETY: `self.hwnd` is our live dock window; values only otherwise.
        unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                rect.left,
                rect.top,
                rect.width(),
                rect.height(),
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        }
        .map_err(AppBarError::Move)
    }

    /// Shows the dock without taking focus from the app the user is in.
    pub fn show(&self) {
        // SAFETY: `self.hwnd` is our live dock window. The return value is
        // the previous visibility, not an error.
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
    }

    /// Steps the dock behind a full-screen app or game, and back on top when
    /// it closes, as the Windows taskbar does.
    pub fn set_topmost(&self, topmost: bool) {
        let after = if topmost { HWND_TOPMOST } else { HWND_BOTTOM };
        // SAFETY: `self.hwnd` is our live dock window; the flags keep its
        // size and position.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(after),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            )
        };
    }
}

impl Drop for AppBar {
    /// Gives the band back, without waiting: if the app ends first, Windows
    /// drops the band with the window.
    fn drop(&mut self) {
        let window = Window::of(self.hwnd);
        shell_calls::send("give the dock band back", move || {
            let mut msg = data(window.hwnd());
            // SAFETY: `msg` is valid; removing an unknown AppBar is a no-op.
            unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut msg) };
        });
    }
}
