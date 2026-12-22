//! The Island's pointer sensor (`crate::island`). The Island's own window
//! is larger than the Island and never takes the pointer: it is
//! click-through for good, so whatever the mouse, a finger or a pen does
//! beside the Island reaches the window behind, as the user did it.
//!
//! This is what takes the pointer instead: a window that draws nothing,
//! over the Island's window, cut to exactly the parts of the visible
//! surface it is told and never to more. It tells what the pointer does on
//! them (`Input`: moves, leaving, presses, releases, the wheel), and the
//! Island's page acts on that.
//!
//! It lives on a thread of its own, with its own message loop. The app's
//! UI thread never calls into it: a new shape is left under a lock and a
//! message is posted, and this thread cuts its own window. What it tells
//! goes out from this thread. So neither a page that hangs nor a UI thread
//! that stalls can leave a window of ours holding the pointer beside the
//! surface: none ever has it there. There is no hook of any kind.
//!
//! The window is layered at an opacity of 1 in 255: Windows hit-tests a
//! layered window by its shape, not by what it shows, so it takes the
//! pointer while nothing of it can be seen. It is never activated (a
//! click on the Island does not take the keyboard from the app in front).
//! Its place never changes with the surface, only its shape, in one call:
//! there is no moment at which an old shape sits at a new place.
//!
//! For UI Automation (Narrator's pointer mode) the window is not the end
//! of the road: asked for its accessible object, it passes the question to
//! the Island's web content behind it, so what is under the pointer is the
//! Island's button, not an empty pane.

use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_CANCEL, TME_LEAVE, TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumChildWindows, GetClassNameW,
    GetMessageExtraInfo, GetMessageW, IDC_ARROW, KillTimer, LWA_ALPHA, LoadCursorW, MA_NOACTIVATE,
    MSG, PostMessageW, RegisterClassW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    SetLayeredWindowAttributes, SetTimer, WM_APP, WM_GETOBJECT, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, w};

use super::popup;
use crate::appbar::Rect;
use crate::island::{Button, Input, Sensor, from_finger_or_pen};

/// What the pointer did on the surface. Called on the sensor's thread: it
/// must not wait on the UI thread.
pub type OnInput = fn(Input);

/// Sent when the pointer has left the window (asked for with
/// `TrackMouseEvent`).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Our own: take up the shape left under the lock.
const WM_TAKE_SHAPE: u32 = WM_APP + 1;
/// Moves are told at most this often; the last one always is.
const MOVE_EVERY: Duration = Duration::from_millis(8);
const MOVE_TIMER: usize = 1;
/// How long the web content gets to answer for UI Automation.
const OBJECT_WAIT_MS: u32 = 200;

/// What the UI thread leaves for the sensor's thread.
#[derive(Default)]
struct Wanted {
    /// The Island's window on screen: where the sensor's window lies.
    frame: Option<Rect>,
    /// The parts of it to take the pointer on (screen pixels).
    parts: Vec<Rect>,
    /// The Island's window, for UI Automation's questions.
    behind: isize,
}

thread_local! {
    // The window procedure has no user-data pointer, so its state lives on
    // the sensor's thread.
    static ON_INPUT: Cell<Option<OnInput>> = const { Cell::new(None) };
    static WANTED: RefCell<Option<Arc<Mutex<Wanted>>>> = const { RefCell::new(None) };
    /// Where the window lies now, and whether it shows.
    static PLACED: Cell<Option<Rect>> = const { Cell::new(None) };
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    /// The pointer is on the window (a leave has been asked for).
    static ON: Cell<bool> = const { Cell::new(false) };
    /// When a move was last told, and one held back since.
    static TOLD: Cell<Option<Instant>> = const { Cell::new(None) };
    static HELD: Cell<Option<Input>> = const { Cell::new(None) };
}

/// The sensor: its window's handle and what is left for its thread.
pub struct PointerSensor {
    hwnd: isize,
    wanted: Arc<Mutex<Wanted>>,
}

