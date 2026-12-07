//! Online translation providers (Ollama, LibreTranslate, DeepL, OpenAI,
//! Google, OpenCode Zen). This is the single shared copy; it never reads
//! application config. OpenCode Zen can run two ways: through the HTTP API
//! (paid models, user key) or through an installed `opencode` CLI, which is the
//! only client OpenCode allows to use its free models.

use crate::lines::SubtitleLine;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use thiserror::Error;
use tokio::io::AsyncWriteExt;

/// Token usage reported by a provider for one translation call. Providers that
/// do not report usage return `None`, and the caller estimates from text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineUsage {
    pub input: u64,
    pub output: u64,
}

impl EngineUsage {
    pub fn add(&mut self, other: EngineUsage) {
        self.input += other.input;
        self.output += other.output;
    }

    pub fn is_reported(&self) -> bool {
        self.input > 0 || self.output > 0
    }
}

/// A translation plus whatever token usage the provider was willing to report.
#[derive(Debug, Clone, Default)]
pub struct TranslationReport {
    pub lines: Vec<String>,
    pub usage: Option<EngineUsage>,
}

#[derive(Debug, Error)]
pub enum TranslateError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("API error: {0}")]
    Api(String),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// Stable, locale-agnostic error code for a refused/unreachable connection
    /// (e.g. the target service isn't running). The frontend maps this exact
    /// string to a friendly, localized message rather than showing the raw
    /// reqwest error.
    #[error("connect_failed")]
    ConnectFailed,
    /// The engine answered, but could not get GPU memory (an Ollama `cudaMalloc failed`, a CUDA
    /// OOM, a llama.cpp allocation failure). Distinct from `Api` because retrying the same batch
    /// harder cannot help: the model does not fit. The `out_of_memory:` prefix is a stable code
    /// the UI matches to show an actionable message.
    #[error("out_of_memory: {0}")]
    OutOfMemory(String),
    /// A failure no retry can fix (bad key, quota exhausted, unknown model). Kept
    /// distinct from `Api` because `translate_resilient` retries `Api` errors
    /// by splitting the batch, which would turn one 401 into dozens of calls.
    #[error("{0}")]
    Fatal(String),
    /// A transient upstream failure (HTTP 500/502/503/504) worth retrying with
    /// the same batch; splitting only multiplies the load on an overloaded server.
    #[error("{0}")]
    Retryable(String),
}

/// Send a request, distinguishing a connection-refused/unreachable-host
/// failure from other HTTP errors so callers can surface a friendly message
/// instead of a raw reqwest error string.
async fn send_checked(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, TranslateError> {
    match request.send().await {
        Ok(resp) => Ok(resp),
        Err(e) if e.is_connect() => Err(TranslateError::ConnectFailed),
        Err(e) => Err(TranslateError::Http(e)),
    }
}

fn client(timeout_secs: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .unwrap_or_default()
}

const OPENAI_BASE: &str = "https://api.openai.com";
const GOOGLE_BASE: &str = "https://translation.googleapis.com";
const DEEPL_FREE_BASE: &str = "https://api-free.deepl.com";
const DEEPL_PAID_BASE: &str = "https://api.deepl.com";

fn deepl_base(api_key: &str) -> &'static str {
    if api_key.ends_with(":fx") {
        DEEPL_FREE_BASE
    } else {
        DEEPL_PAID_BASE
    }
}

// ─── Ollama ───

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaModel {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaTagResponse {
    pub models: Vec<OllamaModel>,
}

/// Parse Ollama response content into a Vec of translated strings.
/// Attempts multiple parsing strategies:
/// 1. Direct JSON array
/// 2. Array within markdown fences (```json...```)
/// 3. Array extracted from text by finding [ and ]
/// 4. Plain lines (if count matches expected)
fn parse_ollama_translations(content: &str, expected: usize) -> Result<Vec<String>, String> {
    let trimmed = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    if trimmed.is_empty() {
        return Err("empty response".to_string());
    }

    // Try direct JSON array parse
    if let Ok(translations) = serde_json::from_str::<Vec<String>>(trimmed) {
        return Ok(translations);
    }

    // Try extracting array from text (find [ and ])
    if let Some(start) = trimmed.find('[') {
        if let Some(end) = trimmed.rfind(']') {
            if start < end {
                let array_str = &trimmed[start..=end];
                if let Ok(translations) = serde_json::from_str::<Vec<String>>(array_str) {
                    return Ok(translations);
                }
            }
        }
    }

    // Fallback: split into lines and use if count matches
    let lines: Vec<String> = trimmed
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();
    if lines.len() == expected {
        return Ok(lines);
    }

    // All attempts failed. Truncate by characters, not bytes — model output
    // is often Arabic/CJK, and a byte slice at a non-boundary would panic.
    let snippet: String = trimmed.chars().take(120).collect();
    let ellipsis = if trimmed.chars().count() > 120 {
        "..."
    } else {
        ""
    };
    Err(format!("unparseable response: {}{}", snippet, ellipsis))
}

pub async fn detect_ollama(host: &str) -> Result<OllamaTagResponse, TranslateError> {
    let url = format!("{}/api/tags", host.trim_end_matches('/'));
    let resp = send_checked(client(10).get(&url)).await?;
    if !resp.status().is_success() {
        return Err(TranslateError::Api(format!(
            "Ollama returned {}",
            resp.status()
        )));
    }
    let data: OllamaTagResponse = resp.json().await?;
    Ok(data)
}

/// Language label for an LLM prompt: models understand "Arabic" better than "ar".
fn lang_label(code: &str) -> &str {
    subforge_metadata::languages::english_name(code).unwrap_or(code)
}

fn lines_as_json(lines: &[SubtitleLine]) -> String {
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    serde_json::to_string(&texts).unwrap_or_else(|_| "[]".to_string())
}

/// The one batch prompt shared by the cloud chat engines: numbered exactly
/// once, JSON in and JSON out, no prose. `texts` is already a JSON array.
fn translation_prompt(source: &str, target: &str, texts: &str, n: usize) -> String {
    format!(
        "Translate the following subtitle lines from {} to {}. \
Preserve meaning, tone, and approximate length. \
Input is a JSON array of {n} strings, one subtitle cue each. Return ONLY a JSON array of exactly {n} translated strings in the same order: never merge, split, drop or add entries. \
No markdown, no explanations.\n\n{texts}\n\nReturn: [\"...\", \"...\"]",
        source, target,
    )
}

/// Run `call` over `lines`; when a batch comes back with the wrong number of
/// entries (models merge or drop cues) or unparseable, split it in half and
/// retry, down to single cues, so one bad batch never misaligns or fails the
/// whole file. Transient upstream failures are retried with the same batch;
/// splitting them would multiply the load on an overloaded server.
async fn translate_resilient<'a, F, Fut>(
    lines: &'a [SubtitleLine],
    mut call: F,
) -> Result<Vec<String>, TranslateError>
where
    F: FnMut(&'a [SubtitleLine]) -> Fut,
    Fut: std::future::Future<Output = Result<Vec<String>, TranslateError>>,
{
    let mut out = Vec::with_capacity(lines.len());
    let mut queue: std::collections::VecDeque<&'a [SubtitleLine]> =
        std::collections::VecDeque::new();
    queue.push_back(lines);
    while let Some(chunk) = queue.pop_front() {
        if chunk.is_empty() {
            continue;
        }

        // A 503/502 is the server asking for time, not a malformed batch. Three
        // short retries ride out a demand spike; only then does the job fail.
        let mut attempt = 0u32;
        let result = loop {
            match call(chunk).await {
                Err(TranslateError::Retryable(_)) if attempt < 3 => {
                    attempt += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(
                        750u64 * (1u64 << attempt),
                    ))
                    .await;
                    continue;
                }
                other => break other,
            }
        };

        match result {
            Ok(t) if t.len() == chunk.len() => out.extend(t),
            Ok(t) if chunk.len() == 1 && !t.is_empty() => out.push(t.join(" ")),
            Ok(_) | Err(TranslateError::Api(_)) | Err(TranslateError::Json(_))
                if chunk.len() > 1 =>
            {
                let (a, b) = chunk.split_at(chunk.len() / 2);
                queue.push_front(b);
                queue.push_front(a);
            }
            Ok(_) => {
                return Err(TranslateError::Api(
                    "model returned no translation for a cue".to_string(),
                ))
            }
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

pub async fn translate_ollama(
    host: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    translate_resilient(lines, |chunk| {
        translate_ollama_batch(host, model, chunk, source, target)
    })
    .await
}

pub async fn translate_openai(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_openai_reported(api_key, model, lines, source, target)
            .await?
            .lines,
    )
}

/// OpenAI's chat completion reports `usage` on every response; keep it for the
/// Home dashboard without changing the public `translate_openai` shape.
pub async fn translate_openai_reported(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    translate_openai_reported_with_base(OPENAI_BASE, api_key, model, lines, source, target).await
}

pub(crate) async fn translate_openai_reported_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    let usage = Arc::new(Mutex::new(EngineUsage::default()));
    let reported = usage.clone();
    let translated = translate_resilient(lines, |chunk| {
        let usage = reported.clone();
        async move {
            let (lines, batch_usage) =
                translate_openai_batch(base_url, api_key, model, chunk, source, target).await?;
            if let Some(batch_usage) = batch_usage {
                if let Ok(mut total) = usage.lock() {
                    total.add(batch_usage);
                }
            }
            Ok(lines)
        }
    })
    .await?;
    let reported = *usage.lock().unwrap_or_else(|poison| poison.into_inner());
    Ok(TranslationReport {
        lines: translated,
        usage: reported.is_reported().then_some(reported),
    })
}

pub(crate) async fn translate_openai_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_openai_reported_with_base(base_url, api_key, model, lines, source, target)
            .await?
            .lines,
    )
}

