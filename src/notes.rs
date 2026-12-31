// What people write about a picture (title, description, tags, stars, day, place, author) as one set of values: read from
// the file, compared, and written into it. The reading and writing itself is the shared code of ExoImageViewer.

use crate::held::Held;
use crate::{blocks, fields, sealed};
use chrono::{Local, NaiveDateTime, TimeZone};
use exoimage_core::image_io::{
    clean_tag, moved, place, read_details, read_notes, shown_tag, write_notes, NotesEdit, Place,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// None: not known, or it stays as it is. An empty text takes the field away.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// As in the file: "dog", "Places/Budapest", "AI/dog".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// "2024-07-15 14:03:22"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<String>,
    /// "46.9076, 18.0465"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copyright: Option<String>,
    /// 0 none, to 5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    /// When the file was changed, seconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<i64>,
    /// Any other fields of the camera, by the names the shared code gives them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, String>>,
}

fn other<T: Clone + PartialEq>(wanted: &Option<T>, now: &Option<T>) -> Option<T> {
    wanted.clone().filter(|_| wanted != now)
}

impl Values {
    /// (Of an encrypted one nothing as long as no password has opened it.)
    pub fn of_file(path: &Path) -> Values {
        let Some(file) = sealed::held(path) else { return Values::default() };
        // A damaged file may trip a reader up.
        let look = std::panic::AssertUnwindSafe(|| look(&file));
        let modified = std::fs::metadata(path).and_then(|meta| meta.modified()).ok().map(seconds);
        std::panic::catch_unwind(look).map(|values| Values { modified, ..values }).unwrap_or_default()
    }

    /// With those of the other fields that `wanted` changes.
    pub fn of_file_for(path: &Path, wanted: &Values) -> Values {
        let mut values = Values::of_file(path);
        if let Some(fields) = &wanted.fields {
            let known = sealed::held(path).and_then(|file| fields::read(&file)).unwrap_or_default();
            let text = |key: &String| {
                known.iter().find(|f| f.key == *key).map(|f| f.text.clone()).unwrap_or_default()
            };
            values.fields = Some(fields.keys().map(|key| (key.clone(), text(key))).collect());
        }
        values
    }

    pub fn is_empty(&self) -> bool {
        *self == Values::default()
    }

    /// Only what is wanted and not so yet.
    pub fn other_than(&self, now: &Values) -> Values {
        Values {
            title: other(&self.title, &now.title),
            description: other(&self.description, &now.description),
            tags: other(&self.tags, &now.tags),
            taken: other(&self.taken, &now.taken),
            place: other(&self.place, &now.place),
            artist: other(&self.artist, &now.artist),
            copyright: other(&self.copyright, &now.copyright),
            rating: other(&self.rating, &now.rating),
            modified: other(&self.modified, &now.modified),
            fields: other(&self.fields, &now.fields),
        }
    }

    /// Of these values the ones that `which` has, too.
    pub fn only(&self, which: &Values) -> Values {
        fn both<A: Clone, B>(value: &Option<A>, which: &Option<B>) -> Option<A> {
            value.clone().filter(|_| which.is_some())
        }
        Values {
            title: both(&self.title, &which.title),
            description: both(&self.description, &which.description),
            tags: both(&self.tags, &which.tags),
            taken: both(&self.taken, &which.taken),
            place: both(&self.place, &which.place),
            artist: both(&self.artist, &which.artist),
            copyright: both(&self.copyright, &which.copyright),
            rating: both(&self.rating, &which.rating),
            modified: both(&self.modified, &which.modified),
            fields: both(&self.fields, &which.fields),
        }
    }

