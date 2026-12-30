// Opening folders: the path at the top, the tree on the left, the folders above the pictures.

use super::work::{self, News};
use super::{grid, model, text_of, App, Crumb, Folder, Tr, TreeRow};
use crate::dirs::{self, name_of, Drive, Listing};
use crate::settings::Settings;
use crate::start::target_of;
use notify::Watcher;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Start,
    New,
    /// Back and forward keep their own lists.
    History,
}

/// "C:\" and "/" have no last part.
fn title(path: &Path) -> String {
    let name = name_of(path);
    if name.len() > 1 {
        name.trim_end_matches('\\').to_string()
    } else {
        name
    }
}

/// Where the tree begins: at the drives, or at the folder that was chosen for it.
pub(super) fn roots(settings: &Settings) -> Vec<Drive> {
    match settings.tree_root.as_ref().filter(|root| root.is_dir()) {
        Some(root) => vec![Drive { path: root.clone(), name: title(root) }],
        None => dirs::drives(),
    }
}

impl App {
    pub(super) fn open_folder(self: &Rc<App>, folder: &Path, way: Way) {
        if folder.as_os_str().is_empty() {
            return;
        }
        self.open_page(None);
        let same = {
            let mut st = self.st.borrow_mut();
            // Another folder ends the search; with everything below it goes on there.
            let searched = !st.looking.text.is_empty();
            st.looking.text.clear();
            st.looking.everywhere = false;
            // (Groups are a way of looking at every folder; those like one picture are not.)
            let searched = searched || st.looking.alike.as_ref().is_some_and(|alike| alike.to.is_some());
            st.looking.alike.take_if(|alike| alike.to.is_some());
            let same = st.folder == folder && !searched;
            if !same {
                let old = std::mem::replace(&mut st.folder, folder.to_path_buf());
                if way == Way::New && old != folder {
                    st.back.push(old);
                    st.forward.clear();
                }
                st.rounds += 1;
                st.round.store(st.rounds, Ordering::Relaxed);
                st.grid.clear();
                st.subfolders.clear();
                if !self.aside.get() {
                    st.settings.last_folder = Some(folder.to_path_buf());
                }
                self.loader().set_files(vec![], st.grid.side());
            }
            same
        };
        let ui = self.ui();
        if !same {
            self.show_looking();
            ui.set_folder(text_of(folder));
            ui.set_folder_name(title(folder).into());
            self.show_crumbs(folder);
            self.show_folders();
            ui.set_grid_height(0.0);
            ui.set_count(0);
            ui.set_message("".into());
            ui.invoke_to_start();
            self.show_order();
            self.show();
            self.watch(folder);
            // Only when it takes long: a word about what happens.
            if !self.aside.get() {
                self.later(&self.timers.slow, 300, |app| {
                    let ui = app.ui();
                    ui.set_message(ui.global::<Tr>().invoke_reading());
                });
            }
            let missing = self.st.borrow_mut().tree.reveal(folder);
            if !self.aside.get() {
                self.st.borrow_mut().to_reveal = !missing.is_empty();
            }
            for folder in missing {
                work::read_folders(folder, self.tell.clone());
            }
            self.show_tree();
            self.reveal_in_tree();
            self.save();
        }
        self.read_again();
    }

    fn show_crumbs(&self, folder: &Path) {
        let ui = self.ui();
        let home = std::env::home_dir().filter(|home| folder.starts_with(home));
        let mut parts: Vec<&Path> = folder.ancestors().collect();
        parts.reverse();
        // Inside of the user's own folder the path begins there.
        let start = home.as_ref().and_then(|home| parts.iter().position(|p| p == home)).unwrap_or(0);
        let crumbs = parts[start..].iter().map(|p| Crumb { path: text_of(p), name: title(p).into() });
        ui.set_crumbs(model(crumbs.collect()));
        let st = self.st.borrow();
        ui.set_can_back(!st.back.is_empty());
        ui.set_can_forward(!st.forward.is_empty());
        ui.set_can_up(folder.parent().is_some());
    }

