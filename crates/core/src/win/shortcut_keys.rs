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
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{OnceLock, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tracing::{info, warn};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU,
    VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, KillTimer,
    LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_UP, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_QUIT,
};

use crate::alt_tab::{ANSWER_WITHIN, AltKeys, AltVerdict, SwitchKey};
use crate::shortcuts::{Differed, Handover, Held, Hold, Keys, MASK_KEY, Shortcut, Verdict};

/// Marks the key presses the hook makes itself, so it lets them by.
const OURS: usize = 0x4B44_4B59; // "KDKY"
/// How long installing may take before the dock goes on without it.
const INSTALL_WAIT: Duration = Duration::from_secs(2);
const VK_TAB: u16 = 0x09;
/// Asked this long after a key went in, the hook has likely been passed
/// over: Windows waits a few hundred milliseconds for a low-level hook,
/// then hands the key on as if the hook had let it by.
const LATE_MS: u32 = 200;

/// What the hook hands on: a taskbar shortcut, or a key for Kaleo's
/// Alt+Tab switcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Shortcut(Shortcut),
    Switch(SwitchKey),
}

type OnPress = Box<dyn Fn(Pressed)>;

/// Told to the hook thread: install the hook again, in front. The reason
/// goes in `wParam` ([`Rearm::code`]).
const REARM: u32 = WM_APP + 1;

/// Why the hook is installed again ([`KeyHook::rearm`]). Windows removes a
/// low-level hook that answers late without telling the program, most
/// often around sleep, the lock screen and a busy machine; every job the
/// hook does (the shortcuts, and masking a Windows key's release so Start
/// stays shut) would stay off until the next reinstall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rearm {
    /// The dock took the keyboard (Win+T, Win+B, Win+N's menu, Win+Alt+D).
    KeysToDock,
    /// Back from sleep.
    Resumed,
    /// The session was unlocked.
    Unlocked,
    /// The displays changed, or the display came back on.
    DisplayChanged,
}

impl Rearm {
    const fn code(self) -> usize {
        match self {
            Self::KeysToDock => 1,
            Self::Resumed => 2,
            Self::Unlocked => 3,
            Self::DisplayChanged => 4,
        }
    }

    /// How the log says it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KeysToDock => "the dock took the keyboard",
            Self::Resumed => "resume",
            Self::Unlocked => "unlock",
            Self::DisplayChanged => "display change",
        }
    }

    const fn from_code(code: usize) -> Option<Self> {
        match code {
            1 => Some(Self::KeysToDock),
            2 => Some(Self::Resumed),
            3 => Some(Self::Unlocked),
            4 => Some(Self::DisplayChanged),
            _ => None,
        }
    }
}
/// The hook in place now (0: none). The hook thread swaps it on
/// [`KeyHook::rearm`]; dropping [`KeyHook`] takes it out.
static HOOK: AtomicIsize = AtomicIsize::new(0);

/// "Use Kaleo's Alt+Tab" is on. Off, Alt+Tab is never touched.
static ALT_TAB: AtomicBool = AtomicBool::new(false);
/// The dock's UI is showing the switcher opened last.
static SWITCHER_SHOWN: AtomicBool = AtomicBool::new(false);

/// Turns Kaleo's Alt+Tab on or off, from any thread. Off, every key passes
/// from the next key event on.
pub fn set_alt_tab(on: bool) {
    ALT_TAB.store(on, Ordering::SeqCst);
}

/// The dock's UI is showing the switcher: the hook keeps the keys until
/// Alt is released. Until this is said, within [`ANSWER_WITHIN`] of the
/// Tab, Windows is given Alt+Tab.
pub fn switcher_shown() {
    SWITCHER_SHOWN.store(true, Ordering::SeqCst);
}

thread_local! {
    /// The hook thread's view of the keyboard.
    static KEYS: Cell<Keys> = Cell::new(Keys::default());
    /// The hook thread's view of Alt and the switcher.
    static ALT: Cell<AltKeys> = Cell::new(AltKeys::default());
    /// A Windows key's release the hook swapped for its own, on its way.
    static HANDOVER: Cell<Handover> = Cell::new(Handover::default());
    /// The timer that hands Alt+Tab to Windows if the switcher isn't
    /// shown in time.
    static ANSWER_TIMER: Cell<usize> = const { Cell::new(0) };
    /// Where a shortcut goes, set once on the hook thread.
    static ON_PRESS: OnceCell<OnPress> = const { OnceCell::new() };
}

