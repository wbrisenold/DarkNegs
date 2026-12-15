//! Photos export surface: destination, named frames, queue and batch progress.

use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Pixels, RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, div, point, px, size,
    prelude::FluentBuilder,
};
use negs_app::batch::{Existing, Naming};
use negs_app::engine::ExportEngine;
use negs_app::inspector_view::output::{COLOR_SPACES, OutputFormat, PROPHOTO, QUALITY_RANGE};
use negs_app::model::Edge;
use negs_app::social::SlideFormat;

use super::{Choices, Job, SHEET_PAD, add_selection, close, confirm, move_in_queue, remove_from_queue, take_fields};
use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;
use crate::widgets::text_input::{TextInputOutcome, TextInputStyle, render_text_input};

// Quick Export: one column, 8-point spacing, a small queue under the choices.
const CARD_W: f32 = 760.0;
const SHEET_RULE: f32 = 20.0;
const QUEUE_H: f32 = 150.0;
const FIELD_W: f32 = 420.0;
const FIELD_H: f32 = 32.0;
const ACTION_H: f32 = 32.0;
const ROW_LABEL: f32 = 104.0;
const ROW_GAP: f32 = 8.0;
const SIZE_W: f32 = 132.0;
const SIZE_H: f32 = 52.0;
const PREVIEW_H: f32 = 240.0;

fn field_key(app: &mut NegsApp, event: &KeyDownEvent, which: u8, window: &mut Window, cx: &mut Context<NegsApp>) {
    let Some(card) = app.export_card.as_mut() else { return };
    let field = match which {
        0 => &mut card.pixels,
        1 => &mut card.quality,
        3 => &mut card.folder,
        4 => &mut card.name,
        _ => &mut card.custom,
    };
    let outcome = field.handle_key_event(event, cx);
    match outcome {
        TextInputOutcome::Commit(_) => {
            take_fields(card);
            card.pixels.sync_external(card.choices.pixels.to_string());
            card.quality.sync_external(card.choices.quality.to_string());
            window.focus(&app.focus_handle.clone(), cx);
        }
        TextInputOutcome::Changed => take_fields(card),
        TextInputOutcome::Cancel => {
            card.pixels.sync_external(card.choices.pixels.to_string());
            card.quality.sync_external(card.choices.quality.to_string());
            card.custom.sync_external(card.choices.custom.clone());
            window.focus(&app.focus_handle.clone(), cx);
        }
        _ => {}
    }
    cx.stop_propagation();
    cx.notify();
}

/// One labelled field.
fn field_group(theme: &crate::theme_gpui::GpuiTheme, label: &'static str, field: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .flex_shrink_0()
        .child(div().font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(11.5)).text_color(theme.label).child(label))
        .child(field)
        .into_any_element()
}

/// 32 px outlined sheet button.
fn sheet_secondary(
    id: &'static str,
    label: &'static str,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let (font, size) = theme.serif_spec(14.0, 500.0, false);
    let (ink, line, hover, paper) = (theme.label, theme.track, theme.subtle_hover, theme.paper);
    div()
        .id(id)
        .h(px(ACTION_H))
        .min_w(px(96.0))
        .px(px(16.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(line)
        .text_color(ink)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover).text_color(paper))
        .active(move |s| s.bg(paper.opacity(0.09)).text_color(paper))
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .child(div().font(font).text_size(px(size)).child(label))
        .into_any_element()
}

/// Native folder picker; writes chosen path into card.
fn choose_folder(cx: &mut Context<NegsApp>) {
    let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(SharedString::from("Choose Export Folder")),
    });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = receiver.await
            && let Some(path) = paths.into_iter().next()
        {
            let _ = this.update(cx, |app, cx| {
                if let Some(card) = app.export_card.as_mut() {
                    card.folder.sync_external(path.display().to_string());
                }
                cx.notify();
            });
        }
    })
    .detach();
}

/// A plain last-export time, or a rough one from earlier exports.
fn estimate_base(app: &NegsApp, engine: ExportEngine, social: bool) -> f64 {
    let mut total = 0.0;
    let mut count = 0;
    for seconds in app.model.batch_times.values() {
        if seconds.is_finite() && *seconds > 0.0 {
            total += *seconds;
            count += 1;
        }
    }
    let base = if count > 0 {
        (total / count as f64).max(0.1)
    } else {
        match engine {
            ExportEngine::Fast => 2.0,
            ExportEngine::Reference => 30.0,
        }
    };
    base + if social { 0.4 } else { 0.0 }
}

