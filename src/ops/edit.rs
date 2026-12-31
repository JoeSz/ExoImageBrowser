// Writes what people say about pictures: into the files, and into the database of photo-describe. The old values are
// remembered, so that it can be taken back.

use super::journal::{Back, Entry, What};
use super::run::{Outcome, Progress, Reason, Skipped};
use crate::describe::{self, Went};
use crate::notes::{all_tags, ForMany, Values};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// These values, whatever was there.
    One(Values),
    Many(ForMany),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub files: Vec<PathBuf>,
    pub change: Change,
    pub into_file: bool,
    pub into_database: bool,
}

pub fn edit(edit: &Edit, usual: Option<&Path>, stop: &AtomicBool, mut news: impl FnMut(Progress)) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    for (n, path) in edit.files.iter().enumerate() {
        news(Progress { done: n, all: edit.files.len() });
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        let mut fail =
            |text: String| out.skipped.push(Skipped { path: path.clone(), reason: Reason::Failed(text) });
        // (Notes beside it or in a database could be read by everybody: they only go into the picture, which is encrypted again.)
        let sealed = crate::sealed::is_sealed(path);
        if sealed && (!edit.into_file || crate::sealed::held(path).is_none()) {
            let why = if edit.into_file { crate::sealed::LOCKED } else { crate::sealed::ONLY_INSIDE };
            fail(why.into());
            continue;
        }
        let mut back = (Values::default(), None);
        let mut written = false;
        if edit.into_file {
            let mut now = Values::of_file(path);
            let wanted = match &edit.change {
                Change::One(values) => values.clone(),
                Change::Many(change) => change.of(&now),
            };
            if wanted.fields.is_some() {
                now = Values::of_file_for(path, &wanted);
            }
            let wanted = wanted.other_than(&now);
            if !wanted.is_empty() {
                match wanted.write(path) {
                    Ok(()) => (written, back.0) = (true, now.only(&wanted)),
                    Err(error) => {
                        fail(error);
                        // (Part of it may have been written.)
                        let left = now.only(&wanted).other_than(&Values::of_file_for(path, &wanted));
                        if left.is_empty() {
                            continue;
                        }
                        (written, back.0) = (true, left);
                    }
                }
            }
        }
        let file = describe::file_for(path, usual).filter(|_| edit.into_database && !sealed);
        let row = file.and_then(|file| Some((describe::read(&file, path)?, file)));
        match row {
            Some((old, file)) => {
                let known = describe::values(&old);
                let wanted = match &edit.change {
                    Change::One(values) => values.clone(),
                    Change::Many(change) => {
                        // (Its day may only be known from the file.)
                        let mut now = known.clone();
                        if now.taken.as_deref() == Some("") {
                            now.taken = None;
                        }
                        change.of(&now)
                    }
                };
                let new = describe::edited(&old, &wanted, edit.into_file);
                if new != old {
                    match describe::write(&file, path, &new) {
                        Ok(went) => {
                            out.waiting |= went == Went::Waiting;
                            back.1 = Some((file, old));
                            written = true;
                        }
                        Err(error) => fail(error.to_string()),
                    }
                }
            }
            None if !edit.into_file => {
                fail("photo-describe has not described this picture yet".into());
            }
            None => {}
        }
        if written {
            out.done += 1;
            undo.push(Back::Edit { path: path.clone(), file: Box::new(back.0), database: back.1 });
        }
    }
    news(Progress { done: edit.files.len(), all: edit.files.len() });
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Edit, out.done, None, undo));
    out
}

/// What the window shows of a picture: from the database if there is something, otherwise from the file. The tags of both.
pub fn known(path: &Path, usual: Option<&Path>) -> (Values, Option<Values>) {
    let file = Values::of_file(path);
    let database = describe::file_for(path, usual)
        .and_then(|db| describe::read(&db, path))
        .map(|row| describe::values(&row));
    (file, database)
}

