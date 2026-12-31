// What runs in the background. It tells the window through `Tell`; the window takes the news when it has time.

use super::grid::{image_of, Pixels};
use crate::decode;
use crate::describe::{self, Went};
use crate::dirs::{self, Listing};
use crate::index::alike::{Candidate, Print};
use crate::index::{self, details::Details};
use crate::names::Facts;
use crate::ops::{self, Answer, Bin, Journal, Mode, NoBin, Outcome, Progress, Question, UndoOutcome};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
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
    /// For the calendar and the map: when and where the pictures of the index were taken.
    Shots(Result<Vec<index::shots::Shot>, String>),
    /// The extension "calendar" has counted them.
    Days(Result<super::calendar::Days, String>),
    /// The extension "map" has drawn.
    Map(Box<super::map::Drawn>),
    /// Another program did something in the folder of a pane.
    Changed {
        right: bool,
    },
    Large {
        path: PathBuf,
        picture: Option<image::RgbaImage>,
        /// It was turned so many times to the right, to lie like the first one that it is compared with.
        turns: usize,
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
    /// File names that were found on the disk itself.
    Named {
        round: u64,
        /// Which of the walks this is from (search::Names).
        walk: u64,
        named: index::names::Named,
    },
    /// The numbers beside the filters.
    Counts {
        round: u64,
        counts: Vec<index::Count>,
    },
    Index(index::keeper::Status),
    IndexCopied(PathBuf, Result<(), String>),
    /// The program was started once more while its window was closed; perhaps with a folder.
    Come(Option<PathBuf>),
    /// Of what plays under the mouse; the number says for which tile.
    Frame(u64, super::playing::Frame),
    /// What is written about a picture.
    About(PathBuf, Box<About>),
    /// How bright that picture is.
    Histogram(PathBuf, Vec<f32>),
    /// The place of that picture on a small map; None: it cannot be loaded.
    SideMap(PathBuf, Option<image::RgbaImage>),
    /// JPEG files for making them smaller: how large they are, and how many were done before.
    Jpegs {
        asked: u64,
        files: Vec<PathBuf>,
        bytes: u64,
        done: usize,
    },
    /// Models that see pictures, and why there are none.
    Models(Vec<super::describing::Offered>, String),
    /// Pictures there, and those that are still to be described.
    ToDescribe {
        asked: u64,
        all: usize,
        todo: Vec<PathBuf>,
        /// English texts that are not translated yet.
        texts: usize,
    },
    Describing(Box<crate::describing::run::Progress>),
    Digikam(super::digikam::Went),
    /// How far the data for names of places is.
    Places(crate::describing::geo_load::Step),
    /// Whether the service in the internet has a key.
    Key(Result<bool, String>),
    /// The version of the last release, or why it is not known.
    Version(Result<String, String>),
    /// A password was tried with this encrypted picture.
    Password(PathBuf, Result<(), crate::sealed::Refused>),
    /// How far the setup of Ollama is.
    Ollama(super::ollama::Told),
    /// What files of this sort can be opened with.
    Programs(String, Vec<crate::programs::Program>),
    /// What there is of a comparison of models; true: that is all.
    Matrix(Box<crate::describing::matrix::Matrix>, bool),
    MatrixPictures(Vec<Option<image::RgbaImage>>),
    /// The current picture and a smaller one of it.
    Trial(PathBuf, Result<PathBuf, ops::Reason>),
    /// So many originals are gone for good.
    Purged(Result<usize, String>),
    /// Tags that many of the pictures have that are being edited.
    CommonTags(Vec<String>),
    /// What new names are made of.
    NameFacts(Vec<(PathBuf, Facts)>),
    /// The viewer sent this picture.
    Jump(PathBuf),
    /// A search from the command line.
    Search(crate::index::Search),
    /// From the system's dialog.
    Chosen(For, PathBuf),
}

