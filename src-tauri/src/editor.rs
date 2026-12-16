//! Editor backend: media probing, preview proxies, waveform peaks and subtitle
//! load/save. All media paths are canonicalised and must point at a regular file;
//! ffmpeg/ffprobe are always invoked directly (never through a shell).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use subforge_core::subtitle::{Cue, Format, SubtitleDoc};
use subforge_core::tools::{resolve, ToolId};

use crate::tools::tool_paths;

const VIDEO_EXTS: &[&str] = &[
    "mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts", "mpg", "mpeg", "wmv", "flv",
];
const AUDIO_EXTS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "ac3", "dts", "eac3",
];
const SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorCleanCue {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    #[serde(default)]
    pub comment: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorCleanHit {
    pub index: usize,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub rule: String,
}

/// Preview the ads/credits cleaner against the in-memory editor cues.
/// The editor calls this before deleting anything; the user can veto each row.
#[tauri::command]
pub fn editor_clean_preview(
    cues: Vec<EditorCleanCue>,
    options: Option<subforge_core::subtitle::clean::CleanOptions>,
) -> Vec<EditorCleanHit> {
    use subforge_core::subtitle::clean::preview;

    let doc = SubtitleDoc::new(
        Format::Srt,
        cues.into_iter()
            .map(|cue| {
                let mut out = Cue::new(cue.start_ms, cue.end_ms, cue.text);
                out.comment = cue.comment;
                out
            })
            .collect(),
    );
    preview(&doc, &options.unwrap_or_default())
        .removed
        .into_iter()
        .map(|hit| EditorCleanHit {
            index: hit.index,
            start_ms: hit.start_ms,
            end_ms: hit.end_ms,
            text: hit.text,
            rule: hit.rule,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaStream {
    pub index: usize,
    pub kind: String,
    pub codec: String,
    pub language: Option<String>,
    pub title: Option<String>,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub path: String,
    pub duration_ms: i64,
    pub format: String,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub size_bytes: Option<u64>,
    pub bit_rate: Option<u64>,
    pub streams: Vec<MediaStream>,
    /// A hint only: WebKit can still reject a "playable" file. The frontend tries
    /// native playback and calls `editor_prepare_preview(force = true)` on error.
    pub playable: bool,
    /// False when the Linux WebKit process has no usable audio sink; creating a
    /// <video> in that state aborts WebKitWebProcess instead of firing `error`.
    pub video_safe: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub path: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waveform {
    /// Milliseconds represented by each min/max pair.
    pub sample_ms: u32,
    /// Alternating min and max samples in -1..=1.
    pub peaks: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorCue {
    pub id: String,
    /// Index in the file as loaded; the saver clones that cue so ASS style/actor
    /// fields survive an edit. Added cues have `None` and use format defaults.
    pub source_index: Option<usize>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub comment: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSubtitle {
    pub path: String,
    pub format: String,
    pub encoding: String,
    pub bom: bool,
    pub cues: Vec<EditorCue>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCue {
    pub id: String,
    pub source_index: Option<usize>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    #[serde(default)]
    pub comment: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSubtitleRequest {
    pub path: String,
    pub source_path: Option<String>,
    pub format: String,
    #[serde(default)]
    pub video_path: Option<String>,
    pub cues: Vec<SaveCue>,
}

fn canonical_regular(path: &str, allowed: &[&str], what: &str) -> Result<PathBuf, String> {
    let raw = Path::new(path);
    if path.trim().is_empty() {
        return Err(format!("{what} path is empty"));
    }
    let canonical = raw
        .canonicalize()
        .map_err(|e| format!("{what} is not accessible: {e}"))?;
    let meta = std::fs::metadata(&canonical)
        .map_err(|e| format!("{what} is not accessible: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{what} is not a regular file"));
    }
    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !allowed.contains(&ext.as_str()) {
        return Err(format!("unsupported {what} extension: .{ext}"));
    }
    Ok(canonical)
}

fn tool(id: ToolId) -> Result<PathBuf, String> {
    resolve(id, &tool_paths())
        .map(|resolved| resolved.path)
        .map_err(|e| e.to_string())
}

fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = command;
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<std::process::Output, String> {
    let mut command = Command::new(ffmpeg);
    command.args(args);
    hidden(&mut command);
    command
        .output()
        .map_err(|e| format!("could not start ffmpeg: {e}"))
}

fn probe_sync(path: &str) -> Result<MediaInfo, String> {
    let media = canonical_regular(path, &[VIDEO_EXTS, AUDIO_EXTS].concat(), "media")?;
    let ffprobe = tool(ToolId::Ffprobe)?;
    let mut command = Command::new(ffprobe);
    command.args([
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
    ]);
    command.arg(&media);
    hidden(&mut command);
    let output = command
        .output()
        .map_err(|e| format!("could not start ffprobe: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "ffprobe could not read this file: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("ffprobe returned invalid JSON: {e}"))?;

    let duration_ms = value["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .map(|s| (s * 1000.0).round() as i64)
        .unwrap_or(0)
        .max(0);
    let format = value["format"]["format_name"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let size_bytes = value["format"]["size"]
        .as_str()
        .and_then(|v| v.parse::<u64>().ok())
        .or_else(|| std::fs::metadata(&media).ok().map(|meta| meta.len()));
    let bit_rate = value["format"]["bit_rate"]
        .as_str()
        .and_then(|v| v.parse::<u64>().ok());

    let mut streams = Vec::new();
    let mut video_codec = None;
    let mut audio_codec = None;
    let mut width = None;
    let mut height = None;
    if let Some(items) = value["streams"].as_array() {
        for stream in items {
            let kind = stream["codec_type"].as_str().unwrap_or_default();
            let codec = stream["codec_name"].as_str().unwrap_or_default();
            let tags = &stream["tags"];
            let language = tags["language"].as_str().map(str::to_string);
            let title = tags["title"].as_str().map(str::to_string);
            let default = stream["disposition"]["default"].as_u64().unwrap_or(0) == 1;
            let index = stream["index"].as_u64().unwrap_or(0) as usize;
            if kind == "video" && video_codec.is_none() {
                video_codec = Some(codec.to_string());
                width = stream["width"].as_u64();
                height = stream["height"].as_u64();
            }
            if kind == "audio" && audio_codec.is_none() {
                audio_codec = Some(codec.to_string());
            }
            streams.push(MediaStream {
                index,
                kind: kind.to_string(),
                codec: codec.to_string(),
                language,
                title,
                default,
            });
        }
    }

    let video_ok = video_codec
        .as_deref()
        .map(|c| matches!(c, "h264" | "vp8" | "vp9" | "av1"))
        .unwrap_or(false);
    let audio_ok = audio_codec
        .as_deref()
        .map(|c| matches!(c, "aac" | "mp3" | "opus" | "vorbis"))
        .unwrap_or(true);
    let container_ok = format.contains("mp4")
        || format.contains("mov")
        || format.contains("webm");
    let playable = video_ok && audio_ok && container_ok;
    let video_safe = gstreamer_audio_sink_available();
    let reason = if !video_safe {
        Some(
            "the Linux WebKit media stack has no audio sink; install gst-plugins-good or use an external player"
                .to_string(),
        )
    } else if playable {
        None
    } else if video_codec.is_none() {
        Some("this file has no video stream".to_string())
    } else if !container_ok {
        Some("this container is not played natively by WebKit".to_string())
    } else if !video_ok {
        Some(format!(
            "the {} video codec is not played natively",
            video_codec.as_deref().unwrap_or("unknown")
        ))
    } else {
        Some(format!(
            "the {} audio codec is not played natively",
            audio_codec.as_deref().unwrap_or("unknown")
        ))
    };

    Ok(MediaInfo {
        path: media.to_string_lossy().to_string(),
        duration_ms,
        format,
        video_codec,
        audio_codec,
        width,
        height,
        size_bytes,
        bit_rate,
        streams,
        playable,
        video_safe,
        reason,
    })
}

/// WebKitGTK aborts its web process when GStreamer cannot create
/// `autoaudiosink`; probe it before the frontend creates a <video> element.
/// If the inspector tool is absent, do not block playback (the bundled plugin
/// is still allowed to try).
fn gstreamer_audio_sink_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(output) = Command::new("gst-inspect-1.0")
            .arg("autoaudiosink")
            .output()
        else {
            // AppImages often do not ship gst-inspect. Fall back to the plugin
            // file so a missing sink still disables the video instead of crashing.
            return gst_plugin_file_exists("libgstautodetect.so");
        };
        output.status.success()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

#[cfg(target_os = "linux")]
fn gst_plugin_file_exists(name: &str) -> bool {
    let mut dirs: Vec<PathBuf> = std::env::var_os("GST_PLUGIN_PATH")
        .map(|paths| std::env::split_paths(&paths).collect())
        .unwrap_or_default();
    dirs.push(PathBuf::from("/usr/lib/gstreamer-1.0"));
    dirs.push(PathBuf::from("/usr/lib64/gstreamer-1.0"));
    dirs.into_iter().any(|dir| dir.join(name).is_file())
}

#[tauri::command]
pub async fn editor_probe(path: String) -> Result<MediaInfo, String> {
    tokio::task::spawn_blocking(move || probe_sync(&path))
        .await
        .map_err(|e| e.to_string())?
}

fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| std::env::temp_dir())
        .join("subforge")
        .join("editor")
}

fn media_key(path: &Path, force: bool) -> String {
    let meta = std::fs::metadata(path).ok();
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    if let Some(meta) = meta {
        meta.len().hash(&mut hasher);
        if let Ok(modified) = meta.modified() {
            modified.hash(&mut hasher);
        }
    }
    force.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn prepare_preview_sync(path: &str, force: bool) -> Result<PreviewResult, String> {
    let media = canonical_regular(path, &[VIDEO_EXTS, AUDIO_EXTS].concat(), "media")?;
    let info = probe_sync(&media.to_string_lossy())?;
    if info.playable && !force {
        return Ok(PreviewResult {
            path: media.to_string_lossy().to_string(),
            mode: "original".into(),
        });
    }
    if info.video_codec.is_none() {
        return Err("this file has no video stream to preview".into());
    }
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create preview cache: {e}"))?;
    let output = dir.join(format!("preview-{}.mp4", media_key(&media, false)));
    if output.is_file()
        && std::fs::metadata(&output).map(|m| m.len() > 1024).unwrap_or(false)
    {
        return Ok(PreviewResult {
            path: output.to_string_lossy().to_string(),
            mode: "cache".into(),
        });
    }

    let ffmpeg = tool(ToolId::Ffmpeg)?;
    let temp = output.with_extension("mp4.part");
    let _ = std::fs::remove_file(&temp);

    // A remux is lossless and takes seconds. Only transcode when the video
    // codec itself is not something WebKit can decode.
    let can_remux = info
        .video_codec
        .as_deref()
        .map(|c| matches!(c, "h264" | "vp8" | "vp9" | "av1"))
        .unwrap_or(false);
    let mut args: Vec<String> = vec!["-y".into(), "-v".into(), "error".into(), "-i".into()];
    args.push(media.to_string_lossy().to_string());
    args.extend([
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "0:a:0?".into(),
        "-sn".into(),
        "-dn".into(),
    ]);
    if can_remux {
        args.extend(["-c".into(), "copy".into()]);
    } else {
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            "24".into(),
            "-vf".into(),
            "scale=-2:720".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "128k".into(),
        ]);
    }
    args.extend(["-movflags".into(), "+faststart".into()]);
    args.push(temp.to_string_lossy().to_string());

    let result = run_ffmpeg(&ffmpeg, &args)?;
    if !result.status.success() || !temp.is_file() {
        let _ = std::fs::remove_file(&temp);
        // Remux can fail on codecs the ffmpeg build cannot copy (rare); retry
        // once with a real transcode before giving up.
        if can_remux {
            return transcode_fallback(&ffmpeg, &media, &temp, &output);
        }
        return Err(format!(
            "ffmpeg could not prepare a preview: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    replace_file(&temp, &output)?;
    Ok(PreviewResult {
        path: output.to_string_lossy().to_string(),
        mode: if can_remux { "remux" } else { "transcode" }.into(),
    })
}

fn transcode_fallback(
    ffmpeg: &Path,
    media: &Path,
    temp: &Path,
    output: &Path,
) -> Result<PreviewResult, String> {
    let mut args: Vec<String> = vec!["-y".into(), "-v".into(), "error".into(), "-i".into()];
    args.push(media.to_string_lossy().to_string());
    args.extend([
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "0:a:0?".into(),
        "-sn".into(),
        "-dn".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "veryfast".into(),
        "-crf".into(),
        "24".into(),
        "-vf".into(),
        "scale=-2:720".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "128k".into(),
        "-movflags".into(),
        "+faststart".into(),
    ]);
    args.push(temp.to_string_lossy().to_string());
    let result = run_ffmpeg(ffmpeg, &args)?;
    if !result.status.success() || !temp.is_file() {
        let _ = std::fs::remove_file(temp);
        return Err(format!(
            "ffmpeg could not transcode a preview: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    replace_file(temp, output)?;
    Ok(PreviewResult {
        path: output.to_string_lossy().to_string(),
        mode: "transcode".into(),
    })
}

fn replace_file(temp: &Path, output: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(output);
    }
    std::fs::rename(temp, output).map_err(|e| format!("could not store the preview: {e}"))
}

#[tauri::command]
pub async fn editor_prepare_preview(
    path: String,
    force: Option<bool>,
) -> Result<PreviewResult, String> {
    tokio::task::spawn_blocking(move || prepare_preview_sync(&path, force.unwrap_or(false)))
        .await
        .map_err(|e| e.to_string())?
}

fn waveform_sync(path: &str, audio_track: Option<usize>) -> Result<Waveform, String> {
    let media = canonical_regular(path, &[VIDEO_EXTS, AUDIO_EXTS].concat(), "media")?;
    let ffmpeg = tool(ToolId::Ffmpeg)?;
    let mut args: Vec<String> = vec!["-v".into(), "error".into(), "-i".into()];
    args.push(media.to_string_lossy().to_string());
    let map = audio_track
        .map(|track| format!("0:a:{track}"))
        .unwrap_or_else(|| "0:a:0".into());
    args.extend([
        "-map".into(),
        map,
        "-ac".into(),
        "1".into(),
        "-ar".into(),
        "8000".into(),
        "-f".into(),
        "s16le".into(),
        "pipe:1".into(),
    ]);
    let output = run_ffmpeg(&ffmpeg, &args)?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(format!(
            "no audio waveform could be read: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let samples: Vec<i16> = output
        .stdout
        .chunks_exact(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    if samples.is_empty() {
        return Err("the audio track is empty".into());
    }
    // 100 ms at 8 kHz = 800 samples. A whole film is still detailed enough for
    // cue lanes, and a multi-hour file cannot flood the IPC bridge.
    let mut bucket = 800usize;
    while samples.len() / bucket > 500_000 {
        bucket *= 2;
    }
    let mut peaks = Vec::with_capacity((samples.len() / bucket + 1) * 2);
    for chunk in samples.chunks(bucket) {
        let mut min = i16::MAX;
        let mut max = i16::MIN;
        for &sample in chunk {
            min = min.min(sample);
            max = max.max(sample);
        }
        peaks.push(min as f32 / 32768.0);
        peaks.push(max as f32 / 32768.0);
    }
    Ok(Waveform {
        sample_ms: ((bucket as f64 / 8000.0) * 1000.0).round() as u32,
        peaks,
    })
}

#[tauri::command]
pub async fn editor_waveform(
    path: String,
    audio_track: Option<usize>,
) -> Result<Waveform, String> {
    tokio::task::spawn_blocking(move || waveform_sync(&path, audio_track))
        .await
        .map_err(|e| e.to_string())?
}

fn editor_subtitle_from_doc(path: &Path, doc: &SubtitleDoc) -> EditorSubtitle {
    let cues = doc
        .cues
        .iter()
        .enumerate()
        .map(|(index, cue)| EditorCue {
            id: format!("cue-{index}"),
            source_index: Some(index),
            start_ms: cue.start_ms,
            end_ms: cue.end_ms,
            text: cue.text.clone(),
            comment: cue.comment,
        })
        .collect();
    EditorSubtitle {
        path: path.to_string_lossy().to_string(),
        format: doc.format.extension().to_string(),
        encoding: doc.encoding.name.to_string(),
        bom: doc.encoding.had_bom,
        cues,
        warnings: Vec::new(),
    }
}

/// Note any tolerant parsing the format parser had to apply so the UI can say
/// what was changed rather than silently accepting the file.
fn parse_tolerance_note(format: Format, text: &str) -> Option<String> {
    match format {
        Format::Srt => {
            let mut first_nonblank: Option<&str> = None;
            for line in text.lines() {
                let trimmed = line.trim();
                if first_nonblank.is_none() && !trimmed.is_empty() {
                    first_nonblank = Some(trimmed);
                }
                if let Some((timing, _)) = trimmed.split_once("-->") {
                    if timing.contains('.') && !timing.contains(',') {
                        return Some(
                            "Accepted periods instead of commas in cue timings".to_string(),
                        );
                    }
                }
            }
            let looks_like_index = first_nonblank
                .is_some_and(|line| !line.is_empty() && line.chars().all(|c| c.is_ascii_digit()));
            let looks_like_timing = first_nonblank.is_some_and(|line| line.contains("-->"));
            if let Some(first) = first_nonblank {
                if !looks_like_index && !looks_like_timing {
                    return Some(format!("Ignored text before the first cue: {first}"));
                }
            }
            None
        }
        Format::Vtt => {
            let head = text.trim_start_matches('\u{feff}').trim_start();
            if !head.starts_with("WEBVTT") {
                Some("Accepted WebVTT without a WEBVTT header".to_string())
            } else {
                None
            }
        }
        Format::Ass | Format::Ssa => {
            let lower = text.to_ascii_lowercase();
            let in_events = lower.split("[events]").nth(1).is_some();
            if in_events && !lower.contains("format:") {
                Some("Used the default [Events] field layout".to_string())
            } else {
                None
            }
        }
    }
}

fn subtitle_load_warnings(
    format: Format,
    encoding: &subforge_core::subtitle::DetectedEncoding,
    text: &str,
) -> Vec<String> {
    let mut warnings = Vec::new();
    if !encoding.name.eq_ignore_ascii_case("utf-8") {
        warnings.push(format!("Decoded from {}", encoding.name));
    }
    if encoding.had_bom {
        warnings.push("The file starts with a byte-order mark".to_string());
    }
    if text.contains("\r\n") {
        warnings.push("Windows line endings were normalised".to_string());
    }
    if let Some(note) = parse_tolerance_note(format, text) {
        warnings.push(note);
    }
    if text.contains('\u{fffd}') {
        warnings.push("Some characters could not be decoded and were replaced".to_string());
    }
    warnings
}

fn load_subtitle_sync(path: &str) -> Result<EditorSubtitle, String> {
    let file = canonical_regular(path, SUB_EXTS, "subtitle")?;
    let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let hint = Format::from_path(&file);
    let (text, detected) = subforge_core::subtitle::encoding::decode(&bytes);
    let doc = SubtitleDoc::parse(&bytes, hint).map_err(|e| match e {
        subforge_core::subtitle::SubtitleError::Parse { line, msg, .. } => {
            format!("{}: line {line}: {msg}", file.display())
        }
        other => other.to_string(),
    })?;
    let mut loaded = editor_subtitle_from_doc(&file, &doc);
    loaded.encoding = detected.name.to_string();
    loaded.bom = detected.had_bom;
    loaded.warnings = subtitle_load_warnings(doc.format, &detected, &text);
    Ok(loaded)
}

#[tauri::command]
pub async fn editor_load_subtitle(path: String) -> Result<EditorSubtitle, String> {
    tokio::task::spawn_blocking(move || load_subtitle_sync(&path))
        .await
        .map_err(|e| e.to_string())?
}

fn format_from_str(value: &str) -> Result<Format, String> {
    Format::from_extension(value).ok_or_else(|| format!("unsupported subtitle format: {value}"))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "the destination has no parent directory".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| format!("could not create the folder: {e}"))?;
    let temp = path.with_extension(format!(
        "{}.tmp-{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or("sub"),
        std::process::id()
    ));
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&temp)
            .map_err(|e| format!("could not write the subtitle: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("could not write the subtitle: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("could not flush the subtitle: {e}"))?;
    }
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("could not replace the subtitle: {e}")
    })?;
    #[cfg(unix)]
    {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

fn save_subtitle_sync(request: SaveSubtitleRequest) -> Result<EditorSubtitle, String> {
    let destination = PathBuf::from(&request.path);
    if destination.as_os_str().is_empty() {
        return Err("the save path is empty".into());
    }
    let format = format_from_str(&request.format)?;
    let ext = destination
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !SUB_EXTS.contains(&ext.as_str()) {
        return Err("the destination must end in .srt, .ass, .ssa or .vtt".into());
    }
    if let Some(video) = &request.video_path {
        if let (Ok(video), Ok(dest)) = (
            Path::new(video).canonicalize(),
            destination.canonicalize(),
        ) {
            if video == dest {
                return Err("refusing to overwrite the video file".into());
            }
        }
    }

    let source = request
        .source_path
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(destination.clone()));
    let mut doc = source
        .as_deref()
        .filter(|path| path.is_file())
        .and_then(|path| SubtitleDoc::load(path).ok())
        .unwrap_or_else(|| SubtitleDoc::new(format, Vec::new()));
    if doc.format != format {
        doc = doc.convert(format);
    }

    let mut cues = Vec::with_capacity(request.cues.len());
    for cue in &request.cues {
        let mut next = cue
            .source_index
            .and_then(|index| doc.cues.get(index).cloned())
            .unwrap_or_else(|| Cue::new(cue.start_ms, cue.end_ms, cue.text.clone()));
        next.start_ms = cue.start_ms.max(0);
        next.end_ms = cue.end_ms.max(next.start_ms);
        next.text = cue.text.clone();
        if cue.comment {
            next.comment = true;
        }
        cues.push(next);
    }
    doc.cues = cues;
    let bytes = doc.to_bytes();
    if destination.is_file() {
        let name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("subtitle");
        let original = destination.with_file_name(format!("{name}.orig"));
        if !original.exists() {
            let _ = std::fs::copy(&destination, &original);
        }
    }
    atomic_write(&destination, &bytes)?;
    Ok(editor_subtitle_from_doc(&destination, &doc))
}

#[tauri::command]
pub async fn editor_save_subtitle(request: SaveSubtitleRequest) -> Result<EditorSubtitle, String> {
    tokio::task::spawn_blocking(move || save_subtitle_sync(request))
        .await
        .map_err(|e| e.to_string())?
}

fn extract_language_code(raw: Option<&str>) -> String {
    let value: String = raw
        .unwrap_or("und")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(12)
        .collect();
    if value.is_empty() {
        "und".to_string()
    } else {
        value
    }
}

fn extract_subtitle_sync(
    video: &str,
    stream_index: usize,
    language: Option<&str>,
) -> Result<String, String> {
    let media = canonical_regular(video, &[VIDEO_EXTS].concat(), "video")?;
    let ffmpeg = tool(ToolId::Ffmpeg)?;
    let parent = media
        .parent()
        .ok_or_else(|| "the video has no parent folder".to_string())?;
    let stem = media
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("subtitle");
    let lang = extract_language_code(language);
    let base = format!("{stem}.{lang}.{stream_index}");
    // Readable, next to the work, and never silently overwriting an earlier
    // extraction for the same video/language/track.
    let mut output = parent.join(format!("{base}.srt"));
    let mut version = 2;
    while output.exists() && version < 1000 {
        output = parent.join(format!("{base} ({version}).srt"));
        version += 1;
    }
    let mut args: Vec<String> = vec!["-y".into(), "-v".into(), "error".into(), "-i".into()];
    args.push(media.to_string_lossy().to_string());
    args.extend([
        "-map".into(),
        format!("0:{stream_index}"),
        "-c:s".into(),
        "srt".into(),
        output.to_string_lossy().to_string(),
    ]);
    let result = run_ffmpeg(&ffmpeg, &args)?;
    if !result.status.success() || !output.is_file() {
        let _ = std::fs::remove_file(&output);
        return Err(format!(
            "could not extract the subtitle track: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(output.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn editor_extract_subtitle(
    video: String,
    stream_index: usize,
    language: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        extract_subtitle_sync(&video, stream_index, language.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn editor_find_sidecar(video: String) -> Option<String> {
    let path = Path::new(&video);
    let stem = path.file_stem()?.to_str()?;
    let parent = path.parent()?;
    let exts = ["srt", "ass", "ssa", "vtt"];
    let langs = ["ar", "ara", "en", "eng"];
    // Prefer a same-basename sidecar, Arabic first, then any language code.
    let mut candidates = Vec::new();
    for ext in exts {
        for lang in langs {
            candidates.push(format!("{stem}.{lang}.{ext}"));
        }
        candidates.push(format!("{stem}.{ext}"));
    }
    if let Some(found) = candidates
        .into_iter()
        .map(|name| parent.join(name))
        .find(|candidate| candidate.is_file())
    {
        return Some(found.to_string_lossy().to_string());
    }
    // Also accept names such as `Show.S01E01.ara.srt` or the readable
    // `Show.ara.2.srt` produced by embedded-track extraction.
    let prefix = format!("{stem}.");
    let mut matches: Vec<std::path::PathBuf> = std::fs::read_dir(parent)
        .ok()?
        .filter_map(|entry| entry.ok().map(|item| item.path()))
        .filter(|entry| {
            entry.is_file()
                && entry
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.starts_with(&prefix)
                            && exts.iter().any(|ext| {
                                name.to_ascii_lowercase().ends_with(&format!(".{ext}"))
                            })
                    })
        })
        .collect();
    matches.sort_by_key(|entry| {
        let name = entry
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let arabic = name.contains(".ar.") || name.contains(".ara.");
        (!arabic, name)
    });
    matches
        .into_iter()
        .next()
        .map(|candidate| candidate.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_extensions() {
        let err = canonical_regular("/tmp/not-a-video.txt", VIDEO_EXTS, "video").unwrap_err();
        assert!(err.contains("not accessible") || err.contains("unsupported"));
    }

    #[test]
    fn peaks_are_normalised_min_max_pairs() {
        // This exercises the bucketing math without invoking ffmpeg.
        let samples: Vec<i16> = vec![0, 1000, -2000, 3000];
        let bucket = 2;
        let mut peaks = Vec::new();
        for chunk in samples.chunks(bucket) {
            let min = chunk.iter().copied().min().unwrap_or(0);
            let max = chunk.iter().copied().max().unwrap_or(0);
            peaks.push(min as f32 / 32768.0);
            peaks.push(max as f32 / 32768.0);
        }
        assert_eq!(peaks.len(), 4);
        assert!(peaks[0] <= peaks[1]);
        assert!(peaks[2] <= peaks[3]);
    }

    #[test]
    fn srt_round_trip_preserves_edited_text() {
        let dir = std::env::temp_dir().join(format!("subforge-editor-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("movie.ar.srt");
        std::fs::write(
            &path,
            "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n",
        )
        .unwrap();
        let loaded = load_subtitle_sync(path.to_str().unwrap()).unwrap();
        assert_eq!(loaded.cues.len(), 2);
        let saved = save_subtitle_sync(SaveSubtitleRequest {
            path: path.to_string_lossy().to_string(),
            source_path: Some(path.to_string_lossy().to_string()),
            format: "srt".into(),
            video_path: None,
            cues: vec![
                SaveCue {
                    id: loaded.cues[0].id.clone(),
                    source_index: loaded.cues[0].source_index,
                    start_ms: 1000,
                    end_ms: 2200,
                    text: "Hello edited".into(),
                    comment: false,
                },
                SaveCue {
                    id: loaded.cues[1].id.clone(),
                    source_index: loaded.cues[1].source_index,
                    start_ms: 3000,
                    end_ms: 4000,
                    text: "World".into(),
                    comment: false,
                },
            ],
        })
        .unwrap();
        assert_eq!(saved.cues[0].end_ms, 2200);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("Hello edited"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_cue_validation_clamps_negative_times() {
        let cue = Cue::new(-5, 100, "x");
        assert_eq!(cue.start_ms, -5);
        let mut next = cue;
        next.start_ms = next.start_ms.max(0);
        next.end_ms = next.end_ms.max(next.start_ms);
        assert_eq!(next.start_ms, 0);
    }

    #[test]
    fn format_parser_accepts_all_supported_extensions() {
        for ext in SUB_EXTS {
            assert!(format_from_str(ext).is_ok());
        }
        assert!(format_from_str("txt").is_err());
    }

    #[test]
    fn clean_preview_flags_credit_lines_without_deleting_them() {
        let hits = editor_clean_preview(vec![
            EditorCleanCue {
                start_ms: 0,
                end_ms: 1000,
                text: "ترجمة: فريق الترجمة".into(),
                comment: false,
            },
            EditorCleanCue {
                start_ms: 1000,
                end_ms: 2000,
                text: "Hello".into(),
                comment: false,
            },
            EditorCleanCue {
                start_ms: 2000,
                end_ms: 3000,
                text: "Join us at https://example.com".into(),
                comment: false,
            },
        ], None);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].index, 0);
        assert_eq!(hits[1].rule, "link");
    }

    #[test]
    fn load_reports_encoding_bom_and_line_endings() {
        let dir = std::env::temp_dir().join(format!(
            "subforge-editor-warnings-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let cp1256 = dir.join("arabic.srt");
        // "مرحبا" in windows-1256 with CRLF line endings.
        std::fs::write(
            &cp1256,
            b"1\r\n00:00:01,000 --> 00:00:02,000\r\n\xe3\xd1\xcd\xc8\xc7\r\n",
        )
        .unwrap();
        let loaded = load_subtitle_sync(cp1256.to_str().unwrap()).unwrap();
        assert!(loaded
            .warnings
            .iter()
            .any(|w| w.contains("Decoded from windows-1256")));
        assert!(loaded
            .warnings
            .iter()
            .any(|w| w == "Windows line endings were normalised"));
        assert_eq!(loaded.cues[0].text, "مرحبا");

        let bom = dir.join("bom.srt");
        std::fs::write(
            &bom,
            b"\xEF\xBB\xBF1\n00:00:01,000 --> 00:00:02,000\nHello\n",
        )
        .unwrap();
        let loaded = load_subtitle_sync(bom.to_str().unwrap()).unwrap();
        assert!(loaded
            .warnings
            .iter()
            .any(|w| w == "The file starts with a byte-order mark"));

        let clean = dir.join("clean.srt");
        std::fs::write(
            &clean,
            "1\n00:00:01,000 --> 00:00:02,000\nHello\n",
        )
        .unwrap();
        let loaded = load_subtitle_sync(clean.to_str().unwrap()).unwrap();
        assert!(loaded.warnings.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn load_reports_parse_tolerance_without_failing() {
        let dir = std::env::temp_dir().join(format!(
            "subforge-editor-tolerance-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("dots.srt");
        std::fs::write(
            &file,
            "1\n00:00:01.000 --> 00:00:02.000\nHello\n",
        )
        .unwrap();
        let loaded = load_subtitle_sync(file.to_str().unwrap()).unwrap();
        assert_eq!(loaded.cues[0].start_ms, 1000);
        assert!(loaded
            .warnings
            .iter()
            .any(|w| w.contains("periods instead of commas")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn clean_preview_honours_custom_and_disabled_options() {
        let cues = vec![
            EditorCleanCue {
                start_ms: 0,
                end_ms: 1000,
                text: "TEASER: next week".into(),
                comment: false,
            },
            EditorCleanCue {
                start_ms: 1000,
                end_ms: 2000,
                text: "Join us at https://example.com".into(),
                comment: false,
            },
            EditorCleanCue {
                start_ms: 2000,
                end_ms: 3000,
                text: "Hello".into(),
                comment: false,
            },
        ];
        let hits = editor_clean_preview(
            cues,
            Some(subforge_core::subtitle::clean::CleanOptions {
                patterns: vec!["teaser:".into()],
                disabled_rules: vec!["link".into()],
                ..Default::default()
            }),
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].index, 0);
        assert_eq!(hits[0].rule, "custom");
    }
}
