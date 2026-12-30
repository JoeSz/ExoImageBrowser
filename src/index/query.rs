// The search language: words, "exact words", -not, and fields: tag:dog year:2024 place:"Lake Balaton".
// Several values of one field: any of them; tag:dog+sea wants both tags. Everything else: all of it. The names of the fields are good in Hungarian,
// German and English, with or without accents.

use super::words::{self, fold, Language, Named};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Tag,
    Category,
    Kind,
    Quality,
    Issue,
    Year,
    Month,
    Season,
    Date,
    Place,
    Country,
    Text,
    Camera,
    Described,
    Burst,
    Similar,
    Folder,
    People,
    Ending,
    Media,
    Stars,
    /// South, west, north, east: written by the map.
    Area,
}

impl Field {
    pub const ALL: [Field; 22] = [
        Field::Tag,
        Field::Category,
        Field::Kind,
        Field::Quality,
        Field::Issue,
        Field::Year,
        Field::Month,
        Field::Season,
        Field::Date,
        Field::Place,
        Field::Country,
        Field::Text,
        Field::Camera,
        Field::Described,
        Field::Burst,
        Field::Similar,
        Field::Folder,
        Field::People,
        Field::Ending,
        Field::Media,
        Field::Stars,
        Field::Area,
    ];
}

/// The first three are written into the search by the filters: Hungarian, German, English.
const NAMES: &[(Field, &[&str])] = &[
    (Field::Tag, &["tag", "tag", "tag", "címke", "schlagwort", "tags"]),
    (Field::Category, &["kat", "kat", "cat", "kategória", "kategorie", "category"]),
    (Field::Kind, &["fajta", "art", "kind"]),
    (Field::Quality, &["minőség", "qualität", "quality", "q"]),
    (Field::Issue, &["hiba", "fehler", "issue"]),
    (Field::Year, &["év", "jahr", "year"]),
    (Field::Month, &["hónap", "monat", "month"]),
    (Field::Season, &["évszak", "jahreszeit", "season"]),
    (Field::Date, &["dátum", "datum", "date", "nap"]),
    (Field::Place, &["hely", "ort", "place"]),
    (Field::Country, &["ország", "land", "country"]),
    (Field::Text, &["szöveg", "text", "text", "ocr"]),
    (Field::Camera, &["gép", "kamera", "camera"]),
    (Field::Described, &["leírt", "beschrieben", "described"]),
    (Field::Burst, &["sorozat", "serie", "burst"]),
    (Field::Similar, &["hasonló", "ähnlich", "similar"]),
    (Field::Folder, &["mappa", "ordner", "folder"]),
    (Field::People, &["ember", "personen", "people"]),
    (Field::Ending, &["ext", "ext", "ext", "típus", "typ"]),
    (Field::Media, &["média", "medien", "media"]),
    (Field::Stars, &["csillag", "sterne", "stars", "rating"]),
    (Field::Area, &["térkép", "karte", "map"]),
];

fn field_of(name: &str) -> Option<Field> {
    let name = fold(name);
    NAMES.iter().find(|(_, names)| names.iter().any(|known| fold(known) == name)).map(|(field, _)| *field)
}

/// The codes of a field and their names, if it has some.
pub fn codes_of(field: Field) -> &'static [Named] {
    match field {
        Field::Category => words::CATEGORIES,
        Field::Kind => words::KINDS,
        Field::Quality => words::QUALITY,
        Field::Issue => words::ISSUES,
        Field::Season => words::SEASONS,
        Field::Month => words::MONTHS,
        Field::Described | Field::Burst | Field::Similar => words::YES_NO,
        Field::Media => words::MEDIA,
        _ => &[],
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub not: bool,
    /// None: a word.
    pub field: Option<Field>,
    pub value: String,
    /// As it was typed.
    pub raw: String,
}

/// One piece of the text: up to the next space that is not inside of quotation marks.
fn pieces(text: &str) -> Vec<String> {
    let (mut out, mut piece, mut quoted) = (Vec::new(), String::new(), false);
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                piece.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                out.extend((!piece.is_empty()).then(|| std::mem::take(&mut piece)))
            }
            c => piece.push(c),
        }
    }
    out.extend((!piece.is_empty()).then_some(piece));
    out
}

