//! The Library workspace: albums from the catalog, the rail's sets, Review and
//! folders with their counts, the search and its chips, a justified mosaic or a
//! grid, the inspector, the selection bar, and the full-stage Review page.
//!
//! The repository rules describe one root folder read as a tree. This module
//! ships albums instead; replacing them is a separate, undecided change.
//!
//! Marks live in each photograph's `.negs` sidecar, and
//! the sheet only ever shows the embedded previews, never developing a RAW to
//! browse. The tree, the sets, the search and the marks are
//! `negs_library::browse`'s; this file is presentation, hit testing and input
//! translation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, ContentMask, Context, FontWeight, Hsla, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, ScrollDelta, ScrollEvent, SharedString,
    Styled, Window, canvas, div, point, prelude::*, px, relative, size,
    quad, Corners, Edges,
    fill,
};

use negs_app::library_layout::{CAPTION, LibraryLayout, TILE_DEFAULT};
use negs_app::library_stats::{self, Bucket, Gear, Metric, Range, Stats};
use negs_app::model::{LibraryKey, Workspace};
use negs_app::sheet_rules::ThumbSize;
use negs_library::browse::{Camera, Chip, Days, Scope, Set, Sort, modified_text};
use negs_library::cull::{self, Analysis, Filter as CullFilter, Settings};
use negs_library::stats::StatFilter;
use negs_library::{Flag, Item};

use crate::NegsApp;
use crate::alert::{Alert, Button};
use crate::library_menu::{Command, Entry, Kind, MenuState};
use crate::settings_window::byte_count;
use crate::theme_gpui::{GpuiTheme, one_line};
use crate::thumbs::{Thumb, Want};
use crate::tile_cache::cover_bounds;
use crate::titlebar::TITLEBAR_HEIGHT;
use crate::widgets::text_input::{
    InlineTextState, TextInputOutcome, TextInputStyle, render_text_input,
};

/// The catalog rail's width (`LibraryWorkspaceView`'s `220`).
pub const SIDEBAR_WIDTH: f32 = 220.0;

/// The inspector rail's width (the Mac's `300`).
pub const INSPECTOR_WIDTH: f32 = 300.0;

/// The toolbar over the sheet, the chip row under it, and the one-line
/// banners an import or a failed scan shows.
const TOOLBAR: f32 = 46.0;
const CHIPS: f32 = 34.0;
const BANNER: f32 = 26.0;
/// Cull Settings, open under the toolbar.
const CULL_SETTINGS: f32 = 190.0;
/// Pick Top per Scene, open under the toolbar.
const CULL_TOP: f32 = 96.0;
/// The bar naming the selection, above the foot.
const SELECTION: f32 = 34.0;
/// One rail row, and the rail's head and foot.
const ROW: f32 = 24.0;
const RAIL_HEAD: f32 = 78.0;
const RAIL_FOOT: f32 = 36.0;
/// Review: its header, and the filmstrip under the stage.
const REVIEW_HEADER: f32 = 46.0;
const REVIEW_STRIP: f32 = 64.0;
/// How much narrower than this the Review stage keeps its details rail off
/// (`LibraryReviewPage`'s `compact`).
const REVIEW_NARROW: f32 = 820.0;

/// The three-pane gallery, the full-stage Review, or the Statistics page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Photos,
    Review,
    Compare,
    Statistics,
}

/// The Library's own view state: the search field, the sheet's size and
/// place, the page, and an inline New Folder name. The photographs, sets and
/// marks are the model's.
pub struct LibraryState {
    pub search: InlineTextState,
    pub new_folder: Option<InlineTextState>,
    /// The inline field makes an album, not a folder.
    pub new_album: bool,
    pub page: Page,
    /// The justified mosaic, or the uniform grid.
    pub mosaic: bool,
    pub tile: f64,
    pub scroll: f64,
    pub sidebar_scroll: f64,
    /// The sheet's height and the tree's, as last laid out.
    pub viewport: f64,
    pub sidebar_viewport: f64,
    pub layout: LibraryLayout,
    /// What the last import or folder creation said, over the sheet.
    pub report: Option<String>,
    /// Inspector rail width.
    pub inspector: bool,
    /// The chip row under the toolbar, open from the filter control.
    pub showing_filters: bool,
    /// The Review page's details rail.
    pub details: bool,
    /// The Review filmstrip's first frame.
    pub review_from: usize,
    /// Cull Settings, open over the page with the values being edited.
    pub cull_settings: Option<Settings>,
    /// Cull Settings slider being dragged: field index, track left and width.
    pub cull_slider_drag: Option<CullSliderDrag>,
    /// Track bounds per cull slider (0..3 Cull Settings, 4 Pick Top), recorded at prepaint.
    pub cull_slider_bounds: [std::rc::Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>; 5],
    /// Pick Top per Scene bar open.
    pub cull_top_open: bool,
    /// Pick Top bar: count per scene when true, percent when false.
    pub cull_top_count_mode: bool,
    /// Pick Top bar value: percent (1..=100) or count (1..=20).
    pub cull_top_value: f64,
    /// Statistics: the range it counts, and the cards showing every row.
    pub stats_range: Range,
    pub stats_all_cameras: bool,
    pub stats_all_lenses: bool,
    pub stats_all_folders: bool,
    pub stats_all_months: bool,
    /// The sidebar facets showing every value rather than the first five.
    pub facets_all_cameras: bool,
    pub facets_all_lenses: bool,
    pub facets_all_years: bool,
    /// The sidebar's Gear & Date disclosure.
    pub gear_open: bool,
}

impl LibraryState {
    pub fn new(cx: &mut Context<NegsApp>) -> LibraryState {
        LibraryState {
            search: InlineTextState::new(cx.focus_handle(), ""),
            new_folder: None,
            new_album: false,
            page: Page::Photos,
            mosaic: true,
            tile: TILE_DEFAULT,
            scroll: 0.0,
            sidebar_scroll: 0.0,
            viewport: 0.0,
            sidebar_viewport: 0.0,
            layout: LibraryLayout::default(),
            report: None,
            inspector: true,
            showing_filters: false,
            details: true,
            review_from: 0,
            cull_settings: None,
            cull_slider_drag: None,
            cull_slider_bounds: std::array::from_fn(|_| std::rc::Rc::new(std::cell::RefCell::new(None))),
            cull_top_open: false,
            cull_top_count_mode: false,
            cull_top_value: 25.0,
            stats_range: Range::All,
            stats_all_cameras: false,
            stats_all_lenses: false,
            stats_all_folders: false,
            stats_all_months: false,
            facets_all_cameras: false,
            facets_all_lenses: false,
            facets_all_years: false,
            gear_open: false,
        }
    }
}

/// One photograph as the sheet needs it, apart from the model so the paints
/// borrow nothing of it.
struct Card {
    path: PathBuf,
    name: String,
    folder: String,
    rating: u8,
    flag: Option<Flag>,
    missing: bool,
    problem_text: Option<String>,
    modified: Option<std::time::SystemTime>,
    size: Option<u64>,
    /// Stored cull results, when frame has been analyzed.
    analysis: Option<Analysis>,
}

impl Card {
    fn item(&self) -> Item {
        Item::photo(&self.path)
    }
}

/// Duplicate and scene group sizes across the shown cards.
fn stack_counts(cards: &[Card]) -> (HashMap<String, usize>, HashMap<String, usize>) {
    let mut duplicates = HashMap::new();
    let mut scenes = HashMap::new();
    for card in cards {
        if let Some(analysis) = &card.analysis {
            if let Some(group) = &analysis.duplicate_group_id {
                *duplicates.entry(group.clone()).or_insert(0) += 1;
            }
            if let Some(group) = &analysis.scene_group_id {
                *scenes.entry(group.clone()).or_insert(0) += 1;
            }
        }
    }
    (duplicates, scenes)
}

fn cards(app: &NegsApp) -> Vec<Card> {
    app.model
        .browse
        .shown()
        .into_iter()
        .map(|photo| Card {
            path: photo.file.path.clone(),
            name: photo.file.name.clone(),
            folder: photo.folder.clone(),
            rating: photo.rating,
            flag: photo.flag,
            missing: photo.missing,
            problem_text: photo.problem.clone(),
            modified: photo.file.modified,
            size: photo.file.size,
            analysis: app.model.browse.analysis(&photo.file.path).cloned(),
        })
        .collect()
}

pub fn render(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) -> AnyElement {
    let theme = app.theme.clone();
    let pass = if app.pass.on {
        crate::pass_bar::PASS_HEIGHT
    } else {
        0.0
    };
    let height = (f32::from(window.viewport_size().height) - TITLEBAR_HEIGHT - pass).max(120.0);
    let width = f32::from(window.viewport_size().width);
    if app.library.page == Page::Review {
        return review(app, &theme, width, height, window, cx);
    }
    if app.library.page == Page::Compare {
        return compare_pair(app, &theme, width, height, cx);
    }
    if app.library.page == Page::Statistics {
        return statistics(app, &theme, width, height, cx);
    }

    let cards = cards(app);
    let show_sidebar = width >= 680.0;
    let show_inspector = app.library.inspector && width >= 1100.0;
    let rail = if show_inspector {
        INSPECTOR_WIDTH + 1.0
    } else {
        0.0
    };
    let sidebar_w = if show_sidebar { SIDEBAR_WIDTH } else { 0.0 };
    let sheet_w = (width - sidebar_w - 1.0 - rail - 1.0).max(240.0) as f64;
    let chips = app.model.browse.chips();
    let selected = app.model.browse.selection().selected().len();
    // The Mac shows its chip row only while the filter control is open, or
    // while a filter is on so it can be read and cleared. A set and a search
    // are not filters: the rail and the field already show them.
    let filtering = app.library.showing_filters
        || !app.model.browse.review_filters().is_empty()
        || chips.iter().any(Chip::is_filter);
    let chips_h = if filtering { CHIPS } else { 0.0 };
    let selection_h = if selected > 0 { SELECTION } else { 0.0 };
    let folder_h = if app.library.new_folder.is_some() {
        SELECTION
    } else {
        0.0
    };
    let settings_h = if app.library.cull_settings.is_some() {
        CULL_SETTINGS
    } else {
        0.0
    };
    let report_h = if app.library.report.is_some() {
        BANNER
    } else {
        0.0
    };
    let failure_h = if app.model.browse.failure().is_some() {
        BANNER
    } else {
        0.0
    };
    let sheet_h =
        (height - TOOLBAR - folder_h - report_h - failure_h - chips_h - selection_h - settings_h)
            .max(80.0) as f64;

    // The sheet's cells, and the previews of the ones in view.
    let wants: Vec<Want> = cards
        .iter()
        .map(|card| Want {
            item: card.item(),
            key: None,
            loose: None,
        })
        .collect();
    let ratios: Vec<f64> = wants
        .iter()
        .map(|want| app.thumbs.ratio(want).unwrap_or(1.5))
        .collect();
    let layout = if app.library.mosaic {
        LibraryLayout::mosaic(&ratios, sheet_w)
    } else {
        LibraryLayout::grid(cards.len(), sheet_w, app.library.tile)
    };
    let max_scroll = (layout.height - sheet_h).max(0.0);
    app.library.scroll = app.library.scroll.clamp(0.0, max_scroll);
    let asked: Vec<Want> = wants
        .get(layout.range(app.library.scroll, app.library.scroll + sheet_h))
        .unwrap_or(&[])
        .to_vec();
    if !asked.is_empty() {
        app.thumbs.read_headers(&asked, asked.len() / 2);
        let borrows: Vec<&Want> = asked.iter().collect();
        app.thumbs.read(&borrows, ThumbSize::Medium);
    }
    // The inspector's preview.
    let preview_want = if show_inspector {
        app.model.browse.selection().current().map(|item| Want {
            item: item.clone(),
            key: None,
            loose: None,
        })
    } else {
        None
    };
    if let Some(want) = &preview_want {
        let borrows = [want];
        app.thumbs.read(&borrows, ThumbSize::Large);
    }
    let preview = preview_want
        .as_ref()
        .and_then(|want| app.thumbs.shown(want, ThumbSize::Large));
    app.library.viewport = sheet_h;
    app.library.sidebar_viewport = (height - RAIL_HEAD - RAIL_FOOT).max(60.0) as f64;
    app.library.layout = layout.clone();

    let sidebar_el = if show_sidebar {
        sidebar(app, &theme, cx)
    } else {
        div().into_any_element()
    };
    let centre_el = centre(
        app, &theme, &cards, &chips, &layout, sheet_w, sheet_h, filtering, selected, window, cx,
    );
    let inspector_el = if show_inspector {
        inspector(app, &theme, preview, height, cx)
    } else {
        div().into_any_element()
    };

    let width_el = div()
        .id("library-workspace")
        .flex_1()
        .w_full()
        .h(px(height))
        .min_h_0()
        .flex()
        .flex_row()
        .bg(theme.canvas)
        .child(sidebar_el)
        .child(div().w(px(1.0)).h_full().flex_shrink_0().bg(theme.line))
        .child(centre_el)
        .children(
            show_inspector.then(|| div().w(px(1.0)).h_full().flex_shrink_0().bg(theme.line)),
        )
        .child(inspector_el);
    width_el.into_any_element()
}

// MARK: The rail

