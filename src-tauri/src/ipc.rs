//! The one typed contract between the core and the UI.
//!
//! Commands (UI asks) and events (core tells) are declared here and nowhere
//! else. `src/ipc/bindings.ts` is generated from this file; a test fails if
//! it is out of date. Regenerate with `pnpm ipc`.

use std::sync::Mutex;

use kaleo_core::appbar::{DockSize, Edge};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_specta::{Builder, Event, collect_commands, collect_events};

use crate::glass;
use crate::library;
#[cfg(windows)]
use crate::menu;
use crate::scenes;
use crate::settings_window;
use crate::update;

/// Screen edge, as the UI sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockEdge {
    Bottom,
    Top,
    Left,
    Right,
}

impl From<Edge> for DockEdge {
    fn from(edge: Edge) -> Self {
        match edge {
            Edge::Bottom => Self::Bottom,
            Edge::Top => Self::Top,
            Edge::Left => Self::Left,
            Edge::Right => Self::Right,
        }
    }
}

impl From<DockEdge> for Edge {
    fn from(edge: DockEdge) -> Self {
        match edge {
            DockEdge::Bottom => Self::Bottom,
            DockEdge::Top => Self::Top,
            DockEdge::Left => Self::Left,
            DockEdge::Right => Self::Right,
        }
    }
}

/// Dock size, as the UI sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockSizeName {
    S,
    M,
    L,
}

impl From<DockSize> for DockSizeName {
    fn from(size: DockSize) -> Self {
        match size {
            DockSize::S => Self::S,
            DockSize::M => Self::M,
            DockSize::L => Self::L,
        }
    }
}

/// Where the dock sits, how big it is and where the glass is inside the
/// dock window. The UI lays itself out from this. Pixel values are physical
/// pixels; the UI divides by `devicePixelRatio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockPlacement {
    pub edge: DockEdge,
    pub size: DockSizeName,
    /// "Keep windows clear of the dock".
    pub reserve: bool,
    /// Depth of the glass.
    pub glass_px: u32,
    /// Distance from the window's screen-edge side to the glass.
    pub gap_px: u32,
    /// Room on the window's inner side for magnified icons, clear and
    /// clipped away while the pointer is off the dock. Non-zero: keep the
    /// glass anchored to the screen-edge side.
    pub grown_px: u32,
    /// Non-zero while the glass moves: how far it moved toward the screen
    /// edge (negative: away from it). The UI animates it there with a
    /// transform, then calls `dockSettled`.
    pub move_px: i32,
    /// The dock window's size. WebView2 rounds its page up to whole CSS
    /// pixels, so the page can be up to 2 CSS px bigger than the window:
    /// the UI measures the difference against these and keeps the glass
    /// inside the window.
    pub window_width_px: u32,
    pub window_height_px: u32,
    /// The dock hides itself and is away now: the UI slides the glass past
    /// the screen edge (or fades it), then calls `dockSlid`; it slides it
    /// back when this turns false and calls `dockSlid` again.
    pub hidden: bool,
    /// The slide is a change of place, not auto-hide: true from the slide
    /// off the old edge until the one in from the new edge has said
    /// `dockSlid`.
    pub changing: bool,
}

impl Default for DockPlacement {
    fn default() -> Self {
        Self {
            edge: DockEdge::Bottom,
            size: DockSizeName::M,
            reserve: true,
            glass_px: 62,
            gap_px: 8,
            grown_px: 0,
            move_px: 0,
            window_width_px: 0,
            window_height_px: 0,
            hidden: false,
            changing: false,
        }
    }
}

/// Sent whenever the placement changes (display change, Explorer restart).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct DockPlacementChanged(pub DockPlacement);

/// The dock was launched again while running: the UI gives a short pulse so
/// the launch never looks like nothing happened. (Once Settings exists, a
/// second launch opens Settings instead.)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct DockPulse;

/// The PC's clock or its time zone was set: every page works its times out
/// again.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct TimeSet;

#[cfg(windows)]
pub fn time_set(app: &AppHandle) {
    if let Err(err) = TimeSet.emit(app) {
        tracing::warn!(%err, "the pages were not told of the time");
    }
}

/// The dock shortcut was pressed and the dock is in front: the UI puts
/// keyboard focus on the app in front, else the first app.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct FocusApps;

/// Where a taskbar shortcut taken over for the dock puts the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeysTo {
    /// Win+T with another window in front: the first app, as the taskbar's
    /// does.
    FirstApp,
    /// Win+T with the dock still in front from the last one: the app after
    /// the one the keyboard is on, or the one the last Win+T focused.
    NextApp,
    /// Win+B: the tray's Hidden icons chevron, else its first tile.
    Tray,
    /// Win+Alt+N: this app's menu, opened from the keyboard.
    AppMenu(String),
}

/// A taskbar shortcut (Win+T, Win+B, Win+Alt+N) brought the dock to the
/// front: the UI puts keyboard focus where it says.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct KeysToDock(pub KeysTo);

/// A place on F6's way (`kaleo_core::keys_route`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeysPlace {
    Dock,
    Island,
    /// The desktop widget of this number.
    Widget(u32),
}

impl From<KeysPlace> for kaleo_core::keys_route::Place {
    fn from(place: KeysPlace) -> Self {
        match place {
            KeysPlace::Dock => Self::Dock,
            KeysPlace::Island => Self::Island,
            KeysPlace::Widget(id) => Self::Widget(id),
        }
    }
}

/// F6 brought the keyboard to the desktop widgets: this one takes it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct KeysToWidget(pub u32);

/// F6 brought the keyboard to the Island.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct KeysToIsland;

/// Asks the UI for a pulse.
pub fn pulse<R: Runtime>(app: &AppHandle<R>) {
    if let Err(err) = DockPulse.emit(app) {
        tracing::warn!(%err, "could not pulse the dock");
    }
}

/// One window of an app in the dock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockWindowInfo {
    /// The window's handle, as text (it can be larger than a JS number).
    pub id: String,
    pub title: String,
    pub minimized: bool,
}

/// One app in the dock: pinned, running or both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Independent states the slot shows at once.
pub struct DockAppInfo {
    /// Stable for the app (its AUMID or program path); icons are keyed by it.
    pub key: String,
    pub name: String,
    pub pinned: bool,
    /// One of its windows is in front.
    pub active: bool,
    /// A window flashed for attention and hasn't been looked at since.
    pub attention: bool,
    /// Started from the dock and no new window of its yet (at most 10 s):
    /// plain clicks don't start it again meanwhile.
    pub starting: bool,
    /// Its windows are back after it had none (Snipping Tool after a capture,
    /// an app out of the tray); it didn't start.
    pub came_back: bool,
    /// Open windows, oldest first. Empty: not running.
    pub windows: Vec<DockWindowInfo>,
}

/// An app's icon, as a `data:image/png` URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppIcon {
    pub key: String,
    pub url: String,
}

/// The dock's apps changed: the whole list, in dock order.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AppsChanged(pub Vec<DockAppInfo>);

/// Icons for apps the UI hasn't had icons for (or all of them again, at a
/// new size).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AppIconsAdded(pub Vec<AppIcon>);

/// The core's copy of the apps and their icons, for a UI that (re)loads.
/// Written by the apps service, which starts before the UI exists.
pub static APPS: Mutex<Vec<DockAppInfo>> = Mutex::new(Vec::new());
pub static ICONS: Mutex<Vec<AppIcon>> = Mutex::new(Vec::new());

#[tauri::command]
#[specta::specta]
fn get_apps() -> Vec<DockAppInfo> {
    APPS.lock().map(|apps| apps.clone()).unwrap_or_default()
}

#[tauri::command]
#[specta::specta]
fn get_app_icons() -> Vec<AppIcon> {
    #[cfg(windows)]
    kaleo_core::win::apps::waited_for();
    #[cfg(all(windows, feature = "bench"))]
    crate::bench::icons_asked();
    ICONS.lock().map(|icons| icons.clone()).unwrap_or_default()
}

/// A click on an app (`docs/dock-behaviour.md`): the core reads Windows
/// as it is when the click lands and does what the taskbar would.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Independent keys.
pub struct AppClick {
    pub ctrl: bool,
    pub shift: bool,
    /// The middle button.
    pub middle: bool,
    /// The app showed open windows when it was clicked.
    pub seen_running: bool,
    /// The app's slot, for the previews of an app with several windows.
    pub anchor: PxRect,
}

#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn click_app(key: String, click: AppClick) {
    #[cfg(windows)]
    crate::apps::click(
        key,
        kaleo_core::win::apps::ClickInput {
            ctrl: click.ctrl,
            shift: click.shift,
            middle: click.middle,
            seen_running: click.seen_running,
        },
        click.anchor,
    );
    #[cfg(not(windows))]
    let _ = (key, click);
}

/// How a drag of an app ended. `to` is the app's new place, counted from
/// the first app after Start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AppDragEnd {
    /// Dropped on the dock.
    Dropped { to: u32 },
    /// Alt+Shift+arrow.
    Keyboard { to: u32 },
    /// Esc during the drag.
    Escape,
    /// Released off the dock.
    Outside,
    /// The drag ended another way (the pointer was taken away).
    Lost,
}

/// Esc was pressed during a drag: the UI cancels it (and then reports it
/// with `dragApp`, as `escape`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct DragEscape;

/// Tells the dock that Esc cancelled the drag.
pub fn drag_escape<R: Runtime>(app: &AppHandle<R>) {
    if let Err(err) = DragEscape.emit(app) {
        tracing::warn!(%err, "could not cancel the drag");
    }
}

/// The Island's window was shown (`true`) or hidden, for a full-screen
/// app or because nothing is live: the page runs no animation while
/// hidden.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct IslandShown(pub bool);

/// Settings, Dock, "Island" (KD-419): `kaleo_core::island::IslandMode`, for
/// the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IslandChoice {
    Automatic,
    Always,
    Off,
}

impl From<kaleo_core::island::IslandMode> for IslandChoice {
    fn from(mode: kaleo_core::island::IslandMode) -> Self {
        use kaleo_core::island::IslandMode;
        match mode {
            IslandMode::Automatic => Self::Automatic,
            IslandMode::Always => Self::Always,
            IslandMode::Off => Self::Off,
        }
    }
}

impl From<IslandChoice> for kaleo_core::island::IslandMode {
    fn from(choice: IslandChoice) -> Self {
        match choice {
            IslandChoice::Automatic => Self::Automatic,
            IslandChoice::Always => Self::Always,
            IslandChoice::Off => Self::Off,
        }
    }
}

/// What the app knows of the Island's place (KD-419,
/// docs/island-and-music.md), told to its page each time it changes: the
/// choice in Settings; whether a window of another app is under the
/// compact Island (`None` while nothing watches, which the page takes for
/// one); and whether the user brings it by hand from outside the page (the
/// pointer resting at the top edge, a dock on the top edge coming in, F6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct IslandWay {
    pub mode: IslandChoice,
    pub covered: Option<bool>,
    pub called: bool,
}

/// The Island's look changed: the tone of what is behind it on screen
/// (other programs' windows, not the wallpaper the dock reads), and
/// whether that patch is mixed enough to need the guard fill. The page
/// draws it and answers `island_look_drawn`; a show waits for that.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct IslandLook(pub IslandGlass);

/// As [`GlassLook`], and what runs behind the Island's words on the bare
/// desktop (`kaleo_core::glass::Named`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IslandGlass {
    pub dark: bool,
    pub guard: u8,
    #[specta(optional)]
    pub help: u8,
    /// The icons' names, the widgets' texts, and the pictures the Island's
    /// texts wouldn't read on. A line has a patch where one of them runs
    /// behind it, and nowhere else.
    #[specta(optional)]
    pub names: Vec<IslandName>,
}

/// One piece of that, in the Island's window's own px, whole ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IslandName {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// What the glass shows there without it: red, green and blue.
    pub colour: [u8; 3],
    /// How much of that covers it, in percent.
    pub strength: u8,
    /// For an icon's picture the darkest and the brightest the glass shows
    /// there without it: what reads on both needs nothing.
    pub seen: Option<[[u8; 3]; 2]>,
}

/// The Island lost the keyboard while its panel was open (a click
/// elsewhere): the page closes the panel.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct IslandPanelClosed;

/// What the pointer did on the Island's surface. The Island's window
/// never takes the pointer: a sensor shaped like the surface does, and
/// the page is told what happened there and acts on it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct IslandInput {
    pub kind: IslandInputKind,
    /// Where, in physical pixels from the window's top left (0 for
    /// `leave`).
    pub x: i32,
    pub y: i32,
    /// `press` and `release`: which button.
    pub button: IslandButton,
    /// `wheel`: how far it turned, 120 a notch, positive away from the
    /// user or to the right.
    pub delta: i32,
    /// `wheel`: the wheel that turns sideways.
    pub horizontal: bool,
    /// A finger or a pen, not a mouse.
    pub touch: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IslandInputKind {
    Move,
    Leave,
    Press,
    Release,
    Wheel,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IslandButton {
    Left,
    Right,
    Middle,
}

#[cfg(windows)]
impl From<kaleo_core::island::Input> for IslandInput {
    fn from(input: kaleo_core::island::Input) -> Self {
        use kaleo_core::island::{Button, Input};
        let button = |button: Button| match button {
            Button::Left => IslandButton::Left,
            Button::Right => IslandButton::Right,
            Button::Middle => IslandButton::Middle,
        };
        let blank = Self {
            kind: IslandInputKind::Leave,
            x: 0,
            y: 0,
            button: IslandButton::Left,
            delta: 0,
            horizontal: false,
            touch: false,
        };
        match input {
            Input::Move { at, touch } => Self {
                kind: IslandInputKind::Move,
                x: at.0,
                y: at.1,
                touch,
                ..blank
            },
            Input::Leave => blank,
            Input::Press {
                button: which,
                at,
                touch,
            } => Self {
                kind: IslandInputKind::Press,
                x: at.0,
                y: at.1,
                button: button(which),
                touch,
                ..blank
            },
            Input::Release {
                button: which,
                at,
                touch,
            } => Self {
                kind: IslandInputKind::Release,
                x: at.0,
                y: at.1,
                button: button(which),
                touch,
                ..blank
            },
            Input::Wheel {
                at,
                delta,
                horizontal,
            } => Self {
                kind: IslandInputKind::Wheel,
                x: at.0,
                y: at.1,
                delta,
                horizontal,
                ..blank
            },
        }
    }
}

/// What is drawn solid (surface/cover) in place of glass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Solid {
    /// Every surface: Windows' transparency effects are off, for one.
    pub everywhere: bool,
    /// Settings and the license window, which have Windows' blur behind
    /// them: also where that blur stays black, which would draw them grey.
    pub windows: bool,
}

/// What is solid has changed. Each page sets it on its root
/// (`data-surface="solid"`), so whatever is on screen changes at once.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct SolidChanged(pub Solid);

/// Tells every page what is solid from now on.
pub fn solid_changed<R: Runtime>(app: &AppHandle<R>, solid: Solid) {
    if let Err(err) = SolidChanged(solid).emit(app) {
        tracing::warn!(%err, "could not tell the pages about transparency effects");
    }
}

/// Whether the page's clock is in the zone the PC is in. `seen` is what the
/// page has: moments in minutes since 1970, each with how many minutes
/// ahead of UTC the page's clock is then. With `put_right`, a page that is
/// not is put there, and finds itself there a moment later.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn page_zone(window: tauri::WebviewWindow, seen: Vec<(u32, i32)>, put_right: bool) -> bool {
    #[cfg(windows)]
    {
        crate::local::page_zone::look(&window, &seen, put_right)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, seen, put_right);
        true
    }
}

/// What is drawn solid. A page asks once, as it starts, then follows
/// `SolidChanged`.
#[tauri::command]
#[specta::specta]
fn get_solid() -> Solid {
    #[cfg(windows)]
    {
        crate::solid::now()
    }
    #[cfg(not(windows))]
    {
        Solid {
            everywhere: false,
            windows: false,
        }
    }
}

/// The battery tile (Figma "Dock tile/Battery" 424:22780).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryView {
    /// 0 to 100.
    pub percent: u8,
    /// The bolt shows and the liquid moves.
    pub charging: bool,
    /// Plugged in; at 100% and not charging the liquid stays flat.
    pub plugged: bool,
}

/// The network tile (Figma "Dock tile/Wi-Fi" 425:22690): Wi-Fi, or wired
/// when that is the connection in use, as Windows shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum WifiView {
    Wired {
        link: WiredLink,
    },
    Off,
    Disconnected,
    Connecting,
    /// `name` is empty when Windows gave none.
    Connected {
        name: String,
        /// The tray glyph's bars, 1 to 4.
        bars: u8,
    },
    /// Online with neither: a phone network, or a connection of a kind of
    /// its own.
    Online {
        cellular: bool,
    },
}

/// How far a wired connection reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WiredLink {
    Internet,
    /// The local network only: "No internet".
    Local,
    /// No cable: "Not connected".
    None,
}

/// The sound tile (Figma "Dock tile/Sound" 425:22871).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SoundView {
    /// 0 to 100.
    pub volume: u8,
    pub muted: bool,
    pub headphones: bool,
}

/// How the clock tile (Figma "Dock tile/Clock" 425:22900) writes the time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClockView {
    /// The user's regional format, for `Intl` ("en-GB-u-ca-gregory").
    pub locale: String,
    pub hour12: bool,
    /// "Show seconds on the clock".
    pub seconds: bool,
}

/// How Windows' region counts weeks, as in [`CalendarView`]: one rule
/// wherever a week has a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WeekView {
    /// 0 is Monday, 6 is Sunday.
    pub first_day: u8,
    /// Week 1 holds 1 January (0), is the first full week (1) or the first
    /// with four days (2).
    pub first_week: u8,
}

/// The weeks of ISO 8601.
impl Default for WeekView {
    fn default() -> Self {
        Self {
            first_day: 0,
            first_week: 2,
        }
    }
}

/// Do Not Disturb, for the clock tile's moon and the Control Center tile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QuietView {
    /// The last state Windows confirmed (or Kaleo-only quiet's own).
    pub on: bool,
    /// Windows' own Do Not Disturb. `false`: Windows' route is missing on
    /// this PC, and the tile switches Kaleo-only quiet.
    pub windows: bool,
    /// Waiting for Windows: at start-up until its first answer, and after
    /// a switch until Windows confirms it. The tile shows neither on nor
    /// off meanwhile and takes no clicks.
    pub pending: bool,
}

/// The tray tiles. A tile the PC has nothing for (no battery, no playback
/// device) is `null` and not shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrayView {
    pub battery: Option<BatteryView>,
    pub wifi: Option<WifiView>,
    pub sound: Option<SoundView>,
    pub clock: ClockView,
    /// How the clock's flyout counts weeks.
    #[serde(default)]
    pub week: WeekView,
    #[serde(default)]
    pub quiet: QuietView,
    /// All four tiles in the user's order; one that is `null` above is
    /// skipped where it stands.
    pub order: Vec<TrayTile>,
}

/// The order as the page gets it.
pub fn order_view(order: kaleo_core::settings::TrayOrder) -> Vec<TrayTile> {
    order.tiles().into_iter().map(TrayTile::from).collect()
}

/// Something a tile shows changed: the whole tray again.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct TrayChanged(pub TrayView);

/// The tray now, for a UI that (re)loads; then it follows `TrayChanged`.
#[tauri::command]
#[specta::specta]
fn get_tray() -> Option<TrayView> {
    #[cfg(windows)]
    {
        crate::tray::current()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Another app's icon from Windows' notification area, mirrored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MirroredIcon {
    /// Ours, kept while Explorer keeps the icon.
    pub id: u32,
    /// Its tooltip, which is also its name for Narrator.
    pub name: String,
    /// A still picture (a `data:image/png` URL): the one Windows kept, or
    /// the program's icon. `null`: the dock draws a neutral glyph.
    pub picture: Option<String>,
    /// In Hidden icons (Figma 462:27334), not in the dock.
    pub hidden: bool,
    /// In the dock, which has no room for it now: Hidden icons shows it.
    pub behind: bool,
    /// The neutral the dock draws behind its picture, where the picture is
    /// a glyph in one ink that can't be seen on the dock's glass as it is
    /// now (under 3:1): a light icon made for Windows' dark taskbar on a
    /// light dock, say. Left out where the picture can be seen as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub well: Option<IconWell>,
    /// On which tone of Hidden icons its picture can't be seen, where it
    /// is a glyph in one ink (KD-192): the list's tiles are almost the
    /// panel's tone. The list backs it with the tone's own ink there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub list_faint: Option<ListFaint>,
}

/// The tone of list a tray icon is faint on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ListFaint {
    Light,
    Dark,
    Both,
}

/// The neutral behind a tray icon that can't be seen on the dock: the
/// dark one (ink/800) behind a light glyph, the light one (paper/100)
/// behind a dark glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IconWell {
    Dark,
    Light,
}

/// Other apps' icons changed: the whole list again, those in the dock in
/// their order and then those in Hidden icons in theirs.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct TrayIconsChanged(pub Vec<MirroredIcon>);

/// Other apps' icons now, for a UI that (re)loads.
#[tauri::command]
#[specta::specta]
fn get_tray_icons() -> Vec<MirroredIcon> {
    #[cfg(windows)]
    {
        crate::tray_icons::current()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// A click on a mirrored icon, forwarded to its app: `menu` for the right
/// button (or Shift+F10 on it).
#[tauri::command]
#[specta::specta]
fn click_tray_icon(id: u32, menu: bool) {
    #[cfg(windows)]
    crate::tray_icons::click(id, menu);
    #[cfg(not(windows))]
    let _ = (id, menu);
}

/// Where a mirrored icon can be dragged: the dock, or Hidden icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum IconWindow {
    Dock,
    Hidden,
}

/// A place for a mirrored icon: in Hidden icons (`hidden`) or the dock, at
/// `index` among the icons there (past the end: the last place).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IconSlot {
    pub hidden: bool,
    pub index: u32,
}

/// An icon dragged from one window is over the other (`window`), at `x`,
/// `y` physical pixels in it. That window draws the icon and a place for
/// it, and says which place with `iconDropSlot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IconDragOver {
    pub id: u32,
    pub window: IconWindow,
    pub x: i32,
    pub y: i32,
}

/// An icon dragged from the other window came over this one, moved, or
/// left (`null`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct IconDragged(pub Option<IconDragOver>);

/// A mirrored icon moved from the keyboard: to `slot`, saved.
#[tauri::command]
#[specta::specta]
fn place_tray_icon(id: u32, slot: IconSlot) {
    #[cfg(windows)]
    crate::icon_drag::place(id, slot);
    #[cfg(not(windows))]
    let _ = (id, slot);
}

/// A mirrored icon dragged from `from`, the pointer at `x`, `y` physical
/// pixels in that window. Says which window the pointer is over, if
/// either.
#[tauri::command]
#[specta::specta]
fn drag_tray_icon(id: u32, from: IconWindow, x: i32, y: i32) -> Option<IconWindow> {
    #[cfg(windows)]
    {
        crate::icon_drag::moved(id, from, x, y)
    }
    #[cfg(not(windows))]
    {
        let _ = (id, from, x, y);
        None
    }
}

/// The window under a dragged icon from the other window shows it would
/// land at `slot` (`null`: nowhere).
#[tauri::command]
#[specta::specta]
fn icon_drop_slot(slot: Option<IconSlot>) {
    #[cfg(windows)]
    crate::icon_drag::slot(slot);
    #[cfg(not(windows))]
    let _ = slot;
}

/// A drag of a mirrored icon ended with the pointer at `x`, `y` in `from`.
/// `own`: where it lands if that is over `from` itself; over the other
/// window it lands where that window showed it. Elsewhere nothing moves.
#[tauri::command]
#[specta::specta]
fn end_tray_icon_drag(id: u32, from: IconWindow, x: i32, y: i32, own: Option<IconSlot>) {
    #[cfg(windows)]
    crate::icon_drag::ended(id, from, x, y, own);
    #[cfg(not(windows))]
    let _ = (id, from, x, y, own);
}

/// A click on the chevron before other apps' icons (or Enter on it): Hidden
/// icons opens above it (`anchor`, in the dock window), or closes. In a
/// drag (`dragging`: an icon rested on it) it opens without taking the
/// keyboard until the icon is dropped.
#[tauri::command]
#[specta::specta]
fn open_hidden_icons(anchor: PxRect, keyboard: bool, dragging: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Overflow, anchor, keyboard, !dragging);
    #[cfg(not(windows))]
    let _ = (anchor, keyboard, dragging);
}

/// The pointer rested on a mirrored icon: its tooltip beside `anchor`, the
/// icon in the dock window.
#[tauri::command]
#[specta::specta]
fn show_icon_tooltip(id: u32, anchor: PxRect) {
    #[cfg(windows)]
    if let Some(icon) = crate::tray_icons::current()
        .into_iter()
        .find(|icon| icon.id == id)
    {
        crate::flyout::show_icon_tooltip(id, &icon.name, anchor);
    }
    #[cfg(not(windows))]
    let _ = (id, anchor);
}

/// The sound tile's slider or wheel: the volume, 0 to 100.
#[tauri::command]
#[specta::specta]
fn set_volume(percent: u8) {
    #[cfg(windows)]
    crate::tray::set_volume(percent);
    #[cfg(not(windows))]
    let _ = percent;
}

/// The sound tile's speaker: mute or unmute.
#[tauri::command]
#[specta::specta]
fn set_muted(muted: bool) {
    #[cfg(windows)]
    crate::tray::set_muted(muted);
    #[cfg(not(windows))]
    let _ = muted;
}

/// A radio tile in the Control Center.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RadioView {
    On,
    Off,
    /// Off by a hardware switch or airplane mode: the tile can't turn it on.
    Disabled,
}

/// A playback device in the Control Center's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OutputView {
    /// Windows' endpoint id: send it back to `setOutput`.
    pub id: String,
    pub name: String,
    pub headphones: bool,
    /// Windows' default playback device now.
    pub default: bool,
}

/// What the Control Center shows besides the tray (volume is in
/// `TrayView`). A part the PC has nothing for is `null` and not shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ControlView {
    pub wifi: Option<RadioView>,
    pub bluetooth: Option<RadioView>,
    /// The built-in screen, 0 to 100.
    pub brightness: Option<u8>,
    pub battery_saver: bool,
    /// On battery: Windows' estimate of the minutes left, once it has one.
    pub minutes_left: Option<u32>,
    /// Charging: Windows' estimate of the minutes to full, once it has one.
    pub minutes_to_full: Option<u32>,
    /// The default microphone's mute; `null` with no microphone.
    pub mic_muted: Option<bool>,
    pub outputs: Vec<OutputView>,
    /// Kaleo's own warm tint is on.
    #[serde(default)]
    pub warm_screen: bool,
}

/// Something the Control Center shows changed: all of it again. `null`
/// once it stops watching.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ControlChanged(pub Option<ControlView>);

