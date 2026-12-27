// Which model, which question and which size of the pictures is the best? All of them describe the same few pictures, and the
// answers are looked at side by side (photo_describe_matrix.sh). Only in English; nothing is written into the pictures or into
// the database of photo-describe, the results have a file of their own.

use super::run::{jpeg_of, Switch};
use super::{answer, ask};
use crate::ai::server::{Kind, Model, Question, Server};
use crate::decode;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// One column: who is asked, and how.
#[derive(Debug, Clone)]
pub struct Way {
    pub kind: Kind,
    pub url: String,
    pub model: Model,
    /// The user's file with the question; None: the usual one.
    pub question: Option<PathBuf>,
    pub side: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub seconds: f64,
    /// It broke off, and only a part could be kept.
    pub cut: bool,
    /// Why there is no answer.
    pub error: String,
}

/// What one way has said about all pictures, in their order; shorter while it is still at work.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    pub server: String,
    pub model: String,
    pub question: Option<PathBuf>,
    pub side: u32,
    pub said: Vec<Said>,
}

impl Column {
    /// The mean of those that worked, without the first one: that has loaded the model, too.
    pub fn seconds(&self) -> Option<f64> {
        let good: Vec<f64> =
            self.said.iter().filter(|one| one.error.is_empty()).map(|one| one.seconds).collect();
        let some = if good.len() > 1 { &good[1..] } else { &good[..] };
        (!some.is_empty()).then(|| some.iter().sum::<f64>() / some.len() as f64)
    }

    pub fn failed(&self) -> usize {
        self.said.iter().filter(|one| !one.error.is_empty()).count()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Matrix {
    /// "2026-12-27 16:05"
    pub begun: String,
    pub pictures: Vec<PathBuf>,
    pub columns: Vec<Column>,
}

impl Matrix {
    pub fn load(file: &Path) -> Option<Matrix> {
        serde_json::from_slice(&std::fs::read(file).ok()?).ok()
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        // (Whole or not at all.)
        let new = file.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(new, file)
    }

    /// For people, and for comparing outside of the program (osszehasonlitas.md of the script).
    pub fn text(&self) -> String {
        let mut text = format!("# {}\n", self.begun);
        for column in &self.columns {
            let time = column.seconds().map_or("-".into(), |seconds| format!("{seconds:.1} s"));
            text += &format!("\n- {}: {time}, {} failed", column.name(), column.failed());
        }
        for (place, picture) in self.pictures.iter().enumerate() {
            text += &format!("\n\n## {}\n", picture.display());
            for column in &self.columns {
                let Some(said) = column.said.get(place) else { continue };
                text += &format!("\n### {} ({:.1} s)\n\n", column.name(), said.seconds);
                text += &match said.error.as_str() {
                    "" => format!("**{}**\n\n{}\n\n{}\n", said.title, said.description, said.tags.join(", ")),
                    error => format!("{error}\n"),
                };
            }
        }
        text
    }
}

impl Column {
    /// "qwen3.5:9b, 2048, prompt.txt"
    pub fn name(&self) -> String {
        let side = if self.side == 0 { String::new() } else { format!(", {} px", self.side) };
        let question = self.question.as_deref().and_then(Path::file_name);
        let question = question.map(|name| format!(", {}", name.to_string_lossy())).unwrap_or_default();
        format!("{}{side}{question}", self.model)
    }
}

/// Every combination; model by model, so that each of them is loaded only once.
pub fn ways(models: &[(Kind, String, Model)], questions: &[Option<PathBuf>], sides: &[u32]) -> Vec<Way> {
    let mut all = Vec::new();
    for (kind, url, model) in models {
        for side in sides {
            for question in questions {
                let (url, model, question) = (url.clone(), model.clone(), question.clone());
                all.push(Way { kind: *kind, url, model, question, side: *side });
            }
        }
    }
    all
}

/// One after the other: here the time counts. `tell` gets the table after every answer.
pub fn run(
    pictures: &[PathBuf],
    ways: &[Way],
    farthest: crate::ai::net::Place,
    system: &str,
    switch: &Switch,
    tell: &dyn Fn(&Matrix),
) -> Matrix {
    let begun = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    let mut matrix = Matrix { begun, pictures: pictures.to_vec(), columns: vec![] };
    for way in ways {
        matrix.columns.push(Column {
            server: way.url.clone(),
            model: way.model.name.clone(),
            question: way.question.clone(),
            side: way.side,
            said: vec![],
        });
        let server = Server::new(way.kind, &way.url, farthest);
        let question = way.question.as_ref().map(std::fs::read_to_string).transpose();
        for picture in pictures {
            if switch.stopped() {
                return matrix;
            }
            let one = match (&server, &question) {
                (Ok(server), Ok(question)) => {
                    let ask = || about(server, way, (question.as_deref(), system), picture, switch);
                    // A damaged file may trip a decoder up.
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask))
                        .unwrap_or_else(|_| Err("the picture cannot be read".into()))
                }
                (Err(why), _) => Err(why.clone()),
                (_, Err(why)) => Err(why.to_string()),
            };
            if switch.stopped() {
                return matrix;
            }
            let one = one.unwrap_or_else(|error| Said { error, ..Said::default() });
            if let Some(column) = matrix.columns.last_mut() {
                column.said.push(one);
            }
            tell(&matrix);
        }
    }
    matrix
}

