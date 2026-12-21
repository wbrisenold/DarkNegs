//! The Library's cull driver (`MediaCull.swift`): which frames still need
//! measuring, the worker threads, results into the browse tree and the
//! cache, regrouping from stored values, and the marks Pick Best writes.
//!
//! The measuring is `crate::cull`; the records, thresholds, verdicts and
//! cache are `negs_library::cull`'s. This decides when they run.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use negs_library::Flag;
use negs_library::Item;
use negs_library::cull::{Analysis, Cache, Filter, Settings};

use super::{Model, dirty};
use crate::cull as analyzer;
use crate::host;
use negs_cull::ranking::{RankItem, RankMetrics, top_per_group, top_percent_per_group};

/// The app version written into a sidecar a Pick Best makes.
const APP: &str = env!("CARGO_PKG_VERSION");

/// How many frames are measured at once; the Mac's task group runs the same
/// eight.
const WORKERS: usize = 8;

/// One measured frame, queued for the UI thread.
struct CullFrame {
    generation: u64,
    key: String,
    path: PathBuf,
    result: Result<Analysis, String>,
}

/// The analysis run: its progress, its cache and the way to stop it.
#[derive(Default)]
pub struct Cull {
    /// `MediaCull.json`, as read at launch and written after every run.
    pub cache: Cache,
    pub running: bool,
    pub done: usize,
    pub total: usize,
    /// Why the last run left frames unmeasured, or failed outright.
    pub failure: Option<String>,
    /// Set to stop the workers between frames.
    cancel: Arc<AtomicBool>,
    /// Counts runs, so a finished worker's late news is dropped.
    generation: u64,
    /// Frames this run couldn't measure: retried next time.
    failed: usize,
    /// Measured frames waiting for the UI thread: workers post once per
    /// batch, not once per frame.
    inbox: Arc<Mutex<Vec<CullFrame>>>,
}

impl Model {
    // MARK: The stored results

    /// Applies the cache to the tree just read: a photograph whose path,
    /// size and modification date match an entry shows its old verdicts.
    pub fn cull_apply_cache(&mut self) {
        let photos: Vec<(PathBuf, Option<u64>, Option<std::time::SystemTime>)> = self
            .browse
            .photos()
            .iter()
            .map(|photo| {
                (
                    photo.file.path.clone(),
                    photo.file.size,
                    photo.file.modified,
                )
            })
            .collect();
        for (path, size, modified) in photos {
            let key = Cache::key(&path, size, modified);
            match self.cull.cache.entries.get(&key) {
                Some(analysis) => self.browse.set_analysis(&path, analysis.clone()),
                None => self.browse.clear_analysis(&path),
            }
        }
    }

    /// Writes every applied result back under its current key.
    fn cull_save_cache(&mut self) {
        for photo in self.browse.photos() {
            if photo.missing {
                continue;
            }
            let Some(analysis) = self.browse.analysis(&photo.file.path) else {
                continue;
            };
            let key = Cache::key(&photo.file.path, photo.file.size, photo.file.modified);
            self.cull.cache.entries.insert(key, analysis.clone());
        }
        if self.paths.is_none() {
            return;
        }
        if let Err(reason) = self.cull.cache.save(&Cache::path(&crate::session::cache_dir())) {
            self.error = Some(format!("Cull results couldn’t be saved: {reason}"));
            self.mark(dirty::ERROR);
        }
    }

    /// At quit: the last run's results are on disk before the window closes.
    pub fn cull_save_now(&mut self) {
        if !self.cull.cache.entries.is_empty() {
            self.cull_save_cache();
        }
    }

    // MARK: Running

    /// Analyze New: measures every photograph under the root without a
    /// stored result, then regroups. With nothing to measure it only
    /// regroups, since a threshold may have changed.
    pub fn cull_analyze(&mut self, force: bool) {
        self.cull_analyze_only(None, force);
    }

    /// The inspector's Analyze: the chosen photographs only.
    pub fn cull_analyze_selection(&mut self) {
        let paths: Vec<PathBuf> = self.browse.targets().iter().map(|item| item.photo.clone()).collect();
        if paths.is_empty() {
            return;
        }
        self.cull_analyze_only(Some(paths), false);
    }

