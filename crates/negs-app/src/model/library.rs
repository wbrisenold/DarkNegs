//! The library glue: the open photograph's folder as a `negs_library::Library`
//! (its photographs, ratings, flags and per-photograph edits in `.negs`
//! sidecars), driven from the editor as `EditorModel`'s library half does
//! on the Mac. The library crate does the files; this decides when, and
//! keeps the editor in step: the open photograph's edits go to its sidecar a
//! second after the last change, on leaving it and at quit; the library's
//! undo steps share the editor's undo stack; another app's changes show when
//! the folder changes or the window is activated.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use negs_library::{
    Config, EditGroup, Filter, Flag, Item, Library, Note, Outcome, Selection, selection,
};

use super::library_map::{self as map, LibraryKey, Step};
use super::{Model, dirty, file_name};
use crate::host;
use crate::session::{EditorSession, same_path};

/// The open folder's library, and what the editor keeps about it.
pub struct Shelf {
    pub library: Option<Library>,
    /// The strip's selection: what Paste Edits, Reset Edits and Duplicate act on.
    pub selection: Selection,
    watch: Option<crate::platform::FolderWatch>,
    /// Counts libraries, so a watcher's late news for an old folder is dropped.
    generation: u64,
    /// The item `open_item` asked for, which `open_restoring` opens.
    opening: Option<Item>,
    /// A photograph opened before the catalog: the library opens it when the
    /// catalog arrives, as the Mac's `readoptSidecarEdits` does.
    pending: bool,
    pending_base: Option<crate::state::EditState>,
    /// The edits a session from before the library kept, for `pending`.
    legacy: Option<crate::state::EditState>,
    /// The editor state a before-catalog open started with: edits made since
    /// are kept when the catalog arrives.
    /// The open item whose edits the editor couldn't show: never synced.
    blocked: Option<Item>,
    /// The newest defaults table's film and paper, read once.
    table_stocks: std::cell::OnceCell<(String, String)>,
    save_due: Option<Instant>,
    save_timer: bool,
    /// The last save error shown, cleared when a later save succeeds.
    save_failure: Option<String>,
    /// The note in the status line ("★★★", "Edits Pasted"), and its serial.
    pub note: Option<(Note, u64)>,
    serial: u64,
    /// Off in the Windows test suite, whose photographs are scratch files.
    pub enabled: bool,
    /// The grid shows: ratings, flags and edits act on its selection.
    pub in_grid: bool,
    /// While a context menu's command runs: the photographs it was opened
    /// on (`Model::acting_on`), which every command's targets become.
    acting_on: Option<Vec<Item>>,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            library: None,
            selection: Selection::default(),
            watch: None,
            generation: 0,
            opening: None,
            pending: false,
            pending_base: None,
            legacy: None,
            blocked: None,
            table_stocks: std::cell::OnceCell::new(),
            save_due: None,
            save_timer: false,
            save_failure: None,
            note: None,
            serial: 0,
            enabled: !cfg!(test),
            in_grid: false,
            acting_on: None,
        }
    }
}

/// The edits of a photograph left alone a second are saved.
const SAVE_DELAY: Duration = Duration::from_millis(250);

impl Model {
    // MARK: What the strip and menus show

    /// The library's open item: the photograph on screen, or its duplicate.
    pub fn library_item(&self) -> Option<Item> {
        self.shelf.library.as_ref()?.open_item().cloned()
    }

    /// The open photograph's edits can't be shown here (from a newer Mac):
    /// it shows the defaults, never filed under its stored look.
    pub(super) fn library_blocked(&self) -> bool {
        self.shelf.blocked.is_some() && self.shelf.blocked == self.library_item()
    }

    /// What the strip and the grid list: the filter's photographs, and the
    /// current one always: the open one in the edit view, the grid's
    /// current one in the grid (`shownPhotos`).
    pub fn shown_items(&self) -> Vec<Item> {
        let Some(library) = &self.shelf.library else {
            return vec![];
        };
        library.shown(if self.shelf.in_grid {
            self.shelf.selection.current()
        } else {
            library.open_item()
        })
    }

    /// The open photograph is in the catalog: the Library's albums own it.
    pub fn catalog_shows_source(&self) -> bool {
        self.source.as_ref().is_some_and(|source| {
            self.browse
                .photos()
                .iter()
                .any(|photo| &photo.file.path == source)
        })
    }

    /// Catalog owns Develop strip: open photograph in it, no mark filter on
    /// folder library, grid (always folder library's) closed.
    pub fn catalog_owns_strip(&self) -> bool {
        !self.shelf.in_grid && self.catalog_shows_source() && self.shelf.library.as_ref().is_none_or(|library| !library.filter().active())
    }

    /// Strip's photographs: catalog's while it owns strip, else folder
    /// library's (filtered when mark filter on).
    pub fn develop_items(&self) -> Vec<Item> {
        if self.catalog_owns_strip() {
            return self.browse.shown().iter().map(|photo| photo.item()).collect();
        }
        self.shown_items()
    }

    /// The catalog folder that holds the open photograph, as "Album/Folder".
    pub fn library_scope_of_source(&self) -> Option<String> {
        self.source.as_deref().and_then(|source| self.library_scope_of(source))
    }

    pub fn library_filter(&self) -> Filter {
        self.shelf.library.as_ref().map(|l| l.filter().clone()).unwrap_or_else(|| self.prefs.library.filter())
    }

    /// Rating and flag commands act on the open photograph only, as in the
    /// Mac's edit view: a forgotten selection never rates twenty photographs.
    pub fn rating_targets(&self) -> Vec<Item> {
        if let Some(targets) = &self.shelf.acting_on {
            return targets.clone();
        }
        if let Some(targets) = self.library_grid_targets() {
            return targets;
        }
        if self.shelf.in_grid {
            // An empty grid has no visible target: never fall back to the
            // open photograph behind it.
            return self.shelf.selection.ordered(&self.shown_items());
        }
        self.library_item().into_iter().collect()
    }

    /// A mark written through the catalog: the folder library takes the
    /// written values into its summaries, so counts and the filter follow.
    pub(super) fn library_marks_written(&mut self, items: &[Item]) {
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        for item in items {
            let Some(photo) = self
                .browse
                .photos()
                .iter()
                .find(|p| p.file.path == item.photo)
            else {
                continue;
            };
            library.apply_mark(item, photo.rating, photo.flag);
        }
    }

    /// The library wrote marks: the catalog takes the new values into its
    /// photos, so strip marks and Raise/Lower read the true rating.
    pub(super) fn catalog_marks_updated(&mut self) {
        let Some(library) = self.shelf.library.as_ref() else {
            return;
        };
        let marks: HashMap<&Path, (u8, Option<Flag>)> = library.item_marks().collect();
        self.browse.apply_marks(|path| marks.get(path).copied());
    }

    /// A context menu's targets while its command runs, else nothing.
    pub(super) fn acting_targets(&self) -> Option<Vec<Item>> {
        self.shelf.acting_on.clone()
    }

    /// The Library grid's selection while the Library shows, else nothing.
    /// The grid is the visible selection there; the film strip is not shown.
    pub(super) fn library_grid_targets(&self) -> Option<Vec<Item>> {
        if self.workspace != super::Workspace::Library {
            return None;
        }
        let targets = self.browse.targets();
        (!targets.is_empty()).then_some(targets)
    }

