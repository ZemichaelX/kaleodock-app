//! Measurement build only (`--features bench`, used by CI). Adds surfaces and
//! WebView2 options chosen by the `KALEO_BENCH` variable, so CI can measure
//! what each window architecture costs before we commit to one. Example:
//! `KALEO_BENCH=webviews=1,renderer-limit`. The bench build leaves out the
//! shipped shared-renderer switches unless `renderer-limit` is given, so each
//! run shows what those switches save.
//!
//! Never shipped, so the Win32 setup below uses grouped unsafe blocks rather
//! than one wrapper per call.
#![allow(clippy::multiple_unsafe_ops_per_block)]

use std::cell::RefCell;

use tauri::AppHandle;
use tracing::{info, warn};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::dock::BrowserExtras;

mod parts;

/// What one bench run turns on. Independent switches, so plain bools.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Scenario {
    /// Extra web view windows, each the size of the Island.
    pub extra_webviews: u32,
    /// Keep the WebView2 memory target at Normal even when idle, to compare
    /// with the shipped Low-when-idle behaviour.
    pub memory_normal: bool,
    /// Keep only the desktop widgets' page at Normal: it repaints every
    /// second, so CI can tell what Low costs a page that is never idle.
    pub widgets_normal: bool,
    /// One renderer process shared by every web view (the shipped
    /// shared-renderer switches).
    pub renderer_limit: bool,
    /// With `renderer_limit`, only `--renderer-process-limit=1`, without
    /// `--process-per-site`: the shipped options before step 6, so CI can
    /// compare start-up and hover with and without it in one run.
    pub limit_only: bool,
    /// One native layered window the size of the Island.
    pub native_window: bool,
    /// Fault injection: panic on a worker thread three seconds after start,
    /// to prove the panic hook restores the taskbar.
    pub panic: bool,
    /// Loads the dock with a probe slot that magnifies on hover, so CI can
    /// time pointer enter to the first magnified frame.
    pub hover_probe: bool,
    /// No shadow window, so CI can measure what the shadow costs.
    pub no_shadow: bool,
    /// No apps service, so CI can measure what finding apps costs start-up.
    pub no_apps: bool,
    /// No tooltips, so CI can measure what they cost hover.
    pub no_flyout: bool,
    /// No mirrored tray icons, so CI can measure what the UI Automation
    /// client costs.
    pub no_tray_icons: bool,
    /// Nothing behind the dock's texts, and no look at whether the window
    /// there scrolled, so CI can measure what these cost.
    pub no_patches: bool,
    /// Half a second after each change of what stands behind the dock's
    /// texts its page hears the one before again, as when an answer comes
    /// late: the page has to drop it (KD-514).
    pub older_answer: bool,
    /// The dock window never clipped to its glass, so CI can measure what
    /// taking the clip off at hover costs.
    pub no_clip: bool,
    /// Fault injection: the UI thread freezes for each of [`FREEZES`], so
    /// CI can check the hang detector reports each one, its length and its
    /// stack.
    pub freeze: bool,
    /// Logs every WebView2 process and the pages each renderer holds, 20 s
    /// after start and every 5 minutes, so CI can tell what each one is.
    pub processes: bool,
    /// Emits a no-op event to the dock page 50 times a second, which the
    /// page listens to, so CI can tell whether events delivered to a page
    /// (each one a script WebView2 runs in it) grow memory on their own.
    pub storm_events: bool,
    /// The dock page calls a no-op command 50 times a second, so CI can
    /// tell whether commands (each one a request WebView2 hands the app)
    /// grow memory on their own.
    pub storm_invoke: bool,
    /// Logs each page's JavaScript heap, element count and Tauri listener
    /// count every 5 minutes, so CI can tell growth in our own pages from
    /// growth inside WebView2.
    pub page_stats: bool,
    /// Logs once what our own process's memory is made of, this long after
    /// the start: `memory-parts` after CI has read how much there is, or
    /// `memory-parts=58` after that many seconds.
    pub memory_parts: Option<std::time::Duration>,
    /// Switches Do Not Disturb as a change Kaleo makes on its own each time
    /// CI sets [`QUIET_AUTO_ON`] or [`QUIET_AUTO_OFF`], so CI can check
    /// that every exit puts such a change back. Nothing in the shipped app
    /// makes one yet.
    pub quiet_auto: bool,
    /// Never asks for Windows' own Do Not Disturb, so Kaleo's own quiet is
    /// all there is: for shots of what shows with it on, which must not wait
    /// for Windows' service.
    pub quiet_here: bool,
    /// The page process recycle on demand: setting the named event
    /// [`RECYCLE_EVENT`] acts as if the session locked and recycles 2 s
    /// later whatever the memory; [`UNLOCK_EVENT`] acts as if it unlocked.
    /// [`HIDDEN_IDLE_EVENT`] acts as if the app hid the dock and nobody
    /// touched the PC for the whole stretch the rule asks, and recycles 2 s
    /// later whatever the memory; [`SHOW_EVENT`] acts as if the app showed
    /// the dock again. CI's `recycle.ps1` sets them.
    pub recycle_now: bool,
    /// `island-hang`: [`ISLAND_HANG_EVENT`] makes the Island's page hang
    /// for half a minute, and [`ISLAND_FREEZE_EVENT`] makes the app's own
    /// thread sleep for five seconds. CI then checks a press beside the
    /// Island's surface still reaches the window behind
    /// (scripts/ci/island-pointer.ps1).
    pub island_hang: bool,
    /// `recycle-at-threshold[=MB]`: once a minute, recycle the page process
    /// whenever it has grown this many bytes past where it settled (the
    /// rule's 20 MB if no number is given), whether or not anyone can see
    /// the dock, so the long memory runs show what recycling does.
    pub recycle_at: Option<u64>,
    /// `recycle-on-lock`: a real lock or display off recycles once
    /// [`kaleo_core::recycle::HIDDEN_FOR`] has passed, whatever the memory,
    /// so a run can lock and unlock the session for real.
    pub recycle_on_lock: bool,
    /// `suspend-cue`: waits on [`SUSPEND_EVENT`] and [`RESUME_EVENT`] to
    /// hide and suspend every web view (WebView2's `TrySuspend`), then show
    /// them again, to compare what that gives back with the recycle.
    pub suspend_cue: bool,
    /// `preload-differs`: the early WebView2 environment (`preload`) gets
    /// one more browser argument than the web views, so WebView2 refuses
    /// the dock's first web view, and CI checks the second try still draws.
    pub preload_differs: bool,
    /// `toast-cue`: [`TOAST_CUE`] posts one of Kaleo's own notifications,
    /// so CI can show a toast without setting up a widget (the glitch job
    /// checks the toast's window for Windows' painting, KD-007).
    pub toast_cue: bool,
    /// `island-timer-cue`: [`ISLAND_TIMER_CUE`] starts the Island's own
    /// timer, so CI has a moment of the Island's that Windows has no part
    /// in (the full-screen job: the Island after a game is judged without
    /// Windows' Do Not Disturb, which has jobs of its own).
    pub island_timer_cue: bool,
    /// `saver-cue`: [`SAVER_ON`] and [`SAVER_OFF`] are Windows saying that
    /// energy saver went on or off, for machines without a battery (KD-214).
    pub saver_cue: bool,
    /// `start-hang`: the UI thread stops for good where the dock's web
    /// view is built, as it does when WebView2 never answers, so CI can
    /// check the watchdog ends a start with no dock (KD-065).
    pub start_hang: bool,
    /// Fault put back: the dock takes no notice when Windows says a
    /// full-screen app opened, and stays on top of it, so CI can check that
    /// the full-screen check (scripts/ci/full-screen.ps1) goes red.
    pub fullscreen_ignored: bool,
    /// Faults put back, both of KD-405: the dock asks for its place on top
    /// once and never looks whether it has it, nor asks as it comes in; and
    /// Windows' "busy" counts whatever is on the screen. So CI can
    /// check that scripts/ci/on-top.ps1 goes red.
    pub on_top_once: bool,
    /// `shell=<name>`: Windows' word on what the user is doing, given in
    /// place of its own (`kaleo_core::cover::ShellState::from_name`), so
    /// each answer can be tried: the runners always say quiet time.
    pub shell: Option<kaleo_core::cover::ShellState>,
    /// `glass-anyway`: the surfaces are glass, with Windows' blur behind
    /// the popups, even where only Microsoft's basic graphics adapters are
    /// listed and the app itself goes solid (KD-071). For CI on Windows
    /// 10's kind of shell, which draws that blur on such a machine, so the
    /// design shots still measure the glass there.
    pub glass_anyway: bool,
    /// `start-slow=MS`: the dock's web view is built this much later, as on
    /// a PC where Windows' own web view starts for the first time. The UI
    /// thread runs meanwhile (scripts/ci/starting.ps1).
    pub start_slow: std::time::Duration,
    /// `slow-wallpaper=MS`: a start with no kept ink reads the wallpaper's
    /// picture this much later: the very first one on a PC took 2.7 s
    /// (KD-561).
    pub slow_wallpaper: std::time::Duration,
    /// `slow-icons=MS`: the first icons of the dock's apps come this long
    /// after its page asked for them, as on a busy PC (KD-550).
    pub slow_icons: std::time::Duration,
    /// `slow-notes=MS`: Windows' notifications are a long list made here and
    /// answer this much later, as on the owner's PC (486 to 640 ms every
    /// time, KD-416): the runners have none, and answer at once.
    pub slow_notes: Option<std::time::Duration>,
    /// `alt-tab-late=MS`: the UI thread stands still for this long when the
    /// page has laid Kaleo's Alt+Tab out, so that Windows is given the keys
    /// with the card ready to show (KD-439).
    pub alt_tab_late: std::time::Duration,
    /// `windows-tray`: the dock shows its "Windows taskbar" tile as where
    /// it can't show other apps' tray icons (no tray it can mirror), so CI can try it
    /// on Windows 11 too (scripts/ci/windows-tray.ps1).
    pub windows_tray: bool,
    /// `no-tray-found`: the mirror finds no tray to watch and gives up at
    /// once, as it does after half a minute on a Windows whose tray is
    /// neither of the two it knows. So CI can check that the "Windows
    /// taskbar" tile then comes by itself (scripts/ci/windows-tray.ps1).
    pub no_tray_found: bool,
    /// `song-word-missing`: Windows' word that the song or its cover changed
    /// is dropped, as if it never came, so CI can check that what plays is
    /// shown all the same (scripts/ci/songs.ps1, KD-420).
    pub song_word_missing: bool,
    /// `wallpaper-unseen`: Windows' notice that another wallpaper was
    /// written down is dropped, so CI can check that the dock sees it all
    /// the same as it comes in (scripts/ci/wallpaper.ps1, KD-460).
    pub wallpaper_unseen: bool,
    /// `edge-unheard`: the page's word that the pointer has come to the
    /// hidden dock is dropped, as if the page had missed it, so CI can
    /// check that the dock comes out all the same
    /// (scripts/ci/edge-rest.ps1, KD-473).
    pub edge_unheard: bool,
    /// `island-deaf=MS`: for so long after it begins to load, the Island's
    /// page hears no look, as on a busy PC where its listening comes late, and
    /// its question for it is answered only then (KD-571).
    pub island_deaf: Option<std::time::Duration>,
    /// `island-unasked`, the fault put back: that question has no answer.
    pub island_unasked: bool,
    /// `edge-page-only`, the fault put back: Windows isn't asked where the
    /// pointer is, so CI can see that check go red.
    pub edge_page_only: bool,
}

