//! What Volume and Audio output show beyond the PC's own volume (the tray
//! thread has that): the playback devices plugged in, and each app with a
//! sound session, as Windows' own volume mixer lists them. Read when a
//! widget asks, a few milliseconds each time; nothing is kept but the
//! programs' names and icons.

use kaleo_core::outside;

/// How a playback device is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Bluetooth,
    Usb,
    /// Over a monitor's own cable, HDMI or `DisplayPort`.
    Screen,
    BuiltIn,
    /// Headphones in the PC's socket.
    Socket,
    Digital,
    /// Made by a program.
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Headphones,
    Speakers,
    Screen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Windows' endpoint id, which `set_output` takes.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub by: By,
    /// Sound goes here now.
    pub main: bool,
}

/// One program in the mixer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub id: u32,
    pub name: String,
    pub icon: Option<String>,
    /// 0 to 100 of the PC's volume; 0 when it is muted.
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub outputs: Vec<Output>,
    /// Windows' own sounds are the last one, as [`SYSTEM`].
    pub apps: Vec<App>,
}

/// The id of Windows' own sounds.
pub const SYSTEM: u32 = 0;

/// `EndpointFormFactor`: headphones, a headset, an SPDIF socket, a screen.
const HEADPHONES: u32 = 3;
const HEADSET: u32 = 5;
const SPDIF: u32 = 8;
const SCREEN: u32 = 9;

/// What a device is and how it is connected, from Windows' form factor and
/// the bus its driver sits on ("BTHENUM", "USB", "HDAUDIO").
fn sort(form: u32, bus: &str) -> (Kind, By) {
    let bus = bus.to_ascii_uppercase();
    let headphones = matches!(form, HEADPHONES | HEADSET);
    let kind = match form {
        SCREEN => Kind::Screen,
        _ if headphones => Kind::Headphones,
        _ => Kind::Speakers,
    };
    let by = match form {
        SCREEN => By::Screen,
        SPDIF => By::Digital,
        _ if bus.starts_with("BTH") => By::Bluetooth,
        _ if bus.starts_with("USB") => By::Usb,
        _ if matches!(bus.as_str(), "ROOT" | "SWD") => By::Virtual,
        _ if headphones => By::Socket,
        _ => By::BuiltIn,
    };
    (kind, by)
}

/// The name to show: a product's own where it has one ("Aura Buds Pro"),
/// else Windows' name for the socket ("Speakers"). `own` is the endpoint's
/// name, `product` the adapter's or product's.
fn title(by: By, own: &str, product: &str) -> String {
    let product = product.trim();
    let product = [" Stereo", " Hands-Free AG Audio", " Hands-Free"]
        .iter()
        .find_map(|end| product.strip_suffix(end))
        .unwrap_or(product);
    let (first, second) = match by {
        By::Bluetooth | By::Usb => (product, own.trim()),
        _ => (own.trim(), product),
    };
    outside::words(if first.is_empty() { second } else { first }.to_owned())
}

/// Two devices with one name get the socket's or the adapter's name too.
fn tell_apart(outputs: &mut [(Output, String)]) {
    let names: Vec<String> = outputs.iter().map(|(one, _)| one.name.clone()).collect();
    for (output, more) in outputs {
        let twice = names.iter().filter(|name| **name == output.name).count() > 1;
        if twice && !more.is_empty() && *more != output.name {
            output.name = format!("{}, {more}", output.name);
        }
    }
}

#[cfg(windows)]
pub use win::{read, set};

