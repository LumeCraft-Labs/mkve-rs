//! Output directory panel.

use gpui::{AnyElement, IntoElement, ParentElement, PathPromptOptions, SharedString, Styled, div, px};

use yororen_ui::component::{button, checkbox, label, text_input};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::ActiveTheme;

use crate::state::{AppState, notify_app};

pub struct OutputDirPanel;

impl OutputDirPanel {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let output_dir = state.output_dir.lock().unwrap().clone();
        let use_source = *state.use_source_dir.lock().unwrap();

        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(4.))
            .bg(theme.surface.raised)
            .border_1()
            .border_color(theme.border.default)
            .rounded_md()
            .mx(px(12.))
            .child(label(cx.t("label.output")).strong(true))
            .child(
                div()
                    .flex_grow()
                    .child(
                        text_input("output-dir")
                            .content(output_dir)
                            .placeholder(cx.t("placeholder.output_dir"))
                            .disabled(use_source)
                            .on_change(|text: SharedString, _window: &mut gpui::Window, cx: &mut gpui::App| {
                                let state = cx.global::<AppState>();
                                *state.output_dir.lock().unwrap() = text.to_string();
                            })
                    )
            )
            .child(
                button("btn-browse-output")
                    .child(cx.t("button.browse").to_string())
                    .disabled(use_source)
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
                                        *state.output_dir.lock().unwrap() = path.to_string_lossy().to_string();
                                        notify_app(cx);
                                    });
                                }
                            }
                        }).detach();
                    })
            )
            .child(
                checkbox("chk-use-source")
                    .checked(use_source)
                    .on_toggle(|_state: bool, _ev: Option<&gpui::ClickEvent>, _window: &mut gpui::Window, cx: &mut gpui::App| {
                        let state = cx.global::<AppState>();
                        let mut val = state.use_source_dir.lock().unwrap();
                        *val = !*val;
                        drop(val);
                        notify_app(cx);
                    })
            )
            .child(label(cx.t("label.use_source")))
            .into_any_element()
    }
}
