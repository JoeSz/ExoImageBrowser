// Helpers for the tests: a folder that goes away again, and a bin that is only a folder.

use super::bin::{Bin, BinError, Token};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NUMBER: AtomicU32 = AtomicU32::new(0);

pub struct Temp(PathBuf);

impl Default for Temp {
    fn default() -> Temp {
        Temp::new()
    }
}

impl Temp {
    pub fn new() -> Temp {
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("exoimagebrowser-test-{}-{number}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // (On a Mac it lies behind a link; the index knows everything by its real name.)
        Temp(if cfg!(windows) { dir } else { dir.canonicalize().unwrap() })
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    /// All files below, with `/` between the parts, sorted.
    pub fn all(&self) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    out.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0, &self.0, &mut out);
        out.sort();
        out
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Keeps the files in a folder, under the number of their token.
pub struct FolderBin(pub Temp);

impl Bin for FolderBin {
    fn put(&self, path: &Path) -> Result<Token, BinError> {
        let deleted = i64::from(NUMBER.fetch_add(1, Ordering::Relaxed));
        std::fs::rename(path, self.0.path(&deleted.to_string()))
            .map_err(|e| BinError::Failed(e.to_string()))?;
        Ok(Token { original: path.to_path_buf(), deleted })
    }

    fn restore(&self, token: &Token) -> Result<(), BinError> {
        let there = self.0.path(&token.deleted.to_string());
        if !there.exists() {
            return Err(BinError::NotThere);
        }
        std::fs::rename(there, &token.original).map_err(|e| BinError::Failed(e.to_string()))
    }

    fn purge(&self, tokens: &[Token]) -> Result<usize, BinError> {
        Ok(tokens
            .iter()
            .filter(|t| std::fs::remove_file(self.0.path(&t.deleted.to_string())).is_ok())
            .count())
    }
}