#[cfg(windows)]
mod win {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};

    use kaleo_core::tray::{volume_percent, volume_scalar};
    use kaleo_core::win::apps::{program_description, shell};
    use tracing::warn;
    use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY, S_OK};
    use windows::Win32::Media::Audio::{
        AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl2,
        IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, eConsole, eRender,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantToStringAlloc, PropVariantToUInt32,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::core::{GUID, Interface, PWSTR, Result};

    use super::{App, Output, Reading, SYSTEM, sort, tell_apart, title};
    use crate::local::com::Com;

    /// A 20 px icon on a 200% screen.
    const ICON_PX: u32 = 40;

    const DEVICE: u128 = 0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0;
    /// `PKEY_Device_DeviceDesc`: the endpoint's own name ("Speakers").
    const OWN_NAME: PROPERTYKEY = key(DEVICE, 2);
    /// `PKEY_Device_EnumeratorName`: the bus ("USB").
    const BUS: PROPERTYKEY = key(DEVICE, 24);
    /// `PKEY_DeviceInterface_FriendlyName`: the adapter's or product's name.
    const PRODUCT: PROPERTYKEY = key(0x026e_516e_b814_414b_83cd_856d_6fef_4822, 2);

    const fn key(set: u128, id: u32) -> PROPERTYKEY {
        PROPERTYKEY {
            fmtid: GUID::from_u128(set),
            pid: id,
        }
    }

    struct Program {
        path: String,
        name: String,
        icon: Option<String>,
    }

    /// Every program seen in the mixer; its id is its place here, from 1 on.
    static PROGRAMS: Mutex<Vec<Program>> = Mutex::new(Vec::new());

    /// The playback devices and, when asked, the apps in the mixer. None
    /// when Windows' sound service doesn't answer.
    pub fn read(apps: bool) -> Option<Reading> {
        let _com = Com::enter();
        let enumerator = devices()
            .inspect_err(|err| warn!(%err, "sound: no device list"))
            .ok()?;
        let main = main_device(&enumerator);
        Some(Reading {
            outputs: outputs(&enumerator, main.as_ref()).unwrap_or_default(),
            apps: main
                .filter(|_| apps)
                .and_then(|device| mixer(&device).ok())
                .unwrap_or_default(),
        })
    }

    /// What is still to be set, while one thread sets it.
    static WANTED: Mutex<Option<BTreeMap<u32, u8>>> = Mutex::new(None);

    /// Sets an app's part of the volume, 0 to 100. A slider asks many times
    /// a second: only the last one counts, and they keep their order.
    pub fn set(app: u32, percent: u8) {
        let wanted = || WANTED.lock().unwrap_or_else(PoisonError::into_inner);
        {
            let mut wanted = wanted();
            let busy = wanted.is_some();
            wanted.get_or_insert_default().insert(app, percent.min(100));
            if busy {
                return;
            }
        }
        let _com = Com::enter();
        loop {
            let next = {
                let mut wanted = wanted();
                let next = wanted.as_mut().and_then(BTreeMap::pop_first);
                if next.is_none() {
                    *wanted = None;
                }
                next
            };
            let Some((app, percent)) = next else {
                return;
            };
            set_now(app, percent);
        }
    }

    /// In every session the app has.
    fn set_now(app: u32, percent: u8) {
        let done = devices().and_then(|enumerator| {
            let Some(device) = main_device(&enumerator) else {
                return Ok(());
            };
            for session in sessions(&device)? {
                if session.app != app {
                    continue;
                }
                // SAFETY: plain setters on a live session; no context.
                unsafe {
                    session
                        .volume
                        .SetMasterVolume(volume_scalar(percent), std::ptr::null())
                }?;
                if percent > 0 {
                    // SAFETY: as above.
                    unsafe { session.volume.SetMute(false, std::ptr::null()) }?;
                }
            }
            Ok(())
        });
        if let Err(err) = done {
            warn!(%err, "sound: an app's volume was not set");
        }
    }

    fn devices() -> Result<IMMDeviceEnumerator> {
        // SAFETY: plain creation on a thread with COM.
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    /// None on a PC without any playback device.
    fn main_device(enumerator: &IMMDeviceEnumerator) -> Option<IMMDevice> {
        // SAFETY: a plain call.
        unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()
    }

    fn outputs(enumerator: &IMMDeviceEnumerator, main: Option<&IMMDevice>) -> Result<Vec<Output>> {
        let main = main.and_then(id);
        // SAFETY: a plain call.
        let list = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }?;
        // SAFETY: a plain getter on a live list.
        let count = unsafe { list.GetCount() }?;
        let mut found: Vec<(Output, String)> = (0..count)
            .filter_map(|at| {
                // SAFETY: below the count just read.
                let device = unsafe { list.Item(at) }.ok()?;
                let id = id(&device)?;
                // SAFETY: a plain call on a live device.
                let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
                let own = text(&store, &OWN_NAME);
                let product = text(&store, &PRODUCT);
                let (kind, by) = sort(form(&store), &text(&store, &BUS));
                let name = title(by, &own, &product);
                let more = if name == own { product } else { own };
                Some((
                    Output {
                        main: main.as_deref() == Some(id.as_str()),
                        id,
                        name,
                        kind,
                        by,
                    },
                    more,
                ))
            })
            .collect();
        tell_apart(&mut found);
        Ok(found.into_iter().map(|(output, _)| output).collect())
    }

    /// The apps with a session on `device`, each once, in the order they
    /// were first seen; Windows' own sounds last.
    fn mixer(device: &IMMDevice) -> Result<Vec<App>> {
        let mut levels: Vec<(u32, u8)> = Vec::new();
        for session in sessions(device)? {
            // SAFETY: plain getters on a live session.
            let muted = unsafe { session.volume.GetMute() }?.as_bool();
            // SAFETY: as above.
            let level = unsafe { session.volume.GetMasterVolume() }?;
            let percent = if muted { 0 } else { volume_percent(level) };
            match levels.iter_mut().find(|(app, _)| *app == session.app) {
                Some((_, most)) => *most = percent.max(*most),
                None => levels.push((session.app, percent)),
            }
        }
        levels.sort_by_key(|(app, _)| (*app == SYSTEM, *app));
        let programs = PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(levels
            .into_iter()
            .filter_map(|(id, percent)| {
                if id == SYSTEM {
                    return Some(App {
                        id,
                        name: "System sounds".into(),
                        icon: None,
                        percent,
                    });
                }
                let program = programs.get(usize::try_from(id).ok()?.checked_sub(1)?)?;
                Some(App {
                    id,
                    name: program.name.clone(),
                    icon: program.icon.clone(),
                    percent,
                })
            })
            .collect())
    }

    struct Session {
        app: u32,
        volume: ISimpleAudioVolume,
    }

    fn sessions(device: &IMMDevice) -> Result<Vec<Session>> {
        // SAFETY: plain activation of a documented interface.
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }?;
        // SAFETY: a plain call.
        let list = unsafe { manager.GetSessionEnumerator() }?;
        // SAFETY: a plain getter on a live list.
        let count = unsafe { list.GetCount() }?;
        Ok((0..count)
            .filter_map(|at| {
                // SAFETY: below the count just read.
                let control = unsafe { list.GetSession(at) }.ok()?;
                // SAFETY: a plain getter on a live session.
                if unsafe { control.GetState() }.ok()? == AudioSessionStateExpired {
                    return None;
                }
                let more: IAudioSessionControl2 = control.cast().ok()?;
                // SAFETY: as above.
                let app = if unsafe { more.IsSystemSoundsSession() } == S_OK {
                    SYSTEM
                } else {
                    // SAFETY: as above.
                    program(unsafe { more.GetProcessId() }.ok()?)?
                };
                Some(Session {
                    app,
                    volume: control.cast().ok()?,
                })
            })
            .collect())
    }

    /// The id of the program process `pid` runs.
    fn program(pid: u32) -> Option<u32> {
        let path = path(pid)?;
        let mut programs = PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner);
        let at = programs
            .iter()
            .position(|known| known.path == path)
            .unwrap_or_else(|| {
                let file = Path::new(&path);
                let name = program_description(file).unwrap_or_else(|| {
                    file.file_stem()
                        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
                });
                let icon = shell::icon_png(std::slice::from_ref(&path), ICON_PX)
                    .map(|png| format!("data:image/png;base64,{}", crate::apps::base64(&png)));
                programs.push(Program { path, name, icon });
                programs.len() - 1
            });
        u32::try_from(at + 1).ok()
    }

    fn path(pid: u32) -> Option<String> {
        // SAFETY: a plain call; closed below.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut path = [0_u16; 1024];
        let mut length = 1024;
        // SAFETY: an open process, and room of the length it is given.
        let named = unsafe {
            QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &raw mut length,
            )
        };
        // SAFETY: opened above, closed once.
        let _ = unsafe { CloseHandle(process) };
        named.ok()?;
        Some(String::from_utf16_lossy(
            path.get(..usize::try_from(length).ok()?)?,
        ))
    }

    fn form(store: &IPropertyStore) -> u32 {
        // SAFETY: a valid key; the value is ours and cleared on drop.
        let Ok(value) = (unsafe { store.GetValue(&PKEY_AudioEndpoint_FormFactor) }) else {
            return 0;
        };
        // SAFETY: a valid value.
        unsafe { PropVariantToUInt32(&raw const value) }.unwrap_or(0)
    }

    /// One of a device's names, or empty.
    fn text(store: &IPropertyStore, key: &PROPERTYKEY) -> String {
        // SAFETY: a valid key; the value is ours and cleared on drop.
        let Ok(value) = (unsafe { store.GetValue(key) }) else {
            return String::new();
        };
        // SAFETY: a valid value; the string is ours to free.
        unsafe { PropVariantToStringAlloc(&raw const value) }
            .ok()
            .and_then(owned)
            .unwrap_or_default()
    }

    /// Windows' id for a device.
    pub(in crate::local) fn id(device: &IMMDevice) -> Option<String> {
        // SAFETY: a plain call; the string is ours to free.
        owned(unsafe { device.GetId() }.ok()?)
    }

    /// Takes over a string COM made for us.
    fn owned(raw: PWSTR) -> Option<String> {
        // SAFETY: a string from Windows, which ends with a zero.
        let text = unsafe { raw.to_string() }.ok();
        // SAFETY: made by COM for us, freed once.
        unsafe { CoTaskMemFree(Some(raw.0.cast_const().cast())) };
        text
    }
}

