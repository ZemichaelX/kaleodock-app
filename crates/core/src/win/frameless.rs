//! The one shape every window of ours has (docs/windows.md): a bare
//! rectangle that is all client area. No caption, no sizing frame, no
//! system menu, no minimise or maximise box, no edge; a tool window that a
//! click never activates. Nothing is left for Windows to draw around or
//! over the content, whatever it is asked to do: a hit test, an activation
//! change, a new title, a region, a theme change.
//!
//! A window is made frameless once, right after it is created and before
//! it is first shown ([`adopt`]). From then on a subclass holds the shape:
//! a style change from anywhere (the window library rewrites styles when a
//! flag of its own changes) is corrected before it lands
//! (`WM_STYLECHANGING`), and the non-client messages that could still
//! paint or size a frame are answered here and never reach the default
//! procedure.
//!
//! What still takes the keyboard (a menu, a panel, the dock's shortcut)
//! asks for it explicitly (`popup::take_foreground`); a click never gives
//! it.
//!
//! One window is more like an app's ([`adopt_as`]): the license window. It
//! doesn't stand above the others, so a click on what shows of it has to
//! bring it forward, and while no dock runs it is all there is of Kaleo Dock:
//! then it has a button on Windows' taskbar and stands in Alt+Tab (KD-350).

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMWA_ALLOW_NCPAINT, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
    DWMWA_NCRENDERING_POLICY, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, HTBORDER, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTCLOSE, HTGROWBOX, HTHELP, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTSYSMENU, IDC_ARROW,
    LoadCursorW, MA_NOACTIVATE, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE, SC_MOUSEMENU, SC_MOVE,
    SC_SIZE, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SWP_NOZORDER, SetCursor, SetWindowLongPtrW, SetWindowPos, WM_DWMCOMPOSITIONCHANGED,
    WM_MOUSEACTIVATE, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCPAINT,
    WM_SETCURSOR, WM_STYLECHANGING, WM_SYSCOMMAND, WM_THEMECHANGED, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
    WS_EX_NOACTIVATE, WS_EX_STATICEDGE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_HSCROLL,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VSCROLL,
};

const SUBCLASS_ID: usize = 0x4B44_4652; // "KDFR"

/// Undocumented messages the themed frame is drawn with (uxtheme's caption
/// and frame); answered like `WM_NCPAINT`.
const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
const WM_NCUAHDRAWFRAME: u32 = 0x00AF;

/// Styles a window of ours never has: everything that makes a frame, a
/// caption or its buttons, a system menu, or scroll bars.
const NO_STYLE: u32 = WS_CAPTION.0
    | WS_BORDER.0
    | WS_DLGFRAME.0
    | WS_THICKFRAME.0
    | WS_SYSMENU.0
    | WS_MINIMIZEBOX.0
    | WS_MAXIMIZEBOX.0
    | WS_HSCROLL.0
    | WS_VSCROLL.0
    | WS_CHILD.0;
/// Styles it always has: a pop-up, the plain top-level window.
const STYLE: u32 = WS_POPUP.0;
/// Extended styles it never has: edges, a modal frame, a taskbar button.
const NO_EX_STYLE: u32 = WS_EX_WINDOWEDGE.0
    | WS_EX_CLIENTEDGE.0
    | WS_EX_STATICEDGE.0
    | WS_EX_DLGMODALFRAME.0
    | WS_EX_APPWINDOW.0;
/// Extended styles it always has: out of Alt+Tab and the taskbar, and
/// never activated by a click.
const EX_STYLE: u32 = WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0;

/// How far a window of ours is one of the user's windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A part of the dock: every window but the license window.
    Surface,
    /// A click brings it forward, with the keyboard. Out of the taskbar and
    /// Alt+Tab, which aren't there while the dock is.
    Window,
    /// The same, on Windows' taskbar and in its Alt+Tab.
    OnTaskbar,
}

