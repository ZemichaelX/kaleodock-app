//! The dock's tone: Light or Dark ink picked from the wallpaper behind the
//! dock, Windows' app theme where the wallpaper doesn't decide (Auto), or the
//! one the user asked for (`crate::glass`).
//!
//! A thread sleeps on a channel and wakes only when asked: when the dock is
//! placed somewhere new (start, a monitor or display change, a new size),
//! when Windows broadcasts a settings change, which is how a new wallpaper,
//! a slideshow step or a new app theme arrives, when Kaleo itself has
//! changed the wallpaper, and when Windows writes down another one: it
//! broadcasts nothing for one set through its own `IDesktopWallpaper`,
//! Kaleo's or another app's (KD-460, `kaleo_core::win::wallpaper_watch`).
//! No polling. The picked tone goes to every web view as its
//! `prefers-color-scheme`. It is the desk's: where the dock or the widgets
//! can't be read in it, the dock takes the other one and so do the widgets,
//! all together, or their glass gets thicker (`crate::glass`).
//!
//! That scheme is WebView2's for the whole profile, and all our web views
//! share one: a window made or told in another tone would turn every page.
//! So only the desk's tone ever goes there. What has a tone of its own is
//! told it by name and sets `data-tone`: the dock's page with its glass
//! (`GlassView::dock_tone`), a widget, the Island, the toast and a popup
//! with their look.
//!
//! A run's first read of the wallpaper takes about a second, so the pick is
//! kept from one start to the next (`kaleo_core::tone_kept`, KD-357): where
//! Windows still shows what the ink was picked for, the dock starts in it,
//! and the first look confirms or corrects it. Where nothing is kept, on a
//! PC's first start, it starts in Windows' app theme with the glass that
//! reads over anything, until the picture is read (KD-525).
//!
//! A popup (a menu, the previews, the tooltip, a dragged app's tile) is
//! over windows rather than the wallpaper, so its look is picked just
//! before it shows: `look_behind` (for a panel `read_behind`, beside its
//! page's drawing) reads the screen where it will be, cell by cell, and
//! `kaleo_core::glass::popup_look_drawn` says how much glass/guard its texts
//! need there. In Auto its tone is the one of what it opens from
//! ([`OpensFrom`]), so that one desk has one tone (KD-448); Alt+Tab and a
//! toast, which open from nothing, have the desk's. Its UI sets the look on its root (`data-tone`,
//! `data-guarded`), over the default above.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::glass::{
    GlassSettings, GlassStyle, PopupLook, ToneChoice, desk_look, popup_look_drawn,
};
use kaleo_core::tone::{Fit, Linear, Reason, Tone};
use kaleo_core::tone_kept::{self, Inks, Kept, PickedFor};
use kaleo_core::widgets::WidgetKind;
use kaleo_core::win::monitor::{self, primary_monitor};
use kaleo_core::win::{
    screen, theme,
    wallpaper::{self, Sampler, Shown},
    wallpaper_watch::Watch,
};
use tauri::{AppHandle, Manager, Theme, WebviewWindow};
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
};

use crate::ipc::GlassLook;
use crate::wallpapers::Took;

/// The cells a popup's backdrop is averaged over, in DIP: about the reach
/// of Windows' blur behind it, so a cell is what the glass mixes into one.
const CELL_DIP: f64 = 16.0;

/// What the thread should look at: the dock's monitor and its glass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    monitor: Rect,
    area: Rect,
}

/// Why the thread looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// Something the ink goes by has changed, or the dock has moved.
    Told,
    /// Windows may show another wallpaper: nothing to do if it doesn't.
    IfAnother,
}

struct Worker {
    sender: Sender<(Request, Why)>,
    last: Option<Request>,
}

static WORKER: OnceLock<Mutex<Worker>> = OnceLock::new();

/// For the app's life, like the thread it wakes.
static WATCH: OnceLock<Option<Watch>> = OnceLock::new();

/// 0 until the first pick or a kept one, then 1 for Light and 2 for Dark.
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The dock's own ink as kept from the last run, until this run's first
/// look has settled it: 0 for none, 1 for Light and 2 for Dark.
static DOCK_STARTS: AtomicU8 = AtomicU8::new(0);

