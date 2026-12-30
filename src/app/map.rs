// The map: where the pictures were taken. The extension "map" draws what is under them, as a picture; here are the bubbles, the names of towns
// and everything that moves. The window is ui/map.slint.

use super::views::{model, small, View};
use super::work::News;
use super::{App, Look, MapBubble, MapName, Tr};
use crate::describing::geo::{self, Geo};
use crate::index::query::Field;
use crate::index::shots::Shot;
use crate::plugins::{self, MAP};
use crate::start;
use image::DynamicImage;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Where the licences of the two maps are.
const LICENCES: [&str; 2] =
    ["https://www.naturalearthdata.com/about/terms-of-use/", "https://www.openstreetmap.org/copyright"];
/// Pictures nearer to each other than this on the screen are one bubble.
const NEAR: f64 = 64.0;
const NEAREST: f64 = 19.0;
/// The simple map has nothing more to show.
const NEAREST_SIMPLE: f64 = 13.0;
const STRIP: usize = 6;
/// The simple map is drawn so much larger than the window shows. (That of the internet is not: only what is seen is loaded.)
const REACH: f64 = 1.6;

/// The middle on the square map of the world (0 to 1 from the left and from the top), and how near: 0 is the whole world in 256 points, each
/// step twice as large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    x: f64,
    y: f64,
    zoom: f64,
}

impl Default for Place {
    fn default() -> Place {
        Place { x: 0.5, y: 0.4, zoom: 1.5 }
    }
}

fn project(lat: f64, lon: f64) -> (f64, f64) {
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    ((lon + 180.0) / 360.0, (1.0 - lat.tan().asinh() / PI) / 2.0)
}

/// Latitude and longitude.
fn degrees(x: f64, y: f64) -> (f64, f64) {
    ((PI * (1.0 - 2.0 * y)).sinh().atan().to_degrees(), x.rem_euclid(1.0) * 360.0 - 180.0)
}

impl Place {
    fn side(&self) -> f64 {
        256.0 * self.zoom.exp2()
    }

    /// Where a point of the world is on the screen; the world goes on behind its edge, so the nearest one of them.
    fn on_screen(&self, (x, y): (f64, f64), size: (f64, f64)) -> (f64, f64) {
        let across = (x - self.x + 0.5).rem_euclid(1.0) - 0.5;
        (across * self.side() + size.0 / 2.0, (y - self.y) * self.side() + size.1 / 2.0)
    }

    fn moved(&self, dx: f64, dy: f64) -> Place {
        Place {
            x: (self.x - dx / self.side()).rem_euclid(1.0),
            y: (self.y - dy / self.side()).clamp(0.0, 1.0),
            ..*self
        }
    }

    /// Nearer or farther, and this point of the screen stays where it is.
    fn zoomed(&self, steps: f64, at: (f64, f64), size: (f64, f64), nearest: f64) -> Place {
        let zoom = (self.zoom + steps).clamp(0.0, nearest);
        let (dx, dy) = (at.0 - size.0 / 2.0, at.1 - size.1 / 2.0);
        let change = 1.0 / self.side() - 1.0 / (256.0 * zoom.exp2());
        Place { x: (self.x + dx * change).rem_euclid(1.0), y: (self.y + dy * change).clamp(0.0, 1.0), zoom }
    }

    /// So that all of these are seen.
    fn around(points: &[(f64, f64)], size: (f64, f64)) -> Place {
        let edge = |of: fn(&(f64, f64)) -> f64| {
            points.iter().map(of).fold((f64::MAX, f64::MIN), |(least, most), v| (least.min(v), most.max(v)))
        };
        if points.is_empty() {
            return Place::default();
        }
        let ((left, right), (top, bottom)) = (edge(|p| p.0), edge(|p| p.1));
        let room = |length: f64, size: f64| ((size - 120.0).max(60.0) / (length.max(1e-6) * 256.0)).log2();
        let zoom = room(right - left, size.0).min(room(bottom - top, size.1)).clamp(1.0, 12.0);
        Place { x: (left + right) / 2.0, y: (top + bottom) / 2.0, zoom }
    }
}