/// The Control Center now, for a page that (re)loads while it watches.
#[tauri::command]
#[specta::specta]
fn get_control() -> Option<ControlView> {
    #[cfg(windows)]
    {
        crate::tray::control()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// A radio in the Control Center.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RadioTile {
    Wifi,
    Bluetooth,
}

/// The Wi-Fi or Bluetooth tile: switch it. When Windows refuses, its page
/// for that radio opens instead.
#[tauri::command]
#[specta::specta]
fn set_radio(radio: RadioTile, on: bool) {
    #[cfg(windows)]
    crate::tray::set_radio(radio, on);
    #[cfg(not(windows))]
    let _ = (radio, on);
}

/// The Do Not Disturb tile: Windows' own setting, switched by hand, so every
/// exit leaves it as the user set it; or Kaleo-only quiet where Windows'
/// route is missing. When Windows refuses, its notifications page opens
/// instead.
#[tauri::command]
#[specta::specta]
fn set_quiet(on: bool) {
    #[cfg(windows)]
    crate::tray::set_quiet(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// The Warm screen tile: Kaleo's own warm tint, never Windows' Night light.
#[tauri::command]
#[specta::specta]
fn set_warm_screen(on: bool) {
    #[cfg(windows)]
    crate::tray::set_warm_screen(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// The brightness slider: 0 to 100, snapped to what the screen supports.
#[tauri::command]
#[specta::specta]
fn set_brightness(percent: u8) {
    #[cfg(windows)]
    crate::tray::set_brightness(percent);
    #[cfg(not(windows))]
    let _ = percent;
}

/// A playback device picked from the list. When Windows doesn't take it,
/// its sound settings open instead.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_output(id: String) {
    #[cfg(windows)]
    crate::tray::set_output(id);
    #[cfg(not(windows))]
    let _ = id;
}

/// The Control Center's microphone button.
#[tauri::command]
#[specta::specta]
fn set_mic_muted(muted: bool) {
    #[cfg(windows)]
    crate::tray::set_mic_muted(muted);
    #[cfg(not(windows))]
    let _ = muted;
}

/// A Control Center tile Windows lets no app switch: it opens Windows' own
/// page for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SettingsTile {
    AirplaneMode,
    /// Windows' notifications page, where its own Do Not Disturb is: the
    /// Kaleo-only quiet tile's link.
    DoNotDisturb,
    BatterySaver,
    /// The gear: Windows Settings.
    Settings,
    /// The wired connection, in place of Wi-Fi while it is in use.
    Ethernet,
    /// Everything the PC is online with: a connection that is neither Wi-Fi
    /// nor wired.
    Network,
    /// Wi-Fi's networks, behind the tile's chevron: Windows' own network
    /// flyout.
    Wifi,
    /// The display page, where brightness is.
    Display,
    /// Windows' own Night light, which no app can switch.
    NightLight,
    /// Windows Update, which asks for the restart.
    WindowsUpdate,
    /// Bluetooth's devices, and where one is added.
    Bluetooth,
    /// What fills the drives.
    Storage,
    /// Location access, for the list of Wi-Fi networks nearby.
    Location,
}

#[tauri::command]
#[specta::specta]
fn open_settings_tile(tile: SettingsTile) {
    #[cfg(windows)]
    {
        use kaleo_core::control::SettingsPage;
        let page = match tile {
            SettingsTile::AirplaneMode => SettingsPage::AirplaneMode,
            SettingsTile::DoNotDisturb => SettingsPage::DoNotDisturb,
            SettingsTile::BatterySaver => SettingsPage::BatterySaver,
            SettingsTile::Settings => SettingsPage::Home,
            SettingsTile::Ethernet => SettingsPage::Ethernet,
            SettingsTile::Network => SettingsPage::Network,
            SettingsTile::Wifi => SettingsPage::Networks,
            SettingsTile::Display => SettingsPage::Display,
            SettingsTile::NightLight => SettingsPage::NightLight,
            SettingsTile::WindowsUpdate => SettingsPage::WindowsUpdate,
            SettingsTile::Bluetooth => SettingsPage::Bluetooth,
            SettingsTile::Storage => SettingsPage::Storage,
            SettingsTile::Location => SettingsPage::Location,
        };
        crate::tray::open_page(page);
    }
    #[cfg(not(windows))]
    let _ = tile;
}

/// A tray tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TrayTile {
    Battery,
    Wifi,
    Sound,
    Clock,
}

impl From<kaleo_core::settings::TrayTile> for TrayTile {
    fn from(tile: kaleo_core::settings::TrayTile) -> Self {
        use kaleo_core::settings::TrayTile as Saved;
        match tile {
            Saved::Battery => Self::Battery,
            Saved::Wifi => Self::Wifi,
            Saved::Sound => Self::Sound,
            Saved::Clock => Self::Clock,
        }
    }
}

impl From<TrayTile> for kaleo_core::settings::TrayTile {
    fn from(tile: TrayTile) -> Self {
        match tile {
            TrayTile::Battery => Self::Battery,
            TrayTile::Wifi => Self::Wifi,
            TrayTile::Sound => Self::Sound,
            TrayTile::Clock => Self::Clock,
        }
    }
}

/// The tiles dragged (or moved with Alt+Shift and an arrow) into a new
/// order: shown at once and saved. Each tile counts once; any left out
/// keep their default place.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)]
fn set_tray_order(order: Vec<TrayTile>) {
    let order = kaleo_core::settings::TrayOrder::new(order.into_iter().map(Into::into));
    #[cfg(windows)]
    crate::tray::save_order(order);
    #[cfg(not(windows))]
    let _ = order;
}

/// Which panel is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PanelKind {
    /// The Control Center (Figma 882:43423).
    Control,
    /// The clock's flyout (Figma 882:43448).
    Clock,
    /// Other apps' icons kept out of the dock (Figma 462:27334).
    Hidden,
    /// Start search (Figma 689:64611), from the dock's Search button.
    Search,
    /// The notifications list (Figma 463:27308), from the tray's bell.
    Notifications,
    /// The File shelf's flyout (Figma 932:41930), from its tile in the dock.
    Shelf,
    /// The keyboard layouts (Figma "Language flyout" 462:27482), from the
    /// tray's language tile.
    Language,
    /// Edit dock (KD-417), from the dock's own menu.
    Edit,
}

/// A tray panel on screen (`panel`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PanelView {
    /// Echo it in `panelDrawn` and `closePanel`.
    pub seq: u32,
    pub kind: PanelKind,
    /// The tile that opened it: it shows Panel = Open. `null`: the chevron
    /// before other apps' icons (Hidden icons).
    pub tile: Option<TrayTile>,
    /// Opened from the keyboard: its first control takes the focus.
    pub keyboard: bool,
    pub look: GlassLook,
    /// The edge the dock is on: the panel comes in from there.
    pub edge: DockEdge,
    /// Where it is in its opening or closing (docs/windows.md, Panels).
    pub stage: PanelStage,
    /// The most height it may take, in DIP: the room beside the dock on
    /// this screen. A panel with more to show than that scrolls inside.
    /// The core always says it; `None` is for a page drawn without one.
    pub room: Option<u32>,
    /// The most width it may take, in DIP, as `room` is for its height.
    pub across: Option<u32>,
    /// The window it is drawn in. `None` is for a page drawn without one.
    pub frame: Option<PanelFrame>,
}

/// The window an open panel is drawn in, in physical pixels. It takes the
/// room beside the dock and stays still while the panel is open: only the
/// card in it changes size, from its edge at the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PanelFrame {
    /// The window's height.
    pub height: u32,
    /// How far the card's bottom edge stays above the window's, less where
    /// the card needs that room itself.
    pub foot: u32,
}

/// A panel's way on and off the screen. Its window shows nothing of it
/// until the page has drawn this panel's own content (`prepare`), then the
/// page fades it in (`show`) and, when it closes, out (`leave`); the
/// window goes once the page says the fade is done (`panelLeft`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PanelStage {
    /// Draw it, invisible, and say how big it is (`panelDrawn`).
    Prepare,
    /// The window is sized and clipped to it: fade it in.
    Show,
    /// It is closing: fade it out, then say so (`panelLeft`).
    Leave,
}

/// A panel opened (`PanelView`) or closed (`null`), to every window.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct PanelChanged(pub Option<PanelView>);

/// A click on a tile (or Enter on it): Wi-Fi, sound and battery open the
/// Control Center above the tile (`anchor`, in the dock window), the clock
/// its flyout; either closes if it is open from that tile.
#[tauri::command]
#[specta::specta]
fn open_tray_tile(tile: TrayTile, anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Tile(tile), anchor, keyboard, true);
    #[cfg(not(windows))]
    let _ = (tile, anchor, keyboard);
}

/// A click on the tray's bell (or Enter on it): the notifications list
/// opens above it (`anchor`, in the dock window), or closes if it is open.
/// The list reads Windows' notifications when it opens, and only then.
#[tauri::command]
#[specta::specta]
fn open_bell(anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Bell, anchor, keyboard, true);
    #[cfg(not(windows))]
    let _ = (anchor, keyboard);
}

/// A press on the File shelf's tile in the dock (or Enter on it): its
/// flyout opens above it (`anchor`, in the dock window), or closes if it
/// is open.
#[tauri::command]
#[specta::specta]
fn open_shelf(anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Shelf, anchor, keyboard, true);
    #[cfg(not(windows))]
    let _ = (anchor, keyboard);
}

/// Files were dropped on this window, at this place on its page in
/// physical pixels. A File shelf there (its tile in the dock, or its
/// widget) takes them with `shelf_take_dropped`. Only that window is told.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct ShelfDropped {
    pub x: f64,
    pub y: f64,
}

/// A place on a window's page, in physical pixels, and which visit of
/// the dragged file to the window this is: one more each time the file
/// comes over it from outside. The page says the visit back with its
/// answer, so an answer about an earlier visit is not taken for one
/// about this (KD-313).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
pub struct DragPlace {
    pub x: f64,
    pub y: f64,
    pub visit: u32,
}

/// A file is being dragged over the dock's window, at this place on its
/// page, or has left it or been dropped (`None`). The page answers with
/// `dock_drag_icon`: the app whose icon the file is on. Only the dock's
/// window is told, and only when the file has moved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct DockDragOver(pub Option<DragPlace>);

/// The app whose icon a dragged file is on (`key` and its slot in the
/// dock window), or that it is on none. Sent when that changes, not for
/// every move. A rest of about 600 ms on a running app brings its window
/// forward, or opens its previews when it has several (`drag_hold.rs`).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn dock_drag_icon(key: Option<String>, anchor: Option<PxRect>, visit: u32) {
    #[cfg(windows)]
    crate::drag_hold::on_icon(key.zip(anchor), visit);
    #[cfg(not(windows))]
    let _ = (key, anchor, visit);
}

/// A file is being dragged over this window: its page says where a
/// dropped file would be taken, with `drop_places`. Only that window is
/// told, once as the file comes over it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct DropPlacesAsked;

/// Where on this window's page a dropped file is taken (a File shelf's
/// tile or widget), in physical pixels: all of them, or none. A dragged
/// file is told "copy" there and "no drop" everywhere else on the window
/// (KD-300). The page says so when such a place comes, goes or moves, and
/// when it is asked (`DropPlacesAsked`).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn drop_places(window: tauri::WebviewWindow, places: Vec<PxRect>) {
    #[cfg(windows)]
    crate::drag_hold::places(&window, places);
    #[cfg(not(windows))]
    let _ = (window, places);
}

/// The File shelf under a drop takes what was dropped: its links are
/// kept. Nothing passes through the page: the core holds the paths for a
/// moment and the page only says "mine". Gives how many are new.
#[tauri::command]
#[specta::specta]
async fn shelf_take_dropped() -> u32 {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(crate::shelf::take_dropped)
        .await
        .map_or(0, |new| u32::try_from(new).unwrap_or(u32::MAX));
    #[cfg(not(windows))]
    0
}

/// The panel open now, for a page that (re)loads. When it is the popups'
/// page that asks, it can draw a panel from now on: a click on a tile from
/// before then opens its panel (`panel::page_loaded`).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn get_panel(window: tauri::WebviewWindow) -> Option<PanelView> {
    #[cfg(windows)]
    {
        if window.label() == crate::popups::LABEL {
            crate::panel::page_loaded();
        }
        crate::panel::current()
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

/// The UI laid panel `seq` out at `width` x `height` DIP and drew it in
/// `look`: its card is placed, and shown once that is the look it has. One that changed while it shows glides there over
/// `glide` ms (0: at once), and the page starts to draw the glide when this
/// has returned: the window has room for it by then.
#[tauri::command]
#[specta::specta]
fn panel_drawn(seq: u32, width: f64, height: f64, glide: u32, look: GlassLook) {
    #[cfg(windows)]
    crate::panel::drawn(seq, width, height, glide, look);
    #[cfg(not(windows))]
    let _ = (seq, width, height, glide, look);
}

/// Panel `seq` faded out (`leave`): its window goes.
#[tauri::command]
#[specta::specta]
fn panel_left(seq: u32) {
    #[cfg(windows)]
    crate::panel::left(seq);
    #[cfg(not(windows))]
    let _ = seq;
}

/// Esc in panel `seq`: it closes.
#[tauri::command]
#[specta::specta]
fn close_panel(seq: u32) {
    #[cfg(windows)]
    crate::panel::close(seq);
    #[cfg(not(windows))]
    let _ = seq;
}

/// A right-click on the clock (or the menu key on it): its menu beside
/// the tile (`anchor`, in the dock window), with "Show seconds".
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn open_clock_menu(app: AppHandle, anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    menu::open_clock_menu(&app, anchor, keyboard);
    #[cfg(not(windows))]
    let _ = (app, anchor, keyboard);
}

/// How far a press may move, in physical pixels each way, and still be a
/// click: Windows' drag threshold.
#[tauri::command]
#[specta::specta]
fn get_drag_threshold() -> u32 {
    #[cfg(windows)]
    {
        kaleo_core::win::shell_window::drag_threshold()
    }
    #[cfg(not(windows))]
    {
        4
    }
}

/// A press on an app moved past the drag threshold: a drag began. Esc
/// cancels it until `dragApp` says it ended.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn drag_started<R: Runtime>(app: AppHandle<R>) {
    #[cfg(windows)]
    {
        crate::flyout::hide_tooltip();
        crate::dock::dragging(&app, true);
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// A drag of an app ended (`docs/dock-behaviour.md`): the core moves it and
/// saves the pins' order, or logs why nothing moved.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn drag_app<R: Runtime>(app: AppHandle<R>, key: String, end: AppDragEnd) {
    #[cfg(windows)]
    {
        use kaleo_core::win::apps::DragEnd;
        crate::dock::dragging(&app, false);
        crate::flyout::drag_ended();
        let place = |to: u32| usize::try_from(to).unwrap_or(usize::MAX);
        let end = match end {
            AppDragEnd::Dropped { to } => DragEnd::Dropped(place(to)),
            AppDragEnd::Keyboard { to } => DragEnd::Keyboard(place(to)),
            AppDragEnd::Escape => DragEnd::Escape,
            AppDragEnd::Outside => DragEnd::Outside,
            AppDragEnd::Lost => DragEnd::Lost,
        };
        crate::apps::drag(key, end);
    }
    #[cfg(not(windows))]
    let _ = (app, key, end);
}

/// What the flyout window shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FlyoutContent {
    /// An app's name and how many windows it has (the UI adds the count
    /// from 2).
    Tooltip { name: String, windows: u32 },
    /// A tray tile's two lines (Figma 431:24357): "About 5h 10m left" over
    /// "82%, Balanced".
    Note { title: String, detail: String },
    /// An app dragged off the dock: its icon (a data URL, when Windows gave
    /// one) in a faded tile, with "Let go to cancel" under it.
    Ghost { name: String, icon: Option<String> },
    /// "In use now" (Figma "Privacy flyout" 462:27415): which app uses the
    /// camera, the microphone or location, over the tray's dots.
    InUse { rows: Vec<PrivacyRow> },
}

/// What an app can be using: the tray shows a dot for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PrivacySensor {
    Camera,
    Microphone,
    Location,
}

/// One sensor in use and the apps that use it ("Google Meet, Zoom").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyRow {
    pub sensor: PrivacySensor,
    pub apps: String,
}

/// The tray's "in use" dots (`kaleo_core::privacy::View`): one per row.
/// No rows: the tile is not there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyView {
    pub rows: Vec<PrivacyRow>,
}

#[cfg(windows)]
impl From<kaleo_core::privacy::View> for PrivacyView {
    fn from(view: kaleo_core::privacy::View) -> Self {
        use kaleo_core::privacy::Sensor;
        Self {
            rows: view
                .rows
                .into_iter()
                .map(|row| PrivacyRow {
                    sensor: match row.sensor {
                        Sensor::Camera => PrivacySensor::Camera,
                        Sensor::Microphone => PrivacySensor::Microphone,
                        Sensor::Location => PrivacySensor::Location,
                    },
                    apps: row.apps,
                })
                .collect(),
        }
    }
}

/// A sensor came into use, or the last app let go of one 3 s ago.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct PrivacyChanged(pub PrivacyView);

/// The dots now, for the dock's page when it loads.
#[tauri::command]
#[specta::specta]
fn privacy_view() -> PrivacyView {
    #[cfg(windows)]
    return crate::privacy::view().into();
    #[cfg(not(windows))]
    PrivacyView::default()
}

/// The pointer rested on the dots: "In use now" beside `anchor`, the tile
/// in the dock window. `hide_tooltip` takes it away.
#[tauri::command]
#[specta::specta]
fn show_privacy_flyout(anchor: PxRect) {
    #[cfg(windows)]
    crate::flyout::show_in_use(PrivacyView::from(crate::privacy::view()).rows, anchor);
    #[cfg(not(windows))]
    let _ = anchor;
}

/// Whether the tray has the "Windows taskbar" tile: where the dock can't
/// show other apps' tray icons (Windows 10), the pointer on it holds the
/// Windows taskbar up (`crate::windows_tray`).
#[tauri::command]
#[specta::specta]
fn windows_tray_needed() -> bool {
    #[cfg(windows)]
    return crate::windows_tray::needed();
    #[cfg(not(windows))]
    false
}

/// The pointer came onto the "Windows taskbar" tile (`on`) or left it.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn windows_tray_pointer(app: AppHandle, on: bool) {
    #[cfg(windows)]
    crate::windows_tray::pointer(&app, on);
    #[cfg(not(windows))]
    let _ = (app, on);
}

/// Enter (`keyboard`) or a tap or click on the "Windows taskbar" tile: the
/// taskbar comes up for three seconds, or for as long as the pointer or
/// the keyboard is there after that.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn windows_tray_open(app: AppHandle, keyboard: bool) {
    #[cfg(windows)]
    crate::windows_tray::open(&app, keyboard);
    #[cfg(not(windows))]
    let _ = (app, keyboard);
}

/// A click on the dots: Windows' own privacy settings.
#[tauri::command]
#[specta::specta]
fn privacy_open_settings() {
    #[cfg(windows)]
    crate::privacy::open_settings();
}

/// One installed keyboard layout (`kaleo_core::language::Layout`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LanguageLayout {
    pub id: u32,
    /// "ENG".
    pub short: String,
    /// "US", or empty.
    pub region: String,
    /// "EN".
    pub badge: String,
    /// "English (United States)".
    pub name: String,
    /// "US keyboard".
    pub keyboard: String,
}

/// The installed layouts, in Windows' order, and the one the app in front
/// types in. With one layout the tray has no language tile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LanguageView {
    pub layouts: Vec<LanguageLayout>,
    pub active: Option<u32>,
}

#[cfg(windows)]
impl From<kaleo_core::language::View> for LanguageView {
    fn from(view: kaleo_core::language::View) -> Self {
        Self {
            layouts: view
                .layouts
                .into_iter()
                .map(|layout| LanguageLayout {
                    id: layout.id,
                    short: layout.short,
                    region: layout.region,
                    badge: layout.badge,
                    name: layout.name,
                    keyboard: layout.keyboard,
                })
                .collect(),
            active: view.active,
        }
    }
}

/// The input language or the installed layouts changed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct LanguageChanged(pub LanguageView);

/// The layouts now, for a page that loads.
#[tauri::command]
#[specta::specta]
fn language_view() -> LanguageView {
    #[cfg(windows)]
    return crate::language::view().into();
    #[cfg(not(windows))]
    LanguageView::default()
}

/// A layout was picked in the list: the app in front is asked to type in
/// it, as Win + Space does. Only a layout Windows lists is asked for.
#[tauri::command]
#[specta::specta]
fn language_switch(id: u32) {
    #[cfg(windows)]
    crate::language::switch(id);
    #[cfg(not(windows))]
    let _ = id;
}

/// "Language settings" in the list: Windows' own page.
#[tauri::command]
#[specta::specta]
fn language_open_settings() {
    #[cfg(windows)]
    crate::language::open_settings();
}

/// A click on the language tile (or Enter on it): the list of layouts
/// opens above it (`anchor`, in the dock window), or closes if it is open.
#[tauri::command]
#[specta::specta]
fn open_language(anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Language, anchor, keyboard, true);
    #[cfg(not(windows))]
    let _ = (anchor, keyboard);
}

/// How a popup draws its glass: the tone picked from what is behind it, and
/// the guard its texts need there to keep 4.5:1 (`kaleo_core::glass::popup_look`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GlassLook {
    pub dark: bool,
    /// As [`WidgetLook`] has it.
    pub guard: u8,
    /// How strong the patch right behind its texts is, in percent
    /// (`kaleo_core::glass::TextLook::help`); 0 is none. Optional both
    /// ways: a page that echoes a look without it means none, and is not
    /// refused (a refused `panelDrawn` left every panel a second late).
    #[serde(default)]
    #[specta(optional)]
    pub help: u8,
}

/// `seq` changes with everything shown; the UI answers `flyout_drawn` with
/// its size once it has laid it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FlyoutView {
    pub seq: u32,
    pub content: FlyoutContent,
    pub look: GlassLook,
}

/// The flyout changed, or went (`None`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct FlyoutChanged(pub Option<FlyoutView>);

/// A window in Kaleo's Alt+Tab switcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SwitcherItem {
    /// The window's handle, as text.
    pub id: String,
    pub title: String,
    /// Its app's name.
    pub app: String,
    /// Its app's icon, as a data URL; `None` while it loads.
    pub icon: Option<String>,
    /// Windows draws the window's live picture in the box left for it.
    /// Otherwise (it is minimised, and Windows has none) the box holds the
    /// icon, large.
    pub picture: bool,
    /// That box, in DIP, in the window's own shape.
    pub width: u32,
    pub height: u32,
}

/// A row of the switcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SwitcherRow {
    /// Where its first window is among those the filter lets through.
    pub from: u32,
    pub windows: Vec<SwitcherItem>,
}

/// The box the switcher's UI left for the picture of window `id`, in DIP
/// from the card's top left corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SwitcherBox {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What Kaleo's Alt+Tab switcher shows. `seq` changes with everything
/// shown; the UI answers `switcher_drawn` with its size once laid out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SwitcherView {
    pub seq: u32,
    /// The rows in view, of the windows the filter lets through, most recent
    /// first (`kaleo_core::switcher_rows`).
    pub rows: Vec<SwitcherRow>,
    /// How many windows the filter lets through.
    pub count: u32,
    /// Where the selection is among them.
    pub selected: u32,
    /// The pointer chose it: it moved, and no key has since.
    pub pointed: bool,
    /// What was typed while Alt is held.
    pub filter: String,
    /// How many windows are open, filtered or not.
    pub total: u32,
    /// The card's width, in DIP.
    pub width: u32,
    /// The pictures' height: one that is lower stands in the middle of it.
    pub picture: u32,
    pub look: GlassLook,
}

/// The switcher changed, or went (`None`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SwitcherChanged(pub Option<SwitcherView>);

/// The switcher's UI laid `seq` out at `width` x `height` (DIP), with these
/// boxes for the windows' pictures, `page_ms` after it heard of it.
#[tauri::command]
#[specta::specta]
fn switcher_drawn(seq: u32, width: f64, height: f64, boxes: Vec<SwitcherBox>, page_ms: u32) {
    #[cfg(windows)]
    crate::switcher::drawn(seq, width, height, boxes, page_ms);
    #[cfg(not(windows))]
    let _ = (seq, width, height, boxes, page_ms);
}

/// The pointer moved on the switcher's card of window `id`, or pressed it
/// (`down`). The core chooses it once the pointer has really moved.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn point_switcher(id: String, down: bool) {
    #[cfg(windows)]
    crate::switcher::point(&id, down);
    #[cfg(not(windows))]
    let _ = (id, down);
}

/// The switcher's card of window `id` was clicked: it comes forward.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn choose_in_switcher(id: String) {
    #[cfg(windows)]
    crate::switcher::press(&id);
    #[cfg(not(windows))]
    let _ = id;
}

/// The close button on the switcher's card of window `id`. The switcher
/// stays open.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn close_in_switcher(id: String) {
    #[cfg(windows)]
    crate::switcher::close_window(&id);
    #[cfg(not(windows))]
    let _ = id;
}

/// The switcher on screen now, for a UI that (re)loads.
#[tauri::command]
#[specta::specta]
fn get_switcher() -> Option<SwitcherView> {
    #[cfg(windows)]
    return crate::switcher::current();
    #[cfg(not(windows))]
    None
}

/// The pointer rested 400 ms on an app and no previews opened: its tooltip
/// shows beside `anchor`, its slot in the dock window. Not while a menu or
/// previews are open.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn show_tooltip(key: String, anchor: PxRect) {
    #[cfg(windows)]
    crate::flyout::show_tooltip(key, anchor);
    #[cfg(not(windows))]
    let _ = (key, anchor);
}

/// The pointer rested 400 ms on the battery or sound tile: its two lines
/// show beside `anchor`, the tile in the dock window. The other tiles have
/// none (their hover is the Control Center's).
#[tauri::command]
#[specta::specta]
fn show_tile_tooltip(tile: TrayTile, anchor: PxRect) {
    #[cfg(windows)]
    crate::tray::tooltip(tile, anchor);
    #[cfg(not(windows))]
    let _ = (tile, anchor);
}

/// The pointer left the app, or pressed: the tooltip goes.
#[tauri::command]
#[specta::specta]
fn hide_tooltip() {
    #[cfg(windows)]
    crate::flyout::hide_tooltip();
}

/// An app being dragged is off the dock (the pointer moved there): its
/// tile follows the pointer. `None`: back on the dock.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn drag_outside(key: Option<String>) {
    #[cfg(windows)]
    crate::flyout::drag_outside(key);
    #[cfg(not(windows))]
    let _ = key;
}

/// The flyout's UI laid `seq` out at `width` x `height` (DIP).
#[tauri::command]
#[specta::specta]
fn flyout_drawn(seq: u32, width: f64, height: f64) {
    #[cfg(windows)]
    crate::flyout::drawn(seq, width, height);
    #[cfg(not(windows))]
    let _ = (seq, width, height);
}

/// The tooltip on screen now, for a UI that (re)loads.
#[tauri::command]
#[specta::specta]
fn get_flyout() -> Option<FlyoutView> {
    #[cfg(windows)]
    return crate::flyout::current();
    #[cfg(not(windows))]
    None
}

/// Esc in the dock: the keyboard goes back to the window that had it
/// before the dock's shortcut.
#[tauri::command]
#[specta::specta]
fn return_keyboard() {
    #[cfg(windows)]
    crate::apps::return_keyboard();
}

/// F6 where the keyboard is (`from`), or Shift+F6 (`back`): it goes on to
/// the next of the dock, the Island and the widgets that can be seen.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn keys_on(app: tauri::AppHandle, from: KeysPlace, back: bool) {
    #[cfg(windows)]
    crate::shortcut::keys_on(&app, from.into(), back);
    #[cfg(not(windows))]
    let _ = (app, from, back);
}

/// Opens an app's menu beside its slot (`anchor`), from a right-click or
/// the keyboard. `windowMenu` (Shift held) opens the window menu instead.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn open_app_menu(key: String, anchor: PxRect, keyboard: bool, window_menu: bool) {
    #[cfg(windows)]
    off_ipc_callback(move || crate::apps::open_menu(&key, anchor, keyboard, window_menu));
    #[cfg(not(windows))]
    let _ = (key, anchor, keyboard, window_menu);
}

/// The "More apps" button (or Enter on it): a menu of `keys`, the apps
/// without room in the dock, opens beside `anchor`, its slot in the dock
/// window; or closes if it is open.
#[tauri::command]
#[specta::specta]
fn open_more_apps(keys: Vec<String>, anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::apps::open_more(keys, anchor, keyboard);
    #[cfg(not(windows))]
    let _ = (keys, anchor, keyboard);
}

/// What the dock has no room for, whenever it changes: `apps`, behind "More
/// apps", whose list follows while it is open, and `icons`, other apps'
/// tray icons, behind the arrow that opens Hidden icons.
#[tauri::command]
#[specta::specta]
fn report_behind(apps: Vec<String>, icons: Vec<u32>) {
    #[cfg(windows)]
    {
        crate::apps::set_behind(apps);
        crate::tray_icons::set_behind(icons);
    }
    #[cfg(not(windows))]
    let _ = (apps, icons);
}

/// A pinned widget the dock has no room for, as its row in the list behind
/// the "+3" tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HiddenWidget {
    pub id: u32,
    pub name: String,
    /// Its tile's icon, by its name in the design.
    pub icon: String,
    /// What its tile says; empty when it says nothing.
    pub value: String,
    /// A press on its tile does something.
    pub opens: bool,
}

/// What was chosen in that list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HiddenWidgetChoice {
    pub id: u32,
    /// The widget's own menu, not the widget.
    pub menu: bool,
}

/// The "+3" tile (or Enter on it): a menu of `widgets`, the pinned ones
/// without room in the dock, opens beside `anchor`, the tile in the dock
/// window; or closes if it is open. Answers once it has closed.
#[tauri::command]
#[specta::specta]
async fn open_more_widgets(
    widgets: Vec<HiddenWidget>,
    anchor: PxRect,
    keyboard: bool,
) -> Option<HiddenWidgetChoice> {
    #[cfg(windows)]
    {
        let (tell, told) = tokio::sync::oneshot::channel();
        menu::open_more_widgets(widgets, anchor, keyboard, move |choice| {
            let _ = tell.send(choice);
        });
        // Another menu in its place never answers: nothing was chosen.
        told.await.ok().flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = (widgets, anchor, keyboard);
        None
    }
}

/// The widgets without room, or what they say, changed while their list is
/// open: it follows.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn report_more_widgets(widgets: Vec<HiddenWidget>) {
    #[cfg(windows)]
    menu::refresh_more_widgets(widgets);
    #[cfg(not(windows))]
    let _ = widgets;
}

/// A 16 px icon in a menu row (Kitset, design/kitset). `Check` marks a
/// setting row that is on. A jump list item gets `Document`, `Folder` or
/// `Web` by what it opens; a task gets `Desktop`, or `Private` for one
/// that opens a private window; End task gets `EndTask` (Figma 826:35045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MenuIcon {
    None,
    Document,
    Folder,
    Web,
    Private,
    Desktop,
    Pin,
    PinOff,
    Dismiss,
    EndTask,
    Check,
}

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuItem {
    pub id: u32,
    pub label: String,
    pub icon: MenuIcon,
    /// A key hint at the row's end ("Alt+F4").
    pub hint: Option<String>,
}

/// A part of a menu; parts are separated by dividers. Scrolling parts
/// that follow one another (an app's file groups: Pinned, Recent and its
/// own) share one area with no divider between them, which scrolls when
/// the menu is taller than the room it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuSection {
    pub heading: Option<String>,
    pub items: Vec<MenuItem>,
    pub scrolls: bool,
}

