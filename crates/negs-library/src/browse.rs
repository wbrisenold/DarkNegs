//! The Library as one folder tree (`MediaLibrary.swift`): a recursive scan
//! under one root, each folder's count, the sidebar's sets, search, folder
//! scope, selection, and the marks that live in each photograph's sidecar.
//!
//! Pure: nothing is scanned or written until the front end asks, and the
//! remembered paths of files gone offline are handed in and out (`Known`), so
//! the front end owns where they are kept.

use crate::cull::{self, Analysis, Filter as CullFilter, Settings};
use crate::delete::{Bin, DeletePlan, Question};
use crate::folder::{self, PhotoFile};
use crate::item::Item;
use crate::json::Json;
use crate::selection::Selection;
use crate::sidecar::{self, Flag, Patch, LATEST_DEFAULTS};
use crate::stats::{self, StatFilter};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How deep the scan walks: deeper than any shoot, and bounded so a link
/// loop cannot run forever.
const MAX_DEPTH: usize = 64;

/// A sidebar set: which photographs the rail shows (`LibraryFilter`). The
/// folder tree and a search narrow within it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Set {
    #[default]
    All,
    Unflagged,
    Picks,
    Rejected,
    Unrated,
    FiveStars,
    Missing,
}

impl Set {
    /// In the rail's order.
    pub const ALL: [Set; 7] = [Set::All, Set::Unflagged, Set::Picks, Set::Rejected, Set::Unrated, Set::FiveStars, Set::Missing];

    /// The row's word, as macOS titles it.
    pub fn title(self) -> &'static str {
        match self {
            Set::All => "All Assets",
            Set::Unflagged => "Unflagged",
            Set::Picks => "Picks",
            Set::Rejected => "Rejected",
            Set::Unrated => "Unrated",
            Set::FiveStars => "Five Stars",
            Set::Missing => "Missing",
        }
    }

    /// As kept in preferences.
    pub fn key(self) -> &'static str {
        match self {
            Set::All => "all",
            Set::Unflagged => "unflagged",
            Set::Picks => "picked",
            Set::Rejected => "rejected",
            Set::Unrated => "unrated",
            Set::FiveStars => "fiveStar",
            Set::Missing => "missing",
        }
    }

    pub fn from_key(key: &str) -> Option<Set> {
        Set::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The grid's order (`LibrarySort`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
    Name,
    Rating,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Newest, Sort::Oldest, Sort::Name, Sort::Rating];

    pub fn title(self) -> &'static str {
        match self {
            Sort::Newest => "Newest First",
            Sort::Oldest => "Oldest First",
            Sort::Name => "File Name",
            Sort::Rating => "Rating",
        }
    }
}

/// One photograph on disk, as the Library lists it: once, whatever duplicates
/// its sidecar holds (those belong to Develop).
#[derive(Clone, Debug, PartialEq)]
pub struct Browsed {
    pub file: PhotoFile,
    /// The folder holding it, relative to the root; empty at the root.
    pub folder: String,
    /// 0 (unrated) to 5 stars.
    pub rating: u8,
    pub flag: Option<Flag>,
    /// Its sidecar keeps edits.
    pub edited: bool,
    /// Why its sidecar's marks aren't used: unreadable, or from a newer Negs.
    pub problem: Option<String>,
    /// A remembered path no longer on disk, kept with the marks it had.
    pub missing: bool,
    /// The sidecar's first variant, which a mark patches; `None` makes one.
    pub variant: Option<String>,
    pub defaults_version: i64,
}

impl Browsed {
    pub fn item(&self) -> Item {
        Item::photo(&self.file.path)
    }

    pub fn name(&self) -> &str {
        &self.file.name
    }

    /// The folder's word for the inspector: "Library root" at the root.
    pub fn folder_label(&self) -> &str {
        if self.folder.is_empty() { "Library root" } else { &self.folder }
    }

    pub fn matches(&self, set: Set) -> bool {
        match set {
            Set::All => true,
            Set::Unflagged => self.flag.is_none() && !self.missing,
            Set::Picks => self.flag == Some(Flag::Pick),
            Set::Rejected => self.flag == Some(Flag::Reject),
            Set::Unrated => self.rating == 0 && !self.missing,
            Set::FiveStars => self.rating == 5,
            Set::Missing => self.missing,
        }
    }
}

/// One folder in the tree (`LibraryFolderEntry`): every folder under the
/// root, empty ones too, so a folder just made shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Its relative path; empty at the root.
    pub path: String,
    /// Its last component, the row's word; the root's own name is the rail's
    /// header, so the root row isn't listed.
    pub name: String,
    /// How many components below the root: the row's indent.
    pub depth: usize,
    /// The photographs directly in it.
    pub count: usize,
}

/// What a photograph was marked before it went offline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KnownMark {
    pub rating: u8,
    pub flag: Option<Flag>,
}

/// Remembered paths under one root and the marks they had: a disconnected
/// drive does not erase the decisions made on it. One table per root, so
/// choosing another root starts separate tables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    pub paths: BTreeSet<String>,
    pub marks: BTreeMap<String, KnownMark>,
}

impl Known {
    pub fn to_json(&self) -> Json {
        let marks = self
            .marks
            .iter()
            .map(|(path, mark)| {
                let flag = mark.flag.map(|f| Json::string(f.as_str())).unwrap_or(Json::Null);
                (path.clone(), Json::from_pairs([("rating", Json::from(mark.rating as i64)), ("flag", flag)]))
            })
            .collect();
        Json::from_pairs([
            ("paths", Json::Array(self.paths.iter().cloned().map(Json::String).collect())),
            ("marks", Json::Object(marks)),
        ])
    }

    /// Anything unreadable is an empty table.
    pub fn from_json(json: &Json) -> Known {
        let mut known = Known::default();
        for path in json.get("paths").as_array().into_iter().flatten() {
            if let Some(path) = path.as_str() {
                known.paths.insert(path.to_string());
            }
        }
        if let Some(marks) = json.get("marks").as_object() {
            for (path, mark) in marks {
                known.marks.insert(
                    path.clone(),
                    KnownMark {
                        rating: mark.get("rating").as_integer().unwrap_or(0).clamp(0, 5) as u8,
                        flag: mark.get("flag").as_str().and_then(Flag::parse),
                    },
                );
            }
        }
        known
    }

    pub fn mark(&self, photo: &Path) -> KnownMark {
        self.marks.get(&key_of(photo)).copied().unwrap_or_default()
    }

    /// Records what a photograph is marked now, and that it was seen.
    pub fn set(&mut self, photo: &Path, rating: u8, flag: Option<Flag>) {
        let key = key_of(photo);
        self.paths.insert(key.clone());
        self.marks.insert(key, KnownMark { rating, flag });
    }

    /// A photograph that left the root keeps no table row.
    pub fn forget(&mut self, photo: &Path) {
        let key = key_of(photo);
        self.paths.remove(&key);
        self.marks.remove(&key);
    }
}

fn key_of(path: &Path) -> String {
    path.display().to_string()
}

/// A photograph's capture day: the EXIF's own day, else the timestamp's UTC
/// day, else the file's own day (`LibraryStats.date(of:)`). The file's day is
/// the UTC day here: this crate reads no zone, so a frame that has only its
/// file's date can differ from the page's count within the machine's offset
/// of midnight.
fn day_of(analysis: Option<&Analysis>, modified: Option<SystemTime>) -> Option<i64> {
    if let Some(day) = analysis.and_then(|analysis| analysis.capture_day.as_deref()).and_then(stats::parse_day) {
        return Some(day);
    }
    if let Some(timestamp) = analysis.and_then(|analysis| analysis.capture_timestamp) {
        return Some(timestamp.div_euclid(86_400));
    }
    modified.map(|time| cull::seconds_of(time).div_euclid(86_400))
}

