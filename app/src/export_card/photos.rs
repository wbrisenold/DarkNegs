//! Photos export surface: destination, named frames, queue and batch progress.

use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Pixels, RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use negs_app::batch::{Existing, Naming};
use negs_app::engine::ExportEngine;
use negs_app::inspector_view::output::{COLOR_SPACES, OutputFormat, PROPHOTO, QUALITY_RANGE};
use negs_app::model::Edge;
use negs_app::social::SlideFormat;

use super::{
    Choices, Job, SHEET_PAD, add_selection, close, confirm, move_in_queue, remove_from_queue,
    take_fields,
};
use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;
use crate::widgets::text_input::{TextInputOutcome, TextInputStyle, render_text_input};

// Layout: one column, 8-point spacing, a small queue under the choices.
const CARD_W: f32 = 760.0;
const SHEET_RULE: f32 = 20.0;
const QUEUE_H: f32 = 230.0;
const FIELD_W: f32 = 420.0;
const FIELD_H: f32 = 32.0;
const ACTION_H: f32 = 34.0;
const ROW_LABEL: f32 = 104.0;
const ROW_GAP: f32 = 8.0;
const SIZE_W: f32 = 122.0;
const SIZE_H: f32 = 44.0;
const PREVIEW_H: f32 = 240.0;

fn field_key(
    app: &mut NegsApp,
    event: &KeyDownEvent,
    which: u8,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) {
    let Some(card) = app.export_card.as_mut() else {
        return;
    };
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

/// Format pick owns the extension shown in Save as.
fn sync_name_extension(card: &mut super::ExportCard) {
    if matches!(card.job, Job::Batch { .. }) {
        return;
    }
    let typed = card.name.text().trim();
    if typed.is_empty() {
        return;
    }
    let renamed = std::path::Path::new(typed).with_extension(card.choices.format.extension());
    card.name
        .sync_external(renamed.to_string_lossy().into_owned());
}

/// One labelled field.
fn field_group(
    theme: &crate::theme_gpui::GpuiTheme,
    label: &'static str,
    field: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .flex_shrink_0()
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::NORMAL))
                .text_size(px(11.5))
                .text_color(theme.label)
                .child(label),
        )
        .child(field)
        .into_any_element()
}

/// Outlined secondary button shared by the sheet and flow footer.
pub(super) fn sheet_secondary(
    id: &'static str,
    label: &'static str,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Window, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let (font, size) = theme.serif_spec(14.0, 500.0, false);
    let (ink, line, hover, active, paper) = (
        theme.label,
        theme.track,
        theme.subtle_hover,
        theme.subtle_active,
        theme.paper,
    );
    div()
        .id(id)
        .h(px(ACTION_H))
        .min_w(px(84.0))
        .px(px(18.0))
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
        .active(move |s| s.bg(active).text_color(paper))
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
    if open && app.model.state.retouch_look().is_some() {
        RETOUCH_SECONDS
    } else {
        0.0
    }
}

/// A size tile: title and pixels, no decorative frame icon.
fn size_card(
    id: SharedString,
    title: &str,
    detail: String,
    format: Option<SlideFormat>,
    chosen: bool,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let (line, paper, label, dim, fill, hover, accent) = (
        theme.line,
        theme.paper,
        theme.label,
        theme.dim,
        theme.canvas,
        theme.subtle_hover,
        theme.accent,
    );
    let border = if chosen { accent } else { line };
    div()
        .id(id)
        .w(px(SIZE_W))
        .h(px(SIZE_H))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(1.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(border)
        .bg(if chosen { theme.track } else { fill })
        .cursor_pointer()
        .hover(move |s| s.bg(hover).border_color(dim))
        .active(|s| s.opacity(0.86))
        .on_click(cx.listener(move |this, _, _w, cx| {
            if let Some(card) = this.export_card.as_mut() {
                card.choices.set_social(format);
            }
            cx.notify();
        }))
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                .text_size(px(12.0))
                .text_color(if chosen { paper } else { label })
                .child(title.to_string()),
        )
        .child(div().text_size(px(10.0)).text_color(dim).child(detail))
        .into_any_element()
}

