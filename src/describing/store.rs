// The database of photo-describe (photos.db) for describing: made if there is none, with the same tables and columns (db_init
// of the script), and a picture is kept as process_one keeps it: what was written by hand stays.

use super::answer::Answer;
use super::geo::Geo;
use super::translate::{Text, Translated};
use crate::describe::{columns, find_again, relate};
use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Name and kind of every column behind path, mtime, model and lang.
const COLUMNS: &str = "described TEXT, description TEXT, tags TEXT, dk_caption TEXT, kde_synced TEXT, kde_tags TEXT,
    kde_comment TEXT, file_synced TEXT, file_tags TEXT, file_desc TEXT, file_title TEXT, secs REAL, hash TEXT, own_kw TEXT,
    quality TEXT, issues TEXT, sharp REAL, bright REAL, contrast REAL, title TEXT, kind TEXT, people INTEGER, ocr_text TEXT,
    sensitive TEXT, taken TEXT, date_src TEXT, lat REAL, lon REAL, place TEXT, region TEXT, country TEXT, cc TEXT,
    place_src TEXT, burst_key TEXT, burst_id INTEGER, burst_best INTEGER, burst_seq INTEGER, dhash TEXT, sim_id INTEGER,
    sim_best INTEGER, sim_seq INTEGER, sim_dist INTEGER, camera TEXT, cats TEXT, file_meta TEXT, lang2 TEXT, title2 TEXT,
    description2 TEXT, tags2 TEXT, file_desc2 TEXT, file_title2 TEXT, file_desc1 TEXT, file_title1 TEXT, dk_caption2 TEXT,
    edited TEXT";

/// A described picture.
#[derive(Debug, Clone, Default)]
pub struct Described {
    pub path: PathBuf,
    pub mtime: i64,
    pub model: String,
    pub seconds: f64,
    pub answer: Answer,
    /// With those of the fields.
    pub tags: Vec<String>,
    /// What stands in the picture itself.
    pub own_words: Vec<String>,
    pub taken: String,
    /// "exif", "filename"
    pub taken_from: String,
    pub gps: Option<(f64, f64)>,
    pub camera: String,
    /// Sharpness, brightness and contrast, 0 to 1.
    pub measured: Option<[f64; 3]>,
    pub dhash: String,
    /// Of the picture without the texts in the file; "" = not known.
    pub hash: String,
}

pub struct Store {
    db: Connection,
    columns: Vec<String>,
}

