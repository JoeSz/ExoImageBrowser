// Pictures that are alike: a pane shows them group after group, the best one of each first. The program only selects;
// what goes away is always the user's decision.

use super::search::Asked;
use super::{App, Tr};
use slint::ComponentHandle;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What a pane is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alike {
    /// None: groups of everything here.
    pub to: Option<PathBuf>,
    pub exact: bool,
}

/// For pictures like one the first look may be a little wider.
const WIDER: u8 = 6;

impl App {
    /// The groups of what is shown now; once more: the folder again.
    pub(super) fn toggle_alike(self: &Rc<App>) {
        self.open_page(None);
        if self.is_sorting() {
            self.set_sorting(false);
        }
        {
            let looking = &mut self.st.borrow_mut().looking;
            looking.alike = match looking.alike {
                Some(Alike { to: None, .. }) => None,
                _ => Some(Alike { to: None, exact: false }),
            };
        }
        self.look();
    }

    /// Those like the current picture.
    pub(super) fn alike_this(self: &Rc<App>) {
        let current = {
            let st = self.st.borrow();
            st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|file| file.path.clone())
        };
        let Some(current) = current else {
            return self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false);
        };
        {
            let mut st = self.st.borrow_mut();
            // (Everything is looked through, not only what was searched for.)
            st.looking.text.clear();
            st.looking.alike = Some(Alike { to: Some(current.clone()), exact: false });
            st.wanted = Some(current);
        }
        self.look();
    }

    pub(super) fn end_alike(self: &Rc<App>) {
        if self.st.borrow_mut().looking.alike.take().is_some() {
            self.look();
        }
    }

    pub(super) fn set_alike_percent(self: &Rc<App>, percent: f32) {
        {
            let mut st = self.st.borrow_mut();
            let base = if st.looking.alike.as_ref().is_some_and(|a| a.to.is_some()) { WIDER } else { 0 };
            st.settings.alike = (percent.round().clamp(80.0, 100.0) as u8 + base).min(100);
        }
        self.show_looking();
        // (While the slider moves: only where it stops.)
        self.later(&self.timers.typing, 250, |app| {
            app.save();
            app.read_again();
        });
    }

    /// How much alike it has to be, for the search that is on.
    pub(super) fn alike_percent(&self) -> u8 {
        let st = self.st.borrow();
        let one = st.looking.alike.as_ref().is_some_and(|alike| alike.to.is_some());
        st.settings.alike.saturating_sub(if one { WIDER } else { 0 }).clamp(80, 100)
    }

    pub(super) fn toggle_exact(self: &Rc<App>) {
        if let Some(alike) = &mut self.st.borrow_mut().looking.alike {
            alike.exact = !alike.exact;
        }
        self.look();
    }

    /// The current picture is the best one of its group.
    pub(super) fn best_this(self: &Rc<App>) {
        let current = {
            let st = self.st.borrow();
            st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|file| file.path.clone())
        };
        if let Some(current) = self.choose_best(current) {
            // (It goes to the beginning of its group, and stays the current one.)
            self.st.borrow_mut().wanted = Some(current);
        }
    }

    /// This one is the best of its group from now on; if it is that already, the program decides again. None: there are no
    /// groups now.
    pub(super) fn choose_best(self: &Rc<App>, path: Option<PathBuf>) -> Option<PathBuf> {
        let group = |st: &super::State| -> Option<(PathBuf, usize)> {
            let path = path.clone().filter(|_| st.looking.alike.as_ref().is_some_and(|a| a.to.is_none()))?;
            let group = st.grid.alike.get(&path)?.group;
            Some((path, group))
        };
        let found = group(&self.st.borrow());
        let Some((path, group)) = found else {
            self.toast(self.ui().global::<Tr>().invoke_no_groups(), false);
            return None;
        };
        {
            let mut st = self.st.borrow_mut();
            let on = !st.best.has(&path);
            let others = st.grid.alike.iter().filter(|(_, like)| like.group == group);
            let others: Vec<PathBuf> = others.map(|(path, _)| path.clone()).collect();
            st.best.set(&others, false);
            st.best.set(std::slice::from_ref(&path), on);
        }
        self.find(true);
        Some(path)
    }

    pub(super) fn asked_alike(&self) -> Option<Asked> {
        let percent = self.alike_percent();
        let st = self.st.borrow();
        let alike = st.looking.alike.as_ref()?;
        Some(Asked {
            to: alike.to.clone(),
            percent,
            exact: alike.exact,
            join_raw: st.settings.join_raw,
            best: st.best.all().clone(),
        })
    }

    /// The bar above the pictures.
    pub(super) fn show_alike(&self) {
        let (ui, percent) = (self.ui(), self.alike_percent());
        let st = self.st.borrow();
        let tr = ui.global::<Tr>();
        let alike = st.looking.alike.as_ref();
        ui.set_alike(match alike {
            None => 0,
            Some(Alike { to: None, .. }) => 1,
            Some(_) => 2,
        });
        ui.set_alike_exact(alike.is_some_and(|alike| alike.exact));
        ui.set_alike_percent(f32::from(percent));
        let Some(alike) = alike else { return };
        let found = &st.grid.alike;
        let waiting = st.index.printed < st.index.all && !alike.exact;
        let text = if waiting && found.is_empty() {
            tr.invoke_prints(st.index.printed as i32, st.index.all as i32)
        } else if found.is_empty() {
            tr.invoke_alike_title()
        } else if alike.to.is_some() {
            tr.invoke_like_this(found.len().saturating_sub(1) as i32)
        } else {
            let groups: HashSet<usize> = found.values().map(|like| like.group).collect();
            tr.invoke_alike_groups(groups.len() as i32, found.len() as i32)
        };
        ui.set_alike_text(text);
    }

    fn is_protected(&self, file: &Path) -> bool {
        self.st.borrow().settings.protected.iter().any(|folder| file.starts_with(folder))
    }

    /// Selects everything but the best of each group; what lies in a protected folder is left out.
    pub(super) fn select_others(&self) {
        let others: Vec<usize> = {
            let st = self.st.borrow();
            let other = |path: &PathBuf| st.grid.alike.get(path).is_some_and(|like| !like.first);
            let places = st.grid.files.iter().enumerate().filter(|(_, file)| other(&file.path));
            places.map(|(i, _)| i).collect()
        };
        let others: Vec<usize> = others
            .into_iter()
            .filter(|i| {
                let path = self.st.borrow().grid.files[*i].path.clone();
                !self.is_protected(&path)
            })
            .collect();
        if others.is_empty() {
            return self.toast(self.ui().global::<Tr>().invoke_no_others(), false);
        }
        self.st.borrow_mut().grid.pick.set(others);
        self.show();
    }

    /// Before pictures are deleted out of the groups: what the settings want to keep stays.
    pub(super) fn guarded(&self, files: Vec<PathBuf>) -> Vec<PathBuf> {
        if self.st.borrow().looking.alike.is_none() {
            return files;
        }
        let count = files.len();
        let mut left: Vec<PathBuf> = files.into_iter().filter(|file| !self.is_protected(file)).collect();
        if self.st.borrow().settings.keep_one {
            let st = self.st.borrow();
            let going: HashSet<&PathBuf> = left.iter().collect();
            // The best of every group nothing would be left of.
            let mut stays: HashSet<PathBuf> = HashSet::new();
            for (path, like) in st.grid.alike.iter().filter(|(path, like)| like.first && going.contains(path))
            {
                let group = st.grid.alike.iter().filter(|(_, other)| other.group == like.group);
                if group.map(|(path, _)| path).all(|path| going.contains(path)) {
                    stays.insert(path.clone());
                }
            }
            drop(st);
            left.retain(|file| !stays.contains(file));
        }
        if left.len() < count {
            self.toast(self.ui().global::<Tr>().invoke_kept((count - left.len()) as i32), false);
        }
        left
    }
}
