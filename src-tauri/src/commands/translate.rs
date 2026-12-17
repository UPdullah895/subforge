use crate::config::AppConfig;
use crate::stats;
use crate::jobs::{Job, JobControlRegistry, JobStatus, JobType, SharedJobQueue};
use crate::tools::tool_paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use subforge_core::lines;
use subforge_core::tools::mkvtoolnix;
use subforge_core::translate;
use subforge_core::translate::TranslationReport;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaInfo {
    pub available: bool,
    pub models: Vec<String>,
}

#[tauri::command]
pub async fn detect_ollama(host: Option<String>) -> Result<OllamaInfo, String> {
    let host = host.unwrap_or_else(|| "http://localhost:11434".to_string());
    match translate::detect_ollama(&host).await {
        Ok(resp) => Ok(OllamaInfo {
            available: true,
            models: resp.models.into_iter().map(|m| m.name).collect(),
        }),
        Err(_) => Ok(OllamaInfo {
            available: false,
            models: vec![],
        }),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibreInfo {
    pub available: bool,
    pub languages: Vec<translate::LibreLanguage>,
}

/// Whether an `opencode` CLI is installed, and where. With the CLI the free
/// models work; without it only paid models do.
#[tauri::command]
pub async fn detect_opencode_cli() -> Option<translate::OpencodeCli> {
    translate::detect_opencode_cli().await
}

/// Gemini's model list; also the cheapest way to validate a key (no generation).
#[tauri::command]
pub async fn detect_gemini_models(
    api_key: Option<String>,
) -> Result<Vec<translate::GeminiModel>, String> {
    let typed = api_key.filter(|key| !key.trim().is_empty());
    let key = typed.or_else(|| AppConfig::load().gemini_api_key);
    let key = key.ok_or_else(|| "No Gemini API key is configured".to_string())?;
    translate::detect_gemini_models(&key)
        .await
        .map_err(|e| e.to_string())
}

/// The OpenCode Zen catalog, read live. Keys are never returned; the list is
/// public, so the picker works before a key is saved.
#[tauri::command]
pub async fn detect_opencode_models(
    api_key: Option<String>,
) -> Result<Vec<translate::ZenModel>, String> {
    let typed = api_key.filter(|key| !key.trim().is_empty());
    let key = typed.or_else(|| AppConfig::load().opencode_api_key);
    translate::detect_opencode_models(key.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn detect_libretranslate(host: Option<String>) -> Result<LibreInfo, String> {
    let host = host.unwrap_or_else(|| "http://localhost:5000".to_string());
    match translate::detect_libretranslate(&host).await {
        Ok(langs) => Ok(LibreInfo {
            available: true,
            languages: langs,
        }),
        Err(_) => Ok(LibreInfo {
            available: false,
            languages: vec![],
        }),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateRequest {
    pub engine: String,
    pub input: String,
    pub output: String,
    pub source_lang: String,
    pub target_lang: String,
    pub host: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
    /// Optional TSV/CSV glossary applied to every translated line before it is written.
    pub glossary: Option<String>,
}

#[tauri::command]
pub async fn translate_subtitles(
    app: AppHandle,
    queue: State<'_, SharedJobQueue>,
    controls: State<'_, JobControlRegistry>,
    request: TranslateRequest,
) -> Result<String, String> {
    let job_id = format!("translate-{}", uuid::Uuid::new_v4());

    {
        let mut q = queue.lock().map_err(|e| e.to_string())?;
        q.add(Job {
            id: job_id.clone(),
            job_type: JobType::Translate,
            status: JobStatus::Pending,
            input_file: request.input.clone(),
            output_file: Some(request.output.clone()),
            progress: 0.0,
            message: Some("Queued".to_string()),
        });
    }

    let _ = app.emit("job-started", &job_id);

    let app_clone = app.clone();
    let queue_clone = queue.inner().clone();
    let controls_clone = controls.inner().clone();
    let job_id_clone = job_id.clone();
    let req = request;
    let glossary_entries = req
        .glossary
        .as_deref()
        .map(std::path::Path::new)
        .and_then(|path| crate::glossary::read_entries(path).ok())
        .unwrap_or_default();

    tokio::spawn(async move {
        let control = Arc::new(crate::jobs::JobControl::new());
        {
            let mut registry = controls_clone.lock().unwrap();
            registry.insert(job_id_clone.clone(), control.clone());
        }
        // Extract lines
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Running);
            q.update_progress(&job_id_clone, 5.0, Some("Extracting lines...".to_string()));
        }
        let _ = app_clone.emit(
            "job-progress",
            serde_json::json!({
                "job_id": job_id_clone,
                "progress": 5,
                "message": "Extracting lines...",
            }),
        );

        let lines = match extract_lines_async(&req.input).await {
            Ok(l) => l,
            Err(e) => {
                let mut q = queue_clone.lock().unwrap();
                q.update_status(&job_id_clone, JobStatus::Failed);
                q.update_progress(&job_id_clone, 0.0, Some(e.to_string()));
                let _ = app_clone.emit(
                    "job-completed",
                    serde_json::json!({
                        "job_id": job_id_clone,
                        "kind": "translate",
                            "status": "failed",
                        "message": e.to_string(),
                    }),
                );
                if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                    stats_state.record_terminal(
                        &job_id_clone,
                        &req.input,
                        "failed",
                        &req.engine,
                        Some(&req.output),
                    );
                }
                let mut registry = controls_clone.lock().unwrap();
                registry.remove(&job_id_clone);
                return;
            }
        };

        let total = lines.len();
        let mut translated: Vec<String> = Vec::with_capacity(total);
        let mut usage = translate::EngineUsage::default();

        // Process in batches
        let batch_size = match req.engine.as_str() {
            "ollama" | "openai" => 25,
            // Free Zen models are slower and rate-limited; smaller batches keep
            // one bad request from wasting a whole screen of cues.
            "opencode" => 40,
            "gemini" => 80,
            _ => 10,
        };

        for (batch_idx, chunk) in lines.chunks(batch_size).enumerate() {
            control.wait_if_paused().await;
            if control.is_cancelled() {
                {
                    let mut q = queue_clone.lock().unwrap();
                    q.update_status(&job_id_clone, JobStatus::Cancelled);
                    q.update_progress(
                        &job_id_clone,
                        0.0,
                        Some("Translation cancelled".to_string()),
                    );
                }
                let _ = app_clone.emit(
                    "job-completed",
                    serde_json::json!({
                        "job_id": job_id_clone,
                        "kind": "translate",
                            "status": "cancelled",
                        "message": "Translation cancelled",
                    }),
                );
                if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                    stats_state.record_terminal(
                        &job_id_clone,
                        &req.input,
                        "cancelled",
                        &req.engine,
                        Some(&req.output),
                    );
                }
                let mut registry = controls_clone.lock().unwrap();
                registry.remove(&job_id_clone);
                return;
            }

            let batch_start = batch_idx * batch_size;
            let batch_end = (batch_start + chunk.len()).min(total);
            let pct = 10 + ((batch_start as f64 / total as f64) * 80.0) as i32;

            {
                let mut q = queue_clone.lock().unwrap();
                q.update_progress(
                    &job_id_clone,
                    pct as f64,
                    Some(format!(
                        "Translating lines {}-{}/{}",
                        batch_start + 1,
                        batch_end,
                        total
                    )),
                );
            }
            let _ = app_clone.emit("job-progress", serde_json::json!({
                "job_id": job_id_clone,
                "progress": pct,
                "message": format!("Translating lines {}-{}/{}", batch_start + 1, batch_end, total),
            }));

            let result = match req.engine.as_str() {
                "ollama" => {
                    let host = req
                        .host
                        .clone()
                        .unwrap_or_else(|| "http://localhost:11434".to_string());
                    let model = req.model.clone().unwrap_or_else(|| "llama3".to_string());
                    translate::translate_ollama(
                        &host,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                    .map(|lines| TranslationReport { lines, usage: None })
                }
                "libretranslate" => {
                    let host = req
                        .host
                        .clone()
                        .unwrap_or_else(|| "http://localhost:5000".to_string());
                    translate::translate_libretranslate(
                        &host,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                    .map(|lines| TranslationReport { lines, usage: None })
                }
                "deepl" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    translate::translate_deepl(&key, chunk, &req.source_lang, &req.target_lang)
                        .await
                        .map(|lines| TranslationReport { lines, usage: None })
                }
                "openai" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req
                        .model
                        .clone()
                        .unwrap_or_else(|| "gpt-4o-mini".to_string());
                    translate::translate_openai_reported(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "opencode" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req.model.clone().unwrap_or_default();
                    translate::translate_opencode_reported(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "gemini" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req.model.clone().unwrap_or_default();
                    translate::translate_gemini_reported(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "google" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    translate::translate_google(&key, chunk, &req.source_lang, &req.target_lang)
                        .await
                        .map(|lines| TranslationReport { lines, usage: None })
                }
                _ => {
                    let mut q = queue_clone.lock().unwrap();
                    q.update_status(&job_id_clone, JobStatus::Failed);
                    q.update_progress(&job_id_clone, 0.0, Some("Unknown engine".to_string()));
                    let _ = app_clone.emit(
                        "job-completed",
                        serde_json::json!({
                            "job_id": job_id_clone,
                            "kind": "translate",
                            "status": "failed",
                            "message": "Unknown translation engine",
                        }),
                    );
                    if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                        stats_state.record_terminal(
                            &job_id_clone,
                            &req.input,
                            "failed",
                            &req.engine,
                            Some(&req.output),
                        );
                    }
                    return;
                }
            };

            match result {
                Ok(report) => {
                    if let Some(batch_usage) = report.usage {
                        usage.add(batch_usage);
                    }
                    translated.extend(report.lines);
                }
                Err(e) => {
                    let mut q = queue_clone.lock().unwrap();
                    q.update_status(&job_id_clone, JobStatus::Failed);
                    q.update_progress(&job_id_clone, 0.0, Some(e.to_string()));
                    let _ = app_clone.emit(
                        "job-completed",
                        serde_json::json!({
                            "job_id": job_id_clone,
                            "kind": "translate",
                            "status": "failed",
                            "message": e.to_string(),
                        }),
                    );
                    if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                        stats_state.record_terminal(
                            &job_id_clone,
                            &req.input,
                            "failed",
                            &req.engine,
                            Some(&req.output),
                        );
                    }
                    return;
                }
            }
        }

        // Ensure we have the right number of translations
        if translated.len() != total {
            // Pad with original text if mismatch
            while translated.len() < total {
                translated.push(lines[translated.len()].text.clone());
            }
            translated.truncate(total);
        }
        if !glossary_entries.is_empty() {
            translated = translated
                .into_iter()
                .map(|line| crate::glossary::apply_entries(&line, &glossary_entries))
                .collect();
        }

        // Rebuild subtitle file
        {
            let mut q = queue_clone.lock().unwrap();
            q.update_progress(
                &job_id_clone,
                95.0,
                Some("Rebuilding subtitle file...".to_string()),
            );
        }
        let _ = app_clone.emit(
            "job-progress",
            serde_json::json!({
                "job_id": job_id_clone,
                "progress": 95,
                "message": "Rebuilding subtitle file...",
            }),
        );

        // Measure before `translated` is moved into the rebuild call.
        let stats_words: u64 = lines
            .iter()
            .map(|line| stats::count_words(&line.text))
            .sum();
        let stats_estimated_input: u64 = lines
            .iter()
            .map(|line| stats::estimate_tokens(&line.text))
            .sum();
        let stats_estimated_output: u64 = translated
            .iter()
            .map(|line| stats::estimate_tokens(line))
            .sum();

        if let Err(e) = rebuild_lines_async(&req.input, translated, &req.output).await {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Failed);
            q.update_progress(&job_id_clone, 0.0, Some(e.to_string()));
            let _ = app_clone.emit(
                "job-completed",
                serde_json::json!({
                    "job_id": job_id_clone,
                    "kind": "translate",
                    "kind": "translate",
                            "status": "failed",
                    "message": e.to_string(),
                }),
            );
            if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                let file = Path::new(&req.input)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(&req.input);
                stats_state.record(stats::TranslationRecord {
                    job_id: &job_id_clone,
                    file,
                    status: "failed",
                    engine: &req.engine,
                    words: 0,
                    exact: None,
                    estimated_input: 0,
                    estimated_output: 0,
                    output: Some(&req.output),
                });
            }
            let mut registry = controls_clone.lock().unwrap();
            registry.remove(&job_id_clone);
            return;
        }

        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Completed);
            q.update_progress(
                &job_id_clone,
                100.0,
                Some(format!("Translated {} lines", total)),
            );
        }
        let _ = app_clone.emit(
            "job-completed",
            serde_json::json!({
                "job_id": job_id_clone,
                "kind": "translate",
                "status": "completed",
                "message": format!("Translated {} lines", total),
                "output_path": req.output,
            }),
        );

        if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
            let reported = usage.is_reported();
            let ai_engine = matches!(
                req.engine.as_str(),
                "ollama" | "openai" | "opencode" | "gemini"
            );
            let file = Path::new(&req.input)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&req.input);
            stats_state.record(stats::TranslationRecord {
                job_id: &job_id_clone,
                file,
                status: "completed",
                engine: &req.engine,
                words: stats_words,
                exact: reported.then_some(usage),
                estimated_input: if reported || !ai_engine { 0 } else { stats_estimated_input },
                estimated_output: if reported || !ai_engine { 0 } else { stats_estimated_output },
                output: Some(&req.output),
            });
        }

        let mut registry = controls_clone.lock().unwrap();
        registry.remove(&job_id_clone);
    });

    Ok(job_id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineRequest {
    pub video_path: String,
    pub track_id: u64,
    pub engine: String,
    pub source_lang: String,
    pub target_lang: String,
    pub host: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
    pub auto_merge: bool,
    #[serde(default)]
    pub track_name: Option<String>,
    #[serde(default)]
    pub hearing_impaired: bool,
    #[serde(default)]
    pub set_default_subtitle: bool,
    /// Remove the source video after a successful merge. Never touched when
    /// merging fails or when the merged output would be the same file.
    #[serde(default)]
    pub delete_original_after_merge: bool,
}

async fn extract_lines_async(path: &str) -> Result<Vec<lines::SubtitleLine>, String> {
    let path = PathBuf::from(path);
    tokio::task::spawn_blocking(move || lines::extract_lines(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Rebuilds `original` with `translations` into `output` (in the original's
/// format), applying the RTL punctuation fix when enabled in the config.
async fn rebuild_lines_async(
    original: &str,
    translations: Vec<String>,
    output: &str,
) -> Result<(), String> {
    let (original, output) = (PathBuf::from(original), PathBuf::from(output));
    let rtl_fix = AppConfig::load().fix_rtl_punctuation;
    tokio::task::spawn_blocking(move || {
        lines::rebuild_lines(&original, &translations, &output, rtl_fix).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn emit_stage(app: &AppHandle, job_id: &str, stage: &str, progress: i32, message: &str) {
    let _ = app.emit(
        "job-progress",
        serde_json::json!({
            "job_id": job_id,
            "stage": stage,
            "progress": progress,
            "message": message,
        }),
    );
}

/// Runs the full extract -> translate -> (optional) merge pipeline for a single
/// video's subtitle track, reusing the same per-engine translate:: functions and
/// mkvtoolnix extract/merge calls used elsewhere, rather than reimplementing them.
#[tauri::command]
pub async fn run_translation_pipeline(
    app: AppHandle,
    queue: State<'_, SharedJobQueue>,
    controls: State<'_, JobControlRegistry>,
    request: PipelineRequest,
) -> Result<String, String> {
    let job_id = format!("pipeline-{}", uuid::Uuid::new_v4());

    {
        let mut q = queue.lock().map_err(|e| e.to_string())?;
        q.add(Job {
            id: job_id.clone(),
            job_type: JobType::Translate,
            status: JobStatus::Pending,
            input_file: request.video_path.clone(),
            output_file: None,
            progress: 0.0,
            message: Some("Queued".to_string()),
        });
    }
    let _ = app.emit("job-started", &job_id);

    let app_clone = app.clone();
    let queue_clone = queue.inner().clone();
    let controls_clone = controls.inner().clone();
    let job_id_clone = job_id.clone();
    let req = request;
    let paths = tool_paths();

    tokio::spawn(async move {
        let control = Arc::new(crate::jobs::JobControl::new());
        {
            let mut registry = controls_clone.lock().unwrap();
            registry.insert(job_id_clone.clone(), control.clone());
        }

        macro_rules! fail {
            ($msg:expr) => {{
                let __msg: String = $msg;
                {
                    let mut q = queue_clone.lock().unwrap();
                    q.update_status(&job_id_clone, JobStatus::Failed);
                    q.update_progress(&job_id_clone, 0.0, Some(__msg.clone()));
                }
                let _ = app_clone.emit(
                    "job-completed",
                    serde_json::json!({
                        "job_id": job_id_clone,
                        "stage": "error",
                        "kind": "translate",
                            "status": "failed",
                        "message": __msg,
                    }),
                );
                if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                    stats_state.record_terminal(
                        &job_id_clone,
                        &req.video_path,
                        "failed",
                        &req.engine,
                        None,
                    );
                }
                let mut registry = controls_clone.lock().unwrap();
                registry.remove(&job_id_clone);
                return;
            }};
        }

        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Running);
        }

        let video_stem = PathBuf::from(&req.video_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "subtitle".to_string());
        let video_dir = PathBuf::from(&req.video_path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));

        // Stage 1: extract
        emit_stage(
            &app_clone,
            &job_id_clone,
            "extracting",
            5,
            "Extracting subtitle track...",
        );
        // Name the files after the track's real format, so ASS keeps its styles.
        let track_format = {
            let (paths, video, track_id) = (paths.clone(), req.video_path.clone(), req.track_id);
            tokio::task::spawn_blocking(move || {
                mkvtoolnix::enumerate_tracks(&paths, &video).map(|info| {
                    info.tracks
                        .iter()
                        .find(|t| t.id == track_id)
                        .map(|t| t.subtitle_format())
                })
            })
            .await
        };
        let track_format = match track_format {
            Ok(Ok(Some(f))) => f,
            Ok(Ok(None)) => fail!(format!(
                "Track {} was not found in {}. Reload the file's tracks and try again.",
                req.track_id, req.video_path
            )),
            Ok(Err(e)) => fail!(e.to_string()),
            Err(e) => fail!(e.to_string()),
        };
        let pipeline = lines::pipeline_paths(
            Path::new(&req.video_path),
            &std::env::temp_dir(),
            &job_id_clone,
            &req.target_lang,
            track_format,
        );
        let extracted_path = pipeline.extracted.to_string_lossy().to_string();

        let extract_result = {
            let (paths, video, track_id, out) = (
                paths.clone(),
                req.video_path.clone(),
                req.track_id,
                extracted_path.clone(),
            );
            tokio::task::spawn_blocking(move || {
                mkvtoolnix::extract_subtitle_track(&paths, &video, track_id, &out)
            })
            .await
        };
        match extract_result {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => fail!(e.to_string()),
            Err(e) => fail!(e.to_string()),
        }

        // Stage 2: translate
        emit_stage(
            &app_clone,
            &job_id_clone,
            "translating",
            15,
            "Extracting lines...",
        );
        let lines = match extract_lines_async(&extracted_path).await {
            Ok(l) => l,
            Err(e) => {
                let _ = fs::remove_file(&extracted_path);
                fail!(e.to_string());
            }
        };

        let total = lines.len();
        let mut translated: Vec<String> = Vec::with_capacity(total);
        let batch_size = match req.engine.as_str() {
            "ollama" | "openai" => 25,
            // Free Zen models are slower and rate-limited; smaller batches keep
            // one bad request from wasting a whole screen of cues.
            "opencode" => 40,
            "gemini" => 80,
            _ => 10,
        };

        for (batch_idx, chunk) in lines.chunks(batch_size).enumerate() {
            control.wait_if_paused().await;
            if control.is_cancelled() {
                {
                    let mut q = queue_clone.lock().unwrap();
                    q.update_status(&job_id_clone, JobStatus::Cancelled);
                    q.update_progress(
                        &job_id_clone,
                        0.0,
                        Some("Translation cancelled".to_string()),
                    );
                }
                let _ = app_clone.emit(
                    "job-completed",
                    serde_json::json!({
                        "job_id": job_id_clone,
                        "stage": "error",
                        "kind": "translate",
                            "status": "cancelled",
                        "message": "Translation cancelled",
                    }),
                );
                if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                    stats_state.record_terminal(
                        &job_id_clone,
                        &req.video_path,
                        "cancelled",
                        &req.engine,
                        None,
                    );
                }
                let mut registry = controls_clone.lock().unwrap();
                registry.remove(&job_id_clone);
                return;
            }

            let batch_start = batch_idx * batch_size;
            let batch_end = (batch_start + chunk.len()).min(total);
            let pct = 15 + ((batch_start as f64 / total as f64) * 65.0) as i32;
            emit_stage(
                &app_clone,
                &job_id_clone,
                "translating",
                pct,
                &format!(
                    "Translating lines {}-{}/{}",
                    batch_start + 1,
                    batch_end,
                    total
                ),
            );

            let result = match req.engine.as_str() {
                "ollama" => {
                    let host = req
                        .host
                        .clone()
                        .unwrap_or_else(|| "http://localhost:11434".to_string());
                    let model = req.model.clone().unwrap_or_else(|| "llama3".to_string());
                    translate::translate_ollama(
                        &host,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "libretranslate" => {
                    let host = req
                        .host
                        .clone()
                        .unwrap_or_else(|| "http://localhost:5000".to_string());
                    translate::translate_libretranslate(
                        &host,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "deepl" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    translate::translate_deepl(&key, chunk, &req.source_lang, &req.target_lang)
                        .await
                }
                "openai" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req
                        .model
                        .clone()
                        .unwrap_or_else(|| "gpt-4o-mini".to_string());
                    translate::translate_openai(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "opencode" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req.model.clone().unwrap_or_default();
                    translate::translate_opencode(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "gemini" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    let model = req.model.clone().unwrap_or_default();
                    translate::translate_gemini(
                        &key,
                        &model,
                        chunk,
                        &req.source_lang,
                        &req.target_lang,
                    )
                    .await
                }
                "google" => {
                    let key = req.api_key.clone().unwrap_or_default();
                    translate::translate_google(&key, chunk, &req.source_lang, &req.target_lang)
                        .await
                }
                _ => {
                    let _ = fs::remove_file(&extracted_path);
                    fail!("Unknown translation engine".to_string());
                }
            };

            match result {
                Ok(batch_translated) => translated.extend(batch_translated),
                Err(e) => {
                    let _ = fs::remove_file(&extracted_path);
                    fail!(e.to_string());
                }
            }
        }

        if translated.len() != total {
            while translated.len() < total {
                translated.push(lines[translated.len()].text.clone());
            }
            translated.truncate(total);
        }

        let translated_srt = pipeline.output.to_string_lossy().to_string();

        emit_stage(
            &app_clone,
            &job_id_clone,
            "translating",
            82,
            "Rebuilding subtitle file...",
        );
        let stats_words: u64 = lines
            .iter()
            .map(|line| stats::count_words(&line.text))
            .sum();
        let stats_estimated_input: u64 = lines
            .iter()
            .map(|line| stats::estimate_tokens(&line.text))
            .sum();
        let stats_estimated_output: u64 = translated
            .iter()
            .map(|line| stats::estimate_tokens(line))
            .sum();

        if let Err(e) = rebuild_lines_async(&extracted_path, translated, &translated_srt).await {
            let _ = fs::remove_file(&extracted_path);
            fail!(e);
        }
        let _ = fs::remove_file(&extracted_path);

        // Stage 3: merge (optional)
        control.wait_if_paused().await;
        if control.is_cancelled() {
            {
                let mut q = queue_clone.lock().unwrap();
                q.update_status(&job_id_clone, JobStatus::Cancelled);
                q.update_progress(
                    &job_id_clone,
                    0.0,
                    Some("Translation cancelled".to_string()),
                );
            }
            let _ = app_clone.emit(
                "job-completed",
                serde_json::json!({
                    "job_id": job_id_clone,
                    "stage": "error",
                    "kind": "translate",
                            "status": "cancelled",
                    "message": "Translation cancelled",
                }),
            );
            if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
                stats_state.record_terminal(
                    &job_id_clone,
                    &req.video_path,
                    "cancelled",
                    &req.engine,
                    None,
                );
            }
            let mut registry = controls_clone.lock().unwrap();
            registry.remove(&job_id_clone);
            return;
        }

        let output_path = if req.auto_merge {
            emit_stage(
                &app_clone,
                &job_id_clone,
                "merging",
                90,
                "Merging translated subtitle into video...",
            );
            let merged_path = video_dir
                .join(format!("{}.{}.mkv", video_stem, req.target_lang))
                .to_string_lossy()
                .to_string();
            let sub_spec = mkvtoolnix::SubtitleMergeSpec {
                path: translated_srt.clone(),
                language: Some(req.target_lang.clone()),
                track_name: req.track_name.clone(),
                hearing_impaired: req.hearing_impaired,
                make_default: req.set_default_subtitle,
            };
            if let Err(e) = mkvtoolnix::merge_subtitles_async(
                &paths,
                &req.video_path,
                &[sub_spec],
                &merged_path,
                Some(control.token()),
                |pct| {
                    let merge_pct = 90.0 + (pct * 0.1);
                    {
                        let mut q = queue_clone.lock().unwrap();
                        q.update_progress(&job_id_clone, merge_pct, None);
                    }
                    emit_stage(
                        &app_clone,
                        &job_id_clone,
                        "merging",
                        merge_pct as i32,
                        &format!("Merging... {}%", pct as i32),
                    );
                },
            )
            .await
            {
                fail!(e.to_string());
            }
            merged_path
        } else {
            translated_srt.clone()
        };

        let mut completion_message = format!("Saved to {}", output_path);
        if req.auto_merge && req.delete_original_after_merge {
            let original = Path::new(&req.video_path);
            let merged = Path::new(&output_path);
            if original != merged {
                match std::fs::remove_file(original) {
                    Ok(()) => completion_message.push_str(" (original video removed)"),
                    Err(e) => completion_message.push_str(&format!(" (original video kept: {e})")),
                }
            } else {
                completion_message.push_str(" (original video not removed: output is the source)");
            }
        }

        {
            let mut q = queue_clone.lock().unwrap();
            q.update_status(&job_id_clone, JobStatus::Completed);
            q.update_progress(
                &job_id_clone,
                100.0,
                Some(completion_message.clone()),
            );
        }
        let _ = app_clone.emit(
            "job-completed",
            serde_json::json!({
                "job_id": job_id_clone,
                "kind": "translate",
                "stage": "done",
                "status": "completed",
                "message": completion_message,
                "output_path": output_path,
            }),
        );

        if let Some(stats_state) = app_clone.try_state::<stats::StatsState>() {
            let ai_engine = matches!(
                req.engine.as_str(),
                "ollama" | "openai" | "opencode" | "gemini"
            );
            let file = Path::new(&req.video_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&req.video_path);
            stats_state.record(stats::TranslationRecord {
                job_id: &job_id_clone,
                file,
                status: "completed",
                engine: &req.engine,
                words: stats_words,
                exact: None,
                estimated_input: if ai_engine { stats_estimated_input } else { 0 },
                estimated_output: if ai_engine { stats_estimated_output } else { 0 },
                output: Some(&output_path),
            });
        }

        let mut registry = controls_clone.lock().unwrap();
        registry.remove(&job_id_clone);
    });

    Ok(job_id)
}
