//! Running a batch export (the Mac's `exportBatch` and `runBatch`): each
//! photograph of the grid's selection with its edits as they were when
//! Export was chosen, one after another, on a worker thread. A photograph
//! whose Match camera brightness isn't solved for its edits is solved just
//! before it exports, in the batch's own helper, as opening it would solve
//! it (the match cache too), and the match is stored with its edits. The
//! journal keeps an unfinished batch for the next launch.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::host;
use super::{Model, Output, dirty, is_raw, library_map as map};
use crate::batch::{self, Existing, Item, Journal, Options, Run, Status};
use crate::engine::{self, EngineClient, EnginePaths, ExportHandle, ExportRequest, ScratchSpace};
use crate::retouch_engine::RetouchEngine;
use crate::state::{self, EditState};
use crate::json as js;

/// What the UI thread holds of a running batch's worker.
#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    closing: AtomicBool,
    export: Mutex<Option<ExportHandle>>,
    queue: Mutex<Queue>,
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<(usize, Item)>,
    /// Source paths of every queued item, for overwrite collision checks.
    sources: Vec<PathBuf>,
    closed: bool,
}

impl Control {
    fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst)
    }
    fn stop(&self, closing: bool) {
        if closing {
            self.closing.store(true, Ordering::SeqCst);
        } else {
            self.cancelled.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = &*self.export.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) {
            handle.cancel();
        }
    }
    fn close_queue(&self) {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).closed = true;
    }
    fn sources(&self) -> Vec<PathBuf> {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).sources.clone()
    }
}

/// What a batch photograph's match is solved with, from the open editor.
#[derive(Clone)]
struct Setup {
    paths: EnginePaths,
    scratch: PathBuf,
    /// The defaults' Prep and print exposure: the solve's own exposure.
    prep: Value,
    print_exposure: Value,
    /// The preview's colour space, which the solve request carries as the
    /// open photograph's does, so the match cache serves both.
    preview_space: String,
    stamp: Option<String>,
}

impl Setup {
    fn solving(&self) -> Solving {
        Solving { prep: self.prep.clone(), print_exposure: self.print_exposure.clone(), preview_space: self.preview_space.clone(), stamp: self.stamp.clone() }
    }
}

/// What a match solve away from the open photograph asks with, as opening
/// it would: the defaults' Prep and print exposure (the solve's own
/// exposure), the preview's colour space and the engine's stamp, so the
/// match cache serves both.
pub(super) struct Solving {
    pub prep: Value,
    pub print_exposure: Value,
    pub preview_space: String,
    pub stamp: Option<String>,
}

impl Model {
    /// The solve's settings for a photograph that isn't open (`Solving`).
    pub(super) fn solving(&mut self) -> Solving {
        Solving {
            prep: js::get(&self.defaults, "prep").clone(),
            print_exposure: js::get(&self.defaults, "enlarger.print_exposure").clone(),
            preview_space: self.preview_space().to_string(),
            stamp: self.match_engine_stamp(),
        }
    }

    /// Export acts on: a context menu's targets, the Library grid's selection,
    /// else the grid or film strip's, else the open photograph.
    pub fn export_targets(&self) -> Vec<negs_library::Item> {
        if let Some(targets) = self.acting_targets() {
            return targets;
        }
        if let Some(targets) = self.library_grid_targets() {
            return targets;
        }
        // One selected strip photo is still the strip's target, not the open photo.
        let targets = self.edit_targets();
        if targets.is_empty() { self.rating_targets() } else { targets }
    }

    /// Export is single when it acts on the open photograph alone.
    pub fn exports_single(&self) -> bool {
        if self.acting_on_others() {
            return false;
        }
        let targets = self.export_targets();
        targets.is_empty() || (targets.len() == 1 && self.library_item().as_ref() == Some(&targets[0]))
    }

    /// Seconds this photograph took in its last export, if it has one.
    pub fn batch_time(&self, photo: &std::path::Path) -> Option<f64> {
        self.batch_times.get(photo).copied()
    }

    pub fn batch_running(&self) -> bool {
        self.batch.as_ref().is_some_and(|b| b.running)
    }

    /// Library items in running batch; empty otherwise.
    pub fn active_batch_items(&self) -> Vec<negs_library::Item> {
        self.batch
            .as_ref()
            .filter(|run| run.running)
            .map(|run| run.journal.items.iter().map(Item::library_item).collect())
            .unwrap_or_default()
    }

    /// One exporter at a time: not during a single export either.
    pub fn can_start_batch(&self) -> bool {
        self.batch_refusal().is_none()
    }

    /// Whether File › Export can start or add to the running batch.
    pub fn can_export_any(&self) -> bool {
        if self.batch_running() {
            return self.append_refusal().is_none() && (!self.export_targets().is_empty() || self.library_item().is_some());
        }
        if self.exports_single() { self.can_export() } else { self.can_start_batch() && !self.export_targets().is_empty() }
    }

    /// "Export Photograph…", or "Export 12 Photographs…" for a grid selection.
    pub fn export_title(&self) -> String {
        let count = if self.exports_single() { 1 } else { self.export_targets().len() };
        if count > 1 { format!("Export {count} Photographs…") } else { "Export Photograph…".into() }
    }

