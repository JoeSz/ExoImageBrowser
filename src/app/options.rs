// The settings. The window is that of all Exo programs (the package exocommon); here is what can be set, and what happens then. Everything counts at
// once. The names of the lines are those of settings.json, as far as they stand there.

use super::work::{self, For};
use super::{language, skins, text_of, App, ExoSettings, Look, ProgramIcon, SettingsWindow, Texts, Tr};
use crate::integrate::{self, State};
use crate::plugins::{self, CLOUD_AI, MAP};
use crate::settings::{Settings, OPEN_STREET_MAP};
use exocommon::storage::{Pressed, StoragePage};
use exocommon::tray::LOOKS;
use exocommon::{words, Event, Heard, Looks, Run, Settings as Listed, Value, LETTERS};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

const LANGUAGES: [Option<&str>; 4] = [None, Some("en"), Some("hu"), Some("de")];
/// The longer side of the pictures for the AI, in the order of the list.
const SIDES: [u32; 4] = [1024, 2048, 4096, 0];
/// In the order of the list: a grid, columns, filled rows.
const PICTURES: [i32; 3] = [1, 3, 0];
/// These lines name a file, all others a folder.
pub const FILES: [&str; 6] =
    ["viewer", "editor", "ffmpeg", "describe_file", "describe_question", "describe_system"];
/// The page of the plugin with the name that comes after it has a switch with this key.
const PLUGIN: &str = "plugin:";

const ICONS: [&str; 5] = [
    include_str!("../../ui/icons/exoimagebrowser.svg"),
    include_str!("../../ui/icons/program-cards.svg"),
    include_str!("../../ui/icons/program-folder.svg"),
    include_str!("../../ui/icons/program-pile.svg"),
    include_str!("../../ui/icons/program-tree.svg"),
];
const FIND: &str = include_str!("../../ui/icons/page/act-find.svg");
const ALIKE: &str = include_str!("../../ui/icons/page/page-alike.svg");
const MAP_ICON: &str = include_str!("../../ui/icons/page/page-map.svg");

/// The window, once it was opened.
pub struct Options {
    pub window: SettingsWindow,
    pub exo: ExoSettings,
    pub looks: RefCell<Looks>,
    pub facts: RefCell<Facts>,
    storage: RefCell<StoragePage>,
}

/// What is looked for only when the window opens, or told later.
#[derive(Default)]
pub struct Facts {
    digikam: bool,
    ffmpeg: String,
    /// The service in the internet has a key; it is being asked about; what went wrong.
    pub has_key: bool,
    pub busy: bool,
    pub problem: String,
}

fn place<T: PartialEq>(all: &[T], one: &T) -> usize {
    all.iter().position(|other| other == one).unwrap_or(0)
}

