// The page "Plugins" of the settings: the plugins (src/plugins.rs). A switch acts at once, and what is switched off ends at once.

use super::work::News;
use super::{language, App, Tr};
use crate::ai::server::{self, NO_KEY, OPENAI};
use crate::plugins::{
    self, in_language, switched, CALENDAR, CLOUD_AI, ENCRYPTED, LAYERED, LOCAL_AI, MAP, OFF, OLDER,
    OLLAMA_SETUP,
};
use crate::settings::Settings;
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

/// A plugin in the settings.
#[derive(Default)]
pub struct PluginRow {
    pub id: String,
    pub name: String,
    pub about: String,
    pub version: String,
    pub on: bool,
    /// Why it cannot be used.
    pub problem: String,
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
            None if why == crate::sealed::LOCKED => tr.invoke_encrypted_locked(),
            None if why == crate::sealed::ONLY_INSIDE => tr.invoke_encrypted_inside(),
            None if why == crate::sealed::ONLY_NAME => tr.invoke_encrypted_file(),
            None => why.into(),
        }
    }

    pub(super) fn plugin_rows(&self, tr: &Tr) -> Vec<PluginRow> {
        let (switched, spoken) = {
            let settings = &self.st.borrow().settings;
            (switched(settings), language(settings.language.as_deref()))
        };
        let mut rows: Vec<PluginRow> = Vec::new();
        let found = plugins::all(&self.set("plugins"));
        // (Our own ones first, in this order; also if one is missing: a program that was taken along without its folder.)
        let ours = [LOCAL_AI, CLOUD_AI, OLLAMA_SETUP, ENCRYPTED, LAYERED, CALENDAR, MAP];
        for id in ours {
            if !found.iter().any(|found| found.id == id) {
                rows.push(PluginRow {
                    id: id.into(),
                    name: id.into(),
                    problem: tr.invoke_plugin_missing().into(),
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
                    id: found.id.clone(),
                    name: in_language(&plugin.names, &plugin.name, &spoken).to_string(),
                    about: about.unwrap_or_default().to_string(),
                    version: plugin.version.clone(),
                    on: found.is_on(&switched),
                    problem: String::new(),
                }
            }
            Err(why) => PluginRow {
                id: found.id.clone(),
                name: found.id.clone(),
                problem: if why == OLDER { tr.invoke_plugin_older().into() } else { why.clone() },
                on: found.is_on(&switched),
                ..PluginRow::default()
            },
        }));
        rows
    }

    /// Whether there is a key; `new`: it is kept from now on. (The store of the system may let us wait.)
    pub(super) fn ask_for_key(&self, new: Option<String>) {
        if !plugins::is_on(CLOUD_AI) {
            return;
        }
        let service = service(&self.st.borrow().settings);
        let Some(options) = self.options() else { return };
        {
            let mut facts = options.facts.borrow_mut();
            (facts.busy, facts.problem) = (new.is_some(), String::new());
        }
        self.show_settings();
        let tell = self.tell.clone();
        std::thread::spawn(move || tell.tell(News::Key(server::key(&service, new.as_deref()))));
    }

    pub(super) fn key_told(&self, there: Result<bool, String>) {
        let words = there.as_ref().err().map(|why| self.plugin_words(why)).unwrap_or_default();
        if let Some(options) = self.options() {
            {
                let mut facts = options.facts.borrow_mut();
                (facts.busy, facts.has_key) = (false, there.unwrap_or(false));
                facts.problem = words.into();
            }
            self.show_settings();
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
        plugins::use_these(&self.set("plugins"), now);
        self.save();
        if id == ENCRYPTED {
            self.sealed_changed();
        }
        if id == LOCAL_AI || id == CLOUD_AI {
            // The sidebar has a button for them.
            self.look_again();
        }
        if id == LAYERED {
            // They come into the folder, or leave it.
            for loader in &self.loaders {
                loader.again(crate::layers::is_layered);
            }
            self.in_both(|app| app.read_again());
            self.plan_index();
        }
        if !on {
            self.ollama_plugin_off(id);
        }
        self.show_view_buttons();
        self.ask_for_key(None);
        self.open_ollama();
        if self.ui().get_describe_open() && !self.ui().get_describe_state().running {
            self.look_for_models();
        }
    }
}
