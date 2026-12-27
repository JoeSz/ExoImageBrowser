// The trash (recycle bin) of the system. The only place that knows the crate `trash`: its makers have ended it with
// version 5.4.2, so it may have to be replaced one day.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What it takes to find a file in the bin again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub original: PathBuf,
    /// Seconds since 1970.
    pub deleted: i64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BinError {
    #[error("not in the bin any more")]
    NotThere,
    /// macOS: a program cannot take something out of the bin, the Finder can.
    #[error("this system cannot bring files back from the bin")]
    NotPossible,
    #[error("{0}")]
    Failed(String),
}

pub trait Bin {
    fn put(&self, path: &Path) -> Result<Token, BinError>;
    /// Never overwrites: the caller has looked whether the old place is free.
    fn restore(&self, token: &Token) -> Result<(), BinError>;
    /// Takes these out of the bin for good; tells how many it were.
    fn purge(&self, _: &[Token]) -> Result<usize, BinError> {
        Err(BinError::NotPossible)
    }
}

pub struct SystemBin;

impl Bin for SystemBin {
    fn put(&self, path: &Path) -> Result<Token, BinError> {
        // The bin remembers the real folder, not the way over a link.
        let folder = path.parent().and_then(|p| p.canonicalize().ok());
        let original = folder
            .map_or_else(|| path.to_path_buf(), |p| plain(p).join(path.file_name().unwrap_or_default()));
        trash::delete(path).map_err(|e| BinError::Failed(e.to_string()))?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Ok(Token { original, deleted: now.as_secs() as i64 })
    }

    #[cfg(any(target_os = "linux", windows))]
    fn restore(&self, token: &Token) -> Result<(), BinError> {
        let failed = |e: trash::Error| BinError::Failed(e.to_string());
        let found = trash::os_limited::list().map_err(failed)?;
        let same = found.into_iter().filter(|item| item.original_path() == token.original);
        // The same name may have been thrown away several times: the one of that moment.
        let item =
            same.min_by_key(|item| (item.time_deleted - token.deleted).abs()).ok_or(BinError::NotThere)?;
        trash::os_limited::restore_all([item]).map_err(failed)
    }

    #[cfg(any(target_os = "linux", windows))]
    fn purge(&self, tokens: &[Token]) -> Result<usize, BinError> {
        let failed = |e: trash::Error| BinError::Failed(e.to_string());
        let mut found = trash::os_limited::list().map_err(failed)?;
        let mut gone = Vec::new();
        for token in tokens {
            // Only what was thrown away at that moment, never another one of the same name.
            let same = |item: &trash::TrashItem| {
                item.original_path() == token.original && (item.time_deleted - token.deleted).abs() <= 2
            };
            if let Some(i) = found.iter().position(same) {
                gone.push(found.swap_remove(i));
            }
        }
        let count = gone.len();
        trash::os_limited::purge_all(gone).map_err(failed)?;
        Ok(count)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    fn restore(&self, _: &Token) -> Result<(), BinError> {
        Err(BinError::NotPossible)
    }
}

/// Shift+Del: the files are gone at once. Only files, never a folder.
pub struct NoBin;

impl Bin for NoBin {
    fn put(&self, path: &Path) -> Result<Token, BinError> {
        std::fs::remove_file(path).map_err(|e| BinError::Failed(e.to_string()))?;
        Ok(Token { original: path.to_path_buf(), deleted: 0 })
    }

    fn restore(&self, _: &Token) -> Result<(), BinError> {
        Err(BinError::NotThere)
    }
}

/// Windows writes real paths as \\?\C:\..., the bin does not.
fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => path,
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    /// With a bin of its own; the real one is not touched.
    #[test]
    fn there_and_back() {
        let dir = Temp::new();
        // SAFETY: no other test reads this variable.
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.path("data")) };
        let file = dir.file("pictures/a.jpg", b"first");
        let first = SystemBin.put(&file).unwrap();
        assert!(!file.exists());
        SystemBin.restore(&first).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"first");
        assert_eq!(SystemBin.restore(&first), Err(BinError::NotThere));
        let again = SystemBin.put(&file).unwrap();
        let other = Token { deleted: again.deleted - 100, ..again.clone() };
        assert_eq!(SystemBin.purge(&[other]), Ok(0));
        assert_eq!(SystemBin.purge(std::slice::from_ref(&again)), Ok(1));
        assert_eq!(SystemBin.restore(&again), Err(BinError::NotThere));
    }
}
