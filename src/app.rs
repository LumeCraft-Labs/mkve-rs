//! Main application view composing all panels.

use std::path::PathBuf;

use gpui::{Context, ExternalPaths, InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};

use yororen_ui::component::{button, label, text_input};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::{ActionVariantKind, ActiveTheme};

use crate::components::action_bar::ActionBar;
use crate::components::file_info_panel::FileInfoPanel;
use crate::components::input_files_panel::InputFilesPanel;
use crate::components::output_dir_panel::OutputDirPanel;
use crate::components::status_bar::StatusBar;
use crate::components::toolbar::Toolbar;
use crate::mkvtoolnix;
use crate::state::{AppState, notify_app};

pub struct MkveApp;

impl MkveApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // Store entity ID so components can trigger re-renders
        let entity_id = cx.entity().entity_id();
        let state = cx.global::<AppState>();
        *state.notify_entity.lock().unwrap() = Some(entity_id);
        Self
    }
}

impl Render for MkveApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let app: &gpui::App = cx;
        let _state = cx.global::<AppState>();

        div()
            .id("app-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface.base)
            .text_color(theme.content.primary)
            .on_drop(|paths: &ExternalPaths, _window: &mut Window, cx: &mut gpui::App| {
                for path in paths.paths() {
                    load_mkv_file(cx, path.clone());
                }
            })
            // Section 1: MKVToolNix path toolbar
            .child(Toolbar::render(app))
            // Section 2: Action bar (extract mode, chapter format, extract button)
            .child(
                div()
                    .py(px(2.))
                    .flex_shrink_0()
                    .child(ActionBar::render(app))
            )
            // Quick add file input
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(4.))
                    .child(label(cx.t("label.add_mkv")))
                    .child(
                        div()
                            .flex_grow()
                            .child(
                                text_input("add-file-path")
                                    .placeholder(cx.t("placeholder.add_file_path"))
                                    .on_change(|text: SharedString, _window: &mut Window, cx: &mut gpui::App| {
                                        let state = cx.global::<AppState>();
                                        *state.add_file_input.lock().unwrap() = text.to_string();
                                    })
                            )
                    )
                    .child(
                        button("btn-add-by-path")
                            .variant(ActionVariantKind::Primary)
                            .child(cx.t("button.add").to_string())
                            .on_click(|_ev, _window, cx| {
                                load_file_from_input(cx);
                            })
                    )
            )
            // Section 2: Input files tree (takes flexible space)
            .child(InputFilesPanel::render(app))
            // Section 3: Selected file info
            .child(
                div()
                    .py(px(2.))
                    .flex_shrink_0()
                    .child(FileInfoPanel::render(app))
            )
            // Section 4: Output directory
            .child(
                div()
                    .py(px(2.))
                    .flex_shrink_0()
                    .child(OutputDirPanel::render(app))
            )
            // Status bar at bottom
            .child(StatusBar::render(app))
    }
}

/// Load an MKV file from the text input field.
fn load_file_from_input(cx: &mut gpui::App) {
    let file_path_str = {
        let state = cx.global::<AppState>();
        state.add_file_input.lock().unwrap().clone()
    };

    if file_path_str.trim().is_empty() {
        let state = cx.global::<AppState>();
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.enter_file_path", &[]);
        notify_app(cx);
        return;
    }

    let file_path = PathBuf::from(file_path_str.trim());
    if !file_path.exists() {
        let state = cx.global::<AppState>();
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.file_not_found", &[("path", &file_path.display().to_string())]);
        notify_app(cx);
        return;
    }

    load_mkv_file(cx, file_path);
}

/// Load an MKV file by path and add it to the file list (async, non-blocking).
pub fn load_mkv_file(cx: &mut gpui::App, file_path: PathBuf) {
    let mkvtoolnix_path = {
        let state = cx.global::<AppState>();
        state.mkvtoolnix_path.lock().unwrap().clone()
    };

    if mkvtoolnix_path.is_empty() {
        let state = cx.global::<AppState>();
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.mkvtoolnix_not_set", &[]);
        notify_app(cx);
        return;
    }

    {
        let state = cx.global::<AppState>();
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.loading_file", &[("path", &file_path.display().to_string())]);
    }
    notify_app(cx);

    let mkvtoolnix = PathBuf::from(&mkvtoolnix_path);
    let executor = cx.background_executor().clone();

    cx.spawn(async move |cx: &mut gpui::AsyncApp| {
        let result = executor.spawn(async move {
            mkvtoolnix::identify_file(&mkvtoolnix, &file_path)
        }).await;

        let _ = cx.update(|cx| {
            match result {
                Ok(mkv_file) => {
                    let name = mkv_file.filename.clone();
                    let state = cx.global::<AppState>();
                    let fi = state.mkv_files.lock().unwrap().len();
                    let seg_count = mkv_file.segments.len();
                    state.mkv_files.lock().unwrap().push(mkv_file);
                    // Auto-check all segments of the newly added file
                    let mut checked = state.checked_items.lock().unwrap();
                    for si in 0..seg_count {
                        checked.insert(format!("{}:{}", fi, si));
                    }
                    drop(checked);
                    // Auto-expand the newly added file
                    state.expanded_files.lock().unwrap().insert(fi);
                    *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.loaded_file", &[("name", &name)]);
                }
                Err(e) => {
                    let state = cx.global::<AppState>();
                    *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.error", &[("msg", &e)]);
                }
            }
            notify_app(cx);
        });
    }).detach();
}
