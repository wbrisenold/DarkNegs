//! Complete Prep / Lab / Output Inspector driven directly from
//! `negs_app::inspector_view::InspectorView`.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, BorderStyle, Bounds, Context, Corners, Edges, Focusable, FontWeight, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathPromptOptions,
    Pixels, ScrollDelta, ScrollEvent, ScrollHandle, SharedString, TextRun, Window, canvas, div,
    fill, point, prelude::*, px, quad, size,
};
use negs_app::border::BorderColor;
use negs_app::edits::{self, MoreAction, Tab};
use negs_app::inspector_view::{
    self, EditChoice, Effect, Expanded, InspectorUi, InspectorView, Kind, NegativeAction,
    RowAction, RowId, RowView, SliderValue, Track, When, schema,
};
use negs_app::masks::{MaskField, MaskSource, PromptMode, PromptPolarity, RangeParam};
use negs_app::model::{Model, Pane, dirty};
use negs_app::negative::Pick;
use negs_app::overlay::Overlay;
use negs_app::session::SCOPE_HEIGHTS;
use negs_app::state;
use negs_app::theme::DISABLED_OPACITY;

use crate::NegsApp;
use crate::marks_gpui::{paint_highlighter, paint_pencil};
use crate::theme_gpui::{GpuiTheme, scale, tab_tracking};
use crate::widgets::color_filter::render_color_filter;
use crate::widgets::controls::{
    BORDER_COLOR_PRESETS, GUTTER, border_color_hsla, render_actions_row, render_balance_print_row,
    render_border_styles_row, render_choice_row, render_color_row, render_edit_dot,
    render_flat_field_row, render_group_header, render_longest_side_row, render_more_row,
    render_note_row, render_outlined_button, render_photograph_row, render_section_header,
    render_tick_box, render_toggle_row, render_word_button,
};
use crate::widgets::scopes::{
    ScopeHeightDrag, ScopesCache, mode_from_pref, mode_pref, render_scopes, scopes_total_height,
};
use crate::widgets::slider::{SliderCallbacks, SliderDrag, render_ink_slider};
use crate::widgets::text_input::{
    InlineTextState, TextInputOutcome, TextInputStyle, parse_number, parse_pixels,
    render_text_input,
};
use crate::widgets::tone_graph::{ToneGraphState, render_tone_graph};

pub const INSPECTOR_MIN_WIDTH: f32 = 380.0;
pub const INSPECTOR_MAX_WIDTH: f32 = 440.0;
pub const CANVAS_MIN_WIDTH: f32 = 640.0;
/// The Mac's first inspector frame (`EditorWindowController`): 400, held
/// between 380 and 440.
pub const INSPECTOR_DEFAULT_WIDTH: f32 = 404.0;
pub const PANE_HEADER_HEIGHT: f32 = 42.0;
pub const TAB_ROW_HEIGHT: f32 = 50.0;

/// Y coordinate (column-local DIPs) where the Tab Edits popover anchors directly
/// beneath the `Prep · Lab · Output` tab bar (`L17`).
pub fn tab_edits_anchor_y(scope_height: f64) -> f32 {
    PANE_HEADER_HEIGHT + scopes_total_height(scope_height) + TAB_ROW_HEIGHT + 4.0
}

/// Returns true when `row_id` belongs inside an indented `RevealedRows` group
/// with a `1 px` `track` vertical rule (`L21`, matching `Inspector.swift:244-254`).
pub fn is_revealed_row(row_id: RowId) -> bool {
    schema::rows().get(row_id).is_some_and(|r| {
        matches!(
            r.when,
            When::CustomWhiteBalance
                | When::MeterAuto
                | When::CustomFormat
                | When::LongestSide
                | When::AssumeInput
                | When::ManualInput
        )
    })
}

/// Returns true when a `Kind::Group` header draws a `1 px` `line` divider above it (`L19`).
pub fn group_is_ruled(prev_visible_kind: Option<Kind>) -> bool {
    match prev_visible_kind {
        None | Some(Kind::Section(_)) => false,
        Some(Kind::Footer(text)) if text.starts_with("Your negative is read") => false,
        _ => true,
    }
}

/// Clamps the resizable inspector column width (`340..=440 DIP`, `L6`),
/// leaving at least `CANVAS_MIN_WIDTH` for the canvas whenever the window can.
pub fn clamp_inspector_width(desired: f32, viewport_w: f32) -> f32 {
    let max_for_window = (viewport_w - CANVAS_MIN_WIDTH).max(INSPECTOR_MIN_WIDTH);
    desired
        .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
        .min(max_for_window)
}

#[derive(Clone, Debug)]
pub struct OpenChoice {
    pub row_id: RowId,
    pub anchor_y: f32,
}

pub struct OpenColorPicker {
    pub line: bool,
    pub current: BorderColor,
    pub hex_input: InlineTextState,
    pub hex_error: bool,
}

/// All interactive UI state for the right-hand Inspector column.
#[derive(Clone, Copy, Debug)]
pub struct MaskRangeDrag {
    pub kind: u8,
    /// 0 low handle, 1 high handle, 2 body.
    pub part: u8,
    pub press_x: f32,
    pub start_low: f32,
    pub start_high: f32,
}

pub struct InspectorState {
    pub scroll_handle: ScrollHandle,
    pub scope_height: f64,
    pub scopes_cache: ScopesCache,
    pub tone_graph: ToneGraphState,
    pub active_slider_drag: Option<SliderDrag>,
    pub hovered_slider: Option<RowId>,
    pub active_scope_drag: Option<ScopeHeightDrag>,
    pub slider_bounds: HashMap<RowId, Bounds<Pixels>>,
    pub editing_slider: Option<(RowId, InlineTextState)>,
    pub longest_side_input: InlineTextState,
    pub longest_side_synced: String,
    pub open_choice: Option<OpenChoice>,
    pub open_tab_edits: Option<Tab>,
    pub open_color_picker: Option<OpenColorPicker>,
    /// The global reset's keep groups and saved baseline.
    pub open_reset_options: bool,
    /// The RAW white-balance pad's bounds while it is on screen.
    pub wb_bounds: Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>,
    /// True while the RAW pad is being dragged.
    pub wb_dragging: bool,
    /// True while the eyedropper waits for a click on the photograph.
    pub wb_picking: bool,
    /// The Masks tab's two range bars: track bounds and the handle being dragged.
    pub mask_luma_bounds: Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>,
    pub mask_hue_bounds: Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>,
    pub mask_range_drag: Option<MaskRangeDrag>,
    pub mask_range_focus: gpui::FocusHandle,
    /// Handle the arrow keys move: (kind, 0 low or 1 high).
    pub mask_range_focus_part: Option<(u8, u8)>,
    /// Four numeric fields: luma low/high, hue low/high.
    pub mask_range_fields: std::cell::RefCell<[InlineTextState; 4]>,
    pub mask_range_synced: std::cell::RefCell<[String; 4]>,
}

impl InspectorState {
    pub fn new(initial_scope_height: f64, cx: &mut Context<NegsApp>) -> Self {
        let clamped = initial_scope_height.clamp(SCOPE_HEIGHTS.0, SCOPE_HEIGHTS.1);
        Self {
            scroll_handle: ScrollHandle::new(),
            scope_height: clamped,
            scopes_cache: ScopesCache::default(),
            tone_graph: ToneGraphState::default(),
            active_slider_drag: None,
            hovered_slider: None,
            active_scope_drag: None,
            slider_bounds: HashMap::new(),
            editing_slider: None,
            longest_side_input: InlineTextState::new(cx.focus_handle(), ""),
            longest_side_synced: String::new(),
            open_choice: None,
            open_tab_edits: None,
            open_color_picker: None,
            open_reset_options: false,
            wb_bounds: Rc::new(std::cell::RefCell::new(None)),
            wb_dragging: false,
            wb_picking: false,
            mask_luma_bounds: Rc::new(std::cell::RefCell::new(None)),
            mask_hue_bounds: Rc::new(std::cell::RefCell::new(None)),
            mask_range_drag: None,
            mask_range_focus: cx.focus_handle(),
            mask_range_focus_part: None,
            mask_range_fields: std::cell::RefCell::new([
                InlineTextState::new(cx.focus_handle(), "0.0"),
                InlineTextState::new(cx.focus_handle(), "100.0"),
                InlineTextState::new(cx.focus_handle(), "0.0"),
                InlineTextState::new(cx.focus_handle(), "360.0"),
            ]),
            mask_range_synced: std::cell::RefCell::new(Default::default()),
        }
    }

    pub fn has_active_drag(&self) -> bool {
        self.active_slider_drag.is_some()
            || self.active_scope_drag.is_some()
            || self.tone_graph.is_dragging()
            || self.wb_dragging
            || self.mask_range_drag.is_some()
    }

    pub fn close_popovers(&mut self) {
        self.open_choice = None;
        self.open_tab_edits = None;
        self.open_color_picker = None;
        self.open_reset_options = false;
    }

    pub fn set_track_bounds(&mut self, row_id: RowId, bounds: Bounds<Pixels>) {
        self.slider_bounds.insert(row_id, bounds);
    }
}

/// Constructs the current `InspectorUi` snapshot from `model.prefs`.
pub fn inspector_ui(model: &Model) -> InspectorUi<'_> {
    InspectorUi {
        tab: Tab::from_title(model.prefs.tab()),
        expanded: Expanded::Titles(&model.prefs.expanded_adjustments),
        decimal: '.',
    }
}

/// Builds a fresh `InspectorView` directly from `model`.
pub fn build_inspector_view(model: &Model) -> InspectorView {
    let facts = model.inspector_facts();
    let ui = inspector_ui(model);
    inspector_view::build(&facts, &ui)
}

/// The tab bar's tabs in the saved order (`inspectorTabOrder`), then the
/// rest.
pub fn drawn_tabs(model: &Model) -> Vec<Tab> {
    inspector_view::tab_order(&model.prefs.inspector_tab_order)
}

/// The rows the inspector draws for its tab, in the saved sections order
/// (`inspectorBlockOrder`): ids into `view.rows`.
pub fn drawn_rows(model: &Model, view: &InspectorView) -> Vec<RowId> {
    inspector_view::arrange(schema::rows(), &model.prefs.inspector_block_order, view.tab)
        .into_iter()
        .filter(|id| view.rows.get(*id).is_some_and(|row| row.visible))
        .collect()
}

/// Applies one `Effect` to `model`. Returns `Some(effect)` when the effect
/// requires a UI dialog/popover (`ChooseLightFrame` or `ChooseBorderColor`).
pub fn apply_model_effect(model: &mut Model, effect: Effect) -> Option<Effect> {
    match effect {
        Effect::Set(path, value) => model.set(path, value),
        Effect::SetFilterShift(path, value) => model.set_filter_shift(path, value),
        Effect::ResetValue(path) => model.reset_value(path),
        Effect::ResetFilterShift(path) => model.reset_filter_shift(path),
        Effect::ResetFilterShiftAfterClick(path) => model.reset_filter_shift_after_click(path),
        Effect::SetExposureOffset(value) => model.set_exposure_offset(value),
        Effect::ResetExposureOffset => model.reset_exposure_offset(),
        Effect::SetBorderPercent(field, value) => model.set_border_percent(field, value),
        Effect::Border(change, undo) => model.set_border(|b| change.apply(b), undo),
        Effect::BeginInteraction => model.begin_interaction(),
        Effect::EndInteraction(undo) => model.end_interaction(undo),
        Effect::SetMatchesBrightness(on) => model.set_matches_brightness(on),
        Effect::SwitchColorFilter(on) => model.switch_color_filter(on),
        Effect::ChooseFilmFormat(format) => model.choose_film_format(format),
        Effect::ChoosePreviewSpace(space) => model.choose_preview_space(space),
        Effect::ChooseHueFamily(family) => {
            model.prefs.hue_family = family.into();
            model.prefs.save();
            model.dirty |= dirty::INSPECTOR;
        }
        Effect::ChooseImageSize(mode) => model.choose_image_size(mode),
        Effect::SetFilterLink(link) => model.set_filter_link(link),
        Effect::BalancePrint => model.balance_print(),
        Effect::ClearFlatField => model.clear_flat_field(),
        Effect::Negative(action) => match action {
            NegativeAction::FindAgain => model.redetect_negative_base(),
            NegativeAction::Pick(Pick::Base) => model.begin_negative_pick(Pick::Base),
            NegativeAction::CropToPicture => model.crop_to_picture(),
            NegativeAction::AutoPrint => model.auto_print_negative(),
            NegativeAction::Pick(Pick::Neutral) => model.begin_negative_pick(Pick::Neutral),
            NegativeAction::UseForRoll => model.use_negative_for_roll(),
            NegativeAction::RollFiltration => model.use_roll_filtration(),
        },
        Effect::ToneGraphChannel(channel) => {
            model.prefs.tone_graph_channel = channel.into();
            model.prefs.save();
            model.dirty |= dirty::INSPECTOR;
        }
        Effect::SetExpanded(title, open) => {
            model.prefs.set_expanded(title, open);
            model.prefs.save();
            model.dirty |= dirty::STRUCTURE;
        }
        Effect::More(action) => {
            let prefs = &mut model.prefs;
            match action {
                MoreAction::Reveal(key) => prefs.set_revealed(&key, true),
                MoreAction::Conceal(key) => prefs.set_revealed(&key, false),
                MoreAction::ShowFewer => prefs.lab_all_controls = false,
            }
            prefs.save();
            model.dirty |= dirty::STRUCTURE | dirty::INSPECTOR;
        }
        Effect::ShowBacklight => {
            model.negative.backlight_shown = true;
            model.dirty |= dirty::STRUCTURE | dirty::INSPECTOR;
        }
        Effect::ResetEdits(targets, undo) => model.reset_edits(&targets, undo),
        dialog @ (Effect::ChooseLightFrame | Effect::ChooseBorderColor { .. }) => {
            return Some(dialog);
        }
    }
    None
}

/// Applies all `Effect`s produced by `inspector_view::dispatch` or `edit_list`,
/// opening native path pickers or inline popovers where needed.
pub fn apply_effects(
    app: &mut NegsApp,
    effects: Vec<Effect>,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    for effect in effects {
        let Some(dialog) = apply_model_effect(&mut app.model, effect) else {
            continue;
        };
        match dialog {
            Effect::ChooseLightFrame => {
                let receiver = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(SharedString::from("Choose Light Frame")),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = receiver.await {
                        if let Some(light) = paths.into_iter().next() {
                            let _ = this.update(cx, |app, cx| {
                                app.model.choose_flat_field(&light);
                                app.after_model_update(cx);
                                cx.notify();
                            });
                        }
                    }
                })
                .detach();
            }
            Effect::ChooseBorderColor { line, current } => {
                app.inspector.close_popovers();
                let mut hex_input = InlineTextState::new(cx.focus_handle(), current.hex());
                hex_input.begin(current.hex(), false);
                let focus = hex_input.focus_handle.clone();
                app.inspector.open_color_picker = Some(OpenColorPicker {
                    line,
                    current,
                    hex_input,
                    hex_error: false,
                });
                window.focus(&focus, cx);
            }
            _ => {}
        }
    }
    app.after_model_update(cx);
    cx.notify();
}

/// Dispatches a `RowAction` through `negs_app::inspector_view::dispatch` and applies its effects.
pub fn dispatch_row(
    app: &mut NegsApp,
    row_id: RowId,
    action: RowAction,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    if retouch_row(row_id) {
        apply_retouch_row(app, row_id, action, cx);
        return;
    }
    if mask_row(row_id) {
        apply_mask_row(app, row_id, action);
        app.after_model_update(cx);
        cx.notify();
        return;
    }
    let effects = {
        let facts = app.model.inspector_facts();
        let ui = inspector_ui(&app.model);
        inspector_view::dispatch(&facts, &ui, row_id, action)
    };
    apply_effects(app, effects, window, cx);
}

