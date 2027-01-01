//! The keyboard shortcut that takes focus to the dock (Ctrl+Win+Alt+D, and
//! Win+Alt+D where Windows doesn't keep it for its clock). While a
//! toast shows, the first press takes focus to the toast instead and the
//! next goes on to the dock. Otherwise the dock
//! comes to the front and focus lands on the app in front, else the first
//! app, so the arrow keys and Enter work at once.
//!
//! And the taskbar's own shortcuts, taken over while the dock stands in for
//! the taskbar (`kaleo_core::shortcuts`): Win+1 to Win+0 act on the dock's
//! apps, Win+T and Win+B give the dock the keyboard. Given back to Windows
//! before the taskbar comes back.
//!
//! And, opt-in ("Use Kaleo Dock’s Alt+Tab" in the dock's menu), Alt+Tab opens
//! the dock's switcher (`switcher`) through the same hook. Given back with
//! the rest: off, any open switcher closed, Alt's release masked.
//!
//! And the widgets' own, Ctrl+Alt with a letter ([`WidgetKey`]): off until
//! the user switches one on in its widget.
//!
//! And the Scenes', Alt with 1 to 7 and with 0 ([`scene_key`]).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use kaleo_core::alt_tab::{CHOOSE_WITHIN, SwitchKey};
use kaleo_core::keys_route::{self, Out, Place, Presses};
use kaleo_core::shortcuts::{AppKeys, Shortcut};
use kaleo_core::win::shortcut_keys::{self, KeyHook, Pressed};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayoutList, HKL, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MapVirtualKeyExW, RegisterHotKey, ToUnicodeEx, UnregisterHotKey, VK_CONTROL, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
    WM_HOTKEY,
};

use crate::dock;
use crate::ipc::{APPS, FocusApps, KeysTo, KeysToDock};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The keyboard hook, while the dock has the taskbar's shortcuts.
static KEYS: Mutex<Option<KeyHook>> = Mutex::new(None);
/// "Use Kaleo Dock’s Alt+Tab", as saved.
static ALT_TAB: AtomicBool = AtomicBool::new(false);

/// The saved "Use Kaleo Dock’s Alt+Tab", read at start.
pub fn configure_alt_tab(on: bool) {
    ALT_TAB.store(on, Ordering::SeqCst);
}

/// Whether "Use Kaleo Dock’s Alt+Tab" is on.
pub fn alt_tab_on() -> bool {
    ALT_TAB.load(Ordering::SeqCst)
}

/// "Use Kaleo Dock’s Alt+Tab" from the dock's menu: applied at once and saved
/// to settings.json, keeping everything else in it. Main thread.
pub fn save_alt_tab(on: bool) {
    ALT_TAB.store(on, Ordering::SeqCst);
    let hooked = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some();
    shortcut_keys::set_alt_tab(on && hooked);
    if !on {
        crate::switcher::close_now();
    }
    info!(on, "shortcuts: Kaleo's Alt+Tab");
    crate::settings_write::change("shortcuts: Kaleo's Alt+Tab", move |settings| {
        settings.shortcuts.alt_tab = on;
    });
}

/// Registers the shortcuts. Done once, after the dock window exists.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(Ok(window)) = app
        .get_webview_window(dock::LABEL)
        .map(|window| window.hwnd())
    else {
        warn!("shortcut: no dock window");
        return;
    };
    let handle = app.clone();
    let got = kaleo_core::win::hotkey::listen(window, move |front| {
        if !front {
            warn!("shortcut: Windows kept another window in front");
            return;
        }
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            // A toast that shows gets the first press, so it can be
            // answered from the keyboard (Esc gives the keyboard back);
            // pressed again, the shortcut goes on to the dock
            // (`kaleo_core::notifications::ToastKeys`, with its test).
            if crate::notifications::keys().takes_shortcut() && crate::notifications::focus() {
                info!("shortcut: toast focused");
                return;
            }
            focus_dock(&app);
        });
    });
    if got.is_empty() {
        warn!("shortcut: Windows refused every dock shortcut; click the dock, then Tab");
    } else {
        // One line for all of them: CI reads the first and presses the keys
        // with Ctrl when it names them.
        let labels: Vec<_> = got.iter().map(|shortcut| shortcut.label).collect();
        info!(shortcut = labels.join(", "), "shortcut: focuses the dock");
    }
}

