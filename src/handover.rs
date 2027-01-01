// "--select PICTURE" and "--search ... --open" go to the window that already runs: the first program listens, a later one
// hands over what is wanted and ends. Linux and Mac: a socket in a folder only the user can reach. Windows: a port on 127.0.0.1, and a random
// word in a file of the user, so that nobody else is listened to.
// A message is the word, a zero, and the path (nothing: only "are you there?"); the answer is "ok". For a search there is
// a question mark, its text, a zero and the folder (nothing: everywhere) instead of the path.
// Started once more: an exclamation mark and the folder it shall open, or a plus sign and the picture. The answer is "up" when only one instance is
// wanted, or when the program is only an icon beside the clock: then its window comes. "no": the new one opens a window of its own.

use crate::index::Search;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const LONGEST: u64 = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(2);

/// The window of this program is closed, only its icon is left.
static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Only one instance is wanted (a setting).
static ALONE: AtomicBool = AtomicBool::new(false);

pub fn alone(only_one: bool) {
    ALONE.store(only_one, Ordering::Release);
}

pub fn hide(hidden: bool) {
    HIDDEN.store(hidden, Ordering::Release);
}

pub fn is_hidden() -> bool {
    HIDDEN.load(Ordering::Acquire)
}

/// What the window shall show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    Picture(PathBuf),
    Search(Search),
    /// Itself, if it was closed; with this folder.
    Window(Option<PathBuf>),
}

impl Wanted {
    fn message(&self) -> Vec<u8> {
        match self {
            Wanted::Picture(picture) => picture.as_os_str().as_encoded_bytes().to_vec(),
            Wanted::Search(search) => {
                let folder = search.folder.as_deref().map_or(&[][..], |f| f.as_os_str().as_encoded_bytes());
                [b"?", search.text.replace('\0', "").as_bytes(), &[0], folder].concat()
            }
            Wanted::Window(folder) => {
                let folder = folder.as_deref().map_or(&[][..], |f| f.as_os_str().as_encoded_bytes());
                [b"!", folder].concat()
            }
        }
    }

    /// (A path that is not whole is nothing: it would depend on the folder this program was started in.)
    fn read(message: &[u8]) -> Option<Wanted> {
        let path = |bytes: &[u8]| imp::path_of(bytes).filter(|path| path.is_absolute());
        if let Some(folder) = message.strip_prefix(b"!") {
            return Some(Wanted::Window(path(folder)));
        }
        if let Some(picture) = message.strip_prefix(b"+") {
            return path(picture).map(Wanted::Picture);
        }
        let Some(search) = message.strip_prefix(b"?") else { return path(message).map(Wanted::Picture) };
        let zero = search.iter().position(|byte| *byte == 0)?;
        let text = String::from_utf8(search[..zero].to_vec()).ok()?;
        let folder = &search[zero + 1..];
        let folder = if folder.is_empty() { None } else { Some(path(folder)?) };
        Some(Wanted::Search(Search { folder, text }))
    }
}

/// True: a running window has taken it.
pub fn hand_over(wanted: &Wanted) -> bool {
    hand_over_in(&place(), &wanted.message())
}

/// True: there is one already that takes this start, and its window comes.
pub fn call_back(folder: Option<&Path>, picture: Option<&Path>) -> bool {
    let whole = |path: Option<&Path>| path.and_then(|path| std::path::absolute(path).ok());
    let message = match whole(picture) {
        Some(picture) => started_with(&picture),
        None => Wanted::Window(whole(folder)).message(),
    };
    answer_in(&place(), &message).as_deref() == Some("up")
}

/// Not like `Wanted::Picture`, which is always taken: "--select" means the window that is there.
fn started_with(picture: &Path) -> Vec<u8> {
    [b"+", picture.as_os_str().as_encoded_bytes()].concat()
}