/// Window-level mouse-move handler supporting active slider, scope height, and tone graph drags.
pub fn handle_root_mouse_move(
    app: &mut NegsApp,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> bool {
    if let Some(drag) = app.inspector.active_slider_drag.as_mut() {
        let pos = drag.position_for_x(f32::from(event.position.x));
        if drag.last_position != Some(pos) {
            drag.last_position = Some(pos);
            let row_id = drag.row_id;
            dispatch_row(app, row_id, RowAction::Track(pos, Track::Drag), window, cx);
        }
        return true;
    }

    if let Some(drag) = app.inspector.active_scope_drag {
        let next = drag.height_for_y(f32::from(event.position.y));
        if (next - app.inspector.scope_height).abs() > 0.5 {
            app.inspector.scope_height = next;
            cx.notify();
        }
        return true;
    }

    if app.inspector.tone_graph.is_dragging() {
        let changed =
            app.inspector
                .tone_graph
                .handle_mouse_move(&mut app.model, event.position, true);
        if changed {
            app.after_model_update(cx);
            cx.notify();
        }
        return true;
    }

    false
}

/// Window-level mouse-up handler finalizing active slider, scope height, or tone graph drags.
pub fn handle_root_mouse_up(
    app: &mut NegsApp,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> bool {
    if let Some(drag) = app.inspector.active_slider_drag.take() {
        let pos = drag.last_position.unwrap_or(0);
        dispatch_row(
            app,
            drag.row_id,
            RowAction::Track(pos, Track::End),
            window,
            cx,
        );
        // The gesture is over: its edit reaches the sidecar now.
        let _ = app.model.library_flush();
        return true;
    }

    if app.inspector.active_scope_drag.take().is_some() {
        let h = app.inspector.scope_height;
        if (app.model.prefs.scope_height - h).abs() > 0.5 {
            app.model.prefs.scope_height = h;
            app.model.prefs.save();
        }
        cx.notify();
        return true;
    }

    if app.inspector.tone_graph.handle_mouse_up(&mut app.model) {
        app.after_model_update(cx);
        cx.notify();
        return true;
    }

    false
}

fn commit_longest_side(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let text = app.inspector.longest_side_input.text().to_string();
    let pixels = parse_pixels(&text);
    let current = state::size_target(&app.model.state.params);
    if current == Some(pixels) && app.model.size_error.is_none() {
        return;
    }
    let _ = app.model.set_longest_side(pixels);
    app.after_model_update(cx);
    cx.notify();
}

fn begin_slider_edit(
    app: &mut NegsApp,
    row_id: RowId,
    initial: String,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    app.inspector.close_popovers();
    let mut state = InlineTextState::new(cx.focus_handle(), initial.clone());
    state.begin(initial, true);
    let focus = state.focus_handle.clone();
    app.inspector.editing_slider = Some((row_id, state));
    window.focus(&focus, cx);
    cx.notify();
}

fn handle_slider_edit_key(
    app: &mut NegsApp,
    row_id: RowId,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    let Some((editing_id, ref mut state)) = app.inspector.editing_slider else {
        return;
    };
    if editing_id != row_id {
        return;
    }
    let outcome = state.handle_key_event(event, cx);
    match outcome {
        TextInputOutcome::Commit(text) => {
            app.inspector.editing_slider = None;
            window.focus(&app.focus_handle(cx), cx);
            if let Some(value) = parse_number(&text) {
                dispatch_row(app, row_id, RowAction::Set(value), window, cx);
            } else {
                cx.notify();
            }
        }
        TextInputOutcome::Cancel => {
            app.inspector.editing_slider = None;
            window.focus(&app.focus_handle(cx), cx);
            cx.notify();
        }
        TextInputOutcome::Changed | TextInputOutcome::Handled => {
            cx.notify();
        }
        TextInputOutcome::Ignored => {}
    }
}

fn handle_slider_track_down(
    app: &mut NegsApp,
    row_id: RowId,
    slider: SliderValue,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    app.inspector.close_popovers();
    app.inspector.editing_slider = None;

    if event.click_count >= 2 {
        dispatch_row(
            app,
            row_id,
            RowAction::Reset { double_click: true },
            window,
            cx,
        );
        return;
    }

    let bounds = app
        .inspector
        .slider_bounds
        .get(&row_id)
        .copied()
        .unwrap_or_default();
    let track_left = f32::from(bounds.origin.x);
    let track_width = f32::from(bounds.size.width).max(1.0);
    let mut drag = SliderDrag {
        row_id,
        low: slider.low,
        high: slider.high,
        step: slider.step,
        track_left,
        track_width,
        last_position: None,
    };
    let pos = drag.position_for_x(f32::from(event.position.x));
    drag.last_position = Some(pos);
    app.inspector.active_slider_drag = Some(drag);
    dispatch_row(app, row_id, RowAction::Track(pos, Track::Drag), window, cx);
}

/// Resolves the dropdown options for any choice-like `RowView`.
fn options_for_row(row: &RowView) -> Vec<String> {
    if !row.options.is_empty() {
        return row.options.clone();
    }
    row.kind.map_or_else(Vec::new, |k| k.options())
}

/// Renders a single visible `RowView`, matching every `Kind` variant exhaustively.
#[allow(clippy::too_many_arguments)]
fn render_row(
    app: &NegsApp,
    row: &RowView,
    is_first_visible: bool,
    prev_visible_kind: Option<Kind>,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let Some(kind) = row.kind else {
        return div().into_any_element();
    };
    let row_id = row.id;

    match kind {
        Kind::Section(_) => render_section_header(row, is_first_visible, theme, window),

        Kind::Footer(_) | Kind::Note(_) => render_note_row(row, theme).into_any_element(),

        Kind::Group { enable, .. } => render_group_header(
            row,
            enable.is_some(),
            group_is_ruled(prev_visible_kind),
            theme,
            cx,
            move |this, window, cx| dispatch_row(this, row_id, RowAction::Press(0), window, cx),
            move |this, on, window, cx| {
                dispatch_row(this, row_id, RowAction::Check(on), window, cx)
            },
        )
        .into_any_element(),

        Kind::Slider(_) | Kind::BorderSlider(..) | Kind::ExposureOffset | Kind::SilverRetention => {
            let Some(slider) = row.slider else {
                return div().into_any_element();
            };
            let dragging = app
                .inspector
                .active_slider_drag
                .as_ref()
                .is_some_and(|d| d.row_id == row_id);
            let hovered = app.inspector.hovered_slider == Some(row_id);
            let editing_state = app
                .inspector
                .editing_slider
                .as_ref()
                .filter(|(id, _)| *id == row_id)
                .map(|(_, s)| s);

            render_ink_slider(
                row,
                slider,
                dragging,
                hovered,
                editing_state,
                theme,
                window,
                cx,
                SliderCallbacks {
                    on_bounds: Box::new(|this, id, bounds| {
                        this.inspector.set_track_bounds(id, bounds);
                    }),
                    on_track_down: Box::new(|this, id, sv, ev, win, cx| {
                        handle_slider_track_down(this, id, sv, ev, win, cx);
                    }),
                    on_action: Box::new(|this, id, action, win, cx| {
                        dispatch_row(this, id, action, win, cx);
                    }),
                    on_begin_edit: Box::new(|this, id, initial, win, cx| {
                        begin_slider_edit(this, id, initial, win, cx);
                    }),
                    on_edit_key: Box::new(|this, id, ev, win, cx| {
                        handle_slider_edit_key(this, id, ev, win, cx);
                    }),
                    on_edit_focus: Box::new(|this, win, cx| {
                        if let Some((_, st)) = &this.inspector.editing_slider {
                            win.focus(&st.focus_handle, cx);
                        }
                    }),
                    on_hover: Box::new(|this, id, inside, cx| {
                        let next = if inside {
                            Some(id)
                        } else if this.inspector.hovered_slider == Some(id) {
                            None
                        } else {
                            return;
                        };
                        if this.inspector.hovered_slider != next {
                            this.inspector.hovered_slider = next;
                            cx.notify();
                        }
                    }),
                },
            )
            .into_any_element()
        }

        Kind::Toggle(..) | Kind::MatchBrightness | Kind::BorderToggle(..) => render_toggle_row(
            row,
            theme,
            cx,
            move |this, on, window, cx| {
                dispatch_row(this, row_id, RowAction::Check(on), window, cx)
            },
            move |this, window, cx| {
                if inspector_view::has_reset(row_id) {
                    dispatch_row(
                        this,
                        row_id,
                        RowAction::Reset {
                            double_click: false,
                        },
                        window,
                        cx,
                    );
                }
            },
        )
        .into_any_element(),

        Kind::Choice(..)
        | Kind::FilmFormat
        | Kind::PreviewSpace
        | Kind::HueFamily
        | Kind::SizeMode
        | Kind::FilterLink(_)
        | Kind::DevTime(_) => {
            let options = options_for_row(row);
            let menu_open = app
                .inspector
                .open_choice
                .as_ref()
                .is_some_and(|c| c.row_id == row_id);
            render_choice_row(
                row,
                &options,
                menu_open,
                theme,
                cx,
                move |this, anchor_y, _window, cx| {
                    let already = this
                        .inspector
                        .open_choice
                        .as_ref()
                        .is_some_and(|c| c.row_id == row_id);
                    this.inspector.close_popovers();
                    if !already {
                        this.inspector.open_choice = Some(OpenChoice { row_id, anchor_y });
                    }
                    cx.notify();
                },
                move |this, window, cx| {
                    if inspector_view::has_reset(row_id) {
                        dispatch_row(
                            this,
                            row_id,
                            RowAction::Reset {
                                double_click: false,
                            },
                            window,
                            cx,
                        );
                    }
                },
            )
            .into_any_element()
        }

        Kind::More(_) => render_more_row(row, theme, cx, move |this, window, cx| {
            dispatch_row(this, row_id, RowAction::Press(0), window, cx);
        })
        .into_any_element(),

        Kind::ColorFilter => render_color_filter(
            row,
            &app.model.color_filters,
            app.model.color_filter(),
            theme,
            cx,
            |this, key, _window, cx| {
                if this.model.color_filter() != key {
                    this.model.set_color_filter(&key);
                    this.after_model_update(cx);
                    cx.notify();
                }
            },
        )
        .into_any_element(),

        Kind::ToneGraph => render_tone_graph(
            row,
            &app.model,
            &app.inspector.tone_graph,
            theme,
            cx,
            |this, bounds| {
                this.inspector.tone_graph.bounds = bounds;
            },
            |this, id, action, window, cx| {
                dispatch_row(this, id, action, window, cx);
            },
            |this, event, enabled, _window, cx| {
                this.inspector.close_popovers();
                if this.inspector.tone_graph.handle_mouse_down(
                    &mut this.model,
                    event.position,
                    event.click_count,
                    enabled,
                ) {
                    this.after_model_update(cx);
                    cx.notify();
                }
            },
            |this, event, enabled, _window, cx| {
                if !this.inspector.tone_graph.is_dragging()
                    && this.inspector.tone_graph.handle_mouse_move(
                        &mut this.model,
                        event.position,
                        enabled,
                    )
                {
                    cx.notify();
                }
            },
        )
        .into_any_element(),

        Kind::Actions(buttons) => {
            render_actions_row(row, buttons, theme, cx, move |this, idx, window, cx| {
                dispatch_row(this, row_id, RowAction::Press(idx), window, cx);
            })
            .into_any_element()
        }

        Kind::FlatField => render_flat_field_row(
            row,
            theme,
            cx,
            move |this, window, cx| {
                dispatch_row(this, row_id, RowAction::Press(0), window, cx);
            },
            move |this, window, cx| {
                dispatch_row(this, row_id, RowAction::Press(1), window, cx);
            },
        )
        .into_any_element(),

        Kind::BalancePrint(..) => render_balance_print_row(row, theme, cx, move |this, win, cx| {
            dispatch_row(this, row_id, RowAction::Press(0), win, cx);
        })
        .into_any_element(),

        Kind::BorderStyles => {
            let options = options_for_row(row);
            let border = &app.model.state.border;
            render_border_styles_row(
                row,
                &options,
                border.color,
                border.line_color,
                theme,
                cx,
                move |this, idx, window, cx| {
                    dispatch_row(this, row_id, RowAction::Press(idx), window, cx);
                },
            )
            .into_any_element()
        }

        Kind::Color(_) => render_color_row(row, theme, cx, move |this, window, cx| {
            dispatch_row(this, row_id, RowAction::Press(0), window, cx);
        })
        .into_any_element(),

        Kind::LongestSide => render_longest_side_row(
            row,
            &app.inspector.longest_side_input,
            app.model.size_error.is_some(),
            theme,
            window,
            cx,
            |this, event, window, cx| {
                let outcome = this
                    .inspector
                    .longest_side_input
                    .handle_key_event(event, cx);
                match outcome {
                    TextInputOutcome::Commit(_) => {
                        commit_longest_side(this, cx);
                        window.focus(&this.focus_handle(cx), cx);
                    }
                    TextInputOutcome::Cancel => {
                        this.model.size_error = None;
                        let current = state::size_target(&this.model.state.params)
                            .map_or_else(String::new, |v| v.to_string());
                        this.inspector
                            .longest_side_input
                            .sync_external(current.clone());
                        this.inspector.longest_side_synced = current;
                        window.focus(&this.focus_handle(cx), cx);
                        cx.notify();
                    }
                    TextInputOutcome::Changed | TextInputOutcome::Handled => cx.notify(),
                    TextInputOutcome::Ignored => {}
                }
            },
            |this, window, cx| {
                this.inspector.close_popovers();
                window.focus(&this.inspector.longest_side_input.focus_handle, cx);
                cx.notify();
            },
        )
        .into_any_element(),

        Kind::Photograph => render_photograph_row(row, theme).into_any_element(),
    }
}

/// Top header bar of the Inspector column (`PaneHeader`, `L14`):
/// `42 px` tall, `pt: 13`, `px: 22`, NO bottom border; `Adjustments` · `Presets`
/// in UI `12 pt` w500 (`gap: 16`), right side italic Newsreader `14 pt` edit
/// count + `WordButton`s (`Reset`, or `New` + `Import…`).
fn render_pane_header(
    app: &NegsApp,
    view: &InspectorView,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let pane = app.model.pane();
    let is_presets = pane == Pane::Presets;
    let has_photo = app.model.source.is_some();
    let can_reset = has_photo && !app.model.stocks.is_empty() && !app.model.cropping();
    let can_presets = app.model.can_change_presets();
    let reset_help: &'static str = if app.model.global_reset_saved()
        && !app.model.reset_keep_groups().is_empty()
    {
        "Apply your saved global reset defaults and restore the rest. You can undo this."
    } else {
        "Restore defaults on all tabs while keeping the film, paper, rotation, crop, border, and Image Size. You can undo this."
    };
    let hover_paper = theme.paper;
    let word_font = theme.ui_font(FontWeight::MEDIUM);
    let (count_num_font, count_size) = theme.serif_spec(scale::EDIT_COUNT, 700.0, true);
    let (count_word_font, _) = theme.serif_spec(scale::EDIT_COUNT, 400.0, true);

    div()
        .flex()
        .items_baseline()
        .justify_between()
        .w_full()
        .h(px(PANE_HEADER_HEIGHT))
        .pt(px(13.0))
        // `Theme.Size.paneInset`, not the rows' 22 pt gutter.
        .px(px(14.0))
        // Left: Adjustments · Presets
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(10.0))
                .child(
                    div()
                        .id("pane-tab-adjustments")
                        .tooltip(crate::tooltip::tip("Show the adjustments (F7)", theme))
                        .cursor_pointer()
                        .font(word_font.clone())
                        .text_size(px(11.0))
                        .text_color(if !is_presets { theme.paper } else { theme.dim })
                        .hover(move |s| s.text_color(hover_paper))
                        .active(|s| s.opacity(0.62))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.inspector.close_popovers();
                            this.model.show_pane(Pane::Adjustments);
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child("Adjust"),
                )
                .child(
                    div()
                        .id("pane-tab-presets")
                        .tooltip(crate::tooltip::tip("Show the presets (F8)", theme))
                        .cursor_pointer()
                        .font(word_font)
                        .text_size(px(11.0))
                        .text_color(if is_presets { theme.paper } else { theme.dim })
                        .hover(move |s| s.text_color(hover_paper))
                        .active(|s| s.opacity(0.62))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.inspector.close_popovers();
                            this.model.show_pane(Pane::Presets);
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child("Presets"),
                ),
        )
        // Right: edit count + Reset (only when a photo is open), or New + Import…
        .child(if is_presets {
            div()
                .flex()
                .items_baseline()
                .gap(px(16.0))
                .child(render_word_button(
                    "pane-presets-new",
                    "New",
                    scale::WORD_BUTTON,
                    can_presets,
                    Some(SharedString::from(
                        "Save the film, paper and Lab settings as a preset (Ctrl+Shift+S)",
                    )),
                    theme,
                    cx,
                    |this, _window, cx| {
                        this.model.new_preset();
                        this.after_model_update(cx);
                        cx.notify();
                    },
                ))
                .child(render_word_button(
                    "pane-presets-import",
                    "Import…",
                    scale::WORD_BUTTON,
                    can_presets,
                    Some(SharedString::from("Import presets (Ctrl+Shift+O)")),
                    theme,
                    cx,
                    |_this, window, cx| {
                        crate::presets::PresetsState::prompt_import_presets(window, cx);
                    },
                ))
                .into_any_element()
        } else if has_photo {
            div()
                .flex()
                .items_baseline()
                .gap(px(10.0))
                .when(view.total > 0, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_baseline()
                            .child(
                                div()
                                    .font(count_num_font)
                                    .text_size(px(count_size))
                                    .text_color(theme.paper)
                                    .child(view.total.to_string()),
                            )
                            .child(
                                div()
                                    .font(count_word_font)
                                    .text_size(px(count_size))
                                    .text_color(theme.dim)
                                    .child(if view.total == 1 { " edit" } else { " edits" }),
                            ),
                    )
                })
                .child(render_word_button(
                    "pane-reset-all",
                    "Reset",
                    scale::WORD_BUTTON,
                    can_reset,
                    Some(SharedString::from(reset_help)),
                    theme,
                    cx,
                    |this, _window, cx| {
                        this.inspector.close_popovers();
                        this.model.reset();
                        this.after_model_update(cx);
                        cx.notify();
                    },
                ))
                .child(
                    div()
                        .id("pane-reset-options")
                        .w(px(20.0))
                        .h(px(18.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .font(theme.ui_font(FontWeight::SEMIBOLD))
                        .text_size(px(12.0))
                        .text_color(if app.inspector.open_reset_options {
                            theme.paper
                        } else {
                            theme.dim
                        })
                        .tooltip(crate::tooltip::tip(
                            "Choose and save global reset defaults",
                            theme,
                        ))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            let open = !this.inspector.open_reset_options;
                            this.inspector.close_popovers();
                            this.inspector.open_reset_options = open;
                            cx.notify();
                        }))
                        .child("…"),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        })
        .into_any_element()
}

