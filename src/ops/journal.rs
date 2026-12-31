// What was done, so that it can be undone, also after a restart: the last 50, in one small file.

use super::bin::{Bin, BinError, Token};
use super::run::{move_back, Reason, Skipped};
use crate::describe::{self, Row};
use crate::notes::Values;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const KEPT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Copy,
    Move,
    Rename,
    Bin,
    Edit,
    /// Extra data taken out.
    Clean,
    /// Made smaller.
    Shrink,
}

/// One step back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Back {
    Move {
        now: PathBuf,
        was: PathBuf,
    },
    /// A copy goes into the bin, unless it has been changed since.
    Copy {
        path: PathBuf,
        size: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<PathBuf>,
    },
    FromBin(Token),
    /// The file has other contents now; the original is in the bin.
    Replaced {
        path: PathBuf,
        size: u64,
        original: Token,
    },
    /// A folder was made; it goes when it is empty.
    Made(PathBuf),
    /// What was written about the picture before, in the file and in the database of photo-describe.
    Edit {
        path: PathBuf,
        file: Box<Values>,
        database: Option<(PathBuf, Row)>,
    },
}

impl Back {
    /// The folders something changes in when this step is taken back.
    pub fn folders(&self) -> Vec<PathBuf> {
        let files = match self {
            Back::Move { now, was } => vec![now, was],
            Back::Copy { path, .. }
            | Back::Made(path)
            | Back::Edit { path, .. }
            | Back::Replaced { path, .. } => vec![path],
            Back::FromBin(token) => vec![&token.original],
        };
        files.into_iter().filter_map(|f| f.parent()).map(Path::to_path_buf).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Seconds since 1970.
    pub at: i64,
    pub what: What,
    pub count: usize,
    pub dest: Option<PathBuf>,
    pub steps: Vec<Back>,
}

impl Entry {
    pub fn new(what: What, count: usize, dest: Option<&Path>, steps: Vec<Back>) -> Entry {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Entry { at: now.as_secs() as i64, what, count, dest: dest.map(Path::to_path_buf), steps }
    }
}

#[derive(Debug)]
pub struct UndoOutcome {
    pub entry: Entry,
    /// What could not be brought back, and why.
    pub left: Vec<Skipped>,
}

#[derive(Debug)]
pub struct Journal {
    file: PathBuf,
    entries: Vec<Entry>,
}

impl Journal {
    /// A file that is missing or damaged is an empty journal: the program starts anyway.
    pub fn open(file: &Path) -> Journal {
        let entries =
            fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
        Journal { file: file.to_path_buf(), entries }
    }

    /// Oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn last(&self) -> Option<&Entry> {
        self.entries.last()
    }

    pub fn push(&mut self, entry: Entry) -> io::Result<()> {
        self.entries.push(entry);
        let too_many = self.entries.len().saturating_sub(KEPT);
        self.entries.drain(..too_many);
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = self.file.with_extension("part");
        // (What was written in an encrypted picture is nobody's business: that can only be taken back until the program ends.)
        let is_secret =
            |step: &Back| matches!(step, Back::Edit { path, .. } if crate::sealed::is_sealed(path));
        let mut kept = self.entries.clone();
        kept.retain(|entry| entry.steps.is_empty() || !entry.steps.iter().all(is_secret));
        for entry in kept.iter_mut().filter(|entry| entry.steps.iter().any(is_secret)) {
            entry.steps.retain(|step| !is_secret(step));
            entry.count = entry.steps.len();
        }
        fs::write(&part, serde_json::to_vec(&kept)?)?;
        fs::rename(part, &self.file)
    }

    /// The originals of the last step go out of the bin for good, and it cannot be taken back any more.
    pub fn purge_last(&mut self, bin: &dyn Bin) -> Result<usize, BinError> {
        let Some(entry) = self.entries.last().filter(|entry| entry.what == What::Shrink) else {
            return Ok(0);
        };
        let originals: Vec<Token> = entry
            .steps
            .iter()
            .filter_map(|step| match step {
                Back::Replaced { original, .. } => Some(original.clone()),
                _ => None,
            })
            .collect();
        let count = bin.purge(&originals)?;
        self.entries.pop();
        let _ = self.save();
        Ok(count)
    }

