//! Explorer's own interface for the tray, for Windows 10's kind of shell.
//!
//! There UI Automation gives the mirror each icon's tooltip and a way to
//! click it (`tray_icons`), and nothing else: no picture, no program, and
//! no word on whether the icon's app still runs. Windows draws a hidden
//! toolbar blank, its record of icons is written late, and an icon whose
//! app ended without taking it away stays in the toolbar whatever the
//! mirror does (CI runs 51520183201, 51519354978, 51523101824).
//!
//! Explorer itself tells all three to whoever registers with its tray
//! (`ITrayNotify`, class `25DEAD04-...`): one call for every icon it has,
//! with tooltip, program, picture and the app's window, and a call again
//! when an icon comes, changes or goes. The interface is not documented;
//! Windows' old Notification Area Icons page used it and Chrome does.
//! Seen answering another process on build 20348 (CI runs 51524315960 and
//! 51524918527), a changed picture and tooltip included. It reads only:
//! nothing is written, and nothing is asked of Explorer but the calls.
//!
//! One thread registers and then sleeps on the processes behind the
//! icons, so an app that ends is noticed at once and without polling.
//! Explorer's calls arrive on threads of its own choosing. A hung Explorer
//! can only stall that one thread: nobody waits for it.
//!
//! Where the interface doesn't answer, the mirror goes on without it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForMultipleObjects,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CopyIcon, DestroyIcon, GetIconInfo, HICON, ICONINFO, IsWindow,
};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

use super::apps::shell::icon_bitmaps_png;
use crate::tray::Wake;
use crate::tray_pictures::Record;

/// Explorer's tray, as a class to ask for.
const TRAY_NOTIFY: GUID = GUID::from_u128(0x25dead04_1eac_4911_9e3a_ad0a4ab560fd);

/// An icon went (the others: 0 it came, 1 it changed).
const WENT: u32 = 2;

/// Windows waits on at most 64 things at once: the stop and wake events
/// and up to 62 apps. A PC with more tray apps than that watches the first
/// 62; the others' icons still show, and go at the next change.
const MOST_WATCHED: usize = 62;

/// One icon as Explorer hands it over. The two texts and the picture are
/// Explorer's and only good during the call.
#[repr(C)]
struct NotifyItem {
    exe: PCWSTR,
    tip: PCWSTR,
    icon: HICON,
    window: HWND,
    preference: u32,
    id: u32,
    item: GUID,
}

/// The generated code for the declared methods it never calls would trip
/// `dead_code`, and the macros' own code some pedantic lints; they are
/// allowed here only.
#[allow(
    dead_code,
    non_snake_case,
    clippy::inline_always,
    clippy::ref_as_ptr,
    clippy::transmute_ptr_to_ptr
)]
mod declared {
    use super::{HRESULT, IUnknown, IUnknown_Vtbl, NotifyItem, interface};

    #[interface("d782ccba-afb0-43f1-94db-fda3779eaccb")]
    pub(super) unsafe trait INotificationCB: IUnknown {
        pub fn Notify(&self, event: u32, item: *const NotifyItem) -> HRESULT;
    }

    /// As Windows 8 and later have it.
    #[interface("d133ce13-3537-48ba-93a7-afcd5d2053b4")]
    pub(super) unsafe trait ITrayNotify: IUnknown {
        pub fn RegisterCallback(
            &self,
            callback: *mut core::ffi::c_void,
            handle: *mut u32,
        ) -> HRESULT;
        pub fn UnregisterCallback(&self, handle: *mut u32) -> HRESULT;
        fn SetPreference(&self, item: *const NotifyItem) -> HRESULT;
        fn EnableAutoTray(&self, enabled: i32) -> HRESULT;
        fn DoAction(&self, enabled: i32) -> HRESULT;
    }
}
use declared::{INotificationCB, INotificationCB_Impl, ITrayNotify};

/// What is kept of an icon.
#[derive(Debug, Clone)]
struct Item {
    /// The app's window, as a number: what tells two icons apart, with
    /// `id` and `guid`.
    window: isize,
    id: u32,
    guid: GUID,
    /// The app's process, to notice it ending.
    process: u32,
    tooltip: String,
    executable: String,
    /// Its picture as a PNG, if one could be made.
    picture: Option<Vec<u8>>,
}

