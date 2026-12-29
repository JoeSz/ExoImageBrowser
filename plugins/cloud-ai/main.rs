// Models of services in the internet, with the key of the user. A plugin of ExoImageBrowser that is off until the user switches it on:
// nothing else in the program can send a picture there (plugins/common/work.rs).

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod keys;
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