/// True when a provider body is a GPU-allocation failure rather than a normal API error.
///
/// Ollama reports it as HTTP 500 with llama.cpp's stderr in the body:
/// `cudaMalloc failed: out of memory` / `failed to allocate CUDA0 buffer of size N`.
/// The worst thing to do with it is retry the batch smaller: the model is simply too big for
/// what is free right now.
fn out_of_memory_needed_mb(body: &str) -> Option<Option<u64>> {
    let lower = body.to_ascii_lowercase();
    let looks_like_oom = (lower.contains("cudamalloc")
        || lower.contains("cuda error: out of memory")
        || lower.contains("failed to allocate cuda")
        || lower.contains("failed to allocate compute buffers")
        || lower.contains("out of memory"))
        && !lower.contains("context length");
    if !looks_like_oom {
        return None;
    }
    // "failed to allocate CUDA0 buffer of size 485572608"
    let needed = lower
        .split("buffer of size ")
        .nth(1)
        .and_then(|rest| {
            rest.split(|c: char| !c.is_ascii_digit())
                .next()
                .filter(|digits| !digits.is_empty())
                .and_then(|digits| digits.parse::<u64>().ok())
        })
        .map(|bytes| bytes / (1024 * 1024));
    Some(needed)
}

/// Human sentence for an OOM, naming the model and what to do about it.
fn out_of_memory_message(provider: &str, model: &str, needed_mb: Option<u64>) -> String {
    let short = model.trim();
    let short = if short.is_empty() {
        "the selected model"
    } else {
        short
    };
    let needed = match needed_mb {
        Some(mb) if mb > 0 => format!(" It asked for about {mb} MB more of GPU memory."),
        _ => String::new(),
    };
    format!(
        "{provider} could not load '{short}': the GPU is out of memory.{needed} \
         Close other GPU apps, choose a smaller model, or run on the CPU."
    )
}

/// Error text for a failed provider call. Always names the HTTP status, since
/// several providers (and proxies) reject requests with an empty body.
fn api_error_message(provider: &str, status: reqwest::StatusCode, body: &str) -> String {
    let body = body.trim();
    if body.is_empty() {
        format!("{provider} error: HTTP {status} (empty response)")
    } else {
        format!("{provider} error: HTTP {status}: {body}")
    }
}

/// Request body for Ollama's OpenAI-compatible chat endpoint.
///
/// Reasoning is switched off: "thinking" models (e.g. gemma4) otherwise emit
/// thousands of hidden reasoning tokens per batch, which on a single-slot local
/// server pushes a 25-line batch past the client timeout with no progress.
fn ollama_chat_body(model: &str, prompt: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.3,
        "reasoning_effort": "none",
    })
}

async fn translate_ollama_batch(
    host: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    let target = lang_label(target);
    let source = lang_label(source);
    // Local model inference on a 25-line batch routinely exceeds 30s;
    // extend timeout to 5 minutes for more reliable inference.
    let client = client(300);
    let url = format!("{}/v1/chat/completions", host.trim_end_matches('/'));

    let texts = lines_as_json(lines);
    let n = lines.len();
    let prompt = format!(
        "Translate the following subtitle lines from {} to {}. \
Preserve the meaning, tone, and approximate length. \
Input is a JSON array of {n} strings, one subtitle cue each. Return ONLY a JSON array of exactly {n} translated strings in the same order: never merge, split, drop or add entries, and keep each translation on a single line. \
Do not add explanations or markdown formatting.\n\nLines:\n{texts}\n\nReturn format: [\"translation1\", \"translation2\", ...]",
        source,
        target,
    );

    let body = ollama_chat_body(model, &prompt);

    let resp = send_checked(client.post(&url).json(&body)).await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if let Some(needed) = out_of_memory_needed_mb(&text) {
            return Err(TranslateError::OutOfMemory(out_of_memory_message(
                "Ollama", model, needed,
            )));
        }
        return Err(TranslateError::Api(api_error_message(
            "Ollama", status, &text,
        )));
    }

    let body_text = resp.text().await.map_err(TranslateError::Http)?;
    if body_text.trim().is_empty() {
        return Err(TranslateError::Api(format!(
            "Ollama returned an empty response from model '{}'",
            model
        )));
    }

    let json_resp: serde_json::Value = serde_json::from_str(&body_text).map_err(|e| {
        TranslateError::Api(format!(
            "Ollama returned invalid JSON from model '{}': {}",
            model, e
        ))
    })?;

    let content = json_resp["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| TranslateError::Api("Missing response content".to_string()))?;

    parse_ollama_translations(content, lines.len()).map_err(|err| {
        TranslateError::Api(format!(
            "Ollama returned an unparseable response from model '{}': {}",
            model, err
        ))
    })
}

// ─── LibreTranslate ───

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibreLanguage {
    pub code: String,
    pub name: String,
}

pub async fn detect_libretranslate(host: &str) -> Result<Vec<LibreLanguage>, TranslateError> {
    let client = client(10);
    let base = host.trim_end_matches('/');
    for path in &["/languages", "/api/languages"] {
        if let Ok(resp) = client.get(format!("{}{}", base, path)).send().await {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<Vec<LibreLanguage>>().await {
                    return Ok(data);
                }
            }
        }
    }
    Err(TranslateError::Api(
        "LibreTranslate not reachable on /languages or /api/languages".to_string(),
    ))
}

pub async fn translate_libretranslate(
    host: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    let client = client(120);
    let url = format!("{}/translate", host.trim_end_matches('/'));

    // Send all lines in one request using numbered markers to preserve line identity
    let joined = lines
        .iter()
        .enumerate()
        .map(|(i, l)| format!("[{}]{}", i, l.text))
        .collect::<Vec<_>>()
        .join("\n");

    let body = serde_json::json!({
        "q": joined,
        "source": source,
        "target": target,
        "format": "text",
    });

    let resp = client.post(&url).json(&body).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(TranslateError::Api(api_error_message(
            "LibreTranslate",
            status,
            &text,
        )));
    }

    let json_resp: serde_json::Value = resp.json().await?;
    let block = json_resp["translatedText"]
        .as_str()
        .ok_or_else(|| TranslateError::Api("Missing translatedText".to_string()))?;

    let mut results = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let marker = format!("[{}]", i);
        let next_marker = format!("[{}]", i + 1);
        if let Some(start) = block.find(&marker) {
            let from = start + marker.len();
            let to = block[from..]
                .find(&next_marker)
                .map(|e| from + e)
                .unwrap_or(block.len());
            results.push(block[from..to].trim().to_string());
        } else {
            // Fallback: keep original text if marker not found
            results.push(line.text.clone());
        }
    }

    Ok(results)
}

// ─── DeepL ───

/// Languages DeepL's v2 API actually supports, out of the codes SubForge's
/// UI offers. Hindi (hi), Persian (fa), and Urdu (ur) are NOT supported by
/// DeepL and produce a 400 "source_lang not supported" if sent.
const DEEPL_LANGS: &[&str] = &[
    "en", "ar", "es", "fr", "de", "ja", "ko", "zh", "ru", "pt", "it", "tr", "nl", "pl", "sv", "id",
];

pub async fn translate_deepl(
    api_key: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    translate_deepl_with_base(deepl_base(api_key), api_key, lines, source, target).await
}

pub(crate) async fn translate_deepl_with_base(
    base_url: &str,
    api_key: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    // Validate that source and target languages are supported by DeepL
    for code in &[source, target] {
        if !DEEPL_LANGS.contains(&code.to_lowercase().as_str()) {
            return Err(TranslateError::Api(format!(
                "deepl_unsupported_lang:{}",
                code
            )));
        }
    }

    let url = format!("{}/v2/translate", base_url.trim_end_matches('/'));
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();

    let body = serde_json::json!({
        "text": texts,
        "source_lang": source.to_uppercase(),
        "target_lang": target.to_uppercase(),
    });

    let resp = client(30)
        .post(url)
        .header("Authorization", format!("DeepL-Auth-Key {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(TranslateError::Api(api_error_message(
            "DeepL", status, &text,
        )));
    }

    let json_resp: serde_json::Value = resp.json().await?;
    let translations: Vec<String> = json_resp["translations"]
        .as_array()
        .ok_or_else(|| TranslateError::Api("Missing translations array".to_string()))?
        .iter()
        .filter_map(|t| t["text"].as_str().map(|s| s.to_string()))
        .collect();

    Ok(translations)
}

// ─── OpenAI ───