/// One reorder arrow; the first and last rows disable theirs.
fn move_button(
    index: usize,
    offset: isize,
    count: usize,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let enabled = (offset < 0 && index > 0) || (offset > 0 && index + 1 < count);
    let (paper, dim, hover) = (theme.paper, theme.dim, theme.subtle_hover);
    let tip = if offset < 0 { "Move up" } else { "Move down" };
    div()
        .id(SharedString::from(format!(
            "export-queue-move-{index}-{offset}"
        )))
        .w(px(24.0))
        .h(px(24.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .text_size(px(12.0))
        .text_color(dim)
        .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
        .when(enabled, |d| {
            d.cursor_pointer()
                .tooltip(crate::tooltip::tip(tip, theme))
                .hover(move |s| s.bg(hover).text_color(paper))
                .active(|s| s.opacity(0.75))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    move_in_queue(this, index, offset);
                    cx.notify();
                }))
        })
        .child(if offset < 0 { "↑" } else { "↓" })
        .into_any_element()
}

/// The queue: rows with order, preview selection, times and actions.
pub(super) fn queue_section(
    app: &NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else {
        return div().into_any_element();
    };
    let (paper, label, dim, line, hover, track) = (
        theme.paper,
        theme.label,
        theme.dim,
        theme.line,
        theme.subtle_hover,
        theme.track,
    );
    let count = card.queue.len();
    let fallback = estimate_base(app, card.choices.engine, card.choices.social.is_some());
    let mut rows = div().id("export-queue-list").flex().flex_col();
    let mut total = 0.0;
    for (i, target) in card.queue.iter().enumerate() {
        let name = negs_app::model::file_name(&target.photo);
        let seconds = app
            .model
            .batch_time(&target.photo)
            .unwrap_or(fallback + retouch_seconds(app, target));
        total += seconds;
        let time = format!("~{}", crate::batch_view::duration(seconds));
        let open_path = target.photo.clone();
        let showing = app.model.source.as_deref() == Some(target.photo.as_path());
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .h(px(38.0))
                .px(px(8.0))
                .rounded(px(4.0))
                .when(showing, |d| d.bg(track))
                .when(i + 1 < count, |d| d.border_b_1().border_color(line))
                .child(
                    div()
                        .id(SharedString::from(format!("export-queue-open-{i}")))
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            this.model.open(&open_path);
                            this.fit_for_export_card();
                            this.after_model_update(cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(16.0))
                                .flex_shrink_0()
                                .font(theme.mono_font(gpui::FontWeight::NORMAL))
                                .text_size(px(10.5))
                                .text_color(dim)
                                .child(format!("{}", i + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .text_color(if showing { paper } else { label })
                                .map(crate::theme_gpui::one_line)
                                .child(name),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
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
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .text_size(px(13.0))
                                .text_color(dim)
                                .tooltip(crate::tooltip::tip("Remove from queue", theme))
                                .hover(move |s| s.bg(hover).text_color(paper))
                                .active(|s| s.opacity(0.75))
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
        "Empty".to_string()
    } else {
        format!("~{} total", crate::batch_view::duration(total))
    };
    let photographs = match count {
        0 => "No photos".to_string(),
        1 => "1 photo".to_string(),
        count => format!("{count} photos"),
    };
    let appending = app.model.batch_running();
    let hint = if count == 0 {
        "Select photos in the Library, then add them to the queue."
    } else if appending {
        "These photos join the active export with the settings below."
    } else {
        "Photos export in this order. Times are approximate."
    };
    let add = render_outlined_button(
        "export-queue-add",
        "Add selected",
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
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .child(
                            div()
                                .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                                .text_size(px(13.0))
                                .text_color(paper)
                                .child("Export queue"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(dim)
                                .child(format!("{photographs} · {total_text}")),
                        ),
                )
                .child(add),
        )
        .child(div().text_size(px(11.5)).text_color(dim).child(hint))
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(8.0))
                .border_1()
                .border_color(line)
                .bg(theme.canvas)
                .px(px(4.0))
                .py(px(4.0))
                .when(count == 0, |d| {
                    d.child(
                        div()
                            .h(px(92.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(4.0))
                            .text_center()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(label)
                                    .child("No photos yet"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(dim)
                                    .child("Use Add selected to add the Library selection."),
                            ),
                    )
                })
                .when(count > 0, |d| {
                    d.child(
                        div()
                            .id("export-queue-list")
                            .max_h(px(QUEUE_H))
                            .overflow_y_scroll()
                            .child(rows),
                    )
                }),
        )
        .into_any_element()
}

/// The Save Preview card: one column, controls below the preview.
pub(super) fn view(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    let choices = card.choices.clone();
    let job = card.job.clone();
    let queued = card.queue.len();
    let message = choices.message(&job, &card.extras, &card.preview_space);
    let (title_font, title_size) = theme.serif_spec(26.0, 600.0, false);
    let (sub_font, sub_size) = theme.serif_spec(13.0, 400.0, true);
    let (italic_font, italic_size) = theme.serif_spec(12.5, 400.0, true);
    let appending = app.model.batch_running() && job.exports();
    let heading = if appending {
        "Add to Export"
    } else if job.exports() {
        "Export Photos"
    } else {
        "Save Preview"
    };
    let subtitle = if appending {
        "Active export".to_string()
    } else if job.exports() {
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
        || app
            .model
            .library_item()
            .is_some_and(|item| card.queue.contains(&item));
    let preview_label = if matches!(&job, Job::Preview) {
        "Preview"
    } else {
        "Exported frame"
    };
    let preview = previews_open
        .then(|| current_preview(app, theme, PREVIEW_H, 410.0, choices.social, preview_label))
        .flatten();
    let recrop = matches!(&job, Job::Export).then(|| crop_button(theme, cx));

    // Destination first, as Save Preview does.
    let scope_summary = {
        let text = if appending {
            "Adds to active export queue".to_string()
        } else {
            match &job {
                Job::Batch { targets, .. } => match targets.len() {
                    0 => "No photos selected for export".to_string(),
                    1 => "1 selected photo".to_string(),
                    count => format!("{count} selected photos"),
                },
                Job::Export => "Current photo only".to_string(),
                Job::Preview => "Preview only · no original photo is changed".to_string(),
            }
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
    let body = format_choices(app, theme, window, cx)?;

    // One clear action.
    let (go_font, go_size) = theme.serif_spec(14.0, 650.0, false);
    let can_go = !job.exports() || queued > 0;
    let cancel = sheet_secondary("export-cancel", "Cancel", theme, cx, |this, _window, cx| {
        close(this, cx)
    });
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
        .when(!can_go, |d| {
            d.opacity(negs_app::theme::DISABLED_OPACITY)
                .tooltip(crate::tooltip::tip(
                    "Add photographs to the queue first.",
                    theme,
                ))
        })
        .when(can_go, |d| {
            d.cursor_pointer()
                .hover(|s| s.opacity(0.94))
                .active(|s| s.opacity(0.84))
        })
        .child(
            div()
                .font(go_font)
                .text_size(px(go_size))
                .child(if appending {
                    "Add to Export"
                } else {
                    job.button()
                }),
        )
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::NORMAL))
                .text_size(px(10.5))
                .opacity(0.65)
                .child("↩"),
        )
        .when(can_go, |d| {
            d.on_click(cx.listener(|this, _, w, cx| confirm(this, w, cx)))
        });

    let middle = div()
        .id("save-preview-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .when_some(preview, |d, preview| {
            d.child(div().pt(px(12.0)).child(preview))
        })
        .child(scope_summary)
        .child(div().pt(px(18.0)).child(destination))
        .child(div().w_full().h(px(1.0)).bg(theme.line).mt(px(SHEET_RULE)))
        .child(div().pt(px(6.0)).child(body))
        .child(
            div()
                .w_full()
                .min_w_0()
                .pt(px(14.0))
                .font(italic_font)
                .text_size(px(italic_size))
                .text_color(theme.label)
                .child(message),
        );
    let card_el = div()
        .id("export-card")
        .w_full()
        .max_w(px(CARD_W))
        .max_h(gpui::relative(1.0))
        .flex()
        .flex_col()
        .overflow_hidden()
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
                .child(
                    div()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .child(heading),
                )
                .child(
                    div()
                        .font(sub_font)
                        .text_size(px(sub_size))
                        .text_color(theme.dim)
                        .child(subtitle),
                )
                .child(div().flex_1())
                .when_some(recrop, |d, button| d.child(button)),
        )
        .child(middle)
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
fn finished_preview(
    app: &NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    height: f32,
) -> Option<AnyElement> {
    if app.model.exporting {
        return None;
    }
    let path = if let Some(path) = app
        .export_destination
        .as_ref()
        .filter(|path| path.is_file())
    {
        path
    } else {
        let run = app.model.batch.as_ref()?;
        run.journal
            .items
            .iter()
            .rev()
            .find_map(|item| item.written.as_ref())?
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
    Some(preview_frame(
        image, width, height_px, theme, height, 410.0, "Exported",
    ))
}

/// Shared Crop action for the export flow: opens the one photo crop without
/// closing the flow, so Done returns to the same export step.
pub(super) fn crop_button(
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    sheet_secondary(
        "export-crop-photo",
        "Crop",
        theme,
        cx,
        |this, _window, cx| {
            super::crop_photo_from_export(this, None, None, cx);
        },
    )
}

/// The exact exported frame: current crop, turned, and the chosen social
/// shape when one is selected. No matte: the picture bounds are the file.
pub(super) fn current_preview(
    app: &NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    height: f32,
    max_width: f32,
    social: Option<SlideFormat>,
    label: &'static str,
) -> Option<AnyElement> {
    if app.model.source.is_none() || app.model.cropping() {
        return None;
    }
    // Never a placeholder or a stand-in: the developed frame, or none.
    let picture = app.model.image.as_ref()?;
    let generation = app.model.source_generation();
    let state = &app.model.state;
    if let Some(format) = social {
        if state.border.enabled {
            return None;
        }
        let preview =
            app.export_preview_cache
                .preview(picture, generation, state, height, Some(format))?;
        return Some(preview_frame(
            preview.image,
            preview.width,
            preview.height,
            theme,
            height,
            max_width,
            label,
        ));
    }
    if let Some(image) = app.canvas.whole_image_at(app.model.revision()) {
        let dimensions = image.size(0);
        let (width, height_px) = (dimensions.width.0 as u32, dimensions.height.0 as u32);
        return Some(preview_frame(
            image, width, height_px, theme, height, max_width, label,
        ));
    }
    // A border is part of the exported frame; a borderless preview would lie.
    if state.border.enabled {
        return None;
    }
    // Zoomed, or not painted yet: the model's frame still has the crop, turned.
    let preview = app
        .export_preview_cache
        .preview(picture, generation, state, height, None)?;
    Some(preview_frame(
        preview.image,
        preview.width,
        preview.height,
        theme,
        height,
        max_width,
        label,
    ))
}

fn preview_frame(
    image: Arc<RenderImage>,
    width: u32,
    height_px: u32,
    theme: &crate::theme_gpui::GpuiTheme,
    max_height: f32,
    max_width: f32,
    label: &'static str,
) -> AnyElement {
    let scale = (max_height / height_px.max(1) as f32)
        .min(max_width / width.max(1) as f32)
        .max(0.01);
    let display_width = (width as f32 * scale).max(1.0);
    let display_height = (height_px as f32 * scale).max(1.0);
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .flex_shrink_0()
        .when(!label.is_empty(), |d| {
            d.child(div().text_size(px(10.5)).text_color(theme.dim).child(label))
        })
        .child(
            div()
                .w(px(display_width))
                .h(px(display_height))
                .rounded(px(3.0))
                .overflow_hidden()
                .child(
                    gpui::canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window, _| {
                            let _ = window.paint_image(
                                bounds,
                                bounds,
                                Default::default(),
                                image.clone(),
                                0,
                                false,
                            );
                        },
                    )
                    .size_full(),
                ),
        )
        .into_any_element()
}

/// The card for a batch under way or ended: the list, each photograph's
/// seconds or estimate, the total, and what can be done from here.
pub(super) fn progress(
    app: &NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let Some(run) = app.model.batch.as_ref() else {
        return div()
            .id("progress-panel-pending")
            .bg(theme.panel)
            .border_1()
            .border_color(theme.line)
            .p(px(16.0))
            .text_color(theme.paper)
            .child("Preparing export…")
            .into_any_element();
    };
    let (paper, label, dim, accent, track) = (
        theme.paper,
        theme.label,
        theme.dim,
        theme.accent,
        theme.track,
    );
    let (title_font, title_size) = theme.serif_spec(20.0, 600.0, false);
    let (line_font, line_size) = theme.serif_spec(13.5, 400.0, true);
    let (done, failed) = run.rule_parts();
    let finished = finished_preview(app, theme, 150.0);
    let fallback = estimate_base(
        app,
        run.journal.options.export_engine(),
        run.journal.options.social.is_some(),
    );
    let elapsed = run
        .current_started
        .map(|start| start.elapsed().as_secs_f64())
        .unwrap_or(0.0);
    let mut left = 0.0;
    for (index, item) in run.journal.items.iter().enumerate() {
        if item.status != negs_app::batch::Status::Waiting {
            continue;
        }
        let retouch = item
            .state
            .retouch_look()
            .is_some()
            .then_some(RETOUCH_SECONDS)
            .unwrap_or(0.0);
        let estimate = app
            .model
            .batch_time(&item.photo)
            .unwrap_or(fallback + retouch);
        left += if run.current == Some(index) {
            (estimate - elapsed).max(0.0)
        } else {
            estimate
        };
    }
    let rule = div()
        .relative()
        .w_full()
        .h(px(2.0))
        .mt(px(12.0))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(0.5))
                .h(px(1.0))
                .bg(track),
        )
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
        .child(
            div()
                .font(title_font)
                .text_size(px(title_size))
                .text_color(paper)
                .child(run.title()),
        )
        .child(rule)
        .child(
            div()
                .pt(px(10.0))
                .font(line_font.clone())
                .text_size(px(line_size))
                .text_color(label)
                .child(run.progress_words()),
        )
        .when(run.running, |d| {
            d.child(
                div()
                    .pt(px(3.0))
                    .text_size(px(10.5))
                    .text_color(dim)
                    .child("Times marked ~ are estimates."),
            )
        });
    let mut list = div().flex().flex_col().gap(px(4.0)).pt(px(12.0));
    for (index, item) in run.journal.items.iter().enumerate() {
        let active = run.running && run.current == Some(index);
        let (status_label, status_colour) = if active {
            ("Exporting", accent)
        } else {
            match item.status {
                negs_app::batch::Status::Done => ("Done", label),
                negs_app::batch::Status::Failed => ("Failed", theme.warn),
                negs_app::batch::Status::Skipped => ("Skipped", dim),
                negs_app::batch::Status::Waiting => ("Queued", dim),
            }
        };
        let (text, colour) = match item.status {
            negs_app::batch::Status::Done => (
                item.seconds
                    .map(crate::batch_view::duration)
                    .unwrap_or_default(),
                label,
            ),
            negs_app::batch::Status::Failed => ("failed".to_string(), dim),
            negs_app::batch::Status::Skipped => ("skipped".to_string(), dim),
            negs_app::batch::Status::Waiting => {
                let retouch = item
                    .state
                    .retouch_look()
                    .is_some()
                    .then_some(RETOUCH_SECONDS)
                    .unwrap_or(0.0);
                let estimate = app
                    .model
                    .batch_time(&item.photo)
                    .unwrap_or(fallback + retouch);
                let seconds = if run.current == Some(index) {
                    (estimate - elapsed).max(0.0)
                } else {
                    estimate
                };
                (format!("~{}", crate::batch_view::duration(seconds)), dim)
            }
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(12.5))
                        .text_color(label)
                        .map(crate::theme_gpui::one_line)
                        .child(item.title.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.0))
                        .text_color(status_colour)
                        .child(status_label),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(colour)
                        .child(text),
                ),
        );
    }
    card = card.child(list).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(12.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(dim)
                    .child(if run.running { "Total so far" } else { "Total" }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(12.5)).text_color(paper).child(
                        crate::batch_view::duration(if run.running {
                            run.seconds()
                        } else {
                            run.done_seconds()
                        }),
                    ))
                    .when(run.running, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(dim)
                                .child(format!("· ~{} left", crate::batch_view::duration(left))),
                        )
                    }),
            ),
    );
    if let Some(first) = run.failures().first().and_then(|i| i.reason.clone()) {
        card = card.child(
            div()
                .pt(px(10.0))
                .font(line_font)
                .text_size(px(line_size))
                .text_color(dim)
                .overflow_hidden()
                .text_ellipsis()
                .line_clamp(2)
                .child(first),
        );
    }
    if let Some(preview) = finished {
        card = card.child(div().pt(px(12.0)).child(preview));
    }
    let mut buttons = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(10.0))
        .pt(px(18.0));
    if run.running {
        buttons = buttons.child(render_outlined_button(
            "export-progress-add",
            "Add Photos",
            true,
            Some("Add more photos to this export.".into()),
            theme,
            cx,
            |this: &mut NegsApp, _w, cx| {
                crate::export_card::open(this, true, cx);
            },
        ));
        buttons = buttons.child(render_outlined_button(
            "export-progress-cancel",
            "Cancel",
            true,
            None,
            theme,
            cx,
            |this: &mut NegsApp, _w, cx| {
                this.model.cancel_batch();
                this.after_model_update(cx);
                cx.notify();
            },
        ));
    } else if !run.failures().is_empty() {
        buttons = buttons.child(render_outlined_button(
            "export-progress-retry",
            "Retry Failed",
            true,
            None,
            theme,
            cx,
            |this: &mut NegsApp, _w, cx| {
                this.model.retry_batch();
                this.after_model_update(cx);
                cx.notify();
            },
        ));
    }
    buttons = buttons
        .child(render_outlined_button(
            "export-progress-show",
            "Show in Files",
            true,
            None,
            theme,
            cx,
            |this: &mut NegsApp, _w, cx| {
                let (folder, written) = this.model.batch_written();
                if !written.is_empty() {
                    crate::reveal::show(&written);
                } else if let Some(path) = this
                    .export_destination
                    .as_ref()
                    .filter(|path| path.is_file())
                {
                    crate::reveal::show(std::slice::from_ref(path));
                } else {
                    crate::reveal::open_folder(&folder);
                }
                cx.notify();
            },
        ))
        .child(render_outlined_button(
            "export-progress-close",
            "Close",
            true,
            None,
            theme,
            cx,
            |this: &mut NegsApp, _w, cx| this.close_progress(cx),
        ));
    div()
        .id("export-progress-panel")
        .w(px(600.0))
        .max_w(gpui::relative(0.92))
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .px(px(26.0))
        .py(px(22.0))
        .child(card.child(buttons))
        .into_any_element()
}

