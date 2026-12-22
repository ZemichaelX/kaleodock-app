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
//! For UI Automation (a screen reader asking what is under the pointer)
//! the window is not the end of the road. Asked what it is, it answers
//! with nothing of its own and one child: the Island's web content, by
//! its window (`reader`). UI Automation takes that window's own tree from
//! there, so what is under the pointer is the Island's button, not an
//! empty pane. The keyboard's way through the Island does not come by
//! here at all: it is the web content's own.

use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_CANCEL, TME_LEAVE, TRACKMOUSEEVENT, TRACKMOUSEEVENT_FLAGS, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumChildWindows, GetClassNameW,
    GetMessageExtraInfo, GetMessageW, IDC_ARROW, KillTimer, LWA_ALPHA, LoadCursorW, MA_NOACTIVATE,
    MSG, PostMessageW, RegisterClassW, SetLayeredWindowAttributes, SetTimer, WM_APP, WM_GETOBJECT,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WindowFromPoint,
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
/// back from under a pointer that did not move has been left, and one
/// that grew under it has the pointer: Windows only says so at the
/// pointer's next move, so both are said here.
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
    } else if !ON.get() && on(&parts) && under_pointer(hwnd, at) {
        // And one that grew under a pointer that did not move has it now.
        came(hwnd);
        tell_move(hwnd, Input::Move { at, touch: false });
    }
}

/// Whether this window is the one Windows finds at `at` on the screen.
fn under_pointer(hwnd: HWND, at: (i32, i32)) -> bool {
    // SAFETY: a plain call with a point by value.
    unsafe { WindowFromPoint(POINT { x: at.0, y: at.1 }) == hwnd }
}