async fn translate_openai_batch(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<(Vec<String>, Option<EngineUsage>), TranslateError> {
    let target = lang_label(target);
    let source = lang_label(source);
    let url = format!("{}/v1/chat/completions", base_url.trim_end_matches('/'));

    let texts = lines_as_json(lines);
    let prompt = translation_prompt(&source, &target, &texts, lines.len());

    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.3,
    });

    let resp = client(30)
        .post(url)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(TranslateError::Api(api_error_message(
            "OpenAI", status, &text,
        )));
    }

    let json_resp: serde_json::Value = resp.json().await?;
    let content = json_resp["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| TranslateError::Api("Missing response content".to_string()))?;

    let cleaned = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let translations: Vec<String> = serde_json::from_str(cleaned)?;
    let usage = json_resp["usage"]
        .get("prompt_tokens")
        .and_then(serde_json::Value::as_u64)
        .zip(
            json_resp["usage"]
                .get("completion_tokens")
                .and_then(serde_json::Value::as_u64),
        )
        .map(|(input, output)| EngineUsage { input, output });
    Ok((translations, usage))
}

// ─── OpenCode Zen ───

/// OpenCode Zen's OpenAI-compatible API root. The model list is read at
/// runtime (`GET /models`) instead of being hard-coded: free models come and go,
/// and only some of them speak `chat/completions` (others need `/responses`,
/// `/messages` or a proprietary endpoint). Free means a zero input *and* output
/// price in that list. Every request still needs the user's own Zen key — the
/// endpoint rejects anonymous calls, even for free models.
pub const OPENCODE_ZEN_BASE: &str = "https://opencode.ai/zen/v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZenModel {
    pub id: String,
    pub name: String,
    /// Input and output both cost zero.
    pub free: bool,
    pub context: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ZenModelsEnvelope {
    #[serde(default)]
    data: Vec<ZenModelRaw>,
}

#[derive(Debug, Deserialize)]
struct ZenModelRaw {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    recommended_api: Option<String>,
    #[serde(default)]
    cost: Option<ZenCost>,
    #[serde(default)]
    limit: Option<ZenLimit>,
}

#[derive(Debug, Deserialize)]
struct ZenCost {
    #[serde(default)]
    text: Option<ZenTextCost>,
}

#[derive(Debug, Deserialize)]
struct ZenTextCost {
    #[serde(default)]
    input: Option<ZenPrice>,
    #[serde(default)]
    output: Option<ZenPrice>,
}

#[derive(Debug, Deserialize)]
struct ZenPrice {
    #[serde(default)]
    price: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct ZenLimit {
    #[serde(default)]
    context: Option<u64>,
}

fn zen_price_is_zero(price: &Option<ZenPrice>) -> bool {
    price
        .as_ref()
        .and_then(|p| p.price)
        .is_some_and(|price| price == 0.0)
}

/// Parse `GET /v1/models`. Only models whose recommended API is
/// `chat-completions` are usable through [`translate_opencode`], so the rest are
/// dropped rather than offered and then failing at request time. Free models
/// come first, then alphabetical by name.
pub fn parse_zen_models(body: &str) -> Result<Vec<ZenModel>, TranslateError> {
    let envelope: ZenModelsEnvelope = serde_json::from_str(body)?;
    let mut models: Vec<ZenModel> = envelope
        .data
        .into_iter()
        .filter(|raw| raw.recommended_api.as_deref() == Some("chat-completions"))
        .filter(|raw| raw.kind.as_deref().is_none_or(|kind| kind == "chat"))
        .filter(|raw| !raw.id.trim().is_empty())
        .map(|raw| {
            let free = raw
                .cost
                .as_ref()
                .and_then(|cost| cost.text.as_ref())
                .is_some_and(|text| {
                    zen_price_is_zero(&text.input) && zen_price_is_zero(&text.output)
                });
            ZenModel {
                name: raw.name.unwrap_or_else(|| raw.id.clone()),
                id: raw.id,
                free,
                context: raw.limit.and_then(|limit| limit.context),
            }
        })
        .collect();
    models.sort_by(|a, b| {
        b.free
            .cmp(&a.free)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(models)
}

/// The model list, without needing a key (the endpoint is public; a key is
/// sent when there is one so a future authenticated list keeps working).
pub async fn detect_opencode_models(
    api_key: Option<&str>,
) -> Result<Vec<ZenModel>, TranslateError> {
    detect_opencode_models_with_base(OPENCODE_ZEN_BASE, api_key).await
}

pub(crate) async fn detect_opencode_models_with_base(
    base_url: &str,
    api_key: Option<&str>,
) -> Result<Vec<ZenModel>, TranslateError> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let mut request = client(20).get(&url);
    if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let resp = send_checked(request).await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(TranslateError::Api(api_error_message(
            "OpenCode Zen",
            status,
            &text,
        )));
    }
    parse_zen_models(&resp.text().await?)
}

pub async fn translate_opencode(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_opencode_reported(api_key, model, lines, source, target)
            .await?
            .lines,
    )
}

/// Same routing as `translate_opencode`, but keeps the CLI's token counts.
pub async fn translate_opencode_reported(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    // OpenCode's terms only let its own client use the free models, so a local
    // CLI — when present — is both the intended and the only working route for
    // them. Paid models still work through the API with the user's key.
    if let Some(cli) = find_opencode_cli() {
        return translate_opencode_cli_reported(&cli, model, lines, source, target).await;
    }
    Ok(TranslationReport {
        lines: translate_opencode_with_base(OPENCODE_ZEN_BASE, api_key, model, lines, source, target)
            .await?,
        usage: None,
    })
}

/// A locally installed OpenCode CLI, as found by [`detect_opencode_cli`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpencodeCli {
    pub path: String,
    pub version: Option<String>,
}

