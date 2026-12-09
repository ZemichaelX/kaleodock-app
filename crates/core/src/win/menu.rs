//! The dock's right-click menus, as plain Win32 popup menus placed beside
//! the dock (see [`crate::menu`]) so they never cover it or open under it.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, PostMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_HORIZONTAL, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TPM_TOPALIGN, TPM_VERTICAL,
    TPMPARAMS, TrackPopupMenuEx, WM_NULL,
};
use windows::core::HSTRING;

use crate::menu::{Corner, MenuPlace};

/// One line of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A command. `id` is what [`track`] returns when it is chosen; 0 is
    /// not allowed (it means nothing was chosen).
    Item {
        id: u32,
        label: String,
    },
    /// A label that can't be chosen (a heading).
    Heading(String),
    Separator,
}

struct Menu(HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: the menu came from CreatePopupMenu and is destroyed only
        // here, after its loop has ended.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

/// Where the pointer is, in physical pixels.
#[must_use]
pub fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid out-pointer.
    let _ = unsafe { GetCursorPos(&raw mut point) };
    (point.x, point.y)
}

/// Shows a menu owned by `owner` (ours, on this thread) at `at` and waits
/// until it closes. Returns the chosen item's id.
#[must_use]
pub fn track(owner: HWND, entries: &[Entry], at: &MenuPlace) -> Option<u32> {
    // SAFETY: plain call; the menu is destroyed by `Menu`.
    let menu = Menu(unsafe { CreatePopupMenu() }.ok()?);
    for entry in entries {
        let added = match entry {
            Entry::Item { id, label } => append(&menu, MF_STRING, *id, label),
            Entry::Heading(label) => append(&menu, MF_STRING | MF_GRAYED, 0, label),
            Entry::Separator => {
                // SAFETY: a valid menu; separators have no text.
                unsafe { AppendMenuW(menu.0, MF_SEPARATOR, 0, windows::core::PCWSTR::null()) }
            }
        };
        if let Err(err) = added {
            tracing::warn!(%err, "a menu item could not be added");
        }
    }
    let corner = match at.corner {
        Corner::BottomLeft => TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        Corner::TopLeft => TPM_TOPALIGN | TPM_LEFTALIGN,
        Corner::TopRight => TPM_TOPALIGN | TPM_RIGHTALIGN,
    };
    // Off the dock first; then along it to fit on the screen.
    let keep = if at.slide_along_x {
        TPM_VERTICAL
    } else {
        TPM_HORIZONTAL
    };
    let flags = corner | keep | TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
    let params = TPMPARAMS {
        cbSize: u32::try_from(std::mem::size_of::<TPMPARAMS>()).unwrap_or(0),
        rcExclude: RECT {
            left: at.exclude.left,
            top: at.exclude.top,
            right: at.exclude.right,
            bottom: at.exclude.bottom,
        },
    };
    // A menu closes on a click elsewhere only if its owner is in front
    // (Microsoft's documented pattern for TrackPopupMenu).
    // SAFETY: plain call on our own window.
    let _ = unsafe { SetForegroundWindow(owner) };
    // SAFETY: `menu` and `params` outlive the call, which runs the menu's
    // loop on this thread and returns the chosen id (TPM_RETURNCMD).
    let chosen =
        unsafe { TrackPopupMenuEx(menu.0, flags.0, at.x, at.y, owner, Some(&raw const params)) };
    // SAFETY: posts a plain message to our own window, so the next click
    // elsewhere isn't swallowed (the second half of the same pattern).
    let _ = unsafe { PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0)) };
    u32::try_from(chosen.0).ok().filter(|&id| id != 0)
}

fn append(
    menu: &Menu,
    flags: windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS,
    id: u32,
    label: &str,
) -> windows::core::Result<()> {
    // `&` marks a keyboard shortcut in a menu; a file name's own `&` stays.
    let text = HSTRING::from(label.replace('&', "&&"));
    let id = usize::try_from(id).unwrap_or(0);
    // SAFETY: a valid menu; the text outlives the call and is copied.
    unsafe { AppendMenuW(menu.0, flags, id, &text) }
}
