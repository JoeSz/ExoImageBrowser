// The squares of OpenStreetMap, by the rules of its servers (https://operations.osmfoundation.org/policies/tiles/, read on 2026-12-30): the
// program says who it is, only what is seen is loaded, and what was loaded stays on the disk as long as the server says, at least a week if it
// says nothing. Nothing about the pictures goes there: the server sees which part of the map is looked at.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tiny_skia::Pixmap;

use super::draw::View;

const WHO: &str =
    concat!("ExoImageBrowser/", env!("CARGO_PKG_VERSION"), " (+https://github.com/JoeSz/ExoImageBrowser)");
/// If the server says nothing about it.
const WEEK: u64 = 7 * 24 * 3600;
/// The nearest that the server has.
const NEAREST: f64 = 19.0;
/// So many are loaded at the same time, as a browser does it. (The rules name no number any more: read again on 2026-12-31.)
const AT_ONCE: usize = 6;
/// Some new squares are shown after this time, whatever is still missing.
const SHOWN: Duration = Duration::from_millis(150);
/// Nothing has come: the program hears of it all the same.
const PATIENCE: Duration = Duration::from_secs(3);
/// No square is larger.
const LARGEST: u64 = 2 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile {
    pub zoom: u32,
    pub x: u32,
    pub y: u32,
}

/// The squares that are seen, with their places in the picture, and the side of one.
pub fn seen(view: &View) -> (Vec<(Tile, f64, f64)>, f64) {
    let zoom = view.zoom.round().clamp(0.0, NEAREST);
    let (count, side) = (zoom.exp2(), 256.0 * (view.zoom - zoom).exp2());
    let (left, top) = view.corner();
    let range = |from: f64, length: u32| {
        ((from / side).floor() as i64, ((from + f64::from(length)) / side).ceil() as i64)
    };
    let ((x0, x1), (y0, y1)) = (range(left, view.width), range(top, view.height));
    let rows = y0.max(0)..y1.min(count as i64);
    let all = rows.flat_map(|y| (x0..x1).map(move |x| (x, y)));
    let tile = |(x, y): (i64, i64)| {
        // (Behind the edge of the world it begins anew.)
        let tile = Tile { zoom: zoom as u32, x: x.rem_euclid(count as i64) as u32, y: y as u32 };
        (tile, x as f64 * side - left, y as f64 * side - top)
    };
    (all.map(tile).collect(), side)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// How long the server says that it is good, in seconds.
fn lasts(control: Option<&str>) -> u64 {
    let parts = control.unwrap_or_default().split(',');
    let age = parts.filter_map(|part| part.trim().strip_prefix("max-age=")?.trim().parse().ok()).next();
    age.unwrap_or(WEEK)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Store {
    /// "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
    address: String,
    folder: PathBuf,
}

impl Store {
    /// None: not an address for squares, or one that everybody could read along.
    pub fn new(address: &str, folder: &Path) -> Option<Store> {
        let whole = ["{z}", "{x}", "{y}"].iter().all(|part| address.contains(part));
        // (Each server has a folder of its own.)
        let name: String = address
            .split("://")
            .nth(1)?
            .split('/')
            .next()?
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c))
            .collect();
        let allowed = address.starts_with("https://") || cfg!(test);
        (whole && allowed && !name.is_empty() && folder.is_absolute())
            .then(|| Store { address: address.into(), folder: folder.join(name) })
    }

    fn file(&self, tile: Tile) -> PathBuf {
        self.folder.join(tile.zoom.to_string()).join(tile.x.to_string()).join(format!("{}.png", tile.y))
    }

    /// Beside the picture: until when it is good, and what the server calls it.
    fn about(&self, tile: Tile) -> (u64, String) {
        let text = std::fs::read_to_string(self.file(tile).with_extension("txt")).unwrap_or_default();
        let (until, name) = text.split_once('\n').unwrap_or((&text, ""));
        (until.parse().unwrap_or(0), name.to_string())
    }

    /// The square from the disk, and whether the server should be asked again.
    pub fn known(&self, tile: Tile) -> (Option<Pixmap>, bool) {
        let picture = std::fs::read(self.file(tile)).ok().and_then(|bytes| Pixmap::decode_png(&bytes).ok());
        let old = picture.is_none() || self.about(tile).0 <= now();
        (picture, old)
    }

    fn load(&self, agent: &ureq::Agent, tile: Tile) -> Result<(), String> {
        let address = self.address.replace("{z}", &tile.zoom.to_string());
        let address = address.replace("{x}", &tile.x.to_string()).replace("{y}", &tile.y.to_string());
        let file = self.file(tile);
        let name = Some(self.about(tile).1).filter(|name| !name.is_empty() && file.is_file());
        let mut question = agent.get(&address);
        if let Some(name) = &name {
            question = question.header("If-None-Match", name);
        }
        let answer = question.call().map_err(|error| error.to_string())?;
        let status = answer.status().as_u16();
        let said =
            |head: &str| answer.headers().get(head).and_then(|value| value.to_str().ok()).map(str::to_string);
        let until = now() + lasts(said("cache-control").as_deref());
        let about = format!("{until}\n{}", said("etag").or(name).unwrap_or_default());
        if status != 304 {
            if status != 200 {
                return Err(format!("HTTP {status}"));
            }
            let mut bytes = Vec::new();
            answer
                .into_body()
                .into_reader()
                .take(LARGEST)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            Pixmap::decode_png(&bytes).map_err(|error| error.to_string())?;
            let folder = file.parent().unwrap_or(&self.folder);
            std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
            // (Two programs may load the same one: whole or not at all.)
            let part = file.with_extension(format!("{}.part", std::process::id()));
            std::fs::write(&part, &bytes)
                .and_then(|()| std::fs::rename(&part, &file))
                .map_err(|error| error.to_string())?;
        }
        std::fs::write(file.with_extension("txt"), about).map_err(|error| error.to_string())
    }
}

