// The servers that run language models, as the rest of the program sees them. The talk with them is the work of two plugins: "local-ai" for
// this computer and the own network, "cloud-ai" for services in the internet (plugins/common/work.rs). Here is no way to a server.

use crate::ai::net::{place_of_server, Place, FAR, OPEN};
use crate::plugins::{self, CLOUD_AI, LOCAL_AI, OFF};
use exoimage_core::plugins::shared_memory::SharedMemory;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ollama,
    /// LM Studio, Lemonade, OpenAI and all others with its language.
    OpenAi,
}

/// Name, address and language of those that are looked for.
pub const KNOWN: [(&str, &str, Kind); 3] = [
    ("Ollama", "http://127.0.0.1:11434", Kind::Ollama),
    ("LM Studio", "http://127.0.0.1:1234/v1", Kind::OpenAi),
    ("Lemonade", "http://127.0.0.1:13305/v1", Kind::OpenAi),
];

/// The usual service in the internet.
pub const OPENAI: &str = "https://api.openai.com/v1";

/// (The words of the plugins.)
pub const TOO_LONG: &str = "the answer became too long";
pub const NO_KEY: &str = "no key";

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub name: String,
    /// It understands pictures; None: the server does not say.
    pub sees: Option<bool>,
    /// Where it really runs if that is somewhere else than the server.
    pub cloud: String,
}

#[derive(Debug)]
pub struct Server {
    kind: Kind,
    /// Without a slash at the end.
    url: String,
    place: Place,
    farthest: Place,
}

/// What a model is asked.
pub struct Question<'a> {
    pub model: &'a Model,
    pub system: &'a str,
    pub text: &'a str,
    /// A JPEG file.
    pub picture: Option<&'a [u8]>,
    /// The form of the answer (JSON schema); None: plain text.
    pub schema: Option<Value>,
    pub temperature: f64,
    /// Tokens: all together, and those of the answer.
    pub context: usize,
    pub answer: usize,
}

impl Server {
    /// `farthest`: farther servers are refused. One in the internet does not depend on that, but on its plugin being switched on.
    pub fn new(kind: Kind, url: &str, farthest: Place) -> Result<Server, String> {
        let url = url.trim().trim_end_matches('/').to_string();
        let place = place_of_server(&url).ok_or_else(|| format!("unknown address: {url}"))?;
        let server = Server { kind, url, place, farthest };
        match place {
            Place::Internet if !server.url.starts_with("https://") => return Err(OPEN.into()),
            Place::Internet => {}
            _ if place > farthest => return Err(FAR.into()),
            _ => {}
        }
        if !plugins::is_on(server.plugin()) {
            return Err(format!("{OFF}{}", server.plugin()));
        }
        Ok(server)
    }

    pub fn farthest(&self) -> Place {
        self.farthest
    }

    fn plugin(&self) -> &'static str {
        if self.place == Place::Internet {
            CLOUD_AI
        } else {
            LOCAL_AI
        }
    }

    fn set(&self) -> Vec<(&'static str, String)> {
        let farthest = if self.place == Place::Internet { Place::Internet } else { self.farthest };
        let kind = if self.kind == Kind::OpenAi { "openai" } else { "ollama" };
        vec![("server", self.url.clone()), ("kind", kind.into()), ("farthest", farthest.name().into())]
    }

    pub fn models(&self) -> Result<Vec<Model>, String> {
        let list = plugins::order(self.plugin(), "models", self.set(), Arc::default(), None)?;
        let model = |model: &Value| {
            Some(Model {
                name: model["name"].as_str()?.to_string(),
                sees: model["sees"].as_bool(),
                cloud: model["cloud"].as_str().unwrap_or_default().to_string(),
            })
        };
        Ok(list.as_array().into_iter().flatten().filter_map(model).collect())
    }

    /// Asks, and gives every piece of the answer as it comes; the first one means that the model is there. An error of `piece` stops it.
    pub fn ask(
        &self,
        question: &Question,
        piece: &mut dyn FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let model = question.model;
        let mut set = self.set();
        set.extend([
            ("model", json!({ "name": model.name, "sees": model.sees, "cloud": model.cloud }).to_string()),
            ("system", question.system.to_string()),
            ("text", question.text.to_string()),
            ("schema", question.schema.as_ref().map(Value::to_string).unwrap_or_default()),
            ("temperature", question.temperature.to_string()),
            ("context", question.context.to_string()),
            ("answer", question.answer.to_string()),
        ]);
        // (It lives until the plugin has answered.)
        let mut given = None;
        if let Some(picture) = question.picture.filter(|picture| !picture.is_empty()) {
            let memory = SharedMemory::create(picture.len()).map_err(|error| error.to_string())?;
            // SAFETY: the plugin does not know of the memory yet.
            unsafe { memory.bytes_mut(0, picture.len()) }.copy_from_slice(picture);
            set.extend([("memory", memory.name().to_string()), ("length", picture.len().to_string())]);
            given = Some(memory);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (say, said) = channel::<String>();
        let other = move |message: &Value| {
            if message["type"] == "piece" {
                let _ = say.send(message["text"].as_str().unwrap_or_default().to_string());
            }
        };
        let (plugin, cancelled) = (self.plugin(), stop.clone());
        let mut stopped = None;
        let went = std::thread::scope(|scope| {
            let work =
                scope.spawn(move || plugins::order(plugin, "ask", set, cancelled, Some(Box::new(other))));
            // (Ends when the order has ended: then nobody can say anything any more.)
            for text in said {
                if stopped.is_none() {
                    if let Err(why) = piece(&text) {
                        stop.store(true, Ordering::Relaxed);
                        stopped = Some(why);
                    }
                }
            }
            work.join().unwrap_or_else(|_| Err("the plugin has ended".into()))
        });
        drop(given);
        match stopped {
            Some(why) => Err(why),
            None => went.map(|_| ()),
        }
    }
}

