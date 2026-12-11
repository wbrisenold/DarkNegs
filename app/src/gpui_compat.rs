//! Small shims for GPUI 0.3, kept in one place so the call sites stay as they
//! were and it is clear what the upgrade changed.

use std::sync::Arc;

use gpui::{Bounds, Corners, Pixels, RenderImage, Window};

/// GPUI 0.3 splits `paint_image`'s target bounds from the image's own bounds.
/// The app always drew the image into the target rect, so passing the same
/// rect twice keeps the old behaviour without touching 44 call sites.
pub trait PaintImageFit {
    fn paint_image_fit(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        data: Arc<RenderImage>,
        frame_index: usize,
        grayscale: bool,
    ) -> anyhow::Result<()>;
}

impl PaintImageFit for Window {
    fn paint_image_fit(
        &mut self,
        bounds: Bounds<Pixels>,
        corner_radii: Corners<Pixels>,
        data: Arc<RenderImage>,
        frame_index: usize,
        grayscale: bool,
    ) -> anyhow::Result<()> {
        Window::paint_image(self, bounds, bounds, corner_radii, data, frame_index, grayscale)
    }
}
