//! Settings: one versioned JSON file, migrated on load, written atomically.
//!
//! A crash mid-write can't corrupt it (see [`taskbar_guard::atomic`]). If the
//! file is damaged anyway (disk error, hand edit), it is moved aside for
//! support and the app starts with defaults instead of failing.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use taskbar_guard::{HideMode, atomic};

use crate::appbar::DockSize;
use crate::apps::AppsSettings;
use crate::keep_awake::KeepAwakeOptions;
use crate::patient::{self, patiently};
use crate::tray_places::TrayPlaces;
use crate::widgets::WidgetLayout;

mod known;

/// Current settings format. Bump it and add a step to [`migrate`] when the
/// shape changes. Tonight's numbers (docs/lanes.md): glass 13, Scenes 14,
/// wallpapers 15, dock edges 16, in the way 17. A version this build skips
/// is one of those: a field it doesn't know is never in a file it reads.
pub const SETTINGS_VERSION: u32 = 17;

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
    /// The Keep awake widget's options.
    pub keep_awake: KeepAwakeOptions,
    /// Which keyboard shortcuts the dock takes beyond the taskbar's.
    pub shortcuts: ShortcutSettings,
    pub updates: UpdateSettings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShortcutSettings {
    /// "Use Kaleo's Alt+Tab": the dock's switcher instead of Windows'.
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
            size: DockSize::M,
            reserve_space: true,
            clock_seconds: false,
            tray_order: TrayOrder::DEFAULT,
            hide: DockHide::Never,
            last_hide: DockHide::first_choice(),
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
            keep_awake: KeepAwakeOptions::default(),
            shortcuts: ShortcutSettings::default(),
            updates: UpdateSettings::default(),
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
    /// The file was unreadable; it was moved to `backup` and defaults used.
    RecoveredFromCorrupt {
        backup: PathBuf,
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

impl LoadOutcome {
    /// Whether what was loaded is all the user has. If not, they may have
    /// widgets this run doesn't know of (the file couldn't be read, or is
    /// from a newer version), and nothing is saved: what a widget kept, its
    /// text or its alarm, must not be forgotten.
    #[must_use]
    pub const fn all_known(&self) -> bool {
        !matches!(self, Self::NewerVersionKept { .. } | Self::UnreadableKept)
    }
}

/// Brings any older settings document up to [`SETTINGS_VERSION`].
pub fn migrate(mut doc: Value) -> Result<(Settings, u32), SettingsError> {
    let from = doc
        .get("version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| SettingsError::Invalid("missing version".into()))?;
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
    // v17 hides the dock while a window is in the way ("inTheWay", which
    // an older build can't read, hence the version) and keeps the last
    // hiding choice ("lastHide", Always until the user picks one): both
    // come with their defaults, so no step is needed.
    obj.insert("version".into(), Value::from(SETTINGS_VERSION));
    let settings =
        serde_json::from_value(doc).map_err(|err| SettingsError::Invalid(err.to_string()))?;
    Ok((settings, from))
}

pub struct SettingsStore {
    path: PathBuf,
    shut: bool,
}

impl SettingsStore {
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join("settings.json"),
            shut: false,
        }
    }

    /// Changes through a writer of this store are refused: for a run that
    /// started without the user's settings ([`LoadOutcome::UnreadableKept`]).
    #[must_use]
    pub fn shut(self) -> Self {
        Self { shut: true, ..self }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads settings. Never fails: every problem ends in usable settings
    /// and a [`LoadOutcome`] that says what happened.
    pub fn load(&self) -> (Settings, LoadOutcome) {
        let bytes = match patient::read_at_start(&self.path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                let settings = Settings::default();
                // A failed first write is retried on the next save.
                let _ = self.save(&settings);
                return (settings, LoadOutcome::CreatedDefaults);
            }
            Err(_) => return (Settings::default(), LoadOutcome::UnreadableKept),
        };
        let parsed = serde_json::from_slice::<Value>(&bytes)
            .map_err(|err| SettingsError::Invalid(err.to_string()))
            .and_then(migrate);
        match parsed {
            Ok((settings, from)) if from == SETTINGS_VERSION => (settings, LoadOutcome::Loaded),
            Ok((settings, from)) => {
                let _ = self.save(&settings);
                (settings, LoadOutcome::Migrated { from })
            }
            Err(SettingsError::FromNewerVersion(version)) => self.newer(&bytes, version),
            Err(_) => self.recover(),
        }
    }

    /// The path of the copy kept of a file from settings `version`.
    #[must_use]
    pub fn newer_copy(&self, version: u32) -> PathBuf {
        self.path
            .with_file_name(format!("settings.v{version}.json"))
    }

    fn newer(&self, bytes: &[u8], version: u32) -> (Settings, LoadOutcome) {
        let copy = self.newer_copy(version);
        if !copy.exists() && atomic::write(&copy, bytes).is_err() {
            tracing::warn!(version, "settings: could not keep a copy of the newer file");
        }
        let known = serde_json::from_slice::<Value>(bytes)
            .ok()
            .and_then(known::read_known);
        let (settings, left_out) = known.map_or_else(
            || (Settings::default(), usize::MAX),
            |known| (known.settings, known.left_out),
        );
        (
            settings,
            LoadOutcome::NewerVersionKept { version, left_out },
        )
    }

    /// Reads the file without changing anything on disk: no migration
    /// write, no recovery. For picking up edits while the app runs, where a
    /// half-written or broken file must just be ignored until it is fixed.
    pub fn read(&self) -> Result<Settings, SettingsError> {
        parse(&std::fs::read(&self.path)?)
    }

    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let mut bytes = serde_json::to_vec_pretty(settings)
            .map_err(|err| SettingsError::Invalid(err.to_string()))?;
        bytes.push(b'\n');
        patiently(|| atomic::write(&self.path, &bytes))?;
        Ok(())
    }

    fn recover(&self) -> (Settings, LoadOutcome) {
        let backup = self
            .path
            .with_extension(format!("corrupt-{}.json", unix_seconds()));
        let settings = Settings::default();
        if std::fs::rename(&self.path, &backup).is_ok() {
            let _ = self.save(&settings);
        }
        (settings, LoadOutcome::RecoveredFromCorrupt { backup })
    }
}