/// `on_wanted` is called from the background. When another window listens already, this one does not (false).
pub fn listen(on_wanted: impl Fn(Wanted) + Send + 'static) -> bool {
    let open = || !is_hidden() && !ALONE.load(Ordering::Acquire);
    listen_in(&place(), open, on_wanted)
}

/// A window that runs answers, also one of an older version.
pub fn is_there() -> bool {
    hand_over_in(&place(), b"")
}

/// Nobody is called here any more: this program ends, and starts again. Only for the one that listens.
pub fn end() {
    imp::forget(&place());
}

/// (Not with the settings: it is there only while the program runs, and versions that know nothing of each other meet here.)
fn place() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    set("EXOIMAGEBROWSER_DATA")
        .or_else(|| set("XDG_RUNTIME_DIR").filter(|_| cfg!(unix)))
        .unwrap_or_else(crate::keeps::old_user_folder)
}

fn hand_over_in(dir: &Path, message: &[u8]) -> bool {
    answer_in(dir, message).as_deref() == Some("ok")
}

fn answer_in(dir: &Path, message: &[u8]) -> Option<String> {
    let (mut stream, word) = imp::connect(dir)?;
    let message = [word.as_bytes(), &[0], message].concat();
    let mut answer = String::new();
    let sent = stream.write_all(&message).and_then(|()| imp::end_of_message(&stream));
    (sent.is_ok() && (&mut stream).take(2).read_to_string(&mut answer).is_ok()).then_some(answer)
}

/// `open`: whether somebody who starts the program once more gets a window of their own.
fn listen_in(
    dir: &Path,
    open: impl Fn() -> bool + Send + 'static,
    on_wanted: impl Fn(Wanted) + Send + 'static,
) -> bool {
    if hand_over_in(dir, b"") {
        return false;
    }
    let Some((listener, word)) = imp::bind(dir) else { return false };
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(PATIENCE));
            let mut message = Vec::new();
            if (&mut stream).take(LONGEST).read_to_end(&mut message).is_err() {
                continue;
            }
            let Some(rest) = message.strip_prefix(word.as_bytes()).and_then(|rest| rest.strip_prefix(&[0]))
            else {
                continue;
            };
            let wanted = Wanted::read(rest);
            // (`come` takes the mark away; two starts at once ask for the same window.)
            let started = rest.starts_with(b"!") || rest.starts_with(b"+");
            let open = started && open();
            let answer: &[u8] = match started {
                true if open || wanted.is_none() => b"no",
                true => b"up",
                false => b"ok",
            };
            let _ = stream.write_all(answer);
            if let Some(wanted) = wanted.filter(|_| !open) {
                on_wanted(wanted);
            }
        }
    });
    true
}

#[cfg(unix)]
mod imp {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    fn socket(dir: &Path) -> PathBuf {
        dir.join("exoimagebrowser.sock")
    }

    pub fn connect(dir: &Path) -> Option<(UnixStream, String)> {
        let stream = UnixStream::connect(socket(dir)).ok()?;
        stream.set_read_timeout(Some(super::PATIENCE)).ok()?;
        Some((stream, String::new()))
    }

    pub fn end_of_message(stream: &UnixStream) -> std::io::Result<()> {
        stream.shutdown(std::net::Shutdown::Write)
    }

    pub fn bind(dir: &Path) -> Option<(UnixListener, String)> {
        std::fs::create_dir_all(dir).ok()?;
        // Nobody has answered: left behind by a program that is gone.
        let _ = std::fs::remove_file(socket(dir));
        Some((UnixListener::bind(socket(dir)).ok()?, String::new()))
    }

    pub fn forget(dir: &Path) {
        let _ = std::fs::remove_file(socket(dir));
    }

    pub fn path_of(bytes: &[u8]) -> Option<PathBuf> {
        Some(PathBuf::from(OsStr::from_bytes(bytes)))
    }
}

#[cfg(windows)]
mod imp {
    use ring::rand::{SecureRandom, SystemRandom};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

