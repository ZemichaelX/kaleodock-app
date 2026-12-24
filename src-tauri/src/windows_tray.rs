//! The "Windows taskbar" tile, where the dock can't show other apps' tray
//! icons: a Windows whose tray is neither Windows 11's nor Windows 10's,
//! which the mirror says after its tries (`tray_icons::none_found`). It
//! began as Windows 10's stand-in, before its tray was mirrored, and stays
//! as the net under the mirror. With the taskbar hidden, an app that
//! lives only in the tray could not be reached at all: the pointer on the
//! tile holds the Windows taskbar up, for as long as it is on the tile or
//! the taskbar or a menu is open there ([`kaleo_core::taskbar_hold`]).
//! Enter or a tap on the tile brings it up too, for three seconds or
//! until the pointer or the keyboard is there (KD-177).
//! Looks run only while the taskbar is held up; nothing runs otherwise.

use std::cell::Cell;
use std::time::Instant;

use kaleo_core::taskbar_hold::{Hold, Kept, LOOK_EVERY, Look};
use kaleo_core::win::rehide;
use tauri::{AppHandle, Runtime};
use tracing::{info, warn};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE, GUITHREADINFO,
    GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetWindowRect, IsWindowVisible, KillTimer,
    SetTimer,
};
use windows::core::w;

thread_local! {
    // The dock's UI thread: its thread timer calls back there.
    static HOLD: Cell<Hold> = Cell::new(Hold::default());
    static TIMER: Cell<usize> = const { Cell::new(0) };
    /// Enter on the tile handed the taskbar the keyboard, and Esc is held
    /// to let it go again: a keyboard has no other way out of the taskbar.
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
    /// Where the pointer was when the keyboard's hold ended. The taskbar
    /// hides from over the tile then, and Windows tells the tile under a
    /// resting pointer that the pointer came onto it: that is no hover,
    /// and must not bring the taskbar straight back.
    static RESTED_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

fn pointer_at() -> Option<(i32, i32)> {
    let mut at = POINT::default();
    // SAFETY: `at` is a valid out-pointer for the call.
    unsafe { GetCursorPos(&raw mut at) }
        .is_ok()
        .then_some((at.x, at.y))
}

/// Whether the dock shows the tile: the mirror found no tray it can watch
/// on this Windows after every try (`tray_icons::none_found`), or the
/// bench asks for it. Both Windows 11's and Windows 10's tray are
/// mirrored, so this is the net under them, for a Windows whose tray is
/// neither.
pub fn needed() -> bool {
    #[cfg(feature = "bench")]
    if crate::bench::windows_tray() {
        return true;
    }
    crate::tray_icons::none_found()
}

/// The pointer came onto the tile (`on`) or left it.
pub fn pointer<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let done = app.run_on_main_thread(move || if on { entered() } else { left() });
    if let Err(err) = done {
        warn!(%err, "windows taskbar tile: the dock's thread didn't take it");
    }
}

fn entered() {
    // The pointer has not moved since the keyboard's hold ended: it was
    // the taskbar going from over the tile, not a hover.
    if let Some(rested) = RESTED_AT.take()
        && pointer_at() == Some(rested)
    {
        RESTED_AT.set(Some(rested));
        return;
    }
    let mut hold = HOLD.get();
    let show = hold.entered();
    stop_looking();
    if show && !rehide::hold(true) {
        // The taskbar isn't kept hidden now (it shows anyway): no hold.
        hold.drop_now();
    } else if show {
        info!("windows taskbar tile: the taskbar is held up");
    }
    HOLD.set(hold);
}

fn left() {
    // It really left: the next time on the tile is a hover again.
    RESTED_AT.set(None);
    let mut hold = HOLD.get();
    let look = hold.left(Instant::now());
    HOLD.set(hold);
    if look {
        start_looking();
    }
}

/// Enter (`keyboard`) or a tap or click on the tile.
pub fn open<R: Runtime>(app: &AppHandle<R>, keyboard: bool) {
    let done = app.run_on_main_thread(move || opened(keyboard));
    if let Err(err) = done {
        warn!(%err, "windows taskbar tile: the dock's thread didn't take it");
    }
}

fn opened(keyboard: bool) {
    let mut hold = HOLD.get();
    let (show, look) = hold.opened(Instant::now());
    if show && !rehide::hold(true) {
        // The taskbar isn't kept hidden now (it shows anyway): no hold.
        hold.drop_now();
        HOLD.set(hold);
        return;
    }
    if show {
        info!(keyboard, "windows taskbar tile: the taskbar is held up");
    }
    HOLD.set(hold);
    if look {
        start_looking();
    }
    // Whoever pressed Enter has no pointer to go there with: the taskbar
    // gets the keyboard, and keeps itself up while it has it (`kept`). Esc
    // lets it go again and brings the keyboard back to the dock.
    if keyboard && let Some(taskbar) = rehide::taskbar() {
        if kaleo_core::win::popup::take_foreground(taskbar) {
            // The keyboard's hold from now on: only the keyboard in the
            // taskbar keeps it, whatever the pointer does, so it is looked
            // after even with the pointer resting on the tile.
            let mut hold = HOLD.get();
            hold.keyboard_took_it(Instant::now());
            HOLD.set(hold);
            KEYBOARD.set(true);
            crate::dock::tile_escape(true);
            start_looking();
        } else {
            warn!("windows taskbar tile: Windows kept the keyboard off the taskbar");
        }
    }
}

