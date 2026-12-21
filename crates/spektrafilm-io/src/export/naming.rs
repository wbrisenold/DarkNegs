//! Export file names: the template tokens, sequence numbering and the
//! `stem_1`/`stem_2` names used when a file already exists.

use std::collections::HashSet;

/// The template used when none is set.
pub const DEFAULT_TEMPLATE: &str = "{original_filename}_edited";

/// The camera-capture date and time the date tokens print.
///
/// The caller fills it from EXIF; a missing date leaves the tokens empty
/// rather than printing today's date.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptureTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// Every token a template may contain.
pub const TOKENS: [&str; 9] = [
    "{original_filename}",
    "{original_filename_number}",
    "{sequence}",
    "{YYYY}",
    "{MM}",
    "{DD}",
    "{hh}",
    "{mm}",
    "{ss}",
];

/// The trailing digit run of a stem, which `{original_filename_number}` prints.
pub fn filename_number(stem: &str) -> &str {
    let digits_at = stem
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |index| index + 1);
    &stem[digits_at..]
}

/// `sequence` zero-padded to the width of `total`, so a run of 120 numbers
/// sorts by name and a run of 9 does not carry leading zeros.
pub fn sequence_string(sequence: usize, total: usize) -> String {
    let width = total.to_string().len().max(1);
    format!("{sequence:0width$}")
}

