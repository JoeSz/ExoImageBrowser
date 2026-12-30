// The programs of this computer that open or edit pictures and videos, for "Open with" and "Edit with". On Linux they are the entries of the
// start menu (.desktop files, those of Flatpak, too), by the same rules as in the owner's photo-browser; on Windows and macOS the system is
// asked. A program can also be named in the settings: by its file, or by a part of its name ("gimp").

use crate::{decode, start};
use std::io;
use std::path::{Path, PathBuf};

/// These stand first, in this order, if nothing else is said in the settings.
pub const PINNED: [&str; 3] = ["gimp", "photocraft", "krita"];
/// Before so many files are opened at once in one program, it is asked.
pub const MANY: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// By what the system knows it: "org.gimp.GIMP.desktop", a path.
    pub id: String,
    pub name: String,
    /// Made for changing pictures or videos, not only for showing them.
    pub edits: bool,
    how: How,
}

#[derive(Debug, Clone, PartialEq)]
enum How {
    /// A file that is started with the pictures as arguments.
    File(PathBuf),
    /// The command of a .desktop file.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Command { exec: String, file: PathBuf },
    /// Windows starts it itself (an app of the Store has no file of its own).
    #[cfg_attr(not(windows), allow(dead_code))]
    System,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    App,
}

/// Files with the same answer have the same programs. (Windows keeps a list for each ending.)
pub fn key(file: &Path) -> String {
    let ending = || file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    match decode::is_video(file) {
        _ if cfg!(windows) => ending(),
        true => "video".into(),
        false => "image".into(),
    }
}

/// What this file can be opened with: ExoImageViewer first if it is there, then the pinned ones, then by name. May take a moment.
pub fn all(file: &Path, pinned: &[String], hidden: &[String]) -> Vec<Program> {
    let mut found = system::all(file);
    found.retain(|one| !one.id.to_lowercase().contains("exoimagebrowser"));
    let is_viewer = |one: &Program| one.fits("exoimageviewer");
    if !decode::is_video(file) && !found.iter().any(is_viewer) {
        // (It does not have to be in the start menu.)
        found.extend(start::viewer(None).map(|viewer| Program::of_file(&viewer, "ExoImageViewer")));
    }
    found.retain(|one| !hidden.iter().any(|name| one.fits(name)));
    let place = |one: &Program| match pinned.iter().position(|name| one.fits(name)) {
        _ if is_viewer(one) => 0,
        Some(place) => place + 1,
        None => pinned.len() + 1,
    };
    for one in &mut found {
        one.edits |= pinned.iter().any(|name| one.fits(name));
    }
    found.sort_by_cached_key(|one| (place(one), one.name.to_lowercase()));
    found.dedup_by(|a, b| a.id == b.id);
    found
}

/// What stands in the settings: a file, or a name out of the list.
pub fn named(text: &str, list: &[Program]) -> Program {
    let text = text.trim();
    let known = || {
        let exact = list.iter().find(|one| one.name == text);
        exact.or_else(|| list.iter().find(|one| one.fits(text))).cloned()
    };
    let is_path = text.contains(['/', '\\']);
    Some(())
        .filter(|()| !is_path)
        .and_then(|()| known())
        .unwrap_or_else(|| Program::of_file(text.as_ref(), text))
}

impl Program {
    fn of_file(file: &Path, name: &str) -> Program {
        let id = file.to_string_lossy().into_owned();
        Program { id, name: name.into(), edits: false, how: How::File(file.to_path_buf()) }
    }

    /// Whether a name from the settings means this one: a part of its name or of its id, or its command.
    fn fits(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase();
        let command = match &self.how {
            How::Command { exec, .. } => words(exec).into_iter().next().unwrap_or_default(),
            _ => String::new(),
        };
        let command = command.rsplit('/').next().unwrap_or_default().to_lowercase();
        let id = self.id.to_lowercase();
        let id = id.rsplit(['/', '\\']).next().unwrap_or_default().trim_end_matches(".desktop");
        !name.is_empty()
            && (id.contains(&name) || self.name.to_lowercase().contains(&name) || command == name)
    }

