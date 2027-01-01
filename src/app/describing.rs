// Descriptions by a language model: the window for it, and the run that goes on behind the main window (src/describing).

use super::extensions::{service, service_name};
use super::ollama::{self, Told, TRANSLATOR};
use super::work::News;
use super::{model, name_of, App, DescribeForm, DescribeState, Tr};
use crate::ai::net::{place_of_server, Place};
use crate::ai::server::{Kind, Model, Server, KNOWN};
use crate::describe;
use crate::describing::geo;
use crate::describing::goals::Rights;
use crate::describing::run::{self, Job, Progress, Switch};
use crate::describing::store::Store;
use crate::plugins::{self, CLOUD_AI, LOCAL_AI};
use crate::settings::Settings;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The usual model of the script.
const USUAL: &str = "qwen3.5:9b";
/// In the order of the list; "" = no translation.
const LANGUAGES: [&str; 3] = ["", "hu", "de"];

/// A model, and where it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub server: String,
    pub kind: Kind,
    pub url: String,
    pub model: Model,
    /// The pictures go into the internet.
    pub internet: bool,
}

#[derive(Default)]
pub struct Describing {
    selected: Vec<PathBuf>,
    folder: PathBuf,
    /// Counts the questions to the disk and to the servers.
    asked: u64,
    /// That is being counted; stopped when something else is counted.
    counting: Switch,
    pub(super) scope: run::Scope,
    todo: Option<Vec<PathBuf>>,
    pub(super) models: Vec<Offered>,
    /// For the translation: also those that see nothing.
    translators: Vec<Offered>,
    /// A run.
    pub(super) running: Option<Switch>,
    /// It starts as soon as the models are known: the button in the sidebar.
    at_once: bool,
    /// The run is about chosen pictures: what was left of a folder is still left after it.
    few: bool,
    state: DescribeState,
}

pub(super) fn farthest(settings: &Settings) -> Place {
    if settings.describe_network {
        Place::Network
    } else {
        Place::Here
    }
}

/// All that there are, and why the own server gave none, or the service in the internet. Those on this computer come first.
fn models(own: &str, service: &str, farthest: Place) -> (Vec<Offered>, String) {
    let (mut found, mut why) =
        if plugins::is_on(LOCAL_AI) { near(own, farthest) } else { Default::default() };
    if plugins::is_on(CLOUD_AI) {
        match Server::new(Kind::OpenAi, service, farthest).and_then(|server| server.models()) {
            Ok(all) => found.extend(all.into_iter().map(|model| Offered {
                server: service_name(service),
                kind: Kind::OpenAi,
                url: service.into(),
                model,
                internet: true,
            })),
            Err(error) => why = error,
        }
    }
    if !plugins::is_on(LOCAL_AI) && !plugins::is_on(CLOUD_AI) {
        why = format!("{}{LOCAL_AI}", plugins::OFF);
    }
    (found, why)
}

fn near(own: &str, farthest: Place) -> (Vec<Offered>, String) {
    let own = own.trim().trim_end_matches('/');
    let kind = if own.ends_with("/v1") { Kind::OpenAi } else { Kind::Ollama };
    let own = (!own.is_empty()).then_some((own, own, kind));
    let mut why = String::new();
    let mut found: Vec<Offered> = Vec::new();
    for (server, url, kind) in own.into_iter().chain(KNOWN) {
        if found.iter().any(|known| known.url == url) {
            continue;
        }
        match Server::new(kind, url, farthest).and_then(|server| server.models()) {
            // (A model that really runs in a cloud is none on this computer.)
            Ok(all) => found.extend(all.into_iter().filter(|m| m.cloud.is_empty()).map(|model| Offered {
                server: server.into(),
                kind,
                url: url.into(),
                model,
                internet: false,
            })),
            // Only the own address: nobody has to have all the others.
            Err(error) if own.is_some_and(|own| own.0 == server) => why = format!("{server}: {error}"),
            Err(_) => {}
        }
    }
    (found, why)
}

