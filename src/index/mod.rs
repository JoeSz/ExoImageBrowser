// The index: one SQLite file (index.db) with what is known about every picture in the watched folders. It is only for
// searching and can be made anew at any time; what counts is in the files themselves. The database of photo-describe is
// only read through the same connection; describe.rs writes into it.
// Of encrypted pictures only the names are in the file. What a password has opened is laid over it in the memory (`take_opened`), so that
// these pictures are found like all others until the program ends.
//
// Table `images`: `path`, `dir` (its folder), `root` (the watched folder), `size`, `modified` (nanoseconds since 1970),
// `width`, `height`, `taken` ("2024:07:15 14:03:22"), `camera`, `lat`, `lon`, `title`, `description`, `tags` (parted by
// ;), `rating`, `words` (all of the texts without accents and capitals, for searching), `done` (0: the file was not
// looked into yet), `print` (what it looks like, see alike.rs; empty: there is none), `sum` (SHA-256 of the file, only of
// files whose size is not the only one), `seconds` (how long a video is).

pub mod alike;
pub mod details;
pub mod keeper;
pub mod names;
pub mod query;
pub mod shots;
pub mod words;

use crate::decode;
use crate::dirs::{self, Entry};
use crate::sealed;
use alike::{Candidate, Print};
use details::Details;
use query::{Field, Term};
use rusqlite::functions::FunctionFlags;
use rusqlite::types::Value;
use rusqlite::{
    params, params_from_iter, Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior,
};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use words::fold;

/// Counts the changes of the table; an older file is made anew.
const VERSION: i64 = 1;

/// The backup of the owner's AI models lies here: never touched, whatever the settings say.
const PROTECTED: &str = "_temp/AI-Models";

pub struct Index {
    db: Connection,
    /// The columns of `photos` of photo-describe; empty: there is no such database.
    described: HashSet<String>,
    /// Its table for searching texts is there.
    fts: bool,
    /// The encrypted pictures that are open: which state of them is laid over the file (`sealed::version`), and whether some are in it.
    opened: Cell<(u64, bool)>,
}

/// What a model has said about encrypted pictures, under the names of photo-describe.
const SAID: [&str; 14] = [
    "path",
    "title",
    "description",
    "tags",
    "tags2",
    "cats",
    "issues",
    "kind",
    "quality",
    "place",
    "region",
    "country",
    "ocr_text",
    "people",
];

/// What is looked for, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    /// With everything below; None: everywhere.
    pub folder: Option<PathBuf>,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Found {
    pub files: Vec<Entry>,
    /// Only when pictures that are alike were looked for: the files are in the order of their groups then.
    pub alike: HashMap<PathBuf, Like>,
    pub pixels: HashMap<PathBuf, Option<(u32, u32)>>,
    /// Nothing fits exactly; these are only similar (see names.rs).
    pub similar: bool,
}

/// Pictures that are alike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Likeness {
    /// Only those like this one; None: groups of all.
    pub to: Option<PathBuf>,
    /// At least so much, 80 to 100.
    pub percent: u8,
    /// Only files with the same content.
    pub exact: bool,
    /// RAW + JPEG are one.
    pub join_raw: bool,
    /// These are the best ones of their groups, whatever they look like: the user has said so.
    pub best: BTreeSet<PathBuf>,
}

/// The place of a picture among those that are alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Like {
    pub group: usize,
    /// The one the others are measured with: the best of its group, or the one that was asked for.
    pub first: bool,
    /// None: the same file, byte for byte.
    pub percent: Option<u8>,
    /// It is the same picture, but it lies another way.
    pub turned: bool,
    /// It is the best one because the user has said so.
    pub chosen: bool,
}

/// A line of the filters: a field, one of its values (perhaps a code) and how many pictures have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub field: Field,
    pub value: String,
    pub count: usize,
}

type Condition = (String, Vec<Value>);

fn nanoseconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(0))
}

/// Where a path begins that lies below this folder.
fn below(folder: &str) -> String {
    format!("{}{MAIN_SEPARATOR}", folder.trim_end_matches(MAIN_SEPARATOR))
}

fn text(path: &Path) -> Option<&str> {
    // (Names that are no text cannot be kept; they are rare and only missing in searches.)
    path.to_str()
}

/// Folders the index stays out of: hidden ones, the names in the settings, and what is protected.
pub fn is_left_out(folder: &Path, exclude: &[String]) -> bool {
    let protected = folder.ancestors().any(|above| above.ends_with(PROTECTED));
    let named = exclude.iter().any(|name| !name.trim().is_empty() && folder.ends_with(name.trim()));
    protected || named || crate::dirs::name_of(folder).starts_with('.')
}

/// Endings that mean the same kind of file.
fn endings(typed: &str) -> Vec<&str> {
    let alike: &[&[&str]] = &[&["jpg", "jpeg", "jpe"], &["tif", "tiff"], &["heic", "heif"]];
    alike.iter().find(|all| all.contains(&typed)).map_or(vec![typed], |all| all.to_vec())
}

/// This file will never be an index again (and not only now, because it is in use or the disk is full).
fn is_useless(error: &rusqlite::Error) -> bool {
    match error {
        rusqlite::Error::SqliteFailure(error, _) => {
            matches!(error.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt | ErrorCode::Unknown)
        }
        _ => true,
    }
}

impl Index {
    pub fn open(file: &Path, describe: Option<&Path>) -> rusqlite::Result<Index> {
        if let Some(folder) = file.parent() {
            // (If that does not work, opening the file says why.)
            let _ = std::fs::create_dir_all(folder);
        }
        // The window and the thread that fills it open it at the same moment: one after the other.
        static ONE: Mutex<()> = Mutex::new(());
        let alone = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
        // Damaged, or of an older version: made anew, nothing in it is worth keeping. (Not when it is only in use.)
        let db = Self::prepare(file).or_else(|error| {
            if !is_useless(&error) {
                return Err(error);
            }
            for ending in ["", "-wal", "-shm"] {
                let mut name = file.as_os_str().to_os_string();
                name.push(ending);
                let _ = std::fs::remove_file(PathBuf::from(name));
            }
            Self::prepare(file)
        })?;
        drop(alone);
        let mut index = Index { db, described: HashSet::new(), fts: false, opened: Cell::new((0, false)) };
        if let Some(describe) = describe.filter(|path| path.is_file()) {
            if let Err(error) = index.attach(describe) {
                eprintln!("exoimagebrowser: {} cannot be read: {error}", describe.display());
                let _ = index.db.execute_batch("DETACH DATABASE pd");
                index.described.clear();
            }
        }
        Ok(index)
    }

