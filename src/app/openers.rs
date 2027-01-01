// "Open with" and "Edit with" in the menu, F4, and what a double click starts: with the programs of this computer (src/programs.rs).

use super::work::{self, For, News};
use super::{model, App, Tr};
use crate::programs::{self, Program, MANY};
use crate::{decode, start};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct Openers {
    /// By `programs::key`; an empty list: they are being looked for.
    lists: RefCell<HashMap<String, Rc<Vec<Program>>>>,
    /// The key of what the menu shows.
    shown: RefCell<Option<String>>,
    /// So many files that it is asked first.
    asked: RefCell<Option<(Program, Vec<PathBuf>)>>,
}

/// So many sorts of files are looked at beforehand (on Windows every ending is one).
const KINDS: usize = 4;

/// For the settings, where there is no picture.
const SOME_PICTURE: &str = "picture.jpg";

fn editors(list: &[Program]) -> impl Iterator<Item = &Program> {
    list.iter().filter(|one| one.edits)
}

impl App {
    /// The menu gets the programs for this file. They are looked for beside the window, once for each sort of files.
    pub(super) fn offer_programs(&self, file: Option<&Path>) {
        let key = file.map(programs::key);
        if *self.openers.shown.borrow() == key {
            return;
        }
        *self.openers.shown.borrow_mut() = key;
        self.show_programs();
        if let Some(file) = file {
            self.look_for_programs(file);
        }
    }

    fn look_for_programs(&self, file: &Path) {
        let key = programs::key(file);
        if self.openers.lists.borrow().contains_key(&key) {
            return;
        }
        self.openers.lists.borrow_mut().insert(key.clone(), Rc::default());
        let (pinned, hidden) = {
            let settings = &self.st.borrow().settings;
            (settings.programs_pinned.clone(), settings.programs_hidden.clone())
        };
        let (tell, file) = (self.tell.clone(), file.to_path_buf());
        std::thread::spawn(move || {
            tell.tell(News::Programs(key, programs::all(&file, &pinned, &hidden)));
        });
    }

    pub(super) fn programs_found(&self, key: String, list: Vec<Program>) {
        // (Not into the menu: it may be open just now. It asks when it opens the next time.)
        self.openers.lists.borrow_mut().insert(key, Rc::new(list));
        self.show_settings();
    }

    fn list(&self, key: &str) -> Rc<Vec<Program>> {
        self.openers.lists.borrow().get(key).cloned().unwrap_or_default()
    }

    /// The programs for the files of a folder are looked for before anybody opens the menu.
    pub(super) fn expect_programs(&self) {
        let mut kinds: Vec<(String, PathBuf)> = Vec::new();
        for file in &self.st.borrow().grid.files {
            let key = programs::key(&file.path);
            if !kinds.iter().any(|(known, _)| *known == key) {
                kinds.push((key, file.path.clone()));
            }
            if kinds.len() == KINDS {
                break;
            }
        }
        kinds.iter().for_each(|(_, file)| self.look_for_programs(file));
    }

    /// What stands in the menu; also when it is about to open.
    pub(super) fn show_programs(&self) {
        let list = self.openers.shown.borrow().as_deref().map(|key| self.list(key)).unwrap_or_default();
        let names = |all: Vec<&Program>| model(all.iter().map(|one| one.name.as_str().into()).collect());
        self.ui().set_viewers(names(list.iter().collect()));
        self.ui().set_editors(names(editors(&list).collect()));
    }

    /// For the two lists of the settings: all, and those that can edit.
    pub(super) fn known_programs(&self) -> [Vec<String>; 2] {
        let list = self.list(&programs::key(Path::new(SOME_PICTURE)));
        [
            list.iter().map(|one| one.name.clone()).collect(),
            editors(&list).map(|one| one.name.clone()).collect(),
        ]
    }

    /// When the settings open: a program may be new since the last time.
    pub(super) fn open_programs(&self) {
        self.openers.lists.borrow_mut().clear();
        self.look_for_programs(Path::new(SOME_PICTURE));
        // (The menu needs its own list again, too.)
        let shown = self.st.borrow().grid.pick.focus();
        let file = shown.and_then(|i| self.st.borrow().grid.files.get(i).map(|file| file.path.clone()));
        if let Some(file) = file {
            self.look_for_programs(&file);
        }
    }

    /// What the settings name: a file, or one out of the list.
    fn program_named(&self, text: &str, file: &Path) -> Program {
        let mut list = self.list(&programs::key(file));
        if list.is_empty() {
            // (Nobody has found them yet.)
            let settings = &self.st.borrow().settings;
            list = Rc::new(programs::all(file, &settings.programs_pinned, &settings.programs_hidden));
        }
        programs::named(text, &list)
    }

    /// A double click: a video in the player of the system, a picture in the viewer; without a viewer the large preview.
    pub(super) fn open_current(&self) {
        let file = {
            let st = self.st.borrow();
            let Some(file) = st.grid.pick.focus().and_then(|i| st.grid.files.get(i)) else { return };
            file.path.clone()
        };
        if !self.open_outside(&file) {
            self.open_preview();
        }
    }

