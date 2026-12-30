// Linux: the store of small pictures that all programs share (Dolphin, Gwenview, Nautilus, ...), after the standard of
// freedesktop.org: ~/.cache/thumbnails/<size>/<MD5 of the address>.png

use super::{has_profile, Cache, SIDES};
use crate::dirs::Entry;
use image::RgbaImage;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const OURS: &str = "ExoImageBrowser";
/// Written since the colours are those of the profile.
const COLOURS: &str = "X-ExoImage::Colours";
const FOLDERS: [&str; 4] = ["normal", "large", "x-large", "xx-large"];

pub struct SharedStore {
    root: PathBuf,
}

impl SharedStore {
    /// The one of the user.
    pub fn open() -> Option<SharedStore> {
        let set = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
        let cache = set.or_else(|| Some(std::env::home_dir()?.join(".cache")))?;
        Some(SharedStore::at(cache.join("thumbnails")))
    }

    pub fn at(root: PathBuf) -> SharedStore {
        SharedStore { root }
    }

    fn place(&self, address: &str, folder: &str) -> PathBuf {
        self.root.join(folder).join(format!("{:x}.png", md5::compute(address)))
    }
}

/// The address of a file as the desktops write it: everything unusual as %XX.
fn address(path: &Path) -> Option<String> {
    let mut out = String::from("file://");
    for byte in std::path::absolute(path).ok()?.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/!$&'()*+,;=:@".contains(byte) {
            out.push(char::from(*byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(out)
}

fn seconds(file: &Entry) -> Option<u64> {
    Some(file.modified.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

impl Cache for SharedStore {
    fn read(&self, file: &Entry, side: u32) -> Option<RgbaImage> {
        let (address, modified) = (address(&file.path)?, seconds(file)?.to_string());
        let first = SIDES.iter().position(|s| *s >= side)?;
        // A larger one does as well.
        FOLDERS[first..].iter().find_map(|folder| {
            let (picture, times, pale) = read_png(&self.place(&address, folder)).ok()?;
            // (Some programs write parts of a second, too.)
            let right = times?.split('.').next()? == modified && !(pale && has_profile(&file.path));
            right.then_some(picture)
        })
    }

    fn write(&self, file: &Entry, side: u32, picture: &RgbaImage) {
        // The store itself is a folder with pictures, too: none of them get small pictures; and none of an encrypted one is
        // written down.
        if file.path.starts_with(&self.root) || crate::sealed::is_sealed(&file.path) {
            return;
        }
        let place = || {
            let folder = FOLDERS[SIDES.iter().position(|s| *s >= side)?];
            Some((self.place(&address(&file.path)?, folder), address(&file.path)?, seconds(file)?))
        };
        if let Some((place, address, modified)) = place() {
            // A full disk is no reason to stop: the picture is there, only not for the next time.
            let _ = write_png(&place, picture, &address, modified, file.size);
        }
    }
}

/// The picture, what it says about the date of its file, and whether this program has made it when it did not look at colour profiles yet.
fn read_png(path: &Path) -> io::Result<(RgbaImage, Option<String>, bool)> {
    let bad = |error: png::DecodingError| io::Error::other(error.to_string());
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader.output_buffer_size().ok_or_else(|| io::Error::other("too large"))?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data).map_err(bad)?;
    data.truncate(frame.buffer_size());
    let data = match frame.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::GrayscaleAlpha => {
            data.as_chunks::<2>().0.iter().flat_map(|[grey, alpha]| [*grey, *grey, *grey, *alpha]).collect()
        }
        other => return Err(io::Error::other(format!("{other:?}"))),
    };
    let texts = &reader.info().uncompressed_latin1_text;
    let text = |name: &str| texts.iter().find(|t| t.keyword == name).map(|t| t.text.clone());
    let modified = text("Thumb::MTime");
    let pale = text("Software").as_deref() == Some(OURS) && text(COLOURS).is_none();
    let picture =
        RgbaImage::from_raw(frame.width, frame.height, data).ok_or_else(|| io::Error::other("size"))?;
    Ok((picture, modified, pale))
}

fn write_png(place: &Path, picture: &RgbaImage, address: &str, modified: u64, size: u64) -> io::Result<()> {
    let folder = place.parent().unwrap_or(place);
    private_folder(folder)?;
    // Another program may be writing the same one: a file of our own, then its name.
    let part =
        folder.join(format!(".exoimagebrowser-{}-{:?}", std::process::id(), std::thread::current().id()));
    let written = (|| {
        let mut encoder =
            png::Encoder::new(BufWriter::new(private_file(&part)?), picture.width(), picture.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        for (key, value) in [
            ("Thumb::URI", address),
            ("Thumb::MTime", &modified.to_string()),
            ("Thumb::Size", &size.to_string()),
            ("Software", OURS),
            (COLOURS, "sRGB"),
        ] {
            encoder.add_text_chunk(key.into(), value.into())?;
        }
        let mut writer = encoder.write_header()?;
        writer.write_image_data(picture.as_raw())?;
        writer.finish()?;
        fs::rename(&part, place)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

/// Only for the user, as the standard wants it.
fn private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

fn private_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    fn entry(path: &str) -> Entry {
        Entry {
            path: path.into(),
            size: 7,
            modified: UNIX_EPOCH + Duration::from_millis(1_700_000_000_250),
            raw: None,
        }
    }

    #[test]
    fn name_in_the_shared_store() {
        // The example of the standard.
        let file = address(Path::new("/home/jens/photos/me.png")).unwrap();
        let place = SharedStore::at("/c".into()).place(&file, "normal");
        assert_eq!(place, Path::new("/c/normal/c6ee772d9e49320e97ec29a7eb5b1697.png"));
        let odd = address(Path::new("/a b/Ő #1 (2)?.jpg")).unwrap();
        assert_eq!(odd, "file:///a%20b/%C5%90%20%231%20(2)%3F.jpg");
    }

    #[test]
    fn there_and_back_until_the_file_changes() {
        let dir = Temp::new();
        let store = SharedStore::at(dir.path("thumbnails"));
        let picture = RgbaImage::from_fn(5, 3, |x, y| image::Rgba([x as u8, y as u8, 9, 100]));
        let mut file = entry("/pictures/a.jpg");
        assert_eq!(store.read(&file, 256), None);
        store.write(&file, 256, &picture);
        assert_eq!(store.read(&file, 256).as_ref(), Some(&picture));
        assert_eq!(store.read(&file, 128).as_ref(), Some(&picture), "a larger one does as well");
        assert_eq!(store.read(&file, 512), None);
        file.modified += Duration::from_secs(1);
        assert_eq!(store.read(&file, 256), None);
        let written = dir.all();
        assert_eq!(written.len(), 1, "no part file: {written:?}");
        let rights = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((rights(dir.path(&written[0])), rights(dir.path("thumbnails/large"))), (0o600, 0o700));
        // Pictures of the store itself get none.
        store.write(&entry(dir.path(&written[0]).to_str().unwrap()), 256, &picture);
        assert_eq!(dir.all().len(), 1);
        // A damaged one is none.
        fs::write(dir.path(&written[0]), b"no png").unwrap();
        assert_eq!(store.read(&entry("/pictures/a.jpg"), 256), None);
    }
}