    fn prepare(file: &Path) -> rusqlite::Result<Connection> {
        let db = Connection::open(file)?;
        db.busy_timeout(Duration::from_secs(10))?;
        // (What lies over it must never come to the disk.)
        db.execute_batch("PRAGMA temp_store = MEMORY;")?;
        let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
        db.create_scalar_function("fold", 1, flags, |call| Ok(fold(call.get_raw(0).as_str().unwrap_or(""))))?;
        db.create_scalar_function("similar", 2, flags, |call| {
            let text = |i: usize| call.get_raw(i).as_str().unwrap_or("");
            Ok(names::similar(text(0), text(1)))
        })?;
        let is_video = |path: &str| decode::is_video(Path::new(path));
        db.create_scalar_function("is_video", 1, flags, move |call| {
            Ok(is_video(call.get_raw(0).as_str().unwrap_or("")))
        })?;
        let version = |db: &Connection| db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0));
        if ![0, VERSION].contains(&version(&db)?) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        // (From here on nobody else changes it, another program neither.)
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; BEGIN IMMEDIATE;")?;
        let mut columns = db.prepare("SELECT name FROM pragma_table_info('images')")?;
        let known: rusqlite::Result<HashSet<String>> = columns.query_map([], |row| row.get(0))?.collect();
        drop(columns);
        let known = known?;
        // New columns since the first version; everything else stays.
        for (column, kind) in [("print", "BLOB"), ("sum", "BLOB"), ("seconds", "REAL")] {
            if !known.is_empty() && !known.contains(column) {
                db.execute(&format!("ALTER TABLE images ADD COLUMN {column} {kind}"), [])?;
                if column == "seconds" {
                    // Nothing was known about the videos: they are looked into once more.
                    db.execute("UPDATE images SET done = 0 WHERE is_video(path)", [])?;
                }
            }
        }
        db.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS images (
                 id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, dir TEXT NOT NULL, root TEXT NOT NULL,
                 size INTEGER NOT NULL, modified INTEGER NOT NULL, width INTEGER, height INTEGER, taken TEXT,
                 camera TEXT, lat REAL, lon REAL, title TEXT, description TEXT, tags TEXT,
                 rating INTEGER NOT NULL DEFAULT 0, words TEXT NOT NULL DEFAULT '', done INTEGER NOT NULL DEFAULT 0,
                 print BLOB, sum BLOB, seconds REAL
             );
             CREATE INDEX IF NOT EXISTS images_dir ON images (dir);
             CREATE INDEX IF NOT EXISTS images_done ON images (done);
             PRAGMA user_version = {VERSION};
             COMMIT;"
        ))?;
        Ok(db)
    }

    /// Only for reading: photo-describe may be writing at the same time.
    fn attach(&mut self, describe: &Path) -> rusqlite::Result<()> {
        let path = describe.to_string_lossy().replace('\\', "/");
        let path = path.replace('%', "%25").replace('?', "%3f").replace('#', "%23");
        let slash = if path.starts_with('/') { "" } else { "/" };
        self.db.execute("ATTACH DATABASE ?1 AS pd", [format!("file:{slash}{path}?mode=ro")])?;
        let mut columns = self.db.prepare("SELECT name FROM pragma_table_info('photos', 'pd')")?;
        let columns: rusqlite::Result<HashSet<String>> = columns.query_map([], |row| row.get(0))?.collect();
        self.described = columns?;
        if !self.described.contains("path") {
            return Err(rusqlite::Error::InvalidQuery);
        }
        self.fts =
            self.db.prepare("SELECT path FROM pd.photos_fts WHERE photos_fts MATCH 'a' LIMIT 1").is_ok();
        Ok(())
    }

    /// How many pictures photo-describe knows; None: there is no such database.
    pub fn count_described(&self) -> Option<usize> {
        (!self.described.is_empty())
            .then(|| self.db.query_row("SELECT count(*) FROM pd.photos", [], |row| row.get::<_, i64>(0)).ok())
            .flatten()
            .map(|n| n as usize)
    }

    // ---------- filling it ----------

    /// The pictures of one folder: new and changed ones are to be looked into, the others that are gone go here, too.
    /// True: something is different now.
    pub fn set_folder(&mut self, root: &Path, dir: &Path, files: &[Entry]) -> rusqlite::Result<bool> {
        let (Some(root_text), Some(dir_text)) = (text(root), text(dir)) else { return Ok(false) };
        let mut known: HashMap<String, (i64, i64)> = {
            let mut rows =
                self.db.prepare_cached("SELECT path, size, modified FROM images WHERE dir = ?1")?;
            let rows = rows.query_map([dir_text], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut news = Vec::new();
        for file in files {
            let Some(path) = text(&file.path) else { continue };
            if known.remove(path) != Some((file.size as i64, nanoseconds(file.modified))) {
                news.push((path, file));
            }
        }
        if news.is_empty() && known.is_empty() {
            return Ok(false);
        }
        let all = self.writing()?;
        for (path, file) in news {
            all.prepare_cached(
                "INSERT INTO images (path, dir, root, size, modified, words) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (path) DO UPDATE SET dir = ?2, root = ?3, size = ?4, modified = ?5, done = 0,
                     print = NULL, sum = NULL",
            )?
            .execute(params![
                path,
                dir_text,
                root_text,
                file.size as i64,
                nanoseconds(file.modified),
                name_words(root, &file.path)
            ])?;
        }
        for path in known.keys() {
            all.prepare_cached("DELETE FROM images WHERE path = ?1")?.execute([path])?;
        }
        all.commit()?;
        Ok(true)
    }

    /// All or nothing. It is the only one that writes from the start on: one that reads first and writes then fails at once
    /// when somebody else has written in between.
    fn writing(&mut self) -> rusqlite::Result<Transaction<'_>> {
        self.db.transaction_with_behavior(TransactionBehavior::Immediate)
    }

    /// Folders of this root the index has pictures of.
    pub fn folders_of(&self, root: &Path) -> rusqlite::Result<Vec<PathBuf>> {
        let mut rows = self.db.prepare("SELECT DISTINCT dir FROM images WHERE root = ?1")?;
        let rows = rows.query_map([text(root)], |row| row.get::<_, String>(0))?;
        rows.map(|dir| dir.map(PathBuf::from)).collect()
    }

    pub fn roots(&self) -> rusqlite::Result<Vec<PathBuf>> {
        let mut rows = self.db.prepare("SELECT DISTINCT root FROM images")?;
        let rows = rows.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|root| root.map(PathBuf::from)).collect()
    }

    /// Forgets a file, or a folder with everything below.
    pub fn forget(&self, path: &Path) -> rusqlite::Result<usize> {
        let Some(path) = text(path) else { return Ok(0) };
        self.db.execute(
            "DELETE FROM images WHERE path = ?1 OR dir = ?1 OR substr(dir, 1, length(?2)) = ?2",
            params![path, below(path)],
        )
    }

    /// Something was written into this file, but not into its picture.
    pub fn look_again(&self, path: &Path) -> rusqlite::Result<()> {
        let (Some(path), Ok(meta)) = (text(path), std::fs::metadata(path)) else { return Ok(()) };
        let modified = meta.modified().map_or(0, nanoseconds);
        self.db
            .execute(
                "UPDATE images SET done = 0, sum = NULL, size = ?2, modified = ?3 WHERE path = ?1",
                params![path, meta.len() as i64, modified],
            )
            .map(|_| ())
    }

    pub fn clear(&self) -> rusqlite::Result<()> {
        self.db.execute_batch("DELETE FROM images; VACUUM;")
    }

    /// A file or a folder has a new place; what is known stays. `root`: the watched folder of the new place, None: it
    /// is in none.
    pub fn moved(&mut self, was: &Path, now: &Path, root: Option<&Path>) -> rusqlite::Result<()> {
        let (Some(root), Some(old), Some(new)) = (root, text(was), text(now)) else {
            self.forget(was)?;
            return Ok(());
        };
        let rows: Vec<(i64, String)> = {
            let mut rows = self
                .db
                .prepare("SELECT id, path FROM images WHERE path = ?1 OR substr(path, 1, length(?2)) = ?2")?;
            let rows = rows.query_map(params![old, below(old)], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let all = self.writing()?;
        for (id, path) in rows {
            let path = PathBuf::from(format!("{new}{}", &path[old.len()..]));
            all.execute("DELETE FROM images WHERE path = ?1 AND id <> ?2", params![text(&path), id])?;
            all.execute(
                "UPDATE images SET path = ?1, dir = ?2, root = ?3,
                     words = ?4 || fold(' ' || coalesce(title, '') || ' ' || coalesce(description, '') || ' ' || coalesce(tags, ''))
                 WHERE id = ?5",
                params![text(&path), path.parent().and_then(text), text(root), name_words(root, &path), id],
            )?;
        }
        all.commit()
    }

    /// The next pictures that were not looked into, after the one with this number.
    pub fn to_read(&self, after: i64, most: usize) -> rusqlite::Result<Vec<(i64, PathBuf)>> {
        let mut rows = self
            .db
            .prepare_cached("SELECT id, path FROM images WHERE done = 0 AND id > ?1 ORDER BY id LIMIT ?2")?;
        let rows =
            rows.query_map(params![after, most as i64], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?;
        rows.map(|row| row.map(|(id, path)| (id, PathBuf::from(path)))).collect()
    }

    pub fn set_details(&mut self, details: &[(i64, Details)]) -> rusqlite::Result<()> {
        let all = self.writing()?;
        for (id, known) in details {
            let texts = format!(" {} {} {}", known.title, known.description, known.tags.join(" "));
            let (root, path): (String, String) =
                match all.query_row("SELECT root, path FROM images WHERE id = ?1", [id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                }) {
                    Ok(found) => found,
                    // (It went away in between.)
                    Err(rusqlite::Error::QueryReturnedNoRows) => continue,
                    Err(error) => return Err(error),
                };
            all.prepare_cached(
                "UPDATE images SET width = ?2, height = ?3, taken = ?4, camera = ?5, lat = ?6, lon = ?7, title = ?8,
                     description = ?9, tags = ?10, rating = ?11, words = ?12, seconds = ?13, done = 1 WHERE id = ?1",
            )?
            .execute(params![
                id,
                known.size.map(|s| s.0),
                known.size.map(|s| s.1),
                known.taken,
                known.camera,
                known.gps.map(|g| g.0),
                known.gps.map(|g| g.1),
                known.title,
                known.description,
                known.tags.join(";"),
                known.rating,
                name_words(Path::new(&root), Path::new(&path)) + &fold(&texts),
                known.seconds
            ])?;
        }
        all.commit()
    }

    /// The next pictures without a print, after the one with this number; also those with one of an older version (it is
    /// used until the new one is there).
    pub fn to_print(&self, after: i64, most: usize) -> rusqlite::Result<Vec<(i64, Entry)>> {
        let mut rows = self.db.prepare_cached(&format!(
            "SELECT id, path, size, modified FROM images
             WHERE done = 1 AND coalesce(length(print), 1) NOT IN (0, {}) AND id > ?1 ORDER BY id LIMIT ?2",
            alike::BYTES
        ))?;
        let rows = rows.query_map(params![after, most as i64], |row| Ok((row.get(0)?, entry(row, 1)?)))?;
        rows.collect()
    }

    /// None: it has none (a video, a damaged file).
    pub fn set_prints(&mut self, prints: &[(i64, Option<Print>)]) -> rusqlite::Result<()> {
        let all = self.writing()?;
        for (id, print) in prints {
            let bytes = print.map(Print::to_bytes).unwrap_or_default();
            all.prepare_cached("UPDATE images SET print = ?2 WHERE id = ?1")?.execute(params![id, bytes])?;
        }
        all.commit()
    }

    pub fn printed(&self) -> rusqlite::Result<usize> {
        let sql = format!(
            "SELECT count(*) FROM images WHERE print IS NOT NULL AND length(print) IN (0, {})",
            alike::BYTES
        );
        self.db.query_row(&sql, [], |row| Ok(row.get::<_, i64>(0)? as usize))
    }

    /// Looked into, all.
    pub fn progress(&self) -> rusqlite::Result<(usize, usize)> {
        self.db.query_row("SELECT coalesce(sum(done), 0), count(*) FROM images", [], |row| {
            Ok((row.get::<_, i64>(0)? as usize, row.get::<_, i64>(1)? as usize))
        })
    }

    /// A copy of the whole file, also while it is in use.
    pub fn save_copy(&self, to: &Path) -> rusqlite::Result<()> {
        self.db.execute("VACUUM INTO ?1", [to.to_string_lossy()]).map(|_| ())
    }

    /// The encrypted pictures of the index.
    pub fn sealed(&self) -> rusqlite::Result<Vec<PathBuf>> {
        let mut rows =
            self.db.prepare("SELECT path FROM images WHERE lower(path) LIKE '%.age' ORDER BY path")?;
        let rows = rows.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|path| path.map(PathBuf::from)).collect()
    }

    /// Lays what is known about the open encrypted pictures over the file, only for this connection and only in the memory.
    fn take_opened(&self) -> rusqlite::Result<()> {
        let version = sealed::version();
        if self.opened.get().0 != version {
            self.lay_over()?;
        }
        // (A picture may have come into the index since then.)
        let some = version > 0
            && self.db.query_row(
                "SELECT EXISTS (SELECT 1 FROM temp.opened o JOIN images i ON i.path = o.path)",
                [],
                |row| row.get(0),
            )?;
        self.opened.set((version, some));
        Ok(())
    }

    fn lay_over(&self) -> rusqlite::Result<()> {
        let said = SAID.join(", ");
        self.db.execute_batch(&format!(
            "CREATE TEMP TABLE IF NOT EXISTS opened (path TEXT PRIMARY KEY, width INTEGER, height INTEGER, taken TEXT, camera TEXT,
                 lat REAL, lon REAL, title TEXT, description TEXT, tags TEXT, rating INTEGER, words TEXT, print BLOB);
             CREATE TEMP TABLE IF NOT EXISTS opened_said ({said}, PRIMARY KEY (path));
             DELETE FROM temp.opened; DELETE FROM temp.opened_said;"
        ))?;
        let all = sealed::all_known();
        for (path, known) in &all {
            let Some(path) = text(path) else { continue };
            let (details, seen) = (&known.details, crate::seen::of_sealed(known));
            let mut words =
                [&details.title, &details.description, &details.tags.join(" ")].map(String::as_str).join(" ");
            if let Some(seen) = &seen {
                let texts = [&seen.description2, &seen.text, &seen.place, &seen.tags2.join(" ")];
                words = format!("{words} {}", texts.map(String::as_str).join(" "));
            }
            self.db
                .prepare_cached(
                    "INSERT INTO temp.opened VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                )?
                .execute(params![
                    path,
                    details.size.map(|size| size.0),
                    details.size.map(|size| size.1),
                    details.taken,
                    details.camera,
                    details.gps.map(|at| at.0),
                    details.gps.map(|at| at.1),
                    details.title,
                    details.description,
                    details.tags.join(";"),
                    details.rating,
                    format!(" {}", fold(&words)),
                    known.print.map(Print::to_bytes),
                ])?;
            let Some(seen) = seen else { continue };
            let place = |i: usize| seen.places.get(i).cloned().unwrap_or_default();
            self.db
                .prepare_cached(&format!(
                    "INSERT INTO temp.opened_said VALUES ({})",
                    vec!["?"; SAID.len()].join(", ")
                ))?
                .execute(params![
                    path,
                    seen.title,
                    seen.description,
                    seen.tags.join(";"),
                    seen.tags2.join(";"),
                    seen.categories.join(";"),
                    seen.issues.join(";"),
                    seen.kind,
                    seen.quality,
                    place(0),
                    place(1),
                    place(2),
                    seen.text,
                    seen.people.trim_end_matches('+').parse::<i64>().ok(),
                ])?;
        }
        Ok(())
    }

    // ---------- searching ----------

    /// A column of photo-describe, or NULL where there is none.
    fn pd(&self, column: &str) -> String {
        let over = self.opened.get().1 && SAID.contains(&column);
        match (over, self.described.contains(column)) {
            (true, true) => format!("coalesce(s.{column}, p.{column})"),
            (true, false) => format!("s.{column}"),
            (false, true) => format!("p.{column}"),
            (false, false) => "NULL".into(),
        }
    }

    fn from(&self) -> String {
        let mut from = String::from("FROM images i");
        if self.opened.get().1 {
            let columns = [
                "width",
                "height",
                "taken",
                "camera",
                "lat",
                "lon",
                "title",
                "description",
                "tags",
                "rating",
                "print",
            ];
            let columns =
                columns.map(|column| format!("coalesce(o.{column}, i.{column}) AS {column}")).join(", ");
            from = format!(
                "FROM (SELECT i.id, i.path, i.dir, i.root, i.size, i.modified, i.done, i.sum, i.seconds,
                     i.words || coalesce(o.words, '') AS words, {columns}
                 FROM images i LEFT JOIN temp.opened o ON o.path = i.path) i
                 LEFT JOIN temp.opened_said s ON s.path = i.path"
            );
        }
        if !self.described.is_empty() {
            from += " LEFT JOIN pd.photos p ON p.path = i.path";
        }
        from
    }

    fn taken(&self) -> String {
        format!("coalesce(i.taken, {})", self.pd("taken"))
    }

    fn word(&self, word: &str) -> Condition {
        let mut condition = "(instr(i.words, ?) > 0".to_string();
        let mut values = vec![Value::from(fold(word))];
        if self.fts {
            // In quotation marks: signs are no commands. The last word may go on.
            let quoted =
                format!("\"{}\"{}", word.replace('"', "\"\""), if word.contains(' ') { "" } else { "*" });
            if word.chars().any(char::is_alphanumeric) {
                condition += " OR i.path IN (SELECT path FROM pd.photos_fts WHERE photos_fts MATCH ?)";
                values.push(quoted.into());
            }
        } else if !self.described.is_empty() {
            let texts =
                ["description", "tags"].map(|c| format!("coalesce({}, '')", self.pd(c))).join(" || ' ' || ");
            condition += &format!(" OR instr(fold({texts}), ?) > 0");
            values.push(fold(word).into());
        }
        (condition + ")", values)
    }

    /// A value that says nothing (year:yesterday) fits no picture.
    fn field(&self, field: Field, typed: &str) -> Condition {
        let value = fold(typed);
        let nothing = || ("0".to_string(), vec![]);
        let codes = || words::codes(typed, query::codes_of(field));
        let has = |columns: &[String]| {
            let columns: Vec<String> = columns.iter().map(|c| format!("coalesce({c}, '')")).collect();
            (format!("instr(fold({}), ?) > 0", columns.join(" || ' ' || ")), vec![Value::from(value.clone())])
        };
        // In a list parted by ;
        let one_of = |column: &str, codes: Vec<&str>| {
            let each = format!("instr(';' || coalesce({column}, '') || ';', ?) > 0");
            let values = codes.iter().map(|code| Value::from(format!(";{code};"))).collect();
            (vec![each; codes.len()].join(" OR "), values)
        };
        let yes_no = |column: &str| match codes().first() {
            Some(&"yes") => (format!("coalesce({column}, 0) > 0"), vec![]),
            Some(_) => (format!("coalesce({column}, 0) = 0"), vec![]),
            None => nothing(),
        };
        // "3", "3+"
        let number = |column: &str| {
            let (digits, more) =
                value.strip_suffix('+').map_or((value.as_str(), false), |digits| (digits, true));
            digits.trim().parse::<i64>().map_or_else(
                |_| nothing(),
                |n| (format!("{column} {} ?", if more { ">=" } else { "=" }), vec![Value::from(n)]),
            )
        };
        match field {
            Field::Tag => {
                let columns = ["i.tags".to_string(), self.pd("tags"), self.pd("tags2"), self.pd("own_kw")];
                let columns = columns.map(|c| format!("coalesce({c}, '')")).join(" || ';' || ");
                // (Also a lower level: Places/Hungary.)
                let each = format!("instr(replace(fold(';' || {columns}), '/', ';'), ?) > 0");
                let tags: Vec<Value> =
                    query::all_of(&value).iter().map(|tag| format!(";{tag}").into()).collect();
                (vec![each; tags.len()].join(" AND "), tags)
            }
            Field::Category | Field::Issue if value == "none" || value == "nincs" || value == "keine" => {
                let column = self.pd(if field == Field::Issue { "issues" } else { "cats" });
                (format!("{} IS NOT NULL AND coalesce({column}, '') = ''", self.pd("path")), vec![])
            }
            Field::Category | Field::Issue | Field::Kind | Field::Quality => {
                let column = self.pd(match field {
                    Field::Category => "cats",
                    Field::Issue => "issues",
                    Field::Kind => "kind",
                    _ => "quality",
                });
                match codes() {
                    codes if codes.is_empty() => has(&[column]),
                    codes => one_of(&column, codes),
                }
            }
            Field::Year => {
                let mut years = value.split(['-', '.']).map(str::trim).filter(|part| !part.is_empty());
                let (first, last) = (years.next().unwrap_or(""), years.next());
                let last = last.unwrap_or(first);
                let is_year = |text: &str| text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit());
                if !is_year(first) || !is_year(last) || years.next().is_some() {
                    return nothing();
                }
                let values = vec![Value::from(first.to_string()), Value::from(last.to_string())];
                (format!("substr({}, 1, 4) BETWEEN ? AND ?", self.taken()), values)
            }
            Field::Month => {
                let month = match value.parse::<u32>() {
                    Ok(n @ 1..=12) => Some(format!("{n:02}")),
                    _ => codes().first().map(|code| code.to_string()),
                };
                month.map_or_else(nothing, |month| {
                    (format!("substr({}, 6, 2) = ?", self.taken()), vec![month.into()])
                })
            }
            Field::Season => {
                let Some(season) = codes().first().copied() else { return nothing() };
                let months: Vec<&str> =
                    words::MONTHS.iter().map(|m| m.0).filter(|m| words::season(m) == Some(season)).collect();
                (format!("substr({}, 6, 2) IN ('{}')", self.taken(), months.join("', '")), vec![])
            }
            Field::Date => {
                // 2024, 2024-7, 2024.07.15
                let parts: Vec<&str> =
                    value.split(['-', '.', '/', ':']).filter(|part| !part.is_empty()).collect();
                let numbers = parts.iter().all(|part| part.bytes().all(|b| b.is_ascii_digit()));
                if !numbers || parts.is_empty() || parts.len() > 3 || parts[0].len() != 4 {
                    return nothing();
                }
                let start = parts.iter().map(|part| format!("{part:0>2}")).collect::<Vec<_>>().join(":");
                let values = vec![Value::from(start.clone()), start.into()];
                (format!("substr({}, 1, length(?)) = ?", self.taken()), values)
            }
            Field::Place => has(&["place", "region", "country"].map(|c| self.pd(c))),
            Field::Country => {
                let (condition, mut values) = has(&[self.pd("country")]);
                values.push(value.to_uppercase().into());
                (format!("{condition} OR upper(coalesce({}, '')) = ?", self.pd("cc")), values)
            }
            Field::Text => has(&[self.pd("ocr_text")]),
            Field::Camera => has(&[format!("coalesce(i.camera, {})", self.pd("camera"))]),
            Field::Described => match codes().first() {
                Some(&"yes") => (format!("{} IS NOT NULL", self.pd("path")), vec![]),
                Some(_) => (format!("{} IS NULL", self.pd("path")), vec![]),
                None => nothing(),
            },
            Field::Burst | Field::Similar => {
                let column = self.pd(if field == Field::Burst { "burst_id" } else { "sim_id" });
                value.parse::<i64>().map_or_else(
                    |_| yes_no(&column),
                    |number| (format!("{column} = ?"), vec![Value::from(number)]),
                )
            }
            Field::Folder => has(&["i.dir".into()]),
            Field::People => number(&self.pd("people")),
            Field::Stars => number("i.rating"),
            Field::Area => {
                let edges: Option<Vec<f64>> = value.split(',').map(|edge| edge.trim().parse().ok()).collect();
                match edges.as_deref() {
                    Some([south, west, north, east]) => (
                        "i.lat BETWEEN ? AND ? AND i.lon BETWEEN ? AND ?".into(),
                        [south, north, west, east].map(|edge| Value::from(*edge)).to_vec(),
                    ),
                    _ => nothing(),
                }
            }
            Field::Ending => {
                let endings = endings(value.trim_start_matches('.'));
                let each = vec!["lower(i.path) LIKE '%.' || ?"; endings.len()].join(" OR ");
                (each, endings.into_iter().map(|e| Value::from(e.replace(['%', '_'], ""))).collect())
            }
            Field::Media => match codes().first() {
                Some(&"video") => ("is_video(i.path)".into(), vec![]),
                Some(_) => ("NOT is_video(i.path)".into(), vec![]),
                None => nothing(),
            },
        }
    }

    /// The word, or one that is written nearly the same.
    fn similar_word(&self, word: &str) -> Condition {
        let exact = self.word(word);
        let texts = ["title", "description", "tags"]
            .map(|c| format!("coalesce({}, '')", self.pd(c)))
            .join(" || ' ' || ");
        let mut values = exact.1;
        values.push(fold(word).into());
        (format!("({} OR similar(?, i.words || ' ' || fold({texts})))", exact.0), values)
    }

    /// `similar`: a letter or two of a word may be wrong.
    fn conditions(&self, folder: Option<&Path>, terms: &[Term], similar: bool) -> Condition {
        let (mut all, mut values) = (vec!["1".to_string()], Vec::new());
        if let Some(folder) = folder.map(Path::to_string_lossy) {
            all.push("(i.dir = ? OR substr(i.dir, 1, length(?)) = ?)".into());
            let below = below(&folder);
            values.extend([Value::from(folder.into_owned()), below.clone().into(), below.into()]);
        }
        let mut any: BTreeMap<Field, Vec<Condition>> = BTreeMap::new();
        for term in terms {
            let condition = match term.field {
                None if similar && !term.not => self.similar_word(&term.value),
                None => self.word(&term.value),
                Some(field) => {
                    let (condition, values) = self.field(field, &term.value);
                    // (NULL would make "not" false, too.)
                    (format!("coalesce(({condition}), 0)"), values)
                }
            };
            match term.field {
                _ if term.not => {
                    all.push(format!("NOT {}", condition.0));
                    values.extend(condition.1);
                }
                None => {
                    all.push(condition.0);
                    values.extend(condition.1);
                }
                Some(field) => any.entry(field).or_default().push(condition),
            }
        }
        for conditions in any.into_values() {
            let texts: Vec<String> = conditions.iter().map(|c| c.0.clone()).collect();
            all.push(format!("({})", texts.join(" OR ")));
            values.extend(conditions.into_iter().flat_map(|c| c.1));
        }
        (all.join(" AND "), values)
    }

    pub fn find(&self, search: &Search) -> rusqlite::Result<Found> {
        self.find_so(search, false)
    }

    /// When nothing fits: what is written nearly the same.
    pub fn find_or_similar(&self, search: &Search) -> rusqlite::Result<Found> {
        let found = self.find(search)?;
        if !found.files.is_empty() || !names::has_words(&query::parse(&search.text)) {
            return Ok(found);
        }
        Ok(Found { similar: true, ..self.find_so(search, true)? })
    }

    fn find_so(&self, search: &Search, similar: bool) -> rusqlite::Result<Found> {
        self.take_opened()?;
        let (condition, values) =
            self.conditions(search.folder.as_deref(), &query::parse(&search.text), similar);
        let sql = format!(
            "SELECT i.path, i.size, i.modified, i.width, i.height, i.done, i.seconds {} WHERE {condition}",
            self.from()
        );
        let mut rows = self.db.prepare(&sql)?;
        let mut rows = rows.query(params_from_iter(values))?;
        let mut found = Found::default();
        while let Some(row) = rows.next()? {
            let file = entry(row, 0)?;
            if row.get(5)? {
                let size: (Option<u32>, Option<u32>) = (row.get(3)?, row.get(4)?);
                if let Some(seconds) = row.get(6)? {
                    crate::video::remember(&file.path, file.modified, seconds, size.0.zip(size.1));
                }
                found.pixels.insert(file.path.clone(), size.0.zip(size.1));
            }
            found.files.push(file);
        }
        Ok(found)
    }

    /// What is known about a picture in words: the description of photo-describe, or what is in the file.
    pub fn description(&self, path: &Path) -> rusqlite::Result<Option<String>> {
        self.take_opened()?;
        let sql = format!(
            "SELECT coalesce(nullif({}, ''), nullif(i.description, ''), nullif(i.title, '')) {} WHERE i.path = ?1",
            self.pd("description"),
            self.from()
        );
        self.db
            .prepare_cached(&sql)?
            .query_row([text(path)], |row| row.get(0))
            .optional()
            .map(Option::flatten)
    }

    // ---------- pictures that are alike ----------

    /// The found pictures that have others like them, group after group; or those like one of them.
    pub fn find_alike(&self, search: &Search, wish: &Likeness) -> rusqlite::Result<Found> {
        self.take_opened()?;
        let (condition, values) =
            self.conditions(search.folder.as_deref(), &query::parse(&search.text), false);
        let columns = ["quality", "issues", "burst_id"].map(|c| self.pd(c)).join(", ");
        let sql = format!(
            "SELECT i.path, i.size, i.modified, i.width, i.height, i.print, i.sum, {columns} {} WHERE {condition}
                 OR i.path = ?",
            self.from()
        );
        let one = wish.to.as_deref().and_then(text).unwrap_or_default().to_string();
        let mut rows = self.db.prepare(&sql)?;
        let mut rows = rows.query(params_from_iter(values.into_iter().chain([one.into()])))?;
        let mut files = Vec::new();
        let mut known: HashMap<PathBuf, (Candidate, Option<Vec<u8>>)> = HashMap::new();
        while let Some(row) = rows.next()? {
            let file = entry(row, 0)?;
            let size: (Option<u32>, Option<u32>) = (row.get(3)?, row.get(4)?);
            let words = |i: usize| row.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default();
            let candidate = Candidate {
                print: row.get::<_, Option<Vec<u8>>>(5)?.and_then(|bytes| Print::from_bytes(&bytes)),
                pixels: size.0.zip(size.1),
                size: file.size,
                quality: match words(7).as_str() {
                    "good" => 3,
                    "poor" => 1,
                    _ => 2,
                },
                faults: words(8).split(';').filter(|fault| !fault.is_empty()).count(),
                burst: row.get::<_, Option<i64>>(9).ok().flatten().unwrap_or(0),
                chosen: wish.best.contains(&file.path),
            };
            known.insert(file.path.clone(), (candidate, row.get(6)?));
            files.push(file);
        }
        // (In name order, so that the groups are always in the same one.)
        dirs::sort(&mut files, dirs::Sort::Name, false);
        files.sort_by(|a, b| a.path.parent().cmp(&b.path.parent()));
        if wish.join_raw {
            dirs::join_raw(&mut files);
        }
        let (all, mut sums): (Vec<Candidate>, Vec<Option<Vec<u8>>>) =
            files.iter().map(|file| known.remove(&file.path).unwrap_or_default()).unzip();
        let one = wish.to.as_ref().and_then(|one| {
            let raw = |file: &Entry| file.raw.as_ref().is_some_and(|(raw, _)| raw == one);
            files.iter().position(|file| file.path == *one || raw(file))
        });
        let groups = match (one, wish.exact) {
            _ if wish.to.is_some() && one.is_none() => vec![],
            (_, true) => {
                let same = self.same_content(&files, &mut sums, one);
                same.into_iter()
                    .map(|group| if one.is_some() { group } else { alike::ordered(&all, group) })
                    .collect()
            }
            (Some(one), false) => vec![[vec![one], alike::like(&all, one, wish.percent)].concat()],
            (None, false) => alike::groups(&all, wish.percent),
        };
        let mut found = Found::default();
        for (number, group) in groups.iter().enumerate() {
            let best = group[0];
            for i in group {
                // Is it even the same file? Only then "the same" is said.
                let same = *i == best
                    || (files[*i].size == files[best].size && self.is_same(&files, &mut sums, best, *i));
                let (percent, turns) = all[best].compared(&all[*i]).unwrap_or((0, 0));
                let percent = if same { None } else { Some(percent) };
                let turned = !same && turns > 0;
                let like = Like { group: number, first: *i == best, percent, turned, chosen: all[*i].chosen };
                found.alike.insert(files[*i].path.clone(), like);
                found.pixels.insert(files[*i].path.clone(), all[*i].pixels);
                found.files.push(files[*i].clone());
            }
        }
        Ok(found)
    }

    /// Files whose content is byte for byte the same; `one`: only those like this one, which comes first.
    fn same_content(
        &self,
        files: &[Entry],
        sums: &mut [Option<Vec<u8>>],
        one: Option<usize>,
    ) -> Vec<Vec<usize>> {
        let mut sizes: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (i, file) in files.iter().enumerate().filter(|(_, file)| file.size > 0) {
            sizes.entry(file.size).or_default().push(i);
        }
        let mut groups = Vec::new();
        for same_size in
            sizes.into_values().filter(|all| all.len() > 1 && one.is_none_or(|one| all.contains(&one)))
        {
            let mut contents: BTreeMap<Vec<u8>, Vec<usize>> = BTreeMap::new();
            for i in same_size {
                if let Some(sum) = self.sum(&files[i], &mut sums[i]) {
                    contents.entry(sum).or_default().push(i);
                }
            }
            groups.extend(contents.into_values().filter(|all| all.len() > 1));
        }
        match one {
            None => groups.sort(),
            Some(one) => {
                groups.retain(|group| group.contains(&one));
                groups.iter_mut().for_each(|group| group.sort_by_key(|i| (*i != one, *i)));
                if groups.is_empty() {
                    groups.push(vec![one]);
                }
            }
        }
        groups
    }

    fn is_same(&self, files: &[Entry], sums: &mut [Option<Vec<u8>>], a: usize, b: usize) -> bool {
        let first = self.sum(&files[a], &mut sums[a]);
        first.is_some() && first == self.sum(&files[b], &mut sums[b])
    }

    /// The sum of a file; read once, then it is known.
    fn sum(&self, file: &Entry, known: &mut Option<Vec<u8>>) -> Option<Vec<u8>> {
        if known.is_none() {
            *known = crate::ops::checksum(&file.path).ok();
            // (Not written: it is only read once more the next time.)
            let _ = self.db.execute(
                "UPDATE images SET sum = ?2 WHERE path = ?1 AND size = ?3 AND modified = ?4",
                params![text(&file.path), &*known, file.size as i64, nanoseconds(file.modified)],
            );
        }
        known.clone()
    }

    /// How many of the found pictures have what. The values of a field that is in the search are counted without that
    /// field: so one can see what else there is to add.
    pub fn counts(&self, search: &Search) -> rusqlite::Result<Vec<Count>> {
        self.take_opened()?;
        let terms = query::parse(&search.text);
        let folder = search.folder.as_deref();
        let mut counts = self.count(folder, &terms)?;
        // (Tags that are wanted together: what else those pictures have is the question then.)
        let together = |term: &&Term| term.field == Some(Field::Tag) && query::all_of(&term.value).len() > 1;
        let together = terms.iter().any(|term| together(&term));
        let mut used: HashSet<Field> =
            terms.iter().filter(|term| !term.not).filter_map(|term| term.field).collect();
        if together {
            used.remove(&Field::Tag);
        }
        for field in used {
            let others = self.count(folder, &query::without(&terms, Some(field)))?;
            counts.retain(|(known, _), _| *known != field);
            counts.extend(others.into_iter().filter(|((known, _), _)| *known == field));
        }
        Ok(sorted(counts))
    }

    fn count(
        &self,
        folder: Option<&Path>,
        terms: &[Term],
    ) -> rusqlite::Result<HashMap<(Field, String), usize>> {
        let (condition, values) = self.conditions(folder, terms, false);
        let columns =
            ["kind", "quality", "issues", "cats", "country", "place", "burst_id", "sim_id", "path", "tags"];
        let columns = columns.map(|c| self.pd(c)).join(", ");
        let sql = format!(
            "SELECT {}, i.camera, i.rating, i.tags, i.path, {columns} {} WHERE {condition}",
            self.taken(),
            self.from()
        );
        let mut rows = self.db.prepare(&sql)?;
        let mut rows = rows.query(params_from_iter(values))?;
        let mut counts: HashMap<(Field, String), usize> = HashMap::new();
        while let Some(row) = rows.next()? {
            let text =
                |i: usize| row.get::<_, Option<String>>(i).ok().flatten().filter(|text| !text.is_empty());
            let number = |i: usize| row.get::<_, Option<i64>>(i).ok().flatten().unwrap_or(0);
            let mut add =
                |field: Field, value: &str| *counts.entry((field, value.to_string())).or_default() += 1;
            let video = text(4).is_some_and(|path| decode::is_video(Path::new(&path)));
            add(Field::Media, if video { "video" } else { "picture" });
            let taken = text(0)
                .filter(|t| t.len() >= 7 && t.is_ascii() && t[..4].bytes().all(|b| b.is_ascii_digit()));
            if let Some(taken) = taken.filter(|taken| !taken.starts_with("0000")) {
                add(Field::Year, &taken[..4]);
                words::season(&taken[5..7]).into_iter().for_each(|season| add(Field::Season, season));
            }
            text(1).iter().for_each(|camera| add(Field::Camera, camera));
            if number(2) > 0 {
                add(Field::Stars, &number(2).to_string());
            }
            // (The same tag in the file and in the database counts once.)
            let tags = [text(3), text(14)].into_iter().flatten().collect::<Vec<_>>().join(";");
            let tags: HashSet<&str> = tags
                .split(';')
                .map(|tag| tag.strip_prefix("AI/").unwrap_or(tag))
                .filter(|t| !t.is_empty())
                .collect();
            tags.iter().for_each(|tag| add(Field::Tag, tag));
            if self.described.is_empty() && !self.opened.get().1 {
                continue;
            }
            let described = text(13).is_some();
            add(Field::Described, if described { "yes" } else { "no" });
            if !described {
                continue;
            }
            for (i, field) in [(5, Field::Kind), (6, Field::Quality), (9, Field::Country), (10, Field::Place)]
            {
                text(i).iter().for_each(|value| add(field, value));
            }
            match text(7) {
                Some(issues) => {
                    issues.split(';').filter(|i| !i.is_empty()).for_each(|i| add(Field::Issue, i))
                }
                None => add(Field::Issue, words::NO_ISSUE.0),
            }
            let categories = text(8).unwrap_or_default();
            categories.split(';').filter(|c| !c.is_empty()).for_each(|c| add(Field::Category, c));
            if number(11) > 0 {
                add(Field::Burst, "yes");
            }
            if number(12) > 0 {
                add(Field::Similar, "yes");
            }
        }
        Ok(counts)
    }
}

