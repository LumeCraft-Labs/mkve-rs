//! Status bar: progress bar, status message, log button.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};
use gpui::prelude::FluentBuilder;

use yororen_ui::component::{label, progress_bar};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::ActiveTheme;

use crate::state::AppState;

pub struct StatusBar;

impl StatusBar {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let progress = *state.progress.lock().unwrap();
        let status_msg = state.status_message.lock().unwrap().clone();
        let is_extracting = *state.is_extracting.lock().unwrap();

        let display_msg = if status_msg.is_empty() {
            cx.t("status.ready").to_string()
        } else {
            status_msg
        };

        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .bg(theme.surface.sunken)
            .border_t_1()
            .border_color(theme.border.default)
            .child(
                label(&display_msg).muted(true)
            )
            .child(
                div().flex_grow() // spacer
            )
            .when(is_extracting || progress > 0, |this: gpui::Div| {
                this.child(
                    div()
                        .w(px(200.))
                        .child(
                            progress_bar()
                                .value(progress as f32 / 100.0)
                        )
                )
                .child(
                    label(&format!("{}%", progress)).muted(true)
                )
            })
            .into_any_element()
    }
}
