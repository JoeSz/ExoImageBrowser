// Where the descriptions go besides the database: to the files for KDE (Dolphin shows and finds them), and into the pictures
// themselves. What the user has written there is never touched: only what is empty, or what was written by this program or by the
// script before (sync_kde and sync_files).

use crate::notes::Values;
use crate::{fields, sealed};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// For pictures of a camera or a phone that say nothing about it (70-copyright.sh of the script).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rights {
    /// "Copyright (c) {year} Name"; "" = nothing is written.
    pub copyright: String,
    pub creator: String,
}

const COPYRIGHT: [&str; 3] = ["EXIF:Copyright", "XMP-dc:Rights", "IPTC:CopyrightNotice"];
const CREATOR: [&str; 3] = ["EXIF:Artist", "XMP-dc:Creator", "IPTC:By-line"];
/// Between the entries of `file_meta`.
const NEXT: char = '\u{1e}';

impl Rights {
    fn copyright_of(&self, taken: &str) -> String {
        match taken.get(..4).filter(|year| year.bytes().all(|b| b.is_ascii_digit()) && !year.starts_with('0'))
        {
            Some(year) => self.copyright.replace("{year}", year),
            None => self.copyright.replace("{year} ", "").replace("{year}", ""),
        }
    }
}

/// What this program or the script has written there, by the first field of its group.
fn ours_before(meta: &str, field: &str) -> String {
    let entry = meta.split(NEXT).filter_map(|entry| entry.split_once(' ')?.1.split_once('='));
    entry.into_iter().find(|(name, _)| *name == field).map(|(_, text)| text.to_string()).unwrap_or_default()
}

/// The list for the script, with these new ones.
fn noted(meta: &str, new: &[(&str, [&str; 3], &str)]) -> String {
    let others = meta.split(NEXT).filter(|entry| {
        !entry.is_empty() && !new.iter().any(|(group, _, _)| entry.split(' ').next() == Some(group))
    });
    let mut all: Vec<String> = others.map(str::to_string).collect();
    for (group, fields, text) in new.iter().filter(|(_, _, text)| !text.is_empty()) {
        all.extend(fields.iter().map(|field| format!("{group} {field}={text}")));
    }
    all.join(&NEXT.to_string())
}

/// What there is about a picture, and what of it was given to the goals before.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub path: String,
    version: String,
    mtime: i64,
    title: String,
    /// In both languages: "Magyar / English".
    both: String,
    description: String,
    tags: Vec<String>,
    kde_tags: Vec<String>,
    kde_comment: String,
    file_tags: Vec<String>,
    file_title: String,
    file_desc: String,
    /// Taken by a camera or a phone; not a picture of a screen.
    is_photo: bool,
    taken: String,
    file_meta: String,
}

fn list(text: String) -> Vec<String> {
    text.split(';').filter(|tag| !tag.is_empty()).map(str::to_string).collect()
}

/// Pictures that have something new. `files`: for the pictures themselves, with these rights; otherwise for KDE.
pub fn waiting(
    db: &Connection,
    files: Option<&Rights>,
    wanted: impl Fn(&Path) -> bool,
) -> rusqlite::Result<Vec<Row>> {
    // (Which of them have the right words about the rights is looked at below.)
    let rights = files.is_some_and(|rights| *rights != Rights::default());
    let other = if rights {
        "1"
    } else if files.is_some() {
        "(coalesce(file_tags, '') <> t OR coalesce(file_title, '') <> coalesce(title, '')
          OR coalesce(file_desc, '') <> coalesce(description, ''))"
    } else {
        "coalesce(kde_synced, '') <> coalesce(described, '')"
    };
    let is_new = |row: &Row| {
        let Some(rights) = files.filter(|_| rights) else { return true };
        let texts =
            row.file_tags != row.tags || row.file_title != row.title || row.file_desc != row.description;
        texts
            || (row.is_photo
                && (ours_before(&row.file_meta, COPYRIGHT[0]) != rights.copyright_of(&row.taken)
                    || ours_before(&row.file_meta, CREATOR[0]) != rights.creator))
    };
    let mut found = rows(db, other, [])?;
    found.retain(|row| wanted(Path::new(&row.path)) && is_new(row));
    Ok(found)
}

