//! The linear export flow: one step at a time, Back and Continue in place.
//! The steps reuse the existing queue, choices, carousel editor, preflight
//! and exporters; this file draws them and nothing else.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px, prelude::FluentBuilder,
};
use negs_app::batch;
use negs_app::export_flow::{Advance, Output, Step};

use super::{advance, back, go_to, start_export};
use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;

const BODY_W: f32 = 880.0;

pub(super) fn view(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    if card.picker_open {
        return Some(picker(app, theme, cx));
    }
    let step = card.flow.step();
    let body = match step {
        Step::Photos => super::photos::queue_section(app, theme, cx),
        Step::Output => output_step(app, theme, cx),
        Step::Format => format_step(app, theme, window, cx)?,
        Step::Review => review_step(app, theme, window, cx)?,
        Step::Export => export_step(app, theme, cx),
    };
    let (title_font, title_size) = theme.serif_spec(19.0, 600.0, false);
    Some(div().id("export-flow").w_full().max_w(px(BODY_W)).flex().flex_col().gap(px(14.0))
        .child(div().flex().flex_col().gap(px(2.0))
            .child(div().text_size(px(9.5)).text_color(theme.dim).child(step.title().to_uppercase()))
            .child(div().font(title_font).text_size(px(title_size)).text_color(theme.paper).child(step.title()))
            .child(div().text_size(px(11.5)).text_color(theme.dim).child(step.hint())))
        .child(body)
        .child(footer(app, theme, window, cx))
        .into_any_element())
}

/// Two choices, one line each, with the current count.
fn output_step(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else { return div().into_any_element() };
    let chosen = card.flow.output();
    let count = card.queue.len();
    let mut cards = div().flex().flex_col().gap(px(6.0));
    for (index, choice) in Output::ALL.into_iter().enumerate() {
        let picked = choice == chosen;
        cards = cards.child(div()
            .id(("export-output", index))
            .flex().items_center().gap(px(12.0)).px(px(14.0)).py(px(11.0)).rounded(px(5.0))
            .border_1().border_color(if picked { theme.accent } else { theme.line })
            .bg(if picked { theme.track } else { theme.panel })
            .cursor_pointer().hover(move |s| s.bg(theme.subtle_hover))
            .on_click(cx.listener(move |this, _, _w, cx| {
                if let Some(card) = this.export_card.as_mut() {
                    card.flow.set_output(choice);
                }
                cx.notify();
            }))
            .child(div().w(px(12.0)).h(px(12.0)).flex_shrink_0().rounded_full()
                .border_1().border_color(if picked { theme.accent } else { theme.dim })
                .when(picked, |d| d.bg(theme.accent)))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().text_size(px(13.0)).text_color(theme.paper).child(choice.title()))
                .child(div().text_size(px(11.0)).text_color(theme.dim).child(choice.detail())))
            .child(div().text_size(px(11.0)).text_color(theme.label).child(match choice {
                Output::Separate => format!("{count} file{}", if count == 1 { "" } else { "s" }),
                Output::Carousel => format!("{count} slide{}", if count == 1 { "" } else { "s" }),
            })));
    }
    cards.into_any_element()
}

fn format_step(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let output = app.export_card.as_ref()?.flow.output();
    match output {
        Output::Separate => super::photos::choices_body(app, theme, window, cx),
        // The carousel keeps its existing editor; the flow owns the export.
        Output::Carousel => Some(super::carousel_editor::view(app, theme, window, cx, false)),
    }
}

/// The plan: every file, its size and type, and any blocking reason.
fn review_step(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let card = app.export_card.as_ref()?;
    let output = card.flow.output();
    let queue = card.queue.clone();
    let choices = card.choices.clone();
    let options = choices.batch_options(app.model.prefs.low_memory_export, app.model.prefs.fast_grain);
    let destination = super::photos::destination_fields(app, theme, window, cx)?;
    let mut rows = div().flex().flex_col();
    if output == Output::Carousel {
        if let Some(project) = app.social.as_ref().map(|session| &session.project) {
            for (index, slide) in project.slides.iter().enumerate() {
                let (width, height) = slide.effective_format(project.format).pixels();
                rows = rows.child(plan_row(theme, format!("{:02}  {}", index + 1, slide.name), format!("{width} × {height}"), "Slide", None));
            }
        }
    } else {
        let items = app.model.batch_items(&queue, &options);
        let problems = crate::export_preflight::problems(&items);
        for item in &items {
            let name = options.file_name(&batch::batch_name(&item.photo, &item.title), &item.state.film);
            let problem = problems.iter().find(|problem| problem.photo == item.photo && problem.variant == item.variant);
            let size = options.size().summary().unwrap_or_else(|| "Full size".into());
            rows = rows.child(plan_row(theme, name, size, options.output_format().title(), problem.map(|problem| problem.reason.clone())));
        }
    }
    let format = if output == Output::Carousel { carousel_format(app) } else { choices.format.title().to_string() };
    let heading = if output == Output::Carousel {
        format!("{} · {}", carousel_format(app), "1080 px")
    } else {
        format!("{format} · {}", choices.size().summary().unwrap_or_else(|| "Full size".into()))
    };
    Some(div().flex().flex_col().gap(px(14.0))
        .child(destination)
        .child(div().flex().flex_col()
            .child(div().flex().items_center().justify_between().pb(px(4.0))
                .child(div().font(theme.ui_font(gpui::FontWeight::MEDIUM)).text_size(px(12.5)).text_color(theme.label).child("Files"))
                .child(div().text_size(px(11.0)).text_color(theme.dim).child(heading)))
            .child(div().rounded(px(4.0)).border_1().border_color(theme.line).bg(theme.canvas).px(px(10.0)).py(px(2.0)).child(rows)))
        .into_any_element())
}

