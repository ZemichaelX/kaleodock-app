//! The desktop widgets' window: kept right on the desktop, above the
//! wallpaper and the desktop icons and under every app, the way a widget
//! sits there. Nothing in Windows changes: the window only answers for its
//! own place in the order.
//!
//! That place is at the bottom, until "Show desktop" (Win+D, the strip at
//! the dock's end) lifts the desktop over every window: the widgets go up
//! with it, and down again when it does (KD-447, [`crate::on_desktop`]).
//! Windows' own events say when, on this thread: another window in front,
//! one minimised or no longer so, and the order of Explorer's windows.
//! Nothing polls, and nothing goes into Explorer's windows.
//!
//! A minimised window is at the bottom too, and is shown there first when it
//! comes back. So the widgets are under those as well: nothing has to move
//! as one comes back, and no widget is seen over it (KD-482).
//!
//! A lifted desktop is right under the windows that are always on top. The
//! widgets go between them and it, and must not become one of those: an app
//! opened then would come up under them (KD-528).
//!
//! Also Windows' calendar settings that the Date widget follows: the first
//! day of the week and how week 1 is counted (Settings > Time and language
//! > Language and region > Regional format).

use std::cell::RefCell;

use tracing::{debug, info};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_IFIRSTWEEKOFYEAR, LOCALE_IMEASURE,
    LOCALE_RETURN_NUMBER,
};
use windows::Win32::Graphics::Dwm::{DWMWA_EXCLUDED_FROM_PEEK, DwmSetWindowAttribute};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetSystemMetrics, HWND_BOTTOM,
    HWND_NOTOPMOST, HWND_TOP, IsIconic, IsWindowVisible, KillTimer, OBJID_WINDOW, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetTimer,
    SetWindowPos, WINDOWPOS, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_NCDESTROY,
    WM_TIMER, WM_WINDOWPOSCHANGING,
};
use windows::core::{BOOL, PCWSTR};

use super::apps;
use super::cover::is_topmost;
use super::peek_scene::window_rect;
use super::shell_order::{ShellOrder, is_new_order};
use crate::appbar::Rect;
use crate::on_desktop::{self, Layer, Place};

const SUBCLASS_ID: usize = 0x4b44_5744; // "KDWD"
/// The timer for the look once the windows have settled, on our window.
const SETTLED: usize = 0x4b44_5753; // "KDWS"
/// Explorer lifts the desktop, and puts it back, within this.
const SETTLE_MS: u32 = 300;
/// How often a move is looked at again, at most.
const AGAIN: usize = 3;

/// Hears that the window went up or down with the desktop.
pub type Moved = fn();

struct Watch {
    hwnd: HWND,
    moved: Moved,
    /// Another window in front, or one minimised or no longer so, of any
    /// program.
    windows: Vec<HWINEVENTHOOK>,
    /// The order of Explorer's windows.
    order: ShellOrder,
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Keeps `hwnd` (ours) right on the desktop for as long as it lives: any
/// move that would raise it over an app (a click, a show, another app's
/// reorder) lands it there instead, and it goes where the desktop goes.
/// `moved` hears when it did. On the window's own thread.
///
/// # Errors
/// Windows refused the subclass (the window is gone).
pub fn keep_on_desktop(hwnd: HWND, moved: Moved) -> windows::core::Result<()> {
    // SAFETY: the subclass procedure is a plain function that lives for the
    // program; it removes itself in WM_NCDESTROY.
    let attached = unsafe { SetWindowSubclass(hwnd, Some(desktop_proc), SUBCLASS_ID, 0) };
    if !attached.as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    stay_in_peek(hwnd);
    let watch = Watch {
        hwnd,
        moved,
        windows: [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZEEND,
        ]
        .into_iter()
        .filter_map(hook)
        .collect(),
        order: ShellOrder::hear(EVENT_OBJECT_SHOW, Some(on_event)),
    };
    let before = WATCH.with(|cell| cell.replace(Some(watch)));
    unhook(before);
    Ok(())
}

/// A look at the desktop through all windows (Win+comma) shows the widgets
/// too, as they are part of it.
fn stay_in_peek(hwnd: HWND) {
    let stays = BOOL::from(true);
    // SAFETY: the attribute is a BOOL of our own window, valid for the call.
    let set = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_EXCLUDED_FROM_PEEK,
            std::ptr::from_ref(&stays).cast(),
            4,
        )
    };
    if let Err(err) = set {
        debug!(%err, "widgets: a look at the desktop leaves them out");
    }
}

