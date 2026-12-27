//! The window of [`crate::starting`]: a layered, click-through window with
//! no web view that never takes the keyboard, on a thread of its own, so a
//! start that keeps the UI thread busy can still say so.
//!
//! The thread sleeps until the card is due or the start is over, whichever
//! comes first; most starts are over in a second and never make a window.

use std::cell::Cell;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use taskbar_guard::SHOW_EVENT_NAME;
use tracing::{info, warn};
use windows::Win32::Foundation::{
    COLORREF, HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WAIT_EVENT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, AddFontMemResourceEx, BI_RGB, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, COLOR_WINDOW, COLOR_WINDOWTEXT,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GdiFlush, GetSysColor, GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, OUT_TT_PRECIS,
    RemoveFontMemResourceEx, SYS_COLOR_INDEX, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    TextOutW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EVENT_SYSTEM_ALERT, HTTRANSPARENT, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    OBJID_WINDOW, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW, SW_SHOWNOACTIVATE,
    ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_DISPLAYCHANGE, WM_NCHITTEST, WM_SETTINGCHANGE,
    WM_SYSCOLORCHANGE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::instance::NamedEvent;
use super::{cover, frameless, monitor, startup, text_size, theme};
use crate::appbar::{Edge, Rect, to_px};
use crate::page_scale;
use crate::shadow::ShadowBitmap;
use crate::starting::{Card, Due, Look, TEXT_SIZE, lines, paint, words};

/// Funnel Sans at weight 500, its Latin letters only, under a name of its
/// own (SIL OFL 1.1, `starting/OFL.txt`). The pages' fonts are inside the
/// web views, which is what this window can't wait for.
static FUNNEL_SANS: &[u8] = include_bytes!("../starting/funnel-sans.ttf");
const FUNNEL_NAME: PCWSTR = w!("Kaleo Starting");
const FALLBACK_NAME: PCWSTR = w!("Segoe UI");

/// Tells the thread that the start is over.
#[derive(Debug, Clone, Copy)]
struct Over(HANDLE);
// SAFETY: a kernel event handle, valid on every thread; it is never closed,
// so it stays valid for the life of the process.
unsafe impl Send for Over {}
// SAFETY: as above.
unsafe impl Sync for Over {}

static OVER: Mutex<Option<Over>> = Mutex::new(None);
/// Where the dock will be, once the settings are read.
static EDGE: Mutex<Edge> = Mutex::new(Edge::Bottom);

/// Watches this start: shows the card if it is due before [`over`]. Returns
/// at once. `by_hand`: the user started it; `first`: nothing is warm yet.
pub fn watch(by_hand: bool, first: bool) {
    // SAFETY: an unnamed event that stays set once it is; never closed.
    let event = match unsafe { CreateEventW(None, true, false, None) } {
        Ok(event) => Over(event),
        Err(err) => {
            warn!(%err, "starting: no event; a slow start says nothing");
            return;
        }
    };
    *OVER.lock().unwrap_or_else(PoisonError::into_inner) = Some(event);
    let spawned = std::thread::Builder::new()
        .name("starting".into())
        .spawn(move || run(event, by_hand, first));
    if let Err(err) = spawned {
        warn!(%err, "starting: no thread; a slow start says nothing");
    }
}

/// The dock's edge, as the settings have it.
pub fn dock_edge(edge: Edge) {
    *EDGE.lock().unwrap_or_else(PoisonError::into_inner) = edge;
}

/// The card's window, while there is one.
static CARD: Mutex<Option<isize>> = Mutex::new(None);

/// Where the card is on the screen, its shadow with it, while it shows.
#[must_use]
pub fn card() -> Option<Rect> {
    let hwnd = (*CARD.lock().unwrap_or_else(PoisonError::into_inner))?;
    super::behind::place_of(HWND(hwnd as *mut core::ffi::c_void))
}

/// The dock is there, or it won't come: the card goes, or never shows.
pub fn over() {
    if let Some(Over(event)) = *OVER.lock().unwrap_or_else(PoisonError::into_inner) {
        // SAFETY: our event, never closed.
        let _ = unsafe { SetEvent(event) };
    }
}

fn age() -> Duration {
    Duration::from_millis(startup::process_age_ms().unwrap_or(0))
}

fn run(over: Over, by_hand: bool, first: bool) {
    // A second click while this copy starts: the other copy sets it. The
    // running dock answers it once it listens, so it is set again at the end.
    let show = NamedEvent::create(SHOW_EVENT_NAME).ok();
    let mut due = Due::new(by_hand);
    let mut clicked = false;
    let mut window: Option<Window> = None;
    loop {
        let wait = match (&window, due.within(age())) {
            (None, Some(left)) => left,
            _ => Duration::MAX,
        };
        // Heard once: from then on it is only owed an answer.
        let listens = show.as_ref().filter(|_| !clicked);
        match wait_for(over, listens, wait) {
            Woke::Over => break,
            Woke::Clicked => {
                clicked = true;
                due.clicked(age());
            }
            Woke::Message => {
                pump();
                if CHANGED.take()
                    && let Some(window) = &window
                {
                    window.draw(first);
                }
            }
            Woke::Due => match Window::show(first) {
                Ok(Some(shown)) => window = Some(shown),
                Ok(None) => break,
                Err(err) => {
                    warn!(%err, "starting: no window; a slow start says nothing");
                    break;
                }
            },
        }
    }
    if window.take().is_some() {
        info!(at_ms = age().as_millis(), "starting: the card is gone");
    }
    if clicked && let Some(show) = &show {
        show.set();
    }
}

enum Woke {
    Over,
    Clicked,
    Message,
    Due,
}

fn wait_for(over: Over, show: Option<&NamedEvent>, wait: Duration) -> Woke {
    let mut handles = vec![over.0];
    handles.extend(show.map(NamedEvent::raw));
    let ms = if wait == Duration::MAX {
        INFINITE
    } else {
        u32::try_from(wait.as_millis()).unwrap_or(INFINITE)
    };
    // SAFETY: every handle is open for the length of the wait.
    let woke = unsafe {
        MsgWaitForMultipleObjectsEx(Some(&handles), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
    };
    let nth = |at: u32| WAIT_EVENT(WAIT_OBJECT_0.0 + at);
    let count = u32::try_from(handles.len()).unwrap_or(1);
    if woke == nth(0) {
        Woke::Over
    } else if woke == nth(count) {
        Woke::Message
    } else if count == 2 && woke == nth(1) {
        Woke::Clicked
    } else if woke == windows::Win32::Foundation::WAIT_TIMEOUT {
        Woke::Due
    } else {
        // A wait that fails would spin: nothing is said instead.
        Woke::Over
    }
}

fn pump() {
    let mut message = MSG::default();
    // SAFETY: `message` outlives both calls; this thread's own queue.
    while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        // SAFETY: a message just taken from the queue.
        unsafe { DispatchMessageW(&raw const message) };
    }
}

thread_local! {
    /// The screen, its scale or the colours changed: draw it again.
    static CHANGED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // Clicks go to what is under it.
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => CHANGED.set(true),
        _ => {}
    }
    // SAFETY: default handling; the arguments pass through.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

struct Window {
    hwnd: HWND,
    font: Font,
}

impl Window {
    /// Makes and shows it. `None` where a full-screen app is in front: it
    /// stays out of its way.
    fn show(first: bool) -> windows::core::Result<Option<Self>> {
        // SAFETY: this thread only: windows and screens are measured, and its
        // own window is placed, in real pixels.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if cover::fullscreen_in_front() {
            info!("starting: slow, and a full-screen app is in front; nothing is shown");
            return Ok(None);
        }
        // SAFETY: no arguments; the module handle of our own exe.
        let instance = unsafe { GetModuleHandleW(None) }?;
        let class_name = w!("KaleoDockStarting");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        // SAFETY: `class` is valid for the call.
        unsafe { RegisterClassW(&raw const class) };
        // What a screen reader says is the window's name.
        let title = HSTRING::from(words(first).join(" "));
        // SAFETY: the class is registered above; `title` outlives the call.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                class_name,
                &title,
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
        let window = Self {
            hwnd,
            font: Font::load(),
        };
        frameless::adopt(hwnd)?;
        window.draw(first);
        // SAFETY: our live window, shown without taking the keyboard. The
        // return value is the old visibility.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        *CARD.lock().unwrap_or_else(PoisonError::into_inner) = Some(hwnd.0 as isize);
        // SAFETY: our live window; tells screen readers to say its name.
        unsafe {
            NotifyWinEvent(
                EVENT_SYSTEM_ALERT,
                hwnd,
                OBJID_WINDOW.0,
                CHILDID_SELF.cast_signed(),
            );
        };
        info!(
            at_ms = age().as_millis(),
            first,
            font = window.font.said(),
            "starting: slow, so a card says so"
        );
        Ok(Some(window))
    }

    /// Draws it for the screen, scale and colours as they are now.
    fn draw(&self, first: bool) {
        let Some((screen, scale)) = monitor::primary_monitor() else {
            return;
        };
        let work = monitor::work_area(screen).unwrap_or(screen);
        let edge = *EDGE.lock().unwrap_or_else(PoisonError::into_inner);
        text_size::changed();
        let scale = page_scale::of("starting", scale, text_size::now(), work);
        if let Err(err) = self.put(first, work, edge, scale) {
            warn!(%err, "starting: the card was not drawn");
        }
    }

    fn put(&self, first: bool, work: Rect, edge: Edge, scale: f64) -> windows::core::Result<()> {
        let mut text = Text::new(self.font.name(), scale)?;
        let lines = lines(
            words(first),
            |line| text.measure(line).cx,
            work.width(),
            scale,
        );
        let sizes: Vec<SIZE> = lines.iter().map(|line| text.measure(line)).collect();
        let widest = sizes.iter().map(|size| size.cx).max().unwrap_or(0);
        let high = sizes.iter().map(|size| size.cy).max().unwrap_or(0);
        let card = Card::around(widest, high, lines.len(), scale);
        let cover = text.cover(&card, &lines)?;
        let bitmap = paint(&card, &cover, &look(), scale);
        present(self.hwnd, &bitmap, card.place(edge, work, scale))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        *CARD.lock().unwrap_or_else(PoisonError::into_inner) = None;
        // SAFETY: our window, destroyed once, on the thread that made it.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// The colours the app has now.
fn look() -> Look {
    if theme::high_contrast() {
        return Look::contrast(system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
    }
    if theme::apps_use_dark() {
        Look::DARK
    } else {
        Look::LIGHT
    }
}

fn system(index: SYS_COLOR_INDEX) -> [u8; 3] {
    // SAFETY: takes and returns plain values.
    let [r, g, b, _] = unsafe { GetSysColor(index) }.to_le_bytes();
    [r, g, b]
}

/// Funnel Sans, for this process only and only while the window is there.
struct Font(HANDLE);

impl Font {
    fn load() -> Self {
        let mut count = 0;
        // SAFETY: the bytes are static and their length is theirs; `count`
        // outlives the call. Windows keeps a copy of its own.
        let handle = unsafe {
            AddFontMemResourceEx(
                FUNNEL_SANS.as_ptr().cast(),
                u32::try_from(FUNNEL_SANS.len()).unwrap_or(0),
                None,
                &raw mut count,
            )
        };
        Self(if count == 0 {
            HANDLE::default()
        } else {
            handle
        })
    }

    fn name(&self) -> PCWSTR {
        if self.0.is_invalid() {
            FALLBACK_NAME
        } else {
            FUNNEL_NAME
        }
    }

    fn said(&self) -> &'static str {
        if self.0.is_invalid() {
            "Segoe UI"
        } else {
            "Funnel Sans"
        }
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: added above, removed once.
            let _ = unsafe { RemoveFontMemResourceEx(self.0) };
        }
    }
}

/// A memory DC with the card's font, to measure and draw its words.
struct Text {
    dc: HDC,
    font: HFONT,
    before: HGDIOBJ,
}

impl Text {
    fn new(name: PCWSTR, scale: f64) -> windows::core::Result<Self> {
        // SAFETY: no arguments; a DC compatible with the screen.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        // Negative: the letters' own size, not that of their line. Smoothed
        // in grey, as the card's own alpha is what blends them.
        // SAFETY: `name` is a static string; the rest are plain values.
        let font = unsafe {
            CreateFontW(
                -to_px(TEXT_SIZE, scale),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                name,
            )
        };
        // SAFETY: both are ours and alive; put back in `drop`.
        let before = unsafe { SelectObject(dc, font.into()) };
        Ok(Self { dc, font, before })
    }

    fn measure(&self, line: &str) -> SIZE {
        let text: Vec<u16> = line.encode_utf16().collect();
        let mut size = SIZE::default();
        // SAFETY: `text` and `size` outlive the call.
        let _ = unsafe { GetTextExtentPoint32W(self.dc, &text, &raw mut size) };
        size
    }

    /// How much of each of the card's pixels `lines` cover: drawn white on
    /// black, so what each pixel shows is its cover.
    fn cover(&mut self, card: &Card, lines: &[String]) -> windows::core::Result<Vec<u8>> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
                biWidth: card.width,
                biHeight: -card.height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the bitmap; `bits` receives its pixels.
        let bitmap = unsafe {
            CreateDIBSection(
                Some(self.dc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }?;
        // SAFETY: both are ours and alive; put back below.
        let before = unsafe { SelectObject(self.dc, bitmap.into()) };
        // SAFETY: a plain setting of our own DC, as is the next.
        unsafe { SetBkMode(self.dc, TRANSPARENT) };
        // SAFETY: as above.
        unsafe { SetTextColor(self.dc, COLORREF(0x00FF_FFFF)) };
        let (x, mut y) = card.text;
        for line in lines {
            let text: Vec<u16> = line.encode_utf16().collect();
            // SAFETY: `text` outlives the call; our own DC.
            let _ = unsafe { TextOutW(self.dc, x, y, &text) };
            y += card.line;
        }
        // SAFETY: no arguments; GDI is done with the pixels after it.
        let _ = unsafe { GdiFlush() };
        let pixels = usize::try_from(card.width * card.height).unwrap_or(0);
        // SAFETY: a 32-bit bitmap of `width` x `height` has four bytes for
        // each pixel, and lives until it is deleted below.
        let drawn = unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), pixels * 4) };
        // Grey, so any of its three colours; green.
        let cover = drawn.iter().skip(1).step_by(4).copied().collect();
        // SAFETY: what was there before goes back in.
        unsafe { SelectObject(self.dc, before) };
        // SAFETY: ours, out of the DC, deleted once.
        let _ = unsafe { DeleteObject(bitmap.into()) };
        Ok(cover)
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        // SAFETY: what was there before goes back in.
        unsafe { SelectObject(self.dc, self.before) };
        // SAFETY: ours, out of the DC, deleted once.
        let _ = unsafe { DeleteObject(self.font.into()) };
        // SAFETY: ours, deleted once.
        let _ = unsafe { DeleteDC(self.dc) };
    }
}

/// Hands the picture to Windows, with the card at `at` on the screen.
fn present(hwnd: HWND, picture: &ShadowBitmap, at: Rect) -> windows::core::Result<()> {
    let surface = super::shadow::Surface::new(picture)?;
    let blend = BLENDFUNCTION {
        BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or_default(),
        SourceConstantAlpha: 255,
        AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
        ..Default::default()
    };
    let corner = POINT {
        x: at.left - picture.glass_x,
        y: at.top - picture.glass_y,
    };
    let size = SIZE {
        cx: picture.width,
        cy: picture.height,
    };
    let origin = POINT::default();
    // SAFETY: every pointer is to a local that outlives the call; the DC
    // holds a 32-bit premultiplied bitmap of exactly `size`.
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            None,
            Some(&raw const corner),
            Some(&raw const size),
            Some(surface.dc),
            Some(&raw const origin),
            COLORREF(0),
            Some(&raw const blend),
            ULW_ALPHA,
        )
    }
}
