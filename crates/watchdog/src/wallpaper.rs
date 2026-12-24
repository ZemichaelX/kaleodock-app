//! Puts the user's own wallpaper back after a dock that ended with a Scene's
//! up (`taskbar_guard::wallpaper` has the rules and the journal).
//!
//! In a process of its own, as Do Not Disturb is: Explorer answers these
//! calls, and while it hangs one can take as long as it likes. The taskbar
//! is back before this starts, and nothing waits for it but a while.

use std::os::windows::io::AsRawHandle;
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use taskbar_guard::settle::ShowRetry;
use taskbar_guard::wallpaper::windows::WindowsWalls;
use taskbar_guard::wallpaper::{Back, Keeper, journal_dir, owes};
use taskbar_guard::windows::app_is_running;
use taskbar_guard::windows::instance::{self, Claim};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::WaitForSingleObject;

use crate::WALLPAPER_RESTORE;
use crate::run::{ci_stall, log};

/// How long the put-back waits for one that is under way: a helper of an
/// earlier end, or the last call of a dock that is ending.
const TURN_WAIT: Duration = Duration::from_mins(2);

/// Has a helper put the wallpaper back, and waits for it at most `wait`. A
/// helper that takes longer is never stopped: it finishes on its own. With
/// nothing owed no helper starts.
pub fn ask(reason: &str, wait: Duration) {
    if !owes(&journal_dir()) {
        return;
    }
    let begun = Instant::now();
    let helper = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(WALLPAPER_RESTORE)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    let helper = match helper {
        Ok(helper) => helper,
        // The journal stays: the next start puts it back.
        Err(err) => {
            log(&format!("ERROR: {reason}; wallpaper: no helper: {err}"));
            return;
        }
    };
    let ms = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: the child's handle is open for as long as `helper` is.
    let ended = unsafe { WaitForSingleObject(HANDLE(helper.as_raw_handle()), ms) };
    if ended != WAIT_OBJECT_0 {
        log(&format!(
            "{reason}; wallpaper: still being put back in a helper after {} ms; it finishes \
             on its own, and the next start checks again",
            begun.elapsed().as_millis()
        ));
    }
}

/// The helper: tries for a minute, as Explorer may be restarting. A dock
/// that started meanwhile owns the wallpaper, and its own start puts back
/// what the ended one left; both take turns, so neither undoes the other.
pub fn put_back() -> ExitCode {
    // SAFETY: this thread's first COM call.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let begun = Instant::now();
    let mut retry = ShowRetry::default();
    loop {
        let err = match once() {
            Ok(done) => {
                log(&format!(
                    "wallpaper: {done} in {} ms",
                    begun.elapsed().as_millis()
                ));
                return ExitCode::SUCCESS;
            }
            Err(err) => err,
        };
        let Some(gap) = retry.next_gap() else {
            log(&format!(
                "ERROR: wallpaper: not back after {} s: {err}; its journal stays, and the next \
                 start tries again",
                begun.elapsed().as_secs()
            ));
            return ExitCode::FAILURE;
        };
        if retry.waited() == gap {
            log(&format!("wallpaper: not back yet: {err}; trying again"));
        }
        std::thread::sleep(gap);
    }
}

fn once() -> std::io::Result<&'static str> {
    // Held for this one try.
    let Claim::Owned(_turn) = instance::claim_wallpaper_turn(TURN_WAIT)? else {
        return Err(std::io::Error::other("another change of it is under way"));
    };
    if app_is_running() {
        return Ok("a dock started meanwhile; its start puts it back");
    }
    ci_stall("KALEO_CI_WALLPAPER_STALL");
    let back = Keeper::new(WindowsWalls::new()?, journal_dir()).put_back()?;
    Ok(match back {
        Back::Nothing => "nothing to put back",
        Back::Done => "the user's own is back",
        Back::Nearly(_) => "the user's own is back, as near as Windows lets",
        Back::Theirs => "the user picked another since; it stays",
        Back::Lost => "what the user had can't be read; what is up stays",
    })
}
