//! `DuckDB` catalog store: albums, folders and their photographs in one local
//! database file. `Catalog` stays the pure model; this writes and reads it.

use std::path::{Path, PathBuf};

use duckdb::{Connection, params};

use crate::catalog::{Album, Catalog, Folder};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS albums (name VARCHAR PRIMARY KEY, position INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS folders (album VARCHAR NOT NULL, name VARCHAR NOT NULL, position INTEGER NOT NULL, PRIMARY KEY (album, name));
CREATE TABLE IF NOT EXISTS folder_photos (album VARCHAR NOT NULL, folder VARCHAR NOT NULL, position INTEGER NOT NULL, path VARCHAR NOT NULL, PRIMARY KEY (album, folder, position));
";

/// Catalog database at one local path.
#[derive(Debug)]
pub struct CatalogDb {
    path: PathBuf,
}

impl CatalogDb {
    /// Database stored at `path`.
    pub fn at(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    /// `$XDG_DATA_HOME/negs/catalog.duckdb`, else
    /// `$HOME/.local/share/negs/catalog.duckdb`.
    pub fn user_default() -> Self {
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        Self::at(root.join("negs").join("catalog.duckdb"))
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the stored catalog, or `None` when the database has no file yet.
    ///
    /// # Errors
    ///
    /// Returns a message when the database cannot be opened or read.
    pub fn load(&self) -> Result<Option<Catalog>, String> {
        if !self.path.is_file() {
            return Ok(None);
        }
        let conn = Connection::open(&self.path).map_err(|error| error.to_string())?;
        conn.execute_batch(SCHEMA)
            .map_err(|error| error.to_string())?;
        let mut album_stmt = conn
            .prepare("SELECT name FROM albums ORDER BY position")
            .map_err(|error| error.to_string())?;
        let album_names: Vec<String> = album_stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|error| error.to_string())?;
        let mut albums = Vec::with_capacity(album_names.len());
        for album in album_names {
            let mut folder_stmt = conn
                .prepare("SELECT name FROM folders WHERE album = ? ORDER BY position")
                .map_err(|error| error.to_string())?;
            let folder_names: Vec<String> = folder_stmt
                .query_map(params![album.as_str()], |row| row.get::<_, String>(0))
                .map_err(|error| error.to_string())?
                .collect::<Result<_, _>>()
                .map_err(|error| error.to_string())?;
            let mut folders = Vec::with_capacity(folder_names.len());
            for folder in folder_names {
                let mut photo_stmt = conn
                    .prepare("SELECT path FROM folder_photos WHERE album = ? AND folder = ? ORDER BY position")
                    .map_err(|error| error.to_string())?;
                let photos: Vec<PathBuf> = photo_stmt
                    .query_map(params![album.as_str(), folder.as_str()], |row| {
                        row.get::<_, String>(0)
                    })
                    .map_err(|error| error.to_string())?
                    .collect::<Result<Vec<String>, _>>()
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .map(PathBuf::from)
                    .collect();
                folders.push(Folder {
                    name: folder,
                    photos,
                });
            }
            albums.push(Album {
                name: album,
                folders,
            });
        }
        Ok(Some(Catalog { albums }))
    }

    /// Replaces the stored catalog in one transaction.
    ///
    /// # Errors
    ///
    /// Returns a message when the database cannot be opened or written.
    pub fn save(&self, catalog: &Catalog) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut conn = Connection::open(&self.path).map_err(|error| error.to_string())?;
        conn.execute_batch(SCHEMA)
            .map_err(|error| error.to_string())?;
        let transaction = conn.transaction().map_err(|error| error.to_string())?;
        transaction
            .execute_batch("DELETE FROM folder_photos; DELETE FROM folders; DELETE FROM albums;")
            .map_err(|error| error.to_string())?;
        for (album_index, album) in catalog.albums.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO albums (name, position) VALUES (?, ?)",
                    params![
                        album.name.clone(),
                        i64::try_from(album_index).unwrap_or(i64::MAX)
                    ],
                )
                .map_err(|error| error.to_string())?;
            for (folder_index, folder) in album.folders.iter().enumerate() {
                transaction
                    .execute(
                        "INSERT INTO folders (album, name, position) VALUES (?, ?, ?)",
                        params![
                            album.name.clone(),
                            folder.name.clone(),
                            i64::try_from(folder_index).unwrap_or(i64::MAX)
                        ],
                    )
                    .map_err(|error| error.to_string())?;
                for (photo_index, photo) in folder.photos.iter().enumerate() {
                    transaction
                        .execute(
                            "INSERT INTO folder_photos (album, folder, position, path) VALUES (?, ?, ?, ?)",
                            params![
                                album.name.clone(),
                                folder.name.clone(),
                                i64::try_from(photo_index).unwrap_or(i64::MAX),
                                photo.to_string_lossy().into_owned()
                            ],
                        )
                        .map_err(|error| error.to_string())?;
                }
            }
        }
        transaction.commit().map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_round_trips_through_duckdb() {
        let dir = std::env::temp_dir().join(format!("negs-catalog-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = CatalogDb::at(dir.join("catalog.duckdb"));
        assert!(db.load().unwrap().is_none());
        let mut catalog = Catalog::default();
        catalog.add_album("Trip").unwrap();
        let scope = catalog.add_folder("Trip", "Day 1").unwrap();
        let photo = dir.join("a.jpg");
        std::fs::write(&photo, b"x").unwrap();
        catalog
            .add_photos(&scope, std::slice::from_ref(&photo))
            .unwrap();
        db.save(&catalog).unwrap();
        let loaded = db.load().unwrap().unwrap();
        assert_eq!(loaded, catalog);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
