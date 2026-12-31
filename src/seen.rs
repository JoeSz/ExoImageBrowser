// What the model saw on a picture, for the sidebar. What is written in the picture itself comes first; the database of photo-describe only
// adds what is missing there (joe, 2026-12-31). In a picture most of it stands as tags: "AI/minőség: jó", "AI/people: 2" (q_label, k_label
// and c_label of photo_describe.sh, in the three languages of the script).

use crate::fields::Written;
use crate::index::details::{Details, InFile};
use crate::index::words::{self, fold, Named};
use crate::index::Described;

/// The names that stand before the colon of such a tag.
const QUALITY: [&str; 3] = ["minoseg", "qualitat", "quality"];
const ISSUE: [&str; 3] = ["hiba", "fehler", "issue"];
const KIND: [&str; 3] = ["tipus", "typ", "type"];
const PEOPLE: [&str; 3] = ["emberek", "personen", "people"];
const SENSITIVE: [&str; 3] = ["erzekeny", "sensibel", "sensitive"];

/// Where the script says it in other words than this program does.
const OTHER_NAMES: [(&str, &str); 6] = [
    ("schlecht", "poor"),
    ("szamla blokk", "receipt"),
    ("rajz grafika", "drawing"),
    ("szemelyes adat", "personal_document"),
    ("berge", "mountain"),
    ("gruppenfoto", "group_photo"),
];