/// `texts`: the user's question, and the system prompt.
fn about(
    server: &Server,
    way: &Way,
    (own, system): (Option<&str>, &str),
    path: &Path,
    switch: &Switch,
) -> Result<Said, String> {
    let side = if way.side == 0 { u32::MAX } else { way.side };
    let picture = decode::fitting(path, side, side).ok_or("the picture cannot be read")?;
    let file = jpeg_of(&picture, if way.side == 0 { 95 } else { 85 })?;
    let text = ask::question(own);
    let question = Question {
        model: &way.model,
        system,
        text: &text,
        picture: Some(&file),
        schema: Some(ask::schema()),
        temperature: 0.1,
        context: ask::context(way.side),
        answer: ask::ANSWER,
    };
    let start = Instant::now();
    let mut said = String::new();
    let asked = server.ask(&question, &mut |piece| {
        said.push_str(piece);
        if switch.stopped() {
            Err("stopped".into())
        } else {
            Ok(())
        }
    });
    let seconds = (start.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    match (asked, answer::read(&said)) {
        (Err(why), _) if why != crate::ai::server::TOO_LONG => Err(why),
        (Err(why), None) => Err(why),
        (Ok(()), None) => Err("the model gave no description".into()),
        (_, Some(answer)) => Ok(Said {
            title: answer.title,
            description: answer.description,
            tags: answer.tags,
            seconds,
            cut: answer.cut,
            error: String::new(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::net::Place;
    use crate::ai::server::tests::{model, serve};
    use crate::ops::testing::Temp;
    use serde_json::json;
    use std::cell::RefCell;

    #[test]
    fn two_models_and_two_questions() {
        let dir = Temp::new();
        let picture = dir.path("a.png");
        image::RgbImage::from_pixel(300, 200, image::Rgb([9, 90, 200])).save(&picture).unwrap();
        let broken = dir.file("b.png", b"no picture");
        let own = dir.file("mine.txt", b"Only the animal.");
        let said = |title: &str| {
            let text = json!({ "title": title, "description": "It runs.", "tags": ["dog"] }).to_string();
            json!({ "message": { "content": text }, "done": true }).to_string()
        };
        let (url, asked) = serve(vec![
            ("/api/chat", said("One")),
            ("/api/chat", said("Two")),
            ("/api/chat", said("Three")),
            ("/api/chat", said("Four")),
        ]);
        let models = ["a", "b"].map(|name| (Kind::Ollama, url.clone(), model(name)));
        let ways = ways(&models, &[None, Some(own)], &[64]);
        assert_eq!(ways.iter().map(|way| way.model.name.as_str()).collect::<String>(), "aabb");
        let told = RefCell::new(0);
        let pictures = [picture, broken];
        let matrix = run(&pictures, &ways, Place::Here, "", &Switch::default(), &|_| *told.borrow_mut() += 1);
        let titles: Vec<&str> = matrix.columns.iter().map(|column| column.said[0].title.as_str()).collect();
        assert_eq!((titles, *told.borrow()), (vec!["One", "Two", "Three", "Four"], 8));
        assert_eq!(
            (matrix.columns[1].failed(), matrix.columns[1].name().as_str()),
            (1, "a, 64 px, mine.txt")
        );
        assert!(matrix.columns[0].seconds().is_some());
        let second = asked.lock().unwrap()[1].1["messages"][0]["content"].as_str().unwrap().to_string();
        assert!(second.starts_with("Only the animal.\nquality: "), "{second}");
        // Kept, read again, and as a text.
        let file = dir.path("matrix/last.json");
        matrix.save(&file).unwrap();
        assert_eq!(Matrix::load(&file).as_ref(), Some(&matrix));
        assert!(matrix.text().contains("### b, 64 px (") && matrix.text().contains("**Four**"));
        // Stopped: what is there stays.
        let stopped = Switch::default();
        stopped.stop();
        assert!(run(&pictures, &ways, Place::Here, "", &stopped, &|_| {}).columns[0].said.is_empty());
    }
}