impl Kind {
    /// As the subclass keeps it.
    const fn data(self) -> usize {
        match self {
            Self::Surface => 0,
            Self::Window => 1,
            Self::OnTaskbar => 2,
        }
    }

    const fn from_data(data: usize) -> Self {
        match data {
            1 => Self::Window,
            2 => Self::OnTaskbar,
            _ => Self::Surface,
        }
    }
}

/// `style` with the frame taken off and the pop-up style on.
#[must_use]
pub const fn style(style: u32) -> u32 {
    (style & !NO_STYLE) | STYLE
}

/// `ex_style` with the edges taken off, and tool window and no-activate on
/// as far as a window of `kind` has them.
#[must_use]
pub const fn ex_style(ex_style: u32, kind: Kind) -> u32 {
    let bare = ex_style & !(NO_EX_STYLE | EX_STYLE);
    match kind {
        Kind::Surface => bare | EX_STYLE,
        Kind::Window => bare | WS_EX_TOOLWINDOW.0,
        Kind::OnTaskbar => bare | WS_EX_APPWINDOW.0,
    }
}

/// What a hit test answers on a window of ours: any part of a frame (a
/// caption, a button, a sizing edge or border) is client area, so the
/// pointer never becomes a resize arrow and Windows never tracks a button
/// it would then draw. Transparent and nowhere stay as they are.
#[must_use]
pub fn hit(code: isize) -> isize {
    let frame = u32::try_from(code).is_ok_and(|code| {
        matches!(
            code,
            HTCAPTION
                | HTSYSMENU
                | HTGROWBOX
                | HTMINBUTTON
                | HTMAXBUTTON
                | HTBORDER
                | HTCLOSE
                | HTHELP
        ) || (HTLEFT..=HTBOTTOMRIGHT).contains(&code)
    });
    if frame {
        isize::try_from(HTCLIENT).unwrap_or(1)
    } else {
        code
    }
}

/// System commands that would move, size, minimise or maximise a window of
/// ours, or open a system menu it doesn't have: refused.
#[must_use]
pub fn refused_command(command: usize) -> bool {
    let command = u32::try_from(command & 0xFFF0).unwrap_or(0);
    matches!(
        command,
        SC_SIZE | SC_MOVE | SC_MINIMIZE | SC_MAXIMIZE | SC_KEYMENU | SC_MOUSEMENU
    )
}

/// Makes `hwnd` (ours, not yet shown) frameless and keeps it so for as long
/// as it lives. Call it once per window, right after creating it.
///
/// # Errors
/// Windows refused the subclass (the window is gone).
pub fn adopt(hwnd: HWND) -> windows::core::Result<()> {
    adopt_as(hwnd, Kind::Surface)
}

/// [`adopt`], for a window of `kind`. Called again before the window first
/// shows, it only changes the kind.
///
/// # Errors
/// As [`adopt`].
pub fn adopt_as(hwnd: HWND, kind: Kind) -> windows::core::Result<()> {
    // SAFETY: the subclass procedure is a plain function that lives for the
    // program; it removes itself in WM_NCDESTROY. Set again with the same
    // id, Windows only takes the new data.
    let attached =
        unsafe { SetWindowSubclass(hwnd, Some(frameless_proc), SUBCLASS_ID, kind.data()) };
    if !attached.as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    reshape(hwnd, kind);
    no_dwm_frame(hwnd);
    Ok(())
}

/// Writes the frameless styles (the subclass corrects them on the way in
/// too) and has Windows recompute the frame: none.
fn reshape(hwnd: HWND, kind: Kind) {
    // SAFETY: reading the style of our own window.
    let current = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    // SAFETY: as above, the extended style.
    let current_ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    // The styles are 32-bit flags in the low half.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (next, next_ex) = (style(current as u32), ex_style(current_ex as u32, kind));
    let (Ok(next), Ok(next_ex)) = (isize::try_from(next), isize::try_from(next_ex)) else {
        return;
    };
    // SAFETY: writing the style of our own window.
    unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, next) };
    // SAFETY: as above, the extended style.
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex) };
    // SAFETY: plain values; only the frame is recomputed.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED
                | SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOOWNERZORDER
                | SWP_NOACTIVATE,
        )
    };
}