/// The named events `quiet-auto` waits on: Do Not Disturb on, or off, as
/// Kaleo's own change.
pub const QUIET_AUTO_ON: &str = "Local\\KaleoBench.QuietAuto.On";
pub const QUIET_AUTO_OFF: &str = "Local\\KaleoBench.QuietAuto.Off";
/// And the one for "Keep it on" in a Smart moment's toast: Do Not Disturb
/// on, as the user's own wish, by the call the toast's button makes.
pub const QUIET_KEEP: &str = "Local\\KaleoBench.QuietKeep";
/// The named event `toast-cue` waits on: post one of Kaleo's own
/// notifications.
pub const TOAST_CUE: &str = "Local\\KaleoBench.Toast";
/// The named event `island-timer-cue` waits on: start the Island's own
/// timer.
pub const ISLAND_TIMER_CUE: &str = "Local\\KaleoBench.IslandTimer";
/// How long that timer is: longer than any CI job, so it never ends in
/// one.
const ISLAND_TIMER_MINUTES: u32 = 180;
/// The other named event `island-timer-cue` waits on: start the Island's
/// own timer for one minute, so that its end comes within a CI job (the
/// Island under a window comes back 10 s before it, KD-419).
pub const ISLAND_SHORT_TIMER_CUE: &str = "Local\\KaleoBench.IslandShortTimer";
const ISLAND_SHORT_TIMER_MINUTES: u32 = 1;
/// The named events `saver-cue` waits on: energy saver on, or off.
pub const SAVER_ON: &str = "Local\\KaleoBench.Saver.On";
pub const SAVER_OFF: &str = "Local\\KaleoBench.Saver.Off";

/// The named events `recycle-now` waits on (this session's namespace).
pub const RECYCLE_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchRecycle");
pub const UNLOCK_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchUnlock");
pub const HIDDEN_IDLE_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchHiddenIdle");
pub const SHOW_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchShow");
/// The named event `island-hang` waits on: the Island's page hangs for
/// half a minute (its script runs a loop), as a page that has stopped
/// answering does.
pub const ISLAND_HANG_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchIslandHang");
/// The other named event `island-hang` waits on: the app's own thread
/// sleeps for five seconds, as one that has stalled does.
pub const ISLAND_FREEZE_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchIslandFreeze");
/// The named events `suspend-cue` waits on.
pub const SUSPEND_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchSuspend");
pub const RESUME_EVENT: windows::core::PCWSTR = w!("Local\\KaleoBenchResume");
/// How long after [`RECYCLE_EVENT`] or [`HIDDEN_IDLE_EVENT`] the recycle
/// starts.
const RECYCLE_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// After how long, and for how long, the UI thread freezes with `freeze`:
/// both over the detector's 250 ms and under CI's 1 s gate.
pub const FREEZES: [(std::time::Duration, std::time::Duration); 2] = [
    (
        std::time::Duration::from_secs(6),
        std::time::Duration::from_millis(350),
    ),
    (
        std::time::Duration::from_secs(4),
        std::time::Duration::from_millis(800),
    ),
];

