// What runs in the background. It tells the window through `Tell`; the window takes the news when it has time.

use super::grid::{image_of, Pixels};
use crate::decode;
use crate::dirs::{self, Listing};
use crate::index::{self, details::Details};
use crate::ops::{self, Answer, Bin, Journal, Mode, NoBin, Outcome, Progress, Question, UndoOutcome};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

pub enum News {
    Listed {
        round: u64,
        /// The number of this listing.
        read: u64,
        listing: io::Result<Listing>,
        pixels: HashMap<PathBuf, Pixels>,
    },
    /// Width and height of some of the files.
    Pixels {
        round: u64,
        pixels: Vec<(PathBuf, Pixels)>,
    },
    /// The folders inside of a folder of the tree.
    Folders {
        folder: PathBuf,
        inside: io::Result<Vec<PathBuf>>,
    },
    Counted {
        folder: PathBuf,
        pictures: usize,
        empty: bool,
    },
    /// The folder after this one that has pictures.
    NextFolder {
        after: PathBuf,
        next: Option<PathBuf>,
    },
    /// Some small pictures are ready.
    Thumbs,
    /// Another program did something in the folder of a pane.
    Changed {
        right: bool,
    },
    Large {
        path: PathBuf,
        picture: Option<image::RgbaImage>,
    },
    Started(Job),
    Progress(Progress),
    Question {
        question: Question,
        coming: Side,
        there: Side,
        answer: Sender<(Answer, bool)>,
    },
    Done(Job, Outcome),
    Undone(Option<UndoOutcome>),
    /// What the index has found for a search, or why it could not.
    Found {
        round: u64,
        found: Result<index::Found, String>,
    },
    /// The numbers beside the filters.
    Counts {
        round: u64,
        counts: Vec<index::Count>,
    },
    Index(index::keeper::Status),
    IndexCopied(PathBuf, Result<(), String>),
    /// What is written about a picture.
    About(PathBuf, Box<About>),
    /// The viewer sent this picture.
    Jump(PathBuf),
    /// From the system's dialog.
    Chosen(For, PathBuf),
}

/// What a folder or a program is looked for in the system's dialog for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    Target,
    /// To become a favourite folder.
    Favourite,
    /// The folder a copy of the index goes to.
    IndexCopy,
    /// A field of the settings: 0 to 9 the favourite folders, 10 the viewer, 11 the editor, 20 a watched folder, 21 the
    /// folder of the index, 22 the database of photo-describe, 23 a protected folder.
    Setting(i32),
}

/// Shows the system's dialog; the window goes on behind it.
pub fn choose(what: For, start: PathBuf, tell: Tell) {
    let show = move || {
        let dialog = rfd::FileDialog::new();
        let program = matches!(what, For::Setting(10 | 11 | 22));
        let chosen = if program { dialog.pick_file() } else { dialog.set_directory(start).pick_folder() };
        if let Some(path) = chosen {
            tell.tell(News::Chosen(what, path));
        }
    };
    // (macOS shows its windows only from the first thread.)
    if cfg!(target_os = "macos") {
        show();
    } else {
        thread::spawn(show);
    }
}

/// One of the two files with the same name.
pub struct Side {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    pub picture: Option<image::RgbaImage>,
}

impl Side {
    fn of(path: &Path) -> Side {
        let meta = std::fs::metadata(path).ok();
        Side {
            path: path.to_path_buf(),
            size: meta.as_ref().map_or(0, std::fs::Metadata::len),
            modified: meta.and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH),
            picture: decode::thumbnail(path, 512),
        }
    }

    pub fn image(&self) -> slint::Image {
        self.picture.as_ref().map(image_of).unwrap_or_default()
    }
}

/// Sends news and wakes the window up, once for everything that has come since it looked the last time.
#[derive(Clone)]
pub struct Tell {
    news: Sender<News>,
    wake: Arc<dyn Fn() + Send + Sync>,
    awake: Arc<AtomicBool>,
}

impl Tell {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> (Tell, Receiver<News>) {
        let (news, receiver) = channel();
        (Tell { news, wake, awake: Arc::default() }, receiver)
    }

