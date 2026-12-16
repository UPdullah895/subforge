use super::subtitle::MergeChapter;
use super::CommandError;
use crate::jobs::{Job, JobControlRegistry, JobStatus, JobType, SharedJobQueue};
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
    /// `None` keeps all audio streams; `Some([])` removes audio.
    pub audio_streams: Option<Vec<usize>>,
    /// Embedded subtitle streams to keep. `None` keeps all embedded ones.
    pub subtitle_streams: Option<Vec<usize>>,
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

fn audio_args(streams: &Option<Vec<usize>>) -> Vec<String> {
    let mut args = Vec::new();
    match streams {
        Some(list) if list.is_empty() => args.push("-an".to_string()),
        Some(list) => {
            for index in list {
                args.push("-map".to_string());
                args.push(format!("0:{index}"));
            }
        }
        None => {
            args.push("-map".to_string());
            args.push("0:a?".to_string());
        }
    }
    args
}

fn embedded_subtitle_args(streams: &Option<Vec<usize>>) -> (Vec<String>, usize) {
    let mut args = Vec::new();
    match streams {
        Some(list) => {
            for index in list {
                args.push("-map".to_string());
                args.push(format!("0:{index}"));
            }
            (args, list.len())
        }
        None => (args, 0),
    }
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
    ];

    // Video: first video stream by default, or the exact ffprobe index.
    args.push("-map".into());
    args.push(format!("0:{}", req.video_stream.unwrap_or(0)));

    args.extend(audio_args(&req.audio_streams));

    let (mut subtitle_maps, embedded_count) = embedded_subtitle_args(&req.subtitle_streams);
    // The currently edited subtitle is always included as a new track.
    subtitle_maps.push("-map".into());
    subtitle_maps.push("1:0".into());
    args.extend(subtitle_maps);

    args.extend([
        "-map_metadata".into(),
        "0".into(),
        "-map_chapters".into(),
        "0".into(),
        "-max_muxing_queue_size".into(),
        "2048".into(),
        "-c:a".into(),
        "copy".into(),
        "-c:s".into(),
        "copy".into(),
        "-c:s:".to_string() + &embedded_count.to_string(),
        "srt".into(),
    ]);

    let compress = req.compress.clone().unwrap_or_default();
    if compress.enabled {
        let encoder = if compress.encoder.eq_ignore_ascii_case("h265")
            || compress.encoder.eq_ignore_ascii_case("hevc")
        {
            "libx265"
        } else {
            "libx264"
        };
        let crf = compress.crf.clamp(0, 35);
        let preset = match compress.preset.as_str() {
            "ultrafast" | "superfast" | "veryfast" | "faster" | "fast" | "medium"
            | "slow" | "slower" | "veryslow" | "placebo" => compress.preset.as_str(),
            _ => "medium",
        };
        args.extend([
            "-c:v".into(),
            encoder.into(),
            "-crf".into(),
            crf.to_string(),
            "-preset".into(),
            preset.into(),
        ]);
        if encoder == "libx265" {
            args.extend(["-tag:v".into(), "hvc1".into()]);
        }
    } else {
        args.extend(["-c:v".into(), "copy".into()]);
    }

    if let Some(threads) = clamp_threads(compress.threads) {
        args.extend(["-threads".into(), threads]);
    }

    let lang = req
        .language
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("und");
    args.extend([
        format!("-metadata:s:s:{embedded_count}"),
        format!("language={lang}"),
    ]);

    args.push(req.output_path.clone());
    args
}

async fn run_ffmpeg_mux(
    req: &MuxRequest,
    cancel: Option<&subforge_core::CancellationToken>,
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
    loop {
        if cancel.is_some_and(|token| token.is_cancelled()) {
            let _ = child.kill().await;
            return Err(ToolError::Cancelled);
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

#[tauri::command]
pub async fn mux_video_advanced(
    app: AppHandle,
    queue: State<'_, SharedJobQueue>,
    controls: State<'_, JobControlRegistry>,
    request: MuxRequest,
) -> Result<String, String> {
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
        {
            let mut registry = controls_clone.lock().unwrap();
            registry.insert(job_id_clone.clone(), control.clone());
        }
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Running);
        }

        let result = run_ffmpeg_mux(&request, Some(control.token()), |pct| {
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
            if chapters.is_empty() {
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

        let output_size = tokio::fs::metadata(&request.output_path)
            .await
            .ok()
            .map(|meta| meta.len());
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Completed);
            q.update_progress(&job_id_clone, 100.0, Some("Mux complete".to_string()));
        }
        let _ = app_clone.emit(
            "job-completed",
            serde_json::json!({
                "job_id": job_id_clone,
                "kind": "mux",
                "status": "completed",
                "message": "Mux complete",
                "output_path": request.output_path,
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

    fn request(compress: Option<MuxCompress>) -> MuxRequest {
        MuxRequest {
            video_path: "/tmp/in.mkv".into(),
            subtitle_path: "/tmp/subs.srt".into(),
            output_path: "/tmp/out.mkv".into(),
            language: Some("ar".into()),
            duration_ms: 10_000,
            video_stream: Some(0),
            audio_streams: Some(vec![1]),
            subtitle_streams: Some(vec![3]),
            compress,
            chapters: vec![],
        }
    }

    #[test]
    fn mux_args_select_tracks_and_copy_video() {
        let args = build_ffmpeg_args(&request(None));
        let joined = args.join(" ");
        assert!(joined.contains("-map 0:0"));
        assert!(joined.contains("-map 0:1"));
        assert!(joined.contains("-map 0:3"));
        assert!(joined.contains("-map 1:0"));
        assert!(joined.contains("-c:v copy"));
        assert!(joined.contains("-c:s:1 srt"));
        assert!(joined.contains("-metadata:s:s:1 language=ar"));
        assert!(!joined.contains("libx264"));
    }

    #[test]
    fn mux_args_apply_compression_and_thread_limit() {
        let args = build_ffmpeg_args(&request(Some(MuxCompress {
            enabled: true,
            encoder: "h265".into(),
            crf: 24,
            preset: "slow".into(),
            threads: 2,
        })));
        let joined = args.join(" ");
        assert!(joined.contains("-c:v libx265"));
        assert!(joined.contains("-crf 24"));
        assert!(joined.contains("-preset slow"));
        assert!(joined.contains("-threads 2"));
    }

    #[test]
    fn mux_args_drop_audio_and_embedded_subtitles() {
        let mut req = request(None);
        req.audio_streams = Some(vec![]);
        req.subtitle_streams = Some(vec![]);
        let args = build_ffmpeg_args(&req);
        let joined = args.join(" ");
        assert!(joined.contains("-an"));
        assert!(!joined.contains("-map 0:1"));
        assert!(joined.contains("-map 1:0"));
        assert!(joined.contains("-c:s:0 srt"));
    }
}
