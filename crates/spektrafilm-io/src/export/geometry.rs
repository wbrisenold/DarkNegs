//! Export geometry: border, aspect pad, social canvas and resize.
//!
//! The order is fixed, because each step changes what the next measures:
//! border thickness is read from the source, the canvas grows by the border,
//! the aspect pad extends that canvas, and a resize fits the finished canvas.
//! A social canvas replaces the border and pad with a fixed aspect and a
//! margin that is a share of the canvas's short side.

use super::settings::{
    BorderBasis, BorderOptions, ExportSettings, PadOptions, ResizeMode, ResizeOptions, SocialCanvas,
};

/// The largest canvas the exporter will produce on either axis.
pub const MAX_DIMENSION: u32 = 65_535;
/// A ratio this close to the target is already the target.
const PAD_RATIO_EPSILON: f64 = 0.001;
/// A social canvas margin may not exceed this share of the short side, or
/// the photograph would have no room.
const MAX_SOCIAL_MARGIN: f64 = 0.45;

/// Where the photograph sits on the finished canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportGeometry {
    pub canvas_w: u32,
    pub canvas_h: u32,
    pub photo_w: u32,
    pub photo_h: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    /// The margin on the left and right, and on the top and bottom.
    pub border_x: u32,
    pub border_y: u32,
}

impl ExportGeometry {
    pub fn is_identity(&self) -> bool {
        self.canvas_w == self.photo_w && self.canvas_h == self.photo_h
    }
}

/// The photo size for a resize request, measured on the finished canvas.
///
/// `dont_enlarge` compares the requested edge with the canvas's own and
/// returns the canvas untouched when it is not exceeded.
pub fn resize_target(current_w: u32, current_h: u32, resize: &ResizeOptions) -> (u32, u32) {
    if current_w == 0 || current_h == 0 {
        return (current_w, current_h);
    }
    let value = resize.value.max(1);

    if resize.dont_enlarge {
        let exceeds = match resize.mode {
            ResizeMode::LongEdge => current_w.max(current_h) > value,
            ResizeMode::ShortEdge => current_w.min(current_h) > value,
            ResizeMode::Width => current_w > value,
            ResizeMode::Height => current_h > value,
        };
        if !exceeds {
            return (current_w, current_h);
        }
    }

    let fixes_width = match resize.mode {
        ResizeMode::LongEdge => current_w >= current_h,
        ResizeMode::ShortEdge => current_w <= current_h,
        ResizeMode::Width => true,
        ResizeMode::Height => false,
    };

    if fixes_width {
        let height = (f64::from(value) * f64::from(current_h) / f64::from(current_w)).round();
        (value, (height as u32).max(1))
    } else {
        let width = (f64::from(value) * f64::from(current_w) / f64::from(current_h)).round();
        ((width as u32).max(1), value)
    }
}

/// The border's thickness on each axis, from the source's own dimensions.
///
/// Returns `None` when the border is off, the percentages are unusable, or
/// the bordered canvas would exceed [`MAX_DIMENSION`].
pub fn border_thickness(
    source_w: u32,
    source_h: u32,
    border: &BorderOptions,
) -> Option<(u32, u32)> {
    let horizontal = f64::from(border.horizontal_percent);
    let vertical = f64::from(border.vertical_percent);
    if !horizontal.is_finite() || !vertical.is_finite() {
        return None;
    }
    if !(0.0..=100.0).contains(&horizontal) || !(0.0..=100.0).contains(&vertical) {
        return None;
    }
    let (basis_x, basis_y) = match border.basis {
        BorderBasis::LongEdge => {
            let edge = f64::from(source_w.max(source_h));
            (edge, edge)
        }
        BorderBasis::ShortEdge => {
            let edge = f64::from(source_w.min(source_h));
            (edge, edge)
        }
        BorderBasis::EachEdge => (f64::from(source_w), f64::from(source_h)),
    };
    let border_x = (basis_x * horizontal / 100.0).round() as u32;
    let border_y = (basis_y * vertical / 100.0).round() as u32;
    if border_x == 0 && border_y == 0 {
        return None;
    }
    let width = source_w.saturating_add(border_x.saturating_mul(2));
    let height = source_h.saturating_add(border_y.saturating_mul(2));
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return None;
    }
    Some((border_x, border_y))
}

