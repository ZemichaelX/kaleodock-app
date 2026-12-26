//! The Island's pointer (docs/island-hover.md; Figma "Island 2.0"
//! 729:74138). The Island's window is larger than the Island: its page
//! draws the surface and the shadow around it, and the surface grows when
//! the pointer rests on it. Whatever the mouse, a finger or a pen does
//! beside the surface, in that window, must reach the window behind, as
//! the user did it.
//!
//! So the Island's own window never takes the pointer at all: it is
//! click-through for good. A [`Sensor`] takes the pointer instead: a small
//! window that draws nothing, shaped exactly like the visible surface and
//! never larger, on a thread of its own. It tells what the pointer does on
//! the surface ([`Input`]) and the page acts on it. Beside the surface
//! there is nothing of ours to take anything: no hook, no guard, nothing
//! to let go of in time, whatever the page or the app's own thread is
//! doing.
//!
//! This file is the rule for the sensor's shape, with no Windows in it,
//! so it is tested on any OS. `src-tauri/src/island.rs` applies it.

pub mod look;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::appbar::{Edge, Rect};

/// Settings, Dock, "Island" (KD-419, docs/island-and-music.md): whether the
/// Island lies over other apps' windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IslandMode {
    /// It steps aside while a window is under it, and comes when something
    /// calls it or the user brings it. The first choice, and what a
    /// settings file without one means.
    #[default]
    Automatic,
    /// On top of every window for as long as anything is live, as it was
    /// before there was a choice.
    Always,
    /// Never shown. A timer that ends still has its toast.
    Off,
}

impl IslandMode {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [Self; 3] = [Self::Automatic, Self::Always, Self::Off];

    /// Whether the Island needs the user's calendar read, with "Next event
    /// on the Island" on or off. On Automatic also while it is away: the
    /// event may bring it. Never on Off: nothing would show it.
    #[must_use]
    pub const fn needs_calendar(self, next_event: bool) -> bool {
        next_event && !matches!(self, Self::Off)
    }
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// What the pointer did on the surface, in screen pixels. `touch`: it was
/// a finger or a pen, which does not rest on the surface as a mouse does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The pointer is on the surface, here.
    Move { at: (i32, i32), touch: bool },
    /// The pointer left the surface.
    Leave,
    Press {
        button: Button,
        at: (i32, i32),
        touch: bool,
    },
    Release {
        button: Button,
        at: (i32, i32),
        touch: bool,
    },
    /// The wheel turned: `delta` in Windows' units (120 a notch, positive
    /// away from the user or to the right).
    Wheel {
        at: (i32, i32),
        delta: i32,
        horizontal: bool,
    },
}

/// Takes the pointer on the Island's surface and tells what it does there.
/// The app gives the Island one. Neither call waits on the sensor: each
/// leaves its word for the sensor's own thread to take up.
pub trait Sensor {
    /// The Island's window is at `frame` on screen (`behind` is its
    /// handle). Nothing is covered until the next `cover`.
    fn place(&mut self, frame: Rect, behind: isize);
    /// Take the pointer on `parts` (screen pixels) and nowhere else, in
    /// place of any covered before. None: nowhere.
    fn cover(&mut self, parts: &[Rect]);
}

/// What the sensor covers: what the page says the pointer may be taken
/// on, while the window shows. The page gives only what is on screen now
/// and stays (src/island/shape.ts `covered`): while the surface is on its
/// way from one shape to another, what it draws now and will still draw
/// at the end, so never more than the visible surface.
#[derive(Debug, Default)]
pub struct Surface {
    /// The window is on screen.
    shown: bool,
    /// What the page says to cover, in screen pixels.
    covered: Vec<Rect>,
}

impl Surface {
    /// The page's word: the pointer may be taken on `parts` (screen
    /// pixels; none while nothing shows).
    pub fn shape(&mut self, parts: Vec<Rect>) -> &[Rect] {
        self.covered = parts;
        self.cover()
    }

    /// The window was shown or hidden. Hidden, nothing is covered; what
    /// the page says it draws meanwhile is kept for when it shows again.
    pub fn shown(&mut self, shown: bool) -> &[Rect] {
        self.shown = shown;
        self.cover()
    }

    /// The page left (it reloads, or went blank), or the window moved: it
    /// draws no surface there until it says so again.
    pub fn reset(&mut self) -> &[Rect] {
        self.covered.clear();
        self.cover()
    }

    /// What the sensor covers now.
    #[must_use]
    pub fn cover(&self) -> &[Rect] {
        if self.shown { &self.covered } else { &[] }
    }
}

/// The surface's `parts` as spans across the screen: each run of parts
/// that touch or overlap from left to right, as (left, right). One span is
/// one capsule; two are a split, with the gap between them. For the log:
/// CI aims by it (scripts/ci/island-pointer.ps1).
#[must_use]
pub fn spans(parts: &[Rect]) -> Vec<(i32, i32)> {
    let mut edges: Vec<(i32, i32)> = parts.iter().map(|part| (part.left, part.right)).collect();
    edges.sort_unstable();
    let mut spans: Vec<(i32, i32)> = Vec::new();
    for (left, right) in edges {
        match spans.last_mut() {
            Some(last) if left <= last.1 => last.1 = last.1.max(right),
            _ => spans.push((left, right)),
        }
    }
    spans
}

/// Whether a mouse message was made by Windows from a finger or a pen,
/// from the message's extra information. Windows marks such messages: the
/// top 24 bits say "from touch or pen".
#[must_use]
pub fn from_finger_or_pen(extra: isize) -> bool {
    // Only the low 32 bits carry the mark.
    const SIGNATURE: isize = 0xFF51_5700;
    const MASK: isize = 0xFFFF_FF00;
    extra & MASK == SIGNATURE
}

/// One part of the Island's surface as the page gives it: physical pixels
/// from the top left of the Island's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The page's `parts` on screen, for a window whose top left is at
/// (`left`, `top`) and that is `width` x `height`: each part moved there
/// and cut to the window, and a part that is empty or wholly outside left
/// out. A page can never make the sensor watch beyond its own window.
#[must_use]
pub fn on_screen(parts: &[Part], left: i32, top: i32, width: i32, height: i32) -> Vec<Rect> {
    let window = Rect {
        left,
        top,
        right: left.saturating_add(width),
        bottom: top.saturating_add(height),
    };
    parts
        .iter()
        .filter_map(|part| {
            let rect = Rect {
                left: left.saturating_add(part.x),
                top: top.saturating_add(part.y),
                right: left.saturating_add(part.x).saturating_add(part.width),
                bottom: top.saturating_add(part.y).saturating_add(part.height),
            };
            rect.intersection(&window)
        })
        .collect()
}

