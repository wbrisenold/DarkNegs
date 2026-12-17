//! Session Workflow bar: four steps, their counts, and the next photograph. It
//! sits under the title band in both workspaces, so one line drives the day
//! from the first cull to the delivered folder.

use gpui::{
    AnyElement, ClickEvent, Context, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use negs_app::model::{PassProgress, PassStage, SaveState};

use crate::NegsApp;
use crate::theme_gpui::GpuiTheme;

/// The bar's height, above the canvas or the Library.
pub const PASS_HEIGHT: f32 = 52.0;

/// The pass's own state: whether the bar shows, and the current step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassState {
    pub on: bool,
    pub stage: PassStage,
}

pub fn render(app: &mut NegsApp, _window: &mut Window, cx: &mut Context<NegsApp>) -> AnyElement {
    let theme = app.theme.clone();
    let progress = app.pass_progress;
    let stage = app.pass.stage;
    let mut steps = div().flex().items_center().gap(px(4.0));
    for step in PassStage::ALL {
        steps = steps.child(step_chip(&theme, step, progress, step == stage, cx));
    }
    let next_name = match stage {
        PassStage::Cull => app.pass_next_cull.as_ref().map(|item| item.file_name()),
        PassStage::Edit => app.pass_next_edit.as_ref().map(|item| item.file_name()),
        _ => None,
    };
    let selected_count = app.model.shelf.selection.selected().len();
    let selection_label = match selected_count {
        0 => "No photos selected".to_string(),
        1 => "1 photo selected".to_string(),
        count => format!("{count} photos selected"),
    };
    let next_label = if progress.total == 0 {
        "Open a folder to start".to_string()
    } else {
        match (&next_name, stage) {
            (Some(name), PassStage::Cull) => format!("Next unculled · {name}"),
            (Some(name), _) => format!("Next unedited · {name}"),
            (None, PassStage::Cull) => "Cull complete".to_string(),
            (None, PassStage::Edit) => "Edit complete".to_string(),
            (None, PassStage::Export) => "Write the edited frames".to_string(),
            (None, PassStage::Deliver) => "Hand the folder over".to_string(),
        }
    };
    let (save_word, save_ink) = match app.model.save_state() {
        SaveState::Idle => (String::new(), theme.dim),
        SaveState::Saved => ("Saved".to_string(), theme.dim),
        SaveState::Saving => ("Saving…".to_string(), theme.paper),
        SaveState::Blocked => {
            let reason = short(app.model.save_problem().as_deref().unwrap_or(""), 42);
            if reason.is_empty() {
                ("Not saved".to_string(), theme.paper)
            } else {
                (format!("Not saved · {reason}"), theme.paper)
            }
        }
    };
    let looks: Vec<(usize, String)> = if stage == PassStage::Edit {
        app.model
            .prefs
            .looks
            .iter()
            .enumerate()
            .rev()
            .take(3)
            .map(|(index, look)| (index, look.name.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let bar = div()
        .id("pass-bar")
        .w_full()
        .h(px(PASS_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(14.0))
        .bg(theme.panel)
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .w(px(112.0))
                .flex_shrink_0()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.paper)
                        .child("Session Workflow"),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.dim)
                        .child(format!("Step {} of 4 · {}", stage.number(), stage.hint())),
                ),
        )
        .child(steps)
        .child(div().flex_1())
        .when(
            stage == PassStage::Edit && app.model.source.is_some(),
            |el| {
                el.child(bar_button(
                    "pass-save-look",
                    "Save look".into(),
                    false,
                    true,
                    &theme,
                    cx,
                    |this, cx| {
                        if let Some(name) = this.model.save_pass_look() {
                            this.model.status = format!("Look kept: {name}");
                        }
                        cx.notify();
                    },
                ))
            },
        )
        .children(looks.into_iter().map(|(index, name)| {
            bar_button(
                SharedString::from(format!("pass-look-{index}")),
                short(&name, 22).into(),
                false,
                true,
                &theme,
                cx,
                move |this, cx| {
                    if this.model.apply_pass_look(index) {
                        this.after_model_update(cx);
                        this.pass_advance(cx);
                    }
                    cx.notify();
                },
            )
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .min_w_0()
                .w(px(210.0))
                .flex_shrink_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(11.0))
                                .text_color(theme.dim)
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(1)
                                .child(next_label),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.paper)
                                .child(selection_label),
                        ),
                ),
        )
        .child(primary_button(&theme, stage, progress, cx))
        .when(!save_word.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .flex_shrink_0()
                    .child(div().w(px(5.0)).h(px(5.0)).rounded_full().bg(save_ink))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(save_ink)
                            .child(save_word),
                    ),
            )
        })
        .child(bar_button(
            "pass-off",
            "×".into(),
            false,
            true,
            &theme,
            cx,
            |this, cx| {
                this.pass.on = false;
                cx.notify();
            },
        ));
    bar.into_any_element()
}

