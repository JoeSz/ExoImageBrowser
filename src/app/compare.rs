// Two to four pictures side by side, with one zoom for all. The one that is worse goes into the bin with one key.

use super::work::Wish;
use super::{model, App, ComparePicture, Tr};
use crate::{sealed, texts};
use slint::{ComponentHandle, Image};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MOST: usize = 4;
/// Large enough to zoom in; four whole photos of a modern camera would fill the memory.
const SIDE: u32 = 4000;

#[derive(Default)]
pub struct State {
    pub paths: Vec<PathBuf>,
    pub active: usize,
    /// None: it cannot be shown.
    pub pictures: HashMap<PathBuf, Option<Image>>,
    /// Those that lie another way in their file are shown turned: so many times by 90 degrees.
    pub turns: HashMap<PathBuf, usize>,
}

impl State {
    pub(super) fn has_sealed(&self) -> bool {
        self.paths.iter().any(|path| sealed::is_sealed(path))
    }
}

fn can_be_seen(path: &Path) -> bool {
    crate::decode::is_picture(path) || (sealed::is_sealed(path) && !sealed::is_locked(path))
}

/// "best", "chosen by you", "same file", "97 %", "97 %, turned"; `one`: they are measured with the picture that was asked for.
pub fn note(tr: &Tr, like: &crate::index::Like, one: bool) -> slint::SharedString {
    match like.percent {
        _ if like.first && one => tr.invoke_this_one(),
        _ if like.first && like.chosen => tr.invoke_best_chosen(),
        _ if like.first => tr.invoke_best(),
        None => tr.invoke_same_file(),
        Some(percent) if like.turned => tr.invoke_turned(i32::from(percent)),
        Some(percent) => format!("{percent} %").into(),
    }
}

impl App {
    pub(super) fn is_comparing(&self) -> bool {
        !self.st.borrow().compare.paths.is_empty()
    }

