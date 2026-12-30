// What this plugin can reach: services in the internet, encrypted and with the key that the user has given for them.

use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

use serde_json::{json, Value};

use super::keys;
use super::messages::ActionOrder;
use super::net::Place;
use super::server::NO_KEY;

pub const MOST: Place = Place::Internet;

pub fn key_for(url: &str) -> Result<Option<String>, String> {
    keys::read(url).map(Some).ok_or_else(|| NO_KEY.into())
}

/// "key": keeps the key of a service (`server`, `key`; an empty one removes it). "has-key": whether there is one; never which.
pub fn more(
    action: &str,
    settings: &BTreeMap<String, String>,
    _orders: &Receiver<ActionOrder>,
) -> Result<Value, String> {
    let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
    match action {
        "key" => keys::write(get("server"), get("key").trim())?,
        "has-key" => {}
        _ => return Err("unknown action".into()),
    }
    Ok(json!({ "key": keys::read(get("server")).is_some() }))
}
