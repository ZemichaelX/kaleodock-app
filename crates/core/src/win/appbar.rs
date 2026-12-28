//! The dock's AppBar registration. While registered, Windows keeps maximised
//! windows out of the band the dock reserves. Dropping the value unregisters it, and
//! Windows also drops the band by itself if our window is destroyed.
//!
//! Every AppBar message goes to Explorer and waits for it to answer, so they
//! are sent from the Explorer thread ([`shell_calls`]), and the UI thread
//! never waits for one: it places the dock by the band it asked for (or the
//! one Explorer granted that same request before), and Explorer's answer,
//! when it comes, is posted to the dock window ([`ShellEvent::BandAnswered`])
//! with how long Explorer took.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tracing::{debug, info, warn};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_ACTIVATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, ABM_WINDOWPOSCHANGED, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow,
};

use super::monitor::{from_win, to_win};
use super::on_top;
use super::shell_calls;
use super::shell_window::{self, ShellEvent};
use crate::appbar::{BandSend, Edge, Rect, fit_band, proposed_band};
use crate::on_top::Standing;

#[derive(Debug, thiserror::Error)]
pub enum AppBarError {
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

fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// On the Explorer thread: asks for the newest band requested and, if the
/// answer changes where the dock goes, tells the dock window. Every
/// `ABM_SETPOS` makes the shell tell AppBars their position changed, so an
/// unchanged band isn't sent again ([`BandSend`]), but where its room was lost.
fn ask_explorer(shared: &Shared, window: Window) {
    let Some(request) = shared
        .request
        .lock()
        .ok()
        .and_then(|mut request| request.take())
    else {
        return;
    };
    let last = shared.granted.lock().ok().and_then(|granted| *granted);
    let room_lost = shared.lost.swap(false, Ordering::SeqCst);
    let started = Instant::now();
    let mut msg = data(window.hwnd());
    msg.uEdge = request.code;
    msg.rc = to_win(request.asked);
    // SAFETY: `msg` is valid; QUERYPOS adjusts `msg.rc` in place.
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &raw mut msg) };
    let wanted = fit_band(from_win(msg.rc), request.edge, request.thickness_px);
    let same = last.filter(|last| last.code == request.code && last.sent == wanted);
    let send = BandSend::of(same.is_some(), room_lost);
    let answer = if let (Some(last), BandSend::Nothing) = (same, send) {
        Granted {
            asked: request.asked,
            ..last
        }
    } else {
        if send == BandSend::DeeperThenBand {
            msg.rc = to_win(fit_band(wanted, request.edge, request.thickness_px + 1));
            // SAFETY: as above.
            unsafe { SHAppBarMessage(ABM_SETPOS, &raw mut msg) };
        }
        msg.rc = to_win(wanted);
        // SAFETY: as above; SETPOS reserves the (possibly adjusted) `msg.rc`.
        unsafe { SHAppBarMessage(ABM_SETPOS, &raw mut msg) };
        Granted {
            code: request.code,
            asked: request.asked,
            sent: wanted,
            band: from_win(msg.rc),
        }
    };
    let explorer_ms = millis(started);
    if let Ok(mut granted) = shared.granted.lock() {
        *granted = Some(answer);
    }
    if Some(answer) == last {
        debug!(
            explorer_ms,
            ?send,
            "dock band: Explorer answered, unchanged"
        );
        return;
    }
    info!(explorer_ms, granted = ?answer.band, "dock band: Explorer answered");
    shell_window::post(window.hwnd(), ShellEvent::BandAnswered);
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

/// A band Explorer granted: for which edge and which band asked for, the
/// band sent with `ABM_SETPOS` and the band Windows gave (`band`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Granted {
    code: u32,
    asked: Rect,
    sent: Rect,
    band: Rect,
}

/// The latest band asked for. Requests made while Explorer is busy are
/// answered as one: only the newest counts.
#[derive(Debug, Clone, Copy)]
struct Request {
    code: u32,
    edge: Edge,
    asked: Rect,
    thickness_px: i32,
}

/// What the UI thread and the Explorer thread share.
#[derive(Debug, Default)]
struct Shared {
    granted: Mutex<Option<Granted>>,
    request: Mutex<Option<Request>>,
    /// A request is queued on the Explorer thread and hasn't started.
    queued: AtomicBool,
    /// Windows gave the granted band's room away: the next request sends it
    /// again.
    lost: AtomicBool,
}

#[derive(Debug)]
pub struct AppBar {
    hwnd: HWND,
    shared: Arc<Shared>,
}

impl AppBar {
    /// Registers `hwnd` as an AppBar, without waiting for Explorer. Shell
    /// notifications arrive at the window as `callback_message`. A refusal
    /// is logged; the band requests that follow it are then ignored by
    /// Explorer, and the dock floats.
    #[must_use]
    pub fn register(hwnd: HWND, callback_message: u32) -> Self {
        let window = Window::of(hwnd);
        shell_calls::send("register the dock with Explorer", move || {
            let started = Instant::now();
            let mut msg = data(window.hwnd());
            // A registration from before (a copy that ended, or Explorer
            // restarted) may stand: it goes first, or Explorer refuses this
            // one.
            // SAFETY: `msg` is a valid APPBARDATA; removing an unknown
            // AppBar is a no-op.
            unsafe { SHAppBarMessage(ABM_REMOVE, &raw mut msg) };
            msg.uCallbackMessage = callback_message;
            // SAFETY: as above.
            let registered = unsafe { SHAppBarMessage(ABM_NEW, &raw mut msg) };
            let explorer_ms = millis(started);
            if registered == 0 {
                warn!(
                    explorer_ms,
                    "Explorer refused the dock's AppBar registration"
                );
            } else {
                info!(explorer_ms, "dock: registered with Explorer");
            }
        });
        Self {
            hwnd,
            shared: Arc::default(),
        }
    }

