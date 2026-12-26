//! Settings: one versioned JSON file, migrated on load, written atomically.
//!
//! A crash mid-write can't corrupt it (see [`taskbar_guard::atomic`]). If the
//! file is damaged anyway (disk error, hand edit), so that it isn't JSON any
//! more, it is moved aside for support and the last one that was read whole
//! is used, or defaults without one. In a file that is JSON, what can't be
//! read costs only itself ([`known`]).

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use taskbar_guard::HideMode;

use crate::appbar::{DockSize, Edge};
use crate::apps::AppsSettings;
use crate::corners::DockCorners;
use crate::glass::GlassSettings;
use crate::island::IslandMode;
use crate::keep_awake::KeepAwakeOptions;
use crate::scenes::ScenesSettings;
use crate::tray_places::TrayPlaces;
use crate::wallpapers::WallpaperSettings;
use crate::widgets::{FAR_ABOVE, TakenOut, WidgetLayout};

mod known;
mod store;

use known::Known;
pub use store::SettingsStore;

/// Current settings format. Bump it and add a step to [`migrate`] when the
/// shape changes. Tonight's numbers (docs/lanes.md): glass 13, Scenes 14,
/// wallpapers 15, dock edges 16, in the way 17, the Island and windows 18,
/// Edit dock 19, the bar's corners 20. A version this build skips is one of those: a field it
/// doesn't know is never in a file it reads.
pub const SETTINGS_VERSION: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub taskbar: TaskbarSettings,
    pub dock: DockSettings,
    pub apps: AppsSettings,
    /// Other apps' tray icons: which show in the dock and which in Hidden
    /// icons, in the user's order.
    pub tray_icons: TrayPlaces,
    /// The widgets on the desktop, back to front.
    pub widgets: WidgetLayout,
    /// Widgets numbered up to this one may be the user's without being in
    /// here, because a settings file was damaged. What they kept (a note's
    /// text, an alarm) stays, and a new widget's number is above. Left out
    /// of the file while 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lost_widgets: u32,
    /// The widgets that were only in the dock and were taken out of it, in
    /// any Scene, the last one last: what they kept stays for the next one of
    /// their kind. Left out of the file while there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_out: Vec<TakenOut>,
    /// The Keep awake widget's options.
    pub keep_awake: KeepAwakeOptions,
    /// Which keyboard shortcuts the dock takes beyond the taskbar's.
    pub shortcuts: ShortcutSettings,
    pub updates: UpdateSettings,
    /// What the glass is made of, and light or dark.
    pub glass: GlassSettings,
    /// The Scenes: which is on, and what each has. While one is on, `apps`
    /// and `widgets` above are its own.
    pub scenes: ScenesSettings,
    /// What each Scene shows, and the user's own folder.
    pub wallpapers: WallpaperSettings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutSettings {
    /// "Use Kaleo Dock’s Alt+Tab": the dock's switcher instead of Windows'.
    /// Off by default; off, Alt+Tab is never touched.
    pub alt_tab: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateSettings {
    /// "Check for updates": at most once a day, by itself. On by default
    /// (docs/decisions.md), and only in builds that have updates.
    pub check: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { check: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskbarSettings {
    /// `full` hides the Windows taskbar; `autoHide` only turns on auto-hide.
    pub mode: HideMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DockSettings {
    /// "Position" (Figma 475:30120): the screen edge the dock is on. The
    /// bottom by default (docs/decisions.md).
    pub edge: Edge,
    pub size: DockSize,
    /// "Keep windows clear of the dock": the dock sits 8 px from the edge
    /// and maximised windows stop at its top. Off: it floats 20 px from the
    /// edge and maximised windows run under it. Sizes S, M and L are final
    /// (48, 62 and 76 DIP, approved 2026-12-08).
    pub reserve_space: bool,
    /// "Show seconds on the clock" (Figma 827:43706): the clock tile reads
    /// 21:27:08 and is a little wider. Off by default, as on Windows.
    pub clock_seconds: bool,
    /// The tray tiles' order, as the user dragged them.
    pub tray_order: TrayOrder,
    /// "Hide the dock automatically" (Figma "Dock - Auto-hide").
    pub hide: DockHide,
    /// The last hiding choice other than Never: what the dock menu's row
    /// turns hiding back on to, after a restart too (KD-068). Kept by
    /// [`Self::set_hide`].
    #[serde(default = "DockHide::first_choice")]
    pub last_hide: DockHide,
    /// "Island": whether it lies over other apps' windows (KD-419).
    /// Automatic where the file doesn't say.
    #[serde(default)]
    pub island: IslandMode,
    /// "Corners": how round the bar's are (KD-464). Rounded where the file
    /// doesn't say.
    #[serde(default)]
    pub corners: DockCorners,
}

/// When the dock hides itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockHide {
    /// Always on screen.
    #[default]
    Never,
    /// Slides off the screen edge whenever the pointer leaves it, reserves
    /// no space, and comes back when the pointer rests at the edge.
    Always,
    /// The same, but only while a window overlaps the dock's place.
    InTheWay,
}

impl DockHide {
    /// Every choice, in [`Self::index`]'s order. A new choice gets an index
    /// (the match below won't build without one) and a place here; the
    /// auto-hide tests then check it is connected to something that hides.
    pub const ALL: [Self; 3] = [Self::Never, Self::Always, Self::InTheWay];

    /// What "Hide the dock automatically" in the dock's menu sets when
    /// clicked: Never for either hiding choice (the row is ticked for both),
    /// else the user's `last` hiding choice, "Always" if there was none.
    #[must_use]
    pub const fn toggled(self, last: Self) -> Self {
        match (self, last) {
            (Self::Never, Self::Never) => Self::Always,
            (Self::Never, last) => last,
            _ => Self::Never,
        }
    }

    /// The hiding choice the menu's row turns on before the user has made
    /// one.
    #[must_use]
    pub const fn first_choice() -> Self {
        Self::Always
    }

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Never => 0,
            Self::Always => 1,
            Self::InTheWay => 2,
        }
    }
}

/// One of our tray tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayTile {
    Battery,
    Wifi,
    Sound,
    Clock,
}

impl TrayTile {
    fn named(name: &str) -> Option<Self> {
        match name {
            "battery" => Some(Self::Battery),
            "wifi" => Some(Self::Wifi),
            "sound" => Some(Self::Sound),
            "clock" => Some(Self::Clock),
            _ => None,
        }
    }
}

/// The four tray tiles, each once. Read from a list leniently: a name we
/// don't know (a hand edit) is skipped and a tile left out goes back in its
/// default place, so the file never counts as broken for this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<TrayTile>")]
pub struct TrayOrder([TrayTile; 4]);

impl TrayOrder {
    /// As Windows has them: battery, network, sound, then the clock.
    pub const DEFAULT: Self = Self([
        TrayTile::Battery,
        TrayTile::Wifi,
        TrayTile::Sound,
        TrayTile::Clock,
    ]);

    /// `tiles` in their order, each kept once; any left out follow in
    /// their default order.
    #[must_use]
    pub fn new(tiles: impl IntoIterator<Item = TrayTile>) -> Self {
        let mut order = Self::DEFAULT.0;
        let mut placed = 0;
        for tile in tiles.into_iter().chain(Self::DEFAULT.0) {
            if placed < order.len() && !order[..placed].contains(&tile) {
                order[placed] = tile;
                placed += 1;
            }
        }
        Self(order)
    }

    #[must_use]
    pub const fn tiles(self) -> [TrayTile; 4] {
        self.0
    }
}

impl Default for TrayOrder {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl From<Vec<String>> for TrayOrder {
    fn from(names: Vec<String>) -> Self {
        Self::new(names.iter().filter_map(|name| TrayTile::named(name)))
    }
}

impl From<TrayOrder> for Vec<TrayTile> {
    fn from(order: TrayOrder) -> Self {
        order.0.to_vec()
    }
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            edge: Edge::Bottom,
            size: DockSize::M,
            reserve_space: true,
            clock_seconds: false,
            tray_order: TrayOrder::DEFAULT,
            hide: DockHide::Never,
            last_hide: DockHide::first_choice(),
            island: IslandMode::Automatic,
            corners: DockCorners::Rounded,
        }
    }
}

impl DockSettings {
    /// At first start, with Windows' taskbar on auto-hide: the dock does as
    /// the taskbar did. It hides itself and keeps no room, so maximised
    /// windows and desktop icons stay where they were (owner, 23 Dec 2026).
    /// With the taskbar always shown, the defaults stay as they are.
    pub fn like_the_taskbar(&mut self, taskbar_auto_hides: bool) {
        if taskbar_auto_hides {
            self.set_hide(DockHide::Always);
            self.reserve_space = false;
        }
    }