fn tell(input: Input) {
    if let Some(on_input) = ON_INPUT.get() {
        on_input(input);
    }
}

/// Where the pointer is on the screen now.
fn here() -> (i32, i32) {
    popup::pointer()
}

/// The two signed 16-bit numbers a mouse message carries its place in.
fn place_of(lparam: LPARAM) -> (i32, i32) {
    let word = |value: isize| {
        let low = u16::try_from(value & 0xFFFF).unwrap_or(0);
        i32::from(i16::from_ne_bytes(low.to_ne_bytes()))
    };
    (word(lparam.0), word(lparam.0 >> 16))
}

/// The screen place of a mouse message, which carries it from the
/// window's own top left: where the pointer was when it happened, not
/// where it has gone since.
fn on_screen(lparam: LPARAM) -> (i32, i32) {
    let (x, y) = place_of(lparam);
    PLACED
        .get()
        .map_or_else(here, |frame| (frame.left + x, frame.top + y))
}

fn touch() -> bool {
    // SAFETY: no arguments; reads the current message's extra information.
    from_finger_or_pen(unsafe { GetMessageExtraInfo() }.0)
}

/// Asks Windows to say when the pointer leaves the window, or (with
/// `TME_CANCEL`) not to any more.
fn track(hwnd: HWND, flags: TRACKMOUSEEVENT_FLAGS) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: u32::try_from(std::mem::size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
        dwFlags: flags,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: a valid structure for our own window.
    let _ = unsafe { TrackMouseEvent(&raw mut track) };
}

/// The pointer is no longer on the surface: said once.
fn left(hwnd: HWND) {
    if !ON.replace(false) {
        return;
    }
    // SAFETY: our own timer on our own window; harmless if none runs.
    let _ = unsafe { KillTimer(Some(hwnd), MOVE_TIMER) };
    HELD.set(None);
    tracing::info!("island: the pointer left the surface");
    tell(Input::Leave);
}

/// Takes up the shape the UI thread left: the window's place if the
/// Island's window moved, then its cut, in one call. A surface that drew
/// back from under a pointer that did not move has been left: Windows
/// only says so at the pointer's next move, so it is said here.
fn take_shape(hwnd: HWND) {
    let at = here();
    let on = |parts: &[Rect]| parts.iter().any(|part| part.contains(at.0, at.1));
    let Some((frame, parts)) = WANTED.with_borrow(|wanted| {
        let wanted = wanted.as_ref()?;
        let wanted = wanted.lock().unwrap_or_else(PoisonError::into_inner);
        Some((wanted.frame, wanted.parts.clone()))
    }) else {
        return;
    };
    let Some(frame) = frame.filter(|_| !parts.is_empty()) else {
        if SHOWN.replace(false) {
            popup::hide(hwnd);
        }
        if ON.get() {
            track(hwnd, TME_CANCEL | TME_LEAVE);
            left(hwnd);
        }
        return;
    };
    if PLACED.get() != Some(frame) {
        // Off the screen while it moves, so its cut is never somewhere it
        // was not meant for.
        if SHOWN.replace(false) {
            popup::hide(hwnd);
        }
        if popup::place(hwnd, frame).is_err() {
            return;
        }
        PLACED.set(Some(frame));
    }
    let cut: Vec<Rect> = parts
        .iter()
        .filter_map(|part| part.intersection(&frame))
        .map(|part| part.offset(-frame.left, -frame.top))
        .collect();
    popup::clip_parts(hwnd, &cut);
    if !SHOWN.replace(true) {
        popup::show(hwnd);
    }
    if ON.get() && !on(&parts) {
        track(hwnd, TME_CANCEL | TME_LEAVE);
        left(hwnd);
    }
}

