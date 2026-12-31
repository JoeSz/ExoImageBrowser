// The settings, one small file (settings.json), and where the program keeps its files.

use crate::dirs::Sort;
use exocommon::skin::OwnColors;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// 0 like the system, 1 light, 2 dark.
    pub colours: i32,
    /// The name of its folder or zip file; "" = without.
    pub skin: String,
    /// The icons of another skin; "" = those of the chosen one, "*own" = those of the program.
    pub icons: String,
    /// Icon of the program: 0 cards in a frame, 1 cards, 2 folder, 3 pile, 4 tree.
    pub icon: i32,
    /// An icon beside the clock; with it the program stays when its window is closed.
    /// (Off as long as nobody wants it, joe 2026-12-31. Until 0.29 it was on for everybody and stood in the file as "tray": that is not read any more.)
    #[serde(rename = "tray_icon")]
    pub tray: bool,
    pub tray_stays: bool,
    /// How it looks there: "auto", "light", "dark" (one colour), "colour".
    pub tray_look: String,
    /// Started once more, the window that is there comes to the front. (With the icon it is always so: `is_alone`.)
    pub one_instance: bool,
    /// The size of the letters, in pixels; everything that has a text in it grows along.
    pub letters: i32,
    /// "hu", "de", "en"; None: like the system.
    pub language: Option<String>,
    /// The list instead of the pictures.
    pub list: bool,
    /// How the pictures lie: 0 rows that fill the width, 1 a grid, 3 columns.
    pub pictures: i32,
    /// Size of the small pictures in each view (2 is the list).
    pub sizes: [f32; 4],
    pub names: bool,
    /// In the grid: the whole picture instead of a square cut out of it.
    pub whole: bool,
    /// RAW + JPEG of the same picture are one tile.
    pub join_raw: bool,
    /// Videos and moving pictures play while the mouse rests on them.
    pub hover_play: bool,
    /// After the last picture the next folder comes.
    pub next_folder: bool,
    /// The tree begins at this folder instead of the drives.
    pub tree_root: Option<PathBuf>,
    pub sort: Sort,
    pub reversed: bool,
    /// Dragging copies, and moves only with Shift.
    pub drag_copies: bool,
    pub show_tree: bool,
    pub show_info: bool,
    /// How wide the folder tree and the sidebar are; 0: as usual.
    pub tree_width: f32,
    pub info_width: f32,
    /// Size of the file and of the picture stand on the pictures, too, not only the kind.
    pub badges: bool,
    /// The same two while sorting: there the picture gets the room.
    pub sorting_tree: bool,
    pub sorting_info: bool,
    /// Two folders side by side, with a view and panels of their own.
    pub panes: bool,
    pub panes_list: bool,
    pub panes_tree: bool,
    pub panes_info: bool,
    /// The pane that is not active.
    pub other_folder: Option<PathBuf>,
    pub other_sort: Sort,
    pub other_reversed: bool,
    pub right_active: bool,
    /// Pictures are collected in the background, for searching.
    pub index: bool,
    /// The folders for that, with everything below; None: the folder for pictures of the user.
    pub watched: Option<Vec<PathBuf>>,
    /// Names of folders the index stays out of.
    pub exclude: Vec<String>,
    /// None: beside the settings.
    pub index_file: Option<PathBuf>,
    /// The database of photo-describe; None: where it usually is.
    pub describe_file: Option<PathBuf>,
    /// What is typed about a picture goes into it, too, and it follows moved pictures.
    pub describe_write: bool,
    /// The sidebar adds what only that database knows; what is written in the picture always comes first.
    pub describe_show: bool,
    /// Descriptions by a language model. The address of an own server; "" = those that are usual on this computer.
    pub describe_server: String,
    /// Also a server in the own network.
    pub describe_network: bool,
    pub describe_model: String,
    /// "hu", "de", "" = no translation; None: the language of the program.
    pub describe_translate: Option<String>,
    pub describe_translator: String,
    /// The texts go beside the files, too, where Dolphin finds them.
    pub describe_kde: bool,
    /// Into the database of digiKam, while it is closed.
    pub describe_digikam: bool,
    /// That is still to be done.
    pub describe_digikam_left: bool,
    /// And into the pictures themselves.
    pub describe_files: bool,
    /// Into photos that say nothing about it: "Copyright (c) {year} Name", and the author; "" = nothing.
    pub describe_copyright: String,
    pub describe_creator: String,
    /// The plugins that the user has switched on, and those of ours that he has switched off; by the names of their folders.
    pub plugins_on: Vec<String>,
    pub plugins_off: Vec<String>,
    /// The service in the internet for the plugin "cloud-ai"; "" = OpenAI. (Its key is not here.)
    pub describe_cloud_server: String,
    /// Where the two models are that were used last.
    pub describe_model_server: String,
    pub describe_translator_server: String,
    /// The Ollama that was set up with one question: where it is, and its models; None: the usual places.
    pub ollama_folder: Option<PathBuf>,
    pub ollama_models: Option<PathBuf>,
    /// It starts when a model is needed.
    pub ollama_by_itself: bool,
    /// The longer side of what the model gets; 0: the whole picture.
    pub describe_side: u32,
    /// Text files instead of the usual question, and with a system prompt.
    pub describe_question: Option<PathBuf>,
    pub describe_system: Option<PathBuf>,
    /// A folder that was begun; true: with everything below.
    pub describe_left: Option<(PathBuf, bool)>,
    /// The last pattern for new names; empty: the one of the program.
    pub rename_pattern: String,
    /// How the folders are made when sorting by date, see names::FOLDERS.
    pub date_folders: i32,
    /// The quality for making files smaller; 0: without loss.
    pub shrink_quality: u8,
    /// Pictures are alike from this many percent on.
    pub alike: u8,
    /// Of a group of pictures that are alike one always stays.
    pub keep_one: bool,
    /// From these folders nothing is deleted while looking for pictures that are alike.
    pub protected: Vec<PathBuf>,
    /// On the left the filters instead of the folders.
    pub show_filters: bool,
    pub window: (f32, f32),
    pub last_folder: Option<PathBuf>,
    /// Like in the viewer: Ctrl + number copies there, Alt + number moves there; the last one is the 0.
    pub favourites: [Option<PathBuf>; 10],
    /// Where pictures went last, the newest first.
    pub recent: Vec<PathBuf>,
    /// The program for pictures; None: ExoImageViewer, if there is one.
    pub viewer: Option<String>,
    /// "Edit in another program".
    pub editor: Option<String>,
    /// Programs that stand first in the menu, and those that are left out: a part of the name is enough. (Only in this file.)
    pub programs_pinned: Vec<String>,
    pub programs_hidden: Vec<String>,
    /// Colours that the user has changed, by the skin ("" without one, "*system"), light and dark: "#c58be6".
    pub own_colors: BTreeMap<String, OwnColors>,
    /// The map of OpenStreetMap from the internet instead of the simple one.
    pub map_internet: bool,
    /// Where its squares come from. (Only in this file.)
    pub map_tiles: String,
    /// For small pictures of videos; None: it is looked for.
    pub ffmpeg: Option<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            colours: 2,
            skin: String::new(),
            icons: String::new(),
            icon: 0,
            tray: false,
            tray_stays: true,
            tray_look: "auto".into(),
            one_instance: false,
            letters: exocommon::USUAL_LETTERS,
            language: None,
            list: false,
            pictures: 1,
            sizes: [170.0, 170.0, 34.0, 200.0],
            names: true,
            whole: false,
            join_raw: true,
            hover_play: true,
            next_folder: false,
            tree_root: None,
            sort: Sort::Name,
            reversed: false,
            drag_copies: false,
            show_tree: true,
            show_info: true,
            tree_width: 0.0,
            info_width: 0.0,
            badges: true,
            sorting_tree: false,
            sorting_info: false,
            panes: false,
            panes_list: true,
            panes_tree: true,
            panes_info: false,
            other_folder: None,
            other_sort: Sort::Name,
            other_reversed: false,
            right_active: false,
            index: true,
            watched: None,
            exclude: vec!["@eaDir".into()],
            index_file: None,
            describe_file: None,
            describe_write: true,
            describe_show: true,
            describe_server: String::new(),
            describe_network: false,
            describe_model: String::new(),
            describe_translate: None,
            describe_translator: String::new(),
            describe_kde: true,
            describe_digikam: true,
            describe_digikam_left: false,
            describe_files: false,
            describe_copyright: String::new(),
            describe_creator: String::new(),
            plugins_on: vec![],
            plugins_off: vec![],
            describe_cloud_server: String::new(),
            describe_model_server: String::new(),
            describe_translator_server: String::new(),
            ollama_folder: None,
            ollama_models: None,
            ollama_by_itself: true,
            describe_side: 2048,
            describe_question: None,
            describe_system: None,
            describe_left: None,
            rename_pattern: String::new(),
            date_folders: 0,
            shrink_quality: 0,
            alike: 90,
            keep_one: false,
            protected: vec![],
            show_filters: false,
            window: (1500.0, 900.0),
            last_folder: None,
            favourites: Default::default(),
            recent: vec![],
            viewer: None,
            editor: None,
            programs_pinned: crate::programs::PINNED.map(String::from).to_vec(),
            programs_hidden: vec![],
            own_colors: BTreeMap::new(),
            map_internet: false,
            map_tiles: OPEN_STREET_MAP.into(),
            ffmpeg: None,
        }
    }
}