    /// Each target's edits as they are now, and the name it gets.
    pub fn batch_items(&self, targets: &[negs_library::Item], options: &Options) -> Vec<Item> {
        let Some(library) = &self.shelf.library else { return vec![] };
        let open = self.library_item().filter(|_| self.source.is_some());
        let limit = self.prefs.limits_preview();
        let previous = library.state().cloned().unwrap_or_else(negs_library::EditState::empty);
        let mut items: Vec<Item> = targets
            .iter()
            .map(|target| {
                let raw = is_raw(&target.photo);
                let title = library.name(target);
                let mut item = Item {
                    photo: target.photo.clone(),
                    variant: target.variant.clone(),
                    title: title.clone(),
                    state: self.state.clone(),
                    needs_match: false,
                    stores_match: false,
                    rating: negs_library::xmp::export_rating(&library.summary(target)),
                    file_name: String::new(),
                    size: None,
                    look: None,
                    options: Some(options.clone()),
                    status: Status::Waiting,
                    reason: None,
                    written: None,
                    seconds: None,
                };
                let matchable =
                    |s: &EditState| s.brightness_match.is_some() && (raw || js::string(s.value("io.input_interpretation.mode")) == "auto");
                if open.as_ref() == Some(target) {
                    // The source size, not the capped preview, so a large
                    // frame still tiles when it exports.
                    let size = if self.source_size.0 > 0 {
                        crate::crop::Size::new(self.source_size.0 as f64, self.source_size.1 as f64)
                    } else if self.image.is_some() {
                        self.image_size
                    } else {
                        self.placeholder_size
                    };
                    item.size = (!size.is_zero()).then_some((size.width, size.height));
                } else {
                    match library.export_edits_checked(target) {
                        Ok(Some(stored)) => {
                            match map::from_library(&stored.state, limit) {
                                Ok(state) => item.state = state,
                                Err(error) => {
                                    item.status = Status::Failed;
                                    item.reason = Some(format!("Edited with settings this version of Negs can’t read ({error})."));
                                }
                            }
                            item.needs_match = !stored.match_solved && matchable(&item.state);
                            item.stores_match = true;
                            item.look = Some(stored.look);
                            if !stored.missing.is_empty() {
                                item.status = Status::Failed;
                                item.reason = Some(format!("Edited with {}, which this version of Negs doesn’t have.", stored.missing.join(" and ")));
                            }
                        }
                        Ok(None) => {
                            // Never edited: as opening it now would show it.
                            let fresh = library.defaults().new_photo_state(&previous);
                            if let Ok(state) = map::from_library(&fresh, limit) {
                                item.state = state;
                            }
                            item.needs_match = matchable(&item.state);
                        }
                        Err(reason) => {
                            item.status = Status::Failed;
                            item.reason = Some(reason);
                        }
                    }
                }
                if item.status != Status::Failed
                    && let Some(problem) = crate::masks::MaskStack::load(&item.state.params).problems().first()
                {
                    item.status = Status::Failed;
                    item.reason = Some(problem.clone());
                }
                item.file_name = options.file_name(&batch::batch_name(&target.photo, &title), &item.state.film);
                item
            })
            .collect();
        let names = batch::unique(&items.iter().map(|i| i.file_name.clone()).collect::<Vec<_>>());
        for (item, name) in items.iter_mut().zip(names) {
            item.file_name = name;
        }
        items
    }

    /// Starts exporting `targets` to `folder` with their edits as they are
    /// now, once the open photograph's match has settled if it is one of
    /// them. `named` names a batch of one.
    pub fn export_batch(&mut self, targets: Vec<negs_library::Item>, folder: PathBuf, options: Options, named: Option<String>) {
        if self.batch_running() {
            if let Err(reason) = self.append_batch(targets, folder, options, named) {
                self.refuse(&reason);
            }
            return;
        }
        let open_is_target = self.library_item().is_some_and(|open| targets.contains(&open));
        let start = move |model: &mut Model| {
            model.start_export_batch(&targets, folder, options, named);
        };
        if open_is_target { self.after_brightness(Output::Export, start) } else { start(self) }
    }

