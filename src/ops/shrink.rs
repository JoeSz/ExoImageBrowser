// Makes JPEG files smaller in their place: without loss (the same pixels, packed better, by libjpeg-turbo) or with a lower
// quality (by a jpegli in Rust, which gives finer pictures than libjpeg at the same size); HEIC files with a lower quality. Size of
// the picture, all data in the file, its date and its tags stay. The original goes into the bin. What was done is written
// into the file (XMP history), so that nobody does it twice. The rules are those of the owner's Python photo-browser.

use super::bin::Bin;
use super::journal::{Back, Entry, What};
use super::plan::is_jpeg;
use super::run::{keep_extras, Outcome, Progress, Reason, Skipped};
use crate::blocks::{self, inside, part, parts};
use crate::held::Held;
use crate::sealed;
use exoimage_core::image_io::meta_edit::{jpeg_end, XMP_HEAD};
use std::fs::{self, File, Metadata};
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use turbojpeg::{Decompressor, Image, PixelFormat, ScalingFactor, Subsamp, Transform};
use zenjpeg::encoder::{ChromaSubsampling, EncoderConfig, PixelLayout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Lossless,
    /// 50 to 99.
    Lossy(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub how: How,
    /// Also files of cameras that have a preview behind the picture; it is put back as it was.
    pub previews: bool,
    /// Also HEIC files; what they know about the depth of the picture is lost.
    pub heic: bool,
    /// Also what was done before.
    pub again: bool,
}

/// Why a picture is left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    NoJpeg,
    Link,
    /// A motion photo or one with an HDR layer: that would be lost.
    Moving,
    Cmyk,
    Preview,
    /// Something else lies behind the picture, a video perhaps.
    Behind,
    Done,
    Quality,
    NotSmaller,
    /// A HEIC file, and that is not wanted, or without loss.
    Heic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Not {
    Left(Left),
    Failed(String),
}

impl From<Left> for Not {
    fn from(left: Left) -> Not {
        Not::Left(left)
    }
}

impl From<turbojpeg::Error> for Not {
    fn from(error: turbojpeg::Error) -> Not {
        Not::Failed(error.to_string())
    }
}

fn failed(text: &str) -> Not {
    Not::Failed(text.into())
}

const AGENT: &str = "ExoImageBrowser";
/// The Python program writes the same line under its own name.
const AGENTS: [&str; 2] = [AGENT, "photo-browser"];
const MPF: &[u8] = b"MPF\0";
/// So much may lie between and behind the pictures of a camera without being anything.
const SLACK: usize = 4096;
/// Largest difference of the small pictures (0 to 255) on the average: above it something went wrong.
const DIFFERENT: f64 = 16.0;

// ---------- the parts of a file ----------

fn xmp(data: &[u8], parts: &[(u8, Range<usize>)]) -> Option<String> {
    let one = parts.iter().find(|(m, at)| *m == 0xE1 && inside(data, at).starts_with(XMP_HEAD))?;
    Some(String::from_utf8_lossy(&inside(data, &one.1)[XMP_HEAD.len()..]).trim_end_matches('\0').to_string())
}

// ---------- the mark ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// None: without loss.
    pub quality: Option<u8>,
    pub old: u64,
    pub new: u64,
}

fn params(how: How, old: usize, new: usize) -> String {
    match how {
        How::Lossless => format!("compress lossless {old}->{new}"),
        How::Lossy(quality) => format!("compress lossy q={quality} {old}->{new}"),
    }
}

/// The last time it was made smaller.
fn mark_in(xmp: &str) -> Option<Mark> {
    // (Attributes or elements, in any order: only the line itself is looked for, and who has written it.)
    if !AGENTS.iter().any(|agent| xmp.contains(agent)) {
        return None;
    }
    let line = xmp.rmatch_indices("compress loss").next()?.0;
    let line = xmp[line..].split(['"', '\'', '<']).next()?.replace("&gt;", ">");
    let mut words = line.split(' ').skip(1);
    let lossy = words.next()? == "lossy";
    let quality = if lossy { Some(words.next()?.strip_prefix("q=")?.parse().ok()?) } else { None };
    let (old, new) = words.next()?.split_once("->")?;
    Some(Mark { quality, old: old.parse().ok()?, new: new.parse().ok()? })
}

pub fn mark_of(path: &Path) -> Option<Mark> {
    use std::io::Read;
    if !can(path) {
        return None;
    }
    if sealed::is_sealed(path) {
        return sealed::known(path)?.mark;
    }
    if !is_jpeg(path) {
        return mark_in(&blocks::read(&Held::disk(path))?.xmp?);
    }
    let mut start = Vec::new();
    File::open(path).ok()?.take(1 << 20).read_to_end(&mut start).ok()?;
    mark_in(&xmp(&start, &parts(&start)?)?)
}

