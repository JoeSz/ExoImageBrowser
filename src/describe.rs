// The database of the owner's script photo-describe, for writing: what was typed about a picture, and where pictures
// went. It follows the script's own rules (photo_describe.sh, --apply-edits and --relocate-list): a field written by hand
// is marked in `edited`, so that describing again leaves it alone; `photo_tags` and `photos_fts` go along; and while the
// script runs (it holds the lock on run.lock) nothing is written, the change waits in the folder `pending`.
// Before the first change the database is copied once (photos.db.before-exoimagebrowser).

use crate::notes::Values;
use crate::ops::Back;
use rusqlite::{params, params_from_iter, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// What can be changed about a picture, by the names of the columns; None: nothing is there.
pub type Row = BTreeMap<String, Option<String>>;

const CHANGED: [&str; 15] = [
    "title",
    "description",
    "tags",
    "tags2",
    "own_kw",
    "taken",
    "date_src",
    "lat",
    "lon",
    "place",
    "region",
    "country",
    "cc",
    "place_src",
    "edited",
];
const WAITING: &str = "exoimagebrowser-edits.json";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the database of photo-describe: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the database of photo-describe: {0}")]
    File(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Went {
    Written,
    /// photo-describe is running: later.
    Waiting,
}

/// A folder may have a database of its own (`.photo_describe/photos.db`, also in a folder above): then only that one
/// counts for its pictures, otherwise the usual one.
pub fn file_for(picture: &Path, usual: Option<&Path>) -> Option<PathBuf> {
    let own = picture.ancestors().skip(1).map(|above| above.join(".photo_describe"));
    let own = own.filter(|folder| folder.is_dir()).map(|folder| folder.join("photos.db")).next();
    own.or_else(|| usual.map(Path::to_path_buf)).filter(|file| file.is_file())
}

fn reading(file: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(1))?;
    Ok(db)
}

pub(crate) fn columns(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut names = db.prepare("SELECT name FROM pragma_table_info('photos')")?;
    let names = names.query_map([], |row| row.get(0))?;
    names.collect()
}

/// What is known about a picture; None: it was not described yet.
pub fn read(file: &Path, picture: &Path) -> Option<Row> {
    row_of(&reading(file).ok()?, picture.to_str()?).ok()?
}

fn row_of(db: &Connection, path: &str) -> rusqlite::Result<Option<Row>> {
    let known = columns(db)?;
    let wanted: Vec<&str> = CHANGED
        .into_iter()
        .chain(["lang", "lang2"])
        .filter(|name| known.iter().any(|column| column == name))
        .collect();
    let list: Vec<String> = wanted.iter().map(|name| format!("CAST({name} AS TEXT)")).collect();
    let question = format!("SELECT {} FROM photos WHERE path = ?1", list.join(", "));
    let read = |row: &rusqlite::Row| {
        wanted.iter().enumerate().map(|(i, name)| Ok((name.to_string(), row.get(i)?))).collect()
    };
    db.query_row(&question, [path], read).optional()
}

fn get<'a>(row: &'a Row, name: &str) -> &'a str {
    row.get(name).and_then(Option::as_deref).unwrap_or("")
}

fn list(row: &Row, name: &str) -> Vec<String> {
    get(row, name).split(';').filter(|tag| !tag.is_empty()).map(str::to_string).collect()
}

/// The same in the form the program works with. What the script has found stands below "AI/", as in the files.
pub fn values(row: &Row) -> Values {
    let found = list(row, "tags").into_iter().chain(list(row, "tags2")).map(|tag| format!("AI/{tag}"));
    let place = match (get(row, "lat").parse::<f64>(), get(row, "lon").parse::<f64>()) {
        (Ok(lat), Ok(lon)) => crate::notes::place_text(lat, lon),
        _ => String::new(),
    };
    Values {
        title: Some(get(row, "title").to_string()),
        description: Some(get(row, "description").to_string()),
        tags: Some(found.chain(list(row, "own_kw")).collect()),
        taken: Some(crate::notes::day(get(row, "taken")).unwrap_or_default()),
        place: Some(place),
        ..Values::default()
    }
}