    /// Why adding to active batch cannot happen now, or None.
    pub fn append_refusal(&self) -> Option<&'static str> {
        if self.closing {
            Some("Negs is closing.")
        } else if !self.batch_running() {
            Some("No export is running.")
        } else if self.batch_control.is_none() {
            Some("The export is finishing.")
        } else {
            None
        }
    }

    /// Adds `targets` to running batch with `options`; returns count added.
    pub fn append_batch(&mut self, targets: Vec<negs_library::Item>, folder: PathBuf, options: Options, named: Option<String>) -> Result<usize, String> {
        if let Some(reason) = self.append_refusal() {
            return Err(reason.into());
        }
        if targets.is_empty() {
            return Err("Select photographs to add.".into());
        }
        let active = self.active_batch_items();
        let mut seen = Vec::new();
        let targets: Vec<negs_library::Item> = targets
            .into_iter()
            .filter(|target| {
                if active.contains(target) || seen.contains(target) {
                    return false;
                }
                seen.push(target.clone());
                true
            })
            .collect();
        if targets.is_empty() {
            return Err("Those photographs are already in the active export.".into());
        }
        let (destination, existing_items) = {
            let Some(run) = self.batch.as_ref().filter(|run| run.running) else {
                return Err("No export is running.".into());
            };
            (run.journal.destination.clone(), run.journal.items.clone())
        };
        if folder != destination {
            return Err(format!("The active export writes to {}. Use that folder or wait for it to finish.", destination.display()));
        }
        let mut items = self.batch_items(&targets, &options);
        if items.is_empty() {
            return Err("Select photographs to add.".into());
        }
        if let (Some(named), [item]) = (named, items.as_mut_slice()) {
            item.file_name = named;
        }
        let mut taken: std::collections::HashSet<String> = existing_items.iter().map(|item| item.file_name.to_lowercase()).collect();
        for item in &mut items {
            let name = batch::numbered(&item.file_name, |name| taken.contains(&name.to_lowercase()));
            item.file_name = name.clone();
            taken.insert(name.to_lowercase());
        }
        let default_options = self.batch.as_ref().map(|run| run.journal.options.clone()).unwrap_or_default();
        let mut journal = Journal::new(destination, default_options, existing_items);
        journal.items.extend(items.iter().cloned());
        if let Some(reason) = batch_collision(&journal) {
            return Err(reason);
        }
        let Some(control) = self.batch_control.as_ref() else {
            return Err("The export is finishing.".into());
        };
        {
            let mut queue = control.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if queue.closed || control.stopped() {
                return Err("The export is finishing.".into());
            }
            let base = queue.sources.len();
            if base != journal.items.len() - items.len() {
                return Err("The export is finishing.".into());
            }
            for (offset, item) in items.iter().enumerate() {
                let index = base + offset;
                queue.sources.push(item.photo.clone());
                queue.pending.push_back((index, item.clone()));
            }
        }
        let Some(run) = self.batch.as_mut() else { return Err("The export is finishing.".into()); };
        run.journal.items.extend(items.iter().cloned());
        let _ = run.journal.write(&self.batch_journal);
        self.mark(dirty::STATUS | dirty::STRIP);
        host::batch_refresh();
        Ok(items.len())
    }

    fn start_export_batch(&mut self, targets: &[negs_library::Item], folder: PathBuf, options: Options, named: Option<String>) -> bool {
        if !self.can_start_batch() || targets.is_empty() {
            let reason = if targets.is_empty() {
                "Select photographs in the Library to export."
            } else {
                self.batch_refusal().unwrap_or("The export cannot start now.")
            };
            self.refuse(reason);
            return false;
        }
        let mut items = self.batch_items(targets, &options);
        if let (Some(named), [item]) = (named, items.as_mut_slice()) {
            item.file_name = named;
        }
        // Replacing any photograph in the set is refused, as for a single export.
        let journal = Journal::new(folder, options, items);
        if let Some(reason) = batch_collision(&journal) {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
            return false;
        }
        self.start_batch(journal)
    }

    fn start_batch(&mut self, journal: Journal) -> bool {
        if !self.can_start_batch() {
            self.refuse(self.batch_refusal().unwrap_or("The export cannot start now."));
            return false;
        }
        if let Some(reason) = batch_collision(&journal) {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
            return false;
        }
        // New run owns progress panel, including repeat export after prior run.
        self.batch_popover_shown = true;
        self.batch = Some(Run { journal, current: None, running: false, cancelled: false, current_started: None });
        self.launch_batch();
        true
    }

    fn launch_batch(&mut self) {
        let (Some(run), Some(engine), Some(paths)) = (self.batch.as_mut(), self.engine.clone(), self.paths.clone()) else { return };
        run.running = true;
        run.cancelled = false;
        let journal = run.journal.clone();
        let _ = journal.write(&self.batch_journal);
        let control = Arc::new(Control::default());
        {
            let mut queue = control.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            queue.sources = journal.items.iter().map(|item| item.photo.clone()).collect();
            queue.pending = journal.items.iter().cloned().enumerate().filter(|(_, item)| item.status == Status::Waiting).collect();
        }
        self.batch_control = Some(control.clone());
        let setup = Setup {
            paths,
            scratch: engine.directory().to_path_buf(),
            prep: js::get(&self.defaults, "prep").clone(),
            print_exposure: js::get(&self.defaults, "enlarger.print_exposure").clone(),
            preview_space: self.preview_space().to_string(),
            stamp: self.match_engine_stamp(),
        };
        self.status = String::new();
        self.mark(dirty::STATUS | dirty::CHROME | dirty::STRIP);
        let destination = journal.destination.clone();
        let default_options = journal.options.clone();
        #[cfg(test)]
        let background = host::testing::background();
        std::thread::spawn(move || {
            #[cfg(test)]
            let _background = background;
            run_batch(destination, default_options, setup, control);
        });
    }

    /// One photograph began (`index`), or ended (`item`).
    fn batch_progress(&mut self, index: usize, item: Option<Item>) {
        let path = self.batch_journal.clone();
        let Some(run) = self.batch.as_mut() else { return };
        match item {
            None => {
                run.current = Some(index);
                run.current_started = Some(std::time::Instant::now());
            }
            Some(item) => {
                // A match solved for stored edits is stored with them.
                if item.stores_match && item.needs_match && item.status == Status::Done {
                    store_match(self, &item);
                }
                // Its time stays for the export queue's list and total.
                if let Some(seconds) = item.seconds {
                    self.batch_times.insert(item.photo.clone(), seconds);
                }
                let Some(run) = self.batch.as_mut() else { return };
                run.current_started = None;
                if let Some(slot) = run.journal.items.get_mut(index) {
                    *slot = item;
                }
                let _ = run.journal.write(&path);
            }
        }
        self.mark(dirty::STATUS | dirty::STRIP);
        host::batch_refresh();
    }

    /// The worker is done: everything exported, cancelled, or quitting.
    fn batch_ended(&mut self) {
        self.batch_control = None;
        if self.closing {
            // The journal stays for the next launch.
            return;
        }
        {
            let Some(run) = self.batch.as_mut() else { return };
            run.running = false;
            run.current = None;
        }
        Journal::remove(&self.batch_journal);
        let Some(run) = self.batch.as_ref() else { return };
        self.status = run.finished_words();
        crate::trace::event("batch_finished", || json!({"exported": run.exported(), "failed": run.failures().len(), "skipped": run.skipped(), "cancelled": run.cancelled}));
        let lightroom = run.journal.options.lightroom.as_deref().map(crate::lightroom::Kind::from_key);
        let written: Vec<PathBuf> = run.journal.items.iter().filter(|i| i.status == Status::Done).filter_map(|i| i.written.clone()).collect();
        let (failed, cancelled) = (run.failures().len(), run.cancelled);
        if !run.needs_attention() && !self.batch_popover_shown {
            self.batch = None;
        }
        self.mark(dirty::STATUS | dirty::CHROME | dirty::STRIP);
        host::batch_refresh();
        if let Some(kind) = lightroom {
            self.lightroom_batch_finished(kind, written, failed, cancelled);
        }
    }

    pub fn cancel_batch(&mut self) {
        if let (Some(run), Some(control)) = (self.batch.as_mut(), &self.batch_control) {
            if run.running {
                run.cancelled = true;
                control.stop(false);
                self.mark(dirty::STATUS);
            }
        }
    }

    /// At quit: the exporter stops, and the journal stays.
    pub(super) fn stop_batch_for_quit(&mut self) {
        if let Some(control) = &self.batch_control {
            control.stop(true);
        }
    }

    /// The failed photographs again.
    pub fn retry_batch(&mut self) {
        if self.closing || !self.can_start_batch() {
            return;
        }
        let Some(run) = self.batch.as_mut().filter(|r| !r.running) else { return };
        for item in &mut run.journal.items {
            if item.status == Status::Failed {
                item.status = Status::Waiting;
                item.reason = None;
            }
        }
        if run.journal.remaining() > 0 {
            self.launch_batch();
        }
    }

    /// Forgets a finished batch, once its popover is closed.
    pub fn clear_batch(&mut self) {
        if !self.batch_running() {
            self.batch = None;
            self.mark(dirty::STATUS | dirty::STRIP);
        }
    }

    /// The batch's files, or its folder.
    pub fn batch_written(&self) -> (PathBuf, Vec<PathBuf>) {
        let Some(run) = &self.batch else { return (PathBuf::new(), vec![]) };
        let written = run.journal.items.iter().filter_map(|i| i.written.clone()).filter(|p| p.exists()).collect();
        (run.journal.destination.clone(), written)
    }

    /// A batch the last session didn't finish: its journal, unless there's
    /// nothing left (then it goes).
    pub fn unfinished_batch(&self) -> Option<Journal> {
        if self.batch.is_some() || self.closing {
            return None;
        }
        let journal = Journal::read(&self.batch_journal)?;
        if journal.remaining() == 0 {
            Journal::remove(&self.batch_journal);
            return None;
        }
        Some(journal)
    }

    /// Resumes it (Resume), or forgets it (Discard). False if it couldn't start yet.
    pub fn resume_batch(&mut self, journal: Journal, resume: bool) -> bool {
        if !resume {
            Journal::remove(&self.batch_journal);
            return true;
        }
        if self.start_batch(journal) {
            return true;
        }
        if self.error.is_none() {
            self.error = Some("The export couldn’t resume yet. Try again once Negs has started.".into());
            self.mark(dirty::ERROR);
        }
        false
    }
}