    /// Reads the folder that is shown (again), or asks the index again.
    pub(super) fn read_again(&self) {
        if self.st.borrow().looking.is_on() {
            self.names_again();
            return self.find(true);
        }
        let mut st = self.st.borrow_mut();
        st.reads += 1;
        let number = (st.round.load(Ordering::Relaxed), st.reads);
        work::read_folder(st.folder.clone(), number, st.round.clone(), st.grid.measured(), self.tell.clone());
    }

    pub(super) fn listed(
        self: &Rc<App>,
        read: u64,
        listing: io::Result<Listing>,
        pixels: HashMap<PathBuf, grid::Pixels>,
    ) {
        if !self.aside.get() {
            self.timers.slow.stop();
        }
        if self.st.borrow().looking.is_on() {
            return;
        }
        let ui = self.ui();
        let folder = self.st.borrow().folder.clone();
        if let Ok(listing) = &listing {
            self.tell_index(&folder, &listing.files);
        }
        let tr = ui.global::<Tr>();
        let (files, folders, message) = match listing {
            Ok(Listing { files, folders }) => {
                let mut st = self.st.borrow_mut();
                st.on_their_way.listed(read);
                st.tree.fill(&folder, Ok(folders.clone()));
                let message = match () {
                    () if st.only_marked => tr.invoke_none_marked(),
                    // (The folders are there to be seen.)
                    () if !folders.is_empty() => "".into(),
                    () => tr.invoke_empty(),
                };
                (files, folders, message)
            }
            Err(error) => {
                (vec![], vec![], tr.invoke_not_readable(format!("{} ({error})", folder.display()).into()))
            }
        };
        self.st.borrow_mut().grid.alike.clear();
        self.take_files(files, folders, message, &pixels);
        self.find(false);
    }

    /// New pictures for the pane, from a folder or from the index. `message`: when there are none.
    pub(super) fn take_files(
        self: &Rc<App>,
        mut files: Vec<dirs::Entry>,
        folders: Vec<PathBuf>,
        message: slint::SharedString,
        pixels: &HashMap<PathBuf, grid::Pixels>,
    ) {
        let ui = self.ui();
        {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            if st.settings.join_raw {
                dirs::join_raw(&mut files);
            }
            let read = st.reads;
            files.retain(|file| st.on_their_way.shows(&file.path, read));
            if !st.looking.is_on() {
                st.counts.insert(st.folder.clone(), files.len());
            }
            files.retain(|file| !st.only_marked || st.marks.has(&file.path));
        }
        let message = if files.is_empty() { message } else { "".into() };
        ui.set_message_button(message == ui.global::<Tr>().invoke_not_in_index());
        self.keep_place(|st| {
            let (by, reversed) = (st.settings.sort, st.settings.reversed);
            st.grid.set_files(files, pixels, by, reversed);
            st.subfolders = folders;
            true
        });
        // (Another picture may be below the mouse now.)
        ui.set_hover(-1);
        ui.set_count(self.st.borrow().grid.files.len() as i32);
        ui.set_message(message);
        self.expect_programs();
        self.show_folders();
        self.show_tree();
        self.select_wanted();
        if !self.aside.get() && std::mem::take(&mut self.st.borrow_mut().go_on) {
            self.select_first();
        }
        self.count_rejects();
        self.begin_sorting();
        self.preview_follows();
    }

    /// The picture the program was started with, or a new name after renaming.
    pub(super) fn select_wanted(&self) {
        let found = {
            let mut st = self.st.borrow_mut();
            let place = st.wanted.as_ref().and_then(|path| st.grid.place_of(path));
            if let Some(i) = place {
                st.wanted = None;
                if st.sorting {
                    st.grid.pick.step(i, false);
                } else {
                    st.grid.pick.click(i, false, false);
                }
            }
            place
        };
        if let Some(i) = found {
            self.reveal(i);
        }
    }

