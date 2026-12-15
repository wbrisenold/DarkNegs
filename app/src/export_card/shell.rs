//! Workspace shell: header, surface tabs and close.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use super::{ExportMode, SHEET_PAD, close};
use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;

pub(super) fn view(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, content: AnyElement, top: bool, cx: &mut Context<NegsApp>) -> AnyElement {
    let (font, size) = theme.serif_spec(18.0, 500.0, false);
    let mut modes = div().flex().items_center().gap(px(4.0));
    for mode in [ExportMode::Photos, ExportMode::Carousel] {
        let selected = app.export_card.as_ref().is_some_and(|card| card.mode == mode);
        let label = match mode { ExportMode::Photos => "Quick Export", ExportMode::Carousel => "Carousel" };
        modes = modes.child(div()
            .id(match mode { ExportMode::Photos => "export-mode-photos", ExportMode::Carousel => "export-mode-carousel" })
            .px(px(12.0)).py(px(7.0)).rounded(px(3.0)).cursor_pointer()
            .bg(if selected { theme.track } else { theme.panel })
            .text_color(if selected { theme.paper } else { theme.label }).text_size(px(12.5)).child(label)
            .on_click(cx.listener(move |this, _, _window, cx| {
                if let Some(card) = this.export_card.as_mut() { card.mode = mode; }
                this.last_export_mode = mode;
                if mode == ExportMode::Carousel {
                    if !this.social_projects_loaded {
                        this.refresh_social_projects();
                    }
                    if let Some(id) = this.social_project_id.clone()
                        && this.social.is_none()
                    {
                        let _ = this.open_social_project(&id, cx);
                    }
                }
                cx.notify();
            })));
    }
    let header = div().h(px(58.0)).w_full().flex_shrink_0().px(px(22.0)).flex().items_center().justify_between()
        .border_b_1().border_color(theme.line).bg(theme.panel)
        .child(div().font(font).text_size(px(size)).text_color(theme.paper).child("Export"))
        .child(modes)
        .child(render_outlined_button("export-workspace-close", "Close", true, None, theme, cx, |this: &mut NegsApp, _w, cx| close(this, cx)));
    let content_box = div().id("export-workspace-content").flex_1().min_h_0().overflow_y_scroll().flex().justify_center().px(px(SHEET_PAD)).py(px(SHEET_PAD));
    let content_box = if top { content_box.items_start() } else { content_box };
    div().id("export-workspace").absolute().top(px(crate::titlebar::TITLEBAR_HEIGHT)).left_0().right_0().bottom_0().flex().flex_col().bg(theme.canvas)
        .child(header)
        .child(content_box.child(content))
        .into_any_element()
}
