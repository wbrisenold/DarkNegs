//! Social export project data and its on-disk store.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::picture::Picture;

pub const DESIGN_WIDTH: u32 = 1080;
pub const CUSTOM_HEIGHT: std::ops::RangeInclusive<u32> = 180..=3840;

pub fn safe_filename(input: &str) -> String {
    let mut output = String::new();
    let mut dash = false;
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() {
            if output.len() == 40 { break; }
            output.push((byte as char).to_ascii_lowercase());
            dash = false;
        } else if !output.is_empty() && !dash && output.len() < 40 {
            output.push('-');
            dash = true;
        }
    }
    let clean = output.trim_end_matches('-');
    if clean.is_empty() { "slide".into() } else { clean.to_owned() }
}

pub fn export_stem(index: usize, project: &str, slide: &str) -> String {
    format!("{:02}-{}-{}", index.saturating_add(1), safe_filename(project), safe_filename(slide))
}

pub fn captions_file(project: &Project) -> String {
    if project.caption.trim().is_empty() { return String::new(); }
    format!("01-{}\n{}\n", safe_filename(&project.name), project.caption.trim())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideExportFormat { Png, Jpeg, Tiff }

impl SlideExportFormat {
    fn extension(self) -> &'static str {
        match self { Self::Png => "png", Self::Jpeg => "jpg", Self::Tiff => "tif" }
    }

    fn image_format(self) -> image::ImageFormat {
        match self { Self::Png => image::ImageFormat::Png, Self::Jpeg => image::ImageFormat::Jpeg, Self::Tiff => image::ImageFormat::Tiff }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct OwnedExport {
    name: String,
    sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ExportManifest {
    #[serde(default)]
    project_id: String,
    #[serde(default)]
    files: Vec<OwnedExport>,
}

fn manifest_path(folder: &Path, project: &Project) -> PathBuf {
    folder.join(format!(".negs-carousel-{}.json", safe_id(&project.id)))
}

fn read_manifest(folder: &Path, project: &Project) -> ExportManifest {
    let Ok(bytes) = fs::read(manifest_path(folder, project)) else { return ExportManifest::default() };
    let Ok(manifest) = serde_json::from_slice::<ExportManifest>(&bytes) else { return ExportManifest::default() };
    if manifest.project_id == project.id { manifest } else { ExportManifest::default() }
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 { break; }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn owns(manifest: &ExportManifest, folder: &Path, name: &str) -> bool {
    let Some(entry) = manifest.files.iter().find(|entry| entry.name == name) else { return false };
    hash_file(&folder.join(name)).ok().as_deref() == Some(entry.sha256.as_str())
}

fn ensure_can_write(folder: &Path, manifest: &ExportManifest, name: &str) -> io::Result<()> {
    let path = folder.join(name);
    if path.exists() && !owns(manifest, folder, name) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists and is not owned by this Carousel project; it was left unchanged.", path.display()),
        ));
    }
    Ok(())
}

fn create_temp_file(folder: &Path, label: &str) -> io::Result<(PathBuf, fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    for _ in 0..128 {
        let path = folder.join(format!(
            ".negs-{label}-{}-{}-{}.tmp",
            std::process::id(),
            unix_seconds(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free temporary file name"))
}

fn write_manifest(folder: &Path, project: &Project, manifest: &ExportManifest) -> io::Result<()> {
    let path = manifest_path(folder, project);
    let (temporary, mut file) = create_temp_file(folder, "manifest")?;
    let bytes = serde_json::to_vec(manifest).map_err(io::Error::other)?;
    let written = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, &path)
    })();
    if written.is_err() { let _ = fs::remove_file(&temporary); }
    written
}

fn write_bitmap_file(
    folder: &Path,
    stem: &str,
    format: SlideExportFormat,
    bitmap: &image::RgbaImage,
    manifest: Option<&ExportManifest>,
) -> io::Result<(PathBuf, OwnedExport)> {
    fs::create_dir_all(folder)?;
    let name = format!("{stem}.{}", format.extension());
    if let Some(manifest) = manifest {
        ensure_can_write(folder, manifest, &name)?;
    }
    let output = folder.join(&name);
    let (temporary, mut file) = create_temp_file(folder, "export")?;
    let encoded = (|| {
        image::DynamicImage::ImageRgba8(bitmap.clone()).write_to(&mut file, format.image_format()).map_err(io::Error::other)?;
        file.sync_all()
    })();
    drop(file);
    if let Err(error) = encoded {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temporary, &output) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    let sha256 = hash_file(&output)?;
    Ok((output, OwnedExport { name, sha256 }))
}

/// Encode a slide to a unique temporary file, then publish it atomically at
/// its canonical name. Callers that own the destination use the manifest path.
pub fn write_bitmap_atomic(folder: &Path, stem: &str, format: SlideExportFormat, bitmap: &image::RgbaImage) -> io::Result<PathBuf> {
    write_bitmap_file(folder, stem, format, bitmap, None).map(|(path, _)| path)
}

pub fn write_captions_atomic(folder: &Path, project: &Project) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let output = folder.join("captions.txt");
    let (temporary, mut file) = create_temp_file(folder, "captions")?;
    let written = (|| {
        file.write_all(captions_file(project).as_bytes())?;
        file.sync_all()
    })();
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, &output));
    if result.is_err() { let _ = fs::remove_file(&temporary); }
    result
}

fn merged_manifest(old: &ExportManifest, project: &Project, new: &[OwnedExport]) -> ExportManifest {
    let mut manifest = old.clone();
    manifest.project_id = project.id.clone();
    for entry in new {
        manifest.files.retain(|old| old.name != entry.name);
        manifest.files.push(entry.clone());
    }
    manifest
}

fn check_project_collisions(
    folder: &Path,
    project: &Project,
    manifest: &ExportManifest,
    format: SlideExportFormat,
    only: Option<usize>,
    captions: bool,
) -> io::Result<()> {
    for (index, slide) in project.slides.iter().enumerate() {
        if only.is_some_and(|only| only != index) { continue; }
        let stem = export_stem(index, &project.name, &slide.name);
        ensure_can_write(folder, manifest, &format!("{stem}.{}", format.extension()))?;
    }
    if captions && !captions_file(project).is_empty() {
        ensure_can_write(folder, manifest, "captions.txt")?;
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SocialExportReport {
    pub files: Vec<PathBuf>,
    pub cancelled: bool,
}

/// Render and publish one slide. The number is its place in the project, so a
/// single export matches the set and a later full export replaces it.
pub fn export_slide<F>(
    project: &Project,
    folder: &Path,
    format: SlideExportFormat,
    index: usize,
    mut render: F,
) -> io::Result<PathBuf>
where
    F: FnMut(&Slide) -> io::Result<image::RgbaImage>,
{
    let slide = project.slides.get(index).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Carousel has no slide at that position")
    })?;
    fs::create_dir_all(folder)?;
    let old = read_manifest(folder, project);
    check_project_collisions(folder, project, &old, format, Some(index), false)?;
    let bitmap = render(slide)?;
    let stem = export_stem(index, &project.name, &slide.name);
    let (path, entry) = write_bitmap_file(folder, &stem, format, &bitmap, Some(&old))?;
    write_manifest(folder, project, &merged_manifest(&old, project, &[entry]))?;
    Ok(path)
}

/// Render and publish a project in slide order. Each completed slide remains
/// on disk if a later slide fails or the caller cancels the run. Only outputs
/// recorded in this project's manifest can be replaced or retired.
pub fn export_project<F, C>(
    project: &Project,
    folder: &Path,
    format: SlideExportFormat,
    mut cancelled: C,
    mut render: F,
) -> io::Result<SocialExportReport>
where
    F: FnMut(&Slide) -> io::Result<image::RgbaImage>,
    C: FnMut() -> bool,
{
    if project.slides.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Carousel has no slides"));
    }
    fs::create_dir_all(folder)?;
    let old = read_manifest(folder, project);
    check_project_collisions(folder, project, &old, format, None, true)?;
    let mut report = SocialExportReport::default();
    let mut written = Vec::new();
    for (index, slide) in project.slides.iter().enumerate() {
        if cancelled() {
            report.cancelled = true;
            break;
        }
        let bitmap = render(slide)?;
        let stem = export_stem(index, &project.name, &slide.name);
        let (path, entry) = write_bitmap_file(folder, &stem, format, &bitmap, Some(&old))?;
        report.files.push(path);
        written.push(entry);
        write_manifest(folder, project, &merged_manifest(&old, project, &written))?;
    }
    if report.cancelled {
        return Ok(report);
    }
    let caption_text = captions_file(project);
    if !caption_text.is_empty() {
        ensure_can_write(folder, &old, "captions.txt")?;
        write_captions_atomic(folder, project)?;
        written.push(OwnedExport { name: "captions.txt".into(), sha256: hash_file(&folder.join("captions.txt"))? });
    }
    let next = ExportManifest { project_id: project.id.clone(), files: written };
    let keep: std::collections::HashSet<&str> = next.files.iter().map(|entry| entry.name.as_str()).collect();
    for entry in &old.files {
        if keep.contains(entry.name.as_str()) { continue; }
        if owns(&old, folder, &entry.name) {
            let _ = fs::remove_file(folder.join(&entry.name));
        }
    }
    write_manifest(folder, project, &next)?;
    Ok(report)
}

