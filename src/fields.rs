// Every field that is written in an image file, as text that can be changed: EXIF (by the shared code of ExoImageViewer),
// XMP and IPTC. Title, description, tags, stars, author and copyright are not here: they stand in several places at once
// and have a window of their own.

use crate::blocks;
use crate::held::Held;
use exoimage_core::image_io::{read_details, write_details};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// "taken", "main-010f" (EXIF), "xmp:PREFIX:NAME:SPACE", "iptc:2:90"
    pub key: String,
    /// The English name; empty for the usual fields of a camera, which the window has words for.
    pub name: String,
    pub text: String,
    /// Too complicated for a line of text: only to look at.
    pub fixed: bool,
}

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// The usual name spaces of XMP.
const SPACES: [(&str, &str); 15] = [
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("xmp", "http://ns.adobe.com/xap/1.0/"),
    ("xmpRights", "http://ns.adobe.com/xap/1.0/rights/"),
    ("xmpMM", "http://ns.adobe.com/xap/1.0/mm/"),
    ("photoshop", "http://ns.adobe.com/photoshop/1.0/"),
    ("Iptc4xmpCore", "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/"),
    ("Iptc4xmpExt", "http://iptc.org/std/Iptc4xmpExt/2008-02-29/"),
    ("exif", "http://ns.adobe.com/exif/1.0/"),
    ("tiff", "http://ns.adobe.com/tiff/1.0/"),
    ("aux", "http://ns.adobe.com/exif/1.0/aux/"),
    ("exifEX", "http://cipa.jp/exif/1.0/"),
    ("lr", "http://ns.adobe.com/lightroom/1.0/"),
    ("digiKam", "http://www.digikam.org/ns/1.0/"),
    ("MicrosoftPhoto", "http://ns.microsoft.com/photo/1.0/"),
    ("exoimage", OURS),
];

/// Only in encrypted pictures: all that a model has said, which stands in the database for the others (see src/describing/inside.rs).
const OURS: &str = "https://github.com/JoeSz/ExoImageBrowser/ns/1.0/";
const SAID: &str = "Said";

/// What the other window writes (name spaces as above).
const ELSEWHERE: [(&str, &str); 12] = [
    ("dc", "title"),
    ("dc", "description"),
    ("dc", "subject"),
    ("dc", "creator"),
    ("dc", "rights"),
    ("xmp", "Rating"),
    ("lr", "hierarchicalSubject"),
    ("digiKam", "TagsList"),
    ("MicrosoftPhoto", "Rating"),
    ("MicrosoftPhoto", "LastKeywordXMP"),
    ("MicrosoftPhoto", "LastKeywordIPTC"),
    ("exoimage", SAID),
];

/// Those that people look for are offered even when they are empty.
const OFFERED: [(&str, &str); 8] = [
    ("photoshop", "Headline"),
    ("photoshop", "City"),
    ("photoshop", "State"),
    ("photoshop", "Country"),
    ("photoshop", "Credit"),
    ("photoshop", "Source"),
    ("photoshop", "Instructions"),
    ("Iptc4xmpCore", "Location"),
];

/// Names of the IPTC fields that hold a text.
const IPTC: [(u8, u8, &str); 41] = [
    (1, 5, "Destination"),
    (1, 30, "ServiceIdentifier"),
    (1, 40, "EnvelopeNumber"),
    (1, 70, "DateSent"),
    (1, 80, "TimeSent"),
    (2, 3, "ObjectTypeReference"),
    (2, 4, "ObjectAttributeReference"),
    (2, 7, "EditStatus"),
    (2, 10, "Urgency"),
    (2, 12, "SubjectReference"),
    (2, 15, "Category"),
    (2, 20, "SupplementalCategories"),
    (2, 22, "FixtureIdentifier"),
    (2, 26, "ContentLocationCode"),
    (2, 27, "ContentLocationName"),
    (2, 30, "ReleaseDate"),
    (2, 35, "ReleaseTime"),
    (2, 37, "ExpirationDate"),
    (2, 38, "ExpirationTime"),
    (2, 40, "SpecialInstructions"),
    (2, 55, "DateCreated"),
    (2, 60, "TimeCreated"),
    (2, 62, "DigitalCreationDate"),
    (2, 63, "DigitalCreationTime"),
    (2, 65, "OriginatingProgram"),
    (2, 70, "ProgramVersion"),
    (2, 75, "ObjectCycle"),
    (2, 85, "By-lineTitle"),
    (2, 90, "City"),
    (2, 92, "Sub-location"),
    (2, 95, "Province-State"),
    (2, 100, "Country-PrimaryLocationCode"),
    (2, 101, "Country-PrimaryLocationName"),
    (2, 103, "OriginalTransmissionReference"),
    (2, 105, "Headline"),
    (2, 110, "Credit"),
    (2, 115, "Source"),
    (2, 118, "Contact"),
    (2, 121, "LocalCaption"),
    (2, 122, "Writer-Editor"),
    (2, 135, "LanguageIdentifier"),
];
const UTF8: &[u8] = b"\x1B%G";