/// Loads squares while the map is being looked at: on threads that stay, over connections that stay open. A map that was moved wants other
/// ones; what is on its way then still comes.
pub struct Loader {
    now: Mutex<Now>,
    changed: Condvar,
    agent: ureq::Agent,
}

#[derive(Default)]
struct Now {
    store: Option<Arc<Store>>,
    /// The last one comes first.
    left: Vec<Tile>,
    busy: HashSet<Tile>,
    /// They have come while the program runs: nobody asks for them again, however short the server says that they are good.
    came: HashSet<Tile>,
    trouble: Option<String>,
}

impl Loader {
    pub fn new() -> Arc<Loader> {
        let config = ureq::Agent::config_builder().http_status_as_error(false).user_agent(WHO);
        let config =
            config.max_idle_connections_per_host(AT_ONCE).timeout_global(Some(Duration::from_secs(20)));
        let loader =
            Arc::new(Loader { now: Mutex::default(), changed: Condvar::new(), agent: config.build().into() });
        for _ in 0..AT_ONCE {
            let loader = Arc::clone(&loader);
            std::thread::spawn(move || loader.work());
        }
        loader
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut now = self.now();
        loop {
            let Some((tile, store)) = now.left.pop().zip(now.store.clone()) else {
                now = self.changed.wait(now).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            if !now.busy.insert(tile) {
                continue;
            }
            drop(now);
            let went = store.load(&self.agent, tile);
            now = self.now();
            now.busy.remove(&tile);
            match went {
                Ok(()) => drop(now.came.insert(tile)),
                // (The server is not asked again and again when it says no.)
                Err(why) => {
                    now.trouble = Some(why);
                    now.left.clear();
                }
            }
            self.changed.notify_all();
        }
    }

    /// The square from the disk, and whether it is still to be loaded.
    pub fn known(&self, store: &Store, tile: Tile) -> (Option<Pixmap>, bool) {
        let (picture, old) = store.known(tile);
        let old = old && !(picture.is_some() && self.now().came.contains(&tile));
        (picture, old)
    }

    /// Loads these and no others, the last one first. Comes back as soon as there is something new to show. Err: why it does not work.
    pub fn load(&self, store: &Arc<Store>, tiles: Vec<Tile>, stop: &AtomicBool) -> Result<(), String> {
        let start = Instant::now();
        let mut now = self.now();
        if now.store.as_ref() != Some(store) {
            now.store = Some(Arc::clone(store));
            now.came.clear();
        }
        now.trouble = None;
        // (Somebody may have emptied the folder.)
        for tile in &tiles {
            now.came.remove(tile);
        }
        now.left = tiles.iter().filter(|tile| !now.busy.contains(tile)).copied().collect();
        self.changed.notify_all();
        loop {
            let some = tiles.iter().any(|tile| now.came.contains(tile));
            let all = tiles.iter().all(|tile| now.came.contains(tile));
            let stopped = stop.load(Ordering::Relaxed);
            if stopped {
                now.left.clear();
            }
            if let Some(why) = now.trouble.take() {
                return Err(why);
            }
            if stopped || all || start.elapsed() > PATIENCE || (some && start.elapsed() > SHOWN) {
                return Ok(());
            }
            // (Not longer: nobody rings when it is stopped.)
            let wait = self.changed.wait_timeout(now, Duration::from_millis(30));
            now = wait.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::Arc;

    #[test]
    fn the_squares_that_are_seen() {
        let view = |zoom: f64, lon: f64| View { lon, lat: 0.0, zoom, width: 256, height: 256 };
        // The whole world is one square.
        let (all, side) = seen(&view(0.0, 0.0));
        assert_eq!((all.len(), side), (1, 256.0));
        assert_eq!(all[0], (Tile { zoom: 0, x: 0, y: 0 }, 0.0, 0.0));
        // Behind the edge comes the other side.
        let xs: Vec<u32> = seen(&view(2.0, 180.0)).0.iter().map(|(tile, ..)| tile.x).collect();
        assert_eq!(xs, [3, 0, 3, 0]);
        // Between two steps the squares are larger or smaller.
        assert!((seen(&view(3.4, 0.0)).1 - 337.8).abs() < 0.1 && seen(&view(3.6, 0.0)).0[0].0.zoom == 4);
        assert_eq!(seen(&view(25.0, 0.0)).0[0].0.zoom, 19);
    }

    #[test]
    fn only_a_right_address() {
        let folder = std::env::temp_dir();
        assert!(Store::new("https://a.org/{z}/{x}/{y}.png", &folder).is_some());
        for wrong in ["", "https://a.org/{z}/{x}.png", "a.org/{z}/{x}/{y}", "https:///{z}/{x}/{y}"] {
            assert!(Store::new(wrong, &folder).is_none(), "{wrong}");
        }
        assert_eq!((lasts(Some("public, max-age=60")), lasts(Some("no")), lasts(None)), (60, WEEK, WEEK));
    }

    #[test]
    fn a_square_is_loaded_once() {
        let picture = Pixmap::new(256, 256).unwrap().encode_png().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/{{z}}/{{x}}/{{y}}.png", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, mut request) = (stream.unwrap(), [0; 4096]);
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).to_lowercase();
                let (status, body) = match () {
                    () if request.contains("/9.png") => ("404 Not Found", &[][..]),
                    () if request.contains("if-none-match: \"a\"") => ("304 Not Modified", &[][..]),
                    () => ("200 OK", &picture[..]),
                };
                // Good for no time at all: it is asked again.
                let head = format!("HTTP/1.1 {status}\r\nETag: \"a\"\r\nCache-Control: max-age=0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                seen.lock().unwrap().push(request);
                stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).unwrap();
            }
        });
        let folder = std::env::temp_dir().join(format!("exo-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let store = Arc::new(Store::new(&address, &folder).unwrap());
        let (tile, go) = (Tile { zoom: 3, x: 1, y: 2 }, AtomicBool::new(false));
        assert!(store.known(tile).0.is_none());
        let loader = Loader::new();
        loader.load(&store, vec![tile], &go).unwrap();
        let (picture, old) = store.known(tile);
        assert!(picture.is_some() && old);
        // It is not asked for again while the program runs. The next time the server only says that nothing has changed.
        assert!(!loader.known(&store, tile).1);
        let loader = Loader::new();
        assert!(loader.known(&store, tile).1);
        loader.load(&store, vec![tile], &go).unwrap();
        assert!(store.known(tile).0.is_some());
        {
            let asked = asked.lock().unwrap();
            assert!(
                asked.len() == 2 && asked[0].contains("get /3/1/2.png") && asked[1].contains("if-none-match")
            );
            assert!(asked[0].contains("user-agent: exoimagebrowser/") && !asked[0].contains("referer"));
        }
        let missing = Tile { y: 9, ..tile };
        assert_eq!(loader.load(&store, vec![missing], &go), Err("HTTP 404".into()));
        assert_eq!(asked.lock().unwrap().len(), 3);
        // Stopped: it does not wait for them.
        let many: Vec<Tile> = (10..40).map(|y| Tile { y, zoom: 6, x: 1 }).collect();
        loader.load(&store, many.clone(), &AtomicBool::new(true)).unwrap();
        // Some are shown before all are there; in the end none is missing.
        for _ in 0..200 {
            loader.load(&store, many.clone(), &go).unwrap();
            if many.iter().all(|tile| !loader.known(&store, *tile).1) {
                break;
            }
        }
        assert!(many.iter().all(|tile| loader.known(&store, *tile).0.is_some()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
