// What an extension of somebody else does with pictures. A picture that comes back becomes a new file beside the old one, which stays as it
// is; a text goes to the user.

use super::clean::{free, new_file};
use super::journal::{Back, Entry, What};
use super::run::{Outcome, Progress, Reason, Skipped};
use crate::plugins::{self, in_language, Answer, Input, Output, Plugin};
use crate::sealed;
use exoimage_core::image_io::{
    encode_with_metadata, format_for_path, load_image, read_metadata, PngLevel, SaveOptions,
};
use image::{DynamicImage, ImageFormat};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub plugin: Arc<Plugin>,
    pub id: String,
    /// As it stands in the menu; the new file is named after it.
    pub label: String,
    /// The label, with the name of the extension when there are several.
    pub title: String,
    /// It wants only the name of the file.
    pub only_path: bool,
}

pub fn act(
    files: &[PathBuf],
    action: &Action,
    stop: &Arc<AtomicBool>,
    mut news: impl FnMut(Progress),
) -> Outcome {
    let mut out = Outcome::default();
    let mut undo = Vec::new();
    for (n, path) in files.iter().enumerate() {
        news(Progress { done: n, all: files.len() });
        if stop.load(Ordering::Relaxed) {
            out.stopped = true;
            break;
        }
        match one(path, action, stop) {
            Ok(Answer::Image(picture)) => match save(path, &picture, &action.label) {
                Ok(step) => {
                    out.done += 1;
                    undo.push(step);
                }
                Err(text) => out.skipped.push(Skipped { path: path.clone(), reason: Reason::Failed(text) }),
            },
            Ok(answer) => {
                out.done += 1;
                if let Answer::Text(text) = answer {
                    out.said.push((path.clone(), text));
                }
            }
            // (Stopped by the user: that is no trouble with the picture.)
            Err(_) if stop.load(Ordering::Relaxed) => {
                out.stopped = true;
                break;
            }
            Err(text) => out.skipped.push(Skipped { path: path.clone(), reason: Reason::Failed(text) }),
        }
    }
    news(Progress { done: files.len(), all: files.len() });
    let folder = files.first().and_then(|file| file.parent());
    out.entry = (!undo.is_empty()).then(|| Entry::new(What::Copy, undo.len(), folder, undo));
    out
}

fn one(path: &Path, action: &Action, stop: &Arc<AtomicBool>) -> Result<Answer, String> {
    let is_sealed = sealed::is_sealed(path);
    let picture = if action.only_path {
        if is_sealed {
            return Err(sealed::ONLY_NAME.into());
        }
        None
    } else if is_sealed {
        Some(sealed::load(path).ok_or(sealed::LOCKED)?.seen())
    } else {
        // (A damaged file may trip a decoder up. The colours are the usual ones, sRGB.)
        let loaded =
            std::panic::catch_unwind(|| load_image(path)).map_err(|_| "the file is damaged".to_string())?;
        Some(loaded.map_err(|error| error.to_string())?.seen())
    };
    plugins::act(&action.plugin, &action.id, picture, path, stop.clone())
}

/// What these extensions offer for the menu. Not what is meant for the program itself, what needs a picture that somebody has painted over,
/// and what needs models: nothing here loads them.
pub fn offered(plugins: Vec<Plugin>, language: &str) -> Vec<Action> {
    let several = plugins.len() > 1;
    let mut all = Vec::new();
    for plugin in plugins.into_iter().map(Arc::new) {
        let name = in_language(&plugin.names, &plugin.name, language);
        for action in &plugin.actions {
            if action.output == Output::Data || action.input == Input::Marked || !action.needs.is_empty() {
                continue;
            }
            let label = in_language(&action.labels, &action.label, language).to_string();
            let title = if several { format!("{name}: {label}") } else { label.clone() };
            let only_path = action.input == Input::Path;
            all.push(Action { plugin: plugin.clone(), id: action.id.clone(), label, title, only_path });
        }
    }
    all
}

/// What can stand in the name of a file on every system.
fn plain(label: &str) -> String {
    let kept = label.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c });
    let words: Vec<String> = kept.collect::<String>().split_whitespace().map(str::to_string).collect();
    words.join(" ").chars().take(40).collect::<String>().trim_matches([' ', '.']).to_string()
}

