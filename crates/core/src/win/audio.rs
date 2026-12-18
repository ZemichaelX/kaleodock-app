//! The default playback device: its volume, mute and whether it is
//! headphones, and setting the first two. Windows calls back when the
//! volume or mute changes (from any app, the keyboard or our tile) and when
//! the default device changes; nothing polls.
//!
//! For the Control Center it also lists the playback devices and makes one
//! the default ([`policy_config`](super::policy_config)), and reads and
//! sets the default microphone's mute ([`Microphone`]).
//!
//! Create, read and drop on one thread, the tray service's (COM, MTA). The
//! callbacks run on Windows' threads and only call their [`Wake`].

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, eCapture, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToStringAlloc, PropVariantToUInt32,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, Result};

use crate::control::{OutputDevice, OutputSwitch};
use crate::tray::{Output, Sound, Wake, volume_percent, volume_scalar};

/// `PKEY_Device_FriendlyName`: the name Windows shows for a device
/// ("Speakers (Realtek(R) Audio)"). These keys are spelled out here rather
/// than pulling in the whole function discovery bindings.
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0),
    pid: 14,
};
/// `PKEY_Device_DeviceDesc`: the endpoint's own name ("Speakers").
const PKEY_DEVICE_DESC: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0),
    pid: 2,
};
/// `PKEY_DeviceInterface_FriendlyName`: the adapter's or product's name
/// ("Realtek(R) Audio", a headset's model).
const PKEY_INTERFACE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x026e_516e_b814_414b_83cd_856d_6fef_4822),
    pid: 2,
};

/// The two COM callbacks. `#[implement]` generates code that trips two
/// pedantic lints (`inline(always)` and `as` pointer casts); they are
/// allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod callbacks {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback_Impl;
    use windows::Win32::Media::Audio::{
        AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMNotificationClient_Impl,
        eCapture, eConsole, eRender,
    };
    use windows::Win32::Media::Audio::{
        Endpoints::IAudioEndpointVolumeCallback, IMMNotificationClient,
    };
    use windows::core::{PCWSTR, Result};
    use windows_core::implement;

    use crate::tray::Wake;

    #[implement(IMMNotificationClient)]
    pub(super) struct DeviceWatch {
        pub(super) wake: Wake,
    }

    impl IMMNotificationClient_Impl for DeviceWatch_Impl {
        fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
            (self.wake)();
            Ok(())
        }

        fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
            Ok(())
        }

        fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
            (self.wake)();
            Ok(())
        }

        fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
            if (flow == eRender || flow == eCapture) && role == eConsole {
                (self.wake)();
            }
            Ok(())
        }

        fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
            Ok(())
        }
    }

    #[implement(IAudioEndpointVolumeCallback)]
    pub(super) struct VolumeWatch {
        pub(super) wake: Wake,
    }

    impl IAudioEndpointVolumeCallback_Impl for VolumeWatch_Impl {
        fn OnNotify(&self, _data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
            (self.wake)();
            Ok(())
        }
    }
}

use callbacks::{DeviceWatch, VolumeWatch};

struct Endpoint {
    volume: IAudioEndpointVolume,
    watch: IAudioEndpointVolumeCallback,
    output: Output,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        // SAFETY: the callback was registered on this endpoint in
        // `Audio::endpoint`; after this Windows calls it no more.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.watch) };
    }
}

/// The default playback device and its watches.
pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    devices: IMMNotificationClient,
    endpoint: Option<Endpoint>,
    volume_changed: Wake,
}