fn primary_button(
    theme: &GpuiTheme,
    stage: PassStage,
    progress: PassProgress,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    match stage {
        PassStage::Cull | PassStage::Edit => bar_button(
            if stage == PassStage::Cull {
                "pass-next-cull"
            } else {
                "pass-next-edit"
            },
            if stage == PassStage::Cull {
                "Next unculled ›".into()
            } else {
                "Next unedited ›".into()
            },
            true,
            progress.total > 0,
            theme,
            cx,
            |this, cx| this.pass_advance(cx),
        ),
        PassStage::Export => bar_button(
            "pass-export",
            format!("Export {} edited", progress.edited).into(),
            true,
            progress.edited > 0,
            theme,
            cx,
            |this, cx| this.pass_start_export(cx),
        ),
        PassStage::Deliver => bar_button(
            "pass-folder",
            "Show in Folder".into(),
            true,
            true,
            theme,
            cx,
            |this, cx| {
                this.pass_show_folder();
                cx.notify();
            },
        ),
    }
}

fn step_chip(
    theme: &GpuiTheme,
    step: PassStage,
    progress: PassProgress,
    active: bool,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let (bg, ink, sub) = if active {
        (theme.accent, theme.canvas, theme.canvas)
    } else {
        (theme.track, theme.paper, theme.dim)
    };
    let hover = theme.subtle_hover;
    let count = match step {
        PassStage::Cull => format!("{} / {}", progress.culled, progress.total),
        PassStage::Edit => format!("{} / {}", progress.edited, progress.total),
        PassStage::Export => format!("{} edited", progress.edited),
        PassStage::Deliver => "folder".to_string(),
    };
    div()
        .id(SharedString::from(format!("pass-step-{}", step.number())))
        .h(px(32.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded(px(4.0))
        .bg(bg)
        .cursor_pointer()
        .hover(move |style| style.bg(if active { bg } else { hover }))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| this.pass_goto(step, cx)))
        .child(div().text_size(px(11.5)).text_color(ink).child(format!(
            "{} {}",
            step.number(),
            step.title()
        )))
        .child(div().text_size(px(10.0)).text_color(sub).child(count))
        .into_any_element()
}

fn bar_button(
    id: impl Into<SharedString>,
    label: SharedString,
    primary: bool,
    enabled: bool,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    act: impl Fn(&mut NegsApp, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let (bg, ink) = if primary {
        (theme.accent, theme.canvas)
    } else {
        (theme.track, theme.paper)
    };
    let hover = theme.subtle_hover;
    let id: SharedString = id.into();
    let mut el = div()
        .id(gpui::ElementId::from(id))
        .h(px(30.0))
        .px(px(11.0))
        .flex()
        .items_center()
        .flex_shrink_0()
        .rounded(px(4.0))
        .bg(bg)
        .text_size(px(11.5))
        .text_color(if enabled { ink } else { theme.dim })
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |style| {
                    if primary {
                        style.opacity(0.9)
                    } else {
                        style.bg(hover)
                    }
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| act(this, cx)))
        });
    if !enabled {
        el = el.opacity(0.55);
    }
    el.child(label).into_any_element()
}

/// Shortens a name to `keep` characters with one ellipsis.
fn short(text: &str, keep: usize) -> String {
    if text.chars().count() <= keep {
        return text.to_string();
    }
    let head: String = text.chars().take(keep.saturating_sub(1)).collect();
    format!("{head}…")
}