    /// Asks Explorer for a band `thickness_px` deep on `edge` of `monitor`
    /// (0 keeps the AppBar registered, so we still hear about full-screen
    /// apps, but takes no space), without waiting. Returns the band to place
    /// the dock by now: the one Explorer granted this same request before,
    /// or else the band asked for. If Explorer grants another, the dock is
    /// told ([`ShellEvent::BandAnswered`]) and reads it with [`Self::granted`].
    pub fn reserve(&self, edge: Edge, monitor: Rect, thickness_px: i32) -> Rect {
        let code = edge_code(edge);
        let asked = proposed_band(monitor, edge, thickness_px);
        if let Ok(mut request) = self.shared.request.lock() {
            *request = Some(Request {
                code,
                edge,
                asked,
                thickness_px,
            });
        }
        if !self.shared.queued.swap(true, Ordering::SeqCst) {
            let (shared, window) = (Arc::clone(&self.shared), Window::of(self.hwnd));
            shell_calls::send("reserve the dock band", move || {
                shared.queued.store(false, Ordering::SeqCst);
                ask_explorer(&shared, window);
            });
        }
        self.granted(edge, monitor, thickness_px)
    }

    /// The band to place the dock by for this request, without asking
    /// Explorer: the one it granted the same request last, or else the band
    /// asked for, fitted.
    #[must_use]
    pub fn granted(&self, edge: Edge, monitor: Rect, thickness_px: i32) -> Rect {
        let code = edge_code(edge);
        let asked = proposed_band(monitor, edge, thickness_px);
        let granted = self.shared.granted.lock().ok().and_then(|granted| *granted);
        match granted {
            Some(granted) if granted.code == code && granted.asked == asked => granted.band,
            _ => fit_band(asked, edge, thickness_px),
        }
    }

    /// The band Explorer granted for this request, or none while it hasn't
    /// answered it.
    #[must_use]
    pub fn answered(&self, edge: Edge, monitor: Rect, thickness_px: i32) -> Option<Rect> {
        let asked = proposed_band(monitor, edge, thickness_px);
        let granted = self.shared.granted.lock().ok().and_then(|granted| *granted);
        granted
            .filter(|granted| granted.code == edge_code(edge) && granted.asked == asked)
            .map(|granted| granted.band)
    }

    /// As [`Self::reserve`], where Windows gave the room of the granted band
    /// away: it is sent again although it is the same.
    pub fn reserve_again(&self, edge: Edge, monitor: Rect, thickness_px: i32) {
        self.shared.lost.store(true, Ordering::SeqCst);
        self.reserve(edge, monitor, thickness_px);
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

    /// Where the dock window stands now, read from Windows.
    #[must_use]
    pub fn stands(&self) -> Option<Rect> {
        let mut rect = RECT::default();
        // SAFETY: `self.hwnd` is our live dock window; `rect` outlives the call.
        unsafe { GetWindowRect(self.hwnd, &raw mut rect) }.ok()?;
        Some(from_win(rect))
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

    /// Steps the dock behind a full-screen app or game, as the Windows
    /// taskbar does.
    ///
    /// # Errors
    /// Windows refused.
    pub fn step_back(&self) -> Result<(), AppBarError> {
        put(self.hwnd, HWND_BOTTOM)
    }

    /// Puts the dock on top of the topmost windows. Kaleo's own windows
    /// that lay over it (an open menu, a panel, a preview) stay over it, in
    /// their order; `shadow`, the dock's own, is the caller's to put back
    /// below it. Windows can say yes and leave the dock where it was
    /// (KD-405): [`Self::standing`] reads what came of it.
    ///
    /// # Errors
    /// Windows refused.
    pub fn raise(&self, shadow: Option<HWND>) -> Result<(), AppBarError> {
        self.raise_from(shadow, false)
    }

    /// As [`Self::raise`], from outside the topmost windows: a window that
    /// Windows takes for a topmost one already, but that lies among the
    /// plain ones, isn't moved by asking for the same again.
    ///
    /// # Errors
    /// Windows refused.
    pub fn raise_anew(&self, shadow: Option<HWND>) -> Result<(), AppBarError> {
        self.raise_from(shadow, true)
    }

    fn raise_from(&self, shadow: Option<HWND>, anew: bool) -> Result<(), AppBarError> {
        let over = on_top::own_windows_over(self.hwnd, shadow);
        if anew {
            put(self.hwnd, HWND_NOTOPMOST)?;
        }
        put(self.hwnd, HWND_TOPMOST)?;
        for popup in over {
            // One that has just closed only fails.
            let _ = put(popup, HWND_TOPMOST);
        }
        Ok(())
    }

    /// How the dock stands among the windows now, read from Windows.
    #[must_use]
    pub fn standing(&self) -> Standing {
        on_top::standing(self.hwnd)
    }
}

/// Moves `hwnd` (ours) to `after` in Windows' order, and nothing else.
fn put(hwnd: HWND, after: HWND) -> Result<(), AppBarError> {
    // SAFETY: a window of our own; the flags keep its size and position.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        )
    }
    .map_err(AppBarError::Move)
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