/// A meeting link is at most this long: longer is not a link anyone sent.
const LINK_MAX: usize = 2048;

/// `link` if it is a link the Island's Join may open: an `https://` web
/// address with a host, in one piece. The link comes from the user's own
/// calendar, but it is handed to the shell, which would also run a file
/// or a program: only a web address ever gets there.
#[must_use]
pub fn meeting_link(link: &str) -> Option<&str> {
    let rest = link.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = link.len() <= LINK_MAX
        && link.chars().all(|c| {
            c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '|')
        });
    let named = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
        && host
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric());
    (plain && named).then_some(link)
}

/// The timer a Scene asks the Island for as it comes on (Focus and
/// Create): how long, and that Scene's Focus widget if it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerAsk {
    pub minutes: u32,
    pub focus_widget: Option<u32>,
}

/// How long an ask waits for the Island's page. A Scene can come on as
/// the app starts, before the page has loaded; the page then takes the
/// ask when it loads, some seconds later. An ask nobody took in this
/// long is dropped: a timer that starts minutes late is not what the
/// Scene asked for.
pub const TIMER_ASK_WAITS_MS: u64 = 120_000;

/// The last ask, kept until the Island's page has taken it once.
#[derive(Debug, Default)]
pub struct WaitingTimer(Option<(TimerAsk, u64)>);

impl WaitingTimer {
    /// Nothing waits.
    #[must_use]
    pub const fn new() -> Self {
        Self(None)
    }

    /// A Scene asks, at `now_ms`. It takes the place of one still waiting.
    pub fn ask(&mut self, ask: TimerAsk, now_ms: u64) {
        self.0 = Some((ask, now_ms));
    }

    /// The page takes what waits, at `now_ms`: once, and only an ask made
    /// in the last [`TIMER_ASK_WAITS_MS`]. The page asks both when it is
    /// told and when it loads, so whichever comes first starts the timer
    /// and the other finds nothing.
    pub fn take(&mut self, now_ms: u64) -> Option<TimerAsk> {
        let (ask, asked) = self.0.take()?;
        (now_ms.saturating_sub(asked) <= TIMER_ASK_WAITS_MS).then_some(ask)
    }
}

/// The pill's top below the work area's top edge, in DIP (Figma's
/// boards).
pub const TOP_DIP: f64 = 16.0;
/// The pill's top below a dock on the top edge, in DIP (Figma section
/// 475:28474, note 479:30013: "The Island sits under the dock, 12 below
/// it").
pub const BELOW_DOCK_DIP: f64 = 12.0;

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

/// Where the Island's window goes, given where the dock is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beside {
    /// What the dock leaves of the screen (physical pixels).
    pub area: Rect,
    /// The dock's glass where it rests. A dock that hides itself slides
    /// away from there and comes back to it: this is not where it is
    /// while hidden.
    pub glass: Rect,
    /// The edge the dock is on.
    pub edge: Edge,
    /// The whole screen the dock is on.
    pub monitor: Rect,
    pub scale: f64,
}

impl Beside {
    /// The top of the Island's pill, in physical pixels.
    ///
    /// With the dock on the top edge the pill sits 12 below the dock's
    /// glass, whether or not the dock keeps its room: where it does, the
    /// area starts at the glass's lower side, and measuring 16 from there
    /// would put the pill 16 below the dock. On every other edge it sits
    /// 16 below the area's top.
    ///
    /// The glass is the dock's resting place, so the pill does not move
    /// while a dock on the top edge hides and comes back.
    #[must_use]
    pub fn pill_top(&self) -> i32 {
        if self.edge == Edge::Top {
            self.glass.bottom + px(BELOW_DOCK_DIP, self.scale)
        } else {
            self.area.top + px(TOP_DIP, self.scale)
        }
    }

    /// The screen from side to side, less a dock on the left or the
    /// right: from the dock's glass to the far side of the screen. This
    /// is the work area as the Island's design means it ("the screen
    /// minus the dock", docs/island-2.md), whether or not the dock keeps
    /// its room from other windows. With the dock on the top or the
    /// bottom it is the whole width of the screen.
    #[must_use]
    pub fn span(&self) -> (i32, i32) {
        let (left, right) = (self.monitor.left, self.monitor.right);
        match self.edge {
            Edge::Left => (self.glass.right.clamp(left, right), right),
            Edge::Right => (left, self.glass.left.clamp(left, right)),
            Edge::Top | Edge::Bottom => (left, right),
        }
    }

    /// The left side of a window `width_px` wide, centred on the work
    /// area ([`Beside::span`]), not on the screen: with the dock on the
    /// left or the right the Island sits half the dock's room to the
    /// other side of the screen's centre (Figma "Island 2.0", notes
    /// 730:77789 and 730:77953: "centres on the work area (84 to 1440
    /// px), not the screen").
    ///
    /// Centred there, the panel (the widest the surface gets) is as far
    /// from the dock as from the screen's far side, so it keeps its 8
    /// from both wherever there is room for it at all.
    #[must_use]
    pub fn window_left(&self, width_px: i32) -> i32 {
        let (from, to) = self.span();
        from + (to - from - width_px) / 2
    }

    /// Where a window is under the Island (KD-419): the compact Island's
    /// place and [`UNDER_DIP`] around it, in physical pixels. `width`: how
    /// wide the compact Island is, in DIP ([`kept_width`]); without one,
    /// [`COMPACT_WIDTH_DIP`]. It stands round the Island's middle, a split's
    /// two pills together as well.
    #[must_use]
    pub fn under(&self, width: Option<f64>) -> Rect {
        let (from, to) = self.span();
        let middle = from + (to - from) / 2;
        let half = px(width.unwrap_or(COMPACT_WIDTH_DIP) / 2.0, self.scale);
        let around = px(UNDER_DIP, self.scale);
        let top = self.pill_top();
        Rect {
            left: middle - half - around,
            top: top - around,
            right: middle + half + around,
            bottom: top + px(COMPACT_HEIGHT_DIP, self.scale) + around,
        }
    }

