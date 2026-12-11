//! Save Preview, Export and Batch Export: one card in the window. It holds
//! the folder and the name as well, so no second window or dialog opens. The
//! same card shows a running or finished export: its list, each
//! photograph's seconds and the total. Choices and their words are pure
//! (`Choices`); the card is drawn in the darkroom's ink.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px};
use negs_app::batch::{self, Existing, Naming};
use negs_app::engine::ExportEngine;
use negs_app::inspector_view::output::{COLOR_SPACES, OutputFormat, PROPHOTO, QUALITY_RANGE};
use negs_app::model::{Edge, ExportSize, Model, PIXEL_RANGE, SaveSettings};
use negs_app::session::Preferences;

use crate::NegsApp;
use crate::alert::{Alert, Button};
use crate::export_preflight;
use crate::widgets::controls::render_outlined_button;
use crate::widgets::text_input::{InlineTextState, TextInputOutcome, TextInputStyle, render_text_input};

/// What the card is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// The preview as shown, no re-render.
    Preview,
    /// The open photograph at full resolution.
    Export,
    /// The grid's selection, each with its own edits, into a folder. `first`
    /// is the first photograph's `{name}` and `{film}`, for the example.
    Batch { targets: Vec<negs_library::Item>, first: (String, String) },
    /// A batch that runs or has ended: the card's list and times.
    Progress,
}

impl Job {
    pub fn title(&self) -> String {
        match self {
            Job::Preview => "Save Preview".into(),
            Job::Export => "Export Photograph".into(),
            Job::Batch { targets, .. } if targets.len() == 1 => "Export Photograph".into(),
            Job::Batch { targets, .. } if targets.is_empty() => "Export Photographs".into(),
            Job::Batch { targets, .. } => format!("Export {} Photographs", targets.len()),
            Job::Progress => "Export Progress".into(),
        }
    }
    /// The card's button: it writes into the card's folder.
    pub fn button(&self) -> &'static str {
        match self {
            Job::Preview => "Save",
            Job::Export => "Export",
            Job::Batch { targets, .. } if targets.len() == 1 => "Export",
            Job::Batch { .. } => "Export All",
            Job::Progress => "Close",
        }
    }
    fn exports(&self) -> bool {
        !matches!(self, Job::Preview)
    }
}

/// The card's choices, from and back to the preferences (the same keys the
/// Mac and Windows apps keep).
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    pub format: OutputFormat,
    pub engine: ExportEngine,
    pub edge: Edge,
    pub pixels: u32,
    /// The colour space picked; ProPhoto RGB at 8 bits saves as Adobe RGB.
    pub space: usize,
    pub png_depth: u32,
    pub tiff_depth: u32,
    pub quality: u32,
    pub naming: Naming,
    pub custom: String,
    pub existing: Existing,
}

impl Choices {
    pub fn from_prefs(p: &Preferences) -> Choices {
        let depth = |d: u32| if d == 16 { 16 } else { 8 };
        Choices {
            format: OutputFormat::from_key(&p.output_format),
            engine: ExportEngine::from_key(&p.export_engine),
            edge: Edge::from_key(&p.export_edge),
            pixels: p.export_edge_pixels.clamp(PIXEL_RANGE.0, PIXEL_RANGE.1),
            space: COLOR_SPACES.iter().position(|s| *s == p.color_space).unwrap_or(0),
            png_depth: depth(p.png_bit_depth),
            tiff_depth: depth(p.tiff_bit_depth),
            quality: p.jpeg_quality.clamp(QUALITY_RANGE.0, QUALITY_RANGE.1),
            naming: Naming::from_key(&p.batch_naming),
            custom: if p.batch_custom_name.is_empty() { "{name}_{film}".into() } else { p.batch_custom_name.clone() },
            existing: Existing::from_key(&p.batch_existing),
        }
    }

    /// Remembers the choices; the engine only when the job exported, the
    /// naming only for a batch, as the Windows dialogs do.
    pub fn store(&self, p: &mut Preferences, job: &Job, folder: Option<PathBuf>) {
        p.output_format = self.format.key().into();
        p.color_space = COLOR_SPACES[self.space.min(COLOR_SPACES.len() - 1)].into();
        p.png_bit_depth = self.png_depth;
        p.tiff_bit_depth = self.tiff_depth;
        p.jpeg_quality = self.quality;
        p.export_edge = self.edge.key().into();
        p.export_edge_pixels = self.pixels;
        if folder.is_some() {
            p.last_save_folder = folder;
        }
        if job.exports() {
            p.export_engine = self.engine.key().into();
        }
        if matches!(job, Job::Batch { .. }) {
            p.batch_naming = self.naming.key().into();
            p.batch_custom_name = self.custom.clone();
            p.batch_existing = self.existing.key().into();
        }
    }

    /// Bits per channel: JPEG's are 8, PNG and TIFF remember their own.
    pub fn depth(&self) -> u32 {
        match self.format {
            OutputFormat::Jpeg => 8,
            OutputFormat::Png => self.png_depth,
            OutputFormat::Tiff => self.tiff_depth,
        }
    }

    pub fn set_depth(&mut self, depth: u32) {
        let depth = if depth == 16 { 16 } else { 8 };
        match self.format {
            OutputFormat::Png => self.png_depth = depth,
            OutputFormat::Tiff => self.tiff_depth = depth,
            OutputFormat::Jpeg => {}
        }
    }

    /// Whether `space` can be chosen now: ProPhoto RGB needs 16 bits.
    pub fn space_enabled(&self, space: usize) -> bool {
        space != PROPHOTO || self.depth() == 16
    }

    pub fn settings(&self) -> SaveSettings {
        let bit_depth = self.depth();
        SaveSettings { bit_depth, color_space: SaveSettings::effective_space(self.space, bit_depth), jpeg_quality: self.quality }
    }

