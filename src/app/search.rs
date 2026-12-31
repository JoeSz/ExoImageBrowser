// Searching in the index and the filters: the field at the top, the second page of the left side, and what the program
// tells the keeper of the index. A search takes the place of the folder in the pane; the folder stays where it looks.

use super::alike::Alike;
use super::work::{self, News, Tell};
use super::{language, text_of, App, FilterRow, Tr};
use crate::dirs::{self, Entry};
use crate::index::keeper::{root_of, Order, Phase, Plan, Status};
use crate::index::names::{self, Named};
use crate::index::query::{self, Click, Field};
use crate::index::words::{self, Language};
use crate::index::{Count, Found, Index, Likeness, Search};
use exocommon::Run;

pub type Asked = Likeness;
use crate::settings::Settings;
use slint::{ComponentHandle, Model, SharedString};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

/// What a pane looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Looking {
    pub text: String,
    /// Not only in the folder that is open.
    pub everywhere: bool,
    /// Also without a text: the folder with everything below.
    pub below: bool,
    /// Only pictures that are alike.
    pub alike: Option<Alike>,
}

impl Looking {
    /// The pane shows what the index has found, not a folder.
    pub fn is_on(&self) -> bool {
        self.below || self.alike.is_some() || !self.text.trim().is_empty()
    }
}

/// What was found on the disk itself, for a folder the index does not know (yet), and what the index has said.
#[derive(Default)]
pub struct Names {
    /// The search it belongs to; another one: it is old.
    round: Option<u64>,
    /// The walk through the folders that is going on, or was the last one. It ends when nobody has this any more.
    walk: Arc<u64>,
    named: Named,
    /// These are from a walk before: they stay until the new one is at its end.
    old: bool,
    /// Files have come or gone since the walk has begun.
    again: bool,
    index: Option<Found>,
    /// It was said that these are only similar.
    told: bool,
}

/// For the thread that asks the index; a new wish of a pane takes the place of the one before.
pub struct Ask {
    /// Comes back with the answer.
    pub round: u64,
    pub search: Search,
    pub alike: Option<Asked>,
    pub pictures: bool,
    pub filters: bool,
}

pub enum Wish {
    /// The file of the index, and the database of photo-describe.
    Open(PathBuf, Option<PathBuf>),
    Ask(Ask),
}

pub fn finder(tell: Tell) -> Sender<Wish> {
    let (sender, wishes) = channel::<Wish>();
    std::thread::spawn(move || {
        let mut index: Result<Index, String> = Err("index".into());
        while let Ok(first) = wishes.recv() {
            let mut asked: Vec<Ask> = Vec::new();
            for wish in std::iter::once(first).chain(wishes.try_iter()) {
                match wish {
                    Wish::Open(file, describe) => {
                        index = Index::open(&file, describe.as_deref())
                            .map_err(|error| format!("{}: {error}", file.display()));
                    }
                    Wish::Ask(mut ask) => {
                        if let Some(old) = asked.iter().position(|old| old.round == ask.round) {
                            let old = asked.remove(old);
                            (ask.pictures, ask.filters) =
                                (ask.pictures || old.pictures, ask.filters || old.filters);
                        }
                        asked.push(ask);
                    }
                }
            }
            // (Two panes may ask at the same time; what came before that is old.)
            let old = asked.len().saturating_sub(2);
            for ask in asked.into_iter().skip(old) {
                let index = match &index {
                    Ok(index) => index,
                    Err(error) => {
                        tell.tell(News::Found { round: ask.round, found: Err(error.clone()) });
                        continue;
                    }
                };
                if ask.pictures {
                    let found = match &ask.alike {
                        Some(alike) => index.find_alike(&ask.search, alike),
                        None => index.find_or_similar(&ask.search),
                    };
                    let found = found.map_err(|error| error.to_string());
                    tell.tell(News::Found { round: ask.round, found });
                }
                if ask.filters {
                    let counts = index.counts(&ask.search).unwrap_or_default();
                    tell.tell(News::Counts { round: ask.round, counts });
                }
            }
        }
    });
    sender
}

/// The folder for pictures of this user, where the index begins.
fn pictures_folder() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    #[cfg(target_os = "linux")]
    {
        // XDG_PICTURES_DIR="$HOME/Képek"
        let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
        let line = dirs.lines().find_map(|line| line.trim().strip_prefix("XDG_PICTURES_DIR="));
        let named =
            line.map(|value| value.trim_matches('"')).map(|value| match value.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(value),
            });
        // (The whole home folder stands for "none".)
        if let Some(named) = named.filter(|named| *named != home && named.is_dir()) {
            return Some(named);
        }
    }
    Some(home.join("Pictures")).filter(|folder| folder.is_dir())
}

