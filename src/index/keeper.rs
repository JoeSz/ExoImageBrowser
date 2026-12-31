// Keeps the index up to date, on one thread of its own: goes through the watched folders, then looks into every new
// picture. It works while the user does, with a low priority, and waits only while files are being copied. What the
// window does (moving, deleting) and sees (a folder that was opened) is taken over at once, without reading again.

use super::alike::Print;
use super::{details, is_left_out, Index};
use crate::dirs::{self, Entry};
use crate::ops::Back;
use crate::thumbs::Cache;
use crate::{decode, ops, sealed};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The size of the small pictures the prints are made from.
const PRINTED: u32 = 256;
/// After a failure.
const AGAIN: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub file: PathBuf,
    /// Watched, with everything below.
    pub folders: Vec<PathBuf>,
    pub exclude: Vec<String>,
}

pub enum Order {
    /// Other folders, another place for the file, or simply: look again.
    Plan(Plan),
    /// This folder was just read.
    Folder(PathBuf, Vec<Entry>),
    /// This was done with files; true: taken back.
    Done(Vec<Back>, bool),
    /// A password was typed, or all were forgotten.
    Passwords,
    Pause(bool),
    /// Everything anew.
    Rebuild,
    /// A copy of the file; tells whether it worked.
    Copy(PathBuf, Sender<Result<(), String>>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    /// Looks which pictures there are.
    Looking,
    /// Looks into the pictures.
    Reading,
    /// Makes the prints for finding pictures that are alike.
    Printing,
    Paused,
    /// While files are being copied.
    Waiting,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub done: usize,
    pub all: usize,
    /// Have a print.
    pub printed: usize,
    /// Where it is now.
    pub folder: PathBuf,
    /// Counts what has changed in the index: a search may find something else now.
    pub changes: u64,
    /// Watched folders that are not there now (a disk that is not connected); their pictures stay known.
    pub missing: Vec<PathBuf>,
    pub error: String,
}

struct Keeper<F: Fn(Status)> {
    orders: Receiver<Order>,
    busy: Arc<AtomicBool>,
    /// Small pictures that are there already.
    cache: Option<Arc<dyn Cache>>,
    tell: F,
    plan: Plan,
    index: Option<Index>,
    status: Status,
    told: Option<(Instant, Status)>,
    paused: bool,
    /// The folders have to be gone through (again).
    look: bool,
    /// Something failed: once more a little later.
    again: bool,
    /// What was known about the encrypted pictures when the window heard of it the last time.
    opened: u64,
}

/// What an order means for the work that is going on.
#[derive(PartialEq, Eq)]
enum Go {
    On,
    /// Begin again from the start.
    Anew,
    /// The window is closed.
    End,
}

/// `busy`: files are being copied.
pub fn start(
    busy: Arc<AtomicBool>,
    cache: Option<Arc<dyn Cache>>,
    tell: impl Fn(Status) + Send + 'static,
) -> Sender<Order> {
    let (sender, orders) = channel();
    std::thread::spawn(move || {
        low_priority();
        let keeper = Keeper {
            orders,
            busy,
            cache,
            tell,
            plan: Plan::default(),
            index: None,
            status: Status::default(),
            told: None,
            paused: false,
            look: false,
            again: false,
            opened: 0,
        };
        keeper.run();
    });
    sender
}

/// Of the processor and of the disk: what the user waits for comes first.
fn low_priority() {
    #[cfg(windows)]
    // SAFETY: a plain call for the thread it runs on.
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
        };
        SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
    #[cfg(target_os = "linux")]
    // SAFETY: plain calls; on Linux the number of a thread stands for only this thread.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 15);
    }
}

/// The watched folder a path lies in, the deepest one.
pub fn root_of<'a>(path: &Path, folders: &'a [PathBuf]) -> Option<&'a PathBuf> {
    folders.iter().filter(|root| path.starts_with(root)).max_by_key(|root| root.as_os_str().len())
}

