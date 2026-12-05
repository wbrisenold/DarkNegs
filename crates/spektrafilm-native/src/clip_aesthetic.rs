//! Facet's CLIP prompt-axis aesthetic input, measured on this machine.
//!
//! `negs_cull::aesthetic` owns the score: the axis is the mean positive prompt
//! embedding minus the mean negative one, and a photograph's value is the
//! cosine between its image embedding and that axis, rescaled to 0–10. What the
//! crate deliberately does not own is the model, so this module supplies it
//! with a CLIP ViT-B/32 encoder — the same architecture and QuickGELU activation
//! Facet's OpenCLIP aesthetic runs on.
//!
//! The weights are fetched once, on first use, into a cache directory, then
//! read mmapped. Nothing is vendored and no build ever needs the network. If
//! the cache, the network or the model is unavailable, the caller keeps Facet's
//! neutral default and the cull pass still completes — this input is never a
//! reason to fail a frame.
//!
//! Facet's own 0–10 mapping stretches the whole −1…1 cosine range, so real
//! frames land together near 5 and the scorer's largest weight barely ranks
//! them. The cosine is therefore calibrated per library: each catalog keeps a
//! running distribution of its own frames, and new photographs score against
//! it once the library has enough to describe itself.

use anyhow::{Context, Result, anyhow, ensure};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::clip::{ClipConfig, ClipModel};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};

/// Facet's aesthetic encoder, as an HF-format CLIP ViT-B/32 checkpoint.
/// OpenCLIP's LAION weights are the family Facet's analyzer documents; the
/// architecture and activation match `ClipConfig::vit_base_patch32`.
const MODEL_URL: &str =
    "https://huggingface.co/laion/CLIP-ViT-B-32-laion2B-s34B-b79K/resolve/main";
const WEIGHTS: &str = "model.safetensors";
const TOKENIZER: &str = "tokenizer.json";
const AXIS_CACHE: &str = "prompt-axis-vit-b-32-laion2b.json";

/// CLIP's input resolution and preprocessing constants.
const IMAGE_SIZE: usize = 224;
const MEAN: [f32; 3] = [0.481_454_7, 0.457_827_5, 0.408_210_7];
const STD: [f32; 3] = [0.268_629_5, 0.261_302_6, 0.275_777_1];

/// CLIP's fixed context length; shorter prompts pad with the end token.
const CONTEXT: usize = 77;
const PAD_TOKEN: &str = "<|endoftext|>";

/// Whether the CLIP input is enabled. `NEGS_CLIP_AESTHETIC=0` turns it off
/// without a rebuild, for offline or metered machines.
pub fn enabled() -> bool {
    std::env::var("NEGS_CLIP_AESTHETIC").map(|value| value != "0").unwrap_or(true)
}

/// One frame's aesthetic value, on two scales.
#[derive(Debug, Clone, Copy)]
pub struct Aesthetic {
    /// Facet's own mapping, `(cosine + 1) * 5`: 0–10, but CLIP image–text
    /// cosines live in a narrow band, so real frames cluster near 5.
    pub raw: f64,
    /// The same value through the calibration below: still monotone, spread
    /// over 0–10 so the score's largest weight block can do its job.
    pub calibrated: f64,
    /// The map this frame was scored with.
    pub calibration: Calibration,
}

/// Calibration measured on 2026-12-04 over 40 frames: the five `web/sample`
/// DNGs and seven variants of each (blur, exposure, crop, low resolution).
/// Cosine mean 0.045, standard deviation 0.056, deciles −0.037 and +0.099.
///
/// Facet maps a cosine to 0–10 by stretching the whole −1…1 range, which leaves
/// photographs packed around 5: the aesthetic weight — the largest in every
/// category — then contributes almost nothing to the ranking. This logistic
/// re-centres that band on 5 and gives one corpus standard deviation, rounded
/// to 0.06, the half-width of the useful range. It is monotone, so the order of
/// photographs does not change; only how far apart their scores sit.
const CALIBRATION_CENTER: f64 = 0.045;
const CALIBRATION_SPREAD: f64 = 0.060;

/// Photographs a library needs before its own distribution replaces the
/// reference one above.
const LIBRARY_MIN_FRAMES: u64 = 24;
/// Bounds on a derived map: a library of near-identical frames must not turn a
/// hundredth of a cosine into the whole 0–10 range, nor a very mixed library
/// flatten it.
const SPREAD_RANGE: (f64, f64) = (0.020, 0.120);
/// Bounds on the centre, wide enough for any real CLIP cosine.
const CENTER_RANGE: (f64, f64) = (-0.050, 0.150);

