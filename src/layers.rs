// Pictures of Photoshop, Krita, OpenRaster and GIMP: a plugin with a [pictures] part reads them (plugins/layered-pictures), as in ExoImageViewer.
// Everything that loads a picture goes through exoimage_core::image_io, which asks here.

use exoimage_core::filetypes::usual_ending;
use exoimage_core::image_io::{read_layers_with, LayeredFile, LayersReader, LoadError};
use exoimage_core::plugins::{read_picture, Plugin, Problem};
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

/// The endings that only the plugin reads.
const ENDINGS: [&str; 5] = ["psd", "psb", "kra", "ora", "xcf"];

static PLUGIN: RwLock<Option<Arc<Plugin>>> = RwLock::new(None);

/// The plugin that is switched on.
pub fn use_plugin(plugin: Option<Plugin>) {
    let mut now = PLUGIN.write().unwrap_or_else(PoisonError::into_inner);
    if now.as_deref() == plugin.as_ref() {
        return;
    }
    *now = plugin.map(Arc::new);
    read_layers_with(now.clone().map(|plugin| -> Arc<LayersReader> {
        Arc::new(move |file: LayeredFile| read_picture(&plugin, file).map_err(problem))
    }));
}

fn problem(problem: Problem) -> LoadError {
    match problem {
        Problem::TooLarge(width, height) => LoadError::TooLarge { width, height },
        Problem::Said(why) => LoadError::Decode(why),
        other => LoadError::Decode(format!("{other:?}")),
    }
}

/// One of these files (by its name).
pub fn is_layered(path: &Path) -> bool {
    usual_ending(path).is_some_and(|ending| ENDINGS.contains(&ending.as_str()))
}

/// True for a file whose plugin is not there: it is left out of the folder.
pub fn is_missing(path: &Path) -> bool {
    is_layered(path) && PLUGIN.read().unwrap_or_else(PoisonError::into_inner).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// (The plugin itself is given: which of them are on belongs to all tests together.)
    #[test]
    fn the_plugin_reads_a_photoshop_file() {
        // 2 x 2 pixels, colour by colour.
        let mut file = b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\0\x02\0\0\0\x02\0\x08\0\x03".to_vec();
        file.extend([0; 14]);
        file.extend([255, 0, 0, 10, 0, 255, 0, 20, 0, 0, 255, 30]);
        let dir = Temp::new();
        let path = dir.file("a.PSD", &file);
        assert!(is_layered(&path) && is_layered(Path::new("b.xcf")) && !is_layered(Path::new("c.png")));
        let all = crate::plugins::all(dir.root());
        let plugin =
            all.into_iter().find(|found| found.id == crate::plugins::LAYERED).unwrap().plugin.unwrap();
        let (picture, _) = read_picture(&plugin, LayeredFile::Path(&path)).unwrap();
        assert_eq!(picture.as_bytes(), [255, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30]);
    }
}
