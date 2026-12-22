//! How much of its first capacity the battery still holds, for the Battery
//! health widget: the capacities from Windows' battery report for apps
//! (`Windows.Devices.Power`), the charge cycles from the driver.
#![cfg(windows)]

use std::sync::{Mutex, PoisonError};

use kaleo_core::battery;
use kaleo_core::win::power;
use windows::Devices::Power::Battery;
use windows::Foundation::IReference;

use crate::local::ring::now;

/// The battery, now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacity {
    /// 0 to 100.
    pub health: u8,
    pub cycles: Option<u32>,
    /// In thousandths of a watt-hour, where Windows gives them.
    pub sizes: Option<Sizes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sizes {
    pub full: u32,
    pub designed: u32,
}

/// The battery is asked again after this long: it changes over months.
const ASK_EVERY: i64 = 30 * 60_000;

static KEPT: Mutex<Option<(i64, Option<Capacity>)>> = Mutex::new(None);

/// The battery, or none on a PC without.
pub fn read() -> Option<Capacity> {
    // Held while it reads, so that two widgets ask once.
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let at = now();
    if let Some((asked, battery)) = *kept
        && (0..ASK_EVERY).contains(&(at - asked))
    {
        return battery;
    }
    let battery = ask();
    *kept = Some((at, battery));
    battery
}

fn ask() -> Option<Capacity> {
    let wear = power::wear();
    // Every battery in the PC together, so that the share and the sizes agree.
    let sizes = sizes();
    let health = sizes
        .and_then(|sizes| battery::health(sizes.designed, sizes.full))
        .or_else(|| wear.map(|wear| wear.health))?;
    Some(Capacity {
        health,
        cycles: wear.and_then(|wear| wear.cycles),
        sizes,
    })
}

fn sizes() -> Option<Sizes> {
    let report = Battery::AggregateBattery().ok()?.GetReport().ok()?;
    let size = |value: windows::core::Result<IReference<i32>>| {
        u32::try_from(value.ok()?.Value().ok()?)
            .ok()
            .filter(|size| *size > 0)
    };
    Some(Sizes {
        full: size(report.FullChargeCapacityInMilliwattHours())?,
        designed: size(report.DesignCapacityInMilliwattHours())?,
    })
}