fn calibrate_with(cosine: f64, center: f64, spread: f64) -> f64 {
    10.0 / (1.0 + (-(cosine - center) / spread).exp())
}

fn clamp(value: f64, (low, high): (f64, f64)) -> f64 {
    value.clamp(low, high)
}

/// Where a frame's map came from.
#[derive(Debug, Clone, Copy)]
pub struct Calibration {
    pub center: f64,
    pub spread: f64,
    /// Frames the library had accumulated when the map was frozen.
    pub frames: u64,
    /// True once the map is the library's own, false while it is still the
    /// reference corpus's.
    pub library: bool,
}

/// One library's aesthetic distribution, accumulated across cull sessions.
///
/// The map is frozen when the library is first used in a process: every frame
/// of one cull must be scored with the same map, or the batch re-ranks itself
/// as it runs. Frames seen during the session only update what the next session
/// starts from, so new photographs score against the library's own range once
/// it has enough of them, while earlier scores keep the map they were scored
/// with until the library is re-analyzed.
#[derive(serde::Serialize, serde::Deserialize)]
struct LibraryStats {
    #[serde(default)]
    key: String,
    frames: u64,
    mean: f64,
    m2: f64,
    center: f64,
    spread: f64,
}

impl Default for LibraryStats {
    fn default() -> Self {
        Self {
            key: String::new(),
            frames: 0,
            mean: 0.0,
            m2: 0.0,
            center: CALIBRATION_CENTER,
            spread: CALIBRATION_SPREAD,
        }
    }
}

struct LibraryCalibration {
    path: Option<PathBuf>,
    stats: LibraryStats,
    frozen: (f64, f64),
}

impl LibraryCalibration {
    fn open(key: &str) -> Self {
        let path = calibration_path(key);
        let stats = path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<LibraryStats>(&text).ok())
            .filter(|stats| stats.key.is_empty() || stats.key == key)
            .unwrap_or_else(|| LibraryStats { key: key.to_owned(), ..LibraryStats::default() });
        let frozen = if stats.frames >= LIBRARY_MIN_FRAMES {
            (clamp(stats.center, CENTER_RANGE), clamp(stats.spread, SPREAD_RANGE))
        } else {
            (CALIBRATION_CENTER, CALIBRATION_SPREAD)
        };
        Self { path, stats, frozen }
    }

    /// One frame into the running mean and variance (Welford), then the map the
    /// next session starts from.
    fn observe(&mut self, cosine: f64) {
        let stats = &mut self.stats;
        stats.frames += 1;
        let delta = cosine - stats.mean;
        stats.mean += delta / stats.frames as f64;
        stats.m2 += delta * (cosine - stats.mean);
        let variance = if stats.frames > 1 {
            stats.m2 / (stats.frames - 1) as f64
        } else {
            0.0
        };
        stats.center = clamp(stats.mean, CENTER_RANGE);
        stats.spread = clamp(variance.max(0.0).sqrt(), SPREAD_RANGE);

        let Some(path) = &self.path else { return };
        let Ok(text) = serde_json::to_string(&self.stats) else { return };
        let Some(parent) = path.parent() else { return };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let partial = path.with_extension("json.part");
        if std::fs::write(&partial, text).is_ok() {
            let _ = std::fs::rename(&partial, path);
        }
    }
}

static LIBRARIES: LazyLock<Mutex<HashMap<String, LibraryCalibration>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The library's frozen map, then records the frame for the next session.
fn library_calibration(key: &str, cosine: f64) -> Calibration {
    let mut libraries = LIBRARIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = libraries
        .entry(key.to_owned())
        .or_insert_with(|| LibraryCalibration::open(key));
    let calibration = Calibration {
        center: entry.frozen.0,
        spread: entry.frozen.1,
        frames: entry.stats.frames,
        library: entry.stats.frames >= LIBRARY_MIN_FRAMES,
    };
    entry.observe(cosine);
    calibration
}

/// `calibration/<fnv of the library key>.json`, beside the model. Hashed so a
/// path containing slashes cannot escape the cache directory.
fn calibration_path(key: &str) -> Option<PathBuf> {
    let dir = cache_dir().ok()?.join("calibration");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(dir.join(format!("{hash:016x}.json")))
}