/// What a folder or a program is looked for in the system's dialog for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum For {
    Target,
    /// To become a favourite folder.
    Favourite,
    /// Pictures are sorted into folders below this one.
    DateFolder,
    /// Copies without extra data go here.
    CleanCopies,
    /// The folder a copy of the index goes to.
    IndexCopy,
    /// A line of the settings, by its key (options.rs).
    Setting(String),
    /// A question for comparing models.
    MatrixQuestion,
    /// A program for the selected pictures.
    Program,
    /// The key file for an encrypted picture.
    KeyFile,
    /// Where Ollama goes, or its models.
    Ollama {
        models: bool,
    },
}

/// Shows the system's dialog; the window goes on behind it.
pub fn choose(what: For, start: PathBuf, tell: Tell) {
    let show = move || {
        let dialog = rfd::FileDialog::new();
        let program = match &what {
            For::Setting(key) => super::options::FILES.contains(&key.as_str()),
            what => matches!(what, For::MatrixQuestion | For::KeyFile | For::Program),
        };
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
    /// More that is written in the file.
    pub written: crate::fields::Written,
    /// What the model saw; true: that is written in the picture, false: it is only in the database.
    pub seen: Option<(index::Described, bool)>,
    /// A model could look at it: videos are never described, and encrypted pictures only when a password has opened them.
    pub describable: bool,
    /// There is a database for its descriptions, and it counts.
    pub has_database: bool,
    /// It lies beside the pictures: a folder may have one of its own.
    pub own_database: bool,
    /// The file was made smaller.
    pub mark: Option<ops::Mark>,
}

/// A picture somebody wants to know something about.
pub struct Asked {
    pub path: PathBuf,
    pub describe: Option<PathBuf>,
    /// Whether the database counts at all.
    pub database: bool,
}

/// Looks up what is written about a picture; only the last one that was asked for counts.
pub fn about(tell: Tell) -> Sender<Asked> {
    let (ask, asked) = channel::<Asked>();
    thread::spawn(move || {
        let mut next = None;
        while let Some(first) = next.take().or_else(|| asked.recv().ok()) {
            let Asked { path, describe, database } = asked.try_iter().last().unwrap_or(first);
            let sealed = crate::sealed::is_sealed(&path);
            if sealed && !crate::sealed::is_locked(&path) {
                // (A damaged file may trip a decoder up.)
                let _ = std::panic::catch_unwind(|| crate::sealed::learn(&path));
            }
            let inside = crate::sealed::known(&path);
            let mut details = index::details::of(&path);
            // (A damaged file may trip a reader up.)
            let more = || std::panic::catch_unwind(|| crate::fields::written(&path)).unwrap_or_default();
            let written = match &inside {
                Some(known) => known.written.clone(),
                None if sealed => Default::default(),
                None => more(),
            };
            crate::seen::only_in_file(&mut details.in_file, &written);
            // (What a database says about the others stands in the picture itself.)
            let known = match sealed {
                true => crate::describing::inside::said(&written),
                false if database => index::described(&path, describe.as_deref()),
                false => None,
            };
            let seen = crate::seen::seen(&details, &written, known);
            let mark = ops::shrink::mark_of(&path);
            let describable = crate::sealed::is_open(&path) && !crate::decode::is_video(&path);
            let has_database =
                !sealed && database && crate::describe::file_for(&path, describe.as_deref()).is_some();
            let own_database = crate::describe::file_for(&path, None).is_some();
            let about = About { details, written, seen, describable, has_database, own_database, mark };
            tell.tell(News::About(path.clone(), Box::new(about)));
            // (That takes longer: not if somebody has gone on to another picture.)
            next = asked.try_iter().last();
            if next.is_none() && !crate::decode::is_video(&path) {
                let picture =
                    std::panic::catch_unwind(|| crate::decode::thumbnail(&path, 256)).ok().flatten();
                let columns = picture.map(|picture| super::side::histogram(&picture)).unwrap_or_default();
                tell.tell(News::Histogram(path, columns));
            }
        }
    });
    ask
}

/// The date of the file, in local time.
pub fn file_day(path: &Path) -> chrono::NaiveDateTime {
    let time = std::fs::metadata(path).and_then(|meta| meta.modified()).unwrap_or(std::time::UNIX_EPOCH);
    chrono::DateTime::<chrono::Local>::from(time).naive_local()
}

/// Reads what new names are made of.
pub fn name_facts(files: Vec<PathBuf>, describe: Option<PathBuf>, tell: Tell) {
    thread::spawn(move || {
        for some in files.chunks(40) {
            let facts = some.iter().map(|path| {
                let details = index::details::of(path);
                let described = match crate::sealed::known(path) {
                    Some(known) => crate::seen::of_sealed(&known),
                    None => index::described(path, describe.as_deref()),
                };
                let described = described.unwrap_or_default();
                let day = |text: &str| crate::notes::parsed(&crate::notes::day(text)?);
                let day = details.taken.as_deref().and_then(day).or_else(|| day(&described.taken));
                let title = if details.title.is_empty() { described.title } else { details.title };
                let place = described.place.split(", ").next().unwrap_or("").to_string();
                (path.clone(), Facts { when: day.unwrap_or_else(|| file_day(path)), place, title })
            });
            tell.tell(News::NameFacts(facts.collect()));
        }
    });
}

/// Where JPEG files are looked for.
pub enum From {
    Files(Vec<PathBuf>),
    /// True: with everything below.
    Folder(PathBuf, bool),
}

/// Finds the JPEG files and counts them.
pub fn find_jpegs(from: From, exclude: Vec<String>, asked: u64, tell: Tell) {
    thread::spawn(move || {
        let mut files = Vec::new();
        match from {
            From::Files(all) => files = all,
            From::Folder(folder, below) => {
                let mut todo = vec![folder];
                while let Some(folder) = todo.pop() {
                    let Ok(listing) = dirs::list(&folder, ops::shrink::can) else { continue };
                    files.extend(listing.files.into_iter().map(|file| file.path));
                    if below {
                        let inside = listing.folders.into_iter();
                        todo.extend(inside.filter(|f| !index::is_left_out(f, &exclude) && !f.is_symlink()));
                    }
                }
            }
        }
        // (Encrypted ones only if a password opens them.)
        let opens = |file: &Path| !crate::sealed::is_sealed(file) || crate::sealed::learn(file);
        files.retain(|file| ops::shrink::can(file) && opens(file));
        files.sort();
        let bytes = files.iter().filter_map(|file| std::fs::metadata(file).ok()).map(|meta| meta.len()).sum();
        let done = files.iter().filter(|file| ops::shrink::mark_of(file).is_some()).count();
        tell.tell(News::Jpegs { asked, files, bytes, done });
    });
}

/// Makes one picture smaller for looking at it; the file itself stays as it is.
pub fn trial(path: PathBuf, rule: ops::Rule, folder: PathBuf, tell: Tell) {
    thread::spawn(move || {
        let failed = |error: io::Error| ops::Reason::Failed(error.to_string());
        let made = (|| {
            let data = crate::sealed::read(&path).map_err(ops::Reason::Failed)?;
            let rule = ops::Rule { again: true, previews: true, heic: true, ..rule };
            let new = ops::shrink::shrunk(&data, &rule).map_err(|not| match not {
                ops::shrink::Not::Left(left) => ops::Reason::Left(left),
                ops::shrink::Not::Failed(text) => ops::Reason::Failed(text),
            })?;
            // (One at a time: the last trial goes.)
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).map_err(failed)?;
            let file = folder.join(dirs::name_of(&path));
            match crate::sealed::for_disk(&path, &new).map_err(ops::Reason::Failed)? {
                Some(sealed) => {
                    std::fs::write(&file, &sealed.data).map_err(failed)?;
                    crate::sealed::written(&file, sealed, Arc::new(new));
                }
                None => std::fs::write(&file, new).map_err(failed)?,
            }
            Ok(file)
        })();
        tell.tell(News::Trial(path, made));
    });
}

