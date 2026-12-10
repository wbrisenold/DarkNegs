//! RAW white-balance pad (`RawWhiteBalancePad` in `Inspector.swift`):
//! Kelvin left to right, tint bottom to top. Warmth and tint are painted as
//! strips, so no gradient direction has to be guessed.

use gpui::{
    App, BorderStyle, Bounds, Corners, Div, Edges, Hsla, InteractiveElement, ParentElement, Pixels,
    Point, SharedString, Stateful, Styled, Window, canvas, div, hsla, point, px, quad, size,
};

use negs_app::white_balance;

use crate::NegsApp;

/// Turns a window position into the pad's offsets, clamping to its edge.
pub fn position(bounds: Bounds<Pixels>, at: Point<Pixels>) -> (f64, f64) {
    let width = f32::from(bounds.size.width).max(1.0);
    let height = f32::from(bounds.size.height).max(1.0);
    let x = (f32::from(at.x - bounds.origin.x) / width - 0.5) * 200.0;
    let y = (0.5 - f32::from(at.y - bounds.origin.y) / height) * 200.0;
    (f64::from(x.clamp(-100.0, 100.0)), f64::from(y.clamp(-100.0, 100.0)))
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    Hsla {
        h: a.h + (b.h - a.h) * t,
        s: a.s + (b.s - a.s) * t,
        l: a.l + (b.l - a.l) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn cool() -> Hsla {
    hsla(0.6, 0.86, 0.52, 0.78)
}

fn neutral() -> Hsla {
    hsla(0.0, 0.0, 0.45, 1.0)
}

fn warm() -> Hsla {
    hsla(0.08, 0.92, 0.55, 0.85)
}

fn green() -> Hsla {
    hsla(0.33, 0.72, 0.5, 0.62)
}

fn magenta() -> Hsla {
    hsla(0.92, 0.62, 0.62, 0.62)
}

fn clear() -> Hsla {
    hsla(0.33, 0.72, 0.5, 0.0)
}

fn clear_magenta() -> Hsla {
    hsla(0.92, 0.62, 0.62, 0.0)
}

/// The pad, its marker already where the Kelvin and tint put it. Bounds are
/// kept for the press, which the inspector turns into a position.
pub fn render(
    entity: gpui::Entity<NegsApp>,
    bounds: std::rc::Rc<std::cell::RefCell<Option<Bounds<Pixels>>>>,
    kelvin: f64,
    tint: f64,
    enabled: bool,
    ink: Hsla,
) -> Stateful<Div> {
    let (temperature_offset, tint_offset) = white_balance::offsets(kelvin, tint);
    let store = bounds.clone();
    let pad = canvas(
        move |bounds: Bounds<Pixels>, _window, cx: &mut App| {
            let store = store.clone();
            entity.update(cx, |_app, _cx| {
                store.replace(Some(bounds));
            });
            bounds
        },
        move |bounds: Bounds<Pixels>, _prepaint, window: &mut Window, _cx: &mut App| {
            let width = f32::from(bounds.size.width).max(1.0);
            let height = f32::from(bounds.size.height).max(1.0);
            let strips = 64;
            let strip_width = width / strips as f32;
            for index in 0..strips {
                let across = (index as f32 + 0.5) / strips as f32;
                let base = if across < 0.5 {
                    mix(cool(), neutral(), across * 2.0)
                } else {
                    mix(neutral(), warm(), (across - 0.5) * 2.0)
                };
                let rect = Bounds {
                    origin: point(bounds.origin.x + px(index as f32 * strip_width), bounds.origin.y),
                    size: size(px(strip_width + 0.6), px(height)),
                };
                window.paint_quad(gpui::fill(rect, base));
            }
            for index in 0..strips {
                let down = (index as f32 + 0.5) / strips as f32;
                let base = if down < 0.5 {
                    mix(green(), clear(), down * 2.0)
                } else {
                    mix(clear_magenta(), magenta(), (down - 0.5) * 2.0)
                };
                let rect = Bounds {
                    origin: point(bounds.origin.x, bounds.origin.y + px(index as f32 * strip_width)),
                    size: size(px(width), px(strip_width + 0.6)),
                };
                window.paint_quad(gpui::fill(rect, base));
            }
            // Dashed axes through the neutral centre.
            let five = 8.0;
            let mut along = 0.0;
            while along < height {
                window.paint_quad(gpui::fill(
                    Bounds {
                        origin: point(bounds.origin.x + px(width / 2.0), bounds.origin.y + px(along)),
                        size: size(px(1.0), px(4.0)),
                    },
                    ink.opacity(0.55),
                ));
                along += five;
            }
            let mut across = 0.0;
            while across < width {
                window.paint_quad(gpui::fill(
                    Bounds {
                        origin: point(bounds.origin.x + px(across), bounds.origin.y + px(height / 2.0)),
                        size: size(px(4.0), px(1.0)),
                    },
                    ink.opacity(0.55),
                ));
                across += five;
            }
            let x = bounds.origin.x
                + px(width / 2.0 + (temperature_offset / 100.0) as f32 * (width / 2.0 - 8.0));
            let y = bounds.origin.y - px((tint_offset / 100.0) as f32 * (height / 2.0 - 8.0))
                + px(height / 2.0);
            let radius = 6.5;
            window.paint_quad(quad(
                Bounds {
                    origin: point(x - px(radius), y - px(radius)),
                    size: size(px(radius * 2.0), px(radius * 2.0)),
                },
                Corners::all(px(radius)),
                hsla(0.0, 0.0, 1.0, 1.0),
                Edges::all(px(1.5)),
                hsla(0.0, 0.0, 0.0, 0.85),
                BorderStyle::Solid,
            ));
        },
    );
    div()
        .id(SharedString::from("wb-pad"))
        .relative()
        .w_full()
        .h(px(132.0))
        .rounded(px(8.0))
        .overflow_hidden()
        .bg(neutral())
        .opacity(if enabled { 1.0 } else { 0.45 })
        .child(pad.absolute().inset_0())
}