/// Renders one editorial tab word (Settings › Look's Arrange tabs) at
/// Newsreader `21 pt` (`700 paper` chosen / `500 dim` inactive) with
/// `tab_tracking` so switching tabs never shifts neighbors, and `6 px`
/// `PencilStroke` / Light Table highlighter painted behind/under the chosen
/// word (`L17`).
pub(crate) fn render_tab_word(
    title: &'static str,
    chosen: bool,
    theme: &GpuiTheme,
    window: &Window,
) -> AnyElement {
    let (bold_font, sz) = theme.serif_spec(scale::TAB, 700.0, false);
    let (med_font, _) = theme.serif_spec(scale::TAB, 500.0, false);
    let color = if chosen { theme.paper } else { theme.dim };
    let plain = theme.tokens.plain;
    let highlighter = theme.tokens.highlighter;
    let accent = theme.accent;
    let highlighter_ink = theme.highlighter_ink;

    let measure = |font: &gpui::Font| -> f32 {
        let run = TextRun {
            len: title.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped =
            window
                .text_system()
                .shape_line(SharedString::from(title), px(sz), &[run], None);
        f32::from(shaped.width)
    };
    let bold_w = measure(&bold_font);
    let med_w = measure(&med_font);
    let word_w = bold_w.max(med_w);
    let chars: Vec<String> = title.chars().map(|c| c.to_string()).collect();
    let track = if chosen {
        0.0
    } else {
        tab_tracking(bold_w, med_w, chars.len())
    };
    let active_font = if chosen { bold_font } else { med_font };
    let char_widths: Vec<f32> = if track > 0.01 {
        chars
            .iter()
            .map(|ch| {
                let run = TextRun {
                    len: ch.len(),
                    font: active_font.clone(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                f32::from(
                    window
                        .text_system()
                        .shape_line(SharedString::from(ch.clone()), px(sz), &[run], None)
                        .width,
                )
            })
            .collect()
    } else {
        Vec::new()
    };

    let text_h = (sz + 6.0).ceil();
    let total_h = text_h + 6.0;

    canvas(
        |_b, _w, _cx| {},
        move |bounds: Bounds<Pixels>, (), window, cx| {
            // Paint Light Table highlighter BEFORE text so dark ink sits on top (`L3`).
            let mark_rect = Bounds {
                origin: point(bounds.origin.x, bounds.origin.y + px(text_h - 1.0)),
                size: size(bounds.size.width, px(negs_marks::PENCIL_HEIGHT as f32)),
            };
            if chosen && highlighter {
                paint_highlighter(window, mark_rect, plain, 6.0, highlighter_ink);
            }

            if track > 0.01 {
                let mut x = f32::from(bounds.origin.x);
                for (i, ch) in chars.iter().enumerate() {
                    let run = TextRun {
                        len: ch.len(),
                        font: active_font.clone(),
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window.text_system().shape_line(
                        SharedString::from(ch.clone()),
                        px(sz),
                        &[run],
                        None,
                    );
                    let _ = shaped.paint(
                        point(px(x), bounds.origin.y),
                        px(text_h),
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                    x += char_widths[i] + track;
                }
            } else {
                let run = TextRun {
                    len: title.len(),
                    font: active_font.clone(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(
                    SharedString::from(title),
                    px(sz),
                    &[run],
                    None,
                );
                let _ = shaped.paint(
                    bounds.origin,
                    px(text_h),
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }

            if chosen && !highlighter {
                paint_pencil(
                    window,
                    mark_rect,
                    plain,
                    negs_marks::PENCIL_WIDTH as f32,
                    accent,
                );
            }
        },
    )
    .w(px(word_w.ceil().max(1.0)))
    .h(px(total_h))
    .into_any_element()
}

/// The Develop tabs (`InspectorTabs`): one equal share each, an icon over its
/// word, the chosen tab filled and ringed in the accent, and a small dot for
/// its edit count.
fn render_tab_bar(
    app: &NegsApp,
    view: &InspectorView,
    theme: &GpuiTheme,
    _window: &Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let active_tab = view.tab;
    div()
        .flex()
        .items_center()
        .w_full()
        .h(px(TAB_ROW_HEIGHT))
        .px(px(14.0))
        .gap(px(2.0))
        .border_b_1()
        .border_color(theme.line)
        .children(
            drawn_tabs(&app.model)
                .into_iter()
                .enumerate()
                .map(|(slot, tab)| {
                    let active = tab == active_tab;
                    let count =
                        view.counts[Tab::ALL.iter().position(|t| *t == tab).unwrap_or(slot)];
                    let ink = if active { theme.accent } else { theme.label };
                    let weight = if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    };
                    div()
                        .id(SharedString::from(format!("insp-tab-{}", tab.title())))
                        .relative()
                        .flex_1()
                        .h(px(38.0))
                        .rounded(px(0.0))
                        .cursor_pointer()
                        .active(|s| s.opacity(0.62))
                        .when(active, |el| {
                            el.bg(theme.accent.opacity(0.13))
                                .border_1()
                                .border_color(theme.accent.opacity(0.32))
                        })
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.inspector.close_popovers();
                            this.inspector.wb_picking = false;
                            if this.model.prefs.tab() != tab.title()
                                || !this.model.prefs.inspector_tab_chosen
                            {
                                this.model.prefs.choose_tab(tab.title());
                                this.model.prefs.save();
                                this.inspector
                                    .scroll_handle
                                    .set_offset(point(px(0.0), px(0.0)));
                                this.model.dirty |= dirty::STRUCTURE;
                            }
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(3.0))
                                .size_full()
                                .px(px(2.0))
                                .py(px(5.0))
                                .child(tab_icon(tab, ink))
                                .child(
                                    div()
                                        .font(theme.ui_font(weight))
                                        .text_size(px(9.5))
                                        .text_color(ink)
                                        .child(tab.title()),
                                ),
                        )
                        .when(count > 0, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!(
                                        "insp-tab-count-{}",
                                        tab.title()
                                    )))
                                    .absolute()
                                    .top(px(3.0))
                                    .right(px(4.0))
                                    .size(px(5.0))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .tooltip(crate::tooltip::tip(
                                        format!(
                                            "Show the {} on {}",
                                            if count == 1 { "edit" } else { "edits" },
                                            tab.title()
                                        ),
                                        theme,
                                    ))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _event, _window, cx| {
                                            cx.stop_propagation();
                                            let next = if this.inspector.open_tab_edits == Some(tab)
                                            {
                                                None
                                            } else {
                                                Some(tab)
                                            };
                                            this.inspector.close_popovers();
                                            this.inspector.open_tab_edits = next;
                                            cx.notify();
                                        }),
                                    ),
                            )
                        })
                }),
        )
        .into_any_element()
}

/// A tab's icon, drawn to match the Mac's SF Symbols at 12 pt.
fn tab_icon(tab: Tab, ink: gpui::Hsla) -> AnyElement {
    let bar = |w: f32, h: f32| div().w(px(w)).h(px(h)).rounded_full().bg(ink);
    match tab {
        // sun.max: a disc under four rays.
        Tab::Light => div()
            .relative()
            .size(px(12.0))
            .child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .left(px(3.0))
                    .size(px(6.0))
                    .rounded_full()
                    .border_1()
                    .border_color(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.4))
                    .left(px(5.4))
                    .child(bar(1.2, 1.6)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(0.4))
                    .left(px(5.4))
                    .child(bar(1.2, 1.6)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(5.4))
                    .left(px(0.4))
                    .child(bar(1.6, 1.2)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(5.4))
                    .right(px(0.4))
                    .child(bar(1.6, 1.2)),
            )
            .into_any_element(),
        // sliders: three tracks with their knobs apart.
        Tab::Color => div()
            .relative()
            .size(px(12.0))
            .child(
                div()
                    .absolute()
                    .top(px(1.6))
                    .left(px(1.0))
                    .child(bar(10.0, 1.2)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(5.4))
                    .left(px(1.0))
                    .child(bar(10.0, 1.2)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(9.2))
                    .left(px(1.0))
                    .child(bar(10.0, 1.2)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.2))
                    .left(px(7.2))
                    .size(px(4.0))
                    .rounded_full()
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.0))
                    .left(px(3.0))
                    .size(px(4.0))
                    .rounded_full()
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.8))
                    .left(px(6.0))
                    .size(px(4.0))
                    .rounded_full()
                    .bg(ink),
            )
            .into_any_element(),
        // camera.macro: a lens in its barrel.
        Tab::Film => div()
            .relative()
            .top(px(1.0))
            .left(px(1.0))
            .size(px(10.0))
            .rounded(px(0.0))
            .border_1()
            .border_color(ink)
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(3.4))
                    .rounded_full()
                    .border_1()
                    .border_color(ink),
            )
            .into_any_element(),
        // person.crop.rectangle: a head in a frame.
        Tab::Masks => div()
            .relative()
            .size(px(12.0))
            .child(
                div()
                    .absolute()
                    .top(px(1.5))
                    .left(px(0.5))
                    .w(px(11.0))
                    .h(px(9.0))
                    .rounded(px(0.0))
                    .border_1()
                    .border_color(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(3.4))
                    .left(px(4.6))
                    .size(px(2.8))
                    .rounded_full()
                    .border_1()
                    .border_color(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.2))
                    .left(px(3.4))
                    .w(px(5.2))
                    .h(px(1.4))
                    .rounded_full()
                    .bg(ink),
            )
            .into_any_element(),
        // wand.and.stars: a wand with sparkles around it.
        Tab::Retouch => div()
            .relative()
            .size(px(12.0))
            .child(
                div()
                    .absolute()
                    .top(px(6.4))
                    .left(px(1.4))
                    .w(px(8.4))
                    .h(px(1.3))
                    .rounded_full()
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.6))
                    .left(px(8.0))
                    .size(px(2.6))
                    .rounded_full()
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.4))
                    .left(px(1.0))
                    .size(px(1.7))
                    .rounded_full()
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(9.2))
                    .left(px(5.6))
                    .size(px(1.4))
                    .rounded_full()
                    .bg(ink),
            )
            .into_any_element(),
        // square.and.arrow.up: a frame with the arrow above it.
        Tab::Export => div()
            .relative()
            .size(px(12.0))
            .child(
                div()
                    .absolute()
                    .top(px(4.6))
                    .left(px(1.0))
                    .w(px(10.0))
                    .h(px(7.0))
                    .rounded(px(0.0))
                    .border_1()
                    .border_color(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.2))
                    .left(px(5.4))
                    .child(bar(1.2, 5.4)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.2))
                    .left(px(3.6))
                    .child(bar(4.8, 1.2)),
            )
            .into_any_element(),
    }
}

/// Output tab footer (`ExportFoot`, `L24`): top `1 px` `line` rule, centered
/// Newsreader `14 pt` italic summary, `36 px` `r = 3` `fill` button
/// `"Export Photograph…"` in Newsreader `18 pt` `700` `on_fill` with `1 px`
/// press sink, plus centered italic Lightroom `WordButton`s when installed.
fn render_output_foot(
    app: &NegsApp,
    view: &InspectorView,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let can_export = view.can_export && !app.model.cropping();
    let export_title = app.model.export_title();
    let export_tip = if export_title == "Export Photograph…" {
        "Export photograph (Ctrl+Shift+E)"
    } else {
        "Export the selected photographs (Ctrl+Shift+E)"
    };
    let (sum_font, sum_size) = theme.serif_spec(scale::EXPORT_SUMMARY, 400.0, true);
    let (btn_font, btn_size) = theme.serif_spec(scale::EXPORT_BUTTON, 700.0, false);
    let lightroom_kinds = app.model.lightroom_kinds();
    let targets = app.model.export_targets().len();

    div()
        .w_full()
        .px(px(GUTTER))
        .pt(px(11.0))
        .pb(px(16.0))
        .border_t_1()
        .border_color(theme.line)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .when(!view.export_summary.is_empty(), |el| {
            el.child(
                div()
                    .font(sum_font)
                    .text_size(px(sum_size))
                    .text_color(theme.label)
                    .truncate()
                    .child(view.export_summary.clone()),
            )
        })
        .child(
            div()
                .id("inspector-export-btn")
                .tooltip(crate::tooltip::tip(export_tip, theme))
                .w_full()
                .h(px(36.0))
                .pb(px(2.0))
                .rounded(px(0.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.fill)
                .font(btn_font)
                .text_size(px(btn_size))
                .text_color(theme.on_fill)
                .when(!can_export, |el| el.opacity(DISABLED_OPACITY as f32))
                .when(can_export, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.opacity(0.94))
                        .active(|s| s.opacity(0.84).mt(px(1.0)))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            crate::export_card::open(this, true, cx);
                        }))
                })
                .child(export_title),
        )
        .when(!lightroom_kinds.is_empty(), |el| {
            el.child(
                div()
                    .pt(px(2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(14.0))
                    .children(lightroom_kinds.into_iter().map(|kind| {
                        let enabled = app.model.can_open_in_lightroom(kind);
                        let what = if targets > 1 {
                            format!("the {targets} selected photographs")
                        } else {
                            "the photograph".to_string()
                        };
                        let shortcut = if kind == negs_app::lightroom::Kind::Cloud {
                            " (Alt+Ctrl+E)"
                        } else {
                            ""
                        };
                        let tip = format!(
                            "Open {what} in {} as full-size 16-bit TIFFs{shortcut}",
                            kind.title()
                        );
                        render_word_button(
                            SharedString::from(format!("insp-lr-{}", kind.title())),
                            format!("Open in {}", kind.title()),
                            13.5,
                            enabled,
                            Some(SharedString::from(tip)),
                            theme,
                            cx,
                            move |this, _window, cx| {
                                this.model.open_in_lightroom(kind);
                                this.after_model_update(cx);
                                cx.notify();
                            },
                        )
                    })),
            )
        })
        .into_any_element()
}

/// Floating Tab Edits popover (`TabEditsList`, `L17`): `300 px` wide, anchored
/// dynamically directly below the tab bar, Newsreader `15 pt` `600` italic
/// header, `1 px` `line` rules, `label` `↺` per edit (never `accent` text),
/// and left-aligned `WordButton("Reset <Tab>")`.
fn render_tab_edits_popover(
    app: &NegsApp,
    tab: Tab,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let facts = app.model.inspector_facts();
    let edits_list = edits::edits(tab, &facts, '.');
    if edits_list.is_empty() {
        return None;
    }
    let head = inspector_view::edits_head(tab, edits_list.len());
    let edits_rc = Rc::new(edits_list);
    let anchor_y = tab_edits_anchor_y(app.inspector.scope_height);
    let (head_font, head_size) = theme.serif_spec(15.0, 600.0, true);
    let (reset_font, reset_size) = theme.serif_spec(15.0, 400.0, false);
    let ui_font = theme.ui_font(FontWeight::NORMAL);
    let paper_hover = theme.paper;

    Some(
        div()
            .id("tab-edits-popover")
            .absolute()
            .top(px(anchor_y))
            .left(px(GUTTER - 6.0))
            .w(px(300.0))
            .p(px(14.0))
            .rounded(px(0.0))
            .bg(theme.panel)
            .border_1()
            .border_color(theme.track)
            .shadow_md()
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            // Header
            .child(
                div()
                    .pb(px(8.0))
                    .font(head_font)
                    .text_size(px(head_size))
                    .text_color(theme.paper)
                    .child(head),
            )
            // Individual edits list
            .child(div().flex().flex_col().max_h(px(320.0)).children(
                edits_rc.iter().enumerate().map(|(i, edit)| {
                    let edits_for_click = edits_rc.clone();
                    let reset_tip = SharedString::from(format!("Reset {}", edit.title));
                    div()
                        .id(SharedString::from(format!("tab-edit-item-{i}")))
                        .flex()
                        .flex_col()
                        .child(div().w_full().h(px(1.0)).bg(theme.line))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .py(px(5.0))
                                .child(
                                    div()
                                        .font(ui_font.clone())
                                        .text_size(px(scale::ROW_LABEL))
                                        .text_color(theme.label)
                                        .truncate()
                                        .min_w_0()
                                        .child(edit.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .font(ui_font.clone())
                                                .text_size(px(scale::ROW_LABEL))
                                                .text_color(theme.dim)
                                                .child(edit.value.clone()),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "tab-edit-reset-{i}"
                                                )))
                                                .tooltip(crate::tooltip::tip(reset_tip, theme))
                                                .cursor_pointer()
                                                .w(px(18.0))
                                                .h(px(18.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .font(reset_font.clone())
                                                .text_size(px(reset_size))
                                                .text_color(theme.label)
                                                .hover(move |s| s.text_color(paper_hover))
                                                .active(|s| s.opacity(0.62))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        if let Some(effect) =
                                                            inspector_view::edit_list(
                                                                tab,
                                                                &edits_for_click,
                                                                EditChoice::One(i),
                                                            )
                                                        {
                                                            apply_effects(
                                                                this,
                                                                vec![effect],
                                                                window,
                                                                cx,
                                                            );
                                                        }
                                                    },
                                                ))
                                                .child("↺"),
                                        ),
                                ),
                        )
                }),
            ))
            // Bottom rule + left-aligned WordButton("Reset <Tab>")
            .child(div().w_full().h(px(1.0)).bg(theme.line))
            .child({
                let edits_for_all = edits_rc.clone();
                div()
                    .pt(px(8.0))
                    .flex()
                    .items_center()
                    .child(render_word_button(
                        "tab-edits-reset-all",
                        format!("Reset {}", tab.title()),
                        scale::WORD_BUTTON,
                        true,
                        Some(SharedString::from(format!(
                            "Put every control on {} back to its default. You can undo this.",
                            tab.title()
                        ))),
                        theme,
                        cx,
                        move |this, window, cx| {
                            this.inspector.open_tab_edits = None;
                            if let Some(effect) =
                                inspector_view::edit_list(tab, &edits_for_all, EditChoice::All)
                            {
                                apply_effects(this, vec![effect], window, cx);
                            }
                        },
                    ))
            })
            .into_any_element(),
    )
}

/// The global reset's kept groups and saved baseline, under the header's
/// ellipsis (`Keep on Reset options` on the Mac).
fn render_reset_options_popover(
    app: &NegsApp,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let groups = app.model.reset_keep_groups();
    let saved = app.model.global_reset_saved();
    let can_save = !groups.is_empty() && app.model.source.is_some();
    let title_font = theme.ui_font(FontWeight::SEMIBOLD);
    let (desc_font, desc_size) = theme.serif_spec(12.0, 400.0, true);
    let rows: Vec<AnyElement> = negs_app::reset::ResetKeepGroup::ALL
        .into_iter()
        .enumerate()
        .map(|(i, group)| {
            let on = groups.contains(&group);
            div()
                .id(("reset-keep", i))
                .flex()
                .items_center()
                .h(px(21.0))
                .gap(px(8.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.model.set_reset_keep(group, !on);
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(12.0))
                        .flex_shrink_0()
                        .rounded(px(0.0))
                        .border(px(1.2))
                        .border_color(if on { theme.dim } else { theme.track })
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(theme.ui_font(FontWeight::BOLD))
                        .text_size(px(9.0))
                        .text_color(theme.paper)
                        .child(if on { "✓" } else { "" }),
                )
                .child(
                    div()
                        .font(theme.ui_font(FontWeight::NORMAL))
                        .text_size(px(11.5))
                        .text_color(if on { theme.paper } else { theme.label })
                        .child(group.title()),
                )
                .into_any_element()
        })
        .collect();

    div()
        .id("reset-options-popover")
        .absolute()
        .top(px(PANE_HEADER_HEIGHT - 6.0))
        .right(px(14.0))
        .w(px(262.0))
        .p(px(12.0))
        .rounded(px(0.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.track)
        .shadow_md()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().font(title_font).text_size(px(10.0)).text_color(theme.dim).child("GLOBAL RESET DEFAULTS"))
        .child(
            div()
                .font(desc_font)
                .text_size(px(desc_size))
                .line_height(px(15.0))
                .text_color(theme.dim)
                .child("Choose groups, then save their current values as a preset used when resetting any photo."),
        )
        .children(rows)
        .child(div().h(px(1.0)).w_full().bg(theme.line).mt(px(2.0)).mb(px(2.0)))
        .child(
            div()
                .id("reset-save-baseline")
                .w_full()
                .h(px(27.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(0.0))
                .bg(theme.fill)
                .when(!can_save, |d| d.opacity(0.4))
                .when(can_save, |d| {
                    d.cursor_pointer().on_click(cx.listener(|this, _, _w, cx| {
                        this.model.save_global_reset_defaults();
                        cx.notify();
                    }))
                })
                .font(theme.ui_font(FontWeight::MEDIUM))
                .text_size(px(11.0))
                .text_color(theme.on_fill)
                .child("Save Current Values as Global Default"),
        )
        .when(saved, |d| {
            d.child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(10.0))
                    .text_color(theme.dim)
                    .child("Global reset preset saved"),
            )
        })
        .into_any_element()
}