pub fn parse(text: &str) -> Vec<Term> {
    let mut out = Vec::new();
    for raw in pieces(text) {
        let not = raw.starts_with('-');
        let rest = &raw[usize::from(not)..];
        // (A colon inside of quotation marks does not end the name of a field.)
        let named = rest.split_once(':').filter(|(name, _)| !name.contains('"'));
        let (field, value) = match named.and_then(|(name, value)| Some((field_of(name)?, value))) {
            Some((field, value)) => (Some(field), value),
            None => (None, rest),
        };
        let value = value.replace('"', "").trim().to_string();
        // ("tag:" is still being typed.)
        if !value.is_empty() {
            out.push(Term { not, field, value, raw });
        }
    }
    out
}

/// "place:"Lake Balaton"", with the name of the field in this language.
fn written(field: Field, value: &str, not: bool, language: Language) -> String {
    let name =
        NAMES.iter().find(|(known, _)| *known == field).map_or("", |(_, names)| names[language as usize]);
    let value = value.replace('"', "");
    let quoted = value.contains(|c: char| c.is_whitespace() || c == ':') || value.starts_with('-');
    let value = if quoted { format!("\"{value}\"") } else { value };
    format!("{}{name}:{value}", if not { "-" } else { "" })
}

/// Whether two values of a field mean the same: "beach" and "tengerpart" do.
fn same(field: Field, a: &str, b: &str) -> bool {
    let whole = |text: &str| {
        let text = fold(text);
        codes_of(field)
            .iter()
            .find(|(code, names)| *code == text || names.iter().any(|n| fold(n) == text))
            .map(|n| n.0)
    };
    fold(a) == fold(b) || (whole(a).is_some() && whole(a) == whole(b))
}

/// The tags of tag:dog+sea. (A plus at an end belongs to the name: C++.)
pub fn all_of(value: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, _) in value.match_indices('+') {
        if !value[start..i].trim().is_empty() && value[i + 1..].starts_with(|c: char| c != '+') {
            parts.push(value[start..i].trim());
            start = i + 1;
        }
    }
    parts.push(value[start..].trim());
    parts
}

/// Whether this condition asks for the value, alone or together with others.
fn asks_for(term: &Term, field: Field, value: &str) -> bool {
    term.field == Some(field)
        && if field == Field::Tag {
            all_of(&term.value).iter().any(|part| same(field, part, value))
        } else {
            same(field, &term.value, value)
        }
}

/// Is it in the search? Some(true): it is left out (-).
pub fn state(query: &[Term], field: Field, value: &str) -> Option<bool> {
    query.iter().find(|term| asks_for(term, field, value)).map(|term| term.not)
}

/// What a click on a filter does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Add,
    /// The pictures without it.
    Not,
    /// A tag together with the one that is in the search already: the pictures that have both.
    Both,
}

/// A click on a filter: takes it out when it is in the search, otherwise puts it at the end. `value` may be a code; it
/// is written with its name.
pub fn toggle(query: &str, field: Field, value: &str, click: Click, language: Language) -> String {
    let terms = parse(query);
    let known = terms.iter().any(|term| asks_for(term, field, value));
    let not = click == Click::Not;
    // The last tag condition gets one more.
    let together = terms.iter().rposition(|term| term.field == Some(field) && !term.not);
    let together = together.filter(|_| click == Click::Both && field == Field::Tag && !known);
    let mut kept = Vec::new();
    for (i, term) in terms.iter().enumerate() {
        if together == Some(i) {
            kept.push(written(field, &format!("{}+{value}", term.value), false, language));
        } else if known && asks_for(term, field, value) {
            // (Of several together only this one goes.)
            let others: Vec<&str> =
                all_of(&term.value).into_iter().filter(|part| !same(field, part, value)).collect();
            if field == Field::Tag && !others.is_empty() {
                kept.push(written(field, &others.join("+"), term.not, language));
            }
        } else {
            kept.push(term.raw.clone());
        }
    }
    if !known && together.is_none() {
        let value = if value == words::NO_ISSUE.0 && field == Field::Issue {
            words::NO_ISSUE.1[language as usize]
        } else {
            words::name(value, codes_of(field), language)
        };
        kept.push(written(field, value, not, language));
    }
    kept.join(" ")
}

