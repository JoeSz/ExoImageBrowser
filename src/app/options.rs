// The settings window: what is in it when it opens, and what happens on OK.

use super::work::{self, For};
use super::{language, model, text_of, App, Look, ProgramIcon, SettingsWindow};
use slint::{ComponentHandle, Model, ModelRc, SharedString};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;

const LANGUAGES: [Option<&str>; 4] = [None, Some("en"), Some("hu"), Some("de")];
/// In the order of the list: a grid, columns, filled rows.
const PICTURES: [i32; 3] = [1, 3, 0];

fn filled(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

impl App {
    /// `page`: 0 general, 1 view, 4 programs, 8 favourite folders.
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
        window.invoke_show_page(page);
        if let Err(error) = window.show() {
            self.toast(error.to_string(), false);
        }
    }

    fn connect_settings(self: &Rc<App>, window: &SettingsWindow) {
        let weak = Rc::downgrade(self);
        window.on_ok(move || {
            if let Some(app) = weak.upgrade() {
                app.take_settings();
            }
        });
        let own = window.as_weak();
        window.on_cancel(move || {
            if let Some(window) = own.upgrade() {
                let _ = window.hide();
            }
        });
        let own = window.as_weak();
        window.on_favourite_edited(move |i, text| {
            if let Some(window) = own.upgrade() {
                window.get_favourites().set_row_data(i as usize, text);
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
        window.set_names(settings.names);
        window.set_whole(settings.whole);
        window.set_join_raw(settings.join_raw);
        window.set_next_folder(settings.next_folder);
        window.set_show_tree(settings.show_tree);
        window.set_show_info(settings.show_info);
        window.set_viewer(settings.viewer.clone().unwrap_or_default().into());
        window.set_editor(settings.editor.clone().unwrap_or_default().into());
        window.set_place(text_of(&self.data));
        let favourites = settings.favourites.iter().map(|f| f.as_deref().map(text_of).unwrap_or_default());
        let favourites: ModelRc<SharedString> = model(favourites.collect());
        window.set_favourites(favourites);
        window.invoke_colours(settings.colours);
    }

    pub(super) fn setting_chosen(&self, field: i32, path: &Path) {
        if let Some(window) = self.options.borrow().as_ref() {
            match field {
                10 => window.set_viewer(text_of(path)),
                11 => window.set_editor(text_of(path)),
                _ => window.get_favourites().set_row_data(field as usize, text_of(path)),
            }
        }
    }

    /// OK.
    fn take_settings(self: &Rc<App>) {
        let Some(window) = self.options.borrow().as_ref().map(SettingsWindow::clone_strong) else { return };
        let _ = window.hide();
        let choice = |index: i32, most: usize| (index.max(0) as usize).min(most);
        let ui = self.ui();
        let joined;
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
        let new_language = self.st.borrow().settings.language.clone();
        if new_language != old_language {
            self.speak(new_language.as_deref());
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