/// How long the tone thread waits for the main thread to settle the dock's
/// look, to write it down. Past it the pick is written at the next look.
const SETTLE_WAIT: Duration = Duration::from_secs(1);

fn code(tone: Tone) -> u8 {
    if tone.is_dark() { 2 } else { 1 }
}

fn coded(code: u8) -> Option<Tone> {
    match code {
        1 => Some(Tone::Light),
        2 => Some(Tone::Dark),
        _ => None,
    }
}

/// Starts the thread. It reads the kept pick, and the wallpaper ahead
/// where no kept ink is likely to hold; after that it reads nothing until
/// the dock is placed.
pub fn start(app: &AppHandle) {
    let (sender, requests) = channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("tone".into())
        .spawn(move || run(&app, &requests));
    match spawned {
        Ok(_) => {
            let _ = WORKER.set(Mutex::new(Worker { sender, last: None }));
            if WATCH
                .get_or_init(|| Watch::start(Box::new(wallpaper_noticed)))
                .is_none()
            {
                warn!("tone: no watch on the wallpaper, only what Windows broadcasts");
            }
        }
        Err(err) => warn!(%err, "tone: no thread; the dock follows Windows' app theme"),
    }
}

/// The dock is placed: looks again if it moved or changed size.
pub fn placed(monitor: Rect, area: Rect) {
    send(Some(Request { monitor, area }));
}

/// Windows changed a setting (a wallpaper, the app theme): looks again
/// where the dock already is.
pub fn settings_changed() {
    mark(Change::Windows);
    send(None);
}

/// Kaleo has changed the wallpaper: a Scene's is up, or the user's own is
/// back. `took`: how long that took, for its line in the log.
pub fn wallpaper_changed(took: Option<Took>) {
    mark(Change::Kaleo(took));
    send(None);
}

/// Kaleo is changing the wallpaper: [`wallpaper_changed`] comes once
/// Windows has answered.
static KALEO_CHANGES_IT: AtomicBool = AtomicBool::new(false);

/// Kaleo begins to change the wallpaper, or is done with it. What Windows
/// writes down in between is not looked at: the ink would be there before
/// the picture, and the look for it comes anyway.
pub fn kaleo_changes_wallpaper(begins: bool) {
    KALEO_CHANGES_IT.store(begins, Ordering::SeqCst);
}

/// Windows wrote down something about the wallpaper: the user, another app
/// or a slideshow may have changed it (KD-460). The same picture as before
/// is not read again.
fn wallpaper_noticed() {
    #[cfg(feature = "bench")]
    if crate::bench::wallpaper_unseen() {
        return;
    }
    look_for_another();
}

/// The dock comes in: should Windows show another picture than the one its
/// ink is from, however that went unseen, the ink follows (KD-460). Returns
/// at once: the dock slides in meanwhile.
pub fn dock_comes_in() {
    look_for_another();
}

fn look_for_another() {
    if !KALEO_CHANGES_IT.load(Ordering::SeqCst) {
        send_for(None, Why::IfAnother);
    }
}

/// Kaleo is about to give Windows the picture in `path`: it is read now,
/// beside Windows putting it up, for the dock's monitor, so the ink is
/// worked out the moment Windows names it (KD-422). Kaleo's own pictures
/// fill the screen. Returns at once.
pub fn read_ahead(path: &Path) {
    let monitor = WORKER
        .get()
        .and_then(|worker| worker.lock().ok()?.last)
        .map(|request| request.monitor)
        .or_else(|| primary_monitor().map(|(screen, _)| screen));
    let fine = monitor
        .filter(|_| wants_fine())
        .map(|monitor| wallpaper::FineFor::on(monitor, Fit::Fill));
    wallpaper::read_ahead(path, fine, crate::glass::FURTHER);
}

/// The glass judges texts over the picture itself (Clear, Prism): the
/// picture is read for that too, in the same read.
fn wants_fine() -> bool {
    matches!(
        crate::glass::settings().style,
        GlassStyle::Clear | GlassStyle::Prism
    )
}