/// Of a file that is in the memory. `name`: for its ending.
pub fn mark_in_file(name: &Path, data: &Arc<Vec<u8>>) -> Option<Mark> {
    match can(name) {
        true if is_jpeg(name) => mark_in(&xmp(data, &parts(data)?)?),
        true => mark_in(&blocks::read(&Held::memory(name, data.clone()))?.xmp?),
        false => None,
    }
}

/// The XMP text with one more line in its history. None: there is no place for it.
fn with_mark(text: &str, line: &str) -> Option<String> {
    let when = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z");
    let line = line.replace('>', "&gt;");
    let item = format!(
        "<rdf:li xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\" stEvt:action=\"saved\" \
         stEvt:when=\"{when}\" stEvt:softwareAgent=\"{AGENT}\" stEvt:parameters=\"{line}\"/>"
    );
    if let Some(history) = text.find("<xmpMM:History") {
        let end = history + text[history..].find("</rdf:Seq>")?;
        return Some(format!("{}{item}{}", &text[..end], &text[end..]));
    }
    let end = text.rfind("</rdf:RDF>")?;
    Some(format!(
        "{}<rdf:Description rdf:about=\"\" xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\"><xmpMM:History><rdf:Seq>{item}\
         </rdf:Seq></xmpMM:History></rdf:Description>{}",
        &text[..end],
        &text[end..]
    ))
}

const EMPTY: &str = "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
    <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"></rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>";

fn marked(data: Vec<u8>, line: &str) -> Vec<u8> {
    let Some(parts) = parts(&data) else { return data };
    let old = parts.iter().find(|(m, at)| *m == 0xE1 && inside(&data, at).starts_with(XMP_HEAD));
    let text = xmp(&data, &parts).unwrap_or_else(|| EMPTY.into());
    let new = with_mark(&text, line).and_then(|text| part(0xE1, &[XMP_HEAD, text.as_bytes()].concat()));
    // (Without a place for it the picture is smaller all the same.)
    let Some(new) = new else { return data };
    let place = match old {
        Some((_, at)) => at.clone(),
        None => {
            // Behind what is there of the camera and the program.
            let last = parts.iter().take_while(|(m, _)| (0xE0..=0xEF).contains(m)).last();
            let end = last.map_or(2, |(_, at)| at.end);
            end..end
        }
    };
    [&data[..place.start], &new, &data[place.end..]].concat()
}

// ---------- previews behind the picture (MPF) ----------

struct Previews {
    /// The part that names them, and where in the file its numbers count from.
    part: Range<usize>,
    base: usize,
    /// The table of the pictures, 16 bytes each.
    table: usize,
    count: usize,
    little: bool,
}

impl Previews {
    fn number(&self, data: &[u8], at: usize) -> Option<usize> {
        let bytes = data.get(at..at + 4)?.try_into().ok()?;
        Some(if self.little { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) } as usize)
    }

    fn put(&self, data: &mut [u8], at: usize, number: usize) -> Option<()> {
        let number = u32::try_from(number).ok()?;
        let bytes = if self.little { number.to_le_bytes() } else { number.to_be_bytes() };
        data.get_mut(at..at + 4)?.copy_from_slice(&bytes);
        Some(())
    }

    /// Size and place of each one, the picture itself first.
    fn all(&self, data: &[u8]) -> Option<Vec<(usize, usize)>> {
        let one = |i: usize| {
            let at = self.table + 16 * i;
            Some((self.number(data, at + 4)?, self.number(data, at + 8)?))
        };
        (0..self.count).map(one).collect()
    }
}

