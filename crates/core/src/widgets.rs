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
    Gpu,
    GpuTemperature,
    DiskSpace,
    BatteryHealth,
    Month,
    QuoteOfTheDay,
    WordOfTheDay,
    MiniPlayer,
    Volume,
    AudioOutput,
    SleepTimer,
    RecentlyPlayed,
    Waveform,
    DoNotDisturb,
    SessionTimer,
    GameLibrary,
    DownloadQueue,
    Downloads,
    Screenshots,
    Screenshot,
    PinnedFiles,
    RecentFiles,
    QuickLauncher,
    Search,
    Commands,
    ScreenTime,
    GitBranch,
    DevServers,
    PortMonitor,
    ClaudeCode,
    ClipboardHistory,
    DockerContainers,
    Ruler,
    ReferenceImage,
    ExportProgress,
    MicLevel,
    Notifications,
    /// Files parked for later (lane 4, `shelf`; Figma 930:41220).
    FileShelf,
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

/// The services a build can sign in to. Each needs the app's client ID
/// there, from the build's environment; without it nobody could connect, so
/// the widgets that need the sign-in are held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SignIns {
    github: bool,
    netlify: bool,
}

/// This build's.
const SIGN_INS: SignIns = SignIns {
    github: is_set(option_env!("KALEO_GITHUB_CLIENT_ID")),
    netlify: is_set(option_env!("KALEO_NETLIFY_CLIENT_ID")),
};

/// A repository variable that isn't set reaches the build empty.
const fn is_set(id: Option<&str>) -> bool {
    matches!(id, Some(id) if !id.is_empty())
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
            Self::Gpu => "GPU",
            Self::GpuTemperature => "GPU temperature",
            Self::DiskSpace => "Disk space",
            Self::BatteryHealth => "Battery health",
            Self::Month => "Month",
            Self::QuoteOfTheDay => "Quote of the day",
            Self::WordOfTheDay => "Word of the day",
            Self::MiniPlayer => "Mini player",
            Self::Volume => "Volume",
            Self::AudioOutput => "Audio output",
            Self::SleepTimer => "Sleep timer",
            Self::RecentlyPlayed => "Recently played",
            Self::Waveform => "Waveform",
            Self::DoNotDisturb => "Do not disturb",
            Self::SessionTimer => "Session timer",
            Self::GameLibrary => "Game library",
            Self::DownloadQueue => "Download queue",
            Self::Downloads => "Downloads",
            Self::Screenshots => "Screenshots",
            Self::Screenshot => "Screenshot",
            Self::PinnedFiles => "Pinned files",
            Self::RecentFiles => "Recent files",
            Self::QuickLauncher => "Quick launcher",
            Self::Search => "Search",
            Self::Commands => "Commands",
            Self::ScreenTime => "Screen time",
            Self::GitBranch => "Git branch",
            Self::DevServers => "Dev servers",
            Self::PortMonitor => "Port monitor",
            Self::ClaudeCode => "Claude Code usage",
            Self::ClipboardHistory => "Clipboard history",
            Self::DockerContainers => "Docker containers",
            Self::Ruler => "Ruler",
            Self::ReferenceImage => "Reference image",
            Self::ExportProgress => "Export progress",
            Self::MicLevel => "Mic level",
            Self::Notifications => "Notifications",
            Self::FileShelf => "File shelf",
            _ => crate::online::kinds::name(self),
        }
    }

    /// Whether the kind does its job without being seen: it rings, reminds
    /// or tints the screen. Its page runs for that, hidden, while it waits
    /// for room or is put away with another Scene. The same kinds as
    /// `works` in `src/widgets/local/registry.tsx`, which a test there
    /// compares.
    #[must_use]
    pub const fn works_unseen(self) -> bool {
        matches!(
            self,
            Self::Timer
                | Self::Alarm
                | Self::BreakReminder
                | Self::Water
                | Self::StandUp
                | Self::EyeRest
                | Self::WarmScreen
        )
    }

    /// Whether the kind has a dock tile (Figma's Size=Dock) yet, so its
    /// menu offers "Pin to dock".
    #[must_use]
    pub const fn docks(self) -> bool {
        crate::online::kinds::docks(self)
            || matches!(
                self,
                Self::Date
                    | Self::AnalogClock
                    | Self::WeekNumber
                    | Self::Memory
                    | Self::Cpu
                    | Self::Battery
                    | Self::KeepAwake
                    | Self::Stopwatch
                    | Self::RecycleBin
                    | Self::NowPlaying
                    | Self::Focus
                    | Self::NextEvent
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
                    | Self::Gpu
                    | Self::GpuTemperature
                    | Self::DiskSpace
                    | Self::BatteryHealth
                    | Self::Month
                    | Self::QuoteOfTheDay
                    | Self::WordOfTheDay
                    | Self::MiniPlayer
                    | Self::Volume
                    | Self::AudioOutput
                    | Self::SleepTimer
                    | Self::RecentlyPlayed
                    | Self::Waveform
                    | Self::DoNotDisturb
                    | Self::SessionTimer
                    | Self::GameLibrary
                    | Self::DownloadQueue
                    | Self::Downloads
                    | Self::Screenshots
                    | Self::Screenshot
                    | Self::PinnedFiles
                    | Self::RecentFiles
                    | Self::QuickLauncher
                    | Self::Search
                    | Self::Commands
                    | Self::ScreenTime
                    | Self::GitBranch
                    | Self::DevServers
                    | Self::PortMonitor
                    | Self::ClaudeCode
                    | Self::ClipboardHistory
                    | Self::DockerContainers
                    | Self::Ruler
                    | Self::ReferenceImage
                    | Self::ExportProgress
                    | Self::MicLevel
                    | Self::Notifications
                    | Self::FileShelf
            )
    }

    /// Whether the menu and the widget library offer it, in this build.
    #[must_use]
    pub fn offered(self) -> bool {
        self.offered_with(SIGN_INS)
    }

    /// Vercel deploys is hidden until after launch: its sign-in needs a
    /// server-side exchange we haven't built. The GitHub widgets and Netlify
    /// deploys are hidden in a build that can't sign in there.
    const fn offered_with(self, sign_ins: SignIns) -> bool {
        match self {
            Self::VercelDeploys => false,
            Self::NetlifyDeploys => sign_ins.netlify,
            Self::GithubStreak
            | Self::GithubPulls
            | Self::GithubChecks
            | Self::GithubStars
            | Self::BuildStatus => sign_ins.github,
            _ => true,
        }
    }

    /// Every kind, in the order menus list them.
    pub const ALL: [Self; 110] = [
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
        Self::Gpu,
        Self::GpuTemperature,
        Self::DiskSpace,
        Self::BatteryHealth,
        Self::Month,
        Self::QuoteOfTheDay,
        Self::WordOfTheDay,
        Self::MiniPlayer,
        Self::Volume,
        Self::AudioOutput,
        Self::SleepTimer,
        Self::RecentlyPlayed,
        Self::Waveform,
        Self::DoNotDisturb,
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
        Self::SessionTimer,
        Self::GameLibrary,
        Self::DownloadQueue,
        Self::Downloads,
        Self::Screenshots,
        Self::Screenshot,
        Self::PinnedFiles,
        Self::RecentFiles,
        Self::QuickLauncher,
        Self::Search,
        Self::Commands,
        Self::ScreenTime,
        Self::GitBranch,
        Self::DevServers,
        Self::PortMonitor,
        Self::ClaudeCode,
        Self::ClipboardHistory,
        Self::DockerContainers,
        Self::Ruler,
        Self::ReferenceImage,
        Self::ExportProgress,
        Self::MicLevel,
        Self::Notifications,
        Self::FileShelf,
    ];
}

/// S, M or L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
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

impl PlacedWidget {
    /// Whether it stands [`NOWHERE`].
    const fn nowhere(&self) -> bool {
        self.x == NOWHERE.0 && self.y == NOWHERE.1
    }
}

/// Where a widget stands that was put in the dock with Edit dock and isn't
/// on the desktop. No place on the desktop is below 0. Such a widget is
/// saved as one that waits for room, so a build that knows nothing of this
/// keeps it, and gives it a place on the desktop.
const NOWHERE: (i32, i32) = (-1, -1);

/// The place the user gave a widget, or its first one, while Kaleo has it
/// somewhere else because the screen is too small for it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Home {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    /// The widgets it lay over or under there: the user's doing, so it
    /// may again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<u32>,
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
    /// Widgets no place was free for, by id, the longest waiting first.
    /// They aren't drawn there, but keep their dock tile, the place and
    /// size they had and what they do, and come back when there is room
    /// ([`WidgetLayout::settle`]). Left out of the file
    /// while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<u32>,
    /// Where the widgets belong that a smaller screen moved or has waiting.
    /// They go back there on a screen with room for it. Moving one by hand
    /// ends that: only the last place the user gave a widget counts. Left
    /// out of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub homes: Vec<Home>,
    /// The work area `homes` were moved for, so the same one again changes
    /// nothing. Left out of the file with `homes` empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fitted_to: Option<(i32, i32)>,
    /// A new widget's number is above this one: widgets put away with
    /// another Scene have those up to it (`crate::scenes`). Left out of the
    /// file while 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub above: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it so")]
const fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// A widget that was only in the dock and was taken out of it. It is nowhere
/// now, but what the user wrote or set in it stays on the PC under its
/// number, and the next one of its kind has that number again, and so all of
/// it (KD-417).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TakenOut {
    pub id: u32,
    pub kind: WidgetKind,
}

/// `gone` left the dock, where alone they were, and are in `taken_out` now;
/// what is out again isn't. For every change that is saved.
pub fn note_taken_out(
    taken_out: &mut Vec<TakenOut>,
    gone: &[PlacedWidget],
    out: impl Fn(u32) -> bool,
) {
    for PlacedWidget { id, kind, .. } in gone.iter().copied() {
        taken_out.retain(|one| one.id != id);
        taken_out.push(TakenOut { id, kind });
    }
    taken_out.retain(|one| !out(one.id));
}

/// The number the next widget of `kind` has again: the last one's that was
/// taken out of the dock, but for those in `not`: Edit dock's Undo may have
/// them back in another Scene.
#[must_use]
pub fn again(taken_out: &[TakenOut], kind: WidgetKind, not: &[u32]) -> Option<u32> {
    let mut of_kind = taken_out.iter().filter(|one| one.kind == kind);
    let last = of_kind.rfind(|one| !not.contains(&one.id));
    last.map(|one| one.id)
}

/// Above any number the user's own widgets have: where new ones begin in a
/// run that doesn't know all of those (its settings couldn't be read, or are
/// from a newer version). That run saves no widgets.
pub const FAR_ABOVE: u32 = 1_000_000;

/// Whether what works for `kinds` is wanted: `Some(true)` with one of them
/// out, `Some(false)` when it ends and what it kept for them goes, `None`
/// when that isn't known: none is out, but the user may have one that this
/// run can't see. One they removed themselves is gone either way.
#[must_use]
pub fn wanted(
    kinds: &[WidgetKind],
    out: impl Fn(WidgetKind) -> bool,
    all_known: bool,
    removed: &[WidgetKind],
) -> Option<bool> {
    if kinds.iter().any(|kind| out(*kind)) {
        Some(true)
    } else if all_known || kinds.iter().any(|kind| removed.contains(kind)) {
        Some(false)
    } else {
        None
    }
}

/// A widget just added, by id: whether it is out, or waits for room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    Placed(u32),
    Waiting(u32),
}

impl Added {
    #[must_use]
    pub const fn id(self) -> u32 {
        match self {
            Self::Placed(id) | Self::Waiting(id) => id,
        }
    }
}

/// What became of a waiting widget the user asked to place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placing {
    Placed,
    /// Nothing is free at that size. These smaller ones would fit now, the
    /// largest first.
    NoRoom {
        smaller: Vec<WidgetSize>,
    },
    /// It isn't waiting, this build holds it back, or the size is larger
    /// than its own.
    Refused,
}

/// The space kept clear between a widget and the work area's edge.
pub const EDGE: i32 = 24;
/// The space between widgets a new one is placed with.
pub const GAP: i32 = 16;

impl WidgetLayout {
    /// The layout as it is drawn: without the widgets this build holds back,
    /// and without those waiting for room on the desktop. The dock has room
    /// of its own, so a waiting one keeps its tile there. For drawing only:
    /// saving it would lose them.
    #[must_use]
    pub fn shown(&self) -> Self {
        self.shown_with(SIGN_INS)
    }

    fn shown_with(&self, sign_ins: SignIns) -> Self {
        let (waiting, items): (Vec<_>, Vec<_>) = self
            .items
            .iter()
            .filter(|item| item.kind.offered_with(sign_ins))
            .copied()
            .partition(|item| self.waiting.contains(&item.id));
        let offered = |id: &&u32| items.iter().chain(&waiting).any(|item| item.id == **id);
        Self {
            dock: self.dock.iter().filter(offered).copied().collect(),
            items,
            held_back: Vec::new(),
            waiting: Vec::new(),
            homes: Vec::new(),
            fitted_to: None,
            above: self.above,
        }
    }

    /// The widgets this build holds back, by id.
    #[must_use]
    pub fn held(&self) -> Vec<u32> {
        self.held_with(SIGN_INS)
    }

    fn held_with(&self, sign_ins: SignIns) -> Vec<u32> {
        self.items
            .iter()
            .filter(|item| !item.kind.offered_with(sign_ins))
            .map(|item| item.id)
            .collect()
    }

    /// The widgets waiting for room, the longest waiting first. One held
    /// back isn't among them, nor one that is only in the dock.
    #[must_use]
    pub fn waiting_items(&self) -> Vec<PlacedWidget> {
        self.unplaced().filter(|item| !item.nowhere()).collect()
    }

    /// The widgets that are only in the dock: not on the desktop, and not
    /// waiting for a place there.
    #[must_use]
    pub fn only_docked(&self) -> Vec<PlacedWidget> {
        self.unplaced().filter(PlacedWidget::nowhere).collect()
    }

    /// Whether widget `id` is one of those, held back or not.
    #[must_use]
    pub fn is_only_docked(&self, id: u32) -> bool {
        self.waiting.contains(&id)
            && self
                .items
                .iter()
                .any(|item| item.id == id && item.nowhere())
    }

    fn unplaced(&self) -> impl Iterator<Item = PlacedWidget> {
        self.waiting
            .iter()
            .filter_map(|id| self.items.iter().find(|item| item.id == *id))
            .filter(|item| item.kind.offered())
            .copied()
    }

    /// Whether a widget of `kind` waits for room.
    #[must_use]
    pub fn waits(&self, kind: WidgetKind) -> bool {
        self.waiting_items().iter().any(|item| item.kind == kind)
    }

    /// Whether a widget of `kind` does its job, seen or waiting for room:
    /// only with the last one gone does what it does stop.
    #[must_use]
    pub fn works(&self, kind: WidgetKind) -> bool {
        self.has(kind) || self.waits(kind)
    }

    /// Finds every widget its place on `area`, new or changed: brings those
    /// off its edge back on, gives those held back until now a free place,
    /// then those waiting. Returns whether there is something to save.
    pub fn arrange(&mut self, area: (i32, i32)) -> bool {
        self.arrange_with(SIGN_INS, area)
    }

    fn arrange_with(&mut self, sign_ins: SignIns, area: (i32, i32)) -> bool {
        let fitted = self.fit(sign_ins, area);
        let back = self.bring_back(sign_ins, area);
        let settled = self.settle_with(sign_ins, area);
        fitted || back || settled
    }

    /// Widgets held back until now are drawn again: one whose place was
    /// taken meanwhile makes way, and the widget that took it stays.
    /// Widgets the user laid over each other are left alone.
    fn bring_back(&mut self, sign_ins: SignIns, area: (i32, i32)) -> bool {
        let held = self.held_with(sign_ins);
        if held == self.held_back {
            return false;
        }
        let mut back = std::mem::replace(&mut self.held_back, held);
        back.retain(|id| !self.held_back.contains(id) && !self.waiting.contains(id));
        for id in back {
            // Two that come back over each other: the first one moves.
            if self.covered(id, sign_ins).next().is_some() {
                self.make_way(id, &[], sign_ins, area);
            }
        }
        true
    }

    /// Puts the waiting widgets there is room for now at the free place
    /// nearest to where each was. For after every change that can make
    /// room. Returns whether any came back.
    pub fn settle(&mut self, area: (i32, i32)) -> bool {
        self.settle_with(SIGN_INS, area)
    }

    fn settle_with(&mut self, sign_ins: SignIns, area: (i32, i32)) -> bool {
        let before = self.waiting.len();
        for id in self.waiting.clone() {
            if !self.is_only_docked(id) {
                self.place(id, None, sign_ins, area);
            }
        }
        self.waiting.len() != before
    }

    /// Places waiting widget `id` where the user asked for it: at its own
    /// size, or at a smaller one they chose. It never picks one itself.
    pub fn place_waiting(&mut self, id: u32, size: WidgetSize, area: (i32, i32)) -> Placing {
        let Some(item) = self.waiting_items().into_iter().find(|item| item.id == id) else {
            return Placing::Refused;
        };
        if size > item.size {
            return Placing::Refused;
        }
        if self.place(id, Some(size), SIGN_INS, area) {
            return Placing::Placed;
        }
        let others = self.shown().items;
        let smaller = [WidgetSize::L, WidgetSize::M, WidgetSize::S]
            .into_iter()
            .filter(|smaller| *smaller < size)
            .filter(|smaller| {
                let item = PlacedWidget {
                    size: *smaller,
                    ..item
                };
                nearest_free(&item, &others, area).is_some()
            })
            .collect();
        Placing::NoRoom { smaller }
    }

