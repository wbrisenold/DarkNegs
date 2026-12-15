//! Carousel slide editor: one list, one preview, one compact control column.

use std::path::Path;

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Pixels, SharedString, StatefulInteractiveElement, Styled, Window, div, point, px, size,
    prelude::FluentBuilder,
};
use image::GenericImageView;
use negs_app::social::{ImageLayer, ProjectStore, Slide, SlideExportFormat, SlideFormat, SlideLayer};

use super::close;
use crate::NegsApp;
use crate::alert::{Alert, Button};
use crate::widgets::controls::render_outlined_button;
use crate::widgets::text_input::{TextInputOutcome, TextInputStyle, render_text_input};

pub(super) fn view(
    app: &mut NegsApp,
    theme: &crate::theme_gpui::GpuiTheme,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
    show_export: bool,
) -> AnyElement {
    if app.social.is_none()
        && let Some(id) = app.social_project_id.clone()
    {
        let _ = app.open_social_project(&id, cx);
    }
    let Some(project) = app.social.as_ref().map(|session| &session.project) else {
        return div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.0))
            .min_h(px(280.0))
            .child(div().text_size(px(14.0)).text_color(theme.label).child("This carousel project is missing or unreadable."))
            .child(render_outlined_button("carousel-editor-back", "Back to projects", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
                this.close_social_project(cx)
            }))
            .into_any_element();
    };
    let unsupported = project.unsupported_notice();
    if !app.social_caption.is_focused(window) {
        app.social_caption.sync_external(project.caption.clone());
    }
    if !app.social_project_name.is_focused(window) {
        app.social_project_name.sync_external(project.name.clone());
    }
    if !app.social_project_folder.is_focused(window) {
        app.social_project_folder.sync_external(project.folder_path.clone());
    }
    let selected = app
        .social_selected_slide_id
        .as_deref()
        .and_then(|id| project.slides.iter().find(|slide| slide.id == id))
        .or_else(|| project.slides.first());
    let selected_id = selected.map(|slide| slide.id.clone());
    let selected_name = selected.map(|slide| slide.name.clone());
    let crop_source = selected.and_then(|slide| match &slide.source {
        negs_app::social::SlideSource::Photo { path, .. } => Some((path.clone(), slide.effective_format(project.format).pixels().1)),
        _ => None,
    });
    let active_format = selected.map(|slide| slide.effective_format(project.format)).unwrap_or(project.format);
    let (width, height) = active_format.pixels();
    let busy = app.social_preview_busy;

    // Left: the ordered slide list.
    let mut rail = div().w(px(150.0)).flex_shrink_0().flex().flex_col().gap(px(4.0));
    for (index, slide) in project.slides.iter().enumerate() {
        let id = slide.id.clone();
        let project_id = project.id.clone();
        let picked = selected_id.as_deref() == Some(slide.id.as_str());
        rail = rail.child(
            div()
                .id(slide.id.clone())
                .w_full()
                .px(px(8.0))
                .py(px(7.0))
                .rounded(px(5.0))
                .border_1()
                .border_color(if picked { theme.accent } else { theme.line })
                .bg(if picked { theme.track } else { theme.panel })
                .flex()
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.subtle_hover))
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.social_project_id = Some(project_id.clone());
                    this.social_selected_slide_id = Some(id.clone());
                    crate::carousel_export::preview(this, &project_id, &id, cx);
                    cx.notify();
                }))
                .child(div().text_size(px(10.5)).text_color(theme.dim).child(format!("{:02}", index + 1)))
                .child(div().flex_1().min_w_0().text_size(px(12.0)).text_color(if picked { theme.paper } else { theme.label }).map(crate::theme_gpui::one_line).child(slide.name.clone())),
        );
    }
    if project.slides.is_empty() {
        rail = rail.child(
            div()
                .rounded(px(5.0))
                .border_1()
                .border_color(theme.line)
                .p(px(10.0))
                .text_size(px(11.5))
                .text_color(theme.dim)
                .child("No slides yet. Add photos or a solid slide."),
        );
    }

    // Centre: the selected slide as the exporter draws it.
    let canvas_width = 420.0;
    let canvas_height = (canvas_width * height as f32 / width.max(1) as f32).min(520.0);
    let preview = selected_id
        .as_deref()
        .and_then(|id| app.social_preview.as_ref().filter(|preview| preview.slide_id == id || busy));
    let canvas = div()
        .id("carousel-slide-canvas")
        .w(px(canvas_width))
        .h(px(canvas_height))
        .bg(theme.panel)
        .border_1()
        .border_color(theme.line)
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center();
    let canvas = if let Some(preview) = preview {
        let image = preview.image.clone();
        let (image_width, image_height) = (preview.width, preview.height);
        canvas.child(
            gpui::canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let area = contain(bounds, image_width, image_height);
                    let _ = window.paint_image(area, area, Default::default(), image.clone(), 0, false);
                },
            )
            .size_full(),
        )
    } else {
        canvas.child(div().text_size(px(12.0)).text_color(theme.dim).child(if busy {
            "Rendering slide…".to_owned()
        } else {
            selected_name.clone().unwrap_or_else(|| "Add a photo or solid slide".into())
        }))
    };
    let stage = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(canvas)
        .when(busy, |d| d.child(div().text_size(px(10.5)).text_color(theme.dim).child("Rendering slide…")));

    // Right: controls in clear groups.
    let project_id = project.id.clone();
    let selected_slide = app.social_selected_slide_id.clone();
    let mut format_buttons = div().flex().flex_wrap().gap(px(4.0));
    for format in SlideFormat::ALL {
        let label = match format {
            SlideFormat::Cover => "Cover",
            SlideFormat::Post => "Post",
            SlideFormat::Square => "Square",
            SlideFormat::Portrait => "Portrait",
            SlideFormat::Story => "Story",
            SlideFormat::Tiktok => "TikTok",
            SlideFormat::Pin => "Pin",
            SlideFormat::Landscape => "Landscape",
            SlideFormat::Link => "Link",
            SlideFormat::Custom { .. } => "Custom",
        };
        let chosen = format == active_format;
        let project_id = project.id.clone();
        let selected_slide = app.social_selected_slide_id.clone();
        format_buttons = format_buttons.child(
            div()
                .id(format!("carousel-format-{}", label.to_ascii_lowercase()))
                .px(px(7.0))
                .py(px(4.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(if chosen { theme.accent } else { theme.line })
                .bg(if chosen { theme.track } else { theme.canvas })
                .cursor_pointer()
                .text_size(px(10.5))
                .text_color(if chosen { theme.paper } else { theme.label })
                .child(label)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    if let Some(session) = this.social.as_mut() {
                        if let Some(slide_id) = &selected_slide {
                            if let Some(slide) = session.project.slides.iter_mut().find(|slide| &slide.id == slide_id) {
                                slide.format = Some(format);
                            }
                        } else {
                            session.project.format = format;
                        }
                    }
                    this.social_changed(cx);
                    if let Some(slide_id) = selected_slide.clone() {
                        crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                    }
                    cx.notify();
                })),
        );
    }
    if let Some((project_id, slide_id, path)) = selected.and_then(|slide| match &slide.source {
        negs_app::social::SlideSource::Photo { path, .. } => Some((project.id.clone(), slide.id.clone(), path.clone())),
        _ => None,
    }) {
        format_buttons = format_buttons.child(render_outlined_button(
            "carousel-use-photo-shape",
            "Use photo shape",
            true,
            None,
            theme,
            cx,
            move |this: &mut NegsApp, _window, cx| {
                let dimensions = if this.model.source.as_deref() == Some(path.as_path()) && this.model.source_size.0 > 0 {
                    this.model.source_size
                } else {
                    image::image_dimensions(&path).unwrap_or((0, 0))
                };
                if dimensions.0 == 0 || dimensions.1 == 0 {
                    this.model.refuse("Open this photograph in Develop to use its source shape.");
                } else if let Some(session) = this.social.as_mut() {
                    if let Some(slide) = session.project.slides.iter_mut().find(|slide| slide.id == slide_id) {
                        slide.format = Some(SlideFormat::custom_for_photo(dimensions.0, dimensions.1));
                    }
                }
                this.social_changed(cx);
                crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                cx.notify();
            },
        ));
    }

    let mut backgrounds = div().flex().flex_wrap().gap(px(4.0));
    if let Some(slide_id) = selected_id.clone() {
        for (name, color) in [("White", "#ffffff"), ("Black", "#000000"), ("Cream", "#f3ead7"), ("Gold", "#e6bf46")] {
            let project_id = project.id.clone();
            let slide_id = slide_id.clone();
            let color = color.to_string();
            backgrounds = backgrounds.child(render_outlined_button(
                format!("carousel-background-{}", name.to_ascii_lowercase()),
                name,
                true,
                None,
                theme,
                cx,
                move |this: &mut NegsApp, _window, cx| {
                    if let Some(session) = this.social.as_mut() {
                        if let Some(slide) = session.project.slides.iter_mut().find(|slide| slide.id == slide_id) {
                            slide.background = color.clone();
                            if let negs_app::social::SlideSource::Solid { color: solid } = &mut slide.source {
                                *solid = color.clone();
                            }
                        }
                    }
                    this.social_changed(cx);
                    crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                    cx.notify();
                },
            ));
        }
    }

    let add_photos = render_outlined_button("carousel-add-photos", "Add selected photos", true, None, theme, cx, move |this: &mut NegsApp, _w, cx| {
        let Some(id) = this.social_project_id.clone() else { return };
        let Some(session) = this.social.as_mut() else { return };
        for item in this.model.export_targets() {
            match Slide::photo_item(&item) {
                Ok(slide) => {
                    this.social_selected_slide_id = Some(slide.id.clone());
                    session.project.slides.push(slide);
                }
                Err(error) => this.model.refuse(&format!("Could not add photo: {error}")),
            }
        }
        this.social_changed(cx);
        if let Some(slide_id) = this.social_selected_slide_id.clone() {
            crate::carousel_export::preview(this, &id, &slide_id, cx);
        }
        cx.notify();
    });
    let add_files = render_outlined_button("carousel-add-photos-file", "Add photos…", true, None, theme, cx, |this: &mut NegsApp, _window, cx| {
        let Some(id) = this.social_project_id.clone() else { return };
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from("Add Photos to Carousel")),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                let _ = this.update(cx, |this, cx| {
                    let Some(session) = this.social.as_mut() else {
                        this.model.refuse("Open a carousel project first.");
                        cx.notify();
                        return;
                    };
                    for path in paths.into_iter().filter(|path| negs_app::model::is_photo(path)) {
                        match Slide::photo(path) {
                            Ok(slide) => {
                                this.social_selected_slide_id = Some(slide.id.clone());
                                session.project.slides.push(slide);
                            }
                            Err(error) => this.model.refuse(&format!("Could not add photo: {error}")),
                        }
                    }
                    this.social_changed(cx);
                    if let Some(slide_id) = this.social_selected_slide_id.clone() {
                        crate::carousel_export::preview(this, &id, &slide_id, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    });
    let add_solid = render_outlined_button("carousel-add-solid", "Add solid slide", true, None, theme, cx, |this: &mut NegsApp, _w, cx| {
        let Some(id) = this.social_project_id.clone() else { return };
        let Some(session) = this.social.as_mut() else { return };
        let slide = Slide::solid(format!("Slide {}", session.project.slides.len() + 1), "#ffffff");
        this.social_selected_slide_id = Some(slide.id.clone());
        session.project.slides.push(slide);
        this.social_changed(cx);
        if let Some(slide_id) = this.social_selected_slide_id.clone() {
            crate::carousel_export::preview(this, &id, &slide_id, cx);
        }
        cx.notify();
    });

    let slide_id = app.social_selected_slide_id.clone().or_else(|| selected_id.clone());
    let move_up = render_outlined_button("carousel-slide-up", "Move up", slide_id.is_some(), None, theme, cx, {
        let slide_id = slide_id.clone();
        move |this: &mut NegsApp, _window, cx| {
            if let Some(slide_id) = slide_id.clone() {
                reorder_slide(&slide_id, -1, this, cx);
                if let (Some(project_id), Some(slide_id)) = (this.social_project_id.clone(), Some(slide_id)) {
                    crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                }
            }
            cx.notify();
        }
    });
    let move_down = render_outlined_button("carousel-slide-down", "Move down", slide_id.is_some(), None, theme, cx, {
        let slide_id = slide_id.clone();
        move |this: &mut NegsApp, _window, cx| {
            if let Some(slide_id) = slide_id.clone() {
                reorder_slide(&slide_id, 1, this, cx);
                if let (Some(project_id), Some(slide_id)) = (this.social_project_id.clone(), Some(slide_id)) {
                    crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                }
            }
            cx.notify();
        }
    });
    let delete_slide = render_outlined_button("carousel-slide-delete", "Delete", slide_id.is_some(), None, theme, cx, {
        let slide_id = slide_id.clone();
        move |this: &mut NegsApp, _window, cx| {
            let Some(slide_id) = slide_id.clone() else { return };
            let answer = this.ask(Alert::new("Delete this slide?", None, vec![Button::destructive("Delete"), Button::cancel("Cancel")]), cx);
            cx.spawn(async move |this, cx| {
                if answer.recv().await.is_ok_and(|answer| answer.button == 0) {
                    let _ = this.update(cx, |this, cx| {
                        let next = if let Some(session) = this.social.as_mut() {
                            session.project.slides.retain(|slide| slide.id != slide_id);
                            session.project.slides.first().map(|slide| slide.id.clone())
                        } else {
                            None
                        };
                        this.social_selected_slide_id = next.clone();
                        this.social_changed(cx);
                        if let (Some(project_id), Some(slide_id)) = (this.social_project_id.clone(), next) {
                            crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                        } else {
                            crate::carousel_export::clear(this);
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    });
    let crop = crop_source.map(|(path, target_height)| render_outlined_button("carousel-crop-photo", "Crop in Develop", true, None, theme, cx, move |this: &mut NegsApp, _window, cx| {
        if this.model.source.as_deref() != Some(path.as_path()) {
            this.model.open(&path);
            this.model.status = "Photo opened. Choose Crop in Export again to set its shared crop.".into();
        } else if !this.model.cropping() {
            this.model.begin_crop();
            if let Some(session) = this.model.crop_session.as_mut() {
                session.custom = negs_app::crop::Size::new(1080.0, f64::from(target_height));
                session.choose(negs_app::crop::CropAspect::Custom);
            }
        }
        close(this, cx);
        this.after_model_update(cx);
    }));
    let image_layer = selected_id.clone().map(|slide_id| {
        let project_id = project.id.clone();
        render_outlined_button("carousel-add-image-layer", "Add image…", true, None, theme, cx, move |_this: &mut NegsApp, _window, cx| {
            prompt_add_image_layer(project_id.clone(), slide_id.clone(), active_format, cx);
        })
    });
    let project_name = render_text_input(
        "carousel-project-name",
        &app.social_project_name,
        TextInputStyle { width: 230.0, height: 28.0, font_size: 12.5, ..Default::default() },
        theme,
        window,
        cx,
        |this, event: &KeyDownEvent, window, cx| project_field_key(this, event, window, cx, true),
        |this, window, cx| this.social_project_name.focus_handle.focus(window, cx),
    );
    let caption = render_text_input(
        "carousel-caption",
        &app.social_caption,
        TextInputStyle { width: 220.0, height: 28.0, font_size: 12.5, ..Default::default() },
        theme,
        window,
        cx,
        |this, event: &KeyDownEvent, window, cx| caption_key(this, event, window, cx),
        |this, window, cx| this.social_caption.focus_handle.focus(window, cx),
    );

    let export_label = match app.social_export_format {
        SlideExportFormat::Png => "PNG",
        SlideExportFormat::Jpeg => "JPEG",
        SlideExportFormat::Tiff => "TIFF",
    };
    let single_label = selected_name.as_ref().map(|name| format!("Export “{name}”")).unwrap_or_else(|| "Export slide".into());
    let export_folder = app.model.prefs.save_folder().map(Path::to_path_buf).unwrap_or_else(negs_app::platform::pictures_dir);
    let mut export_formats = div().flex().gap(px(4.0));
    for (format, label) in [(SlideExportFormat::Png, "PNG"), (SlideExportFormat::Jpeg, "JPEG"), (SlideExportFormat::Tiff, "TIFF")] {
        let chosen = app.social_export_format == format;
        export_formats = export_formats.child(
            div()
                .id(format!("carousel-export-{}", label.to_ascii_lowercase()))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(if chosen { theme.accent } else { theme.line })
                .bg(if chosen { theme.track } else { theme.canvas })
                .cursor_pointer()
                .text_size(px(10.5))
                .text_color(if chosen { theme.paper } else { theme.label })
                .child(label)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.social_export_format = format;
                    cx.notify();
                })),
        );
    }
    let export_section = show_export.then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .when_some(app.social_asset_warning.clone(), |d, warning| {
                d.child(div().text_size(px(10.5)).text_color(theme.warn).child(warning))
            })
            .child(div().text_size(px(10.5)).text_color(theme.dim).child(format!("{export_label} · 1080 px · {}", export_folder.display())))
            .child(export_formats)
            .child(div().flex().gap(px(6.0))
                .child(render_outlined_button("carousel-export", "Export slides", !project.slides.is_empty(), None, theme, cx, {
                    let project = project.clone();
                    let folder = export_folder.clone();
                    move |this: &mut NegsApp, _window, cx| {
                        let format = this.social_export_format;
                        crate::carousel_export::export(this, project.clone(), folder.clone(), format, cx);
                    }
                }))
                .child(render_outlined_button("carousel-export-slide", single_label, selected_id.is_some(), Some("Export only the selected slide, numbered by its place in the set.".into()), theme, cx, {
                    let project = project.clone();
                    let folder = export_folder.clone();
                    let slide_id = selected_id.clone();
                    move |this: &mut NegsApp, _window, cx| {
                        let Some(slide_id) = slide_id.clone() else { return };
                        let format = this.social_export_format;
                        crate::carousel_export::export_slide(this, project.clone(), slide_id, folder.clone(), format, cx);
                    }
                })))
    });

    let section = |title: &'static str, body: gpui::Div| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pb(px(10.0))
            .border_b_1()
            .border_color(theme.line)
            .child(div().text_size(px(10.5)).text_color(theme.dim).child(title))
            .child(body)
    };
    let inspector = div()
        .id("carousel-inspector")
        .w(px(270.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.panel)
        .child(
            section(
                "SLIDE",
                div().flex().flex_col().gap(px(6.0))
                    .child(div().text_size(px(12.0)).text_color(theme.label).child(format!("{width} × {height}")))
                    .child(format_buttons)
                    .child(backgrounds)
                    .when_some(crop, |d, crop| d.child(crop)),
            ),
        )
        .child(section("ADD", div().flex().flex_wrap().gap(px(5.0)).child(add_photos).child(add_files).child(add_solid)))
        .child(section("ORDER", div().flex().gap(px(5.0)).child(move_up).child(move_down).child(delete_slide)))
        .when_some(image_layer, |d, layer| d.child(section("LAYERS", div().child(layer))))
        .child(section("CAPTION", div().child(caption)))
        .when_some(export_section, |d, export| d.child(section("EXPORT", export)))
        .into_any_element();

    div()
        .id("carousel-editor-shell")
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .when_some(unsupported, |d, notice| {
            d.child(div().px(px(10.0)).py(px(7.0)).rounded(px(4.0)).bg(theme.panel).border_1().border_color(theme.warn).text_size(px(11.0)).text_color(theme.warn).child(notice))
        })
        .child(div().flex().items_center().gap(px(8.0))
            .child(div().text_size(px(11.0)).text_color(theme.dim).child("Set"))
            .child(project_name))
        .child(div().flex().gap(px(14.0)).items_start()
            .child(rail)
            .child(stage)
            .child(inspector))
        .into_any_element()
}

/// The image's box inside `frame`, its shape kept.
fn contain(frame: Bounds<Pixels>, image_width: u32, image_height: u32) -> Bounds<Pixels> {
    let width = f32::from(frame.size.width);
    let height = f32::from(frame.size.height);
    if width <= 0.0 || height <= 0.0 || image_width == 0 || image_height == 0 {
        return frame;
    }
    let scale = (width / image_width as f32).min(height / image_height as f32);
    let draw_width = image_width as f32 * scale;
    let draw_height = image_height as f32 * scale;
    Bounds {
        origin: point(
            px(f32::from(frame.origin.x) + (width - draw_width) * 0.5),
            px(f32::from(frame.origin.y) + (height - draw_height) * 0.5),
        ),
        size: size(px(draw_width), px(draw_height)),
    }
}

fn prompt_add_image_layer(project_id: String, slide_id: String, format: SlideFormat, cx: &mut Context<NegsApp>) {
    let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(SharedString::from("Add Carousel Image Layer")),
    });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = receiver.await
            && let Some(path) = paths.into_iter().next()
        {
            let _ = this.update(cx, |this, cx| {
                let opened = image::open(&path);
                let Some(session) = this.social.as_mut() else {
                    this.model.refuse("Open a carousel project first.");
                    cx.notify();
                    return;
                };
                match opened {
                    Ok(source) => {
                        let dimensions = source.dimensions();
                        match ProjectStore::user_default().add_asset(&mut session.project, &path) {
                            Ok(asset_id) => {
                                let z = session.project.slides.iter().find(|slide| slide.id == slide_id).map_or(0, |slide| {
                                    slide
                                        .layers
                                        .iter()
                                        .filter_map(|layer| match layer {
                                            SlideLayer::Image(layer) => Some(layer.z),
                                            SlideLayer::Text(_) => None,
                                        })
                                        .max()
                                        .unwrap_or(-1)
                                        + 1
                                });
                                if let Some(slide) = session.project.slides.iter_mut().find(|slide| slide.id == slide_id) {
                                    slide.layers.push(SlideLayer::Image(ImageLayer::centered(asset_id, format, dimensions, z)));
                                }
                                this.social_changed(cx);
                                crate::carousel_export::preview(this, &project_id, &slide_id, cx);
                            }
                            Err(error) => this.model.refuse(&format!("Could not import image layer: {error}")),
                        }
                    }
                    Err(error) => this.model.refuse(&format!("Image format is not supported: {error}")),
                }
                cx.notify();
            });
        }
    })
    .detach();
}