/// What a row of the "More apps" menu shows of its app, as its slot in the
/// dock would.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuApp {
    /// Its row's item.
    pub id: u32,
    /// Its icon, as a `data:image/png` URL, once Windows gave one.
    pub icon: Option<String>,
    pub running: bool,
    pub active: bool,
    pub attention: bool,
    /// What a right-click on the row chooses: the app's own menu.
    pub menu: u32,
}

/// What a row of the "More widgets" menu shows of its widget, as its tile
/// would.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuWidget {
    /// Its row's item.
    pub id: u32,
    pub icon: String,
    pub value: String,
    /// A press on the row does something, as on its tile.
    pub opens: bool,
    /// What a right-click on the row chooses: the widget's own menu.
    pub menu: u32,
}

/// The menu on screen. `seq` changes with every menu; the UI answers
/// `menu_drawn(seq)` once it has painted it in a window of this size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MenuView {
    pub seq: u32,
    /// The window's size, in physical pixels. The page has the window of
    /// the popup before until `WebView2` has heard of this one.
    pub width: u32,
    pub height: u32,
    pub sections: Vec<MenuSection>,
    /// The apps of "More apps", by row; empty in every other menu.
    pub apps: Vec<MenuApp>,
    /// The widgets of "More widgets", by row; empty in every other menu.
    pub widgets: Vec<MenuWidget>,
    /// Opened from the keyboard: focus starts on the first row.
    pub keyboard: bool,
    pub look: GlassLook,
}

/// The kinds, named once: the UI's enum and its `From` the core's.
macro_rules! widget_kinds {
    ($($kind:ident),* $(,)?) => {
        /// A widget kind, as the UI sees it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
        #[serde(rename_all = "camelCase")]
        pub enum WidgetKind {
            $($kind,)*
        }

        impl From<kaleo_core::widgets::WidgetKind> for WidgetKind {
            fn from(kind: kaleo_core::widgets::WidgetKind) -> Self {
                match kind {
                    $(kaleo_core::widgets::WidgetKind::$kind => Self::$kind,)*
                }
            }
        }
    };
}

widget_kinds! {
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
    FileShelf,
}

/// A widget size: S 164 x 164, M 344 x 164, L 344 x 344 (DIP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum WidgetSize {
    S,
    M,
    L,
}

impl From<WidgetSize> for kaleo_core::widgets::WidgetSize {
    fn from(size: WidgetSize) -> Self {
        match size {
            WidgetSize::S => Self::S,
            WidgetSize::M => Self::M,
            WidgetSize::L => Self::L,
        }
    }
}

impl From<kaleo_core::widgets::WidgetSize> for WidgetSize {
    fn from(size: kaleo_core::widgets::WidgetSize) -> Self {
        match size {
            kaleo_core::widgets::WidgetSize::S => Self::S,
            kaleo_core::widgets::WidgetSize::M => Self::M,
            kaleo_core::widgets::WidgetSize::L => Self::L,
        }
    }
}

/// One widget on the desktop, at DIP from the work area's top-left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WidgetView {
    pub id: u32,
    pub kind: WidgetKind,
    pub size: WidgetSize,
    pub x: i32,
    pub y: i32,
    /// Where it can't be read as the desk is. Without one it is as the desk.
    #[specta(optional)]
    pub look: Option<WidgetLook>,
}

/// How a widget is drawn where the wallpaper behind it calls for more than
/// the desk's tone on plain glass (`kaleo_core::glass::TextLook`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WidgetLook {
    pub dark: bool,
    /// How much of glass/guard's colour lies over the wallpaper, in percent;
    /// 0 is the style's own fill.
    pub guard: u8,
    /// How strong the patch right behind its texts is, in percent
    /// (`kaleo_core::glass::TextLook::help`); 0 is none.
    #[specta(optional)]
    pub help: u8,
    /// A desktop icon's name lies behind a text of it, and is covered there
    /// (`kaleo_core::glass::names`).
    #[specta(optional)]
    pub backed: bool,
    /// The icons' pictures and names behind it, as `alone`: a block of its
    /// texts none of these lies behind has no cover (KD-576). Empty with
    /// `backed`: not known, so each has one.
    #[specta(optional)]
    pub over: Vec<[i32; 4]>,
    /// Its lines that read without that patch and get none: left, top, right
    /// and bottom of each in the widget's own DIP. A line that isn't here,
    /// or isn't known, has the patch.
    #[specta(optional)]
    pub alone: Vec<[i32; 4]>,
    /// Its faint words are in the full ink, with no more glass behind them
    /// (`kaleo_core::glass::Desk::in_full_ink`).
    #[specta(optional)]
    pub inked: bool,
}

/// How the user's regional format counts the calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CalendarView {
    /// The regional format, for `Intl` ("en-GB-u-ca-gregory").
    pub locale: String,
    /// 0 is Monday, 6 is Sunday.
    pub first_day: u8,
    /// Week 1 holds 1 January (0), is the first full week (1) or the first
    /// with four days (2).
    pub first_week: u8,
    /// The regional format writes the time with AM and PM.
    pub hour12: bool,
}

/// The desktop's widgets, back to front, and the calendar they count with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WidgetsView {
    pub items: Vec<WidgetView>,
    pub calendar: CalendarView,
    /// Widgets pinned to the dock, by id, left to right.
    pub dock: Vec<u32>,
    /// Saved widgets this build doesn't draw, by id: what they keep stays.
    pub held: Vec<u32>,
    /// Widgets waiting for room on the desktop, the longest waiting first:
    /// not in `items`. They keep their dock tile, what they do and what they
    /// chose.
    pub waiting: Vec<WaitingWidget>,
    /// Widgets put away with the Desktop or another Scene, and those that
    /// are only in the dock: what they keep stays, and those that ring or
    /// remind still do.
    pub away: Vec<WaitingWidget>,
    /// Widgets that were only in the dock and were taken out of it. They do
    /// nothing, but what they keep stays: the next one of their kind has
    /// their number again.
    pub taken_out: Vec<TakenOutWidget>,
    /// What a widget that isn't here kept can go. `false` when the user may
    /// have widgets this run doesn't know of: their settings couldn't be read.
    pub forget: bool,
}

impl WidgetsView {
    /// What `layout` has on screen, with what is `away`, put away with the
    /// Desktop or another Scene or just taken out of the dock, each widget as the desk is. `all_known` is whether it is all the
    /// user has ([`kaleo_core::settings::LoadOutcome::unseen`] is 0).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn new(
        layout: &kaleo_core::widgets::WidgetLayout,
        away: &[kaleo_core::widgets::PlacedWidget],
        taken_out: &[kaleo_core::widgets::TakenOut],
        calendar: CalendarView,
        all_known: bool,
    ) -> Self {
        let shown = layout.shown();
        Self {
            items: shown
                .items
                .iter()
                .map(|item| WidgetView {
                    id: item.id,
                    kind: item.kind.into(),
                    size: item.size.into(),
                    x: item.x,
                    y: item.y,
                    look: None,
                })
                .collect(),
            calendar,
            dock: shown.dock,
            held: layout
                .held()
                .into_iter()
                .chain(
                    away.iter()
                        .filter(|item| !item.kind.offered())
                        .map(|item| item.id),
                )
                .collect(),
            away: layout
                .only_docked()
                .iter()
                .chain(away.iter().filter(|item| item.kind.offered()))
                .map(unplaced)
                .collect(),
            waiting: layout.waiting_items().iter().map(unplaced).collect(),
            // Edit dock's Undo may have it back: until then it goes on.
            taken_out: taken_out
                .iter()
                .filter(|one| !away.iter().any(|item| item.id == one.id))
                .map(|one| TakenOutWidget {
                    id: one.id,
                    kind: one.kind.into(),
                })
                .collect(),
            forget: all_known,
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn unplaced(item: &kaleo_core::widgets::PlacedWidget) -> WaitingWidget {
    WaitingWidget {
        id: item.id,
        kind: item.kind.into(),
        size: item.size.into(),
    }
}

/// A widget no place on the desktop is free for. It comes back by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WaitingWidget {
    pub id: u32,
    pub kind: WidgetKind,
    pub size: WidgetSize,
}

/// A widget that was only in the dock and was taken out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TakenOutWidget {
    pub id: u32,
    pub kind: WidgetKind,
}

/// What became of a waiting widget the user asked to place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlaceWaiting {
    Placed,
    /// Nothing is free at that size. These smaller ones would fit now, the
    /// largest first; asking again with one of them places it.
    NoRoom {
        smaller: Vec<WidgetSize>,
    },
    /// It isn't waiting any more, this build holds it back, or the size is
    /// larger than its own.
    Refused,
}

impl From<kaleo_core::widgets::Placing> for PlaceWaiting {
    fn from(placing: kaleo_core::widgets::Placing) -> Self {
        use kaleo_core::widgets::Placing;
        match placing {
            Placing::Placed => Self::Placed,
            Placing::NoRoom { smaller } => Self::NoRoom {
                smaller: smaller.into_iter().map(Into::into).collect(),
            },
            Placing::Refused => Self::Refused,
        }
    }
}

/// The desktop's widgets changed (one added, moved, resized or removed),
/// or the regional format did.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WidgetsChanged(pub WidgetsView);

#[tauri::command]
#[specta::specta]
fn get_widgets() -> Option<WidgetsView> {
    #[cfg(windows)]
    {
        crate::widgets::view()
    }
    #[cfg(not(windows))]
    None
}

/// Places a widget that waits for room, at the free place nearest to where
/// it was: at its own size, or at a smaller one the user chose.
#[tauri::command]
#[specta::specta]
fn place_waiting(id: u32, size: WidgetSize) -> PlaceWaiting {
    #[cfg(windows)]
    {
        crate::widgets::place_waiting(id, size.into()).into()
    }
    #[cfg(not(windows))]
    {
        let _ = (id, size);
        PlaceWaiting::Refused
    }
}

/// The Island's page has a live state drawn (`true`) or has finished
/// closing (`false`): its window shows or hides.
#[tauri::command]
#[specta::specta]
fn island_live(live: bool) {
    #[cfg(windows)]
    crate::island::live(live);
    #[cfg(not(windows))]
    let _ = live;
}

/// The toast's look changed: the tone of what is behind it on screen
/// (other programs' windows, not the wallpaper the dock reads), and
/// whether that patch is mixed enough to need the guard fill. The page
/// draws it and answers `toast_look_drawn`; a show waits for that.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct ToastLook(pub GlassLook);

/// The look the toast's page was last told, for the page once it listens:
/// one told before that never reached it, and the same one isn't told twice
/// (KD-571). `None`: none yet, the first is still to come.
#[tauri::command]
#[specta::specta]
fn toast_look() -> Option<GlassLook> {
    #[cfg(windows)]
    {
        crate::notifications::look()
    }
    #[cfg(not(windows))]
    None
}

/// The toast's page has drawn with the look it was last told
/// (`ToastLook`): its window may show.
#[tauri::command]
#[specta::specta]
fn toast_look_drawn() {
    #[cfg(windows)]
    crate::notifications::look_drawn();
}

/// What the app knows of the Island's place now ([`IslandWay`]), for the
/// page as it starts.
#[tauri::command]
#[specta::specta]
fn island_way() -> IslandWay {
    #[cfg(windows)]
    {
        crate::island_aside::way()
    }
    #[cfg(not(windows))]
    IslandWay {
        mode: IslandChoice::Always,
        covered: None,
        called: false,
    }
}

/// The Island's page has something lasting that is live (a song, a timer,
/// an event, Do Not Disturb), shown or not, or nothing any more. Only
/// while it has is anyone watching for windows under the Island (KD-419).
#[tauri::command]
#[specta::specta]
fn island_waits(waits: bool) {
    #[cfg(windows)]
    crate::island_aside::waits(waits);
    #[cfg(not(windows))]
    let _ = waits;
}

/// The moment the Island's page asked to be told of has come
/// (`island_wake_at`): it looks again which of its states show.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct IslandTurn;

/// The Island's page asks to be told when `at_ms` (ms since 1970) has
/// come, in place of any moment asked for before; `None`: no moment any
/// more. The app keeps the time, not the page: a hidden page's own timers
/// are woken as rarely as once a minute, and a timer's last 10 s would
/// come late or not at all (KD-419).
#[tauri::command]
#[specta::specta]
fn island_wake_at(at_ms: Option<f64>) {
    #[cfg(windows)]
    crate::island_aside::wake_at(at_ms);
    #[cfg(not(windows))]
    let _ = at_ms;
}

/// The look the Island's page was last told, for the page once it listens
/// ([`toast_look`]).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value, clippy::unused_async)] // Tauri passes command arguments by value.
async fn island_look<R: Runtime>(app: AppHandle<R>) -> Option<IslandGlass> {
    #[cfg(windows)]
    {
        #[cfg(feature = "bench")]
        if !crate::bench::island_hears_again().await {
            return None;
        }
        let (answer, look) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let _ = answer.send(crate::island::look());
        })
        .ok()?;
        look.await.ok().flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        None
    }
}

/// The Island's page has drawn with the look it was last told
/// (`IslandLook`): its window may show.
#[tauri::command]
#[specta::specta]
fn island_look_drawn() {
    #[cfg(windows)]
    crate::island::look_drawn();
}

/// The Island's page says on which parts of its window the pointer may
/// be taken (none while nothing shows): what it draws of its surface now
/// and will still draw once it has settled. The sensor takes the pointer
/// only there; everywhere else a click reaches what is under it.
/// `resting`: the surface is drawn where it rests, not on its way.
#[tauri::command]
#[specta::specta]
fn island_hit(parts: Vec<PxRect>, resting: bool) {
    #[cfg(windows)]
    crate::island::hit(
        parts
            .into_iter()
            .map(|part| kaleo_core::island::Part {
                x: part.x,
                y: part.y,
                width: part.width,
                height: part.height,
            })
            .collect(),
        resting,
    );
    #[cfg(not(windows))]
    drop((parts, resting));
}

/// One of Kaleo's own notifications, as its toast shows it.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ToastNote {
    pub id: u32,
    pub source: ToastSource,
    pub title: String,
    pub body: String,
    /// When it was posted (for an alarm: when it was set for), ms since 1970.
    pub at_ms: f64,
    pub actions: Vec<ToastAction>,
    /// Its toast has no time of its own and no close (an alarm that
    /// rings, alarms that were missed).
    pub stays: bool,
    /// Alarms that were missed, for the page to list with their times.
    pub rows: Vec<ToastRow>,
    /// The user's regional format, for `Intl`, as the clock tile has it.
    pub locale: String,
    pub hour12: bool,
    /// A second question in the same toast, under a hairline. Left out of
    /// every other toast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub more: Option<ToastPart>,
    /// The Scene it is about, whose icon it shows. Left out of every other
    /// toast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub scene: Option<crate::scenes::SceneName>,
}

/// The second part of a toast that asks two things: its own title, line
/// and buttons.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ToastPart {
    pub title: String,
    pub body: String,
    pub actions: Vec<ToastAction>,
}

/// One alarm in a "missed" toast.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ToastRow {
    /// What it is called; may be empty.
    pub label: String,
    /// When it was set for, ms since 1970.
    pub at_ms: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ToastSource {
    Timer,
    Focus,
    Shelf,
    Moment,
    Trial,
    Alarm,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ToastAction {
    pub label: String,
    pub id: String,
}

#[cfg(windows)]
impl From<kaleo_core::notifications::Note> for ToastNote {
    fn from(note: kaleo_core::notifications::Note) -> Self {
        use kaleo_core::notifications::Source;
        #[cfg(windows)]
        let (locale, hour12) = {
            let clock = kaleo_core::win::clock::format();
            (clock.page_locale(), clock.hour12)
        };
        #[cfg(not(windows))]
        let (locale, hour12) = ("en-GB".to_owned(), false);
        Self {
            locale,
            hour12,
            // Kaleo's own count since the dock started: it fits.
            id: u32::try_from(note.id).unwrap_or(u32::MAX),
            source: match note.source {
                Source::Timer => ToastSource::Timer,
                Source::Focus => ToastSource::Focus,
                Source::Shelf => ToastSource::Shelf,
                Source::Moment => ToastSource::Moment,
                Source::Trial => ToastSource::Trial,
                Source::Alarm => ToastSource::Alarm,
            },
            title: note.title,
            body: note.body,
            #[allow(clippy::cast_precision_loss, reason = "a date in ms is far below 2^53")]
            at_ms: note.at_ms as f64,
            actions: note
                .actions
                .into_iter()
                .map(|action| ToastAction {
                    label: action.label,
                    id: action.id,
                })
                .collect(),
            stays: note.stays,
            rows: note
                .rows
                .into_iter()
                .map(|row| ToastRow {
                    label: row.label,
                    #[allow(
                        clippy::cast_precision_loss,
                        reason = "a date in ms is far below 2^53"
                    )]
                    at_ms: row.at_ms as f64,
                })
                .collect(),
            more: note.more.map(|part| ToastPart {
                title: part.title,
                body: part.body,
                actions: part
                    .actions
                    .into_iter()
                    .map(|action| ToastAction {
                        label: action.label,
                        id: action.id,
                    })
                    .collect(),
            }),
            scene: note.scene.map(Into::into),
        }
    }
}

/// The toast to show in the toast's window, or none.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct NotificationToast(pub Option<ToastNote>);

/// Which notification a line of the Notifications widget is: one of
/// Kaleo's or one of Windows'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "from", content = "id")]
pub enum NotificationKey {
    Kaleo(u32),
    Windows(u32),
}

/// Whether Windows lets Kaleo read its notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum NotificationAccess {
    Allowed,
    Denied,
}

/// One line of the Notifications widget (`kaleo_core::notifications::WidgetRow`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsRow {
    pub key: NotificationKey,
    /// The app's name, or a Kaleo source's.
    pub app: String,
    /// One of Kaleo's sources, or none for a Windows app.
    pub source: Option<ToastSource>,
    /// What the app's own icon is read by; empty when it has none.
    pub app_id: String,
    pub title: String,
    pub body: String,
    /// When it was posted, ms since 1970.
    pub at_ms: f64,
}

/// The Notifications widget (`kaleo_core::notifications::WidgetView`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsView {
    pub access: NotificationAccess,
    pub quiet: bool,
    /// When Do Not Disturb ends by itself, where Kaleo knows.
    pub quiet_until_ms: Option<f64>,
    /// Every notification that waits, newest first.
    pub rows: Vec<NotificationsRow>,
}

#[cfg(windows)]
impl From<kaleo_core::notifications::WidgetView> for NotificationsView {
    #[allow(clippy::cast_precision_loss, reason = "a date in ms is far below 2^53")]
    fn from(view: kaleo_core::notifications::WidgetView) -> Self {
        use kaleo_core::notifications::{Access, ItemKey, Source};
        Self {
            access: match view.access {
                Access::Allowed => NotificationAccess::Allowed,
                Access::Denied => NotificationAccess::Denied,
            },
            quiet: view.quiet,
            quiet_until_ms: view.quiet_until_ms.map(|at| at as f64),
            rows: view
                .rows
                .into_iter()
                .map(|row| NotificationsRow {
                    key: match row.key {
                        // Kaleo's own count since the dock started: it fits.
                        ItemKey::Kaleo(id) => {
                            NotificationKey::Kaleo(u32::try_from(id).unwrap_or(u32::MAX))
                        }
                        ItemKey::Windows(id) => NotificationKey::Windows(id),
                    },
                    app: row.app,
                    source: row.source.map(|source| match source {
                        Source::Timer => ToastSource::Timer,
                        Source::Focus => ToastSource::Focus,
                        Source::Shelf => ToastSource::Shelf,
                        Source::Moment => ToastSource::Moment,
                        Source::Trial => ToastSource::Trial,
                        Source::Alarm => ToastSource::Alarm,
                    }),
                    app_id: row.app_id,
                    title: row.title,
                    body: row.body,
                    at_ms: row.at_ms as f64,
                })
                .collect(),
        }
    }
}

/// What the Notifications widget shows may have changed without a read
/// of the page's own: one of Kaleo's came or went, Do Not Disturb
/// switched, or another face read Windows. The page asks for its view
/// again with `read` false.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct NotificationsChanged;

/// Tells the two pages that can show the widget: the desktop's and the dock's.
#[cfg(windows)]
pub fn notifications_changed(app: &AppHandle) -> tauri::Result<()> {
    NotificationsChanged.emit_to(app, crate::widgets::LABEL)?;
    NotificationsChanged.emit_to(app, crate::dock::LABEL)
}

/// The Notifications widget's view. With `read`, Windows is asked now, and
/// only with the user's notification access on: a face came into sight or
/// Clear all was pressed. Without, the view is what the last read found,
/// with Kaleo's own as they are now. Off the UI thread: Windows can take
/// a moment.
#[tauri::command]
#[specta::specta]
async fn notifications_widget(read: bool) -> Option<NotificationsView> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || crate::notifications::widget(read))
        .await
        .ok()
        .flatten()
        .map(Into::into);
    #[cfg(not(windows))]
    {
        let _ = read;
        None
    }
}

/// Clear all on the Notifications widget: clears the notifications the
/// widget held when it was pressed, Windows' from Windows' own list too,
/// and nothing that came since. Off the UI thread, as the read is.
#[tauri::command]
#[specta::specta]
async fn notifications_clear(keys: Vec<NotificationKey>) {
    #[cfg(windows)]
    {
        use kaleo_core::notifications::ItemKey;
        let keys: Vec<ItemKey> = keys
            .into_iter()
            .map(|key| match key {
                NotificationKey::Kaleo(id) => ItemKey::Kaleo(u64::from(id)),
                NotificationKey::Windows(id) => ItemKey::Windows(id),
            })
            .collect();
        let _ = tauri::async_runtime::spawn_blocking(move || crate::notifications::dismiss(&keys))
            .await;
    }
    #[cfg(not(windows))]
    let _ = keys;
}

/// Windows' own Settings page for notification access. Kaleo never flips
/// the switch.
#[tauri::command]
#[specta::specta]
fn notifications_open_access() {
    #[cfg(windows)]
    crate::notifications::open_access();
}

/// The bell on the tray (Figma "Tray notifications" 463:27308): nothing
/// new, so many of Kaleo's own since the list was last open, or Do Not
/// Disturb on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BellState {
    None,
    Unread(u32),
    DoNotDisturb,
}

#[cfg(windows)]
impl From<kaleo_core::notifications::Bell> for BellState {
    fn from(bell: kaleo_core::notifications::Bell) -> Self {
        use kaleo_core::notifications::Bell;
        match bell {
            Bell::None => Self::None,
            Bell::Unread(count) => Self::Unread(count),
            Bell::DoNotDisturb => Self::DoNotDisturb,
        }
    }
}

/// The bell changed: one of Kaleo's own came or went, the list was
/// opened, or Do Not Disturb switched. The tray's tile shows it, and an
/// open list asks for its view again with `read` false.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct NotificationBell(pub BellState);

/// One line of the bell's list (`kaleo_core::notifications::Item`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsItem {
    pub key: NotificationKey,
    pub title: String,
    pub body: String,
    /// "now", "2 min", "1h", "3d".
    pub age: String,
}

/// An app's notifications in the bell's list, newest first.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsGroup {
    /// The app's name, or a Kaleo source's.
    pub app: String,
    /// One of Kaleo's sources, or none for a Windows app.
    pub source: Option<ToastSource>,
    pub items: Vec<NotificationsItem>,
}

/// The bell's list (`kaleo_core::notifications::ListView`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsList {
    /// Counts the answers in the order they were made: a page keeps the
    /// one with the highest count, whichever order they reach it in.
    pub made: u32,
    /// Whether Windows lets Kaleo read its notifications. None until
    /// Windows has answered the list's first read: nothing is said about
    /// access then, on or off.
    pub access: Option<NotificationAccess>,
    pub quiet: bool,
    pub groups: Vec<NotificationsGroup>,
}

#[cfg(windows)]
impl From<crate::notifications::Listed> for NotificationsList {
    fn from(listed: crate::notifications::Listed) -> Self {
        use kaleo_core::notifications::{Access, ItemKey, Source};
        let crate::notifications::Listed { made, view } = listed;
        Self {
            made,
            access: view.access.map(|access| match access {
                Access::Allowed => NotificationAccess::Allowed,
                Access::Denied => NotificationAccess::Denied,
            }),
            quiet: view.quiet,
            groups: view
                .groups
                .into_iter()
                .map(|group| NotificationsGroup {
                    app: group.app,
                    source: group.source.map(|source| match source {
                        Source::Timer => ToastSource::Timer,
                        Source::Focus => ToastSource::Focus,
                        Source::Shelf => ToastSource::Shelf,
                        Source::Moment => ToastSource::Moment,
                        Source::Trial => ToastSource::Trial,
                        Source::Alarm => ToastSource::Alarm,
                    }),
                    items: group
                        .items
                        .into_iter()
                        .map(|item| NotificationsItem {
                            key: match item.key {
                                // Kaleo's own count since the dock started: it fits.
                                ItemKey::Kaleo(id) => {
                                    NotificationKey::Kaleo(u32::try_from(id).unwrap_or(u32::MAX))
                                }
                                ItemKey::Windows(id) => NotificationKey::Windows(id),
                            },
                            title: item.title,
                            body: item.body,
                            age: item.age,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// The bell's state now, for the tray's tile when its page loads.
#[tauri::command]
#[specta::specta]
fn notifications_bell() -> BellState {
    #[cfg(windows)]
    return crate::notifications::bell().into();
    #[cfg(not(windows))]
    BellState::None
}

/// The bell's list. With `read`, Windows is asked now, and only with the
/// user's notification access on: the list was opened, or the user closed
/// a group or pressed Clear all in it. Without, the list is what that
/// read found, with Kaleo's own as they are now. Off the UI thread:
/// Windows can take a moment.
#[tauri::command]
#[specta::specta]
async fn notifications_list(read: bool) -> Option<NotificationsList> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || crate::notifications::list(read))
        .await
        .ok()
        .map(Into::into);
    #[cfg(not(windows))]
    {
        let _ = read;
        None
    }
}

/// The bell's list was closed: what Windows held when it opened is dropped.
#[tauri::command]
#[specta::specta]
fn notifications_list_closed() {
    #[cfg(windows)]
    crate::notifications::list_closed();
}

/// Clear all in the bell's list: Kaleo's own and, with access, Windows'
/// too, as Windows' own notification centre does. Off the UI thread.
#[tauri::command]
#[specta::specta]
async fn notifications_clear_all() {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(crate::notifications::clear_all).await;
}

/// Windows' notification settings.
#[tauri::command]
#[specta::specta]
fn notifications_open_settings() {
    #[cfg(windows)]
    crate::notifications::open_settings();
}

/// What the pointer did on the toast. Its window never takes the pointer:
/// a sensor cut to the toast does, as for the Island.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct ToastInput(pub IslandInput);

/// What ran out (`kaleo_core::notifications::SessionKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SessionKind {
    Timer,
    Focus,
    Break,
}

/// A timer, a Focus round or a break ran out by itself (not stopped,
/// skipped or reset): Kaleo's toast for it. `key` names the timer
/// ("quick", "focus:4") and `ended_at` when it ran out, ms since 1970;
/// together they name one end, so two pages that tell the same end get
/// one toast. The words are written here, not by the page.
#[tauri::command]
#[specta::specta]
#[allow(
    clippy::needless_pass_by_value,
    reason = "a command takes what the page sends, whole"
)]
fn session_ended(kind: SessionKind, key: String, minutes: u32, ended_at: f64) {
    #[cfg(windows)]
    {
        use kaleo_core::notifications::{Session, SessionKind as Kind};
        // A time that is no time is no end.
        if !(0.0..9e15).contains(&ended_at) {
            return;
        }
        crate::notifications::session_ended(&Session {
            kind: match kind {
                SessionKind::Timer => Kind::Timer,
                SessionKind::Focus => Kind::Focus,
                SessionKind::Break => Kind::Break,
            },
            // A timer's key is short; anything longer is not one.
            key: key.chars().take(40).collect(),
            minutes,
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked above"
            )]
            ended_at_ms: ended_at as u64,
        });
    }
    #[cfg(not(windows))]
    let _ = (kind, key, minutes, ended_at);
}

/// The toast that shows now, for its page when it loads.
#[tauri::command]
#[specta::specta]
fn toast_now() -> Option<ToastNote> {
    #[cfg(windows)]
    return crate::notifications::toast().map(Into::into);
    #[cfg(not(windows))]
    None
}

/// The toast's page says where the toast's box is in its window (none
/// while no toast shows; `resting` with none: nothing is drawn any more).
/// The sensor takes the pointer only there, and the window shows only
/// while there is something drawn.
#[tauri::command]
#[specta::specta]
fn toast_hit(parts: Vec<PxRect>, resting: bool) {
    #[cfg(windows)]
    crate::notifications::hit(
        parts
            .into_iter()
            .map(|part| kaleo_core::island::Part {
                x: part.x,
                y: part.y,
                width: part.width,
                height: part.height,
            })
            .collect(),
        resting,
    );
    #[cfg(not(windows))]
    drop((parts, resting));
}

/// One of the toast's buttons was pressed.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn toast_action(id: u32, action: String) {
    #[cfg(windows)]
    crate::notifications::act(u64::from(id), &action);
    #[cfg(not(windows))]
    let _ = (id, action);
}

/// The toast's time ran out, or it was closed.
#[tauri::command]
#[specta::specta]
fn toast_done() {
    #[cfg(windows)]
    crate::notifications::toast_done();
}

