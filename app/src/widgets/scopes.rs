//! Scopes widget (`ScopesView`, `L16`): the five scope modes with their
//! switcher, the diagnostic overlay tools, cached BGRA8 `RenderImage` raster
//! conversion (VRAM-safe via `drop_image`), and bottom drag-to-resize handle
//! constrained to `negs_app::session::SCOPE_HEIGHTS`.

use std::sync::Arc;

use gpui::{
    Bounds, Context, Corners, FontWeight, Hsla, IntoElement, MouseButton, MouseDownEvent,
    PathBuilder, Pixels, RenderImage, Window, canvas, div, fill, point, prelude::*, px, size,
};
use negs_app::histogram::Histogram;
use negs_app::overlay::{Overlay, WorkingSpace};
use negs_app::session::SCOPE_HEIGHTS;
use negs_scopes::{Mode, SCOPE_H, SCOPE_W};

use crate::color_display::bgra_to_render_image;
use crate::theme_gpui::{GpuiTheme, hex_alpha, scale};
use crate::widgets::controls::GUTTER;

/// Fixed height of the mode switcher row.
pub const SCOPE_HEADER_HEIGHT: f32 = 16.0;
/// Fixed height of the overlay tools row under it.
pub const SCOPE_TOOLS_HEIGHT: f32 = 16.0;
/// Fixed height of the bottom resize grip hit area.
pub const SCOPE_GRIP_HEIGHT: f32 = 8.0;
/// Vertical gap between the rows, the plot and the grip (`6 px` each).
const SCOPE_GAP: f32 = 6.0;
/// Bottom padding under the scopes panel before the tab bar (`10 px`).
const SCOPE_BOTTOM_PAD: f32 = 10.0;

/// The mode a stored pref names. Settings files from before the five scopes
/// say "Waveform", which is the RGB waveform.
pub fn mode_from_pref(pref: &str) -> Mode {
    match pref {
        "Luma" => Mode::Luma,
        "Parade" => Mode::Parade,
        "Vector" => Mode::Vector,
        "Histogram" => Mode::Histogram,
        _ => Mode::Rgb,
    }
}

/// The pref name of a mode, as the switcher writes it.
pub fn mode_pref(mode: Mode) -> &'static str {
    match mode {
        Mode::Luma => "Luma",
        Mode::Rgb => "RGB",
        Mode::Parade => "Parade",
        Mode::Vector => "Vector",
        Mode::Histogram => "Histogram",
    }
}

/// The right-hand note for a mode: what its axes read.
pub fn mode_note(mode: Mode) -> &'static str {
    match mode {
        Mode::Luma => "Y",
        Mode::Rgb | Mode::Histogram => "RGB",
        Mode::Parade => "R G B",
        Mode::Vector => "Cb Cr",
    }
}

/// Total height of the Scopes section (mode row, tools, plot, grip, gaps and
/// bottom pad), used to anchor the Tab Edits popover cleanly under the tab bar
/// (`L17`).
pub fn scopes_total_height(scope_height: f64) -> f32 {
    SCOPE_HEADER_HEIGHT
        + SCOPE_GAP
        + SCOPE_TOOLS_HEIGHT
        + SCOPE_GAP
        + scope_height as f32
        + SCOPE_GAP
        + SCOPE_GRIP_HEIGHT
        + SCOPE_BOTTOM_PAD
}

/// Active vertical drag of the bottom scope height handle.
#[derive(Clone, Copy, Debug)]
pub struct ScopeHeightDrag {
    pub start_y: f32,
    pub start_height: f64,
}

impl ScopeHeightDrag {
    pub fn height_for_y(&self, y: f32) -> f64 {
        (self.start_height + (y - self.start_y) as f64)
            .round()
            .clamp(SCOPE_HEIGHTS.0, SCOPE_HEIGHTS.1)
    }
}

/// Caches the GPU `RenderImage` for the shown scope raster and queues replaced
/// images for `window.drop_image(...)`.
#[derive(Default)]
pub struct ScopesCache {
    plane_key: Option<(u64, Mode, u64)>,
    plane_image: Option<Arc<RenderImage>>,
    pending_drops: Vec<Arc<RenderImage>>,
}

impl ScopesCache {
    pub fn flush_drops(&mut self, window: &mut Window) {
        for img in self.pending_drops.drain(..) {
            let _ = window.drop_image(img);
        }
    }