impl<F: Fn(Status)> Keeper<F> {
    fn run(mut self) {
        loop {
            // Nothing to do: until somebody wants something.
            if !self.look || self.paused || self.index.is_none() {
                self.say(if self.paused { Phase::Paused } else { Phase::Idle }, true);
                // (After a failure once more by itself: the disk may be there again, or the file no longer in use.)
                let next = if self.again { AGAIN } else { Duration::MAX };
                match self.orders.recv_timeout(next) {
                    Ok(order) => {
                        self.take(order);
                    }
                    Err(RecvTimeoutError::Timeout) => (self.again, self.look) = (false, true),
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                continue;
            }
            self.look = false;
            let steps = [Self::go_through, Self::read, Self::print, Self::open];
            let all =
                steps.iter().try_fold(Go::On, |go, step| if go == Go::On { step(&mut self) } else { Ok(go) });
            match all {
                Ok(Go::On) => {}
                Ok(Go::Anew) => self.look = true,
                Ok(Go::End) => return,
                Err(error) => {
                    self.status.error = error.to_string();
                    self.again = true;
                }
            }
        }
    }

    /// At most a few times in a second, and always when it is something new.
    fn say(&mut self, phase: Phase, count: bool) {
        self.status.phase = phase;
        let early =
            |(at, last): &(Instant, Status)| last.phase == phase && at.elapsed() < Duration::from_millis(300);
        if self.told.as_ref().is_some_and(early) && !count {
            return;
        }
        if let Some((done, all)) = self.index.as_ref().and_then(|index| index.progress().ok()) {
            (self.status.done, self.status.all) = (done, all);
            self.status.printed = self.index.as_ref().and_then(|index| index.printed().ok()).unwrap_or(0);
        }
        if self.told.as_ref().is_none_or(|(_, last)| *last != self.status) {
            (self.tell)(self.status.clone());
        }
        self.told = Some((Instant::now(), self.status.clone()));
    }

    fn take(&mut self, order: Order) -> Go {
        let result = match order {
            Order::Plan(plan) => {
                if self.index.is_none() || self.plan.file != plan.file {
                    self.index = match Index::open(&plan.file, None) {
                        Ok(index) => Some(index),
                        Err(error) => {
                            self.status.error = format!("{}: {error}", plan.file.display());
                            None
                        }
                    };
                }
                self.plan = plan;
                self.look = true;
                return Go::Anew;
            }
            Order::Pause(on) => {
                self.paused = on;
                self.look = true;
                return Go::Anew;
            }
            Order::Rebuild => {
                self.look = true;
                self.status.changes += 1;
                let cleared = self.index.as_ref().map_or(Ok(()), Index::clear);
                self.status.error = cleared.err().map(|error| error.to_string()).unwrap_or_default();
                return Go::Anew;
            }
            Order::Passwords => {
                self.look = true;
                Ok(())
            }
            Order::Folder(folder, files) => self.folder(&folder, &files),
            Order::Done(steps, back) => self.follow(&steps, back),
            Order::Copy(to, answer) => {
                let index = self.index.as_ref().ok_or_else(|| "no index".to_string());
                let _ = answer
                    .send(index.and_then(|index| index.save_copy(&to).map_err(|error| error.to_string())));
                Ok(())
            }
        };
        if let Err(error) = result {
            self.status.error = error.to_string();
        }
        Go::On
    }

    /// Between two pieces of work: what does the window want? Waits while files are copied.
    fn between(&mut self) -> Go {
        loop {
            match self.orders.try_recv() {
                Ok(order) => match self.take(order) {
                    Go::On => {}
                    go => return go,
                },
                Err(TryRecvError::Disconnected) => return Go::End,
                Err(TryRecvError::Empty) if !self.busy.load(Ordering::Relaxed) => return Go::On,
                Err(TryRecvError::Empty) => {
                    self.say(Phase::Waiting, false);
                    match self.orders.recv_timeout(Duration::from_millis(100)) {
                        Ok(order) => match self.take(order) {
                            Go::On => {}
                            go => return go,
                        },
                        Err(RecvTimeoutError::Disconnected) => return Go::End,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                }
            }
        }
    }

    // ---------- the folders ----------

    fn go_through(&mut self) -> rusqlite::Result<Go> {
        self.status.error.clear();
        self.status.missing.clear();
        let Some(index) = &self.index else { return Ok(Go::On) };
        // Not watched any more.
        for root in index.roots()? {
            if !self.plan.folders.contains(&root) && index.forget(&root)? > 0 {
                self.status.changes += 1;
            }
        }
        for root in self.plan.folders.clone() {
            if !root.is_dir() {
                self.status.missing.push(root);
                continue;
            }
            // (Below a hidden folder that was chosen on purpose nothing is left out for that reason.)
            let mut todo = vec![root.clone()];
            let mut seen = HashSet::new();
            let mut unreadable = Vec::new();
            while let Some(folder) = todo.pop() {
                match self.between() {
                    Go::On => {}
                    go => return Ok(go),
                }
                self.status.folder = folder.clone();
                self.say(Phase::Looking, false);
                match dirs::list(&folder, decode::is_shown) {
                    Ok(listing) => {
                        // (Not through links: they may lead in a circle.)
                        let inside = listing.folders.into_iter().rev().filter(|inside| {
                            !is_left_out(inside, &self.plan.exclude) && !inside.is_symlink()
                                // A watched folder inside of another one is gone through by itself.
                                && !self.plan.folders.contains(inside)
                        });
                        todo.extend(inside);
                        self.put(&root, &folder, &listing.files)?;
                        seen.insert(folder);
                    }
                    Err(_) => unreadable.push(folder),
                }
            }
            let Some(index) = &self.index else { return Ok(Go::On) };
            for folder in index.folders_of(&root)? {
                // What cannot be read now stays known.
                let hidden = unreadable.iter().any(|not| folder.starts_with(not));
                if !seen.contains(&folder) && !hidden && root.is_dir() {
                    index.forget(&folder)?;
                    self.status.changes += 1;
                }
            }
        }
        Ok(Go::On)
    }

    fn put(&mut self, root: &Path, folder: &Path, files: &[Entry]) -> rusqlite::Result<()> {
        if let Some(index) = &mut self.index {
            if index.set_folder(root, folder, files)? {
                self.status.changes += 1;
            }
        }
        Ok(())
    }

    /// The window has read this folder.
    fn folder(&mut self, folder: &Path, files: &[Entry]) -> rusqlite::Result<()> {
        let Some(root) = root_of(folder, &self.plan.folders).cloned() else { return Ok(()) };
        let between = folder.ancestors().take_while(|above| *above != root);
        if between.into_iter().any(|above| is_left_out(above, &self.plan.exclude)) {
            return Ok(());
        }
        let before = self.status.changes;
        self.put(&root, folder, files)?;
        // New ones have to be looked into.
        self.look |= before != self.status.changes;
        Ok(())
    }

    /// Files were moved, copied, deleted, or all that was taken back.
    fn follow(&mut self, steps: &[Back], back: bool) -> rusqlite::Result<()> {
        let folders = self.plan.folders.clone();
        for step in steps {
            let Some(index) = &mut self.index else { return Ok(()) };
            let new = match step {
                Back::Move { now, was } => {
                    let (from, to) = if back { (now, was) } else { (was, now) };
                    let known = index.moved(from, to, root_of(to, &folders).map(PathBuf::as_path));
                    known?;
                    None
                }
                Back::Made(_) => None,
                // Written into: what is in it has to be read again, the picture is the same.
                Back::Edit { path, .. } | Back::Replaced { path, .. } => {
                    index.look_again(path)?;
                    self.look = true;
                    None
                }
                Back::Copy { path, .. } if back => index.forget(path).map(|_| None)?,
                Back::Copy { path, .. } => Some(path),
                Back::FromBin(token) if back => Some(&token.original),
                Back::FromBin(token) => index.forget(&token.original).map(|_| None)?,
            };
            // A new file: the folder as it is now.
            let folder =
                new.map(|new| if new.is_dir() { new.as_path() } else { new.parent().unwrap_or(new) });
            if let Some((folder, listing)) =
                folder.and_then(|f| Some((f, dirs::list(f, decode::is_shown).ok()?)))
            {
                self.folder(folder, &listing.files)?;
            }
        }
        self.status.changes += u64::from(!steps.is_empty());
        Ok(())
    }

    // ---------- the pictures ----------

    fn read(&mut self) -> rusqlite::Result<Go> {
        let mut last = 0;
        loop {
            let Some(index) = &self.index else { return Ok(Go::On) };
            let some = index.to_read(last, 64)?;
            let Some((id, _)) = some.last() else { return Ok(Go::On) };
            last = *id;
            let mut known = Vec::new();
            for (id, path) in some {
                match self.between() {
                    Go::On => {}
                    go => {
                        self.keep(&known)?;
                        return Ok(go);
                    }
                }
                // (A disk that is gone: later.)
                if path.is_file() {
                    self.status.folder = path.parent().unwrap_or(&path).to_path_buf();
                    known.push((id, details::read(&path)));
                }
                self.say(Phase::Reading, false);
            }
            self.keep(&known)?;
        }
    }

    /// What the pictures look like. The small ones that were made for the window are used, but none is written: there
    /// may be ten thousands that nobody ever looks at.
    fn print(&mut self) -> rusqlite::Result<Go> {
        let mut last = 0;
        loop {
            let Some(index) = &self.index else { return Ok(Go::On) };
            let some = index.to_print(last, 32)?;
            let Some((id, _)) = some.last() else { return Ok(Go::On) };
            last = *id;
            let mut prints = Vec::new();
            for (id, file) in some {
                let go = self.between();
                if go != Go::On {
                    self.keep_prints(&prints)?;
                    return Ok(go);
                }
                // (A disk that is gone: later.)
                if decode::is_video(&file.path) || file.path.is_file() {
                    self.status.folder = file.path.parent().unwrap_or(&file.path).to_path_buf();
                    prints.push((id, self.print_of(&file)));
                }
                self.say(Phase::Printing, false);
            }
            self.keep_prints(&prints)?;
        }
    }

    /// Encrypted pictures that nobody has looked at yet: with the passwords of this moment, so that they are found, too. It stays in the
    /// memory (`Index::take_opened`), nothing of it comes into the index.
    fn open(&mut self) -> rusqlite::Result<Go> {
        let all = self.index.as_ref().map_or(Ok(vec![]), Index::sealed)?;
        if all.is_empty() {
            return Ok(Go::On);
        }
        if sealed::has_passwords() {
            for path in all {
                match self.between() {
                    Go::On => {}
                    go => return Ok(go),
                }
                if path.is_file() {
                    self.status.folder = path.parent().unwrap_or(&path).to_path_buf();
                    // (A damaged one may trip a decoder up.)
                    let _ = std::panic::catch_unwind(|| sealed::learn(&path));
                }
                self.opened_changed();
                self.say(Phase::Reading, false);
            }
        }
        self.opened_changed();
        Ok(Go::On)
    }

    fn opened_changed(&mut self) {
        let version = sealed::version();
        if self.opened != version {
            self.opened = version;
            self.status.changes += 1;
        }
    }

    fn print_of(&self, file: &Entry) -> Option<Print> {
        // (One picture says too little about a whole video; and nothing about an encrypted one leaves the memory.)
        if decode::is_video(&file.path) || sealed::is_sealed(&file.path) {
            return None;
        }
        let known = self.cache.as_ref().and_then(|cache| cache.read(file, PRINTED));
        // (A larger one may come from the store: sharpness is only compared at one size.)
        let known = known.map(|picture| {
            let longest = picture.width().max(picture.height());
            if longest <= PRINTED {
                return picture;
            }
            let side = |n: u32| (n * PRINTED / longest).max(1);
            image::imageops::thumbnail(&picture, side(picture.width()), side(picture.height()))
        });
        let make = || std::panic::catch_unwind(|| decode::thumbnail(&file.path, PRINTED)).ok().flatten();
        known.or_else(make).map(|picture| Print::of(&picture))
    }

    fn keep_prints(&mut self, prints: &[(i64, Option<Print>)]) -> rusqlite::Result<()> {
        if let (Some(index), false) = (&mut self.index, prints.is_empty()) {
            index.set_prints(prints)?;
            self.status.changes += 1;
        }
        Ok(())
    }

    fn keep(&mut self, known: &[(i64, details::Details)]) -> rusqlite::Result<()> {
        if let (Some(index), false) = (&mut self.index, known.is_empty()) {
            index.set_details(known)?;
            self.status.changes += 1;
        }
        Ok(())
    }
}

/// Whether sending these files there is copying (and not only a new name on the same disk).
pub fn is_copying(files: &[PathBuf], dest: &Path, mode: ops::Mode) -> bool {
    mode == ops::Mode::Copy || files.first().is_some_and(|file| !ops::same_disk(file, &dest.join("x")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Search;
    use crate::ops::testing::Temp;

    struct Bench {
        dir: Temp,
        orders: Sender<Order>,
        news: Receiver<Status>,
        busy: Arc<AtomicBool>,
        plan: Plan,
    }

    fn bench(files: &[&str]) -> Bench {
        let dir = Temp::new();
        std::fs::create_dir_all(dir.path("Képek")).unwrap();
        for name in files {
            let path = dir.file(name, b"");
            image::RgbImage::from_pixel(12, 8, image::Rgb([9, 9, 9])).save(path).unwrap();
        }
        let (tell, news) = channel();
        let busy = Arc::new(AtomicBool::new(false));
        let orders = start(busy.clone(), None, move |status| {
            let _ = tell.send(status);
        });
        let plan = Plan {
            file: dir.path("index.db"),
            folders: vec![dir.path("Képek")],
            exclude: vec!["@eaDir".into()],
        };
        Bench { dir, orders, news, busy, plan }
    }

    impl Bench {
        fn send(&self, order: Order) {
            self.orders.send(order).unwrap();
        }

        fn until(&self, what: &str, done: impl Fn(&Status) -> bool) -> Status {
            loop {
                let status = self
                    .news
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap_or_else(|_| panic!("never: {what}"));
                if done(&status) {
                    return status;
                }
            }
        }

        fn names(&self) -> Vec<String> {
            let index = Index::open(&self.plan.file, None).unwrap();
            let mut names: Vec<String> =
                index.find(&Search::default()).unwrap().files.iter().map(Entry::name).collect();
            names.sort();
            names
        }
    }

    fn all(n: usize) -> impl Fn(&Status) -> bool {
        move |s| s.phase == Phase::Idle && (s.done, s.all, s.printed) == (n, n, n)
    }

    #[test]
    fn it_goes_through_the_folders_and_follows() {
        let b = bench(&[
            "Képek/a.png",
            "Képek/2024/b.png",
            "Képek/2024/@eaDir/no.png",
            "Képek/.hidden/no.png",
            "Képek/_temp/AI-Models/no.png",
            "else/c.png",
        ]);
        b.send(Order::Plan(b.plan.clone()));
        b.until("read", all(2));
        assert_eq!(b.names(), ["a.png", "b.png"]);
        // From outside, noticed when it looks again.
        std::fs::remove_file(b.dir.path("Képek/a.png")).unwrap();
        std::fs::copy(b.dir.path("else/c.png"), b.dir.path("Képek/2024/d.png")).unwrap();
        std::fs::copy(b.dir.path("else/c.png"), b.dir.path("Képek/2024/e.png")).unwrap();
        b.send(Order::Plan(b.plan.clone()));
        b.until("again", all(3));
        assert_eq!(b.names(), ["b.png", "d.png", "e.png"]);
        // Moved by us: without looking again. Out of the watched folders: gone.
        let (was, now) = (b.dir.path("Képek/2024/b.png"), b.dir.path("Képek/z.png"));
        std::fs::rename(&was, &now).unwrap();
        let step = vec![Back::Move { now, was }];
        b.send(Order::Done(step, false));
        b.until("followed", all(3));
        assert_eq!(b.names(), ["d.png", "e.png", "z.png"]);
        let (was, now) = (b.dir.path("Képek/z.png"), b.dir.path("else/z.png"));
        std::fs::rename(&was, &now).unwrap();
        b.send(Order::Done(vec![Back::Move { now, was }], false));
        b.until("outside", all(2));
        // A folder the window has read.
        let copy = b.dir.path("Képek/new/n.png");
        std::fs::create_dir(b.dir.path("Képek/new")).unwrap();
        std::fs::copy(b.dir.path("else/c.png"), &copy).unwrap();
        b.send(Order::Done(vec![Back::Copy { path: copy, size: 1, from: None }], false));
        b.until("the copy", all(3));
        // No folder is watched any more.
        b.send(Order::Plan(Plan { folders: vec![], ..b.plan.clone() }));
        b.until("empty", all(0));
    }

    #[test]
    fn a_disk_that_is_not_there_keeps_its_pictures() {
        let b = bench(&["Képek/a.png", "Képek/2024/b.png"]);
        b.send(Order::Plan(b.plan.clone()));
        b.until("read", all(2));
        std::fs::rename(b.dir.path("Képek"), b.dir.path("away")).unwrap();
        b.send(Order::Plan(b.plan.clone()));
        let status = b.until("missing", |s| !s.missing.is_empty() && s.phase == Phase::Idle);
        assert_eq!((status.missing, status.all), (vec![b.dir.path("Képek")], 2));
    }

    #[test]
    fn it_waits_while_files_are_copied_and_when_it_is_told_to() {
        let b = bench(&["Képek/a.png"]);
        b.busy.store(true, Ordering::Relaxed);
        b.send(Order::Plan(b.plan.clone()));
        assert_eq!(b.until("waits", |s| s.phase == Phase::Waiting).all, 0);
        b.send(Order::Pause(true));
        b.until("paused", |s| s.phase == Phase::Paused);
        b.busy.store(false, Ordering::Relaxed);
        assert!(b.news.recv_timeout(Duration::from_millis(250)).is_err(), "it does nothing");
        b.send(Order::Pause(false));
        b.until("read", all(1));
        let (tell, told) = channel();
        b.send(Order::Copy(b.dir.path("copy.db"), tell));
        assert_eq!(told.recv().unwrap(), Ok(()));
        assert_eq!(Index::open(&b.dir.path("copy.db"), None).unwrap().progress().unwrap(), (1, 1));
        b.send(Order::Rebuild);
        b.until("anew", all(1));
    }
}