/// A full-size retouch pass, with the first model load. A photograph that
/// has exported before uses its measured time instead.
const RETOUCH_SECONDS: f64 = 45.0;

fn retouch_seconds(app: &NegsApp, target: &negs_library::Item) -> f64 {
    let open = app.model.library_item().as_ref() == Some(target);
    if open && app.model.state.retouch_look().is_some() { RETOUCH_SECONDS } else { 0.0 }
}

/// A named frame card: title, pixels, and a small frame in its own shape.
fn size_card(
    id: SharedString,
    title: &str,
    detail: String,
    format: Option<SlideFormat>,
    chosen: bool,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let (width, height) = format.map(SlideFormat::pixels).unwrap_or((1, 1));
    let icon_w = 22.0;
    let icon_h = if format.is_some() {
        (icon_w * height as f32 / width.max(1) as f32).clamp(7.0, 30.0)
    } else {
        15.0
    };
    let (line, paper, label, dim, fill, hover, accent) =
        (theme.line, theme.paper, theme.label, theme.dim, theme.canvas, theme.subtle_hover, theme.accent);
    let border = if chosen { accent } else { line };
    div()
        .id(id)
        .w(px(SIZE_W))
        .h(px(SIZE_H))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(border)
        .bg(if chosen { theme.track } else { fill })
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |this, _, _w, cx| {
            if let Some(card) = this.export_card.as_mut() {
                card.choices.set_social(format);
            }
            cx.notify();
        }))
        .child(
            div()
                .w(px(24.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(icon_w)).h(px(icon_h)).border_1().border_color(if chosen { accent } else { dim })),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .min_w_0()
                .child(div().font(theme.ui_font(gpui::FontWeight::MEDIUM)).text_size(px(12.0)).text_color(if chosen { paper } else { label }).child(title.to_string()))
                .child(div().text_size(px(9.5)).text_color(dim).child(detail)),
        )
        .into_any_element()
}

/// One reorder arrow; the first and last rows disable theirs.
fn move_button(index: usize, offset: isize, count: usize, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let enabled = (offset < 0 && index > 0) || (offset > 0 && index + 1 < count);
    let (paper, dim, hover) = (theme.paper, theme.dim, theme.subtle_hover);
    div()
        .id(SharedString::from(format!("export-queue-move-{index}-{offset}")))
        .w(px(22.0))
        .h(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .text_size(px(12.0))
        .text_color(dim)
        .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover).text_color(paper))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    move_in_queue(this, index, offset);
                    cx.notify();
                }))
        })
        .child(if offset < 0 { "↑" } else { "↓" })
        .into_any_element()
}

