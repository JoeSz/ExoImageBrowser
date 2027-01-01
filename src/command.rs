// What the program does without a window: --search prints the pictures the index knows, --index-only brings the index
// up to date and ends (for a timer, or before a search), --integrate makes the entry in the start menu.

use crate::app::{describe_file, index_file, language, real, store, watched};
use crate::dirs::{self, Entry};
use crate::index::keeper::{self, Order, Phase, Plan, Status};
use crate::index::query::{self, Field};
use crate::index::words::Language;
use crate::index::{Index, Search};
use crate::integrate;
use crate::keeps;
use crate::settings::Settings;
use exocommon::storage::{Kind, Storage};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::mpsc::channel;

/// On a screen not more than so many, if nothing else is said (as photo-describe does).
const ON_SCREEN: usize = 50;

/// What `main` ends with.
pub const FOUND: i32 = 0;
pub const NOTHING: i32 = 1;
pub const FAILED: i32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    pub search: Search,
    /// 0: all.
    pub limit: Option<usize>,
    /// In the window instead of here.
    pub open: bool,
    /// A zero after each path instead of a new line, for xargs -0.
    pub zero: bool,
}

/// The arguments of --search, as the shell gives them: each one is a condition. It has taken away the quotation marks of
/// place:"Lake Balaton"; here they come back.
pub fn wish(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Wish, String> {
    let mut wish = Wish::default();
    let mut words = Vec::new();
    let mut only_words = false;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            _ if only_words => words.push(condition(&text)),
            "--" => only_words = true,
            "--search" => {}
            "--open" => wish.open = true,
            "--null" => wish.zero = true,
            "--limit" => {
                let number = args.next().and_then(|number| number.to_str()?.parse().ok());
                wish.limit = Some(number.ok_or(text)?);
            }
            "--in" => {
                let folder = PathBuf::from(args.next().ok_or(text)?);
                wish.search.folder = Some(std::path::absolute(&folder).unwrap_or(folder));
            }
            _ if text.starts_with("--") => return Err(text),
            _ => words.push(condition(&text)),
        }
    }
    wish.search.text = words.join(" ").trim().to_string();
    if wish.search.text.is_empty() && wish.search.folder.is_none() {
        return Err("--search".into());
    }
    Ok(wish)
}

fn condition(arg: &str) -> String {
    const LONG: [Field; 9] = [
        Field::Tag,
        Field::Category,
        Field::Kind,
        Field::Issue,
        Field::Place,
        Field::Country,
        Field::Text,
        Field::Camera,
        Field::Folder,
    ];
    let whole = || {
        let (name, value) = arg.split_once(':')?;
        let plain = !arg.contains('"') && !value.contains(':') && value.trim().contains(' ');
        let field = query::parse(&format!("{name}:x")).first()?.field?;
        (plain && !name.contains(' ') && LONG.contains(&field))
            .then(|| format!("{name}:\"{}\"", value.trim()))
    };
    whole().unwrap_or_else(|| arg.to_string())
}

/// The few texts of the command line.
#[derive(Clone, Copy)]
struct Texts(Language);

impl Texts {
    fn of(settings: &Settings) -> Texts {
        Texts(Language::of(&language(settings.language.as_deref())))
    }

    fn pick(self, hu: &'static str, de: &'static str, en: &'static str) -> &'static str {
        match self.0 {
            Language::Hu => hu,
            Language::De => de,
            Language::En => en,
        }
    }

    fn empty(self) -> &'static str {
        self.pick(
            "Az index még üres. Ez elkészíti: exoimagebrowser --index-only",
            "Der Index ist noch leer. So wird er erstellt: exoimagebrowser --index-only",
            "The index is still empty. This makes it: exoimagebrowser --index-only",
        )
    }

    fn growing(self, done: usize, all: usize) -> String {
        let text = self.pick(
            "Az index még nem teljes ({done} / {all} kép), lehet, hogy több is van.",
            "Der Index ist noch nicht vollständig ({done} / {all} Bilder), vielleicht gibt es mehr.",
            "The index is not complete yet ({done} / {all} pictures), there may be more.",
        );
        text.replace("{done}", &done.to_string()).replace("{all}", &all.to_string())
    }

