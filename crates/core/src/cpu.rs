//! The CPU widget's figures, from what Windows reports (`win::cpu`): the
//! performance counters' instance names, per-program processor time, and
//! the cores grouped for a narrow row of bars.

use std::collections::HashMap;
use std::path::PathBuf;

/// How many readings the sparkline keeps: a minute at one every 2 s.
pub const HISTORY: usize = 30;
/// The most bars the per-core row draws; more cores are averaged in groups.
pub const MOST_BARS: usize = 16;

/// The GPU's load, as Task Manager gives it: each engine's utilization
/// added up over the processes using it, and the busiest engine. The
/// counter's instances are named
/// `pid_1234_luid_0x0_0xD1B5_phys_0_eng_3_engtype_3D`.
#[must_use]
pub fn gpu_load<'a>(instances: impl IntoIterator<Item = (&'a str, f64)>) -> Option<f64> {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in instances {
        let Some(at) = name.find("_luid_") else {
            continue;
        };
        if value.is_finite() && value > 0.0 {
            *engines.entry(&name[at..]).or_default() += value;
        } else {
            engines.entry(&name[at..]).or_default();
        }
    }
    engines
        .into_values()
        .reduce(f64::max)
        .map(|busiest| busiest.clamp(0.0, 100.0))
}

/// A core's place among the processor counter's instances ("0,3" is
/// group 0, core 3), or `None` for the totals ("_Total", "0,_Total").
#[must_use]
pub fn core_place(name: &str) -> Option<(u32, u32)> {
    let (group, core) = name.split_once(',')?;
    Some((group.trim().parse().ok()?, core.trim().parse().ok()?))
}

/// The per-core loads, at most [`MOST_BARS`]: with more cores, each bar is
/// the average of a run of them. Returns the bars and how many cores each
/// stands for.
#[must_use]
pub fn bars(cores: &[f64]) -> (Vec<f64>, usize) {
    if cores.len() <= MOST_BARS {
        return (cores.to_vec(), 1);
    }
    let each = cores.len().div_ceil(MOST_BARS);
    let bars = cores
        .chunks(each)
        .map(|run| {
            #[allow(clippy::cast_precision_loss)] // A run is a handful of cores.
            let count = run.len() as f64;
            run.iter().sum::<f64>() / count
        })
        .collect();
    (bars, each)
}

/// Processor time by program between two readings.
#[derive(Default)]
pub struct ProgramTimes {
    /// Each process's program and its total processor time (100 ns units)
    /// at the last reading.
    last: HashMap<u32, (PathBuf, u64)>,
}

/// One process at a reading: its id, program and total processor time.
pub struct ProcessTime {
    pub pid: u32,
    pub exe: PathBuf,
    /// Kernel plus user time, in 100 ns units.
    pub time: u64,
}

impl ProgramTimes {
    /// Takes a reading `elapsed` (100 ns units) after the last, on a PC
    /// with `cores` logical processors, and gives the program using the
    /// most processor time since, as a share of the whole PC (0 to 100).
    /// The first reading only sets the baseline.
    pub fn busiest(
        &mut self,
        now: Vec<ProcessTime>,
        elapsed: u64,
        cores: u32,
    ) -> Option<(PathBuf, f64)> {
        let mut by_exe: HashMap<PathBuf, u64> = HashMap::new();
        let mut next = HashMap::with_capacity(now.len());
        for process in now {
            if let Some((exe, before)) = self.last.get(&process.pid)
                && *exe == process.exe
            {
                *by_exe.entry(process.exe.clone()).or_default() +=
                    process.time.saturating_sub(*before);
            }
            next.insert(process.pid, (process.exe, process.time));
        }
        let first = self.last.is_empty();
        self.last = next;
        let whole = elapsed.saturating_mul(u64::from(cores.max(1)));
        if first || whole == 0 {
            return None;
        }
        by_exe
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .map(|(exe, used)| {
                #[allow(clippy::cast_precision_loss)] // Shares, not counts.
                let share = used as f64 * 100.0 / whole as f64;
                (exe, share.clamp(0.0, 100.0))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gpu_is_its_busiest_engine_over_all_processes() {
        let load = gpu_load([
            ("pid_10_luid_0x0_0xD1B5_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_22_luid_0x0_0xD1B5_phys_0_eng_0_engtype_3D", 13.0),
            (
                "pid_10_luid_0x0_0xD1B5_phys_0_eng_3_engtype_VideoDecode",
                25.0,
            ),
            ("_Total", 99.0),
        ]);
        assert_eq!(load, Some(33.0));
        assert_eq!(
            gpu_load([("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 140.0)]),
            Some(100.0)
        );
        assert_eq!(gpu_load([]), None);
        assert_eq!(
            gpu_load([("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 0.0)]),
            Some(0.0)
        );
    }

    #[test]
    fn cores_are_placed_and_totals_left_out() {
        assert_eq!(core_place("0,3"), Some((0, 3)));
        assert_eq!(core_place("1,0"), Some((1, 0)));
        assert_eq!(core_place("0,_Total"), None);
        assert_eq!(core_place("_Total"), None);
    }

    #[test]
    fn many_cores_are_averaged_into_sixteen_bars() {
        let eight = [10.0; 8];
        assert_eq!(bars(&eight), (eight.to_vec(), 1));
        let cores: Vec<f64> = (0..32).map(f64::from).collect();
        let (grouped, each) = bars(&cores);
        assert_eq!(each, 2);
        assert_eq!(grouped.len(), 16);
        assert!((grouped[0] - 0.5).abs() < f64::EPSILON);
        let (odd, each) = bars(&[50.0; 20]);
        assert_eq!((odd.len(), each), (10, 2));
    }

    #[test]
    fn the_busiest_program_counts_its_processes_together() {
        let at = |pid, exe: &str, time| ProcessTime {
            pid,
            exe: PathBuf::from(exe),
            time,
        };
        let mut times = ProgramTimes::default();
        assert_eq!(
            times.busiest(
                vec![
                    at(1, "chrome.exe", 0),
                    at(2, "chrome.exe", 0),
                    at(3, "code.exe", 0)
                ],
                0,
                4
            ),
            None
        );
        // 2 s on 4 cores is 80 million units of the PC's time.
        let busiest = times.busiest(
            vec![
                at(1, "chrome.exe", 4_000_000),
                at(2, "chrome.exe", 3_200_000),
                at(3, "code.exe", 6_000_000),
            ],
            20_000_000,
            4,
        );
        let (exe, share) = busiest.unwrap_or_default();
        assert_eq!(exe, PathBuf::from("chrome.exe"));
        assert!((share - 9.0).abs() < 1e-9, "{share}");
    }

    #[test]
    fn a_reused_process_id_starts_again() {
        let at = |pid, exe: &str, time| ProcessTime {
            pid,
            exe: PathBuf::from(exe),
            time,
        };
        let mut times = ProgramTimes::default();
        let _ = times.busiest(vec![at(7, "old.exe", 50_000_000)], 0, 1);
        // The id now names another program: none of the old one's time is
        // counted as the new one's.
        assert_eq!(
            times.busiest(vec![at(7, "new.exe", 1_000)], 10_000_000, 1),
            None
        );
        let busiest = times.busiest(vec![at(7, "new.exe", 2_001_000)], 10_000_000, 1);
        let (exe, share) = busiest.unwrap_or_default();
        assert_eq!(exe, PathBuf::from("new.exe"));
        assert!((share - 20.0).abs() < 1e-9, "{share}");
    }
}