/// The dock is in front: a hidden dock comes back, and keyboard focus goes
/// into its page, then to an app.
fn focus_dock(app: &AppHandle) {
    // The keyboard goes to the dock: no give-back from what closes.
    crate::menu::close_for_keys();
    crate::panel::close_for_keys();
    dock::shortcut();
    let Some(window) = app.get_webview_window(dock::LABEL) else {
        return;
    };
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcut: could not focus the dock");
        return;
    }
    rearm_keys(shortcut_keys::Rearm::KeysToDock);
    if let Err(err) = FocusApps.emit_to(app, dock::LABEL) {
        warn!(%err, "shortcut: could not tell the dock");
    }
    info!("shortcut: dock focused");
}

/// A menu opened from the dock's keyboard closed without a choice: the
/// keyboard goes back to the dock, to the app it was on. Main thread.
pub fn refocus_dock() {
    let Some(window) = APP
        .get()
        .and_then(|app| app.get_webview_window(dock::LABEL))
    else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if !kaleo_core::win::popup::take_foreground(hwnd) {
        warn!("shortcut: Windows kept the keyboard elsewhere");
        return;
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcut: could not focus the dock");
    }
}

/// The dock has taken the taskbar's place: the taskbar's shortcuts act on
/// the dock from now on. Main thread.
pub fn take_keys(app: &AppHandle) {
    let mut keys = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if keys.is_some() {
        return;
    }
    let handle = app.clone();
    *keys = KeyHook::install(move |press| {
        let app = handle.clone();
        let at = Instant::now();
        let _ = handle.run_on_main_thread(move || match press {
            Pressed::Shortcut(shortcut) => pressed(&app, shortcut),
            Pressed::Switch {
                key: SwitchKey::Choose,
                opening,
            } if at.elapsed() >= CHOOSE_WITHIN => {
                crate::switcher::key(SwitchKey::Cancel, opening, at);
            }
            Pressed::Switch { key, opening } => crate::switcher::key(key, opening, at),
            // Start opens: a hidden dock comes in, as the taskbar does
            // (Figma, "Auto-hide - motion and rules": Reveal).
            Pressed::WindowsKey => dock::shortcut(),
            Pressed::F6 { back, front } => f6_pressed(&app, back, front),
        });
    });
    if keys.is_some() {
        info!("shortcuts: Win+1 to Win+0, Win+T and Win+B act on the dock");
        if alt_tab_on() {
            shortcut_keys::set_alt_tab(true);
            info!("shortcuts: Kaleo's Alt+Tab is on");
        }
    }
}

/// The taskbar's shortcuts go back to Windows. Before the taskbar is put
/// back, on every orderly ending.
pub fn give_back_keys() {
    shortcut_keys::set_alt_tab(false);
    crate::switcher::close_now();
    let hook = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    drop(hook);
}

/// A taskbar shortcut, on the main thread. A hidden dock comes back for
/// each, and an open menu or panel closes, as the taskbar's do.
fn pressed(app: &AppHandle, shortcut: Shortcut) {
    // Read before anything closes: a menu or panel that closes hands the
    // keyboard back to the dock that owns it, and Win+T from an open menu
    // then counted as a second Win+T and moved on from the last app (CI,
    // win-keys-from-ours: 0 of 20). A menu having the keyboard is not the
    // dock having it.
    let dock_had_keys = dock_in_front(app);
    // A shortcut that sends the keyboard to the dock decides where it goes:
    // what it closes must not give the keyboard back as well. Opening an
    // app goes through the apps thread after the give-back, in order.
    if keys_to_dock_for(shortcut) {
        crate::menu::close_for_keys();
        crate::panel::close_for_keys();
    } else {
        crate::menu::close_now();
        crate::panel::close_now();
    }
    dock::shortcut();
    match shortcut {
        Shortcut::App {
            slot,
            how: AppKeys::Menu,
        } => {
            let key = usize::from(slot).checked_sub(1).and_then(|at| {
                APPS.lock()
                    .ok()
                    .and_then(|apps| apps.get(at).map(|app| app.key.clone()))
            });
            let result = if key.is_some() {
                "app menu"
            } else {
                "no app in that slot"
            };
            info!(slot, how = ?AppKeys::Menu, result, "shortcuts: Win+N");
            if let Some(key) = key {
                keys_to_dock(app, KeysTo::AppMenu(key));
            }
        }
        Shortcut::App { slot, how } => crate::apps::shortcut(slot, how),
        Shortcut::Apps => {
            info!(dock_had_keys, "shortcuts: Win+T");
            // Whether this Win+T follows one with the dock still in front is
            // read here, from Windows, not guessed by the page from its own
            // focus: the dock focusing its web view again on a second Win+T
            // blurs the page for a moment, and the page took that as the
            // dock having been left (CI: the second Win+T went back to the
            // first app in every run).
            let to = if dock_had_keys {
                KeysTo::NextApp
            } else {
                KeysTo::FirstApp
            };
            keys_to_dock(app, to);
        }
        Shortcut::Tray => {
            info!("shortcuts: Win+B");
            keys_to_dock(app, KeysTo::Tray);
        }
    }
}

