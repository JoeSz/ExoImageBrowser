// The data for the names of places (geo.rs), loaded once from GeoNames: https://www.geonames.org, CC BY 4.0. The same files and
// the same database as `photo-describe --geo-setup` makes (40-geo.sh), so both programs use the one that is there. Only these
// three files are fetched; nothing about the pictures goes out.

use super::geo::{self, Geo};
use super::store::Store;
use crate::ai::net::{agent, Place};
use crate::describe;
use rusqlite::{params, Connection};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const FROM: &str = "https://download.geonames.org/export/dump";
const TOWNS: &str = "cities500";
/// None of the files is nearly as large as this, packed or not.
const MOST: u64 = 200 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// In percent.
    Loading(u32),
    /// The database is being made.
    Making,
    /// It is there. So many pictures have got a name now.
    Ready(usize),
    Stopped,
    Failed(String),
}

/// Why it ended early; None: it was stopped.
type Ended = Option<String>;

fn why(error: impl std::fmt::Display) -> Ended {
    Some(error.to_string())
}

/// Where the database goes: to photo-describe if that is there, so that it has it, too; otherwise into our own folder.
pub fn target(own: &Path) -> PathBuf {
    let all = geo::usual(own);
    let known = |file: &&PathBuf| file.ancestors().nth(2).is_some_and(Path::is_dir);
    all.iter().skip(1).find(known).unwrap_or(&all[0]).clone()
}

/// Does all of it: loads, makes the database, and gives names to the pictures that are described already.
pub fn run(from: &str, file: &Path, described: &Path, stop: &AtomicBool, say: &dyn Fn(Step)) {
    say(Step::Loading(0));
    match load(from, file, stop, say) {
        Ok(()) => say(Step::Ready(name_all(file, described))),
        Err(None) => say(Step::Stopped),
        Err(Some(error)) => say(Step::Failed(error)),
    }
}

fn load(from: &str, file: &Path, stop: &AtomicBool, say: &dyn Fn(Step)) -> Result<(), Ended> {
    // (The large one last: if the others are not to be had, one knows it at once.)
    let regions = fetch(&format!("{from}/admin1CodesASCII.txt"), stop, &|_| {})?;
    let countries = fetch(&format!("{from}/countryInfo.txt"), stop, &|_| {})?;
    let packed = fetch(&format!("{from}/{TOWNS}.zip"), stop, &|percent| say(Step::Loading(percent)))?;
    say(Step::Making);
    let towns = unpack(&packed, &format!("{TOWNS}.txt")).ok_or_else(|| why("the zip file is damaged"))?;
    drop(packed);
    std::fs::create_dir_all(file.parent().unwrap_or(file)).map_err(why)?;
    // Whole or not at all: photo-describe may be reading the old one.
    let mut part = file.as_os_str().to_os_string();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);
    let _ = std::fs::remove_file(&part);
    let made = make(&part, &towns, &regions, &countries, stop);
    let made = made.and_then(|()| std::fs::rename(&part, file).map_err(why));
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made
}

fn fetch(url: &str, stop: &AtomicBool, say: &dyn Fn(u32)) -> Result<Vec<u8>, Ended> {
    let wait = Duration::from_secs(30);
    let failed = |error: String| Some(format!("{url}: {error}"));
    let answer = agent(Place::Internet, wait, wait).get(url).call();
    let mut answer = answer.map_err(|error| failed(error.to_string()))?;
    if answer.status() != 200 {
        return Err(failed(answer.status().to_string()));
    }
    let all = answer.body().content_length().filter(|all| *all > 0);
    let mut body = answer.body_mut().with_config().limit(MOST).reader();
    let (mut out, mut piece, mut told) = (Vec::new(), vec![0; 64 << 10], 0);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(None);
        }
        let read = body.read(&mut piece).map_err(|error| failed(error.to_string()))?;
        if read == 0 {
            break;
        }
        out.extend(&piece[..read]);
        let percent = all.map_or(0, |all| (out.len() as u64 * 100 / all).min(100) as u32);
        if percent != told {
            told = percent;
            say(percent);
        }
    }
    if all.is_some_and(|all| all != out.len() as u64) {
        return Err(failed("it is not complete".into()));
    }
    Ok(out)
}

/// One file out of a zip file; None: it is not there, or something is damaged.
fn unpack(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    let two = |at: usize| Some(usize::from(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?)));
    let four = |at: usize| Some(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?));
    // The list of all files is at the end.
    let from = zip.len().saturating_sub(22 + 0xFFFF);
    let end = from + zip[from..].windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let mut entry = four(end + 16)? as usize;
    for _ in 0..two(end + 10)? {
        let length = two(entry + 28)?;
        if zip.get(entry + 46..entry + 46 + length)? != name.as_bytes() {
            entry += 46 + length + two(entry + 30)? + two(entry + 32)?;
            continue;
        }
        let (sum, packed, size) =
            (four(entry + 16)?, four(entry + 20)? as usize, u64::from(four(entry + 24)?));
        // Before the content there is a second head, with a name and more of any length.
        let head = four(entry + 42)? as usize;
        let at = head + 30 + two(head + 26)? + two(head + 28)?;
        let content = zip.get(at..at + packed)?;
        let mut out = Vec::new();
        match two(entry + 10)? {
            0 => out.extend(content),
            // (Never more than it should be.)
            8 if size <= MOST => {
                flate2::read::DeflateDecoder::new(content).take(size + 1).read_to_end(&mut out).ok()?;
            }
            _ => return None,
        }
        let mut own = flate2::Crc::new();
        own.update(&out);
        return (out.len() as u64 == size && own.sum() == sum).then_some(out);
    }
    None
}

