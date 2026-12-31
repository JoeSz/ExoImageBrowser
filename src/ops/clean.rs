// Takes what is written about a picture out of the file (all of it, or only the place): from the files themselves, with
// the originals in the bin, or into clean copies in another folder.

use super::bin::Bin;
use super::journal::{Back, Entry, What};
use super::plan::companions;
use super::run::{Outcome, Progress, Reason, Skipped};
use super::shrink::replace;
use crate::{blocks, sealed};
use exoimage_core::image_io::{edit_metadata, MetaEdit};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub use exoimage_core::image_io::Clean;

/// `into`: copies go there; None: the files themselves.
pub fn clean(
    files: &[PathBuf],
    what: Clean,
    into: Option<&Path>,
    bin: &dyn Bin,
    stop: &AtomicBool,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    for (n, path) in files.iter().enumerate() {
        news(Progress { done: n, all: files.len() });
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        match one(path, what, into, bin) {
            Ok(steps) => {
                out.done += 1;
                undo.extend(steps);
            }
            Err(text) => out.skipped.push(Skipped { path: path.clone(), reason: Reason::Failed(text) }),
        }
    }
    news(Progress { done: files.len(), all: files.len() });
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Clean, out.done, into, undo));
    out
}

fn one(path: &Path, what: Clean, into: Option<&Path>, bin: &dyn Bin) -> Result<Vec<Back>, String> {
    let text = |error: std::io::Error| error.to_string();
    let before = fs::metadata(path).map_err(text)?;
    let data = sealed::read(path)?;
    let edit = MetaEdit { clean: what, ..MetaEdit::default() };
    let cleaned =
        |data: &[u8]| edit_metadata(data, &edit).map(|edited| edited.data).map_err(|error| error.to_string());
    let new = std::panic::catch_unwind(|| match what {
        Clean::All if blocks::is_heif(&data) => blocks::bare(&data),
        _ if blocks::is_heif(&data) => {
            blocks::changed(&data, |file| file.write(&cleaned(&file.read().map_err(text)?)?))
        }
        _ => cleaned(&data),
    });
    let new = new.map_err(|_| "the file is damaged".to_string())??;
    if let Some(folder) = into {
        // (With the date of now: the old one would tell something, too.)
        return Ok(vec![new_file(&free(folder, path), new, path)?]);
    }
    let all = what == Clean::All;
    let mut steps = Vec::new();
    // Beside the file: what KDE keeps there goes with `extras`, and the XMP file of other programs into the bin.
    if new != data || all {
        steps.push(replace(path, &new, &before, !all, bin)?);
    }
    if all {
        let is_xmp = |p: &PathBuf| p.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("xmp"));
        // (`a.nef.xmp` belongs to the RAW file.)
        let own = |p: &PathBuf| p.file_stem() == path.file_name() || p.file_stem() == path.file_stem();
        for beside in companions(path).into_iter().filter(|p| is_xmp(p) && own(p)) {
            steps.push(Back::FromBin(bin.put(&beside).map_err(|error| error.to_string())?));
        }
    }
    Ok(steps)
}

/// A new file, and the way back. It is encrypted like the picture it was made of, if that one is.
pub(super) fn new_file(place: &Path, data: Vec<u8>, of: &Path) -> Result<Back, String> {
    let sealed = sealed::for_disk(of, &data)?;
    let out = sealed.as_ref().map_or(&data, |sealed| &sealed.data);
    let size = out.len() as u64;
    let mut file = File::create_new(place).map_err(|error| error.to_string())?;
    if let Err(error) = file.write_all(out).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(place);
        return Err(error.to_string());
    }
    drop(file);
    if let Some(sealed) = sealed {
        sealed::written(place, sealed, Arc::new(data));
    }
    Ok(Back::Copy { path: place.to_path_buf(), size, from: None })
}