/// The tags most of these pictures have, the most frequent one first. (Of very many only the first ones are read.)
pub fn common_tags(files: Vec<PathBuf>, tell: Tell) {
    thread::spawn(move || {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for path in files.iter().take(300) {
            for tag in index::details::of(path).tags {
                *counts.entry(tag.strip_prefix("AI/").unwrap_or(&tag).to_string()).or_default() += 1;
            }
        }
        let mut tags: Vec<(String, usize)> = counts.into_iter().filter(|(_, n)| *n > 1).collect();
        tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        tell.tell(News::CommonTags(tags.into_iter().take(12).map(|(tag, _)| tag).collect()));
    });
}

// ---------- large pictures ----------

/// What the preview wants, the most important one first; a new wish takes the place of the old one.
pub struct Wish {
    pub paths: Vec<PathBuf>,
    pub width: u32,
    pub height: u32,
    /// Copies that lie another way are turned like the first picture.
    pub align: bool,
}

/// What a picture looks like, for `Wish::align`.
fn looks(picture: &image::RgbaImage) -> Candidate {
    let longest = picture.width().max(picture.height()).max(1);
    let side = |n: u32| (n * 256 / longest).max(1);
    let small = image::imageops::thumbnail(picture, side(picture.width()), side(picture.height()));
    Candidate { print: Some(Print::of(&small)), pixels: Some(picture.dimensions()), ..Candidate::default() }
}

