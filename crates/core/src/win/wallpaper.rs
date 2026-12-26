//! What Windows shows as the wallpaper on a monitor, read small enough to
//! average, or in part at the size it is drawn (Peek paints it when DWM
//! won't draw the desktop). The caller's thread must have COM initialised.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{E_POINTER, GENERIC_READ, GENERIC_WRITE, RECT};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameDecode, IWICBitmapFrameEncode, IWICColorContext,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapInterpolationModeFant, WICBitmapInterpolationModeHighQualityCubic,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICJpegYCrCbSubsampling444,
    WICRect,
};
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    DWPOS_CENTER, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper,
    IDesktopWallpaper,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use tracing::{debug, info, warn};

use super::monitor::{self, from_win};
use crate::appbar::Rect;
use crate::glass::fine_size;
use crate::tone::{Fit, Linear, Placement, average, coverage, with_background};
use crate::wallpapers::copies::{Shrink, Size};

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

/// The picture as the texts over it are judged (`crate::glass::fine_size`):
/// top-down BGRA, held only until the desk is made from it.
#[derive(Clone, Debug)]
pub struct Fine {
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Where a picture will be drawn, for its [`Fine`] copy: the monitor, the
/// fit and the monitor's scale, as the glass judges the texts over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FineFor {
    pub monitor: Rect,
    pub fit: Fit,
    pub scale: f64,
}

impl FineFor {
    /// On `monitor`, at its scale where it is the main one and 1 elsewhere,
    /// as the glass has it.
    #[must_use]
    pub fn on(monitor: Rect, fit: Fit) -> Self {
        let scale = monitor::primary_monitor()
            .filter(|(primary, _)| *primary == monitor)
            .map_or(1.0, |(_, scale)| scale);
        Self {
            monitor,
            fit,
            scale,
        }
    }

    /// The fine copy's size for a picture of `width` by `height`.
    #[must_use]
    pub fn size(&self, width: u32, height: u32) -> (u32, u32) {
        fine_size(
            &Placement {
                width,
                height,
                fit: self.fit,
                monitor: self.monitor,
                desktop: desktop(),
            },
            self.scale,
        )
    }
}

/// Reads the picture in `path`, shrunk so its longer side is at most
/// `READ_SIDE`. WIC decodes it through the scaler, so the full-size picture
/// is never held as a whole.
pub fn read(path: &Path) -> windows::core::Result<Picture> {
    read_once(path, None).map(|(picture, _)| picture)
}

/// Reads the picture in `path` once: small, and with `fine` its fine copy
/// too, the small one made from it. The file is opened and decoded once
/// (KD-422: twice took a 5120 by 2880 picture's ink a second longer).
pub fn read_once(
    path: &Path,
    fine: Option<FineFor>,
) -> windows::core::Result<(Picture, Option<Fine>)> {
    let decoded = Decoded::open(path)?;
    let (full_width, full_height) = (decoded.width, decoded.height);
    let (width, height) = shrunk(full_width, full_height);
    let picture = |bgra| Picture {
        bgra,
        width,
        height,
        full_width,
        full_height,
    };
    // A fine copy smaller than the small one (a tiny picture) is no source
    // for it.
    let fine_size = fine
        .map(|fine| fine.size(full_width, full_height))
        .filter(|size| size.0 >= width && size.1 >= height);
    if let Some(size) = fine_size {
        let bgra = step("pixels_read", || decoded.part(size, whole(size)))?;
        let small = box_shrink(&bgra, size, (width, height));
        let fine = Fine {
            bgra,
            width: size.0,
            height: size.1,
        };
        return Ok((picture(small), Some(fine)));
    }
    let bgra = step("pixels_read", || {
        decoded.part((width, height), whole((width, height)))
    })?;
    Ok((picture(bgra), None))
}

fn whole(size: (u32, u32)) -> Rect {
    Rect {
        left: 0,
        top: 0,
        right: i32::try_from(size.0).unwrap_or(1),
        bottom: i32::try_from(size.1).unwrap_or(1),
    }
}

