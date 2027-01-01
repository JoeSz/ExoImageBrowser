// A video or a moving picture (GIF, WebP, PNG, JPEG XL) plays on its tile while the mouse rests on it, without sound: of a video come some pictures
// one after the other, of a moving picture its own ones in their own time.

use super::grid::image_of;
use super::work::News;
use super::{App, Playing};
use crate::{decode, video};
use exoimage_core::image_io::{animation_info, read_frames, time_on_screen};
use image::RgbaImage;
use slint::{ComponentHandle, Image};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The mouse has to rest so long (milliseconds).
const REST: u64 = 700;
/// Of a video come three pictures in a second. A long one is through in ten seconds, a shorter one takes as long as it is. (joe, 2027-01-01)
const A_SECOND: f64 = 3.0;
const THROUGH: f64 = 10.0;
const EACH: Duration = Duration::from_millis((1000.0 / A_SECOND) as u64);
/// So many are fetched at the same time: of a large video one alone takes as long as it is shown.
const TOGETHER: usize = 2;
/// Not more memory than this for a moving picture.
const ROOM: usize = 60_000_000;

/// One picture and how long it stays; None: that was all.
pub type Frame = Option<(RgbaImage, Duration)>;

#[derive(Default)]
pub struct State {
    /// Which file, and its place in the folder.
    now: Option<(usize, PathBuf)>,
    /// Another number: what still comes of the old one is not wanted any more.
    round: Arc<AtomicU64>,
    frames: Vec<(Image, Duration)>,
    shown: usize,
    all: bool,
}

/// May it move? (Whether a GIF really does is looked up beside the window.)
fn may_play(path: &Path) -> bool {
    let ending = path.extension().and_then(|ending| ending.to_str()).unwrap_or("").to_lowercase();
    decode::is_video(path) || ["gif", "webp", "png", "apng", "jxl"].contains(&ending.as_str())
}

/// Where in a video the pictures come from: as many as are shown until it is through, equally far from each other.
fn moments(seconds: f64) -> Vec<f64> {
    if seconds <= 0.0 || !seconds.is_finite() {
        return vec![0.0];
    }
    let count = ((seconds.min(THROUGH) * A_SECOND).round() as usize).max(2);
    // (Not the very end: there is often nothing any more.)
    (0..count).map(|n| seconds * (n as f64 + 0.3) / count as f64).collect()
}

/// Sends the pictures one by one, as long as `wanted` says so.
fn make(path: &Path, side: u32, wanted: &dyn Fn() -> bool, tell: &dyn Fn(Frame)) {
    if decode::is_video(path) {
        let seconds = video::facts(path).and_then(|facts| facts.seconds).unwrap_or(0.0);
        'all: for some in moments(seconds).chunks(TOGETHER) {
            if !wanted() {
                return;
            }
            let made: Vec<Option<RgbaImage>> = std::thread::scope(|threads| {
                let work = |second: f64| threads.spawn(move || video::picture_at(path, side, second));
                let running: Vec<_> = some.iter().map(|second| work(*second)).collect();
                running.into_iter().map(|one| one.join().ok().flatten()).collect()
            });
            for picture in made {
                // (Without a program for it there is none.)
                let Some(picture) = picture else { break 'all };
                tell(Some((picture, EACH)));
            }
        }
    } else if animation_info(path).is_some() {
        let mut room = ROOM;
        for frame in read_frames(path).into_iter().flatten().map_while(Result::ok) {
            if !wanted() {
                return;
            }
            let (width, height) = (frame.image.width(), frame.image.height());
            let small =
                if width.max(height) > side { frame.image.thumbnail(side, side) } else { frame.image };
            let small = small.to_rgba8();
            let Some(left) = room.checked_sub(small.len()) else { break };
            room = left;
            tell(Some((small, time_on_screen(frame.delay))));
        }
    }
    tell(None);
}

impl App {
    /// The mouse is on another tile, or on none.
    pub(super) fn rests_on(self: &Rc<App>, tile: Option<usize>) {
        self.stop_playing();
        let (Some(i), true) = (tile, self.st.borrow().settings.hover_play) else { return };
        let path = self.st.borrow().grid.files.get(i).map(|file| file.path.clone());
        if let Some(path) = path.filter(|path| may_play(path)) {
            self.later(&self.timers.play, REST, move |app| app.play(i, &path));
        }
    }