/// The queue: each photograph, its last or estimated seconds, and the total.
pub(super) fn queue_section(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else {
        return div().into_any_element();
    };
    let (paper, label, dim, line, hover, accent) = (theme.paper, theme.label, theme.dim, theme.line, theme.subtle_hover, theme.accent);
    let count = card.queue.len();
    let fallback = estimate_base(app, card.choices.engine, card.choices.social.is_some());
    let mut rows = div().id("export-queue-list").flex().flex_col().max_h(px(QUEUE_H)).overflow_y_scroll();
    let mut total = 0.0;
    for (i, target) in card.queue.iter().enumerate() {
        let name = negs_app::model::file_name(&target.photo);
        let seconds = app.model.batch_time(&target.photo).unwrap_or(fallback + retouch_seconds(app, target));
        total += seconds;
        let time = format!("~{}", crate::batch_view::duration(seconds));
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .h(px(30.0))
                .when(i + 1 < count, |d| d.border_b_1().border_color(line))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(4.0)).h(px(4.0)).flex_shrink_0().rounded_full().bg(accent))
                        .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(label).map(crate::theme_gpui::one_line).child(name)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        .child(div().text_size(px(11.5)).text_color(dim).child(time))
                        .child(move_button(i, -1, count, theme, cx))
                        .child(move_button(i, 1, count, theme, cx))
                        .child(
                            div()
                                .id(SharedString::from(format!("export-queue-remove-{i}")))
                                .w(px(24.0))
                                .h(px(24.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(3.0))
                                .cursor_pointer()
                                .text_size(px(13.0))
                                .text_color(dim)
                                .hover(move |s| s.bg(hover).text_color(paper))
                                .child("×")
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    remove_from_queue(this, i);
                                    cx.notify();
                                })),
                        ),
                ),
        );
    }
    let total_text = if count == 0 {
        "Nothing added".to_string()
    } else {
        format!("~{} total", crate::batch_view::duration(total))
    };
    let photographs = match count {
        0 => "No photos".to_string(),
        1 => "1 photo".to_string(),
        count => format!("{count} photos"),
    };
    let hint = if count == 0 {
        "Select photos in the Library, then add them here. Ctrl/Cmd+A selects all visible photos."
    } else {
        "Export uses this queue only. Add more from the Library or remove individual photos. Times are estimates."
    };
    let add = render_outlined_button(
        "export-queue-add",
        "Add selection",
        true,
        Some("Adds the photographs selected in the filmstrip or Library.".into()),
        theme,
        cx,
        |this: &mut NegsApp, _w, cx| {
            add_selection(this);
            cx.notify();
        },
    );
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(div().font(theme.ui_font(gpui::FontWeight::MEDIUM)).text_size(px(12.5)).text_color(label).child("Photos"))
                        .child(div().text_size(px(11.5)).text_color(dim).child(format!("{photographs} · {total_text}"))),
                )
                .child(add),
        )
        .child(div().pt(px(3.0)).text_size(px(10.5)).text_color(dim).child(hint))
        .child(
            div()
                .mt(px(8.0))
                .flex()
                .flex_col()
                .rounded(px(4.0))
                .border_1()
                .border_color(line)
                .bg(theme.canvas)
                .px(px(8.0))
                .py(px(2.0))
                .child(rows)
                .when(count == 0, |d| d.child(div().py(px(8.0)).text_size(px(12.0)).text_color(dim).child("Nothing added yet."))),
        )
        .into_any_element()
}

/// The Photos card: Quick Export, one column, queue under the choices.
pub(super) fn view(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    let choices = card.choices.clone();
    let job = card.job.clone();
    let queued = card.queue.len();
    let message = choices.message(&job, &card.extras, &card.preview_space);
    let (title_font, title_size) = theme.serif_spec(26.0, 600.0, false);
    let (sub_font, sub_size) = theme.serif_spec(13.0, 400.0, true);
    let (italic_font, italic_size) = theme.serif_spec(12.5, 400.0, true);
    let heading = if job.exports() { "Export Photos" } else { "Save Preview" };
    let subtitle = if job.exports() {
        match &job {
            Job::Batch { targets, .. } => format!("{} selected", targets.len()),
            Job::Export => "Current photo".to_string(),
            Job::Preview => unreachable!(),
        }
    } else {
        "The preview, as shown.".to_string()
    };
    // The card previews the photo on screen, never an older export. A batch
    // shows it only when that photo is one of the queue's.
    let previews_open = matches!(&job, Job::Export | Job::Preview)
        || app.model.library_item().is_some_and(|item| card.queue.contains(&item));
    let preview = previews_open.then(|| current_preview(app, theme, PREVIEW_H)).flatten();
    let recrop = matches!(&job, Job::Export).then(|| {
        sheet_secondary("export-recrop", "Recrop", theme, cx, |this, _window, cx| {
            this.recrop_return = true;
            close(this, cx);
            this.model.begin_crop();
            this.after_model_update(cx);
            cx.notify();
        })
    });

    // Destination first, as Quick Export does.
    let scope_summary = {
        let text = match &job {
            Job::Batch { targets, .. } => match targets.len() {
                0 => "No photos selected for export".to_string(),
                1 => "1 selected photo".to_string(),
                count => format!("{count} selected photos"),
            },
            Job::Export => "Current photo only".to_string(),
            Job::Preview => "Preview only · no original photo is changed".to_string(),
        };
        div()
            .w_full()
            .mb(px(10.0))
            .px(px(12.0))
            .py(px(9.0))
            .rounded(px(4.0))
            .bg(theme.canvas)
            .border_1()
            .border_color(theme.line)
            .text_size(px(12.0))
            .text_color(theme.label)
            .child(text)
            .into_any_element()
    };
    let destination = destination_fields(app, theme, window, cx)?;
    let body = choices_body(app, theme, window, cx)?;

    // One clear action.
    let (go_font, go_size) = theme.serif_spec(14.0, 650.0, false);
    let can_go = !job.exports() || queued > 0;
    let cancel = sheet_secondary("export-cancel", "Cancel", theme, cx, |this, _window, cx| close(this, cx));
    let go = div()
        .id("export-go")
        .h(px(ACTION_H))
        .min_w(px(72.0))
        .px(px(18.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .bg(theme.fill)
        .text_color(theme.on_fill)
        .whitespace_nowrap()
        .when(!can_go, |d| d.opacity(negs_app::theme::DISABLED_OPACITY).tooltip(crate::tooltip::tip("Add photographs to the queue first.", theme)))
        .when(can_go, |d| d.cursor_pointer().hover(|s| s.opacity(0.94)).active(|s| s.opacity(0.84)))
        .child(div().font(go_font).text_size(px(go_size)).child(job.button()))
        .child(div().font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(10.5)).opacity(0.65).child("↩"))
        .when(can_go, |d| d.on_click(cx.listener(|this, _, w, cx| confirm(this, w, cx))));

    let card_el = div()
        .id("export-card")
        .w_full()
        .max_w(px(CARD_W))
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(6.0))
        .shadow_lg()
        .px(px(SHEET_PAD))
        .py(px(SHEET_PAD))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(div().font(title_font).text_size(px(title_size)).text_color(theme.paper).child(heading))
                .child(div().font(sub_font).text_size(px(sub_size)).text_color(theme.dim).child(subtitle))
                .child(div().flex_1())
                .when_some(recrop, |d, button| d.child(button)),
        )
        .when_some(preview, |d, preview| d.child(div().pt(px(12.0)).child(preview)))
        .child(scope_summary)
        .child(destination)
        .child(div().w_full().h(px(1.0)).bg(theme.line).mt(px(SHEET_RULE)))
        .child(body)
        .child(div().w_full().min_w_0().pt(px(14.0)).font(italic_font).text_size(px(italic_size)).text_color(theme.label).child(message))
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .pt(px(SHEET_RULE))
                .child(cancel)
                .child(go),
        );
    Some(card_el.into_any_element())
}