/// All about one picture, whatever was written into it.
pub fn of_one(db: &Connection, path: &Path) -> rusqlite::Result<Option<Row>> {
    Ok(rows(db, "path = ?1", [path.to_str()])?.pop())
}

fn rows(db: &Connection, which: &str, values: impl rusqlite::Params) -> rusqlite::Result<Vec<Row>> {
    let mut rows = db.prepare(&format!(
        "SELECT path, coalesce(described, ''), mtime, coalesce(title, ''), coalesce(description, ''), coalesce(description2, ''), t,
             coalesce(kde_tags, ''), coalesce(kde_comment, ''), coalesce(file_tags, ''), coalesce(file_title, ''),
             coalesce(file_desc, ''), coalesce(camera, '') <> '' AND coalesce(kind, '') <> 'screenshot', coalesce(taken, ''),
             coalesce(file_meta, '')
         FROM (SELECT *, trim(coalesce(tags, '') || ';' || coalesce(tags2, ''), ';') AS t FROM photos) WHERE {which} ORDER BY path"
    ))?;
    let rows = rows.query_map(values, |row| {
        let (first, second): (String, String) = (row.get(4)?, row.get(5)?);
        let both =
            [first.as_str(), second.as_str()].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>();
        Ok(Row {
            path: row.get(0)?,
            version: row.get(1)?,
            mtime: row.get(2)?,
            title: row.get(3)?,
            both: both.join(" / "),
            description: first.clone(),
            tags: list(row.get(6)?),
            kde_tags: list(row.get(7)?),
            kde_comment: row.get(8)?,
            file_tags: list(row.get(9)?),
            file_title: row.get(10)?,
            file_desc: row.get(11)?,
            is_photo: row.get(12)?,
            taken: row.get(13)?,
            file_meta: row.get(14)?,
        })
    })?;
    rows.collect()
}

/// Ours from before go, all others stay, the new ones come. Also returns which of them are ours now.
fn merged(there: &[String], before: &[String], new: &[String]) -> (Vec<String>, Vec<String>) {
    let mut all: Vec<String> = Vec::new();
    for tag in there.iter().filter(|tag| !before.contains(tag)) {
        if !all.contains(tag) {
            all.push(tag.clone());
        }
    }
    let ours: Vec<String> = new.iter().filter(|tag| !all.contains(tag)).cloned().collect();
    all.extend(ours.iter().cloned());
    (all, ours)
}

/// The disk has no place for it (FAT, some network drives): then it has none for the others either.
#[derive(Debug, PartialEq)]
pub enum Gone {
    Written,
    /// The file is not there, or cannot be written.
    Failed(String),
    Nowhere,
}

#[cfg(target_os = "linux")]
pub fn to_kde(db: &Connection, row: &Row) -> rusqlite::Result<Gone> {
    const TAGS: &str = "user.xdg.tags";
    const COMMENT: &str = "user.xdg.comment";
    let path = Path::new(&row.path);
    if !path.is_file() {
        return Ok(Gone::Failed("the file is gone".into()));
    }
    let read = |name: &str| {
        let value = xattr::get(path, name).ok().flatten().unwrap_or_default();
        String::from_utf8_lossy(&value).into_owned()
    };
    let write = |name: &str, value: &str| match value {
        "" => xattr::remove(path, name),
        value => xattr::set(path, name, value.as_bytes()),
    };
    let there = read(TAGS);
    let tags: Vec<String> =
        there.split(',').map(str::trim).filter(|tag| !tag.is_empty()).map(str::to_string).collect();
    // (There a comma parts the tags.)
    let new: Vec<String> = row.tags.iter().map(|tag| tag.replace(',', " ")).collect();
    let (all, ours) = merged(&tags, &row.kde_tags, &new);
    if all != tags {
        if let Err(error) = write(TAGS, &all.join(",")) {
            let nowhere = matches!(error.raw_os_error(), Some(libc::ENOTSUP));
            return Ok(if nowhere { Gone::Nowhere } else { Gone::Failed(error.to_string()) });
        }
    }
    let comment = read(COMMENT);
    let is_ours = comment.is_empty() || comment == row.kde_comment;
    if is_ours && comment != row.both {
        // (Not essential: the tags are there.)
        let _ = write(COMMENT, &row.both);
    }
    let comment = if is_ours { row.both.as_str() } else { "" };
    db.execute(
        "UPDATE photos SET kde_synced = ?2, kde_tags = ?3, kde_comment = ?4 WHERE path = ?1",
        params![row.path, row.version, ours.join(";"), comment],
    )?;
    Ok(Gone::Written)
}