/// A picture (its place among the shots), and where it is on the map of the world.
type Pin = (usize, (f64, f64));

/// Pictures that are one bubble.
#[derive(Debug, Clone, PartialEq)]
struct Bubble {
    /// The middle of them, on the map of the world.
    at: (f64, f64),
    shots: Vec<usize>,
    best: usize,
}

fn size_of(count: usize) -> f64 {
    34.0 + ((count as f64).ln() * 6.0).min(34.0)
}

/// Those that lie near each other on the screen are one. (The squares begin at the corner of the world and not at that of the screen: so
/// nothing jumps while the map is moved.)
fn gather(shots: &[Shot], place: &Place, size: (f64, f64)) -> Vec<Bubble> {
    let mut squares: HashMap<(i64, i64), Vec<Pin>> = HashMap::new();
    let cell = NEAR / place.side();
    for (index, shot) in shots.iter().enumerate() {
        let Some((lat, lon)) = shot.at else { continue };
        let at = project(lat, lon);
        let (x, y) = place.on_screen(at, size);
        if x > -NEAR && y > -NEAR && x < size.0 + NEAR && y < size.1 + NEAR {
            squares.entry(((at.0 / cell) as i64, (at.1 / cell) as i64)).or_default().push((index, at));
        }
    }
    let mut squares: Vec<_> = squares.into_iter().collect();
    squares.sort_by_key(|(square, all)| (std::cmp::Reverse(all.len()), *square));
    let mut bubbles: Vec<Bubble> = Vec::new();
    for (_, all) in squares {
        let count = all.len() as f64;
        let sum = all.iter().fold((0.0, 0.0), |sum, (_, at)| (sum.0 + at.0, sum.1 + at.1));
        let at = (sum.0 / count, sum.1 / count);
        // One that would lie on a larger one belongs to it.
        let touches = |other: &&mut Bubble| {
            let far = (other.at.0 - at.0).hypot(other.at.1 - at.1) * place.side();
            far < (size_of(other.shots.len()) + size_of(all.len())) * 0.4
        };
        let members = all.iter().map(|(index, _)| *index);
        match bubbles.iter_mut().find(touches) {
            Some(other) => other.shots.extend(members),
            None => bubbles.push(Bubble { at, shots: members.collect(), best: 0 }),
        }
    }
    for bubble in &mut bubbles {
        let good = |index: &&usize| {
            let shot = &shots[**index];
            (shot.stars, shot.quality, shot.pixels, std::cmp::Reverse(**index))
        };
        bubble.best = bubble.shots.iter().max_by_key(good).copied().unwrap_or(0);
    }
    bubbles
}

/// What the extension has drawn.
pub struct Drawn {
    round: u64,
    place: Place,
    reach: f64,
    picture: Result<DynamicImage, String>,
    /// So many squares are still to be loaded.
    missing: usize,
    trouble: String,
}

#[derive(Default)]
pub struct Map {
    place: Place,
    size: (f64, f64),
    /// What the shown picture shows.
    shown: Option<Place>,
    /// While it is dragged.
    drag: (f64, f64),
    bubbles: Vec<Bubble>,
    /// Of the chosen bubble.
    chosen: Vec<usize>,
    /// Counts the drawings; an older one is not wanted any more.
    round: u64,
    stop: Arc<AtomicBool>,
    begun: bool,
    geo: Option<Geo>,
}

impl App {
    pub(super) fn map_begins(self: &Rc<App>) {
        {
            let views = &mut *self.views.borrow_mut();
            let points: Vec<_> =
                views.shots.iter().filter_map(|shot| shot.at).map(|(lat, lon)| project(lat, lon)).collect();
            // (Once, and only when there is something to turn to; after that the place is the user's.)
            if !points.is_empty() && views.map.size.0 > 1.0 && !std::mem::replace(&mut views.map.begun, true)
            {
                views.map.place = Place::around(&points, views.map.size);
            }
            views.map.chosen.clear();
            let without = views.shots.len() - points.len();
            let ui = self.ui();
            ui.set_map_without(without as i32);
            ui.set_map_internet(self.st.borrow().settings.map_internet);
            ui.set_map_chosen_name("".into());
            let tr = ui.global::<Tr>();
            ui.set_map_message(match points.is_empty() {
                true if views.shots.is_empty() => tr.invoke_nothing_in_index(),
                true => tr.invoke_no_places(),
                false => "".into(),
            });
        }
        self.show_map();
    }

