// The chosen skin on all windows, and what the page "Appearance" of the settings shows of it. What a skin is: exocommon (src/skin.rs there); the
// format is described in docs/skins.md of ExoImageViewer.

use super::options::Options;
use super::{model, App, ExoDress, Icons, Look, SkinColors};
use crate::system_colours;
use exocommon::skin::{self, Colors, OwnColors, Rgb, Skin};
use exocommon::{words, CardSize, Colour, Looks, Plain, Sample};
use slint::{Color, ComponentHandle, Global, Image};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The look of the system in the settings and in the list. (No folder can have this name on Windows, and nobody gives it one.)
pub const SYSTEM: &str = "*system";

/// What the windows wear.
#[derive(Default)]
enum Dress {
    /// Our own look.
    #[default]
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

    /// `ink`: for icons that have only one colour.
    fn icons(&self, ink: Rgb) -> Vec<Image> {
        match self {
            Dress::Skin(skin) => icons(skin, &ICONS, ink),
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
    /// What was read last: somebody who drags a colour does not want to wait for the disk.
    dress: RefCell<Dress>,
}

/// About the usual colours, light and dark, for the small pictures in the list: window, text, field, button, accent,
/// border, canvas.
const USUAL: [[u32; 7]; 2] = [
    [0xe6e9ee, 0x1e2229, 0xfafbfc, 0xffffff, 0x456da7, 0xdadfe7, 0x0b0c0e],
    [0x14161b, 0xe6e8ec, 0x1a1c22, 0x1e2128, 0x6aa6ff, 0x30343f, 0x0b0c0e],
];

fn usual(dark: bool) -> Colors {
    let [window, text, field, button, accent, border, canvas] =
        USUAL[usize::from(dark)].map(|value| Some(Rgb::from_u32(value)));
    Colors { window, text, field, button, accent, border, canvas }
}

/// The names of the icons that a skin can bring, in the order of `Icons` in ui/theme.slint. They are the same in all three
/// programs (docs/skins.md of the viewer).
const ICONS: [&str; 33] = [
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
    "view-refresh",
];

/// What the icon sets of Linux call them, where that is another name; the first one that is there is taken.
// (None for "similar-pictures": what comes closest there is the sign for copying, and it was taken for that.)
const ALSO: [(&str, &[&str]); 26] = [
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

/// For the small picture of a skin in the list: what stands in its folders, and our own ones for a skin that has none.
const SAMPLES: [(&str, &str); 3] = [
    ("folder", include_str!("../../ui/icons/color/folder.svg")),
    ("similar-pictures", include_str!("../../ui/icons/color/similar-pictures.svg")),
    ("settings", include_str!("../../ui/icons/color/settings.svg")),
];

/// Its name here, and what others call it.
fn names_of(name: &'static str) -> Vec<&'static str> {
    let also = ALSO.iter().find(|(own, _)| *own == name).map_or(&[] as &[&str], |(_, also)| also);
    std::iter::once(name).chain(also.iter().copied()).collect()
}

/// A small picture of the program in the colours and with the icons of a skin.
fn card(sample: &Sample) -> String {
    let [window, text, _, button, accent, border, _] = usual(sample.dark).with(&sample.colors).all();
    let [window, text, button, accent, border] =
        [window, text, button, accent, border].map(|color| color.map(Rgb::text).unwrap_or_default());
    let icon = |(at, (name, ours)): (i32, &(&'static str, &str))| {
        sample.icon(&names_of(name), ours, 14, 10 + at * 18, 15)
    };
    let icons: String = (0..).zip(&SAMPLES).map(icon).collect();
    let picture = |at: i32| {
        let (x, y) = (43 + at % 3 * 25, 6 + at / 3 * 31);
        // (One of them is chosen.)
        let frame = if at == 1 {
            format!(
                r#"<rect x="{}" y="{}" width="19" height="19" rx="2" fill="none" stroke="{accent}" stroke-width="2"/>"#,
                x + 1,
                y + 1
            )
        } else {
            String::new()
        };
        format!(
            r#"<rect x="{x}" y="{y}" width="21" height="21" rx="3" fill="url(#p)"/>{frame}<rect x="{}" y="{}" width="17" height="2" fill="{text}"/>"#,
            x + 2,
            y + 24
        )
    };
    let pictures: String = (0..6).map(picture).collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 72"><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7db7e8"/><stop offset=".55" stop-color="#cfe3ee"/><stop offset=".56" stop-color="#6d9a5b"/><stop offset="1" stop-color="#4d7a43"/></linearGradient><rect x=".5" y=".5" width="119" height="71" rx="4.5" fill="{window}" stroke="{border}"/><rect x="5.5" y="5.5" width="31" height="61" rx="2.5" fill="{button}" stroke="{border}"/>{icons}{pictures}</svg>"##
    )
}

/// All that can be worn, for the settings. `own`: where the user puts his own skins.
pub fn looks(own: &Path) -> Looks {
    let mut looks = Looks::new(&folders(own), vec![]);
    looks.folder = Some(own.to_path_buf());
    // (A few of ours, for the place where the icons are chosen.)
    looks.own_icons = [
        include_str!("../../ui/icons/color/folder.svg"),
        include_str!("../../ui/icons/color/edit-find.svg"),
        include_str!("../../ui/icons/color/calendar.svg"),
        include_str!("../../ui/icons/color/settings.svg"),
    ]
    .map(String::from)
    .to_vec();
    looks.picture = Some((CardSize { width: 120, height: 72, around: true }, card));
    looks
}

/// Without a skin: our own look, and that of the system.
pub fn plain(papirus: &str, system: &str) -> Vec<Plain> {
    let own = [usual(false), usual(true)];
    vec![Plain::new("", papirus, Some(own)), Plain::new(SYSTEM, system, Some(system_colours::colours()))]
}

/// The user's own ones first, then those that came with the program (for the AppImage: beside its file and in it).
fn folders(own: &Path) -> Vec<PathBuf> {
    let (program, running) = (crate::integrate::program_file(), crate::integrate::running_file());
    let mut folders = vec![own.to_path_buf()];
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
    colors.text.or(usual(dark).text).unwrap_or(Rgb([128; 3]))
}

/// An empty image where the skin has none that can be used.
fn icons(skin: &Skin, names: &[&'static str], ink: Rgb) -> Vec<Image> {
    let load = |name: &&'static str| {
        let image = Image::load_from_svg_data(&skin.icon(&names_of(name), ink)?);
        if image.is_err() {
            eprintln!("exoimagebrowser: the icon {name} of the skin is damaged");
        }
        image.ok()
    };
    names.iter().map(|name| load(name).unwrap_or_default()).collect()
}

/// The icon of a page of the settings, if the skin brings one with this name: other sets have no such icon.
pub fn page_icon(skin: Option<&Skin>, name: &str, dark: bool) -> Option<String> {
    let skin = skin?;
    String::from_utf8(skin.icon(&[name], ink_of(&skin.colors(dark), dark))?).ok()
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

impl App {
    fn dress_named(&self, id: &str) -> Dress {
        match id {
            SYSTEM => Dress::System(system_colours::colours()),
            id => skin::open(&folders(&self.set("skins")), id).map_or(Dress::Usual, Dress::Skin),
        }
    }

    /// The colours that the user has changed in the chosen skin.
    fn own_colours(&self) -> OwnColors {
        let settings = &self.st.borrow().settings;
        settings.own_colors.get(&settings.skin).cloned().unwrap_or_default()
    }

    /// Light and dark, with those of the user's own.
    fn colours(&self) -> [Colors; 2] {
        let own = self.own_colours();
        [false, true].map(|dark| {
            let (colors, own) = (self.skins.dress.borrow().colors(dark), own.of(dark));
            // (What the skin leaves out is as usual; with own ones it has to be said, because others are mixed from it.)
            if own.is_empty() {
                colors
            } else {
                usual(dark).with(&colors).with(own)
            }
        })
    }

    /// Whether everything is dark now. (As the system has it, if nothing else is chosen.)
    pub(super) fn is_dark(&self) -> bool {
        self.ui().global::<Look>().get_dark()
    }

    /// The skin on all windows. (One that is no longer there: as without.)
    pub(super) fn show_skin(&self) {
        let (skin, icons) = {
            let settings = &self.st.borrow().settings;
            (settings.skin.clone(), settings.icons.clone())
        };
        // The icons may be those of another skin. (One that is no longer there: as if nothing was chosen.)
        let other = match icons.as_str() {
            "" => None,
            Looks::OWN => Some(Dress::Usual),
            id => Some(self.dress_named(id)).filter(|dress| matches!(dress, Dress::Skin(_))),
        };
        *self.skins.dress.borrow_mut() = self.dress_named(&skin);
        {
            let (chosen, colours) = (self.skins.dress.borrow(), self.colours());
            let from = other.as_ref().unwrap_or(&chosen);
            // (Both: those with only one colour are not the same in light and dark.)
            let [light, dark] =
                [false, true].map(|dark| from.icons(ink_of(&colours[usize::from(dark)], dark)));
            let ui = self.ui();
            ui.global::<Icons>().set_skin_light(model(light));
            ui.global::<Icons>().set_skin_dark(model(dark));
        }
        self.show_colours();
    }

    /// Only the colours: the skin is the same.
    pub(super) fn show_colours(&self) {
        let (always, colours) = (self.skins.dress.borrow().always(), self.colours());
        let choice = self.st.borrow().settings.colours;
        let ui = self.ui();
        ui.global::<Look>().set_choice(choice);
        dress(&ui, always, &colours);
        ui.invoke_show_colours();
        self.dress_common(&ui);
        if let Some(options) = self.options() {
            let window = &options.window;
            window.global::<Look>().set_choice(choice);
            dress(window, always, &colours);
            window.invoke_colours();
            self.dress_settings(&options);
        }
    }

    /// What the common package draws in the main window (menus, the short message), and the size of all letters.
    pub(super) fn dress_common(&self, ui: &super::MainWindow) {
        let (_, below) = self.common_colours();
        ui.exo_dress(&below, self.st.borrow().settings.letters);
    }

    /// The colours as they are now, and the same for what the common package draws.
    fn common_colours(&self) -> (Colors, Colors) {
        let dark = self.is_dark();
        let own = self.own_colours().of(dark).clone();
        let now = usual(dark).with(&self.colours()[usize::from(dark)]);
        let mut below = now.clone();
        if own.window.is_none() && self.skins.dress.borrow().colors(dark).window.is_none() {
            // (Without a skin the panels have the brighter colour: the page stands on it.)
            below.window = below.button;
        }
        (now, below)
    }

    /// The window of the settings, and the colours of the chosen skin that stand in it, one by one.
    pub(super) fn dress_settings(&self, options: &Options) {
        let dark = self.is_dark();
        let own = self.own_colours().of(dark).clone();
        let (now, below) = self.common_colours();
        options.exo.dress(&below);
        options.exo.letters(self.st.borrow().settings.letters);
        let own = own.all();
        let canvas = options.looks.borrow().canvas.clone().unwrap_or_default();
        options.exo.edit(|all| {
            let name =
                |part| if part == 6 { canvas.clone() } else { words::part(part, all.language).to_string() };
            let shown = now.all().into_iter().enumerate();
            // (All of them, also those that the skin leaves out.)
            all.colours = shown
                .filter_map(|(part, value)| {
                    Some(Colour { part, value: value?, own: own[part].is_some(), name: name(part) })
                })
                .collect();
            all.show("colours", true);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skins that come with the program: all can be read, and so can the texts on them.
    #[test]
    fn our_own_skins_are_right() {
        let found = skin::find(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../exocommon/skins")]);
        assert!(found.len() >= 17, "{}", found.len());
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
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../exocommon/skins").join(&found.id);
            if folder.join("icons").is_dir() {
                assert!(folder.join("LICENSE.txt").is_file(), "{}", found.id);
                let all = icons(&skin, &ICONS, Rgb([200; 3]));
                let missing = all.iter().zip(ICONS).find(|(icon, _)| icon.size().width == 0);
                assert!(missing.is_none(), "{}: {}", found.id, missing.unwrap().1);
            }
        }
        // Only a canvas: what stands on it can be read.
        let light = Colors { canvas: Some(Rgb([250; 3])), ..Colors::default() };
        let shown = for_slint(&light);
        assert_eq!((shown.canvas_text, shown.back), (color(Rgb([0; 3])), Color::default()));
    }

    /// The small picture of a skin has its colours, and our own icons if it has none.
    #[test]
    fn a_card_is_a_picture() {
        let colors = Colors { window: Some(Rgb([1, 2, 3])), ..Colors::default() };
        let svg = card(&Sample { skin: None, colors, dark: true });
        assert!(svg.contains("#010203") && svg.contains("#6aa6ff") && svg.matches("<image ").count() == 3);
        let picture = Image::load_from_svg_data(svg.as_bytes()).unwrap();
        assert_eq!((picture.size().width, picture.size().height), (120, 72));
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
                && SAMPLES.iter().all(|(name, _)| ICONS.contains(name))
        );
    }
}
