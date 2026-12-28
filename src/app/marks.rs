// Pictures that are remembered by their path, over restarts: the rejects, the marked ones (Q), and those the user calls the
// best of their group (Ctrl+B). A mark is something
// else than the selection: it stays until it is taken off, and goes along when the picture is moved or renamed.

use super::{App, Tr};
use crate::ops::Back;
use slint::ComponentHandle;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct Marks {
    file: PathBuf,
    paths: BTreeSet<PathBuf>,
    /// These went into the bin: when they come back, the mark does, too.
    binned: BTreeSet<PathBuf>,
}

impl Marks {
    pub fn open(file: &Path) -> Marks {
        let paths =
            std::fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
        Marks { file: file.to_path_buf(), paths, binned: BTreeSet::new() }
    }

    pub fn has(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }

    pub fn all(&self) -> &BTreeSet<PathBuf> {
        &self.paths
    }

    pub fn set(&mut self, paths: &[PathBuf], on: bool) {
        for path in paths {
            if on {
                self.paths.insert(path.clone());
            } else {
                self.paths.remove(path);
            }
        }
        self.save();
    }

    fn save(&self) {
        let saved = serde_json::to_vec(&self.paths).map(|data| std::fs::write(&self.file, data));
        if let Ok(Err(error)) = saved {
            eprintln!("exoimagebrowser: {} cannot be written: {error}", self.file.display());
        }
    }

    /// Files or whole folders have new places: (old, new).
    pub fn moved(&mut self, ways: &[(&PathBuf, &PathBuf)]) {
        let new_place = |path: &PathBuf| {
            let (rest, new) =
                ways.iter().find_map(|(old, new)| Some((path.strip_prefix(old).ok()?, *new)))?;
            Some(if rest.as_os_str().is_empty() { new.clone() } else { new.join(rest) })
        };
        let paths: BTreeSet<PathBuf> =
            self.paths.iter().map(|path| new_place(path).unwrap_or_else(|| path.clone())).collect();
        if paths != self.paths {
            self.paths = paths;
            self.save();
        }
    }

    pub fn went_to_bin(&mut self, files: &[&PathBuf]) {
        let gone: Vec<PathBuf> = files.iter().filter(|f| self.has(f)).map(|f| f.to_path_buf()).collect();
        if !gone.is_empty() {
            self.set(&gone, false);
            self.binned.extend(gone);
        }
    }

    pub fn came_back(&mut self, files: &[&PathBuf]) {
        let back: Vec<PathBuf> = files.iter().filter_map(|file| self.binned.take(*file)).collect();
        if !back.is_empty() {
            self.set(&back, true);
        }
    }
}

impl App {
    /// Marks pictures, or takes the mark off when all of them have it.
    pub(super) fn toggle_marks(self: &Rc<App>, files: &[PathBuf]) {
        if files.is_empty() {
            return self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false);
        }
        let only_marked = {
            let mut st = self.st.borrow_mut();
            let on = !files.iter().all(|file| st.marks.has(file));
            st.marks.set(files, on);
            st.only_marked
        };
        self.in_both(|app| if only_marked { app.read_again() } else { app.show() });
        if self.preview_is_open() {
            self.show_preview();
        }
    }

    /// Shows only the marked ones, or all again.
    pub(super) fn set_only_marked(self: &Rc<App>, on: bool) {
        self.st.borrow_mut().only_marked = on;
        self.ui().set_only_marked(on);
        self.in_both(|app| app.read_again());
    }

    /// The marks go along with what was done; `undone`: these are the steps back.
    pub(super) fn marks_follow(&self, steps: &[Back], undone: bool) {
        let mut st = self.st.borrow_mut();
        let ways: Vec<(&PathBuf, &PathBuf)> = steps
            .iter()
            .filter_map(|step| match step {
                Back::Move { now, was } if undone => Some((now, was)),
                Back::Move { now, was } => Some((was, now)),
                _ => None,
            })
            .collect();
        st.marks.moved(&ways);
        st.best.moved(&ways);
        let binned: Vec<&PathBuf> = steps
            .iter()
            .filter_map(|step| match step {
                Back::FromBin(token) => Some(&token.original),
                _ => None,
            })
            .collect();
        if undone {
            st.marks.came_back(&binned);
            st.best.came_back(&binned);
        } else {
            st.marks.went_to_bin(&binned);
            st.best.went_to_bin(&binned);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn a_mark_goes_along_and_comes_back_from_the_bin() {
        let dir = Temp::new();
        let file = dir.path("marked.json");
        let path = |text: &str| PathBuf::from(text);
        let mut marks = Marks::open(&file);
        marks.set(&[path("/a/1.jpg"), path("/a/b/2.jpg"), path("/ab/3.jpg")], true);
        marks.moved(&[(&path("/a/b"), &path("/c")), (&path("/a/1.jpg"), &path("/a/one.jpg"))]);
        assert!(marks.has(Path::new("/c/2.jpg")) && marks.has(Path::new("/a/one.jpg")));
        assert!(marks.has(Path::new("/ab/3.jpg")) && !marks.has(Path::new("/a/1.jpg")));
        marks.went_to_bin(&[&path("/ab/3.jpg"), &path("/x.jpg")]);
        assert!(!Marks::open(&file).has(Path::new("/ab/3.jpg")));
        marks.came_back(&[&path("/ab/3.jpg"), &path("/x.jpg")]);
        let marks = Marks::open(&file);
        assert!(marks.has(Path::new("/ab/3.jpg")) && !marks.has(Path::new("/x.jpg")));
    }
}
