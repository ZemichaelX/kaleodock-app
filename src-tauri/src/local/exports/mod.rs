//! Export progress: the files that an app is writing in the folders the
//! user picked (owner, 2026-12-22, docs/decisions.md). Windows lets nobody
//! read how far another app is, so there is a size and a speed, and no
//! percentage.
//!
//! While a widget is out one thread waits for Windows to name a file that
//! changed. It sleeps until then. A file that grows is looked at once a
//! second, a paused one every three seconds, and nothing else is.
//!
//! The list is in memory only and goes with the last widget; the folders
//! are in `exports.json`. Names of files, folders and apps are on the
//! screen only: none is ever logged.

#[cfg(windows)]
mod busy;
mod tracker;
#[cfg(windows)]
mod watch;

use std::path::{Path, PathBuf};

#[cfg(windows)]
pub use tracker::{Shown, State};

/// More would be a search, not a folder to export to.
pub const MOST: usize = 8;

/// A folder that is watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    pub path: PathBuf,
    /// It isn't there: moved, deleted, or on a drive that is away.
    pub gone: bool,
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// `folders` with `new` at the end, unless it is there or they are full.
fn joined(mut folders: Vec<PathBuf>, new: PathBuf) -> Vec<PathBuf> {
    if folders.len() < MOST && new.is_absolute() && !folders.iter().any(|one| same(one, &new)) {
        folders.push(new);
    }
    folders
}

#[cfg(windows)]
pub use run::{add_folder, dismiss, folders, read, remove_folder, show, wanted};

