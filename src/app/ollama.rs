// Ollama with a model that sees pictures, set up with one question, started when it is needed, and ended with this program. Two plugins do
// the work: "ollama-setup" loads, sets up and removes it, "local-ai" starts and ends it (src/ai/ollama.rs). Here is what the question says,
// and how far it is; both are in the settings and in the window for describing. What the viewer has set up is used here, too, and the
// other way round (the shared code: exoimage-core, setup/ollama.rs).

use super::work::{self, For, News};
use super::{model, text_of, App, Ollama, SettingsWindow, Tr};
use crate::ai::ollama as held;
use crate::plugins::{self, LOCAL_AI, OLLAMA_SETUP};
use crate::settings::Settings;
use exoimage_core::setup::computer::{self, Card};
use exoimage_core::setup::download::STOPPED;
pub use exoimage_core::setup::ollama::ADDRESS;
use exoimage_core::setup::ollama::{self, Sizes, OFFERS};
use exoimage_core::setup::running::answers;
use serde_json::Value;
use slint::{ComponentHandle, SharedString};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Translates better than the ones that see; only if the user wants it. Its size is that of its files at ollama.com.
pub const TRANSLATOR: &str = "qwen3.6:35b-a3b";
const TRANSLATOR_SIZE: u64 = 22_621_314_381;

/// How far it is, for the thread of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// Whether an Ollama answers.
    Runs(bool),
    /// 1 the program, 2 the model, 3 its first start, 4 the model for translations; and how much of 1000.
    Step(i32, i32),
    /// These models are there now and shall be used; and what went wrong.
    Ended(Vec<Wanted>, Result<(), String>),
    Removed(Result<(), String>),
}

/// A model, and what it is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    Describes(String),
    Translates(String),
}

#[derive(Default)]
pub struct Setup {
    /// The question is shown; with what it says.
    asks: Option<Facts>,
    /// Some: it works; true stops it.
    stop: Option<Arc<AtomicBool>>,
    /// None: nobody has looked yet.
    runs: Option<bool>,
    step: (i32, i32),
    problem: String,
}

struct Facts {
    /// With each of the offered models, and without one.
    sizes: Vec<Sizes>,
    /// Of the model for translations, if it is not there.
    translator: u64,
    /// The fuller one of both disks; None: unknown.
    free: Option<u64>,
    card: Card,
}

fn typed(text: &str) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let text = text.trim();
    home.join(text.strip_prefix("~/").unwrap_or(text))
}

fn gigabytes(bytes: u64) -> i32 {
    bytes.div_ceil(1_000_000_000) as i32
}

/// Where the viewer and this program put it if nothing else is said: beside the common folder of all AI programs ("~/.ai/models"), if
/// there is one, else to their own data. The first one is where a new one goes.
fn usual_folders(common: Option<&Path>, data: &Path, viewer: &[PathBuf]) -> Vec<PathBuf> {
    let common = common
        .and_then(Path::parent)
        .filter(|parent| parent.file_name().is_some_and(|name| name == ".ai"))
        .map(|parent| parent.join("ollama"));
    let own = Some(data.join("ollama"));
    common.into_iter().chain(own).chain(viewer.iter().map(|viewer| viewer.join("ollama"))).collect()
}

fn common_folder() -> Option<PathBuf> {
    let told = std::env::var_os("AI_MODELS").map(PathBuf::from);
    let usual = std::env::home_dir().map(|home| home.join(".ai").join("models"));
    [told, usual].into_iter().flatten().find(|folder| folder.is_absolute() && folder.is_dir())
}

/// Where it is, or where it would go; without what the user has said.
fn usual_folder(settings: &Settings, data: &Path) -> PathBuf {
    let viewer = crate::start::viewer_folders(settings.viewer.as_deref());
    let all = usual_folders(common_folder().as_deref(), data, &viewer);
    let there = all.iter().find(|folder| ollama::is_there(folder));
    there.or(all.first()).cloned().unwrap_or_default()
}

/// The folder of the program, and that of the models.
fn folders(settings: &Settings, data: &Path) -> (PathBuf, PathBuf) {
    let folder = settings.ollama_folder.clone().unwrap_or_else(|| usual_folder(settings, data));
    let models = settings.ollama_models.clone().unwrap_or_else(|| ollama::usual_models(&folder));
    (folder, models)
}

/// The one that was set up, if it may start by itself. For `ollama::make_sure`, on another thread.
pub(super) fn needed(settings: &Settings, data: &Path) -> Option<(PathBuf, PathBuf)> {
    let all = folders(settings, data);
    let wanted = settings.ollama_by_itself && plugins::is_on(LOCAL_AI);
    (wanted && ollama::is_there(&all.0)).then_some(all)
}