/// Executable names to look for, per platform.
fn opencode_bin_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["opencode.exe", "opencode.cmd", "opencode"]
    } else {
        &["opencode"]
    }
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Finds `opencode` on `PATH`, then in the places the official installer and
/// the common Node package managers put it. `SUBFORGE_OPENCODE_BIN` overrides
/// the search (and lets tests point at a stub); `SUBFORGE_DISABLE_OPENCODE_CLI`
/// forces the HTTP API instead.
pub fn find_opencode_cli() -> Option<PathBuf> {
    if std::env::var_os("SUBFORGE_DISABLE_OPENCODE_CLI").is_some() {
        return None;
    }
    if let Some(explicit) = std::env::var_os("SUBFORGE_OPENCODE_BIN") {
        let path = PathBuf::from(explicit);
        return is_executable_file(&path).then_some(path);
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in opencode_bin_names() {
                let candidate = dir.join(name);
                if is_executable_file(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    let mut candidates = vec![
        home.join(".local/bin/opencode"),
        home.join(".local/share/mise/shims/opencode"),
        home.join(".bun/bin/opencode"),
        home.join(".npm-global/bin/opencode"),
        home.join(".opencode/bin/opencode"),
        PathBuf::from("/usr/local/bin/opencode"),
        PathBuf::from("/opt/homebrew/bin/opencode"),
    ];
    #[cfg(windows)]
    {
        // npm/pnpm/bun installs and the official installer do not always put
        // opencode on the PATH of a GUI process.
        candidates.push(home.join(".opencode/bin/opencode.exe"));
        candidates.push(home.join(".bun/bin/opencode.exe"));
        if let Some(appdata) = std::env::var_os("APPDATA") {
            candidates.push(PathBuf::from(appdata).join("npm/opencode.cmd"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(Path::new(&local).join("pnpm/opencode.cmd"));
            candidates.push(Path::new(&local).join("Programs/opencode/opencode.exe"));
        }
    }
    candidates.into_iter().find(|path| is_executable_file(path))
}

pub async fn detect_opencode_cli() -> Option<OpencodeCli> {
    let path = find_opencode_cli()?;
    let output = tokio::process::Command::new(&path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .await
        .ok()?;
    let version = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string);
    Some(OpencodeCli {
        path: path.to_string_lossy().into_owned(),
        version,
    })
}

/// The most useful line an OpenCode CLI failure printed. OpenCode reports most
/// errors as JSON events on **stdout**, not stderr, so a stderr-only diagnostic
/// says "no error output" precisely when the reason is available. Prefer a
/// structured `error` event, then the last non-empty line of either stream.
fn opencode_cli_detail(stdout: &str, stderr: &str) -> Option<String> {
    for line in stdout.lines().rev() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if event.get("type").and_then(|kind| kind.as_str()) != Some("error") {
            continue;
        }
        let message = event["error"]["data"]["message"]
            .as_str()
            .or_else(|| event["error"]["message"].as_str())
            .or_else(|| event["error"]["data"]["name"].as_str());
        if let Some(message) = message.filter(|message| !message.trim().is_empty()) {
            return Some(cli_detail_line(message));
        }
    }
    let candidate = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .last()?;
    Some(cli_detail_line(candidate))
}

/// One bounded line for the job list, never a wall of JSON.
fn cli_detail_line(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    const MAX: usize = 300;
    if one_line.chars().count() <= MAX {
        one_line
    } else {
        let cut: String = one_line.chars().take(MAX).collect();
        format!("{cut}…")
    }
}

/// The executable is being replaced while we try to run it. Linux ETXTBSY (26),
/// Windows ERROR_SHARING_VIOLATION (32). Both are transient.
fn cli_busy(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(26) | Some(32))
}

/// Translate one batch through `opencode run`. The CLI is the OpenCode client,
/// so the free models work here even though the same models are rejected for
/// third-party API callers.
pub async fn translate_opencode_cli(
    cli: &Path,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_opencode_cli_reported(cli, model, lines, source, target)
            .await?
            .lines,
    )
}

/// Translate through the CLI and keep the `step_finish` token counts.
pub async fn translate_opencode_cli_reported(
    cli: &Path,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    if model.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "opencode_model_required: choose an OpenCode model".to_string(),
        ));
    }
    let target_label = lang_label(target);
    let source_label = lang_label(source);
    let prompt = translation_prompt(
        &source_label,
        &target_label,
        &lines_as_json(lines),
        lines.len(),
    );
    let model_id = if model.starts_with("opencode/") {
        model.to_string()
    } else {
        format!("opencode/{model}")
    };

    let build_command = || {
        let mut command = tokio::process::Command::new(cli);
        command
            .arg("run")
            .arg("--format")
            .arg("json")
            .arg("--archived")
            .arg("--model")
            .arg(&model_id)
            // The prompt goes through stdin, never argv. On Windows the CLI is
            // a .cmd shim parsed by cmd.exe: a 40-cue JSON prompt in argv can
            // exceed the command-line limit or have its quotes/percent signs
            // mangled, and the CLI then exits 1 without printing anything.
            // stdin is byte-exact on every platform.
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(std::env::temp_dir())
            .kill_on_drop(true);

        // On Windows the CLI is a .cmd shim, so each batch spawns cmd.exe and
        // opens a console window. CREATE_NO_WINDOW keeps dozens of black
        // windows from flashing while a subtitle translates.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.as_std_mut().creation_flags(CREATE_NO_WINDOW);
        }
        command
    };

    // A package manager may be replacing the CLI exactly when we exec it;
    // ETXTBSY (Linux) / sharing violation (Windows) is transient, not a reason
    // to fail a subtitle batch. Retry briefly before reporting.
    let mut attempt = 0u32;
    let mut child = loop {
        match build_command().spawn() {
            Ok(child) => break child,
            Err(err) if cli_busy(&err) && attempt < 5 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(40 * u64::from(attempt))).await;
            }
            Err(err) => {
                return Err(TranslateError::Fatal(format!(
                    "opencode_cli_failed: could not start the OpenCode CLI at {} ({err})",
                    cli.display()
                )))
            }
        }
    };

    let mut stdin = child.stdin.take();
    let write_prompt = async move {
        if let Some(mut pipe) = stdin {
            // The CLI may reject a flag or be signed out and exit before reading
            // stdin. EPIPE here is a symptom; the real message is in its output.
            let _ = pipe.write_all(prompt.as_bytes()).await;
            let _ = pipe.shutdown().await;
        }
    };

    let output = tokio::time::timeout(Duration::from_secs(300), async move {
        let (_, output) = tokio::join!(write_prompt, child.wait_with_output());
        output
    })
    .await
    .map_err(|_| {
        TranslateError::Fatal(
            "opencode_cli_timeout: the OpenCode CLI did not answer within 5 minutes".to_string(),
        )
    })??;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let detail = opencode_cli_detail(&stdout, &stderr);
        let code = output
            .status
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "terminated".to_string());
        if detail
            .as_deref()
            .is_some_and(|text| {
                let lower = text.to_lowercase();
                lower.contains("auth")
                    || lower.contains("login")
                    || lower.contains("credential")
                    || lower.contains("signed in")
            })
        {
            return Err(TranslateError::Fatal(format!(
                "opencode_auth: the OpenCode CLI is not signed in ({})",
                detail.unwrap_or_default()
            )));
        }
        let detail = detail.unwrap_or_else(|| {
            "the CLI printed nothing; run `opencode auth login` and test `opencode run` in a terminal"
                .to_string()
        });
        return Err(TranslateError::Fatal(format!(
            "opencode_cli_failed: OpenCode CLI exited with code {code} — {detail}"
        )));
    }

    // `--format json` writes one JSON event per line. Only `text` parts are the
    // answer; step/tool/reasoning events are ignored.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut text = String::new();
    let mut reported_error: Option<String> = None;
    let mut usage = EngineUsage::default();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match event.get("type").and_then(|t| t.as_str()) {
            Some("text") => {
                if let Some(part) = event["part"]["text"].as_str() {
                    text.push_str(part);
                }
            }
            Some("step_finish") => {
                if let Some(tokens) = event["part"]["tokens"].as_object() {
                    usage.add(EngineUsage {
                        input: tokens.get("input").and_then(serde_json::Value::as_u64).unwrap_or(0),
                        output: tokens
                            .get("output")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0),
                    });
                }
            }
            Some("error") => {
                reported_error = event["error"]["data"]["message"]
                    .as_str()
                    .or_else(|| event["error"]["message"].as_str())
                    .map(str::to_string)
                    .or_else(|| Some(line.to_string()));
            }
            _ => {}
        }
    }

    if text.trim().is_empty() {
        let detail = reported_error.unwrap_or_else(|| {
            opencode_cli_detail(&stdout, &stderr).unwrap_or_else(|| "no output".to_string())
        });
        return Err(TranslateError::Api(format!(
            "OpenCode CLI returned no text (model '{model_id}'): {detail}"
        )));
    }

    let parsed = parse_ollama_translations(&text, lines.len()).map_err(|err| {
        TranslateError::Api(format!(
            "OpenCode CLI returned an unparseable response from '{model_id}': {err}"
        ))
    })?;
    Ok(TranslationReport {
        lines: parsed,
        usage: usage.is_reported().then_some(usage),
    })
}

pub(crate) async fn translate_opencode_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    if api_key.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "opencode_auth: no OpenCode Zen API key is configured".to_string(),
        ));
    }
    if model.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "opencode_model_required: choose an OpenCode Zen model".to_string(),
        ));
    }
    translate_resilient(lines, |chunk| {
        translate_opencode_batch(base_url, api_key, model, chunk, source, target)
    })
    .await
}

async fn translate_opencode_batch(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    let target = lang_label(target);
    let source = lang_label(source);
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));

    let texts = lines_as_json(lines);
    let prompt = translation_prompt(&source, &target, &texts, lines.len());
    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "temperature": 0.3,
        "stream": false,
    });

    // Free cloud models queue behind other users; a 20-line batch routinely
    // takes longer than the 30s an OpenAI call gets.
    let resp = send_checked(
        client(120)
            .post(&url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("Content-Type", "application/json")
            .json(&body),
    )
    .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(match status.as_u16() {
            401 | 403 => TranslateError::Fatal(
                "opencode_auth: OpenCode Zen rejected the API key".to_string(),
            ),
            429 => TranslateError::Fatal(
                "opencode_rate_limited: OpenCode Zen is rate limiting this model".to_string(),
            ),
            _ => TranslateError::Api(api_error_message("OpenCode Zen", status, &text)),
        });
    }

    let body_text = resp.text().await?;
    let json_resp: serde_json::Value = serde_json::from_str(&body_text).map_err(|_| {
        TranslateError::Api(format!(
            "OpenCode Zen returned a non-JSON response from model '{model}'"
        ))
    })?;
    let content = json_resp["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_default();
    if content.trim().is_empty() {
        return Err(TranslateError::Fatal(format!(
            "opencode_empty: OpenCode Zen model '{model}' returned no translation"
        )));
    }
    parse_ollama_translations(content, lines.len()).map_err(|err| {
        TranslateError::Api(format!(
            "OpenCode Zen returned an unparseable response from model '{model}': {err}"
        ))
    })
}

/// Validate a key with the smallest real request: one short prompt to a model
/// the caller already picked (usually the first free one).
pub async fn test_opencode_key(api_key: &str, model: &str) -> Result<(), TranslateError> {
    test_opencode_key_with_base(OPENCODE_ZEN_BASE, api_key, model).await
}

pub(crate) async fn test_opencode_key_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
) -> Result<(), TranslateError> {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": "Reply with the single word OK."}],
        "max_tokens": 8,
        "temperature": 0.0,
    });
    let resp = send_checked(
        client(60)
            .post(&url)
            .header("Authorization", format!("Bearer {api_key}"))
            .header("Content-Type", "application/json")
            .json(&body),
    )
    .await?;
    if resp.status().is_success() {
        Ok(())
    } else {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        Err(TranslateError::Api(match status.as_u16() {
            401 | 403 => "OpenCode Zen rejected the API key".to_string(),
            429 => "OpenCode Zen is rate limiting this model".to_string(),
            _ => api_error_message("OpenCode Zen", status, &text),
        }))
    }
}

// ─── Google Gemini (Generative Language API) ───

/// Gemini's Generative Language API. The Free tier covers text Flash and
/// Flash-Lite models with free input/output tokens; the pricing page marks
/// which models are included, and `gemini_free_tier` tracks the ones that were
/// free when this engine was written. Free-tier content may be used to improve
/// Google's products, so the UI warns about it.
pub const GEMINI_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiModel {
    pub id: String,
    pub name: String,
    /// A hint from the published pricing table, not an API guarantee.
    pub free: bool,
    pub context: Option<u64>,
}

