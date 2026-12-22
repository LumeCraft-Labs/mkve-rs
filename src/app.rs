//! Main CPUI application and background work coordination.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::accesskit::Role;
use cpui::{App, AppControl, CursorIcon, FileDialog, IconName, Key, Rect, Ui, Waker};

use crate::i18n::I18n;
use crate::model::{ChapterType, ExtractionMode, MkvFile, MkvSegment};
use crate::state::AppState;

const MKVTOOLNIX_DIALOG: &str = "mkvtoolnix-folder";
const INPUT_FILES_DIALOG: &str = "input-files";
const OUTPUT_DIR_DIALOG: &str = "output-folder";

enum WorkerEvent {
    FileLoaded(Result<MkvFile, String>),
    ExtractionLog(String),
    ExtractionProgress(u8),
    ExtractionFinished {
        aborted: bool,
        error: Option<String>,
    },
}

pub struct MkveApp {
    state: AppState,
    i18n: I18n,
    event_sender: Sender<WorkerEvent>,
    event_receiver: Receiver<WorkerEvent>,
    extraction_running: Option<Arc<AtomicBool>>,
    pending_loads: usize,
}

impl MkveApp {
    pub fn new(i18n: I18n) -> Self {
        let (event_sender, event_receiver) = mpsc::channel();
        Self {
            state: AppState::default(),
            i18n,
            event_sender,
            event_receiver,
            extraction_running: None,
            pending_loads: 0,
        }
    }

    fn queue_file(&mut self, file_path: PathBuf, waker: Waker) {
        if !file_path.is_file() {
            self.state.status_message = self.i18n.t_args(
                "status.file_not_found",
                &[("path", &file_path.to_string_lossy())],
            );
            return;
        }

        let mkvtoolnix_path = self.state.mkvtoolnix_path.trim();
        if mkvtoolnix_path.is_empty() {
            self.state.status_message = self.i18n.t("status.mkvtoolnix_not_set");
            return;
        }

        self.state.status_message = self.i18n.t_args(
            "status.loading_file",
            &[("path", &file_path.to_string_lossy())],
        );
        self.pending_loads += 1;
        let mkvtoolnix_path = PathBuf::from(mkvtoolnix_path);
        let sender = self.event_sender.clone();
        std::thread::spawn(move || {
            let result = crate::mkvtoolnix::identify_file(&mkvtoolnix_path, &file_path);
            send_event(&sender, &waker, WorkerEvent::FileLoaded(result));
        });
    }