pub fn parse(spec: &str) -> Scenario {
    let mut scenario = Scenario::default();
    for part in spec.split(',').map(str::trim) {
        match part.split_once('=') {
            Some(("start-slow", ms)) => {
                scenario.start_slow = std::time::Duration::from_millis(ms.parse().unwrap_or(0));
            }
            Some(("slow-wallpaper", ms)) => {
                scenario.slow_wallpaper = std::time::Duration::from_millis(ms.parse().unwrap_or(0));
            }
            Some(("slow-icons", ms)) => {
                scenario.slow_icons = std::time::Duration::from_millis(ms.parse().unwrap_or(0));
            }
            Some(("slow-notes", ms)) => {
                scenario.slow_notes = ms.parse().ok().map(std::time::Duration::from_millis);
            }
            Some(("island-deaf", ms)) => {
                scenario.island_deaf = ms.parse().ok().map(std::time::Duration::from_millis);
            }
            Some(("alt-tab-late", ms)) => {
                scenario.alt_tab_late = std::time::Duration::from_millis(ms.parse().unwrap_or(0));
            }
            Some(("webviews", n)) => scenario.extra_webviews = n.parse().unwrap_or(0),
            Some(("shell", name)) => {
                scenario.shell = kaleo_core::cover::ShellState::from_name(name);
            }
            None if part == "memory-normal" => scenario.memory_normal = true,
            None if part == "widgets-normal" => scenario.widgets_normal = true,
            None if part == "renderer-limit" => scenario.renderer_limit = true,
            None if part == "limit-only" => scenario.limit_only = true,
            None if part == "native" => scenario.native_window = true,
            None if part == "panic" => scenario.panic = true,
            None if part == "hover-probe" => scenario.hover_probe = true,
            None if part == "no-shadow" => scenario.no_shadow = true,
            None if part == "no-apps" => scenario.no_apps = true,
            None if part == "no-flyout" => scenario.no_flyout = true,
            None if part == "no-tray-icons" => scenario.no_tray_icons = true,
            None if part == "no-patches" => scenario.no_patches = true,
            None if part == "older-answer" => scenario.older_answer = true,
            None if part == "no-clip" => scenario.no_clip = true,
            None if part == "freeze" => scenario.freeze = true,
            None if part == "processes" => scenario.processes = true,
            None if part == "storm-events" => scenario.storm_events = true,
            None if part == "storm-invoke" => scenario.storm_invoke = true,
            None if part == "page-stats" => scenario.page_stats = true,
            None if part == "memory-parts" => scenario.memory_parts = Some(parts::AFTER),
            Some(("memory-parts", seconds)) => {
                scenario.memory_parts = seconds.parse().ok().map(std::time::Duration::from_secs);
            }
            None if part == "quiet-auto" => scenario.quiet_auto = true,
            None if part == "quiet-here" => scenario.quiet_here = true,
            None if part == "recycle-now" => scenario.recycle_now = true,
            None if part == "island-hang" => scenario.island_hang = true,
            None if part == "recycle-on-lock" => scenario.recycle_on_lock = true,
            None if part == "suspend-cue" => scenario.suspend_cue = true,
            None if part == "preload-differs" => scenario.preload_differs = true,
            None if part == "toast-cue" => scenario.toast_cue = true,
            None if part == "island-timer-cue" => scenario.island_timer_cue = true,
            None if part == "saver-cue" => scenario.saver_cue = true,
            None if part == "start-hang" => scenario.start_hang = true,
            None if part == "fullscreen-ignored" => scenario.fullscreen_ignored = true,
            None if part == "on-top-once" => scenario.on_top_once = true,
            None if part == "glass-anyway" => scenario.glass_anyway = true,
            None if part == "windows-tray" => scenario.windows_tray = true,
            None if part == "no-tray-found" => scenario.no_tray_found = true,
            None if part == "song-word-missing" => scenario.song_word_missing = true,
            None if part == "wallpaper-unseen" => scenario.wallpaper_unseen = true,
            None if part == "island-unasked" => scenario.island_unasked = true,
            None if part == "edge-unheard" => scenario.edge_unheard = true,
            None if part == "edge-page-only" => scenario.edge_page_only = true,
            None if part == "recycle-at-threshold" => {
                scenario.recycle_at = Some(kaleo_core::recycle::RECYCLE_ABOVE);
            }
            Some(("recycle-at-threshold", mb)) => {
                scenario.recycle_at = mb
                    .parse::<u64>()
                    .ok()
                    .and_then(|mb| mb.checked_mul(1 << 20));
            }
            _ => {}
        }
    }
    scenario
}

fn scenario() -> Scenario {
    std::env::var("KALEO_BENCH")
        .map(|spec| parse(&spec))
        .unwrap_or_default()
}

/// WebView2 options a bench run adds, to measure each one: `off=A+B`
/// (Chromium features to disable), `on=A+B` (features to enable) and
/// `switch=--a+--b=1` (command line switches).
pub fn parse_extras(spec: &str) -> BrowserExtras {
    let mut extras = BrowserExtras::default();
    for part in spec.split(',').map(str::trim) {
        let (list, values) = match part.split_once('=') {
            Some(("off", values)) => (&mut extras.off, values),
            Some(("on", values)) => (&mut extras.on, values),
            Some(("switch", values)) => (&mut extras.switches, values),
            _ => continue,
        };
        list.extend(
            values
                .split('+')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
        );
    }
    extras
}

pub fn browser_extras() -> BrowserExtras {
    std::env::var("KALEO_BENCH")
        .map(|spec| parse_extras(&spec))
        .unwrap_or_default()
}

/// The shared-renderer switches a bench run takes: none unless asked, so the
/// comparison shows what they save; with `limit-only`, the limit alone.
pub fn shared_renderer() -> &'static [&'static str] {
    let scenario = scenario();
    match (scenario.renderer_limit, scenario.limit_only) {
        (false, _) => &[],
        (true, true) => &[crate::dock::RENDERER_LIMIT],
        (true, false) => crate::dock::SHARED_RENDERER,
    }
}

pub fn preload_differs() -> bool {
    scenario().preload_differs
}

/// With `windows-tray`: the tile that holds the Windows taskbar up shows
/// on any Windows.
pub fn windows_tray() -> bool {
    scenario().windows_tray
}

/// With `no-tray-found`: the mirror gives up finding a tray at once.
pub fn no_tray_found() -> bool {
    scenario().no_tray_found
}

/// With `wallpaper-unseen`: Windows' notice of another wallpaper never comes.
pub fn wallpaper_unseen() -> bool {
    scenario().wallpaper_unseen
}

/// With `edge-unheard`: the page misses a pointer that comes to the edge.
pub fn edge_unheard() -> bool {
    scenario().edge_unheard
}

/// With `edge-page-only`: only the page says that it is there.
pub fn edge_page_only() -> bool {
    scenario().edge_page_only
}

/// When the Island's page last began to load.
static ISLAND_LOADS: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

pub fn island_loads() {
    if let Ok(mut loads) = ISLAND_LOADS.lock() {
        *loads = Some(std::time::Instant::now());
    }
}