impl Audio {
    /// `device_changed` runs when the default device changes or one is
    /// unplugged (call [`Audio::refresh`]); `volume_changed` when the
    /// volume or mute does (call [`Audio::sound`]).
    pub fn new(device_changed: Wake, volume_changed: Wake) -> Result<Self> {
        // SAFETY: plain COM creation on a thread that initialised COM.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        let devices: IMMNotificationClient = DeviceWatch {
            wake: device_changed,
        }
        .into();
        // SAFETY: `devices` stays alive in `Audio` and is unregistered in
        // its Drop.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&devices) }?;
        let mut audio = Self {
            enumerator,
            devices,
            endpoint: None,
            volume_changed,
        };
        audio.refresh();
        Ok(audio)
    }

    /// Picks up the default device again (after `device_changed`).
    pub fn refresh(&mut self) {
        self.endpoint = None;
        self.endpoint = self.endpoint();
    }

    fn endpoint(&self) -> Option<Endpoint> {
        // SAFETY: plain call; fails with E_NOTFOUND when there is no device.
        let device: IMMDevice =
            unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        // SAFETY: plain activation of a documented interface.
        let volume: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None) }.ok()?;
        let watch: IAudioEndpointVolumeCallback = VolumeWatch {
            wake: self.volume_changed.clone(),
        }
        .into();
        // SAFETY: `watch` lives in the Endpoint, which unregisters it on drop.
        if let Err(err) = unsafe { volume.RegisterControlChangeNotify(&watch) } {
            tracing::warn!(%err, "sound: no volume notifications");
        }
        Some(Endpoint {
            volume,
            watch,
            output: output(&device),
        })
    }

    /// The default device now. `None` when there is none.
    pub fn sound(&self) -> Option<Sound> {
        let endpoint = self.endpoint.as_ref()?;
        // SAFETY: plain getters on a live endpoint.
        let scalar = unsafe { endpoint.volume.GetMasterVolumeLevelScalar() }.ok()?;
        // SAFETY: as above.
        let muted = unsafe { endpoint.volume.GetMute() }.ok()?.as_bool();
        Some(Sound {
            volume: volume_percent(scalar),
            muted,
            output: endpoint.output,
        })
    }

    /// Sets the volume (0 to 100). Raising it from 0 or while muted also
    /// unmutes, as Windows' slider does.
    pub fn set_volume(&self, percent: u8) {
        let Some(endpoint) = &self.endpoint else {
            return;
        };
        // SAFETY: plain setter; a null event context is allowed.
        let set = unsafe {
            endpoint
                .volume
                .SetMasterVolumeLevelScalar(volume_scalar(percent), std::ptr::null())
        };
        if let Err(err) = set {
            tracing::warn!(%err, "sound: volume not set");
        }
        if percent > 0 {
            self.set_muted(false);
        }
    }

    pub fn set_muted(&self, muted: bool) {
        let Some(endpoint) = &self.endpoint else {
            return;
        };
        // SAFETY: plain setter; a null event context is allowed.
        if let Err(err) = unsafe { endpoint.volume.SetMute(muted, std::ptr::null()) } {
            tracing::warn!(%err, "sound: mute not set");
        }
    }
}

/// The default microphone's mute, for the Control Center's mic button.
/// Windows calls back when it changes, from any app or the keyboard.
pub struct Microphone {
    volume: IAudioEndpointVolume,
    watch: IAudioEndpointVolumeCallback,
}

impl Drop for Microphone {
    fn drop(&mut self) {
        // SAFETY: registered on this endpoint in `open`; after this Windows
        // calls it no more.
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.watch) };
    }
}

impl Microphone {
    /// The default microphone, or `None` when there is none. `changed`
    /// runs when its mute changes.
    pub fn open(changed: Wake) -> Option<Self> {
        // SAFETY: plain COM creation on a thread that initialised COM.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        // SAFETY: plain call; fails with E_NOTFOUND when there is no device.
        let device: IMMDevice =
            unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }.ok()?;
        // SAFETY: plain activation of a documented interface.
        let volume: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None) }.ok()?;
        let watch: IAudioEndpointVolumeCallback = VolumeWatch { wake: changed }.into();
        // SAFETY: `watch` lives in the Microphone, which unregisters it on drop.
        if let Err(err) = unsafe { volume.RegisterControlChangeNotify(&watch) } {
            tracing::warn!(%err, "microphone: no mute notifications");
        }
        Some(Self { volume, watch })
    }

    #[must_use]
    pub fn muted(&self) -> Option<bool> {
        // SAFETY: plain getter on a live endpoint.
        unsafe { self.volume.GetMute() }
            .ok()
            .map(windows::core::BOOL::as_bool)
    }

    pub fn set_muted(&self, muted: bool) {
        // SAFETY: plain setter; a null event context is allowed.
        if let Err(err) = unsafe { self.volume.SetMute(muted, std::ptr::null()) } {
            tracing::warn!(%err, "microphone: mute not set");
        }
    }
}