    /// Puts waiting widget `id` at the nearest free place, at `size` or its
    /// own. Changes nothing when there is none.
    fn place(
        &mut self,
        id: u32,
        size: Option<WidgetSize>,
        sign_ins: SignIns,
        area: (i32, i32),
    ) -> bool {
        let others = self.shown_with(sign_ins).items;
        let Some(item) = self
            .items
            .iter_mut()
            .find(|item| item.id == id && item.kind.offered_with(sign_ins))
        else {
            return false;
        };
        let mut placed = *item;
        placed.size = size.unwrap_or(item.size);
        let Some(place) = nearest_free(&placed, &others, area) else {
            return false;
        };
        (placed.x, placed.y) = place;
        *item = placed;
        self.waiting.retain(|waiting| *waiting != id);
        self.drop_reached_homes();
        true
    }

    /// Whether a widget of `kind` can be seen, on the desktop or in the
    /// dock. One held back can't.
    #[must_use]
    pub fn has(&self, kind: WidgetKind) -> bool {
        self.shown().items.iter().any(|item| item.kind == kind)
            || self.only_docked().iter().any(|item| item.kind == kind)
            || self
                .waiting_items()
                .iter()
                .any(|item| item.kind == kind && self.docked(item.id))
    }

    fn next_id(&self) -> u32 {
        let known = self.items.iter().map(|item| item.id).max();
        known.unwrap_or_default().max(self.above) + 1
    }

    /// Puts a new widget in the dock and nowhere else, at its right end.
    /// `None` for a kind without a dock tile. `number` as in [`Self::add_as`].
    pub fn add_docked(&mut self, kind: WidgetKind, number: Option<u32>) -> Option<u32> {
        if !kind.docks() {
            return None;
        }
        let id = number.unwrap_or_else(|| self.next_id());
        self.bring(PlacedWidget {
            id,
            kind,
            size: WidgetSize::M,
            x: NOWHERE.0,
            y: NOWHERE.1,
        });
        self.dock.push(id);
        Some(id)
    }

    /// Has `item`, one that was only in the dock, again, unless it is here.
    pub(crate) fn bring(&mut self, item: PlacedWidget) {
        if !self.items.iter().any(|other| other.id == item.id) {
            self.items.push(item);
            self.waiting.push(item.id);
        }
    }

    /// Puts a widget out at `size`, at the free place nearest to the
    /// top-right corner of an `area` (width, height in DIP). With none free
    /// it waits for room. One of its kind that was only in the dock is the
    /// one, and stays there too; else it is a new one.
    pub fn add(&mut self, kind: WidgetKind, size: WidgetSize, area: (i32, i32)) -> Added {
        self.add_as(None, kind, size, area)
    }

    /// As [`Self::add`]. A new one has `number`, one's that was taken out of
    /// the dock ([`again`]), and with it what that one kept.
    pub fn add_as(
        &mut self,
        number: Option<u32>,
        kind: WidgetKind,
        size: WidgetSize,
        area: (i32, i32),
    ) -> Added {
        let docked = self
            .only_docked()
            .into_iter()
            .find(|item| item.kind == kind);
        let id = docked.map(|item| item.id).or(number);
        let id = id.unwrap_or_else(|| self.next_id());
        self.items.retain(|item| item.id != id);
        self.waiting.retain(|waiting| *waiting != id);
        let (width, height) = size.dip();
        let mut item = PlacedWidget {
            id,
            kind,
            size,
            x: (area.0 - EDGE - width).max(0),
            y: EDGE.min((area.1 - height).max(0)),
        };
        let shown = self.shown().items;
        // Clear of the homes too if it can be: a new one in a home would
        // keep the widget it belongs to away from it.
        let mut and_homes = shown.clone();
        let waiting = self.waiting_items();
        and_homes.extend(
            shown
                .iter()
                .chain(&waiting)
                .filter_map(|item| self.at_home(item)),
        );
        let place =
            nearest_free(&item, &and_homes, area).or_else(|| nearest_free(&item, &shown, area));
        if let Some(place) = place {
            (item.x, item.y) = place;
        }
        self.items.push(item);
        if place.is_some() {
            return Added::Placed(id);
        }
        self.waiting.push(id);
        Added::Waiting(id)
    }

    /// Takes a widget off the desktop, and out of the dock. Returns
    /// whether it was there.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.dock.retain(|docked| *docked != id);
        self.waiting.retain(|waiting| *waiting != id);
        self.forget_home(id);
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

    /// Puts docked widget `id` at place `to` among the tiles the dock shows
    /// (0 is the first). One this build holds back keeps its place between
    /// its neighbours. Returns whether anything moved.
    pub fn move_docked(&mut self, id: u32, to: usize) -> bool {
        let shown = self.shown().dock;
        let Some(from) = shown.iter().position(|docked| *docked == id) else {
            return false;
        };
        let to = to.min(shown.len() - 1);
        // The one whose place it takes; behind it when it comes from in front.
        let Some(next) = shown.get(to).filter(|_| to != from) else {
            return false;
        };
        self.dock.retain(|docked| *docked != id);
        let at = self.dock.iter().position(|docked| docked == next);
        let at = at.map_or(self.dock.len(), |at| at + usize::from(to > from));
        self.dock.insert(at, id);
        true
    }

    /// Takes widget `id` out of the dock; it stays on the desktop, and one
    /// that was only in the dock is gone. Returns whether it was there.
    pub fn unpin(&mut self, id: u32) -> bool {
        if self.is_only_docked(id) {
            return self.remove(id);
        }
        let before = self.dock.len();
        self.dock.retain(|docked| *docked != id);
        self.dock.len() != before
    }

    /// Drops dock entries that name no widget with a dock tile, and waiting
    /// ones that name no widget (a file edited by hand, or written by a
    /// later version). One that was only there waits for room on the
    /// desktop then. Returns whether anything went.
    pub fn tidy(&mut self) -> bool {
        let before = self.dock.len() + self.waiting.len();
        let mut seen = Vec::with_capacity(before);
        let items = &self.items;
        self.dock.retain(|id| {
            let fine =
                !seen.contains(id) && items.iter().any(|item| item.id == *id && item.kind.docks());
            seen.push(*id);
            fine
        });
        seen.clear();
        self.waiting.retain(|id| {
            let fine = !seen.contains(id) && items.iter().any(|item| item.id == *id);
            seen.push(*id);
            fine
        });
        let homes = self.homes.len();
        seen.clear();
        self.homes.retain(|home| {
            let fine = !seen.contains(&home.id) && self.items.iter().any(|item| item.id == home.id);
            seen.push(home.id);
            fine
        });
        for item in &mut self.items {
            if item.nowhere() && !self.dock.contains(&item.id) {
                (item.x, item.y) = (0, 0);
            }
        }
        self.dock.len() + self.waiting.len() != before || self.homes.len() != homes
    }

    fn home(&self, id: u32) -> Option<&Home> {
        self.homes.iter().find(|home| home.id == id)
    }

    /// `item` in its home, if it is away from it.
    fn at_home(&self, item: &PlacedWidget) -> Option<PlacedWidget> {
        self.home(item.id).map(|home| PlacedWidget {
            x: home.x,
            y: home.y,
            ..*item
        })
    }

    /// Forgets the homes whose widgets are in them.
    fn drop_reached_homes(&mut self) {
        let (items, waiting) = (&self.items, &self.waiting);
        self.homes.retain(|home| {
            let there = (home.id, home.x, home.y);
            waiting.contains(&home.id)
                || !items.iter().any(|item| (item.id, item.x, item.y) == there)
        });
        if self.homes.is_empty() {
            self.fitted_to = None;
        }
    }

    /// The user gave widget `id` another place, or took it away.
    fn forget_home(&mut self, id: u32) {
        self.homes.retain(|home| home.id != id);
        for home in &mut self.homes {
            home.over.retain(|other| *other != id);
        }
        if self.homes.is_empty() {
            self.fitted_to = None;
        }
    }

    /// Changes a widget's size, keeping its top-right corner where it is
    /// (widgets start from the right) and the whole of it on screen. One
    /// that is away from its home keeps that, by the same corner. One that
    /// would come over a widget it wasn't over makes way to the nearest free
    /// place; with none it stays (KD-670).
    pub fn resize(&mut self, id: u32, size: WidgetSize, area: (i32, i32)) -> bool {
        let shown = self.shown().items;
        let over = |item: &PlacedWidget| -> Vec<u32> {
            let (width, height) = item.size.dip();
            shown
                .iter()
                .filter(|other| other.id != id && covers(other, item.x, item.y, width, height))
                .map(|other| other.id)
                .collect()
        };
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let was_over = over(item);
        let right = item.x + item.size.dip().0;
        let wider = size.dip().0 - item.size.dip().0;
        if let Some(home) = self.homes.iter_mut().find(|home| home.id == id) {
            home.x = (home.x - wider).max(0);
        }
        item.size = size;
        let (x, y) = clamp(right - size.dip().0, item.y, size, area);
        item.x = x;
        item.y = y;
        if over(item).iter().any(|other| !was_over.contains(other)) {
            // Those the user has it over already don't push it away.
            let others: Vec<PlacedWidget> = shown
                .iter()
                .filter(|other| other.id != id && !was_over.contains(&other.id))
                .copied()
                .collect();
            if let Some(place) = nearest_free(item, &others, area) {
                (item.x, item.y) = place;
            }
        }
        true
    }