    /// The strip at the screen's top edge where a resting pointer brings an
    /// Island that has stepped aside: [`EDGE_PX`] high, [`EDGE_WIDTH_DIP`]
    /// wide, above the Island's middle. None with the dock on the top edge:
    /// that edge is the dock's, and the Island comes with the dock.
    #[must_use]
    pub fn edge_strip(&self) -> Option<Rect> {
        if self.edge == Edge::Top {
            return None;
        }
        let (from, to) = self.span();
        let middle = from + (to - from) / 2;
        let half = px(EDGE_WIDTH_DIP, self.scale) / 2;
        Some(Rect {
            left: middle - half,
            top: self.monitor.top,
            right: middle + half,
            bottom: self.monitor.top + EDGE_PX,
        })
    }
}

/// The compact Island: 44 high (src/island/shape.ts `COMPACT`), and about
/// this wide where the page has not said how wide it is.
pub const COMPACT_HEIGHT_DIP: f64 = 44.0;
pub const COMPACT_WIDTH_DIP: f64 = 240.0;
/// How far round the compact Island a window counts as under it.
pub const UNDER_DIP: f64 = 8.0;
/// The top edge's strip: its width in DIP and its height in pixels, as the
/// dock's own strip (`autohide::STRIP_PX`).
pub const EDGE_WIDTH_DIP: f64 = 200.0;
pub const EDGE_PX: i32 = 2;
/// How long the pointer rests on the strip before the Island comes.
pub const EDGE_REST_MS: u64 = 250;

/// What the thread that keeps the time for the Island's page hears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wait {
    /// Wait for this moment (ms since 1970) in place of any before;
    /// `None`: for none any more.
    For(Option<f64>),
    /// The PC slept or its clock was set: a wait does not count the time
    /// asleep, so the clock is read again now.
    Look,
}

/// The longest it waits before it reads the clock again.
const LONGEST_WAIT: Duration = Duration::from_hours(6);

/// Keeps the time for the Island's page, on a thread of its own, until
/// `heard` closes: `come` is called once when the moment waited for has
/// come by the PC's clock (`now_ms`), and at a [`Wait::Look`] while one is
/// waited for, so that the page reads its clock again too. While nothing is
/// waited for it only sleeps.
pub fn keep_time(heard: &Receiver<Wait>, now_ms: impl Fn() -> f64, mut come: impl FnMut()) {
    let mut until: Option<f64> = None;
    loop {
        let news = match until {
            None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(at) => {
                // At least a moment: a wait may end a hair early.
                let left = (at - now_ms()).clamp(1.0, LONGEST_WAIT.as_secs_f64() * 1000.0);
                heard.recv_timeout(Duration::from_secs_f64(left / 1000.0))
            }
        };
        let looked = match news {
            Ok(Wait::For(at)) => {
                until = at.filter(|at| at.is_finite());
                false
            }
            Ok(Wait::Look) => until.is_some(),
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let due = until.is_some_and(|at| now_ms() >= at);
        if due {
            until = None;
        }
        if due || looked {
            come();
        }
    }
}

/// How wide the compact Island is, in DIP, from where its surface last
/// rested (`spans` from side to side, `rows` top and bottom, physical
/// pixels): only a surface of the compact height counts, one pill or the
/// two of a split. A taller one (the hover level, the panel) says nothing
/// of how wide the Island is when it comes back, and neither does none.
#[must_use]
pub fn compact_width(spans: &[(i32, i32)], rows: (i32, i32), scale: f64) -> Option<f64> {
    let compact = px(COMPACT_HEIGHT_DIP, scale);
    let height = rows.1 - rows.0;
    if spans.is_empty() || height <= 0 || (height - compact).abs() > 2 || scale <= 0.0 {
        return None;
    }
    let left = spans.iter().map(|span| span.0).min()?;
    let right = spans.iter().map(|span| span.1).max()?;
    Some(f64::from(right - left) / scale)
}

/// The width a window is looked for under ([`Beside::under`]), from the one
/// `kept` so far and the one the Island rests in `now`.
///
/// It never gets narrower while a window is under it. The Island that has
/// stepped aside has no width at all, and the one called for a few seconds
/// shows less than it would uncovered. Were its place to shrink with it, a
/// window that reaches only the wider one would be no longer under it, it
/// would come back at its full width, be covered, go, and so on without
/// end (KD Tester, 26 December).
#[must_use]
pub fn kept_width(kept: Option<f64>, now: Option<f64>, covered: bool) -> Option<f64> {
    match (kept, now) {
        (Some(kept), Some(now)) if covered => Some(kept.max(now)),
        (kept, now) => now.or(kept),
    }
}

/// How far the pointer has to move, in DIP, before it is on an Island that
/// came to where it already was.
pub const CAME_UNDER_DIP: f64 = 4.0;

/// Whether the pointer, which was at `from` when the Island came, has moved
/// since, now that it is `at` (physical pixels). A hand that rests on a
/// browser's tab must neither hold an Island that comes there for a few
/// seconds nor open it.
#[must_use]
pub fn has_moved(from: (i32, i32), at: (i32, i32), scale: f64) -> bool {
    let across = f64::from(at.0 - from.0).hypot(f64::from(at.1 - from.1));
    across >= CAME_UNDER_DIP * scale
}

/// What the pointer is to an Island that came to where it already was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// It has not moved since: it is not on the Island.
    Still,
    /// Its first word is a press, which is meant for what is seen there.
    Pressed,
    /// It moved, or was not there: as ever.
    Moved,
}

/// What `input` says of a pointer that was at `from` when the Island came.
/// The surface can draw back from under one that lies still, and that is a
/// leave as well: `here`, where the pointer is now, tells the two apart.
#[must_use]
pub fn came_by(
    input: Input,
    from: (i32, i32),
    scale: f64,
    here: impl FnOnce() -> (i32, i32),
) -> Came {
    match input {
        Input::Move { at, touch: false } if !has_moved(from, at, scale) => Came::Still,
        Input::Leave if has_moved(from, here(), scale) => Came::Moved,
        Input::Leave | Input::Wheel { .. } => Came::Still,
        Input::Press { .. } => Came::Pressed,
        Input::Move { .. } | Input::Release { .. } => Came::Moved,
    }
}

/// The widest the Island's surface gets: the panel (Figma 729:74138).
pub const PANEL_WIDTH_DIP: f64 = 400.0;
/// What the panel keeps from the dock and from the screen's edge.
pub const PANEL_MARGIN_DIP: f64 = 8.0;

