//! Show written files in the desktop's file manager.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Show `paths` in the file manager, selected when its D-Bus service exists.
/// Falls back to the first file's folder. Off the UI thread: a slow service
/// must not freeze the click.
pub fn show(paths: &[PathBuf]) {
    let files: Vec<PathBuf> = paths
        .iter()
        .filter(|path| path.is_file())
        .cloned()
        .collect();
    if files.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        // Folio can ACK ShowItems without opening window; open parent first.
        if let Some(folder) = files[0].parent() {
            open_folder(folder);
        }
        let _ = show_items(&files);
    });
}

/// Open a folder in the file manager.
pub fn open_folder(folder: &Path) {
    let _ = Command::new("xdg-open").arg(folder).spawn();
}

fn show_items(paths: &[PathBuf]) -> bool {
    let uris: Vec<String> = paths
        .iter()
        .map(|path| format!("'{}'", file_uri(path)))
        .collect();
    let array = format!("[{}]", uris.join(", "));
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.FileManager1",
            "--object-path",
            "/org/freedesktop/FileManager1",
            "--method",
            "org.freedesktop.FileManager1.ShowItems",
        ])
        .arg(array)
        .arg("")
        .status()
        .is_ok_and(|status| status.success())
}

fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                uri.push(byte as char)
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::file_uri;
    use std::path::Path;

    #[test]
    fn a_file_uri_escapes_spaces_and_hashes() {
        assert_eq!(
            file_uri(Path::new("/home/ken/a b#1.jpg")),
            "file:///home/ken/a%20b%231.jpg"
        );
        assert_eq!(
            file_uri(Path::new("/home/ken/plain.jpg")),
            "file:///home/ken/plain.jpg"
        );
    }
}
