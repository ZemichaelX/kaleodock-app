//! A Windows key left down when the dock ends without a goodbye (a crash,
//! End task, a kill). The dock's keyboard hook never holds a key across
//! time: it swaps a Windows key's release for its own in the same call, and
//! Windows passes keys on by itself when a hook stops answering. This is
//! the second line: if Windows still counts a Windows key as down once the
//! dock is gone, it is let go, with the unassigned mask key first so that
//! Start does not open, and typing gives plain letters again. Nothing about
//! keys is logged beyond that it happened.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LWIN, VK_RWIN,
};

/// The dock's mask key (`kaleo_core::shortcuts::MASK_KEY`): unassigned.
const MASK_KEY: u16 = 0xE8;

/// Lets go of any Windows key Windows still counts as down. Whether there
/// was one.
pub fn release_windows_keys() -> bool {
    let down: Vec<VIRTUAL_KEY> = [VK_LWIN, VK_RWIN]
        .into_iter()
        // SAFETY: plain query; the high bit says the key is down.
        .filter(|vk| unsafe { GetAsyncKeyState(i32::from(vk.0)) } < 0)
        .collect();
    if down.is_empty() {
        return false;
    }
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let mut inputs = vec![
        key(VIRTUAL_KEY(MASK_KEY), KEYBD_EVENT_FLAGS(0)),
        key(VIRTUAL_KEY(MASK_KEY), KEYEVENTF_KEYUP),
    ];
    inputs.extend(
        down.into_iter()
            .map(|vk| key(vk, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)),
    );
    // SAFETY: valid INPUTs of the size passed.
    let sent = unsafe {
        SendInput(
            &inputs,
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    usize::try_from(sent).is_ok_and(|sent| sent == inputs.len())
}