/// Where photo-describe keeps its database if nobody has moved it.
fn usual_describe() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    // As the script does it: its own settings come before the environment.
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let config =
        ["joe/photo_describe/photo_describe.conf", "photo_describe.conf"].map(|name| config.join(name));
    let config = config.iter().find_map(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
    let moved = moved_data(&config, &home).or_else(|| std::env::var_os("PHOTO_DATA_DIR").map(PathBuf::from));
    if let Some(folder) = moved.filter(|folder| !folder.as_os_str().is_empty()) {
        return Some(folder.join("photos.db"));
    }
    let data = std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
    ["joe/photo_describe/photos.db", "photo_describe/photos.db"]
        .iter()
        .map(|p| data.join(p))
        .find(|p| p.is_file())
}

/// PHOTO_DATA_DIR of the settings of photo-describe (lines of Bash). None: not there, or made of other variables than HOME.
fn moved_data(config: &str, home: &Path) -> Option<PathBuf> {
    let line = config.lines().rev().find_map(|line| {
        let line = line.trim_start();
        line.strip_prefix("export ").unwrap_or(line).trim_start().strip_prefix("PHOTO_DATA_DIR=")
    })?;
    let value = match line.chars().next()? {
        quote @ ('"' | '\'') => line[1..].split(quote).next()?,
        _ => line.split_whitespace().next()?,
    };
    let home = home.to_str()?;
    let value = value.replace("${HOME}", home).replace("$HOME", home);
    let value = value.strip_prefix("~/").map(|rest| format!("{home}/{rest}")).unwrap_or(value);
    (!value.is_empty() && !value.contains('$')).then(|| value.into())
}

/// As the system writes it, without links: photo-describe knows the pictures under these names.
pub fn real(folder: &Path) -> PathBuf {
    if cfg!(windows) {
        return folder.to_path_buf();
    }
    folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf())
}

pub fn index_file(settings: &Settings, data: &Path) -> PathBuf {
    settings.index_file.clone().unwrap_or_else(|| data.join("index.db"))
}

fn fold_same(a: &str, b: &str) -> bool {
    words::fold(a.trim()) == words::fold(b.trim())
}

pub fn describe_file(settings: &Settings) -> Option<PathBuf> {
    settings.describe_file.clone().or_else(usual_describe)
}

pub fn watched(settings: &Settings) -> Vec<PathBuf> {
    settings.watched.clone().unwrap_or_else(|| pictures_folder().into_iter().collect())
}

impl App {
    /// The index as the settings want it.
    pub(super) fn plan_index(&self) {
        let st = self.st.borrow();
        let file = index_file(&st.settings, &self.data);
        let folders = if st.settings.index { watched(&st.settings) } else { vec![] };
        // (Switched off: what is there stays, it is only not looked after.)
        if st.settings.index {
            let folders = folders.iter().map(|folder| real(folder)).collect();
            let _ = self.orders.send(Order::Plan(Plan {
                file: file.clone(),
                folders,
                exclude: st.settings.exclude.clone(),
            }));
        }
        let _ = self.finder.send(Wish::Open(file, describe_file(&st.settings)));
    }

    pub(super) fn index_told(self: &Rc<App>, status: Status) {
        let ui = self.ui();
        let changed = {
            let mut st = self.st.borrow_mut();
            let changed = st.index.changes != status.changes;
            st.index = status;
            changed
        };
        let st = self.st.borrow();
        ui.set_index_phase(match st.index.phase {
            Phase::Idle => 0,
            Phase::Looking => 1,
            Phase::Reading => 2,
            Phase::Paused => 3,
            Phase::Waiting => 4,
            Phase::Printing => 5,
        });
        ui.set_index_done(st.index.done as i32);
        ui.set_index_all(st.index.all as i32);
        ui.set_index_printed(st.index.printed as i32);
        drop(st);
        self.show_index_state();
        self.fill_tray();
        self.show_alike();
        // What is shown may be different now; but not all the time.
        if changed && !self.timers.found.running() {
            self.later(&self.timers.found, 1200, |app| {
                app.in_both(|app| {
                    let on = app.st.borrow().looking.is_on();
                    app.find(on);
                })
            });
        }
    }

    // ---------- the search ----------

    /// One from the command line (--search ... --open): in this folder, or everywhere.
    pub(super) fn search_wanted(self: &Rc<App>, search: &Search) {
        self.cancelled();
        if self.preview_is_open() {
            self.close_preview();
        }
        if self.is_sorting() {
            self.set_sorting(false);
        }
        if self.st.borrow().only_marked {
            self.set_only_marked(false);
        }
        if let Some(folder) = &search.folder {
            self.open_folder(folder, super::folders::Way::New);
        }
        {
            let looking = &mut self.st.borrow_mut().looking;
            *looking = Looking {
                text: search.text.clone(),
                everywhere: search.folder.is_none(),
                // (Without a text it is the folder with everything below.)
                below: looking.below || search.text.is_empty(),
                alike: None,
            };
        }
        self.look();
    }

