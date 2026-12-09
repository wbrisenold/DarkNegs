//! The Library's Statistics page numbers (`LibraryStats.swift`): what the
//! library holds, read from the browse tree, the cull analyses and the marks.
//!
//! Pure maths over civil days, so the page and its tests never touch the
//! clock. The caller passes today as a day number, and each photograph's file
//! time as one too; every other date comes from the analysis.
//!
//! Days are days since 1970-01-01, no zone. A capture day the EXIF fixes is
//! that calendar day. A timestamp is its UTC day, as the Mac reads it. Only
//! the file's modification time needs the machine's zone, and the caller
//! resolves it with [`local_day`].

use negs_library::Flag;
use negs_library::cull::{self, Analysis, Settings};

/// The three ranges the page offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Range {
    #[default]
    All,
    Year,
    Last12,
}

impl Range {
    pub const ALL: [Range; 3] = [Range::All, Range::Year, Range::Last12];

    pub fn title(self) -> &'static str {
        match self {
            Range::All => "All Time",
            Range::Year => "This Year",
            Range::Last12 => "Last 12 Months",
        }
    }

    pub fn calendar_title(self) -> &'static str {
        match self {
            Range::All => "All shooting months",
            Range::Year => "This year",
            Range::Last12 => "Last 12 months",
        }
    }

    /// The days counted, half-open: the first day up to the day after the
    /// last. Midnight that starts the next day belongs to the next day.
    pub fn date_filter(self, today: i64) -> Option<DateFilter> {
        let (year, _, _) = civil_from_days(today);
        match self {
            Range::All => None,
            Range::Year => Some(DateFilter { start: days_from_civil(year, 1, 1), end: days_from_civil(year + 1, 1, 1) }),
            // Twelve whole months back, then down to the start of that day.
            Range::Last12 => Some(DateFilter { start: start_of_day_shifted(today, -12), end: today + 1 }),
        }
    }
}

/// The days a range counts, half-open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateFilter {
    pub start: i64,
    pub end: i64,
}

impl DateFilter {
    pub fn contains(&self, day: i64) -> bool {
        day >= self.start && day < self.end
    }
}

/// One photograph as the page needs it, apart from the tree.
pub struct Photo<'a> {
    /// Relative folder; empty at the root.
    pub folder: &'a str,
    pub size: Option<u64>,
    /// Its file's modification day, in the caller's zone.
    pub modified_day: Option<i64>,
    pub rating: u8,
    pub flag: Option<Flag>,
    pub missing: bool,
    pub analysis: Option<&'a Analysis>,
}

impl Photo<'_> {
    /// Its capture day: the EXIF's own day, else the timestamp's UTC day, else
    /// the file's date (`LibraryStats.date(of:)`).
    pub fn day(&self) -> Option<i64> {
        if let Some(text) = self.analysis.and_then(|analysis| analysis.capture_day.as_deref())
            && let Some(day) = parse_day(text)
        {
            return Some(day);
        }
        if let Some(timestamp) = self.analysis.and_then(|analysis| analysis.capture_timestamp) {
            return Some(timestamp.div_euclid(86_400));
        }
        self.modified_day
    }

    pub fn is_analyzed(&self) -> bool {
        self.analysis.is_some()
    }
}

/// A camera or lens row.
#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    pub name: String,
    /// The analysis value a click filters by; `None` for unknown gear.
    pub filter: Option<String>,
    pub count: usize,
    pub picks: usize,
    pub rejects: usize,
}

impl Gear {
    pub fn keep_rate(&self) -> Option<f64> {
        (self.picks + self.rejects != 0).then(|| self.picks as f64 / (self.picks + self.rejects) as f64)
    }
}

/// One histogram bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub label: &'static str,
    pub count: usize,
}

/// One folder's photographs and size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Its last component; "Library root" at the root.
    pub name: String,
    /// Its relative path; empty at the root.
    pub path: String,
    pub count: usize,
    pub bytes: u64,
}

/// One day of the shooting calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub date: i64,
    pub count: usize,
}

/// One month of the shooting calendar: its days, with blanks before the first
/// weekday and after the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Month {
    pub label: String,
    pub days: Vec<Option<Day>>,
}

/// The four histograms' ladders (`LibraryStatsFilter.Metric`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Focal,
    Aperture,
    Shutter,
    Iso,
}