/// Every icon Explorer told of, while registered.
static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
/// Explorer has answered at least once since the last registration.
static LIVE: AtomicBool = AtomicBool::new(false);
/// Something changed since the mirror last looked.
static DIRTY: AtomicBool = AtomicBool::new(false);
/// The listening thread's two events, as numbers: stop, and "the apps to
/// watch changed". Zero while nobody listens.
static EVENTS: Mutex<(isize, isize)> = Mutex::new((0, 0));

fn items() -> std::sync::MutexGuard<'static, Vec<Item>> {
    ITEMS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Explorer's calls. `#[implement]` generates code that trips two pedantic
/// lints (`inline(always)` and `as` pointer casts); they are allowed for
/// the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod listener {
    use std::sync::atomic::Ordering;

    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    use windows::core::{HRESULT, PCWSTR, implement};

    use super::{
        DIRTY, INotificationCB, INotificationCB_Impl, Item, LIVE, NotifyItem, WENT, items, picture,
        signal,
    };
    use crate::tray::Wake;
    use crate::tray_pictures::plain;

    /// Explorer's calls.
    #[implement(INotificationCB)]
    pub(super) struct Listener {
        pub(super) wake: Wake,
    }

    impl INotificationCB_Impl for Listener_Impl {
        unsafe fn Notify(&self, event: u32, item: *const NotifyItem) -> HRESULT {
            // SAFETY: Explorer's own record, valid for this call, or null.
            let Some(given) = (unsafe { item.as_ref() }) else {
                return HRESULT(0);
            };
            let text = |text: PCWSTR| {
                if text.is_null() {
                    String::new()
                } else {
                    // SAFETY: a NUL-terminated text of Explorer's, valid for
                    // this call.
                    unsafe { text.to_string() }.unwrap_or_default()
                }
            };
            let window = given.window.0 as isize;
            let same = |kept: &Item| {
                kept.window == window && kept.id == given.id && kept.guid == given.item
            };
            let mut watch = false;
            if event == WENT {
                items().retain(|kept| !same(kept));
            } else {
                let mut process = 0u32;
                // SAFETY: a window handle that may be stale, which gives 0.
                unsafe { GetWindowThreadProcessId(given.window, Some(&raw mut process)) };
                let new = Item {
                    window,
                    id: given.id,
                    guid: given.item,
                    process,
                    tooltip: plain(&text(given.tip)),
                    executable: text(given.exe),
                    picture: picture(given.icon),
                };
                let mut items = items();
                if let Some(kept) = items.iter_mut().find(|kept| same(kept)) {
                    watch = kept.process != new.process;
                    *kept = new;
                } else {
                    watch = true;
                    items.push(new);
                }
            }
            LIVE.store(true, Ordering::SeqCst);
            DIRTY.store(true, Ordering::SeqCst);
            if watch {
                signal(|events| events.1);
            }
            (self.wake)();
            HRESULT(0)
        }
    }
}
use listener::Listener;

/// The picture behind Explorer's handle, as a PNG. The handle is only
/// good during Explorer's call, so it is copied and drawn here.
fn picture(icon: HICON) -> Option<Vec<u8>> {
    if icon.is_invalid() {
        return None;
    }
    // SAFETY: a copy of an icon, destroyed below.
    let copy = unsafe { CopyIcon(icon) }.ok()?;
    let mut info = ICONINFO::default();
    // SAFETY: `info` outlives the call; its two bitmaps are deleted below.
    let png = unsafe { GetIconInfo(copy, &raw mut info) }
        .ok()
        .and_then(|()| icon_bitmaps_png(info.hbmColor, info.hbmMask));
    for bitmap in [info.hbmColor, info.hbmMask] {
        // SAFETY: a bitmap `GetIconInfo` made (or none), deleted once.
        let _ = unsafe { DeleteObject(bitmap.into()) };
    }
    // SAFETY: our own copy, destroyed once.
    let _ = unsafe { DestroyIcon(copy) };
    png
}