fn sidebar(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let ui = theme.ui_font(FontWeight::NORMAL);
    let note_font = ui.clone();
    let note_size = 9.5;
    let browse = &app.model.browse;
    let facets = browse.facets();
    let (cameras, lenses, years) = (&facets.cameras, &facets.lenses, &facets.years);
    let active_camera = browse.camera_filter();
    let active_lens = browse.lens_filter();
    let active_days = browse.date_filter();
    let dated_only = browse.dated() && active_days.is_none();
    let active_facets = usize::from(active_camera.is_some())
        + usize::from(active_lens.is_some())
        + usize::from(active_days.is_some())
        + usize::from(dated_only);
    let camera_listed: Vec<_> = cameras
        .iter()
        .filter(|facet| match active_camera {
            Some(Camera::Named(name)) => facet.unknown || facet.name.as_str() != name.as_str(),
            Some(Camera::Unknown) => !facet.unknown,
            None => true,
        })
        .collect();
    let lens_listed: Vec<_> = lenses
        .iter()
        .filter(|facet| active_lens != Some(facet.name.as_str()))
        .collect();
    let year_listed: Vec<_> = years
        .iter()
        .filter(|facet| active_days != Some(&facet.days))
        .collect();
    let camera_shown = if app.library.facets_all_cameras {
        camera_listed.len()
    } else {
        camera_listed.len().min(5)
    };
    let lens_shown = if app.library.facets_all_lenses {
        lens_listed.len()
    } else {
        lens_listed.len().min(5)
    };
    let year_shown = if app.library.facets_all_years {
        year_listed.len()
    } else {
        year_listed.len().min(5)
    };
    let gear_open = app.library.gear_open;
    // One disclosure head, then pinned active rows and the open lists.
    let closed_rows = 1 + active_facets;
    let mut open_rows = closed_rows;
    if cameras.is_empty() && lenses.is_empty() {
        open_rows += 1;
    } else {
        for (len, shown) in [
            (camera_listed.len(), camera_shown),
            (lens_listed.len(), lens_shown),
        ] {
            if len > 0 {
                open_rows += 1 + shown + usize::from(len > 5);
            }
        }
    }
    if !year_listed.is_empty() {
        open_rows += 1 + year_shown + usize::from(year_listed.len() > 5);
    } else if years.is_empty() && active_days.is_none() && !dated_only {
        open_rows += 2; // Years subhead and note.
    }
    let facet_rows = if gear_open { open_rows } else { closed_rows };
    let root_name = match browse.catalog().albums.len() {
        0 => "No album".to_string(),
        1 => browse.catalog().albums[0].name.clone(),
        count => format!("{count} albums"),
    };

    let mut rows = div().w_full().flex().flex_col().gap(px(2.0));
    for set in Set::ALL {
        let count = browse.count(set);
        // Five Stars lives in the filter menu, not the rail; Missing only
        // shows once something is.
        if set == Set::FiveStars || (set == Set::Missing && count == 0) {
            continue;
        }
        rows = rows.child(set_row(
            theme,
            set,
            count,
            browse.set() == set && browse.folder_filter().is_none(),
            cx,
        ));
        if set == Set::All {
            rows = rows.child(review_row(
                theme,
                browse.visible_count(),
                app.library.page == Page::Review,
                cx,
            ));
        }
    }

    let albums_head = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(section_head(theme, "ALBUMS"))
        .child(word_button(
            theme,
            "library-new-album-heading",
            "New Album…",
            false,
            cx,
            |this, _window, cx| this.begin_new_album(cx),
        ));
    let mut folders = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .pt(px(15.0))
        .child(albums_head);
    if browse.folders().is_empty() {
        folders = folders.child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child(if browse.has_catalog() {
                    "No folders yet"
                } else {
                    "Make an album to begin."
                }),
        );
    } else {
        for folder in browse.folders() {
            let path = folder.path.clone();
            let selected = browse.folder_filter() == Some(folder.path.as_str());
            let row_font = theme.ui_font(FontWeight::NORMAL);
            let count_font = row_font.clone();
            let (row_size, count_size) = (12.0, 9.0);
            folders = folders.child(
                div()
                    .id(SharedString::from(format!(
                        "library-folder-{}",
                        folder.path
                    )))
                    .h(px(ROW))
                    .w_full()
                    .rounded(px(4.0))
                    .pl(px(7.0 + folder.depth as f32 * 9.0))
                    .pr(px(7.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .cursor_pointer()
                    .when(selected, |el| el.bg(theme.subtle_active))
                    .child(one_line(
                        div()
                            .font(row_font)
                            .text_size(px(row_size))
                            .text_color(if selected { theme.paper } else { theme.label })
                            .child(folder.name.clone()),
                    ))
                    .child(
                        div()
                            .font(count_font)
                            .text_size(px(count_size))
                            .text_color(theme.dim)
                            .child(folder.count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        let next = if this.model.browse.folder_filter() == Some(path.as_str()) {
                            None
                        } else {
                            Some(path.clone())
                        };
                        this.library.page = Page::Photos;
                        this.model.library_folder(next);
                        this.after_model_update(cx);
                        cx.notify();
                    })),
            );
        }
    }

    // Gear and capture years under one disclosure. Closed, keeps active filters
    // visible.
    let mut facets_panel = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .pt(px(15.0))
        .child(
            div()
                .id("library-gear-date")
                .h(px(ROW))
                .w_full()
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .hover(|el| el.bg(theme.subtle_hover))
                .child(div().flex_1().child(section_head(theme, "GEAR & DATE")))
                .children((active_facets > 0).then(|| {
                    div()
                        .font(note_font.clone())
                        .text_size(px(8.5))
                        .text_color(theme.accent)
                        .child(active_facets.to_string())
                }))
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(9.0))
                        .text_color(theme.dim)
                        .child(if gear_open { "▾" } else { "▸" }),
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.library.gear_open = !this.library.gear_open;
                    let rows = if this.library.gear_open {
                        open_rows
                    } else {
                        closed_rows
                    };
                    let content = (this.model.browse.folders().len() + rows + 6) as f64
                        * (ROW + 1.0) as f64
                        + 60.0;
                    let max = (content - this.library.sidebar_viewport).max(0.0);
                    this.library.sidebar_scroll = this.library.sidebar_scroll.clamp(0.0, max);
                    cx.notify();
                })),
        );

    // Active filters stay visible with the disclosure closed or open.
    if let Some(camera) = active_camera {
        let (label, count) = match camera {
            Camera::Named(name) => {
                let count = cameras
                    .iter()
                    .find(|facet| facet.name.as_str() == name.as_str())
                    .map_or_else(|| browse.visible_count(), |facet| facet.count);
                (name.clone(), count)
            }
            Camera::Unknown => {
                let count = cameras
                    .iter()
                    .find(|facet| facet.unknown)
                    .map_or_else(|| browse.visible_count(), |facet| facet.count);
                ("Unknown camera".to_string(), count)
            }
        };
        facets_panel = facets_panel.child(facet_row(
            theme,
            "library-active-camera".to_string(),
            &label,
            count,
            true,
            cx,
            |this| this.model.browse_mut().set_camera_filter(None),
        ));
    }
    if let Some(lens) = active_lens {
        let count = lenses
            .iter()
            .find(|facet| facet.name.as_str() == lens)
            .map_or_else(|| browse.visible_count(), |facet| facet.count);
        facets_panel = facets_panel.child(facet_row(
            theme,
            "library-active-lens".to_string(),
            lens,
            count,
            true,
            cx,
            |this| this.model.browse_mut().set_lens_filter(None),
        ));
    }
    if let Some(days) = active_days {
        let count = years
            .iter()
            .find(|facet| &facet.days == days)
            .map_or_else(|| browse.visible_count(), |facet| facet.count);
        facets_panel = facets_panel.child(facet_row(
            theme,
            "library-active-year".to_string(),
            &days.title,
            count,
            true,
            cx,
            |this| this.model.browse_mut().clear_date_scope(),
        ));
    }
    if dated_only {
        facets_panel = facets_panel.child(facet_row(
            theme,
            "library-active-dated".to_string(),
            Chip::DATED_TITLE,
            browse.visible_count(),
            true,
            cx,
            |this| this.model.browse_mut().clear_chip(&Chip::Dated),
        ));
    }

    if gear_open {
        if cameras.is_empty() && lenses.is_empty() {
            facets_panel = facets_panel.child(empty_note(
                theme,
                "Analyze frames to read camera and lens names.",
            ));
        } else {
            if !camera_listed.is_empty() {
                facets_panel = facets_panel.child(facet_subhead(theme, "Cameras"));
                for facet in &camera_listed[..camera_shown] {
                    let value = if facet.unknown {
                        Camera::Unknown
                    } else {
                        Camera::Named(facet.name.clone())
                    };
                    facets_panel = facets_panel.child(facet_row(
                        theme,
                        format!("library-camera-{}", facet.name),
                        &facet.name,
                        facet.count,
                        false,
                        cx,
                        move |this| {
                            let next = if this.model.browse.camera_filter() == Some(&value) {
                                None
                            } else {
                                Some(value.clone())
                            };
                            this.model.browse_mut().set_camera_filter(next);
                        },
                    ));
                }
                if camera_listed.len() > 5 {
                    let expanded = app.library.facets_all_cameras;
                    facets_panel = facets_panel.child(more_button(
                        theme,
                        "library-cameras-more",
                        expanded,
                        camera_listed.len(),
                        cx,
                        |this| {
                            this.library.facets_all_cameras = !this.library.facets_all_cameras;
                        },
                    ));
                }
            }
            if !lens_listed.is_empty() {
                facets_panel = facets_panel.child(facet_subhead(theme, "Lenses"));
                for facet in &lens_listed[..lens_shown] {
                    let value = facet.name.clone();
                    facets_panel = facets_panel.child(facet_row(
                        theme,
                        format!("library-lens-{}", facet.name),
                        &facet.name,
                        facet.count,
                        false,
                        cx,
                        move |this| {
                            let next = if this.model.browse.lens_filter() == Some(value.as_str()) {
                                None
                            } else {
                                Some(value.clone())
                            };
                            this.model.browse_mut().set_lens_filter(next);
                        },
                    ));
                }
                if lens_listed.len() > 5 {
                    let expanded = app.library.facets_all_lenses;
                    facets_panel = facets_panel.child(more_button(
                        theme,
                        "library-lenses-more",
                        expanded,
                        lens_listed.len(),
                        cx,
                        |this| {
                            this.library.facets_all_lenses = !this.library.facets_all_lenses;
                        },
                    ));
                }
            }
        }

        if !year_listed.is_empty() {
            facets_panel = facets_panel.child(facet_subhead(theme, "Years"));
            for facet in &year_listed[..year_shown] {
                let days = facet.days.clone();
                facets_panel = facets_panel.child(facet_row(
                    theme,
                    format!("library-year-{}", facet.year),
                    &facet.year.to_string(),
                    facet.count,
                    false,
                    cx,
                    move |this| {
                        let next = if this.model.browse.date_filter() == Some(&days) {
                            None
                        } else {
                            Some(days.clone())
                        };
                        this.model.browse_mut().set_date_filter(next);
                    },
                ));
            }
            if year_listed.len() > 5 {
                let expanded = app.library.facets_all_years;
                facets_panel = facets_panel.child(more_button(
                    theme,
                    "library-years-more",
                    expanded,
                    year_listed.len(),
                    cx,
                    |this| {
                        this.library.facets_all_years = !this.library.facets_all_years;
                    },
                ));
            }
        } else if years.is_empty() && active_days.is_none() && !dated_only {
            facets_panel = facets_panel.child(facet_subhead(theme, "Years"));
            facets_panel = facets_panel.child(empty_note(
                theme,
                "No capture dates yet. Analyze frames to fill them.",
            ));
        }
    }

    // Insights: the Statistics page, once there is a folder to count.
    let insights_font = theme.ui_font(FontWeight::NORMAL);
    let insights_selected = app.library.page == Page::Statistics;
    let insights = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .pt(px(15.0))
        .child(section_head(theme, "INSIGHTS"))
        .child(
            div()
                .id("library-set-statistics")
                .h(px(ROW))
                .w_full()
                .rounded(px(5.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .when(insights_selected, |el| el.bg(theme.subtle_active))
                .when(!browse.has_catalog(), |el| el.opacity(0.4))
                .child(
                    div()
                        .font(insights_font)
                        .text_size(px(12.0))
                        .text_color(if insights_selected {
                            theme.paper
                        } else {
                            theme.label
                        })
                        .child("Statistics"),
                )
                .on_click(cx.listener(|this, _, _window, cx| {
                    if !this.model.browse.has_catalog() {
                        return;
                    }
                    this.library.page = Page::Statistics;
                    cx.notify();
                })),
        );

    let tree = div()
        .id("library-tree")
        .relative()
        .flex_1()
        .w_full()
        .min_h_0()
        .overflow_hidden()
        .on_scroll(cx.listener(move |this, event: &ScrollEvent, _window, cx| {
            let (dy, notch) = match event.delta {
                ScrollDelta::Pixels(p) => (f32::from(p.y) as f64, false),
                ScrollDelta::Lines(l) => (l.y as f64, true),
            };
            let step = if notch { dy * 40.0 } else { dy };
            let content = (this.model.browse.folders().len() + facet_rows + 6) as f64
                * (ROW + 1.0) as f64
                + 60.0;
            let max = (content - this.library.sidebar_viewport).max(0.0);
            this.library.sidebar_scroll = (this.library.sidebar_scroll - step).clamp(0.0, max);
            cx.notify();
        }))
        .child(
            div()
                .absolute()
                .left(px(0.0))
                .top(px(-(app.library.sidebar_scroll as f32)))
                .w_full()
                .px(px(10.0))
                .flex()
                .flex_col()
                .child(rows)
                .child(folders)
                .child(facets_panel)
                .child(insights),
        );

    let analyzed = div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(
            div()
                .w(px(5.0))
                .h(px(5.0))
                .rounded(px(2.5))
                .bg(if app.model.cull.running {
                    theme.accent
                } else if browse.analyzed_count() > 0 {
                    theme.accent.opacity(0.55)
                } else {
                    theme.track
                }),
        )
        .child(
            div()
                .font(note_font.clone())
                .text_size(px(9.0))
                .text_color(theme.dim)
                .child(format!(
                    "{}/{} analyzed",
                    browse.analyzed_count(),
                    browse.photos().len()
                )),
        );
    let footer = div()
        .h(px(RAIL_FOOT))
        .flex_shrink_0()
        .px(px(14.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .border_t_1()
        .border_color(theme.line)
        .child(analyzed);

    div()
        .id("library-sidebar")
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .child(
            div()
                .flex_shrink_0()
                .px(px(14.0))
                .pt(px(18.0))
                .pb(px(14.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(5.0))
                                .h(px(5.0))
                                .rounded(px(2.5))
                                .bg(theme.accent),
                        )
                        .child(
                            div()
                                .font(theme.ui_font(FontWeight::BOLD))
                                .text_size(px(10.0))
                                .text_color(theme.accent)
                                .child("NEGS"),
                        ),
                )
                .child(
                    div()
                        .font(theme.ui_font(FontWeight::SEMIBOLD))
                        .text_size(px(13.0))
                        .text_color(theme.paper)
                        .child(one_line(div().child(root_name))),
                )
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(note_size))
                        .text_color(theme.dim)
                        .child(negs_library::filter::photographs(
                            app.model.browse.scanned(),
                        )),
                ),
        )
        .child(tree)
        .child(footer)
        .into_any_element()
}

