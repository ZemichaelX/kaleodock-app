//! The taskbar's Windows-key shortcuts, for the dock ([`crate::shortcuts`]):
//! a low-level keyboard hook on a thread of its own that sleeps in
//! `GetMessageW` between key events. Never the UI thread: Windows quietly
//! removes a low-level hook that answers late, and the UI thread can be
//! busy. The hook decides and returns at once; the press is handed on.
//!
//! Nothing outlives the process: dropping [`KeyHook`] removes the hook, and
//! so does the process's end, however it ends. Keys going to an
//! administrator's window never reach the hook (Windows keeps them from a
//! program without administrator rights), so Explorer has them as before.

use std::cell::{Cell, OnceCell};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use tracing::{info, warn};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP, MSG,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WM_QUIT,
};

use crate::shortcuts::{Held, Keys, MASK_KEY, Shortcut, Verdict};

/// Marks the key presses the hook makes itself, so it lets them by.
const OURS: usize = 0x4B44_4B59; // "KDKY"
/// How long installing may take before the dock goes on without it.
const INSTALL_WAIT: Duration = Duration::from_secs(2);

type OnPress = Box<dyn Fn(Shortcut)>;

thread_local! {
    /// The hook thread's view of the keyboard.
    static KEYS: Cell<Keys> = Cell::new(Keys::default());
    /// Where a shortcut goes, set once on the hook thread.
    static ON_PRESS: OnceCell<OnPress> = const { OnceCell::new() };
}

/// The installed hook. Dropping it removes the hook and ends its thread.
#[derive(Debug)]
pub struct KeyHook {
    hook: isize,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl KeyHook {
    /// Installs the hook on a new thread; each shortcut is handed to
    /// `on_press` there, which must return at once (post it elsewhere).
    /// `None` when Windows refused (logged).
    pub fn install(on_press: impl Fn(Shortcut) + Send + 'static) -> Option<Self> {
        let (tell, told) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("shortcut-keys".into())
            .spawn(move || run(Box::new(on_press), &tell));
        let thread = match spawned {
            Ok(thread) => thread,
            Err(err) => {
                warn!(%err, "shortcuts: no thread for the keyboard hook");
                return None;
            }
        };
        let Ok(Some((hook, thread_id))) = told.recv_timeout(INSTALL_WAIT) else {
            warn!("shortcuts: Windows refused the keyboard hook");
            return None;
        };
        Some(Self {
            hook,
            thread_id,
            thread: Some(thread),
        })
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        // SAFETY: the hook this value installed, removed once.
        if let Err(err) = unsafe { UnhookWindowsHookEx(HHOOK(self.hook as _)) } {
            warn!(%err, "shortcuts: removing the keyboard hook failed");
        }
        // SAFETY: posting to the hook thread's own queue, made before it
        // reported in.
        let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        match (posted, self.thread.take()) {
            (Ok(()), Some(thread)) => {
                let _ = thread.join();
            }
            // Never wait on a thread that wasn't told to end: the exit must
            // go on to put the taskbar back.
            (Err(err), _) => warn!(%err, "shortcuts: the hook thread was not told to end"),
            (Ok(()), None) => {}
        }
        info!("shortcuts: given back to Windows");
    }
}

/// The hook thread: installs, reports, then sleeps in `GetMessageW` (the
/// hook is called from inside it) until told to end.
fn run(on_press: OnPress, tell: &mpsc::Sender<Option<(isize, u32)>>) {
    let _ = ON_PRESS.with(|cell| cell.set(on_press));
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid out-pointer. Makes this thread's message
    // queue now, so the quit can be posted as soon as the hook is in.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: the module of our own exe, which lives as long as the process.
    let module = unsafe { GetModuleHandleW(None) }.ok();
    // SAFETY: a global low-level hook; its procedure lives for the program
    // and runs on this thread.
    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            module.map(|module| HINSTANCE(module.0)),
            0,
        )
    };
    let hook = match hook {
        Ok(hook) => hook,
        Err(err) => {
            warn!(%err, "shortcuts: SetWindowsHookExW failed");
            let _ = tell.send(None);
            return;
        }
    };
    // SAFETY: plain call.
    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = tell.send(Some((hook.0 as isize, thread_id)));
    // SAFETY: `msg` is a valid out-pointer; this thread's own queue.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {}
    // Removed while a Windows key is still down after a shortcut: its
    // release would open Start, so it is masked now.
    if KEYS.with(Cell::get).needs_mask() {
        mask();
    }
}

/// The hook procedure: decides from the key alone and returns at once.
unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code) == Ok(HC_ACTION) {
        // SAFETY: for HC_ACTION, `lparam` points to this event's
        // KBDLLHOOKSTRUCT, valid for the call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let ours = event.flags.contains(LLKHF_INJECTED) && event.dwExtraInfo == OURS;
        if !ours {
            let up = event.flags.contains(LLKHF_UP);
            let mut keys = KEYS.with(Cell::get);
            let verdict = keys.key(event.vkCode, up, held);
            KEYS.with(|cell| cell.set(keys));
            match verdict {
                Verdict::Pass => {}
                Verdict::Swallow => return LRESULT(1),
                Verdict::Take(shortcut) => {
                    ON_PRESS.with(|cell| {
                        if let Some(on_press) = cell.get() {
                            on_press(shortcut);
                        }
                    });
                    return LRESULT(1);
                }
                Verdict::MaskThenPass => mask(),
            }
        }
    }
    // SAFETY: hands the event on unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// The keys Windows has down now.
fn held() -> Held {
    // SAFETY: plain query.
    let down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    Held {
        win: down(VK_LWIN) || down(VK_RWIN),
        shift: down(VK_SHIFT),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
    }
}

/// Presses and releases the unassigned mask key, marked as ours, so the
/// Windows key's release that follows doesn't open Start.
fn mask() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(MASK_KEY),
                dwFlags: flags,
                dwExtraInfo: OURS,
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
    if sent != 2 {
        warn!("shortcuts: Windows refused the mask key; Start may open");
    }
}