/// Explorer may have started again.
fn follow_explorer() {
    WATCH.with_borrow_mut(|watch| {
        if let Some(watch) = watch.as_mut() {
            watch.order.follow();
        }
    });
}

/// Hears `event` from every program.
fn hook(event: u32) -> Option<HWINEVENTHOOK> {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
    // out-of-context hooks need no DLL and call back on this thread.
    let hook = unsafe { SetWinEventHook(event, event, None, Some(on_event), 0, 0, flags) };
    if hook.is_invalid() {
        debug!(event, "widgets: a window event hook failed");
        return None;
    }
    Some(hook)
}

fn unhook(watch: Option<Watch>) {
    let Some(watch) = watch else { return };
    for hook in watch.windows {
        // SAFETY: each came from SetWinEventHook on this thread and is
        // removed once.
        let _ = unsafe { UnhookWinEvent(hook) };
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    let why = match event {
        EVENT_SYSTEM_FOREGROUND => "another window in front",
        EVENT_SYSTEM_MINIMIZEEND => "a window is back",
        // It is on its way: looked at once it has settled.
        EVENT_SYSTEM_MINIMIZESTART => "",
        EVENT_OBJECT_REORDER if is_new_order(event, hwnd) => "a new order",
        _ if object == OBJID_WINDOW.0
            && child == CHILDID_SELF.cast_signed()
            && apps::is_desktop(hwnd) =>
        {
            "the desktop comes or goes"
        }
        _ => return,
    };
    if event == EVENT_SYSTEM_FOREGROUND {
        follow_explorer();
    }
    if !why.is_empty() {
        look(why);
    }
    let ours = WATCH.with_borrow(|watch| watch.as_ref().map(|watch| watch.hwnd));
    // SAFETY: a timer on our own window, answered in `desktop_proc`; asked
    // again it only starts anew.
    let _ = unsafe { SetTimer(ours, SETTLED, SETTLE_MS, None) };
}

/// Explorer has started again, with a new desktop: the window goes on it.
/// On the window's own thread.
pub fn explorer_started() {
    follow_explorer();
    look("Explorer started");
}

/// Puts the window back on the desktop if it isn't right on it. `why`: what
/// asked for the look, for the log.
fn look(why: &'static str) {
    let Some((hwnd, moved)) =
        WATCH.with_borrow(|watch| watch.as_ref().map(|watch| (watch.hwnd, watch.moved)))
    else {
        return;
    };
    let found = where_to(hwnd);
    let Some(up) = to_move(found.place) else {
        return;
    };
    // Under a window that was on its way up they came up with it, over all
    // others (KD-482): so another look at once, not at the next event.
    let mut done = lay(hwnd);
    let mut again = 0;
    while again < AGAIN && done.is_ok() && to_move(where_to(hwnd).place).is_some() {
        done = lay(hwnd);
        again += 1;
    }
    let on_top = is_topmost(hwnd);
    if on_top {
        done = done.and_then(|()| not_on_top(hwnd));
    }
    let place = found.place;
    let (from, to) = (found.said, where_to(hwnd).said);
    match done {
        Ok(()) if up => info!(
            why,
            ?place,
            from,
            to,
            again,
            on_top,
            still_on_top = is_topmost(hwnd),
            "widgets: the desktop came up, and they are on it"
        ),
        Ok(()) if found.over_a_window => {
            info!(
                why,
                ?place,
                from,
                to,
                again,
                "widgets: the windows are back over them"
            );
        }
        Ok(()) => {
            // Nobody saw them go.
            debug!(
                why,
                ?place,
                from,
                to,
                again,
                "widgets: they are under the minimised windows"
            );
            return;
        }
        Err(err) => debug!(%err, "widgets: their place in the order was refused"),
    }
    moved();
}

/// Whether the window has to go anywhere, and if so whether the desktop had
/// come up over it. Without a desktop there is nothing to follow.
fn to_move(place: Place) -> Option<bool> {
    match place {
        Place::Right | Place::Bottom => None,
        Place::Top => Some(true),
        Place::Lowest => Some(false),
        Place::Under { over, .. } => Some(over),
    }
}

/// Windows has made it one that is always on top, by the place it went to.
/// It goes to the top of all others instead, where the lifted desktop is the
/// highest. Only where the desktop itself is always on top does it stay one,
/// as nobody would see it otherwise, until the desktop goes down.
fn not_on_top(hwnd: HWND) -> windows::core::Result<()> {
    if desktop_on_top() {
        return Ok(());
    }
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    }
}

