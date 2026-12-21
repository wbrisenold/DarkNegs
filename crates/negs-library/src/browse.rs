//! The Library as a virtual album tree: albums hold folders, folders hold
//! the paths of photographed imported into them, and each photograph stays
//! where it is on disk. The sidebar's sets, search, folder scope, selection,
//! and the marks that live in each photograph's sidecar read that catalog.
//!
//! Pure: nothing is scanned or written until the front end asks, the catalog
//! is handed in and out (`Catalog`), and the remembered paths of files gone
//! offline are too (`Known`), so the front end owns where they are kept.

use crate::catalog::Catalog;
use crate::cull::{self, Analysis, Filter as CullFilter, Settings};
use crate::delete::{Bin, DeletePlan, Question};
use crate::folder::{self, PhotoFile};
use crate::item::Item;
use crate::json::Json;
use crate::selection::Selection;
use crate::sidecar::{self, Flag, LATEST_DEFAULTS, Patch};
use crate::stats::{self, StatFilter};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A sidebar set: which photographs the rail shows (`LibraryFilter`). The
/// folder tree and a search narrow within it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "app matches every set exhaustively"
)]
pub enum Set {
    /// Every listed photograph.
    #[default]
    All,
    /// Photographs with no flag.
    Unflagged,
    /// Pick-flagged photographs.
    Picks,
    /// Maybe-flagged photographs.
    Maybe,
    /// Reject-flagged photographs.
    Rejected,
    /// Photographs with no rating.
    Unrated,
    /// Five-star photographs.
    FiveStars,
    /// Remembered paths no longer on disk.
    Missing,
}

impl Set {
    /// In the rail's order.
    pub const ALL: [Set; 8] = [
        Set::All,
        Set::Unflagged,
        Set::Picks,
        Set::Maybe,
        Set::Rejected,
        Set::Unrated,
        Set::FiveStars,
        Set::Missing,
    ];

    /// The row's word, as macOS titles it.
    pub fn title(self) -> &'static str {
        match self {
            Set::All => "All Assets",
            Set::Unflagged => "Unflagged",
            Set::Picks => "Picks",
            Set::Maybe => "Maybe",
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
            Set::Maybe => "maybe",
            Set::Rejected => "rejected",
            Set::Unrated => "unrated",
            Set::FiveStars => "fiveStar",
            Set::Missing => "missing",
        }
    }

    /// The set for a saved preference key.
    pub fn from_key(key: &str) -> Option<Set> {
        Set::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// The grid's order (`LibrarySort`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "app matches every sort exhaustively"
)]
pub enum Sort {
    /// Newest modified first.
    #[default]
    Newest,
    /// Oldest modified first.
    Oldest,
    /// By file name.
    Name,
    /// Highest rated first.
    Rating,
    /// Highest cull quality score first.
    Quality,
    /// Scenes in capture order, best frame first inside each scene.
    SceneRank,
}

impl Sort {
    /// Every sort in menu order.
    pub const ALL: [Sort; 6] = [
        Sort::Newest,
        Sort::Oldest,
        Sort::Name,
        Sort::Rating,
        Sort::Quality,
        Sort::SceneRank,
    ];

    /// The menu word for this sort.
    pub fn title(self) -> &'static str {
        match self {
            Sort::Newest => "Newest First",
            Sort::Oldest => "Oldest First",
            Sort::Name => "File Name",
            Sort::Rating => "Rating",
            Sort::Quality => "Best First",
            Sort::SceneRank => "Scene Rank",
        }
    }
}

/// One photograph on disk, as the Library lists it: once, whatever duplicates
/// its sidecar holds (those belong to Develop).
#[derive(Clone, Debug, PartialEq)]
pub struct Browsed {
    /// The photograph file.
    pub file: PhotoFile,
    /// The folder holding it, its `"Album/Folder"` scope.
    pub folder: String,
    /// 0 (unrated) to 5 stars.
    pub rating: u8,
    /// Pick, reject, or none.
    pub flag: Option<Flag>,
    /// Its sidecar keeps edits.
    pub edited: bool,
    /// Why its sidecar's marks aren't used: unreadable, or from a newer Negs.
    pub problem: Option<String>,
    /// A remembered path no longer on disk, kept with the marks it had.
    pub missing: bool,
    /// The sidecar's first variant, which a mark patches; `None` makes one.
    pub variant: Option<String>,
    /// Defaults version the sidecar was written against.
    pub defaults_version: i64,
}

impl Browsed {
    /// The item this row stands for.
    pub fn item(&self) -> Item {
        Item::photo(&self.file.path)
    }

    /// File name for display.
    pub fn name(&self) -> &str {
        &self.file.name
    }

    /// The folder's word for the inspector: its `"Album/Folder"` scope.
    pub fn folder_label(&self) -> &str {
        if self.folder.is_empty() {
            "Library root"
        } else {
            &self.folder
        }
    }

    /// Whether this row belongs to `set`.
    pub fn matches(&self, set: Set) -> bool {
        match set {
            Set::All => true,
            Set::Unflagged => self.flag.is_none() && !self.missing,
            Set::Picks => self.flag == Some(Flag::Pick),
            Set::Maybe => self.flag == Some(Flag::Maybe),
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
    /// Rating the photograph had.
    pub rating: u8,
    /// Flag the photograph had.
    pub flag: Option<Flag>,
}

/// Remembered paths under one root and the marks they had: a disconnected
/// drive does not erase the decisions made on it. One table per root, so
/// choosing another root starts separate tables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    /// Paths seen under the root.
    pub paths: BTreeSet<String>,
    /// Marks by path key.
    pub marks: BTreeMap<String, KnownMark>,
}

impl Known {
    /// Serializes the table.
    pub fn to_json(&self) -> Json {
        let marks = self
            .marks
            .iter()
            .map(|(path, mark)| {
                let flag = mark.flag.map_or(Json::Null, |f| Json::string(f.as_str()));
                (
                    path.clone(),
                    Json::from_pairs([
                        ("rating", Json::from(i64::from(mark.rating))),
                        ("flag", flag),
                    ]),
                )
            })
            .collect();
        Json::from_pairs([
            (
                "paths",
                Json::Array(self.paths.iter().cloned().map(Json::String).collect()),
            ),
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
                        rating: u8::try_from(
                            mark.get("rating").as_integer().unwrap_or(0).clamp(0, 5),
                        )
                        .unwrap_or(0),
                        flag: mark.get("flag").as_str().and_then(Flag::parse),
                    },
                );
            }
        }
        known
    }

    /// The remembered mark for `photo`.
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
    if let Some(day) = analysis
        .and_then(|analysis| analysis.capture_day.as_deref())
        .and_then(stats::parse_day)
    {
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
#[expect(
    clippy::exhaustive_enums,
    reason = "app matches known and unknown cameras exhaustively"
)]
pub enum Camera {
    /// Camera with this name.
    Named(String),
    /// Analyzed frames with no camera name.
    Unknown,
}

/// The capture days a Statistics row scopes the sheet by, half-open: the
/// first day to the day after the last (`LibraryStatsDateFilter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Days {
    /// First capture day, inclusive.
    pub start: i64,
    /// Last capture day, exclusive.
    pub end: i64,
    /// What the chip says: the page's range, or one calendar square's day.
    pub title: String,
}

impl Days {
    /// Whether `day` falls in this half-open range.
    pub fn contains(&self, day: i64) -> bool {
        day >= self.start && day < self.end
    }
}

/// A sidebar facet row: one camera or lens, its frames in the current album,
/// folder and search, and whether it is the measured-but-unnamed camera.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearFacet {
    /// Camera or lens name.
    pub name: String,
    /// Frames in this facet.
    pub count: usize,
    /// Measured-but-unnamed camera row.
    pub unknown: bool,
}

/// A capture-year facet row: the four-digit year, its frames, and the
/// half-open day range that filters the sheet to it. The year is the sheet's
/// capture day (`day_of`), so applying it never shows an uncounted frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YearFacet {
    /// Four-digit capture year.
    pub year: i32,
    /// Frames in this year.
    pub count: usize,
    /// Half-open days of the year.
    pub days: Days,
}

