// Encrypted pictures ("photo.jpg.age", the format of age: age-encryption.org/v1, with a password). Once a password has opened them, they
// are pictures like all others (joe, 2026-12-31: only the way they lie on the disk is different): they are found, described, changed and
// made smaller. For that they are decrypted into the memory and nowhere else: no small picture of them goes into a store, nothing about
// them into the index, a database or the list for taking back; and after a change they are encrypted again before they are written. The
// passwords are only in the memory, too, until the program ends or the user wants them forgotten. The question for one:
// src/app/sealed.rs. What decrypts and encrypts is a plugin, "encrypted-pictures": it shares memory with this program.

use crate::fields::{self, Written};
use crate::held::Held;
use crate::index::alike::Print;
use crate::index::details::{self, Details};
use crate::ops::{shrink, Mark};
use crate::plugins::{self, ENCRYPTED};
use exoimage_core::filetypes::{kind_of, Kind};
use exoimage_core::image_io::{load_data, read_exif, read_notes, write_atomic, LoadedImage, Origin};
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
/// Why nothing can be done with one.
pub const LOCKED: &str = "encrypted, and no password has opened it";
/// Why a plugin of somebody else that wants a file cannot have it.
pub const ONLY_NAME: &str = "encrypted: this plugin would need the file itself";
/// Why notes did not go into the database.
pub const ONLY_INSIDE: &str = "encrypted: notes can only be written into the picture itself";
/// Small pictures for prints: as in src/index/keeper.rs.
const PRINTED: u32 = 256;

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

/// When the file was changed, and its size.
type Stamp = Option<(SystemTime, u64)>;

/// What stands in a picture.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub details: Details,
    pub written: Written,
    /// It was made smaller.
    pub mark: Option<Mark>,
    /// What it looks like.
    pub print: Option<Print>,
}

/// What opens a file without the slow part, and encrypts it again.
#[derive(Clone)]
struct Lock {
    /// As the plugin has said it.
    key: String,
    secret: Secret,
    slowness: u64,
}

/// A picture that a password has opened. The slow part does not come a second time.
struct Opened {
    /// None: the file is damaged.
    lock: Option<Lock>,
    changed: Stamp,
    pixels: Option<(u32, u32)>,
    known: Option<Arc<Known>>,
}

