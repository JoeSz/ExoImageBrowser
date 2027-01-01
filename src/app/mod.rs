// The window: takes what the mouse and the keys do, asks the logic, shows what comes out.
// Everything that may take time runs in the background (work.rs) and comes back as `News`.

mod about;
mod actions;
mod alike;
mod calendar;
mod compare;
mod describing;
mod digikam;
mod extensions;
mod folders;
mod foreign;
mod front;
mod grid;
mod map;
mod marks;
mod matrix;
mod mouse;
mod naming;
mod notes;
mod ollama;
mod openers;
mod options;
mod panes;
mod places;
mod playing;
mod preview;
mod sealed;
mod search;
mod side;
mod skins;
mod sorting;
#[cfg(not(target_os = "linux"))]
mod system_drag;
#[cfg(test)]
mod tests;
mod tidy;
mod tray;
mod views;
mod work;

use crate::dirs::name_of;
use crate::dirs::Tree;
use crate::handover::Wanted;
use crate::index::Search;
use crate::layout::Shape;
use crate::ops::{Answer, Bin, Journal, SystemBin};
use crate::settings::Settings;
use crate::start::Target;
use crate::thumbs::{shared::SharedStore, store::OwnStore, Cache, Loader};
use crate::{decode, dirs, keeps, texts};
use exocommon::storage::{Kind, Storage, Told};
use grid::{image_of, view_of, Grid};
pub use search::{describe_file, index_file, real, watched};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use work::{News, Tell, Wish, Worker};

slint::include_modules!();
exocommon::settings_window!(SettingsWindow);
exocommon::common_look!(MainWindow);
exocommon::tray_icon!();

pub struct App {
    ui: slint::Weak<MainWindow>,
    st: RefCell<State>,
    /// The small pictures of the left and the right pane.
    loaders: [Loader; 2],
    /// The calendar and the map.
    views: RefCell<views::Views>,
    /// The right pane is the active one.
    right: Cell<bool>,
    /// The other pane is being looked after at the moment (`with_other`).
    aside: Cell<bool>,
    tell: Tell,
    news: Receiver<News>,
    worker: Worker,
    count: Sender<PathBuf>,
    /// The setting, for the counter in the background.
    join_raw: Arc<AtomicBool>,
    large: Sender<Wish>,
    journal: Arc<Mutex<Journal>>,
    /// For the one that keeps the index, and for the one that searches in it.
    orders: Sender<crate::index::keeper::Order>,
    finder: Sender<search::Wish>,
    about: Sender<work::Asked>,
    describe: work::Describe,
    filter_rows: Rc<VecModel<FilterRow>>,
    watchers: [RefCell<Option<notify::RecommendedWatcher>>; 2],
    /// In which pane the folder has changed.
    changed: Cell<[bool; 2]>,
    tree_rows: Rc<VecModel<TreeRow>>,
    strip: Rc<VecModel<StripPicture>>,
    sort_targets: Rc<VecModel<SortTarget>>,
    clipboard: RefCell<Option<arboard::Clipboard>>,
    options: RefCell<Option<Rc<options::Options>>>,
    skins: skins::State,
    playing: RefCell<playing::State>,
    tray: RefCell<Option<ExoTrayIcon>>,
    /// The system was dark when that icon was drawn.
    tray_dark: Cell<bool>,
    wheel: RefCell<crate::wheel::Wheel>,
    openers: openers::Openers,
    /// Where the settings and the data are.
    keeps: RefCell<Storage>,
    /// The folder with the data is not there, and the user is asked what to do: nothing is begun in another one.
    waits: Cell<bool>,
    /// The program starts again when it has ended.
    again: Cell<bool>,
    timers: Timers,
    /// (The settings are not written while the window is still being set up.)
    ready: Cell<bool>,
}

#[derive(Default)]
struct Timers {
    tray: Timer,
    long_press: Timer,
    spring: Timer,
    edge: Timer,
    changed: Timer,
    toast: Timer,
    slow: Timer,
    typing: Timer,
    found: Timer,
    digikam: Timer,
    map: Timer,
    play: Timer,
}