impl Metric {
    pub fn buckets(self) -> &'static [Bucket] {
        match self {
            Metric::Focal => &FOCAL_BUCKETS,
            Metric::Aperture => &APERTURE_BUCKETS,
            Metric::Shutter => &SHUTTER_BUCKETS,
            Metric::Iso => &ISO_BUCKETS,
        }
    }

    pub fn bucket(self, index: usize) -> Option<Bucket> {
        self.buckets().get(index).copied()
    }

    /// The bar a frame falls in; `None` for a value the ladder can't place.
    pub fn index(self, analysis: Option<&Analysis>) -> Option<usize> {
        let analysis = analysis?;
        match self {
            Metric::Focal => focal_index(analysis.focal_length_mm?),
            Metric::Aperture => aperture_index(analysis.aperture?),
            Metric::Shutter => shutter_index(shutter_seconds(analysis.shutter_speed.as_deref()?)?),
            Metric::Iso => iso_index(i64::from(analysis.iso?)),
        }
    }
}

/// Everything the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub total: usize,
    pub analyzed: usize,
    pub missing: usize,
    pub picks: usize,
    pub rejects: usize,
    pub unflagged: usize,
    pub unrated: usize,
    pub five_star: usize,
    pub total_bytes: u64,
    pub folder_count: usize,
    /// "Dec 2025 – Jan 2027", or "No capture dates".
    pub span: String,
    pub cameras: Vec<Gear>,
    pub lenses: Vec<Gear>,
    /// Analyzed frames whose analysis predates lens reading.
    pub lens_missing: usize,
    pub focal_lengths: Vec<Bucket>,
    pub apertures: Vec<Bucket>,
    pub shutters: Vec<Bucket>,
    pub isos: Vec<Bucket>,
    pub folders: Vec<Folder>,
    pub blurry: usize,
    pub exposure_issues: usize,
    pub duplicates: usize,
    pub closed_eyes: usize,
    pub back_focus: usize,
    pub calendar_months: Vec<Month>,
    pub calendar_frames: usize,
    pub calendar_days: usize,
    pub calendar_max: usize,
    pub calendar_title: &'static str,
}

impl Stats {
    pub fn keep_rate(&self) -> Option<f64> {
        (self.picks + self.rejects != 0).then(|| self.picks as f64 / (self.picks + self.rejects) as f64)
    }