/// Floating dropdown popover for choice controls (`Kind::Choice`, `FilmFormat`, etc.).
fn render_choice_popover(
    open: &OpenChoice,
    view: &InspectorView,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let row = view.rows.get(open.row_id)?;
    if !row.visible {
        return None;
    }
    let options = options_for_row(row);
    if options.is_empty() {
        return None;
    }
    let row_id = open.row_id;
    let selected = row.selected;
    let hover = theme.subtle_hover;
    // Anchor cleanly below the clicked button in column-local coordinates (offset by titlebar).
    let top_y = (open.anchor_y - crate::titlebar::TITLEBAR_HEIGHT + 14.0).clamp(48.0, 460.0);

    Some(
        div()
            .id("choice-popover-menu")
            .absolute()
            .top(px(top_y))
            .right(px(16.0))
            .w(px(208.0))
            .max_h(px(280.0))
            .py(px(4.0))
            .rounded(px(0.0))
            .bg(theme.panel)
            .border_1()
            .border_color(theme.track)
            .shadow_md()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .children(options.into_iter().enumerate().map(|(i, label)| {
                let is_sel = selected == Some(i);
                div()
                    .id(SharedString::from(format!("choice-opt-{row_id}-{i}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.inspector.open_choice = None;
                        dispatch_row(this, row_id, RowAction::Select(i as isize), window, cx);
                    }))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(if is_sel { theme.paper } else { theme.label })
                            .truncate()
                            .child(label),
                    )
                    .when(is_sel, |el| {
                        el.child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme.accent))
                    })
            }))
            .into_any_element(),
    )
}

/// Inline popover for picking border mat or keyline color (4 presets + custom hex).
fn render_color_picker_popover(
    picker: &OpenColorPicker,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let line = picker.line;
    let current = picker.current;
    let title = if line { "Line color" } else { "Border color" };
    let hover = theme.subtle_hover;

    div()
        .id("border-color-popover")
        .absolute()
        .bottom(px(86.0))
        .left(px(16.0))
        .right(px(16.0))
        .p(px(12.0))
            .rounded(px(0.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.track)
        .shadow_md()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .child({
            let (title_font, title_size) = theme.serif_spec(14.0, 600.0, false);
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .child(title),
                )
                .child(
                    div()
                        .id("color-picker-close")
                        .cursor_pointer()
                        .text_size(px(12.0))
                        .text_color(theme.dim)
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.inspector.open_color_picker = None;
                            cx.notify();
                        }))
                        .child("✕"),
                )
        })
        // Preset swatches: White, Black, Warm, Cream
        .child(div().flex().items_center().gap(px(6.0)).children(
            BORDER_COLOR_PRESETS.into_iter().map(|(name, color)| {
                let active = color == current;
                div()
                    .id(SharedString::from(format!("bcol-preset-{name}")))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .p(px(5.0))
                    .rounded(px(0.0))
                    .bg(if active {
                        theme.accent.opacity(0.18)
                    } else {
                        theme.canvas
                    })
                    .border_1()
                    .border_color(if active { theme.accent } else { theme.line })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.model.set_border_color(line, color);
                        this.inspector.open_color_picker = None;
                        this.after_model_update(cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(20.0))
                            .h(px(20.0))
                            .rounded(px(0.0))
                            .bg(border_color_hsla(color))
                            .border_1()
                            .border_color(theme.track),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.label)
                            .child(name),
                    )
            }),
        ))
        // Custom hex input + Apply button
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(render_text_input(
                    "border-color-hex-input",
                    &picker.hex_input,
                    TextInputStyle {
                        width: 140.0,
                        height: 26.0,
                        font_size: 12.0,
                        placeholder: SharedString::from("#FFFFFF"),
                        align_right: false,
                        error: picker.hex_error,
                        disabled: false,
                        ruled: false,
                        serif: false,
                    },
                    theme,
                    window,
                    cx,
                    |this, event, window, cx| {
                        let Some(ref mut p) = this.inspector.open_color_picker else {
                            return;
                        };
                        let outcome = p.hex_input.handle_key_event(event, cx);
                        match outcome {
                            TextInputOutcome::Commit(text) => {
                                if let Some(color) = BorderColor::from_hex(text.trim()) {
                                    let l = p.line;
                                    this.model.set_border_color(l, color);
                                    this.inspector.open_color_picker = None;
                                    window.focus(&this.focus_handle(cx), cx);
                                    this.after_model_update(cx);
                                } else {
                                    p.hex_error = true;
                                }
                                cx.notify();
                            }
                            TextInputOutcome::Cancel => {
                                this.inspector.open_color_picker = None;
                                window.focus(&this.focus_handle(cx), cx);
                                cx.notify();
                            }
                            TextInputOutcome::Changed => {
                                p.hex_error = false;
                                cx.notify();
                            }
                            TextInputOutcome::Handled => cx.notify(),
                            TextInputOutcome::Ignored => {}
                        }
                    },
                    |this, window, cx| {
                        if let Some(p) = &this.inspector.open_color_picker {
                            window.focus(&p.hex_input.focus_handle, cx);
                        }
                    },
                ))
                .child(
                    div()
                        .id("border-color-apply")
                        .px(px(10.0))
                        .py(px(4.5))
                .rounded(px(0.0))
                        .bg(theme.fill)
                        .text_size(px(11.5))
                        .text_color(theme.on_fill)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(ref mut p) = this.inspector.open_color_picker {
                                let raw = p.hex_input.text().trim().to_string();
                                if let Some(color) = BorderColor::from_hex(&raw) {
                                    let l = p.line;
                                    this.model.set_border_color(l, color);
                                    this.inspector.open_color_picker = None;
                                    window.focus(&this.focus_handle(cx), cx);
                                    this.after_model_update(cx);
                                } else {
                                    p.hex_error = true;
                                }
                                cx.notify();
                            }
                        }))
                        .child("Apply"),
                ),
        )
        .into_any_element()
}

/// Renders the entire collapsible right-hand Inspector column.
pub fn render_inspector_column(
    app: &mut NegsApp,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    if !app.model.inspector_visible {
        return None;
    }

    app.inspector.scopes_cache.flush_drops(window);

    let view = build_inspector_view(&app.model);

    // Sync LongestSide text field when not actively focused and not holding a rejected input.
    if let Some(long_row) = view
        .rows
        .iter()
        .find(|r| r.visible && r.kind == Some(Kind::LongestSide))
    {
        if !app.inspector.longest_side_input.is_focused(window)
            && !long_row.keep_typed
            && app.inspector.longest_side_synced != long_row.value
        {
            app.inspector
                .longest_side_input
                .sync_external(long_row.value.clone());
            app.inspector.longest_side_synced = long_row.value.clone();
        }
    }

    let theme = app.theme.clone();
    let is_presets = app.model.pane() == Pane::Presets;

    // Resolve the cached scope raster before immutable borrows below.
    let scope_mode = mode_from_pref(&app.model.prefs.scope_mode);
    let picture_id = app.model.image.as_ref().map_or(0, |p| p.id);
    let plane_img =
        app.inspector
            .scopes_cache
            .resolve_plane(app.model.scopes.as_ref(), scope_mode, picture_id);
    let overlay_mode = Overlay::from_key(&app.model.prefs.overlay_mode);

    let pane_header = render_pane_header(app, &view, &theme, cx);
    let compare_words = if app.grid.covers() {
        None
    } else {
        crate::compare_view::note_words(app)
    };
    let original_active = compare_words.as_ref().is_some_and(|w| w.0);
    let compare_note = compare_words.map(|words| crate::compare_note(app, words, cx));

    let body = if is_presets {
        crate::presets::render_presets(app, window, cx).into_any_element()
    } else if app.model.source.is_none() {
        // Empty inspector (`InspectorEmptyLine`, `L13`): top rule + italic serif sentence.
        let (empty_font, empty_size) = theme.serif_spec(14.0, 400.0, true);
        div()
            .flex_1()
            .w_full()
            .flex()
            .flex_col()
            .child(div().w_full().h(px(1.0)).bg(theme.line))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .px(px(GUTTER))
                    .pt(px(18.0))
                    .font(empty_font)
                    .text_size(px(empty_size))
                    .line_height(px(20.0))
                    .text_color(theme.dim)
                    .child("The film, the paper and every setting appear here once a photograph is open."),
            )
            .into_any_element()
    } else {
        let scopes = render_scopes(
            scope_mode,
            app.inspector.scope_height,
            app.inspector.active_scope_drag.is_some(),
            app.model.source.is_some(),
            app.model.histogram.clone(),
            plane_img,
            overlay_mode,
            &theme,
            cx,
            |this, mode, _window, cx| {
                let pref = mode_pref(mode);
                if this.model.prefs.scope_mode != pref {
                    this.model.prefs.scope_mode = pref.into();
                    this.model.prefs.save();
                    // Counts again, so the new mode's raster exists even when
                    // an older frame's planes were dropped.
                    this.model.refresh_scopes();
                    this.model.dirty |= dirty::HISTOGRAM | dirty::INSPECTOR;
                    cx.notify();
                }
            },
            |this, overlay, _window, cx| {
                let current = Overlay::from_key(&this.model.prefs.overlay_mode);
                this.model.set_overlay(if current == overlay {
                    Overlay::Off
                } else {
                    overlay
                });
                cx.notify();
            },
            |this, event, _window, cx| {
                if event.click_count >= 2 {
                    this.inspector.scope_height = SCOPE_HEIGHTS.0;
                    this.model.prefs.scope_height = SCOPE_HEIGHTS.0;
                    this.model.prefs.save();
                    cx.notify();
                } else {
                    this.inspector.active_scope_drag = Some(ScopeHeightDrag {
                        start_y: f32::from(event.position.y),
                        start_height: this.inspector.scope_height,
                    });
                    cx.notify();
                }
            },
        );
        let tab_bar = render_tab_bar(app, &view, &theme, window, cx);

        // Render visible rows, grouping consecutive revealed sub-rows into `RevealedRows` (`L21`).
        let mut visible_elements: Vec<AnyElement> = Vec::new();
        let mut revealed_batch: Vec<AnyElement> = Vec::new();
        let mut prev_visible_kind: Option<Kind> = None;
        let flush_revealed =
            |batch: &mut Vec<AnyElement>, out: &mut Vec<AnyElement>, track: gpui::Hsla| {
                if batch.is_empty() {
                    return;
                }
                let items = std::mem::take(batch);
                out.push(
                    div()
                        .relative()
                        .w_full()
                        .pl(px(12.0))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .absolute()
                                .left(px(GUTTER))
                                .top(px(4.0))
                                .bottom(px(4.0))
                                .w(px(1.0))
                                .bg(track),
                        )
                        .children(items)
                        .into_any_element(),
                );
            };

        let rows = drawn_rows(&app.model, &view);
        let wb_anchor = rows
            .iter()
            .filter(|id| {
                view.rows
                    .get(**id)
                    .is_some_and(|row| is_white_balance_row(row.kind))
            })
            .next_back()
            .copied();
        for (idx, id) in rows.into_iter().enumerate() {
            let row = &view.rows[id];
            let el = render_row(app, row, idx == 0, prev_visible_kind, &theme, window, cx);
            prev_visible_kind = row.kind;
            let help = match row.kind {
                Some(Kind::MatchBrightness) => row.help.clone().map(SharedString::from),
                Some(kind) => kind.help().map(SharedString::from),
                None => None,
            };
            let wrapped = match help {
                Some(help) if !help.is_empty() => div()
                    .id(("row-tip", row.id))
                    .tooltip(crate::tooltip::tip(help, &theme))
                    .child(el)
                    .into_any_element(),
                _ => el,
            };
            if is_revealed_row(row.id) {
                revealed_batch.push(wrapped);
            } else {
                flush_revealed(&mut revealed_batch, &mut visible_elements, theme.track);
                visible_elements.push(wrapped);
            }
            if Some(row.id) == wb_anchor && app.model.is_raw {
                visible_elements.push(render_white_balance_pad(app, &theme, cx));
            }
        }
        flush_revealed(&mut revealed_batch, &mut visible_elements, theme.track);
        // Close the final section with `9 px` bottom padding + `1 px` `line` rule (`L19`).
        if !visible_elements.is_empty() {
            visible_elements.push(
                div()
                    .w_full()
                    .pt(px(9.0))
                    .child(div().w_full().h(px(1.0)).bg(theme.line))
                    .into_any_element(),
            );
        }

        let custom_elements = match view.tab {
            Tab::Masks => Some(render_masks_panel(app, &theme, window, cx)),
            Tab::Retouch => Some(render_retouch_panel(app, &theme, window, cx)),
            _ => None,
        };
        let scroll_area = div()
            .id("inspector-rows-scroll")
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&app.inspector.scroll_handle)
            .pb(px(16.0))
            .flex()
            .flex_col()
            .children(custom_elements.unwrap_or(visible_elements));

        let output_foot =
            (view.tab == Tab::Export).then(|| render_output_foot(app, &view, &theme, cx));

        div()
            .flex_1()
            .w_full()
            .min_h_0()
            .flex()
            .flex_col()
            .child(scopes)
            .child(tab_bar)
            .child(scroll_area)
            .when_some(output_foot, |el, foot| el.child(foot))
            .into_any_element()
    };

    let tab_edits_popover = app
        .inspector
        .open_tab_edits
        .and_then(|tab| render_tab_edits_popover(app, tab, &theme, cx));
    let choice_popover = app
        .inspector
        .open_choice
        .as_ref()
        .and_then(|open| render_choice_popover(open, &view, &theme, cx));
    let color_popover = app
        .inspector
        .open_color_picker
        .as_ref()
        .map(|picker| render_color_picker_popover(picker, &theme, window, cx));
    let reset_popover = app
        .inspector
        .open_reset_options
        .then(|| render_reset_options_popover(app, &theme, cx));
    let any_popover = tab_edits_popover.is_some()
        || choice_popover.is_some()
        || color_popover.is_some()
        || reset_popover.is_some();

    Some(
        div()
            .id("inspector-column")
            .relative()
            .w(px(app.inspector_width))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.panel)
            .border_t_1()
            .border_l_1()
            .border_color(theme.line)
            .font_family(theme.ui_family.clone())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _event, _window, cx| {
                    if this.inspector.open_choice.is_some()
                        || this.inspector.open_tab_edits.is_some()
                        || this.inspector.open_color_picker.is_some()
                        || this.inspector.open_reset_options
                    {
                        this.inspector.close_popovers();
                        cx.notify();
                    }
                }),
            )
            .child(pane_header)
            // Comparing: "Editing ③ the left one" under the header; against
            // the original nothing on the panel applies, so it dims.
            .when_some(compare_note, |el, note| el.child(note))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when(original_active, |d| d.opacity(0.45))
                    .child(body),
            )
            .when(any_popover, |el| {
                el.child(
                    div()
                        .id("inspector-popover-backdrop")
                        .absolute()
                        .inset_0()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _event, _window, cx| {
                                cx.stop_propagation();
                                this.inspector.close_popovers();
                                cx.notify();
                            }),
                        ),
                )
            })
            .when_some(tab_edits_popover, |el, pop| el.child(pop))
            .when_some(choice_popover, |el, pop| el.child(pop))
            .when_some(color_popover, |el, pop| el.child(pop))
            .when_some(reset_popover, |el, pop| el.child(pop))
            .into_any_element(),
    )
}

// MARK: Masks

/// Synthetic row ids for the Masks tab's sliders. They stay far from the
/// schema's ids so `dispatch_row` can route them before it looks at a row.
const MASK_FIELD_ROW: RowId = 20_000;
const MASK_OPACITY_ROW: RowId = 20_100;
const MASK_BRUSH_ROW: RowId = 20_101;
const MASK_RANGE_ROW: RowId = 20_200;
const MASK_RANGE_PARAMS: [RangeParam; 3] = [
    RangeParam::LuminanceSoftness,
    RangeParam::HueSoftness,
    RangeParam::MinChroma,
];

fn mask_range_param(row_id: RowId) -> Option<RangeParam> {
    row_id
        .checked_sub(MASK_RANGE_ROW)
        .and_then(|index| MASK_RANGE_PARAMS.get(index).copied())
}

/// UI scale for a range parameter: luma softness and chroma show percent.
fn range_param_scale(param: RangeParam) -> f64 {
    match param {
        RangeParam::LuminanceSoftness | RangeParam::MinChroma => 100.0,
        RangeParam::HueSoftness => 1.0,
    }
}

fn mask_row(row_id: RowId) -> bool {
    (MASK_FIELD_ROW..MASK_FIELD_ROW + MaskField::ALL.len()).contains(&row_id)
        || row_id == MASK_OPACITY_ROW
        || row_id == MASK_BRUSH_ROW
        || mask_range_param(row_id).is_some()
}

fn mask_field(row_id: RowId) -> Option<MaskField> {
    row_id
        .checked_sub(MASK_FIELD_ROW)
        .and_then(|index| MaskField::ALL.get(index).copied())
}

fn mask_slider_value(
    app: &NegsApp,
    row_id: RowId,
    selected: Option<&negs_app::masks::MaskLayer>,
) -> Option<SliderValue> {
    let (value, default, low, high, step) = if let Some(field) = mask_field(row_id) {
        let layer = selected?;
        let (low, high, step) = field.range();
        (layer.field(field) as f64, 0.0, low, high, step)
    } else if let Some(param) = mask_range_param(row_id) {
        let layer = selected?;
        let (low, high, step, default) = param.range();
        let scale = range_param_scale(param);
        (
            layer.range_param(param) as f64 * scale,
            default as f64 * scale,
            low as f64 * scale,
            high as f64 * scale,
            step as f64 * scale,
        )
    } else if row_id == MASK_OPACITY_ROW {
        (app.model.prefs.mask_opacity, 60.0, 0.0, 100.0, 1.0)
    } else if row_id == MASK_BRUSH_ROW {
        (app.model.prefs.mask_brush_radius, 80.0, 4.0, 800.0, 1.0)
    } else {
        return None;
    };
    Some(SliderValue {
        value,
        default,
        low,
        high,
        step,
        position: ((value - low) / step).round() as isize,
        default_position: ((default - low) / step).round() as isize,
    })
}

fn apply_mask_row(app: &mut NegsApp, row_id: RowId, action: RowAction) {
    let field = mask_field(row_id);
    let range_param = mask_range_param(row_id);
    let selected = (field.is_some() || range_param.is_some())
        .then(|| app.model.selected_mask())
        .flatten();
    let Some(slider) = mask_slider_value(app, row_id, selected.as_ref()) else {
        return;
    };
    let value = match action {
        RowAction::Set(value) => value.clamp(slider.low, slider.high),
        RowAction::Track(position, _) => {
            (slider.low + position as f64 * slider.step).clamp(slider.low, slider.high)
        }
        RowAction::Reset { .. } => slider.default,
        _ => return,
    };
    let adjust = field.is_some() || range_param.is_some();
    if adjust
        && matches!(
            action,
            RowAction::Track(_, Track::Drag) | RowAction::Track(_, Track::Step)
        )
    {
        app.model.begin_interaction();
    }
    if let Some(field) = field {
        if let Some(layer) = &selected {
            app.model.set_mask_field(&layer.id, field, value);
        }
    } else if let Some(param) = range_param {
        if let Some(layer) = &selected {
            let stored = (value / range_param_scale(param)) as f32;
            app.model
                .set_mask_range_param(&layer.id, param, stored, "Adjust Mask Range");
        }
    } else if row_id == MASK_OPACITY_ROW {
        app.model.prefs.mask_opacity = value;
        app.model.prefs.save();
        app.model.dirty |= dirty::CANVAS;
    } else if row_id == MASK_BRUSH_ROW {
        app.model.prefs.mask_brush_radius = value;
        app.model.prefs.save();
    }
    if adjust
        && matches!(
            action,
            RowAction::Track(_, Track::End) | RowAction::Track(_, Track::Step)
        )
    {
        app.model.end_interaction("Adjust Mask Range");
    }
}

