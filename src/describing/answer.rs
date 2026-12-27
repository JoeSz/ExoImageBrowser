// The answer of the model, checked and tidied up as the script does it (parse_answer, json_salvage and the steps): nothing from
// outside the lists, tags without the signs that part lists, and what can be saved of an answer that broke off.

use super::ask::{CATEGORIES, ISSUES, KINDS, LONGEST, QUALITY, SENSITIVE, TAGS};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub quality: String,
    pub issues: Vec<String>,
    pub categories: Vec<String>,
    pub kind: String,
    pub people: Option<u32>,
    pub text: String,
    pub sensitive: Vec<String>,
    pub location: String,
    /// It broke off: only what was there could be kept.
    pub cut: bool,
}

/// None: there is nothing in it that could be used.
pub fn read(said: &str) -> Option<Answer> {
    let (value, cut) = match serde_json::from_str::<Value>(said) {
        Ok(value) if value.is_object() => (value, false),
        _ => saved(said)?,
    };
    let text = |name: &str| one_line(value[name].as_str().unwrap_or_default());
    let known = |name: &str, all: &[&str], most: usize| {
        let mut found: Vec<String> = Vec::new();
        for one in value[name].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if found.len() < most && all.contains(&one) && !found.iter().any(|f| f == one) {
                found.push(one.to_string());
            }
        }
        found
    };
    let one_of =
        |name: &str, all: &[&str]| Some(text(name)).filter(|t| all.contains(&t.as_str())).unwrap_or_default();
    let mut description = shortened(&text("description"), LONGEST);
    if cut && !description.is_empty() && !description.ends_with(['.', '!', '?', '…']) {
        // (Not in the middle of a word.)
        description = shortened(&description, description.chars().count() - 1);
    }
    let answer = Answer {
        title: first(text("title").trim_end_matches('.'), 80),
        description,
        tags: tags(&value["tags"]),
        quality: one_of("quality", &QUALITY),
        issues: known("issues", &ISSUES, ISSUES.len()),
        categories: known("categories", &CATEGORIES, 5),
        kind: one_of("kind", &KINDS),
        people: value["people"].as_f64().filter(|n| (0.0..1000.0).contains(n)).map(|n| n as u32),
        text: first(&text("text"), 500),
        sensitive: known("sensitive", &SENSITIVE, SENSITIVE.len()),
        location: first(text("location").trim_end_matches('.'), 80),
        cut,
    };
    (!answer.description.is_empty() || !answer.tags.is_empty()).then_some(answer)
}

fn first(text: &str, most: usize) -> String {
    text.chars().take(most).collect::<String>().trim_end().to_string()
}

fn one_line(text: &str) -> String {
    text.split(['\t', '\r', '\n', '\u{1f}'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Small letters, without the signs that part lists and levels, 2 to 40 letters, each only once.
fn tags(value: &Value) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in value.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let tag = tag.to_lowercase().replace(['|', '/', ',', ';', '\t', '\r', '\n'], " ");
        let tag = tag.trim().trim_start_matches('#').split_whitespace().collect::<Vec<_>>().join(" ");
        if (2..=40).contains(&tag.chars().count()) && !tags.contains(&tag) && tags.len() < TAGS {
            tags.push(tag);
        }
    }
    tags
}

/// Cut behind the last whole sentence if that is not too short, otherwise between two words.
pub fn shortened(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let head: Vec<char> = text.chars().take(most + 1).collect();
    let end =
        (1..head.len()).rev().find(|i| head[*i].is_whitespace() && matches!(head[i - 1], '.' | '!' | '?'));
    if let Some(end) = end.filter(|end| end * 2 >= most) {
        return head[..end].iter().collect();
    }
    let head: String = head[..most.saturating_sub(1)].iter().collect();
    let head = head.rsplit_once(' ').map_or(head.as_str(), |(before, _)| before);
    format!("{}…", head.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':')))
}

