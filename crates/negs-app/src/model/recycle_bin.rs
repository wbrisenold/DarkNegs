//! Linux Trash implementation for the library bin.

use std::io;
use std::path::{Path, PathBuf};

pub struct RecycleBin;

fn other(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

mod linux {
    use super::*;

    fn trash_dir() -> PathBuf {
        if let Some(dir) = std::env::var_os("NEGS_TRASH_DIR") {
            return PathBuf::from(dir);
        }
        if cfg!(test) {
            return std::env::temp_dir().join(format!("negs-test-trash-{}", std::process::id()));
        }
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
            .join("Trash/files")
    }

    /// Reserves `candidate` by creating it: false when another writer has
    /// it already. A rename then replaces only this empty file.
    fn reserve(candidate: &Path) -> io::Result<bool> {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(candidate) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn unique_dest(trash: &Path, file: &Path) -> io::Result<PathBuf> {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let ext = file.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let mut candidates = vec![trash.join(&name)];
        candidates.extend((2..10_000).map(|n| trash.join(format!("{stem} {n}{ext}"))));
        for candidate in candidates {
            if reserve(&candidate)? {
                return Ok(candidate);
            }
        }
        Err(other("The Trash folder has no free name for it."))
    }

    /// Moves a reserved file in. Across devices the copy must be complete
    /// before the source goes: a short or changed copy leaves both.
    fn move_file(from: &Path, to: &Path) -> io::Result<()> {
        match std::fs::rename(from, to) {
            Ok(()) => Ok(()),
            Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
                let expected = std::fs::metadata(from)?.len();
                let copied = std::fs::copy(from, to)?;
                if copied != expected {
                    let _ = std::fs::remove_file(to);
                    return Err(other(format!("Only {copied} of {expected} bytes reached the Trash; the file is left as it is.")));
                }
                // Reopen the copy, check its length and sync it and its
                // folder before the source goes.
                let handle = std::fs::File::open(to)?;
                if handle.metadata()?.len() != expected {
                    let _ = std::fs::remove_file(to);
                    return Err(other(
                        "The copy in the Trash is incomplete; the file is left as it is.",
                    ));
                }
                handle.sync_all()?;
                if let Some(parent) = to.parent() {
                    std::fs::File::open(parent)?.sync_all()?;
                }
                if let Err(error) = std::fs::remove_file(from) {
                    let _ = std::fs::remove_file(to);
                    return Err(other(format!("The copy reached the Trash, but the original could not be removed: {error}")));
                }
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    impl negs_library::Bin for RecycleBin {
        fn name(&self) -> &'static str {
            "Trash"
        }

        fn available(&self, folder: &Path) -> bool {
            folder.exists()
        }

        fn trash(&mut self, file: &Path) -> io::Result<PathBuf> {
            let trash = trash_dir();
            let info_dir = trash.parent().unwrap_or(&trash).join("info");
            std::fs::create_dir_all(&trash)?;
            std::fs::create_dir_all(&info_dir)?;
            let dest = unique_dest(&trash, file)?;
            move_file(file, &dest)?;
            // Freedesktop Trash spec: a `.trashinfo` sidecar records the
            // original path and the deletion time, so the file can be restored
            // and the trash listed by other tools.
            let info = info_dir.join(format!("{}.trashinfo", dest.file_name().unwrap_or_default().to_string_lossy()));
            let deletion_date = crate::platform::iso_utc(std::time::SystemTime::now());
            let deletion_date = deletion_date.split('.').next().unwrap_or(&deletion_date).to_owned();
            let original = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
            let body = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", original.display(), deletion_date);
            let _ = std::fs::write(info, body);
            Ok(dest)
        }

        fn put_back(&mut self, trashed: &Path, original: &Path) -> io::Result<()> {
            if original.exists() {
                return Err(other(format!("“{}” is already there.", original.file_name().unwrap_or_default().to_string_lossy())));
            }
            move_file(trashed, original)?;
            // Remove the freedesktop `.trashinfo` sidecar if one was written.
            if let Some(parent) = trashed.parent() {
                if let Some(info_dir) = parent.parent().map(|p| p.join("info")) {
                    let info = info_dir.join(format!("{}.trashinfo", trashed.file_name().unwrap_or_default().to_string_lossy()));
                    let _ = std::fs::remove_file(info);
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use negs_library::Bin;

    /// Scratch file goes to Trash and returns byte for byte.
    #[test]
    fn a_file_goes_to_the_recycle_bin_and_back() {
        crate::thumbnail::com_thread();
        let folder = std::env::temp_dir().join(format!("negs-bin-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Scratch.negs");
        std::fs::write(&file, b"{\"scratch\":true}").unwrap();
        let mut bin = RecycleBin;
        assert_eq!(bin.name(), "Trash");
        if !bin.available(&folder) {
            eprintln!("{} has no {}: skipped", folder.display(), bin.name());
            return;
        }
        let trashed = bin.trash(&file).unwrap();
        assert!(!file.exists());
        assert!(trashed.exists(), "{}", trashed.display());
        bin.put_back(&trashed, &file).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"{\"scratch\":true}");
        assert!(!trashed.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
