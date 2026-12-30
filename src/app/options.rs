// The settings window: what is in it when it opens, and what happens when something in it is set. Everything counts at once.

use super::work::{self, For};
use super::{language, model, text_of, App, Found, Look, ProgramIcon, SettingsWindow};
use crate::index::words::fold;
use crate::integrate::{self, State};
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

const LANGUAGES: [Option<&str>; 4] = [None, Some("en"), Some("hu"), Some("de")];
/// The longer side of the pictures for the AI, in the order of the list.
const SIDES: [u32; 4] = [1024, 2048, 4096, 0];
/// In the order of the list: a grid, columns, filled rows.
const PICTURES: [i32; 3] = [1, 3, 0];

fn filled(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// The things whose names have all the words; accents do not count. Those that begin like this come first.
fn found(all: Vec<Found>, text: &str) -> Vec<Found> {
    let text = fold(text.trim());
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut fit: Vec<Found> =
        all.into_iter().filter(|one| words.iter().all(|word| fold(&one.name).contains(word))).collect();
    fit.sort_by_key(|one| !fold(&one.name).starts_with(&text));
    fit
}

impl App {
    /// `page`: 0 general, 1 view, 2 index, 3 alike, 4 programs, 5 appearance, 6 descriptions, 7 extensions, 8 favourite folders.
    pub(super) fn open_settings(self: &Rc<App>, page: i32) {
        let known = self.options.borrow().as_ref().map(SettingsWindow::clone_strong);
        let window = match known {
            Some(window) => window,
            None => match SettingsWindow::new() {
                Ok(window) => {
                    self.connect_settings(&window);
                    *self.options.borrow_mut() = Some(window.clone_strong());
                    window
                }
                Err(error) => return self.toast(error.to_string(), false),
            },
        };
        self.fill_settings(&window);
        self.show_skin();
        self.list_skins();
        self.show_integration();
        self.show_places();
        self.open_ollama();
        self.open_extensions();
        self.open_programs(&window);
        self.show_index_state();
        window.invoke_show_page(page);
        if let Err(error) = window.show() {
            self.toast(error.to_string(), false);
        }
    }

    fn connect_settings(self: &Rc<App>, window: &SettingsWindow) {
        let weak = Rc::downgrade(self);
        // (A moment later: the value may only just be on its way into the property.)
        window.on_touched(move || {
            if let Some(app) = weak.upgrade() {
                app.later(&app.timers.settings, 60, |app| app.take_settings());
            }
        });
        let (own, weak) = (window.as_weak(), Rc::downgrade(self));
        window.on_closed(move || {
            if let Some(window) = own.upgrade() {
                let _ = window.hide();
            }
            if let Some(app) = weak.upgrade() {
                app.timers.settings.stop();
                app.take_settings();
            }
        });
        // (What stands in a line that nobody has left yet counts, too.)
        let weak = Rc::downgrade(self);
        window.window().on_close_requested(move || {
            if let Some(app) = weak.upgrade() {
                app.timers.settings.stop();
                app.take_settings();
            }
            slint::CloseRequestResponse::HideWindow
        });
        let own = window.as_weak();
        window.on_look_for(move |text| {
            if let Some(window) = own.upgrade() {
                let found = found(window.get_index().iter().collect(), &text);
                window.set_found(model(found));
            }
        });
        self.connect_skins(window);
        self.connect_places_of(window);
        self.connect_ollama_of(window);
        self.connect_extensions(window);
        let weak = Rc::downgrade(self);
        window.on_toggle_integration(move || {
            if let Some(app) = weak.upgrade() {
                app.toggle_integration();
            }
        });
        let own = window.as_weak();
        window.on_favourite_edited(move |i, text| {
            if let Some(window) = own.upgrade() {
                window.get_favourites().set_row_data(i as usize, text);
            }
        });
        let own = window.as_weak();
        window.on_watched_removed(move |i| {
            if let Some(window) = own.upgrade() {
                let all = window.get_watched();
                let folders = all.iter().enumerate().filter(|(n, _)| *n != i as usize);
                window.set_watched(model(folders.map(|(_, folder)| folder).collect()));
            }
        });
        let weak = Rc::downgrade(self);
        window.on_protected_removed({
            let own = window.as_weak();
            move |i| {
                if let Some(window) = own.upgrade() {
                    let all = window.get_protected();
                    let folders = all.iter().enumerate().filter(|(n, _)| *n != i as usize);
                    window.set_protected(model(folders.map(|(_, folder)| folder).collect()));
                }
            }
        });
        window.on_index_act(move |what| {
            if let Some(app) = weak.upgrade() {
                app.index_act(&what);
            }
        });
        let weak = Rc::downgrade(self);
        window.on_browse(move |field| {
            if let Some(app) = weak.upgrade() {
                let start = app.st.borrow().folder.clone();
                work::choose(For::Setting(field), start, app.tell.clone());
            }
        });
    }

    fn fill_settings(&self, window: &SettingsWindow) {
        let st = self.st.borrow();
        let settings = &st.settings;
        let place = |known: Option<usize>| known.unwrap_or(0) as i32;
        window.set_language_index(place(LANGUAGES.iter().position(|l| *l == settings.language.as_deref())));
        window.set_pictures_index(place(PICTURES.iter().position(|p| *p == settings.pictures)));
        window.set_theme_index(settings.colours);
        window.set_icon_index(settings.icon.clamp(0, 4));
        window.global::<ProgramIcon>().set_choice(settings.icon);
        window.set_drag_index(i32::from(settings.drag_copies));
        window.set_index_on(settings.index);
        let folders = super::search::watched(settings).iter().map(|folder| text_of(folder)).collect();
        window.set_watched(model(folders));
        window.set_exclude(settings.exclude.join(", ").into());
        window.set_keep_one(settings.keep_one);
        window.set_protected(model(settings.protected.iter().map(|folder| text_of(folder)).collect()));
        let place = super::search::index_file(settings, &self.data);
        window.set_index_folder(text_of(place.parent().unwrap_or(&place)));
        window
            .set_describe(super::search::describe_file(settings).as_deref().map(text_of).unwrap_or_default());
        window.set_describe_write(settings.describe_write);
        window.set_ai_server(settings.describe_server.as_str().into());
        window.set_ai_network(settings.describe_network);
        window.set_ai_kde(settings.describe_kde);
        window.set_ai_copyright(settings.describe_copyright.as_str().into());
        window.set_ai_creator(settings.describe_creator.as_str().into());
        window.set_ai_kde_shown(cfg!(target_os = "linux"));
        window.set_ai_digikam(settings.describe_digikam);
        // (Also one that cannot be used: the reason is told when it is tried.)
        window.set_ai_digikam_shown(!matches!(crate::describing::digikam::find(), Ok(None)));
        let side = SIDES.iter().position(|side| *side == settings.describe_side).unwrap_or(1);
        window.set_ai_side(side as i32);
        let file = |file: &Option<PathBuf>| file.as_deref().map(text_of).unwrap_or_default();
        window.set_ai_question(file(&settings.describe_question));
        window.set_ai_system(file(&settings.describe_system));
        window.set_names(settings.names);
        window.set_whole(settings.whole);
        window.set_join_raw(settings.join_raw);
        window.set_next_folder(settings.next_folder);
        window.set_show_tree(settings.show_tree);
        window.set_show_info(settings.show_info);
        window.set_viewer(settings.viewer.clone().unwrap_or_default().into());
        window.set_editor(settings.editor.clone().unwrap_or_default().into());
        window.set_ffmpeg(settings.ffmpeg.clone().unwrap_or_default().into());
        let tools = crate::video::tools();
        let found = tools.ffmpeg.or(tools.thumbnailer);
        window.set_ffmpeg_found(found.as_deref().map(text_of).unwrap_or_default());
        window.set_place(text_of(&self.data));
        window.set_has_map(crate::plugins::is_on(crate::plugins::MAP));
        window.set_map_internet(settings.map_internet);
        let own = settings.map_tiles != crate::settings::OPEN_STREET_MAP;
        window.set_map_tiles(if own { settings.map_tiles.as_str().into() } else { "".into() });
        let favourites = settings.favourites.iter().map(|f| f.as_deref().map(text_of).unwrap_or_default());
        let favourites: ModelRc<SharedString> = model(favourites.collect());
        window.set_favourites(favourites);
    }

    /// Whether the program is in the menu of the system.
    fn show_integration(&self) {
        let options = self.options.borrow();
        let Some(window) = options.as_ref() else { return };
        window.set_integration_system(match () {
            () if !integrate::available() => 0,
            () if cfg!(windows) => 2,
            () => 1,
        });
        let (state, elsewhere) = match integrate::state(&integrate::program_file()) {
            State::Missing => (0, SharedString::default()),
            State::There => (1, SharedString::default()),
            State::Elsewhere(file) => (2, text_of(&file)),
        };
        window.set_integration(state);
        window.set_integration_elsewhere(elsewhere);
    }

    /// The button acts at once: these are files outside of the settings.
    fn toggle_integration(self: &Rc<App>) {
        let done = if integrate::state(&integrate::program_file()) == State::There {
            integrate::remove()
        } else {
            crate::command::install(&self.st.borrow().settings)
        };
        if let Err(error) = done {
            self.toast(error.to_string(), false);
        }
        self.show_integration();
    }

    pub(super) fn setting_chosen(self: &Rc<App>, field: i32, path: &Path) {
        if let Some(window) = self.options.borrow().as_ref() {
            match field {
                10 => window.set_viewer(text_of(path)),
                11 => window.set_editor(text_of(path)),
                12 => window.set_ffmpeg(text_of(path)),
                20 => {
                    let mut folders: Vec<SharedString> = window.get_watched().iter().collect();
                    folders.push(text_of(path));
                    window.set_watched(model(folders));
                }
                23 => {
                    let mut folders: Vec<SharedString> = window.get_protected().iter().collect();
                    folders.push(text_of(path));
                    window.set_protected(model(folders));
                }
                21 => window.set_index_folder(text_of(path)),
                24 => window.set_ai_question(text_of(path)),
                25 => window.set_ai_system(text_of(path)),
                22 => window.set_describe(text_of(path)),
                _ => window.get_favourites().set_row_data(field as usize, text_of(path)),
            }
        }
        self.take_settings();
    }

    /// Everything in the window counts from now on.
    fn take_settings(self: &Rc<App>) {
        let Some(window) = self.options.borrow().as_ref().map(SettingsWindow::clone_strong) else { return };
        let choice = |index: i32, most: usize| (index.max(0) as usize).min(most);
        let ui = self.ui();
        let joined;
        let before = self.st.borrow().settings.clone();
        let old_language = {
            let mut st = self.st.borrow_mut();
            let st = &mut *st;
            let settings = &mut st.settings;
            let old = settings.language.clone();
            settings.language = LANGUAGES[choice(window.get_language_index(), 3)].map(str::to_string);
            settings.pictures = PICTURES[choice(window.get_pictures_index(), 2)];
            settings.colours = window.get_theme_index().clamp(0, 2);
            settings.icon = window.get_icon_index().clamp(0, 4);
            settings.drag_copies = window.get_drag_index() == 1;
            settings.index = window.get_index_on();
            let folders: Vec<PathBuf> =
                window.get_watched().iter().filter_map(|folder| filled(&folder)).map(PathBuf::from).collect();
            // (Not changed: it may still follow the folder of the system.)
            if folders != super::search::watched(settings) {
                settings.watched = Some(folders);
            }
            settings.exclude = window.get_exclude().split(',').filter_map(filled).collect();
            let describe = filled(&window.get_describe()).map(PathBuf::from);
            if describe != super::search::describe_file(settings) {
                settings.describe_file = describe;
            }
            settings.describe_write = window.get_describe_write();
            settings.keep_one = window.get_keep_one();
            settings.protected = window
                .get_protected()
                .iter()
                .filter_map(|folder| filled(&folder))
                .map(PathBuf::from)
                .collect();
            settings.describe_server = window.get_ai_server().trim().to_string();
            settings.describe_network = window.get_ai_network();
            settings.describe_kde = window.get_ai_kde();
            settings.describe_digikam = window.get_ai_digikam();
            settings.describe_copyright = window.get_ai_copyright().trim().to_string();
            settings.describe_creator = window.get_ai_creator().trim().to_string();
            settings.describe_side = SIDES[choice(window.get_ai_side(), 3)];
            settings.describe_question = filled(&window.get_ai_question()).map(PathBuf::from);
            settings.describe_system = filled(&window.get_ai_system()).map(PathBuf::from);
            settings.names = window.get_names();
            settings.whole = window.get_whole();
            joined = settings.join_raw != window.get_join_raw();
            settings.join_raw = window.get_join_raw();
            settings.next_folder = window.get_next_folder();
            self.join_raw.store(settings.join_raw, Ordering::Relaxed);
            settings.show_tree = window.get_show_tree();
            settings.show_info = window.get_show_info();
            settings.viewer = filled(&window.get_viewer());
            settings.editor = filled(&window.get_editor());
            settings.ffmpeg = filled(&window.get_ffmpeg());
            crate::video::use_tools(settings.ffmpeg.as_deref());
            settings.map_internet = window.get_map_internet();
            settings.map_tiles = filled(&window.get_map_tiles())
                .unwrap_or_else(|| crate::settings::OPEN_STREET_MAP.to_string());
            for (i, folder) in window.get_favourites().iter().enumerate().take(10) {
                settings.favourites[i] = filled(&folder).map(PathBuf::from);
            }
            ui.global::<Look>().set_choice(settings.colours);
            ui.global::<ProgramIcon>().set_choice(settings.icon);
            let (tree, info) = settings.panels(st.sorting);
            ui.set_show_tree(tree);
            ui.set_show_info(info);
            old
        };
        if let Some(folder) =
            filled(&window.get_index_folder()).map(PathBuf::from).filter(|folder| folder.is_dir())
        {
            self.move_index(&folder);
        }
        let now = self.st.borrow().settings.clone();
        if now == before {
            return;
        }
        if now.language != old_language {
            self.speak(now.language.as_deref());
            // (What is written here from the program itself.)
            self.list_skins();
            self.show_extensions();
            self.show_index_state();
            self.show_foreign();
            window.set_found(model(vec![]));
        }
        if now.colours != before.colours {
            self.show_skin();
            self.list_skins();
        }
        if (now.map_internet, &now.map_tiles) != (before.map_internet, &before.map_tiles) {
            self.map_from(now.map_internet);
        }
        if now.watched != before.watched {
            self.show_index_state();
        }
        self.in_both(|app| {
            app.show_order();
            app.shape();
        });
        if joined {
            // Everything is counted anew.
            self.st.borrow_mut().asked.clear();
            self.show_tree();
            self.in_both(|app| app.read_again());
        }
        self.begin_sorting();
        self.save();
        self.plan_describe();
        // The entry in the menu shows the picture that is chosen, and speaks the language.
        let looks = |s: &crate::settings::Settings| (s.icon, s.language.clone());
        if looks(&before) != looks(&now) && integrate::state(&integrate::program_file()) == State::There {
            if let Err(error) = crate::command::install(&now) {
                self.toast(error.to_string(), false);
            }
        }
        let index = |s: &crate::settings::Settings| {
            (s.index, s.watched.clone(), s.exclude.clone(), s.describe_file.clone())
        };
        if index(&before) != index(&now) {
            self.plan_index();
        }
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
