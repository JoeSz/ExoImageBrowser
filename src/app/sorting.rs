// Quick sorting: one picture large, a key sends it to a favourite folder, and the next one is there at once. The files
// go in the background; until that is done they are "on their way" and are not shown, whatever the folder says.

use super::work::Job;
use super::{decode, name_of, text_of, App, SortTarget, State, Tr};
use crate::ops::Mode;
use slint::platform::Key;
use slint::{ComponentHandle, Image, SharedString};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How many small pictures are in the strip, before and after the current one.
const BEFORE: usize = 3;
const AFTER: usize = 14;

/// Files that are being sent away. None: still going. A number: gone; a listing that was begun up to then may still
/// have it.
#[derive(Default)]
pub struct OnTheirWay(HashMap<PathBuf, Option<u64>>);

impl OnTheirWay {
    pub fn add(&mut self, file: &Path) {
        self.0.insert(file.to_path_buf(), None);
    }

    /// `read`: the number of the last listing that was begun.
    pub fn done(&mut self, files: &[PathBuf], read: u64) {
        // (The RAW file went with its JPEG.)
        let stems: BTreeSet<PathBuf> = files.iter().map(|file| file.with_extension("")).collect();
        for (_, state) in self.0.iter_mut().filter(|(path, _)| stems.contains(&path.with_extension(""))) {
            *state = Some(read);
        }
    }

    /// Whether a listing with this number may show the file.
    pub fn shows(&self, file: &Path, read: u64) -> bool {
        self.0.get(file).is_none_or(|done| done.is_some_and(|last| read > last))
    }

    /// This listing came: older ones do not matter any more.
    pub fn listed(&mut self, read: u64) {
        self.0.retain(|_, done| done.is_none_or(|last| read <= last));
    }
}

fn current(st: &State) -> Option<PathBuf> {
    st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|f| f.path.clone())
}

impl App {
    pub(super) fn is_sorting(&self) -> bool {
        self.st.borrow().sorting
    }

    pub(super) fn set_sorting(self: &Rc<App>, on: bool) {
        if self.is_sorting() == on {
            return;
        }
        if on {
            self.open_page(None);
        }
        let ui = self.ui();
        self.st.borrow_mut().sorting = on;
        ui.set_sorting(on);
        self.mode_changed();
        if on {
            self.begin_sorting();
        } else {
            self.st.borrow_mut().preview = Default::default();
            ui.set_preview_picture(Image::default());
            let focus = self.st.borrow().grid.pick.focus();
            match focus {
                Some(i) => self.reveal(i),
                None => self.show(),
            }
        }
        ui.invoke_focus_keys();
    }

    /// There is always a current picture.
    pub(super) fn begin_sorting(&self) {
        {
            let mut st = self.st.borrow_mut();
            if !st.sorting {
                return;
            }
            if st.grid.pick.focus().is_none() && !st.grid.files.is_empty() {
                st.grid.pick.step(0, false);
            }
        }
        self.show();
        self.show_preview();
    }

