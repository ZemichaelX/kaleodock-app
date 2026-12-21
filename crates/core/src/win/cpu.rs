//! The processor's load, its cores, its speed and the GPU's load, read from
//! Windows' performance counters for the CPU widget, plus each process's
//! processor time. Local only, and only while a CPU widget is out: the
//! counters are opened with the first reading and nothing runs on its own.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::GetProcessTimes;
use windows::core::{PCWSTR, w};

use super::ram::{exe_of, open, process_ids};
use crate::cpu::{ProcessTime, core_place, gpu_load};

/// One reading of the counters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CpuSample {
    /// The whole processor's load, 0 to 100, as Task Manager shows it.
    pub total: f64,
    /// Each logical processor's load, in order.
    pub cores: Vec<f64>,
    /// The speed now, MHz, when Windows says.
    pub mhz: Option<u32>,
    /// The GPU's busiest engine, 0 to 100, when the PC has the counters.
    pub gpu: Option<f64>,
}

/// The open counters. Closed when dropped.
pub struct CpuCounters {
    query: PDH_HQUERY,
    total: PDH_HCOUNTER,
    cores: PDH_HCOUNTER,
    performance: Option<PDH_HCOUNTER>,
    gpu: Option<PDH_HCOUNTER>,
    base_mhz: Option<u32>,
}

impl Drop for CpuCounters {
    fn drop(&mut self) {
        // SAFETY: the query came from PdhOpenQueryW and is closed once.
        let _ = unsafe { PdhCloseQuery(self.query) };
    }
}

fn add(query: PDH_HQUERY, path: PCWSTR) -> Option<PDH_HCOUNTER> {
    let mut counter = PDH_HCOUNTER::default();
    // SAFETY: `query` is open and `counter` a valid out-pointer.
    let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &raw mut counter) };
    (status == 0).then_some(counter)
}

impl CpuCounters {
    /// Opens the counters and takes the first reading, which the rates are
    /// measured from. `None` if Windows has no processor counters.
    #[must_use]
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: no data source (live counters); `query` is a valid
        // out-pointer.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut query) } != 0 {
            return None;
        }
        // Closed by Drop from here on, whatever fails next.
        let mut counters = Self {
            query,
            total: PDH_HCOUNTER::default(),
            cores: PDH_HCOUNTER::default(),
            performance: None,
            gpu: None,
            base_mhz: base_mhz(),
        };
        counters.total = add(
            query,
            w!("\\Processor Information(_Total)\\% Processor Utility"),
        )?;
        counters.cores = add(query, w!("\\Processor Information(*)\\% Processor Utility"))?;
        counters.performance = add(
            query,
            w!("\\Processor Information(_Total)\\% Processor Performance"),
        );
        counters.gpu = add(query, w!("\\GPU Engine(*)\\Utilization Percentage"));
        // SAFETY: `query` is open.
        let _ = unsafe { PdhCollectQueryData(query) };
        Some(counters)
    }

    /// Reads the counters: the rates since the last reading.
    pub fn read(&mut self) -> Option<CpuSample> {
        // SAFETY: `query` is open.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let total = value(self.total)?;
        let mut cores: Vec<((u32, u32), f64)> = values(self.cores)
            .into_iter()
            .filter_map(|(name, load)| core_place(&name).map(|place| (place, load)))
            .collect();
        cores.sort_by_key(|(place, _)| *place);
        let mhz = self
            .base_mhz
            .zip(self.performance.and_then(value))
            .map(|(base, percent)| {
                // A speed in MHz fits a u32 many times over.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let now = (f64::from(base) * percent / 100.0).round().max(0.0) as u32;
                now
            });
        let gpu = self.gpu.and_then(|counter| {
            let engines = values(counter);
            gpu_load(engines.iter().map(|(name, load)| (name.as_str(), *load)))
        });
        Some(CpuSample {
            total: total.clamp(0.0, 100.0),
            cores: cores
                .into_iter()
                .map(|(_, load)| load.clamp(0.0, 100.0))
                .collect(),
            mhz,
            gpu,
        })
    }
}

fn value(counter: PDH_HCOUNTER) -> Option<f64> {
    let mut out = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: `counter` belongs to an open query; `out` is a valid
    // out-pointer.
    let status =
        unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &raw mut out) };
    if status != 0 || out.CStatus != 0 {
        return None;
    }
    // SAFETY: with PDH_FMT_DOUBLE the value is the double.
    Some(unsafe { out.Anonymous.doubleValue })
}

/// Every instance of a wildcard counter, by name.
fn values(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let mut bytes = 0u32;
    let mut count = 0u32;
    // SAFETY: with no buffer, this gives the size needed.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &raw mut bytes,
            &raw mut count,
            None,
        )
    };
    if status != PDH_MORE_DATA || bytes == 0 {
        return Vec::new();
    }
    let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // The items come first, their names after them in the same buffer.
    let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(item)];
    // SAFETY: `buffer` holds at least `bytes` bytes, suitably aligned.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &raw mut bytes,
            &raw mut count,
            Some(buffer.as_mut_ptr()),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    buffer
        .iter()
        .take(count as usize)
        .filter(|entry| entry.FmtValue.CStatus == 0 && !entry.szName.is_null())
        .map(|entry| {
            // SAFETY: the name points into `buffer`, which is alive, and
            // ends with a NUL.
            let name = unsafe { entry.szName.to_string() }.unwrap_or_default();
            // SAFETY: with PDH_FMT_DOUBLE the value is the double.
            (name, unsafe { entry.FmtValue.Anonymous.doubleValue })
        })
        .collect()
}

/// The processor's rated speed, MHz, as Windows recorded it at start.
fn base_mhz() -> Option<u32> {
    let mut mhz = 0u32;
    let mut size = 4u32;
    // SAFETY: `mhz` holds the 4 bytes `size` says.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("~MHz"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut mhz).cast()),
            Some(&raw mut size),
        )
    };
    (status.is_ok() && mhz > 0).then_some(mhz)
}

/// Every process this user may look at, with its program and processor
/// time so far.
#[must_use]
pub fn process_times() -> Vec<ProcessTime> {
    process_ids()
        .into_iter()
        .filter_map(|pid| {
            let process = open(pid)?;
            let (mut created, mut exited, mut kernel, mut user) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            // SAFETY: the handle is open and the out-pointers are valid.
            unsafe {
                GetProcessTimes(
                    process.0,
                    &raw mut created,
                    &raw mut exited,
                    &raw mut kernel,
                    &raw mut user,
                )
            }
            .ok()?;
            let ticks = |time: FILETIME| {
                u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
            };
            Some(ProcessTime {
                pid,
                exe: exe_of(&process)?,
                time: ticks(kernel).saturating_add(ticks(user)),
            })
        })
        .collect()
}