    /// Writes them into the file (and beside it for KDE); the pixels stay, and the date of the file does, too. An encrypted one is encrypted
    /// again with its password.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let wanted = self
            .modified
            .and_then(|at| u64::try_from(at).ok())
            .map(|at| UNIX_EPOCH + Duration::from_secs(at));
        // (The date is that of this file, not of the one that is only for the time being.)
        let inside = Values { modified: None, ..self.clone() };
        let blocks_only = |file: &Held| -> Result<(), String> {
            let data = file.read().map_err(|error| error.to_string())?;
            file.write(&blocks::changed(&data, |file| inside.write_plain(file))?)
        };
        if sealed::is_sealed(path) {
            return sealed::edit(path, wanted, |file| match () {
                () if inside.is_empty() => Ok(()),
                () if blocks::is_heif_file(file) => blocks_only(file),
                () => inside.write_plain(file),
            });
        }
        let file = Held::disk(path);
        if !blocks::is_heif_file(&file) {
            return self.write_plain(&file);
        }
        let text = |error: std::io::Error| error.to_string();
        let before = std::fs::metadata(path).and_then(|meta| meta.modified()).map_err(text)?;
        if !inside.is_empty() {
            blocks_only(&file)?;
        }
        let beside = NotesEdit {
            description: self.description.clone(),
            tags: self.tags.clone(),
            rating: self.rating,
            ..NotesEdit::default()
        };
        if place(path) == Place::Beside && !beside.is_empty() {
            // For KDE; on a disk that has no place for it, it is in the file all the same.
            let _ = write_notes(path, &beside);
        }
        let time = wanted.unwrap_or(before);
        File::options().write(true).open(path).and_then(|file| file.set_modified(time)).map_err(text)
    }

    fn write_plain(&self, file: &Held) -> Result<(), String> {
        let mut wanted = self.clone();
        let mut left_out = false;
        let place = file.at(place);
        if place != Place::File {
            // KDE keeps only these beside a file that cannot be written.
            let beside = Values {
                description: self.description.clone(),
                tags: self.tags.clone(),
                rating: self.rating,
                modified: self.modified,
                ..Values::default()
            };
            if place == Place::Nowhere {
                return Err("nothing can be written into this kind of file".into());
            }
            left_out = beside != *self;
            wanted = beside;
        }
        let notes = NotesEdit {
            title: wanted.title.clone(),
            description: wanted.description.clone(),
            tags: wanted.tags.clone(),
            rating: wanted.rating,
            artist: wanted.artist.clone(),
            copyright: wanted.copyright.clone(),
        };
        let mut fields = wanted.fields.clone().unwrap_or_default();
        fields.extend(wanted.taken.clone().map(|text| ("taken".to_string(), text)));
        fields.extend(wanted.place.clone().map(|text| ("position".to_string(), text)));
        let time = |path| std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
        let before = file.on_disk().and_then(time);
        // (First the part that may not be understood: then nothing has happened.)
        if !fields.is_empty() {
            fields::write(file, &fields)?;
        }
        if !notes.is_empty() {
            file.at(|path| write_notes(path, &notes)).map_err(|error| error.to_string())?;
        }
        let time = wanted.modified.and_then(|at| u64::try_from(at).ok());
        let time = time.map(|at| UNIX_EPOCH + Duration::from_secs(at)).or(before);
        if let Some((path, time)) = file.on_disk().zip(time) {
            let set = File::options().write(true).open(path).and_then(|file| file.set_modified(time));
            if wanted.modified.is_some() {
                set.map_err(|error| error.to_string())?;
            }
        }
        if left_out {
            return Err(
                "only the description, the tags and the stars can be kept beside this kind of file".into()
            );
        }
        Ok(())
    }
}

fn look(file: &Held) -> Values {
    let notes = file.at(read_notes);
    let details = if blocks::is_heif_file(file) {
        blocks::look(file, |file| file.at(read_details)).flatten()
    } else {
        file.at(read_details)
    };
    let details = details.unwrap_or_default();
    let field = |key: &str| {
        details.iter().find(|field| field.key == key).map(|field| field.text.clone()).unwrap_or_default()
    };
    Values {
        title: Some(notes.title),
        description: Some(notes.description),
        tags: Some(notes.tags),
        taken: Some(day(&field("taken")).unwrap_or_default()),
        place: Some(spot(&field("position")).unwrap_or_default()),
        artist: Some(notes.artist),
        copyright: Some(notes.copyright),
        rating: Some(notes.rating),
        modified: None,
        fields: None,
    }
}

fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// "2024.07.15 14:03" -> "2024-07-15 14:03:00"; only a day: noon. None: that is no date. Empty stays empty.
pub fn day(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Some(String::new());
    }
    let numbers = typed.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty()).count();
    moved(&if numbers == 3 { format!("{typed} 12:00") } else { typed.to_string() }, 0)
}