    fn select_first(&self) {
        let mut st = self.st.borrow_mut();
        if !st.grid.files.is_empty() {
            st.grid.pick.step(0, false);
        }
    }

    /// After the last picture, with the setting for it.
    pub(super) fn next_folder(&self) {
        work::next_folder(self.st.borrow().folder.clone(), self.tell.clone());
    }

    pub(super) fn next_folder_found(self: &Rc<App>, after: &Path, next: Option<PathBuf>) {
        let looking = self.preview_is_open() || self.is_sorting();
        if !looking || self.st.borrow().folder != after {
            return;
        }
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        match next {
            Some(next) => {
                self.st.borrow_mut().go_on = true;
                self.open_folder(&next, Way::New);
                self.toast(tr.invoke_next_folder(name_of(&next).into()), false);
            }
            None => self.toast(tr.invoke_last_folder(), false),
        }
    }

    pub(super) fn measured(&self, pixels: &[(PathBuf, grid::Pixels)]) {
        self.keep_place(|st| {
            st.grid.set_pixels(pixels);
            false
        });
    }

    /// -1 back, 1 forward, 0 one folder up.
    pub(super) fn go(self: &Rc<App>, way: i32) {
        let to = {
            let mut st = self.st.borrow_mut();
            let here = st.folder.clone();
            match way {
                0 => here.parent().map(|up| (up.to_path_buf(), Way::New)),
                -1 => st.back.pop().map(|to| {
                    st.forward.push(here);
                    (to, Way::History)
                }),
                _ => st.forward.pop().map(|to| {
                    st.back.push(here);
                    (to, Way::History)
                }),
            }
        };
        if let Some((to, way)) = to {
            self.open_folder(&to, way);
        }
    }

    pub(super) fn typed_path(self: &Rc<App>, text: &str) {
        let text = text.trim().trim_matches('"');
        let home = std::env::home_dir().unwrap_or_default();
        let path = match text.strip_prefix('~') {
            Some(rest) => home.join(rest.trim_start_matches(['/', '\\'])),
            None => PathBuf::from(text),
        };
        if text.is_empty() || !path.exists() {
            let message = self.ui().global::<Tr>().invoke_no_folder(text.into());
            self.toast(message, false);
            return;
        }
        let target = target_of(&path);
        self.st.borrow_mut().wanted = target.picture;
        self.open_folder(&target.folder.unwrap_or(path), Way::New);
    }

    /// To this picture, wherever the window is now, and to the front.
    pub(super) fn jump(self: &Rc<App>, picture: &Path) {
        self.cancelled();
        if self.preview_is_open() {
            self.close_preview();
        }
        let hidden = {
            let mut st = self.st.borrow_mut();
            st.wanted = Some(picture.to_path_buf());
            st.only_marked && !st.marks.has(picture)
        };
        if hidden {
            self.set_only_marked(false);
        }
        // The picture may have none like it: the folder is shown.
        self.end_alike();
        if let Some(folder) = target_of(picture).folder {
            self.open_folder(&folder, Way::New);
        }
        super::front::bring(&self.ui());
    }

    // ---------- the tree ----------

    pub(super) fn toggle_folder(&self, folder: &Path) {
        let read = {
            let mut st = self.st.borrow_mut();
            if st.tree.is_open(folder) {
                st.tree.close(folder);
                false
            } else {
                st.tree.open(folder)
            }
        };
        // (Somebody looks around here: the tree stays where it is.)
        self.st.borrow_mut().to_reveal = false;
        if read {
            work::read_folders(folder.to_path_buf(), self.tell.clone());
        }
        self.show_tree();
    }

    pub(super) fn folders_read(&self, folder: &Path, inside: io::Result<Vec<PathBuf>>) {
        self.st.borrow_mut().tree.fill(folder, inside);
        self.show_tree();
        // Only when the open folder was not to be seen until now. (Opening another one in the tree does not scroll.)
        if self.st.borrow().to_reveal && self.reveal_in_tree() {
            self.st.borrow_mut().to_reveal = false;
        }
    }

