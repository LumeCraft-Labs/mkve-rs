//! Action bar: extraction mode, chapter format, and extract button.

use gpui::{AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use gpui::prelude::FluentBuilder;

use std::sync::Arc;

use yororen_ui::component::{button, label};
use yororen_ui::i18n::Translate;
use yororen_ui::theme::{ActionVariantKind, ActiveTheme};

use crate::model::*;
use crate::state::{AppState, notify_app};

pub struct ActionBar;

impl ActionBar {
    pub fn render(cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let state = cx.global::<AppState>();
        let extraction_mode = *state.extraction_mode.lock().unwrap();
        let chapter_type = *state.chapter_type.lock().unwrap();
        let is_extracting = *state.is_extracting.lock().unwrap();
        let chapter_open = *state.chapter_menu_open.lock().unwrap();
        let extract_open = *state.extract_menu_open.lock().unwrap();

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
            // Chapter dropdown
            .child(label(cx.t("label.chapter")).strong(true))
            .child(
                custom_dropdown(
                    "chapter",
                    &chapter_type.label(cx),
                    chapter_open,
                    ChapterType::all().iter().map(|c| (c.i18n_key().to_string(), c.label(cx))).collect(),
                    move |key, cx| {
                        let state = cx.global::<AppState>();
                        let ct = match key {
                            "chapter_type.ogm" => ChapterType::Ogm,
                            "chapter_type.cue" => ChapterType::Cue,
                            _ => ChapterType::Xml,
                        };
                        *state.chapter_type.lock().unwrap() = ct;
                        *state.chapter_menu_open.lock().unwrap() = false;
                        notify_app(cx);
                    },
                    |cx| {
                        let state = cx.global::<AppState>();
                        {
                            let mut open = state.chapter_menu_open.lock().unwrap();
                            *open = !*open;
                        }
                        *state.extract_menu_open.lock().unwrap() = false;
                        notify_app(cx);
                    },
                    cx,
                )
            )
            // Extract dropdown
            .child(label(cx.t("label.extract")).strong(true))
            .child(
                custom_dropdown(
                    "extract",
                    &extraction_mode.label(cx),
                    extract_open,
                    ExtractionMode::all().iter().map(|m| (m.i18n_key().to_string(), m.label(cx))).collect(),
                    move |key, cx| {
                        let state = cx.global::<AppState>();
                        let mode = ExtractionMode::all()
                            .iter()
                            .find(|m| m.i18n_key() == key)
                            .copied()
                            .unwrap_or(ExtractionMode::Tracks);
                        *state.extraction_mode.lock().unwrap() = mode;
                        *state.extract_menu_open.lock().unwrap() = false;
                        notify_app(cx);
                    },
                    |cx| {
                        let state = cx.global::<AppState>();
                        {
                            let mut open = state.extract_menu_open.lock().unwrap();
                            *open = !*open;
                        }
                        *state.chapter_menu_open.lock().unwrap() = false;
                        notify_app(cx);
                    },
                    cx,
                )
            )
            .child(div().flex_grow()) // spacer
            .child(
                button("btn-extract")
                    .variant(ActionVariantKind::Primary)
                    .child(cx.t("button.extract").to_string())
                    .disabled(is_extracting)
                    .on_click(|_ev, _window, cx| {
                        start_extraction(cx);
                    })
            )
            .child(
                button("btn-abort")
                    .variant(ActionVariantKind::Danger)
                    .child(cx.t("button.abort").to_string())
                    .disabled(!is_extracting)
                    .on_click(|_ev, _window, cx| {
                        let state = cx.global::<AppState>();
                        *state.is_extracting.lock().unwrap() = false;
                        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.aborted", &[]);
                        notify_app(cx);
                    })
            )
            .into_any_element()
    }
}

/// A custom dropdown that positions its menu with simple `absolute().top_full().left_0()`,
/// avoiding the buggy `desired_menu_left` in yororen-ui's select component.
/// `options` is a list of `(key, display_label)` pairs.
fn custom_dropdown(
    name: &str,
    current_label: &str,
    is_open: bool,
    options: Vec<(String, String)>,
    on_select: impl Fn(&str, &mut gpui::App) + 'static,
    on_toggle: impl Fn(&mut gpui::App) + 'static,
    cx: &gpui::App,
) -> AnyElement {
    let theme = cx.theme();
    let current_label = current_label.to_string();
    let name = name.to_string();
    let on_select = Arc::new(on_select);

    div()
        .id(format!("dd-{}", name))
        .relative()
        .child(
            // Trigger button
            div()
                .id(format!("dd-trigger-{}", name))
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .py(px(4.))
                .rounded_md()
                .border_1()
                .border_color(theme.border.default)
                .bg(theme.surface.base)
                .cursor_pointer()
                .hover(|s| s.bg(theme.surface.hover))
                .child(
                    div().flex_grow().text_sm().child(current_label.clone())
                )
                .child(div().text_xs().child("▾"))
                .on_click(move |_ev, _window, cx| {
                    on_toggle(cx);
                })
        )
        .when(is_open, move |this| {
            let theme = theme.clone();
            this.child(
                gpui::deferred(
                    div()
                        .id(format!("dd-menu-{}", name))
                        .absolute()
                        .top_full()
                        .left_0()
                        .mt(px(2.))
                        .min_w_full()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border.default)
                        .bg(theme.surface.raised)
                        .shadow_md()
                        .py(px(2.))
                        .occlude()
                        .on_mouse_down_out(|_ev, _window, cx: &mut gpui::App| {
                            let state = cx.global::<AppState>();
                            *state.chapter_menu_open.lock().unwrap() = false;
                            *state.extract_menu_open.lock().unwrap() = false;
                            notify_app(cx);
                        })
                        .children(
                            options.into_iter().map(|(key, display)| {
                                let is_selected = display == current_label;
                                let key_for_click = key.clone();
                                let on_select = on_select.clone();
                                div()
                                    .id(format!("dd-opt-{}-{}", name, key))
                                    .px(px(8.))
                                    .py(px(3.))
                                    .text_sm()
                                    .w_full()
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .when(is_selected, |this| this.bg(theme.surface.hover))
                                    .hover(|s| s.bg(theme.surface.hover))
                                    .child(display)
                                    .on_click(move |_ev, _window, cx| {
                                        on_select(&key_for_click, cx);
                                    })
                                    .into_any_element()
                            }).collect::<Vec<_>>()
                        )
                ).with_priority(100)
            )
        })
        .into_any_element()
}

