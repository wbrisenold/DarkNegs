//! The Library's albums and folders, as the app keeps them: a virtual
//! hierarchy over photographs that stay where they are. An album holds
//! folders; a folder holds the paths of the photographs imported into it.
//! Nothing is copied, moved or written beside them, so the same file can be
//! listed from anywhere on the machine.
//!
//! Pure: the front end reads and writes the JSON.

use crate::json::Json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The whole hierarchy. Album and folder names are unique at their level, so
/// a scope can be its `"Album/Folder"` path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    /// Albums in the order made.
    pub albums: Vec<Album>,
}

/// One album, holding folders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Album {
    /// Album name, unique among albums.
    pub name: String,
    /// Folders in the order made.
    pub folders: Vec<Folder>,
}

/// One folder in an album, holding photograph paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// Folder name, unique in its album.
    pub name: String,
    /// The photographs imported into it, in import order.
    pub photos: Vec<PathBuf>,
}

/// What an import added: photographs, and sources it could not use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// Photographs added.
    pub added: usize,
    /// Sources already present or not photographs.
    pub skipped: usize,
}

impl Catalog {
    /// The album named `name`, when present.
    pub fn album(&self, name: &str) -> Option<&Album> {
        self.albums.iter().find(|album| album.name == name)
    }

    /// The album named `name`, when present, for changes.
    pub fn album_mut(&mut self, name: &str) -> Option<&mut Album> {
        self.albums.iter_mut().find(|album| album.name == name)
    }

    /// The album and folder of an `"Album/Folder"` scope.
    pub fn folder(&self, scope: &str) -> Option<(&Album, &Folder)> {
        let (album, folder) = scope.split_once('/')?;
        let album = self.album(album)?;
        Some((album, album.folders.iter().find(|f| f.name == folder)?))
    }

    /// The folder of an `"Album/Folder"` scope, for changes.
    pub fn folder_mut(&mut self, scope: &str) -> Option<&mut Folder> {
        let (album, folder) = scope.split_once('/')?;
        self.album_mut(album)?
            .folders
            .iter_mut()
            .find(|f| f.name == folder)
    }

    /// Whether `scope` names an album or a folder.
    pub fn has_scope(&self, scope: &str) -> bool {
        match scope.split_once('/') {
            Some((album, folder)) => self
                .album(album)
                .is_some_and(|a| a.folders.iter().any(|f| f.name == folder)),
            None => self.album(scope).is_some(),
        }
    }

    /// Makes an album named `name`.
    ///
    /// # Errors
    ///
    /// Returns a message when the name is invalid or already used.
    pub fn add_album(&mut self, name: &str) -> Result<String, String> {
        let name = clean(name)?;
        if self.album(&name).is_some() {
            return Err(format!("“{name}” is already an album."));
        }
        self.albums.push(Album {
            name: name.clone(),
            folders: Vec::new(),
        });
        Ok(name)
    }

    /// Makes a folder in `album` and returns its `"Album/Folder"` scope.
    ///
    /// # Errors
    ///
    /// Returns a message when the album is missing, or the name is invalid or
    /// already used in that album.
    pub fn add_folder(&mut self, album: &str, name: &str) -> Result<String, String> {
        let name = clean(name)?;
        let album = self.album_mut(album).ok_or("Choose an album first.")?;
        if album.folders.iter().any(|f| f.name == name) {
            return Err(format!("“{name}” is already a folder here."));
        }
        let scope = format!("{}/{name}", album.name);
        album.folders.push(Folder {
            name,
            photos: Vec::new(),
        });
        Ok(scope)
    }

    /// Adds `sources` to the folder `scope`, a directory's photographs or
    /// the photographs named. Files stay where they are.
    ///
    /// # Errors
    ///
    /// Returns a message when the folder is missing.
    pub fn add_photos(&mut self, scope: &str, sources: &[PathBuf]) -> Result<Added, String> {
        let folder = self
            .folder_mut(scope)
            .ok_or("Choose a folder to import into.")?;
        let mut added = Added::default();
        let mut known: HashSet<PathBuf> = folder.photos.iter().cloned().collect();
        for source in sources {
            if source.is_dir() {
                let Ok(listing) = crate::folder::listing(source, true) else {
                    added.skipped += 1;
                    continue;
                };
                for photo in listing.photos {
                    if known.insert(photo.path.clone()) {
                        folder.photos.push(photo.path);
                        added.added += 1;
                    } else {
                        added.skipped += 1;
                    }
                }
            } else if crate::folder::is_photo(source) {
                let path = absolute(source);
                if known.insert(path.clone()) {
                    folder.photos.push(path);
                    added.added += 1;
                } else {
                    added.skipped += 1;
                }
            } else {
                added.skipped += 1;
            }
        }
        Ok(added)
    }

