// Goes through the pictures of a folder and lets a model describe them, for weeks if need be: what is done and has not changed
// is left out, so it can be stopped at any time and goes on where it was. A picture that cannot be described stops nobody.

use super::translate::{Text, Translator, Words};
use super::{answer, ask, geo::Geo, goals, inside, labels, series, store::Described, store::Store};
use crate::ai::ollama;
use crate::ai::server::{Kind, Model, Question, Server};
use crate::{decode, describe, index::details, sealed};
use exoimage_core::setup::{ollama::ADDRESS, running::answers};
use image::codecs::jpeg::JpegEncoder;
use image::{imageops, GrayImage, RgbaImage};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Smaller files are icons and the like (as in the script).
const SMALLEST: u64 = 30 * 1024;
/// While the model has one picture, the next one is made ready.
const AT_ONCE: usize = 2;
/// After so many failures without one success something else is wrong: the server is gone, the model does not fit.
const TOO_MANY: usize = 10;

/// Which pictures it is about.
#[derive(Debug, Clone, Default)]
pub struct Scope {
    /// Folders, or single pictures.
    pub places: Vec<PathBuf>,
    /// With the folders inside.
    pub below: bool,
}

impl Scope {
    pub fn holds(&self, path: &Path) -> bool {
        let inside =
            |place: &PathBuf| if self.below { path.starts_with(place) } else { path.parent() == Some(place) };
        self.places.iter().any(|place| place == path || inside(place))
    }
}

/// The texts into another language when all pictures are described.
#[derive(Debug, Clone)]
pub struct Translation {
    pub kind: Kind,
    pub url: String,
    pub model: Model,
    /// "hu", "de"
    pub to: String,
}

/// So many pictures in one question for the translation.
const TEXTS: usize = 10;

#[derive(Debug, Clone)]
pub struct Job {
    pub scope: Scope,
    pub translation: Option<Translation>,
    /// Databases with the names of places; the first one that is there.
    pub places: Vec<PathBuf>,
    /// Tags and descriptions beside the files, for KDE.
    pub kde: bool,
    /// And in the pictures themselves.
    pub files: bool,
    pub rights: goals::Rights,
    pub todo: Vec<PathBuf>,
    pub database: PathBuf,
    pub model: Model,
    /// The longer side of what the model gets; 0: as it is.
    pub side: u32,
    /// Files of the user instead of the usual texts.
    pub question: Option<String>,
    pub system: Option<String>,
    /// Also those that are known: the model looks at every one.
    pub again: bool,
    /// The Ollama that was set up by us, if it may start by itself: its folder, and that of its models.
    pub ollama: Option<(PathBuf, PathBuf)>,
}

impl Job {
    /// Our Ollama has ended meanwhile (the viewer had started it, and was closed): it starts again. True: now it answers.
    fn wake(&self) -> bool {
        let gone = |_: &&(PathBuf, PathBuf)| !answers(ADDRESS);
        let ours = self.ollama.as_ref().filter(gone);
        ours.is_some_and(|(folder, models)| ollama::make_sure(folder, models).is_ok())
    }
}

/// What the numbers are about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Describing,
    Translating,
    ForKde,
    IntoFiles,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub done: usize,
    pub failed: usize,
    pub all: usize,
    /// Seconds from now on; None: not known yet.
    pub left: Option<f64>,
    pub last: PathBuf,
    pub title: String,
    pub description: String,
    /// photo-describe is writing: it has to wait.
    pub waiting: bool,
    pub paused: bool,
    pub ended: bool,
    pub phase: Phase,
    /// Pictures that were described before that.
    pub described: usize,
    /// It has ended, and nothing was left out.
    pub whole: bool,
    /// Why it has ended before its time.
    pub error: String,
}

const GO: u8 = 0;
const PAUSE: u8 = 1;
const STOP: u8 = 2;

/// The switch of a run.
#[derive(Clone, Default)]
pub struct Switch(Arc<AtomicU8>);

