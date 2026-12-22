//! What Peek's surface shows (`win::peek`), from the back: the wallpaper
//! as it looks now, then every other window on the monitor at 15%, in
//! their order. Only our own surface is drawn on: other apps' windows are
//! read, never changed.
//!
//! The wallpaper is a live DWM thumbnail of the desktop's window (Progman,
//! or the `WorkerW` Windows puts behind the icons) when DWM takes it; else
//! the surface paints the picture itself from Windows' wallpaper settings
//! (`IDesktopWallpaper`: picture, fit and background colour, read only).
//! With neither, the surface stays hidden rather than cover the screen
//! with a colour. Each other window is a DWM thumbnail of its visible
//! frame at its own place, at [`GHOST_OPACITY`]. DWM draws a thumbnail
//! over those registered before it, so they are registered from the
//! bottom of the z-order up, after the wallpaper.
//!
//! A scene belongs to its surface's window and goes with it
//! (`WM_NCDESTROY`), so a surface fading out keeps showing it to the end,
//! and every thumbnail is unregistered when the window goes, whichever
//! way Peek ends. All of this runs on the thread that owns the windows.

use std::cell::RefCell;
use std::path::Path;

use tracing::debug;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HDC, InvalidateRect, SRCCOPY,
    StretchDIBits,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

use crate::appbar::Rect;
use crate::peek::{GHOST_OPACITY, MAX_GHOSTS, ghost, picture_part, tile_into};
use crate::tone::{Fit, Placement};
use crate::win::apps::{desktop_window, seen_windows};
use crate::win::monitor::from_win;
use crate::win::thumbnail::Thumbnail;
use crate::win::wallpaper::{self, Decoded};

thread_local! {
    /// Each surface's scene, by its window.
    static SCENES: RefCell<Vec<(isize, Scene)>> = const { RefCell::new(Vec::new()) };
}

/// What one surface shows.
struct Scene {
    monitor: Rect,
    /// The wallpaper as we paint it, when DWM would not draw the desktop:
    /// top-down BGRA rows, the monitor's size.
    picture: Option<Vec<u8>>,
    /// The desktop's window and its thumbnail.
    desktop: Option<(isize, Thumbnail)>,
    /// The other windows and their thumbnails, bottom first.
    ghosts: Vec<(isize, Thumbnail)>,
}

impl Scene {
    fn has_wallpaper(&self) -> bool {
        self.desktop.is_some() || self.picture.is_some()
    }
}

