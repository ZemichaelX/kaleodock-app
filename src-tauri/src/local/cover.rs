//! A small copy of an album cover, for a list that keeps several: apps
//! send covers of up to a few megabytes.
#![cfg(windows)]

use std::path::Path;

use tracing::debug;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA, IWICBitmapDecoder, IWICBitmapSource,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, GUID, HSTRING, Interface, Result};

use super::com::Com;
use crate::apps::base64;

/// The shorter side: the largest cover in the list is 64 wide, at 200%.
const SIDE: u32 = 128;
/// One this short stays as it is.
const SHORT: usize = 12_000;

/// The cover at `SIDE`, both `data:` URLs; none for a picture Windows
/// can't read.
pub fn small(url: &str) -> Option<String> {
    if url.len() <= SHORT {
        return Some(url.to_owned());
    }
    let (_, text) = url.split_once(";base64,")?;
    let _com = Com::enter();
    shrink(&bytes(text)?)
        .inspect_err(|err| debug!(%err, "cover: not made smaller"))
        .ok()
        .map(|jpeg| format!("data:image/jpeg;base64,{}", base64(&jpeg)))
}

/// Base64's bytes.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for letter in text.bytes().take_while(|letter| *letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((held >> bits) & 0xFF).ok()?);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// A picture file at `side`, as a `data:` URL, and its real size. For a
/// thread with COM.
pub fn of_file(path: &Path, side: u32) -> Option<(String, u32, u32)> {
    let read = || -> Result<_> {
        let factory = factory()?;
        // SAFETY: a string that outlives the call; only read.
        let decoder = unsafe {
            factory.CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        }?;
        scale(&factory, &decoder, side)
    };
    read()
        .inspect_err(|err| debug!(%err, "cover: a file wasn't read"))
        .ok()
        .map(|(jpeg, wide, high)| {
            let text = base64(&jpeg);
            (format!("data:image/jpeg;base64,{text}"), wide, high)
        })
}

fn factory() -> Result<IWICImagingFactory> {
    // SAFETY: plain creation on a thread with COM.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn shrink(picture: &[u8]) -> Result<Vec<u8>> {
    let factory = factory()?;
    // SAFETY: the stream copies the slice.
    let stream = unsafe { SHCreateMemStream(Some(picture)) }.ok_or_else(Error::from_thread)?;
    // SAFETY: a live stream; the decoder holds it.
    let decoder = unsafe {
        factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
    }?;
    scale(&factory, &decoder, SIDE).map(|(jpeg, _, _)| jpeg)
}

/// A JPEG whose shorter side is `side`, and the picture's own size.
fn scale(
    factory: &IWICImagingFactory,
    decoder: &IWICBitmapDecoder,
    side: u32,
) -> Result<(Vec<u8>, u32, u32)> {
    // SAFETY: the first frame of a live decoder.
    let frame = unsafe { decoder.GetFrame(0) }?;
    let (mut width, mut height) = (0, 0);
    // SAFETY: out-parameters that outlive the call.
    unsafe { frame.GetSize(&raw mut width, &raw mut height) }?;
    let short = width.min(height).max(1);
    let to = |length: u32| {
        if short <= side {
            return length.max(1);
        }
        u32::try_from(u64::from(length) * u64::from(side) / u64::from(short)).unwrap_or(side)
    };
    let (wide, high) = (to(width).min(4 * side), to(height).min(4 * side));
    // SAFETY: a plain call on a live factory.
    let scaler = unsafe { factory.CreateBitmapScaler() }?;
    // SAFETY: a live source, which the scaler holds.
    unsafe { scaler.Initialize(&frame, wide, high, WICBitmapInterpolationModeFant) }?;
    // SAFETY: a static format and a live source.
    let plain = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &scaler) }?;
    let jpeg = encoded(factory, &plain, &GUID_ContainerFormatJpeg)?;
    Ok((jpeg, width, height))
}

/// A picture as a PNG in a `data:` URL, with what can be seen through in it.
pub fn png_url(factory: &IWICImagingFactory, picture: &IWICBitmapSource) -> Result<String> {
    // SAFETY: a static format and a live source.
    let plain = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, picture) }?;
    let png = encoded(factory, &plain, &GUID_ContainerFormatPng)?;
    Ok(format!("data:image/png;base64,{}", base64(&png)))
}

/// A picture in a format the encoder of this kind takes as it is.
fn encoded(factory: &IWICImagingFactory, plain: &IWICBitmapSource, kind: &GUID) -> Result<Vec<u8>> {
    // SAFETY: an empty stream of its own.
    let out: IStream = unsafe { SHCreateMemStream(None) }.ok_or_else(Error::from_thread)?;
    // SAFETY: a static format, no vendor.
    let encoder = unsafe { factory.CreateEncoder(kind, std::ptr::null()) }?;
    // SAFETY: a live stream, which the encoder holds.
    unsafe { encoder.Initialize(&out, WICBitmapEncoderNoCache) }?;
    let mut page = None;
    // SAFETY: an out-parameter that outlives the call; no options.
    unsafe { encoder.CreateNewFrame(&raw mut page, std::ptr::null_mut()) }?;
    let page = page.ok_or_else(Error::empty)?;
    // SAFETY: a live frame with its default options.
    unsafe { page.Initialize(None) }?;
    // SAFETY: a live source of the encoder's own format; all of it.
    unsafe { page.WriteSource(plain, std::ptr::null()) }?;
    // SAFETY: the frame is written.
    unsafe { page.Commit() }?;
    // SAFETY: its only frame is committed.
    unsafe { encoder.Commit() }?;
    all(&out)
}

/// Everything in a stream.
fn all(stream: &IStream) -> Result<Vec<u8>> {
    let mut stat = STATSTG::default();
    // SAFETY: an out-parameter that outlives the call; no name to free.
    unsafe { stream.Stat(&raw mut stat, STATFLAG_NONAME) }?;
    let mut out = vec![0u8; usize::try_from(stat.cbSize).unwrap_or(0)];
    // SAFETY: a plain call on a live stream.
    unsafe { stream.Seek(0, STREAM_SEEK_SET, None) }?;
    let mut read = 0;
    let length = u32::try_from(out.len()).unwrap_or(0);
    // SAFETY: a buffer of `length` bytes that outlives the call.
    unsafe {
        stream
            .cast::<windows::Win32::System::Com::ISequentialStream>()?
            .Read(out.as_mut_ptr().cast(), length, Some(&raw mut read))
    }
    .ok()?;
    out.truncate(usize::try_from(read).unwrap_or(0));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_both_ways() {
        for text in ["", "f", "fo", "foo", "foobar"] {
            assert_eq!(
                bytes(&base64(text.as_bytes())).as_deref(),
                Some(text.as_bytes())
            );
        }
        assert_eq!(bytes("/+4="), Some(vec![0xFF, 0xEE]));
        assert_eq!(bytes("a b"), None);
    }

    #[test]
    fn a_short_cover_stays() {
        assert_eq!(
            small("data:image/png;base64,Zm9v").as_deref(),
            Some("data:image/png;base64,Zm9v")
        );
        assert_eq!(small(&"x".repeat(SHORT + 1)), None);
    }

    #[test]
    fn windows_makes_a_jpeg_of_it() {
        let _com = Com::enter();
        // One pixel.
        let png = bytes(
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
        );
        let jpeg = png.and_then(|png| shrink(&png).ok()).unwrap_or_default();
        assert_eq!(jpeg.get(..2), Some([0xFF, 0xD8].as_slice()));
        assert!(shrink(b"no picture").is_err());
    }
}
