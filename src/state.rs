//! Application state owned by the immediate-mode UI.

use std::collections::HashSet;

use crate::model::*;

pub struct AppState {
    /// Path to MKVToolNix installation directory.
    pub mkvtoolnix_path: String,

    /// All loaded MKV files.
    pub mkv_files: Vec<MkvFile>,

    /// Set of checked (selected for extraction) segment IDs.
    /// Format: "file_idx:segment_idx" or "file_idx:all"
    pub checked_items: HashSet<String>,

    /// Index of the currently selected file in the tree (for showing info).
    pub selected_file_index: Option<usize>,

    /// Index of the selected segment within the selected file.
    pub selected_segment_index: Option<usize>,

    /// Output directory path.
    pub output_dir: String,

    /// Whether to use source file directory as output.
    pub use_source_dir: bool,

    /// Current extraction mode.
    pub extraction_mode: ExtractionMode,

    /// Chapter output format.
    pub chapter_type: ChapterType,

    /// Current progress (0-100).
    pub progress: u8,

    /// Status message.
    pub status_message: String,

    /// Whether extraction is currently running.
    pub is_extracting: bool,

    /// Log messages.
    pub log_messages: Vec<String>,

    /// Text input for adding file paths.
    pub add_file_input: String,

    /// Set of file indices whose tree nodes are expanded.
    pub expanded_files: HashSet<usize>,
}

impl AppState {
    pub fn add_file(&mut self, file: MkvFile) {
        let file_index = self.mkv_files.len();
        for segment_index in 0..file.segments.len() {
            self.checked_items
                .insert(format!("{file_index}:{segment_index}"));
        }
        self.expanded_files.insert(file_index);
        self.mkv_files.push(file);
    }

    pub fn check_all(&mut self, check: bool) {
        if !check {
            self.checked_items.clear();
            return;
        }
        for (file_index, file) in self.mkv_files.iter().enumerate() {
            for segment_index in 0..file.segments.len() {
                self.checked_items
                    .insert(format!("{file_index}:{segment_index}"));
            }
        }
    }

    pub fn remove_selected(&mut self) -> bool {
        let Some(index) = self.selected_file_index else {
            return false;
        };
        if index >= self.mkv_files.len() {
            self.selected_file_index = None;
            self.selected_segment_index = None;
            return false;
        }

        self.mkv_files.remove(index);
        reindex_keys(&mut self.checked_items, index);
        self.reindex_expanded_files(index);
        self.selected_segment_index = None;

        self.selected_file_index = match self.mkv_files.len() {
            0 => None,
            len if index >= len => Some(len - 1),
            _ => Some(index),
        };
        true
    }

    pub fn clear_files(&mut self) {
        self.mkv_files.clear();
        self.checked_items.clear();
        self.expanded_files.clear();
        self.selected_file_index = None;
        self.selected_segment_index = None;
    }

    fn reindex_expanded_files(&mut self, removed_index: usize) {
        let old = std::mem::take(&mut self.expanded_files);
        self.expanded_files = old
            .into_iter()
            .filter_map(|index| {
                if index < removed_index {
                    Some(index)
                } else if index > removed_index {
                    Some(index - 1)
                } else {
                    None
                }
            })
            .collect();
    }
}

fn reindex_keys(checked: &mut HashSet<String>, removed_index: usize) {
    let old = std::mem::take(checked);
    *checked = old
        .into_iter()
        .filter_map(|key| {
            let (file_index, segment_index) = key.split_once(':')?;
            let file_index = file_index.parse::<usize>().ok()?;
            if file_index < removed_index {
                Some(format!("{file_index}:{segment_index}"))
            } else if file_index > removed_index {
                Some(format!("{}:{segment_index}", file_index - 1))
            } else {
                None
            }
        })
        .collect();
}

impl Default for AppState {
    fn default() -> Self {
        let mkvtoolnix_path = crate::mkvtoolnix::detect_mkvtoolnix_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        Self {
            mkvtoolnix_path,
            mkv_files: Vec::new(),
            checked_items: HashSet::new(),
            selected_file_index: None,
            selected_segment_index: None,
            output_dir: String::new(),
            use_source_dir: true,
            extraction_mode: ExtractionMode::Tracks,
            chapter_type: ChapterType::Xml,
            progress: 0,
            status_message: String::new(),
            is_extracting: false,
            log_messages: Vec::new(),
            add_file_input: String::new(),
            expanded_files: HashSet::new(),
        }
    }
}