/// The last finished frame, once it matches the batch's last written file.
fn finished_preview(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, height: f32) -> Option<AnyElement> {
    if app.model.exporting {
        return None;
    }
    let path = if let Some(path) = app.export_destination.as_ref().filter(|path| path.is_file()) {
        path
    } else {
        let run = app.model.batch.as_ref()?;
        run.journal.items.iter().rev().find_map(|item| item.written.as_ref())?
    };
    if app.export_preview_path.as_ref() != Some(path) {
        return None;
    }
    let preview = app.export_preview.as_ref()?;
    // The image may still be the one before this file finished loading.
    if preview.slide_id != path.display().to_string() {
        return None;
    }
    let image = preview.image.clone();
    let (width, height_px) = (preview.width, preview.height);
    Some(preview_frame(image, width, height_px, theme, height, "Exported"))
}

/// The open photograph as cropped now, before export.
fn current_preview(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, height: f32) -> Option<AnyElement> {
    if app.model.source.is_none() || app.model.cropping() {
        return None;
    }
    // Never a placeholder or a stand-in: the developed frame, or none.
    let picture = app.model.image.as_ref()?;
    if let Some(image) = app.canvas.whole_image_at(app.model.revision()) {
        let dimensions = image.size(0);
        let (width, height_px) = (dimensions.width.0 as u32, dimensions.height.0 as u32);
        return Some(preview_frame(image, width, height_px, theme, height, "Current crop"));
    }
    // A border is part of the exported frame; a borderless preview would lie.
    if app.model.state.border.enabled {
        return None;
    }
    // Zoomed, or not painted yet: the model's frame still has the crop, turned.
    let (rgba, width, height_px) = picture.shown_pixels(&app.model.state.crop, app.model.state.orientation(), 520 * 360)?;
    let mut bgra = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    let image = crate::color_display::bgra_to_render_image(bgra, width as u32, height_px as u32);
    Some(preview_frame(image, width as u32, height_px as u32, theme, height, "Current crop"))
}

