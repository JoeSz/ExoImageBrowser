// The colours of the system, for the look "System" in the list of skins.
//   Linux    what is chosen in KDE (its own files, those of the chosen global theme, or the file of the colour scheme); without it Breeze, the usual
//            look of KDE
//   Windows  the usual colours of its programs, with the accent colour that is chosen in the settings
//   macOS    the usual colours of its programs

use exocommon::skin::{Colors, Rgb};
#[cfg(any(target_os = "linux", test))]
use std::path::{Path, PathBuf};

fn made(all: [u32; 7]) -> Colors {
    let [window, text, field, button, accent, border, canvas] = all.map(|colour| Some(Rgb::from_u32(colour)));
    Colors { window, text, field, button, accent, border, canvas }
}

/// Window, text, field, button, accent, border, canvas; light and dark.
#[cfg(not(any(windows, target_os = "macos")))]
const USUAL: [[u32; 7]; 2] = [
    [0xeff0f1, 0x232629, 0xffffff, 0xfcfcfc, 0x3daee9, 0xc8cacc, 0xe3e5e7],
    [0x202326, 0xfcfcfc, 0x141618, 0x292c30, 0x3daee9, 0x4c5257, 0x141618],
];
#[cfg(windows)]
const USUAL: [[u32; 7]; 2] = [
    [0xf3f3f3, 0x1a1a1a, 0xffffff, 0xfbfbfb, 0x005fb8, 0xd6d6d6, 0xe8e8e8],
    [0x202020, 0xffffff, 0x1c1c1c, 0x2d2d2d, 0x60cdff, 0x454545, 0x161616],
];
#[cfg(target_os = "macos")]
const USUAL: [[u32; 7]; 2] = [
    [0xececec, 0x1d1d1f, 0xffffff, 0xfbfbfb, 0x007aff, 0xd1d1d6, 0xe0e0e0],
    [0x282828, 0xf5f5f7, 0x1e1e1e, 0x373737, 0x0a84ff, 0x4a4a4c, 0x181818],
];

/// Light and dark.
pub fn colours() -> [Colors; 2] {
    let usual = USUAL.map(made);
    #[cfg(windows)]
    let usual = match accent() {
        Some(accent) => usual.map(|colours| Colors { accent: Some(accent), ..colours }),
        None => usual,
    };
    #[cfg(target_os = "linux")]
    let usual = match kde() {
        Some((dark, colours)) => {
            let mut usual = usual;
            // (The other half has the accent, too.)
            usual[usize::from(!dark)].accent = colours.accent;
            usual[usize::from(dark)] = colours;
            usual
        }
        None => usual,
    };
    usual
}

/// Whether the bar with the clock is dark, for a desktop that does not tell it (the others: `exocommon::tray::on_dark`).
pub fn bar_is_dark() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    let asked = std::process::Command::new("defaults").args(["read", "-g", "AppleInterfaceStyle"]).output();
    asked.is_ok_and(|answer| answer.stdout.starts_with(b"Dark"))
}

#[cfg(target_os = "linux")]
fn kde() -> Option<(bool, Colors)> {
    colours_in(&config()?, &data())
}

/// Where KDE keeps what is chosen.
#[cfg(target_os = "linux")]
fn config() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    own.or_else(|| Some(std::env::home_dir()?.join(".config")))
}

/// Where its themes and colour schemes lie, the user's own ones first.
#[cfg(target_os = "linux")]
fn data() -> Vec<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let own = own.or_else(|| Some(std::env::home_dir()?.join(".local/share")));
    let all = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let all = if all.is_empty() { "/usr/local/share:/usr/share".to_string() } else { all };
    own.into_iter().chain(all.split(':').map(PathBuf::from)).collect()
}

/// A settings file of the user, and the same of the chosen global theme, which only counts for what is not in the first.
#[cfg(any(target_os = "linux", test))]
fn files_of(config: &Path, name: &str) -> [String; 2] {
    [config.join(name), config.join("kdedefaults").join(name)]
        .map(|file| std::fs::read_to_string(file).unwrap_or_default())
}

/// The colours of the programs.
#[cfg(any(target_os = "linux", test))]
fn colours_in(config: &Path, data: &[PathBuf]) -> Option<(bool, Colors)> {
    // (Sometimes only the name of the scheme stands there.)
    let named = |text: &str| {
        let file = format!("color-schemes/{}.colors", entry(text, "General", "ColorScheme")?);
        data.iter().find_map(|folder| of_kde(&std::fs::read_to_string(folder.join(&file)).ok()?))
    };
    files_of(config, "kdeglobals").iter().find_map(|text| of_kde(text).or_else(|| named(text)))
}

/// What stands behind a name in one part of such a file.
#[cfg(any(target_os = "linux", test))]
fn entry<'a>(text: &'a str, section: &str, name: &str) -> Option<&'a str> {
    let mut inside = false;
    text.lines().map(str::trim).find_map(|line| {
        if line.starts_with('[') {
            inside = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) == Some(section);
            return None;
        }
        let (key, value) = line.split_once('=').filter(|_| inside)?;
        (key.trim() == name && !value.trim().is_empty()).then(|| value.trim())
    })
}

