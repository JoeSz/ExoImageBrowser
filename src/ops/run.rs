// Does the copying and moving, file after file; can be stopped between two files.

use super::bin::Bin;
use super::journal::{Back, Entry, What};
use super::plan::{check, companions, same_place, Check};
use super::shrink::Left;
use ring::digest::{Context, SHA256};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Copy,
    Move,
}

/// Another file has the name already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub from: PathBuf,
    pub there: PathBuf,
    /// The name it would get with `Answer::Rename`.
    pub new_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Skip,
    Rename,
    Replace,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// The same file is there already.
    Same,
    /// It is in this folder already, or a folder should go into itself.
    Itself,
    Chosen,
    /// It is not made smaller.
    Left(Left),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub all: usize,
}

#[derive(Debug, Default)]
pub struct Outcome {
    /// How many pictures (or folders) went; what belongs to them is not counted.
    pub done: usize,
    pub skipped: Vec<Skipped>,
    pub stopped: bool,
    /// photo-describe is running: its database gets a part of it later.
    pub waiting: bool,
    /// So many bytes the files are smaller now.
    pub saved: u64,
    /// What an extension has said about the pictures.
    pub said: Vec<(PathBuf, String)>,
    /// For the journal; None: nothing happened.
    pub entry: Option<Entry>,
}

/// Copies or moves files (moves folders, too) into `dest`. `ask` answers for a name that is taken; with `true` the
/// answer counts for all that follow.
pub fn run(
    files: &[PathBuf],
    dest: &Path,
    mode: Mode,
    bin: &dyn Bin,
    mut ask: impl FnMut(&Question) -> (Answer, bool),
    stop: &AtomicBool,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    let mut always = None;
    // RAW and JPEG may both be chosen: the second one has gone with the first.
    let mut gone = BTreeSet::new();
    for (n, from) in files.iter().enumerate() {
        news(Progress { done: n, all: files.len() });
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        if gone.contains(from) {
            out.done += 1;
            continue;
        }
        let skip = |reason| Skipped { path: from.clone(), reason };
        let mut stem = None;
        match checked(from, dest, mode) {
            Ok(Check::Free) => {}
            Ok(Check::Same) => {
                out.skipped.push(skip(Reason::Same));
                continue;
            }
            // A copy beside the original gets a new name without a question.
            Ok(Check::Itself) if mode == Mode::Copy && from.is_file() => stem = Some(free_stem(from, dest)),
            Ok(Check::Itself) => {
                out.skipped.push(skip(Reason::Itself));
                continue;
            }
            Ok(Check::Taken) => {
                let there = dest.join(from.file_name().unwrap_or_default());
                let new_stem = free_stem(from, dest);
                let question = Question {
                    from: from.clone(),
                    there: there.clone(),
                    new_name: with_stem(from, from, &new_stem),
                };
                let answer = always.unwrap_or_else(|| {
                    let (answer, for_all) = ask(&question);
                    always = for_all.then_some(answer);
                    answer
                });
                match answer {
                    Answer::Cancel => {
                        out.stopped = true;
                        break;
                    }
                    Answer::Skip => {
                        out.skipped.push(skip(Reason::Chosen));
                        continue;
                    }
                    Answer::Rename => stem = Some(new_stem),
                    Answer::Replace => match bin.put(&there) {
                        Ok(token) => undo.push(Back::FromBin(token)),
                        Err(error) => {
                            out.skipped.push(skip(Reason::Failed(error.to_string())));
                            continue;
                        }
                    },
                }
            }
            Err(error) => {
                out.skipped.push(skip(Reason::Failed(error.to_string())));
                continue;
            }
        }
        let beside = if from.is_dir() { vec![] } else { companions(from) };
        let name = |path: &Path| match &stem {
            Some(stem) => with_stem(path, from, stem),
            None => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        };
        match one(from, &dest.join(name(from)), mode) {
            Ok(back) => undo.push(back),
            Err(error) => {
                out.skipped.push(skip(Reason::Failed(error.to_string())));
                continue;
            }
        }
        out.done += 1;
        gone.insert(from.clone());
        for path in beside {
            let target = dest.join(name(&path));
            // What belongs to a picture never replaces anything; the picture itself is there, that counts.
            let went = if target.exists() {
                Err(io::Error::from(io::ErrorKind::AlreadyExists))
            } else {
                one(&path, &target, mode)
            };
            match went {
                Ok(back) => undo.push(back),
                Err(error) => out
                    .skipped
                    .push(Skipped { path: path.clone(), reason: Reason::Failed(error.to_string()) }),
            }
            gone.insert(path);
        }
    }
    news(Progress { done: files.len(), all: files.len() });
    let what = match mode {
        Mode::Copy => What::Copy,
        Mode::Move => What::Move,
    };
    out.entry = (!undo.is_empty()).then(|| Entry::new(what, out.done, Some(dest), undo));
    out
}

