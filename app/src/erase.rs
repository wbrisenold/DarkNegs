//! Object erase: the selected mask's painted area is filled by the optional
//! RapidRetouch engine's inpainting model, then stored as the mask's repair
//! patch.
//!
//! The engine takes brush strokes, so a painted mask becomes one stroke per
//! disconnected area (`masks::erase_strokes`). The returned preview is cut
//! over the mask's bounds for display, and the strokes are stored with the
//! layer: export reruns them at full size (`erase_export`). Without the engine
//! the tool reports how to install it; Heal and Clone still work.

use gpui::Context;
use serde_json::json;

use crate::NegsApp;
use crate::retouch::{self, RetouchEngine};

/// The erase job's own state, apart from the ONNX selection jobs.
#[derive(Default)]
pub struct EraseState {
    pub running: bool,
    pub status: Option<String>,
}

/// Erase the selected mask's painted area.
pub fn begin(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.erase.running {
        return;
    }
    let Some(layer) = app.model.selected_mask().filter(|layer| layer.has_image()) else {
        return;
    };
    let Some(picture) = app.model.image.clone() else {
        return;
    };
    let Some(rgba) = picture.with_pixels(|pixels| pixels.to_vec()) else {
        let _ = app.ask(
            crate::alert::Alert::error("The preview pixels are not available."),
            cx,
        );
        return;
    };
    let Some(binary) = retouch::engine_binary() else {
        let _ = app.ask(
            crate::alert::Alert::note(
                "Retouch engine not installed",
                Some("Erase uses the optional RapidRetouch engine. Open the Retouch tab and choose Set up Retouch."),
            ),
            cx,
        );
        return;
    };

    let preview = match crate::temp_file::TempFile::create("erase-open", "jpg") {
        Ok(file) => file,
        Err(error) => {
            let _ = app.ask(
                crate::alert::Alert::error(&format!("The preview file could not be made: {error}")),
                cx,
            );
            return;
        }
    };
    if let Err(error) = retouch::write_preview(preview.path(), &rgba, picture.width, picture.height)
    {
        let _ = app.ask(crate::alert::Alert::error(&error), cx);
        return;
    }
    let path = preview.path().to_path_buf();
    let picture_id = picture.id;
    let mask_id = layer.id.clone();
    let mask_png = layer.png.clone();
    let space = app.model.preview_space().to_string();
    let task_space = space.clone();

    app.erase.running = true;
    app.erase.status = Some("Erasing…".into());
    cx.notify();

    let task = cx.background_executor().spawn(async move {
        // Hold the file open until the engine has read it.
        let _preview = preview;
        let mask = negs_app::masks::decode_mask(&mask_png)
            .ok_or_else(|| "This mask has no readable pixels.".to_string())?;
        let (strokes, skipped) = negs_app::masks::erase_strokes(&mask);
        if strokes.is_empty() {
            return Err("Nothing painted. Paint over the object with the brush first.".to_string());
        }
        let mut engine = RetouchEngine::start(&binary).map_err(|error| format!("{error:#}"))?;
        engine.open(&path).map_err(|error| format!("{error:#}"))?;
        let mut response = json!({});
        for (points, radius) in &strokes {
            response = engine
                .remove(points, *radius, json!({}))
                .map_err(|error| format!("{error:#}"))?;
        }
        let bytes = retouch::decode_preview(&response)?;
        let filled = image::load_from_memory(&bytes)
            .map_err(|error| format!("The erase preview could not be read: {error}"))?
            .to_rgb8();
        negs_app::masks::patch_from_preview(&filled, &mask, 0.02, &task_space)
            .map(|(png, bounds, _)| (png, bounds, skipped, strokes))
            .ok_or_else(|| "The erased area is empty.".to_string())
    });

    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.erase.running = false;
            if app.model.image.as_ref().map(|picture| picture.id) != Some(picture_id) {
                app.erase.status = Some("The photograph changed before the erase was ready.".into());
                cx.notify();
                return;
            }
            match result {
                Ok((png, bounds, skipped, strokes)) => {
                    if app.model.set_mask_patch(&mask_id, &png, bounds, &space, Some(&strokes), "Erase Object") {
                        app.erase.status = Some(if skipped > 0 {
                            format!(
                                "Object erased. {skipped} more painted areas were left; paint them in a new mask and erase there."
                            )
                        } else {
                            "Object erased. Export reruns the fill at export size.".into()
                        });
                        app.canvas.cancel_mask_stroke();
                        app.after_model_update(cx);
                    } else {
                        app.erase.status = Some("The erased patch could not be stored in this edit.".into());
                    }
                }
                Err(error) => {
                    app.erase.status = Some(error.clone());
                    let _ = app.ask(crate::alert::Alert::error(&error), cx);
                }
            }
            cx.notify();
        });
    })
    .detach();
}
