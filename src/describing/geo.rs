// The name of a place from its coordinates, without the internet: from the database that this program (geo_load.rs) or
// `photo-describe --geo-setup` has made of the data of GeoNames (https://www.geonames.org, CC BY 4.0). The rules are those of the script (40-geo.sh).

use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::path::{Path, PathBuf};

/// No town within so many kilometres: no name.
const FARTHEST: f64 = 25.0;

/// Countries in Hungarian and German, as in the script; "" and the others stay in English.
const COUNTRIES: &[(&str, &str, &str)] = &[
    ("AL", "Albánia", ""),
    ("AT", "Ausztria", "Österreich"),
    ("BA", "Bosznia-Hercegovina", ""),
    ("BE", "Belgium", ""),
    ("BG", "Bulgária", ""),
    ("CA", "Kanada", ""),
    ("CH", "Svájc", "Schweiz"),
    ("CN", "Kína", ""),
    ("CY", "Ciprus", ""),
    ("CZ", "Csehország", "Tschechien"),
    ("DE", "Németország", "Deutschland"),
    ("DK", "Dánia", ""),
    ("EE", "Észtország", ""),
    ("EG", "Egyiptom", ""),
    ("ES", "Spanyolország", "Spanien"),
    ("FI", "Finnország", ""),
    ("FR", "Franciaország", "Frankreich"),
    ("GB", "Egyesült Királyság", ""),
    ("GR", "Görögország", "Griechenland"),
    ("HR", "Horvátország", "Kroatien"),
    ("HU", "Magyarország", "Ungarn"),
    ("IE", "Írország", ""),
    ("IS", "Izland", ""),
    ("IT", "Olaszország", "Italien"),
    ("JP", "Japán", ""),
    ("LT", "Litvánia", ""),
    ("LU", "Luxemburg", ""),
    ("LV", "Lettország", ""),
    ("ME", "Montenegró", ""),
    ("MK", "Észak-Macedónia", ""),
    ("MT", "Málta", ""),
    ("NL", "Hollandia", "Niederlande"),
    ("NO", "Norvégia", ""),
    ("PL", "Lengyelország", "Polen"),
    ("PT", "Portugália", ""),
    ("RO", "Románia", ""),
    ("RS", "Szerbia", ""),
    ("SE", "Svédország", ""),
    ("SI", "Szlovénia", ""),
    ("SK", "Szlovákia", ""),
    ("TN", "Tunézia", ""),
    ("TR", "Törökország", ""),
    ("UA", "Ukrajna", ""),
    ("US", "Egyesült Államok", ""),
];

/// The name of a country in the language of a description.
pub fn country<'a>(code: &str, english: &'a str, language: &str) -> &'a str {
    let known = COUNTRIES.iter().find(|(known, _, _)| *known == code);
    let name = known.map_or("", |(_, hu, de)| match language {
        "hu" => hu,
        "de" => de,
        _ => "",
    });
    if name.is_empty() {
        english
    } else {
        name
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub region: String,
    pub country: String,
    /// "HU"
    pub code: String,
}

/// A town for the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub lat: f64,
    pub lon: f64,
    pub name: String,
    pub people: i64,
}

pub struct Geo {
    db: Connection,
    /// The towns have a size (made of the number of people), not only a point.
    sizes: bool,
}

/// Where the script keeps it; `own`: the folder of this program.
pub fn usual(own: &Path) -> Vec<PathBuf> {
    let mut files = vec![own.join("geo").join("geo.db")];
    if let Some(home) = std::env::home_dir() {
        let data = std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
        files.extend(
            ["joe/photo_describe", "photo_describe"]
                .map(|folder| data.join(folder).join("geo").join("geo.db")),
        );
    }
    files
}

impl Geo {
    /// The largest ones between these edges: south, west, north, east (west is larger where the map goes over the edge of the world).
    pub fn towns(&self, [south, west, north, east]: [f64; 4], most: usize) -> Vec<Town> {
        let across = if west <= east { "lon BETWEEN ?2 AND ?4" } else { "(lon >= ?2 OR lon <= ?4)" };
        // (A database without the number of people has no order: then there are no names.)
        let sql = format!(
            "SELECT lat, lon, name, pop FROM places WHERE lat BETWEEN ?1 AND ?3 AND {across} AND pop > 0 ORDER BY pop DESC, name LIMIT ?5"
        );
        let Ok(mut rows) = self.db.prepare(&sql) else { return vec![] };
        let town = |row: &rusqlite::Row| {
            Ok(Town { lat: row.get(0)?, lon: row.get(1)?, name: row.get(2)?, people: row.get(3)? })
        };
        let towns = rows.query_map(params![south, west, north, east, most as i64], town);
        towns.map(|towns| towns.flatten().collect()).unwrap_or_default()
    }

