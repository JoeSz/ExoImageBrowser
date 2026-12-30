// The pictures of each day, and the best one of them. A plugin of ExoImageBrowser; the program draws the calendar.
//
// The settings of the order "days":
//   by          "day", or "month" (for a whole year)
//   pictures    a list, each one [taken, stars, quality, pixels]: "2024:07:15 14:03:22" or "2024-07-15…", 0 to 5, 0 to 3 (0: nobody has
//               judged it), width times height. Those without a day are left out.
// The answer, by day: [{"day":"2024-07-15","count":48,"best":12}, …]; `best` is a place in the list. With "month": "2024-07".

// Windows: no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../../../ExoImageViewer/crates/exoimage-core/src/plugins/messages.rs"]
#[allow(dead_code)]
mod messages;

use std::collections::BTreeMap;
use std::io::BufRead;

use messages::{say, unpack, ActionNews, ActionOrder};
use serde_json::{json, Value};

type Picture = (Option<String>, u8, u8, u64);

/// "2024-07-15" out of what a camera or a file says; None: no real day.
fn day(taken: &str) -> Option<String> {
    let numbers =
        [taken.get(0..4)?, taken.get(5..7)?, taken.get(8..10)?].map(|part| part.parse::<u32>().ok());
    let [Some(year), Some(month), Some(day)] = numbers else { return None };
    // (A camera whose clock was never set says "0000:00:00".)
    let real = year > 1800 && (1..=12).contains(&month) && (1..=31).contains(&day);
    let parted = [4, 7].iter().all(|at| matches!(taken.as_bytes()[*at], b':' | b'-' | b'.' | b'/'));
    (real && parted).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// The number of pictures, and the best one: what makes it so, and its place.
type Counted = (usize, (u8, u8, u64), usize);

fn days(pictures: &[Picture], by_month: bool) -> Value {
    let mut found: BTreeMap<String, Counted> = BTreeMap::new();
    for (place, (taken, stars, quality, pixels)) in pictures.iter().enumerate() {
        let Some(mut day) = taken.as_deref().and_then(day) else { continue };
        if by_month {
            day.truncate(7);
        }
        // What the user says counts most, then what a model has said, then the size. Of equal ones the first.
        let good = (*stars, *quality, *pixels);
        let one = found.entry(day).or_insert((0, good, place));
        one.0 += 1;
        if good > one.1 {
            (one.1, one.2) = (good, place);
        }
    }
    found
        .into_iter()
        .map(|(day, (count, _, best))| json!({ "day": day, "count": count, "best": best }))
        .collect()
}

fn main() {
    for line in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
        let Some(ActionOrder::Run { action, settings, .. }) = unpack(&line) else { continue };
        let get = |name: &str| settings.get(name).map(String::as_str).unwrap_or_default();
        match (action.as_str(), serde_json::from_str::<Vec<Picture>>(get("pictures"))) {
            ("days", Ok(pictures)) => {
                say(&ActionNews::Data { data: days(&pictures, get("by") == "month") });
                say(&ActionNews::Done);
            }
            ("days", Err(error)) => say(&ActionNews::Failed { reason: error.to_string(), gigabytes: None }),
            _ => say(&ActionNews::Failed { reason: "unknown action".into(), gigabytes: None }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_of_cameras_and_files() {
        assert_eq!(day("2024:07:15 14:03:22").as_deref(), Some("2024-07-15"));
        assert_eq!(day("2024-07-15T14:03").as_deref(), Some("2024-07-15"));
        for wrong in
            ["", "2024", "0000:00:00 00:00:00", "2024:13:01", "2024:07:00", "20240715 1200", "é024:07:15"]
        {
            assert_eq!(day(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_best_one_of_each_day() {
        let picture = |taken: &str, stars, quality, pixels| (Some(taken.to_string()), stars, quality, pixels);
        let all = [
            picture("2024:07:15 10:00:00", 0, 0, 12),
            picture("2024:07:15 11:00:00", 0, 3, 8),
            picture("2024:07:15 12:00:00", 2, 0, 1),
            picture("2024:07:16 12:00:00", 0, 0, 5),
            picture("2024:07:16 13:00:00", 0, 0, 5),
            (None, 5, 3, 99),
        ];
        let day = |day: &str, count: usize, best: usize| json!({ "day": day, "count": count, "best": best });
        assert_eq!(days(&all, false), json!([day("2024-07-15", 3, 2), day("2024-07-16", 2, 3)]));
        assert_eq!(days(&all, true), json!([day("2024-07", 5, 2)]));
        assert_eq!(days(&[], false), json!([]));
    }
}
