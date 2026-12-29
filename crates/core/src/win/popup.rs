//! A borderless helper window that floats over everything without ever
//! taking focus or showing in Alt+Tab: the window previews and the menus.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BLURBEHIND, DwmEnableBlurBehindWindow, DwmFlush,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetWindowRgnBox, RGN_OR,
    SetWindowRgn,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowRect, HWND_TOPMOST, IsWindow,
    IsWindowVisible, KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetForegroundWindow,
    SetTimer, SetWindowPos, ShowWindow, TIMERPROC, WA_INACTIVE, WM_ACTIVATE, WM_NCDESTROY,
};

use windows::core::{BOOL, s, w};

use crate::appbar::Rect;

/// Runs `run` from this thread's message loop as soon as the message being
/// handled now is done: a zero-delay timer on `hwnd` (ours), whose
/// callback must call [`stop_soon`]. For work that can't happen inside a
/// callback Windows makes from the middle of other work, such as a
/// low-level hook, where the app's state may still be in use.
pub fn run_soon(hwnd: HWND, id: usize, run: TIMERPROC) {
    run_after(hwnd, id, Duration::ZERO, run);
}

/// As [`run_soon`], `after` from now: a one-shot timer, ended with
/// [`stop_soon`] (by its callback, or to cancel it). Asked again with the
/// same `id`, it starts over.
pub fn run_after(hwnd: HWND, id: usize, after: Duration, run: TIMERPROC) {
    let ms = u32::try_from(after.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: a timer on our own window; `run` is called by the message
    // loop's DispatchMessage, never from inside this call.
    unsafe { SetTimer(Some(hwnd), id, ms, run) };
}

/// Ends a [`run_soon`] timer, from its callback.
pub fn stop_soon(hwnd: HWND, id: usize) {
    // SAFETY: our own timer on our own window.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
}

/// Moves and sizes `hwnd` to `rect` (physical pixels), above other windows.
///
/// # Errors
/// Windows refused the move (the window is gone).
pub fn place(hwnd: HWND, rect: Rect) -> windows::core::Result<()> {
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE,
        )
    }
}

static ON_CHANGE: OnceLock<fn()> = OnceLock::new();

/// `told` is called each time [`show`] or [`hide`] brought a window on or
/// off the screen, from inside that call: it may only take note. Set once.
pub fn on_change(told: fn()) {
    let _ = ON_CHANGE.set(told);
}

fn changed() {
    if let Some(told) = ON_CHANGE.get() {
        told();
    }
}

/// Shows `hwnd` without taking focus from the app in front.
pub fn show(hwnd: HWND) {
    // SAFETY: plain values; Windows checks the handle.
    let was_shown = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) }.as_bool();
    if !was_shown {
        changed();
    }
}

/// Whether `hwnd` is shown, behind its [`veil`] or not.
#[must_use]
pub fn is_shown(hwnd: HWND) -> bool {
    // SAFETY: plain values; Windows checks the handle.
    unsafe { IsWindowVisible(hwnd) }.as_bool()
}

/// Whether `hwnd` waits behind its [`veil`]. Asked of Windows, so from any
/// thread; [`card`] knows it on the window's own only.
#[must_use]
pub fn is_veiled(hwnd: HWND) -> bool {
    let mut clip = RECT::default();
    // SAFETY: `clip` is a valid out-pointer; Windows checks the handle.
    let kind = unsafe { GetWindowRgnBox(hwnd, &raw mut clip) };
    // None at all (an error) is no veil.
    kind.0 != 0 && clip.right - clip.left <= 1 && clip.bottom - clip.top <= 1
}

/// Where the card of `hwnd` (ours) is on the screen, in physical pixels, if
/// it shows one: not while hidden, behind the [`veil`] or without a clip.
#[must_use]
pub fn card(hwnd: HWND) -> Option<Rect> {
    let (card, _) = super::backdrop::card(hwnd)?;
    if !is_shown(hwnd) {
        return None;
    }
    let mut at = RECT::default();
    // SAFETY: `at` is a valid out-pointer; Windows checks the handle.
    unsafe { GetWindowRect(hwnd, &raw mut at) }.ok()?;
    Some(Rect {
        left: at.left + card.left,
        top: at.top + card.top,
        right: at.left + card.right,
        bottom: at.top + card.bottom,
    })
}

pub fn hide(hwnd: HWND) {
    // SAFETY: plain values; Windows checks the handle.
    let was_shown = unsafe { ShowWindow(hwnd, SW_HIDE) }.as_bool();
    if was_shown {
        changed();
    }
}

/// Waits for the desktop to be composed once more, so a window just hidden
/// is off the screen before what is behind it is read. At most a frame.
pub fn settle() {
    // SAFETY: no arguments; it only waits.
    let _ = unsafe { DwmFlush() };
}