fn previews(data: &[u8], parts: &[(u8, Range<usize>)]) -> Option<Previews> {
    let (_, at) = parts.iter().find(|(m, at)| *m == 0xE2 && inside(data, at).starts_with(MPF))?;
    let base = at.end - inside(data, at).len() + MPF.len();
    let little = match data.get(base..base + 2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let mut found = Previews { part: at.clone(), base, table: 0, count: 0, little };
    let short = |at: usize| {
        let bytes = data.get(at..at + 2)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let list = base + found.number(data, base + 4)?;
    for i in 0..usize::from(short(list)?) {
        let field = list + 2 + 12 * i;
        if short(field)? == 0xB002 {
            let length = found.number(data, field + 4)?;
            found.count = length / 16;
            found.table = base + found.number(data, field + 8)?;
            return (found.count > 0 && found.table + length <= data.len()).then_some(found);
        }
    }
    None
}

/// Puts what lay behind the old picture behind the new one, byte for byte, and lets the table point there.
fn with_previews(old: &[u8], old_end: usize, new: &[u8]) -> Option<Vec<u8>> {
    let old_parts = parts(old)?;
    let from = previews(old, &old_parts)?;
    let new = without_previews(new.to_vec())?;
    let new = &new[..jpeg_end(&new)?];
    let place =
        parts(new)?.iter().take_while(|(m, _)| (0xE0..=0xEF).contains(m)).last().map_or(2, |(_, at)| at.end);
    let mut out = [&new[..place], &old[from.part.clone()], &new[place..]].concat();
    let end = out.len();
    let to = previews(&out, &parts(&out)?)?;
    for (i, (size, offset)) in from.all(old)?.into_iter().enumerate() {
        let entry = to.table + 16 * i;
        let (size, offset) = if i == 0 {
            (end, 0)
        } else if offset == 0 {
            (size, 0)
        } else {
            (size, end + (from.base + offset).checked_sub(old_end)? - to.base)
        };
        to.put(&mut out, entry + 4, size)?;
        to.put(&mut out, entry + 8, offset)?;
    }
    out.extend_from_slice(&old[old_end..]);
    // Each of them has to be found again.
    let shown = |data: &[u8], table: &Previews| -> Option<Vec<Vec<u8>>> {
        let one = |(size, offset): (usize, usize)| {
            let start = table.base + offset;
            data.get(start..start + size).map(<[u8]>::to_vec)
        };
        table.all(data)?.into_iter().skip(1).filter(|(_, offset)| *offset > 0).map(one).collect()
    };
    let table = previews(&out, &parts(&out)?)?;
    (shown(&out, &table)? == shown(old, &from)?).then_some(out)
}

/// The table must not point at pictures that are not there.
fn without_previews(data: Vec<u8>) -> Option<Vec<u8>> {
    let gone: Vec<Range<usize>> = parts(&data)?
        .into_iter()
        .filter(|(m, at)| *m == 0xE2 && inside(&data, at).starts_with(MPF))
        .map(|(_, at)| at)
        .collect();
    let mut data = data;
    for at in gone.into_iter().rev() {
        data.drain(at);
    }
    Some(data)
}

// ---------- one picture ----------

/// The quality it was saved with, from its table for the brightness; the usual tables of libjpeg are taken as a measure.
fn quality_of(data: &[u8], parts: &[(u8, Range<usize>)]) -> Option<u8> {
    const SUM: f64 = 3688.0;
    let table = parts.iter().filter(|(m, _)| *m == 0xDB).find_map(|(_, at)| {
        let table = inside(data, at);
        (table.first()? == &0).then(|| table.get(1..65)).flatten()
    })?;
    let sum: f64 = table.iter().map(|value| f64::from(*value)).sum();
    let scale = sum / SUM * 100.0;
    let quality = if scale <= 100.0 { (200.0 - scale) / 2.0 } else { 5000.0 / scale };
    Some(quality.round().clamp(1.0, 100.0) as u8)
}

/// None: it can be made smaller.
fn left_out(data: &[u8], parts: &[(u8, Range<usize>)], end: usize, rule: &Rule) -> Option<Left> {
    let size = parts.iter().find(|(m, _)| matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC));
    if size.and_then(|(_, at)| inside(data, at).get(5).copied()) == Some(4) {
        return Some(Left::Cmyk);
    }
    let text = xmp(data, parts).unwrap_or_default();
    let signs = ["MotionPhoto", "MicroVideo", "hdrgm:", "/hdr-gain-map/", "/photos/1.0/container/"];
    if signs.iter().any(|sign| text.contains(sign)) {
        return Some(Left::Moving);
    }
    let behind = data[end..].iter().rposition(|b| !matches!(b, 0 | 0xFF)).map_or(0, |last| last + 1);
    if behind > 0 {
        let known = previews(data, parts).and_then(|table| table.all(data));
        let known: Option<usize> = known.map(|all| all.iter().skip(1).map(|(size, _)| size).sum());
        match known {
            Some(size) if size > 0 && behind <= size + SLACK => {
                if !rule.previews {
                    return Some(Left::Preview);
                }
            }
            _ => return Some(Left::Behind),
        }
    }
    if rule.again {
        return None;
    }
    let mark = mark_in(&text);
    match rule.how {
        How::Lossless => mark.map(|_| Left::Done),
        How::Lossy(quality) => {
            if mark.and_then(|mark| mark.quality).is_some_and(|known| known <= quality) {
                return Some(Left::Done);
            }
            quality_of(data, parts).filter(|known| *known <= quality).map(|_| Left::Quality)
        }
    }
}

fn recoded(data: &[u8], quality: u8, old: &[(u8, Range<usize>)]) -> Result<Vec<u8>, Not> {
    let header = turbojpeg::read_header(data)?;
    let grey = header.subsamp == Subsamp::Gray;
    let image = turbojpeg::decompress(data, if grey { PixelFormat::GRAY } else { PixelFormat::RGB })?;
    let quality = f32::from(quality);
    let (encoder, layout) = if grey {
        (EncoderConfig::grayscale(quality), PixelLayout::Gray8Srgb)
    } else {
        // (The colours as fine as they were.)
        let colours = match header.subsamp {
            Subsamp::None => ChromaSubsampling::None,
            Subsamp::Sub2x1 => ChromaSubsampling::HalfHorizontal,
            Subsamp::Sub1x2 => ChromaSubsampling::HalfVertical,
            _ => ChromaSubsampling::Quarter,
        };
        (EncoderConfig::ycbcr(quality, colours), PixelLayout::Rgb8Srgb)
    };
    let (width, height) = (image.width as u32, image.height as u32);
    let new = encoder.progressive(true).encode_bytes(&image.pixels, width, height, layout);
    let new = new.map_err(|error| Not::Failed(error.to_string()))?;
    // What the camera and other programs have written comes over; not what says how the old pixels were stored.
    let kept = old.iter().filter(|(m, at)| {
        matches!(m, 0xE0..=0xED | 0xEF | 0xFE) && !(*m == 0xE2 && inside(data, at).starts_with(MPF))
    });
    let kept: Vec<u8> = kept.flat_map(|(_, at)| data[at.clone()].iter().copied()).collect();
    let own = parts(&new).ok_or_else(|| failed("the new picture is damaged"))?;
    let start = own.iter().take_while(|(m, _)| *m == 0xE0).last().map_or(2, |(_, at)| at.end);
    Ok([&[0xFF, 0xD8], &kept[..], &new[start..]].concat())
}

/// An eighth of the size: enough to see that it is not turned, and that the colours are right.
fn small(data: &[u8]) -> Result<(usize, usize, Vec<u8>), Not> {
    let mut decoder = Decompressor::new()?;
    let factor = ScalingFactor::new(1, 8);
    let header = decoder.read_header(data)?;
    decoder.set_scaling_factor(factor)?;
    let scaled = header.scaled(factor);
    let mut pixels = vec![0; scaled.width * scaled.height * 3];
    let image = Image {
        pixels: &mut pixels[..],
        width: scaled.width,
        pitch: scaled.width * 3,
        height: scaled.height,
        format: PixelFormat::RGB,
    };
    decoder.decompress(data, image)?;
    Ok((header.width, header.height, pixels))
}

fn is_right(old: &[u8], new: &[u8], how: How) -> Result<bool, Not> {
    if how == How::Lossless {
        let pixels = |data: &[u8]| turbojpeg::decompress(data, PixelFormat::RGB);
        let (a, b) = (pixels(old)?, pixels(new)?);
        return Ok((a.width, a.height) == (b.width, b.height) && a.pixels == b.pixels);
    }
    let ((w, h, a), (w2, h2, b)) = (small(old)?, small(new)?);
    let sum: u64 = a.iter().zip(&b).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
    Ok((w, h) == (w2, h2) && a.len() == b.len() && sum as f64 / a.len().max(1) as f64 <= DIFFERENT)
}

// ---------- HEIC ----------

/// The numbers of the slider mean about the same as for JPEG files: the encoder's own begin much higher.
fn heic_quality(quality: u8) -> u8 {
    (50.0 + (f64::from(quality) - 50.0) * 0.55).round().clamp(0.0, 100.0) as u8
}

fn heic(data: &[u8], rule: &Rule) -> Result<Vec<u8>, Not> {
    let text = |error: heifer::Error| Not::Failed(error.to_string());
    let How::Lossy(quality) = rule.how else { return Err(Left::Heic.into()) };
    let info = heifer::read_info(data).map_err(text)?;
    if info.kind == heifer::FileKind::Avif {
        return Err(Left::NoJpeg.into());
    }
    if !rule.heic {
        return Err(Left::Heic.into());
    }
    if info.has_sequence || !info.has_primary_image || heifer::decode_all(data).map_err(text)?.len() > 1 {
        return Err(Left::Moving.into());
    }
    let mut about = heifer::read_metadata(data).map_err(text)?;
    let xmp = about.xmp.as_ref().map(|xmp| String::from_utf8_lossy(xmp).trim_end_matches('\0').to_string());
    let mark = xmp.as_deref().and_then(mark_in).and_then(|mark| mark.quality);
    if !rule.again && mark.is_some_and(|known| known <= quality) {
        return Err(Left::Done.into());
    }
    let options = heifer::EncodeOptions::new().with_quality(heic_quality(quality)).with_max_threads(2);
    let picture = heifer::decode(data).map_err(text)?;
    let light = heifer::read_gain_map(data).map_err(text)?.is_some();
    let encoded = |about: &heifer::Metadata| {
        if light {
            // The layer for bright screens stays.
            let bright = heifer::decode_hdr(data)?;
            heifer::encode_hdr_with_metadata(&picture, &bright, about, &options)
        } else {
            heifer::encode_with_metadata(&picture, about, &options)
        }
    };
    let new = encoded(&about).map_err(text)?;
    if new.len() as f64 > data.len() as f64 * 0.95 {
        return Err(Left::NotSmaller.into());
    }
    // The mark, without encoding everything again.
    let line = params(rule.how, data.len(), new.len());
    let marked = with_mark(xmp.as_deref().unwrap_or(EMPTY), &line).map(String::into_bytes);
    about.xmp = marked.or(about.xmp);
    let patch = match &about.xmp {
        Some(xmp) => heifer::MetadataPatch::new().with_xmp(heifer::MetadataAction::Replace(xmp)),
        None => heifer::MetadataPatch::new(),
    };
    let new = heifer::remux_metadata(&new, &patch).map_err(text)?;
    if new.len() as f64 > data.len() as f64 * 0.95 {
        return Err(Left::NotSmaller.into());
    }
    let there = heifer::read_metadata(&new).map_err(text)?;
    // (The picture is stored upright now, so the camera's word about that is another one.)
    if there.exif.is_some() != about.exif.is_some()
        || there.iptc != about.iptc
        || there.icc_profile != about.icc_profile
    {
        return Err(failed("the data of the camera would be lost"));
    }
    let now = heifer::decode(&new).map_err(text)?;
    let most = |image: &heifer::Image| f64::from((1u32 << image.bit_depth.clamp(1, 16)) - 1) / 255.0;
    let (a, b) = (most(&picture), most(&now));
    let pairs = picture.data.iter().zip(&now.data).step_by(7);
    let count = pairs.len().max(1) as f64;
    let sum: f64 = pairs.map(|(x, y)| (f64::from(*x) / a - f64::from(*y) / b).abs()).sum();
    if (picture.width, picture.height) != (now.width, now.height) || sum / count > DIFFERENT {
        return Err(failed("the new picture is not the same"));
    }
    Ok(new)
}

/// JPEG and HEIC, by the ending of the name.
pub fn can(path: &Path) -> bool {
    let inside = sealed::name_inside(path);
    let path = inside.as_deref().unwrap_or(path);
    is_jpeg(path)
        || path.extension().is_some_and(|e| ["heic", "heif"].iter().any(|h| e.eq_ignore_ascii_case(h)))
}

/// The smaller file.
pub fn shrunk(data: &[u8], rule: &Rule) -> Result<Vec<u8>, Not> {
    if blocks::is_heif(data) {
        return heic(data, rule);
    }
    if !data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Err(Left::NoJpeg.into());
    }
    let damaged = || failed("the file is damaged");
    let old = parts(data).ok_or_else(damaged)?;
    let end = jpeg_end(data).ok_or_else(damaged)?;
    if let Some(left) = left_out(data, &old, end, rule) {
        return Err(left.into());
    }
    let picture = &data[..end];
    let new = match rule.how {
        How::Lossless => {
            let mut transform = Transform::default();
            transform.optimize = true;
            transform.progressive = true;
            turbojpeg::transform(&transform, picture)?.to_vec()
        }
        How::Lossy(quality) => recoded(picture, quality, &old)?,
    };
    let behind = data[end..].iter().any(|b| !matches!(b, 0 | 0xFF));
    // (Without a gain that is worth it the original is the better one.)
    let least = if rule.how == How::Lossless { 0.99 } else { 0.95 };
    let enough = |new: &[u8]| (new.len() as f64) <= data.len() as f64 * least;
    let whole = new.len() + if behind { data.len() - end } else { 0 };
    let new = marked(new, &params(rule.how, data.len(), whole));
    let new = if behind {
        with_previews(data, end, &new)
            .ok_or_else(|| failed("the preview behind the picture cannot be put back"))?
    } else {
        without_previews(new).ok_or_else(damaged)?
    };
    if !enough(&new) {
        return Err(Left::NotSmaller.into());
    }
    let there = parts(&new).ok_or_else(damaged)?;
    let same = |m: u8, at: &Range<usize>| {
        there.iter().any(|(n, new_at)| *n == m && inside(&new, new_at) == inside(data, at))
    };
    let must_stay = |(m, at): &&(u8, Range<usize>)| {
        let what = inside(data, at);
        matches!(m, 0xE1 | 0xE2 | 0xED) && !what.starts_with(XMP_HEAD) && !what.starts_with(MPF)
    };
    if !old.iter().filter(must_stay).all(|(m, at)| same(*m, at)) {
        return Err(failed("the data of the camera would be lost"));
    }
    if !is_right(picture, &new, rule.how)? {
        return Err(failed("the new picture is not the same"));
    }
    Ok(new)
}

