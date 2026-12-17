//! The develop workspace's left column (`NegsApp.swift`'s `EditorCanvas`,
//! `PrintLabel.swift` and `PhotoBrowser.swift`'s `PhotoRail`): the STOCKS
//! label over the folder's photographs, 196 wide on film, beside the print.
//!
//! The rail is one canvas, like the strip: only the rows near the scroll
//! paint, thumbnails come from `thumbs.rs`, and the Mac's marks
//! (`PhotoMarks`) and card borders are reused from `strip.rs`. F6 hides the
//! photographs and leaves "Photo strip hidden", as the Mac does.

use std::cell::Cell as StdCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, ContentMask, Context, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point,
    ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement, Styled, TextRun, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use negs_app::model::Workspace;
use negs_app::sheet_rules::ThumbSize;
use negs_library::Flag;

use crate::NegsApp;
use crate::strip::{self, Cell, FramePaint, Inks, paint_marks, paint_picture};
use crate::theme_gpui::{GpuiTheme, one_line};

/// The Mac's `Theme.Size.photoRail`.
pub const RAIL_WIDTH: f32 = 196.0;
const PAD: f32 = 10.0;
/// Mac's `Theme.Size.photoRailThumbnail`; card is image + 6 pt padding a side.
const IMAGE_W: f32 = 168.0;
const CARD_W: f32 = IMAGE_W + 12.0;
const IMAGE_H: f32 = 88.0;
const CARD_H: f32 = 6.0 + IMAGE_H + 4.0 + 12.0 + 6.0;
const GAP: f32 = 7.0;
const STEP: f32 = CARD_H + GAP;
const HEADER_H: f32 = 37.0;

#[derive(Default)]
pub struct RailState {
    pub scroll: f32,
    pub hover: Option<usize>,
    pub pressed: Option<usize>,
    /// The open photograph at the last frame, to centre a new one once.
    open: Option<PathBuf>,
    needs_centre: bool,
    /// The list's painted bounds (`print_label` takes the rest).
    bounds: Rc<StdCell<Bounds<Pixels>>>,
}

/// The whole column; `None` while the Library, grid or Image Only covers it.
pub fn render(
    app: &mut NegsApp,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    if app.model.source.is_none() || app.canvas.image_only || app.grid.covers() {
        return None;
    }
    let theme = app.theme.clone();
    let label = print_label(app, &theme, cx);
    let body = if app.model.tray_shown().is_some() {
        // The stock tray takes the rail's photographs away, as on the Mac;
        // the label stays.
        div().flex_1().into_any_element()
    } else if app.model.prefs.filmstrip_visible {
        photo_rail(app, &theme, window, cx)
    } else {
        hidden_strip(&theme, cx)
    };
    Some(
        div()
            .id("develop-rail")
            .w(px(RAIL_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.film)
            .border_r_1()
            .border_color(theme.line)
            .child(label)
            .child(body)
            .into_any_element(),
    )
}

/// "STOCKS": the film, the paper and the output look, the Mac's
/// `PrintLabel` moved off the photograph into the rail.
fn print_label(app: &NegsApp, theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let words = crate::canvas::print_words(app);
    let scanning = words.scanning;
    let original = words.original;
    let look_raw = negs_app::json::string(&app.model.value("io.render_look"));
    let look = look_title(look_raw);
    // Mac tints a changed output look with the accent, like a tab's dot.
    let look_color = if matches!(look_raw, "" | "off") {
        theme.paper
    } else {
        theme.accent
    };
    let label_font = theme.ui_font(FontWeight::BOLD);
    let film_font = theme.mono_font(FontWeight::SEMIBOLD);
    let paper_font = theme.mono_font(FontWeight::MEDIUM);
    let original_note = if original {
        Some(if scanning {
            "Showing original · not printed — scanning the film"
        } else {
            "Showing original · printed on"
        })
    } else {
        None
    };
    let film_color = if original { theme.dim } else { theme.paper };
    let paper_color = if original || scanning {
        theme.dim
    } else {
        theme.paper
    };
    let header = div()
        .flex()
        .items_center()
        .gap(px(7.0))
        .child(div().text_size(px(11.0)).text_color(theme.label).child("◉"))
        .child(
            div()
                .font(label_font.clone())
                .text_size(px(10.0))
                .text_color(theme.label)
                .child("STOCKS"),
        )
        .child(div().flex_1())
        .child(
            div()
                .font(theme.ui_font(FontWeight::SEMIBOLD))
                .text_size(px(9.0))
                .text_color(theme.dim)
                .child(if scanning { "SCAN" } else { "PRINT" }),
        );
    div()
        .w_full()
        .flex_shrink_0()
        .p(px(11.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .bg(theme.panel)
        .border_b_1()
        .border_color(theme.line)
        .child(header)
        .child(control_row(
            "FILM",
            stock_button(
                "stock-film",
                &words.film,
                film_color,
                film_font,
                theme,
                cx,
                |this, cx| {
                    this.open_stock_menu(false, false, point(px(RAIL_WIDTH + 2.0), px(120.0)), cx)
                },
            ),
            theme,
        ))
        .child(control_row(
            "PAPER",
            stock_button(
                "stock-paper",
                &words.paper,
                paper_color,
                paper_font,
                theme,
                cx,
                |this, cx| {
                    this.open_stock_menu(true, false, point(px(RAIL_WIDTH + 2.0), px(190.0)), cx)
                },
            ),
            theme,
        ))
        .when(original_note.is_some(), |el| {
            el.child(
                div()
                    .font(theme.serif_spec(11.0, 400.0, true).0)
                    .text_size(px(11.0))
                    .text_color(theme.dim)
                    .child(original_note.unwrap_or_default()),
            )
        })
        .child(control_row(
            "OUTPUT",
            {
                let theme = theme;
                let name = look.to_string();
                div()
                    .id("stock-output")
                    .w_full()
                    .h(px(29.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(6.0))
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.line)
                    .font(theme.mono_font(FontWeight::SEMIBOLD))
                    .text_size(px(11.5))
                    .text_color(look_color)
                    .cursor_pointer()
                    .child(one_line(div().min_w_0().child(name)))
                    .child(div().text_size(px(11.0)).text_color(theme.dim).child("⌄"))
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.open_render_look_menu(point(px(RAIL_WIDTH + 2.0), px(260.0)), cx)
                    }))
                    .into_any_element()
            },
            theme,
        ))
        .into_any_element()
}

