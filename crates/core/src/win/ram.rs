//! The PC's memory, read from Windows for the Memory widget (each
//! program's share comes from `processes`). Local only, and only while a Memory widget is out: the
//! page asks, nothing here runs on its own.

use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;

use crate::ram::RamSplit;

/// The memory split now, or `None` if Windows didn't say.
#[must_use]
pub fn split() -> Option<RamSplit> {
    let mut info = PERFORMANCE_INFORMATION {
        cb: u32::try_from(std::mem::size_of::<PERFORMANCE_INFORMATION>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is a valid, sized PERFORMANCE_INFORMATION.
    unsafe { GetPerformanceInfo(&raw mut info, info.cb) }.ok()?;
    let page = u64::try_from(info.PageSize).ok()?;
    let pages = |count: usize| {
        u64::try_from(count)
            .ok()
            .map(|count| count.saturating_mul(page))
    };
    Some(RamSplit::from_totals(
        pages(info.PhysicalTotal)?,
        pages(info.PhysicalAvailable)?,
        pages(info.SystemCache)?,
    ))
}

/// The memory fitted in the PC, in bytes, as its specs give it: a little
/// more than Windows can use, since the firmware keeps some.
#[must_use]
pub fn installed() -> Option<u64> {
    let mut kb = 0u64;
    // SAFETY: `kb` is a valid out-pointer for the call.
    unsafe { GetPhysicallyInstalledSystemMemory(&raw mut kb) }.ok()?;
    (kb > 0).then(|| kb.saturating_mul(1024))
}
