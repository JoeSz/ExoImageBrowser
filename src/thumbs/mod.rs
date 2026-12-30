// The small pictures of a folder. They are made in the background: first what is on the screen, then the nearest ones,
// until all are done. Only those near the screen stay in the memory, the others wait on the disk.

pub mod shared;
pub mod store;

use crate::decode::is_video;
use crate::dirs::Entry;
use crate::sealed::is_sealed;
use crate::video::is_black;
use image::RgbaImage;
use std::collections::HashMap;
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

/// Longer sides the pictures are made in, the ones of the shared store of Linux.
pub const SIDES: [u32; 4] = [128, 256, 512, 1024];

/// The size to make for `pixels` on the screen.
pub fn side_for(pixels: f32) -> u32 {
    SIDES.into_iter().find(|side| *side as f32 >= pixels).unwrap_or(SIDES[3])
}

/// Makes the small picture of a file (the shared code of both programs does it).
pub type Make = fn(&Path, u32) -> Option<RgbaImage>;

/// Whether the file brings a colour profile of its own. Before 0.24 the small pictures of such files were too pale; those are made anew.
/// (Only the beginning of the file is read: that is much quicker than the picture.)
pub fn has_profile(path: &Path) -> bool {
    use std::io::Read;
    const MARKS: [&[u8]; 3] = [b"ICC_PROFILE\0", b"iCCP", b"ICCP"];
    let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    // (There it may stand anywhere.)
    if matches!(ending.as_str(), "tif" | "tiff" | "psd" | "psb") {
        return true;
    }
    let mut start = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(256 * 1024).read_to_end(&mut start));
    read.is_ok() && MARKS.iter().any(|mark| start.windows(mark.len()).any(|part| part == *mark))
}

/// Where the small pictures wait for the next time.
pub trait Cache: Send + Sync {
    /// None: there is none, or the file has changed since.
    fn read(&self, file: &Entry, side: u32) -> Option<RgbaImage>;
    fn write(&self, file: &Entry, side: u32, picture: &RgbaImage);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Thumb {
    Waiting,
    Ready(Arc<RgbaImage>),
    Broken,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Todo,
    Busy,
    Done,
    Broken,
}

#[derive(Default)]
struct Inner {
    files: Arc<Vec<Entry>>,
    states: Vec<State>,
    /// Only those near the screen.
    pictures: HashMap<usize, Arc<RgbaImage>>,
    visible: Range<usize>,
    side: u32,
    done: usize,
    /// Where the search for the next one goes on, below and above the screen.
    down: usize,
    up: usize,
    /// Counts the changes of the list: a picture made for an old list is thrown away.
    round: u64,
    stop: bool,
    /// Encrypted ones take a second each and much memory: only one of them at a time, so the others need not wait for them.
    slow: Vec<bool>,
    slow_busy: bool,
}

struct Shared {
    inner: Mutex<Inner>,
    work: Condvar,
}

pub struct Loader {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Loader {
    /// `news` is called from the background when something is ready.
    pub fn new(
        threads: usize,
        make: Make,
        cache: Option<Arc<dyn Cache>>,
        news: impl Fn() + Send + Clone + 'static,
    ) -> Loader {
        let shared = Arc::new(Shared { inner: Mutex::default(), work: Condvar::new() });
        let start = |_| {
            let (shared, cache, news) = (shared.clone(), cache.clone(), news.clone());
            std::thread::spawn(move || work(&shared, make, cache.as_deref(), &news))
        };
        Loader { threads: (0..threads.max(1)).map(start).collect(), shared }
    }

    fn change(&self, change: impl FnOnce(&mut Inner)) {
        change(&mut self.shared.inner.lock().expect("thumbs lock"));
        self.shared.work.notify_all();
    }

    /// Another folder, another order, or the folder has changed. What is known of a file stays.
    pub fn set_files(&self, files: Vec<Entry>, side: u32) {
        self.change(|inner| {
            let mut old = HashMap::new();
            if inner.side == side {
                for (i, file) in inner.files.iter().enumerate() {
                    if matches!(inner.states[i], State::Done | State::Broken) {
                        old.insert(
                            (file.path.clone(), file.modified),
                            (inner.states[i], inner.pictures.remove(&i)),
                        );
                    }
                }
            }
            inner.states = vec![State::Todo; files.len()];
            inner.pictures.clear();
            inner.done = 0;
            for (i, file) in files.iter().enumerate() {
                if let Some((state, picture)) = old.remove(&(file.path.clone(), file.modified)) {
                    inner.states[i] = state;
                    inner.done += 1;
                    inner.pictures.extend(picture.map(|p| (i, p)));
                }
            }
            inner.slow = files.iter().map(|file| is_sealed(&file.path)).collect();
            inner.slow_busy = false;
            inner.files = Arc::new(files);
            inner.side = side;
            inner.round += 1;
            inner.look_at(inner.visible.clone());
        });
    }

