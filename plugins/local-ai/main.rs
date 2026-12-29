// Models on this computer or in the own network: Ollama, LM Studio, Lemonade. A plugin of ExoImageBrowser (plugins/common/work.rs).

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/shared_memory.rs"]
#[allow(dead_code)]
mod shared_memory;
#[path = "../common/work.rs"]
mod work;

fn main() {
    work::serve();
}