/// The toast's notification is dismissed (its own Dismiss button).
#[tauri::command]
#[specta::specta]
fn toast_dismiss(id: u32) {
    #[cfg(windows)]
    crate::notifications::dismiss(&[kaleo_core::notifications::ItemKey::Kaleo(u64::from(id))]);
    #[cfg(not(windows))]
    let _ = id;
}

/// Esc on the toast while it has the keyboard: the keyboard goes back to
/// the app that had it.
#[tauri::command]
#[specta::specta]
fn toast_leave() {
    #[cfg(windows)]
    crate::notifications::leave();
}

/// The Island's full panel opened (`true`) or closed. Open, the Island
/// takes the keyboard (Esc, the arrow keys, and a click elsewhere closes
/// it); the answer says whether Windows agreed. Closed, the keyboard goes
/// back to the window that had it.
#[tauri::command]
#[specta::specta]
fn island_panel(open: bool) -> bool {
    #[cfg(windows)]
    {
        crate::island::panel(open)
    }
    #[cfg(not(windows))]
    {
        let _ = open;
        false
    }
}

/// The Island's Join: opens a meeting's link in the default browser or
/// app. Only a plain `https://` address is opened.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn island_open_link(link: String) {
    #[cfg(windows)]
    crate::island::open_link(&link);
    #[cfg(not(windows))]
    let _ = link;
}

/// Minutes until the battery is full at the rate it charges now, for the
/// Island's Charging state; `None` while not charging or unknown (the rate
/// reads 0 for a few seconds after plug-in).
#[tauri::command]
#[specta::specta]
fn read_minutes_to_full() -> Option<u32> {
    #[cfg(windows)]
    {
        kaleo_core::win::power::battery()
            .filter(|battery| battery.charging)
            .and(kaleo_core::win::power::minutes_to_full())
    }
    #[cfg(not(windows))]
    None
}

/// A part of a page couldn't be drawn: `what` it was and `why`, for the log.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands their arguments.
fn page_fault(window: tauri::WebviewWindow, what: String, why: String) {
    tracing::warn!(
        window = window.label(),
        what = kaleo_core::fault::part(&what),
        why = kaleo_core::fault::reason(&why),
        "page: a part could not be shown"
    );
}

/// What a widget keeps, as a page saved it, and when, in milliseconds since
/// 1970. The newer of two counts.
#[derive(Debug, Clone, Serialize, Type)]
pub struct SavedWidget {
    pub key: String,
    /// None for one that was taken away.
    pub value: Option<String>,
    pub at: f64,
}

/// What widgets keep that is not on the disk yet: it could not be written,
/// and is tried again.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct UnsavedWidgets {
    pub keys: Vec<String>,
    /// Because the disk is full.
    pub full: bool,
}

impl From<crate::local::saved::Unsaved> for UnsavedWidgets {
    fn from(unsaved: crate::local::saved::Unsaved) -> Self {
        Self {
            keys: unsaved.keys,
            full: unsaved.full,
        }
    }
}

/// What isn't on the disk yet changed. For the widgets' page.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct WidgetsUnsaved(pub UnsavedWidgets);

/// Keeps a copy of what a widget saved in the page's storage, which can't
/// say when the disk is full. No value takes it away.
#[tauri::command]
#[specta::specta]
#[allow(clippy::cast_possible_truncation)] // Milliseconds since 1970.
fn save_widget(app: AppHandle, key: String, value: Option<String>, at: f64) {
    crate::local::saved::put(key, value, at as i64, move |unsaved| {
        if let Err(err) = WidgetsUnsaved(unsaved.into()).emit(&app) {
            tracing::warn!(%err, "saved: could not tell the page");
        }
    });
}

/// The copies, for the dock's page as it starts.
#[tauri::command]
#[specta::specta]
#[allow(clippy::cast_precision_loss)] // Milliseconds since 1970.
async fn saved_widgets() -> Vec<SavedWidget> {
    tauri::async_runtime::spawn_blocking(crate::local::saved::all)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(key, entry)| SavedWidget {
            key,
            value: entry.value,
            at: entry.at as f64,
        })
        .collect()
}

#[tauri::command]
#[specta::specta]
fn unsaved_widgets() -> UnsavedWidgets {
    crate::local::saved::unsaved().into()
}

/// The widgets' page drew `items`: the window can show.
#[tauri::command]
#[specta::specta]
fn widgets_drawn() {
    #[cfg(windows)]
    crate::widgets::drawn();
}

/// A widget dragged to (`x`, `y`), DIP from the work area's top-left.
#[tauri::command]
#[specta::specta]
fn move_widget(id: u32, x: i32, y: i32) {
    #[cfg(windows)]
    crate::widgets::move_widget(id, x, y);
    #[cfg(not(windows))]
    let _ = (id, x, y);
}

/// A widget drag began (`true`) or ended: while it lasts the widget can be
/// drawn anywhere on the desktop.
#[tauri::command]
#[specta::specta]
fn drag_widget(dragging: bool) {
    #[cfg(windows)]
    crate::widgets::set_dragging(dragging);
    #[cfg(not(windows))]
    let _ = dragging;
}

/// One app among those holding the most memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryApp {
    pub name: String,
    /// Its icon, as a `data:image/png` URL.
    pub icon: Option<String>,
    /// Memory only it holds (its private working set), MB.
    pub mb: u32,
}

/// The PC's memory for the Memory widget, in MB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryView {
    /// What is fitted, as the PC's specs give it ("16 GB").
    pub installed_mb: u32,
    /// What Windows can use, a little under what is fitted.
    pub total_mb: u32,
    pub in_use_mb: u32,
    pub cached_mb: u32,
    pub free_mb: u32,
    /// The share in use, 0 to 100.
    pub percent: u8,
    /// The apps holding the most, most first, when asked for.
    pub apps: Vec<MemoryApp>,
}

/// Windows' power mode (Settings, Power).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PowerModeView {
    BestPowerEfficiency,
    Balanced,
    BestPerformance,
}

/// A point on the Battery widget's chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryPoint {
    pub minutes_ago: u32,
    pub percent: u8,
}

/// The battery for the Battery widget (Figma 64:1849).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryWidgetView {
    /// 0 to 100.
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
    /// On battery: Windows' estimate, when it has one.
    pub minutes_left: Option<u32>,
    /// Charging: at the rate it charges now.
    pub minutes_to_full: Option<u32>,
    pub mode: Option<PowerModeView>,
    pub saver: bool,
    /// On battery, when the dock saw the charger come out.
    pub unplugged_minutes_ago: Option<u32>,
    /// The last 24 hours as the dock saw them, oldest first, ending now.
    pub history: Vec<BatteryPoint>,
    /// Full charge against the design capacity, 0 to 100.
    pub health: Option<u8>,
    pub cycles: Option<u32>,
}

/// Keep awake for the widget (Figma 101:1220). Times are milliseconds
/// since 1970, like JavaScript's `Date`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KeepAwakeView {
    pub on: bool,
    /// The duration picked: 60 or 120, or `None` for "Until I stop".
    pub minutes: Option<u32>,
    pub started_ms: Option<f64>,
    /// When it ends; `None` while off or until the user stops it.
    pub until_ms: Option<f64>,
    pub switches: KeepAwakeSwitches,
    /// On, but on battery with "Only while plugged in": the PC can sleep.
    pub paused: bool,
}

/// Keep awake's three options (Figma 101:850).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KeepAwakeSwitches {
    pub screen_on: bool,
    pub plugged_only: bool,
    pub stop_on_lock: bool,
}

/// Keep awake changed: started, stopped, ran out, an option, the charger.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct KeepAwakeChanged(pub KeepAwakeView);

/// Smart moments' switches (Settings > Smart moments), as the core keeps
/// them (`kaleo_core::moments::Switches`). All off until the user turns
/// one on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MomentSwitches {
    pub meeting_focus: bool,
    pub pause_on_call: bool,
    pub quiet_hours: bool,
    /// Quiet hours start, in minutes after midnight (22:00 is 1320).
    pub quiet_from: u16,
    /// Quiet hours end, in minutes after midnight (07:00 is 420).
    pub quiet_to: u16,
}

impl From<kaleo_core::moments::Switches> for MomentSwitches {
    fn from(switches: kaleo_core::moments::Switches) -> Self {
        Self {
            meeting_focus: switches.meeting_focus,
            pause_on_call: switches.pause_on_call,
            quiet_hours: switches.quiet_hours,
            quiet_from: switches.quiet_from,
            quiet_to: switches.quiet_to,
        }
    }
}

impl From<MomentSwitches> for kaleo_core::moments::Switches {
    fn from(switches: MomentSwitches) -> Self {
        Self {
            meeting_focus: switches.meeting_focus,
            pause_on_call: switches.pause_on_call,
            quiet_hours: switches.quiet_hours,
            quiet_from: switches.quiet_from,
            quiet_to: switches.quiet_to,
        }
    }
}

/// The Smart moments page: the switches, and whether a calendar is
/// connected (without one no meeting can start Focus).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MomentsView {
    pub switches: MomentSwitches,
    pub calendar: bool,
    /// The PC's clock is a 12 hour one: the page says quiet hours' times
    /// the way the PC does (KD-111).
    pub hour12: bool,
}

/// Smart moments as they are set, for the Settings page when it loads.
#[tauri::command]
#[specta::specta]
fn moments_switches() -> MomentsView {
    #[cfg(windows)]
    {
        MomentsView {
            switches: crate::moments::switches().into(),
            calendar: crate::calendar::read().connected,
            hour12: kaleo_core::win::clock::format().hour12,
        }
    }
    #[cfg(not(windows))]
    {
        MomentsView {
            switches: kaleo_core::moments::Switches::default().into(),
            calendar: false,
            hour12: false,
        }
    }
}

/// A switch or the hours changed on the Smart moments page: kept, then
/// applied.
#[tauri::command]
#[specta::specta]
fn set_moments_switches(switches: MomentSwitches) {
    #[cfg(windows)]
    crate::moments::set_switches(switches.into());
    #[cfg(not(windows))]
    let _ = switches;
}

/// Keep awake as it is now.
#[tauri::command]
#[specta::specta]
fn read_keep_awake() -> KeepAwakeView {
    #[cfg(windows)]
    {
        crate::keep_awake::view()
    }
    #[cfg(not(windows))]
    {
        let options = kaleo_core::keep_awake::KeepAwakeOptions::DEFAULT;
        KeepAwakeView {
            on: false,
            minutes: options.minutes,
            started_ms: None,
            until_ms: None,
            switches: KeepAwakeSwitches {
                screen_on: options.screen_on,
                plugged_only: options.plugged_only,
                stop_on_lock: options.stop_on_lock,
            },
            paused: false,
        }
    }
}

/// Keeps the PC awake for `minutes` (60 or 120) or, with `None`, until
/// stopped. Starting again starts the time again.
#[tauri::command]
#[specta::specta]
fn start_keep_awake(minutes: Option<u32>) {
    #[cfg(windows)]
    crate::keep_awake::start(minutes);
    #[cfg(not(windows))]
    let _ = minutes;
}

/// Lets the PC sleep as usual again.
#[tauri::command]
#[specta::specta]
fn stop_keep_awake() {
    #[cfg(windows)]
    crate::keep_awake::stop("the user stopped it");
}

/// Keep awake's options (Figma 101:825), saved in settings.json.
#[tauri::command]
#[specta::specta]
fn set_keep_awake_options(switches: KeepAwakeSwitches) {
    #[cfg(windows)]
    crate::keep_awake::set_options(switches);
    #[cfg(not(windows))]
    let _ = switches;
}

/// The battery now, or `None` on a PC without one.
#[tauri::command]
#[specta::specta]
async fn read_battery() -> Option<BatteryWidgetView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::widget_data::battery)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    None
}

/// The app using the most processor time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuApp {
    pub name: String,
    /// Its share of the whole PC's processor time, 0 to 100.
    pub percent: u8,
}

/// The busiest core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuPeak {
    pub percent: u8,
    /// Counted from 1, as the bars are labelled.
    pub core: u32,
}

/// The processor for the CPU widget. Loads are 0 to 100.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuView {
    pub percent: u8,
    /// One bar per core, or per run of cores on a PC with many.
    pub cores: Vec<u8>,
    /// How many cores each bar stands for.
    pub cores_per_bar: u32,
    /// Logical processors.
    pub core_count: u32,
    pub peak: Option<CpuPeak>,
    /// The speed now, MHz, when Windows says.
    pub mhz: Option<u32>,
    /// The GPU's load, when the PC reports it.
    pub gpu: Option<u8>,
    /// The busiest app, when asked for and known (from the second reading).
    pub top: Option<CpuApp>,
    pub memory_in_use_mb: u32,
    pub memory_installed_mb: u32,
    pub memory_percent: u8,
    /// The last minute's loads, oldest first, one every reading.
    pub history: Vec<u8>,
}

/// The processor now; `apps` asks for the busiest app too. Read off the
/// main thread, on the widgets' reader.
#[tauri::command]
#[specta::specta]
async fn read_cpu(apps: bool) -> Option<CpuView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::widget_data::cpu(apps))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = apps;
        None
    }
}

/// The PC's memory now, with the `apps` apps holding the most (0 for
/// none). Read off the main thread, on the widgets' reader.
#[tauri::command]
#[specta::specta]
async fn read_memory(apps: u32) -> Option<MemoryView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::widget_data::memory(apps))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = apps;
        None
    }
}

/// One event from the user's calendar, as it happens on this PC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgendaEvent {
    pub title: String,
    /// ms since 1970.
    pub start_ms: f64,
    pub end_ms: f64,
    pub all_day: bool,
    pub location: Option<String>,
    pub notes: Option<String>,
    /// The page that joins its video call.
    pub link: Option<String>,
    /// Who else was asked.
    #[serde(default)]
    pub guests: Vec<AgendaGuest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgendaGuest {
    pub name: String,
    pub reply: AgendaReply,
}

/// Whether someone said they would come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AgendaReply {
    Yes,
    Maybe,
    No,
    /// Not yet.
    None,
}

/// What came of a pasted calendar link. Only `Connected` changes anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LinkAnswer {
    Connected,
    /// Not a link, or no calendar there.
    NotLoaded,
    /// Its server wasn't reached, so nobody can say whether the link is good.
    NotReached,
    /// Its server answered that it can't right now: nothing said against the
    /// link.
    Busy,
    /// The calendar read fine, but its link couldn't be kept.
    NotSaved,
    /// The user removed the calendar, or pasted another link, while this one
    /// was being read: that stands.
    Overtaken,
}

/// A calendar link that is on the PC and not in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LinkLeft {
    /// Removed, but not deleted. It isn't used again; every start tries to
    /// delete it.
    Unused,
    /// Removed, but not deleted, and the next start would use it again.
    Returns,
    /// The link's file couldn't be read at the start, so this run can't say
    /// whether there is a calendar, and changes nothing.
    Unread,
}

/// The calendar behind Next event: whether a link is set, its name, and
/// its events from a day back to a week ahead, in order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AgendaView {
    pub connected: bool,
    /// Why there may be a link although none is connected.
    pub link_left: Option<LinkLeft>,
    pub name: Option<String>,
    /// When it was last read, ms since 1970; 0 before the first read.
    pub updated_ms: f64,
    /// The last read failed; the events are the ones read before.
    pub failed: bool,
    /// How that read went.
    pub health: Option<crate::online::OnlineHealth>,
    /// When it is read next, ms since 1970.
    pub next_ms: Option<f64>,
    /// This PC's clock is wrong, by what a service said.
    pub clock_wrong: Option<bool>,
    pub events: Vec<AgendaEvent>,
}

/// The calendar was read again, set or removed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AgendaChanged(pub AgendaView);

/// A Scene that starts with a timer came on (Focus and Create). The
/// Island's page hears it and starts the timer (src/island/startTimer.ts):
/// that Scene's Focus widget's when `focus_widget` names one, so the
/// widget on the desk and the Island count the same timer, else the
/// Island's own, `minutes` long. A timer that already runs is left alone.
/// Sent by `island::start_timer`, which is what a Scene calls: the event
/// only says that an ask waits, and the page takes it with
/// `island_take_timer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct IslandStartTimer {
    pub minutes: u32,
    /// The id of the Scene's Focus widget; `None` when the user took it off.
    pub focus_widget: Option<u32>,
}

/// The Island's page takes the timer a Scene asked for, if one waits:
/// once. It asks when it is told ([`IslandStartTimer`]) and when it
/// loads, so an ask made before the page was there is not lost, and none
/// starts a timer twice.
#[tauri::command]
#[specta::specta]
fn island_take_timer() -> Option<IslandStartTimer> {
    #[cfg(windows)]
    return crate::island::take_timer().map(|ask| IslandStartTimer {
        minutes: ask.minutes,
        focus_widget: ask.focus_widget,
    });
    #[cfg(not(windows))]
    None
}

/// When Do Not Disturb ends by itself, ms since 1970, where Kaleo knows:
/// set until a time, a meeting's end, the end of quiet hours. `None` when
/// the user or Windows switched it, or it is off. Sent when it changes.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct IslandQuietUntil(pub Option<f64>);

/// When Do Not Disturb ends by itself, for the Island's "Until 21:49"
/// (KD-262). The page asks when Do Not Disturb goes on and hears
/// [`IslandQuietUntil`] when the end changes.
#[tauri::command]
#[specta::specta]
fn island_quiet_until() -> Option<f64> {
    #[cfg(windows)]
    #[allow(clippy::cast_precision_loss, reason = "a date in ms is far below 2^53")]
    return crate::moments::quiet_until_ms().map(|at| at as f64);
    #[cfg(not(windows))]
    None
}

/// "Next event on the Island" was switched in Settings: on or off.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct IslandNextEventChanged(pub bool);

/// Whether the Island shows the next event of the user's calendar: the
/// switch in Settings, on unless they turned it off.
#[tauri::command]
#[specta::specta]
fn island_next_event() -> bool {
    #[cfg(windows)]
    return crate::island::next_event();
    #[cfg(not(windows))]
    true
}

/// "Next event on the Island" was switched: kept, the Island and the
/// Settings page hear it, and the calendar is no longer read for the
/// Island while it is off.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_island_next_event<R: Runtime>(app: AppHandle<R>, on: bool) {
    #[cfg(windows)]
    if crate::island::set_next_event(on)
        && let Err(err) = IslandNextEventChanged(on).emit(&app)
    {
        tracing::warn!(%err, "island: the pages were not told of the switch");
    }
    #[cfg(not(windows))]
    let _ = (app, on);
}

/// A city from the built-in list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CityView {
    pub name: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// The calendar as it stands; then it follows `AgendaChanged`.
#[tauri::command]
#[specta::specta]
async fn read_agenda() -> AgendaView {
    // Waits for the link's file at the start.
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::calendar::read_loaded)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        AgendaView::default()
    }
}

/// The events around this month, for the Month widget.
#[tauri::command]
#[specta::specta]
async fn read_month() -> AgendaView {
    // Waits for the link's file at the start.
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::calendar::month)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        AgendaView::default()
    }
}

/// Reads the calendar at `link` and keeps the link if it is one. The events
/// come with `AgendaChanged`.
#[tauri::command]
#[specta::specta]
async fn connect_calendar(link: String) -> LinkAnswer {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::calendar::connect(&link))
            .await
            .unwrap_or(LinkAnswer::NotLoaded)
    }
    #[cfg(not(windows))]
    {
        let _ = link;
        LinkAnswer::NotLoaded
    }
}

/// The link on the clipboard, if it holds one ("Paste calendar link").
#[tauri::command]
#[specta::specta]
async fn paste_calendar_link() -> Option<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            kaleo_core::win::clipboard::text().and_then(|text| crate::calendar::normalise(&text))
        })
        .await
        .ok()
        .flatten()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Forgets the calendar link and its events.
#[tauri::command]
#[specta::specta]
async fn remove_calendar() {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(crate::calendar::remove).await;
}

/// Where the trial and the key stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LicenseStanding {
    #[default]
    Trial,
    /// The trial is over and no key is active: the dock didn't start.
    Ended,
    Licensed,
    /// A saved key whose token ran out is being checked with the site;
    /// the dock starts by itself once it is confirmed. Never "ended".
    Check,
}

/// The license window's and the dock menu's view of the license.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LicenseView {
    pub standing: LicenseStanding,
    /// The trial's day, 1 to 7, and the days left, rounded up: 7 at the
    /// start, 1 in the last 24 hours.
    pub day: u32,
    pub days_left: u32,
    /// In the last 24 hours, when the trial ends by this PC's clock: "today at
    /// 18:40", "tomorrow at 10:42".
    pub ends: Option<String>,
    /// The trial ended by a time this PC's clock isn't at any more, so
    /// perhaps too early.
    pub clock_jumped: bool,
    /// The active key with its middle hidden, `KD-7Q4M-••••-••••-LW3B`.
    pub key_hint: Option<String>,
    /// How many PCs the key covers.
    pub max: u32,
    /// How many PCs the key is on, out of how many, as the site last said
    /// (after an activation, a check, freeing this PC or a refusal for 3
    /// PCs). Kept, so it shows when the window opens again.
    pub devices: Option<LicenseDevices>,
    /// The dock didn't start (the trial ended with no key, or a saved key
    /// waits for the site): closing the window quits, and an activated or
    /// confirmed key starts the dock.
    pub gated: bool,
    /// What is in the way of the key, for the window to say.
    pub trouble: Option<LicenseTrouble>,
    /// This PC holds a paid license or has held one, or its license can't
    /// be read: nothing offers to sell one, and the trial's end is never the
    /// reason given.
    pub paid: bool,
}

/// What is in the way of a saved key, or why it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LicenseTrouble {
    /// The last check didn't reach the site.
    Offline,
    /// The site's token is good by the site's time, not by this PC's clock.
    ClockWrong,
    /// Other PCs have every spot of the key.
    DeviceLimit,
    /// The license isn't in its file (a full disk, a locked file). It is
    /// saved again by itself.
    NotSaved,
    /// The site doesn't know the key, which worked here: a fault on the
    /// site's side until it says otherwise. The key stays.
    Unconfirmed,
    /// The site took this PC off the key, and the key is forgotten here.
    TakenOff,
    /// The site turned the key off. It is kept, and asked about again.
    Revoked,
    /// The same, and the site says that it was a refund.
    Refunded,
    /// The user released this PC, and the key is forgotten here.
    Released,
    /// Neither license file can be read (a Windows password reset by an
    /// administrator does that), so whether there is a key isn't known.
    Unreadable,
}

/// "On 2 of 3 PCs".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LicenseDevices {
    pub used: u32,
    pub max: u32,
}

/// The license window's view changed.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct LicenseChanged(pub LicenseView);

/// How an activation went (Figma 640:46671's states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ActivateOutcome {
    Done,
    WrongKey,
    /// The key was turned off.
    Revoked,
    /// The same, and the site says that it was a refund.
    Refunded,
    DeviceLimit,
    Offline,
    /// The site was reached and couldn't say: too many tries, or its own
    /// trouble.
    Busy,
    /// The site doesn't know the key, which is the one saved here: a fault
    /// on the site's side until it says otherwise. The key stays.
    Unconfirmed,
    /// Activated and kept, but this PC's clock is wrong.
    ClockWrong,
    /// Activated, but not saved yet. It is saved again by itself.
    NotSaved,
}

/// How "Release this PC" went. After all but `done` the key stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FreeOutcome {
    Done,
    Offline,
    Busy,
    /// The site answered, but not that this PC is off the key.
    Unconfirmed,
}

/// The links at the foot of the license window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LicenseLink {
    Buy,
    Support,
}

/// The trial and the key as they stand; then it follows `LicenseChanged`.
#[tauri::command]
#[specta::specta]
fn read_license() -> LicenseView {
    #[cfg(windows)]
    {
        crate::license::view()
    }
    #[cfg(not(windows))]
    {
        LicenseView::default()
    }
}

/// Activates `key` on this PC with the site. Only the key and an
/// anonymous device ID are sent.
#[tauri::command]
#[specta::specta]
async fn activate_license(key: String) -> ActivateOutcome {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::license::activate(&key))
            .await
            .unwrap_or(ActivateOutcome::Offline)
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        ActivateOutcome::Offline
    }
}

/// "Try again": checks the saved key with the site now. Then
/// `LicenseChanged` says how it stands.
#[tauri::command]
#[specta::specta]
async fn check_license() {
    #[cfg(windows)]
    if let Err(err) = tauri::async_runtime::spawn_blocking(crate::license::check_now).await {
        tracing::warn!(%err, "license: not checked");
    }
}

/// Frees this PC from the key ("Release this PC").
#[tauri::command]
#[specta::specta]
async fn free_license() -> FreeOutcome {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::license::free)
            .await
            .unwrap_or(FreeOutcome::Offline)
    }
    #[cfg(not(windows))]
    {
        FreeOutcome::Offline
    }
}

/// The license card's height in CSS pixels: the window takes its size and
/// shows.
#[tauri::command]
#[specta::specta]
fn license_size(height: u32) {
    #[cfg(windows)]
    crate::license::sized(height);
    #[cfg(not(windows))]
    let _ = height;
}

/// The license window's close button.
#[tauri::command]
#[specta::specta]
fn close_license() {
    #[cfg(windows)]
    crate::license::close();
}

/// "Start Kaleo Dock", after a key is activated.
#[tauri::command]
#[specta::specta]
fn start_licensed() {
    #[cfg(windows)]
    crate::license::start_dock();
}

/// Opens the site's page to buy a key, or an email to support.
#[tauri::command]
#[specta::specta]
fn open_license_link(link: LicenseLink) {
    #[cfg(windows)]
    crate::license::open_link(link);
    #[cfg(not(windows))]
    let _ = link;
}

/// Cities whose name starts with `query`, from the list in the app: the
/// search never goes online.
#[tauri::command]
#[specta::specta]
async fn search_cities(query: String) -> Vec<CityView> {
    tauri::async_runtime::spawn_blocking(move || {
        kaleo_core::weather::search(&query, 5)
            .into_iter()
            .map(|city| CityView {
                name: city.name,
                country: city.country,
                latitude: city.latitude,
                longitude: city.longitude,
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// Which media buttons the playing app takes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaButtons {
    pub previous: bool,
    pub next: bool,
    /// Play or pause, whichever applies.
    pub toggle: bool,
}

/// What is playing, from Windows' media session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NowPlayingView {
    pub title: String,
    pub artist: String,
    /// The app playing it, by name ("Spotify").
    pub app: String,
    /// The app's icon, a `data:` URL, when the shell has one.
    pub app_icon: Option<String>,
    /// The cover, a `data:` URL, when the app sends one.
    pub art: Option<String>,
    pub playing: bool,
    pub controls: MediaButtons,
    /// Where the track was at `sampled_ms` (ms since 1970), and its length;
    /// 0 when the app doesn't say.
    pub position_ms: f64,
    pub duration_ms: f64,
    pub sampled_ms: f64,
    /// Goes up with each other song: a new cover or other words for the
    /// same song don't change it.
    pub song: u32,
    /// Next or Previous was pressed in Kaleo and the song hasn't changed
    /// yet.
    pub changing: bool,
}

/// Something changed in what is playing: `None` is nothing.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct NowPlayingChanged(pub Option<NowPlayingView>);

/// What is playing now. The first call starts the media thread.
#[tauri::command]
#[specta::specta]
async fn read_now_playing() -> Option<NowPlayingView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::now_playing::read)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    None
}

/// A media button in the Now playing widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MediaButton {
    Previous,
    PlayPause,
    Next,
}

#[tauri::command]
#[specta::specta]
fn press_media_button(button: MediaButton) {
    #[cfg(windows)]
    match button {
        MediaButton::Previous => crate::now_playing::previous(),
        MediaButton::PlayPause => crate::now_playing::toggle(),
        MediaButton::Next => crate::now_playing::next(),
    }
    #[cfg(not(windows))]
    let _ = button;
}

/// What kind of thing a deleted item is, for its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BinKind {
    File,
    Folder,
    Image,
    Video,
}

#[cfg(windows)]
impl From<kaleo_core::recycle_bin::BinKind> for BinKind {
    fn from(kind: kaleo_core::recycle_bin::BinKind) -> Self {
        use kaleo_core::recycle_bin::BinKind as Core;
        match kind {
            Core::File => Self::File,
            Core::Folder => Self::Folder,
            Core::Image => Self::Image,
            Core::Video => Self::Video,
        }
    }
}

/// One item in the Recycle Bin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BinFileView {
    /// As Explorer shows it.
    pub name: String,
    pub bytes: f64,
    /// When it was deleted, ms since 1970; 0 when Windows didn't say.
    pub deleted_ms: f64,
    pub kind: BinKind,
}

/// The Recycle Bin widget's reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecycleBinView {
    /// Over every drive.
    pub bytes: f64,
    pub items: f64,
    /// When the oldest item was deleted, when known.
    pub oldest_ms: Option<f64>,
    /// The latest few, newest first.
    pub latest: Vec<BinFileView>,
}

/// The Recycle Bin now. Read off the main thread, on the widgets' reader.
#[tauri::command]
#[specta::specta]
async fn read_recycle_bin() -> Option<RecycleBinView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::widget_data::recycle_bin)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    None
}

/// The widget's Open: the Recycle Bin in Explorer.
#[tauri::command]
#[specta::specta]
fn open_recycle_bin() {
    #[cfg(windows)]
    crate::widget_data::open_recycle_bin();
}

