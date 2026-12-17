//! Canvas capsule (`NegsApp.swift:494-539`): Format, Compare, Frame and
//! History at the canvas's top right, the Mac's floating stock of controls.
//! Format opens the film-format `ChoiceRow` and its menu, Compare the preview
//! modes and the two saved-version slots, Frame a viewer-only border, History
//! the named edit steps. None of the four is saved as an edit.

use gpui::{
    AnyElement, Context, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};
use negs_app::state;

use crate::NegsApp;
use crate::theme_gpui::{GpuiTheme, hex_alpha};

/// The Mac's `PreviewCompareMode` (`EditorModel.swift:168`), in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewCompare {
    #[default]
    Off,
    Wipe,
    VersionWipe,
    ThreeUp,
}

impl PreviewCompare {
    pub fn title(self) -> &'static str {
        match self {
            PreviewCompare::Off => "Edit Preview",
            PreviewCompare::Wipe => "Before vs Current",
            PreviewCompare::VersionWipe => "Version 1 vs Version 2",
            PreviewCompare::ThreeUp => "Before + Versions 1 and 2",
        }
    }

    fn versions(self) -> bool {
        matches!(self, PreviewCompare::VersionWipe | PreviewCompare::ThreeUp)
    }
}

const MODES: [PreviewCompare; 4] = [
    PreviewCompare::Off,
    PreviewCompare::Wipe,
    PreviewCompare::VersionWipe,
    PreviewCompare::ThreeUp,
];

/// Which capsule popover is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsuleMenu {
    Format,
    Compare,
    History,
}

/// The capsule. The Mac shows it whenever a photograph is open and Crop is
/// not (`NegsApp.swift:515-516`); there is no inspector or canvas-size rule.
pub fn render(app: &NegsApp, window: &gpui::Window, cx: &mut Context<NegsApp>) -> AnyElement {
    let theme = &app.theme;
    let capsule = div()
        .absolute()
        .top(px(8.0))
        .right(px(12.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .px(px(5.0))
        .py(px(4.0))
        .rounded(px(17.5))
        .bg(hex_alpha(theme.tokens.hex.panel, 0.94))
        .border_1()
        .border_color(theme.line)
        .tab_group()
        .child(capsule_button(
            "capsule-format",
            0,
            &app.capsule_focus[0],
            Icon::Format,
            "Format",
            "Choose the camera film format used for this photograph",
            theme.label,
            theme,
            window,
            cx,
            |app, cx| {
                app.format_list = false;
                app.capsule_menu = if app.capsule_menu == Some(CapsuleMenu::Format) {
                    None
                } else {
                    Some(CapsuleMenu::Format)
                };
                cx.notify();
            },
        ))
        .child(capsule_divider(theme))
        .child(capsule_button(
            "capsule-compare",
            1,
            &app.capsule_focus[1],
            Icon::Compare,
            "Compare",
            "Save and compare this photo’s original and edit versions",
            if app.preview_compare == PreviewCompare::Off {
                theme.label
            } else {
                theme.accent
            },
            theme,
            window,
            cx,
            |app, cx| {
                app.format_list = false;
                app.capsule_menu = if app.capsule_menu == Some(CapsuleMenu::Compare) {
                    None
                } else {
                    Some(CapsuleMenu::Compare)
                };
                cx.notify();
            },
        ))
        .child(capsule_divider(theme))
        .child(capsule_button(
            "capsule-frame",
            2,
            &app.capsule_focus[2],
            Icon::Frame,
            "Frame",
            "Show a viewer-only frame; it is never exported",
            if app.frame_border {
                theme.accent
            } else {
                theme.label
            },
            theme,
            window,
            cx,
            |app, cx| {
                app.frame_border = !app.frame_border;
                app.canvas.invalidate_images();
                cx.notify();
            },
        ))
        .child(capsule_divider(theme))
        .child(capsule_button(
            "capsule-history",
            3,
            &app.capsule_focus[3],
            Icon::History,
            "History",
            "Review this photo’s edit steps and jump to any of them",
            if app.capsule_menu == Some(CapsuleMenu::History) {
                theme.accent
            } else {
                theme.label
            },
            theme,
            window,
            cx,
            |app, cx| {
                app.format_list = false;
                if app.capsule_menu != Some(CapsuleMenu::History) {
                    app.history_scroll = crate::history::scroll_to_current(app);
                }
                app.capsule_menu = if app.capsule_menu == Some(CapsuleMenu::History) {
                    None
                } else {
                    Some(CapsuleMenu::History)
                };
                cx.notify();
            },
        ));

    let popover = match app.capsule_menu {
        Some(CapsuleMenu::Format) => Some(format_panel(app, theme, cx)),
        Some(CapsuleMenu::Compare) => Some(compare_panel(app, theme, cx)),
        Some(CapsuleMenu::History) => Some(crate::history::render(app, theme, cx)),
        None => None,
    };

    let mut overlay = div().absolute().inset_0();
    if app.capsule_menu.is_some() {
        // A click anywhere on the canvas closes the popover, as the Mac's does.
        overlay = overlay.child(div().absolute().inset_0().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _event, _window, cx| {
                this.capsule_menu = None;
                this.format_list = false;
                cx.notify();
            }),
        ));
    }
    match app.preview_compare {
        PreviewCompare::Wipe => {
            overlay = overlay
                .child(wipe_label("BEFORE", false, theme))
                .child(wipe_label("CURRENT", true, theme))
                .child(wipe_bar(theme, cx));
        }
        PreviewCompare::VersionWipe => {
            let canvas_w = f32::from(app.canvas.last_canvas_bounds.size.width);
            overlay = overlay
                .child(
                    div()
                        .absolute()
                        .top(px(78.0))
                        // Swift centres these on the canvas; this element's
                        // measured bounds run 35pt under the rail.
                        .left(px((canvas_w - 180.0) / 2.0 - 35.0))
                        .w(px(180.0))
                        .flex()
                        .justify_center()
                        .gap(px(8.0))
                        .child(version_choice(app, 1, theme, cx))
                        .child(version_choice(app, 2, theme, cx)),
                )
                .child(version_bar(app, theme, cx));
        }
        PreviewCompare::ThreeUp => {
            overlay = overlay.child(three_up_labels(app, theme, cx));
        }
        // Showing a saved version outside Compare: its slot on the print
        // (`NegsApp.swift`'s `VERSION n` capsule).
        PreviewCompare::Off => {
            overlay = overlay.child(version_badge(app, theme));
        }
    }
    // Menus and the capsule paint above the compare furniture, as native
    // menus do.
    overlay = overlay.child(
        div()
            .absolute()
            .top(px(8.0))
            .right(px(12.0))
            .child(capsule)
            .when_some(popover, |el, panel| el.child(panel)),
    );
    overlay.into_any_element()
}