/// Who changed the wallpaper, for the log: a new picture's steps are said
/// once, with how long each took (KD-422).
#[derive(Debug)]
enum Change {
    /// Windows said so: one the user picked in Windows, or a slideshow's.
    Windows,
    /// Kaleo set it and Windows named it: a Scene's, or the desktop's.
    Kaleo(Option<Took>),
}

impl Change {
    fn by(&self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Kaleo(_) => "Kaleo",
        }
    }
}

/// A look that is timed, until its windows are told.
struct Timed {
    /// When the look was asked for.
    at: Instant,
    /// A new picture was read.
    read: bool,
    took: Option<Took>,
    /// The ink's steps so far, and when the last one ended.
    ink: String,
    worked: Instant,
}

impl Timed {
    fn told(&self) {
        if self.read {
            info!(
                since_ms = ms(self.at.elapsed()),
                "tone: the windows were told of the new wallpaper"
            );
        }
        if let Some(took) = &self.took {
            took.say(&format!("{} told={}", self.ink, ms(self.worked.elapsed())));
        }
    }
}

/// The last change asked for, and when, until the tone thread takes it.
static CHANGED: Mutex<Option<(Change, Instant)>> = Mutex::new(None);

fn mark(change: Change) {
    if let Ok(mut changed) = CHANGED.lock() {
        // Windows' own word on a change of Kaleo's leaves its times, and so
        // does a Scene after it that changed nothing.
        if matches!(
            (&change, changed.as_ref()),
            (
                Change::Windows | Change::Kaleo(None),
                Some((Change::Kaleo(Some(_)), _))
            )
        ) {
            return;
        }
        if let Some((Change::Kaleo(Some(took)), _)) = changed.replace((change, Instant::now())) {
            took.say("passed over");
        }
    }
}

fn ms(took: Duration) -> u64 {
    u64::try_from(took.as_millis()).unwrap_or(u64::MAX)
}

fn send(request: Option<Request>) {
    send_for(request, Why::Told);
}

fn send_for(request: Option<Request>, why: Why) {
    let Some(worker) = WORKER.get() else {
        return;
    };
    let Ok(mut worker) = worker.lock() else {
        return;
    };
    let request = match request {
        Some(request) if worker.last == Some(request) => return,
        Some(request) => request,
        None => match worker.last {
            Some(last) => last,
            None => return,
        },
    };
    worker.last = Some(request);
    let _ = worker.sender.send((request, why));
}

fn auto() -> bool {
    crate::glass::settings().tone == ToneChoice::Auto
}

fn sides(rect: Rect) -> [i32; 4] {
    [rect.left, rect.top, rect.right, rect.bottom]
}

/// Everything a pick depends on but the picture's pixels, as it is now
/// (`kaleo_core::tone_kept`). The wallpaper is named by a hash of its
/// path.
fn picked_for(shown: &Shown, screen: Rect, apps_dark: bool) -> PickedFor {
    let modified = shown
        .modified
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .and_then(|since| u64::try_from(since.as_millis()).ok());
    PickedFor {
        app: format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            crate::settings_window::commit()
        ),
        wallpaper: shown.path.as_deref().map(tone_kept::path_hash),
        modified,
        fit: format!("{:?}", shown.fit),
        background: shown.background,
        screen: sides(screen),
        apps_dark,
        glass: format!("{:?}", crate::glass::settings().style),
        scene: crate::glass::scene().to_owned(),
        solid: crate::solid::wanted(),
    }
}

/// One look's pick.
#[derive(Clone, Copy)]
struct Pick {
    tone: Tone,
    reason: Reason,
    apps_dark: bool,
}

/// The pick as the file holds it, and what this run started in
/// (`kaleo_core::tone_kept`). The tone thread's own: the file is read and
/// written here, never on the main thread.
struct KeptInk {
    dir: PathBuf,
    kept: Option<Kept>,
    /// The inks this run started in, until its first look ends.
    started: Option<Inks>,
    looked: bool,
}

impl KeptInk {
    fn read() -> Self {
        let dir = taskbar_guard::paths::data_dir();
        let kept = tone_kept::read(&dir);
        Self {
            dir,
            kept,
            started: None,
            looked: false,
        }
    }