/// The camera a Statistics row scopes the sheet by: one body, or the frames
/// whose analysis found no name (`LibraryStatsSelection`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Camera {
    Named(String),
    Unknown,
}

/// The capture days a Statistics row scopes the sheet by, half-open: the
/// first day to the day after the last (`LibraryStatsDateFilter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Days {
    pub start: i64,
    pub end: i64,
    /// What the chip says: the page's range, or one calendar square's day.
    pub title: String,
}

impl Days {
    pub fn contains(&self, day: i64) -> bool {
        day >= self.start && day < self.end
    }
}

/// A Statistics row's scope of the sheet (`LibraryStatsSelection`): the one
/// camera, lens, histogram bar, folder, rail set, cull verdict or capture day
/// it names, within the page's days. Applying one clears every other
/// narrowing, as the Mac's `applyStatsSelection` does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub camera: Option<Camera>,
    pub lens: Option<String>,
    pub stat: Option<StatFilter>,
    /// A folder's relative path; empty at the root.
    pub folder: Option<String>,
    pub days: Option<Days>,
    /// A KPI card's rail set: Picks, Rejected or Unrated.
    pub set: Option<Set>,
    /// One cull verdict's frames: a CULLING metric row.
    pub cull: Option<CullFilter>,
    /// Only frames with a capture day: the calendar's own rows.
    pub dated: bool,
}

/// One active narrowing, as the chip row shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chip {
    Set(Set),
    Camera(Camera),
    Lens(String),
    Stat(String),
    Folder(String),
    Days(String),
    Dated(String),
    Search,
}

impl Chip {
    pub fn label(&self, search: &str) -> String {
        match self {
            Chip::Set(set) => set.title().to_string(),
            Chip::Camera(Camera::Named(name)) => name.clone(),
            Chip::Camera(Camera::Unknown) => "Unknown camera".into(),
            Chip::Lens(lens) => lens.clone(),
            Chip::Stat(title) | Chip::Days(title) | Chip::Dated(title) => title.clone(),
            Chip::Folder(path) => {
                let name = path.rsplit('/').next().unwrap_or(path);
                if name.is_empty() { "Library root".into() } else { name.to_string() }
            }
            Chip::Search => format!("“{search}”"),
        }
    }
}

/// What an import did, in words the Library shows (`LibraryFileReport`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub failures: Vec<String>,
}

impl ImportReport {
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.imported > 0 {
            parts.push(if self.imported == 1 { "Imported 1 photograph".into() } else { format!("Imported {} photographs", self.imported) });
        }
        if self.skipped > 0 {
            parts.push(format!("skipped {}", self.skipped));
        }
        if !self.failures.is_empty() {
            parts.push(self.failures.iter().take(2).cloned().collect::<Vec<_>>().join("; "));
            if self.failures.len() > 2 {
                parts.push(format!("and {} more", self.failures.len() - 2));
            }
        }
        if parts.is_empty() { "Nothing to import".into() } else { parts.join("; ") }
    }
}

/// The Library: one root, read as it is.
#[derive(Clone, Debug, Default)]
pub struct Browse {
    root: Option<PathBuf>,
    photos: Vec<Browsed>,
    folders: Vec<Folder>,
    set: Set,
    search: String,
    folder: Option<String>,
    sort: Sort,
    selection: Selection,
    known: Known,
    /// Why the root couldn't be read, if it couldn't.
    failure: Option<String>,
    /// The scan's count of photographs, before filters.
    scanned: usize,
    /// OpenPhotoCull's stored measurements, by photograph path.
    analysis: HashMap<String, Analysis>,
    /// The cull chips narrowing the sheet; independent of the rail's set.
    review: BTreeSet<CullFilter>,
    /// The Statistics page's scope of the sheet: one camera, lens, histogram
    /// bar or capture days. Independent of the rail's set.
    camera: Option<Camera>,
    lens: Option<String>,
    stat: Option<StatFilter>,
    days: Option<Days>,
    /// Only frames with a capture day (`requiresCaptureDate`).
    dated: bool,
    /// The thresholds the verdicts and counts read (`CullSettings`).
    settings: Settings,
    /// What `shown()` gave last, with its stamp, as indices into `photos`.
    /// Rendering, selection, thumbnails and culling ask repeatedly; warm list
    /// costs copy of indices.
    shown_cache: std::cell::RefCell<Option<(u64, Vec<usize>)>>,
    /// Bumped by every mutator `shown()` reads: tree, marks, analysis,
    /// narrowings, sort.
    generation: u64,
}

impl Browse {
    pub fn new() -> Browse {
        Browse::default()
    }

    // MARK: The root

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Sets the root and forgets the tree read under the last one. The scan
    /// is the front end's next call.
    pub fn set_root(&mut self, root: Option<PathBuf>) {
        if self.root == root {
            return;
        }
        self.touch();
        self.root = root;
        self.photos.clear();
        self.folders.clear();
        self.analysis.clear();
        self.selection = Selection::default();
        self.folder = None;
        self.failure = None;
        self.scanned = 0;
    }

    pub fn known(&self) -> &Known {
        &self.known
    }

    pub fn set_known(&mut self, known: Known) {
        self.known = known;
    }