impl Switch {
    pub fn pause(&self, on: bool) {
        // (Stopped stays stopped.)
        let (from, to) = if on { (GO, PAUSE) } else { (PAUSE, GO) };
        let _ = self.0.compare_exchange(from, to, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.0.store(STOP, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed) == STOP
    }

    pub fn paused(&self) -> bool {
        self.0.load(Ordering::Relaxed) == PAUSE
    }
}

fn mtime(path: &Path) -> Option<i64> {
    let time = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// All pictures below, and those of them that are still to be described. `again`: all of them.
/// Not through links, hidden folders and the small pictures of a NAS. Encrypted ones only if a password opens them.
pub fn look(scope: &Scope, database: &Path, again: bool, stop: &Switch) -> (usize, Vec<PathBuf>) {
    let mut all = Vec::new();
    let mut todo: Vec<PathBuf> = scope.places.clone();
    while let Some(place) = todo.pop() {
        if stop.stopped() {
            return (0, vec![]);
        }
        if place.is_file() {
            all.push(place);
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&place) else { continue };
        for entry in entries.flatten() {
            let (Ok(kind), path) = (entry.file_type(), entry.path()) else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir() && scope.below && !name.starts_with('.') && name != "@eaDir" {
                todo.push(path);
            } else if kind.is_file()
                && is_wanted(&path)
                && entry.metadata().is_ok_and(|meta| meta.len() > SMALLEST)
            {
                all.push(path);
            }
        }
    }
    all.retain(|path| !stop.stopped() && (!sealed::is_sealed(path) || sealed::learn(path)));
    all.sort();
    let known = if again || !database.is_file() {
        None
    } else {
        Store::open_to_read(database).and_then(|store| store.done()).ok()
    };
    let known = known.unwrap_or_default();
    let is_done = |path: &Path| {
        // (What is said about an encrypted one stands only in itself.)
        if sealed::is_sealed(path) {
            return !again
                && sealed::known(path).is_some_and(|known| crate::seen::of_sealed(&known).is_some());
        }
        known.contains_key(path) && known.get(path).copied() == mtime(path)
    };
    let left = all.iter().filter(|path| !is_done(path));
    (all.len(), left.cloned().collect())
}

/// Pictures a camera or a phone makes; no RAW (as in the script: there is a JPEG beside most of them), no drawings.
fn is_wanted(path: &Path) -> bool {
    let inside = sealed::name_inside(path);
    let path = inside.as_deref().unwrap_or(path);
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "tif", "tiff"].contains(&ending.as_str())
}

struct Shared<'a> {
    job: &'a Job,
    server: &'a Server,
    question: String,
    system: String,
    left: Mutex<VecDeque<PathBuf>>,
    state: Mutex<State>,
    switch: &'a Switch,
    tell: &'a (dyn Fn(Progress) + Sync),
}

struct State {
    store: Store,
    /// What is said about encrypted pictures, until it stands in them.
    sealed: Store,
    progress: Progress,
    /// The time each of the last pictures took from one to the next.
    pace: VecDeque<f64>,
    last: Instant,
    in_a_row: usize,
}

/// Runs until all are done or it is stopped; `tell` hears of every picture.
pub fn run(job: &Job, server: &Server, switch: &Switch, tell: &(dyn Fn(Progress) + Sync)) {
    let progress = Progress { all: job.todo.len(), ..Progress::default() };
    let stores = Store::open(&job.database).and_then(|store| Ok((store, Store::in_memory()?)));
    let (store, sealed) = match stores {
        Ok(stores) => stores,
        Err(error) => return tell(Progress { ended: true, error: error.to_string(), ..progress }),
    };
    let shared = Shared {
        job,
        server,
        question: ask::question(job.question.as_deref()),
        system: job.system.as_deref().map(ask::of_file).unwrap_or_default(),
        left: Mutex::new(job.todo.iter().cloned().collect()),
        state: Mutex::new(State {
            store,
            sealed,
            progress,
            pace: VecDeque::new(),
            last: Instant::now(),
            in_a_row: 0,
        }),
        switch,
        tell,
    };
    std::thread::scope(|all| {
        for _ in 0..AT_ONCE.min(job.todo.len()) {
            all.spawn(|| shared.work());
        }
    });
    shared.say(|progress| progress.described = progress.done);
    shared.finish();
    shared.translate();
    shared.goals();
    // (What the user has written in the meantime.)
    let _ = describe::catch_up(&job.database);
    shared.say(|progress| (progress.ended, progress.whole) = (true, !switch.stopped()));
}