/// Shared format controls: grouped sections, segmented options, conditional fields.
pub(super) fn format_choices(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    let choices = card.choices.clone();
    let job = card.job.clone();
    let (italic_font, italic_size) = theme.serif_spec(12.0, 400.0, true);
    let hover_fill = theme.subtle_hover;
    type Pick = Box<dyn Fn(&mut Choices)>;
    let row = |id: &'static str,
               label: &'static str,
               words: Vec<(String, bool, bool, Pick)>,
               extra: Option<AnyElement>,
               cx: &mut Context<NegsApp>| {
        let mut control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .flex_1()
            .min_w_0();
        if !words.is_empty() {
            let mut strip = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(2.0))
                .p(px(3.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(theme.line)
                .bg(theme.canvas)
                .max_w_full();
            for (i, (title, chosen, enabled, pick)) in words.into_iter().enumerate() {
                let pick = std::rc::Rc::new(pick);
                strip = strip.child(
                    div()
                        .id((id, i))
                        .h(px(26.0))
                        .px(px(10.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(if chosen { theme.accent } else { theme.canvas })
                        .when(chosen, |d| d.bg(theme.track))
                        .when(enabled, |d| d.cursor_pointer())
                        .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
                        .when(enabled, |d| {
                            let pick = pick.clone();
                            d.hover(move |s| s.bg(hover_fill))
                                .active(|s| s.opacity(0.82))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    if let Some(card) = this.export_card.as_mut() {
                                        take_fields(card);
                                        let before = card.choices.format;
                                        pick(&mut card.choices);
                                        if card.choices.format != before {
                                            sync_name_extension(card);
                                        }
                                    }
                                    cx.notify();
                                }))
                        })
                        .child(
                            div()
                                .font(theme.ui_font(if chosen {
                                    gpui::FontWeight::MEDIUM
                                } else {
                                    gpui::FontWeight::NORMAL
                                }))
                                .text_size(px(12.0))
                                .text_color(if chosen { theme.paper } else { theme.label })
                                .whitespace_nowrap()
                                .child(title),
                        ),
                );
            }
            control = control.child(strip);
        }
        if let Some(extra) = extra {
            control = control.child(extra);
        }
        div()
            .flex()
            .items_start()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .w(px(ROW_LABEL))
                    .flex_shrink_0()
                    .pt(px(8.0))
                    .font(theme.ui_font(gpui::FontWeight::NORMAL))
                    .text_size(px(12.0))
                    .text_color(theme.label)
                    .child(label),
            )
            .child(control)
            .into_any_element()
    };
    let section = |label: &'static str| {
        div()
            .font(theme.ui_font(gpui::FontWeight::MEDIUM))
            .text_size(px(12.0))
            .text_color(theme.paper)
            .child(label)
    };
    let mut body = div().flex().flex_col().w_full().gap(px(18.0));
    let formats: Vec<_> = OutputFormat::ALL
        .into_iter()
        .map(|f| {
            let pick: Pick = Box::new(move |c: &mut Choices| c.format = f);
            (f.title().to_string(), f == choices.format, true, pick)
        })
        .collect();
    let mut file_rows = div().flex().flex_col().gap(px(8.0)).child(row(
        "export-format",
        "Format",
        formats,
        None,
        cx,
    ));
    if job.exports() {
        let engines: Vec<_> = [ExportEngine::Fast, ExportEngine::Reference]
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.engine = e);
                (e.title().to_string(), e == choices.engine, true, pick)
            })
            .collect();
        file_rows = file_rows.child(row("export-engine", "Engine", engines, None, cx));
    }
    let jpeg = choices.format == OutputFormat::Jpeg;
    if jpeg {
        let card = app.export_card.as_ref()?;
        let field = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(render_text_input(
                "export-quality",
                &card.quality,
                TextInputStyle {
                    width: 64.0,
                    height: 26.0,
                    font_size: 12.5,
                    align_right: true,
                    ..Default::default()
                },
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
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.dim)
                    .child(format!("Quality, {}–{}", QUALITY_RANGE.0, QUALITY_RANGE.1)),
            )
            .into_any_element();
        file_rows = file_rows.child(row(
            "export-quality-row",
            "Quality",
            vec![],
            Some(field),
            cx,
        ));
    }
    body = body.child(
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(section("File"))
            .child(file_rows),
    );
    let detail_rows = if choices.social.is_none() {
        let mut rows = div().flex().flex_col().gap(px(8.0));
        let pixels = if choices.edge != Edge::Full {
            let card = app.export_card.as_ref()?;
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(render_text_input(
                        "export-pixels",
                        &card.pixels,
                        TextInputStyle {
                            width: 64.0,
                            height: 26.0,
                            font_size: 12.5,
                            align_right: true,
                            ..Default::default()
                        },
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
                    .child(div().text_size(px(11.5)).text_color(theme.dim).child("px"))
                    .into_any_element(),
            )
        } else {
            None
        };
        let edges: Vec<_> = Edge::ALL
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.edge = e);
                (e.title().to_string(), e == choices.edge, true, pick)
            })
            .collect();
        rows = rows.child(row("export-fit", "Resize", edges, pixels, cx));
        if !jpeg {
            let depths: Vec<_> = [8, 16]
                .into_iter()
                .map(|d| {
                    let pick: Pick = Box::new(move |c: &mut Choices| {
                        c.set_depth(d);
                        if !c.space_enabled(c.space) {
                            c.space = negs_app::inspector_view::output::PROPHOTO_FALLBACK;
                        }
                    });
                    (format!("{d}-bit"), choices.depth() == d, true, pick)
                })
                .collect();
            rows = rows.child(row("export-depth", "Bit depth", depths, None, cx));
        }
        let effective = choices.settings().color_space;
        let spaces: Vec<_> = (0..COLOR_SPACES.len())
            .map(|i| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.space = i);
                let title = if i == PROPHOTO {
                    "ProPhoto RGB (16-bit)".to_string()
                } else {
                    COLOR_SPACES[i].to_string()
                };
                (title, i == effective, choices.space_enabled(i), pick)
            })
            .collect();
        rows = rows.child(row("export-space", "Colour space", spaces, None, cx));
        Some(rows)
    } else {
        None
    };
    if job.exports() {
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
        let mut size_rows = div().flex().flex_col().gap(px(8.0)).child(cards);
        if choices.social.is_some() {
            size_rows = size_rows.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.dim)
                    .child(super::SOCIAL_HINT),
            );
        } else if let Some(rows) = detail_rows {
            size_rows = size_rows.child(rows);
        }
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(section("Size and colour"))
                .child(size_rows),
        );
    } else if let Some(rows) = detail_rows {
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(section("Size and colour"))
                .child(rows),
        );
    }
    if let Job::Batch { first, .. } = &job {
        let card = app.export_card.as_ref()?;
        let custom = if choices.naming == Naming::Custom {
            Some(
                render_text_input(
                    "export-custom",
                    &card.custom,
                    TextInputStyle {
                        width: 150.0,
                        height: 26.0,
                        font_size: 12.5,
                        ..Default::default()
                    },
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
                .into_any_element(),
            )
        } else {
            None
        };
        let namings: Vec<_> = Naming::ALL
            .into_iter()
            .map(|n| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.naming = n);
                (n.title().to_string(), n == choices.naming, true, pick)
            })
            .collect();
        let existing: Vec<_> = Existing::ALL
            .into_iter()
            .map(|e| {
                let pick: Pick = Box::new(move |c: &mut Choices| c.existing = e);
                (e.title().to_string(), e == choices.existing, true, pick)
            })
            .collect();
        let naming_rows = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(row("export-naming", "File name", namings, custom, cx))
            .child(
                div()
                    .pl(px(ROW_LABEL + ROW_GAP))
                    .font(italic_font.clone())
                    .text_size(px(italic_size))
                    .text_color(theme.dim)
                    .child(choices.example(first)),
            )
            .child(row(
                "export-existing",
                "If a file exists",
                existing,
                None,
                cx,
            ));
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(section("Naming"))
                .child(naming_rows),
        );
    }
    Some(body.into_any_element())
}

/// The folder and, for one photograph, the file name: Export step.
pub(super) fn destination_fields(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let job = app.export_card.as_ref()?.job.clone();
    Some({
        let card = app.export_card.as_ref()?;
        let field_style = TextInputStyle {
            width: FIELD_W,
            height: FIELD_H,
            font_size: 13.5,
            ..Default::default()
        };
        let folder = render_text_input(
            "export-folder",
            &card.folder,
            TextInputStyle {
                placeholder: "Choose a folder".into(),
                ..field_style.clone()
            },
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
        let choose = sheet_secondary(
            "export-folder-choose",
            "Choose…",
            theme,
            cx,
            |_this, _window, cx| choose_folder(cx),
        );
        let folder_row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(folder)
            .child(choose)
            .into_any_element();
        let mut fields = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(field_group(theme, "Folder", folder_row));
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
