//! The mouse wheel over a window that never takes focus. Windows sends a
//! wheel turn to the focused window, or with "scroll inactive windows" on
//! to the window under the pointer, and the previews' web view does not
//! reliably act on either while its window is inactive. A low-level mouse
//! hook sees every turn first. It is installed only while the previews are
//! on screen. It looks at wheel turns and, for a caller that asks, where
//! the pointer moves (the web view misses a pointer that jumps out of the
//! dock in one step); everything passes straight on except a turn taken.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, MSLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_MOUSE_LL, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
};

/// A wheel turn at (`x`, `y`) on screen, in pixels: `delta` in Windows'
/// units (120 a notch, positive away from the user or to the right),
/// `horizontal` for a tilt or a sideways swipe. Returns `true` to take the
/// turn, so the window under the pointer doesn't scroll as well.
pub type OnWheel = fn(x: i32, y: i32, delta: i32, horizontal: bool) -> bool;

/// The pointer moved to (`x`, `y`) on screen, in pixels. It must return at
/// once: the pointer waits on the hook.
pub type OnMove = fn(x: i32, y: i32);

thread_local! {
    // The hook callback has no user-data pointer, so its state lives here.
    // Low-level hooks call back on the thread that installed them.
    static ON_WHEEL: Cell<Option<OnWheel>> = const { Cell::new(None) };
    static ON_MOVE: Cell<Option<OnMove>> = const { Cell::new(None) };
}

/// The installed hook. Dropping it removes the hook.
#[derive(Debug)]
pub struct WheelHook {
    hook: HHOOK,
}

impl WheelHook {
    /// Calls `on_wheel` for each wheel turn, and `on_move` for each move,
    /// until dropped. Must be called on a thread with a message loop (the
    /// UI thread), which must keep answering promptly: the pointer waits on
    /// the hook.
    pub fn install(on_wheel: OnWheel, on_move: Option<OnMove>) -> Option<Self> {
        // SAFETY: the module of this process; no reference is kept.
        let module = unsafe { GetModuleHandleW(None) }.ok()?;
        ON_WHEEL.set(Some(on_wheel));
        ON_MOVE.set(on_move);
        // SAFETY: `on_mouse` matches HOOKPROC and lives for the program.
        let hook =
            unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(HINSTANCE(module.0)), 0) };
        let Ok(hook) = hook else {
            ON_WHEEL.set(None);
            ON_MOVE.set(None);
            return None;
        };
        Some(Self { hook })
    }
}

impl Drop for WheelHook {
    fn drop(&mut self) {
        ON_WHEEL.set(None);
        ON_MOVE.set(None);
        // SAFETY: `self.hook` came from SetWindowsHookExW and is removed once.
        let _ = unsafe { UnhookWindowsHookEx(self.hook) };
    }
}

unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = u32::try_from(wparam.0).unwrap_or(0);
    let wheel = message == WM_MOUSEWHEEL || message == WM_MOUSEHWHEEL;
    if code == i32::try_from(HC_ACTION).unwrap_or(0)
        && message == WM_MOUSEMOVE
        && let Some(on_move) = ON_MOVE.get()
    {
        // SAFETY: as below, `lparam` points to a valid MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        on_move(info.pt.x, info.pt.y);
    }
    if code == i32::try_from(HC_ACTION).unwrap_or(0)
        && wheel
        && let Some(on_wheel) = ON_WHEEL.get()
    {
        // SAFETY: for WH_MOUSE_LL with HC_ACTION, `lparam` points to an
        // MSLLHOOKSTRUCT that is valid for the length of the call.
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        // The turn is the signed high word of mouseData.
        let high = u16::try_from(info.mouseData >> 16).unwrap_or(0);
        let delta = i32::from(i16::from_ne_bytes(high.to_ne_bytes()));
        if on_wheel(info.pt.x, info.pt.y, delta, message == WM_MOUSEHWHEEL) {
            return LRESULT(1);
        }
    }
    // SAFETY: every other event goes on to the next hook unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
