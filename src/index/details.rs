// What is known about a picture from its own file: the day, the camera, the place, and what was written about it.

use exif::{In, Tag, Value};
use exoimage_core::image_io::{read_exif, read_notes, Notes};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    pub size: Option<(u32, u32)>,
    /// "2024:07:15 14:03:22", as cameras and photo-describe write it.
    pub taken: Option<String>,
    pub camera: Option<String>,
    /// Latitude and longitude; south and west are negative.
    pub gps: Option<(f64, f64)>,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub rating: u8,
    /// How long a video is.
    pub seconds: Option<f64>,
    pub in_file: InFile,
}

/// What really stands in the file, for the sidebar. (What is above may come from the database of photo-describe.)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InFile {
    pub title: String,
    pub description: String,
    pub comment: String,
    pub tags: Vec<String>,
    /// "46.90760, 18.04650 · 112 m"
    pub position: String,
    pub lens: String,
    /// "1/250 s · f/2.8 · ISO 200 · 35 mm"
    pub exposure: String,
    /// Whether it fired.
    pub flash: Option<bool>,
    /// The picture is shown turned by so many degrees.
    pub turned: i32,
    pub artist: String,
    pub copyright: String,
    pub software: String,
    /// "29.97 fps · H.264"
    pub video: String,
    /// Latitude and longitude, for a map.
    pub place: Option<(f64, f64)>,
}

impl InFile {
    fn of(notes: &Notes) -> InFile {
        InFile {
            title: notes.title.clone(),
            description: notes.description.clone(),
            comment: notes.comment.clone(),
            tags: notes.tags.clone(),
            artist: notes.artist.clone(),
            copyright: notes.copyright.clone(),
            ..InFile::default()
        }
    }
}

/// Also of an encrypted picture that a password has opened. (Not for anything that is written to the disk: that is what `read` is for.)
pub fn of(path: &Path) -> Details {
    if crate::sealed::is_sealed(path) {
        return crate::sealed::details(path);
    }
    read(path)
}

/// Nothing of an encrypted picture: this goes into the index.
pub fn read(path: &Path) -> Details {
    // A damaged file may trip a reader up.
    std::panic::catch_unwind(|| look(path)).unwrap_or_default()
}

fn look(path: &Path) -> Details {
    if crate::decode::is_video(path) {
        let video = crate::video::all_facts(path).unwrap_or_default();
        // (Tags and stars of KDE lie beside the file.)
        let notes = read_notes(path);
        return Details {
            size: video.size,
            taken: video.taken,
            camera: video.camera,
            gps: video.gps,
            seconds: video.seconds,
            in_file: InFile {
                video: [
                    video.rate.map(|rate| format!("{} fps", (rate * 100.0).round() / 100.0)),
                    Some(video.codec),
                ]
                .into_iter()
                .flatten()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
                place: video.gps,
                position: video.gps.map(|(lat, lon)| format!("{lat:.5}, {lon:.5}")).unwrap_or_default(),
                ..InFile::of(&notes)
            },
            title: notes.title,
            description: notes.description,
            tags: notes.tags,
            rating: notes.rating,
        };
    }
    if !crate::decode::is_picture(path) {
        return Details::default();
    }
    put_together(crate::decode::size(path), read_notes(path), read_exif(path).as_ref())
}

