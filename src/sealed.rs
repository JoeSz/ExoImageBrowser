// Encrypted pictures ("photo.jpg.age", the format of age: age-encryption.org/v1, with a password). They are decrypted into the
// memory and nowhere else: no small picture of them goes into a store, nothing about them into the index or a database. The
// passwords are only in the memory, too, until the program ends or the user wants them forgotten. The question for one:
// src/app/sealed.rs. What decrypts is a plugin, "encrypted-pictures": it writes into memory of this program.

use crate::index::details::{self, Details};
use crate::plugins::{self, ENCRYPTED};
use exoimage_core::filetypes::{kind_of, Kind};
use exoimage_core::image_io::{load_data, read_about, with_content, Origin};
use exoimage_core::plugins::messages::FileName;
use exoimage_core::plugins::shared_memory::SharedMemory;
use image::{DynamicImage, RgbaImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

const ENDING: &str = "age";
/// (To write encrypted pictures for the tests.)
#[cfg(test)]
#[path = "../plugins/encrypted-pictures/age.rs"]
#[allow(dead_code)]
mod age;

/// The answer of the plugin.
const WRONG: &str = "wrong password";

// ---------- names ----------

/// "photo.jpg" of "photo.jpg.age"; None: no encrypted picture. (Only the name is looked at.)
pub fn name_inside(path: &Path) -> Option<PathBuf> {
    let ending = path.extension()?;
    let inside = path.with_extension("");
    let picture = matches!(kind_of(&inside), Some(Kind::Image | Kind::Raw));
    (ending.eq_ignore_ascii_case(ENDING) && picture).then_some(inside)
}

pub fn is_sealed(path: &Path) -> bool {
    name_inside(path).is_some()
}

/// The name without its ending; of "photo.jpg.age" that is "photo".
pub fn stem(path: &Path) -> String {
    let inside = name_inside(path);
    inside.as_deref().unwrap_or(path).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The ending of the name, without the dot; "jpg.age" of an encrypted picture.
pub fn ending(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    name.get(stem(path).len() + 1..).unwrap_or_default().to_string()
}

// ---------- passwords ----------

/// (No `Debug`: it must never be printed.)
#[derive(Clone, PartialEq)]
struct Secret {
    password: String,
    /// Empty: none.
    key_file: PathBuf,
}

/// Why a password opens nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    Wrong,
    Failed(String),
}

/// A picture that a password has opened. The slow part does not come a second time.
struct Opened {
    /// As the plugin has said it; None: the file is damaged.
    key: Option<String>,
    changed: Option<SystemTime>,
    pixels: Option<(u32, u32)>,
    details: Option<Details>,
}

#[derive(Default)]
struct State {
    /// Those that have opened something, with a number: the later one has the higher one.
    known: Vec<(u64, Secret)>,
    numbers: u64,
    /// Up to this number they do not fit to this file.
    tried: HashMap<PathBuf, (Option<SystemTime>, u64)>,
    opened: HashMap<PathBuf, Opened>,
    /// Counts how often everything was forgotten: what was begun before that is not kept.
    round: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// One at a time: each takes much memory.
static SLOW: Mutex<()> = Mutex::new(());

struct Now(MutexGuard<'static, Option<State>>);

impl std::ops::Deref for Now {
    type Target = State;
    fn deref(&self) -> &State {
        self.0.as_ref().expect("made in `state`")
    }
}

impl std::ops::DerefMut for Now {
    fn deref_mut(&mut self) -> &mut State {
        self.0.as_mut().expect("made in `state`")
    }
}

fn state() -> Now {
    let mut now = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    now.get_or_insert_with(State::default);
    Now(now)
}

/// No password has opened it yet.
pub fn is_locked(path: &Path) -> bool {
    is_sealed(path) && !state().opened.contains_key(path)
}

pub fn has_passwords() -> bool {
    !state().known.is_empty()
}

/// The passwords, and everything that was opened with them.
pub fn forget() {
    {
        let mut now = state();
        *now = State { round: now.round + 1, ..State::default() };
    }
    // (Its memory may still hold something.)
    plugins::end(ENCRYPTED);
}

/// Takes about a second. If it opens this picture, it is kept for the others, too.
pub fn try_password(path: &Path, password: &str, key_file: &Path) -> Result<(), Refused> {
    let secret = Secret { password: password.into(), key_file: key_file.into() };
    let round = state().round;
    let changed = changed(path);
    let plain = decrypted(path, None, std::slice::from_ref(&secret))?;
    let mut now = state();
    if now.round == round {
        now.numbers += 1;
        let number = now.numbers;
        now.known.retain(|(_, one)| *one != secret);
        now.known.insert(0, (number, secret));
        let key = Some(plain.key);
        now.opened.insert(path.into(), Opened { key, changed, pixels: None, details: None });
    }
    Ok(())
}

fn as_json(secret: &Secret) -> serde_json::Value {
    serde_json::json!({ "password": secret.password, "key-file": FileName::from(secret.key_file.as_path()) })
}

/// What the viewer gets, so that nobody has to type them twice: the list of its plugin "secret-files". Only through a pipe,
/// never into a command line or a file. None: there are none.
pub fn for_viewer() -> Option<String> {
    let all: Vec<_> = state().known.iter().map(|(_, secret)| as_json(secret)).collect();
    (!all.is_empty()).then(|| serde_json::Value::from(all).to_string())
}

// ---------- pictures ----------

struct Plain {
    data: Vec<u8>,
    key: String,
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// The file inside, with its key if that is known (then it is not slow), else with the first of these passwords that fits.
fn decrypted(path: &Path, key: Option<&str>, secrets: &[Secret]) -> Result<Plain, Refused> {
    let failed = |error: std::io::Error| Refused::Failed(error.to_string());
    // (What comes out is always shorter than the file.)
    let length = std::fs::metadata(path).map_err(failed)?.len() as usize;
    let memory = SharedMemory::create(length).map_err(failed)?;
    let file = serde_json::to_string(&FileName::from(path)).unwrap_or_default();
    let mut set = vec![("file", file), ("memory", memory.name().to_string()), ("length", length.to_string())];
    let _alone;
    match key {
        Some(key) => set.push(("key", key.to_string())),
        None => {
            let all: Vec<_> = secrets.iter().map(as_json).collect();
            set.push(("passwords", serde_json::Value::from(all).to_string()));
            _alone = SLOW.lock().unwrap_or_else(PoisonError::into_inner);
        }
    }
    let answer = plugins::order(ENCRYPTED, "open", set, Arc::default(), None);
    let answer = answer.map_err(|why| if why == WRONG { Refused::Wrong } else { Refused::Failed(why) })?;
    let count = answer["length"].as_u64().map_or(usize::MAX, |count| count as usize);
    let key = answer["key"].as_str().unwrap_or_default().to_string();
    if count > length || key.is_empty() {
        return Err(Refused::Failed("the plugin has ended".into()));
    }
    // SAFETY: the plugin has answered, so it does not write any more.
    Ok(Plain { data: unsafe { memory.bytes(0, count) }.to_vec(), key })
}

/// The file inside, with what is known. What fits, and what does not, is remembered.
fn content(path: &Path, changed: Option<SystemTime>) -> Option<Vec<u8>> {
    let (round, key, secrets, newest) = {
        let mut now = state();
        let known = now.opened.get(path).map(|opened| (opened.changed == changed, opened.key.clone()));
        let key = match known {
            // (Damaged, and still the same.)
            Some((true, None)) => return None,
            Some((true, key)) => key,
            _ => {
                now.opened.remove(path);
                None
            }
        };
        let tried = now.tried.get(path).filter(|(then, _)| *then == changed).map_or(0, |(_, number)| *number);
        let new = now.known.iter().filter(|(number, _)| *number > tried).map(|(_, one)| one.clone());
        let new: Vec<Secret> = new.collect();
        (now.round, key, new, now.numbers)
    };
    if key.is_none() && secrets.is_empty() {
        return None;
    }
    let went = decrypted(path, key.as_deref(), &secrets);
    let mut now = state();
    if now.round != round {
        return None;
    }
    match went {
        Ok(plain) => {
            if key.is_none() {
                let key = Some(plain.key);
                now.opened.insert(path.into(), Opened { key, changed, pixels: None, details: None });
            }
            Some(plain.data)
        }
        Err(Refused::Wrong) => {
            now.tried.insert(path.into(), (changed, newest));
            None
        }
        Err(Refused::Failed(why)) => {
            // (The plugin was switched off, or could not run: the next time.)
            if why == "damaged" || why == "not encrypted" {
                now.opened.insert(path.into(), Opened { key: None, changed, pixels: None, details: None });
            }
            None
        }
    }
}

/// The picture, upright; None: no password fits, or it is damaged. Waits: not on the thread of the window.
fn picture(path: &Path) -> Option<DynamicImage> {
    let name = name_inside(path)?;
    if !has_passwords() || !plugins::is_on(ENCRYPTED) {
        return None;
    }
    let changed = changed(path);
    let mut plain = Arc::new(content(path, changed)?);
    let known = state().opened.get(path).is_some_and(|opened| opened.details.is_some());
    let mut about = None;
    if !known {
        let (found, same) = with_content(&name, plain, read_about);
        (about, plain) = (Some(found), same);
    }
    let origin = Origin {
        path: path.to_path_buf(),
        size: plain.len() as u64,
        modified: changed.unwrap_or(SystemTime::UNIX_EPOCH),
    };
    let picture = load_data(Arc::unwrap_or_clone(plain), &name, origin).ok()?.into_image();
    if let Some(opened) = state().opened.get_mut(path) {
        let pixels = Some((picture.width(), picture.height()));
        opened.pixels = pixels;
        if let Some(about) = about {
            let exif = about.exif.and_then(|exif| exif::Reader::new().read_raw(exif).ok());
            opened.details = Some(details::put_together(pixels, about.notes, exif.as_ref()));
        }
    }
    Some(picture)
}

/// The longer side at most `side` pixels.
pub fn small(path: &Path, side: u32) -> Option<RgbaImage> {
    let picture = picture(path)?;
    let fits = picture.width().max(picture.height()) <= side;
    Some(if fits { picture.into_rgba8() } else { picture.thumbnail(side, side).into_rgba8() })
}

/// Not larger than `width` x `height`; small pictures stay as they are.
pub fn fitting(path: &Path, width: u32, height: u32) -> Option<RgbaImage> {
    let picture = picture(path)?;
    let fits = picture.width() <= width && picture.height() <= height;
    Some(if fits { picture.into_rgba8() } else { picture.thumbnail(width, height).into_rgba8() })
}

/// Known as soon as it was opened.
pub fn pixels(path: &Path) -> Option<(u32, u32)> {
    state().opened.get(path)?.pixels
}

/// Day, camera, title, tags; as soon as it was opened. (Only for the window.)
pub fn details(path: &Path) -> Details {
    state().opened.get(path).and_then(|opened| opened.details.clone()).unwrap_or_default()
}

#[cfg(test)]
pub mod tests {
    use super::age::{cipher, derived, key_of, nonce, FileKey, CHUNK, INTRO};
    use super::*;
    use crate::ops::testing::Temp;
    use crate::{decode, index};
    use base64::prelude::{Engine, BASE64_STANDARD_NO_PAD};
    use ring::aead::{Aad, LessSafeKey};
    use ring::{digest, hmac};

    /// The passwords belong to the whole program: these tests come one after the other.
    pub static ALONE: Mutex<()> = Mutex::new(());

    /// As the viewer writes it, only less slow.
    pub fn encrypted(plain: &[u8], words: &[u8]) -> Vec<u8> {
        let (key, salt, start): (FileKey, [u8; 16], [u8; 16]) = ([7; 16], [8; 16], [9; 16]);
        let seal = |cipher: LessSafeKey, nonce, plain: &[u8]| {
            let mut data = plain.to_vec();
            cipher.seal_in_place_append_tag(nonce, Aad::empty(), &mut data).unwrap();
            data
        };
        let base64 = |bytes: &[u8]| BASE64_STANDARD_NO_PAD.encode(bytes);
        let body = seal(key_of(words, &salt, 4).unwrap(), nonce(0, false), &key);
        let head = format!("{INTRO}\n-> scrypt {} 4\n{}\n---", base64(&salt), base64(&body));
        let check = hmac::Key::new(hmac::HMAC_SHA256, &derived(&key, &[], b"header"));
        let sum = hmac::sign(&check, head.as_bytes());
        let mut out = [head.as_bytes(), b" ", base64(sum.as_ref()).as_bytes(), b"\n", &start].concat();
        let count = plain.len().div_ceil(CHUNK).max(1);
        for (n, chunk) in plain.chunks(CHUNK).enumerate() {
            let cipher = cipher(&derived(&key, &start, b"payload"));
            out.extend(seal(cipher, nonce(n as u64, n + 1 == count), chunk));
        }
        out
    }

    #[test]
    fn names() {
        let _alone = ALONE.lock();
        assert_eq!(name_inside(Path::new("/a/photo.JPG.age")), Some("/a/photo.JPG".into()));
        assert_eq!(name_inside(Path::new("/a/photo.nef.AGE")), Some("/a/photo.nef".into()));
        for other in ["/a/photo.jpg", "/a/letter.pdf.age", "/a/photos.tar.gz.age", "/a/photo.age", ".age"] {
            assert_eq!(name_inside(Path::new(other)), None, "{other}");
        }
        let parts = |name: &str| (stem(Path::new(name)), ending(Path::new(name)));
        assert_eq!(parts("/a/photo.b.jpg.age"), ("photo.b".into(), "jpg.age".into()));
        assert_eq!(parts("/a/photo.b.jpg"), ("photo.b".into(), "jpg".into()));
        assert_eq!(parts("/a/photo"), ("photo".into(), String::new()));
        assert_eq!(crate::texts::kind(Path::new("a.jpg.age")), "JPG");
        // It is shown, but nobody who writes into pictures or describes them takes it.
        let sealed = Path::new("/a/photo.jpg.age");
        assert!(decode::is_shown(sealed) && !decode::is_picture(sealed) && !decode::is_video(sealed));
    }

    #[test]
    fn a_picture_is_opened_in_the_memory() {
        let _alone = ALONE.lock();
        forget();
        let dir = Temp::new();
        // (Longer than one chunk.)
        let noise = |x: u32, y: u32| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]);
        let big = image::RgbImage::from_fn(300, 200, noise);
        big.save(dir.path("a.png")).unwrap();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let plain = std::fs::read(dir.path("a.png")).unwrap();
        assert!(plain.len() > CHUNK);
        let a = dir.file("a.png.age", &encrypted(&plain, b"one"));
        let key = dir.file("key", b"a key");
        let sum = digest::digest(&digest::SHA256, b"a key");
        let sum: String = sum.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        let b = dir.file("b.jpg.age", &encrypted(&photo, format!("{sum}two").as_bytes()));
        let before = std::fs::read_dir(dir.root()).unwrap().count();
        let none = Path::new("");

        assert!(is_locked(&a) && decode::thumbnail(&a, 128).is_none() && !has_passwords());
        assert_eq!(try_password(&a, "two", none), Err(Refused::Wrong));
        assert!(is_locked(&a) && !has_passwords(), "a wrong one is not kept");
        assert_eq!(try_password(&a, "one", none), Ok(()));
        assert_eq!(decode::fitting(&a, 999, 999).unwrap(), DynamicImage::from(big).into_rgba8());
        assert_eq!(decode::thumbnail(&a, 150).unwrap().dimensions(), (150, 100));
        assert_eq!(decode::size(&a), Some((300, 200)));
        // The next one has another password, and a key file.
        assert!(decode::thumbnail(&b, 128).is_none() && is_locked(&b));
        assert!(matches!(try_password(&b, "two", &dir.path("nothing")), Err(Refused::Failed(_))));
        assert_eq!(try_password(&b, "two", &key), Ok(()));
        assert!(decode::thumbnail(&b, 128).is_some() && decode::thumbnail(&a, 128).is_some());
        // The window knows what stands in it, the index does not.
        assert!(details(&b).camera.is_some());
        assert_eq!(index::details::read(&b), Details::default());
        let viewer: serde_json::Value = serde_json::from_str(&for_viewer().unwrap()).unwrap();
        assert_eq!(
            (viewer[0]["password"].as_str(), viewer[1]["password"].as_str()),
            (Some("two"), Some("one"))
        );
        assert_eq!(viewer[0]["key-file"]["path"].as_str(), key.to_str());
        // Damaged: no question for a password.
        let mut data = std::fs::read(&a).unwrap();
        *data.last_mut().unwrap() ^= 1;
        std::fs::write(&a, data).unwrap();
        assert!(decode::thumbnail(&a, 128).is_none() && !is_locked(&a));
        forget();
        assert!(is_locked(&b) && decode::thumbnail(&b, 128).is_none() && for_viewer().is_none());
        assert_eq!(std::fs::read_dir(dir.root()).unwrap().count(), before, "nothing was written");
        assert!(matches!(
            try_password(&dir.file("c.jpg.age", b"text"), "one", none),
            Err(Refused::Failed(_))
        ));
    }
}