#[cfg(windows)]
pub(super) use win::id;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_known_by_its_form_and_its_bus() {
        assert_eq!(sort(3, "BTHENUM"), (Kind::Headphones, By::Bluetooth));
        assert_eq!(sort(5, "USB"), (Kind::Headphones, By::Usb));
        assert_eq!(sort(3, "HDAUDIO"), (Kind::Headphones, By::Socket));
        assert_eq!(sort(1, "HDAUDIO"), (Kind::Speakers, By::BuiltIn));
        assert_eq!(sort(1, "INTELAUDIO"), (Kind::Speakers, By::BuiltIn));
        assert_eq!(sort(9, "HDAUDIO"), (Kind::Screen, By::Screen));
        assert_eq!(sort(8, "USB"), (Kind::Speakers, By::Digital));
        assert_eq!(sort(1, "ROOT"), (Kind::Speakers, By::Virtual));
        // A form Windows doesn't know.
        assert_eq!(sort(10, ""), (Kind::Speakers, By::BuiltIn));
    }

    #[test]
    fn a_products_own_name_comes_first() {
        assert_eq!(
            title(By::Bluetooth, "Headphones", "Aura Buds Pro Stereo"),
            "Aura Buds Pro"
        );
        assert_eq!(title(By::Usb, "Speakers", "Studio USB"), "Studio USB");
        assert_eq!(title(By::Usb, "Speakers", ""), "Speakers");
        assert_eq!(
            title(By::BuiltIn, "Speakers", "Realtek(R) Audio"),
            "Speakers"
        );
        assert_eq!(
            title(By::Screen, "LG ULTRAGEAR", "High Definition Audio"),
            "LG ULTRAGEAR"
        );
    }

    #[test]
    fn two_with_one_name_are_told_apart() {
        let one = |name: &str| Output {
            id: String::new(),
            name: name.into(),
            kind: Kind::Speakers,
            by: By::BuiltIn,
            main: false,
        };
        let mut outputs = [
            (one("Speakers"), "Realtek(R) Audio".to_owned()),
            (one("Speakers"), "Dock Audio".to_owned()),
            (one("Monitor"), "HD Audio".to_owned()),
        ];
        tell_apart(&mut outputs);
        let names: Vec<&str> = outputs.iter().map(|(one, _)| one.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Speakers, Realtek(R) Audio",
                "Speakers, Dock Audio",
                "Monitor"
            ]
        );
    }
}