/// Sets one of the listening thread's events, if it listens.
fn signal(which: impl Fn(&(isize, isize)) -> isize) {
    let event = which(&EVENTS.lock().unwrap_or_else(PoisonError::into_inner));
    if event != 0 {
        // SAFETY: an event of ours that lives as long as it is in `EVENTS`.
        let _ = unsafe { SetEvent(HANDLE(event as *mut core::ffi::c_void)) };
    }
}

/// Whether a thread listens to Explorer's tray.
pub fn listening() -> bool {
    EVENTS.lock().unwrap_or_else(PoisonError::into_inner).0 != 0
}

/// Starts listening to Explorer's tray, once: `wake` runs when an icon's
/// picture, tooltip or program changes, when one comes or goes, and when
/// an icon's app ends. Call [`stop`] before starting again.
pub fn start(wake: Wake) {
    let mut events = EVENTS.lock().unwrap_or_else(PoisonError::into_inner);
    if events.0 != 0 {
        return;
    }
    // SAFETY: an unnamed event, closed by the thread that listens.
    let event = || unsafe { CreateEventW(None, false, false, None) };
    let made = (event(), event());
    let (Ok(stop), Ok(changed)) = made else {
        tracing::warn!("tray icons: no events for Explorer's tray interface");
        return;
    };
    *events = (stop.0 as isize, changed.0 as isize);
    drop(events);
    let (stop, changed) = (stop.0 as isize, changed.0 as isize);
    let spawned = std::thread::Builder::new()
        .name("tray-notify".into())
        .spawn(move || listen(&wake, stop, changed));
    if let Err(err) = spawned {
        tracing::warn!(%err, "tray icons: no thread for Explorer's tray interface");
        forget(stop, changed);
    }
}

/// Stops listening. Returns at once: the thread unregisters by itself and
/// closes its events, and what it kept is dropped here. Another can start
/// straight away.
pub fn stop() {
    let (stop, _) = std::mem::take(&mut *EVENTS.lock().unwrap_or_else(PoisonError::into_inner));
    if stop != 0 {
        // SAFETY: the listening thread's event, which it closes only
        // after it was woken by it or ended by itself; in the second case
        // it had already taken it out of `EVENTS`.
        let _ = unsafe { SetEvent(HANDLE(stop as *mut core::ffi::c_void)) };
    }
    LIVE.store(false, Ordering::SeqCst);
    items().clear();
}

/// The thread is gone or never came: its events are closed and forgotten.
fn forget(stop: isize, changed: isize) {
    let mut events = EVENTS.lock().unwrap_or_else(PoisonError::into_inner);
    if *events == (stop, changed) {
        *events = (0, 0);
    }
    drop(events);
    for event in [stop, changed] {
        // SAFETY: an event of ours, closed once, after it left `EVENTS`.
        let _ = unsafe { CloseHandle(HANDLE(event as *mut core::ffi::c_void)) };
    }
}

/// The listening thread: registers, sleeps on the icons' apps, unregisters.
fn listen(wake: &Wake, stop: isize, changed: isize) {
    // SAFETY: this thread's own COM apartment, left below.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let listener: INotificationCB = Listener { wake: wake.clone() }.into();
    // SAFETY: plain COM creation; Explorer is the server.
    let tray: windows::core::Result<ITrayNotify> =
        unsafe { CoCreateInstance(&TRAY_NOTIFY, None, CLSCTX_LOCAL_SERVER) };
    let mut handle = 0u32;
    let registered = tray.as_ref().is_ok_and(|tray| {
        // SAFETY: `listener` outlives the registration; `handle` the call.
        unsafe {
            tray.RegisterCallback(windows::core::Interface::as_raw(&listener), &raw mut handle)
        }
        .is_ok()
    });
    if registered {
        tracing::info!(
            icons = items().len(),
            "tray icons: Explorer's tray interface answers"
        );
        sleep_on_apps(wake, stop, changed);
        if let Ok(tray) = &tray {
            // SAFETY: the handle `RegisterCallback` gave.
            let _ = unsafe { tray.UnregisterCallback(&raw mut handle) };
        }
    } else {
        tracing::warn!(
            created = tray.is_ok(),
            "tray icons: Explorer's tray interface doesn't answer; no pictures of fresh icons"
        );
    }
    drop(tray);
    drop(listener);
    if com.is_ok() {
        // SAFETY: pairs with the `CoInitializeEx` above.
        unsafe { CoUninitialize() };
    }
    forget(stop, changed);
}

