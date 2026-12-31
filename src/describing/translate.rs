// The English descriptions into another language, as `photo-describe --translate` does it: ten pictures in one question, the
// tags by a dictionary that the user can change (translate-en-hu.tsv beside the database), and what is in the dictionary is
// used in the texts, too. The new language becomes the first one, English stays as the second.

use super::ask::{CATEGORIES, ISSUES, KINDS, LONGEST, QUALITY, SENSITIVE};
use super::run::Switch;
use crate::ai::server::{Model, Question, Server};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// So many tags in one question.
const TAGS_AT_ONCE: usize = 40;

/// A picture whose texts are to be translated.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Text {
    pub path: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    /// Names of places stay as they are.
    pub places: Vec<String>,
}

/// The same in the new language.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Translated {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    /// English tags that are another word than all of the new ones.
    pub others: Vec<String>,
}

pub fn name_of(code: &str) -> &'static str {
    match code {
        "hu" => "Hungarian",
        "de" => "German",
        _ => "English",
    }
}

// ---------- the dictionary ----------

pub struct Words {
    file: PathBuf,
    /// False: new ones are only kept in the memory (tags of encrypted pictures).
    pub keeps: bool,
    /// All tags: the fixed ones, those of the file (they count for more), names and numbers.
    tags: HashMap<String, String>,
    /// Those of the file, in small letters, for the texts.
    texts: HashMap<String, String>,
}

impl Words {
    pub fn open(database: &Path, to: &str) -> std::io::Result<Words> {
        let file = database.with_file_name(format!("translate-en-{to}.tsv"));
        if !file.exists() {
            // (The head as the script writes it.)
            let head = format!(
                "# A photo-describe --translate szótára (en -> {to}): soronként \"eredeti<TAB>fordítás\". Szerkeszthető – amit\n\
                 # átírsz, az marad; utána: photo-describe --translate {to} --redo\n"
            );
            std::fs::write(&file, head)?;
        }
        let mut words = Words { tags: fixed(to), texts: HashMap::new(), file, keeps: true };
        for line in std::fs::read_to_string(&words.file)?.lines().filter(|line| !line.starts_with('#')) {
            if let Some((word, new)) =
                line.split_once('\t').filter(|(word, new)| !word.is_empty() && !new.is_empty())
            {
                words.learn(word, new.trim_end());
            }
        }
        Ok(words)
    }

    fn learn(&mut self, word: &str, new: &str) {
        self.tags.insert(word.into(), new.into());
        if word.to_lowercase() != new.to_lowercase() {
            self.texts.insert(word.to_lowercase(), new.into());
        }
    }

    /// Tags nobody knows yet; numbers and the places of the pictures stay as they are.
    fn unknown(&mut self, texts: &[Text]) -> Vec<String> {
        let mut unknown = BTreeMap::new();
        for text in texts {
            for place in &text.places {
                self.tags.insert(place.clone(), place.clone());
            }
        }
        for tag in texts.iter().flat_map(|text| &text.tags) {
            if tag.bytes().all(|b| b.is_ascii_digit()) {
                self.tags.insert(tag.clone(), tag.clone());
            } else if !self.tags.contains_key(tag) {
                unknown.insert(tag.clone(), ());
            }
        }
        unknown.into_keys().collect()
    }

    /// The pairs that occur in this text, one in a line: "lynx = hiúz".
    fn for_text(&self, text: &str, most: usize) -> String {
        let clean: String = text
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' { c } else { ' ' })
            .collect();
        let all: Vec<&str> = clean.split_whitespace().collect();
        let (mut seen, mut lines) = (HashSet::new(), Vec::new());
        for start in 0..all.len() {
            for length in 1..=3.min(all.len() - start) {
                let words = all[start..start + length].join(" ");
                let one = [Some(words.as_str()), words.strip_suffix('s'), words.strip_suffix("es")];
                for word in one.into_iter().flatten() {
                    let Some(new) = self.texts.get(word).filter(|_| !seen.contains(word)) else { continue };
                    seen.insert(word.to_string());
                    lines.push(format!("{word} = {new}"));
                    break;
                }
                if lines.len() >= most {
                    return lines.join("\n");
                }
            }
        }
        lines.join("\n")
    }

