//! What Windows shows as the wallpaper on a monitor, read small enough to
//! average, or in part at the size it is drawn (Peek paints it when DWM
//! won't draw the desktop). The caller's thread must have COM initialised.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{GENERIC_READ, RECT};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameDecode,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper,
    IDesktopWallpaper,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use tracing::{debug, info};

use super::monitor::from_win;
use crate::appbar::Rect;
use crate::tone::{Fit, Linear, Placement, average, coverage, with_background};

/// The longer side of the picture as read. The dock's strip is a few
/// percent of the screen's height, so this still gives it several rows.
const READ_SIDE: u32 = 256;

/// A look at the wallpaper that takes longer is said in the log.
const SLOW: Duration = Duration::from_secs(1);

/// At most this many steps are kept between two looks.
const STEPS_KEPT: usize = 32;

thread_local! {
    /// How long each step of the look under way took, in its order: read
    /// out only when the look was slow ([`Sampler::behind`]). A step's
    /// name says what was asked, never a file's name or path.
    static STEPS: std::cell::RefCell<Vec<(&'static str, Duration)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs one step of a look and keeps how long it took.
fn step<T>(name: &'static str, run: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let out = run();
    let took = began.elapsed();
    STEPS.with(|steps| {
        let mut steps = steps.borrow_mut();
        // A thread that opens pictures and never looks (the previews) must
        // not keep them for ever.
        if steps.len() < STEPS_KEPT {
            steps.push((name, took));
        }
    });
    out
}

/// The steps kept since the last call, as `name=ms` words, and none kept
/// after it.
fn steps_taken() -> String {
    STEPS.with(|steps| {
        steps
            .borrow_mut()
            .drain(..)
            .map(|(name, took)| format!("{name}={}", took.as_millis()))
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// What Windows shows on one monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The picture's file, if there is a picture.
    pub path: Option<PathBuf>,
    /// When the file was last written, so a picture replaced under the same
    /// name (Spotlight, a slideshow's cache) is read again.
    pub modified: Option<SystemTime>,
    pub fit: Fit,
    /// The colour around and behind the picture, as RGB.
    pub background: [u8; 3],
}

/// The wallpaper on the monitor with bounds `monitor` (physical pixels).
pub fn shown_on(monitor: Rect) -> windows::core::Result<Shown> {
    // SAFETY: creating the shell's documented wallpaper object; COM is
    // initialised on this thread by the caller.
    let wallpaper: IDesktopWallpaper = step("shell_object", || unsafe {
        CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
    })?;
    let id = step("screen_asked", || monitor_id(&wallpaper, monitor));
    let path = step("picture_asked", || {
        id.as_ref().and_then(|id| {
            // SAFETY: `id` is a NUL-terminated device path that outlives the call.
            let file = unsafe { wallpaper.GetWallpaper(&HSTRING::from(id.as_str())) }.ok()?;
            take_string(file)
        })
    });
    let path = path.filter(|p| !p.is_empty()).map(PathBuf::from);
    // SAFETY: a plain getter on a live object.
    let position = unsafe { wallpaper.GetPosition() }?;
    // SAFETY: as above.
    let colour = unsafe { wallpaper.GetBackgroundColor() }.map_or(0, |c| c.0);
    let fit = match position {
        DWPOS_CENTER => Fit::Center,
        DWPOS_TILE => Fit::Tile,
        DWPOS_STRETCH => Fit::Stretch,
        DWPOS_FIT => Fit::Fit,
        DWPOS_SPAN => Fit::Span,
        // Fill, and any fit a later Windows adds.
        _ => Fit::Fill,
    };
    let modified = step("file_dated", || {
        path.as_deref()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok())
    });
    // COLORREF is 0x00BBGGRR.
    let [red, green, blue, _] = colour.to_le_bytes();
    Ok(Shown {
        path,
        modified,
        fit,
        background: [red, green, blue],
    })
}

/// The shell's id for the monitor with these bounds: the exact match, else
/// the first one holding its centre.
fn monitor_id(wallpaper: &IDesktopWallpaper, monitor: Rect) -> Option<String> {
    // SAFETY: a plain getter on a live object.
    let count = unsafe { wallpaper.GetMonitorDevicePathCount() }.ok()?;
    let centre = (
        i32::midpoint(monitor.left, monitor.right),
        i32::midpoint(monitor.top, monitor.bottom),
    );
    let mut holding = None;
    for index in 0..count {
        // SAFETY: an index below the count the object gave.
        let Some(id) = unsafe { wallpaper.GetMonitorDevicePathAt(index) }
            .ok()
            .and_then(take_string)
        else {
            continue;
        };
        // SAFETY: `id` is a NUL-terminated device path that outlives the call.
        let Ok(rect) = (unsafe { wallpaper.GetMonitorRECT(&HSTRING::from(id.as_str())) }) else {
            continue;
        };
        let rect = from_win(rect);
        if rect == monitor {
            return Some(id);
        }
        let holds = (rect.left..rect.right).contains(&centre.0)
            && (rect.top..rect.bottom).contains(&centre.1);
        if holds && holding.is_none() {
            holding = Some(id);
        }
    }
    holding
}

/// Copies a string the shell allocated, and frees it.
fn take_string(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the shell returned a valid NUL-terminated string.
    let copy = unsafe { text.to_string() }.ok();
    // SAFETY: the string was allocated with CoTaskMemAlloc and is freed once.
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    copy
}

/// The bounding box of all monitors, where a spanned picture is drawn.
#[must_use]
pub fn desktop() -> Rect {
    // SAFETY: GetSystemMetrics takes a value and has no other effect.
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    // SAFETY: as above.
    let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    // SAFETY: as above.
    let width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    // SAFETY: as above.
    let height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    from_win(RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

/// A picture read small: top-down BGRA pixels, and the full size of the
/// file's picture (which the fit works from).
#[derive(Clone, Debug)]
pub struct Picture {
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub full_width: u32,
    pub full_height: u32,
}

/// Reads the picture in `path`, shrunk so its longer side is at most
/// `READ_SIDE`. WIC decodes it through the scaler, so the full-size picture
/// is never held as a whole.
pub fn read(path: &Path) -> windows::core::Result<Picture> {
    let decoded = Decoded::open(path)?;
    let (full_width, full_height) = (decoded.width, decoded.height);
    let (width, height) = shrunk(full_width, full_height);
    let whole = Rect {
        left: 0,
        top: 0,
        right: i32::try_from(width).unwrap_or(1),
        bottom: i32::try_from(height).unwrap_or(1),
    };
    let bgra = step("pixels_read", || decoded.part((width, height), whole))?;
    Ok(Picture {
        bgra,
        width,
        height,
        full_width,
        full_height,
    })
}

/// A picture file opened for decoding: its first frame and its size.
pub struct Decoded {
    factory: IWICImagingFactory,
    frame: IWICBitmapFrameDecode,
    pub width: u32,
    pub height: u32,
}

impl Decoded {
    /// Opens the picture in `path`. Nothing is decoded yet.
    pub fn open(path: &Path) -> windows::core::Result<Self> {
        // SAFETY: creating the documented WIC factory; COM is initialised.
        let factory: IWICImagingFactory = step("codecs_loaded", || unsafe {
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL)
        })?;
        let name = HSTRING::from(path.as_os_str());
        // SAFETY: `name` is a NUL-terminated path that outlives the call.
        let decoder = step("file_opened", || unsafe {
            factory.CreateDecoderFromFilename(
                PCWSTR(name.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        })?;
        // SAFETY: frame 0 exists in any picture WIC could open.
        let frame = step("frame_found", || unsafe { decoder.GetFrame(0) })?;
        let (mut width, mut height) = (0, 0);
        // SAFETY: both pointers are valid for writes of a u32.
        unsafe { frame.GetSize(&raw mut width, &raw mut height) }?;
        Ok(Self {
            factory,
            frame,
            width,
            height,
        })
    }

    /// The picture scaled to `size`, and of that only `part` (in the
    /// scaled picture's pixels), as top-down BGRA rows. Only that part is
    /// held.
    pub fn part(&self, size: (u32, u32), part: Rect) -> windows::core::Result<Vec<u8>> {
        let (width, height) = (size.0.max(1), size.1.max(1));
        // SAFETY: a fresh scaler from our factory, fed our live frame; the
        // sizes are at least 1.
        let scaler = unsafe { self.factory.CreateBitmapScaler() }?;
        // SAFETY: as above.
        unsafe { scaler.Initialize(&self.frame, width, height, WICBitmapInterpolationModeFant) }?;
        // SAFETY: a fresh converter from our factory.
        let converter = unsafe { self.factory.CreateFormatConverter() }?;
        let format = GUID_WICPixelFormat32bppBGRA;
        // SAFETY: the live scaler; `format` outlives the call, and no
        // palette is needed for a BGRA target.
        unsafe {
            converter.Initialize(
                &scaler,
                &raw const format,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
        }?;
        let rows = u32::try_from(part.height()).unwrap_or(0);
        let stride = u32::try_from(part.width()).unwrap_or(0) * 4;
        let mut bgra = vec![0; usize::try_from(stride * rows).unwrap_or_default()];
        let rect = WICRect {
            X: part.left,
            Y: part.top,
            Width: part.width(),
            Height: part.height(),
        };
        // SAFETY: the buffer holds exactly the part's rows of `stride`
        // bytes; WIC checks the part against the scaled size.
        unsafe { converter.CopyPixels(&raw const rect, stride, &mut bgra) }?;
        Ok(bgra)
    }
}

/// The read size: the longer side at most `READ_SIDE`, each side at least 1.
fn shrunk(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height).max(1);
    if long <= READ_SIDE {
        return (width.max(1), height.max(1));
    }
    let side = |s: u32| {
        u32::try_from(u64::from(s) * u64::from(READ_SIDE) / u64::from(long))
            .unwrap_or(1)
            .max(1)
    };
    (side(width), side(height))
}

/// Keeps the last picture read, so a new dock area or a settings broadcast
/// that changed nothing costs no decode.
#[derive(Default)]
pub struct Sampler {
    last: Option<(Shown, Option<Picture>)>,
    /// How many pictures were read: a new one counts.
    reads: u32,
}

impl Sampler {
    /// What [`Sampler::behind`] last read: what Windows shows, and its
    /// picture if there is one.
    #[must_use]
    pub fn last(&self) -> Option<(&Shown, Option<&Picture>)> {
        let (shown, picture) = self.last.as_ref()?;
        Some((shown, picture.as_ref()))
    }

    /// How many pictures it has read: the caller sees whether a look read
    /// a new one.
    #[must_use]
    pub fn reads(&self) -> u32 {
        self.reads
    }

    /// The colour behind `area` on `monitor` (both physical pixels), in
    /// linear light. None when the wallpaper can't be read.
    pub fn behind(&mut self, monitor: Rect, area: Rect) -> Option<Linear> {
        let asked = Instant::now();
        // Whatever an earlier read on this thread left (the finer read for
        // the texts over the wallpaper opens the picture too).
        let _ = steps_taken();
        let shown = shown_on(monitor);
        let told = asked.elapsed();
        let colour = self.colour(shown, monitor, area);
        let steps = steps_taken();
        // Until this answers the dock keeps the ink it had. Once it took ten
        // seconds, and nothing said whether Windows or the picture did
        // (KD-357). Since then one slow look was all picture (windows_ms=11
        // picture_ms=1090, run 51821602055); `steps` says which step of
        // either half it was, in milliseconds.
        if asked.elapsed() > SLOW {
            info!(
                windows_ms = told.as_millis(),
                picture_ms = asked.elapsed().saturating_sub(told).as_millis(),
                steps,
                "tone: slow to read the wallpaper"
            );
        }
        colour
    }

    /// The colour behind `area`, from what Windows said it shows.
    fn colour(
        &mut self,
        shown: windows::core::Result<Shown>,
        monitor: Rect,
        area: Rect,
    ) -> Option<Linear> {
        let shown = shown
            .inspect_err(|err| debug!(%err, "tone: the wallpaper setting could not be read"))
            .ok()?;
        if self.last.as_ref().is_none_or(|(last, _)| *last != shown) {
            let began = Instant::now();
            let picture = match &shown.path {
                None => None,
                Some(path) => match read(path) {
                    Ok(picture) => Some(picture),
                    Err(err) => {
                        // Never the path: a file's name says what the user has.
                        debug!(%err, "tone: the wallpaper picture could not be read");
                        self.last = None;
                        return None;
                    }
                },
            };
            if let Some(picture) = &picture {
                info!(
                    reader = "small",
                    ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
                    width = picture.full_width,
                    height = picture.full_height,
                    read_width = picture.width,
                    read_height = picture.height,
                    "tone: the wallpaper picture was read"
                );
            }
            self.reads = self.reads.wrapping_add(1);
            debug!(fit = ?shown.fit, picture = shown.path.is_some(), "tone: wallpaper read");
            self.last = Some((shown, picture));
        }
        let (shown, picture) = self.last.as_ref()?;
        let Some(picture) = picture else {
            return Some(with_background(None, shown.background, 1.0));
        };
        let placement = Placement {
            width: picture.full_width,
            height: picture.full_height,
            fit: shown.fit,
            monitor,
            desktop: desktop(),
        };
        let covered = coverage(&placement, area);
        let colour = covered
            .picture
            .and_then(|part| average(&picture.bgra, picture.width, picture.height, part));
        Some(with_background(
            colour,
            shown.background,
            covered.background,
        ))
    }
}