/// The canvas an aspect pad asks for, or `None` when it already has that
/// aspect (within [`PAD_RATIO_EPSILON`]).
pub fn pad_target(current_w: u32, current_h: u32, pad: &PadOptions) -> Option<(u32, u32)> {
    let ratio_w = f64::from(pad.ratio_width);
    let ratio_h = f64::from(pad.ratio_height);
    if !ratio_w.is_finite() || !ratio_h.is_finite() || ratio_w <= 0.0 || ratio_h <= 0.0 {
        return None;
    }
    if current_w == 0 || current_h == 0 {
        return None;
    }
    let target = ratio_w / ratio_h;
    let current = f64::from(current_w) / f64::from(current_h);
    if (current - target).abs() < PAD_RATIO_EPSILON {
        return None;
    }
    let (width, height) = if current > target {
        (current_w, (f64::from(current_w) / target).round() as u32)
    } else {
        ((f64::from(current_h) * target).round() as u32, current_h)
    };
    // A pad only ever extends the canvas.
    let width = width.max(current_w);
    let height = height.max(current_h);
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || (width == current_w && height == current_h)
    {
        return None;
    }
    Some((width, height))
}

/// The natural size of a posting canvas around a source, before any resize.
///
/// The canvas grows around the photograph: it is the smallest canvas of the
/// target aspect that holds the whole picture inside the margin.
pub fn social_canvas_size(source_w: u32, source_h: u32, canvas: SocialCanvas) -> (u32, u32) {
    let (aspect_w, aspect_h) = canvas.aspect();
    let margin = canvas.margin().clamp(0.0, MAX_SOCIAL_MARGIN);
    let room = 1.0 - 2.0 * margin;
    // The canvas's short side that just holds the picture on both axes.
    let short = (f64::from(source_w).max(f64::from(source_h) * aspect_w / aspect_h) / room).ceil();
    let (width, height) = if aspect_w <= aspect_h {
        (short, (short * aspect_h / aspect_w).ceil())
    } else {
        ((short * aspect_w / aspect_h).ceil(), short)
    };
    (
        (width as u32).clamp(1, MAX_DIMENSION),
        (height as u32).clamp(1, MAX_DIMENSION),
    )
}

/// The margin and the fitted photograph on a canvas of `canvas_w` ×
/// `canvas_h`, for a source of `source_w` × `source_h`.
fn social_geometry(
    canvas_w: u32,
    canvas_h: u32,
    source_w: u32,
    source_h: u32,
    canvas: SocialCanvas,
) -> ExportGeometry {
    let short_side = f64::from(canvas_w.min(canvas_h));
    let margin = (short_side * canvas.margin().clamp(0.0, MAX_SOCIAL_MARGIN))
        .round()
        .max(0.0) as u32;
    let inner_w = canvas_w.saturating_sub(margin.saturating_mul(2)).max(1);
    let inner_h = canvas_h.saturating_sub(margin.saturating_mul(2)).max(1);
    let scale =
        (f64::from(inner_w) / f64::from(source_w)).min(f64::from(inner_h) / f64::from(source_h));
    let photo_w = ((f64::from(source_w) * scale).round() as u32).clamp(1, inner_w);
    let photo_h = ((f64::from(source_h) * scale).round() as u32).clamp(1, inner_h);
    ExportGeometry {
        canvas_w,
        canvas_h,
        photo_w,
        photo_h,
        offset_x: (canvas_w - photo_w) / 2,
        offset_y: (canvas_h - photo_h) / 2,
        border_x: margin,
        border_y: margin,
    }
}

