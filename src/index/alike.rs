// Which pictures look the same? Each one gets a print: it is made tiny and grey, and at 256 places the same question is
// asked: is it brighter here than right beside it? Size, format and compression do not matter any more then. How many
// answers of two pictures are the same is how much they are alike; pictures that have nothing in common still share
// about half of them by chance. The colours and the shape have to fit, too.

use image::imageops::{resize, FilterType};
use image::RgbaImage;

const ACROSS: u32 = 16;
/// Differences of brightness up to this are noise.
const NOISE: i16 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Print {
    bits: [u64; 4],
    /// The colours of the four quarters.
    colours: [u8; 12],
    /// How much detail there is; only good for comparing pictures that look the same.
    pub sharp: f32,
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
        let tiny = resize(&grey, ACROSS + 1, ACROSS, FilterType::Triangle);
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
        let quarters = resize(&flat, 2, 2, FilterType::Triangle);
        let mut colours = [0; 12];
        colours.copy_from_slice(quarters.as_raw());
        let (mut steps, mut count) = (0u64, 0u64);
        for y in 0..grey.height() {
            for x in 1..grey.width() {
                let step = i64::from(grey.get_pixel(x, y).0[0]) - i64::from(grey.get_pixel(x - 1, y).0[0]);
                (steps, count) = (steps + (step * step) as u64, count + 1);
            }
        }
        Print { bits, colours, sharp: (steps as f64 / count.max(1) as f64).sqrt() as f32 }
    }

    pub fn to_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(48);
        self.bits.iter().for_each(|part| out.extend(part.to_le_bytes()));
        out.extend(self.colours);
        out.extend(self.sharp.to_le_bytes());
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Print> {
        let part = |i: usize| Some(u64::from_le_bytes(bytes.get(i * 8..i * 8 + 8)?.try_into().ok()?));
        Some(Print {
            bits: [part(0)?, part(1)?, part(2)?, part(3)?],
            colours: bytes.get(32..44)?.try_into().ok()?,
            sharp: f32::from_le_bytes(bytes.get(44..48)?.try_into().ok()?),
        })
    }

    /// How many of the 256 answers are different; None: more than `most`.
    fn apart(&self, other: &Print, most: u32) -> Option<u32> {
        let mut sum = 0;
        for (a, b) in self.bits.iter().zip(&other.bits) {
            sum += (a ^ b).count_ones();
            if sum > most {
                return None;
            }
        }
        Some(sum)
    }

    /// In percent. Only 100 is 100: what is nearly the same is 99.
    pub fn percent(&self, other: &Print) -> u8 {
        let apart = self.apart(other, 256).unwrap_or(256);
        if apart == 0 {
            100
        } else {
            (((256 - apart) as f32 / 2.56).round() as u8).min(99)
        }
    }

    fn is_alike(&self, other: &Print, percent: u8) -> bool {
        let missing = u32::from(100 - percent.min(100));
        if self.apart(other, missing * 256 / 100).is_none() {
            return false;
        }
        // The same drawing in other colours is another picture; a little is allowed for light and compression.
        let far: u32 = self.colours.iter().zip(&other.colours).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
        far / 12 <= 9 + missing * 2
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
}

impl Candidate {
    /// The larger, the better: what photo-describe says, then the most pixels, the sharpest, the largest file (the
    /// original, not one that was compressed again).
    fn worth(&self) -> (i64, u64, i64, u64) {
        let pixels = self.pixels.map_or(0, |(w, h)| u64::from(w) * u64::from(h));
        let sharp = self.print.map_or(0, |print| (print.sharp * 100.0) as i64);
        (i64::from(self.quality) * 10 - self.faults as i64, pixels, sharp, self.size)
    }

    fn fits(&self, other: &Candidate, percent: u8) -> bool {
        // Upright is not across; what was cut off a little may be there.
        let ratio = |c: &Candidate| c.pixels.map_or(1.0, |(w, h)| w as f32 / h.max(1) as f32);
        let (a, b) = (ratio(self), ratio(other));
        let shape = (a / b).max(b / a) < 1.12;
        shape && matches!((&self.print, &other.print), (Some(a), Some(b)) if a.is_alike(b, percent))
    }

    pub fn percent(&self, other: &Candidate) -> Option<u8> {
        Some(self.print?.percent(&other.print?))
    }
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
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let pairs = std::thread::scope(|scope| {
        let work = || {
            let mut found = Vec::new();
            loop {
                let start = next.fetch_add(64, std::sync::atomic::Ordering::Relaxed);
                if start >= all.len() {
                    return found;
                }
                for i in start..(start + 64).min(all.len()) {
                    let one = &all[i];
                    let others = all.iter().enumerate().skip(i + 1);
                    found.extend(others.filter(|(_, other)| one.fits(other, percent)).map(|(j, _)| (i, j)));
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
    members.sort_by_key(|i| (*i != best, std::cmp::Reverse(all[best].percent(&all[*i]).unwrap_or(0)), *i));
    members
}

/// Which pictures are like this one, the most similar first.
pub fn like(all: &[Candidate], one: usize, percent: u8) -> Vec<usize> {
    let mut found: Vec<usize> =
        (0..all.len()).filter(|i| *i != one && all[one].fits(&all[*i], percent)).collect();
    found.sort_by_key(|i| (std::cmp::Reverse(all[one].percent(&all[*i])), *i));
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
            assert_eq!(original.percent(&original), 100);
            let copy = Print::of(&as_jpeg(&photo(number, 150, 0.0), 40));
            assert!(original.percent(&copy) >= 95, "{number}: {}", original.percent(&copy));
            assert!(original.is_alike(&copy, 93), "{number}");
            for other in number + 1..12 {
                let percent = original.percent(&Print::of(&photo(other, 256, 0.0)));
                assert!(percent < 88, "{number} and {other}: {percent}");
            }
        }
        assert_eq!(Print::from_bytes(&[]), None);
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
        assert!(!Print::of(&red).is_alike(&Print::of(&blue), 90));
        // Nothing on it, but not the same colour.
        let plain =
            |c| Print::of(&DynamicImage::ImageRgb8(RgbImage::from_pixel(90, 60, Rgb(c))).into_rgba8());
        assert!(!plain([250, 250, 250]).is_alike(&plain([20, 20, 20]), 80));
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
            let mut print = Print { bits: [next(), next(), next(), next()], colours: [100; 12], sharp: 1.0 };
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