fn plan_row(theme: &crate::theme_gpui::GpuiTheme, name: String, size: String, format: &str, problem: Option<String>) -> AnyElement {
    div().flex().items_center().justify_between().gap(px(10.0)).py(px(7.0)).border_b_1().border_color(theme.line)
        .child(div().flex().flex_col().gap(px(1.0)).min_w_0()
            .child(div().text_size(px(12.5)).text_color(theme.paper).map(crate::theme_gpui::one_line).child(name))
            .when_some(problem, |d, reason| d.child(div().text_size(px(10.5)).text_color(theme.warn).child(reason))))
        .child(div().flex().items_center().gap(px(10.0)).flex_shrink_0()
            .child(div().text_size(px(11.0)).text_color(theme.dim).child(size))
            .child(div().text_size(px(11.0)).text_color(theme.label).child(format.to_string())))
        .into_any_element()
}

/// The last step: what will be written, then one action.
fn export_step(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else { return div().into_any_element() };
    let output = card.flow.output();
    let count = card.queue.len();
    let folder = card.folder.text().trim().to_string();
    let (files, format, size) = if output == Output::Carousel {
        (format!("{count} slide{}", if count == 1 { "" } else { "s" }), carousel_format(app), "1080 px".to_string())
    } else {
        (
            format!("{count} file{}", if count == 1 { "" } else { "s" }),
            card.choices.format.title().to_string(),
            card.choices.size().summary().unwrap_or_else(|| "Full size".into()),
        )
    };
    let mut lines = div().flex().flex_col().gap(px(6.0));
    for (label, value) in [("Files", files), ("Format", format), ("Size", size), ("Folder", folder)] {
        lines = lines.child(div().flex().items_start().gap(px(10.0))
            .child(div().w(px(64.0)).flex_shrink_0().text_size(px(11.5)).text_color(theme.dim).child(label))
            .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(theme.paper).child(value)));
    }
    div().flex().flex_col().gap(px(10.0)).p(px(16.0)).rounded(px(6.0)).border_1().border_color(theme.line).bg(theme.panel)
        .child(lines)
        .child(div().text_size(px(11.0)).text_color(theme.dim).child("Finished files stay if you close the flow during the run."))
        .into_any_element()
}

fn footer(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, window: &mut Window, cx: &mut Context<NegsApp>) -> AnyElement {
    let Some(card) = app.export_card.as_ref() else { return div().into_any_element() };
    let step = card.flow.step();
    let verdict = card.flow.can_advance(card.queue.len());
    let last = step == Step::Export;
    let label = if last { "Export" } else { "Continue" };
    let reason = match verdict {
        Advance::Needs(reason) => Some(reason),
        Advance::Ready => None,
    };
    let back_button = render_outlined_button("export-back", "Back", step != Step::Photos, None, theme, cx, |this: &mut NegsApp, _w, cx| back(this, cx));
    let (go_font, go_size) = theme.serif_spec(14.0, 650.0, false);
    let go = div()
        .id("export-continue")
        .h(px(32.0)).min_w(px(96.0)).px(px(18.0)).rounded_full()
        .flex().items_center().justify_center()
        .bg(theme.fill).text_color(theme.on_fill).whitespace_nowrap()
        .when(reason.is_some(), |d| d.opacity(negs_app::theme::DISABLED_OPACITY).tooltip(crate::tooltip::tip(reason.clone().unwrap_or_default(), theme)))
        .when(reason.is_none(), |d| d.cursor_pointer().hover(|s| s.opacity(0.94)).active(|s| s.opacity(0.84))
            .on_click(cx.listener(move |this, _, w, cx| {
                if last { start_export(this, w, cx) } else { advance(this, cx) }
            })))
        .child(div().font(go_font).text_size(px(go_size)).child(label));
    div().flex().items_center().justify_between().gap(px(10.0)).pt(px(12.0)).border_t_1().border_color(theme.line)
        .child(back_button)
        .child(div().flex().items_center().gap(px(10.0))
            .when_some(reason, |d, reason| d.child(div().text_size(px(11.5)).text_color(theme.dim).child(reason)))
            .child(go))
        .into_any_element()
}

/// Saved sets: the existing project list, behind one button.
fn picker(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let back_button = render_outlined_button("export-picker-back", "Back", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
        if let Some(card) = this.export_card.as_mut() {
            card.picker_open = false;
        }
        cx.notify();
    });
    div().flex().flex_col().gap(px(10.0)).w_full().max_w(px(BODY_W))
        .child(div().flex().items_center().gap(px(10.0))
            .child(back_button)
            .child(div().text_size(px(12.0)).text_color(theme.dim).child("Open a saved set, or go back and start a new one.")))
        .child(super::carousel_library::view(app, theme, cx))
        .into_any_element()
}

fn carousel_format(app: &NegsApp) -> String {
    match app.social_export_format {
        negs_app::social::SlideExportFormat::Png => "PNG".into(),
        negs_app::social::SlideExportFormat::Jpeg => "JPEG".into(),
        negs_app::social::SlideExportFormat::Tiff => "TIFF".into(),
    }
}