struct State {
    settings: Settings,
    comma: bool,
    folder: PathBuf,
    /// The number of the folder that is open, see work::read_folder.
    round: Arc<AtomicU64>,
    /// Counts the folders that were opened.
    rounds: u64,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// To be selected when the folder has been read.
    wanted: Option<PathBuf>,
    grid: Grid,
    tree: Tree,
    counts: HashMap<PathBuf, usize>,
    asked: HashSet<PathBuf>,
    subfolders: Vec<PathBuf>,
    /// The search of the pane.
    looking: search::Looking,
    /// The same search on the disk itself, where the index does not know the folder.
    names: search::Names,
    folder_rows: Rc<VecModel<Folder>>,
    /// The pane that is not active.
    other: panes::Pane,
    mouse: mouse::Mouse,
    /// What the keeper of the index has told last.
    index: crate::index::keeper::Status,
    /// The picture the sidebar tells about.
    about: Option<PathBuf>,
    /// The index is being moved: from here, to there.
    index_goes: Option<(PathBuf, PathBuf)>,
    /// What is being dragged: pictures out of the grid, or a folder of the tree.
    dragged: Vec<PathBuf>,
    /// Folders of the tree that opened only because something was held above them.
    sprung: Vec<PathBuf>,
    /// It was said of this folder that only file names are looked through.
    only_names: Option<PathBuf>,
    /// The tree goes to the open folder as soon as it is known where that is.
    to_reveal: bool,
    /// What F5 or F6 sends, while the window asks where to; true: a copy.
    sending: Option<(Vec<PathBuf>, bool)>,
    /// To be deleted when the user says yes.
    erasing: Vec<PathBuf>,
    /// These were cut: pasting moves them.
    cut: Vec<PathBuf>,
    prompt: Option<actions::Asking>,
    question: Option<Sender<(Answer, bool)>>,
    preview: preview::State,
    compare: compare::State,
    editing: Option<notes::Editing>,
    naming: naming::Naming,
    tidy: tidy::Tidy,
    describing: describing::Describing,
    digikam: digikam::Digikam,
    /// The data for names of places, while it is being loaded.
    places: places::Loading,
    comparing: matrix::Comparing,
    /// Ollama, while the user is asked about it, or while it is being set up.
    setup: ollama::Setup,
    /// The encrypted picture whose password is asked for.
    password_for: Option<PathBuf>,
    typed: (String, Option<Instant>),
    sorting: bool,
    on_their_way: sorting::OnTheirWay,
    rejects: marks::Marks,
    marks: marks::Marks,
    /// Of pictures that are alike: the user says that these are the best ones.
    best: marks::Marks,
    /// The other pictures are not shown.
    only_marked: bool,
    /// The next folder was opened after the last picture: its first one is the current one.
    go_on: bool,
    /// Counts the listings that were begun.
    reads: u64,
}

/// Languages that write a decimal comma; the window is in one of them, or in English.
pub fn language(chosen: Option<&str>) -> String {
    let system = || sys_locale::get_locale().unwrap_or_default();
    let code = chosen.map_or_else(system, str::to_string).to_lowercase();
    ["hu", "de"].into_iter().find(|known| code.starts_with(known)).unwrap_or("en").to_string()
}

/// `search`: the window begins with this one.
pub fn run(target: Target, search: Option<Search>) -> Result<(), slint::PlatformError> {
    // (Before anything is opened: what lay somewhere else is brought now.)
    let keeps = keeps::open();
    let ui = MainWindow::new()?;
    let weak = ui.as_weak();
    let wake = Arc::new(move || {
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_news());
    });
    let cache = store(&keeps);
    let app = App::new(&ui, keeps, target, Arc::new(SystemBin), cache, wake);
    crate::integrate::follow_update(app.st.borrow().settings.icon);
    #[cfg(not(target_os = "linux"))]
    system_drag::install(&ui, &app);
    let tell = app.tell.clone();
    let first = crate::handover::listen(move |wanted| {
        tell.tell(match wanted {
            Wanted::Picture(picture) => News::Jump(picture),
            Wanted::Search(search) => News::Search(search),
            Wanted::Window(folder) => News::Come(folder),
        })
    });
    if let Some(search) = search {
        app.search_wanted(&search);
    }
    crate::handover::alone(app.st.borrow().settings.is_alone());
    if first {
        app.begin_tray();
    }
    // The program ends with its main window, also while the settings are open; or it stays as an icon beside the clock.
    let weak = Rc::downgrade(&app);
    ui.window().on_close_requested(move || {
        if !weak.upgrade().is_some_and(|app| app.goes_into_the_tray()) {
            let _ = slint::quit_event_loop();
        }
        slint::CloseRequestResponse::HideWindow
    });
    let went = ui.show().and_then(|()| slint::run_event_loop_until_quit());
    // (The settings may still be open, with something in a field that nobody has left yet.)
    if let Some(options) = app.options() {
        options.exo.finish();
    }
    // (Hidden, it was remembered when it went.)
    if !crate::handover::is_hidden() {
        app.remember_window();
    }
    let _ = ui.hide();
    app.end_ollama();
    crate::plugins::end_all();
    went?;
    if app.again.get() {
        if first {
            crate::handover::end();
        }
        if let Err(error) = keeps::start_again() {
            eprintln!("exoimagebrowser: {error}");
        }
    }
    Ok(())
}

/// The small pictures: on Linux in the store all programs share, elsewhere in our own.
pub fn store(keeps: &Storage) -> Option<Arc<dyn Cache>> {
    if cfg!(target_os = "linux") {
        return SharedStore::open().map(|store| Arc::new(store) as Arc<dyn Cache>);
    }
    match OwnStore::open(&keeps.file(Kind::Data, "thumbnails.db")) {
        Ok(store) => Some(Arc::new(store)),
        Err(error) => {
            eprintln!("exoimagebrowser: the small pictures cannot be kept: {error}");
            None
        }
    }
}

