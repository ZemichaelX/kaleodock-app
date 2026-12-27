//! What the glass is made of (Clear, Prism, Frost, Solid) and whether it is
//! light or dark, as the user set it in Settings. The rules are
//! `kaleo_core::glass`; here they reach the windows.
//!
//! - Solid is the look Windows' "Transparency effects" already had when it is
//!   off, so it goes the same way (`crate::solid`): one switch, two reasons.
//! - Light, Dark and Match Windows go through the tone thread
//!   (`crate::tone`), which still reads the wallpaper.
//! - Whatever tone the desk has, the dock and each widget see for themselves
//!   whether they can be read where they are (`kaleo_core::glass::Desk`):
//!   the tone thread keeps the wallpaper in small cells, and a look is worked
//!   out once for each place, size, wallpaper and style.
//! - On Clear and Prism, which don't blur, it reads the picture once more, at
//!   a pixel for every 2 DIP, when the wallpaper, the screen or the style
//!   changes: fine stripes only show there.
//! - Frost's blurred wallpaper is made on that same thread, from the small
//!   picture it already holds, when the wallpaper, the screen or the style
//!   changes, and dropped when the style does. Nothing runs in between.
//!
//! Each page sets what it is told on its root (`src/glass/follow.ts`).

use kaleo_core::glass::{GlassStyle, ToneChoice};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[cfg(windows)]
pub use win::{
    FURTHER, ask_dark, backed, choose_style, choose_tone, dock_behind, dock_made,
    dock_on_wallpaper, dock_tone, dock_under, dock_well, icons, icons_are, looked, only_wallpaper,
    scene, scene_on, settings, settle_dock, shows_names, start, tray_begins, wallpaper_in,
    widget_looks,
};

/// A glass style, as the pages name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum GlassName {
    Clear,
    Prism,
    Frost,
    Solid,
}

impl From<GlassStyle> for GlassName {
    fn from(style: GlassStyle) -> Self {
        match style {
            GlassStyle::Clear => Self::Clear,
            GlassStyle::Prism => Self::Prism,
            GlassStyle::Frost => Self::Frost,
            GlassStyle::Solid => Self::Solid,
        }
    }
}

impl From<GlassName> for GlassStyle {
    fn from(name: GlassName) -> Self {
        match name {
            GlassName::Clear => Self::Clear,
            GlassName::Prism => Self::Prism,
            GlassName::Frost => Self::Frost,
            GlassName::Solid => Self::Solid,
        }
    }
}

/// Who decides between light and dark, as the pages name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ToneName {
    Auto,
    Light,
    Dark,
    Windows,
}

impl From<ToneChoice> for ToneName {
    fn from(tone: ToneChoice) -> Self {
        match tone {
            ToneChoice::Auto => Self::Auto,
            ToneChoice::Light => Self::Light,
            ToneChoice::Dark => Self::Dark,
            ToneChoice::Windows => Self::Windows,
        }
    }
}

impl From<ToneName> for ToneChoice {
    fn from(name: ToneName) -> Self {
        match name {
            ToneName::Auto => Self::Auto,
            ToneName::Light => Self::Light,
            ToneName::Dark => Self::Dark,
            ToneName::Windows => Self::Windows,
        }
    }
}

/// The glass of every surface on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GlassView {
    pub style: GlassName,
    /// The user picked the tone.
    pub asked: bool,
    /// How much of glass/guard's colour the dock needs, in percent; 0 is the
    /// style's own fill. Each widget (`WidgetLook`) and popup, the Island
    /// and the toast (`GlassLook`) say for themselves.
    pub guard_dock: u8,
    /// The help the dock's texts need (`WidgetLook::help`).
    #[specta(optional)]
    pub help_dock: u8,
    /// A desktop icon's name lies behind the dock's texts (`WidgetLook::backed`).
    #[specta(optional)]
    pub dock_backed: bool,
    /// Counts Frost's pictures: a new one is there to be read. 0 is none.
    pub frost: u32,
}

