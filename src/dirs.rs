// Folders: what is in one, in which order, the drives, and the tree on the left.
// Reading a folder may take long (a sleeping disk, the network), so nothing in the tree reads by itself: it says what
// it needs, the window reads that in the background and gives it to `fill`.

use crate::ops::{is_jpeg, is_raw};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    /// The RAW file of the same picture and its size, when both are shown as one.
    pub raw: Option<(PathBuf, u64)>,
}

impl Entry {
    /// With the RAW file.
    pub fn whole_size(&self) -> u64 {
        self.size + self.raw.as_ref().map_or(0, |(_, size)| *size)
    }

    pub fn name(&self) -> String {
        name_of(&self.path)
    }
}

#[derive(Debug, Default)]
pub struct Listing {
    pub folders: Vec<PathBuf>,
    pub files: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Name,
    Date,
    Size,
    Kind,
}

pub fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn is_hidden(path: &Path) -> bool {
    name_of(path).starts_with('.')
}

/// Folders and the files `wanted` says yes to; both in name order, hidden ones left out.
pub fn list(dir: &Path, wanted: impl Fn(&Path) -> bool) -> io::Result<Listing> {
    let mut out = Listing::default();
    for entry in std::fs::read_dir(dir)? {
        // One entry that cannot be read does not hide the others.
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if is_hidden(&path) {
            continue;
        }
        // (Follows links: a link to a folder is a folder.)
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.is_dir() {
            out.folders.push(path);
        } else if wanted(&path) {
            out.files.push(Entry {
                size: meta.len(),
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                path,
                raw: None,
            });
        }
    }
    out.folders.sort_by(|a, b| by_name(a, b));
    sort(&mut out.files, Sort::Name, false);
    Ok(out)
}

fn by_name(a: &Path, b: &Path) -> Ordering {
    let (x, y) = (name_of(a), name_of(b));
    // The second one only for names that differ in upper and lower case: always the same order.
    natord::compare_ignore_case(&x, &y).then_with(|| x.cmp(&y))
}

/// Files that are equal in what is asked for stay in name order, also when it is reversed.
pub fn sort(files: &mut [Entry], by: Sort, reversed: bool) {
    let kind = |e: &Entry| e.path.extension().unwrap_or_default().to_ascii_lowercase();
    files.sort_by(|a, b| {
        let order = match by {
            Sort::Name => by_name(&a.path, &b.path),
            Sort::Date => a.modified.cmp(&b.modified),
            Sort::Size => a.whole_size().cmp(&b.whole_size()),
            Sort::Kind => kind(a).cmp(&kind(b)),
        };
        let order = if reversed { order.reverse() } else { order };
        order.then_with(|| by_name(&a.path, &b.path))
    });
}

/// A RAW file beside the JPEG of the same picture is no file of its own any more: the JPEG has it.
pub fn join_raw(files: &mut Vec<Entry>) {
    let stem = |e: &Entry| e.path.with_extension("");
    let jpegs: BTreeSet<PathBuf> = files.iter().filter(|e| is_jpeg(&e.path)).map(stem).collect();
    let mut raws = BTreeMap::new();
    files.retain(|e| {
        let stem = stem(e);
        // (A second RAW file with this name stays visible.)
        let joins = is_raw(&e.path) && jpegs.contains(&stem) && !raws.contains_key(&stem);
        if joins {
            raws.insert(stem, (e.path.clone(), e.size));
        }
        !joins
    });
    for file in files.iter_mut().filter(|e| is_jpeg(&e.path)) {
        // (One that was joined before keeps its RAW file.)
        file.raw = raws.remove(&stem(file)).or(file.raw.take());
    }
}

// ---------- drives ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    pub path: PathBuf,
    pub name: String,
}

/// The home folder first, then what is connected.
pub fn drives() -> Vec<Drive> {
    let home = std::env::home_dir().filter(|home| !home.as_os_str().is_empty());
    let home = home.map(|path| Drive { name: name_of(&path), path });
    home.into_iter().chain(connected()).collect()
}

#[cfg(target_os = "linux")]
fn connected() -> Vec<Drive> {
    mounted(&std::fs::read_to_string("/proc/self/mounts").unwrap_or_default())
}

/// The places where drives of the user appear, from the text of /proc/self/mounts.
#[cfg(any(target_os = "linux", test))]
fn mounted(mounts: &str) -> Vec<Drive> {
    let places = mounts.lines().filter_map(|line| line.split(' ').nth(1)).map(unescaped);
    let ours = |p: &String| ["/run/media/", "/media/", "/mnt/"].iter().any(|start| p.starts_with(start));
    let found: BTreeSet<PathBuf> = places.filter(ours).map(PathBuf::from).collect();
    found.into_iter().map(|path| Drive { name: name_of(&path), path }).collect()
}

