// Compares models, sizes and questions on a few pictures (src/describing/matrix.rs), and takes over the best of them.

use super::describing::{farthest, Offered};
use super::grid::image_of;
use super::work::{self, News};
use super::{model, name_of, App, MatrixChoice, MatrixColumn, MatrixRow, MatrixSaid, MatrixState};
use crate::describing::matrix::{self, Column, Matrix, Said};
use crate::describing::{ask, run};
use crate::{decode, start};
use slint::Image;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The same as in the settings; 0: as it is.
const SIDES: [u32; 4] = [1024, 2048, 4096, 0];
const COUNTS: [usize; 4] = [3, 5, 10, 20];

#[derive(Default)]
pub struct Comparing {
    models: Vec<(Offered, bool)>,
    sides: [bool; 4],
    /// None: the usual question.
    questions: Vec<(Option<PathBuf>, bool)>,
    count: usize,
    running: Option<run::Switch>,
    shown: Matrix,
    pictures: Vec<Image>,
    state: MatrixState,
}

/// So many, spread evenly over all of them.
fn some_of(all: Vec<PathBuf>, count: usize) -> Vec<PathBuf> {
    let step = (all.len() as f64 / count.max(1) as f64).max(1.0);
    let places = (0..count).map(|n| (n as f64 * step) as usize);
    places.filter_map(|place| all.get(place).cloned()).collect()
}

fn seconds(seconds: f64) -> slint::SharedString {
    format!("{seconds:.1} s").into()
}

impl App {
    fn matrix_folder(&self) -> PathBuf {
        self.own("matrix")
    }

    /// The last one that was made here.
    fn last_matrix(&self) -> Option<PathBuf> {
        let all = std::fs::read_dir(self.matrix_folder()).ok()?.flatten().map(|one| one.path());
        all.filter(|path| path.extension().is_some_and(|ending| ending == "json")).max()
    }

    pub(super) fn open_matrix(&self) {
        let ui = self.ui();
        let last = self.last_matrix().and_then(|file| Matrix::load(&file)).map(|one| one.begun);
        {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            let chosen = usize::try_from(ui.get_describe_form().model).ok();
            let all = &st.describing.models;
            let few = all.len() <= 3;
            let settings = &st.settings;
            let mut questions = vec![(None, true)];
            questions.extend(settings.describe_question.clone().map(|own| (Some(own), true)));
            // (What was chosen before stays as long as the program runs.)
            questions.extend(
                st.comparing
                    .questions
                    .drain(..)
                    .filter(|(file, _)| file.is_some() && *file != settings.describe_question),
            );
            st.comparing = Comparing {
                // (One in the internet only if the user wants it.)
                models: all
                    .iter()
                    .cloned()
                    .enumerate()
                    .map(|(n, one)| (n, few && !one.internet, one))
                    .map(|(n, on, one)| (one, on || Some(n) == chosen))
                    .collect(),
                sides: SIDES.map(|side| side == settings.describe_side),
                questions,
                count: 1,
                state: MatrixState { last: last.unwrap_or_default().into(), ..MatrixState::default() },
                ..Comparing::default()
            };
        }
        self.show_matrix_choices();
        ui.set_describe_open(false);
        ui.set_matrix_open(true);
    }

    fn show_matrix_choices(&self) {
        let ui = self.ui();
        let mut st = self.st.borrow_mut();
        let now = &mut st.comparing;
        let choice = |text: String, on: bool| MatrixChoice { text: text.into(), on };
        let tr = slint::ComponentHandle::global::<super::Tr>(&ui);
        ui.set_matrix_models(model(
            now.models
                .iter()
                .map(|(one, on)| choice(format!("{}  ({})", one.model.name, one.server), *on))
                .collect(),
        ));
        let side = |side: u32| if side == 0 { tr.invoke_as_it_is().into() } else { format!("{side} px") };
        ui.set_matrix_sides(model(
            SIDES.iter().zip(now.sides).map(|(one, on)| choice(side(*one), on)).collect(),
        ));
        let question =
            |file: &Option<PathBuf>| file.as_deref().map_or_else(|| tr.invoke_usual().into(), name_of);
        ui.set_matrix_questions(model(
            now.questions.iter().map(|(file, on)| choice(question(file), *on)).collect(),
        ));
        ui.set_matrix_counts(model(
            COUNTS.iter().enumerate().map(|(n, count)| choice(count.to_string(), n == now.count)).collect(),
        ));
        let on = |all: &[bool]| all.iter().filter(|on| **on).count();
        let models: Vec<bool> = now.models.iter().map(|(_, on)| *on).collect();
        let questions: Vec<bool> = now.questions.iter().map(|(_, on)| *on).collect();
        let all = on(&models) * on(&now.sides) * on(&questions) * COUNTS[now.count];
        now.state.planned = all as i32;
        ui.set_matrix_state(now.state.clone());
    }