impl Shared<'_> {
    /// What needs no model: names of places, and pictures that were taken in one go.
    fn finish(&self) {
        if self.switch.stopped() {
            return;
        }
        let Some(_alone) = self.alone() else { return };
        let mut state = self.state.lock().expect("describing");
        if let Some(geo) = Geo::open(&self.job.places) {
            let named = state.store.name_places(&geo, |path| self.job.scope.holds(path));
            if let Err(error) = named.and_then(|_| state.sealed.name_places(&geo, |_| true)) {
                eprintln!("exoimagebrowser: places: {error}");
            }
        }
        if let Err(error) = series::update(state.store.db()) {
            eprintln!("exoimagebrowser: series: {error}");
        }
    }

    /// The places and the translation, into the encrypted pictures.
    fn seal(&self) {
        let all = self.state.lock().expect("describing").sealed.done().unwrap_or_default();
        for path in all.keys() {
            if !self.may_go_on() {
                return;
            }
            let mut state = self.state.lock().expect("describing");
            if let Err(why) = inside::write(&mut state.sealed, path, &self.rights()) {
                eprintln!("exoimagebrowser: {}: {why}", path.display());
            }
        }
    }

    /// Whose name goes into the pictures; only if anything is to be written into pictures.
    fn rights(&self) -> goals::Rights {
        if self.job.files {
            self.job.rights.clone()
        } else {
            goals::Rights::default()
        }
    }

    fn goals(&self) {
        self.seal();
        for (wanted, files) in [(self.job.kde && cfg!(target_os = "linux"), false), (self.job.files, true)] {
            if !wanted || self.switch.stopped() {
                continue;
            }
            let rows = {
                let mut state = self.state.lock().expect("describing");
                goals::waiting(state.store.db(), files.then_some(&self.job.rights), |path| {
                    self.job.scope.holds(path)
                })
                .unwrap_or_default()
            };
            if rows.is_empty() {
                continue;
            }
            self.say(|now| {
                now.phase = if files { Phase::IntoFiles } else { Phase::ForKde };
                (now.done, now.failed, now.all, now.left) = (0, 0, rows.len(), None);
            });
            let mut told = Instant::now();
            for row in &rows {
                if !self.may_go_on() {
                    return;
                }
                let Some(alone) = self.alone() else { return };
                let mut state = self.state.lock().expect("describing");
                let went = if files {
                    goals::to_file(state.store.db(), row, &self.job.rights, None)
                } else {
                    goals::to_kde(state.store.db(), row)
                };
                match went {
                    Ok(goals::Gone::Written) => state.progress.done += 1,
                    // (This disk has no place for it.)
                    Ok(goals::Gone::Nowhere) => break,
                    Ok(goals::Gone::Failed(why)) => {
                        eprintln!("exoimagebrowser: {}: {why}", row.path);
                        state.progress.failed += 1;
                    }
                    Err(error) => {
                        eprintln!("exoimagebrowser: {}: {error}", row.path);
                        state.progress.failed += 1;
                    }
                }
                state.progress.waiting = false;
                drop((state, alone));
                if told.elapsed() > Duration::from_millis(200) {
                    told = Instant::now();
                    self.say(|_| {});
                }
            }
            self.say(|_| {});
        }
    }

    fn translate(&self) {
        let Some(wish) = &self.job.translation else { return };
        if self.switch.stopped() {
            return;
        }
        let (texts, sealed) = {
            let state = self.state.lock().expect("describing");
            let texts = state.store.to_translate(|path| self.job.scope.holds(path)).unwrap_or_default();
            (texts, state.sealed.to_translate(|_| true).unwrap_or_default())
        };
        let all = texts.len() + sealed.len();
        if all == 0 {
            return;
        }
        self.say(|now| {
            (now.phase, now.done, now.failed, now.all, now.left) = (Phase::Translating, 0, 0, all, None);
        });
        for (texts, keeps) in [(texts, true), (sealed, false)] {
            if texts.is_empty() || self.switch.stopped() {
                continue;
            }
            if let Err(why) = self.translated(wish, &texts, keeps) {
                if !self.switch.stopped() {
                    eprintln!("exoimagebrowser: translating: {why}");
                    self.switch.stop();
                    self.say(|now| now.error = why);
                }
            }
        }
    }

    /// `keeps`: new words go into the file of the dictionary.
    fn translated(&self, wish: &Translation, texts: &[Text], keeps: bool) -> Result<(), String> {
        let server = Server::new(wish.kind, &wish.url, self.server.farthest())?;
        let mut words = Words::open(&self.job.database, &wish.to).map_err(|error| error.to_string())?;
        words.keeps = keeps;
        let translator =
            Translator { server: &server, model: &wish.model, to: &wish.to, switch: self.switch };
        let (start, mut paused, mut done, mut in_a_row) = (Instant::now(), Duration::ZERO, 0, 0);
        for part in texts.chunks(TEXTS) {
            let before = Instant::now();
            if !self.may_go_on() {
                return Ok(());
            }
            paused += before.elapsed();
            let new = match self.asked(|| translator.all(part, &mut words, TEXTS)) {
                Ok(new) => {
                    in_a_row = 0;
                    new
                }
                Err(why) if self.switch.stopped() || in_a_row >= 2 => return Err(why),
                Err(why) => {
                    // (It comes again the next time.)
                    eprintln!("exoimagebrowser: translating: {why}");
                    in_a_row += 1;
                    vec![None; part.len()]
                }
            };
            done += part.len();
            let Some(alone) = self.alone() else { return Ok(()) };
            let mut state = self.state.lock().expect("describing");
            for (text, new) in part.iter().zip(&new) {
                let store = if keeps { &mut state.store } else { &mut state.sealed };
                let kept = new.as_ref().is_some_and(|new| store.keep_translated(text, new, &wish.to).is_ok());
                if kept {
                    state.progress.done += 1;
                } else {
                    state.progress.failed += 1;
                }
            }
            drop(alone);
            if let Some((text, new)) = part.iter().zip(new).rev().find_map(|(text, new)| Some((text, new?))) {
                state.progress.last = PathBuf::from(&text.path);
                (state.progress.title, state.progress.description) = (new.title, new.description);
            }
            let took = (start.elapsed() - paused.min(start.elapsed())).as_secs_f64();
            state.progress.left = Some(took / done as f64 * (texts.len() - done) as f64);
            state.progress.waiting = false;
            drop(state);
            self.say(|_| {});
        }
        Ok(())
    }

    fn say(&self, change: impl FnOnce(&mut Progress)) {
        let progress = {
            let mut state = self.state.lock().expect("describing");
            change(&mut state.progress);
            state.progress.clone()
        };
        (self.tell)(progress);
    }

    /// False: it is stopped.
    fn may_go_on(&self) -> bool {
        let mut told = false;
        while self.switch.paused() {
            if !told {
                self.say(|progress| progress.paused = true);
                told = true;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        if told {
            self.state.lock().expect("describing").last = Instant::now();
            self.say(|progress| progress.paused = false);
        }
        !self.switch.stopped()
    }

    fn work(&self) {
        while self.may_go_on() {
            let Some(path) = self.left.lock().expect("describing").pop_front() else { return };
            // A damaged file may trip a decoder up.
            let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match self.known(&path) {
                Some(done) => done.map(|()| None),
                None => self.asked(|| self.describe(&path)).map(Some),
            }));
            let one = one.unwrap_or_else(|_| Err("the picture cannot be read".into()));
            if self.switch.stopped() {
                return;
            }
            let failed = match one {
                Ok(Some(one)) => self.keep(&one).err(),
                Ok(None) => None,
                Err(why) => Some(why),
            };
            if let Some(why) = failed {
                eprintln!("exoimagebrowser: {}: {why}", path.display());
                let mut state = self.state.lock().expect("describing");
                state.in_a_row += 1;
                state.progress.failed += 1;
                if state.in_a_row >= TOO_MANY {
                    state.progress.error = why;
                    self.switch.stop();
                }
                drop(state);
                self.say(|_| {});
            }
        }
    }

    /// Pictures that need no model: one that was described under another name, and one that has the texts in itself. None:
    /// it is none of these.
    fn known(&self, path: &Path) -> Option<Result<(), String>> {
        if self.job.again || sealed::is_sealed(path) {
            return None;
        }
        let time = mtime(path)?;
        let hash = content_hash(path).unwrap_or_default();
        if !hash.is_empty() {
            let alone = self.alone()?;
            let mut state = self.state.lock().expect("describing");
            let done = state.store.take_over(path, time, &hash).unwrap_or(false);
            if done {
                state.progress.done += 1;
                state.progress.last = path.into();
                (state.progress.title, state.progress.description) = Default::default();
                // (No time of a model.)
                state.last = Instant::now();
            }
            drop((state, alone));
            if done {
                self.say(|_| {});
                return Some(Ok(()));
            }
        }
        let details = details::read(path);
        let tags: Vec<String> =
            details.tags.iter().filter_map(|tag| tag.strip_prefix("AI/")).map(str::to_string).collect();
        if tags.is_empty() {
            return None;
        }
        let answer =
            answer::Answer { title: details.title, description: details.description, ..Default::default() };
        let picture = decode::fitting(path, 1024, 1024)?;
        // (The words of the script for such a picture: it knows it by them.)
        let mut one = put_together(path, time, "(a képből)", 0.0, answer, &picture);
        (one.tags, one.hash) = (tags, hash);
        Some(self.keep(&one))
    }

    /// A second time if there was only nobody to ask.
    fn asked<T>(&self, mut ask: impl FnMut() -> Result<T, String>) -> Result<T, String> {
        match ask() {
            Err(_) if !self.switch.stopped() && self.job.wake() => ask(),
            said => said,
        }
    }

    fn describe(&self, path: &Path) -> Result<Described, String> {
        let start = Instant::now();
        let time = mtime(path).ok_or("the file is gone")?;
        let side = if self.job.side == 0 { u32::MAX } else { self.job.side };
        let picture = decode::fitting(path, side, side).ok_or("the picture cannot be read")?;
        let file = jpeg_of(&picture, if self.job.side == 0 { 95 } else { 85 })?;
        let question = Question {
            model: &self.job.model,
            system: &self.system,
            text: &self.question,
            picture: Some(&file),
            schema: Some(ask::schema()),
            temperature: 0.1,
            context: ask::context(self.job.side),
            answer: ask::ANSWER,
        };
        let mut said = String::new();
        let asked = self.server.ask(&question, &mut |piece| {
            said.push_str(piece);
            if self.switch.stopped() {
                Err("stopped".into())
            } else {
                Ok(())
            }
        });
        // (An answer that became too long may still be good for something.)
        let answer = match (asked, answer::read(&said)) {
            (Ok(()), None) => return Err("the model gave no description".into()),
            (Err(why), None) => return Err(why),
            (Err(why), Some(_)) if why != crate::ai::server::TOO_LONG => return Err(why),
            (_, Some(answer)) => answer,
        };
        let mut one =
            put_together(path, time, &self.job.model.name, start.elapsed().as_secs_f64(), answer, &picture);
        if !sealed::is_sealed(path) {
            one.hash = content_hash(path).unwrap_or_default();
        }
        Ok(one)
    }

    /// Only as long as it is written: the script, and the user in the window, get their turn, too. None: it is stopped, or
    /// the folder cannot be written into.
    fn alone(&self) -> Option<describe::Alone> {
        let mut told = false;
        loop {
            match describe::lock(&self.job.database).ok()? {
                Some(alone) => return Some(alone),
                None if self.switch.stopped() => return None,
                None => {
                    if !told {
                        self.say(|progress| progress.waiting = true);
                        told = true;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
    }

    fn keep(&self, one: &Described) -> Result<(), String> {
        let mut state = if sealed::is_sealed(&one.path) {
            let mut state = self.state.lock().expect("describing");
            state.sealed.keep(one).map_err(|error| error.to_string())?;
            // (At once: the run may be stopped before its end.)
            inside::write(&mut state.sealed, &one.path, &self.rights())?;
            state
        } else {
            let Some(alone) = self.alone() else {
                let stopped = self.switch.stopped();
                return if stopped { Ok(()) } else { Err("the database cannot be written".into()) };
            };
            let mut state = self.state.lock().expect("describing");
            state.store.keep(one).map_err(|error| error.to_string())?;
            drop(alone);
            state
        };
        state.in_a_row = 0;
        let pace = state.last.elapsed().as_secs_f64();
        state.last = Instant::now();
        state.pace.push_back(pace);
        if state.pace.len() > 50 {
            state.pace.pop_front();
        }
        // The first one has loaded the model, too.
        let some: Vec<f64> = state.pace.iter().skip(usize::from(state.pace.len() > 1)).copied().collect();
        let mean = some.iter().sum::<f64>() / some.len() as f64;
        let progress = &mut state.progress;
        progress.done += 1;
        progress.waiting = false;
        progress.left = Some(
            mean * (progress.all - progress.done - progress.failed.min(progress.all - progress.done)) as f64,
        );
        progress.last = one.path.clone();
        progress.title = one.answer.title.clone();
        progress.description = one.answer.description.clone();
        drop(state);
        self.say(|_| {});
        Ok(())
    }
}

/// What the picture itself is, without the texts in the file: the number that exiftool gives it, which the script keeps, too.
/// None: there is no exiftool.
fn content_hash(path: &Path) -> Option<String> {
    static TOOL: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
        let name = format!("exiftool{}", std::env::consts::EXE_SUFFIX);
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|folder| folder.join(&name))
            .find(|file| file.is_file())
    });
    let mut command = std::process::Command::new(TOOL.as_ref()?);
    command.args(["-q", "-q", "-m", "-s3", "-ImageDataHash"]).arg(std::path::absolute(path).ok()?);
    let said = crate::video::run(&mut command, Duration::from_secs(30))?;
    let said = String::from_utf8(said).ok()?.trim().to_string();
    (said.len() >= 32 && said.bytes().all(|b| b.is_ascii_hexdigit())).then_some(said)
}