/// The widget's Empty bin, once the person has said yes in the widget.
#[tauri::command]
#[specta::specta]
fn empty_recycle_bin() {
    #[cfg(windows)]
    crate::widget_data::empty_recycle_bin();
}

/// Puts a widget's text (a result, a colour) on the clipboard.
#[tauri::command]
#[specta::specta]
fn copy_text(text: String) {
    #[cfg(windows)]
    crate::search::copy(text);
    #[cfg(not(windows))]
    drop(text);
}

/// The most of the clipboard's text a widget is given; one more character
/// says there was more.
const PASTED: usize = 4_000_001;

/// The clipboard's text, for a widget whose Paste was pressed (JSON
/// formatter, Base64). Never read on its own.
#[tauri::command]
#[specta::specta]
async fn paste_text() -> Option<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            kaleo_core::win::clipboard::text().map(|text| text.chars().take(PASTED).collect())
        })
        .await
        .ok()
        .flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = PASTED;
        None
    }
}

/// A sound a widget has coming.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RingView {
    /// Milliseconds since 1970.
    pub at: f64,
    /// Which of the widget's alarms, so each is missed once; 0 for a timer.
    pub id: u32,
    /// Over and over until it is stopped; otherwise once.
    pub alarm: bool,
    /// What an alarm is called, for the screen; may be empty.
    pub name: String,
    /// What the clock shows at `at`, for an alarm that goes by the clock: it
    /// moves with the PC into another time zone (`kaleo_core::wall`).
    pub wall: Option<f64>,
}

/// An alarm that rings now, or was missed.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RingingAlarm {
    pub widget: u32,
    /// What the user called it; may be empty. For the screen, never the log.
    pub name: String,
    /// When it was set for, milliseconds since 1970.
    pub at: f64,
}

/// An alarm began to ring, was stopped or snoozed, or rang its minute: all
/// that ring now, the first to ring at the front.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
pub struct AlarmsRinging(pub Vec<RingingAlarm>);

/// An alarm was missed (it rang out unanswered, or was due while the PC
/// slept or was off), or the missed ones were dismissed: all that are
/// missed now, the oldest at the front. They never sound.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
pub struct AlarmsMissed(pub Vec<RingingAlarm>);

/// What the user said to an Alarm widget's alarm, wherever they said it.
/// The widget keeps it. Times are milliseconds since 1970.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AlarmAnswer {
    pub widget: u32,
    pub at: f64,
    /// The alarm that rang, by the time it was set for; none if none did.
    pub ring: Option<f64>,
    /// When it rings again, if it was snoozed.
    pub again: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct AlarmAnswered(pub AlarmAnswer);

#[allow(clippy::cast_precision_loss)] // Milliseconds since 1970.
fn ringing_view(ringing: Vec<crate::local::ring::Ringing>) -> Vec<RingingAlarm> {
    ringing
        .into_iter()
        .map(|alarm| RingingAlarm {
            widget: alarm.widget,
            name: alarm.name,
            at: alarm.at as f64,
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)] // Milliseconds since 1970.
fn answer_view(answer: crate::local::ring::Answer) -> AlarmAnswer {
    AlarmAnswer {
        widget: answer.widget,
        at: answer.at as f64,
        ring: answer.ring.map(|at| at as f64),
        again: answer.again.map(|at| at as f64),
    }
}

/// The alarms as Kaleo's toast takes them: whose, what the user called
/// it, and when it was set for (`at`, ms since 1970).
#[cfg(windows)]
fn for_toast(
    alarms: impl Iterator<Item = (u32, String, i64)>,
) -> Vec<kaleo_core::notifications::Ringing> {
    alarms
        .map(|(widget, name, at)| kaleo_core::notifications::Ringing {
            widget,
            name,
            at_ms: u64::try_from(at).unwrap_or(0),
        })
        .collect()
}

pub fn alarms_ringing(app: &AppHandle, ringing: Vec<crate::local::ring::Ringing>) {
    // Kaleo's toast shows the first to ring.
    #[cfg(windows)]
    crate::notifications::alarms_ringing(&for_toast(
        ringing
            .iter()
            .map(|alarm| (alarm.widget, alarm.name.clone(), alarm.at)),
    ));
    if let Err(err) = AlarmsRinging(ringing_view(ringing)).emit(app) {
        tracing::warn!(%err, "alarms: the pages were not told");
    }
}

#[allow(clippy::cast_precision_loss)] // Milliseconds since 1970.
fn missed_view(missed: Vec<crate::local::ring::Due>) -> Vec<RingingAlarm> {
    missed
        .into_iter()
        .map(|alarm| RingingAlarm {
            widget: alarm.widget,
            name: alarm.name,
            at: alarm.at as f64,
        })
        .collect()
}

pub fn alarms_missed(app: &AppHandle, missed: Vec<crate::local::ring::Due>) {
    // Kaleo's toast shows them as one.
    #[cfg(windows)]
    crate::notifications::alarms_missed(&for_toast(
        missed
            .iter()
            .map(|alarm| (alarm.widget, alarm.name.clone(), alarm.at)),
    ));
    if let Err(err) = AlarmsMissed(missed_view(missed)).emit(app) {
        tracing::warn!(%err, "alarms: the pages were not told of a missed one");
    }
}

pub fn alarm_answered(app: &AppHandle, answer: crate::local::ring::Answer) {
    if let Err(err) = AlarmAnswered(answer_view(answer)).emit(app) {
        tracing::warn!(%err, "alarms: the pages were not told of an answer");
    }
}

/// The alarms that ring now, for a page that loads meanwhile.
#[tauri::command]
#[specta::specta]
fn alarms_ringing_now() -> Vec<RingingAlarm> {
    ringing_view(crate::local::ring::ringing())
}

/// The alarms that were missed and not dismissed yet.
#[tauri::command]
#[specta::specta]
fn alarms_missed_now() -> Vec<RingingAlarm> {
    missed_view(crate::local::ring::missed())
}

/// The missed alarms were dismissed, all of them.
#[tauri::command]
#[specta::specta]
fn alarms_missed_seen() {
    crate::local::ring::seen();
}

/// The last answer to `widget`'s alarm: its page may have been let go then.
#[tauri::command]
#[specta::specta]
fn alarm_answer(widget: u32) -> Option<AlarmAnswer> {
    crate::local::ring::answered(widget).map(answer_view)
}

/// Stops `widget`'s alarm, from the widget, its tile or Kaleo's toast.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn alarm_stop(app: AppHandle, widget: u32) {
    crate::local::ring::answer(&app, widget, false);
}

/// Lets `widget`'s alarm ring again in ten minutes.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn alarm_snooze(app: AppHandle, widget: u32) {
    crate::local::ring::answer(&app, widget, true);
}

/// The rings a widget has coming (Alarm, Timer), in place of the ones it
/// had. Rung here because the page sleeps while nobody can see it.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_rings(app: AppHandle, widget: u32, rings: Vec<RingView>) {
    let rings = rings
        .into_iter()
        // A date past what milliseconds hold exactly is no ring.
        .filter(|ring| (0.0..9e15).contains(&ring.at))
        .map(|ring| crate::local::ring::Ring {
            #[allow(clippy::cast_possible_truncation, reason = "checked above")]
            at: ring.at as i64,
            id: ring.id,
            alarm: ring.alarm,
            name: ring.name,
            wall: ring.wall.and_then(wall),
        })
        .collect();
    crate::local::ring::set(&app, widget, rings);
}

/// The PC in use, or the tint on, from one time to another, in milliseconds
/// since 1970.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
pub struct StretchView {
    pub from: f64,
    pub to: f64,
}

#[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
fn stretch_view(one: crate::local::activity::Stretch) -> StretchView {
    StretchView {
        from: one.from as f64,
        to: one.to as f64,
    }
}

/// A page's date, kept to what one can be.
#[allow(clippy::cast_possible_truncation, reason = "bounded here")]
fn date(ms: f64) -> i64 {
    ms.clamp(0.0, 9e15) as i64
}

/// A nudge after so much use (Break reminder, Stand up, Eye rest).
#[derive(Debug, Clone, Copy, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NudgeView {
    /// Minutes of use.
    pub every: u32,
    /// Minutes away that start it again.
    pub rest: u32,
    /// Sounds again after each further `every` without that rest (Stand up).
    pub again: bool,
    /// Seconds of the pause it asks for, after which it starts over by
    /// itself; 0 waits for the user.
    pub lasts: u32,
    /// The last one the user took by hand, in milliseconds since 1970, or 0.
    pub from: f64,
    /// When it was snoozed, and until when.
    pub snoozed: Option<(f64, f64)>,
    /// Or only keep the times, silently.
    pub sound: bool,
}

/// When the keyboard and mouse were in use in the last day. Kept only while
/// a widget has a nudge.
#[tauri::command]
#[specta::specta]
fn read_use() -> Vec<StretchView> {
    crate::local::activity::read()
        .into_iter()
        .map(stretch_view)
        .collect()
}

/// The nudge a widget wants, in place of the one it had, or none.
#[tauri::command]
#[specta::specta]
fn set_nudge(widget: u32, nudge: Option<NudgeView>) {
    let nudge = nudge.map(|one| crate::local::activity::Nudge {
        every: i64::from(one.every) * 60_000,
        rest: i64::from(one.rest) * 60_000,
        again: one.again,
        lasts: i64::from(one.lasts) * 1_000,
        from: date(one.from),
        snoozed: one.snoozed.map(|(at, until)| (date(at), date(until))),
        sound: one.sound,
    });
    crate::local::activity::set(widget, nudge);
}

/// A screen whose brightness can be set (Brightness).
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScreenView {
    pub id: u32,
    pub built_in: bool,
    /// What the monitor calls itself, or empty.
    pub name: String,
    /// "HDMI", or empty.
    pub cable: String,
    /// 0 to 100.
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScreensView {
    pub screens: Vec<ScreenView>,
    /// Windows changes the brightness with the light in the room; none on a
    /// PC without a light sensor.
    pub adapts: Option<bool>,
}

#[tauri::command]
#[specta::specta]
async fn read_screens() -> Option<ScreensView> {
    #[cfg(windows)]
    {
        let read = tauri::async_runtime::spawn_blocking(crate::local::screens::read)
            .await
            .ok()
            .flatten()?;
        Some(ScreensView {
            screens: read
                .screens
                .into_iter()
                .map(|one| ScreenView {
                    id: one.id,
                    built_in: one.built_in,
                    name: one.name,
                    cable: one.cable.to_owned(),
                    percent: one.percent,
                })
                .collect(),
            adapts: read.adapts,
        })
    }
    #[cfg(not(windows))]
    None
}

/// A screen's brightness, 0 to 100, by its slider in Brightness.
#[tauri::command]
#[specta::specta]
fn set_screen(id: u32, percent: u8) {
    #[cfg(windows)]
    crate::local::screens::set(id, percent);
    #[cfg(not(windows))]
    let _ = (id, percent);
}

/// Kaleo's warm tint now.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WarmView {
    pub on: bool,
    /// When its hours turn it off, in milliseconds since 1970; none without
    /// hours.
    pub off_at: Option<f64>,
}

#[tauri::command]
#[specta::specta]
fn read_warm() -> WarmView {
    #[cfg(windows)]
    let on = crate::warm::on_now();
    #[cfg(not(windows))]
    let on = false;
    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let off_at = crate::local::evening::off_at().map(|at| at as f64);
    WarmView { on, off_at }
}

/// How warm the tint is, 0 to 100.
#[tauri::command]
#[specta::specta]
fn set_warm_strength(percent: u8) {
    #[cfg(windows)]
    crate::tray::set_warm_strength(percent);
    #[cfg(not(windows))]
    let _ = percent;
}

/// The hours a Warm screen widget turns the tint on, over the next days, or
/// none.
#[tauri::command]
#[specta::specta]
fn set_evening(widget: u32, hours: Option<Vec<StretchView>>) {
    let hours = hours.map(|hours| {
        hours
            .into_iter()
            .map(|one| crate::local::activity::Stretch {
                from: date(one.from),
                to: date(one.to),
            })
            .collect()
    });
    crate::local::evening::set(widget, hours, set_warm_screen);
}

/// How long Windows has run (Uptime).
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UptimeView {
    /// In milliseconds since 1970.
    pub since: f64,
    /// An update waits for a restart.
    pub restart: bool,
    /// Asked for with `history`, and none if Windows' log can't be read.
    pub history: Option<UptimeHistory>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct UptimeHistory {
    /// Since it started.
    pub sleeps: u32,
    /// When it was on in the last seven days, oldest first.
    pub on: Vec<StretchView>,
}

#[tauri::command]
#[specta::specta]
async fn read_uptime(history: bool) -> Option<UptimeView> {
    let read = tauri::async_runtime::spawn_blocking(move || crate::local::uptime::read(history))
        .await
        .ok()?;
    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let since = read.since as f64;
    Some(UptimeView {
        since,
        restart: read.restart,
        history: read.history.map(|kept| UptimeHistory {
            sleeps: kept.sleeps,
            on: kept.on.into_iter().map(stretch_view).collect(),
        }),
    })
}

/// What a connection goes over, as the Control Center's first tile has it.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LinkOver {
    Wifi,
    /// What Windows counts as Ethernet.
    Cable,
    /// A phone network.
    Cellular,
    /// None of them.
    Other,
}

/// A connection in use (Network speed, Wi-Fi).
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    pub over: LinkOver,
    /// The internet goes over this one.
    pub main: bool,
    pub name: String,
    /// None when Windows doesn't say.
    pub secured: Option<bool>,
    /// Wi-Fi's or a phone network's signal, 0 to 5.
    pub bars: Option<u8>,
    pub internet: bool,
    /// Bits a second the adapter agreed on; 0 for one that is only software.
    pub most: f64,
    /// The last minute, oldest first.
    pub trace: Vec<SpeedView>,
    /// Bytes in and out since the time asked for.
    pub used: Option<f64>,
}

/// Bits a second up to a moment, in milliseconds since 1970.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct SpeedView {
    pub at: f64,
    pub down: f64,
    pub up: f64,
}

#[tauri::command]
#[specta::specta]
async fn read_network(since: Option<f64>) -> Vec<LinkView> {
    #[cfg(windows)]
    {
        use crate::local::network::Over;
        #[allow(clippy::cast_precision_loss, reason = "far below 2^53")]
        let number = |value: u64| value as f64;
        let since = since.map(date);
        tauri::async_runtime::spawn_blocking(move || crate::local::network::read(since))
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|one| LinkView {
                over: match one.over {
                    Over::Wifi => LinkOver::Wifi,
                    Over::Cable => LinkOver::Cable,
                    Over::Cellular => LinkOver::Cellular,
                    Over::Other => LinkOver::Other,
                },
                main: one.main,
                name: one.name,
                secured: one.secured,
                bars: one.bars,
                internet: one.internet,
                most: number(one.most),
                trace: one
                    .trace
                    .into_iter()
                    .map(|speed| SpeedView {
                        at: number(speed.at.unsigned_abs()),
                        down: number(speed.down),
                        up: number(speed.up),
                    })
                    .collect(),
                used: one.used.map(number),
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        let _ = since;
        Vec::new()
    }
}

/// How long the router takes to answer, in milliseconds.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct RouterView {
    pub ms: Option<u32>,
}

/// Asks the PC's own router and nothing beyond it.
#[tauri::command]
#[specta::specta]
async fn read_router() -> RouterView {
    #[cfg(windows)]
    let ms = tauri::async_runtime::spawn_blocking(crate::local::network::router)
        .await
        .ok()
        .flatten();
    #[cfg(not(windows))]
    let ms = None;
    RouterView { ms }
}

/// The PC's radios; none for one it doesn't have.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct RadiosView {
    pub wifi: Option<RadioView>,
    pub bluetooth: Option<RadioView>,
}

/// Reads them; `set_radio` switches them, as the Control Center does.
#[tauri::command]
#[specta::specta]
async fn read_radios() -> Option<RadiosView> {
    #[cfg(windows)]
    {
        use kaleo_core::control::RadioKind;
        let read = |kind| crate::local::bluetooth::radio(kind).map(crate::tray::radio_view);
        tauri::async_runtime::spawn_blocking(move || RadiosView {
            wifi: read(RadioKind::Wifi),
            bluetooth: read(RadioKind::Bluetooth),
        })
        .await
        .ok()
    }
    #[cfg(not(windows))]
    None
}

/// The Wi-Fi networks in reach, or why there are none.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct NearbyView {
    pub state: NearbyState,
    pub networks: Vec<NearbyNetwork>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum NearbyState {
    Found,
    /// Location access is off for desktop apps.
    Denied,
    Off,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct NearbyNetwork {
    pub name: String,
    /// 0 to 100.
    pub signal: u8,
    pub secured: bool,
    /// The settings Windows saved for it, or empty.
    pub profile: String,
    pub connected: bool,
}

/// Only for a press on "Show networks": Windows may ask about location.
#[tauri::command]
#[specta::specta]
async fn read_nearby() -> NearbyView {
    #[cfg(windows)]
    {
        use crate::local::nearby::{self, Nearby};
        let read = tauri::async_runtime::spawn_blocking(nearby::read).await;
        let (state, networks) = match read {
            Ok(Nearby::Found(networks)) => (NearbyState::Found, networks),
            Ok(Nearby::Denied) => (NearbyState::Denied, Vec::new()),
            Ok(Nearby::Off) | Err(_) => (NearbyState::Off, Vec::new()),
        };
        NearbyView {
            state,
            networks: networks
                .into_iter()
                .map(|one| NearbyNetwork {
                    name: one.name,
                    signal: one.signal,
                    secured: one.secured,
                    profile: one.profile,
                    connected: one.connected,
                })
                .collect(),
        }
    }
    #[cfg(not(windows))]
    NearbyView {
        state: NearbyState::Off,
        networks: Vec::new(),
    }
}

/// Joins a network by the settings Windows saved for it.
#[tauri::command]
#[specta::specta]
async fn join_network(profile: String) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::nearby::join(&profile))
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = profile;
        false
    }
}

/// The graphics card (GPU, GPU temperature). None where its driver doesn't
/// say.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuView {
    pub name: String,
    /// 0 to 100.
    pub load: u8,
    pub mhz: Option<u32>,
    pub used_mb: u32,
    pub memory_mb: u32,
    /// It uses the PC's memory.
    pub shared: bool,
    /// In °C, now and where the card slows itself down.
    pub heat: Option<u8>,
    pub limit: Option<u8>,
    /// Switched off while another card does the work.
    pub resting: bool,
    /// Of the most it may draw, 0 to 100.
    pub power: Option<u8>,
    /// Turns a minute.
    pub fan: Option<u32>,
    pub loads: Vec<PastView>,
    pub heats: Vec<PastView>,
    pub apps: Vec<GpuApp>,
}

/// A moment on a chart.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct PastView {
    /// Milliseconds ago.
    pub ago: u32,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct GpuApp {
    pub name: String,
    /// A PNG as a data address.
    pub icon: Option<String>,
    pub load: u8,
}

/// None for a PC without a graphics card.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct GpuReading {
    pub card: Option<GpuView>,
}

/// Reads the counters and the driver; `apps` lists the busiest apps too.
#[tauri::command]
#[specta::specta]
async fn read_gpu(apps: bool) -> GpuReading {
    #[cfg(windows)]
    {
        let read = tauri::async_runtime::spawn_blocking(move || crate::local::gpu::read(apps));
        let card = read.await.ok().flatten().map(|gpu| {
            let past = |points: Vec<(i64, u8)>| {
                let now = gpu.loads.last().map_or(0, |(at, _)| *at);
                points
                    .into_iter()
                    .map(|(at, value)| PastView {
                        ago: u32::try_from(now - at).unwrap_or(0),
                        value,
                    })
                    .collect()
            };
            GpuView {
                loads: past(gpu.loads.clone()),
                heats: past(gpu.heats),
                name: gpu.name,
                load: gpu.load,
                mhz: gpu.mhz,
                used_mb: megabytes(gpu.used),
                memory_mb: megabytes(gpu.memory),
                shared: gpu.shared,
                heat: gpu.heat.now,
                limit: gpu.heat.limit,
                resting: gpu.heat.resting,
                power: gpu.power,
                fan: gpu.fan,
                apps: gpu
                    .apps
                    .into_iter()
                    .map(|app| GpuApp {
                        name: app.name,
                        icon: app.icon,
                        load: app.load,
                    })
                    .collect(),
            }
        });
        GpuReading { card }
    }
    #[cfg(not(windows))]
    {
        let _ = apps;
        GpuReading { card: None }
    }
}

#[cfg(windows)]
fn megabytes(bytes: u64) -> u32 {
    u32::try_from(bytes >> 20).unwrap_or(u32::MAX)
}

/// A drive in the PC, Windows' own first.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskView {
    /// "C:"
    pub letter: String,
    pub name: String,
    pub free_mb: u32,
    pub size_mb: u32,
}

#[tauri::command]
#[specta::specta]
async fn read_disks() -> Vec<DiskView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::disks::read)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|disk| DiskView {
                letter: disk.letter,
                name: disk.name,
                free_mb: megabytes(disk.free),
                size_mb: megabytes(disk.size),
            })
            .collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// What is on Windows' drive.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ContentsView {
    /// In the Recycle Bin, on every drive.
    pub bin_mb: Option<u32>,
    /// None until the folders have been counted once.
    pub counted: Option<CountedView>,
}

#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CountedView {
    pub apps_mb: u32,
    pub media_mb: u32,
}

/// Starts a slow count of the folders when the last one is hours old.
#[tauri::command]
#[specta::specta]
async fn read_contents() -> Option<ContentsView> {
    #[cfg(windows)]
    {
        use crate::local::disks;
        tauri::async_runtime::spawn_blocking(|| ContentsView {
            bin_mb: disks::bin().map(megabytes),
            counted: disks::contents().map(|counted| CountedView {
                apps_mb: megabytes(counted.apps),
                media_mb: megabytes(counted.media),
            }),
        })
        .await
        .ok()
    }
    #[cfg(not(windows))]
    None
}

/// None for a PC without a battery.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct CapacityReading {
    pub battery: Option<CapacityView>,
}

/// How much of its first capacity the battery holds.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct CapacityView {
    /// 0 to 100.
    pub health: u8,
    pub cycles: Option<u32>,
    pub sizes: Option<SizesView>,
}

/// The battery's capacities, in thousandths of a watt-hour.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct SizesView {
    pub full: u32,
    pub designed: u32,
}

#[tauri::command]
#[specta::specta]
async fn read_capacity() -> CapacityReading {
    #[cfg(windows)]
    {
        let read = tauri::async_runtime::spawn_blocking(crate::local::capacity::read);
        let battery = read.await.ok().flatten().map(|battery| CapacityView {
            health: battery.health,
            cycles: battery.cycles,
            sizes: battery.sizes.map(|sizes| SizesView {
                full: sizes.full,
                designed: sizes.designed,
            }),
        });
        CapacityReading { battery }
    }
    #[cfg(not(windows))]
    CapacityReading { battery: None }
}

/// A paired Bluetooth device.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct DeviceView {
    pub id: u32,
    pub name: String,
    pub kind: DeviceKind,
    pub connected: bool,
    /// 0 to 100, as it last told Windows.
    pub battery: Option<u8>,
    /// Left at the rate it goes down, once that is known.
    pub minutes: Option<u32>,
    /// When it last connected, in milliseconds since 1970.
    pub last: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    Headphones,
    Speaker,
    Keyboard,
    Mouse,
    Controller,
    Phone,
    Computer,
    Other,
}

#[derive(Debug, Clone, Default, Serialize, specta::Type)]
pub struct DevicesView {
    pub devices: Vec<DeviceView>,
    /// Xbox controllers: their battery from 0 to 3, none on a cable.
    pub pads: Vec<Option<u8>>,
}

#[tauri::command]
#[specta::specta]
async fn read_devices() -> DevicesView {
    #[cfg(windows)]
    {
        use crate::local::bluetooth::{self, Kind};
        let kind = |kind| match kind {
            Kind::Headphones => DeviceKind::Headphones,
            Kind::Speaker => DeviceKind::Speaker,
            Kind::Keyboard => DeviceKind::Keyboard,
            Kind::Mouse => DeviceKind::Mouse,
            Kind::Controller => DeviceKind::Controller,
            Kind::Phone => DeviceKind::Phone,
            Kind::Computer => DeviceKind::Computer,
            Kind::Other => DeviceKind::Other,
        };
        #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
        let ms = |at: i64| at as f64;
        tauri::async_runtime::spawn_blocking(move || DevicesView {
            devices: bluetooth::read()
                .into_iter()
                .map(|one| DeviceView {
                    id: one.id,
                    name: one.name,
                    kind: kind(one.kind),
                    connected: one.connected,
                    battery: one.battery,
                    minutes: one.minutes,
                    last: one.last.map(ms),
                })
                .collect(),
            pads: bluetooth::pads(),
        })
        .await
        .unwrap_or_default()
    }
    #[cfg(not(windows))]
    DevicesView::default()
}

/// How a playback device is connected.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OutputBy {
    Bluetooth,
    Usb,
    /// A monitor's own cable.
    Screen,
    BuiltIn,
    /// The PC's headphone socket.
    Socket,
    Digital,
    Virtual,
}

#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OutputKind {
    Headphones,
    Speakers,
    Screen,
}

/// A playback device plugged in now.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SoundOutputView {
    /// What `set_output` takes.
    pub id: String,
    pub name: String,
    pub kind: OutputKind,
    pub by: OutputBy,
    /// Sound goes here now.
    pub main: bool,
}

/// One program in Windows' volume mixer; Windows' own sounds are number 0.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MixerAppView {
    pub id: u32,
    pub name: String,
    /// A `data:` URL.
    pub icon: Option<String>,
    /// 0 to 100 of the PC's volume.
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SoundsView {
    pub outputs: Vec<SoundOutputView>,
    /// Empty when they weren't asked for.
    pub apps: Vec<MixerAppView>,
}

/// The playback devices; `apps` asks for the volume mixer too.
#[tauri::command]
#[specta::specta]
async fn read_sounds(apps: bool) -> Option<SoundsView> {
    #[cfg(windows)]
    {
        use crate::local::sound::{self, By, Kind};
        let read = tauri::async_runtime::spawn_blocking(move || sound::read(apps))
            .await
            .ok()
            .flatten()?;
        Some(SoundsView {
            outputs: read
                .outputs
                .into_iter()
                .map(|one| SoundOutputView {
                    id: one.id,
                    name: one.name,
                    kind: match one.kind {
                        Kind::Headphones => OutputKind::Headphones,
                        Kind::Speakers => OutputKind::Speakers,
                        Kind::Screen => OutputKind::Screen,
                    },
                    by: match one.by {
                        By::Bluetooth => OutputBy::Bluetooth,
                        By::Usb => OutputBy::Usb,
                        By::Screen => OutputBy::Screen,
                        By::BuiltIn => OutputBy::BuiltIn,
                        By::Socket => OutputBy::Socket,
                        By::Digital => OutputBy::Digital,
                        By::Virtual => OutputBy::Virtual,
                    },
                    main: one.main,
                })
                .collect(),
            apps: read
                .apps
                .into_iter()
                .map(|one| MixerAppView {
                    id: one.id,
                    name: one.name,
                    icon: one.icon,
                    percent: one.percent,
                })
                .collect(),
        })
    }
    #[cfg(not(windows))]
    {
        let _ = apps;
        None
    }
}

/// An app's part of the volume, 0 to 100, by its slider in Volume.
#[tauri::command]
#[specta::specta]
async fn set_app_volume(id: u32, percent: u8) {
    #[cfg(windows)]
    {
        let _ = tauri::async_runtime::spawn_blocking(move || crate::local::sound::set(id, percent))
            .await;
    }
    #[cfg(not(windows))]
    let _ = (id, percent);
}

/// Moves the track that plays; false when the app doesn't take it.
#[tauri::command]
#[specta::specta]
async fn seek_media(ms: f64) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::seek::to(ms))
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = ms;
        false
    }
}

/// The sleep timer. Times are in milliseconds since 1970.
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SleepView {
    /// When it began; none while it is off.
    pub from: Option<f64>,
    /// When the music pauses.
    pub to: Option<f64>,
    /// None for the end of the track.
    pub minutes: Option<u32>,
    pub fade: bool,
    /// The app that didn't take the last pause.
    pub kept_on: Option<String>,
}

#[tauri::command]
#[specta::specta]
fn read_sleep_timer() -> SleepView {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
        let date = |ms: i64| ms as f64;
        let state = crate::local::sleep::read();
        SleepView {
            from: state.on.map(|(from, _)| date(from)),
            to: state.on.map(|(_, to)| date(to)),
            minutes: state.minutes,
            fade: state.fade,
            kept_on: state.kept_on,
        }
    }
    #[cfg(not(windows))]
    SleepView::default()
}

/// Pauses what plays after `minutes`, or at the end of the track.
#[tauri::command]
#[specta::specta]
fn start_sleep_timer(minutes: Option<u32>, fade: bool) {
    #[cfg(windows)]
    crate::local::sleep::start(minutes, fade);
    #[cfg(not(windows))]
    let _ = (minutes, fade);
}

#[tauri::command]
#[specta::specta]
fn stop_sleep_timer() {
    #[cfg(windows)]
    crate::local::sleep::stop();
}