    /// Paste Edits, Paste from Previous, Reset Edits and Duplicate act on the
    /// strip's selection while it shows, else the open photograph.
    pub fn edit_targets(&self) -> Vec<Item> {
        if let Some(targets) = &self.shelf.acting_on {
            return targets.clone();
        }
        let Some(open) = self.library_item().or_else(|| {
            let source = self.source.as_ref()?;
            self.browse
                .photos()
                .iter()
                .find(|photo| &photo.file.path == source)
                .map(|photo| photo.item())
        }) else {
            return vec![];
        };
        if !(self.prefs.filmstrip_visible || self.shelf.in_grid) {
            return vec![open];
        }
        // Develop strip is catalog's selection, not Library grid's, while
        // catalog owns it.
        let catalog_strip = self.catalog_owns_strip();
        let selection = if catalog_strip { self.browse.selection() } else { &self.shelf.selection };
        if selection.selected().is_empty() {
            return vec![open];
        }
        let order = self.develop_items();
        let targets = selection.ordered(&order);
        if targets.is_empty() { vec![open] } else { targets }
    }

    /// What a context menu opened on `item` acts on: the selection when the
    /// item is in it, else the item alone; the selection stays as it was
    /// (`contextTargets`).
    pub fn context_targets(&self, item: &Item) -> Vec<Item> {
        // In the Library the grid is the visible selection, not the strip.
        if self.browse.selection().contains(item)
            && let Some(targets) = self.library_grid_targets()
        {
            return targets;
        }
        if self.shelf.selection.contains(item) {
            let targets = self.shelf.selection.ordered(&self.shown_items());
            if !targets.is_empty() {
                return targets;
            }
        }
        vec![item.clone()]
    }

    /// A context menu's command acting on other photographs than the open
    /// one alone: Export is then a batch.
    pub fn acting_on_others(&self) -> bool {
        self.shelf.acting_on.as_ref().is_some_and(|t| {
            self.library_item()
                .is_none_or(|open| t.as_slice() != [open])
        })
    }

    /// Sets (None: clears) what every command's targets are, around a
    /// context menu's command (`acting_on`).
    pub fn set_acting_on(&mut self, targets: Option<Vec<Item>>) {
        self.shelf.acting_on = targets;
    }

    /// Runs `f` with every command's targets (rating, edits, export,
    /// Lightroom, delete) being `targets`: a context menu's command.
    pub fn acting_on<R>(&mut self, targets: Vec<Item>, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.shelf.acting_on.replace(targets);
        let out = f(self);
        self.shelf.acting_on = before;
        out
    }

    /// Library commands wait for the library, and for a crop to be done.
    pub fn can_change_library(&self) -> bool {
        self.shelf.library.is_some() && self.library_item().is_some() && !self.cropping() && self.ready
    }

    // MARK: Opening

    /// Opens a photograph or one of its duplicates. One already open stays
    /// as it is, with its zoom and its history.
    pub fn open_item(&mut self, item: Item) {
        if self.library_item().as_ref() == Some(&item) {
            // As a click outside the tray: the stock being tried is kept.
            self.end_tray(true);
            self.workspace = super::Workspace::Develop;
            self.mark(dirty::CHROME | dirty::LAYOUT);
            return;
        }
        let photo = item.photo.clone();
        self.shelf.opening = Some(item);
        self.open(&photo);
    }

    /// A folder opens on its first photograph in the strip's order (Mac
    /// `open(_:)` with a folder); true if it opened it. Says so when the
    /// folder has none Negs can open.
    pub fn open_folder(&mut self, folder: &Path) -> bool {
        // A folder opened before any album existed becomes one.
        if self.shelf.enabled && !self.browse.has_catalog() {
            let _ = self.library_adopt_folder(folder);
        }
        let pairing = !self.prefs.library.separate_camera_jpegs;
        let first = negs_library::folder::listing(folder, pairing).ok().and_then(|l| l.photos.into_iter().next()).map(|f| f.path);
        let Some(first) = first else {
            self.error = Some(format!("“{}” has no photographs Negs can open.", file_name(folder)));
            self.mark(dirty::ERROR | dirty::CHROME);
            return false;
        };
        self.open(&first);
        self.source.as_deref().is_some_and(|s| same_path(s, &first))
    }

    /// `open_restoring`'s first step: the photograph's folder becomes the
    /// library and the photograph opens in it, saving the one before. Gives
    /// the file to open (a camera JPEG's RAW opens in its place) and the
    /// session to restore it with: the edits its sidecar keeps.
    pub(super) fn library_opening(
        &mut self,
        path: &Path,
        session: Option<EditorSession>,
    ) -> (PathBuf, Option<EditorSession>) {
        let wanted = self
            .shelf
            .opening
            .take()
            .filter(|i| same_path(&i.photo, path));
        if !self.shelf.enabled {
            return (path.to_path_buf(), session);
        }
        if !self.has_catalog() || self.paths.is_none() {
            // Opened with the defaults; its edits come with the catalog. A
            // session from before the library is kept to hand on then.
            self.shelf.pending = true;
            self.shelf.legacy = session.as_ref().filter(|s| !s.library && same_path(&s.source, path)).map(|s| s.state.clone());
            return (path.to_path_buf(), session);
        }
        self.shelf.pending = false;
        self.shelf.legacy = None;
        let Some(folder) = path.parent().map(Path::to_path_buf) else {
            return (path.to_path_buf(), session);
        };
        // The photograph's folder joins the Library when it has no album
        // (`adoptRootIfNeeded`).
        if self.shelf.enabled && !self.browse.has_catalog() {
            let _ = self.library_adopt_folder(&folder);
        }
        if !self.library_for(&folder) {
            return (path.to_path_buf(), session);
        }
        // The photograph before is saved, saying if it can't be.
        self.library_save();
        let Some(library) = self.shelf.library.as_mut() else {
            return (path.to_path_buf(), session);
        };
        // The listing's spelling of it; a camera JPEG goes with its RAW.
        let mut photo = library.files().iter().find(|f| same_path(&f.path, path)).map(|f| f.path.clone()).unwrap_or_else(|| path.to_path_buf());
        if !library.files().iter().any(|f| f.path == photo) {
            if let Some(raw) = library.files().iter().find(|f| {
                library
                    .companion(&f.path)
                    .is_some_and(|c| same_path(c, path))
            }) {
                photo = raw.path.clone();
            }
        }
        let item = match wanted {
            Some(item) if item.variant.is_some() => {
                Item::duplicate(&photo, item.variant.unwrap_or_default())
            }
            _ => Item::photo(&photo),
        };
        let opened = library.open(&item);
        let limit = self.prefs.limits_preview();
        self.shelf.blocked = None;
        let mut state = match map::from_library(&opened.state, limit) {
            Ok(state) => state,
            Err(error) => {
                // A crop or border this Negs can't read (from a newer Mac):
                // shown with the defaults, and its edits never written over.
                self.shelf.blocked = Some(item.clone());
                self.error = Some(format!("“{}” has edits this version of Negs can’t show ({error}). They are left as they are.", item.file_name()));
                self.mark(dirty::ERROR | dirty::STRIP);
                return (photo, None);
            }
        };
        if let Some(problem) = opened.problem.clone() {
            self.error = Some(problem);
            self.mark(dirty::ERROR);
        }
        // A session from before the library kept the edits itself: they come
        // to a photograph whose sidecar has none, and are saved there.
        // Never over a sidecar the library couldn't read.
        let legacy = session.as_ref().filter(|s| !s.library && same_path(&s.source, path)).map(|s| s.state.clone());
        if let Some(mut legacy) = legacy.filter(|_| opened.problem.is_none()) {
            legacy.limit_preview = state.limit_preview;
            let Some(library) = self.shelf.library.as_mut() else {
                return (photo, None);
            };
            if !library.open_edited() && legacy != state {
                library.edit(map::to_library(&legacy));
                state = legacy;
                self.library_edited();
            }
        }
        if !self.shelf.selection.contains(&item) {
            self.shelf.selection.select(&item);
        }
        self.mark(dirty::STRIP);
        let restored = EditorSession {
            schema: EditorSession::SCHEMA,
            source: photo.clone(),
            state,
            inspector_visible: session.as_ref().map_or(self.inspector_visible, |s| s.inspector_visible),
            fit_image: session.as_ref().map_or(true, |s| s.fit_image),
            library: true,
            workspace: session.as_ref().map_or(self.workspace, |s| s.workspace),
        };
        (photo, Some(restored))
    }

