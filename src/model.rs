//! Data model for MKV file segments, tracks, chapters, and attachments.

use std::path::PathBuf;

use yororen_ui::i18n::Translate;

/// The type of an MKV track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackType {
    Video,
    Audio,
    Subtitles,
}

impl TrackType {
    pub fn display(&self, cx: &gpui::App) -> String {
        match self {
            TrackType::Video => cx.t("track_type.video").to_string(),
            TrackType::Audio => cx.t("track_type.audio").to_string(),
            TrackType::Subtitles => cx.t("track_type.subtitles").to_string(),
        }
    }
}

/// An MKV track (video, audio, or subtitle).
#[derive(Debug, Clone)]
pub struct MkvTrack {
    pub track_id: u32,
    pub track_type: TrackType,
    pub codec_id: String,
    pub language: String,
    pub track_name: String,
    pub default_flag: bool,
    pub forced_flag: bool,
    /// Video pixel width (0 for non-video).
    pub pixel_width: u32,
    /// Video pixel height (0 for non-video).
    pub pixel_height: u32,
    /// Audio sampling frequency (0 for non-audio).
    pub audio_sample_rate: u32,
    /// Audio channels (0 for non-audio).
    pub audio_channels: u32,
    /// Delay in milliseconds.
    pub delay_ms: i64,
}

impl MkvTrack {
    pub fn display_text(&self, cx: &gpui::App) -> String {
        let mut parts = vec![crate::i18n::t_args(cx, "track.prefix", &[("id", &self.track_id.to_string())])];
        parts.push(self.track_type.display(cx));
        if !self.codec_id.is_empty() {
            parts.push(format!("({})", self.codec_id));
        }
        if !self.language.is_empty() && self.language != "und" {
            parts.push(format!("[{}]", self.language));
        }
        if !self.track_name.is_empty() {
            parts.push(format!("\"{}\"", self.track_name));
        }
        match self.track_type {
            TrackType::Video => {
                if self.pixel_width > 0 {
                    parts.push(format!("{}x{}", self.pixel_width, self.pixel_height));
                }
            }
            TrackType::Audio => {
                if self.audio_sample_rate > 0 {
                    parts.push(crate::i18n::t_args(cx, "track.audio_info", &[
                        ("rate", &self.audio_sample_rate.to_string()),
                        ("channels", &self.audio_channels.to_string()),
                    ]));
                }
            }
            _ => {}
        }
        if self.delay_ms != 0 {
            parts.push(crate::i18n::t_args(cx, "track.delay", &[("ms", &self.delay_ms.to_string())]));
        }
        if self.default_flag {
            parts.push(cx.t("track.flag_default").to_string());
        }
        if self.forced_flag {
            parts.push(cx.t("track.flag_forced").to_string());
        }
        parts.join(" ")
    }

    /// Guess a file extension based on codec_id.
    pub fn extension(&self) -> &str {
        let cid = self.codec_id.to_uppercase();
        match cid.as_str() {
            "V_MS/VFW/FOURCC" => "avi",
            "V_MPEG4/ISO/AVC" | "V_MPEG4/ISO/HEVC" => {
                if cid.contains("HEVC") { "hevc" } else { "h264" }
            }
            "V_MPEGH/ISO/HEVC" => "hevc",
            "V_VP8" => "ivf",
            "V_VP9" => "ivf",
            "V_AV1" => "ivf",
            "A_AAC" | "A_AAC/MPEG2/MAIN" | "A_AAC/MPEG4/MAIN" => "aac",
            "A_AC3" | "A_EAC3" => "ac3",
            "A_DTS" => "dts",
            "A_FLAC" => "flac",
            "A_MP3" | "A_MPEG/L3" => "mp3",
            "A_OPUS" => "opus",
            "A_VORBIS" => "ogg",
            "A_TRUEHD" => "thd",
            "A_PCM/INT/LIT" | "A_PCM/INT/BIG" | "A_PCM/FLOAT/IEEE" => "wav",
            "S_TEXT/UTF8" | "S_TEXT/ASCII" => "srt",
            "S_TEXT/SSA" | "S_TEXT/ASS" => "ass",
            "S_VOBSUB" => "sub",
            "S_HDMV/PGS" => "sup",
            "S_TEXT/USF" => "usf",
            "S_TEXT/WEBVTT" => "vtt",
            _ => {
                if cid.starts_with("V_") { "mkv" }
                else if cid.starts_with("A_") { "mka" }
                else if cid.starts_with("S_") { "srt" }
                else { "bin" }
            }
        }
    }
}

/// Chapter information.
#[derive(Debug, Clone)]
pub struct MkvChapter {
    pub chapter_count: u32,
}

impl MkvChapter {
    pub fn display_text(&self, cx: &gpui::App) -> String {
        crate::i18n::t_args(cx, "chapter.display", &[("count", &self.chapter_count.to_string())])
    }
}

/// An attachment inside the MKV container.
#[derive(Debug, Clone)]
pub struct MkvAttachment {
    pub id: u32,
    pub filename: String,
    pub mime_type: String,
    pub file_size: u64,
}

