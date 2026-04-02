//! File info panel: displays compact metadata about the selected MKV file.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

use yororen_ui::component::label;
use yororen_ui::i18n::Translate;
use yororen_ui::theme::ActiveTheme;

use crate::state::AppState;

pub struct FileInfoPanel;

impl FileInfoPanel {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let selected_idx = *state.selected_file_index.lock().unwrap();
        let files = state.mkv_files.lock().unwrap();

        let mut info_parts: Vec<String> = Vec::new();
        if let Some(idx) = selected_idx {
            if let Some(file) = files.get(idx) {
                let si = &file.segment_info;
                info_parts.push(file.filename.clone());
                if !si.duration.is_empty() {
                    info_parts.push(crate::i18n::t_args(cx, "label.duration", &[("value", &si.duration)]));
                }
                if !si.writing_app.is_empty() {
                    info_parts.push(si.writing_app.clone());
                }
                if !si.muxing_app.is_empty() {
                    info_parts.push(si.muxing_app.clone());
                }
                if !si.date.is_empty() {
                    info_parts.push(si.date.clone());
                }
            }
        } else {
            info_parts.push(cx.t("status.no_file_selected").to_string());
        }
        drop(files);

        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .items_center()
            .flex_shrink_0()
            .mx(px(12.))
            .px(px(8.))
            .py(px(2.))
            .bg(theme.surface.raised)
            .border_1()
            .border_color(theme.border.default)
            .rounded_md()
            .child(label(cx.t("label.info")).strong(true))
            .children(
                info_parts.into_iter().map(|part| {
                    label(&part).muted(true).text_xs().into_any_element()
                })
            )
            .into_any_element()
    }
}