impl App {
    pub fn new(
        ui: &MainWindow,
        keeps: Storage,
        target: Target,
        bin: Arc<dyn Bin + Send + Sync>,
        cache: Option<Arc<dyn Cache>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Rc<App> {
        let settings = keeps::settings(&keeps);
        let own = |name: &str| keeps.file(Kind::Data, name);
        crate::plugins::use_these(
            &keeps.file(Kind::Settings, "plugins"),
            crate::plugins::switched(&settings),
        );
        crate::video::use_tools(settings.ffmpeg.as_deref());
        let language = language(settings.language.as_deref());
        if language != "en" {
            if let Err(error) = slint::select_bundled_translation(&language) {
                eprintln!("exoimagebrowser: {error}");
            }
        }
        let comma = language != "en";
        let (tell, news) = Tell::new(wake);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 6);
        let thumbs = tell.clone();
        let loader = || {
            let thumbs = thumbs.clone();
            Loader::new(threads, decode::thumbnail, cache.clone(), move || thumbs.tell(News::Thumbs))
        };
        let loaders = [loader(), loader()];
        let views = RefCell::new(views::Views::new(loader()));
        let journal = Arc::new(Mutex::new(Journal::open(&own("undo.json"))));

        let last = settings.last_folder.clone().filter(|folder| folder.is_dir());
        let home = || std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let folder = target.folder.or(last).unwrap_or_else(home);
        let grid = Grid::new(comma);
        ui.set_tiles(grid.tiles.clone().into());
        let other = panes::Pane::new(comma, (settings.other_sort, settings.other_reversed));
        ui.set_other_tiles(other.grid.tiles.clone().into());
        let folder_rows: Rc<VecModel<Folder>> = Rc::default();
        ui.set_folders(folder_rows.clone().into());
        ui.set_other_folders(other.folder_rows().into());
        let right = settings.right_active;
        ui.set_right_active(right);
        ui.global::<Look>().set_choice(settings.colours);
        ui.set_tree_size(settings.tree_width);
        ui.set_info_size(settings.info_width);
        ui.global::<ProgramIcon>().set_choice(settings.icon);
        ui.window().set_size(slint::LogicalSize::new(settings.window.0, settings.window.1));
        // Slint asks before the press whether there is something to drag: this must never be empty.
        let mut waiting = slint::DataTransfer::default();
        waiting.set_plain_text(" ".into());
        ui.global::<Drops>().set_load(waiting);

        let copying = Arc::new(AtomicBool::new(false));
        let keeper = tell.clone();
        let orders = crate::index::keeper::start(copying.clone(), cache.clone(), move |status| {
            keeper.tell(News::Index(status))
        });
        ui.set_show_filters(settings.show_filters);
        let join_raw = Arc::new(AtomicBool::new(settings.join_raw));
        ui.set_tree_rooted(settings.tree_root.is_some());
        let roots = folders::roots(&settings);
        let describe = work::Describe::default();
        let app = Rc::new(App {
            ui: ui.as_weak(),
            st: RefCell::new(State {
                settings,
                comma,
                folder: PathBuf::new(),
                round: Arc::default(),
                rounds: 0,
                back: vec![],
                forward: vec![],
                wanted: target.picture,
                grid,
                tree: Tree::new(roots),
                counts: HashMap::new(),
                asked: HashSet::new(),
                subfolders: vec![],
                looking: Default::default(),
                names: Default::default(),
                index: Default::default(),
                about: None,
                index_goes: None,
                folder_rows,
                other,
                mouse: mouse::Mouse::None,
                dragged: vec![],
                sprung: vec![],
                only_names: None,
                to_reveal: false,
                sending: None,
                erasing: vec![],
                cut: vec![],
                prompt: None,
                question: None,
                preview: preview::State::default(),
                compare: compare::State::default(),
                editing: None,
                naming: Default::default(),
                tidy: Default::default(),
                describing: Default::default(),
                digikam: Default::default(),
                places: Default::default(),
                comparing: Default::default(),
                setup: Default::default(),
                password_for: None,
                typed: (String::new(), None),
                sorting: false,
                on_their_way: Default::default(),
                rejects: marks::Marks::open(&own("rejected.json")),
                marks: marks::Marks::open(&own("marked.json")),
                best: marks::Marks::open(&own("best.json")),
                only_marked: false,
                go_on: false,
                reads: 0,
            }),
            loaders,
            views,
            right: Cell::new(right),
            aside: Cell::new(false),
            worker: work::worker(bin, journal.clone(), copying, describe.clone(), tell.clone()),
            describe,
            orders,
            finder: search::finder(tell.clone()),
            about: work::about(tell.clone()),
            filter_rows: Rc::default(),
            count: work::counter(join_raw.clone(), tell.clone()),
            join_raw,
            large: work::large_pictures(tell.clone()),
            tell,
            news,
            journal,
            watchers: Default::default(),
            changed: Cell::default(),
            tree_rows: Rc::default(),
            strip: Rc::default(),
            sort_targets: Rc::default(),
            clipboard: RefCell::default(),
            options: RefCell::default(),
            skins: Default::default(),
            playing: Default::default(),
            tray: Default::default(),
            tray_dark: Cell::default(),
            wheel: RefCell::default(),
            openers: Default::default(),
            waits: Cell::new(keeps.told.iter().any(|told| matches!(told, Told::Away(..)))),
            keeps: RefCell::new(keeps),
            again: Cell::default(),
            timers: Timers::default(),
            ready: Cell::new(false),
        });
        ui.set_tree(app.tree_rows.clone().into());
        ui.set_strip(app.strip.clone().into());
        ui.set_sort_targets(app.sort_targets.clone().into());
        ui.set_filters(app.filter_rows.clone().into());
        app.connect(ui);
        app.connect_places(&ui.global::<Places>());
        app.show_places();
        app.connect_ollama(&ui.global::<Ollama>());
        app.show_skin();
        app.show_left();
        app.show_view_buttons();
        app.plan_index();
        app.plan_describe();
        app.watch_digikam();
        app.shape();
        app.open_folder(&folder, folders::Way::Start);
        app.mode_changed();
        app.ready.set(true);
        app.say_where();
        app
    }