/// With `island-deaf`: how much longer the Island's page hears no look.
pub fn island_deaf() -> Option<std::time::Duration> {
    let since = (*ISLAND_LOADS.lock().ok()?)?.elapsed();
    scenario()
        .island_deaf?
        .checked_sub(since)
        .filter(|left| !left.is_zero())
}

/// Waits until it does; `false` with `island-unasked`.
pub async fn island_hears_again() -> bool {
    if let Some(left) = island_deaf() {
        tokio::time::sleep(left).await;
    }
    !scenario().island_unasked
}

/// With `song-word-missing`: Windows' word about the song never comes.
pub fn song_word_missing() -> bool {
    scenario().song_word_missing
}

/// With `start-slow`: how much later the dock's web view is built.
pub fn start_slow() -> std::time::Duration {
    scenario().start_slow
}

/// With `slow-wallpaper`: how much later the first picture is read.
pub fn slow_wallpaper() -> std::time::Duration {
    scenario().slow_wallpaper
}

static ICONS_ASKED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// A page asked for the icons.
pub fn icons_asked() {
    let _ = ICONS_ASKED.set(std::time::Instant::now());
}

/// With `slow-icons`: holds the first icons back, on the thread that reads
/// them.
pub fn hold_icons() {
    let wait = scenario().slow_icons;
    if wait.is_zero() {
        return;
    }
    for _ in 0..1000 {
        if ICONS_ASKED
            .get()
            .is_some_and(|asked| asked.elapsed() >= wait)
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// With `alt-tab-late`: holds the UI thread up, the switcher laid out.
pub fn alt_tab_late() {
    std::thread::sleep(scenario().alt_tab_late);
}

/// With `slow-notes`: a long list in place of what Windows holds, after its
/// wait. Call it off the UI thread, as Windows' own read is.
pub fn slow_notes() -> Option<Vec<kaleo_core::notifications::WindowsNote>> {
    let wait = scenario().slow_notes?;
    std::thread::sleep(wait);
    Some(
        (0..24)
            .map(|at| kaleo_core::notifications::WindowsNote {
                id: 9000 + at,
                app: format!("Fieldnote {}", at / 2 + 1),
                app_id: String::new(),
                title: format!("Message {}", at + 1),
                body: "Pricing page copy is in.".to_owned(),
                // All of them old, so no age changes while it is filmed.
                at_ms: 1_700_000_000_000 - u64::from(at) * 60_000,
            })
            .collect(),
    )
}

/// With `start-hang`: never returns, as a dock whose web view never comes.
pub fn hang_if_asked() {
    if scenario().start_hang {
        tracing::warn!("bench: the start hangs where the dock's web view is built");
        loop {
            std::thread::park();
        }
    }
}

pub fn recycle_on_lock() -> bool {
    scenario().recycle_on_lock
}

pub fn keep_memory_normal() -> bool {
    scenario().memory_normal
}

pub fn keep_widgets_normal() -> bool {
    scenario().widgets_normal
}

pub fn no_shadow() -> bool {
    scenario().no_shadow
}

pub fn no_flyout() -> bool {
    scenario().no_flyout
}

pub fn no_apps() -> bool {
    scenario().no_apps
}

pub fn no_tray_icons() -> bool {
    scenario().no_tray_icons
}

pub fn no_patches() -> bool {
    scenario().no_patches
}

pub fn older_answer() -> bool {
    scenario().older_answer
}

pub fn no_clip() -> bool {
    scenario().no_clip
}

pub fn fullscreen_ignored() -> bool {
    scenario().fullscreen_ignored
}

pub fn on_top_once() -> bool {
    scenario().on_top_once
}

pub fn glass_anyway() -> bool {
    scenario().glass_anyway
}

/// The dock page, with the hover probe and the storms when asked.
pub fn dock_page() -> String {
    page_for(&scenario())
}

fn page_for(scenario: &Scenario) -> String {
    let mut query = Vec::new();
    if scenario.hover_probe {
        query.push("probe");
    }
    if scenario.storm_events {
        query.push("storm=events");
    }
    if scenario.storm_invoke {
        query.push("storm=invoke");
    }
    if query.is_empty() {
        "index.html".to_owned()
    } else {
        format!("index.html?{}", query.join("&"))
    }
}

/// The event the dock page listens to with `storm-events`.
pub const STORM_EVENT: &str = "kaleo-bench-storm";
/// How often a storm sends: 50 times a second.
const STORM_EVERY: std::time::Duration = std::time::Duration::from_millis(20);

const ISLAND_W: i32 = 360;
const ISLAND_H: i32 = 80;

pub fn start(app: &AppHandle) {
    let scenario = scenario();
    info!(?scenario, "bench scenario");
    #[cfg(windows)]
    if let Some(state) = scenario.shell {
        info!(
            state = state.name(),
            "bench: Windows' word on full screen is given"
        );
        kaleo_core::win::cover::answer_as(Some(state));
    }
    #[cfg(windows)]
    if scenario.on_top_once {
        kaleo_core::win::cover::busy_always(true);
    }
    for index in 0..scenario.extra_webviews {
        let built = crate::surfaces::build(
            crate::surfaces::builder(
                app,
                format!("bench-{index}"),
                "bench.html",
                "Kaleo bench surface",
            )
            .inner_size(f64::from(ISLAND_W), f64::from(ISLAND_H))
            .position(f64::from(400 + index * 20), 8.0)
            .visible(true),
        );
        if let Err(err) = built {
            warn!(%err, "bench web view failed");
        }
    }
    if scenario.native_window {
        NATIVE.set(NativeSurface::create());
    }
    if scenario.freeze {
        let app = app.clone();
        let started = std::thread::Builder::new()
            .name("bench-freeze".into())
            .spawn(move || {
                for (after, length) in FREEZES {
                    std::thread::sleep(after);
                    if let Err(err) = app.run_on_main_thread(move || freeze_ui(length)) {
                        warn!(%err, "bench: could not freeze the UI thread");
                    }
                }
            });
        if let Err(err) = started {
            warn!(%err, "bench: no freeze thread");
        }
    }
    if scenario.processes {
        every_five_minutes(app, "bench-processes", 20, log_processes);
    }
    if scenario.storm_events {
        start_event_storm(app);
    }
    if scenario.page_stats {
        every_five_minutes(app, "bench-page-stats", 30, log_page_stats);
    }
    if let Some(after) = scenario.memory_parts {
        parts::log_once(after);
    }
    if scenario.quiet_auto {
        start_quiet_cues();
    }
    if scenario.toast_cue {
        start_toast_cue();
    }
    if scenario.island_timer_cue {
        start_island_timer_cue(app);
    }
    if scenario.saver_cue {
        start_saver_cues(app);
    }
    if scenario.recycle_now {
        listen_for_recycle(app);
    }
    if scenario.island_hang {
        listen_for_island_hang(app);
    }
    if scenario.suspend_cue {
        listen_for_suspend(app);
    }
    if let Some(above) = scenario.recycle_at {
        crate::recycle::at_threshold(app, above);
    }
    if scenario.panic {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(3));
            #[allow(clippy::panic)] // Deliberate: this is the fault being tested.
            {
                panic!("bench fault injection");
            }
        });
    }
}