/// Of a picture: its size, what is written in it, and the data of the camera.
pub fn put_together(size: Option<(u32, u32)>, notes: Notes, exif: Option<&exif::Exif>) -> Details {
    let mut details = Details {
        size,
        in_file: InFile::of(&notes),
        title: notes.title,
        description: if notes.description.is_empty() { notes.comment } else { notes.description },
        tags: notes.tags,
        rating: notes.rating,
        ..Details::default()
    };
    let Some(exif) = exif else { return details };
    let text = |tag: Tag| match &exif.get_field(tag, In::PRIMARY)?.value {
        Value::Ascii(parts) => {
            let text = parts.iter().map(|part| String::from_utf8_lossy(part)).collect::<Vec<_>>().join(" ");
            Some(text.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string())
                .filter(|t| !t.is_empty())
        }
        _ => None,
    };
    let date = |tag| text(tag).filter(|text| is_date(text));
    details.taken = date(Tag::DateTimeOriginal).or_else(|| date(Tag::DateTimeDigitized));
    details.camera = match (text(Tag::Make), text(Tag::Model)) {
        // "Canon" + "Canon EOS R5"
        (Some(make), Some(model)) if !model.to_lowercase().starts_with(&make.to_lowercase()) => {
            Some(format!("{make} {model}"))
        }
        (make, model) => model.or(make),
    };
    let degrees = |tag, side, negative: &str| {
        let Value::Rational(parts) = &exif.get_field(tag, In::PRIMARY)?.value else { return None };
        let part = |i: usize| parts.get(i).map(exif::Rational::to_f64);
        let value = part(0)? + part(1)? / 60.0 + part(2)? / 3600.0;
        Some(if text(side).as_deref() == Some(negative) { -value } else { value }).filter(|v| v.is_finite())
    };
    let gps = degrees(Tag::GPSLatitude, Tag::GPSLatitudeRef, "S").zip(degrees(
        Tag::GPSLongitude,
        Tag::GPSLongitudeRef,
        "W",
    ));
    // (0, 0 is what cameras write that do not know where they are.)
    details.gps =
        gps.filter(|(lat, lon)| lat.abs() <= 90.0 && lon.abs() <= 180.0 && (*lat, *lon) != (0.0, 0.0));
    let number = |tag: Tag| exif.get_field(tag, In::PRIMARY)?.value.get_uint(0);
    // As a person writes it: "1/250 s", "f/2.8", "35 mm".
    let shown = |tag: Tag, before: &str| {
        let field = exif.get_field(tag, In::PRIMARY)?;
        let zero = match &field.value {
            Value::Rational(parts) => parts.first().is_none_or(|part| part.num == 0 || part.denom == 0),
            value => value.get_uint(0) == Some(0),
        };
        (!zero).then(|| format!("{before}{}", field.display_value().with_unit(exif)))
    };
    let exposure = [
        shown(Tag::ExposureTime, ""),
        shown(Tag::FNumber, ""),
        shown(Tag::PhotographicSensitivity, "ISO "),
        shown(Tag::FocalLength, ""),
        shown(Tag::FocalLengthIn35mmFilm, "35 mm: "),
    ];
    let height = exif.get_field(Tag::GPSAltitude, In::PRIMARY).and_then(|field| match &field.value {
        Value::Rational(parts) => {
            parts.first().map(exif::Rational::to_f64).filter(|height| height.is_finite())
        }
        _ => None,
    });
    let below = exif.get_field(Tag::GPSAltitudeRef, In::PRIMARY).is_some_and(|field| match &field.value {
        Value::Byte(parts) => parts.first() == Some(&1),
        _ => false,
    });
    let file = &mut details.in_file;
    if let Some((lat, lon)) = details.gps {
        let height = height.map(|height| format!(" · {:.0} m", if below { -height } else { height }));
        file.place = Some((lat, lon));
        file.position = format!("{lat:.5}, {lon:.5}{}", height.unwrap_or_default());
    }
    file.lens = text(Tag::LensModel).unwrap_or_default();
    file.exposure = exposure.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    // (Bit 5: the camera has none.)
    file.flash = number(Tag::Flash).filter(|bits| bits & 0x20 == 0).map(|bits| bits & 1 == 1);
    file.turned = match number(Tag::Orientation) {
        Some(3 | 4) => 180,
        Some(5 | 6) => 90,
        Some(7 | 8) => 270,
        _ => 0,
    };
    file.software = text(Tag::Software).unwrap_or_default();
    details
}

/// "2024:07:15 14:03:22"; cameras without a set clock write zeros or spaces.
fn is_date(text: &str) -> bool {
    text.len() >= 10
        && !text.starts_with("0000")
        && text.is_char_boundary(4)
        && text[..4].bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn a_photo_of_a_camera() {
        use exoimage_core::image_io::{write_notes, NotesEdit};
        let dir = Temp::new();
        let path = dir.path("a.jpg");
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        std::fs::write(&path, photo).unwrap();
        let edit = NotesEdit {
            title: Some("Kikötő".into()),
            tags: Some(vec!["AI/kutya".into(), "Helyek/Siófok".into()]),
            rating: Some(4),
            ..Default::default()
        };
        write_notes(&path, &edit).unwrap();
        let found = read(&path);
        assert_eq!((found.title.as_str(), found.rating), ("Kikötő", 4));
        assert_eq!(found.tags, ["AI/kutya", "Helyek/Siófok"]);
        assert!(found.size.is_some() && found.taken.is_some_and(|t| is_date(&t)) && found.camera.is_some());
        let file = found.in_file;
        assert_eq!((file.title.as_str(), file.tags.len()), ("Kikötő", 2));
        assert!(!file.exposure.contains("  ") && !file.exposure.ends_with(" · "), "{}", file.exposure);
        // Damaged, empty, no picture: nothing is known, nothing breaks.
        assert_eq!(read(&dir.file("b.jpg", b"\xff\xd8 no picture")), Details::default());
        assert_eq!(read(&dir.file("c.txt", b"text")), Details::default());
        assert!(!is_date("0000:00:00 00:00:00") && !is_date("    :  :  ") && is_date("2024:07:15 14:03:22"));
    }
}
