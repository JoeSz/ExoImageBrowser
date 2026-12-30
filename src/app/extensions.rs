// The page "Extensions" of the settings: the plugins (src/plugins.rs). A switch acts at once, and what is switched off ends at once.

use super::work::News;
use super::{language, model, text_of, App, Extensions, PluginRow, SettingsWindow, Tr};
use crate::ai::server::{self, NO_KEY, OPENAI};
use crate::plugins::{
    self, in_language, Switched, CALENDAR, CLOUD_AI, ENCRYPTED, LOCAL_AI, MAP, OFF, OLDER, OLLAMA_SETUP,
};
use crate::settings::Settings;
use crate::start;
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

pub(super) fn switched(settings: &Settings) -> Switched {
    Switched { on: settings.plugins_on.clone(), off: settings.plugins_off.clone() }
}

/// As the user has it, whether it can be used or not.
fn is_wanted(settings: &Settings, id: &str) -> bool {
    let has = |list: &[String]| list.iter().any(|other| other == id);
    if plugins::is_usual(id) {
        !has(&settings.plugins_off)
    } else {
        has(&settings.plugins_on)
    }
}

/// The address of the service in the internet.
pub(super) fn service(settings: &Settings) -> String {
    let own = settings.describe_cloud_server.trim().trim_end_matches('/');
    if own.is_empty() { OPENAI } else { own }.to_string()
}

/// "OpenAI", or the name of the server.
pub(super) fn service_name(url: &str) -> String {
    if url == OPENAI {
        return "OpenAI".into();
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest).to_string()
}

impl App {
    /// What an error of a plugin means for the user.
    pub(super) fn plugin_words(&self, why: &str) -> SharedString {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        match why.strip_prefix(OFF) {
            Some(ENCRYPTED) => tr.invoke_encrypted_off(),
            Some(_) => tr.invoke_ai_off(),
            None if why == NO_KEY => tr.invoke_no_key(),
            None => why.into(),
        }
    }

    pub(super) fn show_extensions(&self) {
        let options = self.options.borrow();
        let Some(window) = options.as_ref() else { return };
        let (switched, service, spoken) = {
            let settings = &self.st.borrow().settings;
            (switched(settings), service(settings), language(settings.language.as_deref()))
        };
        let tr = window.global::<Tr>();
        let mut rows: Vec<PluginRow> = Vec::new();
        let found = plugins::all(&self.data);
        // (Our own ones first, in this order; also if one is missing: a program that was taken along without its folder.)
        let ours = [LOCAL_AI, CLOUD_AI, OLLAMA_SETUP, ENCRYPTED, CALENDAR, MAP];
        for id in ours {
            if !found.iter().any(|found| found.id == id) {
                rows.push(PluginRow {
                    id: id.into(),
                    name: id.into(),
                    problem: tr.invoke_plugin_missing(),
                    ..PluginRow::default()
                });
            }
        }
        let place = |id: &str| ours.iter().position(|own| *own == id).unwrap_or(ours.len());
        let mut found: Vec<_> = found.iter().collect();
        found.sort_by_key(|found| place(&found.id));
        rows.extend(found.into_iter().map(|found| match &found.plugin {
            Ok(plugin) => {
                let about = plugin.actions.first();
                let about = about.map(|action| in_language(&action.labels, &action.label, &spoken));
                PluginRow {
                    id: found.id.as_str().into(),
                    name: in_language(&plugin.names, &plugin.name, &spoken).into(),
                    about: about.unwrap_or_default().into(),
                    version: plugin.version.as_str().into(),
                    on: found.is_on(&switched),
                    problem: "".into(),
                }
            }
            Err(why) => PluginRow {
                id: found.id.as_str().into(),
                name: found.id.as_str().into(),
                problem: if why == OLDER { tr.invoke_plugin_older() } else { why.into() },
                on: found.is_on(&switched),
                ..PluginRow::default()
            },
        }));
        let page = window.global::<Extensions>();
        page.set_rows(model(rows));
        page.set_folder(text_of(&plugins::own_folder(&self.data)));
        page.set_cloud(plugins::is_on(CLOUD_AI));
        page.set_service(service.into());
    }

    /// When the settings open.
    pub(super) fn open_extensions(&self) {
        self.show_extensions();
        self.ask_for_key(None);
    }

    /// Whether there is a key; `new`: it is kept from now on. (The store of the system may let us wait.)
    fn ask_for_key(&self, new: Option<String>) {
        if !plugins::is_on(CLOUD_AI) {
            return;
        }
        let service = service(&self.st.borrow().settings);
        if let Some(window) = self.options.borrow().as_ref() {
            window.global::<Extensions>().set_busy(new.is_some());
            window.global::<Extensions>().set_problem("".into());
        }
        let tell = self.tell.clone();
        std::thread::spawn(move || tell.tell(News::Key(server::key(&service, new.as_deref()))));
    }

    pub(super) fn key_told(&self, there: Result<bool, String>) {
        let words = there.as_ref().err().map(|why| self.plugin_words(why)).unwrap_or_default();
        if let Some(window) = self.options.borrow().as_ref() {
            let page = window.global::<Extensions>();
            page.set_busy(false);
            page.set_has_key(there.unwrap_or(false));
            page.set_problem(words);
        }
    }

    pub(super) fn switch_plugin(self: &Rc<App>, id: &str, on: bool) {
        let now = {
            let settings = &mut self.st.borrow_mut().settings;
            let own = plugins::is_usual(id);
            let (into, out) = (&mut settings.plugins_on, &mut settings.plugins_off);
            into.retain(|other| other != id);
            out.retain(|other| other != id);
            // (Ours are on by themselves, all others are off.)
            match (on, own) {
                (true, false) => into.push(id.into()),
                (false, true) => out.push(id.into()),
                _ => {}
            }
            switched(settings)
        };
        plugins::use_these(&self.data, now);
        self.save();
        if id == ENCRYPTED {
            self.sealed_changed();
        }
        if !on {
            self.ollama_plugin_off(id);
        }
        self.show_view_buttons();
        self.open_extensions();
        self.open_ollama();
        if self.ui().get_describe_open() && !self.ui().get_describe_state().running {
            self.look_for_models();
        }
    }

    pub(super) fn connect_extensions(self: &Rc<App>, window: &SettingsWindow) {
        let page = window.global::<Extensions>();
        let weak = Rc::downgrade(self);
        page.on_switched(move |id, on| {
            let Some(app) = weak.upgrade() else { return };
            // (Also told when the page is only filled anew.)
            let now = is_wanted(&app.st.borrow().settings, &id);
            if now != on {
                app.switch_plugin(&id, on);
            }
        });
        let weak = Rc::downgrade(self);
        page.on_open_folder(move || {
            if let Some(app) = weak.upgrade() {
                let folder = plugins::own_folder(&app.data);
                let _ = std::fs::create_dir_all(&folder);
                app.started(start::open(&folder), "");
            }
        });
        let weak = Rc::downgrade(self);
        let keep = move |service: SharedString, key: String| {
            let Some(app) = weak.upgrade() else { return };
            app.st.borrow_mut().settings.describe_cloud_server = service.trim().to_string();
            app.save();
            app.ask_for_key(Some(key).filter(|key| key != "\0"));
        };
        let same = keep.clone();
        // (Nothing typed: only the service is another one.)
        page.on_keep(move |service, key| {
            let key = key.trim();
            same(service, if key.is_empty() { "\0".into() } else { key.to_string() });
        });
        page.on_remove_key(move |service| keep(service, String::new()));
    }
}
