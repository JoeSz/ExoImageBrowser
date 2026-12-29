// Our own store of small pictures, one SQLite file (thumbnails.db). For Windows and macOS, and for places without the
// shared store. It can be deleted at any time.

use super::{Cache, SIDES};
use crate::dirs::Entry;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, RgbaImage};
use rusqlite::{params, Connection, OptionalExtension};
use std::io::Cursor;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct OwnStore {
    db: Mutex<Connection>,
}

impl OwnStore {
    /// A damaged file is made anew: nothing in it is worth keeping.
    pub fn open(file: &Path) -> rusqlite::Result<OwnStore> {
        let db = Self::prepare(file).or_else(|_| {
            let _ = std::fs::remove_file(file);
            Self::prepare(file)
        })?;
        Ok(OwnStore { db: Mutex::new(db) })
    }

    fn prepare(file: &Path) -> rusqlite::Result<Connection> {
        let db = Connection::open(file)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = OFF;
             CREATE TABLE IF NOT EXISTS thumbs (
                 path TEXT NOT NULL, side INTEGER NOT NULL, modified INTEGER NOT NULL, size INTEGER NOT NULL,
                 added INTEGER NOT NULL, picture BLOB NOT NULL, PRIMARY KEY (path, side)
             ) WITHOUT ROWID;
             CREATE INDEX IF NOT EXISTS thumbs_added ON thumbs (added);",
        )?;
        Ok(db)
    }

    /// Removes the oldest ones until all together are not larger than `most` bytes.
    pub fn tidy(&self, most: u64) -> rusqlite::Result<usize> {
        let db = self.db.lock().expect("thumbs store");
        db.execute(
            "DELETE FROM thumbs WHERE (path, side) IN (
                 SELECT path, side FROM (
                     SELECT path, side, SUM(LENGTH(picture)) OVER (ORDER BY added DESC, path, side) AS together FROM thumbs
                 ) WHERE together > ?1)",
            params![i64::try_from(most).unwrap_or(i64::MAX)],
        )
    }
}

fn milliseconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// JPEG is a tenth of the size, PNG is only for pictures one can see through.
fn encoded(picture: &RgbaImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    if picture.pixels().all(|p| p.0[3] == 255) {
        let flat = DynamicImage::ImageRgba8(picture.clone()).into_rgb8();
        JpegEncoder::new_with_quality(&mut out, 88).encode_image(&flat).ok()?;
    } else {
        picture.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).ok()?;
    }
    Some(out)
}

impl Cache for OwnStore {
    fn read(&self, file: &Entry, side: u32) -> Option<RgbaImage> {
        let data: Vec<u8> = {
            let db = self.db.lock().expect("thumbs store");
            let mut question = db
                .prepare_cached(
                    "SELECT picture FROM thumbs WHERE path = ?1 AND side >= ?2 AND modified = ?3 AND size = ?4
                     ORDER BY side LIMIT 1",
                )
                .ok()?;
            let of =
                params![file.path.to_string_lossy(), side, milliseconds(file.modified), file.size as i64];
            question.query_row(of, |row| row.get(0)).optional().ok()??
        };
        Some(image::load_from_memory(&data).ok()?.into_rgba8())
    }

    fn write(&self, file: &Entry, side: u32, picture: &RgbaImage) {
        // (Nothing of an encrypted one is written down.)
        if crate::sealed::is_sealed(&file.path) {
            return;
        }
        let Some(data) = encoded(picture) else { return };
        let side = SIDES.into_iter().find(|s| *s >= side).unwrap_or(side);
        let db = self.db.lock().expect("thumbs store");
        let write = db.prepare_cached("INSERT OR REPLACE INTO thumbs VALUES (?1, ?2, ?3, ?4, ?5, ?6)");
        // (Not written: only slower the next time.)
        let _ = write.and_then(|mut write| {
            let modified = milliseconds(file.modified);
            let now = milliseconds(SystemTime::now());
            write.execute(params![file.path.to_string_lossy(), side, modified, file.size as i64, now, data])
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    fn entry(name: &str) -> Entry {
        Entry {
            path: name.into(),
            size: 7,
            modified: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            raw: None,
        }
    }

    #[test]
    fn there_and_back_until_the_file_changes() {
        let dir = Temp::new();
        let store = OwnStore::open(&dir.path("thumbnails.db")).unwrap();
        let glass = RgbaImage::from_fn(5, 3, |x, y| image::Rgba([x as u8 * 20, y as u8 * 20, 9, 100]));
        let solid = RgbaImage::from_pixel(64, 48, image::Rgba([200, 40, 10, 255]));
        store.write(&entry("glass.png"), 256, &glass);
        store.write(&entry("solid.jpg"), 256, &solid);
        assert_eq!(store.read(&entry("glass.png"), 256).as_ref(), Some(&glass));
        let again = store.read(&entry("solid.jpg"), 128).unwrap();
        assert_eq!(again.dimensions(), (64, 48));
        assert!(again.get_pixel(9, 9).0.iter().zip([200u8, 40, 10, 255]).all(|(a, b)| a.abs_diff(b) < 6));
        assert_eq!(store.read(&entry("solid.jpg"), 512), None);
        assert_eq!(store.read(&Entry { size: 8, ..entry("solid.jpg") }, 256), None);
        let later = Entry { modified: UNIX_EPOCH, ..entry("solid.jpg") };
        assert_eq!(store.read(&later, 256), None);
        // The new one takes the place of the old one.
        store.write(&later, 256, &glass);
        assert_eq!(store.read(&later, 256).as_ref(), Some(&glass));
        assert_eq!(store.read(&entry("solid.jpg"), 256), None);
    }

    #[test]
    fn a_damaged_store_is_made_anew_and_a_large_one_gets_smaller() {
        let dir = Temp::new();
        let file = dir.file("thumbnails.db", &[7; 9000]);
        let store = OwnStore::open(&file).unwrap();
        let picture = RgbaImage::from_pixel(64, 48, image::Rgba([1, 2, 3, 255]));
        for n in 0..6 {
            store.write(&entry(&format!("{n}.jpg")), 256, &picture);
            std::thread::sleep(Duration::from_millis(3));
        }
        let one = encoded(&picture).unwrap().len() as u64;
        assert_eq!(store.tidy(one * 6).unwrap(), 0);
        assert_eq!(store.tidy(one * 2).unwrap(), 4);
        assert!(store.read(&entry("3.jpg"), 256).is_none() && store.read(&entry("4.jpg"), 256).is_some());
    }
}
