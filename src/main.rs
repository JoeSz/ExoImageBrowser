// The command line; what there is: `exoimagebrowser --help` (src/command.rs).

// No console window on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use exoimagebrowser_app::handover::{self, Wanted};
use exoimagebrowser_app::{app, command, settings, start};
use std::io::{stderr, stdout, BufWriter, IsTerminal};

fn main() {
    let data = settings::data_folder;
    match start::parse(std::env::args_os().skip(1)) {
        start::Command::Version => {
            command::use_console();
            println!("ExoImageBrowser {}", env!("CARGO_PKG_VERSION"));
        }
        start::Command::Help => {
            command::use_console();
            println!("{}", command::help(&data()));
        }
        start::Command::Wrong(option) => {
            command::use_console();
            eprintln!("{}", command::wrong(&data(), &option));
            std::process::exit(command::FAILED);
        }
        start::Command::Index => {
            command::use_console();
            std::process::exit(command::index_only(&data(), stderr().is_terminal(), &mut stderr()));
        }
        start::Command::Integrate(on) => {
            command::use_console();
            std::process::exit(command::integrate(&data(), on, &mut stderr()));
        }
        start::Command::Search(wish) if wish.open => show(Wanted::Search(wish.search)),
        start::Command::Search(wish) => {
            command::use_console();
            let screen = stdout().is_terminal();
            let mut out = BufWriter::new(stdout());
            let code = command::search(&data(), &wish, screen, &mut out, &mut stderr());
            // (`exit` ends without this; and nobody may read any more.)
            let _ = std::io::Write::flush(&mut out);
            std::process::exit(code);
        }
        start::Command::Run(target) => run(target, None),
        start::Command::Select(picture) => show(Wanted::Picture(picture)),
    }
}

/// In the window that runs already; without one like any other start.
fn show(wanted: Wanted) {
    if handover::hand_over(&wanted) {
        return;
    }
    match wanted {
        Wanted::Picture(picture) => run(start::target_of(&picture), None),
        Wanted::Search(search) => run(start::Target::default(), Some(search)),
    }
}

fn run(target: start::Target, search: Option<exoimagebrowser_app::index::Search>) {
    if let Err(error) = app::run(target, search) {
        eprintln!("exoimagebrowser: {error}");
        std::process::exit(1);
    }
}
