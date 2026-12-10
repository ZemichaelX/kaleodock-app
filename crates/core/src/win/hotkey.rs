//! The keyboard shortcut that takes focus to the dock, the way Win+T does
//! for the taskbar. Registered with `RegisterHotKey` on a thread of its own
//! that sleeps in `GetMessageW` until the shortcut is pressed: no keyboard
//! hook, nothing polled, nothing changed in Windows. Windows frees the
//! shortcut when the process ends.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_WIN, RegisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

/// A shortcut the dock can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    modifiers: HOT_KEY_MODIFIERS,
    key: u32,
    /// As people write it, for the log and the docs.
    pub label: &'static str,
}

/// The shortcuts to try, in order. Win+Alt+D first; Windows' own taskbar
/// uses it for its clock flyout and, where Explorer holds it, Windows
/// refuses it to anyone else, so the next is the same keys with Ctrl.
pub const SHORTCUTS: [Shortcut; 2] = [
    Shortcut {
        modifiers: HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0),
        key: 0x44, // D
        label: "Win+Alt+D",
    },
    Shortcut {
        modifiers: HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0 | MOD_CONTROL.0),
        key: 0x44,
        label: "Ctrl+Win+Alt+D",
    },
];

/// Registers the first free shortcut of [`SHORTCUTS`] on a new thread and
/// calls `on_press` on that thread each time it is pressed. Returns the
/// shortcut it got, or `None` when Windows refused them all (they are
/// logged).
pub fn listen(on_press: impl Fn() + Send + 'static) -> Option<Shortcut> {
    let (tell, told) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("shortcut".into())
        .spawn(move || {
            let got = SHORTCUTS.iter().zip(1..).find_map(|(shortcut, id)| {
                // SAFETY: a thread hotkey (no window); WM_HOTKEY comes to this
                // thread's queue.
                let registered = unsafe {
                    RegisterHotKey(None, id, shortcut.modifiers | MOD_NOREPEAT, shortcut.key)
                };
                match registered {
                    Ok(()) => Some(*shortcut),
                    Err(err) => {
                        tracing::info!(shortcut = shortcut.label, %err, "shortcut: taken");
                        None
                    }
                }
            });
            let _ = tell.send(got);
            if got.is_none() {
                return;
            }
            let mut msg = MSG::default();
            // SAFETY: `msg` is a valid out-pointer; this thread's own queue.
            while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
                if msg.message == WM_HOTKEY {
                    on_press();
                }
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "shortcut: no thread");
        return None;
    }
    told.recv().ok().flatten()
}
