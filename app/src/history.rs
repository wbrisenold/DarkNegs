//! Develop History popover: the named undo steps, with the state on screen
//! marked. A click travels to that step through the model's own undo and redo.

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, ScrollDelta, ScrollEvent, SharedString,
    Styled, div, prelude::*, px,
};

use crate::NegsApp;
use crate::theme_gpui::GpuiTheme;

const ROW: f32 = 24.0;
const GAP: f32 = 1.0;
const VIEWPORT: f32 = 320.0;

/// The list's content height and viewport height.
fn metrics(lines: usize) -> (f32, f32) {
    let content = (lines as f32 * (ROW + GAP) - GAP).max(0.0);
    (content, content.min(VIEWPORT))
}

/// The scroll that brings a row into view; unchanged when it already is.
fn keep_visible(row_top: f32, height: f32, scroll: f32) -> f32 {
    if row_top < scroll {
        row_top
    } else if row_top + ROW > scroll + height {
        row_top + ROW - height
    } else {
        scroll
    }
}

/// Where the list opens: the state on screen in view, not the oldest step.
pub fn scroll_to_current(app: &NegsApp) -> f32 {
    let history = app.model.history();
    let (content, height) = metrics(history.lines.len());
    let top = history.current as f32 * (ROW + GAP);
    keep_visible(top, height, 0.0).clamp(0.0, content - height)
}

pub fn render(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let history = app.model.history();
    let pitch = ROW + GAP;
    let (content, height) = metrics(history.lines.len());
    let scroll = app.history_scroll.clamp(0.0, content - height);

    let mut list = div().flex().flex_col().gap(px(GAP));
    for (index, line) in history.lines.iter().enumerate() {
        let position = line.position;
        let row_top = index as f32 * pitch;
        let current = index == history.current;
        let done = index < history.current;
        let color = if current {
            theme.accent
        } else if done {
            theme.paper
        } else {
            theme.dim
        };
        let marker = div()
            .size(px(5.0))
            .rounded_full()
            .flex_shrink_0()
            .when(current || done, |el| el.bg(color))
            .when(!current && !done, |el| el.border_1().border_color(color));
        list = list.child(
            div()
                .id(SharedString::from(format!("history-step-{index}")))
                .h(px(ROW))
                .w_full()
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .when(current, |el| el.bg(theme.subtle_active))
                .hover(|el| el.bg(theme.subtle_hover))
                .child(marker)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(color)
                        .child(line.title.clone()),
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    if this.model.travel_history(position) {
                        this.history_scroll = keep_visible(row_top, height, this.history_scroll);
                    }
                    this.after_model_update(cx);
                    cx.notify();
                })),
        );
    }

    let viewport = div()
        .relative()
        .w_full()
        .h(px(height))
        .overflow_hidden()
        .on_scroll(cx.listener(move |this, event: &ScrollEvent, _window, cx| {
            let (dy, notch) = match event.delta {
                ScrollDelta::Pixels(p) => (f32::from(p.y) as f64, false),
                ScrollDelta::Lines(l) => (l.y as f64, true),
            };
            let step = if notch { dy * 40.0 } else { dy };
            this.history_scroll = (this.history_scroll - step as f32).clamp(0.0, content - height);
            cx.notify();
        }))
        .child(
            div()
                .absolute()
                .top(px(-scroll))
                .left_0()
                .right_0()
                .child(list),
        );

    div()
        .id("history-panel")
        .absolute()
        .top(px(42.0))
        .right(px(12.0))
        .w(px(300.0))
        .p(px(10.0))
        .flex()
        .flex_col()
        .rounded(px(10.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .h(px(20.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .font(theme.ui_font(gpui::FontWeight::SEMIBOLD))
                .text_size(px(9.0))
                .text_color(theme.dim)
                .child("HISTORY"),
        )
        .child(viewport)
        .child(
            div()
                .pt(px(6.0))
                .px(px(8.0))
                .text_size(px(9.5))
                .text_color(theme.dim)
                .child("Click a step to go there. History covers edits; Undo still covers marks and moves."),
        )
        .into_any_element()
}
