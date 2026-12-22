//! Desktop widgets: which ones are out, at what size and where. Positions
//! are in DIP from the top-left of the primary screen's work area (the
//! screen less the dock), so a change of scale keeps every widget where the
//! user put it.
//!
//! Sizes are the spacing sheet's (docs/widget-layout-rules.md): S 164 x 164,
//! M 344 x 164 and L 344 x 344.

use serde::{Deserialize, Serialize};

/// A widget kind the app can draw. Step 7 brings the platform with Date,
/// Analog clock, Week number, Memory, CPU, Battery, Keep awake, Stopwatch,
/// Recycle Bin, Now playing, Focus timer, Weather and Next event; the rest
/// of the launch set follows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetKind {
    Date,
    AnalogClock,
    WeekNumber,
    Memory,
    Cpu,
    Battery,
    KeepAwake,
    Stopwatch,
    RecycleBin,
    NowPlaying,
    Focus,
    Weather,
    NextEvent,
    Timer,
    WorldClock,
    Calculator,
    UnitConverter,
    Clock,
    Alarm,
    Sun,
    TimeUntil,
    TimeZones,
    Trip,
    Todos,
    QuickNote,
    StickyNote,
    Holidays,
    BreakReminder,
    Water,
    StandUp,
    Breathing,
    EyeRest,
    JsonFormatter,
    Base64,
    Uuid,
    ColourPicker,
    ColourCodes,
    Palette,
    ContrastChecker,
    Brightness,
    WarmScreen,
    Uptime,
    NetworkSpeed,
    Wifi,
    Bluetooth,
    HeadphoneBattery,
    ControllerBattery,
    // Online widgets (lane 3, `online::kinds`).
    GithubStreak,
    GithubPulls,
    GithubChecks,
    GithubStars,
    LiveTimer,
    Bitrate,
    DroppedFrames,
    Recording,
    HourlyForecast,
    FiveDayForecast,
    UvIndex,
    Wind,
    ExchangeRates,
    CurrencyConverter,
    Headlines,
    RssFeed,
    ReadLater,
    CalendarToday,
    WeekAgenda,
    JoinMeeting,
    OnThisDay,
    Latency,
    BuildStatus,
    VercelDeploys,
    NetlifyDeploys,
}

/// Netlify's client ID for the app, from the build's environment.
const fn netlify_client() -> Option<&'static str> {
    option_env!("KALEO_NETLIFY_CLIENT_ID")
}