/// Facet's aesthetic value for one RGB8 frame, or `None` when the model is
/// unavailable. `library` identifies the catalog the frame belongs to; without
/// it the reference corpus map applies.
pub fn score(
    rgb: &[u8],
    width: usize,
    height: usize,
    library: Option<&str>,
) -> Option<Aesthetic> {
    if !enabled() {
        return None;
    }
    let runtime = runtime()?;
    let pixels = preprocess(rgb, width, height).ok()?;
    let tensor = Tensor::from_vec(pixels, (1, 3, IMAGE_SIZE, IMAGE_SIZE), &Device::Cpu).ok()?;
    let features = runtime.clip.get_image_features(&tensor).ok()?;
    let mut embedding: Vec<f32> = features.squeeze(0).ok()?.to_vec1().ok()?;
    normalize(&mut embedding).ok()?;
    // Both sides are unit vectors, so the dot product is the cosine
    // `score_embedding` reads. Kept here rather than taken from its 0–10
    // output so the calibration stays in cosine space.
    let cosine: f32 = embedding
        .iter()
        .zip(&runtime.axis)
        .map(|(image, axis)| image * axis)
        .sum();
    let cosine = f64::from(cosine.clamp(-1.0, 1.0));
    let calibration = match library.filter(|key| !key.is_empty()) {
        Some(key) => library_calibration(key, cosine),
        None => Calibration {
            center: CALIBRATION_CENTER,
            spread: CALIBRATION_SPREAD,
            frames: 0,
            library: false,
        },
    };
    Some(Aesthetic {
        raw: (cosine + 1.0) * 5.0,
        calibrated: calibrate_with(cosine, calibration.center, calibration.spread),
        calibration,
    })
}

struct Runtime {
    clip: ClipModel,
    /// The prompt axis, or the empty vector when the text half could not run.
    axis: Vec<f32>,
}

static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();

fn runtime() -> Option<&'static Runtime> {
    RUNTIME
        .get_or_init(|| match Runtime::load() {
            Ok(runtime) if !runtime.axis.is_empty() => Some(runtime),
            Ok(_) => None,
            Err(error) => {
                eprintln!("clip aesthetic: unavailable, keeping Facet's default ({error:#})");
                None
            }
        })
        .as_ref()
}

impl Runtime {
    fn load() -> Result<Self> {
        let dir = cache_dir()?;
        // A truncated download or a placeholder is re-fetched, not loaded.
        let weights = fetch(&dir, WEIGHTS, 500_000_000)?;
        let tokenizer_path = fetch(&dir, TOKENIZER, 1_000_000)?;

        let device = Device::Cpu;
        let builder = unsafe {
            VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, &device)?
        };
        let clip = ClipModel::new(builder, &ClipConfig::vit_base_patch32())?;
        let axis = match cached_axis(&dir)? {
            Some(axis) => axis,
            None => {
                let tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path)
                    .map_err(|error| anyhow!("Reading {}: {error}", tokenizer_path.display()))?;
                let axis = build_axis(&clip, &tokenizer, &device)?;
                // Cached so later processes skip the text encoder entirely.
                let cached = AxisCache { prompts: prompt_signature(), axis: axis.clone() };
                if let Ok(text) = serde_json::to_string(&cached) {
                    let _ = std::fs::write(dir.join(AXIS_CACHE), text);
                }
                axis
            }
        };
        Ok(Self { clip, axis })
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct AxisCache {
    /// FNV of the prompts, so an edited prompt list rebuilds the axis.
    prompts: u64,
    axis: Vec<f32>,
}

fn cached_axis(dir: &Path) -> Result<Option<Vec<f32>>> {
    let path = dir.join(AXIS_CACHE);
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
    let Ok(cache) = serde_json::from_str::<AxisCache>(&text) else { return Ok(None) };
    if cache.prompts != prompt_signature() || cache.axis.len() != 512 {
        return Ok(None);
    }
    Ok(Some(cache.axis))
}