const FILE: &str = "settings.json";
pub const OPEN_STREET_MAP: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

impl Settings {
    /// 0 rows, 1 a grid, 2 the list, 3 columns.
    pub fn view(&self) -> i32 {
        let list = if self.panes { self.panes_list } else { self.list };
        match (list, self.pictures) {
            (true, _) => 2,
            (_, pictures @ (0 | 3)) => pictures,
            _ => 1,
        }
    }

    /// Whether the folder tree and the sidebar are shown.
    pub fn panels(&self, sorting: bool) -> (bool, bool) {
        if sorting {
            (self.sorting_tree, self.sorting_info)
        } else if self.panes {
            (self.panes_tree, self.panes_info)
        } else {
            (self.show_tree, self.show_info)
        }
    }

    pub fn set_panels(&mut self, sorting: bool, panels: (bool, bool)) {
        if sorting {
            (self.sorting_tree, self.sorting_info) = panels;
        } else if self.panes {
            (self.panes_tree, self.panes_info) = panels;
        } else {
            (self.show_tree, self.show_info) = panels;
        }
    }

    pub fn set_list(&mut self, list: bool) {
        if self.panes {
            self.panes_list = list;
        } else {
            self.list = list;
        }
    }

    /// Remembers a folder that pictures were sent to.
    pub fn sent_to(&mut self, folder: &Path) {
        self.recent.retain(|known| known != folder);
        self.recent.insert(0, folder.to_path_buf());
        self.recent.truncate(10);
    }

