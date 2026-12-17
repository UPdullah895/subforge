use super::subtitle::MergeChapter;
use super::CommandError;
use crate::jobs::{Job, JobControl, JobControlRegistry, JobStatus, JobType, SharedJobQueue};
use crate::tools::tool_paths;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use subforge_core::tools::mkvtoolnix;
use subforge_core::tools::{resolve, ToolError, ToolId};
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MuxCompress {
    pub enabled: bool,
    /// `h264` or `h265`.
    pub encoder: String,
    pub crf: u32,
    /// libx264/libx265 preset name.
    pub preset: String,
    /// 0 = let ffmpeg pick; otherwise cap encoder/decoder threads.
    pub threads: u32,
    #[serde(default)]
    pub use_gpu: bool,
    /// Cap ffmpeg to this percentage of the CPU cores (10..=100).
    #[serde(default)]
    pub cpu_percent: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxCapabilities {
    pub cpu_cores: u32,
    pub gpu_name: Option<String>,
    pub encoders: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxTrackSpec {
    pub key: String,
    /// `embedded` (a source stream) or `current` (the edited subtitle file).
    pub source: String,
    /// `audio` or `subtitle`.
    pub kind: String,
    pub index: Option<usize>,
    #[serde(default)]
    pub codec: String,
    pub enabled: bool,
    pub language: String,
    pub name: String,
    pub default: bool,
    pub forced: bool,
    #[serde(default)]
    pub hearing_impaired: bool,
    #[serde(default)]
    pub visual_impaired: bool,
    #[serde(default)]
    pub commentary: bool,
    #[serde(default)]
    pub original_language: bool,
    #[serde(default)]
    pub text_descriptions: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxRequest {
    pub video_path: String,
    pub subtitle_path: String,
    pub output_path: String,
    pub language: Option<String>,
    pub duration_ms: i64,
    pub video_stream: Option<usize>,
    #[serde(default)]
    pub tracks: Vec<MuxTrackSpec>,
    #[serde(default = "default_true")]
    pub keep_attachments: bool,
    #[serde(default)]
    pub split_minutes: Option<f64>,
    #[serde(default)]
    pub start_paused: bool,
    #[serde(default)]
    pub compress: Option<MuxCompress>,
    #[serde(default)]
    pub chapters: Vec<MergeChapter>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxProgress {
    pub job_id: String,
    pub progress: f64,
    pub message: Option<String>,
}

fn clamp_threads(value: u32) -> Option<String> {
    (1..=256).contains(&value).then(|| value.to_string())
}

fn default_true() -> bool {
    true
}

fn clean_language(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "und".to_string()
    } else {
        trimmed.to_string()
    }
}

fn track_map(source: &str, index: Option<usize>) -> String {
    if source == "current" {
        "1:0".to_string()
    } else {
        format!("0:{}", index.unwrap_or(0))
    }
}

fn metadata_args(kind: &str, output_index: usize, language: &str, name: &str) -> Vec<String> {
    let short = if kind == "audio" { "a" } else { "s" };
    let mut args = vec![
        format!("-metadata:s:{short}:{output_index}"),
        format!("language={}", clean_language(language)),
    ];
    if !name.trim().is_empty() {
        args.push(format!("-metadata:s:{short}:{output_index}"));
        args.push(format!("title={}", name.trim()));
    }
    args
}

fn disposition_args(track: &MuxTrackSpec, output_index: usize) -> Vec<String> {
    let short = if track.kind == "audio" { "a" } else { "s" };
    let mut flags = Vec::new();
    if track.default {
        flags.push("default");
    }
    if track.forced && track.kind != "audio" {
        flags.push("forced");
    }
    if track.hearing_impaired && track.kind != "audio" {
        flags.push("hearing_impaired");
    }
    if track.visual_impaired && track.kind != "audio" {
        flags.push("visual_impaired");
    }
    if track.commentary {
        flags.push("comment");
    }
    if track.original_language {
        flags.push("original");
    }
    if track.text_descriptions && track.kind != "audio" {
        flags.push("descriptions");
    }
    let value = if flags.is_empty() {
        "0".to_string()
    } else {
        flags.join("+")
    };
    vec![format!("-disposition:{short}:{output_index}"), value]
}

fn build_ffmpeg_args(req: &MuxRequest) -> Vec<String> {
    let mut args = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-i".into(),
        req.video_path.clone(),
        "-i".into(),
        req.subtitle_path.clone(),
        "-map".into(),
        format!("0:{}", req.video_stream.unwrap_or(0)),
    ];

    let selected: Vec<&MuxTrackSpec> = req.tracks.iter().filter(|track| track.enabled).collect();
    let mut audio_count = 0usize;
    let mut subtitle_count = 0usize;
    let mut current_subtitle_index: Option<usize> = None;
    let mut track_metadata: Vec<String> = Vec::new();
    let mut dispositions: Vec<String> = Vec::new();

    for track in selected {
        args.push("-map".into());
        args.push(track_map(&track.source, track.index));
        let is_audio = track.kind == "audio";
        let output_index = if is_audio {
            let value = audio_count;
            audio_count += 1;
            value
        } else {
            let value = subtitle_count;
            subtitle_count += 1;
            if track.source == "current" {
                current_subtitle_index = Some(value);
            }
            value
        };
        let language = if track.source == "current" && track.language.trim().is_empty() {
            req.language.as_deref().unwrap_or("und")
        } else {
            track.language.as_str()
        };
        track_metadata.extend(metadata_args(&track.kind, output_index, language, &track.name));
        dispositions.extend(disposition_args(track, output_index));
    }

    args.extend([
        "-map_metadata".into(),
        "0".into(),
        "-map_chapters".into(),
        "0".into(),
        "-max_muxing_queue_size".into(),
        "2048".into(),
    ]);
    if audio_count == 0 {
        args.push("-an".into());
    } else {
        args.extend(["-c:a".into(), "copy".into()]);
    }
    if subtitle_count == 0 {
        args.push("-sn".into());
    } else {
        args.extend(["-c:s".into(), "copy".into()]);
        if let Some(index) = current_subtitle_index {
            args.extend([format!("-c:s:{index}"), "srt".into()]);
        }
    }
    args.extend(track_metadata);
    args.extend(dispositions);
    if req.keep_attachments {
        args.extend(["-map".into(), "0:t?".into(), "-c:t".into(), "copy".into()]);
    }

    let compress = req.compress.clone().unwrap_or_default();
    if compress.enabled {
        let kind = compress.encoder.to_ascii_lowercase();
        let is_av1 = kind == "av1";
        let is_hevc = kind == "h265" || kind == "hevc";
        let gpu_ok = compress.use_gpu && detect_gpu_name().is_some();
        let encoder = if gpu_ok {
            if is_av1 { "av1_nvenc" } else if is_hevc { "hevc_nvenc" } else { "h264_nvenc" }
        } else if is_av1 {
            "libsvtav1"
        } else if is_hevc {
            "libx265"
        } else {
            "libx264"
        };
        let crf = compress.crf.clamp(0, 40);
        let preset = match compress.preset.as_str() {
            "ultrafast" | "superfast" | "veryfast" | "faster" | "fast" | "medium"
            | "slow" | "slower" | "veryslow" | "placebo" => compress.preset.as_str(),
            _ => "medium",
        };
        args.extend(["-c:v".into(), encoder.into()]);
        if gpu_ok {
            args.extend([
                "-rc".into(), "vbr".into(),
                "-cq".into(), crf.to_string(),
                "-b:v".into(), "0".into(),
                "-preset".into(), match preset {
                    "slow" | "slower" | "veryslow" => "p6",
                    "fast" | "faster" | "veryfast" | "superfast" | "ultrafast" => "p3",
                    _ => "p4",
                }.into(),
            ]);
        } else if is_av1 {
            args.extend([
                "-crf".into(), crf.to_string(),
                "-preset".into(), match preset {
                    "slow" | "slower" | "veryslow" => "4",
                    "fast" | "faster" | "veryfast" | "superfast" | "ultrafast" => "10",
                    _ => "6",
                }.into(),
            ]);
        } else {
            args.extend([
                "-crf".into(), crf.to_string(),
                "-preset".into(), preset.into(),
            ]);
            if encoder == "libx265" {
                args.extend(["-tag:v".into(), "hvc1".into()]);
            }
        }
    } else {
        args.extend(["-c:v".into(), "copy".into()]);
    }

    let cpu_threads = if compress.cpu_percent > 0 {
        let cores = std::thread::available_parallelism()
            .map(|value| value.get() as u32)
            .unwrap_or(4);
        let pct = compress.cpu_percent.clamp(10, 100);
        Some((cores * pct + 99) / 100)
    } else {
        None
    };
    if let Some(threads) = clamp_threads(compress.threads).or_else(|| cpu_threads.map(|v| v.to_string())) {
        args.extend(["-threads".into(), threads]);
    }

    let split = req.split_minutes.filter(|minutes| *minutes > 0.0);
    if split.is_some() {
        let seconds = split.unwrap_or(0.0) * 60.0;
        args.extend([
            "-f".into(),
            "segment".into(),
            "-segment_time".into(),
            format!("{seconds:.0}"),
            "-reset_timestamps".into(),
            "1".into(),
        ]);
        args.push(split_output_path(&req.output_path));
    } else {
        args.push(req.output_path.clone());
    }
    args
}

fn split_output_path(path: &str) -> String {
    if let Some(stem) = path.strip_suffix(".mkv") {
        format!("{stem}-%03d.mkv")
    } else {
        format!("{path}-%03d.mkv")
    }
}

fn split_total_size(pattern: &str) -> Option<u64> {
    let template = pattern.replace("%03d", "{n}");
    let (prefix, suffix) = template.split_once("{n}")?;
    let dir = Path::new(prefix).parent()?;
    let file_prefix = Path::new(prefix).file_name()?.to_str()?;
    let mut total = 0u64;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(file_prefix) && name.ends_with(suffix) {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                }
            }
        }
    }
    (total > 0).then_some(total)
}

