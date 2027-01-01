// Where this program keeps what is its own: the settings in one place, the data in another, as in all Exo programs (exocommon, place/src/storage.rs).

use crate::handover;
use crate::settings::Settings;
use exocommon::storage::{Base, Kind, Old, Program, Storage, Told, KINDS};
use std::path::{Path, PathBuf};

/// Until 0.33 all of it was in one folder.
const WAS: &str = "exoimagebrowser-data";

/// Set for a start by the program itself: the one before it may still be there for a moment.
const AGAIN: &str = "EXOIMAGEBROWSER_AGAIN";

pub static KEEPS: Program = Program {
    name: "browser",
    settings: &["settings.json", "plugins", "skins"],
    data: &[
        "index.db",
        "thumbnails.db",
        "undo.json",
        "rejected.json",
        "marked.json",
        "best.json",
        "descriptions",
        "map",
        "matrix",
        "geo",
        "ollama",
    ],
    // (The keys for services in the internet are in the password store of the system.)
    secret: &[],
    large: &["thumbnails.db", "map", "geo", "ollama"],
    models: &["ollama"],
    old: &[
        Old { base: Base::Program, folder: WAS, what: WHAT },
        Old { base: Base::Config, folder: "exoimagebrowser", what: WHAT },
    ],
};

/// Everything is still called as before.
const WHAT: &[(Kind, &str, &str)] = &[
    (Kind::Settings, "settings.json", "settings.json"),
    (Kind::Settings, "plugins", "plugins"),
    (Kind::Settings, "skins", "skins"),
    (Kind::Data, "index.db", "index.db"),
    (Kind::Data, "thumbnails.db", "thumbnails.db"),
    (Kind::Data, "undo.json", "undo.json"),
    (Kind::Data, "rejected.json", "rejected.json"),
    (Kind::Data, "marked.json", "marked.json"),
    (Kind::Data, "best.json", "best.json"),
    (Kind::Data, "descriptions", "descriptions"),
    (Kind::Data, "map", "map"),
    (Kind::Data, "matrix", "matrix"),
    (Kind::Data, "geo", "geo"),
    (Kind::Data, "ollama", "ollama"),
];

/// At the start of the window, before anything is opened. It has to be kept until the end: another start sees by it that this one is running.
pub fn open() -> Storage {
    let again = std::env::var_os(AGAIN).is_some();
    // (Not for the programs that are started from here.)
    std::env::remove_var(AGAIN);
    if let Some(folder) = for_trials() {
        return in_one(&folder);
    }
    let mut first = Storage::open_only(&KEEPS);
    // (A version that knows nothing of this may have a window open without having the index open: it is asked.)
    let old: Vec<Kind> =
        KINDS.into_iter().filter(|kind| old_folders().contains(&first.folder(*kind).into())).collect();
    if !old.is_empty() && handover::is_there() {
        first.told.extend(old.into_iter().map(Told::Busy));
        return ready(first);
    }
    drop(first);
    ready(if again { Storage::open_again(&KEEPS, &mut |_, _| ()) } else { Storage::open(&KEEPS) })
}

/// This program once more, when it is about to end.
pub fn start_again() -> std::io::Result<()> {
    std::process::Command::new(exocommon::place::program_file()).env(AGAIN, "1").spawn().map(drop)
}

/// For the command line: nothing is moved.
pub fn open_only() -> Storage {
    for_trials().map_or_else(|| ready(Storage::open_only(&KEEPS)), |folder| in_one(&folder))
}

/// All of it in this folder.
pub fn in_one(folder: &Path) -> Storage {
    ready(Storage::in_one(&KEEPS, folder))
}

fn for_trials() -> Option<PathBuf> {
    std::env::var_os("EXOIMAGEBROWSER_DATA").map(PathBuf::from)
}

fn ready(keeps: Storage) -> Storage {
    // (The index comes before anything is set.)
    let _ = std::fs::create_dir_all(keeps.data());
    keeps
}

/// ~/.config/exoimagebrowser, %APPDATA%\exoimagebrowser
pub fn old_user_folder() -> PathBuf {
    exocommon::place::user_folder("exoimagebrowser")
}