    /// Makes `folder` the library's, closing the last one. False if it can't
    /// be (the defaults tables are missing): the photograph opens without.
    fn library_for(&mut self, folder: &Path) -> bool {
        if self.shelf.library.as_ref().is_some_and(|l| l.folder() == folder) {
            return true;
        }
        self.library_close();
        let Some(paths) = self.paths.clone() else {
            return false;
        };
        let config = Config {
            data: paths.data.clone(),
            app: env!("CARGO_PKG_VERSION").into(),
            bin: Box::new(super::recycle_bin::RecycleBin),
            // Settings › Show camera JPEGs separately and Save ratings and
            // edits next to photos.
            pairing: !self.prefs.library.separate_camera_jpegs,
            sidecars: self.prefs.library.sidecars(),
            id_seed: None,
        };
        let mut library = match Library::new(folder, config) {
            Ok(library) => library,
            Err(error) => {
                self.error = Some(error);
                self.mark(dirty::ERROR);
                return false;
            }
        };
        library.set_filter(self.prefs.library.filter());
        library.set_defaults(self.library_defaults(&library));
        self.shelf.library = Some(library);
        self.shelf.selection = Selection::default();
        self.shelf.generation += 1;
        // The last folder's library steps went with it.
        self.undo.undo.retain(|(s, _)| !s.is_library());
        self.undo.redo.retain(|(s, _)| !s.is_library());
        let generation = self.shelf.generation;
        let listed = move || {
            host::post(move |model: &mut Model| {
                if model.shelf.generation == generation {
                    model.library_refresh();
                }
            });
        };
        // A `.negs` write moves no photograph: read the named sidecars, don't list.
        let written = move |names: &[String]| {
            let names: Vec<String> = names.to_vec();
            host::post(move |model: &mut Model| {
                if model.shelf.generation == generation {
                    model.library_sidecars_changed(&names);
                }
            });
        };
        self.shelf.watch = crate::platform::FolderWatch::start(folder, listed, written).ok();
        self.mark(dirty::STRIP);
        true
    }

    /// What the library measures edits from: catalog defaults, films, papers,
    /// and Settings › New photographs, including output tone.
    fn library_defaults(&self, library: &Library) -> negs_library::EditDefaults {
        let base = negs_library::EditDefaults {
            table_film: library.defaults().table_film.clone(),
            table_paper: library.defaults().table_paper.clone(),
            ..library.defaults().clone()
        };
        let gd = self.global_defaults();
        map::edit_defaults(
            &base,
            &gd.params,
            &self.nullable_paths,
            &self.stocks,
            (Some(&gd.film), Some(&gd.paper)),
            self.prefs.match_new_photos,
        )
    }

    /// The catalog changed (it arrived, or the helper's differed from the
    /// cached one): the library measures from it, and the open photograph
    /// shows its saved edits under it, or opens in the library now.
    pub(super) fn library_catalog_changed(&mut self) {
        if !self.shelf.enabled || !self.has_catalog() {
            return;
        }
        if self.shelf.pending {
            self.shelf.pending = false;
            let Some(source) = self.source.clone() else {
                return;
            };
            let Some(folder) = source.parent().map(Path::to_path_buf) else {
                return;
            };
            if !self.library_for(&folder) {
                return;
            }
        }
        let Some(library) = &self.shelf.library else {
            return;
        };
        let defaults = self.library_defaults(library);
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        library.set_defaults(defaults);
        let item = match (library.open_item().cloned(), &self.source) {
            (Some(item), _) => item,
            (None, Some(source)) => Item::photo(
                library
                    .files()
                    .iter()
                    .find(|f| same_path(&f.path, source))
                    .map_or(source.clone(), |f| f.path.clone()),
            ),
            (None, None) => return,
        };
        let opened = library.open(&item);
        if let Some(problem) = opened.problem.clone() {
            self.error = Some(problem);
            self.mark(dirty::ERROR);
        }
        // Edits made before the catalog arrived are not thrown away: only
        // the fields the photographer changed go over the saved edits.
        let pending_edit = self.shelf.pending_base.take().and_then(|base| {
            let mut now = self.previews.tray.as_ref().map_or_else(|| self.state.clone(), |t| t.before.clone());
            if let Some(session) = &self.crop_session {
                now.crop = session.settings();
            }
            if now == base {
                return None;
            }
            let saved = map::from_library(&opened.state, self.prefs.limits_preview()).ok()?;
            Some(merge_pending_edits(&base, &now, &saved))
        });
        if opened.problem.is_none()
            && let Some(edits) = &pending_edit
        {
            let Some(library) = self.shelf.library.as_mut() else {
                return;
            };
            library.edit(map::to_library(edits));
        }
        // A session from before the library: its edits go to a sidecar without any.
        if let Some(legacy) = self
            .shelf
            .legacy
            .take()
            .filter(|_| opened.problem.is_none())
        {
            let Some(library) = self.shelf.library.as_mut() else {
                return;
            };
            if !library.open_edited()
                && map::from_library(&opened.state, legacy.limit_preview).ok()
                    != Some(legacy.clone())
            {
                library.edit(map::to_library(&legacy));
            }
        }
        if !self.shelf.selection.contains(&item) {
            self.shelf.selection.select(&item);
        }
        // Opened as saved (the Mac's `adoptEdits`): a negative keeps its
        // stored base, balance and crop, never found again over them.
        self.negative.opening = true;
        self.show_library_state();
        self.negative.opening = false;
        if pending_edit.is_some() {
            // Edits made before the catalog arrived are written now.
            let _ = self.library_flush();
        } else if self.shelf.library.as_ref().is_some_and(Library::unsaved) {
            self.library_edited();
        }
        self.mark(dirty::STRIP);
    }

    /// The library replaced the open photograph's edits (Paste, Reset, Undo,
    /// another app's): the editor shows them, without its own history.
    fn show_library_state(&mut self) {
        let Some(edits) = self.shelf.library.as_ref().and_then(|l| l.state()).cloned() else {
            return;
        };
        let Ok(next) = map::from_library(&edits, self.prefs.limits_preview()) else {
            return;
        };
        self.cancel_brightness_match();
        self.brightness_failure = None;
        self.custom_film_format = false;
        self.replace_state(next);
        map::drop_editor_steps(&mut self.undo.undo);
        map::drop_editor_steps(&mut self.undo.redo);
        self.mark(dirty::CHROME | dirty::STRUCTURE | dirty::INSPECTOR);
    }

    // MARK: Saving the open photograph's edits