/// Writes one line of the window into the settings. False: it is none of them.
pub(super) fn take(settings: &mut Settings, key: &str, value: &Value) -> bool {
    let (on, at) = (value.is_on(), value.at());
    let text = || Some(value.text().trim().to_string()).filter(|text| !text.is_empty());
    let path = || text().map(PathBuf::from);
    let folders = || value.many().iter().map(PathBuf::from).collect::<Vec<_>>();
    match key {
        "language" => settings.language = LANGUAGES[at.min(3)].map(str::to_string),
        "tray" => settings.tray = on,
        "tray-stays" => settings.tray_stays = on,
        "tray-look" => settings.tray_look = LOOKS[at.min(LOOKS.len() - 1)].to_string(),
        "one_instance" => settings.one_instance = on,
        "letters" => settings.letters = value.number().clamp(*LETTERS.start(), *LETTERS.end()),
        "icon" => settings.icon = at.min(4) as i32,
        "drag_copies" => settings.drag_copies = at == 1,
        "pictures" => settings.pictures = PICTURES[at.min(2)],
        "whole" => settings.whole = on,
        "names" => settings.names = on,
        "join_raw" => settings.join_raw = on,
        "hover_play" => settings.hover_play = on,
        "describe_show" => settings.describe_show = on,
        "next_folder" => settings.next_folder = on,
        "show_tree" => settings.show_tree = on,
        "show_info" => settings.show_info = on,
        "badges" => settings.badges = on,
        "dims" => settings.dims = on,
        "viewer" => settings.viewer = text(),
        "editor" => settings.editor = text(),
        "ffmpeg" => settings.ffmpeg = text(),
        "index" => settings.index = on,
        "watched" => settings.watched = Some(folders()),
        "exclude" => {
            let names = value.text().split(',').map(|name| name.trim().to_string());
            settings.exclude = names.filter(|name| !name.is_empty()).collect();
        }
        "describe_file" => {
            let file = path();
            // (Not changed: it may still follow the usual place.)
            if file != super::search::describe_file(settings) {
                settings.describe_file = file;
            }
        }
        "describe_write" => settings.describe_write = on,
        "keep_one" => settings.keep_one = on,
        "protected" => settings.protected = folders(),
        "describe_server" => settings.describe_server = text().unwrap_or_default(),
        "describe_network" => settings.describe_network = on,
        "describe_side" => settings.describe_side = SIDES[at.min(3)],
        "describe_question" => settings.describe_question = path(),
        "describe_system" => settings.describe_system = path(),
        "describe_copyright" => settings.describe_copyright = text().unwrap_or_default(),
        "describe_creator" => settings.describe_creator = text().unwrap_or_default(),
        "describe_kde" => settings.describe_kde = on,
        "describe_digikam" => settings.describe_digikam = on,
        "describe_cloud_server" => settings.describe_cloud_server = text().unwrap_or_default(),
        "map_internet" => settings.map_internet = on,
        "map_tiles" => settings.map_tiles = text().unwrap_or_else(|| OPEN_STREET_MAP.to_string()),
        _ => {
            let number = key.strip_prefix("favourite-").and_then(|number| number.parse::<usize>().ok());
            let Some(folder) = number.and_then(|number| settings.favourites.get_mut(number)) else {
                return false;
            };
            *folder = path();
        }
    }
    true
}

impl App {
    pub(super) fn options(&self) -> Option<Rc<Options>> {
        self.options.borrow().clone()
    }

    fn new_options(self: &Rc<App>) -> Result<Rc<Options>, slint::PlatformError> {
        let window = SettingsWindow::new()?;
        let weak = Rc::downgrade(self);
        let exo = ExoSettings::new(&window, Listed::new(""), move |_, event| {
            if let Some(app) = weak.upgrade() {
                app.setting_event(&event);
            }
        });
        self.connect_places_of(&window);
        self.connect_ollama_of(&window);
        let looks = RefCell::new(skins::looks(&self.set("skins")));
        let options =
            Rc::new(Options { window, exo, looks, facts: RefCell::default(), storage: RefCell::default() });
        *self.options.borrow_mut() = Some(options.clone());
        Ok(options)
    }

    /// `page`: its key, as in `list_all`.
    pub(super) fn open_settings(self: &Rc<App>, page: &str) {
        let options = match self.options().map_or_else(|| self.new_options(), Ok) {
            Ok(options) => options,
            Err(error) => return self.toast(error.to_string(), false),
        };
        {
            let tools = crate::video::tools();
            let ffmpeg = tools.ffmpeg.or(tools.thumbnailer);
            let mut facts = options.facts.borrow_mut();
            facts.ffmpeg = ffmpeg.map_or("ffmpeg".into(), |file| file.display().to_string());
            // (Also one that cannot be used: the reason is told when it is tried.)
            facts.digikam = !matches!(crate::describing::digikam::find(), Ok(None));
        }
        options.looks.borrow_mut().look_again();
        self.show_skin();
        self.show_places();
        self.open_ollama();
        self.open_programs();
        self.ask_for_key(None);
        self.show_settings();
        if let Err(error) = options.exo.open(page) {
            self.toast(error.to_string(), false);
        }
    }