    /// Something of our data, by its name.
    fn own(&self, name: &str) -> PathBuf {
        self.keeps.borrow().file(Kind::Data, name)
    }

    /// The same of what lies with the settings.
    fn set(&self, name: &str) -> PathBuf {
        self.keeps.borrow().file(Kind::Settings, name)
    }

    /// For a picture that is only tried out; it goes again.
    fn trial_folder(&self) -> PathBuf {
        self.keeps.borrow().data().join("trial")
    }

    /// What has happened to our files at this start; a folder that is missing is a question.
    fn say_where(&self) {
        let ui = self.ui();
        let language = language(self.st.borrow().settings.language.as_deref());
        let language = exocommon::words::language(&language);
        let keeps = self.keeps.borrow();
        let (away, other): (Vec<&Told>, Vec<&Told>) =
            keeps.told.iter().partition(|told| matches!(told, Told::Away(..)));
        let said = |told: Vec<&Told>| {
            let lines = told.into_iter().map(|told| exocommon::storage::told(told, language));
            lines.collect::<Vec<_>>().join("\n")
        };
        if !away.is_empty() {
            let tr = ui.global::<Tr>();
            ui.set_confirm_title(tr.invoke_away());
            ui.set_confirm_help(format!("{}\n\n{}", said(away), tr.invoke_away_help()).into());
            ui.set_confirm_yes(tr.invoke_away_go_on());
            ui.set_confirm_no(tr.invoke_away_end());
            ui.set_confirm_bad(false);
            return ui.set_confirm_open(true);
        }
        if !other.is_empty() {
            // (Before the old files are deleted, what the settings name has to be the new ones in the file, too.)
            self.save();
            self.toast_for(said(other), false, 15);
        }
    }

    fn away_answered(&self, go_on: bool) {
        if go_on {
            return self.plan_index();
        }
        let _ = slint::quit_event_loop();
    }

    /// The places of the files are changed while nothing of them is open.
    fn start_again(&self) {
        self.again.set(true);
        let _ = slint::quit_event_loop();
    }

    fn ui(&self) -> MainWindow {
        self.ui.upgrade().expect("the window is there as long as something calls it")
    }

