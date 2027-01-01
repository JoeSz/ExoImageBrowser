// The window that says what this program is. Whether there is a newer version is only asked when the user presses the button:
// GitHub gets nothing but the question. On top a penguin tidies up, and the logo is written as with a pen (ui/about_scene.slint).

use super::work::News;
use super::{language, App, Tr};
use crate::start;
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const PAGE: &str = env!("CARGO_PKG_REPOSITORY");
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Joe's logo: one line. (The same as in ExoImageViewer and ExoMotion.)
const LOGO: &str = include_str!("../../ui/icons/joeszalai.svg");
/// The pen waits until the large photo hangs in its place, and then needs so long.
const WAITS: Duration = Duration::from_millis(1500);
const WRITES: Duration = Duration::from_millis(3000);

thread_local! {
    static PEN: slint::Timer = slint::Timer::default();
}

/// "1.2.3" or "v1.2.3" as numbers.
fn numbers(version: &str) -> Option<Vec<u32>> {
    version.trim().trim_start_matches('v').split('.').map(|part| part.parse().ok()).collect()
}

fn is_newer(there: &str, own: &str) -> bool {
    numbers(there).zip(numbers(own)).is_some_and(|(there, own)| there > own)
}

/// The version of the last release. `page`: where the project is.
fn newest(page: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("ExoImageBrowser")
        .build()
        .into();
    let address = page.replacen("https://github.com/", "https://api.github.com/repos/", 1);
    let answer = agent.get(format!("{address}/releases/latest")).call().map_err(|error| error.to_string())?;
    let text = answer.into_body().read_to_string().map_err(|error| error.to_string())?;
    let about: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let version = about["tag_name"].as_str().map(|tag| tag.trim_start_matches('v').to_string());
    version.filter(|version| numbers(version).is_some()).ok_or_else(|| "?".into())
}

impl App {
    pub(super) fn open_about(&self) {
        let ui = self.ui();
        ui.set_program_version(VERSION.into());
        ui.set_program_page(PAGE.into());
        ui.set_version_news("".into());
        ui.set_version_newer(false);
        self.wipe_logo();
        ui.set_about_open(true);
    }

    pub(super) fn wipe_logo(&self) {
        PEN.with(slint::Timer::stop);
        self.ui().set_about_logo("".into());
    }

    /// The line grows from its start to its end; the timer ends with the window.
    pub(super) fn write_logo(self: &Rc<App>) {
        let (line, started, weak) = (logo_line(LOGO), Instant::now(), Rc::downgrade(self));
        PEN.with(|pen| {
            pen.start(slint::TimerMode::Repeated, Duration::from_millis(33), move || {
                let gone = started.elapsed().saturating_sub(WAITS);
                let part = (gone.as_secs_f64() / WRITES.as_secs_f64()).min(1.0);
                let ui = weak.upgrade().and_then(|app| app.ui.upgrade()).filter(|ui| ui.get_about_open());
                if let Some(ui) = ui.as_ref().filter(|_| part > 0.0) {
                    // Slow at both ends, as a hand does it.
                    ui.set_about_logo(drawn(&line, part * part * (3.0 - 2.0 * part)).into());
                }
                if ui.is_none() || part >= 1.0 {
                    PEN.with(slint::Timer::stop);
                }
            });
        });
    }

    pub(super) fn about_act(&self, what: &str) {
        let page = match what {
            "check" => {
                if !self.ui().get_version_checking() {
                    self.ui().set_version_checking(true);
                    let tell = self.tell.clone();
                    std::thread::spawn(move || tell.tell(News::Version(newest(PAGE))));
                }
                return;
            }
            "guide" => {
                let language = language(self.st.borrow().settings.language.as_deref());
                format!("{PAGE}/blob/main/docs/guide/{language}.md")
            }
            "releases" => format!("{PAGE}/releases/latest"),
            _ => PAGE.to_string(),
        };
        // (The system opens an address in the browser of the user.)
        self.started(start::open(Path::new(&page)), &page);
    }

    pub(super) fn version_told(&self, there: Result<String, String>) {
        let ui = self.ui();
        let tr = ui.global::<Tr>();
        ui.set_version_checking(false);
        let newer = there.as_ref().is_ok_and(|there| is_newer(there, VERSION));
        ui.set_version_newer(newer);
        ui.set_version_news(match there {
            Ok(there) if newer => tr.invoke_version_there(there.into()),
            Ok(_) => tr.invoke_version_newest(),
            Err(why) => tr.invoke_version_unknown(why.into()),
        });
    }
}

/// The points along the path of the logo ("M x,y C x1,y1 x2,y2 x,y …").
fn logo_line(svg: &str) -> Vec<(f64, f64)> {
    let path = svg.split(" d=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default();
    let numbers: Vec<f64> = path
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|number| number.parse().ok())
        .collect();
    let (points, _) = numbers.as_chunks::<2>();
    let Some((start, curves)) = points.split_first() else { return Vec::new() };
    let mut line = vec![(start[0], start[1])];
    let mut from = *start;
    for [a, b, to] in curves.as_chunks::<3>().0 {
        for step in 1..=24 {
            let t = f64::from(step) / 24.0;
            let u = 1.0 - t;
            let at = |i: usize| {
                u * u * u * from[i] + 3.0 * u * u * t * a[i] + 3.0 * u * t * t * b[i] + t * t * t * to[i]
            };
            line.push((at(0), at(1)));
        }
        from = *to;
    }
    line
}

/// The first `part` (0..1) of the line, measured along it, as commands for a path.
fn drawn(line: &[(f64, f64)], part: f64) -> String {
    let length = |pair: &[(f64, f64)]| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
    let mut left = line.windows(2).map(length).sum::<f64>() * part;
    let Some(first) = line.first() else { return String::new() };
    let mut commands = format!("M {:.1} {:.1}", first.0, first.1);
    for pair in line.windows(2) {
        let long = length(pair);
        if left <= 0.0 {
            break;
        }
        let share = if long > left { left / long } else { 1.0 };
        let (x, y) =
            (pair[0].0 + (pair[1].0 - pair[0].0) * share, pair[0].1 + (pair[1].1 - pair[0].1) * share);
        commands.push_str(&format!(" L {x:.1} {y:.1}"));
        left -= long;
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_grows_to_its_end() {
        let line = logo_line(LOGO);
        assert_eq!(line.first(), Some(&(-180.0, 139.25)));
        assert_eq!(line.last(), Some(&(169.25, 254.75)));
        assert!(line.len() > 400 && line.iter().all(|p| p.0.abs() < 333.0 && p.1.abs() < 272.0));
        assert_eq!(drawn(&line, 0.0), "M -180.0 139.2");
        assert!(drawn(&line, 0.4).len() < drawn(&line, 0.6).len());
        assert!(drawn(&line, 1.0).ends_with(" 254.8"));
        assert!(logo_line("").is_empty() && drawn(&[], 1.0).is_empty());
    }

    #[test]
    fn versions() {
        assert!(
            is_newer("v0.20.0", "0.19.9") && is_newer("0.19.10", "0.19.9") && is_newer("1.0.0", "0.99.0")
        );
        assert!(
            !is_newer("0.19.1", "0.19.1") && !is_newer("0.18.0", "0.19.0") && !is_newer("latest", "0.1.0")
        );
        assert!(numbers(VERSION).is_some() && PAGE.starts_with("https://github.com/"));
        assert!(newest("http://127.0.0.1:9").is_err());
    }
}
