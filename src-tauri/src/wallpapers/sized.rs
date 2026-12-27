//! Makes the copies in the size of the screens (KD-444,
//! `kaleo_core::wallpapers::copies`): quietly, a while after the start and
//! after a screen came, on a thread that ends with the last one. A download
//! gets its copy as it lands.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::wallpapers::back::{journal_dir, owes};
use kaleo_core::wallpapers::copies::Job;
use kaleo_core::win::wallpaper::Codecs;
use tracing::{info, warn};

use super::show;
use super::win::{reshape, run};
use crate::local::com::Com;

/// Whether the thread runs, and is to look once more.
static WORKS: Mutex<Option<bool>> = Mutex::new(None);

/// Makes what is missing, `after` a while: the start and a new screen have
/// more urgent things to do. Returns at once.
pub(super) fn make(after: Duration) {
    let mut works = WORKS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(again) = works.as_mut() {
        *again = true;
        return;
    }
    let started = std::thread::Builder::new()
        .name("wallpaper-copies".into())
        .spawn(move || {
            std::thread::sleep(after);
            in_background();
            let _com = Com::enter();
            tidy();
            while more() {
                all();
                show::larger_if_small();
            }
        });
    match started {
        Ok(_) => *works = Some(true),
        Err(err) => warn!(%err, "wallpapers: no copies in the size of the screens"),
    }
}

/// Whether to look once more; if not, the thread ends.
fn more() -> bool {
    let mut works = WORKS.lock().unwrap_or_else(PoisonError::into_inner);
    let again = works.as_mut().is_some_and(std::mem::take);
    if !again {
        *works = None;
    }
    again
}

/// What an earlier run left. Never while a Scene has the wallpaper: it may
/// be one of these.
fn tidy() {
    if !owes(&journal_dir())
        && let Some(run) = run().as_ref()
    {
        run.desk.copies.tidy();
    }
}

fn all() {
    let began = Instant::now();
    reshape();
    let (mut made, mut failed) = (0, 0);
    while let Some(job) = next() {
        if one(job) {
            made += 1;
        } else {
            failed += 1;
        }
    }
    if made + failed > 0 {
        info!(
            made,
            failed,
            ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
            "wallpapers: each has its copy in the size of the screens"
        );
    }
}

fn next() -> Option<Job> {
    run().as_ref()?.desk.next_copy()
}

/// The copy of a download that has just come, before it is shown.
pub(super) fn of_download(id: &str) {
    let job = run().as_ref().and_then(|run| run.desk.copy_of(id));
    if let Some(job) = job {
        let _com = Com::enter();
        one(job);
    }
}

fn one(job: Job) -> bool {
    let how = job.run(&mut Codecs);
    let made = how.is_ok();
    if let Err(failed) = &how {
        warn!(err = %failed.why, "wallpapers: no copy; the file itself is shown");
    }
    let kept = run().as_mut().map(|run| run.desk.copies.ended(how));
    if let Some(Err(err)) = kept {
        warn!(%err, "wallpapers: the copies are made again after a restart");
    }
    made
}

/// Neither the disk nor a core is taken from anything else.
fn in_background() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    };

    // SAFETY: a constant that stands for this thread.
    let this = unsafe { GetCurrentThread() };
    // SAFETY: changes this thread's own priority, and nothing else.
    let _ = unsafe { SetThreadPriority(this, THREAD_MODE_BACKGROUND_BEGIN) };
}
