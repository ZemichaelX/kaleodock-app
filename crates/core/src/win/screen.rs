//! What the screen shows in a rectangle, read once with GDI, so a popup can
//! pick its tone from what is behind it (`tone::pick_patch`).
//!
//! The pixels are read into a bitmap that lives only for this call:
//! averaged into a few cells and freed at once. Nothing is kept, logged or
//! sent anywhere. Reading the screen needs no rights beyond the user's own;
//! a window that hides from capture reads as black, which only makes the
//! popup more careful (the patch looks mixed). No CAPTUREBLT: it makes the
//! pointer flicker, and the composited screen already holds what shows.

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject,
};

use crate::appbar::Rect;
use crate::tone::{Linear, cells};

/// The screen in `rect` averaged over square cells of `cell` pixels, in
/// linear light. Empty if it could not be read.
#[must_use]
pub fn cells_in(rect: Rect, cell: u32) -> Vec<Linear> {
    let (Ok(width), Ok(height)) = (u32::try_from(rect.width()), u32::try_from(rect.height()))
    else {
        return Vec::new();
    };
    if width == 0 || height == 0 {
        return Vec::new();
    }
    match read(rect, width, height) {
        Some(pixels) => cells(&pixels, width, height, cell),
        None => Vec::new(),
    }
}

/// The screen in `rect` as it is, pixel by pixel: top-down BGRA with its
/// width and height. `None` if it could not be read. For a place nothing of
/// the reader's own is on: a dock that lies over windows reads what is
/// behind it while its glass is away (KD-404).
#[must_use]
pub fn pixels_in(rect: Rect) -> Option<(Vec<u8>, u32, u32)> {
    let width = u32::try_from(rect.width())
        .ok()
        .filter(|width| *width > 0)?;
    let height = u32::try_from(rect.height())
        .ok()
        .filter(|height| *height > 0)?;
    Some((read(rect, width, height)?, width, height))
}

/// Top-down BGRA pixels of the screen in `rect`.
fn read(rect: Rect, width: u32, height: u32) -> Option<Vec<u8>> {
    let len = usize::try_from(u64::from(width) * u64::from(height) * 4).ok()?;
    let target = Target::new(rect.width(), rect.height())?;
    // SAFETY: no arguments; the DC of the whole screen, released below.
    let screen = unsafe { GetDC(None) };
    if screen.is_invalid() {
        return None;
    }
    // SAFETY: both DCs are live; the copy stays inside our bitmap's size.
    let copied = unsafe {
        BitBlt(
            target.dc,
            0,
            0,
            rect.width(),
            rect.height(),
            Some(screen),
            rect.left,
            rect.top,
            SRCCOPY,
        )
    };
    // SAFETY: the screen DC got above, released once.
    unsafe { ReleaseDC(None, screen) };
    copied.ok()?;
    let mut pixels = vec![0_u8; len];
    // SAFETY: the DIB holds width * height 32-bit pixels, exactly `len`
    // bytes, and GDI has finished writing them (BitBlt returned).
    unsafe { std::ptr::copy_nonoverlapping(target.bits.cast::<u8>(), pixels.as_mut_ptr(), len) };
    Some(pixels)
}

/// A memory DC holding a top-down 32-bit DIB; freed on drop.
struct Target {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut core::ffi::c_void,
}

impl Target {
    fn new(width: i32, height: i32) -> Option<Self> {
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
        // SAFETY: no arguments; a DC compatible with the screen.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return None;
        }
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` describes the bitmap; `bits` receives its pixels.
        let made = unsafe {
            CreateDIBSection(
                Some(dc),
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        };
        let Ok(bitmap) = made else {
            // SAFETY: the DC was created above and holds nothing of ours.
            let _ = unsafe { DeleteDC(dc) };
            return None;
        };
        if bits.is_null() {
            // SAFETY: our bitmap, not selected anywhere; freed once.
            let _ = unsafe { DeleteObject(bitmap.into()) };
            // SAFETY: our DC, freed once.
            let _ = unsafe { DeleteDC(dc) };
            return None;
        }
        // SAFETY: selecting our new bitmap into our new DC.
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Some(Self {
            dc,
            bitmap,
            previous,
            bits,
        })
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        // SAFETY: puts the DC's original object back before freeing ours.
        unsafe { SelectObject(self.dc, self.previous) };
        // SAFETY: the bitmap is no longer selected; freed once.
        let _ = unsafe { DeleteObject(self.bitmap.into()) };
        // SAFETY: our DC, freed once.
        let _ = unsafe { DeleteDC(self.dc) };
    }
}