    pub(super) fn matrix_turned(&self, kind: i32, index: i32) {
        let index = index.max(0) as usize;
        {
            let now = &mut self.st.borrow_mut().comparing;
            match kind {
                0 => now.models.get_mut(index).into_iter().for_each(|one| one.1 = !one.1),
                1 => now.sides.get_mut(index).into_iter().for_each(|one| *one = !*one),
                2 => now.questions.get_mut(index).into_iter().for_each(|one| one.1 = !one.1),
                _ => now.count = index.min(COUNTS.len() - 1),
            }
        }
        self.show_matrix_choices();
    }

    pub(super) fn matrix_question(&self, file: &Path) {
        {
            let now = &mut self.st.borrow_mut().comparing;
            let file = Some(file.to_path_buf());
            now.questions.retain(|(known, _)| *known != file);
            now.questions.push((file, true));
        }
        self.show_matrix_choices();
    }

    pub(super) fn matrix_act(self: &Rc<App>, what: &str) {
        match what {
            "begin" => self.matrix_begin(),
            "stop" => {
                if let Some(switch) = &self.st.borrow().comparing.running {
                    switch.stop();
                }
            }
            "question" => {
                let start = self.st.borrow().folder.clone();
                work::choose(work::For::MatrixQuestion, start, self.tell.clone());
            }
            "last" => {
                if let Some(last) = self.last_matrix().and_then(|file| Matrix::load(&file)) {
                    self.look_at_pictures(&last.pictures);
                    self.matrix_news(last, true);
                }
            }
            "back" => {
                self.st.borrow_mut().comparing.state.answers = false;
                self.show_matrix_choices();
            }
            "text" => {
                let (text, begun) = {
                    let st = self.st.borrow();
                    (st.comparing.shown.text(), st.comparing.shown.begun.clone())
                };
                let file = self.matrix_folder().join(format!("{}.md", file_name(&begun)));
                match std::fs::create_dir_all(self.matrix_folder()).and_then(|()| std::fs::write(&file, text))
                {
                    Ok(()) => self.started(start::open(&file), ""),
                    Err(error) => self.toast(error.to_string(), false),
                }
            }
            _ => {
                self.ui().set_matrix_open(false);
                self.ui().set_describe_open(true);
            }
        }
    }

    /// The small pictures at the left, whenever they are ready.
    fn look_at_pictures(&self, pictures: &[PathBuf]) {
        self.st.borrow_mut().comparing.pictures.clear();
        let (pictures, tell) = (pictures.to_vec(), self.tell.clone());
        std::thread::spawn(move || {
            let all = pictures.iter().map(|path| decode::fitting(path, 340, 240)).collect();
            tell.tell(News::MatrixPictures(all));
        });
    }

