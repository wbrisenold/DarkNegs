//! Carousel render and export: one engine render per photo, composed by the
//! shared slide renderer, then written one slide at a time by the slide writer.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{Context, RenderImage};
use image::RgbaImage;
use negs_app::batch::{self, Existing, Item, Naming, Options};
use negs_app::engine::ExportEngine;
use negs_app::social::{self, Project, ProjectStore, Slide, SlideExportFormat, SlideSource};

use crate::NegsApp;
use crate::color_display::bgra_to_render_image;

/// One slide's preview, downscaled from the 1080 render.
pub struct Preview {
    pub slide_id: String,
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}

/// Render a slide preview at the export size, then downscale it.
pub fn preview(app: &mut NegsApp, project_id: &str, slide_id: &str, cx: &mut Context<NegsApp>) {
    let store = ProjectStore::user_default();
    // The session is ahead of the disk while edits wait for their save.
    let project = app
        .social
        .as_ref()
        .filter(|session| session.project.id == project_id)
        .map(|session| session.project.clone())
        .or_else(|| store.load(project_id).ok().map(|(project, _)| project));
    let Some(project) = project else { return };
    let Some(slide) = project.slides.iter().find(|slide| slide.id == slide_id).cloned() else { return };
    let warning = {
        let missing = social::missing_assets(&project, &slide, |id| store.read_asset(&project, id).is_some());
        (!missing.is_empty()).then(|| format!("Image missing or unreadable: {}. Add it again before export.", missing.join(", ")))
    };
    match &slide.source {
        SlideSource::Solid { .. } => {
            let bitmap = social::render_slide(&project, &slide, None, &mut |id| load_asset(&store, &project, id));
            set_preview(app, &slide.id, social::preview_bitmap(&bitmap, 720, 1240));
            app.social_asset_warning = warning;
            cx.notify();
        }
        SlideSource::Photo { path, variant, .. } => {
            let options = options(1080);
            let target = negs_library::Item { photo: path.clone(), variant: variant.clone() };
            let Some(item) = app.model.batch_items(&[target], &options).into_iter().next() else {
                app.model.refuse("Open the Library before previewing a carousel photo.");
                cx.notify();
                return;
            };
            app.social_preview_token = app.social_preview_token.wrapping_add(1);
            let token = app.social_preview_token;
            app.social_preview_busy = true;
            cx.notify();
            let store = store.clone();
            let project = project.clone();
            let slide = slide.clone();
            let warning = warning.clone();
            cx.spawn(async move |this, cx| {
                let result = cx.background_executor().spawn(async move {
                    let bitmap = render_photo(&store, &project, &slide, &item, &options)?;
                    Ok::<_, String>((slide.id.clone(), social::preview_bitmap(&bitmap, 720, 1240)))
                }).await;
                let _ = this.update(cx, |app, cx| {
                    if app.social_preview_token != token { return; }
                    app.social_preview_busy = false;
                    match result {
                        Ok((slide_id, bitmap)) => {
                            set_preview(app, &slide_id, bitmap);
                            app.social_asset_warning = warning.clone();
                        }
                        Err(error) => app.model.refuse(&format!("Could not preview carousel slide: {error}")),
                    }
                    cx.notify();
                });
            }).detach();
        }
        SlideSource::Video { .. } => {
            app.model.refuse("Video slides are not supported yet.");
            cx.notify();
        }
    }
}

/// What an export needs after its checks pass.
struct Prepared {
    options: Options,
    items: HashMap<(PathBuf, Option<String>), Item>,
    temporary: PathBuf,
}

/// Render every slide and write the set, in slide order, with captions.
pub fn export(app: &mut NegsApp, project: Project, folder: PathBuf, format: SlideExportFormat, cx: &mut Context<NegsApp>) {
    let Some(prepared) = prepare(app, &project, None, cx) else { return };
    start(app, project, folder, format, prepared, None, cx);
}

/// Render the selected slide and write its one file.
pub fn export_slide(
    app: &mut NegsApp,
    project: Project,
    slide_id: String,
    folder: PathBuf,
    format: SlideExportFormat,
    cx: &mut Context<NegsApp>,
) {
    let Some(index) = project.slides.iter().position(|slide| slide.id == slide_id) else {
        app.model.refuse("Choose a slide before exporting it.");
        cx.notify();
        return;
    };
    let Some(prepared) = prepare(app, &project, Some(index), cx) else { return };
    start(app, project, folder, format, prepared, Some(index), cx);
}