    fn connect(self: &Rc<App>, ui: &MainWindow) {
        // A callback holds the program only weakly: the window belongs to it, not the other way round.
        macro_rules! on {
            ($window:ident.$set:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                $window.$set(move |$($arg),*| {
                    let Some($app) = weak.upgrade() else { return Default::default() };
                    $body
                });
            }};
        }
        on!(ui.on_news, |app| app.take_news());
        let wheel = ui.global::<Wheel>();
        on!(wheel.on_turned, |app, delta| app.wheel_turned(delta));
        on!(ui.on_open_folder, |app, path| app.open_folder(Path::new(path.as_str()), folders::Way::New));
        on!(ui.on_toggle_folder, |app, path| app.toggle_folder(Path::new(path.as_str())));
        on!(ui.on_go, |app, way| app.go(way));
        on!(ui.on_typed_path, |app, text| app.typed_path(&text));
        on!(ui.on_panels_changed, |app| app.panels_changed());
        on!(ui.on_scrolled, |app, right| app.in_pane(right, |app| app.show()));
        on!(ui.on_resized, |app, right| app.in_pane(right, |app| app.shape()));
        on!(ui.on_activate, |app, right| app.activate(right));
        on!(ui.on_zoom, |app, larger| app.zoom(larger));
        on!(ui.on_size_chosen, |app, size| app.set_picture_size(size));
        on!(ui.on_view_chosen, |app, view| app.set_view(view));
        on!(ui.on_sorted, |app, by| app.sort_by(by));
        on!(ui.on_pointer, |app, right, kind, button, x, y, ctrl, shift| app
            .in_pane(right, |app| app.pointer(kind, button, x, y, ctrl, shift)));
        on!(ui.on_double_clicked, |app, x, y| app.double_clicked(x, y));
        on!(ui.on_left_grid, |app, right| app.in_pane(right, |app| app.ui().set_hover(-1)));
        on!(ui.on_drag_started, |app| app.drag_started());
        on!(ui.on_key, |app, text, ctrl, shift, alt| app.key(&text, ctrl, shift, alt));
        on!(ui.on_act, |app, what| app.act(&what));
        on!(ui.on_folder_act, |app, what, path| app.folder_act(&what, Path::new(path.as_str())));
        on!(ui.on_prompt_done, |app, text| app.prompt_done(&text));
        on!(ui.on_conflict_answered, |app, what, all| app.conflict_answered(what, all));
        on!(ui.on_folder_moves, |app, path| app.folder_moves(Path::new(path.as_str())));
        on!(ui.on_confirmed, |app, yes| app.confirmed(yes));
        on!(ui.on_target_chosen, |app, path| app.target_chosen(&path));
        on!(ui.on_target_digit, |app, key| app.target_digit(&key));
        on!(ui.on_sort_clicked, |app, path, copy| app.sort_clicked(&path, copy));
        on!(ui.on_sort_go, |app, i| app.sort_go(i));
        on!(ui.on_place_on_map, |app, place, which| app.place_on_map(&place, which));
        on!(ui.on_search_typed, |app, text| app.search_typed(&text));
        on!(ui.on_search_now, |app, text| app.search_for(&text));
        on!(ui.on_search_switch, |app, what| app.search_switch(&what));
        on!(ui.on_alike_moved, |app, percent| app.set_alike_percent(percent));
        on!(ui.on_compare_activate, |app, i| app.compare_activate(i));
        on!(ui.on_compare_bin, |app, i| app.compare_bin(i));
        on!(ui.on_compare_best, |app, i| app.compare_best(i));
        on!(ui.on_notes_edited, |app| app.notes_edited());
        on!(ui.on_notes_save, |app, target| app.save_notes(target));
        on!(ui.on_notes_from_file, |app| app.notes_from_file());
        on!(ui.on_notes_cancelled, |app| app.close_notes());
        on!(ui.on_open_with, |app, index| app.open_with(index, false));
        on!(ui.on_edit_with, |app, index| app.open_with(index, true));
        on!(ui.on_calendar_month_clicked, |app, month| app.calendar_month(month));
        on!(ui.on_calendar_cell_clicked, |app, cell| app.calendar_cell(cell));
        on!(ui.on_calendar_strip_clicked, |app, index| app.calendar_strip(index));
        on!(ui.on_map_sized, |app, width, height| app.map_sized(width, height));
        on!(ui.on_map_dragged, |app, x, y, ended| app.map_dragged(x.into(), y.into(), ended));
        on!(ui.on_map_zoomed, |app, steps, x, y| app.map_zoomed(steps.into(), x.into(), y.into()));
        on!(ui.on_map_bubble_clicked, |app, index| app.map_bubble(index));
        on!(ui.on_map_strip_clicked, |app, index| app.map_strip(index));
        on!(ui.on_map_internet_switched, |app, on| app.map_internet(on));
        on!(ui.on_menu_opens, |app| app.show_programs());
        on!(ui.on_foreign_act, |app, index| app.foreign_act(index));
        on!(ui.on_said_copy, |app| app.copy_said());
        on!(ui.on_rated, |app, stars| app.rate(stars.clamp(0, 5) as u8));
        on!(ui.on_fields_filtered, |app| app.show_fields());
        on!(ui.on_field_typed, |app, field, text| app.field_typed(field, &text));
        on!(ui.on_field_added, |app, name| app.add_field(&name));
        on!(ui.on_fields_done, |app| app.save_fields());
        on!(ui.on_clean_done, |app, only_place, copies| app.clean_done(only_place, copies));
        on!(ui.on_shrink_scoped, |app| app.shrink_scoped());
        on!(ui.on_shrink_trial, |app| app.shrink_trial());
        on!(ui.on_shrink_done, |app| app.shrink_done());
        on!(ui.on_describe_scoped, |app| app.describe_scoped());
        on!(ui.on_describe_model_chosen, |app| app.describe_model_chosen());
        on!(ui.on_describe_look_again, |app| app.look_for_models());
        on!(ui.on_describe_start, |app| app.describe_start());
        on!(ui.on_describe_closed, |app| app.close_describe());
        on!(ui.on_matrix_turned, |app, kind, index| app.matrix_turned(kind, index));
        on!(ui.on_matrix_act, |app, what| app.matrix_act(&what));
        on!(ui.on_matrix_take, |app, index| app.matrix_take(index));
        on!(ui.on_purge, |app| app.ask_purge());
        on!(ui.on_password_done, |app| app.password_typed());
        on!(ui.on_about_act, |app, what| app.about_act(&what));
        on!(ui.on_about_write, |app| app.write_logo());
        on!(ui.on_about_wipe, |app| app.wipe_logo());
        on!(ui.on_password_browse, |app| app.password_browse());
        on!(ui.on_password_closed, |app| app.close_password());
        on!(ui.on_names_edited, |app| app.names_edited());
        on!(ui.on_names_done, |app| app.names_done());
        on!(ui.on_by_date_edited, |app| app.by_date_edited());
        on!(ui.on_by_date_browse, |app| app.by_date_browse());
        on!(ui.on_by_date_done, |app, copy| app.by_date_done(copy));
        on!(ui.on_filter_clicked, |app, row, ctrl, shift| app.filter_clicked(row, ctrl, shift));
        on!(ui.on_filters_shown, |app, on| app.show_filters(on));
        on!(ui.on_folder_watch, |app, path| app.watch_state(Path::new(path.as_str())));
        on!(ui.on_copy_text, |app, text| app.copy_text(&text));
        on!(ui.on_word_clicked, |app, query| app.word_clicked(&query));
        on!(ui.on_preview_step, |app, by| app.preview_step(by));
        let drops = ui.global::<Drops>();
        on!(drops.on_dropped, |app, target, data, copy| app.dropped(&target, &data, copy));
        on!(drops.on_finished, |app| app.drag_finished());
        on!(drops.on_takes, |app, target| app.takes(&target));
        on!(drops.on_grab_folder, |app, path| app.grab_folder(Path::new(path.as_str())));
        on!(drops.on_above, |app, target, on| app.held_above(&target, on));
    }

    fn take_news(self: &Rc<App>) {
        self.tell.looking();
        let mut thumbs = false;
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Thumbs => thumbs = true,
                News::Shots(shots) => self.shots_read(shots),
                News::Days(days) => self.days_counted(days),
                News::Map(drawn) => self.map_drawn(*drawn),
                News::Listed { round, read, listing, pixels } => {
                    self.in_round(round, |app| app.listed(read, listing, pixels));
                }
                News::Pixels { round, pixels } => self.in_round(round, |app| app.measured(&pixels)),
                News::Folders { folder, inside } => self.folders_read(&folder, inside),
                News::Counted { folder, pictures, empty } => self.counted(&folder, pictures, empty),
                News::Changed { right } => self.folder_changed(right),
                News::Large { path, picture, turns } => {
                    self.large_ready(path, picture.as_ref().map(image_of), turns)
                }
                News::Started(job) => self.job_started(&job),
                News::Progress(progress) => {
                    let ui = self.ui();
                    ui.set_work_done(progress.done as i32);
                    ui.set_work_all(progress.all as i32);
                }
                News::Question { question, coming, there, answer } => {
                    self.name_is_taken(&question, &coming, &there, answer);
                }
                News::Done(job, outcome) => self.job_done(&job, &outcome),
                News::Undone(outcome) => self.undone(outcome),
                News::NextFolder { after, next } => self.next_folder_found(&after, next),
                News::Found { round, found } => self.in_round(round, |app| app.found(found)),
                News::Named { round, walk, named } => self.in_round(round, |app| app.named(walk, named)),
                News::Counts { round, counts } => {
                    // (Only of the active pane: there is one list.)
                    if self.st.borrow().round.load(std::sync::atomic::Ordering::Relaxed) == round {
                        self.counted_filters(counts);
                    }
                }
                News::Index(status) => self.index_told(status),
                News::IndexCopied(to, result) => self.index_copied(&to, result),
                News::Frame(round, frame) => self.frame_ready(round, frame),
                News::About(path, about) => self.about_ready(&path, *about),
                News::Histogram(path, columns) => self.histogram_ready(path, columns),
                News::SideMap(path, map) => self.side_map_ready(path, map),
                News::Jpegs { asked, files, bytes, done } => self.jpegs_found(asked, files, bytes, done),
                News::Models(found, why) => self.models_found(found, why),
                News::ToDescribe { asked, all, todo, texts } => self.to_describe(asked, all, todo, texts),
                News::Describing(progress) => self.described(&progress),
                News::Digikam(went) => self.digikam_told(went),
                News::Places(step) => self.places_told(step),
                News::Ollama(told) => self.ollama_told(told),
                News::Key(there) => self.key_told(there),
                News::Programs(key, list) => self.programs_found(key, list),
                News::Version(there) => self.version_told(there),
                News::Password(path, went) => self.password_tried(&path, went),
                News::Matrix(made, ended) => self.matrix_news(*made, ended),
                News::MatrixPictures(pictures) => self.matrix_pictures(pictures),
                News::Trial(original, made) => self.trial_ready(original, made),
                News::Purged(count) => self.purged(count),
                News::CommonTags(tags) => self.common_tags_ready(&tags),
                News::NameFacts(facts) => self.name_facts_ready(facts),
                News::Jump(picture) => self.jump(&picture),
                News::Search(search) => {
                    self.search_wanted(&search);
                    self.come();
                }
                News::Come(folder) => {
                    if let Some(folder) = folder {
                        self.open_folder(&folder, folders::Way::New);
                    }
                    self.come();
                }
                News::Chosen(what, path) => self.path_chosen(what, &path),
            }
        }
        if thumbs {
            self.in_both(|app| app.show());
            self.view_pictures();
            let ui = self.ui();
            let [left, right] = [0, 1].map(|side: usize| self.loaders[side].progress());
            let (done, all) = (left.0 + right.0, left.1 + right.1);
            ui.set_loaded(done as i32);
            ui.set_to_load(all as i32);
        }
    }

    fn loader(&self) -> &Loader {
        &self.loaders[usize::from(self.right.get())]
    }

    // ---------- the grid ----------

    /// The size of the window, the view or the size of the pictures has changed.
    fn shape(&self) {
        let ui = self.ui();
        self.keep_place(|st| {
            let view = st.settings.view();
            let size = st.settings.sizes[view as usize];
            let by = larger(st.settings.letters);
            st.grid.larger = by;
            (st.grid.names, st.grid.dims) = (st.settings.names, st.settings.dims);
            let (least, most) = limits(view, by);
            let size = size.clamp(least, most);
            ui.set_least_size(least);
            ui.set_most_size(most);
            ui.set_pictures(st.settings.pictures);
            ui.set_view(view);
            ui.set_picture_size(size);
            let width = ui.get_view_width().max(100.0);
            let old = st.grid.side();
            let shape = Shape { view: view_of(view), width, size, gap: 0.0, label: 0.0 };
            st.grid.set_shape(shape, ui.window().scale_factor());
            old != st.grid.side()
        });
    }

    /// Changes something about the places of the pictures; what is at the top of the window stays there.
    /// `change` says whether the small pictures have to be made anew.
    fn keep_place(&self, change: impl FnOnce(&mut State) -> bool) {
        let ui = self.ui();
        let top = ui.get_top();
        let mut st = self.st.borrow_mut();
        let first = st.grid.arranged().visible(top, 1.0).start;
        // A tile that is current and can be seen is the better one to hold on to.
        let seen = st.grid.arranged().visible(top, ui.get_view_height());
        let held = st.grid.pick.focus().filter(|i| seen.contains(i)).unwrap_or(first);
        let held_path = st.grid.files.get(held).map(|f| f.path.clone());
        let before = st.grid.arranged().tile(held).map(|t| t.y - top);
        if change(&mut st) {
            let (files, side) = (st.grid.files.clone(), st.grid.side());
            self.loader().set_files(files, side);
        }
        ui.set_grid_height(st.grid.arranged().height());
        let place =
            held_path.and_then(|path| st.grid.place_of(&path)).and_then(|i| st.grid.arranged().tile(i));
        drop(st);
        if top > 0.0 {
            // (Also without a picture to hold on to: there may be less to scroll now.)
            ui.invoke_go_to(place.zip(before).map_or(top, |(place, before)| place.y - before));
        }
        self.show();
    }

    /// Brings the tiles of the window up to date, and what is said about the selection.
    fn show(&self) {
        let ui = self.ui();
        let mut guard = self.st.borrow_mut();
        let st = &mut *guard;
        if !st.sorting {
            let (rejects, marks) = (&st.rejects, &st.marks);
            let marks = |path: &Path| (rejects.has(path), marks.has(path));
            let one = st.looking.alike.as_ref().is_some_and(|alike| alike.to.is_some());
            let tr = ui.global::<Tr>();
            let note = |like: &crate::index::Like| (compare::note(&tr, like, one), like.first && !one);
            // (It is another one among pictures that are alike.)
            ui.set_label(st.grid.shape.label);
            st.grid.show(ui.get_top(), ui.get_view_height(), self.loader(), marks, note);
        }
        let selected = st.grid.pick.selected();
        let tr = ui.global::<Tr>();
        let bytes = |places: &mut dyn Iterator<Item = usize>| {
            let all = places.filter_map(|i| st.grid.files.get(i)).map(|f| f.whole_size()).sum();
            texts::size(all, st.comma)
        };
        let count = st.grid.files.len();
        let text = if selected.is_empty() {
            format!("{} ({})", tr.invoke_pictures(count as i32), bytes(&mut (0..count)))
        } else {
            tr.invoke_selected(selected.len() as i32, bytes(&mut selected.iter().copied()).into()).into()
        };
        ui.set_summary(text.as_str().into());
        ui.set_selected_text(text.into());
        let current = st.grid.pick.focus().filter(|i| *i < st.grid.files.len());
        let only_current = selected.len() == 1 && current.is_some_and(|i| selected.contains(&i));
        ui.set_chosen_count(if only_current { 0 } else { selected.len() as i32 });
        ui.set_has_current(current.is_some());
        ui.set_current_text(current.map(|i| st.grid.summary(i)).unwrap_or_default().into());
        if let Some(i) = current {
            let file = &st.grid.files[i];
            let old = ui.get_facts();
            let name: SharedString = file.name().into();
            // (Out of sight its small picture is gone: the one that was there stays.)
            let picture = st.grid.picture(i);
            let picture =
                picture.unwrap_or_else(|| if old.name == name { old.picture } else { Default::default() });
            ui.set_facts(Facts {
                name,
                date: texts::exact_date(file.modified).into(),
                pixels: st.grid.pixels_text(i).into(),
                size: texts::size(file.whole_size(), st.comma).into(),
                kind: grid::kind(file).into(),
                folder: file.path.parent().unwrap_or(&file.path).to_string_lossy().as_ref().into(),
                picture,
                ratio: st.grid.ratio(i),
            });
        }
        let path = current.map(|i| st.grid.files[i].path.clone());
        let sorting = st.sorting;
        drop(guard);
        self.offer_programs(path.as_deref());
        self.ask_about(path);
        if sorting {
            self.show_sorting();
        }
    }

    /// Scrolls so far that a picture can be seen.
    fn reveal(&self, i: usize) {
        let ui = self.ui();
        let Some(tile) = self.st.borrow().grid.arranged().tile(i) else { return };
        let (top, height) = (ui.get_top(), ui.get_view_height());
        if tile.y < top {
            // The first row: with the folders above it.
            if tile.y < 20.0 {
                ui.invoke_to_start();
            } else {
                ui.invoke_go_to(tile.y - 7.0);
            }
        } else if tile.y + tile.height > top + height {
            ui.invoke_go_to(tile.y + tile.height + 7.0 - height);
        }
        self.show();
    }

    fn set_view(self: &Rc<App>, list: bool) {
        self.open_page(None);
        self.set_sorting(false);
        self.st.borrow_mut().settings.set_list(list);
        self.in_both(|app| app.shape());
        self.save();
    }

    fn set_picture_size(self: &Rc<App>, size: f32) {
        {
            let mut st = self.st.borrow_mut();
            let view = st.settings.view();
            let (least, most) = limits(view, larger(st.settings.letters));
            st.settings.sizes[view as usize] = size.round().clamp(least, most);
        }
        self.in_both(|app| app.shape());
        self.save();
    }

    fn zoom(self: &Rc<App>, larger: bool) {
        let (view, sizes) = {
            let st = self.st.borrow();
            (st.settings.view(), st.settings.sizes)
        };
        let step = if view == 2 { 6.0 } else { 20.0 };
        self.set_picture_size(sizes[view as usize] + if larger { step } else { -step });
    }

    /// 0 name, 1 date, 2 size, 3 kind; the same once more turns the order round.
    fn sort_by(&self, by: i32) {
        use dirs::Sort::{Date, Kind, Name, Size};
        let by = [Name, Date, Size, Kind][by.clamp(0, 3) as usize];
        {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            st.settings.reversed = st.settings.sort == by && !st.settings.reversed;
            st.settings.sort = by;
            st.grid.sort(by, st.settings.reversed);
            self.loader().set_files(st.grid.files.clone(), st.grid.side());
            self.ui().set_grid_height(st.grid.arranged().height());
        }
        self.show_order();
        let focus = self.st.borrow().grid.pick.focus();
        match focus {
            Some(i) => self.reveal(i),
            None => self.ui().invoke_to_start(),
        }
        self.show();
        self.save();
    }

    fn show_order(&self) {
        let (ui, st) = (self.ui(), self.st.borrow());
        ui.set_sort(st.settings.sort as i32);
        ui.set_reversed(st.settings.reversed);
        ui.set_whole(st.settings.whole);
        ui.set_badges(st.settings.badges);
    }

    // ---------- settings, messages ----------

    fn panels_changed(&self) {
        let ui = self.ui();
        {
            let mut st = self.st.borrow_mut();
            let (tree, info) = (ui.get_show_tree(), ui.get_show_info());
            let sorting = st.sorting;
            st.settings.set_panels(sorting, (tree, info));
            (st.settings.tree_width, st.settings.info_width) = (ui.get_tree_size(), ui.get_info_size());
            st.settings.colours = ui.global::<Look>().get_choice();
        }
        self.save();
    }

    /// The folder tree and the sidebar are as wide as in the beginning.
    pub(super) fn usual_widths(&self) {
        let ui = self.ui();
        ui.set_tree_size(0.0);
        ui.set_info_size(0.0);
        self.panels_changed();
    }

    fn save(&self) {
        // (Not while the panes have changed places.)
        if self.ready.get() && !self.aside.get() {
            {
                let mut st = self.st.borrow_mut();
                let folder = st.other.folder.clone();
                if !folder.as_os_str().is_empty() {
                    st.settings.other_folder = Some(folder);
                }
                (st.settings.other_sort, st.settings.other_reversed) = st.other.order();
                st.settings.right_active = self.right.get();
            }
            if let Err(error) = self.st.borrow().settings.save(self.keeps.borrow().settings()) {
                eprintln!("exoimagebrowser: the settings cannot be written: {error}");
            }
        }
    }

    fn remember_window(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let window = ui.window();
            if !window.is_maximized() && !window.is_fullscreen() {
                let size = window.size().to_logical(window.scale_factor());
                self.st.borrow_mut().settings.window = (size.width, size.height);
            }
            self.save();
        }
    }

    fn toast(&self, text: impl Into<SharedString>, undo: bool) {
        self.toast_for(text, undo, 6);
    }

    fn toast_for(&self, text: impl Into<SharedString>, undo: bool, seconds: u64) {
        let ui = self.ui();
        ui.set_toast(text.into());
        ui.set_toast_undo(undo);
        let weak = self.ui.clone();
        self.timers.toast.start(TimerMode::SingleShot, Duration::from_secs(seconds), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_toast("".into());
            }
        });
    }

    /// The whole notches that this event of the wheel brings.
    fn wheel_turned(&self, delta: f32) -> i32 {
        self.wheel.borrow_mut().add(delta, crate::wheel::notch(delta), Instant::now())
    }

    fn later(self: &Rc<App>, timer: &Timer, after: u64, what: impl Fn(&Rc<App>) + 'static) {
        let weak = Rc::downgrade(self);
        timer.start(TimerMode::SingleShot, Duration::from_millis(after), move || {
            if let Some(app) = weak.upgrade() {
                what(&app);
            }
        });
    }
}