    /// The file of the program, if it is one that takes the pictures as arguments.
    pub fn file(&self) -> Option<&Path> {
        match &self.how {
            How::File(file) => Some(file),
            _ => None,
        }
    }

    pub fn start(&self, files: &[PathBuf]) -> io::Result<()> {
        match &self.how {
            How::File(program) => start::open_with(program, files),
            How::Command { exec, file } => {
                for command in commands(exec, &self.name, file, files) {
                    let (program, arguments) = command.split_first().ok_or(io::ErrorKind::InvalidInput)?;
                    start::open_with(Path::new(program), arguments)?;
                }
                Ok(())
            }
            How::System | How::App => system::start(&self.id, files),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// .desktop files (also read in the tests of the other systems)

/// The keys of the part [Desktop Entry].
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn entry(text: &str) -> std::collections::HashMap<&str, &str> {
    let mut inside = false;
    let mut keys = std::collections::HashMap::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if let (true, false, Some((key, value))) =
            (inside, line.starts_with('#'), line.split_once('='))
        {
            keys.insert(key.trim(), value.trim());
        }
    }
    keys
}

/// None: no program, or none for files of this sort ("image", "video"). `languages`: "hu_HU", "hu".
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn of_entry(id: &str, file: &Path, text: &str, sort: &str, languages: &[String]) -> Option<Program> {
    let keys = entry(text);
    let list = |key: &str| keys.get(key).copied().unwrap_or_default().split(';').map(str::trim);
    let is = |key: &str| keys.get(key).is_some_and(|value| value.eq_ignore_ascii_case("true"));
    let opens = list("MimeType").any(|kind| kind.split('/').next() == Some(sort) && kind.contains('/'));
    // (One for the terminal would start without anybody seeing it.)
    if keys.get("Type") != Some(&"Application") || is("Hidden") || is("Terminal") || !opens {
        return None;
    }
    let name = languages.iter().find_map(|language| keys.get(format!("Name[{language}]").as_str()));
    let name = name.or_else(|| keys.get("Name")).copied().unwrap_or(id);
    let flatpak = if keys.contains_key("X-Flatpak") { " (Flatpak)" } else { "" };
    let has = |wanted: &[&str]| list("Categories").any(|one| wanted.contains(&one));
    Some(Program {
        id: id.into(),
        name: format!("{name}{flatpak}"),
        edits: has(&["RasterGraphics", "2DGraphics", "VectorGraphics", "AudioVideoEditing"])
            && !has(&["Viewer"]),
        how: How::Command { exec: keys.get("Exec")?.to_string(), file: file.to_path_buf() },
    })
}

/// A command as the shell takes it apart: quotation marks and backslashes.
fn words(command: &str) -> Vec<String> {
    let (mut all, mut word, mut quoted) = (Vec::new(), None::<String>, None);
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        match (letter, quoted) {
            ('\\', None | Some('"')) => word.get_or_insert_default().extend(letters.next()),
            ('"' | '\'', None) => {
                quoted = Some(letter);
                word.get_or_insert_default();
            }
            (_, Some(mark)) if mark == letter => quoted = None,
            (' ' | '\t', None) => all.extend(word.take()),
            _ => word.get_or_insert_default().push(letter),
        }
    }
    all.extend(word);
    all
}

/// "file:///a%20b"
fn address(file: &Path) -> String {
    let mut text = String::from("file://");
    for byte in file.to_string_lossy().bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                text.push(byte.into())
            }
            _ => text += &format!("%{byte:02X}"),
        }
    }
    text
}