/// Shared checks: one slide or the whole set. A missing image asset is a
/// refusal, because a logo-less slide must not look like a success.
fn prepare(app: &mut NegsApp, project: &Project, only: Option<usize>, cx: &mut Context<NegsApp>) -> Option<Prepared> {
    if app.model.batch_running() || app.model.exporting {
        app.model.refuse("Wait for the current export to finish.");
        cx.notify();
        return None;
    }
    if project.slides.is_empty() {
        app.model.refuse("Add a slide before exporting the carousel.");
        cx.notify();
        return None;
    }
    let slides: Vec<&Slide> = match only {
        Some(index) => vec![project.slides.get(index)?],
        None => project.slides.iter().collect(),
    };
    if let Some(notice) = social::unsupported_notice_for(slides.iter().copied()) {
        app.model.refuse(&notice);
        cx.notify();
        return None;
    }
    for slide in &slides {
        match &slide.source {
            SlideSource::Photo { path, .. } if !path.is_file() => {
                app.model.refuse(&format!("The slide’s photograph is missing: {}.", path.display()));
                cx.notify();
                return None;
            }
            _ => {}
        }
    }
    let store = ProjectStore::user_default();
    for slide in &slides {
        let missing = social::missing_assets(project, slide, |id| store.asset_path(project, id).is_file());
        if let Some(asset) = missing.first() {
            app.model.refuse(&format!(
                "The slide “{}” is missing its image asset ({asset}). Add the image again, then export.",
                slide.name
            ));
            cx.notify();
            return None;
        }
    }
    let options = options(1080);
    let items = match photo_items(app, &slides, &options) {
        Ok(items) => items,
        Err(error) => {
            app.model.refuse(&error);
            cx.notify();
            return None;
        }
    };
    let temporary = temporary("export");
    if let Err(error) = std::fs::create_dir_all(&temporary) {
        app.model.refuse(&format!("Could not make the carousel export temporary folder: {error}"));
        cx.notify();
        return None;
    }
    Some(Prepared { options, items, temporary })
}

fn start(
    app: &mut NegsApp,
    project: Project,
    folder: PathBuf,
    format: SlideExportFormat,
    prepared: Prepared,
    only: Option<usize>,
    cx: &mut Context<NegsApp>,
) {
    let count = only.map_or(project.slides.len(), |_| 1);
    app.model.status = format!("Exporting {count} carousel slide{}…", if count == 1 { "" } else { "s" });
    crate::export_card::close(app, cx);
    let Prepared { options, items, temporary } = prepared;
    cx.spawn(async move |this, cx| {
        let result = cx.background_executor().spawn(async move {
            run_export(project, items, folder, format, options, temporary, only)
        }).await;
        let _ = this.update(cx, |app, cx| {
            match result {
                Ok(report) => {
                    clear(app);
                    let count = report.files.len();
                    app.model.status = format!(
                        "Wrote {count} carousel slide{} to {}.",
                        if count == 1 { "" } else { "s" },
                        report.files.first().and_then(|file| file.parent()).map(|folder| folder.display().to_string()).unwrap_or_default(),
                    );
                }
                Err(error) => app.model.refuse(&format!("Carousel export failed: {error}")),
            }
            cx.notify();
        });
    }).detach();
}

/// Release the preview image through the app's GPUI drop queue.
pub fn clear(app: &mut NegsApp) {
    app.social_preview_token = app.social_preview_token.wrapping_add(1);
    app.social_asset_warning = None;
    if let Some(old) = app.social_preview.take() {
        crate::thumbs::release(old.image);
    }
    app.social_preview_busy = false;
}

