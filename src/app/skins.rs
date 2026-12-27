// The chosen skin on all windows, and the "Appearance" page of the settings. What a skin is: src/skin.rs, the same file
// as in ExoImageViewer, whose docs/skins.md describes the format.

use super::{language, model, App, Look, SettingsWindow, SkinColors, SkinRow};
use crate::skin::{self, Colors, Problem, Rgb, Skin};
use slint::{Color, ComponentHandle, Global};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub struct State {
    /// Chosen in the settings, which are still open.
    tried: RefCell<Option<String>>,
    /// The names of the skins in the list, "" = without.
    list: RefCell<Vec<String>>,
}

/// About the usual colours, light and dark, for the small pictures in the list: window, text, field, button, accent,
/// border, canvas.
const USUAL: [[u32; 7]; 2] = [
    [0xe6e9ee, 0x1e2229, 0xfafbfc, 0xffffff, 0x456da7, 0xdadfe7, 0x0b0c0e],
    [0x14161b, 0xe6e8ec, 0x1a1c22, 0x1e2128, 0x6aa6ff, 0x30343f, 0x0b0c0e],
];

/// The user's own ones first, then those that came with the program (for the AppImage: beside its file and in it).
fn folders(data: &Path) -> Vec<PathBuf> {
    let running = std::env::current_exe().ok();
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let beside =
        [image, running.clone()].into_iter().flatten().filter_map(|f| Some(f.parent()?.join("skins")));
    let mut folders = vec![data.join("skins")];
    folders.extend(beside);
    if cfg!(target_os = "macos") {
        let contents = running.as_deref().and_then(Path::parent).and_then(Path::parent);
        folders.extend(contents.map(|contents| contents.join("Resources").join("skins")));
    }
    folders
}

fn color(rgb: Rgb) -> Color {
    let [r, g, b] = rgb.0;
    Color::from_rgb_u8(r, g, b)
}

/// Between the text and what is below it, as faint as it can still be read.
fn faint(text: Rgb, below: Rgb) -> Rgb {
    let parts = [0.4, 0.3, 0.2, 0.1];
    parts.into_iter().map(|part| text.mix(below, part)).find(|c| c.contrast(below) >= 4.5).unwrap_or(text)
}

/// The colours of the skin, and those between them that the windows need.
fn for_slint(colors: &Colors) -> SkinColors {
    // (The usual colour of Slint is transparent: as without a skin.)
    let shown = |rgb: Option<Rgb>| rgb.map(color).unwrap_or_default();
    // On the canvas everything has to be read, whatever the skin says about the rest.
    let ink = colors.canvas.map(|c| colors.text.filter(|text| text.contrast(c) >= 4.5).unwrap_or(c.ink()));
    let on_canvas = colors.canvas.zip(ink);
    let mixed = |part: f32| on_canvas.map(|(canvas, ink)| canvas.mix(ink, part));
    let bright = on_canvas.map(|(c, ink)| colors.accent.filter(|a| a.contrast(c) >= 3.0).unwrap_or(ink));
    // Panels that nobody would see without a line around them.
    let flat =
        colors.button.zip(colors.window).is_some_and(|(button, window)| button.contrast(window) < 1.05);
    SkinColors {
        back: shown(colors.window),
        panel: shown(colors.button),
        view: shown(colors.field),
        text: shown(colors.text),
        quiet: shown(colors.text.zip(colors.window).map(|(text, window)| faint(text, window))),
        line: shown(colors.border),
        hover: shown(colors.button.zip(colors.text).map(|(button, text)| button.mix(text, 0.1))),
        accent: shown(colors.accent),
        on_accent: shown(colors.accent.map(Rgb::ink)),
        canvas: shown(colors.canvas),
        canvas_panel: shown(mixed(0.05)),
        canvas_line: shown(mixed(0.2)),
        canvas_text: shown(ink),
        canvas_quiet: shown(on_canvas.map(|(canvas, ink)| faint(ink, canvas))),
        canvas_accent: shown(bright),
        edge: shown(colors.border.filter(|_| flat)),
    }
}

fn always(skin: Option<&Skin>) -> i32 {
    skin.and_then(Skin::always_dark).map_or(0, |dark| 1 + i32::from(dark))
}

fn dress<W>(window: &W, skin: Option<&Skin>)
where
    W: ComponentHandle,
    for<'a> Look<'a>: Global<'a, W>,
{
    let colors = |dark: bool| for_slint(&skin.map(|skin| skin.colors(dark)).unwrap_or_default());
    let look = window.global::<Look>();
    look.set_skin_light(colors(false));
    look.set_skin_dark(colors(true));
    look.set_always(always(skin));
}

fn row(name: &str, colors: &Colors, dark: bool) -> SkinRow {
    let usual = USUAL[usize::from(dark)].map(Rgb::from_u32);
    let or = |given: Option<Rgb>, place: usize| color(given.unwrap_or(usual[place]));
    SkinRow {
        name: name.into(),
        window: or(colors.window, 0),
        text: or(colors.text, 1),
        field: or(colors.field, 2),
        button: or(colors.button, 3),
        accent: or(colors.accent, 4),
        border: or(colors.border, 5),
        canvas: or(colors.canvas, 6),
    }
}

