//! Runs a build in Command Prompt, out of sight, with everything it starts
//! in one job object: stopping it, or this app ending in any way, ends all
//! of it.

use std::collections::HashMap;
use std::io::Read;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use tracing::warn;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};
use windows::core::PCWSTR;

use super::builds::{Ended, Listener, Shell};

/// A job object that ends its processes when its last handle goes.
struct Job(OwnedHandle);

impl Job {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: no attributes and no name.
        let handle = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
        // SAFETY: just made, and owned by nothing else.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(handle.0) });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = u32::try_from(size_of_val(&limits)).unwrap_or(0);
        // SAFETY: `limits` is the struct this class takes, of that size.
        unsafe {
            SetInformationJobObject(
                job.handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            )?;
        }
        Ok(job)
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    fn hold(&self, child: &Child) -> windows::core::Result<()> {
        // SAFETY: both handles are open for as long as their owners live.
        unsafe { AssignProcessToJobObject(self.handle(), HANDLE(child.as_raw_handle())) }
    }

    fn end(&self) {
        // SAFETY: the handle is open for as long as `self` lives.
        if let Err(err) = unsafe { TerminateJobObject(self.handle(), 1) } {
            warn!(%err, "builds: a run didn't stop");
        }
    }
}

/// Windows' Command Prompt.
#[derive(Default)]
pub struct CommandPrompt {
    jobs: Mutex<Option<HashMap<u64, Arc<Job>>>>,
}

impl CommandPrompt {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            jobs: Mutex::new(None),
        }
    }

    fn jobs<T>(&self, act: impl FnOnce(&mut HashMap<u64, Arc<Job>>) -> T) -> T {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        act(jobs.get_or_insert_default())
    }
}

/// Windows' own, never one that lies in the project's folder.
fn cmd() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join(r"System32\cmd.exe")
}

impl Shell for CommandPrompt {
    fn run(&self, id: u64, folder: &Path, line: &str, reached: &mut dyn FnMut(usize)) -> Ended {
        let job = match Job::new() {
            Ok(job) => Arc::new(job),
            Err(err) => {
                warn!(%err, "builds: no job object");
                return Ended::NotStarted;
            }
        };
        self.jobs(|jobs| jobs.insert(id, Arc::clone(&job)));
        let ended = run(&job, folder, line, reached);
        self.jobs(|jobs| jobs.remove(&id));
        ended
    }

    fn stop(&self, id: u64) {
        if let Some(job) = self.jobs(|jobs| jobs.get(&id).cloned()) {
            job.end();
        }
    }
}

fn run(job: &Job, folder: &Path, line: &str, reached: &mut dyn FnMut(usize)) -> Ended {
    // /D: no AutoRun commands. /S with quotes around the line: Command
    // Prompt takes off just those two, and reads the rest as it was typed.
    // Below normal, so that the PC and the dock stay quick meanwhile.
    let started = Command::new(cmd())
        .raw_arg(format!("/D /S /C \"{line}\""))
        .current_dir(folder)
        .creation_flags(CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(err) => {
            warn!(%err, "builds: Command Prompt didn't start");
            return Ended::NotStarted;
        }
    };
    if let Err(err) = job.hold(&child) {
        // Without the job it couldn't be stopped: better not to run it.
        warn!(%err, "builds: not in its job");
        let _ = child.kill();
        let _ = child.wait();
        return Ended::NotStarted;
    }
    let Some(mut output) = child.stdout.take() else {
        job.end();
        return Ended::NotStarted;
    };
    std::thread::scope(|scope| {
        let waits = scope.spawn(|| {
            let code = child.wait().ok().and_then(|status| status.code());
            // What the command left running holds its output open.
            job.end();
            code
        });
        let mut listener = Listener::default();
        let mut piece = [0; 8 * 1024];
        while let Ok(count @ 1..) = output.read(&mut piece) {
            listener.hear(piece.get(..count).unwrap_or_default(), reached);
        }
        Ended::With(waits.join().ok().flatten().unwrap_or(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_line(line: &str) -> (Ended, Vec<usize>) {
        let mut heard = Vec::new();
        let ended = CommandPrompt::new().run(1, &std::env::temp_dir(), line, &mut |step| {
            heard.push(step);
        });
        (ended, heard)
    }

    #[test]
    fn says_how_a_line_ended_and_how_far_it_got() {
        let (ended, heard) =
            try_line("ver && echo kaleo-dock-step-1&& cd \"..\" && echo kaleo-dock-step-2&& ver");
        assert_eq!((ended, heard), (Ended::With(0), vec![1, 2]));
        let (ended, heard) = try_line(
            "ver && echo kaleo-dock-step-1&& cmd /C exit 3 && echo kaleo-dock-step-2&& ver",
        );
        assert_eq!((ended, heard), (Ended::With(3), vec![1]));
    }

    #[test]
    fn stops_all_of_a_run() {
        static PROMPT: CommandPrompt = CommandPrompt::new();
        let begun = std::time::Instant::now();
        let running = std::thread::spawn(|| {
            PROMPT.run(
                7,
                &std::env::temp_dir(),
                "echo kaleo-dock-step-1&& cmd /C ping -n 60 127.0.0.1",
                &mut |_| PROMPT.stop(7),
            )
        });
        assert_eq!(running.join().ok(), Some(Ended::With(1)));
        assert!(begun.elapsed().as_secs() < 30);
    }

    #[test]
    fn what_a_run_leaves_behind_does_not_hold_it_up() {
        let begun = std::time::Instant::now();
        let (ended, _) = try_line("start /B ping -n 60 127.0.0.1 && ver");
        assert_eq!(ended, Ended::With(0));
        assert!(begun.elapsed().as_secs() < 30);
    }
}