    fn handle_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::FileLoaded(result) => {
                self.pending_loads = self.pending_loads.saturating_sub(1);
                match result {
                    Ok(file) => {
                        self.state.status_message = self
                            .i18n
                            .t_args("status.loaded_file", &[("name", &file.filename)]);
                        self.state.add_file(file);
                    }
                    Err(error) => {
                        self.state.status_message =
                            self.i18n.t_args("status.error", &[("msg", &error)]);
                    }
                }
            }
            WorkerEvent::ExtractionLog(message) => self.state.log_messages.push(message),
            WorkerEvent::ExtractionProgress(progress) => {
                self.state.progress = progress.min(100);
            }
            WorkerEvent::ExtractionFinished { aborted, error } => {
                self.state.is_extracting = false;
                self.extraction_running = None;
                if aborted {
                    self.state.status_message = self.i18n.t("status.aborted");
                } else if let Some(error) = error {
                    self.state.status_message =
                        self.i18n.t_args("status.error", &[("msg", &error)]);
                } else {
                    self.state.progress = 100;
                    self.state.status_message = self.i18n.t("status.extraction_complete");
                }
            }
        }
    }

    fn handle_dialogs_and_drops(&mut self, ui: &Ui<'_>, waker: Waker) {
        if let Some(path) = ui
            .file_dialog_result(MKVTOOLNIX_DIALOG)
            .and_then(|paths| paths.first())
            .cloned()
        {
            self.state.mkvtoolnix_path = path.to_string_lossy().into_owned();
        }
        if let Some(path) = ui
            .file_dialog_result(OUTPUT_DIR_DIALOG)
            .and_then(|paths| paths.first())
            .cloned()
        {
            self.state.output_dir = path.to_string_lossy().into_owned();
        }
        if let Some(paths) = ui.file_dialog_result(INPUT_FILES_DIALOG) {
            for path in paths {
                self.queue_file(path.clone(), waker.clone());
            }
        }
        for path in ui.dropped_files() {
            self.queue_file(path.clone(), waker.clone());
        }
    }

    fn render_toolbar(&mut self, ui: &mut Ui<'_>) {
        ui.row()
            .w_fill()
            .items_center()
            .gap(8)
            .px(12)
            .py(4)
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                ui.text(self.i18n.t("label.mkvtoolnix"));
                ui.text_input(&mut self.state.mkvtoolnix_path)
                    .placeholder(self.i18n.t("placeholder.mkvtoolnix_path"))
                    .w_fill();
                if ui.button(self.i18n.t("button.browse")).clicked() {
                    let mut dialog = FileDialog::open_folder();
                    let current = self.state.mkvtoolnix_path.trim();
                    if Path::new(current).is_dir() {
                        dialog = dialog.directory(PathBuf::from(current));
                    }
                    ui.show_file_dialog(MKVTOOLNIX_DIALOG, dialog);
                }
            });
    }

    fn render_action_bar(&mut self, ui: &mut Ui<'_>) {
        let chapter_options = ChapterType::all()
            .iter()
            .map(|chapter| (*chapter, chapter.label(&self.i18n)))
            .collect::<Vec<_>>();
        let extraction_options = ExtractionMode::all()
            .iter()
            .map(|mode| (*mode, mode.label(&self.i18n)))
            .collect::<Vec<_>>();
        let mut extract = false;
        let mut abort = false;

        ui.row()
            .w_fill()
            .items_center()
            .gap(8)
            .px(12)
            .py(4)
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                ui.text(self.i18n.t("label.chapter"));
                ui.select(&mut self.state.chapter_type, &chapter_options)
                    .w(92);
                ui.text(self.i18n.t("label.extract"));
                ui.select(&mut self.state.extraction_mode, &extraction_options)
                    .w(210);
                ui.spacer();
                extract = ui
                    .button(self.i18n.t("button.extract"))
                    .primary()
                    .disabled(self.state.is_extracting)
                    .clicked();
                abort = ui
                    .button(self.i18n.t("button.abort"))
                    .danger()
                    .disabled(!self.state.is_extracting)
                    .clicked();
            });

        if extract {
            self.start_extraction(ui.waker());
        }
        if abort {
            if let Some(running) = &self.extraction_running {
                running.store(false, Ordering::Release);
            }
            self.state.status_message = self.i18n.t("status.aborted");
        }
    }

    fn render_quick_add(&mut self, ui: &mut Ui<'_>) -> bool {
        let mut add_requested = false;
        ui.row()
            .w_fill()
            .items_center()
            .gap(8)
            .px(12)
            .py(4)
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                ui.text(self.i18n.t("label.add_mkv"));
                let submitted = ui
                    .text_input(&mut self.state.add_file_input)
                    .placeholder(self.i18n.t("placeholder.add_file_path"))
                    .w_fill()
                    .submitted();
                add_requested =
                    ui.button(self.i18n.t("button.add")).primary().clicked() || submitted;
            });
        add_requested
    }

    fn render_input_files(&mut self, ui: &mut Ui<'_>) {
        let mut add_files = false;
        let mut remove = false;
        let mut check_all = false;
        let mut uncheck_all = false;
        let mut remove_all = false;

        ui.column()
            .w_fill()
            .fill()
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(4)
                    .px(8)
                    .py(4)
                    .children(|ui| {
                        ui.text(self.i18n.t("label.input_files"));
                        ui.spacer();
                        add_files = ui
                            .button(self.i18n.t("button.add_file"))
                            .primary()
                            .small()
                            .clicked();
                        remove = ui.button(self.i18n.t("button.remove")).small().clicked();
                        check_all = ui.button(self.i18n.t("button.check_all")).small().clicked();
                        uncheck_all = ui
                            .button(self.i18n.t("button.uncheck_all"))
                            .small()
                            .clicked();
                        remove_all = ui
                            .button(self.i18n.t("button.remove_all"))
                            .small()
                            .clicked();
                    });
                ui.separator();
                ui.scroll().fill().p(2).children(|ui| {
                    render_file_rows(ui, &self.i18n, &mut self.state);
                });
            });

        if add_files {
            if self.state.mkvtoolnix_path.trim().is_empty() {
                self.state.status_message = self.i18n.t("status.set_mkvtoolnix_first");
            } else {
                ui.show_file_dialog(
                    INPUT_FILES_DIALOG,
                    FileDialog::open_files()
                        .title(self.i18n.t("button.add_file"))
                        .filter("Matroska", &["mkv", "mka", "mks", "mk3d"]),
                );
            }
        }
        if remove && !self.state.remove_selected() {
            self.state.status_message = self.i18n.t("status.no_file_selected");
        }
        if check_all {
            self.state.check_all(true);
        }
        if uncheck_all {
            self.state.check_all(false);
        }
        if remove_all {
            self.state.clear_files();
        }
    }

    fn render_file_info(&mut self, ui: &mut Ui<'_>) {
        let mut parts = vec![self.i18n.t("label.info")];
        if let Some(file) = self
            .state
            .selected_file_index
            .and_then(|index| self.state.mkv_files.get(index))
        {
            parts.push(file.filename.clone());
            if let Some(segment) = self
                .state
                .selected_segment_index
                .and_then(|index| file.segments.get(index))
            {
                parts.push(segment.display_text(&self.i18n));
            }
            if !file.segment_info.duration.is_empty() {
                parts.push(
                    self.i18n
                        .t_args("label.duration", &[("value", &file.segment_info.duration)]),
                );
            }
            if !file.segment_info.writing_app.is_empty() {
                parts.push(file.segment_info.writing_app.clone());
            }
            if !file.segment_info.muxing_app.is_empty() {
                parts.push(file.segment_info.muxing_app.clone());
            }
            if !file.segment_info.date.is_empty() {
                parts.push(file.segment_info.date.clone());
            }
        } else {
            parts.push(self.i18n.t("status.no_file_selected"));
        }

        ui.flow()
            .w_fill()
            .items_center()
            .gap(6)
            .px(8)
            .py(2)
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                for part in parts {
                    ui.text(part).muted().text_sm();
                }
            });
    }

    fn render_output_dir(&mut self, ui: &mut Ui<'_>) {
        let mut browse = false;
        ui.row()
            .w_fill()
            .items_center()
            .gap(8)
            .px(12)
            .py(4)
            .bg_surface()
            .bordered()
            .rounded_md()
            .children(|ui| {
                ui.text(self.i18n.t("label.output"));
                ui.text_input(&mut self.state.output_dir)
                    .placeholder(self.i18n.t("placeholder.output_dir"))
                    .disabled(self.state.use_source_dir)
                    .w_fill();
                browse = ui
                    .button(self.i18n.t("button.browse"))
                    .disabled(self.state.use_source_dir)
                    .clicked();
                ui.checkbox(
                    &mut self.state.use_source_dir,
                    self.i18n.t("label.use_source"),
                );
            });

        if browse {
            let mut dialog = FileDialog::open_folder();
            let current = self.state.output_dir.trim();
            if Path::new(current).is_dir() {
                dialog = dialog.directory(PathBuf::from(current));
            }
            ui.show_file_dialog(OUTPUT_DIR_DIALOG, dialog);
        }
    }

    fn render_status(&mut self, ui: &mut Ui<'_>) {
        let status = if self.state.status_message.is_empty() {
            self.i18n.t("status.ready")
        } else {
            self.state.status_message.clone()
        };
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            ui.text(status).muted().text_sm();
            ui.spacer();
            if self.state.is_extracting || self.state.progress > 0 {
                ui.progress(f64::from(self.state.progress) / 100.0).w(200);
                ui.text(format!("{}%", self.state.progress)).muted();
            }
        });
    }

    fn start_extraction(&mut self, waker: Waker) {
        if self.state.mkvtoolnix_path.trim().is_empty() {
            self.state.status_message = self.i18n.t("status.mkvtoolnix_not_set");
            return;
        }
        if self.state.mkv_files.is_empty() {
            self.state.status_message = self.i18n.t("status.no_files_loaded");
            return;
        }

        let tasks = build_extraction_tasks(&self.state);
        if tasks.is_empty() {
            self.state.status_message = self.i18n.t("status.nothing_to_extract");
            return;
        }

        self.state.is_extracting = true;
        self.state.progress = 0;
        self.state.log_messages.clear();
        self.state.status_message = self.i18n.t("status.extracting");
        let mkvtoolnix_path = PathBuf::from(self.state.mkvtoolnix_path.trim());
        let running = Arc::new(AtomicBool::new(true));
        self.extraction_running = Some(running.clone());
        let sender = self.event_sender.clone();

        std::thread::spawn(move || {
            let total_tasks = tasks.len();
            let mut first_error = None;
            let mut aborted = false;

            for (index, args) in tasks.into_iter().enumerate() {
                if !running.load(Ordering::Acquire) {
                    aborted = true;
                    break;
                }

                let task_label = args
                    .get(1)
                    .map(|mode| format!("[{}/{}] {mode}", index + 1, total_tasks))
                    .unwrap_or_else(|| format!("[{}/{}]", index + 1, total_tasks));
                send_event(
                    &sender,
                    &waker,
                    WorkerEvent::ExtractionLog(format!("Running: mkvextract {}", args.join(" "))),
                );

                let progress_sender = sender.clone();
                let progress_waker = waker.clone();
                let result =
                    crate::mkvtoolnix::run_mkvextract(&mkvtoolnix_path, &args, move |percentage| {
                        let overall = ((index as f64 + f64::from(percentage) / 100.0)
                            / total_tasks as f64
                            * 100.0) as u8;
                        send_event(
                            &progress_sender,
                            &progress_waker,
                            WorkerEvent::ExtractionProgress(overall),
                        );
                    });

                match result {
                    Ok(()) => send_event(
                        &sender,
                        &waker,
                        WorkerEvent::ExtractionLog(format!("{task_label} completed")),
                    ),
                    Err(error) => {
                        send_event(
                            &sender,
                            &waker,
                            WorkerEvent::ExtractionLog(format!("{task_label} FAILED: {error}")),
                        );
                        first_error = Some(error);
                        break;
                    }
                }
            }

            if !running.load(Ordering::Acquire) {
                aborted = true;
            }
            send_event(
                &sender,
                &waker,
                WorkerEvent::ExtractionFinished {
                    aborted,
                    error: first_error,
                },
            );
        });
    }
}