    pub fn of(photos: &[Photo<'_>], range: Range, settings: &Settings, today: i64) -> Stats {
        let filter = range.date_filter(today);
        let in_range = photos.iter().filter(|photo| filter.is_none_or(|filter| photo.day().is_some_and(|day| filter.contains(day))));

        let (mut total, mut analyzed, mut missing) = (0usize, 0usize, 0usize);
        let (mut picks, mut rejects, mut unflagged) = (0usize, 0usize, 0usize);
        let (mut unrated, mut five_star, mut lens_missing) = (0usize, 0usize, 0usize);
        let mut bytes = 0u64;
        let mut folder_totals: Vec<(String, usize, u64)> = Vec::new();
        let mut camera_totals: Vec<(String, usize, usize, usize)> = Vec::new();
        let mut camera_unknown = (0usize, 0usize, 0usize);
        let mut lens_totals: Vec<(String, usize, usize, usize)> = Vec::new();
        let (mut focal, mut aperture, mut shutter, mut iso) = (FOCAL_BUCKETS, APERTURE_BUCKETS, SHUTTER_BUCKETS, ISO_BUCKETS);
        let (mut blurry, mut exposure_issues, mut duplicates) = (0usize, 0usize, 0usize);
        let (mut closed_eyes, mut back_focus) = (0usize, 0usize);
        let mut dates: Vec<i64> = Vec::new();
        let mut by_day: Vec<(i64, usize)> = Vec::new();

        for photo in in_range {
            total += 1;
            analyzed += usize::from(photo.is_analyzed());
            missing += usize::from(photo.missing);
            unrated += usize::from(photo.rating == 0);
            five_star += usize::from(photo.rating == 5);
            match photo.flag {
                Some(Flag::Pick) => picks += 1,
                Some(Flag::Reject) => rejects += 1,
                None => unflagged += 1,
            }
            let size = photo.size.unwrap_or(0);
            bytes = bytes.saturating_add(size);
            folder_total(&mut folder_totals, photo.folder, size);
            let (picked, rejected) = (usize::from(photo.flag == Some(Flag::Pick)), usize::from(photo.flag == Some(Flag::Reject)));

            if let Some(analysis) = photo.analysis {
                if analysis.lens.is_none() {
                    lens_missing += 1;
                }
                match analysis.camera.as_deref() {
                    Some(camera) => gear_total(&mut camera_totals, camera, picked, rejected),
                    None => {
                        camera_unknown.0 += 1;
                        camera_unknown.1 += picked;
                        camera_unknown.2 += rejected;
                    }
                }
                if let Some(lens) = analysis.lens.as_deref() {
                    gear_total(&mut lens_totals, lens, picked, rejected);
                }
                if let Some(index) = Metric::Focal.index(Some(analysis)) {
                    focal[index].count += 1;
                }
                if let Some(index) = Metric::Aperture.index(Some(analysis)) {
                    aperture[index].count += 1;
                }
                if let Some(index) = Metric::Shutter.index(Some(analysis)) {
                    shutter[index].count += 1;
                }
                if let Some(index) = Metric::Iso.index(Some(analysis)) {
                    iso[index].count += 1;
                }
                blurry += usize::from(cull::is_blurry(analysis, settings));
                exposure_issues += usize::from(cull::has_exposure_issue(analysis, settings));
                duplicates += usize::from(analysis.duplicate_group_id.is_some());
                closed_eyes += usize::from(analysis.closed_eyes.as_ref().is_some_and(|eyes| eyes.has_closed_eyes));
                back_focus += usize::from(analysis.subject_focus.as_ref().is_some_and(|focus| focus.verdict == "BackFocus"));
            }

            if let Some(day) = photo.day() {
                dates.push(day);
                match by_day.iter_mut().find(|(found, _)| *found == day) {
                    Some((_, count)) => *count += 1,
                    None => by_day.push((day, 1)),
                }
            }
        }

        let mut folders: Vec<Folder> = folder_totals
            .into_iter()
            .map(|(path, count, bytes)| Folder { name: if path.is_empty() { "Library root".into() } else { path.clone() }, path, count, bytes })
            .collect();
        folders.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        let cameras = gears(camera_totals, Some(camera_unknown), Some("Unknown camera"));
        let lenses = gears(lens_totals, None, None);

        let first = dates.iter().min().copied();
        let last = dates.iter().max().copied();
        let span = match (first, last) {
            (Some(first), Some(last)) => format!("{} – {}", month_year(first), month_year(last)),
            _ => "No capture dates".into(),
        };
        let (calendar_months, calendar_frames, calendar_days, calendar_max) = calendar(range, today, first, last, &by_day);

        Stats {
            total,
            analyzed,
            missing,
            picks,
            rejects,
            unflagged,
            unrated,
            five_star,
            total_bytes: bytes,
            folder_count: folders.len(),
            span,
            cameras,
            lenses,
            lens_missing,
            focal_lengths: focal.to_vec(),
            apertures: aperture.to_vec(),
            shutters: shutter.to_vec(),
            isos: iso.to_vec(),
            folders,
            blurry,
            exposure_issues,
            duplicates,
            closed_eyes,
            back_focus,
            calendar_months,
            calendar_frames,
            calendar_days,
            calendar_max,
            calendar_title: range.calendar_title(),
        }
    }
}

fn folder_total(totals: &mut Vec<(String, usize, u64)>, folder: &str, size: u64) {
    match totals.iter_mut().find(|(path, _, _)| path == folder) {
        Some((_, count, bytes)) => {
            *count += 1;
            *bytes = bytes.saturating_add(size);
        }
        None => totals.push((folder.to_string(), 1, size)),
    }
}

fn gear_total(totals: &mut Vec<(String, usize, usize, usize)>, name: &str, picks: usize, rejects: usize) {
    match totals.iter_mut().find(|(found, _, _, _)| found == name) {
        Some((_, count, found_picks, found_rejects)) => {
            *count += 1;
            *found_picks += picks;
            *found_rejects += rejects;
        }
        None => totals.push((name.to_string(), 1, picks, rejects)),
    }
}

/// Count first, name second; the unknown bucket sorts like any other.
fn gears(totals: Vec<(String, usize, usize, usize)>, unknown: Option<(usize, usize, usize)>, unknown_name: Option<&str>) -> Vec<Gear> {
    let mut gears: Vec<Gear> = totals
        .into_iter()
        .map(|(name, count, picks, rejects)| Gear { filter: Some(name.clone()), name, count, picks, rejects })
        .collect();
    if let (Some((count, picks, rejects)), Some(name)) = (unknown, unknown_name)
        && count > 0
    {
        gears.push(Gear { name: name.into(), filter: None, count, picks, rejects });
    }
    gears.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    gears
}

/// The calendar's months, frames, days and busiest day.
fn calendar(range: Range, today: i64, first: Option<i64>, last: Option<i64>, by_day: &[(i64, usize)]) -> (Vec<Month>, usize, usize, usize) {
    let months = month_span(range, today, first, last);
    let mut out = Vec::with_capacity(months.len());
    let (mut frames, mut days, mut max) = (0usize, 0usize, 0usize);
    for (year, month) in months {
        let start = days_from_civil(year, month, 1);
        let mut cells: Vec<Option<Day>> = vec![None; weekday(start) as usize];
        for offset in 0..month_length(year, month) {
            let date = start + offset;
            let count = by_day.iter().find(|(day, _)| *day == date).map_or(0, |(_, count)| *count);
            frames += count;
            days += usize::from(count > 0);
            max = max.max(count);
            cells.push(Some(Day { date, count }));
        }
        while !cells.len().is_multiple_of(7) {
            cells.push(None);
        }
        out.push(Month { label: month_year(start), days: cells });
    }
    (out, frames, days, max)
}

/// The months the calendar draws.
fn month_span(range: Range, today: i64, first: Option<i64>, last: Option<i64>) -> Vec<(i64, u32)> {
    let (year, month, _) = civil_from_days(today);
    match range {
        // January to December of this year, whatever month today is in.
        Range::Year => (0..12).map(|offset| add_months(year, 1, offset)).collect(),
        Range::Last12 => {
            let (start_year, start_month, _) = civil_from_days(start_of_day_shifted(today, -12));
            months_between((start_year, start_month), (year, month))
        }
        Range::All => match (first, last) {
            (Some(first), Some(last)) => {
                let (first_year, first_month, _) = civil_from_days(first);
                let (last_year, last_month, _) = civil_from_days(last);
                months_between((first_year, first_month), (last_year, last_month))
            }
            // Nothing dated: draw the window the page would count.
            _ => month_span(Range::Last12, today, None, None),
        },
    }
}

/// `(year, month)` pairs from `first` to `last`, both included.
fn months_between(first: (i64, u32), last: (i64, u32)) -> Vec<(i64, u32)> {
    let mut months = Vec::new();
    let (mut year, mut month) = first;
    while (year, month) <= last {
        months.push((year, month));
        (year, month) = add_months(year, month, 1);
    }
    months
}

/// `year`-`month` moved by `months`.
fn add_months(year: i64, month: u32, months: i64) -> (i64, u32) {
    let index = year * 12 + i64::from(month) - 1 + months;
    (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32)
}

/// The start of the day `months` months before `day`'s month and date, pinned
/// to the last day of a shorter month.
fn start_of_day_shifted(day: i64, months: i64) -> i64 {
    let (year, month, month_day) = civil_from_days(day);
    let (year, month) = add_months(year, month, months);
    days_from_civil(year, month, month_day.min(month_length(year, month)))
}

/// Days in `month`, leap years included.
fn month_length(year: i64, month: u32) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
    }
}