#[derive(Clone, Copy)]
enum Icon {
    Format,
    Compare,
    Frame,
    History,
}

fn capsule_button(
    id: &'static str,
    index: isize,
    focus: &gpui::FocusHandle,
    icon: Icon,
    label: &'static str,
    help: &'static str,
    color: gpui::Hsla,
    theme: &GpuiTheme,
    window: &gpui::Window,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let focused = focus.is_focused(window);
    div()
        .id(id)
        .track_focus(focus)
        .tab_index(index)
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if focused {
            theme.paper
        } else {
            hex_alpha(0x000000, 0.0)
        })
        .cursor_pointer()
        .tooltip(crate::tooltip::tip(help, theme))
        .active(|s| s.opacity(0.62))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            cx.stop_propagation();
            on_click(this, cx);
        }))
        .child(icon_element(icon, color))
        .child(
            div()
                .font(theme.mono_font(gpui::FontWeight::SEMIBOLD))
                .text_size(px(12.0))
                .text_color(color)
                .child(label),
        )
        .into_any_element()
}

fn capsule_divider(theme: &GpuiTheme) -> AnyElement {
    div()
        .mx(px(3.0))
        .w(px(1.0))
        .h(px(16.0))
        .bg(theme.line)
        .into_any_element()
}

fn icon_element(icon: Icon, color: gpui::Hsla) -> AnyElement {
    let body = match icon {
        Icon::Format => div()
            .size(px(10.0))
            .rounded_full()
            .border_1()
            .border_color(color)
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(2.0)).rounded_full().bg(color)),
        Icon::Compare => div()
            .w(px(11.0))
            .h(px(8.0))
            .rounded(px(1.5))
            .border_1()
            .border_color(color)
            .flex()
            .justify_center()
            .child(div().w(px(1.0)).h_full().bg(color)),
        // SF's viewfinder: four corner brackets, no sides.
        Icon::History => div()
            .relative()
            .size(px(10.0))
            .rounded_full()
            .border_1()
            .border_color(color)
            .child(
                div()
                    .absolute()
                    .top(px(2.0))
                    .left(px(4.0))
                    .w(px(1.0))
                    .h(px(3.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.0))
                    .left(px(4.0))
                    .w(px(3.0))
                    .h(px(1.0))
                    .bg(color),
            ),
        Icon::Frame => div()
            .relative()
            .size(px(10.0))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(4.0))
                    .h(px(1.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(1.0))
                    .h(px(4.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(4.0))
                    .h(px(1.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(1.0))
                    .h(px(4.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w(px(4.0))
                    .h(px(1.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w(px(1.0))
                    .h(px(4.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .w(px(4.0))
                    .h(px(1.0))
                    .bg(color),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .w(px(1.0))
                    .h(px(4.0))
                    .bg(color),
            ),
    };
    body.into_any_element()
}

/// `FilmFormatPicker` inside the Mac's popover: 300 pt wide, 10 pt padding,
/// one 29 pt `ChoiceRow` whose value opens the format menu.
fn format_panel(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let mm = negs_app::json::number(&app.model.value(state::FILM_FORMAT.path()));
    let current = (!app.model.custom_film_format)
        .then(|| state::film_format(mm))
        .flatten();
    let value = current.map_or("Custom", |i| state::FILM_FORMATS[i].0);
    let active = app.format_list;
    let row = div()
        .id("capsule-film-row")
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(29.0))
        .px(px(22.0))
        .cursor_pointer()
        .hover(|s| s.bg(theme.subtle_hover))
        .on_click(cx.listener(|this, _event, _window, cx| {
            cx.stop_propagation();
            this.format_list = !this.format_list;
            cx.notify();
        }))
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::NORMAL))
                .text_size(px(12.0))
                .text_color(if active { theme.paper } else { theme.label })
                .child("Film format"),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .font(theme.ui_font(gpui::FontWeight::NORMAL))
                        .text_size(px(13.0))
                        .text_color(theme.paper)
                        .child(value),
                )
                .child(
                    div()
                        .font(theme.ui_font(gpui::FontWeight::NORMAL))
                        .text_size(px(11.0))
                        .text_color(if active { theme.paper } else { theme.dim })
                        .child("⌄"),
                ),
        );
    let mut panel = div()
        .absolute()
        .top(px(42.0))
        .right(px(75.0))
        .w(px(300.0))
        .p(px(10.0))
        .flex()
        .flex_col()
        .rounded(px(10.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(row);
    if app.model.custom_film_format || current.is_none() {
        panel = panel.child(
            div()
                .h(px(29.0))
                .px(px(22.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font(theme.ui_font(gpui::FontWeight::NORMAL))
                        .text_size(px(12.0))
                        .text_color(theme.label)
                        .child("Long edge (mm)"),
                )
                .child(
                    div()
                        .font(theme.ui_font(gpui::FontWeight::NORMAL))
                        .text_size(px(14.5))
                        .text_color(theme.paper)
                        .child(format!("{mm:.1}")),
                ),
        );
    }
    if app.format_list {
        panel = panel.child(format_menu(app, theme, cx));
    }
    panel.into_any_element()
}

/// The Mac's native menu for the format row: seven formats with a tick on
/// the current one, a divider, then `Custom…`. `ChoiceMenu` pops just under
/// the value and its rows are 22 pt high.
fn format_menu(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let mm = negs_app::json::number(&app.model.value(state::FILM_FORMAT.path()));
    let current = (!app.model.custom_film_format)
        .then(|| state::film_format(mm))
        .flatten();
    let mut menu = div()
        .absolute()
        .top(px(29.0))
        .right(px(22.0))
        .w(px(196.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .rounded(px(7.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (i, (name, _)) in state::FILM_FORMATS.iter().enumerate() {
        let checked = current == Some(i);
        menu = menu.child(menu_row(
            SharedString::from(format!("capsule-film-{i}")),
            checked,
            *name,
            theme,
            cx,
            move |this, cx| {
                this.model.choose_film_format(Some(i));
                this.format_list = false;
                this.after_model_update(cx);
                cx.notify();
            },
        ));
    }
    menu = menu.child(div().h(px(1.0)).my(px(4.0)).bg(theme.line));
    let custom = current.is_none() || app.model.custom_film_format;
    menu.child(menu_row(
        "capsule-film-custom",
        custom,
        "Custom…",
        theme,
        cx,
        |this, cx| {
            this.model.choose_film_format(None);
            this.format_list = false;
            this.after_model_update(cx);
            cx.notify();
        },
    ))
    .into_any_element()
}

/// `Compare` is the Mac's `Menu`, not a popover list: the Picker's four
/// modes, a divider, the two Save actions, a divider when versions exist, and
/// one Apply row per saved version.
fn compare_panel(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let mut menu = div()
        .absolute()
        .top(px(42.0))
        .right(px(0.0))
        .w(px(248.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    for (i, mode) in MODES.into_iter().enumerate() {
        let checked = app.preview_compare == mode;
        menu = menu.child(menu_row(
            SharedString::from(format!("capsule-compare-{i}")),
            checked,
            mode.title(),
            theme,
            cx,
            move |this, cx| set_compare(this, mode, cx),
        ));
    }
    menu = menu.child(div().h(px(1.0)).my(px(4.0)).bg(theme.line));
    menu = menu.child(menu_row(
        "capsule-save-1",
        false,
        "Save Current as Version 1",
        theme,
        cx,
        |this, cx| {
            this.model.save_version(1);
            this.capsule_menu = None;
            this.after_model_update(cx);
            cx.notify();
        },
    ));
    menu = menu.child(menu_row(
        "capsule-save-2",
        false,
        "Save Current as Version 2",
        theme,
        cx,
        |this, cx| {
            this.model.save_version(2);
            this.capsule_menu = None;
            this.after_model_update(cx);
            cx.notify();
        },
    ));
    if !app.model.saved_versions.is_empty() {
        menu = menu.child(div().h(px(1.0)).my(px(4.0)).bg(theme.line));
        for version in &app.model.saved_versions {
            let slot = version.slot;
            menu = menu.child(menu_row(
                SharedString::from(format!("capsule-apply-{slot}")),
                false,
                format!("Apply Version {slot}"),
                theme,
                cx,
                move |this, cx| {
                    this.model.apply_version(slot);
                    this.capsule_menu = None;
                    this.after_model_update(cx);
                    cx.notify();
                },
            ));
        }
    }
    menu.into_any_element()
}

fn menu_row(
    id: impl Into<SharedString>,
    checked: bool,
    label: impl Into<SharedString>,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    let label = label.into();
    div()
        .id(id)
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(hex_alpha(theme.tokens.hex.accent, 0.18)))
        .on_click(cx.listener(move |this, _event, _window, cx| {
            cx.stop_propagation();
            on_click(this, cx);
        }))
        .child(
            div()
                .w(px(12.0))
                .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                .text_size(px(11.0))
                .text_color(theme.paper)
                .child(if checked { "✓" } else { "" }),
        )
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::NORMAL))
                .text_size(px(13.0))
                .text_color(theme.label)
                .child(label),
        )
        .into_any_element()
}

/// The Mac's wipe: current on the canvas, Original left of the divider.
pub fn set_compare(app: &mut NegsApp, mode: PreviewCompare, cx: &mut Context<NegsApp>) {
    app.capsule_menu = None;
    app.format_list = false;
    let same = app.preview_compare == mode;
    app.preview_compare = mode;
    if !mode.versions() {
        app.model.stop_editing_version();
    }
    match mode {
        PreviewCompare::Wipe => {
            app.model.prepare_original();
            app.model.hold_original(true);
            app.canvas.split_mode = true;
            app.canvas.mac_wipe = true;
        }
        PreviewCompare::VersionWipe => {
            app.model.hold_original(false);
            app.canvas.split_mode = true;
            app.canvas.mac_wipe = true;
            app.model.render_version_images();
        }
        PreviewCompare::ThreeUp => {
            app.model.prepare_original();
            app.model.hold_original(true);
            app.canvas.split_mode = false;
            app.canvas.mac_wipe = false;
            app.model.render_version_images();
        }
        PreviewCompare::Off => {
            app.model.stop_editing_version();
            app.model.hold_original(false);
            app.canvas.split_mode = false;
            app.canvas.mac_wipe = false;
        }
    }
    if !same && (mode.versions() || matches!(mode, PreviewCompare::Wipe)) {
        app.canvas.split_fraction = 0.5;
    }
    app.after_model_update(cx);
    cx.notify();
}

fn wipe_label(words: &'static str, right: bool, theme: &GpuiTheme) -> AnyElement {
    div()
        .absolute()
        .top(px(98.0))
        .when(right, |el| el.right(px(12.0)))
        .when(!right, |el| el.left(px(12.0)))
        .font(theme.ui_font(gpui::FontWeight::SEMIBOLD))
        .text_size(px(10.0))
        .text_color(gpui::white())
        .child(words)
        .into_any_element()
}

/// The Mac's `versionChoice`: a small black card with the slot, its state,
/// and the accent when that version is the one the controls edit.
fn version_choice(
    app: &NegsApp,
    slot: u8,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let saved = app.model.saved_versions.iter().any(|v| v.slot == slot);
    let selected = app.model.editing_version_slot == Some(slot);
    let note = if selected {
        "EDITING"
    } else if saved {
        "Click to edit"
    } else {
        "Not saved"
    };
    let card = div()
        .id(SharedString::from(format!("capsule-version-{slot}")))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .bg(if selected {
            hex_alpha(theme.tokens.hex.accent, 0.18)
        } else {
            hex_alpha(0x000000, 0.72)
        })
        .border_1()
        .border_color(if selected {
            hex_alpha(theme.tokens.hex.accent, 0.85)
        } else {
            hex_alpha(0xffffff, 0.28)
        })
        .when(saved, |el| {
            el.cursor_pointer()
                .on_click(cx.listener(move |this, _event, _window, cx| {
                    cx.stop_propagation();
                    this.model.select_version_for_editing(slot);
                    this.after_model_update(cx);
                    cx.notify();
                }))
        })
        .when(!saved, |el| el.opacity(0.6))
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::BOLD))
                .text_size(px(10.0))
                .text_color(if selected {
                    theme.accent
                } else {
                    gpui::white()
                })
                .child(format!("VERSION {slot}")),
        )
        .child(
            div()
                .font(theme.ui_font(gpui::FontWeight::MEDIUM))
                .text_size(px(9.0))
                .text_color(if selected {
                    theme.accent
                } else {
                    gpui::white()
                })
                .child(note),
        );
    card.into_any_element()
}

fn version_bar(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let label = if app.model.version_rendering {
        "Rendering versions…"
    } else {
        "Fit Both"
    };
    wipe_bar_with(theme, cx, label)
}

/// `VERSION n` over the print while a saved version shows outside Compare
/// (`NegsApp.swift:723`).
fn version_badge(app: &NegsApp, theme: &GpuiTheme) -> AnyElement {
    let Some(slot) = app.model.preview_version_slot else {
        return div().into_any_element();
    };
    let origin = app.canvas.last_canvas_bounds;
    let Some(print) = app.canvas.print_rect else {
        return div().into_any_element();
    };
    let (x, y) = (
        print.x as f32 - f32::from(origin.origin.x),
        print.y as f32 - f32::from(origin.origin.y),
    );
    div()
        .absolute()
        .left(px(x + 12.0))
        .top(px(y + 10.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded_full()
        .bg(hex_alpha(0x000000, 0.68))
        .font(theme.ui_font(gpui::FontWeight::SEMIBOLD))
        .text_size(px(10.0))
        .text_color(gpui::white())
        .child(format!("VERSION {slot}"))
        .into_any_element()
}

/// One panel's word: `Before`, or its saved version, which click loads into
/// the controls (`comparePanel`).
fn three_up_panel(
    app: &NegsApp,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    left: f32,
    width: f32,
    third: f32,
    slot: Option<u8>,
) -> AnyElement {
    let saved = slot.is_some_and(|slot| app.model.saved_versions.iter().any(|v| v.slot == slot));
    let chosen = slot.is_some() && slot == app.model.editing_version_slot;
    let text = match slot {
        Some(slot) if saved => format!(
            "VERSION {slot}  {}",
            if chosen { "EDITING" } else { "EDIT" }
        ),
        Some(slot) => format!("VERSION {slot}"),
        None => "Before".to_string(),
    };
    let base = div()
        .absolute()
        .top(px(0.0))
        .left(px(left + width * (2.0 * third + 1.0) / 6.0 - 80.0))
        .w(px(160.0))
        .flex()
        .justify_center()
        .text_color(if chosen { theme.accent } else { theme.paper })
        .when(!saved && slot.is_some(), |d| d.opacity(0.45))
        .child(text);
    match slot.filter(|_| saved) {
        Some(slot) => base
            .id(SharedString::from(format!("three-up-version-{slot}")))
            .cursor_pointer()
            .hover(move |s| s.text_color(theme.accent))
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.model.select_version_for_editing(slot);
                this.after_model_update(cx);
                cx.notify();
            }))
            .into_any_element(),
        None => base.into_any_element(),
    }
}

/// The three panels' header (`VIEWS LINKED`, `Fit & Sync`) and their words,
/// over the print.
fn three_up_labels(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let origin = app.canvas.last_canvas_bounds;
    let print = app.canvas.print_rect;
    let (left, top, width) = match print {
        Some(print) => (
            print.x as f32 - f32::from(origin.origin.x),
            print.y as f32 - f32::from(origin.origin.y) - 22.0,
            print.width as f32,
        ),
        None => (0.0, 96.0, 0.0),
    };
    let header = div()
        .absolute()
        .top(px(top - 34.0))
        .left(px(left))
        .w(px(width))
        .h(px(22.0))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.0))
        .child(
            div()
                .px(px(9.0))
                .py(px(3.0))
                .rounded_full()
                .bg(theme.accent.opacity(0.12))
                .font(theme.mono_font(gpui::FontWeight::BOLD))
                .text_size(px(9.0))
                .text_color(theme.accent)
                .child("VIEWS LINKED"),
        )
        .child(
            div()
                .id("three-up-fit-sync")
                .px(px(11.0))
                .py(px(3.0))
                .rounded_full()
                .bg(theme.accent)
                .font(theme.ui_font(gpui::FontWeight::BOLD))
                .text_size(px(10.0))
                .text_color(theme.canvas)
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.model.zoom(true);
                    this.after_model_update(cx);
                    cx.notify();
                }))
                .child("Fit & Sync"),
        );
    let row = div()
        .absolute()
        .top(px(top))
        .left(px(left))
        .w(px(width))
        .h(px(14.0))
        .font(theme.ui_font(gpui::FontWeight::SEMIBOLD))
        .text_size(px(11.0))
        .child(three_up_panel(app, theme, cx, left, width, 0.0, None))
        .child(three_up_panel(app, theme, cx, left, width, 1.0, Some(1)))
        .child(three_up_panel(app, theme, cx, left, width, 2.0, Some(2)));
    div()
        .absolute()
        .inset_0()
        .child(header)
        .child(row)
        .into_any_element()
}