    /// The library has what the editor shows now, a crop being drawn included.
    pub(super) fn library_sync(&mut self) {
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        let Some(open) = library.open_item() else {
            return;
        };
        if !self
            .source
            .as_ref()
            .is_some_and(|s| crate::platform::same_file(s, &open.photo))
        {
            return;
        }
        // Edits this editor can't show are never replaced by what it shows.
        if self.shelf.blocked.as_ref() == Some(open) {
            return;
        }
        // While the tray is open the stocks tried aren't edits yet: the
        // sidecar keeps the edit from before it until one is kept (`end_tray`).
        let mut state = self.previews.tray.as_ref().map_or_else(|| self.state.clone(), |t| t.before.clone());
        if let Some(session) = &self.crop_session {
            state.crop = session.settings();
        }
        library.edit(map::to_library(&state));
    }

    /// An edit: saved 250 ms after the last one. Nothing is scheduled when
    /// the library already has what the editor shows.
    pub(super) fn library_edited(&mut self) {
        if self.shelf.library.as_ref().and_then(Library::open_item).is_none() {
            return;
        }
        // The first change of a gesture syncs; later ones only reschedule.
        if self.shelf.save_due.is_none() {
            self.library_sync();
            if !self.shelf.library.as_ref().is_some_and(Library::unsaved) {
                return;
            }
        }
        self.shelf.save_due = Some(Instant::now() + SAVE_DELAY);
        if !self.shelf.save_timer {
            self.shelf.save_timer = true;
            host::after(SAVE_DELAY, |model: &mut Model| model.library_save_tick());
        }
    }

    fn library_save_tick(&mut self) {
        self.shelf.save_timer = false;
        let Some(due) = self.shelf.save_due else {
            return;
        };
        let now = Instant::now();
        if due > now {
            self.shelf.save_timer = true;
            host::after(due - now, |model: &mut Model| model.library_save_tick());
            return;
        }
        self.library_save();
    }

    /// At quit: writes the open photograph's edits, saying why it couldn't.
    pub fn library_save_now(&mut self) -> Result<(), String> {
        self.shelf.save_due = None;
        self.library_sync();
        match self.shelf.library.as_mut() {
            Some(library) => library.save().map_err(|e| format!("Negs stayed open: the edits couldn’t be saved. {e}")),
            None => Ok(()),
        }
    }

    /// How the open photograph's edits stand against its sidecar.
    pub fn save_state(&self) -> super::SaveState {
        let Some(library) = &self.shelf.library else {
            return super::SaveState::Idle;
        };
        if library.open_item().is_none() {
            return super::SaveState::Idle;
        }
        if self.shelf.blocked.is_some() || library.open_blocked() {
            return super::SaveState::Blocked;
        }
        if self.shelf.save_due.is_some() || library.unsaved() {
            return super::SaveState::Saving;
        }
        super::SaveState::Saved
    }

    /// Why the open photograph isn't saved, for the bar: its edits can't be
    /// read here, or the last write failed.
    pub fn save_problem(&self) -> Option<String> {
        if self.shelf.blocked.is_some() {
            return Some("its edits can’t be read by this version".into());
        }
        self.shelf.library.as_ref().and_then(Library::open_problem)
    }

    /// Pastes kept edits onto the strip's targets, the open one in place, as
    /// Copy Edits then Paste Edits does.
    pub fn apply_look_state(&mut self, state: crate::state::EditState) -> bool {
        let targets = self.edit_targets();
        if targets.is_empty() || !self.can_change_library() {
            return false;
        }
        self.library_action(
            |library| {
                library.paste_edits_from(&targets, map::to_library(&state), EditGroup::standard())
            },
            None,
        )
    }

    /// Writes the open photograph's edits now, if they changed. Err is the
    /// reason the write failed; the edits stay in memory and the next save
    /// tries again.
    pub fn library_flush(&mut self) -> Result<(), String> {
        self.shelf.save_due = None;
        self.library_sync();
        let Some(library) = self.shelf.library.as_mut() else {
            return Ok(());
        };
        let was_edited = library.open_item().map(|i| library.summary(i).edited);
        let result = library.save();
        let Some(library) = self.shelf.library.as_ref() else {
            return result;
        };
        if library.open_item().map(|i| library.summary(i).edited) != was_edited {
            self.mark(dirty::STRIP);
        }
        match result {
            Ok(()) => {
                // A write that failed before and succeeded now clears its error.
                if let Some(old) = self.shelf.save_failure.take()
                    && self.error.as_deref() == Some(old.as_str())
                {
                    self.error = None;
                    self.mark(dirty::ERROR);
                }
                Ok(())
            }
            Err(error) => {
                self.shelf.save_failure = Some(error.clone());
                self.error = Some(error.clone());
                self.mark(dirty::ERROR);
                Err(error)
            }
        }
    }

    /// Writes the open photograph's edits now, if they changed.
    pub fn library_save(&mut self) {
        let _ = self.library_flush();
    }

    /// Before another photograph opens: saves this one and verifies the write.
    /// Err refuses the open and keeps the request for Retry or Open Anyway.
    pub(super) fn library_flush_before_open(&mut self, path: &Path) -> Result<(), String> {
        if std::mem::take(&mut self.open_anyway) {
            self.shelf.save_due = None;
            return Ok(());
        }
        let Some((photo, name)) = self.shelf.library.as_ref().and_then(|l| l.open_item().map(|o| (o.photo.clone(), o.file_name()))) else {
            return Ok(());
        };
        if !self.source.as_ref().is_some_and(|s| crate::platform::same_file(s, &photo)) {
            return Ok(());
        }
        if let Err(reason) = self.library_flush() {
            let item = self
                .shelf
                .opening
                .take()
                .unwrap_or_else(|| Item::photo(path));
            self.refused_open = Some(super::RefusedOpen {
                item,
                photo: name,
                reason: reason.clone(),
            });
            self.error = Some(reason.clone());
            self.mark(dirty::ERROR | dirty::CHROME);
            return Err(reason);
        }
        Ok(())
    }

    /// After `open_restoring`: remembers the state a before-catalog open
    /// started with, so edits made before the catalog arrives are kept.
    pub(super) fn library_note_pending(&mut self) {
        self.shelf.pending_base = self.shelf.pending.then(|| self.state.clone());
    }

    /// Saves and closes the library before another folder's.
    pub fn library_close(&mut self) {
        self.library_close_saying(true);
    }

    /// At quit: a sidecar that can't be written is left unsaid.
    pub fn library_close_quietly(&mut self) {
        self.library_close_saying(false);
    }

    /// The item an open is about to show, if one is waiting.
    pub(super) fn library_opening_item(&self) -> Option<&Item> {
        self.shelf.opening.as_ref()
    }

    /// Drops the folder library without writing its sidecar.
    pub fn library_discard(&mut self) {
        self.shelf.save_due = None;
        self.shelf.watch = None;
        self.shelf.library = None;
    }

    fn library_close_saying(&mut self, say: bool) {
        self.library_sync();
        self.shelf.save_due = None;
        self.shelf.watch = None;
        if let Some(mut library) = self.shelf.library.take() {
            if let Err(error) = library.close() {
                if say && !self.closing {
                    self.error = Some(error);
                    self.mark(dirty::ERROR);
                }
            }
        }
    }

    // MARK: Other apps' changes

    /// The folder changed, or the window was activated: the library lists it
    /// again and reads what other apps (another Mac over a share) wrote.
    pub fn library_refresh(&mut self) {
        if self.shelf.library.is_none() || self.closing {
            return;
        }
        self.library_sync();
        let interacting = self.interacting() || self.cropping();
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        let (_, outcome) = library.refresh(interacting);
        self.library_outcome(outcome, None);
        self.prune_selection();
        self.mark(dirty::STRIP);
    }

