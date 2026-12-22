//! The Island's pointer sensor (`crate::island`). The Island's own window
//! is larger than the Island and lets the pointer through, so a click
//! beside the Island reaches what is under it. The sensor does two jobs in
//! turn:
//!
//! - **Watching**, while the Island's window lets the pointer through: a
//!   window that draws nothing lies over the Island's surface, shaped like
//!   it, and says the moment the pointer arrives, so the Island's window
//!   can take it. It is layered at an opacity of 1 in 255: Windows
//!   hit-tests a layered window by its shape, not by what it shows. It
//!   never takes focus, has no web view, and costs nothing while the
//!   pointer is elsewhere: no hook, no timer.
//! - **Guarding**, while the Island's window takes the pointer: a
//!   low-level mouse hook, there only for that time, sees each move and
//!   press before Windows has chosen a window for it. The moment one is off
//!   the surface, the sensor says so, the Island's window lets the pointer
//!   through, and only then does the event go on, to the window that is
//!   really under it. Nothing of ours ever takes a press beside the
//!   surface, and no press is ever sent again or made up: a double-click,
//!   a drag, a right or a middle click there reach the window behind as
//!   the user made them. None of this needs the Island's page, which may
//!   hang or reload.
//!
//! The hook is the same kind the previews use for the wheel (`wheel.rs`):
//! it runs on the UI thread and passes every event straight on. Should it
//! ever not be there (Windows drops a hook whose thread did not answer in
//! time, or refuses one), the window is the net: while guarding it also
//! lies over the rest of the Island's window, above it, and says when the
//! pointer comes there. A press that reaches that net is not passed on;
//! the log says the net was used.
//!
//! A finger never makes the Island's window take the pointer. A tap on the
//! surface is told as a tap, with its place, and the Island's page does
//! what was tapped; the window stays click-through, so a tap beside the
//! Island always reaches the window behind. (Windows gives a touch to its
//! window before any hook sees it, so letting go in time is not possible
//! for a finger: the window must not be holding on in the first place.)
//!
//! The hook sees every mouse event on the PC while it is in, so nothing
//! from it is ever logged but that it was put in and taken out.
//!
//! Why not `TrackMouseEvent` and `WM_MOUSELEAVE` on the Island's window:
//! the pointer over it belongs to the web view's own windows, in another
//! process, and a leave is only told to the thread that owns the window
//! the pointer was on.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetMessageExtraInfo, HC_ACTION,
    HHOOK, LWA_ALPHA, MSLLHOOKSTRUCT, RegisterClassW, SetLayeredWindowAttributes,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_MOUSEMOVE, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use super::popup;
use crate::appbar::Rect;
use crate::island::Sensor;

/// The pointer is at `at` (screen pixels), on what the sensor watches or,
/// while it guards, off the Island's surface. `pressed`: it came onto the
/// watched surface with a tap or a left click, which the window that takes
/// over will not see. Called on the UI thread; while guarding, from inside
/// the mouse hook, so it must return at once.
pub type OnEnter = fn(at: (i32, i32), pressed: bool);

/// A finger tapped the watched surface at `at` (screen pixels). The
/// Island's window does not take the pointer for it.
pub type OnTap = fn(at: (i32, i32));

/// Whether the mouse message being handled was made by Windows from a
/// finger's touch (not a mouse, and not a pen, which hovers like one).
fn from_touch() -> bool {
    // Windows marks such messages: the top 24 bits say "from touch or
    // pen", and bit 7 says touch.
    const SIGNATURE: isize = 0xFF51_5700;
    const MASK: isize = 0xFFFF_FF00;
    const TOUCH: isize = 0x80;
    // SAFETY: no arguments; reads the current message's extra information.
    let extra = unsafe { GetMessageExtraInfo() }.0;
    extra & MASK == SIGNATURE && extra & TOUCH != 0
}

thread_local! {
    // The window procedure and the hook have no user-data pointer, so
    // their state lives on the thread that made them (the UI thread).
    static ON_ENTER: Cell<Option<OnEnter>> = const { Cell::new(None) };
    static ON_TAP: Cell<Option<OnTap>> = const { Cell::new(None) };
    /// Where the pointer was when the sensor was last armed. Windows sends
    /// a mouse move to a window that appears under a pointer at rest; a
    /// move from that same spot is not the pointer arriving.
    static AT_ARM: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    /// The Island's surface while the sensor guards: empty otherwise.
    static SURFACE: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
}

pub struct PointerSensor {
    hwnd: HWND,
    /// The mouse hook, while guarding.
    hook: Option<HHOOK>,
}

/// The window: the pointer came onto it. Watching, that is the pointer
/// arriving on the surface. Guarding, it is the net: the hook should have
/// said so first.
unsafe extern "system" fn sensor_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let press = matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN);
    let guarding = SURFACE.with_borrow(|surface| !surface.is_empty());
    if (msg == WM_MOUSEMOVE || press) && !guarding && from_touch() {
        // A finger on the surface: told as a tap, and the Island's window
        // takes nothing.
        if msg == WM_LBUTTONDOWN
            && let Some(on_tap) = ON_TAP.get()
        {
            on_tap(popup::pointer());
        }
        return LRESULT(0);
    }
    if msg == WM_MOUSEMOVE || press {
        let here = popup::pointer();
        if (press || AT_ARM.get() != Some(here))
            && let Some(on_enter) = ON_ENTER.get()
        {
            // The move that follows belongs to the window that takes over.
            AT_ARM.set(Some(here));
            if guarding {
                // No place in the log.
                tracing::warn!(
                    press,
                    "island: the guard window caught the pointer; the mouse hook did not"
                );
            }
            // Only a tap or a left click on the surface opens the Island.
            on_enter(here, !guarding && msg == WM_LBUTTONDOWN);
        }
        return LRESULT(0);
    }
    // SAFETY: default handling for every other message; arguments pass
    // through.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// The hook, while guarding: every mouse event before Windows has chosen