fn mask_slider(
    app: &NegsApp,
    row_id: RowId,
    label: &'static str,
    selected: Option<&negs_app::masks::MaskLayer>,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let Some(slider) = mask_slider_value(app, row_id, selected) else {
        return div().into_any_element();
    };
    let changed = (slider.value - slider.default).abs() > 1e-9;
    let row = RowView {
        id: row_id,
        visible: true,
        enabled: true,
        changed,
        title: label.into(),
        value: negs_app::state::format_value(slider.value, slider.step),
        slider: Some(slider),
        help: Some(
            format!(
                "Reset to {}",
                negs_app::state::format_value(slider.default, slider.step)
            )
            .into(),
        ),
        ..Default::default()
    };
    let dragging = app
        .inspector
        .active_slider_drag
        .as_ref()
        .is_some_and(|d| d.row_id == row_id);
    let hovered = app.inspector.hovered_slider == Some(row_id);
    render_ink_slider(
        &row,
        slider,
        dragging,
        hovered,
        None,
        theme,
        window,
        cx,
        SliderCallbacks {
            on_bounds: Box::new(|this, id, bounds| this.inspector.set_track_bounds(id, bounds)),
            on_track_down: Box::new(|this, id, sv, event, win, cx| {
                handle_slider_track_down(this, id, sv, event, win, cx)
            }),
            on_action: Box::new(|this, id, action, win, cx| {
                if mask_row(id) {
                    apply_mask_row(this, id, action);
                    this.after_model_update(cx);
                    cx.notify();
                } else {
                    dispatch_row(this, id, action, win, cx);
                }
            }),
            on_begin_edit: Box::new(|this, id, initial, win, cx| {
                begin_slider_edit(this, id, initial, win, cx);
            }),
            on_edit_key: Box::new(|this, id, event, win, cx| {
                handle_slider_edit_key(this, id, event, win, cx);
            }),
            on_edit_focus: Box::new(|this, win, cx| {
                if let Some((_, state)) = &this.inspector.editing_slider {
                    win.focus(&state.focus_handle, cx);
                }
            }),
            on_hover: Box::new(|this, id, inside, cx| {
                let next = inside.then_some(id);
                if this.inspector.hovered_slider != next {
                    this.inspector.hovered_slider = next;
                    cx.notify();
                }
            }),
        },
    )
    .into_any_element()
}

fn mask_heading(
    title: &'static str,
    first: bool,
    theme: &GpuiTheme,
    window: &Window,
) -> AnyElement {
    let row = RowView {
        title: title.into(),
        ..Default::default()
    };
    render_section_header(&row, first, theme, window)
}

fn render_masks_panel(
    app: &NegsApp,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> Vec<AnyElement> {
    let stack = app.model.mask_stack();
    let selected = app.model.selected_mask();
    let selected_index = selected
        .as_ref()
        .and_then(|layer| stack.layers.iter().position(|l| l.id == layer.id));
    let has_layers = !stack.layers.is_empty();
    let has_image = app.model.image.is_some();
    let mut out = vec![];

    out.push(mask_heading("Selection", true, theme, window));
    let actions = div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(8.0))
        .flex()
        .flex_wrap()
        .gap(px(6.0));
    let actions = actions.children([
        ("New brush", MaskSource::Brush, "Starts an empty mask for painting."),
        ("Subject", MaskSource::Subject, "Finds the main subject: a person, an animal or an object. One person on a portrait; a group gives the main subject. Needs ben3/ben3.onnx, mobile_sam_vit_t.onnx or u2net.onnx."),
        ("Background", MaskSource::Background, "Everything except the main subject."),
        ("Sky", MaskSource::Sky, "Finds a blue or overcast sky from its colour and place. No model needed; a warm sunset may need the brush."),
        ("People", MaskSource::People, "Finds faces with InsightFace Buffalo and creates one mask for all detected people."),
        ("Depth near", MaskSource::DepthNear, "The nearest depth band. Needs depth_anything.onnx."),
        ("Depth mid", MaskSource::DepthMiddle, "The middle depth band."),
        ("Depth far", MaskSource::DepthFar, "The farthest depth band."),
    ]
    .into_iter()
    .map(|(label, source, tooltip)| {
        render_outlined_button(
            format!("mask-{}", source.key()),
            label,
            has_image,
            Some(tooltip.into()),
            theme,
            cx,
            move |this, _window, cx| match source {
                MaskSource::Brush => {
                    let (w, h) = if this.model.source_size.0 > 0 {
                        this.model.source_size
                    } else {
                        (negs_app::masks::DEFAULT_MASK_SIDE, negs_app::masks::DEFAULT_MASK_SIDE)
                    };
                    let image = negs_app::masks::blank_for(w, h);
                    let _ = this.model.add_mask(MaskSource::Brush, &image);
                    this.canvas.cancel_mask_stroke();
                    this.after_model_update(cx);
                    cx.notify();
                }
                MaskSource::Sky => crate::masks_ai::begin_sky(this, cx),
                source => crate::masks_ai::begin(this, source, cx),
            },
        )
    }));
    out.push(actions.into_any_element());
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(8.0))
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .child(render_outlined_button(
                "mask-undo",
                "Undo mask",
                app.model.mask_can_undo(),
                Some("Undoes the last mask edit only.".into()),
                theme,
                cx,
                |this, _window, cx| {
                    if this.model.undo_mask() {
                        this.canvas.cancel_mask_stroke();
                        this.after_model_update(cx);
                        cx.notify();
                    }
                },
            ))
            .child(render_outlined_button(
                "mask-redo",
                "Redo mask",
                app.model.mask_can_redo(),
                Some("Redoes the last undone mask edit.".into()),
                theme,
                cx,
                |this, _window, cx| {
                    if this.model.redo_mask() {
                        this.canvas.cancel_mask_stroke();
                        this.after_model_update(cx);
                        cx.notify();
                    }
                },
            ))
            .into_any_element(),
    );

    out.push(mask_heading("Select object", false, theme, window));
    let selecting = app.mask_selecting;
    let mut prompt_row = div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(6.0))
        .flex()
        .flex_wrap()
        .gap(px(6.0));
    prompt_row = prompt_row.child(render_outlined_button(
        "mask-select-object",
        if selecting {
            "Selecting…"
        } else {
            "Select object"
        },
        has_image,
        Some("Clicks on the photograph become SAM 2.1 prompts and run at once.".into()),
        theme,
        cx,
        |this, _window, cx| {
            this.mask_selecting = !this.mask_selecting;
            if this.mask_selecting {
                this.canvas.cancel_mask_stroke();
            }
            cx.notify();
        },
    ));
    for mode in [PromptMode::Point, PromptMode::Path, PromptMode::Box] {
        let current = app.mask_prompt.mode == mode;
        prompt_row = prompt_row.child(render_outlined_button(
            format!("mask-prompt-{}", mode.title().to_ascii_lowercase()),
            if current {
                format!("✓ {}", mode.title())
            } else {
                mode.title().into()
            },
            has_image,
            Some(match mode {
                PromptMode::Point => "Each click adds one positive or negative point.".into(),
                PromptMode::Path => "Drag a line over the object.".into(),
                PromptMode::Box => "Drag a box around the object.".into(),
            }),
            theme,
            cx,
            move |this, _window, cx| {
                crate::masks_ai::snapshot_prompt(this);
                this.mask_prompt.mode = mode;
                this.mask_selecting = true;
                this.mask_prompt.clear();
                this.mask_candidate = None;
                this.mask_candidate_source = None;
                this.mask_candidate_revision = this.mask_candidate_revision.wrapping_add(1);
                cx.notify();
            },
        ));
    }
    for polarity in [PromptPolarity::Add, PromptPolarity::Subtract] {
        let current = app.mask_prompt.polarity == polarity;
        prompt_row = prompt_row.child(render_outlined_button(
            format!("mask-polarity-{}", polarity.title().to_ascii_lowercase()),
            if current {
                format!("✓ {}", polarity.title())
            } else {
                polarity.title().into()
            },
            has_image,
            Some(match polarity {
                PromptPolarity::Add => "Clicks add this area to the selection.".into(),
                PromptPolarity::Subtract => "Clicks remove this area from the selection.".into(),
            }),
            theme,
            cx,
            move |this, _window, cx| {
                crate::masks_ai::snapshot_prompt(this);
                this.mask_prompt.polarity = polarity;
                cx.notify();
            },
        ));
    }
    for level in 0..3u8 {
        let label = negs_app::masks::CLICK_LEVELS[level as usize].0;
        let current = app.mask_prompt.level == level;
        prompt_row = prompt_row.child(render_outlined_button(
            format!("mask-level-{}", label.to_ascii_lowercase()),
            if current {
                format!("✓ {label}")
            } else {
                label.into()
            },
            has_image,
            Some(match level {
                0 => "Small region around the click.".into(),
                1 => "Medium region around the click.".into(),
                _ => "Large region around the click.".into(),
            }),
            theme,
            cx,
            move |this, _window, cx| {
                crate::masks_ai::snapshot_prompt(this);
                this.mask_prompt.level = level;
                this.mask_candidate = None;
                this.mask_candidate_source = None;
                this.mask_candidate_revision = this.mask_candidate_revision.wrapping_add(1);
                cx.notify();
            },
        ));
    }
    prompt_row = prompt_row
        .child(render_outlined_button(
            "mask-prompt-clear",
            "Clear",
            app.mask_prompt.has_prompts()
                || app.mask_candidate.is_some()
                || !app.mask_tool_undo.is_empty(),
            Some("Removes all prompts for the next object.".into()),
            theme,
            cx,
            |this, _window, cx| {
                crate::masks_ai::snapshot_prompt(this);
                this.mask_prompt.clear();
                this.mask_candidate = None;
                this.mask_candidate_source = None;
                this.mask_candidate_revision = this.mask_candidate_revision.wrapping_add(1);
                cx.notify();
            },
        ))
        .child(render_outlined_button(
            "mask-prompt-undo",
            "Undo",
            !app.mask_tool_undo.is_empty(),
            Some("Undoes the last prompt step in this tool.".into()),
            theme,
            cx,
            |this, _window, cx| {
                crate::masks_ai::undo_prompt(this);
                cx.notify();
            },
        ))
        .child(render_outlined_button(
            "mask-prompt-redo",
            "Redo",
            !app.mask_tool_redo.is_empty(),
            Some("Redoes the last undone prompt step.".into()),
            theme,
            cx,
            |this, _window, cx| {
                crate::masks_ai::redo_prompt(this);
                cx.notify();
            },
        ));
    out.push(prompt_row.into_any_element());
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(6.0))
            .flex()
            .gap(px(6.0))
            .child(render_outlined_button(
                "mask-confirm",
                "Confirm",
                app.mask_candidate.is_some() && !app.masks_ai.running,
                Some("Adds the selected object to the mask list as one undo step.".into()),
                theme,
                cx,
                |this, _window, cx| crate::masks_ai::confirm_candidate(this, cx),
            ))
            .into_any_element(),
    );
    let prompt_count = app.mask_prompt.points.len()
        + app.mask_prompt.path.len()
        + usize::from(app.mask_prompt.box_start.is_some());
    let prompt_hint = if app.mask_candidate.is_some() {
        "Object ready. Press Confirm to add it.".to_string()
    } else if app.masks_ai.running {
        "Mask inference is running…".to_string()
    } else if selecting {
        format!(
            "{} · {} · {} · {prompt_count} prompt{} — SAM runs on each click or drag.",
            app.mask_prompt.mode.title(),
            app.mask_prompt.polarity.title(),
            app.mask_prompt.level_title(),
            if prompt_count == 1 { "" } else { "s" }
        )
    } else {
        "Select object to click a point or drag a path or box on the photograph.".to_string()
    };
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(8.0))
            .text_size(px(11.0))
            .text_color(theme.dim)
            .child(prompt_hint)
            .into_any_element(),
    );
    if app.masks_ai.running {
        let running = div()
            .mx(px(GUTTER))
            .mb(px(6.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(theme.accent)
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .w_full()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(11.0))
                    .text_color(theme.accent)
                    .child(crate::masks_ai::status_line(app)),
            )
            .child(
                div()
                    .w_full()
                    .h(px(2.0))
                    .rounded(px(1.0))
                    .bg(theme.line)
                    .overflow_hidden()
                    .child(div().w(px(120.0)).h_full().bg(theme.accent)),
            )
            .child(render_outlined_button(
                "mask-cancel",
                "Cancel",
                true,
                Some("Stops the running mask inference.".into()),
                theme,
                cx,
                |this, _window, cx| crate::masks_ai::cancel_running(this, cx),
            ));
        out.push(running.into_any_element());
    } else if app.masks_ai.retry.is_some() {
        out.push(
            div()
                .w_full()
                .px(px(GUTTER))
                .pb(px(6.0))
                .child(render_outlined_button(
                    "mask-retry",
                    "Retry",
                    true,
                    Some("Runs the failed mask inference again.".into()),
                    theme,
                    cx,
                    |this, _window, cx| crate::masks_ai::retry_last(this, cx),
                ))
                .into_any_element(),
        );
    }

    if let Some(layer) = &selected {
        out.push(
            div()
                .w_full()
                .px(px(GUTTER))
                .pb(px(5.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(render_edit_dot(theme))
                .child(
                    div()
                        .flex_1()
                        .font(theme.ui_font(FontWeight::NORMAL))
                        .text_size(px(12.0))
                        .text_color(theme.paper)
                        .child(format!(
                            "{} · {}",
                            selected_index.map_or_else(|| layer.name(), |index| layer.label(index)),
                            if layer.has_image() { "mask" } else { "empty" }
                        )),
                )
                .child(render_word_button(
                    "mask-invert",
                    "Invert",
                    12.5,
                    layer.has_image(),
                    None,
                    theme,
                    cx,
                    |this, _window, cx| {
                        if let Some(layer) = this.model.selected_mask() {
                            this.model.invert_mask(&layer.id);
                            this.canvas.cancel_mask_stroke();
                            this.after_model_update(cx);
                            cx.notify();
                        }
                    },
                ))
                .child(render_word_button(
                    "mask-remove",
                    "Remove",
                    12.5,
                    true,
                    None,
                    theme,
                    cx,
                    |this, _window, cx| {
                        if let Some(layer) = this.model.selected_mask() {
                            this.model.remove_mask(&layer.id);
                            this.canvas.cancel_mask_stroke();
                            this.after_model_update(cx);
                            cx.notify();
                        }
                    },
                ))
                .child(render_word_button(
                    "mask-remove-all",
                    "Remove all",
                    12.5,
                    has_layers,
                    Some("Removes every mask on this photograph.".into()),
                    theme,
                    cx,
                    |this, _window, cx| {
                        if this.model.clear_masks() {
                            this.canvas.cancel_mask_stroke();
                            this.after_model_update(cx);
                            cx.notify();
                        }
                    },
                ))
                .into_any_element(),
        );
    }

    if !stack.layers.is_empty() {
        let list = div().w_full().px(px(GUTTER)).pb(px(8.0)).flex().flex_col();
        out.push(
            list.children(stack.layers.iter().enumerate().map(|(index, layer)| {
                let id = layer.id.clone();
                let current = selected.as_ref().is_some_and(|s| s.id == layer.id);
                div()
                    .id(SharedString::from(format!("mask-layer-{}", layer.id)))
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .cursor_pointer()
                    .when(current, |el| el.text_color(theme.paper))
                    .when(!current, |el| el.text_color(theme.dim))
                    .hover(|s| s.text_color(theme.paper))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.model.choose_mask(&id);
                        this.canvas.cancel_mask_stroke();
                        cx.notify();
                    }))
                    .child(if current { "●" } else { "○" })
                    .child(
                        div()
                            .flex_1()
                            .font(theme.ui_font(FontWeight::NORMAL))
                            .text_size(px(12.0))
                            .child(if layer.has_patch() {
                                format!("{} (repaired)", layer.label(index))
                            } else {
                                layer.label(index)
                            }),
                    )
                    .when(layer.corrections() > 0, |el| {
                        el.child(format!("{} edits", layer.corrections()))
                    })
                    .into_any_element()
            }))
            .into_any_element(),
        );
    }

    out.push(mask_heading("Brush", false, theme, window));
    let brush_row = div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(6.0))
        .flex()
        .gap(px(6.0))
        .child(render_outlined_button(
            "mask-add",
            "Add",
            selected.as_ref().is_some_and(|l| l.has_image()),
            None,
            theme,
            cx,
            |this, _window, cx| {
                this.model.prefs.mask_brush_erase = false;
                this.model.prefs.save();
                cx.notify();
            },
        ))
        .child(render_outlined_button(
            "mask-erase",
            "Erase",
            selected.as_ref().is_some_and(|l| l.has_image()),
            None,
            theme,
            cx,
            |this, _window, cx| {
                this.model.prefs.mask_brush_erase = true;
                this.model.prefs.save();
                cx.notify();
            },
        ))
        .child(
            div()
                .flex_1()
                .text_size(px(11.0))
                .text_color(theme.dim)
                .child(if app.model.prefs.mask_brush_erase {
                    "Erase"
                } else {
                    "Add"
                }),
        )
        .into_any_element();
    out.push(brush_row);
    out.push(mask_slider(
        app,
        MASK_BRUSH_ROW,
        "Brush size",
        selected.as_ref(),
        theme,
        window,
        cx,
    ));

    out.push(mask_heading("Overlay", false, theme, window));
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(render_tick_box(
                "mask-overlay".into(),
                app.model.prefs.mask_overlay,
                true,
                theme,
                cx,
                |this, on, _window, cx| {
                    this.model.prefs.mask_overlay = on;
                    this.model.prefs.save();
                    cx.notify();
                },
            ))
            .child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(12.0))
                    .text_color(theme.label)
                    .child("Show mask"),
            )
            .into_any_element(),
    );
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(6.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(render_tick_box(
                "mask-show-selection".into(),
                app.model.prefs.mask_show_selection,
                true,
                theme,
                cx,
                |this, on, _window, cx| {
                    this.model.prefs.mask_show_selection = on;
                    this.model.prefs.save();
                    cx.notify();
                },
            ))
            .child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(12.0))
                    .text_color(theme.label)
                    .child("Show selection"),
            )
            .into_any_element(),
    );
    out.push(mask_slider(
        app,
        MASK_OPACITY_ROW,
        "Opacity",
        selected.as_ref(),
        theme,
        window,
        cx,
    ));

    out.push(mask_heading("Repair", false, theme, window));
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(8.0))
            .flex()
            .gap(px(6.0))
            .child(render_outlined_button(
                "mask-erase-object",
                if app.erase.running {
                    "Erasing…"
                } else {
                    "Erase"
                },
                has_image && selected.as_ref().is_some_and(|l| l.has_image()) && !app.erase.running,
                Some(
                    "Fills the painted area with AI inpainting. Needs the optional Retouch engine."
                        .into(),
                ),
                theme,
                cx,
                |this, _window, cx| crate::erase::begin(this, cx),
            ))
            .child(render_outlined_button(
                "mask-heal",
                "Heal",
                has_image && selected.as_ref().is_some_and(|l| l.has_image()),
                Some(
                    "Finds a clean nearby source and blends its tone into the painted spot.".into(),
                ),
                theme,
                cx,
                |this, _window, cx| heal_selected_mask(this, true, cx),
            ))
            .child(render_outlined_button(
                "mask-clone",
                "Clone",
                has_image && selected.as_ref().is_some_and(|l| l.has_image()),
                Some("Copies a clean nearby source exactly.".into()),
                theme,
                cx,
                |this, _window, cx| heal_selected_mask(this, false, cx),
            ))
            .into_any_element(),
    );
    if let Some(status) = &app.erase.status {
        out.push(
            div()
                .w_full()
                .px(px(GUTTER))
                .pb(px(6.0))
                .font(theme.ui_font(FontWeight::NORMAL))
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_color(if app.erase.running {
                    theme.accent
                } else {
                    theme.dim
                })
                .child(status.clone())
                .into_any_element(),
        );
    }

    if selected.is_some() {
        out.push(mask_heading("Edge", false, theme, window));
        for field in MaskField::EDGE {
            let index = MaskField::ALL
                .iter()
                .position(|it| *it == field)
                .unwrap_or(0);
            out.push(mask_slider(
                app,
                MASK_FIELD_ROW + index as RowId,
                field.title(),
                selected.as_ref(),
                theme,
                window,
                cx,
            ));
        }
        out.push(mask_heading("Range", false, theme, window));
        out.push(mask_range_bar(app, theme, window, 0, cx));
        out.push(mask_slider(
            app,
            MASK_RANGE_ROW,
            RangeParam::LuminanceSoftness.title(),
            selected.as_ref(),
            theme,
            window,
            cx,
        ));
        out.push(mask_range_bar(app, theme, window, 1, cx));
        out.push(mask_slider(
            app,
            MASK_RANGE_ROW + 1,
            RangeParam::HueSoftness.title(),
            selected.as_ref(),
            theme,
            window,
            cx,
        ));
        out.push(mask_slider(
            app,
            MASK_RANGE_ROW + 2,
            RangeParam::MinChroma.title(),
            selected.as_ref(),
            theme,
            window,
            cx,
        ));
        out.push(mask_heading("Adjustments", false, theme, window));
        for field in MaskField::ADJUST {
            let index = MaskField::ALL
                .iter()
                .position(|it| *it == field)
                .unwrap_or(0);
            out.push(mask_slider(
                app,
                MASK_FIELD_ROW + index as RowId,
                field.title(),
                selected.as_ref(),
                theme,
                window,
                cx,
            ));
        }
    } else {
        out.push(
            div()
                .px(px(GUTTER))
                .pt(px(12.0))
                .text_size(px(12.0))
                .text_color(theme.dim)
                .child("New brush starts a mask. Subject and Background use the local BEN3 matte. Select object uses SAM 2.1 with clicks on the photograph.")
                .into_any_element(),
        );
    }
    out.push(
        div()
            .px(px(GUTTER))
            .pt(px(10.0))
            .text_size(px(11.0))
            .text_color(theme.dim)
            .child(crate::masks_ai::status_line(app))
            .into_any_element(),
    );
    out.push(
        div()
            .px(px(GUTTER))
            .pt(px(8.0))
            .pb(px(10.0))
            .child(render_outlined_button(
                "mask-open-models",
                "Open AI Models",
                true,
                Some("Opens Settings › AI Models to download mask models.".into()),
                theme,
                cx,
                |this, _window, cx| crate::masks_ai::open_models(this, cx),
            ))
            .into_any_element(),
    );
    out
}