    fn count(self, n: usize) -> String {
        format!(
            "{n} {}",
            self.pick(
                "kép",
                if n == 1 { "Bild" } else { "Bilder" },
                if n == 1 { "picture" } else { "pictures" }
            )
        )
    }

    fn some(self, shown: usize, all: usize) -> String {
        let text = self.pick(
            "{shown} / {all} kép (mind: --limit 0)",
            "{shown} von {all} Bildern (alle: --limit 0)",
            "{shown} of {all} pictures (all: --limit 0)",
        );
        text.replace("{shown}", &shown.to_string()).replace("{all}", &all.to_string())
    }

    fn nothing(self) -> &'static str {
        self.pick("Nincs ilyen kép.", "Kein solches Bild.", "There is no such picture.")
    }

    /// Of the line in the menu of folders (Windows).
    fn open_with(self) -> &'static str {
        self.pick(
            "Megnyitás az ExoImageBrowserrel",
            "Mit ExoImageBrowser öffnen",
            "Open with ExoImageBrowser",
        )
    }

    fn integrated(self, on: bool) -> &'static str {
        if on {
            self.pick("Bekerült a menübe.", "Im Menü eingetragen.", "It is in the menu now.")
        } else {
            self.pick("Kikerült a menüből.", "Aus dem Menü entfernt.", "It is not in the menu any more.")
        }
    }

    fn no_menu(self) -> &'static str {
        self.pick(
            "Ezen a rendszeren nincs rá szükség.",
            "Auf diesem System ist das nicht nötig.",
            "This system does not need it.",
        )
    }

    fn no_folders(self) -> &'static str {
        self.pick(
            "Egy mappa sincs felvéve az indexbe (Beállítások → Index).",
            "Kein Ordner ist im Index (Einstellungen → Index).",
            "No folder is in the index (Settings → Index).",
        )
    }

    fn missing(self) -> &'static str {
        self.pick(
            "Most nem érhető el, a képei az indexben maradnak:",
            "Jetzt nicht erreichbar, die Bilder bleiben im Index:",
            "Not there now, its pictures stay in the index:",
        )
    }

    fn ready(self, all: usize) -> String {
        format!(
            "{} {}",
            self.pick("Az index kész:", "Der Index ist fertig:", "The index is ready:"),
            self.count(all)
        )
    }

    fn step(self, status: &Status) -> String {
        let (what, done) = match status.phase {
            Phase::Reading => (self.pick("Adatok", "Daten", "Data"), status.done),
            Phase::Printing => (self.pick("Hasonlók", "Ähnliche", "Similar ones"), status.printed),
            _ => return format!("{}: {}", self.pick("Mappák", "Ordner", "Folders"), status.folder.display()),
        };
        format!("{what}: {done} / {}", status.all)
    }

    fn wrong(self, option: &str) -> String {
        let text = self.pick("Ezt nem értem: {}", "Das ist nicht klar: {}", "This is not clear: {}");
        text.replace("{}", option)
    }

    fn help(self) -> &'static str {
        self.pick(
            "exoimagebrowser [MAPPA | KÉP]            megnyitja az ablakot
exoimagebrowser --select KÉP             a már nyitott ablakban ugrik a képre
exoimagebrowser --search FELTÉTEL...     keres az indexben, és kiírja a képeket; ugyanúgy, mint a keresőmező:
                                         kutya  év:2024  hely:\"Lake Balaton\"  -tag:tenger  csillag:4+
    --in MAPPA                           csak ebben a mappában és az almappáiban
    --limit N                            legfeljebb N kép (0: mind; képernyőn alapból 50)
    --open                               az eredmény a program ablakában
    --null                               az útvonalak után nulla bájt (xargs -0)
exoimagebrowser --index-only             frissíti az indexet, aztán kilép
exoimagebrowser --integrate              felveszi a programot a menübe (Linux, Windows)
exoimagebrowser --remove-integration     kiveszi onnan
exoimagebrowser --version

Kilépési kód: 0 van találat, 1 nincs, 2 hiba.",
            "exoimagebrowser [ORDNER | BILD]          öffnet das Fenster
exoimagebrowser --select BILD            springt im offenen Fenster zu diesem Bild
exoimagebrowser --search BEDINGUNG...    sucht im Index und gibt die Bilder aus; wie im Suchfeld:
                                         Hund  jahr:2024  ort:\"Lake Balaton\"  -tag:Meer  sterne:4+
    --in ORDNER                          nur in diesem Ordner und seinen Unterordnern
    --limit N                            höchstens N Bilder (0: alle; auf dem Bildschirm sonst 50)
    --open                               das Ergebnis im Fenster des Programms
    --null                               nach jedem Pfad ein Null-Byte (xargs -0)
exoimagebrowser --index-only             bringt den Index auf den neuesten Stand und endet
exoimagebrowser --integrate              trägt das Programm im Menü ein (Linux, Windows)
exoimagebrowser --remove-integration     entfernt es dort wieder
exoimagebrowser --version

Rückgabewert: 0 gefunden, 1 nichts gefunden, 2 Fehler.",
            "exoimagebrowser [FOLDER | PICTURE]       opens the window
exoimagebrowser --select PICTURE         goes to this picture in the window that is open
exoimagebrowser --search CONDITION...    searches the index and prints the pictures; as in the search field:
                                         dog  year:2024  place:\"Lake Balaton\"  -tag:sea  stars:4+
    --in FOLDER                          only in this folder and those inside
    --limit N                            at most N pictures (0: all; on a screen otherwise 50)
    --open                               the result in the window of the program
    --null                               a zero after each path (xargs -0)
exoimagebrowser --index-only             brings the index up to date and ends
exoimagebrowser --integrate              puts the program into the menu (Linux, Windows)
exoimagebrowser --remove-integration     takes it out again
exoimagebrowser --version

Exit code: 0 found, 1 nothing found, 2 an error.",
        )
    }
}