    pub fn size(&self) -> ExportSize {
        ExportSize { edge: self.edge, pixels: self.pixels.clamp(PIXEL_RANGE.0, PIXEL_RANGE.1) }
    }

    /// The words under the choices: what the engine does, what the save
    /// adds (`extras`, from `Model::save_extras`), then the size and colour.
    pub fn message(&self, job: &Job, extras: &str, preview_space: &str) -> String {
        if let Job::Batch { targets, .. } = job {
            return batch::message(targets.len(), self.engine, self.size(), self.settings(), preview_space);
        }
        let lead = Model::save_lead(job.exports().then_some(self.engine));
        let size = self.size().summary().map(|s| format!(" {s}.")).unwrap_or_default();
        let space = self.settings().summary(job.exports(), preview_space).map(|s| format!(" {s}.")).unwrap_or_default();
        format!("{lead}{extras}{size}{space}")
    }

    /// "For example: DSC_0412_kodak_portra_400.jpg".
    pub fn example(&self, first: &(String, String)) -> String {
        format!("For example: {}", self.batch_options(false).file_name(&first.0, &first.1))
    }

    pub fn batch_options(&self, low_memory: bool) -> batch::Options {
        let save = self.settings();
        batch::Options {
            format: self.format.key().into(),
            engine: self.engine.key().into(),
            edge: self.edge.key().into(),
            pixels: self.size().pixels,
            bit_depth: save.bit_depth,
            color_space: save.color_space,
            jpeg_quality: save.jpeg_quality,
            naming: self.naming,
            custom: self.custom.clone(),
            existing: self.existing,
            low_memory,
            lightroom: None,
        }
    }
}

/// The file the save dialog gave back and its format: a known extension
/// typed there wins (the engine encodes by extension); otherwise the
/// format's own is added.
pub fn destination(chosen: PathBuf, format: OutputFormat) -> (PathBuf, OutputFormat) {
    let typed = chosen.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    let known = match typed.as_deref() {
        Some("png") => Some(OutputFormat::Png),
        Some("jpg" | "jpeg") => Some(OutputFormat::Jpeg),
        Some("tif" | "tiff") => Some(OutputFormat::Tiff),
        _ => None,
    };
    match known {
        Some(format) => (chosen, format),
        None => {
            let mut name = chosen.into_os_string();
            name.push(".");
            name.push(format.extension());
            (PathBuf::from(name), format)
        }
    }
}

/// The open card. It closes as the export starts: the status line carries
/// progress, so the window stays usable.
pub struct ExportCard {
    pub job: Job,
    pub choices: Choices,
    /// The export queue: photographs to write, before the run starts.
    queue: Vec<negs_library::Item>,
    /// Where it writes, typed in the card: no save or folder dialog opens.
    folder: InlineTextState,
    /// A single export's file name, before the format's extension.
    name: InlineTextState,
    extras: String,
    preview_space: String,
    pixels: InlineTextState,
    quality: InlineTextState,
    custom: InlineTextState,
}

/// Opens the card for Save Preview (`export` false) or File › Export: the
/// grid's selection exports as a batch.
pub fn open(app: &mut NegsApp, export: bool, cx: &mut Context<NegsApp>) {
    if app.export_card.is_some() {
        return;
    }
    // A batch under way, or ended: the same card, with its list.
    if app.model.batch.is_some() {
        open_progress(app, cx);
        return;
    }
    let refusal = if !export {
        app.model.save_refusal()
    } else if app.model.exports_single() {
        app.model.export_refusal()
    } else if app.model.export_targets().is_empty() {
        Some("Select photographs in the Library to export.")
    } else {
        app.model.batch_refusal()
    };
    if let Some(reason) = refusal {
        app.model.refuse(reason);
        cx.notify();
        return;
    }
    let model = &app.model;
    let queue = if export { model.export_targets() } else { Vec::new() };
    let job = if export { job_for(model, &queue) } else { Job::Preview };
    let choices = Choices::from_prefs(&model.prefs);
    let extras = if matches!(job, Job::Batch { .. }) { String::new() } else { model.save_extras() };
    let folder = default_folder(model);
    let name = model.default_name(choices.format);
    app.export_card = Some(ExportCard {
        queue,
        pixels: InlineTextState::new(cx.focus_handle(), choices.pixels.to_string()),
        quality: InlineTextState::new(cx.focus_handle(), choices.quality.to_string()),
        custom: InlineTextState::new(cx.focus_handle(), choices.custom.clone()),
        folder: InlineTextState::new(cx.focus_handle(), folder.display().to_string()),
        name: InlineTextState::new(cx.focus_handle(), name),
        preview_space: model.preview_space().to_string(),
        extras,
        job,
        choices,
    });
    cx.notify();
}

/// Opens the card with `targets` queued: the photographs right-clicked.
pub fn open_targets(app: &mut NegsApp, targets: Vec<negs_library::Item>, cx: &mut Context<NegsApp>) {
    open(app, true, cx);
    if targets.is_empty() {
        return;
    }
    if let Some(card) = app.export_card.as_mut()
        && !matches!(card.job, Job::Preview | Job::Progress)
    {
        card.queue = targets;
    }
    retarget(app);
    cx.notify();
}

/// The folder the card starts with: the last one, else the photograph's, else
/// Pictures.
fn default_folder(model: &Model) -> PathBuf {
    model.prefs.save_folder().map(Path::to_path_buf).or_else(|| model.source.as_deref().and_then(Path::parent).map(Path::to_path_buf)).unwrap_or_else(negs_app::platform::pictures_dir)
}

