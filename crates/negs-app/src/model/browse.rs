//! The Library workspace's browse state on the model: the virtual album
//! catalog (albums hold folders, folders hold photograph paths), the
//! sidebar's sets, search, folder scope, selection and the marks written to
//! each photograph's sidecar. The files and the maths are
//! `negs_library::browse`; this decides when they run and keeps the
//! preferences in step.

use std::path::{Path, PathBuf};

use negs_library::browse::{Browse, ImportReport, Known, Set, Sort};
use negs_library::catalog::Catalog;
use negs_library::delete::{Bin, DeletePlan, Question};
use negs_library::{Flag, Item};
use serde_json::{Map, Value};

use super::library_map::{Step, to_json, to_value};
use super::{LibraryKey, Model, Workspace, dirty};

/// The app version written into a sidecar a Library mark makes.
const APP: &str = env!("CARGO_PKG_VERSION");

/// The known table's one key: the catalog is the library, not a root.
const KNOWN: &str = "catalog";

/// Folder made in an album on its first import.
const PHOTOS: &str = "Photos";

impl Model {
    // MARK: The catalog

    pub fn library_browse(&self) -> &Browse {
        &self.browse
    }

    pub fn browse_mut(&mut self) -> &mut Browse {
        &mut self.browse
    }

    /// The Library's albums and the remembered paths of files gone offline,
    /// from the DuckDB catalog; older preferences JSON is the migration source.
    pub fn library_restore(&mut self) {
        let catalog = negs_library::catalog_db::CatalogDb::user_default()
            .load()
            .ok()
            .flatten()
            .or_else(|| {
                self.prefs
                    .library
                    .catalog
                    .as_ref()
                    .map(|value| Catalog::from_json(&to_json(value)))
            })
            .unwrap_or_default();
        self.browse.set_catalog(catalog);
        self.browse.set_known(self.library_known_table());
    }

    /// Remembers the hierarchy in DuckDB, and mirrors it in preferences for
    /// older builds, so albums, folders and photographs survive a relaunch.
    fn library_save_catalog(&mut self) {
        let database = negs_library::catalog_db::CatalogDb::user_default();
        if let Err(error) = database.save(self.browse.catalog()) {
            self.refuse(&format!("Could not save the catalog database: {error}"));
        }
        self.prefs.library.catalog = Some(to_value(&self.browse.catalog().to_json()));
        self.prefs.save();
    }

    /// Makes album, shows it, reads sheet again.
    pub fn library_new_album(&mut self, name: &str) -> Result<String, String> {
        let album = self.browse.new_album(name)?;
        self.library_save_catalog();
        self.library_read()?;
        self.library_folder(Some(album.clone()));
        Ok(album)
    }

    /// Makes a virtual folder in the album the rail shows, else the first
    /// album, and reads the sheet again so it appears.
    pub fn library_new_folder(&mut self, name: &str) -> Result<String, String> {
        let album = self
            .browse
            .folder_filter()
            .map(|scope| scope.split('/').next().unwrap_or(scope).to_string())
            .or_else(|| {
                self.browse
                    .catalog()
                    .albums
                    .first()
                    .map(|album| album.name.clone())
            })
            .ok_or("Make an album first.")?;
        let made = self.browse.new_folder(&album, name)?;
        self.library_save_catalog();
        self.library_read()?;
        self.library_folder(Some(made.clone()));
        Ok(made)
    }

    /// A photograph's folder joins the catalog: the album the rail shows, else
    /// the first, else a new "Library" album. Files stay put.
    pub fn library_adopt_folder(&mut self, folder: &Path) -> Result<usize, String> {
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Library".into());
        let album = self
            .browse
            .folder_filter()
            .and_then(|scope| scope.split('/').next())
            .map(str::to_string)
            .or_else(|| {
                self.browse
                    .catalog()
                    .albums
                    .first()
                    .map(|album| album.name.clone())
            })
            .unwrap_or_else(|| "Library".into());
        if self.browse.catalog().album(&album).is_none() {
            self.browse.new_album(&album)?;
        }
        let scope = match self.browse.catalog().album(&album).and_then(|album| album.folders.iter().find(|f| f.name == name)) {
            Some(_) => format!("{album}/{name}"),
            None => self.browse.new_folder(&album, &name)?,
        };
        self.browse.import(&scope, &[folder.to_path_buf()]);
        self.library_save_catalog();
        let read = self.library_read();
        self.library_folder(Some(scope));
        read
    }

