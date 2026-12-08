//! The Library workspace's shell (`LibraryWorkspaceView.swift`): the three
//! panes the browse slice fills in, drawn in the editor's darkroom language.
//! Until the folder tree lands it says where the photographs will live and
//! leads back to the open photograph, which is the one real action it has.

use std::path::Path;

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, prelude::*, px};
use negs_app::model::Workspace;

use crate::NegsApp;
use crate::theme_gpui::{GpuiTheme, one_line, scale};

/// The catalog rail's width (`LibraryWorkspaceView`'s `220`).
pub const SIDEBAR_WIDTH: f32 = 220.0;

/// The inspector rail's width (the Mac's `300`).
pub const INSPECTOR_WIDTH: f32 = 300.0;

pub fn render(app: &NegsApp, _window: &mut Window, cx: &mut Context<NegsApp>) -> AnyElement {
    let theme = &app.theme;
    let source = app.model.source.clone();
    let folder = source.as_deref().and_then(Path::parent).map(Path::to_path_buf);
    let name = source.as_deref().map(negs_app::model::file_name).unwrap_or_default();

    div()
        .id("library-workspace")
        .flex_1()
        .w_full()
        .h_full()
        .min_h_0()
        .flex()
        .flex_row()
        .bg(theme.canvas)
        .child(sidebar(theme, folder.as_deref()))
        .child(div().w(px(1.0)).h_full().flex_shrink_0().bg(theme.line))
        .child(centre(theme, source.as_deref(), cx))
        .child(div().w(px(1.0)).h_full().flex_shrink_0().bg(theme.line))
        .child(inspector(theme, folder.as_deref(), &name))
        .into_any_element()
}

/// A tracked uppercase section head, as the inspector's (`L19`).
fn section_head(theme: &GpuiTheme, word: &'static str) -> AnyElement {
    let (head_font, head_size) = theme.serif_spec(scale::SECTION_HEAD, 700.0, false);
    div()
        .h(px(18.0))
        .flex()
        .items_center()
        .font(head_font)
        .text_size(px(head_size))
        .text_color(theme.label)
        .child(word)
        .into_any_element()
}