/// The grain switches both batch export paths send to the engine.
fn set_grain_params(params: &mut Value, options: &Options) {
    js::set(params, "settings.serial_grain", Value::Bool(options.low_memory));
    js::set(params, "settings.use_fast_stats", Value::Bool(options.use_fast_grain()));
}

/// Request parameters shared by batch and worker Fast paths; never caps size.
fn export_params(state: &EditState, options: &Options) -> Value {
    let mut params = state.params.clone();
    set_grain_params(&mut params, options);
    params
}

/// Develop one batch item to `destination` with its edits, no border.
/// Used by the Carousel renderer, which composes the cropped photo itself.
pub fn export_item_to(item: &Item, destination: PathBuf, options: &Options) -> Result<()> {
    export_item_to_with_handle(item, destination, options, &ExportHandle::default())
}

/// [`export_item_to`] with a shared handle, so a carousel preview can cancel
/// the helper when the selected slide changes.
pub fn export_item_to_with_handle(item: &Item, destination: PathBuf, options: &Options, handle: &ExportHandle) -> Result<()> {
    if handle.cancelled() {
        return Err(anyhow::Error::new(engine::Cancelled));
    }
    let paths = EnginePaths::locate()?;
    let scratch = ScratchSpace::new()?;
    let state = item.state.clone();
    let params = export_params(&state, options);
    let executable = options.export_engine().executable(&paths)?;
    // The source's own header, or large for a RAW whose header has no size.
    let source = item
        .size
        .or_else(|| image::image_dimensions(&item.photo).ok().map(|(w, h)| (w as f64, h as f64)));
    let source_pixels = source.map_or(u64::MAX, |(w, h)| (w.max(0.0) * h.max(0.0)) as u64);
    let tiled = options.export_engine().tiles(source_pixels);
    let crop = state.crop.cropped().then_some(state.crop);
    // Retouch reruns its look on the developed base, then saves the chosen format.
    let retouch = state.retouch_look().cloned();
    if retouch.is_some() && crate::retouch_engine::engine_binary().is_none() {
        return Err(anyhow!("Retouch is not installed. Set it up in the Retouch tab, then export again."));
    }
    let source_temp = retouch.as_ref().map(|_| OwnedTemp::reserve_beside(&destination, "retouch-source", "tif")).transpose()?;
    let retouched_temp = retouch.as_ref().map(|_| OwnedTemp::reserve_retouch(&destination)).transpose()?;
    let developed = source_temp.as_ref().map_or_else(|| destination.clone(), |temp| temp.path().to_path_buf());
    let save = if retouch.is_some() {
        crate::model::SaveSettings {
            bit_depth: if options.low_memory { 8 } else { 16 },
            ..options.save()
        }
    } else {
        options.save()
    };
    let mut request = ExportRequest {
        executable,
        engine: options.export_engine(),
        data: paths.data.clone(),
        scratch: scratch.directory.clone(),
        source: item.photo.clone(),
        destination: developed.clone(),
        film: state.film.clone(),
        paper: state.paper.clone(),
        params,
        scan_film: js::boolean(state.value("io.scan_film")),
        crop,
        border: None,
        size_arguments: options.size().arguments(),
        save_arguments: save.arguments(),
        tiled,
    };
    let mut erase_engine = None;
    if let Some(sharpened) = crate::erase_export::rerun(&request, save.space_name(), handle, &mut erase_engine)? {
        request.params = sharpened;
    }
    drop(erase_engine);
    let result = engine::run_export(&request, handle).and_then(|_| {
        let (Some(look), Some(retouched)) = (retouch.as_ref(), retouched_temp.as_ref()) else { return Ok(()) };
        let binary = crate::retouch_engine::engine_binary().ok_or_else(|| anyhow!(
            "Retouch is not installed. Set it up in the Retouch tab, then export again."
        ))?;
        let mut engine = RetouchEngine::start(&binary)?;
        engine.open(&developed)?;
        engine.export(retouched.path(), look.clone())?;
        drop(engine);
        save_retouched(retouched.path(), &destination, options)
    });
    scratch.remove();
    result
}

/// Stores a batch photograph's solved match with its edits, if they're
/// still the ones it was solved for (`store_solved_match`).
fn store_match(model: &mut Model, item: &Item) {
    let (Some(library), Some(look)) = (model.shelf.library.as_mut(), item.look.as_deref()) else { return };
    let target = item.library_item();
    if library.store_solved_match(&target, look, &map::to_library(&item.state)) {
        model.mark(dirty::STRIP);
    }
}