    /// Sets when the dock hides, keeping the last choice other than Never
    /// so the menu's row can come back to it.
    pub const fn set_hide(&mut self, hide: DockHide) {
        self.hide = hide;
        if !matches!(hide, DockHide::Never) {
            self.last_hide = hide;
        }
    }

    /// What the dock menu's "Hide the dock automatically" sets when clicked
    /// (KD-068): Never while the dock hides, by either choice, else the
    /// user's last hiding choice.
    #[must_use]
    pub const fn toggled_hide(&self) -> DockHide {
        self.hide.toggled(self.last_hide)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            taskbar: TaskbarSettings {
                mode: HideMode::Full,
            },
            dock: DockSettings::default(),
            apps: AppsSettings::default(),
            tray_icons: TrayPlaces::default(),
            widgets: WidgetLayout::default(),
            lost_widgets: 0,
            taken_out: Vec::new(),
            keep_awake: KeepAwakeOptions::default(),
            shortcuts: ShortcutSettings::default(),
            updates: UpdateSettings::default(),
            glass: GlassSettings::default(),
            scenes: ScenesSettings::default(),
            wallpapers: WallpaperSettings::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("could not read or write the settings file")]
    Io(#[from] io::Error),
    #[error("settings file is not valid: {0}")]
    Invalid(String),
    #[error("settings file is from a newer Kaleo Dock (version {0})")]
    FromNewerVersion(u32),
}

/// How the settings were obtained, so the app can log it and diagnostics
/// can show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    Loaded,
    Migrated {
        from: u32,
    },
    CreatedDefaults,
    /// The file of version `from` was read, but not everything in it.
    Partly {
        from: u32,
        /// Values and entries that couldn't be read. The values have their
        /// default; the entries stay in the file.
        unread: usize,
        /// The highest number of a widget among what isn't used, or 0.
        unseen: u32,
    },
    /// The file was damaged, not JSON any more; it was moved to `backup`.
    /// The last file that was read whole is used, or defaults without one.
    RecoveredFromCorrupt {
        backup: PathBuf,
        from_good: bool,
    },
    /// A newer app wrote the file. Every field this version knows is used
    /// (a newer file is never taken as damaged, so the pins and widgets stay),
    /// a copy is kept beside it, and it is never overwritten, so going back to
    /// the newer version loses nothing.
    NewerVersionKept {
        version: u32,
        /// Fields, entries or values this version couldn't read.
        left_out: usize,
    },
    /// The file is there but couldn't be read: another program held it. It
    /// is left as it is and defaults are used until the next start. Nothing
    /// may be saved meanwhile ([`SettingsStore::shut`]): what is on screen
    /// isn't the user's.
    UnreadableKept,
}

/// Why a run keeps none of the changes the user makes to the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotKept {
    /// The file couldn't be read ([`LoadOutcome::UnreadableKept`]).
    NotRead,
    /// A newer Kaleo Dock wrote it ([`LoadOutcome::NewerVersionKept`]).
    Newer,
}

impl LoadOutcome {
    /// Whether the run keeps no changes, and why. Not the same as widgets
    /// that may be missing ([`Self::unseen`]): that stays so after a damaged
    /// file, in runs that save everything (KD-090).
    #[must_use]
    pub const fn not_kept(&self) -> Option<NotKept> {
        match self {
            Self::UnreadableKept => Some(NotKept::NotRead),
            Self::NewerVersionKept { .. } => Some(NotKept::Newer),
            Self::Loaded
            | Self::Migrated { .. }
            | Self::CreatedDefaults
            | Self::Partly { .. }
            | Self::RecoveredFromCorrupt { .. } => None,
        }
    }

    /// The user may have widgets numbered up to this one that `settings`,
    /// as they were loaded, don't have: what a widget kept, its text or its
    /// alarm, must not be forgotten, and a new one's number is above. 0
    /// when what was loaded is all they have.
    ///
    /// It is [`FAR_ABOVE`] when the file couldn't be read or is from a newer
    /// version. Such a run saves nothing.
    #[must_use]
    pub fn unseen(&self, settings: &Settings) -> u32 {
        match self {
            Self::NewerVersionKept { .. } | Self::UnreadableKept => FAR_ABOVE,
            Self::Partly { unseen, .. } => settings.lost_widgets.max(*unseen),
            _ => settings.lost_widgets,
        }
    }
}