/// Compose an already-developed, already-cropped photograph onto a slide by
/// cropping into it to fill the frame, never adding bars. Centred by default;
/// a saved photo crop controls the framing inside the slide format.
pub fn compose_photo(source: &image::RgbaImage, format: SlideFormat, _background: image::Rgba<u8>) -> image::RgbaImage {
    let (width, height) = format.pixels();
    compose_photo_sized(source, format, width, height)
}

/// Cover-crop `source` into the slide's shape at an explicit pixel size.
/// Export calls it at 1080 wide; previews call it at display size.
pub fn compose_photo_sized(source: &image::RgbaImage, format: SlideFormat, width: u32, height: u32) -> image::RgbaImage {
    let (format_w, format_h) = format.pixels();
    if source.width() == 0 || source.height() == 0 || width == 0 || height == 0 {
        return image::RgbaImage::new(width, height);
    }
    let (sw, sh) = (source.width(), source.height());
    let target = f64::from(format_w) / f64::from(format_h);
    let source_ratio = f64::from(sw) / f64::from(sh);
    let (crop_w, crop_h) = if source_ratio > target {
        (((f64::from(sh) * target).round() as u32).clamp(1, sw), sh)
    } else {
        (sw, ((f64::from(sw) / target).round() as u32).clamp(1, sh))
    };
    let left = (sw - crop_w) / 2;
    let top = (sh - crop_h) / 2;
    let cropped = image::imageops::crop_imm(source, left, top, crop_w, crop_h).to_image();
    image::imageops::resize(&cropped, width, height, image::imageops::FilterType::Lanczos3)
}

/// Fit a developed temporary file whole into a named social frame and encode
/// the final file once. The frame is 8-bit sRGB, like the carousel's.
pub fn compose_export(source: &Path, destination: &Path, format: SlideFormat, jpeg_quality: u32) -> Result<(), String> {
    let source = image::open(source)
        .map_err(|error| format!("Could not read the developed photograph: {error}"))?
        .to_rgba8();
    let composed = compose_photo(&source, format, image::Rgba([255, 255, 255, 255]));
    let rgb = image::DynamicImage::ImageRgba8(composed).to_rgb8();
    let save = spektrafilm_io::save::SaveOptions {
        jpeg_quality: jpeg_quality.clamp(1, 100) as u8,
        bit_depth: Some(8),
        color_space: "sRGB".into(),
        ..Default::default()
    };
    spektrafilm_io::save::save_rgb8_with_options(rgb.as_raw(), rgb.width(), rgb.height(), destination, None, &save)
        .map_err(|error| format!("Could not write the social frame: {error:#}"))
}

/// Downscale the rendered export bitmap for display. Layout is never repeated.
pub fn preview_bitmap(render: &image::RgbaImage, max_width: u32, max_height: u32) -> image::RgbaImage {
    if render.width() <= max_width && render.height() <= max_height { return render.clone(); }
    if max_width == 0 || max_height == 0 { return image::RgbaImage::new(0, 0); }
    let scale = (f64::from(max_width) / f64::from(render.width())).min(f64::from(max_height) / f64::from(render.height()));
    let width = (f64::from(render.width()) * scale).round().max(1.0) as u32;
    let height = (f64::from(render.height()) * scale).round().max(1.0) as u32;
    image::imageops::resize(render, width, height, image::imageops::FilterType::Lanczos3)
}

/// Cache key for one rendered slide: project format, slide layout and the
/// developed photo state. Any edit, crop, layer or format change makes a new
/// key, so preview and export never reuse a stale bitmap.
pub fn slide_render_key(project: &Project, slide: &Slide, photo: Option<&crate::state::EditState>) -> String {
    #[derive(Serialize)]
    struct Key<'a> {
        project_format: SlideFormat,
        slide: &'a Slide,
        photo: Option<String>,
    }
    let photo = photo.and_then(|state| serde_json::to_string(state).ok());
    let payload = serde_json::to_vec(&Key { project_format: project.format, slide, photo }).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(payload);
    format!("{:x}", hasher.finalize())
}

/// Key for a developed slide photo preview: photo identity plus the render
/// settings, without crop placement, rotation or slide format, so format and
/// crop changes reuse the cached preview.
pub fn photo_preview_key(slide: &Slide, state: &crate::state::EditState) -> Option<String> {
    let SlideSource::Photo { path, variant, .. } = &slide.source else { return None };
    #[derive(Serialize)]
    struct Key<'a> {
        path: &'a Path,
        variant: Option<&'a str>,
        state: crate::state::EditState,
    }
    let key = Key { path, variant: variant.as_deref(), state: state.rendered() };
    let payload = serde_json::to_vec(&key).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(payload);
    Some(format!("{:x}", hasher.finalize()))
}

/// A slide colour from `#rrggbb`; white when the colour is bad.
pub fn slide_background(color: &str) -> image::Rgba<u8> {
    let digits = color.strip_prefix('#').unwrap_or(color);
    if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).unwrap_or(255);
        image::Rgba([channel(0), channel(2), channel(4), 255])
    } else {
        image::Rgba([255, 255, 255, 255])
    }
}

/// Image assets a slide needs but the project does not hold on disk. The
/// export refuses on a non-empty list; a missing logo must not write a
/// successful-looking slide.
pub fn missing_assets(project: &Project, slide: &Slide, exists: impl Fn(&str) -> bool) -> Vec<String> {
    let mut missing = Vec::new();
    for layer in &slide.layers {
        let SlideLayer::Image(layer) = layer else { continue };
        let listed = project.assets.iter().any(|id| id == &layer.asset_id);
        if (!listed || !exists(&layer.asset_id)) && !missing.contains(&layer.asset_id) {
            missing.push(layer.asset_id.clone());
        }
    }
    missing
}

/// One slide at 1080 design width: the developed photo or solid colour, then
/// its image layers in z order. Text layers wait for their renderer.
pub fn render_slide(
    project: &Project,
    slide: &Slide,
    photo: Option<&image::RgbaImage>,
    assets: &mut impl FnMut(&str) -> Option<image::RgbaImage>,
) -> image::RgbaImage {
    render_slide_reporting(project, slide, photo, assets).0
}

/// [`render_slide`] plus the image assets it could not read, so an export
/// fails instead of writing a slide without its logo.
pub fn render_slide_reporting(
    project: &Project,
    slide: &Slide,
    photo: Option<&image::RgbaImage>,
    assets: &mut impl FnMut(&str) -> Option<image::RgbaImage>,
) -> (image::RgbaImage, Vec<String>) {
    let format = slide.effective_format(project.format);
    let (width, height) = format.pixels();
    let background = slide_background(&slide.background);
    let mut canvas = match &slide.source {
        SlideSource::Photo { .. } => photo.map_or_else(
            || image::RgbaImage::from_pixel(width, height, background),
            |source| compose_photo(source, format, background),
        ),
        SlideSource::Solid { color } => image::RgbaImage::from_pixel(width, height, slide_background(color)),
        SlideSource::Video { .. } => image::RgbaImage::from_pixel(width, height, background),
    };
    let mut layers: Vec<&ImageLayer> = slide.layers.iter().filter_map(|layer| match layer {
        SlideLayer::Image(layer) => Some(layer),
        SlideLayer::Text(_) => None,
    }).collect();
    layers.sort_by_key(|layer| layer.z);
    let mut missing = Vec::new();
    for layer in layers {
        match assets(&layer.asset_id) {
            Some(source) => compose_image_layer(&mut canvas, layer, &source),
            None if !missing.contains(&layer.asset_id) => missing.push(layer.asset_id.clone()),
            None => {}
        }
    }
    (canvas, missing)
}

