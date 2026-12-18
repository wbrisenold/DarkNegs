//! Export workspace: persistent exact-frame preview beside focused step.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use negs_app::export_flow::Step;

use super::{Job, close, go_to};
use crate::NegsApp;

pub(super) fn view(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    content: AnyElement,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    if matches!(
        app.export_card.as_ref().map(|card| &card.job),
        Some(Job::Preview)
    ) {
        return save_preview_overlay(theme, content);
    }
    let (title_font, title_size) = theme.serif_spec(19.0, 600.0, false);
    let (step, social, photo_count, appending) = match app.export_card.as_ref() {
        Some(card) => (
            card.flow.step(),
            card.choices.social,
            card.queue.len(),
            card.appending(&app.model),
        ),
        None => (Step::default(), None, 0, false),
    };
    let preview = super::photos::current_preview(app, theme, 500.0, 340.0, social, "");
    let has_preview = preview.is_some();
    let source_name = app
        .model
        .source
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "No photo selected".into());
    let count_label = match (appending, photo_count) {
        (true, 0) => "No photos to add".to_owned(),
        (true, 1) => "1 photo to add".to_owned(),
        (true, count) => format!("{count} photos to add"),
        (false, 0) => "No photos in this export".to_owned(),
        (false, 1) => "1 photo in this export".to_owned(),
        (false, count) => format!("{count} photos in this export"),
    };
    let hover_bg = theme.subtle_hover;
    let mut steps = div().flex().items_center().gap(px(4.0));
    for (index, each) in Step::ALL.into_iter().enumerate() {
        let current = each == step;
        let reachable = each <= step;
        if index > 0 {
            steps = steps.child(div().w(px(12.0)).h(px(1.0)).bg(theme.line));
        }
        let badge = div()
            .w(px(18.0))
            .h(px(18.0))
            .flex_shrink_0()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(if current {
                theme.fill
            } else if reachable {
                theme.dim
            } else {
                theme.line
            })
            .when(current, |d| d.bg(theme.fill))
            .when(!current, |d| d.bg(theme.canvas))
            .child(
                div()
                    .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                    .text_size(px(9.5))
                    .text_color(if current {
                        theme.on_fill
                    } else if reachable {
                        theme.label
                    } else {
                        theme.dim
                    })
                    .child(format!("{}", index + 1)),
            );
        let item = div()
            .id(("export-step", index))
            .h(px(30.0))
            .px(px(7.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .gap(px(7.0))
            .when(reachable && !current, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _w, cx| go_to(this, each, cx)))
            })
            .child(badge)
            .child(
                div()
                    .font(theme.ui_font(if current {
                        gpui::FontWeight::MEDIUM
                    } else {
                        gpui::FontWeight::NORMAL
                    }))
                    .text_size(px(12.0))
                    .text_color(if current {
                        theme.paper
                    } else if reachable {
                        theme.label
                    } else {
                        theme.dim
                    })
                    .whitespace_nowrap()
                    .child(each.title()),
            );
        steps = steps.child(item);
    }
    let close_hover = theme.subtle_hover;
    let close_ink = theme.dim;
    let close_paper = theme.paper;
    let close_button = div()
        .id("export-workspace-close")
        .w(px(28.0))
        .h(px(28.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.0))
        .text_color(close_ink)
        .cursor_pointer()
        .hover(move |s| s.bg(close_hover).text_color(close_paper))
        .active(move |s| s.bg(close_hover))
        .tooltip(crate::tooltip::tip("Close export.", theme))
        .on_click(cx.listener(|this, _, _w, cx| close(this, cx)))
        .child("✕");
    let header = div()
        .h(px(64.0))
        .w_full()
        .flex_shrink_0()
        .px(px(28.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(px(8.0))
                .child(
                    div()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .whitespace_nowrap()
                        .child("Export studio"),
                )
                .when(appending, |d| {
                    d.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.accent)
                            .whitespace_nowrap()
                            .child("Adding photos"),
                    )
                }),
        )
        .child(steps)
        .child(
            div()
                .w(px(28.0))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .child(close_button),
        );
    let stage = div()
        .w(px(400.0))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(theme.line)
        .bg(theme.canvas)
        .child(
            div()
                .px(px(24.0))
                .pt(px(22.0))
                .pb(px(4.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                        .text_size(px(11.5))
                        .text_color(theme.dim)
                        .child("Preview"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.paper)
                        .map(crate::theme_gpui::one_line)
                        .child(source_name),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.dim)
                        .child(count_label),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .px(px(24.0))
                .py(px(16.0))
                .when_some(preview, |d, preview| d.child(preview))
                .when(!has_preview, |d| {
                    d.child(
                        div()
                            .max_w(px(240.0))
                            .text_center()
                            .text_size(px(12.0))
                            .text_color(theme.dim)
                            .child("Choose a photo in the queue to see its exported frame."),
                    )
                }),
        )
        .child(
            div()
                .px(px(24.0))
                .pb(px(20.0))
                .text_size(px(10.5))
                .text_color(theme.dim)
                .child("Exact exported frame. No UI matte or overlay is included."),
        );
    let content_box = div()
        .id("export-workspace-content")
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .px(px(28.0))
        .py(px(24.0));
    div()
        .id("export-overlay")
        .absolute()
        .top(px(crate::titlebar::TITLEBAR_HEIGHT))
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .bg(theme.canvas.opacity(0.55))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id("export-workspace")
                .w_full()
                .max_w(px(1180.0))
                .h_full()
                .min_h_0()
                .max_h(gpui::relative(1.0))
                .flex()
                .rounded(px(12.0))
                .border_1()
                .border_color(theme.line)
                .bg(theme.panel)
                .shadow_lg()
                .overflow_hidden()
                .child(stage)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .bg(theme.panel)
                        .child(header)
                        .child(content_box.child(content)),
                ),
        )
        .into_any_element()
}

/// Save Preview keeps its own single card, without the step pills or export stage.
fn save_preview_overlay(theme: &crate::theme_gpui::GpuiTheme, content: AnyElement) -> AnyElement {
    div()
        .id("save-preview-overlay")
        .absolute()
        .top(px(crate::titlebar::TITLEBAR_HEIGHT))
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .bg(theme.canvas.opacity(0.55))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .h_full()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .child(content),
        )
        .into_any_element()
}
