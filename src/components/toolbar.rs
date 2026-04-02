//! Top toolbar: MKVToolNix path configuration.

use gpui::{AnyElement, IntoElement, ParentElement, PathPromptOptions, SharedString, Styled, div, px};

use yororen_ui::component::{button, label, text_input};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::ActiveTheme;

use crate::state::{AppState, notify_app};

pub struct Toolbar;

impl Toolbar {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let mkvtoolnix_path = state.mkvtoolnix_path.lock().unwrap().clone();

        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(4.))
            .bg(theme.surface.raised)
            .border_b_1()
            .border_color(theme.border.default)
            .child(
                label(cx.t("label.mkvtoolnix"))
                    .strong(true)
            )
            .child(
                div()
                    .flex_grow()
                    .child(
                        text_input("mkvtoolnix-path")
                            .content(mkvtoolnix_path)
                            .placeholder(cx.t("placeholder.mkvtoolnix_path"))
                            .on_change(|text: SharedString, _window: &mut gpui::Window, cx: &mut gpui::App| {
                                let state = cx.global::<AppState>();
                                *state.mkvtoolnix_path.lock().unwrap() = text.to_string();
                            })
                    )
            )
            .child(
                button("btn-browse-mkvtoolnix")
                    .child(cx.t("button.browse").to_string())
                    .on_click(|_ev, _window, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions {
                            files: false,
                            directories: true,
                            multiple: false,
                            prompt: None,
                        });
                        cx.spawn(async move |cx: &mut gpui::AsyncApp| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                if let Some(path) = paths.first() {
                                    let _ = cx.update(|cx| {
                                        let state = cx.global::<AppState>();
                                        *state.mkvtoolnix_path.lock().unwrap() = path.to_string_lossy().to_string();
                                        notify_app(cx);
                                    });
                                }
                            }
                        }).detach();
                    })
            )
            .into_any_element()
    }
}