    /// Returns a cached BGRA8 `RenderImage` for the mode's raster, rebuilding
    /// only when the pixels change.
    pub fn resolve_plane(
        &mut self,
        planes: Option<&negs_scopes::Planes>,
        mode: Mode,
        picture_id: u64,
    ) -> Option<Arc<RenderImage>> {
        let plane = planes.and_then(|planes| planes.plane(mode))?;
        let key = (picture_id, mode, plane_fingerprint(plane));
        if self.plane_key == Some(key) {
            return self.plane_image.clone();
        }
        let img = plane_to_render_image(plane);
        if let Some(old) = self.plane_image.replace(img.clone()) {
            self.pending_drops.push(old);
        }
        self.plane_key = Some(key);
        Some(img)
    }
}

fn plane_fingerprint(plane: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let step = (plane.len() / 256).max(1);
    for &v in plane.iter().step_by(step) {
        h ^= v as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Converts one straight-alpha RGBA scope raster into a premultiplied BGRA8
/// `RenderImage`: what GPUI composites.
pub fn plane_to_render_image(plane: &[u8]) -> Arc<RenderImage> {
    let mut bgra = Vec::with_capacity(SCOPE_W * SCOPE_H * 4);
    for pixel in plane.chunks_exact(4) {
        let alpha = pixel[3] as u32;
        let premultiply = |value: u8| (value as u32 * alpha / 255) as u8;
        bgra.extend_from_slice(&[
            premultiply(pixel[2]),
            premultiply(pixel[1]),
            premultiply(pixel[0]),
            pixel[3],
        ]);
    }
    bgra_to_render_image(bgra, SCOPE_W as u32, SCOPE_H as u32)
}

fn paint_histogram_channel(
    window: &mut Window,
    bins: &[u32; 256],
    peak: f32,
    bounds: Bounds<Pixels>,
    fill_color: Hsla,
    stroke_color: Hsla,
) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width).max(1.0);
    let h = f32::from(bounds.size.height).max(1.0);
    let bottom = y0 + h;

    let mut fill_path = PathBuilder::fill();
    let mut stroke_path = PathBuilder::stroke(px(1.0));

    fill_path.move_to(point(px(x0), px(bottom)));
    for (i, &count) in bins.iter().enumerate() {
        let fx = i as f32 / 255.0;
        let fy = (count as f32 / peak).min(1.0);
        let pt = point(px(x0 + fx * w), px(bottom - fy * h));
        fill_path.line_to(pt);
        if i == 0 {
            stroke_path.move_to(pt);
        } else {
            stroke_path.line_to(pt);
        }
    }
    fill_path.line_to(point(px(x0 + w), px(bottom)));
    fill_path.close();

    if let Ok(path) = fill_path.build() {
        window.paint_path(path, fill_color);
    }
    if let Ok(path) = stroke_path.build() {
        window.paint_path(path, stroke_color);
    }
}

