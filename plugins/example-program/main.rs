// Example of a plugin that is a program of its own (docs/developer/en.md, "A first plugin"). Build it with
// "cargo build --release -p example-program" and put the program together with plugin.toml into the folder example-program, in the
// folder of the plugins that the page "Plugins" of the settings names.
//
// The program gets its orders as lines on its input, one JSON object each, and answers in the same way. All messages are described in
// docs/plugins.md of ExoImageViewer: a plugin of one program also runs in the other one.

use std::io::{BufRead, Write};
use std::sync::mpsc::{channel, Receiver};

use serde_json::{json, Value};

fn main() {
    // Read on a thread of its own, so that "cancel" is seen during the work.
    let (sender, messages) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            // What is no message is left out.
            if serde_json::from_str::<Value>(&line).is_ok_and(|message| sender.send(message).is_err()) {
                return;
            }
        }
    });
    // The end of the input: the browser does not need this program any more.
    while let Ok(message) = messages.recv() {
        // (What this program does not know is left out, too: a later version of the browser may say more.)
        if message["type"] != "run" {
            continue;
        }
        match run(&message, &messages) {
            Ok(()) => say(json!({ "type": "done" })),
            Err(why) if why == "cancel" => say(json!({ "type": "cancelled" })),
            Err(why) => say(json!({ "type": "failed", "reason": why })),
        }
    }
}

fn run(order: &Value, messages: &Receiver<Value>) -> Result<(), String> {
    match order["action"].as_str().unwrap_or_default() {
        "grey" => {
            let (mut pixels, channels) = picture(order)?;
            for pixel in pixels.chunks_exact_mut(channels) {
                let grey = brightness(pixel) as u8;
                // (A fourth value says how much one can see through: it stays.)
                pixel[..3].fill(grey);
            }
            give(order, &pixels, messages)
        }
        "about" => {
            let (pixels, channels) = picture(order)?;
            let (width, height) = (number(order, "width"), number(order, "height"));
            let sum: u64 = pixels.chunks_exact(channels).map(|pixel| u64::from(brightness(pixel))).sum();
            let percent = sum * 100 / (width * height * 255).max(1) as u64;
            say(json!({ "type": "text", "text": format!("{width} x {height}\nbrightness: {percent} %") }));
            Ok(())
        }
        "file" => {
            let path = order["path"].as_str().unwrap_or_default();
            let bytes = std::fs::metadata(path).map_err(|err| err.to_string())?.len();
            say(json!({ "type": "text", "text": format!("{bytes} bytes") }));
            Ok(())
        }
        "slow" => {
            for step in 0..100 {
                say(json!({ "type": "progress", "value": step as f32 / 100.0 }));
                std::thread::sleep(std::time::Duration::from_millis(100));
                if messages.try_recv().is_ok_and(|message| message["type"] == "cancel") {
                    return Err("cancel".into());
                }
            }
            Ok(())
        }
        _ => Err("unknown action".into()),
    }
}

fn number(order: &Value, name: &str) -> usize {
    order[name].as_u64().unwrap_or(0) as usize
}

/// Red, green and blue do not look equally bright.
fn brightness(pixel: &[u8]) -> u32 {
    (u32::from(pixel[0]) * 299 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 114) / 1000
}

/// The picture of the order, row after row, and how many bytes a pixel has: 3, or 4 if one can see through it.
fn picture(order: &Value) -> Result<(Vec<u8>, usize), String> {
    let channels = number(order, "channels");
    let mut pixels = vec![0; number(order, "width") * number(order, "height") * channels];
    memory::read(order["memory"].as_str().ok_or("no picture")?, &mut pixels)?;
    Ok((pixels, channels))
}

/// A picture as the answer, here as large as the one of the order: the browser makes room for it and says where.
fn give(order: &Value, pixels: &[u8], messages: &Receiver<Value>) -> Result<(), String> {
    let (width, height, channels) = (&order["width"], &order["height"], &order["channels"]);
    say(json!({ "type": "image", "width": width, "height": height, "channels": channels }));
    let answer = messages.recv().map_err(|err| err.to_string())?;
    match (answer["type"].as_str(), answer["name"].as_str()) {
        (Some("memory"), Some(name)) => memory::write(name, pixels),
        _ => Err("cancel".into()),
    }
}

/// One line, sent at once.
fn say(message: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

/// Linux: the name of the memory is that of a file, which also a script can open and map.
#[cfg(target_os = "linux")]
mod memory {
    use std::os::unix::fs::FileExt;

    pub fn read(name: &str, pixels: &mut [u8]) -> Result<(), String> {
        std::fs::File::open(name)
            .and_then(|file| file.read_exact_at(pixels, 0))
            .map_err(|err| err.to_string())
    }

    pub fn write(name: &str, pixels: &[u8]) -> Result<(), String> {
        let file = std::fs::File::options().write(true).open(name);
        file.and_then(|file| file.write_all_at(pixels, 0)).map_err(|err| err.to_string())
    }
}

/// Windows: a named file mapping. macOS: the name for shm_open.
#[cfg(not(target_os = "linux"))]
mod memory {
    use std::ffi::{c_char, c_void};

    #[cfg(windows)]
    fn map(name: &str, _length: usize) -> Result<*mut u8, String> {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenFileMappingA(access: u32, inherit: i32, name: *const c_char) -> *mut c_void;
            fn MapViewOfFile(
                mapping: *mut c_void,
                access: u32,
                high: u32,
                low: u32,
                length: usize,
            ) -> *mut c_void;
        }
        const READ_AND_WRITE: u32 = 6;
        let name = std::ffi::CString::new(name).map_err(|err| err.to_string())?;
        let address = unsafe {
            let mapping = OpenFileMappingA(READ_AND_WRITE, 0, name.as_ptr());
            if mapping.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            MapViewOfFile(mapping, READ_AND_WRITE, 0, 0, 0)
        };
        if address.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(address.cast())
    }

    #[cfg(not(windows))]
    fn map(name: &str, length: usize) -> Result<*mut u8, String> {
        extern "C" {
            fn shm_open(name: *const c_char, flags: i32, ...) -> i32;
            fn mmap(
                place: *mut c_void,
                length: usize,
                access: i32,
                flags: i32,
                file: i32,
                from: i64,
            ) -> *mut c_void;
        }
        let name = std::ffi::CString::new(name).map_err(|err| err.to_string())?;
        // Read and write, shared.
        let address = unsafe { mmap(std::ptr::null_mut(), length, 3, 1, shm_open(name.as_ptr(), 2), 0) };
        if address as isize == -1 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(address.cast())
    }

    // (The mappings stay until the program ends: enough for an example.)
    pub fn read(name: &str, pixels: &mut [u8]) -> Result<(), String> {
        let from = map(name, pixels.len())?;
        unsafe { std::ptr::copy_nonoverlapping(from, pixels.as_mut_ptr(), pixels.len()) };
        Ok(())
    }

    pub fn write(name: &str, pixels: &[u8]) -> Result<(), String> {
        let to = map(name, pixels.len())?;
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), to, pixels.len()) };
        Ok(())
    }
}