/// The worker: what's waiting, one photograph at a time.
fn run_batch(destination: PathBuf, default_options: Options, setup: Setup, control: Arc<Control>) {
    let mut helper: Option<EngineClient> = None;
    // One retouch engine for the batch: its models load once, at the first
    // retouched photograph.
    let mut retouch: Option<RetouchEngine> = None;
    let generation = AtomicU64::new(0);
    loop {
        if control.stopped() {
            control.close_queue();
            break;
        }
        let next = {
            let mut queue = control.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(next) = queue.pending.pop_front() {
                Some(next)
            } else {
                queue.closed = true;
                None
            }
        };
        let Some((index, item)) = next else { break; };
        host::post(move |model: &mut Model| model.batch_progress(index, None));
        let started = std::time::Instant::now();
        let options = item.options.clone().unwrap_or_else(|| default_options.clone());
        let mut done = export_item(item.clone(), &destination, &options, &setup, &control, &mut helper, &mut retouch, &generation);
        done.seconds = Some(started.elapsed().as_secs_f64());
        // Cancelled, or quitting: it stays waiting.
        if done.status == Status::Waiting {
            control.close_queue();
            break;
        }
        host::post(move |model: &mut Model| model.batch_progress(index, Some(done)));
    }
    control.close_queue();
    if let Some(helper) = helper {
        helper.stop();
    }
    // `retouch` drops here and stops its engine.
    host::post(|model: &mut Model| model.batch_ended());
}

/// One photograph: its match solved if it needs one, then the exporter.
/// Still waiting if it was cancelled.
fn export_item(
    mut item: Item,
    folder: &Path,
    options: &Options,
    setup: &Setup,
    control: &Control,
    helper: &mut Option<EngineClient>,
    retouch_engine: &mut Option<RetouchEngine>,
    generation: &AtomicU64,
) -> Item {
    let failed = |mut item: Item, reason: String| {
        item.status = Status::Failed;
        item.reason = Some(reason);
        item
    };
    if !folder.is_dir() {
        let name = folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        return failed(item, format!("The folder “{name}” is missing."));
    }
    if !item.photo.exists() {
        return failed(item, "The photograph is missing.".into());
    }
    let mut name = item.file_name.clone();
    let taken = |name: &str| folder.join(name).exists();
    if taken(&name) {
        match options.existing {
            Existing::Skip => {
                item.status = Status::Skipped;
                item.reason = Some(format!("{name} already exists."));
                return item;
            }
            Existing::Number => name = batch::numbered(&name, taken),
            Existing::Replace => {}
        }
    }
    let destination = folder.join(&name);
    if destination_collides(&destination, &control.sources()) {
        return failed(item, "It would replace a photograph in this export.".into());
    }
    let mut state = item.state.clone();
    let mut size = item.size;
    let border = state.border;
    let border_needs_size = size.is_none() && border.enabled && border.export && border.style == crate::border::BorderStyle::Film35;
    // A Fast export with no known size may be large: read it, and if that
    // fails, tile rather than risk a whole-frame OOM.
    let tiling_needs_size = size.is_none() && options.export_engine() == crate::engine::ExportEngine::Fast;
    let needs_size = border_needs_size || tiling_needs_size;
    if item.needs_match || needs_size {
        if helper.is_none() {
            match EngineClient::start(setup.paths.clone()) {
                Ok(started) => *helper = Some(started),
                Err(error) if border_needs_size => return failed(item, format!("{error:#}")),
                Err(_) => {}
            }
        }
        if let Some(engine) = helper.as_ref() {
            let id = generation.fetch_add(1, Ordering::SeqCst) + 1;
            match solve_match(engine, &item.photo, &item.state, item.needs_match, &setup.solving(), id, "batch") {
                Ok((solved, decoded)) => {
                    state = solved;
                    size = Some((decoded.0 as f64, decoded.1 as f64));
                }
                // Unmatched, as the photograph would open; a 35mm border needs the size.
                Err(error) if border_needs_size => return failed(item, format!("{error:#}")),
                Err(_) => {}
            }
        }
        if control.stopped() {
            return item;
        }
    }
    let executable = match options.export_engine().executable(&setup.paths) {
        Ok(executable) => executable,
        Err(error) => return failed(item, format!("{error:#}")),
    };
    let photo = state.crop.size_of(size.map_or(crate::crop::Size::ZERO, |(w, h)| crate::crop::Size { width: w, height: h }));
    // Unknown after a failed size read: assume large, so a Fast export tiles.
    let source_pixels = size.map_or(
        if tiling_needs_size { u64::MAX } else { 0 },
        |(w, h)| (w.max(0.0) * h.max(0.0)) as u64,
    );
    let tiled = options.export_engine().tiles(source_pixels);
    let params = export_params(&state, options);
    let crop = state.crop.cropped().then_some(state.crop);
    // Retouch reruns its look on a lossless full-size base before the final
    // encode: the preview's 2048 px JPEG is never the exported photograph.
    let retouch = state.retouch_look().cloned();
    // A missing engine is known before the base is developed: do not spend a
    // full render on a photograph that cannot be retouched.
    if retouch.is_some() && crate::retouch_engine::engine_binary().is_none() {
        return failed(item, "Retouch is not installed. Set it up in the Retouch tab, then export again.".into());
    }
    // Social frames compose from a lossless developed temp, then encode once.
    let social = options.social;
    let extension = destination.extension().and_then(|extension| extension.to_str()).unwrap_or("png");
    let final_temp = match OwnedTemp::reserve_beside(&destination, "export", extension) {
        Ok(temp) => temp,
        Err(error) => return failed(item, format!("{error:#}")),
    };
    let retouch_source = if retouch.is_some() {
        match OwnedTemp::reserve_beside(&destination, "retouch-source", "tif") {
            Ok(temp) => Some(temp),
            Err(error) => return failed(item, format!("{error:#}")),
        }
    } else {
        None
    };
    let social_source = if retouch.is_none() && social.is_some() {
        match OwnedTemp::reserve_beside(&destination, "social-source", "png") {
            Ok(temp) => Some(temp),
            Err(error) => return failed(item, format!("{error:#}")),
        }
    } else {
        None
    };
    let engine_destination = retouch_source
        .as_ref()
        .or(social_source.as_ref())
        .map_or_else(|| final_temp.path().to_path_buf(), |temp| temp.path().to_path_buf());
    let retouched_temp = if retouch.is_some() {
        match OwnedTemp::reserve_retouch(&destination) {
            Ok(temp) => Some(temp),
            Err(error) => return failed(item, format!("{error:#}")),
        }
    } else {
        None
    };
    let retouched = retouched_temp.as_ref().map(|temp| temp.path().to_path_buf());
    let retouched_sidecar = retouched.as_ref().map(|path| retouch_sidecar(path));
    // The engine reads and writes 16-bit TIFF; the final file gets the chosen
    // depth, quality and colour space below.
    let save = if retouch.is_some() {
        crate::model::SaveSettings {
            bit_depth: if options.low_memory { 8 } else { 16 },
            ..options.save()
        }
    } else {
        options.save()
    };
    let mut request = ExportRequest {
        executable,
        engine: options.export_engine(),
        data: setup.paths.data.clone(),
        scratch: setup.scratch.clone(),
        source: item.photo.clone(),
        destination: engine_destination.clone(),
        film: state.film.clone(),
        paper: state.paper.clone(),
        params,
        scan_film: js::boolean(state.value("io.scan_film")),
        crop,
        border: state.border.exported(photo.width as u32, photo.height as u32),
        size_arguments: options.size().arguments(),
        save_arguments: save.arguments(),
        tiled,
    };
    // A small erased object reruns its fill at export size, not through an
    // upscaled preview patch. Retouch later reuses the same engine session.
    let handle = ExportHandle::default();
    *control.export.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(handle.clone());
    if control.stopped() {
        handle.cancel();
    }
    match crate::erase_export::rerun(&request, save.space_name(), &handle, retouch_engine) {
        Ok(Some(sharpened)) => request.params = sharpened,
        Ok(None) => {}
        Err(error) if error.is::<engine::Cancelled>() => {
            *control.export.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            return item;
        }
        Err(error) => {
            // A failed engine must not serve every later item.
            *retouch_engine = None;
            *control.export.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            return failed(item, format!("{error:#}"));
        }
    }
    let outcome = match engine::run_export(&request, &handle) {
        Ok(done) => {
            let finished = (|| -> Result<()> {
                if control.stopped() {
                    return Err(anyhow::Error::new(engine::Cancelled));
                }
                if let (Some(look), Some(retouched)) = (retouch.as_ref(), retouched.as_ref()) {
                    if retouch_engine.is_none() {
                        let binary = crate::retouch_engine::engine_binary().ok_or_else(|| anyhow!(
                            "Retouch is not installed. Set it up in the Retouch tab, then export again."
                        ))?;
                        *retouch_engine = Some(RetouchEngine::start(&binary)?);
                    }
                    let engine = retouch_engine.as_mut().expect("the retouch engine started");
                    engine.open(&engine_destination)?;
                    engine.export(retouched, look.clone())?;
                    if control.stopped() {
                        return Err(anyhow::Error::new(engine::Cancelled));
                    }
                    if let Some(format) = social {
                        crate::social::compose_export(retouched, final_temp.path(), format, options.jpeg_quality)
                            .map_err(anyhow::Error::msg)?;
                    } else {
                        save_retouched(retouched, final_temp.path(), options)?;
                    }
                } else if let Some(format) = social {
                    crate::social::compose_export(&engine_destination, final_temp.path(), format, options.jpeg_quality)
                        .map_err(anyhow::Error::msg)?;
                }
                Ok(())
            })();
            match finished {
                Ok(()) => Ok(done),
                Err(error) => {
                    // A crashed or failed sidecar must not be reused for the next item.
                    *retouch_engine = None;
                    Err(error)
                }
            }
        }
        Err(error) => Err(error),
    };
    let outcome = outcome.and_then(|done| match item.rating {
        Some(rating) => negs_library::xmp::embed_in_file(final_temp.path(), rating).map(|_| done).map_err(anyhow::Error::from),
        None => Ok(done),
    });
    *control.export.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    if let Some(sidecar) = &retouched_sidecar {
        let _ = std::fs::remove_file(sidecar);
    }
    let outcome = outcome.and_then(|done| {
        if control.stopped() {
            return Err(anyhow::Error::new(engine::Cancelled));
        }
        if destination_collides(&destination, &control.sources()) {
            return Err(anyhow!("The export would replace another photograph in this set. Choose a different folder or file name."));
        }
        final_temp.publish(&destination).map(|()| done)
    });
    match outcome {
        Ok(_) => {
            item.state = state;
            item.status = Status::Done;
            item.written = Some(destination);
            item.reason = None;
            item
        }
        Err(error) if error.is::<engine::Cancelled>() || control.stopped() => item,
        Err(error) => failed(item, format!("{error:#}")),
    }
}