/// The glass changed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct GlassChanged(pub GlassView);

/// Frost's blurred wallpaper, placed for the page that asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FrostView {
    /// A small `data:image/bmp` picture of the whole screen.
    pub url: String,
    /// Where the screen's top left corner is on the page, and the screen's
    /// size, in CSS pixels.
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// The average colour behind the page's window, as RGB, for a surface
    /// that moves within it.
    pub tint: [u8; 3],
}

/// The glass now. A page asks once, as it starts, then follows
/// [`GlassChanged`].
#[tauri::command]
#[specta::specta]
pub fn read_glass() -> GlassView {
    #[cfg(windows)]
    {
        win::view()
    }
    #[cfg(not(windows))]
    {
        GlassView {
            style: GlassName::Clear,
            asked: false,
            guard_dock: 0,
            help_dock: 0,
            dock_backed: false,
            frost: 0,
        }
    }
}

/// Frost's picture for the window that asks, or `None` while there is none.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri hands arguments over by value.
pub fn read_frost(window: tauri::WebviewWindow) -> Option<FrostView> {
    #[cfg(windows)]
    {
        win::frost_for(&window)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

#[cfg(windows)]
mod win {
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};
    use std::time::Instant;

    use kaleo_core::appbar::Rect;
    use kaleo_core::glass::beside::{self, Shot};
    use kaleo_core::glass::made::Made;
    use kaleo_core::glass::names::Known;
    use kaleo_core::glass::{
        Behind, Desk, Frosted, GlassSettings, GlassStyle, Ground, InTone, Looks, Shows, Small,
        Surface, TextLook, ToneChoice, Under, Well, fine_size, frost, together,
    };
    use kaleo_core::scenes::{DESKTOP_MODE, SceneId};
    use kaleo_core::tone::{Linear, Placement, Tone};
    use kaleo_core::widgets::WidgetKind;
    use kaleo_core::win::wallpaper::{Further, Picture, ReadAhead, Sampler, Shown};
    use kaleo_core::win::{monitor, theme, wallpaper};
    use tauri::{AppHandle, WebviewWindow};
    use tauri_specta::Event;
    use tracing::{debug, info, warn};

    use super::{FrostView, GlassChanged, GlassView};

    /// What the wallpaper's cells and Frost's picture were made from: the
    /// same again needs no new ones.
    #[derive(Clone, Debug, PartialEq)]
    struct Source {
        shown: Shown,
        monitor: Rect,
        desktop: Rect,
        scale: f64,
        /// Whether the picture is looked at finely too.
        fine: bool,
    }

    struct Blurred {
        source: Source,
        frosted: Frosted,
        url: String,
    }

    struct State {
        settings: GlassSettings,
        /// The Scene that is on, whose accent the pages draw (`data-scene`).
        scene: &'static str,
        picture: Option<Blurred>,
        /// How many pictures there have been; never 0 while there is one.
        pictures: u32,
        /// What the dock and the widgets are read on, once the tone thread
        /// has looked, and what its cells were made from.
        desk: Option<(Desk, Option<Source>)>,
        /// The dock's glass, in physical pixels, and the widgets in it.
        dock_area: Rect,
        docked: Vec<WidgetKind>,
        /// How far from the dock's end the tray begins, as its page says.
        tray: Option<i32>,
        dock: Looks,
        dock_look: Option<TextLook>,
        /// The dock's look on the wallpaper alone: what it is while windows
        /// keep clear of it, and what is kept from one start to the next.
        dock_plain: Option<TextLook>,
        /// What a dock that can lie over windows is read on (KD-404).
        behind: Behind,
        widgets: Looks<Vec<InTone>>,
        /// Where the desktop's icons are, as far as Windows has said (KD-462).
        icons: Known,
        /// One of their names lies behind the dock's texts, and behind those
        /// of so many widgets.
        dock_backed: bool,
        widgets_backed: usize,
        /// The widgets with more glass than the style's own, as last logged.
        thicker: Vec<(Surface, TextLook)>,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        settings: GlassSettings {
            style: GlassStyle::Clear,
            tone: ToneChoice::Auto,
        },
        scene: DESKTOP_MODE,
        picture: None,
        pictures: 0,
        desk: None,
        dock_area: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        docked: Vec::new(),
        tray: None,
        dock: Looks::new(),
        dock_look: None,
        dock_plain: None,
        behind: Behind::Wallpaper,
        widgets: Looks::new(),
        icons: Known::Asked,
        dock_backed: false,
        widgets_backed: 0,
        thicker: Vec::new(),
    });

    /// See [`read_ahead`].
    static AHEAD: Mutex<Option<(Source, Ground)>> = Mutex::new(None);

    fn with<T>(use_it: impl FnOnce(&mut State) -> T) -> T {
        // A panic while it was held leaves plain values, still usable.
        let mut state = STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        use_it(&mut state)
    }

    /// Takes the saved settings, before the first page starts.
    pub fn start(settings: GlassSettings) {
        with(|state| state.settings = settings);
        info!(style = ?settings.style, tone = ?settings.tone, "glass: as saved");
    }

    /// `scene` is on from here on, or the Desktop for `None`. Its accent is
    /// another one to read, so the dock and the widgets are to look again.
    pub fn scene_on(scene: Option<SceneId>) {
        let scene = scene.map_or(DESKTOP_MODE, SceneId::mode);
        with(|state| {
            if state.scene == scene {
                return;
            }
            state.scene = scene;
            // None before the first look, which then takes it.
            if let Some((desk, _)) = &mut state.desk {
                desk.scene = scene;
            }
            state.dock.forget();
            state.widgets.forget();
        });
    }

    /// The mode of the Scene that is on.
    pub fn scene() -> &'static str {
        with(|state| state.scene)
    }

    pub fn settings() -> GlassSettings {
        with(|state| state.settings)
    }

    /// The tone the user asked for is dark; `None` leaves it to what is
    /// behind the window.
    pub fn ask_dark() -> Option<bool> {
        settings()
            .tone
            .asked(theme::apps_use_dark())
            .map(kaleo_core::tone::Tone::is_dark)
    }

    pub(super) fn view() -> GlassView {
        with(|state| state.view())
    }

    impl State {
        /// A gadget that is clear at the dock's place is no window behind it
        /// (KD-496): held against the wallpaper and the icons each time one
        /// of the three is news.
        fn see_through(&mut self) {
            if let Some((desk, _)) = &self.desk {
                let was = std::mem::replace(&mut self.behind, Behind::Wallpaper);
                self.behind = desk.seen_through(was, self.icons.places());
            }
        }

        fn view(&self) -> GlassView {
            GlassView {
                style: self.settings.style.into(),
                asked: self.settings.tone != ToneChoice::Auto,
                guard_dock: self.dock_look.and_then(|look| look.guard).unwrap_or(0),
                help_dock: self.dock_look.map_or(0, |look| look.help),
                dock_backed: self.dock_backed && self.dock_look.is_some(),
                frost: self.picture.as_ref().map_or(0, |_| self.pictures),
            }
        }
    }

    /// Applies and saves a style. Main thread.
    pub fn choose_style(app: &AppHandle, style: GlassStyle) {
        choose(app, move |glass| glass.style = style);
    }

    /// Applies and saves a tone. Main thread.
    pub fn choose_tone(app: &AppHandle, tone: ToneChoice) {
        choose(app, move |glass| glass.tone = tone);
    }

    fn choose(app: &AppHandle, change: impl Fn(&mut GlassSettings) + Send + 'static) {
        let (before, after) = with(|state| {
            let before = state.view();
            change(&mut state.settings);
            (before, state.view())
        });
        crate::settings_write::change("glass", move |settings| change(&mut settings.glass));
        if before == after {
            return;
        }
        info!(style = ?after.style, asked = after.asked, "glass: changed");
        tell(app);
        // Solid from now on, or no longer.
        crate::solid::settings_changed(app);
        crate::desktop_names::ask(app);
        // The tone, the looks and Frost's picture follow in a moment.
        crate::tone::settings_changed();
    }

    /// Tells the pages the glass, after the state has it. Said twice.
    ///
    /// From the main thread an event's script goes to a page at once, ahead
    /// of what waits in the main thread's queue, and a page that has just
    /// started may still have its own listener's script in there: nobody
    /// hears the event, and the page's question was answered before it
    /// (KD-472). So it is said again from behind that queue. There the page
    /// either listens or asks later, and each time it hears the newest view.
    fn tell(app: &AppHandle) {
        fn say(app: &AppHandle) {
            if let Err(err) = GlassChanged(view()).emit(app) {
                warn!(%err, "glass: the pages were not told");
            }
        }
        say(app);
        let app = app.clone();
        // Asked for on the main thread itself, it would run at once.
        tauri::async_runtime::spawn(async move {
            let again = app.clone();
            if let Err(err) = app.run_on_main_thread(move || say(&again)) {
                warn!(%err, "glass: the pages were not told again");
            }
        });
    }

    /// The tone thread looked at the wallpaper `sampler` holds: the desk is
    /// in `tone`, with the dock's glass at `dock` on `monitor`. `true` where the dock and
    /// the widgets are to look again ([`settle_dock`], [`widget_looks`]).
    pub fn looked(
        app: &AppHandle,
        sampler: &Sampler,
        monitor: Rect,
        dock: Rect,
        tone: Tone,
    ) -> bool {
        let glass = settings();
        let source = source(sampler, monitor, glass.style);
        let known = with(|state| {
            let (desk, made_from) = state.desk.as_ref()?;
            (*made_from == source).then(|| desk.ground.clone())
        });
        let ground = known.unwrap_or_else(|| {
            let made = source.as_ref()?;
            made_ahead(source.as_ref()).or_else(|| Some(cells(sampler, made)))
        });
        let mut desk = Desk {
            glass,
            tone,
            solid: crate::solid::wanted(),
            ground,
            scene: scene(),
        };
        let frosted = source.clone().filter(|_| glass.style == GlassStyle::Frost);
        let same =
            with(|state| state.picture.as_ref().map(|picture| &picture.source) == frosted.as_ref());
        // Drawn before the state is held: the pages ask for it meanwhile.
        let drawn = if same {
            None
        } else {
            frosted.map(|source| draw(sampler, source))
        };
        let (before, after, again) = with(|state| {
            let before = state.view();
            // One may have come on since.
            desk.scene = state.scene;
            if !same {
                state.pictures += u32::from(drawn.is_some());
                state.picture = drawn;
            }
            let changed = state.desk.as_ref().is_none_or(|(known, _)| *known != desk);
            // A new wallpaper while the dock shows over the desktop: what
            // was read off the screen there was the old one (KD-404).
            let repainted = state
                .desk
                .as_ref()
                .is_some_and(|(known, _)| known.ground != desk.ground);
            if repainted {
                let was = std::mem::replace(&mut state.behind, Behind::Wallpaper);
                state.behind = was.after_wallpaper(state.dock_area);
            }
            if changed {
                state.dock.forget();
                state.widgets.forget();
            }
            state.desk = Some((desk, source));
            state.see_through();
            let moved = state.dock_area != dock;
            state.dock_area = dock;
            (before, state.view(), changed || moved)
        });
        if before != after {
            debug!(frost = after.frost, "glass: the pages follow");
            tell(app);
        }
        again
    }

    /// Whether the dock can be read where it is, with the widgets `docked` in
    /// it (`None`: the ones it had). `true` if its tone changed. Main thread.
    pub fn settle_dock(app: &AppHandle, docked: Option<Vec<WidgetKind>>) -> bool {
        let (before, after, look, toned, tray, backed) = with(|state| {
            let before = state.view();
            if let Some(docked) = docked {
                state.docked = docked;
            }
            let last = state.dock_look;
            if let Some((desk, _)) = &state.desk {
                let dock = Surface {
                    shows: Shows::Dock(state.docked.clone(), state.tray),
                    area: state.dock_area,
                };
                let looks = state.dock.of(vec![dock.clone()], |dock| {
                    let look = desk.look(dock);
                    say_thicker(desk, dock, look);
                    look
                });
                state.dock_plain = looks.first().copied();
                // Frost with its picture draws the wallpaper, whatever
                // lies behind the dock.
                let pictured = state.picture.is_some();
                state.dock_look = match &state.behind {
                    Behind::Wallpaper => state.dock_plain,
                    // Over windows: the same rule, on what is behind it,
                    // and the glass that keeps its words from reading.
                    behind => Some(desk.dock_look(behind, &dock, pictured)),
                };
                state.dock_backed = crate::desktop_names::may_be_behind_dock()
                    && desk.over_names(&state.behind, &dock, pictured, state.icons.places());
            }
            let look = state.dock_look;
            let toned = look.map(|look| look.tone) != last.map(|last| last.tone);
            (
                before,
                state.view(),
                look,
                toned,
                state.tray,
                state.dock_backed,
            )
        });
        if toned || before != after {
            info!(?look, tray, backed, "glass: the dock's look");
        }
        if before != after {
            tell(app);
        }
        toned
    }

    /// The tray begins `px` from the dock's end. `true` if that is news.
    pub fn tray_begins(px: i32) -> bool {
        with(|state| state.tray.replace(px) != Some(px))
    }

    /// The tone the dock has for itself, once it was looked at.
    pub fn dock_tone() -> Option<Tone> {
        with(|state| state.dock_look.map(|look| look.tone))
    }

    /// The tone the dock has on the wallpaper alone, whatever lies behind
    /// it now: a window's tone is not the wallpaper's, and is not kept for
    /// the next start (`tone_kept`).
    pub fn dock_on_wallpaper() -> Option<Tone> {
        with(|state| state.dock_plain.map(|look| look.tone))
    }

    /// The window the dock's look is for, if one is behind it.
    pub fn dock_under() -> Option<Under> {
        with(|state| state.behind.under())
    }

    /// What the dock's glass is made of now, where what is behind it shows
    /// through; `None` too before it was looked at.
    pub fn dock_made() -> Option<Made> {
        with(|state| {
            let (desk, _) = state.desk.as_ref()?;
            desk.dock_made(state.dock_look?, state.picture.is_some())
        })
    }

    /// What the dock is read on from here on (`crate::dock_behind`). `true`
    /// if that is news: the dock is to be settled again.
    pub fn dock_behind(change: impl FnOnce(Behind) -> Behind) -> bool {
        with(|state| {
            let was = std::mem::replace(&mut state.behind, Behind::Wallpaper);
            state.behind = change(was.clone());
            state.see_through();
            state.behind != was
        })
    }

    /// Whether `shot`, taken while the dock is there as `shown`, has nothing
    /// but the wallpaper and the desktop's icons in it at the window `under`
    /// the dock (KD-496).
    pub fn only_wallpaper(shown: &beside::Shown, shot: Shot<'_>, under: Rect) -> bool {
        with(|state| {
            let ground = state
                .desk
                .as_ref()
                .and_then(|(desk, _)| desk.ground.as_ref());
            ground
                .zip(state.icons.places())
                .is_some_and(|(ground, icons)| shown.only_wallpaper(shot, under, ground, icons))
        })
    }

    /// The well another app's tray icon needs on the dock as it looks now,
    /// when the icon is a glyph in one flat `ink`: none where it can be
    /// seen on the dock's glass there (`Desk::well_for`), and none before
    /// the dock was looked at.
    pub fn dock_well(ink: [u8; 3]) -> Option<Well> {
        with(|state| {
            let (Some((desk, _)), Some(look)) = (&state.desk, state.dock_look) else {
                return None;
            };
            // The tray's end only, where the icons stand. With a widget
            // pinned the dock's own lines span all of it, and over a
            // mixed wallpaper an icon would get a well for a spot it
            // doesn't stand on (lane 2's reading of this).
            let dock = Surface {
                shows: Shows::Dock(Vec::new(), state.tray),
                area: state.dock_area,
            };
            // On the glass as the dock has it: over a window, that window.
            let pictured = state.picture.is_some();
            desk.behind_dock(&state.behind, state.dock_area, pictured)
                .well_for(&dock, look, ink)
        })
    }

    /// The look of each widget on the desktop, given what it is and where
    /// (physical pixels): one tone for all of them ([`together`]). `None` is
    /// as the desk is, on the style's own glass. With each, whether a
    /// desktop icon's name lies behind a text of it.
    pub fn widget_looks(widgets: Vec<Surface>) -> Vec<Option<(TextLook, bool)>> {
        with(|state| {
            let Some((desk, _)) = &state.desk else {
                return vec![None; widgets.len()];
            };
            let placed = widgets.clone();
            let each = state.widgets.of(widgets, |widget| {
                let looks = desk.look_in_each(widget);
                debug!(?widget, ?looks, "glass: a widget's look in each tone");
                looks
            });
            let looks = together(&each);
            let pictured = state.picture.is_some();
            let icons = state.icons.places();
            let backed: Vec<bool> = placed
                .iter()
                .map(|widget| desk.over_names(&Behind::Wallpaper, widget, pictured, icons))
                .collect();
            state.widgets_backed = backed.iter().filter(|backed| **backed).count();
            let thicker: Vec<_> = (placed.into_iter().zip(looks.iter().copied()))
                .filter(|(_, look)| look.guard.is_some())
                .collect();
            for (widget, look) in &thicker {
                if !state.thicker.contains(&(widget.clone(), *look)) {
                    say_thicker(desk, widget, *look);
                }
            }
            let plain = TextLook {
                tone: desk.tone,
                guard: None,
                help: 0,
            };
            state.thicker = thicker;
            looks
                .into_iter()
                .zip(backed)
                .map(|(look, backed)| (look != plain || backed).then_some((look, backed)))
                .collect()
        })
    }

    /// What the texts over a picture are judged on, worked out while Windows
    /// puts it up: when it is there, the look is only to be picked (KD-444).
    pub const FURTHER: Further = Further {
        then: read_ahead,
        over: || {
            let _ = made_ahead(None);
        },
    };

    fn read_ahead(read: &ReadAhead<'_>) {
        let Some((fine, made_for)) = read.fine else {
            return;
        };
        let started = Instant::now();
        // The desktop's colour, which a picture that fills it covers.
        let background = with(|state| {
            let (_, made_from) = state.desk.as_ref()?;
            Some(made_from.as_ref()?.shown.background)
        });
        let source = Source {
            shown: Shown {
                path: Some(read.path.to_owned()),
                modified: read.modified,
                fit: made_for.fit,
                background: background.unwrap_or_default(),
            },
            monitor: made_for.monitor,
            desktop: wallpaper::desktop(),
            scale: made_for.scale,
            fine: true,
        };
        let ground = Ground::new(
            Some(small(read.picture)),
            Some(Small {
                bgra: &fine.bgra,
                width: fine.width,
                height: fine.height,
            }),
            &placement(
                &source.shown,
                Some(read.picture),
                source.monitor,
                source.desktop,
            ),
            source.shown.background,
            source.scale,
        );
        debug!(
            ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            "glass: the texts over the wallpaper are judged ahead"
        );
        *AHEAD.lock().unwrap_or_else(PoisonError::into_inner) = Some((source, ground));
    }

    /// The one worked out ahead, if it is of `source`. Let go of either way.
    fn made_ahead(source: Option<&Source>) -> Option<Ground> {
        let (made_from, ground) = AHEAD
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        (Some(&made_from) == source).then_some(ground)
    }

    /// Whether a name of one of the desktop's icons can show through the
    /// glass the user picked: only then it is asked where they are.
    pub fn shows_names() -> bool {
        let clear = !matches!(settings().style, GlassStyle::Solid | GlassStyle::Frost);
        clear && !crate::solid::wanted()
    }

    /// Windows said where the desktop's icons are, or didn't (`None`).
    /// `true` if that is news.
    pub fn icons_are(icons: Option<Vec<Rect>>) -> bool {
        with(|state| {
            let news = state.icons.hear(icons);
            state.see_through();
            news
        })
    }

    /// The places of the desktop's icons (`names::behind`). A copy: a caller
    /// that worked on them under this lock and asked for anything else here
    /// waited for itself for ever (run 51985324134).
    pub fn icons() -> Option<Vec<Rect>> {
        with(|state| state.icons.places().map(<[Rect]>::to_vec))
    }

    /// Whether the dock covers a name, and how many widgets do.
    pub fn backed() -> (bool, usize) {
        with(|state| (state.dock_backed, state.widgets_backed))
    }

    /// The wallpaper's colours in `area` (physical pixels), without the
    /// icons on it: what the Island is read on on the bare desktop (KD-441,
    /// KD-443). `None` where it could not be read, or is not looked at.
    pub fn wallpaper_in(area: Rect) -> Option<Vec<Linear>> {
        with(|state| state.desk.as_ref()?.0.ground.as_ref()?.colours_in(area))
    }

    /// Says which surface on the desktop has more glass than its style's
    /// own, how much, and which of its texts asked for it (KD-443).
    fn say_thicker(desk: &Desk, surface: &Surface, look: TextLook) {
        let Some(percent) = look.guard else {
            return;
        };
        let asked = desk.asked_by(surface, look);
        let read = desk.ground.is_some();
        info!(shows = ?surface.shows, percent, tone = ?look.tone, ?asked, read, "glass: more than the style's own on the desktop");
    }

    fn cells(sampler: &Sampler, source: &Source) -> Ground {
        let started = Instant::now();
        let picture = sampler.last().and_then(|(_, picture)| picture);
        let placement = placement(&source.shown, picture, source.monitor, source.desktop);
        let size = fine_size(&placement, source.scale);
        let path = source.shown.path.as_deref();
        // The fine copy came with the small one, in one read of the file
        // (KD-422); read here only where it didn't (another size, or the
        // style asked for it since).
        let kept = sampler
            .take_fine()
            .filter(|fine| source.fine && (fine.width, fine.height) == size)
            .map(|fine| fine.bgra);
        let read_now = kept.is_none();
        let fine = match (path, picture) {
            _ if kept.is_some() => kept,
            (Some(path), Some(_)) if source.fine => read_at(path, size),
            // Nothing but the desktop's colour, the same everywhere.
            _ => None,
        };
        let ground = Ground::new(
            picture.map(small),
            fine.as_deref().map(|bgra| Small {
                bgra,
                width: size.0,
                height: size.1,
            }),
            &placement,
            source.shown.background,
            source.scale,
        );
        let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        if fine.is_some() && read_now {
            // A second read of the file: said each time, with how long it
            // took (KD-422).
            info!(
                reader = "fine",
                ms,
                read_width = size.0,
                read_height = size.1,
                "glass: the wallpaper picture was read for the texts over it"
            );
        } else {
            debug!(
                ms,
                ?size,
                fine = fine.is_some(),
                "glass: the texts over the wallpaper are judged from the one read"
            );
        }
        ground
    }

    /// The picture in `path`, scaled to `size`: held only while the desk is
    /// made from it. `None` judges the texts by the small one.
    fn read_at(path: &Path, size: (u32, u32)) -> Option<Vec<u8>> {
        let whole = Rect {
            left: 0,
            top: 0,
            right: i32::try_from(size.0).ok()?,
            bottom: i32::try_from(size.1).ok()?,
        };
        wallpaper::Decoded::open(path)
            .and_then(|picture| picture.part(size, whole))
            .inspect_err(|err| warn!(%err, "glass: the wallpaper could not be read finely"))
            .ok()
    }

    fn source(sampler: &Sampler, monitor: Rect, style: GlassStyle) -> Option<Source> {
        let (shown, _) = sampler.last()?;
        let scale = monitor::primary_monitor()
            .filter(|(primary, _)| *primary == monitor)
            .map_or(1.0, |(_, scale)| scale);
        Some(Source {
            shown: shown.clone(),
            monitor,
            desktop: wallpaper::desktop(),
            scale,
            fine: matches!(style, GlassStyle::Clear | GlassStyle::Prism),
        })
    }

    fn placement(
        shown: &Shown,
        picture: Option<&Picture>,
        monitor: Rect,
        desktop: Rect,
    ) -> Placement {
        Placement {
            width: picture.map_or(1, |picture| picture.full_width),
            height: picture.map_or(1, |picture| picture.full_height),
            fit: shown.fit,
            monitor,
            desktop,
        }
    }

    fn small(picture: &Picture) -> Small<'_> {
        Small {
            bgra: &picture.bgra,
            width: picture.width,
            height: picture.height,
        }
    }

    fn draw(sampler: &Sampler, source: Source) -> Blurred {
        let started = Instant::now();
        let picture = sampler.last().and_then(|(_, picture)| picture);
        let placement = placement(&source.shown, picture, source.monitor, source.desktop);
        let frosted = frost(
            picture.map(small),
            &placement,
            source.shown.background,
            source.scale,
        );
        let url = frosted.url();
        info!(
            ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            bytes = url.len(),
            "glass: the wallpaper was blurred for Frost"
        );
        Blurred {
            source,
            frosted,
            url,
        }
    }

    pub(super) fn frost_for(window: &WebviewWindow) -> Option<FrostView> {
        let at = window.outer_position().ok()?;
        let size = window.inner_size().ok()?;
        let length = |px: u32| i32::try_from(px).unwrap_or(0);
        let area = Rect {
            left: at.x,
            top: at.y,
            right: at.x + length(size.width),
            bottom: at.y + length(size.height),
        };
        with(|state| {
            let picture = state.picture.as_ref()?;
            let Source { monitor, scale, .. } = picture.source;
            let css = |px: i32| f64::from(px) / scale;
            Some(FrostView {
                url: picture.url.clone(),
                left: css(monitor.left - at.x),
                top: css(monitor.top - at.y),
                width: css(monitor.width()),
                height: css(monitor.height()),
                tint: picture.frosted.tint(monitor, area),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_both_ways_and_read_as_the_file_has_them() -> serde_json::Result<()> {
        for style in [
            GlassStyle::Clear,
            GlassStyle::Prism,
            GlassStyle::Frost,
            GlassStyle::Solid,
        ] {
            let name = GlassName::from(style);
            assert_eq!(GlassStyle::from(name), style);
            assert_eq!(
                serde_json::to_string(&name)?,
                serde_json::to_string(&style)?
            );
        }
        for tone in [
            ToneChoice::Auto,
            ToneChoice::Light,
            ToneChoice::Dark,
            ToneChoice::Windows,
        ] {
            let name = ToneName::from(tone);
            assert_eq!(ToneChoice::from(name), tone);
            assert_eq!(serde_json::to_string(&name)?, serde_json::to_string(&tone)?);
        }
        Ok(())
    }
}
