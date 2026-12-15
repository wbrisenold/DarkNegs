//! Workspace shell: header with the five steps, content and close.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, prelude::FluentBuilder,
};
use negs_app::export_flow::{Output, Step};

use super::{close, go_to};
use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;

pub(super) fn view(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, content: AnyElement, cx: &mut Context<NegsApp>) -> AnyElement {
    let (font, size) = theme.serif_spec(17.0, 600.0, false);
    let (step, output, picker) = app
        .export_card
        .as_ref()
        .map(|card| (card.flow.step(), card.flow.output(), card.picker_open))
        .unwrap_or_default();
    let mut steps = div().flex().items_center().gap(px(14.0));
    for (index, each) in Step::ALL.into_iter().enumerate() {
        let current = each == step;
        let reachable = each <= step;
        steps = steps.child(div()
            .id(("export-step", index))
            .flex().items_center().gap(px(5.0)).pb(px(2.0))
            .border_b_1().border_color(if current { theme.accent } else { theme.line })
            .text_color(if current { theme.paper } else if reachable { theme.label } else { theme.dim })
            .text_size(px(11.0))
            .when(reachable && !current, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.text_color(theme.paper))
                    .on_click(cx.listener(move |this, _, _w, cx| go_to(this, each, cx)))
            })
            .child(div().text_size(px(9.5)).text_color(if current { theme.accent } else { theme.dim }).child(format!("{:02}", index + 1)))
            .child(each.title()));
    }
    let saved = (output == Output::Carousel && !picker).then(|| {
        render_outlined_button("export-saved-sets", "Saved sets…", true, Some("Open an earlier carousel.".into()), theme, cx, |this: &mut NegsApp, _w, cx| {
            if let Some(card) = this.export_card.as_mut() {
                card.picker_open = true;
            }
            if !this.social_projects_loaded {
                this.refresh_social_projects();
            }
            cx.notify();
        })
    });
    let header = div().h(px(52.0)).w_full().flex_shrink_0().px(px(20.0)).flex().items_center().justify_between()
        .border_b_1().border_color(theme.line).bg(theme.panel)
        .child(div().flex().items_baseline().gap(px(10.0))
            .child(div().text_size(px(9.5)).text_color(theme.dim).child("EXPORT"))
            .child(div().font(font).text_size(px(size)).text_color(theme.paper).child("Studio")))
        .when(!picker, |d| d.child(steps))
        .child(div().flex().items_center().gap(px(8.0))
            .when_some(saved, |d, button| d.child(button))
            .child(render_outlined_button("export-workspace-close", "✕", true, Some("Close export.".into()), theme, cx, |this: &mut NegsApp, _w, cx| close(this, cx))));
    let content_box = div().id("export-workspace-content").flex_1().min_h_0().overflow_y_scroll().flex().justify_center().px(px(24.0)).py(px(20.0));
    let content_box = if step == Step::Photos { content_box.items_start() } else { content_box };
    // A card over the workspace, never a full page: the photograph and panels
    // stay visible around it, and the card keeps its own bounded shape.
    div().id("export-overlay").absolute().top(px(crate::titlebar::TITLEBAR_HEIGHT)).left_0().right_0().bottom_0()
        .flex().items_center().justify_center().p(px(26.0))
        .child(
            div().id("export-workspace").w_full().max_w(px(940.0)).h_full().max_h(px(820.0)).flex().flex_col()
                .rounded(px(10.0)).border_1().border_color(theme.line).bg(theme.canvas).overflow_hidden()
                .child(header)
                .child(content_box.child(content)),
        )
        .into_any_element()
}