#[cfg(windows)]
mod run {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    use kaleo_core::win::apps::shell;
    use tauri::AppHandle;
    use tracing::{debug, info, warn};
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Videos};

    use super::tracker::{Change, Eyes, Shown, Tracker};
    use super::watch::{Folder, Signal, Woken, wait};
    use super::{Watched, busy, joined, same};
    use crate::local::com::Com;
    use crate::local::{files, ring};

    /// A file written this shortly before it was looked for may still be.
    const JUST: i64 = 10_000;

    /// What the page sees and the thread works on.
    #[derive(Default)]
    struct Board {
        tracker: Tracker,
        folders: Vec<PathBuf>,
        gone: Vec<PathBuf>,
        /// Ends the thread it belongs to when it isn't its signal any more.
        signal: Option<Arc<Signal>>,
    }

    static BOARD: Mutex<Option<Board>> = Mutex::new(None);

    fn board() -> MutexGuard<'static, Option<Board>> {
        BOARD.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file() -> PathBuf {
        taskbar_guard::paths::data_dir().join("exports.json")
    }

    /// Those the user picked; Videos and Desktop until they did.
    fn saved() -> Vec<PathBuf> {
        std::fs::read(file())
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_else(|| {
                [FOLDERID_Videos, FOLDERID_Desktop]
                    .iter()
                    .filter_map(files::known)
                    .collect()
            })
    }

    fn save(folders: &[PathBuf]) {
        // Beside the file and then in its place: a crash leaves the old one.
        let beside = file().with_extension("json.new");
        let saved = serde_json::to_vec(folders)
            .map_err(std::io::Error::other)
            .and_then(|text| std::fs::write(&beside, text))
            .and_then(|()| std::fs::rename(&beside, file()));
        if let Err(err) = saved {
            warn!(%err, "export progress: the folders were not saved");
        }
    }

    /// Whether a widget is out. Without one nothing is watched and nothing
    /// is kept but the folders.
    pub fn wanted(app: &AppHandle, yes: bool) {
        let mut board = board();
        if board.is_some() == yes {
            return;
        }
        if let Some(signal) = board.take().and_then(|board| board.signal) {
            signal.set();
            return;
        }
        let signal = match Signal::new() {
            Ok(signal) => Arc::new(signal),
            Err(err) => {
                warn!(%err, "export progress: no signal");
                return;
            }
        };
        *board = Some(Board {
            folders: saved(),
            signal: Some(Arc::clone(&signal)),
            ..Board::default()
        });
        drop(board);
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name("exports".into())
            .spawn(move || run(&signal, || crate::ipc::exports_changed(&app)));
        if let Err(err) = spawned {
            warn!(%err, "export progress: no thread");
        }
    }

    /// Works on the board while it is this thread's.
    fn mine<T>(signal: &Arc<Signal>, work: impl FnOnce(&mut Board) -> T) -> Option<T> {
        let mut board = board();
        board
            .as_mut()
            .filter(|board| {
                board
                    .signal
                    .as_ref()
                    .is_some_and(|own| Arc::ptr_eq(own, signal))
            })
            .map(work)
    }

    fn run(signal: &Arc<Signal>, tell: impl Fn()) {
        info!("export progress: on");
        let mut open: Vec<Folder> = Vec::new();
        let mut last = None;
        let mut woken = Woken::Signal;
        loop {
            let next = mine(signal, |board| {
                if woken == Woken::Signal {
                    follow(board, &mut open);
                }
                turn(
                    &mut board.tracker,
                    &mut open,
                    &woken,
                    &busy::Windows,
                    ring::now(),
                );
                board.gone = board
                    .folders
                    .iter()
                    .filter(|path| !open.iter().any(|folder| same(&folder.path, path)))
                    .cloned()
                    .collect();
                let seen = Some((
                    board.tracker.shown(),
                    board.folders.clone(),
                    board.gone.clone(),
                ));
                let news = seen != last;
                last = seen;
                (news, board.tracker.next_due())
            });
            let Some((news, due)) = next else { break };
            if news {
                tell();
            }
            let time =
                due.map(|due| Duration::from_millis(u64::try_from(due - ring::now()).unwrap_or(0)));
            woken = match wait(signal, &open, time) {
                Ok(woken) => woken,
                Err(err) => {
                    warn!(%err, "export progress: can't wait");
                    break;
                }
            };
        }
        info!("export progress: off");
    }

    /// Watches the board's folders, and no others.
    fn follow(board: &mut Board, open: &mut Vec<Folder>) {
        open.retain(|folder| {
            let stays = board.folders.iter().any(|path| same(path, &folder.path));
            if !stays {
                board.tracker.forget_folder(&folder.path);
            }
            stays
        });
        for path in &board.folders {
            if open.iter().any(|folder| same(&folder.path, path)) {
                continue;
            }
            match Folder::open(path) {
                Ok(folder) => {
                    just_written(
                        &mut board.tracker,
                        &folder.path,
                        &busy::Windows,
                        ring::now(),
                    );
                    open.push(folder);
                }
                // The error says why, never which folder.
                Err(err) => debug!(%err, "export progress: a folder isn't there"),
            }
        }
    }

    /// Takes in what woke the thread, and looks at the files whose turn it
    /// is.
    pub(super) fn turn(
        tracker: &mut Tracker,
        open: &mut Vec<Folder>,
        woken: &Woken,
        eyes: &impl Eyes,
        now: i64,
    ) {
        if let Woken::Folder(place) = *woken
            && let Some(folder) = open.get_mut(place)
        {
            match folder.take() {
                Ok(Some(changes)) => {
                    for change in changes {
                        tracker.heard(change, now, eyes);
                    }
                }
                Ok(None) => just_written(tracker, &folder.path, eyes, now),
                Err(err) => {
                    debug!(%err, "export progress: a folder went away");
                    tracker.forget_folder(&folder.path);
                    drop(open.remove(place));
                }
            }
        }
        tracker.look(now, eyes);
    }

    /// The files that were written until just now: at the start, and when
    /// Windows had more to tell than there was room for.
    fn just_written(tracker: &mut Tracker, folder: &Path, eyes: &impl Eyes, now: i64) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if eyes
                .stat(&path)
                .is_some_and(|stat| now - stat.written < JUST)
            {
                tracker.heard(Change::Written(path), now, eyes);
            }
        }
    }

    pub fn read() -> Vec<Shown> {
        board()
            .as_ref()
            .map(|board| board.tracker.shown())
            .unwrap_or_default()
    }

    /// Asked when somebody looks at the list: one that was away is looked for
    /// again. The page is told only if that changed something.
    pub fn folders() -> Vec<Watched> {
        board().as_ref().map_or_else(Vec::new, |board| {
            if let Some(signal) = board.signal.as_ref().filter(|_| !board.gone.is_empty()) {
                signal.set();
            }
            board
                .folders
                .iter()
                .map(|path| Watched {
                    path: path.clone(),
                    gone: board.gone.contains(path),
                })
                .collect()
        })
    }

    /// The folders are looked for again: one may be back.
    fn change(change: impl FnOnce(Vec<PathBuf>) -> Vec<PathBuf>) {
        let mut board = board();
        let Some(board) = board.as_mut() else { return };
        let before = board.folders.clone();
        board.folders = change(std::mem::take(&mut board.folders));
        if board.folders != before {
            save(&board.folders);
        }
        if let Some(signal) = &board.signal {
            signal.set();
        }
    }

    /// Lets the user pick one more in Windows' own dialog.
    pub fn add_folder() {
        let _com = Com::enter();
        match files::pick_folder("Watch a folder", "Watch") {
            Ok(Some(path)) => change(|folders| joined(folders, path)),
            Ok(None) => {}
            // Cancel is an error to Windows.
            Err(err) => debug!(%err, "export progress: no folder picked"),
        }
    }

    pub fn remove_folder(path: &Path) {
        change(|mut folders| {
            folders.retain(|one| !same(one, path));
            folders
        });
    }

    /// Shows a file selected in its folder; without one, the first folder.
    pub fn show(id: Option<u32>) {
        let place = board().as_ref().and_then(|board| match id {
            Some(id) => board.tracker.path(id),
            None => board
                .folders
                .iter()
                .find(|path| !board.gone.contains(path))
                .cloned(),
        });
        let Some(place) = place else { return };
        let _com = Com::enter();
        let shown = if id.is_some() {
            shell::show_in_folder(&place)
        } else {
            shell::open(&place.to_string_lossy(), None, false)
        };
        if let Err(err) = shown {
            warn!(%err, "export progress: the folder didn't open");
        }
    }

    pub fn dismiss(id: u32) {
        let mut board = board();
        let Some(board) = board.as_mut() else { return };
        board.tracker.dismiss(id);
        // The thread tells the pages.
        if let Some(signal) = &board.signal {
            signal.set();
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_watched_once_and_there_is_an_end() {
        let list = joined(vec!["C:\\Videos".into()], "c:\\videos".into());
        assert_eq!(list.len(), 1);
        assert_eq!(joined(list.clone(), "relative".into()).len(), 1);
        let many = (0..20).fold(list, |list, n| joined(list, format!("C:\\{n}").into()));
        assert_eq!(many.len(), MOST);
    }
}

/// Real files, real writers and Windows' own word of them. The writers are
/// this same test program, started again as `a_writer`.
#[cfg(all(test, windows))]
#[allow(clippy::unwrap_used, reason = "a test")]
mod on_windows {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    use super::busy;
    use super::run::turn;
    use super::tracker::{Eyes, Held, Shown, State, Tracker};
    use super::watch::{Folder, Signal, Woken, wait};
    use crate::local::ring;

    const JOB: &str = "KALEO_TEST_WRITER";
    const MB: usize = 1_000_000;

    fn open(path: &Path) -> fs::File {
        // As exporters do: others may read, nobody else may write.
        let mut how = OpenOptions::new();
        how.write(true).create(true).append(true);
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 1);
        how.open(path).unwrap()
    }

    fn write(file: &mut fs::File, seconds: u64) {
        // 20 MB a second, in steps.
        for _ in 0..seconds * 5 {
            file.write_all(&vec![7; 4 * MB]).unwrap();
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Not a test: the program that writes, when a test starts it.
    #[test]
    #[ignore = "the writer the other tests start"]
    fn a_writer() {
        let Ok(job) = std::env::var(JOB) else { return };
        let (what, path) = job.split_once('|').unwrap();
        let path = Path::new(path);
        match what {
            "slow" => write(&mut open(path), 5),
            "pause" => {
                let mut file = open(path);
                write(&mut file, 1);
                std::thread::sleep(Duration::from_secs(12));
                write(&mut file, 3);
            }
            "rename" => {
                let name = path.file_name().unwrap().to_string_lossy();
                let first = path.with_file_name(format!("~{name}.tmp"));
                write(&mut open(&first), 2);
                fs::rename(&first, path).unwrap();
            }
            "browser" => {
                let part = path.with_extension("zip.crdownload");
                write(&mut open(&part), 2);
                fs::rename(&part, path).unwrap();
            }
            // Closes it and opens it again, all the time. None may fail.
            "again" => {
                let end = Instant::now() + Duration::from_secs(4);
                let mut times = 0;
                while Instant::now() < end {
                    let mut how = OpenOptions::new();
                    how.write(true).create(true).append(true);
                    std::os::windows::fs::OpenOptionsExt::share_mode(&mut how, 1);
                    let wrote = how
                        .open(path)
                        .and_then(|mut file| file.write_all(&[7; 1000]));
                    if let Err(err) = wrote {
                        // Past the test program's own catching of what is said.
                        let _ = writeln!(std::io::stderr(), "writer: after {times}: {err}");
                        std::process::exit(3);
                    }
                    times += 1;
                }
            }
            _ => unreachable!("an unknown writer"),
        }
    }

    fn start(program: &Path, what: &str, path: &Path) -> Child {
        Command::new(program)
            .args(["a_writer", "--ignored"])
            .env(JOB, format!("{what}|{}", path.display()))
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    }

    fn writer(what: &str, path: &Path) -> Child {
        start(&std::env::current_exe().unwrap(), what, path)
    }

    /// The thread's own work, on one folder, for as long as a test wants.
    struct Watch {
        signal: Signal,
        open: Vec<Folder>,
        tracker: Tracker,
        /// Every state a file was in, once each.
        states: Vec<(PathBuf, State)>,
        /// What woke it, and how long before the end of the time.
        wakes: Vec<(Woken, Duration)>,
    }

    impl Watch {
        fn on(dir: &Path) -> Self {
            Self {
                signal: Signal::new().unwrap(),
                open: vec![Folder::open(dir).unwrap()],
                tracker: Tracker::default(),
                states: Vec::new(),
                wakes: Vec::new(),
            }
        }

        fn until(&mut self, seconds: u64, over: impl Fn(&[Shown]) -> bool) -> Vec<Shown> {
            let end = Instant::now() + Duration::from_secs(seconds);
            loop {
                let shown = self.tracker.shown();
                for one in &shown {
                    let state = (one.path.clone(), one.state);
                    if self.states.last() != Some(&state) {
                        self.states.push(state);
                    }
                }
                let left = end.saturating_duration_since(Instant::now());
                if over(&shown) || left.is_zero() {
                    return shown;
                }
                let due = self.tracker.next_due().map(|due| {
                    Duration::from_millis(u64::try_from(due - ring::now()).unwrap_or(0))
                });
                let time = due.map_or(left, |due| due.min(left));
                let woken = wait(&self.signal, &self.open, Some(time)).unwrap();
                turn(
                    &mut self.tracker,
                    &mut self.open,
                    &woken,
                    &busy::Windows,
                    ring::now(),
                );
                let left = end.saturating_duration_since(Instant::now());
                self.wakes.push((woken, left));
            }
        }

        fn states(&self) -> Vec<State> {
            self.states.iter().map(|(_, state)| *state).collect()
        }
    }

    /// Fails a test that hangs, so that it can't hold up the others. The
    /// longest takes about 20 seconds.
    fn limited(test: impl FnOnce() + Send + 'static) {
        let (say, hear) = std::sync::mpsc::channel();
        let run = std::thread::spawn(move || {
            test();
            let _ = say.send(());
        });
        // A test that failed drops `say`, and its own words come out below.
        let waited = hear.recv_timeout(Duration::from_secs(90));
        assert!(
            waited != Err(std::sync::mpsc::RecvTimeoutError::Timeout),
            "it hangs: not over after 90 seconds"
        );
        if let Err(failure) = run.join() {
            std::panic::resume_unwind(failure);
        }
    }

    fn done(shown: &[Shown]) -> bool {
        shown.first().is_some_and(|one| one.state == State::Done)
    }

    #[test]
    fn what_windows_will_not_watch_is_let_go_of_at_once() {
        let dir = tempfile::tempdir().unwrap();
        // A folder may be a file by now: it opens, and can't be watched.
        let path = dir.path().join("Videos");
        fs::write(&path, "").unwrap();
        let (say, hear) = std::sync::mpsc::channel();
        std::thread::spawn(move || say.send(Folder::open(&path).is_err()));
        assert_eq!(hear.recv_timeout(Duration::from_secs(10)), Ok(true));
    }

    #[test]
    fn a_slow_writer_is_followed_to_its_end() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("Trailer.mp4");
            let mut watch = Watch::on(dir.path());
            let mut child = writer("slow", &path);
            let shown = watch.until(20, |shown| {
                shown.first().is_some_and(|one| one.bytes > 60 << 20)
            });
            let speed = shown.first().unwrap().speed.unwrap();
            assert!(
                (8 * MB as u64..40 * MB as u64).contains(&speed),
                "{speed} bytes a second"
            );
            let shown = watch.until(20, done);
            assert!(child.wait().unwrap().success());
            assert_eq!(watch.states(), [State::Writing, State::Done]);
            assert_eq!(shown.first().unwrap().bytes, 100 * MB as u64);
            // Done, and nothing wakes it any more but the end of the time.
            watch.until(1, |_| false);
            assert_eq!(watch.tracker.next_due(), None);
            watch.wakes.clear();
            watch.until(3, |_| false);
            assert!(watch.wakes.len() <= 1, "{:?}", watch.wakes);
        });
    }

    #[test]
    fn a_writer_that_waits_is_paused_and_goes_on() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let mut watch = Watch::on(dir.path());
            let mut child = writer("pause", &dir.path().join("a.mp4"));
            watch.until(40, done);
            assert!(child.wait().unwrap().success());
            assert_eq!(
                watch.states(),
                [State::Writing, State::Paused, State::Writing, State::Done]
            );
        });
    }

    #[test]
    fn a_file_renamed_at_the_end_shows_under_its_real_name_only() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("a.mov");
            let mut watch = Watch::on(dir.path());
            let mut child = writer("rename", &path);
            watch.until(20, done);
            assert!(child.wait().unwrap().success());
            assert!(watch.states.iter().all(|(seen, _)| *seen == path));
            assert_eq!(watch.states.last(), Some(&(path, State::Done)));
        });
    }

    #[test]
    fn a_browsers_download_never_shows() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("a.zip");
            let mut watch = Watch::on(dir.path());
            let mut child = writer("browser", &path);
            watch.until(6, |_| false);
            assert!(child.wait().unwrap().success());
            assert!(path.exists() && watch.states.is_empty());
        });
    }

    #[test]
    fn a_sync_apps_file_never_shows() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let program = tempfile::tempdir().unwrap();
            let program = program.path().join("Dropbox.exe");
            fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
            let mut watch = Watch::on(dir.path());
            let mut child = start(&program, "slow", &dir.path().join("a.mp4"));
            watch.until(8, |_| false);
            assert!(child.wait().unwrap().success());
            assert_eq!(watch.states, []);
        });
    }

    #[test]
    fn two_at_once_both_show_and_a_folder_may_go_meanwhile() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let mut watch = Watch::on(dir.path());
            let mut first = writer("slow", &dir.path().join("a.mp4"));
            std::thread::sleep(Duration::from_millis(1500));
            let mut second = writer("slow", &dir.path().join("b.png"));
            let shown = watch.until(20, |shown| shown.len() == 2);
            assert_eq!(shown.first().unwrap().path, dir.path().join("b.png"));
            first.kill().unwrap();
            second.kill().unwrap();
            first.wait().unwrap();
            second.wait().unwrap();
            fs::remove_dir_all(dir.path()).unwrap();
            watch.until(5, <[Shown]>::is_empty);
            // Windows says that the folder is gone, and it is let go of.
            watch.until(5, |_| false);
            assert!(watch.open.is_empty() && watch.tracker.shown().is_empty());
            assert_eq!(
                wait(&watch.signal, &watch.open, Some(Duration::ZERO)).unwrap(),
                Woken::Time
            );
        });
    }

    #[test]
    fn asking_never_stops_a_writer_from_opening_its_file() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("a.mp4");
            let mut child = writer("again", &path);
            let mut held = 0;
            while child.try_wait().unwrap().is_none() {
                busy::Windows.stat(&path);
                held += u32::from(matches!(busy::Windows.held(&path), Held::By(_)));
            }
            // The writer says so if one opening failed.
            assert!(child.wait().unwrap().success());
            assert!(held > 0, "it was never seen open");
            let end = Instant::now() + Duration::from_secs(5);
            while busy::Windows.held(&path) != Held::Free {
                assert!(Instant::now() < end, "the writer is gone, yet it is open");
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }

    /// Only for this run: who stops the writer? It goes again, by itself and
    /// with Restart Manager asked all the time.
    #[test]
    fn probe_for_one_run() {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::System::RestartManager::{
            RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
        };
        use windows::core::{PCWSTR, PWSTR};

        fn restart_manager(path: &Path, list: bool) {
            let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            let (mut session, mut key) = (0, [0_u16; 33]);
            let mut found = vec![RM_PROCESS_INFO::default(); 8];
            let (mut needed, mut count, mut reasons) = (0, 8, 0);
            // SAFETY: two locals to fill.
            let _ = unsafe { RmStartSession(&raw mut session, None, PWSTR(key.as_mut_ptr())) };
            let names = [PCWSTR(name.as_ptr())];
            // SAFETY: one name that outlives the call.
            let _ = unsafe { RmRegisterResources(session, Some(&names), None, None) };
            if list {
                // SAFETY: room for eight, as `count` says.
                let _ = unsafe {
                    RmGetList(
                        session,
                        &raw mut needed,
                        &raw mut count,
                        Some(found.as_mut_ptr()),
                        &raw mut reasons,
                    )
                };
            }
            // SAFETY: started above, ended once.
            let _ = unsafe { RmEndSession(session) };
        }

        limited(|| {
            for case in [
                "alone",
                "alone",
                "registered",
                "registered",
                "listed",
                "listed",
            ] {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("a.mp4");
                let mut child = writer("again", &path);
                let mut asked = 0;
                while child.try_wait().unwrap().is_none() {
                    if case == "alone" {
                        std::thread::sleep(Duration::from_millis(5));
                    } else if path.exists() {
                        restart_manager(&path, case == "listed");
                        asked += 1;
                    }
                }
                let ended = child.wait().unwrap();
                let _ = writeln!(std::io::stderr(), "probe: {case}, asked {asked}: {ended}");
            }
        });
    }

    #[test]
    fn windows_names_who_has_a_file_open() {
        limited(|| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("a.mp4");
            let mut child = writer("slow", &path);
            let end = Instant::now() + Duration::from_secs(10);
            while !path.exists() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
            let own = std::env::current_exe().unwrap();
            let own = own.file_name().unwrap().to_string_lossy().into_owned();
            // A virus scanner may be there too.
            let held = busy::Windows.held(&path);
            assert!(
                matches!(&held, Held::By(names) if names.contains(&own)),
                "{held:?}"
            );
            child.kill().unwrap();
            child.wait().unwrap();
        });
    }
}
