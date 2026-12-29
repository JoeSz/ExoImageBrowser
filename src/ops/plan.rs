// Looks before anything is done: is the place free, and what belongs to a picture.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Free,
    /// Byte for byte the same file is there already.
    Same,
    /// Another file has this name.
    Taken,
    /// The file is in this folder already.
    Itself,
}

/// Can `from` go into the folder `dest` under its own name?
pub fn check(from: &Path, dest: &Path) -> io::Result<Check> {
    if from.parent().is_some_and(|parent| same_place(parent, dest)) {
        return Ok(Check::Itself);
    }
    let target = dest.join(from.file_name().unwrap_or_default());
    // (Where upper and lower case are the same for the system, `A.JPG` is found for `a.jpg`, too.)
    if std::fs::symlink_metadata(&target).is_err() {
        return Ok(Check::Free);
    }
    Ok(if same_content(from, &target)? { Check::Same } else { Check::Taken })
}

pub(super) fn same_place(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    let (one, two) = (std::fs::metadata(a)?, std::fs::metadata(b)?);
    if !one.is_file() || !two.is_file() || one.len() != two.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut x, mut y) = (vec![0; 1 << 18], vec![0; 1 << 18]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

const JPEG: [&str; 3] = ["jpg", "jpeg", "jpe"];
const RAW: [&str; 22] = [
    "3fr", "arw", "cr2", "cr3", "crw", "dcr", "dng", "erf", "iiq", "kdc", "mef", "mos", "mrw", "nef", "nrw",
    "orf", "pef", "raf", "raw", "rw2", "srw", "x3f",
];

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn is_raw(path: &Path) -> bool {
    RAW.contains(&ending(path).as_str())
}

pub fn is_jpeg(path: &Path) -> bool {
    JPEG.contains(&ending(path).as_str())
}

/// What goes along with a picture: `a.jpg.xmp`, `a.xmp`, and of RAW + JPEG the other one.
pub fn companions(picture: &Path) -> Vec<PathBuf> {
    // (`a.jpg.xmp` belongs to `a.jpg`, not to the encrypted `a.jpg.age`.)
    if crate::sealed::is_sealed(picture) {
        return vec![];
    }
    let (Some(folder), Some(stem)) = (picture.parent(), picture.file_stem()) else { return vec![] };
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    let same_stem: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path != picture && (path.file_stem() == Some(stem) || path.file_stem() == picture.file_name())
        })
        .filter(|path| path.is_file())
        .collect();
    let jpeg = is_jpeg(picture);
    let pair = |path: &PathBuf| {
        path.file_stem() == Some(stem) && ((jpeg && is_raw(path)) || (is_raw(picture) && is_jpeg(path)))
    };
    let mut out: Vec<PathBuf> = same_stem.iter().filter(|path| pair(path)).cloned().collect();
    let group: Vec<_> = std::iter::once(picture).chain(out.iter().map(PathBuf::as_path)).collect();
    let own = |path: &Path| group.iter().any(|member| path.file_stem() == member.file_name());
    // `a.xmp` stays when another picture `a.png` stays, too: nobody knows whose it is.
    let others =
        same_stem.iter().any(|p| p.file_stem() == Some(stem) && ending(p) != "xmp" && !out.contains(p));
    let notes = same_stem.iter().filter(|path| ending(path) == "xmp");
    let notes: Vec<PathBuf> =
        notes.filter(|p| own(p) || (p.file_stem() == Some(stem) && !others)).cloned().collect();
    // Notes of the partner (a.nef.xmp next to a.jpg).
    let partner_notes: Vec<PathBuf> = out
        .iter()
        .map(|partner| {
            let mut name = partner.clone().into_os_string();
            name.push(".xmp");
            PathBuf::from(name)
        })
        .filter(|path| path.is_file() && !notes.contains(path))
        .collect();
    out.extend(notes);
    out.extend(partner_notes);
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn free_same_taken_itself() {
        let dir = Temp::new();
        let file = dir.file("from/a.jpg", b"one");
        dir.file("same/a.jpg", b"one");
        dir.file("other/a.jpg", b"two");
        std::fs::create_dir(dir.path("empty")).unwrap();
        let look = |folder: &str| check(&file, &dir.path(folder)).unwrap();
        assert_eq!(look("empty"), Check::Free);
        assert_eq!(look("same"), Check::Same);
        assert_eq!(look("other"), Check::Taken, "the same size, but other bytes");
        assert_eq!(look("from"), Check::Itself);
        assert_eq!(look("empty/../from"), Check::Itself);
        // A folder with this name is no place for a file either.
        std::fs::create_dir_all(dir.path("odd/a.jpg")).unwrap();
        assert_eq!(look("odd"), Check::Taken);
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn only_the_case_differs_is_taken() {
        let dir = Temp::new();
        let file = dir.file("from/a.jpg", b"one");
        dir.file("other/A.JPG", b"two");
        assert_eq!(check(&file, &dir.path("other")).unwrap(), Check::Taken);
    }

    fn names(picture: &Path) -> Vec<String> {
        companions(picture).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn xmp_and_raw_go_with_the_jpeg() {
        let dir = Temp::new();
        for name in ["a.jpg", "a.NEF", "a.xmp", "a.jpg.xmp", "a.NEF.xmp", "ab.jpg", "ab.xmp", "b.jpg"] {
            dir.file(name, b"x");
        }
        assert_eq!(names(&dir.path("a.jpg")), ["a.NEF", "a.NEF.xmp", "a.jpg.xmp", "a.xmp"]);
        assert_eq!(names(&dir.path("a.NEF")), ["a.NEF.xmp", "a.jpg", "a.jpg.xmp", "a.xmp"]);
        assert!(names(&dir.path("b.jpg")).is_empty());
    }

    #[test]
    fn a_raw_without_jpeg_goes_alone_and_unclear_notes_stay() {
        let dir = Temp::new();
        for name in ["a.cr3", "a.txt", "b.png", "b.jpg", "b.xmp", "b.png.xmp"] {
            dir.file(name, b"x");
        }
        assert!(names(&dir.path("a.cr3")).is_empty());
        assert_eq!(names(&dir.path("b.png")), ["b.png.xmp"]);
    }
}