/// Turns the volume down over the timer's last minute, or not.
#[tauri::command]
#[specta::specta]
fn fade_sleep_timer(fade: bool) {
    #[cfg(windows)]
    crate::local::sleep::fade(fade);
    #[cfg(not(windows))]
    let _ = fade;
}

/// From one time to another, in milliseconds since 1970.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TimesView {
    pub from: f64,
    pub to: f64,
}

/// A track the user listened to.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayedTrackView {
    pub title: String,
    pub artist: String,
    pub app: String,
    /// `data:` URLs.
    pub art: Option<String>,
    pub icon: Option<String>,
    /// When it was last heard, ms since 1970.
    pub at: f64,
}

#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayedView {
    /// The last one first, without the one that plays now.
    pub tracks: Vec<PlayedTrackView>,
    /// When something played over the last two days, the oldest first.
    pub times: Vec<TimesView>,
}

/// The last tracks played, for Recently played.
#[tauri::command]
#[specta::specta]
async fn read_played() -> PlayedView {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
        let date = |ms: i64| ms as f64;
        let played = tauri::async_runtime::spawn_blocking(crate::local::played::read)
            .await
            .unwrap_or_default();
        PlayedView {
            tracks: played
                .entries
                .into_iter()
                .map(|one| PlayedTrackView {
                    title: one.title,
                    artist: one.artist,
                    app: one.app,
                    art: one.art,
                    icon: one.icon,
                    at: date(one.at),
                })
                .collect(),
            times: played
                .times
                .into_iter()
                .map(|(from, to)| TimesView {
                    from: date(from),
                    to: date(to),
                })
                .collect(),
        }
    }
    #[cfg(not(windows))]
    PlayedView::default()
}

/// How loud each part of the PC's sound is, 0 to 100.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WavePartsView {
    pub bass: u8,
    pub mid: u8,
    pub treble: u8,
    /// Beats a minute, once they are steady.
    pub beat: Option<u16>,
}

/// The PC's sound for a twelfth of a second.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WaveView {
    /// 0 to 100.
    pub level: u8,
    /// Once a second.
    pub parts: Option<WavePartsView>,
}

impl From<crate::local::wave::Step> for WaveView {
    fn from(step: crate::local::wave::Step) -> Self {
        Self {
            level: step.level,
            parts: step.parts.map(|parts| WavePartsView {
                bass: parts.bass,
                mid: parts.mid,
                treble: parts.treble,
                beat: parts.beat,
            }),
        }
    }
}

/// Only to the windows that asked with `watch_wave`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct WaveChanged(pub WaveView);

/// This window can see a Waveform: it hears `WaveChanged` for the next few
/// seconds.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn watch_wave(window: tauri::WebviewWindow) {
    #[cfg(windows)]
    crate::local::wave::watch(
        tauri::Manager::app_handle(&window),
        window.label().to_owned(),
    );
    #[cfg(not(windows))]
    let _ = window;
}

/// One of OBS' sources on Mic level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MixSourceView {
    /// Its name in OBS.
    pub name: String,
    pub muted: bool,
    /// The loudest of the last half second, -60 to 0.
    pub db: i8,
    /// How far its meter goes, 0 to 100.
    pub lit: u8,
    /// It was as loud as OBS goes in the last seconds.
    pub clips: bool,
}

/// OBS' levels for a tenth of a second.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MixView {
    pub mic: Option<MixSourceView>,
    pub desktop: Option<MixSourceView>,
    /// The first of the others that sounds.
    pub other: Option<MixSourceView>,
}

impl From<&crate::local::mixer::Mix> for MixView {
    fn from(mix: &crate::local::mixer::Mix) -> Self {
        let view = |source: &Option<crate::local::mixer::Source>| {
            source.as_ref().map(|source| MixSourceView {
                name: source.name.clone(),
                muted: source.muted,
                db: source.db,
                lit: source.lit,
                clips: source.clips,
            })
        };
        Self {
            mic: view(&mix.mic),
            desktop: view(&mix.desktop),
            other: view(&mix.other),
        }
    }
}

/// Only to the windows that asked with `watch_mix`; null when OBS isn't open.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
pub struct MixChanged(pub Option<MixView>);

/// This window can see a Mic level: it hears `MixChanged` for the next few
/// seconds. Or, with `on` false, it can't any more.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn watch_mix(window: tauri::WebviewWindow, on: bool) {
    #[cfg(windows)]
    if on {
        crate::local::mixer::watch(
            tauri::Manager::app_handle(&window),
            window.label().to_owned(),
        );
    } else {
        crate::local::mixer::leave(window.label());
    }
    #[cfg(not(windows))]
    let _ = (window, on);
}

/// Mutes one of OBS' sources, or lets it be heard; whether OBS did it.
#[tauri::command]
#[specta::specta]
async fn mute_in_obs(app: AppHandle, name: String, muted: bool) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::mixer::mute(app, &name, muted))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, name, muted);
        std::future::ready(false).await
    }
}

/// When Do not disturb began and ends; none when it has no end.
#[tauri::command]
#[specta::specta]
fn read_quiet_until() -> Option<TimesView> {
    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let date = |ms: i64| ms as f64;
    crate::local::quiet_until::read().map(|(from, to)| TimesView {
        from: date(from),
        to: date(to),
    })
}

/// Do not disturb until `to`, ms since 1970; `until` is what the clock shows
/// then, for an end that goes by the clock (`kaleo_core::wall`).
#[tauri::command]
#[specta::specta]
fn set_quiet_until(to: f64, until: Option<f64>) {
    #[allow(clippy::cast_possible_truncation, reason = "a date")]
    crate::local::quiet_until::start(to as i64, until.and_then(wall));
}

/// A local day and time a page sent (`kaleo_core::wall`); none for one past
/// what milliseconds hold exactly.
fn wall(ms: f64) -> Option<i64> {
    #[allow(clippy::cast_possible_truncation, reason = "checked")]
    (0.0..9e15).contains(&ms).then_some(ms as i64)
}

/// Which picture stands for a file on the File shelf where it has no
/// thumbnail (`kaleo_core::shelf::Glyph`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ShelfGlyph {
    File,
    Text,
    Zip,
    Image,
    Folder,
    Missing,
}

/// One file as the File shelf draws it (`kaleo_core::shelf::Item`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    /// The link: sent back to remove it.
    pub path: String,
    pub name: String,
    /// "4.8 MB", or empty for a folder or a missing file.
    pub size: String,
    /// "PDF, 4.8 MB, Downloads", or "Moved or deleted".
    pub detail: String,
    pub glyph: ShelfGlyph,
    pub missing: bool,
    /// The shell's small picture of an image, a `data:image/png` URL;
    /// none for other files and where the shell has no thumbnail.
    pub thumb: Option<String>,
}

/// The File shelf as its widget, its dock tile and its flyout draw it
/// (`kaleo_core::shelf::ShelfView`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShelfContents {
    /// Newest first.
    pub items: Vec<ShelfItem>,
    /// "4 files", "1 file", "No files".
    pub count: String,
    /// "24.9 MB in 4 files", or empty with none there.
    pub total: String,
    /// "3 files here, 1 missing", or empty with none.
    pub summary: String,
    /// The shelf's file could be neither read nor set aside: what is
    /// parked now is not kept after a restart, and the shelf says so.
    pub not_kept: bool,
    /// "The 3 oldest files came off the shelf to make room.", when the
    /// last parking went past the 100 the shelf holds; empty otherwise.
    pub made_room: String,
}

#[cfg(windows)]
impl ShelfContents {
    /// The view with each image's picture (`shelf::pictures`, in the
    /// items' order).
    fn with_pictures(view: kaleo_core::shelf::ShelfView, pictures: Vec<Option<String>>) -> Self {
        use kaleo_core::shelf::Glyph;
        let mut pictures = pictures.into_iter();
        Self {
            items: view
                .items
                .into_iter()
                .map(|item| ShelfItem {
                    thumb: pictures.next().flatten(),
                    path: item.path,
                    name: item.name,
                    size: item.size,
                    detail: item.detail,
                    glyph: match item.glyph {
                        Glyph::File => ShelfGlyph::File,
                        Glyph::Text => ShelfGlyph::Text,
                        Glyph::Zip => ShelfGlyph::Zip,
                        Glyph::Image => ShelfGlyph::Image,
                        Glyph::Folder => ShelfGlyph::Folder,
                        Glyph::Missing => ShelfGlyph::Missing,
                    },
                    missing: item.missing,
                })
                .collect(),
            count: view.count,
            total: view.total,
            summary: view.summary,
            not_kept: view.not_kept,
            made_room: view.made_room,
        }
    }
}

/// The File shelf changed: a file was parked or taken off, or it was
/// cleared. A page that shows it reads it again.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct ShelfChanged;

/// The File shelf, with what the disk says now. Off the UI thread: a link
/// to a drive that sleeps or a share that is away can take a moment.
#[tauri::command]
#[specta::specta]
async fn shelf_read() -> Option<ShelfContents> {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(|| {
        let view = crate::shelf::view();
        let pictures = crate::shelf::pictures(&view);
        ShelfContents::with_pictures(view, pictures)
    })
    .await
    .ok();
    #[cfg(not(windows))]
    None
}

/// Files were dropped on the shelf's tile or its widget: their full paths
/// are parked. Only links are kept; the files are not copied or moved.
/// Returns how many are new. Off the UI thread, as the read is.
#[tauri::command]
#[specta::specta]
async fn shelf_add(paths: Vec<String>) -> u32 {
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || crate::shelf::add(&paths))
        .await
        .map_or(0, |new| u32::try_from(new).unwrap_or(u32::MAX));
    #[cfg(not(windows))]
    {
        let _ = paths;
        0
    }
}

/// Takes one link off the File shelf. The file itself is never touched.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn shelf_remove(path: String) {
    #[cfg(windows)]
    crate::shelf::remove(&path);
    #[cfg(not(windows))]
    let _ = path;
}

/// A row of the File shelf was dragged: the file is carried to whatever
/// it is dropped on, as a copy or a link, never a move. Only a file that
/// is on the shelf is carried: the path is checked against the shelf, so
/// a page can't make the dock hand out any other file. It returns at
/// once: the drag runs on a thread of its own until the button is let
/// go, so the UI thread goes on answering. One drag at a time.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn shelf_drag(path: String) {
    #[cfg(windows)]
    crate::shelf::drag(&path);
    #[cfg(not(windows))]
    let _ = path;
}

/// Clear all on the File shelf: every link goes, no file is touched.
#[tauri::command]
#[specta::specta]
fn shelf_clear() {
    #[cfg(windows)]
    crate::shelf::clear();
}

/// Where a game comes from.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum GameStore {
    Steam,
    Epic,
    Gog,
    Xbox,
    Other,
}

/// A game on this PC.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub id: String,
    pub name: String,
    pub store: GameStore,
    /// When it was last played, ms since 1970.
    pub played: Option<f64>,
    pub installing: bool,
}

/// A game played from one time to another, ms since 1970.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GameSessionView {
    pub id: String,
    pub name: String,
    pub from: f64,
    pub to: f64,
}

#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GamesView {
    /// The last played first.
    pub games: Vec<GameView>,
    /// Those of the last eight days, the oldest first.
    pub sessions: Vec<GameSessionView>,
    /// The game that runs; its session is the last one.
    pub playing: Option<String>,
}

/// A game's picture, or only its icon.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GameArtView {
    /// A `data:` URL.
    pub url: String,
    pub icon: bool,
}

/// A game or an update that isn't all there yet.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    pub id: String,
    pub name: String,
    pub store: GameStore,
    /// Not installed before.
    pub fresh: bool,
    pub runs: bool,
    pub paused: bool,
    /// Bytes; `wanted` is 0 when the store doesn't say.
    pub had: f64,
    pub wanted: f64,
    /// Bytes a second.
    pub speed: Option<f64>,
}

/// A game started or ended: Game library and Session timer read again.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct GamesChanged;

#[cfg(windows)]
impl From<crate::local::games::Store> for GameStore {
    fn from(store: crate::local::games::Store) -> Self {
        use crate::local::games::Store;
        match store {
            Store::Steam => Self::Steam,
            Store::Epic => Self::Epic,
            Store::Gog => Self::Gog,
            Store::Xbox => Self::Xbox,
            Store::Other => Self::Other,
        }
    }
}

/// The games on this PC and when they were played.
#[tauri::command]
#[specta::specta]
async fn read_games(app: tauri::AppHandle) -> GamesView {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
        let date = |ms: i64| ms as f64;
        let view = tauri::async_runtime::spawn_blocking(|| crate::local::games::read(app))
            .await
            .unwrap_or_default();
        GamesView {
            games: view
                .games
                .into_iter()
                .map(|game| GameView {
                    id: game.id,
                    name: game.name,
                    store: game.store.into(),
                    played: game.played.map(date),
                    installing: game.installing,
                })
                .collect(),
            sessions: view
                .sessions
                .into_iter()
                .map(|one| GameSessionView {
                    id: one.id,
                    name: one.name,
                    from: date(one.from),
                    to: date(one.to),
                })
                .collect(),
            playing: view.on,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        GamesView::default()
    }
}

/// The picture of a game `read_games` or `read_downloads` told about.
#[tauri::command]
#[specta::specta]
async fn read_game_art(id: String) -> Option<GameArtView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::games::art(&id))
            .await
            .ok()
            .flatten()
            .map(|(url, icon)| GameArtView { url, icon })
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        None
    }
}

/// Starts a game `read_games` told about, or brings it to the front.
#[tauri::command]
#[specta::specta]
async fn start_game(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::games::start(&id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Opens a store's own app, on its downloads where it has a link for that.
#[tauri::command]
#[specta::specta]
async fn open_game_store(store: GameStore, downloads: bool) {
    #[cfg(windows)]
    {
        use crate::local::games::Store;
        let store = match store {
            GameStore::Steam => Store::Steam,
            GameStore::Epic => Store::Epic,
            GameStore::Gog => Store::Gog,
            GameStore::Xbox => Store::Xbox,
            GameStore::Other => Store::Other,
        };
        let open = move || crate::local::games::open_store(store, downloads);
        let _ = tauri::async_runtime::spawn_blocking(open).await;
    }
    #[cfg(not(windows))]
    let _ = (store, downloads);
}

/// The games and updates on their way, what runs first.
#[tauri::command]
#[specta::specta]
async fn read_downloads() -> Vec<DownloadView> {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_precision_loss, reason = "sizes are well below 2^53")]
        let bytes = |bytes: u64| bytes as f64;
        tauri::async_runtime::spawn_blocking(crate::local::games::installs)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|one| DownloadView {
                id: one.id,
                name: one.name,
                store: one.store.into(),
                fresh: one.fresh,
                runs: one.runs,
                paused: one.paused,
                had: bytes(one.had),
                wanted: bytes(one.wanted),
                speed: one.speed.map(bytes),
            })
            .collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// One of the lists of the user's files.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FileList {
    Downloads,
    Screenshots,
    Pinned,
    Recent,
}

#[cfg(windows)]
impl From<FileList> for crate::local::files::Which {
    fn from(list: FileList) -> Self {
        match list {
            FileList::Downloads => Self::Downloads,
            FileList::Screenshots => Self::Screenshots,
            FileList::Pinned => Self::Pinned,
            FileList::Recent => Self::Recent,
        }
    }
}

/// A file or folder of the user's.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub id: String,
    pub name: String,
    pub folder: bool,
    pub bytes: f64,
    /// When it came, was opened or was changed, ms since 1970.
    pub at: f64,
    /// The name of the folder it is in.
    pub place: Option<String>,
    /// The app that opens it; only for a recent file.
    pub app: Option<String>,
    /// What a pinned folder holds.
    pub items: Option<u32>,
    pub gone: bool,
}

/// A download a browser is still writing.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FilePartView {
    pub id: String,
    pub name: Option<String>,
    pub bytes: f64,
    /// Bytes a second.
    pub speed: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FilesView {
    pub files: Vec<FileView>,
    pub coming: Vec<FilePartView>,
    pub today: u32,
    pub today_bytes: f64,
    /// The folder's size, once it was counted.
    pub folder_bytes: Option<f64>,
    /// The folder has more files than are counted.
    pub folder_more: bool,
    /// Windows keeps no recent files, by the user's setting.
    pub off: bool,
}

/// A smaller copy of a screenshot, and the size of the real one.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ShotView {
    /// A `data:` URL.
    pub url: String,
    pub wide: u32,
    pub high: u32,
}

/// Files were dropped on the widgets, at this place on their page in
/// physical pixels. A Pinned files widget there takes them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct FilesDropped {
    pub x: f64,
    pub y: f64,
}

#[cfg(windows)]
fn files_view(files: crate::local::files::Files) -> FilesView {
    #[allow(clippy::cast_precision_loss, reason = "sizes are well below 2^53")]
    let bytes = |bytes: u64| bytes as f64;
    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let date = |ms: i64| ms as f64;
    let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    FilesView {
        files: files
            .list
            .into_iter()
            .map(|file| FileView {
                id: file.path.to_string_lossy().into_owned(),
                name: kaleo_core::outside::file(&file.path),
                folder: file.folder,
                bytes: bytes(file.bytes),
                at: date(file.at),
                place: file.path.parent().map(kaleo_core::outside::file),
                app: file.app,
                items: file.items.map(count),
                gone: file.gone,
            })
            .collect(),
        coming: files
            .coming
            .into_iter()
            .map(|part| FilePartView {
                id: part.path.to_string_lossy().into_owned(),
                name: part.name,
                bytes: bytes(part.bytes),
                speed: part.speed.map(bytes),
            })
            .collect(),
        today: count(files.today),
        today_bytes: bytes(files.today_bytes),
        folder_bytes: files.folder.map(|(size, _)| bytes(size)),
        folder_more: files.folder.is_some_and(|(_, whole)| !whole),
        off: files.off,
    }
}

/// One of the lists; `count` asks for the size of the whole folder too, and
/// `midnight` is the start of today where the user is.
#[tauri::command]
#[specta::specta]
async fn read_files(list: FileList, count: bool, midnight: f64) -> FilesView {
    #[cfg(windows)]
    {
        #[allow(clippy::cast_possible_truncation, reason = "a date in ms")]
        let midnight = midnight as i64;
        let read = move || crate::local::files::read(list.into(), count, midnight);
        tauri::async_runtime::spawn_blocking(read)
            .await
            .map(files_view)
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = (list, count, midnight);
        FilesView::default()
    }
}

/// The picture of a screenshot `read_files` told about.
#[tauri::command]
#[specta::specta]
async fn read_shot(id: String, side: u32) -> Option<ShotView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::files::picture(&id, side))
            .await
            .ok()
            .flatten()
            .map(|(url, wide, high)| ShotView { url, wide, high })
    }
    #[cfg(not(windows))]
    {
        let _ = (id, side);
        None
    }
}

/// Puts a file `read_files` told about on the clipboard.
#[tauri::command]
#[specta::specta]
async fn copy_file(id: String) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::files::copy(&id))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        false
    }
}

/// Opens a file `read_files` told about in its own app.
#[tauri::command]
#[specta::specta]
async fn open_file(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::files::open(&id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Shows a file `read_files` told about in File Explorer.
#[tauri::command]
#[specta::specta]
async fn show_file(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::files::show(&id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Opens the folder of a list.
#[tauri::command]
#[specta::specta]
async fn open_files_folder(list: FileList) {
    #[cfg(windows)]
    let _ =
        tauri::async_runtime::spawn_blocking(move || crate::local::files::open_folder(list.into()))
            .await;
    #[cfg(not(windows))]
    let _ = list;
}

/// Windows' own dialog, for files to pin.
#[tauri::command]
#[specta::specta]
async fn pick_pins() {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(crate::local::files::pin_picked).await;
}

/// Takes a file off the pinned ones. The file itself stays.
#[tauri::command]
#[specta::specta]
async fn unpin_file(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::files::unpin(&id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Pins the files that were dropped on the widgets last.
#[tauri::command]
#[specta::specta]
async fn pin_dropped() {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(crate::local::files::pin_dropped).await;
}

/// An app on this PC.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ListedAppView {
    pub id: String,
    pub name: String,
    /// In the dock, whether it runs or not.
    pub pinned: bool,
}

/// The time an app was in front in one quarter of an hour.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UsedQuarterView {
    /// When the quarter began, ms since 1970.
    pub at: f64,
    /// Its place in `apps`.
    pub app: u32,
    pub ms: u32,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UsedAppView {
    pub id: String,
    pub name: String,
}

/// Which apps were in front over the last two weeks, for how long.
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageView {
    pub apps: Vec<UsedAppView>,
    /// The oldest first.
    pub slots: Vec<UsedQuarterView>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FoundKind {
    App,
    File,
    Folder,
    /// A page of Windows Settings.
    Setting,
}

/// What a search found.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FoundView {
    pub id: String,
    pub name: String,
    /// The folder a file is in.
    pub place: Option<String>,
    pub kind: FoundKind,
}

/// What a search found among the user's files.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FoundFilesView {
    pub found: Vec<FoundView>,
    /// False when there are more files than Search reads.
    pub all: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WebSearch {
    Google,
    Bing,
    DuckDuckGo,
}

/// The built-in commands nothing else in the app does yet.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OneShot {
    Lock,
    Sleep,
    /// Empties the clipboard.
    Forget,
    /// A File Explorer window.
    Explorer,
}

#[cfg(windows)]
fn found_view(hits: Vec<crate::local::find::Hit>) -> Vec<FoundView> {
    use crate::local::find::Kind;

    hits.into_iter()
        .map(|hit| FoundView {
            id: hit.id,
            name: hit.name,
            place: hit.place,
            kind: match hit.kind {
                Kind::App => FoundKind::App,
                Kind::File => FoundKind::File,
                Kind::Folder => FoundKind::Folder,
                Kind::Setting => FoundKind::Setting,
            },
        })
        .collect()
}

/// The dock's pinned apps, then the others the Start menu lists.
#[cfg(windows)]
fn listed_apps() -> Vec<ListedAppView> {
    let apps = crate::local::launch::apps();
    let dock = get_apps();
    let pinned = dock.iter().filter(|app| app.pinned);
    let mut all: Vec<ListedAppView> = pinned
        .map(|app| ListedAppView {
            id: apps.id(&app.key).to_owned(),
            name: app.name.clone(),
            pinned: true,
        })
        .collect();
    let rest: Vec<_> = apps
        .all
        .iter()
        .filter(|app| all.iter().all(|one| one.id != app.id))
        .map(|app| ListedAppView {
            id: app.id.clone(),
            name: app.name.clone(),
            pinned: false,
        })
        .collect();
    all.extend(rest);
    all
}

#[cfg(windows)]
fn usage_view() -> UsageView {
    use crate::local::usage::QUARTER;

    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let date = |quarter: i64| (quarter * QUARTER) as f64;
    let apps = crate::local::launch::apps();
    let used = crate::local::usage::read();
    UsageView {
        slots: used
            .slots
            .iter()
            .map(|&(at, app, ms)| UsedQuarterView {
                at: date(at),
                app: u32::try_from(app).unwrap_or(u32::MAX),
                ms: u32::try_from(ms).unwrap_or(0),
            })
            .collect(),
        apps: used
            .apps
            .into_iter()
            .map(|app| UsedAppView {
                id: apps.id(&app.key).to_owned(),
                name: app.name,
            })
            .collect(),
    }
}

/// The apps on this PC, for Quick launcher.
#[tauri::command]
#[specta::specta]
async fn read_apps() -> Vec<ListedAppView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(listed_apps)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        <Vec<ListedAppView>>::default()
    }
}

/// The icon of an app `read_apps`, `read_usage` or `find_quick` told about.
#[tauri::command]
#[specta::specta]
async fn read_app_icon(id: String) -> Option<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::launch::icon(&id))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        <Option<String>>::default()
    }
}

/// Brings such an app to the front, or starts it.
#[tauri::command]
#[specta::specta]
async fn launch_app(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::launch::open(&id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// The times apps were in front; kept only while a widget needs them.
#[tauri::command]
#[specta::specta]
async fn read_usage() -> UsageView {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(usage_view)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        <UsageView>::default()
    }
}

/// Apps and pages of Windows Settings.
#[tauri::command]
#[specta::specta]
async fn find_quick(query: String) -> Vec<FoundView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::find::quick(&query))
            .await
            .map(found_view)
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = query;
        <Vec<FoundView>>::default()
    }
}

/// The user's own files, by their name.
#[tauri::command]
#[specta::specta]
async fn find_files(query: String) -> FoundFilesView {
    #[cfg(windows)]
    if let Ok(answer) =
        tauri::async_runtime::spawn_blocking(move || crate::local::find::files(&query)).await
    {
        return FoundFilesView {
            found: found_view(answer.hits),
            all: answer.all,
        };
    }
    #[cfg(not(windows))]
    let _ = query;
    FoundFilesView {
        found: Vec::new(),
        all: true,
    }
}

/// Opens what a search found.
#[tauri::command]
#[specta::specta]
async fn open_found(id: String, kind: FoundKind) {
    #[cfg(windows)]
    {
        use crate::local::find::{Kind, open};

        let kind = match kind {
            FoundKind::App => Kind::App,
            FoundKind::File => Kind::File,
            FoundKind::Folder => Kind::Folder,
            FoundKind::Setting => Kind::Setting,
        };
        let _ = tauri::async_runtime::spawn_blocking(move || open(&id, kind)).await;
    }
    #[cfg(not(windows))]
    let _ = (id, kind);
}

/// Opens the browser with the words.
#[tauri::command]
#[specta::specta]
async fn search_web(query: String, engine: WebSearch) {
    #[cfg(windows)]
    {
        use crate::local::find::{Engine, open_web};

        let engine = match engine {
            WebSearch::Google => Engine::Google,
            WebSearch::Bing => Engine::Bing,
            WebSearch::DuckDuckGo => Engine::DuckDuckGo,
        };
        let _ = tauri::async_runtime::spawn_blocking(move || open_web(&query, engine)).await;
    }
    #[cfg(not(windows))]
    let _ = (query, engine);
}

/// Runs one of the built-in commands; false when Windows didn't take it.
#[tauri::command]
#[specta::specta]
async fn run_one_shot(act: OneShot) -> bool {
    #[cfg(windows)]
    {
        use crate::local::oneshot::{Act, run};

        let act = match act {
            OneShot::Lock => Act::Lock,
            OneShot::Sleep => Act::Sleep,
            OneShot::Forget => Act::Forget,
            OneShot::Explorer => Act::Explorer,
        };
        tauri::async_runtime::spawn_blocking(move || run(act))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = act;
        false
    }
}

/// Whether the microphone is off for every app; none without one.
#[tauri::command]
#[specta::specta]
async fn read_mic() -> Option<bool> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::oneshot::muted)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        <Option<bool>>::default()
    }
}

/// Turns the microphone off for every app, or on again.
#[tauri::command]
#[specta::specta]
async fn mute_mic(muted: bool) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::oneshot::mute(muted)).await;
    #[cfg(not(windows))]
    let _ = muted;
}

/// Whether Windows' apps are dark; none with a contrast theme on.
#[tauri::command]
#[specta::specta]
async fn read_theme() -> Option<bool> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::theme::dark)
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        <Option<bool>>::default()
    }
}

/// Makes Windows dark or light, as its own switch does. It stays when the
/// app ends. Whether Windows took it.
#[tauri::command]
#[specta::specta]
async fn set_theme(dark: bool) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::theme::set(dark))
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = dark;
        false
    }
}

/// A file that isn't as in the last commit; no lines for a picture.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoChangeView {
    pub path: String,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// The commit a repository is at.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoCommitView {
    pub title: String,
    pub author: String,
    /// By the one the repository's settings name.
    pub mine: bool,
    /// ms since 1970.
    pub at: f64,
}

/// A folder git keeps track of.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoView {
    pub name: String,
    pub branch: String,
    /// Not on any branch.
    pub loose: bool,
    /// What it is compared with.
    pub base: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    /// None when the folder is too big to look through.
    pub changed: Option<u32>,
    pub files: Vec<RepoChangeView>,
    pub last: Option<RepoCommitView>,
}

#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PortKind {
    Web,
    Database,
    Other,
}

/// A program that waits for connections.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PortView {
    pub port: u16,
    pub pid: u32,
    pub program: String,
    pub runs: Option<String>,
    pub project: Option<String>,
    /// When it was started, ms since 1970.
    pub since: Option<f64>,
    pub kind: PortKind,
    pub dev: bool,
    pub windows: bool,
}

/// The tokens of a quarter of an hour.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeQuarterView {
    /// ms since 1970.
    pub at: f64,
    pub tokens: f64,
    pub cached: f64,
}

/// The five hours going on.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeBlockView {
    pub from: f64,
    pub to: f64,
    pub tokens: f64,
    pub cached: f64,
}

/// What Claude Code used on this PC over two weeks.
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeView {
    pub found: bool,
    pub quarters: Vec<ClaudeQuarterView>,
    pub block: Option<ClaudeBlockView>,
}

#[cfg(windows)]
fn repo_view(repo: crate::local::git::Repo) -> RepoView {
    let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let last = repo.last.map(|last| RepoCommitView {
        title: last.title,
        author: last.author,
        mine: last.mine,
        at: (last.at * 1000) as f64,
    });
    RepoView {
        name: repo.name,
        branch: repo.branch,
        loose: repo.loose,
        base: repo.base,
        ahead: repo.apart.map(|(ahead, _)| count(ahead)),
        behind: repo.apart.map(|(_, behind)| count(behind)),
        changed: repo.changed.map(count),
        files: repo
            .files
            .into_iter()
            .map(|file| RepoChangeView {
                path: file.path,
                added: file.lines.map(|(added, _)| count(added)),
                removed: file.lines.map(|(_, removed)| count(removed)),
            })
            .collect(),
        last,
    }
}