pub(super) fn jpeg_of(picture: &RgbaImage, quality: u8) -> Result<Vec<u8>, String> {
    // (What can be seen through is white: a model knows no holes.)
    let flat = image::RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [r, g, b, a] = picture.get_pixel(x, y).0.map(u32::from);
        image::Rgb([r, g, b].map(|c| ((c * a + 255 * (255 - a) + 127) / 255) as u8))
    });
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality)
        .encode_image(&flat)
        .map_err(|error| error.to_string())?;
    Ok(file)
}

fn put_together(
    path: &Path,
    mtime: i64,
    model: &str,
    seconds: f64,
    mut answer: answer::Answer,
    picture: &RgbaImage,
) -> Described {
    let details = details::of(path);
    let name = crate::dirs::name_of(path);
    let (taken, taken_from) = match (details.taken, labels::day_in(&name)) {
        (Some(taken), _) => (taken, "exif"),
        (None, Some(taken)) => (taken, "filename"),
        _ => (String::new(), ""),
    };
    if labels::is_screenshot(path) && matches!(answer.kind.as_str(), "" | "photo") {
        answer.kind = "screenshot".into();
    }
    let gray = imageops::grayscale(&imageops::thumbnail(
        picture,
        picture.width().min(1024),
        picture.height().min(1024),
    ));
    let measured = measure(&gray);
    if let Some([_, bright, _]) = measured {
        let mut also = |issue: &str| {
            if !answer.issues.iter().any(|known| known == issue) {
                answer.issues.push(issue.into());
            }
        };
        if bright < 0.08 {
            also("too_dark");
        } else if bright > 0.95 {
            also("overexposed");
        }
    }
    let south = details.gps.is_some_and(|(lat, _)| lat < 0.0);
    let tags = labels::all(&answer, &taken, south, &answer.location);
    // (What the script itself has written into the file stands below "AI/".)
    let own_words = details.tags.iter().filter(|tag| !tag.starts_with("AI/") && !tag.starts_with("AI|"));
    let own_words =
        own_words.filter_map(|tag| tag.rsplit(['/', '|']).next()).map(|tag| tag.replace(';', " ")).collect();
    Described {
        path: path.into(),
        mtime,
        model: model.into(),
        seconds,
        tags,
        own_words,
        taken,
        taken_from: taken_from.into(),
        gps: details.gps,
        camera: details.camera.unwrap_or_default(),
        measured,
        dhash: dhash(&gray),
        hash: String::new(),
        answer,
    }
}