    /// Lists everything as it is now. (What is the same stays the same: a field in which somebody writes keeps its text.)
    pub(super) fn show_settings(&self) {
        let Some(options) = self.options() else { return };
        let settings = self.st.borrow().settings.clone();
        let spoken = language(settings.language.as_deref());
        let t = options.window.global::<Texts>();
        options.window.global::<ProgramIcon>().set_choice(settings.icon);
        {
            let mut looks = options.looks.borrow_mut();
            looks.plain = skins::plain(&t.get_papirus(), &t.get_system());
            looks.canvas = Some(t.get_canvas().into());
            (looks.scheme, looks.skin) = (settings.colours.clamp(0, 2) as usize, settings.skin.clone());
            looks.own.clone_from(&settings.own_colors);
            looks.icons.clone_from(&settings.icons);
        }
        {
            let looks = options.looks.borrow();
            options.exo.edit(|all| {
                all.language = words::language(&spoken);
                all.again(|all| self.list_all(all, &options, &looks, &settings));
                looks.fill(all, &spoken, self.is_dark());
            });
        }
        self.dress_settings(&options);
    }

    /// The pages. Those that several programs have are called the same everywhere (`common`).
    fn list_all(&self, all: &mut Listed, options: &Options, looks: &Looks, s: &Settings) {
        let (t, l) = (options.window.global::<Texts>(), all.language);
        let facts = options.facts.borrow();
        let text = |file: &Option<PathBuf>| file.as_deref().map(text_of).unwrap_or_default();
        let names = |folders: &[PathBuf]| folders.iter().map(|folder| text_of(folder)).collect::<Vec<_>>();
        let dark = options.window.global::<Look>().get_dark();
        // An icon of the skin counts instead of ours.
        let icon = |name: &str, ours: &str| {
            skins::page_icon(looks.icons_from(), name, dark).unwrap_or_else(|| ours.to_string())
        };

        let (integrated, elsewhere) = match integrate::state(&integrate::program_file()) {
            State::Missing => (0, SharedString::default()),
            State::There => (1, SharedString::default()),
            State::Elsewhere(file) => (2, text_of(&file)),
        };
        let means = format!(
            "{} {}",
            t.invoke_integrated(integrated, elsewhere),
            t.invoke_integration_means(cfg!(windows))
        );
        let button = if integrated == 1 { t.get_integration_remove() } else { t.get_integrate() };
        all.common("general")
            .icon(&icon("page-general", "general"))
            .head(t.get_program())
            .list(
                "drag_copies",
                t.get_drag(),
                "",
                &[t.get_drag_moves(), t.get_drag_copies()],
                usize::from(s.drag_copies),
            )
            .letters(l, s.letters)
            .tray_usually(l, s.tray, Some(s.tray_stays), false)
            .tray_look(l, &s.tray_look, s.tray)
            // (With the icon there is always one; what was chosen stays for later.)
            .switch(
                "one_instance",
                t.get_one_instance(),
                if s.tray { t.get_one_instance_icon() } else { t.get_one_instance_what() },
                s.is_alone(),
            )
            .usual(s.tray)
            .enabled(!s.tray)
            .button("integration", t.get_integration(), means, &button)
            .shown(integrate::available());

        let spoken = [t.get_system_language(), "English".into(), "Magyar".into(), "Deutsch".into()];
        let spoken = spoken.each_ref().map(|name| name.as_str());
        let speaks = place(&LANGUAGES, &s.language.as_deref());
        let icons = [
            t.get_icon_frame(),
            t.get_icon_cards(),
            t.get_icon_folder(),
            t.get_icon_pile(),
            t.get_icon_tree(),
        ];
        let icons: Vec<(&str, &str)> = icons.iter().map(|name| name.as_str()).zip(ICONS).collect();
        all.appearance(looks.scheme, &spoken, speaks, looks.place())
            .icon(&icon("page-look", "look"))
            .before("skins")
            .pictures("icon", t.get_icon(), "", &icons, 34, s.icon.clamp(0, 4) as usize);

        let lies = [t.get_pictures_grid(), t.get_pictures_columns(), t.get_pictures_rows()];
        all.common("view")
            .icon(&icon("page-view", "view"))
            .list("pictures", t.get_pictures(), "", &lies, place(&PICTURES, &s.pictures))
            .switch("whole", t.get_whole(), "", s.whole)
            .enabled(s.pictures == PICTURES[0])
            .switch("names", t.get_names(), "", s.names)
            .switch("dims", t.get_dims(), t.get_dims_what(), s.dims)
            .enabled(s.names && s.pictures == PICTURES[0])
            .switch("badges", t.get_badges(), t.get_badges_what(), s.badges)
            .switch("join_raw", t.get_join_raw(), "", s.join_raw)
            .switch("hover_play", t.get_hover_play(), t.get_hover_play_what(), s.hover_play)
            .switch("next_folder", t.get_next_folder(), t.get_next_folder_what(), s.next_folder)
            .switch("show_tree", t.get_show_tree(), "", s.show_tree)
            .switch("show_info", t.get_show_info(), "", s.show_info)
            .button("widths", t.get_widths(), t.get_widths_what(), &t.get_widths_reset());

        let mut page = all
            .common("favourites")
            .icon(&icon("page-favourites", "favourites"))
            .note(t.get_favourites_what());
        for (number, folder) in s.favourites.iter().enumerate() {
            let digit = ((number + 1) % 10).to_string();
            page = page.folder(&format!("favourite-{number}"), digit, "", "", &text(folder)).wide(360);
        }

        let [viewers, editors] = self.known_programs();
        let known = |text: &Option<String>| text.clone().unwrap_or_default();
        all.common("programs")
            .icon(&icon("page-programs", "programs"))
            .folder("viewer", t.get_viewer(), t.get_viewer_what(), "exoimageviewer", &known(&s.viewer))
            .full()
            .list("viewer-list", t.get_from_list(), "", &viewers, usize::MAX)
            .hint(&t.get_choose())
            .enabled(!viewers.is_empty())
            .folder("editor", t.get_editor(), "", "gimp", &known(&s.editor))
            .full()
            .list("editor-list", t.get_from_list(), "", &editors, usize::MAX)
            .hint(&t.get_choose())
            .enabled(!editors.is_empty())
            .folder("ffmpeg", "ffmpeg", t.get_ffmpeg_what(), &facts.ffmpeg, &known(&s.ffmpeg))
            .full()
            .note(t.get_videos());

        let file = super::search::index_file(s, &self.keeps.borrow());
        let describe_file = super::search::describe_file(s);
        let (said, percent, run) = self.index_words(&options.window.global::<Tr>());
        let pause = if run == Run::Paused { t.get_go_on() } else { t.get_pause() };
        all.page("index", t.get_index(), &icon("page-index", FIND))
            .group()
            .switch("index", t.get_index_on(), t.get_index_on_what(), s.index)
            .folders("watched", t.get_folders(), "", &names(&super::search::watched(s)))
            .enabled(s.index)
            .text("exclude", t.get_exclude(), "", "", &s.exclude.join(", "))
            .full()
            .button("index-state", t.get_state(), said, &pause)
            .buttons(&[&pause, &t.get_anew()])
            .menu(&[&t.get_open_file(), &t.get_save_copy()])
            .progress(percent)
            .run(run)
            .done_buttons(&[&t.get_anew()])
            .folder(
                "index_file",
                t.get_index_folder(),
                t.get_index_folder_what(),
                "",
                &text_of(file.parent().unwrap_or(&file)),
            )
            .full()
            .folder("describe_file", t.get_describe_file(), "", "photos.db", &text(&describe_file))
            .full()
            .switch("describe_write", t.get_describe_write(), t.get_describe_write_what(), s.describe_write)
            .switch("describe_show", t.get_describe_show(), t.get_describe_show_what(), s.describe_show);

        all.page("alike", t.get_alike(), &icon("page-alike", ALIKE))
            .switch("keep_one", t.get_keep_one(), "", s.keep_one)
            .folders("protected", t.get_protected(), t.get_protected_what(), &names(&s.protected))
            .note(t.get_alike_what());

        let cloud = plugins::is_on(CLOUD_AI);
        let sides = ["1024".into(), "2048".into(), "4096".into(), t.get_side_whole()];
        let side = SIDES.iter().position(|side| *side == s.describe_side).unwrap_or(1);
        // (Its own part: Ollama above the lines, the names of places between them; ui/settings_window.slint.)
        all.page("ai", t.get_ai(), &icon("page-models", "models"))
            .group()
            .own("ai")
            .also(&["Ollama", &t.get_place_names()])
            .within(1)
            .text(
                "describe_server",
                t.get_server(),
                t.get_server_what(),
                "http://192.168.1.20:11434",
                &s.describe_server,
            )
            .full()
            .switch("describe_network", t.get_network(), t.get_network_what(), s.describe_network)
            .list("describe_side", t.get_side(), t.get_side_what(), &sides, side)
            .folder(
                "describe_question",
                t.get_question(),
                t.get_question_what(),
                "prompt.txt",
                &text(&s.describe_question),
            )
            .full()
            .folder(
                "describe_system",
                t.get_system_prompt(),
                t.get_system_prompt_what(),
                "system.txt",
                &text(&s.describe_system),
            )
            .full()
            .text(
                "describe_copyright",
                "Copyright",
                t.get_copyright_what(),
                "Copyright (c) {year} …",
                &s.describe_copyright,
            )
            .full()
            .text("describe_creator", t.get_author(), "", "", &s.describe_creator)
            .switch("describe_kde", t.get_kde(), t.get_kde_what(), s.describe_kde)
            .shown(cfg!(target_os = "linux"))
            .switch("describe_digikam", t.get_digikam(), t.get_digikam_what(), s.describe_digikam)
            .shown(facts.digikam)
            .within(2)
            .note(if cloud { t.get_cloud_on() } else { t.get_cloud_off() });

        let mut page = all.common("plugins").group().icon(&icon("page-plugins", "plugins"));
        for row in self.plugin_rows(&options.window.global::<Tr>()) {
            let bad = !row.problem.is_empty();
            page = page
                .item(
                    &format!("{PLUGIN}{}", row.id),
                    match row.id.as_str() {
                        plugins::LOCAL_AI => "models",
                        CLOUD_AI => "cloud",
                        plugins::OLLAMA_SETUP => "engines",
                        plugins::ENCRYPTED => "lock",
                        plugins::LAYERED => "layers",
                        plugins::CALENDAR => "timed",
                        MAP => MAP_ICON,
                        _ => "plugins",
                    },
                    row.name,
                    if bad { row.problem } else { row.about },
                    Some(row.on),
                )
                .badge(&row.version, 0)
                .bad(bad)
                .enabled(!bad || row.on);
        }
        let folder = text_of(&self.set("plugins"));
        page.head(t.get_others())
            .button(
                "plugins-folder",
                t.get_others_folder(),
                t.invoke_others_where(folder),
                &t.get_open_folder(),
            )
            .note(t.get_others_what());

        if cloud {
            let page = all
                .page("cloud", t.get_cloud(), &icon("page-cloud", "cloud"))
                .below()
                .text(
                    "describe_cloud_server",
                    t.get_service(),
                    t.get_service_what(),
                    crate::ai::server::OPENAI,
                    &super::extensions::service(s),
                )
                .full();
            let what = match () {
                () if facts.busy => t.get_key_checked(),
                () if facts.has_key => t.get_key_new(),
                () => SharedString::default(),
            };
            let mut page =
                page.text("cloud-key", t.get_key(), what, "sk-…", "").api_key().wrong(&facts.problem);
            if facts.has_key {
                // (Not even its last letters are told: they stay in the store.)
                page = page.stored("").buttons(&[&t.get_key_remove()]);
            }
            page.enabled(!facts.busy).note(t.get_key_what());
        }
        if plugins::is_on(MAP) {
            let tiles = if s.map_tiles == OPEN_STREET_MAP { "" } else { &s.map_tiles };
            all.page("map", t.get_map(), &icon("page-map", MAP_ICON))
                .below()
                .switch("map_internet", "OpenStreetMap", t.get_street_map_what(), s.map_internet)
                .text("map_tiles", t.get_map_tiles(), t.get_map_tiles_what(), OPEN_STREET_MAP, tiles)
                .full();
        }

        // (On Linux all programs share the small pictures.)
        let data = if cfg!(target_os = "linux") { t.get_keeps_data() } else { t.get_keeps_data_small() };
        let page = all.common("storage").icon(&icon("page-storage", "folder")).group();
        let contents = [t.get_keeps_settings(), data];
        options.storage.borrow().list(
            page,
            l,
            &self.keeps.borrow(),
            contents.each_ref().map(|text| text.as_str()),
        );
    }