fn reorder_slide(slide_id: &str, offset: isize, app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let Some(session) = app.social.as_mut() else { return };
    let Some(index) = session.project.slides.iter().position(|slide| slide.id == slide_id) else { return };
    let target = index as isize + offset;
    if !(0..session.project.slides.len() as isize).contains(&target) {
        return;
    }
    session.project.slides.swap(index, target as usize);
    app.social_changed(cx);
}

fn caption_key(app: &mut NegsApp, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<NegsApp>) {
    let outcome = app.social_caption.handle_key_event(event, cx);
    if matches!(outcome, TextInputOutcome::Changed | TextInputOutcome::Commit(_)) {
        let caption = app.social_caption.text().to_owned();
        if let Some(session) = app.social.as_mut() {
            session.project.caption = caption;
        }
        app.social_changed(cx);
        cx.notify();
    }
}

fn project_field_key(app: &mut NegsApp, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<NegsApp>, name: bool) {
    let outcome = if name {
        app.social_project_name.handle_key_event(event, cx)
    } else {
        app.social_project_folder.handle_key_event(event, cx)
    };
    if matches!(outcome, TextInputOutcome::Changed | TextInputOutcome::Commit(_)) {
        let value = if name {
            app.social_project_name.text().trim().to_owned()
        } else {
            app.social_project_folder.text().trim().to_owned()
        };
        let mut changed = false;
        if let Some(session) = app.social.as_mut() {
            if name {
                if !value.is_empty() {
                    session.project.name = value;
                    changed = true;
                }
            } else if let Err(error) = session.project.set_folder(&value) {
                app.model.refuse(&format!("Could not update carousel: {error}"));
            } else {
                changed = true;
            }
        }
        if changed {
            app.social_changed(cx);
        }
        cx.notify();
    }
}