/// Copies or moves files into folders below `base`, which are made; all together are one step for the journal.
pub fn into_folders(
    folders: &[(String, Vec<PathBuf>)],
    base: &Path,
    mode: Mode,
    bin: &dyn Bin,
    mut ask: impl FnMut(&Question) -> (Answer, bool),
    stop: &AtomicBool,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    let all = folders.iter().map(|(_, files)| files.len()).sum();
    let mut before = 0;
    let mut always = None;
    for (name, files) in folders {
        let dest = base.join(name);
        // From the top: each one that was not there.
        let missing: Vec<&Path> = dest.ancestors().take_while(|above| !above.exists()).collect();
        for folder in missing.into_iter().rev() {
            if fs::create_dir(folder).is_ok() {
                undo.push(Back::Made(folder.to_path_buf()));
            }
        }
        // (Who lies there already has nowhere to go; a copy beside itself is not what was wanted.)
        let there = |file: &&PathBuf| file.parent() == Some(&dest);
        out.skipped.extend(
            files.iter().filter(there).map(|path| Skipped { path: path.clone(), reason: Reason::Itself }),
        );
        let files: Vec<PathBuf> = files.iter().filter(|file| !there(file)).cloned().collect();
        let once = |question: &Question| {
            let (answer, for_all) = always.unwrap_or_else(|| ask(question));
            if for_all {
                always = Some((answer, true));
            }
            (answer, for_all)
        };
        let part =
            run(&files, &dest, mode, bin, once, stop, |p| news(Progress { done: before + p.done, all }));
        before += files.len();
        out.done += part.done;
        out.skipped.extend(part.skipped);
        undo.extend(part.entry.into_iter().flat_map(|entry| entry.steps));
        if part.stopped {
            out.stopped = true;
            break;
        }
    }
    let what = if mode == Mode::Copy { What::Copy } else { What::Move };
    let moved = undo.iter().any(|step| !matches!(step, Back::Made(_)));
    if moved {
        out.entry = Some(Entry::new(what, out.done, Some(base), undo));
    } else {
        // Nothing went: the empty folders go again.
        for step in undo.iter().rev() {
            if let Back::Made(folder) = step {
                let _ = fs::remove_dir(folder);
            }
        }
    }
    out
}

fn checked(from: &Path, dest: &Path, mode: Mode) -> io::Result<Check> {
    if from.is_dir() {
        if mode == Mode::Copy {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "folders are only moved"));
        }
        let inside = dest.canonicalize()?.starts_with(from.canonicalize()?);
        if inside {
            return Ok(Check::Itself);
        }
    }
    check(from, dest)
}