const MASK_RANGE_INSET: f32 = 7.0;

fn mask_range_kind_bounds(app: &InspectorState, kind: u8) -> Bounds<Pixels> {
    let bounds = if kind == 0 {
        app.mask_luma_bounds.borrow().as_ref().copied()
    } else {
        app.mask_hue_bounds.borrow().as_ref().copied()
    };
    bounds.unwrap_or_default()
}

fn smooth_range(edge0: f32, edge1: f32, value: f32) -> f32 {
    if edge1 <= edge0 {
        return if value < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Selection weight at one track value, as the engine gates the mask.
fn range_weight(kind: u8, value: f32, low: f32, high: f32, soft: f32) -> f32 {
    if kind == 0 {
        if low <= 0.0 && high >= 1.0 {
            return 1.0;
        }
        let soft = soft.max(0.001);
        smooth_range(low - soft, low, value) * (1.0 - smooth_range(high, high + soft, value))
    } else if low <= 0.0 && high >= 360.0 {
        1.0
    } else {
        let width = if high >= low {
            high - low
        } else {
            360.0 - low + high
        };
        let offset = (value - low).rem_euclid(360.0);
        let distance = if offset <= width {
            0.0
        } else {
            (offset - width).min(360.0 - offset)
        };
        1.0 - smooth_range(0.0, soft.max(0.01), distance)
    }
}

fn range_span(kind: u8) -> f32 {
    if kind == 0 { 1.0 } else { 360.0 }
}

fn range_values(app: &NegsApp, kind: u8) -> Option<(f32, f32, f32)> {
    let layer = app.model.selected_mask()?;
    if kind == 0 {
        Some((
            layer.luminance_range[0],
            layer.luminance_range[1],
            layer.luminance_softness,
        ))
    } else {
        Some((layer.hue_range[0], layer.hue_range[1], layer.hue_softness))
    }
}

fn apply_range(app: &mut NegsApp, kind: u8, low: f32, high: f32, action: &'static str) {
    let Some(layer) = app.model.selected_mask() else {
        return;
    };
    let (mut luma, mut hue) = (layer.luminance_range, layer.hue_range);
    if kind == 0 {
        let low = low.clamp(0.0, 1.0);
        let high = high.clamp(0.0, 1.0);
        luma = [low.min(high), low.max(high)];
    } else {
        hue = [low.clamp(0.0, 360.0), high.clamp(0.0, 360.0)];
    }
    app.model.set_mask_range(&layer.id, luma, hue, action);
}

fn mask_range_value_at(bounds: Bounds<Pixels>, kind: u8, x: f32) -> f32 {
    let width = f32::from(bounds.size.width).max(1.0);
    (((x - f32::from(bounds.origin.x)) / width).clamp(0.0, 1.0)) * range_span(kind)
}

fn mask_range_down(
    app: &mut NegsApp,
    kind: u8,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    cx.stop_propagation();
    app.inspector.close_popovers();
    window.focus(&app.inspector.mask_range_focus, cx);
    let Some((low, high, _)) = range_values(app, kind) else {
        return;
    };
    let bounds = mask_range_kind_bounds(&app.inspector, kind);
    if event.click_count >= 2 {
        let (luma, hue) = if kind == 0 {
            (
                [0.0, 1.0],
                app.model
                    .selected_mask()
                    .map(|l| l.hue_range)
                    .unwrap_or([0.0, 360.0]),
            )
        } else {
            (
                app.model
                    .selected_mask()
                    .map(|l| l.luminance_range)
                    .unwrap_or([0.0, 1.0]),
                [0.0, 360.0],
            )
        };
        if let Some(layer) = app.model.selected_mask() {
            app.model
                .set_mask_range(&layer.id, luma, hue, "Reset Mask Range");
            app.after_model_update(cx);
            cx.notify();
        }
        return;
    }
    let width = f32::from(bounds.size.width).max(1.0);
    let x0 = f32::from(bounds.origin.x);
    let cursor = f32::from(event.position.x);
    let span = range_span(kind);
    let lx = x0 + (low / span).clamp(0.0, 1.0) * width;
    let hx = x0 + (high / span).clamp(0.0, 1.0) * width;
    let value = mask_range_value_at(bounds, kind, cursor);
    let near_low = (cursor - lx).abs();
    let near_high = (cursor - hx).abs();
    let inside = if kind == 0 {
        cursor >= lx && cursor <= hx
    } else if high >= low {
        cursor >= lx && cursor <= hx
    } else {
        cursor >= lx || cursor <= hx
    };
    let part = if near_low <= 8.0 && near_low <= near_high {
        0
    } else if near_high <= 8.0 {
        1
    } else if inside
        && !(kind == 0 && low <= 0.0 && high >= 1.0)
        && !(kind == 1 && low <= 0.0 && high >= 360.0)
    {
        2
    } else if (value - low).abs() <= (value - high).abs() {
        0
    } else {
        1
    };
    app.inspector.mask_range_drag = Some(MaskRangeDrag {
        kind,
        part,
        press_x: cursor,
        start_low: low,
        start_high: high,
    });
    app.inspector.mask_range_focus_part = Some((
        kind,
        if part == 0 || (part == 2 && near_low <= near_high) {
            0
        } else {
            1
        },
    ));
    app.model.begin_interaction();
    cx.notify();
}

fn mask_range_move(app: &mut NegsApp, event: &MouseMoveEvent, cx: &mut Context<NegsApp>) {
    let Some(drag) = app.inspector.mask_range_drag else {
        return;
    };
    if event.pressed_button.is_none() {
        return;
    }
    let kind = drag.kind;
    let bounds = mask_range_kind_bounds(&app.inspector, kind);
    let width = f32::from(bounds.size.width).max(1.0);
    let fine = if event.modifiers.shift { 0.1 } else { 1.0 };
    let delta = (f32::from(event.position.x) - drag.press_x) / width * range_span(kind) * fine;
    let (low, high) = if kind == 0 {
        let gap = 0.01;
        match drag.part {
            0 => (
                (drag.start_low + delta).clamp(0.0, drag.start_high - gap),
                drag.start_high,
            ),
            1 => (
                drag.start_low,
                (drag.start_high + delta).clamp(drag.start_low + gap, 1.0),
            ),
            _ => {
                let shift = delta.clamp(-drag.start_low, 1.0 - drag.start_high);
                (drag.start_low + shift, drag.start_high + shift)
            }
        }
    } else {
        match drag.part {
            0 => ((drag.start_low + delta).clamp(0.0, 360.0), drag.start_high),
            1 => (drag.start_low, (drag.start_high + delta).clamp(0.0, 360.0)),
            _ => {
                if drag.start_low > drag.start_high {
                    (
                        ((drag.start_low + delta).rem_euclid(360.0)),
                        ((drag.start_high + delta).rem_euclid(360.0)),
                    )
                } else {
                    let shift = delta.clamp(-drag.start_low, 360.0 - drag.start_high);
                    (drag.start_low + shift, drag.start_high + shift)
                }
            }
        }
    };
    apply_range(app, kind, low, high, "Adjust Mask Range");
    app.after_model_update(cx);
    cx.notify();
}

fn mask_range_up(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.inspector.mask_range_drag.take().is_some() {
        app.model.end_interaction("Adjust Mask Range");
        cx.notify();
    }
}

fn mask_range_step(app: &mut NegsApp, kind: u8, part: u8, steps: f32, cx: &mut Context<NegsApp>) {
    let Some((low, high, _)) = range_values(app, kind) else {
        return;
    };
    let span = range_span(kind);
    let (low, high) = if kind == 0 {
        match part {
            0 => ((low + steps).clamp(0.0, high - 0.01), high),
            1 => (low, (high + steps).clamp(low + 0.01, 1.0)),
            _ => {
                let shift = steps.clamp(-low, 1.0 - high);
                (low + shift, high + shift)
            }
        }
    } else {
        match part {
            0 => (((low + steps).rem_euclid(span)), high),
            1 => (low, ((high + steps).rem_euclid(span))),
            _ => (
                ((low + steps).rem_euclid(span)),
                ((high + steps).rem_euclid(span)),
            ),
        }
    };
    app.model.begin_interaction();
    apply_range(app, kind, low, high, "Adjust Mask Range");
    app.model.end_interaction("Adjust Mask Range");
    app.after_model_update(cx);
    cx.notify();
}

fn mask_range_keys(app: &mut NegsApp, event: &KeyDownEvent, cx: &mut Context<NegsApp>) {
    let Some((kind, part)) = app.inspector.mask_range_focus_part else {
        return;
    };
    let key = event.keystroke.key.as_str();
    let dir = match key {
        "left" => -1.0,
        "right" => 1.0,
        _ => return,
    };
    cx.stop_propagation();
    let fine = if event.keystroke.modifiers.shift {
        0.1
    } else {
        1.0
    };
    let step = if kind == 0 { 0.01 } else { 1.0 } * dir * fine;
    mask_range_step(app, kind, part, step, cx);
}

fn mask_range_scroll(app: &mut NegsApp, kind: u8, event: &ScrollEvent, cx: &mut Context<NegsApp>) {
    let dy = match event.delta {
        ScrollDelta::Pixels(pixels) => f32::from(pixels.y),
        ScrollDelta::Lines(lines) => lines.y as f32 * 28.0,
    };
    if dy.abs() < 0.01 {
        return;
    }
    cx.stop_propagation();
    let bounds = mask_range_kind_bounds(&app.inspector, kind);
    let Some((low, high, _)) = range_values(app, kind) else {
        return;
    };
    let span = range_span(kind);
    let width = f32::from(bounds.size.width).max(1.0);
    let lx = f32::from(bounds.origin.x) + (low / span).clamp(0.0, 1.0) * width;
    let hx = f32::from(bounds.origin.x) + (high / span).clamp(0.0, 1.0) * width;
    let cursor = f32::from(event.position.x);
    let part = if (cursor - lx).abs() <= (cursor - hx).abs() {
        0
    } else {
        1
    };
    let fine = if event.modifiers.shift { 0.1 } else { 1.0 };
    let step = if kind == 0 { 0.01 } else { 1.0 } * dy.signum() * fine;
    app.inspector.mask_range_focus_part = Some((kind, part));
    mask_range_step(app, kind, part, step, cx);
}

fn mask_range_field_key(
    app: &mut NegsApp,
    event: &KeyDownEvent,
    which: usize,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    let outcome = {
        let mut fields = app.inspector.mask_range_fields.borrow_mut();
        fields[which].handle_key_event(event, cx)
    };
    match outcome {
        TextInputOutcome::Commit(_) | TextInputOutcome::Changed => {
            let text = app.inspector.mask_range_fields.borrow()[which]
                .text()
                .trim()
                .to_string();
            if let Ok(number) = text.parse::<f32>() {
                let kind = if which < 2 { 0u8 } else { 1u8 };
                let high = which % 2 == 1;
                if let Some(layer) = app.model.selected_mask() {
                    let mut luma = layer.luminance_range;
                    let mut hue = layer.hue_range;
                    if kind == 0 {
                        let value = (number / 100.0).clamp(0.0, 1.0);
                        if high {
                            luma[1] = value.max(luma[0]);
                        } else {
                            luma[0] = value.min(luma[1]);
                        }
                    } else {
                        let value = number.clamp(0.0, 360.0);
                        if high {
                            hue[1] = value;
                        } else {
                            hue[0] = value;
                        }
                    }
                    app.model
                        .set_mask_range(&layer.id, luma, hue, "Adjust Mask Range");
                    app.after_model_update(cx);
                }
            }
            if matches!(outcome, TextInputOutcome::Commit(_)) {
                window.focus(&app.inspector.mask_range_focus, cx);
            }
        }
        TextInputOutcome::Cancel => {
            let synced = app.inspector.mask_range_synced.borrow()[which].clone();
            app.inspector.mask_range_fields.borrow_mut()[which].sync_external(synced);
            window.focus(&app.inspector.mask_range_focus, cx);
        }
        _ => {}
    }
    cx.stop_propagation();
    cx.notify();
}

#[allow(clippy::too_many_arguments)]
fn mask_range_bar(
    app: &NegsApp,
    theme: &GpuiTheme,
    window: &Window,
    kind: u8,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let Some(layer) = app.model.selected_mask() else {
        return div().into_any_element();
    };
    let (low, high, soft, title) = if kind == 0 {
        (
            layer.luminance_range[0],
            layer.luminance_range[1],
            layer.luminance_softness,
            "Luminance Range",
        )
    } else {
        (
            layer.hue_range[0],
            layer.hue_range[1],
            layer.hue_softness,
            "Hue Range",
        )
    };
    let span = range_span(kind);
    let low_f = (low / span).clamp(0.0, 1.0);
    let high_f = (high / span).clamp(0.0, 1.0);
    let wraps = kind == 1 && low > high;
    let texts = [
        if kind == 0 {
            format!("{:.1}", layer.luminance_range[0] * 100.0)
        } else {
            format!("{:.1}", layer.hue_range[0])
        },
        if kind == 0 {
            format!("{:.1}", layer.luminance_range[1] * 100.0)
        } else {
            format!("{:.1}", layer.hue_range[1])
        },
    ];
    let base = if kind == 0 { 0 } else { 2 };
    // Keep the numeric fields in step with the mask unless one has focus.
    {
        let mut synced = app.inspector.mask_range_synced.borrow_mut();
        let mut fields = app.inspector.mask_range_fields.borrow_mut();
        for (offset, value) in texts.iter().enumerate() {
            let index = base + offset;
            if !fields[index].is_focused(window) && synced[index] != *value {
                fields[index].sync_external(value.clone());
                synced[index] = value.clone();
            }
            if fields[index].is_focused(window) {
                synced[index] = value.clone();
            }
        }
    }
    let mut field = |index: usize| {
        let state = app.inspector.mask_range_fields.borrow();
        render_text_input(
            SharedString::from(format!("mask-range-field-{index}")),
            &state[index],
            TextInputStyle {
                width: 54.0,
                height: 22.0,
                font_size: 10.5,
                ..Default::default()
            },
            theme,
            window,
            cx,
            move |this, event, window, cx| mask_range_field_key(this, event, index, window, cx),
            move |this, window, cx| {
                this.inspector.mask_range_fields.borrow()[index]
                    .focus_handle
                    .focus(window, cx);
            },
        )
    };
    let low_field = field(base);
    let high_field = field(base + 1);
    let entity = cx.entity().clone();
    let store = if kind == 0 {
        app.inspector.mask_luma_bounds.clone()
    } else {
        app.inspector.mask_hue_bounds.clone()
    };
    let (accent, panel) = (theme.accent, theme.panel);
    let bar = canvas(
        move |bounds: Bounds<Pixels>, _window, cx: &mut gpui::App| {
            let width = (f32::from(bounds.size.width) - 2.0 * MASK_RANGE_INSET).max(1.0);
            let inset = Bounds {
                origin: point(bounds.origin.x + px(MASK_RANGE_INSET), bounds.origin.y),
                size: size(px(width), bounds.size.height),
            };
            let store = store.clone();
            entity.update(cx, |_app, _cx| {
                store.replace(Some(inset));
            });
            bounds
        },
        move |bounds: Bounds<Pixels>, _: Bounds<Pixels>, window, _cx| {
            let x0 = f32::from(bounds.origin.x) + MASK_RANGE_INSET;
            let w = (f32::from(bounds.size.width) - 2.0 * MASK_RANGE_INSET).max(1.0);
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let track_h = 14.0f32;
            let segments = 128usize;
            for index in 0..segments {
                let t = index as f32 / (segments - 1) as f32;
                let seg_x = x0 + w * index as f32 / segments as f32;
                let seg_w = w / segments as f32 + 0.6;
                let color = if kind == 0 {
                    let v = (t * 255.0).round() as u32;
                    gpui::rgb((v << 16) | (v << 8) | v)
                } else {
                    let hue = t * 360.0;
                    let (r, g, b) = hue_to_rgb(hue);
                    gpui::rgb((r << 16) | (g << 8) | b)
                };
                window.paint_quad(fill(
                    Bounds {
                        origin: point(px(seg_x), px(cy - track_h * 0.5)),
                        size: size(px(seg_w), px(track_h)),
                    },
                    color,
                ));
                let value = t * span;
                let weight = range_weight(kind, value, low, high, soft);
                if weight < 0.999 {
                    window.paint_quad(fill(
                        Bounds {
                            origin: point(px(seg_x), px(cy - track_h * 0.5)),
                            size: size(px(seg_w), px(track_h)),
                        },
                        gpui::rgb(0x000000).alpha((1.0 - weight) * 0.62),
                    ));
                }
            }
            let lx = x0 + low_f * w;
            let hx = x0 + high_f * w;
            let mut frame = |x: f32, width: f32| {
                if width <= 0.0 {
                    return;
                }
                let bounds = Bounds {
                    origin: point(px(x), px(cy - track_h * 0.5 - 1.0)),
                    size: size(px(width), px(track_h + 2.0)),
                };
                for edge in [
                    Bounds {
                        origin: bounds.origin,
                        size: size(bounds.size.width, px(1.0)),
                    },
                    Bounds {
                        origin: point(
                            bounds.origin.x,
                            bounds.origin.y + bounds.size.height - px(1.0),
                        ),
                        size: size(bounds.size.width, px(1.0)),
                    },
                    Bounds {
                        origin: bounds.origin,
                        size: size(px(1.0), bounds.size.height),
                    },
                    Bounds {
                        origin: point(
                            bounds.origin.x + bounds.size.width - px(1.0),
                            bounds.origin.y,
                        ),
                        size: size(px(1.0), bounds.size.height),
                    },
                ] {
                    window.paint_quad(fill(edge, accent));
                }
            };
            if wraps {
                frame(lx, x0 + w - lx);
                frame(x0, hx - x0);
            } else {
                frame(lx, hx - lx);
            }
            for x in [lx, hx] {
                let half = 3.0f32;
                let handle_h = track_h + 8.0;
                window.paint_quad(quad(
                    Bounds {
                        origin: point(px(x - half), px(cy - handle_h * 0.5)),
                        size: size(px(half * 2.0), px(handle_h)),
                    },
                    Corners::all(px(2.0)),
                    panel,
                    Edges::all(px(1.0)),
                    accent,
                    BorderStyle::Solid,
                ));
            }
        },
    );
    let focus_handle = app.inspector.mask_range_focus.clone();
    div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(6.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .child(
                    div()
                        .font(theme.ui_font(FontWeight::NORMAL))
                        .text_size(px(11.5))
                        .text_color(theme.label)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .child(low_field)
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.dim)
                                .child(if kind == 0 { "–" } else { "°–" }),
                        )
                        .child(high_field)
                        .when(kind == 1, |d| {
                            d.child(div().text_size(px(10.0)).text_color(theme.dim).child("°"))
                        }),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("mask-range-{kind}")))
                .track_focus(&focus_handle)
                .relative()
                .w_full()
                .h(px(26.0))
                .cursor_pointer()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                    mask_range_keys(this, event, cx)
                }))
                .on_scroll(cx.listener(move |this, event: &ScrollEvent, _window, cx| {
                    mask_range_scroll(this, kind, event, cx)
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        mask_range_down(this, kind, event, window, cx)
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                    mask_range_move(this, event, cx)
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _event: &MouseUpEvent, _window, cx| mask_range_up(this, cx)),
                )
                .child(bar.absolute().inset_0()),
        )
        .into_any_element()
}

