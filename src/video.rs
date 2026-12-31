// Videos: one picture of each, how long it is, and what else it says about itself. The program has no decoder for videos
// of its own; it asks what is there:
//   Linux    ffmpeg, otherwise ffmpegthumbnailer (which knows no length)
//   Windows  the system itself, as in the Explorer; what that cannot show: ffmpeg
//   macOS    ffmpeg, otherwise the system itself (Quick Look)
// Without any of them a video has its sign instead of a picture, as before.

use image::RgbaImage;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Condvar, LazyLock, Mutex, RwLock};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub seconds: Option<f64>,
    /// The right way up.
    pub size: Option<(u32, u32)>,
    /// "2024:07:15 14:03:22", as for pictures.
    pub taken: Option<String>,
    pub camera: Option<String>,
    pub gps: Option<(f64, f64)>,
    /// Pictures in a second.
    pub rate: Option<f64>,
    /// "H.264"
    pub codec: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tools {
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
    pub thumbnailer: Option<PathBuf>,
}

impl Tools {
    /// `chosen`: the ffmpeg of the settings.
    pub fn find(chosen: Option<&str>) -> Tools {
        let ending = std::env::consts::EXE_SUFFIX;
        let paths = std::env::var_os("PATH").unwrap_or_default();
        let mut folders: Vec<PathBuf> = std::env::split_paths(&paths).collect();
        // (Programs that are started by a click do not know these everywhere.)
        if cfg!(target_os = "macos") {
            folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        }
        if cfg!(windows) {
            folders.push(PathBuf::from("C:\\ffmpeg\\bin"));
        }
        let own = crate::integrate::program_file().parent().map(Path::to_path_buf);
        folders.extend(own);
        let in_folders = |name: &str| {
            let name = format!("{name}{ending}");
            folders.iter().map(|folder| folder.join(&name)).find(|file| file.is_file())
        };
        let ffmpeg = chosen.map(PathBuf::from).filter(|file| file.is_file()).or_else(|| in_folders("ffmpeg"));
        // The one that came with it.
        let beside = ffmpeg.as_ref().map(|file| file.with_file_name(format!("ffprobe{ending}")));
        let ffprobe = beside.filter(|file| file.is_file()).or_else(|| in_folders("ffprobe"));
        Tools { ffmpeg, ffprobe, thumbnailer: in_folders("ffmpegthumbnailer") }
    }
}

static TOOLS: LazyLock<RwLock<Tools>> = LazyLock::new(|| RwLock::new(Tools::find(None)));

/// The ffmpeg of the settings; looks for all of them anew.
pub fn use_tools(chosen: Option<&str>) {
    let tools = Tools::find(chosen);
    if tools != *TOOLS.read().expect("video tools") {
        *TOOLS.write().expect("video tools") = tools;
        KNOWN.lock().expect("videos").clear();
    }
}

pub fn tools() -> Tools {
    TOOLS.read().expect("video tools").clone()
}

// ---------- what is known ----------

/// When the file was changed, what is known of it, and whether that is all.
type Known = HashMap<PathBuf, (SystemTime, Option<Facts>, bool)>;
static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// Asks once for every file, and again when it has changed. (What the index has told, length and size, is enough here.)
pub fn facts(path: &Path) -> Option<Facts> {
    look_up(path, false)
}

/// With day, camera, place and kind.
pub fn all_facts(path: &Path) -> Option<Facts> {
    look_up(path, true)
}

fn look_up(path: &Path, whole: bool) -> Option<Facts> {
    let modified = changed(path)?;
    let fits = |known: &&(SystemTime, Option<Facts>, bool)| known.0 == modified && (known.2 || !whole);
    if let Some((_, facts, _)) = KNOWN.lock().expect("videos").get(path).filter(fits) {
        return facts.clone();
    }
    let facts = ask(path, &tools());
    KNOWN.lock().expect("videos").insert(path.to_path_buf(), (modified, facts.clone(), true));
    facts
}

/// The index knows how long this one is.
pub fn remember(path: &Path, modified: SystemTime, seconds: f64, size: Option<(u32, u32)>) {
    let facts = Facts { seconds: Some(seconds), size, ..Facts::default() };
    KNOWN.lock().expect("videos").entry(path.to_path_buf()).or_insert((modified, Some(facts), false));
}

/// "1:23", without asking anybody. None: not known (yet).
pub fn length(path: &Path) -> Option<String> {
    let known = KNOWN.lock().expect("videos");
    let seconds = known.get(path)?.1.as_ref()?.seconds?;
    Some(length_text(seconds))
}

