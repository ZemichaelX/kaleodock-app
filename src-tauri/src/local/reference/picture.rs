//! Reads a picture with Windows' own readers, the way up it was taken.

use std::path::Path;

use tracing::debug;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICBitmapFrameDecode,
    IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapInterpolationModeFant,
    WICBitmapTransformFlipHorizontal, WICBitmapTransformFlipVertical, WICBitmapTransformOptions,
    WICBitmapTransformRotate0, WICBitmapTransformRotate90, WICBitmapTransformRotate180,
    WICBitmapTransformRotate270, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use super::fitted;
use crate::local::cover;

/// The longest side kept in memory while it is on the screen: 14 MB for a
/// photo.
const LONGEST: i32 = 2_200;

/// A picture in memory, premultiplied, as a layered window wants it.
pub struct Picture {
    factory: IWICImagingFactory,
    source: IWICBitmap,
    pub width: i32,
    pub height: i32,
}

fn factory() -> Result<IWICImagingFactory> {
    // SAFETY: plain creation on a thread with COM.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn frame(factory: &IWICImagingFactory, path: &Path) -> Result<IWICBitmapFrameDecode> {
    // SAFETY: a string that outlives the call; the file is only read.
    let decoder = unsafe {
        factory.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )
    }?;
    // SAFETY: the first frame of a live decoder.
    unsafe { decoder.GetFrame(0) }
}

fn measured(source: &IWICBitmapSource) -> Result<(i32, i32)> {
    let (mut width, mut height) = (0, 0);
    // SAFETY: locals to fill.
    unsafe { source.GetSize(&raw mut width, &raw mut height) }?;
    let side = |length: u32| i32::try_from(length).unwrap_or(i32::MAX);
    Ok((side(width), side(height)))
}

/// How a camera held on its side says so (EXIF): 1 to 8, 1 is upright.
fn turned(frame: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    // SAFETY: a live frame. Many kinds have no such words.
    let Ok(words) = (unsafe { frame.GetMetadataQueryReader() }) else {
        return WICBitmapTransformRotate0;
    };
    let places: [PCWSTR; 2] = [w!("/app1/ifd/{ushort=274}"), w!("/ifd/{ushort=274}")];
    let way = places.into_iter().find_map(|place| {
        let mut value = PROPVARIANT::default();
        // SAFETY: a static string and a local to fill.
        unsafe { words.GetMetadataByName(place, &raw mut value) }.ok()?;
        u16::try_from(&value).ok()
    });
    let flip = |turn: WICBitmapTransformOptions, over: WICBitmapTransformOptions| {
        WICBitmapTransformOptions(turn.0 | over.0)
    };
    match way {
        Some(2) => WICBitmapTransformFlipHorizontal,
        Some(3) => WICBitmapTransformRotate180,
        Some(4) => WICBitmapTransformFlipVertical,
        Some(5) => flip(WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal),
        Some(6) => WICBitmapTransformRotate90,
        Some(7) => flip(
            WICBitmapTransformRotate270,
            WICBitmapTransformFlipHorizontal,
        ),
        Some(8) => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

fn scaled(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
    to: (i32, i32),
) -> Result<IWICBitmapSource> {
    let side = |length: i32| u32::try_from(length.max(1)).unwrap_or(1);
    // SAFETY: a plain call on a live factory.
    let scaler = unsafe { factory.CreateBitmapScaler() }?;
    // SAFETY: a live source, which the scaler holds.
    unsafe {
        scaler.Initialize(
            source,
            side(to.0),
            side(to.1),
            WICBitmapInterpolationModeFant,
        )
    }?;
    scaler.cast()
}

/// Whether Windows can read it, and how large it is.
pub fn size(path: &Path) -> Result<(i32, i32)> {
    let factory = factory()?;
    measured(&frame(&factory, path)?.cast()?)
}

fn upright(factory: &IWICImagingFactory, path: &Path, longest: (i32, i32)) -> Result<IWICBitmap> {
    let frame = frame(factory, path)?;
    let source: IWICBitmapSource = frame.cast()?;
    let own = measured(&source)?;
    let small = scaled(factory, &source, fitted(own, longest))?;
    // SAFETY: a static format and a live source.
    let plain = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &small) }?;
    // In memory first: turning reads it across, line by line from the file
    // that would take minutes.
    // SAFETY: a live source, read here once.
    let kept = unsafe { factory.CreateBitmapFromSource(&plain, WICBitmapCacheOnLoad) }?;
    let turn = turned(&frame);
    if turn == WICBitmapTransformRotate0 {
        return Ok(kept);
    }
    // SAFETY: a plain call on a live factory.
    let turner = unsafe { factory.CreateBitmapFlipRotator() }?;
    // SAFETY: a live source, which it holds.
    unsafe { turner.Initialize(&kept, turn) }?;
    // SAFETY: as above.
    unsafe { factory.CreateBitmapFromSource(&turner, WICBitmapCacheOnLoad) }
}

impl Picture {
    pub fn read(path: &Path) -> Result<Self> {
        let factory = factory()?;
        let source = upright(&factory, path, (LONGEST, LONGEST))?;
        let (width, height) = measured(&source.cast()?)?;
        Ok(Self {
            factory,
            source,
            width,
            height,
        })
    }

    /// Its pixels at another size, into `out`: four bytes each, line by line
    /// from the top.
    pub fn at(&self, width: i32, height: i32, out: &mut [u8]) -> Result<()> {
        let small = scaled(&self.factory, &self.source.cast()?, (width, height))?;
        // SAFETY: a static format and a live source. The scaler may answer
        // in a format of its own.
        let plain = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &small) }?;
        let line = u32::try_from(width.max(1)).unwrap_or(1) * 4;
        // SAFETY: all of it, into a buffer whose length goes with it: Windows
        // refuses one that is too short.
        unsafe { plain.CopyPixels(std::ptr::null(), line, out) }
    }
}

/// A small copy as a `data:` URL, its longer side `side`.
pub fn small(path: &Path, side: u32) -> Option<String> {
    let read = || -> Result<String> {
        let factory = factory()?;
        let side = i32::try_from(side).unwrap_or(400);
        cover::png_url(&factory, &upright(&factory, path, (side, side))?.cast()?)
    };
    read()
        .inspect_err(|err| debug!(%err, "reference image: no small copy"))
        .ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;
    use crate::local::com::Com;

    /// A red picture, four pixels wide and two high.
    fn red() -> Vec<u8> {
        let mut file = Vec::from(*b"BM");
        for word in [78u32, 0, 54, 40, 4, 2] {
            file.extend(word.to_le_bytes());
        }
        file.extend([1, 0, 24, 0]);
        file.extend([0; 24]);
        file.extend([0u8, 0, 255].repeat(8));
        file
    }

    #[test]
    fn a_picture_is_read_and_made_smaller() {
        let _com = Com::enter();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("red.bmp");
        std::fs::write(&path, red()).unwrap();
        assert_eq!(size(&path).unwrap(), (4, 2));
        let picture = Picture::read(&path).unwrap();
        assert_eq!((picture.width, picture.height), (4, 2));
        let mut pixels = [0; 8];
        picture.at(2, 1, &mut pixels).unwrap();
        assert_eq!(pixels, [0, 0, 255, 255, 0, 0, 255, 255]);
        assert!(
            small(&path, 100)
                .unwrap()
                .starts_with("data:image/png;base64,")
        );

        std::fs::write(&path, b"no picture").unwrap();
        assert!(size(&path).is_err());
        assert!(small(&path, 100).is_none());
    }
}
