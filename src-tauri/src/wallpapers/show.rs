//! Changes Windows' wallpaper, on a thread of its own: Explorer answers
//! these calls, and nothing may wait for a hung one. What may change and
//! what goes back is `kaleo_core::wallpapers::back`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::notifications::{Action, Part, Source};
use kaleo_core::wallpapers::back::windows::WindowsWalls;
use kaleo_core::wallpapers::back::{Back, Keeper, Shown, Trouble, journal_dir, owes};
use kaleo_core::wallpapers::desk::Contents;
use kaleo_core::wallpapers::{InScenes, Pick, Scene};
use taskbar_guard::steps::{self, step};
use taskbar_guard::windows::instance::{self, Claim};
use tracing::{info, warn};

use super::win::{again, look, reshape, run, tell, with_run};
use crate::local::com::Com;

/// What the thread is asked, one after the other.
pub(super) enum Do {
    /// The user picked another for the desktop.
    Desktop,
    /// A Scene came on or went, or shows another now.
    Scene,
    /// The folder was read; its next picture may be up.
    Turned,
    /// The page opened: has the user picked another in Windows since?
    Check,
    /// A screen came or went. Answered once Windows has settled
    /// ([`SETTLES`]).
    Screens,
    /// The copies in the size of the screens are there.
    Sized,
    /// The app ends.
    Back(SyncSender<()>),
}

impl Do {
    /// What was asked, in a word, for the log.
    fn name(&self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Scene => "scene",
            Self::Turned => "turned",
            Self::Check => "check",
            Self::Screens => "screens",
            Self::Sized => "sized",
            Self::Back(_) => "back",
        }
    }
}

/// How long after the last display change Windows has given a screen its
/// picture. It says that a screen came before it draws the desktop there,
/// and says it several times.
const SETTLES: Duration = Duration::from_secs(2);

/// What is asked, when, and when the user clicked for it.
type Ask = (Do, Instant, Option<Instant>);

static ASKED: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
/// When the user last clicked a wallpaper or switched the Scene, until that
/// is asked for here: the time a change takes is counted from there.
static CLICKED: Mutex<Option<Instant>> = Mutex::new(None);
/// A click that came to nothing isn't the start of a later change.
const CLICK_COUNTS: Duration = Duration::from_secs(10);

/// The user clicks a wallpaper or switches the Scene, now.
pub fn clicked() {
    *CLICKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
}

/// A change of the wallpaper, for its one line in the log (KD-444).
#[derive(Debug)]
pub struct Took {
    what: &'static str,
    began: Instant,
    windows_ms: u64,
    steps: String,
}

impl Took {
    /// `ink`: the steps after it, until the windows had its look.
    pub fn say(&self, ink: &str) {
        info!(
            what = self.what,
            total_ms = ms(self.began.elapsed()),
            windows_ms = self.windows_ms,
            steps = self.steps,
            ink,
            "wallpapers: a change, step by step"
        );
    }
}

fn ms(took: Duration) -> u64 {
    u64::try_from(took.as_millis()).unwrap_or(u64::MAX)
}

/// A [`Do::Scene`] waits already. It shows whichever Scene is on when its
/// turn comes, so ten quick switches are one or two changes, and the last
/// Scene's is the one that stays.
static SCENE_WAITS: AtomicBool = AtomicBool::new(false);
/// The Scene that is on shows the folder, which is being read.
static FOLDER_UNREAD: AtomicBool = AtomicBool::new(false);
/// The app ends: no Scene's comes up any more.
static ENDED: AtomicBool = AtomicBool::new(false);

/// How long a change waits for a watchdog's put-back that is under way,
/// after a dock that has ended. Explorer can keep that one waiting.
const TURN_WAIT: Duration = Duration::from_mins(2);

