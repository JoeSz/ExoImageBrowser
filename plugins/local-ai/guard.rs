// Ollama, started when it is needed, and ended with the program. A plugin can be ended by force at any time, and then nobody would end the
// Ollama that it has started. So a second process of this plugin starts it and does nothing else: it sees the end of its input, however that
// comes, and ends the Ollama. One that somebody else has started is never touched.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;

use serde_json::json;

use super::messages::{say, ActionOrder};
use super::setup::ollama;

/// Started with this: `stand`, for these two folders.
pub const GUARD: &str = "--guard-ollama";
const RUNS: &str = "runs";

/// The second process.
pub fn stand(folder: &Path, models: &Path) {
    let said = match ollama::make_sure(folder, models) {
        Ok(()) => RUNS.to_string(),
        Err(why) => why.replace('\n', " "),
    };
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{said}").and_then(|()| out.flush());
    if said == RUNS {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
    }
    ollama::end();
}

/// The order "ollama": says {"type":"runs"} as soon as it answers, and holds it until the order is cancelled.
pub fn hold(folder: &str, models: &str, orders: &Receiver<ActionOrder>) -> Result<(), String> {
    let mut guard = Command::new(std::env::current_exe().map_err(|error| error.to_string())?);
    guard.args([GUARD, folder, models]).stdin(Stdio::piped()).stdout(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut guard, 0x0800_0000);
    let mut guard = guard.spawn().map_err(|error| error.to_string())?;
    let mut line = String::new();
    if let Some(out) = guard.stdout.take() {
        let _ = BufReader::new(out).read_line(&mut line);
    }
    let runs = line.trim() == RUNS;
    if runs {
        say(&json!({ "type": "runs" }));
        while !matches!(orders.recv(), Ok(ActionOrder::Cancel) | Err(_)) {}
    }
    drop(guard.stdin.take());
    let _ = guard.wait();
    match line.trim() {
        _ if runs => Err(super::work::STOPPED.into()),
        "" => Err("it has not started".into()),
        why => Err(why.into()),
    }
}
