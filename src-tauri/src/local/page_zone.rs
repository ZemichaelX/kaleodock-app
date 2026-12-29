//! A page whose clock is in another zone than the PC's is put right.
//!
//! A page has its zone from the browser, which hears Windows say that the
//! zone was set and tells every page. But the browser notes the zone it
//! starts in only when it has nothing better to do (`TimeZoneMonitorWin` in
//! Chromium), a while after the first page is there. A change before that is
//! noted as if it had always been so: it tells nobody, however often Windows
//! says it, and pages made later start in the old zone too. That is the PC
//! that finds its zone by itself just as the user signs in and Kaleo starts.
//!
//! So a page asks (src/zone/zone.ts) as it starts and whenever Windows says
//! that the clock was set. One that stays behind is given the zone by name,
//! the way a browser's developer tools do. From then on it goes by that
//! name, and by the next one it is given here.
//!
//! The zone belongs to the page process, which all of Kaleo's pages share
//! (`--process-per-site`), and the page that gave it first holds it: until
//! that one is gone no other can set another zone, and with it the zone goes
//! back to the browser's. So the dock's page, there as long as Kaleo is, is
//! always the first to be given it, whichever page asked.

use kaleo_core::wall;
use kaleo_core::win::clock;
use tauri::{Manager, WebviewWindow};
use tracing::{info, warn};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{HSTRING, PCSTR, s, w};

/// Whether the page in `window` is in the zone the PC is in, by what it has
/// `seen` ([`wall::agrees`]). With `put_right`, one that isn't is put there.
pub fn look(window: &WebviewWindow, seen: &[(u32, i32)], put_right: bool) -> bool {
    let right = wall::agrees(seen, clock::shown);
    if !right && put_right {
        if let Some(zone) = name(seen) {
            put(turns(window), zone);
        } else {
            warn!(page = window.label(), "a page is in another zone: no name");
        }
    }
    right
}

/// What the browser calls the zone the PC is in.
fn name(seen: &[(u32, i32)]) -> Option<String> {
    let (key, no_summer) = clock::zone();
    // Windows is told never to change the clocks: the zone's own name would
    // change them.
    if no_summer {
        let at = i64::from(seen.first()?.0) * 60_000;
        if let Some(name) = wall::without_summer(clock::shown(at) - at) {
            return Some(name);
        }
    }
    by_windows_name(&key)
}

/// `ucal_getTimeZoneIDForWindowsID` of Windows' own ICU.
type ForWindowsId = unsafe extern "C" fn(*const u16, i32, PCSTR, *mut u16, i32, *mut i32) -> i32;

/// "Asia/Tokyo" for "Tokyo Standard Time". Windows' library for it is loaded
/// only here, for as long as it takes: nearly no start needs it.
fn by_windows_name(key: &[u16]) -> Option<String> {
    let length = key.iter().position(|unit| *unit == 0)?;
    let length = i32::try_from(length).ok().filter(|length| *length > 0)?;
    // `icu.dll` came with Windows 10 1903, `icuin.dll` with 1703.
    [w!("icu.dll"), w!("icuin.dll")]
        .into_iter()
        .find_map(|file| {
            // SAFETY: a constant name, looked for in Windows' own folder only.
            let library =
                unsafe { LoadLibraryExW(file, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
            // SAFETY: a valid module and a NUL-terminated name.
            let found = unsafe { GetProcAddress(library, s!("ucal_getTimeZoneIDForWindowsID")) };
            let name = found.and_then(|found| {
                // SAFETY: the export has this signature in every Windows version
                // that has it (icu.h).
                let ask = unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, ForWindowsId>(found)
                };
                let mut name = [0u16; 128];
                let mut status = 0;
                // SAFETY: both buffers are valid for the lengths passed, no
                // region is the zone's usual one, and the status is a local.
                let written = unsafe {
                    ask(
                        key.as_ptr(),
                        length,
                        PCSTR::null(),
                        name.as_mut_ptr(),
                        128,
                        &raw mut status,
                    )
                };
                // Above zero is a failure, below it a remark.
                let written = usize::try_from(written).ok().filter(|_| status <= 0)?;
                String::from_utf16(name.get(..written)?).ok()
            });
            // SAFETY: loaded above; nothing of it is kept.
            let _ = unsafe { FreeLibrary(library) };
            name.filter(|name| !name.is_empty())
        })
}

/// The pages to give a zone to when `asking` is in another, in order: the
/// dock's, which holds it for all, then the one that asked, which might be in
/// a page process of its own. In the dock's it is given what it has by then.
fn turns(asking: &WebviewWindow) -> Vec<WebviewWindow> {
    let dock = asking
        .get_webview_window(crate::DOCK_LABEL)
        .filter(|dock| dock.label() != asking.label());
    dock.into_iter().chain([asking.clone()]).collect()
}

/// Gives `zone` to each of `windows`, one after the other; one that can't be
/// told, as while its page is made anew, doesn't keep the next from it.
fn put(mut windows: Vec<WebviewWindow>, zone: String) {
    if windows.is_empty() {
        return;
    }
    let window = windows.remove(0);
    let page = window.label().to_owned();
    let (others, theirs) = (windows.clone(), zone.clone());
    let told = window.with_webview(move |webview| {
        let (after, same) = (windows.clone(), zone.clone());
        let asked = HSTRING::from(serde_json::json!({ "timezoneId": zone }).to_string());
        let label = page.clone();
        let done =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
                match result {
                    Ok(()) => info!(page = label, zone, "a page was in another zone: put right"),
                    Err(err) => warn!(%err, page = label, zone, "a page stays in another zone"),
                }
                put(windows, zone);
                Ok(())
            }));
        // SAFETY: a COM call on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let core = unsafe { webview.controller().CoreWebView2() };
        // SAFETY: as above, on the controller's own web view; the strings
        // live until the call returns.
        let set = core.and_then(|core| unsafe {
            core.CallDevToolsProtocolMethod(w!("Emulation.setTimezoneOverride"), &asked, &done)
        });
        if let Err(err) = set {
            warn!(%err, page, "a page in another zone could not be told");
            put(after, same);
        }
    });
    if let Err(err) = told {
        warn!(%err, "a page in another zone could not be told");
        put(others, theirs);
    }
}