/// Without the conditions of this field; None: without all fields, only the words stay.
pub fn without(terms: &[Term], field: Option<Field>) -> Vec<Term> {
    terms
        .iter()
        .filter(|term| term.field.is_none() || (field.is_some() && term.field != field))
        .cloned()
        .collect()
}

pub fn text_of(terms: &[Term]) -> String {
    terms.iter().map(|term| term.raw.as_str()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(text: &str) -> Vec<(bool, Option<Field>, String)> {
        parse(text).into_iter().map(|t| (t.not, t.field, t.value)).collect()
    }

    #[test]
    fn words_fields_and_quotes() {
        let term = |not, field, value: &str| (not, field, value.to_string());
        assert_eq!(
            short("nyaralás -macska \"két szó\" év:2024 -HELY:\"Lake Balaton\" 12:30 tag: -"),
            [
                term(false, None, "nyaralás"),
                term(true, None, "macska"),
                term(false, None, "két szó"),
                term(false, Some(Field::Year), "2024"),
                term(true, Some(Field::Place), "Lake Balaton"),
                term(false, None, "12:30"),
            ]
        );
        // The same field in three languages; quotation marks that are not closed yet.
        assert_eq!(parse("minoseg:jó qualität:gut quality:good").len(), 3);
        assert!(parse("minoseg:jó qualität:gut quality:good")
            .iter()
            .all(|t| t.field == Some(Field::Quality)));
        assert_eq!(short("ort:\"Lake Bal"), [term(false, Some(Field::Place), "Lake Bal")]);
        assert!(parse("  ").is_empty());
    }

    #[test]
    fn a_click_puts_it_in_and_takes_it_out() {
        let text = toggle("kutya", Field::Category, "beach", Click::Add, Language::Hu);
        assert_eq!(text, "kutya kat:tengerpart");
        assert_eq!(state(&parse(&text), Field::Category, "beach"), Some(false));
        // In another language it is still the same filter.
        assert_eq!(state(&parse("cat:strand"), Field::Category, "beach"), Some(false));
        assert_eq!(toggle(&text, Field::Category, "beach", Click::Add, Language::De), "kutya");
        let text = toggle("", Field::Place, "Lake Balaton", Click::Not, Language::En);
        assert_eq!(text, "-place:\"Lake Balaton\"");
        assert_eq!(state(&parse(&text), Field::Place, "lake balaton"), Some(true));
        assert_eq!(toggle("", Field::Issue, "none", Click::Add, Language::De), "fehler:keine");
    }

    #[test]
    fn two_tags_together() {
        let click = |query: &str, tag: &str, click| toggle(query, Field::Tag, tag, click, Language::En);
        let both = click("walk tag:dog year:2024", "sea shore", Click::Both);
        assert_eq!(both, "walk tag:\"dog+sea shore\" year:2024");
        assert_eq!(state(&parse(&both), Field::Tag, "dog"), Some(false));
        assert_eq!(state(&parse(&both), Field::Tag, "sea shore"), Some(false));
        assert_eq!(click(&both, "dog", Click::Add), "walk tag:\"sea shore\" year:2024");
        // Nothing to go together with yet; other fields know only "any".
        assert_eq!(click("", "dog", Click::Both), "tag:dog");
        assert_eq!(
            toggle("year:2023", Field::Year, "2024", Click::Both, Language::En),
            "year:2023 year:2024"
        );
        assert_eq!(
            (all_of("dog+sea"), all_of("C++"), all_of("a+C+++b")),
            (vec!["dog", "sea"], vec!["C++"], vec!["a", "C++", "b"])
        );
    }

    #[test]
    fn only_the_words_stay() {
        let terms = parse("kutya év:2023 év:2024 -tag:macska");
        assert_eq!(text_of(&without(&terms, None)), "kutya");
        assert_eq!(text_of(&without(&terms, Some(Field::Year))), "kutya -tag:macska");
    }
}