    pub fn tell(&self, news: News) {
        // (Nobody listens any more: the window is closed.)
        let _ = self.news.send(news);
        if !self.awake.swap(true, Ordering::AcqRel) {
            (self.wake)();
        }
    }

    /// The window looks now; what comes from here on wakes it up again.
    pub fn looking(&self) {
        self.awake.store(false, Ordering::Release);
    }
}

// ---------- folders ----------

/// Reads a folder, then the sizes of its pictures. `round` is the number of the open folder: when the user is gone
/// already, the rest is not read. `known`: files whose size is known, and when they were changed.
pub fn read_folder(
    folder: PathBuf,
    (round, read): (u64, u64),
    now: Arc<AtomicU64>,
    known: HashMap<PathBuf, SystemTime>,
    tell: Tell,
) {
    thread::spawn(move || {
        let listing = dirs::list(&folder, decode::is_shown);
        let new = |file: &&dirs::Entry| known.get(&file.path) != Some(&file.modified);
        let files: Vec<PathBuf> =
            listing.iter().flat_map(|l| &l.files).filter(new).map(|f| f.path.clone()).collect();
        let mut files = files.into_iter();
        let measured = |path: PathBuf| (path.clone(), decode::size(&path));
        // The first screen at once, so that nothing jumps; but nobody waits long for it.
        let start = Instant::now();
        let mut first = HashMap::new();
        while first.len() < 80 && start.elapsed() < Duration::from_millis(120) {
            let Some(path) = files.next() else { break };
            first.extend([measured(path)]);
        }
        tell.tell(News::Listed { round, read, listing, pixels: first });
        let mut some = Vec::new();
        let mut last = Instant::now();
        for path in files {
            if now.load(Ordering::Relaxed) != round {
                return;
            }
            some.push(measured(path));
            if last.elapsed() > Duration::from_millis(250) {
                tell.tell(News::Pixels { round, pixels: std::mem::take(&mut some) });
                last = Instant::now();
            }
        }
        if !some.is_empty() {
            tell.tell(News::Pixels { round, pixels: some });
        }
    });
}

/// The folders inside of a folder, for the tree.
pub fn read_folders(folder: PathBuf, tell: Tell) {
    thread::spawn(move || {
        let inside = dirs::list(&folder, |_| false).map(|listing| listing.folders);
        tell.tell(News::Folders { folder, inside });
    });
}

/// Looks for the next folder with pictures beside this one, in name order.
pub fn next_folder(after: PathBuf, tell: Tell) {
    thread::spawn(move || {
        let beside = after.parent().and_then(|parent| dirs::list(parent, |_| false).ok());
        let folders = beside.map(|listing| listing.folders).unwrap_or_default();
        let mut later = folders.into_iter().skip_while(|folder| *folder != after).skip(1);
        let has_pictures =
            |folder: &PathBuf| dirs::list(folder, decode::is_shown).is_ok_and(|l| !l.files.is_empty());
        let next = later.find(has_pictures);
        tell.tell(News::NextFolder { after, next });
    });
}

/// Counts pictures, one folder after the other.
pub fn counter(join_raw: Arc<AtomicBool>, tell: Tell) -> Sender<PathBuf> {
    let (ask, asked) = channel::<PathBuf>();
    thread::spawn(move || {
        for folder in asked {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            let (mut found, mut empty) = (vec![], true);
            for entry in entries.flatten() {
                let path = entry.path();
                if dirs::name_of(&path).starts_with('.') {
                    continue;
                }
                match entry.file_type() {
                    Ok(kind) if kind.is_file() => found.push(path),
                    Ok(kind) if kind.is_dir() => empty = false,
                    // A link: to be looked at.
                    _ if path.is_dir() => empty = false,
                    _ => found.push(path),
                }
            }
            found.retain(|path| decode::is_shown(path));
            let mut pictures = found.len();
            if join_raw.load(Ordering::Relaxed) {
                let stems = |wanted: fn(&Path) -> bool| -> HashSet<PathBuf> {
                    found.iter().filter(|path| wanted(path)).map(|path| path.with_extension("")).collect()
                };
                pictures -= stems(ops::is_jpeg).intersection(&stems(ops::is_raw)).count();
            }
            tell.tell(News::Counted { folder, pictures, empty });
        }
    });
    ask
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    pub details: Details,
    /// From the database of photo-describe.
    pub described: Option<index::Described>,
}

