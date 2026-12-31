// The icon beside the clock (it is that of all Exo programs: exocommon). While it is there, the program stays when its window is closed: the index
// goes on, and the window is there again at once. Only the program that others hand their wishes to has it: a second window simply ends.

use super::{front, App, ExoTrayIcon, ProgramIcon, Texts, Tr};
use crate::handover;
use crate::index::keeper::Phase;
use crate::system_colours;
use exocommon::tray::{self, Entry, Submenu};
use exocommon::{words, Run, Tray};
use slint::{ComponentHandle, Image, TimerMode};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// Before the path, in the key of a favourite folder.
const FOLDER: &str = "folder:";
/// How often it is looked whether the bar with the clock is light or dark. (The Mac has to start a small program for it.)
const LOOK_AGAIN: Duration = Duration::from_secs(if cfg!(target_os = "macos") { 60 } else { 10 });

impl App {
    /// Once, when the program starts.
    pub(super) fn begin_tray(self: &Rc<App>) {
        let weak = Rc::downgrade(self);
        let icon = ExoTrayIcon::new("ExoImageBrowser", &self.spoken(), move |what| {
            if let Some(app) = weak.upgrade() {
                app.tray_chosen(&what);
            }
        });
        *self.tray.borrow_mut() = Some(icon);
        self.show_tray();
        // The one with lines follows the bar with the clock when that becomes light or dark.
        let weak = Rc::downgrade(self);
        self.timers.tray.start(TimerMode::Repeated, LOOK_AGAIN, move || {
            if let Some(app) = weak.upgrade() {
                app.follow_system();
            }
        });
    }

    fn spoken(&self) -> String {
        super::language(self.st.borrow().settings.language.as_deref())
    }

    fn follow_system(&self) {
        let follows = {
            let settings = &self.st.borrow().settings;
            settings.tray && settings.tray_look == tray::LOOKS[0]
        };
        if follows && self.tray_dark.get() != tray::on_dark(system_colours::bar_is_dark()) {
            self.show_tray();
        }
    }

    /// As the settings say.
    pub(super) fn show_tray(&self) {
        let (on, look) = {
            let settings = &self.st.borrow().settings;
            (settings.tray, settings.tray_look.clone())
        };
        let coloured = || self.ui().global::<ProgramIcon>().get_picture();
        let picture = match look.as_str() {
            "colour" => coloured(),
            look => {
                self.tray_dark.set(tray::on_dark(system_colours::bar_is_dark()));
                let svg = tray::dressed(look, self.tray_dark.get(), tray::BROWSER, "");
                Image::load_from_svg_data(svg.as_bytes()).unwrap_or_else(|_| coloured())
            }
        };
        let failed = match self.tray.borrow_mut().as_mut() {
            Some(icon) => icon.show(on, picture).err(),
            None => return,
        };
        if let Some(error) = failed {
            eprintln!("exoimagebrowser: no icon beside the clock: {error}");
        }
        self.fill_tray();
    }

    /// What stands in its menu.
    pub(super) fn fill_tray(&self) {
        if !self.tray.borrow().as_ref().is_some_and(ExoTrayIcon::is_shown) {
            return;
        }
        let spoken = self.spoken();
        let (l, ui) = (words::language(&spoken), self.ui());
        let texts = ui.global::<Texts>();
        let (_, percent, run) = self.index_words(&ui.global::<Tr>());
        let (index, busy, favourites) = {
            let st = self.st.borrow();
            let folders: Vec<PathBuf> = st.settings.favourites.iter().flatten().cloned().collect();
            (st.settings.index, st.index.phase != Phase::Idle, folders)
        };
        let mut entries = Vec::new();
        let mut now = String::new();
        if index && busy {
            // (Its second line says what it does just now, with a folder that changes all the time.)
            now = format!("{}: {percent} %", texts.get_index());
            entries.push(Entry::new("", now.clone()));
            entries.push(Entry::new(
                "pause",
                if run == Run::Paused { texts.get_go_on() } else { texts.get_pause() },
            ));
        }
        entries.push(Entry::new("settings", texts.get_window()));
        let folders = favourites.iter().map(|folder| {
            let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
            Entry::new(&format!("{FOLDER}{}", folder.display()), name)
        });
        let folders: Vec<Entry> = folders.collect();
        let name = words::page("favourites", l).map_or("", |(name, _)| name);
        let menus =
            if folders.is_empty() { vec![] } else { vec![Submenu { name: name.into(), entries: folders }] };
        if let Some(icon) = self.tray.borrow_mut().as_mut() {
            icon.language(&spoken);
            icon.entries(entries);
            icon.menus(menus);
            icon.now(&now);
        }
    }

    fn tray_chosen(self: &Rc<App>, what: &Tray) {
        match what {
            Tray::Window => self.come(),
            Tray::Quit => {
                let _ = slint::quit_event_loop();
            }
            Tray::Chosen(key) => match key.strip_prefix(FOLDER) {
                Some(folder) => {
                    self.come();
                    self.open_folder(Path::new(folder), super::folders::Way::New);
                }
                None if key == "pause" => self.index_act("pause"),
                None => self.open_settings("general"),
            },
        }
    }

    /// The window, in front; also when it was only an icon until now.
    pub(super) fn come(&self) {
        let ui = self.ui();
        if handover::is_hidden() {
            handover::hide(false);
            if let Err(error) = ui.show() {
                eprintln!("exoimagebrowser: {error}");
            }
        }
        front::bring(&ui);
    }

    /// The window is being closed. True: the program stays, as an icon.
    pub(super) fn goes_into_the_tray(&self) -> bool {
        let wanted = {
            let settings = &self.st.borrow().settings;
            settings.tray && settings.tray_stays
        };
        let there = self.tray.borrow().as_ref().is_some_and(ExoTrayIcon::is_shown);
        // (Without a place for icons nobody could find it again.)
        if !(wanted && there && tray::place()) {
            return false;
        }
        self.stop_playing();
        self.remember_window();
        if let Some(options) = self.options() {
            options.exo.finish();
            let _ = options.window.hide();
        }
        handover::hide(true);
        true
    }
}