/// The geometry of an export, or `None` when it needs none.
pub fn compute_export_geometry(
    source_w: u32,
    source_h: u32,
    settings: &ExportSettings,
) -> Option<ExportGeometry> {
    if source_w == 0 || source_h == 0 {
        return None;
    }

    if let Some(canvas) = settings.social_canvas {
        let (mut canvas_w, mut canvas_h) = social_canvas_size(source_w, source_h, canvas);
        if let Some(resize) = &settings.resize {
            (canvas_w, canvas_h) = resize_target(canvas_w, canvas_h, resize);
        }
        let geometry = social_geometry(canvas_w, canvas_h, source_w, source_h, canvas);
        return (!geometry.is_identity() && geometry.border_x > 0).then_some(geometry);
    }

    let border = settings
        .border
        .as_ref()
        .and_then(|border| border_thickness(source_w, source_h, border))
        .unwrap_or((0, 0));
    let (bordered_w, bordered_h) = (
        source_w.saturating_add(border.0.saturating_mul(2)),
        source_h.saturating_add(border.1.saturating_mul(2)),
    );
    let pad = settings
        .pad
        .as_ref()
        .and_then(|pad| pad_target(bordered_w, bordered_h, pad));

    let (canvas_w, canvas_h) = pad.unwrap_or((bordered_w, bordered_h));
    let (final_w, final_h) = settings
        .resize
        .as_ref()
        .map_or((canvas_w, canvas_h), |resize| {
            resize_target(canvas_w, canvas_h, resize)
        });
    let (final_w, final_h) = (final_w.max(1), final_h.max(1));

    let photo_w = ((f64::from(source_w) * f64::from(final_w) / f64::from(canvas_w)).round() as u32)
        .clamp(1, final_w);
    let photo_h = ((f64::from(source_h) * f64::from(final_h) / f64::from(canvas_h)).round() as u32)
        .clamp(1, final_h);
    let border_x = ((f64::from(border.0) * f64::from(final_w) / f64::from(canvas_w)).round()
        as u32)
        .min(final_w.saturating_sub(photo_w) / 2);
    let border_y = ((f64::from(border.1) * f64::from(final_h) / f64::from(canvas_h)).round()
        as u32)
        .min(final_h.saturating_sub(photo_h) / 2);

    if final_w == source_w && final_h == source_h && border_x == 0 && border_y == 0 {
        return None;
    }

    Some(ExportGeometry {
        canvas_w: final_w,
        canvas_h: final_h,
        photo_w,
        photo_h,
        offset_x: (final_w - photo_w) / 2,
        offset_y: (final_h - photo_h) / 2,
        border_x,
        border_y,
    })
}