/// Looks up what is written about a picture; only the last one that was asked for counts.
pub fn about(tell: Tell) -> Sender<(PathBuf, Option<PathBuf>)> {
    let (ask, asked) = channel::<(PathBuf, Option<PathBuf>)>();
    thread::spawn(move || {
        while let Ok(first) = asked.recv() {
            let (path, describe) = asked.try_iter().last().unwrap_or(first);
            let details = index::details::read(&path);
            let described = index::described(&path, describe.as_deref());
            tell.tell(News::About(path, Box::new(About { details, described })));
        }
    });
    ask
}

// ---------- large pictures ----------

/// What the preview wants, the most important one first; a new wish takes the place of the old one.
pub struct Wish {
    pub paths: Vec<PathBuf>,
    pub width: u32,
    pub height: u32,
}

pub fn large_pictures(tell: Tell) -> Sender<Wish> {
    let (ask, asked) = channel::<Wish>();
    thread::spawn(move || {
        let mut next = asked.recv().ok();
        while let Some(wish) = next.take() {
            for path in wish.paths {
                if let Some(newer) = asked.try_iter().last() {
                    next = Some(newer);
                    break;
                }
                let read = || decode::fitting(&path, wish.width, wish.height);
                let picture = std::panic::catch_unwind(read).ok().flatten();
                tell.tell(News::Large { path, picture });
            }
            if next.is_none() {
                next = asked.recv().ok();
            }
        }
    });
    ask
}

// ---------- copying, moving, the bin ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Transfer {
        files: Vec<PathBuf>,
        dest: PathBuf,
        mode: Mode,
    },
    Bin(Vec<PathBuf>),
    /// Without the bin.
    Erase(Vec<PathBuf>),
    Rename(PathBuf, String),
    Undo,
}

pub struct Worker {
    pub jobs: Sender<Job>,
    /// Ends the job that runs, after the file it is at.
    pub stop: Arc<AtomicBool>,
}

/// Does the jobs one after the other.
/// `copying` is set as long as files are copied.
pub fn worker(
    bin: Arc<dyn Bin + Send + Sync>,
    journal: Arc<Mutex<Journal>>,
    copying: Arc<AtomicBool>,
    tell: Tell,
) -> Worker {
    let (jobs, todo) = channel::<Job>();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    thread::spawn(move || {
        for job in todo {
            stopped.store(false, Ordering::Relaxed);
            tell.tell(News::Started(job.clone()));
            let progress = |p: Progress| tell.tell(News::Progress(p));
            let mut outcome = match &job {
                Job::Transfer { files, dest, mode } => {
                    let ask = |question: &Question| {
                        let (answer, answered) = channel();
                        let (coming, there) = (Side::of(&question.from), Side::of(&question.there));
                        tell.tell(News::Question { question: question.clone(), coming, there, answer });
                        answered.recv().unwrap_or((Answer::Cancel, true))
                    };
                    copying.store(index::keeper::is_copying(files, dest, *mode), Ordering::Relaxed);
                    let outcome = ops::run(files, dest, *mode, &*bin, ask, &stopped, progress);
                    copying.store(false, Ordering::Relaxed);
                    outcome
                }
                Job::Bin(files) => ops::to_bin(files, &*bin, &stopped, progress),
                Job::Erase(files) => ops::to_bin(files, &NoBin, &stopped, progress),
                Job::Rename(from, name) => ops::rename(&[(from.clone(), name.clone())]),
                Job::Undo => {
                    let undone = journal.lock().expect("journal").undo(&*bin);
                    tell.tell(News::Undone(undone));
                    continue;
                }
            };
            if matches!(job, Job::Erase(_)) {
                // Nothing can bring these back.
                outcome.entry = None;
            }
            if let Some(entry) = outcome.entry.clone() {
                if let Err(error) = journal.lock().expect("journal").push(entry) {
                    eprintln!("exoimagebrowser: the journal cannot be written: {error}");
                }
            }
            tell.tell(News::Done(job, outcome));
        }
    });
    Worker { jobs, stop }
}
