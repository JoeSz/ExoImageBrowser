// What the program is started with, and which other programs it starts.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

/// Where the window begins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    /// None: where it was the last time.
    pub folder: Option<PathBuf>,
    pub picture: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Target),
    /// Go to this picture, if possible in the window that is open.
    Select(PathBuf),
    /// Without a window, or in it (`open`).
    Search(crate::command::Wish),
    /// Only brings the index up to date.
    Index,
    /// The entry in the start menu: make it, or take it away.
    Integrate(bool),
    /// This option does not exist, or something is missing behind it.
    Wrong(String),
    Version,
    Help,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Command {
    let args: Vec<OsString> = args.collect();
    let has = |option: &str| args.iter().take_while(|arg| *arg != "--").any(|arg| arg == option);
    if has("--search") && !has("--help") {
        return crate::command::wish(args.into_iter()).map_or_else(Command::Wrong, Command::Search);
    }
    let mut args = args.into_iter();
    let mut target = Target::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--version" | "-V") => return Command::Version,
            Some("--help" | "-h") => return Command::Help,
            Some("--index-only") => return Command::Index,
            Some("--integrate") => return Command::Integrate(true),
            Some("--remove-integration") => return Command::Integrate(false),
            Some("--select") => {
                if let Some(path) = args.next().map(PathBuf::from) {
                    return Command::Select(std::path::absolute(&path).unwrap_or(path));
                }
            }
            _ => target = target_of(&PathBuf::from(arg)),
        }
    }
    Command::Run(target)
}

/// A picture opens its folder.
pub fn target_of(path: &Path) -> Target {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    if path.is_dir() {
        return Target { folder: Some(path), picture: None };
    }
    Target { folder: path.parent().map(Path::to_path_buf), picture: Some(path) }
}

/// Starts a program and does not wait for it.
fn spawn(mut process: Process) -> io::Result<()> {
    let mut child = process.spawn()?;
    // Someone has to take note of its end, or it stays in the list of processes.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Where the other program may lie: in the same folder, or in its own one beside ours, perhaps with a folder for each
/// system (exoimagebrowser/linux, exoimageviewer/linux).
fn near(own: &Path, other: &str) -> Vec<PathBuf> {
    let mut places = vec![own.to_path_buf()];
    places.extend(own.parent().map(|above| above.join(other)));
    let system = own.file_name().zip(own.parent().and_then(Path::parent));
    places.extend(system.map(|(system, above)| above.join(other).join(system)));
    places
}

/// The program in this folder. There may be some with a version in the name, too (exoimageviewer-0.28.1.exe,
/// exoimageviewer-0.35.0-linux-x86_64.AppImage): the one with the highest is taken if the plain one is older or not there.
fn program_in(folder: &Path, name: &str) -> Option<PathBuf> {
    let ending = std::env::consts::EXE_SUFFIX;
    let exact = folder.join(format!("{name}{ending}"));
    let version = |file: &PathBuf| -> Option<Vec<u32>> {
        let whole = file.file_name()?.to_str()?;
        let whole = whole.strip_prefix(name)?.strip_prefix('-')?;
        let image =
            if cfg!(target_os = "linux") { whole.strip_suffix("-linux-x86_64.AppImage") } else { None };
        let version = image.or_else(|| whole.strip_suffix(ending))?;
        version.split('.').map(|part| part.parse().ok()).collect()
    };
    let files = std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path());
    let newest = files.filter_map(|file| Some((version(&file)?, file))).max().map(|(_, file)| file);
    // (An AppImage is packed some minutes after the plain program of the same version, which starts faster.)
    let packed = newest.as_deref().is_some_and(|file| file.extension().is_some_and(|e| e == "AppImage"));
    let one_go = std::time::Duration::from_secs(if packed { 10 * 60 } else { 0 });
    let made = |file: &Path| std::fs::metadata(file).and_then(|meta| meta.modified()).ok();
    let later =
        |newest: &Path| made(newest).zip(made(&exact)).is_some_and(|(newest, exact)| newest > exact + one_go);
    if exact.is_file() && !newest.as_deref().is_some_and(later) {
        return Some(exact);
    }
    newest
}