/// Top-down BGRA pixels of `from` made `to`, each one the average of the
/// ones it covers. `to` is no larger than `from` on either side.
fn box_shrink(bgra: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let at = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
    let (from_w, from_h) = (u64::from(from.0.max(1)), u64::from(from.1.max(1)));
    let (to_w, to_h) = (u64::from(to.0.max(1)), u64::from(to.1.max(1)));
    // The first source column or row of each target one, and one past
    // the last.
    let span = |i: u64, from: u64, to: u64| {
        let first = i * from / to;
        let end = ((i + 1) * from / to).max(first + 1).min(from);
        (first, end)
    };
    let mut out = Vec::with_capacity(at(to.0) * at(to.1) * 4);
    for y in 0..to_h {
        let (top, bottom) = span(y, from_h, to_h);
        for x in 0..to_w {
            let (left, right) = span(x, from_w, to_w);
            let mut sum = [0u64; 4];
            for row in top..bottom {
                let start = usize::try_from((row * from_w + left) * 4).unwrap_or(usize::MAX);
                let end = usize::try_from((row * from_w + right) * 4).unwrap_or(usize::MAX);
                for pixel in bgra.get(start..end).unwrap_or_default().chunks_exact(4) {
                    for (total, byte) in sum.iter_mut().zip(pixel) {
                        *total += u64::from(*byte);
                    }
                }
            }
            let count = ((bottom - top) * (right - left)).max(1);
            out.extend(sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX)));
        }
    }
    out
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

/// Windows' codecs, for the copies in the size of the screens
/// (`crate::wallpapers::copies`). The caller's thread has COM initialised.
#[derive(Debug, Clone, Copy)]
pub struct Codecs;

impl Shrink for Codecs {
    fn size(&mut self, from: &Path) -> std::io::Result<Size> {
        let picture = Decoded::open(from)?;
        Ok((picture.width, picture.height))
    }

    fn shrink(&mut self, from: &Path, to: &Path, size: Size) -> std::io::Result<()> {
        Ok(Decoded::open(from)?.save(to, size)?)
    }
}

/// A copy's quality as a JPEG. Windows makes its own of it once more.
const COPY_QUALITY: f32 = 0.96;

impl Decoded {
    /// Writes the picture as a JPEG of `size`, line by line: neither one is
    /// held as a whole. Its colour profile goes with it, so it looks the same.
    fn save(&self, to: &Path, size: Size) -> windows::core::Result<()> {
        // SAFETY: a fresh scaler from our factory, fed our live frame.
        let scaler = unsafe { self.factory.CreateBitmapScaler() }?;
        // SAFETY: as above.
        unsafe {
            scaler.Initialize(
                &self.frame,
                size.0.max(1),
                size.1.max(1),
                WICBitmapInterpolationModeHighQualityCubic,
            )
        }?;
        let name = HSTRING::from(to.as_os_str());
        // SAFETY: a fresh stream from our factory.
        let file = unsafe { self.factory.CreateStream() }?;
        // SAFETY: `name` is a NUL-terminated path that outlives the call.
        unsafe { file.InitializeFromFilename(PCWSTR(name.as_ptr()), GENERIC_WRITE.0) }?;
        let jpeg = GUID_ContainerFormatJpeg;
        // SAFETY: `jpeg` outlives the call, and no vendor is asked for.
        let encoder = unsafe {
            self.factory
                .CreateEncoder(&raw const jpeg, std::ptr::null())
        }?;
        // SAFETY: the live stream, which the encoder keeps for itself.
        unsafe { encoder.Initialize(&file, WICBitmapEncoderNoCache) }?;
        let (mut frame, mut options) = (None, None);
        // SAFETY: both point at locals that outlive the call.
        unsafe { encoder.CreateNewFrame(&raw mut frame, &raw mut options) }?;
        let frame = frame.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
        if let Some(options) = &options {
            set(options, w!("ImageQuality"), &VARIANT::from(COPY_QUALITY))?;
            // Every pixel keeps its own colour: thin edges stay sharp.
            let whole = u8::try_from(WICJpegYCrCbSubsampling444.0).unwrap_or_default();
            set(options, w!("JpegYCrCbSubsampling"), &VARIANT::from(whole))?;
        }
        // SAFETY: a live frame, and the options that came with it.
        unsafe { frame.Initialize(options.as_ref()) }?;
        // SAFETY: a plain setter on the live frame.
        unsafe { frame.SetSize(size.0.max(1), size.1.max(1)) }?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        // SAFETY: points at a local that outlives the call.
        unsafe { frame.SetPixelFormat(&raw mut format) }?;
        self.give_profiles(&frame);
        // SAFETY: the live scaler; no rectangle means all of it. The frame
        // converts what isn't in its format.
        unsafe { frame.WriteSource(&scaler, std::ptr::null()) }?;
        // SAFETY: everything the frame needs was given above.
        unsafe { frame.Commit() }?;
        // SAFETY: its one frame is committed.
        unsafe { encoder.Commit() }
    }