    /// What the index does just now: it changes often, and nothing else with it.
    pub(super) fn show_index_state(&self) {
        let Some(options) = self.options() else { return };
        let (said, percent, run) = self.index_words(&options.window.global::<Tr>());
        let t = options.window.global::<Texts>();
        let pause = if run == Run::Paused { t.get_go_on() } else { t.get_pause() };
        options.exo.edit(|all| {
            if let Some(line) = all.line_mut("index-state") {
                (line.what, line.percent, line.run) = (said, percent, run);
                line.buttons[0] = pause.into();
            }
        });
    }

    /// The user has done something in the window.
    pub(super) fn setting_event(self: &Rc<App>, event: &Event) {
        let Some(options) = self.options() else { return };
        let heard = options.looks.borrow_mut().hear(event, false, self.is_dark());
        if heard != Heard::Nothing {
            {
                let (looks, mut st) = (options.looks.borrow(), self.st.borrow_mut());
                st.settings.colours = looks.scheme as i32;
                st.settings.skin.clone_from(&looks.skin);
                st.settings.own_colors.clone_from(&looks.own);
                st.settings.icons.clone_from(&looks.icons);
            }
            if heard == Heard::Keep {
                self.save();
            }
            // (While somebody drags a colour there is no time for more.)
            if matches!(event, Event::Colour { done: false, .. }) {
                return self.show_colours();
            }
            // (Icons with one colour have that of the texts.)
            self.show_skin();
            if matches!(event, Event::Colour { .. }) {
                return;
            }
            return self.show_settings();
        }
        if self.storage_event(&options, event) {
            return;
        }
        match event {
            Event::Changed { key, value } => self.set_one(&options, key, value),
            Event::Browse { key } => {
                let start = self.st.borrow().folder.clone();
                work::choose(For::Setting(key.clone()), start, self.tell.clone());
            }
            Event::Pressed { key, button } => match (key.as_str(), button) {
                ("integration", _) => self.toggle_integration(),
                ("index-state", 0) => self.index_act("pause"),
                ("index-state", _) => self.index_act("rebuild"),
                ("cloud-key", _) => self.ask_for_key(Some(String::new())),
                ("plugins-folder", _) => self.open_own_folder(&self.set("plugins")),
                ("widths", _) => self.usual_widths(),
                ("skins-folder", _) => self.open_own_folder(&self.set("skins")),
                _ => {}
            },
            Event::Menu { key, at } if key == "index-state" => {
                self.index_act(if *at == 0 { "open" } else { "copy" });
            }
            _ => {}
        }
    }