/// Throws files (and what belongs to them) and folders into the bin.
pub fn to_bin(
    files: &[PathBuf],
    bin: &dyn Bin,
    stop: &AtomicBool,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    let mut gone = BTreeSet::new();
    for (n, path) in files.iter().enumerate() {
        news(Progress { done: n, all: files.len() });
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        if gone.contains(path) {
            out.done += 1;
            continue;
        }
        // The partner of a RAW + JPEG pair stays: it may be just the one to keep.
        let beside = if path.is_dir() { vec![] } else { companions(path) };
        let partner = |p: &PathBuf| p.extension().is_none_or(|e| !e.eq_ignore_ascii_case("xmp"));
        let alone = !beside.iter().any(partner);
        let own = |p: &PathBuf| p.file_stem() == path.file_name() || (alone && !partner(p));
        let mut first = true;
        for one in std::iter::once(path).chain(beside.iter().filter(|p| own(p))) {
            match bin.put(one) {
                Ok(token) => undo.push(Back::FromBin(token)),
                Err(error) => {
                    out.skipped
                        .push(Skipped { path: one.clone(), reason: Reason::Failed(error.to_string()) });
                    if first {
                        break;
                    }
                }
            }
            if first {
                out.done += 1;
                first = false;
            }
            gone.insert(one.clone());
        }
    }
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Bin, out.done, None, undo));
    out
}

/// Gives new names inside the same folder; what belongs to a picture gets it, too. Two names may be swapped.
pub fn rename(names: &[(PathBuf, String)]) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    let mut waiting = Vec::new();
    // First all to names nobody has, so that the order does not matter.
    for (n, (from, new)) in names.iter().enumerate() {
        let fail =
            |error: io::Error| Skipped { path: from.clone(), reason: Reason::Failed(error.to_string()) };
        let bad = new.trim().is_empty() || new.contains(['/', '\\']) || matches!(new.as_str(), "." | "..");
        if bad {
            out.skipped.push(fail(io::Error::new(io::ErrorKind::InvalidInput, "invalid file name")));
            continue;
        }
        if from.file_name().is_some_and(|old| old.to_string_lossy() == *new) {
            continue;
        }
        let stem = Path::new(new).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let beside = if from.is_dir() { vec![] } else { companions(from) };
        let mut group = vec![(from.clone(), from.with_file_name(new))];
        for path in beside {
            // `a.jpg.xmp` follows the whole name, `a.xmp` and `a.nef` only the part before the ending.
            let name = if path.file_stem() == from.file_name() {
                format!("{new}.xmp")
            } else {
                with_stem(&path, from, &stem)
            };
            group.push((path.clone(), path.with_file_name(name)));
        }
        for (k, (old, target)) in group.into_iter().enumerate() {
            let between = old.with_file_name(format!(".exoimagebrowser-{}-{n}-{k}", std::process::id()));
            match fs::rename(&old, &between) {
                Ok(()) => waiting.push((old, between, target, k == 0)),
                // (A partner that was in the list itself has its new name already.)
                Err(error) if k == 0 => out.skipped.push(fail(error)),
                Err(_) => {}
            }
        }
    }
    for (old, between, target, is_first) in waiting {
        let taken = fs::symlink_metadata(&target).is_ok();
        let went =
            if taken { Err(io::ErrorKind::AlreadyExists.into()) } else { fs::rename(&between, &target) };
        match went {
            Ok(()) => {
                undo.push(Back::Move { now: target, was: old });
                out.done += usize::from(is_first);
            }
            Err(error) => {
                let _ = fs::rename(&between, &old);
                out.skipped.push(Skipped { path: old, reason: Reason::Failed(error.to_string()) });
            }
        }
    }
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Rename, out.done, None, undo));
    out
}

/// "a" is taken -> "a (2)", then "a (3)", ...: free for the picture and for everything that goes with it.
fn free_stem(from: &Path, dest: &Path) -> String {
    let stem = crate::sealed::stem(from);
    let group: Vec<PathBuf> = std::iter::once(from.to_path_buf()).chain(companions(from)).collect();
    let free = |new: &String| {
        group.iter().all(|p| fs::symlink_metadata(dest.join(with_stem(p, from, new))).is_err())
    };
    (2..).map(|n| format!("{stem} ({n})")).find(free).expect("some number is free")
}

