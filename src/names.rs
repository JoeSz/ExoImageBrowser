// New names for many pictures from a pattern, and the folders that pictures are sorted into by their date.
// Fields in braces, in every language of the program: {date} {time} {year} {month} {day} {place} {title} {name} {number}
// {number:4}. The signs of ExoImageViewer are understood, too: $F $Y $y $M $D $H $m $S $E, and # for the number.

use crate::index::words::fold;
use chrono::NaiveDateTime;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What a name can be made of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The day it was taken, or the date of the file.
    pub when: NaiveDateTime,
    pub place: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Letters {
    #[default]
    Same,
    Small,
    Capital,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rule {
    pub pattern: String,
    /// The number of the first one.
    pub first: u64,
    pub find: String,
    pub replace: String,
    pub letters: Letters,
}

/// Names of the fields without accents: English, Hungarian, German.
const FIELDS: [(&str, [&str; 3]); 9] = [
    ("%Y-%m-%d", ["date", "datum", "datum"]),
    ("%H%M%S", ["time", "ido", "zeit"]),
    ("%Y", ["year", "ev", "jahr"]),
    ("%m", ["month", "honap", "monat"]),
    ("%d", ["day", "nap", "tag"]),
    ("place", ["place", "hely", "ort"]),
    ("title", ["title", "cim", "titel"]),
    ("name", ["name", "nev", "name"]),
    ("number", ["number", "sorszam", "nummer"]),
];
/// Stands where a field has nothing to say.
const NOTHING: char = '\u{1}';

fn field(name: &str, facts: &Facts, stem: &str, number: u64) -> Option<String> {
    let (name, digits) = name.split_once(':').unwrap_or((name, "3"));
    let name = fold(name.trim());
    let (what, _) = FIELDS.iter().find(|(_, names)| names.contains(&name.as_str()))?;
    Some(match *what {
        "place" => facts.place.clone(),
        "title" => facts.title.clone(),
        "name" => stem.to_string(),
        "number" => format!("{number:0width$}", width = digits.trim().parse::<usize>().ok()?.min(12)),
        format => facts.when.format(format).to_string(),
    })
}

/// The name without its ending.
fn stem_of(pattern: &str, facts: &Facts, stem: &str, ending: &str, number: u64) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    let put = |out: &mut String, text: String| {
        if text.trim().is_empty() {
            out.push(NOTHING);
        } else {
            out.push_str(text.trim());
        }
    };
    while let Some(sign) = rest.chars().next() {
        rest = &rest[sign.len_utf8()..];
        match sign {
            '{' => {
                let found = rest.split_once('}');
                match found.and_then(|(name, after)| Some((field(name, facts, stem, number)?, after))) {
                    Some((text, after)) => {
                        put(&mut out, text);
                        rest = after;
                    }
                    None => out.push('{'),
                }
            }
            '$' => {
                let format = match rest.chars().next() {
                    Some('F') => Some(stem.to_string()),
                    Some('E') => Some(ending.to_string()),
                    Some('$') => Some("$".into()),
                    Some(sign @ ('Y' | 'y' | 'M' | 'D' | 'H' | 'm' | 'S')) => {
                        let format = match sign {
                            'M' => "%m",
                            'm' => "%M",
                            'D' => "%d",
                            'Y' => "%Y",
                            'y' => "%y",
                            'H' => "%H",
                            _ => "%S",
                        };
                        Some(facts.when.format(format).to_string())
                    }
                    _ => None,
                };
                match format {
                    Some(text) => {
                        put(&mut out, text);
                        rest = &rest[1..];
                    }
                    None => out.push('$'),
                }
            }
            '#' => {
                let more = rest.len() - rest.trim_start_matches('#').len();
                out.push_str(&format!("{number:0width$}", width = more + 1));
                rest = &rest[more..];
            }
            sign => out.push(sign),
        }
    }
    without_gaps(&out)
}

/// Where a field was empty, one of the signs beside it goes, too: "2024__002" is "2024_002".
fn without_gaps(text: &str) -> String {
    let is_between = |c: char| matches!(c, '_' | '-' | ' ' | '.' | ',');
    let mut out = String::new();
    let mut parts = text.split(NOTHING);
    out.push_str(parts.next().unwrap_or(""));
    for part in parts {
        let between = out.trim_end_matches(is_between).len();
        if between < out.len() && part.starts_with(is_between) || part.is_empty() {
            out.truncate(between);
        }
        let part = if out.is_empty() { part.trim_start_matches(is_between) } else { part };
        out.push_str(part);
    }
    out
}

fn safe(name: &str) -> String {
    let bad = |c: char| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let name: String = name.chars().map(|c| if bad(c) { '-' } else { c }).collect();
    // (Windows takes no name that ends with one of these.)
    name.trim().trim_end_matches('.').to_string()
}

