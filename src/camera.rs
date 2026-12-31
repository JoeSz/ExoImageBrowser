// What a camera (or a program) has written into the EXIF part of a picture, for the sidebar: the usual fields one by one, as in
// ExoImageViewer, and all others that say something to people.

use exif::{Context, Exif, Field, In, Tag, Value};

/// The usual ones in their order, with the names that the window knows (`Tr.exif-name`).
const USUAL: [(&str, Tag); 10] = [
    ("taken", Tag::DateTimeOriginal),
    ("make", Tag::Make),
    ("model", Tag::Model),
    ("lens", Tag::LensModel),
    ("exposure-time", Tag::ExposureTime),
    ("aperture", Tag::FNumber),
    ("iso", Tag::PhotographicSensitivity),
    ("focal-length", Tag::FocalLength),
    ("focal-length-35", Tag::FocalLengthIn35mmFilm),
    ("software", Tag::Software),
];
/// Shown in another way or in another place, or nothing for people.
const ELSEWHERE: [Tag; 14] = [
    Tag::Flash,
    Tag::Orientation,
    Tag::ImageDescription,
    Tag::UserComment,
    Tag::Artist,
    Tag::Copyright,
    Tag::GPSLatitude,
    Tag::GPSLatitudeRef,
    Tag::GPSLongitude,
    Tag::GPSLongitudeRef,
    Tag::GPSAltitude,
    Tag::GPSAltitudeRef,
    Tag::MakerNote,
    Tag::GPSVersionID,
];
/// Longer ones are cut: nobody reads them in a sidebar.
const LONGEST: usize = 160;

/// Name and text.
pub type Rows = Vec<(String, String)>;

/// "1/250 s", "f/2.8", "Canon EOS R5"; empty: it says nothing.
fn text(exif: &Exif, field: &Field) -> String {
    let empty = match &field.value {
        Value::Rational(parts) => parts.iter().all(|part| part.num == 0 || part.denom == 0),
        Value::SRational(parts) => parts.iter().all(|part| part.denom == 0),
        Value::Undefined(bytes, _) => bytes.len() > 16,
        Value::Byte(bytes) => bytes.len() > 16,
        _ => false,
    };
    if empty {
        return String::new();
    }
    let text = match &field.value {
        Value::Ascii(parts) => {
            let parts: Vec<_> = parts.iter().map(|part| String::from_utf8_lossy(part)).collect();
            parts.join(" ")
        }
        _ => field.display_value().with_unit(exif).to_string(),
    };
    let text: String = text.trim_matches(|c: char| c.is_whitespace() || c == '\0' || c == '"').into();
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// The usual fields that are there; for the flash "yes" or "no", for the way up the degrees.
pub fn usual(exif: &Exif) -> Rows {
    let mut rows = Rows::new();
    for (name, tag) in USUAL {
        let Some(field) = exif.get_field(tag, In::PRIMARY) else { continue };
        let mut text = text(exif, field);
        if name == "taken" {
            // "2024:07:15 14:03:22"; a clock that was never set says zeros.
            text = if text.starts_with("0000") { String::new() } else { text.replacen(':', "-", 2) };
        }
        // (Some cameras write a zero for what they do not know.)
        if !text.is_empty() && !matches!(field.value.get_uint(0), Some(0)) {
            rows.push((name.into(), text));
        }
    }
    let number = |tag: Tag| exif.get_field(tag, In::PRIMARY)?.value.get_uint(0);
    // (Bit 5: the camera has none.)
    if let Some(bits) = number(Tag::Flash).filter(|bits| bits & 0x20 == 0) {
        rows.push(("flash".into(), if bits & 1 == 1 { "yes" } else { "no" }.into()));
    }
    let turned = match number(Tag::Orientation) {
        Some(3 | 4) => 180,
        Some(5 | 6) => 90,
        Some(7 | 8) => 270,
        _ => 0,
    };
    if turned > 0 {
        rows.push(("turned".into(), format!("{turned}°")));
    }
    rows
}

/// All others, with the English names that the standard gives them.
pub fn others(exif: &Exif) -> Rows {
    let known = |tag: Tag| ELSEWHERE.contains(&tag) || USUAL.iter().any(|(_, usual)| *usual == tag);
    let fields = exif.fields().filter(|field| field.ifd_num == In::PRIMARY && !known(field.tag));
    let mut rows = Rows::new();
    for field in fields.filter(|field| field.tag.context() != Context::Interop) {
        // (Those without a name are the private ones of a maker.)
        let Some(name) = field.tag.description() else { continue };
        let text = text(exif, field);
        if !text.is_empty() && !rows.iter().any(|(there, _)| there == name) {
            rows.push((name.to_string(), text));
        }
    }
    rows.sort();
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_camera_writes() {
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 6);
        let exif = exif::Reader::new().read_from_container(&mut std::io::Cursor::new(photo)).unwrap();
        let (usual, others) = (usual(&exif), others(&exif));
        let get = |name: &str| usual.iter().find(|(there, _)| there == name).map(|(_, text)| text.as_str());
        assert_eq!(get("turned"), Some("90°"));
        assert!(
            get("model").is_some() && get("taken").is_some_and(|day| day.as_bytes()[4] == b'-'),
            "{usual:?}"
        );
        assert!(usual.iter().chain(&others).all(|(name, text)| !name.is_empty() && !text.is_empty()));
        // Nothing twice.
        assert!(others
            .iter()
            .all(|(name, _)| !name.contains("Orientation") && !name.contains("Exposure time")));
    }
}
