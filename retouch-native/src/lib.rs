//! Shared protocol surface for the native Retouch sidecar.

/// Every method the Python engine accepts. The binary must recognize all of
/// them, even while most still return a not-implemented error.
pub const METHODS: [&str; 25] = [
    "ping",
    "relight_default",
    "models",
    "accept_licence",
    "open",
    "thumbnail",
    "forget",
    "mask",
    "mask_paint",
    "undo_mask_edit",
    "clear_mask_edits",
    "region_view",
    "region_paint",
    "undo_region_edit",
    "clear_region_edits",
    "render",
    "iris_scale",
    "remove",
    "undo_remove",
    "clear_removals",
    "render_region",
    "presets",
    "save_preset",
    "delete_preset",
    "export",
];
