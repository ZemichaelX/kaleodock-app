//! Readings for the widgets that show the PC's own state (Memory first),
//! made on one thread of their own so the main thread never waits on
//! Windows for them. The thread starts with the first reading, so with no
//! such widget out it doesn't exist. Nothing here runs on its own: the
//! widget asks while it can be seen.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use kaleo_core::battery::BatteryHistory;
use kaleo_core::beat::{Kept, Moment};
use kaleo_core::cpu::{self, ProcessTime, ProgramTimes};
use kaleo_core::notes::PowerMode;
use kaleo_core::ram::{self, ProcessUse, RamSplit};
use kaleo_core::recycle_bin::sort_out;
use kaleo_core::tray::Battery;
use kaleo_core::win::apps::{program_description, shell};
use kaleo_core::win::cpu::CpuCounters;
use kaleo_core::win::power::{self, Wear};
use kaleo_core::win::processes::{ProcessNow, Programs};
use kaleo_core::win::ram as win_ram;
use kaleo_core::win::recycle_bin as recycle;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

use crate::ipc::{
    BatteryPoint, BatteryWidgetView, BinFileView, CpuApp, CpuPeak, CpuView, MemoryApp, MemoryView,
    PowerModeView, RecycleBinView,
};

/// An app's icon in the list, 18 DIP, made at twice that for 200% screens.
const ICON_PX: u32 = 36;
/// The most apps a Memory widget lists.
const MOST_APPS: u32 = 3;
/// Programs remembered (name and icon); past this the memory starts again.
const REMEMBER: usize = 48;
/// How long a reading may take before the widget keeps its last one.
const WAIT: Duration = Duration::from_secs(3);
/// The apps are looked through while a widget showing them asked this
/// recently.
const APPS_WANTED: Duration = Duration::from_secs(10);

type Job = Box<dyn FnOnce(&mut Reader) + Send>;

/// One look at the processes, and whether it read their memory too.
#[derive(Clone)]
struct Look {
    at: Instant,
    memory: bool,
    found: Rc<[ProcessNow]>,
}

/// The reader thread's own state.
#[derive(Default)]
struct Reader {
    /// Each program's name and icon, read once.
    programs: HashMap<PathBuf, (String, Option<String>)>,
    processes: Programs,
    /// The last look at the processes: the CPU and Memory widgets share it.
    look: Kept<Look>,
    /// When a Memory widget last asked for its apps.
    memory_apps_wanted: Option<Instant>,
    /// The last memory reading, with how many apps it lists.
    memory: Kept<(u32, MemoryView)>,
    cpu: CpuReader,
    /// The battery's wear, read again every so often: it moves over months.
    wear: Option<(Instant, Option<Wear>)>,
    bin: Option<BinReading>,
}

/// The Recycle Bin's last reading. Its totals are asked for again only
/// when its folders say it changed, or after [`BIN_ASK_FOR`]; its items are
/// listed again only when the totals change, or after [`BIN_LIST_FOR`].
struct BinReading {
    /// When the bin's folders last changed, by folder.
    changed: Vec<(PathBuf, SystemTime)>,
    asked_at: Instant,
    listed_at: Instant,
    totals: (u64, u64),
    view: RecycleBinView,
}

/// How many of the bin's latest items the widget lists.
const BIN_LATEST: usize = 3;
/// A bin bigger than this, or slower to list than [`BIN_LIST_TIME`], is
/// shown by its totals alone.
const BIN_MOST: usize = 20_000;
const BIN_LIST_TIME: Duration = Duration::from_millis(1500);
/// How long the totals are kept while the folders say nothing changed:
/// drives that come and go have a bin of their own.
const BIN_ASK_FOR: Duration = Duration::from_secs(10);
/// How long a listing is kept while the totals stay the same.
const BIN_LIST_FOR: Duration = Duration::from_mins(5);

/// How long the battery's wear is kept before reading it again.
const WEAR_FOR: Duration = Duration::from_mins(30);

/// The charge over the last day, as the tray thread sees it change.
static BATTERY: Mutex<BatteryHistory> = Mutex::new(BatteryHistory::new());

fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Notes the battery for the Battery widget's chart: the tray thread
/// calls this each time Windows says the charge or the charger changed.
pub fn record_battery(battery: Option<Battery>) {
    let Some(battery) = battery else { return };
    if let Ok(mut history) = BATTERY.lock() {
        history.record(seconds_now(), battery);
    }
}