/// How much larger than usual the letters are; never less than 1, like `Look.by` in ui/theme.slint.
fn larger(letters: i32) -> f32 {
    (letters as f32 / exocommon::USUAL_LETTERS as f32).max(1.0)
}

/// The smallest and the largest small pictures of a view.
/// (A line of the list is never lower than its letters.)
fn limits(view: i32, by: f32) -> (f32, f32) {
    if view == 2 {
        ((20.0 * by).round(), 140.0)
    } else {
        (80.0, 360.0)
    }
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Brings a list of the window up to date; rows that stay the same are not touched.
fn update<T: Clone + PartialEq + 'static>(list: &VecModel<T>, rows: Vec<T>) {
    let same = |a: usize, b: usize| list.row_data(a).as_ref() == rows.get(b);
    let (old, new) = (list.row_count(), rows.len());
    let start = (0..old.min(new)).take_while(|i| same(*i, *i)).count();
    let end = (0..old.min(new) - start).take_while(|n| same(old - 1 - n, new - 1 - n)).count();
    let both = (old - start - end).min(new - start - end);
    for (i, row) in rows.iter().enumerate().skip(start).take(both) {
        list.set_row_data(i, row.clone());
    }
    for _ in start + both..old - end {
        list.remove(start + both);
    }
    for (i, row) in rows.iter().enumerate().take(new - end).skip(start + both) {
        list.insert(i, row.clone());
    }
}

fn text_of(path: &Path) -> SharedString {
    path.to_string_lossy().as_ref().into()
}