/// The picture viewer: the chosen one, or ExoImageViewer beside this program or on the search path.
pub fn viewer(chosen: Option<&str>) -> Option<PathBuf> {
    if let Some(chosen) = chosen.filter(|c| !c.trim().is_empty()) {
        return Some(PathBuf::from(chosen));
    }
    let name = format!("exoimageviewer{}", std::env::consts::EXE_SUFFIX);
    let own = crate::integrate::program_file().parent().map(Path::to_path_buf);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let near: Vec<PathBuf> = own.iter().flat_map(|own| near(own, "exoimageviewer")).collect();
    let mut on_path =
        std::env::split_paths(&path).map(|place| place.join(&name)).filter(|file| file.is_file());
    near.iter().find_map(|place| program_in(place, "exoimageviewer")).or_else(|| on_path.next())
}

/// Where the viewer keeps its data: beside its program, or in the folder of the user; first as all Exo programs do it now, then as it was before.
pub fn viewer_folders(chosen: Option<&str>) -> Vec<PathBuf> {
    let beside = viewer(chosen).and_then(|file| file.parent().map(Path::to_path_buf));
    let beside = beside.filter(|folder| folder.is_absolute());
    let new = beside.iter().map(|folder| folder.join(exocommon::storage::BESIDE).join("viewer").join("data"));
    let new = new.chain([crate::keeps::user_data("viewer")]);
    new.chain(beside.clone())
        .chain([crate::keeps::old_user_folder().with_file_name("exoimageviewer")])
        .collect()
}

pub fn open_with<P: AsRef<Path>>(program: &Path, files: &[P]) -> io::Result<()> {
    let mut process = Process::new(program);
    process.args(files.iter().map(AsRef::as_ref));
    spawn(process)
}

/// Only ExoImageViewer gets passwords.
pub fn is_our_viewer(program: &Path) -> bool {
    program
        .file_name()
        .is_some_and(|name| name.to_string_lossy().to_lowercase().starts_with("exoimageviewer"))
}

/// An encrypted picture that is open here: the viewer gets the passwords (`sealed::for_viewer`) through its input, so that
/// they stand in no command line and in no file. The variable only says that they come; a viewer that does not know it asks
/// the user as before.
pub fn open_sealed(viewer: &Path, file: &Path, words: String) -> io::Result<()> {
    use std::io::Write;
    let mut process = Process::new(viewer);
    process.arg(file).env("EXOIMAGE_PASSWORDS", "stdin").stdin(std::process::Stdio::piped());
    let mut child = process.spawn()?;
    std::thread::spawn(move || {
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(words.as_bytes());
        }
        child.wait()
    });
    Ok(())
}

/// With the program the system has for it.
#[cfg(not(windows))]
pub fn open(file: &Path) -> io::Result<()> {
    open_with(Path::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }), &[file])
}

