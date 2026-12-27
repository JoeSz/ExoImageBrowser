// Tags and descriptions for digiKam, straight into its database, as the script does it (sync_digikam): the tags below a tag of
// their own ("AI"), a description only where the picture has none. digiKam has to be closed meanwhile, and its database is
// copied first, but only if there is something to change.
//
// One thing is more careful than in the script: tags only go from pictures that our database knows. With a new, empty one all
// that was written before would be gone otherwise.

use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The tag above all of ours.
const ROOT: &str = "AI";
/// The "author" of our descriptions there: so they are known again.
const AUTHOR: &str = "photo_describe";
/// So many copies of its database are kept.
const COPIES: usize = 3;

/// What we need of its tables. If a new digiKam has others, nothing is written.
const TABLES: [(&str, &[&str]); 7] = [
    ("AlbumRoots", &["id", "identifier", "specificPath"]),
    ("Albums", &["id", "albumRoot", "relativePath"]),
    ("Images", &["id", "album", "name", "status"]),
    ("Tags", &["id", "pid", "name"]),
    ("TagsTree", &["id", "pid"]),
    ("ImageTags", &["imageid", "tagid"]),
    ("ImageComments", &["id", "imageid", "type", "language", "author", "date", "comment"]),
];

/// Why nothing was written.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// It is open: later.
    Running,
    /// Its database is MySQL or MariaDB.
    Foreign,
    /// Its tables are not those we know: this one is missing.
    Unknown(String),
    /// It knows none of the described pictures.
    NotOurs,
    Other(String),
}

impl From<rusqlite::Error> for Why {
    fn from(error: rusqlite::Error) -> Why {
        Why::Other(error.to_string())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Changes {
    pub tags: usize,
    pub gone: usize,
    pub texts: usize,
}

impl Changes {
    fn any(self) -> bool {
        self != Changes::default()
    }
}

/// Its settings: usual, and those of the Flatpak.
fn settings() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    vec![config.join("digikamrc"), home.join(".var/app/org.kde.digikam/config/digikamrc")]
}

/// The database of digiKam on this computer; None: there is no digiKam. (`DIGIKAM_DB` as in the script.)
pub fn find() -> Result<Option<PathBuf>, Why> {
    if !cfg!(target_os = "linux") {
        return Ok(None);
    }
    if let Some(file) = std::env::var_os("DIGIKAM_DB").map(PathBuf::from).filter(|file| file.is_file()) {
        return Ok(Some(file));
    }
    let Some(text) = settings().iter().find_map(|file| std::fs::read_to_string(file).ok()) else {
        return Ok(None);
    };
    Ok(of_settings(&text)?.filter(|file| file.is_file()))
}

fn of_settings(text: &str) -> Result<Option<PathBuf>, Why> {
    let mut inside = false;
    let (mut kind, mut folder) = (None, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Database Settings]";
        } else if let Some((name, value)) = line.split_once('=').filter(|_| inside) {
            // ("Database Name[$e]=$HOME/Pictures" is another way of KDE to write it.)
            let (name, open) = name.strip_suffix("[$e]").map_or((name, false), |name| (name, true));
            match name.trim() {
                "Database Type" => kind = Some(value.to_string()),
                "Database Name" if open => {
                    folder = Some(value.replace("$HOME", &std::env::var("HOME").unwrap_or_default()));
                }
                "Database Name" => folder = Some(value.to_string()),
                _ => {}
            }
        }
    }
    if kind.is_some_and(|kind| !kind.is_empty() && kind != "QSQLITE") {
        return Err(Why::Foreign);
    }
    Ok(folder.filter(|folder| !folder.is_empty()).map(|folder| Path::new(&folder).join("digikam4.db")))
}

/// Is digiKam open? (Of any user: it is the same to the file.)
fn is_running() -> bool {
    let Ok(all) = std::fs::read_dir("/proc") else { return false };
    all.flatten().any(|one| {
        std::fs::read_to_string(one.path().join("comm")).is_ok_and(|name| name.trim_end() == "digikam")
    })
}

/// "%2Fhome%2Fjoe" as it is meant.
fn plain(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut all = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes.get(at + 1..at + 3).filter(|_| bytes[at] == b'%');
        match hex.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()) {
            Some(byte) => {
                all.push(byte);
                at += 3;
            }
            None => {
                all.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&all).into_owned()
}