/// The new row for what was typed. `into_file`: the picture itself gets it, too; then a new tag is the user's own word.
pub fn edited(old: &Row, wanted: &Values, into_file: bool) -> Row {
    let mut row = old.clone();
    let now = values(old);
    let mut marks = get(old, "edited").to_string();
    let mut mark = |field: &str| {
        if !marks.contains(&format!(";{field};")) {
            if marks.is_empty() {
                marks.push(';');
            }
            marks.push_str(field);
            marks.push(';');
        }
    };
    let filled = |text: &str| Some(text.to_string()).filter(|text| !text.is_empty());
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (value, was, name, field) in [
        (&wanted.title, &now.title, "title", "title"),
        (&wanted.description, &now.description, "description", "desc"),
    ] {
        if let Some(text) = value.as_deref().map(one_line).filter(|text| Some(text) != was.as_ref()) {
            row.insert(name.into(), Some(text));
            mark(field);
        }
    }
    if let Some(tags) = &wanted.tags {
        let typed: Vec<&str> = tags.iter().map(|tag| tag.strip_prefix("AI/").unwrap_or(tag)).collect();
        let leaf = |tag: &str| tag.rsplit('/').next().unwrap_or(tag).to_lowercase();
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase() || leaf(a) == leaf(b);
        let mut known = Vec::new();
        for (name, own) in [("tags", false), ("tags2", false), ("own_kw", true)] {
            let all = list(old, name);
            let left: Vec<String> =
                all.iter().filter(|tag| typed.iter().any(|t| same(t, tag))).cloned().collect();
            if left.len() < all.len() {
                row.insert(name.into(), Some(left.join(";")));
                if !own {
                    mark("tags");
                }
            }
            known.extend(all);
        }
        let new = typed.iter().filter(|tag| !known.iter().any(|k| same(k, tag)));
        let new: Vec<String> = new.map(|tag| tag.replace(';', ",")).collect();
        if !new.is_empty() {
            let name = if into_file { "own_kw" } else { "tags" };
            let all: Vec<String> = list(&row, name).into_iter().chain(new).collect();
            row.insert(name.into(), Some(all.join(";")));
            if !into_file {
                mark("tags");
            }
        }
    }
    let south = |row: &Row| get(row, "lat").starts_with('-');
    if let Some(taken) = wanted.taken.as_ref().filter(|taken| Some(*taken) != now.taken.as_ref()) {
        let new = filled(&taken.replacen('-', ":", 2));
        for (name, language) in [("tags", get(old, "lang")), ("tags2", get(old, "lang2"))] {
            if name == "tags2" && language.is_empty() {
                continue;
            }
            let words = |date: &str| day_words(date, south(old), language);
            let (gone, come) = (words(get(old, "taken")), words(new.as_deref().unwrap_or("")));
            let all = list(&row, name);
            // (Who has switched these words off in the script does not get them here.)
            if gone.first().is_some_and(|year| all.contains(year)) {
                let left = all.into_iter().filter(|tag| !gone.contains(tag) && !come.contains(tag));
                let tags: Vec<String> = left.chain(come.iter().cloned()).collect();
                row.insert(name.into(), Some(tags.join(";")));
            }
        }
        row.insert("taken".into(), new);
        row.insert("date_src".into(), Some("edit".into()));
        mark("taken");
    }
    if let Some(place) = wanted.place.as_ref().filter(|place| Some(*place) != now.place.as_ref()) {
        let (lat, lon) = place.split_once(',').unwrap_or(("", ""));
        row.insert("lat".into(), filled(lat.trim()));
        row.insert("lon".into(), filled(lon.trim()));
        // The name of the old place is wrong now; the script looks up the new one (--geo-update, or at its next run).
        for name in ["place", "region", "country", "cc", "place_src"] {
            row.insert(name.into(), None);
        }
        mark("gps");
    }
    if !marks.is_empty() {
        row.insert("edited".into(), Some(marks));
    }
    // (Only what this database has.)
    row.retain(|name, _| old.contains_key(name));
    row
}