/// What is started: with %F and %U all files go into one command, with %f and %u each one gets its own; without any of them they stand at
/// the end.
fn commands(exec: &str, name: &str, entry: &Path, files: &[PathBuf]) -> Vec<Vec<PathBuf>> {
    let words = words(exec);
    let has = |some: [&str; 2]| words.iter().any(|word| some.contains(&word.as_str()));
    let (one, many) = (has(["%f", "%u"]), has(["%F", "%U"]));
    let build = |files: &[PathBuf]| {
        let mut command: Vec<PathBuf> = Vec::new();
        for word in &words {
            match word.as_str() {
                "%F" | "%f" => command.extend(files.iter().cloned()),
                "%U" | "%u" => command.extend(files.iter().map(|file| address(file).into())),
                "%c" => command.push(name.into()),
                "%k" => command.push(entry.into()),
                // (Others say nothing about the files.)
                word if word.len() == 2 && word.starts_with('%') && word != "%%" => {}
                word => command.push(word.replace("%%", "%").into()),
            }
        }
        if !one && !many {
            command.extend(files.iter().cloned());
        }
        command
    };
    if one && !many {
        files.chunks(1).map(build).collect()
    } else {
        vec![build(files)]
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::{of_entry, Program};
    use crate::decode;
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::{env, io};

    /// Those of the user first: they stand before the ones of the system with the same name.
    fn folders() -> Vec<PathBuf> {
        let home = env::home_dir().unwrap_or_default();
        let own = env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
        let shared = env::var_os("XDG_DATA_DIRS").filter(|text| !text.is_empty());
        let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut all = vec![own.clone()];
        all.extend(env::split_paths(&shared));
        all.extend([own.join("flatpak/exports/share"), "/var/lib/flatpak/exports/share".into()]);
        let mut seen = HashSet::new();
        all.into_iter()
            .map(|folder| folder.join("applications"))
            .filter(|one| seen.insert(one.clone()))
            .collect()
    }

    fn languages() -> Vec<String> {
        let texts =
            ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].map(|name| env::var(name).unwrap_or_default());
        let mut all = Vec::new();
        for text in texts.iter().flat_map(|text| text.split(':')) {
            let text = text.split(['.', '@']).next().unwrap_or_default();
            if !["", "C", "POSIX"].contains(&text) {
                all.extend([text.to_string(), text.split('_').next().unwrap_or_default().to_string()]);
            }
        }
        all
    }

    fn walk(folder: &Path, before: &str, found: &mut Vec<(String, PathBuf)>) {
        for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (one.path(), one.file_name().to_string_lossy().into_owned());
            if path.is_dir() {
                walk(&path, &format!("{before}{name}-"), found);
            } else if name.ends_with(".desktop") {
                found.push((format!("{before}{name}"), path));
            }
        }
    }

    pub fn all(file: &Path) -> Vec<Program> {
        let sort = if decode::is_video(file) { "video" } else { "image" };
        let (languages, mut seen, mut all) = (languages(), HashSet::new(), Vec::new());
        for folder in folders() {
            let mut entries = Vec::new();
            walk(&folder, "", &mut entries);
            for (id, path) in entries {
                if seen.insert(id.clone()) {
                    let text = std::fs::read(&path).unwrap_or_default();
                    all.extend(of_entry(&id, &path, &String::from_utf8_lossy(&text), sort, &languages));
                }
            }
        }
        all
    }

    pub fn start(_id: &str, _files: &[PathBuf]) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Windows does not say which programs are for editing.
#[cfg(windows)]
const EDITORS: [&str; 16] = [
    "mspaint",
    "paint",
    "photoshop",
    "affinity",
    "photocraft",
    "inkscape",
    "darktable",
    "rawtherapee",
    "lightroom",
    "capture one",
    "corel",
    "digikam",
    "kdenlive",
    "shotcut",
    "davinci",
    "premiere",
];