pub fn length_text(seconds: f64) -> String {
    let all = seconds.max(0.0).round() as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

// ---------- the programs ----------

/// So many at a time: each of them uses several cores and reads much from the disk.
const AT_ONCE: usize = 2;
static FREE: (Mutex<usize>, Condvar) = (Mutex::new(AT_ONCE), Condvar::new());

struct Turn;

impl Turn {
    fn wait() -> Turn {
        let mut free = FREE.0.lock().expect("videos at once");
        while *free == 0 {
            free = FREE.1.wait(free).expect("videos at once");
        }
        *free -= 1;
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *FREE.0.lock().expect("videos at once") += 1;
        FREE.1.notify_one();
    }
}

/// What the program writes; None: it failed, or took too long.
pub(crate) fn run(command: &mut Command, longest: Duration) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    }
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (done, ready) = channel();
    std::thread::spawn(move || {
        let mut data = Vec::new();
        let read = out.read_to_end(&mut data);
        let _ = done.send(read.ok().map(|_| data));
    });
    match ready.recv_timeout(longest) {
        Ok(data) => {
            let ended = child.wait().ok()?;
            data.filter(|_| ended.success())
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

const LONGEST: Duration = Duration::from_secs(20);

/// A name that no program takes for an option or for an address in the net.
fn address(path: &Path) -> std::ffi::OsString {
    let mut out = std::ffi::OsString::from("file:");
    out.push(std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    out
}

fn ask(path: &Path, tools: &Tools) -> Option<Facts> {
    #[cfg(windows)]
    let first = system::facts(path);
    #[cfg(not(windows))]
    let first: Option<Facts> = None;
    let asked = tools.ffprobe.as_ref().and_then(|ffprobe| {
        let _turn = Turn::wait();
        let mut command = Command::new(ffprobe);
        // (Lists that lead to other files, and to the net, are not followed.)
        command.args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-select_streams",
            "v:0",
            "-show_streams",
        ]);
        command.args(["-show_format", "-of", "json"]).arg(address(path));
        parsed(&run(&mut command, LONGEST)?)
    });
    #[cfg(target_os = "macos")]
    let first = first.or_else(|| asked.is_none().then(|| system::facts(path)).flatten());
    match (asked, first) {
        (Some(asked), Some(first)) => {
            Some(Facts { seconds: asked.seconds.or(first.seconds), size: asked.size.or(first.size), ..asked })
        }
        (asked, first) => asked.or(first),
    }
}

/// The answer of ffprobe.
fn parsed(answer: &[u8]) -> Option<Facts> {
    let answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let stream = answer["streams"].as_array()?.first()?;
    let number = |value: &serde_json::Value| {
        value
            .as_f64()
            .or_else(|| value.as_str()?.parse().ok())
            .filter(|number| number.is_finite() && *number > 0.0)
    };
    let side = |name: &str| stream[name].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
    // Phones store a film that was made upright lying on its side.
    let turned =
        stream["side_data_list"].as_array().into_iter().flatten().find_map(|data| data["rotation"].as_f64());
    let turned = turned.or_else(|| stream["tags"]["rotate"].as_str()?.parse().ok()).unwrap_or(0.0);
    let lies = (turned.abs() / 90.0).round() as i64 % 2 == 1;
    let size = side("width").zip(side("height")).map(|(w, h)| if lies { (h, w) } else { (w, h) });
    // The names of the tags are written in different ways.
    let tag = |name: &str| {
        let of = |tags: &serde_json::Value| {
            let all = tags.as_object()?;
            all.iter().find(|(known, _)| known.eq_ignore_ascii_case(name))?.1.as_str().map(str::to_string)
        };
        of(&answer["format"]["tags"]).or_else(|| of(&stream["tags"])).filter(|text| !text.trim().is_empty())
    };
    let taken = tag("com.apple.quicktime.creationdate").and_then(|text| local(&text, false));
    let taken = taken.or_else(|| tag("creation_time").and_then(|text| local(&text, true)));
    let maker = tag("com.apple.quicktime.make").or_else(|| tag("com.android.manufacturer"));
    let model = tag("com.apple.quicktime.model").or_else(|| tag("com.android.model"));
    let camera = match (maker, model) {
        (Some(maker), Some(model)) if !model.to_lowercase().starts_with(&maker.to_lowercase()) => {
            Some(format!("{maker} {model}"))
        }
        (maker, model) => model.or(maker),
    };
    let place = tag("com.apple.quicktime.location.iso6709").or_else(|| tag("location"));
    Some(Facts {
        seconds: number(&answer["format"]["duration"]).or_else(|| number(&stream["duration"])),
        size,
        taken,
        camera,
        gps: place.and_then(|text| place_of(&text)),
        rate: stream["avg_frame_rate"].as_str().and_then(|text| {
            let (pictures, seconds) = text.split_once('/')?;
            let rate = pictures.parse::<f64>().ok()? / seconds.parse::<f64>().ok()?;
            Some(rate).filter(|rate| rate.is_finite() && *rate > 0.0)
        }),
        codec: codec_name(stream["codec_name"].as_str().unwrap_or("")),
    })
}

/// As people know them.
fn codec_name(name: &str) -> String {
    match name {
        "h264" => "H.264".into(),
        "hevc" => "H.265 (HEVC)".into(),
        "mpeg4" => "MPEG-4".into(),
        "mpeg2video" => "MPEG-2".into(),
        name => name.to_uppercase(),
    }
}

/// "2024-07-15T12:03:22.000000Z" -> "2024:07:15 14:03:22". `world`: it is in the time of the world, not of the place.
fn local(text: &str, world: bool) -> Option<String> {
    let time = chrono::NaiveDateTime::parse_from_str(text.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok()?;
    let time = if world { time.and_utc().with_timezone(&chrono::Local).naive_local() } else { time };
    // (A clock that was never set.)
    let known = chrono::Datelike::year(&time) >= 1990;
    known.then(|| time.format("%Y:%m:%d %H:%M:%S").to_string())
}

/// "+47.4979+019.0402+100.0/"
fn place_of(text: &str) -> Option<(f64, f64)> {
    let signs: Vec<usize> =
        text.char_indices().filter(|(_, c)| matches!(c, '+' | '-')).map(|(i, _)| i).collect();
    let part = |n: usize| {
        let end = signs.get(n + 1).copied().or_else(|| text.find('/')).unwrap_or(text.len());
        text.get(*signs.get(n)?..end)?.parse::<f64>().ok()
    };
    let (lat, lon) = (part(0)?, part(1)?);
    (lat.abs() <= 90.0 && lon.abs() <= 180.0 && (lat, lon) != (0.0, 0.0)).then_some((lat, lon))
}

fn by_ffmpeg(ffmpeg: &Path, path: &Path, side: u32, second: f64) -> Option<RgbaImage> {
    let _turn = Turn::wait();
    let mut command = Command::new(ffmpeg);
    command.args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-threads", "2"]);
    command.args(["-ss", &format!("{second:.2}"), "-i"]).arg(address(path));
    let scale = format!("scale={side}:{side}:force_original_aspect_ratio=decrease:force_divisible_by=2");
    command.args(["-map", "0:v:0", "-frames:v", "1", "-an", "-vf", &scale]);
    command.args(["-f", "image2pipe", "-c:v", "png", "pipe:1"]);
    read(&run(&mut command, LONGEST)?)
}

/// `place`: "10%" or "00:01:20".
fn by_thumbnailer(program: &Path, path: &Path, side: u32, place: &str) -> Option<RgbaImage> {
    let _turn = Turn::wait();
    let file = Passing::new()?;
    let mut command = Command::new(program);
    command.args(["-s", &side.to_string(), "-t", place, "-c", "png", "-i"]);
    command.arg(std::path::absolute(path).ok()?).arg("-o").arg(&file.0);
    run(&mut command, LONGEST)?;
    read(&std::fs::read(&file.0).ok()?)
}

/// The picture at this second. (Only ffmpeg and ffmpegthumbnailer can do that: the systems themselves have one for each video.)
pub fn picture_at(path: &Path, side: u32, second: f64) -> Option<RgbaImage> {
    let tools = tools();
    let made = tools.ffmpeg.as_ref().and_then(|ffmpeg| by_ffmpeg(ffmpeg, path, side, second));
    made.or_else(|| {
        let whole = second as u64;
        let place = format!("{:02}:{:02}:{:02}", whole / 3600, whole / 60 % 60, whole % 60);
        by_thumbnailer(tools.thumbnailer.as_ref()?, path, side, &place)
    })
}

/// A picture out of the video, its longer side not longer than `side`.
pub fn picture(path: &Path, side: u32) -> Option<RgbaImage> {
    picture_by(path, side, &tools())
}

/// Where a picture is looked for: a tenth of it first, because the beginning is often black; further on when it is still black there.
const PLACES: [f64; 4] = [0.1, 0.3, 0.5, 0.75];

/// Nothing to see on it. (A picture of the night has at least some lights.)
pub fn is_black(picture: &RgbaImage) -> bool {
    let bright = |pixel: &&image::Rgba<u8>| pixel.0[..3].iter().any(|part| *part > 40);
    let count = picture.pixels().filter(bright).count();
    count * 200 < picture.pixels().len()
}

fn picture_by(path: &Path, side: u32, tools: &Tools) -> Option<RgbaImage> {
    let mut black: Option<RgbaImage> = None;
    // Whether this one can be taken; a black one is kept for the case that there is no other.
    let mut good = |picture: Option<RgbaImage>| {
        let picture = picture?;
        if is_black(&picture) {
            black.get_or_insert(picture);
            return None;
        }
        Some(picture)
    };
    #[cfg(windows)]
    if let Some(picture) = good(system::picture(path, side)) {
        return Some(picture);
    }
    if let Some(ffmpeg) = &tools.ffmpeg {
        let seconds = facts(path).and_then(|facts| facts.seconds).unwrap_or(0.0);
        let places: &[f64] = if seconds > 0.0 { &PLACES } else { &[0.0] };
        for part in places {
            let made = by_ffmpeg(ffmpeg, path, side, seconds * part);
            // (Where one fails the next ones do, too: only the beginning is worth a try.)
            let failed = made.is_none();
            let made = made.or_else(|| (seconds > 0.0).then(|| by_ffmpeg(ffmpeg, path, side, 0.0)).flatten());
            if let Some(picture) = good(made) {
                return Some(picture);
            }
            if failed {
                break;
            }
        }
    }
    if let Some(program) = &tools.thumbnailer {
        for part in PLACES {
            let made = by_thumbnailer(program, path, side, &format!("{:.0}%", part * 100.0));
            let failed = made.is_none();
            if let Some(picture) = good(made) {
                return Some(picture);
            }
            if failed {
                break;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(picture) = good(system::picture(path, side)) {
        return Some(picture);
    }
    black
}

fn read(data: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory_with_format(data, image::ImageFormat::Png).ok().map(|picture| picture.to_rgba8())
}

/// A place for a file that goes away again.
struct Passing(PathBuf);

impl Passing {
    fn new() -> Option<Passing> {
        static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("exoimagebrowser-video-{}-{number}", std::process::id()));
        // (A new folder of our own: nobody can have put something there before.)
        std::fs::create_dir(&folder).ok()?;
        Some(Passing(folder.join("picture.png")))
    }
}

impl Drop for Passing {
    fn drop(&mut self) {
        if let Some(folder) = self.0.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

// ---------- the systems ----------

#[cfg(windows)]
mod system {
    use super::Facts;
    use image::RgbaImage;
    use std::path::Path;
    use windows::core::{GUID, HSTRING};
    use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantToUInt64;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_DEFAULT,
    };
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY,
    };

    fn name(path: &Path) -> Option<HSTRING> {
        // (Not in the form \\?\C:\..., which the Explorer does not know.)
        Some(HSTRING::from(std::path::absolute(path).ok()?.as_os_str()))
    }

    fn begin() {
        // SAFETY: a plain call for this thread; when it was made before, it says so and nothing changes.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    /// What the Explorer shows in its columns.
    pub fn facts(path: &Path) -> Option<Facts> {
        const MEDIA: GUID = GUID::from_u128(0x64440490_4c8b_11d1_8b70_080036b11a03);
        const VIDEO: GUID = GUID::from_u128(0x64440491_4c8b_11d1_8b70_080036b11a03);
        begin();
        let name = name(path)?;
        // SAFETY: the name lives as long as the call; the interface counts its own users.
        let store: IPropertyStore =
            unsafe { SHGetPropertyStoreFromParsingName(&name, None, GPS_DEFAULT) }.ok()?;
        let number = |fmtid: GUID, pid: u32| {
            let key = PROPERTYKEY { fmtid, pid };
            // SAFETY: both places live as long as the calls.
            unsafe { PropVariantToUInt64(&store.GetValue(&key).ok()?) }.ok().filter(|number| *number > 0)
        };
        let side = |pid: u32| number(VIDEO, pid).and_then(|side| u32::try_from(side).ok());
        // (In steps of 100 nanoseconds.)
        let seconds = number(MEDIA, 3).map(|steps| steps as f64 / 1e7);
        let size = side(3).zip(side(4));
        (seconds.is_some() || size.is_some()).then(|| Facts { seconds, size, ..Facts::default() })
    }

    /// The small picture of the Explorer, never only a sign for the kind of file.
    pub fn picture(path: &Path, side: u32) -> Option<RgbaImage> {
        begin();
        let name = name(path)?;
        let side_there = i32::try_from(side).ok()?;
        // SAFETY: as above; the picture belongs to us and is given back.
        unsafe {
            let item: IShellItemImageFactory = SHCreateItemFromParsingName(&name, None).ok()?;
            let size = SIZE { cx: side_there, cy: side_there };
            let bitmap = item.GetImage(size, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).ok()?;
            let picture = pixels(bitmap);
            let _ = DeleteObject(bitmap.into());
            let picture = picture?;
            let longest = picture.width().max(picture.height());
            if longest <= side {
                return Some(picture);
            }
            let part = |n: u32| (u64::from(n) * u64::from(side) / u64::from(longest)).max(1) as u32;
            Some(image::imageops::thumbnail(&picture, part(picture.width()), part(picture.height())))
        }
    }

    /// SAFETY: `bitmap` has to be a picture that nobody else is using.
    unsafe fn pixels(bitmap: HBITMAP) -> Option<RgbaImage> {
        let mut about = BITMAP::default();
        let bytes = i32::try_from(size_of::<BITMAP>()).ok()?;
        // SAFETY: `about` is as large as it says; the pixels below have the room that the head describes.
        unsafe {
            if GetObjectW(bitmap.into(), bytes, Some((&raw mut about).cast())) == 0 {
                return None;
            }
            let (width, height) = (about.bmWidth, about.bmHeight.abs());
            if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
                return None;
            }
            let mut head = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // From the top to the bottom.
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut data = vec![0u8; width as usize * height as usize * 4];
            let screen = GetDC(None);
            let lines = GetDIBits(
                screen,
                bitmap,
                0,
                height as u32,
                Some(data.as_mut_ptr().cast()),
                &mut head,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, screen);
            if lines != height {
                return None;
            }
            // (Nothing was drawn: an empty picture instead of an error.)
            if data.as_chunks::<4>().0.iter().all(|pixel| pixel[..3] == [0, 0, 0]) {
                return None;
            }
            // Blue comes first, and a film has nothing to see through.
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
                pixel[3] = 255;
            }
            RgbaImage::from_raw(width as u32, height as u32, data)
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{read, run, Facts, Passing, LONGEST};
    use image::RgbaImage;
    use std::path::Path;
    use std::process::Command;

    pub fn facts(path: &Path) -> Option<Facts> {
        let number = |name: &str| {
            let mut command = Command::new("/usr/bin/mdls");
            command.args(["-raw", "-name", name]).arg(std::path::absolute(path).ok()?);
            String::from_utf8(run(&mut command, LONGEST)?)
                .ok()?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| *n > 0.0)
        };
        let side = |name: &str| number(name).map(|side| side as u32);
        let seconds = number("kMDItemDurationSeconds");
        let size = side("kMDItemPixelWidth").zip(side("kMDItemPixelHeight"));
        (seconds.is_some() || size.is_some()).then(|| Facts { seconds, size, ..Facts::default() })
    }

    pub fn picture(path: &Path, side: u32) -> Option<RgbaImage> {
        let place = Passing::new()?;
        let folder = place.0.parent()?;
        let mut command = Command::new("/usr/bin/qlmanage");
        command.args(["-t", "-s", &side.to_string(), "-o"]).arg(folder).arg(std::path::absolute(path).ok()?);
        run(&mut command, LONGEST)?;
        let made = std::fs::read_dir(folder).ok()?.flatten().next()?.path();
        read(&std::fs::read(made).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_ffprobe_says() {
        let phone = r#"{"streams":[{"codec_name":"hevc","avg_frame_rate":"30000/1001","width":1920,"height":1080,"duration":"12.5","side_data_list":[{"rotation":-90}]}],
            "format":{"duration":"83.480000","tags":{"creation_time":"2024-07-15T12:03:22.000000Z",
            "com.apple.quicktime.creationdate":"2024-07-15T14:03:22+0200","com.apple.quicktime.make":"Apple",
            "com.apple.quicktime.model":"iPhone 15","com.apple.quicktime.location.ISO6709":"+46.9076+018.0465+105.2/"}}}"#;
        let facts = parsed(phone.as_bytes()).unwrap();
        assert_eq!((facts.seconds, facts.size), (Some(83.48), Some((1080, 1920))));
        assert_eq!(facts.taken.as_deref(), Some("2024:07:15 14:03:22"));
        assert!(facts.codec == "H.265 (HEVC)" && facts.rate.is_some_and(|rate| (rate - 29.97).abs() < 0.01));
        assert_eq!((facts.camera.as_deref(), facts.gps), (Some("Apple iPhone 15"), Some((46.9076, 18.0465))));
        let plain = r#"{"streams":[{"width":640,"height":480,"tags":{"rotate":"180"}}],"format":{"duration":"N/A",
            "tags":{"creation_time":"1904-01-01T00:00:00.000000Z"}}}"#;
        let facts = parsed(plain.as_bytes()).unwrap();
        assert_eq!(facts, Facts { size: Some((640, 480)), ..Facts::default() });
        assert_eq!(parsed(b"{\"streams\":[]}"), None);
        assert_eq!(parsed(b"no answer"), None);
        assert_eq!(place_of("-33.9-018.4/"), Some((-33.9, -18.4)));
        assert_eq!([length_text(83.48), length_text(5.0), length_text(3723.0)], ["1:23", "0:05", "1:02:03"]);
    }

    /// Small scripts in the place of the programs: which of them is asked, and what happens when one fails.
    #[cfg(target_os = "linux")]
    #[test]
    fn one_program_after_the_other() {
        use crate::ops::testing::Temp;
        use std::os::unix::fs::PermissionsExt;
        let dir = Temp::new();
        let script = |name: &str, text: &str| {
            let path = dir.file(name, format!("#!/bin/sh\n{text}\n").as_bytes());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let png = |name: &str, colour: [u8; 3]| {
            let path = dir.path(name);
            image::RgbImage::from_pixel(16, 9, image::Rgb(colour)).save(&path).unwrap();
            path.display().to_string()
        };
        let (red, blue) = (png("red.png", [200, 0, 0]), png("blue.png", [0, 0, 200]));
        let film = dir.file("-a film.mp4", b"film");
        let answer = r#"{"streams":[{"width":1600,"height":900}],"format":{"duration":"100"}}"#;
        // (Only when it is asked for the second that is a tenth of the film, and for this file.)
        let ffmpeg = script(
            "ffmpeg",
            &format!(
                "case \"$*\" in *\"-ss 10.00 \"*\"file:/\"*\"-a film.mp4\"*) cat '{red}';; *) exit 1;; esac"
            ),
        );
        let ffprobe = script("ffprobe", &format!("echo '{answer}'"));
        let thumbnailer =
            script("ffmpegthumbnailer", &format!("for last; do :; done; cp '{blue}' \"$last\""));
        let both = Tools { ffmpeg: Some(ffmpeg), ffprobe: Some(ffprobe), thumbnailer: Some(thumbnailer) };
        let facts = ask(&film, &both).unwrap();
        assert_eq!((facts.seconds, facts.size), (Some(100.0), Some((1600, 900))));
        KNOWN.lock().unwrap().insert(film.clone(), (changed(&film).unwrap(), Some(facts), true));
        assert_eq!(length(&film).as_deref(), Some("1:40"));
        let colour = |tools: &Tools| picture_by(&film, 256, tools).map(|picture| picture.get_pixel(3, 3).0);
        assert_eq!(colour(&both), Some([200, 0, 0, 255]));
        let broken = Tools { ffmpeg: Some(script("broken", "exit 1")), ..both.clone() };
        assert_eq!(colour(&broken), Some([0, 0, 200, 255]));
        assert_eq!(colour(&Tools::default()), None);
        // One that hangs does not hold up the others.
        let start = std::time::Instant::now();
        assert_eq!(
            run(&mut Command::new(script("hangs", "exec sleep 30")), Duration::from_millis(200)),
            None
        );
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_black_picture_says_nothing() {
        let mut picture = RgbaImage::from_pixel(100, 50, image::Rgba([4, 4, 6, 255]));
        assert!(is_black(&picture));
        // Lights in the night.
        for x in 0..40 {
            picture.put_pixel(x, 20, image::Rgba([200, 180, 90, 255]));
        }
        assert!(!is_black(&picture));
    }
}