#[derive(Default)]
struct State {
    /// Those that have opened something, with a number: the later one has the higher one.
    known: Vec<(u64, Secret)>,
    numbers: u64,
    /// Up to this number they do not fit to this file.
    tried: HashMap<PathBuf, (Stamp, u64)>,
    opened: HashMap<PathBuf, Opened>,
    /// Counts how often everything was forgotten: what was begun before that is not kept.
    round: u64,
    /// Counts what is known: a search may find something else now.
    version: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// One at a time: each takes much memory.
static SLOW: Mutex<()> = Mutex::new(());
/// A picture is read, changed and written: nobody else may do that in between.
static CHANGING: Mutex<()> = Mutex::new(());

impl State {
    fn close(&mut self, path: &Path) {
        self.version += u64::from(self.opened.remove(path).is_some());
    }
}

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

/// A picture that can be looked into: every one that is not encrypted, and the encrypted ones that a password has opened.
pub fn is_open(path: &Path) -> bool {
    crate::decode::is_picture(path) || (is_sealed(path) && !is_locked(path))
}

pub fn has_passwords() -> bool {
    !state().known.is_empty()
}

/// The passwords, and everything that was opened with them.
pub fn forget() {
    {
        let mut now = state();
        *now = State { round: now.round + 1, version: now.version + 1, ..State::default() };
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
        now.opened.insert(path.into(), Opened { lock: plain.lock, changed, pixels: None, known: None });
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
    /// None: it was known before.
    lock: Option<Lock>,
}

fn changed(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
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
    let new = answer["key"].as_str().unwrap_or_default().to_string();
    if count > length || new.is_empty() {
        return Err(Refused::Failed("the plugin has ended".into()));
    }
    let which = answer["password"].as_u64().and_then(|which| secrets.get(which as usize));
    let slowness = answer["slowness"].as_u64().unwrap_or(0);
    let lock =
        which.filter(|_| key.is_none()).map(|secret| Lock { key: new, secret: secret.clone(), slowness });
    // SAFETY: the plugin has answered, so it does not write any more.
    Ok(Plain { data: unsafe { memory.bytes(0, count) }.to_vec(), lock })
}

/// This file encrypted, with the password of the picture `like`; and what opens it. Takes about two seconds.
pub fn sealed(data: &[u8], like: &Path) -> Result<Sealed, String> {
    let lock = state().opened.get(like).and_then(|opened| opened.lock.clone()).ok_or(LOCKED)?;
    let text = |error: std::io::Error| error.to_string();
    // (Every 64 KB get 16 bytes more, and there is a head.)
    let length = data.len() + data.len() / 2048 + 4096;
    let memory = SharedMemory::create(length).map_err(text)?;
    // SAFETY: the plugin does not know of the memory yet.
    unsafe { memory.bytes_mut(0, data.len()) }.copy_from_slice(data);
    let set = vec![
        ("passwords", serde_json::Value::from(vec![as_json(&lock.secret)]).to_string()),
        ("slowness", lock.slowness.to_string()),
        ("memory", memory.name().to_string()),
        ("length", length.to_string()),
        ("plain", data.len().to_string()),
    ];
    let answer = {
        let _alone = SLOW.lock().unwrap_or_else(PoisonError::into_inner);
        plugins::order(ENCRYPTED, "seal", set, Arc::default(), None)?
    };
    let count = answer["length"].as_u64().map_or(0, |count| count as usize);
    let key = answer["key"].as_str().unwrap_or_default().to_string();
    if !(data.len() + 1..=length).contains(&count) || key.is_empty() {
        return Err("the plugin has ended".into());
    }
    // SAFETY: the plugin has answered, so it does not write any more.
    Ok(Sealed { data: unsafe { memory.bytes(0, count) }.to_vec(), lock: Lock { key, ..lock } })
}

/// A file that was encrypted here.
pub struct Sealed {
    pub data: Vec<u8>,
    lock: Lock,
}

/// This file was written in the place of an opened one, or as a new one; `plain`: what is in it.
pub fn written(path: &Path, sealed: Sealed, plain: Arc<Vec<u8>>) {
    let Some(name) = name_inside(path) else { return };
    let round = state().round;
    let mut known = look_at(&name, plain);
    let mut now = state();
    if now.round != round {
        return;
    }
    // (The picture itself is the same as before: only what is written about it has changed.)
    let old = now.opened.get(path);
    let pixels = old.and_then(|old| old.pixels);
    known.print = old.and_then(|old| old.known.as_ref()?.print);
    known.details.size = pixels.or(known.details.size);
    let known = Some(Arc::new(known));
    now.opened.insert(path.into(), Opened { lock: Some(sealed.lock), changed: changed(path), pixels, known });
    now.version += 1;
}

/// Changes what stands in an encrypted picture; it is encrypted again before anything is written. `time`: the date of the file afterwards;
/// None: the one it had. Waits: not on the thread of the window.
pub fn edit(
    path: &Path,
    time: Option<SystemTime>,
    change: impl FnOnce(&Held) -> Result<(), String>,
) -> Result<(), String> {
    let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let name = name_inside(path).ok_or(LOCKED)?;
    let before = changed(path);
    let old = Arc::new(content(path, before).ok_or(LOCKED)?);
    let file = Held::memory(&name, old.clone());
    change(&file)?;
    let new = file.read().map_err(|error| error.to_string())?;
    if *new != *old {
        let sealed = sealed(&new, path)?;
        write_atomic(path, &sealed.data).map_err(|error| error.to_string())?;
        written(path, sealed, new);
    }
    match time.or(before.map(|before| before.0)) {
        Some(time) => set_time(path, time),
        None => Ok(()),
    }
}

/// The date of an encrypted file; it stays opened.
pub fn set_time(path: &Path, time: SystemTime) -> Result<(), String> {
    let set = std::fs::File::options().write(true).open(path).and_then(|file| file.set_modified(time));
    if let Some(opened) = state().opened.get_mut(path) {
        opened.changed = changed(path);
    }
    set.map_err(|error| error.to_string())
}

/// Any picture for reading what stands in it. None: it is encrypted, and no password fits. Waits for an encrypted one.
pub fn held(path: &Path) -> Option<Held> {
    match name_inside(path) {
        None => Some(Held::disk(path)),
        Some(name) => Some(Held::memory(&name, Arc::new(content(path, changed(path))?))),
    }
}

/// The file as it would be on the disk if it was not encrypted. Waits for an encrypted one.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    match held(path) {
        Some(file) => file.read().map(Arc::unwrap_or_clone).map_err(|error| error.to_string()),
        None => Err(LOCKED.into()),
    }
}

