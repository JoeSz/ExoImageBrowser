// Encrypted pictures ("photo.jpg.age", the format of age: age-encryption.org/v1, with a password). They are decrypted into the
// memory and nowhere else: no small picture of them goes into a store, nothing about them into the index or a database. The
// passwords are only in the memory, too, until the program ends or the user wants them forgotten. The question for one:
// src/app/sealed.rs. (How the files are read is the same as in ExoImageViewer, plugins/secret-files/age.rs.)

use crate::index::details::{self, Details};
use base64::prelude::{Engine, BASE64_STANDARD, BASE64_STANDARD_NO_PAD};
use exoimage_core::filetypes::{kind_of, Kind};
use exoimage_core::image_io::{load_data, read_about, with_content, Origin};
use image::{DynamicImage, RgbaImage};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::hkdf::{KeyType, Salt, HKDF_SHA256};
use ring::{digest, hmac};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

const ENDING: &str = "age";
const INTRO: &str = "age-encryption.org/v1";
const ARMOR: &str = "-----BEGIN AGE ENCRYPTED FILE-----";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
/// More is not tried: a file could stop the computer with it. (Usual are 18: about a second and 256 MB of memory.)
const MOST_SLOWNESS: u8 = 22;
/// No picture file is larger.
const LONGEST: u64 = 1 << 30;
const LONGEST_KEY_FILE: u64 = 16 << 20;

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

type FileKey = [u8; 16];

/// A picture that a password has opened. The slow part does not come a second time.
struct Opened {
    key: FileKey,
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
    let mut now = state();
    *now = State { round: now.round + 1, ..State::default() };
}

/// Takes about a second. If it opens this picture, it is kept for the others, too.
pub fn try_password(path: &Path, password: &str, key_file: &Path) -> Result<(), Refused> {
    let secret = Secret { password: password.into(), key_file: key_file.into() };
    let round = state().round;
    let words = words(&secret).map_err(Refused::Failed)?;
    let (data, changed) = content(path).map_err(Refused::Failed)?;
    let head = Head::read(&data).map_err(Refused::Failed)?;
    let key = head.open(&words).map_err(Refused::Failed)?.ok_or(Refused::Wrong)?;
    let mut now = state();
    if now.round == round {
        now.numbers += 1;
        let number = now.numbers;
        now.known.retain(|(_, one)| *one != secret);
        now.known.insert(0, (number, secret));
        now.opened.insert(path.into(), Opened { key, changed, pixels: None, details: None });
    }
    Ok(())
}

/// What the viewer gets, so that nobody has to type them twice: the list of its plugin "secret-files". Only through a pipe,
/// never into a command line or a file. None: there are none.
pub fn for_viewer() -> Option<String> {
    let now = state();
    let all = now.known.iter().map(|(_, secret)| {
        let path = secret.key_file.to_string_lossy();
        #[cfg(unix)]
        let file = {
            use std::os::unix::ffi::OsStrExt;
            let bytes = secret.key_file.to_str().is_none().then(|| secret.key_file.as_os_str().as_bytes());
            bytes.map_or_else(
                || serde_json::json!({ "path": path }),
                |bytes| serde_json::json!({ "path": path, "path_bytes": bytes }),
            )
        };
        #[cfg(not(unix))]
        let file = serde_json::json!({ "path": path });
        serde_json::json!({ "password": secret.password, "key-file": file })
    });
    let all: Vec<_> = all.collect();
    (!all.is_empty()).then(|| serde_json::Value::from(all).to_string())
}