/// Start the extraction process based on current state.
fn start_extraction(cx: &mut gpui::App) {
    let state = cx.global::<AppState>();

    let mkvtoolnix_path = state.mkvtoolnix_path.lock().unwrap().clone();
    if mkvtoolnix_path.is_empty() {
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.mkvtoolnix_not_set", &[]);
        notify_app(cx);
        return;
    }

    let files = state.mkv_files.lock().unwrap();
    let checked = state.checked_items.lock().unwrap();
    let use_source = *state.use_source_dir.lock().unwrap();
    let output_dir_str = state.output_dir.lock().unwrap().clone();
    let extraction_mode = *state.extraction_mode.lock().unwrap();
    let chapter_type = *state.chapter_type.lock().unwrap();

    if files.is_empty() {
        drop(files);
        drop(checked);
        *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.no_files_loaded", &[]);
        notify_app(cx);
        return;
    }

    // Determine what to extract based on mode
    let needs_tracks = matches!(
        extraction_mode,
        ExtractionMode::Tracks
            | ExtractionMode::TracksAndTimecodes
            | ExtractionMode::TracksAndCues
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_timecodes = matches!(
        extraction_mode,
        ExtractionMode::Timecodes
            | ExtractionMode::TracksAndTimecodes
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_cues = matches!(
        extraction_mode,
        ExtractionMode::Cues
            | ExtractionMode::TracksAndCues
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_tags = matches!(extraction_mode, ExtractionMode::Tags);
    let needs_cuesheet = matches!(extraction_mode, ExtractionMode::CueSheet);
    let needs_chapters = matches!(extraction_mode, ExtractionMode::Chapters);
    let needs_attachments = matches!(extraction_mode, ExtractionMode::Attachments);

    let mut tasks: Vec<(std::path::PathBuf, Vec<String>)> = Vec::new();
    let mkvtoolnix = std::path::PathBuf::from(&mkvtoolnix_path);

    for (fi, file) in files.iter().enumerate() {
        let output_base = if use_source {
            file.path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf()
        } else {
            std::path::PathBuf::from(&output_dir_str)
        };

        let file_stem = file.path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let mkv_path = file.path.clone();

        // Collect only checked segments for extraction
        if needs_tracks || needs_timecodes || needs_cues {
            let mut track_pairs: Vec<(u32, std::path::PathBuf)> = Vec::new();
            let mut timecode_pairs: Vec<(u32, std::path::PathBuf)> = Vec::new();
            let mut cue_pairs: Vec<(u32, std::path::PathBuf)> = Vec::new();

            for (si, seg) in file.segments.iter().enumerate() {
                if !checked.contains(&format!("{}:{}", fi, si)) {
                    continue;
                }
                if let crate::model::MkvSegment::Track(t) = seg {
                    if needs_tracks {
                        let ext = t.extension();
                        let out = output_base.join(format!(
                            "{}_track{}_{}.{}", file_stem, t.track_id, t.language, ext
                        ));
                        track_pairs.push((t.track_id, out));
                    }
                    if needs_timecodes {
                        let tc_out = output_base.join(format!(
                            "{}_track{}_timecodes.txt", file_stem, t.track_id
                        ));
                        timecode_pairs.push((t.track_id, tc_out));
                    }
                    if needs_cues {
                        let cue_out = output_base.join(format!(
                            "{}_track{}_cues.txt", file_stem, t.track_id
                        ));
                        cue_pairs.push((t.track_id, cue_out));
                    }
                }
            }

            if needs_tracks && !track_pairs.is_empty() {
                let args = crate::mkvtoolnix::build_extract_tracks_args(&mkv_path, &track_pairs);
                tasks.push((mkvtoolnix.clone(), args));
            }
            if needs_timecodes && !timecode_pairs.is_empty() {
                let args = crate::mkvtoolnix::build_extract_timecodes_args(&mkv_path, &timecode_pairs);
                tasks.push((mkvtoolnix.clone(), args));
            }
            if needs_cues && !cue_pairs.is_empty() {
                let args = crate::mkvtoolnix::build_extract_cues_args(&mkv_path, &cue_pairs);
                tasks.push((mkvtoolnix.clone(), args));
            }
        }

        if needs_tags {
            let out = output_base.join(format!("{}_tags.xml", file_stem));
            let args = crate::mkvtoolnix::build_extract_tags_args(&mkv_path, &out);
            tasks.push((mkvtoolnix.clone(), args));
        }

        if needs_cuesheet {
            let out = output_base.join(format!("{}_cuesheet.cue", file_stem));
            let args = crate::mkvtoolnix::build_extract_cuesheet_args(&mkv_path, &out);
            tasks.push((mkvtoolnix.clone(), args));
        }

        if needs_chapters {
            let has_checked_chapters = file.segments.iter().enumerate().any(|(si, s)|
                matches!(s, crate::model::MkvSegment::Chapter(_)) && checked.contains(&format!("{}:{}", fi, si))
            );
            if has_checked_chapters {
                let ext = chapter_type.extension();
                let out = output_base.join(format!("{}_chapters.{}", file_stem, ext));
                let args = crate::mkvtoolnix::build_extract_chapters_args(&mkv_path, &out, chapter_type);
                tasks.push((mkvtoolnix.clone(), args));
            }
        }

        if needs_attachments {
            let mut attachment_pairs: Vec<(u32, std::path::PathBuf)> = Vec::new();
            for (si, seg) in file.segments.iter().enumerate() {
                if !checked.contains(&format!("{}:{}", fi, si)) {
                    continue;
                }
                if let crate::model::MkvSegment::Attachment(a) = seg {
                    let out = output_base.join(&a.filename);
                    attachment_pairs.push((a.id, out));
                }
            }
            if !attachment_pairs.is_empty() {
                let args = crate::mkvtoolnix::build_extract_attachments_args(&mkv_path, &attachment_pairs);
                tasks.push((mkvtoolnix.clone(), args));
            }
        }
    }

    drop(files);
    drop(checked);

    if tasks.is_empty() {
        *state.status_message.lock().unwrap() =
            crate::i18n::t_args(cx, "status.nothing_to_extract", &[]);
        notify_app(cx);
        return;
    }

    *state.is_extracting.lock().unwrap() = true;
    *state.progress.lock().unwrap() = 0;
    *state.status_message.lock().unwrap() = crate::i18n::t_args(cx, "status.extracting", &[]);

    let complete_msg = crate::i18n::t_args(cx, "status.extraction_complete", &[]);
    let state_for_task = state.clone();
    let total_tasks = tasks.len();
    let executor = cx.background_executor().clone();

    // Spawn extraction using gpui async task so UI gets notified on progress
    cx.spawn(async move |cx: &mut gpui::AsyncApp| {
        for (i, (mkvtoolnix, args)) in tasks.into_iter().enumerate() {
            if !*state_for_task.is_extracting.lock().unwrap() {
                break;
            }

            let s = state_for_task.clone();
            let total = total_tasks;
            executor.spawn(async move {
                let task_label = if args.len() > 1 {
                    format!("[{}/{}] {}", i + 1, total, &args[1])
                } else {
                    format!("[{}/{}]", i + 1, total)
                };

                s.log_messages
                    .lock()
                    .unwrap()
                    .push(format!("Running: mkvextract {}", args.join(" ")));

                let result =
                    crate::mkvtoolnix::run_mkvextract(&mkvtoolnix, &args, |pct| {
                        let overall =
                            ((i as f64 + pct as f64 / 100.0) / total as f64 * 100.0) as u8;
                        *s.progress.lock().unwrap() = overall;
                    });

                match result {
                    Ok(()) => {
                        s.log_messages
                            .lock()
                            .unwrap()
                            .push(format!("{} completed", task_label));
                    }
                    Err(e) => {
                        s.log_messages
                            .lock()
                            .unwrap()
                            .push(format!("{} FAILED: {}", task_label, e));
                    }
                }
            }).await;

            // Notify UI after each task completes
            let _ = cx.update(|cx| {
                notify_app(cx);
            });
        }

        *state_for_task.is_extracting.lock().unwrap() = false;
        *state_for_task.progress.lock().unwrap() = 100;
        *state_for_task.status_message.lock().unwrap() = complete_msg;
        let _ = cx.update(|cx| {
            notify_app(cx);
        });
    }).detach();

    notify_app(cx);
}