/// "46.9076,18.0465" -> "46.9076, 18.0465". None: that is nowhere. Empty stays empty.
pub fn spot(typed: &str) -> Option<String> {
    if typed.trim().is_empty() {
        return Some(String::new());
    }
    let mut parts = typed.split([',', ';', ' ']).filter(|part| !part.is_empty());
    let (lat, lon) = (parts.next()?.parse::<f64>().ok()?, parts.next()?.parse::<f64>().ok()?);
    let good = parts.next().is_none() && lat.abs() <= 90.0 && lon.abs() <= 180.0;
    good.then(|| place_text(lat, lon))
}

pub fn place_text(lat: f64, lon: f64) -> String {
    let short = |value: f64| {
        let text = format!("{value:.6}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    format!("{}, {}", short(lat), short(lon))
}

pub fn parsed(taken: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(taken, "%Y-%m-%d %H:%M:%S").ok()
}

fn later(taken: &str, minutes: i64) -> Option<String> {
    let moved = parsed(taken)?.checked_add_signed(chrono::Duration::try_minutes(minutes)?)?;
    Some(moved.format("%Y-%m-%d %H:%M:%S").to_string())
}

/// The same moment for the file system.
fn file_time(taken: &str) -> Option<i64> {
    Local.from_local_datetime(&parsed(taken)?).earliest().map(|time| time.timestamp())
}

pub fn tags_text(tags: &[String]) -> String {
    tags.iter().map(|tag| shown_tag(tag)).collect::<Vec<_>>().join(", ")
}

fn is(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Typed tags, parted by commas, each once. What is known keeps its levels ("AI/dog" for "dog").
pub fn typed_tags(typed: &str, known: &[String]) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in typed.split([',', ';', '\n']).map(clean_tag).filter(|tag| !tag.is_empty()) {
        let tag = known.iter().find(|k| is(shown_tag(k), &tag)).cloned().unwrap_or(tag);
        if !tags.iter().any(|t| is(t, &tag)) {
            tags.push(tag);
        }
    }
    tags
}

/// The tags of two places, each once.
pub fn all_tags(first: &[String], second: &[String]) -> Vec<String> {
    let mut tags = first.to_vec();
    let leaf = |tag: &str| tag.rsplit('/').next().unwrap_or(tag).to_lowercase();
    for tag in second {
        if !tags.iter().any(|t| is(shown_tag(t), shown_tag(tag)) || leaf(t) == leaf(tag)) {
            tags.push(tag.clone());
        }
    }
    tags
}

/// One change for many pictures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForMany {
    pub add: Vec<String>,
    pub remove: Vec<String>,
    /// The day it was taken is so much later (a camera with a wrong clock).
    pub minutes: i64,
    pub place: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub rating: Option<u8>,
    /// The date of the file becomes the day the picture was taken.
    pub file_time: bool,
}

impl ForMany {
    pub fn is_empty(&self) -> bool {
        *self == ForMany::default()
    }

    /// What it means for a picture that is so now.
    pub fn of(&self, now: &Values) -> Values {
        let tags =
            now.tags.as_ref().filter(|_| !self.add.is_empty() || !self.remove.is_empty()).map(|tags| {
                let gone = |tag: &String| {
                    self.remove
                        .iter()
                        .any(|r| is(r, shown_tag(tag)) || tag.rsplit('/').next().is_some_and(|l| is(l, r)))
                };
                let left: Vec<String> = tags.iter().filter(|tag| !gone(tag)).cloned().collect();
                all_tags(&left, &self.add)
            });
        let old = now.taken.as_deref().unwrap_or("");
        let taken = Some(self.minutes).filter(|m| *m != 0).and_then(|minutes| later(old, minutes));
        Values {
            tags,
            modified: self.file_time.then(|| file_time(taken.as_deref().unwrap_or(old))).flatten(),
            taken,
            place: self.place.clone(),
            artist: self.artist.clone(),
            copyright: self.copyright.clone(),
            rating: self.rating,
            ..Values::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn typed_texts() {
        assert_eq!(day("2024.07.15 14:03").as_deref(), Some("2024-07-15 14:03:00"));
        assert_eq!(day(" 2024-07-15 ").as_deref(), Some("2024-07-15 12:00:00"));
        assert_eq!((day(""), day("tegnap"), day("2024-13-01")), (Some(String::new()), None, None));
        assert_eq!(spot("46.90760,18.0465").as_deref(), Some("46.9076, 18.0465"));
        assert_eq!((spot(""), spot("146, 18"), spot("Siófok")), (Some(String::new()), None, None));
        let known = ["AI/kutya".to_string(), "Helyek/Siófok".into()];
        assert_eq!(tags_text(&known), "kutya, Helyek/Siófok");
        assert_eq!(
            typed_tags("Kutya, , nyár,nyár, helyek/siófok", &known),
            ["AI/kutya", "nyár", "Helyek/Siófok"]
        );
    }

    #[test]
    fn one_change_for_many() {
        let now = Values {
            tags: Some(["AI/kutya".to_string(), "Helyek/Siófok".into(), "nyár".into()].to_vec()),
            taken: Some("2024-12-31 23:30:00".into()),
            ..Values::default()
        };
        let change = ForMany {
            add: vec!["tél".into(), "Kutya".into()],
            remove: vec!["siófok".into(), "Nyár".into()],
            minutes: 90,
            file_time: true,
            ..ForMany::default()
        };
        let new = change.of(&now);
        assert_eq!(new.tags.unwrap(), ["AI/kutya", "tél"]);
        assert_eq!(new.taken.as_deref(), Some("2025-01-01 01:00:00"));
        assert_eq!(new.modified, file_time("2025-01-01 01:00:00"));
        assert!(new.modified.is_some());
        // Without a day there is nothing to move.
        let nothing = ForMany { minutes: 5, file_time: true, ..ForMany::default() };
        assert!(nothing.of(&Values { taken: Some(String::new()), ..Values::default() }).is_empty());
    }

    #[test]
    fn a_heic_file_like_every_other() {
        let dir = Temp::new();
        let path = dir.file("a.heic", &crate::blocks::tests::heic(96, 64));
        let time = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        let old = Values::of_file(&path);
        assert!(old.taken.as_deref().is_some_and(|taken| !taken.is_empty()), "{old:?}");
        let city = fields::new_field("photoshop:City").unwrap().key;
        let wanted = Values {
            title: Some("Kikötő".into()),
            tags: Some(vec!["hajó".into()]),
            taken: Some("2020-02-03 04:05:06".into()),
            place: Some("46.9076, 18.0465".into()),
            rating: Some(3),
            fields: Some([(city, "Siófok".to_string())].into()),
            ..Values::default()
        };
        let before = Values::of_file_for(&path, &wanted);
        wanted.write(&path).unwrap();
        let new = Values::of_file_for(&path, &wanted);
        assert!(wanted.other_than(&new).is_empty(), "{new:?}");
        assert_eq!(new.modified, Some(1_600_000_000));
        before.only(&wanted).write(&path).unwrap();
        assert!(before.other_than(&Values::of_file_for(&path, &wanted)).is_empty());
    }

    #[test]
    fn into_the_file_and_back() {
        let dir = Temp::new();
        let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
        let path = dir.file("a.jpg", &photo);
        let time = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        let old = Values::of_file(&path);
        let wanted = Values {
            title: Some("Kikötő".into()),
            tags: Some(vec!["hajó".into()]),
            taken: Some("2020-02-03 04:05:06".into()),
            place: Some("46.9076, 18.0465".into()),
            rating: Some(3),
            ..Values::default()
        };
        wanted.write(&path).unwrap();
        let new = Values::of_file(&path);
        assert!(wanted.other_than(&new).is_empty(), "{new:?}");
        assert_eq!(new.modified, Some(1_600_000_000), "the picture is the same, its date stays");
        old.only(&wanted).write(&path).unwrap();
        assert!(old.other_than(&Values::of_file(&path)).is_empty());
        assert!(Values { taken: Some("nonsense".into()), title: Some("x".into()), ..Values::default() }
            .write(&path)
            .is_err());
        assert_eq!(Values::of_file(&path).title, old.title, "nothing at all was written");
    }
}