fn hue_to_rgb(hue: f32) -> (u32, u32, u32) {
    let h = hue.rem_euclid(360.0) / 60.0;
    let sector = h.floor() as i32;
    let f = h - h.floor();
    let (q, t) = (255.0 * (1.0 - f), 255.0 * f);
    let (r, g, b) = match sector.rem_euclid(6) {
        0 => (255.0, t, 0.0),
        1 => (q, 255.0, 0.0),
        2 => (0.0, 255.0, t),
        3 => (0.0, q, 255.0),
        4 => (t, 0.0, 255.0),
        _ => (255.0, 0.0, q),
    };
    (r.round() as u32, g.round() as u32, b.round() as u32)
}

fn heal_selected_mask(app: &mut NegsApp, heal: bool, cx: &mut Context<NegsApp>) {
    let Some(layer) = app.model.selected_mask().filter(|layer| layer.has_image()) else {
        return;
    };
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgb) = picture.rgb() else {
        let _ = app.ask(
            crate::alert::Alert::error("The preview pixels are not available."),
            cx,
        );
        return;
    };
    if !app.model.heal_mask(&layer.id, &rgb, heal) {
        let _ = app.ask(
            crate::alert::Alert::error("Could not find a matching source area for this spot."),
            cx,
        );
    }
    app.after_model_update(cx);
    cx.notify();
}

// MARK: White balance pad

fn is_white_balance_row(kind: Option<Kind>) -> bool {
    match kind {
        Some(Kind::Choice(_, path, _)) => path == "io.raw_white_balance.mode",
        Some(Kind::Slider(adjustment)) => adjustment.path().starts_with("io.raw_white_balance"),
        _ => false,
    }
}

/// Light › White balance: the RAW pad, its Kelvin and tint, and Reset
/// (`RawWhiteBalancePad` in `Inspector.swift`).
fn render_white_balance_pad(
    app: &NegsApp,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let value = |path: &str| app.model.value(path).clone();
    let (kelvin, tint) = app.model.white_balance_values();
    let changed = [
        "io.raw_white_balance.mode",
        "io.raw_white_balance.temperature",
        "io.raw_white_balance.tint",
    ]
    .iter()
    .any(|path| value(path) != *app.model.default_value(path));
    let labels = |lead: &'static str, middle: String, trail: &'static str| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .font(theme.ui_font(FontWeight::SEMIBOLD))
            .text_size(px(8.5))
            .text_color(theme.dim)
            .child(lead)
            .child(middle)
            .child(trail)
            .into_any_element()
    };
    let top = labels("COOL", format!("{kelvin:.0} K"), "WARM");
    let bottom = labels(
        "GREEN",
        format!("Tint {:.0}", white_balance_tint(tint)),
        "MAGENTA",
    );
    let reset = render_word_button(
        "wb-pad-reset",
        "Reset",
        12.0,
        changed,
        Some("Puts the RAW white balance back where it started.".into()),
        theme,
        cx,
        |this, _window, cx| {
            this.model.reset_white_balance();
            this.after_model_update(cx);
            cx.notify();
        },
    );
    div()
        .w_full()
        .px(px(GUTTER))
        .py(px(6.0))
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .child(
                    div()
                        .font(theme.ui_font(FontWeight::MEDIUM))
                        .text_size(px(11.0))
                        .text_color(theme.dim)
                        .child("RAW balance · before film"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(render_word_button(
                            "wb-pick",
                            if app.inspector.wb_picking { "Picking…" } else { "Pick" },
                            12.0,
                            true,
                            Some("Click a neutral part of the photograph: grey card, white shirt, concrete. Kelvin and tint change to make that spot grey.".into()),
                            theme,
                            cx,
                            |this, _window, cx| {
                                this.inspector.wb_picking = !this.inspector.wb_picking;
                                cx.notify();
                            },
                        ))
                        .child(reset),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(5.0))
                .child(render_wb_preset_button(app, theme, cx, "wb-as-shot", "As Shot", "as_shot"))
                .child(render_wb_preset_button(app, theme, cx, "wb-daylight", "Daylight", "daylight"))
                .child(render_wb_preset_button(app, theme, cx, "wb-tungsten", "Tungsten", "tungsten")),
        )
        .child(top)
        .child(
            crate::widgets::wb_pad::render(
                cx.entity(),
                app.inspector.wb_bounds.clone(),
                kelvin,
                tint,
                true,
                theme.paper,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    let Some(bounds) = *this.inspector.wb_bounds.borrow() else {
                        return;
                    };
                    this.model.begin_interaction();
                    this.inspector.wb_dragging = true;
                    let (temperature, tint) = crate::widgets::wb_pad::position(bounds, event.position);
                    this.model.set_white_balance_pad(temperature, tint);
                    this.after_model_update(cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                if !this.inspector.wb_dragging {
                    return;
                }
                let Some(bounds) = *this.inspector.wb_bounds.borrow() else {
                    return;
                };
                let (temperature, tint) = crate::widgets::wb_pad::position(bounds, event.position);
                this.model.set_white_balance_pad(temperature, tint);
                this.after_model_update(cx);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _event, _window, cx| {
                    if !this.inspector.wb_dragging {
                        return;
                    }
                    this.inspector.wb_dragging = false;
                    this.model.end_interaction("RAW White Balance");
                    this.after_model_update(cx);
                    cx.notify();
                }),
            ),
        )
        .child(bottom)
        .when(app.inspector.wb_picking, |el| {
            el.child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(11.0))
                    .text_color(theme.accent)
                    .child("Click a neutral part of the photo."),
            )
        })
        .into_any_element()
}

fn render_wb_preset_button(
    app: &NegsApp,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    id: &'static str,
    label: &'static str,
    mode: &'static str,
) -> impl IntoElement {
    let active = app.model.value("io.raw_white_balance.mode") == &serde_json::Value::String(mode.into());
    render_outlined_button(
        id,
        if active { format!("✓ {label}") } else { label.into() },
        true,
        Some(format!("Use {label} RAW white balance.").into()),
        theme,
        cx,
        move |this, _window, cx| {
            this.model.set_white_balance_preset(mode, label);
            this.after_model_update(cx);
            cx.notify();
        },
    )
}

/// The tint as the pad's signed amount.
fn white_balance_tint(tint: f64) -> f64 {
    negs_app::white_balance::tint_amount(tint).round()
}

// MARK: Retouch

fn retouch_row(row_id: RowId) -> bool {
    crate::retouch::RetouchSlider::from_id(row_id).is_some()
}

fn apply_retouch_row(
    app: &mut NegsApp,
    row_id: RowId,
    action: RowAction,
    cx: &mut Context<NegsApp>,
) {
    let Some(slider) = crate::retouch::RetouchSlider::from_id(row_id) else {
        return;
    };
    let (low, high, step) = slider.range();
    let value = match action {
        RowAction::Set(value) => value.clamp(low, high),
        RowAction::Track(position, _) => (low + position as f64 * step).clamp(low, high),
        RowAction::Reset { .. } => slider.default(),
        _ => return,
    };
    app.retouch.look.set(slider, value);
    if matches!(
        action,
        RowAction::Track(_, Track::End | Track::Step) | RowAction::Set(_) | RowAction::Reset { .. }
    ) {
        app.retouch.persist(&mut app.model);
        crate::retouch::render(app, cx);
    }
    cx.notify();
}

fn retouch_slider(
    app: &NegsApp,
    slider: crate::retouch::RetouchSlider,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let value = app.retouch.look.get(slider);
    let (low, high, step) = slider.range();
    let default = slider.default();
    let slider_value = SliderValue {
        value,
        default,
        low,
        high,
        step,
        position: ((value - low) / step).round() as isize,
        default_position: ((default - low) / step).round() as isize,
    };
    let row = RowView {
        id: slider.id(),
        visible: true,
        enabled: !app.retouch.running,
        changed: (value - default).abs() > 1e-9,
        title: slider.title().into(),
        value: negs_app::state::format_value(value, step),
        slider: Some(slider_value),
        help: Some(format!("Reset to {}", negs_app::state::format_value(default, step)).into()),
        ..Default::default()
    };
    let row_id = row.id;
    let dragging = app
        .inspector
        .active_slider_drag
        .as_ref()
        .is_some_and(|drag| drag.row_id == row_id);
    let hovered = app.inspector.hovered_slider == Some(row_id);
    render_ink_slider(
        &row,
        slider_value,
        dragging,
        hovered,
        None,
        theme,
        window,
        cx,
        SliderCallbacks {
            on_bounds: Box::new(|this, id, bounds| this.inspector.set_track_bounds(id, bounds)),
            on_track_down: Box::new(|this, id, sv, event, win, cx| {
                handle_slider_track_down(this, id, sv, event, win, cx)
            }),
            on_action: Box::new(|this, id, action, win, cx| {
                dispatch_row(this, id, action, win, cx)
            }),
            on_begin_edit: Box::new(|this, id, initial, win, cx| {
                begin_slider_edit(this, id, initial, win, cx)
            }),
            on_edit_key: Box::new(|this, id, event, win, cx| {
                handle_slider_edit_key(this, id, event, win, cx)
            }),
            on_edit_focus: Box::new(|this, win, cx| {
                if let Some((_, state)) = &this.inspector.editing_slider {
                    win.focus(&state.focus_handle, cx);
                }
            }),
            on_hover: Box::new(|this, id, inside, cx| {
                let next = inside.then_some(id);
                if this.inspector.hovered_slider != next {
                    this.inspector.hovered_slider = next;
                    cx.notify();
                }
            }),
        },
    )
    .into_any_element()
}

