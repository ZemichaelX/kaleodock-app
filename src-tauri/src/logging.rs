//! Local logs: `%LOCALAPPDATA%\KaleoDock\logs\kaleo.log`, 1 MB per file,
//! three old files kept. Nothing is ever sent anywhere.

use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use taskbar_guard::logfile::RotatingFile;
use tracing_subscriber::fmt::MakeWriter;

const MAX_BYTES: u64 = 1024 * 1024;
const KEEP: u32 = 3;

#[derive(Clone)]
struct SharedLog(Arc<Mutex<RotatingFile>>);

struct Guarded(Arc<Mutex<RotatingFile>>);

impl Write for Guarded {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // A poisoned lock still holds a usable file; keep logging.
        let mut file = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        file.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        let mut file = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        file.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedLog {
    type Writer = Guarded;
    fn make_writer(&'a self) -> Self::Writer {
        Guarded(Arc::clone(&self.0))
    }
}

/// Starts logging and returns the live log path, or `None` if the log file
/// can't be opened (the app runs without logs rather than not at all).
pub fn init() -> Option<PathBuf> {
    let dir = taskbar_guard::paths::logs_dir();
    let file = RotatingFile::open(&dir, "kaleo", MAX_BYTES, KEEP).ok()?;
    let path = file.current_path();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(SharedLog(Arc::new(Mutex::new(file))))
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber).ok()?;
    Some(path)
}