fn sidebar(theme: &GpuiTheme, folder: Option<&Path>) -> AnyElement {
    let (row_font, row_size) = theme.serif_spec(scale::ROW_LABEL, 600.0, false);
    let (note_font, note_size) = theme.serif_spec(scale::HINT, 400.0, true);
    let folder_name = folder
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut column = div()
        .id("library-sidebar")
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .bg(theme.panel)
        .px(px(18.0))
        .pt(px(18.0))
        .child(section_head(theme, "LIBRARY"))
        .child(
            div()
                .h(px(26.0))
                .rounded(px(4.0))
                .bg(theme.subtle_active)
                .px(px(8.0))
                .flex()
                .items_center()
                .font(row_font.clone())
                .text_size(px(row_size))
                .text_color(theme.paper)
                .child("Photographs"),
        )
        .child(div().h(px(10.0)))
        .child(section_head(theme, "FOLDERS"));

    column = match folder {
        Some(path) => column
            .child(
                div()
                    .h(px(26.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .font(row_font)
                    .text_size(px(row_size))
                    .text_color(theme.label)
                    .child(one_line(div().child(if folder_name.is_empty() {
                        path.display().to_string()
                    } else {
                        folder_name.clone()
                    }))),
            )
            .child(
                one_line(div()
                    .px(px(8.0))
                    .font(note_font)
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child(path.display().to_string())),
            ),
        None => column.child(
            div()
                .px(px(8.0))
                .font(note_font)
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child("No folder yet."),
        ),
    };

    column
        .into_any_element()
}

fn centre(theme: &GpuiTheme, source: Option<&Path>, cx: &mut Context<NegsApp>) -> AnyElement {
    let (title_font, title_size) = theme.serif_spec(scale::MODULE_TITLE, 600.0, false);
    let (head_font, head_size) = theme.serif_spec(26.0, 600.0, false);
    let (tag_font, tag_size) = theme.serif_spec(16.0, 400.0, true);
    let (note_font, note_size) = theme.serif_spec(14.0, 400.0, true);
    let (action_font, action_size) = theme.serif_spec(16.0, 600.0, false);
    let (track, dim) = (theme.track, theme.dim);
    let develop_help = "Develop the open photograph (E)";
    let open_help = if cfg!(target_os = "macos") {
        "Open a photograph or a folder (\u{2318}O)"
    } else {
        "Open a photograph or a folder (Ctrl+O)"
    };
    let open_photo = source.is_some();

    div()
        .id("library-centre")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(46.0))
                .flex_shrink_0()
                .px(px(22.0))
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(theme.line)
                .child(
                    div()
                        .font(title_font)
                        .text_size(px(title_size))
                        .text_color(theme.paper)
                        .child("Library"),
                )
                .child(
                    div()
                        .font(note_font.clone())
                        .text_size(px(note_size))
                        .text_color(theme.dim)
                        .child("One folder, read as it is."),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px(px(24.0))
                .text_center()
                .child(
                    div()
                        .font(head_font)
                        .text_size(px(head_size))
                        .text_color(theme.paper)
                        .child("Your photographs, where you keep them."),
                )
                .child(
                    div()
                        .pt(px(10.0))
                        .font(tag_font)
                        .text_size(px(tag_size))
                        .text_color(theme.label)
                        .child("Every mark lives in the photograph’s own sidecar."),
                )
                .child(
                    div()
                        .pt(px(14.0))
                        .font(note_font.clone())
                        .text_size(px(note_size))
                        .text_color(dim)
                        .child("The folder tree, facets and search arrive with the browse slice."),
                )
                .child(
                    div()
                        .pt(px(26.0))
                        .flex()
                        .items_baseline()
                        .justify_center()
                        .whitespace_nowrap()
                        .font(action_font)
                        .text_size(px(action_size))
                        .text_color(theme.paper)
                        .child(if open_photo {
                            div()
                                .id("library-develop")
                                .relative()
                                .cursor_pointer()
                                .tooltip(crate::tooltip::tip(develop_help, theme))
                                .group("library-develop")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.show_workspace(Workspace::Develop, window, cx)
                                }))
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom(px(-1.0))
                                        .h(px(1.5))
                                        .bg(track)
                                        .group_hover("library-develop", move |s| s.bg(dim)),
                                )
                                .child("Develop")
                        } else {
                            div()
                                .id("library-open")
                                .relative()
                                .cursor_pointer()
                                .tooltip(crate::tooltip::tip(open_help, theme))
                                .group("library-open")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.prompt_open_photo(window, cx)
                                }))
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom(px(-1.0))
                                        .h(px(1.5))
                                        .bg(track)
                                        .group_hover("library-open", move |s| s.bg(dim)),
                                )
                                .child("Open")
                        })
                        .child(div().child(if open_photo {
                            "\u{a0}the open photograph"
                        } else {
                            "\u{a0}a photograph or a folder"
                        })),
                ),
        )
        .into_any_element()
}

fn inspector(theme: &GpuiTheme, folder: Option<&Path>, name: &str) -> AnyElement {
    let (name_font, name_size) = theme.serif_spec(13.5, 600.0, false);
    let (note_font, note_size) = theme.serif_spec(scale::HINT, 400.0, true);
    let path = folder.map(|p| p.display().to_string()).unwrap_or_default();

    let mut column = div()
        .id("library-inspector")
        .w(px(INSPECTOR_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .px(px(18.0))
        .pt(px(18.0))
        .child(section_head(theme, "INSPECTOR"));

    column = if name.is_empty() {
        column.child(
            div()
                .pt(px(8.0))
                .font(note_font.clone())
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child("Select a photograph to inspect it."),
        )
    } else {
        column
            .child(
                div()
                    .pt(px(8.0))
                    .font(name_font)
                    .text_size(px(name_size))
                    .text_color(theme.paper)
                    .child(one_line(div().child(name.to_string()))),
            )
            .child(
                div()
                    .pt(px(4.0))
                    .font(note_font.clone())
                    .text_size(px(note_size))
                    .text_color(theme.dim)
                    .child(one_line(div().child(path))),
            )
    };

    column
        .child(
            div()
                .pt(px(14.0))
                .font(note_font)
                .text_size(px(note_size))
                .text_color(theme.dim)
                .child("Marks, facets and culling join it with the browse slice."),
        )
        .into_any_element()
}