/// The card for a batch that runs or ended: the same card, its list and times.
fn open_progress(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let choices = Choices::from_prefs(&app.model.prefs);
    app.export_card = Some(ExportCard {
        job: Job::Progress,
        queue: Vec::new(),
        pixels: InlineTextState::new(cx.focus_handle(), choices.pixels.to_string()),
        quality: InlineTextState::new(cx.focus_handle(), choices.quality.to_string()),
        custom: InlineTextState::new(cx.focus_handle(), choices.custom.clone()),
        folder: InlineTextState::new(cx.focus_handle(), String::new()),
        name: InlineTextState::new(cx.focus_handle(), String::new()),
        preview_space: String::new(),
        extras: String::new(),
        choices,
    });
    cx.notify();
}

/// The job a queue makes: one open photograph exports alone; anything else
/// is the batch the queue's `Run` and `Journal` already export.
fn job_for(model: &Model, queue: &[negs_library::Item]) -> Job {
    if queue.len() == 1 && model.library_item().as_ref() == Some(&queue[0]) {
        return Job::Export;
    }
    let first = queue.first().and_then(|_| model.batch_items(&queue[..1], &batch::Options::default()).into_iter().next());
    let first = first.map(|i| (batch::batch_name(&i.photo, &i.title), i.state.film)).unwrap_or_default();
    Job::Batch { targets: queue.to_vec(), first }
}

/// Takes the job and queue out, changes them, and puts them back: the model
/// is read while the card is away.
fn retarget(app: &mut NegsApp) {
    let Some(mut card) = app.export_card.take() else { return };
    if !matches!(card.job, Job::Preview | Job::Progress) {
        card.job = job_for(&app.model, &card.queue);
    }
    app.export_card = Some(card);
}

/// Adds the selection's photographs the queue does not hold yet.
fn add_selection(app: &mut NegsApp) {
    let targets = app.model.export_targets();
    let Some(card) = app.export_card.as_mut() else { return };
    for target in targets {
        if !card.queue.contains(&target) {
            card.queue.push(target);
        }
    }
    retarget(app);
}

fn remove_from_queue(app: &mut NegsApp, index: usize) {
    let Some(card) = app.export_card.as_mut() else { return };
    if index < card.queue.len() {
        card.queue.remove(index);
    }
    retarget(app);
}

/// Esc closes, Return goes on (fields take their own keys first).
pub fn key(app: &mut NegsApp, key: &str, window: &mut Window, cx: &mut Context<NegsApp>) -> bool {
    let Some(card) = app.export_card.as_ref() else { return false };
    if card.job == Job::Progress {
        // The list has nothing to type: Esc closes, the buttons act.
        if key == "escape" {
            close(app, cx);
            return true;
        }
        return false;
    }
    match key {
        "escape" => close(app, cx),
        "enter" => confirm(app, window, cx),
        _ => {}
    }
    true
}

pub fn close(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    app.export_card = None;
    cx.notify();
}

/// Reads what's typed in the fields into the choices.
fn take_fields(card: &mut ExportCard) {
    let digits = |t: &str| t.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok();
    if let Some(p) = digits(card.pixels.text()) {
        card.choices.pixels = p.clamp(PIXEL_RANGE.0, PIXEL_RANGE.1);
    }
    if let Some(q) = digits(card.quality.text()) {
        card.choices.quality = q.clamp(QUALITY_RANGE.0, QUALITY_RANGE.1);
    }
    let custom = card.custom.text().trim();
    if !custom.is_empty() {
        card.choices.custom = custom.to_string();
    }
}

/// The card's button: it writes into the card's folder, with the card's
/// name for a single export, then the model saves or exports.
pub fn confirm(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let (job, mut choices, folder, name, queue) = {
        let Some(card) = app.export_card.as_mut() else { return };
        if card.job == Job::Progress {
            return;
        }
        take_fields(card);
        (card.job.clone(), card.choices.clone(), PathBuf::from(card.folder.text().trim()), card.name.text().trim().to_string(), card.queue.clone())
    };
    window.focus(&app.focus_handle.clone(), cx);
    if folder.as_os_str().is_empty() {
        app.model.refuse("Type the folder to write into.");
        cx.notify();
        return;
    }
    if job.exports() && queue.is_empty() {
        app.model.refuse("Add photographs to the queue first.");
        cx.notify();
        return;
    }
    if matches!(job, Job::Batch { .. }) {
        let options = choices.batch_options(app.model.prefs.low_memory_export);
        let items = app.model.batch_items(&queue, &options);
        let problems = export_preflight::problems(&items);
        if problems.is_empty() {
            start_batch(app, &job, &choices, folder, queue, options, cx);
            return;
        }
        let flagged: HashSet<(PathBuf, Option<String>)> =
            problems.iter().map(|problem| (problem.photo.clone(), problem.variant.clone())).collect();
        let skippable = queue.iter().any(|item| !flagged.contains(&(item.photo.clone(), item.variant.clone())));
        let mut detail = if skippable {
            String::from("Fix these or skip them for this export.\n\n")
        } else {
            String::from("Fix these, then export again.\n\n")
        };
        let lines: Vec<String> = problems
            .iter()
            .take(8)
            .map(|problem| format!("{}: {}", problem.title, problem.reason))
            .collect();
        detail.push_str(&lines.join("\n"));
        if problems.len() > 8 {
            detail.push_str(&format!("\n…and {} more; Skip leaves these out too.", problems.len() - 8));
        }
        let heading = if !skippable {
            if queue.len() == 1 { "This photograph can’t export as saved".to_string() } else { "These photographs can’t export as saved".to_string() }
        } else {
            format!("{} of {} photographs can’t export as saved", flagged.len(), queue.len())
        };
        let alert = if skippable {
            Alert::new(heading.clone(), Some(&detail), vec![Button::new("Skip These and Export"), Button::cancel("Cancel and Fix")])
        } else {
            Alert::new(heading, Some(&detail), vec![Button::cancel("Close and Fix")])
        };
        let answer = app.ask(alert, cx);
        if skippable {
            cx.spawn(async move |this, cx| {
                if !answer.recv().await.is_ok_and(|answer| answer.button == 0) {
                    return;
                }
                let _ = this.update(cx, |app, cx| {
                    let kept: Vec<_> = queue
                        .into_iter()
                        .filter(|item| !flagged.contains(&(item.photo.clone(), item.variant.clone())))
                        .collect();
                    if !kept.is_empty() {
                        start_batch(app, &job, &choices, folder, kept, options, cx);
                    }
                });
            })
            .detach();
        } else {
            cx.spawn(async move |_this, _cx| {
                let _ = answer.recv().await;
            })
            .detach();
        }
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&folder) {
        app.model.refuse(&format!("Cannot use that folder: {error}"));
        app.after_model_update(cx);
        cx.notify();
        return;
    }
    choices.store(&mut app.model.prefs, &job, Some(folder.clone()));
    app.model.prefs.save();
    app.export_card = None;
    match job {
        Job::Batch { .. } => {}
        Job::Preview | Job::Export => {
            let typed = if name.is_empty() { app.model.default_name(choices.format) } else { name };
            // The picked format owns the extension: a typed one never wins here.
            let typed = Path::new(&typed).with_extension(choices.format.extension());
            let (path, format) = destination(folder.join(typed), choices.format);
            let path = match free_name(path) {
                Ok(path) => path,
                Err(reason) => {
                    app.model.refuse(&reason);
                    app.after_model_update(cx);
                    cx.notify();
                    return;
                }
            };
            choices.format = format;
            if job == Job::Export {
                if let Some(reason) = app.model.export_refusal() {
                    app.model.refuse(reason);
                } else {
                    app.model.export(path, choices.engine, choices.size(), choices.settings());
                }
            } else if let Some(reason) = app.model.save_refusal() {
                app.model.refuse(reason);
            } else {
                app.model.save_preview(path, choices.size(), choices.settings());
            }
        }
        Job::Progress => {}
    }
    app.after_model_update(cx);
    cx.notify();
}

