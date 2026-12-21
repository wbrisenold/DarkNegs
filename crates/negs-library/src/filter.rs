//! Which photographs the strip and grid show, and the words for it
//! (`LibraryFilter`, `SheetWords`, `FilterMenu`).

use crate::item::Summary;
use crate::json::Json;
use crate::sidecar::Flag;
use std::collections::BTreeSet;

/// Rating choice in the filter menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed rating filter matched exhaustively in app"
)]
pub enum RatingFilter {
    /// Any rating.
    #[default]
    Any,
    /// At least this many stars, 1 to 5.
    AtLeast(u8),
    /// Unrated photographs only.
    Unrated,
}

impl RatingFilter {
    /// In the menu's order.
    pub const CHOICES: [RatingFilter; 7] = [
        RatingFilter::Any,
        RatingFilter::AtLeast(1),
        RatingFilter::AtLeast(2),
        RatingFilter::AtLeast(3),
        RatingFilter::AtLeast(4),
        RatingFilter::AtLeast(5),
        RatingFilter::Unrated,
    ];
}

/// Flag choice in the filter menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed flag filter matched exhaustively in app"
)]
pub enum FlagFilter {
    /// Picked photographs.
    Pick,
    /// Maybe photographs.
    Maybe,
    /// Photographs without a flag.
    Unflagged,
    /// Rejected photographs.
    Reject,
}

impl FlagFilter {
    /// In the menu's order, with its words.
    pub const CHOICES: [(FlagFilter, &'static str); 4] = [
        (FlagFilter::Pick, "Picks"),
        (FlagFilter::Maybe, "Maybe"),
        (FlagFilter::Unflagged, "Unflagged"),
        (FlagFilter::Reject, "Rejected"),
    ];

    fn of(flag: Option<Flag>) -> FlagFilter {
        match flag {
            Some(Flag::Pick) => FlagFilter::Pick,
            Some(Flag::Maybe) => FlagFilter::Maybe,
            Some(Flag::Reject) => FlagFilter::Reject,
            None => FlagFilter::Unflagged,
        }
    }

    fn key(self) -> &'static str {
        match self {
            FlagFilter::Pick => "pick",
            FlagFilter::Maybe => "maybe",
            FlagFilter::Unflagged => "unflagged",
            FlagFilter::Reject => "reject",
        }
    }
}

/// Edited-state choice in the filter menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::exhaustive_enums,
    reason = "closed edits filter matched exhaustively in app"
)]
pub enum EditsFilter {
    /// Any edits state.
    #[default]
    Any,
    /// Photographs with edits.
    Edited,
    /// Photographs without edits.
    Unedited,
}

/// Remembered for the app, not per folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Rating range to show.
    pub rating: RatingFilter,
    /// The flags shown; empty shows every one.
    pub flags: BTreeSet<FlagFilter>,
    /// Edits state to show.
    pub edits: EditsFilter,
}

/// How many photographs each filter choice would show, under the other
/// choices as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterCounts {
    /// `RatingFilter::CHOICES` order.
    pub ratings: [usize; RatingFilter::CHOICES.len()],
    /// `FlagFilter::CHOICES` order.
    pub flags: [usize; FlagFilter::CHOICES.len()],
    /// Photographs with edits.
    pub edited: usize,
    /// Photographs without edits.
    pub unedited: usize,
}

/// A part of the sheet's sentence: words, then an underlined one that
/// opens the filter menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterWord {
    /// Words before the underlined link.
    pub lead: String,
    /// Underlined text that opens the filter menu.
    pub word: String,
}

impl Filter {
    /// Whether any filter choice differs from the default.
    pub fn active(&self) -> bool {
        *self != Filter::default()
    }

    /// Whether `summary` passes every filter choice.
    pub fn includes(&self, summary: &Summary) -> bool {
        Self::rating_matches(self.rating, summary)
            && self.flag_matches(summary)
            && Self::edits_matches(self.edits, summary)
    }

    fn rating_matches(rating: RatingFilter, summary: &Summary) -> bool {
        match rating {
            RatingFilter::Any => true,
            RatingFilter::AtLeast(stars) => summary.rating >= stars,
            RatingFilter::Unrated => summary.rating == 0,
        }
    }

    fn flag_matches(&self, summary: &Summary) -> bool {
        self.flags.is_empty() || self.flags.contains(&FlagFilter::of(summary.flag))
    }

    fn edits_matches(edits: EditsFilter, summary: &Summary) -> bool {
        match edits {
            EditsFilter::Any => true,
            EditsFilter::Edited => summary.edited,
            EditsFilter::Unedited => !summary.edited,
        }
    }

    /// The menu's flag items turn on and off.
    pub fn toggle_flag(&mut self, flag: FlagFilter) {
        if !self.flags.remove(&flag) {
            self.flags.insert(flag);
        }
    }