/// Whether `shortcut` sends the keyboard to the dock itself: Win+T, Win+B
/// and an app's menu (Win+Alt+N). Opening or switching an app doesn't.
const fn keys_to_dock_for(shortcut: Shortcut) -> bool {
    !matches!(
        shortcut,
        Shortcut::App { how, .. } if !matches!(how, AppKeys::Menu)
    )
}

/// The keyboard hook is installed again, in front (`KeyHook::rearm`): once
/// the dock has the keyboard, and after the moments Windows most often
/// drops a hook (sleep, the lock screen, a display change). Logged with
/// `why`.
pub fn rearm_keys(why: shortcut_keys::Rearm) {
    if let Some(hook) = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        hook.rearm(why);
    }
}

/// Whether the dock's window has the keyboard now (a shortcut brought it
/// forward; a click never does).
pub fn dock_in_front(app: &AppHandle) -> bool {
    let Some(hwnd) = app
        .get_webview_window(dock::LABEL)
        .and_then(|window| window.hwnd().ok())
    else {
        return false;
    };
    // SAFETY: takes nothing; only reads which window is in front.
    unsafe { GetForegroundWindow() == hwnd }
}

/// The F6 presses on their way to a page, for [`keys_on`].
static F6: Mutex<Option<Presses>> = Mutex::new(None);

/// The hook saw F6 go down with `front` in front. Noted if that is one of
/// the windows whose pages answer it ([`keys_on`]); Settings has none of it.
fn f6_pressed(app: &AppHandle, back: bool, front: isize) {
    let answers = [dock::LABEL, crate::island::LABEL, crate::widgets::LABEL];
    let window = |label: &&str| app.get_webview_window(label)?.hwnd().ok();
    if answers
        .iter()
        .filter_map(window)
        .any(|hwnd| hwnd.0 as isize == front)
    {
        presses(|presses| presses.pressed(Instant::now(), back));
    }
}

fn presses<T>(ask: impl FnOnce(&mut Presses) -> T) -> T {
    let mut presses = F6.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    ask(presses.get_or_insert_default())
}

/// F6 at `from`: the keyboard goes on to the next of the dock, the Island
/// and the widgets, or back with Shift. The hook says whether Shift was
/// down when F6 was pressed; `page` is what the page took it for. Nothing
/// comes to the front for it. Main thread.
pub fn keys_on(app: &AppHandle, from: Place, page: bool) {
    let back = presses(|presses| presses.answered(Instant::now(), page));
    if back != page {
        info!(back, page, "shortcuts: the page had Shift wrong at F6");
    }
    let mut out = Out {
        island: crate::island::in_sight(),
        widgets: crate::widgets::in_reading_order(),
    };
    let mut at = from;
    // One that Windows keeps the keyboard from is passed over too.
    for _ in 0..out.widgets.len() + 2 {
        at = keys_route::next(at, back, &out);
        let took = match at {
            Place::Dock if from == Place::Dock => return,
            Place::Dock => {
                dock::shortcut();
                keys_to_dock(app, KeysTo::FirstApp);
                true
            }
            Place::Island => crate::island::take_keys(app),
            Place::Widget(id) => crate::widgets::take_keys(app, id),
        };
        if took {
            info!(?from, to = ?at, back, "shortcuts: F6");
            return;
        }
        match at {
            Place::Island => out.island = false,
            _ => out.widgets.clear(),
        }
    }
}

/// Edit dock hands the keyboard on to the dock. Main thread.
pub fn keys_to_first_app(app: &AppHandle) {
    keys_to_dock(app, KeysTo::FirstApp);
}

/// The dock takes the keyboard and its page puts focus on `to`.
fn keys_to_dock(app: &AppHandle, to: KeysTo) {
    let Some(window) = app.get_webview_window(dock::LABEL) else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if !kaleo_core::win::popup::take_foreground(hwnd) {
        warn!("shortcuts: Windows kept another window in front");
        return;
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcuts: could not focus the dock");
        return;
    }
    // With the dock's page holding the keyboard, a later Windows-key press
    // reached Windows unseen by the hook (CI, Win+T twice): the hook goes
    // back in front of anything installed since.
    rearm_keys(shortcut_keys::Rearm::KeysToDock);
    if let Err(err) = KeysToDock(to).emit_to(app, dock::LABEL) {
        warn!(%err, "shortcuts: could not tell the dock");
    }
}