fn set_row(
    theme: &GpuiTheme,
    set: Set,
    count: usize,
    selected: bool,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    let count_font = font.clone();
    let (size, count_size) = (12.0, 9.0);
    div()
        .id(SharedString::from(format!("library-set-{}", set.key())))
        .h(px(ROW))
        .w_full()
        .rounded(px(5.0))
        .px(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .when(selected, |el| el.bg(theme.subtle_active))
        .child(
            div()
                .font(font)
                .text_size(px(size))
                .text_color(if selected { theme.paper } else { theme.label })
                .child(set.title()),
        )
        .child(
            div()
                .font(count_font)
                .text_size(px(count_size))
                .text_color(theme.dim)
                .child(count.to_string()),
        )
        .on_click(cx.listener(move |this, _, _window, cx| {
            this.library.page = Page::Photos;
            this.model.library_set(set);
            this.after_model_update(cx);
            cx.notify();
        }))
        .into_any_element()
}

fn review_row(
    theme: &GpuiTheme,
    count: usize,
    selected: bool,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    let count_font = font.clone();
    let (size, count_size) = (12.0, 9.0);
    div()
        .id("library-set-review")
        .h(px(ROW))
        .w_full()
        .rounded(px(5.0))
        .px(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .when(selected, |el| el.bg(theme.subtle_active))
        .child(
            div()
                .font(font)
                .text_size(px(size))
                .text_color(if selected { theme.paper } else { theme.label })
                .child("Review"),
        )
        .child(
            div()
                .font(count_font)
                .text_size(px(count_size))
                .text_color(theme.dim)
                .child(count.to_string()),
        )
        .on_click(cx.listener(|this, _, window, cx| begin_review(this, window, cx)))
        .into_any_element()
}

fn word_button(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    active: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let (label, paper, active_bg) = (theme.label, theme.paper, theme.subtle_active);
    div()
        .id(id)
        .cursor_pointer()
        .px(px(4.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .font(font)
        .text_size(px(10.0))
        .text_color(if active { paper } else { label })
        .when(active, |el| el.bg(active_bg))
        .hover(move |style| style.text_color(paper))
        .child(word)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// One gear or year facet row: its value, count and whether it narrows the
/// sheet. A click toggles it and never leaves the Photos page.
fn facet_row(
    theme: &GpuiTheme,
    id: String,
    label: &str,
    count: usize,
    active: bool,
    cx: &mut Context<NegsApp>,
    toggle: impl Fn(&mut NegsApp) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    let count_font = font.clone();
    div()
        .id(SharedString::from(id))
        .h(px(ROW))
        .w_full()
        .rounded(px(4.0))
        .px(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .cursor_pointer()
        .when(active, |el| el.bg(theme.subtle_active))
        .hover(|el| el.bg(theme.subtle_hover))
        .child(one_line(
            div()
                .font(font)
                .text_size(px(12.0))
                .text_color(if active { theme.paper } else { theme.label })
                .child(label.to_string()),
        ))
        .child(
            div()
                .font(count_font)
                .text_size(px(9.0))
                .text_color(theme.dim)
                .child(count.to_string()),
        )
        .on_click(cx.listener(move |this, _, _window, cx| {
            toggle(this);
            this.library.page = Page::Photos;
            this.after_model_update(cx);
            cx.notify();
        }))
        .into_any_element()
}

fn facet_subhead(theme: &GpuiTheme, word: &'static str) -> AnyElement {
    div()
        .px(px(7.0))
        .pt(px(4.0))
        .pb(px(1.0))
        .text_size(px(8.0))
        .text_color(theme.dim.opacity(0.75))
        .child(word)
        .into_any_element()
}

/// A 28 pt toolbar control (`LibraryToolbar`'s card buttons).
fn toolbar_button(
    theme: &GpuiTheme,
    id: &'static str,
    glyph: &'static str,
    tip: &'static str,
    active: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let (dim, paper, accent) = (theme.dim, theme.paper, theme.accent);
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(theme.panel)
        .border_1()
        .border_color(if active {
            accent.opacity(0.5)
        } else {
            theme.line
        })
        .font(font)
        .text_size(px(12.0))
        .text_color(if active { accent } else { dim })
        .cursor_pointer()
        .hover(move |style| style.text_color(paper))
        .tooltip(crate::tooltip::tip(tip, theme))
        .child(glyph)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// A 20 pt quiet square control.
fn square_button(
    theme: &GpuiTheme,
    id: &'static str,
    glyph: &'static str,
    tip: &'static str,
    active: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let (dim, paper, active_bg) = (theme.dim, theme.paper, theme.subtle_active);
    div()
        .id(id)
        .w(px(20.0))
        .h(px(20.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .when(active, |el| el.bg(active_bg))
        .font(font)
        .text_size(px(12.0))
        .text_color(if active { paper } else { dim })
        .cursor_pointer()
        .hover(move |style| style.text_color(paper))
        .tooltip(crate::tooltip::tip(tip, theme))
        .child(glyph)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// A labeled 28 pt toolbar control.
fn toolbar_text(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    tip: &'static str,
    active: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let (label, paper, accent) = (theme.label, theme.paper, theme.accent);
    div()
        .id(id)
        .h(px(28.0))
        .px(px(9.0))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.0))
        .rounded(px(6.0))
        .bg(theme.panel)
        .border_1()
        .border_color(if active {
            accent.opacity(0.5)
        } else {
            theme.line
        })
        .font(font)
        .text_size(px(10.0))
        .text_color(if active { accent } else { label })
        .cursor_pointer()
        .hover(move |style| style.text_color(paper))
        .tooltip(crate::tooltip::tip(tip, theme))
        .child(word)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// A section head: the Mac's tracked 8.5 pt bold label (`Theme.text`).
fn section_head(theme: &GpuiTheme, word: &'static str) -> AnyElement {
    let head_font = theme.ui_font(FontWeight::BOLD);
    div()
        .h(px(18.0))
        .flex()
        .items_center()
        .font(head_font)
        .text_size(px(8.5))
        .text_color(theme.dim.opacity(0.8))
        .child(word)
        .into_any_element()
}

// MARK: The sheet

#[allow(clippy::too_many_arguments)]
fn centre(
    app: &NegsApp,
    theme: &GpuiTheme,
    cards: &[Card],
    chips: &[Chip],
    layout: &LibraryLayout,
    sheet_w: f64,
    sheet_h: f64,
    filtering: bool,
    selected: usize,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let title_font = theme.ui_font(FontWeight::SEMIBOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let word_font = note_font.clone();
    let (title_size, note_size, word_size) = (13.0, 9.5, 11.0);
    let browse = &app.model.browse;
    let compact = sheet_w < 760.0;
    let search_w = if compact { 88.0 } else { 140.0 };

    let review = browse.review_filters();
    let title = if let Some(camera) = browse.camera_filter() {
        match camera {
            Camera::Named(name) => name.clone(),
            Camera::Unknown => "Unknown camera".to_string(),
        }
    } else if let Some(lens) = browse.lens_filter() {
        lens.to_string()
    } else if let Some(stat) = browse.stat_filter() {
        stat.title.clone()
    } else if let Some(folder) = browse.folder_filter() {
        if folder.is_empty() {
            "Library root".to_string()
        } else {
            folder.rsplit('/').next().unwrap_or(folder).to_string()
        }
    } else if review.len() == 1 {
        review[0].title().to_string()
    } else if chips.iter().any(|chip| matches!(chip, Chip::Dated)) {
        Chip::DATED_TITLE.to_string()
    } else if !browse.search().trim().is_empty() {
        "Search".to_string()
    } else {
        browse.set().title().to_string()
    };

    let search = render_text_input(
        "library-search",
        &app.library.search,
        TextInputStyle {
            width: search_w,
            height: 26.0,
            font_size: 10.5,
            placeholder: SharedString::from("Search name, camera, lens, date, marks"),
            ruled: true,
            serif: false,
            ..Default::default()
        },
        theme,
        window,
        cx,
        |this, event, window, cx| {
            match this.library.search.handle_key_event(event, cx) {
                TextInputOutcome::Changed => {
                    let text = this.library.search.text().to_string();
                    this.model.library_search(&text);
                    this.after_model_update(cx);
                }
                TextInputOutcome::Commit(_) => {
                    let root = cx.focus_handle();
                    window.focus(&root, cx);
                }
                TextInputOutcome::Cancel => {
                    this.library.search.sync_external("");
                    this.model.library_search("");
                    this.after_model_update(cx);
                }
                _ => {}
            }
            cx.notify();
        },
        |this, window, cx| {
            this.library.search.focus_handle.focus(window, cx);
        },
    );

    let sort_word = browse.sort().title();
    let search_box = {
        let mut box_el = div()
            .h(px(28.0))
            .w(px(search_w + if compact { 16.0 } else { 28.0 }))
            .px(px(8.0))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.0))
            .rounded(px(6.0))
            .bg(theme.canvas)
            .border_1()
            .border_color(theme.line);
        if !compact {
            box_el = box_el.child(
                div()
                    .font(note_font.clone())
                    .text_size(px(10.0))
                    .text_color(theme.dim)
                    .child("⌕"),
            );
        }
        box_el.child(search)
    };
    let toolbar = div()
        .h(px(TOOLBAR))
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .px(px(if compact { 8.0 } else { 12.0 }))
        .flex()
        .items_center()
        .gap(px(if compact { 4.0 } else { 8.0 }))
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .min_w_0()
                .max_w(px(if compact { 72.0 } else { 200.0 }))
                .child(
                    div()
                        .min_w_0()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .child(one_line(div().child(title))),
                )
                .children((!compact).then(|| {
                    div()
                        .font(word_font.clone())
                        .text_size(px(word_size))
                        .text_color(theme.dim)
                        .child(format!("· {}", cards.len()))
                })),
        )
        .child(div().flex_1())
        .child(toolbar_text(
            theme,
            "library-add",
            "Add ▾",
            "Add photos, a folder or rescan",
            false,
            cx,
            |this, window, cx| open_add_menu(this, window, cx),
        ))
        .child(sort_button(theme, sort_word, compact, cx))
        .child(search_box)
        .child(toolbar_text(
            theme,
            "library-filter",
            if compact { "Filter" } else { "Filters" },
            "Show filters",
            filtering,
            cx,
            |this, _window, cx| {
                this.library.showing_filters = !this.library.showing_filters;
                cx.notify();
            },
        ))
        .child(toolbar_text(
            theme,
            "library-view",
            "View ▾",
            "Layout, Grid thumbnail size and inspector",
            false,
            cx,
            |this, window, cx| open_view_menu(this, window, cx),
        ))
        .child(analyze_control(app, theme, cx));

    // The New Album or New Folder field.
    let making_album = app.library.new_album;
    let folder_bar = app.library.new_folder.as_ref().map(|state| {
        let destination = if making_album {
            "the Library".to_string()
        } else {
            app.model
                .browse
                .folder_filter()
                .and_then(|scope| scope.split('/').next().map(str::to_string))
                .unwrap_or_else(|| "the Library".to_string())
        };
        let field = render_text_input(
            "library-new-folder-input",
            state,
            TextInputStyle {
                width: 190.0,
                height: 22.0,
                font_size: 11.0,
                placeholder: SharedString::from(if making_album {
                    "Album name"
                } else {
                    "Folder name"
                }),
                ruled: true,
                serif: false,
                ..Default::default()
            },
            theme,
            window,
            cx,
            |this, event, window, cx| {
                let was_album = this.library.new_album;
                match this
                    .library
                    .new_folder
                    .as_mut()
                    .map(|state| state.handle_key_event(event, cx))
                {
                    Some(TextInputOutcome::Commit(text)) => {
                        let made = if this.library.new_album {
                            this.model.library_new_album(&text)
                        } else {
                            this.model.library_new_folder(&text)
                        };
                        match made {
                            Ok(_) => {
                                this.library.new_folder = None;
                                this.library.new_album = false;
                                this.library.report = None;
                                this.library.page = Page::Photos;
                            }
                            Err(reason) => this.library.report = Some(reason),
                        }
                        this.after_model_update(cx);
                        // New album asks for photographs at once.
                        if was_album && this.library.report.is_none() {
                            this.import_into_library(window, cx);
                        }
                    }
                    Some(TextInputOutcome::Cancel) => {
                        this.library.new_folder = None;
                        this.library.new_album = false;
                    }
                    _ => {}
                }
                cx.notify();
            },
            |this, window, cx| {
                if let Some(state) = &this.library.new_folder {
                    state.focus_handle.focus(window, cx);
                }
            },
        );
        div()
            .h(px(SELECTION))
            .flex_shrink_0()
            .px(px(18.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .bg(theme.panel)
            .border_b_1()
            .border_color(theme.line)
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child(if making_album {
                        "New album".to_string()
                    } else {
                        format!("New folder in {destination}")
                    }),
            )
            .child(field)
            .child(word_button(
                theme,
                "library-new-folder-cancel",
                "Cancel",
                false,
                cx,
                |this, _window, cx| {
                    this.library.new_folder = None;
                    this.library.new_album = false;
                    cx.notify()
                },
            ))
            .into_any_element()
    });

    let chip_row = filtering.then(|| {
        let mut row = div()
            .h(px(CHIPS))
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .px(px(12.0))
            .py(px(6.0))
            .flex()
            .items_center()
            .gap(px(5.0))
            .border_b_1()
            .border_color(theme.line);
        let mut chips_area = div()
            .id("library-chips")
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(5.0))
            .overflow_x_scroll();

        let has_any = chips.iter().any(Chip::is_filter)
            || !review.is_empty()
            || !browse.search().trim().is_empty();
        if let Some(camera) = browse.camera_filter() {
            let word = match camera {
                Camera::Named(name) => name.clone(),
                Camera::Unknown => "Unknown camera".to_string(),
            };
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-camera",
                word,
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.browse_mut().clear_scope();
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if let Some(lens) = browse.lens_filter() {
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-lens",
                lens.to_string(),
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.browse_mut().clear_scope();
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if let Some(stat) = browse.stat_filter() {
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-stat",
                stat.title.clone(),
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.browse_mut().clear_scope();
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if let Some(days) = browse.date_filter() {
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-days",
                days.title.clone(),
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.browse_mut().clear_scope();
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if chips.iter().any(|chip| matches!(chip, Chip::Dated)) {
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-dated",
                Chip::DATED_TITLE,
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.browse_mut().clear_chip(&Chip::Dated);
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if let Some(folder) = browse.folder_filter() {
            let word = if folder.is_empty() {
                "Library root".to_string()
            } else {
                folder.rsplit('/').next().unwrap_or(folder).to_string()
            };
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-folder",
                word,
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.model.library_folder(None);
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        if !browse.search().trim().is_empty() {
            chips_area = chips_area.child(chip_button(
                theme,
                "library-chip-search",
                format!("“{}”", browse.search().trim()),
                browse.visible_count(),
                true,
                false,
                cx,
                |this, _window, cx| {
                    this.library.search.sync_external("");
                    this.model.library_search("");
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        // Cull filters, independent of the rail's set.
        for filter in CullFilter::ALL {
            let active = review.contains(&filter);
            let count = browse.count_cull(filter);
            chips_area = chips_area.child(chip_button(
                theme,
                SharedString::from(format!("library-cull-chip-{}", filter.key())),
                filter.title(),
                count,
                active,
                true,
                cx,
                move |this, _window, cx| {
                    this.model.cull_toggle(filter);
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
        row = row.child(chips_area);
        if has_any {
            row = row.child(word_button(
                theme,
                "library-clear-filters",
                "Clear Filters",
                false,
                cx,
                |this, _window, cx| {
                    clear_library_filters(this, cx);
                },
            ));
        }
        row
    });

    let body = if !app.model.browse.has_catalog() {
        first_run_state(theme, cx)
    } else if cards.is_empty() {
        // A folder is a place, not a filter: an empty folder gets its own note.
        let narrowed =
            chips.iter().any(Chip::narrows) || !app.model.browse.review_filters().is_empty();
        if narrowed {
            empty_state(
                theme,
                "Nothing matches",
                "Clear filters to see the rest of the Library.",
                "Clear Filters",
                cx,
                |this, _window, cx| clear_library_filters(this, cx),
            )
        } else if app.model.browse.set() != Set::All {
            empty_state(
                theme,
                "No photographs in this set",
                "Choose another set, or show every photograph.",
                "Show All Photos",
                cx,
                |this, _window, cx| {
                    this.model.library_set(Set::All);
                    this.after_model_update(cx);
                    cx.notify();
                },
            )
        } else {
            let album = app
                .model
                .browse
                .folder_filter()
                .is_some_and(|scope| !scope.is_empty() && !scope.contains('/'));
            empty_state(
                theme,
                "No photographs here",
                if album {
                    "This album has no photographs. Import adds a Photos folder."
                } else {
                    "This folder has no supported photographs."
                },
                "Import Photos…",
                cx,
                |this, window, cx| this.import_into_library(window, cx),
            )
        }
    } else {
        sheet(app, theme, cards, layout, sheet_w, sheet_h, cx)
    };

    // An import's word, then a failed scan's: the Mac's two banners.
    let report = app
        .library
        .report
        .clone()
        .map(|text| banner(theme, &note_font, note_size, text, false));
    let failure = app
        .model
        .browse
        .failure()
        .map(|text| banner(theme, &note_font, note_size, text.to_string(), true));

    div()
        .id("library-centre")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .children(report)
        .child(toolbar)
        .children((app.library.cull_settings.is_some()).then(|| cull_settings_bar(app, theme, cx)))
        .children((app.library.cull_top_open).then(|| cull_top_bar(app, theme, cx)))
        .children(folder_bar)
        .children(failure)
        .children(chip_row)
        .child(body)
        .children(if selected > 0 {
            Some(selection_bar(app, theme, selected, cx))
        } else {
            None
        })
        .into_any_element()
}

/// One line over the sheet: what an import did, or why the scan failed
/// (`operationBanner` and `failureBanner`).
fn banner(
    theme: &GpuiTheme,
    font: &gpui::Font,
    size: f32,
    text: String,
    failed: bool,
) -> AnyElement {
    div()
        .id(if failed {
            "library-failure"
        } else {
            "library-report"
        })
        .h(px(BANNER))
        .flex_shrink_0()
        .px(px(14.0))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(theme.line)
        .bg(if failed {
            theme.warn.opacity(0.10)
        } else {
            theme.panel
        })
        .font(font.clone())
        .text_size(px(size))
        .text_color(if failed { theme.warn } else { theme.label })
        .child(one_line(div().child(text)))
        .into_any_element()
}

/// Analyze: the menu's primary action, or the run's progress and Cancel
/// (`LibraryToolbar`'s `analyzeControl`).
fn analyze_control(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    if app.model.cull.running {
        return div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .font(font)
                    .text_size(px(10.0))
                    .text_color(theme.accent)
                    .child(format!(
                        "Analyzing {}/{}",
                        app.model.cull.done, app.model.cull.total
                    )),
            )
            .child(toolbar_button(
                theme,
                "library-cull-cancel",
                "✕",
                "Cancel",
                false,
                cx,
                |this, _window, cx| {
                    this.model.cull_cancel();
                    this.after_model_update(cx);
                    cx.notify();
                },
            ))
            .into_any_element();
    }
    if let Some(failure) = &app.model.cull.failure {
        return div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(div().font(font).text_size(px(10.0)).text_color(theme.warn).child(failure.clone()))
            .child(toolbar_button(theme, "library-cull-retry", "↻", "Retry", false, cx, |this, _window, cx| {
                this.model.cull_analyze(false);
                this.after_model_update(cx);
                cx.notify();
            }))
            .into_any_element();
    }
    div()
        .id("library-analyze")
        .h(px(28.0))
        .px(px(9.0))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.0))
        .rounded(px(6.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .font(font)
        .text_size(px(10.0))
        .text_color(theme.accent)
        .cursor_pointer()
        .tooltip(crate::tooltip::tip("Analyze this Library", theme))
        .child("Analyze")
        .child("▾")
        .on_click(cx.listener(|this, _, window, cx| open_analyze_menu(this, window, cx)))
        .into_any_element()
}

fn menu_entry(
    label: impl Into<SharedString>,
    command: Command,
    enabled: bool,
    checked: bool,
) -> Entry {
    Entry {
        label: label.into(),
        hint: None,
        enabled,
        checked,
        kind: Kind::Do(command),
    }
}

fn menu_rule() -> Entry {
    Entry {
        label: SharedString::default(),
        hint: None,
        enabled: false,
        checked: false,
        kind: Kind::Rule,
    }
}

fn open_menu(app: &mut NegsApp, window: &Window, entries: Vec<Entry>, cx: &mut Context<NegsApp>) {
    app.menu = Some(MenuState::new(window.mouse_position(), entries));
    cx.notify();
}

fn open_add_menu(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let has_album = app.model.browse.has_catalog();
    let entries = vec![
        menu_entry("Import Photos…", Command::LibraryImport, has_album, false),
        menu_entry("New Folder…", Command::LibraryNewFolder, has_album, false),
        menu_rule(),
        menu_entry("Rescan", Command::LibraryRescan, has_album, false),
    ];
    open_menu(app, window, entries, cx);
}

fn open_view_menu(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let grid = !app.library.mosaic;
    let mut entries = vec![
        menu_entry(
            "Mosaic",
            Command::LibraryMosaic(true),
            true,
            app.library.mosaic,
        ),
        menu_entry(
            "Grid",
            Command::LibraryMosaic(false),
            true,
            !app.library.mosaic,
        ),
        menu_rule(),
        menu_entry("Larger Thumbnails", Command::LibraryTile(1), grid, false),
        menu_entry("Smaller Thumbnails", Command::LibraryTile(-1), grid, false),
        menu_rule(),
        menu_entry(
            "Inspector",
            Command::LibraryInspector(!app.library.inspector),
            true,
            app.library.inspector,
        ),
    ];
    let mut review = menu_entry(
        "Review",
        Command::LibraryReview,
        app.model.browse.visible_count() > 0,
        false,
    );
    review.hint = Some("R".into());
    entries.push(review);
    open_menu(app, window, entries, cx);
}

fn open_sort_menu(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let current = app.model.browse.sort();
    let entries = Sort::ALL
        .into_iter()
        .enumerate()
        .map(|(index, sort)| {
            menu_entry(
                sort.title(),
                Command::LibrarySort(index),
                true,
                sort == current,
            )
        })
        .collect();
    open_menu(app, window, entries, cx);
}

fn open_analyze_menu(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    let has_root = app.model.browse.has_catalog();
    let has_selection = !app.model.browse.selection().selected().is_empty();
    let mut entries = Vec::new();
    if has_selection {
        entries.push(menu_entry(
            "Analyze Selected",
            Command::LibraryAnalyzeSelection,
            has_root && !app.model.cull.running,
            false,
        ));
        entries.push(menu_rule());
    }
    entries.push(menu_entry(
        "Analyze New",
        Command::LibraryAnalyzeNew,
        has_root,
        false,
    ));
    entries.push(menu_entry(
        "Analyze All Again",
        Command::LibraryAnalyzeAll,
        has_root,
        false,
    ));
    entries.push(menu_rule());
    entries.push(menu_entry(
        "Regroup Duplicates & Scenes",
        Command::LibraryRegroup,
        has_root,
        false,
    ));
    entries.push(menu_entry(
        "Reject Blurry Frames",
        Command::LibraryRejectBlurry,
        has_root,
        false,
    ));
    entries.push(menu_entry(
        "Pick Top per Scene…",
        Command::LibraryPickTop,
        has_root,
        false,
    ));
    entries.push(menu_entry(
        "Pick Best in Scene",
        Command::LibraryPickBestInScene,
        has_root && app.model.browse.current().is_some(),
        false,
    ));
    entries.push(menu_rule());
    entries.push(menu_entry(
        "Cull Settings…",
        Command::LibraryCullSettings,
        true,
        false,
    ));
    open_menu(app, window, entries, cx);
}

fn rating_menu(app: &mut NegsApp, window: &Window, cx: &mut Context<NegsApp>) {
    let current = app
        .model
        .browse
        .current()
        .map(|photo| photo.rating as i64)
        .unwrap_or(0);
    let entries = (0..=5i64)
        .map(|stars| {
            menu_entry(
                if stars == 0 {
                    "No Rating".to_string()
                } else {
                    "★".repeat(stars as usize)
                },
                Command::LibraryRate(stars),
                true,
                current == stars,
            )
        })
        .collect();
    open_menu(app, window, entries, cx);
}

/// Drag state for one Cull Settings slider.
#[derive(Clone, Copy, Debug)]
pub struct CullSliderDrag {
    /// Row index: 0 blur, 1 exposure, 2 duplicate, 3 scene.
    pub row: usize,
    pub low: f64,
    pub high: f64,
    pub track_left: f32,
    pub track_width: f32,
}

impl CullSliderDrag {
    fn position_for_x(&self, x: f32) -> f64 {
        let t = ((x - self.track_left) / self.track_width.max(1.0)).clamp(0.0, 1.0);
        self.low + f64::from(t) * (self.high - self.low)
    }
}

/// Cull Settings over the sheet (`CullSettingsSheet`): four thresholds,
/// adjusted with sliders, and Save regroups from stored results.
fn cull_settings_bar(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(settings) = app.library.cull_settings.clone() else {
        return div().into_any_element();
    };
    let font = theme.ui_font(FontWeight::NORMAL);
    let size = 9.5;
    let rows: [(&'static str, String, f64, f64, f64, f64, &'static str); 4] = [
        (
            "Blur threshold",
            format!("{:.0}", settings.blur_threshold),
            settings.blur_threshold,
            10.0,
            500.0,
            100.0,
            "Laplacian variance below this reads as blurry.",
        ),
        (
            "Exposure threshold",
            format!("{:.0}%", settings.exposure_threshold * 100.0),
            settings.exposure_threshold * 100.0,
            5.0,
            90.0,
            30.0,
            "Percentage of pixels in either luma tail.",
        ),
        (
            "Duplicate distance",
            settings.duplicate_threshold.to_string(),
            settings.duplicate_threshold as f64,
            0.0,
            30.0,
            10.0,
            "Hamming distance within the 5 s window.",
        ),
        (
            "Scene window",
            format!("{} s", settings.scene_window_secs),
            settings.scene_window_secs as f64,
            5.0,
            300.0,
            60.0,
            "Seconds between scene breaks.",
        ),
    ];
    let mut grid = div().flex().flex_wrap().gap_x(px(16.0)).gap_y(px(6.0));
    for (row, (label, value_text, value, low, high, default, help)) in rows.into_iter().enumerate() {
        let bounds = app.library.cull_slider_bounds[row].clone();
        grid = grid.child(cull_slider_cell(
            theme, row, label, value_text, value, low, high, default, help, bounds, cx,
        ));
    }
    div()
        .id("library-cull-settings")
        .h(px(CULL_SETTINGS))
        .flex_shrink_0()
        .px(px(14.0))
        .py(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme.panel)
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(section_head(theme, "CULL SETTINGS"))
                .child(
                    div()
                        .flex_1()
                        .font(font.clone())
                        .text_size(px(size))
                        .text_color(theme.dim)
                        .child("OpenPhotoCull’s thresholds. Duplicate and scene changes regroup stored results without decoding."),
                )
                .child(word_button(theme, "cull-settings-reset", "Reset", false, cx, |this, _window, cx| {
                    this.library.cull_settings = Some(Settings::default());
                    cx.notify();
                }))
                .child(word_button(theme, "cull-settings-cancel", "Cancel", false, cx, |this, _window, cx| {
                    this.library.cull_settings = None;
                    this.library.cull_slider_drag = None;
                    cx.notify();
                }))
                .child(word_button(theme, "cull-settings-save", "Save", false, cx, |this, _window, cx| {
                    if let Some(settings) = this.library.cull_settings.clone() {
                        this.model.cull_set_settings(settings);
                    }
                    this.library.cull_settings = None;
                    this.library.cull_slider_drag = None;
                    this.after_model_update(cx);
                    cx.notify();
                })),
        )
        .child(grid)
        .into_any_element()
}

/// Pick Top per Scene: percent or count per scene, applied with a slider.
fn cull_top_bar(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    if !app.library.cull_top_open {
        return div().into_any_element();
    }
    let font = theme.ui_font(FontWeight::NORMAL);
    let size = 9.5;
    let count_mode = app.library.cull_top_count_mode;
    let value = app.library.cull_top_value;
    let (low, high, default) = if count_mode { (1.0, 20.0, 1.0) } else { (5.0, 100.0, 25.0) };
    let value_text = if count_mode {
        format!("{} per scene", value.round() as i64)
    } else {
        format!("{:.0}% per scene", value)
    };
    let bounds = app.library.cull_slider_bounds[4].clone();
    let cell = cull_slider_cell(
        theme,
        4,
        if count_mode { "Frames per scene" } else { "Percent per scene" },
        value_text,
        value,
        low,
        high,
        default,
        "Ranks each scene by quality score; existing rejects stay untouched.",
        bounds,
        cx,
    );
    div()
        .id("library-cull-top")
        .h(px(CULL_TOP))
        .flex_shrink_0()
        .px(px(14.0))
        .py(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme.panel)
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(section_head(theme, "PICK TOP PER SCENE"))
                .child(div().flex_1())
                .child(word_button(theme, "cull-top-percent", "Percent", !count_mode, cx, |this, _window, cx| {
                    this.library.cull_top_count_mode = false;
                    this.library.cull_top_value = 25.0;
                    cx.notify();
                }))
                .child(word_button(theme, "cull-top-count", "Count", count_mode, cx, |this, _window, cx| {
                    this.library.cull_top_count_mode = true;
                    this.library.cull_top_value = 1.0;
                    cx.notify();
                }))
                .child(word_button(theme, "cull-top-cancel", "Cancel", false, cx, |this, _window, cx| {
                    this.library.cull_top_open = false;
                    this.library.cull_slider_drag = None;
                    cx.notify();
                }))
                .child(word_button(theme, "cull-top-apply", "Apply", false, cx, |this, _window, cx| {
                    let count_mode = this.library.cull_top_count_mode;
                    let value = this.library.cull_top_value;
                    if count_mode {
                        this.model.cull_set_top(None, Some(value.round() as usize));
                    } else {
                        this.model.cull_set_top(Some(value), None);
                    }
                    this.model.cull_pick_top();
                    this.library.cull_top_open = false;
                    this.library.cull_slider_drag = None;
                    this.after_model_update(cx);
                    cx.notify();
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(cell)
                .child(
                    div()
                        .flex_1()
                        .font(font)
                        .text_size(px(size))
                        .text_color(theme.dim)
                        .child("Pick Top marks the strongest frames in each scene; rejects stay as they are."),
                ),
        )
        .into_any_element()
}

/// Sets one cull slider field from a value, clamped and rounded.
fn set_cull_slider(app: &mut NegsApp, row: usize, value: f64) {
    if row == 4 {
        let count_mode = app.library.cull_top_count_mode;
        app.library.cull_top_value = if count_mode {
            value.round().clamp(1.0, 20.0)
        } else {
            ((value / 5.0).round() * 5.0).clamp(5.0, 100.0)
        };
        return;
    }
    let Some(settings) = app.library.cull_settings.as_mut() else {
        return;
    };
    match row {
        0 => settings.blur_threshold = value.round().clamp(10.0, 500.0),
        1 => settings.exposure_threshold = ((value / 100.0) * 100.0).round() / 100.0,
        2 => settings.duplicate_threshold = value.round().clamp(0.0, 30.0) as i64,
        _ => settings.scene_window_secs = value.round().clamp(5.0, 300.0) as i64,
    }
}

/// Window-level drag handler for Cull Settings sliders.
pub fn handle_mouse_move(app: &mut NegsApp, event: &MouseMoveEvent, cx: &mut Context<NegsApp>) -> bool {
    let Some(drag) = app.library.cull_slider_drag else {
        return false;
    };
    let value = drag.position_for_x(f32::from(event.position.x));
    set_cull_slider(app, drag.row, value);
    cx.notify();
    true
}

/// Window-level release handler for Cull Settings sliders.
pub fn handle_mouse_up(app: &mut NegsApp, cx: &mut Context<NegsApp>) -> bool {
    if app.library.cull_slider_drag.take().is_some() {
        cx.notify();
        return true;
    }
    false
}

/// One Cull Settings slider: label, hairline track, value, help.
#[allow(clippy::too_many_arguments)]
fn cull_slider_cell(
    theme: &GpuiTheme,
    row: usize,
    label: &'static str,
    value_text: String,
    value: f64,
    low: f64,
    high: f64,
    default: f64,
    help: &'static str,
    bounds: std::rc::Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    let font_size = 9.5;
    let fraction = ((value - low) / (high - low)).clamp(0.0, 1.0) as f32;
    let default_fraction = ((default - low) / (high - low)).clamp(0.0, 1.0) as f32;
    let changed = (value - default).abs() > 1e-6;
    let track_color = theme.track;
    let fill_color = theme.accent;
    let tick_color = theme.dim;
    let knob_fill = if changed { theme.accent } else { theme.panel };
    let knob_stroke = if changed { theme.accent } else { theme.label };
    let bounds_for_paint = bounds.clone();
    let track = canvas(
        move |bounds: Bounds<Pixels>, _window, _cx| {
            *bounds_for_paint.borrow_mut() = Some(bounds);
            bounds
        },
        move |bounds: Bounds<Pixels>, _prepaint: Bounds<Pixels>, window, _cx| {
            let x0 = f32::from(bounds.origin.x) + 5.0;
            let w = (f32::from(bounds.size.width) - 10.0).max(1.0);
            let cy = (f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5).floor();
            let def_x = x0 + default_fraction * w;
            let val_x = x0 + fraction * w;
            let r = 4.5f32;
            window.paint_quad(fill(
                Bounds { origin: point(px(x0), px(cy)), size: size(px(w), px(1.0)) },
                track_color,
            ));
            if (val_x - def_x).abs() > r - 0.5 {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(px(def_x.round() - 0.5), px(cy - 4.0)),
                        size: size(px(1.0), px(9.0)),
                    },
                    tick_color,
                ));
            }
            let fill_w = (val_x - x0).max(0.0);
            if fill_w > 0.5 {
                window.paint_quad(fill(
                    Bounds { origin: point(px(x0), px(cy - 0.5)), size: size(px(fill_w), px(2.0)) },
                    fill_color,
                ));
            }
            let d = r * 2.0;
            window.paint_quad(quad(
                Bounds { origin: point(px(val_x - r), px(cy + 0.5 - r)), size: size(px(d), px(d)) },
                Corners::all(px(r)),
                knob_fill,
                Edges::all(px(1.5)),
                knob_stroke,
                gpui::BorderStyle::Solid,
            ));
        },
    )
    .w_full()
    .h(px(18.0));
    let bounds_for_down = bounds.clone();
    let track = div()
        .relative()
        .w_full()
        .h(px(18.0))
        .cursor_pointer()
        .child(track)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                let Some(b) = *bounds_for_down.borrow() else {
                    return;
                };
                let track_left = f32::from(b.origin.x) + 5.0;
                let track_width = (f32::from(b.size.width) - 10.0).max(1.0);
                let drag = CullSliderDrag { row, low, high, track_left, track_width };
                if event.click_count >= 2 {
                    set_cull_slider(this, row, default);
                    this.library.cull_slider_drag = None;
                } else {
                    let pos = drag.position_for_x(f32::from(event.position.x));
                    this.library.cull_slider_drag = Some(drag);
                    set_cull_slider(this, row, pos);
                }
                cx.notify();
            }),
        );
    div()
        .w(px(260.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .font(font.clone())
                .text_size(px(font_size))
                .text_color(if changed { theme.paper } else { theme.label })
                .child(label)
                .child(div().flex_1())
                .child(
                    div()
                        .text_color(if changed { theme.paper } else { theme.dim })
                        .child(value_text),
                ),
        )
        .child(track)
        .child(
            div()
                .font(font)
                .text_size(px(font_size - 1.0))
                .text_color(theme.dim)
                .child(help),
        )
        .into_any_element()
}

fn sort_button(
    theme: &GpuiTheme,
    title: &str,
    compact: bool,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let mut button = div()
        .id("library-sort")
        .h(px(28.0))
        .px(px(9.0))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.0))
        .rounded(px(6.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .cursor_pointer()
        .font(font)
        .text_size(px(10.0))
        .text_color(theme.label)
        .tooltip(crate::tooltip::tip("Sort", theme));
    if compact {
        button = button.child("Sort");
    } else {
        button = button.child("↕").child(title.to_string());
    }
    button
        .child("▾")
        .on_click(cx.listener(|this, _, window, cx| open_sort_menu(this, window, cx)))
        .into_any_element()
}

/// Clears the scope, search and cull filters; the rail's set stays.
fn clear_library_filters(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let set = app.model.browse.set();
    app.model.browse_mut().clear_filters();
    app.model.browse_mut().set_set(set);
    app.library.search.sync_external("");
    app.model.library_search("");
    app.after_model_update(cx);
    cx.notify();
}

/// One filter chip (`LibraryFilterBar`'s capsule): the scope, a set or a cull
/// reason, with its count, tinted while on.
fn chip_button(
    theme: &GpuiTheme,
    id: impl Into<SharedString>,
    word: impl Into<SharedString>,
    count: usize,
    active: bool,
    warn: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let tint = if warn { theme.warn } else { theme.accent };
    let word: SharedString = word.into();
    div()
        .id(id.into())
        .h(px(21.0))
        .px(px(8.0))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.0))
        .max_w(px(180.0))
        .rounded(px(11.0))
        .border_1()
        .border_color(if active {
            tint.opacity(0.5)
        } else {
            theme.line
        })
        .bg(if active {
            tint.opacity(0.11)
        } else {
            theme.panel
        })
        .font(font)
        .text_size(px(9.5))
        .text_color(if active { tint } else { theme.label })
        .cursor_pointer()
        .child(one_line(div().child(word)))
        .child(
            div()
                .text_size(px(8.5))
                .text_color(theme.dim)
                .child(count.to_string()),
        )
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

fn empty_state(
    theme: &GpuiTheme,
    head: &'static str,
    note: &'static str,
    action: &'static str,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let head_font = theme.ui_font(FontWeight::SEMIBOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let action_font = theme.ui_font(FontWeight::MEDIUM);
    div()
        .id("library-empty")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(24.0))
        .text_center()
        .child(
            div()
                .font(head_font)
                .text_size(px(17.0))
                .text_color(theme.paper)
                .child(head),
        )
        .child(
            div()
                .pt(px(9.0))
                .font(note_font)
                .text_size(px(11.0))
                .text_color(theme.dim)
                .child(note),
        )
        .child(
            div()
                .pt(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .font(action_font)
                .text_size(px(11.0))
                .text_color(theme.paper)
                .child(empty_link(
                    theme,
                    "library-empty-action",
                    action,
                    cx,
                    on_click,
                )),
        )
        .into_any_element()
}

/// The empty Library before any album: open the samples, or make an album.
fn first_run_state(theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let head_font = theme.ui_font(FontWeight::SEMIBOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let action_font = theme.ui_font(FontWeight::MEDIUM);
    div()
        .id("library-first-run")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(24.0))
        .text_center()
        .child(
            div()
                .font(head_font)
                .text_size(px(17.0))
                .text_color(theme.paper)
                .child("Your library is empty"),
        )
        .child(
            div()
                .pt(px(9.0))
                .font(note_font)
                .text_size(px(11.0))
                .text_color(theme.dim)
                .child("Open four sample photographs, or make an album of your own. Files stay where they are."),
        )
        .child(
            div()
                .pt(px(20.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(22.0))
                .font(action_font)
                .text_size(px(11.0))
                .text_color(theme.paper)
                .child(empty_link(theme, "library-open-samples", "Open Sample Library", cx, |this, window, cx| {
                    this.open_sample_library(window, cx)
                }))
                .child(empty_link(theme, "library-empty-action", "New Album…", cx, |this, _window, cx| {
                    this.begin_new_album(cx);
                })),
        )
        .into_any_element()
}

/// One link in the empty Library; its own id keeps the hover underline separate.
fn empty_link(
    theme: &GpuiTheme,
    id: &'static str,
    action: &'static str,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .relative()
        .cursor_pointer()
        .group(id)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(-2.0))
                .h(px(1.0))
                .bg(theme.track)
                .group_hover(id, move |style| style.bg(theme.dim)),
        )
        .child(action)
        .into_any_element()
}

fn sheet(
    app: &NegsApp,
    theme: &GpuiTheme,
    cards: &[Card],
    layout: &LibraryLayout,
    sheet_w: f64,
    sheet_h: f64,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let note_size = 11.0;
    let scroll = app.library.scroll;
    let selection = app.model.browse.selection();

    let cull_settings = app.model.browse.settings().clone();
    let (dup_counts, scene_counts) = stack_counts(cards);
    let mut tiles = div()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(sheet_w as f32))
        .h(px(sheet_h as f32));
    for index in layout.range(scroll, scroll + sheet_h) {
        let card = &cards[index];
        let frame = layout.frames[index];
        let item = card.item();
        let selected = selection.contains(&item);
        let current = selection.current() == Some(&item);
        let want = Want {
            item: item.clone(),
            key: None,
            loose: None,
        };
        let thumb = app.thumbs.shown(&want, ThumbSize::Medium);
        let name = card.name.clone();
        let missing = card.missing;
        let rating = card.rating;
        let flag = card.flag;
        let (paper, accent, warn, dim, blank, badge, label) = (
            theme.paper,
            theme.accent,
            theme.warn,
            theme.dim,
            theme.blank,
            theme.badge_bg,
            theme.label,
        );
        let technical = technical_line(card);
        let name_font = theme.ui_font(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        });
        let tech_font = theme.ui_font(FontWeight::NORMAL);
        let tag_font = theme.ui_font(FontWeight::SEMIBOLD);
        let (name_size, tech_size, tag_size) = (10.5, 8.5, 7.5);
        let dup_stack = card
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.duplicate_group_id.as_ref())
            .and_then(|group| dup_counts.get(group).copied())
            .filter(|count| *count > 1);
        let scene_stack = card
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.scene_group_id.as_ref())
            .and_then(|group| scene_counts.get(group).copied())
            .filter(|count| *count > 1);
        // Cull tile badges: score, duplicate and
        // scene stacks, blur and exposure, at the frame's top trailing corner.
        let cull_badges: Option<AnyElement> = card.analysis.as_ref().map(|analysis| {
            let glyph = |word: String| {
                div()
                    .px(px(3.5))
                    .rounded(px(6.0))
                    .bg(theme.badge_bg)
                    .font(tag_font.clone())
                    .text_size(px(tag_size))
                    .text_color(paper)
                    .child(word)
            };
            let mut row = div()
                .absolute()
                .right(px(5.0))
                .top(px(4.0))
                .flex()
                .items_center()
                .gap(px(3.0));
            let score = (cull::quality(analysis).score * 100.0).round() as i64;
            row = row.child(glyph(score.to_string()));
            if let Some(count) = dup_stack {
                row = row.child(glyph(format!("⧉{count}")));
            }
            if let Some(count) = scene_stack {
                row = row.child(glyph(format!("▦{count}")));
            }
            if let Some(group) = &analysis.duplicate_group_id {
                let color = cull::DUPLICATE_COLORS[cull::duplicate_color_index(group)];
                row = row.child(
                    div()
                        .px(px(4.0))
                        .rounded(px(7.0))
                        .bg(gpui::rgb(color))
                        .font(tag_font.clone())
                        .text_size(px(tag_size))
                        .text_color(paper)
                        .child(cull::duplicate_label(group)),
                );
            }
            if cull::is_blurry(analysis, &cull_settings) {
                row = row.child(glyph("≈".to_string()));
            }
            if cull::has_exposure_issue(analysis, &cull_settings) {
                row = row.child(glyph("◐".to_string()));
            }
            row.into_any_element()
        });

        let picture: AnyElement = match thumb {
            Some(thumb) => painted(thumb, false),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .px(px(6.0))
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(if missing { warn } else { dim })
                .child(one_line(div().child(if missing {
                    "Missing".to_string()
                } else {
                    name.clone()
                })))
                .into_any_element(),
        };

        // The Mac's tile badge: a pick's flag or a reject's cross, top left,
        // never the strip's star plate over the picture (`LibraryThumbnail`).
        let flag_badge: Option<AnyElement> = match (missing, flag) {
            (false, Some(Flag::Pick)) => Some(
                div()
                    .absolute()
                    .left(px(5.0))
                    .top(px(5.0))
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(px(8.0))
                    .bg(badge)
                    .flex()
                    .items_center()
                    .justify_center()
                    .font(tag_font.clone())
                    .text_size(px(9.0))
                    .text_color(accent)
                    .child("✓")
                    .into_any_element(),
            ),
            (false, Some(Flag::Reject)) => Some(
                div()
                    .absolute()
                    .left(px(5.0))
                    .top(px(5.0))
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(px(8.0))
                    .bg(warn.opacity(0.9))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font(tag_font.clone())
                    .text_size(px(9.0))
                    .text_color(paper)
                    .child("✕")
                    .into_any_element(),
            ),
            _ => None,
        };

        tiles = tiles.child(
            div()
                .id(SharedString::from(format!("library-cell-{index}")))
                .absolute()
                .left(px(frame.x as f32))
                .top(px((frame.y - scroll) as f32))
                .w(px(frame.w as f32))
                .h(px((frame.h + CAPTION) as f32))
                .flex()
                .flex_col()
                .cursor_pointer()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(frame.h as f32))
                        .overflow_hidden()
                        .rounded(px(6.0))
                        .bg(blank)
                        .when(selected || current, |el| {
                            el.border(px(1.6)).border_color(paper)
                        })
                        .when(!selected && !current, |el| {
                            el.hover(move |style| {
                                style.border_1().border_color(paper.opacity(0.24))
                            })
                        })
                        .child(picture)
                        .when(flag == Some(Flag::Reject), |el| {
                            el.child(div().absolute().inset_0().bg(theme.canvas.opacity(0.42)))
                        })
                        .children(flag_badge)
                        .children(cull_badges),
                )
                .child(
                    div()
                        .pt(px(6.0))
                        .px(px(1.0))
                        .h(px(CAPTION as f32))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font(name_font)
                                        .text_size(px(name_size))
                                        .text_color(if selected { paper } else { label })
                                        .child(one_line(div().child(name.clone()))),
                                )
                                .children((rating > 0).then(|| {
                                    div()
                                        .font(tag_font.clone())
                                        .text_size(px(tag_size))
                                        .text_color(accent)
                                        .child("★".repeat(rating as usize))
                                }))
                                .children(match flag {
                                    Some(Flag::Pick) => Some(
                                        div()
                                            .font(tag_font.clone())
                                            .text_size(px(tag_size))
                                            .text_color(accent)
                                            .child("✓"),
                                    ),
                                    Some(Flag::Maybe) => Some(
                                        div()
                                            .font(tag_font.clone())
                                            .text_size(px(tag_size))
                                            .text_color(label)
                                            .child("?"),
                                    ),
                                    Some(Flag::Reject) => Some(
                                        div()
                                            .font(tag_font.clone())
                                            .text_size(px(tag_size))
                                            .text_color(warn)
                                            .child("✕"),
                                    ),
                                    None => None,
                                }),
                        )
                        .child(
                            div()
                                .font(tech_font)
                                .text_size(px(tech_size))
                                .text_color(dim)
                                .child(one_line(div().child(technical))),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.model.library_click(
                            &item,
                            event.modifiers.secondary(cx),
                            event.modifiers.shift,
                        );
                        if event.click_count >= 2 {
                            let item = this.model.browse.selection().current().cloned();
                            if let Some(item) = item {
                                open_in_develop(this, item, window, cx);
                                return;
                            }
                        }
                        this.after_model_update(cx);
                        cx.notify();
                    }),
                ),
        );
    }

    div()
        .id("library-sheet")
        .flex_1()
        .min_h_0()
        .relative()
        .w_full()
        .overflow_hidden()
        .bg(theme.canvas)
        .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
            let (dy, notch) = match event.delta {
                ScrollDelta::Pixels(p) => (f32::from(p.y) as f64, false),
                ScrollDelta::Lines(l) => (l.y as f64, true),
            };
            let step = if notch { dy * 48.0 } else { dy };
            let max = (this.library.layout.height - this.library.viewport).max(0.0);
            this.library.scroll = (this.library.scroll - step).clamp(0.0, max);
            cx.notify();
        }))
        .child(tiles)
        .into_any_element()
}

fn selection_bar(
    app: &NegsApp,
    theme: &GpuiTheme,
    count: usize,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let rating = app
        .model
        .browse
        .current()
        .map(|photo| photo.rating)
        .unwrap_or(0);
    div()
        .h(px(SELECTION))
        .flex_shrink_0()
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(7.0))
        .bg(theme.panel)
        .border_t_1()
        .border_color(theme.line)
        .child(
            div()
                .font(font)
                .text_size(px(10.0))
                .text_color(theme.label)
                .child(format!("{count} selected")),
        )
        .child(div().h(px(18.0)).w(px(1.0)).bg(theme.line))
        .child(bar_button(
            theme,
            "library-selection-pick",
            "Pick",
            false,
            cx,
            |this, _window, cx| {
                this.model.browse_key(LibraryKey::Pick);
                this.after_model_update(cx);
                cx.notify();
            },
        ))
        .child(bar_button(
            theme,
            "library-selection-maybe",
            "Maybe",
            false,
            cx,
            |this, _window, cx| {
                this.model.browse_key(LibraryKey::Maybe);
                this.after_model_update(cx);
                cx.notify();
            },
        ))
        .child(bar_button(
            theme,
            "library-selection-reject",
            "Reject",
            false,
            cx,
            |this, _window, cx| {
                this.model.browse_key(LibraryKey::Reject);
                this.after_model_update(cx);
                cx.notify();
            },
        ))
        .child(bar_button(
            theme,
            "library-selection-unflag",
            "Unflag",
            false,
            cx,
            |this, _window, cx| {
                this.model.browse_key(LibraryKey::Unflag);
                this.after_model_update(cx);
                cx.notify();
            },
        ))
        .child(rating_button(theme, rating, cx))
        .child(div().flex_1())
        .child(bar_button(
            theme,
            "library-selection-trash",
            "Move to Trash…",
            true,
            cx,
            |this, window, cx| this.request_library_delete(None, window, cx),
        ))
        .child(word_button(
            theme,
            "library-selection-deselect",
            "Deselect",
            false,
            cx,
            |this, _window, cx| {
                this.model.browse.selection_mut().deselect_all();
                cx.notify()
            },
        ))
        .into_any_element()
}

/// A 24 pt action in the selection bar (`LibraryActionButton(kind:.secondary)`).
fn bar_button(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    danger: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    let ink = if danger { theme.warn } else { theme.label };
    let bg = if danger {
        theme.warn.opacity(0.10)
    } else {
        theme.panel
    };
    let border = if danger {
        theme.warn.opacity(0.35)
    } else {
        theme.line
    };
    div()
        .id(id)
        .h(px(24.0))
        .px(px(9.0))
        .flex()
        .items_center()
        .rounded(px(5.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .font(font)
        .text_size(px(10.0))
        .text_color(ink)
        .child(word)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// The Mac's Rating pull-down in the selection bar.
fn rating_button(theme: &GpuiTheme, rating: u8, cx: &mut Context<NegsApp>) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    div()
        .id("library-selection-rating")
        .h(px(24.0))
        .px(px(7.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .rounded(px(5.0))
        .cursor_pointer()
        .font(font)
        .text_size(px(10.0))
        .text_color(theme.label)
        .hover(move |style| style.text_color(theme.accent))
        .child("★")
        .child(if rating == 0 {
            "Rating".to_string()
        } else {
            "★".repeat(rating as usize)
        })
        .child("▾")
        .on_click(cx.listener(|this, _, window, cx| rating_menu(this, window, cx)))
        .into_any_element()
}

// MARK: The inspector

fn inspector(
    app: &NegsApp,
    theme: &GpuiTheme,
    preview: Option<Arc<Thumb>>,
    height: f32,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let note_size = 9.5;
    let current = app.model.browse.current();
    let mut column = div()
        .id("library-inspector")
        .w(px(INSPECTOR_WIDTH))
        .h(px(height))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .px(px(14.0))
        .pt(px(14.0))
        .gap(px(15.0));

    column =
        match current {
            None => column.child(
                div()
                    .font(note_font.clone())
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child("Select a photograph to inspect it."),
            ),
            Some(photo) => {
                let card = Card {
                    path: photo.file.path.clone(),
                    name: photo.file.name.clone(),
                    folder: photo.folder.clone(),
                    rating: photo.rating,
                    flag: photo.flag,
                    missing: photo.missing,
                    problem_text: photo.problem.clone(),
                    modified: photo.file.modified,
                    size: photo.file.size,
                    analysis: app.model.browse.analysis(&photo.file.path).cloned(),
                };
                column
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(184.0))
                            .rounded(px(6.0))
                            .bg(theme.film)
                            .border_1()
                            .border_color(theme.line)
                            .overflow_hidden()
                            .child(
                                div()
                                    .absolute()
                                    .inset(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(match (preview.as_ref(), card.missing) {
                                        (_, true) => div()
                                            .font(note_font.clone())
                                            .text_size(px(note_size))
                                            .text_color(theme.warn)
                                            .child("File not found")
                                            .into_any_element(),
                                        (Some(thumb), false) => painted(thumb.clone(), true),
                                        (None, false) => div().into_any_element(),
                                    }),
                            )
                            .child(div().absolute().right(px(6.0)).top(px(6.0)).child(
                                square_button(
                                    theme,
                                    "library-inspector-hide",
                                    "✕",
                                    "Hide Inspector",
                                    false,
                                    cx,
                                    |this, _window, cx| {
                                        this.library.inspector = false;
                                        cx.notify();
                                    },
                                ),
                            )),
                    )
                    .child(details(
                        theme,
                        &card,
                        false,
                        app.model.browse.settings(),
                        app.model.cull_scene_rank(&card.path),
                        cx,
                    ))
            }
        };

    column.into_any_element()
}

/// Rating, flag, properties and the actions for one photograph. The Review
/// rail and the inspector draw the same block (`LibraryDetails`).
fn details(
    theme: &GpuiTheme,
    card: &Card,
    review_hint: bool,
    settings: &Settings,
    scene_rank: Option<(usize, usize)>,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let name_font = theme.ui_font(FontWeight::SEMIBOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let row_font = theme.ui_font(FontWeight::NORMAL);
    let star_font = theme.ui_font(FontWeight::MEDIUM);
    let (name_size, note_size, row_size, star_size) = (12.5, 9.5, 9.5, 11.0);
    let item = card.item();

    let mut rating_row = div()
        .flex()
        .items_center()
        .justify_between()
        .child(section_head(theme, "RATING"));
    let mut stars = div().flex().items_center().gap(px(3.0));
    for stars_n in 1..=5u8 {
        let filled = stars_n <= card.rating;
        let chosen = item.clone();
        stars = stars.child(
            div()
                .id(SharedString::from(format!("library-rate-{stars_n}")))
                .cursor_pointer()
                .font(star_font.clone())
                .text_size(px(star_size))
                .text_color(if filled { theme.accent } else { theme.track })
                .child("★")
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.model.browse_mark(
                        std::slice::from_ref(&chosen),
                        LibraryKey::Rate(stars_n as i64),
                    );
                    this.after_model_update(cx);
                    cx.notify();
                })),
        );
    }
    let none = item.clone();
    stars = stars.child(
        div()
            .id("library-rate-none")
            .cursor_pointer()
            .font(star_font)
            .text_size(px(star_size))
            .text_color(theme.dim)
            .child("✕")
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.model
                    .browse_mark(std::slice::from_ref(&none), LibraryKey::Rate(0));
                this.after_model_update(cx);
                cx.notify();
            })),
    );
    rating_row = rating_row.child(stars);

    let mut flag_row = div()
        .flex()
        .items_center()
        .justify_between()
        .child(section_head(theme, "FLAG"));
    let mut flags = div().flex().items_center().gap(px(4.0));
    for (word, glyph, key, active) in [
        ("Pick", "✓", LibraryKey::Pick, card.flag == Some(Flag::Pick)),
        ("Maybe", "?", LibraryKey::Maybe, card.flag == Some(Flag::Maybe)),
        (
            "Reject",
            "✕",
            LibraryKey::Reject,
            card.flag == Some(Flag::Reject),
        ),
        ("Unflag", "○", LibraryKey::Unflag, card.flag.is_none()),
    ] {
        let chosen = item.clone();
        flags = flags.child(
            div()
                .id(SharedString::from(format!("library-flag-{word}")))
                .cursor_pointer()
                .px(px(7.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .font(row_font.clone())
                .text_size(px(row_size))
                .text_color(if active { theme.paper } else { theme.dim })
                .bg(if active {
                    theme.accent.opacity(0.18)
                } else {
                    theme.canvas
                })
                .child(glyph)
                .child(word)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.model.browse_mark(std::slice::from_ref(&chosen), key);
                    this.after_model_update(cx);
                    cx.notify();
                })),
        );
    }
    flag_row = flag_row.child(flags);

    let mut block = div()
        .id("library-details")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .font(name_font)
                .text_size(px(name_size))
                .text_color(theme.paper)
                .child(one_line(div().child(card.name.clone()))),
        )
        .child(
            div()
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child(one_line(div().child(if card.folder.is_empty() {
                    "Library root".to_string()
                } else {
                    card.folder.clone()
                }))),
        );
    if card.missing {
        block = block.child(
            div()
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.warn)
                .child("File not found"),
        );
    }
    if let Some(problem) = &card.problem_text {
        block = block.child(
            div()
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.warn)
                .child(one_line(div().child(problem.clone()))),
        );
    }

    block
        .child(div().h(px(1.0)).w_full().bg(theme.line))
        .child(rating_row)
        .child(flag_row)
        .child(div().h(px(1.0)).w_full().bg(theme.line))
        .child(section_head(theme, "PROPERTIES"))
        .child(detail_row(
            theme,
            "Folder",
            if card.folder.is_empty() {
                "Library root".into()
            } else {
                card.folder.clone()
            },
        ))
        .children(
            card.modified
                .map(|time| detail_row(theme, "Modified", modified_text(time))),
        )
        .children(
            card.size
                .map(|bytes| detail_row(theme, "Size", byte_count(bytes))),
        )
        .children(card.analysis.as_ref().and_then(|analysis| {
            match (analysis.pixel_width, analysis.pixel_height) {
                (Some(width), Some(height)) => {
                    Some(detail_row(theme, "Pixels", format!("{width} × {height}")))
                }
                _ => None,
            }
        }))
        .children(card.analysis.as_ref().and_then(|analysis| {
            analysis
                .camera
                .clone()
                .filter(|camera| !camera.is_empty())
                .map(|camera| detail_row(theme, "Camera", camera))
        }))
        .children(
            card.analysis
                .as_ref()
                .and_then(exposure_text)
                .map(|exposure| detail_row(theme, "Exposure", exposure)),
        )
        .child(div().h(px(1.0)).w_full().bg(theme.line))
        .child(cull_block(theme, card, settings, scene_rank, cx))
        .child(div().h(px(1.0)).w_full().bg(theme.line))
        .child(open_button(theme, card, cx))
        .child(reveal_button(theme, card, cx))
        .child(trash_button(theme, card, cx))
        .children(review_hint.then(|| {
            div()
                .font(theme.ui_font(FontWeight::NORMAL))
                .text_size(px(8.5))
                .text_color(theme.dim.opacity(0.8))
                .child("P pick · M maybe · X reject · U unflag · 0–5 rate · ← → move · Return develop")
        }))
        .into_any_element()
}