/// One change to settings.json, with what it is for the log.
type Change = (&'static str, Box<dyn FnOnce(&mut Settings) + Send>);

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
pub struct SettingsWriter {
    queue: Mutex<Option<mpsc::Sender<Change>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl SettingsWriter {
    /// A writer for `store`, its thread started.
    ///
    /// # Errors
    /// When the thread can't be started.
    pub fn new(store: SettingsStore) -> io::Result<Self> {
        let (queue, changes) = mpsc::channel::<Change>();
        let thread = std::thread::Builder::new()
            .name("settings-writer".into())
            .spawn(move || {
                for (what, change) in changes {
                    let started = std::time::Instant::now();
                    let result = apply(&store, change);
                    // The disk's flush is most of it; a slow one is worth
                    // seeing in the log.
                    let ms = started.elapsed().as_millis();
                    match result {
                        Ok(()) if ms >= 1000 => tracing::warn!(ms, "{what} saved, slowly"),
                        Ok(()) => tracing::info!(ms, "{what} saved"),
                        Err(err) => tracing::warn!(%err, ms, "{what} not saved"),
                    }
                }
            })?;
        Ok(Self {
            queue: Mutex::new(Some(queue)),
            thread: Mutex::new(Some(thread)),
        })
    }

    /// Queues `change`; `what` names it in the log ("tray: order" logs
    /// "tray: order saved"). After [`Self::finish`]
    /// it is dropped, with a warning.
    pub fn change(&self, what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
        let queue = self.queue.lock().ok();
        let sent = queue
            .as_ref()
            .and_then(|queue| queue.as_ref())
            .is_some_and(|queue| queue.send((what, Box::new(change))).is_ok());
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

fn parse(bytes: &[u8]) -> Result<Settings, SettingsError> {
    let doc = serde_json::from_slice::<Value>(bytes)
        .map_err(|err| SettingsError::Invalid(err.to_string()))?;
    migrate(doc).map(|(settings, _)| settings)
}

/// Reads the file as it is now, changes it and saves it. A file from a
/// newer Kaleo Dock is never overwritten, nor is one that is there but
/// can't be read now.
fn apply(
    store: &SettingsStore,
    change: Box<dyn FnOnce(&mut Settings) + Send>,
) -> Result<(), WriteError> {
    if store.shut {
        return Err(WriteError::NotRead);
    }
    let read = match patiently(|| std::fs::read(&store.path)) {
        Ok(bytes) => parse(&bytes).ok(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(SettingsError::from(err).into()),
    };
    let (mut settings, outcome) =
        read.map_or_else(|| store.load(), |settings| (settings, LoadOutcome::Loaded));
    if let LoadOutcome::NewerVersionKept { version, .. } = outcome {
        return Err(WriteError::NewerVersion(version));
    }
    change(&mut settings);
    store.save(&settings)?;
    Ok(())
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let writer = SettingsWriter::new(store)?;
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
        let writer = std::sync::Arc::new(SettingsWriter::new(store)?);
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
        let writer = SettingsWriter::new(store)?;
        writer.change("seconds", |settings| settings.dock.clock_seconds = true);
        writer.finish();
        assert_eq!(std::fs::read_to_string(&path)?, newer);
        writer.change("after the end", |settings| {
            settings.dock.clock_seconds = false;
        });
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_read_now_is_not_replaced() -> TestResult {
        let (_dir, store) = store()?;
        let path = store.path().to_owned();
        // There, but no bytes to be had from it, as with one held by
        // another program.
        std::fs::create_dir(&path)?;
        let writer = SettingsWriter::new(store)?;
        writer.change("seconds", |settings| settings.dock.clock_seconds = true);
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
        let writer = SettingsWriter::new(store.shut())?;
        writer.change("pinned apps", |settings| settings.apps.pinned.clear());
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
        // Held for real, by a program that shares it with nobody.
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::write(&path, V12)?;
            let mut open = std::fs::OpenOptions::new();
            open.read(true).share_mode(0).open(&path)?
        };
        // Elsewhere a link to a folder, which can't be read as a file. The
        // file takes its place in one step: a start that finds nothing there
        // in between would rightly begin anew.
        #[cfg(not(windows))]
        std::os::unix::fs::symlink(std::env::temp_dir(), &path)?;
        let freed = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            #[cfg(windows)]
            drop(held);
            #[cfg(not(windows))]
            atomic::write(&path, V12.as_bytes())?;
            io::Result::Ok(())
        });
        let (settings, outcome) = store.load();
        assert!(freed.join().is_ok_and(|done| done.is_ok()));
        assert_eq!(outcome, LoadOutcome::Migrated { from: 12 });
        assert_eq!(settings, parse(V12.as_bytes())?);
        // The user's file, brought up to this version as every start does,
        // not defaults in its place.
        assert_eq!(parse(&std::fs::read(store.path())?)?, settings);
        assert!(settings.apps.pinned.len() >= 3);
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
            size: DockSize::L,
            reserve_space: false,
            clock_seconds: true,
            tray_order: TrayOrder::new([TrayTile::Clock, TrayTile::Sound]),
            hide: DockHide::Always,
            last_hide: DockHide::Always,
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
    fn an_unknown_hide_mode_counts_as_corrupt() -> TestResult {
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
        assert!(matches!(outcome, LoadOutcome::RecoveredFromCorrupt { .. }));
        assert_eq!(settings.dock.hide, DockHide::Never);
        Ok(())
    }

    #[test]
    fn a_hand_edited_tile_order_is_mended_not_rejected() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":12,"taskbar":{"mode":"full"},"dock":{"size":"m","reserveSpace":true,
                "clockSeconds":false,"trayOrder":["sound","bluetooth","sound","clock"],
                "hide":"never"},
                "apps":{"pinned":[],"importedTaskbarPins":true},"trayIcons":{},
                "widgets":{"items":[]},"keepAwake":{"minutes":120,"screenOn":false,
                "pluggedOnly":true,"stopOnLock":false},"shortcuts":{"altTab":false},
                "updates":{"check":true}}"#,
        )?;
        let (settings, outcome) = store.load();
        assert_eq!(outcome, LoadOutcome::Migrated { from: 12 });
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
    fn unknown_dock_size_counts_as_corrupt() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":2,"taskbar":{"mode":"full"},"dock":{"size":"xl","reserveSpace":true}}"#,
        )?;
        assert!(matches!(
            store.load().1,
            LoadOutcome::RecoveredFromCorrupt { .. }
        ));
        Ok(())
    }

    #[test]
    fn corrupt_file_is_kept_aside_and_defaults_used() -> TestResult {
        let (dir, store) = store()?;
        std::fs::write(store.path(), b"{\"version\": 2, \"taskbar\": ")?;
        let (settings, outcome) = store.load();
        assert_eq!(settings, Settings::default());
        let LoadOutcome::RecoveredFromCorrupt { backup } = outcome else {
            return Err(format!("unexpected outcome {outcome:?}").into());
        };
        assert!(backup.starts_with(dir.path()));
        assert_eq!(std::fs::read(&backup)?, b"{\"version\": 2, \"taskbar\": ");
        assert_eq!(store.load().1, LoadOutcome::Loaded);
        Ok(())
    }

    #[test]
    fn wrong_shape_counts_as_corrupt() -> TestResult {
        let (_dir, store) = store()?;
        std::fs::write(
            store.path(),
            br#"{"version":2,"taskbar":{"mode":"sideways"},"dock":{"size":"m","reserveSpace":true}}"#,
        )?;
        assert!(matches!(
            store.load().1,
            LoadOutcome::RecoveredFromCorrupt { .. }
        ));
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
        assert_eq!(
            outcome,
            LoadOutcome::NewerVersionKept {
                version: 99,
                // "future", and the seven sections it doesn't have.
                left_out: 8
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
        let mut doc: Value = serde_json::from_str(V12)?;
        let (base, _) = migrate(doc.clone())?;
        doc["version"] = Value::from(SETTINGS_VERSION + 3);
        doc["scenes"] = serde_json::json!({ "focus": { "pins": [] } });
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

    #[test]
    fn a_v12_file_keeps_every_field_through_every_step() -> TestResult {
        let doc: Value = serde_json::from_str(V12)?;
        let (settings, from) = migrate(doc.clone())?;
        assert_eq!(from, 12);
        assert!(settings.apps.pinned.len() >= 3);
        assert!(settings.widgets.items.len() >= 2);
        // Everything the v12 file held is still there, as it was. A section
        // may have gained fields since (v17's dock.lastHide); every field it
        // had is checked.
        let now = serde_json::to_value(&settings)?;
        for (key, value) in doc.as_object().ok_or("not an object")? {
            if key == "version" {
                continue;
            }
            match (value.as_object(), now.get(key).and_then(Value::as_object)) {
                (Some(was), Some(is)) => {
                    for (field, value) in was {
                        assert_eq!(
                            is.get(field),
                            Some(value),
                            "{key}.{field} changed on the way up"
                        );
                    }
                }
                _ => assert_eq!(now.get(key), Some(value), "{key} changed on the way up"),
            }
        }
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
    fn migrate_rejects_documents_without_a_version() {
        assert!(migrate(serde_json::json!({"taskbar": {"mode": "full"}})).is_err());
        assert!(migrate(serde_json::json!([1, 2])).is_err());
    }
}