/// The Battery widget's reading, or `None` on a PC without a battery.
pub fn battery() -> Option<BatteryWidgetView> {
    #[cfg(feature = "bench")]
    if let Some(sample) = crate::bench::battery_sample() {
        return Some(sample);
    }
    let battery = power::battery()?;
    record_battery(Some(battery));
    let now = seconds_now();
    let (history, unplugged_at) = BATTERY
        .lock()
        .map(|history| (history.points(now), history.unplugged_at()))
        .unwrap_or_default();
    let wear = on_reader(Reader::wear).flatten();
    Some(BatteryWidgetView {
        percent: battery.percent,
        charging: battery.charging,
        plugged: battery.plugged,
        minutes_left: if battery.plugged {
            None
        } else {
            power::minutes_left()
        },
        minutes_to_full: if battery.charging {
            power::minutes_to_full()
        } else {
            None
        },
        mode: power::mode().map(|mode| match mode {
            PowerMode::BestPowerEfficiency => PowerModeView::BestPowerEfficiency,
            PowerMode::Balanced => PowerModeView::Balanced,
            PowerMode::BestPerformance => PowerModeView::BestPerformance,
        }),
        saver: power::battery_saver(),
        unplugged_minutes_ago: unplugged_at
            .filter(|_| !battery.plugged)
            .map(|at| u32::try_from(now.saturating_sub(at) / 60).unwrap_or(u32::MAX)),
        history: history
            .into_iter()
            .map(|point| BatteryPoint {
                minutes_ago: point.minutes_ago,
                percent: point.percent,
            })
            .collect(),
        health: wear.map(|wear| wear.health),
        cycles: wear.and_then(|wear| wear.cycles),
    })
}

/// The processor counters, open from the first CPU reading on.
#[derive(Default)]
struct CpuReader {
    counters: Option<CpuCounters>,
    /// The counters wouldn't open: the PC has none to read.
    missing: bool,
    times: ProgramTimes,
    times_at: Option<Instant>,
    apps_wanted: Option<Instant>,
    history: VecDeque<u8>,
    /// The last reading, and whether it looked for the busiest app.
    last: Kept<(bool, CpuView)>,
}

fn jobs() -> Option<&'static Mutex<Sender<Job>>> {
    static JOBS: OnceLock<Option<Mutex<Sender<Job>>>> = OnceLock::new();
    JOBS.get_or_init(|| {
        let (send, queue) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("widget-data".into())
            .spawn(move || {
                // Icons come from the shell, which wants COM on its thread.
                // SAFETY: plain call, once, on this thread's start.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let mut reader = Reader::default();
                for job in queue {
                    job(&mut reader);
                }
            })
            .inspect_err(|err| warn!(%err, "widgets: no reader thread"))
            .ok()?;
        Some(Mutex::new(send))
    })
    .as_ref()
}

/// Runs `work` on the reader thread and waits for it, at most [`WAIT`].
fn on_reader<T: Send + 'static>(work: impl FnOnce(&mut Reader) -> T + Send + 'static) -> Option<T> {
    let (reply, answer) = mpsc::sync_channel(1);
    let job: Job = Box::new(move |reader| {
        let _ = reply.send(work(reader));
    });
    jobs()?.lock().ok()?.send(job).ok()?;
    answer
        .recv_timeout(WAIT)
        .inspect_err(|_| warn!("widgets: a reading took too long"))
        .ok()
}

/// The Memory widget's reading, with up to `apps` apps (at most three).
pub fn memory(apps: u32) -> Option<MemoryView> {
    on_reader(move |reader| {
        let apps = apps.min(MOST_APPS);
        let now = Moment::now();
        if let Some((_, view)) = reader.memory.get(now, |(listed, _)| *listed >= apps) {
            return Some(view);
        }
        let view = reader.read_memory(apps)?;
        reader.memory.keep(now, (apps, view.clone()));
        Some(view)
    })
    .flatten()
}