/// The words the script makes of a date: year, month, season.
pub(crate) fn day_words(date: &str, south: bool, language: &str) -> Vec<String> {
    const MONTHS: [[&str; 12]; 3] = [
        [
            "január",
            "február",
            "március",
            "április",
            "május",
            "június",
            "július",
            "augusztus",
            "szeptember",
            "október",
            "november",
            "december",
        ],
        [
            "january",
            "february",
            "march",
            "april",
            "may",
            "june",
            "july",
            "august",
            "september",
            "october",
            "november",
            "december",
        ],
        [
            "januar",
            "februar",
            "märz",
            "april",
            "mai",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "dezember",
        ],
    ];
    const SEASONS: [[&str; 4]; 3] = [
        ["tavasz", "nyár", "ősz", "tél"],
        ["spring", "summer", "autumn", "winter"],
        ["frühling", "sommer", "herbst", "winter"],
    ];
    let month = date.get(5..7).and_then(|m| m.parse::<usize>().ok()).filter(|m| (1..=12).contains(m));
    let Some((year, month)) = date.get(..4).zip(month) else { return vec![] };
    let language = match language {
        "en" => 1,
        "de" => 2,
        _ => 0,
    };
    let season = (month + 9) % 12 / 3 + if south { 2 } else { 0 };
    vec![year.into(), MONTHS[language][month - 1].into(), SEASONS[language][season % 4].into()]
}

// ---------- writing ----------

/// How many texts this program has written since it was started.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

pub fn written() -> u64 {
    WRITTEN.load(Ordering::Relaxed)
}

/// Nobody else writes as long as this is there.
pub(crate) struct Alone(File);

impl Drop for Alone {
    fn drop(&mut self) {
        // (Closing alone is not enough: a program that is just being started, ffmpeg for example, has the file open for
        // a moment, too, and would go on holding the lock.)
        let _ = self.0.unlock();
    }
}

/// None: the script is running.
pub(crate) fn lock(file: &Path) -> std::io::Result<Option<Alone>> {
    let place = file.with_file_name("run.lock");
    let lock = File::options().create(true).truncate(false).write(true).open(place)?;
    Ok(if lock.try_lock().is_ok() { Some(Alone(lock)) } else { None })
}

fn writing(file: &Path) -> Result<Connection, Error> {
    let mut copy = file.as_os_str().to_os_string();
    copy.push(".before-exoimagebrowser");
    let copy = PathBuf::from(copy);
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(10))?;
    if !copy.exists() {
        db.execute("VACUUM INTO ?1", [copy.to_string_lossy()])?;
    }
    Ok(db)
}

/// Puts the row of a picture as it shall be from now on.
pub fn write(file: &Path, picture: &Path, row: &Row) -> Result<Went, Error> {
    let Some(_lock) = lock(file)? else {
        let mut waiting = waiting(file);
        waiting.retain(|(path, _)| path != picture);
        waiting.push((picture.to_path_buf(), row.clone()));
        let place = file.with_file_name("pending").join(WAITING);
        std::fs::create_dir_all(place.parent().unwrap_or(&place))?;
        std::fs::write(place, serde_json::to_vec(&waiting).map_err(std::io::Error::from)?)?;
        return Ok(Went::Waiting);
    };
    let mut db = writing(file)?;
    catch_up_now(file, &mut db)?;
    put(&mut db, picture, row)?;
    Ok(Went::Written)
}

#[derive(Serialize, Deserialize)]
struct Waiting(Vec<(PathBuf, Row)>);

fn waiting(file: &Path) -> Vec<(PathBuf, Row)> {
    let place = file.with_file_name("pending").join(WAITING);
    let known = std::fs::read(place).ok().and_then(|data| serde_json::from_slice::<Waiting>(&data).ok());
    known.map(|waiting| waiting.0).unwrap_or_default()
}

/// What had to wait, if the script has ended.
pub fn catch_up(file: &Path) -> Result<(), Error> {
    if waiting(file).is_empty() {
        return Ok(());
    }
    let Some(_lock) = lock(file)? else { return Ok(()) };
    catch_up_now(file, &mut writing(file)?)
}