/// Shutter, aperture and ISO joined as the Mac's metadata row (`exposureText`).
fn exposure_text(analysis: &Analysis) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(shutter) = &analysis.shutter_speed {
        parts.push(format!("{shutter}s"));
    }
    if let Some(aperture) = analysis.aperture {
        parts.push(format!("f/{aperture:.1}"));
    }
    if let Some(iso) = analysis.iso {
        parts.push(format!("ISO {iso}"));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Cull verdicts for selected frame (`LibraryDetails`'s
/// `cullResults`): the blur intent, focus and exposure, the duplicate group
/// with Pick Best, and the scene.
fn cull_block(
    theme: &GpuiTheme,
    card: &Card,
    settings: &Settings,
    scene_rank: Option<(usize, usize)>,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let row_font = note_font.clone();
    let (note_size, row_size) = (9.0, 9.5);
    let mut block = div()
        .id("library-cull-details")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(section_head(theme, "CULL"))
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(note_size))
                        .text_color(theme.label)
                        .child(
                            card.analysis
                                .as_ref()
                                .map(|analysis| cull::blur_intent(analysis).title())
                                .unwrap_or("—"),
                        ),
                ),
        );
    let Some(analysis) = &card.analysis else {
        return block
            .child(
                div()
                    .font(note_font)
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child("No analysis yet. Run Analyze in the toolbar."),
            )
            .into_any_element();
    };
    let quality = cull::quality(analysis);
    let score = (quality.score * 100.0).round() as i64;
    let score_color = if score >= 75 {
        theme.accent
    } else if score >= 45 {
        theme.label
    } else {
        theme.warn
    };
    block = block
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font(theme.ui_font(FontWeight::SEMIBOLD))
                        .text_size(px(11.0))
                        .text_color(score_color)
                        .child(format!("Score {score}")),
                )
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(note_size))
                        .text_color(theme.dim)
                        .child(format!(
                            "sharp {:.0}% · exposure {:.0}% · eyes {}",
                            quality.sharpness * 100.0,
                            quality.exposure_quality * 100.0,
                            if quality.closed_eyes { "closed" } else { "open" }
                        )),
                ),
        )
        .child(verdict_row(
            theme,
            "Focus",
            analysis
                .subject_focus
                .as_ref()
                .map(|focus| focus.verdict.clone())
                .unwrap_or_else(|| "—".into()),
            analysis
                .subject_focus
                .as_ref()
                .is_some_and(|focus| focus.verdict == "BackFocus")
                || cull::is_blurry(analysis, settings),
        ))
        .child(verdict_row(
            theme,
            "Exposure",
            cull::exposure_verdict(analysis, settings).to_string(),
            cull::has_exposure_issue(analysis, settings),
        ));
    if let Some(eyes) = &analysis.closed_eyes {
        block = block.child(verdict_row(
            theme,
            "Eyes",
            if eyes.has_closed_eyes {
                "Closed"
            } else {
                "Open"
            }
            .into(),
            eyes.has_closed_eyes,
        ));
    }
    if let Some(blur) = &analysis.blur {
        block = block.child(detail_row(
            theme,
            "Sharpness",
            format!("{:.0}", blur.laplacian_variance),
        ));
    }
    if let Some(group) = &analysis.duplicate_group_id {
        let item = card.item();
        block = block.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .font(row_font.clone())
                .text_size(px(row_size))
                .text_color(theme.label)
                .child(format!("Duplicate {}", cull::duplicate_label(group)))
                .child(div().flex_1())
                .child(word_button(
                    theme,
                    "library-pick-best",
                    "Pick Best",
                    false,
                    cx,
                    move |this, _window, cx| {
                        this.model.cull_pick_best(&item);
                        this.after_model_update(cx);
                        cx.notify();
                    },
                )),
        );
    }
    if let Some(scene) = &analysis.scene_group_id {
        let scene_label = scene.replace("scene-", "");
        let value = match scene_rank {
            Some((rank, total)) => format!("Scene {scene_label} · #{rank} of {total}"),
            None => format!("Scene {scene_label}"),
        };
        block = block.child(detail_row(theme, "Scene", value));
        let item = card.item();
        block = block.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .font(row_font.clone())
                .text_size(px(row_size))
                .text_color(theme.dim)
                .child("Ranked by quality score")
                .child(div().flex_1())
                .child(word_button(
                    theme,
                    "library-pick-best-scene",
                    "Pick Best in Scene",
                    false,
                    cx,
                    move |this, _window, cx| {
                        this.model.cull_pick_best_in_scene(&item);
                        this.after_model_update(cx);
                        cx.notify();
                    },
                )),
        );
    }
    if let Some(faces) = analysis.faces.as_ref().filter(|faces| !faces.is_empty()) {
        block = block.child(detail_row(theme, "Faces", faces.len().to_string()));
        let thumbs: Vec<AnyElement> = faces
            .iter()
            .filter_map(|face| face.face_thumbnail_path.as_ref())
            .map(|path| {
                gpui::img(PathBuf::from(path.as_str()))
                    .w(px(36.0))
                    .h(px(36.0))
                    .rounded(px(4.0))
                    .into_any_element()
            })
            .collect();
        if !thumbs.is_empty() {
            block = block.child(div().flex().gap(px(4.0)).children(thumbs));
        }
    }
    block.into_any_element()
}

