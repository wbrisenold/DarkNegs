//! Exact export preview pixels, cached by every input that can change them.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;

use gpui::RenderImage;
use negs_app::border::{BorderSettings, BorderStyle};
use negs_app::picture::Picture;
use negs_app::social::{self, SlideFormat};
use negs_app::state::EditState;

const MAX_ENTRIES: usize = 4;
const PREVIEW_MAX_PIXELS: usize = 520 * 360;

#[derive(Clone)]
pub(super) struct CachedPreview {
    pub(super) image: Arc<RenderImage>,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct BorderKey {
    enabled: bool,
    style: u8,
    export: bool,
    instagram: bool,
    width: u64,
    film_width: u64,
    line: u64,
    color: [u8; 3],
    line_color: [u8; 3],
}

fn border_key(border: &BorderSettings) -> BorderKey {
    let BorderSettings {
        enabled,
        style,
        export,
        instagram,
        width,
        film_width,
        line,
        color,
        line_color,
    } = *border;
    let style = match style {
        BorderStyle::Solid => 0,
        BorderStyle::Film => 1,
        BorderStyle::Keyline => 2,
        BorderStyle::Film35 => 3,
    };
    BorderKey {
        enabled,
        style,
        export,
        instagram,
        width: width.to_bits(),
        film_width: film_width.to_bits(),
        line: line.to_bits(),
        color: color.0,
        line_color: line_color.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PreviewKey {
    picture_id: u64,
    generation: u64,
    crop_x: u64,
    crop_y: u64,
    crop_width: u64,
    crop_height: u64,
    crop_angle: u64,
    turns: u8,
    flip: bool,
    social_tag: u8,
    social_height: u32,
    shown_width: u32,
    shown_height: u32,
    target_width: u32,
    target_height: u32,
    border: BorderKey,
}

fn bits(value: f64) -> u64 {
    value.to_bits()
}

fn social_key(format: SlideFormat) -> (u8, u32) {
    match format {
        SlideFormat::Cover => (0, 0),
        SlideFormat::Post => (1, 0),
        SlideFormat::Square => (2, 0),
        SlideFormat::Portrait => (3, 0),
        SlideFormat::Story => (4, 0),
        SlideFormat::Tiktok => (5, 0),
        SlideFormat::Pin => (6, 0),
        SlideFormat::Landscape => (7, 0),
        SlideFormat::Link => (8, 0),
        SlideFormat::Custom { .. } => (9, format.pixels().1),
    }
}

fn preview_display_size(width: u32, height: u32, max_height: f32) -> (u32, u32) {
    let scale = (max_height / height.max(1) as f32)
        .min(410.0 / width.max(1) as f32)
        .max(0.01);
    (
        ((width as f32 * scale).max(1.0).round() as u32).max(1),
        ((height as f32 * scale).max(1.0).round() as u32).max(1),
    )
}

fn social_target_size(format: SlideFormat, max_height: f32) -> (u32, u32) {
    let (format_w, format_h) = format.pixels();
    let scale = (max_height / format_h as f32)
        .min(540.0 / format_w as f32)
        .max(0.01);
    (
        ((format_w as f32 * scale).round() as u32).max(1),
        ((format_h as f32 * scale).round() as u32).max(1),
    )
}

impl PreviewKey {
    fn new(
        picture: &Picture,
        generation: u64,
        state: &EditState,
        max_height: f32,
        social: Option<SlideFormat>,
    ) -> Option<Self> {
        let (shown_width, shown_height) =
            picture.shown_dimensions(&state.crop, state.orientation(), PREVIEW_MAX_PIXELS)?;
        let orientation = state.orientation();
        let (social_tag, social_height) = social.map_or((u8::MAX, 0), social_key);
        let (target_width, target_height) = match social {
            Some(format) => social_target_size(format, max_height),
            None => preview_display_size(shown_width as u32, shown_height as u32, max_height),
        };
        Some(Self {
            picture_id: picture.id,
            generation,
            crop_x: bits(state.crop.rect.x),
            crop_y: bits(state.crop.rect.y),
            crop_width: bits(state.crop.rect.width),
            crop_height: bits(state.crop.rect.height),
            crop_angle: bits(state.crop.angle),
            turns: orientation.turns.rem_euclid(4) as u8,
            flip: orientation.flip,
            social_tag,
            social_height,
            shown_width: shown_width as u32,
            shown_height: shown_height as u32,
            target_width,
            target_height,
            border: border_key(&state.border),
        })
    }
}

fn rgba_to_bgra(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    bgra
}

fn render_preview(
    picture: &Picture,
    state: &EditState,
    max_height: f32,
    social: Option<SlideFormat>,
) -> Option<CachedPreview> {
    let (rgba, width, height) =
        picture.shown_pixels(&state.crop, state.orientation(), PREVIEW_MAX_PIXELS)?;
    let (bgra, width, height) = if let Some(format) = social {
        let source = image::RgbaImage::from_raw(width as u32, height as u32, rgba)?;
        let (target_w, target_h) = social_target_size(format, max_height);
        let composed = social::compose_photo_sized(&source, format, target_w, target_h);
        (rgba_to_bgra(composed.as_raw()), target_w, target_h)
    } else {
        (rgba_to_bgra(&rgba), width as u32, height as u32)
    };
    let image = crate::color_display::bgra_to_render_image(bgra, width, height);
    Some(CachedPreview {
        image,
        width,
        height,
    })
}

struct CacheEntry {
    key: PreviewKey,
    preview: CachedPreview,
}

/// Bounded LRU of exact export preview images for the shared export stage.
#[derive(Default)]
pub struct ExportPreviewCache {
    entries: RefCell<VecDeque<CacheEntry>>,
}

impl ExportPreviewCache {
    pub(super) fn preview(
        &self,
        picture: &Picture,
        generation: u64,
        state: &EditState,
        max_height: f32,
        social: Option<SlideFormat>,
    ) -> Option<CachedPreview> {
        let key = PreviewKey::new(picture, generation, state, max_height, social)?;
        if let Some(hit) = self.hit(key) {
            return Some(hit);
        }
        let rendered = render_preview(picture, state, max_height, social)?;
        self.insert(key, rendered.clone());
        Some(rendered)
    }

    fn hit(&self, key: PreviewKey) -> Option<CachedPreview> {
        let mut entries = self.entries.borrow_mut();
        let position = entries.iter().position(|entry| entry.key == key)?;
        let entry = entries.remove(position)?;
        let preview = entry.preview.clone();
        entries.push_front(entry);
        Some(preview)
    }

    fn insert(&self, key: PreviewKey, preview: CachedPreview) {
        let mut entries = self.entries.borrow_mut();
        if let Some(position) = entries.iter().position(|entry| entry.key == key)
            && let Some(old) = entries.remove(position)
        {
            crate::thumbs::release(old.preview.image);
        }
        while entries.len() >= MAX_ENTRIES {
            if let Some(old) = entries.pop_back() {
                crate::thumbs::release(old.preview.image);
            }
        }
        entries.push_front(CacheEntry { key, preview });
    }

    /// Clears every entry and queues its image for the app's drop path.
    pub fn clear(&self) {
        let mut entries = self.entries.borrow_mut();
        while let Some(entry) = entries.pop_front() {
            crate::thumbs::release(entry.preview.image);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use negs_app::border::BorderColor;
    use negs_app::crop::{CropSettings, Orientation, Rect};
    use negs_app::json;
    use serde_json::json;

    fn picture(seed: u8) -> Picture {
        let (width, height) = (12u32, 8u32);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&[
                    (x * 17 + seed) as u8,
                    (y * 29 + seed * 3) as u8,
                    ((x + y) * 13 + seed * 7) as u8,
                    255,
                ]);
            }
        }
        Picture::new(rgba, width, height)
    }

    fn exact_preview(
        picture: &Picture,
        state: &EditState,
        max_height: f32,
        social: Option<SlideFormat>,
    ) -> (Vec<u8>, u32, u32) {
        let (rgba, width, height) = picture
            .shown_pixels(&state.crop, state.orientation(), PREVIEW_MAX_PIXELS)
            .unwrap();
        if let Some(format) = social {
            let source = image::RgbaImage::from_raw(width as u32, height as u32, rgba).unwrap();
            let (format_w, format_h) = format.pixels();
            let scale = (max_height / format_h as f32)
                .min(540.0 / format_w as f32)
                .max(0.01);
            let target_w = ((format_w as f32 * scale).round() as u32).max(1);
            let target_h = ((format_h as f32 * scale).round() as u32).max(1);
            let composed = social::compose_photo_sized(&source, format, target_w, target_h);
            let mut bgra = Vec::with_capacity(composed.as_raw().len());
            for pixel in composed.as_raw().chunks_exact(4) {
                bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
            (bgra, target_w, target_h)
        } else {
            let mut bgra = Vec::with_capacity(rgba.len());
            for pixel in rgba.chunks_exact(4) {
                bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
            (bgra, width as u32, height as u32)
        }
    }

    #[test]
    fn unchanged_preview_reuses_handle_and_matches_exact_pixels() {
        let cache = ExportPreviewCache::default();
        let picture = picture(1);
        let state = EditState::default();
        for social in [None, Some(SlideFormat::Post)] {
            let first = cache.preview(&picture, 4, &state, 520.0, social).unwrap();
            let second = cache.preview(&picture, 4, &state, 520.0, social).unwrap();
            assert!(
                Arc::ptr_eq(&first.image, &second.image),
                "same handle without recomposition"
            );
            assert_eq!((first.width, first.height), (second.width, second.height));
            let (exact, width, height) = exact_preview(&picture, &state, 520.0, social);
            assert_eq!(first.image.as_bytes(0).unwrap(), exact.as_slice());
            assert_eq!((first.width, first.height), (width, height));
        }
    }

    #[test]
    fn stage_and_card_sizes_coexist() {
        let cache = ExportPreviewCache::default();
        let picture = picture(2);
        let state = EditState::default();
        let stage = cache.preview(&picture, 1, &state, 520.0, None).unwrap();
        let card = cache.preview(&picture, 1, &state, 240.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&stage.image, &card.image),
            "different target sizes"
        );
        let stage_again = cache.preview(&picture, 1, &state, 520.0, None).unwrap();
        let card_again = cache.preview(&picture, 1, &state, 240.0, None).unwrap();
        assert!(
            Arc::ptr_eq(&stage.image, &stage_again.image),
            "stage survives card"
        );
        assert!(
            Arc::ptr_eq(&card.image, &card_again.image),
            "card survives stage"
        );
    }

    #[test]
    fn every_pixel_input_invalidates_even_with_same_revision() {
        let cache = ExportPreviewCache::default();
        let picture = picture(3);
        let state = EditState::default();
        let base = cache.preview(&picture, 7, &state, 520.0, None).unwrap();
        let card_height = cache.preview(&picture, 7, &state, 240.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&base.image, &card_height.image),
            "target height"
        );

        let fresh_generation = cache.preview(&picture, 8, &state, 520.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&base.image, &fresh_generation.image),
            "generation"
        );

        let other_picture = picture(3);
        let fresh_picture = cache
            .preview(&other_picture, 7, &state, 520.0, None)
            .unwrap();
        assert!(
            !Arc::ptr_eq(&base.image, &fresh_picture.image),
            "picture identity"
        );

        let mut changed = state.clone();
        changed.crop.rect = Rect::new(0.1, 0.1, 0.7, 0.7);
        let crop_rect = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&base.image, &crop_rect.image),
            "crop rectangle"
        );

