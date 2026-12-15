//! Save Preview and the export flow. Export is one linear path: Photos,
//! Output, Format, Review, Export. Save Preview keeps its single card. The
//! same card shows a running or finished export: its list, each
//! photograph's seconds and the total. Choices and their words are pure
//! (`Choices`); the card is drawn in the darkroom's ink.
//! Screens: `flow`, `photos`, `carousel_library`, `carousel_editor`, `shell`.

mod carousel_editor;
mod carousel_library;
mod flow;
mod photos;
mod shell;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{AnyElement, Context, Window};
use negs_app::batch::{self, Existing, Naming};
use negs_app::engine::ExportEngine;
use negs_app::export_flow::{Advance, Flow, Output, Step};
use negs_app::inspector_view::output::{COLOR_SPACES, OutputFormat, PROPHOTO, QUALITY_RANGE};
use negs_app::model::{Edge, ExportSize, Model, PIXEL_RANGE, SaveSettings};
use negs_app::session::Preferences;
use negs_app::social::{ProjectStore, Recovery, SlideFormat, SocialSession};

use crate::NegsApp;
use crate::alert::{Alert, Button};
use crate::export_preflight;
use crate::widgets::text_input::InlineTextState;

/// Page and card padding, shared by the sheet and its shell.
const SHEET_PAD: f32 = 32.0;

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
}

impl Job {
    pub fn title(&self) -> String {
        match self {
            Job::Preview => "Save Preview".into(),
            Job::Export => "Export Photograph".into(),
            Job::Batch { targets, .. } if targets.len() == 1 => "Export Photograph".into(),
            Job::Batch { targets, .. } if targets.is_empty() => "Export Photographs".into(),
            Job::Batch { targets, .. } => format!("Export {} Photographs", targets.len()),
        }
    }
    /// The card's button: it writes into the card's folder.
    pub fn button(&self) -> &'static str {
        match self {
            Job::Preview => "Save",
            Job::Export => "Export",
            Job::Batch { targets, .. } if targets.len() == 1 => "Export Photo",
            Job::Batch { targets, .. } => "Export Photos",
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
    /// A named social frame; none for the usual full-size choices.
    pub social: Option<SlideFormat>,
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
            social: None,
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
        // A named social frame is the carousel's: 8-bit sRGB, whole photo.
        if self.social.is_some() {
            return SaveSettings { bit_depth: 8, color_space: 0, jpeg_quality: self.quality };
        }
        let bit_depth = self.depth();
        SaveSettings { bit_depth, color_space: SaveSettings::effective_space(self.space, bit_depth), jpeg_quality: self.quality }
    }

    pub fn size(&self) -> ExportSize {
        if let Some(format) = self.social {
            let (width, height) = format.pixels();
            return ExportSize { edge: Edge::Long, pixels: width.max(height) };
        }
        ExportSize { edge: self.edge, pixels: self.pixels.clamp(PIXEL_RANGE.0, PIXEL_RANGE.1) }
    }

    /// Pick a named frame, or none for the usual edge choices.
    pub fn set_social(&mut self, format: Option<SlideFormat>) {
        self.social = format;
    }

    /// The words under the choices: what the engine does, what the save
    /// adds (`extras`, from `Model::save_extras`), then the size and colour.
    pub fn message(&self, job: &Job, extras: &str, preview_space: &str) -> String {
        if let Job::Batch { targets, .. } = job {
            return batch::message(targets.len(), self.engine, self.size(), self.settings(), preview_space, self.social);
        }
        let lead = Model::save_lead(job.exports().then_some(self.engine));
        if let Some(format) = self.social {
            let (width, height) = format.pixels();
            let quality = (self.format == OutputFormat::Jpeg).then(|| format!(", JPEG quality {}", self.quality)).unwrap_or_default();
            return format!("{lead}{extras} Fits the whole photograph into a {width} × {height} {} frame on white, in 8-bit sRGB{quality}.", format.title());
        }
        let size = self.size().summary().map(|s| format!(" {s}.")).unwrap_or_default();
        let space = self.settings().summary(job.exports(), preview_space).map(|s| format!(" {s}.")).unwrap_or_default();
        format!("{lead}{extras}{size}{space}")
    }

