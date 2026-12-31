// When and where the pictures were taken: for the calendar and the map.

use super::{entry, words, Index};
use crate::dirs::Entry;
use rusqlite::params_from_iter;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Shot {
    pub file: Entry,
    /// "2024:07:15 14:03:22", as the camera wrote it.
    pub taken: Option<String>,
    pub stars: u8,
    /// What a model has said: 1 poor to 3 good; 0: nobody has looked.
    pub quality: u8,
    pub pixels: u64,
    /// Latitude and longitude.
    pub at: Option<(f64, f64)>,
}

impl Index {
    /// All of this folder and below it; None: all that there are.
    pub fn shots(&self, folder: Option<&Path>) -> rusqlite::Result<Vec<Shot>> {
        self.take_opened()?;
        let (condition, values) = self.conditions(folder, &[], false);
        let sql = format!(
            "SELECT i.path, i.size, i.modified, {}, i.rating, i.width, i.height, i.lat, i.lon, {} {} WHERE {condition} ORDER BY i.path",
            self.taken(),
            self.pd("quality"),
            self.from()
        );
        let mut rows = self.db.prepare(&sql)?;
        let shot = |row: &rusqlite::Row| {
            let number = |i: usize| row.get::<_, Option<i64>>(i).ok().flatten().unwrap_or(0).max(0) as u64;
            let degrees =
                |i: usize| row.get::<_, Option<f64>>(i).ok().flatten().filter(|value| value.is_finite());
            let quality: Option<String> = row.get(9).ok().flatten();
            let quality =
                quality.and_then(|code| words::QUALITY.iter().position(|(known, _)| *known == code));
            // (0, 0 is in the sea: a camera that did not know where it was.)
            let at = degrees(7).zip(degrees(8));
            let at = at.filter(|at| *at != (0.0, 0.0) && at.0.abs() <= 90.0 && at.1.abs() <= 180.0);
            Ok(Shot {
                file: entry(row, 0)?,
                taken: row.get::<_, Option<String>>(3).ok().flatten(),
                stars: number(4).min(5) as u8,
                quality: quality.map_or(0, |place| 3 - place.min(2) as u8),
                pixels: number(5) * number(6),
                at,
            })
        };
        let shots = rows.query_map(params_from_iter(values), shot)?.collect();
        shots
    }
}