    /// Drops photographs that are gone from the disk.
    pub fn forget_missing(&mut self, gone: &[PathBuf]) {
        for album in &mut self.albums {
            for folder in &mut album.folders {
                folder.photos.retain(|photo| !gone.contains(photo));
            }
        }
    }

    /// Every photograph with its folder's `"Album/Folder"` scope.
    pub fn photos(&self) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        for album in &self.albums {
            for folder in &album.folders {
                for photo in &folder.photos {
                    out.push((format!("{}/{}", album.name, folder.name), photo.clone()));
                }
            }
        }
        out
    }

    /// How many photographs an album or a folder holds.
    pub fn count(&self, scope: &str) -> usize {
        match scope.split_once('/') {
            Some(_) => self
                .folder(scope)
                .map_or(0, |(_, folder)| folder.photos.len()),
            None => self.album(scope).map_or(0, |album| {
                album.folders.iter().map(|f| f.photos.len()).sum()
            }),
        }
    }

    /// The catalog as JSON.
    pub fn to_json(&self) -> Json {
        let albums = self
            .albums
            .iter()
            .map(|album| {
                let folders = album
                    .folders
                    .iter()
                    .map(|folder| {
                        Json::from_pairs([
                            ("name", Json::String(folder.name.clone())),
                            (
                                "photos",
                                Json::Array(
                                    folder
                                        .photos
                                        .iter()
                                        .map(|p| Json::String(p.display().to_string()))
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect();
                Json::from_pairs([
                    ("name", Json::String(album.name.clone())),
                    ("folders", Json::Array(folders)),
                ])
            })
            .collect();
        Json::from_pairs([("albums", Json::Array(albums))])
    }

    /// Reads a catalog from JSON; unreadable entries are skipped.
    pub fn from_json(json: &Json) -> Catalog {
        let mut catalog = Catalog::default();
        for album in json.get("albums").as_array().into_iter().flatten() {
            let Some(name) = album.get("name").as_str() else {
                continue;
            };
            let mut made = Album {
                name: name.to_string(),
                folders: Vec::new(),
            };
            for folder in album.get("folders").as_array().into_iter().flatten() {
                let Some(name) = folder.get("name").as_str() else {
                    continue;
                };
                let photos = folder
                    .get("photos")
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Json::as_str)
                    .map(PathBuf::from)
                    .collect();
                made.folders.push(Folder {
                    name: name.to_string(),
                    photos,
                });
            }
            catalog.albums.push(made);
        }
        catalog
    }
}

fn clean(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') || name.contains('/') {
        return Err("Use a name without slashes or a leading dot.".into());
    }
    Ok(name.to_string())
}

/// The path as the listings spell it: absolute, so a catalog entry does not
/// move with the working directory.
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn albums_hold_folders_and_round_trip() {
        let mut catalog = Catalog::default();
        catalog.add_album("Italy").unwrap();
        let scope = catalog.add_folder("Italy", "Day 1").unwrap();
        assert_eq!(scope, "Italy/Day 1");
        assert!(catalog.add_folder("Italy", "Day 1").is_err());
        assert!(catalog.add_album("Italy").is_err());
        assert!(catalog.add_album("a/b").is_err());
        assert!(catalog.add_folder("Nowhere", "x").is_err());
        assert_eq!(catalog.count("Italy"), 0);
        let again = Catalog::from_json(&catalog.to_json());
        assert_eq!(again, catalog);
        assert!(again.has_scope("Italy"));
        assert!(again.has_scope("Italy/Day 1"));
        assert!(!again.has_scope("Italy/Day 2"));
    }

    #[test]
    fn a_folder_takes_photographs_where_they_are() {
        let dir = std::env::temp_dir().join(format!("negs-catalog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("a.jpg");
        std::fs::write(&photo, b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let mut catalog = Catalog::default();
        catalog.add_album("Album").unwrap();
        let scope = catalog.add_folder("Album", "Folder").unwrap();
        let added = catalog
            .add_photos(&scope, &[photo.clone(), dir.join("notes.txt")])
            .unwrap();
        assert_eq!(
            added,
            Added {
                added: 1,
                skipped: 1
            }
        );
        // A second import of the same file adds nothing.
        assert_eq!(
            catalog
                .add_photos(&scope, std::slice::from_ref(&photo))
                .unwrap(),
            Added {
                added: 0,
                skipped: 1
            }
        );
        assert!(
            catalog
                .folder(&scope)
                .is_some_and(|(_, f)| f.photos[0].is_absolute())
        );
        assert_eq!(catalog.count("Album"), 1);
        catalog.forget_missing(&[photo]);
        assert_eq!(catalog.count("Album"), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
