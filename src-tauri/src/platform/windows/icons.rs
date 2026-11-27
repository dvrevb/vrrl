//! The icon Explorer shows for an app, shortcut, file or `shell:` item, as PNG.

use std::ffi::c_void;

use ::windows::Win32::Foundation::SIZE;
use ::windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
    ReleaseDC,
};
use ::windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY};
use ::windows::core::HSTRING;
use anyhow::bail;

use super::com::Com;
use super::shell::expand_env;
use crate::platform::Icon;

/// Pixels across: a chamber draws an icon about 38 CSS pixels wide, so
/// this stays sharp at 200% display scaling.
const SIZE_PX: i32 = 96;

pub fn icon(path: &str) -> anyhow::Result<Option<Icon>> {
    let _com = Com::init();
    let path = HSTRING::from(expand_env(path));
    // SAFETY: COM is initialized; the factory is released on drop and the
    // bitmap right after reading it.
    let (width, height, mut pixels) = unsafe {
        // A bare program name or a missing file has no shell item: no icon.
        let Ok(factory) = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&path, None) else {
            return Ok(None);
        };
        let bitmap = factory.GetImage(SIZE { cx: SIZE_PX, cy: SIZE_PX }, SIIGBF_ICONONLY)?;
        let read = read_bitmap(bitmap);
        let _ = DeleteObject(bitmap.into());
        read?
    };
    to_straight_rgba(&mut pixels);
    Ok(Some(Icon {
        mime: "image/png",
        bytes: encode_png(width, height, &pixels)?,
    }))
}

/// The bitmap's pixels, top row first, as 32-bit BGRA.
unsafe fn read_bitmap(bitmap: HBITMAP) -> anyhow::Result<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    // SAFETY: `info` is a BITMAP of the size given.
    let size = unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast::<c_void>())) };
    if size == 0 || info.bmWidth <= 0 || info.bmHeight == 0 {
        bail!("the icon bitmap is empty");
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative: rows top to bottom.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: `pixels` holds `height` rows of `width` 32-bit pixels, as
    // `header` describes; the screen DC is released right after.
    let rows = unsafe {
        let dc = GetDC(None);
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast::<c_void>()),
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        rows
    };
    if rows == 0 {
        bail!("couldn't read the icon bitmap");
    }
    Ok((width as u32, height as u32, pixels))
}

/// BGRA in place to RGBA with straight alpha. The shell hands out icons
/// with premultiplied alpha, and old icons without any alpha at all.
fn to_straight_rgba(pixels: &mut [u8]) {
    let (quads, _) = pixels.as_chunks_mut::<4>();
    let has_alpha = quads.iter().any(|p| p[3] != 0);
    // Premultiplied colour never exceeds its alpha; straight colour can.
    let premultiplied = quads.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
    for p in quads {
        p.swap(0, 2);
        if !has_alpha {
            p[3] = 255;
        } else if premultiplied && p[3] != 0 && p[3] != 255 {
            let alpha = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_blue_and_red() {
        let mut pixels = vec![10, 20, 30, 255];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [30, 20, 10, 255]);
    }

    #[test]
    fn undoes_premultiplied_alpha() {
        // Half-transparent white, premultiplied: 128 128 128 at alpha 128.
        let mut pixels = vec![128, 128, 128, 128, 0, 0, 0, 0];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [255, 255, 255, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn leaves_straight_alpha_alone() {
        // Colour above its alpha can't be premultiplied.
        let mut pixels = vec![200, 200, 200, 100, 0, 0, 0, 255];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [200, 200, 200, 100, 0, 0, 0, 255]);
    }

    #[test]
    fn makes_an_icon_without_alpha_opaque() {
        let mut pixels = vec![1, 2, 3, 0, 4, 5, 6, 0];
        to_straight_rgba(&mut pixels);
        assert_eq!(pixels, [3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn encodes_a_png() {
        let png = encode_png(1, 1, &[255, 0, 0, 255]).expect("encodes");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