    /// One that need not be among the pictures in the window: without a viewer the program of the system shows it.
    pub(super) fn open_file(&self, file: &Path) {
        if !self.open_outside(file) {
            self.started(start::open(file), "");
        }
    }

    /// False: there is no viewer.
    fn open_outside(&self, file: &Path) -> bool {
        let chosen = self.st.borrow().settings.viewer.clone();
        if decode::is_video(file) {
            self.started(start::open(file), "");
            return true;
        }
        if crate::sealed::is_locked(file) {
            self.ask_password(file);
            return true;
        }
        let viewer = match chosen.filter(|text| !text.trim().is_empty()) {
            Some(text) => Some(self.program_named(&text, file)),
            None => start::viewer(None).map(|viewer| programs::named(&viewer.to_string_lossy(), &[])),
        };
        if let Some(viewer) = &viewer {
            self.open_in(viewer, vec![file.to_path_buf()]);
        }
        viewer.is_some()
    }

    /// (Nobody has to type a password twice; but only our viewer gets it, no other program.)
    fn open_in(&self, program: &Program, files: Vec<PathBuf>) {
        if let (Some(viewer), [file]) = (program.file().filter(|file| start::is_our_viewer(file)), &files[..])
        {
            if let Some(words) = Some(())
                .filter(|()| crate::sealed::is_sealed(file))
                .and_then(|()| crate::sealed::for_viewer())
            {
                return self.started(start::open_sealed(viewer, file, words), &program.name);
            }
        }
        self.started(program.start(&files), &program.name);
    }

    pub(super) fn edit(self: &Rc<App>) {
        let editor = self.st.borrow().settings.editor.clone().filter(|text| !text.trim().is_empty());
        // Only our viewer can change an encrypted one and encrypt it again.
        if let Some(file) = self.targets().into_iter().next().filter(|file| crate::sealed::is_sealed(file)) {
            if crate::sealed::is_locked(&file) {
                return self.ask_password(&file);
            }
            if let Some(viewer) = start::viewer(None).filter(|viewer| start::is_our_viewer(viewer)) {
                return self.open_in(&programs::named(&viewer.to_string_lossy(), &[]), vec![file]);
            }
        }
        let some = !self.targets().is_empty();
        let files = self.plain_targets();
        match (editor, files.first()) {
            (_, None) if some => {}
            (_, None) => self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false),
            (Some(editor), Some(first)) => {
                let program = self.program_named(&editor, first);
                self.start_program(program, files);
            }
            (None, _) => {
                self.toast(self.ui().global::<Tr>().invoke_no_editor(), false);
                self.open_settings("programs");
            }
        }
    }

    /// One of the menu. `index`: its place in the list; -1: another one, that the user looks for.
    pub(super) fn open_with(self: &Rc<App>, index: i32, edits: bool) {
        let list = self.openers.shown.borrow().as_deref().map(|key| self.list(key)).unwrap_or_default();
        let program = usize::try_from(index)
            .ok()
            .and_then(|index| if edits { editors(&list).nth(index) } else { list.get(index) }.cloned());
        // An encrypted one can only be shown by our viewer.
        let ours = program.as_ref().and_then(Program::file).is_some_and(start::is_our_viewer);
        let files = if ours { self.targets() } else { self.plain_targets() };
        match (program, files.first()) {
            (_, None) => {}
            (Some(program), _) => self.start_program(program, files),
            #[cfg(windows)]
            (None, Some(file)) => {
                let (tell, file) = (self.tell.clone(), file.clone());
                std::thread::spawn(move || {
                    if programs::ask_the_system(&file).is_err() {
                        work::choose(For::Program, PathBuf::new(), tell);
                    }
                });
            }
            #[cfg(not(windows))]
            (None, Some(_)) => work::choose(For::Program, PathBuf::new(), self.tell.clone()),
        }
    }

    /// The file of a program was chosen on the disk.
    pub(super) fn program_chosen(&self, program: &Path) {
        let files = self.plain_targets();
        if !files.is_empty() {
            self.start_program(programs::named(&program.to_string_lossy(), &[]), files);
        }
    }

    fn start_program(&self, program: Program, files: Vec<PathBuf>) {
        if files.len() <= MANY {
            return self.open_in(&program, files);
        }
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        ui.set_confirm_title(tr.invoke_open_many(files.len() as i32, program.name.as_str().into()));
        ui.set_confirm_help("".into());
        ui.set_confirm_yes(tr.invoke_open_them());
        ui.set_confirm_no("".into());
        ui.set_confirm_bad(false);
        *self.openers.asked.borrow_mut() = Some((program, files));
        ui.set_confirm_open(true);
    }

    /// The answer to that question. False: it was another question.
    pub(super) fn many_answered(&self, yes: bool) -> bool {
        let Some((program, files)) = self.openers.asked.take() else { return false };
        if yes {
            self.open_in(&program, files);
        }
        true
    }
}