    /// The catalog folder that holds `path`, as "Album/Folder".
    pub fn library_scope_of(&self, path: &Path) -> Option<String> {
        self.browse
            .photos()
            .iter()
            .find(|photo| photo.file.path.as_path() == path)
            .map(|photo| photo.folder.clone())
    }

    /// Puts an opened photograph in the catalog, in its folder, and selects
    /// it; a new folder joins the current album first.
    pub fn library_ensure(&mut self, path: &Path) {
        let Some(folder) = path.parent().map(Path::to_path_buf) else {
            return;
        };
        if self.library_scope_of(path).is_none() {
            let _ = self.library_adopt_folder(&folder);
        }
        if let Some(scope) = self.library_scope_of(path) {
            self.browse.set_folder(Some(scope));
            self.browse.selection_mut().select(&Item::photo(path));
            self.mark(dirty::CHROME | dirty::STRIP);
        }
    }

    /// Reads the catalog again, as Rescan does: what is on disk now, with the
    /// marks in the sidecars beside each photograph.
    pub fn library_read(&mut self) -> Result<usize, String> {
        let pairing = !self.prefs.library.separate_camera_jpegs;
        let sidecars = self.prefs.library.sidecars();
        let read = self.browse.scan(pairing, sidecars);
        match &read {
            Ok(_) => {
                self.library_remember_known();
                self.cull_apply_cache();
                self.mark(dirty::CHROME | dirty::STRIP);
            }
            Err(reason) => {
                self.error = Some(reason.clone());
                self.mark(dirty::ERROR | dirty::CHROME);
            }
        }
        read
    }

    /// The photograph opens in Develop, saving the one before: double click,
    /// Return or Develop in the Library. Its folder goes with it.
    pub fn library_open(&mut self, item: Item) -> bool {
        if !self.browse.photos().iter().any(|photo| photo.file.path == item.photo) {
            return false;
        }
        if let Some(scope) = self.library_scope_of(&item.photo) {
            self.browse.set_folder(Some(scope));
        }
        self.browse.selection_mut().select(&item);
        self.open_item(item);
        self.workspace == Workspace::Develop && self.source.is_some()
    }

    // MARK: What the rail and the sheet show

    pub fn library_set(&mut self, set: Set) {
        self.browse.set_set(set);
        self.library_changed();
    }

    pub fn library_folder(&mut self, folder: Option<String>) {
        self.browse.set_folder(folder);
        self.library_changed();
    }

    pub fn library_search(&mut self, search: &str) {
        self.browse.set_search(search);
        self.library_changed();
    }

    pub fn library_sort(&mut self, sort: Sort) {
        self.browse.set_sort(sort);
        self.library_changed();
    }

    pub fn library_click(&mut self, item: &Item, command: bool, shift: bool) {
        self.browse.click(item, command, shift);
        self.library_changed();
    }

    pub fn library_select_all(&mut self) {
        self.browse.select_all();
        self.library_changed();
    }

    fn library_changed(&mut self) {
        self.mark(dirty::CHROME | dirty::STRIP);
    }

    // MARK: Marks

    /// A rating or flag key, or its menu item, in the Library: the whole
    /// selection, or the current photograph, written to their sidecars.
    pub fn browse_key(&mut self, key: LibraryKey) -> bool {
        let targets = self.browse.targets();
        self.browse_mark(&targets, key)
    }