impl MkvAttachment {
    pub fn display_text(&self, cx: &gpui::App) -> String {
        crate::i18n::t_args(cx, "attachment.display", &[
            ("id", &self.id.to_string()),
            ("name", &self.filename),
            ("mime", &self.mime_type),
            ("size", &self.file_size.to_string()),
        ])
    }
}

/// Segment info (file-level metadata).
#[derive(Debug, Clone, Default)]
pub struct MkvSegmentInfo {
    pub muxing_app: String,
    pub writing_app: String,
    pub duration: String,
    pub date: String,
}

/// Represents a single segment/item parsed from an MKV file.
#[derive(Debug, Clone)]
pub enum MkvSegment {
    Track(MkvTrack),
    Chapter(MkvChapter),
    Attachment(MkvAttachment),
}

impl MkvSegment {
    pub fn display_text(&self, cx: &gpui::App) -> String {
        match self {
            MkvSegment::Track(t) => t.display_text(cx),
            MkvSegment::Chapter(c) => c.display_text(cx),
            MkvSegment::Attachment(a) => a.display_text(cx),
        }
    }
}

/// A parsed MKV file with all its segments.
#[derive(Debug, Clone)]
pub struct MkvFile {
    pub path: PathBuf,
    pub filename: String,
    pub segment_info: MkvSegmentInfo,
    pub segments: Vec<MkvSegment>,
}

/// Extraction mode for mkvextract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionMode {
    Tracks,
    Timecodes,
    Tags,
    CueSheet,
    Cues,
    TracksAndTimecodes,
    TracksAndCues,
    TracksAndCuesAndTimecodes,
    Chapters,
    Attachments,
}

impl ExtractionMode {
    pub fn all() -> &'static [ExtractionMode] {
        &[
            ExtractionMode::Tracks,
            ExtractionMode::Timecodes,
            ExtractionMode::Tags,
            ExtractionMode::CueSheet,
            ExtractionMode::Cues,
            ExtractionMode::TracksAndTimecodes,
            ExtractionMode::TracksAndCues,
            ExtractionMode::TracksAndCuesAndTimecodes,
            ExtractionMode::Chapters,
            ExtractionMode::Attachments,
        ]
    }

    pub fn label(&self, cx: &gpui::App) -> String {
        let key = match self {
            ExtractionMode::Tracks => "extraction_mode.tracks",
            ExtractionMode::Timecodes => "extraction_mode.timecodes",
            ExtractionMode::Tags => "extraction_mode.tags",
            ExtractionMode::CueSheet => "extraction_mode.cue_sheet",
            ExtractionMode::Cues => "extraction_mode.cues",
            ExtractionMode::TracksAndTimecodes => "extraction_mode.tracks_and_timecodes",
            ExtractionMode::TracksAndCues => "extraction_mode.tracks_and_cues",
            ExtractionMode::TracksAndCuesAndTimecodes => "extraction_mode.tracks_cues_timecodes",
            ExtractionMode::Chapters => "extraction_mode.chapters",
            ExtractionMode::Attachments => "extraction_mode.attachments",
        };
        cx.t(key).to_string()
    }

    /// Returns the i18n key for this mode (for matching on select).
    pub fn i18n_key(&self) -> &'static str {
        match self {
            ExtractionMode::Tracks => "extraction_mode.tracks",
            ExtractionMode::Timecodes => "extraction_mode.timecodes",
            ExtractionMode::Tags => "extraction_mode.tags",
            ExtractionMode::CueSheet => "extraction_mode.cue_sheet",
            ExtractionMode::Cues => "extraction_mode.cues",
            ExtractionMode::TracksAndTimecodes => "extraction_mode.tracks_and_timecodes",
            ExtractionMode::TracksAndCues => "extraction_mode.tracks_and_cues",
            ExtractionMode::TracksAndCuesAndTimecodes => "extraction_mode.tracks_cues_timecodes",
            ExtractionMode::Chapters => "extraction_mode.chapters",
            ExtractionMode::Attachments => "extraction_mode.attachments",
        }
    }
}

/// Chapter output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChapterType {
    Xml,
    Ogm,
    Cue,
}

impl ChapterType {
    pub fn all() -> &'static [ChapterType] {
        &[ChapterType::Xml, ChapterType::Ogm, ChapterType::Cue]
    }

    pub fn label(&self, cx: &gpui::App) -> String {
        let key = match self {
            ChapterType::Xml => "chapter_type.xml",
            ChapterType::Ogm => "chapter_type.ogm",
            ChapterType::Cue => "chapter_type.cue",
        };
        cx.t(key).to_string()
    }

    pub fn i18n_key(&self) -> &'static str {
        match self {
            ChapterType::Xml => "chapter_type.xml",
            ChapterType::Ogm => "chapter_type.ogm",
            ChapterType::Cue => "chapter_type.cue",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            ChapterType::Xml => "xml",
            ChapterType::Ogm => "txt",
            ChapterType::Cue => "cue",
        }
    }
}
