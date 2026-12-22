//! The shortcuts of Ruler and Reference image: Ctrl+Alt with a letter, as
//! the design has them, held only while such a widget is out and the user
//! hasn't switched its shortcut off there. No keyboard hook: Windows says
//! when it is pressed, and frees it when the process ends.
#![cfg(windows)]

use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

use tracing::{info, warn};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayoutList, HKL, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MapVirtualKeyExW, RegisterHotKey, ToUnicodeEx, VK_CONTROL, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

/// One shortcut's place: `static RULER: Key = Key::new('M')`.
#[derive(Debug)]
pub struct Key {
    letter: char,
    held: Mutex<Option<(u32, JoinHandle<()>)>>,
}

impl Key {
    pub const fn new(letter: char) -> Self {
        Self {
            letter,
            held: Mutex::new(None),
        }
    }

    /// Whether the shortcut works now. It doesn't when another program has
    /// it, or when it types a letter on one of the user's keyboards.
    pub fn hold(&self, on: bool, press: impl Fn() + Send + 'static) -> bool {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if !on {
            if let Some((thread, handle)) = held.take() {
                // SAFETY: plain values; the thread ends its loop at this.
                let told =
                    unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.is_ok();
                // It is only free again once the thread is gone.
                if told && handle.join().is_err() {
                    warn!(key = %self.letter, "shortcut: its thread failed");
                }
            }
            return false;
        }
        if held.is_some() {
            return true;
        }
        let key = u32::from(self.letter);
        if types_a_letter(key) {
            info!(key = %self.letter, "shortcut: a keyboard types a letter with it");
            return false;
        }
        let (tell, told) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("widget key".into())
            .spawn(move || listen(key, &tell, &press));
        let Ok(handle) = spawned else {
            return false;
        };
        let Ok(thread) = told.recv() else {
            info!(key = %self.letter, "shortcut: taken");
            return false;
        };
        *held = Some((thread, handle));
        true
    }
}

fn listen(key: u32, tell: &mpsc::Sender<u32>, press: &impl Fn()) {
    // SAFETY: a hotkey of this thread, with no window; freed with the thread.
    if unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key) }.is_err() {
        return;
    }
    // SAFETY: takes no arguments.
    let _ = tell.send(unsafe { GetCurrentThreadId() });
    let mut message = MSG::default();
    // SAFETY: a local to fill. 0 is WM_QUIT and -1 an error: both end it.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        if message.message == WM_HOTKEY {
            press();
        }
    }
}

/// `AltGr` is Ctrl+Alt to Windows: German keyboards type µ with it and M.
/// A shortcut there would take the letter from the user.
fn types_a_letter(key: u32) -> bool {
    let mut layouts = [HKL::default(); 16];
    // SAFETY: an array to fill, of the length Windows is told.
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
    let count = usize::try_from(count).unwrap_or(0);
    layouts.iter().take(count).any(|layout| {
        let mut state = [0u8; 256];
        for down in [VK_CONTROL, VK_MENU] {
            if let Some(key) = state.get_mut(usize::from(down.0)) {
                *key = 0x80;
            }
        }
        // SAFETY: plain values; a layout Windows just gave.
        let scan = unsafe { MapVirtualKeyExW(key, MAPVK_VK_TO_VSC, Some(*layout)) };
        let mut typed = [0u16; 8];
        // Bit 2: the user's own dead keys stay as they are.
        // SAFETY: arrays that outlive the call.
        let letters = unsafe { ToUnicodeEx(key, scan, &state, &mut typed, 1 << 2, Some(*layout)) };
        letters != 0 && typed.first().is_some_and(|first| *first >= 0x20)
    })
}