/// Model ids the pricing page listed as free-tier text models. The list is a
/// hint only: every listed text model stays selectable, and a model that is no
/// longer free returns a clear quota error instead of disappearing.
fn gemini_free_tier(id: &str) -> bool {
    const FREE: &[&str] = &[
        "gemini-3.8-flash",
        "gemini-3.6-flash",
        "gemini-3.5-flash-lite",
        "gemini-2.5-flash",
        "gemini-2.5-flash-lite",
        "gemini-2.0-flash",
        "gemini-2.0-flash-lite",
    ];
    FREE.iter()
        .any(|model| id == *model || id.starts_with(&format!("{model}-")))
}

fn gemini_is_text_model(id: &str, methods: &[String]) -> bool {
    if !methods.iter().any(|method| method == "generateContent") {
        return false;
    }
    const NOT_TRANSLATION: &[&str] = &[
        "embedding",
        "tts",
        "image",
        "live",
        "audio",
        "robotics",
        "computer-use",
        "veo",
        "imagen",
        "native-audio",
    ];
    !NOT_TRANSLATION.iter().any(|part| id.contains(part))
}

/// Parse `GET /v1beta/models`. Free models first, then alphabetical.
pub fn parse_gemini_models(body: &str) -> Result<Vec<GeminiModel>, TranslateError> {
    #[derive(Deserialize)]
    struct Envelope {
        #[serde(default)]
        models: Vec<Raw>,
    }
    #[derive(Deserialize)]
    struct Raw {
        #[serde(default)]
        name: String,
        #[serde(default, rename = "displayName")]
        display_name: Option<String>,
        #[serde(default, rename = "supportedGenerationMethods")]
        methods: Vec<String>,
        #[serde(default, rename = "inputTokenLimit")]
        input_token_limit: Option<u64>,
    }

    let envelope: Envelope = serde_json::from_str(body)?;
    let mut models: Vec<GeminiModel> = envelope
        .models
        .into_iter()
        .filter_map(|raw| {
            let id = raw.name.strip_prefix("models/").unwrap_or(&raw.name);
            if id.is_empty() || !gemini_is_text_model(id, &raw.methods) {
                return None;
            }
            Some(GeminiModel {
                id: id.to_string(),
                name: raw.display_name.unwrap_or_else(|| id.to_string()),
                free: gemini_free_tier(id),
                context: raw.input_token_limit,
            })
        })
        .collect();
    models.sort_by(|a, b| {
        b.free
            .cmp(&a.free)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(models)
}

pub async fn detect_gemini_models(api_key: &str) -> Result<Vec<GeminiModel>, TranslateError> {
    detect_gemini_models_with_base(GEMINI_BASE, api_key).await
}

pub(crate) async fn detect_gemini_models_with_base(
    base_url: &str,
    api_key: &str,
) -> Result<Vec<GeminiModel>, TranslateError> {
    if api_key.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "gemini_auth: no Gemini API key is configured".to_string(),
        ));
    }
    let url = format!("{}/models?key={}", base_url.trim_end_matches('/'), api_key);
    let resp = send_checked(client(30).get(&url)).await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(gemini_error(status, &text));
    }
    parse_gemini_models(&resp.text().await?)
}

pub async fn translate_gemini(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_gemini_reported(api_key, model, lines, source, target)
            .await?
            .lines,
    )
}

/// Gemini reports `usageMetadata` on every generateContent response.
pub async fn translate_gemini_reported(
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    translate_gemini_reported_with_base(GEMINI_BASE, api_key, model, lines, source, target).await
}

pub(crate) async fn translate_gemini_reported_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<TranslationReport, TranslateError> {
    if api_key.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "gemini_auth: no Gemini API key is configured".to_string(),
        ));
    }
    if model.trim().is_empty() {
        return Err(TranslateError::Fatal(
            "gemini_model_required: choose a Gemini model".to_string(),
        ));
    }
    let usage = Arc::new(Mutex::new(EngineUsage::default()));
    let reported = usage.clone();
    let translated = translate_resilient(lines, |chunk| {
        let usage = reported.clone();
        async move {
            let (lines, batch_usage) =
                translate_gemini_batch(base_url, api_key, model, chunk, source, target).await?;
            if let Some(batch_usage) = batch_usage {
                if let Ok(mut total) = usage.lock() {
                    total.add(batch_usage);
                }
            }
            Ok(lines)
        }
    })
    .await?;
    let reported = *usage.lock().unwrap_or_else(|poison| poison.into_inner());
    Ok(TranslationReport {
        lines: translated,
        usage: reported.is_reported().then_some(reported),
    })
}

pub(crate) async fn translate_gemini_with_base(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    Ok(
        translate_gemini_reported_with_base(base_url, api_key, model, lines, source, target)
            .await?
            .lines,
    )
}

async fn translate_gemini_batch(
    base_url: &str,
    api_key: &str,
    model: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<(Vec<String>, Option<EngineUsage>), TranslateError> {
    let source = lang_label(source);
    let target = lang_label(target);
    let prompt = translation_prompt(&source, &target, &lines_as_json(lines), lines.len());
    let url = format!(
        "{}/models/{}:generateContent?key={}",
        base_url.trim_end_matches('/'),
        model,
        api_key
    );
    let body = serde_json::json!({
        "contents": [{"role": "user", "parts": [{"text": prompt}]}],
        "generationConfig": {
            "temperature": 0.3,
            "responseMimeType": "application/json"
        }
    });

    let resp = send_checked(
        client(120)
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&body),
    )
    .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(gemini_error(status, &text));
    }

    let json_resp: serde_json::Value = resp.json().await?;
    let blocked = json_resp["promptFeedback"]["blockReason"]
        .as_str()
        .map(str::to_string);
    if let Some(reason) = blocked {
        return Err(TranslateError::Api(format!(
            "Gemini blocked the prompt ({reason})"
        )));
    }
    let Some(parts) = json_resp["candidates"][0]["content"]["parts"].as_array() else {
        return Err(TranslateError::Api(
            "Gemini returned no candidates".to_string(),
        ));
    };
    let mut text = String::new();
    for part in parts {
        // Reasoning models add thought parts; they are not the answer.
        if part["thought"].as_bool() == Some(true) {
            continue;
        }
        if let Some(chunk) = part["text"].as_str() {
            text.push_str(chunk);
        }
    }
    if text.trim().is_empty() {
        return Err(TranslateError::Fatal(format!(
            "gemini_empty: Gemini model '{model}' returned no translation"
        )));
    }
    let parsed = parse_ollama_translations(&text, lines.len()).map_err(|err| {
        TranslateError::Api(format!(
            "Gemini returned an unparseable response from '{model}': {err}"
        ))
    })?;
    let usage = json_resp["usageMetadata"]
        .get("promptTokenCount")
        .and_then(serde_json::Value::as_u64)
        .zip(
            json_resp["usageMetadata"]
                .get("candidatesTokenCount")
                .and_then(serde_json::Value::as_u64),
        )
        .map(|(input, output)| EngineUsage { input, output });
    Ok((parsed, usage))
}

fn gemini_error(status: reqwest::StatusCode, body: &str) -> TranslateError {
    match status.as_u16() {
        400 | 401 | 403 => TranslateError::Fatal(
            "gemini_auth: Gemini rejected the API key (create one at aistudio.google.com/apikey)"
                .to_string(),
        ),
        429 => TranslateError::Fatal(
            "gemini_rate_limited: the Gemini free tier allows 5 requests per minute and 20 per \
             day for this model; wait a minute, choose Flash-Lite, or enable billing"
                .to_string(),
        ),
        // Google overloads a model from time to time and returns 503 (sometimes
        // 500/502/504). Retrying the same batch is the right move; splitting it
        // into smaller calls only adds to the spike.
        500 | 502 | 503 | 504 => TranslateError::Retryable(format!(
            "gemini_busy: Gemini is temporarily unavailable (HTTP {}); retry in a moment or pick \
             another model",
            status.as_u16()
        )),
        _ => TranslateError::Api(api_error_message("Gemini", status, body)),
    }
}

/// A key is valid when the model list answers; that costs no generation quota.
pub async fn test_gemini_key(api_key: &str) -> Result<(), TranslateError> {
    detect_gemini_models(api_key).await.map(|_| ())
}

// ─── Google Translate ───

pub async fn translate_google(
    api_key: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    translate_google_with_base(GOOGLE_BASE, api_key, lines, source, target).await
}

pub(crate) async fn translate_google_with_base(
    base_url: &str,
    api_key: &str,
    lines: &[SubtitleLine],
    source: &str,
    target: &str,
) -> Result<Vec<String>, TranslateError> {
    let url = format!(
        "{}/language/translate/v2?key={api_key}",
        base_url.trim_end_matches('/')
    );

    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    let body = serde_json::json!({
        "q": texts,
        "source": source,
        "target": target,
        "format": "text",
    });

    let resp = client(30).post(&url).json(&body).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(TranslateError::Api(api_error_message(
            "Google Translate",
            status,
            &text,
        )));
    }

    let json_resp: serde_json::Value = resp.json().await?;
    let translations: Vec<String> = json_resp["data"]["translations"]
        .as_array()
        .ok_or_else(|| TranslateError::Api("Missing translations array".to_string()))?
        .iter()
        .filter_map(|t| t["translatedText"].as_str().map(|s| s.to_string()))
        .collect();

    Ok(translations)
}