pub fn help(keeps: &Storage) -> &'static str {
    Texts::of(&keeps::settings(keeps)).help()
}

pub fn wrong(keeps: &Storage, option: &str) -> String {
    let texts = Texts::of(&keeps::settings(keeps));
    format!("exoimagebrowser: {}\n\n{}", texts.wrong(option), texts.help())
}

/// Prints the paths to `out` and everything else to `notes`; `screen`: somebody reads it, no other program.
pub fn search(keeps: &Storage, wish: &Wish, screen: bool, out: &mut dyn Write, notes: &mut dyn Write) -> i32 {
    let settings = keeps::settings(keeps);
    // (Some files are read by a plugin.)
    crate::plugins::use_these(&keeps.file(Kind::Settings, "plugins"), crate::plugins::switched(&settings));
    let texts = Texts::of(&settings);
    match print_found(keeps, &settings, texts, wish, screen, out, notes) {
        Ok(code) => code,
        Err(Failed::Reader) => FOUND,
        Err(Failed::Index(error)) => {
            let _ = writeln!(notes, "exoimagebrowser: {error}");
            FAILED
        }
    }
}

enum Failed {
    /// Nobody reads any more (`| head`): that is no failure.
    Reader,
    Index(rusqlite::Error),
}

impl From<io::Error> for Failed {
    fn from(_: io::Error) -> Failed {
        Failed::Reader
    }
}

impl From<rusqlite::Error> for Failed {
    fn from(error: rusqlite::Error) -> Failed {
        Failed::Index(error)
    }
}

fn print_found(
    keeps: &Storage,
    settings: &Settings,
    texts: Texts,
    wish: &Wish,
    screen: bool,
    out: &mut dyn Write,
    notes: &mut dyn Write,
) -> Result<i32, Failed> {
    let index = Index::open(&index_file(settings, keeps), describe_file(settings).as_deref())?;
    let (done, all) = index.progress()?;
    if all == 0 {
        writeln!(notes, "{}", texts.empty())?;
        return Ok(FAILED);
    }
    // (The index knows the folders under their real names.)
    let folder = wish.search.folder.as_deref().map(real);
    let mut files = index.find(&Search { folder, text: wish.search.text.clone() })?.files;
    dirs::sort(&mut files, dirs::Sort::Name, false);
    files.sort_by(|a, b| a.path.parent().cmp(&b.path.parent()));
    let most = match wish.limit {
        Some(0) => usize::MAX,
        Some(limit) => limit,
        None if screen => ON_SCREEN,
        None => usize::MAX,
    };
    for Entry { path, .. } in files.iter().take(most) {
        write!(out, "{}{}", path.display(), if wish.zero { '\0' } else { '\n' })?;
        // (Another program only wants the paths.)
        if let Some(text) = index.description(path)?.filter(|_| screen && !wish.zero) {
            writeln!(out, "   {}", text.split_whitespace().collect::<Vec<_>>().join(" "))?;
        }
    }
    out.flush()?;
    if done < all {
        writeln!(notes, "{}", texts.growing(done, all))?;
    }
    match files.len() {
        0 => writeln!(notes, "{}", texts.nothing())?,
        n if n > most => writeln!(notes, "{}", texts.some(most, n))?,
        n => writeln!(notes, "{}", texts.count(n))?,
    }
    Ok(if files.is_empty() { NOTHING } else { FOUND })
}

