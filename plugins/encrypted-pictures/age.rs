// Files that are encrypted with a password in the format of age (age-encryption.org/v1), as ExoImageViewer writes them, too.

use base64::prelude::{Engine, BASE64_STANDARD, BASE64_STANDARD_NO_PAD};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::hkdf::{KeyType, Salt, HKDF_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use ring::{digest, hmac};
use std::io::Read;
use std::path::Path;

pub const INTRO: &str = "age-encryption.org/v1";
const ARMOR: &str = "-----BEGIN AGE ENCRYPTED FILE-----";
pub const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
/// More is not tried: a file could stop the computer with it. (Usual are 18: about a second and 256 MB of memory.)
const MOST_SLOWNESS: u8 = 22;
/// What is written is never less slow than this.
const LEAST_SLOWNESS: u8 = 18;
/// No picture file is larger.
const LONGEST: u64 = 1 << 30;
const LONGEST_KEY_FILE: u64 = 16 << 20;

pub type FileKey = [u8; 16];

/// What the key is made of: the sum of the key file as text, then the password. `key_file`: may be empty.
pub fn words(password: &str, key_file: &Path) -> Result<Vec<u8>, String> {
    let mut words = Vec::new();
    if !key_file.as_os_str().is_empty() {
        let mut data = Vec::new();
        let file = std::fs::File::open(key_file).map_err(|error| format!("key file: {error}"))?;
        file.take(LONGEST_KEY_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|error| format!("key file: {error}"))?;
        if data.is_empty() || data.len() as u64 > LONGEST_KEY_FILE {
            return Err("key file: empty or longer than 16 MB".into());
        }
        let sum = digest::digest(&digest::SHA256, &data);
        words.extend(sum.as_ref().iter().flat_map(|byte| format!("{byte:02x}").into_bytes()));
    }
    words.extend_from_slice(password.as_bytes());
    Ok(words)
}

/// The encrypted content, also of a file that is written as text.
pub fn content(path: &Path) -> Result<Vec<u8>, String> {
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
    Ok(data)
}

pub fn cipher(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32 bytes"))
}

struct Long32;

impl KeyType for Long32 {
    fn len(&self) -> usize {
        32
    }
}

pub fn derived(from: &[u8], salt: &[u8], purpose: &[u8]) -> [u8; 32] {
    let mut key = [0; 32];
    let extracted = Salt::new(HKDF_SHA256, salt).extract(from);
    extracted.expand(&[purpose], Long32).and_then(|long| long.fill(&mut key)).expect("32 bytes are allowed");
    key
}

/// The number of a chunk, and whether it is the last one.
pub fn nonce(number: u64, last: bool) -> Nonce {
    let mut bytes = [0; 12];
    bytes[3..11].copy_from_slice(&number.to_be_bytes());
    bytes[11] = last.into();
    Nonce::assume_unique_for_key(bytes)
}

pub fn key_of(words: &[u8], salt: &[u8], slowness: u8) -> Result<LessSafeKey, String> {
    let params = scrypt::Params::new(slowness, 8, 1, 32).map_err(|error| error.to_string())?;
    let mut key = [0; 32];
    let salt = [b"age-encryption.org/v1/scrypt", salt].concat();
    scrypt::scrypt(words, &salt, &params, &mut key).map_err(|error| error.to_string())?;
    Ok(cipher(&key))
}

/// What stands before the picture.
pub struct Head<'a> {
    salt: Vec<u8>,
    pub slowness: u8,
    /// The key of the file, encrypted with the password.
    body: Vec<u8>,
    signed: &'a [u8],
    sum: Vec<u8>,
    rest: &'a [u8],
}

impl Head<'_> {
    pub fn read(data: &[u8]) -> Result<Head<'_>, String> {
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
    pub fn open(&self, words: &[u8]) -> Result<Option<FileKey>, String> {
        let mut body = self.body.clone();
        let key = key_of(words, &self.salt, self.slowness)?;
        let Ok(key) = key.open_in_place(nonce(0, false), Aad::empty(), &mut body) else { return Ok(None) };
        let key = FileKey::try_from(&*key).map_err(|_| "damaged")?;
        let check = hmac::Key::new(hmac::HMAC_SHA256, &derived(&key, &[], b"header"));
        hmac::verify(&check, self.signed, &self.sum).map_err(|_| "damaged")?;
        Ok(Some(key))
    }

    pub fn plain(&self, key: &FileKey) -> Option<Vec<u8>> {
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

/// The encrypted file, and its key. It is read again before it counts: the file from before is gone after this.
pub fn seal(plain: &[u8], words: &[u8], slowness: u8) -> Result<(Vec<u8>, FileKey), String> {
    let random = || -> Result<[u8; 16], String> {
        let mut bytes = [0; 16];
        SystemRandom::new().fill(&mut bytes).map_err(|_| "no random numbers")?;
        Ok(bytes)
    };
    let slowness = slowness.clamp(LEAST_SLOWNESS, MOST_SLOWNESS);
    let (key, salt, start): (FileKey, _, _) = (random()?, random()?, random()?);
    let mut body = key.to_vec();
    key_of(words, &salt, slowness)?
        .seal_in_place_append_tag(nonce(0, false), Aad::empty(), &mut body)
        .map_err(|_| "too long")?;
    let base64 = |bytes: &[u8]| BASE64_STANDARD_NO_PAD.encode(bytes);
    let head = format!("{INTRO}\n-> scrypt {} {slowness}\n{}\n---", base64(&salt), base64(&body));
    let sign = hmac::Key::new(hmac::HMAC_SHA256, &derived(&key, &[], b"header"));
    let sum = hmac::sign(&sign, head.as_bytes());
    let mut out = [head.as_bytes(), b" ", base64(sum.as_ref()).as_bytes(), b"\n", &start].concat();
    let payload = cipher(&derived(&key, &start, b"payload"));
    let count = plain.len().div_ceil(CHUNK).max(1);
    for n in 0..count {
        let mut chunk = plain[n * CHUNK..plain.len().min((n + 1) * CHUNK)].to_vec();
        payload
            .seal_in_place_append_tag(nonce(n as u64, n + 1 == count), Aad::empty(), &mut chunk)
            .map_err(|_| "too long")?;
        out.extend(chunk);
    }
    let again = Head::read(&out)?;
    let found = again.open(words)?.and_then(|found| again.plain(&found));
    if found.as_deref() != Some(plain) {
        return Err("reading it again gave something else".into());
    }
    Ok((out, key))
}