fn usual_prefix(space: &str) -> Option<&'static str> {
    SPACES.iter().find(|(_, known)| *known == space).map(|(prefix, _)| *prefix)
}

// ---------- XMP ----------

/// One property of the XMP text: what it says, and where it stands in it.
struct Property {
    prefix: String,
    space: String,
    name: String,
    text: String,
    fixed: bool,
    place: Range<usize>,
    /// "Bag", "Seq" or "Alt"; empty: a plain text.
    list: &'static str,
}

fn descriptions<'a>(doc: &'a Document<'a>) -> impl Iterator<Item = Node<'a, 'a>> {
    let rdf = doc.descendants().find(|node| node.has_tag_name((RDF, "RDF")));
    rdf.into_iter().flat_map(|rdf| rdf.children().filter(|node| node.has_tag_name((RDF, "Description"))))
}

fn words(node: Node) -> String {
    let all: String = node.descendants().filter(Node::is_text).filter_map(|text| text.text()).collect();
    all.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn properties(xmp: &str) -> Vec<Property> {
    let Ok(doc) = Document::parse(xmp) else { return vec![] };
    let mut found = Vec::new();
    for description in descriptions(&doc) {
        for attribute in description.attributes() {
            let space = attribute.namespace().unwrap_or_default();
            if space == RDF || space == XML || space.is_empty() {
                continue;
            }
            found.push(Property {
                prefix: description.lookup_prefix(space).unwrap_or_default().to_string(),
                space: space.into(),
                name: attribute.name().into(),
                text: attribute.value().into(),
                fixed: false,
                place: attribute.range(),
                list: "",
            });
        }
        for element in description.children().filter(Node::is_element) {
            let space = element.tag_name().namespace().unwrap_or_default();
            let inside = element.children().find(Node::is_element);
            let list = ["Bag", "Seq", "Alt"]
                .into_iter()
                .find(|kind| inside.is_some_and(|n| n.has_tag_name((RDF, *kind))));
            let items: Vec<Node> =
                inside.iter().flat_map(|list| list.children().filter(Node::is_element)).collect();
            let plain = |node: &Node| {
                let marks = node.attributes().filter(|a| a.namespace() != Some(XML));
                !node.children().any(|child| child.is_element()) && marks.count() == 0
            };
            let (text, fixed) = match list {
                Some("Alt") => {
                    let usual = items.iter().find(|item| item.attribute((XML, "lang")) == Some("x-default"));
                    let first = usual.or(items.first()).map(|item| words(*item)).unwrap_or_default();
                    // (With other languages in it, one line would lose them.)
                    (first, items.len() > 1 || !items.iter().all(plain))
                }
                Some(_) => {
                    let texts: Vec<String> = items.iter().map(|item| words(*item)).collect();
                    (texts.join("; "), !items.iter().all(plain))
                }
                None if inside.is_some() || element.attributes().count() > 0 => (structure(element), true),
                None => (words(element), false),
            };
            let text =
                if fixed && text.trim_matches([';', ' ']).is_empty() { structure(element) } else { text };
            found.push(Property {
                prefix: element.lookup_prefix(space).unwrap_or_default().to_string(),
                space: space.into(),
                name: element.tag_name().name().into(),
                text,
                fixed,
                place: element.range(),
                list: list.unwrap_or(""),
            });
        }
    }
    found
}

/// All that a complicated property says, only for looking at it.
fn structure(element: Node) -> String {
    let mut parts = Vec::new();
    for node in element.descendants().filter(Node::is_element) {
        let known = |space: Option<&str>| space != Some(RDF) && space != Some(XML);
        let marks = node.attributes().filter(|a| known(a.namespace()));
        parts.extend(marks.map(|a| format!("{}={}", a.name(), a.value())));
        let plain = !node.children().any(|child| child.is_element());
        let text = words(node);
        if plain && !text.is_empty() {
            let name = node.tag_name();
            parts.push(if known(name.namespace()) { format!("{}={text}", name.name()) } else { text });
        }
    }
    parts.join(", ")
}

fn key_of(prefix: &str, name: &str, space: &str) -> String {
    format!("xmp:{prefix}:{name}:{space}")
}

/// Prefix, name and name space.
fn parts_of(key: &str) -> Option<(&str, &str, &str)> {
    let mut parts = key.strip_prefix("xmp:")?.splitn(3, ':');
    Some((parts.next()?, parts.next()?, parts.next()?))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const EMPTY: &str = "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
    <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"></rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>";

/// The XMP text with other values; an empty one takes the property out.
fn changed_xmp(xmp: Option<&str>, changes: &BTreeMap<&str, &str>) -> Option<String> {
    let xmp = xmp.unwrap_or(EMPTY);
    let known = properties(xmp);
    let mut gone: Vec<Range<usize>> = Vec::new();
    let mut new = String::new();
    for (key, text) in changes {
        let (prefix, name, space) = parts_of(key)?;
        let same = known.iter().filter(|p| p.space == space && p.name == name);
        let mut list = "";
        for property in same {
            if property.fixed {
                return None;
            }
            gone.push(property.place.clone());
            list = property.list;
        }
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let value = match list {
            "" => escaped(text),
            "Alt" => format!("<rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt>", escaped(text)),
            list => {
                let items = text.split(';').map(str::trim).filter(|item| !item.is_empty());
                let items: String = items.map(|item| format!("<rdf:li>{}</rdf:li>", escaped(item))).collect();
                format!("<rdf:{list}>{items}</rdf:{list}>")
            }
        };
        let prefix = if prefix.is_empty() { "ns1" } else { prefix };
        new.push_str(&format!(
            "<rdf:Description xmlns:rdf=\"{RDF}\" rdf:about=\"\" xmlns:{prefix}=\"{}\"><{prefix}:{name}>{value}</{prefix}:{name}>\
             </rdf:Description>",
            escaped(space)
        ));
    }
    let mut out = xmp.to_string();
    gone.sort_by_key(|place| std::cmp::Reverse(place.start));
    for place in gone {
        out.replace_range(place, "");
    }
    let end = {
        let doc = Document::parse(&out).ok()?;
        let rdf = doc.descendants().find(|node| node.has_tag_name((RDF, "RDF")))?;
        let whole = &out[rdf.range()];
        if !whole.contains("</") {
            // "<rdf:RDF .../>": nothing can be put into it.
            return changed_xmp(Some(EMPTY), changes);
        }
        rdf.range().start + whole.rfind("</")?
    };
    out.insert_str(end, &new);
    // A text that no program can read any more must not get into a photo.
    Document::parse(&out).is_ok().then_some(out)
}

// ---------- IPTC ----------

type Datasets = Vec<((u8, u8), Vec<u8>)>;

fn datasets(data: &[u8]) -> Option<Datasets> {
    let found = heifer::Iptc::parse(data).ok()?;
    Some(found.datasets().iter().map(|set| ((set.record, set.number), set.value.to_vec())).collect())
}

/// Files without a word about their character set are UTF-8 or, from older programs, one byte per letter.
fn decoded(value: &[u8]) -> String {
    match std::str::from_utf8(value) {
        Ok(text) => text.to_string(),
        Err(_) => value.iter().copied().map(char::from).collect(),
    }
}

fn iptc_name(id: (u8, u8)) -> Option<&'static str> {
    IPTC.iter().find(|(record, number, _)| (*record, *number) == id).map(|(_, _, name)| *name)
}

fn iptc_id(key: &str) -> Option<(u8, u8)> {
    let (record, number) = key.strip_prefix("iptc:")?.split_once(':')?;
    Some((record.parse().ok()?, number.parse().ok()?))
}

fn changed_iptc(data: Option<&[u8]>, changes: &BTreeMap<&str, &str>) -> Option<Vec<u8>> {
    let mut sets = match data {
        Some(data) => datasets(data)?,
        None => vec![],
    };
    // Everything is UTF-8 from then on.
    for (id, value) in &mut sets {
        if iptc_name(*id).is_some() || matches!(id, (2, 5 | 25 | 80 | 116 | 120)) {
            *value = decoded(value).into_bytes();
        }
    }
    sets.retain(|(id, _)| *id != (1, 90));
    sets.insert(0, ((1, 90), UTF8.to_vec()));
    if !sets.iter().any(|(id, _)| *id == (2, 0)) {
        sets.push(((2, 0), vec![0, 4]));
    }
    for (key, text) in changes {
        let id = iptc_id(key)?;
        // (Several of the same stand in one line.)
        let several = sets.iter().filter(|(known, _)| *known == id).count() > 1;
        sets.retain(|(known, _)| *known != id);
        let parts: Vec<&str> = if several { text.split(';').collect() } else { vec![text] };
        let parts = parts.into_iter().map(str::trim).filter(|part| !part.is_empty());
        sets.extend(parts.map(|part| (id, part.as_bytes().to_vec())));
    }
    sets.sort_by_key(|((record, _), _)| *record);
    let mut out = Vec::new();
    for ((record, number), value) in sets {
        out.extend([0x1C, record, number]);
        match u16::try_from(value.len()) {
            Ok(length) if length < 0x8000 => out.extend(length.to_be_bytes()),
            _ => {
                out.extend([0x80, 4]);
                out.extend((value.len() as u32).to_be_bytes());
            }
        }
        out.extend(value);
    }
    Some(out)
}

// ---------- all of them ----------

/// None: nothing can be written into this file.
/// What else is written in a picture for people to read: title and description in single languages, and the names of the place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    /// "hu", and the text.
    pub titles: Vec<(String, String)>,
    pub descriptions: Vec<(String, String)>,
    pub place: String,
    /// What KDE keeps beside the file: Dolphin and Gwenview show it.
    pub kde_tags: String,
    pub kde_comment: String,
    /// The file itself has a description. (Where notes are read, the comment of KDE steps in for a missing one.)
    pub has_description: bool,
    /// The tags of the file itself, as they stand there.
    pub tags: Vec<String>,
    /// See `said_key`.
    pub said: String,
    /// What the camera has written: the usual fields (src/camera.rs), and all others.
    pub camera: crate::camera::Rows,
    pub more: crate::camera::Rows,
    /// "Display P3"; empty: none, or nobody knows its name.
    pub colours: String,
}

