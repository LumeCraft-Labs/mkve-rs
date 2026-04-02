//! Global application state using Arc<Mutex<T>> pattern for yororen-ui.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use gpui::{EntityId, Global};

use crate::model::*;

pub struct AppState {
    /// Path to MKVToolNix installation directory.
    pub mkvtoolnix_path: Arc<Mutex<String>>,

    /// All loaded MKV files.
    pub mkv_files: Arc<Mutex<Vec<MkvFile>>>,

    /// Set of checked (selected for extraction) segment IDs.
    /// Format: "file_idx:segment_idx" or "file_idx:all"
    pub checked_items: Arc<Mutex<HashSet<String>>>,

    /// Index of the currently selected file in the tree (for showing info).
    pub selected_file_index: Arc<Mutex<Option<usize>>>,

    /// Output directory path.
    pub output_dir: Arc<Mutex<String>>,

    /// Whether to use source file directory as output.
    pub use_source_dir: Arc<Mutex<bool>>,

    /// Current extraction mode.
    pub extraction_mode: Arc<Mutex<ExtractionMode>>,

    /// Chapter output format.
    pub chapter_type: Arc<Mutex<ChapterType>>,

    /// Current progress (0-100).
    pub progress: Arc<Mutex<u8>>,

    /// Status message.
    pub status_message: Arc<Mutex<String>>,

    /// Whether extraction is currently running.
    pub is_extracting: Arc<Mutex<bool>>,

    /// Log messages.
    pub log_messages: Arc<Mutex<Vec<String>>>,

    /// Text input for adding file paths.
    pub add_file_input: Arc<Mutex<String>>,

    /// Set of file indices whose tree nodes are expanded.
    pub expanded_files: Arc<Mutex<HashSet<usize>>>,

    /// Whether the chapter type dropdown menu is open.
    pub chapter_menu_open: Arc<Mutex<bool>>,

    /// Whether the extraction mode dropdown menu is open.
    pub extract_menu_open: Arc<Mutex<bool>>,

    /// Entity ID for re-render notifications (required by yororen-ui pattern).
    pub notify_entity: Arc<Mutex<Option<EntityId>>>,
}

impl Clone for AppState {
    fn clone(&self) -> Self {
        Self {
            mkvtoolnix_path: self.mkvtoolnix_path.clone(),
            mkv_files: self.mkv_files.clone(),
            checked_items: self.checked_items.clone(),
            selected_file_index: self.selected_file_index.clone(),
            output_dir: self.output_dir.clone(),
            use_source_dir: self.use_source_dir.clone(),
            extraction_mode: self.extraction_mode.clone(),
            chapter_type: self.chapter_type.clone(),
            progress: self.progress.clone(),
            status_message: self.status_message.clone(),
            is_extracting: self.is_extracting.clone(),
            log_messages: self.log_messages.clone(),
            add_file_input: self.add_file_input.clone(),
            expanded_files: self.expanded_files.clone(),
            chapter_menu_open: self.chapter_menu_open.clone(),
            extract_menu_open: self.extract_menu_open.clone(),
            notify_entity: self.notify_entity.clone(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let mkvtoolnix_path = crate::mkvtoolnix::detect_mkvtoolnix_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        Self {
            mkvtoolnix_path: Arc::new(Mutex::new(mkvtoolnix_path)),
            mkv_files: Arc::new(Mutex::new(Vec::new())),
            checked_items: Arc::new(Mutex::new(HashSet::new())),
            selected_file_index: Arc::new(Mutex::new(None)),
            output_dir: Arc::new(Mutex::new(String::new())),
            use_source_dir: Arc::new(Mutex::new(true)),
            extraction_mode: Arc::new(Mutex::new(ExtractionMode::Tracks)),
            chapter_type: Arc::new(Mutex::new(ChapterType::Xml)),
            progress: Arc::new(Mutex::new(0)),
            status_message: Arc::new(Mutex::new(String::new())),
            is_extracting: Arc::new(Mutex::new(false)),
            log_messages: Arc::new(Mutex::new(Vec::new())),
            add_file_input: Arc::new(Mutex::new(String::new())),
            expanded_files: Arc::new(Mutex::new(HashSet::new())),
            chapter_menu_open: Arc::new(Mutex::new(false)),
            extract_menu_open: Arc::new(Mutex::new(false)),
            notify_entity: Arc::new(Mutex::new(None)),
        }
    }
}

impl Global for AppState {}

/// Helper: notify the main app view to re-render.
pub fn notify_app(cx: &mut gpui::App) {
    let id = {
        let state = cx.global::<AppState>();
        *state.notify_entity.lock().unwrap()
    };
    if let Some(id) = id {
        cx.notify(id);
    }
}