/// What the key is made of: the sum of the key file as text, then the password.
fn words(secret: &Secret) -> Result<Vec<u8>, String> {
    let mut words = Vec::new();
    if !secret.key_file.as_os_str().is_empty() {
        let mut data = Vec::new();
        let file = std::fs::File::open(&secret.key_file).map_err(|error| error.to_string())?;
        file.take(LONGEST_KEY_FILE + 1).read_to_end(&mut data).map_err(|error| error.to_string())?;
        if data.is_empty() || data.len() as u64 > LONGEST_KEY_FILE {
            return Err("key file: empty or longer than 16 MB".into());
        }
        let sum = digest::digest(&digest::SHA256, &data);
        words.extend(sum.as_ref().iter().flat_map(|byte| format!("{byte:02x}").into_bytes()));
    }
    words.extend_from_slice(secret.password.as_bytes());
    Ok(words)
}

// ---------- the format ----------

fn content(path: &Path) -> Result<(Vec<u8>, Option<SystemTime>), String> {
    let text = |error: std::io::Error| error.to_string();
    let meta = std::fs::metadata(path).map_err(text)?;
    if meta.len() > LONGEST {
        return Err("too large".into());
    }
    let mut data = std::fs::read(path).map_err(text)?;
    if data.starts_with(ARMOR.as_bytes()) {
        let all = String::from_utf8(data).map_err(|_| "damaged")?;
        let inside: String = all.lines().map(str::trim).filter(|line| !line.starts_with("-----")).collect();
        data = BASE64_STANDARD.decode(inside).map_err(|_| "damaged")?;
    }
    Ok((data, meta.modified().ok()))
}

fn cipher(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32 bytes"))
}

struct Long32;

impl KeyType for Long32 {
    fn len(&self) -> usize {
        32
    }
}

fn derived(from: &[u8], salt: &[u8], purpose: &[u8]) -> [u8; 32] {
    let mut key = [0; 32];
    let extracted = Salt::new(HKDF_SHA256, salt).extract(from);
    extracted.expand(&[purpose], Long32).and_then(|long| long.fill(&mut key)).expect("32 bytes are allowed");
    key
}

/// The number of a chunk, and whether it is the last one.
fn nonce(number: u64, last: bool) -> Nonce {
    let mut bytes = [0; 12];
    bytes[3..11].copy_from_slice(&number.to_be_bytes());
    bytes[11] = last.into();
    Nonce::assume_unique_for_key(bytes)
}

fn key_of(words: &[u8], salt: &[u8], slowness: u8) -> Result<LessSafeKey, String> {
    let params = scrypt::Params::new(slowness, 8, 1, 32).map_err(|error| error.to_string())?;
    let mut key = [0; 32];
    let salt = [b"age-encryption.org/v1/scrypt", salt].concat();
    let _alone = SLOW.lock().unwrap_or_else(PoisonError::into_inner);
    scrypt::scrypt(words, &salt, &params, &mut key).map_err(|error| error.to_string())?;
    Ok(cipher(&key))
}

/// What stands before the picture.
struct Head<'a> {
    salt: Vec<u8>,
    slowness: u8,
    /// The key of the file, encrypted with the password.
    body: Vec<u8>,
    signed: &'a [u8],
    sum: Vec<u8>,
    rest: &'a [u8],
}