/// A hidden temporary file beside its destination. `create_new` reserves the
/// name and proves this run owns it, so cleanup never removes another file.
struct OwnedTemp {
    path: PathBuf,
    keep: bool,
}

impl OwnedTemp {
    fn reserve_beside(destination: &Path, tag: &str, extension: &str) -> Result<Self> {
        let folder = destination.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let stem = destination.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        for serial in 0..1024u64 {
            let path = folder.join(format!(".{stem}.negs-{tag}-{}-{serial}.{extension}", std::process::id()));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path, keep: false }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(anyhow!("Could not reserve {}: {error}", path.display())),
            }
        }
        Err(anyhow!("Could not reserve a temporary file beside {}", destination.display()))
    }

    fn reserve_retouch(destination: &Path) -> Result<Self> {
        let folder = destination.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let stem = destination.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        for serial in 0..1024u64 {
            let path = folder.join(format!(".{stem}.negs-retouch-{}-{serial}.tif", std::process::id()));
            if retouch_sidecar(&path).exists() {
                continue;
            }
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path, keep: false }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(anyhow!("Could not reserve {}: {error}", path.display())),
            }
        }
        Err(anyhow!("Could not reserve a Retouch temporary file beside {}", destination.display()))
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn publish(mut self, destination: &Path) -> Result<()> {
        crate::platform::replace_file(&self.path, destination)?;
        self.keep = true;
        Ok(())
    }
}