    /// A rating or flag chosen for `items` alone: the inspector's stars, the
    /// Review rail's buttons.
    pub fn browse_mark(&mut self, items: &[Item], key: LibraryKey) -> bool {
        if items.is_empty() {
            return false;
        }
        let (changed, failure) = match key {
            LibraryKey::Rate(stars) => self.browse.set_rating(items, stars, APP),
            LibraryKey::Raise => self.browse.change_rating(items, 1, APP),
            LibraryKey::Lower => self.browse.change_rating(items, -1, APP),
            LibraryKey::Pick => self.browse.set_flag(items, Some(Flag::Pick), APP),
            LibraryKey::Maybe => self.browse.set_flag(items, Some(Flag::Maybe), APP),
            LibraryKey::Reject => self.browse.set_flag(items, Some(Flag::Reject), APP),
            LibraryKey::Unflag => self.browse.set_flag(items, None, APP),
        };
        if let Some(reason) = failure {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        if changed > 0 {
            self.after_browse_mark(items);
        }
        changed > 0
    }

    /// After a catalog mark: the folder library follows, the known table
    /// keeps the marks, and the chrome redraws.
    pub(super) fn after_browse_mark(&mut self, items: &[Item]) {
        self.library_marks_written(items);
        self.library_remember_known();
        if self.library_filter().active() {
            let order = self.shown_items();
            self.move_on(items, &order);
        }
        self.mark(dirty::CHROME | dirty::STRIP | dirty::STATUS);
    }

    // MARK: Deleting

    /// The question before moving `items` to the bin, and whether it must be
    /// asked (always on a volume without one). None when nothing would go.
    pub fn browse_delete_question(&self, items: &[Item]) -> Option<(DeletePlan, Question, bool)> {
        let bin = super::recycle_bin::RecycleBin;
        let plan = self.browse.delete_plan(items);
        if plan.is_empty() {
            return None;
        }
        let permanent = self.browse.delete_is_permanent(&plan, &bin);
        let question = self.browse.delete_question(&plan, permanent, &bin);
        Some((plan, question, permanent))
    }

    /// Moves the plan's files to the bin as one undo step, then reads the
    /// catalog again. The photograph where the deleted one stood becomes
    /// current (`deletePhotos`). Returns how many files went.
    pub fn browse_delete(&mut self, plan: DeletePlan, permanent: bool) -> Result<usize, String> {
        let order: Vec<Item> = self.browse.shown().iter().map(|photo| photo.item()).collect();
        let index = self.browse.selection().current().and_then(|current| order.iter().position(|item| item == current));
        let mut bin = super::recycle_bin::RecycleBin;
        let (moved, failure) = self.browse.delete(&plan, permanent, &mut bin);
        let count = plan.files.len();
        if !permanent && !moved.is_empty() {
            let label = format!("Move to {}", bin.name());
            self.undo.undo.push((Step::BrowseTrash { moved }, label.into()));
            self.undo.redo.clear();
            self.mark(dirty::CHROME);
        }
        let _ = self.library_read();
        if let Some(index) = index {
            let next = self.browse.shown().get(index.min(self.browse.shown().len().saturating_sub(1))).map(|photo| photo.item());
            if let Some(item) = next {
                self.browse.selection_mut().select(&item);
            }
        }
        self.mark(dirty::CHROME | dirty::STRIP | dirty::STATUS);
        match failure {
            Some(reason) => {
                self.error = Some(reason.clone());
                self.mark(dirty::ERROR);
                Err(reason)
            }
            None => Ok(count),
        }
    }

    /// Undo and Redo of a Library delete: put the files back, or send them to
    /// the bin again.
    pub(super) fn browse_undo(
        &mut self,
        moved: Vec<(PathBuf, PathBuf)>,
        action: std::borrow::Cow<'static, str>,
        undoing: bool,
    ) {
        let mut bin = super::recycle_bin::RecycleBin;
        let restored = if undoing {
            let back = self.browse.restore(&moved, &mut bin);
            if !back.is_empty() {
                self.undo.redo.push((
                    Step::BrowseTrash {
                        moved: back.clone(),
                    },
                    action,
                ));
            }
            back
        } else {
            let mut again = Vec::new();
            for (_, original) in &moved {
                if let Ok(landed) = bin.trash(original) {
                    again.push((landed, original.clone()));
                }
            }
            if !again.is_empty() {
                self.undo.undo.push((
                    Step::BrowseTrash {
                        moved: again.clone(),
                    },
                    action,
                ));
            }
            again
        };
        let _ = self.library_read();
        if let Some((_, original)) = restored.first() {
            let item = self.browse.photos().iter().find(|photo| &photo.file.path == original).map(|photo| photo.item());
            if let Some(item) = item {
                self.browse.selection_mut().select(&item);
            }
        }
        self.mark(dirty::CHROME | dirty::STRIP | dirty::STATUS);
    }

    // MARK: Imports

    /// Lists `sources` in folder rail shows; album gets `Photos` folder on
    /// first import. Photographs stay put. None until scope chosen.
    pub fn library_import(&mut self, sources: &[PathBuf]) -> Option<ImportReport> {
        let scope = self
            .browse
            .folder_filter()
            .map(str::to_string)
            .or_else(|| {
                self.browse
                    .catalog()
                    .albums
                    .first()
                    .map(|album| album.name.clone())
            })?;
        let scope = if scope.contains('/') {
            scope
        } else {
            let has_photos = self
                .browse
                .catalog()
                .album(&scope)
                .is_some_and(|album| album.folders.iter().any(|folder| folder.name == PHOTOS));
            if has_photos {
                format!("{scope}/{PHOTOS}")
            } else {
                match self.browse.new_folder(&scope, PHOTOS) {
                    Ok(made) => made,
                    Err(reason) => {
                        return Some(ImportReport {
                            failures: vec![reason],
                            ..Default::default()
                        });
                    }
                }
            }
        };
        let report = self.browse.import(&scope, sources);
        if report.imported > 0 {
            self.library_save_catalog();
            let _ = self.library_read();
            self.library_folder(Some(scope));
        }
        Some(report)
    }

    // MARK: Remembered paths

    /// The known paths and marks, as the preferences keep them: a removed
    /// drive or card keeps the ratings and flags it had.
    fn library_known_table(&self) -> Known {
        self.prefs
            .library
            .known
            .as_ref()
            .and_then(|tables| tables.get(KNOWN))
            .map(|table| Known::from_json(&to_json(table)))
            .unwrap_or_default()
    }

    /// Writes the known paths and marks back.
    pub(super) fn library_remember_known(&mut self) {
        let mut tables: Map<String, Value> = self
            .prefs
            .library
            .known
            .as_ref()
            .and_then(Value::as_object)
            .map(|tables| tables.clone())
            .unwrap_or_default();
        tables.insert(KNOWN.into(), to_value(&self.browse.known().to_json()));
        self.prefs.library.known = Some(Value::Object(tables));
        self.prefs.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// New album selected; first import makes and selects `Photos`.
    #[test]
    fn album_import_makes_and_selects_photos_folder() {
        crate::model::harness::isolated(
            concat!(module_path!(), "::album_import_makes_and_selects_photos_folder"),
            || {
                let dir = std::env::temp_dir().join(format!("negs-album-import-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                let photo = dir.join("frame.jpg");
                std::fs::write(&photo, b"jpeg").unwrap();

                let mut model = Model::new(crate::session::Preferences::default());
                model.library_new_album("Trip").unwrap();
                assert_eq!(model.browse.folder_filter(), Some("Trip"));

                let report = model.library_import(std::slice::from_ref(&photo)).unwrap();
                assert_eq!(report.imported, 1);
                // Folder made, selected, and the sheet lists the photograph.
                assert_eq!(model.browse.folder_filter(), Some("Trip/Photos"));
                let album = model.browse.catalog().album("Trip").unwrap();
                assert!(album.folders.iter().any(|folder| folder.name == PHOTOS));
                assert!(model.browse.shown().iter().any(|shown| shown.file.path == photo));

                let _ = std::fs::remove_dir_all(&dir);
            },
        );
    }

    /// Export takes the Library grid's selection, not the film strip's:
    /// three picked photographs export as three.
    #[test]
    fn export_takes_the_library_grid_selection() {
        crate::model::harness::isolated(
            concat!(module_path!(), "::export_takes_the_library_grid_selection"),
            || {
                let dir = std::env::temp_dir().join(format!("negs-export-selection-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                let photos: Vec<_> = (1..=3).map(|n| dir.join(format!("frame{n}.jpg"))).collect();
                for photo in &photos {
                    std::fs::write(photo, b"jpeg").unwrap();
                }

                let mut model = Model::new(crate::session::Preferences::default());
                model.library_new_album("Trip").unwrap();
                model.library_import(&photos).unwrap();
                let items: Vec<Item> = model.browse.shown().iter().map(|shown| shown.item()).collect();
                assert_eq!(items.len(), 3, "three photographs in the folder");
                model.browse.selection_mut().select_all_of(&items);
                model.workspace = Workspace::Library;

                // The chain a context menu runs: its targets become acting_on.
                let targets = model.context_targets(&items[1]);
                assert_eq!(targets.len(), 3, "the grid's selection, all of it");
                model.set_acting_on(Some(targets));
                assert_eq!(model.export_targets().len(), 3, "the menu's three export");
                assert!(!model.exports_single(), "a batch of three, not a single export");
                model.set_acting_on(None);
                assert_eq!(model.export_targets().len(), 3, "File › Export takes the grid too");

                let _ = std::fs::remove_dir_all(&dir);
            },
        );
    }

    /// Export takes the Develop filmstrip's selection too, not just the open
    /// photograph.
    #[test]
    fn export_takes_the_develop_strip_selection() {
        crate::model::harness::isolated(
            concat!(module_path!(), "::export_takes_the_develop_strip_selection"),
            || {
                let dir = std::env::temp_dir().join(format!("negs-export-strip-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                let photos: Vec<_> = (1..=3).map(|n| dir.join(format!("frame{n}.jpg"))).collect();
                for photo in &photos {
                    std::fs::write(photo, b"jpeg").unwrap();
                }

                let mut model = Model::new(crate::session::Preferences::default());
                model.library_new_album("Trip").unwrap();
                model.library_import(&photos).unwrap();
                model.source = Some(photos[1].clone());
                model.library_ensure(&photos[1]);
                model.workspace = Workspace::Develop;
                model.prefs.filmstrip_visible = true;
                let items: Vec<Item> = model.develop_items();
                assert_eq!(items.len(), 3, "three photographs on the strip");
                model.browse.selection_mut().select_all_of(&items);

                assert_eq!(model.edit_targets().len(), 3, "the strip's selection");
                assert_eq!(model.export_targets().len(), 3, "Export takes the strip too");
                assert!(!model.exports_single(), "three photographs, not one");

                let one = items.iter().find(|item| item.photo != photos[1]).cloned().unwrap();
                model.browse.selection_mut().select(&one);
                assert_eq!(model.export_targets(), vec![one], "a one-photo strip selection is not the open photo");
                assert!(!model.exports_single(), "the selected photo is not open");

                let _ = std::fs::remove_dir_all(&dir);
            },
        );
    }

    /// Opening a file puts it in the catalog, in a folder, and selects it.
    #[test]
    fn opening_a_file_puts_it_in_the_catalog_and_selects_it() {
        crate::model::harness::isolated(
            concat!(module_path!(), "::opening_a_file_puts_it_in_the_catalog_and_selects_it"),
            || {
                let dir = std::env::temp_dir().join(format!("negs-open-catalog-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                let photo = dir.join("frame.jpg");
                std::fs::write(&photo, b"jpeg").unwrap();

                let mut model = Model::new(crate::session::Preferences::default());
                model.source = Some(photo.clone());
                model.library_ensure(&photo);
                let scope = model.library_scope_of(&photo).expect("in the catalog");
                assert_eq!(model.browse.folder_filter(), Some(scope.as_str()));
                assert!(model.browse.selection().contains(&Item::photo(&photo)));
                assert!(model.develop_items().iter().any(|item| item.photo == photo));
                assert_eq!(model.library_scope_of_source().as_deref(), Some(scope.as_str()));

                let _ = std::fs::remove_dir_all(&dir);
            },
        );
    }
}
