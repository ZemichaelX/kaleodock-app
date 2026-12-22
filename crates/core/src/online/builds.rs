//! Build status: a build or test command the user picked for a project on
//! this PC. It runs only when the user presses Run, as a command typed in
//! Command Prompt would. Its output is never kept, shown or logged; only
//! how each run went is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tracing::warn;

use super::account::Clock;

/// The runs remembered for a project.
const RUNS: usize = 10;
/// The projects remembered; the one that ran longest ago goes first.
const PROJECTS: usize = 16;
/// The longest command Command Prompt takes, less room for the markers.
const LONGEST: usize = 4_000;

/// How a command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    With(i32),
    /// It couldn't be started.
    NotStarted,
}

/// What runs the commands: Windows in the app.
pub trait Shell: Send + Sync {
    /// Runs a line in a folder and waits for its end. `reached` hears each
    /// marker (`marker`) the line prints.
    fn run(&self, id: u64, folder: &Path, line: &str, reached: &mut dyn FnMut(usize)) -> Ended;
    /// Ends a run and everything it started.
    fn stop(&self, id: u64);
}

/// What a line prints between two steps, before the step's number.
pub const MARKER: &str = "kaleo-dock-step-";

/// A run that ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub number: u32,
    pub branch: Option<String>,
    /// ms since 1970.
    pub started: i64,
    pub took_ms: u32,
    pub passed: bool,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub command: String,
    /// `None` for one that hasn't ended.
    pub took_ms: Option<u32>,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Waiting,
    Running,
    Passed,
    Failed,
}

/// The last run that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    pub number: u32,
    pub at: i64,
}

/// A project as the widget shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// Whether its folder is there.
    pub found: bool,
    /// The run that is going on: its `took_ms` and `passed` mean nothing.
    pub running: Option<Run>,
    pub last: Option<Run>,
    /// Whether the last runs passed, oldest first.
    pub recent: Vec<bool>,
    pub failure: Option<Failure>,
}

/// What the user typed, as it can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Project { folder: String, command: String },
    NoFolder,
    NoCommand,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Project {
    folder: String,
    command: String,
    last: Run,
    recent: Vec<bool>,
    failure: Option<Failure>,
}

struct Going {
    id: u64,
    run: Run,
    stopped: bool,
}

type Key = (String, String);

#[derive(Default)]
struct Inner {
    /// Read from the file on first use; the latest run comes last.
    projects: Option<Vec<Project>>,
    going: HashMap<Key, Going>,
    ids: u64,
}

pub struct Builds {
    shell: &'static dyn Shell,
    clock: &'static dyn Clock,
    /// Where the runs are remembered.
    file: fn() -> PathBuf,
    /// Something in a `View` changed.
    changed: fn(),
    inner: Mutex<Option<Inner>>,
}

impl Builds {
    #[must_use]
    pub const fn new(
        shell: &'static dyn Shell,
        clock: &'static dyn Clock,
        file: fn() -> PathBuf,
        changed: fn(),
    ) -> Self {
        Self {
            shell,
            clock,
            file,
            changed,
            inner: Mutex::new(None),
        }
    }

    fn with<T>(&self, act: impl FnOnce(&mut Inner, &mut Vec<Project>) -> T) -> T {
        let mut guard: MutexGuard<'_, Option<Inner>> =
            self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let inner = guard.get_or_insert_default();
        let mut projects = inner.projects.take().unwrap_or_else(|| {
            std::fs::read(self.path())
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        });
        let done = act(inner, &mut projects);
        inner.projects = Some(projects);
        done
    }

    fn path(&self) -> PathBuf {
        (self.file)()
    }

    pub fn view(&self, folder: &str, command: &str) -> View {
        let found = Path::new(folder).is_dir();
        self.with(|inner, projects| {
            let project = projects
                .iter()
                .find(|project| project.folder == folder && project.command == command);
            View {
                found,
                running: inner
                    .going
                    .get(&(folder.to_owned(), command.to_owned()))
                    .map(|going| going.run.clone()),
                last: project.map(|project| project.last.clone()),
                recent: project.map_or_else(Vec::new, |project| project.recent.clone()),
                failure: project.and_then(|project| project.failure),
            }
        })
    }

