//! Settings (⌘, / Ctrl+,): a window of its own, as on the Mac and Windows,
//! with same four pages:
//! Photographs, Speed, Upkeep and Look. It reads and changes the main
//! window's `NegsApp` through its entity, and redraws when that changes.

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
    size,
};
use negs_app::edits::Tab as InspectorTab;
use negs_app::inspector_view;
use negs_app::handoff::Kind;
use negs_app::state::{self, FotufilmFilms, Section};
use negs_app::theme::ThemeName;

use crate::NegsApp;
use crate::crop_view::{hint, ink_rule, row_label, section};
use crate::sheet::ViewerSheet;
use crate::theme_gpui::hex;
use crate::widgets::controls::{GUTTER, ROW_HEIGHT, render_outlined_button, render_tick_box};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Photographs,
    Defaults,
    Speed,
    Upkeep,
    Look,
    AiModels,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Photographs,
        Tab::Defaults,
        Tab::Speed,
        Tab::Upkeep,
        Tab::Look,
        Tab::AiModels,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Tab::Photographs => "Photographs",
            Tab::Defaults => "Defaults",
            Tab::Speed => "Speed",
            Tab::Upkeep => "Upkeep",
            Tab::Look => "Look",
            Tab::AiModels => "AI Models",
        }
    }
    /// As the Mac stores it (`settingsTab`); anything else is Photographs.
    pub fn parse(text: &str) -> Tab {
        Tab::ALL
            .into_iter()
            .find(|t| t.title() == text)
            .unwrap_or(Tab::Photographs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    MatchNew,
    KeepPaper,
    NegsBuilt,
    SeparateJpegs,
    Sidecars,
    Previews,
    LimitPreview,
    LowMemory,
    FastGrain,
    AutoUpdates,
}

/// A list that opens under its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    NewFilm,
    NewPaper,
    FilmFormat,
    Spectral,
    RenderLook,
    Fotufilm,
    Sheet,
    Quality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Section(&'static str),
    Tick(&'static str, Tick),
    List(&'static str, List),
    Hint(Hint),
    Updates,
    Thumbnails,
    Lightroom(Kind),
    AppData,
    Themes,
    Arrange,
    AiModel(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Text(&'static str),
    NewPhotos,
    Pairing,
    Sidecars,
    Theme,
    Lightroom(Kind),
    /// Why Remove All App Data waits, while it does.
    AppDataBusy,
}

const NEW_PHOTOS: &str = "A photo you haven’t edited opens with this film and paper, and its thumbnail shows them. Photos you’ve edited keep their own. A saved Global Reset default wins for the groups it keeps.";
const SEPARATE_JPEGS: &str = "A RAW and the camera’s JPEG of the same name, such as IMG_0412.CR3 and IMG_0412.JPG, are two photos.";
const PAIRED_JPEGS: &str = "A RAW and the camera’s JPEG of the same name, such as IMG_0412.CR3 and IMG_0412.JPG, are one photo: the RAW develops, the JPEG goes to the Trash with it, and Original can show it. A JPEG you’ve already rated or edited stays a photo of its own.";
const SIDECARS_ON: &str = "Each photo remembers its own edits in a small file beside it, such as IMG_0412.CR3.negs, which travels with the folder. A photo you haven’t edited starts with the film and paper above, default Prep and Lab settings and no border; the Image Size and output colour stay.";
const SIDECARS_OFF: &str =
    "Ratings and edits won’t be saved. Reopening a photo starts from the defaults.";
const LIGHTROOM_CLOUD: &str = "Open in Lightroom sends full-size 16-bit TIFFs. Each is deleted once Lightroom has copied it into its library, or after a week.";
const LIGHTROOM_CLASSIC: &str = "Lightroom Classic adds the TIFFs in “Negs for Lightroom” in Pictures where they are, so Negs never deletes them. Delete them only once Classic no longer needs them.";
const PREVIEW_QUALITY: &str = "The editor draws a RAW at this much of the Mac’s preview size: Standard is up to 38% of the photograph, 1080 px on its short edge. Lower is quicker and softer on screen. Exports always develop every pixel.";
const FAST_GRAIN: &str = "Uses a faster CPU grain pattern for previews and Fast exports. Its average brightness and strength match exact grain, but the fine pattern looks slightly different. Reference always uses exact grain.";

/// Settings › Preview quality: ids and titles; `quality_fraction` holds
/// each one's part of the Mac's clamp.
const QUALITIES: [(&str, &str); 3] = [
    ("low", "Low"),
    ("medium", "Medium"),
    ("standard", "Standard"),
];

/// Settings › Defaults › Spectral upsampling, as the engine names them.
const SPECTRAL: [(&str, &str); 3] = [
    ("arctic2026beta04", "Arctic 2026 (Beta 04)"),
    ("hanatos2025", "Hanatos 2025"),
    ("mallett2019", "Mallett 2019"),
];
/// Settings › Defaults › Output tone: `io.render_look` keys and names.
const OUTPUT_TONES: [(&str, &str); 3] = [
    ("off", "Original Tone"),
    ("blender_agx_base", "AgX · Blender Base"),
    ("referent_agx", "AgX · Referent Hue"),
];
const KEEP_PAPER: &str = "Leave the paper as it is when you choose another film, instead of switching to the paper made for that film.";

fn quality_fraction(key: &str) -> Option<f64> {
    match key {
        "low" => Some(0.5),
        "medium" => Some(0.75),
        _ => None,
    }
}

/// The id of the saved fraction, for the list's check mark.
fn quality_key(fraction: Option<f64>) -> &'static str {
    match fraction {
        Some(f) if f <= 0.6 => "low",
        Some(_) => "medium",
        _ => "standard",
    }
}

/// Each page's rows, as the Windows app's (`settings::items`). Updates
/// show only where WinSparkle is configured (`updates.rs`).
pub fn rows(tab: Tab) -> Vec<Row> {
    match tab {
        Tab::Photographs => vec![
            Row::Section("Films"),
            Row::List("Fotufilm films", List::Fotufilm),
            Row::Hint(Hint::Text(
                "Films ported from Fotufilm. From datasheets hides the eight it models from sample photographs rather than the manufacturer’s data. Photos already using a hidden film keep it.",
            )),
            Row::Tick("Show Negs-built films", Tick::NegsBuilt),
            Row::Hint(Hint::Text(negs_app::state::NEGS_BUILT_HINT)),
            Row::Section("Changing film"),
            Row::Tick("Keep paper when changing film", Tick::KeepPaper),
            Row::Hint(Hint::Text(KEEP_PAPER)),
            Row::Section("RAW + JPEG"),
            Row::Tick("Show camera JPEGs separately", Tick::SeparateJpegs),
            Row::Hint(Hint::Pairing),
            Row::Section("Edits"),
            Row::Tick("Save ratings and edits next to photos", Tick::Sidecars),
            Row::Hint(Hint::Sidecars),
        ],
        Tab::Defaults => vec![
            Row::Section("New photographs"),
            Row::List("Film", List::NewFilm),
            Row::List("Paper", List::NewPaper),
            Row::Hint(Hint::NewPhotos),
            Row::List("Film format", List::FilmFormat),
            Row::Hint(Hint::Text(
                "The film frame’s long edge, in millimetres. It sets the scale of grain and halation: 35 mm is the engine’s default, 56 mm covers 6×4.5 and 6×6, 120 mm is 4×5. Existing edited photos keep their own.",
            )),
            Row::List("Spectral upsampling", List::Spectral),
            Row::Hint(Hint::Text(
                "Sets how RGB colours become film-exposure spectra for new photographs. Existing edited photos keep their chosen method.",
            )),
            Row::List("Output tone", List::RenderLook),
            Row::Hint(Hint::Text(
                "The transform applied after the film scan for new photographs. Edited photos keep their own.",
            )),
            Row::Tick("Match to camera brightness", Tick::MatchNew),
            Row::Hint(Hint::Text(
                "New photographs start with Prep › Match camera brightness on: a RAW develops about as bright as the camera's own preview, a JPEG or TIFF as the file itself.",
            )),
        ],
        Tab::Speed => vec![
            Row::Section("Previews"),
            Row::List("Preview quality", List::Quality),
            Row::Hint(Hint::Text(PREVIEW_QUALITY)),
            Row::Tick("Film, paper and preset previews", Tick::Previews),
            Row::Hint(Hint::Text(
                "Show each film, paper and preset on your photograph. Turn off to use simple menus and lists on slower computers.",
            )),
            Row::Tick("Limit preview to 12 MP", Tick::LimitPreview),
            Row::Hint(Hint::Text(
                "Develops the preview faster on large photographs. Export keeps the full Image Size.",
            )),
            Row::Tick("Fast grain", Tick::FastGrain),
            Row::Hint(Hint::Text(FAST_GRAIN)),
            Row::Section("Export"),
            Row::Tick("Use less memory for export", Tick::LowMemory),
            Row::Hint(Hint::Text(
                "Develops the grain one colour at a time. Same result, less memory, longer export.",
            )),
        ],
        Tab::Upkeep => {
            let mut rows = if crate::updates::configured() {
                vec![
                    Row::Section("Updates"),
                    Row::Tick("Automatically check for updates", Tick::AutoUpdates),
                    Row::Hint(Hint::Text(
                        "Updates are installed only when you choose to restart Negs.",
                    )),
                    Row::Updates,
                ]
            } else {
                vec![
                    Row::Section("Updates"),
                    Row::Updates,
                    Row::Hint(Hint::Text("Install a release build to receive updates.")),
                ]
            };
            rows.extend([
                Row::Section("Thumbnails"),
                Row::Thumbnails,
                Row::Hint(Hint::Text("The strip and grid show each photograph as developed; the least recently shown are removed first. Emptied, the open folder’s are developed again in the background.")),
            ]);
            rows.push(Row::Section("Lightroom"));
            for kind in Kind::ALL {
                rows.push(Row::Lightroom(kind));
                rows.push(Row::Hint(Hint::Lightroom(kind)));
            }
            rows.extend([
                Row::Section("App data"),
                Row::AppData,
                Row::Hint(Hint::AppDataBusy),
                Row::Hint(Hint::Text("Removes settings, the saved editing session, and caches. Your original photographs and exported images are kept.")),
            ]);
            rows
        }
        Tab::Look => vec![
            Row::Section("Theme"),
            Row::Themes,
            Row::Hint(Hint::Theme),
            Row::Section("Viewer"),
            Row::List("Sheet", List::Sheet),
            Row::Hint(Hint::Text(
                "The colour behind the photograph. Theme’s own follows the theme; a grey is fairer for judging a photograph. The caption and the label under it change their ink to suit.",
            )),
            Row::Section("Inspector"),
            Row::Arrange,
            Row::Hint(Hint::Text(
                "Choose the order of the inspector’s tabs, and of the sections inside each tab. Nothing here changes a photograph.",
            )),
        ],
        Tab::AiModels => {
            let mut rows = vec![
                Row::Section("AI mask models"),
                Row::Hint(Hint::Text(
                    "Prompted selection (SAM 2.1) and subject or background masks (BEN3) download pinned ONNX weights into ~/.local/share/negs/models, or NEGS_ONNX_MODELS when set. Each download is checked against its pinned SHA-256 before it is kept. Sky masks need no model.",
                )),
            ];
            for index in 0..crate::mask_models::specs().len() {
                rows.push(Row::AiModel(index));
            }
            rows.push(Row::Hint(Hint::Text("SAM 2.1 weights are Apache-2.0. BEN3 bundles DINOv3 encoder state; review its third-party terms before commercial use.")));
            rows
        }
    }
}

pub fn ticked(model: &negs_app::model::Model, tick: Tick) -> bool {
    let prefs = &model.prefs;
    match tick {
        Tick::MatchNew => prefs.match_new_photos,
        Tick::KeepPaper => prefs.keep_paper,
        Tick::NegsBuilt => prefs.show_negs_built_films,
        Tick::SeparateJpegs => prefs.library.separate_camera_jpegs,
        Tick::Sidecars => prefs.library.sidecars(),
        Tick::Previews => prefs.previews,
        Tick::LimitPreview => prefs.limits_preview(),
        Tick::LowMemory => prefs.low_memory_export,
        Tick::FastGrain => prefs.fast_grain,
        Tick::AutoUpdates => prefs.check_for_updates,
    }
}

pub fn set_tick(model: &mut negs_app::model::Model, tick: Tick, on: bool) {
    match tick {
        Tick::MatchNew => model.set_match_new_photos(on),
        Tick::KeepPaper => model.set_keep_paper(on),
        Tick::NegsBuilt => model.set_show_negs_built_films(on),
        Tick::SeparateJpegs => model.set_separate_camera_jpegs(on),
        Tick::Sidecars => model.set_sidecars(on),
        Tick::Previews => model.set_previews(on),
        Tick::LimitPreview => model.set_limit_preview(on),
        Tick::LowMemory => model.set_low_memory_export(on),
        Tick::FastGrain => model.set_fast_grain(on),
        Tick::AutoUpdates => {
            crate::updates::set_automatic(on);
            model.prefs.check_for_updates = on;
            model.prefs.save();
        }
    }
}

pub fn hint_text(model: &negs_app::model::Model, theme: ThemeName, hint: Hint) -> &'static str {
    match hint {
        Hint::Text(text) => text,
        Hint::NewPhotos => NEW_PHOTOS,
        Hint::Pairing if model.prefs.library.separate_camera_jpegs => SEPARATE_JPEGS,
        Hint::Pairing => PAIRED_JPEGS,
        Hint::Sidecars if model.prefs.library.sidecars() => SIDECARS_ON,
        Hint::Sidecars => SIDECARS_OFF,
        Hint::Theme => theme_hint(theme),
        Hint::Lightroom(Kind::Cloud) => LIGHTROOM_CLOUD,
        Hint::Lightroom(Kind::Classic) => LIGHTROOM_CLASSIC,
        Hint::AppDataBusy => "",
    }
}

/// The line under the swatches.
pub fn theme_hint(theme: ThemeName) -> &'static str {
    theme.hint()
}

pub fn byte_count(bytes: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < units.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    match unit {
        0 if bytes == 0 => "Zero KB".into(),
        0 => format!("{bytes} bytes"),
        1 => format!("{} KB", value.round()),
        _ => format!("{value:.1} {}", units[unit]),
    }
}

pub struct SettingsView {
    app: Entity<NegsApp>,
    focus: FocusHandle,
    open: Option<List>,
    /// Bytes each external-open copy takes, once measured.
    sent: [Option<u64>; 2],
    deleting: bool,
    /// The thumbnail cache's bytes, once measured, and while it empties.
    thumbnail_bytes: Option<u64>,
    emptying: bool,
    /// The page's height under the band, for the window to fit it.
    measured: f32,
    /// The Inspector Layout editor, open over the page: the tab whose
    /// sections it lists.
    arranging: Option<InspectorTab>,
    moving_panel: Option<usize>,
    /// Key of the model download in progress, if any.
    model_downloading: Option<String>,
    /// Result line shown under the model cards.
    model_status: Option<String>,
}

impl SettingsView {
    fn new(app: Entity<NegsApp>, cx: &mut Context<Self>) -> Self {
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        let mut view = SettingsView {
            app,
            focus: cx.focus_handle(),
            open: None,
            sent: [None, None],
            deleting: false,
            thumbnail_bytes: None,
            emptying: false,
            measured: 0.0,
            arranging: None,
            moving_panel: None,
            model_downloading: None,
            model_status: None,
        };
        view.measure_sent(cx);
        view.measure_thumbnails(cx);
        view
    }

    fn start_model_download(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.model_downloading.is_some() {
            return;
        }
        let Some(spec) = crate::mask_models::specs().get(index).cloned() else {
            return;
        };
        self.model_downloading = Some(spec.key.clone());
        self.model_status = None;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { crate::mask_models::download(&spec) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                view.model_downloading = None;
                view.model_status = Some(match result {
                    Ok(path) => format!(
                        "Downloaded and verified {}. Open the mask panel again to use it.",
                        path.display()
                    ),
                    Err(error) => error,
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn measure_sent(&mut self, cx: &mut Context<Self>) {
        let task = cx
            .background_executor()
            .spawn(async { Kind::ALL.map(|k| negs_app::handoff::size_of(&k.folder())) });
        cx.spawn(async move |this, cx| {
            let sizes = task.await;
            let _ = this.update(cx, |view, cx| {
                view.sent = sizes;
                cx.notify();
            });
        })
        .detach();
    }

    /// Thumbnails and kept develops together (`thumbnailCacheSize`).
    fn measure_thumbnails(&mut self, cx: &mut Context<Self>) {
        use negs_app::edited_store::{renders, thumbnails};
        let task = cx
            .background_executor()
            .spawn(async { thumbnails().size() + renders().size() });
        cx.spawn(async move |this, cx| {
            let bytes = task.await;
            let _ = this.update(cx, |view, cx| {
                view.thumbnail_bytes = Some(bytes);
                cx.notify();
            });
        })
        .detach();
    }

    /// Empty Thumbnail Cache (`emptyThumbnailCache`): the files go, and the
    /// open folder's are developed again; those on screen stay till then.
    fn empty_thumbnails(&mut self, cx: &mut Context<Self>) {
        use negs_app::edited_store::{renders, thumbnails};
        if self.emptying {
            return;
        }
        self.emptying = true;
        cx.notify();
        let task = cx.background_executor().spawn(async {
            thumbnails().remove_all();
            renders().remove_all();
        });
        cx.spawn(async move |this, cx| {
            task.await;
            let _ = this.update(cx, |view, cx| {
                view.change(cx, |app, _| {
                    app.thumbs.emptied();
                    app.model.dirty |= negs_app::model::dirty::STRIP;
                });
                view.emptying = false;
                view.measure_thumbnails(cx);
            });
        })
        .detach();
    }

    /// Settings › external-open section shows installed kinds or remaining copies.
    fn lightroom_shown(&self, kinds: &[Kind], kind: Kind) -> bool {
        kinds.contains(&kind) || self.sent[kind as usize].is_some_and(|b| b > 0)
    }

    /// Moves one tab up or down in the inspector's saved order
    /// (`inspectorTabOrder`).
    fn step_tab(&mut self, index: usize, offset: isize, cx: &mut Context<Self>) {
        self.change(cx, move |app, _| step_tab(&mut app.model, index, offset));
    }

    /// Moves one section up or down in the chosen tab's saved order
    /// (`inspectorBlockOrder`).
    fn step_block(&mut self, index: usize, offset: isize, cx: &mut Context<Self>) {
        let Some(tab) = self.arranging else { return };
        self.change(cx, move |app, _| {
            step_block(&mut app.model, tab, index, offset)
        });
    }

    fn move_panel(&mut self, index: usize, tab: InspectorTab, cx: &mut Context<Self>) {
        let Some(group) = state::ADJUSTMENT_GROUPS.get(index) else { return };
        let title = group.title;
        let default = panel_default_tab(group.section);
        self.change(cx, move |app, _| {
            app.model.prefs.inspector_panel_tabs = inspector_view::storing_panel_tab(
                &app.model.prefs.inspector_panel_tabs,
                title,
                tab,
                default,
            );
            app.model.prefs.save();
            app.model.dirty |= negs_app::model::dirty::STRUCTURE | negs_app::model::dirty::INSPECTOR;
        });
        self.moving_panel = None;
    }

    /// Settings › Look › Arrange… (`InspectorLayoutEditor`): the inspector's
    /// tabs and, per tab, its sections, over the page. Done closes it.
    fn arrange_editor(
        &self,
        chosen: InspectorTab,
        tab_order: &str,
        block_order: &str,
        panel_tabs: &str,
        moving_panel: Option<usize>,
        theme: &crate::theme_gpui::GpuiTheme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = inspector_view::tab_order(tab_order);
        let blocks = inspector_view::blocks(block_order, chosen, inspector_view::rows());
        let (title_font, title_size) = theme.serif_spec(18.0, 400.0, true);
        let (paper, line) = (theme.paper, theme.line);

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(GUTTER))
            .pt(px(14.0))
            .pb(px(10.0))
            .child(
                div()
                    .font(title_font)
                    .text_size(px(title_size))
                    .text_color(paper)
                    .child("Inspector Layout"),
            )
            .child(render_outlined_button(
                "settings-arrange-done",
                "Done",
                true,
                None,
                theme,
                cx,
                |view: &mut SettingsView, _w, cx| {
                    view.arranging = None;
                    view.moving_panel = None;
                    cx.notify();
                },
            ));

        let mut list = div()
            .flex()
            .flex_col()
            .child(section("Tabs", true, theme, window));
        for (i, tab) in tabs.iter().enumerate() {
            list = list.child(order_row(
                theme,
                &format!("tab-{i}"),
                tab.title(),
                i,
                tabs.len(),
                cx,
                move |view, cx| view.step_tab(i, -1, cx),
                move |view, cx| view.step_tab(i, 1, cx),
            ));
        }
        list = list.child(section("Sections", false, theme, window));
        let mut chooser = div()
            .flex()
            .items_center()
            .gap(px(14.0))
            .px(px(GUTTER))
            .h(px(30.0));
        for tab in InspectorTab::ALL {
            chooser = chooser.child(
                div()
                    .id(SharedString::from(format!("arrange-tab-{}", tab.title())))
                    .cursor_pointer()
                    .child(crate::inspector::render_tab_word(
                        tab.title(),
                        tab == chosen,
                        theme,
                        window,
                    ))
                    .on_click(cx.listener(move |view, _, _w, cx| {
                        view.arranging = Some(tab);
                        cx.notify();
                    })),
            );
        }
        list = list.child(chooser);
        for (i, block) in blocks.iter().enumerate() {
            list = list.child(order_row(
                theme,
                &format!("section-{i}"),
                block,
                i,
                blocks.len(),
                cx,
                move |view, cx| view.step_block(i, -1, cx),
                move |view, cx| view.step_block(i, 1, cx),
            ));
        }
        list = list.child(section("Panels", false, theme, window));
        for (index, group) in state::ADJUSTMENT_GROUPS.iter().enumerate() {
            let current = inspector_view::panel_tab(panel_tabs, group.title, panel_default_tab(group.section));
            let open = moving_panel == Some(index);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(ROW_HEIGHT))
                    .px(px(GUTTER))
                    .child(row_label(group.title, false, theme).flex_1())
                    .child(render_outlined_button(
                        format!("panel-destination-{index}"),
                        current.title(),
                        true,
                        Some("Move this panel to another tab".into()),
                        theme,
                        cx,
                        move |view: &mut SettingsView, _w, cx| {
                            view.moving_panel = if open { None } else { Some(index) };
                            cx.notify();
                        },
                    )),
            );
            if open {
                let mut choices = div().flex().flex_wrap().gap(px(5.0)).px(px(GUTTER)).pb(px(6.0));
                for tab in InspectorTab::ALL {
                    let enabled = tab != current;
                    choices = choices.child(render_outlined_button(
                        format!("panel-tab-{index}-{}", tab.title()),
                        tab.title(),
                        enabled,
                        None,
                        theme,
                        cx,
                        move |view: &mut SettingsView, _w, cx| view.move_panel(index, tab, cx),
                    ));
                }
                list = list.child(choices);
            }
        }
        list = list.child(hint(
            &format!(
                "Sections scroll in this order inside {}, which has {}.",
                chosen.title(),
                blocks.len()
            ),
            false,
            theme,
        ));
        list = list.child(button_row(
            div().into_any_element(),
            render_outlined_button(
                "settings-arrange-reset",
                "Reset Order",
                !(tab_order.is_empty() && block_order.is_empty() && panel_tabs.is_empty()),
                None,
                theme,
                cx,
                |view: &mut SettingsView, _w, cx| {
                    view.change(cx, |app, _| {
                        app.model.prefs.inspector_tab_order.clear();
                        app.model.prefs.inspector_block_order.clear();
                    app.model.prefs.inspector_panel_tabs.clear();
                        app.model.prefs.save();
                        app.model.dirty |=
                            negs_app::model::dirty::STRUCTURE | negs_app::model::dirty::INSPECTOR;
                    });
                },
            ),
        ));

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(10.0))
            .bg(gpui::black().opacity(0.25))
            .child(
                div()
                    .w(px(380.0))
                    .max_h(gpui::relative(1.0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(line)
                    .bg(theme.panel)
                    .shadow_lg()
                    .child(header)
                    .child(
                        div()
                            .id("settings-arrange-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .child(list),
                    ),
            )
            .into_any_element()
    }

    fn change(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut NegsApp, &mut Context<NegsApp>),
    ) {
        self.app.update(cx, |app, cx| {
            f(app, cx);
            app.after_model_update(cx);
            cx.notify();
        });
        cx.notify();
    }

    fn delete_sent(&mut self, kind: Kind, _window: &mut Window, cx: &mut Context<Self>) {
        if self.deleting || self.app.read(cx).model.batch_running() {
            return;
        }
        let go = move |view: &mut SettingsView, cx: &mut Context<SettingsView>| {
            view.deleting = true;
            cx.notify();
            let task = cx
                .background_executor()
                .spawn(async move { negs_app::handoff::delete_sent(&kind.folder()) });
            cx.spawn(async move |this, cx| {
                task.await;
                let _ = this.update(cx, |view, cx| {
                    view.deleting = false;
                    view.measure_sent(cx);
                });
            })
            .detach();
        };
        if kind == Kind::Classic {
            let alert = crate::alert::Alert::new(
                "Delete the TIFFs sent to Lightroom Classic?",
                Some(
                    "Lightroom Classic may still use them: photos it added from “Negs for Lightroom” go missing there.",
                ),
                vec![
                    crate::alert::Button::destructive("Delete"),
                    crate::alert::Button::cancel("Cancel"),
                ],
            );
            let answer = self.app.update(cx, |app, cx| app.ask_front(alert, cx));
            cx.spawn(async move |this, cx| {
                if answer.recv().await.is_ok_and(|a| a.button == 0) {
                    let _ = this.update(cx, |view, cx| go(view, cx));
                }
            })
            .detach();
        } else {
            go(self, cx);
        }
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Settings' width (`SettingsWindowController.width`); the height fits the page.
const WIDTH: f32 = 620.0;
/// The title band over the tabs (`Theme.Size.titleBar`).
const BAND: f32 = 38.0;

/// A figure in the serif with words before or after it in dim italic
/// (`FigureText`): "*Last checked* 10 Nov 2026, 21:14", "4.9 MB *sent*".
fn figure_text(
    lead: Option<&str>,
    figure: String,
    trail: Option<&str>,
    theme: &crate::theme_gpui::GpuiTheme,
) -> AnyElement {
    let (italic, size_) = theme.serif_spec(14.5, 400.0, true);
    let (upright, _) = theme.serif_spec(14.5, 400.0, false);
    div()
        .flex()
        .items_baseline()
        .gap(px(5.0))
        .whitespace_nowrap()
        .text_size(px(size_))
        .when_some(lead, |d, l| {
            d.child(
                div()
                    .font(italic.clone())
                    .text_color(theme.dim)
                    .child(l.to_string()),
            )
        })
        .child(div().font(upright).text_color(theme.paper).child(figure))
        .when_some(trail, |d, t| {
            d.child(
                div()
                    .font(italic)
                    .text_color(theme.dim)
                    .child(t.to_string()),
            )
        })
        .into_any_element()
}

/// Words at the row's start and an outlined button at its end (`ButtonRow`).
fn button_row(lead: AnyElement, button: AnyElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .min_h(px(ROW_HEIGHT))
        .px(px(GUTTER))
        .child(lead)
        .child(button)
        .into_any_element()
}

/// The window in a theme's colours, 62 tall (`ThemeMiniature`).
fn theme_miniature(t: &crate::theme_gpui::GpuiTheme) -> AnyElement {
    let bg = hex(t.tokens.hex.bg);
    let picture = || {
        gpui::linear_gradient(
            180.0,
            gpui::linear_color_stop(gpui::rgb(0x8cadc7), 0.0),
            gpui::linear_color_stop(gpui::rgb(0xdbbd8f), 1.0),
        )
    };
    let capsule = |w: f32, h: f32, c: gpui::Hsla| div().w(px(w)).h(px(h)).rounded_full().bg(c);
    let mut strip = div().flex().gap(px(2.0)).pt(px(2.0)).h(px(13.0)).bg(t.film);
    for i in 0..4 {
        strip = strip.child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(div().w(px(15.0)).flex_1().bg(picture()).opacity(if i == 1 {
                    1.0
                } else {
                    0.45
                }))
                .child(
                    div()
                        .w(px(15.0))
                        .h(px(1.5))
                        .when(i == 1, |d| d.bg(hex(t.tokens.film.accent))),
                ),
        );
    }
    let sheet = div()
        .relative()
        .flex_1()
        .bg(bg)
        .child(
            div()
                .absolute()
                .left(px(8.0))
                .top(px(3.0))
                .w(px(40.0))
                .h(px(27.0))
                .bg(picture()),
        )
        .child(
            div()
                .absolute()
                .left(px(8.0))
                .top(px(33.0))
                .flex()
                .gap(px(3.0))
                .child(capsule(20.0, 2.5, t.paper))
                .child(capsule(14.0, 2.5, t.dim)),
        );
    let mut panel = div()
        .w(px(30.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(5.0))
        .pt(px(6.0))
        .bg(t.panel)
        .border_l_1()
        .border_t_1()
        .border_color(t.line)
        .child(
            div().relative().child(capsule(15.0, 3.0, t.paper)).child(
                div()
                    .absolute()
                    .left_0()
                    .w(px(15.0))
                    .top(px(3.5))
                    .h(px(1.2))
                    .bg(t.accent),
            ),
        );
    for w in [0.7, 1.0, 0.6] {
        panel = panel.child(capsule(20.0 * w, 2.0, t.label.opacity(0.7)));
    }
    div()
        .h(px(62.0))
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(4.0))
        .overflow_hidden()
        .border_1()
        .border_color(t.line)
        .child(div().h(px(7.0)).bg(bg))
        .child(
            div()
                .flex_1()
                .flex()
                .child(div().flex_1().flex().flex_col().child(sheet).child(strip))
                .child(panel),
        )
        .into_any_element()
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The Arrange… editor reads copies of its orders, so the page below
        // keeps its borrow of the app.
        let sheet = self.arranging.map(|chosen| {
            let (tab_order, block_order, panel_tabs, theme) = {
                let app = self.app.read(cx);
                (
                    app.model.prefs.inspector_tab_order.clone(),
                    app.model.prefs.inspector_block_order.clone(),
                    app.model.prefs.inspector_panel_tabs.clone(),
                    app.theme.clone(),
                )
            };
            self.arrange_editor(chosen, &tab_order, &block_order, &panel_tabs, self.moving_panel, &theme, window, cx)
        });
        let app = self.app.read(cx);
        let theme = app.theme.clone();
        let tab = Tab::parse(&app.model.prefs.settings_tab);
        let model = &app.model;
        let kinds = model.lightroom_kinds();
        let (paper, label, dim, line) = (theme.paper, theme.label, theme.dim, theme.line);
        let (value_font, value_size) = theme.serif_spec(14.5, 400.0, false);

        // The title band: "Settings" in serif 15 600, with Close.
        let (title_font, title_size) = theme.serif_spec(15.0, 600.0, false);
        let close_button = render_outlined_button(
            "settings-close",
            "✕",
            true,
            Some("Close settings.".into()),
            &theme,
            cx,
            |view: &mut SettingsView, _w, cx| {
                let app = view.app.clone();
                app.update(cx, |app, cx| close(app, cx));
            },
        );
        let band = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(BAND))
            .flex_none()
            .px(px(14.0))
            .bg(hex(theme.tokens.hex.bg))
            .child(
                div()
                    .font(title_font)
                    .text_size(px(title_size))
                    .text_color(paper)
                    .child("Settings"),
            )
            .child(close_button);

        // The tabs: the inspector's serif words, the pencil under the chosen one.
        // 5 over them: GPUI's taller line puts words 3 lower.
        let mut tabs = div()
            .flex()
            .items_baseline()
            .gap(px(24.0))
            .px(px(GUTTER))
            .pt(px(5.0))
            .h(px(50.0))
            .flex_none()
            .border_b_1()
            .border_color(line);
        for t in Tab::ALL {
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("settings-tab-{}", t.title())))
                    .cursor_pointer()
                    .child(crate::inspector::render_tab_word(
                        t.title(),
                        t == tab,
                        &theme,
                        window,
                    ))
                    .on_click(cx.listener(move |view, _, _w, cx| {
                        view.open = None;
                        view.change(cx, |app, _cx| {
                            app.model.prefs.settings_tab = t.title().into();
                            app.model.prefs.save();
                        });
                    })),
            );
        }

        let app_data_wait = app
            .app_data_busy()
            .then_some("Wait for the current save or export to finish before removing app data.");
        let shown_kinds: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|k| self.lightroom_shown(&kinds, *k))
            .collect();
        let mut page = div().relative().flex().flex_col().flex_none().w(px(WIDTH));
        let mut in_section = false;
        for (i, row) in rows(tab).into_iter().enumerate() {
            let shown = match row {
                Row::Section("Lightroom") => !shown_kinds.is_empty(),
                Row::Hint(Hint::AppDataBusy) => app_data_wait.is_some(),
                Row::Lightroom(k) | Row::Hint(Hint::Lightroom(k)) => shown_kinds.contains(&k),
                _ => true,
            };
            if !shown {
                continue;
            }
            let el: AnyElement = match row {
                Row::Section(title) => {
                    let head = section(title, !in_section, &theme, window);
                    in_section = true;
                    head
                }
                Row::Hint(Hint::AppDataBusy) => {
                    // A reason, in `label` (`HintText(reason:)`).
                    let (font, size_) = theme.serif_spec(13.0, 400.0, true);
                    div()
                        .w_full()
                        .px(px(GUTTER))
                        .pb(px(7.0))
                        .font(font)
                        .text_size(px(size_))
                        .line_height(px(13.5))
                        .text_color(label)
                        .child(app_data_wait.unwrap_or_default())
                        .into_any_element()
                }
                Row::Hint(h) => hint(
                    hint_text(model, theme.name, h),
                    h == Hint::Lightroom(Kind::Classic),
                    &theme,
                ),
                Row::Thumbnails => button_row(
                    figure_text(
                        None,
                        self.thumbnail_bytes
                            .map_or_else(|| "…".to_string(), byte_count),
                        Some("of 1 GB"),
                        &theme,
                    ),
                    render_outlined_button(
                        "settings-empty-thumbnails",
                        "Empty Thumbnail Cache",
                        !self.emptying && self.thumbnail_bytes.is_some_and(|b| b > 0),
                        None,
                        &theme,
                        cx,
                        |view: &mut SettingsView, _w, cx| view.empty_thumbnails(cx),
                    ),
                ),
                Row::AppData => {
                    let app_entity = self.app.clone();
                    button_row(
                        div().into_any_element(),
                        render_outlined_button(
                            "settings-remove-app-data",
                            "Remove All App Data and Quit…",
                            app_data_wait.is_none(),
                            None,
                            &theme,
                            cx,
                            move |_: &mut SettingsView, _window, cx| {
                                app_entity.update(cx, |app, cx| app.remove_app_data(cx));
                            },
                        ),
                    )
                }
                Row::Tick(title, tick) => {
                    let on = ticked(model, tick);
                    let group: SharedString = format!("settings-tick-{i}").into();
                    div()
                        .id(("settings-tick", i))
                        .group(group.clone())
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .h(px(ROW_HEIGHT))
                        .px(px(GUTTER))
                        .cursor_pointer()
                        .child(
                            row_label(title, false, &theme)
                                .flex_1()
                                .group_hover(group, move |s| s.text_color(paper)),
                        )
                        .child(render_tick_box(
                            format!("settings-box-{i}").into(),
                            on,
                            false,
                            &theme,
                            cx,
                            |_: &mut SettingsView, _, _, _| {},
                        ))
                        .on_click(cx.listener(move |view, _, _w, cx| {
                            view.change(cx, move |app, _| set_tick(&mut app.model, tick, !on))
                        }))
                        .into_any_element()
                }
                Row::List(title, List::NewPaper) if model.new_photo_film_is_slide() => {
                    // A slide is scanned, without a paper: struck through.
                    let name = model
                        .new_photo_paper_choices()
                        .into_iter()
                        .find(|(id, _)| *id == model.new_photo_stocks().1)
                        .map(|(_, n)| n)
                        .unwrap_or_default();
                    let (plain, accent) = (theme.tokens.plain, theme.accent);
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .h(px(ROW_HEIGHT))
                                .px(px(GUTTER))
                                .child(row_label(title, false, &theme).flex_1())
                                .child(
                                    div()
                                        .relative()
                                        .font(value_font.clone())
                                        .text_size(px(value_size))
                                        .text_color(dim)
                                        .child(name)
                                        .child(
                                            gpui::canvas(
                                                |_b, _w, _cx| {},
                                                move |b: Bounds<gpui::Pixels>, (), window, _cx| {
                                                    let r = Bounds {
                                                        origin: gpui::point(
                                                            b.origin.x,
                                                            b.origin.y + b.size.height * 0.5
                                                                - px(1.5),
                                                        ),
                                                        size: size(b.size.width, px(5.0)),
                                                    };
                                                    crate::marks_gpui::paint_pencil(
                                                        window, r, plain, 1.8, accent,
                                                    );
                                                },
                                            )
                                            .absolute()
                                            .inset_0(),
                                        ),
                                ),
                        )
                        .child(hint("not printed — scanning the film", false, &theme))
                        .into_any_element()
                }
                Row::List(title, list) => {
                    let (choices, chosen, enabled): (Vec<(String, String)>, String, bool) =
                        match list {
                            List::NewFilm => {
                                let films = model.new_photo_film_choices();
                                let any = !films.is_empty();
                                (films, model.new_photo_stocks().0, any)
                            }
                            List::NewPaper => {
                                let papers = model.new_photo_paper_choices();
                                let any = !papers.is_empty();
                                (papers, model.new_photo_stocks().1, any)
                            }
                            List::Fotufilm => (
                                FotufilmFilms::ALL
                                    .iter()
                                    .map(|f| (f.key().to_string(), f.title().to_string()))
                                    .collect(),
                                FotufilmFilms::from_key(&model.prefs.fotufilm_films)
                                    .key()
                                    .to_string(),
                                true,
                            ),
                            List::Sheet => (
                                ViewerSheet::ALL
                                    .iter()
                                    .map(|s| (s.key().to_string(), s.title().to_string()))
                                    .collect(),
                                crate::sheet::from_prefs(&model.prefs).key().to_string(),
                                true,
                            ),
                            List::Quality => (
                                QUALITIES
                                    .iter()
                                    .map(|(key, title)| (key.to_string(), title.to_string()))
                                    .collect(),
                                quality_key(model.prefs.preview_quality).to_string(),
                                true,
                            ),
                            List::FilmFormat => (
                                negs_app::state::FILM_FORMATS
                                    .iter()
                                    .map(|(name, mm)| (mm.to_string(), (*name).to_string()))
                                    .collect(),
                                model.prefs.new_photo_film_format.to_string(),
                                true,
                            ),
                            List::Spectral => (
                                SPECTRAL
                                    .iter()
                                    .map(|(key, title)| (key.to_string(), title.to_string()))
                                    .collect(),
                                model.prefs.new_photo_spectral.clone(),
                                true,
                            ),
                            List::RenderLook => (
                                OUTPUT_TONES
                                    .iter()
                                    .map(|(key, title)| (key.to_string(), title.to_string()))
                                    .collect(),
                                model.prefs.new_photo_render_look.clone(),
                                true,
                            ),
                        };
                    let shown_name = choices
                        .iter()
                        .find(|(id, _)| *id == chosen)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_else(|| "—".into());
                    let open = self.open == Some(list);
                    let group: SharedString = format!("settings-list-{i}").into();
                    // `ChoiceRow`: the label, then the value in the serif and ⌄.
                    let mut el = div().flex().flex_col().child(
                        div()
                            .id(("settings-list", i))
                            .group(group.clone())
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .h(px(ROW_HEIGHT))
                            .px(px(GUTTER))
                            .when(!enabled, |d| d.opacity(negs_app::theme::DISABLED_OPACITY))
                            .child(
                                row_label(title, open, &theme)
                                    .flex_1()
                                    .group_hover(group, move |s| s.text_color(paper)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .font(value_font.clone())
                                            .text_size(px(value_size))
                                            .text_color(paper)
                                            .map(crate::theme_gpui::one_line)
                                            .child(shown_name),
                                    )
                                    .child(crate::widgets::controls::render_caret(if open {
                                        paper
                                    } else {
                                        dim
                                    })),
                            )
                            .when(enabled, |d| {
                                d.cursor_pointer()
                                    .on_click(cx.listener(move |view, _, _w, cx| {
                                        view.open = if view.open == Some(list) {
                                            None
                                        } else {
                                            Some(list)
                                        };
                                        cx.notify();
                                    }))
                            }),
                    );
                    if open {
                        // The choices under the row, as a menu would list them.
                        let (option_font, option_size) = theme.serif_spec(14.0, 400.0, false);
                        let mut options = div()
                            .id(("settings-options", i))
                            .mx(px(GUTTER))
                            .mb(px(6.0))
                            .py(px(4.0))
                            .max_h(px(240.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(line)
                            .bg(hex(theme.tokens.hex.bg))
                            .shadow_md();
                        for (j, (id, name)) in choices.into_iter().enumerate() {
                            let on = id == chosen;
                            options = options.child(
                                div()
                                    .id(("settings-option", j))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .h(px(24.0))
                                    .px(px(10.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.subtle_hover))
                                    .child(
                                        div()
                                            .w(px(10.0))
                                            .text_size(px(11.0))
                                            .text_color(label)
                                            .child(if on { "✓" } else { "" }),
                                    )
                                    .child(
                                        div()
                                            .font(option_font.clone())
                                            .text_size(px(option_size))
                                            .text_color(if on { paper } else { label })
                                            .map(crate::theme_gpui::one_line)
                                            .child(name),
                                    )
                                    .on_click(cx.listener(move |view, _, _w, cx| {
                                        view.open = None;
                                        let id = id.clone();
                                        view.change(cx, move |app, cx| match list {
                                            List::NewFilm => app.model.set_new_photo_film(&id),
                                            List::NewPaper => app.model.set_new_photo_paper(&id),
                                            List::Fotufilm => app
                                                .model
                                                .set_fotufilm_films(FotufilmFilms::from_key(&id)),
                                            List::Sheet => {
                                                if let Some(sheet) = ViewerSheet::ALL
                                                    .into_iter()
                                                    .find(|s| s.key() == id)
                                                {
                                                    app.choose_sheet(sheet, cx);
                                                }
                                            }
                                            List::Quality => {
                                                app.model.set_preview_quality(quality_fraction(&id))
                                            }
                                            List::FilmFormat => {
                                                if let Ok(mm) = id.parse::<f64>() {
                                                    app.model.set_new_photo_film_format(mm);
                                                }
                                            }
                                            List::Spectral => app.model.set_new_photo_spectral(&id),
                                            List::RenderLook => {
                                                app.model.set_new_photo_render_look(&id)
                                            }
                                        });
                                    })),
                            );
                        }
                        el = el.child(options);
                    }
                    el.into_any_element()
                }
                Row::Updates if crate::updates::configured() => button_row(
                    crate::updates::last_check().map_or_else(
                        || div().into_any_element(),
                        |when| figure_text(Some("Last checked"), when, None, &theme),
                    ),
                    render_outlined_button(
                        "settings-check-updates",
                        "Check for Updates…",
                        true,
                        None,
                        &theme,
                        cx,
                        |_: &mut SettingsView, _w, _cx| crate::updates::check(true),
                    ),
                ),
                Row::Updates => div()
                    .flex()
                    .items_center()
                    .min_h(px(ROW_HEIGHT))
                    .px(px(GUTTER))
                    .child(row_label(
                        "Updates are not configured for this build.",
                        false,
                        &theme,
                    ))
                    .into_any_element(),
                Row::Lightroom(kind) => {
                    let bytes = self.sent[kind as usize];
                    let can =
                        !self.deleting && !model.batch_running() && bytes.is_some_and(|b| b > 0);
                    let lead = (shown_kinds.len() > 1).then(|| kind.title());
                    let title = if self.deleting {
                        "Deleting…"
                    } else if kind == Kind::Classic {
                        "Delete Copies…"
                    } else {
                        "Delete Sent Copies"
                    };
                    button_row(
                        figure_text(
                            lead,
                            bytes.map_or_else(|| "…".to_string(), byte_count),
                            Some("sent"),
                            &theme,
                        ),
                        render_outlined_button(
                            format!("settings-delete-sent-{i}"),
                            title,
                            can,
                            None,
                            &theme,
                            cx,
                            move |view: &mut SettingsView, window, cx| {
                                view.delete_sent(kind, window, cx)
                            },
                        ),
                    )
                }
                Row::Arrange => {
                    let tab = InspectorTab::from_title(app.model.prefs.tab());
                    button_row(
                        figure_text(None, "Tabs and sections".to_string(), None, &theme),
                        render_outlined_button(
                            "settings-arrange",
                            "Arrange…",
                            true,
                            None,
                            &theme,
                            cx,
                            move |view: &mut SettingsView, _w, cx| {
                                view.arranging = Some(tab);
                                cx.notify();
                            },
                        ),
                    )
                }
                Row::AiModel(index) => {
                    let specs = crate::mask_models::specs();
                    let spec = &specs[index];
                    let installed = crate::mask_models::is_installed(spec);
                    let downloading = self.model_downloading.as_deref() == Some(spec.key.as_str());
                    let status = if installed {
                        "Installed"
                    } else if downloading {
                        "Downloading…"
                    } else {
                        "Not installed"
                    };
                    let button_label = if installed {
                        "Installed"
                    } else if downloading {
                        "Downloading…"
                    } else {
                        "Download"
                    };
                    let dim_color = dim;
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .px(px(GUTTER))
                        .pb(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .min_h(px(ROW_HEIGHT))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex_1()
                                        .font(theme.ui_font(gpui::FontWeight::NORMAL))
                                        .text_size(px(12.0))
                                        .text_color(theme.label)
                                        .child(spec.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(if installed {
                                            theme.accent
                                        } else {
                                            dim_color
                                        })
                                        .child(status),
                                )
                                .child(render_outlined_button(
                                    SharedString::from(format!("settings-download-{index}")),
                                    button_label,
                                    !installed && !downloading && self.model_downloading.is_none(),
                                    None,
                                    &theme,
                                    cx,
                                    move |view: &mut SettingsView, _w, cx| {
                                        view.start_model_download(index, cx)
                                    },
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(dim_color)
                                .child(format!(
                                    "{} · {} · {}",
                                    spec.file,
                                    byte_count(spec.bytes),
                                    spec.license
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(dim_color)
                                .child(format!(
                                    "SHA-256 {}… · {}",
                                    &spec.sha256[..12.min(spec.sha256.len())],
                                    spec.source
                                )),
                        )
                        .into_any_element()
                }
                Row::Themes => {
                    // Three to a row, the chosen one ringed in the pencil.
                    let mut grid = div()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .px(px(GUTTER))
                        .pt(px(12.0))
                        .pb(px(8.0));
                    for row_names in ThemeName::ALL.chunks(3) {
                        let mut line_el = div().flex().items_start().gap(px(12.0));
                        for name in row_names {
                            let name = *name;
                            let t = crate::theme_gpui::GpuiTheme::from_name(name);
                            let on = name == theme.name;
                            let (name_font, name_size) =
                                theme.serif_spec(14.0, if on { 700.0 } else { 400.0 }, false);
                            let group: SharedString =
                                format!("settings-theme-{}", name.key()).into();
                            let (plain, accent) = (theme.tokens.plain, theme.accent);
                            line_el = line_el.child(
                                div()
                                    .id(group.clone())
                                    .group(group.clone())
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(7.0))
                                    .cursor_pointer()
                                    .tooltip(crate::tooltip::tip(theme_hint(name), &theme))
                                    .child(div().relative().child(theme_miniature(&t)).when(on, |d| {
                                        d.child(
                                            gpui::canvas(
                                                |_b, _w, _cx| {},
                                                move |b: Bounds<gpui::Pixels>, (), window, _cx| {
                                                    crate::marks_gpui::paint_ring(window, b, negs_marks::Radii::BOX, -1.0, plain, accent);
                                                },
                                            )
                                            .absolute()
                                            .left(px(-7.0))
                                            .right(px(-7.0))
                                            .top(px(-6.0))
                                            .bottom(px(-6.0)),
                                        )
                                    }))
                                    .child(
                                        div()
                                            .font(name_font)
                                            .text_size(px(name_size))
                                            // Use line spacing below GPUI's 1.618.
                                            .line_height(px(name_size * 1.25))
                                            .text_color(if on { paper } else { dim })
                                            .when(!on, |d| d.group_hover(group, move |s| s.text_color(label)))
                                            .child(name.title()),
                                    )
                                    .on_click(cx.listener(move |view, _, _w, cx| view.change(cx, move |app, cx| app.set_theme(name, cx)))),
                            );
                        }
                        for _ in row_names.len()..3 {
                            line_el = line_el.child(div().flex_1());
                        }
                        grid = grid.child(line_el);
                    }
                    grid.into_any_element()
                }
            };
            page = page.child(el);
        }
        if let Some(status) = &self.model_status {
            page = page.child(
                div()
                    .w_full()
                    .px(px(GUTTER))
                    .pb(px(10.0))
                    .text_size(px(12.0))
                    .text_color(theme.label)
                    .child(status.clone()),
            );
        }
        if in_section {
            page = page.child(ink_rule(&theme));
        }

        div()
            .id("settings-root")
            .track_focus(&self.focus)
            .key_context("Settings")
            .on_key_down(cx.listener(|view, e: &KeyDownEvent, _window, cx| {
                if e.keystroke.key == "escape" {
                    if view.arranging.take().is_none() && view.open.take().is_none() {
                        let app = view.app.clone();
                        app.update(cx, |app, cx| close(app, cx));
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .w(px(WIDTH))
            .h(px(640.0))
            .max_h_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.panel)
            .text_color(paper)
            .font_family(theme.ui_family.clone())
            .child(band)
            .child(tabs)
            .child(
                div()
                    .id("settings-body")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
            .children(sheet)
    }
}

/// Moves one tab up or down in the inspector's saved order
/// (`inspectorTabOrder`).
fn step_tab(model: &mut negs_app::model::Model, index: usize, offset: isize) {
    let mut tabs = inspector_view::tab_order(&model.prefs.inspector_tab_order);
    let Some(target) = index
        .checked_add_signed(offset)
        .filter(|target| *target < tabs.len())
    else {
        return;
    };
    tabs.swap(index, target);
    model.prefs.inspector_tab_order = tabs
        .iter()
        .map(|tab| tab.title())
        .collect::<Vec<_>>()
        .join(",");
    model.prefs.save();
    model.dirty |= negs_app::model::dirty::STRUCTURE | negs_app::model::dirty::INSPECTOR;
}

/// Moves one section up or down in its tab's saved order
/// (`inspectorBlockOrder`); the other tabs' entries stay.
fn step_block(model: &mut negs_app::model::Model, tab: InspectorTab, index: usize, offset: isize) {
    let mut blocks = inspector_view::blocks(
        &model.prefs.inspector_block_order,
        tab,
        inspector_view::rows(),
    );
    let Some(target) = index
        .checked_add_signed(offset)
        .filter(|target| *target < blocks.len())
    else {
        return;
    };
    blocks.swap(index, target);
    let stored = inspector_view::storing(&blocks, tab, &model.prefs.inspector_block_order);
    model.prefs.inspector_block_order = stored;
    model.prefs.save();
    model.dirty |= negs_app::model::dirty::STRUCTURE | negs_app::model::dirty::INSPECTOR;
}

fn panel_default_tab(section: Section) -> InspectorTab {
    match section {
        Section::Light => InspectorTab::Light,
        Section::Scan => InspectorTab::Color,
        Section::Camera | Section::Film | Section::Print => InspectorTab::Film,
    }
}

/// One item in the Arrange… lists: its name and a step up or down
/// (`OrderRow`).
fn order_row(
    theme: &crate::theme_gpui::GpuiTheme,
    key: &str,
    title: &'static str,
    index: usize,
    count: usize,
    cx: &mut Context<SettingsView>,
    up: impl Fn(&mut SettingsView, &mut Context<SettingsView>) + 'static,
    down: impl Fn(&mut SettingsView, &mut Context<SettingsView>) + 'static,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(ROW_HEIGHT))
        .px(px(GUTTER))
        .child(row_label(title, false, theme).flex_1())
        .child(order_step(
            theme,
            format!("arrange-up-{key}"),
            "▴",
            format!("Move {title} up"),
            index > 0,
            cx,
            up,
        ))
        .child(order_step(
            theme,
            format!("arrange-down-{key}"),
            "▾",
            format!("Move {title} down"),
            index + 1 < count,
            cx,
            down,
        ))
        .into_any_element()
}

/// A step button in the Arrange… lists; dimmed, and inert, at the ends.
fn order_step(
    theme: &crate::theme_gpui::GpuiTheme,
    id: String,
    glyph: &'static str,
    help: String,
    enabled: bool,
    cx: &mut Context<SettingsView>,
    action: impl Fn(&mut SettingsView, &mut Context<SettingsView>) + 'static,
) -> AnyElement {
    let hover = theme.subtle_hover;
    div()
        .id(SharedString::from(id))
        .w(px(22.0))
        .h(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .text_color(if enabled {
            theme.label
        } else {
            theme.dim.opacity(0.4)
        })
        .tooltip(crate::tooltip::tip(help, theme))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |view, _, _w, cx| action(view, cx)))
        })
        .child(glyph)
        .into_any_element()
}

/// Opens Settings over the app, or brings it forward.
pub fn open(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    if app.settings_window.is_some() {
        app.settings_focus_pending = true;
        cx.notify();
        return;
    }
    let app_entity = cx.entity();
    let view = cx.new(|cx| SettingsView::new(app_entity, cx));
    app.settings_window = Some(view);
    app.settings_focus_pending = true;
    cx.notify();
}

/// Close Settings and return focus to the app.
pub fn close(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    app.settings_window = None;
    app.settings_focus_pending = false;
    cx.notify();
}

/// Escape closes an open list, then Settings itself.
pub fn escape(app: &mut NegsApp, cx: &mut Context<NegsApp>) {
    let Some(view) = app.settings_window.clone() else {
        return;
    };
    let consumed = view.update(cx, |view, cx| {
        let consumed = view.arranging.take().is_some() || view.open.take().is_some();
        if consumed {
            cx.notify();
        }
        consumed
    });
    if !consumed {
        close(app, cx);
    }
}

/// The floating Settings card over the whole app; it blocks clicks behind it.
pub fn render(
    app: &mut NegsApp,
    window: &mut Window,
    cx: &mut Context<NegsApp>,
) -> Option<AnyElement> {
    let view = app.settings_window.clone()?;
    let theme = app.theme.clone();
    let (dim_hex, dim_alpha) = theme.tokens.dimming();
    Some(
        div()
            .id("settings-cover")
            .absolute()
            .top(px(crate::titlebar::TITLEBAR_HEIGHT))
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .p(px(26.0))
            .bg(crate::theme_gpui::hex_alpha(dim_hex, dim_alpha))
            .occlude()
            // It takes the clicks meant for what's under it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("settings-card")
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(theme.line)
                    .overflow_hidden()
                    .shadow(vec![
                        gpui::BoxShadow {
                            inset: false,
                            color: gpui::hsla(0.0, 0.0, 0.0, 0.7 * theme.tokens.shadow_strength()),
                            offset: gpui::point(px(0.0), px(18.0)),
                            blur_radius: px(50.0),
                            spread_radius: px(0.0),
                        },
                        gpui::BoxShadow {
                            inset: false,
                            color: gpui::hsla(0.0, 0.0, 0.0, 0.5 * theme.tokens.shadow_strength()),
                            offset: gpui::point(px(0.0), px(3.0)),
                            blur_radius: px(10.0),
                            spread_radius: px(0.0),
                        },
                    ])
                    .child(view),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_hold_the_windows_apps_sections() {
        let sections = |tab| {
            rows(tab)
                .into_iter()
                .filter_map(|r| {
                    if let Row::Section(s) = r {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            sections(Tab::Photographs),
            ["Films", "Changing film", "RAW + JPEG", "Edits"]
        );
        assert_eq!(sections(Tab::Defaults), ["New photographs"]);
        assert_eq!(sections(Tab::Speed), ["Previews", "Export"]);
        assert_eq!(
            sections(Tab::Upkeep),
            ["Updates", "Thumbnails", "Lightroom", "App data"]
        );
        assert_eq!(sections(Tab::Look), ["Theme", "Viewer", "Inspector"]);
        assert_eq!(Tab::parse("Look"), Tab::Look);
        assert_eq!(Tab::parse("nonsense"), Tab::Photographs);
    }

    /// Reads only: the setters save the preferences, and `negs-app`'s
    /// test-profile guard isn't compiled into this crate's tests.
    #[test]
    fn speed_offers_fast_grain_with_an_accuracy_note() {
        let rows = rows(Tab::Speed);
        assert!(
            rows.iter()
                .any(|row| matches!(row, Row::Tick(_, Tick::FastGrain)))
        );
        assert!(rows.iter().any(|row| matches!(row, Row::Hint(Hint::Text(text)) if text.contains("Reference always uses exact grain"))));
    }

    #[test]
    fn ticks_read_the_preferences() {
        let mut prefs = negs_app::session::Preferences::default();
        prefs.match_new_photos = true;
        prefs.low_memory_export = false;
        prefs.fast_grain = true;
        prefs.show_negs_built_films = true;
        let model = negs_app::model::Model::new(prefs);
        assert!(ticked(&model, Tick::MatchNew));
        assert!(!ticked(&model, Tick::LowMemory));
        assert!(ticked(&model, Tick::FastGrain));
        assert!(ticked(&model, Tick::NegsBuilt));
    }

    #[test]
    fn sizes_read_as_the_mac_writes_them() {
        assert_eq!(byte_count(0), "Zero KB");
        assert_eq!(byte_count(512), "512 bytes");
        assert_eq!(byte_count(4_900_000), "4.9 MB");
        assert_eq!(byte_count(1_200_000_000), "1.2 GB");
    }
}