fn plain(text: &str) -> String {
    let text = fold(text).replace([',', '/', '_'], " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The code of a name in any language.
fn code(value: &str, codes: &[Named]) -> Option<String> {
    let value = plain(value);
    let other = OTHER_NAMES.iter().find(|(name, _)| *name == value).map(|(_, code)| *code);
    let known = codes.iter().find(|(code, names)| {
        other == Some(*code) || plain(code) == value || names.iter().any(|name| plain(name) == value)
    });
    known.map(|(code, _)| code.to_string())
}

/// Puts the tags where they belong; what is only a tag stays one.
fn sorted<'a>(tags: impl Iterator<Item = &'a str>) -> Described {
    let mut found = Described::default();
    for tag in tags {
        let (name, value) = tag.split_once(':').map_or(("", tag), |(name, value)| (name, value.trim()));
        let name = fold(name.trim());
        // (A value that is not known is shown as it stands there.)
        let coded = |codes: &[Named]| code(value, codes).unwrap_or_else(|| value.to_string());
        let is = |names: &[&str]| names.contains(&name.as_str());
        let add = |list: &mut Vec<String>, value: String| {
            if !list.contains(&value) {
                list.push(value);
            }
        };
        if is(&QUALITY) {
            found.quality = coded(words::QUALITY);
        } else if is(&ISSUE) {
            add(&mut found.issues, coded(words::ISSUES));
        } else if is(&KIND) {
            found.kind = coded(words::KINDS);
        } else if is(&PEOPLE) {
            found.people = value.to_string();
        } else if is(&SENSITIVE) {
            add(&mut found.sensitive, coded(words::SENSITIVE));
        } else if let Some(category) = code(tag, words::CATEGORIES) {
            add(&mut found.categories, category);
        } else {
            add(&mut found.tags, tag.to_string());
        }
    }
    found
}

/// Whether the part about the AI says this already: "kutya", but also "minőség: jó" and "tengerpart".
pub fn says(seen: &Described, tag: &str) -> bool {
    let one = sorted(std::iter::once(tag.strip_prefix("AI/").unwrap_or(tag)));
    let among =
        |some: &[String], all: &[String]| !some.is_empty() && some.iter().all(|one| all.contains(one));
    let same = |one: &str, known: &str| !one.is_empty() && fold(one) == fold(known);
    let word = |tag: &String| seen.tags.iter().chain(&seen.tags2).any(|known| fold(known) == fold(tag));
    same(&one.quality, &seen.quality)
        || same(&one.kind, &seen.kind)
        || same(&one.people, &seen.people)
        || among(&one.issues, &seen.issues)
        || among(&one.categories, &seen.categories)
        || among(&one.sensitive, &seen.sensitive)
        || one.tags.iter().any(word)
}

/// Takes away what is only kept beside the file for KDE: it has lines of its own.
pub fn only_in_file(file: &mut InFile, written: &Written) {
    if !written.has_description && file.description.trim() == written.kde_comment.trim() {
        file.description.clear();
    }
    let last = |tag: &str| fold(tag.rsplit(['/', '|']).next().unwrap_or(tag).trim());
    let own: Vec<String> = written.tags.iter().map(|tag| last(tag)).collect();
    let kde: Vec<String> = written.kde_tags.split(',').map(last).collect();
    file.tags.retain(|tag| own.contains(&last(tag)) || !kde.contains(&last(tag)));
}

/// The same for an encrypted picture that a password has opened: what a database would say stands in a field of its own there.
pub fn of_sealed(known: &crate::sealed::Known) -> Option<Described> {
    let more = crate::describing::inside::said(&known.written);
    seen(&known.details, &known.written, more).map(|(seen, _)| seen)
}

/// None: no model has said anything about it. True: it is written in the picture.
pub fn seen(details: &Details, written: &Written, database: Option<Described>) -> Option<(Described, bool)> {
    let in_file = sorted(details.in_file.tags.iter().filter_map(|tag| tag.strip_prefix("AI/")));
    let is_written = details.in_file.tags.iter().any(|tag| tag.starts_with("AI/"));
    if !is_written && database.is_none() {
        return None;
    }
    let mut base = database.unwrap_or_default();
    // (Its list of tags has those of the fields, too.)
    let from_tags = sorted(base.tags.iter().map(String::as_str));
    if base.categories.is_empty() {
        base.categories = from_tags.categories;
    }
    base.tags = from_tags.tags;
    if !is_written {
        return Some((base, false));
    }
    let text = |first: &str, then: &mut String| {
        if !first.trim().is_empty() {
            *then = first.trim().to_string();
        }
    };
    let list = |first: Vec<String>, then: &mut Vec<String>| {
        if !first.is_empty() {
            *then = first;
        }
    };
    text(&details.in_file.title, &mut base.title);
    text(&details.in_file.description, &mut base.description);
    text(&in_file.quality, &mut base.quality);
    text(&in_file.kind, &mut base.kind);
    text(&in_file.people, &mut base.people);
    // (In the picture the tags of both languages stand together: only the database knows which are the second ones.)
    let second: Vec<String> = base.tags2.iter().map(|tag| fold(tag)).collect();
    list(in_file.tags.into_iter().filter(|tag| !second.contains(&fold(tag))).collect(), &mut base.tags);
    list(in_file.categories, &mut base.categories);
    list(in_file.issues, &mut base.issues);
    list(in_file.sensitive, &mut base.sensitive);
    // The main language stands there once more under its name, with the same text.
    let main = details.in_file.description.trim();
    if let Some((language, other)) = written.descriptions.iter().find(|(_, other)| other.trim() != main) {
        base.language2.clone_from(language);
        base.description2 = other.trim().to_string();
    }
    if !written.place.is_empty() {
        base.place.clone_from(&written.place);
        base.places = written.place.split(", ").map(str::to_string).collect();
        base.place_guessed = false;
    }
    Some((base, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> Vec<String> {
        text.split(';').map(str::to_string).collect()
    }

    fn picture(title: &str, description: &str, tags: &str) -> Details {
        let mut details = Details::default();
        details.in_file.title = title.into();
        details.in_file.description = description.into();
        details.in_file.tags = list(tags);
        details
    }

    fn database() -> Described {
        Described {
            title: "From the database".into(),
            description: "Old text".into(),
            tags: list("hund;qualität: schlecht;strand"),
            quality: "poor".into(),
            text: "STRAND".into(),
            places: list("Siófok;Magyarország"),
            place_guessed: true,
            ..Described::default()
        }
    }

    #[test]
    fn the_picture_comes_first() {
        let tags =
            "saját;AI/kutya;AI/minőség: jó;AI/hiba: csukott szem;AI/típus: számla, blokk;AI/emberek: 6+;\
                    AI/érzékeny: személyes adat;AI/tengerpart;AI/running";
        let details = picture("Vizsla", "Egy kutya fut", tags);
        let written = Written {
            descriptions: vec![("hu".into(), "Egy kutya fut".into()), ("en".into(), "A dog runs".into())],
            ..Written::default()
        };
        let (seen, is_written) = seen(&details, &written, Some(database())).unwrap();
        assert!(is_written);
        assert_eq!((seen.title.as_str(), seen.description.as_str()), ("Vizsla", "Egy kutya fut"));
        assert_eq!((seen.language2.as_str(), seen.description2.as_str()), ("en", "A dog runs"));
        assert_eq!(
            (seen.quality.as_str(), seen.kind.as_str(), seen.people.as_str()),
            ("good", "receipt", "6+")
        );
        assert_eq!(
            (seen.issues.join(";"), seen.sensitive.join(";")),
            ("eyes_closed".into(), "personal_document".into())
        );
        assert_eq!(
            (seen.tags.join(";"), seen.categories.join(";")),
            ("kutya;running".into(), "beach".into())
        );
        // What is not in the picture comes from the database.
        assert_eq!((seen.text.as_str(), seen.places.len(), seen.place_guessed), ("STRAND", 2, true));
    }

    #[test]
    fn what_kde_keeps_is_not_in_the_file() {
        let mut file = picture("", "Egy kutya fut", "kutya;AI/minőség: jó;tenger").in_file;
        let mut written = Written {
            kde_comment: "Egy kutya fut".into(),
            kde_tags: "kutya, minőség: jó".into(),
            tags: list("AI/minőség: jó;tenger"),
            ..Written::default()
        };
        let whole = file.clone();
        only_in_file(&mut file, &written);
        assert_eq!((file.description.as_str(), file.tags.join(";")), ("", "AI/minőség: jó;tenger".into()));
        written.has_description = true;
        let mut file = whole;
        only_in_file(&mut file, &written);
        assert_eq!(file.description, "Egy kutya fut");
    }

    #[test]
    fn nothing_stands_there_twice() {
        let known = Described { quality: "good".into(), categories: list("beach"), ..database() };
        for tag in ["quality: good", "Minőség: jó", "tengerpart", "AI/hund", "Hund"] {
            assert!(says(&known, tag), "{tag}");
        }
        for tag in ["quality: poor", "hegy", "nyaralás", "people: 2"] {
            assert!(!says(&known, tag), "{tag}");
        }
    }

    #[test]
    fn only_one_of_the_two() {
        let own = picture("OLYMPUS", "", "saját");
        assert_eq!(seen(&own, &Written::default(), None), None);
        // The text of a camera is no text of the model.
        let (known, is_written) = seen(&own, &Written::default(), Some(database())).unwrap();
        assert_eq!((known.title.as_str(), is_written), ("From the database", false));
        assert_eq!((known.tags.join(";"), known.categories.join(";")), ("hund".into(), "beach".into()));
        let written = picture("A dog", "", "AI/dog;AI/issue: too dark;AI/quality: new one");
        let (known, _) = seen(&written, &Written::default(), None).unwrap();
        assert_eq!((known.issues.join(";"), known.quality.as_str()), ("too_dark".into(), "new one"));
    }
}
