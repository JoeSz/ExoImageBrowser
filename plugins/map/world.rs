// The map that comes with the plugin: land, lakes, rivers and borders out of Natural Earth (public domain), made by tools/map-data.py, which
// also describes the file. Every point is kept as a place on the square map of the world (Mercator): 0 to 1 from the left and from the top.

use std::io::Read;
use std::sync::LazyLock;

pub const LAND: usize = 0;
pub const LAKES: usize = 1;
pub const RIVERS: usize = 2;
pub const BORDERS: usize = 3;

pub struct Line {
    /// From this zoom on it is worth being seen.
    pub from: u8,
    pub points: Vec<(f64, f64)>,
    /// Left, top, right, bottom.
    pub frame: [f64; 4],
}

/// Farther to the north and to the south the map would have no end.
const FARTHEST: f64 = 85.051_128;

pub fn place(lon: f64, lat: f64) -> (f64, f64) {
    let lat = lat.clamp(-FARTHEST, FARTHEST).to_radians();
    ((lon + 180.0) / 360.0, (1.0 - lat.tan().asinh() / std::f64::consts::PI) / 2.0)
}

pub static WORLD: LazyLock<[Vec<Line>; 4]> =
    LazyLock::new(|| read(include_bytes!("world.map")).unwrap_or_default());

struct Bytes(std::vec::IntoIter<u8>);

impl Bytes {
    fn number(&mut self) -> Option<u64> {
        let (mut value, mut at) = (0, 0);
        loop {
            let byte = self.0.next()?;
            value |= u64::from(byte & 127).checked_shl(at)?;
            at += 7;
            if byte < 128 {
                return Some(value);
            }
        }
    }

    fn step(&mut self) -> Option<i64> {
        let value = self.number()?;
        Some((value >> 1) as i64 ^ -((value & 1) as i64))
    }
}

fn read(file: &[u8]) -> Option<[Vec<Line>; 4]> {
    let mut plain = Vec::new();
    flate2::read::ZlibDecoder::new(file.strip_prefix(b"EXOMAP1\n")?).read_to_end(&mut plain).ok()?;
    let mut bytes = Bytes(plain.into_iter());
    let mut layers: [Vec<Line>; 4] = Default::default();
    for layer in &mut layers {
        for _ in 0..bytes.number()? {
            let from = bytes.0.next()?;
            let (mut lon, mut lat) = (0, 0);
            let mut points = Vec::new();
            let mut frame = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for _ in 0..bytes.number()? {
                lon += bytes.step()?;
                lat += bytes.step()?;
                let (x, y) = place(lon as f64 / 10_000.0, lat as f64 / 10_000.0);
                frame = [frame[0].min(x), frame[1].min(y), frame[2].max(x), frame[3].max(y)];
                points.push((x, y));
            }
            layer.push(Line { from, points, frame });
        }
    }
    Some(layers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_whole() {
        let counts = WORLD.each_ref().map(Vec::len);
        assert_eq!(counts, [6675, 2353, 3970, 7980]);
        for line in WORLD.iter().flatten() {
            assert!(line.points.len() > 1 && line.frame.iter().all(|edge| (-0.001..=1.001).contains(edge)));
        }
        assert!(read(b"EXOMAP1\nno").is_none() && read(b"").is_none());
    }

    #[test]
    fn places_on_the_map() {
        assert_eq!(place(0.0, 0.0), (0.5, 0.5));
        assert!(place(180.0, 0.0).0 == 1.0 && place(-180.0, 0.0).0 == 0.0);
        // The poles are cut off.
        assert!(place(0.0, 90.0).1.abs() < 1e-6 && (place(0.0, -90.0).1 - 1.0).abs() < 1e-6);
    }
}