        let mut changed = state.clone();
        changed.crop = CropSettings {
            angle: 4.0,
            ..state.crop
        };
        let crop_angle = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(!Arc::ptr_eq(&base.image, &crop_angle.image), "crop angle");

        let mut changed = state.clone();
        json::set(&mut changed.params, "io.rotate_cw", json!(1));
        assert_eq!(changed.orientation(), Orientation::new(1, false));
        let turns = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(!Arc::ptr_eq(&base.image, &turns.image), "orientation turns");

        let mut changed = state.clone();
        json::set(&mut changed.params, "io.flip", json!(true));
        assert_eq!(changed.orientation(), Orientation::new(0, true));
        let flip = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(!Arc::ptr_eq(&base.image, &flip.image), "orientation flip");

        let social_base = cache
            .preview(&picture, 7, &state, 520.0, Some(SlideFormat::Post))
            .unwrap();
        let social_format = cache
            .preview(&picture, 7, &state, 520.0, Some(SlideFormat::Square))
            .unwrap();
        assert!(
            !Arc::ptr_eq(&social_base.image, &social_format.image),
            "social format"
        );
        let social_custom = cache
            .preview(
                &picture,
                7,
                &state,
                520.0,
                Some(SlideFormat::Custom { height: 900 }),
            )
            .unwrap();
        let social_custom_changed = cache
            .preview(
                &picture,
                7,
                &state,
                520.0,
                Some(SlideFormat::Custom { height: 1400 }),
            )
            .unwrap();
        assert!(
            !Arc::ptr_eq(&social_custom.image, &social_custom_changed.image),
            "social target dimensions"
        );