/// What the user chose for the Island, kept in `island.json` beside the
/// settings. A missing or damaged file, or one from a build that knew
/// fewer choices, reads as the defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choices {
    /// The Island shows the next event of the user's calendar, from 30
    /// minutes before it starts. On unless the user turned it off. Only
    /// while it is on does the Island need the calendar read.
    pub next_event: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self { next_event: true }
    }
}

impl Choices {
    /// The choices in `text`; the defaults if it is not theirs.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        Self::parse(text).unwrap_or_default()
    }

    /// The choices in `text`, or `None` when it is not choices: the file
    /// is damaged, which is not the same as the user having chosen
    /// nothing (`crate::kept`). A choice a file lacks is its default.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        // An object and nothing else: a list would otherwise read as the
        // defaults, one by one.
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        value
            .is_object()
            .then(|| serde_json::from_value(value).ok())
            .flatten()
    }

    /// As they are kept.
    #[must_use]
    pub fn to_json(self) -> String {
        serde_json::to_string(&self).unwrap_or_else(|_| "{}".to_owned())
    }
}

/// What the Island or a toast that is due does about a full-screen app
/// (KD-211). Nothing of Kaleo's comes over a game, a film or a slide show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The screen is free: it shows.
    Show,
    /// The dock said a full-screen app is in front. It stays away, and the
    /// dock says when the app has gone.
    Wait,
    /// The dock heard of none, yet an app fills this screen (a notice
    /// that came late, or not at all). It stays away, and since nobody
    /// will say when the app has gone, it looks again in a moment.
    LookAgain,
}

/// The rule. `filled` is the look at the screen itself; it is only taken
/// when the dock knows of nothing, so the usual case asks Windows nothing.
pub fn due(dock_said_fullscreen: bool, filled: impl FnOnce() -> bool) -> Due {
    if dock_said_fullscreen {
        Due::Wait
    } else if filled() {
        Due::LookAgain
    } else {
        Due::Show
    }
}

/// Whether an app has the screen the Island or a toast is on, for their
/// own look (KD-211, round 2B). `window_fills` is the look at the windows
/// of that screen. `windows_word` is Windows' own answer, which is for
/// the whole PC: with several screens a full-screen film on another one
/// would keep them away from this one, so it only counts with one screen.
#[must_use]
pub const fn screen_taken(screens: u32, windows_word: bool, window_fills: bool) -> bool {
    window_fills || (screens <= 1 && windows_word)
}

/// How long after look number `looks` (from 0) the next one comes. The
/// first comes soon: Windows' own word can lag a moment behind an app
/// that has just gone, and the Island is to be back within a second.
/// Then once a second, and every five seconds once half a minute has gone
/// by, so a long film costs next to nothing.
#[must_use]
pub const fn look_again_after_ms(looks: u32) -> u64 {
    match looks {
        0 => 250,
        1..=30 => 1_000,
        _ => 5_000,
    }
}

/// Whether the Island or a toast is held back by its own look, and
/// whether a look is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeldBack {
    /// Not held back.
    #[default]
    No,
    /// Held back, after this many looks, with none on its way.
    Held(u32),
    /// Held back, with the look after this many on its way.
    Looking(u32),
}

impl HeldBack {
    /// The screen is filled: the looks so far if a new look should be
    /// sent for, or `None` while one is on its way already.
    pub fn filled(&mut self) -> Option<u32> {
        let looks = match *self {
            Self::No => 0,
            Self::Held(looks) => looks,
            Self::Looking(_) => return None,
        };
        *self = Self::Looking(looks);
        Some(looks)
    }

    /// The look that was on its way has come.
    pub fn looked(&mut self) {
        if let Self::Looking(looks) = *self {
            *self = Self::Held(looks.saturating_add(1));
        }
    }

    /// The screen is free, or nothing is due. A look on its way still
    /// comes, and finds that.
    pub fn free(&mut self) {
        if matches!(*self, Self::Held(_)) {
            *self = Self::No;
        }
    }