    /// (A moment later: this comes while the window is being laid out, and often while its edge is dragged.)
    pub(super) fn map_sized(self: &Rc<App>, width: f32, height: f32) {
        self.later(&self.timers.map, 30, move |app| {
            let begins = {
                let views = &mut *app.views.borrow_mut();
                views.map.size = (width.into(), height.into());
                views.read && !views.map.begun
            };
            if app.views.borrow().open != Some(View::Map) {
                return;
            }
            if begins {
                app.map_begins();
            } else {
                app.show_map();
            }
        });
    }

    /// The bubbles are gathered anew, and the map below them is drawn.
    pub(super) fn show_map(self: &Rc<App>) {
        {
            let views = &mut *self.views.borrow_mut();
            let map = &mut views.map;
            if map.geo.is_none() {
                map.geo = Geo::open(&geo::usual(&self.data));
            }
            map.bubbles = gather(&views.shots, &map.place, map.size);
        }
        self.show_bubbles();
        self.draw_map(false);
    }

    /// Where the picture has to lie until the new one is there.
    fn show_shift(&self) {
        let (ui, views) = (self.ui(), self.views.borrow());
        let map = &views.map;
        let shown = map.shown.unwrap_or(map.place);
        let at = map.place.on_screen((shown.x, shown.y), map.size);
        ui.set_map_shift_x((at.0 - map.size.0 / 2.0) as f32);
        ui.set_map_shift_y((at.1 - map.size.1 / 2.0) as f32);
        ui.set_map_scale((map.place.zoom - shown.zoom).exp2() as f32);
        ui.set_map_drag_x(map.drag.0 as f32);
        ui.set_map_drag_y(map.drag.1 as f32);
    }

    pub(super) fn show_bubbles(&self) {
        self.show_shift();
        let ui = self.ui();
        let internet = self.st.borrow().settings.map_internet;
        let views = &mut *self.views.borrow_mut();
        let strip: Vec<usize> = views.map.chosen.iter().copied().take(STRIP).collect();
        views.want(views.map.bubbles.iter().map(|bubble| bubble.best).chain(strip.iter().copied()).collect());
        let map = &views.map;
        let bubbles = map.bubbles.iter().enumerate().map(|(place, bubble)| {
            let (x, y) = map.place.on_screen(bubble.at, map.size);
            MapBubble {
                x: x as f32,
                y: y as f32,
                size: size_of(bubble.shots.len()) as f32,
                picture: small(&views.loader, place),
                count: bubble.shots.len() as i32,
                chosen: !map.chosen.is_empty() && bubble.shots.contains(&map.chosen[0]),
            }
        });
        ui.set_map_bubbles(model(bubbles.collect()));
        // (OpenStreetMap has its own names.)
        let names = if internet { vec![] } else { names(map) };
        ui.set_map_names(model(names));
        let first = map.bubbles.len();
        ui.set_map_strip(model((0..strip.len()).map(|place| small(&views.loader, first + place)).collect()));
    }