    /// The page with the two places. True: it was for this one.
    fn storage_event(self: &Rc<App>, options: &Options, event: &Event) -> bool {
        let done = {
            let (mut page, mut keeps) = (options.storage.borrow_mut(), self.keeps.borrow_mut());
            match event {
                Event::Changed { key, value } if page.changed(key, value, &keeps) => Pressed::Done,
                Event::Pressed { key, button } => page.pressed(key, *button, &mut keeps),
                _ => Pressed::No,
            }
        };
        match done {
            Pressed::No => return false,
            Pressed::Done => self.show_settings(),
            Pressed::Restart => self.start_again(),
        }
        true
    }

    /// Shows a folder in which the user may put something; it is made if it is not there yet.
    fn open_own_folder(&self, folder: &Path) {
        match std::fs::create_dir_all(folder) {
            Ok(()) => self.started(crate::start::open(folder), ""),
            Err(error) => self.toast(format!("{}: {error}", folder.display()), false),
        }
    }

    fn set_one(self: &Rc<App>, options: &Options, key: &str, value: &Value) {
        if let Some(id) = key.strip_prefix(PLUGIN) {
            return self.switch_plugin(id, value.is_on());
        }
        match key {
            // One out of the list goes into the field above it.
            "viewer-list" | "editor-list" => {
                let name = options.exo.read(|all| all.line(key)?.names.get(value.at()).cloned());
                options.exo.edit(|all| all.set(key, Value::NOT_CHOSEN));
                if let Some(name) = name {
                    options.exo.enter(key.trim_end_matches("-list"), name);
                }
                return;
            }
            "index_file" => {
                let folder = PathBuf::from(value.text().trim());
                if folder.is_dir() {
                    self.move_index(&folder);
                } else {
                    // (There is no such folder: the one that counts stands there again.)
                    self.show_settings();
                }
                return;
            }
            "cloud-key" => {
                let key = value.text().trim();
                if !key.is_empty() {
                    self.ask_for_key(Some(key.to_string()));
                }
                return;
            }
            _ => {}
        }
        let before = self.st.borrow().settings.clone();
        if !take(&mut self.st.borrow_mut().settings, key, value) {
            return eprintln!("exoimagebrowser: unknown setting {key}");
        }
        self.settings_changed(&before);
        if key == "describe_cloud_server" {
            self.ask_for_key(None);
        }
    }

