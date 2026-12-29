//! The Bluetooth devices paired with this PC, for the Bluetooth, Headphone
//! battery and Controller battery widgets: which are connected, and the
//! battery each reports to Windows. Read from Windows' device list, as its
//! own Settings page does: no scan, no talking to the devices. Also Xbox
//! controllers on their own wireless adapter.
//!
//! Addresses stay in here. Names and addresses are never logged.

/// A paired device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Its number while Kaleo Dock runs.
    pub id: u32,
    pub name: String,
    pub kind: Kind,
    pub connected: bool,
    /// 0 to 100, as it last told Windows; most devices do so in steps.
    pub battery: Option<u8>,
    /// Minutes left at the rate it has gone down since it connected.
    pub minutes: Option<u32>,
    /// When it last connected, in milliseconds since 1970.
    pub last: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Headphones,
    Speaker,
    Keyboard,
    Mouse,
    Controller,
    Phone,
    Computer,
    Other,
}

impl Kind {
    /// From the class of device, which classic Bluetooth devices announce:
    /// bits 8 to 12 are the major class, 2 to 7 the minor one.
    fn of_class(class: u32) -> Self {
        let minor = (class >> 2) & 0x3F;
        match (class >> 8) & 0x1F {
            1 => Self::Computer,
            2 => Self::Phone,
            4 => match minor {
                1 | 2 | 6 => Self::Headphones,
                5 | 7 | 8 | 10 => Self::Speaker,
                _ => Self::Other,
            },
            5 => match (minor >> 4, minor & 0xF) {
                (_, 1 | 2) => Self::Controller,
                (1 | 3, _) => Self::Keyboard,
                (2, _) => Self::Mouse,
                _ => Self::Other,
            },
            _ => Self::Other,
        }
    }