/// The object inside of an answer that is no JSON. True: it broke off, what was open is closed here.
fn saved(said: &str) -> Option<(Value, bool)> {
    let said = &said[said.find('{')?..];
    let (mut open, mut inside, mut escaped) = (Vec::new(), false, false);
    // The last place where a field was complete, and what was open there.
    let mut safe: Option<(usize, Vec<char>)> = None;
    for (at, sign) in said.char_indices() {
        if inside {
            match sign {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => inside = false,
                _ => {}
            }
            continue;
        }
        match sign {
            '"' => inside = true,
            '{' => open.push('}'),
            '[' => open.push(']'),
            '}' | ']' => {
                open.pop();
                if open.is_empty() {
                    let value = serde_json::from_str::<Value>(&said[..=at]).ok()?;
                    return Some((value, false));
                }
            }
            ',' => safe = Some((at, open.clone())),
            _ => {}
        }
    }
    let closed = |text: &str, open: &[char]| {
        let text = format!("{text}{}", open.iter().rev().collect::<String>());
        serde_json::from_str::<Value>(&text).ok().filter(Value::is_object)
    };
    let mut whole = said.to_string();
    if inside {
        if escaped {
            whole.pop();
        }
        // (A sign written as \u00e1 that is not complete.)
        if let Some(at) = whole.rfind("\\u").filter(|at| whole.len() - at < 6) {
            whole.truncate(at);
        }
        whole.push('"');
    } else {
        whole.truncate(whole.trim_end_matches(|c: char| c.is_whitespace() || c == ',').len());
    }
    let value = closed(&whole, &open).or_else(|| safe.and_then(|(at, open)| closed(&said[..at], &open)))?;
    Some((value, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_answer() {
        let said = r##"{"title":"Dog at the beach.","description":"A dog\nruns.","tags":["Dog","#beach","dog","a","sea/sand; sun"],
            "quality":"good","issues":["blurry","nonsense"],"categories":["beach","pet","beach"],"kind":"photo","people":2,
            "text":"","sensitive":["passport"],"location":"Lake Balaton."}"##;
        let answer = read(said).unwrap();
        assert_eq!((answer.title.as_str(), answer.description.as_str()), ("Dog at the beach", "A dog runs."));
        assert_eq!(answer.tags, ["dog", "beach", "sea sand sun"]);
        assert_eq!(
            (answer.issues, answer.categories),
            (vec!["blurry".to_string()], vec!["beach".into(), "pet".into()])
        );
        assert_eq!((answer.people, answer.location.as_str(), answer.cut), (Some(2), "Lake Balaton", false));
        assert!(answer.sensitive.is_empty());
    }

    #[test]
    fn what_can_be_saved() {
        // Other text around it.
        let fenced = "Here it is:\n```json\n{\"title\":\"A\",\"description\":\"B.\",\"tags\":[]}\n```";
        assert_eq!(read(fenced).map(|a| (a.description, a.cut)), Some(("B.".into(), false)));
        // Broken off in a text, in a list, behind a name.
        let text = read(r#"{"title":"A dog","description":"A dog runs over the wide bea"#).unwrap();
        assert_eq!((text.description.as_str(), text.cut), ("A dog runs over the wide…", true));
        let list = read(r#"{"title":"A","description":"B.","tags":["dog","bea"#).unwrap();
        assert_eq!((list.tags, list.cut), (vec!["dog".to_string(), "bea".into()], true));
        let name = read(r#"{"title":"A","description":"B.","tags":["dog"],"qual"#).unwrap();
        assert_eq!((name.tags.len(), name.cut), (1, true));
        assert!(read("I cannot see a picture.").is_none() && read("{\"title\":\"only this\"}").is_none());
        assert_eq!(shortened("One two. Three four five", 12), "One two.");
        assert_eq!(shortened("Onetwothree four", 13), "Onetwothree…");
    }
}