/// The finished file's size, whether or not it needs a canvas.
pub fn compute_export_output_size(
    source_w: u32,
    source_h: u32,
    settings: &ExportSettings,
) -> (u32, u32) {
    match compute_export_geometry(source_w, source_h, settings) {
        Some(geometry) => (geometry.canvas_w, geometry.canvas_h),
        None => settings
            .resize
            .as_ref()
            .map_or((source_w, source_h), |resize| {
                resize_target(source_w, source_h, resize)
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::settings::SocialCanvas;

    fn bordered(horizontal: f32, vertical: f32) -> BorderOptions {
        BorderOptions {
            horizontal_percent: horizontal,
            vertical_percent: vertical,
            ..BorderOptions::default()
        }
    }

    #[test]
    fn border_is_measured_on_the_source_before_resize() {
        let settings = ExportSettings {
            border: Some(bordered(2.0, 2.0)),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(3000, 2000, &settings).unwrap();
        assert_eq!((geometry.border_x, geometry.border_y), (60, 60));
        assert_eq!((geometry.canvas_w, geometry.canvas_h), (3120, 2120));
        assert_eq!((geometry.photo_w, geometry.photo_h), (3000, 2000));
        assert_eq!((geometry.offset_x, geometry.offset_y), (60, 60));
    }

    #[test]
    fn each_edge_basis_measures_each_side_separately() {
        let settings = ExportSettings {
            border: Some(BorderOptions {
                basis: BorderBasis::EachEdge,
                ..bordered(10.0, 10.0)
            }),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(3000, 2000, &settings).unwrap();
        assert_eq!((geometry.border_x, geometry.border_y), (300, 200));
    }

    #[test]
    fn pad_extends_the_shorter_axis_after_the_border() {
        let settings = ExportSettings {
            border: Some(bordered(2.0, 2.0)),
            pad: Some(PadOptions {
                ratio_width: 1.0,
                ratio_height: 1.0,
                color: "#ffffff".into(),
            }),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(3000, 2000, &settings).unwrap();
        assert_eq!((geometry.canvas_w, geometry.canvas_h), (3120, 3120));
        assert_eq!((geometry.photo_w, geometry.photo_h), (3000, 2000));
        assert_eq!(geometry.offset_y, 560);
    }

    #[test]
    fn pad_does_nothing_within_the_ratio_epsilon() {
        let settings = ExportSettings {
            pad: Some(PadOptions {
                ratio_width: 3.0,
                ratio_height: 2.0,
                color: "#ffffff".into(),
            }),
            ..ExportSettings::default()
        };
        assert_eq!(compute_export_geometry(3000, 2000, &settings), None);
    }

    #[test]
    fn resize_fits_the_bordered_canvas() {
        let settings = ExportSettings {
            border: Some(bordered(2.0, 2.0)),
            resize: Some(ResizeOptions {
                mode: ResizeMode::LongEdge,
                value: 2048,
                dont_enlarge: true,
            }),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(3000, 2000, &settings).unwrap();
        assert_eq!((geometry.canvas_w, geometry.canvas_h), (2048, 1392));
        assert_eq!((geometry.border_x, geometry.border_y), (39, 39));
    }

    #[test]
    fn dont_enlarge_leaves_a_smaller_image_alone() {
        let settings = ExportSettings {
            resize: Some(ResizeOptions {
                mode: ResizeMode::LongEdge,
                value: 4096,
                dont_enlarge: true,
            }),
            border: Some(bordered(2.0, 2.0)),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(1000, 800, &settings).unwrap();
        assert_eq!((geometry.canvas_w, geometry.canvas_h), (1040, 840));
        assert_eq!((geometry.photo_w, geometry.photo_h), (1000, 800));
    }

    #[test]
    fn dont_enlarge_off_enlarges() {
        let settings = ExportSettings {
            resize: Some(ResizeOptions {
                mode: ResizeMode::LongEdge,
                value: 4096,
                dont_enlarge: false,
            }),
            ..ExportSettings::default()
        };
        assert_eq!(
            compute_export_output_size(1000, 800, &settings),
            (4096, 3277)
        );
    }

    #[test]
    fn a_square_picture_on_a_story_canvas_stands_between_white_bands() {
        let settings = ExportSettings {
            social_canvas: Some(SocialCanvas::Story),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(1000, 1000, &settings).unwrap();
        assert_eq!((geometry.canvas_w, geometry.canvas_h), (1112, 1977));
        assert_eq!((geometry.photo_w, geometry.photo_h), (1000, 1000));
        assert_eq!(geometry.border_x, 56);
        assert_eq!(geometry.offset_y, 488);
    }

    #[test]
    fn a_social_canvas_keeps_its_aspect_when_resized() {
        let settings = ExportSettings {
            social_canvas: Some(SocialCanvas::Portrait),
            resize: Some(ResizeOptions {
                mode: ResizeMode::LongEdge,
                value: 1350,
                dont_enlarge: false,
            }),
            ..ExportSettings::default()
        };
        let (width, height) = compute_export_output_size(3000, 2000, &settings);
        assert_eq!((width, height), (1080, 1350));
        let geometry = compute_export_geometry(3000, 2000, &settings).unwrap();
        assert_eq!(geometry.border_x, 54);
        assert!(geometry.photo_w <= 1080 - 2 * 54);
        assert!(geometry.photo_h <= 1350 - 2 * 54);
    }

    #[test]
    fn a_social_canvas_never_crops_the_photograph() {
        let settings = ExportSettings {
            social_canvas: Some(SocialCanvas::Square),
            ..ExportSettings::default()
        };
        let geometry = compute_export_geometry(4000, 3000, &settings).unwrap();
        let photo_aspect = f64::from(geometry.photo_w) / f64::from(geometry.photo_h);
        let source_aspect = 4000.0 / 3000.0;
        assert!(
            (photo_aspect - source_aspect).abs() < 0.002,
            "{photo_aspect}"
        );
    }

    #[test]
    fn a_border_over_the_canvas_limit_is_dropped() {
        let settings = ExportSettings {
            border: Some(bordered(100.0, 100.0)),
            ..ExportSettings::default()
        };
        assert_eq!(compute_export_geometry(40_000, 40_000, &settings), None);
    }

    #[test]
    fn an_unusable_percentage_drops_the_border() {
        let settings = ExportSettings {
            border: Some(bordered(f32::NAN, 2.0)),
            ..ExportSettings::default()
        };
        assert_eq!(compute_export_geometry(3000, 2000, &settings), None);
    }

    #[test]
    fn width_and_height_resize_modes_fix_that_axis() {
        let wide = ResizeOptions {
            mode: ResizeMode::Width,
            value: 1200,
            dont_enlarge: false,
        };
        assert_eq!(resize_target(3000, 2000, &wide), (1200, 800));
        let tall = ResizeOptions {
            mode: ResizeMode::Height,
            value: 800,
            dont_enlarge: false,
        };
        assert_eq!(resize_target(3000, 2000, &tall), (1200, 800));
        let short = ResizeOptions {
            mode: ResizeMode::ShortEdge,
            value: 1000,
            dont_enlarge: false,
        };
        assert_eq!(resize_target(3000, 2000, &short), (1500, 1000));
    }
}