/// Starts a checked batch: makes the folder, stores the choices and hands
/// the queue to the model. The card closes only here, after any choice.
fn start_batch(
    app: &mut NegsApp,
    job: &Job,
    choices: &Choices,
    folder: PathBuf,
    queue: Vec<negs_library::Item>,
    options: batch::Options,
    cx: &mut Context<NegsApp>,
) {
    if let Err(error) = std::fs::create_dir_all(&folder) {
        app.model.refuse(&format!("Cannot use that folder: {error}"));
        app.after_model_update(cx);
        cx.notify();
        return;
    }
    choices.store(&mut app.model.prefs, job, Some(folder.clone()));
    app.model.prefs.save();
    app.export_card = None;
    app.model.export_batch(queue, folder, options, None);
    app.after_model_update(cx);
    cx.notify();
}

/// A path no file has: `name_2.ext`, `name_3.ext`, …… The save dialog asked
/// before; the card must not write over a file unasked, so a search with
/// nothing free is an error, never the taken name.
fn free_name(path: PathBuf) -> Result<PathBuf, String> {
    if !path.exists() {
        return Ok(path);
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    for n in 2..10_000 {
        let name = match &ext {
            Some(ext) => format!("{stem}_{n}.{ext}"),
            None => format!("{stem}_{n}"),
        };
        let candidate = path.with_file_name(name);
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(format!("There is no free name beside {}.", path.display()))
}

#[cfg(test)]
mod free_name_tests {
    use super::free_name;

    #[test]
    fn a_taken_name_never_comes_back() {
        // Unique per test: both tests ran on `negs-free-name-{pid}` and raced.
        let dir = std::env::temp_dir().join(format!("negs-free-name-taken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("shot.jpg");
        std::fs::write(&base, b"x").unwrap();
        std::fs::write(dir.join("shot_2.jpg"), b"x").unwrap();
        let got = free_name(base.clone()).unwrap();
        assert_eq!(got.file_name().unwrap(), "shot_3.jpg");
        assert_ne!(got, base);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_free_name_is_kept() {
        let dir = std::env::temp_dir().join(format!("negs-free-name-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("shot.jpg");
        assert_eq!(free_name(base.clone()).unwrap(), base);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

pub fn lut_name(state: &negs_app::state::EditState) -> String {
    let scanned = negs_app::json::boolean(&state.params["io"]["scan_film"]);
    format!("{}_{}.cube", state.film, if scanned { "direct_scan" } else { state.paper.as_str() })
}

pub fn export_lut(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if let Some(reason) = app.model.lut_refusal() {
        app.model.refuse(reason);
        cx.notify();
        return;
    }
    let folder = app.model.prefs.save_folder().map(Path::to_path_buf).unwrap_or_else(negs_app::platform::pictures_dir);
    let name = lut_name(&app.model.state);
    let receiver = cx.prompt_for_new_path(&folder, Some(&name));
    cx.spawn(async move |this, cx| {
        let chosen = match receiver.await {
            Ok(Ok(Some(chosen))) => chosen,
            Ok(Ok(None)) => return,
            _ => {
                let _ = this.update(cx, |app, cx| {
                    app.model.refuse("The save dialog failed. Try again.");
                    app.after_model_update(cx);
                    cx.notify();
                });
                return;
            }
        };
        let _ = this.update(cx, |app, cx| {
            let path = if chosen.extension().is_some_and(|e| e.eq_ignore_ascii_case("cube")) { chosen } else { chosen.with_extension("cube") };
            app.model.prefs.last_save_folder = path.parent().map(Path::to_path_buf);
            app.model.prefs.save();
            app.model.export_lut(path);
            app.after_model_update(cx);
            cx.notify();
        });
    })
    .detach();
}

fn field_key(app: &mut NegsApp, event: &KeyDownEvent, which: u8, window: &mut Window, cx: &mut Context<NegsApp>) {
    let Some(card) = app.export_card.as_mut() else { return };
    let field = match which {
        0 => &mut card.pixels,
        1 => &mut card.quality,
        3 => &mut card.folder,
        4 => &mut card.name,
        _ => &mut card.custom,
    };
    let outcome = field.handle_key_event(event, cx);
    match outcome {
        TextInputOutcome::Commit(_) => {
            take_fields(card);
            card.pixels.sync_external(card.choices.pixels.to_string());
            card.quality.sync_external(card.choices.quality.to_string());
            window.focus(&app.focus_handle.clone(), cx);
        }
        TextInputOutcome::Changed => take_fields(card),
        TextInputOutcome::Cancel => {
            card.pixels.sync_external(card.choices.pixels.to_string());
            card.quality.sync_external(card.choices.quality.to_string());
            card.custom.sync_external(card.choices.custom.clone());
            window.focus(&app.focus_handle.clone(), cx);
        }
        _ => {}
    }
    cx.stop_propagation();
    cx.notify();
}

/// The queue: each photograph, the seconds it last took, a way to take it
/// out, and the running total of the times known.
fn queue_section(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else {
        return div().into_any_element();
    };
    let (paper, label, dim) = (theme.paper, theme.label, theme.dim);
    let count = card.queue.len();
    let mut rows = div().id("export-queue-list").flex().flex_col().gap(px(2.0)).max_h(px(168.0)).overflow_y_scroll();
    let mut total = 0.0;
    let mut known = 0;
    for (i, target) in card.queue.iter().enumerate() {
        let name = negs_app::model::file_name(&target.photo);
        let seconds = app.model.batch_time(&target.photo);
        if let Some(seconds) = seconds {
            total += seconds;
            known += 1;
        }
        let time = seconds.map(crate::batch_view::duration).unwrap_or_else(|| "—".to_string());
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .py(px(2.0))
                .child(div().min_w_0().text_size(px(12.5)).text_color(label).map(crate::theme_gpui::one_line).child(name))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(div().text_size(px(11.5)).text_color(dim).child(time))
                        .child(
                            div()
                                .id(SharedString::from(format!("export-queue-remove-{i}")))
                                .cursor_pointer()
                                .px(px(4.0))
                                .rounded(px(3.0))
                                .text_size(px(12.5))
                                .text_color(dim)
                                .hover(move |s| s.text_color(paper))
                                .child("×")
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    remove_from_queue(this, i);
                                    cx.notify();
                                })),
                        ),
                ),
        );
    }
    let total = if known == 0 { "—".to_string() } else { crate::batch_view::duration(total) };
    let photographs = if count == 1 { "1 photograph".to_string() } else { format!("{count} photographs") };
    let add = render_outlined_button("export-queue-add", "Add Selection", true, Some("Adds the selected photographs to the queue.".into()), theme, cx, |this: &mut NegsApp, _w, cx| {
        add_selection(this);
        cx.notify();
    });
    div()
        .flex()
        .items_start()
        .gap(px(12.0))
        .py(px(5.0))
        .child(div().w(px(96.0)).flex_shrink_0().pt(px(3.0)).font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(12.0)).text_color(label).child("Queue"))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(div().text_size(px(12.0)).text_color(dim).child(photographs))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(div().text_size(px(11.5)).text_color(dim).child("Total"))
                                .child(div().text_size(px(12.5)).text_color(paper).child(total)),
                        ),
                )
                .child(rows)
                .child(div().flex().items_center().gap(px(10.0)).child(add)),
        )
        .into_any_element()
}

