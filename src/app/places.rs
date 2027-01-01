// Names of places need data that is loaded once (src/describing/geo_load.rs). One button asks and does all of it; it is in the
// settings and in the window for describing, and both show how far it is.

use super::work::News;
use super::{text_of, App, Places, SettingsWindow, Tr};
use crate::describing::{geo, geo_load};
use geo_load::Step;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Default)]
pub struct Loading {
    /// Some: it is going on; true stops it.
    stop: Option<Arc<AtomicBool>>,
    /// What was heard last of it.
    step: Option<Step>,
}

impl App {
    /// The one that is used, if there is any.
    fn places_file(&self) -> Option<PathBuf> {
        geo::usual(&self.own("geo")).into_iter().find(|file| file.is_file())
    }

    pub(super) fn show_places(&self) {
        let there = self.places_file();
        let place = text_of(&there.clone().unwrap_or_else(|| geo_load::target(&self.own("geo"))));
        let (mut state, mut percent, mut problem) = (if there.is_some() { 0 } else { 1 }, 0, "".into());
        match &self.st.borrow().places.step {
            Some(Step::Loading(part)) => (state, percent) = (2, *part as i32),
            Some(Step::Making) => state = 3,
            Some(Step::Failed(error)) => (state, problem) = (4, error.as_str().into()),
            _ => {}
        }
        let show = |places: Places| {
            places.set_file(place.clone());
            places.set_percent(percent);
            places.set_problem(slint::SharedString::clone(&problem));
            places.set_state(state);
        };
        show(self.ui().global::<Places>());
        if let Some(options) = self.options() {
            show(options.window.global::<Places>());
        }
    }

    pub(super) fn connect_places(self: &Rc<App>, places: &Places) {
        let weak = Rc::downgrade(self);
        places.on_load(move || {
            if let Some(app) = weak.upgrade() {
                app.load_places(geo_load::FROM);
            }
        });
        let weak = Rc::downgrade(self);
        places.on_stop(move || {
            if let Some(stop) = weak.upgrade().and_then(|app| app.st.borrow().places.stop.clone()) {
                stop.store(true, Ordering::Relaxed);
            }
        });
    }

    pub(super) fn connect_places_of(self: &Rc<App>, window: &SettingsWindow) {
        self.connect_places(&window.global::<Places>());
    }

    pub(super) fn load_places(self: &Rc<App>, from: &'static str) {
        if self.st.borrow().places.stop.is_some() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let described = {
            let mut st = self.st.borrow_mut();
            st.places = Loading { stop: Some(stop.clone()), step: Some(Step::Loading(0)) };
            // (A setting may say that nothing is written into it. Then the file is none.)
            let known = super::search::describe_file(&st.settings);
            let known = known.unwrap_or_else(|| self.own("descriptions").join("photos.db"));
            if st.settings.describe_write {
                known
            } else {
                PathBuf::new()
            }
        };
        self.show_places();
        let (file, tell) = (geo_load::target(&self.own("geo")), self.tell.clone());
        std::thread::spawn(move || {
            geo_load::run(from, &file, &described, &stop, &|step| tell.tell(News::Places(step)));
        });
    }

    pub(super) fn places_told(self: &Rc<App>, step: Step) {
        let ended = !matches!(step, Step::Loading(_) | Step::Making);
        {
            let places = &mut self.st.borrow_mut().places;
            places.step = Some(step.clone());
            if ended {
                places.stop = None;
            }
        }
        self.show_places();
        if let Step::Ready(named) = step {
            self.toast(self.ui().global::<Tr>().invoke_places_ready(named as i32), false);
            if named > 0 {
                self.for_digikam();
                // (A search for a place finds something now.)
                self.in_both(|app| {
                    let on = app.st.borrow().looking.is_on();
                    app.find(on);
                });
            }
        }
    }
}