fn old_folders() -> Vec<PathBuf> {
    let program = exocommon::place::program_file();
    program.parent().map(|folder| folder.join(WAS)).into_iter().chain([old_user_folder()]).collect()
}

/// Where another Exo program has its data if nobody has chosen a place.
pub fn user_data(program: &str) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    if cfg!(target_os = "macos") {
        return home.join("Library/Application Support/exo").join(program).join("data");
    }
    let base = if cfg!(windows) {
        set("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local"))
    } else {
        set("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
    };
    base.join("exo").join(program)
}

/// The settings. What they name in a place of ours from before is where it lies now.
pub fn settings(keeps: &Storage) -> Settings {
    let mut settings = Settings::load(keeps.settings());
    let before = KINDS.into_iter().filter_map(|kind| keeps.old(kind)).map(Path::to_path_buf);
    follow(&mut settings, keeps, &before.chain(old_folders()).collect::<Vec<_>>());
    settings
}

fn follow(settings: &mut Settings, keeps: &Storage, before: &[PathBuf]) {
    let now = |path: &Path| {
        let inside = before.iter().find_map(|folder| path.strip_prefix(folder).ok())?;
        let mut parts = inside.iter();
        let name = parts.next()?.to_str()?;
        let kind = if KEEPS.settings.contains(&name) { Kind::Settings } else { Kind::Data };
        if kind == Kind::Data && !KEEPS.data.contains(&name) {
            return None;
        }
        let new = parts.fold(keeps.file(kind, name), |path, part| path.join(part));
        // (Only if it has come along: somebody may have begun anew at the new place.)
        (new != *path && new.exists()).then_some(new)
    };
    let all = [
        &mut settings.index_file,
        &mut settings.describe_file,
        &mut settings.ollama_folder,
        &mut settings.ollama_models,
        &mut settings.describe_question,
        &mut settings.describe_system,
    ];
    for one in all {
        if let Some(new) = one.as_deref().and_then(now) {
            *one = Some(new);
        }
    }
    // (The usual one goes along by itself from now on.)
    settings.index_file.take_if(|file| *file == keeps.file(Kind::Data, "index.db"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn everything_has_a_place_and_comes_along() {
        let known = |kind: Kind| {
            WHAT.iter().filter(|(of, ..)| *of == kind).map(|(_, _, now)| *now).collect::<Vec<_>>()
        };
        assert_eq!(
            (known(Kind::Settings), known(Kind::Data)),
            (KEEPS.settings.to_vec(), KEEPS.data.to_vec())
        );
        assert!(KEEPS.large.iter().chain(KEEPS.models).all(|name| KEEPS.data.contains(name)));
    }

    #[test]
    fn what_the_settings_name_is_where_it_lies_now() {
        let dir = Temp::new();
        let (old, new) = (dir.path("old"), in_one(&dir.path("new")));
        for file in ["index.db", "descriptions/photos.db", "ollama/models/x"] {
            dir.file(&format!("new/{file}"), b"x");
        }
        let given = Settings {
            index_file: Some(old.join("index.db")),
            describe_file: Some(old.join("descriptions/photos.db")),
            ollama_models: Some(old.join("ollama/models")),
            // Not there, not ours, somewhere else: as they are.
            describe_question: Some(old.join("matrix/question.txt")),
            describe_system: Some(old.join("other/system.txt")),
            ollama_folder: Some(dir.path("else/ollama")),
            ..Settings::default()
        };
        let mut settings = given.clone();
        follow(&mut settings, &new, &[dir.path("older"), old.clone()]);
        let wanted = Settings {
            index_file: None,
            describe_file: Some(dir.path("new/descriptions/photos.db")),
            ollama_models: Some(dir.path("new/ollama/models")),
            ..given.clone()
        };
        assert_eq!(settings, wanted);
        // Everything is still at its old place.
        let (mut same, stays) = (given.clone(), in_one(&old));
        dir.file("old/descriptions/photos.db", b"x");
        follow(&mut same, &stays, &[old]);
        assert_eq!(same, Settings { index_file: None, ..given });
    }
}
