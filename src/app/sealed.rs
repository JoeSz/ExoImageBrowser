// Encrypted pictures: the question for the password, and forgetting it. What opens them: src/sealed.rs.

use super::work::{self, For, News};
use super::{App, Tr};
use crate::dirs::name_of;
use crate::index::keeper::Order;
use crate::plugins::{self, ENCRYPTED};
use crate::sealed::{self, Refused};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn typed(text: &str) -> PathBuf {
    let text = text.trim();
    match (text.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(text),
    }
}

impl App {
    pub(super) fn ask_password(&self, path: &Path) {
        let ui = self.ui();
        if !plugins::is_on(ENCRYPTED) {
            return self.toast(ui.global::<Tr>().invoke_encrypted_off(), false);
        }
        self.st.borrow_mut().password_for = Some(path.to_path_buf());
        ui.set_password_name(name_of(path).into());
        ui.set_password("".into());
        ui.set_password_problem("".into());
        ui.set_password_busy(false);
        ui.set_password_open(true);
    }

    pub(super) fn close_password(&self) {
        self.st.borrow_mut().password_for = None;
        let ui = self.ui();
        ui.set_password("".into());
        ui.set_password_open(false);
        ui.invoke_focus_keys();
    }

    pub(super) fn password_typed(&self) {
        let ui = self.ui();
        let Some(path) = self.st.borrow().password_for.clone() else { return };
        let (password, key_file) = (ui.get_password().to_string(), typed(&ui.get_password_key_file()));
        if ui.get_password_busy() || (password.is_empty() && key_file.as_os_str().is_empty()) {
            return;
        }
        ui.set_password_busy(true);
        ui.set_password_problem("".into());
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let went = sealed::try_password(&path, &password, &key_file);
            tell.tell(News::Password(path, went));
        });
    }

    pub(super) fn password_browse(&self) {
        let start = self.st.borrow().folder.clone();
        work::choose(For::KeyFile, start, self.tell.clone());
    }

    pub(super) fn password_tried(self: &Rc<App>, path: &Path, went: Result<(), Refused>) {
        let ui = self.ui();
        // (The question may have been closed meanwhile, or be about another picture.)
        let asked = self.st.borrow().password_for.as_deref() == Some(path);
        if went.is_ok() {
            if asked {
                self.close_password();
            }
            return self.sealed_changed();
        }
        if asked {
            let tr = ui.global::<Tr>();
            ui.set_password_busy(false);
            ui.set_password_problem(match went {
                Err(Refused::Failed(why)) => tr.invoke_not_opened(self.plugin_words(&why)),
                _ => tr.invoke_wrong_password(),
            });
        }
    }

    /// The passwords, and every picture that was opened with them.
    pub(super) fn forget_passwords(self: &Rc<App>) {
        sealed::forget();
        self.ui().set_password_key_file("".into());
        if self.is_comparing() && self.st.borrow().compare.has_sealed() {
            self.close_compare();
        }
        self.sealed_changed();
        self.toast(self.ui().global::<Tr>().invoke_passwords_forgotten(), false);
    }

    /// Other pictures can be seen now than before.
    pub(super) fn sealed_changed(self: &Rc<App>) {
        self.ui().set_has_passwords(sealed::has_passwords());
        for loader in &self.loaders {
            loader.again(sealed::is_sealed);
        }
        self.st.borrow_mut().preview.forget(sealed::is_sealed);
        self.in_both(|app| {
            app.st.borrow_mut().grid.forget(sealed::is_sealed);
            app.show();
        });
        if self.is_sorting() {
            self.show_sorting();
        }
        self.preview_follows();
        // They can be searched for, too (or not any more), and stand in the calendar and on the map.
        let _ = self.orders.send(Order::Passwords);
        self.read_shots();
        // The sidebar, too.
        let about = self.st.borrow_mut().about.take();
        self.ask_about(about);
    }

    pub(super) fn current_is_locked(&self) -> bool {
        let st = self.st.borrow();
        let file = st.grid.pick.focus().and_then(|i| st.grid.files.get(i));
        file.is_some_and(|file| sealed::is_locked(&file.path))
    }

    /// For what looks into the pictures or writes into them: the selected ones. If one of them is still locked, nothing happens (none) but
    /// the question for its password.
    pub(super) fn open_targets(&self) -> Vec<PathBuf> {
        self.asked_first(self.targets())
    }

    /// The same for these.
    pub(super) fn asked_first(&self, files: Vec<PathBuf>) -> Vec<PathBuf> {
        match files.iter().find(|file| sealed::is_locked(file)) {
            Some(locked) => {
                self.ask_password(locked);
                vec![]
            }
            None => files,
        }
    }

    /// For other programs, which cannot read encrypted pictures: the selected ones without those. If there are only such, it is said.
    pub(super) fn plain_targets(&self) -> Vec<PathBuf> {
        let mut files = self.targets();
        let some = !files.is_empty();
        files.retain(|file| !sealed::is_sealed(file));
        if some && files.is_empty() {
            self.toast(self.ui().global::<Tr>().invoke_encrypted_stays(), false);
        }
        files
    }
}