// ─── Settings "Test" button validation calls (lightest official endpoint per provider) ───

pub async fn test_deepl_key(api_key: &str) -> Result<(), TranslateError> {
    test_deepl_key_with_base(deepl_base(api_key), api_key).await
}

pub(crate) async fn test_deepl_key_with_base(
    base_url: &str,
    api_key: &str,
) -> Result<(), TranslateError> {
    let url = format!("{}/v2/usage", base_url.trim_end_matches('/'));
    let resp = send_checked(
        client(10)
            .get(url)
            .header("Authorization", format!("DeepL-Auth-Key {api_key}")),
    )
    .await?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(TranslateError::Api(format!(
            "DeepL returned {}",
            resp.status()
        )))
    }
}

pub async fn test_openai_key(api_key: &str) -> Result<(), TranslateError> {
    test_openai_key_with_base(OPENAI_BASE, api_key).await
}

pub(crate) async fn test_openai_key_with_base(
    base_url: &str,
    api_key: &str,
) -> Result<(), TranslateError> {
    let url = format!("{}/v1/models", base_url.trim_end_matches('/'));
    let resp = send_checked(
        client(10)
            .get(url)
            .header("Authorization", format!("Bearer {api_key}")),
    )
    .await?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(TranslateError::Api(format!(
            "OpenAI returned {}",
            resp.status()
        )))
    }
}

pub async fn test_google_key(api_key: &str) -> Result<(), TranslateError> {
    test_google_key_with_base(GOOGLE_BASE, api_key).await
}

pub(crate) async fn test_google_key_with_base(
    base_url: &str,
    api_key: &str,
) -> Result<(), TranslateError> {
    let url = format!(
        "{}/language/translate/v2/languages?key={api_key}",
        base_url.trim_end_matches('/')
    );
    let resp = send_checked(client(10).get(&url)).await?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(TranslateError::Api(format!(
            "Google Translate returned {}",
            resp.status()
        )))
    }
}

#[cfg(test)]
mod out_of_memory_tests {
    use super::{out_of_memory_message, out_of_memory_needed_mb};

    /// The exact body a user pasted from the batch screen: Ollama 500, llama.cpp stderr inside.
    const REAL_BODY: &str = r#"{"error":{"message":"llama-server process has terminated: exit status 1: cudaMalloc failed: out of memory\nggml_gallocr_reserve_n_impl: failed to allocate CUDA0 buffer of size 485572608\ngraph_reserve: failed to allocate compute buffers\nllama_init_from_model: failed to initialize the context: failed to allocate compute pp buffers","type":"api_error"}}"#;

    #[test]
    fn the_real_ollama_body_is_recognised_with_its_size() {
        assert_eq!(out_of_memory_needed_mb(REAL_BODY), Some(Some(463)));
    }

    #[test]
    fn an_oom_without_a_size_still_counts() {
        assert_eq!(
            out_of_memory_needed_mb("CUDA error: out of memory"),
            Some(None)
        );
    }

    #[test]
    fn a_context_length_error_is_not_an_oom() {
        assert_eq!(
            out_of_memory_needed_mb("the model is out of memory because context length 9000"),
            None
        );
        assert_eq!(
            out_of_memory_needed_mb("{\"error\":\"model not found\"}"),
            None
        );
    }

    #[test]
    fn the_message_names_the_model_the_size_and_the_way_out() {
        let message = out_of_memory_message("Ollama", "gemma3:12b", Some(463));
        assert!(message.contains("gemma3:12b"), "{message}");
        assert!(message.contains("463 MB"), "{message}");
        assert!(message.contains("smaller model"), "{message}");
        assert!(message.contains("CPU"), "{message}");

        // No model configured and no size parsed: still readable, no empty quotes.
        let message = out_of_memory_message("Ollama", "  ", None);
        assert!(message.contains("the selected model"), "{message}");
        assert!(!message.contains("''"), "{message}");
    }

    #[test]
    fn the_stable_code_prefix_lets_the_ui_localise_it() {
        let error = super::TranslateError::OutOfMemory(out_of_memory_message(
            "Ollama",
            "gemma3:12b",
            Some(463),
        ));
        let text = error.to_string();
        assert!(text.starts_with("out_of_memory: "), "{text}");
    }
}

#[cfg(test)]
mod ollama_parse_tests {
    use super::parse_ollama_translations;

    #[test]
    fn test_plain_json_array() {
        let result = parse_ollama_translations(r#"["Hola", "Mundo"]"#, 2).unwrap();
        assert_eq!(result, vec!["Hola", "Mundo"]);
    }

    #[test]
    fn test_fenced_json_array() {
        let content = "```json\n[\"Hola\", \"Mundo\"]\n```";
        let result = parse_ollama_translations(content, 2).unwrap();
        assert_eq!(result, vec!["Hola", "Mundo"]);
    }

    #[test]
    fn test_array_embedded_in_prose() {
        let content = "Here are the translations:\n[\"Hola\", \"Mundo\"]\nHope this helps!";
        let result = parse_ollama_translations(content, 2).unwrap();
        assert_eq!(result, vec!["Hola", "Mundo"]);
    }

    #[test]
    fn test_plain_lines_fallback() {
        let result = parse_ollama_translations("Hola\nMundo", 2).unwrap();
        assert_eq!(result, vec!["Hola", "Mundo"]);
    }

    #[test]
    fn test_empty_content() {
        let result = parse_ollama_translations("", 2);
        assert!(result.unwrap_err().contains("empty response"));
    }

    #[test]
    fn test_long_multibyte_content_does_not_panic() {
        // Arabic model output longer than the 120-char snippet cap — the
        // error snippet must truncate by characters, not bytes.
        let content = "ترجمة غير صالحة ".repeat(20);
        let result = parse_ollama_translations(&content, 2);
        assert!(result.unwrap_err().contains("unparseable response"));
    }
}

#[cfg(test)]
mod resilient_tests {
    use super::{translate_resilient, TranslateError};
    use crate::lines::SubtitleLine;

    fn lines(n: usize) -> Vec<SubtitleLine> {
        (0..n)
            .map(|i| SubtitleLine {
                id: i,
                start: 0,
                end: 0,
                text: format!("line {i}"),
            })
            .collect()
    }