    /// The strip, the folders and the numbers of the sorting view.
    pub(super) fn show_sorting(&self) {
        let ui = self.ui();
        let mut st = self.st.borrow_mut();
        let st = &mut *st;
        let count = st.grid.files.len();
        let focus = st.grid.pick.focus().unwrap_or(0).min(count);
        let near = focus.saturating_sub(BEFORE)..(focus + AFTER).min(count);
        st.grid.look(near.clone(), self.loader());
        let strip: Vec<super::StripPicture> = near
            .map(|i| super::StripPicture {
                index: i as i32,
                picture: st.grid.small(i, self.loader()).unwrap_or_default(),
                ratio: st.grid.ratio(i),
                rejected: st.rejects.has(&st.grid.files[i].path),
                video: decode::is_video(&st.grid.files[i].path),
                locked: crate::sealed::is_locked(&st.grid.files[i].path),
            })
            .collect();
        super::update(&self.strip, strip);
        ui.set_sort_index(focus as i32);
        ui.set_sort_video(current(st).is_some_and(|path| decode::is_video(&path)));
        ui.set_sort_rejected(current(st).is_some_and(|path| st.rejects.has(&path)));
        ui.set_preview_marked(current(st).is_some_and(|path| st.marks.has(&path)));

        for folder in st.settings.favourites.iter().flatten().chain(st.settings.recent.first()) {
            if st.asked.insert(folder.clone()) {
                let _ = self.count.send(folder.clone());
            }
        }
        let target = |key: &str, folder: &PathBuf| SortTarget {
            key: key.into(),
            name: name_of(folder).into(),
            path: text_of(folder),
            count: App::count_text(st, folder),
        };
        let favourites = st.settings.favourites.iter().enumerate();
        let targets: Vec<SortTarget> =
            favourites.filter_map(|(n, f)| Some(target(&((n + 1) % 10).to_string(), f.as_ref()?))).collect();
        super::update(&self.sort_targets, targets);
        ui.set_sort_again(st.settings.recent.first().map(|folder| target("R", folder)).unwrap_or_default());
    }

    pub(super) fn count_rejects(&self) {
        let st = self.st.borrow();
        let count = st.grid.files.iter().filter(|f| st.rejects.has(&f.path)).count();
        self.ui().set_reject_count(count as i32);
    }

    /// Sends the current picture (into a folder, or into the bin with None) and goes to the next one.
    pub(super) fn sort_to(self: &Rc<App>, folder: Option<&Path>, copy: bool) {
        let files = {
            let mut st = self.st.borrow_mut();
            let Some(file) = current(&st) else { return };
            // Already there: it stays, and the next one comes.
            let here = folder.is_some_and(|folder| file.parent() == Some(folder));
            if copy || here {
                drop(st);
                if copy && !here {
                    self.start_sorted(vec![file], folder, true);
                }
                return self.sort_next();
            }
            let i = st.grid.pick.focus().unwrap_or(0);
            let whole = st.grid.with_raw(vec![file.clone()]);
            whole.iter().for_each(|file| st.on_their_way.add(file));
            st.grid.take(i);
            if st.rejects.has(&file) {
                st.rejects.set(std::slice::from_ref(&file), false);
            }
            self.loader().set_files(st.grid.files.clone(), st.grid.side());
            self.ui().set_grid_height(st.grid.arranged().height());
            self.ui().set_count(st.grid.files.len() as i32);
            whole
        };
        self.start_sorted(files, folder, false);
        self.show();
        self.count_rejects();
        self.show_preview();
    }

    fn start_sorted(&self, files: Vec<PathBuf>, folder: Option<&Path>, copy: bool) {
        let mode = if copy { Mode::Copy } else { Mode::Move };
        let job = match folder {
            Some(folder) => {
                // (The key for "once more" knows it at once, not only when the file has arrived.)
                self.st.borrow_mut().settings.sent_to(folder);
                Job::Transfer { files, dest: folder.to_path_buf(), mode }
            }
            None => Job::Bin(files),
        };
        let _ = self.worker.jobs.send(job);
    }

    pub(super) fn sort_next(&self) {
        let last = {
            let st = self.st.borrow();
            st.grid.pick.focus().is_none_or(|i| i + 1 >= st.grid.files.len())
        };
        if last && self.st.borrow().settings.next_folder {
            self.next_folder();
        } else if last {
            self.toast(self.ui().global::<Tr>().invoke_last_picture(), false);
        } else {
            self.preview_step(1);
        }
    }

    /// Marks pictures as rejects, or takes the mark off when all of them have it.
    pub(super) fn toggle_rejects(&self, files: &[PathBuf]) {
        {
            let mut st = self.st.borrow_mut();
            let on = !files.iter().all(|file| st.rejects.has(file));
            st.rejects.set(files, on);
        }
        self.show();
        self.count_rejects();
    }