    /// From what Windows calls the input devices behind it.
    fn of_input(ids: &str) -> Option<Self> {
        let ids = ids.to_ascii_uppercase();
        if ids.contains("HID_DEVICE_SYSTEM_GAME") || ids.contains("&IG_") {
            Some(Self::Controller)
        } else if ids.contains("HID_DEVICE_SYSTEM_KEYBOARD") {
            Some(Self::Keyboard)
        } else if ids.contains("HID_DEVICE_SYSTEM_MOUSE") {
            Some(Self::Mouse)
        } else {
            None
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn plays_sound(self) -> bool {
        matches!(self, Self::Headphones | Self::Speaker)
    }
}

/// The address in a device's id: `BTHENUM\DEV_001122334455\...`,
/// `BTHENUM\{...}\7&1&0&001122334455_C00000000`.
fn address(id: &str) -> Option<u64> {
    id.split(['\\', '_', '&', '#'])
        .filter(|part| part.len() == 12 && part.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .find_map(|part| u64::from_str_radix(part, 16).ok())
        .filter(|address| *address != 0)
}

/// How a battery has gone down, to say how long is left. Devices tell in
/// steps of 5 or 10, so the time counts from the first step seen to the
/// last: the part before the first step isn't known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drain {
    level: u8,
    seen: i64,
    /// The first step down: when, and to what.
    first: Option<(i64, u8)>,
    /// The last one.
    latest: Option<(i64, u8)>,
}

impl Drain {
    /// Out of sight for this long, it may have been off for a while.
    const LOST: i64 = 3_600_000;

    fn new(level: u8, at: i64) -> Self {
        Self {
            level,
            seen: at,
            first: None,
            latest: None,
        }
    }

    fn add(&mut self, level: u8, at: i64) {
        if level > self.level || at - self.seen > Self::LOST || at < self.seen {
            *self = Self::new(level, at);
            return;
        }
        self.seen = at;
        if level < self.level {
            self.level = level;
            if self.first.is_none() {
                self.first = Some((at, level));
            } else {
                self.latest = Some((at, level));
            }
        }
    }

    fn minutes(&self, now: i64) -> Option<u32> {
        let (from, high) = self.first?;
        let (to, low) = self.latest?;
        let gone = i64::from(high - low);
        let time = to - from;
        // A few minutes say too little.
        if gone == 0 || time < 10 * 60_000 {
            return None;
        }
        let left = time * i64::from(low) / gone - (now - to);
        u32::try_from(left / 60_000).ok()
    }
}

#[cfg(windows)]
pub use system::{link, pads, radio, read};

#[cfg(windows)]
mod system {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex, PoisonError};

    use kaleo_core::control::{RadioKind, RadioState};
    use kaleo_core::outside;
    use kaleo_core::win::radios::Radios;
    use tracing::{debug, info, warn};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_GETIDLIST_FILTER_ENUMERATOR, CM_Get_Child, CM_Get_Device_ID_List_SizeW,
        CM_Get_Device_ID_ListW, CM_Get_Sibling, CM_LOCATE_DEVNODE_PHANTOM, CM_Locate_DevNodeW,
        CR_SUCCESS,
    };
    use windows::Win32::Foundation::DEVPROPKEY;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, DEVICE_STATE_UNPLUGGED, IDeviceTopology, IMMDevice,
        IMMDeviceEnumerator, MMDeviceEnumerator, eAll,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize,
    };
    use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result};

    use super::{Device, Drain, Kind, address};
    use crate::local::ring::now;

    /// A connection shows within this.
    const FRESH: i64 = 3500;
    /// An adapter that was plugged in shows within this.
    const RADIOS_FRESH: i64 = 60_000;
    /// 1601 to 1970, in Windows' ticks of 100 nanoseconds.
    const EPOCH: i64 = 116_444_736_000_000_000;

    /// `System.Devices` connected, as Windows' own list uses for Bluetooth.
    const CONNECTED: DEVPROPKEY = key(0x83da_6326_97a6_4088_9453_a192_3f57_3b29, 15);
    const BATTERY: DEVPROPKEY = key(0x104e_a319_6ee2_4701_bd47_8ddb_f425_bbe5, 2);
    /// `DEVPKEY_Device_FriendlyName`, `DEVPKEY_NAME`, `DEVPKEY_Device_HardwareIds`.
    const FRIENDLY: DEVPROPKEY = key(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0, 14);
    const NAME: DEVPROPKEY = key(0xb725_f130_47ef_101a_a5f1_0260_8c9e_ebac, 10);
    const HARDWARE: DEVPROPKEY = key(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0, 3);
    /// `DEVPKEY_Bluetooth_ClassOfDevice`, `DEVPKEY_Bluetooth_LastConnectedTime`.
    const CLASS: DEVPROPKEY = key(0x2bd6_7d8b_8beb_48d5_87e0_6cda_3428_040a, 10);
    const LAST: DEVPROPKEY = key(0x2bd6_7d8b_8beb_48d5_87e0_6cda_3428_040a, 11);

    const fn key(set: u128, id: u32) -> DEVPROPKEY {
        DEVPROPKEY {
            fmtid: GUID::from_u128(set),
            pid: id,
        }
    }

    /// What is remembered while Kaleo Dock runs.
    #[derive(Default)]
    struct Known {
        /// A device's id is its place here.
        addresses: Vec<u64>,
        /// What a device was while it was connected: a low energy one says
        /// so only then.
        kinds: HashMap<u64, Kind>,
        drains: HashMap<u64, Drain>,
        read: i64,
        devices: Vec<Device>,
    }

    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

    /// The paired devices, the connected ones first. A few milliseconds of
    /// Windows' device list: not for the main thread.
    pub fn read() -> Vec<Device> {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let known = known.get_or_insert_default();
        let at = now();
        if !(0..FRESH).contains(&(at - known.read)) {
            known.devices = known.list(at);
            known.read = at;
        }
        known.devices.clone()
    }

    /// What the device list says of one address, put together from all of
    /// its entries.
    #[derive(Default)]
    struct Found {
        name: String,
        class: Option<Kind>,
        input: Option<Kind>,
        connected: bool,
        battery: Option<u8>,
        last: Option<i64>,
    }

    impl Known {
        fn list(&mut self, at: i64) -> Vec<Device> {
            let mut order: Vec<u64> = Vec::new();
            let mut found: HashMap<u64, Found> = HashMap::new();
            let ids: Vec<String> = [windows::core::w!("BTHENUM"), windows::core::w!("BTHLE")]
                .into_iter()
                .flat_map(ids)
                .collect();
            // The devices themselves, then the services they offer: a
            // headset's battery is with its hands-free service.
            let (devices, services): (Vec<&String>, Vec<&String>) = ids
                .iter()
                .partition(|id| id.contains("\\DEV_") || id.contains("\\Dev_"));
            for id in devices {
                let (Some(address), Some(node)) = (address(id), node(id)) else {
                    continue;
                };
                let one = found.entry(address).or_insert_with(|| {
                    order.push(address);
                    Found::default()
                });
                if one.name.is_empty() {
                    one.name = text(node, &FRIENDLY)
                        .or_else(|| text(node, &NAME))
                        .map(outside::words)
                        .unwrap_or_default();
                }
                one.connected |= number(node, &CONNECTED).is_some_and(|value| value != 0);
                one.battery = one.battery.or_else(|| percent(node));
                one.class = one
                    .class
                    .or_else(|| number(node, &CLASS).map(Kind::of_class));
                one.last = one.last.max(time(node, &LAST));
                one.input = one.input.or_else(|| input(node, 0));
            }
            for id in services {
                if let Some(one) = address(id).and_then(|address| found.get_mut(&address))
                    && one.battery.is_none()
                {
                    one.battery = node(id).and_then(percent);
                }
            }
            let mut devices: Vec<Device> = order
                .into_iter()
                .filter_map(|address| Some(self.device(address, found.remove(&address)?, at)))
                .filter(|device| !device.name.is_empty())
                .collect();
            devices.sort_by_key(|device| (!device.connected, std::cmp::Reverse(device.last)));
            devices
        }

        fn device(&mut self, address: u64, found: Found, at: i64) -> Device {
            let id = self
                .addresses
                .iter()
                .position(|known| *known == address)
                .unwrap_or_else(|| {
                    self.addresses.push(address);
                    self.addresses.len() - 1
                });
            let said = found
                .class
                .filter(|kind| *kind != Kind::Other)
                .or(found.input);
            if let Some(kind) = said {
                self.kinds.insert(address, kind);
            }
            let minutes = if let Some(level) = found.battery.filter(|_| found.connected) {
                let drain = self
                    .drains
                    .entry(address)
                    .or_insert_with(|| Drain::new(level, at));
                drain.add(level, at);
                drain.minutes(at)
            } else {
                self.drains.remove(&address);
                None
            };
            Device {
                id: u32::try_from(id).unwrap_or(u32::MAX),
                name: found.name,
                kind: self.kinds.get(&address).copied().unwrap_or(Kind::Other),
                connected: found.connected,
                battery: found.battery,
                minutes,
                last: found.last,
            }
        }
    }

    /// Every device id Windows has from an enumerator, connected or not.
    fn ids(from: PCWSTR) -> Vec<String> {
        let mut size = 0;
        // SAFETY: a local to fill and a constant name.
        let sized = unsafe {
            CM_Get_Device_ID_List_SizeW(&raw mut size, from, CM_GETIDLIST_FILTER_ENUMERATOR)
        };
        if sized != CR_SUCCESS || size == 0 {
            return Vec::new();
        }
        let mut list = vec![0_u16; usize::try_from(size).unwrap_or(0)];
        // SAFETY: room for as much as Windows asked for.
        let listed =
            unsafe { CM_Get_Device_ID_ListW(from, &mut list, CM_GETIDLIST_FILTER_ENUMERATOR) };
        if listed != CR_SUCCESS {
            return Vec::new();
        }
        list.split(|unit| *unit == 0)
            .filter(|id| !id.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }

    fn node(id: &str) -> Option<u32> {
        let mut node = 0;
        // SAFETY: a local to fill and a string that outlives the call.
        let found = unsafe {
            CM_Locate_DevNodeW(&raw mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_PHANTOM)
        };
        (found == CR_SUCCESS).then_some(node)
    }

    windows::core::link!("cfgmgr32.dll" "system" fn CM_Get_DevNode_PropertyW(node: u32, key: *const DEVPROPKEY, kind: *mut u32, data: *mut u8, size: *mut u32, flags: u32) -> u32);

    fn property(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        let (mut kind, mut size) = (0, 1024);
        let mut data = vec![0_u8; 1024];
        // SAFETY: a key, two locals and a buffer with its size.
        let read = unsafe {
            CM_Get_DevNode_PropertyW(
                node,
                key,
                &raw mut kind,
                data.as_mut_ptr(),
                &raw mut size,
                0,
            )
        };
        if read != 0 || size == 0 {
            return None;
        }
        data.truncate(usize::try_from(size).unwrap_or(0));
        Some(data)
    }

    /// A byte, a yes or no, or a number of four bytes.
    fn number(node: u32, key: &DEVPROPKEY) -> Option<u32> {
        let data = property(node, key)?;
        match data[..] {
            [one] => Some(u32::from(one)),
            [a, b, c, d] => Some(u32::from_le_bytes([a, b, c, d])),
            _ => None,
        }
    }

    fn percent(node: u32) -> Option<u8> {
        number(node, &BATTERY)
            .and_then(|level| u8::try_from(level).ok())
            .filter(|level| *level <= 100)
    }

    fn time(node: u32, key: &DEVPROPKEY) -> Option<i64> {
        let ticks = i64::from_le_bytes(property(node, key)?.try_into().ok()?);
        (ticks > EPOCH).then(|| (ticks - EPOCH) / 10_000)
    }

    fn text(node: u32, key: &DEVPROPKEY) -> Option<String> {
        let units: Vec<u16> = property(node, key)?
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let end = units.iter().position(|unit| *unit == 0);
        let text = String::from_utf16_lossy(&units[..end.unwrap_or(units.len())]);
        (!text.trim().is_empty()).then(|| text.trim().to_owned())
    }

    /// What input devices are behind it: a game controller before the
    /// keyboard some of them also claim to be.
    fn input(node: u32, depth: u8) -> Option<Kind> {
        if depth > 3 {
            return None;
        }
        let mut best = None;
        let mut child = 0;
        // SAFETY: a local to fill.
        let mut more = unsafe { CM_Get_Child(&raw mut child, node, 0) } == CR_SUCCESS;
        while more {
            let ids = property(child, &HARDWARE).map(|data| {
                let units: Vec<u16> = data
                    .chunks_exact(2)
                    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                    .collect();
                String::from_utf16_lossy(&units)
            });
            let kind = ids
                .as_deref()
                .and_then(Kind::of_input)
                .or_else(|| input(child, depth + 1));
            match kind {
                Some(Kind::Controller) => return kind,
                Some(_) => best = best.or(kind),
                None => {}
            }
            let last = child;
            // SAFETY: a local to fill.
            more = unsafe { CM_Get_Sibling(&raw mut child, last, 0) } == CR_SUCCESS;
        }
        best
    }

    static RADIOS: Mutex<Option<(i64, Option<Radios>)>> = Mutex::new(None);

    /// Whether Windows' Wi-Fi or Bluetooth is on; none on a PC without it.
    /// Only read: `set_radio` switches it.
    pub fn radio(kind: RadioKind) -> Option<RadioState> {
        let mut radios = RADIOS.lock().unwrap_or_else(PoisonError::into_inner);
        let at = now();
        if !radios
            .as_ref()
            .is_some_and(|(read, _)| (0..RADIOS_FRESH).contains(&(at - read)))
        {
            // The radios say their state when asked; nothing waits for it.
            let opened = Radios::new(&(Arc::new(|| {}) as _))
                .inspect_err(|err| debug!(%err, "bluetooth: no radios service"))
                .ok();
            *radios = Some((at, opened));
        }
        radios.as_ref()?.1.as_ref()?.state(kind)
    }

    /// Windows' own request to a Bluetooth audio device, which its sound
    /// settings use: `KSPROPSETID_BtAudio`.
    #[repr(C)]
    struct Request {
        set: GUID,
        /// 0 connects, 1 disconnects.
        id: u32,
        /// `KSPROPERTY_TYPE_GET`.
        flags: u32,
    }

    const BLUETOOTH_AUDIO: GUID = GUID::from_u128(0x7fa0_6c40_b8f6_4c7e_8556_e8c3_3a12_e54d);

    /// `IKsControl`, Windows' interface to a device's own controls. Declared
    /// by hand: this crate has neither the feature for it nor the macro's
    /// crate.
    struct Control(IUnknown);

    #[repr(C)]
    struct ControlTable {
        unknown: [*const c_void; 3],
        property: unsafe extern "system" fn(
            *mut c_void,
            *const Request,
            u32,
            *mut c_void,
            u32,
            *mut u32,
        ) -> HRESULT,
    }

    impl Control {
        const ID: GUID = GUID::from_u128(0x28f5_4685_06fd_11d2_b27a_00a0_c922_3196);

        fn of(device: &IMMDevice) -> Result<Self> {
            let mut control: *mut c_void = std::ptr::null_mut();
            // SAFETY: the device's own method, with the id of the interface
            // and a local to fill.
            unsafe {
                (device.vtable().Activate)(
                    device.as_raw(),
                    &Self::ID,
                    CLSCTX_ALL,
                    std::ptr::null(),
                    &raw mut control,
                )
            }
            .ok()?;
            // SAFETY: the interface asked for, held once, from here on by
            // this.
            Ok(Self(unsafe { IUnknown::from_raw(control) }))
        }

        fn ask(&self, request: &Request) -> HRESULT {
            let this = self.0.as_raw();
            // SAFETY: an interface starts with the address of its table.
            let table = unsafe { *this.cast::<*const ControlTable>() };
            // SAFETY: the table of this interface is as above, and stays.
            let table = unsafe { &*table };
            let mut returned = 0;
            // SAFETY: a request with its size, no data, and a local to fill.
            unsafe {
                (table.property)(
                    this,
                    request,
                    u32::try_from(size_of::<Request>()).unwrap_or(0),
                    std::ptr::null_mut(),
                    0,
                    &raw mut returned,
                )
            }
        }
    }

    /// Connects or disconnects headphones or a speaker. Windows has no such
    /// request for other devices: they connect by themselves. False when it
    /// can't be done.
    pub fn link(id: u32, on: bool) -> bool {
        let address = {
            let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
            let known = known.get_or_insert_default();
            // What comes of it shows with the next reading.
            known.read = 0;
            let sound = known
                .devices
                .iter()
                .any(|device| device.id == id && device.kind.plays_sound());
            usize::try_from(id)
                .ok()
                .and_then(|at| known.addresses.get(at).copied())
                .filter(|_| sound)
        };
        let Some(address) = address else {
            return false;
        };
        // SAFETY: balanced below when it succeeded.
        let entered = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let done = ask(address, on);
        if entered {
            // SAFETY: pairs with the call above; `ask` kept nothing.
            unsafe { CoUninitialize() };
        }
        match done {
            Ok(asked) => {
                info!(on, asked, "bluetooth: asked an audio device");
                asked > 0
            }
            Err(err) => {
                warn!(%err, on, "bluetooth: no audio devices from Windows");
                false
            }
        }
    }

    /// Asks each of the device's sound outputs and inputs; how many took it.
    fn ask(wanted: u64, on: bool) -> Result<u32> {
        // SAFETY: COM is ready on this thread; so for the calls below, whose
        // objects end with this function.
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        let states = windows::Win32::Media::Audio::DEVICE_STATE(
            DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0,
        );
        // SAFETY: see above.
        let ends = unsafe { devices.EnumAudioEndpoints(eAll, states) }?;
        // SAFETY: see above.
        let count = unsafe { ends.GetCount() }?;
        let mut asked = 0;
        for at in 0..count {
            // SAFETY: an index below the count.
            let Ok(end) = (unsafe { ends.Item(at) }) else {
                continue;
            };
            if behind(&devices, &end)
                .filter(|(id, _)| address(id) == Some(wanted))
                .is_some_and(|(_, control)| request(&control, on))
            {
                asked += 1;
            }
        }
        Ok(asked)
    }

    /// The device a sound output is wired to, and its controls.
    fn behind(devices: &IMMDeviceEnumerator, end: &IMMDevice) -> Option<(String, Control)> {
        // SAFETY: COM objects of this thread; so for the three below.
        let topology: IDeviceTopology = unsafe { end.Activate(CLSCTX_ALL, None) }.ok()?;
        // SAFETY: see above.
        let connector = unsafe { topology.GetConnector(0) }.ok()?;
        // SAFETY: see above; the string is freed below.
        let id = unsafe { connector.GetDeviceIdConnectedTo() }.ok()?;
        // SAFETY: Windows made the string, ended by a zero.
        let name = unsafe { id.to_string() };
        // SAFETY: a string that is still there.
        let device = unsafe { devices.GetDevice(PCWSTR(id.0)) };
        // SAFETY: Windows made it for us; freed once, not used again.
        unsafe { CoTaskMemFree(Some(id.0.cast::<c_void>())) };
        Some((name.ok()?, Control::of(&device.ok()?).ok()?))
    }

    fn request(control: &Control, on: bool) -> bool {
        control
            .ask(&Request {
                set: BLUETOOTH_AUDIO,
                id: u32::from(!on),
                flags: 1,
            })
            .is_ok()
    }

    /// `XINPUT_BATTERY_INFORMATION`: what it runs on and how full it is.
    #[repr(C)]
    #[derive(Default)]
    struct Pad {
        kind: u8,
        level: u8,
    }

    windows::core::link!("xinput1_4.dll" "system" fn XInputGetBatteryInformation(user: u32, part: u8, battery: *mut Pad) -> u32);

    /// The Xbox controllers in use, with their battery from 0 (empty) to 3
    /// (full), or none for one on a cable. Windows knows no more of them.
    pub fn pads() -> Vec<Option<u8>> {
        /// `BATTERY_TYPE_WIRED`, `_ALKALINE` and `_NIMH`.
        const WIRED: u8 = 1;
        const CELLS: [u8; 2] = [2, 3];
        (0..4)
            .filter_map(|user| {
                let mut pad = Pad::default();
                // SAFETY: a user from 0 to 3, the controller itself and a
                // local to fill.
                let read = unsafe { XInputGetBatteryInformation(user, 0, &raw mut pad) };
                match pad.kind {
                    _ if read != 0 => None,
                    WIRED => Some(None),
                    kind if CELLS.contains(&kind) => Some(Some(pad.level.min(3))),
                    _ => None,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_from_the_class_of_device() {
        assert_eq!(Kind::of_class(0x24_0404), Kind::Headphones);
        assert_eq!(Kind::of_class(0x24_0418), Kind::Headphones);
        assert_eq!(Kind::of_class(0x24_0414), Kind::Speaker);
        assert_eq!(Kind::of_class(0x00_2540), Kind::Keyboard);
        assert_eq!(Kind::of_class(0x00_2580), Kind::Mouse);
        assert_eq!(Kind::of_class(0x00_2508), Kind::Controller);
        assert_eq!(Kind::of_class(0x5A_020C), Kind::Phone);
        assert_eq!(Kind::of_class(0x00_010C), Kind::Computer);
        assert_eq!(Kind::of_class(0), Kind::Other);
    }

    #[test]
    fn kinds_from_the_input_devices() {
        assert_eq!(
            Kind::of_input("HID\\{00001812}&Col01\0HID_DEVICE_SYSTEM_KEYBOARD\0"),
            Some(Kind::Keyboard)
        );
        assert_eq!(
            Kind::of_input("HID\\VID_045E&PID_0B13&IG_00"),
            Some(Kind::Controller)
        );
        assert_eq!(Kind::of_input("HID_DEVICE_UP:000C_U:0001"), None);
        assert!(Kind::Speaker.plays_sound() && !Kind::Mouse.plays_sound());
    }

    #[test]
    fn addresses_from_ids() {
        assert_eq!(
            address("BTHENUM\\DEV_0011223344AA\\7&2B4C&0&BLUETOOTHDEVICE_0011223344AA"),
            Some(0x0011_2233_44AA)
        );
        assert_eq!(
            address(
                "BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&0001009E_PID&4024\\7&1D8A&0&0011223344AA_C00000000"
            ),
            Some(0x0011_2233_44AA)
        );
        assert_eq!(address("BTHENUM\\{0000}\\7&1&0&000000000000_0"), None);
        assert_eq!(address("HDAUDIO\\FUNC_01"), None);
    }

    const MINUTE: i64 = 60_000;

    #[test]
    fn time_left_from_the_steps_it_went_down() {
        let mut drain = Drain::new(80, 0);
        // The first step comes early: how long it stood at 80 isn't known.
        drain.add(70, 5 * MINUTE);
        assert_eq!(drain.minutes(5 * MINUTE), None);
        drain.add(60, 45 * MINUTE);
        // Forty minutes for ten: 240 for the sixty left.
        assert_eq!(drain.minutes(45 * MINUTE), Some(240));
        assert_eq!(drain.minutes(55 * MINUTE), Some(230));
    }

    #[test]
    fn a_charge_or_a_long_pause_starts_over() {
        let mut drain = Drain::new(80, 0);
        drain.add(70, 10 * MINUTE);
        drain.add(60, 50 * MINUTE);
        let mut charged = drain;
        charged.add(65, 51 * MINUTE);
        assert_eq!(charged.minutes(51 * MINUTE), None);
        drain.add(60, 200 * MINUTE);
        assert_eq!(drain.minutes(200 * MINUTE), None);
    }

    #[test]
    fn it_never_says_less_than_nothing() {
        let mut drain = Drain::new(20, 0);
        drain.add(10, MINUTE);
        drain.add(1, 41 * MINUTE);
        assert_eq!(drain.minutes(60 * MINUTE), None);
    }
}