/// The pointer is on the surface: said once, and Windows is asked to say
/// when it leaves.
fn came(hwnd: HWND) {
    if ON.replace(true) {
        return;
    }
    track(hwnd, TME_LEAVE);
    // Once as the pointer comes and once as it goes: no place.
    tracing::info!("island: the pointer is on the surface");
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

/// UI Automation asks what this window is: nothing of its own, with the
/// Island's web content as its child (`reader`). Any other accessibility
/// question gets Windows' own answer for a bare window.
fn accessible_object(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    // The object asked for is in the low 32 bits.
    let asked = i32::from_ne_bytes(u32::try_from(lparam.0 & 0xFFFF_FFFF).ok()?.to_ne_bytes());
    if asked != reader::ROOT {
        return None;
    }
    let behind = WANTED.with_borrow(|wanted| {
        let wanted = wanted.as_ref()?;
        Some(wanted.lock().unwrap_or_else(PoisonError::into_inner).behind)
    })?;
    if behind == 0 {
        return None;
    }
    let content = web_content(HWND(behind as *mut _))?;
    Some(reader::answer(hwnd, wparam, lparam, content))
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
            came(hwnd);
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
        WM_GETOBJECT => accessible_object(hwnd, wparam, lparam).unwrap_or_else(|| {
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
            // No title: a screen reader has nothing to read out for it.
            w!(""),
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

/// The sensor's window as UI Automation sees it. Two small providers: the
/// window itself, which is nothing but the parent of one child, and that
/// child, which stands for the Island's web content by its window. UI
/// Automation then asks that window for its own tree (the page's buttons),
/// in whatever process it lives. Neither holds anything but two window
/// handles, so UI Automation may call them from any thread.
///
/// `#[implement]` generates code that trips two pedantic lints
/// (`inline(always)` and `as` pointer casts); they are allowed for the
/// generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod reader {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::System::Com::SAFEARRAY;
    use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
    use windows::Win32::System::Variant::{VARIANT, VT_I4};
    use windows::Win32::UI::Accessibility::{
        IRawElementProviderFragment, IRawElementProviderFragment_Impl,
        IRawElementProviderFragmentRoot, IRawElementProviderFragmentRoot_Impl,
        IRawElementProviderSimple, IRawElementProviderSimple_Impl, NavigateDirection,
        NavigateDirection_FirstChild, NavigateDirection_LastChild, NavigateDirection_Parent,
        ProviderOptions, ProviderOptions_ServerSideProvider, UIA_PATTERN_ID, UIA_PROPERTY_ID,
        UiaAppendRuntimeId, UiaHostProviderFromHwnd, UiaRect, UiaReturnRawElementProvider,
        UiaRootObjectId,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    use windows::core::{Error, IUnknown, IUnknownImpl, Result, implement};

    /// What UI Automation asks a window for when it wants its tree.
    pub(super) const ROOT: i32 = UiaRootObjectId;

    /// Success with nothing to give: how a provider says "none".
    fn none<T>() -> Result<T> {
        Err(Error::empty())
    }

    /// The sensor's window: nothing of its own.
    #[implement(
        IRawElementProviderSimple,
        IRawElementProviderFragment,
        IRawElementProviderFragmentRoot
    )]
    struct Window {
        sensor: isize,
        content: isize,
    }

    /// The Island's web content, as the sensor window's one child.
    #[implement(IRawElementProviderSimple, IRawElementProviderFragment)]
    struct Content {
        sensor: isize,
        content: isize,
    }

    impl Window_Impl {
        fn child(&self) -> IRawElementProviderFragment {
            Content {
                sensor: self.sensor,
                content: self.content,
            }
            .into()
        }
    }

    impl IRawElementProviderSimple_Impl for Window_Impl {
        fn ProviderOptions(&self) -> Result<ProviderOptions> {
            Ok(ProviderOptions_ServerSideProvider)
        }
        fn GetPatternProvider(&self, _pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
            none()
        }
        fn GetPropertyValue(&self, _property: UIA_PROPERTY_ID) -> Result<VARIANT> {
            Ok(VARIANT::default())
        }
        fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
            // SAFETY: a plain call; Windows checks the handle.
            unsafe { UiaHostProviderFromHwnd(HWND(self.sensor as *mut _)) }
        }
    }

    impl IRawElementProviderFragment_Impl for Window_Impl {
        fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
            if direction == NavigateDirection_FirstChild || direction == NavigateDirection_LastChild
            {
                Ok(self.child())
            } else {
                none()
            }
        }
        fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
            // A window's own provider has none: its window names it.
            Ok(std::ptr::null_mut())
        }
        fn BoundingRectangle(&self) -> Result<UiaRect> {
            // Its window says where it is.
            Ok(UiaRect::default())
        }
        fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
            Ok(std::ptr::null_mut())
        }
        fn SetFocus(&self) -> Result<()> {
            Ok(())
        }
        fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
            Ok(self.to_interface())
        }
    }

    impl IRawElementProviderFragmentRoot_Impl for Window_Impl {
        fn ElementProviderFromPoint(
            &self,
            _x: f64,
            _y: f64,
        ) -> Result<IRawElementProviderFragment> {
            // Whatever is there is the Island's: its content says what.
            Ok(self.child())
        }
        fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
            none()
        }
    }

    impl IRawElementProviderSimple_Impl for Content_Impl {
        fn ProviderOptions(&self) -> Result<ProviderOptions> {
            Ok(ProviderOptions_ServerSideProvider)
        }
        fn GetPatternProvider(&self, _pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
            none()
        }
        fn GetPropertyValue(&self, _property: UIA_PROPERTY_ID) -> Result<VARIANT> {
            Ok(VARIANT::default())
        }
        fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
            // The web content's own window: UI Automation takes its tree
            // from there.
            // SAFETY: a plain call; Windows checks the handle.
            unsafe { UiaHostProviderFromHwnd(HWND(self.content as *mut _)) }
        }
    }

    impl IRawElementProviderFragment_Impl for Content_Impl {
        fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
            if direction == NavigateDirection_Parent {
                Ok(Window {
                    sensor: self.sensor,
                    content: self.content,
                }
                .into())
            } else {
                none()
            }
        }
        fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
            // "Append to the window's own", then one number of ours.
            // SAFETY: a new array of two 32-bit numbers, filled below.
            let array = unsafe { SafeArrayCreateVector(VT_I4, 0, 2) };
            if array.is_null() {
                return none();
            }
            let parts = [i32::try_from(UiaAppendRuntimeId).unwrap_or(3), 1];
            for (index, part) in (0i32..).zip(parts.iter()) {
                // SAFETY: `array` holds two elements; both pointers are
                // valid for the call.
                unsafe {
                    SafeArrayPutElement(array, &raw const index, std::ptr::from_ref(part).cast())
                }?;
            }
            Ok(array)
        }
        fn BoundingRectangle(&self) -> Result<UiaRect> {
            let mut rect = RECT::default();
            // SAFETY: `rect` is a valid out-pointer; Windows checks the
            // handle.
            unsafe { GetWindowRect(HWND(self.content as *mut _), &raw mut rect) }?;
            Ok(UiaRect {
                left: f64::from(rect.left),
                top: f64::from(rect.top),
                width: f64::from(rect.right - rect.left),
                height: f64::from(rect.bottom - rect.top),
            })
        }
        fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
            Ok(std::ptr::null_mut())
        }
        fn SetFocus(&self) -> Result<()> {
            Ok(())
        }
        fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
            Ok(Window {
                sensor: self.sensor,
                content: self.content,
            }
            .into())
        }
    }

    /// The answer to UI Automation's question for the sensor's window
    /// (`hwnd`), whose one child is the web content's window (`content`).
    pub(super) fn answer(hwnd: HWND, wparam: WPARAM, lparam: LPARAM, content: HWND) -> LRESULT {
        let window: IRawElementProviderSimple = Window {
            sensor: hwnd.0 as isize,
            content: content.0 as isize,
        }
        .into();
        // SAFETY: the message's own arguments, and a provider that lives
        // as long as UI Automation holds it.
        unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &window) }
    }
}