/// Sharpness (how much the picture differs from its neighbourhood), brightness, contrast, 0 to 1.
fn measure(gray: &GrayImage) -> Option<[f64; 3]> {
    let (width, height) = gray.dimensions();
    if width < 3 || height < 3 {
        return None;
    }
    let spread = |values: &mut dyn Iterator<Item = f64>| {
        let (mut count, mut sum, mut squares) = (0.0, 0.0, 0.0);
        for value in values {
            (count, sum, squares) = (count + 1.0, sum + value, squares + value * value);
        }
        let mean = sum / count;
        (mean, (squares / count - mean * mean).max(0.0).sqrt())
    };
    let at = |x: u32, y: u32| f64::from(gray.get_pixel(x, y).0[0]) / 255.0;
    let (bright, contrast) = spread(&mut gray.pixels().map(|pixel| f64::from(pixel.0[0]) / 255.0));
    let edges = (1..height - 1).flat_map(|y| (1..width - 1).map(move |x| (x, y))).map(|(x, y)| {
        let around: f64 = (0..9).filter(|n| *n != 4).map(|n| at(x + n % 3 - 1, y + n / 3 - 1)).sum();
        (at(x, y) - around / 8.0).clamp(0.0, 1.0)
    });
    let (_, sharp) = spread(&mut edges.into_iter());
    Some([sharp, bright, contrast].map(|value| (value * 1e5).round() / 1e5))
}