    pub(super) fn stop_playing(&self) {
        self.timers.play.stop();
        let mut state = self.playing.borrow_mut();
        state.round.fetch_add(1, Ordering::Relaxed);
        if state.now.take().is_some() {
            state.frames.clear();
            let playing = self.ui();
            let playing = playing.global::<Playing>();
            playing.set_index(-1);
            playing.set_picture(Image::default());
        }
    }

    fn play(&self, i: usize, path: &Path) {
        let round = {
            let mut state = self.playing.borrow_mut();
            (state.now, state.shown, state.all) = (Some((i, path.to_path_buf())), 0, false);
            state.frames.clear();
            state.round.clone()
        };
        let (side, mine) = (self.st.borrow().grid.side(), round.load(Ordering::Relaxed));
        let (tell, path) = (self.tell.clone(), path.to_path_buf());
        std::thread::spawn(move || {
            let wanted = || round.load(Ordering::Relaxed) == mine;
            // (A damaged file may trip a reader up.)
            let work = || make(&path, side, &wanted, &|frame| tell.tell(News::Frame(mine, frame)));
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).is_err() {
                tell.tell(News::Frame(mine, None));
            }
        });
    }

    pub(super) fn frame_ready(self: &Rc<App>, round: u64, frame: Frame) {
        let first = {
            let mut state = self.playing.borrow_mut();
            if state.now.is_none() || state.round.load(Ordering::Relaxed) != round {
                return;
            }
            match frame {
                Some((picture, stays)) => state.frames.push((image_of(&picture), stays)),
                None => state.all = true,
            }
            state.frames.len() == 1 && !state.all
        };
        if first {
            self.show_frame(0);
        }
    }

    fn show_frame(self: &Rc<App>, n: usize) {
        // Still the same tile? (It may have left without a word: another folder, a menu, the wheel.)
        let there = {
            let (state, st) = (self.playing.borrow(), self.st.borrow());
            state.now.as_ref().is_some_and(|(i, path)| {
                self.ui().get_hover() == *i as i32
                    && st.grid.files.get(*i).is_some_and(|file| file.path == *path)
            })
        };
        if !there {
            return self.stop_playing();
        }
        let (index, picture, stays) = {
            let mut state = self.playing.borrow_mut();
            let Some((picture, stays)) = state.frames.get(n).cloned() else { return };
            state.shown = n;
            (state.now.as_ref().map_or(-1, |(i, _)| *i as i32), picture, stays)
        };
        let ui = self.ui();
        let playing = ui.global::<Playing>();
        playing.set_picture(picture);
        playing.set_index(index);
        self.later(&self.timers.play, stays.as_millis() as u64, App::next_frame);
    }

    /// At the end it begins again. While more is still coming, the last one waits for it.
    fn next_frame(self: &Rc<App>) {
        let (next, count, all) = {
            let state = self.playing.borrow();
            (state.shown + 1, state.frames.len(), state.all)
        };
        match () {
            () if next < count => self.show_frame(next),
            () if !all => self.later(&self.timers.play, 100, App::next_frame),
            () if count > 1 => self.show_frame(0),
            () => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_video_is_through_in_ten_seconds() {
        let of = |seconds| moments(seconds);
        assert_eq!((of(0.4).len(), of(5.0).len(), of(10.0).len(), of(7200.0).len()), (2, 15, 30, 30));
        assert_eq!(EACH.as_millis(), 333);
        for seconds in [0.4, 5.0, 7200.0] {
            assert!(
                of(seconds).windows(2).all(|two| two[0] < two[1])
                    && of(seconds).iter().all(|at| *at < seconds)
            );
        }
        assert_eq!((of(0.0), of(f64::NAN)), (vec![0.0], vec![0.0]));
        assert!(
            may_play(Path::new("a.MP4")) && may_play(Path::new("a.Gif")) && !may_play(Path::new("a.jpg"))
        );
    }
}