fn control_row(title: &'static str, control: AnyElement, theme: &GpuiTheme) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .font(theme.ui_font(FontWeight::BOLD))
                .text_size(px(8.5))
                .text_color(theme.dim)
                .child(title),
        )
        .child(control)
        .into_any_element()
}

fn stock_button(
    id: &'static str,
    name: &str,
    color: gpui::Hsla,
    font: gpui::Font,
    theme: &GpuiTheme,
    cx: &mut Context<NegsApp>,
    open: impl Fn(&mut NegsApp, &mut Context<NegsApp>) + 'static,
) -> AnyElement {
    let border = theme.line;
    div()
        .id(id)
        .w_full()
        .h(px(29.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .justify_between()
        .rounded(px(6.0))
        .bg(theme.card)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .child(
            div()
                .min_w_0()
                .font(font)
                .text_size(px(12.5))
                .text_color(color)
                .child(one_line(div().child(name.to_string()))),
        )
        .child(div().text_size(px(11.0)).text_color(theme.dim).child("⌄"))
        .on_click(cx.listener(move |this, _, _window, cx| open(this, cx)))
        .into_any_element()
}

fn look_title(value: &str) -> &'static str {
    match value {
        "blender_agx_base" => "AgX · Blender Base",
        "referent_agx" => "AgX · Referent Hue",
        _ => "Original Tone",
    }
}

fn hidden_strip(theme: &GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let (italic, size) = theme.serif_spec(12.0, 400.0, true);
    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(9.0))
        .child(
            div()
                .font(italic)
                .text_size(px(size))
                .text_color(theme.dim)
                .child("Photo strip hidden"),
        )
        .child(
            div()
                .id("show-film-strip")
                .px(px(9.0))
                .py(px(5.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(theme.track)
                .font(theme.ui_font(FontWeight::MEDIUM))
                .text_size(px(11.0))
                .text_color(theme.label)
                .cursor_pointer()
                .child("Show Film Strip")
                .on_click(cx.listener(|this, _, _window, cx| this.toggle_filmstrip(cx))),
        )
        .into_any_element()
}

fn photo_rail(
    app: &mut NegsApp,
    theme: &GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> AnyElement {
    let cells = rail_cells(app);
    let scope = app.model.library_scope_of_source();
    let scope_label = scope.map_or_else(
        || "All Photographs".to_string(),
        |scope| scope.replace('/', " / "),
    );
    let open = cells.iter().position(|c| c.open);
    let open_item = open.map(|i| cells[i].want.item.photo.clone());
    if app.rail.open != open_item {
        app.rail.open = open_item;
        app.rail.needs_centre = true;
    }
    let list_h = f32::from(app.rail.bounds.get().size.height);
    if app.rail.needs_centre && list_h > 1.0 {
        if let Some(i) = open {
            app.rail.scroll = (9.0 + i as f32 * STEP + CARD_H / 2.0 - list_h / 2.0).max(0.0);
        }
        app.rail.needs_centre = false;
    }
    let max_scroll = (9.0 + cells.len() as f32 * STEP - list_h).max(0.0);
    app.rail.scroll = app.rail.scroll.clamp(0.0, max_scroll);

    let first = ((app.rail.scroll - 9.0) / STEP).floor().max(0.0) as usize;
    let last = (((app.rail.scroll + list_h) / STEP).ceil() as usize + 1).min(cells.len());
    let wants: Vec<&crate::thumbs::Want> = cells[first..last].iter().map(|c| &c.want).collect();
    app.thumbs.read(&wants, ThumbSize::Medium);
    let inks = Inks::of(theme);
    let scale = window.scale_factor();
    let ui = theme.ui_family.clone();
    let mut frames: Vec<(Cell, FramePaint)> = Vec::with_capacity(last.saturating_sub(first));
    for cell in &cells[first..last] {
        let selected = cell.selected;
        let mut paint = FramePaint::of(cell, &app.thumbs, ThumbSize::Medium);
        paint.selected = false;
        let mut paint = paint.with_sprites(&mut app.sprites, IMAGE_W, IMAGE_H, scale, &inks, true);
        paint.selected = selected;
        frames.push((cell.clone(), paint));
    }
    let scroll = app.rail.scroll;
    let count = cells.len();
    let bounds_cell = app.rail.bounds.clone();
    let list_film = theme.film;
    let list_card = theme.card;
    let film_line = theme.film_line;

    let count_word = div()
        .font(theme.ui_font(FontWeight::SEMIBOLD))
        .text_size(px(10.0))
        .text_color(theme.dim)
        .child(count.to_string());

    let picture = canvas(
        move |bounds, window, _cx| {
            let old = bounds_cell.get();
            if (f32::from(old.size.width) - f32::from(bounds.size.width)).abs() > 0.5
                || (f32::from(old.size.height) - f32::from(bounds.size.height)).abs() > 0.5
                || old.origin != bounds.origin
            {
                bounds_cell.set(bounds);
                window.refresh();
            }
            bounds
        },
        move |bounds: Bounds<Pixels>, _: Bounds<Pixels>, window, cx| {
            window.paint_quad(fill(bounds, list_film));
            // A row scrolled past the top still overlaps the label above;
            // keep every card inside the list.
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for (i, (cell, frame)) in frames.iter().enumerate() {
                    let index = first + i;
                    let y = 9.0 + index as f32 * STEP - scroll;
                    if y + CARD_H < 0.0 || y > f32::from(bounds.size.height) {
                        continue;
                    }
                    let x = f32::from(bounds.origin.x) + PAD;
                    let y = f32::from(bounds.origin.y) + y;
                    let card = Bounds {
                        origin: point(px(x), px(y)),
                        size: size(px(CARD_W), px(CARD_H)),
                    };
                    let border = if cell.open {
                        2.0
                    } else if cell.selected {
                        1.5
                    } else {
                        1.0
                    };
                    let border_color = if cell.open {
                        inks.accent
                    } else if cell.selected {
                        inks.label
                    } else {
                        film_line
                    };
                    window.paint_quad(fill(card, border_color).corner_radii(px(7.0)));
                    let inner = Bounds {
                        origin: point(px(x + border), px(y + border)),
                        size: size(px(CARD_W - 2.0 * border), px(CARD_H - 2.0 * border)),
                    };
                    // The Mac lifts the open frame's card off the film (`Theme.card`).
                    let card_bg = if cell.open { list_card } else { list_film };
                    window
                        .paint_quad(fill(inner, card_bg).corner_radii(px((7.0 - border).max(0.0))));
                    let image = Bounds {
                        origin: point(px(x + 6.0), px(y + 6.0)),
                        size: size(px(IMAGE_W), px(IMAGE_H)),
                    };
                    let rejected = frame.flag == Some(Flag::Reject);
                    let opacity = if rejected {
                        if cell.open || cell.selected {
                            0.5
                        } else {
                            0.22
                        }
                    } else {
                        1.0
                    };
                    paint_picture(
                        window,
                        frame.thumb.as_ref(),
                        image,
                        opacity,
                        inks.film,
                        inks.blank,
                    );
                    paint_marks(window, cx, frame, image, &inks, &ui, false);
                    let name_font = if cell.open {
                        font_for(ui.clone(), FontWeight::SEMIBOLD)
                    } else {
                        font_for(ui.clone(), FontWeight::NORMAL)
                    };
                    let name: SharedString = cell.name.clone().into();
                    let color = if cell.open { inks.paper } else { inks.label };
                    let run = TextRun {
                        len: name.len(),
                        font: name_font,
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line = window
                        .text_system()
                        .shape_line(name.clone(), px(9.5), &[run], None);
                    let text_bounds = Bounds {
                        origin: point(px(x + 6.0), px(y + 6.0 + IMAGE_H + 4.0)),
                        size: size(px(IMAGE_W), px(12.0)),
                    };
                    window.with_content_mask(
                        Some(ContentMask {
                            bounds: text_bounds,
                        }),
                        |window| {
                            let _ = line.paint(
                                text_bounds.origin,
                                px(12.0),
                                gpui::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        },
                    );
                }
            });
        },
    )
    .size_full();

    div()
        .id("photo-rail")
        .flex_1()
        .w_full()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .h(px(HEADER_H))
                .px(px(10.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .bg(theme.panel)
                .border_b_1()
                .border_color(theme.line)
                .child(
                    div()
                        .id("rail-scope")
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .min_w_0()
                        .h(px(23.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(theme.track)
                        .font(theme.mono_font(FontWeight::MEDIUM))
                        .text_size(px(13.5))
                        .text_color(theme.paper)
                        .cursor_pointer()
                        .hover(|s| s.border_color(theme.dim))
                        .child("▦")
                        .child(one_line(div().child(scope_label)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.show_workspace(Workspace::Library, window, cx)
                        })),
                )
                .child(div().flex_1())
                .child(count_word),
        )
        .child(
            div()
                .id("photo-rail-scroll")
                .relative()
                .flex_1()
                .w_full()
                .min_h_0()
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                    let hover = index_at(this, event.position);
                    if this.rail.hover != hover {
                        this.rail.hover = hover;
                        cx.notify();
                    }
                }))
                .on_hover(cx.listener(|this, hovering: &bool, _window, cx| {
                    if !*hovering && (this.rail.hover.is_some() || this.rail.pressed.is_some()) {
                        this.rail.hover = None;
                        this.rail.pressed = None;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        this.close_menu();
                        window.focus(&this.focus_handle.clone(), cx);
                        if this.model.cropping() {
                            return;
                        }
                        this.rail.pressed = index_at(this, event.position);
                        cx.notify();
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                        let pressed = this.rail.pressed.take();
                        cx.notify();
                        let Some(index) =
                            pressed.filter(|&i| index_at(this, event.position) == Some(i))
                        else {
                            return;
                        };
                        let cell = rail_cells(this).get(index).cloned();
                        let Some(cell) = cell else { return };
                        if this.model.shelf.library.is_some() {
                            strip::click(
                                &mut this.model,
                                &cell.want.item,
                                &event.modifiers,
                                !cell.open,
                            );
                        } else if !cell.open {
                            this.model.open(&cell.want.item.photo);
                        }
                        this.after_model_update(cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        if this.model.cropping() || this.model.shelf.library.is_none() {
                            return;
                        }
                        let Some(index) = index_at(this, event.position) else {
                            return;
                        };
                        let Some(cell) = rail_cells(this).get(index).cloned() else {
                            return;
                        };
                        this.open_library_menu(cell.want.item, event.position, cx);
                    }),
                )
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                    let (dx, dy) = match event.delta {
                        ScrollDelta::Pixels(p) => (f32::from(p.x) as f64, f32::from(p.y) as f64),
                        ScrollDelta::Lines(l) => (l.x as f64 * 80.0, l.y as f64 * 80.0),
                    };
                    let delta = if dx.abs() > dy.abs() { -dx } else { -dy };
                    this.rail.scroll = (this.rail.scroll + delta as f32).max(0.0);
                    cx.notify();
                }))
                .child(picture),
        )
        .into_any_element()
}

fn font_for(family: SharedString, weight: FontWeight) -> gpui::Font {
    gpui::Font {
        family,
        features: crate::theme_gpui::tabular_features(),
        fallbacks: None,
        weight,
        style: gpui::FontStyle::Normal,
    }
}

fn rail_cells(app: &NegsApp) -> Vec<Cell> {
    let mut cells = strip::cells(&app.model, &[]);
    if cells.is_empty()
        && let Some(source) = app.model.source.clone()
    {
        let item = negs_library::Item::photo(source);
        cells.push(Cell {
            want: crate::thumbs::Want {
                item: item.clone(),
                key: None,
                loose: None,
            },
            name: item.file_name(),
            summary: negs_library::Summary::default(),
            open: true,
            selected: false,
            pair: false,
        });
    }
    // The rail follows the open file, not the library's remembered pick
    // (`PhotoBrowser.row(model).shown` + `model.sourceItem`).
    if let Some(source) = app.model.source.as_deref() {
        for cell in &mut cells {
            cell.open = negs_app::session::same_path(source, &cell.want.item.photo);
        }
    }
    cells
}

fn index_at(app: &NegsApp, at: Point<Pixels>) -> Option<usize> {
    let b = app.rail.bounds.get();
    let x = f32::from(at.x - b.origin.x);
    let y = f32::from(at.y - b.origin.y) + app.rail.scroll - 9.0;
    if x < PAD || x > PAD + CARD_W || y < 0.0 {
        return None;
    }
    let index = (y / STEP).floor() as usize;
    (y % STEP <= CARD_H).then_some(index)
}