/// Runs `report` on the main thread `first` seconds after start, then every
/// 5 minutes, until the app ends.
fn every_five_minutes(app: &AppHandle, name: &str, first: u64, report: fn(&AppHandle)) {
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let mut wait = std::time::Duration::from_secs(first);
            loop {
                std::thread::sleep(wait);
                let on_ui = app.clone();
                if app.run_on_main_thread(move || report(&on_ui)).is_err() {
                    return;
                }
                wait = std::time::Duration::from_mins(5);
            }
        });
    if let Err(err) = started {
        warn!(%err, name, "bench: no report thread");
    }
}

/// Whether Windows' own Do Not Disturb is left out (`quiet-here`).
pub fn quiet_here() -> bool {
    scenario().quiet_here
}

/// `quiet-auto`: waits on CI's cues for the life of the process and makes
/// each one a change Kaleo makes on its own.
fn start_quiet_cues() {
    use kaleo_core::win::instance::{NamedEvent, wait_any};
    let events = match (
        NamedEvent::create(QUIET_AUTO_ON),
        NamedEvent::create(QUIET_AUTO_OFF),
        NamedEvent::create(QUIET_KEEP),
    ) {
        (Ok(on), Ok(off), Ok(keep)) => [on, off, keep],
        (Err(err), _, _) | (_, Err(err), _) | (_, _, Err(err)) => {
            warn!(%err, "bench: no Do Not Disturb cues");
            return;
        }
    };
    let started = std::thread::Builder::new()
        .name("bench-quiet".into())
        .spawn(move || {
            info!("bench: waiting for Do Not Disturb cues");
            while let Some(index) = wait_any(&[&events[0], &events[1], &events[2]]) {
                if index == 2 {
                    info!("bench: the user keeps Do Not Disturb on");
                    crate::tray::set_quiet(true);
                    continue;
                }
                let on = index == 0;
                info!(on, "bench: Kaleo switches Do Not Disturb on its own");
                crate::tray::set_quiet_auto(on);
            }
        });
    if let Err(err) = started {
        warn!(%err, "bench: no Do Not Disturb cue thread");
    }
}

/// Starts the Island's own timer each time CI sets [`ISLAND_TIMER_CUE`],
/// by the call a Scene with a timer makes.
fn start_island_timer_cue(app: &AppHandle) {
    use kaleo_core::win::instance::{NamedEvent, wait_any};
    let cues = NamedEvent::create(ISLAND_TIMER_CUE)
        .and_then(|long| Ok((long, NamedEvent::create(ISLAND_SHORT_TIMER_CUE)?)));
    let (cue, short) = match cues {
        Ok(cues) => cues,
        Err(err) => {
            warn!(%err, "bench: no Island timer cue");
            return;
        }
    };
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("bench-island-timer".into())
        .spawn(move || {
            info!("bench: waiting for Island timer cues");
            while let Some(which) = wait_any(&[&cue, &short]) {
                let minutes = if which == 0 {
                    ISLAND_TIMER_MINUTES
                } else {
                    ISLAND_SHORT_TIMER_MINUTES
                };
                info!(minutes, "bench: the Island's timer is asked for");
                crate::island::start_timer(&app, minutes, None);
            }
        });
    if let Err(err) = started {
        warn!(%err, "bench: no Island timer cue thread");
    }
}

/// `saver-cue`: each cue is what Windows' callback would bring.
fn start_saver_cues(app: &AppHandle) {
    use kaleo_core::win::instance::{NamedEvent, wait_any};
    let (on, off) = match (NamedEvent::create(SAVER_ON), NamedEvent::create(SAVER_OFF)) {
        (Ok(on), Ok(off)) => (on, off),
        (Err(err), _) | (_, Err(err)) => {
            warn!(%err, "bench: no energy saver cues");
            return;
        }
    };
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("bench-saver".into())
        .spawn(move || {
            info!("bench: waiting for energy saver cues");
            while let Some(index) = wait_any(&[&on, &off]) {
                let on = index == 0;
                info!(on, "bench: Windows says energy saver");
                // Standard, the level that only 24H2's own word has.
                kaleo_core::win::power::saver_heard(u32::from(on));
                crate::solid::saver_changed(&app);
            }
        });
    if let Err(err) = started {
        warn!(%err, "bench: no energy saver cue thread");
    }
}

/// Posts a Timer notification each time CI sets [`TOAST_CUE`].
fn start_toast_cue() {
    use kaleo_core::win::instance::{NamedEvent, wait_any};
    let cue = match NamedEvent::create(TOAST_CUE) {
        Ok(cue) => cue,
        Err(err) => {
            warn!(%err, "bench: no toast cue");
            return;
        }
    };
    let started = std::thread::Builder::new()
        .name("bench-toast".into())
        .spawn(move || {
            info!("bench: waiting for toast cues");
            while wait_any(&[&cue]).is_some() {
                info!("bench: a toast is posted");
                // With two buttons, as an alarm's toast has: the design
                // job measures the ink on them too (KD-070).
                let button = |label: &str, id: &str| kaleo_core::notifications::Action {
                    label: label.to_owned(),
                    id: id.to_owned(),
                };
                crate::notifications::post(
                    kaleo_core::notifications::Source::Timer,
                    "Timer",
                    "Time is up",
                    vec![button("Snooze", "snooze"), button("Stop", "stop")],
                );
            }
        });
    if let Err(err) = started {
        warn!(%err, "bench: no toast cue thread");
    }
}

/// `storm-events`: a no-op event to the dock page every [`STORM_EVERY`].
fn start_event_storm(app: &AppHandle) {
    use tauri::Emitter;
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("bench-storm".into())
        .spawn(move || {
            let mut sent: u64 = 0;
            loop {
                std::thread::sleep(STORM_EVERY);
                if app.emit_to(crate::DOCK_LABEL, STORM_EVENT, sent).is_err() {
                    return;
                }
                sent = sent.wrapping_add(1);
                if sent.is_multiple_of(15_000) {
                    info!(sent, "bench: storm events sent");
                }
            }
        });
    if let Err(err) = started {
        warn!(%err, "bench: no storm thread");
    }
}

/// What `page-stats` reads in each page: the JavaScript heap (precise with
/// `--enable-precise-memory-info`), the elements, the window's properties,
/// the event listeners Tauri holds for the page and its pending callbacks,
/// and how many events or commands of a storm reached it (src/bench/storm.ts).
const PAGE_STATS: &str = r"(() => {
  const memory = performance.memory;
  const listeners = window.__internal_unstable_listeners_object_id__;
  const callbacks = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.callbacks;
  return JSON.stringify({
    heapKB: memory ? Math.round(memory.usedJSHeapSize / 1024) : null,
    heapTotalKB: memory ? Math.round(memory.totalJSHeapSize / 1024) : null,
    elements: document.getElementsByTagName('*').length,
    windowKeys: Object.getOwnPropertyNames(window).length,
    tauriListeners: listeners ? Object.getOwnPropertyNames(listeners).reduce((n, e) => n + Object.getOwnPropertyNames(listeners[e]).length, 0) : 0,
    tauriCallbacks: callbacks ? callbacks.size : null,
    storm: window.kaleoStorm === undefined ? null : window.kaleoStorm,
  });
})()";