/// The name of `path` with the stem of the picture `of` replaced: `a.jpg.xmp` -> `a (2).jpg.xmp`.
fn with_stem(path: &Path, of: &Path, new: &str) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match name.strip_prefix(&crate::sealed::stem(of)) {
        Some(rest) => format!("{new}{rest}"),
        None => name.into_owned(),
    }
}

/// One file or folder to exactly `target`, which is free.
fn one(from: &Path, target: &Path, mode: Mode) -> io::Result<Back> {
    match mode {
        Mode::Copy => {
            copy_checked(from, target, !same_disk(from, target), |_| Ok(()))?;
            Ok(Back::Copy {
                path: target.to_path_buf(),
                size: fs::metadata(target)?.len(),
                from: Some(from.to_path_buf()),
            })
        }
        Mode::Move => {
            move_file(from, target)?;
            Ok(Back::Move { now: target.to_path_buf(), was: from.to_path_buf() })
        }
    }
}

/// On the same disk only the name changes; to another one: copy, check, and only then the original goes.
pub(super) fn move_file(from: &Path, target: &Path) -> io::Result<()> {
    match fs::rename(from, target) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices && from.is_file() => {
            copy_checked(from, target, true, |_| Ok(()))?;
            fs::remove_file(from)
        }
        other => other,
    }
}

#[cfg(unix)]
pub fn same_disk(from: &Path, target: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let disk = |p: &Path| fs::metadata(p).ok().map(|m| m.dev());
    disk(from).is_some() && disk(from) == target.parent().and_then(disk)
}

#[cfg(not(unix))]
pub fn same_disk(from: &Path, target: &Path) -> bool {
    let disk = |p: &Path| p.components().next().map(|c| c.as_os_str().to_ascii_lowercase());
    disk(from) == disk(target)
}

/// Writes into a part file beside the target, checks it, and gives it the name only then. `between`: for the tests,
/// something happens to the part file before the check.
fn copy_checked(
    from: &Path,
    target: &Path,
    read_again: bool,
    between: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(".exoimagebrowser-part");
    let part = target.with_file_name(name);
    let copied = (|| {
        let meta = fs::metadata(from)?;
        let (size, sum) = write_part(from, &part)?;
        between(&part)?;
        let there = fs::metadata(&part)?.len();
        if there != size || size != meta.len() || (read_again && checksum(&part)? != sum) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the copy is not the same as the original",
            ));
        }
        keep_extras(from, &part);
        File::options().write(true).open(&part)?.set_modified(meta.modified()?)?;
        // Taken in the meantime? A rename would overwrite it.
        if fs::symlink_metadata(target).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(&part, target)
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&part);
    }
    copied
}

fn write_part(from: &Path, part: &Path) -> io::Result<(u64, Vec<u8>)> {
    let (mut source, mut out) = (File::open(from)?, File::create(part)?);
    let (mut sum, mut size, mut buffer) = (Context::new(&SHA256), 0, vec![0; 1 << 20]);
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        out.write_all(&buffer[..n])?;
        sum.update(&buffer[..n]);
        size += n as u64;
    }
    out.sync_all()?;
    Ok((size, sum.finish().as_ref().to_vec()))
}

/// SHA-256 of a file.
pub fn checksum(path: &Path) -> io::Result<Vec<u8>> {
    let (mut file, mut sum, mut buffer) = (File::open(path)?, Context::new(&SHA256), vec![0; 1 << 20]);
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(sum.finish().as_ref().to_vec());
        }
        sum.update(&buffer[..n]);
    }
}

/// Rights, and on Linux the tags and stars Dolphin keeps next to a file. A disk that has no place for them (FAT) is
/// no reason to fail.
pub(super) fn keep_extras(from: &Path, to: &Path) {
    #[cfg(target_os = "linux")]
    if let Ok(names) = xattr::list(from) {
        for name in names.filter(|name| name.to_string_lossy().starts_with("user.")) {
            if let Ok(Some(value)) = xattr::get(from, &name) {
                let _ = xattr::set(to, &name, &value);
            }
        }
    }
    #[cfg(unix)]
    if let Ok(meta) = fs::metadata(from) {
        let _ = fs::set_permissions(to, meta.permissions());
    }
    #[cfg(not(unix))]
    let _ = (from, to);
}