    /// `load`: squares that are missing are loaded from the internet now.
    fn draw_map(self: &Rc<App>, load: bool) {
        let ui = self.ui();
        let (address, store) = {
            let settings = &self.st.borrow().settings;
            let address = if settings.map_internet { settings.map_tiles.clone() } else { String::new() };
            (address, self.data.join("map"))
        };
        let (place, size, round, stop) = {
            let map = &mut self.views.borrow_mut().map;
            if map.size.0 < 2.0 || map.size.1 < 2.0 {
                return;
            }
            map.stop.store(true, Ordering::Relaxed);
            map.stop = Arc::default();
            map.round += 1;
            (map.place, map.size, map.round, map.stop.clone())
        };
        let dark = ui.global::<Look>().get_dark();
        let [water, land, river, border] = if dark {
            ["#24425f", "#25302c", "#37608a", "#7d6a48"]
        } else {
            ["#b7d3e8", "#f1f2ea", "#8db9dc", "#b99a68"]
        };
        // (On a screen with a finer raster the picture has more pixels and shows the same.)
        let fine = f64::from(ui.window().scale_factor()).max(1.0);
        let reach = if address.is_empty() { REACH } else { 1.0 };
        let (lat, lon) = degrees(place.x, place.y);
        let set = vec![
            ("lon", lon.to_string()),
            ("lat", lat.to_string()),
            ("zoom", (place.zoom + fine.log2()).to_string()),
            ("width", (size.0 * fine * reach).round().to_string()),
            ("height", (size.1 * fine * reach).round().to_string()),
            ("water", water.to_string()),
            ("land", land.to_string()),
            ("river", river.to_string()),
            ("border", border.to_string()),
            ("tiles", address),
            ("store", store.to_string_lossy().into_owned()),
            ("load", if load { "yes".into() } else { String::new() }),
        ];
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let said = Arc::new(Mutex::new((0, String::new())));
            let heard = said.clone();
            let other = move |message: &serde_json::Value| {
                let Ok(mut said) = heard.lock() else { return };
                match message["type"].as_str() {
                    Some("missing") => said.0 = message["count"].as_u64().unwrap_or(0) as usize,
                    Some("trouble") => said.1 = message["why"].as_str().unwrap_or_default().to_string(),
                    _ => {}
                }
            };
            let picture = plugins::picture(MAP, "draw", set, stop, Some(Box::new(other)));
            let (missing, trouble) = said.lock().map(|said| said.clone()).unwrap_or_default();
            tell.tell(News::Map(Box::new(Drawn { round, place, reach, picture, missing, trouble })));
        });
    }

    pub(super) fn map_drawn(self: &Rc<App>, drawn: Drawn) {
        if self.views.borrow().map.round != drawn.round {
            return;
        }
        let picture = match drawn.picture {
            Ok(picture) => picture,
            Err(why) => return self.view_trouble(&why),
        };
        let ui = self.ui();
        ui.set_map_reach(drawn.reach as f32);
        ui.set_map_picture(super::grid::image_of(&picture.to_rgba8()));
        ui.set_map_trouble(if drawn.trouble.is_empty() {
            "".into()
        } else {
            ui.global::<Tr>().invoke_map_trouble(drawn.trouble.as_str().into())
        });
        self.views.borrow_mut().map.shown = Some(drawn.place);
        self.show_shift();
        // (After trouble it is not tried again before the map is moved.)
        if drawn.missing > 0 && drawn.trouble.is_empty() && !ui.get_map_loading() {
            self.ui().set_map_loading(true);
            self.draw_map(true);
        } else {
            self.ui().set_map_loading(false);
        }
    }

    pub(super) fn map_dragged(self: &Rc<App>, dx: f64, dy: f64, ended: bool) {
        {
            let map = &mut self.views.borrow_mut().map;
            map.drag = if ended { (0.0, 0.0) } else { (dx, dy) };
            if ended {
                map.place = map.place.moved(dx, dy);
            }
        }
        self.ui().set_map_loading(false);
        if ended && dx.hypot(dy) > 2.0 {
            self.show_map();
        } else {
            self.show_shift();
        }
    }

    pub(super) fn map_zoomed(self: &Rc<App>, steps: f64, x: f64, y: f64) {
        {
            let nearest = if self.st.borrow().settings.map_internet { NEAREST } else { NEAREST_SIMPLE };
            let map = &mut self.views.borrow_mut().map;
            map.place = map.place.zoomed(steps, (x, y), map.size, nearest);
        }
        self.ui().set_map_loading(false);
        self.show_map();
    }

    pub(super) fn map_bubble(&self, index: i32) {
        let ui = self.ui();
        {
            let views = &mut *self.views.borrow_mut();
            let map = &mut views.map;
            let Some(bubble) = usize::try_from(index).ok().and_then(|index| map.bubbles.get(index)) else {
                return;
            };
            let mut chosen = bubble.shots.clone();
            // The best one first, then the newest.
            chosen.sort_by(|a, b| views.shots[*b].taken.cmp(&views.shots[*a].taken));
            chosen.sort_by_key(|shot| *shot != bubble.best);
            let (lat, lon) = degrees(bubble.at.0, bubble.at.1);
            let place = map.geo.as_ref().and_then(|geo| geo.find(lat, lon)).map(|place| place.name);
            ui.set_map_chosen_name(place.unwrap_or_else(|| format!("{lat:.3}, {lon:.3}")).into());
            let years = chosen
                .iter()
                .filter_map(|shot| views.shots[*shot].taken.as_deref()?.get(..4)?.parse::<i32>().ok());
            let years = years.filter(|year| *year > 1800);
            let (first, last) =
                years.fold((i32::MAX, 0), |(first, last), year| (first.min(year), last.max(year)));
            let about = ui.global::<Tr>().invoke_pictures_of_years(
                chosen.len() as i32,
                if last == 0 { 0 } else { first },
                last,
            );
            ui.set_map_chosen_about(about);
            map.chosen = chosen;
        }
        self.show_bubbles();
    }

    pub(super) fn map_strip(self: &Rc<App>, index: i32) {
        let shot = self.views.borrow().map.chosen.get(index.max(0) as usize).copied();
        self.open_shot(shot);
    }

    pub(super) fn map_act(self: &Rc<App>, what: &str) {
        match what {
            "map-open" => {
                let search = {
                    let views = self.views.borrow();
                    area(views.map.chosen.iter().filter_map(|shot| views.shots[*shot].at))
                };
                search.into_iter().for_each(|area| self.leave_page(Field::Area, &area));
            }
            "map-colours" => self.draw_map(false),
            "map-licence" => {
                let internet = self.st.borrow().settings.map_internet;
                self.started(start::open(Path::new(LICENCES[usize::from(internet)])), "");
            }
            _ => {}
        }
    }

    pub(super) fn map_internet(self: &Rc<App>, on: bool) {
        if std::mem::replace(&mut self.st.borrow_mut().settings.map_internet, on) == on {
            return;
        }
        self.save();
        if let Some(window) = self.options.borrow().as_ref() {
            window.set_map_internet(on);
        }
        self.map_from(on);
    }

    /// Another map, or another place that it comes from.
    pub(super) fn map_from(self: &Rc<App>, internet: bool) {
        let ui = self.ui();
        ui.set_map_internet(internet);
        ui.set_map_trouble("".into());
        ui.set_map_loading(false);
        // (The simple map ends earlier.)
        self.map_zoomed(0.0, 0.0, 0.0);
    }
}