    /// Folder watcher named the `.negs` files another app wrote: those read
    /// again, folder not listed again.
    pub fn library_sidecars_changed(&mut self, names: &[String]) {
        if self.shelf.library.is_none() || self.closing {
            return;
        }
        self.library_sync();
        let interacting = self.interacting() || self.cropping();
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        let (_, outcome) = library.sidecars_changed(names, interacting);
        self.library_outcome(outcome, None);
        self.mark(dirty::STRIP);
    }

    /// Settings › RAW + JPEG › Show camera JPEGs separately: the folder is
    /// listed again, a RAW and its camera JPEG as one photograph or two.
    pub fn set_separate_camera_jpegs(&mut self, on: bool) {
        if self.prefs.library.separate_camera_jpegs == on {
            return;
        }
        self.prefs.library.separate_camera_jpegs = on;
        self.prefs.save();
        if let Some(library) = self.shelf.library.as_mut() {
            library.set_pairing(!on);
            self.prune_selection();
            self.mark(dirty::STRIP | dirty::CHROME);
        }
    }

    /// Settings › Edits › Save ratings and edits next to photos. Off, nothing
    /// is remembered per photograph (an edit waiting to be saved isn't) and
    /// sidecars already there are left alone; every photograph's thumbnail
    /// shows it as new. On, they're read again (`sidecarsEnabled`).
    pub fn set_sidecars(&mut self, on: bool) {
        if self.prefs.library.sidecars() == on {
            return;
        }
        self.prefs.library.sidecars = Some(on);
        self.prefs.save();
        self.shelf.save_due = None;
        if let Some(library) = self.shelf.library.as_mut() {
            library.set_sidecars(on);
            self.mark(dirty::STRIP | dirty::CHROME);
        }
    }

    fn prune_selection(&mut self) {
        let shown: HashSet<Item> = self.shown_items().into_iter().collect();
        self.shelf.selection.prune(&shown);
    }

    /// Shows what a library action did: its note, an error, the open
    /// photograph's new edits, or another photograph where it went.
    /// `next` is where the edit view goes if the open one is gone.
    fn library_outcome(&mut self, outcome: Outcome, next: Option<Item>) {
        if let Some(note) = outcome.note {
            self.show_note(note);
        }
        if let Some(error) = outcome.error {
            self.error = Some(error);
            self.mark(dirty::ERROR);
        }
        if outcome.open_changed {
            self.show_library_state();
        }
        if !outcome.select.is_empty() {
            self.shelf.selection.select_all_of(&outcome.select);
        }
        if let Some(open) = outcome.open {
            self.open_item(open);
        } else if outcome.open_gone {
            match next {
                Some(next) => self.open_item(next),
                None => self.close_photograph(),
            }
        }
        self.mark(dirty::STRIP | dirty::CHROME);
    }

    pub(super) fn show_note(&mut self, note: Note) {
        self.shelf.serial += 1;
        let serial = self.shelf.serial;
        let shown = map::note_duration(&note);
        self.shelf.note = Some((note, serial));
        self.mark(dirty::STATUS);
        host::after(shown, move |model: &mut Model| {
            if model.shelf.note.as_ref().is_some_and(|(_, s)| *s == serial) {
                model.shelf.note = None;
                model.mark(dirty::STATUS);
            }
        });
    }

    /// The open photograph went (deleted, or its duplicate) and nothing is
    /// left to show: the empty window, with the library kept for Undo.
    fn close_photograph(&mut self) {
        self.cancel_brightness_match();
        self.drop_held("close");
        self.source = None;
        self.image = None;
        self.placeholder = None;
        self.original = None;
        self.original_cache = None;
        self.original_loading = false;
        self.holding_original = false;
        self.shown_frame = None;
        self.histogram = None;
        self.waveform = None;
        self.crop_session = None;
        self.interaction_start = None;
        self.render_failed = false;
        self.develop_error = None;
        self.source_generation += 1;
        map::drop_editor_steps(&mut self.undo.undo);
        map::drop_editor_steps(&mut self.undo.redo);
        self.status.clear();
        self.mark(dirty::ALL & !dirty::ERROR);
    }

    // MARK: Library actions, each one undo step

    /// Runs `action` on the library and keeps its undo step in the editor's
    /// stack, with the photograph open before and after it.
    pub(super) fn library_action(
        &mut self,
        action: impl FnOnce(&mut Library) -> Outcome,
        next: Option<Item>,
    ) -> bool {
        if !self.can_change_library() {
            return false;
        }
        self.library_save();
        let before = self.library_item();
        let Some(library) = self.shelf.library.as_mut() else {
            return false;
        };
        let (depth, _) = library.undo_depth();
        let outcome = action(library);
        let stepped = library.undo_depth().0 > depth;
        let name = library.undo_name().unwrap_or("Change").to_string();
        if stepped {
            self.undo.undo.push((
                Step::Library {
                    before: before.clone(),
                    after: before,
                },
                name.into(),
            ));
            self.undo.redo.clear();
        }
        self.library_outcome(outcome, next);
        if stepped {
            self.catalog_marks_updated();
        }
        self.update_library_step(stepped);
        stepped
    }

    /// The last library step ends where the edit view is now.
    fn update_library_step(&mut self, stepped: bool) {
        if !stepped {
            return;
        }
        let now = self.library_item();
        if let Some((Step::Library { after, .. }, _)) = self.undo.undo.iter_mut().rev().find(|(s, _)| s.is_library()) {
            *after = now;
        }
        self.mark(dirty::CHROME);
    }

    /// Rating or flag key. True when a mark actually changed.
    pub fn library_key(&mut self, key: LibraryKey) -> bool {
        // Library, and catalog strip in Develop: marks are browse's; sidecars
        // may lie in any folder of tree. Context menu acts on targets through
        // folder library, so summaries and counts follow.
        if self.workspace == super::Workspace::Library || (self.catalog_owns_strip() && self.shelf.acting_on.is_none()) {
            return self.browse_key(key);
        }
        let targets = self.rating_targets();
        if targets.is_empty() || !self.can_change_library() {
            return false;
        }
        let order = self.shown_items();
        let before_error = self.error.clone();
        let stepped = self.library_action(
            |library| match key {
                LibraryKey::Rate(stars) => library.set_rating(&targets, stars),
                LibraryKey::Raise => library.change_rating(&targets, 1),
                LibraryKey::Lower => library.change_rating(&targets, -1),
                LibraryKey::Pick => library.set_flag(&targets, Some(Flag::Pick)),
                LibraryKey::Maybe => library.set_flag(&targets, Some(Flag::Maybe)),
                LibraryKey::Reject => library.set_flag(&targets, Some(Flag::Reject)),
                LibraryKey::Unflag => library.set_flag(&targets, None),
            },
            None,
        );
        let failed = self.error.is_some() && self.error != before_error;
        if !failed {
            self.move_on(&targets, &order);
        }
        self.update_library_step(stepped);
        stepped && !failed
    }