fn key(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

fn with_scene<T>(surface: HWND, f: impl FnOnce(&mut Scene) -> T) -> Option<T> {
    SCENES.with(|scenes| {
        let mut scenes = scenes.try_borrow_mut().ok()?;
        let (_, scene) = scenes.iter_mut().find(|(at, _)| *at == key(surface))?;
        Some(f(scene))
    })
}

/// Takes the surface's scene out, to drop it outside the borrow.
fn take(surface: HWND) -> Option<Scene> {
    SCENES.with(|scenes| {
        let mut scenes = scenes.try_borrow_mut().ok()?;
        let at = scenes.iter().position(|(at, _)| *at == key(surface))?;
        Some(scenes.swap_remove(at).1)
    })
}

/// Sets the scene of `surface` (which covers `monitor`) for a Peek at
/// `target`: the wallpaper, kept while the monitor is the same, and the
/// other windows, read again. Whether there is a wallpaper to show:
/// without one the surface must stay hidden.
pub(super) fn stage(surface: HWND, monitor: Rect, target: HWND) -> bool {
    let kept = with_scene(surface, |scene| {
        if scene.monitor != monitor {
            return false;
        }
        // Before the new ones, so they are drawn over the wallpaper.
        scene.ghosts.clear();
        true
    })
    .unwrap_or(false);
    if !kept {
        drop(take(surface));
        let desktop = desktop(surface, monitor);
        let picture = if desktop.is_none() {
            painted(monitor)
        } else {
            None
        };
        let scene = Scene {
            monitor,
            picture,
            desktop,
            ghosts: Vec::new(),
        };
        SCENES.with(|scenes| {
            if let Ok(mut scenes) = scenes.try_borrow_mut() {
                scenes.push((key(surface), scene));
            }
        });
        // SAFETY: our live window; it paints its new picture (or nothing).
        let _ = unsafe { InvalidateRect(Some(surface), None, false) };
    }
    let ghosts = ghosts(surface, monitor, target);
    let count = ghosts.len();
    with_scene(surface, |scene| {
        scene.ghosts = ghosts;
        let wallpaper = match (&scene.desktop, &scene.picture) {
            (Some(_), _) => "desktop",
            (None, Some(_)) => "painted",
            (None, None) => "none",
        };
        // Counts only: never a window's title.
        debug!(ghosts = count, wallpaper, "peek: scene");
        scene.has_wallpaper()
    })
    .unwrap_or(false)
}

/// A window closed while Peek is on: its thumbnail goes. Whether the
/// surface still has a wallpaper to show.
pub(super) fn forget(surface: HWND, closed: isize) -> bool {
    let gone = with_scene(surface, |scene| {
        let mut gone: Vec<Thumbnail> = Vec::new();
        if scene.desktop.as_ref().is_some_and(|(at, _)| *at == closed) {
            gone.extend(scene.desktop.take().map(|(_, thumb)| thumb));
        }
        if let Some(at) = scene.ghosts.iter().position(|(at, _)| *at == closed) {
            gone.push(scene.ghosts.remove(at).1);
        }
        (gone, scene.has_wallpaper())
    });
    gone.is_some_and(|(_, wallpaper)| wallpaper)
}

/// The surface's window is going: its scene goes with it, every thumbnail
/// unregistered.
pub(super) fn release(surface: HWND) {
    drop(take(surface));
}

/// Paints the surface's picture into `dc`, if it has one.
pub(super) fn paint(surface: HWND, dc: HDC) -> bool {
    with_scene(surface, |scene| {
        let Some(picture) = &scene.picture else {
            return false;
        };
        let (width, height) = (scene.monitor.width(), scene.monitor.height());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
                biWidth: width,
                biHeight: -height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the DC from BeginPaint; `picture` holds `height` rows of
        // `width` pixels as `info` says, and outlives the call.
        unsafe {
            StretchDIBits(
                dc,
                0,
                0,
                width,
                height,
                0,
                0,
                width,
                height,
                Some(picture.as_ptr().cast()),
                &raw const info,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        };
        true
    })
    .unwrap_or(false)
}

/// The desktop's window, drawn live by DWM over the whole monitor, if DWM
/// takes it and it covers the monitor.
fn desktop(surface: HWND, monitor: Rect) -> Option<(isize, Thumbnail)> {
    let hwnd = desktop_window()?;
    let rect = window_rect(hwnd)?;
    if rect.intersection(&monitor) != Some(monitor) {
        return None;
    }
    let thumb = Thumbnail::register(surface, hwnd)
        .inspect_err(|err| debug!(%err, "peek: DWM did not take the desktop"))
        .ok()?;
    let at = ghost(rect, rect, monitor, thumb.source_size())?;
    thumb
        .show_faded(at.dest, at.source, true, u8::MAX)
        .inspect_err(|err| debug!(%err, "peek: DWM did not show the desktop"))
        .ok()?;
    Some((key(hwnd), thumb))
}

/// Every other window on the monitor, nearest the top first up to
/// [`MAX_GHOSTS`], as thumbnails at [`GHOST_OPACITY`], registered bottom
/// first.
fn ghosts(surface: HWND, monitor: Rect, target: HWND) -> Vec<(isize, Thumbnail)> {
    let mut on_monitor: Vec<(HWND, Rect, Rect)> = seen_windows(std::process::id())
        .into_iter()
        .filter(|hwnd| *hwnd != target)
        .filter_map(|hwnd| {
            let rect = window_rect(hwnd)?;
            let frame = frame_bounds(hwnd).unwrap_or(rect);
            frame.intersection(&monitor)?;
            Some((hwnd, rect, frame))
        })
        .collect();
    on_monitor.truncate(MAX_GHOSTS);
    on_monitor
        .into_iter()
        .rev()
        .filter_map(|(hwnd, rect, frame)| {
            let thumb = Thumbnail::register(surface, hwnd).ok()?;
            let at = ghost(rect, frame, monitor, thumb.source_size())?;
            thumb
                .show_faded(at.dest, at.source, true, GHOST_OPACITY)
                .ok()?;
            Some((key(hwnd), thumb))
        })
        .collect()
}

/// The wallpaper of `monitor` as Windows draws it, painted by us: the
/// background colour, and the picture at its fit. `None` when the
/// settings or the picture can't be read.
fn painted(monitor: Rect) -> Option<Vec<u8>> {
    let shown = wallpaper::shown_on(monitor)
        .inspect_err(|err| debug!(%err, "peek: the wallpaper setting could not be read"))
        .ok()?;
    let width = usize::try_from(monitor.width()).ok()?;
    let height = usize::try_from(monitor.height()).ok()?;
    let [red, green, blue] = shown.background;
    let mut bgra = [blue, green, red, u8::MAX].repeat(width * height);
    if let Some(path) = &shown.path {
        draw_picture(&mut bgra, path, shown.fit, monitor)
            .inspect_err(|err| debug!(%err, "peek: the wallpaper picture could not be read"))
            .ok()?;
    }
    Some(bgra)
}

/// Draws the picture in `path` at `fit` into `out` (the monitor's pixels).
fn draw_picture(out: &mut [u8], path: &Path, fit: Fit, monitor: Rect) -> windows::core::Result<()> {
    let decoded = Decoded::open(path)?;
    let width = usize::try_from(monitor.width()).unwrap_or(0);
    if fit == Fit::Tile {
        // Only what one screen can show of a tile is read.
        let part = Rect {
            left: 0,
            top: 0,
            right: i32::try_from(decoded.width)
                .unwrap_or(0)
                .min(monitor.width()),
            bottom: i32::try_from(decoded.height)
                .unwrap_or(0)
                .min(monitor.height()),
        };
        let tile = decoded.part((decoded.width, decoded.height), part)?;
        tile_into(
            out,
            width,
            &tile,
            usize::try_from(part.width()).unwrap_or(0),
        );
        return Ok(());
    }
    let placement = Placement {
        width: decoded.width,
        height: decoded.height,
        fit,
        monitor,
        desktop: wallpaper::desktop(),
    };
    let Some(at) = picture_part(&placement) else {
        return Ok(());
    };
    let rows = decoded.part(at.size, at.from)?;
    let row = usize::try_from(at.from.width()).unwrap_or(0) * 4;
    let (left, top) = (
        usize::try_from(at.at.0).unwrap_or(0),
        usize::try_from(at.at.1).unwrap_or(0),
    );
    for (y, from) in rows.chunks_exact(row.max(4)).enumerate() {
        let start = ((top + y) * width + left) * 4;
        if let Some(to) = out.get_mut(start..start + from.len()) {
            to.copy_from_slice(from);
        }
    }
    Ok(())
}

/// A window's rectangle on screen.
pub(super) fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: `rect` outlives the call; Windows checks the handle.
    unsafe { GetWindowRect(hwnd, &raw mut rect) }.ok()?;
    Some(from_win(rect))
}

/// A window's visible frame: its rectangle less the invisible resize
/// borders Windows adds around it.
pub(super) fn frame_bounds(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: `rect` is a RECT out-buffer of the size passed; DWM checks
    // the handle.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            std::ptr::from_mut(&mut rect).cast(),
            u32::try_from(size_of::<RECT>()).ok()?,
        )
    }
    .ok()?;
    let frame = from_win(rect);
    (frame.width() > 0 && frame.height() > 0).then_some(frame)
}