    /// Something the shown list reads changed: its cached list is stale.
    fn touch(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// Cache key: generation, plus digest of marks a sidecar write changes in
    /// place and of the tree's length. Cheap, no alloc, catches a mutator that
    /// forgot `touch()`.
    fn stamp(&self) -> u64 {
        let mut digest = 0xcbf2_9ce4_8422_2325u64 ^ self.generation;
        digest = (digest ^ self.photos.len() as u64).wrapping_mul(0x0100_0000_01b3);
        digest = (digest ^ self.analysis.len() as u64).wrapping_mul(0x0100_0000_01b3);
        for photo in &self.photos {
            let flag = match photo.flag {
                Some(Flag::Pick) => 1,
                Some(Flag::Reject) => 2,
                None => 0,
            };
            let marks = photo.rating as u64 | (flag << 3) | ((photo.missing as u64) << 5);
            digest = (digest ^ marks).wrapping_mul(0x0100_0000_01b3);
        }
        digest
    }

    /// Why the root couldn't be listed, if it couldn't.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    // MARK: Reading the tree

    /// Reads the tree under the root again, with the sidecars beside each
    /// photograph: its photographs, every folder with its count, and the
    /// remembered paths no longer there. Returns how many photographs were
    /// found. The selection is pruned to what is still shown.
    pub fn scan(&mut self, pairing: bool, sidecars: bool) -> Result<usize, String> {
        // Before the tree goes: the cache's indices point at it, and both
        // early returns below leave it empty.
        self.touch();
        self.failure = None;
        self.photos.clear();
        self.folders.clear();
        self.scanned = 0;
        let Some(root) = self.root.clone() else {
            self.selection = Selection::default();
            return Ok(0);
        };
        if !root.is_dir() {
            let reason = format!("“{}” is not there.", root.display());
            self.failure = Some(reason.clone());
            return Err(reason);
        }
        let walked = walk(&root, pairing);
        let mut photos: Vec<Browsed> = Vec::with_capacity(walked.photos.len());
        let mut found: HashSet<String> = HashSet::with_capacity(walked.photos.len());
        for (file, folder) in walked.photos {
            found.insert(key_of(&file.path));
            let (variant, defaults_version, rating, flag, edited, problem) = read_marks(&file.path, sidecars);
            photos.push(Browsed { file, folder, rating, flag, edited, problem, missing: false, variant, defaults_version });
        }
        // Remembered paths that are no longer here stay, under Missing, with
        // the marks they had when they went offline.
        for path in self.known.paths.iter() {
            if found.contains(path) {
                continue;
            }
            let path = PathBuf::from(path);
            if !path.starts_with(&root) {
                continue;
            }
            let mark = self.known.mark(&path);
            let folder = relative(path.parent().unwrap_or(&root), &root);
            photos.push(Browsed {
                file: PhotoFile::new(path, None),
                folder,
                rating: mark.rating,
                flag: mark.flag,
                edited: false,
                problem: None,
                missing: true,
                variant: None,
                defaults_version: LATEST_DEFAULTS,
            });
        }
        photos.sort_by(|a, b| folder::standard_compare(&key_of(&a.file.path), &key_of(&b.file.path)));
        let mut counts: HashMap<String, usize> = HashMap::new();
        for photo in &photos {
            if !photo.missing {
                *counts.entry(photo.folder.clone()).or_default() += 1;
                self.known.set(&photo.file.path, photo.rating, photo.flag);
            }
        }
        self.folders = walked
            .folders
            .iter()
            .filter(|path| !path.is_empty())
            .map(|path| Folder {
                name: path.rsplit('/').next().unwrap_or(path).to_string(),
                depth: path.matches('/').count(),
                count: counts.get(path).copied().unwrap_or(0),
                path: path.clone(),
            })
            .collect();
        self.folders.sort_by(|a, b| folder::standard_compare(&a.path, &b.path));
        self.scanned = photos.len();
        self.photos = photos;
        self.prune_selection();
        Ok(self.scanned)
    }

    // MARK: What it shows

    pub fn photos(&self) -> &[Browsed] {
        &self.photos
    }

    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// How many photographs the scan found, missing ones included.
    pub fn scanned(&self) -> usize {
        self.scanned
    }

    pub fn set(&self) -> Set {
        self.set
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn folder_filter(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn selection_mut(&mut self) -> &mut Selection {
        &mut self.selection
    }

    pub fn current(&self) -> Option<&Browsed> {
        let current = self.selection.current()?;
        self.photos.iter().find(|p| p.file.path == current.photo)
    }

    /// A rail set; choosing one clears the cull chips, as the Mac's rail does.
    pub fn set_set(&mut self, set: Set) {
        if self.set != set || !self.review.is_empty() {
            self.set = set;
            self.review.clear();
            self.touch();
            self.prune_selection();
        }
    }

    pub fn set_search(&mut self, search: impl Into<String>) {
        let search = search.into();
        if self.search != search {
            self.search = search;
            self.touch();
            self.prune_selection();
        }
    }

    /// Shows one folder, or the whole tree with `None`.
    pub fn set_folder(&mut self, folder: Option<String>) {
        if self.folder != folder {
            self.folder = folder;
            self.touch();
            self.prune_selection();
        }
    }

    pub fn set_sort(&mut self, sort: Sort) {
        if self.sort != sort {
            self.sort = sort;
            self.touch();
        }
    }

    /// Every photograph the rail, the folder scope and the search let
    /// through, in the chosen order. Kept until anything it reads changes:
    /// rendering, selection, thumbnails and culling ask for it repeatedly.
    pub fn shown(&self) -> Vec<&Browsed> {
        let stamp = self.stamp();
        if let Some((cached, indices)) = self.shown_cache.borrow().as_ref()
            && *cached == stamp
        {
            return indices.iter().map(|&index| &self.photos[index]).collect();
        }
        let indices = self.shown_indices();
        *self.shown_cache.borrow_mut() = Some((stamp, indices.clone()));
        indices.into_iter().map(|index| &self.photos[index]).collect()
    }

    /// `shown()`'s indices, in its order.
    fn shown_indices(&self) -> Vec<usize> {
        let tokens: Vec<String> = self.search.to_lowercase().split_whitespace().map(str::to_string).collect();
        // Each path's key made once: a sort comparison reads it, not a new
        // String per comparison.
        let keys: Vec<String> = self.photos.iter().map(|photo| key_of(&photo.file.path)).collect();
        let mut list: Vec<usize> = (0..self.photos.len())
            .filter(|&index| {
                let photo = &self.photos[index];
                if !photo.matches(self.set) {
                    return false;
                }
                if let Some(folder) = &self.folder
                    && &photo.folder != folder
                {
                    return false;
                }
                if !tokens.is_empty() {
                    let haystack = format!("{} {}", photo.file.name, photo.folder).to_lowercase();
                    if !tokens.iter().all(|token| haystack.contains(token)) {
                        return false;
                    }
                }
                if !self.review.is_empty() {
                    let Some(analysis) = self.analysis.get(&keys[index]) else { return false };
                    if !self.review.iter().all(|filter| filter.matches(analysis, &self.settings)) {
                        return false;
                    }
                }
                let analysis = self.analysis.get(&keys[index]);
                if let Some(camera) = &self.camera {
                    match (camera, analysis.and_then(|analysis| analysis.camera.as_deref())) {
                        (Camera::Named(name), Some(found)) if found == name => {}
                        (Camera::Unknown, None) if analysis.is_some() => {}
                        _ => return false,
                    }
                }
                if let Some(lens) = &self.lens
                    && analysis.and_then(|analysis| analysis.lens.as_deref()) != Some(lens.as_str())
                {
                    return false;
                }
                if let Some(stat) = &self.stat
                    && !analysis.is_some_and(|analysis| stat.matches(analysis))
                {
                    return false;
                }
                if let Some(days) = &self.days
                    && !day_of(analysis, self.photos[index].file.modified).is_some_and(|day| days.contains(day))
                {
                    return false;
                }
                if self.dated && day_of(analysis, self.photos[index].file.modified).is_none() {
                    return false;
                }
                true
            })
            .collect();
        list.sort_by(|&a, &b| self.compare_at(a, b, &keys));
        // Duplicate members hang on their group's first shown frame.
        let groups: Vec<Option<String>> = list
            .iter()
            .map(|&index| self.analysis.get(&keys[index]).and_then(|analysis| analysis.duplicate_group_id.clone()))
            .collect();
        if groups.iter().any(Option::is_some) {
            let order = cull::duplicate_order(&groups);
            return order.into_iter().map(|index| list[index]).collect();
        }
        list
    }

    /// `photos[a]` against `photos[b]`, their path keys at hand.
    fn compare_at(&self, a: usize, b: usize, keys: &[String]) -> std::cmp::Ordering {
        let (photo_a, photo_b) = (&self.photos[a], &self.photos[b]);
        match self.sort {
            Sort::Newest | Sort::Oldest => {
                let (av, bv) = (photo_a.file.modified, photo_b.file.modified);
                if av != bv {
                    let order = av.cmp(&bv);
                    return if self.sort == Sort::Newest { order.reverse() } else { order };
                }
            }
            Sort::Name => {
                let order = folder::standard_compare(&photo_a.file.name, &photo_b.file.name);
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
            Sort::Rating => {
                if photo_a.rating != photo_b.rating {
                    return photo_b.rating.cmp(&photo_a.rating);
                }
            }
        }
        folder::standard_compare(&keys[a], &keys[b])
    }

    /// How many photographs the set holds, whatever the folder scope and the
    /// search narrow to: the rail's counts.
    pub fn count(&self, set: Set) -> usize {
        self.photos.iter().filter(|p| p.matches(set)).count()
    }

    pub fn visible_count(&self) -> usize {
        self.shown().len()
    }

    /// The narrowings the chip row shows, the scope first as the Mac's bar
    /// has it.
    pub fn chips(&self) -> Vec<Chip> {
        let mut chips = Vec::new();
        if let Some(camera) = &self.camera {
            chips.push(Chip::Camera(camera.clone()));
        }
        if let Some(lens) = &self.lens {
            chips.push(Chip::Lens(lens.clone()));
        }
        if let Some(stat) = &self.stat {
            chips.push(Chip::Stat(stat.title.clone()));
        }
        if let Some(folder) = &self.folder {
            chips.push(Chip::Folder(folder.clone()));
        }
        if let Some(days) = &self.days {
            chips.push(Chip::Days(days.title.clone()));
        }
        if self.dated && self.days.is_none() {
            chips.push(Chip::Dated("Dated photographs".into()));
        }
        if !self.search.trim().is_empty() {
            chips.push(Chip::Search);
        }
        if self.set != Set::All {
            chips.push(Chip::Set(self.set));
        }
        chips
    }

    pub fn clear_chip(&mut self, chip: &Chip) {
        match chip {
            Chip::Set(_) => self.set_set(Set::All),
            Chip::Camera(_) => {
                self.camera = None;
                self.touch();
                self.prune_selection();
            }
            Chip::Lens(_) => {
                self.lens = None;
                self.touch();
                self.prune_selection();
            }
            Chip::Stat(_) => {
                self.stat = None;
                self.touch();
                self.prune_selection();
            }
            Chip::Folder(_) => self.set_folder(None),
            Chip::Days(_) => {
                self.days = None;
                self.touch();
                self.prune_selection();
            }
            Chip::Dated(_) => {
                self.dated = false;
                self.touch();
                self.prune_selection();
            }
            Chip::Search => self.set_search(""),
        }
    }

    /// Clears the sets, the cull chips, the Statistics scope, the folder
    /// scope and the search. Marks stay.
    pub fn clear_filters(&mut self) {
        self.set = Set::All;
        self.review.clear();
        self.camera = None;
        self.lens = None;
        self.stat = None;
        self.days = None;
        self.dated = false;
        self.folder = None;
        self.search.clear();
        self.touch();
        self.prune_selection();
    }

    // MARK: The Statistics page's scope

    pub fn camera_filter(&self) -> Option<&Camera> {
        self.camera.as_ref()
    }

    pub fn lens_filter(&self) -> Option<&str> {
        self.lens.as_deref()
    }

    pub fn stat_filter(&self) -> Option<&StatFilter> {
        self.stat.as_ref()
    }

    pub fn date_filter(&self) -> Option<&Days> {
        self.days.as_ref()
    }

    /// Whether a Statistics row narrows the sheet.
    pub fn has_scope(&self) -> bool {
        self.camera.is_some() || self.lens.is_some() || self.stat.is_some() || self.days.is_some() || self.dated
    }

    /// Applies a Statistics row's scope: the sheet shows it, and the rail's
    /// set, the cull chips, the search and the folder choice give way.
    pub fn apply_scope(&mut self, scope: Scope) {
        self.camera = scope.camera;
        self.lens = scope.lens;
        self.stat = scope.stat;
        self.days = scope.days;
        self.folder = scope.folder;
        self.set = scope.set.unwrap_or(Set::All);
        self.review = scope.cull.into_iter().collect();
        self.dated = scope.dated;
        self.search.clear();
        self.touch();
        self.prune_selection();
    }

    /// Drops the row's scope; the folder choice, the search and the rail's
    /// set stay.
    pub fn clear_scope(&mut self) {
        if self.has_scope() {
            self.camera = None;
            self.lens = None;
            self.stat = None;
            self.days = None;
            self.dated = false;
            self.touch();
            self.prune_selection();
        }
    }

    // MARK: Culling

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        if self.settings != settings {
            self.settings = settings;
            self.touch();
            self.prune_selection();
        }
    }

    /// The cull chips narrowing the sheet, in the Mac's order.
    pub fn review_filters(&self) -> Vec<CullFilter> {
        CullFilter::ALL.into_iter().filter(|filter| self.review.contains(filter)).collect()
    }

    pub fn has_review_filters(&self) -> bool {
        !self.review.is_empty()
    }

    /// Adds or removes one cull chip, as clicking it does; either way the
    /// selection is pruned to what still shows.
    pub fn toggle_review(&mut self, filter: CullFilter) {
        if !self.review.remove(&filter) {
            self.review.insert(filter);
        }
        self.touch();
        self.prune_selection();
    }

    pub fn clear_review(&mut self) {
        if !self.review.is_empty() {
            self.review.clear();
            self.touch();
            self.prune_selection();
        }
    }

    pub fn analysis(&self, photo: &Path) -> Option<&Analysis> {
        self.analysis.get(&key_of(photo))
    }

    pub fn set_analysis(&mut self, photo: &Path, analysis: Analysis) {
        self.analysis.insert(key_of(photo), analysis);
        self.touch();
    }

    /// Many analyses at once: one invalidation for the batch.
    pub fn set_analyses(&mut self, entries: Vec<(PathBuf, Analysis)>) {
        if entries.is_empty() {
            return;
        }
        for (photo, analysis) in entries {
            self.analysis.insert(key_of(&photo), analysis);
        }
        self.touch();
    }

    pub fn clear_analysis(&mut self, photo: &Path) {
        self.analysis.remove(&key_of(photo));
        self.touch();
    }

    /// Duplicate and scene labels after a regroup, without decoding again.
    pub fn set_grouping(&mut self, photo: &Path, duplicate: Option<String>, scene: Option<String>) {
        if let Some(analysis) = self.analysis.get_mut(&key_of(photo)) {
            analysis.duplicate_group_id = duplicate;
            analysis.scene_group_id = scene;
            self.touch();
        }
    }

    /// How many photographs the chip names (`count(_ CullFilter)`).
    pub fn count_cull(&self, filter: CullFilter) -> usize {
        self.photos
            .iter()
            .filter(|photo| self.analysis.get(&key_of(&photo.file.path)).is_some_and(|analysis| filter.matches(analysis, &self.settings)))
            .count()
    }

    pub fn analyzed_count(&self) -> usize {
        self.photos.iter().filter(|photo| self.analysis.contains_key(&key_of(&photo.file.path))).count()
    }

    /// Every photograph in the same duplicate group, this one included.
    pub fn duplicate_members(&self, photo: &Path) -> Vec<&Browsed> {
        let Some(group) = self.analysis(photo).and_then(|analysis| analysis.duplicate_group_id.clone()) else {
            return self.photos.iter().filter(|p| p.file.path == photo).collect();
        };
        self.photos
            .iter()
            .filter(|p| self.analysis(&p.file.path).and_then(|a| a.duplicate_group_id.as_deref()) == Some(group.as_str()))
            .collect()
    }

    /// The sharpest frame of a duplicate group; OpenPhotoCull's Pick Best uses
    /// the Laplacian variance for the same reason.
    pub fn best_duplicate(&self, photo: &Path) -> Option<&Browsed> {
        self.duplicate_members(photo).into_iter().max_by(|a, b| {
            let sharpness = |photo: &Browsed| self.analysis(&photo.file.path).and_then(|a| a.blur.as_ref()).map_or(0.0, |blur| blur.laplacian_variance);
            sharpness(a).total_cmp(&sharpness(b))
        })
    }

    /// The items a keyboard mark acts on: the selection in the grid's order,
    /// else the current photograph.
    pub fn targets(&self) -> Vec<Item> {
        let order: Vec<Item> = self.shown().iter().map(|p| p.item()).collect();
        let selected = self.selection.ordered(&order);
        if !selected.is_empty() {
            return selected;
        }
        self.selection.current().cloned().into_iter().collect()
    }

    /// A plain click selects one and makes it current; Ctrl/Cmd toggles;
    /// Shift extends from the last click.
    pub fn click(&mut self, item: &Item, command: bool, shift: bool) {
        let order: Vec<Item> = self.shown().iter().map(|p| p.item()).collect();
        if command {
            self.selection.toggle(item, Some(&order));
        } else if shift {
            self.selection.extend_to(item, &order);
        } else {
            self.selection.select(item);
        }
    }

    pub fn select_all(&mut self) {
        let order: Vec<Item> = self.shown().iter().map(|p| p.item()).collect();
        self.selection.select_all(&order);
    }

    /// Nothing current yet: the first shown photograph is.
    fn prune_selection(&mut self) {
        let shown: HashSet<Item> = self.shown().iter().map(|p| p.item()).collect();
        self.selection.prune(&shown);
        let first = self.shown().first().map(|photo| photo.item());
        if self.selection.current().is_none() && let Some(item) = first {
            self.selection.select(&item);
        }
    }

    // MARK: Marks

    /// Rates `items`, 0 (none) to 5 stars, in their sidecars. Returns how many
    /// changed and the first reason one couldn't be saved.
    pub fn set_rating(&mut self, items: &[Item], stars: i64, app: &str) -> (usize, Option<String>) {
        let stars = stars.clamp(0, 5) as u8;
        self.write_marks(items, Some(stars), None, app)
    }

    /// Raises or lowers the rating of `items` (`]` and `[`).
    pub fn change_rating(&mut self, items: &[Item], by: i64, app: &str) -> (usize, Option<String>) {
        let mut changed = 0;
        let mut failure = None;
        for item in items {
            let Some(photo) = self.photos.iter().find(|p| p.file.path == item.photo) else { continue };
            let stars = (photo.rating as i64 + by).clamp(0, 5) as u8;
            let (did, why) = self.write_marks(std::slice::from_ref(item), Some(stars), None, app);
            changed += did;
            failure = failure.or(why);
        }
        (changed, failure)
    }

    pub fn set_flag(&mut self, items: &[Item], flag: Option<Flag>, app: &str) -> (usize, Option<String>) {
        self.write_marks(items, None, Some(flag), app)
    }

    /// Writes a rating, a flag or both into each item's sidecar, and into the
    /// known table, so a file gone offline keeps them.
    fn write_marks(&mut self, items: &[Item], rating: Option<u8>, flag: Option<Option<Flag>>, app: &str) -> (usize, Option<String>) {
        let mut changed = 0;
        let mut failure = None;
        for item in items {
            let Some(index) = self.photos.iter().position(|p| p.file.path == item.photo) else { continue };
            let photo = self.photos[index].clone();
            if photo.missing {
                continue;
            }
            let next_rating = rating.unwrap_or(photo.rating);
            let next_flag = flag.unwrap_or(photo.flag);
            if next_rating == photo.rating && next_flag == photo.flag {
                continue;
            }
            let variant = photo.variant.clone().unwrap_or_else(new_variant_id);
            let patch = Patch {
                primary: photo.variant.is_none(),
                rating: rating.map(|stars| stars as i64),
                flag: flag.map(|f| f),
                ..Patch::new(variant, photo.defaults_version, app)
            };
            let written = sidecar::read_raw(&photo.file.path)
                .map_err(|problem| problem.message(&photo.file.name))
                .and_then(|raw| patch.applied(raw.as_ref()).map_err(|problem| problem.message(&photo.file.name)))
                .and_then(|next| sidecar::write_raw(&photo.file.path, next.as_ref()).map_err(|e| e.to_string()));
            match written {
                Ok(()) => {
                    let photo = &mut self.photos[index];
                    photo.rating = next_rating;
                    photo.flag = next_flag;
                    let path = photo.file.path.clone();
                    self.known.set(&path, next_rating, next_flag);
                    changed += 1;
                }
                Err(reason) => {
                    failure.get_or_insert(reason);
                }
            }
        }
        if changed > 0 {
            self.touch();
        }
        (changed, failure)
    }

    // MARK: Deleting

    /// What Delete acts on: each chosen photograph's file, with its sidecar
    /// (`DeletePlan`). Missing photographs and duplicates beyond the first
    /// variant aren't files of their own here.
    pub fn delete_plan(&self, items: &[Item]) -> DeletePlan {
        let chosen: Vec<Item> = items
            .iter()
            .filter(|item| item.variant.is_none())
            .filter(|item| self.photos.iter().any(|photo| photo.file.path == item.photo && !photo.missing))
            .cloned()
            .collect();
        DeletePlan::new(&chosen, |_| Vec::new(), |_| None)
    }

    /// Whether a file of `plan` sits on a volume without a bin: the delete
    /// is permanent, so it's always asked first.
    pub fn delete_is_permanent(&self, plan: &DeletePlan, bin: &dyn Bin) -> bool {
        plan.files.iter().any(|file| !bin.available(file.parent().unwrap_or(file)))
    }

    /// The question before deleting `plan`.
    pub fn delete_question(&self, plan: &DeletePlan, permanent: bool, bin: &dyn Bin) -> Question {
        plan.question(Item::file_name, permanent, bin.name())
    }

    /// Moves each file of `plan` to `bin` (or removes it when the volume has
    /// none), returning where each went for Undo. A file that can't go is
    /// reported and the rest still do.
    pub fn delete(&self, plan: &DeletePlan, permanent: bool, bin: &mut dyn Bin) -> (Vec<(PathBuf, PathBuf)>, Option<String>) {
        let mut moved = Vec::new();
        let mut failure = None;
        for photo in &plan.files {
            for file in plan.files_of(photo) {
                if !file.exists() {
                    continue;
                }
                let result = if permanent { bin.remove(&file).map(|_| file.clone()) } else { bin.trash(&file) };
                match result {
                    Ok(landed) => {
                        if !permanent {
                            moved.push((landed, file));
                        }
                    }
                    Err(error) => {
                        failure.get_or_insert(format!("{}: {error}", file.display()));
                    }
                }
            }
        }
        (moved, failure)
    }

    /// Puts files Undo moved back where they were.
    pub fn restore(&self, moved: &[(PathBuf, PathBuf)], bin: &mut dyn Bin) -> usize {
        let mut back = 0;
        for (landed, original) in moved.iter().rev() {
            if bin.put_back(landed, original).is_ok() {
                back += 1;
            }
        }
        back
    }

    // MARK: Folders and imports

    /// Makes `name` under `parent` (the root when it's empty) and returns its
    /// relative path.
    pub fn new_folder(&self, parent: Option<&str>, name: &str) -> Result<String, String> {
        let root = self.root.as_deref().ok_or("Choose a Library folder first.")?;
        let name = name.trim();
        if name.is_empty() || name.starts_with('.') || name.contains('/') || name.contains(':') {
            return Err("Use a name without slashes or a leading dot.".into());
        }
        let parent_folder = parent.unwrap_or("");
        let destination = if parent_folder.is_empty() { root.to_path_buf() } else { root.join(parent_folder) };
        if !destination.is_dir() {
            return Err(format!("“{parent_folder}” is not there."));
        }
        let folder = destination.join(name);
        if folder.exists() {
            return Err(format!("“{name}” already exists."));
        }
        std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
        Ok(if parent_folder.is_empty() { name.to_string() } else { format!("{parent_folder}/{name}") })
    }

    /// Copies photographs and their `.negs` sidecars, or whole folders of
    /// them, into `destination`. Originals stay where they are.
    pub fn import(&self, sources: &[PathBuf], destination: &Path) -> ImportReport {
        let mut report = ImportReport::default();
        for source in sources {
            if source.is_dir() {
                copy_folder(source, destination, &mut report);
            } else if folder::is_photo(source) {
                copy_photo(source, destination, &mut report);
            } else {
                report.skipped += 1;
            }
        }
        report
    }
}

/// The tree under `root`: every photograph with the folder holding it, and
/// every folder's relative path. Hidden folders, links and packages are
/// skipped (`MediaLibrary.walk`).
fn walk(root: &Path, pairing: bool) -> Walked {
    let mut walked = Walked::default();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((directory, depth)) = stack.pop() {
        if depth > MAX_DEPTH || !seen.insert(directory.clone()) {
            continue;
        }
        if let Ok(listing) = folder::listing(&directory, pairing) {
            let folder = relative(&directory, root);
            walked.photos.extend(listing.photos.into_iter().map(|file| (file, folder.clone())));
        }
        let Ok(entries) = std::fs::read_dir(&directory) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_dir() || kind.is_symlink() {
                continue;
            }
            let child = directory.join(&name);
            walked.folders.push(relative(&child, root));
            stack.push((child, depth + 1));
        }
    }
    finish_walk(&mut walked);
    walked
}

#[derive(Default)]
struct Walked {
    photos: Vec<(PhotoFile, String)>,
    folders: Vec<String>,
}

/// Every folder's path, the root's empty sentinel included, in one order.
fn finish_walk(walked: &mut Walked) {
    walked.folders.push(String::new());
    walked.folders.sort();
    walked.folders.dedup();
}

/// `path`'s relative path under `root`; the root itself is empty.
fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root).map(|tail| tail.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

/// A sidecar's marks, and what a write needs to patch it.
#[allow(clippy::type_complexity)]
fn read_marks(photo: &Path, sidecars: bool) -> (Option<String>, i64, u8, Option<Flag>, bool, Option<String>) {
    if !sidecars {
        return (None, LATEST_DEFAULTS, 0, None, false, None);
    }
    match sidecar::read(photo) {
        Ok(None) => (None, LATEST_DEFAULTS, 0, None, false, None),
        Ok(Some(found)) => match found.variants.first() {
            Some(first) => (Some(first.id.clone()), found.defaults_version, first.rating, first.flag, first.edits.is_some(), None),
            None => (None, found.defaults_version, 0, None, false, None),
        },
        Err(problem) => {
            let name = photo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (None, LATEST_DEFAULTS, 0, None, false, Some(problem.message(&name)))
        }
    }
}

/// A variant id for a sidecar that had none: 8 lowercase hex digits, as macOS
/// makes them.
fn new_variant_id() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mixed = (nanos as u64) ^ ((std::process::id() as u64) << 32);
    format!("{:08x}", (mixed ^ (mixed >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15) as u32)
}

/// A file's date as `12 Nov 2026, 14:03`, UTC as the file system wrote it
/// (`LibraryDetails`'s Modified row).
///
/// Falls back to the seconds since the epoch before 1970.
///
/// Argument is the time to show. Returns the words.
pub fn modified_text(time: SystemTime) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => -(before.duration().as_secs() as i64),
    };
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!("{day} {} {year}, {:02}:{:02}", MONTHS[(month - 1) as usize], of_day / 3600, (of_day % 3600) / 60)
}