    /// Runs the project's command and waits for its end: call it on a
    /// thread of its own. Does nothing while it is running already.
    pub fn run(&self, folder: &str, command: &str) {
        let key = (folder.to_owned(), command.to_owned());
        let steps = steps(command);
        let line = line(&steps);
        let started = self.clock.now_ms();
        let branch = branch(Path::new(folder));
        let id = self.with(|inner, projects| {
            if inner.going.contains_key(&key) {
                return None;
            }
            inner.ids += 1;
            let number = projects
                .iter()
                .find(|project| project.folder == folder && project.command == command)
                .map_or(1, |project| project.last.number.saturating_add(1));
            let run = Run {
                number,
                branch,
                started,
                took_ms: 0,
                passed: false,
                steps: steps
                    .iter()
                    .enumerate()
                    .map(|(at, step)| Step {
                        command: (*step).to_owned(),
                        took_ms: None,
                        state: if at == 0 {
                            State::Running
                        } else {
                            State::Waiting
                        },
                    })
                    .collect(),
            };
            inner.going.insert(
                key.clone(),
                Going {
                    id: inner.ids,
                    run,
                    stopped: false,
                },
            );
            Some(inner.ids)
        });
        let Some(id) = id else { return };
        (self.changed)();
        let mut begun = started;
        let mut at = 0;
        let ended = self.shell.run(id, Path::new(folder), &line, &mut |step| {
            // Only the next one: a command may print anything.
            if step != at + 1 || step >= steps.len() {
                return;
            }
            let now = self.clock.now_ms();
            self.with(|inner, _| {
                if let Some(going) = inner.going.get_mut(&key) {
                    end_step(&mut going.run, at, State::Passed, now - begun);
                    if let Some(next) = going.run.steps.get_mut(step) {
                        next.state = State::Running;
                    }
                }
            });
            begun = now;
            at = step;
            (self.changed)();
        });
        let now = self.clock.now_ms();
        let saved = self.with(|inner, projects| {
            let Going {
                mut run, stopped, ..
            } = inner.going.remove(&key)?;
            let Ended::With(code) = ended else {
                return None;
            };
            // One the user stopped says nothing about the project.
            if stopped {
                return None;
            }
            run.passed = code == 0 && at + 1 == steps.len();
            run.took_ms = short(now - started);
            let state = if run.passed {
                State::Passed
            } else {
                State::Failed
            };
            end_step(&mut run, at, state, now - begun);
            remember(projects, key.clone(), run, now);
            serde_json::to_vec(projects).ok()
        });
        if let Some(bytes) = saved {
            self.save(&bytes);
        }
        (self.changed)();
    }

    fn save(&self, bytes: &[u8]) {
        let path = self.path();
        // Beside it first, so that a crash never leaves half a file.
        let beside = path.with_extension("new");
        let saved = std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, &path));
        if let Err(err) = saved {
            warn!(%err, "builds: runs not saved");
        }
    }

    /// Stops the project's run, which then doesn't count.
    pub fn stop(&self, folder: &str, command: &str) {
        let id = self.with(|inner, _| {
            let going = inner
                .going
                .get_mut(&(folder.to_owned(), command.to_owned()))?;
            going.stopped = true;
            Some(going.id)
        });
        if let Some(id) = id {
            self.shell.stop(id);
        }
    }
}

fn short(ms: i64) -> u32 {
    u32::try_from(ms.max(0)).unwrap_or(u32::MAX)
}

fn end_step(run: &mut Run, at: usize, state: State, ms: i64) {
    if let Some(step) = run.steps.get_mut(at) {
        step.state = state;
        step.took_ms = Some(short(ms));
    }
}

fn remember(projects: &mut Vec<Project>, (folder, command): Key, run: Run, now: i64) {
    let before = projects
        .iter()
        .position(|project| project.folder == folder && project.command == command)
        .map(|at| projects.remove(at));
    let (mut recent, failure) = before.map_or((Vec::new(), None), |old| (old.recent, old.failure));
    recent.push(run.passed);
    let over = recent.len().saturating_sub(RUNS);
    recent.drain(..over);
    let failure = if run.passed {
        failure
    } else {
        Some(Failure {
            number: run.number,
            at: now,
        })
    };
    projects.push(Project {
        folder,
        command,
        last: run,
        recent,
        failure,
    });
    let over = projects.len().saturating_sub(PROJECTS);
    projects.drain(..over);
}