/// Tells a move, but not more often than `MOVE_EVERY`: one that comes
/// sooner is held and told by a timer, so the last is never lost.
fn tell_move(hwnd: HWND, input: Input) {
    let now = Instant::now();
    if TOLD
        .get()
        .is_none_or(|told| now.duration_since(told) >= MOVE_EVERY)
    {
        TOLD.set(Some(now));
        HELD.set(None);
        tell(input);
        return;
    }
    if HELD.replace(Some(input)).is_none() {
        // SAFETY: a timer on our own window; it is killed when it fires.
        unsafe { SetTimer(Some(hwnd), MOVE_TIMER, 16, None) };
    }
}

fn tell_held() {
    if let Some(input) = HELD.take() {
        TOLD.set(Some(Instant::now()));
        tell(input);
    }
}

/// The Island's web content, for UI Automation: the window of that class
/// inside the Island's window.
fn web_content(behind: HWND) -> Option<HWND> {
    unsafe extern "system" fn find(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut name = [0u16; 64];
        // SAFETY: the buffer is valid for writes of its length.
        let length = unsafe { GetClassNameW(hwnd, &mut name) };
        let class = String::from_utf16_lossy(
            name.get(..usize::try_from(length).unwrap_or(0))
                .unwrap_or(&[]),
        );
        if class == "Chrome_RenderWidgetHostHWND" {
            // SAFETY: `found` is the address of the caller's handle, valid
            // for the length of the enumeration.
            unsafe { *(found.0 as *mut isize) = hwnd.0 as isize };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found: isize = 0;
    // SAFETY: `find` matches WNDENUMPROC; `found` outlives the call.
    let _ = unsafe { EnumChildWindows(Some(behind), Some(find), LPARAM(&raw mut found as isize)) };
    (found != 0).then_some(HWND(found as *mut _))
}

/// UI Automation or an older accessibility client asks what this window
/// is. It is nothing of its own: the question goes to the Island's web
/// content behind it, with a short wait, and its answer is ours.
fn accessible_object(wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let behind = WANTED.with_borrow(|wanted| {
        let wanted = wanted.as_ref()?;
        Some(wanted.lock().unwrap_or_else(PoisonError::into_inner).behind)
    })?;
    if behind == 0 {
        return None;
    }
    let content = web_content(HWND(behind as *mut _))?;
    let mut answer = 0usize;
    // SAFETY: a plain message to another window, given up on after a short
    // wait or at once if its thread hangs; `answer` outlives the call.
    let sent = unsafe {
        SendMessageTimeoutW(
            content,
            WM_GETOBJECT,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            OBJECT_WAIT_MS,
            Some(&raw mut answer),
        )
    };
    (sent.0 != 0 && answer != 0).then(|| LRESULT(isize::try_from(answer).unwrap_or(0)))
}

/// The high word of `wparam`, signed: how far the wheel turned.
fn wheel_delta(wparam: WPARAM) -> i32 {
    let high = u16::try_from((wparam.0 >> 16) & 0xFFFF).unwrap_or(0);
    i32::from(i16::from_ne_bytes(high.to_ne_bytes()))
}

unsafe extern "system" fn sensor_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TAKE_SHAPE => {
            take_shape(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !ON.replace(true) {
                track(hwnd, TME_LEAVE);
                // Once as the pointer comes and once as it goes: no place.
                tracing::info!("island: the pointer is on the surface");
            }
            tell_move(
                hwnd,
                Input::Move {
                    at: on_screen(lparam),
                    touch: touch(),
                },
            );
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            left(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == MOVE_TIMER => {
            // SAFETY: our own timer on our own window.
            let _ = unsafe { KillTimer(Some(hwnd), MOVE_TIMER) };
            tell_held();
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP
        | WM_MBUTTONUP => {
            // A move held back comes first, so the page knows where.
            tell_held();
            let button = match msg {
                WM_LBUTTONDOWN | WM_LBUTTONUP => Button::Left,
                WM_RBUTTONDOWN | WM_RBUTTONUP => Button::Right,
                _ => Button::Middle,
            };
            let (at, touch) = (on_screen(lparam), touch());
            tell(
                if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
                    Input::Press { button, at, touch }
                } else {
                    Input::Release { button, at, touch }
                },
            );
            LRESULT(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            // The wheel's messages carry their place from the screen's top
            // left.
            tell(Input::Wheel {
                at: place_of(lparam),
                delta: wheel_delta(wparam),
                horizontal: msg == WM_MOUSEHWHEEL,
            });
            LRESULT(0)
        }
        // A click on the Island never takes the keyboard from the app in
        // front.
        WM_MOUSEACTIVATE => LRESULT(isize::try_from(MA_NOACTIVATE).unwrap_or(3)),
        WM_GETOBJECT => accessible_object(wparam, lparam).unwrap_or_else(|| {
            // SAFETY: default handling; arguments pass through.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }),
        // SAFETY: default handling for every other message; arguments pass
        // through.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Makes the window, hidden. On the sensor's thread.
fn create_window() -> windows::core::Result<HWND> {
    // SAFETY: no arguments; the module handle of our own exe.
    let instance = unsafe { GetModuleHandleW(None) }?;
    let class_name = w!("KaleoDockSensor");
    let class = WNDCLASSW {
        lpfnWndProc: Some(sensor_proc),
        hInstance: instance.into(),
        lpszClassName: class_name,
        // SAFETY: a stock cursor; no handle of ours.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: `class` is valid for the call. A second registration fails
    // harmlessly (the class exists), so the result is not needed.
    unsafe { RegisterClassW(&raw const class) };
    // SAFETY: the class is registered above; all other arguments are plain
    // values. Layered, never activated, no taskbar button.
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
    super::frameless::adopt(hwnd)?;
    // SAFETY: plain values; `hwnd` is ours and layered. 1 in 255: the
    // window takes the pointer and shows nothing.
    unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA) }?;
    Ok(hwnd)
}

impl PointerSensor {
    /// Starts the sensor's thread and makes its window, hidden. `on_input`
    /// is called on that thread.
    ///
    /// # Errors
    /// Windows refused the window, or the thread did not start.
    pub fn start(on_input: OnInput) -> windows::core::Result<Self> {
        let wanted = Arc::new(Mutex::new(Wanted::default()));
        let theirs = Arc::clone(&wanted);
        let (made, ready) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("island sensor".into())
            .spawn(move || {
                ON_INPUT.set(Some(on_input));
                WANTED.set(Some(theirs));
                let hwnd = match create_window() {
                    Ok(hwnd) => hwnd,
                    Err(err) => {
                        let _ = made.send(Err(err));
                        return;
                    }
                };
                let _ = made.send(Ok(hwnd.0 as isize));
                let mut message = MSG::default();
                // SAFETY: a plain message loop on this thread's own queue,
                // for the life of the app.
                while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.as_bool() {
                    // SAFETY: a message this thread just took.
                    unsafe { DispatchMessageW(&raw const message) };
                }
            });
        if spawned.is_err() {
            return Err(windows::core::Error::from_thread());
        }
        let hwnd = ready
            .recv()
            .map_err(|_| windows::core::Error::from_thread())??;
        Ok(Self { hwnd, wanted })
    }

    /// Asks the sensor's thread to take up what was left. Never waits.
    fn post(&self) {
        // SAFETY: a posted message to our own window; nothing is waited for.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_TAKE_SHAPE,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

impl Sensor for PointerSensor {
    fn place(&mut self, frame: Rect, behind: isize) {
        {
            let mut wanted = self.wanted.lock().unwrap_or_else(PoisonError::into_inner);
            wanted.frame = Some(frame);
            wanted.behind = behind;
            wanted.parts.clear();
        }
        self.post();
    }

    fn cover(&mut self, parts: &[Rect]) {
        {
            let mut wanted = self.wanted.lock().unwrap_or_else(PoisonError::into_inner);
            wanted.parts.clear();
            wanted.parts.extend_from_slice(parts);
        }
        self.post();
    }
}