// ---------- in the place of the original ----------

/// The new contents of a file; the old one goes into the bin. `extras`: tags and stars of KDE beside the file stay. An encrypted one is
/// encrypted again.
pub fn replace(
    path: &Path,
    data: &[u8],
    before: &Metadata,
    extras: bool,
    bin: &dyn Bin,
) -> Result<Back, String> {
    let text = |error: std::io::Error| error.to_string();
    let sealed = sealed::for_disk(path, data)?;
    let plain = data;
    let data = sealed.as_ref().map_or(data, |sealed| sealed.data.as_slice());
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".exoimagebrowser-part");
    let part = path.with_file_name(name);
    let written = (|| {
        let mut file = File::create(&part).map_err(text)?;
        file.write_all(data).and_then(|()| file.sync_all()).map_err(text)?;
        if extras {
            keep_extras(path, &part);
        } else {
            let _ = fs::set_permissions(&part, before.permissions());
        }
        let time = before.modified().map_err(text)?;
        // (After the rights: they may forbid writing.)
        let _ = file.set_modified(time);
        drop(file);
        let now = fs::metadata(path).map_err(text)?;
        if now.len() != before.len() || now.modified().ok() != Some(time) {
            return Err("another program has changed it in the meantime".to_string());
        }
        let token = bin.put(path).map_err(|error| error.to_string())?;
        if let Err(error) = fs::rename(&part, path) {
            return Err(match bin.restore(&token) {
                Ok(()) => error.to_string(),
                Err(lost) => format!("{error}; the original is in the bin ({lost})"),
            });
        }
        Ok(Back::Replaced { path: path.to_path_buf(), size: data.len() as u64, original: token })
    })();
    match (&written, sealed) {
        (Err(_), _) => drop(fs::remove_file(&part)),
        (Ok(_), Some(sealed)) => sealed::written(path, sealed, Arc::new(plain.to_vec())),
        (Ok(_), None) => {}
    }
    written
}