    fn cull_analyze_only(&mut self, only: Option<Vec<PathBuf>>, force: bool) {
        if self.cull.running {
            return;
        }
        if !self.browse.has_catalog() {
            self.error = Some("Make an album first.".into());
            self.mark(dirty::ERROR);
            return;
        }
        let jobs: Vec<(PathBuf, String)> = self
            .browse
            .photos()
            .iter()
            .filter(|photo| {
                !photo.missing
                    && only
                        .as_ref()
                        .is_none_or(|paths| paths.contains(&photo.file.path))
            })
            .filter(|photo| force || self.browse.analysis(&photo.file.path).is_none())
            .map(|photo| {
                (
                    photo.file.path.clone(),
                    Cache::key(&photo.file.path, photo.file.size, photo.file.modified),
                )
            })
            .collect();
        if jobs.is_empty() {
            self.cull_regroup();
            return;
        }
        self.cull.generation += 1;
        self.cull.running = true;
        self.cull.done = 0;
        self.cull.failed = 0;
        self.cull.total = jobs.len();
        self.cull.failure = None;
        self.cull.cancel = Arc::new(AtomicBool::new(false));
        let generation = self.cull.generation;
        let cancel = self.cull.cancel.clone();
        // Last run's waiting frames are stale; this run fills its own inbox.
        let inbox = self.cull.inbox.clone();
        inbox.lock().expect("lock poisoned").clear();
        let jobs = Arc::new(jobs);
        let cursor = Arc::new(AtomicUsize::new(0));
        let left = Arc::new(AtomicUsize::new(WORKERS));
        let mut spawned_any = false;
        for worker in 0..WORKERS {
            let jobs = jobs.clone();
            let cursor = cursor.clone();
            let cancel = cancel.clone();
            let inbox = inbox.clone();
            let worker_left = left.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("cull-{worker}"))
                .spawn(move || {
                    // WIC on Windows, nothing elsewhere.
                    crate::thumbnail::com_thread();
                    // The worker's two frame buffers, kept for every photograph
                    // it measures.
                    let mut scratch = analyzer::Scratch::default();
                    loop {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let index = cursor.fetch_add(1, Ordering::SeqCst);
                        let Some((path, key)) = jobs.get(index).cloned() else {
                            break;
                        };
                        let result = analyzer::analyze_frame_with(&path, &mut scratch);
                        // Wake the UI thread only when the first frame lands: one
                        // post applies the whole batch and syncs the sheet once.
                        let mut waiting = inbox.lock().expect("lock poisoned");
                        let wake = waiting.is_empty();
                        waiting.push(CullFrame {
                            generation,
                            key,
                            path,
                            result,
                        });
                        drop(waiting);
                        if wake {
                            host::post(|model: &mut Model| model.cull_drain());
                        }
                    }
                    if worker_left.fetch_sub(1, Ordering::SeqCst) == 1 {
                        host::post(move |model: &mut Model| model.cull_finished(generation));
                    }
                });
            if spawned.is_err() {
                left.fetch_sub(1, Ordering::SeqCst);
            } else {
                spawned_any = true;
            }
        }
        if !spawned_any {
            self.cull.running = false;
            self.cull.failure = Some("The cull workers couldn’t start.".into());
            self.mark(dirty::ERROR);
        }
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    /// Applies every frame waiting for the UI thread. One list invalidation
    /// and one dirty mark for the batch, not one per frame.
    fn cull_drain(&mut self) {
        let frames: Vec<CullFrame> = std::mem::take(&mut *self.cull.inbox.lock().expect("lock poisoned"));
        let mut analyses: Vec<(PathBuf, Analysis)> = Vec::new();
        let mut failed = false;
        for frame in frames {
            if frame.generation != self.cull.generation {
                continue;
            }
            self.cull.done += 1;
            match frame.result {
                Ok(analysis) => {
                    self.cull.cache.entries.insert(frame.key, analysis.clone());
                    analyses.push((frame.path, analysis));
                }
                Err(reason) => {
                    self.cull.failed += 1;
                    failed = true;
                    self.cull.failure.get_or_insert(reason);
                }
            }
        }
        if analyses.is_empty() && !failed {
            return;
        }
        self.browse.set_analyses(analyses);
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    fn cull_finished(&mut self, generation: u64) {
        if generation != self.cull.generation || !self.cull.running {
            return;
        }
        // Whatever still waits applied before regroup reads it.
        self.cull_drain();
        self.cull.running = false;
        let failed = self.cull.failed;
        if failed > 0 {
            let reason = self.cull.failure.take().unwrap_or_default();
            let photographs = if failed == 1 { "photograph".to_string() } else { format!("{failed} photographs") };
            self.cull.failure =
                Some(if reason.is_empty() { format!("{photographs} couldn’t be analyzed; they’ll be retried next time.") } else { format!("{photographs} couldn’t be analyzed: {reason}") });
            self.mark(dirty::ERROR);
        }
        self.cull_regroup();
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    /// Stops the run; the frames already measured stay.
    pub fn cull_cancel(&mut self) {
        if !self.cull.running {
            return;
        }
        self.cull.cancel.store(true, Ordering::SeqCst);
        self.cull.generation += 1;
        self.cull.running = false;
        self.cull.done = 0;
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    // MARK: Grouping

    /// Duplicate and scene labels from the stored timestamp and dHash only:
    /// changing a threshold never decodes a frame again.
    pub fn cull_regroup(&mut self) {
        let entries: Vec<(PathBuf, i64, Option<String>)> = self
            .browse
            .photos()
            .iter()
            .filter_map(|photo| {
                if photo.missing {
                    return None;
                }
                let analysis = self.browse.analysis(&photo.file.path)?;
                let timestamp = analysis.capture_timestamp.unwrap_or_else(|| {
                    photo
                        .file
                        .modified
                        .map(negs_library::cull::seconds_of)
                        .unwrap_or(0)
                });
                Some((photo.file.path.clone(), timestamp, analysis.phash.clone()))
            })
            .collect();
        if entries.is_empty() {
            return;
        }
        let settings = self.browse.settings().clone();
        let (duplicates, scenes) = analyzer::regroup(&entries, &settings);
        let paths: Vec<PathBuf> = self.browse.photos().iter().map(|photo| photo.file.path.clone()).collect();
        for path in paths {
            self.browse.set_grouping(&path, None, None);
        }
        for (path, duplicate) in &duplicates {
            let scene = scenes.get(path).cloned().flatten();
            self.browse.set_grouping(path, duplicate.clone(), scene);
        }
        self.cull_save_cache();
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    // MARK: Thresholds and chips

    pub fn cull_set_settings(&mut self, settings: Settings) {
        self.prefs.library.set_cull_settings(&settings);
        self.prefs.save();
        self.browse.set_settings(settings);
        self.cull_regroup();
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    /// A review chip: clicks on, clicks off. Independent of the rail's set.
    pub fn cull_toggle(&mut self, filter: Filter) {
        self.browse.toggle_review(filter);
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    pub fn cull_clear_filters(&mut self) {
        self.browse.clear_review();
        self.mark(dirty::CHROME | dirty::STRIP | dirty::INSPECTOR);
    }

    // MARK: Marks

    /// Pick Best: the sharpest duplicate is picked, the rest rejected.
    /// Returns whether anything changed.
    pub fn cull_pick_best(&mut self, photo: &Item) -> bool {
        let members: Vec<Item> = self.browse.duplicate_members(&photo.photo).iter().map(|browsed| browsed.item()).collect();
        if members.len() < 2 {
            return false;
        }
        let Some(best) = self
            .browse
            .best_duplicate(&photo.photo)
            .map(|browsed| browsed.item())
        else {
            return false;
        };
        let best_flag = self
            .browse
            .photos()
            .iter()
            .find(|member| member.file.path == best.photo)
            .and_then(|member| member.flag);
        // Build a flag lookup from the current browse photos (path -> flag).
        let flag_map: std::collections::HashMap<String, Option<Flag>> =
            self.browse.photos().iter().map(|b| (b.file.path.to_str().unwrap_or("").to_string(), b.flag)).collect();
        let rejects: Vec<Item> = members
            .into_iter()
            .filter(|member| {
                let path_key = member.photo.to_str().unwrap_or("").to_string();
                let f = flag_map.get(&path_key).copied().unwrap_or(None);
                f != Some(Flag::Pick) && f != Some(Flag::Maybe)
            })
            .filter(|member| *member != best)
            .collect();
        if best_flag.is_some() && best_flag != Some(Flag::Reject) {
            return false;
        }
        let (picked, first_failure) =
            self.browse
                .set_flag(std::slice::from_ref(&best), Some(Flag::Pick), APP);
        let (rejected, second_failure) = self.browse.set_flag(&rejects, Some(Flag::Reject), APP);
        if let Some(reason) = first_failure.or(second_failure) {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        let changed = picked + rejected;
        if changed > 0 {
            let mut marked = vec![best];
            marked.extend(rejects);
            self.after_browse_mark(&marked);
        }
        changed > 0
    }

    /// Reject Blurry Frames: every frame the rules read as blurry is marked
    /// rejected, as the port's Auto-Suggest does. One undo-free mark pass,
    /// like the Mac's.
    pub fn cull_reject_blurry(&mut self) {
        let settings = self.browse.settings().clone();
        let items: Vec<Item> = self
            .browse
            .photos()
            .iter()
            .filter(|photo| !photo.missing)
            .filter(|photo| {
                photo.flag != Some(Flag::Pick) && photo.flag != Some(Flag::Maybe)
            })
            .filter(|photo| {
                self.browse
                    .analysis(&photo.file.path)
                    .is_some_and(|analysis| negs_library::cull::is_blurry(analysis, &settings))
            })
            .map(|photo| photo.item())
            .collect();
        if items.is_empty() {
            return;
        }
        let (changed, failure) = self.browse.set_flag(&items, Some(Flag::Reject), APP);
        if let Some(reason) = failure {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        if changed > 0 {
            self.after_browse_mark(&items);
        }
    }

    /// Pick top percentage independently in each stored scene, or folder when
    /// scene grouping is absent. Existing rejects stay untouched.
    pub fn cull_pick_top_percent(&mut self, percent: f64) {
        let analyses = self.cull_rank_items();
        let picks: Vec<Item> = top_percent_per_group(&analyses, percent)
            .into_iter()
            .map(|item| item.key)
            .filter(|item| self.browse.photos().iter().find(|photo| photo.file.path == item.photo).is_some_and(|photo| photo.flag != Some(Flag::Reject)))
            .collect();
        self.cull_apply_picks(picks);
    }

    /// Pick Top per Scene using saved preferences: count when set, else
    /// percent (default 25).
    pub fn cull_pick_top(&mut self) {
        if let Some(count) = self.prefs.library.cull_top_count {
            self.cull_pick_top_count(count);
        } else {
            let percent = self.prefs.library.cull_top_percent.unwrap_or(25.0);
            self.cull_pick_top_percent(percent);
        }
    }

    /// Save Pick Top per Scene preferences.
    pub fn cull_set_top(&mut self, percent: Option<f64>, count: Option<usize>) {
        self.prefs.library.cull_top_percent = percent.map(|value| value.clamp(1.0, 100.0));
        self.prefs.library.cull_top_count = count.map(|value| value.clamp(1, 20));
        self.prefs.save();
    }

    /// Pick top `count` frames per scene/group by quality score.
    pub fn cull_pick_top_count(&mut self, count: usize) {
        let analyses = self.cull_rank_items();
        let picks: Vec<Item> = top_per_group(&analyses, count)
            .into_iter()
            .map(|item| item.key)
            .filter(|item| self.browse.photos().iter().find(|photo| photo.file.path == item.photo).is_some_and(|photo| photo.flag != Some(Flag::Reject)))
            .collect();
        self.cull_apply_picks(picks);
    }

    /// Pick the best frame in the selected frame's scene, leaving the rest
    /// untouched. Returns whether anything changed.
    pub fn cull_pick_best_in_scene(&mut self, photo: &Item) -> bool {
        let Some(scene) = self
            .browse
            .analysis(&photo.photo)
            .and_then(|analysis| analysis.scene_group_id.clone())
        else {
            return false;
        };
        let members: Vec<&negs_library::browse::Browsed> = self
            .browse
            .photos()
            .iter()
            .filter(|candidate| {
                !candidate.missing
                    && self
                        .browse
                        .analysis(&candidate.file.path)
                        .and_then(|analysis| analysis.scene_group_id.as_deref())
                        == Some(scene.as_str())
            })
            .collect();
        let Some(best) = members.iter().max_by(|a, b| {
            let quality = |photo: &negs_library::browse::Browsed| {
                self.browse.analysis(&photo.file.path).map(negs_library::cull::quality_score).unwrap_or(0.0)
            };
            quality(a).total_cmp(&quality(b))
        }) else {
            return false;
        };
        let best = best.item();
        let (changed, failure) = self.browse.set_flag(std::slice::from_ref(&best), Some(Flag::Pick), APP);
        if let Some(reason) = failure {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        if changed > 0 {
            self.after_browse_mark(&[best]);
        }
        changed > 0
    }

    /// Quality score for one frame, `0..=1`.
    pub fn cull_quality(&self, photo: &std::path::Path) -> Option<negs_library::cull::Quality> {
        self.browse.analysis(photo).map(negs_library::cull::quality)
    }

    /// Rank of one frame within its scene: `(rank, total)`, rank 1 = best.
    pub fn cull_scene_rank(&self, photo: &std::path::Path) -> Option<(usize, usize)> {
        let analysis = self.browse.analysis(photo)?;
        let scene = analysis.scene_group_id.as_deref()?;
        let mut scores: Vec<f64> = self
            .browse
            .photos()
            .iter()
            .filter(|candidate| {
                self.browse
                    .analysis(&candidate.file.path)
                    .and_then(|analysis| analysis.scene_group_id.as_deref())
                    == Some(scene)
            })
            .filter_map(|candidate| self.browse.analysis(&candidate.file.path).map(negs_library::cull::quality_score))
            .collect();
        if scores.is_empty() {
            return None;
        }
        scores.sort_by(|a, b| b.total_cmp(a));
        let mine = negs_library::cull::quality_score(analysis);
        let rank = scores.iter().position(|score| (*score - mine).abs() < 1e-9).unwrap_or(scores.len() - 1) + 1;
        Some((rank, scores.len()))
    }

    fn cull_rank_items(&self) -> Vec<RankItem<Item>> {
        self.browse
            .photos()
            .iter()
            .filter(|photo| !photo.missing)
            .filter_map(|photo| {
                let analysis = self.browse.analysis(&photo.file.path)?;
                let quality = negs_library::cull::quality(analysis);
                let group = analysis
                    .scene_group_id
                    .clone()
                    .or_else(|| analysis.duplicate_group_id.clone())
                    .unwrap_or_else(|| photo.folder.clone());
                Some(RankItem {
                    key: photo.item(),
                    group,
                    metrics: RankMetrics {
                        sharpness: quality.sharpness,
                        exposure_quality: quality.exposure_quality,
                        subject_focus: quality.subject_focus,
                        closed_eyes: quality.closed_eyes,
                    },
                })
            })
            .collect()
    }

    fn cull_apply_picks(&mut self, picks: Vec<Item>) {
        if picks.is_empty() {
            return;
        }
        let (changed, failure) = self.browse.set_flag(&picks, Some(Flag::Pick), APP);
        if let Some(reason) = failure {
            self.error = Some(reason);
            self.mark(dirty::ERROR);
        }
        if changed > 0 {
            self.after_browse_mark(&picks);
        }
    }

    /// The Library's counts for the side rail's foot.
    pub fn cull_analyzed_count(&self) -> usize {
        self.browse.analyzed_count()
    }

    /// Per-group story: who is in each duplicate group, for the sheet's
    /// badges. Group label to member paths.
    pub fn cull_duplicate_groups(&self) -> BTreeMap<String, Vec<PathBuf>> {
        let mut groups: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for photo in self.browse.photos() {
            if let Some(group) = self.browse.analysis(&photo.file.path).and_then(|analysis| analysis.duplicate_group_id.clone()) {
                groups.entry(group).or_default().push(photo.file.path.clone());
            }
        }
        groups
    }
}
