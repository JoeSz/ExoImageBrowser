// The plugins of this program: what they are, where they lie, and which of them the user has switched on. How a plugin is found and run is
// the same as in ExoImageViewer (exoimage-core, plugins/mod.rs); the plugins themselves are our own ones (the folder "plugins").

use exoimage_core::plugins::{end_kept, run, Host, Job, Other, Problem, Progress};
pub use exoimage_core::plugins::{in_language, Answer, Found, Input, Output, Plugin, Switched, OLDER};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

/// Language models on this computer and in the own network.
pub const LOCAL_AI: &str = "local-ai";
/// Those in the internet; off until the user switches it on.
pub const CLOUD_AI: &str = "cloud-ai";
/// Loads Ollama and models, sets it up, removes it: needed once.
pub const OLLAMA_SETUP: &str = "ollama-setup";
pub const ENCRYPTED: &str = "encrypted-pictures";
pub const CALENDAR: &str = "calendar";
pub const MAP: &str = "map";
/// Photoshop, Krita, OpenRaster, GIMP (src/layers.rs).
pub const LAYERED: &str = "layered-pictures";
/// On until the user switches them off.
const OWN: [&str; 6] = [LOCAL_AI, OLLAMA_SETUP, ENCRYPTED, CALENDAR, MAP, LAYERED];

/// The answer when a plugin is needed that is not there or switched off: with its name.
pub const OFF: &str = "plugin off: ";

