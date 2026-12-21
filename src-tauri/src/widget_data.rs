//! Readings for the widgets that show the PC's own state (Memory first),
//! made on one thread of their own so the main thread never waits on
//! Windows for them. The thread starts with the first reading, so with no
//! such widget out it doesn't exist. Nothing here runs on its own: the
//! widget asks while it can be seen.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::ram::{self, RamSplit};
use kaleo_core::win::apps::{program_description, shell};
use kaleo_core::win::ram as win_ram;
use tracing::{debug, warn};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

use crate::ipc::{MemoryApp, MemoryView};

/// An app's icon in the list, 18 DIP, made at twice that for 200% screens.
const ICON_PX: u32 = 36;
/// The most apps a Memory widget lists.
const MOST_APPS: u32 = 3;
/// Programs remembered (name and icon); past this the memory starts again.
const REMEMBER: usize = 48;
/// How long a reading may take before the widget keeps its last one.
const WAIT: Duration = Duration::from_secs(3);

type Job = Box<dyn FnOnce(&mut Reader) + Send>;

/// The reader thread's own state.
#[derive(Default)]
struct Reader {
    /// Each program's name and icon, read once.
    programs: HashMap<PathBuf, (String, Option<String>)>,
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
        let split = win_ram::split()?;
        let installed = win_ram::installed().unwrap_or(split.total);
        let apps = if apps == 0 {
            Vec::new()
        } else {
            let top = ram::top_programs(win_ram::processes(), apps.min(MOST_APPS) as usize);
            top.iter().map(|program| reader.app(program)).collect()
        };
        Some(view(split, installed, apps))
    })
    .flatten()
}

impl Reader {
    fn app(&mut self, program: &ram::ProcessUse) -> MemoryApp {
        if self.programs.len() >= REMEMBER && !self.programs.contains_key(&program.exe) {
            self.programs.clear();
        }
        let (name, icon) = self
            .programs
            .entry(program.exe.clone())
            .or_insert_with(|| {
                let name = program_description(&program.exe).unwrap_or_else(|| file_name(&program.exe));
                let source = program.exe.to_string_lossy().into_owned();
                let icon = shell::icon_png(&[source], ICON_PX)
                    .map(|png| format!("data:image/png;base64,{}", crate::apps::base64(&png)));
                debug!(exe = %program.exe.display(), %name, icon = icon.is_some(), "widgets: a program read");
                (name, icon)
            })
            .clone();
        MemoryApp {
            name,
            icon,
            mb: mb(program.bytes),
        }
    }
}

/// "Code" for C:\...\Code.exe, when the program has no description.
fn file_name(exe: &std::path::Path) -> String {
    exe.file_stem().map_or_else(
        || exe.to_string_lossy().into_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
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