/// Where a disk with this number is mounted.
fn mounted(uuid: &str) -> Vec<String> {
    let ask = |what: &str| {
        let found = std::process::Command::new("findmnt")
            .args(["-rn", "-o", "TARGET", "-S", &format!("{what}={uuid}")])
            .output();
        found.map(|found| String::from_utf8_lossy(&found.stdout).into_owned()).unwrap_or_default()
    };
    // (`-r` writes a blank as \x20.)
    let all = ask("UUID") + &ask("PARTUUID");
    all.lines().map(|line| line.replace("\\x20", " ")).collect()
}

/// The folder of one of its collections.
fn place(identifier: &str, inside: &str, mounted: &dyn Fn(&str) -> Vec<String>) -> Option<String> {
    let inside = inside.trim_end_matches('/');
    let there = |start: &str| {
        let path = format!("{}{inside}", start.trim_end_matches('/'));
        Path::new(&path).is_dir().then_some(path)
    };
    let (kind, rest) = identifier.split_once(":?")?;
    let mut values = rest.split('&').filter_map(|pair| pair.split_once('='));
    match kind {
        "volumeid" => match values.next()? {
            ("uuid", uuid) => mounted(uuid).iter().find_map(|start| there(start)),
            ("path", path) => {
                let path = plain(path);
                there(&path).or_else(|| there_alone(&path))
            }
            _ => None,
        },
        "networkshareid" => {
            values.filter(|(name, _)| *name == "mountpath").find_map(|(_, path)| there(&plain(path)))
        }
        _ => None,
    }
}

fn there_alone(path: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    Path::new(path).is_dir().then(|| path.to_string())
}

/// Brings its database to what is in ours (`photos`). The caller holds the lock of photo-describe.
pub fn sync(digikam: &Path, photos: &Path, copies: &Path) -> Result<Changes, Why> {
    if is_running() {
        return Err(Why::Running);
    }
    sync_with(digikam, photos, copies, &mounted)
}

fn sync_with(
    digikam: &Path,
    photos: &Path,
    copies: &Path,
    mounted: &dyn Fn(&str) -> Vec<String>,
) -> Result<Changes, Why> {
    let mut db = Connection::open_with_flags(digikam, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_secs(10))?;
    // (As it is for digiKam and for the script; ours has it on.)
    db.execute_batch("PRAGMA foreign_keys = OFF;")?;
    for (table, columns) in TABLES {
        let mut known = db.prepare("SELECT name FROM pragma_table_info(?1)")?;
        let known: Vec<String> = known.query_map([table], |row| row.get(0))?.collect::<Result<_, _>>()?;
        if let Some(missing) = columns.iter().find(|column| !known.iter().any(|known| known == *column)) {
            return Err(Why::Unknown(format!("{table}.{missing}")));
        }
    }
    db.execute("ATTACH ?1 AS pd", [photos.to_string_lossy()])?;
    db.execute_batch("CREATE TEMP TABLE roots (id INTEGER PRIMARY KEY, abs TEXT);")?;
    let roots: Vec<(i64, String, String)> = {
        let mut rows =
            db.prepare("SELECT id, coalesce(identifier, ''), coalesce(specificPath, '/') FROM AlbumRoots")?;
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (id, identifier, inside) in roots {
        // (A disk that is not there now is left out, with all its pictures.)
        if let Some(path) = place(&identifier, &inside, mounted) {
            db.execute("INSERT INTO temp.roots VALUES (?1, ?2)", rusqlite::params![id, path])?;
        }
    }
    db.execute_batch(
        "CREATE TEMP TABLE map AS
             SELECT i.id AS imageid,
                 rtrim(r.abs, '/') || CASE WHEN a.relativePath = '/' THEN '' ELSE a.relativePath END || '/' || i.name AS path
             FROM Images i JOIN Albums a ON a.id = i.album JOIN temp.roots r ON r.id = a.albumRoot
             WHERE i.status = 1 AND EXISTS (SELECT 1 FROM pd.photos p WHERE p.path =
                 rtrim(r.abs, '/') || CASE WHEN a.relativePath = '/' THEN '' ELSE a.relativePath END || '/' || i.name);
         CREATE INDEX temp.map_path ON map (path);
         CREATE INDEX temp.map_image ON map (imageid);",
    )?;
    let count = |question: &str| db.query_row(question, [], |row| row.get::<_, i64>(0));
    if count("SELECT count(*) FROM temp.map")? == 0 {
        return if count("SELECT count(*) FROM pd.photos")? == 0 {
            Ok(Changes::default())
        } else {
            Err(Why::NotOurs)
        };
    }
    // Once to see whether anything is to be done at all, and only then for good, after the copy.
    if !bring(&mut db, false)?.any() {
        return Ok(Changes::default());
    }
    copy(&db, copies)?;
    Ok(bring(&mut db, true)?)
}

/// Its database as it was, beside ours; the last three stay.
fn copy(db: &Connection, folder: &Path) -> Result<(), Why> {
    std::fs::create_dir_all(folder).map_err(|error| Why::Other(error.to_string()))?;
    let now = chrono::Local::now().format("%Y%m%d_%H%M%S%3f");
    let file = folder.join(format!("digikam4.db.{now}.{}", std::process::id()));
    db.execute("VACUUM main INTO ?1", [file.to_string_lossy()])?;
    let old = std::fs::read_dir(folder).map_err(|error| Why::Other(error.to_string()))?;
    let mut old: Vec<PathBuf> = old
        .flatten()
        .map(|one| one.path())
        .filter(|path| {
            path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("digikam4.db.2"))
        })
        .collect();
    old.sort();
    for file in old.iter().rev().skip(COPIES) {
        let _ = std::fs::remove_file(file);
    }
    Ok(())
}