/// The Recycle Bin widget's reading.
pub fn recycle_bin() -> Option<RecycleBinView> {
    on_reader(|reader| {
        let changed = recycle::changed_at();
        if let Some(last) = &reader.bin
            && last.changed == changed
            && last.asked_at.elapsed() < BIN_ASK_FOR
        {
            return Some(last.view.clone());
        }
        let totals = recycle::totals()?;
        let now = Instant::now();
        if let Some(last) = &mut reader.bin
            && last.totals == totals
            && last.listed_at.elapsed() < BIN_LIST_FOR
        {
            last.changed = changed;
            last.asked_at = now;
            return Some(last.view.clone());
        }
        let view = list_bin(totals);
        reader.bin = Some(BinReading {
            changed,
            asked_at: now,
            listed_at: now,
            totals,
            view: view.clone(),
        });
        Some(view)
    })
    .flatten()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and times well inside f64's whole numbers"
)]
fn list_bin((bytes, items): (u64, u64)) -> RecycleBinView {
    let (files, whole) = if items == 0 {
        (Vec::new(), true)
    } else {
        recycle::items(BIN_MOST, BIN_LIST_TIME)
    };
    if !whole {
        debug!(items, "widgets: the bin is too big to list; totals only");
    }
    let (latest, oldest) = if whole {
        sort_out(files, BIN_LATEST)
    } else {
        (Vec::new(), None)
    };
    RecycleBinView {
        bytes: bytes as f64,
        items: items as f64,
        oldest_ms: oldest.map(|ms| ms as f64),
        latest: latest
            .into_iter()
            .map(|file| BinFileView {
                name: file.name,
                bytes: file.bytes as f64,
                deleted_ms: file.deleted_ms as f64,
                kind: file.kind.into(),
            })
            .collect(),
    }
}

/// The Recycle Bin in Explorer.
pub fn open_recycle_bin() {
    std::thread::spawn(|| {
        info!("widgets: opened the Recycle Bin");
        if let Err(err) = shell::open("shell:RecycleBinFolder", None, false) {
            warn!(%err, "widgets: the Recycle Bin did not open");
        }
    });
}

/// Empties the bin on a thread of its own: a big bin takes a while, and
/// the readings carry on meanwhile.
pub fn empty_recycle_bin() {
    let started = std::thread::Builder::new()
        .name("empty-bin".into())
        .spawn(|| {
            // SAFETY: plain call, once, on this thread's start.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            info!("widgets: emptying the Recycle Bin");
            match recycle::empty() {
                Ok(()) => info!("widgets: the Recycle Bin is empty"),
                Err(err) => warn!(%err, "widgets: the Recycle Bin was not emptied"),
            }
        });
    if let Err(err) = started {
        warn!(%err, "widgets: no thread to empty the bin");
    }
}

/// The CPU widget's reading; `apps` asks for the busiest app too.
pub fn cpu(apps: bool) -> Option<CpuView> {
    on_reader(move |reader| {
        let now = Moment::now();
        if apps {
            reader.cpu.apps_wanted = Some(now.at);
        }
        if let Some((_, view)) = reader.cpu.last.get(now, |(looked, _)| *looked || !apps) {
            return Some(view);
        }
        let looked = recently(reader.cpu.apps_wanted);
        let view = reader.read_cpu(looked)?;
        reader.cpu.last.keep(now, (looked, view.clone()));
        Some(view)
    })
    .flatten()
}

/// A widget showing apps asked within [`APPS_WANTED`].
fn recently(wanted: Option<Instant>) -> bool {
    wanted.is_some_and(|at| at.elapsed() < APPS_WANTED)
}

impl Reader {
    /// The processes now, or as they were earlier in this beat.
    fn look(&mut self, memory: bool) -> Look {
        let now = Moment::now();
        if let Some(look) = self.look.get(now, |look| look.memory || !memory) {
            return look;
        }
        // The Memory widget is about to ask too: one look does for both.
        let memory = memory || recently(self.memory_apps_wanted);
        let look = Look {
            at: now.at,
            memory,
            found: self.processes.look(memory).into(),
        };
        self.look.keep(now, look.clone());
        look
    }

    /// The battery's wear, read on this thread at most every half hour.
    fn wear(&mut self) -> Option<Wear> {
        if let Some((at, wear)) = self.wear
            && at.elapsed() < WEAR_FOR
        {
            return wear;
        }
        let wear = power::wear();
        info!(?wear, "widgets: battery wear read");
        self.wear = Some((Instant::now(), wear));
        wear
    }

    fn read_memory(&mut self, apps: u32) -> Option<MemoryView> {
        let split = win_ram::split()?;
        let installed = win_ram::installed().unwrap_or(split.total);
        let apps = if apps == 0 {
            Vec::new()
        } else {
            self.memory_apps_wanted = Some(Instant::now());
            let look = self.look(true);
            let uses = look.found.iter().filter_map(|process| {
                Some(ProcessUse {
                    exe: process.exe.clone(),
                    bytes: process.bytes?,
                })
            });
            let top = ram::top_programs(uses, apps as usize);
            top.iter().map(|program| self.app(program)).collect()
        };
        Some(view(split, installed, apps))
    }

