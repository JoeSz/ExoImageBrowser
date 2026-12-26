// "--select PICTURE" goes to the window that already runs: the first program listens, a later one hands the picture over
// and ends. Linux and Mac: a socket in a folder only the user can reach. Windows: a port on 127.0.0.1, and a random
// word in a file of the user, so that nobody else is listened to.
// A message is the word, a zero, and the path (nothing: only "are you there?"); the answer is "ok".

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LONGEST: u64 = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(2);

/// True: a running window has taken the picture.
pub fn hand_over(picture: &Path) -> bool {
    hand_over_in(&place(), picture)
}

/// `on_picture` is called from the background. When another window listens already, this one does not.
pub fn listen(on_picture: impl Fn(PathBuf) + Send + 'static) {
    listen_in(&place(), on_picture);
}

fn place() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    set("EXOIMAGEBROWSER_DATA")
        .or_else(|| set("XDG_RUNTIME_DIR").filter(|_| cfg!(unix)))
        .unwrap_or_else(crate::settings::user_folder)
}

fn hand_over_in(dir: &Path, picture: &Path) -> bool {
    let Some((mut stream, word)) = imp::connect(dir) else { return false };
    let path = picture.as_os_str().as_encoded_bytes();
    let message = [word.as_bytes(), &[0], path].concat();
    let mut answer = String::new();
    let sent = stream.write_all(&message).and_then(|()| imp::end_of_message(&stream));
    sent.is_ok() && (&mut stream).take(2).read_to_string(&mut answer).is_ok() && answer == "ok"
}

fn listen_in(dir: &Path, on_picture: impl Fn(PathBuf) + Send + 'static) {
    if hand_over_in(dir, Path::new("")) {
        return;
    }
    let Some((listener, word)) = imp::bind(dir) else { return };
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(PATIENCE));
            let mut message = Vec::new();
            if (&mut stream).take(LONGEST).read_to_end(&mut message).is_err() {
                continue;
            }
            let Some(path) = message.strip_prefix(word.as_bytes()).and_then(|rest| rest.strip_prefix(&[0]))
            else {
                continue;
            };
            let _ = stream.write_all(b"ok");
            if let Some(path) = imp::path_of(path).filter(|path| path.is_absolute()) {
                on_picture(path);
            }
        }
    });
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
        let picture = std::env::temp_dir().join("Képek és más\u{a0}.jpg");
        assert!(!hand_over_in(&dir, &picture), "nobody is there");
        let (tell, told) = channel();
        listen_in(&dir, move |path| tell.send(path).unwrap());
        assert!(hand_over_in(&dir, &picture));
        assert_eq!(told.recv_timeout(PATIENCE).unwrap(), picture);
        // A second window does not take the place of the first, and its question is no picture.
        listen_in(&dir, |_| panic!("the first one listens"));
        assert!(hand_over_in(&dir, &picture));
        assert_eq!(told.recv_timeout(PATIENCE).unwrap(), picture);
        assert!(told.try_recv().is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