/// What the question's two buttons send back.
const KEEP_MINE: &str = "wallpaper-keep";
const CHANGE_IT: &str = "wallpaper-change";
/// Another Scene came on since the last look at whether to ask: one that is
/// on again after a restart, or shows another picture, isn't the next.
static NEXT_SCENE: AtomicBool = AtomicBool::new(false);

pub(super) fn ask(what: Do) {
    let clicked = matches!(what, Do::Desktop | Do::Scene)
        .then(|| CLICKED.lock().ok()?.take())
        .flatten()
        .filter(|at| at.elapsed() < CLICK_COUNTS);
    if matches!(what, Do::Scene) && SCENE_WAITS.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    if asked.is_none() {
        let (to, from) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("wallpaper".into())
            .spawn(move || {
                let _com = Com::enter();
                serve(&from);
            });
        match started {
            Ok(_) => *asked = Some(to),
            Err(err) => {
                SCENE_WAITS.store(false, Ordering::SeqCst);
                warn!(%err, "wallpapers: no thread to show them");
            }
        }
    }
    if let Some(to) = asked.as_ref() {
        let _ = to.send((what, Instant::now(), clicked));
    }
}

/// The change under way.
#[derive(Clone, Copy)]
struct Change {
    what: &'static str,
    asked: Instant,
    began: Instant,
}

thread_local!(static CHANGE: Cell<Option<Change>> = const { Cell::new(None) });

/// Windows names the new picture: the look follows at once, before anything
/// is written down (KD-444). Again, without a line in the log, when the
/// change failed after that.
fn is_up() {
    say_it_is_up(steps::taken());
}

fn say_it_is_up(steps: String) {
    crate::tone::wallpaper_changed(CHANGE.take().map(|change| Took {
        what: change.what,
        began: change.asked,
        windows_ms: ms(change.began.elapsed()),
        steps,
    }));
}

