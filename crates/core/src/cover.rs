//! Whether anyone can see the desktop widgets: a window over all of them,
//! a locked session or a dark screen lets their page rest
//! (`win::cover` finds the window, `src-tauri/src/widgets.rs` acts on it).

use crate::appbar::Rect;
use crate::recycle::Sight;

/// How far short of the area's edge a window may end and still cover it:
/// a maximised window's frame is rounded to whole pixels.
const SHORT: i32 = 2;

/// Whether a window whose frame is `frame` hides all of `area`.
#[must_use]
pub fn hides(frame: Rect, area: Rect) -> bool {
    area.width() > 0
        && area.height() > 0
        && frame.left <= area.left + SHORT
        && frame.top <= area.top + SHORT
        && frame.right >= area.right - SHORT
        && frame.bottom >= area.bottom - SHORT
}

/// How a window is blended with what is under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looks {
    /// A style that only overlays and panels have, or that hides whether
    /// the window is opaque.
    pub overlay: bool,
    pub layered: bool,
    /// The one alpha of a layered window; `None` when each pixel has its
    /// own, or a colour is cut out.
    pub alpha: Option<u8>,
}

/// Whether the widgets may be seen through a window. Discord, NVIDIA's
/// overlay, Game Bar and recorders put a clear one over the whole screen.
#[must_use]
pub fn seen_through(looks: &Looks) -> bool {
    looks.overlay || (looks.layered && looks.alpha != Some(u8::MAX))
}

/// A window on screen, top of the z-order first, as the full-screen look
/// sees it (KD-211).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// Its visible frame, in physical pixels.
    pub frame: Rect,
    /// Over every window that isn't (a video in its own small window, an
    /// overlay, a game that keeps itself in front).
    pub topmost: bool,
    /// Maximised as an ordinary window is ([`ordinary_maximised`]): it
    /// fills the whole screen only while the dock keeps no room for itself.
    pub ordinary_maximised: bool,
    /// Something may be seen through it ([`seen_through`], less what
    /// can't tell: a browser drawing on its own surface is solid).
    pub clear: bool,
}

/// `WS_CAPTION` and `WS_THICKFRAME`, as Windows has them.
const TITLE_BAR: u32 = 0x00C0_0000;
const RESIZE_FRAME: u32 = 0x0004_0000;

/// Whether a window with `style` (its `GWL_STYLE`) is maximised as an
/// ordinary window is: with a title bar, or with a frame it can be resized
/// by. Apps that draw their own title bar (Electron and CEF ones, such as
/// Discord or Spotify) have only the frame. A game in borderless full screen
/// has neither. Windows' own word still counts on its own
/// ([`Fullscreen::any`]).
#[must_use]
pub fn ordinary_maximised(maximised: bool, style: u32) -> bool {
    maximised && (style & TITLE_BAR == TITLE_BAR || style & RESIZE_FRAME != 0)
}

/// Whether Windows' own word that a full-screen app is in front counts for
/// one screen. Windows says it for the whole PC: with one screen that is
/// this one. With several it counts too, unless the dock's own look finds
/// an app filling another screen, which is what Windows may be speaking of
/// (a film over there leaves the dock here). Windows' word is the only one
/// that sees a full-screen app keeping a small window of its own, or a
/// window from the next screen hanging over the edge (KD-274).
#[must_use]
pub fn shell_word_counts(shell: bool, screens: u32, another_filled: bool) -> bool {
    shell && (screens <= 1 || !another_filled)
}

/// A window that fills a whole screen, as the rule for Windows' word
/// "busy" sees it ([`shell_says_fullscreen`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filler {
    /// Which screen it fills, by its place in the list of screens.
    pub screen: usize,
    /// The process it belongs to.
    pub app: u32,
    /// Something may be seen through it, whether clicks go through it or
    /// not: an overlay, as a recorder, NVIDIA or Discord keeps over the
    /// whole screen for as long as it runs, or the picker of a screenshot.
    pub clear: bool,
    /// Maximised as an ordinary window is ([`ordinary_filler`]): no
    /// full-screen app.
    pub ordinary_maximised: bool,
}

/// What is in front, as the rule for "busy" sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// Windows' own desktop.
    Desktop,
    /// An ordinary window (solid, not topmost) of the process `app`, on
    /// `screen`.
    Window { screen: usize, app: u32 },
    /// Anything else: nothing, one of Windows' panes, Kaleo's own, a
    /// topmost or a clear window. It says nothing about full screen.
    Other,
}

/// `WS_EX_TRANSPARENT`, `WS_EX_TOOLWINDOW` and `WS_EX_LAYERED`.
const CLICKS_GO_THROUGH: u32 = 0x20;
const TOOL_WINDOW: u32 = 0x80;
const LAYERED: u32 = 0x0008_0000;

/// Whether something may be seen through a window with the extended style
/// `ex`, so it is no app that has the screen. `alpha` is the one a layered
/// window is blended with, `None` when it has none for all of it.
///
/// Clicks go through it, it is blended with what is under it, or it is a
/// tool window, whatever that is drawn on: overlays, pickers and recorders
/// are, and the dock's own look for a full-screen app has always left them
/// out. Any other window is solid, also one on a surface of its own (a film
/// in a browser's full screen) or a layered one at full opacity.
#[must_use]
pub const fn clear_window(ex: u32, alpha: Option<u8>) -> bool {
    ex & (CLICKS_GO_THROUGH | TOOL_WINDOW) != 0
        || (ex & LAYERED != 0 && !matches!(alpha, Some(u8::MAX)))
}

/// Whether a window that fills a screen is an ordinary maximised one for
/// the rule on Windows' "busy". `to_the_edges`: its box is exactly the
/// screen's.
///
/// [`ordinary_maximised`] says so by its style. The frame Windows puts
/// round a Store app (`store_frame`) may keep that style in the app's own
/// full screen, a film in Media Player for one: nobody has read it there
/// yet. A maximised window's resize border hangs over the screen's edges,
/// and one in full screen ends at them. So a Store frame that ends exactly
/// at the edges stays what "busy" may mean, and the dock keeps off the
/// film as before.
#[must_use]
pub fn ordinary_filler(maximised: bool, style: u32, store_frame: bool, to_the_edges: bool) -> bool {
    ordinary_maximised(maximised, style) && !(store_frame && to_the_edges)
}

/// Whether Windows' word `state` says an app has the screen, given the
/// windows that fill a screen now (top of the z-order first), what is in
/// front, and how many screens there are.
///
/// A Direct3D full screen and a presentation always count. "Busy" is what
/// Windows also says of much that is no full-screen app. Each of these took
/// the Island and the dock away, or left the hidden dock's strip under the
/// window in front:
///
/// - a clear window over the whole screen, clicks through it or not: a
///   recorder's or NVIDIA's (KD-333), Snipping Tool's as it picks or
///   records (KD-405);
/// - an ordinary maximised window, once the dock keeps no room for itself;
/// - the bare desktop in front, with nothing filling the screen (KD-405).
///
/// So busy counts only for a solid window that fills a screen and isn't an
/// ordinary maximised one: a game, F11, a film. It has to be the first
/// solid one there, and it doesn't count while an ordinary window of
/// another program is in front on that screen: the person works in that
/// one. A small window of the full-screen app's own changes nothing
/// (KD-274).
///
/// With nothing filling a screen busy counts only on a PC with several
/// screens, where the look may have missed what Windows means, and never
/// with the desktop in front.
#[must_use]
pub fn shell_says_fullscreen(
    state: ShellState,
    fillers: &[Filler],
    front: Front,
    screens: u32,
) -> bool {
    if state != ShellState::Busy {
        return state.fullscreen();
    }
    if front == Front::Desktop && (screens <= 1 || fillers.is_empty()) {
        return false;
    }
    if fillers.is_empty() {
        return screens > 1;
    }
    let solid = || fillers.iter().filter(|filler| !filler.clear);
    solid().any(|filler| {
        let first = solid().find(|other| other.screen == filler.screen) == Some(filler);
        let works_in_another = matches!(front, Front::Window { screen, app }
            if screen == filler.screen && app != filler.app);
        first && !filler.ordinary_maximised && !works_in_another
    })
}