fn desktop_on_top() -> bool {
    top_level_windows()
        .into_iter()
        // SAFETY: plain query on a window handle; a stale one reads false.
        .find(|hwnd| unsafe { IsWindowVisible(*hwnd) }.as_bool() && has_the_desktop(*hwnd))
        .is_some_and(is_topmost)
}

/// Lets it go where it belongs: `desktop_proc` says after which window.
fn lay(hwnd: HWND) -> windows::core::Result<()> {
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    }
}

/// How the window stands among all others.
struct Standing {
    /// All top-level windows, the top one first.
    order: Vec<HWND>,
    /// What it has to do.
    place: Place,
    /// It is over a window that can be seen.
    over_a_window: bool,
    /// The order for the log ([`on_desktop::said`]).
    said: String,
}

/// The order of all top-level windows, and what `hwnd` has to do in it.
fn where_to(hwnd: HWND) -> Standing {
    let order = top_level_windows();
    let layers: Vec<Layer> = order
        .iter()
        .map(|window| {
            // SAFETY: plain query on a window handle; a stale one reads false.
            let shown = unsafe { IsWindowVisible(*window) }.as_bool();
            // SAFETY: as above.
            let away = unsafe { IsIconic(*window) }.as_bool();
            if *window == hwnd {
                Layer::Widgets
            } else if !shown {
                Layer::Hidden
            } else if away {
                Layer::Minimised
            } else if has_the_desktop(*window) {
                Layer::Desktop
            } else {
                Layer::Window
            }
        })
        .collect();
    Standing {
        place: on_desktop::place(&layers),
        over_a_window: on_desktop::over_a_window(&layers),
        said: on_desktop::said(&layers),
        order,
    }
}

fn top_level_windows() -> Vec<HWND> {
    apps::top_level_windows()
        .into_iter()
        .map(|handle| HWND(handle as *mut core::ffi::c_void))
        .collect()
}

/// Whether `hwnd` is the desktop itself. Explorer has small windows of the
/// same class that aren't.
fn has_the_desktop(hwnd: HWND) -> bool {
    if !apps::is_desktop(hwnd) {
        return false;
    }
    // SAFETY: plain query without pointers.
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    // SAFETY: as above.
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    window_rect(hwnd).is_some_and(|rect| rect.width() >= width && rect.height() >= height)
}

/// Every top-level window over the desktop, the top one first: all of them,
/// but for "Show desktop", which lifts it over the others.
pub(crate) fn windows_over_desktop() -> Vec<HWND> {
    top_level_windows()
        .into_iter()
        .take_while(|hwnd| {
            // SAFETY: plain query on a window handle; a stale one reads false.
            let shown = unsafe { IsWindowVisible(*hwnd) }.as_bool();
            !(shown && has_the_desktop(*hwnd))
        })
        .collect()
}