impl App for MkveApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let waker = ui.waker();
        self.handle_dialogs_and_drops(ui, waker.clone());

        let mut add_from_input = false;
        ui.column().fill().p(8).gap(8).children(|ui| {
            self.render_toolbar(ui);
            self.render_action_bar(ui);
            add_from_input = self.render_quick_add(ui);
            self.render_input_files(ui);
            self.render_file_info(ui);
            self.render_output_dir(ui);
            self.render_status(ui);
        });

        if add_from_input {
            let value = self.state.add_file_input.trim();
            if value.is_empty() {
                self.state.status_message = self.i18n.t("status.enter_file_path");
            } else {
                self.queue_file(PathBuf::from(value), waker);
            }
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        while let Ok(event) = self.event_receiver.try_recv() {
            self.handle_event(event);
        }
        if app.windows().is_empty() {
            app.quit();
        }
    }
}

fn send_event(sender: &Sender<WorkerEvent>, waker: &Waker, event: WorkerEvent) {
    if sender.send(event).is_ok() {
        waker.wake();
    }
}

fn render_file_rows(ui: &mut Ui<'_>, i18n: &I18n, state: &mut AppState) {
    if state.mkv_files.is_empty() {
        ui.column()
            .fill()
            .items_center()
            .justify_center()
            .children(|ui| {
                ui.text(i18n.t("hint.drop_files")).muted();
            });
        return;
    }

    let files = &state.mkv_files;
    let checked_items = &mut state.checked_items;
    let expanded_files = &mut state.expanded_files;
    let selected_file_index = &mut state.selected_file_index;
    let selected_segment_index = &mut state.selected_segment_index;
    let theme = ui.theme();

    for (file_index, file) in files.iter().enumerate() {
        let all_checked = !file.segments.is_empty()
            && (0..file.segments.len()).all(|segment_index| {
                checked_items.contains(&segment_key(file_index, segment_index))
            });
        let some_checked = (0..file.segments.len())
            .any(|segment_index| checked_items.contains(&segment_key(file_index, segment_index)));
        let mut file_checked = all_checked;
        let expanded = expanded_files.contains(&file_index);
        let selected = *selected_file_index == Some(file_index) && selected_segment_index.is_none();
        let background = if selected {
            theme.selection
        } else {
            theme.surface
        };
        let hover_background = if selected {
            theme.selection
        } else {
            theme.muted
        };

        let (_, row_response) = ui
            .row()
            .w_fill()
            .items_center()
            .gap(4)
            .px(4)
            .rounded_sm()
            .bg(background)
            .hover(|style| style.bg(hover_background))
            .children_with_response(|ui| {
                if ui
                    .button(if expanded { "-" } else { "+" })
                    .small()
                    .ghost()
                    .w(24)
                    .clicked()
                {
                    if expanded {
                        expanded_files.remove(&file_index);
                    } else {
                        expanded_files.insert(file_index);
                    }
                }
                if row_checkbox(
                    ui,
                    &file.filename,
                    file_checked,
                    some_checked && !all_checked,
                ) {
                    file_checked = !file_checked;
                    for segment_index in 0..file.segments.len() {
                        let key = segment_key(file_index, segment_index);
                        if file_checked {
                            checked_items.insert(key);
                        } else {
                            checked_items.remove(&key);
                        }
                    }
                }
                ui.text(&file.filename).text_sm();
            });
        if row_response.clicked() {
            *selected_file_index = Some(file_index);
            *selected_segment_index = None;
        }

        if expanded {
            for (segment_index, segment) in file.segments.iter().enumerate() {
                let key = segment_key(file_index, segment_index);
                let mut checked = checked_items.contains(&key);
                let segment_text = segment.display_text(i18n);
                let selected = *selected_file_index == Some(file_index)
                    && *selected_segment_index == Some(segment_index);
                let background = if selected {
                    theme.selection
                } else {
                    theme.surface
                };
                let hover_background = if selected {
                    theme.selection
                } else {
                    theme.muted
                };
                let (_, row_response) = ui
                    .row()
                    .w_fill()
                    .items_center()
                    .gap(4)
                    .pl(56)
                    .pr(4)
                    .rounded_sm()
                    .bg(background)
                    .hover(|style| style.bg(hover_background))
                    .children_with_response(|ui| {
                        if row_checkbox(ui, &segment_text, checked, false) {
                            checked = !checked;
                            if checked {
                                checked_items.insert(key.clone());
                            } else {
                                checked_items.remove(&key);
                            }
                        }
                        ui.text(&segment_text).text_sm().truncate();
                    });
                if row_response.clicked() {
                    *selected_file_index = Some(file_index);
                    *selected_segment_index = Some(segment_index);
                }
            }
        }
    }
}

