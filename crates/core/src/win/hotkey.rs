//! The keyboard shortcut that takes focus to the dock, the way Win+T does
//! for the taskbar. Registered with `RegisterHotKey` on a thread of its own
//! that sleeps in `GetMessageW` until the shortcut is pressed: no keyboard
//! hook, nothing polled, nothing changed in Windows. Windows frees the
//! shortcut when the process ends.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_WIN, RegisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, SetForegroundWindow, WM_HOTKEY};

/// A shortcut the dock can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    modifiers: HOT_KEY_MODIFIERS,
    key: u32,
    /// As people write it, for the log and the docs.
    pub label: &'static str,
}

/// The dock's shortcuts. Windows' own taskbar uses Win+Alt+D for its clock
/// flyout and, where Explorer holds it, Windows refuses it to anyone else,
/// so the same keys with Ctrl work on every PC, as the site's guide says.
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

/// A window handle moved to the shortcut's thread.
struct Target(HWND);

// SAFETY: a window handle is a plain value, valid from any thread of the
// process; this thread only passes it to SetForegroundWindow.
unsafe impl Send for Target {}

/// The shortcuts of [`SHORTCUTS`] that `register`, given each with its
/// number, got.
fn taken<E: std::fmt::Display>(
    mut register: impl FnMut(&Shortcut, i32) -> Result<(), E>,
) -> Vec<Shortcut> {
    let numbered = SHORTCUTS.iter().zip(1..);
    numbered
        .filter_map(|(shortcut, id)| match register(shortcut, id) {
            Ok(()) => Some(*shortcut),
            Err(err) => {
                tracing::info!(shortcut = shortcut.label, %err, "shortcut: taken");
                None
            }
        })
        .collect()
}

/// Registers every free shortcut of [`SHORTCUTS`] on a new thread.
/// Each press brings `window` to the front, right there on that thread,
/// then calls `on_press` there with whether Windows allowed it. Windows
/// lets the process the press went to take the foreground only until the
/// next input goes elsewhere (the shortcut's own key-ups, a moment later),
/// so it can't wait for another thread. Returns the shortcuts it got: none
/// when Windows refused them all (they are logged).
pub fn listen(window: HWND, on_press: impl Fn(bool) + Send + 'static) -> Vec<Shortcut> {
    let target = Target(window);
    let (tell, told) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("shortcut".into())
        .spawn(move || {
            // The whole handle moves here, not just its field.
            let target = target;
            let got = taken(|shortcut, id| {
                // SAFETY: a thread hotkey (no window); WM_HOTKEY comes to this
                // thread's queue.
                unsafe { RegisterHotKey(None, id, shortcut.modifiers | MOD_NOREPEAT, shortcut.key) }
            });
            let none = got.is_empty();
            let _ = tell.send(got);
            if none {
                return;
            }
            let mut msg = MSG::default();
            // SAFETY: `msg` is a valid out-pointer; this thread's own queue.
            while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
                if msg.message == WM_HOTKEY {
                    // SAFETY: SetForegroundWindow accepts any handle; a
                    // stale one only fails the call.
                    let front = unsafe { SetForegroundWindow(target.0) }.as_bool();
                    on_press(front);
                }
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(%err, "shortcut: no thread");
        return Vec::new();
    }
    told.recv().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(refused: &[&str]) -> Vec<&'static str> {
        let got = taken(|shortcut, _| {
            if refused.contains(&shortcut.label) {
                Err("another program has it")
            } else {
                Ok(())
            }
        });
        got.iter().map(|shortcut| shortcut.label).collect()
    }

    /// The site's guide: Ctrl+Win+Alt+D goes to the dock, and Win+Alt+D too
    /// where Windows leaves it free.
    #[test]
    fn the_keys_with_ctrl_work_whoever_has_the_others() {
        assert_eq!(labels(&[]), ["Win+Alt+D", "Ctrl+Win+Alt+D"]);
        assert_eq!(labels(&["Win+Alt+D"]), ["Ctrl+Win+Alt+D"]);
        assert_eq!(labels(&["Ctrl+Win+Alt+D"]), ["Win+Alt+D"]);
        assert!(labels(&["Win+Alt+D", "Ctrl+Win+Alt+D"]).is_empty());
    }

    #[test]
    fn each_shortcut_has_its_own_number() {
        let mut ids = Vec::new();
        taken(|_, id| {
            ids.push(id);
            Ok::<_, &str>(())
        });
        assert_eq!(ids, [1, 2]);
    }
}
