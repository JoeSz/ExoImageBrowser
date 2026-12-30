// The chosen skin on all windows, and the "Appearance" page of the settings. What a skin is: src/skin.rs, the same file
// as in ExoImageViewer, whose docs/skins.md describes the format.

use super::{language, model, App, Icons, Look, OwnColour, SettingsWindow, SkinColors, SkinRow};
use crate::skin::{self, Colors, Problem, Rgb, Skin};
use crate::system_colours;
use slint::{Color, ComponentHandle, Global, Image, Model};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The look of the system in the settings and in the list. (No folder can have this name on Windows, and nobody gives it one.)
const SYSTEM: &str = "*system";

/// The icons of the pages of the settings that a skin may bring, by the numbers of the pages.
const PAGES: [&str; 11] = [
    "page-general",
    "page-view",
    "page-index",
    "page-alike",
    "page-programs",
    "page-look",
    "page-models",
    "page-plugins",
    "page-favourites",
    "page-cloud",
    "page-map",
];

/// What the windows wear.
enum Dress {
    /// Our own look.
    Usual,
    System([Colors; 2]),
    Skin(Skin),
}

impl Dress {
    fn colors(&self, dark: bool) -> Colors {
        match self {
            Dress::Usual => Colors::default(),
            Dress::System(both) => both[usize::from(dark)].clone(),
            Dress::Skin(skin) => skin.colors(dark),
        }
    }

    fn icons(&self, dark: bool) -> Vec<Image> {
        match self {
            Dress::Skin(skin) => icons(skin, &ICONS, dark),
            _ => vec![],
        }
    }

    /// 1 always light, 2 always dark.
    fn always(&self) -> i32 {
        match self {
            Dress::Skin(skin) => skin.always_dark().map_or(0, |dark| 1 + i32::from(dark)),
            _ => 0,
        }
    }
}

#[derive(Default)]
pub struct State {
    /// The names of the skins in the list, "" = without.
    list: RefCell<Vec<String>>,
}

/// The name of the usual look and of that of the system among the colours of the user's own.
fn colours_of(id: &str) -> &str {
    match id {
        "" => "papirus",
        SYSTEM => "system",
        id => id,
    }
}

/// The names of the colours in a skin.toml, in the order of the settings.
const COLOURS: [&str; 7] = ["window", "text", "field", "button", "accent", "border", "canvas"];

fn by_name<'a>(colors: &'a mut Colors, name: &str) -> Option<&'a mut Option<Rgb>> {
    Some(match name {
        "window" => &mut colors.window,
        "text" => &mut colors.text,
        "field" => &mut colors.field,
        "button" => &mut colors.button,
        "accent" => &mut colors.accent,
        "border" => &mut colors.border,
        "canvas" => &mut colors.canvas,
        _ => return None,
    })
}

