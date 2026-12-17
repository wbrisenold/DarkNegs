//! Copy Edits…: the groups a Copy Edits takes and a Paste Edits pastes
//! (`copyEditsChoosing` on the Mac). The choice is kept in the app's
//! preferences under the Mac's key, so it survives a restart.

use std::collections::BTreeSet;

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use negs_library::edits::EditGroup;

use crate::NegsApp;
use crate::widgets::controls::render_outlined_button;

/// The open card's choice.
pub struct Card {
    pub groups: BTreeSet<EditGroup>,
}

pub fn open(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.model.library_item().is_none() {
        app.model.refuse("Open a photograph first.");
        cx.notify();
        return;
    }
    app.copy_edits = Some(Card {
        groups: app.model.prefs.library.copy_groups(),
    });
    cx.notify();
}

pub fn close(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    app.copy_edits = None;
    cx.notify();
}

/// Esc closes; Return copies with the ticks as they are.
pub fn key(app: &mut NegsApp, key: &str, window: &mut Window, cx: &mut Context<NegsApp>) -> bool {
    if app.copy_edits.is_none() {
        return false;
    }
    match key {
        "escape" => close(app, cx),
        "enter" => copy(app, window, cx),
        _ => {}
    }
    true
}

fn copy(app: &mut NegsApp, _window: &mut Window, cx: &mut Context<NegsApp>) {
    let Some(card) = app.copy_edits.take() else {
        return;
    };
    app.model.copy_edits(None, Some(card.groups));
    app.after_model_update(cx);
    cx.notify();
}

pub fn render(app: &NegsApp, cx: &mut Context<NegsApp>) -> Option<AnyElement> {
    let card = app.copy_edits.as_ref()?;
    let theme = &app.theme;
    let (title_font, title_size) = theme.serif_spec(20.0, 600.0, false);
    let mut rows = div().flex().flex_col().pt(px(8.0));
    for group in EditGroup::ALL {
        let on = card.groups.contains(&group);
        rows = rows.child(
            div()
                .id(SharedString::from(format!("copy-edit-{}", group.key())))
                .flex()
                .items_center()
                .gap(px(10.0))
                .py(px(5.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _w, cx| {
                    if let Some(card) = this.copy_edits.as_mut()
                        && !card.groups.remove(&group)
                    {
                        card.groups.insert(group);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(13.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(if on { theme.accent } else { theme.dim })
                        .when(on, |el: Div| el.bg(theme.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(theme.panel)
                                .child(if on { "✓" } else { "" }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .text_color(theme.paper)
                        .child(group.title()),
                ),
        );
    }
    let card_el = div()
        .id("copy-edits")
        .w(px(430.0))
        .max_w_full()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(10.0))
        .shadow_lg()
        .pl(px(26.0))
        .pr(px(26.0))
        .pt(px(22.0))
        .pb(px(20.0))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .font(title_font)
                .text_size(px(title_size))
                .text_color(theme.paper)
                .child("Copy Edits"),
        )
        .child(
            div()
                .pt(px(4.0))
                .text_size(px(12.0))
                .text_color(theme.dim)
                .child("Ticked groups go with Copy Edits and Paste Edits. Escape closes."),
        )
        .child(rows)
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(10.0))
                .pt(px(16.0))
                .child(render_outlined_button(
                    "copy-edits-cancel",
                    "Cancel",
                    true,
                    None,
                    theme,
                    cx,
                    |this, _window, cx| close(this, cx),
                ))
                .child(render_outlined_button(
                    "copy-edits-go",
                    "Copy Edits",
                    !card.groups.is_empty(),
                    Some("Copies the ticked groups of the open photograph.".into()),
                    theme,
                    cx,
                    |this, window, cx| copy(this, window, cx),
                )),
        );
    let (dim_hex, dim_alpha) = theme.tokens.dimming();
    Some(
        div()
            .id("copy-edits-scrim")
            .absolute()
            .top(px(crate::titlebar::TITLEBAR_HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(crate::theme_gpui::hex_alpha(dim_hex, dim_alpha))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _w, cx| close(this, cx)),
            )
            .child(card_el)
            .into_any_element(),
    )
}