/// Where the pointer is, in physical pixels.
#[must_use]
pub fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid out-pointer.
    let _ = unsafe { GetCursorPos(&raw mut point) };
    (point.x, point.y)
}

/// Tries [`take_foreground`] makes before it gives up, and the wait
/// between them: at most about 60 ms, and only when Windows said no.
const TAKE_TRIES: u32 = 5;
const TAKE_RETRY_GAP: Duration = Duration::from_millis(15);

/// Gives `hwnd` the keyboard. Windows only lets the process that had the
/// last input do this; a click on the dock goes to the web view's process,
/// so an empty input event from us comes first (the same way `PowerToys`
/// Run does it). Returns whether Windows agreed.
///
/// Another program's input can land between our empty event and the ask:
/// after a shortcut the hook took, the rest of the keys (the letter's and
/// the Windows key's releases) are still arriving, and a macro key or
/// typing tool sends them all at once. Windows then says no, so the empty
/// event and the ask are made again, a few times, once those keys are in.
///
/// It sleeps between tries and waits for the window's page: a popup, which
/// opens while its page is busy, takes the keyboard with
/// [`super::handoff::take`] instead.
pub fn take_foreground(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle.
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return false;
    }
    for attempt in 0..TAKE_TRIES {
        if attempt > 0 {
            std::thread::sleep(TAKE_RETRY_GAP);
        }
        if ask_foreground(hwnd) {
            if attempt > 0 {
                tracing::debug!(attempt, "popup: Windows gave the keyboard on a later try");
            }
            return true;
        }
    }
    false
}

/// Whether `hwnd` is the window in front.
#[must_use]
pub fn is_front(hwnd: HWND) -> bool {
    // SAFETY: no arguments; it only asks.
    unsafe { GetForegroundWindow() == hwnd }
}

/// The window in front, as Windows has it: also a child, or none.
#[must_use]
pub fn front() -> HWND {
    // SAFETY: no arguments; it only asks.
    unsafe { GetForegroundWindow() }
}

/// The top-level window that `hwnd` lies in, or `hwnd` where it lies in none.
#[must_use]
pub fn top_of(hwnd: HWND) -> HWND {
    // SAFETY: a plain query; a stale handle or none gives none.
    let top = unsafe { GetAncestor(hwnd, GA_ROOT) };
    if top.is_invalid() { hwnd } else { top }
}

/// What a window in front is, for the log: never whose, or its title.
#[must_use]
pub fn kind_for_the_log(front: HWND) -> &'static str {
    if front.is_invalid() {
        "nothing"
    } else if super::apps::is_desktop(front) {
        "the desktop"
    } else if super::apps::window_pid(top_of(front)) == std::process::id() {
        "a window of Kaleo's own"
    } else {
        "another app's window"
    }
}