/// The fingerprint of the script (img_dhash): 9 x 8 gray pixels, each compared with the next one.
fn dhash(gray: &GrayImage) -> String {
    let small = imageops::resize(gray, 9, 8, imageops::FilterType::Lanczos3);
    let row = |y: u32| {
        (0..8)
            .fold(0u8, |bits, x| bits << 1 | u8::from(small.get_pixel(x, y).0 < small.get_pixel(x + 1, y).0))
    };
    (0..8).map(|y| format!("{:02x}", row(y))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::net::Place;
    use crate::ai::server::tests::{model, serve};
    use crate::ops::testing::Temp;
    use serde_json::{json, Value};

    fn picture(dir: &Temp, name: &str, seed: u32) -> PathBuf {
        let path = dir.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let noise = |x: u32, y: u32| ((x * 7919 + y * 104_729 + seed * 31) % 251) as u8;
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([noise(x, y), noise(y, x), 90]))
            .save(&path)
            .unwrap();
        path
    }

    fn said(text: &str) -> String {
        json!({ "message": { "content": text }, "done": true, "done_reason": "stop" }).to_string()
    }

    fn told(job: &Job, url: &str, switch: &Switch) -> Vec<Progress> {
        let server = Server::new(Kind::Ollama, url, Place::Here).unwrap();
        let all = Mutex::new(Vec::new());
        run(job, &server, switch, &|progress| all.lock().unwrap().push(progress));
        all.into_inner().unwrap()
    }

    #[test]
    fn a_folder_is_described_and_goes_on_later() {
        let dir = Temp::new();
        let a = picture(&dir, "in/IMG_20240715_140322.png", 1);
        let b = picture(&dir, "in/deep/b.png", 2);
        picture(&dir, "in/.hidden/c.png", 3);
        dir.file("in/small.png", b"x");
        let database = dir.path("d/photos.db");
        let scope = Scope { places: vec![dir.path("in")], below: true };
        let go = Switch::default();
        assert_eq!(look(&scope, &database, false, &go), (2, vec![a.clone(), b.clone()]));
        let answer = json!({ "title": "A dog", "description": "A dog runs.", "tags": ["dog"], "quality": "good", "issues": [],
            "categories": ["beach"], "kind": "photo", "people": 0, "text": "", "sensitive": [], "location": "" });
        let (url, asked) = serve(vec![("/api/chat", said(&answer.to_string()))]);
        let job = |todo: Vec<PathBuf>| Job {
            scope: Scope::default(),
            translation: None,
            places: vec![],
            kde: false,
            files: false,
            rights: goals::Rights::default(),
            todo,
            database: database.clone(),
            model: model("eyes"),
            side: 128,
            question: None,
            system: Some("# note\nBe kind.".into()),
            again: false,
            ollama: None,
        };
        let news = told(&job(vec![a.clone(), b.clone()]), &url, &go);
        let last = news.last().unwrap();
        assert_eq!((last.done, last.failed, last.ended, last.error.as_str()), (2, 0, true, ""));
        assert!(news.iter().any(|one| one.title == "A dog" && one.left.is_some()));
        let row = describe::read(&database, &a).unwrap();
        assert_eq!(row["tags"].as_deref(), Some("dog;quality: good;beach;2024;july;summer"));
        assert_eq!(row["date_src"].as_deref(), Some("filename"));
        // What the model has got: small, the question, the form.
        let (_, body) = asked.lock().unwrap()[0].clone();
        assert_eq!(
            (body["messages"][0]["content"].as_str(), body["think"].as_bool()),
            (Some("Be kind."), Some(false))
        );
        use base64::Engine;
        let sent = body["messages"][1]["images"][0].as_str().unwrap();
        let sent = base64::engine::general_purpose::STANDARD.decode(sent).unwrap();
        assert_eq!(image::load_from_memory(&sent).unwrap().width(), 128);
        assert!(body["format"]["properties"]["location"].is_object());
        // Nothing left; a changed file, or all of them, once more.
        assert_eq!(look(&scope, &database, false, &go), (2, vec![]));
        assert_eq!(look(&scope, &database, true, &go).1.len(), 2);
        let later = std::time::SystemTime::now() + Duration::from_secs(100);
        std::fs::File::options().write(true).open(&b).unwrap().set_modified(later).unwrap();
        assert_eq!(look(&scope, &database, false, &go).1, [b]);
    }

    #[test]
    fn described_and_translated() {
        let dir = Temp::new();
        let files = vec![picture(&dir, "in/a.png", 1), picture(&dir, "in/b.png", 2)];
        let answer = |title: &str| {
            json!({ "title": title, "description": "A lynx sits in the snow.", "tags": ["lynx", "winter day"], "quality": "good",
                "categories": ["snow"], "location": "" })
        };
        let tags = json!({ "items": [{ "source": "winter day", "translation": "Téli nap." }] });
        // (The second one comes back in English: it is asked for by itself.)
        let items = json!({ "items": [
            { "id": 0, "title": "Egy hiúz", "description": "Egy hiúz ül a hóban." },
            { "id": 1, "title": "A lynx", "description": "A lynx sits in the snow." },
        ]});
        let (url, asked) = serve(vec![
            ("/api/chat", said(&answer("A lynx").to_string())),
            ("/api/chat", said(&answer("A lynx").to_string())),
            ("/api/chat", said(&tags.to_string())),
            ("/api/chat", said(&items.to_string())),
            ("/api/chat", said("Hiúz")),
            ("/api/chat", said("Egy hiúz a hóban ül.")),
        ]);
        let database = dir.path("d/photos.db");
        std::fs::create_dir_all(dir.path("d")).unwrap();
        // The user has changed a word: it stays, and the texts get it, too.
        std::fs::write(dir.path("d/translate-en-hu.tsv"), "# mine\nlynx\thiúz\n").unwrap();
        let scope = Scope { places: vec![dir.path("in")], below: true };
        let translation =
            Translation { kind: Kind::Ollama, url: url.clone(), model: model("words"), to: "hu".into() };
        let job = Job {
            scope,
            translation: Some(translation),
            places: vec![],
            kde: true,
            files: true,
            rights: goals::Rights::default(),
            todo: files.clone(),
            database: database.clone(),
            model: model("eyes"),
            side: 64,
            question: None,
            system: None,
            again: false,
            ollama: None,
        };
        let news = told(&job, &url, &Switch::default());
        let last = news.last().unwrap();
        assert_eq!(
            (last.phase, last.described, last.done, last.failed, last.whole),
            (Phase::IntoFiles, 2, 2, 0, true),
            "{last:?}"
        );
        let row = describe::read(&database, &files[0]).unwrap();
        assert_eq!((row["lang"].as_deref(), row["lang2"].as_deref()), (Some("hu"), Some("en")));
        assert_eq!(row["description"].as_deref(), Some("Egy hiúz ül a hóban."));
        assert_eq!(row["tags"].as_deref(), Some("hiúz;téli nap;minőség: jó;hó"));
        assert_eq!(row["tags2"].as_deref(), Some("lynx;winter day;quality: good;snow"));
        let row = describe::read(&database, &files[1]).unwrap();
        assert_eq!(
            (row["title"].as_deref(), row["description"].as_deref()),
            (Some("Hiúz"), Some("Egy hiúz a hóban ül."))
        );
        let words = std::fs::read_to_string(dir.path("d/translate-en-hu.tsv")).unwrap();
        assert_eq!(words, "# mine\nlynx\thiúz\nwinter day\ttéli nap\n");
        let question = asked.lock().unwrap()[3].1["messages"][0]["content"].as_str().unwrap().to_string();
        assert!(
            question.contains("lynx = hiúz") && question.contains("English to Hungarian translator"),
            "{question}"
        );
        // In the picture itself, too; and it is not another one because of that.
        let inside = crate::notes::Values::of_file(&files[0]);
        assert_eq!(inside.description.as_deref(), Some("Egy hiúz ül a hóban."));
        let tags = inside.tags.unwrap();
        assert!(tags.contains(&"AI/hiúz".to_string()) && !tags.contains(&"hiúz".to_string()), "{tags:?}");
        assert_eq!(look(&job.scope, &database, false, &Switch::default()).1, Vec::<PathBuf>::new());
        // Nothing left to translate.
        let store = Store::open(&database).unwrap();
        assert!(store.to_translate(|_| true).unwrap().is_empty());
        let few = Scope { places: vec![dir.path("in")], below: false };
        assert!(few.holds(&files[0]) && !few.holds(&dir.path("in/deep/c.png")));
    }

    #[test]
    fn failures_and_the_switch() {
        let dir = Temp::new();
        let files: Vec<PathBuf> = (0..3).map(|n| picture(&dir, &format!("{n}.png"), n)).collect();
        let mut todo = files.clone();
        todo.insert(0, dir.file("broken.png", b"no picture"));
        let job = |todo: Vec<PathBuf>| Job {
            scope: Scope::default(),
            translation: None,
            places: vec![],
            kde: false,
            files: false,
            rights: goals::Rights::default(),
            todo,
            database: dir.path("photos.db"),
            model: model("eyes"),
            side: 64,
            question: None,
            system: None,
            again: false,
            ollama: None,
        };
        let (url, _) =
            serve(vec![("/api/chat", said(r#"{"title":"A","description":"It broke off in the mid"#))]);
        let news = told(&job(todo), &url, &Switch::default());
        assert_eq!(news.last().map(|p| (p.done, p.failed, p.ended)), Some((3, 1, true)));
        // Nobody answers: it gives up and says why.
        let many: Vec<PathBuf> = files.iter().cycle().take(40).cloned().collect();
        let news = told(&job(many), "http://127.0.0.1:9", &Switch::default());
        let last = news.last().unwrap();
        assert!(last.ended && !last.error.is_empty() && last.failed < 15, "{last:?}");
        // Stopped before it begins; a pause ends.
        let stopped = Switch::default();
        stopped.stop();
        stopped.pause(false);
        assert_eq!(
            told(&job(files.clone()), &url, &stopped).last().map(|p| (p.done, p.ended)),
            Some((0, true))
        );
        let paused = Switch::default();
        paused.pause(true);
        let again = paused.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            again.pause(false);
        });
        let news = told(&job(files), &url, &paused);
        assert!(news[0].paused && news.last().is_some_and(|p| p.done == 3 && !p.paused));
    }

    #[test]
    fn it_waits_while_the_script_writes() {
        let dir = Temp::new();
        let file = picture(&dir, "a.png", 1);
        let database = dir.path("photos.db");
        drop(Store::open(&database).unwrap());
        let alone = describe::lock(&database).unwrap();
        let (url, _) = serve(vec![("/api/chat", said(r#"{"title":"A","description":"B.","tags":["c"]}"#))]);
        let job = Job {
            scope: Scope::default(),
            translation: None,
            places: vec![],
            kde: false,
            files: false,
            rights: goals::Rights::default(),
            todo: vec![file],
            database,
            model: model("eyes"),
            side: 64,
            question: None,
            system: None,
            again: false,
            ollama: None,
        };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            drop(alone);
        });
        let news = told(&job, &url, &Switch::default());
        assert!(
            news.iter().any(|p| p.waiting) && news.last().is_some_and(|p| p.done == 1 && !p.waiting),
            "{news:?}"
        );
    }

    #[test]
    fn numbers_of_a_picture() {
        let flat = GrayImage::from_pixel(40, 40, image::Luma([10]));
        let [sharp, bright, contrast] = measure(&flat).unwrap();
        assert!(sharp < 1e-6 && contrast < 1e-6 && (bright - 10.0 / 255.0).abs() < 1e-3);
        let rising = GrayImage::from_fn(90, 80, |x, _| image::Luma([(x * 2) as u8]));
        assert_eq!(dhash(&rising), "ffffffffffffffff");
        assert_eq!(dhash(&flat), "0000000000000000");
        let _: Value = ask::schema();
    }
    #[test]
    fn an_encrypted_picture_keeps_it_all_inside() {
        use crate::notes::Values;
        use crate::sealed::tests::{encrypted, ALONE};
        let _alone = ALONE.lock();
        sealed::forget();
        let dir = Temp::new();
        let plain = picture(&dir, "a.png", 1);
        let a = dir.file("in/a.png.age", &encrypted(&std::fs::read(&plain).unwrap(), b"one"));
        std::fs::remove_file(plain).unwrap();
        let answer = |text: &str| {
            json!({ "title": "A lynx", "description": text, "tags": ["lynx"], "quality": "good", "categories": ["snow"],
                "text": "WILDPARK", "location": "" })
        };
        let word = json!({ "items": [{ "source": "lynx", "translation": "hiúz" }] });
        let (url, _) = serve(vec![
            ("/api/chat", said(&answer("A lynx sits in the snow.").to_string())),
            ("/api/chat", said(&word.to_string())),
            ("/api/chat", said("Egy hiúz")),
            ("/api/chat", said("Egy hiúz ül a hóban.")),
            ("/api/chat", said(&answer("A lynx sleeps.").to_string())),
            ("/api/chat", said(&word.to_string())),
            ("/api/chat", said("Egy hiúz")),
            ("/api/chat", said("Egy hiúz alszik.")),
        ]);
        let database = dir.path("d/photos.db");
        std::fs::create_dir_all(dir.path("d")).unwrap();
        let scope = Scope { places: vec![dir.path("in")], below: true };
        let go = Switch::default();
        assert_eq!(look(&scope, &database, false, &go), (0, vec![]), "locked");
        assert_eq!(sealed::try_password(&a, "one", Path::new("")), Ok(()));
        assert_eq!(look(&scope, &database, false, &go), (1, vec![a.clone()]));
        let to =
            || Translation { kind: Kind::Ollama, url: url.clone(), model: model("words"), to: "hu".into() };
        let job = |again: bool| Job {
            scope: scope.clone(),
            translation: Some(to()),
            places: vec![],
            kde: true,
            // (It goes into the picture all the same: there is no other place for it.)
            files: false,
            rights: goals::Rights::default(),
            todo: vec![a.clone()],
            database: database.clone(),
            model: model("eyes"),
            side: 64,
            question: None,
            system: None,
            again,
            ollama: None,
        };
        let news = told(&job(false), &url, &go);
        let last = news.last().unwrap();
        assert_eq!((last.failed, last.whole, last.error.as_str()), (0, true, ""), "{last:?}");
        let seen = || crate::seen::of_sealed(&sealed::known(&a).unwrap()).unwrap();
        let one = seen();
        assert_eq!((one.title.as_str(), one.description.as_str()), ("Egy hiúz", "Egy hiúz ül a hóban."));
        assert_eq!((one.text.as_str(), one.quality.as_str()), ("WILDPARK", "good"));
        assert_eq!((one.language2.as_str(), one.description2.as_str()), ("en", "A lynx sits in the snow."));
        assert_eq!(one.categories, ["snow"]);
        // Nothing of it stands anywhere else.
        assert!(Store::open_to_read(&database).unwrap().done().unwrap().is_empty());
        for name in dir.all() {
            let data = std::fs::read(dir.path(&name)).unwrap();
            for word in ["hiúz", "lynx", "WILDPARK"] {
                assert!(!data.windows(word.len()).any(|part| part == word.as_bytes()), "{word} in {name}");
            }
        }
        // It is known now. Once more: the title of the user stays, the text of the model is replaced.
        assert_eq!(look(&scope, &database, false, &go), (1, vec![]));
        assert_eq!(look(&scope, &database, true, &go).1.len(), 1);
        Values { title: Some("Mici".into()), ..Values::default() }.write(&a).unwrap();
        told(&job(true), &url, &go);
        let two = seen();
        assert_eq!((two.title.as_str(), two.description.as_str()), ("Mici", "Egy hiúz alszik."));
        sealed::forget();
    }
}