/// The shortcuts of widgets: Ctrl+Alt with a letter, as the design has
/// them. Off until the user switches one on at the key cap in its widget,
/// because Word and `AltGr` use them too, and given back when it is
/// switched off there and with the last such widget. The exit does nothing
/// about them: Windows frees them with the process, and nothing may hold
/// up the taskbar's way back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKey {
    Ruler = 1,
    Reference = 2,
}

impl WidgetKey {
    const fn letter(self) -> char {
        match self {
            Self::Ruler => 'M',
            Self::Reference => 'R',
        }
    }
}

/// What the thread below can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Widget(WidgetKey),
    /// Alt with this number.
    Scene(u8),
}

impl Key {
    /// Its number to Windows, one of its own each.
    const fn id(self) -> i32 {
        match self {
            Self::Widget(key) => key as i32,
            Self::Scene(number) => 10 + number as i32,
        }
    }
}

type Press = Box<dyn Fn() + Send>;

/// One key to hold or, without `press`, to give back.
struct KeyAsk {
    key: Key,
    press: Option<Press>,
    tell: Sender<Held>,
}

struct Held {
    works: bool,
    /// The thread still holds a key; without one it ends.
    any: bool,
}

/// The thread that holds the widgets' and the Scenes' shortcuts: Windows sends a press to
/// the one that asked for it. It sleeps until then, and there is none while
/// no such shortcut is on.
struct WidgetKeys {
    id: u32,
    asks: Sender<KeyAsk>,
    thread: JoinHandle<()>,
}

static WIDGET_KEYS: Mutex<Option<WidgetKeys>> = Mutex::new(None);

/// The most the asking thread, sometimes the dock's own, waits for it.
const WIDGET_KEY_WAIT: Duration = Duration::from_millis(500);

/// Holds a widget's shortcut, or gives it back without `press`. Whether it
/// works now: it doesn't when another program has it, or when it types a
/// letter on one of the user's keyboards.
pub fn widget_key(key: WidgetKey, press: Option<Press>) -> bool {
    hold(Key::Widget(key), press)
}

/// Holds a Scene's shortcut, Alt with `number`, or gives it back without
/// `press`. Whether it works now: it doesn't when another program has it.
pub fn scene_key(number: u8, press: Option<Press>) -> bool {
    hold(Key::Scene(number), press)
}

fn hold(key: Key, press: Option<Press>) -> bool {
    let mut keys = WIDGET_KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if keys.as_ref().is_some_and(|keys| keys.thread.is_finished()) {
        *keys = None;
    }
    if keys.is_none() {
        if press.is_none() {
            return false;
        }
        *keys = start_widget_keys();
    }
    let (tell, told) = mpsc::channel();
    let asked = keys.as_ref().is_some_and(|keys| {
        keys.asks.send(KeyAsk { key, press, tell }).is_ok()
            // SAFETY: plain values; the thread looks for the ask at this.
            && unsafe { PostThreadMessageW(keys.id, WM_APP, WPARAM(0), LPARAM(0)) }.is_ok()
    });
    if !asked {
        // The next ask starts anew.
        *keys = None;
        warn!(?key, "shortcuts: a widget's, nobody to ask");
        return false;
    }
    let Ok(held) = told.recv_timeout(WIDGET_KEY_WAIT) else {
        // It is busy with a press and does this one after it.
        warn!(?key, "shortcuts: a widget's, no answer yet");
        return false;
    };
    if !held.any
        && let Some(keys) = keys.take()
        && keys.thread.join().is_err()
    {
        warn!("shortcuts: the widgets' thread failed");
    }
    info!(?key, works = held.works, "shortcuts: a widget's");
    held.works
}

fn start_widget_keys() -> Option<WidgetKeys> {
    let (asks, asked) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    let thread = std::thread::Builder::new()
        .name("widget shortcuts".into())
        .spawn(move || {
            let mut message = MSG::default();
            // SAFETY: a local to fill; this makes the thread's queue, so
            // that nothing posted from now on is lost.
            let _ = unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE) };
            // SAFETY: takes no arguments.
            let _ = tell.send(unsafe { GetCurrentThreadId() });
            hold_widget_keys(&asked);
        })
        .map_err(|err| warn!(%err, "shortcuts: no thread for the widgets'"))
        .ok()?;
    let id = told.recv().ok()?;
    Some(WidgetKeys { id, asks, thread })
}