    /// Only one instance of the program runs.
    pub fn is_alone(&self) -> bool {
        self.one_instance || self.tray
    }

    pub fn load(folder: &Path) -> Settings {
        fs::read_to_string(folder.join(FILE)).map(|text| Settings::from_text(&text)).unwrap_or_default()
    }

    /// Takes what it understands, one by one: a value of another version does not cost the others.
    fn from_text(text: &str) -> Settings {
        let mut settings = Settings::default();
        let Ok(serde_json::Value::Object(found)) = serde_json::from_str(text) else { return settings };
        for (key, mut value) in found {
            // (Until 0.25 the two looks without a skin had other names among the colours.)
            if let Some(own) = value.as_object_mut().filter(|_| key == "own_colors") {
                for (old, new) in [("papirus", ""), ("system", "*system")] {
                    if let Some(colours) = own.remove(old) {
                        own.entry(new).or_insert(colours);
                    }
                }
            }
            let Ok(serde_json::Value::Object(mut all)) = serde_json::to_value(&settings) else { continue };
            all.insert(key, value);
            if let Ok(better) = serde_json::from_value(all.into()) {
                settings = better;
            }
        }
        settings
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let part = folder.join("settings.part");
        fs::write(&part, serde_json::to_vec_pretty(self)?)?;
        fs::rename(part, folder.join(FILE))
    }
}

/// Where settings, journal and small pictures are: beside the program (or its AppImage) if it can write there, otherwise in
/// the user's folder for such things.
pub fn data_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("EXOIMAGEBROWSER_DATA") {
        return PathBuf::from(folder);
    }
    let beside = crate::integrate::program_file().parent().map(|folder| folder.join("exoimagebrowser-data"));
    beside.filter(|folder| can_write(folder)).unwrap_or_else(user_folder)
}

fn can_write(folder: &Path) -> bool {
    let probe = folder.join("probe");
    fs::create_dir_all(folder).is_ok() && fs::write(&probe, b"").is_ok() && fs::remove_file(&probe).is_ok()
}

pub fn user_folder() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = if cfg!(windows) {
        set("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        set("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"))
    };
    base.join("exoimagebrowser")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn settings_survive_unknown_and_missing_keys() {
        let read =
            Settings::from_text(r#"{"names": false, "pictures": "round", "future": [1], "sort": "date"}"#);
        assert_eq!(read, Settings { names: false, sort: Sort::Date, ..Settings::default() });
        assert_eq!(Settings::from_text("{ damaged"), Settings::default());
        // Colours of the user's own, as 0.25 has written them.
        let old = r##"{"own_colors": {"papirus": {"dark": {"accent": "#ff0000"}}, "paper": {"light": {"text": "#010203"}}}}"##;
        let own = Settings::from_text(old).own_colors;
        let accent = own[""].dark.accent.map(|colour| colour.text());
        assert_eq!((own.len(), accent.as_deref()), (2, Some("#ff0000")));
        let dir = Temp::new();
        let changed = Settings { pictures: 3, last_folder: Some("/a/ö".into()), ..Settings::default() };
        changed.save(&dir.path("new")).unwrap();
        assert_eq!(Settings::load(&dir.path("new")), changed);
        assert_eq!(Settings::load(dir.root()), Settings::default());
        assert_eq!((changed.view(), Settings { list: true, ..changed }.view()), (3, 2));
    }

    #[test]
    fn the_last_folders_are_remembered_once() {
        let mut settings = Settings::default();
        for n in [1, 2, 3, 1].into_iter().chain(4..14) {
            settings.sent_to(Path::new(&format!("/{n}")));
        }
        assert_eq!(settings.recent.len(), 10);
        assert_eq!(settings.recent[0], Path::new("/13"));
        settings.sent_to(Path::new("/9"));
        assert_eq!((settings.recent.len(), settings.recent[0].as_path()), (10, Path::new("/9")));
    }
}
