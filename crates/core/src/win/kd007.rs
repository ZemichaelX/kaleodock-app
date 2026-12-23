//! KD-007 split (diagnostic only, never lands): `KALEO_KD007` = a, b, c
//! or d picks what the dock does one second after it is shown.
//! a: read rows 0 to 8 of its own surface and log them.
//! b: fill its own surface with magenta.
//! c: clear it then, instead of inside `WM_WINDOWPOSCHANGED`, and log the
//!    messages it got before and after.
//! d: the dock is made with no redirection surface (`surfaces::builder`).
//! Every variant lists the windows under the dock's top-left corner.
#![allow(
    clippy::multiple_unsafe_ops_per_block,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::missing_panics_doc
)]

use std::fmt::Write as _;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tracing::info;
use windows::Win32::Foundation::{COLORREF, GetLastError, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CLR_INVALID, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DCX_CACHE,
    DCX_WINDOW, DeleteDC, DeleteObject, FillRect, GetDCEx, GetPixel, HDC, HGDIOBJ, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::BOOL;

/// The variant asked for, if any.
#[must_use]
pub fn variant() -> Option<char> {
    std::env::var("KALEO_KD007")
        .ok()
        .and_then(|v| v.chars().next())
        .filter(|c| matches!(c, 'a' | 'b' | 'c' | 'd' | 'e'))
}

struct Messages {
    begun: Instant,
    shown_ms: Option<u128>,
    cleared_ms: Option<u128>,
    seen: Vec<(u128, u32)>,
}

static MESSAGES: Mutex<Option<Messages>> = Mutex::new(None);

/// Starts the message log (variant c), from the window's adoption.
pub fn begin_log() {
    if variant() == Some('c') {
        *MESSAGES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Messages {
            begun: Instant::now(),
            shown_ms: None,
            cleared_ms: None,
            seen: Vec::new(),
        });
    }
}

/// One message the dock window got.
pub fn seen(msg: u32) {
    if let Ok(mut log) = MESSAGES.try_lock()
        && let Some(log) = log.as_mut()
        && log.seen.len() < 20_000
    {
        let ms = log.begun.elapsed().as_millis();
        log.seen.push((ms, msg));
    }
}

/// Whether `WM_WINDOWPOSCHANGED` leaves the clear out (variant c).
#[must_use]
pub fn clear_later() -> bool {
    variant() == Some('c')
}

/// Called right after the dock is shown.
pub fn after_shown(hwnd: HWND) {
    let Some(which) = variant() else { return };
    if let Ok(mut log) = MESSAGES.lock()
        && let Some(log) = log.as_mut()
    {
        log.shown_ms = Some(log.begun.elapsed().as_millis());
    }
    let raw = hwnd.0 as isize;
    info!(variant = %which, "kd007: the dock is shown; acting in 1 s");
    let _ = std::thread::Builder::new()
        .name("kd007".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            let hwnd = HWND(raw as *mut _);
            windows_under(hwnd);
            read_rows(hwnd, "before");
            match which {
                'b' => fill(hwnd, COLORREF(0x00FF_00FF)),
                'c' => {
                    if let Ok(mut log) = MESSAGES.lock()
                        && let Some(log) = log.as_mut()
                    {
                        log.cleared_ms = Some(log.begun.elapsed().as_millis());
                    }
                    fill(hwnd, COLORREF(0));
                    dump("between the show and the clear", |ms, l| {
                        l.shown_ms.is_some_and(|s| ms >= s) && l.cleared_ms.is_some_and(|c| ms < c)
                    });
                }
                _ => {}
            }
            read_rows(hwnd, "after");
            info!(variant = %which, "kd007: done");
            if which == 'c' {
                std::thread::sleep(Duration::from_secs(4));
                dump("in the 4 s after the clear", |ms, l| {
                    l.cleared_ms.is_some_and(|c| ms >= c)
                });
                read_rows(hwnd, "4 s after the clear");
                info!("kd007: after-clear log done");
            }
        });
}

fn dump(what: &str, keep: impl Fn(u128, &Messages) -> bool) {
    let log = MESSAGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(log) = log.as_ref() else { return };
    let mut counts = std::collections::BTreeMap::<u32, (u32, u128)>::new();
    let mut order = String::new();
    for (ms, msg) in log.seen.iter().filter(|(ms, _)| keep(*ms, log)) {
        let entry = counts.entry(*msg).or_insert((0, *ms));
        entry.0 += 1;
        if order.len() < 3000 {
            let _ = write!(order, "{ms}:{msg:#06x} ");
        }
    }
    let mut summary = String::new();
    for (msg, (n, first)) in &counts {
        let _ = write!(summary, "{msg:#06x}x{n}@{first} ");
    }
    info!(what, shown_ms = ?log.shown_ms, cleared_ms = ?log.cleared_ms, summary, order, "kd007: messages");
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call.
    let _ = unsafe { GetWindowRect(hwnd, &raw mut rect) };
    rect
}

