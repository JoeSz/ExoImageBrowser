// Example of a plugin that is loaded into ExoImageBrowser (docs/developer/en.md, "A first plugin"). Build it with:
//   rustc --edition 2021 -O --crate-type cdylib -o example-library.so main.rs      (Windows: .dll, macOS: .dylib)
// and put the library together with plugin.toml into the folder example-library, in the folder of the plugins that the page "Plugins" of the
// settings names.
//
// It gets the address of the pixels, so nothing is copied; but if it crashes, the browser does, too. A program of its own
// (plugins/example-program) is the better choice for most things.

use std::ffi::{c_char, c_void, CStr, CString};

// The same as in docs/exoimageviewer_plugin.h of ExoImageViewer: a library for one of the two programs also works in the other one.
#[repr(C)]
pub struct ExoImage {
    size: u32,
    width: u32,
    height: u32,
    /// 3, or 4 if one can see through the picture.
    channels: u32,
    /// From one row to the next, in bytes.
    stride: u64,
    pixels: *const u8,
    path: *const c_char,
}

#[repr(C)]
pub struct ExoHost {
    size: u32,
    context: *mut c_void,
    new_image: extern "C" fn(*mut c_void, u32, u32, u32) -> *mut u8,
    set_text: extern "C" fn(*mut c_void, *const c_char),
    /// Not 0: the user has stopped it.
    progress: extern "C" fn(*mut c_void, f32) -> i32,
    fail: extern "C" fn(*mut c_void, *const c_char),
}

#[no_mangle]
pub extern "C" fn exoimageviewer_plugin_api() -> u32 {
    1
}

/// 0: it worked.
///
/// # Safety
/// Called by the browser with structures that live until this returns.
#[no_mangle]
pub unsafe extern "C" fn exoimageviewer_plugin_run(
    action: *const c_char,
    image: *const ExoImage,
    host: *const ExoHost,
) -> i32 {
    let (action, image, host) = unsafe { (CStr::from_ptr(action), &*image, &*host) };
    match action.to_bytes() {
        b"grey" => unsafe { grey(image, host) },
        b"about" => {
            let (width, height) = (image.width, image.height);
            let pixels = (0..height as usize)
                .flat_map(|y| unsafe { row(image, y) }.chunks_exact(image.channels as usize));
            let sum: u64 = pixels.map(|pixel| u64::from(brightness(pixel))).sum();
            let percent = sum * 100 / (u64::from(width) * u64::from(height) * 255).max(1);
            let text =
                CString::new(format!("{width} x {height}\nbrightness: {percent} %")).unwrap_or_default();
            (host.set_text)(host.context, text.as_ptr());
            0
        }
        b"slow" => {
            for step in 0..100 {
                if (host.progress)(host.context, step as f32 / 100.0) != 0 {
                    return 1;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            0
        }
        _ => {
            (host.fail)(host.context, c"unknown action".as_ptr());
            1
        }
    }
}

/// Red, green and blue do not look equally bright.
fn brightness(pixel: &[u8]) -> u32 {
    (u32::from(pixel[0]) * 299 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 114) / 1000
}

unsafe fn row(image: &ExoImage, y: usize) -> &[u8] {
    let length = image.width as usize * image.channels as usize;
    unsafe { std::slice::from_raw_parts(image.pixels.add(y * image.stride as usize), length) }
}

unsafe fn grey(image: &ExoImage, host: &ExoHost) -> i32 {
    let target = (host.new_image)(host.context, image.width, image.height, image.channels);
    if target.is_null() {
        // The browser already knows why.
        return 1;
    }
    let channels = image.channels as usize;
    for y in 0..image.height as usize {
        let from = unsafe { row(image, y) };
        // (In the new picture the rows follow each other without a gap.)
        let to = unsafe { std::slice::from_raw_parts_mut(target.add(y * from.len()), from.len()) };
        for (to, from) in to.chunks_exact_mut(channels).zip(from.chunks_exact(channels)) {
            to.copy_from_slice(from);
            to[..3].fill(brightness(from) as u8);
        }
        if (host.progress)(host.context, (y + 1) as f32 / image.height as f32) != 0 {
            return 1;
        }
    }
    0
}
