// Models on this computer or in the own network: Ollama, LM Studio, Lemonade. A plugin of ExoImageBrowser (plugins/common/work.rs).

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod guard;
mod limits;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/messages.rs"]
#[allow(dead_code)]
mod messages;
#[path = "../../src/ai/net.rs"]
#[allow(dead_code)]
mod net;
#[path = "../common/server.rs"]
#[allow(dead_code)]
mod server;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/setup/mod.rs"]
#[allow(dead_code)]
mod setup;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/shared_memory.rs"]
#[allow(dead_code)]
mod shared_memory;
#[path = "../common/work.rs"]
mod work;

fn main() {
    let mut given = std::env::args_os().skip(1);
    if given.next().is_some_and(|first| first == guard::GUARD) {
        let (folder, models) = (given.next().unwrap_or_default(), given.next().unwrap_or_default());
        return guard::stand(folder.as_ref(), models.as_ref());
    }
    work::serve();
}