fn wipe_bar(theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    wipe_bar_with(theme, cx, "Fit")
}

fn wipe_bar_with(
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    fit_label: &'static str,
) -> AnyElement {
    let button = |id: &'static str, label: &'static str| {
        div()
            .id(id)
            .cursor_pointer()
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .hover(|s| s.bg(hex_alpha(0xffffff, 0.10)))
            .child(label)
    };
    let out = gpui::white();
    div()
        .absolute()
        .top(px(98.0))
        .right(px(24.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .bg(hex_alpha(0x000000, 0.72))
        .font(theme.mono_font(gpui::FontWeight::MEDIUM))
        .text_size(px(11.0))
        .text_color(out)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            button("wipe-out", "−").on_click(cx.listener(|this, _, _window, cx| {
                this.canvas.fit = false;
                this.canvas.zoom_by(0.8);
                cx.notify();
            })),
        )
        .child(
            button("wipe-fit", fit_label).on_click(cx.listener(|this, _, _window, cx| {
                this.set_zoom_fit(true, cx);
            })),
        )
        .child(
            button("wipe-in", "+").on_click(cx.listener(|this, _, _window, cx| {
                this.canvas.fit = false;
                this.canvas.zoom_by(1.25);
                cx.notify();
            })),
        )
        .child(div().w(px(1.0)).h(px(16.0)).bg(hex_alpha(0xffffff, 0.35)))
        .child(button("wipe-exit", "Exit Wipe").on_click(
            cx.listener(|this, _, _window, cx| set_compare(this, PreviewCompare::Off, cx)),
        ))
        .into_any_element()
}