    /// Moves a widget, kept whole on screen, and brings it to the front.
    pub fn move_to(&mut self, id: u32, x: i32, y: i32, area: (i32, i32)) -> bool {
        let Some(at) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        let mut item = self.items.remove(at);
        let place = clamp(x, y, item.size, area);
        // Put down where it was, it wasn't given another place.
        if place != (item.x, item.y) {
            (item.x, item.y) = place;
            self.forget_home(id);
        }
        self.items.push(item);
        true
    }

    /// Finds the widgets their places on another work area (another screen,
    /// a new resolution, a larger dock). Each starts from its home, so one
    /// a smaller screen moved is back where the user had it on the first
    /// with room for that. One that doesn't fit there is brought back on,
    /// and keeps its home; one pushed onto another by that makes way.
    /// Returns whether there is something to save. One that isn't drawn
    /// keeps its place.
    fn fit(&mut self, sign_ins: SignIns, area: (i32, i32)) -> bool {
        let before = self.clone();
        // The widgets that may be over another now, in the order they take
        // their places: those that come home, those pushed in, then those
        // that waited.
        let (mut back, mut pushed, mut waited) = (Vec::new(), Vec::new(), Vec::new());
        if !self.homes.is_empty() && self.fitted_to != Some(area) {
            for item in &mut self.items {
                if let Some(home) = self.homes.iter().find(|home| home.id == item.id) {
                    (item.x, item.y) = (home.x, home.y);
                    back.push(item.id);
                }
            }
            (waited, self.waiting) = std::mem::take(&mut self.waiting)
                .into_iter()
                .partition(|id| back.contains(id));
            back.retain(|id| !waited.contains(id));
        }
        let own = self.clone();
        let drawn = own.shown_with(sign_ins).items;
        for item in &mut self.items {
            if !drawn.contains(item) {
                back.retain(|id| *id != item.id);
                if waited.contains(&item.id) {
                    waited.retain(|id| *id != item.id);
                    self.waiting.push(item.id);
                }
                continue;
            }
            let (width, height) = item.size.dip();
            let x = back_on(item.x, width, area.0);
            let y = back_on(item.y, height, area.1);
            if (x, y) != (item.x, item.y) {
                (item.x, item.y) = (x, y);
                if !waited.contains(&item.id) {
                    back.retain(|id| *id != item.id);
                    pushed.push(item.id);
                }
            }
        }
        for id in back.iter().chain(&pushed) {
            if own.home(*id).is_none()
                && let Some(item) = own.items.iter().find(|item| item.id == *id)
            {
                let over = own.covered(*id, sign_ins);
                self.homes.push(Home {
                    id: *id,
                    x: item.x,
                    y: item.y,
                    over: over.filter(|other| own.together(*id, *other)).collect(),
                });
            }
        }
        // One that was held back until now makes way in `bring_back`, and
        // nothing makes way for it.
        let mut later = self.held_back.clone();
        later.extend(back.iter().chain(&pushed).chain(&waited));
        for id in back.into_iter().chain(pushed).chain(waited) {
            if self.held_back.contains(&id) {
                continue;
            }
            // Pushed together, the earlier one keeps its place.
            later.retain(|other| *other != id);
            let over = self
                .covered(id, sign_ins)
                .any(|other| !self.together(id, other) && !later.contains(&other));
            if over
                && !self.make_way(id, &later, sign_ins, area)
                && let Some(home) = self.home(id).cloned()
                && let Some(item) = self.items.iter_mut().find(|item| item.id == id)
            {
                // It waits, and says the place it had.
                (item.x, item.y) = (home.x, home.y);
            }
        }
        // The longest waiting stays the first.
        self.waiting.sort_by_key(|id| {
            let at = before.waiting.iter().position(|waited| waited == id);
            at.unwrap_or(usize::MAX)
        });
        self.drop_reached_homes();
        self.fitted_to = (!self.homes.is_empty()).then_some(area);
        *self != before
    }

    /// Whether the user has `one` and `other` over each other: they were
    /// so before one of them was moved from its home, or lie so now with
    /// neither moved.
    fn together(&self, one: u32, other: u32) -> bool {
        match (self.home(one), self.home(other)) {
            (None, None) => true,
            (first, second) => {
                first.is_some_and(|home| home.over.contains(&other))
                    || second.is_some_and(|home| home.over.contains(&one))
            }
        }
    }

    /// The drawn widgets that `id` lies over or under.
    fn covered(&self, id: u32, sign_ins: SignIns) -> impl Iterator<Item = u32> {
        let place = self.items.iter().find(|item| item.id == id).copied();
        self.shown_with(sign_ins)
            .items
            .into_iter()
            .filter(move |other| {
                other.id != id
                    && place.is_some_and(|item| {
                        let (width, height) = item.size.dip();
                        covers(other, item.x, item.y, width, height)
                    })
            })
            .map(|other| other.id)
    }

    /// Moves `id` to the nearest place clear of every other drawn widget but
    /// those placed `later`. With none it waits for room, and the answer is
    /// `false`.
    fn make_way(&mut self, id: u32, later: &[u32], sign_ins: SignIns, area: (i32, i32)) -> bool {
        let mut others = self.shown_with(sign_ins).items;
        others.retain(|item| item.id != id && !later.contains(&item.id));
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        let Some(place) = nearest_free(item, &others, area) else {
            self.waiting.push(id);
            return false;
        };
        (item.x, item.y) = place;
        true
    }
}

/// `at` for a side of `length` that no longer fits `room`: as near as it
/// goes with the edge kept clear. One that fits stays, closer to the edge
/// too: only the user puts it there.
fn back_on(at: i32, length: i32, room: i32) -> i32 {
    let far = (room - length).max(0);
    if (0..=far).contains(&at) {
        return at;
    }
    at.min(far - EDGE).max(EDGE).min(far)
}