/// Renders the Scopes rows (mode switcher, overlay tools), borderless `bg`
/// plot well, and bottom height resize grip (`L16`).
#[allow(clippy::too_many_arguments)]
pub fn render_scopes<V: 'static>(
    mode: Mode,
    scope_height: f64,
    dragging_height: bool,
    has_photo: bool,
    histogram: Option<Histogram>,
    plane_img: Option<Arc<RenderImage>>,
    overlay: Overlay,
    working_space: WorkingSpace,
    skin_hue: f64,
    scope_views_open: bool,
    theme: &GpuiTheme,
    cx: &mut Context<V>,
    on_select_mode: impl Fn(&mut V, Mode, &mut Window, &mut Context<V>) + Clone + 'static,
    on_overlay: impl Fn(&mut V, Overlay, &mut Window, &mut Context<V>) + Clone + 'static,
    on_toggle_scope_views: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
    on_working_space: impl Fn(&mut V, WorkingSpace, &mut Window, &mut Context<V>) + Clone + 'static,
    on_skin_hue: impl Fn(&mut V, f64, &mut Window, &mut Context<V>) + Clone + 'static,
    on_grip_down: impl Fn(&mut V, &MouseDownEvent, &mut Window, &mut Context<V>) + 'static,
) -> gpui::AnyElement {
    let grid_line = theme.line;
    let show_empty = !has_photo || (mode == Mode::Histogram && histogram.is_none());

    let plot_element = if mode == Mode::Histogram {
        let hist_canvas = canvas(
            |_bounds, _window, _cx| {},
            move |bounds: Bounds<Pixels>, (), window, _cx| {
                let inset = Bounds {
                    origin: point(bounds.origin.x + px(4.0), bounds.origin.y + px(6.0)),
                    size: size(
                        (bounds.size.width - px(8.0)).max(px(1.0)),
                        (bounds.size.height - px(6.0)).max(px(1.0)),
                    ),
                };
                for frac in [0.25f32, 0.5, 0.75] {
                    let y = inset.origin.y + px((f32::from(inset.size.height) * frac).floor());
                    window.paint_quad(fill(
                        Bounds {
                            origin: point(inset.origin.x, y),
                            size: size(inset.size.width, px(1.0)),
                        },
                        grid_line,
                    ));
                }
                let Some(hist) = &histogram else { return };
                let peak = hist.peak() as f32;
                if peak <= 0.0 {
                    return;
                }
                paint_histogram_channel(
                    window,
                    &hist.red,
                    peak,
                    inset,
                    hex_alpha(0xff6b6b, 0.40),
                    hex_alpha(0xff6b6b, 0.90),
                );
                paint_histogram_channel(
                    window,
                    &hist.green,
                    peak,
                    inset,
                    hex_alpha(0x6bcc78, 0.40),
                    hex_alpha(0x6bcc78, 0.90),
                );
                paint_histogram_channel(
                    window,
                    &hist.blue,
                    peak,
                    inset,
                    hex_alpha(0x4d96ff, 0.40),
                    hex_alpha(0x4d96ff, 0.90),
                );
            },
        )
        .size_full();

        hist_canvas.into_any_element()
    } else {
        let keeps_circle = mode == Mode::Vector;
        let plane_canvas = canvas(
            |_bounds, _window, _cx| {},
            move |bounds: Bounds<Pixels>, (), window, _cx| {
                // The raster's graticule is burnt in; a circle stays a circle.
                let draw = if keeps_circle {
                    let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
                    Bounds {
                        origin: point(
                            bounds.origin.x
                                + px(((f32::from(bounds.size.width) - side) * 0.5).max(0.0)),
                            bounds.origin.y
                                + px(((f32::from(bounds.size.height) - side) * 0.5).max(0.0)),
                        ),
                        size: size(px(side), px(side)),
                    }
                } else {
                    bounds
                };
                if !keeps_circle {
                    for frac in [0.25f32, 0.5, 0.75] {
                        let y = draw.origin.y + px((f32::from(draw.size.height) * frac).floor());
                        window.paint_quad(fill(
                            Bounds {
                                origin: point(draw.origin.x, y),
                                size: size(draw.size.width, px(1.0)),
                            },
                            grid_line,
                        ));
                    }
                }
                if let Some(img) = &plane_img {
                    let _ =
                        window.paint_image(draw, draw, Corners::default(), img.clone(), 0, false);
                }
            },
        )
        .flex_1()
        .h_full();

        let mut row = div().flex().size_full().p(px(6.0)).gap(px(4.0));
        if !keeps_circle {
            row = row.child(
                div()
                    .w(px(22.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .items_end()
                    .font(theme.ui_font(FontWeight::NORMAL))
                    .text_size(px(9.0))
                    .line_height(px(10.0))
                    .text_color(theme.dim)
                    .child("100")
                    .child("75")
                    .child("50")
                    .child("25")
                    .child("0"),
            );
        }
        row.child(plane_canvas).into_any_element()
    };

    let grip_color = if dragging_height {
        theme.dim
    } else {
        theme.track
    };
    let grip_hover = theme.dim;
    let word_font = theme.ui_font(FontWeight::MEDIUM);
    let note_font = theme.ui_font(FontWeight::NORMAL);
    let (empty_font, empty_size) = theme.serif_spec(scale::HINT, 400.0, true);
    let mode_font = theme.ui_font(FontWeight::MEDIUM);

    let mut switcher = div().flex().items_center().gap(px(2.0));
    for option in Mode::ALL {
        let selected = option == mode;
        let on_select = on_select_mode.clone();
        switcher = switcher.child(
            div()
                .id(option.label())
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .rounded(px(3.0))
                .when(selected, |el| el.bg(theme.paper.opacity(0.14)))
                .font(mode_font.clone())
                .text_size(px(10.0))
                .text_color(if selected { theme.paper } else { theme.dim })
                .active(|s| s.opacity(0.62))
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_select(this, option, window, cx);
                }))
                .child(option.label()),
        );
    }

    let mut tools = div().flex().items_center().gap(px(10.0));
    for option in Overlay::ALL {
        let selected = option == overlay;
        tools = tools.child(
            div()
                .id(option.label())
                .cursor_pointer()
                .font(note_font.clone())
                .text_size(px(9.0))
                .text_color(if selected { theme.paper } else { theme.dim })
                .rounded(px(3.0))
                .when(selected, |el| el.bg(theme.paper.opacity(0.14)))
                .px(px(3.0))
                .active(|s| s.opacity(0.62))
                .on_click(cx.listener({
                    let on_overlay = on_overlay.clone();
                    move |this, _, window, cx| on_overlay(this, option, window, cx)
                }))
                .child(option.label()),
        );
    }
    let toggle_views = on_toggle_scope_views.clone();
    let view_button = div()
        .id("u2-scope-views")
        .ml(px(8.0))
        .px(px(5.0))
        .cursor_pointer()
        .text_size(px(9.0))
        .text_color(if overlay.is_u2() {
            theme.paper
        } else {
            theme.dim
        })
        .when(overlay.is_u2(), |el| el.bg(theme.paper.opacity(0.14)))
        .on_click(cx.listener(move |this, _, window, cx| toggle_views(this, window, cx)))
        .child(if overlay.is_u2() {
            overlay.label()
        } else {
            "U2 ▾"
        });

    div()
        .relative()
        .w_full()
        .px(px(GUTTER))
        .pb(px(SCOPE_BOTTOM_PAD))
        .flex()
        .flex_col()
        .gap(px(SCOPE_GAP))
        // Mode switcher: L · RGB · P · V · H, and the mode's axes.
        .child(
            div()
                .h(px(SCOPE_HEADER_HEIGHT))
                .flex()
                .items_center()
                .justify_between()
                .child(switcher)
                .child(
                    div()
                        .pl(px(8.0))
                        .font(word_font)
                        .text_size(px(scale::SCOPE_WORD))
                        .text_color(theme.dim)
                        .child(mode_note(mode)),
                ),
        )
        // Overlay tools: the Mac's five toggles, one at a time.
        .child(
            div()
                .h(px(SCOPE_TOOLS_HEIGHT))
                .flex()
                .items_center()
                .child(tools.flex_1())
                .child(view_button),
        )
        // Borderless plot well in `bg`
        .child(
            div()
                .relative()
                .w_full()
                .h(px(scope_height as f32))
                .rounded(px(3.0))
                .bg(theme.canvas)
                .child(plot_element)
                .when(show_empty, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(empty_font)
                            .text_size(px(empty_size))
                            .text_color(theme.dim)
                            .child("No developed photograph"),
                    )
                }),
        )
        // Bottom resize grip
        .child(
            div()
                .id("scope-resize-grip")
                .w_full()
                .h(px(SCOPE_GRIP_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .cursor_ns_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        on_grip_down(this, event, window, cx);
                    }),
                )
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(3.0))
                        .rounded_full()
                        .bg(grip_color)
                        .hover(move |s| s.bg(grip_hover)),
                ),
        )
        .when(scope_views_open, |root| {
            let mut views = div()
                .id("u2-scope-view-popover")
                .absolute()
                .top(px(-36.0))
                .right(px(4.0))
                .w(px(248.0))
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .bg(theme.panel)
                .border_1()
                .border_color(theme.track)
                .shadow_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.dim)
                        .child("BHS Pro · U2 Scope Views"),
                );
            let choices = [
                (Overlay::U2Luminance, "Luminance"),
                (Overlay::U2Saturation, "Saturation Map"),
                (Overlay::U2Hue, "Hue Only"),
                (Overlay::U2Skin, "Skin Check"),
                (Overlay::U2Clipping, "Clipping"),
                (Overlay::U2Gamut, "Gamut Warning"),
                (Overlay::U2Red, "Red Channel"),
                (Overlay::U2Green, "Green Channel"),
                (Overlay::U2Blue, "Blue Channel"),
                (Overlay::U2WarmCool, "Warm Cool Map"),
            ];
            for pair in choices.chunks(2) {
                let mut row = div().flex().gap(px(4.0));
                for (option, label) in pair.iter().copied() {
                    let select = on_overlay.clone();
                    row = row.child(
                        div()
                            .id(option.key())
                            .flex_1()
                            .px(px(5.0))
                            .py(px(2.0))
                            .cursor_pointer()
                            .text_size(px(10.0))
                            .text_color(if overlay == option {
                                theme.paper
                            } else {
                                theme.label
                            })
                            .when(overlay == option, |el| el.bg(theme.paper.opacity(0.14)))
                            .hover(|el| el.bg(theme.subtle_hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                select(this, option, window, cx)
                            }))
                            .child(label),
                    );
                }
                views = views.child(row);
            }
            let mut spaces = div().flex().items_center().gap(px(4.0));
            for (space, label) in [
                (WorkingSpace::Rec709, "709 γ2.4"),
                (WorkingSpace::DavinciWideGamut, "DaVinci WG"),
                (WorkingSpace::AcesCct, "ACEScct"),
            ] {
                let select = on_working_space.clone();
                spaces = spaces.child(
                    div()
                        .id(space.key())
                        .flex_1()
                        .px(px(4.0))
                        .py(px(2.0))
                        .cursor_pointer()
                        .text_size(px(9.0))
                        .text_color(if space == working_space {
                            theme.paper
                        } else {
                            theme.dim
                        })
                        .when(space == working_space, |el| {
                            el.bg(theme.paper.opacity(0.14))
                        })
                        .on_click(
                            cx.listener(move |this, _, window, cx| select(this, space, window, cx)),
                        )
                        .child(label),
                );
            }
            views = views.child(spaces);
            let change_hue = on_skin_hue.clone();
            let mut hue = div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(10.0));
            hue = hue.child(div().text_color(theme.label).child("Skin hue"));
            for (id, text, delta) in [
                ("u2-skin-hue-down", "−", -0.5),
                ("u2-skin-hue-up", "+", 0.5),
            ] {
                let change = change_hue.clone();
                let button = div()
                    .id(id)
                    .px(px(8.0))
                    .py(px(2.0))
                    .cursor_pointer()
                    .text_color(theme.paper)
                    .hover(|el| el.bg(theme.subtle_hover))
                    .on_click(
                        cx.listener(move |this, _, window, cx| change(this, delta, window, cx)),
                    )
                    .child(text);
                if delta < 0.0 {
                    hue = hue.child(button);
                } else {
                    hue = hue.child(div().flex().items_center().gap(px(4.0)).child(button));
                }
            }
            hue = hue.child(
                div()
                    .text_color(theme.paper)
                    .child(format!("{skin_hue:.1}°")),
            );
            let reset_space = on_working_space.clone();
            let reset_hue = on_skin_hue.clone();
            hue = hue.child(
                div()
                    .id("u2-scope-reset")
                    .px(px(6.0))
                    .py(px(2.0))
                    .cursor_pointer()
                    .text_color(theme.dim)
                    .hover(|el| el.bg(theme.subtle_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        reset_space(this, WorkingSpace::Rec709, window, cx);
                        reset_hue(this, 20.0 - skin_hue, window, cx);
                    }))
                    .child("Reset"),
            );
            views = views.child(hue);
            root.child(views)
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_height_drag_clamps_to_session_bounds() {
        let drag = ScopeHeightDrag {
            start_y: 100.0,
            start_height: SCOPE_HEIGHTS.0,
        };
        assert_eq!(drag.height_for_y(100.0), SCOPE_HEIGHTS.0);
        assert_eq!(drag.height_for_y(20.0), SCOPE_HEIGHTS.0);
        assert_eq!(drag.height_for_y(200.0), SCOPE_HEIGHTS.0 + 100.0);
        assert_eq!(drag.height_for_y(900.0), SCOPE_HEIGHTS.1);
    }

    #[test]
    fn scopes_total_height_tracks_plot_height() {
        assert_eq!(scopes_total_height(88.0), 156.0);
        assert_eq!(scopes_total_height(188.0), 256.0);
    }

    #[test]
    fn stored_modes_round_trip_and_old_waveform_is_rgb() {
        for mode in Mode::ALL {
            assert_eq!(mode_from_pref(mode_pref(mode)), mode);
        }
        assert_eq!(mode_from_pref("Waveform"), Mode::Rgb);
        assert_eq!(mode_from_pref(""), Mode::Rgb);
    }

    #[test]
    fn plane_converts_to_a_premultiplied_render_image() {
        let mut plane = vec![0u8; SCOPE_W * SCOPE_H * 4];
        for pixel in plane.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[200, 100, 50, 128]);
        }
        let img = plane_to_render_image(&plane);
        assert_eq!(img.size(0).width.0, SCOPE_W as i32);
        assert_eq!(img.size(0).height.0, SCOPE_H as i32);
    }
}
