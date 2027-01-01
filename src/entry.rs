// The start of the program: what the command line wants; what there is: `exoimagebrowser --help` (src/command.rs).

use crate::handover::{self, Wanted};
use crate::{app, command, keeps, start};
use std::io::{stderr, stdout, BufWriter, IsTerminal};

pub fn run_program() {
    // (First of all: it is about the environment.)
    exocommon::own_menus();
    // (A call on the command line moves nothing: a window may be open.)
    let keeps = keeps::open_only;
    match start::parse(std::env::args_os().skip(1)) {
        start::Command::Version => {
            command::use_console();
            println!("ExoImageBrowser {}", env!("CARGO_PKG_VERSION"));
        }
        start::Command::Help => {
            command::use_console();
            println!("{}", command::help(&keeps()));
        }
        start::Command::Wrong(option) => {
            command::use_console();
            eprintln!("{}", command::wrong(&keeps(), &option));
            std::process::exit(command::FAILED);
        }
        start::Command::Index => {
            command::use_console();
            std::process::exit(command::index_only(&keeps(), stderr().is_terminal(), &mut stderr()));
        }
        start::Command::Integrate(on) => {
            command::use_console();
            std::process::exit(command::integrate(&keeps(), on, &mut stderr()));
        }
        start::Command::Search(wish) if wish.open => show(Wanted::Search(wish.search)),
        start::Command::Search(wish) => {
            command::use_console();
            let screen = stdout().is_terminal();
            let mut out = BufWriter::new(stdout());
            let code = command::search(&keeps(), &wish, screen, &mut out, &mut stderr());
            // (`exit` ends without this; and nobody may read any more.)
            let _ = std::io::Write::flush(&mut out);
            std::process::exit(code);
        }
        // (The one that is there may want to stay the only one, or be only an icon beside the clock.)
        start::Command::Run(target)
            if handover::call_back(target.folder.as_deref(), target.picture.as_deref()) => {}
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
        Wanted::Window(folder) => run(start::Target { folder, ..Default::default() }, None),
    }
}

fn run(target: start::Target, search: Option<crate::index::Search>) {
    if let Err(error) = app::run(target, search) {
        eprintln!("exoimagebrowser: {error}");
        std::process::exit(1);
    }
}