/// The value for the search (Field::Area) that finds exactly these: south, west, north, east.
fn area(points: impl Iterator<Item = (f64, f64)>) -> Option<String> {
    let edges = points.fold(None, |edges: Option<[f64; 4]>, (lat, lon)| {
        let [s, w, n, e] = edges.unwrap_or([lat, lon, lat, lon]);
        Some([s.min(lat), w.min(lon), n.max(lat), e.max(lon)])
    });
    // (Rounded away from the pictures, about 10 m.)
    let down = |value: f64| (value * 1e4).floor() / 1e4;
    let up = |value: f64| (value * 1e4).ceil() / 1e4;
    edges.map(|[s, w, n, e]| format!("{:.4},{:.4},{:.4},{:.4}", down(s), down(w), up(n), up(e)))
}

/// The largest towns that are seen, as many as have room.
fn names(map: &Map) -> Vec<MapName> {
    let (place, size) = (&map.place, map.size);
    let Some(geo) = &map.geo else { return vec![] };
    let half = (size.0 / 2.0 / place.side(), size.1 / 2.0 / place.side());
    let ((north, west), (south, east)) = (
        degrees(place.x - half.0, (place.y - half.1).max(0.0)),
        degrees(place.x + half.0, (place.y + half.1).min(1.0)),
    );
    let mut taken: Vec<(f64, f64)> =
        map.bubbles.iter().map(|bubble| place.on_screen(bubble.at, size)).collect();
    let mut names = Vec::new();
    for town in geo.towns([south, west, north, east], 120) {
        let (x, y) = place.on_screen(project(town.lat, town.lon), size);
        if taken.iter().any(|(a, b)| (a - x).abs() < 80.0 && (b - y).abs() < 26.0) {
            continue;
        }
        taken.push((x, y));
        names.push(MapName {
            x: x as f32,
            y: y as f32,
            large: town.people > 100_000,
            name: town.name.into(),
        });
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f64, f64) = (800.0, 600.0);

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    fn shot(lat: f64, lon: f64, stars: u8) -> Shot {
        let file =
            crate::dirs::Entry { path: "a.jpg".into(), size: 1, modified: std::time::UNIX_EPOCH, raw: None };
        Shot { file, taken: None, stars, quality: 0, pixels: 1, at: Some((lat, lon)) }
    }

    #[test]
    fn there_and_back() {
        for (lat, lon) in [(46.9, 18.05), (-33.0, 151.2), (0.0, 0.0), (70.0, -179.5)] {
            let (x, y) = project(lat, lon);
            assert!(near(degrees(x, y), (lat, lon)), "{lat} {lon}");
        }
        let place = Place { x: 0.55, y: 0.35, zoom: 8.0 };
        assert!(near(place.on_screen((0.55, 0.35), SIZE), (400.0, 300.0)));
        // The point under the mouse stays there.
        let at = (100.0, 500.0);
        let under = |place: &Place| {
            (place.x + (at.0 - 400.0) / place.side(), place.y + (at.1 - 300.0) / place.side())
        };
        let nearer = place.zoomed(1.5, at, SIZE, 19.0);
        assert!(near(under(&place), under(&nearer)) && nearer.zoom == 9.5);
        assert_eq!(place.zoomed(30.0, at, SIZE, 19.0).zoom, 19.0);
        // Dragged to the right: what was at the left is seen. Across the edge of the world it goes on.
        assert!(place.moved(50.0, 0.0).x < place.x);
        let edge = Place { x: 0.001, y: 0.5, zoom: 3.0 };
        assert!(edge.moved(100.0, 0.0).x > 0.9);
        assert!((edge.on_screen((0.999, 0.5), SIZE).0 - 400.0).abs() < 10.0);
    }

    #[test]
    fn near_ones_are_one_bubble() {
        let mut shots: Vec<Shot> = (0..5).map(|n| shot(46.9 + f64::from(n) * 1e-4, 18.05, 0)).collect();
        shots[3].stars = 4;
        shots.push(shot(47.5, 19.05, 0));
        let points: Vec<_> =
            shots.iter().filter_map(|shot| shot.at).map(|(lat, lon)| project(lat, lon)).collect();
        let place = Place::around(&points, SIZE);
        let bubbles = gather(&shots, &place, SIZE);
        assert_eq!(
            bubbles.iter().map(|bubble| (bubble.shots.len(), bubble.best)).collect::<Vec<_>>(),
            [(5, 3), (1, 5)]
        );
        for bubble in &bubbles {
            let (x, y) = place.on_screen(bubble.at, SIZE);
            assert!(x > 20.0 && x < 780.0 && y > 20.0 && y < 580.0);
        }
        // From far away all are one, and what is not seen is not there.
        assert_eq!(gather(&shots, &Place { zoom: 3.0, ..place }, SIZE).len(), 1);
        assert!(gather(&shots, &Place { x: 0.1, y: 0.8, zoom: 9.0 }, SIZE).is_empty());
        assert_eq!(Place::around(&[], SIZE), Place::default());
        assert!(Place::around(&points[..1], SIZE).zoom <= 12.0);
    }

    #[test]
    fn a_search_for_these() {
        let points = [(46.90001, 18.05), (46.95, 18.01239)];
        assert_eq!(area(points.into_iter()).as_deref(), Some("46.9000,18.0123,46.9500,18.0500"));
        assert_eq!(area(std::iter::empty()), None);
    }
}