/// Whether they are dark, and the colours. None: nothing is chosen there.
#[cfg(any(target_os = "linux", test))]
fn of_kde(text: &str) -> Option<(bool, Colors)> {
    let value = |section: &str, name: &str| entry(text, section, name).and_then(colour);
    let window = value("Colors:Window", "BackgroundNormal")?;
    let ink = value("Colors:Window", "ForegroundNormal")?;
    // (Somebody's own colours: a text that nobody can read helps nobody.)
    let ink = if ink.contrast(window) >= 4.5 { ink } else { window.ink() };
    let field = value("Colors:View", "BackgroundNormal").unwrap_or(window);
    let accent = value("General", "AccentColor").or_else(|| value("Colors:Selection", "BackgroundNormal"));
    let colours = Colors {
        window: Some(window),
        text: Some(ink),
        field: Some(field),
        button: Some(value("Colors:Button", "BackgroundNormal").unwrap_or(window)),
        accent: Some(accent.unwrap_or(Rgb::from_u32(0x3daee9))),
        border: Some(window.mix(ink, 0.2)),
        canvas: Some(field.mix(window, 0.5)),
    };
    Some((window.ink() == Rgb([255; 3]), colours))
}

/// "35,38,41", "35,38,41,255" or "#232629".
#[cfg(any(target_os = "linux", test))]
fn colour(text: &str) -> Option<Rgb> {
    if let Some(digits) = text.trim().strip_prefix('#').filter(|digits| digits.len() == 6) {
        return u32::from_str_radix(digits, 16).ok().map(Rgb::from_u32);
    }
    let parts: Vec<u8> = text.split(',').map(|part| part.trim().parse().ok()).collect::<Option<_>>()?;
    Some(Rgb(parts.get(..3)?.try_into().ok()?))
}

/// The accent colour of the settings of Windows.
#[cfg(windows)]
fn accent() -> Option<Rgb> {
    use windows_sys::core::w;
    let value = number(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"))?;
    // (Red is the last byte there.)
    let [red, green, blue, _] = value.to_le_bytes();
    Some(Rgb([red, green, blue]))
}

/// A number of the user's own part of the registry.
#[cfg(windows)]
fn number(folder: windows_sys::core::PCWSTR, name: windows_sys::core::PCWSTR) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: the place for the answer is as large as it says, and only a number of that size is asked for.
    let failed = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            folder,
            name,
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    (failed == 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_chosen_in_kde() {
        let text =
            "[Colors:Button]\nBackgroundNormal=41,44,48\n[Colors:Selection]\nBackgroundNormal=61,174,233\n\
            [Colors:View]\nBackgroundNormal=#141618\n[Colors:Window]\nBackgroundAlternate=1,2,3\n\
            BackgroundNormal=32,35,38\nForegroundNormal=252,252,252,255\n[General]\nColorScheme=Mine\n";
        let (dark, colours) = of_kde(text).unwrap();
        assert!(dark);
        let given = |colour: u32| Some(Rgb::from_u32(colour));
        assert_eq!((colours.window, colours.text), (given(0x202326), given(0xfcfcfc)));
        assert_eq!((colours.field, colours.button), (given(0x141618), given(0x292c30)));
        assert_eq!(colours.accent, given(0x3daee9));
        let own = of_kde(&format!("{text}AccentColor=200,20,20\n")).unwrap().1;
        assert_eq!(own.accent, Some(Rgb([200, 20, 20])));
        // Nothing to be read, or nothing there.
        let bad = "[Colors:Window]\nBackgroundNormal=250,250,250\nForegroundNormal=240,240,240\n";
        assert_eq!(of_kde(bad).map(|(dark, colours)| (dark, colours.text)), Some((false, given(0))));
        assert_eq!(of_kde("[General]\nColorScheme=BreezeDark\n"), None);
        assert_eq!((colour("1,2"), colour("300,1,1"), colour("#12")), (None, None, None));
        for colours in USUAL.map(made) {
            for below in [colours.window, colours.field, colours.button, colours.canvas] {
                assert!(colours.text.unwrap().contrast(below.unwrap()) >= 7.0);
            }
        }
    }

    #[test]
    fn light_or_dark_as_kde_has_it() {
        let dir = crate::ops::testing::Temp::new();
        let write = |name: &str, text: &str| {
            let file = dir.path(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let (config, data) = (dir.path("config"), [dir.path("own"), dir.path("share")]);
        let colours = |back: &str, ink: &str| {
            format!("[Colors:Window]\nBackgroundNormal={back}\nForegroundNormal={ink}\n")
        };
        let (light, night) = (colours("239,240,241", "35,38,41"), colours("32,35,38", "252,252,252"));
        let seen = || colours_in(&config, &data).map(|(dark, _)| dark);
        assert_eq!(seen(), None);
        // Only the name of a scheme, as a global theme leaves it.
        write("share/color-schemes/BreezeDark.colors", &night);
        write("config/kdedefaults/kdeglobals", "[General]\nColorScheme=BreezeDark\n");
        assert_eq!(seen(), Some(true));
        // The user's own colours count more.
        write("config/kdeglobals", &light);
        assert_eq!(seen(), Some(false));
    }
}