/// The installed hook. Dropping it removes the hook and ends its thread.
#[derive(Debug)]
pub struct KeyHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl KeyHook {
    /// Installs the hook on a new thread; each shortcut is handed to
    /// `on_press` there, which must return at once (post it elsewhere).
    /// `None` when Windows refused (logged).
    pub fn install(on_press: impl Fn(Pressed) + Send + 'static) -> Option<Self> {
        start_notes();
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
        let Ok(Some(thread_id)) = told.recv_timeout(INSTALL_WAIT) else {
            warn!("shortcuts: Windows refused the keyboard hook");
            return None;
        };
        Some(Self {
            thread_id,
            thread: Some(thread),
        })
    }

    /// Installs the hook again, in front of every keyboard hook installed
    /// since, and back if Windows removed it for answering late. Called
    /// when the dock takes the keyboard: CI found a Windows-key press after
    /// that reaching Windows without the hook seeing it. Done on the hook
    /// thread between key events, so no key is seen twice or missed, and
    /// what the hook knows of the held keys carries over.
    pub fn rearm(&self, why: Rearm) {
        // SAFETY: posting to the hook thread's own queue, made before it
        // reported in.
        let posted =
            unsafe { PostThreadMessageW(self.thread_id, REARM, WPARAM(why.code()), LPARAM(0)) };
        if let Err(err) = posted {
            let why = why.as_str();
            warn!(%err, why, "shortcuts: the hook was not put back in front");
        }
    }
}

/// Installs the keyboard hook on this thread.
fn hook_in(module: Option<HINSTANCE>) -> windows::core::Result<HHOOK> {
    // SAFETY: a global low-level hook; its procedure lives for the program
    // and runs on this thread.
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0) }
}

/// Removes `hook` (0: none).
fn hook_out(hook: isize) {
    if hook == 0 {
        return;
    }
    // SAFETY: a hook this module installed and still holds, removed once:
    // whoever swaps it out of `HOOK` removes it.
    if let Err(err) = unsafe { UnhookWindowsHookEx(HHOOK(hook as _)) } {
        warn!(%err, "shortcuts: removing the keyboard hook failed");
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        hook_out(HOOK.swap(0, Ordering::SeqCst));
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
fn run(on_press: OnPress, tell: &mpsc::Sender<Option<u32>>) {
    let _ = ON_PRESS.with(|cell| cell.set(on_press));
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid out-pointer. Makes this thread's message
    // queue now, so the quit can be posted as soon as the hook is in.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: the module of our own exe, which lives as long as the process.
    let module = unsafe { GetModuleHandleW(None) }
        .ok()
        .map(|module| HINSTANCE(module.0));
    let hook = match hook_in(module) {
        Ok(hook) => hook,
        Err(err) => {
            warn!(%err, "shortcuts: SetWindowsHookExW failed");
            let _ = tell.send(None);
            return;
        }
    };
    // SAFETY: plain call.
    let thread_id = unsafe { GetCurrentThreadId() };
    HOOK.store(hook.0 as isize, Ordering::SeqCst);
    let _ = tell.send(Some(thread_id));
    // SAFETY: `msg` is a valid out-pointer; this thread's own queue.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        if msg.message == REARM {
            rearm(module, Rearm::from_code(msg.wParam.0));
            continue;
        }
        // The answer timer's WM_TIMER runs its procedure from here.
        // SAFETY: a message this thread's queue just gave.
        unsafe { DispatchMessageW(&raw const msg) };
    }
    hook_out(HOOK.swap(0, Ordering::SeqCst));
    // Removed while a Windows key or Alt is still down after a shortcut or
    // the switcher: its release would open Start or the window's menu bar,
    // so it is masked now.
    if KEYS.with(Cell::get).needs_mask() || ALT.with(Cell::get).needs_mask() {
        mask();
    }
}

/// How close together two display reinstalls are taken as one.
const DISPLAY_REARM_GAP: Duration = Duration::from_secs(2);

