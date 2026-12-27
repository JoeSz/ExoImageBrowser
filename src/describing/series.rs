// Pictures that were taken in one go: grouped, numbered, and the best one of each group marked (50-burst.sh and apply_groups of
// the script). No model is needed for it.

use crate::describe::{columns, find_again};
use rusqlite::{params, Connection, TransactionBehavior};
use std::collections::BTreeMap;
use std::path::Path;

/// So many seconds from one to the next at most.
const SECONDS: i64 = 2;

struct One {
    id: i64,
    path: String,
    /// What the camera says about its series.
    key: String,
    /// Seconds; only from the camera, not from the name of the file.
    taken: Option<i64>,
    score: f64,
    tags: Vec<String>,
    language: String,
    now: (i64, i64, i64),
}

fn words(language: &str) -> (&'static str, &'static str) {
    match language {
        "hu" => ("sorozat", "sorozat: legjobb"),
        "de" => ("serie", "serie: beste"),
        _ => ("burst", "burst: best"),
    }
}

/// Looks through all pictures of the database; returns how many have changed.
pub fn update(db: &mut Connection) -> rusqlite::Result<usize> {
    let known = columns(db)?;
    let mut folders: BTreeMap<String, Vec<One>> = BTreeMap::new();
    {
        let mut rows = db.prepare(
            "SELECT rowid, path, coalesce(burst_key, ''), taken, coalesce(date_src, ''), coalesce(quality, ''),
                 coalesce(issues, ''), coalesce(sharp, 0), coalesce(tags, ''), coalesce(lang, ''), coalesce(burst_id, 0),
                 coalesce(burst_best, 0), coalesce(burst_seq, 0) FROM photos",
        )?;
        let rows = rows.query_map([], |row| {
            let taken: Option<String> = row.get(3)?;
            let from_camera = row.get::<_, String>(4)? == "exif";
            let grade = match row.get::<_, String>(5)?.as_str() {
                "good" => 3.0,
                "poor" => 1.0,
                _ => 2.0,
            };
            let issues = row.get::<_, String>(6)?.split(';').filter(|issue| !issue.is_empty()).count();
            Ok(One {
                id: row.get(0)?,
                path: row.get(1)?,
                key: row.get(2)?,
                taken: taken.filter(|_| from_camera).and_then(|taken| {
                    let time =
                        chrono::NaiveDateTime::parse_from_str(taken.get(..19)?, "%Y:%m:%d %H:%M:%S").ok()?;
                    Some(time.and_utc().timestamp())
                }),
                score: grade * 1000.0 - issues as f64 * 100.0 + row.get::<_, f64>(7)? * 10.0,
                tags: row
                    .get::<_, String>(8)?
                    .split(';')
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .collect(),
                language: row.get(9)?,
                now: (row.get(10)?, row.get(11)?, row.get(12)?),
            })
        })?;
        for one in rows {
            let one = one?;
            let folder = Path::new(&one.path).parent().map(|folder| folder.to_string_lossy().into_owned());
            folders.entry(folder.unwrap_or_default()).or_default().push(one);
        }
    }
    let all = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut changed = 0;
    for pictures in folders.values_mut() {
        pictures.sort_by(|a, b| a.taken.cmp(&b.taken).then_with(|| a.path.cmp(&b.path)));
        let together = |a: &One, b: &One| {
            (!a.key.is_empty() && a.key == b.key)
                || a.taken.zip(b.taken).is_some_and(|(a, b)| (0..=SECONDS).contains(&(b - a)))
        };
        for group in pictures.chunk_by(together) {
            let best =
                (1..group.len()).fold(0, |best, i| if group[i].score > group[best].score { i } else { best });
            for (place, one) in group.iter().enumerate() {
                let new = if group.len() > 1 {
                    (group[0].id, i64::from(place == best), place as i64 + 1)
                } else {
                    (0, 0, 0)
                };
                let (member, first) = words(&one.language);
                let mut tags: Vec<String> =
                    one.tags.iter().filter(|t| *t != member && *t != first).cloned().collect();
                if new.0 > 0 {
                    tags.push(member.into());
                }
                if new.1 > 0 {
                    tags.push(first.into());
                }
                if new == one.now && tags == one.tags {
                    continue;
                }
                changed += 1;
                all.execute(
                    "UPDATE photos SET burst_id = ?2, burst_best = ?3, burst_seq = ?4 WHERE path = ?1",
                    params![one.path, new.0, new.1, new.2],
                )?;
                if tags != one.tags || new.0 != one.now.0 {
                    // (Only then there is something new for the other goals.)
                    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
                    all.execute(
                        "UPDATE photos SET tags = ?2, described = ?3 WHERE path = ?1",
                        params![one.path, tags.join(";"), now],
                    )?;
                }
                all.execute(
                    "DELETE FROM photo_tags WHERE path = ?1 AND tag IN (?2, ?3)",
                    [&one.path, member, first],
                )?;
                for tag in tags.iter().filter(|tag| *tag == member || *tag == first) {
                    all.execute(
                        "INSERT OR IGNORE INTO photo_tags (path, tag) VALUES (?1, ?2)",
                        [&one.path, tag],
                    )?;
                }
                find_again(&all, &known, &one.path)?;
            }
        }
    }
    all.commit()?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_in_one_go() {
        let dir = crate::ops::testing::Temp::new();
        let file = dir.path("photos.db");
        drop(crate::describing::store::Store::open(&file).unwrap());
        let mut db = Connection::open(&file).unwrap();
        let add = |path: &str, taken: &str, from: &str, quality: &str, key: &str, language: &str| {
            db.execute(
                "INSERT INTO photos (path, mtime, taken, date_src, quality, burst_key, lang, tags) VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, 'x')",
                [path, taken, from, quality, key, language],
            )
            .unwrap();
        };
        add("/a/1.jpg", "2024:07:15 14:03:20", "exif", "ok", "", "en");
        add("/a/2.jpg", "2024:07:15 14:03:22", "exif", "good", "", "hu");
        add("/a/3.jpg", "2024:07:15 14:03:24", "exif", "good", "", "en");
        add("/a/4.jpg", "2024:07:15 14:03:27", "exif", "ok", "", "en");
        // Another folder; a day that is only in the name; one series of the camera.
        add("/b/1.jpg", "2024:07:15 14:03:21", "exif", "ok", "", "en");
        add("/c/1.jpg", "2024:07:15 14:03:21", "filename", "ok", "", "en");
        add("/c/2.jpg", "2024:07:15 14:03:21", "filename", "ok", "", "en");
        add("/d/1.jpg", "2024:07:15 14:00:00", "exif", "ok", "k", "en");
        add("/d/2.jpg", "2024:07:15 15:00:00", "exif", "poor", "k", "en");
        assert_eq!(update(&mut db).unwrap(), 5);
        let row = |db: &Connection, path: &str| -> (i64, i64, i64, String) {
            db.query_row(
                "SELECT burst_id, burst_best, burst_seq, tags FROM photos WHERE path = ?1",
                [path],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap_or_default()
        };
        assert_eq!(row(&db, "/a/2.jpg"), (1, 1, 2, "x;sorozat;sorozat: legjobb".into()));
        assert_eq!(row(&db, "/a/3.jpg"), (1, 0, 3, "x;burst".into()));
        assert_eq!((row(&db, "/d/1.jpg").1, row(&db, "/d/2.jpg").2), (1, 2));
        assert_eq!(update(&mut db).unwrap(), 0);
        // One goes: the other one is no series any more.
        db.execute("DELETE FROM photos WHERE path = '/d/1.jpg'", []).unwrap();
        assert_eq!(update(&mut db).unwrap(), 1);
        assert_eq!(row(&db, "/d/2.jpg"), (0, 0, 0, "x".into()));
    }
}