fn signal_process(pid: Option<u32>, stop: bool) -> bool {
    #[cfg(unix)]
    {
        if let Some(pid) = pid {
            let signal = if stop { "-STOP" } else { "-CONT" };
            return std::process::Command::new("kill")
                .args([signal, &pid.to_string()])
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
        }
    }
    let _ = (pid, stop);
    false
}

async fn run_ffmpeg_mux(
    req: &MuxRequest,
    control: Option<&Arc<JobControl>>,
    mut on_progress: impl FnMut(f64) + Send,
) -> Result<(), ToolError> {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};

    let paths = tool_paths();
    let ffmpeg = resolve(ToolId::Ffmpeg, &paths)?;
    if let Some(parent) = Path::new(&req.output_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let args = build_ffmpeg_args(req);

    let mut child = tokio::process::Command::new(&ffmpeg.path)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ToolError::Io(std::io::Error::other("failed to open ffmpeg stdout")))?;
    let stderr_task = child.stderr.take().map(|mut stderr| {
        tokio::spawn(async move {
            let mut buf = String::new();
            let _ = stderr.read_to_string(&mut buf).await;
            buf
        })
    });

    let mut lines = tokio::io::BufReader::new(stdout).lines();
    let duration = req.duration_ms.max(1) as f64;
    let pid = child.id();
    let mut stopped = false;
    loop {
        if let Some(control) = control {
            if control.is_cancelled() {
                if stopped {
                    signal_process(pid, false);
                }
                let _ = child.kill().await;
                return Err(ToolError::Cancelled);
            }
            let paused = control.is_paused();
            if paused != stopped {
                if signal_process(pid, paused) || !paused {
                    stopped = paused;
                }
            }
            if paused {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                continue;
            }
        } else if stopped {
            signal_process(pid, false);
            stopped = false;
        }
        let tick = tokio::time::sleep(std::time::Duration::from_millis(200));
        tokio::select! {
            line = lines.next_line() => {
                match line {
                    Ok(Some(line)) => {
                        if let Some(value) = line.strip_prefix("out_time_us=")
                            .or_else(|| line.strip_prefix("out_time_ms="))
                        {
                            if let Ok(us) = value.trim().parse::<f64>() {
                                let pct = ((us / 1000.0) / duration * 100.0).clamp(0.0, 99.0);
                                on_progress(pct);
                            }
                        } else if line.starts_with("progress=end") {
                            on_progress(100.0);
                        }
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            _ = tick => {}
        }
    }

    let status = child.wait().await?;
    if !status.success() {
        let stderr = match stderr_task {
            Some(task) => task.await.unwrap_or_default(),
            None => String::new(),
        };
        return Err(ToolError::failed(ToolId::Ffmpeg, &status, stderr));
    }
    Ok(())
}

fn detect_gpu_name() -> Option<String> {
    let output = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

fn detect_ffmpeg_encoders() -> Vec<String> {
    let known = [
        "libx264", "libx265", "libsvtav1", "librav1e", "libaom-av1",
        "h264_nvenc", "hevc_nvenc", "av1_nvenc",
        "h264_qsv", "hevc_qsv", "av1_qsv",
        "h264_vaapi", "hevc_vaapi", "av1_vaapi",
        "h264_amf", "hevc_amf", "av1_amf",
    ];
    let Ok(ffmpeg) = resolve(ToolId::Ffmpeg, &tool_paths()) else {
        return Vec::new();
    };
    let Ok(output) = std::process::Command::new(&ffmpeg.path)
        .args(["-hide_banner", "-encoders"])
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut found = Vec::new();
    for line in text.lines() {
        let name = line.split_whitespace().nth(1).unwrap_or_default();
        if known.contains(&name) && !found.contains(&name.to_string()) {
            found.push(name.to_string());
        }
    }
    found
}

#[tauri::command]
pub async fn mux_capabilities() -> Result<MuxCapabilities, String> {
    let cpu_cores = std::thread::available_parallelism()
        .map(|value| value.get() as u32)
        .unwrap_or(4);
    let gpu_name = tokio::task::spawn_blocking(detect_gpu_name)
        .await
        .ok()
        .flatten();
    let encoders = tokio::task::spawn_blocking(detect_ffmpeg_encoders)
        .await
        .unwrap_or_default();
    Ok(MuxCapabilities {
        cpu_cores,
        gpu_name,
        encoders,
    })
}

#[cfg(target_os = "windows")]
fn platform_idle_seconds() -> f64 {
    use std::mem::size_of;
    #[repr(C)]
    struct LastInputInfo {
        cb_size: u32,
        dw_time: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(info: *mut LastInputInfo) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
    }
    unsafe {
        let mut info = LastInputInfo {
            cb_size: size_of::<LastInputInfo>() as u32,
            dw_time: 0,
        };
        if GetLastInputInfo(&mut info) != 0 {
            ((GetTickCount().wrapping_sub(info.dw_time)) as f64) / 1000.0
        } else {
            0.0
        }
    }
}

#[cfg(target_os = "macos")]
fn platform_idle_seconds() -> f64 {
    let output = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-c", "IOHIDSystem", "-d", "1"])
        .output();
    let Ok(output) = output else { return 0.0 };
    if !output.status.success() {
        return 0.0;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some((_, value)) = line.split_once("HIDIdleTime") {
            if let Some(raw) = value.split('=').nth(1) {
                let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(ns) = digits.parse::<u64>() {
                    return ns as f64 / 1_000_000_000.0;
                }
            }
        }
    }
    0.0
}

#[cfg(target_os = "linux")]
fn linux_interrupt_input_count() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/interrupts").ok()?;
    let mut total = 0u64;
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("xhci") || lower.contains("i8042") {
            for token in line.split_whitespace() {
                if let Ok(value) = token.parse::<u64>() {
                    total = total.saturating_add(value);
                }
            }
        }
    }
    Some(total)
}

#[cfg(target_os = "linux")]
fn platform_idle_seconds() -> f64 {
    use std::sync::Mutex;
    use std::time::Instant;
    static LAST: Mutex<Option<(u64, Instant)>> = Mutex::new(None);

    // 1) X11/XWayland idle helper when installed.
    if let Ok(output) = std::process::Command::new("xprintidle").output() {
        if output.status.success() {
            if let Ok(ms) = String::from_utf8_lossy(&output.stdout).trim().parse::<f64>() {
                return ms / 1000.0;
            }
        }
    }

    // 2) GNOME Mutter idle monitor over the session bus (gdbus is standard).
    if let Ok(output) = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Mutter.IdleMonitor",
            "--object-path",
            "/org/gnome/Mutter/IdleMonitor/Core",
            "--method",
            "org.gnome.Mutter.IdleMonitor.GetIdletime",
        ])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(pos) = text.find("uint64 ") {
                let digits: String = text[pos + 7..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(ms) = digits.parse::<f64>() {
                    return ms / 1000.0;
                }
            }
        }
    }

    // 3) systemd-logind idle hint where the desktop integrates with it.
    let session = std::env::var("XDG_SESSION_ID").unwrap_or_default();
    if !session.is_empty() {
        if let Ok(output) = std::process::Command::new("loginctl")
            .args(["show-session", &session, "-p", "IdleHint"])
            .output()
        {
            if output.status.success()
                && String::from_utf8_lossy(&output.stdout).trim() == "IdleHint=yes"
            {
                return 3600.0;
            }
        }
    }

    // 4) Wayland/Hyprland fallback: USB/PS2 input interrupts in /proc/interrupts.
    if let Some(total) = linux_interrupt_input_count() {
        let now = Instant::now();
        let mut guard = LAST.lock().unwrap();
        match *guard {
            Some((previous, since)) if previous == total => now.duration_since(since).as_secs_f64(),
            _ => {
                *guard = Some((total, now));
                0.0
            }
        }
    } else {
        0.0
    }
}

