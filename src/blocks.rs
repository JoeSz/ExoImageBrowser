// The blocks of data inside an image file as they are: EXIF, XMP and IPTC of JPEG, PNG, WebP, TIFF, HEIC and AVIF.
// The shared code of ExoImageViewer writes only into the first four. For HEIC and AVIF the blocks are put into a tiny JPEG
// file, changed there by the same code, and put back; the picture itself is not touched.

use exoimage_core::image_io::meta_edit::XMP_HEAD;
use exoimage_core::image_io::{embed_metadata, read_metadata, Metadata};
use heifer::{MetadataAction, MetadataPatch};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const EXIF_HEAD: &[u8] = b"Exif\0\0";
const PHOTOSHOP_HEAD: &[u8] = b"Photoshop 3.0\0";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blocks {
    /// The TIFF structure.
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<String>,
    pub iptc: Option<Vec<u8>>,
}

// ---------- the parts of a JPEG file ----------

/// The marked parts before the pixels: marker and place, with the marker and the length.
pub fn parts(data: &[u8]) -> Option<Vec<(u8, Range<usize>)>> {
    let mut found = Vec::new();
    let mut at = 2;
    loop {
        let start = at;
        if *data.get(at)? != 0xFF {
            return None;
        }
        while *data.get(at)? == 0xFF {
            at += 1;
        }
        let marker = data[at];
        at += 1;
        if marker == 0xDA || marker == 0xD9 {
            return Some(found);
        }
        if matches!(marker, 0x01 | 0xD0..=0xD7) {
            continue;
        }
        at += usize::from(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]));
        if at > data.len() {
            return None;
        }
        found.push((marker, start..at));
    }
}

/// What is in a part.
pub fn inside<'a>(data: &'a [u8], part: &Range<usize>) -> &'a [u8] {
    let skipped = data[part.clone()].iter().take_while(|b| **b == 0xFF).count();
    data.get(part.start + skipped + 3..part.end).unwrap_or(&[])
}

/// None: more than 64 KB do not fit into one.
pub fn part(marker: u8, contents: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(contents.len() + 2).ok()?;
    Some([&[0xFF, marker], &length.to_be_bytes()[..], contents].concat())
}

fn text(xmp: &[u8]) -> String {
    String::from_utf8_lossy(xmp).trim_end_matches('\0').to_string()
}

fn of_jpeg(data: &[u8]) -> Option<Blocks> {
    let parts = parts(data)?;
    let first = |marker: u8, head: &[u8]| {
        let mut all = parts.iter().filter(|(m, _)| *m == marker).map(|(_, at)| inside(data, at));
        all.find_map(|part| part.strip_prefix(head)).map(<[u8]>::to_vec)
    };
    // (Photoshop's block may be parted.)
    let photoshop: Vec<u8> = parts
        .iter()
        .filter(|(m, _)| *m == 0xED)
        .filter_map(|(_, at)| inside(data, at).strip_prefix(PHOTOSHOP_HEAD))
        .flatten()
        .copied()
        .collect();
    Some(Blocks {
        exif: first(0xE1, EXIF_HEAD),
        xmp: first(0xE1, XMP_HEAD).map(|xmp| text(&xmp)),
        iptc: in_photoshop(&photoshop),
    })
}

/// The IPTC part of Photoshop's block.
fn in_photoshop(block: &[u8]) -> Option<Vec<u8>> {
    let mut rest = block;
    while rest.len() >= 12 {
        let number = u16::from_be_bytes([rest[4], rest[5]]);
        let name = 1 + usize::from(rest[6]);
        let head = 6 + name + name % 2;
        let len = u32::from_be_bytes(rest.get(head..head + 4)?.try_into().ok()?) as usize;
        let data = rest.get(head + 4..(head + 4).checked_add(len)?)?;
        if number == 0x0404 {
            return Some(data.to_vec());
        }
        rest = rest.get(head + 4 + len + len % 2..).unwrap_or(&[]);
    }
    None
}

// ---------- the others ----------

fn xmp_of_png(data: &[u8]) -> Option<String> {
    let mut at = 8;
    loop {
        let len = u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize;
        let kind = data.get(at + 4..at + 8)?;
        let contents = data.get(at + 8..(at + 8).checked_add(len)?)?;
        // (Packed ones are rare; those are read by the shared code.)
        if kind == b"iTXt" {
            if let Some(rest) = contents.strip_prefix(b"XML:com.adobe.xmp\0\0\0") {
                let mut parts = rest.splitn(3, |b| *b == 0);
                return parts.nth(2).map(text);
            }
        }
        at += len + 12;
    }
}

