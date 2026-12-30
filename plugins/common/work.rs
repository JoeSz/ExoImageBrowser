// The work of the two plugins that talk to language models: "local-ai" for the models on this computer and in the own network, "cloud-ai"
// for those in the internet. What each of them may reach stands in its own module `limits`; everything else is the same.
//
// The settings of an order: server, kind ("ollama", "openai"), farthest ("here", "network", "internet"). Then
//   models    a list as data: [{"name":"…","sees":true,"cloud":""}, …]
//   ask       model (one of that list), system, text, schema (JSON, or empty), temperature, context, answer (tokens), and a JPEG file in
//             memory of the program: memory, length (both empty: no picture). Every piece of the answer comes as {"type":"piece","text":"…"}.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

use serde_json::{json, Value};

use super::limits::{self, key_for, MOST};
use super::messages::{say, unpack, ActionNews, ActionOrder};
use super::net::Place;
use super::server::{Kind, Model, Question, Server};
use super::shared_memory::SharedMemory;

/// When the user has stopped it.
pub const STOPPED: &str = "stopped";

pub fn serve() {
    // Read on a thread of its own, so "cancel" is seen during the work.
    let (sender, orders) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
            if unpack(&line).is_some_and(|order: ActionOrder| sender.send(order).is_err()) {
                return;
            }
        }
        // The program is gone: a request may still wait for its answer.
        std::process::exit(0);
    });
    while let Ok(order) = orders.recv() {
        let ActionOrder::Run { action, settings, .. } = order else { continue };
        let work = Work { set: &settings, orders: &orders };
        let done = match action.as_str() {
            "models" => work.models(),
            "ask" => work.ask(),
            other => limits::more(other, &settings, &orders),
        };
        match done {
            Ok(data) => {
                say(&ActionNews::Data { data });
                say(&ActionNews::Done);
            }
            Err(why) if why == STOPPED => say(&ActionNews::Cancelled),
            Err(reason) => say(&ActionNews::Failed { reason, gigabytes: None }),
        }
    }
}

struct Work<'a> {
    set: &'a BTreeMap<String, String>,
    orders: &'a Receiver<ActionOrder>,
}

impl Work<'_> {
    fn get(&self, name: &str) -> &str {
        self.set.get(name).map(String::as_str).unwrap_or_default()
    }

    fn server(&self) -> Result<Server, String> {
        // As far as the user has allowed, and never farther than this plugin can. (Without a word: only this computer.)
        let allowed = match self.get("farthest") {
            "network" => Place::Network,
            "internet" => Place::Internet,
            _ => Place::Here,
        };
        let kind = if self.get("kind") == "openai" { Kind::OpenAi } else { Kind::Ollama };
        let server = Server::new(kind, self.get("server"), allowed.min(MOST))?;
        // (The store of the system may want a password: it is not opened for a server on this computer.)
        let key = if server.place == Place::Here { None } else { key_for(self.get("server"))? };
        Ok(server.with_key(key))
    }

    fn models(&self) -> Result<Value, String> {
        let models = self.server()?.models()?;
        let one = |model: &Model| json!({ "name": model.name, "sees": model.sees, "cloud": model.cloud });
        Ok(models.iter().map(one).collect())
    }

    fn ask(&self) -> Result<Value, String> {
        let server = self.server()?;
        let model: Value = serde_json::from_str(self.get("model")).map_err(|_| "no model")?;
        let text = |name: &str| model[name].as_str().unwrap_or_default().to_string();
        let model = Model { name: text("name"), sees: model["sees"].as_bool(), cloud: text("cloud") };
        let length: usize = self.get("length").parse().unwrap_or(0);
        let memory = match length {
            0 => None,
            _ => Some(SharedMemory::open(self.get("memory"), length).map_err(|error| error.to_string())?),
        };
        // SAFETY: the program has written it before the order, and does not touch it until the answer.
        let picture = memory.as_ref().map(|memory| unsafe { memory.bytes(0, length) });
        let number = |name: &str, usual: usize| self.get(name).parse().unwrap_or(usual);
        let question = Question {
            model: &model,
            system: self.get("system"),
            text: self.get("text"),
            picture,
            schema: serde_json::from_str(self.get("schema")).ok(),
            temperature: self.get("temperature").parse().unwrap_or(0.1),
            context: number("context", 8192),
            answer: number("answer", 2048),
        };
        server.ask(&question, &mut |piece| {
            say(&json!({ "type": "piece", "text": piece }));
            match self.orders.try_recv() {
                Ok(ActionOrder::Cancel) | Err(TryRecvError::Disconnected) => Err(STOPPED.into()),
                _ => Ok(()),
            }
        })?;
        Ok(Value::Null)
    }
}