    /// These are made again: a password was entered, or forgotten.
    pub fn again(&self, which: impl Fn(&Path) -> bool) {
        self.change(|inner| {
            for i in 0..inner.files.len() {
                let state = inner.states[i];
                if state == State::Busy {
                    // (What is being made now is thrown away.)
                    inner.states[i] = State::Todo;
                } else if state != State::Todo && which(&inner.files[i].path) {
                    inner.states[i] = State::Todo;
                    inner.pictures.remove(&i);
                    inner.done -= 1;
                }
            }
            inner.slow_busy = false;
            inner.round += 1;
            inner.look_at(inner.visible.clone());
        });
    }

    /// What is on the screen now, after every scrolling.
    pub fn look(&self, visible: Range<usize>) {
        self.change(|inner| inner.look_at(visible));
    }

    pub fn get(&self, i: usize) -> Thumb {
        let inner = self.shared.inner.lock().expect("thumbs lock");
        match inner.states.get(i) {
            Some(State::Broken) => Thumb::Broken,
            _ => inner.pictures.get(&i).map_or(Thumb::Waiting, |picture| Thumb::Ready(picture.clone())),
        }
    }

    /// "Loading 250 / 1000"
    pub fn progress(&self) -> (usize, usize) {
        let inner = self.shared.inner.lock().expect("thumbs lock");
        (inner.done, inner.files.len())
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.change(|inner| inner.stop = true);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Inner {
    fn look_at(&mut self, visible: Range<usize>) {
        let end = visible.end.min(self.files.len());
        self.visible = visible.start.min(end)..end;
        (self.down, self.up) = (self.visible.end, self.visible.start);
        let near = self.near();
        self.pictures.retain(|i, _| near.contains(i));
    }

    /// These stay in the memory: the screen, and two more above and below.
    fn near(&self) -> Range<usize> {
        let more = 2 * self.visible.len().max(10);
        self.visible.start.saturating_sub(more)..self.visible.end + more
    }

    fn next(&mut self) -> Option<usize> {
        // On the screen; also one that was done, but is not in the memory any more.
        let waits = |i: usize| self.slow_busy && self.slow.get(i) == Some(&true);
        let missing = |i: &usize| {
            !waits(*i)
                && (self.states[*i] == State::Todo
                    || (self.states[*i] == State::Done && !self.pictures.contains_key(i)))
        };
        if let Some(i) = self.visible.clone().find(missing) {
            return Some(i);
        }
        // Then outwards, always the nearer side.
        while self.down < self.files.len() && self.states[self.down] != State::Todo {
            self.down += 1;
        }
        while self.up > 0 && self.states[self.up - 1] != State::Todo {
            self.up -= 1;
        }
        let free = |i: &usize| self.states[*i] == State::Todo && !waits(*i);
        let below = (self.down..self.files.len()).find(free);
        let above = (0..self.up).rev().find(free);
        match (below, above) {
            (Some(b), Some(a)) if self.visible.start - a < b + 1 - self.visible.end => Some(a),
            (Some(b), _) => Some(b),
            (None, a) => a,
        }
    }
}

fn work(shared: &Shared, make: Make, cache: Option<&dyn Cache>, news: &impl Fn()) {
    loop {
        let mut inner = shared.inner.lock().expect("thumbs lock");
        let i = loop {
            if inner.stop {
                return;
            }
            if let Some(i) = inner.next() {
                break i;
            }
            inner = shared.work.wait(inner).expect("thumbs lock");
        };
        let again = inner.states[i] == State::Done;
        inner.states[i] = State::Busy;
        let slow = inner.slow.get(i) == Some(&true);
        inner.slow_busy |= slow;
        let (files, side, round) = (inner.files.clone(), inner.side, inner.round);
        drop(inner);

        let file = &files[i];
        // (Nothing of an encrypted one goes into a store.)
        let cache = cache.filter(|_| !slow && !is_sealed(&file.path));
        // (A black one of a video says nothing: there may be a better one now.)
        let useful = |picture: &RgbaImage| !(is_video(&file.path) && is_black(picture));
        let picture = cache.and_then(|cache| cache.read(file, side)).filter(useful).or_else(|| {
            // A damaged file may trip a decoder up; the others go on.
            let made = catch_unwind(AssertUnwindSafe(|| make(&file.path, side))).ok().flatten()?;
            if let Some(cache) = cache {
                cache.write(file, side, &made);
            }
            Some(made)
        });

        let mut inner = shared.inner.lock().expect("thumbs lock");
        if inner.round == round {
            inner.done += usize::from(!again);
            inner.states[i] = if picture.is_some() { State::Done } else { State::Broken };
            if let Some(picture) = picture.filter(|_| inner.near().contains(&i)) {
                inner.pictures.insert(i, Arc::new(picture));
            }
            if slow {
                inner.slow_busy = false;
                shared.work.notify_all();
            }
        }
        drop(inner);
        news();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, SystemTime};

    fn files(names: Range<usize>) -> Vec<Entry> {
        let entry = |n| Entry {
            path: PathBuf::from(format!("{n}.jpg")),
            size: 1,
            modified: SystemTime::UNIX_EPOCH,
            raw: None,
        };
        names.map(entry).collect()
    }

    /// The colour is the number of the file; number 13 is damaged, number 14 trips the decoder up.
    fn make(path: &Path, _: u32) -> Option<RgbaImage> {
        let n: u32 = path.file_stem()?.to_str()?.parse().ok()?;
        assert_ne!(n, 14, "(this is part of the test)");
        (n != 13).then(|| RgbaImage::from_pixel(2, 2, image::Rgba((n + 1).to_le_bytes())))
    }

    /// Remembers in which order the files were asked for.
    #[derive(Default)]
    struct Order(Mutex<Vec<String>>);

    impl Cache for Order {
        fn read(&self, file: &Entry, _: u32) -> Option<RgbaImage> {
            self.0.lock().unwrap().push(file.name().trim_end_matches(".jpg").to_string());
            None
        }
        fn write(&self, _: &Entry, _: u32, _: &RgbaImage) {}
    }

    fn loader() -> (Loader, Arc<Order>, Receiver<()>) {
        let (tell, told) = channel();
        let order = Arc::new(Order::default());
        let news = move || {
            let _ = tell.send(());
        };
        (Loader::new(1, make, Some(order.clone()), news), order, told)
    }

    fn wait(told: &Receiver<()>, count: usize) {
        for _ in 0..count {
            told.recv_timeout(Duration::from_secs(10)).expect("a picture");
        }
    }

    #[test]
    fn visible_ones_come_first_then_the_nearest() {
        let (loader, order, told) = loader();
        // (Both at once, so that nothing starts before the place is known.)
        loader.change(|inner| {
            inner.files = Arc::new(files(20..32));
            inner.states = vec![State::Todo; 12];
            inner.look_at(5..8);
        });
        wait(&told, 12);
        assert_eq!(order.0.lock().unwrap().join(" "), "25 26 27 28 24 29 23 30 22 31 21 20");
        assert_eq!(loader.progress(), (12, 12));
    }

    #[test]
    fn a_broken_file_does_not_stop_the_rest() {
        let (loader, _, told) = loader();
        std::panic::set_hook(Box::new(|_| {}));
        loader.set_files(files(10..17), 256);
        loader.look(0..7);
        wait(&told, 7);
        let _ = std::panic::take_hook();
        assert_eq!((loader.get(3), loader.get(4)), (Thumb::Broken, Thumb::Broken));
        assert!(matches!(loader.get(5), Thumb::Ready(p) if p.get_pixel(0, 0).0[0] == 16));
        assert_eq!(loader.progress(), (7, 7));
        assert_eq!(loader.get(99), Thumb::Waiting);
    }

    #[test]
    fn far_ones_leave_the_memory_and_come_back() {
        let (loader, _, told) = loader();
        loader.set_files(files(100..400), 256);
        loader.look(0..10);
        wait(&told, 300);
        assert_eq!(loader.progress(), (300, 300));
        assert!(matches!(loader.get(0), Thumb::Ready(_)));
        assert_eq!(loader.get(250), Thumb::Waiting);
        loader.look(250..260);
        wait(&told, 10);
        assert!(matches!(loader.get(250), Thumb::Ready(_)));
        assert_eq!(loader.get(0), Thumb::Waiting);
        assert_eq!(loader.progress(), (300, 300), "loading again is not counted twice");
    }

    #[test]
    fn a_changed_folder_keeps_what_is_known() {
        let (loader, order, told) = loader();
        loader.set_files(files(20..25), 256);
        loader.look(0..5);
        wait(&told, 5);
        order.0.lock().unwrap().clear();
        // One went, one was changed, one is new.
        let mut now = files(21..26);
        now[1].modified += Duration::from_secs(5);
        loader.set_files(now, 256);
        wait(&told, 2);
        let mut asked = order.0.lock().unwrap().clone();
        asked.sort();
        assert_eq!(asked, ["22", "25"]);
        assert!(matches!(loader.get(0), Thumb::Ready(p) if p.get_pixel(0, 0).0[0] == 22));
    }

    #[test]
    fn sizes() {
        assert_eq!(
            [side_for(90.0), side_for(128.0), side_for(170.5), side_for(5000.0)],
            [128, 128, 256, 1024]
        );
    }
}