    /// The screen the last run's dock was on, if it is still there.
    fn screen(&self) -> Option<Rect> {
        let [left, top, right, bottom] = self.kept.as_ref()?.picked_for.screen;
        let screen = Rect {
            left,
            top,
            right,
            bottom,
        };
        monitor::all().contains(&screen).then_some(screen)
    }

    /// Whether the kept ink will likely hold when the dock is placed: asked
    /// as the thread starts, when the Scene is not known yet. Then nothing
    /// is read ahead, so the dock's first ask is answered at once.
    fn likely(&self) -> bool {
        let (Some(kept), Some(screen)) = (self.kept.as_ref(), self.screen()) else {
            return false;
        };
        let Ok(shown) = wallpaper::shown_on(screen) else {
            return false;
        };
        let mut now = picked_for(&shown, screen, theme::apps_use_dark());
        now.scene.clone_from(&kept.picked_for.scene);
        tone_kept::inks(Some(kept), &now, auto()).is_some()
    }

    /// The dock asks for its first look: where Windows shows what the kept
    /// ink was picked for, the dock starts in it, before the picture is
    /// read. Asking Windows takes a few milliseconds. `true` on a run's
    /// first look.
    fn first_look(&mut self, app: &AppHandle, request: Request) -> bool {
        if std::mem::replace(&mut self.looked, true) {
            return false;
        }
        let inks = self.kept.as_ref().and_then(|kept| {
            let shown = wallpaper::shown_on(request.monitor).ok()?;
            let now = picked_for(&shown, request.monitor, theme::apps_use_dark());
            tone_kept::inks(Some(kept), &now, auto())
        });
        let Some(inks) = inks else {
            crate::glass::before_a_look(app);
            return true;
        };
        // What the windows have until now: Windows' app theme.
        let before = (current(), dock());
        CURRENT.store(code(inks.desk), Ordering::SeqCst);
        DOCK_STARTS.store(code(inks.dock), Ordering::SeqCst);
        self.started = Some(inks);
        info!(
            dock = ?inks.dock,
            desk = ?inks.desk,
            "tone: the dock starts in the ink it picked last time"
        );
        if (inks.desk, inks.dock) != before {
            let handle = app.clone();
            let redraw = inks.dock != before.1;
            let handed = Instant::now();
            let _ = app.run_on_main_thread(move || start_in(&handle, redraw, handed));
        }
        true
    }

    /// A look has ended. The first one confirms the inks the run started
    /// in, or corrects them; and the pick is written down for the next
    /// start when it, or what it was made for, is not what the file holds.
    /// `settled` gives the dock's own ink once the main thread has settled
    /// it.
    fn looked(
        &mut self,
        screen: Rect,
        sampler: &Sampler,
        pick: Pick,
        settled: Option<Receiver<Tone>>,
    ) {
        let started = self.started.take();
        // A wallpaper that could not be read follows Windows' app theme,
        // as it always did, and is no pick to keep.
        let keeps = auto() && pick.reason != Reason::UnreadFollowsWindows;
        let dock = settled
            .filter(|_| keeps || started.is_some())
            .and_then(|settled| settled.recv_timeout(SETTLE_WAIT).ok())
            .or_else(crate::glass::dock_on_wallpaper);
        if let Some(was) = started {
            let now = Inks {
                desk: pick.tone,
                dock: dock.unwrap_or(pick.tone),
            };
            if was != now {
                info!(
                    was = ?was.dock,
                    now = ?now.dock,
                    desk_was = ?was.desk,
                    desk_now = ?now.desk,
                    reason = ?pick.reason,
                    "tone: kept ink corrected"
                );
            }
        }
        let (true, Some(dock), Some((shown, _))) = (keeps, dock, sampler.last()) else {
            return;
        };
        let picked = Kept {
            picked_for: picked_for(shown, screen, pick.apps_dark),
            dark: pick.tone.is_dark(),
            dock_dark: dock.is_dark(),
            reason: format!("{:?}", pick.reason),
        };
        if tone_kept::changed(self.kept.as_ref(), &picked) {
            if let Err(err) = tone_kept::keep(&self.dir, &picked) {
                debug!(%err, "tone: the pick could not be written down");
            }
            self.kept = Some(picked);
        }
    }
}

