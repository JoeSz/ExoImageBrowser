// The window that says what this program is. Whether there is a newer version is only asked when the user presses the button:
// GitHub gets nothing but the question.

use super::work::News;
use super::{language, App, Tr};
use crate::start;
use slint::ComponentHandle;
use std::path::Path;
use std::time::Duration;

pub const PAGE: &str = env!("CARGO_PKG_REPOSITORY");
const VERSION: &str = env!("CARGO_PKG_VERSION");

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
        ui.set_about_open(true);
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

#[cfg(test)]
mod tests {
    use super::*;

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