/// The sidebar's facet rows, built once per generation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facets {
    /// Camera facet rows.
    pub cameras: Vec<GearFacet>,
    /// Lens facet rows.
    pub lenses: Vec<GearFacet>,
    /// Year facet rows.
    pub years: Vec<YearFacet>,
}

/// A Statistics row's scope of the sheet (`LibraryStatsSelection`): the one
/// camera, lens, histogram bar, folder, rail set, cull verdict or capture day
/// it names, within the page's days. Applying one clears every other
/// narrowing, as the Mac's `applyStatsSelection` does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// Camera to scope by.
    pub camera: Option<Camera>,
    /// Lens to scope by.
    pub lens: Option<String>,
    /// Histogram bar to scope by.
    pub stat: Option<StatFilter>,
    /// A folder's relative path; empty at the root.
    pub folder: Option<String>,
    /// Capture-day range to scope by.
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
#[expect(
    clippy::exhaustive_enums,
    reason = "app matches every chip exhaustively"
)]
pub enum Chip {
    /// Rail set.
    Set(Set),
    /// Camera scope.
    Camera(Camera),
    /// Lens scope.
    Lens(String),
    /// Statistics bar scope.
    Stat(String),
    /// Folder scope.
    Folder(String),
    /// Capture-day scope.
    Days(String),
    /// Only dated frames.
    Dated,
    /// Search text.
    Search,
}

impl Chip {
    /// Chip label for the dated-only scope.
    pub const DATED_TITLE: &'static str = "Dated photographs";

    /// A narrowing the chip row shows; a set and a search are not.
    pub fn is_filter(&self) -> bool {
        !matches!(self, Chip::Set(_) | Chip::Search)
    }

    /// A search or a scope narrows the sheet; a set and a folder are a place.
    pub fn narrows(&self) -> bool {
        !matches!(self, Chip::Set(_) | Chip::Folder(_))
    }

    /// The chip's visible word.
    pub fn label(&self, search: &str) -> String {
        match self {
            Chip::Set(set) => set.title().to_string(),
            Chip::Camera(Camera::Named(name)) => name.clone(),
            Chip::Camera(Camera::Unknown) => "Unknown camera".into(),
            Chip::Lens(lens) => lens.clone(),
            Chip::Stat(title) | Chip::Days(title) => title.clone(),
            Chip::Dated => Self::DATED_TITLE.into(),
            Chip::Folder(path) => {
                let name = path.rsplit('/').next().unwrap_or(path);
                if name.is_empty() {
                    "Library root".into()
                } else {
                    name.to_string()
                }
            }
            Chip::Search => format!("“{search}”"),
        }
    }
}

/// What an import did, in words the Library shows (`LibraryFileReport`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Photographs added.
    pub imported: usize,
    /// Sources skipped.
    pub skipped: usize,
    /// Why sources failed.
    pub failures: Vec<String>,
}

impl ImportReport {
    /// One-line import summary.
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.imported > 0 {
            parts.push(if self.imported == 1 {
                "Added 1 photograph to the Library; the originals stay in place".into()
            } else {
                format!(
                    "Added {} photographs to the Library; the originals stay in place",
                    self.imported
                )
            });
        }
        if self.skipped > 0 {
            parts.push(format!("skipped {}", self.skipped));
        }
        if !self.failures.is_empty() {
            parts.push(
                self.failures
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; "),
            );
            if self.failures.len() > 2 {
                parts.push(format!("and {} more", self.failures.len() - 2));
            }
        }
        if parts.is_empty() {
            "Nothing to add".into()
        } else {
            parts.join("; ")
        }
    }
}

/// The Library: a catalog of albums and folders over files left in place.
#[derive(Clone, Debug, Default)]
pub struct Browse {
    catalog: Catalog,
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
    /// `OpenPhotoCull`'s stored measurements, by photograph path.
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
    /// The sidebar facets, with the stamp they were built from.
    facet_cache: std::cell::RefCell<Option<(u64, Facets)>>,
    /// Bumped by every mutator `shown()` reads: tree, marks, analysis,
    /// narrowings, sort.
    generation: u64,
    /// The preference the last scan used: marks stay in memory when off.
    sidecars: bool,
}

impl Browse {
    /// Empty library, ready to scan.
    pub fn new() -> Browse {
        Browse::default()
    }

    // MARK: The catalog

    /// Current album hierarchy.
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Whether the catalog has any album.
    pub fn has_catalog(&self) -> bool {
        !self.catalog.albums.is_empty()
    }

    /// Replaces the hierarchy and forgets what was read under it. The scan
    /// is the front end's next call.
    pub fn set_catalog(&mut self, catalog: Catalog) {
        if self.catalog == catalog {
            return;
        }
        self.touch();
        self.catalog = catalog;
        self.photos.clear();
        self.folders.clear();
        self.analysis.clear();
        self.selection = Selection::default();
        self.folder = None;
        self.failure = None;
        self.scanned = 0;
    }

    /// Makes an album; the front end saves the catalog and scans again.
    ///
    /// # Errors
    ///
    /// Returns a message when the name is invalid or already used.
    pub fn new_album(&mut self, name: &str) -> Result<String, String> {
        let album = self.catalog.add_album(name)?;
        self.touch();
        Ok(album)
    }

    /// Makes a folder in `album`; the front end saves the catalog and scans.
    ///
    /// # Errors
    ///
    /// Returns a message when the album is missing or the folder name is invalid or used.
    pub fn new_folder(&mut self, album: &str, name: &str) -> Result<String, String> {
        let scope = self.catalog.add_folder(album, name)?;
        self.touch();
        Ok(scope)
    }

    /// Adds `sources` to the folder `scope`, where they are: a directory's
    /// photographs, or the photographs named. Returns what it took and what
    /// it could not. The front end saves the catalog and scans again.
    pub fn import(&mut self, scope: &str, sources: &[PathBuf]) -> ImportReport {
        let mut report = ImportReport::default();
        match self.catalog.add_photos(scope, sources) {
            Ok(added) => {
                report.imported = added.added;
                report.skipped = added.skipped;
                if added.added > 0 {
                    self.touch();
                }
            }
            Err(reason) => report.failures.push(reason),
        }
        report
    }

    /// Remembered offline marks.
    pub fn known(&self) -> &Known {
        &self.known
    }

    /// Replaces remembered offline marks.
    pub fn set_known(&mut self, known: Known) {
        self.known = known;
    }

    /// Takes marks another surface wrote into the photos, without writing
    /// or reading sidecars.
    pub fn apply_marks(&mut self, mark: impl Fn(&Path) -> Option<(u8, Option<Flag>)>) {
        let mut changed = false;
        for photo in &mut self.photos {
            let Some((rating, flag)) = mark(&photo.file.path) else {
                continue;
            };
            if photo.rating != rating || photo.flag != flag {
                photo.rating = rating;
                photo.flag = flag;
                changed = true;
            }
        }
        if changed {
            if self.sidecars {
                for photo in &self.photos {
                    self.known.set(&photo.file.path, photo.rating, photo.flag);
                }
            }
            self.touch();
        }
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
        digest = (digest ^ u64::try_from(self.photos.len()).unwrap_or(u64::MAX))
            .wrapping_mul(0x0100_0000_01b3);
        digest = (digest ^ u64::try_from(self.analysis.len()).unwrap_or(u64::MAX))
            .wrapping_mul(0x0100_0000_01b3);
        for photo in &self.photos {
            let flag = match photo.flag {
                Some(Flag::Pick) => 1,
                Some(Flag::Maybe) => 2,
                Some(Flag::Reject) => 3,
                None => 0,
            };
            let marks = u64::from(photo.rating) | (flag << 3) | (u64::from(photo.missing) << 6);
            digest = (digest ^ marks).wrapping_mul(0x0100_0000_01b3);
        }
        digest
    }

    /// Why the root couldn't be listed, if it couldn't.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    // MARK: Reading the tree