    pub(super) fn counted(self: &Rc<App>, folder: &Path, pictures: usize, empty: bool) {
        {
            let mut st = self.st.borrow_mut();
            st.counts.insert(folder.to_path_buf(), pictures);
            if empty {
                st.tree.fill(folder, Ok(vec![]));
            }
        }
        self.show_tree();
        self.in_both(|app| {
            if app.st.borrow().subfolders.iter().any(|f| f == folder) {
                app.show_folders();
            }
        });
    }

    pub(super) fn count_text(st: &super::State, folder: &Path) -> slint::SharedString {
        st.counts.get(folder).filter(|n| **n > 0).map_or("".into(), |n| n.to_string().into())
    }

    pub(super) fn show_tree(&self) {
        let mut st = self.st.borrow_mut();
        let home = std::env::home_dir().unwrap_or_default();
        let shown = if self.aside.get() { st.other.folder.clone() } else { st.folder.clone() };
        let rows = st.tree.rows();
        // What can be seen is counted, once.
        for row in &rows {
            if row.depth > 0 && !row.unreadable && st.asked.insert(row.path.clone()) {
                let _ = self.count.send(row.path.clone());
            }
        }
        let rows = rows.into_iter().map(|row| TreeRow {
            path: text_of(&row.path),
            level: row.depth as i32,
            kind: match () {
                () if row.path == home => 1,
                () if row.depth == 0 && st.settings.tree_root.is_none() => 2,
                () => 0,
            },
            open: row.open,
            arrow: row.arrow,
            unreadable: row.unreadable,
            chosen: row.path == shown,
            count: App::count_text(&st, &row.path),
            name: row.name.into(),
        });
        let rows: Vec<TreeRow> = rows.collect();
        // Only what is different: the list does not jump, and a drag over it goes on.
        super::update(&self.tree_rows, rows);
    }

    /// False: it is not there (yet).
    pub(super) fn reveal_in_tree(&self) -> bool {
        if self.aside.get() {
            return false;
        }
        let folder = text_of(&self.st.borrow().folder);
        let rows = &self.tree_rows;
        let place = slint::Model::iter(&**rows).position(|row| row.path == folder);
        if let Some(i) = place {
            self.ui().invoke_show_tree_row(i as i32);
        }
        place.is_some()
    }

    fn show_folders(&self) {
        let mut st = self.st.borrow_mut();
        let folders = st.subfolders.clone();
        for folder in &folders {
            if st.asked.insert(folder.clone()) {
                let _ = self.count.send(folder.clone());
            }
        }
        let rows = folders.iter().map(|path| Folder {
            path: text_of(path),
            name: name_of(path).into(),
            count: App::count_text(&st, path),
        });
        super::update(&st.folder_rows, rows.collect());
    }

    /// These were changed by us: read and count them again.
    pub(super) fn folders_touched(self: &Rc<App>, folders: &[PathBuf]) {
        for folder in folders {
            self.st.borrow_mut().asked.remove(folder);
            work::read_folders(folder.clone(), self.tell.clone());
            let _ = self.count.send(folder.clone());
        }
        self.in_both(|app| app.read_again());
    }

    /// Folders that went away: the tree forgets them. When an open one was among them, its pane follows it to `now`,
    /// or goes to what is left above it.
    pub(super) fn folders_gone(self: &Rc<App>, gone: &[PathBuf], now: impl Fn(&Path) -> Option<PathBuf>) {
        let gone: Vec<&PathBuf> = gone.iter().filter(|path| !path.exists()).collect();
        {
            let mut st = self.st.borrow_mut();
            for path in &gone {
                st.tree.forget(path);
                st.counts.remove(*path);
            }
        }
        self.in_both(|app| app.follow(&gone, &now));
    }

