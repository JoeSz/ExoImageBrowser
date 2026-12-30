// Draws the map under the pictures: a simple one that needs no internet, or OpenStreetMap if the user has switched it on. A plugin of
// ExoImageBrowser. Where the pictures were taken it does not know: the bubbles are drawn by the program.
//
// The settings of the order "draw":
//   lon, lat, zoom        the middle, and how near (0 the whole world in 256 pixels, each step twice as large)
//   width, height         of the picture, in pixels
//   water, land, river, border    colours of the simple map, "#rrggbb"
//   tiles, store          OpenStreetMap: the address with {z}, {x} and {y}, and a folder for what was loaded; empty: the simple map
//   load                  "yes": squares that are missing are loaded first
// The answer is a picture (three bytes for each pixel). Before it {"type":"missing","count":3}: so many squares are not there yet, the simple
// map stands in their place; and {"type":"trouble","why":"…"} if loading has failed.

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod draw;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/messages.rs"]
#[allow(dead_code)]
mod messages;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/shared_memory.rs"]
#[allow(dead_code)]
mod shared_memory;
mod tiles;
mod world;

use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use serde_json::json;
use tiny_skia::Pixmap;

use draw::{colour, Colours, View};
use messages::{say, unpack, ActionNews, ActionOrder};
use shared_memory::SharedMemory;
use tiles::{Store, Tile};

const STOPPED: &str = "stopped";
/// No window is larger.
const LARGEST_SIDE: u32 = 16_384;

fn main() {
    let (sender, orders) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    // Read on a thread of its own, so "cancel" is seen during the work.
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
            let Some(order) = unpack(&line) else { continue };
            // (For the order that is being worked on.)
            stopped.store(matches!(order, ActionOrder::Cancel), Ordering::Relaxed);
            if sender.send(order).is_err() {
                return;
            }
        }
        // The program is gone: a square may still be on its way.
        std::process::exit(0);
    });
    while let Ok(order) = orders.recv() {
        let ActionOrder::Run { action, settings, .. } = order else { continue };
        let went = match action.as_str() {
            "draw" => draw_map(&settings, &stop).and_then(|picture| give(&picture, &orders)),
            _ => Err("unknown action".into()),
        };
        match went {
            Ok(()) => say(&ActionNews::Done),
            Err(why) if why == STOPPED => say(&ActionNews::Cancelled),
            Err(reason) => say(&ActionNews::Failed { reason, gigabytes: None }),
        }
    }
}

fn draw_map(settings: &BTreeMap<String, String>, stop: &AtomicBool) -> Result<Pixmap, String> {
    let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
    let number = |name: &str| {
        get(name).parse::<f64>().ok().filter(|number| number.is_finite()).ok_or(format!("no {name}"))
    };
    let side = |name: &str| number(name).map(|side| (side as u32).clamp(1, LARGEST_SIDE));
    let view = View {
        lon: number("lon")?.clamp(-180.0, 180.0),
        lat: number("lat")?.clamp(-90.0, 90.0),
        zoom: number("zoom")?.clamp(0.0, 20.0),
        width: side("width")?,
        height: side("height")?,
    };
    let colours = Colours {
        water: colour(get("water"), [44, 79, 116]),
        land: colour(get("land"), [37, 48, 44]),
        river: colour(get("river"), [63, 108, 153]),
        border: colour(get("border"), [150, 120, 80]),
    };
    let mut picture = draw::simple(&view, &colours).ok_or("no picture of this size")?;
    let Some(store) = Store::new(get("tiles"), Path::new(get("store"))) else { return Ok(picture) };
    let (seen, side) = tiles::seen(&view);
    if get("load") == "yes" {
        let old: Vec<Tile> =
            seen.iter().map(|(tile, ..)| *tile).filter(|tile| store.known(*tile).1).collect();
        if let Err(why) = store.load_all(old, stop) {
            say(&json!({ "type": "trouble", "why": why }));
        }
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
    }
    let mut missing = 0;
    for (tile, x, y) in seen {
        let (known, old) = store.known(tile);
        missing += usize::from(old);
        if let Some(known) = known {
            draw::put(&mut picture, &known, x, y, side);
        }
    }
    say(&json!({ "type": "missing", "count": missing }));
    Ok(picture)
}

/// Into memory that the program makes for it.
fn give(picture: &Pixmap, orders: &Receiver<ActionOrder>) -> Result<(), String> {
    let (width, height) = (picture.width(), picture.height());
    say(&ActionNews::Image { width, height, channels: 3 });
    let Ok(ActionOrder::Memory { name }) = orders.recv() else { return Err(STOPPED.into()) };
    let length = width as usize * height as usize * 3;
    let memory = SharedMemory::open(&name, length).map_err(|error| error.to_string())?;
    // SAFETY: the program waits for "done" and does not touch the memory until then.
    let bytes = unsafe { memory.bytes_mut(0, length) };
    // (Everything is covered: there is no transparent pixel.)
    for (to, [r, g, b, _]) in bytes.as_chunks_mut::<3>().0.iter_mut().zip(picture.data().as_chunks::<4>().0) {
        *to = [*r, *g, *b];
    }
    Ok(())
}
