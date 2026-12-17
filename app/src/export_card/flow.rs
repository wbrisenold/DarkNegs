//! The linear export flow: one step at a time, Back and Continue in place.
//! Every step shows the exact exported frame in the shell's preview stage.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use negs_app::batch;
use negs_app::export_flow::{Advance, Step};

use super::{advance, back, close, start_export};
use crate::NegsApp;

pub(super) fn view(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let step = app.export_card.as_ref()?.flow.step();
    let body = match step {
        Step::Photos => photos_step(app, theme, cx),
        Step::Format => format_step(app, theme, window, cx)?,
        Step::Export => export_step(app, theme, window, cx)?,
    };
    let action = (step != Step::Photos).then(|| super::photos::crop_button(theme, cx));
    let (title_font, title_size) = theme.serif_spec(26.0, 600.0, false);
    let heading = div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .min_w_0()
                .child(
                    div()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .child(step.title()),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.dim)
                        .child(step.hint()),
                ),
        )
        .when_some(action, |d, action| d.child(action));
    let scroll = div()
        .id("export-flow-body")
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(body);
    Some(
        div()
            .id("export-flow")
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(heading)
            .child(scroll)
            .child(footer(app, theme, cx))
            .into_any_element(),
    )
}

fn photos_step(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    super::photos::queue_section(app, theme, cx)
}

fn format_step(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    super::photos::format_choices(app, theme, window, cx)
}

/// The last step: destination, file plan and the one Export action.
fn export_step(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let (appending, choices, queue) = {
        let card = app.export_card.as_ref()?;
        (
            card.appending(&app.model),
            card.choices.clone(),
            card.queue.clone(),
        )
    };
    let destination = super::photos::destination_fields(app, theme, window, cx)?;
    let options = choices.batch_options(
        app.model.prefs.low_memory_export,
        app.model.prefs.fast_grain,
    );
    let items = app.model.batch_items(&queue, &options);
    let problems = crate::export_preflight::problems(&items);
    let detail = choices.output_summary();
    let mut rows = div().flex().flex_col().gap(px(0.0));
    for (index, item) in items.iter().enumerate() {
        let name = options.file_name(
            &batch::batch_name(&item.photo, &item.title),
            &item.state.film,
        );
        let problem = problems
            .iter()
            .find(|problem| problem.photo == item.photo && problem.variant == item.variant);
        rows = rows.child(plan_row(
            theme,
            name,
            detail.clone(),
            problem.map(|problem| problem.reason.clone()),
            index + 1 == items.len(),
        ));
    }
    let count = items.len();
    let file_word = if count == 1 { "file" } else { "files" };
    let summary = format!(
        "{count} {file_word} · {} · {detail}",
        choices.format.title()
    );
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .when(appending, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(12.0))
                        .py(px(9.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(theme.line)
                        .bg(theme.canvas)
                        .child(div().w(px(2.0)).h(px(14.0)).rounded_full().bg(theme.accent))
                        .child(
                            div().text_size(px(12.0)).text_color(theme.label).child(
                                "Adds these photos to the active export with these settings.",
                            ),
                        ),
                )
            })
            .child(destination)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                                    .text_size(px(12.5))
                                    .text_color(theme.paper)
                                    .child("Files"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.dim)
                                    .child(summary),
                            ),
                    )
                    .child(
                        div()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(theme.line)
                            .bg(theme.canvas)
                            .px(px(12.0))
                            .py(px(2.0))
                            .child(
                                div()
                                    .id("export-plan-list")
                                    .max_h(px(220.0))
                                    .overflow_y_scroll()
                                    .child(rows),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.dim)
                            .child("Finished files stay if you close the flow during the run."),
                    ),
            )
            .into_any_element(),
    )
}

fn plan_row(
    theme: &crate::theme_gpui::GpuiTheme,
    name: String,
    size: String,
    problem: Option<String>,
    last: bool,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(8.0))
        .when(!last, |d| d.border_b_1().border_color(theme.line))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.paper)
                        .map(crate::theme_gpui::one_line)
                        .child(name),
                )
                .when_some(problem, |d, reason| {
                    d.child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.warn)
                            .child(reason),
                    )
                }),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(11.5))
                .text_color(theme.dim)
                .child(size),
        )
        .into_any_element()
}

fn footer(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let (step, verdict, count, appending) = {
        let Some(card) = app.export_card.as_ref() else {
            return div().into_any_element();
        };
        (
            card.flow.step(),
            card.flow.can_advance(card.queue.len()),
            card.queue.len(),
            card.appending(&app.model),
        )
    };
    let last = step == Step::Export;
    let reason = match verdict {
        Advance::Needs(reason) => Some(reason),
        Advance::Ready => None,
    };
    let label = if last {
        if appending {
            "Add to Export".to_owned()
        } else if count == 1 {
            "Export Photo".to_owned()
        } else {
            format!("Export {count} Photos")
        }
    } else if step == Step::Photos {
        "Continue to Format".to_owned()
    } else {
        "Continue to Export".to_owned()
    };
    let secondary = if step == Step::Photos {
        super::photos::sheet_secondary("export-cancel", "Cancel", theme, cx, |this, _w, cx| {
            close(this, cx)
        })
    } else {
        super::photos::sheet_secondary("export-back", "Back", theme, cx, |this, _w, cx| {
            back(this, cx)
        })
    };
    let (go_font, go_size) = theme.serif_spec(14.0, 650.0, false);
    let go = div()
        .id("export-continue")
        .h(px(34.0))
        .min_w(px(112.0))
        .px(px(22.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.fill)
        .text_color(theme.on_fill)
        .whitespace_nowrap()
        .when(reason.is_some(), |d| {
            d.opacity(negs_app::theme::DISABLED_OPACITY)
                .tooltip(crate::tooltip::tip(
                    reason.clone().unwrap_or_default(),
                    theme,
                ))
        })
        .when(reason.is_none(), |d| {
            d.cursor_pointer()
                .hover(|s| s.opacity(0.94))
                .active(|s| s.opacity(0.84))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if last {
                        start_export(this, w, cx);
                    } else {
                        advance(this, cx);
                    }
                }))
        })
        .child(div().font(go_font).text_size(px(go_size)).child(label));
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .pt(px(16.0))
        .border_t_1()
        .border_color(theme.line)
        .child(secondary)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .when_some(reason, |d, reason| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.dim)
                            .child(reason),
                    )
                })
                .child(go),
        )
        .into_any_element()
}
