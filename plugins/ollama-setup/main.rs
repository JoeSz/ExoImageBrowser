// Sets Ollama up, loads models into it, and removes it again. A plugin of ExoImageBrowser that is needed once; the work itself is the shared
// code of the viewer (exoimage-core, setup/ollama.rs). Starting Ollama later is the work of the plugin "local-ai".
//
// Orders and their settings:
//   set-up   folder, models (folders), see (a model that sees pictures, or empty), translator (another one, or empty), size (of that one)
//   load     model: into the Ollama that runs
//   remove   folder: only one that was made here
// Meanwhile it says {"type":"step","step":1,"share":250} (1 the program, 2 the model, 3 its first start, 4 the one for translations; how
// much of 1000) and {"type":"ready","step":2,"model":"…"} for every model that is there.

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/messages.rs"]
#[allow(dead_code)]
mod messages;
#[path = "../../../ExoImageViewer/crates/exoimage-core/src/setup/mod.rs"]
#[allow(dead_code)]
mod setup;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use messages::{pack, unpack, ActionNews, ActionOrder};
use setup::computer;
use setup::download::STOPPED;
use setup::ollama::{self, Step, ADDRESS};

/// The program wants no more, or is gone.
static STOP: AtomicBool = AtomicBool::new(false);
static WORKS: AtomicBool = AtomicBool::new(false);

/// Started with this it does the work.
const WORKER: &str = "--work";

/// While Ollama is set up it runs, and it may not stay behind. But a plugin that does not stop at once is ended by force. So the work is done
/// by a second process with the same input and output: that one sees the end of its input, and tidies up.
fn main() {
    if std::env::args().nth(1).as_deref() == Some(WORKER) {
        return work();
    }
    let went = std::env::current_exe().and_then(|own| {
        let mut worker = std::process::Command::new(own);
        worker.arg(WORKER);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut worker, 0x0800_0000);
        worker.status()
    });
    if let Err(error) = went {
        tell(&ActionNews::Failed { reason: error.to_string(), gigabytes: None });
    }
}

/// (Not `messages::say`: that one ends at once if nobody listens any more.)
fn tell(message: &impl Serialize) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&pack(message)).and_then(|()| out.flush());
}

fn work() {
    let (sender, orders) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
            match unpack(&line) {
                Some(ActionOrder::Cancel) => STOP.store(true, Ordering::Relaxed),
                Some(order) => _ = sender.send(order),
                None => {}
            }
        }
        // The program is gone. What is loaded stays, Ollama does not.
        STOP.store(true, Ordering::Relaxed);
        let begun = Instant::now();
        while WORKS.load(Ordering::Relaxed) && begun.elapsed() < Duration::from_secs(150) {
            std::thread::sleep(Duration::from_millis(50));
        }
        ollama::end();
        std::process::exit(0);
    });
    while let Ok(order) = orders.recv() {
        let ActionOrder::Run { action, settings, .. } = order else { continue };
        WORKS.store(true, Ordering::Relaxed);
        let went = match action.as_str() {
            "set-up" => set_up(&settings),
            "load" => load(of(&settings, "model"), 2, 0),
            "remove" => ollama::remove(Path::new(of(&settings, "folder"))).map_err(|error| error.to_string()),
            _ => Err("unknown action".into()),
        };
        // (From now on it is started when it is needed.)
        ollama::end();
        match went {
            Ok(()) => {
                tell(&ActionNews::Data { data: Value::Null });
                tell(&ActionNews::Done);
            }
            Err(why) if why == STOPPED => tell(&ActionNews::Cancelled),
            Err(reason) => tell(&ActionNews::Failed { reason, gigabytes: None }),
        }
        WORKS.store(false, Ordering::Relaxed);
    }
}

fn of<'a>(settings: &'a BTreeMap<String, String>, name: &str) -> &'a str {
    settings.get(name).map(String::as_str).unwrap_or_default()
}

/// Says how far it is, but only what can be seen.
struct Far(Cell<(i32, u64)>);

impl Far {
    fn new() -> Far {
        Far(Cell::new((0, 0)))
    }

    fn is(&self, step: i32, loaded: u64, all: u64) {
        let now = (step, (loaded.saturating_mul(1000) / all.max(1)).min(1000));
        if self.0.replace(now) != now {
            tell(&json!({ "type": "step", "step": now.0, "share": now.1 }));
        }
    }
}

fn set_up(settings: &BTreeMap<String, String>) -> Result<(), String> {
    let (folder, models) = (Path::new(of(settings, "folder")), Path::new(of(settings, "models")));
    if !folder.is_absolute() || !models.is_absolute() {
        return Err("no folder".into());
    }
    let see = Some(of(settings, "see")).filter(|name| !name.is_empty());
    let far = Far::new();
    let steps = |step: Step, loaded: u64, all: u64| {
        let step = match step {
            Step::Program => 1,
            Step::Model => 2,
            Step::First => 3,
        };
        far.is(step, loaded, all);
    };
    ollama::run(folder, computer::card(), models, see, &steps, &STOP)?;
    // (Without the second one the first one works already.)
    if let Some(model) = see {
        tell(&json!({ "type": "ready", "step": 2, "model": model }));
    }
    let translator = of(settings, "translator");
    if !translator.is_empty() {
        load(translator, 4, of(settings, "size").parse().unwrap_or(0))?;
        tell(&json!({ "type": "ready", "step": 4, "model": translator }));
    }
    Ok(())
}

/// `size`: if it is known before.
fn load(model: &str, step: i32, size: u64) -> Result<(), String> {
    let far = Far::new();
    ollama::pull(ADDRESS, model, &|loaded, all| far.is(step, loaded, all.max(size)), &STOP)
}