impl WidgetKind {
    /// What the widget is called in menus and by Narrator.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::AnalogClock => "Analog clock",
            Self::WeekNumber => "Week number",
            Self::Memory => "Memory",
            Self::Cpu => "CPU",
            Self::Battery => "Battery",
            Self::KeepAwake => "Keep awake",
            Self::Stopwatch => "Stopwatch",
            Self::RecycleBin => "Recycle Bin",
            Self::NowPlaying => "Now playing",
            Self::Focus => "Focus timer",
            Self::Weather => "Weather",
            Self::NextEvent => "Next event",
            Self::Timer => "Timer",
            Self::WorldClock => "World clock",
            Self::Calculator => "Calculator",
            Self::UnitConverter => "Unit converter",
            Self::Clock => "Clock",
            Self::Alarm => "Alarm",
            Self::Sun => "Sunrise and sunset",
            Self::TimeUntil => "Time until",
            Self::TimeZones => "Time zones",
            Self::Trip => "Trip countdown",
            Self::Todos => "To-dos",
            Self::QuickNote => "Quick note",
            Self::StickyNote => "Sticky note",
            Self::Holidays => "Holidays",
            Self::BreakReminder => "Break reminder",
            Self::Water => "Water",
            Self::StandUp => "Stand up",
            Self::Breathing => "Breathing",
            Self::EyeRest => "Eye rest",
            Self::JsonFormatter => "JSON formatter",
            Self::Base64 => "Base64",
            Self::Uuid => "UUID",
            Self::ColourPicker => "Colour picker",
            Self::ColourCodes => "Colour codes",
            Self::Palette => "Palette",
            Self::ContrastChecker => "Contrast checker",
            Self::Brightness => "Brightness",
            Self::WarmScreen => "Warm screen",
            Self::Uptime => "Uptime",
            Self::NetworkSpeed => "Network speed",
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::HeadphoneBattery => "Headphone battery",
            Self::ControllerBattery => "Controller battery",
            Self::GithubStreak => "GitHub streak",
            Self::GithubPulls => "GitHub PRs",
            Self::GithubChecks => "GitHub CI",
            Self::GithubStars => "GitHub stars",
            Self::LiveTimer => "Live timer",
            Self::Bitrate => "Bitrate",
            Self::DroppedFrames => "Dropped frames",
            Self::Recording => "Recording",
            Self::HourlyForecast => "Hourly forecast",
            Self::FiveDayForecast => "5-day forecast",
            Self::UvIndex => "UV index",
            Self::Wind => "Wind",
            Self::ExchangeRates => "Exchange rates",
            Self::CurrencyConverter => "Currency converter",
            Self::Headlines => "Headlines",
            Self::RssFeed => "RSS feed",
            Self::ReadLater => "Read later",
            Self::CalendarToday => "Calendar - Today",
            Self::WeekAgenda => "Week agenda",
            Self::JoinMeeting => "Join meeting",
            Self::OnThisDay => "On this day",
            Self::Latency => "Latency",
            Self::BuildStatus => "Build status",
            Self::VercelDeploys => "Vercel deploys",
            Self::NetlifyDeploys => "Netlify deploys",
        }
    }

    /// Whether the kind has a dock tile (Figma's Size=Dock) yet, so its
    /// menu offers "Pin to dock". Step 7 brings the core set's live
    /// readings; the clock and battery are already the tray's.
    #[must_use]
    pub const fn docks(self) -> bool {
        crate::online::kinds::docks(self)
            || matches!(
                self,
                Self::Memory
                    | Self::Cpu
                    | Self::Stopwatch
                    | Self::NowPlaying
                    | Self::Focus
                    | Self::Weather
                    | Self::Timer
                    | Self::WorldClock
                    | Self::Calculator
                    | Self::UnitConverter
                    | Self::Clock
                    | Self::Alarm
                    | Self::Sun
                    | Self::TimeUntil
                    | Self::TimeZones
                    | Self::Trip
                    | Self::Todos
                    | Self::QuickNote
                    | Self::StickyNote
                    | Self::Holidays
                    | Self::BreakReminder
                    | Self::Water
                    | Self::StandUp
                    | Self::Breathing
                    | Self::EyeRest
                    | Self::JsonFormatter
                    | Self::Base64
                    | Self::Uuid
                    | Self::ColourPicker
                    | Self::ColourCodes
                    | Self::Palette
                    | Self::ContrastChecker
                    | Self::Brightness
                    | Self::WarmScreen
                    | Self::Uptime
                    | Self::NetworkSpeed
                    | Self::Wifi
                    | Self::Bluetooth
                    | Self::HeadphoneBattery
                    | Self::ControllerBattery
            )
    }

    /// Whether the menu and the widget library offer it, in this build.
    #[must_use]
    pub fn offered(self) -> bool {
        self.offered_with(netlify_client())
    }

    /// Vercel deploys is hidden until after launch: its sign-in needs a
    /// server-side exchange we haven't built. Netlify deploys is hidden in
    /// a build without the app's client ID, where nobody could sign in.
    fn offered_with(self, netlify_client: Option<&str>) -> bool {
        match self {
            Self::VercelDeploys => false,
            // A repository variable that isn't set reaches the build empty.
            Self::NetlifyDeploys => netlify_client.is_some_and(|id| !id.is_empty()),
            _ => true,
        }
    }

    /// Every kind, in the order menus list them.
    pub const ALL: [Self; 72] = [
        Self::Date,
        Self::AnalogClock,
        Self::WeekNumber,
        Self::Memory,
        Self::Cpu,
        Self::Battery,
        Self::KeepAwake,
        Self::Stopwatch,
        Self::RecycleBin,
        Self::NowPlaying,
        Self::Focus,
        Self::Weather,
        Self::NextEvent,
        Self::Timer,
        Self::WorldClock,
        Self::Calculator,
        Self::UnitConverter,
        Self::Clock,
        Self::Alarm,
        Self::Sun,
        Self::TimeUntil,
        Self::TimeZones,
        Self::Trip,
        Self::Todos,
        Self::QuickNote,
        Self::StickyNote,
        Self::Holidays,
        Self::BreakReminder,
        Self::Water,
        Self::StandUp,
        Self::Breathing,
        Self::EyeRest,
        Self::JsonFormatter,
        Self::Base64,
        Self::Uuid,
        Self::ColourPicker,
        Self::ColourCodes,
        Self::Palette,
        Self::ContrastChecker,
        Self::Brightness,
        Self::WarmScreen,
        Self::Uptime,
        Self::NetworkSpeed,
        Self::Wifi,
        Self::Bluetooth,
        Self::HeadphoneBattery,
        Self::ControllerBattery,
        Self::GithubStreak,
        Self::GithubPulls,
        Self::GithubChecks,
        Self::GithubStars,
        Self::LiveTimer,
        Self::Bitrate,
        Self::DroppedFrames,
        Self::Recording,
        Self::HourlyForecast,
        Self::FiveDayForecast,
        Self::UvIndex,
        Self::Wind,
        Self::ExchangeRates,
        Self::CurrencyConverter,
        Self::Headlines,
        Self::RssFeed,
        Self::ReadLater,
        Self::CalendarToday,
        Self::WeekAgenda,
        Self::JoinMeeting,
        Self::OnThisDay,
        Self::Latency,
        Self::BuildStatus,
        Self::VercelDeploys,
        Self::NetlifyDeploys,
    ];
}

