//! The default playback device: its volume, mute and whether it is
//! headphones, and setting the first two. Windows calls back when the
//! volume or mute changes (from any app, the keyboard or our tile) and when
//! the default device changes; nothing polls.
//!
//! Create, read and drop on one thread, the tray service's (COM, MTA). The
//! callbacks run on Windows' threads and only call their [`Wake`].

use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback};
use windows::Win32::Media::Audio::{
    IMMDevice, IMMDeviceEnumerator, IMMNotificationClient, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToUInt32;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::core::Result;

use crate::tray::{Output, Sound, Wake, volume_percent, volume_scalar};

/// The two COM callbacks. `#[implement]` generates code that trips two
/// pedantic lints (`inline(always)` and `as` pointer casts); they are
/// allowed for the generated code only.
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod callbacks {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback_Impl;
    use windows::Win32::Media::Audio::{
        AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole, IMMNotificationClient_Impl,
        eConsole, eRender,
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
            if flow == eRender && role == eConsole {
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
