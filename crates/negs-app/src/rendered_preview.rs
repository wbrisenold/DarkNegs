//! One lossless startup frame. A serial worker orders saves and invalidations;
//! a single atomic file contains its identity, geometry and exact RGBA pixels.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::engine::EnginePaths;
use crate::state::EditState;

const MAX_PIXELS: usize = 8192 * 8192 * 4;
pub(crate) const FRAME_SCHEMA_VERSION: u16 = 2;

/// One cached startup frame. Fields stay inside this crate: the model reads
/// them through the cache, and no outside caller needs them.
#[derive(Serialize, Deserialize)]
pub struct Frame {
    pub(crate) schema_version: u16,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) photo_width: f64,
    pub(crate) photo_height: f64,
    /// For Image Size readouts: the decoded source and the uncapped working
    /// frame. Required, so records from before them never restore.
    pub(crate) source_width: f64,
    pub(crate) source_height: f64,
    pub(crate) working_width: f64,
    pub(crate) working_height: f64,
    pub(crate) raw: bool,
    /// The helper's `display_color_space`.
    pub(crate) display_space: String,
    /// Shows the Lens corrections switch before the first render.
    pub(crate) lens_correction_supported: bool,
    /// RAW highlight range pixels seen during decode.
    pub(crate) highlight_range_pixels: usize,
    /// Native decoder recovery flag.
    pub(crate) native_highlight_reconstruction: bool,
    #[serde(skip)]
    pub(crate) pixels: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct Header {
    key: String,
    frame: Frame,
    checksum: u64,
}

type Work = Box<dyn FnOnce(&Path) + Send>;

pub struct RenderedPreviewCache {
    root: PathBuf,
    sender: Sender<Work>,
    ack: Sender<()>,
    pings: Mutex<Receiver<()>>,
}

impl Default for RenderedPreviewCache {
    fn default() -> Self {
        Self::new(crate::session::cache_dir().join("rendered-preview.cache"))
    }
}

impl RenderedPreviewCache {
    pub fn new(file: PathBuf) -> Self {
        let root = file.with_extension("entries");
        let worker_root = root.clone();
        let (sender, receiver) = mpsc::channel::<Work>();
        std::thread::spawn(move || {
            for work in receiver {
                work(&worker_root);
            }
        });
        let (ack, pings) = mpsc::channel();
        Self { root, sender, ack, pings: Mutex::new(pings) }
    }

    pub fn invalidate(&self) {
        // Entries are keyed by source and edits; stale entries are harmless.
    }

    pub fn flush(&self) {
        // Hold the receiver lock across send and recv, so a concurrent flush
        // cannot take this call's completion ping.
        let pings = self.pings.lock().expect("lock poisoned");
        let ack = self.ack.clone();
        if self.sender.send(Box::new(move |_| { let _ = ack.send(()); })).is_ok() {
            let _ = pings.recv();
        }
    }

    pub fn load(&self, source: PathBuf, state: EditState, paths: EnginePaths, done: impl FnOnce(Option<Frame>) + Send + 'static) {
        let _ = self.sender.send(Box::new(move |root| {
            let frame = key(&source, &state, &paths).and_then(|key| read(&entry(root, &key), &key).ok());
            done(frame);
        }));
    }

    pub fn save(&self, key: String, frame: Frame) {
        let _ = self.sender.send(Box::new(move |root| {
            let _ = write(&entry(root, &key), key, frame);
        }));
    }
}

fn entry(root: &Path, key: &str) -> PathBuf {
    let mut hash = DefaultHasher::new();
    key.hash(&mut hash);
    root.join(format!("{:016x}.cache", hash.finish()))
}

/// Compare the entire canonical identity, so settings cannot hash-collide.
/// Crop, rotation and border are applied separately by the restored canvas;
/// with an Image Size target the crop's extent is part of `state.rendered()`.
pub fn key(source: &Path, state: &EditState, paths: &EnginePaths) -> Option<String> {
    fn stamp(path: &Path) -> Result<String> {
        let m = std::fs::metadata(path)?;
        let modified = m.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        let created = m.created()?.duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        Ok(format!("{}|{}|{modified}|{created}", path.display(), m.len()))
    }
    fn data_stamps(dir: &Path, files: &mut Vec<String>) -> Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                data_stamps(&entry.path(), files)?;
            } else if kind.is_file() {
                files.push(stamp(&entry.path())?);
            }
        }
        Ok(())
    }
    let mut files = vec![stamp(source).ok()?, stamp(&paths.helper).ok()?, stamp(&paths.data).ok()?];
    data_stamps(&paths.data, &mut files).ok()?;
    files.sort();
    serde_json::to_string(&serde_json::json!({"schema": 3, "state": state.rendered(), "files": files})).ok()
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

