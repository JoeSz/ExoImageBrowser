// ExoImageBrowser: the file that is started. The program itself is in the library (src/entry.rs).

// No console window on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
mod starter;

#[cfg(target_os = "linux")]
fn main() {
    starter::main();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    exoimagebrowser_app::entry::run_program();
}