    /// Takes the last one back. Never overwrites anything: what cannot go back stays where it is and is told.
    pub fn undo(&mut self, bin: &dyn Bin) -> Option<UndoOutcome> {
        let entry = self.entries.pop()?;
        let mut left = Vec::new();
        // Backwards: what came last goes first, so that a place is free for what was there before.
        for step in entry.steps.iter().rev() {
            if let Err(skipped) = back(step, bin) {
                left.push(skipped);
            }
        }
        // (If the file cannot be written, the undo has happened all the same.)
        let _ = self.save();
        Some(UndoOutcome { entry, left })
    }
}

fn back(step: &Back, bin: &dyn Bin) -> Result<(), Skipped> {
    let failed =
        |path: &Path, text: String| Skipped { path: path.to_path_buf(), reason: Reason::Failed(text) };
    match step {
        Back::Move { now, was } => {
            if let Some(folder) = was.parent() {
                let _ = fs::create_dir_all(folder);
            }
            move_back(now, was).map_err(|reason| Skipped { path: now.clone(), reason })
        }
        Back::Replaced { path, size, original } => {
            match fs::metadata(path) {
                Ok(meta) if meta.len() != *size => return Err(failed(path, "changed since".into())),
                Ok(_) => {
                    // (First to a place beside it: without the original the new one stays.)
                    let aside = path.with_extension("exoimagebrowser-aside");
                    fs::rename(path, &aside).map_err(|error| failed(path, error.to_string()))?;
                    if let Err(error) = bin.restore(original) {
                        let _ = fs::rename(&aside, path);
                        return Err(failed(path, error.to_string()));
                    }
                    let _ = fs::remove_file(aside);
                }
                Err(_) => bin.restore(original).map_err(|error| failed(path, error.to_string()))?,
            }
            Ok(())
        }
        Back::Made(folder) => {
            // (Something else may be in it by now.)
            let _ = fs::remove_dir(folder);
            Ok(())
        }
        Back::Edit { path, file, database } => {
            if !file.is_empty() {
                file.write(path).map_err(|text| failed(path, text))?;
            }
            if let Some((place, row)) = database {
                describe::write(place, path, row).map_err(|error| failed(path, error.to_string()))?;
            }
            Ok(())
        }
        Back::Copy { path, size, .. } => match fs::metadata(path) {
            // Gone already: that is what was wanted.
            Err(_) => Ok(()),
            Ok(meta) if meta.len() != *size => Err(failed(path, "changed since".into())),
            Ok(_) => bin.put(path).map(|_| ()).map_err(|error| failed(path, error.to_string())),
        },
        Back::FromBin(token) => {
            if fs::symlink_metadata(&token.original).is_ok() {
                return Err(failed(
                    &token.original,
                    io::Error::from(io::ErrorKind::AlreadyExists).to_string(),
                ));
            }
            bin.restore(token).map_err(|error: BinError| failed(&token.original, error.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::run::{rename, run, to_bin, Answer, Mode};
    use crate::ops::testing::{FolderBin, Temp};
    use std::sync::atomic::AtomicBool;

    struct Place {
        dir: Temp,
        bin: FolderBin,
        journal: Journal,
        data: Temp,
    }

    fn place() -> Place {
        let (dir, data) = (Temp::new(), Temp::new());
        for name in ["in/a.jpg", "in/a.xmp", "in/b.jpg"] {
            dir.file(name, name.as_bytes());
        }
        dir.file("out/b.jpg", b"old");
        Place { bin: FolderBin(Temp::new()), journal: Journal::open(&data.path("x/undo.json")), dir, data }
    }

    impl Place {
        fn both(&self) -> [PathBuf; 2] {
            [self.dir.path("in/a.jpg"), self.dir.path("in/b.jpg")]
        }

        fn go(&mut self, mode: Mode, answer: Answer) {
            let stop = AtomicBool::new(false);
            let done =
                run(&self.both(), &self.dir.path("out"), mode, &self.bin, |_| (answer, true), &stop, |_| {});
            self.journal.push(done.entry.unwrap()).unwrap();
        }

        fn undo(&mut self) -> Vec<Skipped> {
            self.journal.undo(&self.bin).unwrap().left
        }
    }

    const BEFORE: [&str; 4] = ["in/a.jpg", "in/a.xmp", "in/b.jpg", "out/b.jpg"];

    #[test]
    fn move_copy_rename_and_bin_go_back() {
        let mut p = place();
        for (mode, answer) in [
            (Mode::Move, Answer::Rename),
            (Mode::Move, Answer::Replace),
            (Mode::Copy, Answer::Rename),
            (Mode::Copy, Answer::Replace),
            (Mode::Move, Answer::Skip),
        ] {
            p.go(mode, answer);
            assert_ne!(p.dir.all(), BEFORE, "{mode:?} {answer:?} did something");
            assert_eq!(p.undo(), []);
            assert_eq!(p.dir.all(), BEFORE, "{mode:?} {answer:?}");
            assert_eq!(fs::read(p.dir.path("out/b.jpg")).unwrap(), b"old");
        }
        let renamed = rename(&[(p.dir.path("in/a.jpg"), "z.jpg".into())]);
        p.journal.push(renamed.entry.unwrap()).unwrap();
        assert_eq!(p.dir.all(), ["in/b.jpg", "in/z.jpg", "in/z.xmp", "out/b.jpg"]);
        assert_eq!(p.undo(), []);
        let thrown = to_bin(&p.both(), &p.bin, &AtomicBool::new(false), |_| {});
        p.journal.push(thrown.entry.unwrap()).unwrap();
        assert_eq!(p.dir.all(), ["out/b.jpg"]);
        assert_eq!(p.undo(), []);
        assert_eq!(p.dir.all(), BEFORE);
        assert!(p.journal.undo(&p.bin).is_none());
    }

    #[test]
    fn undo_does_not_overwrite_a_new_file() {
        let mut p = place();
        p.go(Mode::Move, Answer::Rename);
        p.dir.file("in/a.jpg", b"new");
        let left = p.undo();
        assert_eq!(left.iter().map(|s| s.path.clone()).collect::<Vec<_>>(), [p.dir.path("out/a.jpg")]);
        assert_eq!(fs::read(p.dir.path("in/a.jpg")).unwrap(), b"new");
        assert_eq!(fs::read(p.dir.path("out/a.jpg")).unwrap(), b"in/a.jpg");
        // A copy that was worked on is not thrown away.
        p.go(Mode::Copy, Answer::Rename);
        p.dir.file("out/a (2).jpg", b"worked on since then");
        let left = p.undo();
        assert_eq!(left.iter().map(|s| s.path.clone()).collect::<Vec<_>>(), [p.dir.path("out/a (2).jpg")]);
        assert!(!p.dir.path("out/b (2).jpg").exists());
    }

    #[test]
    fn it_works_after_a_restart_and_keeps_50() {
        let mut p = place();
        p.go(Mode::Move, Answer::Rename);
        let file = p.data.path("x/undo.json");
        p.journal = Journal::open(&file);
        assert_eq!(p.undo(), []);
        assert_eq!(p.dir.all(), BEFORE);
        for n in 0..51 {
            p.journal.push(Entry::new(What::Move, n, None, vec![])).unwrap();
        }
        let again = Journal::open(&file);
        assert_eq!(
            (again.entries().len(), again.entries()[0].count, again.last().unwrap().count),
            (50, 1, 50)
        );
        fs::write(&file, b"{ damaged").unwrap();
        assert!(Journal::open(&file).last().is_none());
    }

    #[test]
    fn the_old_folder_is_made_again() {
        let mut p = place();
        p.go(Mode::Move, Answer::Rename);
        fs::remove_dir(p.dir.path("in")).unwrap();
        assert_eq!(p.undo(), []);
        assert_eq!(p.dir.all(), BEFORE);
    }

    #[test]
    fn sorted_into_folders_in_one_step() {
        let mut p = place();
        let folders = [
            ("2024/2024-07".to_string(), vec![p.dir.path("in/a.jpg")]),
            ("2023".to_string(), vec![p.dir.path("in/b.jpg")]),
        ];
        let ask = |_: &_| (Answer::Skip, true);
        let stop = AtomicBool::new(false);
        let go =
            |mode| super::super::into_folders(&folders, &p.dir.path("out"), mode, &p.bin, ask, &stop, |_| {});
        let done = go(Mode::Move);
        assert_eq!(done.done, 2);
        let after = ["out/2023/b.jpg", "out/2024/2024-07/a.jpg", "out/2024/2024-07/a.xmp", "out/b.jpg"];
        assert_eq!(p.dir.all(), after);
        p.journal.push(done.entry.unwrap()).unwrap();
        assert_eq!(p.undo(), []);
        assert_eq!(p.dir.all(), BEFORE);
        assert!(
            !p.dir.path("out/2024").exists() && !p.dir.path("out/2023").exists(),
            "the new folders went, too"
        );
    }
}