fn row_checkbox(ui: &mut Ui<'_>, label: &str, checked: bool, indeterminate: bool) -> bool {
    let value = if indeterminate {
        "mixed"
    } else if checked {
        "checked"
    } else {
        "not checked"
    };
    let response = ui
        .canvas(18, 18)
        .keys(&[Key::Space, Key::Enter])
        .aria_role(Role::CheckBox)
        .aria_label(label)
        .aria_value(value)
        .paint(|painter| {
            let theme = *painter.theme();
            let hovered = painter.response().hovered();
            let bounds = Rect::new(1.0, 1.0, 16.0, 16.0);
            if checked || indeterminate {
                painter.rounded(bounds, theme.radius_sm, theme.accent);
                if indeterminate {
                    painter.line((5.0, 9.0), (13.0, 9.0), 2.0, theme.accent_foreground);
                } else {
                    painter.icon(
                        IconName::Check,
                        Rect::new(4.0, 4.0, 10.0, 10.0),
                        theme.accent_foreground,
                    );
                }
            } else {
                let border = if hovered {
                    theme.accent
                } else {
                    theme.border_strong
                };
                painter.rounded(bounds, theme.radius_sm, border);
                painter.rounded(
                    Rect::new(2.0, 2.0, 14.0, 14.0),
                    (theme.radius_sm - 1.0).max(0.0),
                    theme.surface,
                );
            }
        });
    if response.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    response.clicked()
        || ui.key_pressed_on(&response, Key::Space)
        || ui.key_pressed_on(&response, Key::Enter)
}