/// The rules of the script: no historical places and no parts of towns (but in Australia, where they are the towns). `rr`: how
/// far the town reaches, made of the number of people, as the square of degrees.
fn make(file: &Path, towns: &[u8], regions: &[u8], countries: &[u8], stop: &AtomicBool) -> Result<(), Ended> {
    let mut db = Connection::open(file).map_err(why)?;
    db.execute_batch(
        "PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;
         CREATE TABLE places (lat REAL, lon REAL, name TEXT, cc TEXT, a1 TEXT, pop INTEGER, rr REAL);
         CREATE TABLE admin1 (code TEXT PRIMARY KEY, name TEXT);
         CREATE TABLE countries (cc TEXT PRIMARY KEY, name TEXT);",
    )
    .map_err(why)?;
    let (towns, regions, countries) = (
        String::from_utf8_lossy(towns),
        String::from_utf8_lossy(regions),
        String::from_utf8_lossy(countries),
    );
    let all = db.transaction().map_err(why)?;
    let mut count = 0usize;
    {
        let mut put = all.prepare("INSERT INTO places VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)").map_err(why)?;
        for line in towns.lines() {
            if count.is_multiple_of(4096) && stop.load(Ordering::Relaxed) {
                return Err(None);
            }
            let part: Vec<&str> = line.split('\t').collect();
            let (Some(kind), Some(country), Some(region), Some(people)) =
                (part.get(7), part.get(8), part.get(10), part.get(14))
            else {
                continue;
            };
            let (Ok(lat), Ok(lon)) = (part[4].parse::<f64>(), part[5].parse::<f64>()) else { continue };
            if *kind == "PPLH" || (*kind == "PPLX" && *country != "AU") {
                continue;
            }
            let people = people.parse::<f64>().unwrap_or(0.0);
            let reach = (0.5 + 0.012 * people.sqrt()).min(25.0) / 111.32;
            put.execute(params![lat, lon, part[1], country, region, people as i64, reach * reach])
                .map_err(why)?;
            count += 1;
        }
        let mut put = all.prepare("INSERT OR IGNORE INTO admin1 VALUES (?1, ?2)").map_err(why)?;
        for (code, name) in regions.lines().filter_map(|line| line.split_once('\t')) {
            put.execute([code, name.split('\t').next().unwrap_or(name)]).map_err(why)?;
        }
        let mut put = all.prepare("INSERT OR IGNORE INTO countries VALUES (?1, ?2)").map_err(why)?;
        for line in countries.lines().filter(|line| !line.starts_with('#')) {
            let part: Vec<&str> = line.split('\t').collect();
            if let (Some(code), Some(name)) = (part.first(), part.get(4)) {
                put.execute([code, name]).map_err(why)?;
            }
        }
    }
    if count == 0 {
        return Err(why("there are no places in it"));
    }
    all.commit().map_err(why)?;
    db.execute_batch("CREATE INDEX places_lat ON places (lat);").map_err(why)
}