    #[tokio::test]
    async fn splits_batches_the_model_gets_wrong() {
        let input = lines(8);
        // A model that merges cues whenever it sees more than 2 of them at once.
        let out = translate_resilient(&input, |chunk| {
            let texts: Vec<String> = chunk.iter().map(|l| l.text.to_uppercase()).collect();
            async move {
                if texts.len() > 2 {
                    Ok(vec![texts.join(" ")])
                } else {
                    Ok(texts)
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(out.len(), 8);
        assert_eq!(out[0], "LINE 0");
        assert_eq!(out[7], "LINE 7");
    }

    #[tokio::test]
    async fn connection_errors_are_not_retried() {
        let input = lines(4);
        let res =
            translate_resilient(&input, |_| async { Err(TranslateError::ConnectFailed) }).await;
        assert!(matches!(res, Err(TranslateError::ConnectFailed)));
    }
}

#[cfg(test)]
mod ollama_body_tests {
    use super::{api_error_message, ollama_chat_body};

    #[test]
    fn api_error_includes_status_even_when_body_is_empty() {
        let m = api_error_message("DeepL", reqwest::StatusCode::FORBIDDEN, "");
        assert!(m.contains("403") && m.contains("DeepL"), "{m}");
    }

    #[test]
    fn disables_reasoning_so_batches_do_not_stall() {
        let b = ollama_chat_body("gemma4:12b", "hi");
        assert_eq!(b["reasoning_effort"], "none");
        assert_eq!(b["model"], "gemma4:12b");
        assert_eq!(b["messages"][0]["content"], "hi");
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;
    use axum::{
        http::StatusCode,
        routing::{get, post},
        Json, Router,
    };
    use std::sync::{Arc, Mutex};

    async fn serve(app: Router) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        format!("http://{addr}")
    }

    fn lines() -> Vec<SubtitleLine> {
        vec![SubtitleLine {
            id: 0,
            start: 0,
            end: 1000,
            text: "Hello".into(),
        }]
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn openai_prompt_names_source_language() {
        let seen: Arc<Mutex<String>> = Arc::default();
        let s = seen.clone();
        let app = Router::new().route(
            "/v1/chat/completions",
            post(move |Json(b): Json<serde_json::Value>| {
                let s = s.clone();
                async move {
                    *s.lock().unwrap() = b["messages"][0]["content"].as_str().unwrap().to_string();
                    Json(serde_json::json!({"choices":[{"message":{"content":"[\"Hola\"]"}}]}))
                }
            }),
        );
        let base = serve(app).await;
        let out = translate_openai_with_base(&base, "k", "m", &lines(), "en", "es")
            .await
            .unwrap();
        assert_eq!(out, vec!["Hola"]);
        let p = seen.lock().unwrap().clone();
        assert!(p.contains("from English to Spanish"), "{p}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn openai_reports_token_usage() {
        let app = Router::new().route(
            "/v1/chat/completions",
            post(|| async {
                Json(serde_json::json!({
                    "choices": [{"message": {"content": "[\"Hola\"]"}}],
                    "usage": {"prompt_tokens": 120, "completion_tokens": 30}
                }))
            }),
        );
        let base = serve(app).await;
        let report = translate_openai_reported_with_base(&base, "k", "m", &lines(), "en", "es")
            .await
            .unwrap();
        assert_eq!(report.lines, vec!["Hola"]);
        assert_eq!(
            report.usage,
            Some(EngineUsage {
                input: 120,
                output: 30
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn gemini_reports_token_usage() {
        let app = Router::new().fallback(|| async {
            Json(serde_json::json!({
                "candidates": [{"content": {"parts": [{"text": "[\"Hola\"]"}]}}],
                "usageMetadata": {"promptTokenCount": 90, "candidatesTokenCount": 12}
            }))
        });
        let base = serve(app).await;
        let report =
            translate_gemini_reported_with_base(&base, "k", "gemini-3.5-flash-lite", &lines(), "en", "es")
                .await
                .unwrap();
        assert_eq!(report.lines, vec!["Hola"]);
        assert_eq!(
            report.usage,
            Some(EngineUsage {
                input: 90,
                output: 12
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ollama_prompt_names_source_and_disables_reasoning() {
        let seen: Arc<Mutex<serde_json::Value>> = Arc::default();
        let s = seen.clone();
        let app = Router::new().route(
            "/v1/chat/completions",
            post(move |Json(b): Json<serde_json::Value>| {
                let s = s.clone();
                async move {
                    *s.lock().unwrap() = b;
                    Json(serde_json::json!({"choices":[{"message":{"content":"[\"Hola\"]"}}]}))
                }
            }),
        );
        let base = serve(app).await;
        let out = translate_ollama(&base, "m", &lines(), "en", "es")
            .await
            .unwrap();
        assert_eq!(out, vec!["Hola"]);
        let b = seen.lock().unwrap().clone();
        assert_eq!(b["reasoning_effort"], "none");
        assert!(b["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("from English to Spanish"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn libretranslate_falls_back_to_api_languages() {
        let app = Router::new().route(
            "/api/languages",
            get(|| async { Json(serde_json::json!([{"code":"en","name":"English"}])) }),
        );
        let base = serve(app).await;
        let langs = detect_libretranslate(&base).await.unwrap();
        assert_eq!(langs.len(), 1);
        assert_eq!(langs[0].code, "en");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn libretranslate_batches_with_numbered_markers() {
        let app = Router::new().route(
            "/translate",
            post(|Json(b): Json<serde_json::Value>| async move {
                let q = b["q"].as_str().unwrap();
                assert_eq!(q, "[0]Hello\n[1]World");
                Json(serde_json::json!({"translatedText": "[0]Hola\n[1]Mundo"}))
            }),
        );
        let base = serve(app).await;
        let two = vec![
            SubtitleLine {
                id: 0,
                start: 0,
                end: 1,
                text: "Hello".into(),
            },
            SubtitleLine {
                id: 1,
                start: 1,
                end: 2,
                text: "World".into(),
            },
        ];
        let out = translate_libretranslate(&base, &two, "en", "es")
            .await
            .unwrap();
        assert_eq!(out, vec!["Hola", "Mundo"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deepl_error_includes_http_status() {
        let app = Router::new().route("/v2/translate", post(|| async { StatusCode::FORBIDDEN }));
        let base = serve(app).await;
        let err = translate_deepl_with_base(&base, "key", &lines(), "en", "es")
            .await
            .unwrap_err();
        let m = err.to_string();
        assert!(m.contains("403") && m.contains("DeepL"), "{m}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn deepl_rejects_unsupported_language_without_network() {
        let err = translate_deepl_with_base("http://127.0.0.1:1", "key", &lines(), "en", "fa")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("deepl_unsupported_lang:fa"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn google_translates_and_key_test_works() {
        let app = Router::new()
            .route(
                "/language/translate/v2",
                post(|| async {
                    Json(serde_json::json!({"data":{"translations":[{"translatedText":"Hola"}]}}))
                }),
            )
            .route(
                "/language/translate/v2/languages",
                get(|| async { Json(serde_json::json!({})) }),
            );
        let base = serve(app).await;
        let out = translate_google_with_base(&base, "k", &lines(), "en", "es")
            .await
            .unwrap();
        assert_eq!(out, vec!["Hola"]);
        test_google_key_with_base(&base, "k").await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn key_tests_report_failure_status() {
        let app = Router::new()
            .route("/v2/usage", get(|| async { StatusCode::FORBIDDEN }))
            .route("/v1/models", get(|| async { StatusCode::UNAUTHORIZED }));
        let base = serve(app).await;
        assert!(test_deepl_key_with_base(&base, "k")
            .await
            .unwrap_err()
            .to_string()
            .contains("403"));
        assert!(test_openai_key_with_base(&base, "k")
            .await
            .unwrap_err()
            .to_string()
            .contains("401"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn refused_connection_maps_to_connect_failed() {
        // Port 1 on loopback: nothing listens, so the connect is refused.
        let err = detect_ollama("http://127.0.0.1:1").await.unwrap_err();
        assert!(matches!(err, TranslateError::ConnectFailed), "{err:?}");
    }
}

#[cfg(test)]
mod opencode_zen_tests {
    use super::{
        parse_zen_models, test_opencode_key_with_base, translate_opencode_with_base, TranslateError,
    };
    use crate::lines::SubtitleLine;
    use axum::{http::StatusCode, routing::post, Json, Router};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    /// A trimmed copy of the real payload: one free chat model, one paid chat
    /// model, an embedding model and a model that only speaks /responses.
    const MODELS: &str = r#"{
      "object": "list",
      "data": [
        {"id":"paid-chat","object":"model","name":"Zeta Paid","type":"chat",
         "recommended_api":"chat-completions",
         "cost":{"text":{"input":{"price":0.25},"output":{"price":1.0}}},
         "limit":{"context":200000}},
        {"id":"embed","object":"model","name":"Embedder","type":"embedding",
         "recommended_api":"embeddings","cost":{"text":{"input":{"price":0}}}},
        {"id":"free-chat","object":"model","name":"Alpha Free","type":"chat",
         "recommended_api":"chat-completions",
         "cost":{"text":{"input":{"price":0},"output":{"price":0}}},
         "limit":{"context":160000}},
        {"id":"responses-only","object":"model","name":"Beta Responses","type":"chat",
         "recommended_api":"responses","cost":{"text":{"input":{"price":0}}}},
        {"id":"no-price","object":"model","name":"Gamma No Price","type":"chat",
         "recommended_api":"chat-completions"}
      ]
    }"#;

    #[test]
    fn parses_only_chat_completions_models_and_flags_free_ones() {
        let models = parse_zen_models(MODELS).unwrap();
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        // Free first, then paid; the responses-only and embedding models are gone.
        assert_eq!(ids, vec!["free-chat", "no-price", "paid-chat"]);
        assert!(models[0].free);
        assert_eq!(models[0].context, Some(160_000));
        // Missing cost is not the same as zero: never promise "free" without it.
        assert!(!models[1].free);
        assert!(!models[2].free);
    }

    fn lines(n: usize) -> Vec<SubtitleLine> {
        (0..n)
            .map(|i| SubtitleLine {
                id: i,
                start: 0,
                end: 1000,
                text: format!("line {i}"),
            })
            .collect()
    }

    async fn serve(app: Router) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn translates_through_the_zen_chat_endpoint() {
        let seen: Arc<std::sync::Mutex<(String, String)>> = Arc::default();
        let s = seen.clone();
        let app = Router::new().route(
            "/chat/completions",
            post(
                move |headers: axum::http::HeaderMap, Json(b): Json<serde_json::Value>| {
                    let s = s.clone();
                    async move {
                        let auth = headers
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or_default()
                            .to_string();
                        *s.lock().unwrap() = (
                            auth,
                            b["messages"][0]["content"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string(),
                        );
                        Json(serde_json::json!({
                            "choices":[{"message":{"content":"[\"Hola\"]"}}]
                        }))
                    }
                },
            ),
        );
        let base = serve(app).await;
        let out =
            translate_opencode_with_base(&base, "zen-key", "free-chat", &lines(1), "en", "es")
                .await
                .unwrap();
        assert_eq!(out, vec!["Hola"]);
        let (auth, prompt) = seen.lock().unwrap().clone();
        assert_eq!(auth, "Bearer zen-key");
        assert!(prompt.contains("from English to Spanish"), "{prompt}");
        assert!(prompt.contains("exactly 1 translated strings"), "{prompt}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_bad_key_is_fatal_and_never_retried_batch_by_batch() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let app = Router::new().route(
            "/chat/completions",
            post(move || {
                let c = c.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    (
                        StatusCode::UNAUTHORIZED,
                        "{\"error\":\"Invalid credential\"}",
                    )
                }
            }),
        );
        let base = serve(app).await;
        let err = translate_opencode_with_base(&base, "bad", "free-chat", &lines(8), "en", "ar")
            .await
            .unwrap_err();
        assert!(matches!(err, TranslateError::Fatal(_)), "{err:?}");
        assert!(err.to_string().starts_with("opencode_auth:"), "{err}");
        // One request, not log2(8) retries: a 401 cannot be fixed by splitting.
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn key_test_reports_a_rejected_key() {
        let app = Router::new().route(
            "/chat/completions",
            post(|| async { StatusCode::UNAUTHORIZED }),
        );
        let base = serve(app).await;
        let err = test_opencode_key_with_base(&base, "bad", "free-chat")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("rejected the API key"), "{err}");
    }
}

#[cfg(all(test, unix))]
// The stubs are POSIX shell scripts; Windows cannot exec them. The Windows CLI
// path is exercised by the installed-build E2E, not by these shell fixtures.
mod opencode_cli_tests {
    use super::{translate_opencode_cli, TranslateError};
    use crate::lines::SubtitleLine;
    use std::io::Write;

    fn lines(n: usize) -> Vec<SubtitleLine> {
        (0..n)
            .map(|i| SubtitleLine {
                id: i,
                start: 0,
                end: 1000,
                text: format!("line {i}"),
            })
            .collect()
    }

    fn stub(name: &str, body: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "subforge-opencode-{name}-{}-{}.sh",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::File::create(&path).unwrap();
        writeln!(file, "#!/bin/sh\n{body}").unwrap();
        file.sync_all().unwrap();
        // Close the write handle before exec: Linux returns ETXTBSY when a
        // script is executed while this process still holds it open for write.
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[tokio::test]
    async fn reads_text_events_from_the_cli() {
        let script = stub(
            "ok",
            "echo '{\"type\":\"step_start\",\"part\":{}}'\n\
             echo '{\"type\":\"text\",\"part\":{\"text\":\"[\\\"Hola\\\", \\\"Adios\\\"]\"}}'",
        );
        let out =
            translate_opencode_cli(&script, "deepseek-v4.1-flash-free", &lines(2), "en", "es")
                .await
                .unwrap();
        assert_eq!(out, vec!["Hola", "Adios"]);
        let _ = std::fs::remove_file(script);
    }

    #[tokio::test]
    async fn a_signed_out_cli_is_reported_as_an_auth_error() {
        let script = stub(
            "auth",
            "echo 'not logged in, run opencode auth login' >&2\nexit 1",
        );
        let err =
            translate_opencode_cli(&script, "deepseek-v4.1-flash-free", &lines(1), "en", "ar")
                .await
                .unwrap_err();
        assert!(matches!(err, TranslateError::Fatal(_)), "{err:?}");
        assert!(err.to_string().starts_with("opencode_auth:"), "{err}");
        let _ = std::fs::remove_file(script);
    }

    #[tokio::test]
    #[ignore = "needs a signed-in OpenCode CLI and network access"]
    async fn live_cli_translation_works() {
        let Some(_) = super::find_opencode_cli() else {
            eprintln!("no opencode CLI installed; skipping");
            return;
        };
        let out = super::translate_opencode("", "deepseek-v4.1-flash-free", &lines(2), "en", "ar")
            .await
            .unwrap();
        assert_eq!(out.len(), 2);
        assert!(out.iter().any(|line| !line.trim().is_empty()));
    }

    #[tokio::test]
    async fn sends_the_prompt_through_stdin_not_the_command_line() {
        let marker = std::env::temp_dir().join(format!(
            "subforge-oc-stdin-{}.txt",
            std::process::id()
        ));
        let body = format!(
            "cat > '{}'\n\
             case \"$*\" in *Translate*) echo 'prompt leaked into argv' >&2; exit 2;; esac\n\
             echo '{{\"type\":\"text\",\"part\":{{\"text\":\"[\\\"ok\\\"]\"}}}}'",
            marker.display()
        );
        let script = stub("stdin", &body);
        let out =
            translate_opencode_cli(&script, "free-model", &lines(1), "en", "ar")
                .await
                .unwrap();
        assert_eq!(out, vec!["ok"]);
        let sent = std::fs::read_to_string(&marker).unwrap();
        assert!(sent.contains("Translate"), "prompt not on stdin: {sent:?}");
        assert!(sent.contains("line 0"), "cue text missing from stdin");
        let _ = std::fs::remove_file(script);
        let _ = std::fs::remove_file(marker);
    }

    #[tokio::test]
    async fn reports_an_error_event_printed_on_stdout() {
        let script = stub(
            "stdout-error",
            "echo '{\"type\":\"error\",\"error\":{\"data\":{\"message\":\"model quota exceeded\"}}}'\n\
             exit 1",
        );
        let err = translate_opencode_cli(&script, "free-model", &lines(1), "en", "ar")
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("opencode_cli_failed:"),
            "{err}"
        );
        assert!(err.to_string().contains("model quota exceeded"), "{err}");
        let _ = std::fs::remove_file(script);
    }

    #[tokio::test]
    async fn a_silent_exit_has_an_actionable_hint() {
        let script = stub("silent", "exit 1");
        let err = translate_opencode_cli(&script, "free-model", &lines(1), "en", "ar")
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("opencode auth login"),
            "silent failure should tell the user what to check: {err}"
        );
        let _ = std::fs::remove_file(script);
    }

    #[tokio::test]
    async fn an_empty_answer_is_an_api_error_with_the_model_named() {
        let script = stub("empty", "exit 0");
        let err = translate_opencode_cli(&script, "free-model", &lines(1), "en", "ar")
            .await
            .unwrap_err();
        assert!(matches!(err, TranslateError::Api(_)), "{err:?}");
        assert!(err.to_string().contains("opencode/free-model"), "{err}");
        let _ = std::fs::remove_file(script);
    }
}

#[cfg(test)]
mod gemini_tests {
    use super::{
        detect_gemini_models_with_base, parse_gemini_models, translate_gemini_with_base,
        TranslateError,
    };
    use crate::lines::SubtitleLine;
    use axum::{http::StatusCode, routing::{get, post}, Json, Router};

    const MODELS: &str = r#"{
      "models": [
        {"name":"models/gemini-4-carbon","displayName":"Gemini 4 Carbon",
         "supportedGenerationMethods":["generateContent"],"inputTokenLimit":1000000},
        {"name":"models/gemini-3.5-flash-lite","displayName":"Gemini 3.5 Flash-Lite",
         "supportedGenerationMethods":["generateContent"],"inputTokenLimit":1000000},
        {"name":"models/gemini-embedding-2","displayName":"Gemini Embedding",
         "supportedGenerationMethods":["embedContent"],"inputTokenLimit":2048},
        {"name":"models/gemini-3.1-flash-tts","displayName":"TTS",
         "supportedGenerationMethods":["generateContent"],"inputTokenLimit":8192}
      ]
    }"#;

    fn lines(n: usize) -> Vec<SubtitleLine> {
        (0..n)
            .map(|i| SubtitleLine {
                id: i,
                start: 0,
                end: 1000,
                text: format!("line {i}"),
            })
            .collect()
    }

    async fn serve(app: Router) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        format!("http://{addr}")
    }

    #[test]
    fn keeps_text_models_and_marks_free_ones_first() {
        let models = parse_gemini_models(MODELS).unwrap();
        let ids: Vec<&str> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["gemini-3.5-flash-lite", "gemini-4-carbon"]);
        assert!(models[0].free);
        assert!(!models[1].free);
        assert_eq!(models[0].context, Some(1_000_000));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn translations_skip_thought_parts_and_use_the_json_answer() {
        let app = Router::new().route(
            "/models/gemini-3.5-flash-lite:generateContent",
            post(|| async {
                Json(serde_json::json!({
                    "candidates":[{"content":{"parts":[
                        {"text":"thinking...","thought":true},
                        {"text":"[\"Hola\"]"}
                    ]}}]
                }))
            }),
        );
        let base = serve(app).await;
        let out = translate_gemini_with_base(
            &base,
            "key",
            "gemini-3.5-flash-lite",
            &lines(1),
            "en",
            "es",
        )
        .await
        .unwrap();
        assert_eq!(out, vec!["Hola"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_quota_error_is_fatal_and_names_the_free_tier() {
        let app = Router::new().route(
            "/models/gemini-3.5-flash-lite:generateContent",
            post(|| async { (StatusCode::TOO_MANY_REQUESTS, "quota") }),
        );
        let base = serve(app).await;
        let err = translate_gemini_with_base(
            &base,
            "key",
            "gemini-3.5-flash-lite",
            &lines(1),
            "en",
            "ar",
        )
        .await
        .unwrap_err();
        assert!(matches!(err, TranslateError::Fatal(_)), "{err:?}");
        assert!(err.to_string().starts_with("gemini_rate_limited:"), "{err}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_model_list_validates_the_key() {
        let app = Router::new().route(
            "/models",
            get(|| async { Json(serde_json::json!({"models":[]})) }),
        );
        let base = serve(app).await;
        let models = detect_gemini_models_with_base(&base, "key").await.unwrap();
        assert!(models.is_empty());
    }
}
