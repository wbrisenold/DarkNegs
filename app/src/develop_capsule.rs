//! Canvas capsule (`NegsApp.swift:494-539`): Format, Compare and Frame at the
//! canvas's top right, the Mac's floating stock of controls. Format opens the
//! film-format picker, Compare the preview wipe, Frame a viewer-only border;
//! none of the three is saved as an edit.

use gpui::{
    AnyElement, Context, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};
use negs_app::state;

use crate::NegsApp;
use crate::theme_gpui::{GpuiTheme, hex_alpha};

/// The Mac's `PreviewCompareMode`, less the version modes the Linux port has
/// no saved-version renders for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewCompare {
    #[default]
    Off,
    Wipe,
}

impl PreviewCompare {
    pub fn title(self) -> &'static str {
        match self {
            PreviewCompare::Off => "Edit Preview",
            PreviewCompare::Wipe => "Before vs Current",
        }
    }
}

/// Which capsule popover is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsuleMenu {
    Format,
    Compare,
}

/// The capsule. Hidden while cropping or with no photograph, as the Mac's.
pub fn render(app: &NegsApp, cx: &mut Context<NegsApp>) -> AnyElement {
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
        .child(capsule_button(
            "capsule-format",
            Icon::Format,
            "Format",
            "Choose the camera film format used for this photograph",
            theme.label,
            theme,
            cx,
            |app, cx| {
                app.capsule_menu = if app.capsule_menu == Some(CapsuleMenu::Format) { None } else { Some(CapsuleMenu::Format) };
                cx.notify();
            },
        ))
        .child(capsule_divider(theme))
        .child(capsule_button(
            "capsule-compare",
            Icon::Compare,
            "Compare",
            "Compare the original with the current edit",
            theme.label,
            theme,
            cx,
            |app, cx| {
                app.capsule_menu = if app.capsule_menu == Some(CapsuleMenu::Compare) { None } else { Some(CapsuleMenu::Compare) };
                cx.notify();
            },
        ))
        .child(capsule_divider(theme))
        .child(capsule_button(
            "capsule-frame",
            Icon::Frame,
            "Frame",
            "Show a viewer-only frame; it is never exported",
            if app.frame_border { theme.accent } else { theme.label },
            theme,
            cx,
            |app, cx| {
                app.frame_border = !app.frame_border;
                cx.notify();
            },
        ));

    let popover = match app.capsule_menu {
        Some(CapsuleMenu::Format) => Some(format_panel(app, theme, cx)),
        Some(CapsuleMenu::Compare) => Some(compare_panel(app, theme, cx)),
        None => None,
    };

    let mut overlay = div().absolute().inset_0();
    if app.capsule_menu.is_some() {
        // A click anywhere on the canvas closes the popover, as Mac's does.
        overlay = overlay.child(
            div()
                .absolute()
                .inset_0()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _event, _window, cx| {
                    this.capsule_menu = None;
                    cx.notify();
                })),
        );
    }
    overlay = overlay.child(
        div()
            .absolute()
            .top(px(8.0))
            .right(px(12.0))
            .child(capsule)
            .when_some(popover, |el, panel| el.child(panel)),
    );
    if app.preview_compare == PreviewCompare::Wipe {
        overlay = overlay
            .child(wipe_label("BEFORE", false, theme))
            .child(wipe_label("CURRENT", true, theme))
            .child(wipe_bar(theme, cx));
    }
    overlay.into_any_element()
}

#[derive(Clone, Copy)]
enum Icon {
    Format,
    Compare,
    Frame,
}

fn capsule_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    help: &'static str,
    color: gpui::Hsla,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    on_click: impl Fn(&mut NegsApp, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(12.0))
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
    div().mx(px(3.0)).w(px(1.0)).h(px(16.0)).bg(theme.line).into_any_element()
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
        Icon::Frame => div()
            .relative()
            .size(px(10.0))
            .child(div().absolute().top_0().left_0().w(px(4.0)).h(px(1.0)).bg(color))
            .child(div().absolute().top_0().left_0().w(px(1.0)).h(px(4.0)).bg(color))
            .child(div().absolute().top_0().right_0().w(px(4.0)).h(px(1.0)).bg(color))
            .child(div().absolute().top_0().right_0().w(px(1.0)).h(px(4.0)).bg(color))
            .child(div().absolute().bottom_0().left_0().w(px(4.0)).h(px(1.0)).bg(color))
            .child(div().absolute().bottom_0().left_0().w(px(1.0)).h(px(4.0)).bg(color))
            .child(div().absolute().bottom_0().right_0().w(px(4.0)).h(px(1.0)).bg(color))
            .child(div().absolute().bottom_0().right_0().w(px(1.0)).h(px(4.0)).bg(color)),
    };
    body.into_any_element()
}

