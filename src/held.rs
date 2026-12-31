// A picture file that lies on the disk, or only in the memory: the decrypted content of an encrypted one, or the tiny JPEG file that carries
// the data of a HEIC file. What reads and writes notes does not need to know which. Nothing of the second kind ever touches the disk.

use exoimage_core::image_io::{with_content, write_atomic};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub enum Held {
    Disk(PathBuf),
    /// `name`: what it would be called, for its ending.
    Memory {
        name: PathBuf,
        data: RefCell<Arc<Vec<u8>>>,
    },
}

impl Held {
    pub fn disk(path: &Path) -> Held {
        Held::Disk(path.to_path_buf())
    }

    pub fn memory(name: &Path, data: Arc<Vec<u8>>) -> Held {
        Held::Memory { name: name.to_path_buf(), data: RefCell::new(data) }
    }

    pub fn name(&self) -> &Path {
        match self {
            Held::Disk(path) => path,
            Held::Memory { name, .. } => name,
        }
    }

    /// None: it is only in the memory.
    pub fn on_disk(&self) -> Option<&Path> {
        match self {
            Held::Disk(path) => Some(path),
            Held::Memory { .. } => None,
        }
    }

    /// For the functions of the shared code, which want a path. Never one inside of another: only one file can be in the memory at a time.
    pub fn at<R>(&self, work: impl FnOnce(&Path) -> R) -> R {
        match self {
            Held::Disk(path) => work(path),
            Held::Memory { name, data } => {
                let old = data.borrow().clone();
                let (result, new) = with_content(name, old, work);
                *data.borrow_mut() = new;
                result
            }
        }
    }

    pub fn read(&self) -> std::io::Result<Arc<Vec<u8>>> {
        match self {
            Held::Disk(path) => std::fs::read(path).map(Arc::new),
            Held::Memory { data, .. } => Ok(data.borrow().clone()),
        }
    }

    /// The first 16 bytes; fewer if there are not so many.
    pub fn head(&self) -> Vec<u8> {
        use std::io::Read;
        let mut head = Vec::new();
        match self {
            Held::Disk(path) => {
                let _ = std::fs::File::open(path).and_then(|file| file.take(16).read_to_end(&mut head));
            }
            Held::Memory { data, .. } => head.extend(data.borrow().iter().take(16)),
        }
        head
    }

    pub fn write(&self, new: &[u8]) -> Result<(), String> {
        match self {
            Held::Disk(path) => write_atomic(path, new).map_err(|error| error.to_string()),
            Held::Memory { data, .. } => {
                *data.borrow_mut() = Arc::new(new.to_vec());
                Ok(())
            }
        }
    }
}