/// S, M or L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetSize {
    S,
    M,
    L,
}

impl WidgetSize {
    /// Width and height in DIP.
    #[must_use]
    pub const fn dip(self) -> (i32, i32) {
        match self {
            Self::S => (164, 164),
            Self::M => (344, 164),
            Self::L => (344, 344),
        }
    }
}

/// One widget on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlacedWidget {
    pub id: u32,
    pub kind: WidgetKind,
    pub size: WidgetSize,
    /// Left edge, DIP from the work area's left.
    pub x: i32,
    /// Top edge, DIP from the work area's top.
    pub y: i32,
}

/// The desktop's widgets, back to front, as they are saved. It can hold
/// kinds this build doesn't offer: they stay in it untouched, so they come
/// back in a build that does. [`WidgetLayout::shown`] is what is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WidgetLayout {
    pub items: Vec<PlacedWidget>,
    /// Widgets pinned to the dock, by id, in the order they sit there
    /// (the newest on the right, the first to drop when the dock is
    /// tight). Left out of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dock: Vec<u32>,
    /// Widgets that were held back when this was last saved, by id, so
    /// [`WidgetLayout::bring_back`] knows which are new on screen. Left out
    /// of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<u32>,
}

/// The space kept clear between a widget and the work area's edge.
pub const EDGE: i32 = 24;
/// The space between widgets a new one is placed with.
pub const GAP: i32 = 16;

impl WidgetLayout {
    /// The layout without the widgets this build holds back, on the desktop
    /// and in the dock. For drawing only: saving it would lose them.
    #[must_use]
    pub fn shown(&self) -> Self {
        self.shown_with(netlify_client())
    }

    fn shown_with(&self, netlify_client: Option<&str>) -> Self {
        let held = |id: &u32| {
            self.items
                .iter()
                .any(|item| item.id == *id && !item.kind.offered_with(netlify_client))
        };
        Self {
            items: self
                .items
                .iter()
                .filter(|item| !held(&item.id))
                .copied()
                .collect(),
            dock: self.dock.iter().filter(|id| !held(id)).copied().collect(),
            held_back: Vec::new(),
        }
    }

    /// The widgets this build holds back, by id.
    #[must_use]
    pub fn held(&self) -> Vec<u32> {
        self.held_with(netlify_client())
    }

    fn held_with(&self, netlify_client: Option<&str>) -> Vec<u32> {
        self.items
            .iter()
            .filter(|item| !item.kind.offered_with(netlify_client))
            .map(|item| item.id)
            .collect()
    }

    /// Widgets held back until now are drawn again: one whose place was
    /// taken meanwhile goes to the next free one, and the widget that took
    /// it stays. Widgets the user laid over each other are left alone. Call
    /// it once the layout fits `area`. Returns whether there is something
    /// to save.
    pub fn bring_back(&mut self, area: (i32, i32)) -> bool {
        self.bring_back_with(netlify_client(), area)
    }