/// Day of the week, 0 is Sunday: the calendar's first column.
fn weekday(day: i64) -> u32 {
    (day + 4).rem_euclid(7) as u32
}

/// `yyyy-MM-dd` as a day number; `None` for text that isn't one.
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || day < 1 || day > month_length(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// `yyyy-MM-dd`, the analysis's own spelling of a day.
pub fn day_key(day: i64) -> String {
    let (year, month, date) = civil_from_days(day);
    format!("{year:04}-{month:02}-{date:02}")
}

/// The local calendar day of an instant, for a file's own date.
#[cfg(unix)]
pub fn local_day(seconds: i64) -> i64 {
    // SAFETY: `localtime_r` fills the struct it is handed and reads only the
    // instant; both pointers are to live local values.
    unsafe {
        let instant = seconds as libc::time_t;
        let mut parts: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&instant, &mut parts).is_null() {
            return seconds.div_euclid(86_400);
        }
        days_from_civil(i64::from(parts.tm_year) + 1900, (parts.tm_mon + 1) as u32, i64::from(parts.tm_mday))
    }
}

/// The local calendar day of an instant; UTC where the zone can't be read.
#[cfg(not(unix))]
pub fn local_day(seconds: i64) -> i64 {
    seconds.div_euclid(86_400)
}

/// Today, as the machine's zone reads it (`LibraryStatsView`'s `now`).
pub fn today() -> i64 {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    local_day(seconds)
}

/// "Dec 2025".
pub fn month_year(day: i64) -> String {
    let (year, month, _) = civil_from_days(day);
    format!("{} {year}", MONTHS[(month - 1) as usize])
}

