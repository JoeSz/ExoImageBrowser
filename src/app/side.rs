// What the sidebar says about the current picture (ui/side.slint): the lines of its cards, all of it as a text, and the small map.

use super::work::News;
use super::{model, App, FileRow, Tr};
use crate::fields::Written;
use crate::index::details::InFile;
use crate::plugins::{self, MAP};
use image::{DynamicImage, RgbaImage};
use slint::{ComponentHandle, Model, SharedString};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// How many columns the histogram has.
const COLUMNS: usize = 64;
/// The small map, twice as fine as it is shown.
const MAP_SIZE: (u32, u32) = (640, 366);
const MAP_ZOOM: f64 = 15.0;
/// Squares that are still missing are asked for so often.
const ASKED: usize = 20;

/// How bright the picture is: from dark to light, the highest column is 1. Empty: there is no picture.
pub fn histogram(picture: &RgbaImage) -> Vec<f32> {
    let mut counts = [0u32; COLUMNS];
    for pixel in picture.pixels().filter(|pixel| pixel.0[3] > 0) {
        let [r, g, b, _] = pixel.0.map(f32::from);
        // (Rec. 709, as in the viewer.)
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        counts[((light / 256.0 * COLUMNS as f32) as usize).min(COLUMNS - 1)] += 1;
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    if most == 0 {
        return vec![];
    }
    counts.iter().map(|count| *count as f32 / most as f32).collect()
}

/// "46.90750° N"
fn degrees(value: f64, sides: [&str; 2]) -> String {
    format!("{:.5}° {}", value.abs(), sides[usize::from(value < 0.0)])
}

/// Latitude, longitude, height: those that are there.
fn place(file: &InFile) -> Vec<(&'static str, String)> {
    let Some((lat, lon)) = file.place else { return vec![] };
    let mut lines = vec![("latitude", degrees(lat, ["N", "S"])), ("longitude", degrees(lon, ["E", "W"]))];
    lines.extend(file.height.map(|height| ("altitude", format!("{height:.0} m"))));
    lines
}

/// The lines for the card of the place, and for a map.
pub fn gps(file: &InFile) -> (String, String) {
    let lines: Vec<String> = place(file).into_iter().map(|(_, text)| text).collect();
    let position = file.place.map(|(lat, lon)| format!("{lat:.6},{lon:.6}")).unwrap_or_default();
    (lines.join("\n"), position)
}

/// The camera without its maker twice, the lens, and "f/2.8", "1/250 s", "ISO 200", "35 mm".
pub fn camera(written: &Written) -> (String, String, Vec<String>) {
    let get = |key: &str| {
        written.camera.iter().find(|(name, _)| name == key).map(|(_, text)| text.clone()).unwrap_or_default()
    };
    let (make, model) = (get("make"), get("model"));
    let name = if model.to_lowercase().starts_with(&make.to_lowercase()) {
        model
    } else {
        format!("{make} {model}").trim().to_string()
    };
    let iso = Some(get("iso")).filter(|iso| !iso.is_empty()).map(|iso| format!("ISO {iso}"));
    let chips = [get("aperture"), get("exposure-time"), iso.unwrap_or_default(), get("focal-length")];
    (name, get("lens"), chips.into_iter().filter(|chip| !chip.is_empty()).collect())
}

impl App {
    /// All that stands in the file, in the groups of the viewer. (Its name, size and day are known to the window.)
    pub(super) fn details_rows(&self, file: &InFile, more: &Written) -> Vec<FileRow> {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let row = |name: SharedString, value: SharedString| FileRow { name, value };
        let known = |key: &str, value: &str| {
            let value = match (key, value) {
                ("flash", "yes") => tr.invoke_file_word(12),
                ("flash", _) => tr.invoke_file_word(13),
                _ => value.into(),
            };
            row(tr.invoke_exif_name(key.into()), value)
        };
        let some = |keys: &[&str]| -> Vec<FileRow> {
            let there = more.camera.iter().filter(|(key, _)| keys.contains(&key.as_str()));
            there.map(|(key, value)| known(key, value)).collect()
        };
        let mut rows = vec![];
        if !more.colours.is_empty() {
            rows.push(known("colours", &more.colours));
        }
        let mut texts = self.in_file_rows(file, more);
        texts.extend(some(&["software"]));
        let exposure = [
            "taken",
            "exposure-time",
            "aperture",
            "iso",
            "focal-length",
            "focal-length-35",
            "flash",
            "turned",
        ];
        let groups = [
            (0, some(&["make", "model", "lens"])),
            (1, some(&exposure)),
            (2, texts),
            (3, place(file).iter().map(|(key, text)| known(key, text.trim_end_matches(" m"))).collect()),
        ];
        for (which, group) in groups.into_iter().filter(|(_, group)| !group.is_empty()) {
            rows.push(row(tr.invoke_file_group(which), "".into()));
            rows.extend(group);
        }
        rows
    }

    /// What people have written into the file, line by line: only what there is.
    fn in_file_rows(&self, file: &InFile, more: &Written) -> Vec<FileRow> {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let mut rows: Vec<FileRow> = Vec::new();
        let mut add = |name: String, value: &str| {
            if !value.trim().is_empty() {
                rows.push(FileRow { name: name.into(), value: value.trim().into() });
            }
        };
        let word = |which: i32| tr.invoke_file_word(which).to_string();
        for (which, text, others) in
            [(0, &file.title, &more.titles), (1, &file.description, &more.descriptions)]
        {
            add(word(which), text);
            for (language, other) in others.iter().filter(|(_, other)| other != text) {
                add(format!("{} ({language})", word(which)), other);
            }
        }
        add(word(2), &file.comment);
        let mut tags: Vec<&str> =
            file.tags.iter().map(|tag| tag.strip_prefix("AI/").unwrap_or(tag)).collect();
        tags.dedup();
        add(word(3), &tags.join(", "));
        add(word(14), &more.kde_tags);
        add(word(15), &more.kde_comment);
        add("Video".into(), &file.video);
        add(word(4), &more.place);
        add(word(9), &file.artist);
        add(word(10), &file.copyright);
        rows
    }

    /// "Copy all": every line of the sidebar as text.
    pub(super) fn copy_info(&self) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        let (facts, about) = (ui.get_facts(), ui.get_about());
        let mut lines = vec![tr.invoke_file_group(4).to_string()];
        let file = [
            (0, &facts.name),
            (1, &facts.folder),
            (2, &facts.size),
            (3, &facts.date),
            (4, &facts.kind),
            (5, &facts.pixels),
        ];
        let file = file.into_iter().filter(|(_, value)| !value.is_empty());
        lines.extend(file.map(|(which, value)| format!("{}: {value}", tr.invoke_fact_name(which))));
        for row in about.details.iter().chain(about.more.iter()) {
            lines.push(match row.value.as_str() {
                "" => format!("\n{}", row.name),
                value => format!("{}: {value}", row.name),
            });
        }
        self.copy_text(&lines.join("\n"));
    }

    pub(super) fn copy_text(&self, text: &str) {
        if self.clipboard(|clipboard| clipboard.set_text(text.to_string())).is_some() {
            self.toast(self.ui().global::<Tr>().invoke_text_copied(), false);
        }
    }

    pub(super) fn histogram_ready(&self, path: PathBuf, columns: Vec<f32>) {
        if self.st.borrow().about.as_ref() == Some(&path) {
            self.ui().set_histogram(model(columns));
        }
    }

    /// The place of the picture on a small map. Only a click brings it: the server of OpenStreetMap sees which place that is.
    pub(super) fn load_side_map(&self) {
        let ui = self.ui();
        let position = ui.get_about().position;
        let parts: Vec<f64> = position.split(',').filter_map(|part| part.parse().ok()).collect();
        let (&[lat, lon], Some(path)) = (&parts[..], self.st.borrow().about.clone()) else { return };
        if ui.get_side_map_state() == 1 {
            return;
        }
        ui.set_side_map_state(1);
        let set = vec![
            ("lon", lon.to_string()),
            ("lat", lat.to_string()),
            ("zoom", MAP_ZOOM.to_string()),
            ("width", MAP_SIZE.0.to_string()),
            ("height", MAP_SIZE.1.to_string()),
            ("tiles", self.st.borrow().settings.map_tiles.clone()),
            ("store", self.data.join("map").to_string_lossy().into_owned()),
            ("load", "yes".to_string()),
        ];
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let mut map: Option<DynamicImage> = None;
            for _ in 0..ASKED {
                let said = Arc::new(Mutex::new((0, false)));
                let heard = said.clone();
                let other = move |message: &serde_json::Value| {
                    let Ok(mut said) = heard.lock() else { return };
                    match message["type"].as_str() {
                        Some("missing") => said.0 = message["count"].as_u64().unwrap_or(0),
                        Some("trouble") => said.1 = true,
                        _ => {}
                    }
                };
                let picture =
                    plugins::picture(MAP, "draw", set.clone(), Arc::default(), Some(Box::new(other)));
                let (missing, trouble) = said.lock().map(|said| *said).unwrap_or((1, true));
                let Ok(picture) = picture else { break };
                if trouble {
                    break;
                }
                if missing == 0 {
                    map = Some(picture);
                    break;
                }
            }
            tell.tell(News::SideMap(path, map.map(|map| map.into_rgba8())));
        });
    }

    pub(super) fn side_map_ready(&self, path: PathBuf, map: Option<RgbaImage>) {
        if self.st.borrow().about.as_ref() != Some(&path) {
            return;
        }
        let ui = self.ui();
        ui.set_side_map_state(if map.is_some() { 2 } else { 3 });
        ui.set_side_map(map.as_ref().map(super::grid::image_of).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_the_cards() {
        let row = |key: &str, text: &str| (key.to_string(), text.to_string());
        let mut written = Written {
            camera: vec![
                row("make", "Canon"),
                row("model", "Canon EOS R6"),
                row("aperture", "f/2.8"),
                row("iso", "200"),
            ],
            ..Written::default()
        };
        assert_eq!(
            camera(&written),
            ("Canon EOS R6".into(), String::new(), vec!["f/2.8".into(), "ISO 200".into()])
        );
        written.camera[1].1 = "R6".into();
        assert_eq!(camera(&written).0, "Canon R6");
        assert_eq!(camera(&Written::default()).0, "");
        let file = InFile { place: Some((-46.9075, 18.0)), height: Some(112.4), ..InFile::default() };
        assert_eq!(gps(&file), ("46.90750° S\n18.00000° E\n112 m".into(), "-46.907500,18.000000".into()));
        assert_eq!(gps(&InFile::default()), Default::default());
    }

    #[test]
    fn dark_and_light() {
        let mut picture = RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 0, 255]));
        (0..5).for_each(|x| picture.put_pixel(x, 0, image::Rgba([255; 4])));
        let columns = histogram(&picture);
        assert_eq!((columns.len(), columns[0]), (COLUMNS, 1.0));
        assert!(columns[COLUMNS - 1] > 0.0 && columns[1..COLUMNS - 1].iter().all(|column| *column == 0.0));
        assert!(histogram(&RgbaImage::new(3, 3)).is_empty());
    }
}
