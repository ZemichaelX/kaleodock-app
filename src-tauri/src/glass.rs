//! What the glass is made of (Clear, Prism, Frost, Solid) and whether it is
//! light or dark, as the user set it in Settings. The rules are
//! `kaleo_core::glass`; here they reach the windows.
//!
//! - Solid is the look Windows' "Transparency effects" already had when it is
//!   off, so it goes the same way (`crate::solid`): one switch, two reasons.
//! - Light, Dark and Match Windows go through the tone thread
//!   (`crate::tone`), which still reads the wallpaper: a tone it wouldn't
//!   have picked may need glass/guard to be read.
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
pub use win::{ask_dark, choose_style, choose_tone, looked, settings, start};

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
    /// The user picked the tone: where it needs glass/guard, the guard lies
    /// over the style's own fill (`Fills::guarded`).
    pub asked: bool,
    /// The dock needs glass/guard. The popups say for themselves
    /// (`GlassLook`).
    pub guard_dock: bool,
    /// The widgets, the Island and the toast do.
    pub guard_desk: bool,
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
            guard_dock: false,
            guard_desk: false,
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
    use std::sync::Mutex;
    use std::time::Instant;

    use kaleo_core::appbar::Rect;
    use kaleo_core::glass::{
        Frosted, GlassSettings, GlassStyle, Small, ToneChoice, desk_guard, frost, screen_cells,
    };
    use kaleo_core::tone::Placement;
    use kaleo_core::win::wallpaper::{Picture, Sampler, Shown};
    use kaleo_core::win::{monitor, theme, wallpaper};
    use tauri::{AppHandle, WebviewWindow};
    use tauri_specta::Event;
    use tracing::{debug, info, warn};

    use super::{FrostView, GlassChanged, GlassView};

    /// What Frost's picture was made from: the same again needs no new one.
    #[derive(Clone, Debug, PartialEq)]
    struct Source {
        shown: Shown,
        monitor: Rect,
        desktop: Rect,
        scale: f64,
    }

    struct Blurred {
        source: Source,
        frosted: Frosted,
        url: String,
    }

    struct State {
        settings: GlassSettings,
        guard_dock: bool,
        guard_desk: bool,
        picture: Option<Blurred>,
        /// How many pictures there have been; never 0 while there is one.
        pictures: u32,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        settings: GlassSettings {
            style: GlassStyle::Clear,
            tone: ToneChoice::Auto,
        },
        guard_dock: false,
        guard_desk: false,
        picture: None,
        pictures: 0,
    });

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
        fn view(&self) -> GlassView {
            GlassView {
                style: self.settings.style.into(),
                asked: self.settings.tone != ToneChoice::Auto,
                guard_dock: self.guard_dock,
                guard_desk: self.guard_desk,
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
        tell(app, after);
        // Solid from now on, or no longer.
        crate::solid::settings_changed(app);
        // The tone, the guard and Frost's picture follow in a moment.
        crate::tone::settings_changed();
    }

    fn tell(app: &AppHandle, view: GlassView) {
        if let Err(err) = GlassChanged(view).emit(app) {
            warn!(%err, "glass: the pages were not told");
        }
    }

    /// The tone thread looked at the wallpaper `sampler` holds behind the
    /// dock on `monitor`. The pages hear of what that changed.
    pub fn looked(
        app: &AppHandle,
        sampler: &Sampler,
        monitor: Rect,
        guard_dock: bool,
        apps_dark: bool,
    ) {
        let glass = settings();
        // Auto never guards, so it needn't look.
        let guard_desk = glass.tone != ToneChoice::Auto && {
            let cells = sampler.last().map(|(shown, picture)| {
                let placement = placement(shown, picture, monitor, wallpaper::desktop());
                screen_cells(picture.map(small), &placement, shown.background)
            });
            desk_guard(glass, &cells.unwrap_or_default(), apps_dark)
        };
        let source = (glass.style == GlassStyle::Frost)
            .then(|| source(sampler, monitor))
            .flatten();
        let same =
            with(|state| state.picture.as_ref().map(|picture| &picture.source) == source.as_ref());
        // Drawn before the state is held: the pages ask for it meanwhile.
        let drawn = if same {
            None
        } else {
            source.map(|source| draw(sampler, source))
        };
        let (before, after) = with(|state| {
            let before = state.view();
            state.guard_dock = guard_dock;
            state.guard_desk = guard_desk;
            if !same {
                state.pictures += u32::from(drawn.is_some());
                state.picture = drawn;
            }
            (before, state.view())
        });
        if before != after {
            debug!(
                guard_dock,
                guard_desk,
                frost = after.frost,
                "glass: the pages follow"
            );
            tell(app, after);
        }
    }

    fn source(sampler: &Sampler, monitor: Rect) -> Option<Source> {
        let (shown, _) = sampler.last()?;
        let scale = monitor::primary_monitor()
            .filter(|(primary, _)| *primary == monitor)
            .map_or(1.0, |(_, scale)| scale);
        Some(Source {
            shown: shown.clone(),
            monitor,
            desktop: wallpaper::desktop(),
            scale,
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
