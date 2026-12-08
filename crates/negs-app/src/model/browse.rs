//! The Library workspace's browse state on the model: one root folder, the
//! tree read under it, the sidebar's sets, search, folder scope, selection
//! and the marks written to each photograph's sidecar (`MediaLibrary.swift`).
//! The files and the maths are `negs_library::browse`; this decides when they
//! run and keeps the preferences in step.

use std::path::{Path, PathBuf};

use negs_library::browse::{Browse, ImportReport, Known, Set, Sort};
use negs_library::delete::{Bin, DeletePlan, Question};
use negs_library::{Flag, Item};
use serde_json::{Map, Value};

use super::library_map::{Step, to_json, to_value};
use super::{LibraryKey, Model, Workspace, dirty};

/// The app version written into a sidecar a Library mark makes.
const APP: &str = env!("CARGO_PKG_VERSION");

impl Model {
    // MARK: The root

    pub fn library_root(&self) -> Option<&Path> {
        self.browse.root()
    }

    pub fn library_browse(&self) -> &Browse {
        &self.browse
    }

    pub fn browse_mut(&mut self) -> &mut Browse {
        &mut self.browse
    }

    /// The Library's tree as it was last read, and the remembered paths of
    /// files gone offline, from the preferences.
    pub fn library_restore(&mut self) {
        if let Some(root) = self.prefs.library.root.clone() {
            self.browse.set_root(Some(root.clone()));
            let known = self.library_known_table(&root);
            self.browse.set_known(known);
        }
    }

    /// Chooses the Library's one root: the whole tree, read at once. The
    /// choice is remembered; the previous root's known paths stay its own.
    pub fn library_choose_root(&mut self, root: &Path) -> Result<usize, String> {
        self.browse.set_root(Some(root.to_path_buf()));
        let known = self.library_known_table(root);
        self.browse.set_known(known);
        let read = self.library_read();
        if read.is_ok() {
            self.prefs.library.root = Some(root.to_path_buf());
            self.prefs.save();
        }
        read
    }

    /// Reads the tree again, as Rescan does: what is on disk now, with the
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
    /// tree again. The photograph where the deleted one stood becomes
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

    // MARK: Folders and imports

    /// Makes a folder in the folder the rail shows, or at the root, and reads
    /// the tree again so it appears.
    pub fn library_new_folder(&mut self, name: &str) -> Result<String, String> {
        let parent = self.browse.folder_filter().map(str::to_string);
        let made = self.browse.new_folder(parent.as_deref(), name)?;
        self.library_read()?;
        self.library_folder(Some(made.clone()));
        Ok(made)
    }

    /// Copies photographs and their sidecars into the folder the rail shows,
    /// or the root. Originals stay where they are.
    pub fn library_import(&mut self, sources: &[PathBuf]) -> Option<ImportReport> {
        let root = self.browse.root().map(Path::to_path_buf)?;
        let destination = match self.browse.folder_filter().map(str::to_string) {
            Some(folder) if !folder.is_empty() => root.join(folder),
            _ => root,
        };
        let report = self.browse.import(sources, &destination);
        if report.imported > 0 {
            let _ = self.library_read();
        }
        Some(report)
    }

    // MARK: Remembered paths

    /// The known paths and marks of `root`, as the preferences keep them.
    fn library_known_table(&self, root: &Path) -> Known {
        self.prefs
            .library
            .known
            .as_ref()
            .and_then(|tables| tables.get(&root.display().to_string()))
            .map(|table| Known::from_json(&to_json(table)))
            .unwrap_or_default()
    }

    /// Writes the current root's known paths and marks back, so a drive that
    /// goes offline keeps the ratings and flags it had.
    pub(super) fn library_remember_known(&mut self) {
        let Some(root) = self.browse.root().map(|root| root.display().to_string()) else { return };
        let mut tables: Map<String, Value> = self
            .prefs
            .library
            .known
            .as_ref()
            .and_then(Value::as_object)
            .map(|tables| tables.clone())
            .unwrap_or_default();
        tables.insert(root, to_value(&self.browse.known().to_json()));
        self.prefs.library.known = Some(Value::Object(tables));
        self.prefs.save();
    }
}