/// How often the picture has to be turned to the right (by 90 degrees) to lie like the first one, and that done.
fn aligned(first: &Candidate, picture: image::RgbaImage) -> (image::RgbaImage, usize) {
    use image::imageops::{rotate180, rotate270, rotate90};
    let turns = first.compared(&looks(&picture)).map_or(0, |(_, turns)| turns);
    let picture = match turns {
        1 => rotate90(&picture),
        2 => rotate180(&picture),
        3 => rotate270(&picture),
        _ => picture,
    };
    (picture, turns)
}

pub fn large_pictures(tell: Tell) -> Sender<Wish> {
    let (ask, asked) = channel::<Wish>();
    thread::spawn(move || {
        let mut next = asked.recv().ok();
        while let Some(wish) = next.take() {
            let mut first = None;
            for (i, path) in wish.paths.into_iter().enumerate() {
                if let Some(newer) = asked.try_iter().last() {
                    next = Some(newer);
                    break;
                }
                let read = || decode::fitting(&path, wish.width, wish.height);
                let mut picture = std::panic::catch_unwind(read).ok().flatten();
                let mut turns = 0;
                if wish.align && i == 0 {
                    first = picture.as_ref().map(looks);
                } else if let Some(first) = &first {
                    picture = picture.map(|other| {
                        let (other, turned) = aligned(first, other);
                        turns = turned;
                        other
                    });
                }
                tell.tell(News::Large { path, picture, turns });
            }
            if next.is_none() {
                next = asked.recv().ok();
            }
        }
    });
    ask
}

// ---------- copying, moving, the bin ----------

#[derive(Debug, Clone, PartialEq)]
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
    RenameMany(Vec<(PathBuf, String)>),
    /// Into folders below `base`.
    Folders {
        folders: Vec<(String, Vec<PathBuf>)>,
        base: PathBuf,
        mode: Mode,
    },
    /// What is written about pictures.
    Edit(Box<ops::Edit>),
    /// `into`: clean copies go there; None: the files themselves.
    Clean {
        files: Vec<PathBuf>,
        what: ops::Clean,
        into: Option<PathBuf>,
    },
    Shrink {
        files: Vec<PathBuf>,
        rule: ops::Rule,
    },
    /// What an extension of somebody else does with them.
    Action {
        files: Vec<PathBuf>,
        action: ops::Action,
    },
    /// The originals of the last shrinking go out of the bin for good.
    Purge,
    Undo,
}

