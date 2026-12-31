// Pictures for the window. Reading them is the shared code of ExoImageViewer (exoimage-core): RAW, HEIC, SVG, JPEG XL,
// Photoshop ... besides the usual formats, and JPEG at a part of its size where a small one is enough.

use crate::sealed;
use exoimage_core::filetypes::{kind_of, Kind};
use exoimage_core::image_io::read_head;
pub use exoimage_core::small::small_picture;
use image::RgbaImage;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

pub fn is_picture(path: &Path) -> bool {
    matches!(kind_of(path), Some(Kind::Image | Kind::Raw)) && !crate::layers::is_missing(path)
}

pub fn is_video(path: &Path) -> bool {
    kind_of(path) == Some(Kind::Video)
}

/// What the browser shows. (An encrypted picture is no `is_picture`: nobody writes into it, describes it or compares it.)
pub fn is_shown(path: &Path) -> bool {
    is_picture(path) || is_video(path) || sealed::is_sealed(path)
}

pub fn thumbnail(path: &Path, side: u32) -> Option<RgbaImage> {
    if is_video(path) {
        return crate::video::picture(path, side);
    }
    if sealed::is_sealed(path) {
        return sealed::small(path, side);
    }
    is_picture(path).then(|| small_picture(path, side)).flatten()
}

/// Not larger than `width` x `height`, the right way up; small pictures stay as they are.
pub fn fitting(path: &Path, width: u32, height: u32) -> Option<RgbaImage> {
    if is_video(path) {
        // (Only to see what it is about: it is played by another program.)
        return crate::video::picture(path, width.max(height).min(1920));
    }
    if sealed::is_sealed(path) {
        return sealed::fitting(path, width, height);
    }
    let (w, h) = size(path)?;
    let part = (f64::from(width) / f64::from(w)).min(f64::from(height) / f64::from(h)).min(1.0);
    small_picture(path, (f64::from(w.max(h)) * part).round().max(1.0) as u32)
}

/// Width and height the right way up, from the first bytes of the file.
pub fn size(path: &Path) -> Option<(u32, u32)> {
    if is_video(path) {
        return crate::video::facts(path)?.size;
    }
    if sealed::is_sealed(path) {
        return sealed::pixels(path);
    }
    if !is_picture(path) {
        return None;
    }
    let mut file = BufReader::new(File::open(path).ok()?);
    let mut start = [0; 2];
    file.read_exact(&mut start).ok()?;
    if start == [0xff, 0xd8] {
        return jpeg_size(&mut file).ok();
    }
    // A damaged file may trip a decoder up.
    let head = std::panic::catch_unwind(|| read_head(path)).ok()?.ok()?;
    (head.width > 0 && head.height > 0).then_some((head.width, head.height))
}

/// (The decoder would read the whole file for this.)
fn jpeg_size(file: &mut (impl Read + Seek)) -> io::Result<(u32, u32)> {
    let mut turned = false;
    loop {
        let mut byte = [0; 1];
        file.read_exact(&mut byte)?;
        if byte[0] != 0xff {
            continue;
        }
        while byte[0] == 0xff {
            file.read_exact(&mut byte)?;
        }
        // Parts without a length.
        if matches!(byte[0], 0x00 | 0x01 | 0xd0..=0xd8) {
            continue;
        }
        let mut length = [0; 2];
        file.read_exact(&mut length)?;
        let length = u16::from_be_bytes(length).saturating_sub(2);
        match byte[0] {
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                let mut frame = [0; 5];
                file.read_exact(&mut frame)?;
                let height = u32::from(u16::from_be_bytes([frame[1], frame[2]]));
                let width = u32::from(u16::from_be_bytes([frame[3], frame[4]]));
                if width == 0 || height == 0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                return Ok(if turned { (height, width) } else { (width, height) });
            }
            0xe1 => {
                let mut data = vec![0; usize::from(length)];
                file.read_exact(&mut data)?;
                if let Some(tiff) = data.strip_prefix(b"Exif\0\0") {
                    turned = exif_orientation(tiff).is_some_and(|o| (5..=8).contains(&o));
                }
            }
            // The picture itself, or the end, without a size before it.
            0xd9 | 0xda => return Err(io::ErrorKind::InvalidData.into()),
            _ => {
                file.seek(SeekFrom::Current(i64::from(length)))?;
            }
        }
    }
}

fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let little = tiff.starts_with(b"II");
    let two = |at: usize| -> Option<u16> {
        let b = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let four = |at: usize| -> Option<u32> {
        let b = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    };
    let list = four(4)? as usize;
    let count = usize::from(two(list)?);
    let place = (0..count).map(|n| list + 2 + n * 12).find(|at| two(*at) == Some(0x0112))?;
    two(place + 8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// A JPEG of 40 x 20 with this orientation in its Exif part.
    fn jpeg(orientation: u8) -> Vec<u8> {
        let mut plain = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new(&mut plain);
        image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30])).write_with_encoder(encoder).unwrap();
        let mut exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0]);
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, exif.len() as u8 + 2];
        out.extend(exif);
        out.extend(&plain[2..]);
        out
    }

    #[test]
    fn sizes_the_right_way_up() {
        let dir = Temp::new();
        let upright = dir.file("a.jpg", &jpeg(1));
        let turned = dir.file("b.JPG", &jpeg(6));
        assert_eq!((size(&upright), size(&turned)), (Some((40, 20)), Some((20, 40))));
        // The decoder says the same.
        for file in [&upright, &turned] {
            let whole = small_picture(file, 5000).unwrap();
            assert_eq!(size(file), Some(whole.dimensions()));
        }
        assert_eq!(small_picture(&turned, 10).unwrap().dimensions(), (5, 10));
        assert_eq!(fitting(&upright, 30, 10).unwrap().dimensions(), (20, 10));
        assert_eq!(fitting(&turned, 500, 500).unwrap().dimensions(), (20, 40), "never larger");
        let png = dir.path("c.png");
        image::RgbImage::new(7, 9).save(&png).unwrap();
        assert_eq!(size(&png), Some((7, 9)));
    }

    #[test]
    fn damaged_files() {
        let dir = Temp::new();
        let whole = jpeg(6);
        for (n, data) in
            [&b""[..], &whole[..12], &whole[..60], b"not a picture at all"].into_iter().enumerate()
        {
            let file = dir.file(&format!("{n}.jpg"), data);
            assert_eq!(size(&file), None, "{n}");
            assert!(thumbnail(&file, 100).is_none(), "{n}");
        }
        assert_eq!(size(&dir.file("a.mp4", b"video")), None);
    }
}