fn verdict_row(theme: &GpuiTheme, label: &'static str, value: String, bad: bool) -> AnyElement {
    let label_font = theme.ui_font(FontWeight::NORMAL);
    let value_font = theme.ui_font(FontWeight::MEDIUM);
    let (label_size, value_size) = (9.5, 9.5);
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(div().w(px(5.0)).h(px(5.0)).rounded(px(2.5)).bg(if bad {
            theme.warn
        } else {
            theme.accent
        }))
        .child(
            div()
                .font(label_font)
                .text_size(px(label_size))
                .text_color(theme.dim)
                .child(label),
        )
        .child(div().flex_1())
        .child(
            div()
                .font(value_font)
                .text_size(px(value_size))
                .text_color(if bad { theme.warn } else { theme.label })
                .child(value),
        )
        .into_any_element()
}

fn detail_row(theme: &GpuiTheme, label: &'static str, value: String) -> AnyElement {
    let label_font = theme.ui_font(FontWeight::NORMAL);
    let value_font = label_font.clone();
    let (label_size, value_size) = (9.5, 9.5);
    div()
        .w_full()
        .flex()
        .items_baseline()
        .gap(px(8.0))
        .child(
            div()
                .w(px(62.0))
                .flex_shrink_0()
                .font(label_font)
                .text_size(px(label_size))
                .text_color(theme.dim)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .font(value_font)
                .text_size(px(value_size))
                .text_color(theme.label)
                .child(one_line(div().child(value))),
        )
        .into_any_element()
}

fn open_button(theme: &GpuiTheme, card: &Card, cx: &mut Context<NegsApp>) -> AnyElement {
    let font = theme.ui_font(FontWeight::SEMIBOLD);
    let item = card.item();
    let missing = card.missing;
    let mut button = div()
        .id("library-open-develop")
        .w_full()
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .bg(if missing { theme.track } else { theme.fill })
        .text_color(if missing { theme.dim } else { theme.on_fill })
        .font(font)
        .text_size(px(10.0))
        .child("Open in Develop");
    if !missing {
        button =
            button
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    open_in_develop(this, item.clone(), window, cx)
                }));
    }
    button.into_any_element()
}

/// A 26 pt secondary/danger action in the inspector (`LibraryActionButton`).
fn detail_action(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    let font = theme.ui_font(FontWeight::MEDIUM);
    div()
        .id(id)
        .w_full()
        .h(px(26.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .bg(if danger {
            theme.warn.opacity(0.10)
        } else {
            theme.panel
        })
        .border_1()
        .border_color(if danger {
            theme.warn.opacity(0.35)
        } else {
            theme.line
        })
        .font(font)
        .text_size(px(9.5))
        .text_color(if danger { theme.warn } else { theme.label })
        .child(word)
}

fn reveal_button(theme: &GpuiTheme, card: &Card, cx: &mut Context<NegsApp>) -> AnyElement {
    let path = card.path.clone();
    let missing = card.missing;
    let mut button = detail_action(theme, "library-reveal", "Show in Folder", false);
    if !missing {
        button = button
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, _cx| {
                crate::reveal::show(std::slice::from_ref(&path));
            }));
    }
    button.into_any_element()
}