/// Goes through the watched folders as the window does; `screen`: says all the time where it is.
pub fn index_only(keeps: &Storage, screen: bool, notes: &mut dyn Write) -> i32 {
    let settings = keeps::settings(keeps);
    // (Some files are read by a plugin.)
    crate::plugins::use_these(&keeps.file(Kind::Settings, "plugins"), crate::plugins::switched(&settings));
    let texts = Texts::of(&settings);
    let folders: Vec<PathBuf> = watched(&settings).iter().map(|folder| real(folder)).collect();
    if folders.is_empty() {
        let _ = writeln!(notes, "{}", texts.no_folders());
        return FAILED;
    }
    crate::video::use_tools(settings.ffmpeg.as_deref());
    let (tell, told) = channel();
    let orders = keeper::start(Default::default(), store(keeps), move |status| {
        let _ = tell.send(status);
    });
    let file = index_file(&settings, keeps);
    let _ = orders.send(Order::Plan(Plan { file, folders, exclude: settings.exclude.clone() }));
    let mut last = Status::default();
    // (The first word comes before it has read the order: "nothing to do".)
    for status in told.iter().skip(1) {
        last = status;
        if last.phase == Phase::Idle {
            break;
        }
        if screen {
            // (Over the line before: a long path would leave its end behind.)
            let line: String = texts.step(&last).chars().take(78).collect();
            let _ = write!(notes, "\r{line:<78}").and_then(|()| notes.flush());
        }
    }
    if screen {
        let _ = write!(notes, "\r{:78}\r", "");
    }
    for folder in &last.missing {
        let _ = writeln!(notes, "{} {}", texts.missing(), folder.display());
    }
    if !last.error.is_empty() {
        let _ = writeln!(notes, "exoimagebrowser: {}", last.error);
        return FAILED;
    }
    let _ = writeln!(notes, "{}", texts.ready(last.all));
    FOUND
}

/// Makes the entry in the start menu for this program file, or for the picture that is chosen now.
pub fn install(settings: &Settings) -> io::Result<()> {
    let label = Texts::of(settings).open_with();
    integrate::install(&integrate::program_file(), settings.icon, label)
}

/// --integrate, --remove-integration
pub fn integrate(keeps: &Storage, on: bool, notes: &mut dyn Write) -> i32 {
    let settings = keeps::settings(keeps);
    let texts = Texts::of(&settings);
    if !integrate::available() {
        let _ = writeln!(notes, "{}", texts.no_menu());
        return FAILED;
    }
    let done = if on { install(&settings) } else { integrate::remove() };
    let _ = match &done {
        Ok(()) => writeln!(notes, "{}", texts.integrated(on)),
        Err(error) => writeln!(notes, "exoimagebrowser: {error}"),
    };
    if done.is_ok() {
        FOUND
    } else {
        FAILED
    }
}