fn xmp_of_webp(data: &[u8]) -> Option<String> {
    let mut at = 12;
    loop {
        let len = u32::from_le_bytes(data.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        if data.get(at..at + 4)? == b"XMP " {
            return data.get(at + 8..(at + 8).checked_add(len)?).map(text);
        }
        at += 8 + len + len % 2;
    }
}

fn xmp_of_tiff(data: &[u8]) -> Option<String> {
    let reader = exif::Reader::new();
    let found = reader.read_from_container(&mut std::io::Cursor::new(data)).ok()?;
    let field = found.get_field(exif::Tag(exif::Context::Tiff, 0x02BC), exif::In::PRIMARY)?;
    match &field.value {
        exif::Value::Byte(bytes) | exif::Value::Undefined(bytes, _) => Some(text(bytes)),
        _ => None,
    }
}

/// HEIC and AVIF.
pub fn is_heif(data: &[u8]) -> bool {
    const BRANDS: [&[u8]; 10] =
        [b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1", b"miaf", b"avif"];
    data.get(4..8) == Some(b"ftyp") && data.get(8..12).is_some_and(|brand| BRANDS.contains(&brand))
}

pub fn is_heif_file(path: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(16).read_to_end(&mut head));
    read.is_ok() && is_heif(&head)
}

fn of_heif(data: &[u8]) -> Result<Blocks, String> {
    let found = heifer::read_metadata(data).map_err(|error| error.to_string())?;
    Ok(Blocks { exif: found.exif, xmp: found.xmp.map(|xmp| text(&xmp)), iptc: found.iptc })
}

/// Whether a file of this kind has a place for IPTC (PNG and WebP have none).
pub fn holds_iptc(path: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(16).read_to_end(&mut head));
    let known = [&b"\xff\xd8\xff"[..], b"II*\0", b"MM\0*"].iter().any(|start| head.starts_with(start));
    read.is_ok() && (known || is_heif(&head))
}

/// XMP and IPTC as they are in the file, every letter of it. (EXIF is only given for JPEG, HEIC and AVIF.)
pub fn read(path: &Path) -> Option<Blocks> {
    let data = std::fs::read(path).ok()?;
    match data.get(..4)? {
        [0xFF, 0xD8, 0xFF, _] => of_jpeg(&data),
        _ if is_heif(&data) => of_heif(&data).ok(),
        head => {
            let known = read_metadata(path);
            let raw = match head {
                b"\x89PNG" => xmp_of_png(&data),
                b"RIFF" => xmp_of_webp(&data),
                b"II*\0" | b"MM\0*" => xmp_of_tiff(&data),
                _ => None,
            };
            Some(Blocks { exif: None, xmp: raw.or(known.xmp), iptc: known.iptc })
        }
    }
}

/// The file with other XMP and IPTC blocks (None: it stays as it is); not for HEIC and AVIF.
pub fn with(data: Vec<u8>, xmp: Option<String>, iptc: Option<Vec<u8>>) -> Vec<u8> {
    embed_metadata(data, &Metadata { xmp, iptc, ..Metadata::default() })
}

// ---------- HEIC and AVIF ----------

/// One grey point: only the blocks around it count.
fn smallest() -> Vec<u8> {
    let mut out = Vec::new();
    let point = image::RgbImage::from_pixel(8, 8, image::Rgb([128, 128, 128]));
    // (Into the memory: that cannot fail.)
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 50).encode_image(&point);
    out
}

/// A JPEG file with these blocks.
fn carrier(blocks: &Blocks) -> Option<Vec<u8>> {
    let small = smallest();
    let mut out = small[..2].to_vec();
    if let Some(exif) = &blocks.exif {
        out.extend(part(0xE1, &[EXIF_HEAD, exif].concat())?);
    }
    if let Some(xmp) = &blocks.xmp {
        out.extend(part(0xE1, &[XMP_HEAD, xmp.as_bytes()].concat())?);
    }
    if let Some(iptc) = &blocks.iptc {
        let mut block = [PHOTOSHOP_HEAD, b"8BIM\x04\x04\0\0"].concat();
        block.extend((iptc.len() as u32).to_be_bytes());
        block.extend(iptc);
        block.resize(block.len() + iptc.len() % 2, 0);
        out.extend(part(0xED, &block)?);
    }
    out.extend(&small[2..]);
    Some(out)
}

/// A file that goes away again.
struct Passing(PathBuf);

impl Passing {
    fn new(data: &[u8]) -> std::io::Result<Passing> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("exoimagebrowser-{}-{number}.jpg", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, data)?;
        Ok(Passing(path))
    }
}