/// Esc, while Enter on the tile has the taskbar up with the keyboard in it:
/// the taskbar hides again and the dock has the keyboard back, where it
/// was before Enter. False when the tile holds no Esc (it is a drag's).
/// `dock` is the dock's window: this is called from inside the dock's own
/// handling, where it can't be asked for again. Main thread.
pub fn escape(dock: HWND) -> bool {
    if !KEYBOARD.get() {
        return false;
    }
    if menu_open() {
        // A tray icon's own menu is open: this Esc is the menu's. The dock
        // gave Esc back before it called here, so the press sent on now
        // reaches the menu; the next look takes Esc again once no menu is
        // open (`look_now`).
        info!("windows taskbar tile: Esc goes to the open menu, the taskbar stays");
        send_escape();
        return true;
    }
    info!("windows taskbar tile: Esc, the keyboard goes back to the dock");
    release();
    if !kaleo_core::win::popup::take_foreground(dock) {
        warn!("windows taskbar tile: Windows kept the keyboard off the dock");
    }
    true
}

fn start_looking() {
    if TIMER.get() != 0 {
        return;
    }
    let ms = u32::try_from(LOOK_EVERY.as_millis()).unwrap_or(200);
    // SAFETY: a thread timer (no window) on this UI thread; `look_now`
    // matches TIMERPROC and lives for the program.
    let timer = unsafe { SetTimer(None, 0, ms, Some(look_now)) };
    if timer == 0 {
        // No timer, no way to let go later: let go now.
        release();
    }
    TIMER.set(timer);
}

fn stop_looking() {
    let timer = TIMER.replace(0);
    if timer != 0 {
        // SAFETY: a thread timer we set; killing it twice is harmless.
        let _ = unsafe { KillTimer(None, timer) };
    }
}

fn release() {
    stop_looking();
    if KEYBOARD.replace(false) {
        crate::dock::tile_escape(false);
        RESTED_AT.set(pointer_at());
    }
    let mut hold = HOLD.get();
    hold.drop_now();
    HOLD.set(hold);
    rehide::hold(false);
    info!("windows taskbar tile: the taskbar is hidden again");
}

unsafe extern "system" fn look_now(_hwnd: HWND, _msg: u32, _timer: usize, _time: u32) {
    let mut hold = HOLD.get();
    let look = hold.look(Instant::now(), kept());
    HOLD.set(hold);
    if look == Look::Release {
        release();
    } else if KEYBOARD.get() {
        // Esc is the tile's only while no menu is open: with a tray icon's
        // menu open it closes that menu, as everywhere in Windows.
        crate::dock::tile_escape(!menu_open());
    }
}

/// Esc, down and up, to whatever has the keyboard: the open menu.
fn send_escape() {
    let key = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_ESCAPE,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0)
                },
                ..KEYBDINPUT::default()
            },
        },
    };
    let size = i32::try_from(size_of::<INPUT>()).unwrap_or(0);
    // SAFETY: two well-formed key events of our own; nothing is read back.
    if unsafe { SendInput(&[key(false), key(true)], size) } != 2 {
        warn!("windows taskbar tile: Esc could not be sent on to the menu");
    }
}

/// What keeps the taskbar up now: the pointer on it or on its hidden
/// icons; the keyboard in one of them, or a menu open (a tray icon's).
fn kept() -> Kept {
    let mut at = POINT::default();
    // SAFETY: `at` is a valid out-pointer for the call.
    let pointer = unsafe { GetCursorPos(&raw mut at) }.is_ok();
    // SAFETY: a plain lookup by class.
    let overflow = unsafe { FindWindowW(w!("NotifyIconOverflowWindow"), None) }.ok();
    let taskbar = rehide::taskbar();
    // SAFETY: no arguments; it only reads which window is in front.
    let front = unsafe { GetForegroundWindow() };
    let keyboard = !front.is_invalid() && (taskbar == Some(front) || overflow == Some(front));
    Kept {
        pointer: pointer && (on(taskbar, at) || on(overflow, at)),
        keyboard: keyboard || menu_open(),
    }
}

fn on(window: Option<HWND>, at: POINT) -> bool {
    let Some(window) = window else {
        return false;
    };
    // SAFETY: reads a flag of any window handle.
    if !unsafe { IsWindowVisible(window) }.as_bool() {
        return false;
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid out-pointer; a stale handle just fails.
    unsafe { GetWindowRect(window, &raw mut rect) }.is_ok()
        && (rect.left..rect.right).contains(&at.x)
        && (rect.top..rect.bottom).contains(&at.y)
}

fn menu_open() -> bool {
    let mut info = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).unwrap_or(0),
        ..GUITHREADINFO::default()
    };
    // SAFETY: `info` is sized as the call wants; thread 0 is the one in
    // front.
    let read = unsafe { GetGUIThreadInfo(0, &raw mut info) }.is_ok();
    let menus = GUI_INMENUMODE.0 | GUI_POPUPMENUMODE.0 | GUI_SYSTEMMENUMODE.0;
    read && info.flags.0 & menus != 0
}