/// What the user typed: the folder of a project, with the quotes of "Copy
/// as path" or without, and its command.
#[must_use]
pub fn find(folder: &str, command: &str) -> Found {
    let folder = folder.trim().trim_matches('"').trim();
    let path = Path::new(folder);
    // Command Prompt can't work in a folder on another PC.
    if folder.starts_with(r"\\") || !path.is_absolute() || !path.is_dir() {
        return Found::NoFolder;
    }
    let command = command.trim();
    if command.is_empty() || command.len() > LONGEST || command.contains(['\r', '\n', '\0']) {
        return Found::NoCommand;
    }
    Found::Project {
        folder: folder.to_owned(),
        command: command.to_owned(),
    }
}

/// The steps of a command: what stands between its `&&`. A command joined
/// in any other way is one step, as its parts can't be told apart.
fn steps(command: &str) -> Vec<&str> {
    let whole = vec![command.trim()];
    let mut parts = Vec::new();
    let mut from = 0;
    let (mut quoted, mut depth) = (false, 0_u32);
    let mut chars = command.char_indices().peekable();
    while let Some((at, char)) = chars.next() {
        match char {
            '"' => quoted = !quoted,
            _ if quoted => {}
            // The next one is only a letter.
            '^' => {
                chars.next();
            }
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '&' if depth == 0 => {
                if chars.next_if(|(_, next)| *next == '&').is_none() {
                    return whole;
                }
                parts.push(command.get(from..at).unwrap_or("").trim());
                from = at + 2;
            }
            // A pipe is part of a step, "or" is not.
            '|' if depth == 0 && chars.next_if(|(_, next)| *next == '|').is_some() => {
                return whole;
            }
            _ => {}
        }
    }
    parts.push(command.get(from..).unwrap_or("").trim());
    if quoted || depth > 0 || parts.iter().any(|part| part.is_empty()) {
        return whole;
    }
    parts
}

/// The steps as one line that says where it is between them. One line, so
/// that `cd` and `set` hold for the steps after them.
fn line(steps: &[&str]) -> String {
    let mut line = String::new();
    for (at, step) in steps.iter().enumerate() {
        if at > 0 {
            line.push_str(" && echo ");
            line.push_str(MARKER);
            line.push_str(&at.to_string());
            line.push_str("&& ");
        }
        line.push_str(step);
    }
    line
}

/// Finds the markers in what a run prints, and keeps nothing else of it.
#[derive(Default)]
pub struct Listener {
    /// The start of the line so far, as long as a marker can be.
    line: Vec<u8>,
}

impl Listener {
    pub fn hear(&mut self, bytes: &[u8], reached: &mut dyn FnMut(usize)) {
        for byte in bytes {
            if matches!(byte, b'\r' | b'\n') {
                let step = std::str::from_utf8(&self.line)
                    .ok()
                    .and_then(|line| line.trim_end().strip_prefix(MARKER))
                    .and_then(|number| number.parse().ok());
                if let Some(step) = step {
                    reached(step);
                }
                self.line.clear();
            } else if self.line.len() < MARKER.len() + 8 {
                self.line.push(*byte);
            }
        }
    }
}

