// Two folders side by side. Everything in the program works on the active pane; the state of the other one is kept in
// `State::other`. When something happens there (small pictures come, a folder changes), the two change places for a
// moment: `with_other`.

use super::folders::Way;
use super::mouse::Mouse;
use super::search::{Looking, Names};
use super::{App, Folder, Grid, State};
use crate::dirs::Sort;
use slint::VecModel;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// What each pane has for itself; the active one has it in `State` (and the order in the settings).
pub struct Pane {
    pub folder: PathBuf,
    pub round: Arc<AtomicU64>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    wanted: Option<PathBuf>,
    pub grid: Grid,
    subfolders: Vec<PathBuf>,
    looking: Looking,
    names: Names,
    folder_rows: Rc<VecModel<Folder>>,
    mouse: Mouse,
    sort: Sort,
    reversed: bool,
}

impl Pane {
    pub fn new(comma: bool, (sort, reversed): (Sort, bool)) -> Pane {
        Pane {
            folder: PathBuf::new(),
            round: Arc::default(),
            back: vec![],
            forward: vec![],
            wanted: None,
            grid: Grid::new(comma),
            subfolders: vec![],
            looking: Looking::default(),
            names: Names::default(),
            folder_rows: Rc::default(),
            mouse: Mouse::None,
            sort,
            reversed,
        }
    }

    pub fn folder_rows(&self) -> Rc<VecModel<Folder>> {
        self.folder_rows.clone()
    }

    pub fn order(&self) -> (Sort, bool) {
        (self.sort, self.reversed)
    }
}

impl State {
    fn change_places(&mut self) {
        use std::mem::swap;
        let other = &mut self.other;
        swap(&mut self.folder, &mut other.folder);
        swap(&mut self.round, &mut other.round);
        swap(&mut self.back, &mut other.back);
        swap(&mut self.forward, &mut other.forward);
        swap(&mut self.wanted, &mut other.wanted);
        swap(&mut self.grid, &mut other.grid);
        swap(&mut self.subfolders, &mut other.subfolders);
        swap(&mut self.looking, &mut other.looking);
        swap(&mut self.names, &mut other.names);
        swap(&mut self.folder_rows, &mut other.folder_rows);
        swap(&mut self.mouse, &mut other.mouse);
        swap(&mut self.settings.sort, &mut other.sort);
        swap(&mut self.settings.reversed, &mut other.reversed);
    }
}

impl App {
    /// Two panes are on the screen.
    pub(super) fn two(&self) -> bool {
        let st = self.st.borrow();
        st.settings.panes && !st.sorting
    }

    fn change_places(&self) {
        self.st.borrow_mut().change_places();
        self.right.set(!self.right.get());
        self.ui().invoke_swap_panes();
    }

    /// Does something in the other pane, if there is one.
    pub(super) fn with_other(self: &Rc<App>, what: impl FnOnce(&Rc<App>)) {
        if self.aside.get() || !self.two() {
            return;
        }
        self.change_places();
        self.aside.set(true);
        what(self);
        self.aside.set(false);
        self.change_places();
    }

    /// Does something in every pane that is shown.
    pub(super) fn in_both(self: &Rc<App>, what: impl Fn(&Rc<App>)) {
        what(self);
        self.with_other(what);
    }

    /// The window says which pane it comes from.
    pub(super) fn in_pane(self: &Rc<App>, right: bool, what: impl FnOnce(&Rc<App>)) {
        if right == self.right.get() {
            what(self);
        } else {
            self.with_other(what);
        }
    }

    /// News about a folder: for the pane that asked for it, if it still shows that folder.
    pub(super) fn in_round(self: &Rc<App>, round: u64, what: impl FnOnce(&Rc<App>)) {
        let (here, there) = {
            let st = self.st.borrow();
            (st.round.load(Ordering::Relaxed) == round, st.other.round.load(Ordering::Relaxed) == round)
        };
        if here {
            what(self);
        } else if there {
            self.with_other(what);
        }
    }

    pub(super) fn activate(self: &Rc<App>, right: bool) {
        if right == self.right.get() || !self.two() {
            return;
        }
        self.cancelled();
        self.change_places();
        {
            let mut st = self.st.borrow_mut();
            st.settings.last_folder = Some(st.folder.clone());
        }
        self.show_tree();
        self.reveal_in_tree();
        self.show();
        self.find(false);
        self.save();
    }

    pub(super) fn other_pane(self: &Rc<App>) {
        self.activate(!self.right.get());
    }

    pub(super) fn set_panes(self: &Rc<App>, on: bool) {
        self.open_page(None);
        self.st.borrow_mut().settings.panes = on;
        if self.is_sorting() {
            self.set_sorting(false);
        } else {
            self.mode_changed();
        }
        self.save();
    }

    /// After changing between one pane, two panes and sorting: the panels, the view and the second folder.
    pub(super) fn mode_changed(self: &Rc<App>) {
        let ui = self.ui();
        let two = self.two();
        {
            let st = self.st.borrow();
            let (tree, info) = st.settings.panels(st.sorting);
            ui.set_show_tree(tree);
            ui.set_show_info(info);
        }
        if two != ui.get_panes() {
            ui.set_panes(two);
            // Nobody sees the other one any more: no small pictures for it.
            self.loaders[usize::from(!self.right.get())].set_files(vec![], 0);
            self.with_other(|app| {
                let folder = {
                    let st = app.st.borrow();
                    // As it was before, also before a restart; otherwise the same as in the active one.
                    let before = Some(&st.folder).filter(|f| !f.as_os_str().is_empty());
                    let known = before.or(st.settings.other_folder.as_ref()).filter(|f| f.is_dir());
                    known.unwrap_or(&st.other.folder).clone()
                };
                app.open_folder(&folder, Way::Start);
            });
        }
        self.in_both(|app| app.shape());
    }

    /// F5 and F6 with two panes: to the folder on the other side.
    pub(super) fn send_over(self: &Rc<App>, copy: bool) {
        let ui = self.ui();
        let tr = slint::ComponentHandle::global::<super::Tr>(&ui);
        let files = self.targets();
        let (here, there) = {
            let st = self.st.borrow();
            (st.folder.clone(), st.other.folder.clone())
        };
        if files.is_empty() {
            self.toast(tr.invoke_nothing_chosen(), false);
        } else if here == there {
            self.toast(tr.invoke_same_folder(), false);
        } else {
            self.send(files, &there.to_string_lossy(), copy);
        }
    }

    /// The folder of the pane at this place of the window (logical pixels from the left); not known: of the active one.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(super) fn folder_at(&self, x: Option<f32>) -> PathBuf {
        let right = x.map(|x| x >= self.ui().get_right_edge());
        let other = self.two() && right.is_some_and(|right| right != self.right.get());
        let st = self.st.borrow();
        if other {
            st.other.folder.clone()
        } else {
            st.folder.clone()
        }
    }

    pub(super) fn open_in_other(self: &Rc<App>, folder: &Path) {
        self.with_other(|app| app.open_folder(folder, Way::New));
    }
}
