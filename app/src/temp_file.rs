//! App-private files in the temp folder: unique name per process and call,
//! created only when the name is free, removed when the guard drops.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Counts files made by this process. Pairs with the process id, so two
/// processes never pick the same name.
static MADE: AtomicU64 = AtomicU64::new(0);

/// A file the app owns in the temp folder. Deleted on drop.
#[derive(Debug)]
pub struct TempFile {
    path: PathBuf,
    file: Option<File>,
}

impl TempFile {
    /// Makes `negs-<stem>-<pid>-<n>.<extension>` and opens it held. A name
    /// another process already owns is skipped: `create_new` refuses an
    /// existing path, including a symlink, so the write never lands in
    /// someone else's file.
    pub fn create(stem: &str, extension: &str) -> io::Result<Self> {
        for _ in 0..16 {
            match create_at(stem, extension, MADE.fetch_add(1, Ordering::Relaxed)) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                other => return other,
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free temp name",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Replaces the content, so the guard can be written more than once.
    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let Some(file) = self.file.as_mut() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "temp file is closed",
            ));
        };
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(bytes)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        self.file = None;
        let _ = std::fs::remove_file(&self.path);
    }
}

fn create_at(stem: &str, extension: &str, n: u64) -> io::Result<TempFile> {
    let name = format!("negs-{stem}-{}-{n}.{extension}", std::process::id());
    let path = std::env::temp_dir().join(name);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    Ok(TempFile {
        path,
        file: Some(file),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_files_get_different_names() {
        let a = TempFile::create("probe", "txt").unwrap();
        let b = TempFile::create("probe", "txt").unwrap();
        assert_ne!(a.path(), b.path());
        assert!(a.path().is_file());
        assert!(b.path().is_file());
    }

    #[test]
    fn a_taken_name_is_not_reused() {
        let mut held = create_at("probe", "txt", 7).unwrap();
        held.write(b"keep").unwrap();
        let again = create_at("probe", "txt", 7);
        assert_eq!(again.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(held.path()).unwrap(), b"keep");
    }

    #[test]
    fn dropping_removes_the_file() {
        let path = {
            let file = TempFile::create("probe", "txt").unwrap();
            file.path().to_path_buf()
        };
        assert!(!path.exists());
    }
}