    fn read_cpu(&mut self, looked: bool) -> Option<CpuView> {
        let mut opened = false;
        if self.cpu.counters.is_none() && !self.cpu.missing {
            self.cpu.counters = CpuCounters::open();
            self.cpu.missing = self.cpu.counters.is_none();
            if self.cpu.missing {
                warn!("widgets: no processor counters to read");
            } else {
                info!("widgets: processor counters open");
                opened = true;
            }
        }
        let counters = self.cpu.counters.as_mut()?;
        // The sizes that show the busiest app are the ones that show the GPU.
        opened |= counters.want_gpu(looked);
        if opened {
            // The first reading only sets where the rates start.
            std::thread::sleep(Duration::from_millis(500));
        }
        let sample = counters.read()?;
        let percent = percent_of(sample.total);
        self.cpu.history.push_back(percent);
        while self.cpu.history.len() > cpu::HISTORY {
            self.cpu.history.pop_front();
        }
        let (bars, per_bar) = cpu::bars(&sample.cores);
        let peak = sample
            .cores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(index, load)| CpuPeak {
                percent: percent_of(*load),
                core: u32::try_from(index + 1).unwrap_or(u32::MAX),
            });
        let top = self.busiest_app(looked, u32::try_from(sample.cores.len()).unwrap_or(1));
        let memory = win_ram::split();
        let installed = win_ram::installed().or(memory.map(|split| split.total));
        Some(CpuView {
            percent,
            cores: bars.iter().map(|load| percent_of(*load)).collect(),
            cores_per_bar: u32::try_from(per_bar).unwrap_or(1),
            core_count: u32::try_from(sample.cores.len()).unwrap_or(0),
            peak,
            mhz: sample.mhz,
            gpu: sample.gpu.map(percent_of),
            top,
            memory_in_use_mb: memory.map_or(0, |split| mb(split.in_use)),
            memory_installed_mb: installed.map_or(0, mb),
            memory_percent: memory.map_or(0, |split| split.percent_in_use()),
            history: self.cpu.history.iter().copied().collect(),
        })
    }

    /// The busiest app since the last reading, while a widget wants it.
    fn busiest_app(&mut self, wanted: bool, cores: u32) -> Option<CpuApp> {
        if !wanted {
            self.cpu.times = ProgramTimes::default();
            self.cpu.times_at = None;
            return None;
        }
        let look = self.look(false);
        let elapsed = self.cpu.times_at.map_or(0, |at| {
            u64::try_from(look.at.duration_since(at).as_nanos() / 100).unwrap_or(u64::MAX)
        });
        self.cpu.times_at = Some(look.at);
        let times = look.found.iter().map(|process| ProcessTime {
            pid: process.pid,
            exe: process.exe.clone(),
            time: process.time,
        });
        let (exe, share) = self.cpu.times.busiest(times.collect(), elapsed, cores)?;
        let (name, _) = self.program(&exe);
        Some(CpuApp {
            name,
            percent: percent_of(share),
        })
    }

    /// A program's name and icon, read once.
    fn program(&mut self, exe: &Path) -> (String, Option<String>) {
        if self.programs.len() >= REMEMBER && !self.programs.contains_key(exe) {
            self.programs.clear();
        }
        self.programs
            .entry(exe.to_path_buf())
            .or_insert_with(|| {
                let name = program_description(exe).unwrap_or_else(|| file_name(exe));
                let source = exe.to_string_lossy().into_owned();
                let icon = shell::icon_png(&[source], ICON_PX)
                    .map(|png| format!("data:image/png;base64,{}", crate::apps::base64(&png)));
                debug!(exe = %exe.display(), %name, icon = icon.is_some(), "widgets: a program read");
                (name, icon)
            })
            .clone()
    }

    fn app(&mut self, program: &ram::ProcessUse) -> MemoryApp {
        let (name, icon) = self.program(&program.exe);
        MemoryApp {
            name,
            icon,
            mb: mb(program.bytes),
        }
    }
}

/// "Code" for C:\...\Code.exe, when the program has no description.
fn file_name(exe: &Path) -> String {
    exe.file_stem().map_or_else(
        || exe.to_string_lossy().into_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// A load, 0 to 100, rounded as Task Manager does.
fn percent_of(load: f64) -> u8 {
    // Clamped to 0..=100 first, so it fits.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = load.clamp(0.0, 100.0).round() as u8;
    percent
}

fn mb(bytes: u64) -> u32 {
    u32::try_from(bytes / (1 << 20)).unwrap_or(u32::MAX)
}

fn view(split: RamSplit, installed: u64, apps: Vec<MemoryApp>) -> MemoryView {
    MemoryView {
        installed_mb: mb(installed),
        total_mb: mb(split.total),
        in_use_mb: mb(split.in_use),
        cached_mb: mb(split.cached),
        free_mb: mb(split.free),
        percent: split.percent_in_use(),
        apps,
    }
}