    /// Typed into the field; a moment later it is looked for.
    pub(super) fn search_typed(self: &Rc<App>, text: &str) {
        let text = text.to_string();
        self.later(&self.timers.typing, 220, move |app| app.search_for(&text));
    }

    pub(super) fn search_for(self: &Rc<App>, text: &str) {
        self.timers.typing.stop();
        let same = {
            let mut st = self.st.borrow_mut();
            std::mem::replace(&mut st.looking.text, text.to_string()) == text
        };
        if !same {
            self.look();
        }
    }

    /// "here" (or everywhere), "below" (with the folders inside).
    pub(super) fn search_switch(self: &Rc<App>, what: &str) {
        {
            let looking = &mut self.st.borrow_mut().looking;
            match what {
                "below" => looking.below = !looking.below,
                _ => looking.everywhere = !looking.everywhere,
            }
        }
        self.look();
    }

    /// The search is another one, or it is over: then the folder is there again.
    pub(super) fn look(self: &Rc<App>) {
        self.open_page(None);
        let ui = self.ui();
        {
            let mut st = self.st.borrow_mut();
            // Answers to older questions are not wanted any more.
            st.rounds += 1;
            st.round.store(st.rounds, Ordering::Relaxed);
            st.names = Names::default();
        }
        self.show_looking();
        ui.invoke_to_start();
        self.read_again();
    }

    pub(super) fn show_looking(&self) {
        let (ui, st) = (self.ui(), self.st.borrow());
        ui.set_search_text(st.looking.text.as_str().into());
        ui.set_search_everywhere(st.looking.everywhere);
        ui.set_search_below(st.looking.below);
        ui.set_searching(st.looking.is_on());
        drop(st);
        self.show_alike();
    }

    /// Asks the index: for the pictures, and for the filters when they are to be seen.
    pub(super) fn find(&self, pictures: bool) {
        let alike = self.asked_alike();
        let st = self.st.borrow();
        let filters = st.settings.show_filters && !self.aside.get();
        if !pictures && !filters {
            return;
        }
        let folder = (!st.looking.everywhere).then(|| real(&st.folder));
        let search = Search { folder, text: st.looking.text.clone() };
        let round = st.round.load(Ordering::Relaxed);
        let unknown = search.folder.clone().filter(|_| pictures && alike.is_none() && !self.knows_all(&st));
        let ask = Ask { round, search, alike, pictures, filters };
        let _ = self.finder.send(Wish::Ask(ask));
        let begun = st.names.round == Some(round) && !st.names.again;
        let (text, exclude) = (st.looking.text.clone(), st.settings.exclude.clone());
        let (now, tell) = (st.round.clone(), self.tell.clone());
        drop(st);
        let Some(folder) = unknown.filter(|_| !begun) else { return };
        let walk = {
            let names = &mut self.st.borrow_mut().names;
            if names.round != Some(round) {
                *names = Names { round: Some(round), told: names.told, ..Names::default() };
            }
            names.again = false;
            names.walk = Arc::new(*names.walk + 1);
            Arc::downgrade(&names.walk)
        };
        std::thread::spawn(move || {
            let number = walk.upgrade().map_or(0, |walk| *walk);
            let go_on = || now.load(Ordering::Relaxed) == round && walk.strong_count() > 0;
            let tell = |named| tell.tell(News::Named { round, walk: number, named });
            names::look(&folder, &text, &exclude, go_on, tell);
        });
    }

    /// Files have come or gone: they are looked for once more.
    pub(super) fn names_again(&self) {
        let names = &mut self.st.borrow_mut().names;
        (names.old, names.again) = (true, true);
        for files in [&mut names.named.files, &mut names.named.similar] {
            files.retain(|file| file.path.exists());
        }
    }

    /// The index knows every file of this folder and below.
    fn knows_all(&self, st: &super::State) -> bool {
        self.is_watched(&st.folder, &st.settings) && st.index.phase != Phase::Looking
    }

    /// The names are looked for on the disk for this search.
    fn names_count(&self) -> bool {
        let st = self.st.borrow();
        st.names.round == Some(st.round.load(Ordering::Relaxed))
    }

    pub(super) fn named(self: &Rc<App>, walk: u64, named: Named) {
        if !self.names_count() {
            return;
        }
        let index = {
            let names = &mut self.st.borrow_mut().names;
            if *names.walk != walk || (names.old && !named.done) {
                return;
            }
            (names.named, names.old) = (named, false);
            names.index.clone()
        };
        // (Otherwise the index has not answered yet: then both come together.)
        if let Some(index) = index {
            self.show_found(Ok(index));
        }
    }