/// The card over a dimmed window.
pub fn render(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let theme = app.theme.clone();
    let card = app.export_card.as_ref()?;
    if card.job == Job::Progress {
        return Some(progress(app, &theme, cx));
    }
    let choices = card.choices.clone();
    let job = card.job.clone();
    let message = choices.message(&job, &card.extras, &card.preview_space);
    let (word_font, word_size) = theme.serif_spec(14.5, 400.0, false);
    let (italic_font, italic_size) = theme.serif_spec(13.5, 400.0, true);

    // A row: its label, then words to choose from (the chosen one in paper,
    // underlined), each `(title, chosen, enabled, on_click)`.
    type Pick = Box<dyn Fn(&mut Choices)>;
    let row = |id: &'static str, label: &'static str, words: Vec<(String, bool, bool, Pick)>, extra: Option<AnyElement>, cx: &mut Context<NegsApp>| {
        let mut line = div().flex().flex_wrap().items_center().gap_x(px(14.0)).gap_y(px(4.0)).flex_1().min_w_0();
        for (i, (title, chosen, enabled, pick)) in words.into_iter().enumerate() {
            let pick = std::rc::Rc::new(pick);
            line = line.child(
                div()
                    .id((id, i))
                    .flex()
                    .flex_col()
                    .when(enabled, |d| d.cursor_pointer())
                    .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
                    .when(enabled, |d| {
                        let pick = pick.clone();
                        d.on_click(cx.listener(move |this, _, _w, cx| {
                            if let Some(card) = this.export_card.as_mut() {
                                take_fields(card);
                                pick(&mut card.choices);
                            }
                            cx.notify();
                        }))
                    })
                    .relative()
                    .pb(px(2.0))
                    // Under the word, so Light Table's highlighter doesn't cover it.
                    .when(chosen, |d| d.child(crate::crop_view::pencil_underline(&theme, 5.0, 1.0)))
                    .child(div().font(word_font.clone()).text_size(px(word_size)).text_color(if chosen { theme.paper } else { theme.dim }).hover(|s| s.text_color(theme.label)).child(title)),
            );
        }
        if let Some(extra) = extra {
            line = line.child(extra);
        }
        div()
            .flex()
            .items_start()
            .gap(px(12.0))
            .py(px(5.0))
            .child(div().w(px(96.0)).flex_shrink_0().pt(px(3.0)).font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(12.0)).text_color(theme.label).child(label))
            .child(line)
            .into_any_element()
    };

    let mut body = div().flex().flex_col().w_full();
    let formats = OutputFormat::ALL
        .into_iter()
        .map(|f| {
            let pick: Pick = Box::new(move |c: &mut Choices| c.format = f);
            (f.title().to_string(), f == choices.format, true, pick)
        })
        .collect();
    body = body.child(row("export-format", "Format", formats, None, cx));
    if job.exports() {
        let engines = [ExportEngine::Fast, ExportEngine::Reference]
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.engine = e);
                (e.title().to_string(), e == choices.engine, true, pick)
            })
            .collect();
        body = body.child(row("export-engine", "Engine", engines, None, cx));
    }
    let style = TextInputStyle { width: 64.0, height: 22.0, font_size: 12.5, align_right: true, ..Default::default() };
    let card = app.export_card.as_ref()?;
    let pixels = if choices.edge != Edge::Full { Some({
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(render_text_input("export-pixels", &card.pixels, style.clone(), &theme, window, cx, |this, e: &KeyDownEvent, w, cx| field_key(this, e, 0, w, cx), |this, w, cx| {
                if let Some(c) = &this.export_card {
                    c.pixels.focus_handle.focus(w, cx)
                }
            }))
            .child(div().text_size(px(12.0)).text_color(theme.dim).child("px"))
            .into_any_element()
    }) } else { None };
    let edges = Edge::ALL
        .into_iter()
        .map(|e| {
            let pick: Pick = Box::new(move |c: &mut Choices| c.edge = e);
            (e.title().to_string(), e == choices.edge, true, pick)
        })
        .collect();
    body = body.child(row("export-size", "Size", edges, pixels, cx));
    let jpeg = choices.format == OutputFormat::Jpeg;
    let depths = [8, 16]
        .into_iter()
        .map(|d| {
            let pick: Pick = Box::new(move |c: &mut Choices| {
                c.set_depth(d);
                if !c.space_enabled(c.space) {
                    c.space = negs_app::inspector_view::output::PROPHOTO_FALLBACK;
                }
            });
            (format!("{d}-bit"), choices.depth() == d, !jpeg, pick)
        })
        .collect();
    body = body.child(row("export-depth", "Bit depth", depths, None, cx));
    let effective = choices.settings().color_space;
    let spaces = (0..COLOR_SPACES.len())
        .map(|i| {
            let pick: Pick = Box::new(move |c: &mut Choices| c.space = i);
            let title = if i == PROPHOTO { "ProPhoto RGB (16-bit)".to_string() } else { COLOR_SPACES[i].to_string() };
            (title, i == effective, choices.space_enabled(i), pick)
        })
        .collect();
    body = body.child(row("export-space", "Colour space", spaces, None, cx));
    if jpeg {
        let card = app.export_card.as_ref()?;
        let field = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(render_text_input("export-quality", &card.quality, style.clone(), &theme, window, cx, |this, e: &KeyDownEvent, w, cx| field_key(this, e, 1, w, cx), |this, w, cx| {
                if let Some(c) = &this.export_card {
                    c.quality.focus_handle.focus(w, cx)
                }
            }))
            .child(div().text_size(px(12.0)).text_color(theme.dim).child(format!("({}–{})", QUALITY_RANGE.0, QUALITY_RANGE.1)))
            .into_any_element();
        body = body.child(row("export-quality-row", "JPEG quality", vec![], Some(field), cx));
    }
    if let Job::Batch { first, .. } = &job {
        let card = app.export_card.as_ref()?;
        let custom = if choices.naming == Naming::Custom { Some({
            render_text_input("export-custom", &card.custom, TextInputStyle { width: 150.0, height: 22.0, font_size: 12.5, ..Default::default() }, &theme, window, cx, |this, e: &KeyDownEvent, w, cx| field_key(this, e, 2, w, cx), |this, w, cx| {
                if let Some(c) = &this.export_card {
                    c.custom.focus_handle.focus(w, cx)
                }
            })
            .into_any_element()
        }) } else { None };
        let namings = Naming::ALL
            .into_iter()
            .map(|n| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.naming = n);
                (n.title().to_string(), n == choices.naming, true, pick)
            })
            .collect();
        body = body.child(row("export-naming", "File name", namings, custom, cx));
        body = body.child(div().pl(px(108.0)).pb(px(4.0)).font(italic_font.clone()).text_size(px(italic_size)).text_color(theme.dim).child(choices.example(first)));
        let existing = Existing::ALL
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.existing = e);
                (e.title().to_string(), e == choices.existing, true, pick)
            })
            .collect();
        body = body.child(row("export-existing", "If a file exists", existing, None, cx));
    }

    if job.exports() {
        body = body.child(queue_section(app, &theme, cx));
    }

    // Where it writes: typed here, so no second window opens.
    let card = app.export_card.as_ref()?;
    let folder_style = TextInputStyle { width: 320.0, height: 22.0, font_size: 12.5, ..Default::default() };
    let folder = render_text_input("export-folder", &card.folder, folder_style.clone(), &theme, window, cx, |this, e: &KeyDownEvent, w, cx| field_key(this, e, 3, w, cx), |this, w, cx| {
        if let Some(c) = &this.export_card {
            c.folder.focus_handle.focus(w, cx)
        }
    })
    .into_any_element();
    body = body.child(row("export-folder-row", "Folder", vec![], Some(folder), cx));
    if !matches!(job, Job::Batch { .. }) {
        let card = app.export_card.as_ref()?;
        let name = render_text_input("export-name", &card.name, folder_style, &theme, window, cx, |this, e: &KeyDownEvent, w, cx| field_key(this, e, 4, w, cx), |this, w, cx| {
            if let Some(c) = &this.export_card {
                c.name.focus_handle.focus(w, cx)
            }
        })
        .into_any_element();
        body = body.child(row("export-name-row", "Save as", vec![], Some(name), cx));
    }

    // The alert sheet's dress (`AlertSheet`): r 10, padding 22/26/20/26,
    // the title in serif 20 600, outlined capsules at the right; the
    // default one in 650 with a `dim` border and ↩.
    let (title_font, title_size) = theme.serif_spec(20.0, 600.0, false);
    let (go_font, go_size) = theme.serif_spec(13.5, 650.0, false);
    let (hover_bg, press_bg) = (theme.paper.opacity(0.04), theme.paper.opacity(0.09));
    let go = div()
        .id("export-go")
        .h(px(23.0))
        .min_w(px(52.0))
        .px(px(12.0))
        .pt(px(1.5))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .border_1()
        .border_color(theme.dim)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(press_bg))
        .whitespace_nowrap()
        .child(div().font(go_font).text_size(px(go_size)).text_color(theme.paper).child(job.button()))
        .child(div().font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(10.5)).text_color(theme.dim).child("↩"))
        .on_click(cx.listener(|this, _, w, cx| confirm(this, w, cx)));
    let card_el = div()
        .id("export-card")
        .w(px(520.0))
        .max_w_full()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(10.0))
        .shadow_lg()
        .pl(px(26.0))
        .pr(px(26.0))
        .pt(px(22.0))
        .pb(px(20.0))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().font(title_font).text_size(px(title_size)).text_color(theme.paper).pb(px(12.0)).child(job.title()))
        .child(body)
        .child(div().w_full().min_w_0().pt(px(12.0)).font(italic_font).text_size(px(italic_size)).text_color(theme.label).child(message))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(10.0))
                .pt(px(20.0))
                .child(render_outlined_button("export-cancel", "Cancel", true, None, &theme, cx, |this: &mut NegsApp, _w, cx| close(this, cx)))
                .child(go),
        );
    // The theme's dimming under the title band, as under an alert.
    let (dim_hex, dim_alpha) = theme.tokens.dimming();
    Some(
        div()
            .id("export-scrim")
            .absolute()
            .top(px(crate::titlebar::TITLEBAR_HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(crate::theme_gpui::hex_alpha(dim_hex, dim_alpha))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _w, cx| close(this, cx)))
            .child(card_el)
            .into_any_element(),
    )
}