/// Pictures that have coordinates but no name yet. When photo-describe is writing just now: none, they come with the next
/// describing.
fn name_all(file: &Path, described: &Path) -> usize {
    if !described.is_file() {
        return 0;
    }
    let named = || -> Option<usize> {
        let _alone = describe::lock(described).ok()??;
        let geo = Geo::open(&[file.to_path_buf()])?;
        Store::open(described).ok()?.name_places(&geo, |_| true).ok()
    };
    named().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use std::io::Write;
    use std::sync::Mutex;

    fn zip(name: &str, content: &[u8], packed: bool) -> Vec<u8> {
        let mut own = flate2::Crc::new();
        own.update(content);
        let data = if packed {
            let mut out = flate2::write::DeflateEncoder::new(Vec::new(), Default::default());
            out.write_all(content).unwrap();
            out.finish().unwrap()
        } else {
            content.to_vec()
        };
        let two = |n: usize| (n as u16).to_le_bytes();
        let four = |n: usize| (n as u32).to_le_bytes();
        let kind = if packed { 8 } else { 0 };
        let middle =
            [&two(kind)[..], &four(0), &own.sum().to_le_bytes(), &four(data.len()), &four(content.len())]
                .concat();
        let head =
            [b"PK\x03\x04", &two(20)[..], &two(0), &middle, &two(name.len()), &two(0), name.as_bytes()]
                .concat();
        let entry =
            [b"PK\x01\x02", &two(20)[..], &two(20), &two(0), &middle, &two(name.len()), &[0; 12], &four(0)];
        let entry = [&entry.concat()[..], name.as_bytes()].concat();
        let start = head.len() + data.len();
        let end = [b"PK\x05\x06", &[0; 4][..], &two(1), &two(1), &four(entry.len()), &four(start), &two(0)]
            .concat();
        [head, data, entry, end].concat()
    }

    fn town(
        name: &str,
        lat: &str,
        lon: &str,
        kind: &str,
        country: &str,
        region: &str,
        people: &str,
    ) -> String {
        ["1", name, name, "", lat, lon, "P", kind, country, "", region, "", "", "", people, "", "", "", ""]
            .join("\t")
    }

    /// Gives these files, one after the other, whatever is asked for.
    fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (name, content) in files {
                let (mut stream, _) = listener.accept().unwrap();
                let mut asked = [0; 4096];
                let read = stream.read(&mut asked).unwrap();
                let right = String::from_utf8_lossy(&asked[..read]).starts_with(&format!("GET /{name} "));
                let status = if right { "200 OK" } else { "404 Not Found" };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    content.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                let _ = stream.write_all(&content);
            }
        });
        url
    }

    fn files(packed: bool) -> Vec<(&'static str, Vec<u8>)> {
        let towns = [
            town("Erfurt", "50.98", "11.03", "PPLA", "DE", "15", "213835"),
            town("O'Nöda", "51.03", "11.09", "PPL", "DE", "15", "800"),
            town("Old", "51.03", "11.09", "PPLH", "DE", "15", "800"),
            town("Part", "50.98", "11.03", "PPLX", "DE", "15", "800"),
            town("Sydney Part", "-33.8", "151.2", "PPLX", "AU", "02", "9000"),
            "nonsense".into(),
        ]
        .join("\n");
        vec![
            ("admin1CodesASCII.txt", "DE.15\tThuringia\tThuringia\t2822542\n".into()),
            ("countryInfo.txt", "# ISO\n#x\ty\nDE\tDEU\t276\tGM\tGermany\tBerlin\n".into()),
            ("cities500.zip", zip("cities500.txt", towns.as_bytes(), packed)),
        ]
    }

    fn steps(url: &str, file: &Path, described: &Path, stop: bool) -> Vec<Step> {
        let all = Mutex::new(Vec::new());
        run(url, file, described, &AtomicBool::new(stop), &|step| all.lock().unwrap().push(step));
        all.into_inner().unwrap()
    }

    #[test]
    fn it_is_loaded_and_made_as_the_script_does() {
        let dir = Temp::new();
        let file = dir.path("own/geo/geo.db");
        for packed in [false, true] {
            let all = steps(&serve(files(packed)), &file, &dir.path("no.db"), false);
            assert_eq!(all, [Step::Loading(0), Step::Loading(100), Step::Making, Step::Ready(0)]);
        }
        let db = Connection::open(&file).unwrap();
        let mut names = db.prepare("SELECT name || ' ' || pop FROM places ORDER BY name").unwrap();
        let names: Vec<String> = names.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(names, ["Erfurt 213835", "O'Nöda 800", "Sydney Part 9000"]);
        let geo = Geo::open(std::slice::from_ref(&file)).unwrap();
        // At the edge of the large town, although the village is nearer.
        let place = geo.find(51.01, 11.065).unwrap();
        assert_eq!((place.name.as_str(), place.region.as_str()), ("Erfurt", "Thuringia"));
        assert_eq!((place.country.as_str(), place.code.as_str()), ("Germany", "DE"));
        assert_eq!(dir.all(), ["own/geo/geo.db"], "nothing is left lying about");
    }

    #[test]
    fn what_goes_wrong_leaves_the_old_one() {
        let dir = Temp::new();
        let file = dir.file("geo/geo.db", b"old");
        let last = |files: Vec<(&'static str, Vec<u8>)>| {
            steps(&serve(files), &file, &dir.path("no.db"), false).pop().unwrap()
        };
        let failed = |step: Step, text: &str| {
            assert!(matches!(&step, Step::Failed(error) if error.contains(text)), "{step:?}");
            assert_eq!(std::fs::read(&file).unwrap(), b"old");
            assert_eq!(dir.all(), ["geo/geo.db"]);
        };
        failed(last(vec![("another.txt", vec![])]), "404");
        let mut damaged = files(true);
        let middle = damaged[2].1.len() / 3;
        damaged[2].1[middle] ^= 0x55;
        failed(last(damaged), "damaged");
        let mut empty = files(false);
        empty[2].1 = zip("cities500.txt", b"nothing", false);
        failed(last(empty), "no places");
        assert_eq!(steps(&serve(files(true)), &file, &dir.path("no.db"), true).pop(), Some(Step::Stopped));
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        // Nobody is there at all.
        let nobody = steps("http://127.0.0.1:9", &file, &dir.path("no.db"), false).pop().unwrap();
        assert!(matches!(nobody, Step::Failed(_)));
    }

    #[test]
    fn it_goes_to_photo_describe_when_that_is_there() {
        let dir = Temp::new();
        let own = dir.path("own/geo");
        // (Whether this computer has the script is not known here.)
        let target = target(&own);
        assert!(target.ends_with("geo/geo.db") && geo::usual(&own).contains(&target));
    }
}
