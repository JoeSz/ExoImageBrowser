// The calendar: which pictures were taken on which day. The extension "calendar" counts them and chooses the best one of each day; the
// pictures come from the index (src/index/shots.rs), the window is ui/calendar.slint.

use super::views::{model, small};
use super::work::News;
use super::{App, CalendarCell, CalendarRow, Tr};
use crate::index::query::Field;
use crate::index::shots::Shot;
use crate::index::words::{Language, Named, MONTHS};
use crate::plugins::{self, CALENDAR};
use chrono::{Datelike, Local, NaiveDate};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

/// So many small pictures of the chosen day.
const STRIP: usize = 14;

/// Of a day or a month: how many, and the best one (its place among the shots).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub count: usize,
    pub best: usize,
}

/// "2024-07-15" and "2024-07".
pub type Days = BTreeMap<String, Counted>;

#[derive(Default)]
pub struct Calendar {
    year: i32,
    month: u32,
    whole_year: bool,
    /// A day, or a month of the whole year; 0: none.
    chosen: u32,
    days: Days,
    undated: usize,
}

fn read(answer: &Value) -> Days {
    let one = |one: &Value| {
        let number = |name: &str| one[name].as_u64().map(|number| number as usize);
        Some((one["day"].as_str()?.to_string(), Counted { count: number("count")?, best: number("best")? }))
    };
    answer.as_array().into_iter().flatten().filter_map(one).collect()
}

/// Asks the extension, once by days and once by months. Waits.
pub fn count(shots: &[Shot]) -> Result<Days, String> {
    let pictures: Vec<Value> =
        shots.iter().map(|shot| json!([shot.taken, shot.stars, shot.quality, shot.pixels])).collect();
    let pictures = Value::from(pictures).to_string();
    let mut all = Days::new();
    for by in ["day", "month"] {
        let set = vec![("by", by.to_string()), ("pictures", pictures.clone())];
        all.append(&mut read(&plugins::order(CALENDAR, "days", set, Arc::default(), None)?));
    }
    Ok(all)
}