#[cfg(windows)]
fn port_view(port: crate::local::ports::Port) -> PortView {
    use crate::local::ports::Kind;

    #[allow(clippy::cast_precision_loss, reason = "dates are well below 2^53")]
    let since = port.since.map(|since| since as f64);
    PortView {
        port: port.number,
        pid: port.pid,
        program: port.program,
        runs: port.runs,
        project: port.project,
        since,
        kind: match port.kind {
            Kind::Web => PortKind::Web,
            Kind::Database => PortKind::Database,
            Kind::Other => PortKind::Other,
        },
        dev: port.dev,
        windows: port.windows,
    }
}

#[cfg(windows)]
#[allow(
    clippy::cast_precision_loss,
    reason = "dates and counts are well below 2^53"
)]
fn claude_view(reading: crate::local::claude::Reading) -> ClaudeView {
    ClaudeView {
        found: reading.found,
        quarters: reading
            .quarters
            .into_iter()
            .map(|(at, took)| ClaudeQuarterView {
                at: at as f64,
                tokens: took.tokens as f64,
                cached: took.cached as f64,
            })
            .collect(),
        block: reading.block.map(|block| ClaudeBlockView {
            from: block.from as f64,
            to: block.to as f64,
            tokens: block.took.tokens as f64,
            cached: block.took.cached as f64,
        }),
    }
}

/// The state of the repositories these folders are in; git isn't run.
#[tauri::command]
#[specta::specta]
async fn read_repos(folders: Vec<String>) -> Vec<Option<RepoView>> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || {
            let folders: Vec<_> = folders.into_iter().map(Into::into).collect();
            crate::local::git::read(&folders)
                .into_iter()
                .map(|repo| repo.map(repo_view))
                .collect()
        })
        .await
        .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = folders;
        <Vec<Option<RepoView>>>::default()
    }
}

/// Lets the user pick a folder in Windows' own dialog.
#[tauri::command]
#[specta::specta]
async fn pick_repo() -> Option<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            crate::local::files::pick_folder("Choose a Git project", "Choose")
        })
        .await
        .ok()
        .and_then(Result::ok)
        .flatten()
        .map(|folder| folder.to_string_lossy().into_owned())
    }
    #[cfg(not(windows))]
    {
        <Option<String>>::default()
    }
}

/// The programs that wait for connections.
#[tauri::command]
#[specta::specta]
async fn read_ports() -> Vec<PortView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::ports::read)
            .await
            .map(|ports| ports.into_iter().map(port_view).collect())
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        <Vec<PortView>>::default()
    }
}

/// Opens the page of a port on this PC in the browser.
#[tauri::command]
#[specta::specta]
async fn open_port(port: u16) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::ports::open(port)).await;
    #[cfg(not(windows))]
    let _ = port;
}

/// What Claude Code used on this PC, from the logs it keeps itself.
#[tauri::command]
#[specta::specta]
async fn read_claude() -> ClaudeView {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::claude::read)
            .await
            .map(claude_view)
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        <ClaudeView>::default()
    }
}

/// Something the user copied: the start of its text, to show.
#[derive(Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClipView {
    pub id: u32,
    pub text: String,
    /// There is more than the text here.
    pub cut: bool,
    /// ms since 1970.
    pub at: f64,
    pub pinned: bool,
}

/// Clipboard history, the last one first. It is only ever in memory.
#[derive(Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ClipsView {
    pub paused: bool,
    /// How many there are, found or not.
    pub kept: u32,
    /// No more can be pinned.
    pub full: bool,
    pub clips: Vec<ClipView>,
}

/// Something was copied, pinned, paused or cleared: `read_clips` again. It
/// says nothing of what.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct ClipsChanged;

#[cfg(windows)]
pub fn clips_changed(app: &AppHandle) {
    if let Err(err) = ClipsChanged.emit(app) {
        tracing::warn!(%err, "clipboard history: the pages were not told");
    }
}

/// What was copied while a Clipboard history widget is out, with all the
/// words of `search` in it.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn read_clips(search: String) -> ClipsView {
    #[cfg(windows)]
    {
        let clips = crate::local::clips::read(&search);
        #[allow(clippy::cast_precision_loss)] // Milliseconds since 1970.
        ClipsView {
            paused: clips.paused,
            kept: u32::try_from(clips.kept).unwrap_or(u32::MAX),
            full: clips.full,
            clips: clips
                .shown
                .into_iter()
                .map(|clip| ClipView {
                    id: clip.id,
                    text: clip.text,
                    cut: clip.cut,
                    at: clip.at as f64,
                    pinned: clip.pinned,
                })
                .collect(),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = search;
        ClipsView::default()
    }
}

/// Puts one back on the clipboard, whole. Whether Windows took it.
#[tauri::command]
#[specta::specta]
async fn copy_clip(id: u32) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::clips::copy(id))
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        false
    }
}

/// A pinned one stays when newer ones push the others out.
#[tauri::command]
#[specta::specta]
async fn pin_clip(app: tauri::AppHandle, id: u32, pinned: bool) {
    #[cfg(windows)]
    {
        let _ = tauri::async_runtime::spawn_blocking(move || crate::local::clips::pin(id, pinned))
            .await;
        clips_changed(&app);
    }
    #[cfg(not(windows))]
    let _ = (app, id, pinned);
}

/// Whether the clipboard history is paused, and nothing of what it holds:
/// the widget library says what a waiting widget goes on doing.
#[tauri::command]
#[specta::specta]
fn clips_paused() -> bool {
    #[cfg(windows)]
    {
        crate::local::clips::paused()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Keeps nothing that is copied, until it is resumed.
#[tauri::command]
#[specta::specta]
async fn pause_clips(app: tauri::AppHandle, paused: bool) {
    #[cfg(windows)]
    {
        let _ =
            tauri::async_runtime::spawn_blocking(move || crate::local::clips::pause(paused)).await;
        clips_changed(&app);
    }
    #[cfg(not(windows))]
    let _ = (app, paused);
}

/// Forgets all of them, the pinned ones too.
#[tauri::command]
#[specta::specta]
async fn clear_clips(app: tauri::AppHandle) {
    #[cfg(windows)]
    {
        let _ = tauri::async_runtime::spawn_blocking(crate::local::clips::clear).await;
        clips_changed(&app);
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// A container of the Docker engine on this PC.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ContainerView {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Docker Compose's project, and what it calls this one in it.
    pub project: Option<String>,
    pub service: Option<String>,
    pub running: bool,
    /// The ports of this PC that lead to it.
    pub ports: Vec<u16>,
    /// 0 to 100 of all the PC's processors; none until it was read twice.
    pub cpu: Option<f64>,
    /// In bytes.
    pub memory: Option<f64>,
}

/// The containers on this PC, the running ones first; none if no engine
/// answers. They are only read.
#[tauri::command]
#[specta::specta]
async fn read_docker() -> Option<Vec<ContainerView>> {
    #[cfg(windows)]
    {
        let all = crate::local::docker::read().await?;
        #[allow(clippy::cast_precision_loss)] // Bytes of memory.
        Some(
            all.into_iter()
                .map(|one| ContainerView {
                    id: one.id,
                    name: one.name,
                    image: one.image,
                    project: one.project,
                    service: one.service,
                    running: one.running,
                    ports: one.ports,
                    cpu: one.cpu,
                    memory: one.memory.map(|bytes| bytes as f64),
                })
                .collect(),
        )
    }
    #[cfg(not(windows))]
    None
}

/// What Ruler measured last, in pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MeasureView {
    pub width: u32,
    pub height: u32,
}

/// The user measured something.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct RulerChanged(pub MeasureView);

#[cfg(windows)]
impl From<crate::local::ruler::Measure> for MeasureView {
    fn from(measure: crate::local::ruler::Measure) -> Self {
        Self {
            width: measure.width,
            height: measure.height,
        }
    }
}

#[cfg(windows)]
pub fn ruler_changed(app: &AppHandle, measure: crate::local::ruler::Measure) {
    if let Err(err) = RulerChanged(measure.into()).emit(app) {
        tracing::warn!(%err, "ruler: the pages were not told");
    }
}

#[tauri::command]
#[specta::specta]
fn read_ruler() -> Option<MeasureView> {
    #[cfg(windows)]
    {
        crate::local::ruler::last().map(Into::into)
    }
    #[cfg(not(windows))]
    None
}

/// Lets the user drag over something on the screen; `RulerChanged` says how
/// large it is.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn measure(app: AppHandle) {
    #[cfg(windows)]
    crate::local::ruler::measure(&app);
    #[cfg(not(windows))]
    let _ = app;
}

/// Reference image, as it is shown now.
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceView {
    /// The file's name without its ending; none until one was picked.
    pub name: Option<String>,
    /// Another one for another file, for `read_reference_picture`.
    pub key: String,
    /// 15 to 100.
    pub opacity: u8,
    /// Clicks go to what is under it.
    pub through: bool,
    /// Above every other window.
    pub top: bool,
    /// On the screen now.
    pub shown: bool,
}

/// The picture or how it is shown changed: `read_reference` again.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct ReferenceChanged;

#[cfg(windows)]
pub fn reference_changed(app: &AppHandle) {
    if let Err(err) = ReferenceChanged.emit(app) {
        tracing::warn!(%err, "reference image: the pages were not told");
    }
}

#[tauri::command]
#[specta::specta]
fn read_reference() -> Option<ReferenceView> {
    #[cfg(windows)]
    {
        crate::local::reference::current().map(|now| ReferenceView {
            name: now
                .path
                .as_deref()
                .and_then(std::path::Path::file_stem)
                .map(|name| name.to_string_lossy().into_owned()),
            key: now
                .path
                .as_deref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            opacity: now.opacity,
            through: now.through,
            top: now.top,
            shown: now.shown,
        })
    }
    #[cfg(not(windows))]
    None
}

/// Ruler's shortcut on or off. Whether it works now.
#[tauri::command]
#[specta::specta]
async fn arm_ruler(app: AppHandle, on: bool) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::ruler::hold(&app, on))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, on);
        false
    }
}

/// Reference image's shortcut on or off. Whether it works now.
#[tauri::command]
#[specta::specta]
async fn arm_reference(app: AppHandle, on: bool) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::reference::hold(&app, on))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, on);
        false
    }
}

/// A small copy of the picture, its longer side `side`, as a `data:` URL.
#[tauri::command]
#[specta::specta]
async fn read_reference_picture(side: u32) -> Option<String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::reference::thumb(side))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = side;
        None
    }
}

/// Windows' own dialog for one picture. False when it can't be read.
#[tauri::command]
#[specta::specta]
async fn pick_reference(app: AppHandle) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::reference::pick(&app))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}

/// Takes the picture just dropped. False when there was none.
#[tauri::command]
#[specta::specta]
async fn drop_reference(app: AppHandle) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::reference::drop_here(&app))
            .await
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}

/// How the picture is shown; what is null stays as it is.
#[derive(Debug, Clone, Copy, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceChange {
    pub opacity: Option<u8>,
    pub through: Option<bool>,
    pub top: Option<bool>,
    pub shown: Option<bool>,
}

/// Changes how the picture is shown.
#[tauri::command]
#[specta::specta]
async fn set_reference(app: AppHandle, to: ReferenceChange) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || {
        crate::local::reference::set(&app, to.opacity, to.through, to.top, to.shown);
    })
    .await;
    #[cfg(not(windows))]
    let _ = (app, to);
}

/// A list of the user's that a local widget keeps in a file on this PC.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum KeptList {
    Pins,
    Usage,
    Games,
    Played,
    Exports,
    Reference,
}

/// Whether another program held the list's file for so long that this run
/// goes without it, and the widget has to say so. Answers once that is
/// known, after three seconds at most.
#[tauri::command]
#[specta::specta]
async fn list_unread(list: KeptList) -> bool {
    use crate::local::List;

    let list = match list {
        KeptList::Pins => List::Pins,
        KeptList::Usage => List::Usage,
        KeptList::Games => List::Games,
        KeptList::Played => List::Played,
        KeptList::Exports => List::Exports,
        KeptList::Reference => List::Reference,
    };
    tauri::async_runtime::spawn_blocking(move || crate::local::unread(list))
        .await
        .unwrap_or_default()
}

/// How far a file is that an app writes.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ExportState {
    Writing,
    /// Not grown for ten seconds, and still open.
    Paused,
    Done,
}

/// A file that an app writes, or wrote today, in a watched folder.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportView {
    pub id: u32,
    pub name: String,
    pub bytes: f64,
    /// Bytes a second; none until it can be told.
    pub speed: Option<f64>,
    pub state: ExportState,
    /// Milliseconds since 1970; `ended` is 0 until it is done.
    pub started: f64,
    pub ended: f64,
    /// Done, and the user has seen it.
    pub dismissed: bool,
}

/// A folder that Export progress watches.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportFolder {
    pub id: String,
    pub name: String,
    pub gone: bool,
}

/// A file, or a folder that is watched, changed: `read_exports` again.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type, Event)]
pub struct ExportsChanged;

#[cfg(windows)]
pub fn exports_changed(app: &AppHandle) {
    if let Err(err) = ExportsChanged.emit(app) {
        tracing::warn!(%err, "export progress: the pages were not told");
    }
}

#[cfg(windows)]
#[allow(clippy::cast_precision_loss)] // Bytes and milliseconds.
fn export_view(file: &crate::local::exports::Shown) -> ExportView {
    use crate::local::exports::State;
    ExportView {
        id: file.id,
        name: kaleo_core::outside::file(&file.path),
        bytes: file.bytes as f64,
        speed: file.speed.map(|speed| speed as f64),
        state: match file.state {
            State::Seen | State::Writing => ExportState::Writing,
            State::Paused => ExportState::Paused,
            State::Done => ExportState::Done,
        },
        started: file.started as f64,
        ended: file.ended as f64,
        dismissed: file.dismissed,
    }
}

/// The files being written, the newest first, and then those done today.
#[tauri::command]
#[specta::specta]
async fn read_exports() -> Vec<ExportView> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::exports::read)
            .await
            .map(|all| all.iter().map(export_view).collect())
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// The folders Export progress watches.
#[tauri::command]
#[specta::specta]
async fn read_export_folders() -> Vec<ExportFolder> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(crate::local::exports::folders)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|folder| ExportFolder {
                // A drive has no name but its letter.
                name: kaleo_core::outside::file(&folder.path),
                id: folder.path.to_string_lossy().into_owned(),
                gone: folder.gone,
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Windows' own dialog for one more folder to watch.
#[tauri::command]
#[specta::specta]
async fn add_export_folder() {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(crate::local::exports::add_folder).await;
}

/// Watches this folder no longer; nothing in it changes.
#[tauri::command]
#[specta::specta]
async fn remove_export_folder(id: String) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || {
        crate::local::exports::remove_folder(std::path::Path::new(&id));
    })
    .await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Shows the file in its folder; without one, the first folder.
#[tauri::command]
#[specta::specta]
async fn show_export(id: Option<u32>) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::exports::show(id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// The user has seen that this one is done.
#[tauri::command]
#[specta::specta]
async fn dismiss_export(id: u32) {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(move || crate::local::exports::dismiss(id)).await;
    #[cfg(not(windows))]
    let _ = id;
}

/// Connects or disconnects headphones or a speaker.
#[tauri::command]
#[specta::specta]
async fn link_device(id: u32, on: bool) -> bool {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || crate::local::bluetooth::link(id, on))
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = (id, on);
        false
    }
}

/// A widget's text field wants typing: the widgets window takes the
/// keyboard. On the main thread, with the widgets' state.
#[tauri::command]
#[specta::specta]
fn widgets_take_keyboard() {
    #[cfg(windows)]
    crate::widgets::take_keyboard();
}

/// A right-click on a widget's tile in the dock (or the menu key on it):
/// "Unpin from dock", beside the tile (`anchor`, in the dock window).
#[tauri::command]
#[specta::specta]
fn open_dock_widget_menu(id: u32, anchor: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::widgets::open_dock_menu(id, anchor, keyboard);
    #[cfg(not(windows))]
    let _ = (id, anchor, keyboard);
}

/// A right-click on a widget: its menu, at the pointer. From the menu key,
/// on the widget.
#[tauri::command]
#[specta::specta]
fn open_widget_menu(id: u32, keyboard: bool) {
    #[cfg(windows)]
    crate::widgets::open_menu(id, keyboard);
    #[cfg(not(windows))]
    let _ = (id, keyboard);
}

/// A menu opened, or closed (`None`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct MenuChanged(pub Option<MenuView>);

#[tauri::command]
#[specta::specta]
fn get_menu() -> Option<MenuView> {
    #[cfg(windows)]
    return menu::current();
    #[cfg(not(windows))]
    None
}

/// The menu's UI painted menu `seq`.
#[tauri::command]
#[specta::specta]
fn menu_drawn(seq: u32) {
    #[cfg(windows)]
    menu::drawn(seq);
    #[cfg(not(windows))]
    let _ = seq;
}

/// The menu's answer: the row chosen, or `null` (Esc).
#[tauri::command]
#[specta::specta]
fn menu_choose(seq: u32, id: Option<u32>) {
    #[cfg(windows)]
    menu::choose(seq, id);
    #[cfg(not(windows))]
    let _ = (seq, id);
}

/// A press on the dock (not a right-click): an open menu closes (but not
/// "More apps" for a press on its button, whose click closes it), and an
/// open panel unless the press is on what opened it (`opener`, a tile or
/// the chevron, whose click closes it), or on an app's icon (`on_icon`)
/// while Hidden icons is open. Windows' own Start closes too.
#[tauri::command]
#[specta::specta]
fn dock_pressed(on_icon: bool, opener: Option<PanelOpener>) {
    #[cfg(windows)]
    {
        // Windows' Start and search go, as they do for a press on the
        // taskbar: open, they keep the keyboard from what the click opens
        // and lie over it (KD-675). Another app's tray icon opens that app's
        // own window or menu, which closes them by itself.
        if !on_icon && opener != Some(PanelOpener::Start) {
            crate::apps::close_start();
        }
        menu::dock_pressed(opener);
        crate::panel::dock_pressed(on_icon, opener.and_then(crate::panel::Opener::of));
    }
    #[cfg(not(windows))]
    let _ = (on_icon, opener);
}

/// What in the dock opens a panel: one of our tiles or the chevron before
/// other apps' icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PanelOpener {
    Battery,
    Wifi,
    Sound,
    Clock,
    Overflow,
    /// The dock's Search button.
    Search,
    /// The tray's bell.
    Bell,
    /// The File shelf's tile in the dock.
    Shelf,
    /// The tray's language tile.
    Language,
    /// The "More apps" button, which opens a menu.
    MoreApps,
    /// The "+3" tile, which opens a menu of the widgets without room.
    MoreWidgets,
    /// The Start button, which opens Windows' own Start: a press on it
    /// leaves that to its click.
    Start,
}

/// The Start button: opens the Start menu, as the Windows key does, and
/// closes it when it is open.
#[tauri::command]
#[specta::specta]
fn open_start() {
    #[cfg(windows)]
    crate::apps::open_start();
}

/// The strip at the dock's far end: every window out of the way, and with
/// a second click back, as Win+D does.
#[tauri::command]
#[specta::specta]
fn show_desktop() {
    #[cfg(windows)]
    crate::apps::show_desktop();
}

/// The dock's Search button (or Enter on it): Start search opens above
/// the dock, lined up with the Start button (`start`, its slot in the dock
/// window), and takes the keyboard; or closes if it is open.
#[tauri::command]
#[specta::specta]
fn open_search(start: PxRect, keyboard: bool) {
    #[cfg(windows)]
    crate::panel::toggle(crate::panel::Opener::Search, start, keyboard, true);
    #[cfg(not(windows))]
    let _ = (start, keyboard);
}

/// An app in Start search's results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchApp {
    /// Echo it in `searchChoose`: `dock:` and the dock's key for an app
    /// the dock shows, `start:` and its Start ID for any other.
    pub id: String,
    pub name: String,
    /// Its icon's key: the dock's (in `getAppIcons`) for an app the dock
    /// shows, else one `searchIcons` loads.
    pub icon: String,
    /// Its open windows, oldest first. Empty: not running.
    pub windows: Vec<DockWindowInfo>,
    /// A Store or packaged app: it can't run as administrator and has no
    /// program to show in File Explorer.
    pub packaged: bool,
    /// Its program is known: "Open file location" shows it.
    pub located: bool,
    /// Pinned to the dock in the Scene that is on: its menu says "Unpin
    /// from dock", else "Pin to dock".
    pub pinned: bool,
}

/// A window whose title matches, of an app whose name doesn't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchWindowHit {
    pub window: DockWindowInfo,
    /// Its app's name and icon key.
    pub app: String,
    pub icon: String,
}

/// A query that is a calculation (Figma "Quick action - calculation").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchCalc {
    /// The query written out: `128 × 12`.
    pub expression: String,
    /// The result in the user's format: `1,536`.
    pub result: String,
    /// What Enter copies: the result without thousands marks.
    pub copy: String,
}

/// What a query finds, best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub query: String,
    pub calc: Option<SearchCalc>,
    /// Apps whose name matches; with an empty query the dock's pinned
    /// apps, or every app A to Z (`all`).
    pub apps: Vec<SearchApp>,
    pub windows: Vec<SearchWindowHit>,
    /// The Start menu's list has been read: until then only the dock's
    /// apps are searched (`SearchIndexChanged` says when it is).
    pub ready: bool,
    /// How tall search can be, in CSS px, from the dock to the screen's
    /// far edge.
    pub room: f64,
}

/// What Enter (or a click) in Start search does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SearchChoice {
    /// Open the app: its last used window comes forward, or it starts.
    Open { id: String },
    /// Start another copy of it.
    NewWindow { id: String },
    /// Start it as administrator (Windows asks first).
    Elevated { id: String },
    /// Show its program in File Explorer.
    Location { id: String },
    /// Bring this window forward.
    Window { id: String },
    /// Copy a calculation's result.
    Copy { text: String },
    /// "Pin to dock" in the app's menu. Search stays open.
    Pin { id: String },
    /// "Unpin from dock" in the app's menu. Search stays open.
    Unpin { id: String },
}

/// What Start search's query finds now. `all`: with an empty query, every
/// app A to Z rather than the pinned ones.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn search_query(query: String, all: bool) -> SearchResults {
    #[cfg(windows)]
    {
        crate::search::query(&query, all)
    }
    #[cfg(not(windows))]
    {
        let _ = all;
        SearchResults {
            query,
            calc: None,
            apps: Vec::new(),
            windows: Vec::new(),
            ready: true,
            room: 0.0,
        }
    }
}

/// Icons for the results on screen (`SearchIconsAdded`), by icon key.
#[tauri::command]
#[specta::specta]
#[cfg_attr(not(windows), allow(clippy::needless_pass_by_value))] // Tauri passes command arguments by value.
fn search_icons(keys: Vec<String>) {
    #[cfg(windows)]
    crate::search::icons(keys);
    #[cfg(not(windows))]
    let _ = keys;
}

/// Enter or a click in Start search: search closes and this happens.
#[tauri::command]
#[specta::specta]
#[cfg_attr(not(windows), allow(clippy::needless_pass_by_value))] // Tauri passes command arguments by value.
fn search_choose(choice: SearchChoice) {
    #[cfg(windows)]
    crate::search::choose(choice);
    #[cfg(not(windows))]
    let _ = choice;
}

/// The Start menu's list was read again: search asks again.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SearchIndexChanged;

/// Icons `searchIcons` asked for, as they load.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SearchIconsAdded(pub Vec<AppIcon>);

/// A rectangle in physical pixels from the top left of the window it
/// belongs to (the UI divides by `devicePixelRatio`, as for the placement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// One window in the previews: its tile, and where DWM draws its live
/// thumbnail (the UI leaves that part clear).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PreviewTile {
    pub id: String,
    pub title: String,
    /// It is minimised and Windows has no picture of it: the app's icon is
    /// in the thumbnail's place.
    pub minimized: bool,
    pub frame: PxRect,
    pub thumb: PxRect,
    /// Wholly in view: its thumbnail is drawn. A tile scrolled off (or
    /// peeking in at a side) shows the app's icon in its place.
    pub shown: bool,
}

/// The previews of one app's windows. `seq` changes with every layout; the
/// UI answers `preview_drawn(seq)` once it has painted it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WindowPreview {
    pub seq: u32,
    pub key: String,
    pub name: String,
    pub tiles: Vec<PreviewTile>,
    /// With more windows than fit: the first tile in view, and how many
    /// are. The card scrolls by whole tiles.
    pub first: u32,
    pub visible: u32,
    pub look: GlassLook,
}

/// The previews changed, or closed (`None`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct PreviewChanged(pub Option<WindowPreview>);

/// The pointer rested on an app with open windows: show their previews
/// next to `anchor`, the app's slot in the dock window.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn show_preview(key: String, anchor: PxRect) {
    #[cfg(windows)]
    crate::preview::show(key, anchor);
    #[cfg(not(windows))]
    let _ = (key, anchor);
}

/// The pointer left the app (or the previews): close them soon, unless it
/// arrives on them or on another app first.
#[tauri::command]
#[specta::specta]
fn hide_preview() {
    tracing::debug!("previews: the dock's pointer left an app or clicked");
    #[cfg(windows)]
    crate::preview::hide_soon();
}

/// The previews' UI painted layout `seq`: time to show the window and
/// its thumbnails.
#[tauri::command]
#[specta::specta]
fn preview_drawn(seq: u32) {
    #[cfg(windows)]
    crate::preview::drawn(seq);
    #[cfg(not(windows))]
    let _ = seq;
}

/// The pointer is on the previews (`true`) or left them.
#[tauri::command]
#[specta::specta]
fn set_preview_hovered(on: bool) {
    #[cfg(windows)]
    crate::preview::set_hovered(on);
    #[cfg(not(windows))]
    let _ = on;
}

/// Scrolls the previews so tile `first` is the first in view (kept in
/// range).
#[tauri::command]
#[specta::specta]
fn scroll_preview(first: u32) {
    #[cfg(windows)]
    crate::preview::scroll(first);
    #[cfg(not(windows))]
    let _ = first;
}

/// The previews on screen now, for a previews UI that (re)loads. When it is
/// the popups' page that asks, it can draw them from now on: a rest or a
/// click on an app from before then opens them (`preview::page_loaded`).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn get_preview(window: tauri::WebviewWindow) -> Option<WindowPreview> {
    #[cfg(windows)]
    {
        if window.label() == crate::popups::LABEL {
            crate::preview::page_loaded();
        }
        crate::preview::current()
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

/// Brings one window forward (a click on its preview).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn focus_window(id: String) {
    #[cfg(windows)]
    crate::preview::focus(&id);
    #[cfg(not(windows))]
    let _ = id;
}

/// Asks one window to close, as its close button would (`WM_CLOSE`: the
/// app may ask to save first). Peek ends, so nothing covers what it asks.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn close_window(id: String) {
    #[cfg(windows)]
    {
        crate::preview::peek(None);
        crate::apps::close_window(&id);
    }
    #[cfg(not(windows))]
    let _ = id;
}

/// The pointer rests on the preview of window `id`, or left the previews'
/// tiles (`None`): Peek shows that window after a moment, or ends.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn peek_preview(id: Option<String>) {
    #[cfg(windows)]
    crate::preview::peek(id);
    #[cfg(not(windows))]
    let _ = id;
}

/// The core's copy of the placement: the single source of truth.
#[derive(Default)]
pub struct PlacementState(pub Mutex<DockPlacement>);

/// Updates the placement and tells the UI, only if it changed.
pub fn publish_placement<R: Runtime>(app: &AppHandle<R>, placement: DockPlacement) {
    let state = app.state::<PlacementState>();
    let Ok(mut current) = state.0.lock() else {
        return;
    };
    if *current != placement {
        *current = placement;
        let _ = DockPlacementChanged(placement).emit(app);
    }
}

/// The pointer entered (`true`) or left (`false`) the dock.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_dock_active<R: Runtime>(app: AppHandle<R>, active: bool) {
    crate::memory::set_active(&app, active);
    #[cfg(windows)]
    crate::dock::pointer(&app, active);
}

/// The user is using this page (`src/used.ts`): a key, a press, the wheel or
/// the pointer moving over it. Memory goes back 10 s after the last use.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn page_used<R: Runtime>(app: AppHandle<R>) {
    crate::memory::used(&app);
}

/// What the dock draws beyond its glass, into the room for magnified
/// icons: the window shows and takes the pointer only there and on the
/// glass, so a click in the clear room above the icons reaches the window
/// behind. `lifted`: a drag lifts something into the room, and the whole
/// window takes the pointer until it lands. `icons`: the magnified icons,
/// in physical pixels from the window's top left.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_dock_raised<R: Runtime>(app: AppHandle<R>, lifted: bool, icons: Vec<PxRect>) {
    #[cfg(windows)]
    crate::dock::set_raised(
        &app,
        lifted,
        icons
            .into_iter()
            .map(|icon| kaleo_core::appbar::Rect {
                left: icon.x,
                top: icon.y,
                right: icon.x.saturating_add(icon.width),
                bottom: icon.y.saturating_add(icon.height),
            })
            .collect(),
    );
    #[cfg(not(windows))]
    let _ = (app, lifted, icons);
}