fn prompt_signature() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prompts = negs_cull::aesthetic::POSITIVE_PROMPTS
        .iter()
        .chain(negs_cull::aesthetic::NEGATIVE_PROMPTS.iter());
    for prompt in prompts {
        for byte in prompt.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// `build_aesthetic_axis` over CLIP text embeddings of Facet's prompts.
fn build_axis(
    clip: &ClipModel,
    tokenizer: &tokenizers::Tokenizer,
    device: &Device,
) -> Result<Vec<f32>> {
    let pad = tokenizer
        .get_vocab(true)
        .get(PAD_TOKEN)
        .copied()
        .unwrap_or(49_407);
    let prompts: Vec<&str> = negs_cull::aesthetic::POSITIVE_PROMPTS
        .iter()
        .chain(negs_cull::aesthetic::NEGATIVE_PROMPTS.iter())
        .copied()
        .collect();

    let mut ids = Vec::with_capacity(prompts.len() * CONTEXT);
    for prompt in &prompts {
        let encoding = tokenizer
            .encode(*prompt, true)
            .map_err(|error| anyhow!("Tokenizing {prompt:?}: {error}"))?;
        let mut row: Vec<u32> = encoding.get_ids().iter().take(CONTEXT).copied().collect();
        row.resize(CONTEXT, pad);
        ids.extend_from_slice(&row);
    }

    let input = Tensor::from_vec(ids, (prompts.len(), CONTEXT), device)?;
    let features = clip.get_text_features(&input)?;
    let mut rows: Vec<Vec<f32>> = features.to_vec2()?;
    for row in &mut rows {
        normalize(row)?;
    }
    let (positive, negative) = rows.split_at(negs_cull::aesthetic::POSITIVE_PROMPTS.len());
    negs_cull::aesthetic::build_aesthetic_axis(positive, negative)
        .map_err(|error| anyhow!("Building the aesthetic axis: {error:?}"))
}

fn normalize(vector: &mut [f32]) -> Result<()> {
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    ensure!(norm.is_finite() && norm > 1e-6, "A CLIP embedding has no direction");
    vector.iter_mut().for_each(|value| *value /= norm);
    Ok(())
}

/// CLIP's processor: shortest edge to 224, centre crop, channel-normalised.
fn preprocess(rgb: &[u8], width: usize, height: usize) -> Result<Vec<f32>> {
    ensure!(width > 0 && height > 0, "The cull frame has no area");
    ensure!(
        rgb.len() >= width * height * 3,
        "The cull frame is not width × height × 3 bytes"
    );
    let source = image::RgbImage::from_raw(
        width as u32,
        height as u32,
        rgb[..width * height * 3].to_vec(),
    )
    .context("Building the CLIP frame")?;

    let scale = IMAGE_SIZE as f64 / width.min(height) as f64;
    let scaled_width = ((width as f64 * scale).round() as u32).max(IMAGE_SIZE as u32);
    let scaled_height = ((height as f64 * scale).round() as u32).max(IMAGE_SIZE as u32);
    let resized = image::imageops::resize(
        &source,
        scaled_width,
        scaled_height,
        image::imageops::FilterType::CatmullRom,
    );
    let left = (resized.width() - IMAGE_SIZE as u32) / 2;
    let top = (resized.height() - IMAGE_SIZE as u32) / 2;
    let crop = image::imageops::crop_imm(&resized, left, top, IMAGE_SIZE as u32, IMAGE_SIZE as u32)
        .to_image();

    let area = IMAGE_SIZE * IMAGE_SIZE;
    let mut planes = vec![0f32; 3 * area];
    for (index, pixel) in crop.pixels().enumerate() {
        for channel in 0..3 {
            planes[channel * area + index] =
                (f32::from(pixel[channel]) / 255.0 - MEAN[channel]) / STD[channel];
        }
    }
    Ok(planes)
}

fn cache_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("NEGS_CLIP_CACHE") {
        return Ok(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME").context("HOME is unset, so the CLIP cache has no place")?;
    Ok(PathBuf::from(home).join("Library/Application Support/Negs/models/clip-vit-b-32"))
}

/// The cached file, downloading it once when it is missing or truncated.
fn fetch(dir: &Path, name: &str, min_bytes: u64) -> Result<PathBuf> {
    let path = dir.join(name);
    if std::fs::metadata(&path).map(|meta| meta.len() > min_bytes).unwrap_or(false) {
        return Ok(path);
    }
    std::fs::create_dir_all(dir)?;
    let url = format!("{MODEL_URL}/{name}");
    eprintln!("clip aesthetic: fetching {name} once into {}", dir.display());
    download(&url, &path)?;
    Ok(path)
}

fn download(url: &str, destination: &Path) -> Result<()> {
    let response = ureq::get(url)
        .call()
        .with_context(|| format!("Downloading {url}"))?;
    let partial = destination.with_extension("part");
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&partial)
        .with_context(|| format!("Writing {}", partial.display()))?;
    let mut buffer = vec![0u8; 1 << 20];
    let mut total = 0u64;
    let mut report = 64u64 << 20;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        total += read as u64;
        if total >= report {
            eprintln!("clip aesthetic: {total} bytes");
            report += 64 << 20;
        }
    }
    file.sync_all()?;
    drop(file);
    std::fs::rename(&partial, destination)?;
    Ok(())
}
