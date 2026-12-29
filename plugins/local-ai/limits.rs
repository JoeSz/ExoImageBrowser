// What this plugin can reach: this computer and the own network, whatever the settings say. It knows no key. (The plugin "cloud-ai" has
// another file in this place.)

use std::collections::BTreeMap;

use super::net::Place;

/// Nothing farther than this is ever connected.
pub const MOST: Place = Place::Network;

pub fn key_for(_url: &str) -> Result<Option<String>, String> {
    Ok(None)
}

pub fn more(_action: &str, _settings: &BTreeMap<String, String>) -> Result<serde_json::Value, String> {
    Err("unknown action".into())
}