/// `new`: the content of a file in the place of `path`, or a copy of it. An encrypted one is encrypted. None: this one is not.
pub fn for_disk(path: &Path, new: &[u8]) -> Result<Option<Sealed>, String> {
    is_sealed(path).then(|| sealed(new, path)).transpose()
}

/// Everything that stands in the picture besides the pixels.
fn look_at(name: &Path, data: Arc<Vec<u8>>) -> Known {
    let mark = shrink::mark_in_file(name, &data);
    let file = Held::memory(name, data);
    // (A damaged file may trip a reader up.)
    let look = std::panic::AssertUnwindSafe(|| {
        let details = details::put_together(None, file.at(read_notes), file.at(read_exif).as_ref());
        (details, fields::written_in(&file))
    });
    let (details, written) = std::panic::catch_unwind(look).unwrap_or_default();
    Known { details, written, mark, print: None }
}

/// The file inside, with what is known. What fits, and what does not, is remembered.
fn content(path: &Path, changed: Stamp) -> Option<Vec<u8>> {
    let (round, key, secrets, newest) = {
        let mut now = state();
        let key = |opened: &Opened| opened.lock.as_ref().map(|lock| lock.key.clone());
        let known = now.opened.get(path).map(|opened| (opened.changed == changed, key(opened)));
        let key = match known {
            // (Damaged, and still the same.)
            Some((true, None)) => return None,
            Some((true, key)) => key,
            _ => {
                now.close(path);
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
                now.opened
                    .insert(path.into(), Opened { lock: plain.lock, changed, pixels: None, known: None });
            }
            Some(plain.data)
        }
        Err(Refused::Wrong) => {
            now.tried.insert(path.into(), (changed, newest));
            None
        }
        // Another program has written it, and left its date as it was: once more, with the passwords.
        Err(Refused::Failed(why)) if key.is_some() && why == "damaged" => {
            now.close(path);
            drop(now);
            content(path, changed)
        }
        Err(Refused::Failed(why)) => {
            // (The plugin was switched off, or could not run: the next time.)
            if why == "damaged" || why == "not encrypted" {
                now.opened.insert(path.into(), Opened { lock: None, changed, pixels: None, known: None });
            }
            None
        }
    }
}

/// The picture as it is in the file. None: no password fits, or it is damaged. Waits: not on the thread of the window.
pub fn load(path: &Path) -> Option<LoadedImage> {
    let name = name_inside(path)?;
    if !has_passwords() || !plugins::is_on(ENCRYPTED) {
        return None;
    }
    let changed = changed(path);
    let plain = Arc::new(content(path, changed)?);
    if !is_known(path) {
        let known = look_at(&name, plain.clone());
        let mut now = state();
        if let Some(opened) = now.opened.get_mut(path).filter(|opened| opened.changed == changed) {
            opened.known = Some(Arc::new(known));
            now.version += 1;
        }
    }
    let origin = Origin {
        path: path.to_path_buf(),
        size: plain.len() as u64,
        modified: changed.map_or(SystemTime::UNIX_EPOCH, |changed| changed.0),
    };
    load_data(Arc::unwrap_or_clone(plain), &name, origin).ok()
}

/// Upright.
fn picture(path: &Path) -> Option<DynamicImage> {
    let picture = load(path)?.into_image();
    let pixels = Some((picture.width(), picture.height()));
    let known = known(path)?;
    if known.print.is_none() || known.details.size != pixels {
        let fits = picture.width().max(picture.height()) <= PRINTED;
        let small = if fits { picture.to_rgba8() } else { picture.thumbnail(PRINTED, PRINTED).into_rgba8() };
        let print = Print::of(&small);
        let mut now = state();
        if let Some(opened) = now.opened.get_mut(path) {
            opened.pixels = pixels;
            if let Some(known) = opened.known.as_mut().map(Arc::make_mut) {
                (known.print, known.details.size) = (Some(print), pixels);
            }
            now.version += 1;
        }
    }
    Some(picture)
}

fn is_known(path: &Path) -> bool {
    state().opened.get(path).is_some_and(|opened| opened.known.is_some())
}