    /// Both together: what fits exactly, and only when there is nothing of that what is similar.
    fn joined(&self, index: Found) -> Found {
        let st = self.st.borrow();
        let named = &st.names.named;
        let exact = !named.files.is_empty() || !(index.similar || index.files.is_empty());
        if !exact && !named.done {
            return Found::default();
        }
        let mut all = if exact && index.similar { Found::default() } else { index };
        let known: std::collections::HashSet<PathBuf> =
            all.files.iter().map(|file| file.path.clone()).collect();
        let more = if exact { &named.files } else { &named.similar };
        all.files.extend(more.iter().filter(|file| !known.contains(&file.path)).cloned());
        all.similar = !exact;
        all
    }

    pub(super) fn found(self: &Rc<App>, found: Result<Found, String>) {
        if self.names_count() {
            if let Ok(found) = &found {
                self.st.borrow_mut().names.index = Some(found.clone());
            }
        }
        self.show_found(found);
    }

    fn show_found(self: &Rc<App>, found: Result<Found, String>) {
        if !self.st.borrow().looking.is_on() {
            return;
        }
        let found = if self.names_count() { found.map(|found| self.joined(found)) } else { found };
        let similar = found.as_ref().is_ok_and(|found| found.similar && !found.files.is_empty());
        let some = found.as_ref().is_ok_and(|found| !found.files.is_empty());
        if !self.aside.get() {
            // (The folder was not read at all: nothing else would stop the word about it.)
            self.timers.slow.stop();
        }
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let (files, pixels, message, alike) = match found {
            Ok(found) => {
                let message = if found.files.is_empty() { self.why_nothing() } else { "".into() };
                (found.files, found.pixels, message, found.alike)
            }
            Err(error) => {
                (vec![], Default::default(), tr.invoke_not_readable(error.into()), Default::default())
            }
        };
        self.st.borrow_mut().grid.alike = alike;
        self.take_files(files, vec![], message, &pixels);
        self.show_alike();
        self.select_wanted();
        self.preview_follows();
        if self.is_comparing() {
            self.show_compare();
        }
        self.tell_how(similar, some);
    }

    /// Once for a search: that these are only similar, or that only names were looked through.
    fn tell_how(&self, similar: bool, some: bool) {
        let only_names = self.names_count() && {
            let st = self.st.borrow();
            st.names.named.done && !self.is_watched(&st.folder, &st.settings) && !st.looking.text.is_empty()
        };
        if !some || !(similar || only_names) {
            return;
        }
        {
            let st = &mut *self.st.borrow_mut();
            // (Of names only once for a folder: it does not change while one is typing.)
            let known = if similar {
                std::mem::replace(&mut st.names.told, true)
            } else {
                st.only_names.replace(st.folder.clone()).as_ref() == Some(&st.folder)
            };
            if known {
                return;
            }
        }
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        self.toast(if similar { tr.invoke_only_similar() } else { tr.invoke_only_names() }, false);
    }

    /// Nothing was found: perhaps the folder is not in the index at all.
    fn why_nothing(&self) -> SharedString {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let st = self.st.borrow();
        match () {
            () if self.names_count() && !st.names.named.done => tr.invoke_looking_for_names(),
            () if !st.looking.everywhere && !self.is_watched(&st.folder, &st.settings) => {
                tr.invoke_not_in_index()
            }
            () if st.index.phase != Phase::Idle => tr.invoke_index_is_growing(),
            () if st.looking.alike.is_some() => tr.invoke_nothing_alike(),
            () => tr.invoke_nothing_found(),
        }
    }

    fn is_watched(&self, folder: &Path, settings: &Settings) -> bool {
        let folders: Vec<PathBuf> = watched(settings).iter().map(|folder| real(folder)).collect();
        settings.index && root_of(&real(folder), &folders).is_some()
    }