/// No frame from the compositor either: no non-client rendering, no
/// non-client painting, no Windows 11 border or rounded corners (the
/// content draws its own), and no show or hide animation (the content
/// animates itself, on the compositor). An attribute an older Windows
/// doesn't know is skipped.
fn no_dwm_frame(hwnd: HWND) {
    set_attribute(hwnd, DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED.0);
    set_attribute(hwnd, DWMWA_ALLOW_NCPAINT, 0);
    set_attribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, 1);
    set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0);
    // The colour is a COLORREF; COLOR_NONE is its all-but-one-bits value.
    #[allow(clippy::cast_possible_wrap)]
    set_attribute(hwnd, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE as i32);
}

fn set_attribute(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    // SAFETY: `value` outlives the call and its size is passed; Windows
    // checks the handle and the attribute.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            std::ptr::from_ref(&value).cast(),
            u32::try_from(std::mem::size_of::<i32>()).unwrap_or(4),
        )
    };
}

unsafe extern "system" fn frameless_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    match msg {
        // The whole window is client area: nothing outside it to paint, and
        // no caption to draw.
        WM_NCCALCSIZE | WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => return LRESULT(0),
        // Activation changes, and the default procedure records it, but
        // with -1 it repaints no caption for the new state.
        WM_NCACTIVATE => {
            // SAFETY: as below, with only the repaint turned off.
            return unsafe { DefSubclassProc(hwnd, msg, wparam, LPARAM(-1)) };
        }
        // A click never activates: the keyboard stays with the app in
        // front. Whoever needs it asks (`popup::take_foreground`).
        WM_MOUSEACTIVATE if Kind::from_data(data) == Kind::Surface => {
            return LRESULT(isize::try_from(MA_NOACTIVATE).unwrap_or(3));
        }
        WM_SYSCOMMAND if refused_command(wparam.0) => return LRESULT(0),
        WM_STYLECHANGING => {
            // SAFETY: for WM_STYLECHANGING, `lparam` points to the
            // STYLESTRUCT about to be applied, which we may change.
            if let Some(change) = unsafe { (lparam.0 as *mut STYLESTRUCT).as_mut() } {
                // `wparam` is the GWL_ index, negative, as an unsigned word.
                let which = wparam.0.cast_signed();
                if which == GWL_STYLE.0 as isize {
                    change.styleNew = style(change.styleNew);
                } else if which == GWL_EXSTYLE.0 as isize {
                    change.styleNew = ex_style(change.styleNew, Kind::from_data(data));
                }
            }
        }
        WM_SETCURSOR => {
            // The hit test below never names a frame; should another
            // procedure, the pointer is still the arrow.
            let code =
                u16::try_from(lparam.0 & 0xFFFF).map_or(0, |code| isize::from(code.cast_signed()));
            if hit(code) != code {
                // SAFETY: a system cursor; no module handle needed.
                if let Ok(arrow) = unsafe { LoadCursorW(None, IDC_ARROW) } {
                    // SAFETY: a valid shared cursor.
                    unsafe { SetCursor(Some(arrow)) };
                }
                return LRESULT(1);
            }
        }
        WM_NCDESTROY => {
            // SAFETY: last message the window gets: unhook.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(frameless_proc), SUBCLASS_ID) };
            super::apps::drop_work_window(hwnd);
        }
        _ => {}
    }
    // SAFETY: Windows passes our arguments through unchanged.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    match msg {
        WM_NCHITTEST => LRESULT(hit(result.0)),
        // A theme or composition change can bring back the compositor's
        // frame and corners: off again.
        WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED => {
            no_dwm_frame(hwnd);
            result
        }
        _ => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        HTBOTTOM, HTNOWHERE, HTTOP, HTTRANSPARENT, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
        WS_EX_ACCEPTFILES, WS_EX_TOPMOST, WS_VISIBLE,
    };

    /// The styles tao gives an undecorated, not resizable, always-on-top
    /// window: caption, system menu, minimise and maximise boxes, edge.
    const TAO: u32 = WS_CAPTION.0
        | WS_CLIPSIBLINGS.0
        | WS_SYSMENU.0
        | WS_MINIMIZEBOX.0
        | WS_MAXIMIZEBOX.0
        | WS_VISIBLE.0
        | WS_CLIPCHILDREN.0;
    const TAO_EX: u32 = WS_EX_WINDOWEDGE.0 | WS_EX_ACCEPTFILES.0 | WS_EX_TOPMOST.0;

    #[test]
    fn takes_every_frame_style_off() {
        let fixed = style(TAO | WS_THICKFRAME.0);
        assert_eq!(fixed & NO_STYLE, 0);
        assert_eq!(fixed & WS_POPUP.0, WS_POPUP.0);
        // What isn't about a frame stays.
        assert_eq!(
            fixed & (WS_VISIBLE.0 | WS_CLIPSIBLINGS.0 | WS_CLIPCHILDREN.0),
            WS_VISIBLE.0 | WS_CLIPSIBLINGS.0 | WS_CLIPCHILDREN.0
        );
        assert_eq!(style(fixed), fixed);
    }

    #[test]
    fn makes_a_tool_window_a_click_never_activates() {
        let fixed = ex_style(TAO_EX | WS_EX_APPWINDOW.0, Kind::Surface);
        assert_eq!(fixed & NO_EX_STYLE, 0);
        assert_eq!(fixed & EX_STYLE, EX_STYLE);
        assert_eq!(fixed & WS_EX_TOPMOST.0, WS_EX_TOPMOST.0);
        assert_eq!(ex_style(fixed, Kind::Surface), fixed);
    }

    /// The license window with no dock running, whatever it was before.
    #[test]
    fn a_window_on_the_taskbar_is_no_tool_window() {
        for before in [TAO_EX, ex_style(TAO_EX, Kind::Surface)] {
            let fixed = ex_style(before, Kind::OnTaskbar);
            assert_eq!(fixed & EX_STYLE, 0);
            assert_eq!(fixed & WS_EX_APPWINDOW.0, WS_EX_APPWINDOW.0);
            assert_eq!(fixed & WS_EX_WINDOWEDGE.0, 0);
            assert_eq!(ex_style(fixed, Kind::OnTaskbar), fixed);
        }
        let beside_the_dock = ex_style(TAO_EX, Kind::Window);
        assert_eq!(beside_the_dock & EX_STYLE, WS_EX_TOOLWINDOW.0);
        assert_eq!(beside_the_dock & WS_EX_APPWINDOW.0, 0);
        for kind in [Kind::Surface, Kind::Window, Kind::OnTaskbar] {
            assert_eq!(Kind::from_data(kind.data()), kind);
        }
    }

    #[test]
    fn no_hit_test_names_a_frame() {
        let client = isize::try_from(HTCLIENT).unwrap_or(1);
        for code in [
            HTCAPTION,
            HTTOP,
            HTBOTTOM,
            HTLEFT,
            HTBOTTOMRIGHT,
            HTBORDER,
            HTCLOSE,
            HTSYSMENU,
        ] {
            assert_eq!(
                hit(isize::try_from(code).unwrap_or(0)),
                client,
                "code {code}"
            );
        }
        assert_eq!(hit(client), client);
        assert_eq!(hit(HTTRANSPARENT as isize), HTTRANSPARENT as isize);
        assert_eq!(hit(isize::try_from(HTNOWHERE).unwrap_or(0)), 0);
    }

    #[test]
    fn refuses_moving_and_sizing() {
        assert!(refused_command(SC_SIZE as usize | 8));
        assert!(refused_command(SC_KEYMENU as usize));
        assert!(!refused_command(0xF060)); // SC_CLOSE
    }
}