thread_local! {
    /// When the hook was last put back for a display change.
    static LAST_DISPLAY_REARM: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// On the hook thread: the new hook goes in before the old one comes out,
/// and no key event is delivered in between (only `GetMessageW` delivers
/// them), so none is seen twice or missed.
fn rearm(module: Option<HINSTANCE>, why: Option<Rearm>) {
    // A scale change tells of the displays twice (WM_DISPLAYCHANGE and
    // WM_DPICHANGED, or the display state): one reinstall serves both.
    if why == Some(Rearm::DisplayChanged) {
        let now = Instant::now();
        let recent = LAST_DISPLAY_REARM
            .with(Cell::get)
            .is_some_and(|last| now.duration_since(last) < DISPLAY_REARM_GAP);
        LAST_DISPLAY_REARM.with(|cell| cell.set(Some(now)));
        if recent {
            return;
        }
    }
    match hook_in(module) {
        Ok(hook) => match HOOK.swap(hook.0 as isize, Ordering::SeqCst) {
            // Taken out meanwhile (the app is ending): this one goes too.
            0 => hook_out(HOOK.swap(0, Ordering::SeqCst)),
            old => {
                hook_out(old);
                let why = why.map_or("unknown", Rearm::as_str);
                info!(why, "shortcuts: the keyboard hook is reinstalled, in front");
            }
        },
        Err(err) => {
            let why = why.map_or("unknown", Rearm::as_str);
            warn!(%err, why, "shortcuts: the hook was not put back in front");
        }
    }
}

/// The hook procedure: decides from the key alone and returns at once.
unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if u32::try_from(code) == Ok(HC_ACTION) {
        // SAFETY: for HC_ACTION, `lparam` points to this event's
        // KBDLLHOOKSTRUCT, valid for the call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let ours = event.flags.contains(LLKHF_INJECTED) && event.dwExtraInfo == OURS;
        let up = event.flags.contains(LLKHF_UP);
        if ours && up && is_windows_key(event.vkCode) {
            HANDOVER.with(|cell| {
                let mut handover = cell.get();
                handover.arrived();
                cell.set(handover);
            });
        }
        if !ours {
            // Said without the key: only that Windows asked late, and how
            // late, so a key that reached Windows unanswered can be told
            // from one the hook let by.
            // SAFETY: plain call.
            let late_ms = unsafe { GetTickCount() }.wrapping_sub(event.time);
            if late_ms >= LATE_MS {
                warn!(
                    late_ms,
                    "shortcuts: Windows asked the keyboard hook late; it may have passed a key on"
                );
            }
            // Behind a swapped release still on its way: sent again so it
            // lands after it (never for more than HANDOVER_LIMIT).
            let mut handover = HANDOVER.with(Cell::get);
            let hold = handover.key(Instant::now());
            if hold == Hold::SendAgain {
                if send_again(event) {
                    HANDOVER.with(|cell| cell.set(handover));
                    return LRESULT(1);
                }
                handover.give_up();
            }
            HANDOVER.with(|cell| cell.set(handover));
            if let Some(result) = alt_tab(event.vkCode, up) {
                return result;
            }
            match decide(event.vkCode, up) {
                Verdict::Pass => {}
                Verdict::Swallow => return LRESULT(1),
                Verdict::Take(shortcut) => {
                    press(Pressed::Shortcut(shortcut));
                    return LRESULT(1);
                }
                Verdict::MaskThenPass => {
                    // The mask goes in ahead of this very release, in one
                    // batch, so no other key can land between them.
                    if masked_release(event.vkCode) {
                        HANDOVER.with(|cell| {
                            let mut handover = cell.get();
                            handover.sent(Instant::now());
                            cell.set(handover);
                        });
                        return LRESULT(1);
                    }
                    mask();
                }
            }
        }
    }
    // SAFETY: hands the event on unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// What to do with a key that isn't ours, from what the hook has seen and
/// what Windows has down. A Windows key's press or release is noted for the
/// log ([`WinKeyNote`]); no other key is.
fn decide(vk: u32, up: bool) -> Verdict {
    let mut keys = KEYS.with(Cell::get);
    let before = is_windows_key(vk).then(|| (keys.win_down(), held().win));
    let verdict = keys.key(vk, up, held);
    KEYS.with(|cell| cell.set(keys));
    if let Some((hook_had_it_down, windows_had_it_down)) = before {
        note(WinKeyNote {
            up,
            hook_had_it_down,
            windows_had_it_down,
            verdict,
            differed: up.then(|| keys.differed()),
        });
    }
    verdict
}

/// A Windows key's press or release as the hook and Windows saw it just
/// before, and what the hook did. Logged off the hook's thread, so a slow
/// log write never makes the hook answer late.
#[derive(Debug, Clone, Copy)]
struct WinKeyNote {
    up: bool,
    hook_had_it_down: bool,
    windows_had_it_down: bool,
    verdict: Verdict,
    /// At a release: where the hook's count and Windows' differed while
    /// it was held.
    differed: Option<Differed>,
}

/// Where the hook sends its notes ([`start_notes`]).
static NOTES: OnceLock<mpsc::Sender<WinKeyNote>> = OnceLock::new();

/// Starts the thread that logs the hook's notes. It sleeps on its channel.
fn start_notes() {
    NOTES.get_or_init(|| {
        let (tell, told) = mpsc::channel::<WinKeyNote>();
        let spawned = std::thread::Builder::new()
            .name("shortcut-notes".into())
            .spawn(move || {
                for note in told {
                    log_note(note);
                }
            });
        if let Err(err) = spawned {
            // The receiver went with the closure: notes are dropped.
            warn!(%err, "shortcuts: no thread for the Windows key's notes");
        }
        tell
    });
}

fn note(note: WinKeyNote) {
    if let Some(notes) = NOTES.get() {
        let _ = notes.send(note);
    }
}

fn log_note(note: WinKeyNote) {
    let WinKeyNote {
        up,
        hook_had_it_down,
        windows_had_it_down,
        verdict,
        differed,
    } = note;
    let at = if up { "up" } else { "down" };
    if let Some(differed) = differed {
        info!(
            at,
            hook_had_it_down,
            windows_had_it_down,
            ?verdict,
            hook_had_it_up_at_a_shortcut = differed.hook_had_it_up(),
            hook_had_it_down_at_a_shortcut = differed.hook_had_it_down(),
            "shortcuts: a Windows key"
        );
    } else {
        info!(
            at,
            hook_had_it_down,
            windows_had_it_down,
            ?verdict,
            "shortcuts: a Windows key"
        );
    }
    if matches!(verdict, Verdict::MaskThenPass) {
        after_masked_release();
    }
}

/// How long after a masked release Windows is asked whether a Windows key
/// is still down: the release the hook sent in place of the real one has
/// gone through by then.
const AFTER_MASKED_RELEASE: Duration = Duration::from_millis(50);

/// The hook kept the real Windows key's release from Windows and sent its
/// own: Windows must now have the key up, or a plain T, B or digit typed
/// next would read as a shortcut. Asked once, on the notes' thread.
fn after_masked_release() {
    std::thread::sleep(AFTER_MASKED_RELEASE);
    let windows_has_it_down = held().win;
    if windows_has_it_down {
        warn!(
            windows_has_it_down,
            "shortcuts: a Windows key is still down after a masked release"
        );
    } else {
        info!(
            windows_has_it_down,
            "shortcuts: the Windows key is up after a masked release"
        );
    }
}

/// Hands `pressed` on (it posts it elsewhere and returns at once).
fn press(pressed: Pressed) {
    ON_PRESS.with(|cell| {
        if let Some(on_press) = cell.get() {
            on_press(pressed);
        }
    });
}

/// Kaleo's Alt+Tab, while it is on: `Some` with the hook's answer for a
/// key it took, `None` to go on as before.
fn alt_tab(vk: u32, up: bool) -> Option<LRESULT> {
    let mut alt = ALT.with(Cell::get);
    if !ALT_TAB.load(Ordering::SeqCst) {
        if alt != AltKeys::default() {
            ALT.with(|cell| cell.set(AltKeys::default()));
        }
        return None;
    }
    if SWITCHER_SHOWN.load(Ordering::SeqCst) {
        alt.answered();
    }
    let was_open = alt.is_open();
    let verdict = alt.key(vk, up, Instant::now(), held);
    ALT.with(|cell| cell.set(alt));
    if was_open && !alt.is_open() && matches!(verdict, AltVerdict::Pass) {
        // Unanswered, and seen before the timer: Windows has Alt+Tab now.
        handed_on(vk == u32::from(VK_TAB) && !up);
    }
    match verdict {
        AltVerdict::Pass => None,
        AltVerdict::Swallow => Some(LRESULT(1)),
        AltVerdict::Take(key) => {
            if matches!(key, SwitchKey::Open { .. }) {
                SWITCHER_SHOWN.store(false, Ordering::SeqCst);
                wait_for_answer();
            }
            press(Pressed::Switch(key));
            Some(LRESULT(1))
        }
        AltVerdict::TakeMaskThenPass(key) => {
            stop_waiting();
            press(Pressed::Switch(key));
            mask();
            None
        }
        AltVerdict::MaskThenPass => {
            mask();
            None
        }
    }
}

/// Starts the timer that gives Alt+Tab to Windows if the switcher isn't
/// shown within [`ANSWER_WITHIN`].
fn wait_for_answer() {
    stop_waiting();
    let wait = u32::try_from(ANSWER_WITHIN.as_millis()).unwrap_or(250);
    // SAFETY: a thread timer on the hook thread, whose message loop
    // dispatches it; `answer_due` ends it.
    let id = unsafe { SetTimer(None, 0, wait, Some(answer_due)) };
    ANSWER_TIMER.with(|cell| cell.set(id));
}

fn stop_waiting() {
    let id = ANSWER_TIMER.with(|cell| cell.replace(0));
    if id != 0 {
        // SAFETY: the thread timer this thread set.
        let _ = unsafe { KillTimer(None, id) };
    }
}

/// [`ANSWER_WITHIN`] after Alt+Tab: unless the switcher is showing, the
/// Tab goes to Windows (its own switcher opens, Alt still held) and ours
/// closes.
unsafe extern "system" fn answer_due(_hwnd: HWND, _msg: u32, _id: usize, _time: u32) {
    stop_waiting();
    let mut alt = ALT.with(Cell::get);
    if SWITCHER_SHOWN.load(Ordering::SeqCst) {
        alt.answered();
    }
    let handed = alt.hand_on();
    ALT.with(|cell| cell.set(alt));
    if handed {
        handed_on(false);
    }
}

/// The switcher wasn't shown in time: ours closes and, unless `tab_passes`
/// (a Tab on its way to Windows now), a Tab is sent so Windows' own
/// switcher opens while Alt is held.
fn handed_on(tab_passes: bool) {
    stop_waiting();
    warn!("shortcuts: Alt+Tab went to Windows; the switcher wasn't shown in time");
    press(Pressed::Switch(SwitchKey::Cancel));
    if !tab_passes {
        send_keys(VIRTUAL_KEY(VK_TAB));
    }
}

/// The keys Windows has down now.
fn held() -> Held {
    // SAFETY: plain query.
    let down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    let (left, right) = (down(VK_LWIN), down(VK_RWIN));
    Held {
        win: left || right,
        right_win: right && !left,
        shift: down(VK_SHIFT),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
    }
}

/// Presses and releases the unassigned mask key, marked as ours, so the
/// Windows key's release that follows doesn't open Start.
fn mask() {
    send_keys(VIRTUAL_KEY(MASK_KEY));
}

fn is_windows_key(vk: u32) -> bool {
    vk == u32::from(VK_LWIN.0) || vk == u32::from(VK_RWIN.0)
}

/// Sends `event` again, as it came (key, scan code, press or release,
/// extended, its sender's mark), so it lands behind what the hook just
/// sent. False when Windows didn't take it.
fn send_again(event: &KBDLLHOOKSTRUCT) -> bool {
    let (Ok(vk), Ok(scan)) = (u16::try_from(event.vkCode), u16::try_from(event.scanCode)) else {
        return false;
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if event.flags.contains(LLKHF_UP) {
        flags |= KEYEVENTF_KEYUP;
    }
    if event.flags.contains(LLKHF_EXTENDED) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let input = [INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                dwExtraInfo: event.dwExtraInfo,
                ..Default::default()
            },
        },
    }];
    // SAFETY: one valid INPUT of the size passed.
    let sent = unsafe {
        SendInput(
            &input,
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    sent == 1
}

/// Sends the mask key's press and release and then the Windows key's
/// release `vk` (`VK_LWIN` or `VK_RWIN`), as one batch marked as ours, in
/// place of the release the hook is holding. Sent from the hook while that
/// release waits, the mask alone would come after it (a macro key or typing
/// tool sends the shortcut's keys in one burst), and Start would open. Keys
/// already queued behind the real release are sent again behind this one
/// ([`Handover`], never held past `HANDOVER_LIMIT`). Nothing waits on a
/// timer or another thread: the swap happens inside this one call on the
/// hook's own thread, and if that thread ever stalls, Windows passes keys
/// on by itself. False when Windows took none of it, so the real release
/// goes on as before; it then takes the mask sent after it.
fn masked_release(vk: u32) -> bool {
    let Ok(vk) = u16::try_from(vk) else {
        return false;
    };
    let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                dwFlags: flags,
                dwExtraInfo: OURS,
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(MASK_KEY, KEYBD_EVENT_FLAGS(0)),
        key(MASK_KEY, KEYEVENTF_KEYUP),
        key(vk, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    // SAFETY: three valid INPUTs of the size passed.
    let sent = unsafe {
        SendInput(
            &inputs,
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    match sent {
        3 => true,
        0 => {
            warn!("shortcuts: Windows refused the masked release; the real one goes on");
            false
        }
        // Part of the batch went in: the Windows key's release didn't, so
        // the real one must still go on.
        _ => {
            warn!(sent, "shortcuts: Windows took part of the masked release");
            false
        }
    }
}

/// Presses and releases `vk`, marked as ours so the hook lets it by.
fn send_keys(vk: VIRTUAL_KEY) {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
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
        warn!("shortcuts: Windows refused a key the hook sent");
    }
}