fn catch_up_now(file: &Path, db: &mut Connection) -> Result<(), Error> {
    let waiting = waiting(file);
    if waiting.is_empty() {
        return Ok(());
    }
    for (picture, row) in &waiting {
        put(db, picture, row)?;
    }
    Ok(std::fs::remove_file(file.with_file_name("pending").join(WAITING))?)
}

fn put(db: &mut Connection, picture: &Path, row: &Row) -> rusqlite::Result<()> {
    let Some(path) = picture.to_str() else { return Ok(()) };
    let known = columns(db)?;
    let has = |name: &str| known.iter().any(|column| column == name);
    let all = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut set: Vec<String> = Vec::new();
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    for (name, value) in row.iter().filter(|(name, _)| CHANGED.contains(&name.as_str()) && has(name)) {
        set.push(format!("{name} = ?"));
        values.push(value.clone().map_or(rusqlite::types::Value::Null, Into::into));
    }
    if has("mtime") {
        let time = std::fs::metadata(picture).and_then(|meta| meta.modified()).ok();
        if let Some(time) = time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()) {
            set.push("mtime = ?".into());
            values.push((time.as_secs() as i64).into());
        }
    }
    if has("described") {
        // (The script compares with this what its other goals already have.)
        set.push("described = ?".into());
        values.push(chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string().into());
    }
    if set.is_empty() {
        return Ok(());
    }
    values.push(path.to_string().into());
    all.execute(&format!("UPDATE photos SET {} WHERE path = ?", set.join(", ")), params_from_iter(values))?;
    if has_table(&all, "photo_tags") {
        all.execute("DELETE FROM photo_tags WHERE path = ?1", [path])?;
        for tag in list(row, "tags").into_iter().chain(list(row, "tags2")) {
            all.execute("INSERT OR IGNORE INTO photo_tags (path, tag) VALUES (?1, ?2)", [path, &tag])?;
        }
    }
    find_again(&all, &known, path)?;
    WRITTEN.fetch_add(1, Ordering::Relaxed);
    all.commit()
}

fn has_table(db: &Connection, name: &str) -> bool {
    db.prepare(&format!("SELECT path FROM {name} LIMIT 0")).is_ok()
}

/// The texts for searching, as the script makes them (fts_sql).
pub(crate) fn find_again(db: &Connection, known: &[String], path: &str) -> rusqlite::Result<()> {
    if !has_table(db, "photos_fts") {
        return Ok(());
    }
    let has = |name: &str| known.iter().any(|column| column == name);
    let joined = |names: &[&str], lists: bool| {
        let names = names.iter().filter(|name| has(name));
        let one = |name: &&str| {
            if lists {
                format!("replace(coalesce({name}, ''), ';', ' ')")
            } else {
                format!("coalesce({name}, '')")
            }
        };
        let all: Vec<String> = names.map(one).collect();
        if all.is_empty() {
            "''".to_string()
        } else {
            all.join(" || ' ' || ")
        }
    };
    let texts =
        ["title", "description", "ocr_text", "place", "region", "country", "kind", "title2", "description2"];
    let number = |column: &str, word: &str| {
        let made = format!("CASE WHEN {column} > 0 THEN ' {word}' || printf('%06d', {column}) ELSE '' END");
        if has(column) {
            made
        } else {
            "''".into()
        }
    };
    db.execute("DELETE FROM photos_fts WHERE path = ?1", [path])?;
    db.execute(
        &format!(
            "INSERT INTO photos_fts (path, description, tags) SELECT path, trim({}), trim({} || {} || {}) FROM photos
             WHERE path = ?1",
            joined(&texts, false),
            joined(&["tags", "tags2", "own_kw", "quality", "issues", "cats"], true),
            number("burst_id", "burst"),
            number("sim_id", "similar"),
        ),
        [path],
    )?;
    Ok(())
}

// ---------- where pictures went ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Move,
    Copy,
    Drop,
    /// The same picture, stored in another way.
    Again,
}