    pub(super) fn forget_rejects(&self, files: &[PathBuf]) {
        let gone: Vec<PathBuf> = {
            let st = self.st.borrow();
            files.iter().filter(|file| st.rejects.has(file) && !file.exists()).cloned().collect()
        };
        if !gone.is_empty() {
            self.st.borrow_mut().rejects.set(&gone, false);
        }
    }

    /// All rejects of the folder that is shown.
    pub(super) fn bin_rejects(self: &Rc<App>) {
        let files: Vec<PathBuf> = {
            let st = self.st.borrow();
            st.grid.files.iter().map(|f| &f.path).filter(|path| st.rejects.has(path)).cloned().collect()
        };
        self.send(files, "bin", false);
    }

    /// A folder button of the sorting view; "" is the bin.
    pub(super) fn sort_clicked(self: &Rc<App>, path: &str, copy: bool) {
        self.sort_to((!path.is_empty()).then(|| Path::new(path)), copy);
        self.ui().invoke_focus_keys();
    }

    pub(super) fn sort_go(&self, i: i32) {
        let by = i - self.st.borrow().grid.pick.focus().unwrap_or(0) as i32;
        self.preview_step(by);
        self.ui().invoke_focus_keys();
    }

    /// None: not a key of the sorting view, the usual ones may have it.
    pub(super) fn key_in_sorting(
        self: &Rc<App>,
        text: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) -> Option<bool> {
        let is = |keys: &[Key]| keys.iter().any(|key| text == SharedString::from(*key).as_str());
        if matches!(text.as_bytes(), [b'0'..=b'9']) && !shift {
            // Alone it moves, like with Alt; with Ctrl it copies.
            let folder = self.favourite(text);
            match folder {
                Some(folder) => self.sort_to(Some(&folder), ctrl && !alt),
                None => self.toast(self.ui().global::<Tr>().invoke_no_favourite(text.into()), false),
            }
            return Some(true);
        }
        if ctrl || alt {
            return None;
        }
        match () {
            () if is(&[Key::Escape]) => self.set_sorting(false),
            () if is(&[Key::Delete]) && !shift => self.sort_to(None, false),
            () if text == " " || is(&[Key::RightArrow, Key::DownArrow, Key::PageDown]) => self.sort_next(),
            () if is(&[Key::LeftArrow, Key::UpArrow, Key::PageUp, Key::Backspace]) => self.preview_step(-1),
            () if is(&[Key::Home]) => self.preview_step(-i32::MAX),
            () if is(&[Key::End]) => self.preview_step(i32::MAX),
            () if text.eq_ignore_ascii_case("x") => {
                let file = current(&self.st.borrow());
                if let Some(file) = file {
                    let marked = !self.st.borrow().rejects.has(&file);
                    self.toggle_rejects(&[file]);
                    if marked {
                        self.sort_next();
                    }
                }
            }
            () if text.eq_ignore_ascii_case("q") && !shift => {
                let file = current(&self.st.borrow());
                self.toggle_marks(&file.into_iter().collect::<Vec<_>>());
            }
            () if text.eq_ignore_ascii_case("r") => {
                let folder = self.st.borrow().settings.recent.first().cloned();
                match folder {
                    Some(folder) => self.sort_to(Some(&folder), false),
                    None => self.toast(self.ui().global::<Tr>().invoke_no_last_folder(), false),
                }
            }
            // Letters do not jump to names here.
            () if text.chars().all(char::is_alphanumeric) => {}
            () => return None,
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_on_its_way_does_not_come_back() {
        let (a, mut way) = (Path::new("/a.jpg"), OnTheirWay::default());
        assert!(way.shows(a, 1));
        way.add(a);
        // While it goes, no listing shows it.
        assert!(!way.shows(a, 1) && !way.shows(a, 9));
        // It is gone when listing 9 has begun: only a later one knows for sure.
        way.done(&[a.to_path_buf()], 9);
        assert!(!way.shows(a, 9) && way.shows(a, 10));
        way.listed(9);
        assert!(!way.shows(a, 8));
        way.listed(10);
        assert!(way.shows(a, 8));
    }
}