/// Sleeps until an icon's app ends (the mirror is woken), the set of apps
/// changes (the wait starts over) or the stop is asked for.
fn sleep_on_apps(wake: &Wake, stop: isize, changed: isize) {
    let event = |number: isize| HANDLE(number as *mut core::ffi::c_void);
    // Apps that ended while their icon stayed: not waited on again, or a
    // process someone still holds open would wake this thread for ever.
    let mut ended: Vec<u32> = Vec::new();
    loop {
        let mut processes: Vec<u32> = items()
            .iter()
            .map(|item| item.process)
            .filter(|process| *process != 0)
            .collect();
        processes.sort_unstable();
        processes.dedup();
        ended.retain(|process| processes.contains(process));
        processes.retain(|process| !ended.contains(process));
        processes.truncate(MOST_WATCHED);
        let opened: Vec<(u32, HANDLE)> = processes
            .iter()
            .filter_map(|process| {
                // SAFETY: opens a process only to wait for its end.
                unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, *process) }
                    .ok()
                    .map(|handle| (*process, handle))
            })
            .collect();
        let mut handles = vec![event(stop), event(changed)];
        handles.extend(opened.iter().map(|(_, handle)| *handle));
        // SAFETY: live handles of ours, at most 64.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        for (_, handle) in &opened {
            // SAFETY: opened above, closed once.
            let _ = unsafe { CloseHandle(*handle) };
        }
        let at = usize::try_from(woken.0.wrapping_sub(WAIT_OBJECT_0.0)).unwrap_or(usize::MAX);
        match at {
            // Asked to stop.
            0 => return,
            // Other apps to watch.
            1 => {}
            // An app ended: its icon may still be in Explorer's toolbar.
            _ => {
                let Some((process, _)) = at.checked_sub(2).and_then(|at| opened.get(at)) else {
                    // The wait itself failed.
                    return;
                };
                ended.push(*process);
                DIRTY.store(true, Ordering::SeqCst);
                wake();
            }
        }
    }
}

/// Whether something changed since the last call.
pub fn changed() -> bool {
    DIRTY.swap(false, Ordering::SeqCst)
}

/// Whether Explorer has told of its icons, so [`records`] is the whole
/// truth and a picture can change.
pub fn live() -> bool {
    LIVE.load(Ordering::SeqCst)
}

/// The icons as records for pairing, each with its picture as it is now.
pub fn records() -> Vec<(Record, Option<Vec<u8>>)> {
    items()
        .iter()
        .map(|item| {
            (
                Record {
                    executable: item.executable.clone(),
                    tooltip: item.tooltip.clone(),
                    promoted: true,
                },
                item.picture.clone(),
            )
        })
        .collect()
}

/// Whether the icon with this tooltip (and, where it has one, this id of
/// its own, as UI Automation spells it: `{GUID}`) is one whose app has
/// ended without taking it away. Unknown icons are not.
pub fn left_behind(tooltip: &str, automation_id: &str) -> bool {
    let wanted = automation_id.trim_matches(['{', '}']);
    let items = items();
    let by_id = (!wanted.is_empty())
        .then(|| {
            items
                .iter()
                .find(|item| format!("{:?}", item.guid).eq_ignore_ascii_case(wanted))
        })
        .flatten();
    let Some(item) = by_id.or_else(|| items.iter().find(|item| item.tooltip == tooltip)) else {
        return false;
    };
    // SAFETY: a window handle that may be stale, which is the question.
    item.window == 0
        || !unsafe { IsWindow(Some(HWND(item.window as *mut core::ffi::c_void))) }.as_bool()
}
