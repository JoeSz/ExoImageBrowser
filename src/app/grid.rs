// The pictures of the folder that is shown: their order, their places and what is selected. Gives the window only what
// is on the screen.

use super::Tile;
use crate::decode;
use crate::dirs::{self, Entry, Sort};
use crate::index::Like;
use crate::layout::{arrange, Arranged, Shape, View};
use crate::pick::Pick;
use crate::sealed;
use crate::texts;
use crate::thumbs::{side_for, Loader, Thumb};
use slint::{Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::rc::Rc;
use std::time::SystemTime;

const GAP: f32 = 7.0;
/// Height of a name below a picture; on a card there is more room around it. Every further line (pixels, folder) takes the same.
const NAME: f32 = 22.0;
const CARD_NAME: f32 = 26.0;
pub const LINE: f32 = 16.0;
/// Until the real one is known.
const RATIO: f32 = 1.5;

pub type Pixels = Option<(u32, u32)>;

pub struct Grid {
    pub files: Vec<Entry>,
    /// When pictures that are alike are shown: which belongs to which. The files stay in the order they came in then.
    pub alike: HashMap<PathBuf, Like>,
    pub pick: Pick,
    pixels: Vec<Pixels>,
    arranged: Arranged,
    pub shape: Shape,
    scale: f32,
    /// How much larger than usual the letters are.
    pub larger: f32,
    /// What is wanted below the pictures: their names, and on cards their pixels.
    pub names: bool,
    pub dims: bool,
    pub comma: bool,
    /// Which picture a tile of the window shows now.
    slots: Vec<usize>,
    pub tiles: Rc<VecModel<Tile>>,
    /// Ready for the window, with the size they were made in.
    pictures: HashMap<usize, (Image, u32)>,
    seen: Range<usize>,
}

pub fn view_of(number: i32) -> View {
    match number {
        0 => View::Rows,
        2 => View::List,
        3 => View::Columns,
        _ => View::Grid,
    }
}

/// The middle goes, the beginning and the ending stay: "Holida…123.jpg".
fn shortened(name: &str, most: usize) -> String {
    let count = name.chars().count();
    if count <= most.max(8) {
        return name.to_string();
    }
    let half = (most.max(8) - 1) / 2;
    let end: String = name.chars().skip(count - half).collect();
    name.chars().take(half).chain(['…']).collect::<String>() + &end
}

/// The end of a folder, as much as there is room for: "…/Holidays/Siófok". The last one is always there.
fn end_of(folder: &Path, most: usize) -> String {
    let all = folder.to_string_lossy();
    if all.chars().count() <= most {
        return all.into_owned();
    }
    let mut end = String::new();
    for name in folder.iter().rev().map(|name| name.to_string_lossy()) {
        let longer = if end.is_empty() { name.to_string() } else { format!("{name}{MAIN_SEPARATOR}{end}") };
        if !end.is_empty() && longer.chars().count() + 2 > most {
            break;
        }
        end = longer;
    }
    format!("…{MAIN_SEPARATOR}{}", shortened(&end, most.saturating_sub(2)))
}

/// "JPG", or "JPG + NEF" when the two are one.
pub fn kind(file: &Entry) -> String {
    let raw = file.raw.as_ref().map(|(raw, _)| format!(" + {}", texts::kind(raw)));
    texts::kind(&file.path) + &raw.unwrap_or_default()
}

pub fn image_of(picture: &image::RgbaImage) -> Image {
    let pixels =
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(picture, picture.width(), picture.height());
    Image::from_rgba8(pixels)
}

impl Grid {
    pub fn new(comma: bool) -> Grid {
        let shape = Shape { view: View::Rows, width: 800.0, size: 170.0, gap: GAP, label: 0.0 };
        Grid {
            files: vec![],
            alike: HashMap::new(),
            pick: Pick::default(),
            pixels: vec![],
            arranged: Arranged::default(),
            shape,
            scale: 1.0,
            larger: 1.0,
            names: true,
            dims: true,
            comma,
            slots: vec![],
            tiles: Rc::default(),
            pictures: HashMap::new(),
            seen: 0..0,
        }
    }

    pub fn arranged(&self) -> &Arranged {
        &self.arranged
    }

    /// The size the small pictures are made in now.
    pub fn side(&self) -> u32 {
        // (Rows and squares need the shorter side.)
        side_for(self.shape.size * 1.5 * self.scale)
    }

    pub fn set_shape(&mut self, shape: Shape, scale: f32) {
        self.shape = Shape { gap: GAP, ..shape };
        self.scale = scale;
        self.arrange();
    }

    /// How much room the lines below a picture need now.
    fn label(&self) -> f32 {
        let alike = !self.alike.is_empty();
        let lines = |some: &[bool]| some.iter().filter(|one| **one).count() as f32 * LINE;
        self.larger
            * match self.shape.view {
                _ if !self.names => 0.0,
                View::List => 0.0,
                // (What the note of one that is like others says stays without the pixels, too.)
                View::Grid => CARD_NAME + lines(&[self.dims || alike, alike]),
                View::Rows | View::Columns => NAME + lines(&[alike]),
            }
    }

    fn arrange(&mut self) {
        self.shape.label = self.label();
        let ratio = |p: &Pixels| p.map_or(RATIO, |(w, h)| w as f32 / h.max(1) as f32);
        let ratios: Vec<f32> = self.pixels.iter().map(ratio).collect();
        let group = |i: usize| self.alike.get(&self.files.get(i)?.path).map(|like| like.group);
        let groups: Vec<usize> = if self.alike.is_empty() {
            vec![]
        } else {
            (0..self.files.len()).filter(|i| *i == 0 || group(*i) != group(i - 1)).collect()
        };
        self.arranged = arrange(self.shape, &ratios, &groups);
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.alike.clear();
        self.pixels.clear();
        self.pictures.clear();
        self.pick = Pick::default();
        self.arrange();
    }

    /// The files of the folder, read again or for the first time. What is known and selected stays.
    pub fn set_files(
        &mut self,
        mut files: Vec<Entry>,
        pixels: &HashMap<PathBuf, Pixels>,
        by: Sort,
        reversed: bool,
    ) {
        if self.alike.is_empty() {
            dirs::sort(&mut files, by, reversed);
        }
        let places: HashMap<&PathBuf, usize> = files.iter().enumerate().map(|(i, f)| (&f.path, i)).collect();
        let new_place: Vec<Option<usize>> = self.files.iter().map(|f| places.get(&f.path).copied()).collect();
        let old_len = self.files.len();
        let gone: BTreeSet<usize> = (0..old_len).filter(|i| new_place[*i].is_none()).collect();
        self.pick.remove(&gone, old_len);
        let left: Vec<usize> = new_place.iter().copied().flatten().collect();
        self.pick.renumber(|i| left[i]);

        let mut known = vec![None; files.len()];
        let mut pictures = HashMap::new();
        for (old, new) in new_place.iter().enumerate() {
            let Some(new) = *new else { continue };
            // (A file that was changed since gets everything anew.)
            if self.files[old].modified == files[new].modified {
                known[new] = self.pixels[old];
                pictures.extend(self.pictures.remove(&old).map(|p| (new, p)));
            }
        }
        for (i, file) in files.iter().enumerate() {
            if let Some(found) = pixels.get(&file.path) {
                known[i] = *found;
            }
        }
        (self.files, self.pixels, self.pictures) = (files, known, pictures);
        self.arrange();
    }

    pub fn sort(&mut self, by: Sort, reversed: bool) {
        let files = self.files.clone();
        self.set_files(files, &HashMap::new(), by, reversed);
    }

    pub fn set_pixels(&mut self, news: &[(PathBuf, Pixels)]) {
        let news: HashMap<&PathBuf, Pixels> = news.iter().map(|(path, pixels)| (path, *pixels)).collect();
        for (i, file) in self.files.iter().enumerate() {
            if let Some(pixels) = news.get(&file.path) {
                self.pixels[i] = *pixels;
            }
        }
        self.arrange();
    }

    /// Files whose size is known, with the time of their last change.
    pub fn measured(&self) -> HashMap<PathBuf, SystemTime> {
        let known = self.files.iter().zip(&self.pixels).filter(|(_, pixels)| pixels.is_some());
        known.map(|(file, _)| (file.path.clone(), file.modified)).collect()
    }

    pub fn place_of(&self, path: &std::path::Path) -> Option<usize> {
        let raw = |f: &Entry| f.raw.as_ref().is_some_and(|(raw, _)| raw == path);
        self.files.iter().position(|f| f.path == path || raw(f))
    }

    /// One file went away: the next one takes its place.
    pub fn take(&mut self, i: usize) {
        if i >= self.files.len() {
            return;
        }
        self.pick.remove(&BTreeSet::from([i]), self.files.len());
        self.files.remove(i);
        self.pixels.remove(i);
        let pictures = std::mem::take(&mut self.pictures).into_iter().filter(|(n, _)| *n != i);
        self.pictures = pictures.map(|(n, picture)| (if n > i { n - 1 } else { n }, picture)).collect();
        self.arrange();
    }

    /// These are wanted next, without the grid.
    pub fn look(&mut self, near: Range<usize>, loader: &Loader) {
        if near != self.seen {
            self.seen = near.clone();
            loader.look(near.clone());
            self.pictures.retain(|i, _| near.start.saturating_sub(100) <= *i && *i < near.end + 100);
        }
    }

    /// The small picture, if it is there.
    pub fn small(&mut self, i: usize, loader: &Loader) -> Option<Image> {
        let side = self.side();
        self.fetch(i, side, loader);
        self.picture(i)
    }

    /// True: the file is damaged.
    fn fetch(&mut self, i: usize, side: u32, loader: &Loader) -> bool {
        // One that was made for another size stays until the right one is there.
        if self.pictures.get(&i).is_none_or(|(_, made)| *made != side) {
            match loader.get(i) {
                Thumb::Ready(picture) => {
                    self.pictures.insert(i, (image_of(&picture), side));
                    // (Of an encrypted one the size is known only now.)
                    if self.pixels[i].is_none() {
                        self.pixels[i] = sealed::pixels(&self.files[i].path);
                    }
                }
                Thumb::Broken => return true,
                Thumb::Waiting => {}
            }
        }
        false
    }

    pub fn paths(&self, places: &[usize]) -> Vec<PathBuf> {
        places.iter().filter_map(|i| self.files.get(*i)).map(|f| f.path.clone()).collect()
    }

    /// The RAW files that belong to these pictures come along.
    pub fn with_raw(&self, files: Vec<PathBuf>) -> Vec<PathBuf> {
        let raws: HashMap<&PathBuf, &PathBuf> =
            self.files.iter().filter_map(|f| Some((&f.path, &f.raw.as_ref()?.0))).collect();
        if raws.is_empty() {
            return files;
        }
        files
            .into_iter()
            .flat_map(|f| {
                let raw = raws.get(&f).map(|raw| raw.to_path_buf());
                [Some(f), raw]
            })
            .flatten()
            .collect()
    }

    pub fn pixels_text(&self, i: usize) -> String {
        self.pixels.get(i).copied().flatten().map_or(String::new(), |(w, h)| {
            // (Megapixels only where they say something.)
            let mega = f64::from(w) * f64::from(h) / 1e6;
            let text =
                if mega >= 0.95 { format!("{w} × {h} ({mega:.1} MP)") } else { format!("{w} × {h}") };
            if self.comma {
                text.replace('.', ",")
            } else {
                text
            }
        })
    }

    /// One line about a picture for the status bar, in the order of the viewer.
    pub fn summary(&self, i: usize) -> String {
        let Some(file) = self.files.get(i) else { return String::new() };
        let place = format!("{}/{}", i + 1, self.files.len());
        let size = texts::size(file.whole_size(), self.comma);
        let parts = [file.name(), place, size, self.pixels_text(i), texts::exact_date(file.modified)];
        parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" | ")
    }

    pub fn ratio(&self, i: usize) -> f32 {
        self.pixels.get(i).copied().flatten().map_or(RATIO, |(w, h)| w as f32 / h.max(1) as f32)
    }

    /// Their small pictures are made again.
    pub fn forget(&mut self, which: impl Fn(&std::path::Path) -> bool) {
        let files = &self.files;
        self.pictures.retain(|i, _| files.get(*i).is_some_and(|file| !which(&file.path)));
        for (file, pixels) in files.iter().zip(&mut self.pixels) {
            if which(&file.path) {
                *pixels = None;
            }
        }
    }

    pub fn picture(&self, i: usize) -> Option<Image> {
        self.pictures.get(&i).map(|(image, _)| image.clone())
    }

    /// Brings what is between `top` and `top + height` into the window.
    pub fn show(
        &mut self,
        top: f32,
        height: f32,
        loader: &Loader,
        // Rejected, marked.
        marks: impl Fn(&std::path::Path) -> (bool, bool),
        // What stands below one that is like others, and whether it gets the star of the best one.
        note: impl Fn(&Like) -> (slint::SharedString, bool),
    ) {
        let seen = self.arranged.visible(top, height);
        if seen != self.seen {
            self.seen = seen.clone();
            loader.look(seen.clone());
            let near = seen.start.saturating_sub(100)..seen.end + 100;
            self.pictures.retain(|i, _| near.contains(i));
        }
        while self.slots.len() < seen.len() {
            self.slots.push(usize::MAX);
            self.tiles.push(Tile { index: -1, ..Tile::default() });
        }
        // A tile that stays on the screen keeps its slot.
        let count = self.slots.len().max(1);
        let side = self.side();
        let mut used = vec![false; count];
        for i in seen {
            let slot = i % count;
            used[slot] = true;
            self.slots[slot] = i;
            let old = self.tiles.row_data(slot);
            let (rejected, marked) = marks(&self.files[i].path);
            let (note, best) = self.alike.get(&self.files[i].path).map(&note).unwrap_or_default();
            let mut tile = Tile { rejected, marked, note, best, ..self.tile(i, side, loader) };
            let below = [tile.note.as_str(), if self.dims { tile.pixels.as_str() } else { "" }];
            tile.below =
                below.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" · ").into();
            if old.as_ref() != Some(&tile) {
                self.tiles.set_row_data(slot, tile);
            }
        }
        for slot in (0..self.slots.len()).filter(|slot| !used[*slot]) {
            if self.slots[slot] != usize::MAX {
                self.slots[slot] = usize::MAX;
                self.tiles.set_row_data(slot, Tile { index: -1, ..Tile::default() });
            }
        }
    }

    fn tile(&mut self, i: usize, side: u32, loader: &Loader) -> Tile {
        let broken = self.fetch(i, side, loader);
        let file = &self.files[i];
        let place = self.arranged.tile(i).unwrap_or_default();
        let picture = self.pictures.get(&i).map(|(image, _)| image.clone());
        let video = decode::is_video(&file.path);
        // How many letters of this width have room below it. (In a list beside the name, about so many.)
        let wide = if self.shape.view == View::List { place.width * 0.3 } else { place.width - 10.0 };
        let letters = |one: f32| (wide.max(0.0) / (one * self.larger.max(1.0))) as usize;
        let folder = file.path.parent().filter(|_| self.alike.contains_key(&file.path));
        let state = match () {
            _ if picture.is_some() => 1,
            _ if video => 3,
            _ if broken && sealed::is_locked(&file.path) => 4,
            _ if broken => 2,
            _ => 0,
        };
        Tile {
            index: i as i32,
            x: place.x,
            y: place.y,
            w: place.width,
            h: place.height,
            picture: picture.unwrap_or_default(),
            short_name: shortened(&file.name(), letters(7.0)).into(),
            below: Default::default(),
            place: folder.map_or(String::new(), |folder| end_of(folder, letters(6.2))).into(),
            folder: folder.map_or(Default::default(), |folder| folder.to_string_lossy().as_ref().into()),
            most: self.pixels.get(i).copied().flatten().map_or(f32::MAX, |(w, h)| w.max(h) as f32),
            state,
            rejected: false,
            marked: false,
            note: Default::default(),
            best: false,
            selected: self.pick.is_selected(i),
            current: self.pick.focus() == Some(i),
            name: file.name().into(),
            pixels: self.pixels_text(i).into(),
            dims: self.pixels[i].map_or(String::new(), |(w, h)| format!("{w} × {h}")).into(),
            size: texts::size(file.whole_size(), self.comma).into(),
            kind: kind(file).into(),
            length: crate::video::length(&file.path).filter(|_| video).unwrap_or_default().into(),
            video,
            sealed: sealed::is_sealed(&file.path),
            date: texts::date(file.modified).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_names_lose_the_middle() {
        let short = |name| super::shortened(name, 13);
        assert_eq!(short("IMG_2100.jpg"), "IMG_2100.jpg");
        assert_eq!(short("Black-winged stilt.jpeg"), "Black-…t.jpeg");
        assert_eq!(short("Árvíztűrő tükörfúrógép.jpg"), "Árvízt…ép.jpg");
    }

    #[test]
    fn of_a_long_folder_the_end_stays() {
        let folder: std::path::PathBuf = ["home", "joe", "Képek", "2024", "Siófok"].iter().collect();
        let end = |most| super::end_of(&folder, most).replace(std::path::MAIN_SEPARATOR, "/");
        assert_eq!(end(40), "home/joe/Képek/2024/Siófok");
        assert_eq!(end(20), "…/Képek/2024/Siófok");
        assert_eq!((end(14).as_str(), end(8).as_str()), ("…/2024/Siófok", "…/Siófok"));
    }
}