/// Logs [`PAGE_STATS`] for the dock page and the popups' page. Main thread.
fn log_page_stats(app: &AppHandle) {
    use tauri::Manager;
    use webview2_com::ExecuteScriptCompletedHandler;
    use windows::core::HSTRING;

    for label in [crate::DOCK_LABEL, crate::popups::LABEL] {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        let _ = window.with_webview(move |webview| {
            let handler = ExecuteScriptCompletedHandler::create(Box::new(move |result, json| {
                match result {
                    Ok(()) => info!(page = label, stats = %json, "bench: page stats"),
                    Err(err) => warn!(page = label, %err, "bench: page stats not read"),
                }
                Ok(())
            }));
            // SAFETY: a COM call on the live controller, on the UI thread
            // where `with_webview` runs this closure.
            let core = unsafe { webview.controller().CoreWebView2() };
            let asked = core.and_then(|core| {
                // SAFETY: as above, on the controller's own web view; the
                // script and the handler live until the call returns.
                unsafe { core.ExecuteScript(&HSTRING::from(PAGE_STATS), &handler) }
            });
            if let Err(err) = asked {
                warn!(page = label, %err, "bench: page stats not asked");
            }
        });
    }
}

/// Logs every WebView2 process the dock's environment runs and its kind,
/// then, for a renderer, the pages it holds. Main thread. Two calls, each
/// logged before the next is made: the plain list (`GetProcessInfos`) and
/// the page detail (`GetProcessExtendedInfos`), so a fault in either one
/// still leaves the other's lines and the crash dump names which it was.
fn log_processes(app: &AppHandle) {
    use tauri::Manager;
    use webview2_com::GetProcessExtendedInfosCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_KIND, ICoreWebView2_2, ICoreWebView2Environment8,
        ICoreWebView2Environment13,
    };
    use windows::core::{BOOL, Interface, PWSTR};

    let Some(dock) = app.get_webview_window(crate::DOCK_LABEL) else {
        return;
    };
    let _ = dock.with_webview(|webview| {
        // SAFETY: COM calls on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        let environment = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_2>())
                .and_then(|core| core.Environment())
        };
        let environment = match environment {
            Ok(environment) => environment,
            Err(err) => {
                warn!(%err, "bench: no WebView2 environment");
                return;
            }
        };
        let listed = environment
            .cast::<ICoreWebView2Environment8>()
            .and_then(|environment| {
                // SAFETY: a COM call on the live environment, UI thread.
                let infos = unsafe { environment.GetProcessInfos() }?;
                let mut count = 0;
                // SAFETY: on the collection WebView2 just returned; the out
                // pointer is a local.
                unsafe { infos.Count(&raw mut count) }?;
                for index in 0..count {
                    let (mut pid, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND::default());
                    // SAFETY: as above, on an item of that collection.
                    let process = unsafe { infos.GetValueAtIndex(index) }?;
                    // SAFETY: as above; the out pointer is a local.
                    unsafe { process.ProcessId(&raw mut pid) }?;
                    // SAFETY: as above; the out pointer is a local.
                    unsafe { process.Kind(&raw mut kind) }?;
                    info!(pid, kind = kind.0, "bench: WebView2 process");
                }
                Ok(())
            });
        if let Err(err) = listed {
            warn!(%err, "bench: no WebView2 process list");
        }
        info!("bench: WebView2 pages, asking");
        let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(|result, infos| {
            result?;
            let Some(infos) = infos else {
                return Ok(());
            };
            let mut count = 0;
            // SAFETY: on the live collection WebView2 handed us; the out
            // pointer is a local.
            unsafe { infos.Count(&raw mut count) }?;
            for index in 0..count {
                let mut pid = 0;
                let mut pages = Vec::new();
                // SAFETY: as above, on an item of that collection.
                let info = unsafe { infos.GetValueAtIndex(index) }?;
                // SAFETY: as above.
                let process = unsafe { info.ProcessInfo() }?;
                // SAFETY: as above; the out pointer is a local.
                unsafe { process.ProcessId(&raw mut pid) }?;
                // SAFETY: as above.
                let frames = unsafe { info.AssociatedFrameInfos() }?;
                // SAFETY: as above.
                let frames = unsafe { frames.GetIterator() }?;
                let mut more = BOOL::default();
                // SAFETY: as above; the out pointer is a local.
                unsafe { frames.HasCurrent(&raw mut more) }?;
                while more.as_bool() {
                    // SAFETY: the iterator has a current item (checked above).
                    let frame = unsafe { frames.GetCurrent() }?;
                    let mut source = PWSTR::null();
                    // SAFETY: the out pointer is a local; the string is ours
                    // to free, which `take_pwstr` does.
                    unsafe { frame.Source(&raw mut source) }?;
                    pages.push(webview2_com::take_pwstr(source));
                    // SAFETY: as above; the out pointer is a local.
                    unsafe { frames.MoveNext(&raw mut more) }?;
                }
                info!(pid, ?pages, "bench: WebView2 pages");
            }
            Ok(())
        }));
        let asked = environment
            .cast::<ICoreWebView2Environment13>()
            // SAFETY: a COM call on the live environment, UI thread; WebView2
            // holds a reference to the handler until it has run.
            .and_then(|environment| unsafe { environment.GetProcessExtendedInfos(&handler) });
        if let Err(err) = asked {
            warn!(%err, "bench: no WebView2 page list");
        }
    });
}

/// Waits in the kernel for CI to set [`ISLAND_HANG_EVENT`] or
/// [`ISLAND_FREEZE_EVENT`], until the app ends.
fn listen_for_island_hang(app: &AppHandle) {
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects};

    // SAFETY: auto-reset events with static names; they live as long as
    // the process (never closed: the thread below waits on them until the
    // end).
    let (Ok(hang), Ok(freeze)) = (
        unsafe { CreateEventW(None, false, false, ISLAND_HANG_EVENT) },
        unsafe { CreateEventW(None, false, false, ISLAND_FREEZE_EVENT) },
    ) else {
        warn!("bench: no Island events");
        return;
    };
    let handles = [hang.0 as isize, freeze.0 as isize];
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bench-island".into())
        .spawn(move || {
            let events = handles.map(|handle| HANDLE(handle as *mut _));
            loop {
                // SAFETY: the handles stay open for the process's life.
                let woke = unsafe { WaitForMultipleObjects(&events, false, INFINITE) };
                let handle = app.clone();
                // The Island's window is the main thread's, and the freeze
                // is that thread's own.
                let told = if woke == WAIT_OBJECT_0 {
                    app.run_on_main_thread(move || crate::island::bench_hang(&handle))
                } else if woke.0 == WAIT_OBJECT_0.0 + 1 {
                    app.run_on_main_thread(crate::island::bench_freeze)
                } else {
                    warn!("bench: the Island events failed");
                    return;
                };
                if let Err(err) = told {
                    warn!(%err, "bench: the Island was not told");
                }
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "bench: no Island thread");
    }
}