fn preview_frame(
    image: Arc<RenderImage>,
    width: u32,
    height_px: u32,
    theme: &crate::theme_gpui::GpuiTheme,
    height: f32,
    label: &'static str,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().text_size(px(10.5)).text_color(theme.dim).child(label))
        .child(
            div()
                .w_full()
                .h(px(height))
                .rounded(px(4.0))
                .border_1()
                .border_color(theme.line)
                .bg(theme.canvas)
                .overflow_hidden()
                .child(
                    gpui::canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window, _| {
                            let area = preview_area(bounds, width, height_px);
                            let _ = window.paint_image(area, area, Default::default(), image.clone(), 0, false);
                        },
                    )
                    .size_full(),
                ),
        )
        .into_any_element()
}

fn preview_area(frame: Bounds<Pixels>, image_width: u32, image_height: u32) -> Bounds<Pixels> {
    let width = f32::from(frame.size.width);
    let height = f32::from(frame.size.height);
    if width <= 0.0 || height <= 0.0 || image_width == 0 || image_height == 0 {
        return frame;
    }
    let scale = (width / image_width as f32).min(height / image_height as f32);
    let draw_width = image_width as f32 * scale;
    let draw_height = image_height as f32 * scale;
    Bounds {
        origin: point(
            px(f32::from(frame.origin.x) + (width - draw_width) * 0.5),
            px(f32::from(frame.origin.y) + (height - draw_height) * 0.5),
        ),
        size: size(px(draw_width), px(draw_height)),
    }
}

/// The card for a batch under way or ended: the list, each photograph's
/// seconds or estimate, the total, and what can be done from here.
pub(super) fn progress(app: &NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(run) = app.model.batch.as_ref() else {
        return div().into_any_element();
    };
    let (paper, label, dim, accent, track) = (theme.paper, theme.label, theme.dim, theme.accent, theme.track);
    let (title_font, title_size) = theme.serif_spec(20.0, 600.0, false);
    let (line_font, line_size) = theme.serif_spec(13.5, 400.0, true);
    let (done, failed) = run.rule_parts();
    let finished = finished_preview(app, theme, 150.0);
    let fallback = estimate_base(app, run.journal.options.export_engine(), run.journal.options.social.is_some());
    let elapsed = run.current_started.map(|start| start.elapsed().as_secs_f64()).unwrap_or(0.0);
    let mut left = 0.0;
    for (index, item) in run.journal.items.iter().enumerate() {
        if item.status != negs_app::batch::Status::Waiting {
            continue;
        }
        let retouch = item.state.retouch_look().is_some().then_some(RETOUCH_SECONDS).unwrap_or(0.0);
        let estimate = app.model.batch_time(&item.photo).unwrap_or(fallback + retouch);
        left += if run.current == Some(index) { (estimate - elapsed).max(0.0) } else { estimate };
    }
    let rule = div()
        .relative()
        .w_full()
        .h(px(2.0))
        .mt(px(12.0))
        .child(div().absolute().left_0().right_0().top(px(0.5)).h(px(1.0)).bg(track))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .child(div().h(px(2.0)).bg(accent).w(gpui::relative(done as f32)))
                .child(div().h(px(1.0)).bg(dim).w(gpui::relative(failed as f32))),
        );
    let mut card = div()
        .id("export-progress")
        .w(px(470.0))
        .max_w_full()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(10.0))
        .shadow_lg()
        .pl(px(26.0))
        .pr(px(26.0))
        .pt(px(22.0))
        .pb(px(20.0))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().font(title_font).text_size(px(title_size)).text_color(paper).child(run.title()))
        .child(rule)
        .child(div().pt(px(10.0)).font(line_font.clone()).text_size(px(line_size)).text_color(label).child(run.progress_words()))
        .when(run.running, |d| d.child(div().pt(px(3.0)).text_size(px(10.5)).text_color(dim).child("Times marked ~ are estimates.")));
    let mut list = div().flex().flex_col().gap(px(4.0)).pt(px(12.0));
    for (index, item) in run.journal.items.iter().enumerate() {
        let (text, colour) = match item.status {
            negs_app::batch::Status::Done => (item.seconds.map(crate::batch_view::duration).unwrap_or_default(), label),
            negs_app::batch::Status::Failed => ("failed".to_string(), dim),
            negs_app::batch::Status::Skipped => ("skipped".to_string(), dim),
            negs_app::batch::Status::Waiting => {
                let retouch = item.state.retouch_look().is_some().then_some(RETOUCH_SECONDS).unwrap_or(0.0);
                let estimate = app.model.batch_time(&item.photo).unwrap_or(fallback + retouch);
                let seconds = if run.current == Some(index) { (estimate - elapsed).max(0.0) } else { estimate };
                (format!("~{}", crate::batch_view::duration(seconds)), dim)
            }
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(div().min_w_0().text_size(px(12.5)).text_color(label).map(crate::theme_gpui::one_line).child(item.title.clone()))
                .child(div().flex_shrink_0().text_size(px(12.0)).text_color(colour).child(text)),
        );
    }
    card = card.child(list).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(12.0))
            .child(div().text_size(px(12.0)).text_color(dim).child(if run.running { "Total so far" } else { "Total" }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(12.5)).text_color(paper).child(crate::batch_view::duration(if run.running { run.seconds() } else { run.done_seconds() })))
                    .when(run.running, |d| d.child(div().text_size(px(11.5)).text_color(dim).child(format!("· ~{} left", crate::batch_view::duration(left))))),
            ),
    );
    if let Some(first) = run.failures().first().and_then(|i| i.reason.clone()) {
        card = card.child(div().pt(px(10.0)).font(line_font).text_size(px(line_size)).text_color(dim).overflow_hidden().text_ellipsis().line_clamp(2).child(first));
    }
    if let Some(preview) = finished {
        card = card.child(div().pt(px(12.0)).child(preview));
    }
    let mut buttons = div().flex().items_center().justify_end().gap(px(10.0)).pt(px(18.0));
    if run.running {
        buttons = buttons.child(render_outlined_button("export-progress-cancel", "Cancel", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            this.model.cancel_batch();
            this.after_model_update(cx);
            cx.notify();
        }));
    } else if !run.failures().is_empty() {
        buttons = buttons.child(render_outlined_button("export-progress-retry", "Retry Failed", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            this.model.retry_batch();
            this.after_model_update(cx);
            cx.notify();
        }));
    }
    buttons = buttons
        .child(render_outlined_button("export-progress-show", "Show in Files", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
            let (folder, written) = this.model.batch_written();
            if !written.is_empty() {
                crate::reveal::show(&written);
            } else if let Some(path) = this.export_destination.as_ref().filter(|path| path.is_file()) {
                crate::reveal::show(std::slice::from_ref(path));
            } else {
                crate::reveal::open_folder(&folder);
            }
            cx.notify();
        }))
        .child(render_outlined_button("export-progress-close", "Close", true, None, theme, cx, |this: &mut NegsApp, _w, cx| this.close_progress(cx)));
    div()
        .id("export-progress-panel")
        .w(px(600.0)).max_w(gpui::relative(0.92))
        .flex().flex_col().bg(theme.panel).border_1().border_color(theme.line)
        .px(px(26.0)).py(px(22.0))
        .child(card.child(buttons))
        .into_any_element()
}