    /// Edited and Unedited exclude each other; choosing the one that's on
    /// turns it off.
    pub fn toggle_edits(&mut self, choice: EditsFilter) {
        self.edits = if self.edits == choice {
            EditsFilter::Any
        } else {
            choice
        };
    }

    /// What the filter lets through, as the sheet's sentence says it:
    /// "rated *★★★ or more*", "*picks or rejected*", "*edited*".
    pub fn words(&self) -> Vec<FilterWord> {
        let mut parts = Vec::new();
        let part = |lead: &str, word: String| FilterWord {
            lead: lead.into(),
            word,
        };
        match self.rating {
            RatingFilter::Any => {}
            RatingFilter::AtLeast(5) => parts.push(part("rated ", "★★★★★".into())),
            RatingFilter::AtLeast(stars) => parts.push(part(
                "rated ",
                format!("{} or more", "★".repeat(usize::from(stars))),
            )),
            RatingFilter::Unrated => parts.push(part("", "unrated".into())),
        }
        let flags: Vec<String> = FlagFilter::CHOICES
            .iter()
            .filter(|(f, _)| self.flags.contains(f))
            .map(|(_, t)| t.to_lowercase())
            .collect();
        if !flags.is_empty() {
            parts.push(part("", flags.join(" or ")));
        }
        match self.edits {
            EditsFilter::Any => {}
            EditsFilter::Edited => parts.push(part("", "edited".into())),
            EditsFilter::Unedited => parts.push(part("", "unedited".into())),
        }
        parts
    }

    /// Counts each choice with the other dimensions as they are. A flag's
    /// count is its own photographs, not the union with the other flags.
    pub fn counts(&self, summaries: impl Iterator<Item = Summary>) -> FilterCounts {
        let mut counts = FilterCounts::default();
        for summary in summaries {
            let rating = Self::rating_matches(self.rating, &summary);
            let flags = self.flag_matches(&summary);
            let edits = Self::edits_matches(self.edits, &summary);
            if flags && edits {
                for (index, choice) in RatingFilter::CHOICES.iter().enumerate() {
                    if Self::rating_matches(*choice, &summary) {
                        counts.ratings[index] += 1;
                    }
                }
            }
            if rating
                && edits
                && let Some(index) = FlagFilter::CHOICES
                    .iter()
                    .position(|(flag, _)| *flag == FlagFilter::of(summary.flag))
            {
                counts.flags[index] += 1;
            }
            if rating && flags {
                if summary.edited {
                    counts.edited += 1;
                } else {
                    counts.unedited += 1;
                }
            }
        }
        counts
    }

    /// The rating items of the filter menu, in order, with what each sets.
    pub fn rating_choices() -> Vec<(RatingFilter, String)> {
        RatingFilter::CHOICES
            .iter()
            .map(|&rating| {
                let title = match rating {
                    RatingFilter::Any => "Any Rating".to_string(),
                    RatingFilter::AtLeast(5) => "★★★★★".to_string(),
                    RatingFilter::AtLeast(stars) => format!("≥ {}", "★".repeat(usize::from(stars))),
                    RatingFilter::Unrated => "Unrated Only".to_string(),
                };
                (rating, title)
            })
            .collect()
    }

    /// As macOS keeps it in its settings (`LibraryFilter`'s Codable form).
    pub fn to_json(&self) -> Json {
        let rating = match self.rating {
            RatingFilter::Any => Json::from_pairs([("any", Json::object())]),
            RatingFilter::AtLeast(n) => Json::from_pairs([(
                "atLeast",
                Json::from_pairs([("_0", Json::from(i64::from(n)))]),
            )]),
            RatingFilter::Unrated => Json::from_pairs([("unrated", Json::object())]),
        };
        let edits = match self.edits {
            EditsFilter::Any => "any",
            EditsFilter::Edited => "edited",
            EditsFilter::Unedited => "unedited",
        };
        Json::from_pairs([
            ("rating", rating),
            (
                "flags",
                Json::Array(self.flags.iter().map(|f| Json::string(f.key())).collect()),
            ),
            ("edits", Json::string(edits)),
        ])
    }