/// `keep`: false only counts.
fn bring(db: &mut Connection, keep: bool) -> rusqlite::Result<Changes> {
    let all = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ai = format!("(SELECT id FROM Tags WHERE pid = 0 AND name = '{ROOT}')");
    let now = "strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')";
    let run =
        |text: &str| all.execute(&text.replace("$AI", &ai).replace("$BY", AUTHOR).replace("$NOW", now), []);
    let mut changes = Changes::default();

    // The tags. (Its own triggers fill TagsTree, too; NOT EXISTS, so that nothing is there twice.)
    all.execute_batch(
        "CREATE TEMP TABLE names AS SELECT DISTINCT pt.tag FROM pd.photo_tags pt JOIN map m ON m.path = pt.path;",
    )?;
    if all.query_row("SELECT count(*) FROM temp.names", [], |row| row.get::<_, i64>(0))? > 0 {
        run(&format!(
            "INSERT INTO Tags (pid, name) SELECT 0, '{ROOT}' WHERE NOT EXISTS (SELECT 1 FROM Tags WHERE pid = 0 AND name = '{ROOT}')"
        ))?;
        run("INSERT INTO TagsTree (id, pid) SELECT $AI, 0 WHERE NOT EXISTS (SELECT 1 FROM TagsTree WHERE id = $AI AND pid = 0)")?;
    }
    run("INSERT INTO Tags (pid, name) SELECT $AI, n.tag FROM temp.names n
         WHERE NOT EXISTS (SELECT 1 FROM Tags t2 WHERE t2.pid = $AI AND t2.name = n.tag)")?;
    for above in ["t.pid", "0"] {
        run(&format!(
            "INSERT INTO TagsTree (id, pid) SELECT t.id, {above} FROM Tags t WHERE t.pid = $AI
                 AND NOT EXISTS (SELECT 1 FROM TagsTree x WHERE x.id = t.id AND x.pid = {above})"
        ))?;
    }
    all.execute_batch(
        &"CREATE TEMP TABLE want AS SELECT DISTINCT m.imageid, t.id AS tagid FROM pd.photo_tags pt
              JOIN map m ON m.path = pt.path JOIN Tags t ON t.pid = $AI AND t.name = pt.tag;
          CREATE INDEX temp.want_i ON want (imageid, tagid);"
            .replace("$AI", &ai),
    )?;
    changes.gone = run("DELETE FROM ImageTags WHERE tagid IN (SELECT id FROM Tags WHERE pid = $AI)
         AND imageid IN (SELECT imageid FROM map)
         AND NOT EXISTS (SELECT 1 FROM want w WHERE w.imageid = ImageTags.imageid AND w.tagid = ImageTags.tagid)")?;
    changes.tags = run("INSERT INTO ImageTags (imageid, tagid) SELECT imageid, tagid FROM want w
         WHERE NOT EXISTS (SELECT 1 FROM ImageTags x WHERE x.imageid = w.imageid AND x.tagid = w.tagid)")?;
    // Those of ours that no picture has any more.
    run("DELETE FROM TagsTree WHERE id IN (SELECT id FROM Tags WHERE pid = $AI AND id NOT IN (SELECT tagid FROM ImageTags))")?;
    run("DELETE FROM Tags WHERE pid = $AI AND id NOT IN (SELECT tagid FROM ImageTags)")?;

    // The descriptions: only where there is none; ours are brought up to date unless they were changed there.
    all.execute_batch(
        "CREATE TEMP TABLE cap AS SELECT m.imageid, coalesce(p.description, '') AS d, p.dk_caption AS old
             FROM pd.photos p JOIN map m ON m.path = p.path;
         CREATE INDEX temp.cap_i ON cap (imageid);
         CREATE TEMP TABLE cap2 AS SELECT m.imageid, coalesce(p.description2, '') AS d, p.dk_caption2 AS old,
                 CASE p.lang2 WHEN 'en' THEN 'en-US' WHEN 'de' THEN 'de-DE' WHEN 'hu' THEN 'hu-HU' ELSE '' END AS lg
             FROM pd.photos p JOIN map m ON m.path = p.path;
         CREATE INDEX temp.cap2_i ON cap2 (imageid);",
    )?;
    let ours = "type = 1 AND author = '$BY'";
    let same = "imageid = ImageComments.imageid";
    let steps = [
        format!(
            "DELETE FROM ImageComments WHERE {ours} AND language = 'x-default' AND EXISTS
                 (SELECT 1 FROM cap WHERE cap.{same} AND cap.d = '' AND cap.old = ImageComments.comment)"
        ),
        format!(
            "UPDATE ImageComments SET comment = (SELECT d FROM cap WHERE cap.{same}), date = $NOW
             WHERE {ours} AND language = 'x-default' AND EXISTS (SELECT 1 FROM cap WHERE cap.{same}
                 AND cap.d <> '' AND cap.old = ImageComments.comment AND cap.d <> cap.old)"
        ),
        // (With only our second language there, the first one may still come.)
        "INSERT INTO ImageComments (imageid, type, language, author, date, comment)
             SELECT imageid, 1, 'x-default', '$BY', $NOW, d FROM cap WHERE d <> '' AND NOT EXISTS
                 (SELECT 1 FROM ImageComments c WHERE c.imageid = cap.imageid AND c.type = 1
                     AND (c.language = 'x-default' OR coalesce(c.author, '') <> '$BY'))"
            .to_string(),
        format!(
            "DELETE FROM ImageComments WHERE {ours} AND language <> 'x-default' AND EXISTS (SELECT 1 FROM cap2
                 WHERE cap2.{same} AND cap2.old = ImageComments.comment
                     AND (cap2.d = '' OR cap2.lg <> ImageComments.language))"
        ),
        format!(
            "UPDATE ImageComments SET comment = (SELECT d FROM cap2 WHERE cap2.{same}), date = $NOW
             WHERE {ours} AND language <> 'x-default' AND EXISTS (SELECT 1 FROM cap2 WHERE cap2.{same}
                 AND cap2.lg = ImageComments.language AND cap2.d <> '' AND cap2.old = ImageComments.comment
                 AND cap2.d <> cap2.old)"
        ),
        "INSERT INTO ImageComments (imageid, type, language, author, date, comment)
             SELECT imageid, 1, lg, '$BY', $NOW, d FROM cap2 WHERE d <> '' AND lg <> '' AND NOT EXISTS
                 (SELECT 1 FROM ImageComments c WHERE c.imageid = cap2.imageid AND c.type = 1 AND c.language = cap2.lg)"
            .to_string(),
    ];
    for step in steps {
        changes.texts += run(&step)?;
    }
    if !keep {
        all.rollback()?;
        return Ok(changes);
    }
    // What stands there from us now: the next time it is compared with this. One that was changed there keeps the old value.
    run("UPDATE pd.photos SET dk_caption = description WHERE path IN (SELECT m.path FROM map m JOIN ImageComments c
             ON c.imageid = m.imageid WHERE c.type = 1 AND c.author = '$BY' AND c.language = 'x-default'
                 AND c.comment = pd.photos.description)")?;
    run("UPDATE pd.photos SET dk_caption2 = CASE WHEN coalesce(description2, '') = '' THEN NULL ELSE description2 END
         WHERE path IN (SELECT path FROM map) AND ((coalesce(description2, '') = '' AND dk_caption2 IS NOT NULL)
             OR path IN (SELECT m.path FROM map m JOIN ImageComments c ON c.imageid = m.imageid WHERE c.type = 1
                 AND c.author = '$BY' AND c.language <> 'x-default' AND c.comment = pd.photos.description2))")?;
    all.execute_batch(
        "DROP TABLE temp.names; DROP TABLE temp.want; DROP TABLE temp.cap; DROP TABLE temp.cap2;",
    )?;
    all.commit()?;
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::describing::store::Store;
    use crate::ops::testing::Temp;

    /// About as digiKam makes them, with those of its triggers that matter here.
    const MADE: &str = "
        CREATE TABLE AlbumRoots (id INTEGER PRIMARY KEY, label TEXT, status INTEGER NOT NULL, type INTEGER NOT NULL, identifier TEXT, specificPath TEXT, UNIQUE(identifier, specificPath));
        CREATE TABLE Albums (id INTEGER PRIMARY KEY, albumRoot INTEGER NOT NULL, relativePath TEXT NOT NULL, UNIQUE(albumRoot, relativePath));
        CREATE TABLE Images (id INTEGER PRIMARY KEY, album INTEGER, name TEXT NOT NULL, status INTEGER NOT NULL, UNIQUE (album, name));
        CREATE TABLE ImageComments (id INTEGER PRIMARY KEY, imageid INTEGER, type INTEGER, language TEXT, author TEXT, date DATETIME, comment TEXT, UNIQUE(imageid, type, language, author));
        CREATE TABLE Tags (id INTEGER PRIMARY KEY, pid INTEGER, name TEXT NOT NULL, UNIQUE (name, pid));
        CREATE TABLE TagsTree (id INTEGER NOT NULL, pid INTEGER NOT NULL, UNIQUE (id, pid));
        CREATE TABLE ImageTags (imageid INTEGER NOT NULL, tagid INTEGER NOT NULL, UNIQUE (imageid, tagid));
        CREATE TRIGGER insert_tagstree AFTER INSERT ON Tags BEGIN
            INSERT INTO TagsTree SELECT NEW.id, NEW.pid UNION SELECT NEW.id, pid FROM TagsTree WHERE id = NEW.pid; END;
        CREATE TRIGGER delete_tag AFTER DELETE ON Tags BEGIN DELETE FROM ImageTags WHERE tagid = OLD.id; END;
        CREATE TRIGGER delete_tagstree AFTER DELETE ON Tags BEGIN DELETE FROM TagsTree WHERE id = OLD.id; END;
        INSERT INTO Albums VALUES (1, 1, '/'), (2, 1, '/Nyár 2026'), (3, 2, '/');
        INSERT INTO Images VALUES (1, 1, 'a.jpg', 1), (2, 2, 'b.jpg', 1), (3, 1, 'gone.jpg', 3), (4, 1, 'other.jpg', 1), (5, 3, 'far.jpg', 1);
        INSERT INTO Tags (id, pid, name) VALUES (1, 0, 'Család'), (2, 0, 'AI'), (3, 2, 'régi');
        INSERT INTO ImageTags VALUES (1, 1), (1, 3), (4, 3);
        INSERT INTO ImageComments (imageid, type, language, author, comment) VALUES (2, 1, 'x-default', NULL, 'Mine');";

    fn all(db: &Connection, question: &str) -> String {
        let mut rows = db.prepare(question).unwrap();
        let rows = rows.query_map([], |row| row.get::<_, String>(0)).unwrap();
        rows.map(Result::unwrap).collect::<Vec<_>>().join(";")
    }

    #[test]
    fn tags_and_texts_beside_those_of_the_user() {
        let dir = Temp::new();
        let (digikam, photos, copies) =
            (dir.path("dk/digikam4.db"), dir.path("photos.db"), dir.path("copies"));
        let pictures = dir.path("Saját képek");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(digikam.parent().unwrap()).unwrap();
        let dk = Connection::open(&digikam).unwrap();
        dk.execute_batch(MADE).unwrap();
        let encoded =
            pictures.to_string_lossy().replace('/', "%2F").replace(' ', "%20").replace('á', "%C3%A1");
        dk.execute(
            "INSERT INTO AlbumRoots VALUES (1, 'x', 0, 1, 'volumeid:?path=' || ?1, '/'), (2, 'y', 0, 1, 'volumeid:?uuid=12-34', '/no')",
            [encoded],
        )
        .unwrap();
        drop(Store::open(&photos).unwrap());
        let pd = Connection::open(&photos).unwrap();
        let start = pictures.to_string_lossy();
        for (name, text) in [("a.jpg", "Egy kutya."), ("Nyár 2026/b.jpg", "A tó."), ("gone.jpg", "x")] {
            pd.execute(
                "INSERT INTO photos (path, mtime, described, description, lang2, description2) VALUES (?1, 1, 'x', ?2, 'en', 'E ' || ?2)",
                [format!("{start}/{name}"), text.to_string()],
            )
            .unwrap();
            pd.execute(
                "INSERT INTO photo_tags VALUES (?1, 'kutya'), (?1, 'víz')",
                [format!("{start}/{name}")],
            )
            .unwrap();
        }
        let go = || sync_with(&digikam, &photos, &copies, &|_| vec![]);
        assert_eq!(go(), Ok(Changes { tags: 4, gone: 1, texts: 3 }));
        let tags = "SELECT i.id || t.name FROM ImageTags it JOIN Images i ON i.id = it.imageid JOIN Tags t ON t.id = it.tagid ORDER BY 1";
        // (Our old tag has gone; the user's one stays, and so does ours on the picture that our database does not know.)
        assert_eq!(all(&dk, tags), "1Család;1kutya;1víz;2kutya;2víz;4régi");
        assert_eq!(all(&dk, "SELECT count(*) || '' FROM TagsTree WHERE pid = 0"), "5");
        let texts =
            "SELECT imageid || language || coalesce(author, '') || comment FROM ImageComments ORDER BY 1";
        assert_eq!(
            all(&dk, texts),
            "1en-USphoto_describeE Egy kutya.;1x-defaultphoto_describeEgy kutya.;2en-USphoto_describeE A tó.;2x-defaultMine"
        );
        assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 1);

        // Nothing new: nothing is written, and no copy is made.
        assert_eq!(go(), Ok(Changes::default()));
        assert_eq!(std::fs::read_dir(&copies).unwrap().count(), 1);

        // A new text replaces ours, but not one that was changed in digiKam.
        pd.execute("UPDATE photos SET description = 'Két kutya.', description2 = 'Two dogs.'", []).unwrap();
        dk.execute(
            "UPDATE ImageComments SET comment = 'My dog.' WHERE imageid = 1 AND language = 'en-US'",
            [],
        )
        .unwrap();
        pd.execute("DELETE FROM photo_tags WHERE tag = 'víz'", []).unwrap();
        assert_eq!(go(), Ok(Changes { tags: 0, gone: 2, texts: 2 }));
        assert_eq!(
            all(&dk, texts),
            "1en-USphoto_describeMy dog.;1x-defaultphoto_describeKét kutya.;2en-USphoto_describeTwo dogs.;2x-defaultMine"
        );
        assert_eq!(all(&dk, "SELECT name FROM Tags ORDER BY id"), "Család;AI;régi;kutya");

        // Another digiKam, and one that has other pictures.
        pd.execute("UPDATE photos SET path = '/elsewhere' || path", []).unwrap();
        assert_eq!(go(), Err(Why::NotOurs));
        dk.execute_batch("ALTER TABLE ImageTags RENAME COLUMN tagid TO tag").unwrap();
        assert_eq!(go(), Err(Why::Unknown("ImageTags.tagid".into())));
    }

    #[test]
    fn where_its_database_and_its_pictures_are() {
        let of = |text: &str| of_settings(text);
        let sqlite = "[General]\nDatabase Name=/no\n[Database Settings]\nDatabase Name=/home/joe/dk/\nDatabase Type=QSQLITE\n[X]\nDatabase Name=/no";
        assert_eq!(of(sqlite), Ok(Some("/home/joe/dk/digikam4.db".into())));
        assert_eq!(of("[Database Settings]\nDatabase Name=dk\nDatabase Type=QMYSQL"), Err(Why::Foreign));
        assert_eq!(of("[General]\nx=1"), Ok(None));

        let dir = Temp::new();
        std::fs::create_dir_all(dir.path("disk/Képek")).unwrap();
        let disk = dir.path("disk").to_string_lossy().into_owned();
        let mounts = |uuid: &str| if uuid == "1-2" { vec!["/no".into(), disk.clone()] } else { vec![] };
        let wanted = Some(format!("{disk}/Képek"));
        assert_eq!(place("volumeid:?uuid=1-2", "/Képek/", &mounts), wanted);
        assert_eq!(place("volumeid:?uuid=3-4", "/Képek", &mounts), None);
        let share = format!("networkshareid:?mountpath=%2Fno&mountpath={}", disk.replace('/', "%2F"));
        assert_eq!(place(&share, "/Képek", &mounts), wanted);
        assert_eq!(plain("100%25 %C3%A1%"), "100% á%");
    }
}