#[derive(Default)]
struct State {
    /// Where the user puts his own ones.
    folder: PathBuf,
    switched: Switched,
    /// Those that were looked for already.
    found: HashMap<String, Option<Plugin>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Beside the program (for the AppImage: beside the file and inside of it; in the app of macOS: with its other files).
fn program_folders() -> Vec<PathBuf> {
    #[cfg(test)]
    return vec![tests::built().to_path_buf()];
    #[cfg(not(test))]
    {
        let running = std::env::current_exe().unwrap_or_default();
        let beside = |file: &Path| file.parent().map(|folder| folder.join("plugins"));
        let mut folders: Vec<PathBuf> =
            [beside(&crate::integrate::program_file()), beside(&running)].into_iter().flatten().collect();
        if cfg!(target_os = "macos") {
            let contents = running.parent().and_then(Path::parent);
            folders.extend(contents.map(|contents| contents.join("Resources").join("plugins")));
        }
        folders.dedup();
        folders
    }
}

/// `folder`: where the user puts his own ones, beside the settings.
fn host(folder: &Path) -> Host {
    let program = program_folders();
    // (Before the start of the window nobody has said where the settings are.)
    let own = folder.is_absolute().then(|| folder.to_path_buf());
    let folders = own.into_iter().chain(program.iter().cloned()).collect();
    // (Two pictures are described at the same time.)
    Host { folders, program, own: &OWN, elsewhere: None, kept: 2 }
}

/// Everything that is there, by name; also what cannot be used.
pub fn all(folder: &Path) -> Vec<Found> {
    host(folder).all()
}

/// As the settings have it.
pub fn switched(settings: &crate::settings::Settings) -> Switched {
    Switched { on: settings.plugins_on.clone(), off: settings.plugins_off.clone() }
}

/// What counts from now on: at the start, and when the user has switched something. What is off ends at once.
pub fn use_these(folder: &Path, switched: Switched) {
    {
        let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
        *state = Some(State { folder: folder.to_path_buf(), switched, found: HashMap::new() });
    }
    end_kept(is_on);
    crate::layers::use_plugin(find(LAYERED));
    if !is_on(ENCRYPTED) {
        crate::sealed::forget();
    }
}

/// None: it is switched off, or not there.
pub fn find(id: &str) -> Option<Plugin> {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = state.get_or_insert_with(State::default);
    let look = || {
        let all = host(&state.folder).switched_on(&state.switched);
        all.into_iter().find(|plugin| plugin.id == id)
    };
    state.found.entry(id.to_string()).or_insert_with(look).clone()
}

/// Whether it is on without a word of the user.
pub fn is_usual(id: &str) -> bool {
    OWN.contains(&id)
}

pub fn is_on(id: &str) -> bool {
    find(id).is_some()
}

/// Ends the ones that wait for the next order: they may still know something.
pub fn end(id: &str) {
    end_kept(|other| other != id);
}

pub fn end_all() {
    end_kept(|_| false);
}

/// Those of others that the user has switched on.
pub fn others() -> Vec<Plugin> {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = state.get_or_insert_with(State::default);
    let mut all = host(&state.folder).switched_on(&state.switched);
    all.retain(|plugin| plugin.id != CLOUD_AI && !OWN.contains(&plugin.id.as_str()));
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// One action with a picture (None: only with the name of its file). Waits.
pub fn act(
    plugin: &Plugin,
    action: &str,
    image: Option<Arc<image::DynamicImage>>,
    path: &Path,
    cancelled: Arc<AtomicBool>,
) -> Result<Answer, String> {
    let job = Job { action: action.into(), image, part: None, path: path.to_path_buf(), set: vec![] };
    said(plugin, &job, cancelled, None)
}

/// One order; the answer is data. `other` gets what it says meanwhile. Waits: not on the thread of the window.
pub fn order(
    id: &str,
    action: &str,
    set: Vec<(&'static str, String)>,
    cancelled: Arc<AtomicBool>,
    other: Option<Other>,
) -> Result<serde_json::Value, String> {
    match ask(id, action, set, cancelled, other)? {
        Answer::Data(data) => Ok(data),
        _ => Ok(serde_json::Value::Null),
    }
}

/// One order; the answer is a picture.
pub fn picture(
    id: &str,
    action: &str,
    set: Vec<(&'static str, String)>,
    cancelled: Arc<AtomicBool>,
    other: Option<Other>,
) -> Result<image::DynamicImage, String> {
    match ask(id, action, set, cancelled, other)? {
        Answer::Image(picture) => Ok(picture),
        _ => Err(format!("{id}: no picture")),
    }
}

fn ask(
    id: &str,
    action: &str,
    set: Vec<(&'static str, String)>,
    cancelled: Arc<AtomicBool>,
    other: Option<Other>,
) -> Result<Answer, String> {
    let plugin = find(id).ok_or_else(|| format!("{OFF}{id}"))?;
    let job = Job { action: action.into(), image: None, part: None, path: PathBuf::new(), set };
    said(&plugin, &job, cancelled, other)
}

fn said(
    plugin: &Plugin,
    job: &Job,
    cancelled: Arc<AtomicBool>,
    other: Option<Other>,
) -> Result<Answer, String> {
    let progress = Progress { report: Box::new(|_| ()), cancelled, used: Mutex::default(), other };
    match run(plugin, job, &progress) {
        Ok(answer) => Ok(answer),
        Err(Problem::Said(why)) => Err(why),
        Err(Problem::Cancelled) => Err("stopped".into()),
        Err(Problem::TooLarge(width, height)) => Err(format!("{width} x {height}: too large for the memory")),
        Err(Problem::Memory(gigabytes)) => Err(format!("{gigabytes} GB of free memory are needed")),
        Err(_) => Err(format!("{}: the plugin has ended", plugin.id)),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::LazyLock;

    /// A folder with our plugins as cargo has just built them: "cargo build -p local-ai -p cloud-ai -p ollama-setup
    /// -p encrypted-pictures -p calendar -p map -p layered-pictures" has to come before the tests.
    pub fn built() -> &'static Path {
        static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
            let folder = std::env::temp_dir().join(format!("exoimagebrowser-plugins-{}", std::process::id()));
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
            let running = std::env::current_exe().unwrap();
            for id in [LOCAL_AI, CLOUD_AI, OLLAMA_SETUP, ENCRYPTED, CALENDAR, MAP, LAYERED] {
                let name = format!("{id}{}", std::env::consts::EXE_SUFFIX);
                let program = running.ancestors().map(|above| above.join(&name)).find(|file| file.is_file());
                let program = program.unwrap_or_else(|| panic!("not built yet: cargo build -p {id}"));
                std::fs::create_dir_all(folder.join(id)).unwrap();
                std::fs::copy(source.join(id).join("plugin.toml"), folder.join(id).join("plugin.toml"))
                    .unwrap();
                std::fs::copy(program, folder.join(id).join(&name)).unwrap();
            }
            folder
        });
        &FOLDER
    }

    #[test]
    fn our_own_ones() {
        let data = std::env::temp_dir().join("exoimagebrowser-no-data");
        let all = all(&data);
        let ids: Vec<_> = all.iter().map(|found| (found.id.as_str(), found.own)).collect();
        let own = [
            (CALENDAR, true),
            (CLOUD_AI, false),
            (ENCRYPTED, true),
            (LAYERED, true),
            (LOCAL_AI, true),
            (MAP, true),
            (OLLAMA_SETUP, true),
        ];
        assert_eq!(ids, own);
        assert!(all.iter().all(|found| found.plugin.is_ok()));
        // The one for the internet is off until the user wants it.
        let on =
            |switched: &Switched| -> Vec<bool> { all.iter().map(|found| found.is_on(switched)).collect() };
        assert_eq!(on(&Switched::default()), [true, false, true, true, true, true, true]);
        let other = Switched { on: vec![CLOUD_AI.into()], off: vec![LOCAL_AI.into()] };
        assert_eq!(on(&other), [true, true, true, true, false, true, true]);
        for language in ["de", "hu"] {
            // (Three names of programs are the same everywhere.)
            for plugin in
                all.iter().filter(|found| found.id != LAYERED).filter_map(|found| found.plugin.as_ref().ok())
            {
                assert_ne!(in_language(&plugin.names, &plugin.name, language), plugin.name);
            }
        }
    }
}