    /// Reads `to_json`'s form, and filters saved before Unedited, which had
    /// only `editedOnly`. Anything unreadable is no filter.
    pub fn from_json(json: &Json) -> Filter {
        let mut filter = Filter::default();
        let rating = json.get("rating");
        if rating
            .as_object()
            .is_some_and(|o| o.contains_key("unrated"))
        {
            filter.rating = RatingFilter::Unrated;
        } else if let Some(n) = rating
            .at("atLeast._0")
            .as_integer()
            .filter(|n| (1..=5).contains(n))
        {
            filter.rating = RatingFilter::AtLeast(u8::try_from(n).unwrap_or(1));
        }
        for flag in json.get("flags").as_array().into_iter().flatten() {
            if let Some((f, _)) = FlagFilter::CHOICES
                .iter()
                .find(|(f, _)| Some(f.key()) == flag.as_str())
            {
                filter.flags.insert(*f);
            }
        }
        let edits = json.get("edits").as_str();
        filter.edits = if edits == Some("unedited") {
            EditsFilter::Unedited
        } else if edits == Some("edited")
            || (edits.is_none() && json.get("editedOnly") == &Json::Bool(true))
        {
            EditsFilter::Edited
        } else {
            EditsFilter::Any
        };
        filter
    }
}

/// "1 photograph", "12 photographs".
pub fn photographs(count: usize) -> String {
    if count == 1 {
        "1 photograph".into()
    } else {
        format!("{count} photographs")
    }
}