    /// Whether this is the first time the screen was found filled: said
    /// once in the log.
    #[must_use]
    pub const fn first(looks: u32) -> bool {
        looks == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn beside(area: Rect, glass: Rect, edge: Edge, monitor: Rect, scale: f64) -> Beside {
        Beside {
            area,
            glass,
            edge,
            monitor,
            scale,
        }
    }

    #[test]
    fn the_pill_sits_sixteen_below_the_top_or_twelve_below_a_dock_on_the_top() {
        let screen = at(0, 0, 1920, 1080);
        let top = |area, glass, edge, monitor, scale| {
            beside(area, glass, edge, monitor, scale).pill_top()
        };
        // The dock on the bottom: 16 from the top.
        assert_eq!(
            top(screen, at(560, 996, 1360, 1060), Edge::Bottom, screen, 1.0),
            16
        );
        // On the top, floating 20 from the edge, its room not kept: 12
        // below the glass.
        assert_eq!(
            top(screen, at(560, 20, 1360, 84), Edge::Top, screen, 1.0),
            96
        );
        // On the top with its room kept: the area starts where the glass
        // ends, and the pill is still 12 below the glass, not 16.
        let below = at(0, 72, 1920, 1080);
        assert_eq!(top(below, at(560, 8, 1360, 72), Edge::Top, screen, 1.0), 84);
        // On the left or the right: 16 from the top, as on the bottom.
        assert_eq!(
            top(screen, at(20, 140, 84, 940), Edge::Left, screen, 1.0),
            16
        );
        let right_of = at(72, 0, 1920, 1080);
        assert_eq!(
            top(right_of, at(8, 140, 72, 940), Edge::Left, screen, 1.0),
            16
        );
        assert_eq!(
            top(screen, at(1836, 140, 1900, 940), Edge::Right, screen, 1.0),
            16
        );
        // At 150% the distances scale and the screen's pixels do not.
        let large = at(0, 0, 2880, 1620);
        assert_eq!(
            top(large, at(840, 1494, 2040, 1590), Edge::Bottom, large, 1.5),
            24
        );
        assert_eq!(
            top(large, at(840, 30, 2040, 126), Edge::Top, large, 1.5),
            144
        );
        // A second screen above the first: measured from that screen.
        let above = at(0, -1080, 1920, 0);
        assert_eq!(
            top(above, at(560, -84, 1360, -20), Edge::Bottom, above, 1.0),
            -1064
        );
        assert_eq!(
            top(above, at(560, -1060, 1360, -996), Edge::Top, above, 1.0),
            -984
        );
        // The edge is what the dock says, not what its shape suggests: a
        // short dock on the left that is wider than tall is still on the
        // left.
        assert_eq!(
            top(screen, at(20, 500, 120, 580), Edge::Left, screen, 1.0),
            16
        );
    }

    /// KD-419: a window is under the Island where it meets the compact
    /// pill and 8 around it, on the Island's own screen.
    #[test]
    fn a_window_is_under_the_island_within_eight_of_the_compact_pill() {
        let screen = at(0, 0, 1920, 1080);
        let bottom = beside(
            at(0, 0, 1920, 1010),
            at(600, 1018, 1320, 1072),
            Edge::Bottom,
            screen,
            1.0,
        );
        // No surface has rested yet: 240 wide round the middle, 16 down.
        assert_eq!(bottom.under(None), at(840 - 8, 16 - 8, 1080 + 8, 60 + 8));
        // As wide as the pill last was.
        assert_eq!(bottom.under(Some(120.0)), at(892, 8, 1028, 68));
        // At 150% everything is half as large again.
        let scaled = beside(
            at(0, 0, 1920, 1010),
            at(600, 1018, 1320, 1072),
            Edge::Bottom,
            screen,
            1.5,
        );
        assert_eq!(
            scaled.under(None),
            at(780 - 12, 24 - 12, 1140 + 12, 90 + 12)
        );
        // With the dock on the left it is centred on what the dock leaves.
        let left = beside(
            at(84, 0, 1920, 1080),
            at(8, 300, 76, 780),
            Edge::Left,
            screen,
            1.0,
        );
        let under = left.under(None);
        assert_eq!(
            i32::midpoint(under.left, under.right),
            i32::midpoint(76, 1920)
        );
    }

    #[test]
    fn only_a_compact_surface_says_how_wide_the_island_is() {
        assert_eq!(compact_width(&[(900, 1020)], (16, 60), 1.0), Some(120.0));
        // A split: both pills and the gap.
        assert_eq!(
            compact_width(&[(820, 940), (952, 1100)], (16, 60), 1.0),
            Some(280.0)
        );
        assert_eq!(compact_width(&[(900, 1080)], (24, 90), 1.5), Some(120.0));
        // The hover level and the panel are taller; gone, it has none.
        assert_eq!(compact_width(&[(770, 1150)], (16, 124), 1.0), None);
        assert_eq!(compact_width(&[], (0, 0), 1.0), None);
    }

    /// KD Tester's second fault: a split 400 wide, a window that reaches
    /// 20 px into it. Going away must not make the window count for nothing.
    #[test]
    fn a_window_at_the_edge_of_a_wide_island_makes_it_step_aside_once() {
        let screen = at(0, 0, 1920, 1080);
        let beside = beside(
            at(0, 0, 1920, 1010),
            at(600, 1018, 1320, 1072),
            Edge::Bottom,
            screen,
            1.0,
        );
        let window = at(0, 0, 780, 600);
        let covers = |width| beside.under(width).intersection(&window).is_some();

        let wide = kept_width(None, Some(400.0), false);
        assert!(covers(wide), "it reaches the split");
        assert!(!covers(None), "and not an Island of the usual width");
        // It has gone: no width. Then it is called, as one pill of 150.
        let mut kept = wide;
        for now in [None, Some(150.0), None, Some(150.0), None] {
            kept = kept_width(kept, now, covers(kept));
            assert!(covers(kept), "{now:?}: still under it");
        }
        // The window has gone: then it is as wide as it is.
        assert_eq!(kept_width(kept, Some(150.0), false), Some(150.0));
        assert_eq!(kept_width(kept, None, false), Some(400.0));
        // A wider one counts at once, covered or not.
        assert_eq!(kept_width(Some(150.0), Some(300.0), true), Some(300.0));
    }

    #[test]
    fn a_pointer_the_island_came_to_is_on_it_only_once_it_has_moved() {
        assert!(!has_moved((960, 20), (960, 20), 1.0));
        assert!(!has_moved((960, 20), (962, 22), 1.0));
        assert!(has_moved((960, 20), (964, 20), 1.0));
        assert!(has_moved((960, 20), (957, 17), 1.0));
        // 4 DIP at 150% is 6 px.
        assert!(!has_moved((960, 20), (965, 20), 1.5));
        assert!(has_moved((960, 20), (966, 20), 1.5));
    }

    #[test]
    fn a_pointer_that_left_the_island_and_comes_back_to_the_same_place_is_on_it() {
        let from = (960, 48);
        let says = |input, here| came_by(input, from, 1.25, || here);
        let moves = |at| Input::Move { at, touch: false };
        assert_eq!(says(moves(from), from), Came::Still);
        assert_eq!(says(moves((964, 48)), (964, 48)), Came::Still);
        assert_eq!(says(moves((965, 48)), (965, 48)), Came::Moved);
        // The surface drew back from under it: it still lies there.
        assert_eq!(says(Input::Leave, from), Came::Still);
        assert_eq!(says(Input::Leave, (962, 49)), Came::Still);
        // It went away: from now on it comes as any other.
        assert_eq!(says(Input::Leave, (960, 300)), Came::Moved);
    }

    #[test]
    fn the_top_edge_s_strip_is_above_the_island_and_gone_with_a_dock_on_top() {
        let screen = at(0, 0, 1920, 1080);
        let bottom = beside(
            at(0, 0, 1920, 1010),
            at(600, 1018, 1320, 1072),
            Edge::Bottom,
            screen,
            1.0,
        );
        assert_eq!(bottom.edge_strip(), Some(at(860, 0, 1060, 2)));
        let scaled = beside(
            at(0, 0, 1920, 1010),
            at(600, 1018, 1320, 1072),
            Edge::Bottom,
            screen,
            1.25,
        );
        assert_eq!(scaled.edge_strip(), Some(at(835, 0, 1085, 2)));
        let top = beside(
            at(0, 70, 1920, 1080),
            at(600, 8, 1320, 62),
            Edge::Top,
            screen,
            1.0,
        );
        assert_eq!(top.edge_strip(), None);
        // On a second screen it is at that screen's own top.
        let second = at(1920, -200, 3840, 880);
        let there = beside(
            at(1920, -200, 3840, 810),
            at(2520, 818, 3240, 872),
            Edge::Bottom,
            second,
            1.0,
        );
        assert_eq!(there.edge_strip(), Some(at(2780, -200, 2980, -198)));
    }

    #[test]
    fn the_pill_stays_under_a_top_dock_s_resting_place_while_the_dock_hides() {
        // The glass given here is where the dock rests. A dock that
        // hides itself slides its glass off the edge with a transform on
        // its page and the app is not told a new place for it (the dock's
        // tell_area runs when the dock is placed or the work area
        // changes, never during a slide). So the pill is placed once, 12
        // below the resting place, and does not follow the dock up or
        // jump when it comes back. If the app ever starts passing the
        // glass as it slides, the pill would ride with it: pass the
        // resting place.
        let screen = at(0, 0, 1920, 1080);
        let resting = at(560, 20, 1360, 84);
        let shown = beside(screen, resting, Edge::Top, screen, 1.0);
        // Hidden or shown, the app passes the same thing.
        let hidden = beside(screen, resting, Edge::Top, screen, 1.0);
        assert_eq!(shown.pill_top(), 96);
        assert_eq!(hidden.pill_top(), shown.pill_top());
    }

    #[test]
    fn the_island_centres_on_the_work_area_not_the_screen() {
        let screen = at(0, 0, 1920, 1080);
        let left = |area, glass, edge| beside(area, glass, edge, screen, 1.0).window_left(480);
        // Bottom and top: the work area is as wide as the screen.
        assert_eq!(left(screen, at(560, 996, 1360, 1060), Edge::Bottom), 720);
        assert_eq!(
            left(at(0, 72, 1920, 1080), at(560, 8, 1360, 72), Edge::Top),
            720
        );
        // Left and right with the dock's room kept: the work area starts
        // at the dock's glass, and the Island is 36 to the other side of
        // the screen's centre.
        assert_eq!(
            left(at(72, 0, 1920, 1080), at(8, 140, 72, 940), Edge::Left),
            756
        );
        assert_eq!(
            left(at(0, 0, 1848, 1080), at(1848, 140, 1912, 940), Edge::Right),
            684
        );
        // Left and right with the dock floating, its room not kept: other
        // windows may go under the dock, but the Island's work area is
        // still the screen minus the dock.
        assert_eq!(left(screen, at(20, 140, 84, 940), Edge::Left), 762);
        assert_eq!(left(screen, at(1836, 140, 1900, 940), Edge::Right), 678);
        // Figma's own boards, 1440 wide: "the work area (84 to 1440 px)"
        // and "(0 to 1356 px)". The 400 panel is centred at 762 and 678.
        let board = at(0, 0, 1440, 900);
        let on_board = |glass, edge| beside(board, glass, edge, board, 1.0);
        assert_eq!(
            on_board(at(20, 100, 84, 800), Edge::Left).span(),
            (84, 1440)
        );
        assert_eq!(
            on_board(at(1356, 100, 1420, 800), Edge::Right).span(),
            (0, 1356)
        );
        assert_eq!(
            on_board(at(20, 100, 84, 800), Edge::Left).window_left(400),
            562
        );
        assert_eq!(
            on_board(at(1356, 100, 1420, 800), Edge::Right).window_left(400),
            478
        );
        // A second screen to the left of the first.
        let other = at(-1920, 0, 0, 1080);
        assert_eq!(
            beside(other, at(-1360, 996, -560, 1060), Edge::Bottom, other, 1.0).window_left(480),
            -1200
        );
        assert_eq!(
            beside(other, at(-1900, 140, -1836, 940), Edge::Left, other, 1.0).window_left(480),
            -1158
        );
    }

    #[test]
    fn the_panel_keeps_eight_from_the_dock_and_from_the_screen_s_edge() {
        // "The panel keeps 8 px from the dock and the screen edge"
        // (730:77789). Centred on the work area it does, on any screen
        // with room for it; this says so for the narrowest Windows
        // allows comfortably (1024 wide at 100%, 1280 at 125% and 150%).
        for (width, scale) in [
            (1920, 1.0),
            (1440, 1.0),
            (1024, 1.0),
            (1280, 1.25),
            (1280, 1.5),
        ] {
            let screen = at(0, 0, width, 900);
            let depth = px(64.0, scale);
            let gap = px(20.0, scale);
            for (edge, glass) in [
                (Edge::Left, at(gap, 100, gap + depth, 800)),
                (Edge::Right, at(width - gap - depth, 100, width - gap, 800)),
            ] {
                let placed = beside(screen, glass, edge, screen, scale);
                let panel = px(PANEL_WIDTH_DIP, scale);
                let from = placed.window_left(panel);
                let to = from + panel;
                let margin = px(PANEL_MARGIN_DIP, scale);
                let (dock_side, far_side) = match edge {
                    Edge::Left => (from - glass.right, width - to),
                    _ => (glass.left - to, from),
                };
                assert!(
                    dock_side >= margin,
                    "{width} at {scale}, {edge:?}: {dock_side} from the dock"
                );
                assert!(
                    far_side >= margin,
                    "{width} at {scale}, {edge:?}: {far_side} from the edge"
                );
            }
        }
    }

    #[test]
    fn a_scenes_timer_ask_is_taken_once_by_whichever_comes_first() {
        let ask = TimerAsk {
            minutes: 25,
            focus_widget: Some(4),
        };
        let mut waiting = WaitingTimer::default();
        assert_eq!(waiting.take(0), None);
        // The Scene came on as the app started; the page loads 3 s later.
        waiting.ask(ask, 1_000);
        assert_eq!(waiting.take(4_000), Some(ask));
        // Told as well: it finds nothing, so the timer starts once.
        assert_eq!(waiting.take(4_001), None);
    }

    #[test]
    fn an_ask_nobody_took_in_time_is_dropped_and_a_newer_one_takes_its_place() {
        let first = TimerAsk {
            minutes: 25,
            focus_widget: None,
        };
        let mut waiting = WaitingTimer::default();
        waiting.ask(first, 0);
        assert_eq!(waiting.take(TIMER_ASK_WAITS_MS + 1), None);
        // Dropped for good, not kept for a later look.
        assert_eq!(waiting.take(10), None);
        let second = TimerAsk {
            minutes: 25,
            focus_widget: Some(7),
        };
        waiting.ask(first, 0);
        waiting.ask(second, 500);
        assert_eq!(waiting.take(TIMER_ASK_WAITS_MS), Some(second));
    }

    #[test]
    fn a_damaged_choices_file_is_not_the_user_having_chosen_nothing() {
        // KD-101: only what is choices is read as choices.
        assert_eq!(
            Choices::parse("{\"nextEvent\":false}"),
            Some(Choices { next_event: false })
        );
        // A choice the file lacks is its default.
        assert_eq!(Choices::parse("{}"), Some(Choices::default()));
        for damaged in [
            "",
            "{\"nextEvent\": fal",
            "null",
            "[]",
            "{\"nextEvent\":\"no\"}",
        ] {
            assert_eq!(Choices::parse(damaged), None, "{damaged}");
        }
    }

    #[test]
    fn the_island_shows_the_next_event_unless_the_user_turned_it_off() {
        assert!(Choices::default().next_event);
        // No file yet, a damaged one, or one without the choice: on.
        assert!(Choices::from_json("").next_event);
        assert!(Choices::from_json("{not json").next_event);
        assert!(Choices::from_json("{}").next_event);
        // What the user chose comes back as they left it.
        let off = Choices { next_event: false };
        assert_eq!(Choices::from_json(&off.to_json()), off);
        assert_eq!(off.to_json(), r#"{"nextEvent":false}"#);
    }

    #[test]
    fn only_a_plain_https_address_is_opened() {
        for link in [
            "https://meet.example.com/abc-defg-hij",
            "https://teams.example.com/l/meetup-join/19%3ameeting?context=%7b%22Tid%22%7d",
            "https://example.zoom.us:443/j/123?pwd=a.b_c",
        ] {
            assert_eq!(meeting_link(link), Some(link));
        }
        for link in [
            "",
            "https://",
            "http://meet.example.com/abc",
            "HTTPS://meet.example.com/abc",
            "file:///C:/Windows/System32/calc.exe",
            "C:\\Windows\\System32\\calc.exe",
            "ms-settings:privacy",
            "https:///C:/calc.exe",
            "https://user@evil.example/abc",
            "https://meet.example.com/a b",
            "https://meet.example.com/\"& calc",
            "https://meet.example.com/a\nb",
            "https://-bad.example/x",
            " https://meet.example.com/abc",
        ] {
            assert_eq!(meeting_link(link), None, "{link:?}");
        }
        let long = format!("https://meet.example.com/{}", "a".repeat(LINK_MAX));
        assert_eq!(meeting_link(&long), None);
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn pill() -> Vec<Rect> {
        vec![rect(900, 16, 1100, 60)]
    }

    #[test]
    fn nothing_is_covered_while_the_window_is_hidden() {
        let mut surface = Surface::default();
        assert!(surface.cover().is_empty());
        // The page has a surface, but the window is hidden.
        assert!(surface.shape(pill()).is_empty());
        // Shown: what the page said.
        assert_eq!(surface.shown(true), pill());
        // The hover level, then nothing live any more.
        let hover = vec![rect(810, 16, 1190, 124)];
        assert_eq!(surface.shape(hover.clone()), hover);
        assert!(surface.shape(Vec::new()).is_empty());
    }

    #[test]
    fn hiding_the_window_or_losing_the_page_covers_nothing() {
        let mut surface = Surface::default();
        surface.shown(true);
        surface.shape(pill());
        // A full-screen app came to the front.
        assert!(surface.shown(false).is_empty());
        // Back: the page draws what it drew.
        assert_eq!(surface.shown(true), pill());
        // The page reloads.
        assert!(surface.reset().is_empty());
        assert_eq!(surface.shape(pill()), pill());
    }

    #[test]
    fn a_finger_and_a_pen_are_told_from_a_mouse() {
        // A mouse: no extra information, or an app's own.
        assert!(!from_finger_or_pen(0));
        assert!(!from_finger_or_pen(0x1234_5678));
        // A finger (bit 7 set) and a pen (bit 7 clear), any contact id.
        assert!(from_finger_or_pen(0xFF51_5780));
        assert!(from_finger_or_pen(0xFF51_57FF));
        assert!(from_finger_or_pen(0xFF51_5700));
        assert!(from_finger_or_pen(0xFF51_5701));
        // Close, but not the mark.
        assert!(!from_finger_or_pen(0xFF51_5800));
        assert!(!from_finger_or_pen(0x0051_5780));
    }

    #[test]
    fn a_split_surface_is_two_spans_with_the_gap_between() {
        assert!(spans(&[]).is_empty());
        // One capsule, cut into rows.
        let one = [
            rect(904, 16, 1096, 18),
            rect(900, 18, 1100, 58),
            rect(904, 58, 1096, 60),
        ];
        assert_eq!(spans(&one), vec![(900, 1100)]);
        // Two, six pixels apart, given in any order.
        let two = [
            rect(1006, 16, 1200, 60),
            rect(804, 18, 996, 58),
            rect(800, 20, 1000, 56),
            rect(1010, 18, 1196, 58),
        ];
        assert_eq!(spans(&two), vec![(800, 1000), (1006, 1200)]);
        // Parts that only touch are one span.
        assert_eq!(
            spans(&[rect(0, 0, 10, 4), rect(10, 0, 20, 4)]),
            vec![(0, 20)]
        );
    }

    #[test]
    fn parts_land_on_screen_and_never_leave_the_window() {
        let parts = [
            Part {
                x: 139,
                y: 0,
                width: 202,
                height: 44,
            },
            // Reaches past the window's right edge.
            Part {
                x: 400,
                y: 10,
                width: 200,
                height: 20,
            },
            // Wholly outside, and empty.
            Part {
                x: 600,
                y: 0,
                width: 10,
                height: 10,
            },
            Part {
                x: 10,
                y: 10,
                width: 0,
                height: 10,
            },
        ];
        assert_eq!(
            on_screen(&parts, 720, 16, 480, 160),
            vec![rect(859, 16, 1061, 60), rect(1120, 26, 1200, 46)]
        );
        // Values no window has don't overflow.
        let wild = [Part {
            x: i32::MAX,
            y: i32::MIN,
            width: i32::MAX,
            height: i32::MAX,
        }];
        assert!(on_screen(&wild, 720, 16, 480, 160).is_empty());
    }

    #[test]
    fn windows_own_word_counts_with_one_screen_only() {
        // One screen: the window's look, or Windows' word.
        assert!(screen_taken(1, false, true));
        assert!(screen_taken(1, true, false));
        assert!(!screen_taken(1, false, false));
        // Several: a film on another screen is Windows' word for the
        // whole PC, and doesn't keep the Island from this one.
        assert!(!screen_taken(2, true, false));
        assert!(screen_taken(2, true, true));
        assert!(screen_taken(3, false, true));
        // No screen counted (the call failed): as one.
        assert!(screen_taken(0, true, false));
    }

    #[test]
    fn what_is_due_shows_on_a_free_screen() {
        assert_eq!(due(false, || false), Due::Show);
    }

    #[test]
    fn what_is_due_waits_for_the_dock_without_a_look_of_its_own() {
        let mut looked = false;
        let what = due(true, || {
            looked = true;
            true
        });
        assert_eq!(what, Due::Wait);
        assert!(!looked, "the dock knows: Windows is asked nothing");
    }

    #[test]
    fn what_is_due_stays_away_from_a_game_the_dock_heard_nothing_of() {
        // KD-211, CI job 159357311540: the dock dropped Windows' notice,
        // and a toast came over the game after 479 ms.
        assert_eq!(due(false, || true), Due::LookAgain);
    }

    #[test]
    fn a_filled_screen_is_looked_at_again_one_look_at_a_time() {
        let mut held = HeldBack::default();
        assert_eq!(held.filled(), Some(0), "the first find sends for a look");
        assert_eq!(held.filled(), None, "and no second one beside it");
        held.looked();
        assert_eq!(held, HeldBack::Held(1));
        assert_eq!(held.filled(), Some(1));
        held.looked();
        assert_eq!(held.filled(), Some(2));
    }

    #[test]
    fn a_free_screen_ends_the_looks() {
        let mut held = HeldBack::default();
        assert_eq!(held.filled(), Some(0));
        // Free while a look is on its way: that look still comes.
        held.free();
        assert_eq!(held, HeldBack::Looking(0));
        held.looked();
        held.free();
        assert_eq!(held, HeldBack::No);
        // The next game starts from the first look, and is logged again.
        assert_eq!(held.filled(), Some(0));
        assert!(HeldBack::first(0));
        assert!(!HeldBack::first(1));
    }

    #[test]
    fn the_first_look_comes_soon_then_one_a_second_and_rare_later() {
        assert_eq!(look_again_after_ms(0), 250);
        assert_eq!(look_again_after_ms(1), 1_000);
        assert_eq!(look_again_after_ms(30), 1_000);
        assert_eq!(look_again_after_ms(31), 5_000);
        assert_eq!(look_again_after_ms(u32::MAX), 5_000);
    }

    /// A clock the test sets (whole ms), and a keeper on it: what it was
    /// told and when it told the page.
    struct Kept {
        clock: std::sync::Arc<std::sync::atomic::AtomicU32>,
        say: std::sync::mpsc::Sender<Wait>,
        told: Receiver<f64>,
        thread: std::thread::JoinHandle<()>,
    }

    impl Kept {
        fn at(start: u32) -> Self {
            let clock = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(start));
            let (say, heard) = std::sync::mpsc::channel();
            let (tell, told) = std::sync::mpsc::channel();
            let read = clock.clone();
            let thread = std::thread::spawn(move || {
                let now = || f64::from(read.load(std::sync::atomic::Ordering::SeqCst));
                keep_time(&heard, now, || assert!(tell.send(now()).is_ok()));
            });
            Self {
                clock,
                say,
                told,
                thread,
            }
        }
        fn say(&self, word: Wait) {
            assert!(self.say.send(word).is_ok());
        }
        fn set(&self, now: u32) {
            self.clock.store(now, std::sync::atomic::Ordering::SeqCst);
        }
        fn told(&self) -> Option<f64> {
            self.told.recv_timeout(Duration::from_secs(5)).ok()
        }
        /// Closes it, and gives what it still told: the thread ends by
        /// itself, whatever it waited for.
        fn close(self) -> Vec<f64> {
            drop(self.say);
            assert!(self.thread.join().is_ok());
            self.told.try_iter().collect()
        }
    }

    const HOUR: u32 = 3_600_000;

    #[test]
    fn an_island_that_is_off_or_shows_no_event_reads_no_calendar() {
        assert!(IslandMode::Automatic.needs_calendar(true));
        assert!(IslandMode::Always.needs_calendar(true));
        assert!(!IslandMode::Off.needs_calendar(true));
        for mode in IslandMode::ALL {
            assert!(!mode.needs_calendar(false), "{mode:?}");
        }
    }

    #[test]
    fn a_moment_that_has_come_is_told_once() {
        let kept = Kept::at(1000);
        kept.say(Wait::For(Some(900.0)));
        assert_eq!(kept.told(), Some(1000.0));
        kept.say(Wait::Look);
        assert!(kept.close().is_empty());
    }

    #[test]
    fn a_newer_ask_takes_the_place_of_the_one_before() {
        let kept = Kept::at(0);
        // Ten songs in a row, each with the evening's event after it.
        for _ in 0..10 {
            kept.say(Wait::For(Some(f64::from(5 * HOUR))));
        }
        // One that has come already: told once, and with it all ten are
        // heard. Nothing of them is left when their moment comes.
        kept.say(Wait::For(Some(0.0)));
        assert_eq!(kept.told(), Some(0.0));
        kept.set(6 * HOUR);
        kept.say(Wait::Look);
        assert!(kept.close().is_empty());
    }

    #[test]
    fn a_moment_further_off_than_one_wait_is_still_waited_for() {
        let kept = Kept::at(0);
        kept.say(Wait::For(Some(f64::from(20 * HOUR))));
        // Longer than its longest wait, and not there yet: a look says so,
        // and the page does not have to ask again.
        kept.set(7 * HOUR);
        kept.say(Wait::Look);
        assert_eq!(kept.told(), Some(f64::from(7 * HOUR)));
        kept.set(20 * HOUR);
        kept.say(Wait::Look);
        assert_eq!(kept.told(), Some(f64::from(20 * HOUR)));
        kept.say(Wait::Look);
        assert!(kept.close().is_empty());
    }

    #[test]
    fn it_goes_by_the_clock_not_by_how_long_it_waited() {
        let kept = Kept::at(0);
        // The wait of 30 ms ends with the clock still before the moment.
        kept.say(Wait::For(Some(30.0)));
        std::thread::sleep(Duration::from_millis(120));
        assert!(kept.told.try_recv().is_err());
        kept.set(31);
        assert_eq!(kept.told(), Some(31.0));
        assert!(kept.close().is_empty());
    }
}