    /// Gives `to` the picture's colour profiles. One without has none to
    /// give, and one that can't be read is left out.
    fn give_profiles(&self, to: &IWICBitmapFrameEncode) {
        let mut count = 0;
        // SAFETY: no array asks for the count alone.
        let asked = unsafe { self.frame.GetColorContexts(&mut [], &raw mut count) };
        if asked.is_err() || count == 0 {
            return;
        }
        let mut profiles: Vec<Option<IWICColorContext>> = (0..count)
            // SAFETY: a fresh one from our factory.
            .map(|_| unsafe { self.factory.CreateColorContext() }.ok())
            .collect();
        if profiles.iter().any(Option::is_none) {
            return;
        }
        // SAFETY: as many live ones as the picture said it has.
        let got = unsafe { self.frame.GetColorContexts(&mut profiles, &raw mut count) };
        // SAFETY: the same, filled by the call above.
        let given = got.and_then(|()| unsafe { to.SetColorContexts(&profiles) });
        if let Err(err) = given {
            debug!(%err, "wallpaper: a copy without the picture's colour profile");
        }
    }
}

/// Sets one of an encoder's options.
fn set(options: &IPropertyBag2, name: PCWSTR, value: &VARIANT) -> windows::core::Result<()> {
    let option = PROPBAG2 {
        pstrName: PWSTR(name.as_ptr().cast_mut()),
        ..Default::default()
    };
    // SAFETY: one name, a static that Windows only reads, and its value.
    unsafe { options.Write(1, &raw const option, value) }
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

/// A picture Kaleo is giving Windows, read while Windows puts it up.
struct Ahead {
    path: PathBuf,
    fine: Option<FineFor>,
    further: Further,
    /// The read once it is done, with the file's date as it was read.
    read: Option<Result<Read, ()>>,
}

/// What was read ahead, for whoever works more out of it on that thread.
#[derive(Debug)]
pub struct ReadAhead<'a> {
    pub path: &'a Path,
    pub modified: Option<SystemTime>,
    pub picture: &'a Picture,
    /// Its fine copy, and what that was made for.
    pub fine: Option<(&'a Fine, FineFor)>,
}

/// Who works more out of what was read ahead.
#[derive(Clone, Copy, Debug)]
pub struct Further {
    /// On the thread that read it, before the ink has it.
    pub then: fn(&ReadAhead<'_>),
    /// The change is over: what is still kept of it was not used.
    pub over: fn(),
}

struct Read {
    picture: Picture,
    fine: Option<Fine>,
    modified: Option<SystemTime>,
}

static AHEAD: Mutex<Option<Ahead>> = Mutex::new(None);
static AHEAD_DONE: Condvar = Condvar::new();
static AHEAD_ASKED: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// How long the tone thread waits for a read ahead that is under way: it is
/// mostly done by the time Windows names the picture.
const AHEAD_WAIT: Duration = Duration::from_secs(3);
/// How long a read ahead is kept for Windows to name its picture. Past it,
/// Windows refused it or put up another: it is let go, so the picture is
/// not held in memory.
const AHEAD_KEEP: Duration = Duration::from_secs(10);

fn ahead() -> std::sync::MutexGuard<'static, Option<Ahead>> {
    AHEAD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Kaleo is about to give Windows the picture in `path` (a Scene's, the
/// one picked for the desktop): it is read now, on a thread of its own, so
/// the ink is worked out from it the moment Windows names it, and the file
/// is not read again then (KD-422). The ink still changes only once
/// Windows names the picture. A later call takes its place; only the newest
/// is read. Returns at once.
pub fn read_ahead(path: &Path, fine: Option<FineFor>, further: Further) {
    *ahead() = Some(Ahead {
        path: path.to_owned(),
        fine,
        further,
        read: None,
    });
    let mut asked = AHEAD_ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    if asked.is_none() {
        let (to, from) = mpsc::channel::<()>();
        let started = std::thread::Builder::new()
            .name("wallpaper-ahead".into())
            .spawn(move || {
                // SAFETY: this thread's first COM call; it stays
                // initialised for the thread's life.
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                read_ahead_thread(&from);
            });
        match started {
            Ok(_) => *asked = Some(to),
            Err(err) => {
                warn!(%err, "wallpaper: no thread to read ahead; read when it is up");
                *ahead() = None;
                return;
            }
        }
    }
    if let Some(to) = asked.as_ref() {
        let _ = to.send(());
    }
}

/// Waits for asks: reads the newest, then keeps it at most `AHEAD_KEEP`.
fn read_ahead_thread(asks: &mpsc::Receiver<()>) {
    let mut keeping = false;
    let mut over: Option<fn()> = None;
    loop {
        let asked = if keeping {
            asks.recv_timeout(AHEAD_KEEP)
        } else {
            asks.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match asked {
            Ok(()) => {
                // Several asks at once: the slot has the newest.
                while asks.try_recv().is_ok() {}
                over = read_the_one_ahead().or(over);
                keeping = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                let mut slot = ahead();
                if slot.as_ref().is_some_and(|ahead| ahead.read.is_some()) {
                    debug!("wallpaper: a read ahead was not used, let go");
                    *slot = None;
                }
                drop(slot);
                // What was worked out from it goes too, also when only the
                // read was used (KD-444).
                if let Some(over) = over.take() {
                    over();
                }
                keeping = false;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Reads it, and says how to let go of what was worked out from it.
fn read_the_one_ahead() -> Option<fn()> {
    let (path, fine, further) = ahead()
        .as_ref()
        .filter(|ahead| ahead.read.is_none())
        .map(|ahead| (ahead.path.clone(), ahead.fine, ahead.further))?;
    let began = Instant::now();
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let read = read_once(&path, fine)
        .map(|(picture, fine)| Read {
            picture,
            fine,
            modified,
        })
        .map_err(|err| debug!(%err, "wallpaper: the picture could not be read ahead"));
    if let Ok(read) = &read {
        (further.then)(&ReadAhead {
            path: &path,
            modified,
            picture: &read.picture,
            fine: read.fine.as_ref().zip(fine),
        });
    }
    debug!(
        ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        fine = read.as_ref().is_ok_and(|read| read.fine.is_some()),
        "wallpaper: read ahead"
    );
    let mut slot = ahead();
    // Another pick came meanwhile: this one is not kept.
    if let Some(now) = slot.as_mut()
        && now.path == path
        && now.read.is_none()
    {
        now.read = Some(read);
        AHEAD_DONE.notify_all();
    }
    Some(further.over)
}

/// The read ahead of the picture Windows shows, where it is the same file
/// as it was read: waited for while it is under way. Taken, so it is held
/// once. A fine copy made for another fit or screen is left out.
fn take_ahead(shown: &Shown, fine: Option<FineFor>) -> Option<(Picture, Option<Fine>)> {
    let path = shown.path.as_deref()?;
    let slot = ahead();
    let (mut slot, _) = AHEAD_DONE
        .wait_timeout_while(slot, AHEAD_WAIT, |slot| {
            slot.as_ref()
                .is_some_and(|ahead| ahead.path == path && ahead.read.is_none())
        })
        .unwrap_or_else(PoisonError::into_inner);
    if slot.as_ref().is_none_or(|ahead| ahead.path != path) {
        return None;
    }
    let ahead = slot.take()?;
    // Under way still (past the wait) or failed: read here as always.
    let read = ahead.read?.ok()?;
    if read.modified != shown.modified {
        return None;
    }
    let made = read.fine.filter(|_| ahead.fine == fine);
    Some((read.picture, made))
}

/// Keeps the last picture read, so a new dock area or a settings broadcast
/// that changed nothing costs no decode.
#[derive(Default)]
pub struct Sampler {
    last: Option<(Shown, Option<Picture>)>,
    /// How many pictures were read: a new one counts.
    reads: u32,
    /// Read the fine copy with the small one, in the same read: the glass
    /// judges texts over the picture (Clear, Prism).
    pub fine: bool,
    /// The fine copy of the last read, until the glass takes it.
    fine_copy: RefCell<Option<Fine>>,
}

impl Sampler {
    /// What [`Sampler::behind`] last read: what Windows shows, and its
    /// picture if there is one.
    #[must_use]
    pub fn last(&self) -> Option<(&Shown, Option<&Picture>)> {
        let (shown, picture) = self.last.as_ref()?;
        Some((shown, picture.as_ref()))
    }

    /// The fine copy read with the last picture, once: the caller holds it
    /// only while it makes the desk from it.
    pub fn take_fine(&self) -> Option<Fine> {
        self.fine_copy.borrow_mut().take()
    }

    /// Lets go of a fine copy nobody took.
    pub fn forget_fine(&self) {
        self.fine_copy.borrow_mut().take();
    }

    /// How many pictures it has read: the caller sees whether a look read
    /// a new one.
    #[must_use]
    pub fn reads(&self) -> u32 {
        self.reads
    }

    /// Whether Windows shows something else on `monitor` than what was last
    /// read. Reads no picture. `false` where Windows doesn't say.
    ///
    /// A picture whose file is gone stays on the screen, but Windows names
    /// it no longer, as if there were a colour alone: that is no other one.
    #[must_use]
    pub fn is_other(&self, monitor: Rect) -> bool {
        let shown = shown_on(monitor);
        let _ = steps_taken();
        let (Ok(shown), Some((last, _))) = (shown, self.last.as_ref()) else {
            return self.last.is_none();
        };
        let gone = |path: &Option<PathBuf>| path.as_deref().is_some_and(|path| !path.exists());
        *last != shown && !gone(&shown.path) && !(shown.path.is_none() && gone(&last.path))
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
            let fine = self.fine.then(|| FineFor::on(monitor, shown.fit));
            self.forget_fine();
            // Kaleo's own picture was read while Windows put it up.
            let ahead = take_ahead(&shown, fine);
            let ahead_used = ahead.is_some();
            let read = |path: &Path| match ahead {
                Some(read) => Ok(read),
                None => read_once(path, fine),
            };
            let picture = match &shown.path {
                None => None,
                Some(path) => match read(path) {
                    Ok((picture, fine)) => {
                        *self.fine_copy.borrow_mut() = fine;
                        Some(picture)
                    }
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
                    reader = if ahead_used { "ahead" } else { "once" },
                    fine = self.fine_copy.borrow().is_some(),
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

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    /// Windows' own codecs: the copy has the size it was asked for and the
    /// picture's colours, in every corner and in the middle.
    #[test]
    fn a_copy_is_the_same_picture_in_another_size() {
        // SAFETY: this thread's first COM call.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/wallpapers/test/chill-01-test-1-1920x1080.jpg");
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("copy.jpg");
        assert_eq!(Codecs.size(&from).unwrap(), (1920, 1080));
        Codecs.shrink(&from, &to, (1366, 769)).unwrap();
        assert_eq!(Codecs.size(&to).unwrap(), (1366, 769));
        let small = |path: &Path| {
            let picture = Decoded::open(path).unwrap();
            picture.part((16, 9), whole((16, 9))).unwrap()
        };
        let (before, after) = (small(&from), small(&to));
        assert_eq!(before.len(), after.len());
        for (at, (one, other)) in before.iter().zip(&after).enumerate() {
            assert!(one.abs_diff(*other) <= 4, "byte {at}: {one} and {other}");
        }
        // Over an earlier one, and never a picture of what is none.
        Codecs.shrink(&from, &to, (640, 360)).unwrap();
        assert_eq!(Codecs.size(&to).unwrap(), (640, 360));
        std::fs::write(&to, "no picture").unwrap();
        Codecs.size(&to).unwrap_err();
    }

    fn flat(width: u32, height: u32, pixel: [u8; 4]) -> Vec<u8> {
        (0..width * height).flat_map(|_| pixel).collect()
    }

    #[test]
    fn a_flat_picture_shrinks_to_the_same_colour() {
        let from = flat(40, 30, [10, 120, 230, 255]);
        let small = box_shrink(&from, (40, 30), (7, 5));
        assert_eq!(small.len(), 7 * 5 * 4);
        assert!(small.chunks_exact(4).all(|p| p == [10, 120, 230, 255]));
    }

    #[test]
    fn each_small_pixel_is_the_average_of_the_ones_it_covers() {
        // Left half dark, right half light: two pixels, one of each.
        let mut from = Vec::new();
        for _ in 0..4 {
            from.extend(flat(4, 1, [0, 0, 0, 255]));
            from.extend(flat(4, 1, [200, 100, 50, 255]));
        }
        let small = box_shrink(&from, (8, 4), (2, 1));
        assert_eq!(small, vec![0, 0, 0, 255, 200, 100, 50, 255]);
        // An odd split: every source pixel counts once.
        let small = box_shrink(&from, (8, 4), (3, 1));
        assert_eq!(small.len(), 12);
        assert_eq!(&small[..4], &[0, 0, 0, 255]);
        assert_eq!(&small[8..], &[200, 100, 50, 255]);
    }

    #[test]
    fn the_same_size_is_the_same_picture() {
        let from: Vec<u8> = (0..6 * 4 * 4)
            .map(|n| u8::try_from(n % 251).unwrap_or(0))
            .collect();
        assert_eq!(box_shrink(&from, (6, 4), (6, 4)), from);
    }
}