    fn of_tags(&self, tags: &[String]) -> (Vec<String>, Vec<String>) {
        let mut new: Vec<String> = Vec::new();
        for tag in tags {
            let word = self.tags.get(tag).unwrap_or(tag);
            if !new.contains(word) {
                new.push(word.clone());
            }
        }
        let others = tags.iter().filter(|tag| !new.contains(tag)).cloned().collect();
        (new, others)
    }
}

/// The words of the program itself: quality, kind, categories, months and seasons, as the script says them.
fn fixed(to: &str) -> HashMap<String, String> {
    let words = |code: &str| code.replace('_', " ");
    let mut all = HashMap::new();
    let mut add = |english: String, new: String| {
        all.insert(english, new);
    };
    let hungarian = to == "hu";
    let (quality, issue, kind, people, sensitive) = if hungarian {
        ("minőség", "hiba", "típus", "emberek", "érzékeny")
    } else {
        ("qualität", "fehler", "typ", "personen", "sensibel")
    };
    let grades = if hungarian { ["jó", "közepes", "gyenge"] } else { ["gut", "mittel", "schlecht"] };
    for (code, new) in QUALITY.iter().zip(grades) {
        add(format!("quality: {code}"), format!("{quality}: {new}"));
    }
    let issues = [
        "elmosódott",
        "bemozdult",
        "életlen",
        "sötét",
        "beégett",
        "zajos",
        "fakó",
        "ferde",
        "csukott szem",
        "levágott",
    ];
    for (code, new) in ISSUES.iter().zip(issues) {
        add(
            format!("issue: {}", words(code)),
            format!("{issue}: {}", if hungarian { new.into() } else { words(code) }),
        );
    }
    let kinds = ["fotó", "képernyőkép", "dokumentum", "számla, blokk", "mém", "rajz, grafika", "egyéb"];
    for (code, new) in KINDS.iter().zip(kinds) {
        add(format!("type: {code}"), format!("{kind}: {}", if hungarian { new } else { code }));
    }
    for n in ["0", "1", "2", "3", "4", "5", "6+"] {
        add(format!("people: {n}"), format!("{people}: {n}"));
    }
    for (code, new) in SENSITIVE.iter().zip(["személyi okmány", "bankkártya", "személyes adat"]) {
        let new = if hungarian { new.to_string() } else { words(code) };
        add(format!("sensitive: {}", words(code)), format!("{sensitive}: {new}"));
    }
    let categories = if hungarian {
        "beltér kültér nappal éjszaka város táj tengerpart hegy hó erdő víz kert otthon étterem nevezetesség szelfi portré \
         csoportkép gyerek háziállat állat étel ital növény jármű építészet művészet sport születésnap esküvő buli karácsony \
         utazás koncert"
    } else {
        "drinnen draußen tag nacht stadt landschaft strand berge schnee wald wasser garten zuhause restaurant sehenswürdigkeit \
         selfie porträt gruppenfoto kind haustier tier essen getränk pflanze fahrzeug architektur kunst sport geburtstag \
         hochzeit party weihnachten reise konzert"
    };
    for (code, new) in CATEGORIES.iter().zip(categories.split_whitespace()) {
        add(words(code), new.into());
    }
    let burst = if hungarian { "sorozat" } else { "serie" };
    add("burst".into(), burst.into());
    add("burst: best".into(), format!("{burst}: {}", if hungarian { "legjobb" } else { "beste" }));
    // Every month brings its season along.
    for month in 1..=12 {
        let date = format!("2024:{month:02}:01");
        let (old, new) =
            (crate::describe::day_words(&date, false, "en"), crate::describe::day_words(&date, false, to));
        old.into_iter().zip(new).for_each(|(old, new)| add(old, new));
    }
    all
}

// ---------- the model ----------

pub struct Translator<'a> {
    pub server: &'a Server,
    pub model: &'a Model,
    /// "hu", "de"
    pub to: &'a str,
    pub switch: &'a Switch,
}