    fn bring_back_with(&mut self, netlify_client: Option<&str>, area: (i32, i32)) -> bool {
        let held = self.held_with(netlify_client);
        if held == self.held_back {
            return false;
        }
        let mut back = std::mem::replace(&mut self.held_back, held);
        back.retain(|id| !self.held_back.contains(id));
        for id in back {
            let mut others = self.shown_with(netlify_client);
            others.items.retain(|item| item.id != id);
            if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
                let (width, height) = item.size.dip();
                // Two that come back over each other: the first one moves.
                let taken = others
                    .items
                    .iter()
                    .any(|other| covers(other, item.x, item.y, width, height));
                if taken && let Some(place) = others.free_place(width, height, area) {
                    (item.x, item.y) = place;
                }
            }
        }
        true
    }

    /// Whether a widget of `kind` is out. One held back isn't.
    #[must_use]
    pub fn has(&self, kind: WidgetKind) -> bool {
        kind.offered() && self.items.iter().any(|item| item.kind == kind)
    }

    /// Puts a new widget out at `size` in the first free place from the
    /// top-right corner of an `area` (width, height in DIP), down each
    /// column and then leftwards, and returns its id. When nothing is free
    /// it goes at the top-right corner, on top.
    pub fn add(&mut self, kind: WidgetKind, size: WidgetSize, area: (i32, i32)) -> u32 {
        let id = self
            .items
            .iter()
            .map(|item| item.id)
            .max()
            .map_or(1, |max| max + 1);
        let (width, height) = size.dip();
        let (x, y) = self.shown().free_place(width, height, area).unwrap_or((
            (area.0 - EDGE - width).max(0),
            EDGE.min((area.1 - height).max(0)),
        ));
        self.items.push(PlacedWidget {
            id,
            kind,
            size,
            x,
            y,
        });
        id
    }

    fn free_place(&self, width: i32, height: i32, area: (i32, i32)) -> Option<(i32, i32)> {
        let mut x = area.0 - EDGE - width;
        while x >= EDGE {
            let mut y = EDGE;
            while y + height <= area.1 - EDGE {
                let blocking = self
                    .items
                    .iter()
                    .find(|item| overlaps(item, x, y, width, height));
                match blocking {
                    None => return Some((x, y)),
                    Some(item) => y = item.y + item.size.dip().1 + GAP,
                }
            }
            x -= 8;
        }
        None
    }

    /// Takes a widget off the desktop, and out of the dock. Returns
    /// whether it was there.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.dock.retain(|docked| *docked != id);
        self.items.len() != before
    }

    /// Whether widget `id` is pinned to the dock.
    #[must_use]
    pub fn docked(&self, id: u32) -> bool {
        self.dock.contains(&id)
    }

    /// Pins widget `id` to the dock's right end. Returns whether it
    /// changed: a widget that isn't out, has no dock tile or is already
    /// there stays as it is.
    pub fn pin(&mut self, id: u32) -> bool {
        let docks = self
            .items
            .iter()
            .any(|item| item.id == id && item.kind.docks());
        if !docks || self.docked(id) {
            return false;
        }
        self.dock.push(id);
        true
    }

    /// Takes widget `id` out of the dock; it stays on the desktop.
    /// Returns whether it was there.
    pub fn unpin(&mut self, id: u32) -> bool {
        let before = self.dock.len();
        self.dock.retain(|docked| *docked != id);
        self.dock.len() != before
    }

    /// Drops dock entries that name no widget with a dock tile (a file
    /// edited by hand, or written by a later version). Returns whether
    /// anything went.
    pub fn tidy_dock(&mut self) -> bool {
        let before = self.dock.len();
        let mut seen = Vec::with_capacity(before);
        let items = &self.items;
        self.dock.retain(|id| {
            let fine =
                !seen.contains(id) && items.iter().any(|item| item.id == *id && item.kind.docks());
            seen.push(*id);
            fine
        });
        self.dock.len() != before
    }

    /// Changes a widget's size, keeping its top-right corner where it is
    /// (widgets start from the right) and the whole of it on screen.
    pub fn resize(&mut self, id: u32, size: WidgetSize, area: (i32, i32)) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let right = item.x + item.size.dip().0;
        item.size = size;
        let (x, y) = clamp(right - size.dip().0, item.y, size, area);
        item.x = x;
        item.y = y;
        true
    }

    /// Moves a widget, kept whole on screen, and brings it to the front.
    pub fn move_to(&mut self, id: u32, x: i32, y: i32, area: (i32, i32)) -> bool {
        let Some(at) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        let mut item = self.items.remove(at);
        (item.x, item.y) = clamp(x, y, item.size, area);
        self.items.push(item);
        true
    }

    /// Brings every widget back onto a work area that got smaller (a new
    /// resolution, a larger dock). Returns whether any moved. One held back
    /// keeps its place until a build draws it.
    pub fn fit(&mut self, area: (i32, i32)) -> bool {
        let mut moved = false;
        for item in self.items.iter_mut().filter(|item| item.kind.offered()) {
            let (x, y) = clamp(item.x, item.y, item.size, area);
            if (x, y) != (item.x, item.y) {
                (item.x, item.y) = (x, y);
                moved = true;
            }
        }
        moved
    }
}