/// The windows take the inks the run starts in. Main thread. The dock's
/// look is settled by the first look, as always. `handed` is when the tone
/// thread handed the inks out: the main thread is making windows then, and
/// the log says how long this waited for it.
fn start_in(app: &AppHandle, redraw: bool, handed: Instant) {
    let windows = app.webview_windows();
    for window in windows.values() {
        give(window, current());
    }
    crate::glass::dock_starts(app);
    if redraw {
        crate::dock::tone_changed();
    }
    let ms = u64::try_from(handed.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(
        ms,
        windows = windows.len(),
        "tone: the windows took the kept ink"
    );
}

/// Puts this thread ahead of the ones beside it (`true`), or back with them.
/// On the very first start everything is read at once, and the picture took
/// 2.7 s in place of the 0.1 s it takes on the next one: the dock waits for
/// it (KD-561).
fn hurry(on: bool) {
    let priority = if on {
        THREAD_PRIORITY_ABOVE_NORMAL
    } else {
        THREAD_PRIORITY_NORMAL
    };
    // SAFETY: a pseudo-handle for the calling thread; nothing to free.
    let this = unsafe { GetCurrentThread() };
    // SAFETY: changes only the calling thread's own priority.
    if let Err(err) = unsafe { SetThreadPriority(this, priority) } {
        debug!(%err, on, "tone: priority not changed");
    }
}

/// The main thread applies a look (`apply`), and says the dock's own ink
/// once it is settled.
/// `timed`: a new wallpaper's wake-up, and the log says when its windows
/// were told.
fn settle(app: &AppHandle, tone: Option<Tone>, timed: Option<Timed>) -> Option<Receiver<Tone>> {
    let (told, settled) = channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        apply(&handle, tone);
        if let Some(timed) = timed {
            timed.told();
        }
        // From here on the dock has a look of its own.
        DOCK_STARTS.store(0, Ordering::SeqCst);
        // On the wallpaper: over a window the dock may have that window's
        // ink, which is not the one to start in next time (KD-404).
        let _ = told.send(crate::glass::dock_on_wallpaper().unwrap_or_else(dock));
    })
    .ok()?;
    Some(settled)
}

/// The run's first read of the picture, before the dock asks for its look.
fn read_first(sampler: &mut Sampler, ink: &KeptInk) {
    let Some(screen) = ink
        .screen()
        .or_else(|| primary_monitor().map(|(screen, _)| screen))
    else {
        return;
    };
    let began = Instant::now();
    #[cfg(feature = "bench")]
    std::thread::sleep(crate::bench::slow_wallpaper());
    hurry(true);
    let _ = sampler.behind(screen, screen);
    hurry(false);
    let ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    debug!(
        ms,
        "tone: the wallpaper was read ahead of the dock's first look"
    );
}