/// Only Linux has KDE's place for them.
#[cfg(not(target_os = "linux"))]
pub fn to_kde(_db: &Connection, row: &Row) -> rusqlite::Result<Gone> {
    let _ = (&row.version, &row.both);
    Ok(Gone::Nowhere)
}

/// Tags and comment for KDE as they are now.
struct Beside(Vec<(&'static str, Option<Vec<u8>>)>);

impl Beside {
    #[cfg(target_os = "linux")]
    fn of(path: &Path) -> Beside {
        let names = ["user.xdg.tags", "user.xdg.comment", "user.baloo.rating"];
        Beside(names.map(|name| (name, xattr::get(path, name).ok().flatten())).to_vec())
    }

    #[cfg(not(target_os = "linux"))]
    fn of(_path: &Path) -> Beside {
        Beside(vec![])
    }

    fn back(self, path: &Path) {
        #[cfg(target_os = "linux")]
        for (name, value) in &self.0 {
            if xattr::get(path, name).ok().flatten() != *value {
                let _ = match value {
                    Some(value) => xattr::set(path, name, value),
                    None => xattr::remove(path, name),
                };
            }
        }
        let _ = (&self.0, path);
    }
}

/// Into the picture itself: title and description where there is none, the tags below "AI/". The picture stays as it is, its
/// date grows by one second, so that programs for backups see it (as in the script). `said`: for the field of an encrypted one (inside.rs).
pub fn to_file(db: &Connection, row: &Row, rights: &Rights, said: Option<String>) -> rusqlite::Result<Gone> {
    let path = PathBuf::from(&row.path);
    let time = |path: &Path| std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
    let seconds =
        |time: std::time::SystemTime| time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let Some(before) = time(&path) else { return Ok(Gone::Failed("the file is gone".into())) };
    if seconds(before) != row.mtime {
        // Another picture by now: it is described again first.
        return Ok(Gone::Failed("the file was changed".into()));
    }
    let there = Values::of_file(&path);
    let free = |there: &Option<String>, ours: &str| {
        let there = there.as_deref().unwrap_or_default();
        there.is_empty() || is_of_the_camera(there) || (!ours.is_empty() && there == ours)
            // (Where the file says nothing, the comment for KDE is read, and that is ours, too.)
            || (!row.kde_comment.is_empty() && there == row.kde_comment)
    };
    let title = free(&there.title, &row.file_title).then(|| row.title.clone());
    let description = free(&there.description, &row.file_desc).then(|| row.description.clone());
    let below =
        |tags: &[String]| tags.iter().map(|tag| format!("AI/{}", tag.replace('/', " "))).collect::<Vec<_>>();
    let known = there.tags.clone().unwrap_or_default();
    let before_us: Vec<String> =
        below(&row.file_tags).into_iter().chain(row.kde_tags.iter().cloned()).collect();
    let (tags, _) = merged(&known, &before_us, &below(&row.tags));
    // Only where nothing stands, or what was written there before. (Emptied in the settings: what is there stays.)
    let right = |there: &Option<String>, before: String, new: String| {
        let there = there.as_deref().unwrap_or_default();
        (row.is_photo && !new.is_empty() && (there.is_empty() || there == before || there == new))
            .then_some(new)
    };
    let copyright =
        right(&there.copyright, ours_before(&row.file_meta, COPYRIGHT[0]), rights.copyright_of(&row.taken));
    let artist = right(&there.artist, ours_before(&row.file_meta, CREATOR[0]), rights.creator.clone());
    let mut notes = Vec::new();
    if let Some(text) = &copyright {
        notes.push(("copyright", COPYRIGHT, text.as_str()));
    }
    if let Some(text) = &artist {
        notes.push(("creator", CREATOR, text.as_str()));
    }
    let meta = noted(&row.file_meta, &notes);
    let wanted = Values {
        title: title.clone(),
        description: description.clone(),
        tags: Some(tags),
        copyright: copyright.clone(),
        artist: artist.clone(),
        fields: said.map(|said| [(fields::said_key(), said)].into()),
        ..Values::default()
    };
    let new = wanted.other_than(&there);
    if !new.is_empty() {
        // (Writing into a file also writes beside it; that is the other goal, with its own rules.)
        let beside = Beside::of(&path);
        let written = new.write(&path);
        beside.back(&path);
        if let Err(why) = written {
            return Ok(Gone::Failed(why));
        }
        let now = Values::of_file(&path);
        if now.only(&new).description != new.description || now.only(&new).title != new.title {
            return Ok(Gone::Failed("the texts did not arrive in the file".into()));
        }
        let later = before + Duration::from_secs(1);
        if sealed::is_sealed(&path) {
            let _ = sealed::set_time(&path, later);
        } else {
            let _ =
                std::fs::File::options().write(true).open(&path).and_then(|file| file.set_modified(later));
        }
    }
    db.execute(
        "UPDATE photos SET mtime = ?2, file_tags = ?3, file_title = ?4, file_desc = ?5, file_meta = ?6 WHERE path = ?1",
        params![
            row.path,
            time(&path).map_or(row.mtime, seconds),
            row.tags.join(";"),
            // (One that is the user's own stays theirs; it is not asked for again until ours changes.)
            row.title,
            row.description,
            meta,
        ],
    )?;
    Ok(Gone::Written)
}

/// What cameras write into every picture (is_junk_desc of the script).
fn is_of_the_camera(text: &str) -> bool {
    let text = text.trim().to_uppercase();
    let all = [
        "OLYMPUS DIGITAL CAMERA",
        "SONY DSC",
        "DIGITAL CAMERA",
        "SAMSUNG",
        "SAMSUNG CAMERA",
        "KONICA MINOLTA DIGITAL CAMERA",
    ];
    all.contains(&text.as_str())
        || text.starts_with("DCIM")
        || ["DEFAULT", "UNTITLED", "IMAGE", "PHOTO", "SCREENSHOT"].contains(&text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    fn described(dir: &Temp, file: &Path) -> Connection {
        let store = dir.path("photos.db");
        drop(crate::describing::store::Store::open(&store).unwrap());
        let db = Connection::open(&store).unwrap();
        let time = std::fs::metadata(file)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        db.execute(
            "INSERT INTO photos (path, mtime, described, title, description, description2, tags, tags2)
             VALUES (?1, ?2, 'v1', 'Hiúz', 'Egy hiúz.', 'A lynx.', 'hiúz;hó', 'lynx')",
            params![file.to_str().unwrap(), time as i64],
        )
        .unwrap();
        db
    }

    #[test]
    fn into_the_picture_and_nothing_of_the_user_is_lost() {
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let file = dir.file("a.jpg", &photo);
        let own =
            Values { title: Some("Mine".into()), tags: Some(vec!["Balaton".into()]), ..Values::default() };
        own.write(&file).unwrap();
        let pixels = image::open(&file).unwrap();
        let db = described(&dir, &file);
        let old = std::fs::metadata(&file).unwrap().modified().unwrap();
        let rows = waiting(&db, Some(&Rights::default()), |_| true).unwrap();
        assert_eq!(to_file(&db, &rows[0], &Rights::default(), None).unwrap(), Gone::Written);
        let now = Values::of_file(&file);
        assert_eq!((now.title.as_deref(), now.description.as_deref()), (Some("Mine"), Some("Egy hiúz.")));
        let mut tags = now.tags.unwrap();
        tags.sort();
        assert_eq!(tags, ["AI/hiúz", "AI/hó", "AI/lynx", "Balaton"]);
        assert_eq!(image::open(&file).unwrap(), pixels);
        let new = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(new.duration_since(old).unwrap(), Duration::from_secs(1));
        // Nothing more to do; and it is not another picture now.
        assert!(waiting(&db, Some(&Rights::default()), |_| true).unwrap().is_empty());
        // Other tags: the old ones of ours go.
        db.execute("UPDATE photos SET tags = 'macska', tags2 = '', description = 'Egy macska.'", []).unwrap();
        let rows = waiting(&db, Some(&Rights::default()), |_| true).unwrap();
        assert_eq!(to_file(&db, &rows[0], &Rights::default(), None).unwrap(), Gone::Written);
        let now = Values::of_file(&file);
        let mut tags = now.tags.unwrap();
        tags.sort();
        assert_eq!(
            (tags, now.description.as_deref()),
            (vec!["AI/macska".to_string(), "Balaton".into()], Some("Egy macska."))
        );
        // Changed by somebody else in the meantime: not now.
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old - Duration::from_secs(50))
            .unwrap();
        db.execute("UPDATE photos SET tags = 'kutya'", []).unwrap();
        let rows = waiting(&db, Some(&Rights::default()), |_| true).unwrap();
        assert!(matches!(to_file(&db, &rows[0], &Rights::default(), None).unwrap(), Gone::Failed(_)));
    }

    #[test]
    fn rights_only_where_nothing_stands() {
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let file = dir.file("a.jpg", &photo);
        let own = Values { copyright: Some("".into()), artist: Some("Somebody".into()), ..Values::default() };
        own.write(&file).unwrap();
        let db = described(&dir, &file);
        let rights = Rights { copyright: "Copyright (c) {year} Joe".into(), creator: "Joe".into() };
        let write = |rights: &Rights| {
            let rows = waiting(&db, Some(rights), |_| true).unwrap();
            rows.iter().for_each(|row| assert_eq!(to_file(&db, row, rights, None).unwrap(), Gone::Written));
            let now = Values::of_file(&file);
            (rows.len(), now.copyright.unwrap_or_default(), now.artist.unwrap_or_default())
        };
        // Not from a camera: only the texts.
        assert_eq!(write(&rights), (1, String::new(), "Somebody".into()));
        db.execute("UPDATE photos SET camera = 'Canon', taken = '2024:07:15 14:03:22'", []).unwrap();
        assert_eq!(write(&rights), (1, "Copyright (c) 2024 Joe".into(), "Somebody".into()));
        let meta: String = db.query_row("SELECT file_meta FROM photos", [], |row| row.get(0)).unwrap();
        assert!(
            meta.starts_with("copyright EXIF:Copyright=Copyright (c) 2024 Joe\u{1e}copyright XMP-dc:Rights="),
            "{meta}"
        );
        // Another text in the settings: ours is changed, that of somebody else is not.
        let other = Rights { copyright: "(c) Joe".into(), ..rights };
        assert_eq!(write(&other), (1, "(c) Joe".into(), "Somebody".into()));
        assert_eq!(other.copyright_of(""), "(c) Joe");
        assert_eq!(Rights { copyright: "(c) {year} Joe".into(), ..other }.copyright_of(""), "(c) Joe");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn for_dolphin() {
        let dir = Temp::new();
        let file = dir.file("a.jpg", b"picture");
        if xattr::set(&file, "user.xdg.tags", "Balaton,hó".as_bytes()).is_err() {
            return; // (No place for it on this disk.)
        }
        let db = described(&dir, &file);
        let rows = waiting(&db, None, |_| true).unwrap();
        assert_eq!(to_kde(&db, &rows[0]).unwrap(), Gone::Written);
        let read =
            |name: &str| String::from_utf8(xattr::get(&file, name).unwrap().unwrap_or_default()).unwrap();
        assert_eq!(
            (read("user.xdg.tags").as_str(), read("user.xdg.comment").as_str()),
            ("Balaton,hó,hiúz,lynx", "Egy hiúz. / A lynx.")
        );
        assert!(waiting(&db, None, |_| true).unwrap().is_empty());
        // Ours go, "hó" was the user's own; so is the comment now.
        xattr::set(&file, "user.xdg.comment", b"mine").unwrap();
        db.execute("UPDATE photos SET described = 'v2', tags = 'macska', tags2 = ''", []).unwrap();
        let rows = waiting(&db, None, |_| true).unwrap();
        assert_eq!(to_kde(&db, &rows[0]).unwrap(), Gone::Written);
        assert_eq!(
            (read("user.xdg.tags").as_str(), read("user.xdg.comment").as_str()),
            ("Balaton,hó,macska", "mine")
        );
        assert_eq!(waiting(&db, None, |path| path.ends_with("b.jpg")).unwrap().len(), 0);
    }
}
