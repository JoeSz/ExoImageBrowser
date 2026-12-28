// Which pictures look the same? Each one gets a print: it is made tiny and grey, and at 256 places the same question is
// asked: is it brighter here than right beside it? Size, format and compression do not matter any more then. How many
// answers of two pictures are the same is how much they are alike; pictures that have nothing in common still share
// about half of them by chance. The colours and the shape have to fit, too.
// A copy that was turned is found as well: every picture also has the answers it would give when it is turned. Then both
// ways of comparing have to fit (this one turned, the other one turned), which are different questions: chance is rarer.

use image::imageops::{resize, rotate180, rotate270, rotate90, FilterType};
use image::{GrayImage, RgbaImage};

const ACROSS: u32 = 16;
/// Differences of brightness up to this are noise.
const NOISE: i16 = 1;
/// A print as it is kept. (Up to 0.13.0 it had only the first 48 bytes, without the turned ones.)
pub const BYTES: usize = 48 + 3 * 32;

type Bits = [u64; 4];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Print {
    bits: Bits,
    /// The same picture turned to the right by 90, 180 and 270 degrees; None: an older print, they are not known yet.
    turned: Option<[Bits; 3]>,
    /// The colours of the four quarters: above left and right, below left and right.
    colours: [u8; 12],
    /// How much detail there is; only good for comparing pictures that look the same.
    pub sharp: f32,
}

fn bits_of(grey: &GrayImage) -> Bits {
    let tiny = resize(grey, ACROSS + 1, ACROSS, FilterType::Triangle);
    let mut bits = [0; 4];
    for y in 0..ACROSS {
        for x in 0..ACROSS {
            let brightness = |x: u32| i16::from(tiny.get_pixel(x, y).0[0]);
            if brightness(x) > brightness(x + 1) + NOISE {
                let place = (y * ACROSS + x) as usize;
                bits[place / 64] |= 1 << (place % 64);
            }
        }
    }
    bits
}

/// How many of the 256 answers are different; None: more than `most`.
fn apart(one: &Bits, other: &Bits, most: u32) -> Option<u32> {
    let mut sum = 0;
    for (a, b) in one.iter().zip(other) {
        sum += (a ^ b).count_ones();
        if sum > most {
            return None;
        }
    }
    Some(sum)
}

/// Only 100 is 100: what is nearly the same is 99.
fn in_percent(apart: u32) -> u8 {
    if apart == 0 {
        100
    } else {
        (((256 - apart) as f32 / 2.56).round() as u8).min(99)
    }
}

impl Print {
    /// From a small picture (its longer side about 256).
    pub fn of(picture: &RgbaImage) -> Print {
        // What one can see through is white.
        let mut flat = image::RgbImage::new(picture.width(), picture.height());
        for (to, from) in flat.pixels_mut().zip(picture.pixels()) {
            let part = u32::from(from.0[3]);
            for c in 0..3 {
                to.0[c] = ((u32::from(from.0[c]) * part + 255 * (255 - part)) / 255) as u8;
            }
        }
        let grey = image::imageops::grayscale(&flat);
        let turned = [rotate90(&grey), rotate180(&grey), rotate270(&grey)].map(|grey| bits_of(&grey));
        let quarters = resize(&flat, 2, 2, FilterType::Triangle);
        let mut colours = [0; 12];
        colours.copy_from_slice(quarters.as_raw());
        // (Across and down: a turned copy is as sharp as the other one.)
        let (mut steps, mut count) = (0u64, 0u64);
        for (x, y, here) in grey.enumerate_pixels() {
            let before = [(x > 0).then(|| (x - 1, y)), (y > 0).then(|| (x, y - 1))];
            for (x, y) in before.into_iter().flatten() {
                let step = i64::from(here.0[0]) - i64::from(grey.get_pixel(x, y).0[0]);
                (steps, count) = (steps + (step * step) as u64, count + 1);
            }
        }
        let sharp = (steps as f64 / count.max(1) as f64).sqrt() as f32;
        Print { bits: bits_of(&grey), turned: Some(turned), colours, sharp }
    }

