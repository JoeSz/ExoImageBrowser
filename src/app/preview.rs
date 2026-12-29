// One picture as large as the window (F3). The next and the previous one are read in advance.

use super::work::Wish;
use super::App;
use crate::{decode, sealed, texts};
use slint::{ComponentHandle, Image};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct State {
    open: bool,
    /// None: it cannot be shown.
    pictures: HashMap<PathBuf, Option<Image>>,
}

impl State {
    /// These are read again.
    pub(super) fn forget(&mut self, which: impl Fn(&Path) -> bool) {
        self.pictures.retain(|path, _| !which(path));
    }
}

impl App {
    pub(super) fn preview_is_open(&self) -> bool {
        self.st.borrow().preview.open
    }

    pub(super) fn open_preview(&self) {
        if self.st.borrow().grid.pick.focus().is_none() {
            return;
        }
        self.st.borrow_mut().preview.open = true;
        self.ui().set_preview_open(true);
        self.show_preview();
    }

    pub(super) fn close_preview(&self) {
        let sorting = self.is_sorting();
        if !sorting {
            self.st.borrow_mut().preview = State::default();
        }
        self.st.borrow_mut().preview.open = false;
        let ui = self.ui();
        ui.set_preview_open(false);
        ui.set_full(false);
        ui.invoke_focus_keys();
        if sorting {
            return self.begin_sorting();
        }
        ui.set_preview_picture(Image::default());
        let focus = self.st.borrow().grid.pick.focus();
        if let Some(i) = focus {
            self.reveal(i);
        }
    }

    /// The folder has changed below it.
    pub(super) fn preview_follows(&self) {
        // (It is always the preview of the active pane.)
        if self.preview_is_open() && !self.aside.get() {
            if self.st.borrow().grid.pick.focus().is_some() {
                self.show_preview();
            } else {
                self.close_preview();
            }
        }
    }

    pub(super) fn preview_step(&self, by: i32) {
        {
            let mut st = self.st.borrow_mut();
            let last = st.grid.files.len().saturating_sub(1);
            let Some(focus) = st.grid.pick.focus() else { return };
            if by == 1 && focus == last && st.settings.next_folder {
                drop(st);
                return self.next_folder();
            }
            let to = focus.saturating_add_signed(by as isize).min(last);
            st.grid.pick.step(to, false);
        }
        if self.is_sorting() {
            self.show();
        }
        self.show_preview();
    }

    pub(super) fn show_preview(&self) {
        let ui = self.ui();
        let wish = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            let Some(i) = st.grid.pick.focus().filter(|i| *i < st.grid.files.len()) else { return };
            let file = &st.grid.files[i];
            let near = [Some(i), Some(i + 1), i.checked_sub(1), st.sorting.then_some(i + 2)];
            let paths: Vec<PathBuf> = near
                .into_iter()
                .flatten()
                .filter_map(|i| st.grid.files.get(i))
                .map(|f| f.path.clone())
                .collect();
            st.preview.pictures.retain(|path, _| paths.contains(path));
            let large = st.preview.pictures.get(&file.path);
            // Until it is there: the small one.
            let shown = match large {
                Some(picture) => picture.clone(),
                None => st.grid.picture(i),
            };
            ui.set_preview_name(file.name().into());
            ui.set_preview_place(format!("{} / {}", i + 1, st.grid.files.len()).into());
            let details = [
                st.grid.pixels_text(i),
                crate::video::length(&file.path).unwrap_or_default(),
                texts::size(file.whole_size(), st.comma),
                texts::date(file.modified),
            ];
            let details: Vec<String> = details.into_iter().filter(|text| !text.is_empty()).collect();
            ui.set_preview_details(details.join("  ·  ").into());
            ui.set_preview_picture(shown.unwrap_or_default());
            ui.set_preview_broken(matches!(large, Some(None)));
            ui.set_preview_ready(large.is_some());
            ui.set_preview_locked(sealed::is_locked(&file.path));
            ui.set_preview_selected(st.grid.pick.is_selected(i));
            ui.set_preview_marked(st.marks.has(&file.path));
            let size = ui.window().size();
            let missing =
                paths.into_iter().filter(|p| decode::is_shown(p) && !st.preview.pictures.contains_key(p));
            Wish {
                paths: missing.collect(),
                width: size.width.max(200),
                height: size.height.max(200),
                align: false,
            }
        };
        if !wish.paths.is_empty() {
            let _ = self.large.send(wish);
        }
    }

    pub(super) fn large_ready(&self, path: PathBuf, picture: Option<Image>, turns: usize) {
        // (Its password was forgotten meanwhile.)
        let picture = picture.filter(|_| !sealed::is_locked(&path));
        if self.is_comparing() {
            let known = self.st.borrow().compare.paths.contains(&path);
            if known {
                let compare = &mut self.st.borrow_mut().compare;
                compare.turns.insert(path.clone(), turns);
                compare.pictures.insert(path, picture);
            }
            if known {
                self.show_compare();
            }
            return;
        }
        let current = {
            let mut st = self.st.borrow_mut();
            if !st.preview.open && !st.sorting {
                return;
            }
            st.preview.pictures.insert(path.clone(), picture);
            st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).is_some_and(|f| f.path == path)
        };
        if current {
            self.show_preview();
        }
    }
}
