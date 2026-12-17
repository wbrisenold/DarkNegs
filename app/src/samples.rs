//! A small, openly licensed sample set, unpacked into app data so the first
//! Library shows photographs instead of an empty grid.

use std::path::{Path, PathBuf};

/// Terms of the set, written beside the copies so they travel with them.
const LICENSE: &str = include_str!("../assets/samples/LICENSE.txt");
const README: &str = include_str!("../assets/samples/README.md");

/// The bundled photographs and the names the Library shows.
pub const SAMPLES: &[(&str, &[u8])] = &[
    (
        "Morning Coast.jpg",
        include_bytes!("../assets/samples/Morning Coast.jpg"),
    ),
    (
        "Window Portrait.jpg",
        include_bytes!("../assets/samples/Window Portrait.jpg"),
    ),
    (
        "Lemons and Jug.jpg",
        include_bytes!("../assets/samples/Lemons and Jug.jpg"),
    ),
    (
        "Rain at Dusk.jpg",
        include_bytes!("../assets/samples/Rain at Dusk.jpg"),
    ),
];

/// Writes the samples into the app's data folder. A copy already there stays:
/// the user may have edited it.
pub fn install() -> Result<PathBuf, String> {
    let folder = negs_app::session::settings_dir().join("Sample Library");
    install_in(&folder)
}

fn install_in(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("The sample library could not be made: {error}"))?;
    for (name, bytes) in SAMPLES {
        let path = folder.join(name);
        if path.is_file() {
            continue;
        }
        negs_app::session::write_atomic(&path, bytes).map_err(|error| {
            format!("The sample photograph {name} could not be written: {error}")
        })?;
    }
    negs_app::session::write_atomic(&folder.join("LICENSE.txt"), LICENSE.as_bytes())
        .map_err(|error| format!("The sample licence could not be written: {error}"))?;
    negs_app::session::write_atomic(&folder.join("README.md"), README.as_bytes())
        .map_err(|error| format!("The sample readme could not be written: {error}"))?;
    Ok(folder.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_arrive_once_and_never_overwrite_an_edited_copy() {
        let folder = std::env::temp_dir().join(format!("negs-samples-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        install_in(&folder).unwrap();
        let photos = std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg"))
            })
            .count();
        assert_eq!(photos, SAMPLES.len());
        assert_eq!(
            negs_library::folder::listing(&folder, true)
                .unwrap()
                .photos
                .len(),
            SAMPLES.len()
        );
        let licence = std::fs::read_to_string(folder.join("LICENSE.txt")).unwrap();
        assert!(licence.contains("CC0"), "the copies carry their terms");
        let first = folder.join(SAMPLES[0].0);
        std::fs::write(&first, b"edited").unwrap();
        install_in(&folder).unwrap();
        assert_eq!(
            std::fs::read(&first).unwrap(),
            b"edited",
            "kept the user's copy"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