    pub fn to_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(BYTES);
        self.bits.iter().for_each(|part| out.extend(part.to_le_bytes()));
        out.extend(self.colours);
        out.extend(self.sharp.to_le_bytes());
        // (At the end: an older program still reads what is before.)
        self.turned.iter().flatten().flatten().for_each(|part| out.extend(part.to_le_bytes()));
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Print> {
        let part = |at: usize| Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?));
        let bits = |at: usize| Some([part(at)?, part(at + 8)?, part(at + 16)?, part(at + 24)?]);
        let turned = || Some([bits(48)?, bits(80)?, bits(112)?]);
        Some(Print {
            bits: bits(0)?,
            turned: turned(),
            colours: bytes.get(32..44)?.try_into().ok()?,
            sharp: f32::from_le_bytes(bytes.get(44..48)?.try_into().ok()?),
        })
    }

    /// How many answers are different when the other one is turned so many times by 90 degrees to the right. Turned, the
    /// worse one of the two ways counts.
    fn apart(&self, other: &Print, turns: usize, most: u32) -> Option<u32> {
        if turns == 0 {
            return apart(&self.bits, &other.bits, most);
        }
        let there = apart(&self.bits, &other.turned.as_ref()?[turns - 1], most)?;
        let back = apart(&self.turned.as_ref()?[3 - turns], &other.bits, most)?;
        Some(there.max(back))
    }

    /// The colours have to be the same, too: the same drawing in other ones is another picture. A little is allowed for
    /// light and compression.
    fn has_colours_of(&self, other: &Print, turns: usize, missing: u32) -> bool {
        // Where the quarters of the other one come from.
        let from = [[0, 1, 2, 3], [2, 0, 3, 1], [3, 2, 1, 0], [1, 3, 0, 2]][turns];
        let quarter = |i: usize| self.colours[i * 3..].iter().zip(&other.colours[from[i] * 3..]).take(3);
        let far: u32 = (0..4).flat_map(quarter).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
        far / 12 <= 9 + missing * 2
    }

    fn is_alike(&self, other: &Print, turns: usize, percent: u8) -> Option<u32> {
        let missing = u32::from(100 - percent.min(100));
        let apart = self.apart(other, turns, missing * 256 / 100)?;
        self.has_colours_of(other, turns, missing).then_some(apart)
    }
}

/// What is known about a picture for finding its group, and the best one in it.
#[derive(Debug, Clone, Default)]
pub struct Candidate {
    pub print: Option<Print>,
    /// Width and height.
    pub pixels: Option<(u32, u32)>,
    pub size: u64,
    /// From photo-describe: 3 good, 2 ok (or not described), 1 poor.
    pub quality: u8,
    pub faults: usize,
    /// Photos taken in one go; 0: none.
    pub burst: i64,
    /// The user has said that this is the best one.
    pub chosen: bool,
}

impl Candidate {
    /// The larger, the better: the user's own choice, what photo-describe says, then the most pixels, the sharpest, the largest file (the
    /// original, not one that was compressed again).
    fn worth(&self) -> (bool, i64, u64, i64, u64) {
        let pixels = self.pixels.map_or(0, |(w, h)| u64::from(w) * u64::from(h));
        let sharp = self.print.map_or(0, |print| (print.sharp * 100.0) as i64);
        (self.chosen, i64::from(self.quality) * 10 - self.faults as i64, pixels, sharp, self.size)
    }

    fn ratio(&self) -> f32 {
        self.pixels.map_or(1.0, |(w, h)| w.max(1) as f32 / h.max(1) as f32)
    }

    /// Whether they are alike, and how the other one is turned then (times 90 degrees). As they are counts first.
    fn fits(&self, other: &Candidate, percent: u8) -> Option<usize> {
        let (Some(one), Some(two)) = (&self.print, &other.print) else { return None };
        let (straight, across) = shapes(self.ratio(), other.ratio());
        [0, 2, 1, 3]
            .into_iter()
            .filter(|turns| if turns % 2 == 0 { straight } else { across })
            .find(|turns| one.is_alike(two, *turns, percent).is_some())
    }

    /// How much alike, and how the other one is turned (times 90 degrees to the right), so that they are the most alike.
    /// In a group two may not be much alike themselves: then as they are.
    pub fn compared(&self, other: &Candidate) -> Option<(u8, usize)> {
        let (one, two) = (self.print?, other.print?);
        let straight = one.apart(&two, 0, 256).unwrap_or(256);
        let turned = (1..4).filter_map(|turns| Some((one.is_alike(&two, turns, 80)?, turns)));
        // (Something without a direction is not turned: a little better is not enough.)
        let best = turned.min().filter(|(apart, _)| apart + 8 < straight);
        let (apart, turns) = best.unwrap_or((straight, 0));
        Some((in_percent(apart), turns))
    }
}

