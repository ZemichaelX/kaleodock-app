//! The Start button: opens the Start menu the way the Windows key does, so
//! it opens wherever Windows puts it and closes again on a second press.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_ESCAPE, VK_LWIN,
};

/// Presses and releases the Windows key. Returns `false` when Windows
/// refused the input (another app's window has a higher integrity level in
/// front, for example).
#[must_use]
pub fn toggle_start_menu() -> bool {
    press(VK_LWIN)
}

/// Closes Windows' search while it has the keyboard, as Esc does. `false` as
/// for [`toggle_start_menu`].
#[must_use]
pub fn close_search() -> bool {
    press(VK_ESCAPE)
}

/// The same for quick settings and the notification center.
#[must_use]
pub fn close_flyout() -> bool {
    press(VK_ESCAPE)
}

fn press(which: VIRTUAL_KEY) -> bool {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: which,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: two valid INPUTs of the size passed.
    let sent = unsafe {
        SendInput(
            &inputs,
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    sent == 2
}