        let mut changed = state.clone();
        changed.border.enabled = true;
        let border_enabled = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&base.image, &border_enabled.image),
            "border state"
        );
        changed.border.width = 0.08;
        let border_width = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&border_enabled.image, &border_width.image),
            "border width"
        );
        let mut previous = border_width;
        let border_mutations: [(&str, fn(&mut BorderSettings)); 7] = [
            ("border style", |b| b.style = BorderStyle::Film),
            ("border export", |b| b.export = false),
            ("border instagram", |b| b.instagram = true),
            ("border film width", |b| b.film_width = 0.05),
            ("border line", |b| b.line = 0.02),
            ("border color", |b| b.color = BorderColor([1, 2, 3])),
            ("border line color", |b| {
                b.line_color = BorderColor([4, 5, 6])
            }),
        ];
        for (name, mutate) in border_mutations {
            mutate(&mut changed.border);
            let next = cache.preview(&picture, 7, &changed, 520.0, None).unwrap();
            assert!(!Arc::ptr_eq(&previous.image, &next.image), "{name}");
            previous = next;
        }
    }

    #[test]
    fn unavailable_crop_stays_unavailable() {
        let cache = ExportPreviewCache::default();
        let picture = picture(4);
        let mut state = EditState::default();
        state.crop.rect.width = 0.0;
        assert!(cache.preview(&picture, 1, &state, 520.0, None).is_none());
        assert!(cache.entries.borrow().is_empty(), "no placeholder entry");
    }

    #[test]
    fn evicted_and_cleared_images_reach_pending_drops() {
        let cache = ExportPreviewCache::default();
        let picture = picture(5);
        let state = EditState::default();
        let first = cache.preview(&picture, 1, &state, 520.0, None).unwrap();
        let before = crate::thumbs::pending_drops();
        for generation in 2..=7 {
            let _ = cache
                .preview(&picture, generation, &state, 520.0, None)
                .unwrap();
        }
        let after_evictions = crate::thumbs::pending_drops();
        assert!(
            after_evictions >= before + 2,
            "evicted images queued for window.drop_image"
        );
        cache.clear();
        let after_clear = crate::thumbs::pending_drops();
        assert!(
            after_clear >= after_evictions + MAX_ENTRIES,
            "cleared entries queued"
        );
        assert!(cache.entries.borrow().is_empty());
        let rebuilt = cache.preview(&picture, 1, &state, 520.0, None).unwrap();
        assert!(
            !Arc::ptr_eq(&first.image, &rebuilt.image),
            "cleared cache rebuilds"
        );
    }
}