#[cfg(windows)]
pub fn open(file: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let file: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let none = std::ptr::null();
    // SAFETY: `file` ends with a zero and lives until the call is over; the others may be empty.
    let result =
        unsafe { ShellExecuteW(std::ptr::null_mut(), none, file.as_ptr(), none, none, SW_SHOWNORMAL) };
    // (More than 32 means that it worked.)
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The folder in Explorer, Finder, Dolphin ..., where possible with the file marked.
pub fn show_in_file_manager(path: &Path) -> io::Result<()> {
    if cfg!(windows) && path.is_file() {
        let mut process = Process::new("explorer");
        // (Explorer wants the comma, and the path as an argument of its own.)
        process.arg("/select,").arg(path);
        return spawn(process);
    }
    if cfg!(target_os = "macos") {
        let mut process = Process::new("open");
        process.arg("-R").arg(path);
        return spawn(process);
    }
    open(if path.is_dir() { path } else { path.parent().unwrap_or(path) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn the_viewer_is_looked_for_beside() {
        let found = near(Path::new("/s/exoimagebrowser/linux"), "exoimageviewer");
        let wanted =
            ["/s/exoimagebrowser/linux", "/s/exoimagebrowser/exoimageviewer", "/s/exoimageviewer/linux"];
        assert_eq!(found, wanted.map(PathBuf::from));
        assert_eq!(near(Path::new("/s"), "x"), ["/s", "/x"].map(PathBuf::from));
    }

    #[test]
    fn the_newest_version_of_the_viewer() {
        let dir = Temp::new();
        let file = |name: &str| dir.file(&format!("{name}{}", std::env::consts::EXE_SUFFIX), b"x");
        assert_eq!(program_in(dir.root(), "viewer"), None);
        file("viewer-0.9.12");
        let newest = file("viewer-0.10.0");
        file("viewer-0.20.0-linux");
        file("viewers-1.0");
        assert_eq!(program_in(dir.root(), "viewer"), Some(newest));
        if cfg!(target_os = "linux") {
            let image = dir.file("viewer-0.11.0-linux-x86_64.AppImage", b"x");
            assert_eq!(program_in(dir.root(), "viewer"), Some(image));
        }
        // The plain one, unless it was left there from an earlier time.
        let exact = file("viewer");
        let made = |seconds: u64| {
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            std::fs::File::options().write(true).open(&exact).unwrap().set_modified(time).unwrap();
        };
        made(4_000_000_000);
        assert_eq!(program_in(dir.root(), "viewer").as_ref(), Some(&exact));
        made(1_000_000_000);
        assert!(program_in(dir.root(), "viewer").is_some_and(|file| file != exact));
        // One minute older: another version, but with an AppImage it is still the same one.
        let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
        made(now - 60);
        assert_eq!(program_in(dir.root(), "viewer").as_ref() == Some(&exact), cfg!(target_os = "linux"));
        if cfg!(target_os = "linux") {
            std::fs::remove_file(dir.path("viewer-0.11.0-linux-x86_64.AppImage")).unwrap();
            assert!(program_in(dir.root(), "viewer").is_some_and(|file| file != exact));
        }
    }

    #[test]
    fn a_picture_as_argument_opens_its_folder() {
        let dir = Temp::new();
        let picture = dir.file("b.jpg", b"x");
        let run = |args: &[&Path]| parse(args.iter().map(|a| a.as_os_str().to_os_string()));
        let whole = Target { folder: Some(dir.root().to_path_buf()), picture: Some(picture.clone()) };
        assert_eq!(run(&[&picture]), Command::Run(whole));
        assert_eq!(run(&[Path::new("--select"), &picture]), Command::Select(picture.clone()));
        assert_eq!(run(&[Path::new("--select")]), Command::Run(Target::default()));
        let folder = Target { folder: Some(dir.root().to_path_buf()), picture: None };
        assert_eq!(run(&[dir.root()]), Command::Run(folder));
        assert_eq!(run(&[]), Command::Run(Target::default()));
        assert_eq!(run(&[Path::new("--version")]), Command::Version);
        assert_eq!(run(&[Path::new("--index-only")]), Command::Index);
        assert_eq!(run(&[Path::new("--integrate")]), Command::Integrate(true));
        assert_eq!(run(&[Path::new("--remove-integration")]), Command::Integrate(false));
        assert!(
            matches!(run(&["--search", "x"].map(Path::new)), Command::Search(wish) if wish.search.text == "x")
        );
        assert_eq!(run(&["--search", "--nothing"].map(Path::new)), Command::Wrong("--nothing".into()));
        assert_eq!(run(&["--search", "--help"].map(Path::new)), Command::Help);
    }
}
