// The windows for the files themselves: all fields of the camera, taking the extra data out, and making JPEG files smaller.

use super::work::{self, For, Job};
use super::{model, text_of, App, FieldRow, NameRow, SharedString, ShrinkForm, Tr};
use crate::dirs::name_of;
use crate::fields::{self, Field};
use crate::index::words::fold;
use crate::notes::{self, Values};
use crate::ops::{Change, Clean, Edit, How, Left, Outcome, Reason, Rule};
use crate::{sealed, texts};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct Tidy {
    /// The picture whose fields are shown, what they were, and what they are now.
    path: PathBuf,
    fields: Vec<Field>,
    typed: Vec<String>,
    /// These lose their extra data; true: only the place.
    clean: (Vec<PathBuf>, bool),
    /// For making files smaller: the selected pictures, the folder, and what was found in the end.
    selected: Vec<PathBuf>,
    folder: PathBuf,
    found: Option<Vec<PathBuf>>,
    /// Counts the questions to the disk.
    asked: u64,
    /// The comparison shows a trial.
    pub trial: bool,
    /// The question that is open is about the bin.
    pub purging: bool,
}

impl App {
    // ---------- all fields ----------

    pub(super) fn open_fields(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let path = {
            let st = self.st.borrow();
            st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|file| file.path.clone())
        };
        let Some(path) = path else { return self.toast(tr.invoke_nothing_chosen(), false) };
        if sealed::is_locked(&path) {
            return self.ask_password(&path);
        }
        let read = || sealed::held(&path).and_then(|file| fields::read(&file));
        let fields = std::panic::catch_unwind(read).ok().flatten();
        let Some(fields) = fields else {
            return self.toast(tr.invoke_no_fields(name_of(&path).into()), false);
        };
        ui.set_fields_title(name_of(&path).into());
        ui.set_fields_filter("".into());
        {
            let tidy = &mut self.st.borrow_mut().tidy;
            tidy.typed = fields.iter().map(|field| field.text.clone()).collect();
            (tidy.path, tidy.fields) = (path, fields);
        }
        self.show_fields();
        ui.set_fields_open(true);
    }

    pub(super) fn show_fields(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let filter = fold(ui.get_fields_filter().trim());
        let rows = {
            let tidy = &self.st.borrow().tidy;
            let row = |(i, field): (usize, &Field)| {
                let known = tr.invoke_exif_name(field.key.as_str().into());
                let name = if known.is_empty() { field.name.as_str().into() } else { known };
                FieldRow { field: i as i32, name, text: tidy.typed[i].as_str().into(), fixed: field.fixed }
            };
            let wanted =
                |row: &FieldRow| fold(&row.name).contains(&filter) || fold(&row.text).contains(&filter);
            tidy.fields.iter().enumerate().map(row).filter(wanted).collect()
        };
        ui.set_fields_rows(model(rows));
        self.fields_state();
    }

    /// A field that the picture does not have yet: "photoshop:City", "IPTC:City".
    pub(super) fn add_field(&self, typed: &str) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let Some(field) = fields::new_field(typed) else {
            return self.toast(tr.invoke_no_field(typed.into()), false);
        };
        // (It may be there already: then it is only shown.)
        ui.set_fields_filter(field.name.as_str().into());
        {
            let tidy = &mut self.st.borrow_mut().tidy;
            if !tidy.fields.iter().any(|known| known.key == field.key) {
                tidy.fields.push(field);
                tidy.typed.push(String::new());
            }
        }
        self.show_fields();
    }

    pub(super) fn field_typed(&self, field: i32, text: &str) {
        if let Some(typed) = self.st.borrow_mut().tidy.typed.get_mut(field.max(0) as usize) {
            *typed = text.to_string();
        }
        self.fields_state();
    }

    fn fields_state(&self) {
        let ui = self.ui();
        let count = {
            let tidy = &self.st.borrow().tidy;
            tidy.fields.iter().zip(&tidy.typed).filter(|(field, typed)| field.text != **typed).count()
        };
        let tr = ui.global::<Tr>();
        ui.set_fields_state(if count == 0 {
            tr.invoke_nothing_changes()
        } else {
            tr.invoke_fields_change(count as i32)
        });
    }

    pub(super) fn save_fields(&self) {
        let mut values = Values::default();
        let mut fields = std::collections::BTreeMap::new();
        let path = {
            let tidy = &self.st.borrow().tidy;
            for (field, typed) in
                tidy.fields.iter().zip(&tidy.typed).filter(|(field, typed)| field.text != **typed)
            {
                // Day and place also go into the database of photo-describe.
                match field.key.as_str() {
                    "taken" if notes::day(typed).is_some() => values.taken = notes::day(typed),
                    "position" if notes::spot(typed).is_some() => values.place = notes::spot(typed),
                    _ => drop(fields.insert(field.key.clone(), typed.trim().to_string())),
                }
            }
            tidy.path.clone()
        };
        self.ui().set_fields_open(false);
        let into_database = !values.is_empty();
        values.fields = Some(fields).filter(|fields| !fields.is_empty());
        if !values.is_empty() {
            let edit =
                Edit { files: vec![path], change: Change::One(values), into_file: true, into_database };
            let _ = self.worker.jobs.send(Job::Edit(Box::new(edit)));
        }
    }

    // ---------- extra data ----------

    pub(super) fn open_clean(&self) {
        let some = !self.targets().is_empty();
        let files = self.open_targets();
        if some && files.is_empty() {
            return;
        }
        let files: Vec<PathBuf> = files.into_iter().filter(|file| sealed::is_open(file)).collect();
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        if files.is_empty() {
            return self.toast(tr.invoke_nothing_chosen(), false);
        }
        ui.set_clean_title(tr.invoke_clean_title(files.len() as i32));
        self.st.borrow_mut().tidy.clean = (files, false);
        ui.set_clean_place(false);
        ui.set_clean_open(true);
    }

    pub(super) fn clean_done(&self, only_place: bool, copies: bool) {
        self.ui().set_clean_open(false);
        self.st.borrow_mut().tidy.clean.1 = only_place;
        if copies {
            let start = self.st.borrow().folder.clone();
            work::choose(For::CleanCopies, start, self.tell.clone());
        } else {
            self.send_clean(None);
        }
    }

    pub(super) fn send_clean(&self, into: Option<PathBuf>) {
        let (files, only_place) = std::mem::take(&mut self.st.borrow_mut().tidy.clean);
        let what = if only_place { Clean::Gps } else { Clean::All };
        if !files.is_empty() {
            let _ = self.worker.jobs.send(Job::Clean { files, what, into });
        }
    }

    // ---------- smaller files ----------

    /// `folder`: from the tree; None: the selected pictures, or the open folder.
    pub(super) fn open_shrink(&self, folder: Option<&Path>) {
        let ui = self.ui();
        let selected = {
            let st = self.st.borrow();
            let selected: Vec<usize> = st.grid.pick.selected().iter().copied().collect();
            if folder.is_none() {
                st.grid.paths(&selected)
            } else {
                vec![]
            }
        };
        if !selected.is_empty() && self.asked_first(selected.clone()).is_empty() {
            return;
        }
        let folder = folder.map_or_else(|| self.st.borrow().folder.clone(), Path::to_path_buf);
        ui.set_shrink_selected(selected.len() as i32);
        ui.set_shrink_folder(name_of(&folder).into());
        let quality = self.st.borrow().settings.shrink_quality;
        ui.set_shrink_form(ShrinkForm {
            scope: i32::from(selected.is_empty()),
            lossy: quality > 0,
            quality: f32::from(if quality > 0 { quality } else { 85 }),
            ..ShrinkForm::default()
        });
        ui.set_shrink_working(false);
        {
            let tidy = &mut self.st.borrow_mut().tidy;
            (tidy.selected, tidy.folder) = (selected, folder);
        }
        self.shrink_scoped();
        ui.set_shrink_open(true);
    }

    /// Counts what the window is about now.
    pub(super) fn shrink_scoped(&self) {
        let ui = self.ui();
        ui.set_shrink_state(ui.global::<Tr>().invoke_counting());
        let scope = ui.get_shrink_form().scope;
        let (from, asked) = {
            let tidy = &mut self.st.borrow_mut().tidy;
            tidy.asked += 1;
            tidy.found = None;
            let from = match scope {
                0 => work::From::Files(tidy.selected.clone()),
                scope => work::From::Folder(tidy.folder.clone(), scope == 2),
            };
            (from, tidy.asked)
        };
        let exclude = self.st.borrow().settings.exclude.clone();
        work::find_jpegs(from, exclude, asked, self.tell.clone());
    }

    pub(super) fn jpegs_found(&self, asked: u64, files: Vec<PathBuf>, bytes: u64, done: usize) {
        if self.st.borrow().tidy.asked != asked {
            return;
        }
        let ui = self.ui();
        let size = texts::size(bytes, self.st.borrow().comma);
        ui.set_shrink_state(ui.global::<Tr>().invoke_jpegs(files.len() as i32, size.into(), done as i32));
        self.st.borrow_mut().tidy.found = Some(files);
    }

    fn shrink_rule(&self) -> Rule {
        let form = self.ui().get_shrink_form();
        let how =
            if form.lossy { How::Lossy(form.quality.round().clamp(50.0, 99.0) as u8) } else { How::Lossless };
        Rule { how, previews: form.previews, heic: form.heic, again: form.again }
    }

    pub(super) fn shrink_done(&self) {
        let ui = self.ui();
        // (Still counting.)
        let Some(files) = self.st.borrow_mut().tidy.found.take() else {
            return self.toast(ui.global::<Tr>().invoke_counting(), false);
        };
        let rule = self.shrink_rule();
        self.st.borrow_mut().settings.shrink_quality = match rule.how {
            How::Lossless => 0,
            How::Lossy(quality) => quality,
        };
        self.save();
        ui.set_shrink_open(false);
        if !files.is_empty() {
            let _ = self.worker.jobs.send(Job::Shrink { files, rule });
        }
    }

    pub(super) fn shrink_trial(&self) {
        let ui = self.ui();
        let current = {
            let st = self.st.borrow();
            st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|file| file.path.clone())
        };
        // (Of another folder: the first one of those that were found.)
        let first = self.st.borrow().tidy.found.as_ref().and_then(|files| files.first().cloned());
        let Some(path) = current.filter(|path| crate::ops::shrink::can(path)).or(first) else {
            return self.toast(ui.global::<Tr>().invoke_left_out(Left::NoJpeg as i32), false);
        };
        ui.set_shrink_working(true);
        work::trial(path, self.shrink_rule(), self.trial_folder(), self.tell.clone());
    }

    pub(super) fn trial_ready(&self, original: PathBuf, made: Result<PathBuf, Reason>) {
        let ui = self.ui();
        ui.set_shrink_working(false);
        if !ui.get_shrink_open() {
            return;
        }
        match made {
            Ok(new) => {
                ui.set_shrink_open(false);
                self.st.borrow_mut().tidy.trial = true;
                self.compare_these(vec![original, new]);
            }
            Err(reason) => self.toast(self.reason_text(&reason), false),
        }
    }

    // ---------- what came out ----------

    pub(super) fn reason_text(&self, reason: &Reason) -> SharedString {
        match reason {
            Reason::Left(left) => self.ui().global::<Tr>().invoke_left_out(*left as i32),
            Reason::Failed(text) => self.plugin_words(text),
            Reason::Same | Reason::Itself | Reason::Chosen => "".into(),
        }
    }

    pub(super) fn report(&self, title: SharedString, outcome: &Outcome, can_purge: bool) {
        let ui = self.ui();
        let rows = outcome.skipped.iter().map(|skipped| NameRow {
            old: name_of(&skipped.path).into(),
            new: self.reason_text(&skipped.reason),
        });
        ui.set_report_title(title);
        ui.set_report_rows(model(rows.collect()));
        // (On macOS a program cannot take anything out of the bin.)
        ui.set_report_purge(can_purge && !cfg!(target_os = "macos"));
        ui.set_report_open(true);
    }

    pub(super) fn ask_purge(self: &Rc<App>) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        ui.set_report_open(false);
        self.st.borrow_mut().tidy.purging = true;
        ui.set_confirm_title(tr.invoke_purge_question());
        ui.set_confirm_help(tr.invoke_purge_help());
        ui.set_confirm_yes(tr.invoke_erase());
        ui.set_confirm_no("".into());
        ui.set_confirm_bad(true);
        ui.set_confirm_open(true);
    }

    pub(super) fn purged(&self, count: Result<usize, String>) {
        let ui = self.ui();
        ui.set_work(0);
        ui.set_can_undo(self.journal.lock().expect("journal").last().is_some());
        let tr = ui.global::<Tr>();
        match count {
            Ok(count) => self.toast(tr.invoke_purged(count as i32), false),
            Err(error) => self.toast(error, false),
        }
    }

    pub(super) fn open_folder_shrink(&self, folder: &Path) {
        self.open_shrink(Some(folder));
    }

    pub(super) fn clean_folder_chosen(&self, folder: &Path) {
        if folder.is_dir() {
            self.send_clean(Some(folder.to_path_buf()));
        } else {
            self.toast(self.ui().global::<Tr>().invoke_no_folder(text_of(folder)), false);
        }
    }
}