/// Whether there is a key for this service; `new`: it is kept from now on ("" removes the old one). Waits.
pub fn key(url: &str, new: Option<&str>) -> Result<bool, String> {
    let mut set = vec![("server", url.to_string())];
    set.extend(new.map(|key| ("key", key.to_string())));
    let action = if new.is_some() { "key" } else { "has-key" };
    Ok(plugins::order(CLOUD_AI, action, set, Arc::default(), None)?["key"] == true)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// The paths and the contents of the requests.
    type Asked = Arc<Mutex<Vec<(String, Value)>>>;

    /// A server that answers by the path, and remembers what it was asked.
    pub fn serve(answers: Vec<(&'static str, String)>) -> (String, Asked) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        std::thread::spawn(move || {
            let mut answers = answers;
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let (mut request, mut block) = (Vec::new(), [0; 65536]);
                let (head, length) = loop {
                    let count = stream.read(&mut block).unwrap();
                    request.extend_from_slice(&block[..count]);
                    if let Some(end) = request.windows(4).position(|four| four == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&request[..end]).to_string();
                        let length = head.to_lowercase().lines().find_map(|line| {
                            line.strip_prefix("content-length:")?.trim().parse::<usize>().ok()
                        });
                        break (head, end + 4 + length.unwrap_or(0));
                    }
                };
                while request.len() < length {
                    let count = stream.read(&mut block).unwrap();
                    request.extend_from_slice(&block[..count]);
                }
                let path = head.split_whitespace().nth(1).unwrap_or_default().to_string();
                let start = head.len() + 4;
                let body = serde_json::from_slice(&request[start..]).unwrap_or_default();
                seen.lock().unwrap().push((path.clone(), body));
                // The first one that fits; asked again, the next one.
                let found = answers.iter().position(|(of, _)| *of == path);
                let more = found.is_some_and(|at| answers[at + 1..].iter().any(|(of, _)| *of == path));
                let answer = match found {
                    Some(at) if more => Some(answers.remove(at).1),
                    Some(at) => Some(answers[at].1.clone()),
                    None => None,
                };
                let (status, body) =
                    answer.map_or(("404 Not Found", "{}".to_string()), |body| ("200 OK", body));
                let length = body.len();
                let head =
                    format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes()));
            }
        });
        (url, asked)
    }

    pub fn model(name: &str) -> Model {
        Model { name: name.into(), sees: Some(true), cloud: String::new() }
    }

    fn question<'a>(model: &'a Model, picture: &'a [u8]) -> Question<'a> {
        Question {
            model,
            system: "be kind",
            text: "What is it?",
            picture: Some(picture),
            schema: Some(json!({ "type": "object" })),
            temperature: 0.1,
            context: 4096,
            answer: 500,
        }
    }

    #[test]
    fn a_plugin_asks_the_server() {
        let list =
            json!({ "models": [{ "name": "eyes:1b", "capabilities": ["vision"] }, { "name": "far:cloud" }] });
        let piece = |text: &str| json!({ "message": { "content": text }, "done": false }).to_string();
        let end = json!({ "done": true, "done_reason": "stop" });
        let answer = format!("{}\n{}\n{end}\n", piece("Good "), piece("day"));
        let (url, asked) = serve(vec![("/api/tags", list.to_string()), ("/api/chat", answer)]);
        let server = Server::new(Kind::Ollama, &url, Place::Here).unwrap();
        let models = server.models().unwrap();
        assert_eq!((models[0].name.as_str(), models[0].sees), ("eyes:1b", Some(true)));
        assert_eq!(models[1].cloud, "ollama.com");
        let mut said = Vec::new();
        let picture = [7; 100_000];
        let went = server.ask(&question(&models[0], &picture), &mut |piece| {
            said.push(piece.to_string());
            Ok(())
        });
        assert_eq!((went, said.concat().as_str()), (Ok(()), "Good day"));
        // (Not held any longer: the server writes there, too.)
        let body = asked.lock().unwrap().last().unwrap().1.clone();
        assert_eq!((&body["options"]["num_ctx"], &body["model"]), (&json!(4096), &json!("eyes:1b")));
        assert_eq!(body["messages"][1]["images"][0].as_str().unwrap().len(), 100_000_usize.div_ceil(3) * 4);
        // Stopped by the one who listens: his reason is the answer.
        let went = server.ask(&question(&models[0], &picture), &mut |_| Err("enough".into()));
        assert_eq!(went, Err("enough".into()));
        // A model that really runs in a cloud gets no picture, even behind a local address.
        assert!(server.ask(&question(&models[1], &picture), &mut |_| Ok(())).is_err());
    }

    #[test]
    fn nothing_goes_farther_than_allowed() {
        let refused = |url: &str, farthest| Server::new(Kind::OpenAi, url, farthest).unwrap_err();
        assert_eq!(refused("http://192.168.1.20:1234/v1", Place::Here), FAR);
        assert_eq!(refused("http://8.8.8.8/v1", Place::Network), OPEN);
        // Its plugin is off as long as the user has not switched it on.
        assert_eq!(refused("https://8.8.8.8/v1", Place::Network), format!("{OFF}{CLOUD_AI}"));
    }
}