/// "7 Dec 2025", a calendar square's tooltip.
pub fn day_text(day: i64) -> String {
    let (year, month, date) = civil_from_days(day);
    format!("{date} {} {year}", MONTHS[(month - 1) as usize])
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// "1,234": the page's counts, grouped as the Mac's formatter groups them.
pub fn count_text(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// "60%", rounded as the Mac rounds it.
pub fn percent(rate: f64) -> String {
    format!("{}%", (rate * 100.0).round() as i64)
}

const FOCAL_BUCKETS: [Bucket; 7] = [
    Bucket { label: "≤ 24 mm", count: 0 },
    Bucket { label: "25 – 34 mm", count: 0 },
    Bucket { label: "35 – 49 mm", count: 0 },
    Bucket { label: "50 – 69 mm", count: 0 },
    Bucket { label: "70 – 99 mm", count: 0 },
    Bucket { label: "100 – 199 mm", count: 0 },
    Bucket { label: "200 mm +", count: 0 },
];

const APERTURE_BUCKETS: [Bucket; 6] = [
    Bucket { label: "≤ f/1.8", count: 0 },
    Bucket { label: "f/2 – f/2.8", count: 0 },
    Bucket { label: "f/3.2 – f/4", count: 0 },
    Bucket { label: "f/4.5 – f/5.6", count: 0 },
    Bucket { label: "f/6.3 – f/8", count: 0 },
    Bucket { label: "f/9 +", count: 0 },
];

const SHUTTER_BUCKETS: [Bucket; 8] = [
    Bucket { label: "1/1000 or faster", count: 0 },
    Bucket { label: "1/500 – 1/999", count: 0 },
    Bucket { label: "1/250 – 1/499", count: 0 },
    Bucket { label: "1/125 – 1/249", count: 0 },
    Bucket { label: "1/60 – 1/124", count: 0 },
    Bucket { label: "1/30 – 1/59", count: 0 },
    Bucket { label: "1/15 – 1/29", count: 0 },
    Bucket { label: "Slower than 1/15", count: 0 },
];

const ISO_BUCKETS: [Bucket; 6] = [
    Bucket { label: "ISO 100 or less", count: 0 },
    Bucket { label: "ISO 200 – 400", count: 0 },
    Bucket { label: "ISO 500 – 800", count: 0 },
    Bucket { label: "ISO 1000 – 1600", count: 0 },
    Bucket { label: "ISO 2000 – 3200", count: 0 },
    Bucket { label: "ISO 6400 +", count: 0 },
];

pub fn focal_index(value: f64) -> Option<usize> {
    if !(value > 0.0) {
        return None;
    }
    Some(if value <= 24.0 {
        0
    } else if value <= 34.0 {
        1
    } else if value <= 49.0 {
        2
    } else if value <= 69.0 {
        3
    } else if value <= 99.0 {
        4
    } else if value <= 199.0 {
        5
    } else {
        6
    })
}

pub fn aperture_index(value: f64) -> Option<usize> {
    if !(value > 0.0) {
        return None;
    }
    Some(if value <= 1.8 {
        0
    } else if value <= 2.8 {
        1
    } else if value <= 4.0 {
        2
    } else if value <= 5.6 {
        3
    } else if value <= 8.0 {
        4
    } else {
        5
    })
}

/// "1/125" or "0.008" as seconds.
pub fn shutter_seconds(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    match text.split_once('/') {
        Some((top, bottom)) => {
            let (top, bottom): (f64, f64) = (top.parse().ok()?, bottom.parse().ok()?);
            (bottom > 0.0).then(|| top / bottom)
        }
        None => {
            let seconds: f64 = text.parse().ok()?;
            (seconds > 0.0).then_some(seconds)
        }
    }
}

pub fn shutter_index(seconds: f64) -> Option<usize> {
    if !(seconds > 0.0) {
        return None;
    }
    let ladder = [1.0 / 1000.0, 1.0 / 500.0, 1.0 / 250.0, 1.0 / 125.0, 1.0 / 60.0, 1.0 / 30.0, 1.0 / 15.0];
    Some(ladder.iter().position(|limit| seconds <= *limit).unwrap_or(7))
}

pub fn iso_index(value: i64) -> Option<usize> {
    if value <= 0 {
        return None;
    }
    Some(if value <= 100 {
        0
    } else if value <= 400 {
        1
    } else if value <= 800 {
        2
    } else if value <= 1600 {
        3
    } else if value <= 3200 {
        4
    } else {
        5
    })
}

/// Howard Hinnant's days-from-civil: 1970-01-01 is day 0.
fn days_from_civil(year: i64, month: u32, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The inverse of [`days_from_civil`]: year, month, day of the month.
fn civil_from_days(days: i64) -> (i64, u32, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 { month_prime + 3 } else { month_prime - 9 };
    (if month <= 2 { year + 1 } else { year }, month as u32, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use negs_library::cull::{Blur, ClosedEyes, Exposure, SubjectFocus};

    /// The Mac tests' `statsNow`: 2026-12-07 15:30, read as a day.
    fn now() -> i64 {
        days_from_civil(2026, 12, 7)
    }

    fn day(year: i64, month: u32, date: i64) -> i64 {
        days_from_civil(year, month, date)
    }

    /// One fixture photograph: its analysis, kept alive for the row to borrow.
    struct Asset {
        rating: u8,
        flag: Option<Flag>,
        missing: bool,
        folder: String,
        analysis: Option<Analysis>,
    }

    fn asset(rating: u8, flag: Option<Flag>, missing: bool, folder: &str, analysis: Option<Analysis>) -> Asset {
        Asset { rating, flag, missing, folder: folder.into(), analysis }
    }

    fn photo<'a>(asset: &'a Asset) -> Photo<'a> {
        Photo {
            folder: &asset.folder,
            size: None,
            modified_day: None,
            rating: asset.rating,
            flag: asset.flag,
            missing: asset.missing,
            analysis: asset.analysis.as_ref(),
        }
    }

    /// The Mac's fixture: dates on both sides of every boundary the page uses.
    fn fixture() -> Vec<Asset> {
        vec![
            asset(
                0,
                Some(Flag::Pick),
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2025-12-07".into()),
                    camera: Some("Sony A7".into()),
                    lens: Some("FE 24mm".into()),
                    focal_length_mm: Some(20.0),
                    aperture: Some(1.8),
                    shutter_speed: Some("1/1000".into()),
                    iso: Some(100),
                    blur: Some(Blur { mean_tile_variance: 200.0, ..Blur::default() }),
                    ..Analysis::default()
                }),
            ),
            asset(
                0,
                Some(Flag::Reject),
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2025-12-06".into()),
                    camera: Some("Sony A7".into()),
                    lens: Some("FE 50mm".into()),
                    focal_length_mm: Some(50.0),
                    aperture: Some(2.8),
                    shutter_speed: Some("1/125".into()),
                    iso: Some(800),
                    blur: Some(Blur::default()),
                    ..Analysis::default()
                }),
            ),
            asset(
                5,
                Some(Flag::Pick),
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2026-01-01".into()),
                    camera: Some("Fujifilm X-T5".into()),
                    lens: Some("XF 56mm".into()),
                    focal_length_mm: Some(85.0),
                    aperture: Some(4.0),
                    shutter_speed: Some("1/60".into()),
                    iso: Some(1600),
                    subject_focus: Some(SubjectFocus { verdict: "BackFocus".into(), ..SubjectFocus::default() }),
                    ..Analysis::default()
                }),
            ),
            asset(
                0,
                None,
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2025-12-31".into()),
                    camera: Some("Sony A7".into()),
                    exposure: Some(Exposure { pct_underexposed: 0.5, ..Exposure::default() }),
                    ..Analysis::default()
                }),
            ),
            asset(
                0,
                Some(Flag::Reject),
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2026-12-07".into()),
                    camera: Some("Fujifilm X-T5".into()),
                    lens: Some("XF 56mm".into()),
                    duplicate_group_id: Some("group-1".into()),
                    ..Analysis::default()
                }),
            ),
            asset(
                0,
                Some(Flag::Pick),
                false,
                "",
                Some(Analysis {
                    capture_day: Some("2027-01-01".into()),
                    focal_length_mm: Some(100.0),
                    aperture: Some(8.0),
                    shutter_speed: Some("1/30".into()),
                    iso: Some(3200),
                    closed_eyes: Some(ClosedEyes { has_closed_eyes: true, ..ClosedEyes::default() }),
                    ..Analysis::default()
                }),
            ),
            asset(0, None, true, "", None),
        ]
    }

    fn counts(stats: &Stats) -> Vec<usize> {
        vec![stats.total, stats.analyzed, stats.missing, stats.picks, stats.rejects, stats.unflagged, stats.unrated, stats.five_star]
    }

    fn bucket_counts(buckets: &[Bucket]) -> Vec<usize> {
        buckets.iter().map(|bucket| bucket.count).collect()
    }

    #[test]
    fn last_12_months_is_whole_days_and_includes_its_first_day_at_any_hour() {
        let filter = Range::Last12.date_filter(now()).expect("window");
        assert_eq!(filter.start, day(2025, 12, 7));
        assert_eq!(filter.end, day(2026, 12, 8));
        assert!(!filter.contains(day(2025, 12, 6)));
        assert!(filter.contains(day(2025, 12, 7)));
        assert!(filter.contains(day(2026, 12, 7)));
        assert!(!filter.contains(day(2026, 12, 8)));
    }

    #[test]
    fn this_year_starts_on_january_1_and_ends_before_next_january_1() {
        let filter = Range::Year.date_filter(now()).expect("window");
        assert_eq!(filter.start, day(2026, 1, 1));
        assert_eq!(filter.end, day(2027, 1, 1));
        assert!(!filter.contains(day(2025, 12, 31)));
        assert!(filter.contains(day(2026, 1, 1)));
        assert!(filter.contains(day(2026, 12, 31)));
        assert!(!filter.contains(day(2027, 1, 1)));
    }

    #[test]
    fn keep_rate_ranges_and_histograms_count_the_fixed_fixture() {
        let fixture = fixture();
        let photos: Vec<Photo<'_>> = fixture.iter().map(photo).collect();
        let settings = Settings::default();

        let all = Stats::of(&photos, Range::All, &settings, now());
        assert_eq!(counts(&all), [7, 6, 1, 3, 2, 2, 6, 1]);
        assert_eq!(all.keep_rate(), Some(0.6));
        assert_eq!(bucket_counts(&all.focal_lengths), [1, 0, 0, 1, 1, 1, 0]);
        assert_eq!(bucket_counts(&all.apertures), [1, 1, 1, 0, 1, 0]);
        assert_eq!(bucket_counts(&all.shutters), [1, 0, 0, 1, 1, 1, 0, 0]);
        assert_eq!(bucket_counts(&all.isos), [1, 0, 1, 1, 1, 0]);
        assert_eq!((all.blurry, all.exposure_issues, all.duplicates, all.closed_eyes, all.back_focus), (1, 1, 1, 1, 1));
        let sony = all.cameras.iter().find(|gear| gear.name == "Sony A7").expect("Sony");
        assert_eq!(sony.count, 3);
        assert_eq!(sony.keep_rate(), Some(0.5));
        assert_eq!(all.cameras.iter().find(|gear| gear.name == "Fujifilm X-T5").map(|gear| gear.count), Some(2));
        assert_eq!(all.cameras.iter().find(|gear| gear.name == "Unknown camera").map(|gear| gear.count), Some(1));
        assert_eq!(all.lens_missing, 2);
        assert_eq!(all.lenses.iter().find(|gear| gear.name == "XF 56mm").map(|gear| gear.count), Some(2));
        assert_eq!((all.calendar_frames, all.calendar_days), (6, 6));
        assert_eq!(all.folder_count, 1);
        assert_eq!(all.folders.first().map(|folder| folder.name.as_str()), Some("Library root"));

        let last12 = Stats::of(&photos, Range::Last12, &settings, now());
        assert_eq!(counts(&last12), [4, 4, 0, 2, 1, 1, 3, 1]);
        assert_eq!(last12.keep_rate(), Some(2.0 / 3.0));
        assert_eq!(bucket_counts(&last12.focal_lengths), [1, 0, 0, 0, 1, 0, 0]);
        assert_eq!((last12.blurry, last12.exposure_issues, last12.duplicates, last12.back_focus), (0, 1, 1, 1));
        assert_eq!((last12.calendar_frames, last12.calendar_days), (4, 4));

        let year = Stats::of(&photos, Range::Year, &settings, now());
        assert_eq!(counts(&year), [2, 2, 0, 1, 1, 0, 1, 1]);
        assert_eq!(year.keep_rate(), Some(0.5));
        assert_eq!(bucket_counts(&year.focal_lengths), [0, 0, 0, 0, 1, 0, 0]);
        assert_eq!(year.cameras.iter().find(|gear| gear.name == "Fujifilm X-T5").map(|gear| gear.count), Some(2));
        assert_eq!(year.back_focus, 1);
        assert_eq!((year.calendar_frames, year.calendar_days), (2, 2));
    }

    #[test]
    fn the_calendar_counts_only_dated_frames() {
        let fixture = fixture();
        let photos: Vec<Photo<'_>> = fixture.iter().map(photo).collect();
        let all = Stats::of(&photos, Range::All, &Settings::default(), now());
        assert_eq!(all.total, 7, "the undated missing file is still a photograph");
        assert_eq!(all.calendar_frames, 6, "but it has no square");
        assert_eq!(all.calendar_max, 1);
        assert_eq!(all.span, "Dec 2025 – Jan 2027");
    }

    #[test]
    fn a_late_capture_on_the_windows_first_day_is_counted() {
        let late = Analysis { capture_timestamp: Some(day(2025, 12, 7) * 86_400 + 23 * 3600 + 45 * 60), ..Analysis::default() };
        let assets = [asset(0, None, false, "", Some(late))];
        let photos: Vec<Photo<'_>> = assets.iter().map(photo).collect();
        let stats = Stats::of(&photos, Range::Last12, &Settings::default(), now());
        assert_eq!(stats.total, 1);
        assert_eq!(stats.calendar_frames, 1);
    }

    #[test]
    fn a_files_own_date_fills_in_for_a_frame_without_capture_data() {
        let assets = [Asset { rating: 0, flag: None, missing: false, folder: "trip".into(), analysis: None }];
        let mut rows: Vec<Photo<'_>> = assets.iter().map(photo).collect();
        rows[0].modified_day = Some(day(2026, 6, 1));
        let stats = Stats::of(&rows, Range::Year, &Settings::default(), now());
        assert_eq!(stats.total, 1);
        assert_eq!(stats.calendar_frames, 1);
        assert_eq!(stats.folders[0].name, "trip");
        assert_eq!(stats.cameras.len(), 0, "no analysis, no gear");
    }

    #[test]
    fn the_year_ladder_places_every_edge() {
        assert_eq!(focal_index(24.0), Some(0));
        assert_eq!(focal_index(25.0), Some(1));
        assert_eq!(focal_index(199.0), Some(5));
        assert_eq!(focal_index(200.0), Some(6));
        assert_eq!(focal_index(0.0), None);
        assert_eq!(aperture_index(1.8), Some(0));
        assert_eq!(aperture_index(9.0), Some(5));
        assert_eq!(shutter_index(1.0 / 1000.0), Some(0));
        assert_eq!(shutter_index(1.0 / 200.0), Some(3));
        assert_eq!(shutter_index(1.0 / 120.0), Some(4));
        assert_eq!(shutter_index(2.0), Some(7));
        assert_eq!(iso_index(100), Some(0));
        assert_eq!(iso_index(3201), Some(5));
        assert_eq!(shutter_seconds("1/125"), Some(0.008));
        assert_eq!(shutter_seconds("0.5"), Some(0.5));
        assert_eq!(shutter_seconds("1/0"), None);
        assert_eq!(shutter_seconds(""), None);
    }

    #[test]
    fn dates_and_labels_round_trip() {
        for (year, month, date) in [(2025, 12, 6), (2026, 1, 1), (2027, 1, 1), (1970, 1, 1), (1969, 12, 31)] {
            let day = days_from_civil(year, month, date);
            assert_eq!(civil_from_days(day), (year, month, date));
            assert_eq!(parse_day(&day_key(day)), Some(day));
        }
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(parse_day("2026-13-01"), None);
        assert_eq!(weekday(days_from_civil(1970, 1, 1)), 4, "a Thursday");
        assert_eq!(month_year(days_from_civil(2025, 12, 7)), "Dec 2025");
        assert_eq!(day_text(days_from_civil(2025, 12, 7)), "7 Dec 2025");
        assert_eq!(start_of_day_shifted(days_from_civil(2026, 3, 31), -1), days_from_civil(2026, 2, 28));
        assert_eq!(start_of_day_shifted(days_from_civil(2024, 3, 31), -1), days_from_civil(2024, 2, 29));
    }

    #[test]
    fn counts_and_percentages_read_as_the_mac_writes_them() {
        assert_eq!(count_text(0), "0");
        assert_eq!(count_text(999), "999");
        assert_eq!(count_text(1234), "1,234");
        assert_eq!(count_text(1_234_567), "1,234,567");
        assert_eq!(percent(0.6), "60%");
        assert_eq!(percent(2.0 / 3.0), "67%");
    }

    #[test]
    fn a_month_grid_starts_on_the_first_day_weekday_and_fills_every_row() {
        let stats = Stats::of(&[], Range::Year, &Settings::default(), now());
        assert_eq!(stats.calendar_months.len(), 12);
        assert_eq!(stats.calendar_months[0].label, "Jan 2026");
        for month in &stats.calendar_months {
            assert_eq!(month.days.len() % 7, 0, "{} has whole weeks", month.label);
        }
        let january = &stats.calendar_months[0];
        let first = january.days.iter().position(Option::is_some).expect("a first day");
        assert_eq!(first as u32, weekday(days_from_civil(2026, 1, 1)));
        assert_eq!(january.days.iter().filter(|cell| cell.is_some()).count(), 31);
    }
}