/// Howard Hinnant's days-from-civil, inverted: 1970-01-01 is day 0.
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// A free name beside `destination`: `IMG_0412 (2).CR3` (`LibraryImporter`).
fn free_name(destination: &Path, name: &str) -> PathBuf {
    let candidate = destination.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for number in 2..10_000usize {
        let candidate = destination.join(format!("{stem} ({number}){extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    candidate
}

fn copy_photo(source: &Path, destination: &Path, report: &mut ImportReport) {
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let target = free_name(destination, &name);
    match std::fs::copy(source, &target) {
        Ok(_) => report.imported += 1,
        Err(error) => {
            report.failures.push(format!("{name}: {error}"));
            return;
        }
    }
    let sidecar = sidecar::sidecar_path(source);
    if sidecar.exists() {
        let beside = sidecar::sidecar_path(&target);
        if let Err(error) = std::fs::copy(&sidecar, &beside) {
            report.failures.push(format!("{}: {error}", sidecar.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
        }
    }
}

/// A chosen folder is recreated with only its photographs and `.negs` files.
fn copy_folder(source: &Path, destination: &Path, report: &mut ImportReport) {
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.is_empty() || destination.starts_with(source) {
        report.failures.push("Choose a destination outside the folder being imported.".into());
        return;
    }
    let target = free_name(destination, &name);
    if let Err(error) = std::fs::create_dir_all(&target) {
        report.failures.push(format!("{name}: {error}"));
        return;
    }
    for entry in std::fs::read_dir(source).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            copy_folder(&path, &target, report);
        } else if folder::is_photo(&path) {
            copy_photo(&path, &target, report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("negs-browse-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shoot-a")).unwrap();
        std::fs::create_dir_all(dir.join("shoot-b")).unwrap();
        std::fs::create_dir_all(dir.join("shoot-b/empty")).unwrap();
        for (path, rating) in [("one.jpg", 3u8), ("shoot-a/two.jpg", 5), ("shoot-a/three.cr3", 0), ("shoot-b/four.jpg", 1)] {
            let file = dir.join(path);
            std::fs::write(&file, b"x").unwrap();
            if rating > 0 {
                let patch = Patch { rating: Some(rating as i64), ..Patch::new("abcdef01", LATEST_DEFAULTS, "test") };
                let next = patch.applied(None).unwrap();
                sidecar::write_raw(&file, next.as_ref()).unwrap();
            }
        }
        dir
    }

    fn browsed(tag: &str) -> (Browse, PathBuf) {
        let root = tree(tag);
        let mut browse = Browse::new();
        browse.set_root(Some(root.clone()));
        browse.scan(true, true).unwrap();
        (browse, root)
    }

    #[test]
    fn the_tree_lists_every_folder_and_photographs_with_their_marks() {
        let (browse, root) = browsed("tree");
        assert_eq!(browse.scanned(), 4);
        let folders: Vec<(&str, usize, usize)> = browse.folders().iter().map(|f| (f.name.as_str(), f.depth, f.count)).collect();
        assert_eq!(folders, [("shoot-a", 0, 2), ("shoot-b", 0, 1), ("empty", 1, 0)]);
        assert_eq!(browse.count(Set::All), 4);
        assert_eq!(browse.count(Set::Unrated), 1, "three.cr3 has no sidecar");
        assert_eq!(browse.count(Set::Picks), 0);
        assert_eq!(browse.count(Set::FiveStars), 1);
        let rated: Vec<(u8, Option<Flag>)> = browse.photos().iter().filter(|p| !p.missing).map(|p| (p.rating, p.flag)).collect();
        assert_eq!(rated, [(3, None), (0, None), (5, None), (1, None)], "Finder's order, root first");
        assert_eq!(browse.photos()[1].folder_label(), "shoot-a");
        assert_eq!(browse.photos()[0].folder_label(), "Library root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn sets_search_and_a_folder_narrow_what_shows() {
        let (mut browse, root) = browsed("narrow");
        browse.set_set(Set::FiveStars);
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.chips(), [Chip::Set(Set::FiveStars)]);
        browse.set_set(Set::All);
        browse.set_search("shoot-a");
        assert_eq!(browse.shown().len(), 2, "the folder is part of what search reads");
        browse.set_search("three");
        assert_eq!(browse.shown().len(), 1);
        browse.set_search("");
        browse.set_folder(Some("shoot-a".into()));
        assert_eq!(browse.shown().len(), 2, "a folder shows its own photographs");
        assert_eq!(browse.chips()[0].label(""), "shoot-a");
        browse.clear_filters();
        assert!(browse.chips().is_empty());
        assert_eq!(browse.shown().len(), 4);
        browse.set_sort(Sort::Rating);
        let ratings: Vec<u8> = browse.shown().iter().map(|p| p.rating).collect();
        assert_eq!(ratings, [5, 3, 1, 0]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_statistics_scope_narrows_the_sheet_and_its_chips() {
        let (mut browse, root) = browsed("scope");
        let one = root.join("one.jpg");
        let two = root.join("shoot-a/two.jpg");
        let four = root.join("shoot-b/four.jpg");
        browse.set_analysis(&one, Analysis { capture_day: Some("2026-03-01".into()), camera: Some("Sony A7".into()), lens: Some("FE 24mm".into()), focal_length_mm: Some(20.0), ..Default::default() });
        browse.set_analysis(&two, Analysis { capture_day: Some("2026-03-02".into()), camera: Some("Fuji X-T5".into()), focal_length_mm: Some(85.0), ..Default::default() });
        browse.set_analysis(&four, Analysis { capture_day: Some("2026-03-03".into()), ..Default::default() });

        browse.apply_scope(Scope { camera: Some(Camera::Named("Sony A7".into())), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert_eq!(browse.chips(), [Chip::Camera(Camera::Named("Sony A7".into()))]);

        browse.apply_scope(Scope { camera: Some(Camera::Unknown), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1, "the analyzed frame with no camera name");
        assert_eq!(browse.shown()[0].name(), "four.jpg");

        browse.apply_scope(Scope { lens: Some("FE 24mm".into()), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);

        let bar = StatFilter { metric: crate::stats::Metric::Focal, index: 0, title: "≤ 24 mm".into() };
        browse.apply_scope(Scope { stat: Some(bar), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.chips(), [Chip::Stat("≤ 24 mm".into())]);

        let first = crate::stats::parse_day("2026-03-01").unwrap();
        let last = crate::stats::parse_day("2026-03-03").unwrap();
        let march = Days { start: first, end: last, title: "3 Mar 2026".into() };
        browse.apply_scope(Scope { days: Some(march), ..Scope::default() });
        assert_eq!(browse.shown().len(), 2, "half-open: the last day is not in it");
        assert!(!browse.has_review_filters());
        assert_eq!(browse.set(), Set::All);

        browse.set_set(Set::Picks);
        assert_eq!(browse.shown().len(), 0, "the rail's set narrows within the scope");
        browse.clear_filters();
        assert_eq!(browse.shown().len(), 4);
        assert!(!browse.has_scope());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn kpi_cull_and_calendar_scopes_narrow_the_sheet_too() {
        let (mut browse, root) = browsed("row-scope");
        let one = root.join("one.jpg");
        let two = root.join("shoot-a/two.jpg");
        let four = root.join("shoot-b/four.jpg");
        browse.set_analysis(&one, Analysis { capture_day: Some("2026-03-01".into()), blur: Some(crate::cull::Blur { laplacian_variance: 20.0, mean_tile_variance: 20.0, ..Default::default() }), ..Default::default() });
        browse.set_analysis(&two, Analysis { capture_day: Some("2026-03-02".into()), duplicate_group_id: Some("dup-1".into()), ..Default::default() });
        browse.set_analysis(&four, Analysis { capture_day: Some("2026-03-03".into()), ..Default::default() });

        let start = crate::stats::parse_day("2026-03-01").unwrap();
        let page = Days { start, end: crate::stats::parse_day("2026-03-03").unwrap(), title: "Mar 2026".into() };

        // A KPI card opens its rail set within the page's days.
        browse.apply_scope(Scope { set: Some(Set::FiveStars), days: Some(page), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "two.jpg");
        assert_eq!(browse.chips(), [Chip::Days("Mar 2026".into()), Chip::Set(Set::FiveStars)]);

        // A CULLING row opens that verdict alone.
        browse.apply_scope(Scope { cull: Some(CullFilter::Blurry), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert!(browse.has_review_filters() && browse.set() == Set::All);

        browse.apply_scope(Scope { cull: Some(CullFilter::Duplicates), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1, "a duplicate group opens on its first frame");

        // A calendar square opens its one day, dated.
        let day = Days { start, end: start + 1, title: "1 Mar 2026".into() };
        browse.apply_scope(Scope { dated: true, days: Some(day), ..Scope::default() });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert_eq!(browse.chips(), [Chip::Days("1 Mar 2026".into())]);

        // The calendar's summary opens every dated frame in the page's range.
        browse.apply_scope(Scope { dated: true, ..Scope::default() });
        assert_eq!(browse.shown().len(), 4, "every browsed file has a day");
        assert_eq!(browse.chips(), [Chip::Dated("Dated photographs".into())]);
        browse.clear_chip(&Chip::Dated("Dated photographs".into()));
        assert!(!browse.has_scope());

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cull_chips_narrow_the_sheet_and_duplicates_hang_on_their_groups_first_frame() {
        let (mut browse, root) = browsed("cull");
        let one = root.join("one.jpg");
        let four = root.join("shoot-b/four.jpg");
        let two = root.join("shoot-a/two.jpg");
        browse.set_analysis(&one, Analysis { blur: Some(crate::cull::Blur { laplacian_variance: 20.0, mean_tile_variance: 20.0, ..Default::default() }), ..Default::default() });
        browse.set_analysis(&two, Analysis { duplicate_group_id: Some("dup-1".into()), ..Default::default() });
        let mut grouped = Analysis { duplicate_group_id: Some("dup-1".into()), ..Default::default() };
        grouped.blur = Some(crate::cull::Blur { laplacian_variance: 900.0, ..Default::default() });
        browse.set_analysis(&four, grouped);

        assert_eq!(browse.analyzed_count(), 3);
        assert_eq!(browse.count_cull(CullFilter::Blurry), 1);
        assert_eq!(browse.count_cull(CullFilter::Duplicates), 2);
        browse.toggle_review(CullFilter::Blurry);
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        browse.toggle_review(CullFilter::Blurry);
        browse.toggle_review(CullFilter::Duplicates);
        assert_eq!(browse.shown().len(), 2);
        browse.clear_review();
        assert_eq!(browse.shown().len(), 4);
        browse.set_sort(Sort::Name);
        let order: Vec<&str> = browse.shown().iter().map(|p| p.name()).collect();
        assert_eq!(order, ["four.jpg", "two.jpg", "one.jpg", "three.cr3"], "the later duplicate joins its group's first frame");
        assert_eq!(browse.duplicate_members(&two).len(), 2);
        assert_eq!(browse.best_duplicate(&two).map(|photo| photo.name()), Some("four.jpg"), "the sharpest frame wins");

        browse.set_set(Set::Picks);
        assert!(!browse.has_review_filters(), "a rail set clears the cull chips");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_path_gone_from_disk_keeps_the_marks_it_had() {
        let (mut browse, root) = browsed("missing");
        let photo = root.join("shoot-a/two.jpg");
        std::fs::remove_file(&photo).unwrap();
        let known = browse.known().clone();
        browse.set_known(known);
        browse.scan(true, true).unwrap();
        assert_eq!(browse.count(Set::Missing), 1);
        let missing = browse.photos().iter().find(|p| p.missing).expect("missing");
        assert_eq!(missing.name(), "two.jpg");
        assert_eq!(missing.rating, 5, "the mark it had when it went offline");
        assert_eq!(browse.count(Set::FiveStars), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A scan that fails after the tree went shows nothing: the cache's
    /// indices are gone with it.
    #[test]
    fn a_failed_scan_shows_nothing() {
        let (mut browse, root) = browsed("failed-scan");
        assert_eq!(browse.shown().len(), 4, "warm");
        std::fs::remove_dir_all(&root).unwrap();
        assert!(browse.scan(true, true).is_err());
        assert!(browse.shown().is_empty());
    }

    /// Warm list follows every narrowing: none is served stale.
    #[test]
    fn a_warm_list_never_outlives_a_narrowing() {
        let (mut browse, root) = browsed("warm-narrow");
        assert_eq!(browse.shown().len(), 4, "warm");
        browse.set_search("three");
        assert_eq!(browse.shown().len(), 1, "search");
        browse.clear_filters();
        assert_eq!(browse.shown().len(), 4, "cleared search");
        browse.set_set(Set::Unrated);
        assert_eq!(browse.shown().len(), 1, "set");
        browse.set_set(Set::All);
        browse.set_folder(Some("shoot-a".into()));
        assert_eq!(browse.shown().len(), 2, "folder");
        browse.clear_filters();
        browse.set_sort(Sort::Rating);
        assert_eq!(browse.shown()[0].rating, 5, "sort");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Warm list follows a sidecar mark and new cull analysis.
    #[test]
    fn a_warm_list_never_outlives_a_mark_or_analysis() {
        let (mut browse, root) = browsed("warm-marks");
        let two = Item::photo(root.join("shoot-a/two.jpg"));
        browse.set_set(Set::FiveStars);
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.set_rating(std::slice::from_ref(&two), 2, "test"), (1, None));
        assert!(browse.shown().is_empty(), "two left Five Stars");
        browse.set_set(Set::All);
        let one = root.join("one.jpg");
        assert_eq!(browse.shown().len(), 4);
        browse.set_analysis(&one, Analysis { blur: Some(crate::cull::Blur { laplacian_variance: 0.0, mean_tile_variance: 0.0, ..Default::default() }), ..Default::default() });
        browse.toggle_review(CullFilter::Blurry);
        assert_eq!(browse.shown().len(), 1, "analysis reached the warm list");
        browse.clear_review();
        assert_eq!(browse.shown().len(), 4);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A mark changed in place, under the cache, still reaches the list: the
    /// digest, not a bump, makes it fresh.
    #[test]
    fn a_mark_changed_under_the_cache_still_shows() {
        let (mut browse, root) = browsed("stamp");
        browse.set_sort(Sort::Rating);
        assert_eq!(browse.shown()[0].rating, 5, "warm");
        let one = browse.photos.iter().position(|photo| photo.name() == "one.jpg").expect("one.jpg");
        browse.photos[one].rating = 0;
        let ratings: Vec<u8> = browse.shown().iter().map(|photo| photo.rating).collect();
        assert_eq!(ratings, [5, 1, 0, 0], "digest saw the mark");
        browse.photos.pop();
        assert_eq!(browse.shown().len(), 3, "digest saw the shorter tree");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rating_a_photograph_writes_its_sidecar_and_the_known_table() {
        let (mut browse, root) = browsed("marks");
        let two = Item::photo(root.join("shoot-a/two.jpg"));
        assert_eq!(browse.set_rating(std::slice::from_ref(&two), 2, "test"), (1, None));
        let found = sidecar::read(&two.photo).unwrap().expect("sidecar");
        assert_eq!(found.variants[0].rating, 2, "patched the variant it had");
        assert_eq!(browse.known().mark(&two.photo).rating, 2);
        assert_eq!(browse.set_flag(std::slice::from_ref(&two), Some(Flag::Pick), "test"), (1, None));
        let found = sidecar::read(&two.photo).unwrap().expect("sidecar");
        assert_eq!(found.variants[0].flag, Some(Flag::Pick));
        assert_eq!(browse.count(Set::Picks), 1);
        assert_eq!(browse.set_rating(std::slice::from_ref(&two), 0, "test"), (1, None));
        assert_eq!(sidecar::read(&two.photo).unwrap().expect("sidecar").variants[0].rating, 0);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_new_folder_and_an_import_stay_inside_the_root() {
        let (mut browse, root) = browsed("import");
        assert_eq!(browse.new_folder(None, "shoot-c").unwrap(), "shoot-c");
        assert_eq!(browse.new_folder(Some("shoot-a"), "nested").unwrap(), "shoot-a/nested");
        assert!(browse.new_folder(None, "shoot-c").unwrap_err().contains("already exists"));
        assert!(browse.new_folder(None, "../out").is_err());
        browse.scan(true, true).unwrap();
        assert!(browse.folders().iter().any(|f| f.name == "nested"));

        let source = std::env::temp_dir().join(format!("negs-browse-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&source);
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("five.jpg"), b"x").unwrap();
        std::fs::write(source.join("five.jpg.negs"), b"{}").unwrap();
        std::fs::write(source.join("notes.txt"), b"x").unwrap();
        let report = browse.import(&[source.join("five.jpg"), source.join("notes.txt")], &root.join("shoot-c"));
        assert_eq!(report.imported, 1);
        assert_eq!(report.skipped, 1);
        assert!(root.join("shoot-c/five.jpg").is_file());
        assert!(root.join("shoot-c/five.jpg.negs").is_file(), "the sidecar comes with it");
        let again = browse.import(&[source.join("five.jpg")], &root.join("shoot-c"));
        assert_eq!(again.imported, 1);
        assert!(root.join("shoot-c/five (2).jpg").is_file(), "a name already there gets a number");
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&source).unwrap();
    }

    #[test]
    fn a_modified_date_reads_as_the_details_rail_says_it() {
        assert_eq!(modified_text(UNIX_EPOCH), "1 Jan 1970, 00:00");
        assert_eq!(modified_text(UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000)), "14 Nov 2023, 22:13");
        assert_eq!(modified_text(UNIX_EPOCH + std::time::Duration::from_secs(1_702_944_780)), "19 Dec 2023, 00:13");
    }

    #[test]
    fn deleting_moves_the_file_and_its_sidecar_and_undo_puts_them_back() {
        let (browse, root) = browsed("delete");
        let trash = std::env::temp_dir().join(format!("negs-browse-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&trash);
        let mut bin = crate::delete::FolderBin::new(trash.clone());
        let two = Item::photo(root.join("shoot-a/two.jpg"));
        let plan = browse.delete_plan(std::slice::from_ref(&two));
        assert_eq!(plan.files, [root.join("shoot-a/two.jpg")]);
        assert!(!browse.delete_is_permanent(&plan, &bin));
        let question = browse.delete_question(&plan, false, &bin);
        assert_eq!(question.message, "Move “two.jpg” to the Trash?");
        let (moved, failure) = browse.delete(&plan, false, &mut bin);
        assert_eq!(failure, None);
        assert_eq!(moved.len(), 2, "the photograph and its sidecar");
        assert!(!root.join("shoot-a/two.jpg").exists());
        assert_eq!(browse.restore(&moved, &mut bin), 2);
        assert!(root.join("shoot-a/two.jpg").is_file());
        assert!(root.join("shoot-a/two.jpg.negs").is_file());
        assert!(browse.delete_plan(&[Item::photo(root.join("gone.jpg"))]).is_empty(), "a file not in the tree isn't deleted");
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&trash).unwrap();
    }

    #[test]
    fn the_known_table_round_trips_through_json() {
        let mut known = Known::default();
        known.set(Path::new("/p/a.jpg"), 3, Some(Flag::Reject));
        known.set(Path::new("/p/b.jpg"), 0, None);
        let read = Known::from_json(&known.to_json());
        assert_eq!(read, known);
        assert_eq!(read.mark(Path::new("/p/a.jpg")), KnownMark { rating: 3, flag: Some(Flag::Reject) });
        assert_eq!(Known::from_json(&Json::parse(b"{}").unwrap()), Known::default());
    }
}
