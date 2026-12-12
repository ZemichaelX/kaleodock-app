//! The dock's AppBar registration. While registered, Windows keeps maximised
//! windows out of the band the dock reserves. Dropping the value unregisters it, and
//! Windows also drops the band by itself if our window is destroyed.

use std::cell::Cell;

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

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: u32::try_from(size_of::<APPBARDATA>()).unwrap_or_default(),
        hWnd: hwnd,
        ..Default::default()
    }
}

/// Sends one AppBar message for `hwnd`. Messages that only notify the shell
/// (activate, moved) go through here without needing an `AppBar` value.
pub fn notify(hwnd: HWND, message: Notify) {
    let mut msg = data(hwnd);
    let code = match message {
        Notify::Activated => ABM_ACTIVATE,
        Notify::WindowPosChanged => ABM_WINDOWPOSCHANGED,
    };
    // SAFETY: `msg` is a valid APPBARDATA for the duration of the call.
    unsafe { SHAppBarMessage(code, &raw mut msg) };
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
        let mut msg = data(hwnd);
        msg.uCallbackMessage = callback_message;
        // SAFETY: `msg` is a valid APPBARDATA for the duration of the call.
        let registered = unsafe { SHAppBarMessage(ABM_NEW, &raw mut msg) };
        if registered == 0 {
            return Err(AppBarError::Register);
        }
        Ok(Self {
            hwnd,
            last: Cell::new(None),
        })
    }

    /// Reserves a band `thickness_px` deep on `edge` of `monitor` (0 keeps
    /// the AppBar registered, so we still hear about full-screen apps, but
    /// takes no space) and returns the band Windows granted.
    pub fn reserve(&self, edge: Edge, monitor: Rect, thickness_px: i32) -> Rect {
        let mut msg = data(self.hwnd);
        msg.uEdge = edge_code(edge);
        msg.rc = to_win(proposed_band(monitor, edge, thickness_px));
        // SAFETY: `msg` is valid; QUERYPOS adjusts `msg.rc` in place.
        unsafe { SHAppBarMessage(ABM_QUERYPOS, &raw mut msg) };
        let wanted = fit_band(from_win(msg.rc), edge, thickness_px);
        if let Some((code, sent, granted)) = self.last.get()
            && code == msg.uEdge
            && sent == wanted
        {
            return granted;
        }
        msg.rc = to_win(wanted);
        // SAFETY: as above; SETPOS reserves the (possibly adjusted) `msg.rc`.
        unsafe { SHAppBarMessage(ABM_SETPOS, &raw mut msg) };
        let granted = from_win(msg.rc);
        self.last.set(Some((msg.uEdge, wanted, granted)));
        granted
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
    fn drop(&mut self) {
        let mut msg = data(self.hwnd);
        // SAFETY: `msg` is valid; removing an unknown AppBar is a no-op.
        unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut msg) };
    }
}