    /// Reads the catalog again, with the sidecars beside each photograph: its
    /// photographs, every album and folder with its count, and the paths no
    /// longer on disk. Returns how many photographs were found. The selection
    /// is pruned to what is still shown.
    ///
    /// # Errors
    ///
    /// Returns a message when the root cannot be read.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "pairing and sidecars are independent settings"
    )]
    pub fn scan(&mut self, pairing: bool, sidecars: bool) -> Result<usize, String> {
        self.sidecars = sidecars;
        // Before the list goes: the cache's indices point at it.
        self.touch();
        self.failure = None;
        self.photos.clear();
        self.folders.clear();
        self.scanned = 0;
        if !self.has_catalog() {
            self.selection = Selection::default();
            return Ok(0);
        }
        let mut seen: HashSet<String> = HashSet::new();
        let listed: Vec<(String, PathBuf)> = self
            .catalog
            .photos()
            .into_iter()
            .filter(|(_, path)| seen.insert(key_of(path)))
            .collect();
        let raws: HashSet<PathBuf> = listed
            .iter()
            .map(|(_, path)| path.clone())
            .filter(|path| folder::is_raw(path))
            .collect();
        let mut photos: Vec<Browsed> = Vec::with_capacity(listed.len());
        for (folder, path) in listed {
            // A camera JPEG beside a RAW in the catalog goes with it.
            if pairing
                && folder::is_camera_picture(&path)
                && folder::paired_raw(&path).is_some_and(|raw| raws.contains(&raw))
            {
                continue;
            }
            let (variant, defaults_version, rating, flag, edited, problem) =
                read_marks(&path, sidecars);
            let missing = !path.is_file();
            let (rating, flag) = if missing {
                let mark = self.known.mark(&path);
                (mark.rating, mark.flag)
            } else {
                // Sidecars off: the session shows defaults, but the last
                // persisted offline mark stays in the table.
                if sidecars {
                    self.known.set(&path, rating, flag);
                }
                (rating, flag)
            };
            photos.push(Browsed {
                file: PhotoFile::new(path, None),
                folder,
                rating,
                flag,
                edited,
                problem,
                missing,
                variant,
                defaults_version,
            });
        }
        photos
            .sort_by(|a, b| folder::standard_compare(&key_of(&a.file.path), &key_of(&b.file.path)));
        let mut counts: HashMap<String, usize> = HashMap::new();
        for photo in &photos {
            if !photo.missing {
                *counts.entry(photo.folder.clone()).or_default() += 1;
            }
        }
        for album in &self.catalog.albums {
            let mut total = 0;
            let mut folder_rows = Vec::with_capacity(album.folders.len());
            for folder in &album.folders {
                let path = format!("{}/{}", album.name, folder.name);
                let count = counts.get(path.as_str()).copied().unwrap_or(0);
                total += count;
                folder_rows.push(Folder {
                    name: folder.name.clone(),
                    depth: 1,
                    count,
                    path,
                });
            }
            self.folders.push(Folder {
                name: album.name.clone(),
                depth: 0,
                count: total,
                path: album.name.clone(),
            });
            self.folders.extend(folder_rows);
        }
        self.scanned = photos.len();
        self.photos = photos;
        self.prune_selection();
        Ok(self.scanned)
    }

    // MARK: What it shows

    /// Listed photographs.
    pub fn photos(&self) -> &[Browsed] {
        &self.photos
    }

    /// Album and folder rows.
    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// How many photographs the scan found, missing ones included.
    pub fn scanned(&self) -> usize {
        self.scanned
    }

    /// Active sidebar set.
    pub fn set(&self) -> Set {
        self.set
    }

    /// Active search text.
    pub fn search(&self) -> &str {
        &self.search
    }

    /// Active folder scope, when any.
    pub fn folder_filter(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    /// Active grid sort.
    pub fn sort(&self) -> Sort {
        self.sort
    }

    /// Selected items.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Mutable selected items.
    pub fn selection_mut(&mut self) -> &mut Selection {
        &mut self.selection
    }

    /// The current photograph's row.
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

    /// Replaces the search text.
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

    /// Replaces the grid sort.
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
        indices
            .into_iter()
            .map(|index| &self.photos[index])
            .collect()
    }

    /// The search's words, lowercased.
    fn search_tokens(&self) -> Vec<String> {
        self.search
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }

    /// The album set, the folder scope and the search: the narrowings a facet
    /// counts within, whatever the camera, lens or day filter is.
    fn matches_base(&self, index: usize, tokens: &[String]) -> bool {
        let photo = &self.photos[index];
        if !photo.matches(self.set) {
            return false;
        }
        if let Some(folder) = &self.folder
            && !in_scope(&photo.folder, folder)
        {
            return false;
        }
        if !tokens.is_empty() {
            let analysis = self.analysis.get(&key_of(&photo.file.path));
            let mut haystack = format!("{} {}", photo.file.name, photo.folder);
            if let Some(analysis) = analysis {
                haystack.push(' ');
                haystack.push_str(analysis.camera.as_deref().unwrap_or("unknown camera"));
                haystack.push(' ');
                haystack.push_str(analysis.lens.as_deref().unwrap_or("unknown lens"));
                if let Some(day) = analysis.capture_day.as_deref() {
                    haystack.push(' ');
                    haystack.push_str(day);
                }
                if let Some(verdict) = analysis.subject_focus.as_ref().map(|focus| focus.verdict.as_str()) {
                    haystack.push(' ');
                    haystack.push_str(verdict);
                }
                if let Some(exposure) = analysis.exposure.as_ref() {
                    haystack.push(' ');
                    haystack.push_str(crate::cull::exposure_verdict(analysis, &self.settings));
                    if exposure.pct_underexposed > self.settings.exposure_threshold {
                        haystack.push_str(" underexposed");
                    }
                    if exposure.pct_overexposed > self.settings.exposure_threshold {
                        haystack.push_str(" overexposed");
                    }
                }
            }
            haystack.push_str(if photo.edited { " edited" } else { " unedited" });
            haystack.push_str(match photo.flag {
                Some(Flag::Pick) => " pick picked",
                Some(Flag::Maybe) => " maybe",
                Some(Flag::Reject) => " reject rejected",
                None => " unflagged",
            });
            haystack.push_str(&format!(" {} star stars", photo.rating));
            let haystack = haystack.to_lowercase();
            if !tokens.iter().all(|token| haystack.contains(token)) {
                return false;
            }
        }
        true
    }

    /// `shown()`'s indices, in its order.
    fn shown_indices(&self) -> Vec<usize> {
        let tokens = self.search_tokens();
        // Each path's key made once: a sort comparison reads it, not a new
        // String per comparison.
        let keys: Vec<String> = self
            .photos
            .iter()
            .map(|photo| key_of(&photo.file.path))
            .collect();
        let mut list: Vec<usize> = (0..self.photos.len())
            .filter(|&index| {
                if !self.matches_base(index, &tokens) {
                    return false;
                }
                if !self.review.is_empty() {
                    let Some(analysis) = self.analysis.get(&keys[index]) else {
                        return false;
                    };
                    if !self
                        .review
                        .iter()
                        .all(|filter| filter.matches(analysis, &self.settings))
                    {
                        return false;
                    }
                }
                let analysis = self.analysis.get(&keys[index]);
                if let Some(camera) = &self.camera {
                    match (
                        camera,
                        analysis.and_then(|analysis| analysis.camera.as_deref()),
                    ) {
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
                    && !day_of(analysis, self.photos[index].file.modified)
                        .is_some_and(|day| days.contains(day))
                {
                    return false;
                }
                !(self.dated && day_of(analysis, self.photos[index].file.modified).is_none())
            })
            .collect();
        list.sort_by(|&a, &b| self.compare_at(a, b, &keys));
        // Duplicate members hang on their group's first shown frame.
        let groups: Vec<Option<String>> = list
            .iter()
            .map(|&index| {
                self.analysis
                    .get(&keys[index])
                    .and_then(|analysis| analysis.duplicate_group_id.clone())
            })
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
                    return if self.sort == Sort::Newest {
                        order.reverse()
                    } else {
                        order
                    };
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
            Sort::Quality => {
                let score = |index: usize| self.analysis.get(&keys[index]).map(cull::quality_score);
                let (a_score, b_score) = (score(a), score(b));
                match (a_score, b_score) {
                    (Some(x), Some(y)) if x != y => return y.total_cmp(&x),
                    (Some(_), None) => return std::cmp::Ordering::Less,
                    (None, Some(_)) => return std::cmp::Ordering::Greater,
                    _ => {}
                }
            }
            Sort::SceneRank => {
                let scene = |index: usize| {
                    self.analysis
                        .get(&keys[index])
                        .and_then(|analysis| analysis.scene_group_id.clone())
                };
                let (a_scene, b_scene) = (scene(a), scene(b));
                if a_scene != b_scene {
                    let anchor = |group: &Option<String>| match group {
                        Some(group) => self
                            .photos
                            .iter()
                            .filter(|photo| {
                                self.analysis
                                    .get(&key_of(&photo.file.path))
                                    .and_then(|analysis| analysis.scene_group_id.as_deref())
                                    == Some(group.as_str())
                            })
                            .filter_map(|photo| {
                                self.analysis
                                    .get(&key_of(&photo.file.path))
                                    .and_then(|analysis| analysis.capture_timestamp)
                            })
                            .min()
                            .unwrap_or(i64::MAX),
                        None => i64::MAX,
                    };
                    let (a_anchor, b_anchor) = (anchor(&a_scene), anchor(&b_scene));
                    if a_anchor != b_anchor {
                        return a_anchor.cmp(&b_anchor);
                    }
                    if a_scene.is_some() != b_scene.is_some() {
                        return if a_scene.is_some() {
                            std::cmp::Ordering::Less
                        } else {
                            std::cmp::Ordering::Greater
                        };
                    }
                }
                let score = |index: usize| self.analysis.get(&keys[index]).map(cull::quality_score);
                let (a_score, b_score) = (score(a), score(b));
                match (a_score, b_score) {
                    (Some(x), Some(y)) if x != y => return y.total_cmp(&x),
                    (Some(_), None) => return std::cmp::Ordering::Less,
                    (None, Some(_)) => return std::cmp::Ordering::Greater,
                    _ => {}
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

    /// How many photographs show.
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
            chips.push(Chip::Dated);
        }
        if !self.search.trim().is_empty() {
            chips.push(Chip::Search);
        }
        if self.set != Set::All {
            chips.push(Chip::Set(self.set));
        }
        chips
    }

    /// Clears one active chip.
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
            Chip::Dated => {
                self.dated = false;
                self.touch();
                self.prune_selection();
            }
            Chip::Search => self.set_search(""),
        }
    }

    /// Every sidebar facet, built once per generation. The sidebar paints on
    /// every scroll tick; the scan is not repeated.
    ///
    /// # Panics
    ///
    /// Panics when the facet cache is missing after it was just built.
    pub fn facets(&self) -> std::cell::Ref<'_, Facets> {
        let stamp = self.stamp();
        let stale = self
            .facet_cache
            .borrow()
            .as_ref()
            .is_none_or(|(cached, _)| *cached != stamp);
        if stale {
            let built = self.build_facets();
            *self.facet_cache.borrow_mut() = Some((stamp, built));
        }
        std::cell::Ref::map(self.facet_cache.borrow(), |cache| {
            &cache.as_ref().expect("facet cache").1
        })
    }

    /// Counts cameras, lenses and years in one pass over the frames the
    /// album, folder and search let through.
    fn build_facets(&self) -> Facets {
        let tokens = self.search_tokens();
        let (mut cameras, mut lenses, mut years) =
            (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let mut unknown = 0;
        for index in 0..self.photos.len() {
            if !self.matches_base(index, &tokens) {
                continue;
            }
            let photo = &self.photos[index];
            let Some(analysis) = self.analysis.get(&key_of(&photo.file.path)) else {
                continue;
            };
            match Self::gear_name(analysis.camera.as_deref()) {
                Some(name) => *cameras.entry(name.to_string()).or_default() += 1,
                None => unknown += 1,
            }
            if let Some(name) = Self::gear_name(analysis.lens.as_deref()) {
                *lenses.entry(name.to_string()).or_default() += 1;
            }
            if let Some(day) = day_of(Some(analysis), photo.file.modified) {
                *years.entry(civil_from_days(day).0).or_default() += 1;
            }
        }
        let mut camera_rows = Self::gear_rows(cameras);
        if unknown > 0 {
            camera_rows.push(GearFacet {
                name: "Unknown camera".into(),
                count: unknown,
                unknown: true,
            });
        }
        Facets {
            cameras: camera_rows,
            lenses: Self::gear_rows(lenses),
            years: years
                .into_iter()
                .rev()
                .map(|(year, count)| YearFacet {
                    year: i32::try_from(year).unwrap_or(0),
                    count,
                    days: Days {
                        start: stats::days_from_civil(year, 1, 1),
                        end: stats::days_from_civil(year + 1, 1, 1),
                        title: year.to_string(),
                    },
                })
                .collect(),
        }
    }

    /// A trimmed camera or lens name; empty is no name.
    fn gear_name(name: Option<&str>) -> Option<&str> {
        name.map(str::trim).filter(|name| !name.is_empty())
    }

    /// Facet rows from counts: most used first, then by name.
    fn gear_rows(counts: BTreeMap<String, usize>) -> Vec<GearFacet> {
        let mut rows: Vec<GearFacet> = counts
            .into_iter()
            .map(|(name, count)| GearFacet {
                name,
                count,
                unknown: false,
            })
            .collect();
        rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        rows
    }

    /// One camera facet, or none. Leaves the lens, day, album and search.
    pub fn set_camera_filter(&mut self, camera: Option<Camera>) {
        if self.camera != camera {
            self.camera = camera;
            self.touch();
            self.prune_selection();
        }
    }

    /// One lens facet, or none. Leaves the camera, day, album and search.
    pub fn set_lens_filter(&mut self, lens: Option<String>) {
        if self.lens != lens {
            self.lens = lens;
            self.touch();
            self.prune_selection();
        }
    }

    /// One capture-year facet, or none. Leaves the camera, lens, album and
    /// search.
    pub fn set_date_filter(&mut self, days: Option<Days>) {
        if self.days != days {
            self.days = days;
            self.touch();
            self.prune_selection();
        }
    }

    /// Clears the capture-day scope.
    pub fn clear_date_scope(&mut self) {
        if self.days.is_some() || self.dated {
            self.days = None;
            self.dated = false;
            self.touch();
            self.prune_selection();
        }
    }

    /// Clears camera, lens, date and cull-chip filters; marks, set, folder
    /// and search stay.
    pub fn clear_metadata_filters(&mut self) {
        if self.camera.is_some()
            || self.lens.is_some()
            || self.days.is_some()
            || self.dated
            || !self.review.is_empty()
        {
            self.camera = None;
            self.lens = None;
            self.days = None;
            self.dated = false;
            self.review.clear();
            self.touch();
            self.prune_selection();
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

    /// Active camera scope, when any.
    pub fn camera_filter(&self) -> Option<&Camera> {
        self.camera.as_ref()
    }

    /// Active lens scope, when any.
    pub fn lens_filter(&self) -> Option<&str> {
        self.lens.as_deref()
    }

    /// Active Statistics bar scope, when any.
    pub fn stat_filter(&self) -> Option<&StatFilter> {
        self.stat.as_ref()
    }

    /// Active capture-day scope, when any.
    pub fn date_filter(&self) -> Option<&Days> {
        self.days.as_ref()
    }

    /// Only frames with a capture day.
    pub fn dated(&self) -> bool {
        self.dated
    }

    /// Whether a Statistics row narrows the sheet.
    pub fn has_scope(&self) -> bool {
        self.camera.is_some()
            || self.lens.is_some()
            || self.stat.is_some()
            || self.days.is_some()
            || self.dated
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

    /// Current cull thresholds.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Replaces cull thresholds.
    pub fn set_settings(&mut self, settings: Settings) {
        if self.settings != settings {
            self.settings = settings;
            self.touch();
            self.prune_selection();
        }
    }

    /// The cull chips narrowing the sheet, in the Mac's order.
    pub fn review_filters(&self) -> Vec<CullFilter> {
        CullFilter::ALL
            .into_iter()
            .filter(|filter| self.review.contains(filter))
            .collect()
    }

    /// Whether any cull chip is active.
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

    /// Clears all cull chips.
    pub fn clear_review(&mut self) {
        if !self.review.is_empty() {
            self.review.clear();
            self.touch();
            self.prune_selection();
        }
    }

    /// Stored cull analysis for `photo`.
    pub fn analysis(&self, photo: &Path) -> Option<&Analysis> {
        self.analysis.get(&key_of(photo))
    }

    /// Stores cull analysis for `photo`.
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

    /// Drops stored cull analysis for `photo`.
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
            .filter(|photo| {
                self.analysis
                    .get(&key_of(&photo.file.path))
                    .is_some_and(|analysis| filter.matches(analysis, &self.settings))
            })
            .count()
    }

    /// How many photographs have cull analysis.
    pub fn analyzed_count(&self) -> usize {
        self.photos
            .iter()
            .filter(|photo| self.analysis.contains_key(&key_of(&photo.file.path)))
            .count()
    }

    /// Every photograph in the same duplicate group, this one included.
    pub fn duplicate_members(&self, photo: &Path) -> Vec<&Browsed> {
        let Some(group) = self
            .analysis(photo)
            .and_then(|analysis| analysis.duplicate_group_id.clone())
        else {
            return self
                .photos
                .iter()
                .filter(|p| p.file.path == photo)
                .collect();
        };
        self.photos
            .iter()
            .filter(|p| {
                self.analysis(&p.file.path)
                    .and_then(|a| a.duplicate_group_id.as_deref())
                    == Some(group.as_str())
            })
            .collect()
    }

    /// Best frame of a duplicate group: sharpness, exposure, subject focus,
    /// and closed eyes. Ties keep the sharper frame.
    pub fn best_duplicate(&self, photo: &Path) -> Option<&Browsed> {
        self.duplicate_members(photo).into_iter().max_by(|a, b| {
            let quality = |photo: &Browsed| {
                self.analysis(&photo.file.path)
                    .map(cull::quality_score)
                    .unwrap_or(0.0)
            };
            let sharpness = |photo: &Browsed| {
                self.analysis(&photo.file.path)
                    .and_then(|a| a.blur.as_ref())
                    .map_or(0.0, |blur| blur.laplacian_variance)
            };
            quality(a)
                .total_cmp(&quality(b))
                .then_with(|| sharpness(a).total_cmp(&sharpness(b)))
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
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "command and shift are independent click modifiers"
    )]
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

    /// Selects every shown photograph.
    pub fn select_all(&mut self) {
        let order: Vec<Item> = self.shown().iter().map(|p| p.item()).collect();
        self.selection.select_all(&order);
    }

    /// Nothing current yet: the first shown photograph is.
    fn prune_selection(&mut self) {
        let shown: HashSet<Item> = self.shown().iter().map(|p| p.item()).collect();
        self.selection.prune(&shown);
        let first = self.shown().first().map(|photo| photo.item());
        if self.selection.current().is_none()
            && let Some(item) = first
        {
            self.selection.select(&item);
        }
    }

    // MARK: Marks

    /// Rates `items`, 0 (none) to 5 stars, in their sidecars. Returns how many
    /// changed and the first reason one couldn't be saved.
    pub fn set_rating(&mut self, items: &[Item], stars: i64, app: &str) -> (usize, Option<String>) {
        let stars = u8::try_from(stars.clamp(0, 5)).unwrap_or(0);
        self.write_marks(items, Some(stars), None, app)
    }

    /// Raises or lowers the rating of `items` (`]` and `[`).
    pub fn change_rating(&mut self, items: &[Item], by: i64, app: &str) -> (usize, Option<String>) {
        let mut changed = 0;
        let mut failure = None;
        for item in items {
            let Some(photo) = self.photos.iter().find(|p| p.file.path == item.photo) else {
                continue;
            };
            let stars = u8::try_from((i64::from(photo.rating) + by).clamp(0, 5)).unwrap_or(0);
            let (did, why) = self.write_marks(std::slice::from_ref(item), Some(stars), None, app);
            changed += did;
            failure = failure.or(why);
        }
        (changed, failure)
    }

    /// Sets or clears the flag on `items` in their sidecars.
    pub fn set_flag(
        &mut self,
        items: &[Item],
        flag: Option<Flag>,
        app: &str,
    ) -> (usize, Option<String>) {
        self.write_marks(items, None, Some(flag), app)
    }

    /// Writes a rating, a flag or both into each item's sidecar, and into the
    /// known table, so a file gone offline keeps them.
    #[expect(
        clippy::option_option,
        reason = "outer None leaves flag unchanged, Some(None) clears it, Some(Some) sets it"
    )]
    fn write_marks(
        &mut self,
        items: &[Item],
        rating: Option<u8>,
        flag: Option<Option<Flag>>,
        app: &str,
    ) -> (usize, Option<String>) {
        let mut changed = 0;
        let mut failure = None;
        for item in items {
            let Some(index) = self.photos.iter().position(|p| p.file.path == item.photo) else {
                continue;
            };
            let photo = self.photos[index].clone();
            if photo.missing {
                continue;
            }
            let next_rating = rating.unwrap_or(photo.rating);
            let next_flag = flag.unwrap_or(photo.flag);
            if next_rating == photo.rating && next_flag == photo.flag {
                continue;
            }
            if !self.sidecars {
                let photo = &mut self.photos[index];
                photo.rating = next_rating;
                photo.flag = next_flag;
                changed += 1;
                continue;
            }
            let variant = photo.variant.clone().unwrap_or_else(new_variant_id);
            let patch = Patch {
                primary: photo.variant.is_none(),
                rating: rating.map(i64::from),
                flag,
                ..Patch::new(variant, photo.defaults_version, app)
            };
            let written = sidecar::read_raw(&photo.file.path)
                .map_err(|problem| problem.message(&photo.file.name))
                .and_then(|raw| {
                    patch
                        .applied(raw.as_ref())
                        .map_err(|problem| problem.message(&photo.file.name))
                })
                .and_then(|next| {
                    sidecar::write_raw(&photo.file.path, next.as_ref()).map_err(|e| e.to_string())
                });
            match written {
                Ok(()) => {
                    let photo = &mut self.photos[index];
                    photo.rating = next_rating;
                    photo.flag = next_flag;
                    let mark_path = photo.file.path.clone();
                    self.known.set(&mark_path, next_rating, next_flag);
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
            .filter(|item| {
                self.photos
                    .iter()
                    .any(|photo| photo.file.path == item.photo && !photo.missing)
            })
            .cloned()
            .collect();
        DeletePlan::new(&chosen, |_| Vec::new(), |_| None)
    }

    /// Whether a file of `plan` sits on a volume without a bin: the delete
    /// is permanent, so it's always asked first.
    pub fn delete_is_permanent(&self, plan: &DeletePlan, bin: &dyn Bin) -> bool {
        plan.files
            .iter()
            .any(|file| !bin.available(file.parent().unwrap_or(file)))
    }

    /// The question before deleting `plan`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "single flag says whether the delete skips the bin"
    )]
    pub fn delete_question(&self, plan: &DeletePlan, permanent: bool, bin: &dyn Bin) -> Question {
        plan.question(Item::file_name, permanent, bin.name())
    }

    /// Moves each file of `plan` to `bin` (or removes it when the volume has
    /// none), returning where each went for Undo. A file that can't go is
    /// reported and the rest still do.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "single flag says whether the delete skips the bin"
    )]
    pub fn delete(
        &self,
        plan: &DeletePlan,
        permanent: bool,
        bin: &mut dyn Bin,
    ) -> (Vec<(PathBuf, PathBuf)>, Option<String>) {
        let mut moved = Vec::new();
        let mut failure = None;
        for photo in &plan.files {
            for file in plan.files_of(photo) {
                if !file.exists() {
                    continue;
                }
                let result = if permanent {
                    bin.remove(&file).map(|()| file.clone())
                } else {
                    bin.trash(&file)
                };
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
    pub fn restore(
        &self,
        moved: &[(PathBuf, PathBuf)],
        bin: &mut dyn Bin,
    ) -> Vec<(PathBuf, PathBuf)> {
        let mut back = Vec::new();
        for (landed, original) in moved.iter().rev() {
            if bin.put_back(landed, original).is_ok() {
                back.push((landed.clone(), original.clone()));
            }
        }
        back
    }
}

/// Whether `folder` (an `"Album/Folder"` scope) is `scope` or inside it: an
/// album row shows every folder it holds.
fn in_scope(folder: &str, scope: &str) -> bool {
    folder == scope
        || folder
            .strip_prefix(scope)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A sidecar's marks, and what a write needs to patch it.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "single flag says whether sidecars are read"
)]
fn read_marks(
    photo: &Path,
    sidecars: bool,
) -> (Option<String>, i64, u8, Option<Flag>, bool, Option<String>) {
    if !sidecars {
        return (None, LATEST_DEFAULTS, 0, None, false, None);
    }
    match sidecar::read(photo) {
        Ok(None) => (None, LATEST_DEFAULTS, 0, None, false, None),
        Ok(Some(found)) => match found.variants.first() {
            Some(first) => (
                Some(first.id.clone()),
                found.defaults_version,
                first.rating,
                first.flag,
                first.edits.is_some(),
                None,
            ),
            None => (None, found.defaults_version, 0, None, false, None),
        },
        Err(problem) => {
            let name = photo
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            (
                None,
                LATEST_DEFAULTS,
                0,
                None,
                false,
                Some(problem.message(&name)),
            )
        }
    }
}

/// A variant id for a sidecar that had none: 8 lowercase hex digits, as macOS
/// makes them.
fn new_variant_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mixed = u64::try_from(nanos).unwrap_or(0) ^ (u64::from(std::process::id()) << 32);
    let id = (mixed ^ (mixed >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    format!("{:08x}", u32::try_from(id & 0xFFFF_FFFF).unwrap_or(0))
}

/// A file's date as `12 Nov 2026, 14:03`, UTC as the file system wrote it
/// (`LibraryDetails`'s Modified row).
///
/// Falls back to the seconds since the epoch before 1970.
///
/// Argument is the time to show. Returns the words.
pub fn modified_text(time: SystemTime) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
    };
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let month_index = usize::try_from(month.saturating_sub(1)).unwrap_or(0);
    format!(
        "{day} {} {year}, {:02}:{:02}",
        MONTHS[month_index],
        of_day / 3600,
        (of_day % 3600) / 60
    )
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
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(0);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(0);
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two disk folders in one album, `Reel`: `a` and `b`. The files stay in
    /// those folders; the catalog only names them.
    fn tree(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("negs-browse-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shoot-a")).unwrap();
        std::fs::create_dir_all(dir.join("shoot-b")).unwrap();
        for (path, rating) in [
            ("shoot-a/one.jpg", 3u8),
            ("shoot-a/two.jpg", 5),
            ("shoot-a/three.cr3", 0),
            ("shoot-b/four.jpg", 1),
        ] {
            let file = dir.join(path);
            std::fs::write(&file, b"x").unwrap();
            if rating > 0 {
                let patch = Patch {
                    rating: Some(i64::from(rating)),
                    ..Patch::new("abcdef01", LATEST_DEFAULTS, "test")
                };
                let next = patch.applied(None).unwrap();
                sidecar::write_raw(&file, next.as_ref()).unwrap();
            }
        }
        dir
    }

    fn browsed(tag: &str) -> (Browse, PathBuf) {
        let root = tree(tag);
        let mut catalog = Catalog::default();
        catalog.add_album("Reel").unwrap();
        for (folder, dir) in [("a", "shoot-a"), ("b", "shoot-b")] {
            let scope = catalog.add_folder("Reel", folder).unwrap();
            let sources: Vec<PathBuf> = std::fs::read_dir(root.join(dir))
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| crate::folder::is_photo(path))
                .collect();
            catalog.add_photos(&scope, &sources).unwrap();
        }
        catalog.add_folder("Reel", "empty").unwrap();
        let mut browse = Browse::new();
        browse.set_catalog(catalog);
        browse.scan(true, true).unwrap();
        (browse, root)
    }

    #[test]
    fn the_tree_lists_every_folder_and_photographs_with_their_marks() {
        let (browse, root) = browsed("tree");
        assert_eq!(browse.scanned(), 4);
        let folders: Vec<(&str, usize, usize)> = browse
            .folders()
            .iter()
            .map(|f| (f.name.as_str(), f.depth, f.count))
            .collect();
        assert_eq!(
            folders,
            [("Reel", 0, 4), ("a", 1, 3), ("b", 1, 1), ("empty", 1, 0)]
        );
        assert_eq!(browse.count(Set::All), 4);
        assert_eq!(browse.count(Set::Unrated), 1, "three.cr3 has no sidecar");
        assert_eq!(browse.count(Set::Picks), 0);
        assert_eq!(browse.count(Set::FiveStars), 1);
        let rated: Vec<(u8, Option<Flag>)> = browse
            .photos()
            .iter()
            .filter(|p| !p.missing)
            .map(|p| (p.rating, p.flag))
            .collect();
        assert_eq!(
            rated,
            [(3, None), (0, None), (5, None), (1, None)],
            "Finder's order"
        );
        assert_eq!(browse.photos()[1].folder_label(), "Reel/a");
        assert_eq!(browse.photos()[0].folder_label(), "Reel/a");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn sets_search_and_a_folder_narrow_what_shows() {
        let (mut browse, root) = browsed("narrow");
        browse.set_set(Set::FiveStars);
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.chips(), [Chip::Set(Set::FiveStars)]);
        browse.set_set(Set::All);
        browse.set_search("Reel/a");
        assert_eq!(
            browse.shown().len(),
            3,
            "the folder is part of what search reads"
        );
        browse.set_search("three");
        assert_eq!(browse.shown().len(), 1);
        browse.set_search("");
        browse.set_folder(Some("Reel/a".into()));
        assert_eq!(
            browse.shown().len(),
            3,
            "a folder shows its own photographs"
        );
        assert_eq!(browse.chips()[0].label(""), "a");
        browse.clear_filters();
        assert_eq!(browse.chips(), []);
        assert_eq!(browse.shown().len(), 4);
        browse.set_sort(Sort::Rating);
        let ratings: Vec<u8> = browse.shown().iter().map(|p| p.rating).collect();
        assert_eq!(ratings, [5, 3, 1, 0]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn search_matches_metadata_marks_and_edit_state() {
        let (mut browse, root) = browsed("search-metadata");
        let photo = root.join("shoot-a/one.jpg");
        browse.set_analysis(
            &photo,
            Analysis {
                camera: Some("Sony A7".into()),
                lens: Some("FE 24mm".into()),
                capture_day: Some("2026-03-01".into()),
                ..Default::default()
            },
        );
        browse.set_search("sony 24mm 2026-03-01");
        assert_eq!(browse.shown().len(), 1, "metadata search");
        browse.set_search("unedited unflagged");
        assert_eq!(browse.shown().len(), 1, "state search");
    }

    #[test]
    fn a_statistics_scope_narrows_the_sheet_and_its_chips() {
        let (mut browse, root) = browsed("scope");
        let one = root.join("shoot-a/one.jpg");
        let two = root.join("shoot-a/two.jpg");
        let four = root.join("shoot-b/four.jpg");
        browse.set_analysis(
            &one,
            Analysis {
                capture_day: Some("2026-03-01".into()),
                camera: Some("Sony A7".into()),
                lens: Some("FE 24mm".into()),
                focal_length_mm: Some(20.0),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &two,
            Analysis {
                capture_day: Some("2026-03-02".into()),
                camera: Some("Fuji X-T5".into()),
                focal_length_mm: Some(85.0),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &four,
            Analysis {
                capture_day: Some("2026-03-03".into()),
                ..Default::default()
            },
        );

        browse.apply_scope(Scope {
            camera: Some(Camera::Named("Sony A7".into())),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert_eq!(
            browse.chips(),
            [Chip::Camera(Camera::Named("Sony A7".into()))]
        );

        browse.apply_scope(Scope {
            camera: Some(Camera::Unknown),
            ..Scope::default()
        });
        assert_eq!(
            browse.shown().len(),
            1,
            "the analyzed frame with no camera name"
        );
        assert_eq!(browse.shown()[0].name(), "four.jpg");

        browse.apply_scope(Scope {
            lens: Some("FE 24mm".into()),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);

        let bar = StatFilter {
            metric: crate::stats::Metric::Focal,
            index: 0,
            title: "≤ 24 mm".into(),
        };
        browse.apply_scope(Scope {
            stat: Some(bar),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.chips(), [Chip::Stat("≤ 24 mm".into())]);

        let first = crate::stats::parse_day("2026-03-01").unwrap();
        let last = crate::stats::parse_day("2026-03-03").unwrap();
        let march = Days {
            start: first,
            end: last,
            title: "3 Mar 2026".into(),
        };
        browse.apply_scope(Scope {
            days: Some(march),
            ..Scope::default()
        });
        assert_eq!(
            browse.shown().len(),
            2,
            "half-open: the last day is not in it"
        );
        assert!(!browse.has_review_filters());
        assert_eq!(browse.set(), Set::All);

        browse.set_set(Set::Picks);
        assert_eq!(
            browse.shown().len(),
            0,
            "the rail's set narrows within the scope"
        );
        browse.clear_filters();
        assert_eq!(browse.shown().len(), 4);
        assert!(!browse.has_scope());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn kpi_cull_and_calendar_scopes_narrow_the_sheet_too() {
        let (mut browse, root) = browsed("row-scope");
        let one = root.join("shoot-a/one.jpg");
        let two = root.join("shoot-a/two.jpg");
        let four = root.join("shoot-b/four.jpg");
        browse.set_analysis(
            &one,
            Analysis {
                capture_day: Some("2026-03-01".into()),
                blur: Some(crate::cull::Blur {
                    laplacian_variance: 20.0,
                    mean_tile_variance: 20.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &two,
            Analysis {
                capture_day: Some("2026-03-02".into()),
                duplicate_group_id: Some("dup-1".into()),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &four,
            Analysis {
                capture_day: Some("2026-03-03".into()),
                ..Default::default()
            },
        );

        let start = crate::stats::parse_day("2026-03-01").unwrap();
        let page = Days {
            start,
            end: crate::stats::parse_day("2026-03-03").unwrap(),
            title: "Mar 2026".into(),
        };

        // A KPI card opens its rail set within the page's days.
        browse.apply_scope(Scope {
            set: Some(Set::FiveStars),
            days: Some(page),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "two.jpg");
        assert_eq!(
            browse.chips(),
            [Chip::Days("Mar 2026".into()), Chip::Set(Set::FiveStars)]
        );

        // A CULLING row opens that verdict alone.
        browse.apply_scope(Scope {
            cull: Some(CullFilter::Blurry),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert!(browse.has_review_filters() && browse.set() == Set::All);

        browse.apply_scope(Scope {
            cull: Some(CullFilter::Duplicates),
            ..Scope::default()
        });
        assert_eq!(
            browse.shown().len(),
            1,
            "a duplicate group opens on its first frame"
        );

        // A calendar square opens its one day, dated.
        let day = Days {
            start,
            end: start + 1,
            title: "1 Mar 2026".into(),
        };
        browse.apply_scope(Scope {
            dated: true,
            days: Some(day),
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(browse.shown()[0].name(), "one.jpg");
        assert_eq!(browse.chips(), [Chip::Days("1 Mar 2026".into())]);

        // The calendar's summary opens every dated frame in the page's range.
        browse.apply_scope(Scope {
            dated: true,
            ..Scope::default()
        });
        assert_eq!(browse.shown().len(), 4, "every browsed file has a day");
        assert_eq!(browse.chips(), [Chip::Dated]);
        assert_eq!(Chip::Dated.label(""), Chip::DATED_TITLE);
        assert!(Chip::Search.narrows(), "a search narrows an empty sheet");
        assert!(
            !Chip::Folder("Reel/a".into()).narrows(),
            "a folder is a place"
        );
        assert!(!Chip::Set(Set::Picks).narrows(), "a set is not a narrowing");
        browse.clear_chip(&Chip::Dated);
        assert!(!browse.has_scope());

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cull_chips_narrow_the_sheet_and_duplicates_hang_on_their_groups_first_frame() {
        let (mut browse, root) = browsed("cull");
        let one = root.join("shoot-a/one.jpg");
        let four = root.join("shoot-b/four.jpg");
        let two = root.join("shoot-a/two.jpg");
        browse.set_analysis(
            &one,
            Analysis {
                blur: Some(crate::cull::Blur {
                    laplacian_variance: 20.0,
                    mean_tile_variance: 20.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &two,
            Analysis {
                duplicate_group_id: Some("dup-1".into()),
                ..Default::default()
            },
        );
        let mut grouped = Analysis {
            duplicate_group_id: Some("dup-1".into()),
            ..Default::default()
        };
        grouped.blur = Some(crate::cull::Blur {
            laplacian_variance: 900.0,
            ..Default::default()
        });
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
        assert_eq!(
            order,
            ["four.jpg", "two.jpg", "one.jpg", "three.cr3"],
            "the later duplicate joins its group's first frame"
        );
        assert_eq!(browse.duplicate_members(&two).len(), 2);
        assert_eq!(
            browse.best_duplicate(&two).map(Browsed::name),
            Some("four.jpg"),
            "the sharpest frame wins"
        );

        browse.set_set(Set::Picks);
        assert!(
            !browse.has_review_filters(),
            "a rail set clears the cull chips"
        );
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

    /// An empty catalog shows nothing: the cache's indices go with it.
    #[test]
    fn an_empty_catalog_shows_nothing() {
        let (mut browse, root) = browsed("empty-catalog");
        assert_eq!(browse.shown().len(), 4, "warm");
        browse.set_catalog(Catalog::default());
        assert_eq!(browse.scan(true, true).unwrap(), 0);
        assert_eq!(browse.shown().len(), 0);
        std::fs::remove_dir_all(&root).unwrap();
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
        browse.set_folder(Some("Reel/a".into()));
        assert_eq!(browse.shown().len(), 3, "folder");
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
        assert_eq!(
            browse.set_rating(std::slice::from_ref(&two), 2, "test"),
            (1, None)
        );
        assert!(browse.shown().is_empty(), "two left Five Stars");
        browse.set_set(Set::All);
        let one = root.join("shoot-a/one.jpg");
        assert_eq!(browse.shown().len(), 4);
        browse.set_analysis(
            &one,
            Analysis {
                blur: Some(crate::cull::Blur {
                    laplacian_variance: 0.0,
                    mean_tile_variance: 0.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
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
        let one = browse
            .photos
            .iter()
            .position(|photo| photo.name() == "one.jpg")
            .expect("one.jpg");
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
        assert_eq!(
            browse.set_rating(std::slice::from_ref(&two), 2, "test"),
            (1, None)
        );
        let found = sidecar::read(&two.photo).unwrap().expect("sidecar");
        assert_eq!(found.variants[0].rating, 2, "patched the variant it had");
        assert_eq!(browse.known().mark(&two.photo).rating, 2);
        assert_eq!(
            browse.set_flag(std::slice::from_ref(&two), Some(Flag::Pick), "test"),
            (1, None)
        );
        let found = sidecar::read(&two.photo).unwrap().expect("sidecar");
        assert_eq!(found.variants[0].flag, Some(Flag::Pick));
        assert_eq!(browse.count(Set::Picks), 1);
        assert_eq!(
            browse.set_rating(std::slice::from_ref(&two), 0, "test"),
            (1, None)
        );
        assert_eq!(
            sidecar::read(&two.photo)
                .unwrap()
                .expect("sidecar")
                .variants[0]
                .rating,
            0
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn an_offline_photograph_keeps_its_last_persisted_marks() {
        let (mut browse, root) = browsed("offline");
        let two = Item::photo(root.join("shoot-a/two.jpg"));
        assert_eq!(
            browse.set_rating(std::slice::from_ref(&two), 2, "test"),
            (1, None)
        );
        assert_eq!(
            browse.set_flag(std::slice::from_ref(&two), Some(Flag::Pick), "test"),
            (1, None)
        );
        std::fs::remove_file(&two.photo).unwrap();
        browse.scan(true, true).unwrap();
        let photo = browse
            .photos()
            .iter()
            .find(|p| p.file.path == two.photo)
            .expect("missing row");
        assert!(photo.missing);
        assert_eq!(
            (photo.rating, photo.flag),
            (2, Some(Flag::Pick)),
            "the known table keeps the latest marks"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_new_album_folder_and_an_import_keep_the_files_where_they_are() {
        let (mut browse, root) = browsed("import");
        assert_eq!(browse.new_album("Trip").unwrap(), "Trip");
        assert_eq!(browse.new_folder("Trip", "Day 1").unwrap(), "Trip/Day 1");
        assert!(
            browse
                .new_folder("Trip", "Day 1")
                .unwrap_err()
                .contains("already")
        );
        assert!(browse.new_album("a/b").is_err());
        assert!(browse.new_folder("Nowhere", "x").is_err());

        let source =
            std::env::temp_dir().join(format!("negs-browse-source-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&source);
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("five.jpg"), b"x").unwrap();
        std::fs::write(source.join("five.jpg.negs"), b"{}").unwrap();
        std::fs::write(source.join("notes.txt"), b"x").unwrap();
        let report = browse.import(
            "Trip/Day 1",
            &[source.join("five.jpg"), source.join("notes.txt")],
        );
        assert_eq!((report.imported, report.skipped), (1, 1));
        assert!(
            source.join("five.jpg").is_file(),
            "the file stays where it was"
        );
        assert!(
            !root.join("five.jpg").exists(),
            "nothing is copied into the library"
        );
        assert_eq!(
            browse
                .import("Trip/Day 1", &[source.join("five.jpg")])
                .imported,
            0,
            "already listed"
        );
        browse.scan(true, true).unwrap();
        assert_eq!(browse.scanned(), 5);
        assert!(
            browse
                .folders()
                .iter()
                .any(|f| f.name == "Day 1" && f.depth == 1)
        );
        browse.set_folder(Some("Trip/Day 1".into()));
        assert_eq!(browse.shown().len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&source).unwrap();
    }

    #[test]
    fn a_modified_date_reads_as_the_details_rail_says_it() {
        assert_eq!(modified_text(UNIX_EPOCH), "1 Jan 1970, 00:00");
        assert_eq!(
            modified_text(UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000)),
            "14 Nov 2023, 22:13"
        );
        assert_eq!(
            modified_text(UNIX_EPOCH + std::time::Duration::from_mins(28_382_413)),
            "19 Dec 2023, 00:13"
        );
    }

    #[test]
    fn marks_with_sidecars_off_leave_the_file_byte_identical() {
        let (mut browse, root) = browsed("marks-off");
        browse.scan(true, false).unwrap();
        let path = root.join("shoot-a/one.jpg");
        let sidecar = root.join("shoot-a/one.jpg.negs");
        let before = std::fs::read(&sidecar).unwrap();
        let item = Item::photo(path.clone());
        let (changed, failure) = browse.set_rating(std::slice::from_ref(&item), 5, "Negs");
        assert_eq!((changed, failure), (1, None));
        assert_eq!(std::fs::read(&sidecar).unwrap(), before);
        assert_eq!(
            browse
                .photos()
                .iter()
                .find(|photo| photo.file.path == path)
                .unwrap()
                .rating,
            5
        );
        std::fs::remove_dir_all(&root).unwrap();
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
        assert_eq!(browse.restore(&moved, &mut bin).len(), 2);
        assert!(root.join("shoot-a/two.jpg").is_file());
        assert!(root.join("shoot-a/two.jpg.negs").is_file());
        assert!(
            browse
                .delete_plan(&[Item::photo(root.join("gone.jpg"))])
                .is_empty(),
            "a file not in the tree isn't deleted"
        );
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
        assert_eq!(
            read.mark(Path::new("/p/a.jpg")),
            KnownMark {
                rating: 3,
                flag: Some(Flag::Reject)
            }
        );
        assert_eq!(
            Known::from_json(&Json::parse(b"{}").unwrap()),
            Known::default()
        );
    }

    #[test]
    fn gear_and_year_facets_count_analysed_frames_and_filter_independently() {
        let (mut browse, root) = browsed("facets");
        let one = root.join("shoot-a/one.jpg");
        let two = root.join("shoot-a/two.jpg");
        let three = root.join("shoot-a/three.cr3");
        let four = root.join("shoot-b/four.jpg");
        browse.set_analysis(
            &one,
            Analysis {
                camera: Some("Sony A7".into()),
                lens: Some("FE 24mm".into()),
                capture_day: Some("2026-03-01".into()),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &two,
            Analysis {
                camera: Some("Sony A7".into()),
                lens: Some("FE 85mm".into()),
                capture_day: Some("2025-12-31".into()),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &three,
            Analysis {
                capture_day: Some("2024-06-01".into()),
                ..Default::default()
            },
        );
        browse.set_analysis(
            &four,
            Analysis {
                camera: Some("Canon R5".into()),
                lens: Some("RF 50mm".into()),
                capture_day: Some("2026-03-02".into()),
                ..Default::default()
            },
        );

        let facets = browse.facets().clone();
        let cameras: Vec<(&str, usize)> = facets
            .cameras
            .iter()
            .map(|f| (f.name.as_str(), f.count))
            .collect();
        assert_eq!(
            cameras,
            [("Sony A7", 2), ("Canon R5", 1), ("Unknown camera", 1)],
            "count first, letter next, unknown last"
        );
        let lenses: Vec<&str> = facets.lenses.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(lenses, ["FE 24mm", "FE 85mm", "RF 50mm"]);
        let years: Vec<(i32, usize)> = facets.years.iter().map(|f| (f.year, f.count)).collect();
        assert_eq!(years, [(2026, 2), (2025, 1), (2024, 1)], "newest first");
        let march = facets.years[0].days.clone();
        assert_eq!(march.start, crate::stats::parse_day("2026-01-01").unwrap());
        assert_eq!(march.end, crate::stats::parse_day("2027-01-01").unwrap());

        browse.set_camera_filter(Some(Camera::Named("Sony A7".into())));
        assert_eq!(browse.shown().len(), 2);
        browse.set_lens_filter(Some("FE 24mm".into()));
        assert_eq!(browse.shown().len(), 1, "camera and lens combine");
        browse.set_date_filter(Some(march));
        assert_eq!(browse.shown().len(), 1);
        assert_eq!(
            browse.facets().cameras[0].count,
            2,
            "counts stay on the album basis"
        );

        browse.set_folder(Some("Reel/a".into()));
        browse.set_search("one");
        browse.clear_scope();
        assert!(browse.camera_filter().is_none() && browse.lens_filter().is_none());
        assert_eq!(browse.folder_filter(), Some("Reel/a"), "the folder stays");
        assert_eq!(browse.search(), "one", "the search stays");
        assert_eq!(browse.shown().len(), 1, "the folder and search stay");
        browse.set_folder(None);
        browse.set_search("");

        let y2024 = browse
            .facets()
            .years
            .iter()
            .find(|f| f.year == 2024)
            .unwrap()
            .days
            .clone();
        browse.set_date_filter(Some(y2024));
        assert_eq!(
            browse.shown().len(),
            1,
            "the year filter shows exactly what the row counted"
        );
        assert_eq!(browse.shown()[0].name(), "three.cr3");
        browse.set_date_filter(None);

        browse.set_search("three");
        assert_eq!(
            browse
                .facets()
                .cameras
                .iter()
                .map(|f| f.count)
                .sum::<usize>(),
            1,
            "counts follow the search"
        );

        // A frame with no EXIF day takes its year from the capture time.
        browse.set_search("");
        let timestamp = crate::stats::days_from_civil(2023, 5, 1) * 86_400;
        browse.set_analysis(
            &four,
            Analysis {
                capture_timestamp: Some(timestamp),
                ..Default::default()
            },
        );
        let years: Vec<(i32, usize)> = browse
            .facets()
            .years
            .iter()
            .map(|f| (f.year, f.count))
            .collect();
        assert_eq!(
            years,
            [(2026, 1), (2025, 1), (2024, 1), (2023, 1)],
            "the capture time fills a missing day"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