    /// The button acts at once: these are files outside of the settings.
    fn toggle_integration(&self) {
        let done = if integrate::state(&integrate::program_file()) == State::There {
            integrate::remove()
        } else {
            crate::command::install(&self.st.borrow().settings)
        };
        if let Err(error) = done {
            self.toast(error.to_string(), false);
        }
        self.show_settings();
    }

    /// Something was chosen in the dialog of the system.
    pub(super) fn setting_chosen(&self, key: &str, path: &Path) {
        let Some(options) = self.options() else { return };
        let path = path.to_string_lossy();
        if matches!(key, "watched" | "protected") {
            options.exo.add(key, &path);
        } else {
            options.exo.enter(key, path.as_ref());
        }
    }

    /// Everything that is different now counts from now on.
    pub(super) fn settings_changed(self: &Rc<App>, before: &Settings) {
        let now = self.st.borrow().settings.clone();
        if now == *before {
            // (What was typed may be written in another way: "gimp " is "gimp".)
            return self.show_settings();
        }
        let ui = self.ui();
        self.join_raw.store(now.join_raw, Ordering::Relaxed);
        crate::video::use_tools(now.ffmpeg.as_deref());
        ui.global::<ProgramIcon>().set_choice(now.icon);
        let (tree, info) = now.panels(self.st.borrow().sorting);
        ui.set_show_tree(tree);
        ui.set_show_info(info);
        if now.language != before.language {
            self.speak(now.language.as_deref());
            // (What is written there from the program itself.)
            self.show_foreign();
        }
        if (now.map_internet, &now.map_tiles) != (before.map_internet, &before.map_tiles) {
            self.map_from(now.map_internet);
        }
        self.in_both(|app| {
            app.show_order();
            app.shape();
        });
        if now.join_raw != before.join_raw {
            // Everything is counted anew.
            self.st.borrow_mut().asked.clear();
            self.show_tree();
            self.in_both(|app| app.read_again());
        }
        self.begin_sorting();
        self.save();
        self.plan_describe();
        // The entry in the menu shows the picture that is chosen, and speaks the language.
        let looks = |s: &Settings| (s.icon, s.language.clone());
        if looks(before) != looks(&now) && integrate::state(&integrate::program_file()) == State::There {
            if let Err(error) = crate::command::install(&now) {
                self.toast(error.to_string(), false);
            }
        }
        let index = |s: &Settings| (s.index, s.watched.clone(), s.exclude.clone(), s.describe_file.clone());
        if index(before) != index(&now) {
            self.plan_index();
        }
        if before.describe_show != now.describe_show {
            self.look_again();
        }
        if now.letters != before.letters {
            self.show_colours();
        }
        crate::handover::alone(now.is_alone());
        self.show_tray();
        self.show_settings();
    }

    /// The language of all texts, from now on.
    pub(super) fn speak(&self, chosen: Option<&str>) {
        let language = language(chosen);
        // (English is what the texts are written in: no translation.)
        if let Err(error) = slint::select_bundled_translation(if language == "en" { "" } else { &language }) {
            eprintln!("exoimagebrowser: {error}");
        }
        let mut st = self.st.borrow_mut();
        st.comma = language != "en";
        st.grid.comma = st.comma;
        st.other.grid.comma = st.comma;
    }
}