impl Drop for OwnedTemp {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn retouch_sidecar(path: &Path) -> PathBuf {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{name}.retouch.json"))
}

fn destination_collides(destination: &Path, sources: &[PathBuf]) -> bool {
    sources.iter().any(|source| crate::platform::same_file(destination, source))
}

fn planned_name(folder: &Path, options: &Options, item: &Item) -> Option<String> {
    let taken = |name: &str| folder.join(name).exists();
    let mut name = item.file_name.clone();
    if taken(&name) {
        match options.existing {
            Existing::Skip => return None,
            Existing::Number => name = batch::numbered(&name, taken),
            Existing::Replace => {}
        }
    }
    Some(name)
}

fn batch_collision(journal: &Journal) -> Option<String> {
    let sources: Vec<PathBuf> = journal.items.iter().map(|item| item.photo.clone()).collect();
    for item in journal.items.iter().filter(|item| item.status == Status::Waiting) {
        let options = item.effective_options(&journal.options);
        let Some(name) = planned_name(&journal.destination, options, item) else { continue };
        let destination = journal.destination.join(name);
        if destination_collides(&destination, &sources) {
            return Some(format!(
                "The export would replace {}. Choose a different folder or file name to preserve the original photographs.",
                destination.display()
            ));
        }
    }
    None
}

/// Write the engine's retouched TIFF as the chosen file: the card's format,
/// bit depth, colour space and JPEG quality. The engine's metadata comes along.
fn save_retouched(source: &Path, destination: &Path, options: &Options) -> Result<()> {
    let decoded = image::open(source)
        .map_err(|error| anyhow!("The retouched photograph could not be read: {error}"))?;
    let save = options.save();
    let metadata = spektrafilm_io::read_metadata(source);
    let settings = spektrafilm_io::save::SaveOptions {
        jpeg_quality: save.jpeg_quality.clamp(1, 100) as u8,
        bit_depth: Some(save.bit_depth as u8),
        color_space: save.space_name().into(),
        ..Default::default()
    };
    if save.bit_depth == 16 {
        let rgb = match decoded {
            image::DynamicImage::ImageRgb16(rgb) => rgb,
            image::DynamicImage::ImageRgba16(rgba) => {
                let mut rgb: image::ImageBuffer<image::Rgb<u16>, Vec<u16>> =
                    image::ImageBuffer::new(rgba.width(), rgba.height());
                for (source, pixel) in rgba.pixels().zip(rgb.pixels_mut()) {
                    pixel.0 = [source.0[0], source.0[1], source.0[2]];
                }
                rgb
            }
            other => {
                let rgb = other.to_rgb8();
                let mut wide: image::ImageBuffer<image::Rgb<u16>, Vec<u16>> =
                    image::ImageBuffer::new(rgb.width(), rgb.height());
                for (source, pixel) in rgb.pixels().zip(wide.pixels_mut()) {
                    pixel.0 = [
                        u16::from(source.0[0]) * 257,
                        u16::from(source.0[1]) * 257,
                        u16::from(source.0[2]) * 257,
                    ];
                }
                wide
            }
        };
        spektrafilm_io::save::save_rgb16_with_options(
            rgb.as_raw(), rgb.width(), rgb.height(), destination, metadata.as_ref(), &settings,
        )
        .map_err(|error| anyhow!("Could not write {}: {error:#}", destination.display()))
    } else {
        let rgb = decoded.to_rgb8();
        spektrafilm_io::save::save_rgb8_with_options(
            rgb.as_raw(), rgb.width(), rgb.height(), destination, metadata.as_ref(), &settings,
        )
        .map_err(|error| anyhow!("Could not write {}: {error:#}", destination.display()))
    }
}

/// Solves the match of `state` for `source`, a photograph that isn't open,
/// in a helper of its own (the batch's, or Compare's), as opening it would
/// (`reconcile_brightness_match`: the same request, reference and match
/// cache), and gives its size, which the decode reads. The state comes back
/// matched, or as it was if its match isn't needed (`needs_match`).
/// `name` keeps its scratch files apart.
pub(super) fn solve_match(
    engine: &EngineClient,
    source: &std::path::Path,
    edits: &EditState,
    needs_match: bool,
    setup: &Solving,
    generation: u64,
    name: &str,
) -> Result<(EditState, (u32, u32))> {
    let ask = |command: Value| -> Result<Value> {
        let name = command["command"].as_str().unwrap_or_default().to_string();
        let (sender, receiver) = std::sync::mpsc::channel();
        engine.request(command, engine::timeout_for(&name), move |result| {
            let _ = sender.send(result.map(|(_, v)| v));
        });
        receiver.recv()?
    };
    let mut request = edits.clone();
    js::set(&mut request.params, "io.output_color_space", Value::String(setup.preview_space.clone()));
    js::set(&mut request.params, "prep", setup.prep.clone());
    js::set(&mut request.params, "enlarger.print_exposure", setup.print_exposure.clone());
    let buffer = engine.directory().join(format!("{name}-decode.rgba"));
    let decode = json!({
        "command": "thumbnail", "input": source, "source_generation": generation,
        "film": request.film, "paper": request.paper, "params": request.params,
        "long_side": 16, "preview_path": buffer, "reduced_decode": false, "decode_only": true,
    });
    let raw_named = is_raw(source);
    let (decoded, preview) = std::thread::scope(|scope| {
        let preview = (raw_named && needs_match).then(|| scope.spawn(|| crate::brightness::read_camera_preview(source)));
        let decoded = ask(decode);
        (decoded, preview.map(|thread| thread.join().unwrap_or_else(|_| Err(anyhow!("The camera preview couldn’t be read.")))))
    });
    let _ = std::fs::remove_file(&buffer);
    let decoded = decoded?;
    let size = (js::number(&decoded["source_width"]) as u32, js::number(&decoded["source_height"]) as u32);
    if !needs_match {
        return Ok((edits.clone(), size));
    }
    let key = setup.stamp.as_ref().and_then(|stamp| crate::match_cache::key(source, &request, stamp));
    let kept = key.as_ref().and_then(|key| crate::match_cache::shared().solved(key));
    let (ev, limited) = match kept {
        Some(kept) => kept,
        None => {
            let png = crate::brightness::reference(source, js::boolean(&decoded["raw"]), preview, size)?;
            let reference = engine.directory().join(format!("{name}-brightness-{generation}.png"));
            std::fs::write(&reference, png)?;
            let placed = ask(json!({
                "command": "place_exposure", "input": source, "source_generation": generation,
                "film": request.film, "paper": request.paper, "params": request.params, "reference_path": reference,
            }));
            let _ = std::fs::remove_file(&reference);
            let placed = placed?;
            let ev = placed["exposure_ev"].as_f64().filter(|ev| ev.is_finite() && (state::PREP_EXPOSURE_RANGE.0..=state::PREP_EXPOSURE_RANGE.1).contains(ev));
            let ev = ev.ok_or_else(|| anyhow!("No reliable brightness match with these settings."))?;
            let limited = js::boolean(&placed["highlight_limited"]);
            if let Some(key) = key.filter(|key| setup.stamp.as_ref().and_then(|stamp| crate::match_cache::key(source, &request, stamp)).as_ref() == Some(key)) {
                crate::match_cache::shared().store(key, ev, limited);
            }
            (ev, limited)
        }
    };
    let matched = batch::matched(edits, ev, limited, state::match_inputs(edits)).unwrap_or_else(|| edits.clone());
    Ok((matched, size))
}

#[cfg(test)]
mod resolution_tests {
    use super::{Options, export_params};
    use crate::json;
    use crate::social::SlideFormat;
    use crate::state::EditState;
    use serde_json::json;