    /// Takes a folder into the index, or out of it.
    pub(super) fn watch_folder(self: &Rc<App>, folder: &Path, on: bool) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        {
            let mut st = self.st.borrow_mut();
            let mut folders = watched(&st.settings);
            // One that lies in the new one is part of it.
            folders.retain(|known| if on { !known.starts_with(folder) } else { known != folder });
            if on {
                folders.push(folder.to_path_buf());
                st.settings.index = true;
            }
            st.settings.watched = Some(folders);
        }
        self.save();
        self.plan_index();
        let name = dirs::name_of(folder).into();
        self.toast(if on { tr.invoke_watched_now(name) } else { tr.invoke_not_watched_now(name) }, false);
        self.show_watched(folder);
    }

    /// For the menu of a folder: 0 not in the index, 1 watched, 2 inside of a watched one.
    pub(super) fn watch_state(&self, folder: &Path) -> i32 {
        let st = self.st.borrow();
        let folders = watched(&st.settings);
        match () {
            () if !st.settings.index => 0,
            () if folders.iter().any(|known| known == folder) => 1,
            () => 2 * i32::from(self.is_watched(folder, &st.settings)),
        }
    }

    fn show_watched(&self, folder: &Path) {
        // (The grid may say that the folder is not in the index.)
        if self.st.borrow().looking.is_on() && self.st.borrow().folder.starts_with(folder) {
            self.find(true);
        }
    }

    // ---------- what the program does itself ----------

    /// A folder was read: the index need not do that again.
    pub(super) fn tell_index(&self, folder: &Path, files: &[Entry]) {
        // (Behind a link: it is known under its real name.)
        if self.st.borrow().settings.index && real(folder) == folder {
            let _ = self.orders.send(Order::Folder(folder.to_path_buf(), files.to_vec()));
        }
    }

    // ---------- the filters ----------

    pub(super) fn language(&self) -> Language {
        Language::of(&language(self.st.borrow().settings.language.as_deref()))
    }

    pub(super) fn show_filters(&self, on: bool) {
        self.st.borrow_mut().settings.show_filters = on;
        self.ui().set_show_filters(on);
        self.save();
        self.find(false);
    }

    pub(super) fn counted_filters(&self, counts: Vec<Count>) {
        let (ui, language) = (self.ui(), self.language());
        let tr = ui.global::<Tr>();
        let terms = query::parse(&self.st.borrow().looking.text);
        let mut rows = Vec::new();
        let mut field = None;
        // What is in the search, but on none of the pictures: it must be possible to take it out.
        let known = |term: &query::Term, field: Field| {
            let term = std::slice::from_ref(term);
            counts
                .iter()
                .any(|count| count.field == field && query::state(term, field, &count.value).is_some())
        };
        let lost: Vec<Count> = terms
            .iter()
            .filter_map(|term| Some((term, term.field?)))
            .filter(|(term, field)| !known(term, *field))
            .map(|(term, field)| Count { field, value: term.value.clone(), count: 0 })
            .collect();
        if terms.iter().any(|term| term.field.is_some()) {
            rows.push(FilterRow { kind: 2, name: tr.invoke_no_filters(), ..Default::default() });
        }
        for count in lost.iter().chain(&counts) {
            if field != Some(count.field) {
                field = Some(count.field);
                rows.push(FilterRow { name: tr.invoke_field(count.field as i32), ..Default::default() });
            }
            let name = match count.field {
                Field::Issue if count.value == words::NO_ISSUE.0 => tr.invoke_no_issue(),
                Field::Stars => "★".repeat(count.value.parse().unwrap_or(0)).into(),
                Field::Burst => tr.invoke_in_a_burst(),
                Field::Similar => tr.invoke_in_a_group(),
                Field::Described if count.value == "yes" => tr.invoke_described(),
                Field::Described => tr.invoke_not_described(),
                field => words::name(&count.value, query::codes_of(field), language).into(),
            };
            rows.push(FilterRow {
                kind: 1,
                name,
                field: count.field as i32,
                value: count.value.as_str().into(),
                // (What is not counted has no number: the list of what is in the search begins with it.)
                count: if count.count == 0 { -1 } else { count.count as i32 },
                state: match query::state(&terms, count.field, &count.value) {
                    None => 0,
                    Some(false) => 1,
                    Some(true) => 2,
                },
            });
        }
        super::update(&self.filter_rows, rows);
    }

    /// A click on a line of the filters; with Ctrl: without these, with Shift: a tag together with the others.
    pub(super) fn filter_clicked(self: &Rc<App>, row: i32, ctrl: bool, shift: bool) {
        let Some(row) = self.filter_rows.row_data(row.max(0) as usize) else { return };
        let text = self.st.borrow().looking.text.clone();
        let text = if row.kind == 2 {
            query::text_of(&query::without(&query::parse(&text), None))
        } else {
            let Some(field) = Field::ALL.into_iter().find(|field| *field as i32 == row.field) else { return };
            let click = match (ctrl, shift) {
                (true, _) => Click::Not,
                (_, true) => Click::Both,
                _ => Click::Add,
            };
            query::toggle(&text, field, &row.value, click, self.language())
        };
        self.search_for(&text);
    }

    // ---------- the settings of the index ----------

    /// What it does, how many percent it has, and whether it waits for the user or cannot go on.
    pub(super) fn index_words(&self, tr: &Tr) -> (String, i32, Run) {
        let st = self.st.borrow();
        let status = &st.index;
        // (First the data of all pictures, then what they look like.)
        let percent = ((status.done + status.printed) * 50).checked_div(status.all).unwrap_or(100);
        // (What was written last waits in a second file.)
        let file = index_file(&st.settings, &self.data);
        let sizes = [file.clone(), file.with_extension("db-wal")]
            .map(|f| std::fs::metadata(f).map_or(0, |m| m.len()));
        let size = sizes.iter().sum();
        let counted = tr.invoke_index_state(
            percent as i32,
            if status.done < status.all { status.done } else { status.printed } as i32,
            status.all as i32,
            crate::texts::size(size, st.comma).into(),
        );
        let doing: slint::SharedString = match status.phase {
            _ if !status.error.is_empty() => status.error.as_str().into(),
            Phase::Idle if !status.missing.is_empty() => {
                let missing: Vec<String> = status.missing.iter().map(|p| p.display().to_string()).collect();
                tr.invoke_index_missing(missing.join(", ").into())
            }
            Phase::Idle => tr.invoke_index_idle(),
            Phase::Looking => tr.invoke_index_looking(text_of(&status.folder)),
            Phase::Reading => tr.invoke_index_reading(text_of(&status.folder)),
            Phase::Printing => tr.invoke_index_printing(text_of(&status.folder)),
            Phase::Paused => tr.invoke_index_paused(),
            Phase::Waiting => tr.invoke_index_waiting(),
        };
        let run = match () {
            () if !status.error.is_empty() => Run::Stuck,
            () if status.phase == Phase::Paused => Run::Paused,
            () => Run::Goes,
        };
        (format!("{counted}\n{doing}"), percent as i32, run)
    }

    /// The buttons of the settings page.
    pub(super) fn index_act(self: &Rc<App>, what: &str) {
        match what {
            "pause" => {
                let paused = self.st.borrow().index.phase == Phase::Paused;
                let _ = self.orders.send(Order::Pause(!paused));
            }
            "rebuild" => {
                let _ = self.orders.send(Order::Rebuild);
            }
            "open" => {
                let file = index_file(&self.st.borrow().settings, &self.data);
                self.started(crate::start::open(&file), "");
            }
            "copy" => {
                let start = self.data.clone();
                work::choose(work::For::IndexCopy, start, self.tell.clone());
            }
            _ => eprintln!("exoimagebrowser: unknown action {what}"),
        }
    }

    /// A copy of the index into this folder, with the day in its name.
    pub(super) fn copy_index(self: &Rc<App>, folder: &Path) {
        let name = format!("exoimagebrowser-index-{}.db", chrono::Local::now().format("%Y-%m-%d-%H%M%S"));
        let to = folder.join(name);
        let (answer, answered) = channel();
        let _ = self.orders.send(Order::Copy(to.clone(), answer));
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            if let Ok(result) = answered.recv() {
                tell.tell(News::IndexCopied(to, result));
            }
        });
    }

    pub(super) fn index_copied(self: &Rc<App>, to: &Path, result: Result<(), String>) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        if let Err(error) = result {
            self.st.borrow_mut().index_goes = None;
            self.show_settings();
            return self.toast(tr.invoke_index_not_copied(error.into()), false);
        }
        let goes = self.st.borrow_mut().index_goes.take_if(|(_, new)| new == to);
        let Some((old, new)) = goes else {
            return self.toast(tr.invoke_index_copied(text_of(to)), false);
        };
        // It has a new place: from now on that one counts, the old one goes when nobody uses it any more.
        self.st.borrow_mut().settings.index_file = Some(new);
        self.save();
        self.plan_index();
        self.show_settings();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            for ending in ["", "-wal", "-shm"] {
                let mut name = old.clone().into_os_string();
                name.push(ending);
                let _ = std::fs::remove_file(PathBuf::from(name));
            }
        });
    }

    /// The index goes to another folder.
    pub(super) fn move_index(self: &Rc<App>, folder: &Path) {
        let old = index_file(&self.st.borrow().settings, &self.data);
        let new = folder.join("index.db");
        if old == new {
            return;
        }
        if new.exists() || !old.exists() {
            // There is one already (perhaps the same, from before): it is used.
            self.st.borrow_mut().settings.index_file = Some(new);
            self.save();
            self.plan_index();
            return self.show_settings();
        }
        let (answer, answered) = channel();
        self.st.borrow_mut().index_goes = Some((old, new.clone()));
        let _ = self.orders.send(Order::Copy(new.clone(), answer));
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            if let Ok(result) = answered.recv() {
                tell.tell(News::IndexCopied(new, result));
            }
        });
    }

    // ---------- what is written about a picture ----------

    pub(super) fn ask_about(&self, path: Option<PathBuf>) {
        if self.aside.get() || self.st.borrow().about == path {
            return;
        }
        let (describe, database) = {
            let settings = &self.st.borrow().settings;
            (describe_file(settings), settings.describe_show)
        };
        self.st.borrow_mut().about.clone_from(&path);
        // (What belongs to another picture must not stay there.)
        self.ui().set_about(Default::default());
        if let Some(path) = path {
            let _ = self.about.send(work::Asked { path, describe, database });
        }
    }

    pub(super) fn about_ready(&self, path: &Path, about: work::About) {
        if self.st.borrow().about.as_deref() != Some(path) {
            return;
        }
        let in_file = self.in_file_rows(&about.details.in_file, &about.written);
        let has_ai = about.seen.is_some();
        let can_ask =
            [crate::plugins::LOCAL_AI, crate::plugins::CLOUD_AI].into_iter().any(crate::plugins::is_on);
        let details = about.details;
        let (described, in_picture) = about.seen.unwrap_or_default();
        // What has a line in the part about the AI does not stand above it once more.
        let unless = |ai: &str, own: String| if fold_same(ai, &own) { String::new() } else { own };
        // (In the picture the tags of the model stand twice: with "AI/" before them, and alone.)
        let is_own = |tag: &&String| !tag.starts_with("AI/") && !crate::seen::says(&described, tag);
        let mut known = Vec::new();
        let mut tags = Vec::new();
        for tag in details.tags.iter().filter(is_own) {
            if !known.contains(&words::fold(tag)) {
                known.push(words::fold(tag));
                tags.push(self.found_by(Field::Tag, tag));
            }
        }
        let ai = if has_ai { self.ai_lines(&described) } else { Vec::new() };
        let ui = self.ui();
        let smaller = about.mark.map(|mark| {
            let percent = 100 - (mark.new * 100).checked_div(mark.old).unwrap_or(100).min(100);
            ui.global::<Tr>().invoke_smaller(percent as i32, mark.quality.map_or(0, i32::from))
        });
        let place = details.gps.map(|(lat, lon)| format!("{lat:.5}, {lon:.5}")).unwrap_or_default();
        self.ui().set_about(super::About {
            title: unless(&described.title, details.title).into(),
            description: unless(&described.description, details.description).into(),
            tags: super::model(tags),
            taken: details.taken.unwrap_or(described.taken).replacen(':', "-", 2).into(),
            camera: details.camera.unwrap_or_default().into(),
            place: if described.place.is_empty() { place } else { String::new() }.into(),
            ai_state: match (has_ai, about.describable && (about.has_database || can_ask)) {
                (true, _) => 1,
                (false, true) => 2,
                _ => 0,
            },
            ai_ask: about.describable && can_ask,
            ai_title: described.title.into(),
            ai_description: described.description.into(),
            ai_language: described.language2.into(),
            ai_description2: described.description2.into(),
            ai: super::model(ai),
            ai_from: match (has_ai && !in_picture, about.own_database) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            },
            stars: i32::from(details.rating),
            smaller: smaller.unwrap_or_default(),
            length: details.seconds.map(crate::video::length_text).unwrap_or_default().into(),
            is_read: true,
            in_file: super::model(in_file),
        });
    }

    /// A small word of the sidebar; a click on it looks for all pictures that have the same. `value` may be a code.
    fn found_by(&self, field: Field, value: &str) -> super::AiWord {
        let language = self.language();
        super::AiWord {
            text: words::name(value, query::codes_of(field), language).into(),
            query: query::toggle("", field, value, Click::Add, language).into(),
        }
    }

    /// What the model wrote besides title and description: only what there is, in the order of photo-browser.
    fn ai_lines(&self, said: &crate::index::Described) -> Vec<super::AiLine> {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let field = |field: Field| tr.invoke_field(field as i32);
        let all = |field: Field, values: &[String]| -> Vec<super::AiWord> {
            values.iter().map(|value| self.found_by(field, value)).collect()
        };
        let only = |text: SharedString| super::AiWord { text, query: Default::default() };
        let one = |field: Field, value: &str| (!value.is_empty()).then(|| self.found_by(field, value));
        let mut lines = Vec::new();
        let mut add = |name: SharedString, wide: bool, words: Vec<super::AiWord>| {
            if !words.is_empty() {
                lines.push(super::AiLine { name, wide, words: super::model(words), ..Default::default() });
            }
        };
        add(field(Field::Tag), true, all(Field::Tag, &said.tags));
        let second = format!("{} ({})", field(Field::Tag), said.language2);
        add(second.into(), true, all(Field::Tag, &said.tags2));
        add(field(Field::Category), true, all(Field::Category, &said.categories));
        add(field(Field::Kind), false, one(Field::Kind, &said.kind).into_iter().collect());
        add(field(Field::People), false, one(Field::People, &said.people).into_iter().collect());
        let mut quality: Vec<_> = one(Field::Quality, &said.quality).into_iter().collect();
        quality.extend(all(Field::Issue, &said.issues));
        add(field(Field::Quality), false, quality);
        let mut places = all(Field::Place, &said.places);
        if said.place_guessed && !places.is_empty() {
            places.push(only(tr.invoke_ai_word(3)));
        }
        add(field(Field::Place), false, places);
        let warned = said.sensitive.iter().map(|code| words::name(code, words::SENSITIVE, self.language()));
        add(tr.invoke_ai_word(4), false, warned.map(|name| only(name.into())).collect());
        for (word, field, member) in [(0, Field::Burst, said.burst), (1, Field::Similar, said.similar)] {
            let Some(member) = member else { continue };
            let mut link = self.found_by(field, &member.group.to_string());
            link.text = format!("#{}", member.group).into();
            let mut words = vec![link];
            if member.number > 0 {
                words.push(only(tr.invoke_picture_number(member.number as i32)));
            }
            if member.best {
                words.push(only(format!("★ {}", tr.invoke_ai_word(2)).into()));
            }
            add(tr.invoke_ai_word(word), false, words);
        }
        if !said.text.is_empty() {
            let (name, text) = (field(Field::Text), said.text.as_str().into());
            lines.push(super::AiLine { name, text, ..Default::default() });
        }
        lines
    }

    /// What really stands in the file, line by line: only what there is.
    fn in_file_rows(
        &self,
        file: &crate::index::details::InFile,
        more: &crate::fields::Written,
    ) -> Vec<super::FileRow> {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let mut rows: Vec<super::FileRow> = Vec::new();
        let mut add = |name: String, value: &str| {
            if !value.trim().is_empty() {
                let value = value.trim().into();
                rows.push(super::FileRow { name: name.into(), value, place: Default::default() });
            }
        };
        let word = |which: i32| tr.invoke_file_word(which).to_string();
        for (which, text, others) in
            [(0, &file.title, &more.titles), (1, &file.description, &more.descriptions)]
        {
            add(word(which), text);
            for (language, other) in others.iter().filter(|(_, other)| other != text) {
                add(format!("{} ({language})", word(which)), other);
            }
        }
        add(word(2), &file.comment);
        let mut tags: Vec<&str> =
            file.tags.iter().map(|tag| tag.strip_prefix("AI/").unwrap_or(tag)).collect();
        tags.dedup();
        add(word(3), &tags.join(", "));
        add(word(14), &more.kde_tags);
        add(word(15), &more.kde_comment);
        add("Video".into(), &file.video);
        let place = [more.place.as_str(), file.position.as_str()];
        add(word(4), &place.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n"));
        add(word(5), &file.lens);
        add(word(6), &file.exposure);
        let flash = file.flash.map(|fired| word(if fired { 12 } else { 13 }));
        add(word(7), &flash.unwrap_or_default());
        add(word(8), &if file.turned == 0 { String::new() } else { format!("{}°", file.turned) });
        add(word(9), &file.artist);
        add(word(10), &file.copyright);
        add(word(11), &file.software);
        // (With it the line gets its ways to a map.)
        if let Some((lat, lon)) = file.place {
            if let Some(row) = rows.iter_mut().find(|row| row.name == word(4).as_str()) {
                row.place = format!("{lat:.6},{lon:.6}").into();
            }
        }
        rows
    }

    /// Shows a place on a map in the browser of the user: 0 OpenStreetMap, 1 Google Maps. (Only a click does that: the page gets to know the place.)
    pub(super) fn place_on_map(&self, place: &str, which: i32) {
        let parts: Option<Vec<f64>> = place.split(',').map(|part| part.parse().ok()).collect();
        let Some([lat, lon]) = parts.as_deref() else { return };
        let address = if which == 0 {
            format!("https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=16/{lat:.6}/{lon:.6}")
        } else {
            format!("https://www.google.com/maps?q={lat:.6},{lon:.6}")
        };
        self.started(crate::start::open(Path::new(&address)), "");
    }

    /// A small word of the sidebar: all pictures that have it.
    pub(super) fn word_clicked(self: &Rc<App>, query: &str) {
        self.st.borrow_mut().looking.everywhere = true;
        self.search_for(query);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_photo_describe_keeps_its_data() {
        let of = |config: &str| {
            moved_data(config, Path::new("/home/me")).map(|folder| folder.to_string_lossy().into_owned())
        };
        assert_eq!(of("PHOTO_MODEL=x\n# PHOTO_DATA_DIR=/no\n"), None);
        assert_eq!(
            of("PHOTO_DATA_DIR=/a\nexport PHOTO_DATA_DIR=\"$HOME/my data\" # here").unwrap(),
            "/home/me/my data"
        );
        assert_eq!(of("  PHOTO_DATA_DIR=~/pd").unwrap(), "/home/me/pd");
        assert_eq!(of("PHOTO_DATA_DIR=\"$OTHER/pd\""), None);
    }
}