fn run(app: &AppHandle, requests: &Receiver<(Request, Why)>) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut sampler = Sampler::default();
    sampler.fine = wants_fine();
    let mut ink = KeptInk::read();
    // A run's first read of a picture's pixels is the slow one (KD-357).
    // Where no kept ink is likely to hold it is under way before the dock
    // is placed: the same work, a little earlier. The dock may be drawn
    // before it ends, so it starts in glass that reads over anything.
    let likely = ink.likely();
    if !likely {
        crate::glass::before_a_look(app);
        read_first(&mut sampler, &ink);
    }
    while let Ok((mut request, mut why)) = requests.recv() {
        // A burst of requests (a broadcast storm, a drag across monitors):
        // only the latest matters.
        while let Ok((newer, also)) = requests.try_recv() {
            request = newer;
            if also == Why::Told {
                why = also;
            }
        }
        if why == Why::IfAnother {
            if !sampler.is_other(request.monitor) {
                continue;
            }
            mark(Change::Windows);
        }
        let first = ink.first_look(app, request);
        let changed = CHANGED.lock().ok().and_then(|mut changed| changed.take());
        let asked = Instant::now();
        let reads = sampler.reads();
        sampler.fine = wants_fine();
        let behind = sampler.behind(request.monitor, request.area);
        let read = asked.elapsed();
        let apps_dark = theme::apps_use_dark();
        let look = desk_look(crate::glass::settings(), behind, apps_dark);
        let (tone, reason, contrast) = (look.tone, look.reason, look.contrast);
        let Request { monitor, area } = request;
        let again = crate::glass::looked(app, &sampler, monitor, area, tone);
        // The fine copy is the glass's, while it makes the desk; never kept.
        sampler.forget_fine();
        let toned = CURRENT.swap(code(tone), Ordering::SeqCst) != code(tone);
        // A new picture: each step's time, once (KD-422). `waited_ms` is
        // from the wake-up to this thread's turn.
        let timed = changed.map(|(by, at)| {
            let waited_ms = ms(asked.saturating_duration_since(at));
            let (read_ms, worked_ms) = (ms(read), ms(asked.elapsed().saturating_sub(read)));
            let new = sampler.reads() != reads;
            if new {
                info!(
                    by = by.by(),
                    waited_ms,
                    read_ms,
                    worked_ms,
                    ?tone,
                    "tone: a new wallpaper, step by step"
                );
            }
            Timed {
                at,
                read: new,
                took: match by {
                    Change::Kaleo(took) => took,
                    Change::Windows => None,
                },
                ink: format!("waited={waited_ms} read={read_ms} worked={worked_ms}"),
                worked: Instant::now(),
            }
        });
        // A run's first pick is always said, also where the dock started
        // in that very ink.
        if toned || first {
            info!(
                ?tone,
                ?reason,
                light_contrast = contrast[0],
                dark_contrast = contrast[1],
                apps_dark,
                "tone: picked"
            );
        } else {
            debug!(?tone, ?reason, ?contrast, "tone: unchanged");
        }
        // A run's first look gives every window its tone, changed or not:
        // one that was being made while the kept ink was handed out was
        // not among the app's windows yet.
        let settled = if toned || again || first {
            settle(app, (toned || first).then_some(tone), timed)
        } else {
            // Nothing to tell: the look is the one there is.
            if let Some(timed) = timed {
                timed.told();
            }
            None
        };
        let pick = Pick {
            tone,
            reason,
            apps_dark,
        };
        ink.looked(monitor, &sampler, pick, settled);
    }
}

/// Gives every web view a new `tone`, and lets the dock and the widgets see
/// whether they can be read where they are.
fn apply(app: &AppHandle, tone: Option<Tone>) {
    if let Some(tone) = tone {
        for window in app.webview_windows().values() {
            give(window, tone);
        }
        crate::settings_window::tone_changed();
    }
    settle_dock(app, None);
    crate::widgets::desk_changed();
    // They lie over whatever is there, and read the screen for it: over the
    // bare desktop that is a new picture now (KD-441).
    crate::island::desk_changed();
    crate::notifications::desk_changed();
}

/// The desk's `tone`, for every page at once: the windows share one profile,
/// and its scheme is that of the last one told.
fn give(window: &WebviewWindow, tone: Tone) {
    if let Err(err) = window.set_theme(Some(theme_for(tone))) {
        warn!(%err, label = window.label(), "tone: a window kept its old tone");
    }
}

/// The dock looks whether it can be read, with the widgets `docked` in it
/// (`None`: the ones it had). Its page is told its tone with its glass, and
/// its shadow takes it. Main thread.
pub fn settle_dock(app: &AppHandle, docked: Option<Vec<WidgetKind>>) {
    if settle_dock_in_place(app, docked) {
        crate::dock::tone_changed();
    }
}

/// [`settle_dock`] for the dock's controller itself, which can't be asked
/// from within its own work: `true` where its tone changed, and it draws
/// its shadow again. Main thread.
pub fn settle_dock_in_place(app: &AppHandle, docked: Option<Vec<WidgetKind>>) -> bool {
    let toned = crate::glass::settle_dock(app, docked);
    // Other apps' tray icons are judged against the dock's glass as it is
    // now: a new wallpaper, style or guard can change that without the
    // tone changing.
    crate::tray_icons::look_changed();
    toned
}

/// The dock's own tone: the one it was looked at in, before that the one
/// kept from the last run, or the desk's.
pub fn dock() -> Tone {
    crate::glass::dock_tone()
        .or_else(dock_starts)
        .unwrap_or_else(current)
}