/// The branch the project's Git repository is on, or the start of the
/// commit when it is on none.
fn branch(folder: &Path) -> Option<String> {
    let git = folder
        .ancestors()
        .map(|parent| parent.join(".git"))
        .find(|git| git.exists())?;
    let git = if git.is_file() {
        // A worktree or a submodule says where its own is.
        let there = std::fs::read_to_string(&git).ok()?;
        git.parent()?
            .join(there.trim().strip_prefix("gitdir:")?.trim())
    } else {
        git
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let name = match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => branch.to_owned(),
        None => head.chars().take(7).collect(),
    };
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

    use super::*;

    #[test]
    fn a_command_has_the_steps_between_its_ands() {
        for (command, parts) in [
            ("pnpm test", vec!["pnpm test"]),
            (
                "pnpm i && pnpm lint&&pnpm test",
                vec!["pnpm i", "pnpm lint", "pnpm test"],
            ),
            (r#"echo "a && b" && c"#, vec![r#"echo "a && b""#, "c"]),
            ("(a && b) && c", vec!["(a && b)", "c"]),
            ("a | b && c", vec!["a | b", "c"]),
            ("a ^&^& b && c", vec!["a ^&^& b", "c"]),
            // These can't be told apart.
            ("a && b || c", vec!["a && b || c"]),
            ("a & b && c", vec!["a & b && c"]),
            ("a && ", vec!["a &&"]),
            (r#"a && "b"#, vec![r#"a && "b"#]),
        ] {
            assert_eq!(steps(command), parts, "{command}");
        }
        assert_eq!(
            line(&["a", "b", "c"]),
            "a && echo kaleo-dock-step-1&& b && echo kaleo-dock-step-2&& c"
        );
    }

    #[test]
    fn hears_markers_in_whatever_pieces_they_come() {
        let mut heard = Vec::new();
        let mut listener = Listener::default();
        for piece in [
            "building\r\nkaleo-dock",
            "-step-1\r\n",
            "it says kaleo-dock-step-9\n",
            "kaleo-dock-step-x\n\u{1b}[32m",
            "\nkaleo-dock-step-2\r\n",
        ] {
            listener.hear(piece.as_bytes(), &mut |step| heard.push(step));
        }
        listener.hear(&vec![b'x'; 100_000], &mut |_| {});
        assert_eq!(heard, [1, 2]);
        assert!(listener.line.len() < 40);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kaleo-builds-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn reads_the_branch_from_a_folder_inside_the_repository() {
        let dir = scratch("branch");
        let inside = dir.join("apps/web");
        let _ = std::fs::create_dir_all(&inside);
        let _ = std::fs::create_dir_all(dir.join(".git/worktrees/w"));
        let _ = std::fs::write(dir.join(".git/HEAD"), "ref: refs/heads/feat/search\n");
        assert_eq!(branch(&inside).as_deref(), Some("feat/search"));
        let _ = std::fs::write(
            dir.join(".git/worktrees/w/HEAD"),
            "4f2a91c0aa11bb22cc33dd44ee55ff6677889900\n",
        );
        let _ = std::fs::write(inside.join(".git"), "gitdir: ../../.git/worktrees/w\n");
        assert_eq!(branch(&inside).as_deref(), Some("4f2a91c"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn takes_a_pasted_path_and_a_one_line_command() {
        let dir = scratch("find");
        let folder = dir.to_string_lossy().into_owned();
        assert_eq!(
            find(&format!(" \"{folder}\" "), " pnpm test "),
            Found::Project {
                folder: folder.clone(),
                command: "pnpm test".into()
            }
        );
        assert_eq!(find("fieldnote-web", "pnpm test"), Found::NoFolder);
        assert_eq!(find(r"\\server\share", "pnpm test"), Found::NoFolder);
        assert_eq!(find(&folder, "  "), Found::NoCommand);
        assert_eq!(find(&folder, "a\nb"), Found::NoCommand);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reaches every step and ends as told; each step takes 1.5 seconds.
    struct Fake {
        now: AtomicI64,
        /// How many markers come before the end.
        reach: AtomicU32,
        code: AtomicU32,
        stopped: AtomicU32,
    }

    impl Fake {
        const fn new() -> Self {
            Self {
                now: AtomicI64::new(1_000),
                reach: AtomicU32::new(1),
                code: AtomicU32::new(0),
                stopped: AtomicU32::new(0),
            }
        }
    }

    impl Shell for Fake {
        fn run(&self, _: u64, folder: &Path, _: &str, reached: &mut dyn FnMut(usize)) -> Ended {
            if !folder.is_dir() {
                return Ended::NotStarted;
            }
            for step in 1..=self.reach.load(Ordering::SeqCst) {
                self.now.fetch_add(1_500, Ordering::SeqCst);
                reached(step as usize);
                // Printed twice: it counts once.
                reached(step as usize);
            }
            self.now.fetch_add(1_500, Ordering::SeqCst);
            Ended::With(i32::try_from(self.code.load(Ordering::SeqCst)).unwrap_or(1))
        }
        fn stop(&self, _: u64) {
            self.stopped.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Clock for Fake {
        fn now_ms(&self) -> i64 {
            self.now.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _: i64) {}
    }

    const COMMAND: &str = "pnpm lint && pnpm test";

    #[test]
    fn counts_runs_times_steps_and_remembers_them() {
        static FAKE: Fake = Fake::new();
        fn file() -> PathBuf {
            std::env::temp_dir().join(format!("kaleo-builds-{}.json", std::process::id()))
        }
        let _ = std::fs::remove_file(file());
        let dir = scratch("runs");
        let folder = dir.to_string_lossy().into_owned();
        let builds = Builds::new(&FAKE, &FAKE, file, || {});
        let none = builds.view(&folder, COMMAND);
        assert!(none.found && none.last.is_none() && none.running.is_none());

        builds.run(&folder, COMMAND);
        let view = builds.view(&folder, COMMAND);
        let last = view.last.clone();
        assert_eq!(
            last.as_ref().map(|r| (r.number, r.took_ms, r.passed)),
            Some((1, 3_000, true))
        );
        assert!(last.is_some_and(|run| {
            run.steps
                .iter()
                .all(|step| step.state == State::Passed && step.took_ms == Some(1_500))
        }));

        // Lint fails: test never ran.
        FAKE.reach.store(0, Ordering::SeqCst);
        FAKE.code.store(2, Ordering::SeqCst);
        builds.run(&folder, COMMAND);
        let view = builds.view(&folder, COMMAND);
        assert_eq!(view.recent, [true, false]);
        assert_eq!(view.failure.map(|failure| failure.number), Some(2));
        let states: Vec<State> = view
            .last
            .iter()
            .flat_map(|run| run.steps.iter().map(|step| step.state))
            .collect();
        assert_eq!(states, [State::Failed, State::Waiting]);

        // A batch file that fails and says it didn't still didn't get there.
        FAKE.code.store(0, Ordering::SeqCst);
        builds.run(&folder, COMMAND);
        assert_eq!(builds.view(&folder, COMMAND).recent, [true, false, false]);

        FAKE.reach.store(1, Ordering::SeqCst);
        for _ in 0..RUNS {
            builds.run(&folder, COMMAND);
        }
        // The app starts again.
        let again = Builds::new(&FAKE, &FAKE, file, || {});
        let view = again.view(&folder, COMMAND);
        assert_eq!(view.recent, [true; RUNS]);
        assert_eq!(view.last.map(|run| run.number), Some(13));
        assert_eq!(view.failure.map(|failure| failure.number), Some(3));
        // Another command is another project.
        assert!(again.view(&folder, "cargo test").last.is_none());

        let _ = std::fs::remove_dir_all(&dir);
        again.run(&folder, COMMAND);
        let gone = again.view(&folder, COMMAND);
        assert!(!gone.found && gone.running.is_none());
        assert_eq!(gone.last.map(|run| run.number), Some(13));
        let _ = std::fs::remove_file(file());
    }

    #[test]
    fn a_run_that_was_stopped_does_not_count() {
        static BUILDS: Builds = Builds::new(&Stopper, &Stopper, nowhere, || {});
        struct Stopper;
        fn nowhere() -> PathBuf {
            std::env::temp_dir().join("kaleo-builds-none/none.json")
        }
        impl Shell for Stopper {
            fn run(&self, _: u64, folder: &Path, line: &str, _: &mut dyn FnMut(usize)) -> Ended {
                let folder = folder.to_string_lossy();
                // A second press while it runs does nothing.
                BUILDS.run(&folder, line);
                assert!(BUILDS.view(&folder, line).running.is_some());
                BUILDS.stop(&folder, line);
                Ended::With(1)
            }
            fn stop(&self, id: u64) {
                assert_eq!(id, 1);
            }
        }
        impl Clock for Stopper {
            fn now_ms(&self) -> i64 {
                0
            }
            fn sleep_ms(&self, _: i64) {}
        }
        BUILDS.run("/", "pnpm test");
        let view = BUILDS.view("/", "pnpm test");
        assert_eq!((view.running, view.last), (None, None));
    }

    #[test]
    fn remembers_so_many_projects() {
        let run = Run {
            number: 1,
            branch: None,
            started: 0,
            took_ms: 1,
            passed: true,
            steps: Vec::new(),
        };
        let mut projects = Vec::new();
        for at in 0..PROJECTS + 2 {
            remember(&mut projects, (at.to_string(), "x".into()), run.clone(), 0);
        }
        assert_eq!(projects.len(), PROJECTS);
        assert_eq!(projects.first().map(|p| p.folder.as_str()), Some("2"));
    }
}