#[cfg(unix)]
fn is_linked(meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    meta.nlink() > 1
}

#[cfg(not(unix))]
fn is_linked(_: &Metadata) -> bool {
    false
}

fn one(path: &Path, rule: &Rule) -> Result<(Vec<u8>, Metadata), Not> {
    let text = |error: std::io::Error| Not::Failed(error.to_string());
    if !can(path) {
        return Err(Left::NoJpeg.into());
    }
    let meta = fs::symlink_metadata(path).map_err(text)?;
    if meta.is_symlink() || is_linked(&meta) {
        return Err(Left::Link.into());
    }
    let data = sealed::read(path).map_err(Not::Failed)?;
    let new = std::panic::catch_unwind(|| shrunk(&data, rule));
    Ok((new.unwrap_or_else(|_| Err(failed("the file is damaged")))?, meta))
}

/// Several at a time; what is ready is put in its place one after the other.
pub fn shrink(
    files: &[PathBuf],
    rule: &Rule,
    bin: &dyn Bin,
    stop: &AtomicBool,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
    let next = AtomicUsize::new(0);
    // (Few at a time: every one is a whole photo in the memory.)
    let (ready, coming) = std::sync::mpsc::sync_channel(1);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (ready, next) = (ready.clone(), &next);
            scope.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = files.get(i) else { return };
                    if ready.send((path, one(path, rule))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(ready);
        for (n, (path, made)) in coming.into_iter().enumerate() {
            news(Progress { done: n, all: files.len() });
            let made = made.and_then(|(data, meta)| {
                let back = replace(path, &data, &meta, true, bin).map_err(Not::Failed)?;
                Ok((back, meta.len().saturating_sub(data.len() as u64)))
            });
            match made {
                Ok((back, saved)) => {
                    undo.push(back);
                    out.saved += saved;
                    out.done += 1;
                }
                Err(not) => {
                    let reason = match not {
                        Not::Left(left) => Reason::Left(left),
                        Not::Failed(text) => Reason::Failed(text),
                    };
                    out.skipped.push(Skipped { path: path.clone(), reason });
                }
            }
        }
    });
    out.stopped = stop.load(Ordering::Relaxed);
    out.skipped.sort_by(|a, b| a.path.cmp(&b.path));
    news(Progress { done: files.len(), all: files.len() });
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Shrink, out.done, None, undo));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::{FolderBin, Temp};
    use crate::ops::Journal;
    use exoimage_core::image_io::{read_notes, write_notes, NotesEdit};
    use std::time::{Duration, UNIX_EPOCH};

    /// Like a photo: soft, with some noise, saved well and not packed well.
    fn photo(width: u32, height: u32) -> Vec<u8> {
        let mut seed = 1u32;
        let image = image::RgbImage::from_fn(width, height, |x, y| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 28) as f32;
            let light = ((x as f32 / 40.0).sin() + (y as f32 / 60.0).cos()) * 50.0 + 120.0 + noise;
            image::Rgb([light as u8, (light * 0.8) as u8, 255 - light as u8])
        });
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 96).encode_image(&image).unwrap();
        out
    }

    const LOSSLESS: Rule = Rule { how: How::Lossless, previews: false, heic: false, again: false };
    const LOSSY: Rule = Rule { how: How::Lossy(80), previews: false, heic: false, again: false };

    /// With a small picture behind it that the table of the camera names.
    fn with_preview(main: &[u8], preview: &[u8]) -> Vec<u8> {
        let mut table = b"MPF\0II*\0\x08\0\0\0".to_vec();
        table.extend(1u16.to_le_bytes());
        table.extend(0xB002u16.to_le_bytes());
        table.extend(7u16.to_le_bytes());
        table.extend(32u32.to_le_bytes());
        table.extend(26u32.to_le_bytes());
        table.extend(0u32.to_le_bytes());
        let base = 2 + 4 + 4;
        let end = main.len() + 4 + table.len() + 32;
        for (size, offset) in [(end, 0), (preview.len(), end - base)] {
            table.extend(0u32.to_le_bytes());
            table.extend((size as u32).to_le_bytes());
            table.extend((offset as u32).to_le_bytes());
            table.extend(0u32.to_le_bytes());
        }
        [&main[..2], &part(0xE2, &table).unwrap(), &main[2..], preview].concat()
    }

    #[test]
    fn without_loss_and_with() {
        let dir = Temp::new();
        let path = dir.file("a.jpg", &photo(640, 400));
        let edit = NotesEdit { title: Some("Kikötő".into()), rating: Some(4), ..Default::default() };
        write_notes(&path, &edit).unwrap();
        let old = fs::read(&path).unwrap();
        let new = shrunk(&old, &LOSSLESS).unwrap();
        assert!(new.len() < old.len());
        let pixels = |data: &[u8]| turbojpeg::decompress(data, PixelFormat::RGB).unwrap().pixels;
        assert!(pixels(&new) == pixels(&old));
        fs::write(&path, &new).unwrap();
        assert_eq!((read_notes(&path).title.as_str(), read_notes(&path).rating), ("Kikötő", 4));
        let mark = mark_of(&path).unwrap();
        assert_eq!((mark.quality, mark.old), (None, old.len() as u64));
        assert_eq!(shrunk(&new, &LOSSLESS), Err(Left::Done.into()));
        // Smaller still with loss; the history has both lines then.
        let smaller = shrunk(&new, &LOSSY).unwrap();
        assert!(smaller.len() < new.len() * 9 / 10);
        fs::write(&path, &smaller).unwrap();
        assert_eq!(mark_of(&path).unwrap().quality, Some(80));
        assert_eq!(read_notes(&path).title, "Kikötő");
        assert_eq!(shrunk(&smaller, &LOSSY), Err(Left::Done.into()));
        assert!(shrunk(&smaller, &Rule { how: How::Lossy(60), ..LOSSY }).is_ok());
        assert_eq!(
            shrunk(&smaller, &Rule { how: How::Lossy(80), again: true, ..LOSSY }),
            Err(Left::NotSmaller.into())
        );
        // The mark of the Python program counts, too.
        let python = "<rdf:li stEvt:softwareAgent='photo-browser' stEvt:parameters='compress lossy q=85 900-&gt;300'/>";
        assert_eq!(mark_in(python), Some(Mark { quality: Some(85), old: 900, new: 300 }));
    }

    #[test]
    fn what_is_left_as_it_is() {
        let good = photo(320, 200);
        let q = |data: &[u8]| quality_of(data, &parts(data).unwrap()).unwrap();
        assert!((95..=97).contains(&q(&good)), "{}", q(&good));
        assert_eq!(shrunk(&good, &Rule { how: How::Lossy(98), ..LOSSY }), Err(Left::Quality.into()));
        assert_eq!(shrunk(b"\x89PNG", &LOSSY), Err(Left::NoJpeg.into()));
        let video = [&good[..], b"\0\0\0\x18ftypmp42 a video"].concat();
        assert_eq!(shrunk(&video, &LOSSY), Err(Left::Behind.into()));
        let motion = "<x xmlns:GCamera='http://ns.google.com/photos/1.0/camera/' GCamera:MotionPhoto='1'/>";
        let motion = part(0xE1, &[XMP_HEAD, motion.as_bytes()].concat()).unwrap();
        let motion = [&good[..2], &motion, &good[2..]].concat();
        assert_eq!(shrunk(&motion, &LOSSY), Err(Left::Moving.into()));
        assert!(matches!(shrunk(&good[..good.len() / 2], &LOSSY), Err(Not::Failed(_))));
    }

    #[test]
    fn the_preview_of_the_camera_stays() {
        let preview = photo(64, 40);
        let old = with_preview(&photo(640, 400), &preview);
        assert_eq!(shrunk(&old, &LOSSY), Err(Left::Preview.into()));
        for how in [How::Lossless, How::Lossy(80)] {
            let new = shrunk(&old, &Rule { how, previews: true, heic: false, again: false }).unwrap();
            assert!(new.len() < old.len() && new.ends_with(&preview), "{how:?}");
            let table = previews(&new, &parts(&new).unwrap()).unwrap();
            let all = table.all(&new).unwrap();
            assert_eq!(all[0], (new.len() - preview.len(), 0));
            assert_eq!(table.base + all[1].1, new.len() - preview.len());
        }
    }

    #[test]
    fn many_in_their_place_and_back() {
        let dir = Temp::new();
        let data = photo(320, 200);
        let time = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        let files: Vec<PathBuf> = (0..6).map(|n| dir.file(&format!("{n}.jpg"), &data)).collect();
        for file in &files {
            File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
        }
        let other = dir.file("b.png", b"no jpeg");
        let all: Vec<PathBuf> = files.iter().cloned().chain([other.clone()]).collect();
        let bin = FolderBin(Temp::new());
        let done = shrink(&all, &LOSSY, &bin, &AtomicBool::new(false), |_| {});
        assert_eq!(done.done, 6);
        assert_eq!(done.skipped, [Skipped { path: other, reason: Reason::Left(Left::NoJpeg) }]);
        let size = |file: &PathBuf| fs::metadata(file).unwrap().len();
        assert_eq!(done.saved, 6 * (data.len() as u64 - size(&files[0])));
        assert_eq!(fs::metadata(&files[0]).unwrap().modified().unwrap(), time);
        assert_eq!(dir.all().len(), 7, "nothing is left lying about");
        let mut journal = Journal::open(&dir.path("undo.json"));
        journal.push(done.entry.unwrap()).unwrap();
        // One was worked on since then: it stays.
        fs::write(&files[2], b"worked on").unwrap();
        let left = journal.undo(&bin).unwrap().left;
        assert_eq!(left.iter().map(|s| s.path.clone()).collect::<Vec<_>>(), [files[2].clone()]);
        assert_eq!(fs::read(&files[0]).unwrap(), data);
        assert_eq!(fs::read(&files[2]).unwrap(), b"worked on");
        // Stopped before it began.
        let none = shrink(&files, &LOSSY, &bin, &AtomicBool::new(true), |_| {});
        assert!(none.stopped && none.entry.is_none());
    }

    #[test]
    fn a_heic_file() {
        let dir = Temp::new();
        let old = crate::blocks::tests::heic(640, 400);
        let rule = Rule { heic: true, ..LOSSY };
        assert_eq!(shrunk(&old, &LOSSY), Err(Left::Heic.into()));
        assert_eq!(shrunk(&old, &Rule { how: How::Lossless, ..rule }), Err(Left::Heic.into()));
        let new = shrunk(&old, &rule).unwrap();
        assert!(new.len() < old.len() * 9 / 10, "{} -> {}", old.len(), new.len());
        let path = dir.file("a.heic", &new);
        assert_eq!(mark_of(&path).unwrap().quality, Some(80));
        let taken = |path: &Path| crate::notes::Values::of_file(path).taken;
        assert_eq!(taken(&path), taken(&dir.file("b.heic", &old)));
        assert!(taken(&path).is_some_and(|taken| !taken.is_empty()));
        assert_eq!(shrunk(&new, &rule), Err(Left::Done.into()));
    }

    /// `cargo test --release -- --ignored --nocapture how_fine`: JPEG by both encoders, and HEIC, of the pictures in the
    /// folder that EXO_PICTURES names.
    #[test]
    #[ignore]
    fn how_fine_and_how_large() {
        let folder = std::env::var("EXO_PICTURES").expect("EXO_PICTURES");
        let files =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).filter(|path| is_jpeg(path));
        let files: Vec<PathBuf> = files.take(12).collect();
        let difference = |a: &[u8], b: &[u8]| {
            let sum: f64 = a.iter().zip(b).map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2)).sum();
            10.0 * (255.0 * 255.0 / (sum / a.len() as f64).max(1e-9)).log10()
        };
        let rgb = |data: &[u8]| turbojpeg::decompress(data, PixelFormat::RGB);
        for quality in [60u8, 75, 85, 95] {
            let mut lines = [(0usize, 0.0, 0u128); 3];
            for file in &files {
                let data = fs::read(file).unwrap();
                let Ok(old) = rgb(&data) else { continue };
                let mut add = |place: usize, made: Vec<u8>, pixels: &[u8], start: std::time::Instant| {
                    lines[place].0 += made.len();
                    lines[place].1 += difference(&old.pixels, pixels) / files.len() as f64;
                    lines[place].2 += start.elapsed().as_millis();
                };
                let start = std::time::Instant::now();
                let mut encoder = turbojpeg::Compressor::new().unwrap();
                encoder.set_quality(i32::from(quality)).unwrap();
                encoder.set_subsamp(turbojpeg::read_header(&data).unwrap().subsamp).unwrap();
                encoder.set_optimize(true).unwrap();
                encoder.set_progressive(true).unwrap();
                let made = encoder.compress_to_vec(old.as_deref()).unwrap();
                add(0, made.clone(), &rgb(&made).unwrap().pixels, start);
                let start = std::time::Instant::now();
                let made = recoded(&data, quality, &parts(&data).unwrap()).unwrap();
                add(1, made.clone(), &rgb(&made).unwrap().pixels, start);
                let start = std::time::Instant::now();
                let options = heifer::EncodeOptions::new().with_quality(heic_quality(quality));
                let made =
                    heifer::encode_rgb8(old.width as u32, old.height as u32, &old.pixels, &options).unwrap();
                let shown = heifer::decode_srgb_rgba8(&made, &heifer::Options::new()).unwrap().into_rgb8();
                add(2, made, &shown, start);
            }
            for (name, (size, fine, time)) in ["libjpeg-turbo", "jpegli", "HEIC"].iter().zip(lines) {
                println!("{quality}: {name:14} {:>6} KB  {fine:.2} dB  {time} ms", size / 1024);
            }
        }
    }
}