/// a window for it. One that is off the surface is told at once, so the
/// Island's window lets the pointer through before the event goes on.
/// Every event is passed on unchanged.
unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == i32::try_from(HC_ACTION).unwrap_or(0)
        && let Some(on_enter) = ON_ENTER.get()
    {
        // SAFETY: for WH_MOUSE_LL with HC_ACTION, `lparam` points to an
        // MSLLHOOKSTRUCT that is valid for the length of the call.
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let at = (info.pt.x, info.pt.y);
        // Decided before the call: telling re-arms the sensor, which
        // changes the surface kept here.
        let off = SURFACE.with_borrow(|surface| {
            !surface.is_empty() && !surface.iter().any(|part| part.contains(at.0, at.1))
        });
        if off {
            on_enter(at, false);
        }
    }
    // SAFETY: every event goes on to the next hook unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

impl PointerSensor {
    /// Makes the sensor, hidden. `on_enter` is called on this thread. One
    /// sensor per thread: a second one would take the first one's calls.
    ///
    /// # Errors
    /// Windows refused the window.
    pub fn create(on_enter: OnEnter, on_tap: OnTap) -> windows::core::Result<Self> {
        // SAFETY: no arguments; the module handle of our own exe.
        let instance = unsafe { GetModuleHandleW(None) }?;
        let class_name = w!("KaleoDockSensor");
        let class = WNDCLASSW {
            lpfnWndProc: Some(sensor_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        // SAFETY: `class` is valid for the call. A second registration
        // fails harmlessly (the class exists), so the result is not needed.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: the class is registered above; all other arguments are
        // plain values. Layered, never activated, no taskbar button.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class_name,
                w!("Kaleo Dock Island pointer"),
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
        let sensor = Self { hwnd, hook: None };
        super::frameless::adopt(hwnd)?;
        // SAFETY: plain values; `hwnd` is ours and layered. 1 in 255: the
        // window takes the pointer and shows nothing.
        unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA) }?;
        ON_ENTER.set(Some(on_enter));
        ON_TAP.set(Some(on_tap));
        Ok(sensor)
    }
}

impl PointerSensor {
    /// Lies over `parts` (screen pixels), above the other windows, the
    /// Island's own included.
    fn cover(&mut self, parts: &[Rect]) {
        let Some(bounds) = parts.iter().copied().reduce(|all, part| all.union(&part)) else {
            popup::hide(self.hwnd);
            return;
        };
        AT_ARM.set(Some(popup::pointer()));
        // Off the screen while it moves and takes its new shape, so its old
        // shape is never under the pointer at the new place. `place` puts
        // it above the other windows.
        popup::hide(self.hwnd);
        if popup::place(self.hwnd, bounds).is_err() {
            return;
        }
        let shape: Vec<Rect> = parts
            .iter()
            .map(|part| part.offset(-bounds.left, -bounds.top))
            .collect();
        popup::clip_parts(self.hwnd, &shape);
        popup::show(self.hwnd);
    }

    /// Puts the hook in. `false`: Windows refused.
    fn hook(&mut self) -> bool {
        // SAFETY: the module of this process; no reference is kept.
        let module = unsafe { GetModuleHandleW(None) }.ok();
        self.hook = module.and_then(|module| {
            // SAFETY: `on_mouse` matches HOOKPROC and lives for the
            // program.
            unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(HINSTANCE(module.0)), 0) }
                .ok()
        });
        self.hook.is_some()
    }

    /// Takes the hook away. Also called from inside the hook's own call,
    /// which Windows allows.
    fn unhook(&mut self) {
        SURFACE.with_borrow_mut(Vec::clear);
        if let Some(hook) = self.hook.take() {
            // SAFETY: `hook` came from SetWindowsHookExW and is removed once.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            tracing::info!("island: hook removed");
        }
    }
}

impl Sensor for PointerSensor {
    fn arm(&mut self, parts: &[Rect]) {
        self.unhook();
        self.cover(parts);
    }

    fn guard(&mut self, surface: &[Rect], around: &[Rect]) {
        SURFACE.with_borrow_mut(|kept| {
            kept.clear();
            kept.extend_from_slice(surface);
        });
        if self.hook.is_none() {
            if self.hook() {
                tracing::info!("island: hook installed");
            } else {
                tracing::warn!("island: no mouse hook; the guard window alone watches");
            }
        }
        // The net, under the hook.
        self.cover(around);
    }

    fn disarm(&mut self) {
        self.unhook();
        popup::hide(self.hwnd);
    }

    fn restore(&mut self) {
        // Windows takes a low-level hook out, without a word, when its
        // thread did not answer in time. While guarding, put a new one in.
        let Some(old) = self.hook.take() else {
            return;
        };
        // SAFETY: `old` came from SetWindowsHookExW; if Windows has taken
        // it out already this fails, which is fine.
        let _ = unsafe { UnhookWindowsHookEx(old) };
        if self.hook() {
            tracing::info!("island: hook put back");
        } else {
            tracing::warn!(
                "island: the mouse hook was not put back; the guard window alone watches"
            );
        }
    }
}

impl Drop for PointerSensor {
    fn drop(&mut self) {
        self.unhook();
        ON_ENTER.set(None);
        ON_TAP.set(None);
        // SAFETY: `self.hwnd` is ours and destroyed once.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