/// Files were moved or copied, or that was taken back: what is known about them goes along. A file in the bin stays
/// known, it may come back.
pub fn follow(usual: Option<&Path>, steps: &[Back], back: bool) -> Result<Went, Error> {
    let mut ways: BTreeMap<PathBuf, Vec<(Way, String, String)>> = BTreeMap::new();
    let ends = |path: &Path| path.to_str().map(str::to_string);
    let steps: Vec<&Back> = if back { steps.iter().rev().collect() } else { steps.iter().collect() };
    for step in steps {
        let (way, from, to) = match step {
            Back::Move { now, was } if back => (Way::Move, now, was),
            Back::Move { now, was } => (Way::Move, was, now),
            Back::Copy { path, .. } if back => (Way::Drop, path, path),
            Back::Copy { path, from: Some(from), .. } => (Way::Copy, from, path),
            Back::Replaced { path, .. } => (Way::Again, path, path),
            _ => continue,
        };
        // (A folder that shall have its own database may not have one yet.)
        let file =
            file_for(from, usual).or_else(|| usual.filter(|file| file.is_file()).map(Path::to_path_buf));
        let (Some(file), Some(old), Some(new)) = (file, ends(from), ends(to)) else { continue };
        // In the folder of another database: that one does not know it, this one forgets it.
        let stays =
            matches!(way, Way::Drop | Way::Again) || file_for(to, usual).is_none_or(|there| there == file);
        let way = match way {
            Way::Move if !stays => Way::Drop,
            Way::Copy if !stays => continue,
            way => way,
        };
        ways.entry(file).or_default().push((way, old, new));
    }
    let mut went = Went::Written;
    for (file, ways) in ways {
        let known = known_ways(&reading(&file)?, &ways)?;
        // Only the script can work out what it knows a picture by: it does so at its next run, and does not describe
        // the picture again.
        let (again, known): (Vec<_>, Vec<_>) = known.into_iter().partition(|(way, _, _)| *way == Way::Again);
        if !again.is_empty() {
            leave_list(&file, &again)?;
        }
        if known.is_empty() {
            continue;
        }
        let Some(_lock) = lock(&file)? else {
            leave_list(&file, &one_after_the_other(known))?;
            went = Went::Waiting;
            continue;
        };
        go(&mut writing(&file)?, &one_after_the_other(known))?;
    }
    Ok(went)
}

/// The script takes this list over itself, at its next run.
fn leave_list(file: &Path, ways: &[(Way, String, String)]) -> std::io::Result<()> {
    let folder = file.with_file_name("pending");
    std::fs::create_dir_all(&folder)?;
    let line = |(way, old, new): &(Way, String, String)| match way {
        Way::Move => format!("move\t{old}\t{new}\n"),
        Way::Copy => format!("copy\t{old}\t{new}\n"),
        Way::Drop => format!("drop\t{old}\t\n"),
        Way::Again => format!("rehash\t{old}\t{old}\n"),
    };
    let text: String = ways.iter().map(line).collect();
    // (In the order they came, also when two come in the same moment.)
    let mut now = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    while folder.join(format!("relocate-{now}.tsv")).exists() {
        now += 1;
    }
    std::fs::write(folder.join(format!("relocate-{now}.tsv")), text)
}

/// Only what the database knows; a folder becomes its pictures.
fn known_ways(
    db: &Connection,
    ways: &[(Way, String, String)],
) -> rusqlite::Result<Vec<(Way, String, String)>> {
    let mut out = Vec::new();
    let mut find = db.prepare(
        "SELECT path FROM photos WHERE path = ?1 OR substr(path, 1, length(?2)) = ?2 ORDER BY path",
    )?;
    for (way, old, new) in ways {
        let below = format!("{old}{MAIN_SEPARATOR}");
        let paths = find.query_map(params![old, below], |row| row.get::<_, String>(0))?;
        for path in paths {
            let path = path?;
            let there = format!("{new}{}", &path[old.len()..]);
            out.push((*way, path, there));
        }
    }
    Ok(out)
}

/// They all go at once; when names were swapped, first to names nobody has.
fn one_after_the_other(ways: Vec<(Way, String, String)>) -> Vec<(Way, String, String)> {
    let is_move = |way: &&(Way, String, String)| way.0 == Way::Move;
    let swapped = ways.iter().filter(is_move).any(|(_, _, new)| ways.iter().any(|(_, old, _)| old == new));
    if !swapped {
        return ways;
    }
    let between = |old: &String| format!("{old}.exoimagebrowser-between");
    let first = ways.iter().filter(is_move).map(|(way, old, _)| (*way, old.clone(), between(old)));
    let then = ways.iter().map(|(way, old, new)| {
        let old = if *way == Way::Move { between(old) } else { old.clone() };
        (*way, old, new.clone())
    });
    first.chain(then).collect()
}