/// Opens it with the passwords that are there, and learns what stands in it and what it looks like. False: none of them fits. Waits.
pub fn learn(path: &Path) -> bool {
    let stamp = changed(path);
    {
        // (It is another file by now: taken back, or written by another program.)
        let mut now = state();
        if now.opened.get(path).is_some_and(|opened| opened.changed != stamp) {
            now.close(path);
        }
    }
    known(path).is_some_and(|known| known.print.is_some()) || picture(path).is_some()
}

/// What stands in it; as soon as it was opened and read.
pub fn known(path: &Path) -> Option<Arc<Known>> {
    state().opened.get(path)?.known.clone()
}

/// All that are known now.
pub fn all_known() -> Vec<(PathBuf, Arc<Known>)> {
    let now = state();
    let all = now.opened.iter().filter_map(|(path, opened)| Some((path.clone(), opened.known.clone()?)));
    all.collect()
}

/// Another number: `all_known` says something else now.
pub fn version() -> u64 {
    state().version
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

/// Day, camera, title, tags; as soon as it was opened. (Never for something that lies on the disk.)
pub fn details(path: &Path) -> Details {
    known(path).map(|known| known.details.clone()).unwrap_or_default()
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
    /// Everything in this folder that is not encrypted: these words must not stand in it.
    fn nowhere(dir: &Temp, words: &[&str]) {
        for name in dir.all() {
            let data = std::fs::read(dir.path(&name)).unwrap();
            for word in words {
                assert!(!data.windows(word.len()).any(|part| part == word.as_bytes()), "{word} in {name}");
            }
        }
    }

    #[test]
    fn an_open_one_is_a_picture_like_all_others() {
        use crate::index::{Index, Search};
        use crate::notes::Values;
        use crate::ops::{edit, testing::FolderBin, Change, Edit, Journal};
        use std::sync::atomic::AtomicBool;
        let _alone = ALONE.lock();
        forget();
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let a = dir.file("in/a.jpg.age", &encrypted(&photo, b"one"));
        let b = dir.file("in/b.heic.age", &encrypted(&crate::blocks::tests::heic(96, 64), b"one"));
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options().write(true).open(&a).unwrap().set_modified(time).unwrap();
        let listing = || crate::dirs::list(&dir.path("in"), decode::is_shown).unwrap().files;
        let mut index = Index::open(&dir.path("index.db"), None).unwrap();
        index.set_folder(&dir.path("in"), &dir.path("in"), &listing()).unwrap();
        let found = |text: &str| {
            let index = Index::open(&dir.path("index.db"), None).unwrap();
            let found = index.find(&Search { folder: None, text: text.into() }).unwrap();
            let mut names: Vec<String> =
                found.files.iter().map(|file| crate::dirs::name_of(&file.path)).collect();
            names.sort();
            names
        };
        let wanted = Values {
            title: Some("Kikötő".into()),
            tags: Some(vec!["vitorlás".into(), "AI/quality: good".into()]),
            taken: Some("2020-02-03 04:05:06".into()),
            place: Some("46.9076, 18.0465".into()),
            rating: Some(4),
            ..Values::default()
        };
        let edits = |change: Change| {
            let edit_all =
                Edit { files: vec![a.clone(), b.clone()], change, into_file: true, into_database: true };
            edit(&edit_all, None, &AtomicBool::new(false), |_| {})
        };
        // Locked: nothing.
        assert_eq!(edits(Change::One(wanted.clone())).skipped.len(), 2);
        assert!(found("tag:vitorlás").is_empty());
        assert_eq!(try_password(&a, "one", Path::new("")), Ok(()));
        assert!(learn(&a) && learn(&b));
        let before = Values::of_file(&a);
        let went = edits(Change::One(wanted.clone()));
        assert_eq!((went.done, went.skipped.len()), (2, 0), "{:?}", went.skipped);
        for path in [&a, &b] {
            assert!(wanted.other_than(&Values::of_file(path)).is_empty(), "{:?}", Values::of_file(path));
            assert!(std::fs::read(path).unwrap().starts_with(INTRO.as_bytes()) && !is_locked(path));
        }
        assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), time, "the picture is the same");
        // It is found by all that stands in it, with its day and its place; and looks like itself.
        for text in ["tag:vitorlás", "kikötő", "year:2020", "stars:4", "quality:good", "map:46,18,47,19"] {
            assert_eq!(found(text), ["a.jpg.age", "b.heic.age"], "{text}");
        }
        let one = Index::open(&dir.path("index.db"), None).unwrap();
        let shots = one.shots(None).unwrap();
        assert!(
            shots.iter().all(|shot| shot.stars == 4 && shot.at.is_some() && shot.quality == 3),
            "{shots:?}"
        );
        // The list for taking back says nothing about it on the disk, and works.
        let mut journal = Journal::open(&dir.path("undo.json"));
        journal.push(went.entry.unwrap()).unwrap();
        assert_eq!(Journal::open(&dir.path("undo.json")).entries().len(), 0);
        nowhere(&dir, &["Kikötő", "vitorlás", "2020-02-03", "2020:02:03", "kikoto"]);
        let undone = journal.undo(&FolderBin(Temp::new())).unwrap();
        assert!(undone.left.is_empty(), "{:?}", undone.left);
        assert!(before.other_than(&Values::of_file(&a)).is_empty());
        assert!(found("tag:vitorlás").is_empty());
        // Another program has written it, and nothing outside tells so: the password opens it once more.
        let data = std::fs::read(&a).unwrap();
        let mut now = state();
        now.opened.get_mut(&a).unwrap().lock.as_mut().unwrap().key =
            BASE64_STANDARD_NO_PAD.encode([1; 15]) + "AA==";
        drop(now);
        assert!(
            read(&a).is_ok_and(|plain| plain.starts_with(&[0xFF, 0xD8]))
                && std::fs::read(&a).unwrap() == data
        );
        forget();
        assert_eq!(edits(Change::One(wanted)).skipped.len(), 2);
        assert!(found("camera:canon").is_empty());
    }

    #[test]
    fn made_smaller_and_cleaned() {
        use crate::notes::Values;
        use crate::ops::{clean, shrink, testing::FolderBin, Back, Clean, How, Journal, Rule};
        use std::sync::atomic::AtomicBool;
        let _alone = ALONE.lock();
        forget();
        let dir = Temp::new();
        let soft = image::RgbImage::from_fn(640, 480, |x, y| {
            let light = ((x as f32 / 40.0).sin() + (y as f32 / 60.0).cos()) * 50.0 + 120.0;
            let light = light + ((x * 7919 + y * 104_729) % 13) as f32;
            image::Rgb([light as u8, (light * 0.8) as u8, 255 - light as u8])
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 97).encode_image(&soft).unwrap();
        let a = dir.file("a.jpg.age", &encrypted(&jpeg, b"one"));
        let original = std::fs::read(&a).unwrap();
        assert_eq!(try_password(&a, "one", Path::new("")), Ok(()));
        Values { title: Some("Kikötő".into()), ..Values::default() }.write(&a).unwrap();
        let (bin, stop) = (FolderBin(Temp::new()), AtomicBool::new(false));
        let rule = Rule { how: How::Lossy(80), previews: false, heic: false, again: false };
        let went = shrink::shrink(std::slice::from_ref(&a), &rule, &bin, &stop, |_| {});
        assert_eq!((went.done, went.skipped.len()), (1, 0), "{:?}", went.skipped);
        assert!(std::fs::metadata(&a).unwrap().len() < original.len() as u64 * 9 / 10);
        assert_eq!(known(&a).unwrap().mark.unwrap().quality, Some(80));
        assert_eq!(decode::fitting(&a, 999, 999).unwrap().dimensions(), (640, 480));
        assert_eq!(details(&a).title, "Kikötő");
        // Clean copies are encrypted, too, and open without a question.
        let copies = dir.path("copies");
        std::fs::create_dir_all(&copies).unwrap();
        let went = clean(std::slice::from_ref(&a), Clean::All, Some(&copies), &bin, &stop, |_| {});
        let steps = went.entry.unwrap().steps;
        assert!(matches!(&steps[..], [Back::Copy { path, .. }] if *path == copies.join("a.jpg.age")));
        let copy = copies.join("a.jpg.age");
        assert!(!is_locked(&copy) && learn(&copy) && details(&copy).title.is_empty());
        assert!(std::fs::read(&copy).unwrap().starts_with(INTRO.as_bytes()));
        let went = clean(std::slice::from_ref(&a), Clean::All, None, &bin, &stop, |_| {});
        assert!(details(&a).title.is_empty() && learn(&a));
        let mut journal = Journal::open(&dir.path("undo.json"));
        journal.push(went.entry.unwrap()).unwrap();
        assert!(journal.undo(&bin).unwrap().left.is_empty());
        assert!(learn(&a) && details(&a).title == "Kikötő");
        nowhere(&dir, &["Kikötő"]);
        forget();
    }
}