/// Whether the dock guards for an app that starts under an overlay: a
/// clear window fills a screen, and no app has the screen by Windows' word
/// (`fullscreen`, [`shell_says_fullscreen`]).
///
/// Windows tells the dock of a full-screen app by the top window at the
/// screen. With an overlay over it Windows said nothing of a borderless
/// game that came under it, so the dock and the Island stayed on top of
/// the game (KD-346, run 51793807572). There Windows' own word was not
/// even "busy", so the guard goes by the overlay, whatever Windows says
/// of it: "busy" discounted for it (KD-333), or nothing at all.
#[must_use]
pub fn guards_under_overlay(fullscreen: bool, fillers: &[Filler]) -> bool {
    !fullscreen && fillers.iter().any(|filler| filler.clear)
}

/// Whether an app has the whole of `monitor`: the top window that reaches
/// it fills all of it. A topmost one that doesn't fill it, or that is
/// clear, is passed over: what is under it decides. Windows on other
/// monitors don't count.
#[must_use]
pub fn app_has_screen(windows: impl IntoIterator<Item = Seen>, monitor: Rect) -> bool {
    app_with_screen(windows.into_iter().map(|seen| ((), seen)), monitor).is_some()
}

/// Which window that is ([`app_has_screen`]), by the name it came with.
fn app_with_screen<T>(windows: impl IntoIterator<Item = (T, Seen)>, monitor: Rect) -> Option<T> {
    for (window, seen) in windows {
        if seen.frame.intersection(&monitor).is_none() {
            continue;
        }
        let fills = hides(seen.frame, monitor);
        if fills && !seen.clear {
            return (!seen.ordinary_maximised).then_some(window);
        }
        if !seen.topmost && !seen.clear {
            return None;
        }
    }
    None
}

/// The windows of `windows` (by handle, the top one first) that have one of
/// `screens`.
fn apps_with_a_screen(windows: &[(isize, Seen)], screens: &[Rect]) -> Vec<isize> {
    screens
        .iter()
        .filter_map(|screen| app_with_screen(windows.iter().copied(), *screen))
        .collect()
}

/// The windows that had a screen before "Show desktop", to be asked at each
/// look: those over the desktop that have one now, and of the ones `had`
/// already those that are under it still.
#[must_use]
pub fn had_a_screen(
    had: &[isize],
    over: &[(isize, Seen)],
    under: &[(isize, Seen)],
    screens: &[Rect],
) -> Vec<isize> {
    let mut now = apps_with_a_screen(over, screens);
    now.extend(
        had.iter()
            .filter(|window| under.iter().any(|(one, _)| one == *window)),
    );
    now
}

/// Whether the app that had one of `screens` is under the desktop now:
/// "Show desktop" (Win+D) lifts the desktop over every window and leaves
/// them where they are (KD-463). `over` and `under` the desktop, by handle,
/// the top window first. An app over it that has a screen counts as ever.
///
/// Only a window that `had` a screen over the desktop ([`had_a_screen`]): one
/// that always lies under it, as a live wallpaper's may, is no app that comes
/// back, and would have the dock guard all day and Windows' word on a game
/// unheard.
#[must_use]
pub fn app_is_under_the_desktop(
    over: &[(isize, Seen)],
    under: &[(isize, Seen)],
    screens: &[Rect],
    had: &[isize],
) -> bool {
    apps_with_a_screen(under, screens)
        .iter()
        .any(|window| had.contains(window))
        && apps_with_a_screen(over, screens).is_empty()
}

/// Why the dock guards while no app has the screen: one may take it with
/// no word from Windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Guard {
    /// It needn't.
    #[default]
    No,
    /// A clear overlay fills a screen ([`guards_under_overlay`], KD-346).
    Overlay,
    /// The app that has it is under the shown desktop
    /// ([`app_is_under_the_desktop`]) and comes back as it was.
    UnderDesktop,
}

/// What the dock looks for after Windows says a full-screen app opened.
/// Windows' own answer (`SHQueryUserNotificationState`) may come late or
/// never: on the CI runner it never did (KD-211).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FullscreenWatch {
    /// Nothing.
    #[default]
    Off,
    /// A notice came with no app in full screen: looks this many more times
    /// before the dock stays on top. The notice also comes when Windows
    /// brings its own hidden taskbar forward (Win+T, 5b3b640).
    Waiting(u8),
    /// The dock has stepped back: looks now and then whether the app
    /// still has the screen, since Windows may never say it closed.
    Watching,
    /// The dock is on top while Windows' notice of a full-screen app is
    /// still open: it came back over a game that a small window had come in
    /// front of, or the game has not filled the screen yet. It looks again
    /// at every change of the window in front, its size too, and steps back
    /// the moment an app has the screen; Windows' closing notice ends it
    /// (KD-211, round 2B). No timer: only windows that change wake it.
    Guarding,
    /// Guarding because a clear overlay fills a screen: Windows sends no
    /// notice for a game that starts under it (KD-346). Or because the
    /// full-screen app is under the shown desktop (KD-463). Ends when the
    /// overlay, or that app, goes ([`Guard`]).
    GuardingOverlay,
}

/// Looks again this long after a notice with nothing to show for it, this
/// many times: about a second in all.
pub const FULLSCREEN_RETRY_MS: u64 = 250;
pub const FULLSCREEN_RETRIES: u8 = 4;
/// While the dock has stepped back it looks this often, besides each time
/// a window goes, hides or gives up the front: a window that only stops
/// filling the screen says nothing else. Back within a second, then.
pub const FULLSCREEN_WATCH_MS: u64 = 500;

/// A look for a full-screen app that the dock sent out on a thread of
/// its own: one at a time, so a dock that guards for hours never has two
/// under way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LookOut {
    /// None.
    #[default]
    No,
    /// One, not answered yet.
    Out,
    /// One, and the windows changed again since: look once more after it.
    Again,
    /// One, and Windows said since that an app opened or closed, or was
    /// asked afresh: what the look finds is older than that word, so it
    /// is not taken, and the dock looks once more.
    Stale,
}

/// What the dock does with a look that came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookBack {
    /// Its answer is taken.
    pub take: bool,
    /// The dock looks once more.
    pub again: bool,
}

impl LookOut {
    /// A look is wanted: what is out now, and whether to send one.
    #[must_use]
    pub fn wanted(self) -> (Self, bool) {
        match self {
            Self::No => (Self::Out, true),
            Self::Out => (Self::Again, false),
            Self::Again | Self::Stale => (self, false),
        }
    }

    /// Windows said that an app opened or closed, or was asked afresh.
    #[must_use]
    pub fn overtaken(self) -> Self {
        match self {
            Self::No => Self::No,
            Self::Out | Self::Again | Self::Stale => Self::Stale,
        }
    }

    /// The look came back; `handed`: its answer could be handed to the
    /// dock, which was not busy.
    ///
    /// The look is freed either way. An answer that could not be handed
    /// over is lost, and the dock looks once more: were the look left out
    /// no later one would ever be sent, and after a game the dock would
    /// stay away with Windows' taskbar hidden until Kaleo starts again
    /// (KD-353).
    #[must_use]
    pub fn came_back(self, handed: bool) -> (Self, LookBack) {
        let back = if handed {
            LookBack {
                take: self != Self::Stale,
                again: matches!(self, Self::Again | Self::Stale),
            }
        } else {
            LookBack {
                take: false,
                again: true,
            }
        };
        (Self::No, back)
    }
}

/// What the dock does after a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenStep {
    /// Steps back (`true`) or comes back.
    Set(bool),
    /// Looks again in this many milliseconds.
    LookIn(u64),
    /// Steps back and looks again in this many milliseconds.
    SetAndLookIn(bool, u64),
    /// No app has the screen after all: the dock stays on top.
    StayOnTop,
    Nothing,
}

/// What can happen to the full-screen watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenHeard {
    /// Windows said a full-screen app opened; `seen`: one has the screen
    /// by its own answer or the dock's look.
    Opened { seen: bool },
    /// Windows said it closed; `filled`: an app's window still fills the
    /// screen by the dock's look.
    Closed { filled: bool },
    /// A look that was asked for.
    Looked { seen: bool },
    /// Asked again whatever the watch is doing: at a start, after Explorer
    /// restarted (it may never say that the app closed meanwhile) and when
    /// the screens changed (KD-216).
    Asked { seen: bool },
}