/// "IMG_1 - Negative.jpg". In the format of the old one if it can be written and holds all of it, otherwise as PNG.
/// That of an encrypted one is encrypted, too.
fn save(path: &Path, picture: &DynamicImage, label: &str) -> Result<Back, String> {
    let (old, inside) = (path, sealed::name_inside(path));
    let path = inside.as_deref().unwrap_or(path);
    let clear = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|pixel| pixel.0[3] < 255);
    let format = format_for_path(path).filter(|format| match format {
        ImageFormat::Jpeg => !clear,
        ImageFormat::Png | ImageFormat::WebP | ImageFormat::Tiff => true,
        _ => false,
    });
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ending = path.extension().map(|ending| ending.to_string_lossy().into_owned());
    let ending = ending.filter(|_| format.is_some()).unwrap_or_else(|| "png".into());
    let name = match plain(label) {
        label if label.is_empty() => format!("{stem}.{ending}"),
        label => format!("{stem} - {label}.{ending}"),
    };
    let name = if inside.is_some() { format!("{name}.age") } else { name };
    let options = SaveOptions {
        format: format.unwrap_or(ImageFormat::Png),
        jpeg_quality: 92,
        png_compression: PngLevel::Default,
        webp_lossless: false,
        webp_quality: 90.0,
        background: [255; 3],
    };
    // (When, where, title and tags stay with it; the colours are sRGB now.)
    let mut about = sealed::held(old).ok_or(sealed::LOCKED)?.at(read_metadata);
    about.icc = None;
    let flat = if clear { None } else { Some(DynamicImage::ImageRgb8(picture.to_rgb8())) };
    let data = encode_with_metadata(flat.as_ref().unwrap_or(picture), &about, &options, &AtomicU8::new(0));
    let data = data.map_err(|error| error.to_string())?;
    let folder = path.parent().unwrap_or(Path::new("."));
    new_file(&free(folder, Path::new(&name)), data, old)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use std::fs;

    #[test]
    fn a_new_file_beside_the_old_one() {
        assert_eq!(plain("Enlarge 4x"), "Enlarge 4x");
        assert_eq!(plain(" Size/place: \"where?\"... "), "Size place where");
        assert_eq!(plain("..."), "");
        let dir = Temp::new();
        let photo = dir.file("a.jpg", &exoimage_core::test_fixtures::camera_file(ImageFormat::Jpeg, 6));
        let before = fs::read(&photo).unwrap();
        let picture = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8, 5, image::Rgb([200, 10, 10])));
        let new = dir.path("a - Red.jpg");
        assert!(matches!(save(&photo, &picture, "Red").unwrap(), Back::Copy { path, .. } if path == new));
        // It lies as the extension has given it, and knows what the old one knew.
        let made = load_image(&new).unwrap();
        assert_eq!((made.image.width(), made.image.height(), made.orientation), (8, 5, 1));
        assert!(read_metadata(&new).exif.is_some());
        // Once more: the first one stays. One can see through this one: that is no JPEG.
        let glass =
            DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(8, 5, image::Rgba([200, 10, 10, 90])));
        assert!(
            matches!(save(&photo, &picture, "Red").unwrap(), Back::Copy { path, .. } if path == dir.path("a - Red (2).jpg"))
        );
        assert!(
            matches!(save(&photo, &glass, "Red").unwrap(), Back::Copy { path, .. } if path == dir.path("a - Red.png"))
        );
        assert_eq!(fs::read(&photo).unwrap(), before);
    }

    /// A program of somebody else, in Python: it turns the colours round, says the size, or fails.
    #[cfg(target_os = "linux")]
    pub fn somebody(dir: &Temp) -> Plugin {
        use std::os::unix::fs::PermissionsExt;
        let about = r#"
api = 2
type = "program"
name = "Tool"
file = "tool"
keep_running = true
[[action]]
id = "negative"
label = "Negative"
labels = { hu = "Negatív" }
[[action]]
id = "size"
label = "Size"
output = "text"
[[action]]
id = "bad"
label = "Bad"
input = "path"
output = "none"
[[action]]
id = "own"
label = "For the program"
output = "data"
[[action]]
id = "painted"
label = "Painted"
input = "marked"
[[action]]
id = "model"
label = "Model"
needs = ["some"]
"#;
        let program = r#"#!/usr/bin/env python3
import json, sys
def say(**message):
    print(json.dumps(message), flush=True)
for line in sys.stdin:
    m = json.loads(line)
    if m["type"] != "run":
        continue
    if m["action"] == "size":
        say(type="text", text="%d x %d\n" % (m["width"], m["height"]))
        say(type="done")
    elif m["action"] == "negative":
        length = m["width"] * m["height"] * m["channels"]
        data = open(m["memory"], "rb").read(length)
        say(type="image", width=m["width"], height=m["height"], channels=m["channels"])
        name = json.loads(sys.stdin.readline())["name"]
        with open(name, "r+b") as out:
            out.write(bytes(255 - b for b in data))
        say(type="done")
    else:
        say(type="failed", reason="no: " + ("memory" in m and "picture" or m["path"].rsplit("/", 1)[-1]))
"#;
        dir.file("tool/plugin.toml", about.as_bytes());
        let file = dir.file("tool/tool", program.as_bytes());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        exoimage_core::plugins::Host { kept: 1, ..Default::default() }.read(&dir.path("tool")).unwrap()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn what_somebody_else_does() {
        let dir = Temp::new();
        let plugin = somebody(&dir);
        let two = offered(vec![plugin.clone(), plugin.clone()], "hu");
        assert_eq!(
            (two.len(), two[0].title.as_str(), two[0].label.as_str()),
            (6, "Tool: Negatív", "Negatív")
        );
        let all = offered(vec![plugin], "de");
        assert_eq!(all.iter().map(|one| one.title.as_str()).collect::<Vec<_>>(), ["Negative", "Size", "Bad"]);
        let picture = dir.path("a.png");
        image::RgbImage::from_pixel(9, 4, image::Rgb([255, 0, 55])).save(&picture).unwrap();
        let files = [picture.clone(), dir.file("no.png", b"nothing")];
        let stop = Arc::new(AtomicBool::new(false));
        let went = act(&files, &all[0], &stop, |_| ());
        assert_eq!((went.done, went.skipped.len(), went.stopped), (1, 1, false));
        assert_eq!(
            image::open(dir.path("a - Negative.png")).unwrap().to_rgb8().get_pixel(3, 3).0,
            [0, 255, 200]
        );
        assert_eq!(went.entry.unwrap().steps.len(), 1);
        let went = act(&files[..1], &all[1], &stop, |_| ());
        assert_eq!((went.said, went.entry), (vec![(picture, "9 x 4\n".to_string())], None));
        // Only the name of the file: also when it is no picture.
        let went = act(&files, &all[2], &stop, |_| ());
        assert_eq!(went.skipped[1].reason, Reason::Failed("no: no.png".into()));
        stop.store(true, Ordering::Relaxed);
        assert!(act(&files, &all[1], &stop, |_| ()).stopped);
    }

    /// The two in plugins/example-*: found, offered and run as those that a user has put there. ("cargo build -p example-program" has to
    /// come before; the library is built here as its first lines say.)
    #[test]
    fn the_examples_work() {
        use std::env::consts::{DLL_SUFFIX, EXE_SUFFIX};
        use std::time::{Duration, Instant};
        let (dir, source) = (Temp::new(), Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins"));
        for name in ["example-library", "example-program"] {
            dir.file(
                &format!("{name}/plugin.toml"),
                &fs::read(source.join(name).join("plugin.toml")).unwrap(),
            );
        }
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let built = std::process::Command::new(rustc)
            .args(["--edition", "2021", "-O", "--crate-type", "cdylib", "-o"])
            .arg(dir.path(&format!("example-library/example-library{DLL_SUFFIX}")))
            .arg(source.join("example-library/main.rs"))
            .status();
        assert!(built.unwrap().success());
        let name = format!("example-program{EXE_SUFFIX}");
        let running = std::env::current_exe().unwrap();
        let program = running.ancestors().map(|above| above.join(&name)).find(|file| file.is_file());
        fs::copy(program.expect("cargo build -p example-program"), dir.path("example-program").join(&name))
            .unwrap();

        let host =
            exoimage_core::plugins::Host { folders: vec![dir.root().into()], kept: 1, ..Default::default() };
        // Off until the user switches them on; below their names stands what they are.
        let found = host.all();
        assert!(found.iter().all(|one| !one.is_on(&Default::default())));
        let plugins: Vec<Plugin> = found.into_iter().map(|found| found.plugin.unwrap()).collect();
        assert!(plugins.iter().all(|plugin| plugin.actions[0].label.starts_with("An example for")));
        let all = offered(plugins, "de");
        let ids: Vec<_> =
            all.iter().map(|one| (one.plugin.id.as_str(), one.id.as_str(), one.label.as_str())).collect();
        let (library, program) = ("example-library", "example-program");
        let (grey, about, slow) = ("Schwarzweiß", "Größe und Helligkeit", "Zehn Sekunden nichts");
        let wanted = [
            (library, "grey", grey),
            (library, "about", about),
            (library, "slow", slow),
            (program, "grey", grey),
            (program, "about", about),
            (program, "file", "Größe der Datei"),
            (program, "slow", slow),
        ];
        assert_eq!(ids, wanted);

        let picture = dir.path("a.png");
        image::RgbImage::from_pixel(9, 4, image::Rgb([255, 0, 55])).save(&picture).unwrap();
        let files = [picture.clone()];
        for (action, new) in [(&all[0], "a - Schwarzweiß.png"), (&all[3], "a - Schwarzweiß (2).png")] {
            let went = act(&files, action, &Arc::default(), |_| ());
            assert_eq!((went.done, went.skipped), (1, vec![]), "{}", action.plugin.id);
            let made = image::open(dir.path(new)).unwrap().to_rgb8();
            assert_eq!(
                (made.dimensions(), made.get_pixel(8, 3).0),
                ((9, 4), [82; 3]),
                "{}",
                action.plugin.id
            );
        }
        let said = |action: &Action| act(&files, action, &Arc::default(), |_| ()).said.remove(0).1;
        assert_eq!([said(&all[1]), said(&all[4])], ["9 x 4\nbrightness: 32 %"; 2]);
        assert_eq!(said(&all[5]), format!("{} bytes", fs::metadata(&picture).unwrap().len()));
        // Both can be stopped long before their ten seconds are over.
        for action in [&all[2], &all[6]] {
            let (stop, started) = (Arc::new(AtomicBool::new(false)), Instant::now());
            let later = stop.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                later.store(true, Ordering::Relaxed);
            });
            assert!(act(&files, action, &stop, |_| ()).stopped, "{}", action.plugin.id);
            assert!(started.elapsed() < Duration::from_secs(8), "{}", action.plugin.id);
        }
    }
}