/// The grid foot's count: "12 photographs · 1 selected", or "4 of 12
/// photographs" while filtered.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "single flag selects filtered wording"
)]
pub fn count_words(shown: usize, total: usize, selected: usize, filtered: bool) -> String {
    if filtered {
        return format!("{shown} of {}", photographs(total));
    }
    if selected > 0 {
        format!("{} · {selected} selected", photographs(total))
    } else {
        photographs(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_rules() {
        let unrated = Summary::default();
        let three = Summary {
            rating: 3,
            ..Summary::default()
        };
        let five_pick = Summary {
            rating: 5,
            flag: Some(Flag::Pick),
            ..Summary::default()
        };
        let reject = Summary {
            rating: 4,
            flag: Some(Flag::Reject),
            ..Summary::default()
        };
        let edited = Summary {
            edited: true,
            ..Summary::default()
        };
        let all = [&unrated, &three, &five_pick, &reject, &edited];
        let mut filter = Filter::default();
        assert!(!filter.active());
        assert!(
            all.iter().all(|s| filter.includes(s)),
            "everything shows by default, rejects too"
        );
        filter.rating = RatingFilter::AtLeast(3);
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [false, true, true, true, false]
        );
        filter.rating = RatingFilter::AtLeast(5);
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [false, false, true, false, false]
        );
        filter.rating = RatingFilter::Unrated;
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [true, false, false, false, true]
        );
        let filter = Filter {
            flags: BTreeSet::from([FlagFilter::Pick, FlagFilter::Unflagged]),
            ..Filter::default()
        };
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [true, true, true, false, true]
        );
        let filter = Filter {
            edits: EditsFilter::Edited,
            ..Filter::default()
        };
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [false, false, false, false, true]
        );
        let filter = Filter {
            edits: EditsFilter::Unedited,
            ..Filter::default()
        };
        assert_eq!(
            all.map(|s| filter.includes(s)),
            [true, true, true, true, false]
        );
    }

    #[test]
    fn counts_each_choice_under_the_others() {
        let summaries = [
            Summary::default(),
            Summary {
                rating: 3,
                flag: Some(Flag::Pick),
                edited: true,
                ..Summary::default()
            },
            Summary {
                rating: 5,
                flag: Some(Flag::Reject),
                ..Summary::default()
            },
        ];
        let filter = Filter {
            flags: BTreeSet::from([FlagFilter::Pick]),
            ..Filter::default()
        };
        let counts = filter.counts(summaries.into_iter());
        assert_eq!(counts.flags, [1, 1, 1], "each flag's own count");
        assert_eq!(counts.ratings[0], 1, "any rating, picks only");
        assert_eq!(counts.ratings[3], 1, "3 or more, picks only");
        assert_eq!(counts.ratings[6], 0, "unrated, picks only");
        assert_eq!((counts.edited, counts.unedited), (1, 0));
    }

    #[test]
    fn counts_match_what_each_choice_would_show() {
        let summaries = [
            Summary::default(),
            Summary {
                rating: 1,
                ..Summary::default()
            },
            Summary {
                rating: 3,
                flag: Some(Flag::Pick),
                edited: true,
                ..Summary::default()
            },
            Summary {
                rating: 5,
                flag: Some(Flag::Reject),
                edited: true,
                ..Summary::default()
            },
            Summary {
                rating: 2,
                flag: None,
                ..Summary::default()
            },
        ];
        let filters = [
            Filter::default(),
            Filter {
                flags: BTreeSet::from([FlagFilter::Pick]),
                ..Filter::default()
            },
            Filter {
                rating: RatingFilter::AtLeast(2),
                ..Filter::default()
            },
            Filter {
                rating: RatingFilter::Unrated,
                flags: BTreeSet::from([FlagFilter::Unflagged, FlagFilter::Reject]),
                edits: EditsFilter::Edited,
            },
            Filter {
                edits: EditsFilter::Unedited,
                ..Filter::default()
            },
            Filter {
                rating: RatingFilter::AtLeast(1),
                flags: BTreeSet::from([FlagFilter::Pick, FlagFilter::Reject]),
                ..Filter::default()
            },
        ];
        let shown = |filter: &Filter| {
            summaries
                .iter()
                .filter(|summary| filter.includes(summary))
                .count()
        };
        for filter in &filters {
            let counts = filter.counts(summaries.iter().cloned());
            for (index, (rating, _)) in Filter::rating_choices().iter().enumerate() {
                let choice = Filter {
                    rating: *rating,
                    ..filter.clone()
                };
                assert_eq!(
                    counts.ratings[index],
                    shown(&choice),
                    "{filter:?} rating {rating:?}"
                );
            }
            for (index, (flag, _)) in FlagFilter::CHOICES.iter().enumerate() {
                let choice = Filter {
                    flags: BTreeSet::from([*flag]),
                    ..filter.clone()
                };
                assert_eq!(
                    counts.flags[index],
                    shown(&choice),
                    "{filter:?} flag {flag:?}"
                );
            }
            assert_eq!(
                counts.edited,
                shown(&Filter {
                    edits: EditsFilter::Edited,
                    ..filter.clone()
                }),
                "{filter:?} edited"
            );
            assert_eq!(
                counts.unedited,
                shown(&Filter {
                    edits: EditsFilter::Unedited,
                    ..filter.clone()
                }),
                "{filter:?} unedited"
            );
        }
    }

    #[test]
    fn a_second_flag_widens_the_sheet() {
        let summaries = [
            Summary {
                flag: Some(Flag::Pick),
                ..Summary::default()
            },
            Summary {
                flag: Some(Flag::Reject),
                ..Summary::default()
            },
        ];
        let mut filter = Filter::default();
        filter.toggle_flag(FlagFilter::Pick);
        assert_eq!(
            summaries
                .iter()
                .filter(|summary| filter.includes(summary))
                .count(),
            1
        );
        filter.toggle_flag(FlagFilter::Reject);
        assert_eq!(
            summaries
                .iter()
                .filter(|summary| filter.includes(summary))
                .count(),
            2,
            "flags combine"
        );
    }

    #[test]
    fn words_as_the_sheet_says_them() {
        let filter = Filter {
            rating: RatingFilter::AtLeast(3),
            flags: BTreeSet::from([FlagFilter::Reject, FlagFilter::Pick]),
            edits: EditsFilter::Edited,
        };
        let words: Vec<(String, String)> = filter
            .words()
            .into_iter()
            .map(|w| (w.lead, w.word))
            .collect();
        assert_eq!(
            words,
            vec![
                ("rated ".into(), "★★★ or more".into()),
                (String::new(), "picks or rejected".into()),
                (String::new(), "edited".into())
            ]
        );
        assert_eq!(
            Filter {
                rating: RatingFilter::AtLeast(5),
                ..Filter::default()
            }
            .words()[0]
                .word,
            "★★★★★"
        );
        assert_eq!(count_words(4, 12, 0, true), "4 of 12 photographs");
        assert_eq!(count_words(12, 12, 1, false), "12 photographs · 1 selected");
        assert_eq!(count_words(1, 1, 0, false), "1 photograph");
        let titles: Vec<String> = Filter::rating_choices()
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert_eq!(
            titles,
            [
                "Any Rating",
                "≥ ★",
                "≥ ★★",
                "≥ ★★★",
                "≥ ★★★★",
                "★★★★★",
                "Unrated Only"
            ]
        );
    }

    #[test]
    fn the_filter_is_remembered_in_the_macs_form() {
        let filter = Filter {
            rating: RatingFilter::AtLeast(2),
            flags: BTreeSet::from([FlagFilter::Reject]),
            edits: EditsFilter::Unedited,
        };
        assert_eq!(
            filter.to_json().to_compact_sorted(),
            r#"{"edits":"unedited","flags":["reject"],"rating":{"atLeast":{"_0":2}}}"#
        );
        assert_eq!(Filter::from_json(&filter.to_json()), filter);
        let old =
            Json::parse(br#"{"rating":{"any":{}},"flags":["pick"],"editedOnly":true}"#).unwrap();
        assert_eq!(
            Filter::from_json(&old),
            Filter {
                flags: BTreeSet::from([FlagFilter::Pick]),
                edits: EditsFilter::Edited,
                ..Filter::default()
            }
        );
        let mut toggled = Filter::default();
        toggled.toggle_edits(EditsFilter::Edited);
        toggled.toggle_edits(EditsFilter::Edited);
        toggled.toggle_flag(FlagFilter::Pick);
        toggled.toggle_flag(FlagFilter::Pick);
        assert!(!toggled.active());
    }
}