/// "a.jpg", or "a (2).jpg" when that is taken.
pub(super) fn free(folder: &Path, path: &Path) -> PathBuf {
    let stem = sealed::stem(path);
    let ending = Some(sealed::ending(path)).filter(|ending| !ending.is_empty());
    let ending = ending.map(|ending| format!(".{ending}")).unwrap_or_default();
    let names =
        std::iter::once(format!("{stem}{ending}")).chain((2..).map(|n| format!("{stem} ({n}){ending}")));
    let mut places = names.map(|name| folder.join(name));
    places.find(|place| fs::symlink_metadata(place).is_err()).expect("some number is free")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Values;
    use crate::ops::testing::{FolderBin, Temp};
    use crate::ops::Journal;

    #[test]
    fn from_the_files_and_into_copies() {
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let path = dir.file("a.jpg", &photo);
        let about = Values {
            title: Some("Kikötő".into()),
            place: Some("46.9076, 18.0465".into()),
            taken: Some("2024-07-15 14:03:22".into()),
            ..Values::default()
        };
        about.write(&path).unwrap();
        dir.file("a.jpg.xmp", b"notes");
        let other = dir.file("b.txt", b"no picture");
        fs::create_dir(dir.path("out")).unwrap();
        let bin = FolderBin(Temp::new());
        let mut journal = Journal::open(&dir.path("undo.json"));
        let files = [path.clone(), other.clone()];
        let go = |what, into: Option<&Path>| clean(&files, what, into, &bin, &AtomicBool::new(false), |_| {});
        // Copies: the original stays as it is.
        let out = dir.path("out");
        for _ in 0..2 {
            let done = go(Clean::All, Some(&out));
            assert_eq!((done.done, done.skipped.len()), (1, 1));
            journal.push(done.entry.unwrap()).unwrap();
        }
        assert!(out.join("a.jpg").exists() && out.join("a (2).jpg").exists());
        let copy = Values::of_file(&out.join("a.jpg"));
        assert_eq!(
            (copy.title.as_deref(), copy.place.as_deref(), copy.taken.as_deref()),
            (Some(""), Some(""), Some(""))
        );
        assert!(about.other_than(&Values::of_file(&path)).is_empty());
        // Only the place.
        let done = go(Clean::Gps, None);
        journal.push(done.entry.unwrap()).unwrap();
        let now = Values::of_file(&path);
        assert_eq!((now.title.as_deref(), now.place.as_deref()), (Some("Kikötő"), Some("")));
        assert!(dir.path("a.jpg.xmp").exists());
        let done = go(Clean::All, None);
        journal.push(done.entry.unwrap()).unwrap();
        assert_eq!(Values::of_file(&path).title.as_deref(), Some(""));
        assert!(!dir.path("a.jpg.xmp").exists());
        for _ in 0..4 {
            assert_eq!(journal.undo(&bin).unwrap().left, []);
        }
        assert!(about.other_than(&Values::of_file(&path)).is_empty());
        assert!(dir.path("a.jpg.xmp").exists() && !out.join("a.jpg").exists());
        assert_eq!(fs::read(&other).unwrap(), b"no picture");
    }

    #[test]
    fn also_out_of_a_heic_file() {
        let dir = Temp::new();
        let path = dir.file("a.heic", &crate::blocks::tests::heic(96, 64));
        let about = Values {
            title: Some("Kikötő".into()),
            place: Some("46.9076, 18.0465".into()),
            ..Values::default()
        };
        about.write(&path).unwrap();
        let bin = FolderBin(Temp::new());
        let go = |what| clean(std::slice::from_ref(&path), what, None, &bin, &AtomicBool::new(false), |_| {});
        assert_eq!(go(Clean::Gps).done, 1);
        let now = Values::of_file(&path);
        assert_eq!((now.title.as_deref(), now.place.as_deref()), (Some("Kikötő"), Some("")));
        assert!(now.taken.is_some_and(|taken| !taken.is_empty()));
        assert_eq!(go(Clean::All).done, 1);
        let now = Values::of_file(&path);
        assert_eq!((now.title.as_deref(), now.taken.as_deref()), (Some(""), Some("")));
        assert!(heifer::decode(&fs::read(&path).unwrap()).is_ok());
    }
}
