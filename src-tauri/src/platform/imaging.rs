//! Image decoding, scaling and encoding through the Windows Imaging Component.
//! Callers need COM on the current thread (see [`super::com`]).

use std::path::Path;

use windows::core::{w, Interface, GUID, HSTRING};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt16, PROPVARIANT};

use crate::core::fit::Placement;
use crate::error::{Error, Result};

const GENERIC_WRITE: u32 = 0x4000_0000;
/// Larger targets than this are not real desktops and would only exhaust memory.
const MAX_SIDE: f64 = 65_535.0;

fn factory() -> Result<IWICImagingFactory> {
    Ok(unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? })
}

/// EXIF orientation as a WIC transform.
fn orientation(frame: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    let read = || -> windows::core::Result<u16> {
        unsafe {
            let q = frame.GetMetadataQueryReader()?;
            let mut v = PROPVARIANT::default();
            q.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)?;
            PropVariantToUInt16(&v)
        }
    };
    // Most files have no orientation tag; that is reported as an error and means "as stored".
    match read().unwrap_or(1) {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(
            WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0,
        ),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(
            WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0,
        ),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

/// Opens an image, upright, as premultiplied BGRA (so transparency ends up on black).
fn open(f: &IWICImagingFactory, path: &Path) -> Result<IWICBitmapSource> {
    unsafe {
        let decoder = f.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let turn = orientation(&frame);
        let source: IWICBitmapSource = frame.cast()?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &source)?;
        if turn == WICBitmapTransformRotate0 {
            return Ok(source);
        }
        let cached = f.CreateBitmapFromSource(&source, WICBitmapCacheOnLoad)?;
        let rotator = f.CreateBitmapFlipRotator()?;
        rotator.Initialize(&cached, turn)?;
        Ok(rotator.cast()?)
    }
}

fn size(s: &IWICBitmapSource) -> Result<(u32, u32)> {
    let (mut w, mut h) = (0, 0);
    unsafe { s.GetSize(&mut w, &mut h)? };
    Ok((w, h))
}

/// Upright pixel dimensions.
pub fn dimensions(path: &Path) -> Result<(u32, u32)> {
    size(&open(&factory()?, path)?)
}

fn encode(f: &IWICImagingFactory, s: &IWICBitmapSource, out: &Path, format: &GUID) -> Result<()> {
    // Write next to the target first, so a crash never leaves a half-written file behind.
    let tmp = out.with_extension("part");
    unsafe {
        let (w, h) = size(s)?;
        let stream = f.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(tmp.as_os_str()), GENERIC_WRITE)?;
        let enc = f.CreateEncoder(format, std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| Error::msg("The image encoder returned no frame"))?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        let mut pf = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut pf)?;
        frame.WriteSource(&WICConvertBitmapSource(&pf, s)?, std::ptr::null())?;
        frame.Commit()?;
        enc.Commit()?;
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}

fn write_thumbnail(
    f: &IWICImagingFactory, s: &IWICBitmapSource, out: &Path, max: u32,
) -> Result<()> {
    let (w, h) = size(s)?;
    let scale = (max as f64 / w.max(h) as f64).min(1.0);
    let fit = |v: u32| ((v as f64 * scale).round() as u32).max(1);
    unsafe {
        let scaler = f.CreateBitmapScaler()?;
        scaler.Initialize(s, fit(w), fit(h), WICBitmapInterpolationModeFant)?;
        encode(f, &scaler.cast()?, out, &GUID_ContainerFormatJpeg)
    }
}

/// Writes a JPEG thumbnail and returns the original's dimensions.
pub fn thumbnail(path: &Path, out: &Path, max: u32) -> Result<(u32, u32)> {
    let f = factory()?;
    let source = open(&f, path)?;
    let dims = size(&source)?;
    write_thumbnail(&f, &source, out, max)?;
    Ok(dims)
}

/// Writes a JPEG from a GDI bitmap. The caller keeps ownership of `bitmap`.
pub fn thumbnail_from_bitmap(bitmap: HBITMAP, out: &Path, max: u32) -> Result<()> {
    let f = factory()?;
    let source: IWICBitmapSource = unsafe {
        f.CreateBitmapFromHBITMAP(bitmap, Default::default(), WICBitmapIgnoreAlpha)?.cast()?
    };
    write_thumbnail(&f, &source, out, max)
}

/// Draws `path` at `place` on a black canvas and saves it as PNG.
pub fn render(path: &Path, canvas: (u32, u32), place: Placement, out: &Path) -> Result<()> {
    let f = factory()?;
    let source = open(&f, path)?;
    let (cw, ch) = canvas;
    let stride = cw as usize * 4;
    let mut pixels = vec![0u8; stride * ch as usize];
    // Opaque black.
    pixels.chunks_exact_mut(4).for_each(|p| p[3] = 255);

    if place.width > MAX_SIDE || place.height > MAX_SIDE {
        return Err(Error::msg("This image has proportions that cannot be scaled to the display"));
    }
    let (pw, ph) = (place.width.round().max(1.0) as i32, place.height.round().max(1.0) as i32);
    let (px, py) = (place.x.round() as i32, place.y.round() as i32);
    // Visible part, in canvas coordinates.
    let (left, top) = (px.max(0), py.max(0));
    let (right, bottom) = ((px + pw).min(cw as i32), (py + ph).min(ch as i32));
    if right > left && bottom > top {
        unsafe {
            let scaler = f.CreateBitmapScaler()?;
            scaler.Initialize(&source, pw as u32, ph as u32, WICBitmapInterpolationModeFant)?;
            let rect = WICRect { X: left - px, Y: top - py, Width: right - left, Height: bottom - top };
            let offset = top as usize * stride + left as usize * 4;
            let end = offset + (rect.Height as usize - 1) * stride + rect.Width as usize * 4;
            scaler.CopyPixels(&rect, stride as u32, &mut pixels[offset..end])?;
        }
    }
    unsafe {
        let bmp = f.CreateBitmapFromMemory(
            cw, ch, &GUID_WICPixelFormat32bppBGR, stride as u32, &pixels,
        )?;
        encode(&f, &bmp.cast()?, out, &GUID_ContainerFormatPng)
    }
}

/// Creates an image from raw BGRA pixels. Used by tests.
pub fn save_bgra(pixels: &[u8], width: u32, height: u32, out: &Path) -> Result<()> {
    let f = factory()?;
    unsafe {
        let bmp = f.CreateBitmapFromMemory(
            width, height, &GUID_WICPixelFormat32bppBGR, width * 4, pixels,
        )?;
        encode(&f, &bmp.cast()?, out, &GUID_ContainerFormatPng)
    }
}

/// Reads an image as BGRA pixels. Used by tests.
pub fn load_bgra(path: &Path) -> Result<(u32, u32, Vec<u8>)> {
    let source = open(&factory()?, path)?;
    let (w, h) = size(&source)?;
    let mut px = vec![0; (w * h * 4) as usize];
    unsafe { source.CopyPixels(std::ptr::null(), w * 4, &mut px)? };
    Ok((w, h, px))
}