/// Whether two shapes are the same, and whether they are when one is turned: upright is only then like across. What was cut
/// off a little may be there.
#[inline(always)]
fn shapes(one: f32, other: f32) -> (bool, bool) {
    let same = |ratio: f32| ratio < 1.12 && ratio > 1.0 / 1.12;
    (same(one / other), same(one * other))
}

/// Half of the answers, close together in memory: with them nearly all of the pairs are out already.
struct Quick {
    /// No number: there is no print, nothing fits.
    ratio: f32,
    /// As it is, and turned three times.
    bits: [[u64; 2]; 4],
}

impl Quick {
    fn of(one: &Candidate) -> Quick {
        let half = |bits: Bits| [bits[1], bits[2]];
        let Some(print) = &one.print else { return Quick { ratio: f32::NAN, bits: [[0; 2]; 4] } };
        let [a, b, c] = print.turned.unwrap_or([print.bits; 3]);
        Quick { ratio: one.ratio(), bits: [print.bits, a, b, c].map(half) }
    }
}

/// Which of those behind this one may be like it.
#[inline(always)]
fn near(all: &[Quick], i: usize, most: u32, found: &mut Vec<usize>) {
    let one = &all[i];
    for (j, other) in all.iter().enumerate().skip(i + 1) {
        let (straight, across) = shapes(one.ratio, other.ratio);
        let close = |turns: usize| {
            let [a, b] = other.bits[turns];
            (one.bits[0][0] ^ a).count_ones() + (one.bits[0][1] ^ b).count_ones() <= most
        };
        if (straight && (close(0) || close(2))) || (across && (close(1) || close(3))) {
            found.push(j);
        }
    }
}

/// The same with the instruction that counts bits (every processor since about 2008 has it).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "popcnt")]
unsafe fn near_popcnt(all: &[Quick], i: usize, most: u32, found: &mut Vec<usize>) {
    near(all, i, most, found);
}