/// Waits until it answers; nothing if it is not needed, or if one runs already. Not on the thread of the window.
pub(super) fn start(needed: Option<&(PathBuf, PathBuf)>) -> Result<(), String> {
    needed.map_or(Ok(()), |(folder, models)| {
        held::make_sure(folder, models).map_err(|why| format!("Ollama: {why}"))
    })
}

pub(super) fn runs() -> bool {
    answers(ADDRESS)
}

/// The work of the plugin "ollama-setup": what is there afterwards, and how it went. Waits.
fn by_plugin(
    action: &'static str,
    set: Vec<(&'static str, String)>,
    report: &dyn Fn(i32, u64, u64),
    stop: &Arc<AtomicBool>,
) -> (Vec<Wanted>, Result<(), String>) {
    let (say, said) = std::sync::mpsc::channel::<Value>();
    let other = move |message: &Value| _ = say.send(message.clone());
    let cancelled = Arc::clone(stop);
    let order = std::thread::spawn(move || {
        plugins::order(OLLAMA_SETUP, action, set, cancelled, Some(Box::new(other))).map(|_| ())
    });
    let mut wanted = Vec::new();
    // (Ends when the order has ended.)
    for message in said {
        let step = message["step"].as_i64().unwrap_or(0) as i32;
        match (message["type"].as_str(), message["model"].as_str()) {
            (Some("step"), _) => report(step, message["share"].as_u64().unwrap_or(0), 1000),
            (Some("ready"), Some(model)) if step == 4 => wanted.push(Wanted::Translates(model.into())),
            (Some("ready"), Some(model)) => wanted.push(Wanted::Describes(model.into())),
            _ => {}
        }
    }
    (wanted, order.join().unwrap_or_else(|_| Err("the plugin has ended".into())))
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl App {
    fn ollama_folders(&self) -> (PathBuf, PathBuf) {
        folders(&self.st.borrow().settings, &self.data)
    }

    /// `texts`: also the folders. (Not while somebody is typing them.)
    fn show_ollama(&self, texts: bool) {
        let (folder, models) = self.ollama_folders();
        let st = self.st.borrow();
        let now = &st.setup;
        let can = plugins::is_on(OLLAMA_SETUP);
        let state = match () {
            () if now.stop.is_some() => 3,
            () if now.asks.is_some() => 2,
            // (Without its plugin nobody could ask it.)
            () if !plugins::is_on(LOCAL_AI) => 0,
            () if ollama::is_there(&folder) => 4,
            () if can && ollama::is_possible() && now.runs == Some(false) => 1,
            () => 0,
        };
        let stopping = now.stop.as_ref().is_some_and(|stop| stop.load(Ordering::Relaxed));
        let show = |window: Ollama| {
            if let Some(facts) = &now.asks {
                let all =
                    |of: fn(&Sizes) -> u64| model(facts.sizes.iter().map(|one| gigabytes(of(one))).collect());
                window.set_download(all(|sizes| sizes.download));
                window.set_room(all(|sizes| sizes.room));
                window.set_translator_size(gigabytes(facts.translator));
                window.set_free(facts.free.map_or(i32::MAX, |free| (free / 1_000_000_000) as i32));
                window.set_no_card(facts.card == Card::None);
            }
            if texts {
                window.set_folder(text_of(&folder));
                window.set_models(text_of(&models));
            }
            window.set_runs(now.runs == Some(true));
            window.set_step(now.step.0);
            window.set_share(now.step.1 as f32 / 1000.0);
            window.set_stopping(stopping);
            window.set_problem(now.problem.as_str().into());
            window.set_by_itself(st.settings.ollama_by_itself);
            window.set_can(can);
            window.set_state(state);
        };
        show(self.ui().global::<Ollama>());
        if let Some(window) = self.options.borrow().as_ref() {
            show(window.global::<Ollama>());
        }
    }

    /// When a window opens that has it. (Whether one runs is asked beside.)
    pub(super) fn open_ollama(&self) {
        self.st.borrow_mut().setup.problem.clear();
        self.show_ollama(true);
        let tell = self.tell.clone();
        std::thread::spawn(move || tell.tell(News::Ollama(Told::Runs(runs()))));
    }

    fn ollama_facts(&self) -> Facts {
        let ((folder, models), card) = (self.ollama_folders(), computer::card());
        let choices = OFFERS.iter().map(|offer| Some(offer.model)).chain([None]);
        let free = computer::free_room(&folder).into_iter().chain(computer::free_room(&models)).min();
        Facts {
            sizes: choices.map(|model| ollama::sizes(card, &folder, &models, model)).collect(),
            translator: if ollama::has_model(&models, TRANSLATOR) { 0 } else { TRANSLATOR_SIZE },
            free,
            card,
        }
    }

    /// The question: what, how large, and where.
    fn ollama_ask(&self) {
        let facts = self.ollama_facts();
        let choice = i32::from(facts.card == Card::None);
        let set = |window: Ollama| {
            window.set_choice(choice);
            window.set_translator(false);
        };
        set(self.ui().global::<Ollama>());
        if let Some(window) = self.options.borrow().as_ref() {
            set(window.global::<Ollama>());
        }
        {
            let now = &mut self.st.borrow_mut().setup;
            now.asks = Some(facts);
            now.problem.clear();
        }
        self.show_ollama(true);
    }

    /// The folders in the question were changed. (The usual ones are not written down: they follow what is found.)
    fn ollama_folders_are(&self, folder: &str, models: &str, texts: bool) {
        let kept = |text: &str, usual: PathBuf| {
            Some(typed(text)).filter(|folder| !text.trim().is_empty() && *folder != usual)
        };
        {
            let settings = &mut self.st.borrow_mut().settings;
            settings.ollama_folder = kept(folder, usual_folder(settings, &self.data));
            let folder = folders(settings, &self.data).0;
            settings.ollama_models = kept(models, ollama::usual_models(&folder));
        }
        let facts = self.ollama_facts();
        self.st.borrow_mut().setup.asks = Some(facts);
        self.show_ollama(texts);
    }

    pub(super) fn ollama_folder_chosen(&self, of_models: bool, chosen: &Path) {
        let (folder, models) = self.ollama_folders();
        let (folder, models) =
            if of_models { (folder.as_path(), chosen) } else { (chosen, models.as_path()) };
        self.ollama_folders_are(&folder.to_string_lossy(), &models.to_string_lossy(), true);
    }

    /// Runs the work beside the window, which shows how far it is.
    pub(super) fn ollama_works(
        &self,
        work: impl FnOnce(&dyn Fn(i32, u64, u64), &Arc<AtomicBool>) -> (Vec<Wanted>, Result<(), String>)
            + Send
            + 'static,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        {
            let now = &mut self.st.borrow_mut().setup;
            if now.stop.is_some() {
                return;
            }
            *now = Setup { stop: Some(stop.clone()), runs: now.runs, ..Setup::default() };
        }
        self.show_ollama(true);
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let told = Mutex::new((0, 0));
            let report = |step: i32, loaded: u64, all: u64| {
                let now = (step, (loaded.saturating_mul(1000) / all.max(1)).min(1000) as i32);
                // (Only what is seen.)
                if told.lock().is_ok_and(|mut told| std::mem::replace(&mut *told, now) != now) {
                    tell.tell(News::Ollama(Told::Step(now.0, now.1)));
                }
            };
            let (wanted, went) = work(&report, &stop);
            tell.tell(News::Ollama(Told::Runs(runs())));
            tell.tell(News::Ollama(Told::Ended(wanted, went)));
        });
    }

    /// The user has said yes: everything from here on goes by itself.
    fn ollama_go(&self, choice: i32, translator: bool) {
        self.save();
        let (folder, models) = self.ollama_folders();
        let see = OFFERS.get(choice.max(0) as usize).map(|offer| offer.model);
        let set = vec![
            ("folder", text(&folder)),
            ("models", text(&models)),
            ("see", see.unwrap_or_default().to_string()),
            ("translator", if translator { TRANSLATOR.into() } else { String::new() }),
            ("size", TRANSLATOR_SIZE.to_string()),
        ];
        self.ollama_works(move |report, stop| {
            // (An older one of ours may run: its files are replaced.)
            held::end();
            by_plugin("set-up", set, report, stop)
        });
    }

    /// Another model, by its name on ollama.com, into the Ollama that runs.
    fn ollama_load(&self, name: &str) {
        let name = name.trim().to_lowercase();
        if !ollama::is_name(&name) {
            let why = self.ui().global::<Tr>().invoke_no_model_name(name.into());
            self.st.borrow_mut().setup.problem = why.into();
            return self.show_ollama(false);
        }
        self.ollama_works(move |report, stop| by_plugin("load", vec![("model", name)], report, stop));
    }

    pub(super) fn ollama_told(self: &Rc<App>, told: Told) {
        match told {
            Told::Runs(runs) => self.st.borrow_mut().setup.runs = Some(runs),
            Told::Step(step, share) => self.st.borrow_mut().setup.step = (step, share),
            Told::Removed(went) => {
                self.st.borrow_mut().setup.problem = went.err().unwrap_or_default();
                return self.show_ollama(true);
            }
            Told::Ended(wanted, went) => {
                let ui = self.ui();
                let ready = !wanted.is_empty();
                let why = match &went {
                    Err(why) if why != STOPPED => ui.global::<Tr>().invoke_ollama_failed(why.into()),
                    _ => SharedString::new(),
                };
                {
                    let st = &mut *self.st.borrow_mut();
                    (st.setup.stop, st.setup.problem) = (None, why.to_string());
                    for one in wanted {
                        match one {
                            Wanted::Describes(name) => {
                                st.settings.describe_model = name;
                                st.settings.describe_model_server = ADDRESS.into();
                            }
                            Wanted::Translates(name) => {
                                st.settings.describe_translator = name;
                                st.settings.describe_translator_server = ADDRESS.into();
                            }
                        }
                    }
                }
                self.save();
                if ui.get_describe_open() && !ui.get_describe_state().running {
                    self.look_for_models();
                }
                if !why.is_empty() {
                    self.toast(why, false);
                } else if ready {
                    self.toast(ui.global::<Tr>().invoke_ollama_ready(), false);
                }
                return self.show_ollama(true);
            }
        }
        self.show_ollama(false);
    }

    /// At the end of the program: only the one that it has started itself. First everybody stops who would start it again.
    pub(super) fn end_ollama(self: &Rc<App>) {
        self.describe_stop();
        self.matrix_act("stop");
        self.ollama_halt();
        held::end();
        // (Somebody may have been about to start it just then.)
        held::end();
    }

    /// What a plugin has begun ends with it.
    pub(super) fn ollama_plugin_off(&self, id: &str) {
        match id {
            OLLAMA_SETUP => {
                self.ollama_halt();
                self.st.borrow_mut().setup.asks = None;
            }
            LOCAL_AI => _ = std::thread::spawn(held::end),
            _ => {}
        }
    }

    /// What has come so far stays, and the next time it goes on.
    pub(super) fn ollama_halt(&self) {
        if let Some(stop) = &self.st.borrow().setup.stop {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn connect_ollama(self: &Rc<App>, window: &Ollama) {
        macro_rules! on {
            ($set:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                window.$set(move |$($arg),*| {
                    if let Some($app) = weak.upgrade() {
                        $body;
                    }
                });
            }};
        }
        on!(on_ask, |app| app.ollama_ask());
        on!(on_go, |app, choice, translator| app.ollama_go(choice, translator));
        on!(on_refuse, |app| {
            app.st.borrow_mut().setup.asks = None;
            app.show_ollama(false);
        });
        on!(on_halt, |app| {
            app.ollama_halt();
            app.show_ollama(false);
        });
        on!(on_folders_edited, |app, folder, models| app.ollama_folders_are(&folder, &models, false));
        on!(on_browse, |app, of_models| {
            let (folder, models) = app.ollama_folders();
            let now = if of_models { models } else { folder };
            let start = now.ancestors().find(|folder| folder.is_dir()).map(Path::to_path_buf);
            work::choose(For::Ollama { models: of_models }, start.unwrap_or_default(), app.tell.clone());
        });
        on!(on_load_model, |app, name| app.ollama_load(&name));
        // (The question before it stands in the window.)
        on!(on_remove, |app| {
            let (tell, set) = (app.tell.clone(), vec![("folder", text(&app.ollama_folders().0))]);
            std::thread::spawn(move || {
                held::end();
                let went = by_plugin("remove", set, &|_, _, _| (), &Arc::default()).1;
                tell.tell(News::Ollama(Told::Runs(runs())));
                tell.tell(News::Ollama(Told::Removed(went)));
            });
        });
        on!(on_turned, |app, by_itself| {
            let before = std::mem::replace(&mut app.st.borrow_mut().settings.ollama_by_itself, by_itself);
            if before != by_itself {
                app.save();
                if by_itself && app.ui().get_describe_open() && !app.ui().get_describe_state().running {
                    app.look_for_models();
                }
            }
        });
    }

    pub(super) fn connect_ollama_of(self: &Rc<App>, window: &SettingsWindow) {
        self.connect_ollama(&window.global::<Ollama>());
        // (The question may be open in the other window.)
        let (ui, own) = (self.ui(), window.global::<Ollama>());
        own.set_choice(ui.global::<Ollama>().get_choice());
        own.set_translator(ui.global::<Ollama>().get_translator());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_where_the_viewer_finds_it() {
        let (data, viewer) = (Path::new("/data/browser"), [PathBuf::from("/data/viewer")]);
        let all = usual_folders(Some(Path::new("/home/a/.ai/models")), data, &viewer);
        let paths = ["/home/a/.ai/ollama", "/data/browser/ollama", "/data/viewer/ollama"];
        assert_eq!(all, paths.map(PathBuf::from));
        // Another common folder is only for models.
        assert_eq!(usual_folders(Some(Path::new("/big/models")), data, &[]), [data.join("ollama")]);
        assert_eq!(usual_folders(None, data, &[]), [data.join("ollama")]);
        assert_eq!((gigabytes(0), gigabytes(1), gigabytes(6_550_825_373)), (0, 1, 7));
    }
}