/// What is known about `old` belongs to `new` now, or to both.
pub(crate) fn relate(db: &mut Connection, old: &str, new: &str, moved: bool) -> rusqlite::Result<()> {
    go(db, &[(if moved { Way::Move } else { Way::Copy }, old.to_string(), new.to_string())])
}

fn go(db: &mut Connection, ways: &[(Way, String, String)]) -> rusqlite::Result<()> {
    let known = columns(db)?;
    let has = |name: &&&str| known.iter().any(|column| column == **name);
    let nothing = |names: &[&str]| -> String {
        names.iter().filter(has).map(|name| format!(", {name} = NULL")).collect()
    };
    let (tags, fts) = (has_table(db, "photo_tags"), has_table(db, "photos_fts"));
    let all = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let drop = |path: &str| -> rusqlite::Result<()> {
        for table in ["photo_tags", "photos_fts", "photos"] {
            if table == "photos" || (table == "photo_tags" && tags) || (table == "photos_fts" && fts) {
                all.execute(&format!("DELETE FROM {table} WHERE path = ?1"), [path])?;
            }
        }
        Ok(())
    };
    all.execute_batch("CREATE TEMP TABLE one_picture AS SELECT * FROM photos WHERE 0;")?;
    for (way, old, new) in ways {
        match way {
            Way::Drop => drop(old)?,
            Way::Again => {}
            _ if old == new => {}
            Way::Move => {
                drop(new)?;
                let sql = format!("UPDATE photos SET path = ?2{} WHERE path = ?1", nothing(&["kde_synced"]));
                all.execute(&sql, [old, new])?;
                if tags {
                    all.execute("UPDATE OR IGNORE photo_tags SET path = ?2 WHERE path = ?1", [old, new])?;
                }
                if fts {
                    all.execute("UPDATE photos_fts SET path = ?2 WHERE path = ?1", [old, new])?;
                }
            }
            Way::Copy => {
                drop(new)?;
                all.execute("INSERT INTO one_picture SELECT * FROM photos WHERE path = ?1", [old])?;
                let sql = format!(
                    "UPDATE one_picture SET path = ?1{}",
                    nothing(&["kde_synced", "dk_caption", "dk_caption2"])
                );
                all.execute(&sql, [new])?;
                all.execute_batch("INSERT INTO photos SELECT * FROM one_picture; DELETE FROM one_picture;")?;
                if tags {
                    all.execute(
                        "INSERT OR IGNORE INTO photo_tags (path, tag) SELECT ?2, tag FROM photo_tags WHERE path = ?1",
                        [old, new],
                    )?;
                }
                find_again(&all, &known, new)?;
            }
        }
    }
    all.execute_batch("DROP TABLE one_picture;")?;
    all.commit()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// Like the script makes it, with one described picture.
    pub fn database(folder: &Path, picture: &Path) -> PathBuf {
        std::fs::create_dir_all(folder).unwrap();
        let file = folder.join("photos.db");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(
            "CREATE TABLE photos (path TEXT PRIMARY KEY, mtime INTEGER, lang TEXT, described TEXT, description TEXT, tags TEXT,
                 kde_synced TEXT, own_kw TEXT, title TEXT, taken TEXT, date_src TEXT, lat REAL, lon REAL, place TEXT,
                 region TEXT, country TEXT, cc TEXT, place_src TEXT, burst_id INTEGER, lang2 TEXT, tags2 TEXT, edited TEXT);
             CREATE TABLE photo_tags (path TEXT NOT NULL, tag TEXT NOT NULL, PRIMARY KEY (path, tag));
             CREATE VIRTUAL TABLE photos_fts USING fts5 (path UNINDEXED, description, tags,
                 tokenize = 'unicode61 remove_diacritics 2');",
        )
        .unwrap();
        db.execute(
            "INSERT INTO photos (path, lang, description, tags, own_kw, title, taken, lat, lon, place, kde_synced, burst_id)
             VALUES (?1, 'hu', 'Egy vizsla fut a parton', 'kutya;futás;2024;július;nyár', 'Siófok', 'Vizsla',
                 '2024:07:15 14:03:22', 46.9076, 18.0465, 'Siófok', 'x', 7)",
            [picture.to_str().unwrap()],
        )
        .unwrap();
        file
    }

    pub fn ask(file: &Path, question: &str) -> String {
        let db = Connection::open(file).unwrap();
        db.query_row(question, [], |row| row.get::<_, Option<String>>(0)).unwrap().unwrap_or_default()
    }

    #[test]
    fn what_was_typed_by_hand() {
        let dir = Temp::new();
        let picture = dir.file("a.jpg", b"x");
        let file = database(&dir.path("pd"), &picture);
        let old = read(&file, &picture).unwrap();
        let now = values(&old);
        assert_eq!(now.taken.as_deref(), Some("2024-07-15 14:03:22"));
        assert_eq!(now.place.as_deref(), Some("46.9076, 18.0465"));
        // The same once more changes nothing.
        assert_eq!(edited(&old, &now, true), old);
        let tags = ["AI/kutya", "Helyek/Siófok", "nyaralás"].map(String::from).to_vec();
        let wanted = Values {
            title: Some("A vizsla".into()),
            tags: Some(tags.clone()),
            taken: Some("2023-01-02 10:00:00".into()),
            ..Values::default()
        };
        let new = edited(&old, &wanted, true);
        assert_eq!(write(&file, &picture, &new).unwrap(), Went::Written);
        assert!(dir.path("pd/photos.db.before-exoimagebrowser").is_file());
        assert_eq!(ask(&file, "SELECT tags FROM photos"), "kutya");
        assert_eq!(ask(&file, "SELECT own_kw FROM photos"), "Siófok;nyaralás");
        assert_eq!(ask(&file, "SELECT edited FROM photos"), ";title;tags;taken;");
        assert_eq!(ask(&file, "SELECT taken || date_src FROM photos"), "2023:01:02 10:00:00edit");
        assert_eq!(ask(&file, "SELECT group_concat(tag) FROM photo_tags"), "kutya");
        assert_eq!(
            ask(&file, "SELECT path FROM photos_fts WHERE photos_fts MATCH 'nyaralas burst000007'"),
            picture.to_str().unwrap()
        );
        // Only into the database: a new word is one of the script's.
        let only = edited(&old, &Values { tags: Some(tags), ..Values::default() }, false);
        assert_eq!((get(&only, "tags"), get(&only, "own_kw")), ("kutya;nyaralás", "Siófok"));
        // The words of the date go with it; another place loses its name.
        let wanted = Values {
            taken: Some("2025-12-24 18:00:00".into()),
            place: Some("-33.9, 18.4".into()),
            ..Values::default()
        };
        let moved = edited(&old, &wanted, true);
        assert_eq!(get(&moved, "tags"), "kutya;futás;2025;december;tél");
        assert_eq!((get(&moved, "lat"), get(&moved, "place")), ("-33.9", ""));
        // And back.
        write(&file, &picture, &old).unwrap();
        assert_eq!(read(&file, &picture).unwrap(), old);
    }

    #[test]
    fn it_waits_while_the_script_runs() {
        let dir = Temp::new();
        let picture = dir.file("a.jpg", b"x");
        let file = database(&dir.path("pd"), &picture);
        let running = lock(&file).unwrap().unwrap();
        let old = read(&file, &picture).unwrap();
        let new = edited(&old, &Values { title: Some("Új".into()), ..Values::default() }, true);
        assert_eq!(write(&file, &picture, &new).unwrap(), Went::Waiting);
        let to = dir.path("b.jpg");
        let steps = [Back::Move { now: to.clone(), was: picture.clone() }];
        assert_eq!(follow(Some(&file), &steps, false).unwrap(), Went::Waiting);
        catch_up(&file).unwrap();
        assert_eq!(ask(&file, "SELECT title FROM photos"), "Vizsla");
        let lists: Vec<String> = dir.all().into_iter().filter(|name| name.ends_with(".tsv")).collect();
        let text = std::fs::read_to_string(dir.path(&lists[0])).unwrap();
        assert_eq!(text, format!("move\t{}\t{}\n", picture.display(), to.display()));
        drop(running);
        // Made smaller: only the script can tell what it knows it by now.
        let token = crate::ops::Token { original: picture.clone(), deleted: 1 };
        let smaller = [Back::Replaced { path: picture.clone(), size: 1, original: token }];
        assert_eq!(follow(Some(&file), &smaller, false).unwrap(), Went::Written);
        let lists: Vec<String> = dir.all().into_iter().filter(|name| name.ends_with(".tsv")).collect();
        assert_eq!(lists.len(), 2);
        let text = std::fs::read_to_string(dir.path(&lists[1])).unwrap();
        assert_eq!(text, format!("rehash\t{0}\t{0}\n", picture.display()));
        catch_up(&file).unwrap();
        assert_eq!(ask(&file, "SELECT title FROM photos"), "Új");
        assert!(waiting(&file).is_empty());
    }

    #[test]
    fn it_goes_along_with_files_and_folders() {
        let dir = Temp::new();
        let picture = dir.path("in/a.jpg");
        let file = database(&dir.path("pd"), &picture);
        let path = || ask(&file, "SELECT group_concat(path) FROM (SELECT path FROM photos ORDER BY path)");
        let of = |name: &str| dir.path(name).to_str().unwrap().to_string();
        let go = |steps: &[Back], back| follow(Some(&file), steps, back).unwrap();
        // What nobody knows does not even open it for writing.
        go(&[Back::Move { now: dir.path("y.jpg"), was: dir.path("x.jpg") }], false);
        assert!(!dir.path("pd/photos.db.before-exoimagebrowser").exists());
        let folder = [Back::Move { now: dir.path("out"), was: dir.path("in") }];
        go(&folder, false);
        assert_eq!(path(), of("out/a.jpg"));
        assert_eq!(ask(&file, "SELECT kde_synced FROM photos"), "");
        go(&folder, true);
        assert_eq!(path(), of("in/a.jpg"));
        let copy = [Back::Copy { path: dir.path("out/a.jpg"), size: 1, from: Some(picture.clone()) }];
        go(&copy, false);
        assert_eq!(path(), format!("{},{}", of("in/a.jpg"), of("out/a.jpg")));
        assert_eq!(ask(&file, "SELECT CAST(count(*) AS TEXT) FROM photos_fts"), "1");
        go(&copy, true);
        assert_eq!(path(), of("in/a.jpg"));
        // Into a folder with a database of its own.
        std::fs::create_dir_all(dir.path("secret/.photo_describe")).unwrap();
        go(&[Back::Move { now: dir.path("secret/a.jpg"), was: picture.clone() }], false);
        assert_eq!(path(), of("secret/a.jpg"), "its own database is not there yet: nothing is lost");
        go(&[Back::Move { now: dir.path("secret/a.jpg"), was: picture.clone() }], true);
        // Two that swap their names.
        let other = dir.path("in/b.jpg");
        let sql = "INSERT INTO photos (path, title) VALUES (?1, 'Másik')";
        Connection::open(&file).unwrap().execute(sql, [other.to_str().unwrap()]).unwrap();
        let swap = [
            Back::Move { now: other.clone(), was: picture.clone() },
            Back::Move { now: picture.clone(), was: other.clone() },
        ];
        go(&swap, false);
        let titles = "SELECT group_concat(title) FROM (SELECT title FROM photos ORDER BY path)";
        assert_eq!(ask(&file, titles), "Másik,Vizsla");
        go(&swap, true);
        assert_eq!(ask(&file, titles), "Vizsla,Másik");
        Connection::open(&file).unwrap().execute("DELETE FROM photos WHERE title = 'Másik'", []).unwrap();
        database(&dir.path("secret/.photo_describe"), &dir.path("secret/b.jpg"));
        go(&[Back::Move { now: dir.path("secret/a.jpg"), was: picture.clone() }], false);
        assert_eq!(path(), "");
    }
}