/// Both in one.
pub fn joined(file: &Values, database: Option<&Values>) -> Values {
    let Some(database) = database else { return file.clone() };
    let first = |a: &Option<String>, b: &Option<String>| {
        a.clone().filter(|text| !text.is_empty()).or_else(|| b.clone())
    };
    let tags = |values: &Values| values.tags.clone().unwrap_or_default();
    Values {
        title: first(&database.title, &file.title),
        description: first(&database.description, &file.description),
        // (Those of the file first: they know their levels.)
        tags: Some(all_tags(&tags(file), &tags(database))),
        taken: first(&database.taken, &file.taken),
        place: first(&database.place, &file.place),
        ..file.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::describe::tests::{ask, database};
    use crate::ops::testing::{FolderBin, Temp};
    use crate::ops::Journal;

    #[test]
    fn into_both_and_back() {
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let files = ["a.jpg", "b.jpg"].map(|name| dir.file(name, &photo)).to_vec();
        let db = database(&dir.path("pd"), &files[0]);
        let mut journal = Journal::open(&dir.path("undo.json"));
        let before: Vec<Values> = files.iter().map(|file| Values::of_file(file)).collect();
        let row = describe::read(&db, &files[0]).unwrap();
        let go = |change: Change, into_file: bool, into_database: bool| {
            let job = Edit { files: files.clone(), change, into_file, into_database };
            edit(&job, Some(&db), &AtomicBool::new(false), |_| {})
        };
        let many = ForMany {
            add: vec!["nyaralás".into()],
            remove: vec!["futás".into()],
            rating: Some(5),
            ..ForMany::default()
        };
        let done = go(Change::Many(many.clone()), true, true);
        assert_eq!((done.done, done.skipped.len()), (2, 0));
        journal.push(done.entry.unwrap()).unwrap();
        for file in &files {
            let now = Values::of_file(file);
            assert_eq!((now.rating, now.tags.unwrap().contains(&"nyaralás".to_string())), (Some(5), true));
        }
        assert_eq!(ask(&db, "SELECT own_kw FROM photos"), "Siófok;nyaralás");
        assert_eq!(ask(&db, "SELECT tags FROM photos"), "kutya;2024;július;nyár");
        // The same once more: nothing to do.
        assert!(go(Change::Many(many), true, true).entry.is_none());
        // The window fills its fields from both; saved into the file it is there, too.
        let (file, described) = known(&files[0], Some(&db));
        let both = joined(&file, described.as_ref());
        assert_eq!(both.title.as_deref(), Some("Vizsla"));
        assert!(both.tags.as_ref().unwrap().contains(&"AI/kutya".to_string()));
        let done = edit(
            &Edit {
                files: files[..1].to_vec(),
                change: Change::One(both),
                into_file: true,
                into_database: false,
            },
            Some(&db),
            &AtomicBool::new(false),
            |_| {},
        );
        journal.push(done.entry.unwrap()).unwrap();
        assert_eq!(Values::of_file(&files[0]).title.as_deref(), Some("Vizsla"));
        // Only into the database: the second one is not in it.
        let title = Values { title: Some("Más".into()), ..Values::default() };
        let done = go(Change::One(title), false, true);
        assert_eq!((done.done, done.skipped.len()), (1, 1));
        journal.push(done.entry.unwrap()).unwrap();
        assert_eq!(Values::of_file(&files[0]).title.as_deref(), Some("Vizsla"));
        // Back, also after a restart.
        let mut journal = Journal::open(&dir.path("undo.json"));
        let bin = FolderBin(Temp::new());
        for _ in 0..3 {
            assert_eq!(journal.undo(&bin).unwrap().left, []);
        }
        let after: Vec<Values> = files.iter().map(|file| Values::of_file(file)).collect();
        assert_eq!(after, before);
        assert_eq!(describe::read(&db, &files[0]).unwrap(), row);
    }
}