/// Brings any older settings document up to [`SETTINGS_VERSION`].
///
/// # Errors
/// When it is from a newer version, or no settings document at all.
pub fn migrate(doc: Value) -> Result<(Settings, u32), SettingsError> {
    brought_up(doc).map(|(known, from)| (known.value, from))
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it so")]
const fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// The version that wrote `doc`. One without a version, or one that isn't a
/// number, is taken for this version's: what it doesn't have gets its
/// default either way.
fn version_of(doc: &Value) -> u32 {
    let version = doc.get("version").and_then(Value::as_u64);
    version.map_or(SETTINGS_VERSION, |version| {
        u32::try_from(version).unwrap_or(u32::MAX)
    })
}

/// [`migrate`], with what the document has besides.
fn brought_up(mut doc: Value) -> Result<(Known<Settings>, u32), SettingsError> {
    let from = version_of(&doc);
    if from > SETTINGS_VERSION {
        return Err(SettingsError::FromNewerVersion(from));
    }
    let obj = doc
        .as_object_mut()
        .ok_or_else(|| SettingsError::Invalid("not an object".into()))?;
    // One step per version, oldest first.
    if from < 2 {
        // v2 added the dock section.
        let dock = serde_json::to_value(DockSettings::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("dock").or_insert(dock);
    }
    if from < 3 {
        // v3 added the apps section: no pins yet, and the Windows
        // taskbar's pins are copied in on the next start.
        let apps = serde_json::to_value(AppsSettings::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("apps").or_insert(apps);
    }
    if from < 4 {
        // v4 reads packaged apps (Store and MSIX) from the taskbar's pins,
        // which earlier test builds missed: the taskbar's pins are copied
        // in again on the next start. Pins already in the dock stay as
        // they are; only the missing ones are added after them.
        if let Some(apps) = obj.get_mut("apps").and_then(Value::as_object_mut) {
            apps.insert("importedTaskbarPins".into(), Value::Bool(false));
        }
    }
    if from < 5 {
        // v5 added the clock's seconds option, off.
        if let Some(dock) = obj.get_mut("dock").and_then(Value::as_object_mut) {
            dock.entry("clockSeconds").or_insert(Value::Bool(false));
        }
    }
    if from < 6 {
        // v6 lets the tray tiles be reordered: Windows' order to start.
        let order = serde_json::to_value(TrayOrder::DEFAULT)
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        if let Some(dock) = obj.get_mut("dock").and_then(Value::as_object_mut) {
            dock.entry("trayOrder").or_insert(order);
        }
    }
    if from < 7 {
        // v7 keeps other apps' tray icons in the dock or in Hidden icons:
        // all in the dock to start.
        let places = serde_json::to_value(TrayPlaces::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("trayIcons").or_insert(places);
    }
    if from < 8 {
        // v8 puts widgets on the desktop: none to start.
        let widgets = serde_json::to_value(WidgetLayout::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("widgets").or_insert(widgets);
    }
    if from < 9 {
        // v9 keeps the Keep awake widget's options.
        let options = serde_json::to_value(KeepAwakeOptions::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("keepAwake").or_insert(options);
    }
    if from < 10 {
        // v10 lets the dock hide itself: never, to start.
        if let Some(dock) = obj.get_mut("dock").and_then(Value::as_object_mut) {
            dock.entry("hide").or_insert(Value::from("never"));
        }
    }
    if from < 11 {
        // v11 lets the dock's switcher take Alt+Tab: off, to start.
        obj.entry("shortcuts")
            .or_insert_with(|| serde_json::json!({ "altTab": false }));
    }
    if from < 12 {
        // v12 can look for updates by itself: on, to start.
        obj.entry("updates")
            .or_insert_with(|| serde_json::json!({ "check": true }));
    }
    if from < 13 {
        // v13 lets the user pick the glass and the tone: Clear, and Auto.
        obj.entry("glass")
            .or_insert_with(|| serde_json::json!({ "style": "clear", "tone": "auto" }));
    }
    if from < 14 {
        // v14 has Scenes: the user's own Desktop, to start.
        let scenes = serde_json::to_value(ScenesSettings::default())
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        obj.entry("scenes").or_insert(scenes);
    }
    // v15 keeps the wallpapers: each Scene's own, to start. Whatever the
    // version: 17 landed first, so builds wrote it without them.
    let wallpapers = serde_json::to_value(WallpaperSettings::default())
        .map_err(|err| SettingsError::Invalid(err.to_string()))?;
    obj.entry("wallpapers").or_insert(wallpapers);
    // v16 lets the dock stand on any screen edge: the bottom, where it has
    // been until now. "In the way" (v17) landed before it, so a v17 file
    // may not say either; whatever the version, none means the bottom.
    if let Some(dock) = obj.get_mut("dock").and_then(Value::as_object_mut) {
        dock.entry("edge").or_insert_with(|| "bottom".into());
    }
    // v17 hides the dock while a window is in the way ("inTheWay", which
    // an older build can't read, hence the version) and keeps the last
    // hiding choice ("lastHide", Always until the user picks one): both
    // come with their defaults, so no step is needed.
    // v18 lets the Island step aside for windows ("island": Automatic
    // where the file doesn't say), with its default too.
    // v19 keeps what a widget taken out of the dock had ("takenOut"): none
    // to start. An older build doesn't know those numbers are taken and
    // would forget what is under them, hence the version.
    // v20 lets the bar's corners be picked ("corners": Rounded, as they
    // were, where the file doesn't say), with its default.
    obj.insert("version".into(), Value::from(SETTINGS_VERSION));
    let known = known::read(doc)
        .ok_or_else(|| SettingsError::Invalid("too much of it can't be read".into()))?;
    Ok((known, from))
}

/// One change to settings.json, made on the writer's thread.
type Change = Box<dyn FnOnce(&mut Writing) -> Result<Done, WriteError> + Send>;

/// What became of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Done {
    /// There was nothing to write.
    Looked,
    Written,
    /// The disk is full, say: it counts, and is written once it can be.
    Waits,
}

/// How a change that can't be written is tried again.
#[derive(Debug, Clone, Copy)]
struct Pace {
    /// After the first failure; then twice as long each time, up to `most`.
    first: Duration,
    most: Duration,
    /// How long it may go on before the user is told.
    tell_after: Duration,
}

const PACE: Pace = Pace {
    first: Duration::from_secs(1),
    most: Duration::from_secs(30),
    tell_after: Duration::from_secs(5),
};

/// Writes settings.json for every part of the app that changes it (pins,
/// the tray order, the clock's seconds, other apps' tray icons): one change
/// at a time on one thread, in the order they were asked for, each to the
/// file as it is when its turn comes.
///
/// Each part used to read, change and save the file on a thread of its
/// own. Two at once could each read the file before the other saved, and
/// the last to save put back what the first had changed; a move of the
/// tray tiles undone that way came back through the settings watcher as
/// the tiles swapping by themselves.
///
/// A change that the disk doesn't take (it is full) is kept, with those
/// after it, and tried again until it is written (KD-163). It counts
/// meanwhile: [`Self::read`] and [`Self::look`] have it.
pub struct SettingsWriter {
    queue: Mutex<Option<mpsc::Sender<(&'static str, Change)>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    store: SettingsStore,
    waiting: Waiting,
}

/// The settings that still wait to be written, for other threads.
type Waiting = Arc<Mutex<Option<Settings>>>;

impl SettingsWriter {
    /// A writer for `store`, its thread started. It runs `not_saved` there
    /// once changes couldn't be written for some seconds, and again only
    /// after they were.
    ///
    /// # Errors
    /// When the thread can't be started.
    pub fn new(store: SettingsStore, not_saved: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::at_pace(store, PACE, not_saved)
    }

    fn at_pace(
        store: SettingsStore,
        pace: Pace,
        not_saved: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (queue, changes) = mpsc::channel::<(&'static str, Change)>();
        let unwritten = Waiting::default();
        let mut writing = Writing {
            store: store.clone(),
            pace,
            unsaved: None,
            waiting: Arc::clone(&unwritten),
            not_saved: Box::new(not_saved),
        };
        let thread = std::thread::Builder::new()
            .name("settings-writer".into())
            .spawn(move || writing.run(&changes))?;
        Ok(Self {
            queue: Mutex::new(Some(queue)),
            thread: Mutex::new(Some(thread)),
            store,
            waiting: unwritten,
        })
    }

    /// Queues `change`; `what` names it in the log ("tray: order" logs
    /// "tray: order saved"). After [`Self::finish`]
    /// it is dropped, with a warning.
    pub fn change(&self, what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
        self.change_then(what, change, |_| {});
    }

    /// As [`Self::change`], for what may only be seen once the change
    /// counts: `then` runs on the writer's thread, with what `change`
    /// returned and the settings as they are now, or why it was refused.
    pub fn change_then<T: 'static>(
        &self,
        what: &'static str,
        change: impl FnOnce(&mut Settings) -> T + Send + 'static,
        then: impl FnOnce(Result<(T, &Settings), &WriteError>) + Send + 'static,
    ) {
        self.send(
            what,
            Box::new(move |writing| writing.change(change, then, true)),
        );
    }

    /// As [`Self::change_then`], for a change that is made now or not at
    /// all: one that can't be written is refused, not kept for later.
    pub fn change_now<T: 'static>(
        &self,
        what: &'static str,
        change: impl FnOnce(&mut Settings) -> T + Send + 'static,
        then: impl FnOnce(Result<(T, &Settings), &WriteError>) + Send + 'static,
    ) {
        self.send(
            what,
            Box::new(move |writing| writing.change(change, then, false)),
        );
    }

    /// Hands `look` the settings once every change asked for before is in
    /// them, and none asked for later. A file that doesn't read (half
    /// written, or being edited) is left for the next look.
    pub fn look(&self, what: &'static str, look: impl FnOnce(&Settings) + Send + 'static) {
        self.send(
            what,
            Box::new(move |writing| {
                if let Some(unsaved) = &writing.unsaved {
                    look(&unsaved.known.value);
                    return Ok(Done::Looked);
                }
                match writing.store.read() {
                    Ok(settings) => look(&settings),
                    Err(err) => tracing::debug!(%err, what, "settings: not read"),
                }
                Ok(Done::Looked)
            }),
        );
    }

    /// The settings as they are now: the file's, or those that wait to be
    /// written to it. Any thread.
    ///
    /// # Errors
    /// As [`SettingsStore::read`].
    pub fn read(&self) -> Result<Settings, SettingsError> {
        let waiting = self.waiting.lock().ok().and_then(|now| now.clone());
        waiting.map_or_else(|| self.store.read(), Ok)
    }

    /// Whether changes wait to be written.
    pub fn waits(&self) -> bool {
        self.waiting.lock().is_ok_and(|now| now.is_some())
    }

    fn send(&self, what: &'static str, change: Change) {
        let queue = self.queue.lock().ok();
        let sent = queue
            .as_ref()
            .and_then(|queue| queue.as_ref())
            .is_some_and(|queue| queue.send((what, change)).is_ok());
        if !sent {
            tracing::warn!(what, "settings: not saved, the writer has stopped");
        }
    }

    /// Writes what is queued and stops the thread.
    pub fn finish(&self) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.take();
        }
        let thread = self.thread.lock().ok().and_then(|mut thread| thread.take());
        if let Some(thread) = thread
            && thread.join().is_err()
        {
            tracing::warn!("settings: the writer stopped early");
        }
    }
}

/// The writer's own side, on its thread.
struct Writing {
    store: SettingsStore,
    pace: Pace,
    unsaved: Option<Unsaved>,
    waiting: Waiting,
    not_saved: Box<dyn Fn() + Send>,
}

/// Changes that couldn't be written.
struct Unsaved {
    /// The whole file as it will be.
    known: Known<Settings>,
    since: Instant,
    pause: Duration,
    next: Instant,
    told: bool,
}

impl Writing {
    fn run(&mut self, changes: &mpsc::Receiver<(&'static str, Change)>) {
        loop {
            let next = match &self.unsaved {
                None => changes
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                Some(unsaved) => {
                    changes.recv_timeout(unsaved.next.saturating_duration_since(Instant::now()))
                }
            };
            match next {
                Ok((what, change)) => self.make(what, change),
                Err(mpsc::RecvTimeoutError::Timeout) => self.again(),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        // The app quits: one last time.
        self.again();
        if self.unsaved.is_some() {
            tracing::warn!("settings: the last changes are lost, they couldn't be written");
        }
    }

    fn make(&mut self, what: &'static str, change: Change) {
        let started = Instant::now();
        let result = change(self);
        // The disk's flush is most of it; a slow one is worth seeing in the
        // log.
        let ms = started.elapsed().as_millis();
        match result {
            Ok(Done::Looked) => {}
            Ok(Done::Written) if ms >= 1000 => tracing::warn!(ms, "{what} saved, slowly"),
            Ok(Done::Written) => tracing::info!(ms, "{what} saved"),
            Ok(Done::Waits) => tracing::warn!(ms, "{what} not saved yet; tried again"),
            Err(err) => tracing::warn!(%err, ms, "{what} not saved"),
        }
    }

    /// Changes the settings as they are now and writes them. A file from a
    /// newer Kaleo Dock is never overwritten, nor is one that is there but
    /// can't be read now. `keep`: if they can't be written, they are kept
    /// and tried again.
    fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Settings) -> T,
        then: impl FnOnce(Result<(T, &Settings), &WriteError>),
        keep: bool,
    ) -> Result<Done, WriteError> {
        let now = match &self.unsaved {
            Some(unsaved) => Ok(unsaved.known.clone()),
            None => to_change(&self.store),
        };
        let mut known = match now {
            Ok(known) => known,
            Err(err) => {
                then(Err(&err));
                return Err(err);
            }
        };
        let made = change(&mut known.value);
        let done = match self.store.save_known(&known) {
            Ok(()) => {
                self.written();
                Done::Written
            }
            Err(err @ SettingsError::Io(_)) if keep => {
                self.keep(known.clone(), &err);
                Done::Waits
            }
            Err(err) => {
                let err = err.into();
                then(Err(&err));
                return Err(err);
            }
        };
        then(Ok((made, &known.value)));
        Ok(done)
    }

    /// Tries what waits again.
    fn again(&mut self) {
        let Some(unsaved) = self.unsaved.take() else {
            return;
        };
        match self.store.save_known(&unsaved.known) {
            Ok(()) => {
                self.unsaved = Some(unsaved);
                self.written();
            }
            Err(err) => {
                let known = unsaved.known.clone();
                let pause = (unsaved.pause * 2).min(self.pace.most);
                self.unsaved = Some(Unsaved { pause, ..unsaved });
                self.keep(known, &err);
            }
        }
    }

    /// Everything is in the file.
    fn written(&mut self) {
        if let Some(unsaved) = self.unsaved.take() {
            let s = unsaved.since.elapsed().as_secs();
            tracing::info!(s, "settings: what waited is saved");
            self.show_waiting(None);
        }
    }

    /// `known` couldn't be written: it waits, and the user hears of it when
    /// that has gone on for a while.
    fn keep(&mut self, known: Known<Settings>, err: &SettingsError) {
        let now = Instant::now();
        self.show_waiting(Some(known.value.clone()));
        let (since, pause, told) = self
            .unsaved
            .as_ref()
            .map_or((now, self.pace.first, false), |unsaved| {
                (unsaved.since, unsaved.pause, unsaved.told)
            });
        let tell = !told && now.duration_since(since) >= self.pace.tell_after;
        self.unsaved = Some(Unsaved {
            known,
            since,
            pause,
            next: now + pause,
            told: told || tell,
        });
        if tell {
            tracing::warn!(%err, "settings: still not saved; the user is told");
            (self.not_saved)();
        }
    }

    fn show_waiting(&self, settings: Option<Settings>) {
        if let Ok(mut waiting) = self.waiting.lock() {
            *waiting = settings;
        }
    }
}

/// Why a change was not written.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("the settings file is from a newer Kaleo Dock (version {0}), so it is kept as it is")]
    NewerVersion(u32),
    #[error("the settings file couldn't be read at the start, so it is kept as it is")]
    NotRead,
    #[error(transparent)]
    Settings(#[from] SettingsError),
}

/// The file as it is now, for a change to it.
fn to_change(store: &SettingsStore) -> Result<Known<Settings>, WriteError> {
    if store.is_shut() {
        return Err(WriteError::NotRead);
    }
    let (known, outcome) = store.load_for_a_change()?;
    match outcome {
        LoadOutcome::NewerVersionKept { version, .. } => Err(WriteError::NewerVersion(version)),
        LoadOutcome::UnreadableKept => Err(WriteError::NotRead),
        // Damaged, and still in its place: another program has it.
        LoadOutcome::RecoveredFromCorrupt { backup, .. } if !backup.exists() => {
            Err(WriteError::NotRead)
        }
        _ => Ok(known),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::{GlassStyle, ToneChoice};
    use crate::scenes::SceneId;
    use crate::widgets::{WidgetKind, WidgetSize};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn store() -> io::Result<(tempfile::TempDir, SettingsStore)> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::in_dir(dir.path());
        Ok((dir, store))
    }

    #[test]
    fn the_dock_starts_as_the_taskbar_was() {
        let mut dock = DockSettings::default();
        dock.like_the_taskbar(false);
        assert_eq!(dock, DockSettings::default());
        dock.like_the_taskbar(true);
        assert_eq!(dock.hide, DockHide::Always);
        assert!(!dock.reserve_space);
        assert_eq!(
            DockSettings {
                hide: DockHide::Never,
                reserve_space: true,
                ..dock
            },
            DockSettings::default()
        );
    }

    #[test]
    fn writer_applies_changes_in_order() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        let writer = SettingsWriter::new(store, || {})?;
        let orders = [
            TrayOrder::new([TrayTile::Wifi, TrayTile::Battery]),
            TrayOrder::new([TrayTile::Battery, TrayTile::Wifi]),
        ];
        for n in 0..41 {
            let order = orders[n % 2];
            writer.change("tray order", move |settings| {
                settings.dock.tray_order = order;
            });
        }
        writer.finish();
        let saved = SettingsStore { path, shut: false }.read()?;
        assert_eq!(saved.dock.tray_order, orders[0]);
        Ok(())
    }

    #[test]
    fn writer_keeps_every_part_when_parts_change_at_once() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        let writer = std::sync::Arc::new(SettingsWriter::new(store, || {})?);
        let order = TrayOrder::new([TrayTile::Clock, TrayTile::Sound]);
        let parts: Vec<_> = (0..3)
            .map(|part| {
                let writer = std::sync::Arc::clone(&writer);
                std::thread::spawn(move || {
                    for _ in 0..30 {
                        match part {
                            0 => writer.change("tray order", move |settings| {
                                settings.dock.tray_order = order;
                            }),
                            1 => writer
                                .change("seconds", |settings| settings.dock.clock_seconds = true),
                            _ => writer.change("size", |settings| settings.dock.size = DockSize::L),
                        }
                    }
                })
            })
            .collect();
        for part in parts {
            part.join().map_err(|_| "a part panicked")?;
        }
        writer.finish();
        let saved = SettingsStore { path, shut: false }.read()?;
        assert_eq!(saved.dock.tray_order, order);
        assert!(saved.dock.clock_seconds);
        assert_eq!(saved.dock.size, DockSize::L);
        Ok(())
    }

    #[test]
    fn writer_never_overwrites_a_newer_file() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        let newer = format!(r#"{{"version": {}}}"#, SETTINGS_VERSION + 1);
        std::fs::write(&path, &newer)?;
        let writer = SettingsWriter::new(store, || {})?;
        writer.change("seconds", |settings| settings.dock.clock_seconds = true);
        writer.finish();
        assert_eq!(std::fs::read_to_string(&path)?, newer);
        writer.change("after the end", |settings| {
            settings.dock.clock_seconds = false;
        });
        Ok(())
    }

    #[test]
    fn what_follows_a_change_hears_whether_it_was_saved() -> TestResult {
        let (dir, store) = store()?;
        let path = store.path().to_owned();
        let writer = SettingsWriter::new(store, || {})?;
        let (tell, told) = mpsc::channel();
        let ask = |size: DockSize| {
            let tell = tell.clone();
            writer.change_now(
                "size",
                move |settings| std::mem::replace(&mut settings.dock.size, size),
                move |saved| {
                    let _ = tell.send(saved.map(|(was, now)| (was, now.dock.size)).ok());
                },
            );
        };
        ask(DockSize::L);
        let was = Settings::default().dock.size;
        assert_eq!(told.recv()?, Some((was, DockSize::L)));
        assert_eq!(
            SettingsStore {
                path: path.clone(),
                shut: false
            }
            .read()?
            .dock
            .size,
            DockSize::L
        );
        let (seen, saw) = mpsc::channel();
        writer.look("size", move |settings| {
            let _ = seen.send(settings.dock.size);
        });
        assert_eq!(saw.recv()?, DockSize::L);
        // Nothing can be written where the folder should be.
        drop(dir);
        std::fs::write(path.parent().ok_or("no folder")?, b"in the way")?;
        ask(DockSize::S);
        assert_eq!(told.recv()?, None);
        writer.finish();
        std::fs::remove_file(path.parent().ok_or("no folder")?)?;
        Ok(())
    }

    /// The disk is full (KD-163): what the user changes meanwhile counts,
    /// they are told once, and all of it is written once there is room.
    #[test]
    fn what_a_full_disk_refuses_is_kept_told_once_and_written_later() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(store.path(), V12)?;
        let before = std::fs::read(store.path())?;
        // The new file's place is taken, so no byte of it can be written;
        // the old one can still be read.
        let full = store.path().with_extension("tmp");
        std::fs::create_dir(&full)?;
        let pace = Pace {
            first: Duration::from_millis(10),
            most: Duration::from_millis(40),
            tell_after: Duration::from_millis(500),
        };
        let (tell, told) = mpsc::channel();
        let writer = SettingsWriter::at_pace(store.clone(), pace, move || {
            let _ = tell.send(());
        })?;
        writer.change("seconds", |settings| settings.dock.clock_seconds = true);
        let (then, heard) = mpsc::channel();
        writer.change_then(
            "size",
            |settings| settings.dock.size = DockSize::L,
            move |made| {
                let _ = then.send(made.is_ok_and(|((), now)| now.dock.clock_seconds));
            },
        );
        assert!(heard.recv()?, "it counts, with the one before it");
        let (then, heard) = mpsc::channel();
        writer.change_now(
            "scene",
            |settings| settings.scenes.on = Some(SceneId::Night),
            move |made| {
                let _ = then.send(made.is_err());
            },
        );
        assert!(heard.recv()?, "now or not at all: refused");
        let kept = |now: &Settings| {
            now.dock.clock_seconds && now.dock.size == DockSize::L && now.scenes.on.is_none()
        };
        assert!(writer.waits() && kept(&writer.read()?));
        assert!(told.try_recv().is_err(), "not at the first failure");
        told.recv_timeout(Duration::from_secs(20))?;
        std::thread::sleep(Duration::from_millis(600));
        assert!(told.try_recv().is_err(), "told once");
        assert!(std::fs::read(store.path())? == before, "the file is whole");

        // Room again, and nothing is changed any more.
        std::fs::remove_dir(&full)?;
        for _ in 0..200 {
            if !writer.waits() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!writer.waits() && kept(&store.read()?));

        // Full again, and the app quits as it gets room.
        std::fs::create_dir(&full)?;
        writer.change("size", |settings| settings.dock.size = DockSize::S);
        let (seen, saw) = mpsc::channel();
        writer.look("size", move |settings| {
            let _ = seen.send(settings.dock.size);
        });
        assert_eq!(saw.recv()?, DockSize::S, "a look has what waits");
        std::fs::remove_dir(&full)?;
        writer.finish();
        assert_eq!(store.read()?.dock.size, DockSize::S);
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_read_now_is_not_replaced() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        // There, but no bytes to be had from it, as with one held by
        // another program.
        std::fs::create_dir(&path)?;
        let writer = SettingsWriter::new(store, || {})?;
        let (tell, told) = mpsc::channel();
        writer.change_then(
            "seconds",
            |settings| settings.dock.clock_seconds = true,
            move |saved| {
                let _ = tell.send(saved.is_ok());
            },
        );
        assert!(!told.recv()?);
        writer.finish();
        assert!(path.is_dir(), "still where it was");
        Ok(())
    }

    /// At the start too: the pins and widgets of a file that is only held by
    /// another program are never lost, not even to the first save after it.
    #[test]
    fn a_start_that_cannot_read_the_file_leaves_it_alone() -> TestResult {
        let (dir, store) = store()?;
        std::fs::create_dir(store.path())?;
        let (settings, outcome) = store.load();
        assert_eq!(settings, Settings::default());
        assert_eq!(outcome, LoadOutcome::UnreadableKept);
        assert!(store.path().is_dir());
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1, "no copy, no new");

        // Free again: the user's file, which this run must not write to.
        std::fs::remove_dir(store.path())?;
        std::fs::write(store.path(), V12)?;
        let path = store.path().to_owned();
        let writer = SettingsWriter::new(store.shut(), || {})?;
        let (tell, told) = mpsc::channel();
        writer.change_then(
            "pinned apps",
            |settings| settings.apps.pinned.clear(),
            move |saved| {
                let _ = tell.send(matches!(saved, Err(WriteError::NotRead)));
            },
        );
        assert!(told.recv()?);
        writer.finish();
        assert_eq!(std::fs::read(path)?, V12.as_bytes());
        Ok(())
    }

    /// The tester's case (KD-062): held for two seconds, longer than a
    /// change waits. The start waits, and has the user's own settings.
    #[test]
    fn a_start_waits_for_a_file_held_for_two_seconds() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        // As this version wrote it, so the load has no reason to.
        let own = store::parse(V12.as_bytes())?.0.value;
        let bytes = serde_json::to_vec(&own)?;
        // Held for real, by a program that shares it with nobody.
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::write(&path, &bytes)?;
            let mut open = std::fs::OpenOptions::new();
            open.read(true).share_mode(0).open(&path)?
        };
        // Elsewhere a link to a folder, which can't be read as a file. The
        // file takes its place in one step: a start that finds nothing there
        // in between would rightly begin anew.
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(std::env::temp_dir(), &path)?;
        #[cfg(not(windows))]
        let held = bytes.clone();
        let freed = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            #[cfg(windows)]
            drop(held);
            #[cfg(not(windows))]
            taskbar_guard::atomic::write(&path, &held)?;
            io::Result::Ok(())
        });
        let (settings, outcome) = store.load();
        assert!(freed.join().is_ok_and(|done| done.is_ok()));
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(settings, own);
        assert_eq!(std::fs::read(store.path())?, bytes);
        Ok(())
    }

    #[test]
    fn first_run_writes_defaults() -> TestResult {
        let (_dir, store) = store()?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::CreatedDefaults);
        assert_eq!(settings, Settings::default());
        assert!(store.path().exists());
        assert_eq!(store.load(), (Settings::default(), LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn saved_settings_round_trip() -> TestResult {
        let (_dir, store) = store()?;
        let mut settings = Settings::default();
        settings.taskbar.mode = HideMode::AutoHide;
        settings.dock = DockSettings {
            edge: Edge::Right,
            size: DockSize::L,
            reserve_space: false,
            clock_seconds: true,
            tray_order: TrayOrder::new([TrayTile::Clock, TrayTile::Sound]),
            hide: DockHide::Always,
            last_hide: DockHide::Always,
            island: IslandMode::Off,
            corners: DockCorners::Pill,
        };
        store.save(&settings)?;
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""mode": "autoHide""#));
        assert!(text.contains(r#""size": "l""#));
        assert!(text.contains(r#""reserveSpace": false"#));
        assert!(text.contains(r#""hide": "always""#));
        assert!(text.contains(
            r#""trayOrder": [
      "clock",
      "sound",
      "battery",
      "wifi"
    ]"#
        ));
        Ok(())
    }

    #[test]
    fn version_1_gains_the_dock_section_and_keeps_the_rest() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":1,"taskbar":{"mode":"autoHide"}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 1 });
        assert_eq!(settings.taskbar.mode, HideMode::AutoHide);
        assert_eq!(settings.dock, DockSettings::default());
        assert!(settings.dock.reserve_space);
        // The upgraded file is written back, so the next start just loads it.
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn version_2_gains_the_apps_section_and_imports_pins_next() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":2,"taskbar":{"mode":"full"},"dock":{"size":"l","reserveSpace":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 2 });
        assert_eq!(settings.dock.size, DockSize::L);
        assert!(settings.apps.pinned.is_empty());
        assert!(!settings.apps.imported_taskbar_pins);
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn version_3_keeps_its_pins_and_reads_the_taskbar_pins_again() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":3,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true},
                "apps":{"pinned":[{"name":"Notepad","identity":{"exe":"C:\\notepad.exe"},
                "launch":{"kind":"exe","path":"C:\\notepad.exe"}}],"importedTaskbarPins":true}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 3 });
        assert_eq!(settings.apps.pinned.len(), 1);
        assert!(!settings.apps.imported_taskbar_pins);
        Ok(())
    }

    #[test]
    fn version_4_gets_the_clock_without_seconds() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":4,"taskbar":{"mode":"full"},"dock":{"size":"s","reserveSpace":false},
                "apps":{"pinned":[],"importedTaskbarPins":true}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 4 });
        assert_eq!(settings.dock.size, DockSize::S);
        assert!(!settings.dock.reserve_space);
        assert!(!settings.dock.clock_seconds);
        assert!(settings.apps.imported_taskbar_pins);
        Ok(())
    }

    #[test]
    fn version_5_gets_the_tiles_in_windows_order() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":5,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":true},"apps":{"pinned":[],"importedTaskbarPins":true}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 5 });
        assert!(settings.dock.clock_seconds);
        assert_eq!(settings.dock.tray_order, TrayOrder::DEFAULT);
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn version_6_keeps_every_tray_icon_in_the_dock() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":6,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":true,"trayOrder":["clock","sound","battery","wifi"]},
                "apps":{"pinned":[],"importedTaskbarPins":true}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 6 });
        assert_eq!(settings.tray_icons, TrayPlaces::default());
        assert!(settings.dock.clock_seconds);
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""trayIcons": {"#));
        Ok(())
    }

    #[test]
    fn version_7_gains_an_empty_desktop() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":7,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["battery","wifi","sound","clock"]},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 7 });
        assert!(settings.widgets.items.is_empty());
        Ok(())
    }

    #[test]
    fn version_8_gains_keep_awake_options() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":8,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["battery","wifi","sound","clock"]},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[{"id":1,"kind":"date","size":"M","x":24,"y":24}]}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 8 });
        assert_eq!(settings.keep_awake, KeepAwakeOptions::DEFAULT);
        assert_eq!(settings.widgets.items.len(), 1);
        Ok(())
    }

    #[test]
    fn version_9_never_hides_the_dock() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":9,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":false,
                "clockSeconds":true,"trayOrder":["battery","wifi","sound","clock"]},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 9 });
        assert_eq!(settings.dock.hide, DockHide::Never);
        assert!(!settings.dock.reserve_space);
        assert!(settings.dock.clock_seconds);
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""hide": "never""#));
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn version_10_leaves_alt_tab_to_windows() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":10,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["battery","wifi","sound","clock"],
                "hide":"always"},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 10 });
        assert!(!settings.shortcuts.alt_tab);
        assert_eq!(settings.dock.hide, DockHide::Always);
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""altTab": false"#));
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    /// The file as v11 wrote it, with Alt+Tab turned on.
    #[test]
    fn version_11_looks_for_updates() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{
  "version": 11,
  "taskbar": {
    "mode": "full"
  },
  "dock": {
    "size": "m",
    "reserveSpace": true,
    "clockSeconds": false,
    "trayOrder": [
      "battery",
      "wifi",
      "sound",
      "clock"
    ],
    "hide": "never"
  },
  "apps": {
    "pinned": [],
    "importedTaskbarPins": false
  },
  "trayIcons": {
    "shown": [],
    "hidden": []
  },
  "widgets": {
    "items": []
  },
  "keepAwake": {
    "minutes": 60,
    "screenOn": true,
    "pluggedOnly": false,
    "stopOnLock": true
  },
  "shortcuts": {
    "altTab": true
  }
}
"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 11 });
        assert!(settings.updates.check);
        assert!(settings.shortcuts.alt_tab);
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""check": true"#));
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    /// KD-068: the menu's row turned "When a window is in the way" into
    /// "Always" when clicked twice.
    #[test]
    fn the_menu_row_turns_hiding_off_and_back_to_the_last_choice() {
        use DockHide::{Always, InTheWay, Never};
        assert_eq!(Always.toggled(Always), Never);
        assert_eq!(InTheWay.toggled(InTheWay), Never);
        assert_eq!(Never.toggled(InTheWay), InTheWay);
        assert_eq!(Never.toggled(Always), Always);
        assert_eq!(Never.toggled(Never), Always);
    }

    /// KD-068, round 1L: the last hiding choice was only in memory, so
    /// after a restart the menu's row turned "When a window is in the way"
    /// into "Always".
    #[test]
    fn the_last_hiding_choice_is_kept_over_a_restart() -> TestResult {
        use DockHide::{Always, InTheWay, Never};
        let (_dir, store) = store()?;
        let mut settings = Settings::default();
        assert_eq!(settings.dock.toggled_hide(), Always, "before any choice");
        settings.dock.set_hide(InTheWay);
        settings.dock.set_hide(settings.dock.toggled_hide());
        assert_eq!(settings.dock.hide, Never);
        store.save(&settings)?;
        let (mut loaded, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Loaded);
        assert_eq!(loaded.dock.last_hide, InTheWay);
        let back = loaded.dock.toggled_hide();
        loaded.dock.set_hide(back);
        assert_eq!(loaded.dock.hide, InTheWay);
        Ok(())
    }

    #[test]
    fn a_file_without_the_last_hiding_choice_reads_as_always() -> TestResult {
        let (_dir, store) = store()?;
        let mut doc = serde_json::to_value(Settings::default())?;
        doc["dock"]
            .as_object_mut()
            .ok_or("no dock")?
            .remove("lastHide");
        std::fs::write(store.path(), serde_json::to_vec(&doc)?)?;
        let (loaded, _) = store.load();
        assert_eq!(loaded.dock.last_hide, DockHide::Always);
        Ok(())
    }

    #[test]
    fn hiding_when_a_window_is_in_the_way_is_kept() -> TestResult {
        let (_dir, store) = store()?;
        let mut settings = Settings::default();
        settings.dock.hide = DockHide::InTheWay;
        store.save(&settings)?;
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        let text = std::fs::read_to_string(store.path())?;
        assert!(text.contains(r#""hide": "inTheWay""#), "{text}");
        Ok(())
    }

    #[test]
    fn version_12_starts_with_clear_glass_and_the_wallpapers_tone() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":12,"taskbar":{"mode":"full"},"dock":{"size":"l","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["battery","wifi","sound","clock"],
                "hide":"never"},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false},"shortcuts":{"altTab":false},
                "updates":{"check":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 12 });
        assert_eq!(settings.glass, GlassSettings::default());
        // The rest is as it was.
        assert_eq!(settings.dock.size, DockSize::L);
        assert!(!settings.updates.check);
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    #[test]
    fn an_unknown_hide_mode_costs_only_itself() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":10,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":[],"hide":"sometimes"},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        let partly = LoadOutcome::Partly {
            from: 10,
            unread: 1,
            unseen: 0,
        };
        assert_eq!(outcome, partly);
        assert_eq!(settings.dock.hide, DockHide::Never);
        assert_eq!(settings.keep_awake.minutes, Some(120));
        Ok(())
    }

    #[test]
    fn a_hand_edited_tile_order_is_mended_not_rejected() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":15,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["sound","bluetooth","sound","clock"],
                "hide":"never"},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false},"shortcuts":{"altTab":false},
                "updates":{"check":true},"glass":{"style":"clear","tone":"auto"},
                "scenes":{"on":null,"keys":true},
                "wallpapers":{"picks":{},"folder":null,"every":"day","shuffle":false}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 15 });
        assert_eq!(
            settings.dock.tray_order.tiles(),
            [
                TrayTile::Sound,
                TrayTile::Clock,
                TrayTile::Battery,
                TrayTile::Wifi
            ]
        );
        Ok(())
    }

    #[test]
    fn an_unknown_dock_size_costs_only_itself() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":2,"taskbar":{"mode":"full"},"dock":{"size":"xl","reserveSpace":false}}"#,
        )?;
        let (settings, _) = store.load();
        assert_eq!(settings.dock.size, DockSize::M);
        assert!(!settings.dock.reserve_space);
        Ok(())
    }

    #[test]
    fn a_damaged_file_with_no_good_copy_is_kept_aside_and_defaults_used() -> TestResult {
        let (dir, store) = store()?;
        std::fs::write(store.path(), b"{\"version\": 2, \"taskbar\": ")?;
        let (settings, outcome) = store.load();
        let defaults = Settings {
            lost_widgets: settings.lost_widgets,
            ..Settings::default()
        };
        assert_eq!(settings, defaults);
        assert!(settings.lost_widgets > 0, "what widgets kept stays");
        let LoadOutcome::RecoveredFromCorrupt { backup, from_good } = outcome else {
            return Err(format!("unexpected outcome {outcome:?}").into());
        };
        assert!(!from_good);
        assert!(backup.starts_with(dir.path()));
        assert_eq!(std::fs::read(&backup)?, b"{\"version\": 2, \"taskbar\": ");
        assert_eq!(store.load().1, LoadOutcome::Loaded);
        Ok(())
    }

    #[test]
    fn an_unknown_taskbar_mode_costs_only_itself() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":2,"taskbar":{"mode":"sideways"},"dock":{"size":"l","reserveSpace":true}}"#,
        )?;
        let (settings, _) = store.load();
        assert_eq!(settings.taskbar.mode, HideMode::Full);
        assert_eq!(settings.dock.size, DockSize::L);
        Ok(())
    }

    #[test]
    fn newer_file_is_never_overwritten() -> TestResult {
        let (_dir, store) = store()?;
        let newer = br#"{"version":99,"taskbar":{"mode":"full"},"future":true}"#;
        std::fs::write(store.path(), newer)?;
        let (settings, outcome) = store.load();
        let expected = Settings {
            taskbar: TaskbarSettings {
                mode: HideMode::Full,
            },
            ..Settings::default()
        };
        assert_eq!(settings, expected);
        // "future", and every section but the version and the taskbar.
        let own = serde_json::to_value(Settings::default())?;
        let sections = own.as_object().ok_or("not an object")?.len();
        assert_eq!(
            outcome,
            LoadOutcome::NewerVersionKept {
                version: 99,
                left_out: 1 + sections - 2
            }
        );
        assert_eq!(std::fs::read(store.path())?, newer);
        assert_eq!(std::fs::read(store.newer_copy(99))?, newer);
        Ok(())
    }

    /// KD-048: a file from a newer build keeps the pins, the widgets and
    /// every other field this build knows. Unknown fields, nested ones, an
    /// unknown value and one pin this build can't read cost only themselves.
    #[test]
    fn a_newer_file_keeps_what_this_version_knows() -> TestResult {
        let (_dir, store) = store()?;
        let (base, _) = migrate(serde_json::from_str(V12)?)?;
        let mut doc = serde_json::to_value(&base)?;
        doc["version"] = Value::from(SETTINGS_VERSION + 3);
        doc["moods"] = serde_json::json!({ "focus": { "pins": [] } });
        doc["dock"]["placement"] = Value::from("top");
        doc["dock"]["hide"] = Value::from("whenScenesSayHide");
        doc["apps"]["pinned"][0]["scene"] = Value::from("focus");
        doc["apps"]["pinned"][1]["launch"] = serde_json::json!({ "kind": "teleport" });
        doc["widgets"]["items"][0]["tone"] = Value::from("auto");
        let bytes = serde_json::to_vec(&doc)?;
        std::fs::write(store.path(), &bytes)?;

        let (settings, outcome) = store.load();
        assert_eq!(
            outcome,
            LoadOutcome::NewerVersionKept {
                version: SETTINGS_VERSION + 3,
                left_out: 6
            }
        );
        let mut pinned = base.apps.pinned.clone();
        pinned.remove(1);
        assert_eq!(settings.apps.pinned, pinned);
        assert!(settings.apps.pinned.len() >= 2);
        assert_eq!(settings.widgets, base.widgets);
        assert!(!settings.widgets.items.is_empty());
        assert_eq!(settings.dock.hide, DockSettings::default().hide);
        assert_eq!(settings.dock.size, base.dock.size);
        assert_eq!(settings.tray_icons, base.tray_icons);
        assert_eq!(settings.keep_awake, base.keep_awake);
        assert_eq!(std::fs::read(store.path())?, bytes);
        assert_eq!(
            std::fs::read(store.newer_copy(SETTINGS_VERSION + 3))?,
            bytes
        );
        Ok(())
    }

    #[test]
    fn a_newer_file_that_isnt_settings_still_starts() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(store.path(), br#"{"version":99,"taskbar":7}"#)?;
        let (settings, outcome) = store.load();
        assert_eq!(settings, Settings::default());
        assert!(matches!(
            outcome,
            LoadOutcome::NewerVersionKept { version: 99, .. }
        ));
        Ok(())
    }

    /// A v12 file as the v12 build wrote it, with pins and widgets. Every
    /// later version's step is checked against it.
    const V12: &str = include_str!("settings/v12.json");

    /// Real files, each written by the version it is of: v12 by the first
    /// combined build, v13 by the glass (#131), v14 with Scenes in use, v15
    /// with wallpapers picked, v16 with the dock on the left as well, v17
    /// hiding while a window is in the way, by a build that had neither
    /// wallpapers nor edges yet, v18 with the Island on Always, v19 with a
    /// widget only in the dock and two taken out of it, v20 with the
    /// corners on Slight. Each has pins and widgets of the user's.
    const FILES: [(u32, &str); 9] = [
        (12, V12),
        (13, include_str!("settings/v13.json")),
        (14, include_str!("settings/v14.json")),
        (15, include_str!("settings/v15.json")),
        (16, include_str!("settings/v16.json")),
        (17, include_str!("settings/v17.json")),
        (18, include_str!("settings/v18.json")),
        (19, include_str!("settings/v19.json")),
        (20, include_str!("settings/v20.json")),
    ];

    /// Whether `now` has all of `was`, as it was. A field added since is fine.
    fn holds(now: &Value, was: &Value) -> bool {
        match (now, was) {
            (Value::Object(now), Value::Object(was)) => was
                .iter()
                .all(|(key, was)| now.get(key).is_some_and(|now| holds(now, was))),
            _ => now == was,
        }
    }

    /// No upgrade resets anything (KD-062's list): the pins, the widgets,
    /// the glass and the Scenes each file holds are there after it, saved
    /// as this version's and the same when opened again, the Island's
    /// choice and the widgets taken out of the dock as the file says, and
    /// nothing is put aside as damaged.
    #[test]
    fn every_file_since_v12_loads_whole() -> TestResult {
        assert_eq!(
            FILES.last().map(|(version, _)| *version),
            Some(SETTINGS_VERSION),
            "a new version adds its own file here"
        );
        for (version, file) in FILES {
            let doc: Value = serde_json::from_str(file)?;
            let (dir, store) = store()?;
            std::fs::write(store.path(), file)?;
            let (settings, outcome) = store.load();
            if version == SETTINGS_VERSION {
                assert_eq!(outcome, LoadOutcome::Loaded);
            } else {
                assert_eq!(outcome, LoadOutcome::Migrated { from: version });
            }
            assert!(!settings.apps.pinned.is_empty(), "v{version}: pins");
            assert!(settings.widgets.items.len() >= 2, "v{version}: widgets");

            // In what is used now, and in what is on the disk.
            let saved = serde_json::from_slice::<Value>(&std::fs::read(store.path())?)?;
            assert_eq!(
                saved.get("version"),
                Some(&Value::from(SETTINGS_VERSION)),
                "v{version}: saved as this version's"
            );
            for now in [serde_json::to_value(&settings)?, saved] {
                for (key, value) in doc.as_object().ok_or("not an object")? {
                    let kept = now.get(key).is_some_and(|now| holds(now, value));
                    assert!(key == "version" || kept, "v{version}: {key} changed");
                }
            }
            // What came after it starts as a new install has it.
            if version < 13 {
                assert_eq!(settings.glass, GlassSettings::default());
            }
            if version < 14 {
                assert_eq!(settings.scenes, ScenesSettings::default());
            }
            if doc.get("wallpapers").is_none() {
                assert_eq!(settings.wallpapers, WallpaperSettings::default());
            }
            // The Island steps aside for windows unless the file says
            // otherwise (KD-419).
            let island = if version < 18 {
                IslandMode::Automatic
            } else {
                IslandMode::Always
            };
            assert_eq!(settings.dock.island, island, "v{version}: the Island");
            // The bar's corners stay as they were until the user picks
            // others (KD-464).
            let corners = if version < 20 {
                DockCorners::Rounded
            } else {
                DockCorners::Slight
            };
            assert_eq!(settings.dock.corners, corners, "v{version}: the corners");
            // Only Edit dock (v19) takes widgets out of the dock (KD-417):
            // an older file has none taken out.
            if version < 19 {
                assert!(settings.taken_out.is_empty(), "v{version}: none taken out");
            }
            assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
            assert!(store.good_copy().exists());
            assert_eq!(std::fs::read_dir(dir.path())?.count(), 2, "nothing aside");
        }
        Ok(())
    }

    /// A start, a lock or a recycle writes nothing unless the user changed
    /// something: not for a v17 file without wallpapers, which gets them on
    /// every load, and not on the load after an upgrade.
    #[test]
    fn a_second_load_writes_nothing() -> TestResult {
        let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
        for (version, file) in FILES {
            let (_dir, store) = store()?;
            std::fs::write(store.path(), file)?;
            store.load();
            if version == SETTINGS_VERSION {
                assert_eq!(std::fs::read_to_string(store.path())?, file, "v{version}");
            }
            let both = [store.path().to_path_buf(), store.good_copy()];
            for path in &both {
                let open = std::fs::File::options().write(true).open(path)?;
                open.set_modified(long_ago)?;
            }
            // The first load's copy is of the file before an upgrade, so
            // the second renews it, and the file itself is left alone.
            assert_eq!(store.load().1, LoadOutcome::Loaded);
            assert_eq!(
                std::fs::metadata(&both[0])?.modified()?,
                long_ago,
                "v{version}"
            );
            if version == SETTINGS_VERSION {
                assert_eq!(std::fs::metadata(&both[1])?.modified()?, long_ago);
            }
            std::fs::File::options()
                .write(true)
                .open(&both[1])?
                .set_modified(long_ago)?;
            store.load();
            for path in &both {
                assert_eq!(std::fs::metadata(path)?.modified()?, long_ago, "v{version}");
            }
        }
        Ok(())
    }

    /// KD-417: a file the build before Edit dock wrote (a6c0bf9f), with the
    /// Desktop and four Scenes in use, widgets in their docks and some that
    /// wait for room. Every widget is where it was, on the desktop and in the
    /// dock, and none is taken for one that is only in the dock.
    #[test]
    fn the_build_before_edit_dock_has_every_widget_where_it_was() -> TestResult {
        let file = include_str!("settings/v17-scenes.json");
        let was: Value = serde_json::from_str(file)?;
        let (_dir, store) = store()?;
        std::fs::write(store.path(), file)?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 17 });
        assert!(settings.taken_out.is_empty());
        let mut layouts = vec![("the Desktop", &settings.widgets, was.get("widgets"))];
        let scenes = [
            (SceneId::Focus, "/scenes/scenes/focus/set/widgets"),
            (SceneId::Stream, "/scenes/scenes/stream/set/widgets"),
            (SceneId::Night, "/scenes/scenes/night/set/widgets"),
            (SceneId::Create, "/scenes/scenes/create/set/widgets"),
        ];
        for (scene, at) in scenes {
            let kept = settings.scenes.scenes.get(&scene).ok_or(at)?;
            let set = kept.set.as_ref().ok_or(at)?;
            layouts.push((at, &set.widgets, was.pointer(at)));
        }
        for (of, now, was) in layouts {
            assert_eq!(Some(&serde_json::to_value(now)?), was, "{of}");
            assert!(!now.dock.is_empty(), "{of} has some in its dock");
            assert!(now.only_docked().is_empty(), "{of}");
        }
        // The same once it is saved as this version's.
        assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        Ok(())
    }

    /// KD-417: the numbers of widgets taken out of the dock are never a new
    /// widget's, or it would have what they kept.
    #[test]
    fn the_numbers_of_those_taken_out_are_theirs() -> TestResult {
        let mut settings = Settings::default();
        let area = (1536, 800);
        settings.widgets.add(WidgetKind::Clock, WidgetSize::S, area);
        settings.taken_out = vec![TakenOut {
            id: 40,
            kind: WidgetKind::QuickNote,
        }];
        assert_eq!(settings.highest_widget(), 40);
        let doc = serde_json::to_value(&settings)?;
        assert_eq!(known::highest_widget(&doc), Some(40));
        assert_eq!(migrate(doc)?.0.taken_out, settings.taken_out);
        // None, and the file doesn't say so.
        let none = serde_json::to_value(Settings::default())?;
        assert!(none.get("takenOut").is_none());
        // One that can't be read: the user's widgets aren't all known, so
        // nothing they kept is forgotten.
        let mut bad = serde_json::to_value(&settings)?;
        bad["takenOut"] = serde_json::json!("notes");
        let (_dir, store) = store()?;
        std::fs::write(store.path(), serde_json::to_vec(&bad)?)?;
        let (settings, outcome) = store.load();
        assert!(outcome.unseen(&settings) > 0);
        Ok(())
    }

    /// One bad value in a Scene costs that value: not the Scene, nor the
    /// others.
    #[test]
    fn one_bad_value_in_a_scene_costs_only_itself() -> TestResult {
        let whole: Value = serde_json::from_str(include_str!("settings/v14.json"))?;
        let (good, _) = migrate(whole.clone())?;
        for (at, bad) in [
            ("/scenes/scenes/focus/quiet", serde_json::json!("maybe")),
            (
                "/scenes/scenes/focus/set/widgets/items/0/size",
                serde_json::json!("XL"),
            ),
            (
                "/scenes/scenes/focus/set/pinned/0/launch",
                serde_json::json!(4),
            ),
            ("/scenes/on", serde_json::json!("party")),
        ] {
            let mut doc = whole.clone();
            *doc.pointer_mut(at).ok_or(at)? = bad;
            let (settings, _) = migrate(doc)?;
            assert_eq!(settings.apps, good.apps, "{at}");
            assert_eq!(settings.widgets, good.widgets, "{at}");
            assert_eq!(settings.scenes.desktop, good.scenes.desktop, "{at}");
            assert_eq!(settings.scenes.keys, good.scenes.keys, "{at}");
            let widgets = |settings: &Settings| {
                let away = settings.scenes.put_away_widgets();
                away.iter()
                    .map(|(_, layout)| layout.items.len())
                    .sum::<usize>()
            };
            assert_eq!(widgets(&settings), widgets(&good), "{at}");
        }
        Ok(())
    }

    /// What the files from v13 on hold isn't what a new install has, so the
    /// test above would see it reset.
    #[test]
    fn the_kept_files_hold_choices() -> TestResult {
        let [_, (_, v13), (_, v14), (_, v15), ..] = FILES;
        let glass = GlassSettings {
            style: GlassStyle::Frost,
            tone: ToneChoice::Dark,
        };
        assert_eq!(store::parse(v13.as_bytes())?.0.value.glass, glass);
        let settings = store::parse(v14.as_bytes())?.0.value;
        assert_eq!(settings.glass, glass);
        let scenes = settings.scenes;
        assert_eq!(scenes.on, Some(SceneId::Stream));
        assert!(scenes.quiet_off);
        let desktop = scenes.desktop.ok_or("no Desktop put away")?;
        assert_eq!((desktop.pinned.len(), desktop.widgets.items.len()), (3, 2));
        let focus = scenes.scenes.get(&SceneId::Focus).ok_or("no Focus")?;
        assert!(focus.quiet && focus.set.is_some());
        let settings = migrate(serde_json::from_str(v15)?)?.0;
        assert_eq!(
            settings.scenes,
            migrate(serde_json::from_str(v14)?)?.0.scenes
        );
        assert_eq!(settings.wallpapers.picks.len(), 2);
        assert!(settings.wallpapers.folder.is_some());
        Ok(())
    }

    #[test]
    fn read_never_touches_the_file() -> TestResult {
        let (dir, store) = store()?;
        assert!(matches!(store.read(), Err(SettingsError::Io(_))));
        std::fs::write(store.path(), b"{\"version\": 2, \"tas")?;
        assert!(matches!(store.read(), Err(SettingsError::Invalid(_))));
        let old = br#"{"version":1,"taskbar":{"mode":"full"}}"#;
        std::fs::write(store.path(), old)?;
        assert_eq!(store.read()?.dock, DockSettings::default());
        assert_eq!(std::fs::read(store.path())?, old);
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn a_v14_file_gets_the_wallpapers_and_keeps_the_rest() -> TestResult {
        let mut old = serde_json::to_value(Settings::default())?;
        old["version"] = 14.into();
        old["scenes"]["keys"] = false.into();
        old["dock"]["size"] = "l".into();
        old.as_object_mut()
            .and_then(|old| old.remove("wallpapers"))
            .ok_or("no wallpapers")?;
        let (settings, from) = migrate(old)?;
        assert_eq!(from, 14);
        assert_eq!(settings.dock.size, DockSize::L);
        assert!(!settings.scenes.keys, "the Scenes stay");
        assert_eq!(settings.wallpapers, WallpaperSettings::default());
        Ok(())
    }

    #[test]
    fn a_dock_from_before_it_could_move_is_on_the_bottom_edge() -> TestResult {
        let mut doc = serde_json::to_value(Settings::default())?;
        doc["dock"]
            .as_object_mut()
            .ok_or("no dock")?
            .remove("edge")
            .ok_or("no edge")?;
        for before in [13, 14, 15, 17] {
            doc["version"] = before.into();
            let (settings, from) = migrate(doc.clone())?;
            assert_eq!(from, before);
            assert_eq!(settings, Settings::default());
            assert_eq!(settings.dock.edge, Edge::Bottom);
        }
        // The file of the last version that shipped to testers.
        assert_eq!(
            migrate(serde_json::from_str(V12)?)?.0.dock.edge,
            Edge::Bottom
        );
        Ok(())
    }

    #[test]
    fn the_docks_edge_is_kept() -> TestResult {
        let (_dir, store) = store()?;
        for edge in [Edge::Top, Edge::Left, Edge::Right, Edge::Bottom] {
            let mut settings = Settings::default();
            settings.dock.edge = edge;
            store.save(&settings)?;
            assert_eq!(store.load(), (settings, LoadOutcome::Loaded));
        }
        assert_eq!(serde_json::to_value(Edge::Left)?, "left");
        Ok(())
    }

    #[test]
    fn a_document_without_a_version_is_this_versions() -> TestResult {
        let (settings, from) = migrate(serde_json::json!({"taskbar": {"mode": "autoHide"}}))?;
        assert_eq!(from, SETTINGS_VERSION);
        assert_eq!(settings.taskbar.mode, HideMode::AutoHide);
        assert!(migrate(serde_json::json!([1, 2])).is_err());
        Ok(())
    }
}