/// A space is written as \040 there.
#[cfg(any(target_os = "linux", test))]
fn unescaped(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = after
            .get(..3)
            .and_then(|d| std::str::from_utf8(d).ok())
            .and_then(|d| u8::from_str_radix(d, 8).ok());
        match code {
            Some(code) if first == b'\\' => {
                out.push(code);
                rest = &after[3..];
            }
            _ => {
                out.push(first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(windows)]
fn connected() -> Vec<Drive> {
    // SAFETY: a plain question without arguments. (The drives are not touched: an empty one may take seconds.)
    let bits = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    let letters = (0..26u8).filter(|n| bits & (1 << n) != 0).map(|n| char::from(b'A' + n));
    letters.map(|c| Drive { path: PathBuf::from(format!("{c}:\\")), name: format!("{c}:") }).collect()
}

#[cfg(target_os = "macos")]
fn connected() -> Vec<Drive> {
    let volumes = std::fs::read_dir("/Volumes").into_iter().flatten().flatten().map(|e| e.path());
    let mut found: Vec<PathBuf> = volumes.filter(|p| !is_hidden(p)).collect();
    found.sort();
    found.into_iter().map(|path| Drive { name: name_of(&path), path }).collect()
}

// ---------- tree ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inside {
    /// Not looked at yet.
    Unknown,
    Folders(Vec<PathBuf>),
    /// Not there or not allowed: stays in the tree, with a mark.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub open: bool,
    /// No arrow when it is known that there is nothing inside.
    pub arrow: bool,
    pub unreadable: bool,
}

#[derive(Debug, Default)]
pub struct Tree {
    roots: Vec<Drive>,
    open: BTreeSet<PathBuf>,
    inside: BTreeMap<PathBuf, Inside>,
}

impl Tree {
    pub fn new(roots: Vec<Drive>) -> Tree {
        Tree { roots, ..Tree::default() }
    }

    pub fn set_roots(&mut self, roots: Vec<Drive>) {
        self.roots = roots;
    }

    pub fn is_root(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| root.path == path)
    }

    pub fn is_open(&self, path: &Path) -> bool {
        self.open.contains(path)
    }

    /// True: its folders have to be read now (then `fill`).
    pub fn open(&mut self, path: &Path) -> bool {
        self.open.insert(path.to_path_buf());
        !matches!(self.inside.get(path), Some(Inside::Folders(_)))
    }

    pub fn close(&mut self, path: &Path) {
        self.open.remove(path);
    }

    pub fn fill(&mut self, path: &Path, folders: io::Result<Vec<PathBuf>>) {
        self.inside.insert(path.to_path_buf(), folders.map_or(Inside::Unreadable, Inside::Folders));
    }

    /// Opens everything above a folder, so that it can be seen. Gives the folders that have to be read for that,
    /// from the top down.
    pub fn reveal(&mut self, path: &Path) -> Vec<PathBuf> {
        let above = |root: &&Drive| path.starts_with(&root.path);
        // The deepest root: a drive that is mounted inside the home folder is a root of its own.
        let Some(root) = self.roots.iter().filter(above).max_by_key(|r| r.path.as_os_str().len()) else {
            return vec![];
        };
        let root = root.path.clone();
        let mut parents: Vec<PathBuf> =
            path.ancestors().skip(1).take_while(|p| p.starts_with(&root)).map(Path::to_path_buf).collect();
        parents.reverse();
        parents.into_iter().filter(|parent| self.open(parent)).collect()
    }

    /// A folder was renamed, moved or removed: what was known below it is forgotten.
    pub fn forget(&mut self, path: &Path) {
        self.open.retain(|p| !p.starts_with(path));
        self.inside.retain(|p, _| !p.starts_with(path));
    }

    pub fn rows(&self) -> Vec<TreeRow> {
        let mut out = Vec::new();
        for root in &self.roots {
            self.add(&root.path, root.name.clone(), 0, &mut out);
        }
        out
    }

    fn add(&self, path: &Path, name: String, depth: usize, out: &mut Vec<TreeRow>) {
        let inside = self.inside.get(path).unwrap_or(&Inside::Unknown);
        let open = self.is_open(path);
        out.push(TreeRow {
            path: path.to_path_buf(),
            name,
            depth,
            open,
            arrow: !matches!(inside, Inside::Folders(f) if f.is_empty()) && *inside != Inside::Unreadable,
            unreadable: *inside == Inside::Unreadable,
        });
        if let (true, Inside::Folders(folders)) = (open, inside) {
            for folder in folders {
                self.add(folder, name_of(folder), depth + 1, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use std::time::Duration;

    fn entry(name: &str, size: u64, second: u64) -> Entry {
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(second);
        Entry { path: name.into(), size, modified, raw: None }
    }

    fn names(files: &[Entry]) -> Vec<String> {
        files.iter().map(Entry::name).collect()
    }

    #[test]
    fn hidden_and_unsupported_files_are_left_out() {
        let dir = Temp::new();
        for name in ["img_10.jpg", "img_2.jpg", "notes.txt", ".hidden.jpg"] {
            dir.file(name, b"x");
        }
        for name in ["Folder 10", "Folder 9", ".git"] {
            std::fs::create_dir(dir.path(name)).unwrap();
        }
        let found = list(dir.root(), |p| p.extension().is_some_and(|e| e == "jpg")).unwrap();
        assert_eq!(names(&found.files), ["img_2.jpg", "img_10.jpg"]);
        assert_eq!(found.folders, [dir.path("Folder 9"), dir.path("Folder 10")]);
        assert!(list(&dir.path("not there"), |_| true).is_err());
    }

    #[test]
    fn order() {
        let mut files = [entry("b10.png", 5, 3), entry("B2.jpg", 5, 1), entry("a.jpg", 9, 2)];
        sort(&mut files, Sort::Name, false);
        assert_eq!(names(&files), ["a.jpg", "B2.jpg", "b10.png"]);
        sort(&mut files, Sort::Date, true);
        assert_eq!(names(&files), ["b10.png", "a.jpg", "B2.jpg"]);
        // The two with 5 bytes stay in name order, both ways.
        sort(&mut files, Sort::Size, false);
        assert_eq!(names(&files), ["B2.jpg", "b10.png", "a.jpg"]);
        sort(&mut files, Sort::Size, true);
        assert_eq!(names(&files), ["a.jpg", "B2.jpg", "b10.png"]);
        sort(&mut files, Sort::Kind, false);
        assert_eq!(names(&files), ["a.jpg", "B2.jpg", "b10.png"]);
    }

    #[test]
    fn raw_and_jpeg_are_one() {
        let mut files: Vec<Entry> = ["a.CR2", "a.jpg", "b.nef", "c.jpg", "c.png", "d.arw", "d.dng", "d.JPG"]
            .map(|name| entry(name, 10, 1))
            .into();
        join_raw(&mut files);
        assert_eq!(names(&files), ["a.jpg", "b.nef", "c.jpg", "c.png", "d.dng", "d.JPG"]);
        let raw = |i: usize| files[i].raw.as_ref().map(|(path, _)| path.to_str().unwrap());
        assert_eq!([raw(0), raw(2), raw(5)], [Some("a.CR2"), None, Some("d.arw")]);
        assert_eq!((files[0].whole_size(), files[0].size), (20, 10));
    }

    #[test]
    fn drives_of_linux() {
        let text = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /run/media/anna/Storage\\0406TB btrfs rw 0 0\n\
                    tmpfs /run tmpfs rw 0 0\n/dev/sdc1 /mnt/Öreg\\134lemez ext4 rw 0 0\n";
        let found = mounted(text);
        let names: Vec<_> = found.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Öreg\\lemez", "Storage 6TB"]);
    }

    fn tree() -> Tree {
        Tree::new(vec![Drive { path: "/home/anna".into(), name: "anna".into() }])
    }

    #[test]
    fn reveal_opens_every_parent() {
        let mut tree = tree();
        let to_read = tree.reveal(Path::new("/home/anna/Pictures/2026"));
        assert_eq!(to_read, [PathBuf::from("/home/anna"), PathBuf::from("/home/anna/Pictures")]);
        tree.fill(Path::new("/home/anna"), Ok(vec!["/home/anna/Music".into(), "/home/anna/Pictures".into()]));
        tree.fill(Path::new("/home/anna/Pictures"), Ok(vec!["/home/anna/Pictures/2026".into()]));
        tree.fill(Path::new("/home/anna/Pictures/2026"), Ok(vec![]));
        let rows: Vec<_> = tree.rows().into_iter().map(|r| (r.name, r.depth, r.open, r.arrow)).collect();
        let row = |name: &str, depth, open, arrow| (name.to_string(), depth, open, arrow);
        assert_eq!(
            rows,
            [
                row("anna", 0, true, true),
                row("Music", 1, false, true),
                row("Pictures", 1, true, true),
                row("2026", 2, false, false)
            ]
        );
        // Known already: nothing to read again. Outside of the tree: nothing happens.
        assert!(tree.reveal(Path::new("/home/anna/Pictures/2026")).is_empty());
        assert!(tree.reveal(Path::new("/opt/x")).is_empty());
    }

    #[test]
    fn a_folder_that_cannot_be_read_is_marked_not_dropped() {
        let mut tree = tree();
        assert!(tree.open(Path::new("/home/anna")));
        tree.fill(Path::new("/home/anna"), Err(io::ErrorKind::PermissionDenied.into()));
        let rows = tree.rows();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].unreadable && !rows[0].arrow);
        // It may be there again: opening asks once more.
        assert!(tree.open(Path::new("/home/anna")));
    }

    #[test]
    fn a_moved_folder_is_forgotten_with_all_below() {
        let mut tree = tree();
        tree.reveal(Path::new("/home/anna/a/b/c"));
        tree.fill(Path::new("/home/anna/a/b"), Ok(vec!["/home/anna/a/b/c".into()]));
        tree.forget(Path::new("/home/anna/a"));
        assert!(tree.is_open(Path::new("/home/anna")) && !tree.is_open(Path::new("/home/anna/a/b")));
    }
}