fn trash_button(theme: &GpuiTheme, card: &Card, cx: &mut Context<NegsApp>) -> AnyElement {
    let item = card.item();
    let missing = card.missing;
    let mut button = detail_action(theme, "library-trash", "Move to Trash…", true);
    if !missing {
        button = button
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.request_library_delete(Some(vec![item.clone()]), window, cx);
            }));
    }
    button.into_any_element()
}

// MARK: Review

// MARK: Statistics

/// The tree as the page reads it: the marks, the folder and the analysis.
fn stats_photos(app: &NegsApp) -> Vec<library_stats::Photo<'_>> {
    app.model
        .browse
        .photos()
        .iter()
        .map(|photo| library_stats::Photo {
            folder: &photo.folder,
            size: photo.file.size,
            modified_day: photo
                .file
                .modified
                .map(|time| library_stats::local_day(negs_library::cull::seconds_of(time))),
            rating: photo.rating,
            flag: photo.flag,
            missing: photo.missing,
            analysis: app.model.browse.analysis(&photo.file.path),
        })
        .collect()
}

/// The Statistics page (`LibraryStatsView`): totals, the shooting calendar,
/// cameras, lenses, culling, the library's own facts, the four histograms and
/// folders, in the Mac's order. A row opens the sheet on what it names.
fn statistics(
    app: &mut NegsApp,
    theme: &GpuiTheme,
    _width: f32,
    height: f32,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let stats = {
        let photos = stats_photos(app);
        Stats::of(
            &photos,
            app.library.stats_range,
            app.model.browse.settings(),
            library_stats::today(),
        )
    };
    let analyzing = app.model.cull.running;
    let (done, total) = (app.model.cull.done, app.model.cull.total);
    // Every row carries the page's range, as the Mac passes its date filter.
    let days = app
        .library
        .stats_range
        .date_filter(library_stats::today())
        .map(|filter| Days {
            start: filter.start,
            end: filter.end,
            title: app.library.stats_range.title().to_string(),
        });

    let head_font = theme.ui_font(FontWeight::BOLD);
    let title_font = theme.ui_font(FontWeight::BOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let ui = theme.ui_font(FontWeight::NORMAL);

    let mut range_picker = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.panel);
    for range in Range::ALL {
        let selected = app.library.stats_range == range;
        range_picker = range_picker.child(
            div()
                .id(SharedString::from(format!("stats-range-{}", range.title())))
                .px(px(9.0))
                .py(px(5.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .when(selected, |el| el.bg(theme.accent.opacity(0.18)))
                .child(
                    div()
                        .font(ui.clone())
                        .text_size(px(9.5))
                        .text_color(if selected { theme.paper } else { theme.dim })
                        .child(range.title()),
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.library.stats_range = range;
                    cx.notify();
                })),
        );
    }

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .font(head_font.clone())
                        .text_size(px(9.0))
                        .text_color(theme.accent)
                        .child("LIBRARY STATISTICS"),
                )
                .child(
                    div()
                        .font(title_font.clone())
                        .text_size(px(24.0))
                        .text_color(theme.paper)
                        .child("What you shoot"),
                )
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(10.0))
                        .text_color(theme.dim)
                        .child(format!(
                            "{} photographs · {}",
                            library_stats::count_text(stats.total),
                            stats.span
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .when(analyzing, |el| {
                    el.child(
                        div()
                            .font(note_font.clone())
                            .text_size(px(9.5))
                            .text_color(theme.dim)
                            .child(format!("{done}/{total}")),
                    )
                })
                .child(range_picker),
        );

    let kpi = |title: &'static str,
               value: usize,
               detail: String,
               tint: Hsla,
               id: &'static str,
               scope: Scope|
     -> AnyElement {
        div()
            .id(id)
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _, _window, cx| open_stats_row(this, scope.clone(), cx)),
            )
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(theme.line)
                    .bg(theme.panel)
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .font(head_font.clone())
                            .text_size(px(8.0))
                            .text_color(theme.dim)
                            .child(title),
                    )
                    .child(
                        div()
                            .font(title_font.clone())
                            .text_size(px(25.0))
                            .text_color(tint)
                            .child(library_stats::count_text(value)),
                    )
                    .child(one_line(
                        div()
                            .font(note_font.clone())
                            .text_size(px(9.0))
                            .text_color(theme.dim)
                            .child(detail),
                    )),
            )
            .into_any_element()
    };
    let rejected_detail = if stats.total == 0 {
        "—".to_string()
    } else {
        format!(
            "{} of library",
            library_stats::percent(stats.rejects as f64 / stats.total as f64)
        )
    };
    let kpis = div()
        .flex()
        .gap(px(8.0))
        .child(kpi(
            "PHOTOGRAPHS",
            stats.total,
            format!("{} analyzed", library_stats::count_text(stats.analyzed)),
            theme.paper,
            "stats-kpi-photographs",
            Scope {
                set: Some(Set::All),
                days: days.clone(),
                ..Scope::default()
            },
        ))
        .child(kpi(
            "PICKS",
            stats.picks,
            stats
                .keep_rate()
                .map(|rate| format!("{} keep rate", library_stats::percent(rate)))
                .unwrap_or_else(|| "No decisions".into()),
            theme.accent,
            "stats-kpi-picks",
            Scope {
                set: Some(Set::Picks),
                days: days.clone(),
                ..Scope::default()
            },
        ))
        .child(kpi(
            "REJECTED",
            stats.rejects,
            rejected_detail,
            theme.warn,
            "stats-kpi-rejected",
            Scope {
                set: Some(Set::Rejected),
                days: days.clone(),
                ..Scope::default()
            },
        ))
        .child(kpi(
            "UNRATED",
            stats.unrated,
            format!(
                "{} at five stars",
                library_stats::count_text(stats.five_star)
            ),
            theme.paper,
            "stats-kpi-unrated",
            Scope {
                set: Some(Set::Unrated),
                days: days.clone(),
                ..Scope::default()
            },
        ));

    // The calendar: latest 24 months until asked for all, as the Mac caps it.
    let months: Vec<&library_stats::Month> =
        if app.library.stats_all_months || stats.calendar_months.len() <= 24 {
            stats.calendar_months.iter().collect()
        } else {
            stats
                .calendar_months
                .iter()
                .skip(stats.calendar_months.len() - 24)
                .collect()
        };
    let calendar_note = if stats.calendar_months.len() > 24 && !app.library.stats_all_months {
        format!("Latest 24 of {} months", stats.calendar_months.len())
    } else {
        stats.calendar_title.to_string()
    };
    let mut grid = div().flex().flex_col().gap(px(2.0));
    let mut weekday_row = div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(div().w(px(46.0)));
    for letter in ["S", "M", "T", "W", "T", "F", "S"] {
        weekday_row = weekday_row.child(
            div().w(px(9.0)).flex().justify_center().child(
                div()
                    .font(note_font.clone())
                    .text_size(px(7.5))
                    .text_color(theme.dim)
                    .child(letter),
            ),
        );
    }
    grid = grid.child(weekday_row);
    for month in &months {
        let mut row = div().flex().items_center().gap(px(2.0)).child(
            div().w(px(46.0)).child(
                div()
                    .font(note_font.clone())
                    .text_size(px(8.5))
                    .text_color(theme.dim)
                    .child(month.label.clone()),
            ),
        );
        for cell in &month.days {
            let square = match cell {
                Some(day) if day.count > 0 => {
                    let ratio = ((1.0 + day.count as f64).ln()
                        / (1.0 + stats.calendar_max.max(1) as f64).ln())
                        as f32;
                    let scope = Scope {
                        dated: true,
                        days: Some(Days {
                            start: day.date,
                            end: day.date + 1,
                            title: library_stats::day_text(day.date),
                        }),
                        ..Scope::default()
                    };
                    div()
                        .id(SharedString::from(format!("stats-day-{}", day.date)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            open_stats_row(this, scope.clone(), cx)
                        }))
                        .child(
                            div()
                                .w(px(9.0))
                                .h(px(9.0))
                                .rounded(px(1.5))
                                .bg(theme.accent.opacity(0.25 + 0.75 * ratio)),
                        )
                        .into_any_element()
                }
                Some(_) => div()
                    .w(px(9.0))
                    .h(px(9.0))
                    .rounded(px(1.5))
                    .bg(theme.track.opacity(0.25))
                    .into_any_element(),
                None => div().w(px(9.0)).h(px(9.0)).into_any_element(),
            };
            row = row.child(square);
        }
        grid = grid.child(row);
    }
    let mut legend = div().flex().items_center().gap(px(4.0)).child(
        div()
            .font(note_font.clone())
            .text_size(px(8.0))
            .text_color(theme.dim)
            .child("Less"),
    );
    for opacity in [0.15f32, 0.35, 0.55, 0.8, 1.0] {
        legend = legend.child(
            div()
                .w(px(9.0))
                .h(px(9.0))
                .rounded(px(1.5))
                .bg(theme.accent.opacity(opacity)),
        );
    }
    legend = legend.child(
        div()
            .font(note_font.clone())
            .text_size(px(8.0))
            .text_color(theme.dim)
            .child("More"),
    );
    let calendar_body = div().flex().items_start().gap(px(18.0)).child(grid).child(
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child({
                let scope = Scope {
                    dated: true,
                    days: days.clone(),
                    ..Scope::default()
                };
                div()
                    .id("stats-calendar-total")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }))
                    .child(
                        div()
                            .font(title_font.clone())
                            .text_size(px(22.0))
                            .text_color(theme.paper)
                            .child(library_stats::count_text(stats.calendar_frames)),
                    )
            })
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(9.0))
                    .text_color(theme.dim)
                    .child(format!(
                        "photographs on {} shooting days",
                        stats.calendar_days
                    )),
            )
            .child(legend)
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(8.5))
                    .text_color(theme.dim)
                    .child("Each row is a month; each square a day."),
            ),
    );
    let mut calendar_card = stats_card(
        theme,
        "SHOOTING CALENDAR",
        Some(calendar_note),
        calendar_body.into_any_element(),
    );
    if stats.calendar_months.len() > 24 {
        let expanded = app.library.stats_all_months;
        calendar_card = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(calendar_card)
            .child(more_button(
                theme,
                "stats-months-more",
                expanded,
                stats.calendar_months.len(),
                cx,
                |this| {
                    this.library.stats_all_months = !this.library.stats_all_months;
                },
            ))
            .into_any_element();
    }

    // Cameras and lenses: seven rows each until asked for all.
    let mut cameras_body = div().flex().flex_col().gap(px(7.0));
    if stats.cameras.is_empty() {
        cameras_body =
            cameras_body.child(empty_note(theme, "Analyze frames to read camera names."));
    } else {
        for row in stats_gear_rows(
            theme,
            &stats.cameras,
            app.library.stats_all_cameras,
            7,
            false,
            days.clone(),
            cx,
        ) {
            cameras_body = cameras_body.child(row);
        }
    }
    let cameras_note =
        (!stats.cameras.is_empty()).then(|| format!("{} bodies", stats.cameras.len()));
    let mut cameras_card = stats_card(
        theme,
        "CAMERAS",
        cameras_note,
        cameras_body.into_any_element(),
    );
    if stats.cameras.len() > 7 {
        let expanded = app.library.stats_all_cameras;
        cameras_card = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(cameras_card)
            .child(more_button(
                theme,
                "stats-cameras-more",
                expanded,
                stats.cameras.len(),
                cx,
                |this| {
                    this.library.stats_all_cameras = !this.library.stats_all_cameras;
                },
            ))
            .into_any_element();
    }

    let mut lenses_body = div().flex().flex_col().gap(px(7.0));
    if stats.lenses.is_empty() {
        lenses_body = lenses_body.child(empty_note(theme, "Analyze frames to read lens names."));
    } else {
        for row in stats_gear_rows(
            theme,
            &stats.lenses,
            app.library.stats_all_lenses,
            7,
            true,
            days.clone(),
            cx,
        ) {
            lenses_body = lenses_body.child(row);
        }
    }
    if stats.lens_missing > 0 {
        lenses_body = lenses_body.child(empty_note(
            theme,
            &format!(
                "Cached frames predate lens reading. Analyze All Again to fill {}.",
                stats.lens_missing
            ),
        ));
    }
    let lenses_note = (!stats.lenses.is_empty()).then(|| format!("{} lenses", stats.lenses.len()));
    let mut lenses_card = stats_card(theme, "LENSES", lenses_note, lenses_body.into_any_element());
    if stats.lenses.len() > 7 {
        let expanded = app.library.stats_all_lenses;
        lenses_card = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(lenses_card)
            .child(more_button(
                theme,
                "stats-lenses-more",
                expanded,
                stats.lenses.len(),
                cx,
                |this| {
                    this.library.stats_all_lenses = !this.library.stats_all_lenses;
                },
            ))
            .into_any_element();
    }

    // Culling: the keep rate, the flags, how much is analyzed, and the chips.
    let mut culling_body = div().flex().flex_col().gap(px(7.0)).child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .font(title_font.clone())
                    .text_size(px(26.0))
                    .text_color(theme.accent)
                    .child(
                        stats
                            .keep_rate()
                            .map(library_stats::percent)
                            .unwrap_or_else(|| "—".into()),
                    ),
            )
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(9.5))
                    .text_color(theme.dim)
                    .child("keep rate"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(9.0))
                    .text_color(theme.dim)
                    .child(format!("{} picks · {} rejects", stats.picks, stats.rejects)),
            ),
    );
    let total = stats.total.max(1) as f32;
    culling_body = culling_body.child(
        div()
            .h(px(6.0))
            .w_full()
            .rounded(px(3.0))
            .overflow_hidden()
            .flex()
            .when(stats.picks > 0, |el| {
                el.child(
                    div()
                        .h_full()
                        .bg(theme.accent)
                        .w(relative(stats.picks as f32 / total)),
                )
            })
            .when(stats.rejects > 0, |el| {
                el.child(
                    div()
                        .h_full()
                        .bg(theme.warn)
                        .w(relative(stats.rejects as f32 / total)),
                )
            })
            .when(stats.unflagged > 0, |el| {
                el.child(
                    div()
                        .h_full()
                        .bg(theme.track.opacity(0.45))
                        .w(relative(stats.unflagged as f32 / total)),
                )
            }),
    );
    culling_body = culling_body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font(note_font.clone())
                            .text_size(px(9.0))
                            .text_color(theme.dim)
                            .child("Analyzed"),
                    )
                    .child(
                        div()
                            .font(note_font.clone())
                            .text_size(px(9.0))
                            .text_color(theme.label)
                            .child(format!("{}/{}", stats.analyzed, stats.total)),
                    ),
            )
            .child(stats_bar(
                theme,
                stats.analyzed as f64,
                stats.total.max(1) as f64,
                theme.accent.opacity(0.55),
            )),
    );
    let metric =
        |title: &'static str, value: usize, warn: bool, scope: Option<Scope>| -> AnyElement {
            let card = div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    div()
                        .w(px(4.0))
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(if warn && value > 0 {
                            theme.warn
                        } else {
                            theme.track
                        }),
                )
                .child(one_line(
                    div()
                        .font(note_font.clone())
                        .text_size(px(8.5))
                        .text_color(theme.dim)
                        .child(title),
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(9.0))
                        .text_color(if warn && value > 0 {
                            theme.warn
                        } else {
                            theme.label
                        })
                        .child(value.to_string()),
                );
            // An empty metric has nothing to open, as the Mac's rows have it.
            match scope.filter(|_| value > 0) {
                Some(scope) => div()
                    .id(SharedString::from(format!("stats-cull-{title}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }))
                    .child(card)
                    .into_any_element(),
                None => card.into_any_element(),
            }
        };
    let metrics = [
        ("Blurry", stats.blurry, true, Some(CullFilter::Blurry)),
        (
            "Exposure",
            stats.exposure_issues,
            true,
            Some(CullFilter::Exposure),
        ),
        (
            "Back focus",
            stats.back_focus,
            true,
            Some(CullFilter::BackFocus),
        ),
        (
            "Closed eyes",
            stats.closed_eyes,
            true,
            Some(CullFilter::ClosedEyes),
        ),
        (
            "In duplicate groups",
            stats.duplicates,
            false,
            Some(CullFilter::Duplicates),
        ),
        ("Five stars", stats.five_star, false, None),
    ];
    for pair in metrics.chunks(2) {
        let mut row = div().flex().gap(px(7.0));
        for (title, value, warn, cull) in pair {
            let scope = match cull {
                Some(filter) => Some(Scope {
                    cull: Some(*filter),
                    days: days.clone(),
                    ..Scope::default()
                }),
                None => Some(Scope {
                    set: Some(Set::FiveStars),
                    days: days.clone(),
                    ..Scope::default()
                }),
            };
            row = row.child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(metric(*title, *value, *warn, scope)),
            );
        }
        culling_body = culling_body.child(row);
    }
    if stats.analyzed == 0 {
        culling_body = culling_body.child(empty_note(
            theme,
            "Analyze frames to fill culling progress.",
        ));
    }
    let culling_card = stats_card(
        theme,
        "CULLING",
        Some(format!("{} of {} analyzed", stats.analyzed, stats.total)),
        culling_body.into_any_element(),
    );

    // The library's own facts.
    let fact =
        |title: &'static str, value: String, scope: Option<Scope>| -> AnyElement {
            let row = div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(88.0))
                        .font(note_font.clone())
                        .text_size(px(9.0))
                        .text_color(theme.dim)
                        .child(title),
                )
                .child(one_line(
                    div()
                        .font(note_font.clone())
                        .text_size(px(9.5))
                        .text_color(theme.label)
                        .child(value),
                ));
            // Culling has no action on Mac; every other fact opens sheet.
            match scope {
                Some(scope) => div()
                    .id(SharedString::from(format!("stats-fact-{title}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }))
                    .child(row)
                    .into_any_element(),
                None => row.into_any_element(),
            }
        };
    let every_frame = Scope {
        days: days.clone(),
        ..Scope::default()
    };
    let missing = Scope {
        set: Some(Set::Missing),
        days: days.clone(),
        ..Scope::default()
    };
    let library_body = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(fact(
            "Photographs",
            library_stats::count_text(stats.total),
            Some(every_frame.clone()),
        ))
        .child(fact(
            "On disk",
            byte_count(stats.total_bytes),
            Some(every_frame.clone()),
        ))
        .child(fact("Missing", stats.missing.to_string(), Some(missing)))
        .child(fact("Capture span", stats.span.clone(), Some(every_frame)))
        .child(fact(
            "Culling",
            if stats.analyzed == 0 {
                "Not analyzed".into()
            } else {
                format!("{} analyzed", stats.analyzed)
            },
            None,
        ))
        .child(empty_note(theme, "Disk size is the files’ current size."));
    let library_card = stats_card(
        theme,
        "LIBRARY",
        Some(format!("{} folders", stats.folder_count)),
        library_body.into_any_element(),
    );

    let focal_card = histogram_card(
        theme,
        "FOCAL LENGTH",
        Metric::Focal,
        &stats.focal_lengths,
        stats.analyzed,
        days.clone(),
        cx,
    );
    let aperture_card = histogram_card(
        theme,
        "APERTURE",
        Metric::Aperture,
        &stats.apertures,
        stats.analyzed,
        days.clone(),
        cx,
    );
    let shutter_card = histogram_card(
        theme,
        "SHUTTER",
        Metric::Shutter,
        &stats.shutters,
        stats.analyzed,
        days.clone(),
        cx,
    );
    let iso_card = histogram_card(
        theme,
        "ISO",
        Metric::Iso,
        &stats.isos,
        stats.analyzed,
        days.clone(),
        cx,
    );

    let mut folders_body = div().flex().flex_col().gap(px(4.0));
    if stats.folders.is_empty() {
        folders_body = folders_body.child(empty_note(theme, "No photographs in this range."));
    } else {
        let shown = if app.library.stats_all_folders {
            stats.folders.len()
        } else {
            stats.folders.len().min(8)
        };
        for folder in &stats.folders[..shown] {
            let scope = Scope {
                folder: Some(folder.path.clone()),
                days: days.clone(),
                ..Scope::default()
            };
            let id = format!("stats-folder-{}", folder.path);
            folders_body = folders_body.child(
                div()
                    .id(SharedString::from(id))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .py(px(2.0))
                            .child(one_line(
                                div()
                                    .font(note_font.clone())
                                    .text_size(px(9.5))
                                    .text_color(theme.label)
                                    .child(folder.name.clone()),
                            ))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .font(note_font.clone())
                                    .text_size(px(8.5))
                                    .text_color(theme.dim)
                                    .child(byte_count(folder.bytes)),
                            )
                            .child(
                                div()
                                    .font(note_font.clone())
                                    .text_size(px(9.0))
                                    .text_color(theme.paper)
                                    .child(folder.count.to_string()),
                            ),
                    ),
            );
        }
    }
    let mut folders_card = stats_card(
        theme,
        "FOLDERS",
        Some(format!("{} folders", stats.folder_count)),
        folders_body.into_any_element(),
    );
    if stats.folders.len() > 8 {
        let expanded = app.library.stats_all_folders;
        folders_card = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(folders_card)
            .child(more_button(
                theme,
                "stats-folders-more",
                expanded,
                stats.folders.len(),
                cx,
                |this| {
                    this.library.stats_all_folders = !this.library.stats_all_folders;
                },
            ))
            .into_any_element();
    }

    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .p(px(18.0))
        .max_w(px(1180.0))
        .child(header)
        .child(kpis)
        .child(calendar_card)
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(cameras_card)
                .child(lenses_card),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(culling_card)
                .child(library_card),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(focal_card)
                .child(aperture_card),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(shutter_card)
                .child(iso_card),
        )
        .child(folders_card);

    let page = div()
        .id("library-statistics")
        .flex_1()
        .min_w(px(0.0))
        .h(px(height))
        .min_h_0()
        .overflow_y_scroll()
        .bg(theme.canvas)
        .child(body);
    let sidebar_el = sidebar(app, theme, cx);
    div()
        .flex_1()
        .w_full()
        .h(px(height))
        .min_h_0()
        .flex()
        .flex_row()
        .bg(theme.canvas)
        .child(sidebar_el)
        .child(div().w(px(1.0)).h_full().flex_shrink_0().bg(theme.line))
        .child(page)
        .into_any_element()
}