/// The format, engine, size, depth, colour and naming rows: Format step for
/// Separate photos.
pub(super) fn choices_body(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    let choices = card.choices.clone();
    let job = card.job.clone();
    let (word_font, word_size) = theme.serif_spec(15.0, 400.0, false);
    let (italic_font, italic_size) = theme.serif_spec(12.5, 400.0, true);
    let (word_ink, hover_fill) = (theme.paper, theme.subtle_hover);
    // A labelled row of word choices. Chosen: paper ink, track wash, pencil underline.
    type Pick = Box<dyn Fn(&mut Choices)>;
    let row = |id: &'static str, label: &'static str, words: Vec<(String, bool, bool, Pick)>, extra: Option<AnyElement>, cx: &mut Context<NegsApp>| {
        let mut line = div().flex().flex_wrap().items_center().gap_x(px(4.0)).gap_y(px(4.0)).flex_1().min_w_0();
        for (i, (title, chosen, enabled, pick)) in words.into_iter().enumerate() {
            let pick = std::rc::Rc::new(pick);
            line = line.child(
                div()
                    .id((id, i))
                    .flex()
                    .items_center()
                    .when(enabled, |d| d.cursor_pointer())
                    .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
                    .when(enabled, |d| {
                        let pick = pick.clone();
                        d.hover(move |s| s.bg(hover_fill))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                if let Some(card) = this.export_card.as_mut() {
                                    take_fields(card);
                                    pick(&mut card.choices);
                                }
                                cx.notify();
                            }))
                    })
                    .relative()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(4.0))
                    .when(chosen, |d| d.bg(theme.track).child(crate::crop_view::pencil_underline(theme, 5.0, 1.0)))
                    .child(div().font(word_font.clone()).text_size(px(word_size)).text_color(if chosen { word_ink } else { theme.label }).hover(move |s| s.text_color(word_ink)).child(title)),
            );
        }
        if let Some(extra) = extra {
            line = line.child(extra);
        }
        div()
            .flex()
            .items_start()
            .gap(px(ROW_GAP))
            .py(px(3.0))
            .child(div().w(px(ROW_LABEL)).flex_shrink_0().pt(px(5.0)).font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(12.0)).text_color(theme.label).child(label))
            .child(line)
            .into_any_element()
    };

    let mut body = div().flex().flex_col().w_full().pt(px(6.0));
    let formats = OutputFormat::ALL
        .into_iter()
        .map(|f| {
            let pick: Pick = Box::new(move |c: &mut Choices| c.format = f);
            (f.title().to_string(), f == choices.format, true, pick)
        })
        .collect();
    body = body.child(row("export-format", "Format", formats, None, cx));
    if job.exports() {
        let engines = [ExportEngine::Fast, ExportEngine::Reference]
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.engine = e);
                (e.title().to_string(), e == choices.engine, true, pick)
            })
            .collect();
        body = body.child(row("export-engine", "Engine", engines, None, cx));

        // Named social frames; Full Size keeps the edge controls.
        let mut cards = div().flex().flex_wrap().gap(px(6.0));
        cards = cards.child(size_card(
            SharedString::from("export-size-full"),
            "Full size",
            "Original".into(),
            None,
            choices.social.is_none(),
            theme,
            cx,
        ));
        for (i, format) in SlideFormat::ALL.into_iter().enumerate() {
            let (width, height) = format.pixels();
            cards = cards.child(size_card(
                SharedString::from(format!("export-size-{i}")),
                format.title(),
                format!("{width} × {height}"),
                Some(format),
                choices.social == Some(format),
                theme,
                cx,
            ));
        }
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .pt(px(4.0))
                .child(div().font(theme.ui_font(gpui::FontWeight::NORMAL)).text_size(px(12.0)).text_color(theme.label).child("Size"))
                .child(cards),
        );
    }

    if choices.social.is_some() {
        body = body.child(
            div()
                .pt(px(4.0))
                .pl(px(ROW_LABEL + ROW_GAP))
                .text_size(px(11.0))
                .text_color(theme.dim)
                .max_w(px(560.0))
                .child("The whole photo fits inside the frame; white bars fill the rest. Social frames write 8-bit sRGB."),
        );
    } else {
        let style = TextInputStyle { width: 64.0, height: 22.0, font_size: 12.5, align_right: true, ..Default::default() };
        let card = app.export_card.as_ref()?;
        let pixels = if choices.edge != Edge::Full {
            Some({
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(render_text_input(
                        "export-pixels",
                        &card.pixels,
                        style,
                        theme,
                        window,
                        cx,
                        |this, e: &KeyDownEvent, w, cx| field_key(this, e, 0, w, cx),
                        |this, w, cx| {
                            if let Some(c) = &this.export_card {
                                c.pixels.focus_handle.focus(w, cx)
                            }
                        },
                    ))
                    .child(div().text_size(px(12.0)).text_color(theme.dim).child("px"))
                    .into_any_element()
            })
        } else {
            None
        };
        let edges = Edge::ALL
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.edge = e);
                (e.title().to_string(), e == choices.edge, true, pick)
            })
            .collect();
        body = body.child(row("export-fit", "Fit", edges, pixels, cx));
    }

    let jpeg = choices.format == OutputFormat::Jpeg;
    if choices.social.is_none() {
        let depths = [8, 16]
            .into_iter()
            .map(|d| {
                let pick: Pick = Box::new(move |c: &mut Choices| {
                    c.set_depth(d);
                    if !c.space_enabled(c.space) {
                        c.space = negs_app::inspector_view::output::PROPHOTO_FALLBACK;
                    }
                });
                (format!("{d}-bit"), choices.depth() == d, !jpeg, pick)
            })
            .collect();
        body = body.child(row("export-depth", "Bit depth", depths, None, cx));
        let effective = choices.settings().color_space;
        let spaces = (0..COLOR_SPACES.len())
            .map(|i| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.space = i);
                let title = if i == PROPHOTO { "ProPhoto RGB (16-bit)".to_string() } else { COLOR_SPACES[i].to_string() };
                (title, i == effective, choices.space_enabled(i), pick)
            })
            .collect();
        body = body.child(row("export-space", "Colour space", spaces, None, cx));
    }
    if jpeg {
        let card = app.export_card.as_ref()?;
        let field = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(render_text_input(
                "export-quality",
                &card.quality,
                TextInputStyle { width: 64.0, height: 22.0, font_size: 12.5, align_right: true, ..Default::default() },
                theme,
                window,
                cx,
                |this, e: &KeyDownEvent, w, cx| field_key(this, e, 1, w, cx),
                |this, w, cx| {
                    if let Some(c) = &this.export_card {
                        c.quality.focus_handle.focus(w, cx)
                    }
                },
            ))
            .child(div().text_size(px(12.0)).text_color(theme.dim).child(format!("({}–{})", QUALITY_RANGE.0, QUALITY_RANGE.1)))
            .into_any_element();
        body = body.child(row("export-quality-row", "JPEG quality", vec![], Some(field), cx));
    }
    if let Job::Batch { first, .. } = &job {
        let card = app.export_card.as_ref()?;
        let custom = if choices.naming == Naming::Custom {
            Some({
                render_text_input(
                    "export-custom",
                    &card.custom,
                    TextInputStyle { width: 150.0, height: 22.0, font_size: 12.5, ..Default::default() },
                    theme,
                    window,
                    cx,
                    |this, e: &KeyDownEvent, w, cx| field_key(this, e, 2, w, cx),
                    |this, w, cx| {
                        if let Some(c) = &this.export_card {
                            c.custom.focus_handle.focus(w, cx)
                        }
                    },
                )
                .into_any_element()
            })
        } else {
            None
        };
        let namings = Naming::ALL
            .into_iter()
            .map(|n| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.naming = n);
                (n.title().to_string(), n == choices.naming, true, pick)
            })
            .collect();
        body = body.child(row("export-naming", "File name", namings, custom, cx));
        body = body.child(
            div()
                .pl(px(ROW_LABEL + ROW_GAP))
                .pb(px(4.0))
                .font(italic_font.clone())
                .text_size(px(italic_size))
                .text_color(theme.dim)
                .child(choices.example(first)),
        );
        let existing = Existing::ALL
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.existing = e);
                (e.title().to_string(), e == choices.existing, true, pick)
            })
            .collect();
        body = body.child(row("export-existing", "If a file exists", existing, None, cx));
    }

    Some(body.into_any_element())
}