/// The card for a batch under way or ended: the list, each photograph's
/// seconds, the total, and what can be done from here.
fn progress(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(run) = app.model.batch.as_ref() else {
        return div().into_any_element();
    };
    let (paper, label, dim, accent, track) = (theme.paper, theme.label, theme.dim, theme.accent, theme.track);
    let (title_font, title_size) = theme.serif_spec(20.0, 600.0, false);
    let (line_font, line_size) = theme.serif_spec(13.5, 400.0, true);
    let (done, failed) = run.rule_parts();
    // `BatchRule`: a track line, 2 of accent for what's exported, 1 of dim
    // for what failed or was skipped; square ends.
    let rule = div()
        .relative()
        .w_full()
        .h(px(2.0))
        .mt(px(12.0))
        .child(div().absolute().left_0().right_0().top(px(0.5)).h(px(1.0)).bg(track))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .child(div().h(px(2.0)).bg(accent).w(gpui::relative(done as f32)))
                .child(div().h(px(1.0)).bg(dim).w(gpui::relative(failed as f32))),
        );
    let mut card = div()
        .id("export-progress")
        .w(px(470.0))
        .max_w_full()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(10.0))
        .shadow_lg()
        .pl(px(26.0))
        .pr(px(26.0))
        .pt(px(22.0))
        .pb(px(20.0))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().font(title_font).text_size(px(title_size)).text_color(paper).child(run.title()))
        .child(rule)
        .child(div().pt(px(10.0)).font(line_font.clone()).text_size(px(line_size)).text_color(label).child(run.progress_words()));
    let mut list = div().flex().flex_col().gap(px(4.0)).pt(px(12.0));
    for item in &run.journal.items {
        let (text, colour) = match item.status {
            negs_app::batch::Status::Done => (item.seconds.map(crate::batch_view::duration).unwrap_or_default(), label),
            negs_app::batch::Status::Failed => ("failed".to_string(), dim),
            negs_app::batch::Status::Skipped => ("skipped".to_string(), dim),
            negs_app::batch::Status::Waiting => (String::new(), dim),
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(div().min_w_0().text_size(px(12.5)).text_color(label).map(crate::theme_gpui::one_line).child(item.title.clone()))
                .child(div().flex_shrink_0().text_size(px(12.0)).text_color(colour).child(text)),
        );
    }
    card = card.child(list).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(12.0))
            .child(div().text_size(px(12.0)).text_color(dim).child(if run.running { "Total so far" } else { "Total" }))
            .child(div().text_size(px(12.5)).text_color(paper).child(crate::batch_view::duration(if run.running { run.seconds() } else { run.done_seconds() }))),
    );
    if let Some(first) = run.failures().first().and_then(|i| i.reason.clone()) {
        card = card.child(div().pt(px(10.0)).font(line_font).text_size(px(line_size)).text_color(dim).overflow_hidden().text_ellipsis().line_clamp(2).child(first));
    }
    let mut buttons = div().flex().items_center().justify_end().gap(px(10.0)).pt(px(18.0));
    if run.running {
        buttons = buttons.child(render_outlined_button("export-progress-cancel", "Cancel", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            this.model.cancel_batch();
            this.after_model_update(cx);
            cx.notify();
        }));
    } else if !run.failures().is_empty() {
        buttons = buttons.child(render_outlined_button("export-progress-retry", "Retry Failed", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            this.model.retry_batch();
            this.after_model_update(cx);
            cx.notify();
        }));
    }
    buttons = buttons
        .child(render_outlined_button("export-progress-show", if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Files" }, true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            let (folder, written) = this.model.batch_written();
            match written.first() {
                Some(file) => cx.reveal_path(file),
                None => cx.open_with_system(&folder),
            }
            cx.notify();
        }))
        .child(render_outlined_button("export-progress-close", "Close", true, None, theme, cx, |this: &mut NegsApp, _w, cx| close(this, cx)));
    let (dim_hex, dim_alpha) = theme.tokens.dimming();
    div()
        .id("export-progress-scrim")
        .absolute()
        .top(px(crate::titlebar::TITLEBAR_HEIGHT))
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(crate::theme_gpui::hex_alpha(dim_hex, dim_alpha))
        .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _w, cx| close(this, cx)))
        .child(card.child(buttons))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs() -> Preferences {
        Preferences::default()
    }

    #[test]
    fn a_typed_name_never_overwrites_a_file() {
        let dir = std::env::temp_dir().join(format!("negs-free-name-typed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let taken = dir.join("DSC_1.jpg");
        std::fs::write(&taken, b"x").unwrap();
        let free = free_name(taken.clone()).unwrap();
        assert_eq!(free, dir.join("DSC_1_2.jpg"));
        assert!(!free.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn choices_round_trip_through_the_preferences() {
        let mut p = prefs();
        let mut c = Choices::from_prefs(&p);
        c.format = OutputFormat::Tiff;
        c.set_depth(16);
        c.space = PROPHOTO;
        c.edge = Edge::Long;
        c.pixels = 3000;
        c.engine = ExportEngine::Reference;
        c.quality = 80;
        c.store(&mut p, &Job::Export, Some(PathBuf::from("/tmp")));
        assert_eq!(p.output_format, "tiff");
        assert_eq!(p.tiff_bit_depth, 16);
        assert_eq!(p.color_space, "ProPhoto RGB");
        assert_eq!((p.export_edge.as_str(), p.export_edge_pixels), ("long", 3000));
        assert_eq!(p.export_engine, "reference");
        assert_eq!(p.last_save_folder, Some(PathBuf::from("/tmp")));
        assert_eq!(Choices::from_prefs(&p), c);
    }

    #[test]
    fn save_preview_keeps_the_engine_and_the_batch_its_naming() {
        let mut p = prefs();
        let before = p.export_engine.clone();
        let mut c = Choices::from_prefs(&p);
        c.engine = if before == "fast" { ExportEngine::Reference } else { ExportEngine::Fast };
        c.naming = Naming::Custom;
        c.store(&mut p, &Job::Preview, None);
        assert_eq!(p.export_engine, before);
        assert_ne!(p.batch_naming, "custom");
        c.store(&mut p, &Job::Batch { targets: vec![], first: Default::default() }, None);
        assert_eq!(p.batch_naming, "custom");
    }

    #[test]
    fn jpeg_is_eight_bits_and_prophoto_needs_sixteen() {
        let mut c = Choices::from_prefs(&prefs());
        c.format = OutputFormat::Png;
        c.set_depth(8);
        c.space = PROPHOTO;
        assert!(!c.space_enabled(PROPHOTO));
        assert_eq!(c.settings().color_space, negs_app::inspector_view::output::PROPHOTO_FALLBACK);
        c.set_depth(16);
        assert_eq!(c.settings(), SaveSettings { bit_depth: 16, color_space: PROPHOTO, jpeg_quality: c.quality });
        c.format = OutputFormat::Jpeg;
        assert_eq!(c.depth(), 8);
        c.format = OutputFormat::Png;
        assert_eq!(c.depth(), 16, "PNG remembers its own depth");
    }

    #[test]
    fn the_typed_extension_picks_the_format() {
        assert_eq!(destination(PathBuf::from("/a/b.JPEG"), OutputFormat::Png), (PathBuf::from("/a/b.JPEG"), OutputFormat::Jpeg));
        assert_eq!(destination(PathBuf::from("/a/b.tif"), OutputFormat::Png).1, OutputFormat::Tiff);
        assert_eq!(destination(PathBuf::from("/a/b"), OutputFormat::Tiff), (PathBuf::from("/a/b.tif"), OutputFormat::Tiff));
        assert_eq!(destination(PathBuf::from("/a/b.v2"), OutputFormat::Png), (PathBuf::from("/a/b.v2.png"), OutputFormat::Png));
    }

    #[test]
    fn messages_follow_the_choices() {
        let mut c = Choices::from_prefs(&prefs());
        c.space = 0;
        c.edge = Edge::Full;
        c.engine = ExportEngine::Fast;
        assert_eq!(c.message(&Job::Export, " Crops the photograph.", "sRGB"), "Looks the same as Reference, in a fraction of the time. Crops the photograph.");
        assert_eq!(c.message(&Job::Preview, "", "sRGB"), "Saves the preview as shown.");
        c.edge = Edge::Long;
        c.pixels = 2048;
        assert!(c.message(&Job::Export, "", "sRGB").ends_with(" Fits 2048 px on the long edge."));
        let batch = Job::Batch { targets: vec![], first: ("DSC_1".into(), "kodak_gold_200".into()) };
        assert!(c.message(&batch, "", "sRGB").starts_with("The queue is empty: add photographs first."));
        assert_eq!(batch.title(), "Export Photographs");
    }

    #[test]
    fn the_example_shows_the_naming() {
        let mut c = Choices::from_prefs(&prefs());
        c.format = OutputFormat::Jpeg;
        let first = ("DSC_1".to_string(), "kodak_gold_200".to_string());
        c.naming = Naming::NameFilm;
        assert_eq!(c.example(&first), "For example: DSC_1_kodak_gold_200.jpg");
        c.naming = Naming::Name;
        assert_eq!(c.example(&first), "For example: DSC_1.jpg");
        c.naming = Naming::Custom;
        c.custom = "{film}-{name}".into();
        assert_eq!(c.example(&first), "For example: kodak_gold_200-DSC_1.jpg");
    }
}