/// A program with windows has no text output on Windows: it is that of the console it was started from. (One that goes
/// into a file or another program is there already.)
pub fn use_console() {
    #[cfg(windows)]
    // SAFETY: plain calls without pointers; without a console nothing happens.
    unsafe {
        use windows_sys::Win32::System::Console::{
            AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
        };
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        if out.is_null() || out == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use std::ffi::OsString;

    fn wish_of(args: &[&str]) -> Result<Wish, String> {
        wish(args.iter().map(OsString::from))
    }

    #[test]
    fn every_argument_is_a_condition() {
        let text = |args: &[&str]| wish_of(args).unwrap().search.text;
        assert_eq!(text(&["--search", "kutya", "év:2024", "-tag:tenger"]), "kutya év:2024 -tag:tenger");
        assert_eq!(text(&["--search", "hely:Lake Balaton", "kutya"]), "hely:\"Lake Balaton\" kutya");
        assert_eq!(text(&["--search", "-place:Lake Balaton"]), "-place:\"Lake Balaton\"");
        // The whole search as one argument, as it stands in the field.
        for whole in ["év:2024 kutya", "place:\"Lake Balaton\" dog", "tag:dog year:2024", "hűvös reggel"] {
            assert_eq!(text(&["--search", whole]), whole);
        }
        assert_eq!(text(&["--search", "--", "--open"]), "--open");
        let folder = std::env::temp_dir();
        let all =
            wish_of(&["--search", "x", "--in", folder.to_str().unwrap(), "--limit", "7", "--open", "--null"]);
        let search = Search { folder: Some(folder), text: "x".into() };
        assert_eq!(all, Ok(Wish { search, limit: Some(7), open: true, zero: true }));
        for (args, wrong) in [
            (&["--search"][..], "--search"),
            (&["--search", "x", "--limit", "many"], "--limit"),
            (&["--search", "x", "--in"], "--in"),
            (&["--search", "x", "--opne"], "--opne"),
        ] {
            assert_eq!(wish_of(args), Err(wrong.to_string()));
        }
    }

    #[test]
    fn the_index_is_made_and_searched_without_a_window() {
        let dir = Temp::new();
        let data = dir.path("data");
        let said = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        let find = |args: &[&str], screen: bool| {
            let (mut out, mut notes) = (Vec::new(), Vec::new());
            let code = search(&keeps::in_one(&data), &wish_of(args).unwrap(), screen, &mut out, &mut notes);
            (code, said(out), said(notes))
        };
        let index = || {
            let mut notes = Vec::new();
            (index_only(&keeps::in_one(&data), false, &mut notes), said(notes))
        };
        for name in ["b/dog 10.png", "b/dog 9.png", "a/dog.png", "a/sea.png"] {
            let path = dir.file(&format!("pictures/{name}"), b"");
            image::RgbImage::from_pixel(12, 8, image::Rgb([9, 9, 9])).save(path).unwrap();
        }
        let settings = |folders: Vec<PathBuf>| Settings {
            language: Some("en".into()),
            watched: Some(folders),
            // (None that is really there.)
            describe_file: Some(dir.path("none.db")),
            ..Settings::default()
        };
        settings(vec![]).save(&data).unwrap();
        assert_eq!(index().0, FAILED, "no folder");
        settings(vec![dir.path("pictures"), dir.path("away")]).save(&data).unwrap();
        let (code, _, notes) = find(&["--search", "dog"], false);
        assert!(code == FAILED && notes.contains("--index-only"), "{notes}");
        let (code, notes) = index();
        assert!(code == FOUND && notes.ends_with("The index is ready: 4 pictures\n"), "{notes}");
        assert!(notes.contains("away"), "{notes}");
        // Folder after folder, 9 before 10; nothing but the paths.
        let root = real(&dir.path("pictures"));
        let lines = |names: &[&str]| {
            names.iter().map(|name| format!("{}\n", root.join(name).display())).collect::<String>()
        };
        let all = lines(&["a/dog.png", "b/dog 9.png", "b/dog 10.png"]);
        assert_eq!(find(&["--search", "dog"], false), (FOUND, all, "3 pictures\n".into()));
        let folder = dir.path("pictures/b");
        let below = ["--search", "dog", "--in", folder.to_str().unwrap()];
        assert_eq!(find(&below, true).1, lines(&["b/dog 9.png", "b/dog 10.png"]));
        let (_, out, notes) = find(&["--search", "dog", "--limit", "1", "--null"], true);
        assert_eq!(out, format!("{}\0", root.join("a/dog.png").display()));
        assert_eq!(notes, "1 of 3 pictures (all: --limit 0)\n");
        assert_eq!(find(&["--search", "cat"], false).0, NOTHING);
        // Once more: what has changed in between.
        std::fs::remove_file(dir.path("pictures/a/dog.png")).unwrap();
        assert!(index().1.ends_with("3 pictures\n"));
        assert_eq!(find(&["--search", "dog"], false).2, "2 pictures\n");
    }
}