/// Groups of at least two, as places in `all`: in each the best one first, then the ones most like it. A group grows like
/// a chain: photos taken one after the other belong together, also when the last one is not much like the first.
pub fn groups(all: &[Candidate], percent: u8) -> Vec<Vec<usize>> {
    let mut chain = Chain::new(all.len());
    let mut bursts = std::collections::HashMap::new();
    for (i, one) in all.iter().enumerate().filter(|(_, one)| one.burst > 0) {
        chain.join(i, *bursts.entry(one.burst).or_insert(i));
    }
    // Every one with every one: that is quick enough for 100 000 when all cores help.
    let quick: Vec<Quick> = all.iter().map(Quick::of).collect();
    let most = u32::from(100 - percent.min(100)) * 256 / 100;
    #[allow(unused_mut)]
    let mut look: fn(&[Quick], usize, u32, &mut Vec<usize>) = near;
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("popcnt") {
        // SAFETY: this processor has the instruction.
        look = |all, i, most, found| unsafe { near_popcnt(all, i, most, found) };
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let pairs = std::thread::scope(|scope| {
        let work = || {
            let (mut found, mut maybe) = (Vec::new(), Vec::new());
            loop {
                let start = next.fetch_add(64, std::sync::atomic::Ordering::Relaxed);
                if start >= all.len() {
                    return found;
                }
                for i in start..(start + 64).min(all.len()) {
                    maybe.clear();
                    look(&quick, i, most, &mut maybe);
                    let fits = |j: &usize| all[i].fits(&all[*j], percent).is_some();
                    found.extend(maybe.iter().copied().filter(fits).map(|j| (i, j)));
                }
            }
        };
        let hands: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        hands.into_iter().flat_map(|hand| hand.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    for (i, j) in pairs {
        chain.join(i, j);
    }
    chain.groups().into_iter().map(|members| ordered(all, members)).collect()
}

/// Groups that are known already (files with the same content), the best first.
pub fn ordered(all: &[Candidate], mut members: Vec<usize>) -> Vec<usize> {
    let Some(best) = members.iter().copied().max_by_key(|i| (all[*i].worth(), std::cmp::Reverse(*i))) else {
        return members;
    };
    let percent = |i: usize| all[best].compared(&all[i]).map_or(0, |(percent, _)| percent);
    members.sort_by_cached_key(|i| (*i != best, std::cmp::Reverse(percent(*i)), *i));
    members
}

/// Which pictures are like this one, the most similar first.
pub fn like(all: &[Candidate], one: usize, percent: u8) -> Vec<usize> {
    let mut found: Vec<usize> =
        (0..all.len()).filter(|i| *i != one && all[one].fits(&all[*i], percent).is_some()).collect();
    let percent = |i: usize| all[one].compared(&all[i]).map_or(0, |(percent, _)| percent);
    found.sort_by_cached_key(|i| (std::cmp::Reverse(percent(*i)), *i));
    found
}

/// Joins what belongs together (union find).
struct Chain(Vec<usize>);

impl Chain {
    fn new(len: usize) -> Chain {
        Chain((0..len).collect())
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }

    /// In the order of their first member.
    fn groups(&mut self) -> Vec<Vec<usize>> {
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for i in 0..self.0.len() {
            let root = self.root(i);
            groups.entry(root).or_default().push(i);
        }
        groups.into_values().filter(|members| members.len() > 1).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage, Rgba};

    /// Something like a photo: soft hills and a few spots; every number is another one.
    fn photo(number: u32, width: u32, shift: f32) -> RgbaImage {
        let wave = |n: u32| ((number * 37 + n * 101) % 17) as f32 / 17.0 * 6.0 + 1.0;
        RgbaImage::from_fn(width, width * 2 / 3, |x, y| {
            let (x, y) = (x as f32 / width as f32 + shift, y as f32 / width as f32);
            let hills = (x * wave(1) * 3.0 + number as f32).sin() + (y * wave(2) * 4.0 + x * wave(3)).cos();
            let spots = (x * wave(4) * 5.0).sin() * (y * wave(5) * 5.0).cos();
            let light = ((hills + spots) / 3.0 * 100.0 + 128.0) as u8;
            Rgba([light, (light / 2).wrapping_add((number * 20) as u8 % 90), 255 - light, 255])
        })
    }

    fn as_jpeg(picture: &RgbaImage, quality: u8) -> RgbaImage {
        let mut out = Vec::new();
        let flat = DynamicImage::ImageRgba8(picture.clone()).into_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&flat).unwrap();
        image::load_from_memory(&out).unwrap().into_rgba8()
    }

    #[test]
    fn another_size_and_compression_do_not_matter() {
        for number in 1..12 {
            let original = Print::of(&photo(number, 256, 0.0));
            assert_eq!(Print::from_bytes(&original.to_bytes()), Some(original));
            assert_eq!(percent(&original, &original), 100);
            let copy = Print::of(&as_jpeg(&photo(number, 150, 0.0), 40));
            assert!(percent(&original, &copy) >= 95, "{number}: {}", percent(&original, &copy));
            assert!(original.is_alike(&copy, 0, 93).is_some(), "{number}");
            for other in number + 1..12 {
                let percent = percent(&original, &Print::of(&photo(other, 256, 0.0)));
                assert!(percent < 88, "{number} and {other}: {percent}");
            }
        }
        assert_eq!(Print::from_bytes(&[]), None);
    }

    fn percent(one: &Print, other: &Print) -> u8 {
        in_percent(one.apart(other, 0, 256).unwrap())
    }

    /// A smaller copy, turned so many times to the right and saved again.
    fn turned(number: u32, turns: usize) -> Candidate {
        let picture = as_jpeg(&photo(number, 200, 0.0), 60);
        let picture = match turns {
            1 => rotate90(&picture),
            2 => rotate180(&picture),
            3 => rotate270(&picture),
            _ => picture,
        };
        let pixels = Some((picture.width() * 10, picture.height() * 10));
        Candidate { print: Some(Print::of(&picture)), pixels, quality: 2, ..Candidate::default() }
    }

    #[test]
    fn turned_copies_are_found() {
        for number in 1..12 {
            let original = candidate(number, 0.0, (3000, 2000), 900);
            for turns in 0..4 {
                let copy = turned(number, turns);
                // Turned to the right means: the other way round it is back again.
                let back = (4 - turns) % 4;
                assert_eq!(original.fits(&copy, 92), Some(back), "{number}, {turns}");
                assert_eq!(copy.fits(&original, 92), Some(turns), "{number}, {turns}");
                let (percent, how) = original.compared(&copy).unwrap();
                assert!(percent >= 94 && how == back, "{number}, {turns}: {percent} {how}");
                assert_eq!(copy.compared(&original), Some((percent, turns)));
                for other in (1..12).filter(|other| *other != number) {
                    assert_eq!(original.fits(&turned(other, turns), 88), None, "{number}, {other}, {turns}");
                }
            }
        }
        // One of a group, whatever way it lies.
        let all: Vec<Candidate> = (0..4).map(|turns| turned(3, turns)).chain([turned(4, 1)]).collect();
        assert_eq!(groups(&all, 92).iter().map(Vec::len).collect::<Vec<_>>(), [4]);
        // A print of an older version: as before, only not turned.
        let old = Print::from_bytes(&turned(3, 0).print.unwrap().to_bytes()[..48]).unwrap();
        let old = Candidate { print: Some(old), ..turned(3, 0) };
        assert_eq!((old.fits(&all[0], 92), old.fits(&all[2], 92)), (Some(0), None));
        assert_eq!(old.compared(&all[0]).map(|(_, turns)| turns), Some(0));
        // Nothing on it: it lies as it lies.
        let plain = DynamicImage::ImageRgb8(RgbImage::from_pixel(90, 90, Rgb([250; 3]))).into_rgba8();
        let plain = Candidate { print: Some(Print::of(&plain)), ..Candidate::default() };
        assert_eq!((plain.fits(&plain, 95), plain.compared(&plain)), (Some(0), Some((100, 0))));
    }

    #[test]
    fn other_colours_are_another_picture() {
        let picture = photo(3, 200, 0.0);
        let mut red = picture.clone();
        red.pixels_mut().for_each(|p| p.0 = [p.0[0], p.0[0] / 3, p.0[0] / 3, 255]);
        let blue = {
            let mut blue = picture;
            blue.pixels_mut().for_each(|p| p.0 = [p.0[0] / 3, p.0[0] / 3, p.0[0], 255]);
            blue
        };
        assert_eq!(Print::of(&red).is_alike(&Print::of(&blue), 0, 90), None);
        // Nothing on it, but not the same colour.
        let plain =
            |c| Print::of(&DynamicImage::ImageRgb8(RgbImage::from_pixel(90, 60, Rgb(c))).into_rgba8());
        assert_eq!(plain([250, 250, 250]).is_alike(&plain([20, 20, 20]), 0, 80), None);
    }

    fn candidate(number: u32, shift: f32, pixels: (u32, u32), size: u64) -> Candidate {
        let print = Some(Print::of(&photo(number, 256, shift)));
        Candidate { print, pixels: Some(pixels), size, quality: 2, ..Candidate::default() }
    }

    #[test]
    fn groups_begin_with_the_best() {
        let mut all = vec![
            candidate(1, 0.0, (1500, 1000), 300),
            candidate(2, 0.0, (3000, 2000), 900),
            candidate(1, 0.0, (3000, 2000), 900),
            candidate(1, 0.004, (3000, 2000), 950),
            candidate(5, 0.0, (3000, 2000), 900),
            // The same, but upright.
            candidate(2, 0.0, (2000, 3000), 900),
            Candidate { size: 5, ..Candidate::default() },
        ];
        let found = groups(&all, 92);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0][0] == 3 || found[0][0] == 2, "not the small one: {found:?}");
        assert_eq!(found[0].len(), 3);
        // What photo-describe says counts more; and a series belongs together, whatever it looks like.
        all[0].quality = 3;
        (all[4].burst, all[1].burst) = (7, 7);
        let found = groups(&all, 92);
        assert_eq!((found.len(), found[0][0]), (2, 0));
        assert_eq!(found[1].len(), 2);
        // What the user says counts most, however small it is.
        all[3].chosen = true;
        assert_eq!(groups(&all, 92)[0][0], 3);
        all[3].chosen = false;
        assert_eq!(like(&all, 2, 92).len(), 2);
        assert!(like(&all, 6, 80).is_empty() && groups(&[], 90).is_empty());
    }

    /// `cargo test --release -- --ignored --nocapture groups_of_a_hundred_thousand`
    #[test]
    #[ignore]
    fn groups_of_a_hundred_thousand() {
        let mut number = 1u64;
        let mut next = || {
            number = number.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            number ^ (number >> 29)
        };
        let mut all = Vec::new();
        for _ in 0..50_000 {
            let mut bits = || [next(), next(), next(), next()];
            let turned = Some([bits(), bits(), bits()]);
            let mut print = Print { bits: bits(), turned, colours: [100; 12], sharp: 1.0 };
            for _ in 0..2 {
                all.push(Candidate {
                    print: Some(print),
                    pixels: Some((3, 2)),
                    quality: 2,
                    ..Candidate::default()
                });
                print.bits[1] ^= 0b1011 << (next() % 60);
            }
        }
        for percent in [100, 95, 90, 80] {
            let start = std::time::Instant::now();
            let found = groups(&all, percent).len();
            println!("{percent} %: {found} groups in {} ms", start.elapsed().as_millis());
        }
    }
}