/// One Statistics card: its title, an optional note, and its body.
fn stats_card(
    theme: &GpuiTheme,
    title: &'static str,
    note: Option<String>,
    body: AnyElement,
) -> AnyElement {
    let head_font = theme.ui_font(FontWeight::BOLD);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    div()
        .flex_1()
        .min_w(px(0.0))
        .p(px(14.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.panel)
        .flex()
        .flex_col()
        .gap(px(9.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .font(head_font)
                        .text_size(px(8.5))
                        .text_color(theme.dim)
                        .child(title),
                )
                .child(one_line(
                    div()
                        .font(note_font)
                        .text_size(px(8.5))
                        .text_color(theme.dim)
                        .child(note.unwrap_or_default()),
                )),
        )
        .child(body)
        .into_any_element()
}

/// A five-pixel bar: `value` of `max`, tinted.
fn stats_bar(theme: &GpuiTheme, value: f64, max: f64, tint: Hsla) -> AnyElement {
    let ratio = if max > 0.0 {
        (value / max).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    div()
        .h(px(5.0))
        .w_full()
        .rounded(px(2.5))
        .bg(theme.track.opacity(0.25))
        .child(div().h_full().rounded(px(2.5)).bg(tint).w(relative(ratio)))
        .into_any_element()
}

/// A Statistics row: the sheet shows that row's photographs, as the Mac's
/// page opens the Library on it (`openStats`).
fn open_stats_row(app: &mut NegsApp, scope: Scope, cx: &mut Context<NegsApp>) {
    app.model.browse_mut().apply_scope(scope);
    app.library.page = Page::Photos;
    app.after_model_update(cx);
    cx.notify();
}

/// Camera or lens rows: the first seven until asked for all, each opening
/// the sheet on that gear.
fn stats_gear_rows(
    theme: &GpuiTheme,
    gears: &[Gear],
    expanded: bool,
    limit: usize,
    lens: bool,
    days: Option<Days>,
    cx: &mut Context<NegsApp>,
) -> Vec<AnyElement> {
    let max = gears.iter().map(|gear| gear.count).max().unwrap_or(1);
    let shown = if expanded {
        gears
    } else {
        &gears[..gears.len().min(limit)]
    };
    shown
        .iter()
        .map(|gear| {
            let scope = Scope {
                camera: (!lens).then(|| match &gear.filter {
                    Some(name) => Camera::Named(name.clone()),
                    None => Camera::Unknown,
                }),
                lens: if lens { gear.filter.clone() } else { None },
                days: days.clone(),
                ..Scope::default()
            };
            let id = format!(
                "stats-{}-{}",
                if lens { "lens" } else { "camera" },
                gear.name
            );
            div()
                .id(SharedString::from(id))
                .cursor_pointer()
                .on_click(
                    cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }),
                )
                .child(gear_row(theme, gear, max))
                .into_any_element()
        })
        .collect()
}

/// A camera or lens row: its name, count, keep rate and bar.
fn gear_row(theme: &GpuiTheme, gear: &Gear, max: usize) -> AnyElement {
    let name_font = theme.ui_font(FontWeight::MEDIUM);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(one_line(
                    div()
                        .font(name_font)
                        .text_size(px(9.5))
                        .text_color(theme.label)
                        .child(gear.name.clone()),
                ))
                .child(div().flex_1())
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(9.0))
                        .text_color(theme.paper)
                        .child(gear.count.to_string()),
                )
                .when(gear.keep_rate().is_some(), |el| {
                    el.child(
                        div()
                            .font(note_font.clone())
                            .text_size(px(8.5))
                            .text_color(theme.dim)
                            .child(format!(
                                "{} keep",
                                library_stats::percent(gear.keep_rate().unwrap_or(0.0))
                            )),
                    )
                }),
        )
        .child(stats_bar(
            theme,
            gear.count as f64,
            max as f64,
            theme.accent,
        ))
        .into_any_element()
}

/// One histogram: its bars, and how many frames were analyzed. A bar with
/// frames opens the sheet on them.
fn histogram_card(
    theme: &GpuiTheme,
    title: &'static str,
    metric: Metric,
    buckets: &[Bucket],
    analyzed: usize,
    days: Option<Days>,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let max = buckets.iter().map(|bucket| bucket.count).max().unwrap_or(0);
    let mut body = div().flex().flex_col().gap(px(6.0));
    if max == 0 {
        body = body.child(empty_note(theme, "No metadata in this range."));
    } else {
        for (index, bucket) in buckets.iter().enumerate() {
            let bar = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(one_line(
                            div()
                                .font(note_font.clone())
                                .text_size(px(8.5))
                                .text_color(theme.label)
                                .child(bucket.label),
                        ))
                        .child(div().flex_1())
                        .child(
                            div()
                                .font(note_font.clone())
                                .text_size(px(8.5))
                                .text_color(theme.dim)
                                .child(bucket.count.to_string()),
                        ),
                )
                .child(stats_bar(
                    theme,
                    bucket.count as f64,
                    max as f64,
                    theme.accent.opacity(0.8),
                ));
            // An empty bar has nothing to open, as the Mac's page has it.
            let bar = if bucket.count == 0 {
                bar.into_any_element()
            } else {
                let scope = Scope {
                    stat: Some(StatFilter {
                        metric,
                        index,
                        title: bucket.label.to_string(),
                    }),
                    days: days.clone(),
                    ..Scope::default()
                };
                div()
                    .id(SharedString::from(format!("stats-bar-{title}-{index}")))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        open_stats_row(this, scope.clone(), cx)
                    }))
                    .child(bar)
                    .into_any_element()
            };
            body = body.child(bar);
        }
    }
    stats_card(
        theme,
        title,
        Some(format!("{analyzed} analyzed frames")),
        body.into_any_element(),
    )
}

/// A card's quiet line: what to do, or what the numbers leave out.
fn empty_note(theme: &GpuiTheme, text: &str) -> AnyElement {
    div()
        .font(theme.ui_font(FontWeight::NORMAL))
        .text_size(px(9.5))
        .text_color(theme.dim)
        .child(text.to_string())
        .into_any_element()
}

/// "Show all N" / "Show less", as the Mac's cards carry it.
fn more_button(
    theme: &GpuiTheme,
    id: &'static str,
    expanded: bool,
    total: usize,
    cx: &mut Context<NegsApp>,
    toggle: impl Fn(&mut NegsApp) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::NORMAL);
    div()
        .id(id)
        .cursor_pointer()
        .font(font)
        .text_size(px(9.0))
        .text_color(theme.accent)
        .child(if expanded {
            "Show less".to_string()
        } else {
            format!("Show all {total}")
        })
        .on_click(cx.listener(move |this, _, _window, cx| {
            toggle(this);
            cx.notify();
        }))
        .into_any_element()
}

/// Side-by-side cull pair: the current frame and the next one, with score,
/// verdicts and Pick/Maybe/Reject on each side.
fn compare_pair(
    app: &mut NegsApp,
    theme: &GpuiTheme,
    _width: f32,
    height: f32,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let cards = cards(app);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let title_font = theme.ui_font(FontWeight::BOLD);
    let current = app.model.browse.selection().current().cloned();
    let index = current
        .as_ref()
        .and_then(|item| cards.iter().position(|card| card.item() == *item))
        .unwrap_or(0);
    if cards.len() < 2 {
        return div()
            .id("library-compare-empty")
            .flex_1()
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .bg(theme.canvas)
            .child(
                div()
                    .font(note_font)
                    .text_size(px(11.0))
                    .text_color(theme.dim)
                    .child("Need two photographs to compare."),
            )
            .child(review_button(
                theme,
                "library-compare-back-empty",
                "‹ Review",
                false,
                false,
                cx,
                |this, _window, cx| {
                    this.library.page = Page::Review;
                    cx.notify();
                },
            ))
            .into_any_element();
    }
    let left = &cards[index];
    let right = &cards[(index + 1) % cards.len()];
    let left_want = Want { item: left.item(), key: None, loose: None };
    let right_want = Want { item: right.item(), key: None, loose: None };
    {
        let borrows = [&left_want, &right_want];
        app.thumbs.read(&borrows, ThumbSize::Large);
    }
    let left_thumb = app.thumbs.shown(&left_want, ThumbSize::Large);
    let right_thumb = app.thumbs.shown(&right_want, ThumbSize::Large);
    let header = div()
        .h(px(REVIEW_HEADER))
        .flex_shrink_0()
        .px(px(12.0))
        .flex()
        .items_center()
        .gap(px(9.0))
        .bg(theme.panel)
        .border_b_1()
        .border_color(theme.line)
        .child(review_button(
            theme,
            "library-compare-back",
            "‹ Review",
            false,
            false,
            cx,
            |this, _window, cx| {
                this.library.page = Page::Review;
                cx.notify();
            },
        ))
        .child(div().h(px(18.0)).w(px(1.0)).bg(theme.line))
        .child(
            div()
                .font(title_font)
                .text_size(px(9.0))
                .text_color(theme.accent)
                .child("COMPARE"),
        )
        .child(div().flex_1())
        .child(
            div()
                .font(note_font)
                .text_size(px(9.5))
                .text_color(theme.dim)
                .child(format!("{} / {}", index + 1, cards.len())),
        );
    let body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_row()
        .gap(px(1.0))
        .bg(theme.line)
        .child(compare_column(theme, left, left_thumb, "left", cx))
        .child(compare_column(theme, right, right_thumb, "right", cx));
    div()
        .id("library-compare")
        .flex_1()
        .w_full()
        .h(px(height))
        .flex()
        .flex_col()
        .bg(theme.canvas)
        .child(header)
        .child(body)
        .into_any_element()
}