/// The new names in the order of the files. Two get never the same one, and none that another file has: "a (2).jpg".
pub fn plan(files: &[PathBuf], facts: impl Fn(&Path) -> Facts, rule: &Rule) -> Vec<String> {
    // (On most systems capitals make no other file.)
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    let own: HashSet<String> = files.iter().map(|file| key(file)).collect();
    let mut given: HashSet<String> = HashSet::new();
    let name_of = |(i, file): (usize, &PathBuf)| {
        let (old, ending) = (crate::sealed::stem(file), crate::sealed::ending(file));
        let mut stem = stem_of(&rule.pattern, &facts(file), &old, &ending, rule.first + i as u64);
        if !rule.find.is_empty() {
            stem = stem.replace(&rule.find, &rule.replace);
        }
        let mut stem = safe(&stem);
        // (Also typed at the end of the pattern.)
        if !ending.is_empty() && stem.to_lowercase().ends_with(&format!(".{}", ending.to_lowercase())) {
            stem.truncate(stem.len() - ending.len() - 1);
        }
        if stem.is_empty() {
            stem = old;
        }
        let ending = if ending.is_empty() { ending } else { format!(".{ending}") };
        let letters = |text: &str| match rule.letters {
            Letters::Same => text.to_string(),
            Letters::Small => text.to_lowercase(),
            Letters::Capital => text.to_uppercase(),
        };
        let (stem, ending) = (letters(&stem), letters(&ending));
        let mut names =
            std::iter::once(format!("{stem}{ending}")).chain((2..).map(|n| format!("{stem} ({n}){ending}")));
        let free = |name: &String| {
            let path = file.with_file_name(name);
            !given.contains(&key(&path)) && (own.contains(&key(&path)) || !path.exists())
        };
        let name = names.find(free).expect("some number is free");
        given.insert(key(&file.with_file_name(&name)));
        name
    };
    files.iter().enumerate().map(name_of).collect()
}

/// The ways of sorting by date, in the order of the list.
pub const FOLDERS: [&str; 4] = ["%Y/%Y-%m", "%Y/%Y-%m-%d", "%Y-%m-%d", "%Y"];

/// The folders with their pictures, in the order of the dates.
pub fn by_date(files: &[PathBuf], facts: impl Fn(&Path) -> Facts, way: usize) -> Vec<(String, Vec<PathBuf>)> {
    let format = FOLDERS[way.min(FOLDERS.len() - 1)];
    let mut folders: std::collections::BTreeMap<String, Vec<PathBuf>> = Default::default();
    for file in files {
        folders.entry(facts(file).when.format(format).to_string()).or_default().push(file.clone());
    }
    folders.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    fn facts(day: &str, place: &str) -> Facts {
        Facts { when: crate::notes::parsed(day).unwrap(), place: place.into(), title: "A/B".into() }
    }

    #[test]
    fn names_from_a_pattern() {
        let siofok = facts("2024-07-15 14:03:22", "Siófok");
        let nowhere = facts("2024-07-15 14:03:22", "");
        let name = |pattern: &str, facts: &Facts| stem_of(pattern, facts, "IMG_1", "jpg", 7);
        assert_eq!(name("{dátum}_{hely}_{sorszám}", &siofok), "2024-07-15_Siófok_007");
        assert_eq!(name("{dátum}_{hely}_{sorszám}", &nowhere), "2024-07-15_007");
        assert_eq!(name("{hely}_{name}", &nowhere), "IMG_1");
        assert_eq!(name("{name} {Ort}", &nowhere), "IMG_1");
        assert_eq!(name("{Year}{hónap}{TAG}-{time}-{number:5}", &siofok), "20240715-140322-00007");
        // As in the viewer; what is no field stays.
        assert_eq!(
            name("$Y-$M-$D $H.$m ##_$F $$ $x {nothing} {", &siofok),
            "2024-07-15 14.03 07_IMG_1 $ $x {nothing} {"
        );
    }

    #[test]
    fn nobody_loses_a_name() {
        let dir = Temp::new();
        let files: Vec<PathBuf> = ["a.jpg", "b.JPG", "c.png"].map(|n| dir.file(n, b"x")).to_vec();
        dir.file("trip.png", b"x");
        let rule = |pattern: &str| Rule { pattern: pattern.into(), first: 1, ..Rule::default() };
        let plan = |rule: &Rule| plan(&files, |_| facts("2024-07-15 14:03:22", ""), rule);
        assert_eq!(plan(&rule("trip")), ["trip.jpg", "trip (2).JPG", "trip (2).png"]);
        assert_eq!(plan(&rule("{number:1}")), ["1.jpg", "2.JPG", "3.png"]);
        // Their own names are free.
        assert_eq!(plan(&rule("{name}")), ["a.jpg", "b.JPG", "c.png"]);
        assert_eq!(plan(&rule("{title}")), ["A-B.jpg", "A-B (2).JPG", "A-B.png"]);
        assert_eq!(plan(&rule("")), ["a.jpg", "b.JPG", "c.png"]);
        let other =
            Rule { find: "a".into(), replace: "x".into(), letters: Letters::Capital, ..rule("{name}") };
        assert_eq!(plan(&other), ["X.JPG", "B.JPG", "C.PNG"]);
        assert_eq!(plan(&Rule { letters: Letters::Small, ..rule("{name}") }), ["a.jpg", "b.jpg", "c.png"]);
    }

    #[test]
    fn an_encrypted_picture_keeps_both_endings() {
        let dir = Temp::new();
        let files = [dir.file("a.jpg.age", b"x"), dir.file("b.jpg.age", b"x")];
        let rule = Rule { pattern: "trip".into(), first: 1, ..Rule::default() };
        assert_eq!(
            plan(&files, |_| facts("2024-07-15 14:03:22", ""), &rule),
            ["trip.jpg.age", "trip (2).jpg.age"]
        );
    }

    #[test]
    fn folders_by_date() {
        let files: Vec<PathBuf> = ["b", "a", "c"].map(PathBuf::from).to_vec();
        let of = |path: &Path| {
            facts(if path == Path::new("a") { "2023-12-31 23:59:59" } else { "2024-07-15 08:00:00" }, "")
        };
        let found = by_date(&files, of, 0);
        let names: Vec<(&str, usize)> =
            found.iter().map(|(name, files)| (name.as_str(), files.len())).collect();
        assert_eq!(names, [("2023/2023-12", 1), ("2024/2024-07", 2)]);
        assert_eq!(by_date(&files, of, 2)[0].0, "2023-12-31");
    }
}
