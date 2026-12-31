// Opens encrypted pictures, and encrypts them again after a change: a plugin of ExoImageBrowser. The decrypted file goes into memory of the program and nowhere else; the passwords
// come through the input of this program and are never written anywhere.
//
// The settings of the order "open":
//   file              {"path":"…"}
//   key               the key of this file from an earlier answer: then nothing is slow. Or
//   passwords         a list: [{"password":"…","key-file":{"path":"…"}}, …]; the first one that fits is taken
//   memory, length    where the picture goes, and how much room there is: as much as the file has
// The answer: {"length":…,"key":"…","password":…,"slowness":…} (which one of the list it was, and how slow the password was made). If none
// fits: "wrong password".
// The settings of the order "seal", the way back: `passwords` (the first one counts), `slowness`, `memory` and `length` as above, and `plain`: so
// many bytes of the picture lie in the memory. The encrypted file takes their place; the answer is {"length":…,"key":"…"}.

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod age;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/messages.rs"]
#[allow(dead_code)]
mod messages;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/shared_memory.rs"]
#[allow(dead_code)]
mod shared_memory;

use base64::prelude::{Engine, BASE64_STANDARD};
use messages::{say, unpack, ActionNews, ActionOrder, FileName};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::PathBuf;

const WRONG: &str = "wrong password";

#[derive(serde::Deserialize)]
struct Password {
    password: String,
    #[serde(default, rename = "key-file")]
    key_file: FileName,
}

fn open(settings: &BTreeMap<String, String>) -> Result<Value, String> {
    let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
    let file: FileName = serde_json::from_str(get("file")).map_err(|_| "no file")?;
    let data = age::content(&PathBuf::from(file))?;
    let head = age::Head::read(&data)?;
    let known = BASE64_STANDARD.decode(get("key")).ok().and_then(|key| age::FileKey::try_from(key).ok());
    let (key, which) = match known {
        Some(key) => (key, None),
        None => {
            let passwords: Vec<Password> =
                serde_json::from_str(get("passwords")).map_err(|_| "no password")?;
            let mut found = None;
            for (which, one) in passwords.into_iter().enumerate() {
                let words = age::words(&one.password, &PathBuf::from(one.key_file))?;
                if let Some(key) = head.open(&words)? {
                    found = Some((key, Some(which)));
                    break;
                }
            }
            found.ok_or(WRONG)?
        }
    };
    let plain = head.plain(&key).ok_or("damaged")?;
    let length: usize = get("length").parse().unwrap_or(0);
    if plain.len() > length {
        return Err("damaged".into());
    }
    if !plain.is_empty() {
        let memory =
            shared_memory::SharedMemory::open(get("memory"), length).map_err(|error| error.to_string())?;
        // SAFETY: the program waits for the answer and does not touch the memory until then.
        unsafe { memory.bytes_mut(0, plain.len()) }.copy_from_slice(&plain);
    }
    let key = BASE64_STANDARD.encode(key);
    Ok(json!({ "length": plain.len(), "key": key, "password": which, "slowness": head.slowness }))
}

fn seal(settings: &BTreeMap<String, String>) -> Result<Value, String> {
    let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
    let number = |name: &str| get(name).parse::<usize>().map_err(|_| format!("no {name}"));
    let (length, plain, slowness) = (number("length")?, number("plain")?, number("slowness")?);
    if plain > length {
        return Err("no room".into());
    }
    let passwords: Vec<Password> = serde_json::from_str(get("passwords")).map_err(|_| "no password")?;
    let one = passwords.into_iter().next().ok_or("no password")?;
    let words = age::words(&one.password, &PathBuf::from(one.key_file))?;
    let memory =
        shared_memory::SharedMemory::open(get("memory"), length).map_err(|error| error.to_string())?;
    // SAFETY: the program has written it before the order, and waits for the answer.
    let (sealed, key) = age::seal(unsafe { memory.bytes(0, plain) }, &words, slowness.min(255) as u8)?;
    if sealed.len() > length {
        return Err("no room".into());
    }
    // SAFETY: as above.
    unsafe { memory.bytes_mut(0, sealed.len()) }.copy_from_slice(&sealed);
    Ok(json!({ "length": sealed.len(), "key": BASE64_STANDARD.encode(key) }))
}

fn main() {
    for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
        let Some(ActionOrder::Run { action, settings, .. }) = unpack(&line) else { continue };
        let done = match action.as_str() {
            "open" => open(&settings),
            "seal" => seal(&settings),
            _ => Err("unknown action".into()),
        };
        match done {
            Ok(data) => {
                say(&ActionNews::Data { data });
                say(&ActionNews::Done);
            }
            Err(reason) => say(&ActionNews::Failed { reason, gigabytes: None }),
        }
    }
}
