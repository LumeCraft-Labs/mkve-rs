//! Input files panel: custom compact tree view showing loaded MKV files and their tracks.

use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, PathPromptOptions, StatefulInteractiveElement, Styled, div, px};
use gpui::prelude::FluentBuilder;

use yororen_ui::component::{button, checkbox, disclosure, label};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::{ActionVariantKind, ActiveTheme};

use crate::model::*;
use crate::state::{AppState, notify_app};

pub struct InputFilesPanel;

impl InputFilesPanel {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let files = state.mkv_files.lock().unwrap();
        let checked = state.checked_items.lock().unwrap();
        let expanded = state.expanded_files.lock().unwrap();

        let has_files = !files.is_empty();

        // Build custom compact tree rows
        let mut rows: Vec<AnyElement> = Vec::new();
        for (fi, file) in files.iter().enumerate() {
            let is_expanded = expanded.contains(&fi);
            let all_checked = !file.segments.is_empty()
                && file.segments.iter().enumerate()
                    .all(|(si, _)| checked.contains(&format!("{}:{}", fi, si)));
            let some_checked = file.segments.iter().enumerate()
                .any(|(si, _)| checked.contains(&format!("{}:{}", fi, si)));

            // File row
            let hover_bg = theme.surface.hover;
            let selected_idx = *state.selected_file_index.lock().unwrap();
            let is_selected = selected_idx == Some(fi);

            rows.push(
                div()
                    .id(format!("file-row-{}", fi))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .pl(px(4.))
                    .pr(px(8.))
                    .h(px(22.))
                    .when(is_selected, |this| this.bg(theme.action.neutral.active_bg))
                    .when(!is_selected, |this| this.hover(|s| s.bg(hover_bg)))
                    // Disclosure arrow — clicking toggles expand/collapse
                    .child(
                        div()
                            .id(format!("disc-click-{}", fi))
                            .cursor_pointer()
                            .child(
                                disclosure(format!("disc-{}", fi))
                                    .expanded(is_expanded)
                                    .size(px(14.))
                            )
                            .on_click(move |_ev, _window, cx| {
                                let state = cx.global::<AppState>();
                                let mut exp = state.expanded_files.lock().unwrap();
                                if exp.contains(&fi) { exp.remove(&fi); } else { exp.insert(fi); }
                                drop(exp);
                                notify_app(cx);
                            })
                    )
                    // Checkbox — only toggles check state
                    .child(
                        checkbox(format!("fchk-{}", fi))
                            .checked(all_checked)
                            .on_toggle({
                                let some_checked = some_checked;
                                move |new_val, _ev, _window, cx| {
                                    let state = cx.global::<AppState>();
                                    let files = state.mkv_files.lock().unwrap();
                                    let mut ck = state.checked_items.lock().unwrap();
                                    if let Some(f) = files.get(fi) {
                                        let should_check = if some_checked && !all_checked { true } else { new_val };
                                        for si in 0..f.segments.len() {
                                            let key = format!("{}:{}", fi, si);
                                            if should_check { ck.insert(key); } else { ck.remove(&key); }
                                        }
                                    }
                                    drop(ck);
                                    drop(files);
                                    notify_app(cx);
                                }
                            })
                    )
                    // File name label — clicking selects file
                    .child(
                        div()
                            .id(format!("fname-{}", fi))
                            .flex_grow()
                            .cursor_pointer()
                            .text_sm()
                            .child(format!("📁 {}", file.filename))
                            .on_click(move |_ev, _window, cx| {
                                let state = cx.global::<AppState>();
                                *state.selected_file_index.lock().unwrap() = Some(fi);
                                notify_app(cx);
                            })
                    )
                    .into_any_element()
            );

            // Child segment rows (only if expanded)
            if is_expanded {
                for (si, seg) in file.segments.iter().enumerate() {
                    let is_seg_checked = checked.contains(&format!("{}:{}", fi, si));
                    let icon = match seg {
                        MkvSegment::Track(t) => match t.track_type {
                            TrackType::Video => "🎬 ",
                            TrackType::Audio => "🔊 ",
                            TrackType::Subtitles => "💬 ",
                        },
                        MkvSegment::Chapter(_) => "📑 ",
                        MkvSegment::Attachment(_) => "📎 ",
                    };
                    rows.push(
                        div()
                            .id(format!("seg-row-{}-{}", fi, si))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .pl(px(28.))
                            .pr(px(8.))
                            .h(px(20.))
                            .cursor_pointer()
                            .hover(|s| s.bg(hover_bg))
                            .child(
                                checkbox(format!("schk-{}-{}", fi, si))
                                    .checked(is_seg_checked)
                                    .on_toggle(move |new_val, _ev, _window, cx| {
                                        let state = cx.global::<AppState>();
                                        let mut ck = state.checked_items.lock().unwrap();
                                        let key = format!("{}:{}", fi, si);
                                        if new_val { ck.insert(key); } else { ck.remove(&key); }
                                        drop(ck);
                                        notify_app(cx);
                                    })
                            )
                            .child(
                                div().text_xs().truncate().child(format!("{}{}", icon, seg.display_text(cx)))
                            )
                            .on_click(move |_ev, _window, cx| {
                                let state = cx.global::<AppState>();
                                *state.selected_file_index.lock().unwrap() = Some(fi);
                                notify_app(cx);
                            })
                            .into_any_element()
                    );
                }
            }
        }
        drop(files);
        drop(checked);
        drop(expanded);

