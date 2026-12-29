// The window for what is written about pictures: fills the fields, says what would change, and sends it to the worker.

use super::work::{self, Job};
use super::{App, NotesForm, SharedString, Tr};
use crate::dirs::name_of;
use crate::notes::{self, ForMany, Values};
use crate::ops::edit::{joined, known};
use crate::ops::{Change, Edit};
use crate::{describe, index::words::fold};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;

/// What is being edited.
pub struct Editing {
    files: Vec<PathBuf>,
    /// Of a single picture: what its file says, and what photo-describe says.
    file: Values,
    database: Option<Values>,
}

/// The names of the fields in Tr::field.
const TITLE: i32 = 0;
const DESCRIPTION: i32 = 1;
const TAGS: i32 = 2;
const DAY: i32 = 3;
const PLACE: i32 = 4;
const AUTHOR: i32 = 5;
const COPYRIGHT: i32 = 6;
const STARS: i32 = 7;
const FILE_DATE: i32 = 8;

fn stars(rating: u8) -> String {
    if rating == 0 {
        "–".into()
    } else {
        "★".repeat(rating.into())
    }
}

/// The fields with their texts, as they are shown.
fn texts(values: &Values) -> [(i32, Option<String>); 8] {
    [
        (TITLE, values.title.clone()),
        (DESCRIPTION, values.description.clone()),
        (TAGS, values.tags.as_ref().map(|tags| notes::tags_text(tags))),
        (DAY, values.taken.clone()),
        (PLACE, values.place.clone()),
        (AUTHOR, values.artist.clone()),
        (COPYRIGHT, values.copyright.clone()),
        (STARS, values.rating.map(stars)),
    ]
}

fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(60) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None if line.is_empty() => "–".into(),
        None => line,
    }
}

impl App {
    /// For the worker: where the database is, or that it is not to be written.
    pub(super) fn plan_describe(&self) {
        let st = self.st.borrow();
        let usual = super::search::describe_file(&st.settings);
        *self.describe.lock().expect("describe") = st.settings.describe_write.then_some(usual);
    }

    fn has_database(&self, files: &[PathBuf]) -> bool {
        let usual = self.describe.lock().expect("describe").clone();
        let Some(usual) = usual else { return false };
        files.iter().take(1).any(|file| describe::file_for(file, usual.as_deref()).is_some())
    }

    /// The selected pictures, or the current one.
    pub(super) fn open_notes(self: &Rc<App>) {
        let some = !self.targets().is_empty();
        let files = self.plain_targets();
        if some && files.is_empty() {
            return;
        }
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let mut editing = Editing { files, file: Values::default(), database: None };
        let one = match editing.files.as_slice() {
            [] => return self.toast(tr.invoke_nothing_chosen(), false),
            [one] => Some(one.clone()),
            _ => None,
        };
        let database = self.has_database(&editing.files);
        if let Some(path) = one {
            let usual = super::search::describe_file(&self.st.borrow().settings);
            let (file, known) = known(&path, usual.as_deref());
            editing.database = known.filter(|_| database);
            editing.file = file;
            ui.set_notes_title(name_of(&path).into());
            ui.set_notes_form(form(&joined(&editing.file, editing.database.as_ref())));
        } else {
            ui.set_notes_title(tr.invoke_pictures(editing.files.len() as i32));
            ui.set_notes_form(NotesForm::default());
            work::common_tags(editing.files.clone(), self.tell.clone());
        }
        // (Only where it is there can something go into it.)
        ui.set_notes_database(if editing.files.len() == 1 { editing.database.is_some() } else { database });
        ui.set_notes_common("".into());
        ui.set_notes_count(editing.files.len() as i32);
        self.st.borrow_mut().editing = Some(editing);
        self.notes_edited();
        ui.set_notes_open(true);
    }

    pub(super) fn close_notes(&self) {
        self.st.borrow_mut().editing = None;
        self.ui().set_notes_open(false);
    }

    pub(super) fn common_tags_ready(&self, tags: &[String]) {
        self.ui().set_notes_common(tags.join(", ").into());
    }