impl App {
    fn chosen_skin(&self) -> String {
        self.skins.tried.borrow().clone().unwrap_or_else(|| self.st.borrow().settings.skin.clone())
    }

    /// The skin on all windows. (One that is no longer there: as without.)
    pub(super) fn show_skin(&self) {
        let skin = skin::open(&folders(&self.data), &self.chosen_skin());
        dress(&self.ui(), skin.as_ref());
        if let Some(window) = self.options.borrow().as_ref() {
            window.global::<Look>().set_choice(self.st.borrow().settings.colours);
            dress(window, skin.as_ref());
            window.invoke_colours();
        }
    }

    pub(super) fn connect_skins(self: &Rc<App>, window: &SettingsWindow) {
        let weak = Rc::downgrade(self);
        window.on_open_skin_folder(move || {
            if let Some(app) = weak.upgrade() {
                let folder = app.data.join("skins");
                match std::fs::create_dir_all(&folder) {
                    Ok(()) => app.started(crate::start::open(&folder), ""),
                    Err(error) => app.toast(format!("{}: {error}", folder.display()), false),
                }
            }
        });
        let weak = Rc::downgrade(self);
        window.on_skin_chosen(move |index| {
            if let Some(app) = weak.upgrade() {
                let id = app.skins.list.borrow().get(index.max(0) as usize).cloned();
                if id.is_some() {
                    *app.skins.tried.borrow_mut() = id;
                    app.show_skin();
                    app.mark_skin();
                }
            }
        });
        let weak = Rc::downgrade(self);
        window.on_look_for_skins(move || {
            if let Some(app) = weak.upgrade() {
                // (The files of the shown one may be others now, too.)
                app.show_skin();
                app.list_skins();
            }
        });
        let weak = Rc::downgrade(self);
        window.window().on_close_requested(move || {
            if let Some(app) = weak.upgrade() {
                app.leave_skins(false);
            }
            slint::CloseRequestResponse::HideWindow
        });
    }

    /// The end of the settings. `keep`: with "OK".
    pub(super) fn leave_skins(&self, keep: bool) {
        let tried = self.skins.tried.take();
        if let Some(tried) = tried.filter(|_| keep) {
            self.st.borrow_mut().settings.skin = tried;
        }
        self.show_skin();
    }

    pub(super) fn list_skins(&self) {
        let options = self.options.borrow();
        let Some(window) = options.as_ref() else { return };
        let dark = self.ui().global::<Look>().get_dark();
        let language = language(self.st.borrow().settings.language.as_deref());
        let without = {
            let choice = self.st.borrow().settings.colours;
            // (The skin that is on may be always light.)
            if choice == 0 {
                dark
            } else {
                choice == 2
            }
        };
        let mut rows = vec![row(&window.invoke_without_skin(), &Colors::default(), without)];
        let (mut ids, mut problems) = (vec![String::new()], vec![]);
        for found in skin::find(&folders(&self.data)) {
            match found.skin {
                Ok(skin) => {
                    let dark = skin.always_dark().unwrap_or(without);
                    rows.push(row(skin.name(&language), &skin.colors(dark), dark));
                    ids.push(found.id);
                }
                Err(problem) => {
                    let (too_new, why) = match problem {
                        Problem::TooNew => (true, String::new()),
                        Problem::Wrong(why) => (false, why),
                    };
                    problems.push(window.invoke_skin_problem(found.id.into(), too_new, why.into()));
                }
            }
        }
        window.set_skins(model(rows));
        window.set_skin_problems(model(problems));
        window.set_skin_folder(super::text_of(&self.data.join("skins")));
        *self.skins.list.borrow_mut() = ids;
        drop(options);
        self.mark_skin();
    }

    fn mark_skin(&self) {
        let id = self.chosen_skin();
        let index = self.skins.list.borrow().iter().position(|other| *other == id).unwrap_or(0);
        if let Some(window) = self.options.borrow().as_ref() {
            window.set_skin_index(index as i32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skins that come with the program: all can be read, and so can the texts on them.
    #[test]
    fn our_own_skins_are_right() {
        let found = skin::find(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("skins")]);
        assert_eq!(found.len(), 3);
        for found in found {
            let skin = found.skin.unwrap_or_else(|problem| panic!("{}: {problem:?}", found.id));
            assert!(skin.name("hu") != skin.name("en") && skin.name("de") != skin.name("en"), "{}", found.id);
            for dark in [false, true] {
                let c = skin.colors(dark);
                let (text, window) = (c.text.unwrap(), c.window.unwrap());
                for below in [c.window, c.field, c.button, c.canvas] {
                    assert!(text.contrast(below.unwrap()) >= 7.0, "{}: {below:?}", found.id);
                }
                assert_eq!(for_slint(&c).edge.alpha() > 0, found.id == "high-contrast");
                assert!(faint(text, window).contrast(window) >= 4.5);
                assert_eq!(for_slint(&c).canvas_text, color(text));
            }
        }
        // Only a canvas: what stands on it can be read.
        let light = Colors { canvas: Some(Rgb([250; 3])), ..Colors::default() };
        let shown = for_slint(&light);
        assert_eq!((shown.canvas_text, shown.back), (color(Rgb([0; 3])), Color::default()));
    }
}