        div()
            .flex()
            .flex_col()
            .flex_grow()
            .min_h(px(0.))
            .bg(theme.surface.base)
            .border_1()
            .border_color(theme.border.default)
            .rounded_md()
            .mx(px(12.))
            .child(
                // Header bar
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.))
                    .py(px(4.))
                    .bg(theme.surface.raised)
                    .border_b_1()
                    .border_color(theme.border.default)
                    .child(label(cx.t("label.input_files")).strong(true))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .child(
                                button("btn-add-file")
                                    .variant(ActionVariantKind::Primary)
                                    .child(cx.t("button.add_file").to_string())
                                    .on_click(|_ev, _window, cx| {
                                        add_mkv_file(cx);
                                    })
                            )
                            .child(
                                button("btn-remove")
                                    .child(cx.t("button.remove").to_string())
                                    .on_click(|_ev, _window, cx| {
                                        remove_selected(cx);
                                    })
                            )
                            .child(
                                button("btn-check-all")
                                    .child(cx.t("button.check_all").to_string())
                                    .on_click(|_ev, _window, cx| {
                                        check_all(cx, true);
                                    })
                            )
                            .child(
                                button("btn-uncheck-all")
                                    .child(cx.t("button.uncheck_all").to_string())
                                    .on_click(|_ev, _window, cx| {
                                        check_all(cx, false);
                                    })
                            )
                            .child(
                                button("btn-remove-all")
                                    .child(cx.t("button.remove_all").to_string())
                                    .on_click(|_ev, _window, cx| {
                                        let state = cx.global::<AppState>();
                                        state.mkv_files.lock().unwrap().clear();
                                        state.checked_items.lock().unwrap().clear();
                                        state.expanded_files.lock().unwrap().clear();
                                        *state.selected_file_index.lock().unwrap() = None;
                                        notify_app(cx);
                                    })
                            )
                    )
            )
            .child(
                // Tree view area — custom compact tree with scrolling
                div()
                    .id("input-tree-scroll")
                    .flex_grow()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p(px(2.))
                    .when(!has_files, |this: gpui::Stateful<gpui::Div>| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .py(px(40.))
                                .child(
                                    label(cx.t("hint.drop_files"))
                                        .muted(true)
                                )
                        )
                    })
                    .when(has_files, |this: gpui::Stateful<gpui::Div>| {
                        this.children(rows)
                    })
            )
            .into_any_element()
    }
}

/// Open file dialog and add MKV file.
fn add_mkv_file(cx: &mut gpui::App) {
    let state = cx.global::<AppState>();
    let mkvtoolnix_path = state.mkvtoolnix_path.lock().unwrap().clone();

    if mkvtoolnix_path.is_empty() {
        *state.status_message.lock().unwrap() =
            crate::i18n::t_args(cx, "status.set_mkvtoolnix_first", &[]);
        notify_app(cx);
        return;
    }

    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });

    cx.spawn(async move |cx: &mut gpui::AsyncApp| {
        if let Ok(Ok(Some(paths))) = rx.await {
            let _ = cx.update(|cx| {
                for path in paths {
                    crate::app::load_mkv_file(cx, path);
                }
            });
        }
    }).detach();
}

/// Check or uncheck all segments in all files.
fn check_all(cx: &mut gpui::App, check: bool) {
    let state = cx.global::<AppState>();
    let mut checked = state.checked_items.lock().unwrap();
    let files = state.mkv_files.lock().unwrap();

    if check {
        for (fi, file) in files.iter().enumerate() {
            for (si, _) in file.segments.iter().enumerate() {
                checked.insert(format!("{}:{}", fi, si));
            }
        }
    } else {
        checked.clear();
    }
    drop(checked);
    drop(files);
    notify_app(cx);
}

/// Remove the currently selected file from the list.
fn remove_selected(cx: &mut gpui::App) {
    let state = cx.global::<AppState>();
    let selected = *state.selected_file_index.lock().unwrap();
    let Some(idx) = selected else {
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.no_file_selected", &[]);
        notify_app(cx);
        return;
    };

    let mut files = state.mkv_files.lock().unwrap();
    if idx >= files.len() {
        drop(files);
        *state.selected_file_index.lock().unwrap() = None;
        notify_app(cx);
        return;
    }
    files.remove(idx);
    let file_count = files.len();
    drop(files);

    // Rebuild checked_items: remove entries for the deleted file and re-index
    let mut checked = state.checked_items.lock().unwrap();
    let old_checked: std::collections::HashSet<String> = checked.drain().collect();
    for key in &old_checked {
        if let Some((fi_str, si_str)) = key.split_once(':') {
            if let (Ok(fi), Ok(si)) = (fi_str.parse::<usize>(), si_str.parse::<usize>()) {
                if fi < idx {
                    checked.insert(format!("{}:{}", fi, si));
                } else if fi > idx {
                    checked.insert(format!("{}:{}", fi - 1, si));
                }
                // fi == idx → skip (removed file)
            }
        }
    }
    drop(checked);

    // Rebuild expanded_files: remove entry for deleted file and re-index
    let mut exp = state.expanded_files.lock().unwrap();
    let old_exp: std::collections::HashSet<usize> = exp.drain().collect();
    for fi in old_exp {
        if fi < idx {
            exp.insert(fi);
        } else if fi > idx {
            exp.insert(fi - 1);
        }
    }
    drop(exp);

    // Adjust selected index
    if file_count == 0 {
        *state.selected_file_index.lock().unwrap() = None;
    } else if idx >= file_count {
        *state.selected_file_index.lock().unwrap() = Some(file_count - 1);
    }

    notify_app(cx);
}