/// Fills a template in one pass, so a token that appears in the source name
/// is not replaced again.
pub fn render(
    template: &str,
    stem: &str,
    sequence: usize,
    total: usize,
    time: Option<CaptureTime>,
) -> String {
    let number = filename_number(stem);
    let sequence = sequence_string(sequence, total);
    let time = time.unwrap_or_default();
    let mut out = String::with_capacity(template.len() + stem.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let Some(close) = tail.find('}') else {
            out.push_str(tail);
            return out;
        };
        let token = &tail[..=close];
        let replacement = match token {
            "{original_filename}" => stem,
            "{original_filename_number}" => number,
            "{sequence}" => sequence.as_str(),
            "{YYYY}" => return finish_with_date(out, tail, close, time, DateToken::Year),
            "{MM}" => return finish_with_date(out, tail, close, time, DateToken::Month),
            "{DD}" => return finish_with_date(out, tail, close, time, DateToken::Day),
            "{hh}" => return finish_with_date(out, tail, close, time, DateToken::Hour),
            "{mm}" => return finish_with_date(out, tail, close, time, DateToken::Minute),
            "{ss}" => return finish_with_date(out, tail, close, time, DateToken::Second),
            _ => token,
        };
        out.push_str(replacement);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

enum DateToken {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
}

/// The date tokens need numbers, not borrows, so they take over the rest of
/// the pass once one appears.
fn finish_with_date(
    mut out: String,
    tail: &str,
    close: usize,
    time: CaptureTime,
    first: DateToken,
) -> String {
    let mut pending = Some(first);
    let mut rest = &tail[close + 1..];
    loop {
        if let Some(token) = pending.take() {
            match token {
                DateToken::Year => out.push_str(&format!("{:04}", time.year)),
                DateToken::Month => out.push_str(&format!("{:02}", time.month)),
                DateToken::Day => out.push_str(&format!("{:02}", time.day)),
                DateToken::Hour => out.push_str(&format!("{:02}", time.hour)),
                DateToken::Minute => out.push_str(&format!("{:02}", time.minute)),
                DateToken::Second => out.push_str(&format!("{:02}", time.second)),
            }
        }
        let Some(open) = rest.find('{') else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let Some(close) = tail.find('}') else {
            out.push_str(tail);
            return out;
        };
        pending = match &tail[..=close] {
            "{YYYY}" => Some(DateToken::Year),
            "{MM}" => Some(DateToken::Month),
            "{DD}" => Some(DateToken::Day),
            "{hh}" => Some(DateToken::Hour),
            "{mm}" => Some(DateToken::Minute),
            "{ss}" => Some(DateToken::Second),
            other => {
                out.push_str(other);
                None
            }
        };
        rest = &tail[close + 1..];
    }
}

/// A name that can only be a file name, never a path or a hidden file.
///
/// The reference panel writes the rendered template as-is. A template, or a
/// source name, containing a separator would write outside the chosen folder,
/// so separators become `-`, leading dots are kept off the front, and an empty
/// result falls back to `photo`.
pub fn safe_stem(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '\0' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        let fallback = fallback.trim().trim_matches('.');
        if fallback.is_empty() {
            "photo".into()
        } else {
            fallback.into()
        }
    } else {
        trimmed.into()
    }
}

/// `name.ext`, then `name_1.ext`, `name_2.ext`, … until `taken` says no.
///
/// Numbering starts at 1, as the reference panel's "Keep both" does. The
/// extension keeps its own case and the counter goes before it.
pub fn numbered(file_name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(file_name) {
        return file_name.into();
    }
    let (stem, extension) = split_extension(file_name);
    let mut counter = 1;
    loop {
        let candidate = if extension.is_empty() {
            format!("{stem}_{counter}")
        } else {
            format!("{stem}_{counter}.{extension}")
        };
        if !taken(&candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Splits `name.ext` at the last dot, leaving a dot-file's name whole.
fn split_extension(file_name: &str) -> (&str, &str) {
    match file_name.rfind('.') {
        Some(index) if index > 0 => (&file_name[..index], &file_name[index + 1..]),
        _ => (file_name, ""),
    }
}

/// Makes a whole batch unique in order, case-insensitively, so two sources
/// that render the same name become `name` and `name_1`.
pub fn unique_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut used: HashSet<String> = HashSet::new();
    names
        .into_iter()
        .map(|name| {
            let unique = numbered(&name, |candidate| used.contains(&candidate.to_lowercase()));
            used.insert(unique.to_lowercase());
            unique
        })
        .collect()
}

/// `stem_original.ext`, the second file an "also export the original" writes.
pub fn original_name(file_name: &str) -> String {
    let (stem, extension) = split_extension(file_name);
    if extension.is_empty() {
        format!("{stem}_original")
    } else {
        format!("{stem}_original.{extension}")
    }
}

/// `stem_mask_N_image.ext` and `stem_mask_N_alpha.png`, the files an
/// "export masks" writes. `index` is 1-based.
pub fn mask_names(file_name: &str, index: usize) -> (String, String) {
    let (stem, extension) = split_extension(file_name);
    let extension = if extension.is_empty() {
        "png"
    } else {
        extension
    };
    (
        format!("{stem}_mask_{index}_image.{extension}"),
        format!("{stem}_mask_{index}_alpha.png"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: CaptureTime = CaptureTime {
        year: 2026,
        month: 3,
        day: 7,
        hour: 9,
        minute: 4,
        second: 5,
    };

    #[test]
    fn renders_every_token() {
        let name = render(
            "{original_filename}_{original_filename_number}_{sequence}_{YYYY}{MM}{DD}_{hh}{mm}{ss}",
            "IMG_0412",
            3,
            12,
            Some(TIME),
        );
        assert_eq!(name, "IMG_0412_0412_03_20260307_090405");
    }

    #[test]
    fn sequence_pads_to_the_batch_width() {
        assert_eq!(sequence_string(3, 12), "03");
        assert_eq!(sequence_string(3, 9), "3");
        assert_eq!(sequence_string(120, 120), "120");
        assert_eq!(render("{sequence}", "a", 120, 120, None), "120");
    }

    #[test]
    fn filename_number_is_only_the_trailing_digits() {
        assert_eq!(filename_number("IMG_0412"), "0412");
        assert_eq!(filename_number("DSC0001"), "0001");
        assert_eq!(filename_number("photo"), "");
        // The trailing run is the number, even after a date's dashes.
        assert_eq!(filename_number("2026-03-07"), "07");
    }

    #[test]
    fn the_default_template_appends_edited() {
        assert_eq!(
            render(DEFAULT_TEMPLATE, "DSC_6426", 1, 1, None),
            "DSC_6426_edited"
        );
    }

    #[test]
    fn inserted_values_are_not_replaced_again() {
        // A source named like a token must survive the pass.
        assert_eq!(
            render("{original_filename}_{YYYY}", "{YYYY}", 1, 1, Some(TIME)),
            "{YYYY}_2026"
        );
    }

    #[test]
    fn unknown_tokens_are_left_alone() {
        assert_eq!(render("{camera}_{sequence}", "a", 1, 1, None), "{camera}_1");
        assert_eq!(render("{unterminated", "a", 1, 1, None), "{unterminated");
    }

    #[test]
    fn keep_both_numbers_from_one() {
        let existing = ["photo.jpg", "photo_1.jpg"];
        assert_eq!(
            numbered("photo.jpg", |candidate| existing.contains(&candidate)),
            "photo_2.jpg"
        );
        assert_eq!(numbered("fresh.jpg", |_| false), "fresh.jpg");
    }

    #[test]
    fn a_batch_with_one_name_gets_one_numbering() {
        let names = unique_names(["a.jpg".into(), "a.jpg".into(), "A.jpg".into()]);
        assert_eq!(names, ["a.jpg", "a_1.jpg", "A_2.jpg"]);
    }

    #[test]
    fn derived_names_keep_the_extension() {
        assert_eq!(original_name("photo.tiff"), "photo_original.tiff");
        assert_eq!(
            mask_names("photo.jpg", 2),
            (
                "photo_mask_2_image.jpg".into(),
                "photo_mask_2_alpha.png".into()
            )
        );
    }

    #[test]
    fn a_rendered_template_cannot_escape_the_folder() {
        assert_eq!(safe_stem("../etc/passwd", "photo"), "-etc-passwd");
        assert_eq!(safe_stem("a:b", "photo"), "a-b");
        assert_eq!(safe_stem("   ", "photo"), "photo");
        assert_eq!(safe_stem("", ""), "photo");
    }
}
