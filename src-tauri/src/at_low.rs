//! What Kaleo's processes hold while nobody uses it, in two lines of the
//! log (KD-406). Going to WebView2's Low memory target gives memory back
//! once; what the pages do on their own afterwards, such as a clock that
//! ticks, brings some of it in again, and nothing said how much.
//!
//! - [`SETTLE`] after Low: what is left in memory, by process.
//! - At the next use: the same again, and how long it was left alone.
//!
//! No timer runs between the two, so it costs nothing at rest: one look at
//! the processes' names after each Low, and one read of their counters when
//! somebody comes back, on a thread of its own so no frame waits for it.
//! Roles and numbers only (`kaleo_core::own_memory`).

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::own_memory::{Holds, Role, memory, say};
use kaleo_core::win::processes::{holds, own};
use tauri::{AppHandle, Manager, Runtime};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_KIND as Kind, COREWEBVIEW2_PROCESS_KIND_BROWSER,
    COREWEBVIEW2_PROCESS_KIND_GPU, COREWEBVIEW2_PROCESS_KIND_RENDERER,
    COREWEBVIEW2_PROCESS_KIND_UTILITY,
};

/// Windows needs a moment to take back what the web views let go.
const SETTLE: Duration = Duration::from_secs(5);

/// One of Kaleo's processes: its number, when it started and its role.
type Process = (u32, u64, Role);

/// This stretch at Low.
#[derive(Default)]
struct Stretch {
    /// Counts the stretches, so the wait of one that is over does nothing.
    round: u64,
    /// The first reading, once it is taken, with when Low began.
    first: Option<(Instant, Vec<Process>, u64)>,
}

static NOW: Mutex<Stretch> = Mutex::new(Stretch {
    round: 0,
    first: None,
});

fn now() -> MutexGuard<'static, Stretch> {
    NOW.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every web view has just gone to Low. Main thread.
pub fn begun<R: Runtime>(app: &AppHandle<R>) {
    let since = Instant::now();
    let round = {
        let mut now = now();
        now.round += 1;
        now.first = None;
        now.round
    };
    let Some(dock) = app.get_webview_window(crate::DOCK_LABEL) else {
        return;
    };
    let _ = dock.with_webview(move |webview| {
        let kinds = crate::page_crash::environment_of(&webview.controller())
            .and_then(|environment| crate::page_crash::process_kinds(&environment))
            .unwrap_or_default();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SETTLE).await;
            if now().round == round {
                drop(tauri::async_runtime::spawn_blocking(move || {
                    first(round, since, &kinds);
                }));
            }
        });
    });
}

/// Somebody uses Kaleo again: how much came back meanwhile. Any thread.
pub fn over() {
    let first = {
        let mut now = now();
        now.round += 1;
        now.first.take()
    };
    if let Some((since, processes, then)) = first {
        let alone = since.elapsed().as_secs();
        drop(tauri::async_runtime::spawn_blocking(move || {
            again(alone, &processes, then);
        }));
    }
}

fn first(round: u64, since: Instant, kinds: &[(u32, Kind)]) {
    let processes: Vec<Process> = own()
        .into_iter()
        .map(|(pid, started, known)| {
            let role = known.unwrap_or_else(|| role(pid, kinds));
            (pid, started, role)
        })
        .collect();
    let read = read(&processes);
    if read.is_empty() {
        tracing::debug!("memory: this Windows doesn't say what a process holds");
        return;
    }
    {
        let mut now = now();
        if now.round != round {
            return;
        }
        now.first = Some((since, processes, memory(&read)));
    }
    tracing::info!("memory: {} s after Low, {}", SETTLE.as_secs(), say(&read));
}

fn again(alone: u64, processes: &[Process], then: u64) {
    let read = read(processes);
    let ended = processes.len() - read.len();
    let change = i128::from(memory(&read)) - i128::from(then);
    tracing::info!(
        change_kb = change / 1024,
        ended,
        "memory: used again {alone} s after Low, {}",
        say(&read)
    );
}

fn read(processes: &[Process]) -> Vec<(Role, Holds)> {
    processes
        .iter()
        .filter_map(|&(pid, started, role)| Some((role, holds(pid, started)?)))
        .collect()
}

/// The role of a `WebView2` process. Its crash handler is the one it
/// doesn't list.
fn role(pid: u32, kinds: &[(u32, Kind)]) -> Role {
    match kinds.iter().find(|&&(its, _)| its == pid) {
        Some(&(_, COREWEBVIEW2_PROCESS_KIND_BROWSER)) => Role::Browser,
        Some(&(_, COREWEBVIEW2_PROCESS_KIND_GPU)) => Role::Gpu,
        Some(&(_, COREWEBVIEW2_PROCESS_KIND_RENDERER)) => Role::Renderer,
        Some(&(_, COREWEBVIEW2_PROCESS_KIND_UTILITY)) => Role::Utility,
        _ => Role::Other,
    }
}
