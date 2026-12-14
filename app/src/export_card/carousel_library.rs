//! Carousel library: projects, folders, duplicate and delete.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, prelude::FluentBuilder,
};
use negs_app::social::{Project, ProjectStore};

use crate::NegsApp;
use crate::alert::{Alert, Button};
use crate::widgets::controls::render_outlined_button;

pub(super) fn view(app: &mut NegsApp, theme: &crate::theme_gpui::GpuiTheme, cx: &mut Context<NegsApp>) -> AnyElement {
    let all_projects = ProjectStore::user_default().list().unwrap_or_default();
    let folders = all_projects.iter().map(|project| project.folder_path.clone()).filter(|folder| !folder.is_empty()).collect::<std::collections::BTreeSet<_>>();
    let has_projects = !all_projects.is_empty();
    let projects = all_projects.iter().filter(|project| app.social_folder_filter.as_ref().is_none_or(|folder| &project.folder_path == folder)).cloned().collect::<Vec<_>>();
    let empty = projects.is_empty();
    let (title_font, title_size) = theme.serif_spec(22.0, 500.0, false);
    let mut rows = div().flex().flex_col().gap(px(8.0)).pt(px(18.0));
    for project in projects {
        let id = project.id.clone();
        let project_for_copy = project.clone();
        let project_for_delete = project.clone();
        let controls = div().flex().gap(px(6.0))
            .child(render_outlined_button("carousel-project-duplicate", "Duplicate", true, None, theme, cx, move |this: &mut NegsApp, _window, cx| {
                match ProjectStore::user_default().duplicate(&project_for_copy) {
                    Ok(copy) => {
                        this.social_project_id = Some(copy.id.clone());
                        if let Some(slide) = copy.slides.first() {
                            this.social_selected_slide_id = Some(slide.id.clone());
                            crate::carousel_export::preview(this, &copy.id, &slide.id, cx);
                        }
                    }
                    Err(error) => this.model.refuse(&format!("Could not duplicate carousel: {error}")),
                }
                cx.notify();
            }))
            .child(render_outlined_button("carousel-project-delete", "Delete…", true, None, theme, cx, move |this: &mut NegsApp, _window, cx| {
                let answer = this.ask(Alert::new(format!("Delete carousel “{}”?", project_for_delete.name), Some("This removes the project and its copied assets."), vec![Button::destructive("Delete"), Button::cancel("Cancel")]), cx);
                let project_for_delete = project_for_delete.clone();
                cx.spawn(async move |this, cx| {
                    if answer.recv().await.is_ok_and(|a| a.button == 0) {
                        let _ = this.update(cx, |this, cx| {
                            if let Err(error) = ProjectStore::user_default().delete(&project_for_delete) { this.model.refuse(&format!("Could not delete carousel: {error}")); }
                            cx.notify();
                        });
                    }
                }).detach();
            }));
        let details = div().id(format!("carousel-project-open-{id}")).flex().flex_col().gap(px(4.0)).cursor_pointer()
            .child(div().text_size(px(14.0)).text_color(theme.paper).child(project.name))
            .child(div().text_size(px(11.5)).text_color(theme.dim).child(format!("{} · {} slides · updated {}", if project.folder_path.is_empty() { "Unfiled" } else { &project.folder_path }, project.slides.len(), project.updated_at)))
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.social_project_id = Some(id.clone());
                this.social_selected_slide_id = None;
                if let Ok((project, _)) = ProjectStore::user_default().load(&id)
                    && let Some(slide) = project.slides.first()
                {
                    this.social_selected_slide_id = Some(slide.id.clone());
                    crate::carousel_export::preview(this, &id, &slide.id, cx);
                }
                cx.notify();
            }));
        rows = rows.child(div().id(project.id.clone()).w_full().flex().items_center().justify_between().gap(px(12.0)).border_b_1().border_color(theme.line).py(px(12.0)).child(details).child(controls));
    }
    let new_project = render_outlined_button("carousel-create-empty", "New project", true, None, theme, cx, |this: &mut NegsApp, _window, cx| {
        let mut project = Project::new("Untitled Carousel");
        match ProjectStore::user_default().save(&mut project) {
            Ok(()) => this.social_project_id = Some(project.id),
            Err(error) => this.model.refuse(&format!("Could not create carousel: {error}")),
        }
        cx.notify();
    });
    let button = render_outlined_button("carousel-create", "Create from Library selection", true, None, theme, cx, |this: &mut NegsApp, _window, cx| {
        let photos = this.model.export_targets().into_iter().map(|item| item.photo).collect::<Vec<_>>();
        if photos.is_empty() {
            this.model.refuse("Select photographs in the Library first.");
        } else {
            match ProjectStore::user_default().create_from_photos("Untitled Carousel", &photos) {
                Ok(project) => {
                    let id = project.id.clone();
                    this.social_project_id = Some(project.id);
                    if let Some(slide) = project.slides.first() {
                        this.social_selected_slide_id = Some(slide.id.clone());
                        crate::carousel_export::preview(this, &id, &slide.id, cx);
                    }
                }
                Err(error) => this.model.refuse(&format!("Could not create carousel: {error}")),
            }
        }
        cx.notify();
    });
    let mut folder_filter = div().flex().flex_wrap().gap(px(6.0)).pt(px(12.0));
    let all_chosen = app.social_folder_filter.is_none();
    folder_filter = folder_filter.child(div().id("carousel-folder-all").px(px(8.0)).py(px(5.0)).rounded(px(3.0))
        .bg(if all_chosen { theme.track } else { theme.panel }).text_size(px(11.0))
        .text_color(if all_chosen { theme.paper } else { theme.dim }).cursor_pointer().child("All")
        .on_click(cx.listener(|this, _, _window, cx| { this.social_folder_filter = None; cx.notify(); })));
    for (index, folder) in folders.into_iter().enumerate() {
        let chosen = app.social_folder_filter.as_deref() == Some(folder.as_str());
        let selected_filter = folder.clone();
        folder_filter = folder_filter.child(div().id(format!("carousel-folder-{index}")).px(px(8.0)).py(px(5.0)).rounded(px(3.0))
            .bg(if chosen { theme.track } else { theme.panel }).text_size(px(11.0))
            .text_color(if chosen { theme.paper } else { theme.dim }).cursor_pointer().child(folder)
            .on_click(cx.listener(move |this, _, _window, cx| { this.social_folder_filter = Some(selected_filter.clone()); cx.notify(); })));
    }
    let body = div().id("carousel-library").w(px(780.0)).max_w(gpui::relative(0.92)).flex().flex_col().py(px(26.0))
        .child(div().font(title_font).text_size(px(title_size)).text_color(theme.paper).child("Carousel projects"))
        .when(has_projects, |d| d.child(folder_filter))
        .when(empty, |d| d.child(div().min_h(px(190.0)).flex().items_center().justify_center().text_size(px(13.0)).text_color(theme.dim).child(if app.social_folder_filter.is_some() { "No projects in this folder." } else { "Create a carousel from the selected photographs." })))
        .child(rows)
        .child(div().pt(px(20.0)).flex().gap(px(8.0)).child(new_project).child(button));
    body.into_any_element()
}