fn fill(hwnd: HWND, colour: COLORREF) {
    let r = window_rect(hwnd);
    let whole = RECT {
        left: 0,
        top: 0,
        right: r.right - r.left,
        bottom: r.bottom - r.top,
    };
    // SAFETY: a window DC of our own window, released below; the brush is
    // deleted after use.
    unsafe {
        let dc = GetDCEx(Some(hwnd), None, DCX_WINDOW | DCX_CACHE);
        let brush = CreateSolidBrush(colour);
        let done = FillRect(dc, &raw const whole, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
        ReleaseDC(Some(hwnd), dc);
        info!(
            colour = format!("{:06X}", colour.0),
            done,
            dc_invalid = dc.is_invalid(),
            "kd007: filled the surface"
        );
    }
}

fn row_text(dc: HDC, y: i32, width: i32) -> (u32, String) {
    let mut text = String::new();
    let mut read = 0;
    for x in [
        0,
        1,
        3,
        8,
        16,
        width / 4,
        width / 2,
        width * 3 / 4,
        width - 17,
        width - 9,
        width - 4,
        width - 1,
    ] {
        // SAFETY: `dc` is valid for the caller's use.
        let c = unsafe { GetPixel(dc, x, y) };
        if c == COLORREF(CLR_INVALID) {
            let _ = write!(text, "{x}:-- ");
        } else {
            read += 1;
            // COLORREF is 0x00BBGGRR.
            let _ = write!(
                text,
                "{x}:{:02X}{:02X}{:02X} ",
                c.0 & 0xFF,
                (c.0 >> 8) & 0xFF,
                (c.0 >> 16) & 0xFF
            );
        }
    }
    (read, text)
}

fn read_rows(hwnd: HWND, when: &str) {
    let r = window_rect(hwnd);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    // SAFETY: GDI on our own window's DC and on a memory DC and bitmap
    // made here; all released or deleted below.
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let dc = GetDCEx(Some(hwnd), None, DCX_WINDOW | DCX_CACHE);
        let mut total = 0;
        for y in 0..=8 {
            let (read, text) = row_text(dc, y, width);
            total += read;
            info!(when, source = "window DC", y, read, colours = %text, "kd007: row");
        }
        if total == 0 {
            info!(when, error = ?GetLastError(), "kd007: the window DC is unreadable (read=0)");
        }
        // The same rows copied out with BitBlt.
        let mem = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, width, 9);
        let old = SelectObject(mem, HGDIOBJ(bitmap.0));
        let copied = BitBlt(mem, 0, 0, width, 9, Some(dc), 0, 0, SRCCOPY);
        let mut total = 0;
        for y in 0..=8 {
            let (read, text) = row_text(mem, y, width);
            total += read;
            info!(when, source = "BitBlt copy", y, read, colours = %text, "kd007: row");
        }
        info!(
            when,
            copied = copied.is_ok(),
            read = total,
            ex_style = format!("{ex:#x}"),
            style = format!("{style:#x}"),
            width,
            height,
            "kd007: rows read"
        );
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem);
        ReleaseDC(Some(hwnd), dc);
    }
}

struct Under {
    x: i32,
    y: i32,
    ours: u32,
    n: u32,
    lines: Vec<String>,
}

unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `Under` passed to EnumWindows below.
    let under = unsafe { &mut *(lparam.0 as *mut Under) };
    under.n += 1;
    // SAFETY: plain reads of a window handed to us by Windows.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let r = window_rect(hwnd);
        if under.x < r.left || under.x >= r.right || under.y < r.top || under.y >= r.bottom {
            return BOOL(1);
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class);
        let class = String::from_utf16_lossy(&class[..usize::try_from(len).unwrap_or(0)]);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        under.lines.push(format!(
            "#{} {} {} ex={ex:#x} {},{}-{},{}",
            under.n,
            if pid == under.ours { "ours" } else { "other" },
            class,
            r.left,
            r.top,
            r.right,
            r.bottom
        ));
    }
    BOOL(1)
}

fn windows_under(dock: HWND) {
    let r = window_rect(dock);
    for (x, y) in [(r.left + 3, r.top + 3), (r.right - 4, r.top + 3)] {
        let mut under = Under {
            x,
            y,
            // SAFETY: no arguments.
            ours: unsafe { GetCurrentProcessId() },
            n: 0,
            lines: Vec::new(),
        };
        // SAFETY: `each` only reads windows; `under` outlives the call.
        let _ = unsafe { EnumWindows(Some(each), LPARAM(std::ptr::from_mut(&mut under) as isize)) };
        info!(x, y, dock = format!("{:#x}", dock.0 as usize), windows = %under.lines.join(" | "), "kd007: windows under the point, top first");
    }
}
