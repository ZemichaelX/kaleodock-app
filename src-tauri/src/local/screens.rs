//! The screens' brightness, for the Brightness widget: the built-in one
//! through its driver, as the Control Center does, and monitors that take
//! it over their cable (DDC/CI).
//!
//! A monitor answers in tens of milliseconds, so one thread owns them all.
//! It starts with the first question and ends once nobody has asked for
//! half a minute. Monitors are asked once, when it finds them: their own
//! buttons say nothing when they are pressed, and asking them on a timer
//! would keep the cable busy.

/// A screen whose brightness can be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    /// Its place in the list while the same screens are connected.
    pub id: u32,
    pub built_in: bool,
    /// What the monitor calls itself; empty when it doesn't say.
    pub name: String,
    /// The cable it is on: "HDMI".
    pub cable: &'static str,
    /// 0 to 100.
    pub percent: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Screens {
    pub screens: Vec<Screen>,
    /// Windows' own "change brightness when lighting changes", on a PC with
    /// a light sensor.
    pub adapts: Option<bool>,
}

/// A monitor's own scale, which need not be 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scale {
    least: u32,
    most: u32,
}

impl Scale {
    /// `None` for a monitor that answers nonsense.
    fn new(least: u32, most: u32) -> Option<Self> {
        (least < most && most <= 0xFFFF).then_some(Self { least, most })
    }

    fn percent(self, level: u32) -> u8 {
        let span = self.most - self.least;
        let above = level.clamp(self.least, self.most) - self.least;
        u8::try_from((above * 100 + span / 2) / span).unwrap_or(100)
    }

    fn level(self, percent: u8) -> u32 {
        let span = self.most - self.least;
        self.least + (u32::from(percent.min(100)) * span + 50) / 100
    }
}

