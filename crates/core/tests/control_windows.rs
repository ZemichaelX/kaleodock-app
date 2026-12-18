//! The Control Center's readers on real Windows (the CI machines): they
//! start, read and stop without failing, whatever hardware the PC has, and
//! the playback device switch falls back instead of doing nothing.
#![cfg(windows)]

use std::error::Error;
use std::sync::Arc;

use kaleo_core::control::OutputSwitch;
use kaleo_core::tray::Wake;
use kaleo_core::win::audio::Audio;
use kaleo_core::win::brightness::Brightness;
use kaleo_core::win::policy_config;
use kaleo_core::win::power::{self, PowerWatch};
use kaleo_core::win::radios::Radios;
use windows::Win32::Foundation::{E_NOINTERFACE, REGDB_E_CLASSNOTREG};
use windows::Win32::Media::Audio::eConsole;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::w;

fn com() {
    // SAFETY: the test thread's first COM call.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn quiet() -> Wake {
    Arc::new(|| {})
}

#[test]
fn readers_start_read_and_stop() -> Result<(), Box<dyn Error>> {
    com();
    let radios = Radios::new(&quiet())?;
    let _ = radios.state(kaleo_core::control::RadioKind::Wifi);
    let _ = radios.state(kaleo_core::control::RadioKind::Bluetooth);
    drop(radios);

    // CI machines have no built-in screen; a laptop has one with levels.
    if let Some(brightness) = Brightness::open() {
        assert!(brightness.percent().is_some_and(|percent| percent <= 100));
    }

    let saver = PowerWatch::battery_saver(quiet());
    let _ = power::battery_saver();
    drop(saver);
    Ok(())
}

#[test]
fn playback_device_switch_falls_back() {
    com();
    // A PC without the audio service has no sound tile and no list.
    let Ok(audio) = Audio::new(quiet(), quiet()) else {
        return;
    };
    let outputs = audio.outputs();
    assert!(outputs.iter().filter(|device| device.default).count() <= 1);
    if let Some(default) = outputs.iter().find(|device| device.default) {
        assert_eq!(audio.set_output(&default.id), OutputSwitch::Unchanged);
    }
    assert_eq!(
        audio.set_output("{0.0.0.00000000}.{not-a-device}"),
        OutputSwitch::OpenSettings
    );
}

/// Windows still has the policy interface: a made-up device is refused by
/// the call itself, not because the class or the interface is gone.
#[test]
fn policy_config_is_there() {
    com();
    let refused = policy_config::set_default(w!("{0.0.0.00000000}.{not-a-device}"), &[eConsole])
        .err()
        .map(|err| err.code());
    assert!(refused.is_some(), "a made-up device became the default");
    assert_ne!(refused, Some(REGDB_E_CLASSNOTREG));
    assert_ne!(refused, Some(E_NOINTERFACE));
}