const EXTRA: usize = (LONGEST - 500) / 2;

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Translator<'_> {
    fn ask(
        &self,
        text: &str,
        schema: Option<Value>,
        answer: usize,
        context: usize,
    ) -> Result<String, String> {
        let question = Question {
            model: self.model,
            system: "",
            text,
            picture: None,
            schema,
            temperature: 0.0,
            context,
            answer,
        };
        let mut said = String::new();
        self.server.ask(&question, &mut |piece| {
            said.push_str(piece);
            if self.switch.stopped() {
                Err("stopped".into())
            } else {
                Ok(())
            }
        })?;
        Ok(said)
    }

    /// Always the same, or the model would be loaded anew.
    fn context(at_once: usize) -> usize {
        (1024 + at_once * (700 + 2 * EXTRA)).max(8192)
    }

    fn glossary(&self, words: &str) -> String {
        if words.is_empty() {
            return " ".into();
        }
        format!(
            "\nUse exactly these {} words for these English terms (glossary):\n{words}\n",
            name_of(self.to)
        )
    }

    fn begin(&self) -> String {
        let to = name_of(self.to);
        format!(
            "You are a professional English to {to} translator. Your goal is to accurately convey the meaning and nuances of \
             the original English text while adhering to {to} grammar, vocabulary, and cultural sensitivities."
        )
    }

    /// Tags that are in no dictionary yet; they are written into its file.
    fn tags(&self, tags: &[String], words: &mut Words, at_once: usize) -> Result<(), String> {
        let to = name_of(self.to);
        let key = |tag: &str| one_line(&tag.to_lowercase().replace(['_', '-'], " "));
        for part in tags.chunks(TAGS_AT_ONCE) {
            let asked: Vec<String> = part.iter().map(|tag| tag.replace('_', " ")).collect();
            let text = format!(
                "You are a professional English to {to} translator. Translate each of these English photo tags (single words or \
                 short phrases) into {to}, as a photo tag: short, in the basic form, lowercase unless it is a name. Answer with \
                 one entry for every tag: \"source\" is the tag exactly as given, \"translation\" its {to} translation. No \
                 explanations or commentary. Please translate the following English tags (JSON) into {to}:\n\n\n{}",
                json!(asked)
            );
            let schema = list_of(&[("source", "string"), ("translation", "string")]);
            let said = self.ask(&text, Some(schema), 2000, Self::context(at_once))?;
            let said: Value = serde_json::from_str(&said).unwrap_or_default();
            let mut got: HashMap<String, String> = HashMap::new();
            for item in said["items"].as_array().into_iter().flatten() {
                let (old, new) = (item["source"].as_str(), item["translation"].as_str());
                let new = one_line(new.unwrap_or_default()).trim_end_matches('.').replace('"', "");
                if let Some(old) = old.map(key).filter(|old| !old.is_empty() && !new.is_empty()) {
                    got.entry(old).or_insert(new);
                }
            }
            let mut lines = String::new();
            for tag in part {
                let new = match got.get(&key(tag)) {
                    Some(new) => new.clone(),
                    // (Left out: once more by itself.)
                    None => one_line(
                        self.text(&tag.replace('_', " "), "", at_once)?.lines().next().unwrap_or_default(),
                    ),
                };
                let mut new = new.trim_end_matches('.').replace([';', '|', '/', '_', '\t'], " ");
                if new.trim().is_empty() {
                    new = tag.clone();
                }
                if *tag == tag.to_lowercase() {
                    new = new.to_lowercase();
                }
                lines.push_str(&format!("{tag}\t{new}\n"));
                words.learn(tag, &new);
            }
            if !words.keeps {
                continue;
            }
            use std::io::Write;
            let file = std::fs::File::options().append(true).open(&words.file);
            file.and_then(|mut file| file.write_all(lines.as_bytes())).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn text(&self, text: &str, glossary: &str, at_once: usize) -> Result<String, String> {
        let to = name_of(self.to);
        let asked = format!(
            "{} Produce only the {to} translation, without any additional explanations or commentary.{}Please translate the \
             following English text into {to}:\n\n\n{text}",
            self.begin(),
            self.glossary(glossary)
        );
        self.ask(&asked, None, 1000 + EXTRA, Self::context(at_once)).map(|said| said.trim().to_string())
    }

    /// Title and description of several pictures; what is missing in the answer is asked for by itself.
    pub fn all(
        &self,
        texts: &[Text],
        words: &mut Words,
        at_once: usize,
    ) -> Result<Vec<Option<Translated>>, String> {
        let unknown = words.unknown(texts);
        self.tags(&unknown, words, at_once)?;
        let to = name_of(self.to);
        let mut got: HashMap<usize, (String, String)> = HashMap::new();
        if texts.len() > 1 {
            let items: Vec<Value> = texts
                .iter()
                .enumerate()
                .map(|(id, text)| json!({ "id": id, "title": text.title, "description": text.description }))
                .collect();
            let whole: Vec<String> =
                texts.iter().map(|text| format!("{} {}", text.title, text.description)).collect();
            let asked = format!(
                "{} Translate the \"title\" and the \"description\" of every item into {to}; keep the \"id\" of each item, an \
                 empty title stays empty. Answer with one entry for every item, without any additional explanations or \
                 commentary.{}Please translate the following English items (JSON) into {to}:\n\n\n{}",
                self.begin(),
                self.glossary(&words.for_text(&whole.join(" "), 80)),
                json!(items)
            );
            let schema = list_of(&[("id", "integer"), ("title", "string"), ("description", "string")]);
            let answer = (400 + EXTRA) * texts.len();
            let said = match self.ask(&asked, Some(schema), answer, Self::context(at_once)) {
                Err(why) if why != crate::ai::server::TOO_LONG => return Err(why),
                said => said.unwrap_or_default(),
            };
            let said: Value = serde_json::from_str(&said).unwrap_or_default();
            for item in said["items"].as_array().into_iter().flatten() {
                let text = |name: &str| one_line(item[name].as_str().unwrap_or_default());
                if let Some(id) = item["id"].as_u64() {
                    got.insert(id as usize, (text("title"), text("description")));
                }
            }
        }
        let mut done = Vec::new();
        for (id, text) in texts.iter().enumerate() {
            let there = got.remove(&id).filter(|(title, description)| {
                (text.title.is_empty() || !title.is_empty()) && is_in(self.to, description, &text.description)
            });
            let (title, description) = match there {
                Some(there) => there,
                None => {
                    let one = |part: &str| {
                        if part.is_empty() {
                            return Ok(String::new());
                        }
                        self.text(part, &words.for_text(part, 40), at_once).map(|new| one_line(&new))
                    };
                    (one(&text.title)?, one(&text.description)?)
                }
            };
            let (tags, others) = words.of_tags(&text.tags);
            let title = if text.title.is_empty() { String::new() } else { title };
            done.push((!description.is_empty()).then_some(Translated { title, description, tags, others }));
        }
        Ok(done)
    }
}

fn list_of(fields: &[(&str, &str)]) -> Value {
    let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
    let kinds: serde_json::Map<String, Value> =
        fields.iter().map(|(name, kind)| (name.to_string(), json!({ "type": kind }))).collect();
    let item =
        json!({ "type": "object", "additionalProperties": false, "required": names, "properties": kinds });
    json!({ "type": "object", "additionalProperties": false, "required": ["items"],
        "properties": { "items": { "type": "array", "items": item } } })
}

/// Whether this can be a text in that language (lang_ok of the script), and not the English one once more.
fn is_in(to: &str, text: &str, english: &str) -> bool {
    if text.is_empty() || text == english {
        return false;
    }
    let (letters, words): (&str, &[&str]) = match to {
        "hu" => {
            ("áéíóöőúüű", &["egy", "és", "van", "nincs", "között", "mellett", "alatt", "előtt", "fölött"])
        }
        _ => ("äöüß", &["der", "die", "das", "und", "mit", "ist", "ein", "eine", "im"]),
    };
    let text = text.to_lowercase();
    text.contains(|c| letters.contains(c))
        || text.split(|c: char| !c.is_alphanumeric()).any(|word| words.contains(&word))
}
