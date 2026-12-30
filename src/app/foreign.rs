// The extensions of others: what they can do stands in the menu of a picture, below "Extensions". The work itself is a job like copying
// (src/ops/action.rs): one after the other, it can be stopped, and new files can be undone.

use super::views::model;
use super::work::Job;
use super::{App, Tr};
use crate::dirs::name_of;
use crate::ops::{offered, Action, Outcome};
use crate::plugins;
use slint::ComponentHandle;

impl App {
    /// Those of the switched-on ones, in the language of the program.
    fn foreign(&self) -> Vec<Action> {
        let language = super::language(self.st.borrow().settings.language.as_deref());
        offered(plugins::others(), &language)
    }

    pub(super) fn show_foreign(&self) {
        let labels = self.foreign().into_iter().map(|action| action.title.into()).collect();
        self.ui().set_foreign_actions(model(labels));
    }

    pub(super) fn foreign_act(&self, index: i32) {
        let action = usize::try_from(index).ok().and_then(|index| self.foreign().into_iter().nth(index));
        let files = self.plain_targets();
        if let Some(action) = action.filter(|_| !files.is_empty()) {
            let _ = self.worker.jobs.send(Job::Action { files, action });
        }
    }

    /// The texts of all pictures in one window.
    pub(super) fn foreign_done(&self, action: &Action, outcome: &Outcome) {
        let ui = self.ui();
        let texts: Vec<String> = match &outcome.said[..] {
            [(_, text)] => vec![text.trim_end().to_string()],
            all => all.iter().map(|(path, text)| format!("{}\n{}", name_of(path), text.trim_end())).collect(),
        };
        if !texts.is_empty() {
            ui.set_said_title(action.label.as_str().into());
            ui.set_said_text(texts.join("\n\n").into());
            ui.set_said_open(true);
        }
    }

    pub(super) fn copy_said(&self) {
        let text = self.ui().get_said_text().to_string();
        if self.clipboard(|clipboard| clipboard.set_text(text)).is_some() {
            self.toast(self.ui().global::<Tr>().invoke_text_copied(), false);
        }
    }
}