/// The dock's own ink from the last run, until it is looked at in this one.
pub fn dock_starts() -> Option<Tone> {
    coded(DOCK_STARTS.load(Ordering::SeqCst))
}

fn theme_for(tone: Tone) -> Theme {
    if tone.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    }
}

/// The desk's tone now: the picked one, or the one kept from the last run;
/// Windows' app theme before either or if the thread could not start.
pub fn current() -> Tone {
    coded(CURRENT.load(Ordering::SeqCst)).unwrap_or_else(|| {
        let apps_dark = theme::apps_use_dark();
        let asked = crate::glass::settings().tone.asked(apps_dark);
        asked.unwrap_or(Tone::from_dark(apps_dark))
    })
}

/// The theme a window starts with, if it is made later (the previews, a
/// menu, the dock's page after it was lost): the desk's for every one of
/// them, as making it gives that theme to all the pages there are.
pub fn window_theme() -> Theme {
    theme_for(current())
}

/// A window is built, with the theme `took` (`window_theme`, asked before
/// its making). The making runs other main-thread tasks while it waits,
/// and the window is among the app's windows only once it is made: a tone
/// handed out in between passed it by. It takes its tone once more. Main
/// thread, right after the making.
pub fn built<R: tauri::Runtime>(window: &WebviewWindow<R>, took: Option<Theme>) {
    let now = window_theme();
    if took == Some(now) {
        return;
    }
    info!(
        label = window.label(),
        ?now,
        "tone: a window made while the tone changed takes it now"
    );
    if let Err(err) = window.set_theme(Some(now)) {
        warn!(%err, label = window.label(), "tone: a window kept its old tone");
    }
}

/// A cell's side at `scale`, in pixels.
pub fn cell(scale: f64) -> u32 {
    u32::try_from(to_px(CELL_DIP, scale)).unwrap_or(16).max(1)
}

/// The look for a popup about to show at `rect` (physical pixels): read
/// from the screen there, which must not hold the popup itself (it is
/// hidden or veiled). In Auto it has the tone of what it opens `from`, with
/// as much guard as its texts need there, and full guard if the screen
/// can't be read. While the surfaces are solid the popup is too. Where
/// Windows' blur stays black, the popups that have it are solid as well
/// (`popup_blur`). `what` is the popup's name: its own texts are the ones
/// that have to be read there. Main thread, which stands still for the
/// reading: two or three frames on a PC without a graphics card. A popup
/// whose page has to draw meanwhile reads elsewhere (`read_behind`, then
/// `take`).
pub fn look_behind(rect: Rect, scale: f64, what: &'static str, from: OpensFrom) -> GlassLook {
    solid_look(from).unwrap_or_else(|| take(rect, what, read_behind(rect, scale, what, from)))
}

/// [`look_behind`] for a window that has its tone already, from the
/// wallpaper: Settings (KD-449). Only its blur is judged by what is there.
pub fn look_behind_toned(rect: Rect, scale: f64, what: &'static str, dark: bool) {
    if solid_look(OpensFrom::Itself).is_some() {
        return;
    }
    let started = Instant::now();
    let cell = cell(scale);
    let cells = screen::cells_in(rect, cell);
    let settings = GlassSettings {
        tone: if dark {
            ToneChoice::Dark
        } else {
            ToneChoice::Light
        },
        ..crate::glass::settings()
    };
    let seen = pick_with(settings, scale, cells, (what, OpensFrom::Itself), started);
    take(rect, what, seen);
}

/// The look of every popup while the surfaces are solid: nothing behind it
/// has to be read.
pub fn solid_look(from: OpensFrom) -> Option<GlassLook> {
    crate::solid::wanted().then(|| from.bare())
}

/// What a popup opens from. In Auto it takes that one's tone, whatever is
/// behind it, and more glass where it can't be read so (KD-448).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpensFrom {
    /// The dock: its menus, the previews, the tooltip, an icon dragged off
    /// it and the panels.
    Dock,
    /// The desktop, whose tone its widgets have: a widget's menu, and
    /// Alt+Tab and a toast, which came Light over a dark picture's bright
    /// spots (KD-568, KD-569).
    Desk,
    /// Nothing: a window that hands in its own tone (Settings), and the
    /// Island, which picks its own (`island::look`).
    Itself,
}