    /// The selected ones; with one or none selected: the current one and the others of its group, or the next one.
    pub(super) fn open_compare(&self) {
        let paths = {
            let st = self.st.borrow();
            let chosen: Vec<usize> = st.grid.pick.selected().iter().copied().collect();
            let places = if chosen.len() > 1 {
                chosen
            } else {
                let Some(current) = st.grid.pick.focus().filter(|i| *i < st.grid.files.len()) else {
                    drop(st);
                    return self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false);
                };
                let group = |i: usize| st.grid.alike.get(&st.grid.files[i].path).map(|like| like.group);
                match group(current) {
                    Some(number) => {
                        // The best one, and those from the current one on.
                        let all: Vec<usize> =
                            (0..st.grid.files.len()).filter(|i| group(*i) == Some(number)).collect();
                        let rest = all.iter().copied().skip(1).filter(|i| *i >= current || all.len() <= MOST);
                        all.first().copied().into_iter().chain(rest).collect()
                    }
                    None => vec![current, current + 1],
                }
            };
            st.grid.paths(&places)
        };
        let paths: Vec<PathBuf> = paths.into_iter().filter(|path| can_be_seen(path)).take(MOST).collect();
        if paths.len() < 2 {
            return self.toast(self.ui().global::<Tr>().invoke_two_for_comparing(), false);
        }
        self.compare_these(paths);
    }

    pub(super) fn compare_these(&self, paths: Vec<PathBuf>) {
        self.st.borrow_mut().compare = State { paths: paths.clone(), ..State::default() };
        let _ = self.large.send(Wish { paths, width: SIDE, height: SIDE, align: true });
        self.ui().invoke_reset_compare();
        self.show_compare();
    }

    pub(super) fn close_compare(&self) {
        self.st.borrow_mut().compare = State::default();
        let ui = self.ui();
        // Back to where the trial came from.
        let trial = std::mem::take(&mut self.st.borrow_mut().tidy.trial);
        if trial {
            let _ = std::fs::remove_dir_all(self.data.join("trial"));
            ui.set_shrink_open(true);
        }
        ui.set_compared(model(vec![]));
        ui.invoke_focus_keys();
        self.show();
    }

    pub(super) fn show_compare(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let st = self.st.borrow();
        let one = st.looking.alike.as_ref().is_some_and(|alike| alike.to.is_some());
        let row = |path: &PathBuf| {
            let i = st.grid.place_of(path);
            let file = i.map(|i| &st.grid.files[i]);
            let large = st.compare.pictures.get(path);
            let like = st.grid.alike.get(path);
            // (A small one that lies another way would only jump.)
            let small =
                || i.filter(|_| !like.is_some_and(|like| like.turned)).and_then(|i| st.grid.picture(i));
            let details = i.zip(file).map(|(i, file)| {
                let size = texts::size(file.whole_size(), st.comma);
                [st.grid.pixels_text(i), size, texts::date(file.modified)].join("  ·  ")
            });
            // (A trial is not in the folder.)
            let details = details.or_else(|| {
                let meta = std::fs::metadata(path).ok()?;
                Some(texts::size(meta.len(), st.comma))
            });
            let is_trial = st.tidy.trial && i.is_none();
            let note = if is_trial { Some(tr.invoke_trial()) } else { None };
            ComparePicture {
                picture: large.cloned().flatten().or_else(small).unwrap_or_default(),
                name: crate::dirs::name_of(path).into(),
                folder: super::text_of(path.parent().unwrap_or(path)),
                details: details.unwrap_or_default().into(),
                note: note.or_else(|| Some(self::note(&tr, like?, one))).unwrap_or_default(),
                turned: st.compare.turns.get(path).map_or(0, |turns| (*turns).min(4 - turns) as i32 * 90),
                broken: matches!(large, Some(None)),
                can_be_best: !one && like.is_some_and(|like| !(like.first && like.chosen)),
            }
        };
        ui.set_compared(model(st.compare.paths.iter().map(row).collect()));
        ui.set_compare_active(st.compare.active as i32);
        ui.set_compare_trial(st.tidy.trial);
    }

    pub(super) fn compare_activate(&self, i: i32) {
        {
            let compare = &mut self.st.borrow_mut().compare;
            compare.active = (i.max(0) as usize).min(compare.paths.len().saturating_sub(1));
        }
        self.show_compare();
    }

    pub(super) fn compare_best(self: &Rc<App>, i: i32) {
        let path = self.st.borrow().compare.paths.get(i.max(0) as usize).cloned();
        self.choose_best(path);
    }

    /// This one goes into the bin; with only one left there is nothing to compare any more.
    pub(super) fn compare_bin(self: &Rc<App>, i: i32) {
        // (Here nothing is decided yet.)
        if self.st.borrow().tidy.trial {
            return;
        }
        let path = {
            let compare = &self.st.borrow().compare;
            compare.paths.get(i.max(0) as usize).cloned()
        };
        let files = self.guarded(path.into_iter().collect());
        let Some(path) = files.first().cloned() else { return };
        self.send(files, "bin", false);
        let left = {
            let compare = &mut self.st.borrow_mut().compare;
            compare.paths.retain(|known| *known != path);
            compare.active = compare.active.min(compare.paths.len().saturating_sub(1));
            compare.paths.len()
        };
        if left < 2 {
            self.close_compare();
        } else {
            self.show_compare();
        }
    }

    pub(super) fn key_in_compare(self: &Rc<App>, text: &str, ctrl: bool) -> bool {
        use slint::platform::Key;
        let is = |key: Key| text == slint::SharedString::from(key).as_str();
        let active = self.st.borrow().compare.active as i32;
        match text.as_bytes() {
            _ if is(Key::Escape) || is(Key::F8) || is(Key::Return) => self.close_compare(),
            _ if is(Key::LeftArrow) || is(Key::UpArrow) => self.compare_activate(active - 1),
            _ if is(Key::RightArrow) || is(Key::DownArrow) || is(Key::Tab) => {
                self.compare_activate(active + 1)
            }
            _ if is(Key::Delete) => self.compare_bin(active),
            _ if ctrl && text == "z" => self.act("undo"),
            [digit @ b'1'..=b'4'] => self.compare_activate(i32::from(digit - b'1')),
            b"+" => self.ui().invoke_zoom_compare(1.5),
            b"-" => self.ui().invoke_zoom_compare(1.0 / 1.5),
            b"0" => self.ui().invoke_reset_compare(),
            _ if text.eq_ignore_ascii_case("b") => self.compare_best(active),
            _ if text.eq_ignore_ascii_case("q") => {
                let path = self.st.borrow().compare.paths.get(active as usize).cloned();
                self.toggle_marks(&path.into_iter().collect::<Vec<_>>());
            }
            _ => return false,
        }
        true
    }
}