#[cfg(windows)]
mod system {
    use super::{How, Program, EDITORS};
    use std::io;
    use std::path::{Path, PathBuf};
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, IDataObject, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        BHID_DataObject, IAssocHandler, IShellItem, SHAssocEnumHandlers, SHCreateItemFromParsingName,
        ASSOC_FILTER_NONE,
    };

    fn text(given: windows::core::Result<PWSTR>) -> String {
        let Ok(given) = given else { return String::new() };
        // SAFETY: the system has given a text that ends with a zero; it is copied and given back once.
        unsafe {
            let text = given.to_string().unwrap_or_default();
            CoTaskMemFree(Some(given.0 as *const _));
            text
        }
    }

    fn handlers(ending: &str) -> Vec<IAssocHandler> {
        // SAFETY: a plain call for this thread; when it was made before, it says so and nothing changes.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut all = Vec::new();
        // SAFETY: the text lives as long as the call; the interfaces count their own users.
        let Ok(list) = (unsafe { SHAssocEnumHandlers(&HSTRING::from(ending), ASSOC_FILTER_NONE) }) else {
            return all;
        };
        loop {
            let mut next = [None];
            // SAFETY: there is room for the one that is asked for.
            if unsafe { list.Next(&mut next, None) }.is_err() {
                return all;
            }
            match next {
                [Some(one)] => all.push(one),
                [None] => return all,
            }
        }
    }

    pub fn all(file: &Path) -> Vec<Program> {
        let ending = format!(".{}", file.extension().unwrap_or_default().to_string_lossy());
        let program = |one: &IAssocHandler| {
            // SAFETY: plain questions to a living interface.
            let (id, name) = unsafe { (text(one.GetName()), text(one.GetUIName())) };
            let program = PathBuf::from(&id);
            let words = format!("{name} {}", program.file_stem().unwrap_or_default().to_string_lossy())
                .to_lowercase();
            let how =
                if program.is_absolute() && program.is_file() { How::File(program) } else { How::System };
            let edits = EDITORS.iter().any(|known| words.contains(known));
            (!id.is_empty() && !name.is_empty()).then_some(Program { id, name, edits, how })
        };
        handlers(&ending).iter().filter_map(program).collect()
    }

    pub fn start(id: &str, files: &[PathBuf]) -> io::Result<()> {
        for file in files {
            let ending = format!(".{}", file.extension().unwrap_or_default().to_string_lossy());
            // SAFETY: as above.
            let same = |one: &IAssocHandler| text(unsafe { one.GetName() }) == id;
            let handler = handlers(&ending).into_iter().find(same).ok_or(io::ErrorKind::NotFound)?;
            let file = std::path::absolute(file)?;
            // SAFETY: the name lives as long as the call; the interfaces count their own users.
            let went = unsafe {
                SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(file.as_os_str()), None)
                    .and_then(|item| item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
                    .and_then(|data| handler.Invoke(&data))
            };
            went.map_err(io::Error::other)?;
        }
        Ok(())
    }
}