#[tauri::command]
pub fn system_idle_seconds() -> f64 {
    platform_idle_seconds()
}

#[tauri::command]
pub fn apply_mux_metadata(video_path: String, tracks: Vec<MuxTrackSpec>) -> Result<String, String> {
    let paths = tool_paths();
    let tool = resolve(ToolId::Mkvpropedit, &paths).map_err(|e| e.to_string())?;
    let mut audio_indices: Vec<usize> = tracks
        .iter()
        .filter(|track| track.kind == "audio" && track.source == "embedded")
        .filter_map(|track| track.index)
        .collect();
    audio_indices.sort_unstable();
    audio_indices.dedup();
    let mut subtitle_indices: Vec<usize> = tracks
        .iter()
        .filter(|track| track.kind == "subtitle" && track.source == "embedded")
        .filter_map(|track| track.index)
        .collect();
    subtitle_indices.sort_unstable();
    subtitle_indices.dedup();

    let mut args: Vec<String> = vec![video_path];
    for track in tracks.iter().filter(|track| track.source == "embedded") {
        let Some(index) = track.index else { continue };
        let selector = if track.kind == "audio" {
            let Some(pos) = audio_indices.iter().position(|value| *value == index) else { continue };
            format!("track:a{}", pos + 1)
        } else if track.kind == "subtitle" {
            let Some(pos) = subtitle_indices.iter().position(|value| *value == index) else { continue };
            format!("track:s{}", pos + 1)
        } else {
            continue;
        };
        args.extend(["--edit".into(), selector]);
        args.extend(["--set".into(), format!("language={}", clean_language(&track.language))]);
        if !track.name.trim().is_empty() {
            args.extend(["--set".into(), format!("name={}", track.name.trim())]);
        }
        args.extend(["--set".into(), format!("flag-default={}", i32::from(track.default))]);
        if track.kind != "audio" {
            args.extend([
                "--set".into(), format!("flag-forced={}", i32::from(track.forced)),
                "--set".into(), format!("flag-hearing-impaired={}", i32::from(track.hearing_impaired)),
                "--set".into(), format!("flag-visual-impaired={}", i32::from(track.visual_impaired)),
                "--set".into(), format!("flag-text-descriptions={}", i32::from(track.text_descriptions)),
            ]);
        }
        args.extend([
            "--set".into(), format!("flag-commentary={}", i32::from(track.commentary)),
            "--set".into(), format!("flag-original={}", i32::from(track.original_language)),
        ]);
    }

    let output = std::process::Command::new(&tool.path)
        .args(&args)
        .output()
        .map_err(|e| format!("could not start mkvpropedit: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "mkvpropedit failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok("metadata updated".to_string())
}

#[tauri::command]
pub async fn mux_video_advanced(
    app: AppHandle,
    queue: State<'_, SharedJobQueue>,
    controls: State<'_, JobControlRegistry>,
    request: MuxRequest,
) -> Result<String, String> {
    if let Some(compress) = request.compress.as_ref() {
        if compress.enabled && compress.encoder.eq_ignore_ascii_case("av2") {
            return Err(
                "AV2 is not available: this FFmpeg build has no AV2 encoder yet. Use AV1, HEVC or H.264."
                    .to_string(),
            );
        }
    }
    let job_id = format!("mux-{}", uuid::Uuid::new_v4());

    {
        let mut q = queue.lock().map_err(|e| e.to_string())?;
        q.add(Job {
            id: job_id.clone(),
            job_type: JobType::MergeSubtitle,
            status: JobStatus::Pending,
            input_file: request.video_path.clone(),
            output_file: Some(request.output_path.clone()),
            progress: 0.0,
            message: Some("Queued".to_string()),
        });
    }
    let _ = app.emit("job-started", &job_id);

    let app_clone = app.clone();
    let queue_clone = queue.inner().clone();
    let controls_clone = controls.inner().clone();
    let job_id_clone = job_id.clone();

    tokio::spawn(async move {
        let control = Arc::new(crate::jobs::JobControl::new());
        if request.start_paused {
            control.pause();
        }
        {
            let mut registry = controls_clone.lock().unwrap();
            registry.insert(job_id_clone.clone(), control.clone());
        }
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Running);
        }

        let result = run_ffmpeg_mux(&request, Some(&control), |pct| {
            let mut q = queue_clone.lock().unwrap();
            q.update_progress(&job_id_clone, pct, None);
            let _ = app_clone.emit(
                "job-progress",
                MuxProgress {
                    job_id: job_id_clone.clone(),
                    progress: pct,
                    message: None,
                },
            );
        })
        .await
        .and_then(|()| {
            let chapters: Vec<mkvtoolnix::ChapterSpec> = request
                .chapters
                .iter()
                .map(|chapter| mkvtoolnix::ChapterSpec {
                    start_ms: chapter.start_ms,
                    end_ms: chapter.end_ms,
                    title: chapter.title.clone(),
                })
                .collect();
            if chapters.is_empty() || request.split_minutes.is_some() {
                Ok(())
            } else {
                let paths = tool_paths();
                mkvtoolnix::apply_chapters(&paths, &request.output_path, &chapters)
            }
        });

        if let Err(e) = result {
            let cancelled = matches!(e, ToolError::Cancelled);
            let msg = e.to_string();
            {
                let mut q = queue_clone.lock().unwrap();
                q.update_status(
                    &job_id_clone,
                    if cancelled {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    },
                );
                q.update_progress(&job_id_clone, 0.0, Some(msg.clone()));
            }
            let _ = app_clone.emit(
                "job-completed",
                serde_json::json!({
                    "job_id": job_id_clone,
                    "kind": "mux",
                    "status": if cancelled { "cancelled" } else { "failed" },
                    "message": msg,
                    "details": e.details(),
                    "output_path": request.output_path,
                }),
            );
            let mut registry = controls_clone.lock().unwrap();
            registry.remove(&job_id_clone);
            return;
        }

        let split_pattern = request.split_minutes.filter(|m| *m > 0.0).map(|_| split_output_path(&request.output_path));
        let output_size = if let Some(pattern) = split_pattern.as_deref() {
            split_total_size(pattern)
        } else {
            tokio::fs::metadata(&request.output_path).await.ok().map(|meta| meta.len())
        };
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Completed);
            q.update_progress(&job_id_clone, 100.0, Some("Mux complete".to_string()));
        }
        let completed_output = split_pattern.unwrap_or_else(|| request.output_path.clone());
        let _ = app_clone.emit(
            "job-completed",
            serde_json::json!({
                "job_id": job_id_clone,
                "kind": "mux",
                "status": "completed",
                "message": "Mux complete",
                "output_path": completed_output,
                "output_size": output_size,
            }),
        );
        let mut registry = controls_clone.lock().unwrap();
        registry.remove(&job_id_clone);
    });

    Ok(job_id)
}