/// "#c58be6", also without the sign, and short ("#c8e").
fn parsed(text: &str) -> Option<Rgb> {
    let digits = text.trim().trim_start_matches('#');
    let long: String = match digits.len() {
        3 if digits.is_ascii() => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    u32::from_str_radix(&long, 16).ok().map(Rgb::from_u32)
}

/// About the usual colours, light and dark, for the small pictures in the list: window, text, field, button, accent,
/// border, canvas.
const USUAL: [[u32; 7]; 2] = [
    [0xe6e9ee, 0x1e2229, 0xfafbfc, 0xffffff, 0x456da7, 0xdadfe7, 0x0b0c0e],
    [0x14161b, 0xe6e8ec, 0x1a1c22, 0x1e2128, 0x6aa6ff, 0x30343f, 0x0b0c0e],
];

/// The names of the icons that a skin can bring, in the order of `Icons` in ui/theme.slint. They are the same in all three
/// programs (docs/skins.md of the viewer).
const ICONS: [&str; 32] = [
    "folder-tree",
    "go-previous",
    "go-next",
    "go-up",
    "edit-find",
    "window-close",
    "folder-subfolders",
    "marked",
    "view-sort",
    "view-columns",
    "view-rows",
    "view-grid",
    "view-list",
    "theme-light",
    "theme-dark",
    "view-more",
    "sidebar",
    "quick-sort",
    "view-panes",
    "similar-pictures",
    "journal",
    "settings",
    "pencil",
    "rating",
    "rating-empty",
    "folder-home",
    "drive",
    "folder",
    "folder-new",
    "edit-delete",
    "calendar",
    "map",
];

/// What the icon sets of Linux call them, where that is another name; the first one that is there is taken.
const ALSO: [(&str, &[&str]); 27] = [
    ("folder-tree", &["view-list-tree", "view-sidetree"]),
    ("edit-find", &["system-search", "search"]),
    ("window-close", &["dialog-close", "gtk-close"]),
    ("folder-subfolders", &["view-list-tree", "folder-open"]),
    ("marked", &["emblem-favorite", "bookmark-new", "bookmarks"]),
    ("view-sort", &["view-sort-ascending", "view-sort-descending"]),
    ("view-columns", &["view-column", "view-dual", "view-split-left-right"]),
    ("view-rows", &["view-list-compact", "view-split-top-bottom"]),
    ("view-grid", &["view-list-icons", "view-app-grid"]),
    ("view-list", &["view-list-details", "view-list-text"]),
    ("theme-light", &["weather-clear"]),
    ("theme-dark", &["weather-clear-night"]),
    ("view-more", &["overflow-menu", "view-more-horizontal", "open-menu"]),
    ("sidebar", &["sidebar-show-right", "view-right-pane"]),
    ("quick-sort", &["view-task", "mail-move", "document-send"]),
    ("view-panes", &["view-split-left-right", "view-dual"]),
    ("similar-pictures", &["edit-copy", "edit-duplicate"]),
    ("journal", &["view-history", "document-open-recent"]),
    ("settings", &["settings-configure", "configure", "preferences-system"]),
    ("pencil", &["edit-rename"]),
    ("rating", &["starred", "emblem-favorite", "rating-full"]),
    ("rating-empty", &["non-starred", "rating-unrated"]),
    ("folder-home", &["user-home", "go-home"]),
    ("drive", &["drive-harddisk"]),
    ("folder-new", &["folder-add"]),
    ("calendar", &["view-calendar", "office-calendar", "x-office-calendar"]),
    ("map", &["applications-maps", "mark-location", "map-globe"]),
];

/// For the small picture of a skin in the list.
const SAMPLES: [&str; 3] = ["folder", "similar-pictures", "settings"];

/// The user's own ones first, then those that came with the program (for the AppImage: beside its file and in it).
fn folders(data: &Path) -> Vec<PathBuf> {
    let (program, running) = (crate::integrate::program_file(), crate::integrate::running_file());
    let mut folders = vec![data.join("skins")];
    folders.extend(program.parent().map(|folder| folder.join("skins")));
    if running != program {
        folders.extend(running.parent().map(|folder| folder.join("skins")));
    }
    if cfg!(target_os = "macos") {
        let contents = running.parent().and_then(Path::parent);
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

/// The accent as the colour of a text: it goes towards the colour of the texts until it can be read on all of these.
fn readable(accent: Rgb, ink: Rgb, below: &[Rgb]) -> Rgb {
    let mut steps = (0..=10).map(|step| accent.mix(ink, step as f32 / 10.0));
    steps.find(|color| below.iter().all(|other| color.contrast(*other) >= 4.5)).unwrap_or(ink)
}

/// The colour of our own texts, also for icons that have only one colour.
fn ink_of(colors: &Colors, dark: bool) -> Rgb {
    colors.text.unwrap_or(Rgb::from_u32(USUAL[usize::from(dark)][1]))
}

/// An empty image where the skin has none that can be used.
fn icons(skin: &Skin, names: &[&str], dark: bool) -> Vec<Image> {
    let ink = ink_of(&skin.colors(dark), dark);
    let load = |name: &&str| {
        let also = ALSO.iter().find(|(own, _)| own == name).map_or(&[] as &[&str], |(_, also)| also);
        let all: Vec<&str> = std::iter::once(*name).chain(also.iter().copied()).collect();
        let image = Image::load_from_svg_data(&skin.icon(&all, ink)?);
        if image.is_err() {
            eprintln!("exoimagebrowser: the icon {name} of the skin is damaged");
        }
        image.ok()
    };
    names.iter().map(|name| load(name).unwrap_or_default()).collect()
}

/// Only with its own name: other sets have no such icon. (In the colour of the text, like ours.)
fn page_icon(skin: &Skin, name: &str, dark: bool) -> Image {
    let ink = ink_of(&skin.colors(dark), dark);
    skin.icon(&[name], ink).and_then(|data| Image::load_from_svg_data(&data).ok()).unwrap_or_default()
}

/// The colours of the skin, and those between them that the windows need.
fn for_slint(colors: &Colors) -> SkinColors {
    // (The usual colour of Slint is transparent: as without a skin.)
    let shown = |rgb: Option<Rgb>| rgb.map(color).unwrap_or_default();
    // On the canvas everything has to be read, whatever the skin says about the rest.
    let ink = colors.canvas.map(|c| colors.text.filter(|text| text.contrast(c) >= 4.5).unwrap_or(c.ink()));
    let on_canvas = colors.canvas.zip(ink);
    let mixed = |part: f32| on_canvas.map(|(canvas, ink)| canvas.mix(ink, part));
    let bright = on_canvas.map(|(c, ink)| colors.accent.map_or(ink, |accent| readable(accent, ink, &[c])));
    // On the window, on the panels, and on what is chosen there (`Look.chosen`).
    let accent_ink = colors.accent.zip(colors.text).map(|(accent, text)| {
        let chosen = colors.button.map(|button| button.mix(accent, 0.18));
        let below: Vec<Rgb> = [colors.window, colors.button, chosen].into_iter().flatten().collect();
        readable(accent, text, &below)
    });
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
        accent_ink: shown(accent_ink.or(colors.accent)),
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

fn dress<W>(window: &W, always: i32, [light, dark]: &[Colors; 2])
where
    W: ComponentHandle,
    for<'a> Look<'a>: Global<'a, W>,
{
    let look = window.global::<Look>();
    look.set_skin_light(for_slint(light));
    look.set_skin_dark(for_slint(dark));
    look.set_always(always);
}

fn row(name: &str, colors: &Colors, dark: bool, icons: Vec<Image>) -> SkinRow {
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
        icons: model(icons),
    }
}

impl App {
    fn chosen_skin(&self) -> String {
        self.st.borrow().settings.skin.clone()
    }

    fn chosen_dress(&self) -> Dress {
        match self.chosen_skin().as_str() {
            SYSTEM => Dress::System(system_colours::colours()),
            id => skin::open(&folders(&self.data), id).map_or(Dress::Usual, Dress::Skin),
        }
    }

    /// The colours of the user's own for the chosen skin.
    fn own_colours(&self, dark: bool) -> BTreeMap<String, Rgb> {
        let settings = &self.st.borrow().settings;
        let of_skin = settings.own_colors.get(colours_of(&settings.skin));
        let own = of_skin.and_then(|both| both.get(if dark { "dark" } else { "light" }));
        own.into_iter().flatten().filter_map(|(name, text)| Some((name.clone(), parsed(text)?))).collect()
    }

    /// Light and dark, with those of the user's own.
    fn colours(&self, dress: &Dress) -> [Colors; 2] {
        [false, true].map(|dark| {
            let mut colors = dress.colors(dark);
            let own = self.own_colours(dark);
            if !own.is_empty() {
                // (What the skin leaves out is as usual; but now it has to be said, because others are mixed from it.)
                for (name, usual) in COLOURS.iter().zip(USUAL[usize::from(dark)]) {
                    let place = by_name(&mut colors, name).expect("one of the list");
                    let usual = Rgb::from_u32(usual);
                    *place = own.get(*name).copied().or(*place).or(Some(usual));
                }
            }
            colors
        })
    }

    /// The skin on all windows. (One that is no longer there: as without.)
    pub(super) fn show_skin(&self) {
        let chosen = self.chosen_dress();
        let (always, colours) = (chosen.always(), self.colours(&chosen));
        let ui = self.ui();
        dress(&ui, always, &colours);
        // (Both: those with only one colour are not the same in light and dark.)
        ui.global::<Icons>().set_skin_light(model(chosen.icons(false)));
        ui.global::<Icons>().set_skin_dark(model(chosen.icons(true)));
        if let Some(window) = self.options.borrow().as_ref() {
            window.global::<Look>().set_choice(self.st.borrow().settings.colours);
            dress(window, always, &colours);
            window.invoke_colours();
            let dark = window.global::<Look>().get_dark();
            window.set_skin_pages(model(match &chosen {
                Dress::Skin(skin) => PAGES.map(|name| page_icon(skin, name, dark)).to_vec(),
                _ => vec![Image::default(); PAGES.len()],
            }));
        }
    }

    /// The colours of the chosen skin, one by one, as they are now.
    fn show_own_colours(&self) {
        let options = self.options.borrow();
        let Some(window) = options.as_ref() else { return };
        let dark = window.global::<Look>().get_dark();
        let mut colors = self.colours(&self.chosen_dress())[usize::from(dark)].clone();
        let own = self.own_colours(dark);
        let rows = COLOURS.iter().zip(USUAL[usize::from(dark)]).map(|(name, usual)| {
            let usual = Rgb::from_u32(usual);
            let shown = by_name(&mut colors, name).and_then(|place| *place).unwrap_or(usual);
            OwnColour {
                id: (*name).into(),
                shown: color(shown),
                text: format!("#{:06x}", shown.to_u32()).into(),
                own: own.contains_key(*name),
            }
        });
        window.set_own_colours(model(rows.collect()));
        window.set_has_own_colours(!own.is_empty());
    }

    /// `text`: the new colour; empty: that of the skin again. What is no colour changes nothing.
    fn set_own_colour(&self, name: &str, text: &str) {
        let Some(dark) = self.options.borrow().as_ref().map(|window| window.global::<Look>().get_dark())
        else {
            return;
        };
        let given = parsed(text);
        if COLOURS.contains(&name) && (given.is_some() || text.trim().is_empty()) {
            let settings = &mut self.st.borrow_mut().settings;
            let skin = colours_of(&settings.skin).to_string();
            let both = settings.own_colors.entry(skin).or_default();
            let colours = both.entry(if dark { "dark" } else { "light" }.to_string()).or_default();
            match given {
                Some(rgb) => colours.insert(name.to_string(), format!("#{:06x}", rgb.to_u32())),
                None => colours.remove(name),
            };
            both.retain(|_, colours| !colours.is_empty());
            settings.own_colors.retain(|_, both| !both.is_empty());
        }
        self.colours_changed();
    }

    fn colours_changed(&self) {
        self.save();
        self.show_skin();
        self.list_skins();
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
                if let Some(id) = id {
                    app.st.borrow_mut().settings.skin = id;
                    app.save();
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
        window.on_colour_set(move |name, text| {
            if let Some(app) = weak.upgrade() {
                app.set_own_colour(&name, &text);
            }
        });
        let weak = Rc::downgrade(self);
        window.on_colours_back(move || {
            let Some(app) = weak.upgrade() else { return };
            {
                let settings = &mut app.st.borrow_mut().settings;
                let skin = colours_of(&settings.skin).to_string();
                settings.own_colors.remove(&skin);
            }
            app.colours_changed();
        });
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
        // (Also for a skin that has only colours.)
        let own: Vec<Image> = self.ui().global::<Icons>().get_samples().iter().collect();
        let usual = window.invoke_without_skin();
        let mut rows = vec![row(&usual, &Colors::default(), without, own.clone())];
        let system = &system_colours::colours()[usize::from(without)];
        rows.push(row(&window.invoke_system_look(), system, without, own.clone()));
        let (mut ids, mut problems) = (vec![String::new(), SYSTEM.to_string()], vec![]);
        for found in skin::find(&folders(&self.data)) {
            match found.skin {
                Ok(skin) => {
                    let dark = skin.always_dark().unwrap_or(without);
                    let mut samples = icons(&skin, &SAMPLES, dark);
                    samples.retain(|image| image.size().width > 0);
                    if samples.is_empty() {
                        samples.clone_from(&own);
                    }
                    rows.push(row(skin.name(&language), &skin.colors(dark), dark, samples));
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
        self.show_own_colours();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skins that come with the program: all can be read, and so can the texts on them.
    #[test]
    fn our_own_skins_are_right() {
        let found = skin::find(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("skins")]);
        assert_eq!(found.len(), 16);
        for found in found {
            let skin = found.skin.unwrap_or_else(|problem| panic!("{}: {problem:?}", found.id));
            // (The icon sets keep the names they have.)
            if ["midnight", "paper", "high-contrast", "line-icons"].contains(&found.id.as_str()) {
                assert!(
                    skin.name("hu") != skin.name("en") && skin.name("de") != skin.name("en"),
                    "{}",
                    found.id
                );
            }
            let own_colours = skin.colors(false).window.or(skin.colors(true).window).is_some();
            for dark in [false, true].into_iter().filter(|_| own_colours) {
                let c = skin.colors(dark);
                let (text, window, button) = (c.text.unwrap(), c.window.unwrap(), c.button.unwrap());
                for below in [c.window, c.field, c.button, c.canvas] {
                    assert!(text.contrast(below.unwrap()) >= 7.0, "{}: {below:?}", found.id);
                }
                assert!(faint(text, window).contrast(window) >= 4.5);
                let shown = for_slint(&c);
                let ink = Rgb([shown.accent_ink.red(), shown.accent_ink.green(), shown.accent_ink.blue()]);
                assert!(ink.contrast(window) >= 4.5 && ink.contrast(button) >= 4.5, "{}: {ink:?}", found.id);
                assert_eq!(shown.canvas_text, color(text));
                assert!(shown.edge.alpha() > 0 || found.id != "high-contrast");
            }
            // All icons or none, and the licence with them.
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skins").join(&found.id);
            if folder.join("icons").is_dir() {
                assert!(folder.join("LICENSE.txt").is_file(), "{}", found.id);
                let all = icons(&skin, &ICONS, true);
                let missing = all.iter().zip(ICONS).find(|(icon, _)| icon.size().width == 0);
                assert!(missing.is_none(), "{}: {}", found.id, missing.unwrap().1);
            }
        }
        // Only a canvas: what stands on it can be read.
        let light = Colors { canvas: Some(Rgb([250; 3])), ..Colors::default() };
        let shown = for_slint(&light);
        assert_eq!((shown.canvas_text, shown.back), (color(Rgb([0; 3])), Color::default()));
    }

    #[test]
    fn colours_as_text() {
        assert_eq!([parsed("#c58be6"), parsed(" C58BE6 ")], [Some(Rgb([0xc5, 0x8b, 0xe6])); 2]);
        assert_eq!(parsed("#c8e"), Some(Rgb([0xcc, 0x88, 0xee])));
        assert_eq!([parsed(""), parsed("red"), parsed("#12345"), parsed("éő")], [None; 4]);
    }

    /// The number of an icon in ui/theme.slint is its place in the list here.
    #[test]
    fn the_two_lists_of_icons_agree() {
        let ui = include_str!("../../ui/theme.slint");
        for (place, name) in ICONS.iter().enumerate() {
            assert!(ui.contains(&format!("<Symbol> {name}: root.pick({place}, ")), "{place} {name}");
        }
        assert_eq!(ui.matches("root.pick(").count(), ICONS.len());
        assert!(
            ALSO.iter().all(|(own, _)| ICONS.contains(own))
                && SAMPLES.iter().all(|name| ICONS.contains(name))
        );
    }
}