/// `path`, `size` and `modified` of a row, from this column on.
fn entry(row: &rusqlite::Row, first: usize) -> rusqlite::Result<Entry> {
    let modified = UNIX_EPOCH + Duration::from_nanos(row.get::<_, i64>(first + 2)?.max(0) as u64);
    let path = PathBuf::from(row.get::<_, String>(first)?);
    Ok(Entry { path, size: row.get::<_, i64>(first + 1)? as u64, modified, raw: None })
}

/// What photo-describe knows about one picture. (Written as JSON into encrypted ones: src/describing/inside.rs.)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Described {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub place: String,
    pub text: String,
    pub taken: String,
    /// Place, region, country: each of them alone.
    pub places: Vec<String>,
    /// The model has guessed the place.
    pub place_guessed: bool,
    /// "" = there is no second language.
    pub language2: String,
    pub description2: String,
    pub tags2: Vec<String>,
    // (Codes: index/words.rs has their names.)
    pub categories: Vec<String>,
    pub kind: String,
    pub quality: String,
    pub issues: Vec<String>,
    /// What should not be shown to everybody.
    pub sensitive: Vec<String>,
    /// "2", "6+"
    pub people: String,
    pub burst: Option<Member>,
    pub similar: Option<Member>,
}

/// One of several pictures that belong together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub group: i64,
    /// 0 = not known.
    pub number: i64,
    pub best: bool,
}