fn segment_key(file_index: usize, segment_index: usize) -> String {
    format!("{file_index}:{segment_index}")
}

pub(crate) fn build_extraction_tasks(state: &AppState) -> Vec<Vec<String>> {
    let mode = state.extraction_mode;
    let needs_tracks = matches!(
        mode,
        ExtractionMode::Tracks
            | ExtractionMode::TracksAndTimecodes
            | ExtractionMode::TracksAndCues
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_timecodes = matches!(
        mode,
        ExtractionMode::Timecodes
            | ExtractionMode::TracksAndTimecodes
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_cues = matches!(
        mode,
        ExtractionMode::Cues
            | ExtractionMode::TracksAndCues
            | ExtractionMode::TracksAndCuesAndTimecodes
    );
    let needs_tags = mode == ExtractionMode::Tags;
    let needs_cuesheet = mode == ExtractionMode::CueSheet;
    let needs_chapters = mode == ExtractionMode::Chapters;
    let needs_attachments = mode == ExtractionMode::Attachments;
    let mut tasks = Vec::new();

    for (file_index, file) in state.mkv_files.iter().enumerate() {
        let output_base = if state.use_source_dir {
            file.path.parent().unwrap_or_else(|| Path::new("."))
        } else {
            Path::new(state.output_dir.trim())
        };
        let file_stem = file
            .path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();

        if needs_tracks || needs_timecodes || needs_cues {
            let mut track_pairs = Vec::new();
            let mut timecode_pairs = Vec::new();
            let mut cue_pairs = Vec::new();

            for (segment_index, segment) in file.segments.iter().enumerate() {
                if !state
                    .checked_items
                    .contains(&segment_key(file_index, segment_index))
                {
                    continue;
                }
                let MkvSegment::Track(track) = segment else {
                    continue;
                };
                if needs_tracks {
                    track_pairs.push((
                        track.track_id,
                        output_base.join(format!(
                            "{file_stem}_track{}_{}.{}",
                            track.track_id,
                            track.language,
                            track.extension()
                        )),
                    ));
                }
                if needs_timecodes {
                    timecode_pairs.push((
                        track.track_id,
                        output_base
                            .join(format!("{file_stem}_track{}_timecodes.txt", track.track_id)),
                    ));
                }
                if needs_cues {
                    cue_pairs.push((
                        track.track_id,
                        output_base.join(format!("{file_stem}_track{}_cues.txt", track.track_id)),
                    ));
                }
            }

            if !track_pairs.is_empty() {
                tasks.push(crate::mkvtoolnix::build_extract_tracks_args(
                    &file.path,
                    &track_pairs,
                ));
            }
            if !timecode_pairs.is_empty() {
                tasks.push(crate::mkvtoolnix::build_extract_timecodes_args(
                    &file.path,
                    &timecode_pairs,
                ));
            }
            if !cue_pairs.is_empty() {
                tasks.push(crate::mkvtoolnix::build_extract_cues_args(
                    &file.path, &cue_pairs,
                ));
            }
        }

        if needs_tags {
            tasks.push(crate::mkvtoolnix::build_extract_tags_args(
                &file.path,
                &output_base.join(format!("{file_stem}_tags.xml")),
            ));
        }
        if needs_cuesheet {
            tasks.push(crate::mkvtoolnix::build_extract_cuesheet_args(
                &file.path,
                &output_base.join(format!("{file_stem}_cuesheet.cue")),
            ));
        }
        if needs_chapters
            && file
                .segments
                .iter()
                .enumerate()
                .any(|(segment_index, segment)| {
                    matches!(segment, MkvSegment::Chapter(_))
                        && state
                            .checked_items
                            .contains(&segment_key(file_index, segment_index))
                })
        {
            tasks.push(crate::mkvtoolnix::build_extract_chapters_args(
                &file.path,
                &output_base.join(format!(
                    "{file_stem}_chapters.{}",
                    state.chapter_type.extension()
                )),
                state.chapter_type,
            ));
        }
        if needs_attachments {
            let attachments = file
                .segments
                .iter()
                .enumerate()
                .filter_map(|(segment_index, segment)| {
                    if !state
                        .checked_items
                        .contains(&segment_key(file_index, segment_index))
                    {
                        return None;
                    }
                    let MkvSegment::Attachment(attachment) = segment else {
                        return None;
                    };
                    Some((attachment.id, output_base.join(&attachment.filename)))
                })
                .collect::<Vec<_>>();
            if !attachments.is_empty() {
                tasks.push(crate::mkvtoolnix::build_extract_attachments_args(
                    &file.path,
                    &attachments,
                ));
            }
        }
    }

    tasks
}

#[cfg(test)]
mod tests {
    use cpui::accesskit::Role;
    use cpui::{Context, Offscreen, Theme};

    use crate::model::{MkvSegmentInfo, MkvTrack, TrackType};

    use super::*;

    #[test]
    fn initial_interface_renders_offscreen() {
        let mut target = Offscreen::new(720.0, 560.0, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        let mut app = MkveApp::new(crate::i18n::init_i18n());

        let output = context.frame(&mut target, &mut app);

        assert!(output.drawn);
        assert_eq!(target.snapshot().width, 720);
        assert_eq!(target.snapshot().height, 560);
    }

    #[test]
    fn row_selection_and_checkbox_toggling_are_independent() {
        let mut target = Offscreen::new(720.0, 560.0, 1.0).unwrap();
        let mut context = Context::new(Theme::light());
        let mut app = MkveApp::new(crate::i18n::init_i18n());
        let track = MkvTrack {
            track_id: 0,
            track_type: TrackType::Video,
            codec_id: "V_AV1".into(),
            language: "und".into(),
            track_name: "Main video".into(),
            default_flag: true,
            forced_flag: false,
            pixel_width: 1920,
            pixel_height: 1080,
            audio_sample_rate: 0,
            audio_channels: 0,
            delay_ms: 0,
        };
        let segment_text = track.display_text(&app.i18n);
        app.state.add_file(MkvFile {
            path: "sample.mkv".into(),
            filename: "sample.mkv".into(),
            segment_info: MkvSegmentInfo::default(),
            segments: vec![MkvSegment::Track(track)],
        });
        app.state.checked_items.clear();
        context.frame(&mut target, &mut app);

        let file_checkbox = find_checkbox(&context, "sample.mkv");
        click(
            &mut context,
            &mut target,
            &mut app,
            (file_checkbox.0, file_checkbox.1),
        );
        assert!(app.state.checked_items.contains("0:0"));
        assert_eq!(app.state.selected_file_index, None);

        click(
            &mut context,
            &mut target,
            &mut app,
            (file_checkbox.0 + 50.0, file_checkbox.1),
        );
        assert!(app.state.checked_items.contains("0:0"));
        assert_eq!(app.state.selected_file_index, Some(0));
        assert_eq!(app.state.selected_segment_index, None);

        let segment_checkbox = find_checkbox(&context, &segment_text);
        assert!(segment_checkbox.0 >= file_checkbox.0 + 24.0);
        click(
            &mut context,
            &mut target,
            &mut app,
            (segment_checkbox.0, segment_checkbox.1),
        );
        assert!(!app.state.checked_items.contains("0:0"));
        assert_eq!(app.state.selected_file_index, Some(0));
        assert_eq!(app.state.selected_segment_index, None);

        click(
            &mut context,
            &mut target,
            &mut app,
            (segment_checkbox.0 + 70.0, segment_checkbox.1),
        );
        assert!(!app.state.checked_items.contains("0:0"));
        assert_eq!(app.state.selected_file_index, Some(0));
        assert_eq!(app.state.selected_segment_index, Some(0));
    }

    fn find_checkbox(context: &Context, label: &str) -> (f32, f32) {
        let nodes = context.accessibility().nodes;
        let (_, node) = nodes
            .iter()
            .find(|(_, node)| node.role() == Role::CheckBox && node.label() == Some(label))
            .unwrap_or_else(|| panic!("checkbox {label:?} not found"));
        let bounds = node.bounds().unwrap();
        (
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }

    fn click(context: &mut Context, target: &mut Offscreen, app: &mut MkveApp, point: (f32, f32)) {
        context.input.pointer = Some(point);
        (context.input.pressed, context.input.down) = (true, true);
        context.frame(target, app);
        (context.input.released, context.input.down) = (true, false);
        context.frame(target, app);
    }
}