/// The free place in `area` nearest to where `item` is, clear of its edge
/// and a gap away from `others`. Of two as near, the one straight below or above, then the
/// lower or left one. The one rule for a widget that has to make way.
fn nearest_free(
    item: &PlacedWidget,
    others: &[PlacedWidget],
    area: (i32, i32),
) -> Option<(i32, i32)> {
    let (width, height) = item.size.dip();
    let room = (EDGE..=area.0 - EDGE - width, EDGE..=area.1 - EDGE - height);
    if room.0.is_empty() || room.1.is_empty() {
        return None;
    }
    let from = (
        item.x.clamp(*room.0.start(), *room.0.end()),
        item.y.clamp(*room.1.start(), *room.1.end()),
    );
    // The nearest place is level with where it was or a gap from another
    // widget, across and down alike.
    let (mut across, mut down) = (vec![from.0], vec![from.1]);
    for other in others {
        let (w, h) = other.size.dip();
        across.extend([other.x - width - GAP, other.x + w + GAP]);
        down.extend([other.y - height - GAP, other.y + h + GAP]);
    }
    across.retain(|x| room.0.contains(x));
    down.retain(|y| room.1.contains(y));
    across
        .iter()
        .flat_map(|x| down.iter().map(move |y| (*x, *y)))
        .filter(|(x, y)| {
            !others
                .iter()
                .any(|other| overlaps(other, *x, *y, width, height))
        })
        .min_by_key(|(x, y)| {
            let (dx, dy) = (x - from.0, y - from.1);
            (dx * dx + dy * dy, dx.abs(), dy < 0, dx > 0)
        })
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

    const NONE: SignIns = SignIns {
        github: false,
        netlify: false,
    };
    const NETLIFY: SignIns = SignIns {
        netlify: true,
        ..NONE
    };

    const AREA: (i32, i32) = (1920, 1032);

    #[test]
    fn a_docked_widget_moves_among_the_tiles_that_show() {
        let mut layout = WidgetLayout::default();
        let mut out = |kind| {
            let id = layout.add(kind, WidgetSize::S, (1536, 800)).id();
            layout.dock.push(id);
            id
        };
        let [a, held, b, c] = [
            WidgetKind::Clock,
            WidgetKind::VercelDeploys,
            WidgetKind::Cpu,
            WidgetKind::Weather,
        ]
        .map(&mut out);
        assert_eq!(layout.shown().dock, [a, b, c]);
        assert!(layout.move_docked(a, 1));
        assert_eq!(layout.shown().dock, [b, a, c]);
        assert!(layout.move_docked(c, 0));
        assert_eq!(layout.shown().dock, [c, b, a]);
        assert!(layout.move_docked(c, 9), "past the end is the end");
        assert_eq!(layout.shown().dock, [b, a, c]);
        assert!(!layout.move_docked(c, 2), "it is there");
        assert!(!layout.move_docked(held, 0), "nobody sees that one");
        assert!(layout.dock.contains(&held), "and it isn't lost");
    }

    #[test]
    fn the_first_widget_goes_top_right() {
        let mut layout = WidgetLayout::default();
        let id = layout.add(WidgetKind::Date, WidgetSize::M, AREA).id();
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
    fn on_a_full_screen_a_new_one_waits() {
        let mut layout = WidgetLayout::default();
        let mut add = || layout.add(WidgetKind::Date, WidgetSize::L, (400, 400));
        assert_eq!(add(), Added::Placed(1));
        for id in 2..=40 {
            assert_eq!(add(), Added::Waiting(id));
        }
        assert_eq!(layout.items.len(), 40);
        assert_eq!(layout.shown().items.len(), 1);
        assert_eq!(layout.waiting.len(), 39);
    }

    #[test]
    fn ids_are_never_reused_while_a_higher_one_is_out() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        assert!(layout.remove(1));
        assert!(!layout.remove(1));
        assert_eq!(
            layout.add(WidgetKind::Date, WidgetSize::S, AREA),
            Added::Placed(3)
        );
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
    fn one_that_grows_makes_way_for_its_neighbour() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::M, AREA);
        layout.add(WidgetKind::Date, WidgetSize::M, AREA);
        let below = layout.items[1];
        assert!(layout.items[0].y < below.y);
        assert!(layout.resize(1, WidgetSize::L, AREA));
        let grown = layout.items[0];
        let (width, height) = grown.size.dip();
        assert!(!overlaps(&below, grown.x, grown.y, width, height));
        // The neighbour stays where the user has it.
        assert_eq!(layout.items[1], below);
    }

    #[test]
    fn one_put_over_another_by_hand_stays_there_as_it_grows() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        layout.add(WidgetKind::Date, WidgetSize::S, AREA);
        layout.move_to(2, 800, 400, AREA);
        layout.move_to(1, 790, 390, AREA);
        assert!(layout.resize(1, WidgetSize::M, AREA));
        // Moved last, it lies last.
        let grown = layout.items[1];
        assert_eq!(grown.id, 1);
        assert_eq!((grown.x + grown.size.dip().0, grown.y), (790 + 164, 390));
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

    /// KD-079: a run that can't see every widget deletes nothing that was
    /// kept for one, unless the user removed it.
    #[test]
    fn nothing_kept_goes_while_a_widget_may_be_unseen() {
        use WidgetKind::{QuickLauncher, ScreenTime};
        let both = [ScreenTime, QuickLauncher];
        let launcher = |kind| kind == QuickLauncher;
        let none = |_| false;
        assert_eq!(wanted(&both, launcher, true, &[]), Some(true));
        assert_eq!(wanted(&both, launcher, false, &[ScreenTime]), Some(true));
        assert_eq!(wanted(&both, none, true, &[]), Some(false));
        assert_eq!(wanted(&both, none, false, &[]), None);
        assert_eq!(wanted(&both, none, false, &[ScreenTime]), Some(false));
    }

    #[test]
    fn pins_to_the_dock_in_order_and_forgets_removed_widgets() {
        let area = (1920, 1032);
        let mut layout = WidgetLayout::default();
        let weather = layout.add(WidgetKind::Weather, WidgetSize::M, area).id();
        let cpu = layout.add(WidgetKind::Cpu, WidgetSize::S, area).id();
        assert!(layout.pin(cpu));
        assert!(layout.pin(weather));
        assert!(!layout.pin(weather), "already there");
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
        let id = layout
            .add(WidgetKind::Focus, WidgetSize::S, (1920, 1032))
            .id();
        let json = serde_json::to_string(&layout).unwrap_or_default();
        assert!(!json.contains("dock"), "{json}");
        let back: WidgetLayout = serde_json::from_str(&json).unwrap_or_default();
        assert_eq!(back, layout);
        layout.pin(id);
        let json = serde_json::to_string(&layout).unwrap_or_default();
        assert!(json.contains("\"dock\":[1]"), "{json}");
    }

    #[test]
    fn every_kind_has_a_dock_tile() {
        for kind in WidgetKind::ALL {
            assert!(kind.docks(), "{kind:?}");
        }
    }

    #[test]
    fn tidying_drops_unknown_and_twice_listed_entries() {
        let mut layout = WidgetLayout::default();
        let area = (1920, 1032);
        let focus = layout.add(WidgetKind::Focus, WidgetSize::S, area).id();
        layout.dock = vec![focus, 42, focus];
        assert!(layout.tidy());
        assert_eq!(layout.dock, vec![focus]);
        assert!(!layout.tidy());
    }

    #[test]
    fn menus_offer_every_kind() {
        // The kinds as the enum above lists them: without a new one in ALL,
        // the dock menu has no "Add ... widget" for it.
        let source = include_str!("widgets.rs");
        let (_, rest) = source
            .split_once("pub enum WidgetKind {")
            .unwrap_or_default();
        let (body, _) = rest.split_once('}').unwrap_or_default();
        let listed = body
            .lines()
            .filter_map(|line| line.trim().strip_suffix(','))
            .filter(|line| !line.starts_with("//"));
        let mut kinds = 0;
        for name in listed {
            assert!(
                WidgetKind::ALL
                    .iter()
                    .any(|kind| format!("{kind:?}") == name),
                "{name} is not in ALL"
            );
            kinds += 1;
        }
        assert_eq!(WidgetKind::ALL.len(), kinds);
        for (at, kind) in WidgetKind::ALL.iter().enumerate() {
            assert!(!kind.name().is_empty(), "{kind:?} has no name");
            assert!(
                !WidgetKind::ALL[..at].contains(kind),
                "{kind:?} is listed twice"
            );
        }
    }

    #[test]
    fn vercel_is_held_back_and_what_this_build_cannot_sign_in_to() {
        let held = |client: SignIns| -> Vec<WidgetKind> {
            WidgetKind::ALL
                .into_iter()
                .filter(|kind| !kind.offered_with(client))
                .collect()
        };
        let github = [
            WidgetKind::GithubStreak,
            WidgetKind::GithubPulls,
            WidgetKind::GithubChecks,
            WidgetKind::GithubStars,
            WidgetKind::BuildStatus,
        ];
        let deploys = [WidgetKind::VercelDeploys, WidgetKind::NetlifyDeploys];
        let is = |held: Vec<WidgetKind>, wanted: &[WidgetKind]| {
            assert_eq!(held.len(), wanted.len(), "{held:?}");
            assert!(wanted.iter().all(|kind| held.contains(kind)), "{held:?}");
        };
        is(held(NONE), &[&github[..], &deploys].concat());
        is(
            held(NETLIFY),
            &[&github[..], &[WidgetKind::VercelDeploys]].concat(),
        );
        is(
            held(SignIns {
                github: true,
                ..NONE
            }),
            &deploys,
        );
        // With both, as a release has: 109 at launch.
        is(
            held(SignIns {
                github: true,
                netlify: true,
            }),
            &[WidgetKind::VercelDeploys],
        );
        assert_eq!(WidgetKind::ALL.len() - 1, 109);
        assert!(!is_set(None) && !is_set(Some("")) && is_set(Some("an-id")));

        // This build goes by the ID it was made with.
        for kind in WidgetKind::ALL {
            assert_eq!(kind.offered(), kind.offered_with(SIGN_INS));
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
        let drawn = |client: SignIns| {
            let shown = layout.shown_with(client);
            let ids: Vec<u32> = shown.items.iter().map(|item| item.id).collect();
            for item in &shown.items {
                assert!(layout.items.contains(item), "the others keep their places");
            }
            (ids, shown.dock)
        };
        assert_eq!(drawn(NONE), (vec![1, 4], vec![1, 4]));
        assert_eq!(drawn(NETLIFY), (vec![1, 3, 4], vec![1, 3, 4]));

        // This build goes by the ID it was made with.
        let netlify = WidgetKind::NetlifyDeploys.offered();
        assert_eq!(layout.shown(), layout.shown_with(SIGN_INS));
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
                layout.add(WidgetKind::Date, WidgetSize::S, AREA).id() == 10
            }),
            ("remove", |layout| layout.remove(4)),
            ("resize", |layout| layout.resize(1, WidgetSize::L, AREA)),
            ("pin", |layout| layout.unpin(4) && layout.pin(4)),
            ("unpin", |layout| layout.unpin(1)),
            ("tidy", |layout| !layout.tidy()),
            ("fit", |layout| layout.arrange((1280, 680))),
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
    fn loaded(mut layout: WidgetLayout, client: SignIns) -> WidgetLayout {
        layout.arrange_with(client, AREA);
        assert!(!layout.arrange_with(client, AREA), "once is enough");
        let file = serde_json::to_string(&layout).unwrap_or_default();
        serde_json::from_str(&file).unwrap_or_default()
    }

    fn at(layout: &WidgetLayout, id: u32) -> Option<(i32, i32)> {
        let item = layout.items.iter().find(|item| item.id == id)?;
        Some((item.x, item.y))
    }

    /// Whether no two of the drawn widgets lie over each other.
    fn clear(layout: &WidgetLayout, client: SignIns) -> bool {
        let shown = layout.shown_with(client);
        let mut ids = shown.items.iter().map(|item| item.id);
        ids.all(|id| shown.covered(id, client).next().is_none())
    }

    #[test]
    fn one_that_comes_back_goes_to_the_nearest_free_place() {
        let mut layout = WidgetLayout::default();
        let netlify = layout
            .add(WidgetKind::NetlifyDeploys, WidgetSize::S, AREA)
            .id();
        assert!(layout.move_to(netlify, 600, 500, AREA));

        // Held back, a Date goes on its spot, a little lower.
        let mut layout = loaded(layout, NONE);
        assert_eq!(layout.held_back, [netlify]);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        assert!(layout.move_to(date, 600, 520, AREA));

        // Offered again: the Date stays, and Netlify goes just above it,
        // not to the top right where a new widget would.
        let layout = loaded(layout, NETLIFY);
        assert_eq!(at(&layout, date), Some((600, 520)));
        assert_eq!(at(&layout, netlify), Some((600, 520 - GAP - 164)));
        let new = layout.clone().add(WidgetKind::Cpu, WidgetSize::S, AREA);
        assert_eq!(new, Added::Placed(3));
        assert!(clear(&layout, NETLIFY));
        assert!(layout.held_back.is_empty());
        // Loaded again, it is still there.
        assert_eq!(loaded(layout.clone(), NETLIFY), layout);
    }

    /// `layout` as it is after being saved and read back.
    fn saved(layout: &WidgetLayout) -> WidgetLayout {
        let file = serde_json::to_string(layout).unwrap_or_default();
        let back: WidgetLayout = serde_json::from_str(&file).unwrap_or_default();
        assert_eq!(back, *layout);
        back
    }

    fn drawn(layout: &WidgetLayout) -> Vec<u32> {
        layout.shown().items.iter().map(|item| item.id).collect()
    }

    #[test]
    fn with_no_room_a_widget_waits_and_comes_back_by_itself() {
        let mut layout = WidgetLayout::default();
        let weather = layout.add(WidgetKind::Weather, WidgetSize::M, AREA).id();
        let cpu = layout.add(WidgetKind::Cpu, WidgetSize::M, AREA).id();
        assert!(layout.pin(cpu));
        let place = at(&layout, cpu);

        // Room for one: the second waits. The dock has its own room, so its
        // tile stays, and it counts as seen.
        let small = (428, 248);
        assert!(layout.arrange(small));
        let mut layout = saved(&layout);
        assert_eq!(drawn(&layout), [weather]);
        assert_eq!(layout.shown().dock, [cpu]);
        assert_eq!(layout.waiting, [cpu]);
        assert_eq!(layout.dock, [cpu]);
        assert_eq!(at(&layout, cpu), place, "it keeps the place it had");
        assert!(layout.waits(WidgetKind::Cpu));
        assert!(layout.has(WidgetKind::Cpu));
        let mut unpinned = layout.clone();
        assert!(unpinned.unpin(cpu));
        assert!(unpinned.waits(WidgetKind::Cpu));
        assert!(!unpinned.has(WidgetKind::Cpu));
        assert!(!layout.arrange(small), "nothing new to save");

        // Removing the first makes room.
        let mut other = layout.clone();
        assert!(!other.settle(small));
        assert!(other.remove(weather));
        assert!(other.settle(small));
        let other = saved(&other);
        assert_eq!(drawn(&other), [cpu]);
        assert_eq!(at(&other, cpu), Some((428 - 344 - EDGE, 248 - 164 - EDGE)));
        assert_eq!(other.shown().dock, [cpu]);
        assert!(other.waiting.is_empty());

        // So does the larger screen, where it was before.
        assert!(layout.arrange(AREA));
        assert_eq!(at(&saved(&layout), cpu), place);
        assert!(clear(&layout, NONE));
    }

    #[test]
    fn a_smaller_or_moved_neighbour_makes_room() {
        let area = (608, 248);
        let full = || {
            let mut layout = WidgetLayout::default();
            layout.add(WidgetKind::Weather, WidgetSize::M, area);
            let date = layout.add(WidgetKind::Date, WidgetSize::M, area).id();
            assert_eq!(layout.waiting, [date]);
            layout
        };
        let mut layout = full();
        assert!(layout.resize(1, WidgetSize::S, area));
        assert!(layout.settle(area));
        assert_eq!(drawn(&saved(&layout)), [1, 2]);
        assert!(clear(&layout, NONE));

        let mut layout = full();
        // In the middle there is room for an S on neither side.
        assert!(layout.resize(2, WidgetSize::S, area));
        assert!(layout.move_to(1, 132, 42, area));
        assert!(!layout.settle(area));
        assert!(layout.move_to(1, 24, 42, area));
        assert!(layout.settle(area));
        assert!(clear(&saved(&layout), NONE));
    }

    #[test]
    fn one_that_comes_back_with_nowhere_free_waits() {
        let mut layout = WidgetLayout::default();
        let area = (248, 248);
        let netlify = layout
            .add(WidgetKind::NetlifyDeploys, WidgetSize::S, area)
            .id();
        assert!(layout.arrange_with(NONE, area));
        // Added in a build that holds Netlify back.
        let date = netlify + 1;
        layout.items.push(PlacedWidget {
            id: date,
            kind: WidgetKind::Date,
            ..layout.items[0]
        });
        let place = at(&layout, netlify);
        assert!(layout.arrange_with(NETLIFY, area));
        let layout = saved(&layout);
        assert_eq!(layout.waiting, [netlify]);
        assert_eq!((at(&layout, netlify), at(&layout, date)), (place, place));
        assert!(clear(&layout, NETLIFY));

        // Held back again while it waits, it isn't on the waiting list
        // either, and neither is lost.
        let mut layout = layout;
        assert!(layout.arrange_with(NONE, area));
        assert_eq!(
            layout.waiting_items().len(),
            usize::from(WidgetKind::NetlifyDeploys.offered())
        );
        assert!(layout.arrange_with(NETLIFY, AREA));
        assert!(layout.waiting.is_empty());
        assert!(clear(&layout, NETLIFY));
    }

    #[test]
    fn the_user_can_place_a_waiting_widget_smaller() {
        let mut layout = WidgetLayout::default();
        let area = (608, 448);
        layout.add(WidgetKind::Weather, WidgetSize::L, area);
        let date = layout.add(WidgetKind::Date, WidgetSize::L, area).id();
        let before = layout.clone();
        assert_eq!(
            layout.place_waiting(date, WidgetSize::L, area),
            Placing::NoRoom {
                smaller: vec![WidgetSize::S]
            }
        );
        assert_eq!(
            layout.place_waiting(date, WidgetSize::M, area),
            Placing::NoRoom {
                smaller: vec![WidgetSize::S]
            }
        );
        assert!(!layout.settle(area), "never smaller by itself");
        assert_eq!(layout, before);

        assert_eq!(
            layout.place_waiting(date, WidgetSize::S, area),
            Placing::Placed
        );
        let mut layout = saved(&layout);
        assert_eq!(layout.items[1].size, WidgetSize::S);
        assert!(layout.waiting.is_empty());
        assert!(clear(&layout, NONE));
        assert_eq!(
            layout.place_waiting(date, WidgetSize::S, area),
            Placing::Refused
        );
    }

    #[test]
    fn one_put_in_the_dock_alone_is_nowhere_on_the_desktop() {
        let mut layout = WidgetLayout::default();
        let id = layout
            .add_docked(WidgetKind::Weather, None)
            .unwrap_or_default();
        assert!(layout.is_only_docked(id));
        assert_eq!(layout.shown().items, []);
        assert_eq!(layout.shown().dock, [id]);
        assert_eq!(layout.waiting_items(), [], "it asks for no room");
        assert!(!layout.waits(WidgetKind::Weather));
        assert!(layout.has(WidgetKind::Weather) && layout.works(WidgetKind::Weather));
        // There is all the room in the world, on any screen.
        assert!(!layout.arrange(AREA));
        assert!(!layout.arrange((3840, 2092)));
        assert!(!layout.settle(AREA));
        assert_eq!(
            layout.place_waiting(id, WidgetSize::M, AREA),
            Placing::Refused
        );
        assert!(!layout.tidy());
        assert!(layout.is_only_docked(id));
        assert_eq!(
            layout.add_docked(WidgetKind::Timer, None),
            layout.dock.get(1).copied()
        );
        // Out of the dock it is nowhere, so it is gone.
        assert!(layout.unpin(id));
        assert!(!layout.items.iter().any(|item| item.id == id));
        assert!(!layout.waiting.contains(&id));
    }

    #[test]
    fn put_on_the_desktop_too_it_is_the_same_one() {
        let mut layout = WidgetLayout::default();
        let id = layout
            .add_docked(WidgetKind::Weather, None)
            .unwrap_or_default();
        let other = layout.add(WidgetKind::Clock, WidgetSize::M, AREA).id();
        assert_ne!(other, id);
        let added = layout.add(WidgetKind::Weather, WidgetSize::L, AREA);
        assert_eq!(added, Added::Placed(id));
        assert!(!layout.is_only_docked(id) && layout.docked(id));
        assert_eq!(layout.items.len(), 2);
        // From now on it stays there when it leaves the dock, and the next
        // one is a new one.
        assert!(layout.unpin(id));
        assert!(layout.has(WidgetKind::Weather));
        let second = layout.add(WidgetKind::Weather, WidgetSize::S, AREA).id();
        assert_ne!(second, id);
    }

    /// 1.0's file, word for word: a build from before Edit dock reads it
    /// (it refuses a word it doesn't know, and would start without any
    /// widget), and has the widget as one that waits for room.
    #[test]
    fn a_build_that_knows_nothing_of_it_keeps_the_widget() -> serde_json::Result<()> {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Clock, WidgetSize::S, AREA);
        let id = layout
            .add_docked(WidgetKind::Weather, None)
            .unwrap_or_default();
        let file = serde_json::json!({
            "items": [
                { "id": 1, "kind": "clock", "size": "S", "x": 1732, "y": 24 },
                { "id": 2, "kind": "weather", "size": "M", "x": -1, "y": -1 },
            ],
            "dock": [2],
            "waiting": [2],
        });
        assert_eq!(serde_json::to_value(&layout)?, file);
        assert_eq!(serde_json::from_value::<WidgetLayout>(file)?, layout);
        // What that build does with one that waits, as it starts.
        assert!(layout.place(id, None, SIGN_INS, AREA));
        assert_eq!(layout.shown().items.len(), 2);
        assert!(layout.docked(id));
        // And back in this one, it is a widget like any other.
        assert!(!layout.arrange(AREA) && !layout.is_only_docked(id));
        Ok(())
    }

    /// KD-417: what the user wrote in it is kept under its number.
    #[test]
    fn the_next_of_its_kind_is_the_one_that_was_taken_out() {
        let kept = |id, kind| TakenOut { id, kind };
        let taken_out = [
            kept(4, WidgetKind::QuickNote),
            kept(7, WidgetKind::QuickNote),
            kept(9, WidgetKind::Todos),
        ];
        let note = again(&taken_out, WidgetKind::QuickNote, &[]);
        assert_eq!(note, Some(7), "the last one first");
        assert_eq!(again(&taken_out, WidgetKind::QuickNote, &[7]), Some(4));
        assert_eq!(again(&taken_out, WidgetKind::QuickNote, &[4, 7]), None);
        assert_eq!(again(&taken_out, WidgetKind::Timer, &[]), None);

        // In the dock, and from Settings, Widgets on the desktop.
        let mut layout = WidgetLayout::default();
        assert_eq!(layout.add_docked(WidgetKind::QuickNote, note), Some(7));
        let todos = again(&taken_out, WidgetKind::Todos, &[]);
        let added = layout.add_as(todos, WidgetKind::Todos, WidgetSize::S, AREA);
        assert_eq!(added, Added::Placed(9));
        // One in the dock still is the one that goes on the desktop too.
        let added = layout.add_as(Some(4), WidgetKind::QuickNote, WidgetSize::S, AREA);
        assert_eq!(added, Added::Placed(7));
        // Without one it is as ever.
        let timer = again(&taken_out, WidgetKind::Timer, &[]);
        let mut as_ever = layout.clone();
        assert_eq!(
            layout.add_as(timer, WidgetKind::Timer, WidgetSize::S, AREA),
            as_ever.add(WidgetKind::Timer, WidgetSize::S, AREA)
        );
        assert_eq!(layout, as_ever);
    }

    #[test]
    fn one_whose_tile_is_gone_waits_for_room_instead() {
        let mut layout = WidgetLayout::default();
        let id = layout
            .add_docked(WidgetKind::Weather, None)
            .unwrap_or_default();
        layout.dock.clear();
        layout.tidy();
        assert!(layout.arrange(AREA));
        assert!(layout.shown().items.iter().any(|item| item.id == id));
    }

    #[test]
    fn a_waiting_widget_can_be_removed_and_stops_working() {
        let mut layout = WidgetLayout::default();
        let area = (608, 448);
        layout.add(WidgetKind::Weather, WidgetSize::L, area);
        let first = layout.add(WidgetKind::KeepAwake, WidgetSize::L, area).id();
        let second = layout.add(WidgetKind::KeepAwake, WidgetSize::L, area).id();
        assert_eq!(layout.waiting, [first, second]);

        assert!(layout.remove(first));
        assert!(layout.works(WidgetKind::KeepAwake), "the other goes on");
        assert!(layout.remove(second));
        assert!(!layout.works(WidgetKind::KeepAwake));
        assert!(!layout.remove(second), "once is enough");

        let mut layout = saved(&layout);
        assert_eq!(layout.items.len(), 1);
        assert!(layout.waiting.is_empty());
        assert!(!layout.arrange((1920, 1080)), "it doesn't come back");
    }

    #[test]
    fn placing_says_every_smaller_size_that_fits_and_refuses_the_rest() {
        let mut layout = WidgetLayout::default();
        // An L alone, over room for an M.
        let area = (428, 608);
        layout.add(WidgetKind::Weather, WidgetSize::L, area);
        let date = layout.add(WidgetKind::Date, WidgetSize::L, area).id();
        let vercel = layout
            .add(WidgetKind::VercelDeploys, WidgetSize::L, area)
            .id();
        assert_eq!(layout.waiting, [date, vercel]);
        assert_eq!(
            layout.place_waiting(date, WidgetSize::L, area),
            Placing::NoRoom {
                smaller: vec![WidgetSize::M, WidgetSize::S]
            }
        );
        for id in [vercel, 1, 99] {
            let answer = layout.place_waiting(id, WidgetSize::S, area);
            assert_eq!(answer, Placing::Refused, "{id}");
        }
        assert!(layout.remove(date));
        let small = layout.add(WidgetKind::Date, WidgetSize::S, (428, 348)).id();
        assert_eq!(layout.waiting, [vercel, small]);
        assert_eq!(
            layout.place_waiting(small, WidgetSize::M, area),
            Placing::Refused
        );
    }

    #[test]
    fn one_that_comes_back_to_a_smaller_screen_still_gives_way() {
        let mut layout = WidgetLayout::default();
        let netlify = layout
            .add(WidgetKind::NetlifyDeploys, WidgetSize::S, AREA)
            .id();
        let mut layout = loaded(layout, NONE);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        assert!(layout.move_to(date, 1732, 24, AREA));
        // Both are pushed to the same place: the Date takes it.
        let small = (1280, 680);
        assert!(layout.arrange_with(NETLIFY, small));
        assert_eq!(at(&layout, date), Some((1280 - 164 - EDGE, 24)));
        assert_eq!(
            at(&layout, netlify),
            Some((1280 - 164 - EDGE, 24 + 164 + GAP))
        );
    }

    #[test]
    fn the_nearest_place_is_the_nearest_of_all() {
        let place = |id, kind, size, x, y| PlacedWidget {
            id,
            kind,
            size,
            x,
            y,
        };
        let others = [
            place(1, WidgetKind::Date, WidgetSize::L, 400, 300),
            place(2, WidgetKind::Date, WidgetSize::M, 700, 200),
            place(3, WidgetKind::Date, WidgetSize::S, 760, 400),
            place(4, WidgetKind::Date, WidgetSize::M, 300, 660),
        ];
        let away =
            |from: (i32, i32), to: (i32, i32)| (from.0 - to.0).pow(2) + (from.1 - to.1).pow(2);
        let free = |x, y| !others.iter().any(|other| overlaps(other, x, y, 164, 164));
        for from in [(420, 310), (690, 380), (600, 600), (900, 210), (380, 700)] {
            let item = place(9, WidgetKind::Cpu, WidgetSize::S, from.0, from.1);
            let found = nearest_free(&item, &others, (1280, 900));
            // Every place there is, one by one.
            let nearest = (EDGE..=1280 - 164 - EDGE)
                .flat_map(|x| (EDGE..=900 - 164 - EDGE).map(move |y| (x, y)))
                .filter(|(x, y)| free(*x, *y))
                .map(|to| away(from, to))
                .min();
            assert_eq!(found.map(|to| away(from, to)), nearest, "{from:?}");
            assert!(found.is_some_and(|(x, y)| free(x, y)), "{from:?}");
        }
    }

    #[test]
    fn one_that_comes_back_to_a_free_place_stays_there() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::NetlifyDeploys, WidgetSize::S, AREA);
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        // Closer than the gap, as a user may leave them.
        assert!(layout.move_to(date, 1732, 24 + 164 + 2, AREA));
        let before = layout.items.clone();
        let layout = loaded(loaded(layout, NONE), NETLIFY);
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
            let id = layout.add(kind, WidgetSize::S, AREA).id();
            assert!(layout.move_to(id, 300, 300, AREA));
        }
        let before = layout.clone();
        assert_eq!(loaded(layout, NETLIFY), before);
    }

    #[test]
    fn a_smaller_work_area_brings_widgets_back() {
        let mut layout = WidgetLayout::default();
        layout.add(WidgetKind::Date, WidgetSize::M, AREA);
        assert!(layout.arrange((1280, 680)));
        assert_eq!(
            (layout.items[0].x, layout.items[0].y),
            (1280 - 344 - EDGE, 24)
        );
        assert!(!layout.arrange((1280, 680)));
    }

    #[test]
    fn only_the_user_puts_a_widget_close_to_the_edge() {
        let margin = |layout: &WidgetLayout, id| {
            let (x, y) = at(layout, id).unwrap_or_default();
            let size = WidgetSize::S.dip();
            let area = (1280, 680);
            x.min(y).min(area.0 - x - size.0).min(area.1 - y - size.1)
        };
        // Dragged into a corner, it stays there.
        let mut layout = WidgetLayout::default();
        let date = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        assert!(layout.move_to(date, 0, 0, AREA));
        assert!(!layout.arrange((1280, 680)));
        assert_eq!(at(&layout, date), Some((0, 0)));

        // Pushed there by a smaller screen, or making way, it keeps clear.
        let far = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        let over = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
        assert!(layout.move_to(far, 1756, 868, AREA));
        assert!(layout.move_to(over, 1740, 860, AREA));
        assert!(layout.arrange((1280, 680)));
        assert_eq!(margin(&layout, far), EDGE);
        assert_eq!(margin(&layout, over), EDGE);

        // Nor does a new one go there, though it would fit.
        let mut full = WidgetLayout::default();
        assert_eq!(
            full.add(WidgetKind::Date, WidgetSize::S, (200, 200)),
            Added::Waiting(1)
        );
    }

    #[test]
    fn a_smaller_work_area_pushes_no_widget_onto_another() {
        let mut layout = WidgetLayout::default();
        // Two columns, and two laid over each other on purpose.
        for (x, y) in [(1552, 24), (1192, 24), (1700, 500), (1700, 500)] {
            let id = layout.add(WidgetKind::Date, WidgetSize::S, AREA).id();
            assert!(layout.move_to(id, x, y, AREA));
        }
        assert!(layout.arrange((1280, 680)));
        // The third and fourth stay together: they lay so before.
        let places: Vec<_> = layout.items.iter().map(|item| (item.x, item.y)).collect();
        assert_eq!(
            places,
            [(1092, 24), (1092, 24 + 164 + GAP), (1092, 500), (1092, 500)]
        );
        assert!(!layout.arrange((1280, 680)));
    }

    /// `kinds` more or less evenly over the sizes, as Kaleo puts them out.
    fn put_out(many: usize) -> WidgetLayout {
        let mut layout = WidgetLayout::default();
        let sizes = [WidgetSize::M, WidgetSize::S, WidgetSize::L];
        for size in sizes.into_iter().cycle().take(many) {
            let added = layout.add(WidgetKind::Date, size, BIG);
            assert!(matches!(added, Added::Placed(_)));
        }
        layout
    }

    /// A screen of 2560 x 1440, and a laptop's own at 150 %.
    const BIG: (i32, i32) = (2560, 1380);
    const LAPTOP: (i32, i32) = (1280, 660);

    /// KD-213: a laptop pulled out of its dock and put back.
    #[test]
    fn a_smaller_screen_for_a_while_moves_nothing_for_good() {
        for many in 1..=12 {
            let mut layout = put_out(many);
            let before = layout.clone();
            // Each step after a restart, and through a size in between.
            assert!(layout.arrange(LAPTOP), "{many}");
            assert!(clear(&layout, NONE));
            layout = saved(&layout);
            assert!(!layout.arrange(LAPTOP), "{many}: nothing new to save");
            layout.arrange((1920, 1032));
            assert!(clear(&layout, NONE));
            layout = saved(&layout);
            layout.arrange(LAPTOP);
            layout = saved(&layout);
            assert!(layout.arrange(BIG));
            assert_eq!(layout, before, "{many}: as it was, and nothing kept");
            assert!(!layout.arrange(BIG));
        }
    }

    #[test]
    fn widgets_laid_over_each_other_come_home_so() {
        // With room for both on the small screen, and with room for one.
        for small in [LAPTOP, (248, 248)] {
            let mut layout = WidgetLayout::default();
            for (x, y) in [(2000, 900), (2040, 960), (1200, 100)] {
                let id = layout.add(WidgetKind::Date, WidgetSize::S, BIG).id();
                assert!(layout.move_to(id, x, y, BIG));
            }
            let before = layout.clone();
            assert!(layout.arrange(small));
            assert!(layout.arrange(BIG));
            assert_eq!(layout, before, "{small:?}");
        }
    }

    #[test]
    fn one_moved_on_the_small_screen_stays_and_the_others_go_home() {
        let mut layout = put_out(6);
        let before = layout.clone();
        assert!(layout.arrange(LAPTOP));
        // Put down where it was isn't a move, only brought to the front.
        let (still, moved) = (layout.items[1], layout.items[2]);
        assert!(layout.move_to(still.id, still.x, still.y, LAPTOP));
        assert!(layout.move_to(moved.id, 30, 40, LAPTOP));
        assert!(saved(&layout).homes.iter().all(|home| home.id != moved.id));
        assert!(layout.arrange(BIG));
        for item in &before.items {
            let place = if item.id == moved.id {
                (30, 40)
            } else {
                (item.x, item.y)
            };
            assert_eq!(at(&layout, item.id), Some(place), "{}", item.id);
        }
        assert!(layout.homes.is_empty());
    }

    /// The user's newest place wins over an older one, and nothing lands on
    /// what they put there.
    #[test]
    fn a_home_the_user_put_another_in_is_left_to_that_one() {
        let mut layout = WidgetLayout::default();
        let first = layout.add(WidgetKind::Date, WidgetSize::S, BIG).id();
        let second = layout.add(WidgetKind::Date, WidgetSize::S, BIG).id();
        assert!(layout.move_to(first, 1200, 300, BIG));
        assert!(layout.move_to(second, 100, 100, BIG));
        assert!(layout.arrange(LAPTOP));
        assert!(layout.move_to(second, 1100, 300, LAPTOP));
        assert!(layout.arrange(BIG));
        assert_eq!(at(&layout, second), Some((1100, 300)));
        assert_eq!(at(&layout, first), Some((1100 + 164 + GAP, 300)));
        // With that one gone, the next change of screen brings it home.
        assert!(layout.remove(second));
        assert!(layout.arrange(LAPTOP));
        assert!(layout.arrange(BIG));
        assert_eq!(at(&layout, first), Some((1200, 300)));
    }

    #[test]
    fn a_new_one_on_the_small_screen_keeps_nobody_from_home() {
        let mut layout = put_out(6);
        // One whose home is half on the small screen.
        let half = layout.items[0].id;
        assert!(layout.move_to(half, 1160, 24, BIG));
        let before = layout.clone();
        assert!(layout.arrange(LAPTOP));
        assert!(layout.remove(layout.items[3].id));
        let new = layout.add(WidgetKind::Cpu, WidgetSize::S, LAPTOP);
        assert!(matches!(new, Added::Placed(_)));
        assert!(clear(&layout, NONE));
        assert!(layout.arrange(BIG));
        for item in before
            .items
            .iter()
            .filter(|item| at(&layout, item.id).is_some())
        {
            assert_eq!(at(&layout, item.id), Some((item.x, item.y)), "{}", item.id);
        }
        assert!(clear(&layout, NONE));
    }

    #[test]
    fn one_resized_on_the_small_screen_goes_home_by_its_right_edge() {
        let mut layout = WidgetLayout::default();
        let id = layout.add(WidgetKind::Date, WidgetSize::M, BIG).id();
        assert!(layout.arrange(LAPTOP));
        assert!(layout.resize(id, WidgetSize::S, LAPTOP));
        assert!(layout.arrange(BIG));
        assert_eq!(at(&layout, id), Some((2560 - EDGE - 164, EDGE)));
    }

    #[test]
    fn tidying_drops_the_homes_of_widgets_that_are_gone() {
        let mut layout = put_out(3);
        assert!(layout.arrange(LAPTOP));
        let homes = layout.homes.len();
        layout.items.remove(0);
        assert!(layout.tidy());
        assert_eq!(layout.homes.len(), homes - 1);
        assert!(!layout.tidy());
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
