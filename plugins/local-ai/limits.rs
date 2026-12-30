// What this plugin can reach: this computer and the own network, whatever the settings say. It knows no key. (The plugin "cloud-ai" has
// another file in this place.)

use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

use super::messages::ActionOrder;
use super::net::Place;

/// Nothing farther than this is ever connected.
pub const MOST: Place = Place::Network;

pub fn key_for(_url: &str) -> Result<Option<String>, String> {
    Ok(None)
}

/// "ollama": starts the one that was set up in `folder`, with the models in `models`, and holds it until the order is cancelled (guard.rs).
pub fn more(
    action: &str,
    settings: &BTreeMap<String, String>,
    orders: &Receiver<ActionOrder>,
) -> Result<serde_json::Value, String> {
    let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
    match action {
        "ollama" => {
            super::guard::hold(get("folder"), get("models"), orders).map(|()| serde_json::Value::Null)
        }
        _ => Err("unknown action".into()),
    }
}