    #[test]
    fn batch_and_worker_params_keep_full_resolution_for_bounded_exports() {
        for (format, edge, pixels) in [
            (None, "long", 2048),
            (None, "short", 1440),
            (Some(SlideFormat::Post), "long", 1350),
        ] {
            let mut state = EditState::default();
            let options = Options { engine: "fast".into(), edge: edge.into(), pixels, format: "jpeg".into(), social: format, ..Options::default() };
            let params = export_params(&state, &options);
            assert!(json::get(&params, "io.photo_long_side_px").is_null(), "fit must not cap working size");
            assert!(json::get(&params, "io.upscale_factor").is_null(), "empty state stays untouched");
            let expected = vec![
                if edge == "long" { "--long-edge".to_string() } else { "--short-edge".to_string() },
                pixels.to_string(),
            ];
            assert_eq!(options.size().arguments(), expected, "fit arguments stay on the request");

            json::set(&mut state.params, "io.photo_long_side_px", json!(6000));
            json::set(&mut state.params, "io.upscale_factor", json!(1.0));
            let params = export_params(&state, &options);
            assert_eq!(json::get(&params, "io.photo_long_side_px").as_u64(), Some(6000), "explicit Image Size stays");
            assert_eq!(json::get(&params, "io.upscale_factor").as_f64(), Some(1.0), "upscale factor stays 1");
        }
    }
}

#[cfg(test)]
mod grain_tests {
    use super::{Options, set_grain_params};
    use crate::json;
    use serde_json::json;

    #[test]
    fn batch_writes_fast_grain_only_for_fast() {
        let mut options = Options { fast_grain: true, ..Options::default() };
        options.engine = "reference".into();
        let mut params = json!({});
        set_grain_params(&mut params, &options);
        assert_eq!(json::get(&params, "settings.use_fast_stats"), &json!(false));
        options.engine = "fast".into();
        set_grain_params(&mut params, &options);
        assert_eq!(json::get(&params, "settings.use_fast_stats"), &json!(true));
    }
}

#[cfg(test)]
mod retouch_save_tests {
    use super::{Options, save_retouched};
    use image::{ImageBuffer, Rgb};

    #[test]
    fn the_engine_tiff_saves_as_each_format() {
        let dir = std::env::temp_dir().join(format!("negs-retouch-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.tif");
        let rgb: ImageBuffer<Rgb<u16>, Vec<u16>> = ImageBuffer::from_fn(32, 24, |x, y| {
            Rgb([x as u16 * 1000, y as u16 * 1000, 30000])
        });
        spektrafilm_io::save::save_rgb16_with_options(
            rgb.as_raw(), 32, 24, &source, None,
            &spektrafilm_io::save::SaveOptions { bit_depth: Some(16), ..Default::default() },
        ).unwrap();
        for (format, depth, extension) in [("jpeg", 8, "jpg"), ("png", 16, "png"), ("tiff", 16, "tif")] {
            let destination = dir.join(format!("out.{extension}"));
            let mut options = Options::default();
            options.format = format.into();
            options.bit_depth = depth;
            save_retouched(&source, &destination, &options).unwrap();
            let saved = image::open(&destination).unwrap();
            assert_eq!((saved.width(), saved.height()), (32, 24), "{format} keeps the size");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod safety_tests {
    use super::{Item, Journal, Options, OwnedTemp, Status, batch_collision, destination_collides};
    use crate::state::EditState;
    use std::path::Path;

    fn item(photo: &Path, name: &str) -> Item {
        Item {
            photo: photo.to_path_buf(),
            variant: None,
            title: name.into(),
            state: EditState::default(),
            needs_match: false,
            stores_match: false,
            rating: None,
            file_name: name.into(),
            size: None,
            look: None,
            options: None,
            status: Status::Waiting,
            reason: None,
            written: None,
            seconds: None,
        }
    }

    #[test]
    fn every_source_is_protected_from_every_destination() {
        let dir = std::env::temp_dir().join(format!("negs-batch-collision-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("A.jpg");
        let b = dir.join("B.jpg");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let sources = vec![a.clone(), b.clone()];
        assert!(destination_collides(&b, &sources));
        assert!(!destination_collides(&dir.join("C.jpg"), &sources));
        let mut options = Options::default();
        options.existing = super::Existing::Replace;
        let journal = Journal::new(dir.clone(), options, vec![item(&a, "B.jpg"), item(&b, "B.jpg")]);
        let reason = batch_collision(&journal).expect("the planned B.jpg would replace the original B.jpg");
        assert!(reason.contains("B.jpg"), "{reason}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_publish_keeps_the_old_destination() {
        let dir = std::env::temp_dir().join(format!("negs-batch-publish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let destination = dir.join("out.jpg");
        std::fs::write(&destination, b"old").unwrap();
        let temp = OwnedTemp::reserve_beside(&destination, "export", "jpg").unwrap();
        std::fs::remove_file(temp.path()).unwrap();
        assert!(temp.publish(&destination).is_err(), "a missing temp cannot publish");
        assert_eq!(std::fs::read(&destination).unwrap(), b"old", "the old file stays");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