    /// After rating or flagging: a photograph the filter now leaves out goes
    /// from the strip and the grid, and the next one shown opens (in the
    /// grid, becomes current), or the one before at the end. Advance After
    /// Rating opens the next one anyway (`moveOn`).
    pub(super) fn move_on(&mut self, targets: &[Item], order: &[Item]) {
        let Some(library) = &self.shelf.library else {
            return;
        };
        let filter = library.filter().clone();
        let dropped: HashSet<Item> = if filter.active() { targets.iter().filter(|i| !filter.includes(&library.summary(i))).cloned().collect() } else { HashSet::new() };
        if self.shelf.in_grid {
            if let Some(current) = self.shelf.selection.current().cloned().filter(|c| dropped.contains(c)) {
                // With none left the grid shows that nothing matches.
                match selection::next_after(&current, order, &dropped) {
                    Some(next) => self.shelf.selection.select(&next),
                    None => self.shelf.selection = Default::default(),
                }
                self.prune_selection();
                self.mark(dirty::STRIP | dirty::CHROME);
                return;
            }
        } else if let Some(current) = self.library_item() {
            if dropped.contains(&current) {
                // With none left the photograph stays, as the strip's only one.
                if let Some(next) = selection::next_after(&current, order, &dropped) {
                    self.open_item(next);
                }
                return;
            }
        }
        self.prune_selection();
        if self.prefs.library.advance_after_rating {
            self.step_photo(1);
        }
    }

    /// Opens the photograph `by` places along the strip.
    pub fn step_photo(&mut self, by: isize) {
        if self.cropping() {
            return;
        }
        let order = self.develop_items();
        let current = self.library_item().or_else(|| self.source.as_deref().map(Item::photo));
        let Some(current) = current else { return };
        let Some(index) = order.iter().position(|i| *i == current) else {
            return;
        };
        let next = index as isize + by;
        if next >= 0 && (next as usize) < order.len() {
            let item = order[next as usize].clone();
            if !self.catalog_shows_source() {
                self.shelf.selection.select(&item);
            }
            self.open_item(item);
        }
    }

    /// Copy Edits, or Copy Edits… with the groups chosen (remembered): of
    /// `from` (the photograph right-clicked, as on the Mac), else the open one.
    pub fn copy_edits(&mut self, from: Option<Item>, groups: Option<BTreeSet<EditGroup>>) {
        let Some(item) = from
            .or_else(|| self.library_item())
            .filter(|_| self.can_change_library())
        else {
            return;
        };
        if let Some(groups) = &groups {
            self.prefs.library.set_copy_groups(groups);
            self.prefs.save();
        }
        self.library_save();
        // The sliders' state is the source, not an older library state: the
        // save above skips a blocked photo and the film tray.
        if self.library_item().as_ref() == Some(&item)
            && let Some(library) = self.shelf.library.as_mut()
        {
            library.edit(map::to_library(&self.state));
        }
        // A plain Copy Edits takes Copy Edits…'s last choice, as the Mac's does.
        let groups = groups.unwrap_or_else(|| self.prefs.library.copy_groups());
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        let outcome = library.copy_edits(&item, groups);
        self.library_outcome(outcome, None);
    }

    pub fn can_paste_edits(&self) -> bool {
        self.can_change_library() && self.shelf.library.as_ref().is_some_and(|l| l.copied().is_some())
    }

    pub fn can_paste_from_previous(&self) -> bool {
        self.can_change_library() && self.shelf.library.as_ref().is_some_and(|l| l.previous_edits().is_some())
    }

    pub fn paste_edits(&mut self) {
        let targets = self.edit_targets();
        self.library_action(|library| library.paste_edits(&targets), None);
    }

    pub fn paste_from_previous(&mut self) {
        let targets = self.edit_targets();
        self.library_action(|library| library.paste_from_previous(&targets), None);
    }

    /// Photo › Reset Edits: as if never edited, crop and rotation included.
    pub fn reset_photo_edits(&mut self) {
        let targets = self.edit_targets();
        self.library_action(|library| library.reset_edits(&targets), None);
    }

    /// Duplicate: the edit view opens the first copy (the library selects them).
    pub fn duplicate_photos(&mut self) {
        let targets = self.edit_targets();
        if self.library_action(|library| library.duplicate(&targets), None) {
            let made = self.shelf.selection.ordered(&self.shown_items());
            if let Some(first) = made.into_iter().find(|i| i.variant.is_some() && !targets.contains(i)) {
                self.open_item(first);
                self.update_library_step(true);
            }
        }
    }

    /// What Delete acts on: the open photograph (or duplicate), as in the
    /// Mac's edit view.
    pub fn delete_targets(&self) -> Vec<Item> {
        self.rating_targets()
    }

    pub fn rejected(&self) -> Vec<Item> {
        self.shelf.library.as_ref().map(Library::rejected).unwrap_or_default()
    }

    /// The question before deleting `items`, and whether it must be asked
    /// (always for a volume without a Recycle Bin).
    pub fn delete_question(
        &self,
        items: &[Item],
    ) -> Option<(negs_library::DeletePlan, negs_library::Question, bool)> {
        let library = self.shelf.library.as_ref()?;
        let plan = library.delete_plan(items);
        if plan.is_empty() {
            return None;
        }
        let question = library.delete_question(&plan);
        let permanent = library.delete_is_permanent(&plan);
        Some((plan, question, permanent))
    }

    /// Deletes `plan` as one undo step; the edit view goes to the next
    /// photograph, or to the duplicate that takes a deleted one's place.
    pub fn delete_photos(&mut self, plan: negs_library::DeletePlan) {
        let order = self.shown_items();
        let mut gone: HashSet<Item> = plan.items.iter().cloned().collect();
        if let Some(library) = &self.shelf.library {
            for file in &plan.files {
                gone.insert(Item::photo(file));
                for id in library.duplicates(file) {
                    gone.insert(Item::duplicate(file, id.as_str()));
                }
            }
        }
        // The next one shown. In the grid the filter hides the rest, so a
        // hidden frame never becomes the selection. Elsewhere the folder's
        // next frame keeps the edit view filled.
        let everything = self.shelf.library.as_ref().map(Library::items).unwrap_or_default();
        let current = if self.shelf.in_grid {
            self.shelf.selection.current().cloned().or_else(|| self.library_item())
        } else {
            self.library_item()
        };
        let next = current.and_then(|current| {
            selection::next_after(&current, &order, &gone).or_else(|| {
                (!self.shelf.in_grid).then(|| selection::next_after(&current, &everything, &gone)).flatten()
            })
        });
        // A duplicate that takes its photograph's place is that photograph now.
        let next = next.map(|n| plan.after(&n));
        let renamed = plan.renamed.clone();
        if self.library_action(|library| library.delete(&plan), next.clone()) {
            for (from, to) in &renamed {
                self.shelf.selection.rename(from, to);
            }
            if self.shelf.in_grid {
                match next {
                    Some(next) => self.shelf.selection.select(&next),
                    None => self.shelf.selection = Default::default(),
                }
            }
        }
        self.prune_selection();
    }

    // MARK: Undo

    /// Undoes or redoes the library step on top of the stack. Undone at once,
    /// the files are as they were, and the edit view goes back to the
    /// photograph it was on.
    pub(super) fn library_undo(
        &mut self,
        before: Option<Item>,
        after: Option<Item>,
        action: std::borrow::Cow<'static, str>,
        undoing: bool,
    ) {
        self.library_save();
        let Some(library) = self.shelf.library.as_mut() else {
            return;
        };
        let outcome = if undoing {
            library.undo()
        } else {
            library.redo()
        };
        // Both stacks hold the library's steps in the same order; one the
        // library no longer has goes.
        let Some(outcome) = outcome else { return };
        let step = Step::Library {
            before: before.clone(),
            after: after.clone(),
        };
        if undoing {
            self.undo.redo.push((step, action))
        } else {
            self.undo.undo.push((step, action))
        }
        self.library_outcome(outcome, None);
        self.catalog_marks_updated();
        let (from, to) = if undoing { (after, before) } else { (before, after) };
        let current = self.library_item();
        if current == from && to != current {
            if let Some(to) = to.filter(|i| self.shown_items().contains(i) || i.photo.exists()) {
                self.open_item(to);
            }
        }
        self.prune_selection();
        self.mark(dirty::CHROME | dirty::STRIP);
    }