/// The list of Windows itself, which can also remember a choice.
#[cfg(windows)]
pub fn ask_the_system(file: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHOpenWithDialog, OAIF_EXEC, OPENASINFO};
    // (0x800704C7: closed without choosing.)
    const CANCELLED: i32 = 0x8007_04C7_u32 as i32;
    let file: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    let info = OPENASINFO { pcszFile: file.as_ptr(), pcszClass: std::ptr::null(), oaifInFlags: OAIF_EXEC };
    // SAFETY: `file` and `info` live until the dialog is closed; it needs no owner.
    let result = unsafe { SHOpenWithDialog(std::ptr::null_mut(), &info) };
    if result < 0 && result != CANCELLED {
        return Err(io::Error::from_raw_os_error(result));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod system {
    use super::{How, Program};
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// (Asked with the scripting of the system; without it an own library would be needed.)
    const ASK: &str = "ObjC.import('AppKit'); function run(a) { \
        const all = $.NSWorkspace.sharedWorkspace.URLsForApplicationsToOpenURL($.NSURL.fileURLWithPath(a[0])); \
        return Array.from({ length: all.count }, (_, i) => all.objectAtIndex(i).path.js).join('\\n'); }";

    pub fn all(file: &Path) -> Vec<Program> {
        let said = Command::new("osascript").args(["-l", "JavaScript", "-e", ASK]).arg(file).output();
        let said = said.map(|said| String::from_utf8_lossy(&said.stdout).into_owned()).unwrap_or_default();
        let program = |line: &str| {
            let name = Path::new(line).file_stem()?.to_string_lossy().into_owned();
            let words = name.to_lowercase();
            let known =
                ["gimp", "krita", "photoshop", "affinity", "pixelmator", "inkscape", "darktable", "imovie"];
            let edits = known.iter().any(|known| words.contains(known));
            Some(Program { id: line.into(), name, edits, how: How::App })
        };
        said.lines().filter_map(program).collect()
    }

    pub fn start(id: &str, files: &[PathBuf]) -> io::Result<()> {
        let mut command = vec![PathBuf::from("-a"), id.into()];
        command.extend(files.iter().cloned());
        crate::start::open_with(Path::new("open"), &command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIMP: &str = "[Desktop Entry]\nType=Application\nName=GNU Image Manipulation Program\nName[hu]=GIMP képszerkesztő\n\
        Exec=/usr/bin/gimp-3.0 --new %U\nMimeType=image/bmp;image/jpeg;\nCategories=Graphics;2DGraphics;RasterGraphics;\n\
        # Name=no\n[Desktop Action x]\nName=other\n";

    fn read(id: &str, text: &str, sort: &str) -> Option<Program> {
        of_entry(id, Path::new("/x.desktop"), text, sort, &["hu_HU".into(), "hu".into()])
    }

    #[test]
    fn entries_of_the_start_menu() {
        let gimp = read("gimp.desktop", GIMP, "image").unwrap();
        assert!(gimp.name == "GIMP képszerkesztő" && gimp.edits);
        assert!(read("gimp.desktop", GIMP, "video").is_none());
        for (with, there) in [("Hidden=true", false), ("Terminal=true", false), ("NoDisplay=true", true)] {
            let text = GIMP.replace("Type=Application", &format!("Type=Application\n{with}"));
            assert_eq!(read("x", &text, "image").is_some(), there, "{with}");
        }
        // One that only shows, although it is among the graphics.
        let viewer = GIMP
            .replace("RasterGraphics;", "RasterGraphics;Viewer;X")
            .replace("Type=App", "X-Flatpak=a\nType=App");
        let viewer = read("org.kde.gwenview.desktop", &viewer, "image").unwrap();
        assert!(!viewer.edits && viewer.name.ends_with("(Flatpak)"));
        for (name, fits) in
            [("gimp", true), ("GIMP", true), ("gimp-3.0", true), ("krita", false), ("", false)]
        {
            assert_eq!(gimp.fits(name), fits, "{name}");
        }
    }

    #[test]
    fn commands_with_files() {
        let files = [PathBuf::from("/a b/ő.jpg"), PathBuf::from("/c.png")];
        let made = |exec: &str| -> Vec<Vec<String>> {
            let all = commands(exec, "Name", Path::new("/e.desktop"), &files);
            all.iter()
                .map(|one| one.iter().map(|word| word.to_string_lossy().into_owned()).collect())
                .collect()
        };
        assert_eq!(made("gimp %F"), [["gimp", "/a b/ő.jpg", "/c.png"]]);
        assert_eq!(made("gimp %U"), [["gimp", "file:///a%20b/%C5%91.jpg", "file:///c.png"]]);
        // One program for each file.
        assert_eq!(
            made("\"/opt/my view\" -x %f"),
            [["/opt/my view", "-x", "/a b/ő.jpg"], ["/opt/my view", "-x", "/c.png"]]
        );
        assert_eq!(
            made("run --icon %i 100%% \"%k\""),
            [["run", "--icon", "100%", "/e.desktop", "/a b/ő.jpg", "/c.png"]]
        );
        assert_eq!(words(r#"a "b \"c\"" 'd "e' f\ g """#), ["a", r#"b "c""#, r#"d "e"#, "f g", ""]);
    }

    #[test]
    fn a_name_in_the_settings() {
        let list = [
            read("gimp.desktop", GIMP, "image").unwrap(),
            Program::of_file(Path::new("/v/viewer"), "Viewer"),
        ];
        assert_eq!(named("gimp", &list), list[0]);
        assert_eq!(named(" GIMP képszerkesztő ", &list), list[0]);
        assert_eq!(named("Viewer", &list), list[1]);
        // A file is a file, and what nobody knows is left to the system.
        assert_eq!(named("/usr/bin/gimp", &list).file(), Some(Path::new("/usr/bin/gimp")));
        assert_eq!(named("something", &list).file(), Some(Path::new("something")));
    }
}