    /// The fields as the file has them.
    pub(super) fn notes_from_file(&self) {
        let file = self.st.borrow().editing.as_ref().map(|editing| editing.file.clone());
        if let Some(file) = file {
            self.ui().set_notes_form(form(&file));
        }
    }

    /// What the fields say now; or why they make no sense.
    fn notes_typed(&self) -> Result<Change, SharedString> {
        let ui = self.ui();
        let (form, tr) = (ui.get_notes_form(), ui.global::<Tr>());
        let st = self.st.borrow();
        let Some(editing) = &st.editing else { return Err("".into()) };
        let place = || notes::spot(&form.place).ok_or_else(|| tr.invoke_no_place(form.place.clone()));
        let line = |text: &SharedString| text.trim().to_string();
        if editing.files.len() == 1 {
            let taken = notes::day(&form.taken).ok_or_else(|| tr.invoke_no_day(form.taken.clone()))?;
            let before = joined(&editing.file, editing.database.as_ref());
            let day = ForMany { file_time: form.file_time, ..ForMany::default() };
            let modified = day.of(&Values { taken: Some(taken.clone()), ..Values::default() }).modified;
            return Ok(Change::One(Values {
                title: Some(line(&form.title)),
                description: Some(line(&form.description)),
                tags: Some(notes::typed_tags(&form.tags, &before.tags.unwrap_or_default())),
                taken: Some(taken),
                place: Some(place()?),
                artist: Some(line(&form.artist)),
                copyright: Some(line(&form.copyright)),
                rating: Some(form.rating.clamp(0, 5) as u8),
                modified,
                fields: None,
            }));
        }
        let number = |text: &SharedString| match text.trim() {
            "" => Ok(0),
            typed => typed
                .parse::<i64>()
                .ok()
                .filter(|n| n.abs() < 100_000)
                .ok_or_else(|| tr.invoke_no_number(typed.into())),
        };
        let minutes = number(&form.days)? * 1440 + number(&form.hours)? * 60 + number(&form.minutes)?;
        Ok(Change::Many(ForMany {
            add: notes::typed_tags(&form.add, &[]),
            remove: notes::typed_tags(&form.remove, &[]),
            minutes,
            place: form.set_place.then(place).transpose()?,
            artist: form.set_artist.then(|| line(&form.artist)),
            copyright: form.set_copyright.then(|| line(&form.copyright)),
            rating: form.set_rating.then(|| form.rating.clamp(0, 5) as u8),
            file_time: form.file_time,
        }))
    }