    // MARK: Filter and settings

    pub fn set_library_filter(&mut self, filter: Filter) {
        self.prefs.library.set_filter(&filter);
        self.prefs.save();
        if let Some(library) = self.shelf.library.as_mut() {
            library.set_filter(filter);
        }
        self.filter_changed();
        self.prune_selection();
        self.mark(dirty::STRIP | dirty::CHROME);
    }

    /// In the grid (`filterChanged`): one left empty by a rating finds the
    /// open photograph again once a filter shows it; a filter that leaves
    /// out the current photograph takes it away too: the nearest selected
    /// one still shown becomes current, or else the next one shown (the
    /// one before at the end).
    fn filter_changed(&mut self) {
        let Some(library) = &self.shelf.library else {
            return;
        };
        if !self.shelf.in_grid {
            return;
        }
        let filter = library.filter().clone();
        if self.shelf.selection.current().is_none()
            && let Some(open) = library.open_item().cloned()
            && library.shown(None).contains(&open)
        {
            self.shelf.selection.select(&open);
        }
        let Some(current) = self.shelf.selection.current().cloned() else {
            return;
        };
        if filter.includes(&library.summary(&current)) {
            return;
        }
        let order = library.items();
        let gone: HashSet<Item> = order.iter().filter(|i| !filter.includes(&library.summary(i))).cloned().collect();
        if self.shelf.selection.selected().iter().any(|i| *i != current && !gone.contains(i)) {
            let kept: Vec<Item> = order.iter().filter(|i| !gone.contains(*i) || **i == current).cloned().collect();
            self.shelf.selection.toggle(&current, Some(&kept));
        } else if let Some(next) = selection::next_after(&current, &order, &gone) {
            self.shelf.selection.select(&next);
        } else {
            self.shelf.selection = Default::default();
        }
    }

    pub fn toggle_advance_after_rating(&mut self) {
        self.prefs.library.advance_after_rating = !self.prefs.library.advance_after_rating;
        self.prefs.save();
    }

    // MARK: Settings › New photographs

    /// Settings' film and paper choices before the global reset baseline.
    fn new_photo_settings_stocks(&self) -> (String, String) {
        // The newest defaults table's, read once.
        if self.shelf.table_stocks.get().is_none() {
            let table = self.paths.as_ref().and_then(|p| {
                negs_library::DefaultsTable::load(&p.data, negs_library::sidecar::LATEST_DEFAULTS)
                    .ok()
            });
            if let Some(table) = table {
                let d = negs_library::EditDefaults::for_table(&table);
                let _ = self.shelf.table_stocks.set((d.table_film, d.table_paper));
            }
        }
        let tabled = self.shelf.table_stocks.get().map_or(("", ""), |(f, p)| (f.as_str(), p.as_str()));
        let chosen = &self.prefs.library;
        map::new_photo_stocks(
            (
                chosen.new_photo_film.as_deref(),
                chosen.new_photo_paper.as_deref(),
            ),
            tabled,
            &self.stocks,
        )
    }

    /// One canonical global defaults set: engine, Settings new-photo, then
    /// saved global reset baseline (`crate::defaults`).
    pub fn global_defaults(&self) -> crate::defaults::GlobalDefaults {
        let (film, paper) = self.new_photo_settings_stocks();
        let settings = crate::defaults::NewPhotoDefaults {
            film,
            paper,
            film_format_mm: self.prefs.new_photo_film_format,
            spectral: self.prefs.new_photo_spectral.clone(),
            render_look: self.prefs.new_photo_render_look.clone(),
        };
        crate::defaults::GlobalDefaults::resolve(
            &self.defaults,
            &self.state.film,
            &self.state.paper,
            &settings,
            self.prefs.global_reset.as_ref(),
        )
    }

    /// Settings values the saved global reset baseline overrides.
    pub fn global_default_conflicts(&self) -> Vec<crate::defaults::DefaultConflict> {
        self.global_defaults().conflicts
    }

    /// Resolution order for inspection, low to high.
    pub fn global_default_precedence(&self) -> [&'static str; 3] {
        crate::defaults::PRECEDENCE
    }

    /// The film and paper a photograph without edits opens with.
    pub fn new_photo_stocks(&self) -> (String, String) {
        let gd = self.global_defaults();
        (gd.film, gd.paper)
    }

    /// Refresh the library and inspector after a Settings new-photo default
    /// changes; an unedited open photo follows, edited photos keep their own.
    pub(super) fn refresh_new_photo_defaults(&mut self) {
        if self.shelf.library.is_some() {
            self.library_sync();
            let Some(library) = self.shelf.library.as_ref() else {
                return;
            };
            let defaults = self.library_defaults(library);
            let Some(library) = self.shelf.library.as_mut() else {
                return;
            };
            let outcome = library.set_defaults(defaults);
            if outcome.open_changed {
                self.show_library_state();
            }
        }
        self.mark(dirty::INSPECTOR | dirty::STRIP);
    }

    /// Settings' Film list: the films listed (Settings › Fotufilm films), in
    /// the film menu's groups, the chosen one always among them.
    pub fn new_photo_film_choices(&self) -> Vec<(String, String)> {
        let (film, _) = self.new_photo_stocks();
        let films: Vec<&crate::state::Stock> = self.stocks.iter().filter(|s| !s.paper && (self.lists_film(s) || s.id == film)).collect();
        let papers = self.papers();
        crate::state::film_groups(&films, &papers).into_iter().flat_map(|g| g.stocks).map(|s| (s.id.clone(), s.name.clone())).collect()
    }

    /// Settings' Paper list, in the paper menu's groups.
    pub fn new_photo_paper_choices(&self) -> Vec<(String, String)> {
        let (_, paper) = self.new_photo_stocks();
        let papers: Vec<&crate::state::Stock> = self
            .stocks
            .iter()
            .filter(|s| {
                s.paper
                    && (crate::state::lists_negs_built(s, self.prefs.show_negs_built_films)
                        || s.id == paper)
            })
            .collect();
        crate::state::paper_groups(&papers)
            .into_iter()
            .flat_map(|g| g.stocks)
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect()
    }

    /// Whether the new photographs' film is a slide, scanned without a paper.
    pub fn new_photo_film_is_slide(&self) -> bool {
        let (film, _) = self.new_photo_stocks();
        self.stocks.iter().any(|s| !s.paper && s.id == film && s.positive)
    }

    /// Chooses the film new photographs open with; its own paper comes with
    /// it unless the paper lock is closed, as when choosing a photograph's
    /// film (`choose_film`).
    pub fn set_new_photo_film(&mut self, film: &str) {
        let (old_film, old_paper) = self.new_photo_stocks();
        let choice = crate::state::EditState { film: old_film, paper: old_paper, ..Default::default() };
        let chosen = crate::state::choosing(&choice, film, false, self.prefs.keep_paper, &self.stocks);
        self.set_new_photo_stocks(chosen.film, chosen.paper);
    }

    pub fn set_new_photo_paper(&mut self, paper: &str) {
        let (film, _) = self.new_photo_stocks();
        self.set_new_photo_stocks(film, paper.to_string());
    }