impl FullscreenWatch {
    /// The next watch, and what the dock does, given whether the dock has
    /// stepped back (`back`).
    #[must_use]
    pub fn step(self, heard: FullscreenHeard, back: bool) -> (Self, FullscreenStep) {
        use FullscreenHeard::{Asked, Closed, Looked, Opened};
        use FullscreenStep::{LookIn, Nothing, Set, SetAndLookIn, StayOnTop};
        match (self, heard) {
            // An app has the screen: step back, and watch whether it keeps it.
            (_, Opened { seen: true } | Asked { seen: true })
            | (Self::Waiting(_) | Self::Guarding | Self::GuardingOverlay, Looked { seen: true }) => {
                (Self::Watching, SetAndLookIn(true, FULLSCREEN_WATCH_MS))
            }
            // Stepped back already: a notice that sees nothing, or a closing
            // one with the window still there, changes nothing.
            (_, Opened { seen: false } | Closed { filled: true }) if back => (self, Nothing),
            (_, Opened { seen: false }) => (
                Self::Waiting(FULLSCREEN_RETRIES),
                LookIn(FULLSCREEN_RETRY_MS),
            ),
            // Windows said it closed: back, and nothing more to watch.
            (_, Closed { .. }) if back => (Self::Off, Set(false)),
            // Gone by the dock's own look, with Windows' notice still open:
            // back, and look again whenever the window in front changes.
            (_, Asked { seen: false }) | (Self::Watching, Looked { seen: false }) if back => {
                (Self::Guarding, Set(false))
            }
            (Self::Waiting(left), Looked { seen: false }) if left > 1 => {
                (Self::Waiting(left - 1), LookIn(FULLSCREEN_RETRY_MS))
            }
            (Self::Waiting(_), Looked { seen: false }) => (Self::Guarding, StayOnTop),
            (Self::Watching, Looked { seen: true }) if back => (self, LookIn(FULLSCREEN_WATCH_MS)),
            (Self::Off | Self::Guarding | Self::GuardingOverlay, Looked { .. })
            | (_, Asked { seen: false }) => (self, Nothing),
            // Not stepped back: a closing notice or a watch's look has
            // nothing left to do.
            (_, Closed { .. }) | (Self::Watching, Looked { .. }) => (Self::Off, Nothing),
        }
    }

    /// [`Self::step`], with whether a clear overlay fills a screen and no
    /// app has it by Windows' word, or that app is under the desktop
    /// (`guard`).
    /// While that holds the watch never rests at Off: it guards
    /// ([`Self::GuardingOverlay`]).
    ///
    /// No notice comes from Windows for a game that starts under the
    /// overlay, and a dock that only hears notices never looks again:
    /// with the overlay there the dock and the Island stayed on top of a
    /// borderless game (KD-346). Guarding, the dock asks at every change of the
    /// window in front, and of its size, whether an app has the screen,
    /// and steps back at once. When the game goes and the overlay stays
    /// it comes back and guards again, also where Windows itself says
    /// that the app closed: the next game would be missed otherwise. No
    /// timer. Once the overlay is gone that guard ends at the next look.
    ///
    /// A guard that Windows' own open notice began ([`Self::Guarding`])
    /// is left as it is: it ends with Windows' closing notice, overlay or
    /// not.
    ///
    /// With the app under the desktop the watch doesn't wait either: a
    /// waiting one hears no window, and the app's return would be seen a
    /// quarter of a second late, with the dock over it (KD-463).
    #[must_use]
    pub fn step_under(
        self,
        heard: FullscreenHeard,
        back: bool,
        guard: Guard,
    ) -> (Self, FullscreenStep) {
        let (next, step) = self.step(heard, back);
        let next = match (next, guard) {
            (Self::Off, Guard::Overlay | Guard::UnderDesktop)
            | (Self::Waiting(_), Guard::UnderDesktop) => Self::GuardingOverlay,
            (Self::GuardingOverlay, Guard::No) => Self::Off,
            _ => next,
        };
        (next, step)
    }

    /// Whether the dock looks again when a window changes: while it has
    /// stepped back, and while it guards.
    #[must_use]
    pub fn hears_windows(self) -> bool {
        matches!(
            self,
            Self::Watching | Self::Guarding | Self::GuardingOverlay
        )
    }
}

/// What was last said about the cover. The widgets come back the moment
/// they can be seen, and rest only once the windows have settled, so they
/// don't go while a window still grows over them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cover {
    covered: bool,
}

impl Cover {
    #[must_use]
    pub fn covered(self) -> bool {
        self.covered
    }

    /// A look found the area covered or not; `settled` when the windows
    /// have had time to finish moving. Returns the news, if it is any.
    pub fn look(&mut self, covered: bool, settled: bool) -> Option<bool> {
        if covered == self.covered || (covered && !settled) {
            return None;
        }
        self.covered = covered;
        Some(covered)
    }
}

/// What the widgets' page rests by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rest {
    /// The window is on screen: until then the page has a first frame to
    /// draw.
    pub shown: bool,
    /// Another window is over all of it.
    pub covered: bool,
    pub sight: Sight,
}

impl Rest {
    #[must_use]
    pub fn resting(self) -> bool {
        self.shown && (self.covered || self.sight.dark())
    }

    /// Why, for the log.
    #[must_use]
    pub fn why(self) -> &'static str {
        if self.sight.dark() {
            "the screen is dark"
        } else if self.covered {
            "a window covers them"
        } else {
            "in sight"
        }
    }
}

/// Windows' own word on what the user is doing
/// (`SHQueryUserNotificationState`), for the whole PC, not one screen.
///
/// The CI runners always say [`QuietTime`](Self::QuietTime) (a new
/// account's first hour), and Microsoft says a full-screen app still makes
/// it answer busy then: so on the runners Windows didn't count a borderless
/// window, a browser video or a topmost one as full screen (KD-211), and
/// what a normal PC says is not known yet. The dock's own look at the
/// windows decides; this word only adds to it. Every answer can be given by
/// a test build (`shell=<name>`, see [`ShellState::from_name`]), so what
/// each caller does with each answer is tested, not only the runner's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    /// The call failed.
    NoAnswer,
    /// A screen saver runs, the PC is locked, or users are switching.
    NotPresent,
    /// An app has the screen in full screen (not Direct3D).
    Busy,
    /// A Direct3D app has the screen in exclusive full screen.
    Direct3d,
    /// Presentation settings are on.
    Presentation,
    /// Nothing of the above.
    AcceptsNotifications,
    /// The first hour after a new account first signed in, with no
    /// full-screen app.
    QuietTime,
    /// A Windows Store app is in front (Windows 8's kind).
    App,
    /// A value Windows added after this was written.
    Unknown,
}

impl ShellState {
    /// Every answer, for tests that go through them all.
    pub const ALL: [Self; 9] = [
        Self::NoAnswer,
        Self::NotPresent,
        Self::Busy,
        Self::Direct3d,
        Self::Presentation,
        Self::AcceptsNotifications,
        Self::QuietTime,
        Self::App,
        Self::Unknown,
    ];

    /// From the call's value (`QUNS_*`, 1 to 7).
    #[must_use]
    pub fn from_value(value: i32) -> Self {
        match value {
            1 => Self::NotPresent,
            2 => Self::Busy,
            3 => Self::Direct3d,
            4 => Self::Presentation,
            5 => Self::AcceptsNotifications,
            6 => Self::QuietTime,
            7 => Self::App,
            _ => Self::Unknown,
        }
    }

    /// Whether Windows says an app has the screen: a full-screen app, a
    /// Direct3D game or a presentation.
    #[must_use]
    pub fn fullscreen(self) -> bool {
        matches!(self, Self::Busy | Self::Direct3d | Self::Presentation)
    }

    /// Whether a game draws the whole screen itself.
    #[must_use]
    pub fn game(self) -> bool {
        self == Self::Direct3d
    }