fn compare_column(
    theme: &GpuiTheme,
    card: &Card,
    thumb: Option<Arc<Thumb>>,
    side: &'static str,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let name_font = theme.ui_font(FontWeight::MEDIUM);
    let item = card.item();
    let score = card
        .analysis
        .as_ref()
        .map(|analysis| (cull::quality(analysis).score * 100.0).round() as i64);
    let focus = card
        .analysis
        .as_ref()
        .and_then(|analysis| analysis.subject_focus.as_ref())
        .map(|focus| focus.verdict.clone())
        .unwrap_or_else(|| "—".into());
    let exposure = card
        .analysis
        .as_ref()
        .map(|analysis| cull::exposure_verdict(analysis, &Settings::default()).to_string())
        .unwrap_or_else(|| "—".into());
    let eyes = card
        .analysis
        .as_ref()
        .and_then(|analysis| analysis.closed_eyes.as_ref())
        .map(|eyes| if eyes.has_closed_eyes { "Closed" } else { "Open" }.to_string())
        .unwrap_or_else(|| "—".into());
    let (pick_id, maybe_id, reject_id) = if side == "left" {
        ("compare-left-pick", "compare-left-maybe", "compare-left-reject")
    } else {
        ("compare-right-pick", "compare-right-maybe", "compare-right-reject")
    };
    let item_pick = item.clone();
    let item_maybe = item.clone();
    let item_reject = item.clone();
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.canvas)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .bg(gpui::black())
                .child(match thumb {
                    Some(thumb) => painted(thumb, true),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(note_font.clone())
                        .text_size(px(10.0))
                        .text_color(theme.dim)
                        .child(card.name.clone())
                        .into_any_element(),
                }),
        )
        .child(
            div()
                .flex_shrink_0()
                .px(px(12.0))
                .py(px(10.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .bg(theme.panel)
                .child(
                    div()
                        .font(name_font)
                        .text_size(px(11.0))
                        .text_color(theme.paper)
                        .child(one_line(div().child(card.name.clone()))),
                )
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(9.5))
                        .text_color(theme.label)
                        .child(format!(
                            "Score {} · Focus {} · Exposure {} · Eyes {}",
                            score.map(|s| s.to_string()).unwrap_or_else(|| "—".into()),
                            focus,
                            exposure,
                            eyes
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(review_button(theme, pick_id, "Pick", card.flag == Some(Flag::Pick), false, cx, move |this, _w, cx| {
                            this.model.browse_mark(&[item_pick.clone()], LibraryKey::Pick);
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child(review_button(theme, maybe_id, "Maybe", card.flag == Some(Flag::Maybe), false, cx, move |this, _w, cx| {
                            this.model.browse_mark(&[item_maybe.clone()], LibraryKey::Maybe);
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child(review_button(theme, reject_id, "Reject", card.flag == Some(Flag::Reject), false, cx, move |this, _w, cx| {
                            this.model.browse_mark(&[item_reject.clone()], LibraryKey::Reject);
                            this.after_model_update(cx);
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

fn review(
    app: &mut NegsApp,
    theme: &GpuiTheme,
    width: f32,
    height: f32,
    _window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let cards = cards(app);
    let (dup_counts, scene_counts) = stack_counts(&cards);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let review_font = theme.ui_font(FontWeight::BOLD);
    let name_font = theme.ui_font(FontWeight::MEDIUM);
    let caption_font = theme.ui_font(FontWeight::MEDIUM);
    let tech_font = theme.ui_font(FontWeight::NORMAL);
    let tag_font = theme.ui_font(FontWeight::MEDIUM);
    let (note_size, review_size, name_size, caption_size, tech_size, tag_size) =
        (9.5, 9.0, 11.0, 10.5, 9.0, 9.0);

    if cards.is_empty() {
        return div()
            .id("library-review-empty")
            .flex_1()
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .bg(theme.canvas)
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child("Nothing to review here."),
            )
            .child(word_button(
                theme,
                "library-review-back-empty",
                "Library",
                false,
                cx,
                |this, window, cx| {
                    this.library.page = Page::Photos;
                    window.focus(&cx.focus_handle(), cx);
                    this.after_model_update(cx);
                    cx.notify();
                },
            ))
            .into_any_element();
    }

    let current = app.model.browse.selection().current().cloned();
    let index = current
        .as_ref()
        .and_then(|item| cards.iter().position(|card| card.item() == *item))
        .unwrap_or(0);
    let card = &cards[index];
    let item = card.item();

    // The stage's picture, and the filmstrip's frames.
    let want = Want {
        item: item.clone(),
        key: None,
        loose: None,
    };
    {
        let borrows = [&want];
        app.thumbs.read(&borrows, ThumbSize::Large);
    }
    let preview = app.thumbs.shown(&want, ThumbSize::Large);

    let span = 24usize;
    let mut from = app.library.review_from;
    if index < from {
        from = index;
    } else if index >= from + span {
        from = index + 1 - span;
    }
    app.library.review_from = from;
    let end = (from + span).min(cards.len());
    let strip_wants: Vec<Want> = cards[from..end]
        .iter()
        .map(|card| Want {
            item: card.item(),
            key: None,
            loose: None,
        })
        .collect();
    {
        let borrows: Vec<&Want> = strip_wants.iter().collect();
        app.thumbs.read(&borrows, ThumbSize::Strip);
    }

    let header = {
        div()
            .h(px(REVIEW_HEADER))
            .flex_shrink_0()
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(9.0))
            .bg(theme.panel)
            .border_b_1()
            .border_color(theme.line)
            .child(review_button(
                theme,
                "library-review-back",
                "‹ Library",
                false,
                false,
                cx,
                |this, _window, cx| {
                    this.library.page = Page::Photos;
                    this.after_model_update(cx);
                    cx.notify()
                },
            ))
            .child(div().h(px(18.0)).w(px(1.0)).bg(theme.line))
            .child(
                div()
                    .font(review_font)
                    .text_size(px(review_size))
                    .text_color(theme.accent)
                    .child("REVIEW"),
            )
            .child(
                div()
                    .font(name_font)
                    .text_size(px(name_size))
                    .text_color(theme.paper)
                    .child(one_line(div().child(card.name.clone()))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .font(note_font.clone())
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child(format!("{} / {}", index + 1, cards.len())),
            )
            .child(review_button(
                theme,
                "library-review-details",
                "Details",
                app.library.details,
                false,
                cx,
                |this, _window, cx| {
                    this.library.details = !this.library.details;
                    cx.notify()
                },
            ))
            .child(review_button(
                theme,
                "library-review-compare",
                "Compare",
                false,
                false,
                cx,
                |this, _window, cx| {
                    this.library.page = Page::Compare;
                    cx.notify()
                },
            ))
            .child(review_button(
                theme,
                "library-review-develop",
                "Develop",
                true,
                true,
                cx,
                move |this, window, cx| {
                    let item = this.model.browse.selection().current().cloned();
                    if let Some(item) = item {
                        open_in_develop(this, item, window, cx);
                    }
                },
            ))
    };

    let preview_dims = preview.as_ref().map(|thumb| (thumb.width, thumb.height));
    let face_boxes: Vec<[f64; 4]> = card
        .analysis
        .as_ref()
        .and_then(|analysis| analysis.faces.as_ref())
        .map(|faces| faces.iter().map(|face| face.bounding_box).collect())
        .unwrap_or_default();
    let stage_picture: AnyElement = if card.missing {
        div()
            .font(note_font.clone())
            .text_size(px(note_size))
            .text_color(theme.warn)
            .child("File not found")
            .into_any_element()
    } else {
        match preview {
            Some(thumb) => painted(thumb, true),
            None => div()
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child(card.name.clone())
                .into_any_element(),
        }
    };
    let accent = theme.accent;
    let face_overlay: Option<AnyElement> = if face_boxes.is_empty() {
        None
    } else {
        preview_dims.map(|(img_w, img_h)| {
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let area = contain_bounds(bounds, img_w, img_h);
                    for b in &face_boxes {
                        let x = f32::from(area.origin.x) + f32::from(area.size.width) * b[0] as f32;
                        let y = f32::from(area.origin.y)
                            + f32::from(area.size.height) * (1.0 - b[1] as f32 - b[3] as f32);
                        let w = f32::from(area.size.width) * b[2] as f32;
                        let h = f32::from(area.size.height) * b[3] as f32;
                        window.paint_quad(gpui::quad(
                            Bounds {
                                origin: point(px(x), px(y)),
                                size: size(px(w), px(h)),
                            },
                            gpui::Corners::default(),
                            gpui::transparent_black(),
                            gpui::Edges::all(px(2.0)),
                            accent,
                            gpui::BorderStyle::Solid,
                        ));
                    }
                },
            )
            .size_full()
            .into_any_element()
        })
    };
    // The step chevrons float over the stage, centred on it.
    let stage_h = (height - REVIEW_HEADER - REVIEW_STRIP).max(0.0);
    let step_top = ((stage_h - 34.0) * 0.5).max(0.0);
    let technical = technical_line(card);
    let stage = div()
        .id("library-review-stage")
        .flex_1()
        .min_h_0()
        .relative()
        .w_full()
        .bg(gpui::black())
        .child(
            div()
                .absolute()
                .left(px(54.0))
                .right(px(54.0))
                .top(px(24.0))
                .bottom(px(24.0))
                .child(
                    div()
                        .relative()
                        .size_full()
                        .child(stage_picture)
                        .children(face_overlay.map(|overlay| {
                            div().absolute().inset_0().child(overlay)
                        })),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px(14.0))
                .top(px(step_top))
                .child(review_step(theme, "library-review-prev", "‹", -1, cx)),
        )
        .child(
            div()
                .absolute()
                .right(px(14.0))
                .top(px(step_top))
                .child(review_step(theme, "library-review-next", "›", 1, cx)),
        )
        .child(
            div()
                .absolute()
                .left(px(18.0))
                .right(px(18.0))
                .bottom(px(14.0))
                .pt(px(34.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .font(caption_font)
                                .text_size(px(caption_size))
                                .text_color(theme.paper)
                                .child(one_line(div().child(card.name.clone()))),
                        )
                        .child(
                            div()
                                .font(tech_font)
                                .text_size(px(tech_size))
                                .text_color(theme.on_photo.opacity(0.62))
                                .child(one_line(div().child(technical))),
                        ),
                )
                .children(card.flag.map(|flag| {
                    let (word, ink) = match flag {
                        Flag::Pick => ("✓ Pick", theme.accent),
                        Flag::Maybe => ("? Maybe", theme.label),
                        Flag::Reject => ("✕ Reject", theme.warn),
                    };
                    div()
                        .px(px(7.0))
                        .py(px(3.0))
                        .rounded(px(9.0))
                        .bg(gpui::black().opacity(0.45))
                        .font(tag_font.clone())
                        .text_size(px(tag_size))
                        .text_color(ink)
                        .child(word)
                })),
        );

    let rail = if app.library.details && width >= REVIEW_NARROW {
        Some(
            div()
                .w(px(INSPECTOR_WIDTH))
                .h_full()
                .flex_shrink_0()
                .bg(theme.panel)
                .border_l_1()
                .border_color(theme.line)
                .px(px(14.0))
                .pt(px(14.0))
                .overflow_hidden()
                .child(details(
                    theme,
                    card,
                    true,
                    app.model.browse.settings(),
                    app.model.cull_scene_rank(&card.path),
                    cx,
                )),
        )
    } else {
        None
    };

    let mut strip = div()
        .h(px(REVIEW_STRIP))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(10.0))
        .bg(theme.panel)
        .border_t_1()
        .border_color(theme.line);
    for (offset, candidate) in cards[from..end].iter().enumerate() {
        let candidate_index = from + offset;
        let thumb = app.thumbs.shown(&strip_wants[offset], ThumbSize::Strip);
        let chosen = candidate.item();
        let is_current = candidate_index == index;
        let score = candidate
            .analysis
            .as_ref()
            .map(|analysis| (cull::quality(analysis).score * 100.0).round() as i64);
        let dup_stack = candidate
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.duplicate_group_id.as_ref())
            .and_then(|group| dup_counts.get(group).copied())
            .filter(|count| *count > 1);
        let scene_stack = candidate
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.scene_group_id.as_ref())
            .and_then(|group| scene_counts.get(group).copied())
            .filter(|count| *count > 1);
        let badge = |word: String| {
            div()
                .px(px(3.0))
                .rounded(px(4.0))
                .bg(theme.badge_bg)
                .font(tag_font.clone())
                .text_size(px(7.0))
                .text_color(theme.paper)
                .child(word)
        };
        strip = strip.child(
            div()
                .id(SharedString::from(format!(
                    "library-review-frame-{candidate_index}"
                )))
                .relative()
                .w(px(66.0))
                .h(px(46.0))
                .flex_shrink_0()
                .rounded(px(3.5))
                .overflow_hidden()
                .border(px(if is_current { 1.6 } else { 0.7 }))
                .border_color(if is_current {
                    theme.paper
                } else {
                    theme.line.opacity(0.55)
                })
                .cursor_pointer()
                .when(candidate.flag == Some(Flag::Reject), |el| el.opacity(0.48))
                .child(match thumb {
                    Some(thumb) => painted(thumb, false),
                    None => div().into_any_element(),
                })
                .children(score.map(|score| {
                    div()
                        .absolute()
                        .left(px(3.0))
                        .bottom(px(2.0))
                        .child(badge(score.to_string()))
                }))
                .children(dup_stack.map(|count| {
                    div()
                        .absolute()
                        .right(px(3.0))
                        .top(px(2.0))
                        .child(badge(format!("⧉{count}")))
                }))
                .children(scene_stack.map(|count| {
                    div()
                        .absolute()
                        .right(px(3.0))
                        .bottom(px(2.0))
                        .child(badge(format!("▦{count}")))
                }))
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.model.browse_mut().selection_mut().select(&chosen);
                    this.after_model_update(cx);
                    cx.notify();
                })),
        );
    }

    div()
        .id("library-review")
        .flex_1()
        .w_full()
        .h(px(height))
        .flex()
        .flex_col()
        .bg(theme.canvas)
        .child(header)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .child(stage)
                .children(rail),
        )
        .child(strip)
        .into_any_element()
}

/// Dimensions · size · type, the line under a photograph (`libraryAssetTechnicalLine`).
fn technical_line(card: &Card) -> String {
    let kind = card
        .path
        .extension()
        .map(|ext| ext.to_string_lossy().to_uppercase())
        .unwrap_or_default();
    match (card.size.map(byte_count), kind.is_empty()) {
        (Some(bytes), false) => format!("{bytes}  ·  {kind}"),
        (Some(bytes), true) => bytes,
        (None, false) => kind,
        (None, true) => String::new(),
    }
}

/// A 28 pt card button in the Review header (`LibraryReviewPage`'s).
fn review_button(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    active: bool,
    filled: bool,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::MEDIUM);
    div()
        .id(id)
        .h(px(28.0))
        .px(px(9.0))
        .flex()
        .items_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(if filled {
            theme.fill
        } else if active {
            theme.accent.opacity(0.4)
        } else {
            theme.line
        })
        .bg(if filled {
            theme.fill
        } else if active {
            theme.subtle_active
        } else {
            theme.panel
        })
        .font(font)
        .text_size(px(10.0))
        .text_color(if filled {
            theme.on_fill
        } else if active {
            theme.accent
        } else {
            theme.label
        })
        .cursor_pointer()
        .child(word)
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// A 34 pt round chevron over the Review stage.
fn review_step(
    theme: &GpuiTheme,
    id: &'static str,
    word: &'static str,
    offset: isize,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let font = theme.ui_font(FontWeight::SEMIBOLD);
    let size = 12.0;
    div()
        .id(id)
        .w(px(34.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(17.0))
        .border_1()
        .border_color(gpui::white().opacity(0.18))
        .bg(gpui::black().opacity(0.42))
        .font(font)
        .text_size(px(size))
        .text_color(gpui::white().opacity(0.86))
        .cursor_pointer()
        .child(word)
        .on_click(cx.listener(move |this, _, window, cx| step_review(this, offset, window, cx)))
        .into_any_element()
}

// MARK: Actions

impl NegsApp {
    /// The one album-name flow: the heading, the add menu and File use it.
    pub fn begin_new_album(&mut self, cx: &mut Context<Self>) {
        self.library.new_album = true;
        self.library.new_folder = Some(crate::widgets::text_input::InlineTextState::new(
            cx.focus_handle(),
            "",
        ));
        cx.notify();
    }

    /// First run: unpack the samples into app data, add them to the catalog
    /// and open the first in Develop. The Library keeps them for later.
    pub fn open_sample_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = match crate::samples::install() {
            Ok(folder) => folder,
            Err(error) => {
                self.library.report = Some(error);
                cx.notify();
                return;
            }
        };
        if let Err(error) = self.model.library_adopt_folder(&folder) {
            self.library.report = Some(error);
            cx.notify();
            return;
        }
        let first = self.model.browse.shown().first().map(|photo| photo.item());
        self.after_model_update(cx);
        if let Some(item) = first {
            open_in_develop(self, item, window, cx);
        } else {
            self.library.report = Some("The sample library has no photographs.".into());
            cx.notify();
        }
    }

    /// Lists photographs in album or folder rail shows. Files stay put; catalog
    /// only names them.
    pub fn import_into_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.model.browse.has_catalog() {
            self.library.report = Some("Make an album to import into.".into());
            cx.notify();
            return;
        }
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(SharedString::from("Import Photos")),
        });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = receiver.await else { return };
            match answer {
                Ok(Some(paths)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.library.report = app
                            .model
                            .library_import(&paths)
                            .map(|report| report.summary());
                        app.after_model_update(cx);
                        cx.notify();
                    });
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = this.update(cx, |app, cx| {
                        app.library.report = Some(format!("The photo picker failed: {error}"));
                        cx.notify();
                    });
                }
            }
        })
        .detach();
        let _ = window;
    }

    /// Photo › Move to Trash… in the Library: asks first, then moves every
    /// chosen photograph and its sidecar to the bin as one undo step.
    pub fn request_library_delete(
        &mut self,
        items: Option<Vec<Item>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = items.unwrap_or_else(|| self.model.browse.targets());
        let Some((plan, question, permanent)) = self.model.browse_delete_question(&items) else {
            return;
        };
        let alert = Alert::new(
            question.message.clone(),
            Some(&question.information),
            vec![
                Button::destructive(&question.button),
                Button::cancel("Cancel"),
            ],
        );
        let answer = self.ask(alert, cx);
        cx.spawn(async move |this, cx| {
            if answer.recv().await.is_ok_and(|answer| answer.button == 0) {
                let _ = this.update(cx, |app, cx| {
                    app.library.report = app.model.browse_delete(plan, permanent).err();
                    app.after_model_update(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        let _ = window;
    }
}

/// Opens the photograph in Develop, leaving the Library (`openPhoto`).
pub fn open_in_develop(
    app: &mut NegsApp,
    item: Item,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    if !app.model.library_open(item) {
        return;
    }
    app.show_workspace(Workspace::Develop, window, cx);
    app.after_model_update(cx);
    cx.notify();
}

/// Review (R, the rail, the View menu): the current photograph first in the
/// filtered set, with its details rail.
pub(crate) fn begin_review(app: &mut NegsApp, window: &mut Window, cx: &mut Context<NegsApp>) {
    if app.model.browse.visible_count() == 0 {
        return;
    }
    app.library.page = Page::Review;
    app.library.details = true;
    if let Some(first) = app.model.browse.shown().first().map(|photo| photo.item()) {
        if app.model.browse.selection().current().is_none() {
            app.model.browse_mut().selection_mut().select(&first);
        }
    }
    window.focus(&cx.focus_handle(), cx);
    cx.notify();
}

/// ← and → in Review, wrapping at the ends (`stepReview`).
fn step_review(app: &mut NegsApp, offset: isize, _window: &mut Window, cx: &mut Context<NegsApp>) {
    let order: Vec<Item> = app
        .model
        .browse
        .shown()
        .iter()
        .map(|photo| photo.item())
        .collect();
    if order.is_empty() {
        return;
    }
    let index = app
        .model
        .browse
        .selection()
        .current()
        .and_then(|current| order.iter().position(|item| item == current))
        .unwrap_or(0);
    let next = (index as isize + offset).rem_euclid(order.len() as isize) as usize;
    let item = order[next].clone();
    app.model.browse_mut().selection_mut().select(&item);
    app.after_model_update(cx);
    cx.notify();
}

/// ← → ↑ ↓ on the sheet, `extend` keeping the selection a range.
fn step_selection(app: &mut NegsApp, offset: isize, extend: bool, cx: &mut Context<NegsApp>) {
    let order: Vec<Item> = app
        .model
        .browse
        .shown()
        .iter()
        .map(|photo| photo.item())
        .collect();
    if order.is_empty() {
        return;
    }
    let index = app
        .model
        .browse
        .selection()
        .current()
        .and_then(|current| order.iter().position(|item| item == current))
        .unwrap_or(0);
    let next = (index as isize + offset).clamp(0, order.len() as isize - 1) as usize;
    let item = order[next].clone();
    if extend {
        app.model
            .browse_mut()
            .selection_mut()
            .extend_to(&item, &order);
    } else {
        app.model.browse_mut().selection_mut().select(&item);
    }
    // Keep it in view.
    if let Some(frame) = app.library.layout.frames.get(next) {
        let viewport = app.library.viewport;
        if frame.y < app.library.scroll {
            app.library.scroll = frame.y;
        } else if frame.y + frame.h > app.library.scroll + viewport {
            app.library.scroll = frame.y + frame.h - viewport;
        }
    }
    app.library.review_from = next.saturating_sub(4);
    app.after_model_update(cx);
    cx.notify();
}

/// The Library's own keys, by page. Anything with a modifier beyond Shift
/// belongs to the menus.
pub fn key(
    app: &mut NegsApp,
    event: &gpui::KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> bool {
    let modifiers = &event.keystroke.modifiers;
    if modifiers.platform || modifiers.control || modifiers.alt {
        return false;
    }
    let key = event.keystroke.key.as_str();
    match app.library.page {
        Page::Compare => match key {
            "escape" | "g" => {
                app.library.page = Page::Review;
                window.focus(&cx.focus_handle(), cx);
                cx.notify();
                true
            }
            _ => false,
        },
        Page::Review => match key {
            "escape" | "g" => {
                app.library.page = Page::Photos;
                window.focus(&cx.focus_handle(), cx);
                cx.notify();
                true
            }
            "left" | "right" => {
                let step: isize = if key == "left" { -1 } else { 1 };
                step_review(app, step, window, cx);
                true
            }
            "return" | "enter" | "space" => {
                let Some(item) = app.model.browse.selection().current().cloned() else {
                    return false;
                };
                open_in_develop(app, item, window, cx);
                true
            }
            "delete" | "backspace" => {
                if app
                    .model
                    .browse
                    .selection()
                    .current()
                    .and_then(|item| {
                        app.model
                            .browse
                            .photos()
                            .iter()
                            .find(|photo| photo.file.path == item.photo)
                    })
                    .is_some_and(|photo| photo.missing)
                {
                    return false;
                }
                app.request_library_delete(None, window, cx);
                true
            }
            _ => false,
        },
        // Statistics reads only: Escape returns to the sheet.
        Page::Statistics => match key {
            "escape" => {
                app.library.page = Page::Photos;
                window.focus(&cx.focus_handle(), cx);
                cx.notify();
                true
            }
            _ => false,
        },
        Page::Photos => match key {
            "r" if !modifiers.shift => {
                begin_review(app, window, cx);
                true
            }
            "escape" => {
                if app.model.browse.chips().is_empty()
                    && app.model.browse.review_filters().is_empty()
                {
                    return false;
                }
                app.model.browse_mut().clear_filters();
                app.library.search.sync_external("");
                app.after_model_update(cx);
                cx.notify();
                true
            }
            "left" | "right" => {
                let step: isize = if key == "left" { -1 } else { 1 };
                step_selection(app, step, modifiers.shift, cx);
                true
            }
            "up" | "down" => {
                let columns = app.library.layout.columns.max(1) as isize;
                let step = if key == "up" { -columns } else { columns };
                step_selection(app, step, modifiers.shift, cx);
                true
            }
            "return" | "enter" | "space" => {
                let Some(item) = app.model.browse.selection().current().cloned() else {
                    return false;
                };
                open_in_develop(app, item, window, cx);
                true
            }
            "delete" | "backspace" => {
                app.request_library_delete(None, window, cx);
                true
            }
            _ => false,
        },
    }
}

// MARK: Painting

/// A thumbnail filling its frame (cover) or fitted inside it (contain).
fn painted(thumb: Arc<Thumb>, contain: bool) -> AnyElement {
    let (width, height) = (thumb.width, thumb.height);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let area = if contain {
                contain_bounds(bounds, width, height)
            } else {
                cover_bounds(bounds, width, height)
            };
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let _ = window.paint_image(
                    area,
                    area,
                    Default::default(),
                    thumb.image().clone(),
                    0,
                    false,
                );
            });
        },
    )
    .size_full()
    .into_any_element()
}

/// The image's box inside `frame`, its shape kept (`scaledToFit`).
fn contain_bounds(frame: Bounds<Pixels>, img_w: u32, img_h: u32) -> Bounds<Pixels> {
    let fw = f32::from(frame.size.width);
    let fh = f32::from(frame.size.height);
    if fw <= 0.0 || fh <= 0.0 || img_w == 0 || img_h == 0 {
        return frame;
    }
    let scale = (fw / img_w as f32).min(fh / img_h as f32);
    let draw_w = img_w as f32 * scale;
    let draw_h = img_h as f32 * scale;
    Bounds {
        origin: point(
            px(f32::from(frame.origin.x) + (fw - draw_w) * 0.5),
            px(f32::from(frame.origin.y) + (fh - draw_h) * 0.5),
        ),
        size: size(px(draw_w), px(draw_h)),
    }
}