fn read(file: &Path, key: &str) -> Result<Frame> {
    ensure!(std::fs::metadata(file)?.len() <= (MAX_PIXELS + 1_048_576) as u64, "Invalid cached preview size");
    let bytes = std::fs::read(file)?;
    let end = bytes.iter().take(1_048_576).position(|&b| b == b'\n').ok_or_else(|| anyhow::anyhow!("Invalid cached preview header"))?;
    let Header { key: saved, mut frame, checksum: expected } = serde_json::from_slice(&bytes[..end])?;
    ensure!(saved == key && frame.schema_version == FRAME_SCHEMA_VERSION && (1..=8192).contains(&frame.width) && (1..=8192).contains(&frame.height), "Cached preview does not match");
    ensure!(
        [frame.photo_width, frame.photo_height, frame.source_width, frame.source_height, frame.working_width, frame.working_height]
            .iter()
            .all(|v| v.is_finite() && *v >= 1.0),
        "Invalid cached photograph size"
    );
    let pixels = &bytes[end + 1..];
    ensure!(pixels.len() == frame.width as usize * frame.height as usize * 4 && checksum(pixels) == expected, "Invalid cached preview pixels");
    frame.pixels = pixels.to_vec();
    Ok(frame)
}

fn write(file: &Path, key: String, mut frame: Frame) -> Result<()> {
    use std::io::Write;
    let pixels = std::mem::take(&mut frame.pixels);
    let mut bytes = serde_json::to_vec(&Header { key, frame, checksum: checksum(&pixels) })?;
    bytes.push(b'\n');
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let staging = file.with_extension("tmp");
    let result = (|| {
        let mut output = std::fs::File::create(&staging)?;
        output.write_all(&bytes)?;
        output.write_all(&pixels)?;
        drop(output);
        crate::platform::replace_file(&staging, file)
    })();
    let _ = std::fs::remove_file(staging);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_atomic_frame_rejects_other_settings_and_corruption() {
        let dir = std::env::temp_dir().join(format!("negs-rendered-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("frame.cache");
        let pixels = vec![1, 2, 3, 255, 30, 40, 50, 255];
        let frame = Frame {
            schema_version: FRAME_SCHEMA_VERSION, width: 2, height: 1, photo_width: 4000.0, photo_height: 2000.0, source_width: 2000.0, source_height: 1000.0,
            working_width: 8000.0, working_height: 4000.0, raw: true,
            display_space: crate::picture::WIDE_DISPLAY_SPACE.into(), lens_correction_supported: true, highlight_range_pixels: 4, native_highlight_reconstruction: true, pixels: pixels.clone(),
        };
        let cache = RenderedPreviewCache::new(file.clone());
        cache.save("settings".into(), frame);
        cache.flush();
        let loaded = read(&entry(&cache.root, "settings"), "settings").unwrap();
        assert_eq!(loaded.pixels, pixels);
        assert_eq!(loaded.photo_width, 4000.0);
        assert_eq!((loaded.source_width, loaded.working_width), (2000.0, 8000.0));
        assert!(loaded.raw && loaded.lens_correction_supported);
        assert_eq!(loaded.display_space, crate::picture::WIDE_DISPLAY_SPACE);
        assert!(read(&entry(&cache.root, "other settings"), "other settings").is_err());
        let cached = entry(&cache.root, "settings");
        let mut bytes = std::fs::read(&cached).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        std::fs::write(&cached, &bytes).unwrap();
        assert!(read(&cached, "settings").is_err());
        let mut wrong_schema = loaded;
        wrong_schema.schema_version = 1;
        write(&cached, "settings".into(), wrong_schema).unwrap();
        assert!(read(&cached, "settings").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_frames_for_multiple_photos_and_edit_states() {
        let dir = std::env::temp_dir().join(format!("negs-preview-many-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("photo.raw");
        let helper = dir.join("helper");
        let data = dir.join("data");
        std::fs::create_dir_all(&data).unwrap();
        for file in [&source, &helper] { std::fs::write(file, b"source").unwrap(); }
        let paths = EnginePaths { helper, exporter: None, data, fast_exporter: None };
        let cache = RenderedPreviewCache::new(dir.join("frame.cache"));
        let mut state = EditState::default();
        let first = key(&source, &state, &paths).unwrap();
        let frame = Frame { schema_version: FRAME_SCHEMA_VERSION, width: 1, height: 1, photo_width: 1.0, photo_height: 1.0, source_width: 1.0, source_height: 1.0,
            working_width: 1.0, working_height: 1.0, raw: false, display_space: String::new(), lens_correction_supported: false, highlight_range_pixels: 0, native_highlight_reconstruction: false, pixels: vec![1, 2, 3, 4] };
        cache.save(first.clone(), frame);
        state.params["changed"] = serde_json::json!(true);
        let second = key(&source, &state, &paths).unwrap();
        cache.save(second.clone(), Frame { schema_version: FRAME_SCHEMA_VERSION, width: 1, height: 1, photo_width: 1.0, photo_height: 1.0, source_width: 1.0, source_height: 1.0,
            working_width: 1.0, working_height: 1.0, raw: false, display_space: String::new(), lens_correction_supported: false, highlight_range_pixels: 0, native_highlight_reconstruction: false, pixels: vec![5, 6, 7, 8] });
        cache.flush();
        assert_eq!(read(&entry(&cache.root, &first), &first).unwrap().pixels, vec![1, 2, 3, 4]);
        assert_eq!(read(&entry(&cache.root, &second), &second).unwrap().pixels, vec![5, 6, 7, 8]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn concurrent_flushes_wait_for_queued_work() {
        let dir = std::env::temp_dir().join(format!("negs-preview-flush-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = std::sync::Arc::new(RenderedPreviewCache::new(dir.join("frame.cache")));
        let started = std::time::Instant::now();
        let threads: Vec<_> = (0..2)
            .map(|_| {
                let cache = cache.clone();
                std::thread::spawn(move || {
                    let queued = cache.sender.send(Box::new(|_| std::thread::sleep(std::time::Duration::from_millis(60))));
                    assert!(queued.is_ok());
                    cache.flush();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert!(started.elapsed() >= std::time::Duration::from_millis(120), "each flush waited for its queued work");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn identity_tracks_render_settings_source_engine_and_profiles() {
        let dir = std::env::temp_dir().join(format!("negs-preview-key-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let source = dir.join("photo.raw");
        let helper = dir.join("helper");
        let profile = dir.join("data/film.json");
        for file in [&source, &helper, &profile] {
            std::fs::write(file, b"original").unwrap();
        }
        let paths = EnginePaths { helper: helper.clone(), exporter: Some(helper.clone()), data: dir.join("data"), fast_exporter: None };
        let mut state = EditState::default();
        state.params = serde_json::json!({"io": {"rotate_cw": 0}, "exposure": 1.0});
        let original = key(&source, &state, &paths).unwrap();
        let mut canvas = state.clone();
        canvas.border.enabled = true;
        canvas.crop.angle = 2.0;
        canvas.params["io"]["rotate_cw"] = 1.into();
        assert_eq!(key(&source, &canvas, &paths).unwrap(), original);
        // With a Longest side target the crop's extent is part of the frame.
        let mut sized = canvas.clone();
        sized.params["io"]["photo_long_side_px"] = 3000.into();
        sized.crop.rect = crate::crop::Rect::new(0.1, 0.1, 0.5, 0.5);
        let sized_key = key(&source, &sized, &paths).unwrap();
        assert_ne!(sized_key, original);
        sized.crop.rect.x = 0.4;
        assert_eq!(key(&source, &sized, &paths).unwrap(), sized_key);
        sized.crop.rect.width = 0.4;
        assert_ne!(key(&source, &sized, &paths).unwrap(), sized_key);
        for changed in [
            EditState { film: "other".into(), ..state.clone() },
            EditState { paper: "other".into(), ..state.clone() },
            EditState { limit_preview: true, ..state.clone() },
            EditState { params: serde_json::json!({"io": {"rotate_cw": 0}, "exposure": 2.0}), ..state.clone() },
        ] {
            assert_ne!(key(&source, &changed, &paths).unwrap(), original);
        }
        for file in [&source, &helper, &profile] {
            let before = key(&source, &state, &paths).unwrap();
            std::fs::write(file, b"changed file").unwrap();
            assert_ne!(key(&source, &state, &paths).unwrap(), before);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
