//! The Memory widget's figures, from what Windows reports (`win::ram`):
//! how the PC's memory splits into in use, cached and free, and which apps
//! hold the most.

use std::collections::HashMap;
use std::path::PathBuf;

/// The PC's memory, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RamSplit {
    pub total: u64,
    /// Held by apps and Windows, as Task Manager's "In use".
    pub in_use: u64,
    /// Kept from files read lately, given back the moment an app needs it.
    pub cached: u64,
    /// Not holding anything.
    pub free: u64,
}

impl RamSplit {
    /// The split from Windows' totals: everything not available is in use,
    /// and of what is available, the system cache's share is cached. The
    /// cache figure can run past what is available (it counts pages apps
    /// also hold), so it is capped there.
    #[must_use]
    pub fn from_totals(total: u64, available: u64, cache: u64) -> Self {
        let available = available.min(total);
        let cached = cache.min(available);
        Self {
            total,
            in_use: total - available,
            cached,
            free: available - cached,
        }
    }

    /// The share in use, 0 to 100.
    #[must_use]
    pub fn percent_in_use(&self) -> u8 {
        if self.total == 0 {
            return 0;
        }
        let percent =
            (u128::from(self.in_use) * 100 + u128::from(self.total) / 2) / u128::from(self.total);
        u8::try_from(percent.min(100)).unwrap_or(100)
    }
}

/// One running program's share of memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessUse {
    pub exe: PathBuf,
    /// Its private working set: memory only it holds, in bytes.
    pub bytes: u64,
}

/// The `count` programs holding the most, each program's processes added
/// together (a browser's dozens of processes are one app), most first.
/// Ties keep the path order, so the list doesn't shuffle between readings.
#[must_use]
pub fn top_programs(
    processes: impl IntoIterator<Item = ProcessUse>,
    count: usize,
) -> Vec<ProcessUse> {
    let mut by_exe: HashMap<PathBuf, u64> = HashMap::new();
    for process in processes {
        *by_exe.entry(process.exe).or_default() += process.bytes;
    }
    let mut programs: Vec<ProcessUse> = by_exe
        .into_iter()
        .map(|(exe, bytes)| ProcessUse { exe, bytes })
        .collect();
    programs.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.exe.cmp(&b.exe)));
    programs.truncate(count);
    programs
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn the_split_adds_up_to_the_total() {
        let split = RamSplit::from_totals(16 * GB, 6 * GB, 4 * GB);
        assert_eq!(split.in_use, 10 * GB);
        assert_eq!(split.cached, 4 * GB);
        assert_eq!(split.free, 2 * GB);
        assert_eq!(split.in_use + split.cached + split.free, split.total);
        assert_eq!(split.percent_in_use(), 63);
    }

    #[test]
    fn a_cache_larger_than_what_is_available_is_capped() {
        let split = RamSplit::from_totals(8 * GB, 2 * GB, 5 * GB);
        assert_eq!(split.cached, 2 * GB);
        assert_eq!(split.free, 0);
    }

    #[test]
    fn odd_totals_stay_in_range() {
        assert_eq!(RamSplit::from_totals(0, 0, 0).percent_in_use(), 0);
        let split = RamSplit::from_totals(4 * GB, 9 * GB, 0);
        assert_eq!(split.in_use, 0);
        assert_eq!(split.free, 4 * GB);
    }

    #[test]
    fn a_program_s_processes_count_as_one() {
        let use_of = |exe: &str, mb: u64| ProcessUse {
            exe: PathBuf::from(exe),
            bytes: mb << 20,
        };
        let top = top_programs(
            [
                use_of("chrome.exe", 400),
                use_of("code.exe", 900),
                use_of("chrome.exe", 700),
                use_of("figma.exe", 300),
                use_of("notepad.exe", 20),
            ],
            3,
        );
        let names: Vec<_> = top
            .iter()
            .map(|p| p.exe.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["chrome.exe", "code.exe", "figma.exe"]);
        assert_eq!(top[0].bytes, 1100 << 20);
    }

    #[test]
    fn ties_keep_a_steady_order() {
        let same = |exe: &str| ProcessUse {
            exe: PathBuf::from(exe),
            bytes: 100,
        };
        let top = top_programs([same("b.exe"), same("a.exe")], 2);
        assert_eq!(top[0].exe, PathBuf::from("a.exe"));
    }
}