/// The field for what a model has said about an encrypted picture.
pub fn said_key() -> String {
    key_of("exoimage", SAID, OURS)
}

/// Tags and comment of KDE.
fn of_kde(path: &Path) -> (String, String) {
    #[cfg(target_os = "linux")]
    {
        let text = |name: &str| {
            let value = xattr::get(path, name).ok().flatten().unwrap_or_default();
            String::from_utf8_lossy(&value).into_owned()
        };
        let tags = text("user.xdg.tags");
        let tags: Vec<&str> = tags.split(',').map(str::trim).filter(|tag| !tag.is_empty()).collect();
        (tags.join(", "), text("user.xdg.comment"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        Default::default()
    }
}

pub fn written(path: &Path) -> Written {
    written_in(&Held::disk(path))
}

pub fn written_in(file: &Held) -> Written {
    let (kde_tags, kde_comment) = file.on_disk().map(of_kde).unwrap_or_default();
    let mut found = Written { kde_tags, kde_comment, ..Written::default() };
    // (A film is large, and has none of the rest.)
    if !crate::decode::is_picture(file.name()) {
        return found;
    }
    let blocks = if blocks::is_heif_file(file) {
        blocks::look(file, blocks::read).flatten()
    } else {
        blocks::read(file)
    };
    let blocks = blocks.unwrap_or_default();
    if let Some(doc) = blocks.xmp.as_deref().and_then(|xmp| Document::parse(xmp).ok()) {
        for element in descriptions(&doc).flat_map(|one| one.children().filter(Node::is_element)) {
            let name = element.tag_name().name();
            if matches!(name, "subject" | "TagsList" | "hierarchicalSubject") {
                let items = element.descendants().filter(|item| item.has_tag_name((RDF, "li")));
                found.tags.extend(items.map(words).filter(|tag| !tag.is_empty()));
            }
            found.has_description |= name == "description" && !words(element).is_empty();
            let list =
                match (element.tag_name().namespace().and_then(usual_prefix), element.tag_name().name()) {
                    (Some("dc"), "title") => &mut found.titles,
                    (Some("dc"), "description") => &mut found.descriptions,
                    _ => continue,
                };
            for item in element.descendants().filter(|item| item.has_tag_name((RDF, "li"))) {
                let language = item.attribute((XML, "lang")).filter(|language| *language != "x-default");
                let text = words(item);
                if let Some(language) = language.filter(|_| !text.is_empty()) {
                    list.push((language.to_string(), text));
                }
            }
        }
    }
    let xmp = blocks.xmp.as_deref().map(properties).unwrap_or_default();
    let iptc = blocks.iptc.as_deref().and_then(datasets).unwrap_or_default();
    let caption = iptc.iter().any(|(id, value)| *id == (2, 120) && !decoded(value).trim().is_empty());
    let exif = file.at(exoimage_core::image_io::read_exif);
    if let Some(exif) = &exif {
        (found.camera, found.more) = (crate::camera::usual(exif), crate::camera::others(exif));
    }
    let profile = file.at(exoimage_core::image_io::read_metadata).icc;
    found.colours =
        profile.and_then(|profile| exoimage_core::colour::name(&profile)).unwrap_or_default().trim().into();
    let exif = exif.as_ref().and_then(|exif| exif.get_field(exif::Tag::ImageDescription, exif::In::PRIMARY));
    let exif = exif.is_some_and(|field| match &field.value {
        exif::Value::Ascii(parts) => parts.iter().any(|part| part.iter().any(|b| !matches!(b, 0 | b' '))),
        _ => false,
    });
    found.has_description |= caption || exif;
    let keywords = iptc.iter().filter(|(id, _)| *id == (2, 25)).map(|(_, value)| decoded(value));
    found.tags.extend(keywords.filter(|tag| !tag.trim().is_empty()));
    let said = xmp.iter().find(|one| one.name == SAID && one.space == OURS);
    found.said = said.map(|one| one.text.clone()).unwrap_or_default();
    let mut places: Vec<String> = Vec::new();
    for (name, id) in [("City", (2, 90)), ("State", (2, 95)), ("Country", (2, 101))] {
        let ours = |one: &&Property| one.name == name && usual_prefix(&one.space) == Some("photoshop");
        let of_xmp = xmp.iter().find(ours).map(|one| one.text.clone());
        let of_iptc = || iptc.iter().find(|(known, _)| *known == id).map(|(_, value)| decoded(value));
        let text = of_xmp.or_else(of_iptc).unwrap_or_default();
        let text = text.trim_matches(['\0', ' ']);
        if !text.is_empty() && !places.iter().any(|known| known == text) {
            places.push(text.to_string());
        }
    }
    found.place = places.join(", ");
    found
}

pub fn read(file: &Held) -> Option<Vec<Field>> {
    if blocks::is_heif_file(file) {
        return blocks::look(file, read_plain)?;
    }
    read_plain(file)
}

fn read_plain(file: &Held) -> Option<Vec<Field>> {
    let camera = file.at(read_details)?;
    let mut all: Vec<Field> = camera
        .into_iter()
        .map(|field| Field { key: field.key, name: field.name, text: field.text, fixed: false })
        .collect();
    let blocks = blocks::read(file).unwrap_or_default();
    let elsewhere = |space: &str, name: &str| {
        usual_prefix(space).is_some_and(|prefix| ELSEWHERE.contains(&(prefix, name)))
    };
    let mut xmp: Vec<Field> = Vec::new();
    for property in blocks.xmp.as_deref().map(properties).unwrap_or_default() {
        if elsewhere(&property.space, &property.name) {
            continue;
        }
        let prefix = usual_prefix(&property.space).unwrap_or(&property.prefix).to_string();
        let key = key_of(&prefix, &property.name, &property.space);
        // (The same one twice: only the first counts.)
        if !xmp.iter().any(|known| known.key == key) {
            let name = format!("XMP {prefix}: {}", property.name);
            xmp.push(Field { key, name, text: property.text, fixed: property.fixed });
        }
    }
    for (prefix, name) in OFFERED {
        let field = new_field(&format!("{prefix}:{name}"))?;
        if !xmp.iter().any(|known| known.key == field.key) {
            xmp.push(field);
        }
    }
    all.extend(xmp);
    let mut iptc: Vec<Field> = Vec::new();
    for (id, value) in blocks.iptc.as_deref().and_then(datasets).unwrap_or_default() {
        let Some(name) = iptc_name(id) else { continue };
        let key = format!("iptc:{}:{}", id.0, id.1);
        let text = decoded(&value).trim_end_matches(['\0', ' ']).to_string();
        match iptc.iter_mut().find(|known| known.key == key) {
            Some(known) => known.text = format!("{}; {text}", known.text),
            None => iptc.push(Field { key, name: format!("IPTC: {name}"), text, fixed: false }),
        }
    }
    all.extend(iptc);
    Some(all)
}

/// A field that the file does not have yet: "photoshop:City", "IPTC:City". None: there is no such field.
pub fn new_field(typed: &str) -> Option<Field> {
    let (prefix, name) = typed.trim().split_once(':')?;
    let (prefix, name) = (prefix.trim(), name.trim());
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if same(prefix, "iptc") {
        let (record, number, name) = IPTC.iter().find(|(_, _, known)| same(known, name))?;
        let key = format!("iptc:{record}:{number}");
        return Some(Field { key, name: format!("IPTC: {name}"), text: String::new(), fixed: false });
    }
    let prefix = prefix.trim_start_matches("XMP ").trim_start_matches("XMP-");
    let (prefix, space) = SPACES.iter().find(|(known, _)| same(known, prefix))?;
    let letters = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let good = name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(letters);
    if !good || ELSEWHERE.contains(&(prefix, name)) {
        return None;
    }
    let name_shown = format!("XMP {prefix}: {name}");
    Some(Field { key: key_of(prefix, name, space), name: name_shown, text: String::new(), fixed: false })
}

/// Writes the changed fields; an empty text takes a field out. Not for HEIC and AVIF (see blocks.rs).
pub fn write(file: &Held, changes: &BTreeMap<String, String>) -> Result<(), String> {
    let of = |start: &str| -> BTreeMap<&str, &str> {
        let mine = changes.iter().filter(|(key, _)| key.starts_with(start));
        mine.map(|(key, text)| (key.as_str(), text.as_str())).collect()
    };
    let (xmp, iptc) = (of("xmp:"), of("iptc:"));
    let camera = changes.iter().filter(|(key, _)| !key.starts_with("xmp:") && !key.starts_with("iptc:"));
    // (First, before anything is written.)
    if iptc.values().any(|text| !text.trim().is_empty()) && !blocks::holds_iptc(file) {
        return Err("this kind of file has no place for IPTC fields; the XMP ones say the same".into());
    }
    let camera: Vec<(String, String)> = camera.map(|(key, text)| (key.clone(), text.clone())).collect();
    file.at(|path| write_details(path, &camera)).map_err(|error| error.to_string())?;
    if xmp.is_empty() && iptc.is_empty() {
        return Ok(());
    }
    let failed = "these fields cannot be written into this file";
    let old = blocks::read(file).ok_or(failed)?;
    let new_xmp =
        if xmp.is_empty() { None } else { Some(changed_xmp(old.xmp.as_deref(), &xmp).ok_or(failed)?) };
    let new_iptc =
        if iptc.is_empty() { None } else { Some(changed_iptc(old.iptc.as_deref(), &iptc).ok_or(failed)?) };
    let data = file.read().map_err(|error| error.to_string())?;
    let new = blocks::with(data.to_vec(), new_xmp.clone(), new_iptc.clone());
    file.write(&new)?;
    // What does not fit is left out without a word: so it is looked at. (Not byte for byte: some files fill the end up.)
    let now = blocks::read(file).ok_or(failed)?;
    let says = |xmp: &Option<String>| -> Vec<(String, String)> {
        properties(xmp.as_deref().unwrap_or("")).into_iter().map(|p| (p.space + &p.name, p.text)).collect()
    };
    let sets = |iptc: &Option<Vec<u8>>| iptc.as_deref().and_then(datasets);
    if (new_xmp.is_some() && says(&now.xmp) != says(&new_xmp))
        || (new_iptc.is_some() && sets(&now.iptc) != sets(&new_iptc))
    {
        return Err(failed.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use exoimage_core::image_io::{read_notes, write_notes, NotesEdit};
    use image::ImageFormat;

    fn text(path: &Path, name: &str) -> Option<String> {
        read(&Held::disk(path)).unwrap().into_iter().find(|field| field.name == name).map(|field| field.text)
    }

    fn change(path: &Path, fields: &[(&str, &str)]) -> Result<(), String> {
        let all = read(&Held::disk(path)).unwrap();
        let key = |name: &str| {
            let known = all.iter().find(|field| field.name == name).map(|field| field.key.clone());
            known.unwrap_or_else(|| new_field(name).unwrap().key)
        };
        write(&Held::disk(path), &fields.iter().map(|(name, text)| (key(name), text.to_string())).collect())
    }

    #[test]
    fn xmp_and_iptc_in_every_kind_of_file() {
        let dir = Temp::new();
        for (name, format) in [
            ("a.jpg", ImageFormat::Jpeg),
            ("a.png", ImageFormat::Png),
            ("a.webp", ImageFormat::WebP),
            ("a.tif", ImageFormat::Tiff),
        ] {
            let path = if format == ImageFormat::Tiff {
                let path = dir.path(name);
                image::RgbImage::from_pixel(8, 8, image::Rgb([90, 120, 30])).save(&path).unwrap();
                path
            } else {
                dir.file(name, &exoimage_core::test_fixtures::camera_file(format, 1))
            };
            let edit = NotesEdit {
                title: Some("Kikötő & <hajó>".into()),
                tags: Some(vec!["hajó".into(), "tó".into()]),
                ..Default::default()
            };
            write_notes(&path, &edit).unwrap();
            assert_eq!(text(&path, "XMP photoshop: City").as_deref(), Some(""), "offered in {name}");
            change(&path, &[("XMP photoshop: City", "Siófok & Zamárdi"), ("dc:source", "own")]).unwrap();
            // PNG and WebP have no place for the old IPTC fields.
            let old = blocks::holds_iptc(&Held::disk(&path));
            assert_eq!(old, matches!(format, ImageFormat::Jpeg | ImageFormat::Tiff));
            assert_eq!(change(&path, &[("IPTC:City", "Siófok")]).is_ok(), old, "{name}");
            assert_eq!(text(&path, "XMP photoshop: City").as_deref(), Some("Siófok & Zamárdi"), "{name}");
            assert_eq!(text(&path, "XMP dc: source").as_deref(), Some("own"));
            assert_eq!(text(&path, "IPTC: City").as_deref(), old.then_some("Siófok"));
            let notes = read_notes(&path);
            assert_eq!(notes.title, "Kikötő & <hajó>", "the rest stays in {name}");
            assert_eq!(notes.tags, ["hajó", "tó"]);
            assert!(image::open(&path).is_ok());
            change(&path, &[("XMP photoshop: City", "")]).unwrap();
            if old {
                change(&path, &[("IPTC: City", "")]).unwrap();
            }
            assert_eq!(text(&path, "XMP photoshop: City").as_deref(), Some(""));
            assert_eq!(text(&path, "IPTC: City"), None);
        }
    }

    #[test]
    fn what_other_programs_write() {
        let xmp = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>
            <rdf:Description rdf:about='' xmlns:xmp='http://ns.adobe.com/xap/1.0/' xmlns:my='http://my.own/ns/' xmp:CreatorTool='Cam 1'
             xmp:Rating='3'><my:List><rdf:Bag><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag></my:List>
             <my:Deep rdf:parseType='Resource'><my:x>1</my:x><my:y>2</my:y></my:Deep></rdf:Description></rdf:RDF></x:xmpmeta>";
        let all = properties(xmp);
        let one = |name: &str| all.iter().find(|p| p.name == name).unwrap();
        assert_eq!((one("CreatorTool").text.as_str(), one("List").text.as_str()), ("Cam 1", "a; b"));
        assert!(one("Deep").fixed && one("Deep").text.contains("x=1") && !one("List").fixed);
        let (tool, list, deep) = (
            key_of("xmp", "CreatorTool", "http://ns.adobe.com/xap/1.0/"),
            key_of("my", "List", "http://my.own/ns/"),
            key_of("my", "Deep", "http://my.own/ns/"),
        );
        let new =
            changed_xmp(Some(xmp), &[(tool.as_str(), "Cam \"2\""), (list.as_str(), "a; c")].into()).unwrap();
        let all = properties(&new);
        let one = |name: &str| all.iter().find(|p| p.name == name).unwrap();
        assert_eq!((one("CreatorTool").text.as_str(), one("List").text.as_str()), ("Cam \"2\"", "a; c"));
        assert_eq!((one("Rating").text.as_str(), one("List").list), ("3", "Bag"));
        assert!(one("Deep").text.contains("y=2"));
        assert!(
            changed_xmp(Some(xmp), &[(deep.as_str(), "x")].into()).is_none(),
            "nothing is lost by accident"
        );
        assert!(changed_xmp(Some("no xml"), &[(tool.as_str(), "x")].into()).is_none());
        // Old letters, a field several times, and what is only bytes.
        let set = |record: u8, number: u8, value: &[u8]| {
            [&[0x1C, record, number, 0, value.len() as u8], value].concat()
        };
        let old = [
            set(2, 0, &[0, 2]),
            set(2, 90, b"K\xF6ln"),
            set(2, 20, b"x"),
            set(2, 20, b"y"),
            set(2, 202, &[1, 2, 3]),
        ]
        .concat();
        let new =
            changed_iptc(Some(&old), &[("iptc:2:20", "x; z"), ("iptc:2:101", "Deutschland")].into()).unwrap();
        let sets = datasets(&new).unwrap();
        let all = |id: (u8, u8)| {
            sets.iter().filter(|(known, _)| *known == id).map(|(_, v)| decoded(v)).collect::<Vec<_>>()
        };
        assert_eq!(
            (all((2, 90)), all((2, 20)), all((2, 101))),
            (vec!["Köln".into()], vec!["x".into(), "z".into()], vec!["Deutschland".into()])
        );
        assert_eq!(sets.iter().find(|(id, _)| *id == (2, 202)).unwrap().1, [1, 2, 3]);
        assert!(
            new_field("IPTC:Nonsense").is_none()
                && new_field("dc:title").is_none()
                && new_field("x:y").is_none()
        );
        assert!(new_field("xmp:1<a").is_none() && new_field("XMP PHOTOSHOP: City").is_some());
    }

    /// Two languages, as photo-describe writes them, and the names of the place.
    #[test]
    fn what_else_is_written_for_people() {
        let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/" photoshop:City="Siófok" photoshop:Country="Hungary"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">A dog</rdf:li><rdf:li xml:lang="hu">Egy kutya</rdf:li></rdf:Alt></dc:title><dc:description><rdf:Alt><rdf:li xml:lang="hu">Fut.</rdf:li></rdf:Alt></dc:description></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let dir = crate::ops::testing::Temp::new();
        let path = dir.path("two.jpg");
        image::RgbImage::new(20, 10).save(&path).unwrap();
        let plain = std::fs::read(&path).unwrap();
        assert_eq!(written(&path), Written::default());
        std::fs::write(&path, blocks::with(plain, Some(xmp.into()), None)).unwrap();
        let found = written(&path);
        assert_eq!(found.titles, [("hu".to_string(), "Egy kutya".to_string())]);
        assert_eq!((found.descriptions.len(), found.place.as_str()), (1, "Siófok, Hungary"));
        assert!(found.has_description && found.tags.is_empty());
    }
}