fn hold_widget_keys(asked: &Receiver<KeyAsk>) {
    let mut held: Vec<(Key, Press)> = Vec::new();
    let mut message = MSG::default();
    // SAFETY: a local to fill. 0 is WM_QUIT and -1 an error: both end it.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        if message.message == WM_HOTKEY {
            let pressed = held
                .iter()
                .find(|(key, _)| usize::try_from(key.id()) == Ok(message.wParam.0));
            if let Some((key, press)) = pressed {
                // The app in front saw Alt go down and never the number: it
                // would take Alt's release for Alt alone and open its menu
                // (KD-669).
                if matches!(key, Key::Scene(_)) {
                    kaleo_core::win::shortcut_keys::mask_alt();
                }
                press();
            }
        }
        while let Ok(KeyAsk { key, press, tell }) = asked.try_recv() {
            let at = held.iter().position(|(one, _)| *one == key);
            match (at, press) {
                (None, Some(press)) => {
                    if register(key) {
                        held.push((key, press));
                    }
                }
                (Some(at), None) => {
                    drop(held.remove(at));
                    // SAFETY: a hotkey of this thread.
                    if let Err(err) = unsafe { UnregisterHotKey(None, key.id()) } {
                        warn!(?key, %err, "shortcuts: a widget's stayed");
                    }
                }
                _ => {}
            }
            let any = !held.is_empty();
            let works = held.iter().any(|(one, _)| *one == key);
            let _ = tell.send(Held { works, any });
            if !any {
                return;
            }
        }
    }
}

fn register(key: Key) -> bool {
    let (how, press) = match key {
        Key::Widget(widget) => (MOD_CONTROL | MOD_ALT, u32::from(widget.letter())),
        Key::Scene(number) => (MOD_ALT, u32::from(b'0' + number.min(9))),
    };
    if matches!(key, Key::Widget(_)) && types_a_letter(press) {
        info!(?key, "shortcuts: a keyboard types a letter with it");
        return false;
    }
    // SAFETY: a hotkey of this thread, with no window; freed with the thread.
    unsafe { RegisterHotKey(None, key.id(), how | MOD_NOREPEAT, press) }.is_ok()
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

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY};

    use super::{Key, WIDGET_KEYS, WidgetKey, register, scene_key, widget_key};

    /// Whether another program could have the shortcut now.
    fn is_free(key: WidgetKey) -> bool {
        is_free_key(Key::Widget(key))
    }

    fn is_free_key(key: Key) -> bool {
        let free = register(key);
        if free {
            // SAFETY: a hotkey of this thread.
            let _ = unsafe { UnregisterHotKey(None, key.id()) };
        }
        free
    }

    #[test]
    fn a_widget_s_shortcut_is_held_only_while_it_is_on() {
        let keys = [WidgetKey::Ruler, WidgetKey::Reference];
        // Nobody asked: neither is taken.
        assert!(keys.into_iter().all(is_free));
        assert!(keys.into_iter().all(|key| !widget_key(key, None)));
        assert!(
            keys.into_iter()
                .all(|key| widget_key(key, Some(Box::new(|| {}))))
        );
        assert!(!keys.into_iter().any(is_free));
        assert!(!widget_key(WidgetKey::Ruler, None));
        assert_eq!(keys.map(is_free), [true, false]);
        widget_key(WidgetKey::Reference, None);
        assert!(keys.into_iter().all(is_free));

        // Asked while a press still runs, it answers in time all the same,
        // and gives the key back after the press.
        let slow = || std::thread::sleep(Duration::from_millis(1500));
        assert!(widget_key(WidgetKey::Ruler, Some(Box::new(slow))));
        let thread = WIDGET_KEYS.lock().unwrap().as_ref().unwrap().id;
        let pressed = WPARAM(WidgetKey::Ruler as usize);
        // SAFETY: plain values, to the thread started above.
        unsafe { PostThreadMessageW(thread, WM_HOTKEY, pressed, LPARAM(0)) }.unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let asked = Instant::now();
        assert!(!widget_key(WidgetKey::Ruler, None));
        assert!(asked.elapsed() < Duration::from_secs(1));
        while !is_free(WidgetKey::Ruler) {
            assert!(asked.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(50));
        }

        // A Scene's beside a widget's: each goes back by itself.
        let scenes = [Key::Scene(0), Key::Scene(7)];
        assert!(scenes.into_iter().all(is_free_key));
        assert!(widget_key(WidgetKey::Ruler, Some(Box::new(|| {}))));
        let held = [0, 7].map(|number| scene_key(number, Some(Box::new(|| {}))));
        assert_eq!(held, [true; 2]);
        assert!(!widget_key(WidgetKey::Ruler, None));
        assert_eq!(scenes.map(is_free_key), [false; 2]);
        assert!(![0, 7].map(|number| scene_key(number, None)).contains(&true));
        assert!(scenes.into_iter().all(is_free_key));
    }
}