impl Store {
    pub fn open(file: &Path) -> rusqlite::Result<Store> {
        if let Some(folder) = file.parent() {
            // (If that does not work, opening the file says why.)
            let _ = std::fs::create_dir_all(folder);
        }
        let new = !file.exists();
        let mut db = Connection::open(file)?;
        db.busy_timeout(Duration::from_secs(60))?;
        if new {
            db.execute_batch("PRAGMA journal_mode = WAL;")?;
        } else {
            before(file, &db)?;
        }
        let all = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        all.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS photos (path TEXT PRIMARY KEY, mtime INTEGER NOT NULL, model TEXT, lang TEXT, {COLUMNS});
             CREATE TABLE IF NOT EXISTS photo_tags (path TEXT NOT NULL, tag TEXT NOT NULL, PRIMARY KEY (path, tag));
             CREATE INDEX IF NOT EXISTS photo_tags_tag ON photo_tags (tag);
             CREATE VIRTUAL TABLE IF NOT EXISTS photos_fts USING fts5 (path UNINDEXED, description, tags,
                 tokenize = 'unicode61 remove_diacritics 2');"
        ))?;
        // One of an older version of the script.
        let known = columns(&all)?;
        for column in COLUMNS.split(',').map(str::trim) {
            let name = column.split(' ').next().unwrap_or(column);
            if !known.iter().any(|known| known == name) {
                all.execute_batch(&format!("ALTER TABLE photos ADD COLUMN {column}"))?;
            }
        }
        all.execute_batch("CREATE INDEX IF NOT EXISTS photos_hash ON photos (hash)")?;
        all.commit()?;
        let columns = columns(&db)?;
        Ok(Store { db, columns })
    }

    /// For encrypted pictures: nothing of it ever touches the disk.
    pub fn in_memory() -> rusqlite::Result<Store> {
        let store = Store::open(Path::new(":memory:"))?;
        store.db.execute_batch("PRAGMA temp_store = MEMORY;")?;
        Ok(store)
    }

    /// Only to look into it: nothing is made or changed.
    pub fn open_to_read(file: &Path) -> rusqlite::Result<Store> {
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(Duration::from_secs(5))?;
        Ok(Store { db, columns: vec![] })
    }

    /// The same picture is known under another name: moved there by another program, or a copy. False: it is not.
    pub fn take_over(&mut self, path: &Path, mtime: i64, hash: &str) -> rusqlite::Result<bool> {
        let Some(new) = path.to_str() else { return Ok(false) };
        let known: Vec<String> = {
            let mut rows =
                self.db.prepare("SELECT path FROM photos WHERE hash = ?1 AND path <> ?2 LIMIT 50")?;
            let rows = rows.query_map([hash, new], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        // One that is gone was moved. (A disk that is not there looks the same; the script does it this way, too.)
        let moved = known.iter().find(|old| !Path::new(old).exists());
        let Some(old) = moved.or(known.first()) else { return Ok(false) };
        relate(&mut self.db, old, new, moved.is_some())?;
        self.db.execute("UPDATE photos SET mtime = ?2 WHERE path = ?1", params![new, mtime])?;
        Ok(true)
    }

    /// The time of every picture when it was described.
    pub fn done(&self) -> rusqlite::Result<HashMap<PathBuf, i64>> {
        let mut rows = self.db.prepare("SELECT path, mtime FROM photos")?;
        let rows = rows.query_map([], |row| Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?)))?;
        rows.collect()
    }

    /// How long the last pictures took with this model; the one in the middle. None: never used.
    pub fn seconds(&self, model: &str) -> rusqlite::Result<Option<f64>> {
        let mut rows = self.db.prepare(
            "SELECT secs FROM (SELECT secs, described FROM photos WHERE model = ?1 AND secs > 0 ORDER BY described DESC LIMIT 200)
             ORDER BY secs",
        )?;
        let all: Vec<f64> = rows.query_map([model], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(all.get(all.len() / 2).copied())
    }

    pub fn db(&mut self) -> &mut Connection {
        &mut self.db
    }

    /// Gives the pictures with coordinates the names of their places; one that was only recognised in the picture has to go.
    /// Returns how many have changed.
    pub fn name_places(&mut self, geo: &Geo, wanted: impl Fn(&Path) -> bool) -> rusqlite::Result<usize> {
        type One = (String, f64, f64, String, String, String, String);
        let known: Vec<One> = {
            let mut rows = self.db.prepare(
                "SELECT path, lat, lon, coalesce(place, ''), coalesce(place_src, ''), coalesce(tags, ''),
                     coalesce(lang, '') FROM photos
                 WHERE lat IS NOT NULL AND lon IS NOT NULL AND instr(coalesce(edited, ''), ';tags;') = 0",
            )?;
            let rows = rows.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let word = |name: &str| name.replace(['|', '/', ';', ','], " ");
        let has = |tags: &str, name: &str| tags.split(';').any(|tag| tag == name);
        let all = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut changed = 0;
        for (path, lat, lon, old, from, tags, language) in known {
            if !wanted(Path::new(&path)) || (from == "gps" && !old.is_empty() && has(&tags, &word(&old))) {
                continue;
            }
            let Some(mut place) = geo.find(lat, lon) else { continue };
            place.country = super::geo::country(&place.code, &place.country, &language).to_string();
            let mut new: Vec<String> =
                tags.split(';').filter(|tag| !tag.is_empty()).map(str::to_string).collect();
            if from == "model" {
                new.retain(|tag| *tag != word(&old));
            }
            for name in [&place.name, &place.region, &place.country] {
                let name = word(name);
                if !name.is_empty() && !new.contains(&name) {
                    new.push(name);
                }
            }
            all.execute(
                "UPDATE photos SET place = ?2, region = ?3, country = ?4, cc = ?5, place_src = 'gps', tags = ?6, described = ?7
                 WHERE path = ?1",
                params![
                    path,
                    place.name,
                    place.region,
                    place.country,
                    place.code,
                    new.join(";"),
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string(),
                ],
            )?;
            all.execute(
                "DELETE FROM photo_tags WHERE path = ?1 AND NOT EXISTS (SELECT 1 FROM photos WHERE path = ?1
                     AND instr(';' || coalesce(tags, '') || ';' || coalesce(tags2, '') || ';', ';' || photo_tags.tag || ';'))",
                [&path],
            )?;
            for tag in &new {
                all.execute("INSERT OR IGNORE INTO photo_tags (path, tag) VALUES (?1, ?2)", [&path, tag])?;
            }
            find_again(&all, &self.columns, &path)?;
            changed += 1;
        }
        all.commit()?;
        Ok(changed)
    }

    /// English texts that are in no other language yet. (What was written by hand stays as it is, as in the script.)
    pub fn to_translate(&self, wanted: impl Fn(&Path) -> bool) -> rusqlite::Result<Vec<Text>> {
        let mut rows = self.db.prepare(
            "SELECT path, coalesce(title, ''), description, coalesce(tags, ''), coalesce(place, ''), coalesce(region, ''),
                 coalesce(country, '') FROM photos
             WHERE lang = 'en' AND coalesce(lang2, '') = '' AND coalesce(edited, '') = '' AND coalesce(description, '') <> ''
             ORDER BY path",
        )?;
        let rows = rows.query_map([], |row| {
            let place =
                |i: usize| row.get::<_, String>(i).map(|name| name.replace(['|', '/', ';', ','], " "));
            Ok(Text {
                path: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                tags: row
                    .get::<_, String>(3)?
                    .split(';')
                    .filter(|tag| !tag.is_empty())
                    .map(str::to_string)
                    .collect(),
                places: [place(4)?, place(5)?, place(6)?]
                    .into_iter()
                    .filter(|name| !name.is_empty())
                    .collect(),
            })
        })?;
        rows.filter(|text| text.as_ref().map_or(true, |text| wanted(Path::new(&text.path)))).collect()
    }

    /// The new language is the first one now, English the second.
    pub fn keep_translated(&mut self, old: &Text, new: &Translated, to: &str) -> rusqlite::Result<()> {
        let all = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // (Only if nobody has written something else in the meantime.)
        let changed = all.execute(
            "UPDATE photos SET lang = ?2, title = ?3, description = ?4, tags = ?5, lang2 = 'en', title2 = ?6, description2 = ?7,
                 tags2 = ?8, described = ?9
             WHERE path = ?1 AND lang = 'en' AND coalesce(edited, '') = '' AND description = ?7",
            params![
                old.path,
                to,
                new.title,
                new.description,
                new.tags.join(";"),
                old.title,
                old.description,
                new.others.join(";"),
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string(),
            ],
        )?;
        if changed > 0 {
            all.execute("DELETE FROM photo_tags WHERE path = ?1", [&old.path])?;
            for tag in new.tags.iter().chain(&new.others) {
                all.execute(
                    "INSERT OR IGNORE INTO photo_tags (path, tag) VALUES (?1, ?2)",
                    [&old.path, tag],
                )?;
            }
            find_again(&all, &self.columns, &old.path)?;
        }
        all.commit()
    }

    pub fn keep(&mut self, one: &Described) -> rusqlite::Result<()> {
        let Some(path) = one.path.to_str() else { return Ok(()) };
        let answer = &one.answer;
        // A place that was only recognised in the picture is marked: one from the GPS counts for more.
        let place_from = if answer.location.is_empty() { "" } else { "model" };
        let all = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // What was written by hand (`edited`: ";desc;title;tags;") stays.
        let kept = |group: &str, column: &str| {
            format!(
                "{column} = CASE WHEN instr(coalesce(photos.edited, ''), ';{group};') THEN photos.{column} ELSE excluded.{column} END"
            )
        };
        let by_hand: Vec<String> = [
            ("desc", "description"),
            ("title", "title"),
            ("tags", "tags"),
            ("taken", "taken"),
            ("taken", "date_src"),
            ("gps", "lat"),
            ("gps", "lon"),
        ]
        .into_iter()
        .map(|(group, column)| kept(group, column))
        .collect();
        // (A place that was looked up from the GPS stays; so does one of a GPS that was typed in.)
        let place = |column: &str| {
            format!(
                "{column} = CASE WHEN photos.place_src = 'gps' OR instr(coalesce(photos.edited, ''), ';gps;') THEN photos.{column}
                 ELSE excluded.{column} END"
            )
        };
        let places = ["place", "region", "country", "cc", "place_src"].map(place).join(", ");
        // The translation belongs to the old text.
        let second = [("title", "title2"), ("desc", "description2"), ("tags", "tags2")]
            .map(|(g, c)| kept(g, c))
            .join(", ");
        all.execute(
            &format!(
                "INSERT INTO photos (path, mtime, model, lang, described, description, tags, secs, hash, own_kw, quality, issues,
                     sharp, bright, contrast, title, kind, people, ocr_text, sensitive, taken, date_src, lat, lon, place, region,
                     country, cc, place_src, dhash, camera, cats, lang2, title2, description2, tags2)
                 VALUES (?1, ?2, ?3, 'en', ?4, ?5, ?6, ?7, ?28, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                     ?22, ?23, '', '', '', ?24, ?25, ?26, ?27, NULL, '', '', '')
                 ON CONFLICT (path) DO UPDATE SET mtime = excluded.mtime, model = excluded.model, lang = excluded.lang,
                     lang2 = excluded.lang2, described = excluded.described, secs = excluded.secs, hash = excluded.hash, own_kw = excluded.own_kw,
                     quality = excluded.quality, issues = excluded.issues, sharp = excluded.sharp, bright = excluded.bright,
                     contrast = excluded.contrast, kind = excluded.kind, people = excluded.people, ocr_text = excluded.ocr_text,
                     sensitive = excluded.sensitive, dhash = excluded.dhash, camera = excluded.camera, cats = excluded.cats,
                     {}, {places}, {second}",
                by_hand.join(", ")
            ),
            params![
                path,
                one.mtime,
                one.model,
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string(),
                answer.description,
                one.tags.join(";"),
                (one.seconds * 10.0).round() / 10.0,
                one.own_words.join(";"),
                answer.quality,
                answer.issues.join(";"),
                one.measured.map(|m| m[0]),
                one.measured.map(|m| m[1]),
                one.measured.map(|m| m[2]),
                answer.title,
                answer.kind,
                answer.people,
                answer.text,
                answer.sensitive.join(";"),
                one.taken,
                one.taken_from,
                one.gps.map(|gps| gps.0),
                one.gps.map(|gps| gps.1),
                answer.location,
                place_from,
                if one.dhash.is_empty() { "-" } else { &one.dhash },
                one.camera,
                answer.categories.join(";"),
                one.hash,
            ],
        )?;
        // The tags as they are now, whoever wrote them.
        let lists: (String, String) = all.query_row(
            "SELECT coalesce(tags, ''), coalesce(tags2, '') FROM photos WHERE path = ?1",
            [path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        all.execute("DELETE FROM photo_tags WHERE path = ?1", [path])?;
        for tag in lists.0.split(';').chain(lists.1.split(';')).filter(|tag| !tag.is_empty()) {
            all.execute("INSERT OR IGNORE INTO photo_tags (path, tag) VALUES (?1, ?2)", [path, tag])?;
        }
        find_again(&all, &self.columns, path)?;
        all.commit()
    }
}

/// The owner's database is copied once before this program changes anything in it.
fn before(file: &Path, db: &Connection) -> rusqlite::Result<()> {
    let mut copy = file.as_os_str().to_os_string();
    copy.push(".before-exoimagebrowser");
    let copy = PathBuf::from(copy);
    if !copy.exists()
        && db
            .prepare("SELECT path FROM photos LIMIT 1")
            .is_ok_and(|mut rows| rows.exists([]).unwrap_or(false))
    {
        db.execute("VACUUM INTO ?1", [copy.to_string_lossy()])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    fn one(path: &Path, title: &str) -> Described {
        let answer = Answer {
            title: title.into(),
            description: format!("{title} runs."),
            tags: vec!["dog".into()],
            location: "Lake Balaton".into(),
            ..Answer::default()
        };
        let tags = vec!["dog".into(), "july".into()];
        Described {
            path: path.into(),
            mtime: 7,
            model: "m".into(),
            seconds: 2.04,
            answer,
            tags,
            ..Described::default()
        }
    }

    #[test]
    fn a_new_one_and_what_was_written_by_hand() {
        let dir = Temp::new();
        let (file, photo) = (dir.path("d/photos.db"), dir.path("a.jpg"));
        let mut store = Store::open(&file).unwrap();
        store.keep(&one(&photo, "A dog")).unwrap();
        assert_eq!(store.done().unwrap().get(&photo), Some(&7));
        assert_eq!((store.seconds("m").unwrap(), store.seconds("x").unwrap()), (Some(2.0), None));
        let row = crate::describe::read(&file, &photo).unwrap();
        assert_eq!((row["title"].as_deref(), row["place_src"].as_deref()), (Some("A dog"), Some("model")));
        // Written by hand, then described again.
        store
            .db
            .execute_batch("UPDATE photos SET title = 'Bodri', edited = ';title;tags;', tags = 'mine'")
            .unwrap();
        store.keep(&one(&photo, "A cat")).unwrap();
        let row = crate::describe::read(&file, &photo).unwrap();
        assert_eq!(
            (row["title"].as_deref(), row["description"].as_deref()),
            (Some("Bodri"), Some("A cat runs."))
        );
        let tags: Vec<String> = {
            let mut rows = store.db.prepare("SELECT tag FROM photo_tags").unwrap();
            let rows = rows.query_map([], |row| row.get(0)).unwrap();
            rows.collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(tags, ["mine"]);
        // Moved by another program, and copied.
        store.db.execute_batch("UPDATE photos SET hash = 'ab'").unwrap();
        let (moved, copy) = (dir.file("moved.jpg", b"x"), dir.path("copy.jpg"));
        assert!(!store.take_over(&moved, 8, "cd").unwrap() && store.take_over(&moved, 8, "ab").unwrap());
        assert!(store.take_over(&copy, 9, "ab").unwrap());
        let done = store.done().unwrap();
        assert_eq!((done.len(), done.get(&moved), done.get(&copy)), (2, Some(&8), Some(&9)));
        store.db.execute("DELETE FROM photos_fts WHERE path = ?1", [copy.to_str().unwrap()]).unwrap();
        let found: i64 = store
            .db
            .query_row("SELECT count(*) FROM photos_fts WHERE photos_fts MATCH 'bodri balaton'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(found, 1);
    }

    #[test]
    fn places_get_their_names() {
        let dir = Temp::new();
        let (file, photo) = (dir.path("photos.db"), dir.path("a.jpg"));
        let mut store = Store::open(&file).unwrap();
        let mut dog = one(&photo, "A dog");
        dog.gps = Some((46.9076, 18.0465));
        dog.tags.push("Lake Balaton".into());
        store.keep(&dog).unwrap();
        let geo = Geo::open(&[crate::describing::geo::tests::small(&dir)]).unwrap();
        assert_eq!(store.name_places(&geo, |path| path.ends_with("b.jpg")).unwrap(), 0);
        assert_eq!(store.name_places(&geo, |_| true).unwrap(), 1);
        let row = crate::describe::read(&file, &photo).unwrap();
        assert_eq!((row["place"].as_deref(), row["cc"].as_deref()), (Some("Siófok"), Some("HU")));
        assert_eq!(row["tags"].as_deref(), Some("dog;july;Siófok;Somogy;Hungary"));
        assert_eq!(store.name_places(&geo, |_| true).unwrap(), 0);
        // Described again: the place stays, and its tags come back.
        store.keep(&dog).unwrap();
        assert_eq!(store.name_places(&geo, |_| true).unwrap(), 1);
    }

    #[test]
    fn one_of_an_older_version_is_copied_first() {
        let dir = Temp::new();
        let file = dir.path("photos.db");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(
            "CREATE TABLE photos (path TEXT PRIMARY KEY, mtime INTEGER NOT NULL, model TEXT, lang TEXT, description TEXT);
             INSERT INTO photos VALUES ('/x.jpg', 1, 'm', 'hu', 'Régi')",
        )
        .unwrap();
        drop(old);
        let mut store = Store::open(&file).unwrap();
        assert!(dir.path("photos.db.before-exoimagebrowser").is_file());
        store.keep(&one(Path::new("/y.jpg"), "New")).unwrap();
        assert_eq!(store.done().unwrap().len(), 2);
    }
}
