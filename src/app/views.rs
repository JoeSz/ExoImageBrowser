// The calendar and the map take the place of the pictures in the middle of the window. What both need: when and where every picture was taken,
// and small pictures of their own. Each of them belongs to an extension; without it its button is not there.

use super::calendar::Calendar;
use super::grid::image_of;
use super::map::Map;
use super::search::{describe_file, index_file};
use super::work::News;
use super::App;
use crate::index::query::{self, Click, Field};
use crate::index::shots::Shot;
use crate::index::Index;
use crate::plugins::{self, CALENDAR, MAP};
use crate::thumbs::{Loader, Thumb};
use slint::platform::Key;
use slint::{Image, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use std::sync::Arc;

/// The side of the small pictures here.
const SIDE: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Calendar,
    Map,
}

pub struct Views {
    pub open: Option<View>,
    pub shots: Arc<Vec<Shot>>,
    /// They have come from the index: when there are none now, there are none.
    pub read: bool,
    pub loader: Loader,
    /// Which shots the loader has, in its order.
    wanted: Vec<usize>,
    pub calendar: Calendar,
    pub map: Map,
}

impl Views {
    pub fn new(loader: Loader) -> Views {
        Views {
            open: None,
            shots: Arc::default(),
            read: false,
            loader,
            wanted: vec![],
            calendar: Calendar::default(),
            map: Map::default(),
        }
    }
}

pub fn model<T: Clone + 'static>(all: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(all))
}

impl Views {
    /// These shots are shown now, in this order; what is new among them is made in the background.
    pub fn want(&mut self, wanted: Vec<usize>) {
        if self.wanted == wanted {
            return;
        }
        let files = wanted.iter().filter_map(|place| self.shots.get(*place)).map(|shot| shot.file.clone());
        self.loader.set_files(files.collect(), SIDE);
        self.loader.look(0..wanted.len());
        self.wanted = wanted;
    }
}

/// An empty one as long as it is not ready.
pub fn small(loader: &Loader, place: usize) -> Image {
    match loader.get(place) {
        Thumb::Ready(picture) => image_of(&picture),
        _ => Image::default(),
    }
}

impl App {
    /// Which buttons are there.
    pub(super) fn show_view_buttons(self: &Rc<App>) {
        let ui = self.ui();
        ui.set_has_calendar(plugins::is_on(CALENDAR));
        ui.set_has_map(plugins::is_on(MAP));
        self.show_settings();
        self.show_foreign();
        let gone = match self.views.borrow().open {
            Some(View::Calendar) => !plugins::is_on(CALENDAR),
            Some(View::Map) => !plugins::is_on(MAP),
            None => false,
        };
        if gone {
            self.open_page(None);
        }
    }

    pub(super) fn has_page(&self) -> bool {
        self.views.borrow().open.is_some()
    }

    /// None: the pictures again.
    pub(super) fn open_page(self: &Rc<App>, view: Option<View>) {
        let before = std::mem::replace(&mut self.views.borrow_mut().open, view);
        if before == view {
            return;
        }
        self.ui().set_page(view.map_or(0, |view| if view == View::Calendar { 1 } else { 2 }));
        self.ui().invoke_focus_keys();
        if view.is_none() {
            return self.show();
        }
        if self.is_sorting() {
            self.set_sorting(false);
        }
        // The index may have learned something since the last time.
        self.read_shots();
        match view {
            Some(View::Calendar) => self.show_calendar(),
            Some(View::Map) => self.show_map(),
            None => {}
        }
    }

    /// If one of the pages is open.
    pub(super) fn read_shots(&self) {
        if self.views.borrow().open.is_none() {
            return;
        }
        let (index, describe) = {
            let settings = &self.st.borrow().settings;
            (index_file(settings, &self.keeps.borrow()), describe_file(settings))
        };
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let shots = Index::open(&index, describe.as_deref()).and_then(|index| index.shots(None));
            tell.tell(News::Shots(shots.map_err(|error| error.to_string())));
        });
    }

    pub(super) fn shots_read(self: &Rc<App>, shots: Result<Vec<Shot>, String>) {
        match shots {
            Ok(shots) => {
                let views = &mut *self.views.borrow_mut();
                (views.shots, views.read) = (Arc::new(shots), true);
            }
            Err(why) => return self.view_trouble(&why),
        }
        let open = self.views.borrow().open;
        match open {
            Some(View::Calendar) => self.count_days(),
            Some(View::Map) => self.map_begins(),
            None => {}
        }
    }

    pub(super) fn view_trouble(&self, why: &str) {
        self.toast(self.plugin_words(why), false);
    }

    /// Some small pictures are ready.
    pub(super) fn view_pictures(&self) {
        let open = self.views.borrow().open;
        match open {
            Some(View::Calendar) => self.show_calendar(),
            Some(View::Map) => self.show_bubbles(),
            None => {}
        }
    }

    /// Back to the pictures: those of this day or area, wherever they lie.
    pub(super) fn leave_page(self: &Rc<App>, field: Field, value: &str) {
        let text = query::toggle("", field, value, Click::Add, self.language());
        self.open_page(None);
        {
            let looking = &mut self.st.borrow_mut().looking;
            (looking.everywhere, looking.alike, looking.text) = (true, None, text);
        }
        self.look();
    }

    /// A click on a small picture below the calendar or beside the map: that one is opened.
    pub(super) fn open_shot(self: &Rc<App>, shot: Option<usize>) {
        let file =
            shot.and_then(|shot| self.views.borrow().shots.get(shot).map(|shot| shot.file.path.clone()));
        file.into_iter().for_each(|file| self.open_file(&file));
    }

    /// The keys while there are no pictures to be seen: nothing may happen to a picture that nobody sees.
    pub(super) fn key_on_page(self: &Rc<App>, text: &str, ctrl: bool) -> Option<bool> {
        let is = |key: Key| text == SharedString::from(key).as_str();
        let calendar = self.views.borrow().open == Some(View::Calendar);
        if ctrl {
            let other = matches!(text.to_lowercase().as_str(), "f" | "l" | "," | "q")
                || [Key::F1, Key::F2, Key::F3, Key::F4, Key::F5].into_iter().any(is);
            return if other { None } else { Some(false) };
        }
        match () {
            () if is(Key::Escape) => self.open_page(None),
            () if is(Key::LeftArrow) && calendar => self.calendar_act("calendar-back"),
            () if is(Key::RightArrow) && calendar => self.calendar_act("calendar-forward"),
            () => return Some(false),
        }
        Some(true)
    }
}
