//! The metadata ladders and civil days the Library's Statistics page reads
//! (`LibraryStatsFilter`, `LibraryStatsFilter.Metric`), so the page that
//! counts in them and the grid that a row scopes share one set of rules.

use crate::cull::Analysis;

/// The four histograms' fixed ladders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed metric set matched exhaustively in app"
)]
pub enum Metric {
    /// Focal length in millimetres.
    Focal,
    /// Aperture f-number.
    Aperture,
    /// Shutter speed.
    Shutter,
    /// ISO sensitivity.
    Iso,
}

impl Metric {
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

/// One histogram bar: `metric`'s `index` in its ladder, and the word a
/// Statistics chip shows for it (`LibraryStatsFilter`). `title` is display
/// text only; matching reads `metric` and `index`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatFilter {
    /// Histogram whose ladder holds `index`.
    pub metric: Metric,
    /// Bar index in that histogram's ladder.
    pub index: usize,
    /// Chip text; matching ignores it.
    pub title: String,
}

impl StatFilter {
    /// Whether `analysis` lands in this bar.
    pub fn matches(&self, analysis: &Analysis) -> bool {
        self.metric.index(Some(analysis)) == Some(self.index)
    }
}

/// Focal length's bar index, or `None` for a non-positive value.
pub fn focal_index(value: f64) -> Option<usize> {
    if value <= 0.0 || value.is_nan() {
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

/// Aperture's bar index, or `None` for a non-positive value.
pub fn aperture_index(value: f64) -> Option<usize> {
    if value <= 0.0 || value.is_nan() {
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
    if let Some((top, bottom)) = text.split_once('/') {
        let (top, bottom): (f64, f64) = (top.parse().ok()?, bottom.parse().ok()?);
        (bottom > 0.0).then(|| top / bottom)
    } else {
        let seconds: f64 = text.parse().ok()?;
        (seconds > 0.0).then_some(seconds)
    }
}

/// Shutter speed's bar index, or `None` for a non-positive value.
pub fn shutter_index(seconds: f64) -> Option<usize> {
    if seconds <= 0.0 || seconds.is_nan() {
        return None;
    }
    let ladder = [
        1.0 / 1000.0,
        1.0 / 500.0,
        1.0 / 250.0,
        1.0 / 125.0,
        1.0 / 60.0,
        1.0 / 30.0,
        1.0 / 15.0,
    ];
    Some(
        ladder
            .iter()
            .position(|limit| seconds <= *limit)
            .unwrap_or(7),
    )
}

/// ISO's bar index, or `None` for a non-positive value.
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

/// `yyyy-MM-dd` as a day number; `None` for text that isn't one.
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || !(1..=12).contains(&month)
        || day < 1
        || day > month_length(year, month)
    {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Days in `month`, leap years included.
pub fn month_length(year: i64, month: u32) -> i64 {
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
pub fn weekday(day: i64) -> u32 {
    u32::try_from((day + 4).rem_euclid(7)).unwrap_or(0)
}

/// Howard Hinnant's days-from-civil: 1970-01-01 is day 0.
pub fn days_from_civil(year: i64, month: u32, day: i64) -> i64 {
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
pub fn civil_from_days(days: i64) -> (i64, u32, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (
        if month <= 2 { year + 1 } else { year },
        u32::try_from(month).unwrap_or(1),
        day,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladders_place_every_edge() {
        assert_eq!(focal_index(24.0), Some(0));
        assert_eq!(focal_index(25.0), Some(1));
        assert_eq!(focal_index(200.0), Some(6));
        assert_eq!(focal_index(0.0), None);
        assert_eq!(aperture_index(1.8), Some(0));
        assert_eq!(aperture_index(9.0), Some(5));
        assert_eq!(shutter_index(1.0 / 1000.0), Some(0));
        assert_eq!(shutter_index(1.0 / 200.0), Some(3));
        assert_eq!(shutter_seconds("1/125"), Some(0.008));
        assert_eq!(shutter_seconds("1/0"), None);
        assert_eq!(iso_index(100), Some(0));
        assert_eq!(iso_index(3201), Some(5));
    }

    #[test]
    fn a_bar_matches_the_frames_the_ladder_puts_in_it() {
        let frame = Analysis {
            focal_length_mm: Some(50.0),
            ..Analysis::default()
        };
        let bar = StatFilter {
            metric: Metric::Focal,
            index: 3,
            title: "50 – 69 mm".into(),
        };
        assert!(bar.matches(&frame));
        assert!(
            !StatFilter {
                index: 2,
                ..bar.clone()
            }
            .matches(&frame)
        );
        assert!(!bar.matches(&Analysis::default()), "no value, no bar");
    }

    #[test]
    fn dates_round_trip() {
        for (year, month, date) in [(2025, 12, 6), (2026, 1, 1), (1970, 1, 1), (1969, 12, 31)] {
            let day = days_from_civil(year, month, date);
            assert_eq!(civil_from_days(day), (year, month, date));
            assert_eq!(
                parse_day(&format!("{year:04}-{month:02}-{date:02}")),
                Some(day)
            );
        }
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(weekday(days_from_civil(1970, 1, 1)), 4, "a Thursday");
    }
}