fn format_panel(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let mm = negs_app::json::number(&app.model.value(state::FILM_FORMAT.path()));
    let current = (!app.model.custom_film_format).then(|| state::film_format(mm)).flatten();
    let rows = state::FILM_FORMATS.iter().enumerate().map(|(i, (name, _))| {
        let checked = current == Some(i);
        let tex = theme;
        div()
            .id(SharedString::from(format!("capsule-film-{i}")))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(24.0))
            .px(px(6.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .hover(|s| s.bg(tex.subtle_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                this.model.choose_film_format(Some(i));
                this.capsule_menu = None;
                this.after_model_update(cx);
                cx.notify();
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
                    .font(theme.mono_font(gpui::FontWeight::NORMAL))
                    .text_size(px(12.5))
                    .text_color(if checked { theme.paper } else { theme.label })
                    .child(*name),
            )
    });
    div()
        .absolute()
        .top(px(42.0))
        .right(px(0.0))
        .w(px(300.0))
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .rounded(px(10.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .mb(px(4.0))
                .font(theme.ui_font(gpui::FontWeight::BOLD))
                .text_size(px(8.5))
                .text_color(theme.dim)
                .child("FILM FORMAT"),
        )
        .children(rows)
        .into_any_element()
}

fn compare_panel(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let modes = [PreviewCompare::Off, PreviewCompare::Wipe];
    let rows = modes.into_iter().enumerate().map(|(i, mode)| {
        let checked = app.preview_compare == mode;
        let tex = theme;
        div()
            .id(SharedString::from(format!("capsule-compare-{i}")))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(26.0))
            .px(px(8.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .hover(|s| s.bg(tex.subtle_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                cx.stop_propagation();
                set_compare(this, mode, cx);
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
                    .text_color(if checked { theme.paper } else { theme.label })
                    .child(mode.title()),
            )
    });
    div()
        .absolute()
        .top(px(42.0))
        .right(px(0.0))
        .w(px(220.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(rows)
        .into_any_element()
}

/// The Mac's wipe: current on the canvas, Original left of the divider.
pub fn set_compare(app: &mut NegsApp, mode: PreviewCompare, cx: &mut Context<NegsApp>) {
    app.capsule_menu = None;
    if app.preview_compare == mode {
        cx.notify();
        return;
    }
    app.preview_compare = mode;
    match mode {
        PreviewCompare::Wipe => {
            app.model.prepare_original();
            app.model.hold_original(true);
            app.canvas.split_mode = true;
            app.canvas.mac_wipe = true;
            app.canvas.split_fraction = 0.5;
        }
        PreviewCompare::Off => {
            app.model.hold_original(false);
            app.canvas.split_mode = false;
            app.canvas.mac_wipe = false;
        }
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

fn wipe_bar(theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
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
        .bottom(px(11.0))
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
        .child(button("wipe-out", "−").on_click(cx.listener(|this, _, _window, cx| {
            this.canvas.fit = false;
            this.canvas.zoom_by(0.8);
            cx.notify();
        })))
        .child(button("wipe-fit", "Fit").on_click(cx.listener(|this, _, _window, cx| {
            this.set_zoom_fit(true, cx);
        })))
        .child(button("wipe-in", "+").on_click(cx.listener(|this, _, _window, cx| {
            this.canvas.fit = false;
            this.canvas.zoom_by(1.25);
            cx.notify();
        })))
        .child(div().w(px(1.0)).h(px(16.0)).bg(hex_alpha(0xffffff, 0.35)))
        .child(button("wipe-exit", "Exit Wipe").on_click(cx.listener(|this, _, _window, cx| {
            set_compare(this, PreviewCompare::Off, cx);
        })))
        .into_any_element()
}