#[allow(dead_code)]
fn _command_error_used(error: CommandError) -> String {
    error.message
}


#[cfg(test)]
mod tests {
    use super::*;

    fn track(key: &str, source: &str, kind: &str, index: Option<usize>) -> MuxTrackSpec {
        MuxTrackSpec {
            key: key.into(),
            source: source.into(),
            kind: kind.into(),
            index,
            codec: "aac".into(),
            enabled: true,
            language: if kind == "audio" { "eng".into() } else { "ara".into() },
            name: String::new(),
            default: false,
            forced: false,
            hearing_impaired: false,
            visual_impaired: false,
            commentary: false,
            original_language: false,
            text_descriptions: false,
        }
    }

    fn request(compress: Option<MuxCompress>) -> MuxRequest {
        MuxRequest {
            video_path: "/tmp/in.mkv".into(),
            subtitle_path: "/tmp/subs.srt".into(),
            output_path: "/tmp/out.mkv".into(),
            language: Some("ar".into()),
            duration_ms: 10_000,
            video_stream: Some(0),
            keep_attachments: true,
            split_minutes: None,
            start_paused: false,
            tracks: vec![
                track("audio-1", "embedded", "audio", Some(1)),
                track("current-subtitle", "current", "subtitle", None),
            ],
            compress,
            chapters: vec![],
        }
    }