    fn matrix_begin(&self) {
        let (ways, scope, count, farthest, system, switch, needed) = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            let now = &mut st.comparing;
            let models: Vec<_> = now
                .models
                .iter()
                .filter(|(_, on)| *on)
                .map(|(one, _)| (one.kind, one.url.clone(), one.model.clone()))
                .collect();
            let sides: Vec<u32> =
                SIDES.iter().zip(now.sides).filter(|(_, on)| *on).map(|(side, _)| *side).collect();
            let questions: Vec<_> =
                now.questions.iter().filter(|(_, on)| *on).map(|(file, _)| file.clone()).collect();
            let switch = run::Switch::default();
            now.running = Some(switch.clone());
            now.shown = Matrix::default();
            now.pictures.clear();
            now.state =
                MatrixState { answers: true, running: true, all: now.state.planned, ..now.state.clone() };
            now.state.error = "".into();
            now.state.done = 0;
            let system = st.settings.describe_system.as_ref();
            let system = system.and_then(|file| std::fs::read_to_string(file).ok());
            let system = system.as_deref().map(ask::of_file).unwrap_or_default();
            let scope = st.describing.scope.clone();
            (
                matrix::ways(&models, &questions, &sides),
                scope,
                COUNTS[now.count],
                farthest(&st.settings),
                system,
                switch,
                super::ollama::needed(&st.settings, &self.own("ollama")),
            )
        };
        self.show_matrix();
        let (tell, folder) = (self.tell.clone(), self.matrix_folder());
        std::thread::spawn(move || {
            // (With `again` the database is not needed: all of them.)
            let (_, all) = run::look(&scope, Path::new(""), true, &switch);
            let pictures = some_of(all, count);
            let small = pictures.iter().map(|path| decode::fitting(path, 340, 240)).collect();
            tell.tell(News::MatrixPictures(small));
            // (If it does not start, every answer of it says so.)
            if let Err(why) = super::ollama::start(needed.as_ref()) {
                eprintln!("exoimagebrowser: {why}");
            }
            let made = matrix::run(&pictures, &ways, farthest, &system, &switch, &|matrix| {
                tell.tell(News::Matrix(Box::new(matrix.clone()), false));
            });
            // (What was stopped before the first answer is not worth keeping.)
            if made.columns.iter().any(|column| !column.said.is_empty()) {
                let file = folder.join(format!("{}.json", file_name(&made.begun)));
                if let Err(error) = made.save(&file) {
                    eprintln!("exoimagebrowser: {}: {error}", file.display());
                }
            }
            tell.tell(News::Matrix(Box::new(made), true));
        });
    }

    pub(super) fn matrix_pictures(&self, pictures: Vec<Option<image::RgbaImage>>) {
        let pictures = pictures.iter().map(|one| one.as_ref().map(image_of).unwrap_or_default()).collect();
        self.st.borrow_mut().comparing.pictures = pictures;
        self.show_matrix();
    }

    pub(super) fn matrix_news(&self, made: Matrix, ended: bool) {
        {
            let now = &mut self.st.borrow_mut().comparing;
            now.state.answers = true;
            now.state.done = made.columns.iter().map(|column| column.said.len() as i32).sum();
            if ended {
                now.running = None;
                now.state.running = false;
                now.state.last = made.begun.as_str().into();
            } else {
                // (Fewer pictures than wanted may be there.)
                now.state.all = now.state.planned / COUNTS[now.count] as i32 * made.pictures.len() as i32;
            }
            now.state.begun = made.begun.as_str().into();
            now.shown = made;
        }
        self.show_matrix();
    }

    fn show_matrix(&self) {
        let ui = self.ui();
        let st = self.st.borrow();
        let now = &st.comparing;
        let used = |column: &Column| {
            column.model == st.settings.describe_model
                && column.side == st.settings.describe_side
                && column.question == st.settings.describe_question
        };
        let columns = now.shown.columns.iter().map(|column| MatrixColumn {
            name: column.name().into(),
            time: column.seconds().map(seconds).unwrap_or_default(),
            failed: column.failed() as i32,
            used: used(column),
        });
        ui.set_matrix_columns(model(columns.collect()));
        let said = |said: Option<&Said>| match said {
            None => MatrixSaid { waiting: now.state.running, ..MatrixSaid::default() },
            Some(said) => MatrixSaid {
                waiting: false,
                title: said.title.as_str().into(),
                text: said.description.as_str().into(),
                tags: said.tags.join(", ").into(),
                time: if said.error.is_empty() { seconds(said.seconds) } else { "".into() },
                error: said.error.as_str().into(),
            },
        };
        let rows = now.shown.pictures.iter().enumerate().map(|(n, path)| MatrixRow {
            name: name_of(path).into(),
            picture: now.pictures.get(n).cloned().unwrap_or_default(),
            said: model(now.shown.columns.iter().map(|column| said(column.said.get(n))).collect()),
        });
        ui.set_matrix_rows(model(rows.collect()));
        ui.set_matrix_state(now.state.clone());
    }

    /// The descriptions are made this way from now on.
    pub(super) fn matrix_take(&self, index: i32) {
        let name = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            let Some(column) = st.comparing.shown.columns.get(index.max(0) as usize) else { return };
            st.settings.describe_model = column.model.clone();
            st.settings.describe_model_server = column.server.clone();
            st.settings.describe_side = column.side;
            st.settings.describe_question = column.question.clone();
            column.name()
        };
        self.save();
        self.show_matrix();
        let ui = self.ui();
        let place = self.st.borrow().describing.models.iter().position(|one| {
            let st = self.st.borrow();
            one.model.name == st.settings.describe_model && one.url == st.settings.describe_model_server
        });
        if let Some(place) = place {
            let form = ui.get_describe_form();
            ui.set_describe_form(super::DescribeForm { model: place as i32, ..form });
            self.describe_model_chosen();
        }
        let tr = slint::ComponentHandle::global::<super::Tr>(&ui);
        self.toast(tr.invoke_used_from_now(name.into()), false);
    }
}

/// "2026-12-27 16:05" for a file.
fn file_name(begun: &str) -> String {
    begun.replace(':', "").replace(' ', "_")
}
