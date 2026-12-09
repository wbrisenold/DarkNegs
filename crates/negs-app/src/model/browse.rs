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

impl Model {
    // MARK: The catalog

    pub fn library_browse(&self) -> &Browse {
        &self.browse
    }

    pub fn browse_mut(&mut self) -> &mut Browse {
        &mut self.browse
    }

    /// The Library's albums and the remembered paths of files gone offline,
    /// from the preferences.
    pub fn library_restore(&mut self) {
        let catalog = self
            .prefs
            .library
            .catalog
            .as_ref()
            .map(|value| Catalog::from_json(&to_json(value)))
            .unwrap_or_default();
        self.browse.set_catalog(catalog);
        self.browse.set_known(self.library_known_table());
    }

    /// Remembers the hierarchy, so albums, folders and their photographs
    /// survive a relaunch.
    fn library_save_catalog(&mut self) {
        self.prefs.library.catalog = Some(to_value(&self.browse.catalog().to_json()));
        self.prefs.save();
    }

    /// Makes an album, shows it and reads the sheet again.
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
            .or_else(|| self.browse.catalog().albums.first().map(|album| album.name.clone()))
            .ok_or("Make an album first.")?;
        let made = self.browse.new_folder(&album, name)?;
        self.library_save_catalog();
        self.library_read()?;
        self.library_folder(Some(made.clone()));
        Ok(made)
    }

    /// A photograph opened before any album existed becomes a folder of its
    /// own, in an album called "Library": the files stay where they are.
    pub fn library_adopt_folder(&mut self, folder: &Path) -> Result<usize, String> {
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Library".into());
        if self.browse.catalog().album("Library").is_none() {
            self.browse.new_album("Library")?;
        }
        let scope = match self.browse.catalog().album("Library").and_then(|album| album.folders.iter().find(|f| f.name == name)) {
            Some(_) => format!("Library/{name}"),
            None => self.browse.new_folder("Library", &name)?,
        };
        self.browse.import(&scope, &[folder.to_path_buf()]);
        self.library_save_catalog();
        self.library_read()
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
    /// Return or Develop in the Library.
    pub fn library_open(&mut self, item: Item) -> bool {
        if !self.browse.photos().iter().any(|photo| photo.file.path == item.photo) {
            return false;
        }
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
    pub fn browse_key(&mut self, key: LibraryKey) {
        let targets = self.browse.targets();
        self.browse_mark(&targets, key);
    }

    /// A rating or flag chosen for `items` alone: the inspector's stars, the
    /// Review rail's buttons.
    pub fn browse_mark(&mut self, items: &[Item], key: LibraryKey) {
        if items.is_empty() {
            return;
        }
        let (changed, failure) = match key {
            LibraryKey::Rate(stars) => self.browse.set_rating(items, stars, APP),
            LibraryKey::Raise => self.browse.change_rating(items, 1, APP),
            LibraryKey::Lower => self.browse.change_rating(items, -1, APP),
            LibraryKey::Pick => self.browse.set_flag(items, Some(Flag::Pick), APP),
            LibraryKey::Reject => self.browse.set_flag(items, Some(Flag::Reject), APP),
            LibraryKey::Unflag => self.browse.set_flag(items, None, APP),
        };
        if let Some(reason) = failure {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        if changed > 0 {
            self.library_remember_known();
            self.mark(dirty::CHROME | dirty::STRIP | dirty::STATUS);
        }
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
    pub(super) fn browse_undo(&mut self, moved: Vec<(PathBuf, PathBuf)>, action: std::borrow::Cow<'static, str>, undoing: bool) {
        let mut bin = super::recycle_bin::RecycleBin;
        let restored = if undoing {
            let back = self.browse.restore(&moved, &mut bin);
            self.undo.redo.push((Step::BrowseTrash { moved: moved.clone() }, action));
            back
        } else {
            let mut again = Vec::new();
            for (_, original) in &moved {
                if let Ok(landed) = bin.trash(original) {
                    again.push((landed, original.clone()));
                }
            }
            let back = again.len();
            self.undo.undo.push((Step::BrowseTrash { moved: again }, action));
            back
        };
        let _ = self.library_read();
        if restored > 0 && let Some((_, original)) = moved.first() {
            let item = self.browse.photos().iter().find(|photo| &photo.file.path == original).map(|photo| photo.item());
            if let Some(item) = item {
                self.browse.selection_mut().select(&item);
            }
        }
        self.mark(dirty::CHROME | dirty::STRIP | dirty::STATUS);
    }

    // MARK: Imports

    /// Lists `sources` in the folder the rail shows; an album gets a `Photos`
    /// folder on first import. Photographs stay put. None until a scope is chosen.
    pub fn library_import(&mut self, sources: &[PathBuf]) -> Option<ImportReport> {
        let scope = self.browse.folder_filter()?.to_string();
        let scope = if scope.contains('/') {
            scope
        } else {
            let has_photos = self
                .browse
                .catalog()
                .album(&scope)
                .is_some_and(|album| album.folders.iter().any(|folder| folder.name == "Photos"));
            if has_photos {
                format!("{scope}/Photos")
            } else {
                let made = self.browse.new_folder(&scope, "Photos").ok()?;
                self.library_save_catalog();
                made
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