/// Undoing a move: back to the old place, only when it is free.
pub(super) fn move_back(now: &Path, was: &Path) -> Result<(), Reason> {
    let taken = fs::symlink_metadata(was).is_ok();
    // Only the case differs: the "other" file is this one.
    let itself = taken && same_place(now, was);
    if taken && !itself {
        return Err(Reason::Failed(io::Error::from(io::ErrorKind::AlreadyExists).to_string()));
    }
    move_file(now, was).map_err(|error| Reason::Failed(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::{FolderBin, Temp};
    use std::time::{Duration, SystemTime};

    fn never(question: &Question) -> (Answer, bool) {
        panic!("asked for {question:?}")
    }

    fn go(files: &[PathBuf], dest: &Path, mode: Mode, bin: &dyn Bin, answer: Answer) -> Outcome {
        run(files, dest, mode, bin, |_| (answer, false), &AtomicBool::new(false), |_| {})
    }

    fn bin() -> FolderBin {
        FolderBin(Temp::new())
    }

    #[test]
    fn a_move_takes_everything_along() {
        let dir = Temp::new();
        let files = [dir.file("in/a.jpg", b"a"), dir.file("in/a.nef", b"raw"), dir.file("in/b.jpg", b"b")];
        dir.file("in/a.xmp", b"notes");
        std::fs::create_dir(dir.path("out")).unwrap();
        let mut seen = Vec::new();
        let done = run(&files, &dir.path("out"), Mode::Move, &bin(), never, &AtomicBool::new(false), |p| {
            seen.push(p.done)
        });
        assert_eq!((done.done, done.skipped, done.stopped), (3, vec![], false));
        assert_eq!(dir.all(), ["out/a.jpg", "out/a.nef", "out/a.xmp", "out/b.jpg"]);
        assert_eq!(seen, [0, 1, 2, 3]);
    }

    #[test]
    fn a_taken_name() {
        let dir = Temp::new();
        let bin = bin();
        let start = || {
            let file = dir.file("in/a.jpg", b"new");
            dir.file("in/a.jpg.xmp", b"new notes");
            dir.file("out/a.jpg", b"old");
            [file]
        };
        let out = dir.path("out");
        let skipped = go(&start(), &out, Mode::Move, &bin, Answer::Skip);
        assert_eq!((skipped.done, skipped.entry.is_none()), (0, true));
        assert_eq!(skipped.skipped[0].reason, Reason::Chosen);
        let cancelled = go(&start(), &out, Mode::Move, &bin, Answer::Cancel);
        assert!(cancelled.stopped && dir.path("in/a.jpg").exists());
        let renamed = go(&start(), &out, Mode::Move, &bin, Answer::Rename);
        assert_eq!(renamed.done, 1);
        assert_eq!(dir.all(), ["out/a (2).jpg", "out/a (2).jpg.xmp", "out/a.jpg"]);
        let replaced = go(&start(), &out, Mode::Copy, &bin, Answer::Replace);
        assert_eq!(replaced.done, 1);
        assert_eq!(fs::read(dir.path("out/a.jpg")).unwrap(), b"new");
        assert_eq!(bin.0.all().len(), 1, "the old one is in the bin");
    }

    #[test]
    fn one_answer_for_all_and_the_same_file_is_left_out() {
        let dir = Temp::new();
        let files: Vec<PathBuf> =
            ["a", "b", "c"].iter().map(|n| dir.file(&format!("in/{n}.jpg"), n.as_bytes())).collect();
        dir.file("out/a.jpg", b"a");
        dir.file("out/b.jpg", b"x");
        dir.file("out/c.jpg", b"x");
        let mut asked = 0;
        let ask = |q: &Question| {
            asked += 1;
            assert_eq!(q.new_name, "b (2).jpg");
            (Answer::Rename, true)
        };
        let done = run(&files, &dir.path("out"), Mode::Move, &bin(), ask, &AtomicBool::new(false), |_| {});
        assert_eq!((asked, done.done), (1, 2));
        assert_eq!(done.skipped, [Skipped { path: files[0].clone(), reason: Reason::Same }]);
        assert!(files[0].exists(), "a file that is there already stays where it was");
    }

    #[test]
    fn an_encrypted_picture_keeps_both_endings_and_takes_no_foreign_notes() {
        let dir = Temp::new();
        dir.file("a.jpg", b"a");
        dir.file("a.jpg.xmp", b"notes of a.jpg");
        let file = dir.file("a.jpg.age", b"secret");
        let done = run(&[file], dir.root(), Mode::Copy, &bin(), never, &AtomicBool::new(false), |_| {});
        assert_eq!(done.done, 1);
        assert_eq!(dir.all(), ["a (2).jpg.age", "a.jpg", "a.jpg.age", "a.jpg.xmp"]);
    }

    #[test]
    fn a_copy_beside_the_original_gets_a_new_name() {
        let dir = Temp::new();
        let file = dir.file("a.jpg", b"a");
        assert_eq!(
            run(
                std::slice::from_ref(&file),
                dir.root(),
                Mode::Copy,
                &bin(),
                never,
                &AtomicBool::new(false),
                |_| {}
            )
            .done,
            1
        );
        assert_eq!(dir.all(), ["a (2).jpg", "a.jpg"]);
        let moved = go(&[file], dir.root(), Mode::Move, &bin(), Answer::Cancel);
        assert_eq!(moved.skipped[0].reason, Reason::Itself);
    }

    #[test]
    fn stop_finishes_the_current_file() {
        let dir = Temp::new();
        let files: Vec<PathBuf> = (0..5).map(|n| dir.file(&format!("in/{n}.jpg"), b"x")).collect();
        std::fs::create_dir(dir.path("out")).unwrap();
        let stop = AtomicBool::new(false);
        let news = |p: Progress| stop.store(p.done >= 2, Ordering::Relaxed);
        let done = run(&files, &dir.path("out"), Mode::Copy, &bin(), never, &stop, news);
        assert_eq!((done.done, done.stopped), (2, true));
        assert_eq!(dir.all().iter().filter(|f| f.starts_with("out/")).count(), 2);
    }

    #[test]
    fn a_wrong_copy_or_a_full_disk_leaves_nothing_behind() {
        let dir = Temp::new();
        let file = dir.file("in/a.jpg", b"original");
        let target = dir.file("out/x", b"").with_file_name("a.jpg");
        // The disk has written other bytes, of the same length.
        let wrong = copy_checked(&file, &target, true, |part| fs::write(part, b"0riginal"));
        assert_eq!(wrong.unwrap_err().kind(), io::ErrorKind::InvalidData);
        let short = copy_checked(&file, &target, false, |part| fs::write(part, b"orig"));
        assert_eq!(short.unwrap_err().kind(), io::ErrorKind::InvalidData);
        let full = copy_checked(&file, &target, true, |_| Err(io::ErrorKind::StorageFull.into()));
        assert_eq!(full.unwrap_err().kind(), io::ErrorKind::StorageFull);
        // Somebody else took the name while it was copied.
        let taken = copy_checked(&file, &target, true, |_| fs::write(&target, b"other"));
        assert_eq!(taken.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"other");
        assert_eq!(dir.all(), ["in/a.jpg", "out/a.jpg", "out/x"]);
    }

    #[test]
    fn the_date_and_the_tags_of_the_file_stay() {
        let dir = Temp::new();
        let file = dir.file("a.jpg", b"a");
        let date = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options().write(true).open(&file).unwrap().set_modified(date).unwrap();
        #[cfg(target_os = "linux")]
        let tags = xattr::set(&file, "user.xdg.tags", b"sea").is_ok();
        let target = dir.path("b.jpg");
        copy_checked(&file, &target, true, |_| Ok(())).unwrap();
        assert_eq!(fs::metadata(&target).unwrap().modified().unwrap(), date);
        #[cfg(target_os = "linux")]
        if tags {
            assert_eq!(xattr::get(&target, "user.xdg.tags").unwrap().unwrap(), b"sea");
        }
    }

    /// /dev/shm is a disk of its own on Linux.
    #[cfg(target_os = "linux")]
    #[test]
    fn to_another_disk() {
        let dir = Temp::new();
        let other = Path::new("/dev/shm").join(format!("exoimagebrowser-test-{}", std::process::id()));
        if fs::create_dir_all(&other).is_err() {
            return;
        }
        let file = dir.file("a.jpg", b"over there");
        let there = !same_disk(&file, &other.join("a.jpg"));
        let done = go(std::slice::from_ref(&file), &other, Mode::Move, &bin(), Answer::Cancel);
        let arrived = fs::read(other.join("a.jpg"));
        let _ = fs::remove_dir_all(&other);
        assert_eq!((done.done, arrived.unwrap()), (1, b"over there".to_vec()));
        assert!(!file.exists() && there);
    }

    #[test]
    fn folders_move_but_not_into_themselves() {
        let dir = Temp::new();
        dir.file("a/x.jpg", b"x");
        dir.file("a/b/y.jpg", b"y");
        std::fs::create_dir(dir.path("c")).unwrap();
        let into_itself = go(&[dir.path("a")], &dir.path("a/b"), Mode::Move, &bin(), Answer::Cancel);
        assert_eq!(into_itself.skipped[0].reason, Reason::Itself);
        assert_eq!(go(&[dir.path("a")], &dir.path("c"), Mode::Move, &bin(), Answer::Cancel).done, 1);
        assert_eq!(dir.all(), ["c/a/b/y.jpg", "c/a/x.jpg"]);
    }

    #[test]
    fn new_names() {
        let dir = Temp::new();
        for name in ["a.jpg", "a.jpg.xmp", "a.nef", "b.jpg", "c.jpg"] {
            dir.file(name, name.as_bytes());
        }
        let to = |from: &str, new: &str| (dir.path(from), new.to_string());
        // Two change places.
        assert_eq!(rename(&[to("b.jpg", "c.jpg"), to("c.jpg", "b.jpg")]).done, 2);
        assert_eq!(fs::read(dir.path("b.jpg")).unwrap(), b"c.jpg");
        // What belongs to it goes along; only the case may change, too.
        assert_eq!(rename(&[to("a.jpg", "Sea.JPG")]).done, 1);
        assert_eq!(dir.all(), ["Sea.JPG", "Sea.JPG.xmp", "Sea.nef", "b.jpg", "c.jpg"]);
        assert_eq!(rename(&[to("Sea.JPG", "sea.JPG")]).done, 1);
        // Taken, or no name at all: nothing changes.
        let refused = rename(&[to("b.jpg", "c.jpg"), to("c.jpg", "x/y.jpg"), to("b.jpg", " ")]);
        assert_eq!((refused.done, refused.skipped.len(), refused.entry.is_none()), (0, 3, true));
        assert_eq!(dir.all(), ["b.jpg", "c.jpg", "sea.JPG", "sea.JPG.xmp", "sea.nef"]);
    }

    #[test]
    fn only_the_chosen_one_of_a_pair_goes_into_the_bin() {
        let dir = Temp::new();
        for name in ["a.jpg", "a.jpg.xmp", "a.nef", "a.xmp", "b.jpg", "b.xmp"] {
            dir.file(name, b"x");
        }
        let done = to_bin(&[dir.path("a.jpg"), dir.path("b.jpg")], &bin(), &AtomicBool::new(false), |_| {});
        assert_eq!(done.done, 2);
        assert_eq!(dir.all(), ["a.nef", "a.xmp"]);
    }
}