/// Composite one project image asset into its normalized slide frame.
pub fn compose_image_layer(canvas: &mut image::RgbaImage, layer: &ImageLayer, source: &image::RgbaImage) {
    if canvas.width() == 0 || canvas.height() == 0 || source.width() == 0 || source.height() == 0 { return; }
    let frame = layer.frame;
    let crop = layer.crop;
    if ![frame.x, frame.y, frame.width, frame.height, crop.x, crop.y, crop.width, crop.height, layer.rotation, layer.opacity].into_iter().all(f32::is_finite)
        || frame.width <= 0.0 || frame.height <= 0.0 || frame.width > 4.0 || frame.height > 4.0
        || frame.x.abs() > 4.0 || frame.y.abs() > 4.0 || crop.width <= 0.0 || crop.height <= 0.0 { return; }
    let x0 = crop.x.clamp(0.0, 1.0);
    let y0 = crop.y.clamp(0.0, 1.0);
    let x1 = (crop.x + crop.width).clamp(0.0, 1.0);
    let y1 = (crop.y + crop.height).clamp(0.0, 1.0);
    if x1 <= x0 || y1 <= y0 { return; }
    let left = (x0 * source.width() as f32).floor() as u32;
    let top = (y0 * source.height() as f32).floor() as u32;
    let right = ((x1 * source.width() as f32).ceil() as u32).clamp(left + 1, source.width());
    let bottom = ((y1 * source.height() as f32).ceil() as u32).clamp(top + 1, source.height());
    let frame_width = (frame.width * canvas.width() as f32).round().max(1.0) as u32;
    let frame_height = (frame.height * canvas.height() as f32).round().max(1.0) as u32;
    let crop = image::imageops::crop_imm(source, left, top, right - left, bottom - top).to_image();
    let layer_image = image::imageops::resize(&crop, frame_width, frame_height, image::imageops::FilterType::Lanczos3);
    let center_x = (frame.x + frame.width * 0.5) * canvas.width() as f32;
    let center_y = (frame.y + frame.height * 0.5) * canvas.height() as f32;
    let half_w = frame_width as f32 * 0.5;
    let half_h = frame_height as f32 * 0.5;
    let (sin, cos) = layer.rotation.rem_euclid(360.0).to_radians().sin_cos();
    let bound_x = (half_w * cos.abs() + half_h * sin.abs()).ceil() as i32;
    let bound_y = (half_w * sin.abs() + half_h * cos.abs()).ceil() as i32;
    let opacity = layer.opacity.clamp(0.0, 1.0);
    for y in (center_y.floor() as i32 - bound_y)..=(center_y.ceil() as i32 + bound_y) {
        for x in (center_x.floor() as i32 - bound_x)..=(center_x.ceil() as i32 + bound_x) {
            if x < 0 || y < 0 || x >= canvas.width() as i32 || y >= canvas.height() as i32 { continue; }
            let dx = x as f32 + 0.5 - center_x;
            let dy = y as f32 + 0.5 - center_y;
            let source_x = (dx * cos + dy * sin + half_w).floor() as i32;
            let source_y = (-dx * sin + dy * cos + half_h).floor() as i32;
            if source_x < 0 || source_y < 0 || source_x >= frame_width as i32 || source_y >= frame_height as i32 { continue; }
            let foreground = layer_image.get_pixel(source_x as u32, source_y as u32).0;
            let background = canvas.get_pixel_mut(x as u32, y as u32);
            let alpha = foreground[3] as f32 / 255.0 * opacity;
            let out_alpha = alpha + background[3] as f32 / 255.0 * (1.0 - alpha);
            if out_alpha <= 0.0 { continue; }
            for channel in 0..3 {
                let value = (foreground[channel] as f32 * alpha + background[channel] as f32 * (background[3] as f32 / 255.0) * (1.0 - alpha)) / out_alpha;
                background[channel] = value.round().clamp(0.0, 255.0) as u8;
            }
            background[3] = (out_alpha * 255.0).round() as u8;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideFormat {
    Cover,
    Post,
    Square,
    Portrait,
    Story,
    Tiktok,
    Pin,
    Landscape,
    Link,
    Custom { height: u32 },
}

impl Default for SlideFormat {
    fn default() -> Self { Self::Post }
}

impl SlideFormat {
    pub const ALL: [Self; 9] = [Self::Cover, Self::Post, Self::Square, Self::Portrait, Self::Story, Self::Tiktok, Self::Pin, Self::Landscape, Self::Link];

    pub fn title(self) -> &'static str {
        match self {
            Self::Cover => "Cover",
            Self::Post => "Post",
            Self::Square => "Square",
            Self::Portrait => "Portrait",
            Self::Story => "Story",
            Self::Tiktok => "TikTok",
            Self::Pin => "Pin",
            Self::Landscape => "Landscape",
            Self::Link => "Link",
            Self::Custom { .. } => "Custom",
        }
    }

    pub fn pixels(self) -> (u32, u32) {
        let height = match self {
            Self::Cover => 608,
            Self::Post => 1350,
            Self::Square => 1080,
            Self::Portrait => 1440,
            Self::Story | Self::Tiktok => 1920,
            Self::Pin => 1620,
            Self::Landscape => 810,
            Self::Link => 565,
            Self::Custom { height } => height.clamp(*CUSTOM_HEIGHT.start(), *CUSTOM_HEIGHT.end()),
        };
        (DESIGN_WIDTH, height)
    }

    pub fn custom_for_photo(width: u32, height: u32) -> Self {
        if width == 0 || height == 0 { return Self::Custom { height: 1350 }; }
        let fitted = (u64::from(DESIGN_WIDTH) * u64::from(height) + u64::from(width) / 2) / u64::from(width);
        Self::Custom { height: (fitted as u32).clamp(*CUSTOM_HEIGHT.start(), *CUSTOM_HEIGHT.end()) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlideSource {
    Photo {
        path: PathBuf,
        size: u64,
        modified_ms: u64,
        /// The sidecar variant this Slide shows; None is the photograph.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        variant: Option<String>,
    },
    Solid { color: String },
    Video { path: PathBuf, duration_ms: u64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<SlideFormat>,
    pub name: String,
    pub source: SlideSource,
    #[serde(default = "white")]
    pub background: String,
    #[serde(default)]
    pub layers: Vec<SlideLayer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlideLayer { Text(TextLayer), Image(ImageLayer) }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame { pub(crate) x: f32, pub(crate) y: f32, pub(crate) width: f32, pub(crate) height: f32 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FontRef { Bundled { family: String }, Imported { asset_id: String }, System { family: String } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign { Left, Center, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextStyle { Plain, Outline, Boxed }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextBoxShape { Lines, Full }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextLayer {
    pub id: String,
    pub frame: Frame,
    pub text: String,
    pub font: FontRef,
    pub weight: u16,
    pub size: f32,
    pub color: String,
    pub align: TextAlign,
    pub rotation: f32,
    pub opacity: f32,
    pub style: TextStyle,
    pub outline_width: f32,
    pub box_shape: TextBoxShape,
    pub box_background: String,
    pub line_height: f32,
    pub letter_spacing: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetCrop { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageLayer {
    pub id: String,
    pub asset_id: String,
    pub frame: Frame,
    pub crop: AssetCrop,
    pub rotation: f32,
    pub opacity: f32,
    pub z: i32,
}

impl ImageLayer {
    pub fn centered(asset_id: impl Into<String>, format: SlideFormat, asset: (u32, u32), z: i32) -> Self {
        let (slide_w, slide_h) = format.pixels();
        let asset_ratio = if asset.0 == 0 || asset.1 == 0 { 1.0 } else { asset.0 as f32 / asset.1 as f32 };
        let slide_ratio = slide_w as f32 / slide_h as f32;
        let (mut width, mut height) = (0.7, 0.7 * slide_ratio / asset_ratio);
        if height > 0.7 {
            height = 0.7;
            width = 0.7 * asset_ratio / slide_ratio;
        }
        Self {
            id: new_id("image"),
            asset_id: asset_id.into(),
            frame: Frame { x: (1.0 - width) * 0.5, y: (1.0 - height) * 0.5, width, height },
            crop: AssetCrop { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
            rotation: 0.0,
            opacity: 1.0,
            z,
        }
    }
}

impl Slide {
    pub fn solid(name: impl Into<String>, color: impl Into<String>) -> Self {
        Self { id: new_id("slide"), format: None, name: name.into(), source: SlideSource::Solid { color: color.into() }, background: white(), layers: Vec::new() }
    }

    pub fn photo(path: PathBuf) -> io::Result<Self> {
        Self::photo_item(&negs_library::Item::photo(path))
    }

    /// A Slide for one photograph or one of its duplicates.
    pub fn photo_item(item: &negs_library::Item) -> io::Result<Self> {
        let path = item.photo.clone();
        let metadata = fs::metadata(&path)?;
        let modified_ms = metadata.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        Ok(Self {
            id: new_id("slide"), format: None,
            name: path.file_stem().and_then(|s| s.to_str()).unwrap_or("Slide").to_owned(),
            source: SlideSource::Photo { path, size: metadata.len(), modified_ms, variant: item.variant.clone() },
            background: white(), layers: Vec::new(),
        })
    }

    pub fn effective_format(&self, project: SlideFormat) -> SlideFormat { self.format.unwrap_or(project) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema: u32,
    pub id: String,
    pub name: String,
    #[serde(rename = "folderPath", default)]
    pub folder_path: String,
    #[serde(rename = "createdAt")]
    pub created_at: u64,
    #[serde(rename = "updatedAt")]
    pub updated_at: u64,
    pub revision: u64,
    pub format: SlideFormat,
    #[serde(default)]
    pub caption: String,
    pub slides: Vec<Slide>,
    #[serde(default)]
    pub assets: Vec<String>,
    #[serde(default)]
    pub fonts: Vec<String>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        let now = unix_seconds();
        Self { schema: 1, id: new_id("project"), name: name.into(), folder_path: String::new(), created_at: now, updated_at: now, revision: 0, format: SlideFormat::Post, caption: String::new(), slides: Vec::new(), assets: Vec::new(), fonts: Vec::new() }
    }

    /// A folder path of at most two safe levels, as the store saves it.
    pub fn set_folder(&mut self, folder: &str) -> io::Result<()> {
        let parts: Vec<_> = folder.split('/').filter(|part| !part.trim().is_empty()).collect();
        if parts.len() > 2 || parts.iter().any(|part| *part == "." || *part == "..") {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Carousel folders allow at most two safe levels"));
        }
        self.folder_path = parts.join("/");
        Ok(())
    }

    /// What the preview and export cannot render, over every slide.
    pub fn unsupported_notice(&self) -> Option<String> {
        unsupported_notice_for(&self.slides)
    }
}

#[derive(Clone, Debug)]
pub struct ProjectStore { root: PathBuf }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery { Main, Backup }

struct CachedRender {
    key: String,
    bitmap: image::RgbaImage,
}

pub struct SocialSession {
    pub project: Project,
    pub selected_slide: Option<String>,
    dirty_since: Option<Instant>,
    render_cache: std::collections::HashMap<String, CachedRender>,
    cache_order: Vec<String>,
    /// Developed previews of slide photos, keyed by `photo_preview_key`.
    photo_previews: Vec<(String, Picture)>,
    cancelled: AtomicBool,
}

/// Selected slide plus its neighbours stay cached at full size.
pub const RENDER_CACHE_LIMIT: usize = 3;
/// Cached photo previews kept in memory for fast slide recomposition.
pub const PHOTO_PREVIEW_LIMIT: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct ProjectHistory { states: Vec<Project>, cursor: usize }

impl ProjectHistory {
    pub const LIMIT: usize = 200;

    pub fn record(&mut self, project: &Project) {
        if self.states.get(self.cursor) == Some(project) { return; }
        self.states.truncate(self.cursor.saturating_add(1));
        self.states.push(project.clone());
        if self.states.len() > Self::LIMIT { self.states.remove(0); }
        self.cursor = self.states.len().saturating_sub(1);
    }

    pub fn undo(&mut self) -> Option<Project> {
        if self.states.is_empty() || self.cursor == 0 { return None; }
        self.cursor -= 1;
        self.states.get(self.cursor).cloned()
    }

    pub fn redo(&mut self) -> Option<Project> {
        if self.cursor + 1 >= self.states.len() { return None; }
        self.cursor += 1;
        self.states.get(self.cursor).cloned()
    }
}

pub fn copied_layers(layers: &[SlideLayer]) -> Vec<SlideLayer> {
    let mut copied = layers.to_vec();
    for layer in &mut copied {
        match layer { SlideLayer::Text(text) => text.id = new_id("text"), SlideLayer::Image(image) => image.id = new_id("image") }
    }
    copied
}

/// What these slides cannot render, in one sentence for the editor notice
/// and the export refusal. The layers stay in the project.
pub fn unsupported_notice_for<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Option<String> {
    let (mut text, mut video) = (0, 0);
    for slide in slides {
        text += slide.layers.iter().filter(|layer| matches!(layer, SlideLayer::Text(_))).count();
        if matches!(&slide.source, SlideSource::Video { .. }) { video += 1; }
    }
    if text == 0 && video == 0 { return None; }
    let mut parts = Vec::new();
    if text > 0 { parts.push(format!("{text} text layer{}", if text == 1 { "" } else { "s" })); }
    if video > 0 { parts.push(format!("{video} video slide{}", if video == 1 { "" } else { "s" })); }
    let verb = if text + video == 1 { "stays" } else { "stay" };
    Some(format!("{} {verb} in the project but are not in the preview or export. Remove them to export.", parts.join(" and ")))
}

impl SocialSession {
    pub fn new(project: Project) -> Self {
        Self { project, selected_slide: None, dirty_since: None, render_cache: Default::default(), cache_order: Vec::new(), photo_previews: Vec::new(), cancelled: AtomicBool::new(false) }
    }

    pub fn mark_changed(&mut self) { self.dirty_since = Some(Instant::now()); }

    /// True while edits still need a save.
    pub fn pending(&self) -> bool { self.dirty_since.is_some() }

    /// Take the saved revision without dropping newer edits. An older save
    /// that finishes late must not roll the in-memory project backwards.
    pub fn note_saved(&mut self, saved: &Project, clean: bool) {
        if saved.revision < self.project.revision { return; }
        self.project.revision = self.project.revision.max(saved.revision);
        self.project.updated_at = saved.updated_at;
        if clean { self.dirty_since = None; }
    }

    pub fn save_if_due(&mut self, store: &ProjectStore, now: Instant) -> io::Result<bool> {
        if self.dirty_since.is_some_and(|since| now.duration_since(since) >= Duration::from_millis(400)) {
            store.save(&mut self.project)?;
            self.dirty_since = None;
            Ok(true)
        } else { Ok(false) }
    }

    pub fn flush(&mut self, store: &ProjectStore) -> io::Result<()> {
        if self.dirty_since.is_none() {
            return Ok(());
        }
        store.save(&mut self.project)?;
        self.dirty_since = None;
        Ok(())
    }

    fn insert_render(&mut self, slide_id: String, key: String, rendered: image::RgbaImage) {
        self.cache_order.retain(|id| id != &slide_id);
        self.cache_order.push(slide_id.clone());
        self.render_cache.insert(slide_id, CachedRender { key, bitmap: rendered });
        while self.cache_order.len() > RENDER_CACHE_LIMIT {
            let evicted = self.cache_order.remove(0);
            self.render_cache.remove(&evicted);
        }
    }

    pub fn cache_render(&mut self, slide_id: impl Into<String>, rendered: image::RgbaImage) {
        self.insert_render(slide_id.into(), String::new(), rendered);
    }

    /// Cache a render under its key so preview and export can reuse it only
    /// while the slide and its edits still match.
    pub fn cache_render_keyed(&mut self, slide_id: impl Into<String>, key: impl Into<String>, rendered: image::RgbaImage) {
        self.insert_render(slide_id.into(), key.into(), rendered);
    }

    pub fn rendered(&self, slide_id: &str) -> Option<&image::RgbaImage> {
        self.render_cache.get(slide_id).map(|entry| &entry.bitmap)
    }

    pub fn rendered_keyed(&self, slide_id: &str, key: &str) -> Option<&image::RgbaImage> {
        self.render_cache.get(slide_id).filter(|entry| entry.key == key).map(|entry| &entry.bitmap)
    }

    pub fn invalidate_render(&mut self, slide_id: &str) {
        self.render_cache.remove(slide_id);
        self.cache_order.retain(|id| id != slide_id);
    }

    pub fn invalidate_renders(&mut self) {
        self.render_cache.clear();
        self.cache_order.clear();
    }

    /// Keep a developed slide photo preview for format and crop changes.
    pub fn cache_photo_preview(&mut self, key: String, picture: Picture) {
        self.photo_previews.retain(|(existing, _)| existing != &key);
        self.photo_previews.push((key, picture));
        while self.photo_previews.len() > PHOTO_PREVIEW_LIMIT {
            self.photo_previews.remove(0);
        }
    }

    pub fn photo_preview(&self, key: &str) -> Option<Picture> {
        self.photo_previews
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, picture)| picture.clone())
    }

    pub fn cancel(&self) { self.cancelled.store(true, Ordering::Release); }

    pub fn is_cancelled(&self) -> bool { self.cancelled.load(Ordering::Acquire) }

    pub fn reset_cancel(&self) { self.cancelled.store(false, Ordering::Release); }
}

impl ProjectStore {
    pub fn new(root: impl Into<PathBuf>) -> Self { Self { root: root.into() } }

    pub fn user_default() -> Self {
        let root = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir).join("negs/carousels");
        Self::new(root)
    }

    pub fn root(&self) -> &Path { &self.root }
    pub fn project_dir(&self, id: &str) -> PathBuf { self.root.join(safe_id(id)) }

    /// Where a listed asset lives. Preview and export share this path, so
    /// "present" means the same thing in both.
    pub fn asset_path(&self, project: &Project, id: &str) -> PathBuf {
        self.project_dir(&project.id).join("assets").join(id)
    }

    /// A listed asset that opens as an image. An unlisted file is not an
    /// asset, so the preview cannot show one the export refuses.
    pub fn read_asset(&self, project: &Project, id: &str) -> Option<image::RgbaImage> {
        if !project.assets.iter().any(|listed| listed == id) {
            return None;
        }
        image::open(self.asset_path(project, id)).ok().map(|image| image.to_rgba8())
    }

    pub fn list(&self) -> io::Result<Vec<Project>> {
        let mut projects = Vec::new();
        if !self.root.exists() { return Ok(projects); }
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() { continue; }
            let dir = entry.path();
            let project = read_project(&dir.join("project.json"))
                .or_else(|_| read_project(&dir.join("project.json.bak")));
            if let Ok(project) = project { projects.push(project); }
        }
        projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.name.cmp(&b.name)));
        Ok(projects)
    }

    pub fn list_in_folder(&self, folder: Option<&str>) -> io::Result<Vec<Project>> {
        let projects = self.list()?;
        Ok(projects.into_iter().filter(|project| folder.is_none_or(|folder| project.folder_path == folder)).collect())
    }

    pub fn create_from_photos(&self, name: impl Into<String>, photos: &[PathBuf]) -> io::Result<Project> {
        let mut project = Project::new(name);
        for path in photos { project.slides.push(Slide::photo(path.clone())?); }
        self.save(&mut project)?;
        Ok(project)
    }

    pub fn rename(&self, project: &mut Project, name: impl Into<String>) -> io::Result<()> {
        project.name = name.into();
        self.save(project)
    }

    pub fn move_to_folder(&self, project: &mut Project, folder: &str) -> io::Result<()> {
        project.set_folder(folder)?;
        self.save(project)
    }

    pub fn delete(&self, project: &Project) -> io::Result<()> {
        fs::remove_dir_all(self.project_dir(&project.id))
    }

    pub fn save(&self, project: &mut Project) -> io::Result<()> {
        if project.schema != 1 { return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported carousel schema")); }
        let dir = self.project_dir(&project.id);
        fs::create_dir_all(dir.join("assets"))?;
        project.revision = project.revision.saturating_add(1);
        project.updated_at = unix_seconds();
        let path = dir.join("project.json");
        let tmp = dir.join(format!(".project.{}.tmp", new_id("save")));
        let bytes = serde_json::to_vec_pretty(project).map_err(io::Error::other)?;
        let written = (|| {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            // Never rotate an unreadable main file over the only good copy.
            if read_project(&path).is_ok() { fs::copy(&path, dir.join("project.json.bak"))?; }
            fs::rename(&tmp, &path)
        })();
        if written.is_err() { let _ = fs::remove_file(&tmp); }
        written
    }

    pub fn load(&self, id: &str) -> io::Result<(Project, Recovery)> {
        let dir = self.project_dir(id);
        let main = dir.join("project.json");
        match read_project(&main) {
            Ok(project) => Ok((project, Recovery::Main)),
            Err(main_error) => match read_project(&dir.join("project.json.bak")) {
                Ok(project) => Ok((project, Recovery::Backup)),
                Err(_) => Err(main_error),
            },
        }
    }

    pub fn duplicate(&self, source: &Project) -> io::Result<Project> {
        let mut duplicate = source.clone();
        let old = self.project_dir(&source.id);
        duplicate.id = new_id("project");
        duplicate.name = format!("{} Copy", source.name);
        duplicate.revision = 0;
        duplicate.created_at = unix_seconds();
        duplicate.updated_at = duplicate.created_at;
        for slide in &mut duplicate.slides {
            slide.id = new_id("slide");
            slide.layers = copied_layers(&slide.layers);
        }
        let new = self.project_dir(&duplicate.id);
        if old.join("assets").exists() { copy_tree(&old.join("assets"), &new.join("assets"))?; }
        self.save(&mut duplicate)?;
        Ok(duplicate)
    }

    pub fn add_asset(&self, project: &mut Project, source: &Path) -> io::Result<String> {
        let bytes = fs::read(source)?;
        let id = format!("{:x}", Sha256::digest(&bytes));
        let target = self.project_dir(&project.id).join("assets").join(&id);
        if !target.exists() {
            let Some(parent) = target.parent() else {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "asset path has no parent"));
            };
            fs::create_dir_all(parent)?;
            let tmp = target.with_file_name(format!(".{id}.{}.tmp", new_id("asset")));
            let written = (|| {
                let mut file = fs::File::create(&tmp)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                fs::rename(&tmp, &target)
            })();
            if written.is_err() { let _ = fs::remove_file(&tmp); }
            written?;
        }
        if !project.assets.contains(&id) { project.assets.push(id.clone()); }
        Ok(id)
    }
}

fn read_project(path: &Path) -> io::Result<Project> {
    let bytes = fs::read(path)?;
    let project: Project = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if project.schema != 1 { return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported carousel schema")); }
    Ok(project)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() { copy_tree(&entry.path(), &dest)?; }
        else { fs::copy(entry.path(), dest)?; }
    }
    Ok(())
}

fn safe_id(id: &str) -> &str { if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { id } else { "invalid-id" } }
fn white() -> String { "#ffffff".into() }
fn unix_seconds() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn new_id(kind: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{kind}-{:x}-{:x}-{:x}", unix_seconds(), std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    fn temp_store() -> ProjectStore {
        ProjectStore::new(std::env::temp_dir().join(format!("negs-social-{}-{}", std::process::id(), new_id("test"))))
    }

    #[test]
    fn a_slide_keeps_its_duplicate_variant() {
        let path = std::env::temp_dir().join(format!("negs-slide-variant-{}.png", std::process::id()));
        std::fs::write(&path, b"not an image").unwrap();
        let item = negs_library::Item::duplicate(&path, "v2");
        let slide = Slide::photo_item(&item).unwrap();
        assert_eq!(slide.source, SlideSource::Photo { path: path.clone(), size: 12, modified_ms: slide_modified(&path), variant: Some("v2".into()) });
        let json = serde_json::to_string(&slide).unwrap();
        let back: Slide = serde_json::from_str(&json).unwrap();
        assert_eq!(back.source, slide.source);
        let legacy: Slide = serde_json::from_str(r#"{"id":"s","name":"One","source":{"kind":"photo","path":"/p.jpg","size":0,"modified_ms":0}}"#).unwrap();
        assert_eq!(legacy.source, SlideSource::Photo { path: PathBuf::from("/p.jpg"), size: 0, modified_ms: 0, variant: None });
        let _ = std::fs::remove_file(&path);
    }

    fn slide_modified(path: &Path) -> u64 {
        std::fs::metadata(path).unwrap().modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
    }

    #[test]
    fn a_failed_flush_keeps_the_project_pending() {
        let root = std::env::temp_dir().join(format!("negs-social-file-{}-{}", std::process::id(), new_id("test")));
        fs::write(&root, b"not a folder").unwrap();
        let store = ProjectStore::new(&root);
        let mut session = SocialSession::new(Project::new("Trip"));
        session.mark_changed();
        assert!(session.flush(&store).is_err());
        assert!(session.pending(), "a failed save must keep the project pending");
        let _ = fs::remove_file(&root);
    }

    #[test]
    fn format_table_and_default_match_the_export_spec() {
        assert_eq!(SlideFormat::ALL.map(SlideFormat::pixels), [(1080,608),(1080,1350),(1080,1080),(1080,1440),(1080,1920),(1080,1920),(1080,1620),(1080,810),(1080,565)]);
        assert_eq!(SlideFormat::ALL.map(SlideFormat::title), ["Cover","Post","Square","Portrait","Story","TikTok","Pin","Landscape","Link"]);
        assert_eq!(Project::new("Trip").format, SlideFormat::Post);
        assert_eq!(SlideFormat::custom_for_photo(3, 2).pixels(), (1080, 720));
        assert_eq!(SlideFormat::Custom { height: 1 }.pixels(), (1080, 180));
    }

    #[test]
    fn a_missing_image_asset_is_named_not_skipped() {
        let project = Project::new("Trip");
        let mut slide = Slide::solid("One", "#ffffff");
        slide.layers.push(SlideLayer::Image(ImageLayer::centered("gone", SlideFormat::Post, (10, 10), 0)));
        assert_eq!(missing_assets(&project, &slide, |_| true), ["gone"]);
        let (rendered, missing) = render_slide_reporting(&project, &slide, None, &mut |_| None);
        assert_eq!(rendered.dimensions(), SlideFormat::Post.pixels(), "the rest still renders");
        assert_eq!(missing, ["gone"]);
        let logo = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
        let (_, read) = render_slide_reporting(&project, &slide, None, &mut |_| Some(logo.clone()));
        assert!(read.is_empty());
    }

    #[test]
    fn one_slide_exports_its_own_number() {
        let dir = std::env::temp_dir().join(format!("negs-social-single-{}-{}", std::process::id(), new_id("test")));
        let mut project = Project::new("Trip");
        project.slides.push(Slide::solid("One", "#ffffff"));
        project.slides.push(Slide::solid("Two", "#000000"));
        let bitmap = image::RgbaImage::from_pixel(4, 4, image::Rgba([9, 9, 9, 255]));
        let path = export_slide(&project, &dir, SlideExportFormat::Png, 1, |_| Ok(bitmap.clone())).unwrap();
        assert_eq!(path.file_name().and_then(|name| name.to_str()), Some("02-trip-two.png"));
        assert!(!dir.join("01-trip-one.png").exists(), "a single export writes one slide");
        assert_eq!(image::open(&path).unwrap().dimensions(), (4, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_social_export_file_is_the_named_size() {
        let dir = std::env::temp_dir().join(format!("negs-social-write-{}-{}", std::process::id(), new_id("test")));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.png");
        let destination = dir.join("frame.jpg");
        image::RgbImage::from_pixel(60, 40, image::Rgb([180, 40, 30])).save(&source).unwrap();
        compose_export(&source, &destination, SlideFormat::Square, 90).unwrap();
        let written = image::open(&destination).unwrap();
        assert_eq!((written.width(), written.height()), (1080, 1080));
        assert!(source.exists(), "the developed temporary is the caller's to remove");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_names_are_safe_and_only_owned_outputs_are_retired() {
        assert_eq!(safe_filename("Hello, World!"), "hello-world");
        assert_eq!(safe_filename("世界"), "slide");
        assert_eq!(export_stem(0, "My Trip", "Slide One"), "01-my-trip-slide-one");
        assert_eq!(export_stem(100, "Trip", "Slide"), "101-trip-slide");
        let store = temp_store();
        let folder = store.root().join("out");
        let mut project = Project::new("Trip");
        project.caption = "Cap".into();
        project.slides = ["One", "Two"].into_iter().map(|name| Slide::solid(name, "#ffffff")).collect();
        let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        export_project(&project, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone())).unwrap();
        assert!(folder.join("02-trip-two.png").exists());
        assert!(folder.join("captions.txt").exists());
        fs::write(folder.join("03-trip-old.tif"), b"unrelated").unwrap();
        fs::write(folder.join("01-trip-one-2.png"), b"unrelated copy").unwrap();
        project.slides.truncate(1);
        project.caption.clear();
        export_project(&project, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone())).unwrap();
        assert!(!folder.join("02-trip-two.png").exists(), "owned stale slide retired");
        assert!(!folder.join("captions.txt").exists(), "owned caption retired");
        assert_eq!(fs::read(folder.join("03-trip-old.tif")).unwrap(), b"unrelated");
        assert_eq!(fs::read(folder.join("01-trip-one-2.png")).unwrap(), b"unrelated copy");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn unowned_outputs_are_preserved_and_reported_before_rendering() {
        let store = temp_store();
        let folder = store.root().join("out");
        fs::create_dir_all(&folder).unwrap();
        let mut project = Project::new("Trip");
        project.caption = "Cap".into();
        project.slides.push(Slide::solid("One", "#ffffff"));
        fs::write(folder.join("01-trip-one.png"), b"unrelated").unwrap();
        fs::write(folder.join("captions.txt"), b"unrelated captions").unwrap();
        let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        let rendered = std::cell::Cell::new(0);
        let result = export_project(&project, &folder, SlideExportFormat::Png, || false, |_| {
            rendered.set(rendered.get() + 1);
            Ok(bitmap.clone())
        });
        assert!(result.is_err());
        assert_eq!(rendered.get(), 0, "collision checked before rendering");
        assert_eq!(fs::read(folder.join("01-trip-one.png")).unwrap(), b"unrelated");
        assert_eq!(fs::read(folder.join("captions.txt")).unwrap(), b"unrelated captions");
        fs::remove_file(folder.join("01-trip-one.png")).unwrap();
        let result = export_project(&project, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone()));
        assert!(result.is_err(), "unowned captions are a collision too");
        assert_eq!(rendered.get(), 0);
        assert_eq!(fs::read(folder.join("captions.txt")).unwrap(), b"unrelated captions");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn two_projects_with_the_same_name_do_not_replace_each_other() {
        let store = temp_store();
        let folder = store.root().join("out");
        let mut first = Project::new("Trip");
        first.slides.push(Slide::solid("One", "#ffffff"));
        let mut second = Project::new("Trip");
        second.slides.push(Slide::solid("One", "#000000"));
        let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        export_project(&first, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone())).unwrap();
        let before = fs::read(folder.join("01-trip-one.png")).unwrap();
        let result = export_project(&second, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone()));
        assert!(result.is_err());
        assert_eq!(fs::read(folder.join("01-trip-one.png")).unwrap(), before);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn photo_fills_the_frame_by_cropping_inside_and_preview_is_a_downscale() {
        let background = image::Rgba([0, 0, 255, 255]);
        // 3×2 with blue side columns, red centre: a 9:16 frame crops to the centre column.
        let source = image::RgbaImage::from_fn(3, 2, |x, _| if x == 1 { image::Rgba([255, 0, 0, 255]) } else { background });
        let rendered = compose_photo(&source, SlideFormat::Post, background);
        assert_eq!(rendered.dimensions(), (1080, 1350));
        assert_eq!(rendered.get_pixel(0, 0), &image::Rgba([255, 0, 0, 255]));
        assert_eq!(rendered.get_pixel(540, 675), &image::Rgba([255, 0, 0, 255]));
        let preview = preview_bitmap(&rendered, 270, 338);
        assert_eq!(preview.dimensions(), (270, 338));
    }

    #[test]
    fn slide_render_fits_the_photo_and_fills_a_solid() {
        let project = Project::new("Trip");
        let photo_slide = Slide {
            id: "photo".into(), format: None, name: "Photo".into(),
            source: SlideSource::Photo { path: PathBuf::from("photo.jpg"), size: 0, modified_ms: 0, variant: None },
            background: "#0000ff".into(), layers: Vec::new(),
        };
        let photo = image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]));
        let rendered = render_slide(&project, &photo_slide, Some(&photo), &mut |_| None);
        assert_eq!(rendered.dimensions(), (1080, 1350));
        assert_eq!(rendered.get_pixel(0, 0), &image::Rgba([255, 0, 0, 255]));
        assert_eq!(rendered.get_pixel(540, 675), &image::Rgba([255, 0, 0, 255]));

        let solid = Slide::solid("Solid", "#00ff00");
        let rendered = render_slide(&project, &solid, None, &mut |_| None);
        assert_eq!(rendered.get_pixel(0, 0), &image::Rgba([0, 255, 0, 255]));
    }

    #[test]
    fn image_layer_composites_crop_frame_and_opacity() {
        let mut canvas = image::RgbaImage::new(4, 4);
        let source = image::RgbaImage::from_fn(2, 1, |x, _| if x == 0 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) });
        let layer = ImageLayer {
            id: "logo".into(), asset_id: "asset".into(),
            frame: Frame { x: 0.0, y: 0.0, width: 0.5, height: 0.5 },
            crop: AssetCrop { x: 0.5, y: 0.0, width: 0.5, height: 1.0 },
            rotation: 0.0, opacity: 0.5, z: 0,
        };
        compose_image_layer(&mut canvas, &layer, &source);
        assert_eq!(canvas.get_pixel(0, 0), &image::Rgba([0, 0, 255, 128]));
        assert_eq!(canvas.get_pixel(3, 3), &image::Rgba([0, 0, 0, 0]));
    }

    #[test]
    fn centered_image_layer_preserves_asset_aspect_inside_slide() {
        let layer = ImageLayer::centered("logo", SlideFormat::Post, (2, 1), 4);
        let source_aspect = 2.0;
        let frame_aspect = layer.frame.width * 1080.0 / (layer.frame.height * 1350.0);
        assert!((frame_aspect - source_aspect).abs() < 1e-6);
        assert_eq!(layer.z, 4);
        assert_eq!(layer.crop, AssetCrop { x: 0.0, y: 0.0, width: 1.0, height: 1.0 });
    }

    #[test]
    fn export_encoders_replace_their_own_files_and_write_captions() {
        let store = temp_store();
        let folder = store.root().join("out");
        let bitmap = image::RgbaImage::from_pixel(2, 2, image::Rgba([12, 34, 56, 255]));
        for format in [SlideExportFormat::Png, SlideExportFormat::Jpeg, SlideExportFormat::Tiff] {
            let first = write_bitmap_atomic(&folder, "01-trip-one", format, &bitmap).unwrap();
            let second = write_bitmap_atomic(&folder, "01-trip-one", format, &bitmap).unwrap();
            assert_eq!(first, second);
            assert_eq!(image::open(&first).unwrap().to_rgba8().dimensions(), (2, 2));
            assert!(!folder.join(format!("01-trip-one-2.{}", match format { SlideExportFormat::Png => "png", SlideExportFormat::Jpeg => "jpg", SlideExportFormat::Tiff => "tif" })).exists());
        }
        let mut project = Project::new("Trip");
        project.caption = "A caption".into();
        write_captions_atomic(&folder, &project).unwrap();
        assert_eq!(fs::read_to_string(folder.join("captions.txt")).unwrap(), "01-trip\nA caption\n");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn re_export_replaces_the_same_files() {
        let store = temp_store();
        let folder = store.root().join("out");
        let mut project = Project::new("Trip");
        project.slides.push(Slide::solid("One", "#ffffff"));
        let bitmap = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
        let first = export_slide(&project, &folder, SlideExportFormat::Png, 0, |_| Ok(bitmap.clone())).unwrap();
        let second = export_slide(&project, &folder, SlideExportFormat::Png, 0, |_| Ok(bitmap.clone())).unwrap();
        assert_eq!(first, second);
        assert!(!folder.join("01-trip-one-2.png").exists());
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn full_export_preserves_unowned_duplicate_looking_copies() {
        let store = temp_store();
        let folder = store.root().join("out");
        let mut project = Project::new("Trip");
        project.slides.push(Slide::solid("One", "#ffffff"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("01-trip-one-2.png"), b"old").unwrap();
        let bitmap = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
        export_project(&project, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone())).unwrap();
        assert_eq!(fs::read(folder.join("01-trip-one-2.png")).unwrap(), b"old");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn cancelled_reexport_preserves_earlier_owned_outputs() {
        let store = temp_store();
        let folder = store.root().join("out");
        let mut project = Project::new("Trip");
        project.slides = ["First", "Second", "Third"]
            .into_iter()
            .map(|name| Slide::solid(name, "#ffffff"))
            .collect();
        let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        export_project(&project, &folder, SlideExportFormat::Png, || false, |_| Ok(bitmap.clone())).unwrap();
        let second = fs::read(folder.join("02-trip-second.png")).unwrap();
        let third = fs::read(folder.join("03-trip-third.png")).unwrap();
        let rendered = std::cell::Cell::new(0);
        let report = export_project(&project, &folder, SlideExportFormat::Png, || rendered.get() == 1, |_| {
            rendered.set(rendered.get() + 1);
            Ok(bitmap.clone())
        }).unwrap();
        assert!(report.cancelled);
        assert_eq!(fs::read(folder.join("02-trip-second.png")).unwrap(), second);
        assert_eq!(fs::read(folder.join("03-trip-third.png")).unwrap(), third);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn project_export_preserves_order_and_keeps_completed_files_when_cancelled() {
        let store = temp_store();
        let folder = store.root().join("out");
        let mut project = Project::new("Trip");
        project.slides = ["First", "Second", "Third"]
            .into_iter()
            .map(|name| Slide::solid(name, "#ffffff"))
            .collect();
        let mut calls = Vec::new();
        let rendered = std::cell::Cell::new(0);
        let bitmap = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        let report = export_project(
            &project,
            &folder,
            SlideExportFormat::Png,
            || rendered.get() == 2,
            |slide| {
                calls.push(slide.name.clone());
                rendered.set(rendered.get() + 1);
                Ok(bitmap.clone())
            },
        )
        .unwrap();
        assert_eq!(calls, ["First", "Second"]);
        assert!(report.cancelled);
        assert_eq!(report.files.len(), 2);
        assert!(report.files[0].file_name().unwrap().to_string_lossy().starts_with("01-trip-first"));
        assert!(report.files[1].file_name().unwrap().to_string_lossy().starts_with("02-trip-second"));
        assert!(!folder.join("captions.txt").exists());
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn store_round_trips_and_recovers_the_backup() {
        let store = temp_store();
        let mut project = Project::new("Trip");
        store.save(&mut project).unwrap();
        assert_eq!(store.load(&project.id).unwrap(), (project.clone(), Recovery::Main));
        project.caption = "Second save".into();
        store.save(&mut project).unwrap();
        assert_eq!(project.revision, 2);
        fs::write(store.project_dir(&project.id).join("project.json"), b"broken").unwrap();
        let (mut loaded, recovery) = store.load(&project.id).unwrap();
        assert_eq!(recovery, Recovery::Backup);
        assert_eq!(loaded.caption, "");
        assert_eq!(store.list().unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec![project.id.as_str()]);
        // Saving the recovered copy must keep the good backup for a later failure.
        loaded.caption = "Recovered again".into();
        store.save(&mut loaded).unwrap();
        fs::write(store.project_dir(&project.id).join("project.json"), b"broken again").unwrap();
        let (again, recovery) = store.load(&project.id).unwrap();
        assert_eq!(recovery, Recovery::Backup);
        assert_eq!(again.caption, "");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn duplicate_has_new_ids_and_isolated_assets() {
        let store = temp_store();
        let mut project = Project::new("Trip");
        project.slides.push(Slide { id: new_id("slide"), format: None, name: "One".into(), source: SlideSource::Solid { color: "#fff".into() }, background: white(), layers: vec![SlideLayer::Image(ImageLayer { id: "image-original".into(), asset_id: "logo".into(), frame: Frame { x: 0.0, y: 0.0, width: 1.0, height: 1.0 }, crop: AssetCrop { x: 0.0, y: 0.0, width: 1.0, height: 1.0 }, rotation: 0.0, opacity: 1.0, z: 0 })] });
        store.save(&mut project).unwrap();
        let asset = store.project_dir(&project.id).join("assets/logo.png");
        fs::write(&asset, b"asset").unwrap();
        let duplicate = store.duplicate(&project).unwrap();
        assert_ne!(duplicate.id, project.id);
        assert_ne!(duplicate.slides[0].id, project.slides[0].id);
        let SlideLayer::Image(original_layer) = &project.slides[0].layers[0] else { panic!("original image layer expected") };
        let SlideLayer::Image(duplicate_layer) = &duplicate.slides[0].layers[0] else { panic!("duplicated image layer expected") };
        assert_ne!(duplicate_layer.id, original_layer.id);
        assert_eq!(fs::read(store.project_dir(&duplicate.id).join("assets/logo.png")).unwrap(), b"asset");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn assets_are_reused_by_content() {
        let store = temp_store();
        let mut project = Project::new("Trip");
        let input = store.root().join("logo.png");
        fs::create_dir_all(store.root()).unwrap();
        fs::write(&input, b"same bytes").unwrap();
        let first = store.add_asset(&mut project, &input).unwrap();
        let second = store.add_asset(&mut project, &input).unwrap();
        assert_eq!(first, second);
        assert_eq!(project.assets, [first]);
        assert_eq!(fs::read(store.project_dir(&project.id).join("assets").join(second)).unwrap(), b"same bytes");
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn project_library_moves_and_filters_two_level_folders() {
        let store = temp_store();
        let mut project = Project::new("Trip");
        store.save(&mut project).unwrap();
        store.move_to_folder(&mut project, "Client/Account").unwrap();
        assert_eq!(project.folder_path, "Client/Account");
        let mut other = Project::new("Other");
        store.save(&mut other).unwrap();
        store.move_to_folder(&mut other, "Client/Other").unwrap();
        assert_eq!(store.list_in_folder(Some("Client/Account")).unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [project.id.as_str()]);
        assert_eq!(store.list_in_folder(None).unwrap().len(), 2);
        assert!(store.move_to_folder(&mut project, "a/b/c").is_err());
        store.rename(&mut project, "Weekend").unwrap();
        assert_eq!(store.list_in_folder(Some("Client/Account")).unwrap()[0].name, "Weekend");
        store.delete(&project).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn session_debounces_and_flushes_changes() {
        let store = temp_store();
        let mut session = SocialSession::new(Project::new("Trip"));
        let start = Instant::now();
        session.dirty_since = Some(start);
        assert!(!session.save_if_due(&store, start + Duration::from_millis(399)).unwrap());
        assert!(session.save_if_due(&store, start + Duration::from_millis(400)).unwrap());
        session.mark_changed();
        session.flush(&store).unwrap();
        assert_eq!(session.project.revision, 2);
        let _ = fs::remove_dir_all(store.root());
    }

    #[test]
    fn session_caches_and_invalidates_render_and_can_cancel() {
        let mut session = SocialSession::new(Project::new("Trip"));
        session.cache_render("slide-1", image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 4])));
        assert_eq!(session.rendered("slide-1").unwrap().get_pixel(0, 0), &image::Rgba([1, 2, 3, 4]));
        session.invalidate_render("slide-1");
        assert!(session.rendered("slide-1").is_none());
        session.cancel();
        assert!(session.is_cancelled());
        session.reset_cancel();
        assert!(!session.is_cancelled());
    }

    #[test]
    fn render_key_changes_with_edits_format_and_slide_layout() {
        let mut project = Project::new("Trip");
        let mut slide = Slide::solid("One", "#ffffff");
        let state = crate::state::EditState::default();
        let key = slide_render_key(&project, &slide, Some(&state));
        assert_eq!(key, slide_render_key(&project, &slide, Some(&state)));
        let mut edited = state.clone();
        edited.film = "kodak_portra_400".into();
        assert_ne!(key, slide_render_key(&project, &slide, Some(&edited)));
        project.format = SlideFormat::Story;
        assert_ne!(key, slide_render_key(&project, &slide, Some(&state)));
        slide.background = "#000000".into();
        assert_ne!(key, slide_render_key(&project, &slide, Some(&state)));
    }

    #[test]
    fn keyed_render_cache_matches_keys_and_evicts_oldest_entries() {
        let mut session = SocialSession::new(Project::new("Trip"));
        let bitmap = |v: u8| image::RgbaImage::from_pixel(1, 1, image::Rgba([v, v, v, 255]));
        session.cache_render_keyed("one", "k1", bitmap(1));
        assert!(session.rendered_keyed("one", "k1").is_some());
        assert!(session.rendered_keyed("one", "other").is_none());
        for (id, key) in [("two", "k2"), ("three", "k3"), ("four", "k4")] {
            session.cache_render_keyed(id, key, bitmap(2));
        }
        assert!(session.rendered_keyed("one", "k1").is_none(), "oldest entry evicted");
        assert!(session.rendered_keyed("two", "k2").is_some());
        assert!(session.rendered_keyed("four", "k4").is_some());
        session.cache_render_keyed("one", "k5", bitmap(3));
        assert!(session.rendered_keyed("two", "k2").is_none(), "new entry evicts the next oldest");
    }

    #[test]
    fn project_history_is_bounded_and_keeps_redo_state() {
        let mut history = ProjectHistory::default();
        let mut project = Project::new("0");
        history.record(&project);
        for i in 1..=ProjectHistory::LIMIT + 1 {
            project.name = i.to_string();
            history.record(&project);
        }
        assert_eq!(history.states.len(), ProjectHistory::LIMIT);
        assert_eq!(history.undo().unwrap().name, ProjectHistory::LIMIT.to_string());
        assert_eq!(history.redo().unwrap().name, (ProjectHistory::LIMIT + 1).to_string());
    }

    #[test]
    fn pasted_image_layers_get_new_ids() {
        let layer = SlideLayer::Image(ImageLayer { id: "old".into(), asset_id: "a".into(), frame: Frame { x:0.0, y:0.0, width:1.0, height:1.0 }, crop: AssetCrop { x:0.0, y:0.0, width:1.0, height:1.0 }, rotation:0.0, opacity:1.0, z:0 });
        let copied = copied_layers(&[layer.clone()]);
        let SlideLayer::Image(copied) = &copied[0] else { panic!("image layer expected") };
        assert_ne!(copied.id, "old");
        assert_eq!(copied.asset_id, "a");
    }

    #[test]
    fn folder_paths_stay_two_safe_levels() {
        let mut project = Project::new("Trip");
        project.set_folder("Client/Account").unwrap();
        assert_eq!(project.folder_path, "Client/Account");
        assert!(project.set_folder("a/b/c").is_err());
        assert!(project.set_folder("../x").is_err());
        assert_eq!(project.folder_path, "Client/Account");
    }

    #[test]
    fn unsupported_notice_counts_text_and_video_and_keeps_them() {
        let mut project = Project::new("Trip");
        let text = SlideLayer::Text(TextLayer { id:"text-1".into(), frame:Frame{x:0.1,y:0.2,width:0.8,height:0.2}, text:"Hello".into(), font:FontRef::Bundled{family:"TikTok Sans".into()}, weight:700, size:48.0, color:"#ffffff".into(), align:TextAlign::Center, rotation:0.0, opacity:1.0, style:TextStyle::Boxed, outline_width:0.0, box_shape:TextBoxShape::Lines, box_background:"#000000".into(), line_height:1.0, letter_spacing:0.0 });
        project.slides.push(Slide { id:"slide-1".into(), format:None, name:"One".into(), source:SlideSource::Solid{color:"#ffffff".into()}, background:white(), layers:vec![text] });
        let mut video = Slide::solid("Two", "#000000");
        video.source = SlideSource::Video { path: std::path::PathBuf::from("/v.mp4"), duration_ms: 1000 };
        project.slides.push(video);
        let notice = project.unsupported_notice().unwrap();
        assert!(notice.contains("1 text layer"));
        assert!(notice.contains("1 video slide"));
        assert_eq!(project.slides.len(), 2);
    }

    #[test]
    fn typed_text_and_image_layers_round_trip_without_a_second_photo_crop() {
        let mut project = Project::new("Trip");
        let text = SlideLayer::Text(TextLayer { id:"text-1".into(), frame:Frame{x:0.1,y:0.2,width:0.8,height:0.2}, text:"Hello".into(), font:FontRef::Bundled{family:"TikTok Sans".into()}, weight:700, size:48.0, color:"#ffffff".into(), align:TextAlign::Center, rotation:0.0, opacity:1.0, style:TextStyle::Boxed, outline_width:0.0, box_shape:TextBoxShape::Lines, box_background:"#000000".into(), line_height:1.0, letter_spacing:0.0 });
        let image = SlideLayer::Image(ImageLayer { id:"image-1".into(), asset_id:"abc".into(), frame:Frame{x:0.0,y:0.0,width:1.0,height:1.0}, crop:AssetCrop{x:0.0,y:0.0,width:1.0,height:1.0}, rotation:0.0, opacity:1.0, z:1 });
        project.slides.push(Slide { id:"slide-1".into(), format:Some(SlideFormat::Story), name:"One".into(), source:SlideSource::Solid{color:"#ffffff".into()}, background:white(), layers:vec![text,image] });
        let json = serde_json::to_string(&project).unwrap();
        let decoded: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, project);
        assert!(!json.contains("photo_crop"));
    }
}