impl Drop for Passing {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const TOO_LARGE: &str = "the data of this picture is too large for being changed";

/// Looks at the blocks of a HEIC or AVIF file as if they were those of a JPEG file.
pub fn look<T>(path: &Path, at: impl FnOnce(&Path) -> T) -> Option<T> {
    let blocks = of_heif(&std::fs::read(path).ok()?).ok()?;
    let file = Passing::new(&carrier(&blocks)?).ok()?;
    Some(at(&file.0))
}

/// The HEIC or AVIF file with its blocks changed by `change`, which gets a JPEG file that has the same ones.
pub fn changed(data: &[u8], change: impl FnOnce(&Path) -> Result<(), String>) -> Result<Vec<u8>, String> {
    let old = of_heif(data)?;
    let text = |error: std::io::Error| error.to_string();
    let file = Passing::new(&carrier(&old).ok_or(TOO_LARGE)?).map_err(text)?;
    change(&file.0)?;
    let new = of_jpeg(&std::fs::read(&file.0).map_err(text)?).ok_or("the data of this picture is damaged")?;
    put(data, &old, &new)
}

/// Without any block; the picture, the way up and the colours stay.
pub fn bare(data: &[u8]) -> Result<Vec<u8>, String> {
    // (Each of them, also those that were not found: there may be more than one.)
    let patch = MetadataPatch::new()
        .with_exif(MetadataAction::Remove)
        .with_xmp(MetadataAction::Remove)
        .with_iptc(MetadataAction::Remove);
    let new = heifer::remux_metadata(data, &patch).map_err(|error| error.to_string())?;
    checked(data, new, &Blocks::default())
}

fn put(data: &[u8], old: &Blocks, new: &Blocks) -> Result<Vec<u8>, String> {
    fn action<'a>(old: Option<&[u8]>, new: Option<&'a [u8]>) -> MetadataAction<'a> {
        match new {
            _ if old == new => MetadataAction::Keep,
            Some(new) => MetadataAction::Replace(new),
            None => MetadataAction::Remove,
        }
    }
    let xmp = |blocks: &'_ Blocks| blocks.xmp.clone().map(String::into_bytes);
    let (old_xmp, new_xmp) = (xmp(old), xmp(new));
    let patch = MetadataPatch::new()
        .with_exif(action(old.exif.as_deref(), new.exif.as_deref()))
        .with_xmp(action(old_xmp.as_deref(), new_xmp.as_deref()))
        .with_iptc(action(old.iptc.as_deref(), new.iptc.as_deref()));
    let out = heifer::remux_metadata(data, &patch).map_err(|error| error.to_string())?;
    checked(data, out, new)
}

/// The new file has to have the new blocks, and still the same picture.
fn checked(old: &[u8], new: Vec<u8>, blocks: &Blocks) -> Result<Vec<u8>, String> {
    let info = |data: &[u8]| heifer::read_info(data).map_err(|error| error.to_string());
    let (a, b) = (info(old)?, info(&new)?);
    if (a.width, a.height, a.bit_depth) != (b.width, b.height, b.bit_depth) || of_heif(&new)? != *blocks {
        return Err("the data could not be changed".into());
    }
    Ok(new)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// A small HEIC photo with data of a camera.
    pub fn heic(width: u32, height: u32) -> Vec<u8> {
        let picture = image::RgbImage::from_fn(width, height, |x, y| {
            let light = ((x as f32 / 20.0).sin() + (y as f32 / 30.0).cos()) * 50.0 + 120.0;
            image::Rgb([light as u8, (light * 0.8) as u8, 255 - light as u8])
        });
        let options = heifer::EncodeOptions::new().with_quality(95);
        let plain = heifer::encode_rgb8(width, height, picture.as_raw(), &options).unwrap();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let exif = of_jpeg(&photo).unwrap().exif;
        put(&plain, &Blocks::default(), &Blocks { exif, ..Blocks::default() }).unwrap()
    }

    #[test]
    fn blocks_of_a_heic_file() {
        let old = heic(96, 64);
        let pixels = |data: &[u8]| heifer::decode(data).unwrap().data;
        assert!(is_heif(&old) && !is_heif(b"\xff\xd8\xff\xe0 no heic"));
        let new = changed(&old, |path| {
            let notes = exoimage_core::image_io::NotesEdit {
                title: Some("Kikötő".into()),
                tags: Some(vec!["hajó".into()]),
                ..Default::default()
            };
            exoimage_core::image_io::write_notes(path, &notes).map_err(|error| error.to_string())
        })
        .unwrap();
        let dir = Temp::new();
        let path = dir.file("a.heic", &new);
        let notes = exoimage_core::image_io::read_notes(&path);
        assert_eq!((notes.title.as_str(), notes.tags), ("Kikötő", vec!["hajó".to_string()]));
        assert!(pixels(&new) == pixels(&old));
        let blocks = read(&path).unwrap();
        assert!(blocks.exif.is_some() && blocks.xmp.unwrap().contains("Kikötő") && blocks.iptc.is_some());
        // Nothing at all.
        let none = bare(&new).unwrap();
        assert_eq!(of_heif(&none).unwrap(), Blocks::default());
        assert!(pixels(&none) == pixels(&old));
        assert!(
            !none.windows(6).any(|w| w == "Kikötő".as_bytes().get(..6).unwrap()),
            "also its bytes are gone"
        );
        assert!(changed(b"\0\0\0\x18ftypheic nonsense", |_| Ok(())).is_err());
    }
}