/// From the database that counts for this picture (see describe.rs).
pub fn described(picture: &Path, usual: Option<&Path>) -> Option<Described> {
    let file = crate::describe::file_for(picture, usual)?;
    let db = Connection::open_with_flags(&file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let _ = db.busy_timeout(Duration::from_secs(1));
    described_in(&db, picture)
}

pub fn described_in(db: &Connection, picture: &Path) -> Option<Described> {
    let mut question = db.prepare("SELECT * FROM photos WHERE path = ?1").ok()?;
    let columns: Vec<String> = question.column_names().map(|name| name.to_string()).collect();
    let mut rows = question.query([text(picture)?]).ok()?;
    let row = rows.next().ok()??;
    // (Older databases do not have all of these columns.)
    let column = |name: &str| columns.iter().position(|column| column == name);
    let get = |name: &str| {
        column(name).and_then(|i| row.get::<_, Option<String>>(i).ok().flatten()).unwrap_or_default()
    };
    let number = |name: &str| column(name).and_then(|i| row.get::<_, Option<i64>>(i).ok().flatten());
    let list = |name: &str| -> Vec<String> {
        get(name).split(';').map(str::trim).filter(|part| !part.is_empty()).map(str::to_string).collect()
    };
    let member = |name: &str| {
        let part = |end: &str| number(&format!("{name}_{end}")).unwrap_or(0);
        // (0: it belongs to none.)
        let group = number(&format!("{name}_id")).filter(|group| *group > 0)?;
        Some(Member { group, number: part("seq"), best: part("best") != 0 })
    };
    let places: Vec<String> =
        ["place", "region", "country"].map(get).into_iter().filter(|p| !p.is_empty()).collect();
    let language2 = get("lang2");
    // (Without its language a second text is one that was left over.)
    let second = !language2.is_empty();
    Some(Described {
        title: get("title"),
        description: get("description"),
        tags: list("tags"),
        place: places.join(", "),
        text: get("ocr_text"),
        taken: get("taken"),
        places,
        place_guessed: get("place_src") == "model",
        description2: if second { get("description2") } else { String::new() },
        tags2: if second { list("tags2") } else { Vec::new() },
        language2,
        categories: list("cats"),
        kind: get("kind"),
        quality: get("quality"),
        issues: list("issues"),
        sensitive: list("sensitive"),
        people: number("people").filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default(),
        burst: member("burst"),
        similar: member("sim"),
    })
}

/// The path below the watched folder, with the name of that folder.
fn name_words(root: &Path, path: &Path) -> String {
    let above = root.parent().unwrap_or(root);
    fold(&path.strip_prefix(above).unwrap_or(path).to_string_lossy())
}

/// The order of the filters, and of the values of each.
fn sorted(counts: HashMap<(Field, String), usize>) -> Vec<Count> {
    const ORDER: [(Field, usize); 14] = [
        (Field::Media, 2),
        (Field::Described, 2),
        (Field::Stars, 5),
        (Field::Kind, 10),
        (Field::Quality, 3),
        (Field::Issue, 12),
        (Field::Category, 40),
        (Field::Tag, 40),
        (Field::Year, 60),
        (Field::Season, 4),
        (Field::Country, 20),
        (Field::Place, 30),
        (Field::Camera, 15),
        (Field::Burst, 1),
    ];
    let mut out = Vec::new();
    for (field, most) in ORDER.into_iter().chain([(Field::Similar, 1)]) {
        let mut values: Vec<(&String, usize)> = counts
            .iter()
            .filter(|((known, _), _)| *known == field)
            .map(|((_, value), n)| (value, *n))
            .collect();
        let place = |value: &str| query::codes_of(field).iter().position(|(code, _)| *code == value);
        match field {
            Field::Year | Field::Stars => values.sort_by(|a, b| b.0.cmp(a.0)),
            Field::Media | Field::Described | Field::Quality | Field::Season => {
                values.sort_by_key(|v| place(v.0))
            }
            // The most frequent first; equal ones in the order of the names, so that nothing jumps about.
            _ => values.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0))),
        }
        // (Only pictures, no videos: that says nothing.)
        if field == Field::Media && !values.iter().any(|(value, _)| *value == "video") {
            continue;
        }
        let values = values.into_iter().take(most);
        out.extend(values.map(|(value, count)| Count { field, value: value.clone(), count }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// A picture, when it was taken, its camera, its tags, its stars.
    type Sample = (&'static str, &'static str, &'static str, &'static str, u8);

    const SAMPLES: [Sample; 5] = [
        ("Nyaralás/IMG_2.jpg", "2024:07:15 14:03:22", "Canon EOS R5", "kutya;AI/tengerpart", 5),
        ("Nyaralás/IMG_10.JPEG", "2024:08:01 09:00:00", "Canon EOS R5", "Helyek/Siófok", 0),
        ("Nyaralás/esti/film.mp4", "2023:12:31 23:59:00", "", "", 0),
        ("Rajzok/száz%_kész.png", "", "", "Kutyaól", 3),
        ("Rajzok2/x.png", "", "", "", 0),
    ];

    fn index(dir: &Temp, describe: Option<&Path>) -> Index {
        let root = dir.path("Képek");
        let mut index = Index::open(&dir.path("index.db"), describe).unwrap();
        let mut folders: BTreeMap<PathBuf, Vec<Entry>> = BTreeMap::new();
        for (name, ..) in SAMPLES {
            let path = root.join(name);
            let modified = UNIX_EPOCH + Duration::from_nanos(1_700_000_000_123_456_700);
            let entry = Entry { path: path.clone(), size: 7, modified, raw: None };
            folders.entry(path.parent().unwrap().into()).or_default().push(entry);
        }
        for (folder, files) in &folders {
            assert!(index.set_folder(&root, folder, files).unwrap());
            assert!(!index.set_folder(&root, folder, files).unwrap(), "the same once more");
        }
        let mut details = Vec::new();
        for (id, path) in index.to_read(0, 100).unwrap() {
            let sample = SAMPLES.iter().find(|s| root.join(s.0) == path).unwrap();
            let some = |text: &str| (!text.is_empty()).then(|| text.to_string());
            details.push((
                id,
                Details {
                    size: Some((30, 20)),
                    taken: some(sample.1),
                    camera: some(sample.2),
                    tags: sample.3.split(';').filter(|t| !t.is_empty()).map(str::to_string).collect(),
                    rating: sample.4,
                    ..Details::default()
                },
            ));
        }
        index.set_details(&details).unwrap();
        assert_eq!(index.progress().unwrap(), (5, 5));
        index
    }

    fn found(index: &Index, folder: Option<PathBuf>, text: &str) -> Vec<String> {
        let mut files = index.find(&Search { folder, text: text.into() }).unwrap().files;
        crate::dirs::sort(&mut files, crate::dirs::Sort::Name, false);
        files.iter().map(Entry::name).collect()
    }

    #[test]
    fn words_and_fields() {
        let dir = Temp::new();
        let index = index(&dir, None);
        let find = |text: &str| found(&index, None, text);
        assert_eq!(find("").len(), 5);
        // The folder counts, too; accents do not.
        assert_eq!(find("nyaralas img"), ["IMG_2.jpg", "IMG_10.JPEG"]);
        assert_eq!(find("nyaralás -img"), ["film.mp4"]);
        // Signs with a meaning for the database are only signs.
        assert_eq!(find("%"), ["száz%_kész.png"]);
        assert_eq!(find("' OR 1=1 --"), [""; 0]);
        // The beginning of a tag, of a part of it, also of one a program has found.
        assert_eq!(find("tag:kutya"), ["IMG_2.jpg", "száz%_kész.png"]);
        assert_eq!(find("tag:siofok"), ["IMG_10.JPEG"]);
        assert_eq!(find("címke:tengerpart"), ["IMG_2.jpg"]);
        assert_eq!(find("tag:ol"), [""; 0]);
        // Any of them, or all together.
        assert_eq!(find("tag:kutya tag:siofok").len(), 3);
        assert_eq!(find("tag:kutya+tengerpart"), ["IMG_2.jpg"]);
        assert_eq!(find("-tag:kutya+tengerpart").len(), 4);
        assert_eq!(find("tag:kutya+siofok"), [""; 0]);
        assert_eq!(find("kutya"), ["IMG_2.jpg", "száz%_kész.png"], "a word finds tags as well");
        // Several of one field: any; different fields: all.
        assert_eq!(find("év:2023 jahr:2024"), ["film.mp4", "IMG_2.jpg", "IMG_10.JPEG"]);
        assert_eq!(find("year:2020-2023"), ["film.mp4"]);
        assert_eq!(find("év:2024 hónap:július"), ["IMG_2.jpg"]);
        assert_eq!(find("monat:8"), ["IMG_10.JPEG"]);
        assert_eq!(find("évszak:nyár").len(), 2);
        assert_eq!(find("jahreszeit:winter"), ["film.mp4"]);
        assert_eq!(find("dátum:2024-7"), ["IMG_2.jpg"]);
        assert_eq!(find("date:2024.08.01"), ["IMG_10.JPEG"]);
        assert_eq!(find("év:tegnap"), [""; 0]);
        // (None of them knows where it was taken.)
        assert_eq!(find("map:-90,-180,90,180"), [""; 0]);
        assert_eq!(find("map:1,2,3"), [""; 0]);
        let shots = index.shots(None).unwrap();
        assert_eq!(shots.len(), 5);
        let best = shots.iter().find(|shot| shot.stars == 5).unwrap();
        assert_eq!((best.taken.as_deref(), best.pixels, best.at), (Some("2024:07:15 14:03:22"), 600, None));
        assert_eq!(index.shots(Some(&dir.path("Képek/Rajzok"))).unwrap().len(), 1);
        assert_eq!(find("gép:canon").len(), 2);
        assert_eq!(find("-gép:canon").len(), 3, "a picture without a camera is not one of Canon");
        assert_eq!(find("ext:jpg"), ["IMG_2.jpg", "IMG_10.JPEG"]);
        assert_eq!(find("média:videó"), ["film.mp4"]);
        assert_eq!(find("media:picture").len(), 4);
        assert_eq!(find("csillag:3+"), ["IMG_2.jpg", "száz%_kész.png"]);
        assert_eq!(find("sterne:5"), ["IMG_2.jpg"]);
        assert_eq!(find("mappa:esti"), ["film.mp4"]);
        // Without photo-describe its fields find nothing, and do not break anything.
        assert_eq!(find("kat:strand minőség:jó hely:x szöveg:y ember:2 sorozat:igen"), [""; 0]);
        // Only here, with what is below; a folder with a longer name is another one.
        let below = |name: &str| Some(dir.path("Képek").join(name));
        assert_eq!(found(&index, below("Rajzok"), ""), ["száz%_kész.png"]);
        assert_eq!(found(&index, below("Nyaralás"), "").len(), 3);
        // What the window needs comes along, exactly.
        let whole = index.find(&Search { folder: None, text: "x.png".into() }).unwrap();
        assert_eq!(whole.files[0].modified, UNIX_EPOCH + Duration::from_nanos(1_700_000_000_123_456_700));
        assert_eq!(whole.pixels[&whole.files[0].path], Some((30, 20)));
    }

    #[test]
    fn with_the_database_of_photo_describe() {
        let dir = Temp::new();
        let describe = dir.path("photos#1.db");
        let picture = |name: &str| dir.path("Képek").join(name).to_string_lossy().into_owned();
        let db = Connection::open(&describe).unwrap();
        db.execute_batch(
            "CREATE TABLE photos (path TEXT PRIMARY KEY, description TEXT, tags TEXT, quality TEXT, issues TEXT, cats TEXT,
                 kind TEXT, place TEXT, country TEXT, cc TEXT, people INTEGER, ocr_text TEXT, taken TEXT, burst_id INTEGER);
             CREATE VIRTUAL TABLE photos_fts USING fts5 (path UNINDEXED, description, tags,
                 tokenize = 'unicode61 remove_diacritics 2');",
        )
        .unwrap();
        let add = "INSERT INTO photos VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'photo', ?7, 'Magyarország', 'HU', ?8, ?9, ?10, ?11)";
        db.execute(
            add,
            params![
                picture("Nyaralás/IMG_2.jpg"),
                "Egy vizsla fut a parton",
                "kutya;futás",
                "good",
                "",
                "beach;day",
                "Siófok",
                0,
                "Balaton Átúszás",
                "2024:07:15 14:03:22",
                12
            ],
        )
        .unwrap();
        db.execute(
            add,
            params![
                picture("Rajzok/száz%_kész.png"),
                "Rajz",
                "rajz",
                "poor",
                "blurry;tilted",
                "art",
                "Budapest",
                3,
                "",
                "2019:03:01 08:00:00",
                Option::<i64>::None
            ],
        )
        .unwrap();
        db.execute_batch("INSERT INTO photos_fts SELECT path, description, tags FROM photos").unwrap();
        let index = index(&dir, Some(&describe));
        assert_eq!(index.count_described(), Some(2));
        let find = |text: &str| found(&index, None, text);
        assert_eq!(find("vizsl"), ["IMG_2.jpg"]);
        assert_eq!(find("\"fut a parton\""), ["IMG_2.jpg"]);
        assert_eq!(find("? \""), [""; 0], "signs are no commands");
        assert_eq!(find("kat:strand"), ["IMG_2.jpg"]);
        assert_eq!(find("hiba:elmosódott"), ["száz%_kész.png"]);
        assert_eq!(find("fehler:keine"), ["IMG_2.jpg"]);
        assert_eq!(find("minőség:gyenge"), ["száz%_kész.png"]);
        assert_eq!(find("hely:siofok"), ["IMG_2.jpg"]);
        assert_eq!(find("land:hu").len(), 2);
        assert_eq!(find("szöveg:atuszas"), ["IMG_2.jpg"]);
        assert_eq!(find("ember:3+"), ["száz%_kész.png"]);
        assert_eq!(find("leírt:nem").len(), 3);
        assert_eq!(find("sorozat:12"), ["IMG_2.jpg"]);
        assert_eq!(find("sorozat:nem").len(), 4);
        // The day comes from there when the file has none.
        assert_eq!(find("év:2019"), ["száz%_kész.png"]);

        let count = |text: &str, field: Field| -> Vec<(String, usize)> {
            let counts = index.counts(&Search { folder: None, text: text.into() }).unwrap();
            counts.into_iter().filter(|c| c.field == field).map(|c| (c.value, c.count)).collect()
        };
        let years = [("2024", 2), ("2023", 1), ("2019", 1)].map(|(year, n)| (year.to_string(), n));
        assert_eq!(count("", Field::Year), years);
        // The chosen field still shows its other values; other fields count only what was found.
        assert_eq!(count("év:2024", Field::Year), years);
        assert_eq!(count("év:2024", Field::Quality), [("good".to_string(), 1)]);
        assert_eq!(count("", Field::Tag)[0], ("Helyek/Siófok".to_string(), 1));
        assert_eq!(count("", Field::Tag).iter().filter(|(tag, _)| tag == "kutya").count(), 1);
        assert_eq!(count("", Field::Media), [("picture".to_string(), 4), ("video".to_string(), 1)]);
        assert_eq!(count("", Field::Issue).len(), 3);
        // Together with this one there are only the tags of the same picture.
        assert_eq!(count("tag:kutya", Field::Tag).len(), count("", Field::Tag).len());
        let together: Vec<String> = count("tag:kutya+futas", Field::Tag).into_iter().map(|c| c.0).collect();
        assert_eq!(together, ["futás", "kutya", "tengerpart"]);
        let about = described(&dir.path("Képek/Nyaralás/IMG_2.jpg"), Some(&describe)).unwrap();
        assert_eq!((about.place.as_str(), about.tags.len()), ("Siófok, Magyarország", 2));
        assert_eq!((about.quality.as_str(), about.categories.join("+")), ("good", "beach+day".into()));
        assert_eq!(about.burst.map(|burst| burst.group), Some(12));
        // (0 is no series.)
        db.execute("UPDATE photos SET burst_id = 0", []).unwrap();
        let about = described(&dir.path("Képek/Nyaralás/IMG_2.jpg"), Some(&describe)).unwrap();
        assert_eq!(about.burst, None);
        assert_eq!(described(&dir.path("Képek/Rajzok2/x.png"), Some(&describe)), None);
        // It is only read.
        assert!(index.db.execute("DELETE FROM pd.photos", []).is_err());
    }

    #[test]
    fn it_follows_files_and_folders() {
        let dir = Temp::new();
        let mut index = index(&dir, None);
        let root = dir.path("Képek");
        index.moved(&root.join("Nyaralás"), &root.join("Balaton"), Some(&root)).unwrap();
        assert_eq!(found(&index, Some(root.join("Balaton")), "").len(), 3);
        assert_eq!(found(&index, None, "nyaralás"), [""; 0]);
        assert_eq!(found(&index, None, "balaton tengerpart"), ["IMG_2.jpg"], "what is known has come along");
        index.moved(&root.join("Balaton/IMG_2.jpg"), &root.join("Rajzok/IMG_3.jpg"), Some(&root)).unwrap();
        assert_eq!(found(&index, Some(root.join("Rajzok")), "").len(), 2);
        index.moved(&root.join("Rajzok"), &dir.path("elsewhere"), None).unwrap();
        assert_eq!(found(&index, None, "").len(), 3);
        index.forget(&root.join("Rajzok2/x.png")).unwrap();
        index.forget(&root.join("Balaton")).unwrap();
        assert_eq!(index.progress().unwrap(), (0, 0));
    }

    #[test]
    fn copies_are_found_by_their_content() {
        let dir = Temp::new();
        let mut index = Index::open(&dir.path("index.db"), None).unwrap();
        let root = dir.path("Képek");
        for (name, content) in [
            ("a.jpg", "one"),
            ("b/copy.jpg", "one"),
            ("c.jpg", "two"),
            ("d.jpg", "three"),
            ("e.cr2", "raw"),
            ("e.jpg", "own"),
        ] {
            dir.file(&format!("Képek/{name}"), content.as_bytes());
        }
        for folder in [root.clone(), root.join("b")] {
            let files = crate::dirs::list(&folder, |_| true).unwrap().files;
            index.set_folder(&root, &folder, &files).unwrap();
        }
        let wish = |to: Option<&str>| Likeness {
            to: to.map(|name| root.join(name)),
            percent: 90,
            exact: true,
            join_raw: true,
            best: BTreeSet::new(),
        };
        let names = |found: &Found| found.files.iter().map(Entry::name).collect::<Vec<_>>();
        let found = index.find_alike(&Search::default(), &wish(None)).unwrap();
        assert_eq!(names(&found), ["a.jpg", "copy.jpg"]);
        assert_eq!(
            found.alike[&root.join("b/copy.jpg")],
            Like { group: 0, first: false, percent: None, turned: false, chosen: false }
        );
        // Like one of them: that one comes first, and alone when there is no other.
        assert_eq!(
            names(&index.find_alike(&Search::default(), &wish(Some("b/copy.jpg"))).unwrap()),
            ["copy.jpg", "a.jpg"]
        );
        assert_eq!(names(&index.find_alike(&Search::default(), &wish(Some("d.jpg"))).unwrap()), ["d.jpg"]);
        assert!(index.find_alike(&Search::default(), &wish(Some("gone.jpg"))).unwrap().files.is_empty());
        // Known now, without reading again; until the file has changed.
        let sums = |index: &Index| -> i64 {
            index.db.query_row("SELECT count(sum) FROM images", [], |row| row.get(0)).unwrap()
        };
        assert_eq!(sums(&index), 4, "only of files whose size is there twice");
        dir.file("Képek/a.jpg", b"another");
        let files = crate::dirs::list(&root, |_| true).unwrap().files;
        index.set_folder(&root, &root, &files).unwrap();
        assert!(index.find_alike(&Search::default(), &wish(None)).unwrap().files.is_empty());
    }

    #[test]
    fn an_index_of_the_first_version_goes_on() {
        let dir = Temp::new();
        let file = dir.path("index.db");
        drop(index(&dir, None));
        let db = Connection::open(&file).unwrap();
        db.execute_batch("ALTER TABLE images DROP COLUMN print; ALTER TABLE images DROP COLUMN sum;")
            .unwrap();
        drop(db);
        let index = Index::open(&file, None).unwrap();
        assert_eq!((index.progress().unwrap(), index.printed().unwrap()), ((5, 5), 0));
        assert_eq!(index.to_print(0, 9).unwrap().len(), 5);
    }

    #[test]
    fn similar_words_when_nothing_fits() {
        let dir = Temp::new();
        let index = index(&dir, None);
        let find = |text: &str| {
            let found = index.find_or_similar(&Search { folder: None, text: text.into() }).unwrap();
            (found.similar, found.files.len())
        };
        assert_eq!(find("nyaralas"), (false, 3));
        assert_eq!(
            (find("nyarlás"), find("siofk"), find("nyarlás -kutya")),
            ((true, 3), (true, 1), (true, 2))
        );
        assert_eq!((find("valami").1, find("xy")), (0, (false, 0)));
        assert!(index.find(&Search { folder: None, text: "nyarlás".into() }).unwrap().files.is_empty());
    }

    #[test]
    fn older_prints_are_made_again_and_used_until_then() {
        let dir = Temp::new();
        let mut index = index(&dir, None);
        let print = Print::of(&image::RgbaImage::from_pixel(90, 60, image::Rgba([9, 9, 9, 255])));
        let ids: Vec<i64> = index.to_print(0, 9).unwrap().iter().map(|(id, _)| *id).collect();
        index
            .set_prints(&ids.iter().map(|id| (*id, (*id != ids[0]).then_some(print))).collect::<Vec<_>>())
            .unwrap();
        assert_eq!((index.printed().unwrap(), index.to_print(0, 9).unwrap().len()), (5, 0));
        index.db.execute("UPDATE images SET print = substr(print, 1, 48) WHERE id > ?1", [ids[2]]).unwrap();
        assert_eq!((index.printed().unwrap(), index.to_print(0, 9).unwrap().len()), (3, 2));
        let wish = Likeness { to: None, percent: 90, exact: false, join_raw: false, best: BTreeSet::new() };
        assert_eq!(index.find_alike(&Search::default(), &wish).unwrap().files.len(), 4);
    }

    /// While somebody else writes, too, nothing fails.
    #[test]
    fn two_write_at_the_same_time() {
        let dir = Temp::new();
        let file = dir.path("index.db");
        let mut index = Index::open(&file, None).unwrap();
        for n in 0..20 {
            dir.file(&format!("{n}.jpg"), b"picture");
        }
        let files = dirs::list(dir.root(), decode::is_shown).unwrap().files;
        index.set_folder(dir.root(), dir.root(), &files).unwrap();
        let stop = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|both| {
            both.spawn(|| {
                let other = Index::open(&file, None).unwrap();
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    other.look_again(&dir.path("1.jpg")).unwrap();
                }
            });
            let details: Vec<(i64, Details)> = (1..=20).map(|id| (id, Details::default())).collect();
            let results: Vec<_> = (0..60).map(|_| index.set_details(&details)).collect();
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            assert!(results.iter().all(Result::is_ok), "{:?}", results.iter().find(|r| r.is_err()));
        });
    }

    /// The window and the thread that fills the index open a new one, or one of an older version, at the same moment.
    #[test]
    fn many_open_it_at_once() {
        let dir = Temp::new();
        for round in 0..24 {
            let file = dir.path(&format!("{round}.db"));
            if round % 2 == 1 {
                drop(Index::open(&file, None).unwrap());
                let old = "ALTER TABLE images DROP COLUMN seconds; ALTER TABLE images DROP COLUMN sum;
                    INSERT INTO images (path, dir, root, size, modified, done) VALUES
                    ('/a/film.mp4', '/a', '/a', 1, 1, 1), ('/a/b.jpg', '/a', '/a', 1, 1, 1);";
                Connection::open(&file).unwrap().execute_batch(old).unwrap();
            }
            std::thread::scope(|all| {
                for _ in 0..6 {
                    all.spawn(|| Index::open(&file, None).unwrap().progress().unwrap());
                }
            });
            // The film is looked into again, and nothing was lost.
            let kept = if round % 2 == 1 { (1, 2) } else { (0, 0) };
            assert_eq!(Index::open(&file, None).unwrap().progress().unwrap(), kept);
        }
        let failure = |code| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
        assert!(
            !is_useless(&failure(rusqlite::ffi::SQLITE_BUSY))
                && is_useless(&failure(rusqlite::ffi::SQLITE_CORRUPT))
        );
    }

    #[test]
    fn a_damaged_or_old_file_is_made_anew() {
        let dir = Temp::new();
        let file =
            dir.file("index.db", b"this is no database, but it is long enough to look like a file of one");
        assert_eq!(Index::open(&file, None).unwrap().progress().unwrap(), (0, 0));
        Connection::open(&file).unwrap().execute_batch("PRAGMA user_version = 99").unwrap();
        assert_eq!(Index::open(&file, Some(&dir.file("no.db", b"nothing"))).unwrap().count_described(), None);
    }

    #[test]
    fn some_folders_are_never_read() {
        let left_out = |path: &str| is_left_out(Path::new(path), &["@eaDir".into(), " ".into()]);
        assert!(left_out("/a/.git") && left_out("/a/@eaDir") && left_out("/hdd/_temp/AI-Models"));
        assert!(
            left_out("/hdd/_temp/AI-Models/flux") && !left_out("/hdd/_temp") && !left_out("/a/AI-Models")
        );
    }

    /// How long a search takes with 100 000 pictures. Not part of the normal run:
    /// `cargo test --release -- --ignored --nocapture a_hundred_thousand`
    #[test]
    #[ignore]
    fn a_hundred_thousand() {
        let dir = Temp::new();
        let (root, describe) = (PathBuf::from("/photos"), dir.path("photos.db"));
        let db = Connection::open(&describe).unwrap();
        db.execute_batch(
            "CREATE TABLE photos (path TEXT PRIMARY KEY, description TEXT, tags TEXT, quality TEXT, issues TEXT, cats TEXT,
                 kind TEXT, place TEXT, country TEXT, taken TEXT);
             CREATE VIRTUAL TABLE photos_fts USING fts5 (path UNINDEXED, description, tags,
                 tokenize = 'unicode61 remove_diacritics 2');
             BEGIN;",
        )
        .unwrap();
        let mut index = Index::open(&dir.path("index.db"), None).unwrap();
        let start = std::time::Instant::now();
        for folder in 0..500 {
            let dir = root.join(format!("{}/Nyaralás {folder}", 2000 + folder % 25));
            let entry = |n: usize| Entry {
                path: dir.join(format!("IMG_{:05}.jpg", folder * 200 + n)),
                size: 4_000_000,
                modified: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
                raw: None,
            };
            let files: Vec<Entry> = (0..200).map(entry).collect();
            index.set_folder(&root, &dir, &files).unwrap();
            for (n, file) in files.iter().enumerate() {
                let words = ["kutya", "tenger", "hegy", "város", "étel"];
                let description =
                    format!("Egy {} látszik a képen, mellette egy {}", words[n % 5], words[(n / 5) % 5]);
                let tags = format!("{};{}", words[n % 5], words[folder % 5]);
                db.execute(
                    "INSERT INTO photos VALUES (?1, ?2, ?3, 'good', '', 'beach;day', 'photo', 'Siófok', 'Magyarország', NULL)",
                    params![text(&file.path), description, tags],
                )
                .unwrap();
                db.execute(
                    "INSERT INTO photos_fts VALUES (?1, ?2, ?3)",
                    params![text(&file.path), description, tags],
                )
                .unwrap();
            }
        }
        db.execute_batch("COMMIT").unwrap();
        let mut last = 0;
        loop {
            let some = index.to_read(last, 5000).unwrap();
            let Some((id, _)) = some.last() else { break };
            last = *id;
            let known = |(id, _): (i64, PathBuf)| {
                let taken = Some(format!("{}:{:02}:15 12:00:00", 2000 + id % 25, 1 + id % 12));
                (
                    id,
                    Details {
                        size: Some((4000, 3000)),
                        taken,
                        camera: Some("Canon EOS R5".into()),
                        ..Details::default()
                    },
                )
            };
            index.set_details(&some.into_iter().map(known).collect::<Vec<_>>()).unwrap();
        }
        println!("made in {} ms", start.elapsed().as_millis());
        let index = Index::open(&dir.path("index.db"), Some(&describe)).unwrap();
        for text in ["", "kutya", "nyaralas 2007", "év:2007 kat:strand", "tag:hegy -város", "img_0123"] {
            let search = Search { folder: None, text: text.into() };
            let start = std::time::Instant::now();
            let found = index.find(&search).unwrap().files.len();
            let find = start.elapsed();
            index.counts(&search).unwrap();
            let count = (start.elapsed() - find).as_millis();
            println!("{text:?}: {found} pictures in {} ms, the filters in {count} ms", find.as_millis());
        }
    }
}
