//! The status line's words for an export or a batch, and the batch's rule.
//! An export never blocks the window: its progress and outcome live here,
//! with Show to reveal the files and Cancel while it runs.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px, relative,
};

use crate::NegsApp;

/// "3.4 s", or "1 m 04 s" above a minute.
pub fn duration(seconds: f64) -> String {
    if seconds >= 60.0 {
        let minutes = (seconds / 60.0) as u64;
        let rest = (seconds - minutes as f64 * 60.0).round() as u64;
        format!("{minutes} m {rest:02} s")
    } else {
        format!("{seconds:.1} s")
    }
}

/// The status line's words for an export or a batch, the rule's share
/// while a batch runs, and whether a Show link and a Cancel belong there.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Words {
    pub text: String,
    pub strong: Option<String>,
    pub dim: Option<String>,
    pub progress: Option<f64>,
    pub show: bool,
    pub cancel_export: bool,
}

pub fn words(model: &negs_app::model::Model) -> Option<Words> {
    let batch = model.batch.as_ref();
    if let Some(run) = batch.filter(|b| b.running) {
        return Some(Words {
            text: run.progress_words(),
            dim: Some(format!("· {}", duration(run.seconds()))),
            progress: Some(run.fraction()),
            show: true,
            ..Default::default()
        });
    }
    if let Some(words) = &model.lightroom.words {
        return Some(Words {
            text: words.clone(),
            ..Default::default()
        });
    }
    if let Some(run) = batch.filter(|b| b.needs_attention()) {
        let (text, strong) = run.outcome_words();
        return Some(Words {
            text,
            strong,
            dim: Some(format!("· {}", duration(run.done_seconds()))),
            show: true,
            ..Default::default()
        });
    }
    if model.exporting {
        let name = model
            .source
            .as_deref()
            .map(negs_app::model::file_name)
            .unwrap_or_default();
        let folder = model
            .export_folder
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map(|f| f.to_string_lossy().into_owned());
        let text = match folder {
            Some(folder) => format!("Exporting {name} to {folder}"),
            None => format!("Exporting {name}"),
        };
        return Some(Words {
            text,
            dim: Some(format!("· {} s", model.export_started.elapsed().as_secs())),
            cancel_export: true,
            ..Default::default()
        });
    }
    None
}

/// The status line's part: words, the rule, Show and Cancel.
pub fn render_words(app: &NegsApp, words: Words, cx: &mut Context<NegsApp>) -> AnyElement {
    let theme = &app.theme;
    let (paper, dim, accent) = (theme.paper, theme.dim, theme.accent);
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .min_w_0()
        .child(div().text_color(theme.label).truncate().child(words.text))
        .when_some(words.strong, |el, s| {
            el.child(div().text_color(theme.label).child("·")).child(
                div()
                    .font_weight(gpui::FontWeight(600.0))
                    .text_color(paper)
                    .child(s),
            )
        })
        .when_some(words.dim, |el, d| el.child(div().text_color(dim).child(d)))
        .when_some(words.progress, |el, f| {
            el.child(
                div()
                    .w(px(90.0))
                    .h(px(3.0))
                    .rounded(px(2.0))
                    .bg(theme.track)
                    .child(
                        div()
                            .h_full()
                            .rounded(px(2.0))
                            .bg(accent)
                            .w(relative(f.clamp(0.0, 1.0) as f32)),
                    ),
            )
        })
        .when(words.show, |el| {
            let track = theme.track;
            let label = theme.label;
            el.child(
                div()
                    .id("batch-show")
                    .cursor_pointer()
                    .border_b_1()
                    .border_color(track)
                    .text_color(dim)
                    .hover(move |s| s.text_color(label))
                    .child("Progress")
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.toggle_progress(cx);
                    })),
            )
        })
        .when(words.cancel_export, |el| {
            el.child(
                div()
                    .id("export-cancel-status")
                    .cursor_pointer()
                    .px(px(6.0))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(theme.track)
                    .text_color(theme.label)
                    .hover(move |s| s.text_color(paper))
                    .child("Cancel")
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.model.cancel_export();
                        this.after_model_update(cx);
                        cx.notify();
                    })),
            )
        })
        .into_any_element()
}

/// Offers to resume a batch the last session didn't finish, once launch
/// has settled (the Mac's `offerBatchResume`, `ui/batch.rs`).
pub fn offer_resume(app: &mut NegsApp, window: &mut gpui::Window, cx: &mut Context<NegsApp>) {
    let Some(journal) = app.model.unfinished_batch() else {
        return;
    };
    let title = resume_title(&journal);
    let _ = window;
    let answer = app.ask(
        crate::alert::Alert::new(
            title,
            Some("Negs quit before the export finished. Each photograph exports with its edits as they were when you chose Export."),
            vec![crate::alert::Button::new("Resume"), crate::alert::Button::new("Discard")],
        ),
        cx,
    );
    cx.spawn(async move |this, cx| {
        let resume = answer.recv().await.is_ok_and(|a| a.button == 0);
        let _ = this.update(cx, |app, cx| {
            app.model.resume_batch(journal, resume);
            if resume && app.model.batch.is_some() {
                app.progress_open = true;
                app.model.batch_popover_shown = true;
            }
            app.after_model_update(cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn resume_title(journal: &negs_app::batch::Journal) -> String {
    let count = journal.remaining();
    let photographs = if count == 1 {
        "1 photograph".to_string()
    } else {
        format!("{count} photographs")
    };
    let folder = journal
        .destination
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    match journal.options.lightroom.as_deref() {
        Some(kind) => format!(
            "Resume sending {photographs} to {}?",
            negs_app::batch::lightroom_title(kind)
        ),
        None => format!("Resume exporting {photographs} to “{folder}”?"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use negs_app::batch::{Item, Journal, Options, Run, Status};
    use std::path::PathBuf;

    fn run(statuses: &[Status], running: bool) -> Run {
        let items = statuses
            .iter()
            .enumerate()
            .map(|(i, s)| Item {
                photo: PathBuf::from(format!("/p/DSC_{i}.NEF")),
                variant: None,
                title: format!("DSC_{i}"),
                state: Default::default(),
                needs_match: false,
                stores_match: false,
                rating: None,
                file_name: format!("DSC_{i}.jpg"),
                size: None,
                look: None,
                options: None,
                status: *s,
                reason: (*s == Status::Failed).then(|| "Out of memory".into()),
                written: None,
                seconds: None,
            })
            .collect();
        Run {
            journal: Journal::new(PathBuf::from("/out/Roll"), Options::default(), items),
            current: running.then_some(1),
            running,
            cancelled: false,
            current_started: None,
        }
    }

    #[test]
    fn the_resume_offer_counts_what_is_left() {
        let r = run(&[Status::Done, Status::Waiting, Status::Waiting], false);
        assert_eq!(
            resume_title(&r.journal),
            "Resume exporting 2 photographs to “Roll”?"
        );
        let mut one = run(&[Status::Done, Status::Waiting], false);
        one.journal.options.lightroom = Some("classic".into());
        assert_eq!(
            resume_title(&one.journal),
            "Resume sending 1 photograph to Lightroom Classic?"
        );
    }

    #[test]
    fn seconds_read_as_seconds_and_minutes() {
        assert_eq!(duration(3.42), "3.4 s");
        assert_eq!(duration(64.0), "1 m 04 s");
    }
}