/// Whether `item` is closer than the gap to that place.
fn overlaps(item: &PlacedWidget, x: i32, y: i32, width: i32, height: i32) -> bool {
    covers(item, x - GAP, y - GAP, width + 2 * GAP, height + 2 * GAP)
}

/// Whether `item` covers any of that place.
fn covers(item: &PlacedWidget, x: i32, y: i32, width: i32, height: i32) -> bool {
    let (w, h) = item.size.dip();
    x < item.x + w && item.x < x + width && y < item.y + h && item.y < y + height
}

/// `(x, y)` moved just enough for a widget of `size` to sit wholly inside
/// `area`; a widget larger than the area sits at its top-left.
fn clamp(x: i32, y: i32, size: WidgetSize, area: (i32, i32)) -> (i32, i32) {
    let (width, height) = size.dip();
    (x.min(area.0 - width).max(0), y.min(area.1 - height).max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: (i32, i32) = (1920, 1032);

    #[test]
    fn the_first_widget_goes_top_right() {
        let mut layout = WidgetLayout::default();
        let id = layout.add(WidgetKind::Date, WidgetSize::M, AREA);
        assert_eq!(id, 1);
        assert_eq!(
            layout.items[0],
            PlacedWidget {
                id: 1,
                kind: WidgetKind::Date,
                size: WidgetSize::M,
                x: 1920 - 24 - 344,
                y: 24
            }
        );
        assert!(layout.has(WidgetKind::Date));
    }

    #[test]
    fn the_next_ones_go_below_then_leftwards_never_overlapping() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::L, AREA);
        layout.add(WidgetKind::Date, WidgetSize::L, AREA);
        layout.add(WidgetKind::Date, WidgetSize::L, AREA);
        layout.add(WidgetKind::Date, WidgetSize::L, AREA);
        assert_eq!(
            (layout.items[1].x, layout.items[1].y),
            (1552, 24 + 344 + 16)
        );
        // A third doesn't fit the column (1032 - 24 = 1008 is the floor), so
        // it starts the next one, a gap to the left.
        assert_eq!(
            (layout.items[2].x, layout.items[2].y),
            (1552 - 344 - GAP, 24)
        );
        assert_eq!(
            (layout.items[3].x, layout.items[3].y),
            (1552 - 344 - GAP, 24 + 344 + 16)
        );
        for a in &layout.items {
            for b in &layout.items {
                if a.id != b.id {
                    assert!(
                        !overlaps(a, b.x, b.y, b.size.dip().0, b.size.dip().1),
                        "{a:?} {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_full_screen_still_takes_one_top_right() {
        let mut layout = WidgetLayout::default();
        for _ in 0..40 {
            layout.add(WidgetKind::Date, WidgetSize::L, (400, 400));
        }
        assert_eq!(layout.items.len(), 40);
        assert!(
            layout
                .items
                .iter()
                .all(|item| item.x >= 0 && item.x + 344 <= 400)
        );
    }

    #[test]
    fn ids_are_never_reused_while_a_higher_one_is_out() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        assert!(layout.remove(1));
        assert!(!layout.remove(1));
        assert_eq!(layout.add(WidgetKind::Date, WidgetSize::S, AREA), 3);
    }

    #[test]
    fn resizing_keeps_the_right_edge_and_stays_on_screen() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        let right = layout.items[0].x + 164;
        assert!(layout.resize(1, WidgetSize::L, AREA));
        assert_eq!(layout.items[0].x + 344, right);
        layout.move_to(1, 0, 900, AREA);
        assert!(layout.resize(1, WidgetSize::L, AREA));
        assert_eq!((layout.items[0].x, layout.items[0].y), (0, 1032 - 344));
        assert!(!layout.resize(9, WidgetSize::S, AREA));
    }

    #[test]
    fn moving_clamps_and_brings_to_the_front() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        assert!(layout.move_to(1, -50, 5000, AREA));
        assert_eq!(
            layout.items.last().map(|item| (item.id, item.x, item.y)),
            Some((1, 0, 1032 - 164))
        );
    }

    #[test]
    fn pins_to_the_dock_in_order_and_forgets_removed_widgets() {
        let area = (1920, 1032);
        let mut layout = WidgetLayout::default();
        let weather = layout.add(WidgetKind::Weather, WidgetSize::M, area);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, area);
        let cpu = layout.add(WidgetKind::Cpu, WidgetSize::S, area);
        assert!(layout.pin(cpu));
        assert!(layout.pin(weather));
        assert!(!layout.pin(weather), "already there");
        assert!(!layout.pin(date), "Date has no dock tile yet");
        assert!(!layout.pin(99), "no such widget");
        assert_eq!(layout.dock, vec![cpu, weather]);
        assert!(layout.unpin(cpu));
        assert!(!layout.unpin(cpu));
        assert!(layout.docked(weather));
        assert!(layout.remove(weather));
        assert!(layout.dock.is_empty());
    }

    #[test]
    fn the_dock_list_is_left_out_while_empty_and_read_when_absent() {
        let mut layout = WidgetLayout::default();
        let id = layout.add(WidgetKind::Focus, WidgetSize::S, (1920, 1032));
        let json = serde_json::to_string(&layout).unwrap_or_default();
        assert!(!json.contains("dock"), "{json}");
        let back: WidgetLayout = serde_json::from_str(&json).unwrap_or_default();
        assert_eq!(back, layout);
        layout.pin(id);
        let json = serde_json::to_string(&layout).unwrap_or_default();
        assert!(json.contains("\"dock\":[1]"), "{json}");
    }

    #[test]
    fn tidying_drops_unknown_twice_and_tileless_entries() {
        let mut layout = WidgetLayout::default();
        let area = (1920, 1032);
        let focus = layout.add(WidgetKind::Focus, WidgetSize::S, area);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, area);
        layout.dock = vec![focus, 42, date, focus];
        assert!(layout.tidy_dock());
        assert_eq!(layout.dock, vec![focus]);
        assert!(!layout.tidy_dock());
    }

    #[test]
    fn menus_offer_every_kind() {
        // A new kind breaks this match until it is counted here, and the
        // count then fails until the kind is in ALL: without it the dock
        // menu has no "Add … widget" for it.
        let kinds = |kind: WidgetKind| match kind {
            WidgetKind::Date
            | WidgetKind::AnalogClock
            | WidgetKind::WeekNumber
            | WidgetKind::Memory
            | WidgetKind::Cpu
            | WidgetKind::Battery
            | WidgetKind::KeepAwake
            | WidgetKind::Stopwatch
            | WidgetKind::RecycleBin
            | WidgetKind::NowPlaying
            | WidgetKind::Focus
            | WidgetKind::Weather
            | WidgetKind::NextEvent
            | WidgetKind::Timer
            | WidgetKind::WorldClock
            | WidgetKind::Calculator
            | WidgetKind::UnitConverter
            | WidgetKind::Clock
            | WidgetKind::Alarm
            | WidgetKind::Sun
            | WidgetKind::TimeUntil
            | WidgetKind::TimeZones
            | WidgetKind::Trip
            | WidgetKind::Todos
            | WidgetKind::QuickNote
            | WidgetKind::StickyNote
            | WidgetKind::Holidays
            | WidgetKind::BreakReminder
            | WidgetKind::Water
            | WidgetKind::StandUp
            | WidgetKind::Breathing
            | WidgetKind::EyeRest
            | WidgetKind::JsonFormatter
            | WidgetKind::Base64
            | WidgetKind::Uuid
            | WidgetKind::ColourPicker
            | WidgetKind::ColourCodes
            | WidgetKind::Palette
            | WidgetKind::ContrastChecker
            | WidgetKind::Brightness
            | WidgetKind::WarmScreen
            | WidgetKind::Uptime
            | WidgetKind::NetworkSpeed
            | WidgetKind::Wifi
            | WidgetKind::Bluetooth
            | WidgetKind::HeadphoneBattery
            | WidgetKind::ControllerBattery
            | WidgetKind::GithubStreak
            | WidgetKind::GithubPulls
            | WidgetKind::GithubChecks
            | WidgetKind::GithubStars
            | WidgetKind::LiveTimer
            | WidgetKind::Bitrate
            | WidgetKind::DroppedFrames
            | WidgetKind::Recording
            | WidgetKind::HourlyForecast
            | WidgetKind::FiveDayForecast
            | WidgetKind::UvIndex
            | WidgetKind::Wind
            | WidgetKind::ExchangeRates
            | WidgetKind::CurrencyConverter
            | WidgetKind::Headlines
            | WidgetKind::RssFeed
            | WidgetKind::ReadLater
            | WidgetKind::CalendarToday
            | WidgetKind::WeekAgenda
            | WidgetKind::JoinMeeting
            | WidgetKind::OnThisDay
            | WidgetKind::Latency
            | WidgetKind::BuildStatus
            | WidgetKind::VercelDeploys
            | WidgetKind::NetlifyDeploys => 72,
        };
        assert_eq!(WidgetKind::ALL.len(), kinds(WidgetKind::Date));
        for (at, kind) in WidgetKind::ALL.iter().enumerate() {
            assert!(
                !WidgetKind::ALL[..at].contains(kind),
                "{kind:?} is listed twice"
            );
        }
    }

    #[test]
    fn vercel_is_held_back_and_netlify_without_its_client_id() {
        let held = |client: Option<&str>| -> Vec<WidgetKind> {
            WidgetKind::ALL
                .into_iter()
                .filter(|kind| !kind.offered_with(client))
                .collect()
        };
        let both = [WidgetKind::VercelDeploys, WidgetKind::NetlifyDeploys];
        assert_eq!(held(None), both);
        assert_eq!(held(Some("")), both);
        assert_eq!(held(Some("an-id")), [WidgetKind::VercelDeploys]);

        // This build goes by the ID it was made with.
        for kind in WidgetKind::ALL {
            assert_eq!(kind.offered(), kind.offered_with(netlify_client()));
        }
    }

    /// A saved layout with both deploy widgets: Vercel's on the desktop,
    /// Netlify's in the dock too, between two others.
    fn with_deploys() -> WidgetLayout {
        serde_json::from_value(serde_json::json!({
            "items": [
                { "id": 1, "kind": "cpu", "size": "S", "x": 1732, "y": 24 },
                { "id": 2, "kind": "vercelDeploys", "size": "M", "x": 1552, "y": 204 },
                { "id": 3, "kind": "netlifyDeploys", "size": "S", "x": 1732, "y": 384 },
                { "id": 4, "kind": "weather", "size": "S", "x": 1732, "y": 564 },
                { "id": 9, "kind": "vercelDeploys", "size": "S", "x": 1732, "y": 900 },
            ],
            "dock": [1, 3, 4],
        }))
        .unwrap_or_default()
    }

    #[test]
    fn a_saved_widget_that_is_held_back_isnt_drawn_and_leaves_no_gap() {
        let layout = with_deploys();
        let drawn = |client: Option<&str>| {
            let shown = layout.shown_with(client);
            let ids: Vec<u32> = shown.items.iter().map(|item| item.id).collect();
            for item in &shown.items {
                assert!(layout.items.contains(item), "the others keep their places");
            }
            (ids, shown.dock)
        };
        assert_eq!(drawn(None), (vec![1, 4], vec![1, 4]));
        assert_eq!(drawn(Some("")), (vec![1, 4], vec![1, 4]));
        assert_eq!(drawn(Some("an-id")), (vec![1, 3, 4], vec![1, 3, 4]));

        // This build goes by the ID it was made with.
        let netlify = WidgetKind::NetlifyDeploys.offered();
        assert_eq!(layout.shown(), layout.shown_with(netlify_client()));
        assert_eq!(layout.has(WidgetKind::NetlifyDeploys), netlify);
        assert!(!layout.has(WidgetKind::VercelDeploys));
        assert_eq!(
            layout.held(),
            if netlify { vec![2, 9] } else { vec![2, 3, 9] }
        );
    }

    #[test]
    fn every_change_saves_what_is_held_back_as_it_was() {
        type Change = fn(&mut WidgetLayout) -> bool;
        let before = with_deploys();
        let held = |layout: &WidgetLayout| -> Vec<PlacedWidget> {
            let ids = before.held();
            let items = layout.items.iter();
            items
                .filter(|item| ids.contains(&item.id))
                .copied()
                .collect()
        };
        let changes: [(&str, Change); 8] = [
            ("move", |layout| layout.move_to(1, 100, 100, AREA)),
            ("add", |layout| {
                // Never the id of one held back, though none higher is drawn.
                layout.add(WidgetKind::Date, WidgetSize::S, AREA) == 10
            }),
            ("remove", |layout| layout.remove(4)),
            ("resize", |layout| layout.resize(1, WidgetSize::L, AREA)),
            ("pin", |layout| layout.unpin(4) && layout.pin(4)),
            ("unpin", |layout| layout.unpin(1)),
            ("tidy", |layout| !layout.tidy_dock()),
            ("fit", |layout| layout.fit((1280, 680))),
        ];
        for (name, change) in changes {
            let mut layout = with_deploys();
            assert!(change(&mut layout), "{name}");
            let file = serde_json::to_string(&layout).unwrap_or_default();
            let saved: WidgetLayout = serde_json::from_str(&file).unwrap_or_default();
            assert_eq!(held(&saved), held(&before), "{name}");
            assert!(saved.docked(3), "{name}");
        }
    }

    #[test]
    fn a_new_widget_can_take_the_place_of_one_held_back() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::VercelDeploys, WidgetSize::S, AREA);
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        let places: Vec<_> = layout.items.iter().map(|item| (item.x, item.y)).collect();
        assert_eq!(places[0], places[1]);
    }

    /// What a build with that client ID does when it loads `layout`, and
    /// what it saves.
    fn loaded(mut layout: WidgetLayout, client: Option<&str>) -> WidgetLayout {
        layout.bring_back_with(client, AREA);
        assert!(!layout.bring_back_with(client, AREA), "once is enough");
        let file = serde_json::to_string(&layout).unwrap_or_default();
        serde_json::from_str(&file).unwrap_or_default()
    }

    fn at(layout: &WidgetLayout, id: u32) -> Option<(i32, i32)> {
        let item = layout.items.iter().find(|item| item.id == id)?;
        Some((item.x, item.y))
    }

    #[test]
    fn one_that_comes_back_gives_way_to_what_took_its_place() {
        let mut layout = WidgetLayout::default();
        let netlify = layout.add(WidgetKind::NetlifyDeploys, WidgetSize::S, AREA);
        let place = at(&layout, netlify);

        // Held back, a Date goes on its spot.
        let mut layout = loaded(layout, None);
        assert_eq!(layout.held_back, [netlify]);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        assert!(layout.move_to(date, AREA.0 - EDGE - 164, EDGE, AREA));
        assert_eq!(at(&layout, date), place);

        // Offered again: the Date stays, Netlify takes the next free place.
        let layout = loaded(layout, Some("an-id"));
        assert_eq!(at(&layout, date), place);
        assert_eq!(at(&layout, netlify), Some((1732, 24 + 164 + GAP)));
        assert!(layout.held_back.is_empty());
    }

    #[test]
    fn one_that_comes_back_to_a_free_place_stays_there() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::NetlifyDeploys, WidgetSize::S, AREA);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        // Closer than the gap, as a user may leave them.
        assert!(layout.move_to(date, 1732, 24 + 164 + 2, AREA));
        let before = layout.items.clone();
        let layout = loaded(loaded(layout, None), Some("an-id"));
        assert_eq!(layout.items, before);
    }

    #[test]
    fn widgets_the_user_laid_over_each_other_are_left_alone() {
        let mut layout = WidgetLayout::default();
        for kind in [
            WidgetKind::NetlifyDeploys,
            WidgetKind::Date,
            WidgetKind::Cpu,
        ] {
            let id = layout.add(kind, WidgetSize::S, AREA);
            assert!(layout.move_to(id, 300, 300, AREA));
        }
        let before = layout.clone();
        assert_eq!(loaded(layout, Some("an-id")), before);
    }

    #[test]
    fn a_smaller_work_area_brings_widgets_back() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::M, AREA);
        assert!(layout.fit((1280, 680)));
        assert_eq!((layout.items[0].x, layout.items[0].y), (1280 - 344, 24));
        assert!(!layout.fit((1280, 680)));
    }

    #[test]
    fn the_layout_round_trips_as_json() -> Result<(), serde_json::Error> {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::L, AREA);
        let json = serde_json::to_string(&layout)?;
        assert_eq!(
            json,
            r#"{"items":[{"id":1,"kind":"date","size":"L","x":1552,"y":24}]}"#
        );
        assert_eq!(serde_json::from_str::<WidgetLayout>(&json)?, layout);
        Ok(())
    }

    #[test]
    fn a_clock_is_saved_by_its_kind_name() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::AnalogClock, WidgetSize::S, AREA);
        let saved = serde_json::to_string(&layout).unwrap_or_default();
        assert!(saved.contains(r#""kind":"analogClock""#), "{saved}");
        assert_eq!(WidgetKind::AnalogClock.name(), "Analog clock");
        assert!(layout.has(WidgetKind::AnalogClock));
        assert!(!layout.has(WidgetKind::Date));
    }
}