    pub fn open(files: &[PathBuf]) -> Option<Geo> {
        let file = files.iter().find(|file| file.is_file())?;
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        db.prepare("SELECT lat, lon, name, cc, a1 FROM places LIMIT 0").ok()?;
        let sizes = db.prepare("SELECT rr FROM places LIMIT 0").is_ok();
        Some(Geo { db, sizes })
    }

    /// A town whose size reaches there, the one that is nearest for its size; otherwise simply the nearest one. (GeoNames has
    /// only one point for every town: at the edge of a large one that of the next village is nearer.)
    pub fn find(&self, lat: f64, lon: f64) -> Option<Place> {
        let narrow = lat.to_radians().cos().max(0.05);
        let high = FARTHEST / 111.32;
        let wide = high / narrow;
        let far = "((p.lat - ?1) * (p.lat - ?1) + (p.lon - ?2) * (p.lon - ?2) * ?3)";
        let order = if self.sizes {
            format!("({far} <= p.rr) DESC, CASE WHEN {far} <= p.rr THEN {far} / p.rr ELSE {far} END")
        } else {
            far.to_string()
        };
        let sql = format!(
            "SELECT p.name, coalesce(a.name, ''), coalesce(c.name, ''), p.cc FROM places p
             LEFT JOIN admin1 a ON a.code = p.cc || '.' || p.a1 LEFT JOIN countries c ON c.cc = p.cc
             WHERE p.lat BETWEEN ?1 - ?4 AND ?1 + ?4 AND p.lon BETWEEN ?2 - ?5 AND ?2 + ?5 AND {far} <= ?4 * ?4
             ORDER BY {order} LIMIT 1"
        );
        let place = |row: &rusqlite::Row| {
            Ok(Place { name: row.get(0)?, region: row.get(1)?, country: row.get(2)?, code: row.get(3)? })
        };
        self.db.query_row(&sql, params![lat, lon, narrow * narrow, high, wide], place).optional().ok()?
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// A large town with a village at its edge, and one far away.
    pub fn small(dir: &Temp) -> PathBuf {
        let file = dir.path("geo.db");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(
            "CREATE TABLE places (lat REAL, lon REAL, name TEXT, cc TEXT, a1 TEXT, pop INTEGER, rr REAL);
             CREATE TABLE admin1 (code TEXT PRIMARY KEY, name TEXT);
             CREATE TABLE countries (cc TEXT PRIMARY KEY, name TEXT);
             INSERT INTO places VALUES (50.98, 11.03, 'Erfurt', 'DE', '15', 200000, 0.0028), (51.03, 11.09, 'Nöda', 'DE', '15', 800, 0.00005),
                 (46.90, 18.05, 'Siófok', 'HU', '17', 25000, 0.0005);
             INSERT INTO admin1 VALUES ('DE.15', 'Thuringia'), ('HU.17', 'Somogy');
             INSERT INTO countries VALUES ('DE', 'Germany'), ('HU', 'Hungary');",
        )
        .unwrap();
        file
    }

    #[test]
    fn countries_in_the_language_of_the_text() {
        let name = |language| country("HU", "Hungary", language);
        assert_eq!(
            [name("hu"), name("de"), name("en"), name("")],
            ["Magyarország", "Ungarn", "Hungary", "Hungary"]
        );
        assert_eq!((country("BR", "Brazil", "hu"), country("RO", "Romania", "de")), ("Brazil", "Romania"));
    }

    #[test]
    fn towns_and_the_sea() {
        let dir = Temp::new();
        let geo = Geo::open(&[dir.path("nothing.db"), small(&dir)]).unwrap();
        let name = |lat, lon| geo.find(lat, lon).map(|place| place.name).unwrap_or_default();
        // At the edge of the town, nearer to the point of the village.
        assert_eq!(name(51.01, 11.065), "Erfurt");
        assert_eq!(name(51.0299, 11.0899), "Nöda");
        assert_eq!(name(40.0, -40.0), "");
        let siofok = geo.find(46.9076, 18.0465).unwrap();
        assert_eq!(
            (siofok.region.as_str(), siofok.country.as_str(), siofok.code.as_str()),
            ("Somogy", "Hungary", "HU")
        );
        let towns = |edges| geo.towns(edges, 2).into_iter().map(|town| town.name).collect::<Vec<_>>();
        assert_eq!(towns([45.0, 10.0, 55.0, 20.0]), ["Erfurt", "Siófok"], "the largest ones");
        assert_eq!(towns([45.0, 17.0, 55.0, 12.0]), ["Erfurt", "Siófok"], "over the edge of the world");
        assert_eq!(towns([0.0, 0.0, 1.0, 1.0]), [""; 0]);
    }
}