/// Moves and sizes `hwnd` to `rect` (physical pixels), on the desktop.
///
/// # Errors
/// Windows refused the move (the window is gone).
pub fn place(hwnd: HWND, rect: Rect) -> windows::core::Result<()> {
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE,
        )
    }
}

unsafe extern "system" fn desktop_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            // SAFETY: for WM_WINDOWPOSCHANGING, `lparam` points to the
            // WINDOWPOS Windows is about to apply, ours to change.
            let pos = unsafe { (lparam.0 as *mut WINDOWPOS).as_mut() };
            if let Some(pos) = pos
                && (pos.flags & SWP_NOZORDER).0 == 0
                // [`not_on_top`]: over the desktop, by another way.
                && !(pos.hwndInsertAfter == HWND_NOTOPMOST && is_topmost(hwnd))
            {
                let Standing { order, place, .. } = where_to(hwnd);
                match place {
                    Place::Right => pos.flags |= SWP_NOZORDER,
                    Place::Under { index, .. } => pos.hwndInsertAfter = order[index],
                    Place::Top => pos.hwndInsertAfter = HWND_TOP,
                    Place::Lowest | Place::Bottom => pos.hwndInsertAfter = HWND_BOTTOM,
                }
            }
        }
        WM_TIMER if wparam.0 == SETTLED => {
            // SAFETY: the timer that just fired, on our own window.
            let _ = unsafe { KillTimer(Some(hwnd), SETTLED) };
            look("the windows have settled");
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            let ours = WATCH.with_borrow_mut(|watch| watch.take_if(|watch| watch.hwnd == hwnd));
            unhook(ours);
            // SAFETY: last message the window gets: unhook.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(desktop_proc), SUBCLASS_ID) };
        }
        _ => {}
    }
    // SAFETY: Windows passes our arguments through unchanged.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// How the user's regional format counts the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// 0 is Monday, 6 is Sunday (`LOCALE_IFIRSTDAYOFWEEK`).
    pub first_day: u8,
    /// Week 1 is the week with 1 January (0), the first full week (1) or
    /// the first week with four days (2) (`LOCALE_IFIRSTWEEKOFYEAR`).
    pub first_week: u8,
}

impl Default for Calendar {
    /// ISO 8601: weeks from Monday, week 1 has four days of the year.
    fn default() -> Self {
        Self {
            first_day: 0,
            first_week: 2,
        }
    }
}

/// Reads the user's calendar settings; ISO 8601 where Windows doesn't say.
#[must_use]
pub fn calendar() -> Calendar {
    let fallback = Calendar::default();
    Calendar {
        first_day: number(LOCALE_IFIRSTDAYOFWEEK)
            .filter(|day| *day <= 6)
            .unwrap_or(fallback.first_day),
        first_week: number(LOCALE_IFIRSTWEEKOFYEAR)
            .filter(|rule| *rule <= 2)
            .unwrap_or(fallback.first_week),
    }
}

/// Whether the user's region measures in US units: the Weather widget then
/// shows °F.
#[must_use]
pub fn fahrenheit() -> bool {
    number(LOCALE_IMEASURE) == Some(1)
}

/// A number setting of the user's default locale.
fn number(kind: u32) -> Option<u8> {
    let mut value = [0u16; 2];
    // SAFETY: a null name is the user's default locale; with
    // LOCALE_RETURN_NUMBER Windows writes one u32 into the two u16s.
    let written = unsafe {
        GetLocaleInfoEx(
            PCWSTR::null(),
            kind | LOCALE_RETURN_NUMBER,
            Some(&mut value),
        )
    };
    if written != 2 {
        return None;
    }
    let number = u32::from(value[0]) | (u32::from(value[1]) << 16);
    u8::try_from(number).ok()
}