impl Head<'_> {
    fn read(data: &[u8]) -> Result<Head<'_>, String> {
        let mut at = 0;
        let mut line = || -> Option<&str> {
            let end = at + data.get(at..data.len().min(at + 4096))?.iter().position(|byte| *byte == b'\n')?;
            let line = std::str::from_utf8(&data[at..end]).ok()?;
            at = end + 1;
            Some(line)
        };
        if line() != Some(INTRO) {
            return Err("not encrypted".into());
        }
        let words: Vec<&str> = line().ok_or("damaged")?.split(' ').collect();
        let ["->", "scrypt", salt, slowness] = words[..] else { return Err("not for a password".into()) };
        let base64 = |text: &str| BASE64_STANDARD_NO_PAD.decode(text).map_err(|_| "damaged".to_string());
        let slowness: u8 = slowness.parse().map_err(|_| "damaged")?;
        if !(1..=MOST_SLOWNESS).contains(&slowness) {
            return Err("too slow".into());
        }
        let salt = base64(salt)?;
        let body = base64(line().ok_or("damaged")?)?;
        let end = line().ok_or("damaged")?;
        let sum = base64(end.strip_prefix("--- ").ok_or("damaged")?)?;
        let signed = &data[..at - end.len() - 1 + 3];
        Ok(Head { salt, slowness, body, signed, sum, rest: &data[at..] })
    }

    /// The key of the file; None: the wrong password.
    fn open(&self, words: &[u8]) -> Result<Option<FileKey>, String> {
        let mut body = self.body.clone();
        let key = key_of(words, &self.salt, self.slowness)?;
        let Ok(key) = key.open_in_place(nonce(0, false), Aad::empty(), &mut body) else { return Ok(None) };
        let key = FileKey::try_from(&*key).map_err(|_| "damaged")?;
        let check = hmac::Key::new(hmac::HMAC_SHA256, &derived(&key, &[], b"header"));
        hmac::verify(&check, self.signed, &self.sum).map_err(|_| "damaged")?;
        Ok(Some(key))
    }

    fn plain(&self, key: &FileKey) -> Option<Vec<u8>> {
        let (start, rest) = self.rest.split_first_chunk::<16>()?;
        let key = cipher(&derived(key, start, b"payload"));
        let count = rest.len().div_ceil(CHUNK + TAG);
        let mut out = Vec::with_capacity(rest.len());
        for (n, chunk) in rest.chunks(CHUNK + TAG).enumerate() {
            let mut chunk = chunk.to_vec();
            let open = key.open_in_place(nonce(n as u64, n + 1 == count), Aad::empty(), &mut chunk).ok()?;
            // Only a file without anything in it ends with an empty chunk.
            if open.is_empty() && n > 0 {
                return None;
            }
            out.extend_from_slice(open);
        }
        (count > 0).then_some(out)
    }
}

// ---------- pictures ----------

/// The key of this file, with the passwords that are known.
fn file_key(path: &Path, changed: Option<SystemTime>, head: &Head) -> Option<FileKey> {
    let (round, secrets, newest) = {
        let mut now = state();
        if let Some(opened) = now.opened.get(path) {
            if opened.changed == changed {
                return Some(opened.key);
            }
            now.opened.remove(path);
        }
        let tried = now.tried.get(path).filter(|(then, _)| *then == changed).map_or(0, |(_, number)| *number);
        let new: Vec<Secret> =
            now.known.iter().filter(|(number, _)| *number > tried).map(|(_, one)| one.clone()).collect();
        (now.round, new, now.numbers)
    };
    let found = secrets.iter().find_map(|secret| head.open(&words(secret).ok()?).ok()?);
    let mut now = state();
    if now.round != round {
        return None;
    }
    match found {
        Some(key) => {
            now.opened.insert(path.into(), Opened { key, changed, pixels: None, details: None });
        }
        None => {
            now.tried.insert(path.into(), (changed, newest));
        }
    }
    found
}

/// The picture, upright; None: no password fits, or it is damaged. Waits: not on the thread of the window.
fn picture(path: &Path) -> Option<DynamicImage> {
    let name = name_inside(path)?;
    if !has_passwords() {
        return None;
    }
    let (data, changed) = content(path).ok()?;
    let head = Head::read(&data).ok()?;
    let key = file_key(path, changed, &head)?;
    let mut plain = Arc::new(head.plain(&key)?);
    let known = state().opened.get(path).is_some_and(|opened| opened.details.is_some());
    let mut about = None;
    if !known {
        let (found, same) = with_content(&name, plain, read_about);
        (about, plain) = (Some(found), same);
    }
    let origin = Origin {
        path: path.to_path_buf(),
        size: data.len() as u64,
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
    use super::*;
    use crate::ops::testing::Temp;
    use crate::{decode, index};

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