/// The folder and, for one photograph, the file name: Review step.
pub(super) fn destination_fields(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let job = app.export_card.as_ref()?.job.clone();
    Some({
        let card = app.export_card.as_ref()?;
        let field_style = TextInputStyle { width: FIELD_W, height: FIELD_H, font_size: 13.5, ..Default::default() };
        let folder = render_text_input(
            "export-folder",
            &card.folder,
            TextInputStyle { placeholder: "Choose a folder".into(), ..field_style.clone() },
            theme,
            window,
            cx,
            |this, e: &KeyDownEvent, w, cx| field_key(this, e, 3, w, cx),
            |this, w, cx| {
                if let Some(c) = &this.export_card {
                    c.folder.focus_handle.focus(w, cx)
                }
            },
        )
        .into_any_element();
        let choose = sheet_secondary("export-folder-choose", "Choose…", theme, cx, |_this, _window, cx| choose_folder(cx));
        let folder_row = div().flex().items_center().gap(px(8.0)).child(folder).child(choose).into_any_element();
        let mut fields = div().flex().flex_col().gap(px(10.0)).pt(px(18.0)).child(field_group(theme, "Folder", folder_row));
        if !matches!(job, Job::Batch { .. }) {
            let card = app.export_card.as_ref()?;
            let name = render_text_input(
                "export-name",
                &card.name,
                field_style,
                theme,
                window,
                cx,
                |this, e: &KeyDownEvent, w, cx| field_key(this, e, 4, w, cx),
                |this, w, cx| {
                    if let Some(c) = &this.export_card {
                        c.name.focus_handle.focus(w, cx)
                    }
                },
            )
            .into_any_element();
            fields = fields.child(field_group(theme, "Save as", name));
        }
        fields.into_any_element()
    })
}
