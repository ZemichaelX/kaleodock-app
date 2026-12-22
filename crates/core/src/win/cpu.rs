//! The processor's load, its cores, its speed and the GPU's load, read from
//! Windows' performance counters for the CPU widget. Local only, and only
//! while a CPU widget is out: the counters are opened with the first
//! reading and nothing runs on its own.

use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::{PCWSTR, w};

use crate::cpu::{core_place, gpu_load};

/// One reading of the counters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CpuSample {
    /// The whole processor's load, 0 to 100, as Task Manager shows it.
    pub total: f64,
    /// Each logical processor's load, in order.
    pub cores: Vec<f64>,
    /// The speed now, MHz, when Windows says.
    pub mhz: Option<u32>,
    /// The GPU's busiest engine, 0 to 100, when the reading asked for it
    /// and the PC has the counters.
    pub gpu: Option<f64>,
}

/// An open query. Closed when dropped.
struct Query(PDH_HQUERY);

impl Query {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: no data source (live counters); `query` is a valid
        // out-pointer.
        (unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut query) } == 0).then_some(Self(query))
    }

    /// Reads every counter added to it.
    fn collect(&self) -> bool {
        // SAFETY: the query is open.
        (unsafe { PdhCollectQueryData(self.0) }) == 0
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the query came from PdhOpenQueryW and is closed once.
        let _ = unsafe { PdhCloseQuery(self.0) };
    }
}

/// The open counters.
pub struct CpuCounters {
    query: Query,
    total: PDH_HCOUNTER,
    cores: PDH_HCOUNTER,
    performance: Option<PDH_HCOUNTER>,
    /// The GPU's engines, one counter for each engine of each process: by
    /// far the dearest to read, so in a query of its own that is opened
    /// only while a reading asks for it. `Err` on a PC without them.
    gpu: Option<Result<(Query, PDH_HCOUNTER), ()>>,
    base_mhz: Option<u32>,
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
        let query = Query::open()?;
        let total = add(
            query.0,
            w!("\\Processor Information(_Total)\\% Processor Utility"),
        )?;
        let cores = add(
            query.0,
            w!("\\Processor Information(*)\\% Processor Utility"),
        )?;
        let performance = add(
            query.0,
            w!("\\Processor Information(_Total)\\% Processor Performance"),
        );
        query.collect();
        Some(Self {
            query,
            total,
            cores,
            performance,
            gpu: None,
            base_mhz: base_mhz(),
        })
    }

    /// Opens or closes the GPU's counters. True when they have just been
    /// opened: their rates are measured from now, so the next reading
    /// should wait a moment.
    pub fn want_gpu(&mut self, wanted: bool) -> bool {
        if !wanted {
            self.gpu = None;
            return false;
        }
        if self.gpu.is_some() {
            return false;
        }
        let opened = Query::open().and_then(|query| {
            let engines = add(query.0, w!("\\GPU Engine(*)\\Utilization Percentage"))?;
            query.collect();
            Some((query, engines))
        });
        let fresh = opened.is_some();
        self.gpu = Some(opened.ok_or(()));
        fresh
    }

    /// Reads the counters: the rates since the last reading.
    pub fn read(&self) -> Option<CpuSample> {
        if !self.query.collect() {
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
        let gpu = self
            .gpu
            .as_ref()
            .and_then(|gpu| gpu.as_ref().ok())
            .filter(|(query, _)| query.collect())
            .and_then(|(_, counter)| {
                let engines = values(*counter);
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