/// How many empty places stand before the first day of the month (the week begins on Monday), and how many days it has.
fn shape(year: i32, month: u32) -> (usize, u32) {
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    let days = first.zip(next).map_or(30, |(first, next)| (next - first).num_days() as u32);
    (first.map_or(0, |first| first.weekday().num_days_from_monday() as usize), days)
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// "July 2024", "2024. július", "Juli 2024".
fn month_of(language: Language, name: &str, year: i32) -> String {
    match language {
        Language::Hu => format!("{year}. {name}"),
        _ => format!("{} {year}", capital(name)),
    }
}

/// "15 July 2024", "2024. július 15.", "15. Juli 2024".
fn day_of(language: Language, name: &str, year: i32, day: u32) -> String {
    match language {
        Language::Hu => format!("{year}. {name} {day}."),
        Language::De => format!("{day}. {name} {year}"),
        _ => format!("{day} {} {year}", capital(name)),
    }
}

impl App {
    fn month_name(&self, month: u32) -> String {
        let place = self.language() as usize;
        MONTHS.get(month.clamp(1, 12) as usize - 1).map_or("", |(_, names): &Named| names[place]).to_string()
    }

    pub(super) fn days_counted(self: &Rc<App>, days: Result<Days, String>) {
        let days = match days {
            Ok(days) => days,
            Err(why) => return self.view_trouble(&why),
        };
        {
            let views = &mut *self.views.borrow_mut();
            let calendar = &mut views.calendar;
            let dated: usize = days.iter().filter(|(day, _)| day.len() == 7).map(|(_, one)| one.count).sum();
            calendar.undated = views.shots.len() - dated.min(views.shots.len());
            calendar.days = days;
            if calendar.year == 0 {
                // It opens where the newest pictures are.
                let last = calendar.days.keys().rev().find(|day| day.len() == 7);
                let numbers = last.and_then(|day| Some((day[..4].parse().ok()?, day[5..].parse().ok()?)));
                let today = Local::now();
                (calendar.year, calendar.month) = numbers.unwrap_or((today.year(), today.month()));
            }
        }
        self.show_calendar();
    }

    /// What stands in the cells, and the pictures that are needed for it.
    pub(super) fn show_calendar(&self) {
        let ui = self.ui();
        let language = self.language();
        let views = &mut *self.views.borrow_mut();
        let strip = self.chosen_shots(&views.shots, &views.calendar);
        let calendar = &views.calendar;
        let (year, month) = (calendar.year, calendar.month);
        let months: Vec<Option<Counted>> =
            (1..=12).map(|month| calendar.days.get(&format!("{year:04}-{month:02}")).copied()).collect();
        let most = months.iter().flatten().map(|one| one.count).max().unwrap_or(1);
        let count = |one: &Option<Counted>| one.map_or(0, |one| one.count as i32);
        let rows = months.iter().zip(1..).map(|(one, month)| CalendarRow {
            name: capital(&self.month_name(month as u32)).into(),
            month,
            count: count(one),
            part: count(one) as f32 / most as f32,
        });
        let (cells, wanted): (Vec<_>, Vec<_>) = if calendar.whole_year {
            months.iter().zip(1..).map(|(one, month)| ((month, false), *one)).unzip()
        } else {
            let (empty, days) = shape(year, month);
            let today = Local::now().date_naive();
            let day = |day: u32| {
                let is_today = NaiveDate::from_ymd_opt(year, month, day) == Some(today);
                (
                    (day as i32, is_today),
                    calendar.days.get(&format!("{year:04}-{month:02}-{day:02}")).copied(),
                )
            };
            std::iter::repeat_n(((0, false), None), empty).chain((1..=days).map(day)).unzip()
        };
        let files: Vec<usize> = wanted.iter().flatten().map(|one| one.best).collect();
        let count_of_strip = strip.len();
        views.want(files.iter().copied().chain(strip).collect());
        let calendar = &views.calendar;
        let mut next = 0;
        let cells = cells.into_iter().zip(&wanted).map(|((number, today), one)| {
            let picture = one.map(|_| {
                next += 1;
                small(&views.loader, next - 1)
            });
            CalendarCell { number, today, count: count(one), picture: picture.unwrap_or_default() }
        });
        ui.set_calendar_cells(model(cells.collect()));
        ui.set_calendar_months(model(rows.collect()));
        ui.set_calendar_month_names(model(
            (1..=12).map(|month| capital(&self.month_name(month)).into()).collect(),
        ));
        ui.set_calendar_whole_year(calendar.whole_year);
        ui.set_calendar_month(month as i32);
        ui.set_calendar_year(year.to_string().into());
        ui.set_calendar_year_count(months.iter().map(count).sum());
        ui.set_calendar_undated(calendar.undated as i32);
        let tr = ui.global::<Tr>();
        let title = if calendar.whole_year {
            year.to_string()
        } else {
            month_of(language, &self.month_name(month), year)
        };
        ui.set_calendar_title(title.into());
        ui.set_calendar_chosen(calendar.chosen as i32);
        let chosen_title = match calendar.chosen {
            0 => String::new(),
            chosen if calendar.whole_year => month_of(language, &self.month_name(chosen), year),
            chosen => day_of(language, &self.month_name(month), year, chosen),
        };
        ui.set_calendar_chosen_title(chosen_title.into());
        let shown = (0..count_of_strip).map(|place| small(&views.loader, files.len() + place));
        ui.set_calendar_strip(model(shown.collect()));
        ui.set_calendar_message(if views.read && views.shots.is_empty() {
            tr.invoke_nothing_in_index()
        } else {
            "".into()
        });
    }

    /// The first pictures of the chosen day (month), by their time.
    fn chosen_shots(&self, shots: &[Shot], calendar: &Calendar) -> Vec<usize> {
        let Some(day) = chosen_day(calendar) else { return vec![] };
        // (As the camera writes it, or a file.)
        let fits = |taken: &str| {
            taken.get(..day.len()).is_some_and(|start| start.replace([':', '.', '/'], "-") == day)
        };
        let mut all: Vec<usize> =
            (0..shots.len()).filter(|place| shots[*place].taken.as_deref().is_some_and(fits)).collect();
        all.sort_by(|a, b| shots[*a].taken.cmp(&shots[*b].taken));
        all.truncate(STRIP);
        all
    }

    pub(super) fn calendar_act(self: &Rc<App>, what: &str) {
        {
            let calendar = &mut self.views.borrow_mut().calendar;
            let by = if what == "calendar-back" { -1 } else { 1 };
            match what {
                "calendar-back" | "calendar-forward" if calendar.whole_year => calendar.year += by,
                "calendar-back" | "calendar-forward" => {
                    let months = calendar.year * 12 + calendar.month as i32 - 1 + by;
                    (calendar.year, calendar.month) =
                        (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
                }
                "calendar-year" => calendar.whole_year = !calendar.whole_year,
                _ => {}
            }
            if what != "calendar-open" {
                calendar.chosen = 0;
            }
        }
        if what == "calendar-open" {
            let day = chosen_day(&self.views.borrow().calendar);
            return day.into_iter().for_each(|day| self.leave_page(Field::Date, &day));
        }
        self.show_calendar();
    }

    pub(super) fn calendar_month(&self, month: i32) {
        {
            let calendar = &mut self.views.borrow_mut().calendar;
            (calendar.month, calendar.whole_year, calendar.chosen) = (month.clamp(1, 12) as u32, false, 0);
        }
        self.show_calendar();
    }

    pub(super) fn calendar_cell(&self, number: i32) {
        self.views.borrow_mut().calendar.chosen = number.max(0) as u32;
        self.show_calendar();
    }

    pub(super) fn calendar_strip(self: &Rc<App>, index: i32) {
        let shot = {
            let views = self.views.borrow();
            self.chosen_shots(&views.shots, &views.calendar).get(index.max(0) as usize).copied()
        };
        self.open_shot(shot);
    }

    pub(super) fn count_days(&self) {
        let (tell, shots) = (self.tell.clone(), self.views.borrow().shots.clone());
        std::thread::spawn(move || tell.tell(News::Days(count(&shots))));
    }
}

/// "2024-07-15", or "2024-07" in a whole year.
fn chosen_day(calendar: &Calendar) -> Option<String> {
    let (year, month, chosen) = (calendar.year, calendar.month, calendar.chosen);
    match (chosen, calendar.whole_year) {
        (0, _) => None,
        (chosen, true) => Some(format!("{year:04}-{chosen:02}")),
        (chosen, false) => Some(format!("{year:04}-{month:02}-{chosen:02}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_of_a_month() {
        // July 2024 began on a Monday; February 2024 on a Thursday, with 29 days; December goes over into the next year.
        assert_eq!((shape(2024, 7), shape(2024, 2), shape(2024, 12)), ((0, 31), (3, 29), (6, 31)));
        assert_eq!(
            (capital("július"), capital("április"), capital("")),
            ("Július".into(), "Április".into(), String::new())
        );
    }

    #[test]
    fn titles() {
        use Language::*;
        assert_eq!([Hu, De, En].map(|l| MONTHS[6].1[l as usize]), ["július", "Juli", "july"]);
        assert_eq!(month_of(Hu, "július", 2024), "2024. július");
        assert_eq!(month_of(En, "july", 2024), "July 2024");
        assert_eq!(day_of(Hu, "július", 2024, 5), "2024. július 5.");
        assert_eq!(day_of(De, "Juli", 2024, 5), "5. Juli 2024");
    }

    #[test]
    fn what_is_chosen() {
        let mut calendar = Calendar { year: 2024, month: 7, ..Calendar::default() };
        assert_eq!(chosen_day(&calendar), None);
        calendar.chosen = 5;
        assert_eq!(chosen_day(&calendar).as_deref(), Some("2024-07-05"));
        calendar.whole_year = true;
        assert_eq!(chosen_day(&calendar).as_deref(), Some("2024-05"));
        let days = read(&json!([{ "day": "2024-07-05", "count": 3, "best": 7 }, { "day": 5 }]));
        assert_eq!(
            days.into_iter().collect::<Vec<_>>(),
            [("2024-07-05".into(), Counted { count: 3, best: 7 })]
        );
    }
}