    fn follow(self: &Rc<App>, gone: &[&PathBuf], now: &impl Fn(&Path) -> Option<PathBuf>) {
        let open = self.st.borrow().folder.clone();
        let Some((old, rest)) = gone.iter().find_map(|old| Some((*old, open.strip_prefix(old).ok()?))) else {
            return;
        };
        let new = now(old).map(|new| if rest.as_os_str().is_empty() { new } else { new.join(rest) });
        let new = new.filter(|new| new.is_dir());
        let above = || old.ancestors().skip(1).find(|above| above.is_dir()).map(Path::to_path_buf);
        if let Some(folder) = new.or_else(above) {
            self.open_folder(&folder, Way::History);
        }
    }

    /// A drive and the user's own folder stay as they are.
    pub(super) fn folder_moves(&self, folder: &Path) -> bool {
        let fixed = std::env::home_dir().is_some_and(|home| home == folder);
        !fixed && folder.parent().is_some() && !self.st.borrow().tree.is_root(folder)
    }

    /// The pictures are held above a closed folder: it opens after a moment.
    pub(super) fn held_above(self: &Rc<App>, target: &str, on: bool) {
        self.timers.spring.stop();
        let folder = PathBuf::from(target);
        if !on || target.starts_with('+') || target == "bin" {
            return;
        }
        let closed = |app: &App| {
            let st = app.st.borrow();
            st.tree.rows().iter().any(|row| row.path == folder && row.arrow && !row.open)
        };
        if closed(self) {
            let folder = folder.clone();
            self.later(&self.timers.spring, 650, move |app| {
                if !app.st.borrow().tree.is_open(&folder) {
                    app.st.borrow_mut().sprung.push(folder.clone());
                    app.toggle_folder(&folder);
                }
            });
        }
    }

    // ---------- changes from outside ----------

    fn watch(&self, folder: &Path) {
        let (tell, right) = (self.tell.clone(), self.right.get());
        let changed = move |event: notify::Result<notify::Event>| {
            // (Reading a picture is an event, too.)
            if event.is_ok_and(|e| !matches!(e.kind, notify::EventKind::Access(_))) {
                tell.tell(News::Changed { right });
            }
        };
        let watcher = notify::recommended_watcher(changed).and_then(|mut watcher| {
            watcher.watch(folder, notify::RecursiveMode::NonRecursive)?;
            Ok(watcher)
        });
        // (Without it, on some network drives: Ctrl+R reads again.)
        *self.watchers[usize::from(right)].borrow_mut() = watcher.ok();
    }

    /// Many changes at once are one: a moment later the folder is read again.
    pub(super) fn folder_changed(self: &Rc<App>, right: bool) {
        let mut changed = self.changed.get();
        changed[usize::from(right)] = true;
        self.changed.set(changed);
        if !self.timers.changed.running() {
            self.later(&self.timers.changed, 300, |app| {
                let changed = app.changed.take();
                app.in_both(|app| {
                    if changed[usize::from(app.right.get())] {
                        app.read_again();
                    }
                });
            });
        }
    }

    /// The tree begins at this folder; None: at the drives again.
    pub(super) fn set_tree_root(self: &Rc<App>, root: Option<&Path>) {
        let (roots, folder) = {
            let mut st = self.st.borrow_mut();
            st.settings.tree_root = root.map(Path::to_path_buf);
            (roots(&st.settings), st.folder.clone())
        };
        self.ui().set_tree_rooted(root.is_some());
        self.st.borrow_mut().tree.set_roots(roots);
        let mut to_read = self.st.borrow_mut().tree.reveal(&folder);
        if let Some(root) = root {
            if self.st.borrow_mut().tree.open(root) {
                to_read.push(root.to_path_buf());
            }
        }
        for folder in to_read {
            work::read_folders(folder, self.tell.clone());
        }
        self.show_tree();
        let there = self.reveal_in_tree();
        self.st.borrow_mut().to_reveal = !there;
        self.save();
    }

    pub(super) fn drives_again(&self, drives: Vec<Drive>) {
        self.st.borrow_mut().tree.set_roots(drives);
        self.show_tree();
    }
}