    /// Something was typed: says what would change.
    pub(super) fn notes_edited(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let change = match self.notes_typed() {
            Ok(change) => change,
            Err(problem) => return ui.set_notes_problem(problem),
        };
        ui.set_notes_problem("".into());
        let st = self.st.borrow();
        let Some(editing) = &st.editing else { return };
        let mut lines: Vec<String> = Vec::new();
        let mut differs = false;
        match &change {
            Change::One(values) => {
                let before = joined(&editing.file, editing.database.as_ref());
                let (new, shown) = (texts(values), texts(&before));
                let not_there = |of: &Values| -> Vec<String> {
                    let there = texts(of);
                    let missing =
                        new.iter().zip(&there).zip(&shown).filter(|(((_, new), (_, there)), (_, before))| {
                            // (Only what was not typed now, and is known to be another one.)
                            new == before && there.is_some() && !same(new, there)
                        });
                    missing.map(|(((field, _), _), _)| tr.invoke_field_name(*field).to_string()).collect()
                };
                for ((field, new), (_, old)) in new.iter().zip(&shown) {
                    if new != old {
                        let (old, new) = (old.as_deref().unwrap_or(""), new.as_deref().unwrap_or(""));
                        lines.push(format!(
                            "{}: {} → {}",
                            tr.invoke_field_name(*field),
                            short(old),
                            short(new)
                        ));
                    }
                }
                if values.modified.is_some() && values.modified != editing.file.modified {
                    lines.push(tr.invoke_field_name(FILE_DATE).into());
                }
                if let Some(database) = &editing.database {
                    let (file, base) = (not_there(&editing.file), not_there(database));
                    differs = file.iter().any(|_| true) && !editing.file.other_than(&before).is_empty();
                    if !file.is_empty() {
                        lines.push(tr.invoke_into_picture_too(file.join(", ").into()).into());
                    }
                    if !base.is_empty() {
                        lines.push(tr.invoke_into_database_too(base.join(", ").into()).into());
                    }
                }
            }
            Change::Many(many) => {
                let name = |field: i32| tr.invoke_field_name(field).to_string();
                let tags = many.add.iter().map(|tag| format!("+{tag}"));
                let tags: Vec<String> = tags.chain(many.remove.iter().map(|tag| format!("−{tag}"))).collect();
                if !tags.is_empty() {
                    lines.push(format!("{}: {}", name(TAGS), tags.join(", ")));
                }
                if many.minutes != 0 {
                    let (sign, all) = (if many.minutes < 0 { "−" } else { "+" }, many.minutes.abs());
                    let time = format!("{sign}{}:{:02}", all / 60, all % 60);
                    lines.push(format!("{}: {time}", name(DAY)));
                }
                for (field, value) in [
                    (PLACE, many.place.clone()),
                    (AUTHOR, many.artist.clone()),
                    (COPYRIGHT, many.copyright.clone()),
                    (STARS, many.rating.map(stars)),
                ] {
                    lines.extend(value.map(|value| format!("{}: {}", name(field), short(&value))));
                }
                if many.file_time {
                    lines.push(name(FILE_DATE));
                }
            }
        }
        ui.set_notes_differs(differs);
        ui.set_notes_changes(if lines.is_empty() {
            tr.invoke_nothing_changes()
        } else {
            lines.join("\n").into()
        });
    }

    /// `target`: 0 everywhere, 1 only into the database, 2 only into the picture.
    pub(super) fn save_notes(&self, target: i32) {
        let Ok(change) = self.notes_typed() else { return self.notes_edited() };
        let files =
            self.st.borrow().editing.as_ref().map(|editing| editing.files.clone()).unwrap_or_default();
        self.close_notes();
        if matches!(&change, Change::Many(many) if many.is_empty()) {
            return;
        }
        let edit = Edit { files, change, into_file: target != 1, into_database: target != 2 };
        let _ = self.worker.jobs.send(Job::Edit(Box::new(edit)));
    }

    /// The stars of the sidebar and of the menu: at once, for all that are selected.
    pub(super) fn rate(&self, stars: u8) {
        let some = !self.targets().is_empty();
        let files = self.plain_targets();
        if some && files.is_empty() {
            return;
        }
        if files.is_empty() {
            return self.toast(self.ui().global::<Tr>().invoke_nothing_chosen(), false);
        }
        let change = Change::Many(ForMany { rating: Some(stars), ..ForMany::default() });
        let _ = self.worker.jobs.send(Job::Edit(Box::new(Edit {
            files,
            change,
            into_file: true,
            into_database: false,
        })));
    }
}

/// Tags in another order are the same.
fn same(a: &Option<String>, b: &Option<String>) -> bool {
    let parts = |text: &Option<String>| {
        let text = fold(text.as_deref().unwrap_or(""));
        let mut parts: Vec<String> =
            text.split(',').map(|part| part.rsplit('/').next().unwrap_or("").trim().to_string()).collect();
        parts.sort();
        parts
    };
    a == b || parts(a) == parts(b)
}

fn form(values: &Values) -> NotesForm {
    let text = |value: &Option<String>| SharedString::from(value.as_deref().unwrap_or(""));
    NotesForm {
        title: text(&values.title),
        description: text(&values.description),
        tags: notes::tags_text(values.tags.as_deref().unwrap_or(&[])).into(),
        taken: text(&values.taken),
        place: text(&values.place),
        artist: text(&values.artist),
        copyright: text(&values.copyright),
        rating: i32::from(values.rating.unwrap_or(0)),
        ..NotesForm::default()
    }
}