impl App {
    /// `folder`: from the tree; None: the selected pictures, or the open folder.
    pub(super) fn open_describe(self: &Rc<App>, folder: Option<&Path>) {
        if self.st.borrow().describing.running.is_none() {
            let (folder, selected) = {
                let st = self.st.borrow();
                let selected: Vec<usize> = st.grid.pick.selected().iter().copied().collect();
                let selected = if folder.is_none() { st.grid.paths(&selected) } else { vec![] };
                (folder.map_or_else(|| st.folder.clone(), Path::to_path_buf), selected)
            };
            if !selected.is_empty() && self.asked_first(selected.clone()).is_empty() {
                return;
            }
            self.prepare_describe(folder, selected, false, false);
        }
        self.ui().set_describe_open(true);
    }

    /// The button in the sidebar: only the picture that is shown there. With the model that was used the last time it starts at once;
    /// the window opens if there is something to choose, or if the picture would go into the internet.
    pub(super) fn describe_this(self: &Rc<App>) {
        let (path, running) = {
            let st = self.st.borrow();
            (st.about.clone(), st.describing.running.is_some())
        };
        let Some(path) = path else { return };
        if running {
            return self.ui().set_describe_open(true);
        }
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let again = self.ui().get_about().ai_state == 1;
        self.prepare_describe(folder, vec![path], again, true);
    }

    /// When both are known, the models and what there is to do.
    fn start_at_once(self: &Rc<App>) {
        let known = {
            let mut st = self.st.borrow_mut();
            let now = &mut st.describing;
            if !now.at_once || now.state.looking || now.todo.is_none() {
                return;
            }
            now.at_once = false;
            now.todo.as_ref().is_some_and(|todo| !todo.is_empty())
        };
        self.ui().set_describe_soon(false);
        let before = self.st.borrow().settings.describe_model.clone();
        let model = self.chosen_model().filter(|one| !one.internet && one.model.name == before);
        if known && model.is_some() && self.chosen_translator().is_none_or(|one| !one.internet) {
            self.describe_start();
        } else {
            self.ui().set_describe_open(true);
        }
    }

    fn prepare_describe(self: &Rc<App>, folder: PathBuf, selected: Vec<PathBuf>, again: bool, at_once: bool) {
        let ui = self.ui();
        ui.set_describe_soon(at_once);
        {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            st.describing.at_once = at_once;
            st.describing.selected = selected;
            st.describing.selected.retain(|path| crate::sealed::is_open(path));
            st.describing.folder = folder;
            st.describing.state = DescribeState { todo: -1, ..DescribeState::default() };
            ui.set_describe_selected(st.describing.selected.len() as i32);
            ui.set_describe_folder(name_of(&st.describing.folder).into());
            let scope = if st.describing.selected.is_empty() { 2 } else { 0 };
            // The language of the program, if the user has not said something else.
            let own = super::language(st.settings.language.as_deref());
            let to = st.settings.describe_translate.clone().unwrap_or(own);
            let language = LANGUAGES.iter().position(|known| *known == to).unwrap_or(0) as i32;
            let files = st.settings.describe_files;
            ui.set_describe_form(DescribeForm { scope, language, files, again, ..DescribeForm::default() });
        }
        self.look_for_models();
        self.describe_scoped();
        self.show_places();
        self.open_ollama();
    }

    fn show_describing(&self) {
        self.ui().set_describe_state(self.st.borrow().describing.state.clone());
    }

