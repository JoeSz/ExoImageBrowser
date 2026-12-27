// The windows for new names from a pattern and for sorting into folders by date. What the names are made of is read in the
// background; until it is there the date of the file counts.

use super::work::{self, For, Job};
use super::{model, text_of, App, NameRow, NamesForm, SharedString, Tr};
use crate::dirs::name_of;
use crate::names::{self, Facts, Letters, Rule};
use crate::ops::Mode;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct Naming {
    files: Vec<PathBuf>,
    facts: HashMap<PathBuf, Facts>,
    /// So many were looked into.
    read: usize,
}

impl Naming {
    fn facts(&self, path: &Path) -> Facts {
        self.facts.get(path).cloned().unwrap_or_default()
    }
}

/// The fields in the order of the buttons.
const FIELDS: i32 = 9;

impl App {
    fn begin_naming(&self, files: Vec<PathBuf>) {
        let usual = super::search::describe_file(&self.st.borrow().settings);
        let when = |path: &PathBuf| {
            let facts = Facts { when: work::file_day(path), ..Facts::default() };
            (path.clone(), facts)
        };
        let facts = files.iter().map(when).collect();
        work::name_facts(files.clone(), usual, self.tell.clone());
        self.st.borrow_mut().naming = Naming { files, facts, read: 0 };
    }

    pub(super) fn name_facts_ready(&self, facts: Vec<(PathBuf, Facts)>) {
        {
            let naming = &mut self.st.borrow_mut().naming;
            // (The window may be about others by now.)
            let mine =
                facts.into_iter().filter(|(path, _)| naming.facts.contains_key(path)).collect::<Vec<_>>();
            naming.read += mine.len();
            naming.facts.extend(mine);
        }
        let ui = self.ui();
        if ui.get_names_open() {
            self.names_edited();
        } else if ui.get_by_date_open() {
            self.by_date_edited();
        }
    }

    fn naming_state(&self) -> SharedString {
        let (ui, st) = (self.ui(), self.st.borrow());
        let (read, all) = (st.naming.read, st.naming.files.len());
        if read < all {
            ui.global::<Tr>().invoke_reading_dates(read as i32, all as i32)
        } else {
            ui.global::<Tr>().invoke_pictures(all as i32)
        }
    }

    /// The dates of all are there.
    #[cfg(test)]
    pub(super) fn knows_all_dates(&self) -> bool {
        self.st.borrow().naming.read == self.st.borrow().naming.files.len()
    }

    // ---------- names ----------

    pub(super) fn open_names(&self, files: Vec<PathBuf>) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        ui.set_names_title(tr.invoke_rename_many(files.len() as i32));
        let fields: Vec<SharedString> =
            (0..FIELDS).map(|field| format!("{{{}}}", tr.invoke_name_field(field)).into()).collect();
        let kept = self.st.borrow().settings.rename_pattern.clone();
        let pattern =
            if kept.is_empty() { format!("{}_{}", fields[0], fields[8]).into() } else { kept.into() };
        ui.set_names_fields(model(fields));
        ui.set_names_form(NamesForm { pattern, first: "1".into(), ..NamesForm::default() });
        self.begin_naming(files);
        self.names_edited();
        ui.set_names_open(true);
    }

    fn rule(&self) -> Rule {
        let form = self.ui().get_names_form();
        Rule {
            pattern: form.pattern.to_string(),
            first: form.first.trim().parse().unwrap_or(1),
            find: form.find.to_string(),
            replace: form.replace.to_string(),
            letters: [Letters::Same, Letters::Small, Letters::Capital][form.letters.clamp(0, 2) as usize],
        }
    }

    fn new_names(&self) -> Vec<(PathBuf, String)> {
        let rule = self.rule();
        let naming = &self.st.borrow().naming;
        let new = names::plan(&naming.files, |path| naming.facts(path), &rule);
        naming.files.iter().cloned().zip(new).collect()
    }

    pub(super) fn names_edited(&self) {
        let rows = self.new_names().into_iter();
        let rows = rows.map(|(old, new)| NameRow { old: name_of(&old).into(), new: new.into() });
        let ui = self.ui();
        ui.set_names_rows(model(rows.collect()));
        ui.set_names_state(self.naming_state());
    }

    pub(super) fn names_done(&self) {
        // (What is not read yet would get a name with a wrong date.)
        if self.st.borrow().naming.read < self.st.borrow().naming.files.len() {
            return self.toast(self.naming_state(), false);
        }
        let new = self.new_names().into_iter().filter(|(old, new)| name_of(old) != *new).collect::<Vec<_>>();
        self.st.borrow_mut().settings.rename_pattern = self.ui().get_names_form().pattern.into();
        self.save();
        self.ui().set_names_open(false);
        if !new.is_empty() {
            let _ = self.worker.jobs.send(Job::RenameMany(new));
        }
    }

    // ---------- folders by date ----------

    pub(super) fn open_by_date(self: &Rc<App>) {
        let files = self.targets();
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        if files.is_empty() {
            return self.toast(tr.invoke_nothing_chosen(), false);
        }
        ui.set_by_date_title(tr.invoke_by_date(files.len() as i32));
        // (Found by a search they come from many folders: then the open one, too.)
        ui.set_by_date_folder(text_of(&self.st.borrow().folder));
        ui.set_by_date_way(self.st.borrow().settings.date_folders.clamp(0, 3));
        self.begin_naming(files);
        self.by_date_edited();
        ui.set_by_date_open(true);
    }

    fn date_folders(&self) -> Vec<(String, Vec<PathBuf>)> {
        let way = self.ui().get_by_date_way().max(0) as usize;
        let naming = &self.st.borrow().naming;
        names::by_date(&naming.files, |path| naming.facts(path), way)
    }

    pub(super) fn by_date_edited(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        {
            let naming = &self.st.borrow().naming;
            let first = naming.files.first().map(|file| naming.facts(file)).unwrap_or_default().when;
            let ways = names::FOLDERS.iter().map(|way| first.format(way).to_string().into()).collect();
            ui.set_by_date_ways(model(ways));
        }
        let row = |(name, files): (String, Vec<PathBuf>)| NameRow {
            old: name.into(),
            new: tr.invoke_pictures(files.len() as i32),
        };
        ui.set_by_date_rows(model(self.date_folders().into_iter().map(row).collect()));
        ui.set_by_date_state(self.naming_state());
    }

    pub(super) fn by_date_browse(&self) {
        work::choose(
            For::DateFolder,
            PathBuf::from(self.ui().get_by_date_folder().as_str()),
            self.tell.clone(),
        );
    }

    pub(super) fn by_date_done(&self, copy: bool) {
        let ui = self.ui();
        let base = PathBuf::from(ui.get_by_date_folder().trim());
        if !base.is_dir() {
            return self.toast(ui.global::<Tr>().invoke_no_folder(text_of(&base)), false);
        }
        if self.st.borrow().naming.read < self.st.borrow().naming.files.len() {
            return self.toast(self.naming_state(), false);
        }
        self.st.borrow_mut().settings.date_folders = ui.get_by_date_way();
        self.save();
        let mut folders = self.date_folders();
        for (_, files) in &mut folders {
            *files = self.st.borrow().grid.with_raw(std::mem::take(files));
        }
        ui.set_by_date_open(false);
        let mode = if copy { Mode::Copy } else { Mode::Move };
        let _ = self.worker.jobs.send(Job::Folders { folders, base, mode });
    }
}