impl Audio {
    /// The playback devices plugged in now, in Windows' order, with which
    /// one is the default.
    pub fn outputs(&self) -> Vec<OutputDevice> {
        let default = self.default_id();
        // SAFETY: plain call; the collection is ours.
        let Ok(devices) = (unsafe {
            self.enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
        }) else {
            return Vec::new();
        };
        // SAFETY: plain getter on a live collection.
        let count = unsafe { devices.GetCount() }.unwrap_or(0);
        (0..count)
            .filter_map(|index| {
                // SAFETY: `index` is below the count just read.
                let device = unsafe { devices.Item(index) }.ok()?;
                let id = id(&device)?;
                Some(OutputDevice {
                    default: default.as_deref() == Some(id.as_str()),
                    name: text(&device, &PKEY_DEVICE_FRIENDLY_NAME).unwrap_or_default(),
                    output: output(&device),
                    id,
                })
            })
            .collect()
    }

    /// Makes the device with Windows' endpoint `id` the default for apps
    /// and media, as the Sound panel's "Set Default" does; the separate
    /// default for calls is left as the user set it.
    pub fn set_output(&self, id: &str) -> OutputSwitch {
        if self.default_id().as_deref() == Some(id) {
            return OutputSwitch::Unchanged;
        }
        let wide = HSTRING::from(id);
        if let Err(err) =
            super::policy_config::set_default(PCWSTR(wide.as_ptr()), &[eConsole, eMultimedia])
        {
            tracing::warn!(%err, "sound: playback device not switched, opening Windows' settings");
            return OutputSwitch::OpenSettings;
        }
        if self.default_id().as_deref() == Some(id) {
            OutputSwitch::Switched
        } else {
            tracing::warn!("sound: Windows kept the old playback device, opening its settings");
            OutputSwitch::OpenSettings
        }
    }

    /// The default device's own name and its adapter's or product's name,
    /// for the sound tile's tooltip.
    pub fn names(&self) -> Option<(String, String)> {
        // SAFETY: plain call; fails with E_NOTFOUND when there is no device.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        Some((
            text(&device, &PKEY_DEVICE_DESC).unwrap_or_default(),
            text(&device, &PKEY_INTERFACE_FRIENDLY_NAME).unwrap_or_default(),
        ))
    }

    fn default_id(&self) -> Option<String> {
        // SAFETY: plain call; fails with E_NOTFOUND when there is no device.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        id(&device)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.endpoint = None;
        // SAFETY: registered in `Audio::new`; after this Windows calls it no
        // more.
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.devices)
        };
    }
}

/// Speakers or headphones, from the device's form factor.
fn output(device: &IMMDevice) -> Output {
    // SAFETY: plain call on a live device.
    let Ok(store) = (unsafe { device.OpenPropertyStore(STGM_READ) }) else {
        return Output::Speakers;
    };
    // SAFETY: a valid key; the value holds no allocation (a VT_UI4).
    let Ok(value) = (unsafe { store.GetValue(&PKEY_AudioEndpoint_FormFactor) }) else {
        return Output::Speakers;
    };
    // SAFETY: `value` is a valid PROPVARIANT owned by us.
    let form = unsafe { PropVariantToUInt32(&raw const value) }.unwrap_or(0);
    Output::from_form_factor(form)
}

/// Windows' endpoint id for a device.
fn id(device: &IMMDevice) -> Option<String> {
    // SAFETY: plain call; the string is ours to free.
    let raw: PWSTR = unsafe { device.GetId() }.ok()?;
    // SAFETY: `raw` is a valid NUL-terminated string from Windows.
    let id = unsafe { raw.to_string() }.ok();
    // SAFETY: allocated by COM for us, freed once.
    unsafe { CoTaskMemFree(Some(raw.0.cast_const().cast())) };
    id
}

/// One of the device's names.
fn text(device: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: plain call on a live device.
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    // SAFETY: a valid key; the value is ours and cleared on drop.
    let value = unsafe { store.GetValue(key) }.ok()?;
    // SAFETY: `value` is a valid PROPVARIANT; the string is ours to free.
    let raw = unsafe { PropVariantToStringAlloc(&raw const value) }.ok()?;
    // SAFETY: `raw` is a valid NUL-terminated string from Windows.
    let name = unsafe { raw.to_string() }.ok();
    // SAFETY: allocated by COM for us, freed once.
    unsafe { CoTaskMemFree(Some(raw.0.cast_const().cast())) };
    name
}
