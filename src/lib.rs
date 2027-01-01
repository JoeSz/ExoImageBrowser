// ExoImageBrowser: look through, sort and tidy up pictures.
// Copyright (C) 2026 Joe Szalai. Licensed under the GNU GPL, version 3 or later.

pub mod ai;
pub mod app;
pub mod blocks;
pub mod camera;
pub mod command;
pub mod decode;
pub mod describe;
pub mod describing;
pub mod dirs;
pub mod entry;
pub mod fields;
pub mod handover;
pub mod held;
pub mod index;
pub mod integrate;
pub mod keeps;
pub mod layers;
pub mod layout;
pub mod names;
pub mod notes;
pub mod ops;
pub mod pick;
pub mod plugins;
pub mod programs;
pub mod sealed;
pub mod seen;
pub mod settings;
pub mod start;
pub mod system_colours;
pub mod texts;
pub mod thumbs;
pub mod video;
pub mod wheel;

/// Linux: called by the starter (src/starter.rs). The result is the exit code of the program.
#[cfg(target_os = "linux")]
#[no_mangle]
pub extern "C" fn exoimagebrowser_main() -> i32 {
    entry::run_program();
    0
}