    fn note(dir: &Path) -> PathBuf {
        dir.join("window.txt")
    }

    pub fn connect(dir: &Path) -> Option<(TcpStream, String)> {
        let text = std::fs::read_to_string(note(dir)).ok()?;
        let (port, word) = text.trim().split_once(' ')?;
        let address = SocketAddr::from(([127, 0, 0, 1], port.parse().ok()?));
        let stream = TcpStream::connect_timeout(&address, Duration::from_millis(400)).ok()?;
        stream.set_read_timeout(Some(super::PATIENCE)).ok()?;
        // The user has just started this program, so it may come to the front; it passes that on.
        // SAFETY: a plain call without pointers.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        Some((stream, word.to_string()))
    }

    pub fn end_of_message(stream: &TcpStream) -> std::io::Result<()> {
        stream.shutdown(std::net::Shutdown::Write)
    }

    pub fn bind(dir: &Path) -> Option<(TcpListener, String)> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        let mut random = [0; 16];
        SystemRandom::new().fill(&mut random).ok()?;
        let word: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(note(dir), format!("{} {word}", listener.local_addr().ok()?.port())).ok()?;
        Some((listener, word))
    }

    pub fn forget(dir: &Path) {
        let _ = std::fs::remove_file(note(dir));
    }

    pub fn path_of(bytes: &[u8]) -> Option<PathBuf> {
        String::from_utf8(bytes.to_vec()).ok().map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_running_window_takes_the_picture() {
        // (A short path: the one of a socket may only have about 100 characters.)
        let dir = std::env::temp_dir().join(format!("exo-hand-{}", std::process::id()));
        let picture = Wanted::Picture(std::env::temp_dir().join("Képek és más\u{a0}.jpg"));
        assert!(!hand_over_in(&dir, &picture.message()), "nobody is there");
        let (tell, told) = channel();
        // (Whether another window may open. In the program: `hide` and `alone`.)
        let several = std::sync::Arc::new(AtomicBool::new(true));
        let open = std::sync::Arc::clone(&several);
        assert!(listen_in(
            &dir,
            move || open.load(Ordering::Acquire),
            move |wanted| tell.send(wanted).unwrap()
        ));
        assert!(hand_over_in(&dir, &picture.message()));
        assert_eq!(told.recv_timeout(PATIENCE).unwrap(), picture);
        // A second window does not take the place of the first, and its question is no picture.
        assert!(!listen_in(&dir, || true, |_| panic!("the first one listens")));
        assert!(hand_over_in(&dir, &picture.message()));
        assert_eq!(told.recv_timeout(PATIENCE).unwrap(), picture);
        assert!(told.try_recv().is_err());
        for folder in [None, Some(std::env::temp_dir())] {
            let search = Wanted::Search(Search { folder, text: "év:2024 \"hűvös reggel\"".into() });
            assert!(hand_over_in(&dir, &search.message()));
            assert_eq!(told.recv_timeout(PATIENCE).unwrap(), search);
        }
        // Started once more: a window of its own, or the one that is there comes, with the folder or the picture.
        let back = Wanted::Window(Some(std::env::temp_dir()));
        let Wanted::Picture(path) = &picture else { unreachable!() };
        for message in [back.message(), started_with(path)] {
            assert_eq!(answer_in(&dir, &message).as_deref(), Some("no"));
        }
        assert!(told.try_recv().is_err());
        several.store(false, Ordering::Release);
        for (message, wanted) in [(back.message(), &back), (started_with(path), &picture)] {
            assert_eq!(answer_in(&dir, &message).as_deref(), Some("up"));
            assert_eq!(&told.recv_timeout(PATIENCE).unwrap(), wanted);
        }
        // (Something that cannot be read is nobody's start.)
        assert_eq!(answer_in(&dir, b"+not whole.jpg").as_deref(), Some("no"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