    /// Settings › Defaults › Output tone: new photographs' `io.render_look`.
    pub fn set_new_photo_render_look(&mut self, look: &str) {
        if !crate::state::RENDER_LOOKS.contains(&look) || self.prefs.new_photo_render_look == look {
            return;
        }
        self.prefs.new_photo_render_look = look.to_string();
        self.prefs.save();
        self.refresh_new_photo_defaults();
    }

    /// Keeps the choice under the Mac's keys. The library measures from it,
    /// and an open photograph without edits of its own follows it, without
    /// an undo step and without writing anything (`followNewPhotoStocks`).
    fn set_new_photo_stocks(&mut self, film: String, paper: String) {
        if self.new_photo_stocks() == (film.clone(), paper.clone()) && self.prefs.library.new_photo_film.is_some() {
            return;
        }
        self.prefs.library.new_photo_film = Some(film);
        self.prefs.library.new_photo_paper = Some(paper);
        self.prefs.save();
        self.refresh_new_photo_defaults();
    }

    /// The rating an export carries (`xmp:Rating`), from the open photograph.
    pub fn export_rating(&self) -> Option<i32> {
        let library = self.shelf.library.as_ref()?;
        negs_library::xmp::export_rating(&library.summary(library.open_item()?))
    }
}

/// `saved` with only the fields `now` changed from `base` laid over it.
fn merge_pending_edits(
    base: &crate::state::EditState,
    now: &crate::state::EditState,
    saved: &crate::state::EditState,
) -> crate::state::EditState {
    let mut merged = saved.clone();
    if now.film != base.film { merged.film = now.film.clone(); }
    if now.paper != base.paper { merged.paper = now.paper.clone(); }
    if now.crop != base.crop { merged.crop = now.crop; }
    if now.border != base.border { merged.border = now.border; }
    if now.brightness_match != base.brightness_match { merged.brightness_match = now.brightness_match.clone(); }
    if now.roll != base.roll { merged.roll = now.roll.clone(); }
    if now.retouch != base.retouch { merged.retouch = now.retouch.clone(); }
    merged.params = merge_changed(&base.params, &now.params, &saved.params);
    merged
}

fn merge_changed(
    base: &serde_json::Value,
    now: &serde_json::Value,
    saved: &serde_json::Value,
) -> serde_json::Value {
    if crate::json::same(now, base) {
        return saved.clone();
    }
    match (base, now, saved) {
        (
            serde_json::Value::Object(base),
            serde_json::Value::Object(now),
            serde_json::Value::Object(saved),
        ) => {
            let mut out = saved.clone();
            for (key, value) in now {
                let merged = match base.get(key) {
                    Some(base) => merge_changed(
                        base,
                        value,
                        saved.get(key).unwrap_or(&serde_json::Value::Null),
                    ),
                    None => value.clone(),
                };
                out.insert(key.clone(), merged);
            }
            serde_json::Value::Object(out)
        }
        (
            serde_json::Value::Array(base),
            serde_json::Value::Array(now),
            serde_json::Value::Array(saved),
        ) if base.len() == now.len() && now.len() == saved.len() => serde_json::Value::Array(
            now.iter()
                .zip(base)
                .zip(saved)
                .map(|((now, base), saved)| merge_changed(base, now, saved))
                .collect(),
        ),
        (
            serde_json::Value::Array(base),
            serde_json::Value::Array(now),
            serde_json::Value::Array(saved),
        ) => merge_array_by_id(base, now, saved)
            .unwrap_or_else(|| serde_json::Value::Array(now.clone())),
        _ => now.clone(),
    }
}

/// Layers with ids (masks, repairs): merge by id so a layer added or removed
/// during load keeps the saved layers and their edits.
fn merge_array_by_id(
    base: &[serde_json::Value],
    now: &[serde_json::Value],
    saved: &[serde_json::Value],
) -> Option<serde_json::Value> {
    let ids = |items: &[serde_json::Value]| -> Option<Vec<String>> {
        items.iter().map(|item| item.get("id")?.as_str().map(str::to_owned)).collect()
    };
    let base_ids = ids(base)?;
    let now_ids = ids(now)?;
    let saved_ids = ids(saved)?;
    let mut unique = saved_ids.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != saved_ids.len() {
        return None;
    }
    let mut out = Vec::new();
    for (index, saved_item) in saved.iter().enumerate() {
        let id = saved_ids[index].as_str();
        let in_base = base_ids.iter().any(|known| known == id);
        let in_now = now_ids.iter().any(|known| known == id);
        if in_base && !in_now {
            continue;
        }
        match (layer_by_id(base, id), layer_by_id(now, id)) {
            (Some(base_item), Some(now_item)) => {
                out.push(merge_changed(base_item, now_item, saved_item))
            }
            (None, Some(now_item)) => out.push(now_item.clone()),
            (Some(_), None) => {}
            (None, None) => out.push(saved_item.clone()),
        }
    }
    for (index, now_item) in now.iter().enumerate() {
        let id = now_ids[index].as_str();
        if !base_ids.iter().any(|known| known == id) && !saved_ids.iter().any(|known| known == id) {
            out.push(now_item.clone());
        }
    }
    Some(serde_json::Value::Array(out))
}

fn layer_by_id<'a>(items: &'a [serde_json::Value], id: &str) -> Option<&'a serde_json::Value> {
    items.iter().find(|item| item.get("id").and_then(serde_json::Value::as_str) == Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pending_edits_keep_saved_fields_and_apply_only_changes() {
        let base = crate::state::EditState {
            params: json!({"prep": {"exposure_ev": 0.0, "shadows": 0.0}, "io": {"scan_film": false}}),
            film: "gold".into(),
            paper: "endura".into(),
            ..Default::default()
        };
        let now = crate::state::EditState {
            params: json!({"prep": {"exposure_ev": 1.0, "shadows": 0.0}, "io": {"scan_film": false}}),
            ..base.clone()
        };
        let saved = crate::state::EditState {
            params: json!({"prep": {"exposure_ev": -2.0, "shadows": 30.0}, "io": {"scan_film": true}}),
            film: "portra".into(),
            paper: "portra_endura".into(),
            ..Default::default()
        };
        let merged = merge_pending_edits(&base, &now, &saved);
        assert_eq!(merged.film, "portra");
        assert_eq!(merged.paper, "portra_endura");
        assert_eq!(merged.params["prep"]["exposure_ev"], 1.0);
        assert_eq!(merged.params["prep"]["shadows"], 30.0);
        assert_eq!(merged.params["io"]["scan_film"], true);
    }

    #[test]
    fn no_pending_change_keeps_the_saved_edits_exactly() {
        let saved = crate::state::EditState { params: json!({"prep": {"exposure_ev": -2.0}}), ..Default::default() };
        assert_eq!(merge_pending_edits(&saved, &saved, &saved), saved);
    }

    #[test]
    fn pending_mask_layers_merge_by_id() {
        let base = json!({"post": {"background_masks": [{"id": "a", "exposure": 0.0}]}});
        let now = json!({"post": {"background_masks": [{"id": "a", "exposure": 1.0}, {"id": "b", "exposure": 0.5}]}});
        let saved = json!({"post": {"background_masks": [{"id": "a", "exposure": 0.0}, {"id": "c", "exposure": -1.0}]}});
        let merged = merge_changed(&base, &now, &saved);
        let masks = merged["post"]["background_masks"].as_array().unwrap();
        let ids: Vec<_> = masks.iter().map(|mask| mask["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a", "c", "b"]);
        assert_eq!(masks[0]["exposure"], 1.0);
        assert_eq!(masks[1]["exposure"], -1.0);
        assert_eq!(masks[2]["exposure"], 0.5);
    }
}