fn run_export(
    project: Project,
    items: HashMap<(PathBuf, Option<String>), Item>,
    folder: PathBuf,
    format: SlideExportFormat,
    options: Options,
    temporary: PathBuf,
    only: Option<usize>,
) -> Result<social::SocialExportReport, String> {
    let store = ProjectStore::user_default();
    let mut serial = 0usize;
    let mut render = |slide: &Slide| -> std::io::Result<RgbaImage> {
        let photo = match &slide.source {
            SlideSource::Photo { path, variant, .. } => {
                let item = items.get(&(path.clone(), variant.clone())).ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, format!("No edits for {}.", path.display()))
                })?;
                let exported = temporary.join(format!("{serial:02}.png"));
                serial += 1;
                negs_app::model::export_item_to(item, exported.clone(), &options)
                    .map_err(|error| std::io::Error::other(format!("{}: {error:#}", path.display())))?;
                let image = image::open(&exported)
                    .map_err(|error| std::io::Error::other(format!("{}: {error}", path.display())))?
                    .to_rgba8();
                let _ = std::fs::remove_file(exported);
                Some(image)
            }
            SlideSource::Solid { .. } => None,
            SlideSource::Video { .. } => return Err(std::io::Error::other("Video slides are not supported yet.")),
        };
        let (bitmap, missing) = social::render_slide_reporting(
            &project,
            slide,
            photo.as_ref(),
            &mut |id| load_asset(&store, &project, id),
        );
        if !missing.is_empty() {
            return Err(std::io::Error::other(format!(
                "The slide “{}” cannot read its image asset ({}).",
                slide.name,
                missing.join(", ")
            )));
        }
        Ok(bitmap)
    };
    let result = match only {
        Some(index) => social::export_slide(&project, &folder, format, index, &mut render)
            .map(|file| social::SocialExportReport { files: vec![file], cancelled: false }),
        None => social::export_project(&project, &folder, format, || false, &mut render),
    }
    .map_err(|error| error.to_string());
    let _ = std::fs::remove_dir_all(&temporary);
    result
}

fn render_photo(
    store: &ProjectStore,
    project: &Project,
    slide: &Slide,
    item: &Item,
    options: &Options,
) -> Result<RgbaImage, String> {
    let temporary = temporary("preview");
    let result = (|| {
        std::fs::create_dir_all(&temporary).map_err(|error| format!("Could not make the preview folder: {error}"))?;
        let exported = temporary.join("photo.png");
        negs_app::model::export_item_to(item, exported.clone(), options).map_err(|error| format!("{error:#}"))?;
        let photo = image::open(&exported).map_err(|error| error.to_string())?.to_rgba8();
        Ok(social::render_slide(project, slide, Some(&photo), &mut |id| load_asset(store, project, id)))
    })();
    let _ = std::fs::remove_dir_all(temporary);
    result
}

fn photo_items(app: &NegsApp, slides: &[&Slide], options: &Options) -> Result<HashMap<(PathBuf, Option<String>), Item>, String> {
    let mut seen = HashSet::new();
    let mut targets = Vec::new();
    for slide in slides {
        if let SlideSource::Photo { path, variant, .. } = &slide.source {
            let target = negs_library::Item { photo: path.clone(), variant: variant.clone() };
            if seen.insert((target.photo.clone(), target.variant.clone())) {
                targets.push(target);
            }
        }
    }
    if targets.is_empty() { return Ok(HashMap::new()); }
    let items = app.model.batch_items(&targets, options);
    if items.len() != targets.len() {
        return Err("Open the Library before exporting a carousel.".into());
    }
    for item in &items {
        if item.status == batch::Status::Failed {
            return Err(item.reason.clone().unwrap_or_else(|| "A slide’s photograph can’t be exported.".into()));
        }
    }
    Ok(items.into_iter().map(|item| ((item.photo.clone(), item.variant.clone()), item)).collect())
}

fn load_asset(store: &ProjectStore, project: &Project, id: &str) -> Option<RgbaImage> {
    store.read_asset(project, id)
}

fn set_preview(app: &mut NegsApp, slide_id: &str, bitmap: RgbaImage) {
    clear(app);
    let (width, height) = bitmap.dimensions();
    let mut bgra = Vec::with_capacity(bitmap.as_raw().len());
    for pixel in bitmap.as_raw().chunks_exact(4) {
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    app.social_preview = Some(Preview {
        slide_id: slide_id.to_owned(),
        image: bgra_to_render_image(bgra, width, height),
        width,
        height,
    });
}

fn options(pixels: u32) -> Options {
    Options {
        format: "png".into(),
        engine: ExportEngine::Reference.key().into(),
        edge: "short".into(),
        pixels,
        bit_depth: 8,
        color_space: 0,
        jpeg_quality: 95,
        naming: Naming::Name,
        custom: String::new(),
        existing: Existing::Number,
        low_memory: false,
        fast_grain: false,
        social: None,
        lightroom: None,
    }
}

fn temporary(label: &str) -> PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    std::env::temp_dir().join(format!("negs-carousel-{label}-{}-{stamp}", std::process::id()))
}
