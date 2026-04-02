//! Wrapper around mkvmerge / mkvinfo / mkvextract CLI tools.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

use crate::model::*;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Helper to create a Command that hides the console window on Windows.
fn hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Locate the MKVToolNix installation directory.
/// Searches common paths on Windows.
pub fn detect_mkvtoolnix_path() -> Option<PathBuf> {
    // Try common Windows install locations
    let candidates = [
        r"C:\Program Files\MKVToolNix",
        r"C:\Program Files (x86)\MKVToolNix",
    ];
    for p in &candidates {
        let dir = PathBuf::from(p);
        if dir.join("mkvextract.exe").exists() {
            return Some(dir);
        }
    }

    // Try PATH
    if let Ok(output) = hidden_command(Path::new("where")).arg("mkvextract").output() {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout);
            if let Some(line) = s.lines().next() {
                if let Some(parent) = Path::new(line.trim()).parent() {
                    return Some(parent.to_path_buf());
                }
            }
        }
    }

    None
}

/// Run `mkvmerge -J <file>` to get JSON info about the MKV file.
pub fn identify_file(mkvtoolnix_path: &Path, mkv_file: &Path) -> Result<MkvFile, String> {
    let mkvmerge = mkvtoolnix_path.join("mkvmerge");
    let output = hidden_command(&mkvmerge)
        .arg("-J")
        .arg(mkv_file)
        .output()
        .map_err(|e| format!("Failed to run mkvmerge: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("mkvmerge failed: {}", stderr));
    }

    let json_str = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value =
        serde_json::from_str(&json_str).map_err(|e| format!("Failed to parse JSON: {}", e))?;

    parse_mkvmerge_json(&json, mkv_file)
}

fn parse_mkvmerge_json(json: &serde_json::Value, mkv_file: &Path) -> Result<MkvFile, String> {
    let filename = mkv_file
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();

    // Parse segment info from container
    let container = json.get("container").and_then(|c| c.get("properties"));
    let segment_info = MkvSegmentInfo {
        muxing_app: container
            .and_then(|c| c.get("muxing_application"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        writing_app: container
            .and_then(|c| c.get("writing_application"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        duration: container
            .and_then(|c| c.get("duration"))
            .map(|v| {
                let nanos = v.as_u64().unwrap_or(0);
                let total_secs = nanos / 1_000_000_000;
                let h = total_secs / 3600;
                let m = (total_secs % 3600) / 60;
                let s = total_secs % 60;
                format!("{:02}:{:02}:{:02}", h, m, s)
            })
            .unwrap_or_default(),
        date: container
            .and_then(|c| c.get("date_utc"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
    };

    let mut segments = Vec::new();

    // Parse tracks
    if let Some(tracks) = json.get("tracks").and_then(|v| v.as_array()) {
        for track in tracks {
            let props = track.get("properties");
            let track_type_str = track
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or_default();

            let track_type = match track_type_str {
                "video" => TrackType::Video,
                "audio" => TrackType::Audio,
                "subtitles" => TrackType::Subtitles,
                _ => continue,
            };

            let codec_id = props
                .and_then(|p| p.get("codec_id"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();

            let language = props
                .and_then(|p| p.get("language"))
                .and_then(|v| v.as_str())
                .unwrap_or("und")
                .to_string();

            let track_name = props
                .and_then(|p| p.get("track_name"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();

            let mkv_track = MkvTrack {
                track_id: track.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                track_type,
                codec_id,
                language,
                track_name,
                default_flag: props
                    .and_then(|p| p.get("default_track"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                forced_flag: props
                    .and_then(|p| p.get("forced_track"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                pixel_width: props
                    .and_then(|p| p.get("pixel_dimensions"))
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.split('x').next())
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0),
                pixel_height: props
                    .and_then(|p| p.get("pixel_dimensions"))
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.split('x').nth(1))
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0),
                audio_sample_rate: props
                    .and_then(|p| p.get("audio_sampling_frequency"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                audio_channels: props
                    .and_then(|p| p.get("audio_channels"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                delay_ms: props
                    .and_then(|p| p.get("minimum_timestamp"))
                    .and_then(|v| v.as_i64())
                    .map(|nanos| nanos / 1_000_000)
                    .unwrap_or(0),
            };

            segments.push(MkvSegment::Track(mkv_track));
        }
    }

    // Parse chapters
    if let Some(chapters) = json.get("chapters").and_then(|v| v.as_array()) {
        if !chapters.is_empty() {
            let total: u32 = chapters
                .iter()
                .map(|c| {
                    c.get("num_entries")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u32
                })
                .sum();
            let count = if total > 0 { total } else { chapters.len() as u32 };
            segments.push(MkvSegment::Chapter(MkvChapter {
                chapter_count: count,
            }));
        }
    }

    // Parse attachments
    if let Some(attachments) = json.get("attachments").and_then(|v| v.as_array()) {
        for att in attachments {
            let props = att.get("properties");
            let attachment = MkvAttachment {
                id: att.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                filename: att
                    .get("file_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                mime_type: att
                    .get("content_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                file_size: props
                    .and_then(|p| p.get("size"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0),
            };
            segments.push(MkvSegment::Attachment(attachment));
        }
    }

    Ok(MkvFile {
        path: mkv_file.to_path_buf(),
        filename,
        segment_info,
        segments,
    })
}

/// Build the mkvextract command arguments for extracting tracks from a file.
pub fn build_extract_tracks_args(
    mkv_file: &Path,
    tracks: &[(u32, PathBuf)], // (track_id, output_path)
) -> Vec<String> {
    let mut args = vec![
        mkv_file.to_string_lossy().to_string(),
        "tracks".to_string(),
    ];
    for (id, output) in tracks {
        args.push(format!("{}:{}", id, output.to_string_lossy()));
    }
    args
}

/// Build args for extracting chapters.
pub fn build_extract_chapters_args(
    mkv_file: &Path,
    output_path: &Path,
    chapter_type: ChapterType,
) -> Vec<String> {
    let mut args = vec![
        mkv_file.to_string_lossy().to_string(),
        "chapters".to_string(),
    ];
    match chapter_type {
        ChapterType::Xml => {} // default
        ChapterType::Ogm => {
            args.push("--simple".to_string());
        }
        ChapterType::Cue => {
            args.push("--simple".to_string());
        }
    }
    args.push(output_path.to_string_lossy().to_string());
    args
}

/// Build args for extracting attachments.
pub fn build_extract_attachments_args(
    mkv_file: &Path,
    attachments: &[(u32, PathBuf)], // (attachment_id, output_path)
) -> Vec<String> {
    let mut args = vec![
        mkv_file.to_string_lossy().to_string(),
        "attachments".to_string(),
    ];
    for (id, output) in attachments {
        args.push(format!("{}:{}", id, output.to_string_lossy()));
    }
    args
}

/// Build args for extracting tags.
pub fn build_extract_tags_args(mkv_file: &Path, output_path: &Path) -> Vec<String> {
    vec![
        mkv_file.to_string_lossy().to_string(),
        "tags".to_string(),
        output_path.to_string_lossy().to_string(),
    ]
}

/// Build args for extracting timecodes.
pub fn build_extract_timecodes_args(
    mkv_file: &Path,
    tracks: &[(u32, PathBuf)],
) -> Vec<String> {
    let mut args = vec![
        mkv_file.to_string_lossy().to_string(),
        "timestamps_v2".to_string(),
    ];
    for (id, output) in tracks {
        args.push(format!("{}:{}", id, output.to_string_lossy()));
    }
    args
}

/// Build args for extracting cues.
pub fn build_extract_cues_args(
    mkv_file: &Path,
    tracks: &[(u32, PathBuf)],
) -> Vec<String> {
    let mut args = vec![
        mkv_file.to_string_lossy().to_string(),
        "cues".to_string(),
    ];
    for (id, output) in tracks {
        args.push(format!("{}:{}", id, output.to_string_lossy()));
    }
    args
}

/// Build args for extracting cue sheet.
pub fn build_extract_cuesheet_args(mkv_file: &Path, output_path: &Path) -> Vec<String> {
    vec![
        mkv_file.to_string_lossy().to_string(),
        "cuesheet".to_string(),
        output_path.to_string_lossy().to_string(),
    ]
}

/// Run mkvextract with the given arguments, streaming progress via a callback.
/// Returns Ok(()) on success or an error string.
pub fn run_mkvextract(
    mkvtoolnix_path: &Path,
    args: &[String],
    on_progress: impl Fn(u8) + Send,
) -> Result<(), String> {
    let mkvextract = mkvtoolnix_path.join("mkvextract");
    let mut child = hidden_command(&mkvextract)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to run mkvextract: {}", e))?;

    // Read stderr for progress
    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            if let Ok(line) = line {
                // mkvextract outputs "Progress: XX%"
                if let Some(pct_str) = line.strip_prefix("Progress: ") {
                    if let Some(pct_str) = pct_str.strip_suffix('%') {
                        if let Ok(pct) = pct_str.trim().parse::<u8>() {
                            on_progress(pct);
                        }
                    }
                }
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed to wait on mkvextract: {}", e))?;

    if status.success() {
        on_progress(100);
        Ok(())
    } else {
        Err(format!("mkvextract exited with code {:?}", status.code()))
    }
}