    #[test]
    fn mux_args_keep_selected_tracks_in_order_with_metadata() {
        let mut req = request(None);
        req.tracks[0].name = "English".into();
        req.tracks[0].default = true;
        req.tracks[1].forced = true;
        let args = build_ffmpeg_args(&req);
        let joined = args.join(" ");
        assert!(joined.contains("-map 0:0"));
        assert!(joined.contains("-map 0:1"));
        assert!(joined.contains("-map 1:0"));
        assert!(joined.contains("-c:v copy"));
        assert!(joined.contains("-metadata:s:a:0 language=eng"));
        assert!(joined.contains("-metadata:s:a:0 title=English"));
        assert!(joined.contains("-disposition:a:0 default"));
        assert!(joined.contains("-disposition:s:0 forced"));
        assert!(joined.contains("-c:s:0 srt"));
    }

    #[test]
    fn mux_args_drop_disabled_tracks_and_audio() {
        let mut req = request(None);
        req.tracks[0].enabled = false;
        let joined = build_ffmpeg_args(&req).join(" ");
        assert!(joined.contains("-an"));
        assert!(!joined.contains("-map 0:1"));
        assert!(joined.contains("-map 1:0"));
    }

    #[test]
    fn mux_args_apply_compression_and_thread_limit() {
        let args = build_ffmpeg_args(&request(Some(MuxCompress {
            enabled: true,
            encoder: "h265".into(),
            crf: 24,
            preset: "slow".into(),
            threads: 2,
            use_gpu: false,
            cpu_percent: 0,
        })));
        let joined = args.join(" ");
        assert!(joined.contains("-c:v libx265"));
        assert!(joined.contains("-crf 24"));
        assert!(joined.contains("-preset slow"));
        assert!(joined.contains("-threads 2"));
    }
}