#[cfg(windows)]
pub use system::{read, set, set_adapts};

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::sync::mpsc::{Receiver, SendError, Sender, channel};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    use kaleo_core::win::brightness::Brightness;
    use kaleo_core::win::power::PowerWatch;
    use tracing::{debug, info, warn};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW, CR_SUCCESS,
    };
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
        DestroyPhysicalMonitor, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
        GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS,
        QueryDisplayConfig, SetMonitorBrightness,
    };
    use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LPARAM, LocalFree, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows::Win32::System::Power::{
        PowerGetActiveScheme, PowerReadACValueIndex, PowerSetActiveScheme, PowerWriteACValueIndex,
        PowerWriteDCValueIndex,
    };
    use windows::Win32::System::SystemServices::{
        GUID_VIDEO_ADAPTIVE_DISPLAY_BRIGHTNESS, GUID_VIDEO_SUBGROUP,
    };
    use windows::core::{BOOL, GUID, PCWSTR};

    use super::{Scale, Screen, Screens};

    /// Nobody has asked for this long: the thread lets everything go.
    const FORGOTTEN: Duration = Duration::from_secs(30);
    /// `GUID_SensorType_AmbientLight`: the devices of this kind that are there.
    const LIGHT_SENSOR: GUID = GUID::from_u128(0x97f1_15c8_599a_4153_8894_d2d1_2899_918a);

    enum Ask {
        Read(Sender<Screens>),
        Set(u32, u8),
        Adapts(bool),
        /// The built-in screen's level changed.
        Changed,
    }

    static DOOR: Mutex<Option<Sender<Ask>>> = Mutex::new(None);

    /// Hands `what` to the thread, started for it if there is none.
    fn ask(mut what: Ask) {
        let mut door = DOOR.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = door.as_ref() {
            match open.send(what) {
                Ok(()) => return,
                // It has just let go.
                Err(SendError(back)) => what = back,
            }
        }
        let (sender, asked) = channel();
        let _ = sender.send(what);
        let own = sender.clone();
        let thread = std::thread::Builder::new()
            .name("screens".into())
            .spawn(move || run(&asked, &own));
        match thread {
            Ok(_) => *door = Some(sender),
            Err(err) => warn!(%err, "screens: no thread, no brightness"),
        }
    }

    /// The screens now. Waits for the monitors to answer: not for the main
    /// thread.
    pub fn read() -> Option<Screens> {
        let (sender, answer) = channel();
        ask(Ask::Read(sender));
        answer.recv().ok()
    }

    /// Sets a screen's brightness, 0 to 100.
    pub fn set(id: u32, percent: u8) {
        ask(Ask::Set(id, percent));
    }

    /// Switches Windows' own "change brightness when lighting changes".
    pub fn set_adapts(on: bool) {
        ask(Ask::Adapts(on));
    }

    fn run(asked: &Receiver<Ask>, own: &Sender<Ask>) {
        let mut held = Held::new(own);
        let mut heard = Instant::now();
        info!(
            built_in = held.built_in.is_some(),
            monitors = held.monitors.len(),
            sensor = held.sensor,
            "screens: read"
        );
        while let Ok(first) = asked.recv_timeout(FORGOTTEN.saturating_sub(heard.elapsed())) {
            // A slider sends many: only its last counts.
            let mut batch = vec![first];
            batch.extend(asked.try_iter());
            for at in 0..batch.len() {
                match &batch[at] {
                    Ask::Set(id, percent) => {
                        let later = batch[at + 1..]
                            .iter()
                            .any(|ask| matches!(ask, Ask::Set(other, _) if other == id));
                        if !later {
                            held.set(*id, *percent);
                        }
                    }
                    Ask::Read(answer) => {
                        heard = Instant::now();
                        held.follow(own);
                        let _ = answer.send(held.view());
                    }
                    Ask::Adapts(on) => write_adapts(*on),
                    Ask::Changed => {
                        held.level = held.built_in.as_ref().and_then(Brightness::percent);
                    }
                }
            }
        }
        debug!("screens: let go");
    }

    /// The screens it holds on to.
    struct Held {
        /// The displays these were found on.
        displays: Vec<Display>,
        built_in: Option<Brightness>,
        level: Option<u8>,
        _watch: Option<PowerWatch>,
        sensor: bool,
        monitors: Vec<Monitor>,
    }

    impl Held {
        fn new(own: &Sender<Ask>) -> Self {
            let displays = displays();
            let built_in = Brightness::open();
            let level = built_in.as_ref().and_then(Brightness::percent);
            let watch = built_in.as_ref().map(|_| {
                let own = Mutex::new(own.clone());
                PowerWatch::brightness(Arc::new(move || {
                    if let Ok(own) = own.lock() {
                        let _ = own.send(Ask::Changed);
                    }
                }))
            });
            let sensor = built_in.is_some() && light_sensor();
            let monitors = monitors(&displays);
            Self {
                displays,
                built_in,
                level,
                _watch: watch,
                sensor,
                monitors,
            }
        }

        /// Starts over if a screen came, went or was rearranged.
        fn follow(&mut self, own: &Sender<Ask>) {
            if displays() != self.displays {
                info!("screens: the displays changed");
                *self = Self::new(own);
            }
        }

        fn view(&self) -> Screens {
            let built_in = self.level.map(|percent| Screen {
                id: 0,
                built_in: true,
                name: String::new(),
                cable: "",
                percent,
            });
            let monitors = self.monitors.iter().zip(1..).map(|(monitor, id)| Screen {
                id,
                built_in: false,
                name: monitor.name.clone(),
                cable: monitor.cable,
                percent: monitor.percent,
            });
            Screens {
                screens: built_in.into_iter().chain(monitors).collect(),
                adapts: if self.sensor { read_adapts() } else { None },
            }
        }

        fn set(&mut self, id: u32, percent: u8) {
            if id == 0 {
                if let Some(screen) = &self.built_in
                    && screen.set(percent)
                {
                    self.level = screen.percent();
                }
            } else if let Some(monitor) = usize::try_from(id - 1)
                .ok()
                .and_then(|at| self.monitors.get_mut(at))
            {
                monitor.set(percent);
            }
        }
    }

    /// A monitor that takes its brightness over the cable. Dropped: closed.
    struct Monitor {
        handle: HANDLE,
        scale: Scale,
        name: String,
        cable: &'static str,
        percent: u8,
    }

    impl Monitor {
        fn set(&mut self, percent: u8) {
            // SAFETY: a handle from GetPhysicalMonitorsFromHMONITOR, open
            // until this is dropped.
            if unsafe { SetMonitorBrightness(self.handle, self.scale.level(percent)) } == 0 {
                let err = windows::core::Error::from_thread();
                warn!(%err, percent, "screens: the monitor didn't take it");
            } else {
                self.percent = percent.min(100);
            }
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            // SAFETY: opened in `monitors`, closed once.
            let _ = unsafe { DestroyPhysicalMonitor(self.handle) };
        }
    }

    /// A display as Windows has it on the desktop.
    #[derive(PartialEq)]
    struct Display {
        monitor: HMONITOR,
        place: RECT,
    }

    fn displays() -> Vec<Display> {
        unsafe extern "system" fn add(
            monitor: HMONITOR,
            _: HDC,
            place: *mut RECT,
            list: LPARAM,
        ) -> BOOL {
            let list =
                std::ptr::with_exposed_provenance_mut::<Vec<Display>>(list.0.cast_unsigned());
            // SAFETY: Windows passes the display's rectangle for the call.
            let place = unsafe { *place };
            // SAFETY: the list `displays` passed, which waits for this.
            unsafe { &mut *list }.push(Display { monitor, place });
            BOOL(1)
        }
        let mut list: Vec<Display> = Vec::new();
        let to = (&raw mut list).expose_provenance().cast_signed();
        // SAFETY: `add` fits, and is only called before this returns.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(to)) };
        list
    }

    fn monitors(displays: &[Display]) -> Vec<Monitor> {
        let outputs = outputs();
        displays
            .iter()
            .flat_map(|display| {
                let device = device_name(display.monitor);
                let output = outputs.iter().find(|output| output.device == device);
                if output.is_some_and(|output| output.built_in) {
                    return Vec::new();
                }
                handles(display.monitor)
                    .into_iter()
                    .filter_map(|handle| {
                        let (mut least, mut now, mut most) = (0, 0, 0);
                        // SAFETY: an open handle and three locals to fill.
                        let answered = unsafe {
                            GetMonitorBrightness(
                                handle,
                                &raw mut least,
                                &raw mut now,
                                &raw mut most,
                            )
                        };
                        let scale = Scale::new(least, most).filter(|_| answered != 0);
                        let Some(scale) = scale else {
                            debug!("screens: a monitor that doesn't take brightness");
                            // SAFETY: opened in `handles`, not used again.
                            let _ = unsafe { DestroyPhysicalMonitor(handle) };
                            return None;
                        };
                        Some(Monitor {
                            handle,
                            scale,
                            name: output.map(|output| output.name.clone()).unwrap_or_default(),
                            cable: output.map_or("", |output| output.cable),
                            percent: scale.percent(now),
                        })
                    })
                    .collect()
            })
            .collect()
    }

    fn handles(monitor: HMONITOR) -> Vec<HANDLE> {
        let mut count = 0;
        // SAFETY: a display from EnumDisplayMonitors and a local to fill.
        let counted = unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &raw mut count) };
        if counted.is_err() {
            return Vec::new();
        }
        let mut found = vec![PHYSICAL_MONITOR::default(); usize::try_from(count).unwrap_or(0)];
        // SAFETY: room for as many as Windows counted.
        if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut found) }.is_err() {
            return Vec::new();
        }
        found.iter().map(|one| one.hPhysicalMonitor).collect()
    }

    /// `\\.\DISPLAY1`.
    fn device_name(monitor: HMONITOR) -> String {
        let mut info = MONITORINFOEXW {
            monitorInfo: MONITORINFO {
                cbSize: u32::try_from(size_of::<MONITORINFOEXW>()).unwrap_or(0),
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the longer structure, which its size says it is.
        let _ = unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) };
        text(&info.szDevice)
    }

    fn text(wide: &[u16]) -> String {
        let end = wide.iter().position(|unit| *unit == 0);
        String::from_utf16_lossy(&wide[..end.unwrap_or(wide.len())])
    }

    /// What is on a display's cable.
    struct Output {
        device: String,
        name: String,
        cable: &'static str,
        built_in: bool,
    }

    fn outputs() -> Vec<Output> {
        let (mut paths, mut modes) = (0, 0);
        // SAFETY: two locals to fill.
        let sized = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &raw mut paths, &raw mut modes)
        };
        if sized != ERROR_SUCCESS {
            return Vec::new();
        }
        let room = |count| usize::try_from(count).unwrap_or(0);
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); room(paths)];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); room(modes)];
        // SAFETY: room for as many as the counts say.
        let queried = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &raw mut paths,
                path.as_mut_ptr(),
                &raw mut modes,
                mode.as_mut_ptr(),
                None,
            )
        };
        if queried != ERROR_SUCCESS {
            return Vec::new();
        }
        path.truncate(room(paths));
        path.iter().filter_map(output).collect()
    }

    fn output(path: &DISPLAYCONFIG_PATH_INFO) -> Option<Output> {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: u32::try_from(size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>()).ok()?,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: the structure its header says it is, to fill.
        let named = unsafe { DisplayConfigGetDeviceInfo((&raw mut source).cast()) };
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: u32::try_from(size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>()).ok()?,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: as above.
        let described = unsafe { DisplayConfigGetDeviceInfo((&raw mut target).cast()) };
        if named != 0 || described != 0 {
            return None;
        }
        let kind = target.outputTechnology;
        Some(Output {
            device: text(&source.viewGdiDeviceName),
            name: text(&target.monitorFriendlyDeviceName).trim().to_owned(),
            cable: cable(kind),
            built_in: [
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            ]
            .contains(&kind),
        })
    }

    fn cable(kind: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> &'static str {
        match kind {
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => "USB-C",
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
            _ => "",
        }
    }

    /// The PC has a sensor for the light in the room.
    fn light_sensor() -> bool {
        let mut size = 0;
        // SAFETY: a constant kind and a local to fill.
        let asked = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &raw mut size,
                &LIGHT_SENSOR,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        // An empty list is its closing zero alone.
        asked == CR_SUCCESS && size > 1
    }

    /// The power plan in use, where Windows keeps this setting.
    fn plan() -> Option<GUID> {
        let mut plan: *mut GUID = std::ptr::null_mut();
        // SAFETY: a local to fill.
        let asked = unsafe { PowerGetActiveScheme(None, &raw mut plan) };
        if asked != ERROR_SUCCESS || plan.is_null() {
            return None;
        }
        // SAFETY: Windows made it, and it is read before it is freed.
        let guid = unsafe { *plan };
        // SAFETY: made by PowerGetActiveScheme for LocalFree, freed once.
        let _ = unsafe { LocalFree(Some(HLOCAL(plan.cast::<c_void>()))) };
        Some(guid)
    }

    fn read_adapts() -> Option<bool> {
        let plan = plan()?;
        let mut value = 0;
        // SAFETY: three GUIDs that outlive the call and a local to fill.
        let asked = unsafe {
            PowerReadACValueIndex(
                None,
                Some(&raw const plan),
                Some(&GUID_VIDEO_SUBGROUP),
                Some(&GUID_VIDEO_ADAPTIVE_DISPLAY_BRIGHTNESS),
                &raw mut value,
            )
        };
        (asked == ERROR_SUCCESS).then_some(value != 0)
    }

    /// As Windows' own checkbox does: for both power sources, at once.
    fn write_adapts(on: bool) {
        let Some(plan) = plan() else { return };
        let subgroup = Some(std::ptr::from_ref(&GUID_VIDEO_SUBGROUP));
        let setting = Some(std::ptr::from_ref(&GUID_VIDEO_ADAPTIVE_DISPLAY_BRIGHTNESS));
        // SAFETY: three GUIDs that outlive the call.
        let plugged = unsafe {
            PowerWriteACValueIndex(None, &raw const plan, subgroup, setting, u32::from(on))
        };
        // SAFETY: as above.
        let battery = unsafe {
            PowerWriteDCValueIndex(None, &raw const plan, subgroup, setting, u32::from(on))
        };
        // Taking the plan again puts the new value to use.
        // SAFETY: as above.
        let taken = unsafe { PowerSetActiveScheme(None, Some(&raw const plan)) };
        if plugged != ERROR_SUCCESS || battery != 0 || taken != ERROR_SUCCESS {
            warn!(
                ?plugged,
                battery,
                ?taken,
                "screens: adaptive brightness not switched"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_monitors_own_scale() {
        let plain = Scale::new(0, 100);
        assert_eq!(plain.map(|scale| scale.percent(55)), Some(55));
        assert_eq!(plain.map(|scale| scale.level(55)), Some(55));
        let odd = Scale::new(10, 60);
        assert_eq!(odd.map(|scale| scale.percent(35)), Some(50));
        assert_eq!(odd.map(|scale| scale.percent(5)), Some(0));
        assert_eq!(odd.map(|scale| scale.percent(900)), Some(100));
        assert_eq!(odd.map(|scale| scale.level(100)), Some(60));
        assert_eq!(odd.map(|scale| scale.level(255)), Some(60));
    }

    #[test]
    fn a_monitor_that_answers_nonsense_has_no_scale() {
        assert_eq!(Scale::new(0, 0), None);
        assert_eq!(Scale::new(50, 10), None);
        assert_eq!(Scale::new(0, u32::MAX), None);
    }

    #[test]
    fn every_percent_comes_back_from_a_fine_scale() {
        let Some(scale) = Scale::new(0, 255) else {
            return;
        };
        assert!((0..=100).all(|percent| scale.percent(scale.level(percent)) == percent));
    }
}