/// One try of [`take_foreground`], without the wait: the empty input event,
/// then the ask.
pub(super) fn ask_foreground(hwnd: HWND) -> bool {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    // SAFETY: one valid INPUT of the size passed.
    unsafe {
        SendInput(
            &[input],
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    // SAFETY: plain call on a window handle; a stale handle just fails.
    unsafe { SetForegroundWindow(hwnd) }.as_bool()
}

/// Called on `hwnd`'s thread when it loses the keyboard.
pub type OnDeactivate = fn(HWND);

const DEACTIVATE_SUBCLASS: usize = 0x4B44_4D4E; // "KDMN"

/// Calls `on_deactivate` whenever `hwnd` (ours) stops being the active
/// window, for as long as the window lives.
pub fn watch_deactivate(hwnd: HWND, on_deactivate: OnDeactivate) -> bool {
    // SAFETY: a function pointer lives for the program; the subclass is
    // removed with the window.
    unsafe {
        SetWindowSubclass(
            hwnd,
            Some(deactivate_proc),
            DEACTIVATE_SUBCLASS,
            on_deactivate as usize,
        )
    }
    .as_bool()
}

unsafe extern "system" fn deactivate_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the original procedure sees every message first.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if msg == WM_NCDESTROY {
        // SAFETY: last message: unhook.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(deactivate_proc), DEACTIVATE_SUBCLASS) };
    } else if msg == WM_ACTIVATE && (wparam.0 & 0xFFFF) == WA_INACTIVE as usize {
        // SAFETY: `data` is the `OnDeactivate` given to `watch_deactivate`.
        let on_deactivate = unsafe { std::mem::transmute::<usize, OnDeactivate>(data) };
        on_deactivate(hwnd);
    }
    result
}

/// Clips `hwnd` (ours) to a rounded rectangle of `width` x `height` with
/// corners of `radius`, all in physical pixels: the glass behind it
/// ([`blur_behind`]) and its content stop at the card's rounded edge. Call
/// it again after a resize.
pub fn round(hwnd: HWND, width: i32, height: i32, radius: i32) {
    let card = Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    // Settings and the license window stand behind the dock and the Island
    // from here on (KD-516). Windows tells nobody of a window's new shape,
    // and what it told before was of a window with nothing to see.
    let comes = super::apps::is_work_window(hwnd) && is_veiled(hwnd);
    round_at(hwnd, card, radius);
    if comes && is_shown(hwnd) {
        super::behind::came(hwnd);
    }
}

/// As [`round`], for a card that is only a part of its window: `card` in
/// the window's own pixels.
pub fn round_at(hwnd: HWND, card: Rect, radius: i32) {
    round_region(hwnd, card, radius);
    // Windows' glass ignores the region: it gets the same shape itself.
    glass_at(hwnd, card, radius);
}

/// The window's half of [`round_at`]: what it shows and what takes the
/// pointer, with the glass left as it is.
pub fn round_region(hwnd: HWND, card: Rect, radius: i32) {
    let diameter = 2 * radius.max(0);
    // SAFETY: plain values; the region is handed to the window below.
    let region = unsafe {
        CreateRoundRectRgn(
            card.left,
            card.top,
            card.right + 1,
            card.bottom + 1,
            diameter,
            diameter,
        )
    };
    set_region(hwnd, region);
}

/// The glass's half of [`round_at`]: where the blur behind `hwnd` shows,
/// for a card that glides to another size inside a region that holds both.
pub fn glass_at(hwnd: HWND, card: Rect, radius: i32) {
    super::backdrop::shape(hwnd, Some((card, radius)));
}

/// Whether the blur behind `hwnd` follows [`glass_at`]. Windows 10's
/// follows the window's region.
#[must_use]
pub fn glass_follows(hwnd: HWND) -> bool {
    super::backdrop::has(hwnd)
}

/// Takes the clip off `hwnd` (ours): the whole window shows, and what its
/// web view leaves transparent stays see-through. For a window without the
/// blur, whose content draws its own rounded shapes.
pub fn unclip(hwnd: HWND) {
    // SAFETY: no region means the whole window; Windows checks the handle.
    let _ = unsafe { SetWindowRgn(hwnd, None, true) };
    super::backdrop::shape(hwnd, None);
}

/// Clips `hwnd` (ours) to `rect`, in the window's own physical pixels, or
/// takes the clip off (`None`): outside it the window neither shows nor
/// takes the pointer, which goes to whatever is below. The window keeps its
/// size, place and drawing: nothing is drawn again, since what the clip
/// hides or shows is already drawn.
pub fn clip(hwnd: HWND, rect: Option<Rect>) {
    let Some(rect) = rect else {
        // SAFETY: no region means the whole window; Windows checks the handle.
        let _ = unsafe { SetWindowRgn(hwnd, None, false) };
        return;
    };
    // SAFETY: plain values; the region is handed to the window below.
    let region = unsafe { CreateRectRgn(rect.left, rect.top, rect.right, rect.bottom) };
    give_region(hwnd, region, false);
}

/// Clips `hwnd` (ours) to the union of `parts`, in the window's own
/// physical pixels, as `clip` does for one rectangle. With no parts the
/// clip comes off.
pub fn clip_parts(hwnd: HWND, parts: &[Rect]) {
    let Some((first, rest)) = parts.split_first() else {
        clip(hwnd, None);
        return;
    };
    // SAFETY: plain values; the region is handed to the window below.
    let region = unsafe { CreateRectRgn(first.left, first.top, first.right, first.bottom) };
    if region.is_invalid() {
        return;
    }
    for part in rest {
        // SAFETY: plain values; this region is freed below.
        let piece = unsafe { CreateRectRgn(part.left, part.top, part.right, part.bottom) };
        if piece.is_invalid() {
            continue;
        }
        // SAFETY: both regions are live and ours; `region` takes the union.
        let _ = unsafe { CombineRgn(Some(region), Some(region), Some(piece), RGN_OR) };
        // SAFETY: `piece` is ours and no longer used.
        let _ = unsafe { DeleteObject(piece.into()) };
    }
    give_region(hwnd, region, false);
}

/// Clips `hwnd` (ours) to its top-left pixel, which the card's rounded
/// corner leaves clear: the window is on screen, so its web view paints,
/// but nothing of it shows.
pub fn veil(hwnd: HWND) {
    // SAFETY: plain values; the region is handed to the window below.
    let region = unsafe { CreateRectRgn(0, 0, 1, 1) };
    set_region(hwnd, region);
    super::backdrop::shape(hwnd, None);
}

fn set_region(hwnd: HWND, region: windows::Win32::Graphics::Gdi::HRGN) {
    give_region(hwnd, region, true);
}

/// Hands `region` to `hwnd`, drawing the window again if `redraw`.
fn give_region(hwnd: HWND, region: windows::Win32::Graphics::Gdi::HRGN, redraw: bool) {
    if region.is_invalid() {
        return;
    }
    // SAFETY: on success the window owns `region` and frees it; Windows
    // checks the handle.
    if unsafe { SetWindowRgn(hwnd, Some(region), redraw) } == 0 {
        // SAFETY: not taken by the window, so still ours to free.
        let _ = unsafe { DeleteObject(region.into()) };
    }
}

/// `WINDOWCOMPOSITIONATTRIBDATA` and `ACCENT_POLICY` from user32: not in
/// the Windows SDK headers, stable since Windows 10 and used the same way
/// by many shell tools.
#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient: u32,
    animation: u32,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;

type SetWindowCompositionAttribute = unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL;

/// Blurs what is behind `hwnd` (ours, transparent), as the shell does for
/// its own flyouts, inside the shape [`round`] gives it; [`veil`] and
/// [`unclip`] hide it. Unlike Windows 11's system backdrops it stays on
/// while the window is inactive, which a window that never takes focus
/// always is. Lasts as long as the window; nothing is changed in Windows.
///
/// The rounded glass of [`super::backdrop`] where Windows offers it.
/// Elsewhere (Windows 10) the older accent blur, which follows the
/// window's region there. Returns `false` where Windows offers neither.
pub fn blur_behind(hwnd: HWND) -> bool {
    if super::backdrop::on(hwnd) {
        // The accent blur ignores the region on Windows 11: never both.
        set_accent(hwnd, ACCENT_DISABLED);
        return true;
    }
    set_accent(hwnd, ACCENT_ENABLE_BLURBEHIND)
}

/// Makes [`blur_behind`]'s blur behind `hwnd` anew, in the same shape: for
/// a blur that came out black. Call it with the window on screen. Returns
/// `false` where Windows refused.
pub fn renew_blur(hwnd: HWND) -> bool {
    if super::backdrop::renew(hwnd) {
        return true;
    }
    // The older accent blur, off and on again.
    set_accent(hwnd, ACCENT_DISABLED);
    blur_behind(hwnd)
}

/// Turns [`blur_behind`] off again for `hwnd` (ours, transparent), and
/// puts back what makes the window see-through where its web view draws
/// nothing (an empty blur region, as the window was made with). For a
/// surface that fades as a whole, which a blur behind the window can't.
/// Returns `false` where Windows refused either step.
pub fn no_blur(hwnd: HWND) -> bool {
    super::backdrop::off(hwnd);
    let accent = set_accent(hwnd, ACCENT_DISABLED);
    // SAFETY: plain values; the empty region is ours and freed below.
    let region = unsafe { CreateRectRgn(0, 0, -1, -1) };
    let behind = DWM_BLURBEHIND {
        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
        fEnable: true.into(),
        hRgnBlur: region,
        fTransitionOnMaximized: false.into(),
    };
    // SAFETY: `behind` outlives the call; Windows checks the handle and
    // copies the region.
    let transparent = unsafe { DwmEnableBlurBehindWindow(hwnd, &raw const behind) }.is_ok();
    if !region.is_invalid() {
        // SAFETY: ours, copied by Windows above.
        let _ = unsafe { DeleteObject(region.into()) };
    }
    accent && transparent
}

fn set_accent(hwnd: HWND, state: u32) -> bool {
    // SAFETY: user32 is loaded in every GUI process; no reference is kept.
    let Ok(user32) = (unsafe { GetModuleHandleW(w!("user32.dll")) }) else {
        return false;
    };
    // SAFETY: a valid module and a NUL-terminated name.
    let Some(found) = (unsafe { GetProcAddress(user32, s!("SetWindowCompositionAttribute")) })
    else {
        return false;
    };
    // SAFETY: user32's export has this signature (BOOL (HWND,
    // WINDOWCOMPOSITIONATTRIBDATA*)) on every Windows version that has it.
    let set: SetWindowCompositionAttribute = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, SetWindowCompositionAttribute>(
            found,
        )
    };
    let mut policy = AccentPolicy {
        state,
        flags: 0,
        gradient: 0,
        animation: 0,
    };
    let mut data = CompositionData {
        attribute: WCA_ACCENT_POLICY,
        data: std::ptr::from_mut(&mut policy).cast(),
        size: std::mem::size_of::<AccentPolicy>(),
    };
    // SAFETY: `data` and the policy it points to outlive the call.
    unsafe { set(hwnd, &raw mut data) }.as_bool()
}