    /// By name, for the log.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::NoAnswer => "no answer",
            Self::NotPresent => "not present",
            Self::Busy => "busy (full screen)",
            Self::Direct3d => "Direct3D full screen",
            Self::Presentation => "presentation",
            Self::AcceptsNotifications => "accepts notifications",
            Self::QuietTime => "quiet time",
            Self::App => "an app's own",
            Self::Unknown => "unknown",
        }
    }

    /// The test build's word for an answer: `none`, `not-present`, `busy`,
    /// `d3d`, `presentation`, `accepts`, `quiet`, `app`, `unknown`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.short() == name)
    }

    fn short(self) -> &'static str {
        match self {
            Self::NoAnswer => "none",
            Self::NotPresent => "not-present",
            Self::Busy => "busy",
            Self::Direct3d => "d3d",
            Self::Presentation => "presentation",
            Self::AcceptsNotifications => "accepts",
            Self::QuietTime => "quiet",
            Self::App => "app",
            Self::Unknown => "unknown",
        }
    }

    /// A small number for each answer, 1 and up, to keep in an atomic.
    #[must_use]
    pub fn code(self) -> u8 {
        Self::ALL
            .iter()
            .position(|state| *state == self)
            .and_then(|at| u8::try_from(at + 1).ok())
            .unwrap_or(0)
    }

    /// The answer [`code`](Self::code) gave; `None` for 0 or a stranger.
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code).checked_sub(1)?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recycle::Change;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    const AREA: Rect = rect(0, 0, 1920, 1032);

    #[test]
    fn a_maximised_or_full_screen_window_hides_the_desktop() {
        assert!(hides(AREA, AREA));
        assert!(hides(rect(0, 0, 1920, 1080), AREA), "full screen");
        assert!(hides(rect(-8, -8, 1928, 1040), AREA));
        assert!(hides(rect(1, 0, 1919, 1031), AREA), "rounded");
    }

    #[test]
    fn half_a_screen_or_another_monitor_does_not() {
        assert!(!hides(rect(0, 0, 960, 1032), AREA));
        assert!(!hides(rect(0, 0, 1920, 1000), AREA));
        assert!(!hides(rect(1920, 0, 3840, 1080), AREA));
        assert!(!hides(rect(0, 0, 0, 0), AREA));
        assert!(!hides(AREA, rect(0, 0, 0, 0)), "no area yet");
    }

    #[test]
    fn only_an_opaque_window_hides_anything() {
        let plain = Looks {
            overlay: false,
            layered: false,
            alpha: None,
        };
        let layered = |alpha| Looks {
            layered: true,
            alpha,
            ..plain
        };
        assert!(!seen_through(&plain));
        assert!(!seen_through(&layered(Some(255))));
        for alpha in [None, Some(0), Some(128), Some(254)] {
            assert!(seen_through(&layered(alpha)), "{alpha:?}");
        }
        assert!(seen_through(&Looks {
            overlay: true,
            ..layered(Some(255))
        }));
    }

    #[test]
    fn comes_back_at_once_and_rests_once_settled() {
        let mut cover = Cover::default();
        assert_eq!(cover.look(true, false), None);
        assert_eq!(cover.look(true, true), Some(true));
        assert_eq!(cover.look(true, true), None);
        assert_eq!(cover.look(false, false), Some(false));
        assert!(!cover.covered());
    }

    #[test]
    fn rests_while_covered_locked_or_dark_but_not_before_it_has_drawn() {
        let mut rest = Rest {
            covered: true,
            ..Rest::default()
        };
        assert!(!rest.resting(), "the first frame is still to come");
        rest.shown = true;
        assert!(rest.resting());
        rest.covered = false;
        assert!(!rest.resting());
        rest.sight = rest.sight.with(Change::Locked(true));
        assert!(rest.resting());
        rest.sight = rest.sight.with(Change::Locked(false));
        rest.sight = rest.sight.with(Change::Display(false));
        assert!(rest.resting());
        rest.sight = rest.sight.with(Change::Display(true));
        assert!(!rest.resting());
    }

    const SCREEN: Rect = rect(0, 0, 1920, 1080);

    const fn seen(frame: Rect) -> Seen {
        Seen {
            frame,
            topmost: false,
            ordinary_maximised: false,
            clear: false,
        }
    }

    const OVERLAY: Filler = Filler {
        screen: 0,
        app: 1,
        clear: true,
        ordinary_maximised: false,
    };
    const GAME: Filler = Filler {
        app: 2,
        clear: false,
        ..OVERLAY
    };
    const MAXIMISED: Filler = Filler {
        app: 3,
        clear: false,
        ordinary_maximised: true,
        ..OVERLAY
    };

    /// One screen, and nothing in front that says anything.
    fn busy(fillers: &[Filler]) -> bool {
        shell_says_fullscreen(ShellState::Busy, fillers, Front::Other, 1)
    }

    /// `filler`'s window in front, on its screen.
    const fn front(filler: Filler) -> Front {
        Front::Window {
            screen: filler.screen,
            app: filler.app,
        }
    }

    #[test]
    fn busy_alone_does_not_count_while_only_a_clear_window_fills_the_screen() {
        // KD-333: a recorder's or NVIDIA's window over the whole screen,
        // and nothing else but the desktop.
        assert!(!busy(&[OVERLAY]));
        // An ordinary maximised window under it is no full-screen app.
        assert!(!busy(&[OVERLAY, MAXIMISED]));
        // Two overlays are still only overlays.
        assert!(!busy(&[OVERLAY, OVERLAY]));
        // On a PC with several screens too.
        assert!(!shell_says_fullscreen(
            ShellState::Busy,
            &[OVERLAY],
            Front::Other,
            2
        ));
    }

    #[test]
    fn busy_counts_for_a_solid_window_that_is_not_an_ordinary_maximised_one() {
        assert!(busy(&[GAME]));
        assert!(busy(&[OVERLAY, GAME]));
        // A game over a maximised window.
        assert!(busy(&[GAME, MAXIMISED]));
        // Its own small window in front leaves it the screen (KD-274).
        assert!(shell_says_fullscreen(
            ShellState::Busy,
            &[GAME],
            front(GAME),
            1
        ));
    }

    /// KD-405, the owner's PC, twice on one morning: the desktop in front,
    /// nothing filling the screen, and the Island went.
    #[test]
    fn busy_alone_does_not_count_with_nothing_filling_the_only_screen() {
        assert!(!busy(&[]));
        assert!(!shell_says_fullscreen(
            ShellState::Busy,
            &[],
            Front::Desktop,
            1
        ));
        // With the desktop raised over the windows (Win+D).
        assert!(!shell_says_fullscreen(
            ShellState::Busy,
            &[GAME],
            Front::Desktop,
            1
        ));
    }

    #[test]
    fn on_several_screens_busy_counts_with_nothing_found_but_not_for_the_desktop() {
        let says =
            |fillers: &[Filler], front| shell_says_fullscreen(ShellState::Busy, fillers, front, 2);
        assert!(says(&[], Front::Other), "KD-274");
        assert!(!says(&[], Front::Desktop));
        // The desktop clicked on one screen, a film on the other.
        assert!(says(&[GAME], Front::Desktop));
    }

    /// The hidden dock's strip is never left under the window the person
    /// works in.
    #[test]
    fn busy_does_not_count_while_another_program_is_in_front_of_the_game() {
        assert!(!busy(&[MAXIMISED, GAME]), "maximised over the game");
        let says =
            |front, screens| shell_says_fullscreen(ShellState::Busy, &[GAME], front, screens);
        assert!(!says(front(MAXIMISED), 1), "a small one over the game");
        // On another screen it doesn't lie in front of the game: a window
        // from there may hang over the edge (KD-274).
        let elsewhere = Front::Window { screen: 1, app: 3 };
        assert!(says(elsewhere, 2));
        let there = Filler {
            screen: 1,
            ..MAXIMISED
        };
        assert!(shell_says_fullscreen(
            ShellState::Busy,
            &[there, GAME],
            front(there),
            2
        ));
    }

    #[test]
    fn a_direct3d_full_screen_and_a_presentation_count_whatever_fills_the_screen() {
        for state in [ShellState::Direct3d, ShellState::Presentation] {
            for front in [Front::Other, Front::Desktop, front(MAXIMISED)] {
                for fillers in [&[][..], &[OVERLAY], &[MAXIMISED]] {
                    assert!(
                        shell_says_fullscreen(state, fillers, front, 1),
                        "{state:?} {front:?} {fillers:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_other_answer_of_windows_says_no_full_screen_whatever_fills_the_screen() {
        for state in ShellState::ALL {
            if state.fullscreen() {
                continue;
            }
            for fillers in [&[][..], &[GAME], &[OVERLAY]] {
                assert!(
                    !shell_says_fullscreen(state, fillers, Front::Other, 2),
                    "{state:?}"
                );
            }
        }
    }

    /// KD-405, the owner's PC: the dock hides by itself, so it keeps no
    /// room and a maximised window fills the screen.
    #[test]
    fn busy_alone_does_not_count_while_only_a_maximised_window_fills_the_screen() {
        assert!(!busy(&[MAXIMISED]));
        assert!(!busy(&[MAXIMISED, MAXIMISED]));
        assert!(!shell_says_fullscreen(
            ShellState::Busy,
            &[MAXIMISED],
            front(MAXIMISED),
            1
        ));
        // An app that draws its own title bar, as the one there does.
        let own_title_bar = Filler {
            ordinary_maximised: ordinary_filler(true, 0x9000_0000 | RESIZE_FRAME, false, false),
            ..MAXIMISED
        };
        assert!(!busy(&[own_title_bar]));
        // F11 in a browser takes the title bar and the resize frame off.
        let f11 = Filler {
            ordinary_maximised: ordinary_filler(true, 0x9000_0000, false, true),
            ..MAXIMISED
        };
        assert!(busy(&[f11]));
    }

    #[test]
    fn a_store_apps_frame_that_ends_at_the_edges_may_be_its_full_screen() {
        const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
        let ordinary = |store, edges| ordinary_filler(true, WS_OVERLAPPEDWINDOW, store, edges);
        assert!(!ordinary(true, true), "a film in the app's full screen");
        assert!(ordinary(true, false), "the same app, maximised");
        // Any other app may size its maximised window to the edges.
        assert!(ordinary(false, true));
        assert!(ordinary(false, false));
        assert!(!ordinary_filler(false, WS_OVERLAPPEDWINDOW, false, true));
    }

    #[test]
    fn a_borderless_window_over_the_whole_screen_has_it() {
        assert!(app_has_screen([seen(SCREEN)], SCREEN));
        // Exclusive Direct3D and a browser video in full screen look the
        // same from here: one solid window the size of the monitor.
        assert!(app_has_screen([seen(rect(-1, -1, 1921, 1081))], SCREEN));
    }

    #[test]
    fn a_topmost_window_over_the_whole_screen_has_it() {
        let top = Seen {
            topmost: true,
            ..seen(SCREEN)
        };
        assert!(app_has_screen([top], SCREEN));
    }

    #[test]
    fn a_window_short_of_the_screen_has_not() {
        assert!(!app_has_screen([seen(rect(0, 0, 1920, 1032))], SCREEN));
        assert!(!app_has_screen([seen(rect(100, 100, 900, 700))], SCREEN));
        assert!(!app_has_screen(Vec::<Seen>::new(), SCREEN));
    }

    #[test]
    fn a_maximised_window_with_a_title_is_an_ordinary_window() {
        // While the dock keeps no room, a maximised browser fills the
        // monitor too: the dock stays with it.
        let maximised = Seen {
            ordinary_maximised: true,
            ..seen(SCREEN)
        };
        assert!(!app_has_screen([maximised], SCREEN));
    }

    /// Discord, Spotify and other apps that draw their own title bar are
    /// maximised with a resize frame and no caption: an ordinary window too.
    /// A borderless game, maximised or not, has neither.
    #[test]
    fn a_maximised_app_that_draws_its_own_title_bar_is_an_ordinary_window() {
        const WS_POPUP: u32 = 0x8000_0000;
        const WS_VISIBLE: u32 = 0x1000_0000;
        const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
        let own_title_bar = WS_POPUP | WS_VISIBLE | RESIZE_FRAME;
        assert!(ordinary_maximised(true, own_title_bar));
        assert!(ordinary_maximised(true, WS_OVERLAPPEDWINDOW | WS_VISIBLE));
        assert!(!ordinary_maximised(true, WS_POPUP | WS_VISIBLE));
        assert!(!ordinary_maximised(false, own_title_bar));
        let discord = Seen {
            ordinary_maximised: ordinary_maximised(true, own_title_bar),
            ..seen(SCREEN)
        };
        assert!(!app_has_screen([discord], SCREEN));
    }

    #[test]
    fn what_is_in_front_decides() {
        let small = seen(rect(100, 100, 900, 700));
        // A plain window in front of a full-screen one: the person works
        // in it, the dock is back.
        assert!(!app_has_screen([small, seen(SCREEN)], SCREEN));
        // A topmost video in its own small window, or a clear overlay over
        // the whole screen, leaves it to what is under it.
        let pip = Seen {
            topmost: true,
            ..small
        };
        let overlay = Seen {
            topmost: true,
            clear: true,
            ..seen(SCREEN)
        };
        assert!(app_has_screen([pip, overlay, seen(SCREEN)], SCREEN));
        assert!(!app_has_screen([overlay], SCREEN));
    }

    #[test]
    fn only_the_docks_monitor_counts() {
        let other = rect(1920, 0, 3840, 1080);
        assert!(!app_has_screen([seen(other)], SCREEN));
        assert!(app_has_screen([seen(other), seen(SCREEN)], SCREEN));
    }

    /// Runs the watch through `heard`, the dock stepping back and coming
    /// back as told, and returns every step.
    fn run_watch(heard: &[FullscreenHeard]) -> Vec<FullscreenStep> {
        let mut watch = FullscreenWatch::Off;
        let mut back = false;
        heard
            .iter()
            .map(|heard| {
                let (next, step) = watch.step(*heard, back);
                watch = next;
                match step {
                    FullscreenStep::Set(open) | FullscreenStep::SetAndLookIn(open, _) => {
                        back = open;
                    }
                    _ => {}
                }
                step
            })
            .collect()
    }

    #[test]
    fn windows_notice_and_a_window_that_fills_the_screen_step_back() {
        use FullscreenHeard::{Closed, Looked, Opened};
        use FullscreenStep::{LookIn, Nothing, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Looked { seen: true },
                Closed { filled: false },
                Looked { seen: false },
            ]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                LookIn(FULLSCREEN_WATCH_MS),
                Set(false),
                Nothing,
            ]
        );
    }

    #[test]
    fn windows_never_saying_it_closed_still_brings_the_dock_back() {
        use FullscreenHeard::{Looked, Opened};
        use FullscreenStep::{LookIn, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Looked { seen: true },
                Looked { seen: false }
            ]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                LookIn(FULLSCREEN_WATCH_MS),
                Set(false),
            ]
        );
    }

    #[test]
    fn a_closing_notice_with_the_window_still_there_keeps_the_dock_back() {
        use FullscreenHeard::{Closed, Looked, Opened};
        use FullscreenStep::{LookIn, Nothing, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Closed { filled: true },
                Looked { seen: true },
                Looked { seen: false },
            ]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                Nothing,
                LookIn(FULLSCREEN_WATCH_MS),
                Set(false),
            ]
        );
    }

    #[test]
    fn a_full_screen_app_seen_a_moment_after_the_notice_steps_back() {
        use FullscreenHeard::{Looked, Opened};
        use FullscreenStep::{LookIn, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: false },
                Looked { seen: false },
                Looked { seen: true }
            ]),
            [
                LookIn(FULLSCREEN_RETRY_MS),
                LookIn(FULLSCREEN_RETRY_MS),
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
            ]
        );
    }

    /// Owner's PC on 5b3b640: Windows took a Win+T and said a full-screen
    /// app opened, with none there. The dock never steps back for it, and
    /// after about a second it puts itself on top again.
    #[test]
    fn win_t_notice_with_no_full_screen_app_keeps_the_dock_on_top() {
        use FullscreenHeard::{Looked, Opened};
        use FullscreenStep::{LookIn, StayOnTop};
        let mut heard = vec![Opened { seen: false }];
        heard.extend([Looked { seen: false }; FULLSCREEN_RETRIES as usize]);
        let steps = run_watch(&heard);
        let mut want = vec![LookIn(FULLSCREEN_RETRY_MS); FULLSCREEN_RETRIES as usize];
        want.push(StayOnTop);
        assert_eq!(steps, want);
        let waited = FULLSCREEN_RETRY_MS * u64::from(FULLSCREEN_RETRIES);
        assert!(
            (900..=1100).contains(&waited),
            "looks for about a second: {waited} ms"
        );
    }

    #[test]
    fn a_second_notice_while_back_changes_nothing() {
        use FullscreenHeard::Opened;
        use FullscreenStep::{Nothing, SetAndLookIn};
        assert_eq!(
            run_watch(&[Opened { seen: true }, Opened { seen: false }]),
            [SetAndLookIn(true, FULLSCREEN_WATCH_MS), Nothing]
        );
    }

    /// KD-216: Explorer restarted under a full-screen app that closed
    /// meanwhile, with no closing notice: asked again, the dock is back. And
    /// a dock that starts under a full-screen app steps back without a
    /// notice.
    #[test]
    fn asked_again_the_dock_follows_what_is_there_now() {
        use FullscreenHeard::{Asked, Looked, Opened};
        use FullscreenStep::{LookIn, Nothing, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Asked { seen: false },
                Looked { seen: false }
            ]),
            [SetAndLookIn(true, FULLSCREEN_WATCH_MS), Set(false), Nothing]
        );
        assert_eq!(
            run_watch(&[Asked { seen: true }, Looked { seen: true }]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                LookIn(FULLSCREEN_WATCH_MS)
            ]
        );
        assert_eq!(run_watch(&[Asked { seen: false }]), [Nothing]);
    }

    /// A notice that found nothing yet is not cut short by a start or a
    /// screen change that sees nothing either.
    #[test]
    fn asked_with_nothing_there_leaves_a_waiting_notice_waiting() {
        let watch = FullscreenWatch::Waiting(2);
        assert_eq!(
            watch.step(FullscreenHeard::Asked { seen: false }, false),
            (watch, FullscreenStep::Nothing)
        );
    }

    #[test]
    fn only_a_full_screen_app_a_game_or_a_presentation_count_as_full_screen() {
        let counted: Vec<ShellState> = ShellState::ALL
            .into_iter()
            .filter(|state| state.fullscreen())
            .collect();
        assert_eq!(
            counted,
            [
                ShellState::Busy,
                ShellState::Direct3d,
                ShellState::Presentation
            ]
        );
        // The runners' answer: no full-screen app, by Windows' word.
        assert!(!ShellState::QuietTime.fullscreen());
        assert!(ShellState::Direct3d.game());
        assert!(!ShellState::Busy.game());
    }

    #[test]
    fn every_answer_comes_back_from_its_value_its_name_and_its_code() {
        for (value, state) in (1..=7).zip(&ShellState::ALL[1..8]) {
            assert_eq!(ShellState::from_value(value), *state);
        }
        assert_eq!(ShellState::from_value(0), ShellState::Unknown);
        assert_eq!(ShellState::from_value(8), ShellState::Unknown);
        for state in ShellState::ALL {
            assert_eq!(ShellState::from_name(state.short()), Some(state));
            assert_eq!(ShellState::from_code(state.code()), Some(state));
            assert_ne!(state.code(), 0);
        }
        assert_eq!(ShellState::from_name("Busy"), None);
        assert_eq!(ShellState::from_code(0), None);
        assert_eq!(ShellState::from_code(10), None);
    }

    /// Round 2B, 1: a small window comes in front of the game and goes
    /// again. The dock comes back while it is there, and steps back again
    /// the moment the game is in front, with no word from Windows.
    #[test]
    fn a_small_window_in_front_of_a_game_and_gone_again_steps_back_again() {
        use FullscreenHeard::{Closed, Looked, Opened};
        use FullscreenStep::{Nothing, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Looked { seen: false },
                Looked { seen: false },
                Looked { seen: true },
                Closed { filled: false },
                Looked { seen: true },
            ]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                Set(false),
                Nothing,
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                Set(false),
                Nothing,
            ]
        );
    }

    /// Round 2B, 2: a game that fills the screen long after Windows'
    /// notice (a launcher, a slow change of resolution). The dock stays on
    /// top after a second, and steps back when a change of the window in
    /// front shows the game has the screen, however late.
    #[test]
    fn a_game_that_fills_the_screen_late_still_gets_it() {
        use FullscreenHeard::{Looked, Opened};
        use FullscreenStep::{LookIn, Nothing, SetAndLookIn, StayOnTop};
        let mut heard = vec![Opened { seen: false }];
        heard.extend([Looked { seen: false }; FULLSCREEN_RETRIES as usize + 3]);
        heard.push(Looked { seen: true });
        let mut want = vec![LookIn(FULLSCREEN_RETRY_MS); FULLSCREEN_RETRIES as usize];
        want.push(StayOnTop);
        want.extend([Nothing; 3]);
        want.push(SetAndLookIn(true, FULLSCREEN_WATCH_MS));
        assert_eq!(run_watch(&heard), want);
    }

    /// A game that changes the resolution slowly: the dock comes up at the
    /// screen change, and goes back once the game fills the new size.
    #[test]
    fn a_slow_change_of_resolution_gives_the_screen_back_to_the_game() {
        use FullscreenHeard::{Asked, Looked, Opened};
        use FullscreenStep::{Nothing, Set, SetAndLookIn};
        assert_eq!(
            run_watch(&[
                Opened { seen: true },
                Asked { seen: false },
                Looked { seen: false },
                Looked { seen: true },
            ]),
            [
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
                Set(false),
                Nothing,
                SetAndLookIn(true, FULLSCREEN_WATCH_MS),
            ]
        );
    }

    /// KD-353: a look whose answer cannot be handed to the dock (it was
    /// busy) is freed all the same, and the dock looks once more: the
    /// next look goes out and its answer is taken.
    #[test]
    fn a_look_whose_answer_cannot_be_taken_is_freed_and_asked_again() {
        for out in [LookOut::Out, LookOut::Again, LookOut::Stale] {
            let (after, back) = out.came_back(false);
            assert_eq!(after, LookOut::No, "{out:?} is still out");
            assert_eq!(
                back,
                LookBack {
                    take: false,
                    again: true
                },
                "{out:?}"
            );
            // The next look goes out, and its answer is taken.
            let (next, send) = after.wanted();
            assert!(send, "{out:?}: no look after the lost one");
            assert_eq!(
                next.came_back(true),
                (
                    LookOut::No,
                    LookBack {
                        take: true,
                        again: false
                    }
                )
            );
        }
    }

    /// One look at a time. A change during a look is looked at after it;
    /// a look that Windows' word overtook is not taken and is made again.
    #[test]
    fn one_look_at_a_time_and_none_older_than_windows_word() {
        let (out, send) = LookOut::No.wanted();
        assert_eq!((out, send), (LookOut::Out, true));
        // A second ask while it is out sends nothing.
        let (again, send) = out.wanted();
        assert_eq!((again, send), (LookOut::Again, false));
        assert_eq!(again.wanted(), (LookOut::Again, false));
        assert_eq!(
            again.came_back(true).1,
            LookBack {
                take: true,
                again: true
            }
        );
        // Windows' word in between.
        assert_eq!(LookOut::No.overtaken(), LookOut::No);
        for one in [out, again] {
            let stale = one.overtaken();
            assert_eq!(stale, LookOut::Stale);
            assert_eq!(stale.wanted(), (LookOut::Stale, false));
            assert_eq!(
                stale.came_back(true),
                (
                    LookOut::No,
                    LookBack {
                        take: false,
                        again: true
                    }
                )
            );
        }
    }

    /// `WS_EX_TOPMOST` and `WS_EX_NOREDIRECTIONBITMAP`.
    const TOPMOST: u32 = 0x8;
    const OWN_SURFACE: u32 = 0x0020_0000;

    /// KD-346 with another window: a recorder's, which is half clear and
    /// takes the clicks. A borderless game that starts under it brings no
    /// notice from Windows, so the dock has to be looking.
    #[test]
    fn the_dock_guards_under_a_clear_window_that_takes_clicks() {
        let recorder = |alpha| Filler {
            clear: clear_window(TOPMOST | LAYERED, alpha),
            ..OVERLAY
        };
        for alpha in [None, Some(0), Some(128)] {
            for state in [ShellState::Busy, ShellState::AcceptsNotifications] {
                let fillers = [recorder(alpha)];
                let fullscreen = shell_says_fullscreen(state, &fillers, Front::Other, 1);
                assert!(!fullscreen, "{state:?} {alpha:?}");
                assert!(
                    guards_under_overlay(fullscreen, &fillers),
                    "{state:?} {alpha:?}"
                );
            }
            // The game under it is what "busy" is about then.
            assert!(busy(&[recorder(alpha), GAME]), "{alpha:?}");
        }
    }

    /// KD-405: a picker nobody has read the styles of. Solid by its other
    /// styles, topmost, in front, on the only screen.
    #[test]
    fn a_solid_tool_window_never_counts_and_is_guarded_under() {
        for (surface, alpha) in [(0, None), (OWN_SURFACE, None), (LAYERED, Some(u8::MAX))] {
            let picker = Filler {
                clear: clear_window(TOPMOST | TOOL_WINDOW | surface, alpha),
                ..OVERLAY
            };
            for fillers in [&[picker][..], &[picker, MAXIMISED]] {
                assert!(!busy(fillers), "{surface:x}");
                assert!(guards_under_overlay(false, fillers), "{surface:x}");
            }
            // A game under it still counts.
            assert!(busy(&[picker, GAME]), "{surface:x}");
        }
    }

    #[test]
    fn a_film_in_a_browsers_full_screen_counts() {
        let film = Filler {
            clear: clear_window(OWN_SURFACE, None),
            ..GAME
        };
        assert!(busy(&[film]));
        // The same surface with clicks going through is an overlay's.
        assert!(clear_window(OWN_SURFACE | CLICKS_GO_THROUGH, None));
    }

    #[test]
    fn a_game_with_a_layered_window_at_full_opacity_counts() {
        let game = |alpha| Filler {
            clear: clear_window(TOPMOST | LAYERED, alpha),
            ..GAME
        };
        assert!(busy(&[game(Some(u8::MAX))]));
        assert!(!busy(&[game(Some(254))]));
    }

    /// The guard goes by the overlay: with one over a screen and no app
    /// there by Windows' word, whatever that word is. A game under it
    /// makes "busy" count again, and Direct3D always counts: then an app
    /// has the screen and there is nothing to guard for.
    #[test]
    fn the_dock_guards_while_an_overlay_fills_a_screen_and_no_app_has_it() {
        let guards = |state, fillers: &[Filler]| {
            let fullscreen = shell_says_fullscreen(state, fillers, Front::Other, 1);
            guards_under_overlay(fullscreen, fillers)
        };
        for state in [
            ShellState::Busy,
            ShellState::QuietTime,
            ShellState::AcceptsNotifications,
        ] {
            assert!(guards(state, &[OVERLAY]), "{state:?}");
            assert!(guards(state, &[OVERLAY, MAXIMISED]), "{state:?}");
            assert!(!guards(state, &[]), "{state:?}");
            assert!(!guards(state, &[GAME]), "{state:?}");
            assert!(!guards(state, &[MAXIMISED]), "{state:?}");
        }
        // Windows speaks of the game: an app has the screen.
        assert!(!guards(ShellState::Busy, &[OVERLAY, GAME]));
        assert!(!guards(ShellState::Direct3d, &[OVERLAY]));
        assert!(!guards(ShellState::Presentation, &[OVERLAY]));
        // Windows says nothing of the game under the overlay: the dock's
        // own look finds it, and the guard is what has it look.
        assert!(guards(ShellState::AcceptsNotifications, &[OVERLAY, GAME]));
    }

    /// KD-346: with a clear overlay over the screen the dock guards from
    /// its first ask on.
    #[test]
    fn a_dock_that_starts_under_an_overlay_guards() {
        use FullscreenHeard::Asked;
        let (watch, step) =
            FullscreenWatch::Off.step_under(Asked { seen: false }, false, Guard::Overlay);
        assert_eq!(
            (watch, step),
            (FullscreenWatch::GuardingOverlay, FullscreenStep::Nothing)
        );
        assert!(watch.hears_windows());
        // Without an overlay nothing changes: it rests.
        let (watch, step) =
            FullscreenWatch::Off.step_under(Asked { seen: false }, false, Guard::No);
        assert_eq!(
            (watch, step),
            (FullscreenWatch::Off, FullscreenStep::Nothing)
        );
    }

    /// A game under the overlay is seen at a change of the window in
    /// front, with no notice from Windows. When it goes the dock is back
    /// and guards again, by its own look or by Windows' closing notice,
    /// and the second game is seen as the first was.
    #[test]
    fn under_an_overlay_every_game_is_seen_and_the_dock_guards_again_after_each() {
        use FullscreenHeard::{Asked, Closed, Looked};
        let mut watch = FullscreenWatch::Off
            .step_under(Asked { seen: false }, false, Guard::Overlay)
            .0;
        for gone in [Looked { seen: false }, Closed { filled: false }] {
            // A look with nothing there changes nothing.
            assert_eq!(
                watch.step_under(Looked { seen: false }, false, Guard::Overlay),
                (watch, FullscreenStep::Nothing)
            );
            // The game comes in front.
            let (there, step) = watch.step_under(Looked { seen: true }, false, Guard::No);
            assert_eq!(there, FullscreenWatch::Watching);
            assert_eq!(
                step,
                FullscreenStep::SetAndLookIn(true, FULLSCREEN_WATCH_MS)
            );
            // It goes, the overlay stays.
            let (after, step) = there.step_under(gone, true, Guard::Overlay);
            assert_eq!(step, FullscreenStep::Set(false), "{gone:?}");
            assert!(after.hears_windows(), "{gone:?} leaves {after:?}");
            watch = after;
        }
    }

    /// Windows says the app closed while the overlay stays: the dock
    /// guards, stepped back or not. This is the step that ended at Off.
    #[test]
    fn a_closing_notice_under_an_overlay_leaves_the_dock_guarding() {
        use FullscreenHeard::Closed;
        for (from, back, step) in [
            (FullscreenWatch::Watching, true, FullscreenStep::Set(false)),
            (FullscreenWatch::Guarding, true, FullscreenStep::Set(false)),
            (FullscreenWatch::Guarding, false, FullscreenStep::Nothing),
            (
                FullscreenWatch::GuardingOverlay,
                false,
                FullscreenStep::Nothing,
            ),
            (FullscreenWatch::Off, false, FullscreenStep::Nothing),
        ] {
            assert_eq!(
                from.step_under(Closed { filled: false }, back, Guard::Overlay),
                (FullscreenWatch::GuardingOverlay, step),
                "{from:?} back={back}"
            );
            // Without the overlay it rests, as it always did.
            assert_eq!(
                from.step_under(Closed { filled: false }, back, Guard::No),
                (FullscreenWatch::Off, step),
                "{from:?} back={back}"
            );
        }
    }

    /// The overlay goes: the guard that stood for it ends at the next
    /// look or ask. A guard that Windows' open notice began stays until
    /// Windows' closing notice.
    #[test]
    fn the_guard_for_an_overlay_ends_when_the_overlay_goes() {
        use FullscreenHeard::{Asked, Looked};
        for heard in [Looked { seen: false }, Asked { seen: false }] {
            assert_eq!(
                FullscreenWatch::GuardingOverlay.step_under(heard, false, Guard::No),
                (FullscreenWatch::Off, FullscreenStep::Nothing)
            );
            assert_eq!(
                FullscreenWatch::Guarding.step_under(heard, false, Guard::No),
                (FullscreenWatch::Guarding, FullscreenStep::Nothing)
            );
        }
        assert!(!FullscreenWatch::Off.hears_windows());
    }

    /// KD-463: Win+D over a game. The dock comes back, whoever says so
    /// first, and hears every window from then on, so it steps aside at
    /// once when the game is back; as often as the user does it.
    #[test]
    fn with_a_game_under_the_desktop_the_dock_is_back_and_waits_for_its_return() {
        use FullscreenHeard::{Closed, Looked, Opened};
        for gone in [Looked { seen: false }, Closed { filled: false }] {
            let mut watch = FullscreenWatch::Watching;
            for _ in 0..3 {
                let (shown, step) = watch.step_under(gone, true, Guard::UnderDesktop);
                assert_eq!(step, FullscreenStep::Set(false), "{gone:?}");
                assert!(shown.hears_windows(), "{gone:?} leaves {shown:?}");
                // Windows' notice may come before the game is up again: it
                // looks once more by the clock, and hears it all the same.
                let (early, step) =
                    shown.step_under(Opened { seen: false }, false, Guard::UnderDesktop);
                assert_eq!(step, FullscreenStep::LookIn(FULLSCREEN_RETRY_MS));
                assert!(early.hears_windows(), "{early:?}");
                let (there, step) = early.step_under(Looked { seen: true }, false, Guard::No);
                assert_eq!(
                    step,
                    FullscreenStep::SetAndLookIn(true, FULLSCREEN_WATCH_MS)
                );
                watch = there;
            }
        }
    }

    /// The game ends under the desktop: nothing is left to guard for.
    #[test]
    fn the_guard_for_a_game_under_the_desktop_ends_with_the_game() {
        use FullscreenHeard::Looked;
        assert_eq!(
            FullscreenWatch::GuardingOverlay.step_under(Looked { seen: false }, false, Guard::No),
            (FullscreenWatch::Off, FullscreenStep::Nothing)
        );
    }

    #[test]
    fn only_a_full_screen_app_counts_as_one_under_the_desktop() {
        let small = seen(rect(100, 100, 900, 700));
        let maximised = Seen {
            ordinary_maximised: true,
            ..seen(SCREEN)
        };
        let clear = Seen {
            clear: true,
            ..seen(SCREEN)
        };
        let screens = [rect(1920, 0, 3840, 1080), SCREEN];
        let under = |over: &[Seen], under: &[Seen]| {
            let (over, under) = (by_handle(1, over), by_handle(11, under));
            let had: Vec<isize> = under.iter().map(|(window, _)| *window).collect();
            app_is_under_the_desktop(&over, &under, &screens, &had)
        };
        assert!(under(&[], &[seen(SCREEN)]));
        // An overlay that stays over the desktop hides nothing.
        assert!(under(&[clear], &[seen(SCREEN), small]));
        assert!(!under(&[], &[]));
        assert!(!under(&[], &[small]));
        assert!(!under(&[], &[maximised, seen(SCREEN)]));
        // One that keeps itself over the desktop has the screen still.
        assert!(!under(&[seen(SCREEN)], &[seen(SCREEN)]));
        // The desktop is where it always is: nothing is under it.
        assert!(!under(&[seen(SCREEN)], &[]));
    }

    fn by_handle(first: isize, windows: &[Seen]) -> Vec<(isize, Seen)> {
        (first..).zip(windows.iter().copied()).collect()
    }

    /// A window that fills the screen and always lies under the desktop (a
    /// live wallpaper's own): no app had the screen, so the dock has nothing
    /// to guard for, with "Show desktop" and without.
    #[test]
    fn a_window_that_always_lies_under_the_desktop_is_no_app_that_comes_back() {
        let screens = [SCREEN];
        let wallpaper = (7, seen(SCREEN));
        let editor = (8, seen(rect(100, 100, 900, 700)));
        let game = (9, seen(SCREEN));
        let mut had = Vec::new();
        let mut look = |over: &[(isize, Seen)], under: &[(isize, Seen)]| {
            had = had_a_screen(&had, over, under, &screens);
            app_is_under_the_desktop(over, under, &screens, &had)
        };
        assert!(!look(&[], &[wallpaper]));
        assert!(!look(&[editor], &[wallpaper]));
        assert!(!look(&[], &[editor, wallpaper]));
        // Nor where Windows alone says that something over it has the screen:
        // its word still counts.
        assert!(!look(&[(10, seen(rect(0, 0, 1280, 720)))], &[wallpaper]));
        // A game over it goes under the desktop, stays there for many looks
        // and comes back; then it ends there.
        assert!(!look(&[game], &[wallpaper]));
        for _ in 0..3 {
            assert!(look(&[], &[game, wallpaper]));
        }
        assert!(!look(&[game], &[wallpaper]));
        assert!(look(&[], &[game, wallpaper]));
        assert!(!look(&[], &[wallpaper]));
        // Kaleo starts with the desktop shown over a game: nobody saw it have
        // the screen, and the dock is there without a guard.
        had = Vec::new();
        assert!(had_a_screen(&had, &[], &[game], &screens).is_empty());
        had.push(9);
        assert_eq!(had_a_screen(&had, &[], &[game], &screens), [9]);
    }

    /// With no overlay `step_under` is `step`, whatever is heard.
    #[test]
    fn without_an_overlay_the_watch_steps_as_it_always_did() {
        use FullscreenHeard::{Asked, Closed, Looked, Opened};
        let watches = [
            FullscreenWatch::Off,
            FullscreenWatch::Waiting(2),
            FullscreenWatch::Watching,
            FullscreenWatch::Guarding,
        ];
        // (The overlay's own guard is no state without one: it ends.)
        let heard = [
            Opened { seen: true },
            Opened { seen: false },
            Closed { filled: true },
            Closed { filled: false },
            Looked { seen: true },
            Looked { seen: false },
            Asked { seen: true },
            Asked { seen: false },
        ];
        for watch in watches {
            for one in heard {
                for back in [false, true] {
                    assert_eq!(
                        watch.step_under(one, back, Guard::No),
                        watch.step(one, back),
                        "{watch:?} {one:?} back={back}"
                    );
                }
            }
        }
    }

    /// Windows' closing notice ends the guard: after it, a window that
    /// fills the screen (a maximised editor, a borderless browser) is no
    /// reason to step back by the dock's look alone.
    #[test]
    fn windows_closing_notice_ends_the_guard() {
        use FullscreenHeard::{Closed, Looked, Opened};
        let mut watch = FullscreenWatch::Off;
        for heard in [Opened { seen: false }]
            .into_iter()
            .chain([Looked { seen: false }; FULLSCREEN_RETRIES as usize])
        {
            watch = watch.step(heard, false).0;
        }
        assert_eq!(watch, FullscreenWatch::Guarding);
        assert!(watch.hears_windows());
        let (watch, step) = watch.step(Closed { filled: false }, false);
        assert_eq!(
            (watch, step),
            (FullscreenWatch::Off, FullscreenStep::Nothing)
        );
        assert!(!watch.hears_windows());
        assert_eq!(
            watch.step(Looked { seen: true }, false),
            (FullscreenWatch::Off, FullscreenStep::Nothing)
        );
    }

    #[test]
    fn the_dock_hears_windows_only_while_back_or_guarding() {
        assert!(FullscreenWatch::Watching.hears_windows());
        assert!(FullscreenWatch::Guarding.hears_windows());
        assert!(!FullscreenWatch::Off.hears_windows());
        assert!(!FullscreenWatch::Waiting(2).hears_windows());
    }

    #[test]
    fn windows_word_counts_on_every_screen_unless_another_screen_is_filled() {
        // One screen: Windows' word is this screen's.
        assert!(shell_word_counts(true, 1, false));
        assert!(shell_word_counts(true, 1, true));
        // Two: a full-screen app with a small window, a maximised window
        // without a title bar, a window of the next screen hanging over.
        assert!(shell_word_counts(true, 2, false));
        // A film only on the other screen: the dock stays here.
        assert!(!shell_word_counts(true, 2, true));
        assert!(!shell_word_counts(true, 3, true));
        // Without Windows' word, nothing here.
        assert!(!shell_word_counts(false, 1, false));
        assert!(!shell_word_counts(false, 2, false));
    }
}
