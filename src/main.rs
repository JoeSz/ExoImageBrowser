// The command line: exoimagebrowser [FOLDER | PICTURE] [--select PICTURE]

// No console window on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use exoimagebrowser_app::{app, handover, start};

fn main() {
    match start::parse(std::env::args_os().skip(1)) {
        start::Command::Version => println!("ExoImageBrowser {}", env!("CARGO_PKG_VERSION")),
        start::Command::Help => println!("exoimagebrowser [FOLDER | PICTURE] [--select PICTURE]"),
        start::Command::Run(target) => run(target),
        // In the window that runs already; without one like any other start.
        start::Command::Select(picture) => {
            if !handover::hand_over(&picture) {
                run(start::target_of(&picture));
            }
        }
    }
}

fn run(target: start::Target) {
    if let Err(error) = app::run(target) {
        eprintln!("exoimagebrowser: {error}");
        std::process::exit(1);
    }
}
