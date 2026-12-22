//! Local logs: `%LOCALAPPDATA%\KaleoDock\logs\kaleo.log`, 1 MB per file,
//! three old files kept. Nothing is ever sent anywhere. One thread, `log`,
//! writes them; the others only queue their lines (see [`Queued`]).

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::time::{Duration, Instant};

use taskbar_guard::logfile::RotatingFile;
use tracing_subscriber::fmt::MakeWriter;

const MAX_BYTES: u64 = 1024 * 1024;
const KEEP: u32 = 3;
/// Lines waiting for the disk, at most. A full queue drops lines (and says
/// how many) rather than make a thread wait.
const QUEUE_LINES: usize = 4096;

/// A line for the log thread, or a request to say when all before it are
/// on disk.
enum Item {
    Line(Vec<u8>),
    Flush(SyncSender<()>),
}

static QUEUE: OnceLock<SyncSender<Item>> = OnceLock::new();
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// Every thread's log lines go to one queue, and the `log` thread writes
/// them. A thread that logs never waits for the disk: a write can stall
/// (a slow disk, a scanner opening the file, a rotation), and the UI thread
/// logs too (a 0.8 s stall on CI was the UI thread waiting for the file's
/// lock while another thread wrote).
struct Queued;

impl Write for Queued {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(queue) = QUEUE.get()
            && let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) =
                queue.try_send(Item::Line(buf.to_vec()))
        {
            DROPPED.fetch_add(1, Ordering::Relaxed);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct ToQueue;

impl MakeWriter<'_> for ToQueue {
    type Writer = Queued;
    fn make_writer(&self) -> Self::Writer {
        Queued
    }
}

/// The `log` thread: writes each line as it comes, first noting any that a
/// full queue dropped.
fn write_lines(mut file: RotatingFile, lines: &Receiver<Item>) {
    for item in lines {
        match item {
            Item::Line(line) => {
                let dropped = DROPPED.swap(0, Ordering::Relaxed);
                if dropped > 0 {
                    let _ = writeln!(file, "{dropped} log lines dropped: the disk was too slow");
                }
                let _ = file.write_all(&line);
            }
            Item::Flush(done) => {
                let _ = file.flush();
                let _ = done.send(());
            }
        }
    }
}

/// Waits, at most `within`, for every line logged so far to be written.
/// For each way the process ends on purpose (a panic too), so its last
/// lines are in the file.
pub fn flush(within: Duration) {
    let Some(queue) = QUEUE.get() else {
        return;
    };
    let until = Instant::now() + within;
    let (done, written) = mpsc::sync_channel(1);
    let mut request = Item::Flush(done);
    loop {
        match queue.try_send(request) {
            Ok(()) => break,
            Err(TrySendError::Full(back)) if Instant::now() < until => {
                request = back;
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return,
        }
    }
    let _ = written.recv_timeout(until.saturating_duration_since(Instant::now()));
}

/// The measurement build also logs debug lines (every hover's first-frame
/// time, memory target switches) for CI to read.
#[cfg(feature = "bench")]
const LEVEL: tracing::Level = tracing::Level::DEBUG;
#[cfg(not(feature = "bench"))]
const LEVEL: tracing::Level = tracing::Level::INFO;

/// `KALEO_LOG=debug` in the environment adds the debug lines to any build,
/// for a closer look at a problem (CI's apps job sets it).
fn level() -> tracing::Level {
    if std::env::var_os("KALEO_LOG").is_some_and(|value| value.eq_ignore_ascii_case("debug")) {
        tracing::Level::DEBUG
    } else {
        LEVEL
    }
}

/// Starts logging and returns the live log path, or `None` if the log file
/// can't be opened (the app runs without logs rather than not at all).
pub fn init() -> Option<PathBuf> {
    let dir = taskbar_guard::paths::logs_dir();
    let file = RotatingFile::open(&dir, "kaleo", MAX_BYTES, KEEP).ok()?;
    let path = file.current_path();
    let (queue, lines) = mpsc::sync_channel(QUEUE_LINES);
    std::thread::Builder::new()
        .name("log".into())
        .spawn(move || write_lines(file, &lines))
        .ok()?;
    QUEUE.set(queue).ok()?;
    let subscriber = tracing_subscriber::fmt()
        .with_writer(ToQueue)
        .with_ansi(false)
        .with_target(false)
        .with_max_level(level())
        .finish();
    tracing::subscriber::set_global_default(subscriber).ok()?;
    Some(path)
}
