//! Live window thumbnails drawn by DWM into one of our windows (the window
//! previews, and Peek's). DWM composes them; we only say where.

use tracing::debug;
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};

use crate::appbar::Rect;
use crate::preview::is_whole;
use crate::win::apps::is_minimized;
use crate::win::monitor::to_win;
use crate::win::peek::restored_rect;
use crate::win::peek_scene::{frame_bounds, window_rect};

/// The size in pixels a window's thumbnail will have, from its own
/// rectangle: for room to be left before one is asked for. `None` for a
/// window that is closing.
#[must_use]
pub fn window_size(source: HWND) -> Option<(i32, i32)> {
    let rect = frame_bounds(source).or_else(|| window_rect(source))?;
    (rect.width() > 0 && rect.height() > 0).then(|| (rect.width(), rect.height()))
}

/// One window's thumbnail, shown in `destination` until dropped.
#[derive(Debug)]
pub struct Thumbnail(isize);

impl Thumbnail {
    /// Starts a (hidden) thumbnail of `source` in `destination`.
    ///
    /// # Errors
    /// The window is gone, or DWM refused (for example a window of another
    /// desktop).
    pub fn register(destination: HWND, source: HWND) -> windows::core::Result<Self> {
        // SAFETY: plain handles; DWM checks them and fails for a dead one.
        unsafe { DwmRegisterThumbnail(destination, source) }.map(Self)
    }

    /// The size in pixels of the picture Windows has of the window, or
    /// `None` if it has none: one that is closing, or a minimised one that
    /// only has something as large as a title bar ([`is_whole`]).
    #[must_use]
    pub fn picture_size(&self, source: HWND) -> Option<(i32, i32)> {
        let size = self.source_size();
        if !is_minimized(source) {
            return size;
        }
        let own = restored_rect(source).map(|own| (own.width(), own.height()));
        let whole = size.zip(own).is_some_and(|(size, own)| is_whole(size, own));
        debug!(
            window = source.0 as isize,
            ?size,
            ?own,
            whole,
            "thumbnail: what Windows has of a minimised window"
        );
        size.filter(|_| whole)
    }

    /// The source window's size in pixels, or `None` if DWM can't say (a
    /// window that is closing).
    #[must_use]
    pub fn source_size(&self) -> Option<(i32, i32)> {
        // SAFETY: `self.0` is a live registration owned by `self`.
        let size: SIZE = unsafe { DwmQueryThumbnailSourceSize(self.0) }.ok()?;
        (size.cx > 0 && size.cy > 0).then_some((size.cx, size.cy))
    }

    /// Draws the thumbnail at `at` (the destination's client pixels), or
    /// hides it.
    ///
    /// # Errors
    /// DWM refused the update (the source window closed).
    pub fn show(&self, at: Rect, visible: bool) -> windows::core::Result<()> {
        self.show_part(at, None, visible)
    }

    /// As [`Self::show`], drawing only `part` of the source window (its
    /// own pixels), or all of it (`None`).
    ///
    /// # Errors
    /// DWM refused the update (the source window closed).
    pub fn show_part(
        &self,
        at: Rect,
        part: Option<Rect>,
        visible: bool,
    ) -> windows::core::Result<()> {
        self.show_faded(at, part, visible, u8::MAX)
    }

    /// As [`Self::show_part`], at `opacity` (255: fully).
    ///
    /// # Errors
    /// DWM refused the update (the source window closed).
    pub fn show_faded(
        &self,
        at: Rect,
        part: Option<Rect>,
        visible: bool,
        opacity: u8,
    ) -> windows::core::Result<()> {
        let source = if part.is_some() {
            DWM_TNP_RECTSOURCE
        } else {
            0
        };
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_VISIBLE
                | DWM_TNP_OPACITY
                | DWM_TNP_SOURCECLIENTAREAONLY
                | source,
            rcDestination: to_win(at),
            rcSource: to_win(part.unwrap_or_default()),
            opacity,
            fVisible: visible.into(),
            fSourceClientAreaOnly: false.into(),
        };
        // SAFETY: `self.0` is a live registration; `properties` outlives
        // the call.
        unsafe { DwmUpdateThumbnailProperties(self.0, &raw const properties) }
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        // SAFETY: `self.0` is our registration, unregistered once here.
        let _ = unsafe { DwmUnregisterThumbnail(self.0) };
    }
}