    pub(super) fn look_for_models(&self) {
        let (own, service, farthest, needed) = {
            let mut st = self.st.borrow_mut();
            st.describing.models.clear();
            st.describing.translators.clear();
            st.describing.state.looking = true;
            let needed = ollama::needed(&st.settings, &self.own("ollama"));
            let service = service(&st.settings);
            (st.settings.describe_server.clone(), service, farthest(&st.settings), needed)
        };
        self.ui().set_describe_models(model(vec![]));
        self.ui().set_describe_translators(model(vec![]));
        self.show_describing();
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let started = ollama::start(needed.as_ref());
            let (models, why) = models(&own, &service, farthest);
            // (The own one that does not start is worth more than a server that is not there.)
            let why = started.err().unwrap_or(why);
            tell.tell(News::Ollama(Told::Runs(ollama::runs())));
            tell.tell(News::Models(models, why));
        });
    }

    pub(super) fn models_found(self: &Rc<App>, found: Vec<Offered>, why: String) {
        let ui = self.ui();
        let names = |all: &[Offered]| {
            model(all.iter().map(|one| format!("{}  ({})", one.model.name, one.server).into()).collect())
        };
        let (usual, translator) = {
            let mut st = self.st.borrow_mut();
            let see: Vec<Offered> =
                found.iter().filter(|one| one.model.sees != Some(false)).cloned().collect();
            // One in the internet only if it was used before: nothing goes there by itself.
            let before = |all: &[Offered], name: &str, server: &str| {
                all.iter().position(|one| one.model.name == name && one.url == server)
            };
            let place = |all: &[Offered], name: &str| {
                all.iter().position(|one| one.model.name == name && !one.internet)
            };
            let near = |all: &[Offered]| all.iter().position(|one| !one.internet);
            let (name, server) = (&st.settings.describe_model, &st.settings.describe_model_server);
            let usual = before(&see, name, server).or_else(|| place(&see, name));
            let usual = usual.or_else(|| place(&see, USUAL)).or_else(|| near(&see));
            // Without the usual one the model that describes translates, too.
            let (name, server) = (&st.settings.describe_translator, &st.settings.describe_translator_server);
            let translator = before(&found, name, server).or_else(|| place(&found, name));
            let translator = translator.or_else(|| place(&found, TRANSLATOR));
            let translator = translator.or_else(|| before(&found, &see[usual?].model.name, &see[usual?].url));
            // (-1: none of them; the user has to choose.)
            let index = |place: Option<usize>| place.map_or(-1, |place| place as i32);
            let (usual, translator) = (index(usual), index(translator));
            st.describing.state.looking = false;
            st.describing.state.off = !plugins::is_on(LOCAL_AI);
            st.describing.state.problem = self.plugin_words(&why);
            ui.set_describe_models(names(&see));
            ui.set_describe_translators(names(&found));
            (st.describing.models, st.describing.translators) = (see, found);
            (usual, translator)
        };
        let form = ui.get_describe_form();
        ui.set_describe_form(DescribeForm { model: usual, translator, ..form });
        self.show_describing();
        self.describe_model_chosen();
        self.start_at_once();
    }

    fn describe_database(&self) -> PathBuf {
        let st = self.st.borrow();
        let usual = super::search::describe_file(&st.settings);
        let usual = usual.unwrap_or_else(|| self.own("descriptions").join("photos.db"));
        // (A folder with a database of its own.)
        describe::file_for(&st.describing.folder.join("x"), None).unwrap_or(usual)
    }

    /// Counts what the window is about now.
    pub(super) fn describe_scoped(&self) {
        let form = self.ui().get_describe_form();
        let database = self.describe_database();
        let (scope, asked, switch) = {
            let mut st = self.st.borrow_mut();
            let now = &mut st.describing;
            now.counting.stop();
            now.counting = Switch::default();
            now.asked += 1;
            now.todo = None;
            now.state.todo = -1;
            let folder = super::search::real(&now.folder);
            let places = if form.scope == 0 { now.selected.clone() } else { vec![folder] };
            now.scope = run::Scope { places, below: form.scope != 1 };
            (now.scope.clone(), now.asked, now.counting.clone())
        };
        self.show_describing();
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let (all, todo) = run::look(&scope, &database, form.again, &switch);
            let texts =
                Some(&database).filter(|file| file.is_file()).and_then(|file| Store::open_to_read(file).ok());
            let texts = texts
                .and_then(|store| store.to_translate(|path| scope.holds(path)).ok())
                .map_or(0, |all| all.len());
            if !switch.stopped() {
                tell.tell(News::ToDescribe { asked, all, todo, texts });
            }
        });
    }

    pub(super) fn to_describe(self: &Rc<App>, asked: u64, all: usize, todo: Vec<PathBuf>, texts: usize) {
        {
            let now = &mut self.st.borrow_mut().describing;
            if now.asked != asked || now.running.is_some() {
                return;
            }
            (now.state.total, now.state.todo, now.state.texts) =
                (all as i32, todo.len() as i32, texts as i32);
            now.state.sealed = todo.iter().any(|path| crate::sealed::is_sealed(path));
            now.todo = Some(todo);
        }
        self.describe_model_chosen();
        self.start_at_once();
    }

    /// How long it will take with this model.
    pub(super) fn describe_model_chosen(&self) {
        let database = self.describe_database();
        let place = |one: &Offered| match place_of_server(&one.url) {
            _ if one.internet => 2,
            Some(Place::Here) => 0,
            _ => 1,
        };
        let chosen = self.chosen_model();
        let where_to = chosen.as_ref().map_or(0, place);
        let service = chosen.filter(|one| one.internet).map(|one| one.server).unwrap_or_default();
        let translator = self.chosen_translator().filter(|one| one.internet && where_to < 2);
        let translator = translator.map(|one| one.server).unwrap_or_default();
        let seconds = self.chosen_model().filter(|_| database.is_file()).and_then(|one| {
            // (Two at a time: the time of one is not the time from one to the next.)
            Store::open_to_read(&database).ok()?.seconds(&one.model.name).ok()?.map(|seconds| seconds / 1.6)
        });
        {
            let mut st = self.st.borrow_mut();
            let todo = f64::from(st.describing.state.todo.max(0));
            let text = seconds.map(|seconds| self.time_text(seconds * todo)).unwrap_or_default();
            st.describing.state.time = text;
            st.describing.state.place = where_to;
            st.describing.state.service = service.into();
            st.describing.state.translated_at = translator.into();
        }
        self.show_describing();
    }

    fn chosen_model(&self) -> Option<Offered> {
        let index = usize::try_from(self.ui().get_describe_form().model).ok()?;
        self.st.borrow().describing.models.get(index).cloned()
    }

    /// None: no translation is wanted.
    fn chosen_translator(&self) -> Option<Offered> {
        let form = self.ui().get_describe_form();
        let index = usize::try_from(form.translator).ok().filter(|_| form.language > 0);
        let chosen = index.and_then(|index| self.st.borrow().describing.translators.get(index).cloned());
        // (Without another one the model that describes translates, too.)
        chosen.or_else(|| self.chosen_model().filter(|_| form.language > 0))
    }

    fn time_text(&self, seconds: f64) -> slint::SharedString {
        let all = seconds.max(0.0).round() as i64;
        let ui = self.ui();
        ui.global::<Tr>().invoke_duration(
            (all / 86400) as i32,
            (all / 3600 % 24) as i32,
            (all / 60 % 60) as i32,
            (all % 60) as i32,
        )
    }

    pub(super) fn describe_start(self: &Rc<App>) {
        let Some(offered) = self.chosen_model() else { return };
        let form = self.ui().get_describe_form();
        let to = LANGUAGES[(form.language.max(0) as usize).min(2)];
        let todo = {
            let now = &mut self.st.borrow_mut().describing;
            let something = |todo: &Vec<PathBuf>| !todo.is_empty() || (!to.is_empty() && now.state.texts > 0);
            now.todo.take_if(|todo| something(todo))
        };
        let Some(todo) = todo else { return };
        let database = self.describe_database();
        let new = !database.is_file();
        let switch = Switch::default();
        let translator = self.chosen_translator();
        let (job, farthest) = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            st.settings.describe_model = offered.model.name.clone();
            st.settings.describe_model_server = offered.url.clone();
            st.settings.describe_translate = Some(to.to_string());
            let translation = translator.filter(|_| !to.is_empty()).map(|one| {
                st.settings.describe_translator = one.model.name.clone();
                st.settings.describe_translator_server = one.url.clone();
                run::Translation { kind: one.kind, url: one.url, model: one.model, to: to.into() }
            });
            // To go on after a restart; not when all are done again. (A few chosen ones change nothing about what was left before.)
            st.describing.few = form.scope == 0;
            if !st.describing.few {
                let folder = || (st.describing.folder.clone(), form.scope == 2);
                st.settings.describe_left = (!form.again).then(folder);
            }
            let text =
                |file: &Option<PathBuf>| file.as_ref().and_then(|file| std::fs::read_to_string(file).ok());
            let job = Job {
                scope: st.describing.scope.clone(),
                translation,
                todo,
                database: database.clone(),
                model: offered.model.clone(),
                side: st.settings.describe_side,
                question: text(&st.settings.describe_question),
                system: text(&st.settings.describe_system),
                again: form.again,
                ollama: ollama::needed(&st.settings, &self.own("ollama")),
                places: geo::usual(&self.own("geo")),
                kde: st.settings.describe_kde,
                files: form.files,
                rights: Rights {
                    copyright: st.settings.describe_copyright.clone(),
                    creator: st.settings.describe_creator.clone(),
                },
            };
            st.settings.describe_files = form.files;
            st.describing.running = Some(switch.clone());
            st.describing.state =
                DescribeState { running: true, all: job.todo.len() as i32, ..DescribeState::default() };
            (job, farthest(&st.settings))
        };
        if new {
            // The index has to know of it, too.
            if let Err(error) = Store::open(&database) {
                self.st.borrow_mut().describing.running = None;
                self.ui().set_describe_open(false);
                return self.toast(error.to_string(), false);
            }
            self.st.borrow_mut().settings.describe_file = Some(database);
            self.plan_index();
            self.plan_describe();
        }
        self.save();
        self.show_describing();
        self.ui().set_describe_left("".into());
        let tell = self.tell.clone();
        let server = move || {
            // (Another server needs no Ollama.)
            if offered.url == ollama::ADDRESS {
                ollama::start(job.ollama.as_ref())?;
            }
            Server::new(offered.kind, &offered.url, farthest).map(|server| (server, job))
        };
        std::thread::spawn(move || match server() {
            Ok((server, job)) => {
                run::run(&job, &server, &switch, &|progress| tell.tell(News::Describing(Box::new(progress))))
            }
            Err(error) => {
                tell.tell(News::Describing(Box::new(Progress { ended: true, error, ..Progress::default() })));
            }
        });
    }

    pub(super) fn describe_pause(&self) {
        if let Some(switch) = &self.st.borrow().describing.running {
            switch.pause(!switch.paused());
        }
    }

    pub(super) fn describe_stop(&self) {
        if let Some(switch) = &self.st.borrow().describing.running {
            switch.stop();
        }
    }

    pub(super) fn described(self: &Rc<App>, progress: &Progress) {
        let left = progress.left.map(|left| self.time_text(left)).unwrap_or_default();
        let end = progress.left.and_then(|left| chrono::Duration::try_seconds(left as i64));
        let end = end.and_then(|left| chrono::Local::now().checked_add_signed(left));
        let described =
            if progress.phase == run::Phase::Describing { progress.done } else { progress.described };
        let same = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            st.describing.state = DescribeState {
                running: !progress.ended,
                ended: progress.ended,
                paused: progress.paused,
                waiting: progress.waiting,
                done: progress.done as i32,
                failed: progress.failed as i32,
                all: progress.all as i32,
                phase: progress.phase as i32,
                whole: progress.whole,
                left,
                end: end.map(|end| end.format("%m-%d %H:%M").to_string()).unwrap_or_default().into(),
                file: name_of(&progress.last).into(),
                title: progress.title.as_str().into(),
                text: progress.description.as_str().into(),
                error: progress.error.as_str().into(),
                ..DescribeState::default()
            };
            if progress.ended {
                st.describing.running = None;
                if progress.whole && !st.describing.few {
                    st.settings.describe_left = None;
                }
            }
            st.about.clone().filter(|path| *path == progress.last)
        };
        self.show_describing();
        if same.is_some() {
            // The sidebar shows this very picture.
            self.look_again();
        }
        if progress.ended {
            self.for_digikam();
            self.save();
            self.show_left();
            self.find(false);
            if !self.ui().get_describe_open() {
                let ui = self.ui();
                let done = ui
                    .global::<Tr>()
                    .invoke_descriptions_ended(described as i32, progress.error.as_str().into());
                self.toast(done, false);
            }
        }
    }

    /// Something was begun and is not finished: the status bar offers to go on.
    pub(super) fn show_left(&self) {
        let st = self.st.borrow();
        let left = st.settings.describe_left.as_ref().filter(|_| st.describing.running.is_none());
        self.ui().set_describe_left(left.map(|(folder, _)| name_of(folder)).unwrap_or_default().into());
    }

    pub(super) fn describe_go_on(self: &Rc<App>) {
        let Some((folder, below)) = self.st.borrow().settings.describe_left.clone() else { return };
        self.open_describe(Some(&folder));
        let form = self.ui().get_describe_form();
        if !below && form.scope != 1 {
            self.ui().set_describe_form(DescribeForm { scope: 1, ..form });
            self.describe_scoped();
        }
    }

    pub(super) fn describe_forget(&self) {
        self.st.borrow_mut().settings.describe_left = None;
        self.save();
        self.show_left();
    }

    pub(super) fn close_describe(&self) {
        let now = &mut self.st.borrow_mut().describing;
        now.counting.stop();
        now.at_once = false;
        self.ui().set_describe_soon(false);
        self.ui().set_describe_open(false);
    }
}