/// The database of photo-describe: None: it is not written into; inside: where it usually is.
pub type Describe = Arc<Mutex<Option<Option<PathBuf>>>>;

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
    describe: Describe,
    tell: Tell,
) -> Worker {
    let (jobs, todo) = channel::<Job>();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    thread::spawn(move || {
        loop {
            let job = match todo.recv_timeout(Duration::from_secs(60)) {
                Ok(job) => job,
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    // What had to wait for photo-describe.
                    let usual = describe.lock().expect("describe").clone().flatten();
                    if let Some(Err(error)) = usual.map(|file| describe::catch_up(&file)) {
                        eprintln!("exoimagebrowser: {error}");
                    }
                    continue;
                }
            };
            let database = describe.lock().expect("describe").clone();
            // What is known about the pictures goes along; if that does not work, the files are right all the same.
            let follow = |steps: &[ops::Back], back: bool| {
                let went = database.as_ref().map(|usual| describe::follow(usual.as_deref(), steps, back));
                match went {
                    Some(Err(error)) => {
                        eprintln!("exoimagebrowser: {error}");
                        false
                    }
                    went => matches!(went, Some(Ok(Went::Waiting))),
                }
            };
            stopped.store(false, Ordering::Relaxed);
            tell.tell(News::Started(job.clone()));
            let progress = |p: Progress| tell.tell(News::Progress(p));
            let ask = |question: &Question| {
                let (answer, answered) = channel();
                let (coming, there) = (Side::of(&question.from), Side::of(&question.there));
                tell.tell(News::Question { question: question.clone(), coming, there, answer });
                answered.recv().unwrap_or((Answer::Cancel, true))
            };
            let mut outcome = match &job {
                Job::Transfer { files, dest, mode } => {
                    copying.store(index::keeper::is_copying(files, dest, *mode), Ordering::Relaxed);
                    let outcome = ops::run(files, dest, *mode, &*bin, ask, &stopped, progress);
                    copying.store(false, Ordering::Relaxed);
                    outcome
                }
                Job::Bin(files) => ops::to_bin(files, &*bin, &stopped, progress),
                Job::Erase(files) => ops::to_bin(files, &NoBin, &stopped, progress),
                Job::Rename(from, name) => ops::rename(&[(from.clone(), name.clone())]),
                Job::RenameMany(names) => ops::rename(names),
                Job::Folders { folders, base, mode } => {
                    let files: Vec<PathBuf> = folders.iter().flat_map(|(_, files)| files.clone()).collect();
                    copying.store(index::keeper::is_copying(&files, base, *mode), Ordering::Relaxed);
                    let outcome = ops::into_folders(folders, base, *mode, &*bin, ask, &stopped, progress);
                    copying.store(false, Ordering::Relaxed);
                    outcome
                }
                Job::Edit(edit) => {
                    let edit = ops::Edit {
                        into_database: edit.into_database && database.is_some(),
                        ..(**edit).clone()
                    };
                    ops::edit(&edit, database.clone().flatten().as_deref(), &stopped, progress)
                }
                Job::Clean { files, what, into } => {
                    ops::clean(files, *what, into.as_deref(), &*bin, &stopped, progress)
                }
                Job::Shrink { files, rule } => ops::shrink(files, rule, &*bin, &stopped, progress),
                Job::Action { files, action } => ops::act(files, action, &stopped, progress),
                Job::Purge => {
                    let count = journal.lock().expect("journal").purge_last(&*bin);
                    tell.tell(News::Purged(count.map_err(|error| error.to_string())));
                    continue;
                }
                Job::Undo => {
                    let undone = journal.lock().expect("journal").undo(&*bin);
                    if let Some(undone) = &undone {
                        follow(&undone.entry.steps, true);
                    }
                    tell.tell(News::Undone(undone));
                    continue;
                }
            };
            if matches!(job, Job::Erase(_)) {
                // Nothing can bring these back.
                outcome.entry = None;
            }
            if let Some(entry) = outcome.entry.clone() {
                outcome.waiting |= follow(&entry.steps, false);
                if let Err(error) = journal.lock().expect("journal").push(entry) {
                    eprintln!("exoimagebrowser: the journal cannot be written: {error}");
                }
            }
            tell.tell(News::Done(job, outcome));
        }
    });
    Worker { jobs, stop }
}
