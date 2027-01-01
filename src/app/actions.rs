// What the keys, the menu and the buttons do, and what comes back from copying and moving.

use super::folders::Way;
use super::views::View;
use super::work::{self, For, Job, Side};
use super::{text_of, App, SharedString, TargetRow, Tr};
use crate::dirs::{self, name_of};
use crate::index::keeper::Order;
use crate::layout::Direction;
use crate::ops::{Answer, Back, Entry, Mode, Outcome, Question, Reason, Skipped, UndoOutcome, What};
use crate::{start, texts};
use slint::platform::Key;
use slint::ComponentHandle;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// What the window asks for one line of text for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asking {
    /// A new folder in this one; the files go into it.
    NewFolder {
        parent: PathBuf,
        files: Vec<PathBuf>,
        copy: bool,
    },
    Rename(PathBuf),
    Pattern(bool),
}

impl App {
    pub(super) fn act(self: &Rc<App>, what: &str) {
        match what {
            "open" => self.open_current(),
            "preview" => self.open_preview(),
            "close-preview" => self.close_preview(),
            "rename" => self.ask_rename(),
            "bin" => self.to_bin(),
            "new-folder" => {
                let parent = self.st.borrow().folder.clone();
                self.ask_new_folder(parent, vec![], false);
            }
            "all" => self.select(|pick, len| pick.all(len)),
            "all-or-none" => {
                let all = {
                    let st = self.st.borrow();
                    st.grid.pick.selected().len() == st.grid.files.len()
                };
                self.act(if all { "none" } else { "all" });
            }
            "read-again" => {
                let folder = self.st.borrow().folder.clone();
                self.refresh(&[folder]);
            }
            "copy-info" => self.copy_info(),
            "side-map" => self.load_side_map(),
            "clean-place" => {
                self.open_clean();
                self.ui().set_clean_place(true);
            }
            "none" => self.select(|pick, _| pick.none()),
            "invert" => self.select(|pick, len| pick.invert(len)),
            "previous" => self.select(|pick, _| pick.restore_previous()),
            "pattern" => self.ask_pattern(true),
            "pattern-off" => self.ask_pattern(false),
            "edit" => self.edit(),
            "notes" => self.open_notes(),
            "by-date" => self.open_by_date(),
            "fields" => self.open_fields(),
            "clean" => self.open_clean(),
            "shrink" => self.open_shrink(None),
            "describe" => self.open_describe(None),
            "about" => self.open_about(),
            "forget-passwords" => self.forget_passwords(),
            "describe-this" => self.describe_this(),
            "describe-pause" => self.describe_pause(),
            "describe-stop" => self.describe_stop(),
            "describe-go-on" => self.describe_go_on(),
            "describe-forget" => self.describe_forget(),
            "describe-compare" => self.open_matrix(),
            "describe-settings" => self.open_settings("ai"),
            "extensions" => self.open_settings("plugins"),
            "copy-to" => self.ask_target(self.targets(), true),
            "move-to" => self.ask_target(self.targets(), false),
            "browse-target" => {
                let start = self.st.borrow().folder.clone();
                work::choose(For::Target, start, self.tell.clone());
            }
            "clip-copy" => self.to_clipboard(false),
            "clip-cut" => self.to_clipboard(true),
            "clip-paths" => self.paths_to_clipboard(),
            "paste" => self.paste(),
            "erase" => self.ask_erase(),
            "sorting" => self.set_sorting(true),
            "sort-next" => self.sort_next(),
            "calendar" => self.open_page(Some(View::Calendar)),
            "map" => self.open_page(Some(View::Map)),
            _ if what.starts_with("calendar-") => self.calendar_act(what),
            _ if what.starts_with("map-") => self.map_act(what),
            "browsing" => {
                self.open_page(None);
                self.end_alike();
                self.st.borrow_mut().settings.panes = false;
                self.set_sorting(false);
                self.mode_changed();
                self.save();
            }
            "two-panes" => self.set_panes(true),
            "other-pane" => self.other_pane(),
            "copy-over" => self.send_over(true),
            "move-over" => self.send_over(false),
            "reject" => {
                let files = self.targets();
                self.toggle_rejects(&files);
            }
            "bin-rejects" => self.bin_rejects(),
            "search" => self.ui().invoke_focus_search(),
            "alike" => self.toggle_alike(),
            "alike-this" => self.alike_this(),
            "usual-widths" => self.usual_widths(),
            "alike-best" => self.best_this(),
            "alike-end" => self.end_alike(),
            "alike-exact" => self.toggle_exact(),
            "alike-others" => self.select_others(),
            "compare" => self.open_compare(),
            "close-compare" => self.close_compare(),
            "watch" => {
                let folder = self.st.borrow().folder.clone();
                self.watch_folder(&folder, true);
            }
            // Out of a search, to where the picture is.
            "its-folder" => {
                let file = self.st.borrow().grid.pick.focus().map(|i| self.st.borrow().grid.paths(&[i]));
                if let Some(file) = file.and_then(|file| file.into_iter().next()) {
                    self.st.borrow_mut().looking.below = false;
                    self.jump(&file);
                }
            }
            "mark" => {
                let files = self.targets();
                self.toggle_marks(&files);
            }
            "only-marked" => {
                let on = !self.st.borrow().only_marked;
                self.set_only_marked(on);
            }
            "add-favourite" => {
                let start = self.st.borrow().folder.clone();
                work::choose(For::Favourite, start, self.tell.clone());
            }
            "journal" => {
                self.show_journal();
                self.ui().set_journal_open(true);
            }
            "settings" => self.open_settings("general"),
            "file-manager" => {
                let st = self.st.borrow();
                let current = st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|f| f.path.clone());
                let path = current.unwrap_or_else(|| st.folder.clone());
                drop(st);
                self.started(start::show_in_file_manager(&path), "");
            }
            "show-bin" => self.show_bin(),
            "undo" => {
                let _ = self.worker.jobs.send(Job::Undo);
            }
            "stop" => {
                self.worker.stop.store(true, Ordering::Relaxed);
                self.conflict_answered(3, false);
            }
            _ => eprintln!("exoimagebrowser: unknown action {what}"),
        }
    }

    pub(super) fn folder_act(self: &Rc<App>, what: &str, folder: &Path) {
        match what {
            "open" => self.open_folder(folder, Way::New),
            "open-other" => self.open_in_other(folder),
            "new-folder" => self.ask_new_folder(folder.to_path_buf(), vec![], false),
            "file-manager" => self.started(start::show_in_file_manager(folder), ""),
            "refresh" => self.refresh(&[folder.to_path_buf()]),
            "rename" => {
                let title = self.ui().global::<Tr>().invoke_rename_folder();
                self.ask(Asking::Rename(folder.to_path_buf()), title, "".into(), &name_of(folder), 0);
            }
            "move-to" => self.ask_target(vec![folder.to_path_buf()], false),
            "shrink" => self.open_folder_shrink(folder),
            "describe" => self.open_describe(Some(folder)),
            "bin" => self.send(vec![folder.to_path_buf()], "bin", false),
            "favourite" => self.make_favourite(folder),
            "root" => self.set_tree_root(Some(folder)),
            "all-roots" => self.set_tree_root(None),
            "watch" => self.watch_folder(folder, true),
            "unwatch" => self.watch_folder(folder, false),
            _ => eprintln!("exoimagebrowser: unknown action {what}"),
        }
    }

    fn refresh(self: &Rc<App>, folders: &[PathBuf]) {
        let roots = super::folders::roots(&self.st.borrow().settings);
        self.drives_again(roots);
        self.folders_touched(folders);
    }

    pub(super) fn started(&self, result: std::io::Result<()>, what: &str) {
        if let Err(error) = result {
            let text = if what.is_empty() { error.to_string() } else { format!("{what} ({error})") };
            let message = self.ui().global::<Tr>().invoke_cannot_start(text.into());
            self.toast(message, false);
        }
    }

    fn show_bin(&self) {
        let result = if cfg!(windows) {
            std::process::Command::new("explorer").arg("shell:RecycleBinFolder").spawn().map(|_| ())
        } else if cfg!(target_os = "macos") {
            start::open(&std::env::home_dir().unwrap_or_default().join(".Trash"))
        } else {
            start::open(Path::new("trash:/"))
        };
        self.started(result, "");
    }

    fn select(&self, change: impl FnOnce(&mut crate::pick::Pick, usize)) {
        {
            let mut st = self.st.borrow_mut();
            let len = st.grid.files.len();
            change(&mut st.grid.pick, len);
        }
        self.show();
    }

    /// The selected pictures, or the current one.
    /// While sorting it is always the one that can be seen.
    pub(super) fn targets(&self) -> Vec<PathBuf> {
        let st = self.st.borrow();
        if st.sorting {
            return st.grid.pick.focus().map(|i| st.grid.paths(&[i])).unwrap_or_default();
        }
        st.grid.paths(&st.grid.pick.targets())
    }

    // ---------- where to ----------

    fn ask_target(&self, files: Vec<PathBuf>, copy: bool) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        if files.is_empty() {
            return self.toast(tr.invoke_nothing_chosen(), false);
        }
        let what = match files.as_slice() {
            [one] => name_of(one).into(),
            _ => tr.invoke_pictures(files.len() as i32),
        };
        ui.set_targets_title(if copy { tr.invoke_copy_where(what) } else { tr.invoke_move_where(what) });
        {
            let mut st = self.st.borrow_mut();
            let row = |key: String, path: &PathBuf| TargetRow {
                key: key.into(),
                name: name_of(path).into(),
                path: text_of(path),
            };
            let favourites = st.settings.favourites.iter().enumerate();
            let mut rows: Vec<TargetRow> = favourites
                .filter_map(|(n, path)| Some(row(((n + 1) % 10).to_string(), path.as_ref()?)))
                .collect();
            let known = |path: &PathBuf| st.settings.favourites.iter().flatten().any(|f| f == path);
            rows.extend(
                st.settings.recent.iter().filter(|path| !known(path)).map(|path| row(String::new(), path)),
            );
            ui.set_targets(super::model(rows));
            st.sending = Some((files, copy));
        }
        ui.set_targets_open(true);
    }

    pub(super) fn target_chosen(self: &Rc<App>, target: &str) {
        self.ui().set_targets_open(false);
        let sending = self.st.borrow_mut().sending.take();
        if let Some((files, copy)) = sending {
            self.send(files, target, copy);
        }
    }

    pub(super) fn target_digit(self: &Rc<App>, key: &str) -> bool {
        let folder = self.favourite(key);
        if let Some(folder) = &folder {
            self.target_chosen(&folder.to_string_lossy());
        }
        folder.is_some()
    }

    /// "1" is the first one, "0" the tenth.
    pub(super) fn favourite(&self, key: &str) -> Option<PathBuf> {
        let number: usize = key.parse().ok().filter(|n| *n < 10)?;
        self.st.borrow().settings.favourites[(number + 9) % 10].clone()
    }

    /// Ctrl + number copies, Alt + number moves, as in the viewer.
    fn to_favourite(self: &Rc<App>, key: &str, copy: bool) {
        let ui = self.ui();
        let files = self.targets();
        match self.favourite(key) {
            _ if files.is_empty() => self.toast(ui.global::<Tr>().invoke_nothing_chosen(), false),
            Some(folder) => self.send(files, &folder.to_string_lossy(), copy),
            None => self.toast(ui.global::<Tr>().invoke_no_favourite(key.into()), false),
        }
    }

    fn make_favourite(&self, folder: &Path) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let place = {
            let mut st = self.st.borrow_mut();
            let favourites = &mut st.settings.favourites;
            let known = favourites.iter().position(|f| f.as_deref() == Some(folder));
            let place = known.or_else(|| favourites.iter().position(Option::is_none));
            if let Some(place) = place {
                favourites[place] = Some(folder.to_path_buf());
            }
            place
        };
        self.save();
        match place {
            Some(n) => self.toast(
                tr.invoke_favourite_now(name_of(folder).into(), ((n + 1) % 10).to_string().into()),
                false,
            ),
            None => self.toast(tr.invoke_favourites_full(), false),
        }
    }

    pub(super) fn path_chosen(self: &Rc<App>, what: For, path: &Path) {
        match what {
            For::Target => self.target_chosen(&path.to_string_lossy()),
            For::IndexCopy => self.copy_index(path),
            For::CleanCopies => self.clean_folder_chosen(path),
            For::DateFolder => self.ui().set_by_date_folder(text_of(path)),
            For::Favourite => {
                self.make_favourite(path);
                self.show();
            }
            For::Setting(key) => self.setting_chosen(&key, path),
            For::MatrixQuestion => self.matrix_question(path),
            For::KeyFile => self.ui().set_password_key_file(text_of(path)),
            For::Program => self.program_chosen(path),
            For::Ollama { models } => self.ollama_folder_chosen(models, path),
        }
    }

    // ---------- clipboard ----------

    pub(super) fn clipboard<T>(
        &self,
        use_it: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Option<T> {
        let mut clipboard = self.clipboard.borrow_mut();
        if clipboard.is_none() {
            *clipboard = arboard::Clipboard::new().ok();
        }
        match clipboard.as_mut().map(use_it) {
            Some(Ok(value)) => Some(value),
            Some(Err(arboard::Error::ContentNotAvailable)) => None,
            Some(Err(error)) => {
                self.toast(error.to_string(), false);
                None
            }
            None => None,
        }
    }

    fn to_clipboard(&self, cut: bool) {
        let files = self.st.borrow().grid.with_raw(self.targets());
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        if files.is_empty() {
            return self.toast(tr.invoke_nothing_chosen(), false);
        }
        if self.clipboard(|c| c.set().file_list(&files)).is_some() {
            self.toast(tr.invoke_on_clipboard(files.len() as i32), false);
            self.st.borrow_mut().cut = if cut { files } else { vec![] };
        }
    }

    fn paths_to_clipboard(&self) {
        let paths: Vec<String> = self.targets().iter().map(|p| p.to_string_lossy().into_owned()).collect();
        if !paths.is_empty() && self.clipboard(|c| c.set_text(paths.join("\n"))).is_some() {
            self.toast(self.ui().global::<Tr>().invoke_paths_on_clipboard(paths.len() as i32), false);
        }
    }

    /// Files that were cut here are moved; all others are copied.
    fn paste(self: &Rc<App>) {
        let files = self.clipboard(|c| c.get().file_list()).unwrap_or_default();
        if files.is_empty() {
            return self.toast(self.ui().global::<Tr>().invoke_nothing_to_paste(), false);
        }
        let (cut, folder) = {
            let mut st = self.st.borrow_mut();
            let cut = st.cut == files;
            st.cut.clear();
            (cut, st.folder.clone())
        };
        self.send(files, &folder.to_string_lossy(), !cut);
    }

    // ---------- without the bin ----------

    fn ask_erase(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let files = self.targets();
        if files.is_empty() {
            return self.toast(tr.invoke_nothing_chosen(), false);
        }
        let files = self.st.borrow().grid.with_raw(self.guarded(files));
        if files.is_empty() {
            return;
        }
        ui.set_confirm_title(tr.invoke_erase_question(files.len() as i32));
        ui.set_confirm_help(tr.invoke_erase_help());
        ui.set_confirm_yes(tr.invoke_erase());
        ui.set_confirm_no("".into());
        ui.set_confirm_bad(true);
        self.st.borrow_mut().erasing = files;
        ui.set_confirm_open(true);
    }

    pub(super) fn confirmed(&self, yes: bool) {
        self.ui().set_confirm_open(false);
        if self.waits.replace(false) {
            return self.away_answered(yes);
        }
        if self.many_answered(yes) {
            return;
        }
        if std::mem::take(&mut self.st.borrow_mut().tidy.purging) {
            if yes {
                let _ = self.worker.jobs.send(Job::Purge);
            }
            return;
        }
        let files = std::mem::take(&mut self.st.borrow_mut().erasing);
        if yes && !files.is_empty() {
            let _ = self.worker.jobs.send(Job::Erase(files));
        }
    }

    // ---------- journal ----------

    fn show_journal(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let journal = self.journal.lock().expect("journal");
        let rows = journal.entries().iter().rev().map(|entry| {
            let n = entry.count as i32;
            let folder: SharedString = entry.dest.as_deref().map(name_of).unwrap_or_default().into();
            let what = match entry.what {
                What::Copy => tr.invoke_copied(n, folder),
                What::Move => tr.invoke_moved(n, folder),
                What::Bin => tr.invoke_binned(n),
                What::Rename if entry.count > 1 => tr.invoke_renamed_many(n),
                What::Rename => tr.invoke_renamed(new_name(entry)),
                What::Edit => tr.invoke_noted(n),
                What::Clean => tr.invoke_cleaned(n),
                What::Shrink => tr.invoke_shrunk(n),
            };
            let at = std::time::UNIX_EPOCH + Duration::from_secs(entry.at.max(0) as u64);
            super::JournalRow { what, date: texts::date(at).into() }
        });
        ui.set_journal(super::model(rows.collect()));
    }

    // ---------- one line of text ----------

    fn ask(&self, asking: Asking, title: SharedString, help: SharedString, value: &str, select: usize) {
        let ui = self.ui();
        self.st.borrow_mut().prompt = Some(asking);
        ui.set_prompt_title(title);
        ui.set_prompt_help(help);
        ui.set_prompt_problem("".into());
        ui.set_prompt_value(value.into());
        ui.set_prompt_select(select as i32);
        ui.set_prompt_open(true);
    }

    pub(super) fn ask_new_folder(&self, parent: PathBuf, files: Vec<PathBuf>, copy: bool) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let (title, help) = (tr.invoke_new_folder(), tr.invoke_new_folder_in(text_of(&parent)));
        let name = title.clone();
        self.ask(Asking::NewFolder { parent, files, copy }, title, help, &name, 0);
    }

    /// The current one; with more than one selected these get new names from a pattern.
    fn ask_rename(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let many = self.targets();
        if many.len() > 1 {
            return self.open_names(many);
        }
        let file = {
            let st = self.st.borrow();
            st.grid.pick.focus().map(|i| st.grid.paths(&[i])).unwrap_or_default()
        };
        let Some(file) = file.into_iter().next() else {
            return self.toast(tr.invoke_nothing_chosen(), false);
        };
        let stem = crate::sealed::stem(&file).len();
        let name = name_of(&file);
        self.ask(Asking::Rename(file), tr.invoke_rename(), "".into(), &name, stem);
    }

    fn ask_pattern(&self, on: bool) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let title = if on { tr.invoke_select_by_pattern() } else { tr.invoke_deselect_by_pattern() };
        self.ask(Asking::Pattern(on), title, tr.invoke_pattern_help(), "*.", 0);
    }

    pub(super) fn prompt_done(self: &Rc<App>, text: &str) {
        let text = text.trim();
        let Some(asking) = self.st.borrow().prompt.clone() else { return };
        let ui = self.ui();
        match asking {
            Asking::NewFolder { parent, files, copy } => {
                let folder = parent.join(text);
                let bad = text.is_empty() || text.contains(['/', '\\']) || matches!(text, "." | "..");
                let made = if bad {
                    Err(std::io::ErrorKind::InvalidInput.into())
                } else {
                    std::fs::create_dir(&folder)
                };
                if let Err(error) = made {
                    ui.set_prompt_problem(error.to_string().into());
                    return;
                }
                self.folders_touched(&[parent]);
                if !files.is_empty() {
                    let mode = if copy { Mode::Copy } else { Mode::Move };
                    let _ = self.worker.jobs.send(Job::Transfer { files, dest: folder, mode });
                }
            }
            Asking::Rename(file) => {
                if text.is_empty() {
                    return;
                }
                if text != name_of(&file) {
                    let _ = self.worker.jobs.send(Job::Rename(file, text.to_string()));
                }
            }
            Asking::Pattern(on) => {
                let mut st = self.st.borrow_mut();
                let names: Vec<String> = st.grid.files.iter().map(dirs::Entry::name).collect();
                st.grid.pick.pattern(&names, text, on);
            }
        }
        self.st.borrow_mut().prompt = None;
        ui.set_prompt_open(false);
        self.show();
    }

    // ---------- copying, moving, the bin ----------

    /// Sends files to a folder, into the bin ("bin") or into a new folder ("+new").
    pub(super) fn send(self: &Rc<App>, files: Vec<PathBuf>, target: &str, copy: bool) {
        if files.is_empty() {
            return;
        }
        let mode = if copy { Mode::Copy } else { Mode::Move };
        match target {
            "bin" => {
                let files = self.st.borrow().grid.with_raw(files);
                let _ = self.worker.jobs.send(Job::Bin(files));
            }
            "+new" => {
                let parent = self.st.borrow().folder.clone();
                self.ask_new_folder(parent, files, copy);
            }
            _ => {
                let _ = self.worker.jobs.send(Job::Transfer { files, dest: PathBuf::from(target), mode });
            }
        }
    }

    fn to_bin(self: &Rc<App>) {
        let files = self.targets();
        if files.is_empty() {
            self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false);
        } else {
            self.send(self.guarded(files), "bin", false);
        }
    }

    pub(super) fn job_started(&self, job: &Job) {
        let ui = self.ui();
        let (kind, all) = match job {
            Job::Transfer { files, mode, .. } => (if *mode == Mode::Copy { 1 } else { 2 }, files.len()),
            Job::Bin(files) => (3, files.len()),
            Job::Erase(files) => (5, files.len()),
            Job::Rename(..) | Job::RenameMany(_) => (0, 0),
            Job::Folders { folders, mode, .. } => {
                let all = folders.iter().map(|(_, files)| files.len()).sum();
                (if *mode == Mode::Copy { 1 } else { 2 }, all)
            }
            Job::Edit(edit) => (6, edit.files.len()),
            Job::Clean { files, .. } => (6, files.len()),
            Job::Shrink { files, .. } => (7, files.len()),
            Job::Action { files, .. } => (8, files.len()),
            Job::Purge => (5, 0),
            Job::Undo => (4, 0),
        };
        ui.set_work_done(0);
        ui.set_work_all(all as i32);
        ui.set_work(kind);
    }

    pub(super) fn name_is_taken(
        &self,
        question: &Question,
        coming: &Side,
        there: &Side,
        answer: Sender<(Answer, bool)>,
    ) {
        let ui = self.ui();
        let mut st = self.st.borrow_mut();
        let side = |side: &Side| super::Side {
            picture: side.image(),
            date: texts::date(side.modified).into(),
            size: texts::size(side.size, st.comma).into(),
            folder: text_of(side.path.parent().unwrap_or(&side.path)),
        };
        ui.set_conflict_name(name_of(&question.from).into());
        ui.set_conflict_new_name(question.new_name.as_str().into());
        ui.set_conflict_coming(side(coming));
        ui.set_conflict_there(side(there));
        st.question = Some(answer);
        ui.set_conflict_open(true);
    }

    pub(super) fn conflict_answered(&self, what: i32, all: bool) {
        let answer = match what {
            0 => Answer::Skip,
            1 => Answer::Rename,
            2 => Answer::Replace,
            _ => Answer::Cancel,
        };
        self.ui().set_conflict_open(false);
        if let Some(question) = self.st.borrow_mut().question.take() {
            let _ = question.send((answer, all));
        }
    }

    pub(super) fn job_done(self: &Rc<App>, job: &Job, outcome: &Outcome) {
        let ui = self.ui();
        ui.set_work(0);
        ui.set_can_undo(self.journal.lock().expect("journal").last().is_some());
        let tr = ui.global::<Tr>();
        let n = outcome.done as i32;
        let mut touched = BTreeSet::new();
        let mut parents = |files: &[PathBuf]| {
            touched.extend(files.iter().filter_map(|f| f.parent()).map(Path::to_path_buf));
        };
        if let Job::Transfer { files, .. } | Job::Bin(files) = job {
            let mut st = self.st.borrow_mut();
            let read = st.reads;
            st.on_their_way.done(files, read);
            drop(st);
            self.forget_rejects(files);
        }
        if let Some(entry) = &outcome.entry {
            self.marks_follow(&entry.steps, false);
            let _ = self.orders.send(Order::Done(entry.steps.clone(), false));
        }
        if let Job::Erase(files) = job {
            let gone: Vec<PathBuf> = files.iter().filter(|file| !file.exists()).cloned().collect();
            let mut st = self.st.borrow_mut();
            st.marks.set(&gone, false);
            st.best.set(&gone, false);
        }
        let mut parts: Vec<SharedString> = Vec::new();
        match job {
            Job::Transfer { files, dest, mode } => {
                parents(files);
                touched.insert(dest.clone());
                if outcome.done > 0 {
                    self.st.borrow_mut().settings.sent_to(dest);
                    self.save();
                }
                if *mode == Mode::Move {
                    self.folders_gone(files, |old| Some(dest.join(old.file_name()?)));
                }
                let name = name_of(dest).into();
                parts.push(if *mode == Mode::Copy {
                    tr.invoke_copied(n, name)
                } else {
                    tr.invoke_moved(n, name)
                });
            }
            Job::Erase(files) => {
                parents(files);
                parts.push(tr.invoke_erased(n));
            }
            Job::Bin(files) => {
                parents(files);
                self.folders_gone(files, |_| None);
                parts.push(tr.invoke_binned(n));
            }
            Job::Rename(from, name) => {
                parents(std::slice::from_ref(from));
                if outcome.done > 0 {
                    parts.push(tr.invoke_renamed(name.as_str().into()));
                    self.folders_gone(std::slice::from_ref(from), |old| Some(old.with_file_name(name)));
                    let new = from.with_file_name(name);
                    if new.is_file() {
                        self.st.borrow_mut().wanted = Some(new);
                    }
                }
            }
            Job::RenameMany(names) => {
                parents(&names.iter().map(|(from, _)| from.clone()).collect::<Vec<_>>());
                if outcome.done > 0 {
                    parts.push(tr.invoke_renamed_many(n));
                }
                // The current picture stays the current one.
                let current = {
                    let st = self.st.borrow();
                    st.grid.pick.focus().and_then(|i| st.grid.files.get(i)).map(|file| file.path.clone())
                };
                let new = names.iter().find(|(from, _)| Some(from) == current.as_ref());
                let new = new.map(|(from, name)| from.with_file_name(name)).filter(|new| new.is_file());
                if new.is_some() {
                    self.st.borrow_mut().wanted = new;
                }
            }
            Job::Folders { folders, base, mode } => {
                folders.iter().for_each(|(_, files)| parents(files));
                touched.extend(folders.iter().map(|(name, _)| base.join(name)));
                touched.insert(base.clone());
                let name = name_of(base).into();
                parts.push(if *mode == Mode::Copy {
                    tr.invoke_copied(n, name)
                } else {
                    tr.invoke_moved(n, name)
                });
            }
            Job::Edit(edit) => {
                parents(&edit.files);
                parts.push(if outcome.done > 0 || !outcome.skipped.is_empty() {
                    tr.invoke_noted(n)
                } else {
                    tr.invoke_nothing_changes()
                });
                self.look_again();
            }
            Job::Clean { files, into, .. } => {
                parents(files);
                touched.extend(into.clone());
                parts.push(tr.invoke_cleaned(n));
                self.look_again();
            }
            Job::Shrink { files, .. } => {
                parents(files);
                parts.push(tr.invoke_shrunk(n));
                if outcome.saved > 0 {
                    let size = texts::size(outcome.saved, self.st.borrow().comma);
                    parts.push(tr.invoke_saved(size.into()));
                }
                self.look_again();
            }
            Job::Action { files, action } => {
                parents(files);
                let new = outcome.entry.as_ref().map_or(0, |entry| entry.count);
                if new > 0 {
                    parts.push(tr.invoke_new_files(new as i32));
                } else if outcome.said.is_empty() && outcome.done > 0 {
                    parts.push(tr.invoke_action_done(action.label.as_str().into()));
                }
                self.foreign_done(action, outcome);
            }
            Job::Purge | Job::Undo => {}
        }
        if outcome.waiting {
            parts.push(tr.invoke_describe_waits());
        }
        let count =
            |wanted: fn(&Reason) -> bool| outcome.skipped.iter().filter(|s| wanted(&s.reason)).count() as i32;
        let same = count(|r| matches!(r, Reason::Same | Reason::Itself));
        if same > 0 {
            parts.push(tr.invoke_same_skipped(same));
        }
        let left_out = count(|r| *r == Reason::Chosen);
        if left_out > 0 {
            parts.push(tr.invoke_skipped(left_out));
        }
        if let Some((failed, why)) = self.failures(&outcome.skipped) {
            parts.push(tr.invoke_failed(failed, why.into()));
        }
        if outcome.stopped {
            parts.push(tr.invoke_stopped());
        }
        let text: Vec<&str> = parts.iter().map(SharedString::as_str).collect();
        let text = text.join(", ");
        // More than fits into one line: how much it was, and every picture that was left out.
        match job {
            Job::Shrink { .. } => self.report(text.as_str().into(), outcome, outcome.entry.is_some()),
            Job::Clean { .. } | Job::Action { .. } if !outcome.skipped.is_empty() => {
                self.report(text.as_str().into(), outcome, false)
            }
            _ => {}
        }
        if !text.is_empty() {
            self.toast(text, outcome.entry.is_some());
        }
        self.folders_touched(&touched.into_iter().collect::<Vec<_>>());
    }

    /// What is written about the current picture may be something else now.
    pub(super) fn look_again(&self) {
        let path = self.st.borrow_mut().about.take();
        self.ask_about(path);
    }

    pub(super) fn undone(self: &Rc<App>, outcome: Option<UndoOutcome>) {
        let ui = self.ui();
        ui.set_work(0);
        ui.set_can_undo(self.journal.lock().expect("journal").last().is_some());
        let tr = ui.global::<Tr>();
        let Some(outcome) = outcome else { return self.toast(tr.invoke_nothing_to_undo(), false) };
        let text = match self.failures(&outcome.left) {
            Some((n, why)) => tr.invoke_undone_but(n, why.into()),
            None => tr.invoke_undone(),
        };
        self.toast(text, false);
        self.look_again();
        self.marks_follow(&outcome.entry.steps, true);
        let _ = self.orders.send(Order::Done(outcome.entry.steps.clone(), true));
        // While sorting the picture that came back is the current one again.
        if self.is_sorting() {
            let folder = self.st.borrow().folder.clone();
            let back = outcome.entry.steps.iter().find_map(|step| match step {
                Back::Move { was, .. } => Some(was),
                Back::FromBin(token) => Some(&token.original),
                Back::Copy { .. } | Back::Made(_) | Back::Edit { .. } | Back::Replaced { .. } => None,
            });
            self.st.borrow_mut().wanted = back.filter(|path| path.parent() == Some(&folder)).cloned();
        }
        let mut touched: BTreeSet<PathBuf> = outcome.entry.dest.iter().cloned().collect();
        let mut gone = vec![];
        for step in &outcome.entry.steps {
            touched.extend(step.folders());
            if let Back::Move { now, was } = step {
                gone.push((now.clone(), was.clone()));
            }
        }
        let places: Vec<PathBuf> = gone.iter().map(|(now, _)| now.clone()).collect();
        self.folders_gone(&places, |old| gone.iter().find(|(now, _)| now == old).map(|(_, was)| was.clone()));
        self.show_journal();
        self.folders_touched(&touched.into_iter().collect::<Vec<_>>());
    }

    // ---------- keys ----------

    /// True: the key did something.
    pub(super) fn key(self: &Rc<App>, text: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
        let is = |key: Key| text == SharedString::from(key).as_str();
        if self.is_comparing() {
            return self.key_in_compare(text, ctrl);
        }
        if self.preview_is_open() {
            return self.key_in_preview(text, ctrl);
        }
        if self.is_sorting() {
            if let Some(used) = self.key_in_sorting(text, ctrl, shift, alt) {
                return used;
            }
        }
        if self.has_page() {
            if let Some(used) = self.key_on_page(text, ctrl) {
                return used;
            }
        }
        let digit = matches!(text.as_bytes(), [b'0'..=b'9']);
        if digit && ctrl != alt && !shift {
            self.to_favourite(text, ctrl);
            return true;
        }
        if ctrl && !alt {
            match text.to_lowercase().as_str() {
                "a" => self.act("all"),
                "z" => self.act(if shift { "previous" } else { "undo" }),
                "l" => self.ui().invoke_type_path(),
                "f" => self.act("search"),
                "r" => {
                    let folder = self.st.borrow().folder.clone();
                    self.refresh(&[folder]);
                }
                "c" => self.act(if shift { "clip-paths" } else { "clip-copy" }),
                "x" => self.act("clip-cut"),
                "v" => self.act("paste"),
                "e" => self.act("edit"),
                "i" => self.act("notes"),
                "b" => self.act("alike-best"),
                "," => self.act("settings"),
                "q" => {
                    let _ = slint::quit_event_loop();
                }
                _ if is(Key::F1) => self.set_view(false),
                _ if is(Key::F2) => self.set_view(true),
                _ if is(Key::F3) => self.set_sorting(true),
                _ if is(Key::F5) => self.act("alike"),
                _ if is(Key::F6) => self.act("alike-this"),
                _ if is(Key::F4) => {
                    let on = !self.two();
                    self.set_panes(on);
                }
                _ => return false,
            }
            return true;
        }
        if alt {
            match () {
                () if is(Key::LeftArrow) => self.go(-1),
                () if is(Key::RightArrow) => self.go(1),
                () if is(Key::UpArrow) => self.go(0),
                () if is(Key::Return) => self.toggle_panel(false),
                () => return false,
            }
            return true;
        }
        match () {
            () if is(Key::Escape) => {
                if self.ui().global::<super::Drops>().get_own() {
                    self.stop_drag();
                } else if !self.cancelled() {
                    self.act("none");
                }
            }
            () if is(Key::F3) => self.act("preview"),
            () if is(Key::F2) || (is(Key::F6) && shift) => self.act("rename"),
            () if is(Key::F4) => self.act("edit"),
            () if is(Key::F5) => self.act(if self.two() { "copy-over" } else { "copy-to" }),
            () if is(Key::F6) => self.act(if self.two() { "move-over" } else { "move-to" }),
            () if (is(Key::Tab) || is(Key::Backtab)) && self.two() => self.other_pane(),
            () if is(Key::F8) => self.act("compare"),
            () if is(Key::F9) => self.toggle_panel(true),
            () if is(Key::F11) => {
                let ui = self.ui();
                ui.set_full(!ui.get_full());
            }
            () if is(Key::F7) => self.act("new-folder"),
            () if (is(Key::F10) && shift) || is(Key::Menu) => self.menu_by_key(),
            () if is(Key::Delete) => self.act(if shift { "erase" } else { "bin" }),
            () if is(Key::Backspace) => self.go(0),
            () if is(Key::Return) => self.act("open"),
            () if is(Key::F1) => self.act("about"),
            () if is(Key::Insert) || text == " " => {
                self.select(|pick, _| pick.toggle_focus());
                if is(Key::Insert) {
                    self.step(false, |arranged, i, _| arranged.beside(i, Direction::Right));
                }
            }
            () if is(Key::LeftArrow) => self.step(shift, |a, i, _| a.beside(i, Direction::Left)),
            () if is(Key::RightArrow) => self.step(shift, |a, i, _| a.beside(i, Direction::Right)),
            () if is(Key::UpArrow) => self.step(shift, |a, i, _| a.beside(i, Direction::Up)),
            () if is(Key::DownArrow) => self.step(shift, |a, i, _| a.beside(i, Direction::Down)),
            () if is(Key::PageUp) => self.step(shift, |a, i, height| a.page(i, false, height)),
            () if is(Key::PageDown) => self.step(shift, |a, i, height| a.page(i, true, height)),
            () if is(Key::Home) => self.step(shift, |_, _, _| 0),
            () if is(Key::End) => self.step(shift, |_, _, _| usize::MAX),
            // (Not in the middle of a name that is being typed.)
            () if text.eq_ignore_ascii_case("q") && !self.is_typing() => {
                self.act(if shift { "only-marked" } else { "mark" });
            }
            () if text == "*" => self.act("invert"),
            () if text == "+" => self.act("pattern"),
            () if text == "-" => self.act("pattern-off"),
            () => return self.typed(text),
        }
        true
    }

    fn toggle_panel(&self, tree: bool) {
        let ui = self.ui();
        if tree {
            ui.set_show_tree(!ui.get_show_tree());
        } else {
            ui.set_show_info(!ui.get_show_info());
        }
        self.panels_changed();
    }

    /// For Slint a drag inside of the window ends when the mouse leaves it.
    fn stop_drag(&self) {
        let ui = self.ui.clone();
        // (Not inside of the key event.)
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(ui) = ui.upgrade() {
                ui.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
            }
        });
    }

    fn step(&self, shift: bool, to: impl FnOnce(&crate::layout::Arranged, usize, f32) -> usize) {
        let height = self.ui().get_view_height();
        let to = {
            let mut st = self.st.borrow_mut();
            if st.grid.files.is_empty() {
                return;
            }
            let last = st.grid.files.len() - 1;
            // The first key goes to the first picture.
            let to = st.grid.pick.focus().map_or(0, |i| to(st.grid.arranged(), i, height)).min(last);
            st.grid.pick.step(to, shift);
            to
        };
        self.reveal(to);
    }

    fn menu_by_key(&self) {
        let ui = self.ui();
        let tile = {
            let st = self.st.borrow();
            st.grid.pick.focus().and_then(|i| st.grid.arranged().tile(i))
        };
        let top = ui.get_top();
        let (x, y) = tile.map_or((40.0, top + 40.0), |t| (t.x + 20.0, t.y.max(top) + 20.0));
        ui.invoke_show_menu(x, y, tile.is_some());
    }

    fn is_typing(&self) -> bool {
        self.st.borrow().typed.1.is_some_and(|last| last.elapsed() < Duration::from_millis(900))
    }

    /// Letters go to the first name that begins with them.
    fn typed(&self, text: &str) -> bool {
        let printable = text.chars().all(|c| !c.is_control() && !('\u{e000}'..='\u{f8ff}').contains(&c));
        if text.is_empty() || !printable {
            return false;
        }
        let found = {
            let mut st = self.st.borrow_mut();
            let (typed, last) = &mut st.typed;
            if last.is_none_or(|last| last.elapsed() > Duration::from_millis(900)) {
                typed.clear();
            }
            typed.push_str(&text.to_lowercase());
            *last = Some(Instant::now());
            let typed = typed.clone();
            let found = st.grid.files.iter().position(|f| f.name().to_lowercase().starts_with(&typed));
            if let Some(i) = found {
                st.grid.pick.step(i, false);
            }
            found
        };
        if let Some(i) = found {
            self.reveal(i);
        }
        true
    }

    fn key_in_preview(self: &Rc<App>, text: &str, ctrl: bool) -> bool {
        let is = |keys: &[Key]| keys.iter().any(|key| text == SharedString::from(*key).as_str());
        match () {
            () if ctrl && text == "z" => self.act("undo"),
            () if text.eq_ignore_ascii_case("q") && !ctrl => {
                // (Like Del: only the one that can be seen.)
                let file = {
                    let st = self.st.borrow();
                    st.grid.pick.focus().map(|i| st.grid.paths(&[i])).unwrap_or_default()
                };
                self.toggle_marks(&file);
            }
            () if is(&[Key::RightArrow, Key::DownArrow, Key::PageDown]) || text == " " => {
                self.preview_step(1)
            }
            () if is(&[Key::LeftArrow, Key::UpArrow, Key::PageUp, Key::Backspace]) => self.preview_step(-1),
            () if is(&[Key::Home]) => self.preview_step(-i32::MAX),
            () if is(&[Key::End]) => self.preview_step(i32::MAX),
            () if is(&[Key::Insert]) => {
                self.select(|pick, _| pick.toggle_focus());
                self.preview_step(1);
            }
            () if is(&[Key::Delete]) => {
                // Only the one that can be seen, whatever else is selected.
                let file = {
                    let st = self.st.borrow();
                    st.grid.pick.focus().map(|i| st.grid.paths(&[i])).unwrap_or_default()
                };
                self.send(file, "bin", false);
            }
            () if is(&[Key::F11]) => {
                let ui = self.ui();
                ui.set_full(!ui.get_full());
            }
            () if is(&[Key::Return]) && self.current_is_locked() => self.act("open"),
            () if is(&[Key::Escape, Key::F3, Key::Return]) => self.close_preview(),
            () => return false,
        }
        true
    }
}

impl App {
    /// How many failed, and why the first one did.
    fn failures(&self, skipped: &[Skipped]) -> Option<(i32, String)> {
        let failed: Vec<(&Skipped, &String)> = skipped
            .iter()
            .filter_map(|s| match &s.reason {
                Reason::Failed(why) => Some((s, why)),
                _ => None,
            })
            .collect();
        let (first, why) = failed.first()?;
        Some((failed.len() as i32, format!("{}: {}", name_of(&first.path), self.plugin_words(why))))
    }
}

/// The name a picture got, from the way back.
fn new_name(entry: &Entry) -> SharedString {
    let now = entry.steps.iter().find_map(|step| match step {
        Back::Move { now, .. } => Some(name_of(now)),
        _ => None,
    });
    now.unwrap_or_default().into()
}
