//! Which apps use the camera, the microphone or location right now, from
//! Windows' own record for the signed-in user, and a watch that says when
//! that record changes (`crate::privacy`).
//!
//! Windows keeps, per app and per sensor, when the app last started and
//! stopped using it (the `ConsentStore` under the user's registry hive,
//! the record its own Settings page reads). An app with a start and no
//! stop is using the sensor. Kaleo only reads it. The watch is Windows'
//! own change notice on that key: nothing is polled.

use std::collections::HashMap;
use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET,
    REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_THREAD_AGNOSTIC, RRF_RT_REG_QWORD, RegCloseKey,
    RegEnumKeyExW, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
};
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount64};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::apps::shell::{StartApp, start_apps};
use crate::privacy::{
    Record, Sensor, looks_older, package_label, package_runs, program_label, program_path,
    program_runs,
};

/// Where Windows keeps who used what, under the user's own hive.
const STORE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Windows' names for the three.
const SENSORS: [(Sensor, &str); 3] = [
    (Sensor::Camera, "webcam"),
    (Sensor::Microphone, "microphone"),
    (Sensor::Location, "location"),
];
/// Programs that are not Store apps are kept under this name, by path.
const PROGRAMS: &str = "NonPackaged";

/// An open registry key, closed when dropped. Read access only.
pub(super) struct Key(pub(super) HKEY);