    /// "For example: DSC_0412_kodak_portra_400.jpg".
    pub fn example(&self, first: &(String, String)) -> String {
        format!("For example: {}", self.batch_options(false, false).file_name(&first.0, &first.1))
    }

    pub fn batch_options(&self, low_memory: bool, fast_grain: bool) -> batch::Options {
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
            fast_grain,
            social: self.social,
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
    /// Where the flow is and what it writes.
    pub flow: Flow,
    /// The saved-set picker covers the flow until it closes.
    pub picker_open: bool,
    pub job: Job,
    pub choices: Choices,
    /// The export queue: photographs to write, before the run starts.
    queue: Vec<negs_library::Item>,
    /// Where it writes: path text plus native folder picker.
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
    // An explicit export is Separate photos, whatever the last output was.
    if export && app.export_card.is_none() {
        app.last_export_output = Output::Separate;
    }
    open_with(app, export, false, cx);
}

/// The title bar's Export: the last mode, never a forced Photos card.
pub fn open_last(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    open_with(app, true, false, cx);
}

/// The Retouch panel's Export: the open photograph alone, even when the
/// strip or grid has another selection.
pub fn open_photo(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    open_with(app, true, true, cx);
}

fn open_with(app: &mut NegsApp, export: bool, current: bool, cx: &mut Context<NegsApp>) {
    // Taken first: a refused open must not leave the pass queue for a later
    // export.
    let pass_queue = app.pass_export.take();
    if app.export_card.is_some() {
        return;
    }
    // The workspace replaces the panel; the batch itself keeps running.
    app.hide_progress();
    let output = if export && !current { app.last_export_output } else { Output::Separate };
    let carousel = output == Output::Carousel;
    if current && app.model.source.is_none() {
        app.model.refuse("Open a photograph first.");
        cx.notify();
        return;
    }
    let refusal = if !export {
        app.model.save_refusal()
    } else if carousel {
        None
    } else if current || app.model.exports_single() {
        app.model.export_refusal()
    } else if app.model.export_targets().is_empty() {
        Some("Select photographs in the Library to export.")
    } else {
        None
    };
    if let Some(reason) = refusal {
        app.model.refuse(reason);
        cx.notify();
        return;
    }
    // A new card previews this job, never the last export.
    app.export_preview_path = None;
    app.export_destination = None;
    // The card's preview needs the whole photograph, not a zoomed tile.
    app.fit_for_export_card();
    let model = &app.model;
    let queue = if !export {
        Vec::new()
    } else if current {
        app.model.library_item().into_iter().collect()
    } else if let Some(targets) = pass_queue {
        targets
    } else {
        model.export_targets()
    };
    let job = if export { job_for(model, &queue) } else { Job::Preview };
    let choices = Choices::from_prefs(&model.prefs);
    let mut extras = if matches!(job, Job::Batch { .. }) { String::new() } else { model.save_extras() };
    if matches!(job, Job::Export) && model.state.retouch_look().is_some() {
        extras += " Reruns Retouch at the chosen export size.";
    }
    let folder = default_folder(model);
    let name = model.default_name(choices.format);
    app.export_card = Some(ExportCard {
        flow: Flow::new(output),
        picker_open: false,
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
    if carousel {
        open_carousel_session(app, cx);
    }
    cx.notify();
}

/// Open the Carousel from File or the Library menu without an export check.
pub fn open_carousel(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    app.last_export_output = Output::Carousel;
    if app.export_card.is_some() {
        if let Some(card) = app.export_card.as_mut() {
            card.flow.set_output(Output::Carousel);
        }
    } else {
        open_with(app, true, false, cx);
    }
    open_carousel_session(app, cx);
    cx.notify();
}

/// New Carousel from the selected photographs, ready in the editor.
pub fn open_carousel_selection(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let photos = app.model.export_targets().into_iter().map(|item| item.photo).collect::<Vec<_>>();
    if photos.is_empty() {
        open_carousel(app, cx);
        return;
    }
    match ProjectStore::user_default().create_from_photos("Untitled Carousel", &photos) {
        Ok(project) => {
            app.social_project_id = Some(project.id.clone());
            app.social_selected_slide_id = project.slides.first().map(|slide| slide.id.clone());
            app.refresh_social_projects();
            app.last_export_output = Output::Carousel;
            if app.export_card.is_some() {
                if let Some(card) = app.export_card.as_mut() {
                    card.flow.set_output(Output::Carousel);
                }
                let _ = app.open_social_project(&project.id, cx);
            } else {
                open_with(app, true, false, cx);
            }
            cx.notify();
        }
        Err(error) => {
            app.model.refuse(&format!("Could not create carousel: {error}"));
            cx.notify();
        }
    }
}

fn open_carousel_session(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if !app.social_projects_loaded {
        app.refresh_social_projects();
    }
    if let Some(id) = app.social_project_id.clone()
        && app.social.is_none()
    {
        if !app.open_social_project(&id, cx) {
            app.social_project_id = None;
        }
    }
}

/// The folder the card starts with: the last one, else the photograph's, else
/// Pictures.
fn default_folder(model: &Model) -> PathBuf {
    model.prefs.save_folder().map(Path::to_path_buf).or_else(|| model.source.as_deref().and_then(Path::parent).map(Path::to_path_buf)).unwrap_or_else(negs_app::platform::pictures_dir)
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
    if !matches!(card.job, Job::Preview) {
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

/// Esc closes, Return continues (fields take their own keys first).
pub fn key(app: &mut NegsApp, key: &str, window: &mut Window, cx: &mut Context<NegsApp>) -> bool {
    let Some(card) = app.export_card.as_ref() else { return false };
    let preview = matches!(card.job, Job::Preview);
    match key {
        "escape" => close(app, cx),
        "enter" if preview => confirm(app, window, cx),
        "enter" => advance(app, cx),
        _ => {}
    }
    true
}

/// Continue: the flow moves on when the step is complete.
pub fn advance(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let Some(card) = app.export_card.as_mut() else { return };
    let photos = card.queue.len();
    if let Advance::Needs(reason) = card.flow.advance(photos) {
        app.model.refuse(&reason);
        cx.notify();
        return;
    }
    let carousel = app
        .export_card
        .as_ref()
        .is_some_and(|card| card.flow.output() == Output::Carousel && card.flow.step() == Step::Format);
    if carousel {
        ensure_carousel(app, cx);
    }
    cx.notify();
}

/// Back: one step earlier, the set and its edits kept.
pub fn back(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if let Some(card) = app.export_card.as_mut() {
        card.flow.back();
    }
    cx.notify();
}

/// An earlier step opens again.
pub fn go_to(app: &mut NegsApp, step: Step, cx: &mut Context<NegsApp>) {
    if let Some(card) = app.export_card.as_mut() {
        card.flow.go_to(step);
    }
    cx.notify();
}

/// A Carousel is created once, when the flow leaves Output with it chosen.
fn ensure_carousel(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.social_project_id.is_some() {
        return;
    }
    let photos = app
        .export_card
        .as_ref()
        .map(|card| card.queue.iter().map(|item| item.photo.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    if photos.is_empty() {
        return;
    }
    match ProjectStore::user_default().create_from_photos("Untitled Carousel", &photos) {
        Ok(project) => {
            app.social_project_id = Some(project.id.clone());
            app.social_selected_slide_id = project.slides.first().map(|slide| slide.id.clone());
            app.refresh_social_projects();
            let _ = app.open_social_project(&project.id, cx);
        }
        Err(error) => app.model.refuse(&format!("Could not create carousel: {error}")),
    }
}

/// The last step's one action: the existing exporter writes the files.
pub fn start_export(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let Some(card) = app.export_card.as_ref() else { return };
    let output = card.flow.output();
    let folder = PathBuf::from(card.folder.text().trim());
    if folder.as_os_str().is_empty() {
        app.model.refuse("Choose a folder to write into.");
        cx.notify();
        return;
    }
    if output == Output::Carousel {
        let Some(project) = app.social.as_ref().map(|session| session.project.clone()) else {
            app.model.refuse("Open or create a carousel first.");
            cx.notify();
            return;
        };
        if !app.flush_social() {
            cx.notify();
            return;
        }
        let format = app.social_export_format;
        crate::carousel_export::export(app, project, folder, format, cx);
        return;
    }
    confirm(app, window, cx);
}

/// Moves a photograph within the set; the order is the export order.
fn move_in_queue(app: &mut NegsApp, index: usize, offset: isize) {
    let Some(card) = app.export_card.as_mut() else { return };
    let target = index as isize + offset;
    if target < 0 || target as usize >= card.queue.len() {
        return;
    }
    card.queue.swap(index, target as usize);
    retarget(app);
}

pub fn close(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if !app.flush_social() {
        cx.notify();
        return;
    }
    if let Some(card) = app.export_card.as_ref() {
        // Save Preview is not an export: it never changes the remembered output.
        if card.job.exports() {
            app.last_export_output = card.flow.output();
        }
    }
    app.export_card = None;
    app.restore_export_view();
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
        take_fields(card);
        (card.job.clone(), card.choices.clone(), PathBuf::from(card.folder.text().trim()), card.name.text().trim().to_string(), card.queue.clone())
    };
    window.focus(&app.focus_handle.clone(), cx);
    if folder.as_os_str().is_empty() {
        app.model.refuse("Choose a folder to write into.");
        cx.notify();
        return;
    }
    if job.exports() && queue.is_empty() {
        app.model.refuse("Add photographs to the queue first.");
        cx.notify();
        return;
    }
    if matches!(job, Job::Batch { .. })
        && let Some(reason) = app.model.batch_refusal()
    {
        app.model.refuse(reason);
        cx.notify();
        return;
    }
    let retouch_single = matches!(job, Job::Export) && app.model.state.retouch_look().is_some();
    if matches!(job, Job::Batch { .. }) || choices.social.is_some() || retouch_single {
        let mut options = choices.batch_options(app.model.prefs.low_memory_export, app.model.prefs.fast_grain);
        // A single photo keeps the sheet's typed name; a batch uses its template.
        let single_named = matches!(job, Job::Export) && queue.len() == 1 && (choices.social.is_some() || retouch_single);
        let named = single_named
            .then(|| {
                let typed = if name.is_empty() { app.model.default_name(choices.format) } else { name.clone() };
                let typed = Path::new(&typed).with_extension(options.output_format().extension());
                typed.file_name().map(|name| name.to_string_lossy().into_owned())
            })
            .flatten();
        // A single export numbers a taken name; only a batch asks Replace/Skip.
        if single_named {
            options.existing = Existing::Number;
        }
        let items = app.model.batch_items(&queue, &options);
        let problems = export_preflight::problems(&items);
        if problems.is_empty() {
            start_batch(app, &job, &choices, folder, queue, options, named, cx);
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
                        start_batch(app, &job, &choices, folder, kept, options, named, cx);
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
    app.restore_export_view();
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
            app.export_preview_path = None;
            app.export_destination = Some(path.clone());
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
    named: Option<String>,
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
    app.restore_export_view();
    app.export_preview_path = None;
    app.export_destination = None;
    app.model.export_batch(queue, folder, options, named);
    if app.model.batch.is_some() {
        app.progress_open = true;
        app.model.batch_popover_shown = true;
    }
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

/// The card over the current surface.
pub fn render(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let theme = app.theme.clone();
    let preview = matches!(app.export_card.as_ref()?.job, Job::Preview);
    let content = if preview {
        photos::view(app, &theme, window, cx)?
    } else {
        flow::view(app, &theme, window, cx)?
    };
    Some(shell::view(app, &theme, content, cx))
}

/// The progress panel over the current workspace. It is not a surface.
pub fn render_progress(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    photos::progress(app, theme, cx)
}

impl NegsApp {
    /// The open project list, read once when the Carousel opens.
    pub fn refresh_social_projects(&mut self) {
        match ProjectStore::user_default().list() {
            Ok(projects) => {
                self.social_projects = projects;
                self.social_projects_loaded = true;
            }
            Err(error) => self.model.refuse(&format!("Could not list carousels: {error}")),
        }
    }

    /// Load the project once into the session; every later read is memory.
    pub fn open_social_project(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let started = std::time::Instant::now();
        if !self.flush_social() {
            return false;
        }
        match ProjectStore::user_default().load(id) {
            Ok((project, recovery)) => {
                if recovery == Recovery::Backup {
                    self.model.notice = Some((
                        format!("Recovered “{}” from its backup.", project.name),
                        "The main project file could not be read. The last saved copy opened; it may be one save behind.".into(),
                    ));
                }
                crate::carousel_export::clear(self);
                self.social_selected_slide_id = self
                    .social_selected_slide_id
                    .as_ref()
                    .filter(|id| project.slides.iter().any(|slide| &slide.id == *id))
                    .cloned()
                    .or_else(|| project.slides.first().map(|slide| slide.id.clone()));
                self.social_caption.sync_external(project.caption.clone());
                self.social_project_name.sync_external(project.name.clone());
                self.social_project_folder.sync_external(project.folder_path.clone());
                self.social_project_id = Some(project.id.clone());
                if let Some(card) = self.export_card.as_mut() {
                    card.picker_open = false;
                }
                self.social = Some(SocialSession::new(project));
                if let Some(slide_id) = self.social_selected_slide_id.clone() {
                    crate::carousel_export::preview(self, id, &slide_id, cx);
                } else {
                    crate::carousel_export::clear(self);
                }
                if crate::trace_ui::on() {
                    crate::trace_ui::record("carousel_open", started);
                }
                cx.notify();
                true
            }
            Err(error) => {
                self.model.refuse(&format!("Could not open carousel: {error}"));
                cx.notify();
                false
            }
        }
    }

    pub fn close_social_project(&mut self, cx: &mut Context<Self>) {
        if !self.flush_social() {
            cx.notify();
            return;
        }
        self.social = None;
        self.social_project_id = None;
        self.social_selected_slide_id = None;
        self.refresh_social_projects();
        crate::carousel_export::clear(self);
        cx.notify();
    }

    /// An edit: the session is the source, a background save follows.
    pub fn social_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.social {
            session.mark_changed();
        }
        self.social_generation = self.social_generation.wrapping_add(1);
        self.social_save_epoch.store(self.social_generation, Ordering::SeqCst);
        self.schedule_social_save(cx);
    }

    /// Save the latest project off the UI thread, one save at a time.
    fn schedule_social_save(&mut self, cx: &mut Context<Self>) {
        if self.social_save_scheduled || self.social.is_none() {
            return;
        }
        self.social_save_scheduled = true;
        let save_lock = self.social_save_lock.clone();
        let save_epoch = self.social_save_epoch.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let snapshot = this
                .update(cx, |app, _| {
                    let session = app.social.as_mut()?;
                    if !session.pending() {
                        return None;
                    }
                    Some((session.project.clone(), app.social_generation))
                })
                .ok()
                .flatten();
            let Some((project, generation)) = snapshot else {
                let _ = this.update(cx, |app, _| app.social_save_scheduled = false);
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    let _guard = save_lock.lock().unwrap_or_else(|error| error.into_inner());
                    if save_epoch.load(Ordering::SeqCst) != generation {
                        return Ok::<_, std::io::Error>(None);
                    }
                    let mut project = project;
                    ProjectStore::user_default().save(&mut project).map(|()| Some(project))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.social_save_scheduled = false;
                match result {
                    Ok(Some(saved)) => {
                        let clean = app.social_generation == generation;
                        if let Some(session) = &mut app.social {
                            if session.project.id == saved.id {
                                session.note_saved(&saved, clean);
                            }
                        }
                        if !clean {
                            app.schedule_social_save(cx);
                        }
                    }
                    Ok(None) => {
                        if app.social.as_ref().is_some_and(|session| session.pending()) {
                            app.schedule_social_save(cx);
                        }
                    }
                    Err(error) => app.model.refuse(&format!("Could not save carousel: {error}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Write pending edits now, for close, quit and a project switch.
    pub fn flush_social(&mut self) -> bool {
        self.social_generation = self.social_generation.wrapping_add(1);
        self.social_save_epoch.store(self.social_generation, Ordering::SeqCst);
        let _save_guard = self.social_save_lock.lock().unwrap_or_else(|error| error.into_inner());
        let Some(session) = &mut self.social else { return true };
        match session.flush(&ProjectStore::user_default()) {
            Ok(()) => true,
            Err(error) => {
                self.model.refuse(&format!("Could not save carousel: {error}"));
                false
            }
        }
    }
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
        c.social = Some(SlideFormat::Post);
        assert!(c.message(&Job::Export, "", "sRGB").contains("1080 × 1350 Post frame"));
        assert_eq!(c.size(), ExportSize { edge: Edge::Long, pixels: 1350 });
        assert_eq!(c.settings().bit_depth, 8);
        assert_eq!(c.settings().color_space, 0);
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