/// Waits in the kernel for CI to set [`RECYCLE_EVENT`], [`UNLOCK_EVENT`],
/// [`HIDDEN_IDLE_EVENT`] or [`SHOW_EVENT`], until the app ends.
fn listen_for_recycle(app: &AppHandle) {
    use kaleo_core::recycle::Change;
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects};

    let mut handles = Vec::new();
    for name in [RECYCLE_EVENT, UNLOCK_EVENT, HIDDEN_IDLE_EVENT, SHOW_EVENT] {
        // SAFETY: an auto-reset event with a static name; it lives as long
        // as the process (never closed: the thread below waits on it until
        // the end).
        let Ok(event) = (unsafe { CreateEventW(None, false, false, name) }) else {
            warn!("bench: no recycle events");
            return;
        };
        handles.push(event.0 as isize);
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bench-recycle".into())
        .spawn(move || {
            let handles: Vec<HANDLE> = handles
                .iter()
                .map(|handle| HANDLE(*handle as *mut _))
                .collect();
            loop {
                // SAFETY: every handle stays open for the process's life.
                let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                match woken.0.wrapping_sub(WAIT_OBJECT_0.0) {
                    0 => crate::recycle::force(&app, RECYCLE_AFTER),
                    1 => {
                        info!("memory: bench unlock");
                        crate::recycle::sight_changed(&app, Change::Locked(false));
                    }
                    2 => crate::recycle::hidden_and_idle(&app, RECYCLE_AFTER),
                    3 => {
                        info!("memory: bench show");
                        crate::recycle::sight_changed(&app, Change::DockHidden(false));
                    }
                    _ => {
                        warn!("bench: the recycle events failed");
                        return;
                    }
                }
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "bench: no recycle thread");
    }
}

/// `suspend-cue`: waits on CI's cues for the life of the process.
fn listen_for_suspend(app: &AppHandle) {
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects};

    let mut handles = Vec::new();
    for name in [SUSPEND_EVENT, RESUME_EVENT] {
        // SAFETY: an auto-reset event with a static name; it lives as long
        // as the process (never closed: the thread below waits on it until
        // the end).
        let Ok(event) = (unsafe { CreateEventW(None, false, false, name) }) else {
            warn!("bench: no suspend events");
            return;
        };
        handles.push(event.0 as isize);
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("bench-suspend".into())
        .spawn(move || {
            let handles: Vec<HANDLE> = handles
                .iter()
                .map(|handle| HANDLE(*handle as *mut _))
                .collect();
            loop {
                // SAFETY: every handle stays open for the process's life.
                let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                let suspend = match woken.0.wrapping_sub(WAIT_OBJECT_0.0) {
                    0 => true,
                    1 => false,
                    _ => {
                        warn!("bench: the suspend events failed");
                        return;
                    }
                };
                let on_ui = app.clone();
                let _ = app.run_on_main_thread(move || {
                    for window in tauri::Manager::webview_windows(&on_ui).into_values() {
                        suspend_one(&window, suspend);
                    }
                });
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "bench: no suspend thread");
    }
}

/// Hides and suspends `window`'s web view (`suspend`), or shows and resumes
/// it. Main thread.
fn suspend_one(window: &tauri::WebviewWindow, suspend: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows::core::Interface;

    let label = window.label().to_owned();
    let _ = window.with_webview(move |webview| {
        let controller = webview.controller();
        // SAFETY: COM calls on the live controller and its web view, on the
        // UI thread where `with_webview` runs this closure.
        let visible = unsafe { controller.SetIsVisible(!suspend) };
        // SAFETY: as above.
        let core =
            unsafe { controller.CoreWebView2() }.and_then(|core| core.cast::<ICoreWebView2_3>());
        let core = match (visible, core) {
            (Ok(()), Ok(core)) => core,
            (Err(err), _) | (_, Err(err)) => {
                warn!(%err, label, suspend, "bench: suspend or resume not possible");
                return;
            }
        };
        if !suspend {
            // SAFETY: as above.
            let resumed = unsafe { core.Resume() };
            info!(label, ok = resumed.is_ok(), "bench: web view resumed");
            return;
        }
        let told = label.clone();
        let handler = TrySuspendCompletedHandler::create(Box::new(move |result, done| {
            info!(
                label = told,
                ok = result.is_ok(),
                suspended = done,
                "bench: web view suspended"
            );
            Ok(())
        }));
        // SAFETY: as above; WebView2 keeps the handler until it calls it.
        if let Err(err) = unsafe { core.TrySuspend(&handler) } {
            warn!(%err, label, "bench: TrySuspend refused");
        }
    });
}

/// The freeze itself, kept a function of its own so it names the stack.
#[inline(never)]
fn freeze_ui(length: std::time::Duration) {
    info!(ms = length.as_millis(), "bench: the UI thread freezes");
    std::thread::sleep(length);
}

thread_local! {
    static NATIVE: RefCell<Option<NativeSurface>> = const { RefCell::new(None) };
}

/// Drops the native surface at the app's exit, on the main thread while it
/// still runs. Left to the process's own end, the thread-local went in a TLS
/// callback after GDI had shut down, and the bench build ended with an
/// access violation in GDI32 (same cause as `backdrop::release`).
pub fn release() {
    drop(NATIVE.take());
}

/// A layered popup window painted once from a 32-bit bitmap: the cheapest
/// possible always-on-top surface, as a baseline against a web view.
struct NativeSurface {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

unsafe extern "system" fn native_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: default handling for every message.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl NativeSurface {
    fn create() -> Option<Self> {
        // SAFETY: each call below gets valid arguments built in this
        // function; every created object is owned by the returned value
        // and released in Drop.
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(native_proc),
                hInstance: instance.into(),
                lpszClassName: w!("KaleoBenchSurface"),
                ..Default::default()
            };
            RegisterClassW(&raw const class);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                w!("KaleoBenchSurface"),
                w!("Kaleo bench surface"),
                WS_POPUP,
                800,
                8,
                ISLAND_W,
                ISLAND_H,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            kaleo_core::win::frameless::adopt(hwnd).ok()?;
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
                    biWidth: ISLAND_W,
                    biHeight: -ISLAND_H,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                Some(dc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
            .ok()?;
            let pixels = usize::try_from(ISLAND_W * ISLAND_H).ok()?;
            // Premultiplied 50% dark grey, BGRA.
            std::slice::from_raw_parts_mut(bits.cast::<u32>(), pixels).fill(0x8010_1010);
            let previous = SelectObject(dc, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: u8::try_from(AC_SRC_OVER).ok()?,
                SourceConstantAlpha: 255,
                AlphaFormat: u8::try_from(AC_SRC_ALPHA).ok()?,
                ..Default::default()
            };
            let size = SIZE {
                cx: ISLAND_W,
                cy: ISLAND_H,
            };
            let origin = POINT::default();
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&raw const size),
                Some(dc),
                Some(&raw const origin),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(Self {
                hwnd,
                dc,
                bitmap,
                previous,
            })
        }
    }
}

impl Drop for NativeSurface {
    fn drop(&mut self) {
        // SAFETY: releases the objects created in `create`, once.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Tray tiles to show instead of what this PC has, so CI (no battery, no
/// Wi-Fi) can take the tiles' shots: `KALEO_TRAY_SAMPLE` holds a
/// `TrayView` as JSON. The seconds option still follows the settings.
pub fn tray_sample() -> Option<crate::ipc::TrayView> {
    let json = std::env::var("KALEO_TRAY_SAMPLE").ok()?;
    // A sample may leave the order out (the tray thread puts the saved one
    // in anyway).
    let sample = serde_json::from_str::<serde_json::Value>(&json).map(|mut sample| {
        if let Some(fields) = sample.as_object_mut() {
            fields
                .entry("order")
                .or_insert_with(|| serde_json::json!(["battery", "wifi", "sound", "clock"]));
        }
        sample
    });
    match sample.and_then(serde_json::from_value) {
        Ok(view) => {
            info!("tray: showing the sample from KALEO_TRAY_SAMPLE");
            Some(view)
        }
        Err(err) => {
            warn!(%err, "tray: KALEO_TRAY_SAMPLE is not a tray");
            None
        }
    }
}

/// A Control Center to show in place of this PC's, for CI's screenshots
/// (`KALEO_CONTROL_SAMPLE`, a `ControlView` as JSON): a runner has no
/// radios, battery or microphone.
pub fn control_sample() -> Option<crate::ipc::ControlView> {
    let json = std::env::var("KALEO_CONTROL_SAMPLE").ok()?;
    match serde_json::from_str(&json) {
        Ok(view) => {
            info!("control: showing the sample from KALEO_CONTROL_SAMPLE");
            Some(view)
        }
        Err(err) => {
            warn!(%err, "control: KALEO_CONTROL_SAMPLE is not a Control Center");
            None
        }
    }
}

/// A battery for the Battery widget in place of this PC's, for CI's
/// screenshots (`KALEO_BATTERY_SAMPLE`, a `BatteryWidgetView` as JSON): a
/// runner has no battery.
pub fn battery_sample() -> Option<crate::ipc::BatteryWidgetView> {
    let json = std::env::var("KALEO_BATTERY_SAMPLE").ok()?;
    match serde_json::from_str(&json) {
        Ok(view) => {
            info!("widgets: showing the battery sample from KALEO_BATTERY_SAMPLE");
            Some(view)
        }
        Err(err) => {
            warn!(%err, "widgets: KALEO_BATTERY_SAMPLE is not a battery");
            None
        }
    }
}

/// The sample tray's tooltips, with a fixed time so the shots never move:
/// 21:27 now, about 5h 10m left, full in 1h 43m, Balanced; the speakers
/// are Realtek's, the headphones Figma's Aura Buds Pro.
pub fn tray_note(
    sample: &crate::ipc::TrayView,
    tile: crate::ipc::TrayTile,
) -> Option<(String, String)> {
    use crate::ipc::TrayTile;
    use kaleo_core::notes::{self, BatteryTime, PowerMode};
    use kaleo_core::tray::{Battery, Output, Sound};
    match tile {
        TrayTile::Battery => sample.battery.map(|battery| {
            let battery = Battery {
                percent: battery.percent,
                charging: battery.charging,
                plugged: battery.plugged,
            };
            let estimates = BatteryTime {
                left: Some(310),
                to_full: Some(103),
                now: 21 * 60 + 27,
                hour12: sample.clock.hour12,
                mode: Some(PowerMode::Balanced),
                saver: false,
            };
            notes::battery(battery, estimates)
        }),
        TrayTile::Sound => sample.sound.map(|sound| {
            let sound = Sound {
                volume: sound.volume,
                muted: sound.muted,
                output: if sound.headphones {
                    Output::Headphones
                } else {
                    Output::Speakers
                },
            };
            match sound.output {
                Output::Headphones => notes::sound(sound, "Headphones", "Aura Buds Pro"),
                Output::Speakers => notes::sound(sound, "Speakers", "Realtek(R) Audio"),
            }
        }),
        TrayTile::Wifi | TrayTile::Clock => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scenarios() {
        assert_eq!(parse(""), Scenario::default());
        assert!(parse("renderer-limit,no-patches").no_patches);
        assert!(parse("renderer-limit,older-answer").older_answer);
        assert_eq!(
            parse(
                "webviews=3, memory-normal,widgets-normal,renderer-limit,limit-only,native,hover-probe,no-shadow,no-apps,no-flyout,no-tray-icons,no-clip,freeze,processes,storm-events,storm-invoke,page-stats,memory-parts,quiet-auto,quiet-here,recycle-now,island-hang,recycle-at-threshold,recycle-on-lock,suspend-cue,preload-differs,toast-cue,island-timer-cue,saver-cue,start-hang,start-slow=4000,slow-wallpaper=2600,slow-icons=1200,slow-notes=600,alt-tab-late=300,island-deaf=1500,island-unasked,windows-tray,no-tray-found,song-word-missing,wallpaper-unseen,edge-unheard,edge-page-only,fullscreen-ignored,on-top-once,shell=busy,glass-anyway"
            ),
            Scenario {
                extra_webviews: 3,
                memory_normal: true,
                widgets_normal: true,
                renderer_limit: true,
                limit_only: true,
                native_window: true,
                panic: false,
                hover_probe: true,
                no_shadow: true,
                no_apps: true,
                no_flyout: true,
                no_tray_icons: true,
                // On its own below: this line grows with every branch.
                no_patches: false,
                older_answer: false,
                no_clip: true,
                freeze: true,
                processes: true,
                storm_events: true,
                storm_invoke: true,
                page_stats: true,
                memory_parts: Some(parts::AFTER),
                quiet_auto: true,
                quiet_here: true,
                recycle_now: true,
                island_hang: true,
                recycle_at: Some(kaleo_core::recycle::RECYCLE_ABOVE),
                recycle_on_lock: true,
                suspend_cue: true,
                preload_differs: true,
                toast_cue: true,
                island_timer_cue: true,
                saver_cue: true,
                start_hang: true,
                fullscreen_ignored: true,
                on_top_once: true,
                shell: Some(kaleo_core::cover::ShellState::Busy),
                glass_anyway: true,
                start_slow: std::time::Duration::from_secs(4),
                slow_wallpaper: std::time::Duration::from_millis(2600),
                slow_icons: std::time::Duration::from_millis(1200),
                slow_notes: Some(std::time::Duration::from_millis(600)),
                alt_tab_late: std::time::Duration::from_millis(300),
                windows_tray: true,
                no_tray_found: true,
                song_word_missing: true,
                wallpaper_unseen: true,
                edge_unheard: true,
                island_deaf: Some(std::time::Duration::from_millis(1500)),
                island_unasked: true,
                edge_page_only: true,
            }
        );
        assert_eq!(
            parse("memory-parts=58").memory_parts,
            Some(std::time::Duration::from_secs(58))
        );
        assert_eq!(
            parse("recycle-at-threshold=2").recycle_at,
            Some(2 * 1024 * 1024)
        );
        assert_eq!(parse("recycle-at-threshold=x").recycle_at, None);
        assert_eq!(parse("webviews=x").extra_webviews, 0);
    }

    #[test]
    fn the_dock_page_carries_the_storms() {
        assert_eq!(page_for(&Scenario::default()), "index.html");
        assert_eq!(
            page_for(&parse("hover-probe,storm-events")),
            "index.html?probe&storm=events"
        );
        assert_eq!(page_for(&parse("storm-invoke")), "index.html?storm=invoke");
    }

    #[test]
    fn parses_browser_options() {
        assert_eq!(parse_extras("memory-normal"), BrowserExtras::default());
        assert_eq!(
            parse_extras("memory-normal,off=A+B,on=C,switch=--js-flags=--lite-mode+--x"),
            BrowserExtras {
                off: vec!["A".into(), "B".into()],
                on: vec!["C".into()],
                switches: vec!["--js-flags=--lite-mode".into(), "--x".into()],
            }
        );
    }
}