impl OpensFrom {
    /// The tone it hands on.
    fn tone(self) -> Option<Tone> {
        match self {
            Self::Dock => Some(dock()),
            Self::Desk => Some(current()),
            Self::Itself => None,
        }
    }

    /// The look of what opens from it before anything behind it is known.
    pub fn bare(self) -> GlassLook {
        GlassLook {
            dark: self.tone().unwrap_or_else(current).is_dark(),
            guard: 0,
            help: 0,
        }
    }
}

/// What a popup's place on the screen was read as, and the look picked for
/// it there.
pub struct Seen {
    cell: u32,
    cells: Vec<Linear>,
    look: GlassLook,
}

/// Nothing could be read: guard, which reads on anything, in the tone of
/// what it opens from, or in Windows' app theme.
pub fn unread(scale: f64, what: &'static str, from: OpensFrom) -> Seen {
    pick(scale, Vec::new(), (what, from), Instant::now())
}

/// Reads the screen for the popup `what` at `rect`. Any thread; `take` has
/// the rest.
pub fn read_behind(rect: Rect, scale: f64, what: &'static str, from: OpensFrom) -> Seen {
    let started = Instant::now();
    let cells = screen::cells_in(rect, cell(scale));
    pick(scale, cells, (what, from), started)
}

fn pick(
    scale: f64,
    cells: Vec<Linear>,
    popup: (&'static str, OpensFrom),
    started: Instant,
) -> Seen {
    let (what, from) = popup;
    let settings = crate::glass::settings();
    let settings = from
        .tone()
        .map_or(settings, |tone| settings.opened_from(tone));
    pick_with(settings, scale, cells, (what, from), started)
}

fn pick_with(
    settings: GlassSettings,
    scale: f64,
    cells: Vec<Linear>,
    (what, from): (&'static str, OpensFrom),
    started: Instant,
) -> Seen {
    let apps_dark = theme::apps_use_dark();
    let PopupLook { look, worst } = popup_look_drawn(
        settings,
        &cells,
        apps_dark,
        what,
        crate::glass::scene(),
        scale,
    );
    let read_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    debug!(
        what,
        tone = ?look.tone,
        guard = look.guard.is_some(),
        worst,
        ?from,
        percent = look.guard,
        cells = cells.len(),
        read_us,
        "popup tone: picked"
    );
    let look = GlassLook {
        dark: look.tone.is_dark(),
        guard: look.guard.unwrap_or(0),
        help: look.help,
    };
    Seen {
        cell: cell(scale),
        cells,
        look,
    }
}

/// The popup `what` at `rect` takes the look that was `seen` for it. Main
/// thread.
pub fn take(rect: Rect, what: &'static str, seen: Seen) -> GlassLook {
    let Seen { cell, cells, look } = seen;
    let look = crate::popup_blur::look(what, look);
    crate::popup_blur::behind(what, rect, cell, cells, look);
    look
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kaleo's own moon, dark with a bright rim through it, and a window that
    /// is all light: on a Dark desk Alt+Tab is Dark over both (KD-568), and
    /// so is a toast (KD-569).
    #[test]
    fn alt_tab_and_a_toast_on_auto_have_the_desks_tone_whatever_is_behind_them() {
        CURRENT.store(code(Tone::Dark), Ordering::SeqCst);
        let moon = std::iter::repeat_n([9, 18, 42], 19).chain([[255, 214, 140]]);
        let window = std::iter::repeat_n([250; 3], 20);
        for cells in [moon.collect::<Vec<[u8; 3]>>(), window.collect()] {
            let cells: Vec<Linear> = cells.into_iter().map(Linear::from_rgb).collect();
            for (what, from) in [
                ("switcher", crate::switcher::FROM),
                ("toast", crate::notifications::FROM),
            ] {
                let look = |from| pick(1.0, cells.clone(), (what, from), Instant::now()).look;
                assert!(look(from).dark, "{what}");
                // One with a tone of its own turns there, or this says nothing.
                assert!(!look(OpensFrom::Itself).dark, "{what}");
            }
        }
    }
}