fn render_retouch_panel(
    app: &NegsApp,
    theme: &GpuiTheme,
    window: &Window,
    cx: &mut Context<NegsApp>,
) -> Vec<AnyElement> {
    let mut out = vec![];
    let installed = crate::retouch::engine_binary().is_some();
    let preview = app.retouch.preview.is_some();
    let status = app.retouch.status.clone().unwrap_or_else(|| {
        if installed {
            "Retouch renders this preview through the RapidRetouch engine. The engine is optional and lives outside the app.".into()
        } else {
            "Retouch needs the optional RapidRetouch engine (AGPL-3.0) and its four models. Set it up once; they download to ~/.local/share/rapidretouch.".into()
        }
    });
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pt(px(10.0))
            .pb(px(7.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(theme.dim)
                    .child(status),
            )
            .child(
                div()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(11.0))
                    .text_color(theme.dim)
                    .child(format!(
                        "{} of {} sliders changed",
                        app.retouch.look.edited(),
                        crate::retouch::RetouchSlider::ALL.len()
                    )),
            )
            .into_any_element(),
    );
    let mut actions = div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(8.0))
        .flex()
        .flex_wrap()
        .gap(px(6.0));
    if !installed {
        actions = actions.child(render_outlined_button(
            "retouch-setup",
            "Set up Retouch",
            !app.retouch.running,
            Some("Installs RapidRetouch and its four models. This can take a few minutes.".into()),
            theme,
            cx,
            |this, _window, cx| crate::retouch::setup(this, cx),
        ));
    } else if !preview {
        actions = actions.child(render_outlined_button(
            "retouch-open",
            "Open this edit",
            !app.retouch.running,
            Some("Runs Retouch on this preview.".into()),
            theme,
            cx,
            |this, _window, cx| crate::retouch::open(this, cx),
        ));
    } else {
        actions = actions.child(render_word_button(
            "retouch-export",
            "Export…",
            12.5,
            true,
            Some("Opens Quick Export for this photograph. The retouch rerenders at the chosen export size.".into()),
            theme,
            cx,
            |this, _window, cx| crate::export_card::open_photo(this, cx),
        ));
        actions = actions.child(render_word_button(
            "retouch-check",
            if app.retouch.check {
                "Normal view"
            } else {
                "Check skin"
            },
            12.5,
            true,
            Some("Shows an inverted grey view that makes uneven skin tone easier to see.".into()),
            theme,
            cx,
            |this, _window, cx| {
                this.retouch.set_check(!this.retouch.check);
                cx.notify();
            },
        ));
        actions = actions.child(render_word_button(
            "retouch-close",
            "Close preview",
            12.5,
            !app.retouch.running,
            Some("Shows the edit without Retouch again.".into()),
            theme,
            cx,
            |this, _window, cx| {
                this.retouch.close();
                cx.notify();
            },
        ));
    }
    // Reset stays available without external engine or preview.
    actions = actions.child(render_word_button(
        "retouch-reset",
        "Reset",
        12.5,
        !app.retouch.running,
        Some("Clears Retouch edits in Negs.".into()),
        theme,
        cx,
        |this, _window, cx| {
            this.retouch.look.reset();
            this.retouch.close();
            this.retouch.persist_undoable(&mut this.model, "Reset Retouch");
            crate::retouch::render(this, cx);
        },
    ));
    out.push(actions.into_any_element());
    out.push(mask_heading("Pro presets", true, theme, window));
    let mut presets = div()
        .w_full()
        .px(px(GUTTER))
        .pb(px(6.0))
        .flex()
        .flex_wrap()
        .gap(px(6.0));
    for preset in crate::retouch::RetouchPreset::ALL {
        presets = presets.child(render_outlined_button(
            format!("retouch-preset-{}", preset.key()),
            preset.title(),
            preview && !app.retouch.running,
            Some(preset.help().into()),
            theme,
            cx,
            move |this, _window, cx| {
                this.retouch.look.apply_preset(preset);
                this.retouch
                    .persist_undoable(&mut this.model, "Retouch Preset");
                crate::retouch::render(this, cx);
                cx.notify();
            },
        ));
    }
    out.push(presets.into_any_element());
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(8.0))
            .font(theme.ui_font(FontWeight::NORMAL))
            .text_size(px(11.0))
            .line_height(px(15.0))
            .text_color(theme.dim)
            .child(if preview {
                "One click sets a starting point. Tune the sliders below; your other groups stay."
            } else if !installed {
                "Set up Retouch, then open this edit to use presets."
            } else if app.model.image.is_none() {
                "Open a photograph first."
            } else {
                "Open this edit to use presets."
            })
            .into_any_element(),
    );
    out.push(
        div()
            .w_full()
            .px(px(GUTTER))
            .pb(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(11.0))
                    .text_color(theme.dim)
                    .child("Erase objects with a brush in Masks."),
            )
            .child(render_word_button(
                "retouch-to-masks",
                "Masks ›",
                12.0,
                true,
                Some("Opens Masks: paint an object and press Erase.".into()),
                theme,
                cx,
                |this, _window, cx| {
                    this.inspector.close_popovers();
                    this.model.prefs.choose_tab("Masks");
                    this.model.prefs.save();
                    this.inspector
                        .scroll_handle
                        .set_offset(point(px(0.0), px(0.0)));
                    this.model.dirty |= dirty::STRUCTURE;
                    this.after_model_update(cx);
                    cx.notify();
                },
            ))
            .into_any_element(),
    );
    for (title, sliders) in crate::retouch::GROUPS.iter() {
        out.push(mask_heading(*title, false, theme, window));
        for slider in sliders.iter() {
            out.push(retouch_slider(app, *slider, theme, window, cx));
        }
    }
    if preview {
        out.push(
            div()
                .w_full()
                .px(px(GUTTER))
                .pt(px(9.0))
                .child(div().w_full().h(px(1.0)).bg(theme.line))
                .child(
                    div()
                        .pt(px(7.0))
                        .font(theme.ui_font(FontWeight::NORMAL))
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .text_color(theme.dim)
                        .child("Quick Export rerenders these settings at the chosen export size. Stray hair stays a preview pass."),
                )
                .into_any_element(),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspector_width_clamps_to_range_and_leaves_canvas_room() {
        assert_eq!(clamp_inspector_width(300.0, 1320.0), INSPECTOR_MIN_WIDTH);
        assert_eq!(clamp_inspector_width(400.0, 1320.0), 400.0);
        assert_eq!(clamp_inspector_width(500.0, 1320.0), INSPECTOR_MAX_WIDTH);
        // Window of 1000 px: max inspector leaving 640 px canvas is 360 px.
        assert_eq!(clamp_inspector_width(420.0, 1000.0), INSPECTOR_MIN_WIDTH);
        // Narrow window: never goes below minimum 340 px.
        assert_eq!(clamp_inspector_width(420.0, 900.0), INSPECTOR_MIN_WIDTH);
    }

    #[test]
    fn tab_edits_anchor_tracks_scope_height() {
        let base = tab_edits_anchor_y(88.0);
        assert_eq!(base, 42.0 + 156.0 + 50.0 + 4.0);
        assert_eq!(tab_edits_anchor_y(188.0), base + 100.0);
    }

    #[test]
    fn revealed_rows_and_group_rules_match_swiftui() {
        let all = schema::rows();
        let wb_temp = all
            .iter()
            .position(|r| r.when == When::CustomWhiteBalance)
            .expect("custom WB row");
        assert!(is_revealed_row(wb_temp));
        let metering = all
            .iter()
            .position(|r| r.when == When::MeterAuto)
            .expect("metering row");
        assert!(is_revealed_row(metering));
        let long_side = all
            .iter()
            .position(|r| r.when == When::LongestSide)
            .expect("longest side row");
        assert!(is_revealed_row(long_side));
        let brightness_sec = all
            .iter()
            .position(|r| r.kind == Kind::Section("Brightness"))
            .expect("brightness section");
        assert!(!is_revealed_row(brightness_sec));

        assert!(!group_is_ruled(None));
        assert!(!group_is_ruled(Some(Kind::Section("Film"))));
        assert!(!group_is_ruled(Some(Kind::Footer(
            "Your negative is read through the film's curves and base."
        ))));
        assert!(group_is_ruled(Some(Kind::Toggle(
            "Scan film directly",
            "io.scan_film"
        ))));
        assert!(group_is_ruled(Some(Kind::Group {
            title: "Grain",
            enable: Some("film_render.grain.active")
        })));
    }
    use negs_app::border::{BorderSettings, BorderStyle};
    use negs_app::inspector_view::output::BorderWidth;
    use negs_app::inspector_view::schema::rows;
    use negs_app::json;
    use negs_app::session::Preferences;
    use negs_app::state::{ColorFilter, EditState, FilterLink, SizeMode, Stock};
    use serde_json::{Value, json};

    fn test_model() -> Model {
        let mut model = Model::new(Preferences::default());
        model.stocks = vec![
            Stock {
                id: "kodak_gold_200".into(),
                name: "Kodak Gold 200".into(),
                paper: false,
                positive: false,
                bw: false,
                target: "kodak_portra_endura".into(),
                times: vec![3.25, 4.5],
                grain: json!({"rms_granularity": [12, 13, 12], "agx_particle_area_um2": [0.2, 0.2, 0.2]}),
                fotufilm: false,
                manufacturer_data: false,
                negs_built: false,
                cine_print: false,
            },
            Stock {
                id: "ilford_hp5".into(),
                name: "Ilford HP5 Plus".into(),
                paper: false,
                positive: false,
                bw: true,
                target: "ilford_multigrade".into(),
                times: vec![7.5, 11.0],
                grain: json!({"rms_granularity": [16, 16, 16], "agx_particle_area_um2": [0.3, 0.3, 0.3]}),
                fotufilm: false,
                manufacturer_data: false,
                negs_built: false,
                cine_print: false,
            },
            Stock {
                id: "kodak_portra_endura".into(),
                name: "Kodak Portra Endura".into(),
                paper: true,
                positive: false,
                bw: false,
                target: String::new(),
                times: vec![1.0, 2.0],
                grain: Value::Null,
                fotufilm: false,
                manufacturer_data: false,
                negs_built: false,
                cine_print: false,
            },
        ];
        model.color_filters = vec![
            ColorFilter {
                key: "yellow".into(),
                name: "Yellow".into(),
                glass: "GG495".into(),
                colour: 0xe6c832,
            },
            ColorFilter {
                key: "red".into(),
                name: "Red".into(),
                glass: "RG610".into(),
                colour: 0xd93829,
            },
        ];
        model.defaults = json!({
            "io": {
                "scan_film": false,
                "rotate_cw": 0,
                "output_cctf_encoding": true,
                "input_interpretation": {"mode": "auto", "color_space": "sRGB", "linear": false},
                "input_color_space": "sRGB",
                "input_cctf_decoding": true,
                "raw_white_balance": {"mode": "as_shot", "temperature": 5500, "tint": 0},
                "lens_correction": {"enabled": true},
                "photo_long_side_px": null
            },
            "prep": {
                "exposure_ev": 0.0,
                "contrast": 0.0,
                "highlights": 0.0,
                "shadows": 0.0,
                "whites": 0.0,
                "blacks": 0.0,
                "saturation": 0.0,
                "vibrance": 0.0,
                "warmth": 0.0,
                "tint": 0.0,
                "clarity": 0.0,
                "sharpen": 0.0
            },
            "camera": {
                "auto_exposure": true,
                "auto_exposure_method": "center_weighted",
                "exposure_compensation_ev": 0.0,
                "film_format_mm": 36.0,
                "lens_blur_um": 0.0,
                "color_filter": "none"
            },
            "enlarger": {
                "print_exposure": 1.0,
                "y_filter_shift": 0.0,
                "m_filter_shift": 0.0,
                "c_filter_shift": 0.0
            },
            "print_render": {
                "density_curves_morph": {
                    "active": false,
                    "gamma_factor": 1.0,
                    "gamma_factor_fast": 1.0,
                    "gamma_factor_slow": 1.0
                }
            }
        });
        model.state = EditState {
            params: model.defaults.clone(),
            film: "kodak_gold_200".into(),
            paper: "kodak_portra_endura".into(),
            ..Default::default()
        };
        model.source_size = (6000, 4000);
        model.image_size = negs_app::crop::Size::new(6000.0, 4000.0);
        model
    }

    fn kind_discriminant(k: Kind) -> &'static str {
        match k {
            Kind::Section(_) => "Section",
            Kind::Footer(_) => "Footer",
            Kind::Group { .. } => "Group",
            Kind::Slider(_) => "Slider",
            Kind::BorderSlider(..) => "BorderSlider",
            Kind::Toggle(..) => "Toggle",
            Kind::MatchBrightness => "MatchBrightness",
            Kind::ExposureOffset => "ExposureOffset",
            Kind::SilverRetention => "SilverRetention",
            Kind::FilmFormat => "FilmFormat",
            Kind::More(_) => "More",
            Kind::PreviewSpace => "PreviewSpace",
            Kind::HueFamily => "HueFamily",
            Kind::SizeMode => "SizeMode",
            Kind::LongestSide => "LongestSide",
            Kind::Photograph => "Photograph",
            Kind::Note(_) => "Note",
            Kind::BorderToggle(..) => "BorderToggle",
            Kind::Choice(..) => "Choice",
            Kind::DevTime(_) => "DevTime",
            Kind::BorderStyles => "BorderStyles",
            Kind::Color(_) => "Color",
            Kind::BalancePrint(..) => "BalancePrint",
            Kind::FilterLink(_) => "FilterLink",
            Kind::ToneGraph => "ToneGraph",
            Kind::ColorFilter => "ColorFilter",
            Kind::Actions(_) => "Actions",
            Kind::FlatField => "FlatField",
        }
    }

    #[test]
    fn inspector_view_covers_every_schema_kind_across_modes_and_tabs() {
        let mut seen = std::collections::HashSet::new();

        // Scenario 1: RAW, show all controls, expanded all, B&W film (ColorFilter + DevTime + ToneGraph + Note).
        let mut m = test_model();
        m.is_raw = true;
        m.lens_supported = true;
        m.prefs.lab_all_controls = true;
        m.state.film = "ilford_hp5".into();
        m.size_error = Some("Enter a whole number from 256 to 16000 px.".into());
        json::set(&mut m.state.params, "camera.film_format_mm", json!(50.0));
        json::set(&mut m.state.params, "io.photo_long_side_px", json!(3000));
        m.state.border = BorderSettings {
            enabled: true,
            style: BorderStyle::Keyline,
            ..Default::default()
        };
        for tab in Tab::ALL {
            let facts = m.inspector_facts();
            let ui = InspectorUi {
                tab,
                expanded: Expanded::All,
                decimal: '.',
            };
            let view = inspector_view::build(&facts, &ui);
            assert_eq!(view.rows.len(), rows().len());
            for row in view.rows.iter().filter(|r| r.visible) {
                let k = row.kind.expect("visible row has kind");
                seen.insert(kind_discriminant(k));
                // Verify options_for_row never panics on any visible row.
                let _ = options_for_row(row);
            }
        }

        // Scenario 2: Negative mode on Prep + Lab (Actions, FlatField, Note, Footer, Backlight More).
        let mut neg = test_model();
        neg.is_raw = true;
        json::set(
            &mut neg.state.params,
            negs_app::negative::ROUTE_PATH,
            json!(negs_app::negative::ROUTE),
        );
        neg.negative.backlight_shown = false;
        for tab in [Tab::Light, Tab::Film] {
            let facts = neg.inspector_facts();
            let ui = InspectorUi {
                tab,
                expanded: Expanded::All,
                decimal: '.',
            };
            let view = inspector_view::build(&facts, &ui);
            for row in view.rows.iter().filter(|r| r.visible) {
                seen.insert(kind_discriminant(row.kind.unwrap()));
            }
        }

        // Scenario 3: Scan film directly skips Print section & Print groups.
        let mut scan = test_model();
        json::set(&mut scan.state.params, "io.scan_film", json!(true));
        let facts = scan.inspector_facts();
        let ui = InspectorUi {
            tab: Tab::Film,
            expanded: Expanded::All,
            decimal: '.',
        };
        let view = inspector_view::build(&facts, &ui);
        assert!(
            view.rows
                .iter()
                .any(|r| r.visible && r.kind == Some(Kind::Section("Print")) && r.skipped)
        );
        assert!(!view.tone_graph, "tone graph hides while scanning film");

        // Verify all 26 Kind variants appeared across the scenarios.
        for expected in [
            "Section",
            "Footer",
            "Group",
            "Slider",
            "BorderSlider",
            "Toggle",
            "MatchBrightness",
            "ExposureOffset",
            "FilmFormat",
            "More",
            "PreviewSpace",
            "SizeMode",
            "LongestSide",
            "Photograph",
            "Note",
            "BorderToggle",
            "Choice",
            "DevTime",
            "BorderStyles",
            "Color",
            "BalancePrint",
            "FilterLink",
            "ToneGraph",
            "ColorFilter",
            "Actions",
            "FlatField",
        ] {
            assert!(
                seen.contains(expected),
                "Kind::{expected} was not exercised by inspector scenarios"
            );
        }
    }

    #[test]
    fn apply_model_effect_updates_model_and_returns_dialog_effects() {
        let mut m = test_model();

        // Set / Reset
        assert_eq!(
            apply_model_effect(&mut m, Effect::Set("prep.contrast", json!(0.25))),
            None
        );
        assert!((json::number(m.value("prep.contrast")) - 0.25).abs() < 1e-9);
        assert_eq!(
            apply_model_effect(&mut m, Effect::ResetValue("prep.contrast")),
            None
        );
        assert!((json::number(m.value("prep.contrast")) - 0.0).abs() < 1e-9);

        // Tone graph channel & group expanded state
        assert_eq!(
            apply_model_effect(&mut m, Effect::ToneGraphChannel("r")),
            None
        );
        assert_eq!(m.prefs.tone_graph_channel, "r");

        assert_eq!(
            apply_model_effect(&mut m, Effect::SetExpanded("Print Curves", true)),
            None
        );
        assert!(m.prefs.expanded_adjustments.contains("Print Curves"));

        // More reveal / conceal / show fewer
        assert_eq!(
            apply_model_effect(&mut m, Effect::More(MoreAction::Reveal("Enlarger".into()))),
            None
        );
        assert!(m.prefs.more_adjustments.contains("Enlarger"));
        assert_eq!(
            apply_model_effect(&mut m, Effect::More(MoreAction::Conceal("Enlarger".into()))),
            None
        );
        assert!(!m.prefs.more_adjustments.contains("Enlarger"));
        m.prefs.lab_all_controls = true;
        assert_eq!(
            apply_model_effect(&mut m, Effect::More(MoreAction::ShowFewer)),
            None
        );
        assert!(!m.prefs.lab_all_controls);

        // Border, image size, filter link, show backlight
        assert_eq!(
            apply_model_effect(
                &mut m,
                Effect::Border(inspector_view::BorderChange::Enabled(true), "Change Border")
            ),
            None
        );
        assert!(m.state.border.enabled);

        assert_eq!(
            apply_model_effect(&mut m, Effect::SetBorderPercent(BorderWidth::Mat, 5.0)),
            None
        );
        assert!((m.state.border.width - 0.05).abs() < 1e-6);

        assert_eq!(
            apply_model_effect(&mut m, Effect::SetFilterLink(FilterLink::Together)),
            None
        );
        assert_eq!(m.filter_link(), FilterLink::Together);

        assert_eq!(
            apply_model_effect(&mut m, Effect::ChooseImageSize(SizeMode::LongestSide)),
            None
        );
        assert_eq!(m.size_mode(), SizeMode::LongestSide);

        assert_eq!(apply_model_effect(&mut m, Effect::ShowBacklight), None);
        assert!(m.negative.backlight_shown);

        // Dialog effects pass through for UI handling
        assert_eq!(
            apply_model_effect(&mut m, Effect::ChooseLightFrame),
            Some(Effect::ChooseLightFrame)
        );
        let col_eff = Effect::ChooseBorderColor {
            line: true,
            current: BorderColor::BLACK,
        };
        assert_eq!(apply_model_effect(&mut m, col_eff.clone()), Some(col_eff));
    }

    #[test]
    fn tab_edits_list_resets_single_edit_and_whole_tab() {
        let mut m = test_model();
        m.source = Some(std::path::PathBuf::from("/tmp/test.nef"));
        apply_model_effect(&mut m, Effect::Set("prep.contrast", json!(0.3)));
        apply_model_effect(&mut m, Effect::Set("prep.warmth", json!(0.2)));

        let facts = m.inspector_facts();
        let list = edits::edits(Tab::Light, &facts, '.');
        assert_eq!(list.len(), 2);

        // Reset one edit
        let eff_one = inspector_view::edit_list(Tab::Light, &list, EditChoice::One(0)).unwrap();
        assert_eq!(apply_model_effect(&mut m, eff_one), None);
        assert_eq!(edits::edits(Tab::Light, &m.inspector_facts(), '.').len(), 1);

        // Reset whole tab
        let remaining = edits::edits(Tab::Light, &m.inspector_facts(), '.');
        let eff_all = inspector_view::edit_list(Tab::Light, &remaining, EditChoice::All).unwrap();
        assert_eq!(apply_model_effect(&mut m, eff_all), None);
        assert_eq!(edits::edits(Tab::Light, &m.inspector_facts(), '.').len(), 0);
    }

    /// A saved arrangement reaches what the inspector draws.
    #[test]
    fn a_saved_order_reaches_the_drawn_rows() {
        let mut m = test_model();
        m.source = Some(std::path::PathBuf::from("/tmp/test.nef"));
        let ui = InspectorUi {
            tab: Tab::Light,
            expanded: Expanded::All,
            decimal: '.',
        };
        // A section the model draws, and not the first one.
        let last = {
            let facts = m.inspector_facts();
            let view = inspector_view::build(&facts, &ui);
            let shown: Vec<&'static str> = view
                .rows
                .iter()
                .filter(|row| row.visible)
                .filter_map(|row| match row.kind {
                    Some(Kind::Section(title)) if !title.is_empty() => Some(title),
                    _ => None,
                })
                .collect();
            *shown.last().expect("Light draws named sections")
        };
        m.prefs.inspector_block_order = format!("Light:{last}");
        let facts = m.inspector_facts();
        let view = inspector_view::build(&facts, &ui);
        let drawn = drawn_rows(&m, &view);
        let first = drawn.first().copied().expect("Light draws rows");
        assert_eq!(
            view.rows[first].kind,
            Some(Kind::Section(last)),
            "the saved section leads"
        );
        let mut sorted = drawn.clone();
        sorted.sort_unstable();
        let shown: Vec<RowId> = view
            .rows
            .iter()
            .filter(|r| r.visible)
            .map(|r| r.id)
            .collect();
        assert_eq!(sorted, shown, "every visible row draws once");
        for id in drawn {
            assert_eq!(
                schema::rows()[id].tab,
                Tab::Light,
                "only the tab's rows draw"
            );
        }

        m.prefs.inspector_tab_order = "Export,Film".into();
        assert_eq!(
            drawn_tabs(&m),
            [
                Tab::Export,
                Tab::Film,
                Tab::Light,
                Tab::Color,
                Tab::Masks,
                Tab::Retouch
            ]
        );
    }
}