impl Key {
    pub(super) fn open(parent: HKEY, path: &str, notify: bool) -> Option<Self> {
        let mut key = HKEY::default();
        let rights = if notify {
            KEY_READ | KEY_NOTIFY
        } else {
            KEY_READ
        };
        // SAFETY: `key` and the path outlive the call; read access only.
        let opened =
            unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), None, rights, &raw mut key) };
        (opened == ERROR_SUCCESS).then_some(Self(key))
    }

    /// The names of the keys under this one.
    pub(super) fn children(&self) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0.. {
            let mut name = [0u16; 512];
            let mut length = u32::try_from(name.len()).unwrap_or(0);
            // SAFETY: `name` and `length` outlive the call, and `length`
            // is the buffer's size.
            let found = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &raw mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if found != ERROR_SUCCESS {
                break;
            }
            let length = usize::try_from(length).unwrap_or(0).min(name.len());
            names.push(String::from_utf16_lossy(&name[..length]));
        }
        names
    }

    /// A 64-bit value, or 0 where there is none.
    fn qword(&self, name: PCWSTR) -> u64 {
        let mut value = 0u64;
        let mut size = u32::try_from(size_of::<u64>()).unwrap_or(8);
        // SAFETY: `value` is 8 bytes and `size` says so; only a QWORD is
        // accepted.
        let read = unsafe {
            RegGetValueW(
                self.0,
                None,
                name,
                RRF_RT_REG_QWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        if read == ERROR_SUCCESS { value } else { 0 }
    }

    /// Whether Windows has a start for this app and no stop yet.
    fn in_use(&self) -> Option<(u64, u64)> {
        let started = self.qword(w!("LastUsedTimeStart"));
        let stopped = self.qword(w!("LastUsedTimeStop"));
        (started != 0 && stopped == 0).then_some((started, stopped))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `open` and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// The names apps are shown by, kept between reads: finding them asks the
/// shell, which takes a moment.
#[derive(Default)]
pub struct Names {
    known: HashMap<String, String>,
    start: Option<Vec<StartApp>>,
}

impl Names {
    /// A program's own description ("Google Chrome"), else its file's name.
    fn program(&mut self, key: &str) -> String {
        if let Some(name) = self.known.get(key) {
            return name.clone();
        }
        let path = program_path(key);
        let name = super::apps::program_description(Path::new(&path))
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| program_label(&path));
        self.known.insert(key.to_owned(), name.clone());
        name
    }

    /// A Store app's name as the Start menu has it, else its package's.
    /// The Start menu's list is kept; an app not in it (installed since)
    /// has the list read once more before its package's name is used.
    fn package(&mut self, family: &str) -> String {
        if let Some(name) = self.known.get(family) {
            return name.clone();
        }
        let prefix = format!("{family}!");
        let find = |apps: &[StartApp]| {
            apps.iter()
                .find(|app| app.app_id.starts_with(&prefix))
                .map(|app| app.name.clone())
        };
        let name = if let Some(name) = self.start.as_deref().and_then(find) {
            name
        } else {
            let fresh = start_apps();
            let name = find(&fresh).unwrap_or_else(|| package_label(family));
            self.start = Some(fresh);
            name
        };
        self.known.insert(family.to_owned(), name.clone());
        name
    }
}

/// The programs that run now, by path, looked at only when a record
/// needs it and at most once a read.
#[derive(Default)]
struct Running(Option<Vec<String>>);

impl Running {
    fn list(&mut self) -> &[String] {
        self.0.get_or_insert_with(|| {
            super::processes::Programs::default()
                .look(false)
                .into_iter()
                .map(|process| process.exe.to_string_lossy().into_owned())
                .collect()
        })
    }
}

/// Every app that uses a sensor right now. A record that looks older than
/// this run of Windows (`windows_started`, from [`windows_started`] at
/// this read) has its program looked for among those that run; the rest
/// are not asked. Needs COM on the calling thread the first time a Store
/// app is named.
pub fn read(names: &mut Names, windows_started: u64) -> Vec<Record> {
    let mut records = Vec::new();
    let mut running = Running::default();
    for (sensor, name) in SENSORS {
        let Some(sensor_key) = Key::open(HKEY_CURRENT_USER, &format!("{STORE}\\{name}"), false)
        else {
            continue;
        };
        for app in sensor_key.children() {
            if app == PROGRAMS {
                let Some(programs) = Key::open(sensor_key.0, PROGRAMS, false) else {
                    continue;
                };
                for program in programs.children() {
                    let used = Key::open(programs.0, &program, false).and_then(|key| key.in_use());
                    if let Some((started, stopped)) = used {
                        let runs = looks_older(started, windows_started)
                            && program_runs(&program_path(&program), running.list());
                        records.push(Record {
                            sensor,
                            app: names.program(&program),
                            started,
                            stopped,
                            runs,
                        });
                    }
                }
            } else if let Some((started, stopped)) =
                Key::open(sensor_key.0, &app, false).and_then(|key| key.in_use())
            {
                let runs =
                    looks_older(started, windows_started) && package_runs(&app, running.list());
                records.push(Record {
                    sensor,
                    app: names.package(&app),
                    started,
                    stopped,
                    runs,
                });
            }
        }
    }
    records
}

/// When this run of Windows started, in the record's own time stamps
/// (100 ns since 1601), by the clock and the uptime of this moment. Asked
/// at every read, never kept: the clock may be set between two reads.
#[must_use]
pub fn windows_started() -> u64 {
    // SAFETY: no arguments; reads the clock.
    let now = unsafe { GetSystemTimeAsFileTime() };
    let now = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
    // SAFETY: no arguments; reads how long Windows has been up, in ms.
    let up = unsafe { GetTickCount64() };
    crate::privacy::windows_started(now, up)
}

/// A running watch of Windows' record. Dropping it ends its thread.
pub struct Watch {
    /// The event that tells the thread to end, as a number: a handle is
    /// not sent between threads as a pointer.
    stop: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// What the watch calls with each reading, and with when this run of
/// Windows started by the clock of that reading: once at the start and
/// then whenever Windows says the record changed. On the watch's own
/// thread.
pub type Told = Box<dyn Fn(Vec<Record>, u64) + Send>;

impl Watch {
    /// Starts watching. `None` when Windows gives no event or no thread.
    #[must_use]
    pub fn start(told: Told) -> Option<Self> {
        // SAFETY: a new unnamed event, manual reset so it stays set once
        // the watch is told to end; closed when the watch is dropped.
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let stop = stop.0 as isize;
        let thread = std::thread::Builder::new()
            .name("privacy-watch".into())
            .spawn(move || watch(stop, &told))
            .ok();
        if thread.is_none() {
            close(stop);
            return None;
        }
        Some(Self { stop, thread })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: the event is ours and still open.
        let _ = unsafe { SetEvent(handle(self.stop)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        close(self.stop);
    }
}

fn handle(event: isize) -> HANDLE {
    HANDLE(event as _)
}

fn close(event: isize) {
    // SAFETY: an event this module made, closed once.
    let _ = unsafe { CloseHandle(handle(event)) };
}

/// The watch's thread: asks Windows to say when the record changes, reads
/// it, tells, and waits. It waits on Windows' notice and on `stop`, and on
/// nothing else: no timer.
fn watch(stop: isize, told: &Told) {
    // SAFETY: this thread's first COM call (naming a Store app asks the
    // shell); undone below before the thread ends.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    watch_with_com(stop, told);
    if com {
        // SAFETY: matches the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
}

fn watch_with_com(stop: isize, told: &Told) {
    let mut names = Names::default();
    let Some(store) = Key::open(HKEY_CURRENT_USER, STORE, true) else {
        tracing::warn!("privacy: Windows' record of sensors in use can't be opened; no dots");
        return;
    };
    // SAFETY: a new unnamed event, reset by itself each time it is
    // waited on; closed below.
    let Ok(changed) = (unsafe { CreateEventW(None, false, false, None) }) else {
        tracing::warn!("privacy: no event for the watch; no dots");
        return;
    };
    loop {
        // Asked for before the read, so a change during the read is not
        // missed. Windows gives one notice per asking.
        // SAFETY: `store` and `changed` outlive the wait below; the
        // notice is asked for the whole tree, without tying it to this
        // thread's life.
        let asked = unsafe {
            RegNotifyChangeKeyValue(
                store.0,
                true,
                REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_THREAD_AGNOSTIC,
                Some(changed),
                true,
            )
        };
        if asked != ERROR_SUCCESS {
            tracing::warn!(
                code = asked.0,
                "privacy: Windows gave no change notice; the dots stop following"
            );
            break;
        }
        // By the clock of this read, not of an earlier one.
        let since = windows_started();
        told(read(&mut names, since), since);
        // SAFETY: both handles are open events of this module.
        let woke = unsafe { WaitForMultipleObjects(&[changed, handle(stop)], false, INFINITE) };
        if woke != WAIT_OBJECT_0 {
            break;
        }
    }
    // SAFETY: the event made above, closed once.
    let _ = unsafe { CloseHandle(changed) };
}