/// Answers one after the other, and the last display change once it is over.
/// Nothing else waits for that.
fn serve(from: &Receiver<Ask>) {
    let mut screens: Option<Instant> = None;
    loop {
        let asked = match screens {
            Some(due) => from.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match asked {
            Ok((Do::Screens, ..)) => screens = Some(Instant::now() + SETTLES),
            Ok((what, asked, clicked)) => {
                if matches!(what, Do::Scene) {
                    SCENE_WAITS.store(false, Ordering::SeqCst);
                }
                let changes = !matches!(what, Do::Check | Do::Sized | Do::Back(_));
                let sized = matches!(what, Do::Sized);
                let kind = what.name();
                let began = Instant::now();
                let _ = steps::taken();
                if let Some(at) = clicked {
                    // The Scene is saved first, and the page's word comes.
                    steps::took("saved", asked.saturating_duration_since(at));
                }
                steps::took("waited", began.saturating_duration_since(asked));
                CHANGE.set(changes.then_some(Change {
                    what: kind,
                    asked: clicked.unwrap_or(asked),
                    began,
                }));
                crate::tone::kaleo_changes_wallpaper(changes || sized);
                let trouble = answer(what);
                crate::tone::kaleo_changes_wallpaper(false);
                if changes {
                    let windows_ms = ms(began.elapsed());
                    let steps = steps::taken();
                    // From the ask to Windows naming what is up (KD-422).
                    // Told already, unless nothing changed: the user's own is
                    // back, or there was no other to show.
                    let told = CHANGE.get().is_none();
                    // Nothing to say where it was asked for nothing: a Scene
                    // in a build with no wallpapers.
                    let shown = told || asked_windows(&steps);
                    if shown {
                        info!(
                            what = kind,
                            ms = windows_ms,
                            "wallpapers: Windows was asked and has answered"
                        );
                    }
                    if !told {
                        // The ink is looked at either way, and a change that
                        // was none has no steps to tell (KD-483).
                        if !shown {
                            CHANGE.set(None);
                        }
                        say_it_is_up(steps);
                    }
                }
                say(trouble);
            }
            Err(RecvTimeoutError::Timeout) => {
                screens = None;
                crate::tone::kaleo_changes_wallpaper(true);
                answer(Do::Screens);
                crate::tone::kaleo_changes_wallpaper(false);
                crate::tone::wallpaper_changed(None);
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Whether Windows was asked to show something among `steps`
/// ([`steps::taken`]'s words): the wallpaper keeper's step for it is `set`.
fn asked_windows(steps: &str) -> bool {
    steps.split(' ').any(|step| step.starts_with("set="))
}

/// A screen came or went. One that is back gets its own picture, if a Scene
/// had the wallpaper when it went. Returns at once, and asks Windows
/// nothing while no screen waits and no Scene has the wallpaper.
pub fn screens_changed() {
    // A larger one needs larger copies.
    super::sized::make(SETTLES);
    if owes(&journal_dir()) {
        ask(Do::Screens);
    }
}

/// `scene` is on now; the desktop when none is (Alt+0). Returns at once.
pub fn scene(scene: Scene) {
    with_run(|run| {
        if scene != Scene::Desktop && run.on != scene {
            NEXT_SCENE.store(true, Ordering::SeqCst);
        }
        run.on = scene;
    });
    ask(Do::Scene);
}

/// `scene` was on when the app ended, and is again.
pub fn still_on(scene: Scene) {
    with_run(|run| run.on = scene);
    ask(Do::Scene);
}

/// Puts the user's own back as the app ends, and waits for it at most
/// `within`. The watchdog looks again after the app.
pub fn put_back(within: Duration) {
    ending();
    if !owes(&journal_dir()) {
        return;
    }
    let (done, wait) = mpsc::sync_channel(1);
    ask(Do::Back(done));
    if wait.recv_timeout(within).is_err() {
        warn!("wallpapers: not back in time; the watchdog does it");
    }
}

/// The app is ending: a Scene that still waits for its turn no longer
/// comes up. A quit says so at once; the put-back comes after the taskbar.
pub fn ending() {
    ENDED.store(true, Ordering::SeqCst);
}

/// The app starts with no Scene on: an ended run may have left a Scene's,
/// or a question that nobody has answered.
pub fn left_over() {
    let unanswered = run()
        .as_ref()
        .is_some_and(|run| run.desk.picks.settings.unanswered());
    if unanswered || owes(&journal_dir()) {
        ask(Do::Scene);
    }
}

/// The user picked for these. What isn't on the PC comes up when it is.
pub(super) fn picked(scenes: &[Scene]) {
    let on = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        // One that is on its way has not been picked yet.
        let desktop =
            scenes.contains(&Scene::Desktop) && run.desk.picks.waits_for(Scene::Desktop).is_none();
        if desktop {
            run.due.picked();
        }
        (desktop, scenes.contains(&run.on))
    };
    if on.0 {
        ask(Do::Desktop);
    } else if on.1 {
        ask(Do::Scene);
    }
}

/// Whether the user is to be asked now, and what about.
fn answer(what: Do) -> Option<Trouble> {
    // Never in the middle of a watchdog's put-back for the dock before this
    // one: that would take this one's down, and delete its journal.
    let turn = step("turn", || instance::claim_wallpaper_turn(TURN_WAIT));
    let Ok(Claim::Owned(_turn)) = turn else {
        warn!("wallpapers: another change of it is under way; nothing changed");
        return None;
    };
    let keeper = match step("shell", WindowsWalls::new) {
        Ok(walls) => Keeper::new(walls, journal_dir()).telling(is_up),
        Err(err) => {
            warn!(%err, "wallpapers: Windows' own can't be reached");
            return None;
        }
    };
    match what {
        Do::Desktop => desktop(&keeper),
        Do::Scene => return in_scene(&keeper),
        Do::Turned => return turned(&keeper),
        Do::Check => {
            check(&keeper);
        }
        Do::Screens => told(&keeper.screens_changed()),
        Do::Sized => larger(&keeper),
        Do::Back(done) => {
            back(&keeper);
            let _ = done.send(());
        }
    }
    None
}

/// The user reads at most one toast for a switch: the first Scene by key's,
/// the wallpaper question, or both in one. `trouble`: the question is due.
fn say(trouble: Option<Trouble>) {
    // Another Scene, or the folder's pictures, may still bring the question.
    let more = SCENE_WAITS.load(Ordering::SeqCst) || FOLDER_UNREAD.load(Ordering::SeqCst);
    let hint = (!more || trouble.is_some())
        .then(crate::scenes::take_hint)
        .flatten()
        .filter(|_| {
            // Left again by now: they know the way back.
            run().as_ref().is_none_or(|run| run.on != Scene::Desktop)
                && !ENDED.load(Ordering::SeqCst)
        });
    match (hint, trouble) {
        (Some(hint), None) => {
            info!(
                ?hint,
                "scenes: the first by its key or by itself; says how to go back"
            );
            crate::scenes::say_hint(hint, None);
        }
        (hint, Some(trouble)) => ask_user(trouble, hint),
        (None, None) => {}
    }
}

type Walls = Keeper<WindowsWalls>;

/// Reads the downloads `scene` may show in full, once before one is set.
/// Whether they may be: a wrong one is deleted by now, and one that can't be
/// read or deleted is not to be set.
fn sound(scene: Scene) -> bool {
    let downloads = run()
        .as_ref()
        .map(|run| run.desk.downloads(scene))
        .unwrap_or_default();
    let mut gone = false;
    let mut fine = true;
    for one in downloads {
        match one.check() {
            Ok(true) => {
                if let Some(run) = run().as_mut() {
                    run.desk.was_right(&one);
                }
            }
            Ok(false) => {
                warn!(file = one.file.file, "wallpapers: a wrong file is deleted");
                gone = true;
            }
            Err(err) => {
                warn!(%err, file = one.file.file, "wallpapers: can't be checked, so not set");
                fine = false;
            }
        }
    }
    if gone {
        tell();
    }
    fine
}

/// Shows what the user picked for the desktop, or notes it for after the
/// Scene. A folder that isn't read yet comes up once it is.
fn desktop(keeper: &Walls) {
    if !run().as_ref().is_some_and(|run| run.due.is_due()) {
        return;
    }
    let sound = step("checked", || sound(Scene::Desktop));
    let (file, folder) = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        // This pick is taken now: one that comes while Windows is busy with
        // it is due again, and the last one stays.
        let _ = run.due.take();
        let folder = run.desk.settings().picks.get(&Scene::Desktop) == Some(&Pick::Folder);
        (run.desk.for_windows(Scene::Desktop), folder)
    };
    if !sound {
        with_run(|run| run.refused = true);
        return;
    }
    let Some(file) = file else {
        // A folder is still to be read; a deleted download is to be picked
        // again.
        if folder {
            with_run(|run| run.due.picked());
        }
        return;
    };
    let before = keeper.picked();
    // Up now, where no Scene has the wallpaper: read while Windows puts it
    // up (KD-422).
    let now = run().as_ref().is_some_and(|run| run.on == Scene::Desktop);
    let ahead = |file: &Path| {
        if now {
            crate::tone::read_ahead(file);
        }
    };
    let shown = if folder {
        ahead(&file);
        keeper.pick(&file).map(|()| file)
    } else {
        step("copied", || kept(&file)).and_then(|file| {
            ahead(&file);
            keeper.pick(&file).map(|()| file)
        })
    };
    if let Err(err) = &shown {
        warn!(%err, "wallpapers: the desktop's is not up");
    }
    let refused = shown.is_err();
    with_run(|run| run.refused = refused);
    if let (Ok(now), Some(before)) = (shown, before)
        && now != before
    {
        let_go(&before);
    }
}

fn in_scene(keeper: &Walls) -> Option<Trouble> {
    let on = run().as_ref().map(|run| run.on)?;
    // A dock with a wide screen may have come since the last one (KD-222).
    reshape();
    let sound = step("checked", || sound(on));
    let (file, may, asked, unread) = {
        let guard = run();
        let run = guard.as_ref()?;
        if run.on != on {
            // Another came on meanwhile, and has asked for itself.
            return None;
        }
        let may = if ENDED.load(Ordering::SeqCst) {
            InScenes::No
        } else {
            run.desk.settings().in_scenes
        };
        let folder = on != Scene::Desktop
            && run.desk.settings().picks.get(&on) == Some(&Pick::Folder)
            && run.desk.settings().folder.is_some();
        let unread = folder && may != InScenes::No && *run.desk.contents() == Contents::Unread;
        let file = (sound && run.on != Scene::Desktop && may != InScenes::No)
            .then(|| run.desk.for_windows(run.on))
            .flatten();
        (file, may, run.desk.settings().asked, unread)
    };
    FOLDER_UNREAD.store(unread, Ordering::SeqCst);
    if unread {
        // What is up stays until the folder is read, a moment on most PCs.
        look();
        return None;
    }
    if on != Scene::Desktop && may != InScenes::No {
        again(on);
    }
    let Some(file) = file else {
        back(keeper);
        still_asks(keeper);
        // The desktop's folder may have turned meanwhile.
        return turned(keeper);
    };
    // Read while Windows puts it up, so the ink comes with it (KD-422).
    crate::tone::read_ahead(&file);
    let shown = if may == InScenes::Ask && asked {
        keeper.scene_unanswered(&file)
    } else {
        keeper.scene(&file, may != InScenes::Ask)
    };
    match &shown {
        Ok(shown) => info!(?shown, "wallpapers: a Scene's"),
        Err(err) => warn!(%err, "wallpapers: a Scene's is not up"),
    }
    let mut ask = false;
    let next = NEXT_SCENE.swap(false, Ordering::SeqCst);
    let seen = !matches!(shown, Ok(Shown::Asks(_))) || would_be_seen();
    with_run(|run| {
        if let Ok(shown) = shown {
            ask = run.desk.picks.settings.asks_now(shown, next, seen);
        }
        if let Ok(Shown::Asks(trouble)) = shown {
            run.asks = Some(trouble);
        } else if !run.desk.picks.settings.unanswered() {
            run.asks = None;
        }
        run.refused = shown.is_err();
        if matches!(shown, Ok(Shown::Yes)) {
            run.given = Some(file);
        }
    });
    match shown {
        Ok(Shown::Asks(trouble)) if ask => Some(trouble),
        _ => None,
    }
}

/// No Scene has the wallpaper. A question that nobody has answered stays on
/// the pages; after a restart Windows says again what it is about.
fn still_asks(keeper: &Walls) {
    let (unanswered, known) = {
        let guard = run();
        let Some(run) = guard.as_ref() else {
            return;
        };
        (run.desk.picks.settings.unanswered(), run.asks)
    };
    let asks = unanswered
        .then(|| known.or_else(|| keeper.trouble().ok().flatten()))
        .flatten();
    with_run(|run| {
        // One that was answered meanwhile is over.
        run.asks = asks.filter(|_| run.desk.picks.settings.unanswered());
    });
}

/// Whether a question would be seen as a new one now. A full-screen app
/// hides the toast, whose time runs out behind it; and one that is still up
/// is no question without an answer yet.
fn would_be_seen() -> bool {
    if kaleo_core::win::cover::fullscreen_in_front() {
        info!("wallpapers: a full-screen app is in front; the question waits");
        return false;
    }
    let asks = |actions: &[Action]| actions.iter().any(|button| button.id == KEEP_MINE);
    !crate::notifications::toast().is_some_and(|note| {
        asks(&note.actions) || note.more.is_some_and(|part| asks(&part.actions))
    })
}

/// Asks the user, twice at most. The pages have the question too, in more words, for
/// as long as it isn't answered (`src/wallpapers/WallpapersPage.tsx`).
fn ask_user(trouble: Trouble, hint: Option<crate::scenes::Hint>) {
    info!(?trouble, ?hint, "wallpapers: asks first");
    let button = |label: &str, id: &str| Action {
        label: label.to_owned(),
        id: id.to_owned(),
    };
    let title = "Let Scenes change your wallpaper?";
    let body = match trouble {
        Trouble::Spotlight => SPOTLIGHT,
        Trouble::FileGone => FILE_GONE,
    };
    let answers = vec![
        button("Keep mine", KEEP_MINE),
        button("Let Scenes change it", CHANGE_IT),
    ];
    if let Some(hint) = hint {
        // Both at one moment are one toast: how to go back, and under it
        // the question.
        let question = Part {
            source: Source::Trial,
            title: title.to_owned(),
            body: body.to_owned(),
            actions: answers,
        };
        crate::scenes::say_hint(hint, Some(question));
    } else {
        crate::notifications::ask(Source::Trial, title, body, answers);
    }
}

// A toast has two lines for these.
const SPOTLIGHT: &str =
    "Windows Spotlight won\u{2019}t come back after a Scene, only its last picture.";
const FILE_GONE: &str =
    "Your wallpaper\u{2019}s file is gone, so it can\u{2019}t come back after a Scene.";

/// A button of one of Kaleo's toasts: whether it was the question's.
pub fn answered(button: &str) -> bool {
    let may = match button {
        KEEP_MINE => InScenes::No,
        CHANGE_IT => InScenes::Yes,
        _ => return false,
    };
    info!(?may, "wallpapers: the question was answered from the toast");
    with_run(|run| {
        run.asks = None;
        run.desk.picks.settings.in_scenes = may;
    });
    ask(Do::Scene);
    true
}

/// The folder may have another picture up now.
fn turned(keeper: &Walls) -> Option<Trouble> {
    // The Scene that is on waited for the folder to be read.
    if FOLDER_UNREAD.swap(false, Ordering::SeqCst) {
        return in_scene(keeper);
    }
    let (due, desktop_s, scene_s) = {
        let guard = run();
        let run = guard.as_ref()?;
        let folder = |scene| {
            (run.desk.settings().picks.get(&scene) == Some(&Pick::Folder))
                .then(|| run.desk.folder_picture())
                .flatten()
        };
        let scene_s = (run.on != Scene::Desktop).then(|| folder(run.on)).flatten();
        (run.due.is_due(), folder(Scene::Desktop), scene_s)
    };
    if due {
        desktop(keeper);
    } else if let Some(file) = desktop_s
        && check(keeper)
        && keeper.picked().as_ref() != Some(&file)
        && let Err(err) = keeper.pick(&file)
    {
        warn!(%err, "wallpapers: the folder's next is not up");
    }
    if let Some(file) = scene_s
        && keeper.owes()
        && let Err(err) = keeper.scene_turned(&file)
    {
        warn!(%err, "wallpapers: the Scene's next is not up");
    }
    None
}

/// The copies are there: whether one that is up is too small is looked at,
/// if one of Kaleo's can be up at all. Else Windows isn't asked.
pub(super) fn larger_if_small() {
    let one_of_kaleo_s = run().as_ref().is_some_and(|run| {
        let pick = run.desk.settings().picks.get(&Scene::Desktop);
        run.given.is_some() || matches!(pick, Some(Pick::Library(_)))
    });
    if one_of_kaleo_s {
        ask(Do::Sized);
    }
}

/// A larger screen came, and by now there are copies for it: what is up in
/// a smaller one comes up once more. Nothing else changes, and what the user
/// picked in Windows since stays.
fn larger(keeper: &Walls) {
    let (scene_s, desktop_s) = {
        let guard = run();
        let Some(run) = guard.as_ref() else {
            return;
        };
        let small = |file: &Path| run.desk.copies.is_too_small(file, &run.desk.screens);
        let library = matches!(
            run.desk.settings().picks.get(&Scene::Desktop),
            Some(Pick::Library(_))
        );
        (
            (run.on != Scene::Desktop && run.given.as_deref().is_some_and(small))
                .then(|| run.desk.for_windows(run.on))
                .flatten(),
            library && !run.due.is_due() && keeper.picked().as_deref().is_some_and(small),
        )
    };
    // With a Scene on, it only comes back larger after it.
    if desktop_s && check(keeper) {
        with_run(|run| run.due.picked());
        desktop(keeper);
    }
    if let Some(file) = scene_s {
        match keeper.scene_turned(&file) {
            Ok(Shown::Yes) => with_run(|run| run.given = Some(file)),
            Ok(_) => {}
            Err(err) => warn!(%err, "wallpapers: the larger one is not up"),
        }
    }
}

/// Whether the desktop still has what was picked in Kaleo. Another picked
/// in Windows wins: Kaleo then has no pick for the desktop any more.
fn check(keeper: &Walls) -> bool {
    let picked = |run: &super::win::Run| {
        !run.due.is_due() && run.desk.settings().picks.contains_key(&Scene::Desktop)
    };
    if !run().as_ref().is_some_and(picked) {
        return false;
    }
    match keeper.has_pick() {
        Ok(true) => true,
        Ok(false) => {
            with_run(|run| {
                // Not one that was picked in Kaleo this moment.
                if picked(run) {
                    info!("wallpapers: another was picked in Windows; it stays");
                    run.desk.picks.settings.picks.remove(&Scene::Desktop);
                }
            });
            false
        }
        // Windows doesn't say: nothing is known, so nothing changes.
        Err(err) => {
            warn!(%err, "wallpapers: Windows doesn't say what is up");
            false
        }
    }
}

fn back(keeper: &Walls) {
    told(&keeper.put_back());
}

fn told(done: &std::io::Result<Back>) {
    match done {
        Ok(Back::Nothing) => {}
        Ok(done) => info!(?done, "wallpapers: the Scene's is gone"),
        Err(err) => warn!(%err, "wallpapers: the user's own is not back yet"),
    }
}

/// Where a library wallpaper goes that the user picks for the desktop: it
/// stays when Kaleo is removed, and Kaleo's own folders don't.
fn pictures() -> std::io::Result<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    // SAFETY: a static id, and no token means this user's.
    let path = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: a NUL-terminated string the shell allocated for us.
    let folder = PathBuf::from(String::from_utf16_lossy(unsafe { path.as_wide() }));
    // SAFETY: ours to free, once.
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(path.as_ptr().cast())) };
    Ok(folder.join("Kaleo Dock"))
}

fn kept(file: &Path) -> std::io::Result<PathBuf> {
    let folder = pictures()?;
    let name = file.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
    let copy = folder.join(name);
    std::fs::create_dir_all(&folder)?;
    // Windows copies the time with it: one that is there already is it.
    let stamp = |path: &Path| {
        let found = std::fs::metadata(path).ok()?;
        Some((found.len(), found.modified().ok()?))
    };
    if stamp(&copy).is_none_or(|there| Some(there) != stamp(file)) {
        std::fs::copy(file, &copy)?;
    }
    Ok(copy)
}

/// Deletes the copy of the library wallpaper the desktop had before. Never
/// a file that isn't one of those.
fn let_go(before: &Path) {
    let ours = run().as_ref().is_some_and(|run| {
        run.desk
            .library
            .all()
            .iter()
            .any(|one| one.is_named(before))
    });
    if ours && pictures().is_ok_and(|folder| before.parent() == Some(folder.as_path())) {
        let _ = std::fs::remove_file(before);
    }
}