/// The pointer arrived and the dock drew its first frame `latency_us`
/// microseconds after the input event. Logged locally (never sent
/// anywhere): it shows whether the Low memory target when idle makes the
/// first hover feel slow.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn report_hover_frame<R: Runtime>(app: AppHandle<R>, latency_us: u32) {
    crate::memory::hover_drawn(&app);
    let from_low = crate::memory::entered_from_low(&app);
    let ms = f64::from(latency_us) / 1000.0;
    if from_low {
        tracing::info!(hover_first_frame_ms = ms, from_low, "hover");
    } else {
        tracing::debug!(hover_first_frame_ms = ms, from_low, "hover");
    }
}

/// The dock's page in its window: the size of the box the glass is placed
/// in as the page lays it out (`box_*`, CSS px with their fraction), what
/// the browser's two other measures say (`visual_*`, `inner_*`), the
/// scale, and how far that box reaches past the window's right and bottom
/// sides (`beyond_*`, CSS px; below 0 where it ends short). Sent when any
/// of it changes and logged, so a glass that stands a pixel off its place
/// at a scale like 125% can be explained from the log (KD-265).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PageFit {
    pub box_width: f64,
    pub box_height: f64,
    pub visual_width: f64,
    pub visual_height: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub ratio: f64,
    pub window_width_px: i32,
    pub window_height_px: i32,
    pub beyond_right: f64,
    pub beyond_bottom: f64,
}

/// See [`PageFit`]. Logged locally, never sent anywhere.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn report_page_fit(fit: PageFit) {
    tracing::info!(
        box_width = fit.box_width,
        box_height = fit.box_height,
        visual_width = fit.visual_width,
        visual_height = fit.visual_height,
        inner_width = fit.inner_width,
        inner_height = fit.inner_height,
        ratio = fit.ratio,
        window_width_px = fit.window_width_px,
        window_height_px = fit.window_height_px,
        beyond_right = fit.beyond_right,
        beyond_bottom = fit.beyond_bottom,
        "dock: the page in its window"
    );
}

/// Whether the dock follows reduced motion (Windows' animation effects
/// off): then it does not magnify and slides jump. Sent at start and on
/// change, and logged, so a dock that does not magnify can be explained.
#[tauri::command]
#[specta::specta]
fn report_motion(reduced: bool) {
    if reduced {
        tracing::info!(
            reduced,
            "motion: Windows' animation effects are off, so the dock does not magnify"
        );
    } else {
        tracing::info!(reduced, "motion: animation effects are on");
    }
}

/// How far from the dock's end its tray begins, in physical pixels: what the
/// wallpaper is judged under. Sent at start and when the tray's length
/// changes.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn report_tray(app: AppHandle, px: i32) {
    #[cfg(windows)]
    if crate::glass::tray_begins(px) {
        crate::tone::settle_dock(&app, None);
    }
    #[cfg(not(windows))]
    let _ = (app, px);
}

/// Where the dock's texts are; what stands right behind each of them comes
/// back, and again (`DockPatchesChanged`) whenever that changes. Sent at
/// start and when a text comes, goes or moves (KD-479).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn report_dock_texts(texts: glass::DockTexts) -> glass::DockPatches {
    #[cfg(windows)]
    return crate::glass::dock_texts(texts);
    #[cfg(not(windows))]
    glass::DockPatches {
        nth: texts.nth,
        tone: glass::ToneName::Auto,
        turn: 0,
        patches: vec![None; texts.boxes.len()],
    }
}

/// The glass finished its move (see `DockPlacement::move_px`) and is now
/// anchored to the side of the window that stays put.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn dock_settled<R: Runtime>(app: AppHandle<R>) {
    #[cfg(windows)]
    crate::dock::settled(&app);
    #[cfg(not(windows))]
    let _ = app;
}

/// The glass finished sliding out past the screen edge (`hidden`) or back
/// in (see `DockPlacement::hidden`).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn dock_slid<R: Runtime>(app: AppHandle<R>, hidden: bool) {
    #[cfg(windows)]
    crate::dock::slid(&app, hidden);
    #[cfg(not(windows))]
    let _ = (app, hidden);
}

/// The UI drew a frame (two animation frames passed since it began). Returns
/// whether the dock now counts as on screen and drawn; `false` asks the UI
/// to draw another frame and report again. Only once it counts is the
/// Windows taskbar hidden (`dock::frame_drawn`), and that moment is the
/// start-up time CI reads.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
async fn dock_ready<R: Runtime>(app: AppHandle<R>) -> bool {
    #[cfg(windows)]
    {
        let (answer, counted) = tokio::sync::oneshot::channel();
        let asked = app.run_on_main_thread(move || {
            let _ = answer.send(crate::dock::frame_drawn());
        });
        let counted = asked.is_ok() && counted.await.unwrap_or(false);
        if counted {
            // Idle from the start: memory goes Low unless the pointer arrives.
            crate::memory::set_active(&app, false);
        }
        counted
    }
    #[cfg(not(windows))]
    {
        crate::memory::set_active(&app, false);
        crate::startup_step(crate::StartupStep::Painted);
        true
    }
}

#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn get_dock_placement(state: State<'_, PlacementState>) -> DockPlacement {
    state
        .0
        .lock()
        .map_or_else(|_| DockPlacement::default(), |placement| *placement)
}

/// Opens the dock's own menu, at the pointer or from the keyboard.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn open_dock_menu(app: AppHandle, keyboard: bool) {
    #[cfg(windows)]
    menu::open_dock_menu(&app, keyboard);
    #[cfg(not(windows))]
    let _ = (app, keyboard);
}

/// Runs work that waits on the apps service off the IPC callback, which
/// runs on the main thread: the service may be waiting on the main thread
/// itself.
#[cfg(windows)]
fn off_ipc_callback(work: impl FnOnce() + Send + 'static) {
    drop(tauri::async_runtime::spawn_blocking(work));
}

/// The commands and events with every type they carry, for the bindings.
/// The app itself never makes it: the types of all commands are most of a
/// megabyte, held through the whole start.
#[cfg(test)]
fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(commands())
        .events(events())
}

/// Runs the commands the UI calls: all of [`commands`], without their types.
pub fn handler() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    let commands = commands().0;
    move |invoke| commands(invoke)
}

/// The app's events, to mount as it starts.
pub fn event_mounts() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().events(events())
}

/// Every command the UI can call.
// One line per command: a list, not logic, and it grows with each step.
#[allow(clippy::too_many_lines)]
fn commands() -> tauri_specta::Commands<tauri::Wry> {
    collect_commands![
        click_app,
        click_tray_icon,
        close_window,
        peek_preview,
        dock_pressed,
        dock_ready::<tauri::Wry>,
        dock_settled::<tauri::Wry>,
        dock_slid::<tauri::Wry>,
        drag_app::<tauri::Wry>,
        drag_outside,
        drag_started::<tauri::Wry>,
        flyout_drawn,
        get_app_icons,
        get_apps,
        get_control,
        focus_window,
        get_dock_placement,
        get_drag_threshold,
        get_flyout,
        get_menu,
        get_preview,
        get_solid,
        page_zone,
        glass::read_glass,
        glass::read_frost,
        get_switcher,
        get_tray,
        get_tray_icons,
        hide_preview,
        hide_tooltip,
        menu_choose,
        menu_drawn,
        open_app_menu,
        open_more_apps,
        open_more_widgets,
        report_behind,
        report_more_widgets,
        open_clock_menu,
        open_dock_menu,
        open_settings_tile,
        open_start,
        show_desktop,
        open_search,
        search_query,
        search_icons,
        search_choose,
        switcher_drawn,
        point_switcher,
        choose_in_switcher,
        close_in_switcher,
        open_tray_tile,
        open_bell,
        open_shelf,
        shelf_take_dropped,
        dock_drag_icon,
        drop_places,
        privacy_view,
        show_privacy_flyout,
        privacy_open_settings,
        windows_tray_needed,
        windows_tray_pointer,
        windows_tray_open,
        language_view,
        language_switch,
        language_open_settings,
        open_language,
        preview_drawn,
        return_keyboard,
        keys_on,
        scroll_preview,
        report_hover_frame::<tauri::Wry>,
        report_motion,
        report_page_fit,
        report_tray,
        report_dock_texts,
        set_brightness,
        set_dock_active::<tauri::Wry>,
        set_dock_raised::<tauri::Wry>,
        set_muted,
        set_output,
        set_mic_muted,
        set_quiet,
        set_warm_screen,
        set_preview_hovered,
        set_radio,
        set_tray_order,
        set_volume,
        show_icon_tooltip,
        show_preview,
        show_tile_tooltip,
        show_tooltip,
        get_panel,
        panel_drawn,
        panel_left,
        close_panel,
        place_tray_icon,
        drag_tray_icon,
        get_widgets,
        shelf_read,
        shelf_add,
        shelf_remove,
        shelf_clear,
        shelf_drag,
        page_fault,
        page_used::<tauri::Wry>,
        save_widget,
        saved_widgets,
        unsaved_widgets,
        widgets_drawn,
        island_live,
        island_way,
        island_waits,
        island_wake_at,
        island_look::<tauri::Wry>,
        island_look_drawn,
        toast_look,
        toast_look_drawn,
        island_hit,
        island_panel,
        island_open_link,
        session_ended,
        toast_now,
        toast_hit,
        toast_action,
        toast_done,
        toast_dismiss,
        toast_leave,
        notifications_widget,
        notifications_clear,
        notifications_open_access,
        notifications_bell,
        notifications_list,
        notifications_list_closed,
        notifications_clear_all,
        notifications_open_settings,
        read_minutes_to_full,
        move_widget,
        place_waiting,
        drag_widget,
        open_widget_menu,
        read_memory,
        read_cpu,
        read_battery,
        read_keep_awake,
        read_recycle_bin,
        read_now_playing,
        press_media_button,
        crate::online::weather::read_weather,
        crate::online::weather::weather_back_online,
        read_agenda,
        read_month,
        connect_calendar,
        paste_calendar_link,
        remove_calendar,
        read_license,
        activate_license,
        check_license,
        free_license,
        license_size,
        close_license,
        start_licensed,
        open_license_link,
        search_cities,
        crate::online::github::github_account,
        crate::online::github::github_connect,
        crate::online::github::github_disconnect,
        crate::online::github::github_open_code,
        crate::online::github::github_open,
        crate::online::github::github_back_online,
        crate::online::github::github_streak,
        crate::online::github::github_pulls,
        crate::online::github::github_repos,
        crate::online::github::github_checks,
        crate::online::github::github_stars,
        crate::online::obs::obs_account,
        crate::online::obs::obs_connect,
        crate::online::obs::obs_disconnect,
        crate::online::obs::obs_status,
        crate::online::obs::obs_act,
        crate::online::rates::currency_rates,
        crate::online::rates::currency_back_online,
        crate::online::feeds::feed_stories,
        crate::online::feeds::feed_find,
        crate::online::feeds::feed_page,
        crate::online::feeds::feed_open,
        crate::online::feeds::feed_back_online,
        crate::online::history::history_day,
        crate::online::history::history_back_online,
        crate::online::latency::latency_trend,
        crate::online::latency::latency_find,
        crate::online::latency::latency_back_online,
        crate::online::github::github_branches,
        crate::online::deploys::vercel_account,
        crate::online::deploys::vercel_connect,
        crate::online::deploys::vercel_disconnect,
        crate::online::deploys::vercel_open_tokens,
        crate::online::deploys::vercel_open,
        crate::online::deploys::vercel_back_online,
        crate::online::deploys::vercel_projects,
        crate::online::deploys::vercel_deploys,
        crate::online::deploys::netlify_account,
        crate::online::deploys::netlify_connect,
        crate::online::deploys::netlify_disconnect,
        crate::online::deploys::netlify_open_sign_in,
        crate::online::deploys::netlify_open,
        crate::online::deploys::netlify_back_online,
        crate::online::deploys::netlify_sites,
        crate::online::deploys::netlify_deploys,
        widgets_take_keyboard,
        copy_text,
        set_rings,
        alarms_ringing_now,
        alarms_missed_now,
        alarms_missed_seen,
        alarm_answer,
        alarm_stop,
        alarm_snooze,
        read_use,
        paste_text,
        set_nudge,
        read_screens,
        set_screen,
        read_warm,
        set_warm_strength,
        set_evening,
        read_uptime,
        read_network,
        read_router,
        read_radios,
        read_nearby,
        join_network,
        read_devices,
        read_docker,
        read_ruler,
        measure,
        arm_ruler,
        read_reference,
        read_reference_picture,
        arm_reference,
        pick_reference,
        drop_reference,
        set_reference,
        list_unread,
        read_exports,
        read_export_folders,
        add_export_folder,
        remove_export_folder,
        show_export,
        dismiss_export,
        link_device,
        read_gpu,
        read_disks,
        read_contents,
        read_capacity,
        read_sounds,
        set_app_volume,
        seek_media,
        read_sleep_timer,
        start_sleep_timer,
        stop_sleep_timer,
        fade_sleep_timer,
        read_played,
        watch_wave,
        watch_mix,
        mute_in_obs,
        read_quiet_until,
        set_quiet_until,
        read_games,
        read_game_art,
        start_game,
        open_game_store,
        read_downloads,
        read_files,
        read_shot,
        open_file,
        show_file,
        copy_file,
        open_files_folder,
        pick_pins,
        unpin_file,
        pin_dropped,
        read_apps,
        read_app_icon,
        launch_app,
        read_usage,
        find_quick,
        find_files,
        open_found,
        search_web,
        run_one_shot,
        read_mic,
        mute_mic,
        read_theme,
        set_theme,
        read_repos,
        pick_repo,
        read_ports,
        open_port,
        read_claude,
        read_clips,
        copy_clip,
        pin_clip,
        clips_paused,
        pause_clips,
        clear_clips,
        open_dock_widget_menu,
        open_recycle_bin,
        empty_recycle_bin,
        start_keep_awake,
        stop_keep_awake,
        set_keep_awake_options,
        moments_switches,
        set_moments_switches,
        island_next_event,
        island_quiet_until,
        island_take_timer,
        set_island_next_event::<tauri::Wry>,
        icon_drop_slot,
        end_tray_icon_drag,
        open_hidden_icons,
        crate::edit::edit_view,
        crate::edit::edit_put,
        crate::edit::edit_take_out,
        crate::edit::edit_move_widget::<tauri::Wry>,
        crate::edit::edit_undo,
        crate::edit::edit_drag,
        crate::edit::edit_keys,
        crate::edit::edit_close,
        settings_window::read_settings,
        settings_window::change_setting,
        settings_window::settings_drawn,
        settings_window::drag_settings,
        settings_window::settings_pressed,
        settings_window::minimise_settings,
        settings_window::close_settings,
        settings_window::copy_diagnostics,
        settings_window::quit_from_settings,
        settings_window::write_feedback,
        settings_window::copy_support_address,
        settings_window::open_license,
        scenes::read_scenes,
        scenes::switch_scene,
        scenes::set_scene_quiet,
        scenes::set_scene_keys,
        scenes::set_scene_when,
        scenes::set_scene_games,
        scenes::read_scene_apps,
        scenes::open_scenes,
        library::read_library,
        library::add_from_library,
        library::remove_waiting,
        update::read_update,
        update::check_update,
        update::restart_to_update,
        crate::wallpapers::read_wallpapers,
        crate::wallpapers::change_wallpapers,
        crate::wallpapers::choose_wallpaper_folder,
        crate::wallpapers::wallpaper_picture,
    ]
}

/// Every event the UI can listen for.
fn events() -> tauri_specta::Events {
    collect_events![
        AgendaChanged,
        IslandNextEventChanged,
        IslandQuietUntil,
        IslandStartTimer,
        AlarmAnswered,
        AlarmsRinging,
        AlarmsMissed,
        crate::online::github::GithubAccountChanged,
        crate::online::obs::ObsAccountChanged,
        crate::online::deploys::NetlifyAccountChanged,
        crate::online::deploys::VercelAccountChanged,
        LicenseChanged,
        settings_window::SettingsChanged,
        update::UpdateChanged,
        crate::wallpapers::WallpapersChanged,
        AppIconsAdded,
        AppsChanged,
        ControlChanged,
        PanelChanged,
        DockPlacementChanged,
        DockPulse,
        DragEscape,
        FlyoutChanged,
        IconDragged,
        crate::edit::EditChanged,
        crate::edit::EditDragged,
        FocusApps,
        IslandShown,
        IslandWay,
        IslandTurn,
        IslandLook,
        ToastLook,
        TimeSet,
        IslandInput,
        IslandPanelClosed,
        NotificationToast,
        NotificationsChanged,
        NotificationBell,
        ToastInput,
        KeepAwakeChanged,
        ShelfChanged,
        ShelfDropped,
        DockDragOver,
        DropPlacesAsked,
        PrivacyChanged,
        LanguageChanged,
        KeysToDock,
        KeysToWidget,
        KeysToIsland,
        NowPlayingChanged,
        MenuChanged,
        PreviewChanged,
        crate::scenes::ScenesChanged,
        SearchIconsAdded,
        SearchIndexChanged,
        SolidChanged,
        glass::GlassChanged,
        glass::DockPatchesChanged,
        SwitcherChanged,
        TrayChanged,
        WaveChanged,
        MixChanged,
        GamesChanged,
        FilesDropped,
        ClipsChanged,
        TrayIconsChanged,
        WidgetsChanged,
        WidgetsUnsaved,
        RulerChanged,
        ReferenceChanged,
        ExportsChanged,
    ]
}

#[cfg(test)]
mod tests {
    use specta_typescript::Typescript;

    use super::*;

    /// A panel's page echoes the look it drew in, and one without `help`
    /// (the type says it is optional) is that look with none, not refused:
    /// refused, `panelDrawn` never came and every panel showed a second
    /// late (night run 51987494719).
    #[test]
    fn a_look_without_help_is_read_as_none() -> Result<(), serde_json::Error> {
        let look: GlassLook = serde_json::from_str(r#"{"dark":true,"guard":40}"#)?;
        assert_eq!(
            look,
            GlassLook {
                dark: true,
                guard: 40,
                help: 0
            }
        );
        let look: GlassLook = serde_json::from_str(r#"{"dark":false,"guard":0,"help":30}"#)?;
        assert_eq!(look.help, 30);
        Ok(())
    }

    /// KD-063, the whole way: a settings file from a newer version, loaded,
    /// gives the page this view, and the page's own test
    /// (src/widgets/Desktop.test.tsx) starts from the same one.
    #[test]
    fn a_newer_settings_file_tells_the_page_to_forget_nothing()
    -> Result<(), Box<dyn std::error::Error>> {
        use kaleo_core::settings::{LoadOutcome, SettingsStore};
        let file: serde_json::Value = serde_json::from_str(include_str!(
            "../../src/widgets/fixtures/newer-settings.json"
        ))?;
        let calendar: CalendarView = serde_json::from_value(file["view"]["calendar"].clone())?;
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::in_dir(dir.path());
        std::fs::write(store.path(), file["settings"].to_string())?;
        let (settings, outcome) = store.load();
        assert!(matches!(
            outcome,
            LoadOutcome::NewerVersionKept { version: 99, .. }
        ));
        let view_of = |settings: &kaleo_core::settings::Settings, outcome: &LoadOutcome| {
            WidgetsView::new(
                &settings.widgets,
                &settings.scenes.elsewhere(),
                &settings.taken_out,
                calendar.clone(),
                outcome.unseen(settings) == 0,
            )
        };
        let view = view_of(&settings, &outcome);
        assert_eq!(serde_json::to_value(&view)?, file["view"]);
        assert!(!view.forget);

        // One of this version's own: what a removed widget kept can go.
        store.save(&settings)?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert!(view_of(&settings, &outcome).forget);
        Ok(())
    }

    /// KD-079: a damaged settings file costs no sticky note its text, at
    /// that start or at the ones after it, with a good copy or without.
    #[test]
    fn a_damaged_settings_file_tells_the_page_to_forget_nothing()
    -> Result<(), Box<dyn std::error::Error>> {
        use kaleo_core::settings::{LoadOutcome, SettingsStore};
        let file: serde_json::Value = serde_json::from_str(include_str!(
            "../../src/widgets/fixtures/newer-settings.json"
        ))?;
        let calendar: CalendarView = serde_json::from_value(file["view"]["calendar"].clone())?;
        for good in [true, false] {
            let dir = tempfile::tempdir()?;
            let store = SettingsStore::in_dir(dir.path());
            store.load();
            if good {
                store.load();
            }
            assert_eq!(store.good_copy().exists(), good);
            std::fs::write(store.path(), b"{\"version\": 1, \"widg")?;
            for start in 0..3 {
                let (settings, outcome) = store.load();
                let damaged = matches!(outcome, LoadOutcome::RecoveredFromCorrupt { .. });
                assert_eq!(damaged, start == 0);
                let known = outcome.unseen(&settings) == 0;
                assert!(
                    !WidgetsView::new(&settings.widgets, &[], &[], calendar.clone(), known).forget
                );
            }
        }
        Ok(())
    }

    const BINDINGS_PATH: &str = "../src/ipc/bindings.ts";

    /// The code of one function in `code`, from its `fn` line to the next
    /// line that closes a function at the left margin.
    fn body<'a>(code: &'a str, opens: &str) -> &'a str {
        let from = code.find(opens).unwrap_or(code.len());
        let rest = &code[from..];
        &rest[..rest.find("\n}\n").unwrap_or(rest.len())]
    }

    #[test]
    fn a_notifications_key_is_sent_as_its_page_has_it() {
        for (key, sent) in [
            (
                NotificationKey::Kaleo(3),
                serde_json::json!({ "from": "kaleo", "id": 3 }),
            ),
            (
                NotificationKey::Windows(7),
                serde_json::json!({ "from": "windows", "id": 7 }),
            ),
        ] {
            assert_eq!(serde_json::to_value(key).ok(), Some(sent));
        }
    }

    /// The Alarm widgets' core and Kaleo's toast are joined in four
    /// places, and each is still there: the core's ringing and missed
    /// lists go to the toast, and the toast's answers go to the core.
    #[test]
    fn the_alarms_and_kaleos_toast_are_joined() {
        // On Windows a checkout's lines may end in CR LF.
        let ipc = include_str!("ipc.rs").replace("\r\n", "\n");
        let ipc = ipc.split("mod tests").next().unwrap_or_default();
        assert!(
            body(ipc, "pub fn alarms_ringing(").contains("crate::notifications::alarms_ringing("),
            "the ringing alarms do not reach the toast"
        );
        assert!(
            body(ipc, "pub fn alarms_missed(").contains("crate::notifications::alarms_missed("),
            "the missed alarms do not reach the toast"
        );
        let app = include_str!("app.rs").replace("\r\n", "\n");
        let app = app.as_str();
        assert!(
            body(app, "fn answer_alarm(")
                .contains("crate::local::ring::answer(app, widget, snooze)"),
            "Stop and Snooze in the toast do not reach the alarm"
        );
        let seen = app.find("Told::MissedSeen =>").unwrap_or(app.len());
        let arm = &app[seen..];
        let arm = &arm[..arm.find("Ok(())").unwrap_or(arm.len())];
        assert!(
            arm.contains("crate::local::ring::seen()"),
            "Dismiss on the missed alarms' toast does not reach the alarms"
        );
        // What the log says of an answer: which widget and which answer,
        // never what the alarm is called or when it was set for.
        let answered = body(app, "fn answer_alarm(");
        assert!(answered.contains("tracing::info!("));
        assert!(answered.contains("an alarm was answered from the toast"));
        assert!(!answered.contains("name") && !answered.contains("at_ms"));
    }

    /// An alarm the core says is ringing is what Kaleo's toast shows, as
    /// the core gave it; when none rings any more the toast is gone.
    #[cfg(windows)]
    #[test]
    fn a_ringing_alarm_is_what_kaleos_toast_shows() {
        use kaleo_core::notifications::{Ringing, Source};
        let ringing = for_toast([(7, "Tea".to_owned(), 1_800_000_000_000_i64)].into_iter());
        assert_eq!(
            ringing,
            vec![Ringing {
                widget: 7,
                name: "Tea".to_owned(),
                at_ms: 1_800_000_000_000,
            }]
        );
        crate::notifications::alarms_ringing(&ringing);
        let shown = crate::notifications::toast();
        crate::notifications::alarms_ringing(&[]);
        let after = crate::notifications::toast();
        assert_eq!(
            shown.as_ref().map(|note| (note.source, note.stays)),
            Some((Source::Alarm, true))
        );
        assert!(shown.is_some_and(|note| note.title == "Tea"));
        assert!(after.is_none_or(|note| note.source != Source::Alarm));
        // A time before 1970 is no time: it does not wrap.
        assert_eq!(
            for_toast([(1, String::new(), -5_i64)].into_iter())[0].at_ms,
            0
        );
    }

    fn typescript() -> Typescript {
        Typescript::default()
            .header("// Generated from src-tauri/src/ipc.rs by `pnpm ipc`. Do not edit.\n")
    }

    #[test]
    #[ignore = "writes the file; run with `pnpm ipc`"]
    fn write_ipc_bindings() -> Result<(), Box<dyn std::error::Error>> {
        builder().export(typescript(), BINDINGS_PATH)?;
        Ok(())
    }

    #[test]
    fn ipc_bindings_are_current() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let fresh = dir.path().join("bindings.ts");
        builder().export(typescript(), &fresh)?;
        let committed = std::fs::read_to_string(BINDINGS_PATH)?;
        let fresh = std::fs::read_to_string(fresh)?;
        assert!(
            committed.replace("\r\n", "\n") == fresh.replace("\r\n", "\n"),
            "src/ipc/bindings.ts is out of date: run `pnpm ipc`"
        );
        Ok(())
    }

    /// Tauri's `dynamic-acl` keeps every permission's description in memory
    /// for as long as the app runs, and is one of Tauri's defaults.
    #[test]
    fn tauri_keeps_no_permission_descriptions() {
        let cargo = include_str!("../Cargo.toml");
        let ours: Vec<&str> = cargo
            .lines()
            .filter(|line| line.starts_with("tauri = "))
            .collect();
        assert!(!ours.is_empty());
        for line in ours {
            assert!(line.contains("default-features = false"), "{line}");
            assert!(!line.contains("dynamic-acl"), "{line}");
        }
    }

    /// Hands over what the bindings are made from, in place of a file.
    struct Named<'a>(&'a mut Vec<String>);

    impl tauri_specta::LanguageExt for Named<'_> {
        type Error = std::io::Error;

        fn export(
            self,
            known: &tauri_specta::BuilderConfiguration,
            _: &std::path::Path,
        ) -> Result<(), Self::Error> {
            assert!(known.command_accessor_names.is_empty(), "a renamed command");
            self.0.extend(
                known
                    .commands
                    .iter()
                    .map(|command| command.name().to_owned()),
            );
            Ok(())
        }
    }

    /// The app runs its commands by `handler`, which never sees the types
    /// the bindings are made from. Both come from the one list, every name
    /// of it is in the bindings, and none is there twice (`builder` says so
    /// by a panic, which only this test hears).
    #[test]
    fn the_app_runs_every_command_the_bindings_name() -> Result<(), Box<dyn std::error::Error>> {
        let mut bound = Vec::new();
        builder().export(Named(&mut bound), "")?;
        let ipc = include_str!("ipc.rs").replace("\r\n", "\n");
        let ipc = ipc.split("\nmod tests {").next().unwrap_or_default();
        let lists: Vec<&str> = ipc.split("collect_commands![").skip(1).collect();
        let [list] = lists.as_slice() else {
            return Err("there is one list of commands".into());
        };
        let mut listed: Vec<String> = list[..list.find("\n    ]").unwrap_or(0)]
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//"))
            .filter_map(|line| line.trim_end_matches(',').split("::<").next())
            .filter_map(|path| path.rsplit("::").next().map(str::to_owned))
            .collect();
        bound.sort();
        listed.sort();
        assert!(!listed.is_empty());
        assert_eq!(listed, bound);
        assert!(body(ipc, "pub fn handler(").contains("commands().0"));
        assert!(!ipc.contains("generate_handler!"));
        let app = include_str!("app.rs").replace("\r\n", "\n");
        assert_eq!(app.matches(".invoke_handler(").count(), 1);
        assert!(app.contains(".invoke_handler(ipc::handler())"));
        Ok(())
    }

    /// Tauri grants only the capabilities `tauri.conf.json` lists, so a
    /// file in `capabilities/` that is left out grants nothing: its window
    /// can't even listen for events.
    #[test]
    fn every_capability_file_is_granted() -> Result<(), Box<dyn std::error::Error>> {
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string("tauri.conf.json")?)?;
        let listed: Vec<&str> = config["app"]["security"]["capabilities"]
            .as_array()
            .ok_or("tauri.conf.json lists no capabilities")?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        for entry in std::fs::read_dir("capabilities")? {
            let file: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(entry?.path())?)?;
            let identifier = file["identifier"]
                .as_str()
                .ok_or("a capability file has no identifier")?;
            assert!(
                listed.contains(&identifier),
                "capability `{identifier}` is not listed in tauri.conf.json, so it grants nothing"
            );
        }
        Ok(())
    }
}
