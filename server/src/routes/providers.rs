use crate::config::AppConfig;
use axum::{http::StatusCode, Json};
use serde::Deserialize;
use subforge_core::translate as translate_tools;
use subforge_metadata::{tmdb::TmdbClient, tvmaze::TvmazeClient};
use subforge_subtitle_sources::SourceError;

fn source_error_to_test_error(err: &SourceError) -> String {
    let (code, detail) = match err {
        SourceError::BadRequest(message) => ("bad_request", message.clone()),
        // A 401 or 403 does not say whether the key or the credentials were at
        // fault, so the code stays neutral and the provider's own message is
        // what the user reads.
        SourceError::Unauthorized(message) => ("unauthorized", message.clone()),
        SourceError::Forbidden(message) => ("forbidden", message.clone()),
        SourceError::RateLimited => ("rate_limited", "rate limited".to_string()),
        SourceError::Http(e) => ("unreachable", e.to_string()),
        SourceError::Server(status, message) => (
            "server_error",
            if message.is_empty() {
                format!("HTTP {status}")
            } else {
                message.clone()
            },
        ),
        SourceError::NotFound => ("bad_request", "HTTP 404 Not Found".to_string()),
        SourceError::FileTooSmall => ("bad_request", "file too small to hash".to_string()),
        SourceError::Io(e) => ("unreachable", e.to_string()),
        SourceError::Zip(message) => ("server_error", message.clone()),
    };
    format!("{code}: {detail}")
}

#[derive(Deserialize)]
pub struct TestProviderRequest {
    provider: String,
    /// Value currently in the form; lets Test work before the settings are saved.
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

async fn test_opensubtitles(
    api_key: Option<String>,
    username: Option<String>,
    password: Option<String>,
    config: &AppConfig,
) -> Result<(), String> {
    let typed_key = api_key.filter(|v| !v.trim().is_empty());
    let typed_username = username.filter(|v| !v.trim().is_empty());
    let typed_password = password.filter(|v| !v.trim().is_empty());
    let creds = match (typed_key, typed_username, typed_password) {
        (Some(api_key), Some(username), Some(password)) => {
            Some(subforge_subtitle_sources::OpenSubtitlesCredentials {
                api_key: api_key.trim().to_string(),
                username: username.trim().to_string(),
                password,
            })
        }
        _ => match (
            config.opensubtitles_api_key.clone(),
            config.opensubtitles_username.clone(),
            config.opensubtitles_password.clone(),
        ) {
            (Some(api_key), Some(username), Some(password)) => {
                Some(subforge_subtitle_sources::OpenSubtitlesCredentials {
                    api_key,
                    username,
                    password,
                })
            }
            _ => None,
        },
    }
    .ok_or_else(|| "not_configured: No OpenSubtitles credentials configured".to_string())?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("unreachable: {e}"))?;
    subforge_subtitle_sources::opensubtitles::login(
        &client,
        subforge_subtitle_sources::opensubtitles::DEFAULT_BASE_URL,
        &creds,
        &format!("SubForge v{}", env!("CARGO_PKG_VERSION")),
    )
    .await
    .map(|_| ())
    .map_err(|e| source_error_to_test_error(&e))
}

async fn test_subsource(api_key: Option<String>, config: &AppConfig) -> Result<(), String> {
    let key = api_key
        .filter(|k| !k.trim().is_empty())
        .unwrap_or_else(|| crate::routes::subtitle_sources::resolve_subsource_key(config));
    if key.trim().is_empty() {
        return Err("not_configured: No Subsource API key configured".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("unreachable: {e}"))?;
    let response = client
        .get(format!(
            "{}/movies/search",
            subforge_subtitle_sources::subsource::DEFAULT_BASE_URL
        ))
        .header("X-API-Key", &key)
        .header("User-Agent", format!("SubForge v{}", env!("CARGO_PKG_VERSION")))
        .query(&[("searchType", "text"), ("q", "ping")])
        .send()
        .await;
    match response {
        Err(e) => Err(format!("unreachable: {e}")),
        Ok(resp) if resp.status().is_success() => Ok(()),
        Ok(resp) => {
            let status = resp.status();
            let err = subforge_subtitle_sources::error_from_response(resp).await;
            let (code, detail) = match &err {
                SourceError::Unauthorized(message) => ("unauthorized", message.clone()),
                SourceError::Forbidden(message) => ("forbidden", message.clone()),
                SourceError::RateLimited => ("rate_limited", "rate limited".to_string()),
                SourceError::NotFound => ("unreachable", format!("HTTP {status}")),
                SourceError::BadRequest(message) | SourceError::Server(_, message) => {
                    ("unreachable", message.clone())
                }
                other => ("unreachable", other.to_string()),
            };
            let detail = if detail.trim().is_empty() {
                status.to_string()
            } else {
                detail
            };
            Err(format!("{code}: {detail}"))
        }
    }
}

pub async fn test_provider_config(
    Json(req): Json<TestProviderRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let config = AppConfig::load();
    let typed = req.api_key.clone().filter(|k| !k.trim().is_empty());
    let pick = |stored: Option<String>| typed.clone().or(stored).filter(|k| !k.trim().is_empty());
    let result: Result<(), String> = match req.provider.as_str() {
        "tmdb" => match pick(config.tmdb_api_key) {
            Some(key) => TmdbClient::new(key)
                .test_key()
                .await
                .map_err(|e| e.to_string()),
            None => Err("No TMDB API key configured".to_string()),
        },
        "tvmaze" => TvmazeClient::new()
            .search_shows("test")
            .await
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "ollama" => {
            let host = config
                .ollama_base_url
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| "http://localhost:11434".to_string());
            translate_tools::detect_ollama(&host)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        "libretranslate" => {
            let host = config
                .libretranslate_base_url
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| "http://localhost:5000".to_string());
            translate_tools::detect_libretranslate(&host)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        "deepl" => match pick(config.deepl_api_key) {
            Some(key) => translate_tools::test_deepl_key(&key)
                .await
                .map_err(|e| e.to_string()),
            None => Err("No DeepL API key configured".to_string()),
        },
        "openai" => match pick(config.openai_api_key) {
            Some(key) => translate_tools::test_openai_key(&key)
                .await
                .map_err(|e| e.to_string()),
            None => Err("No OpenAI API key configured".to_string()),
        },
        "opencode" => {
            if translate_tools::find_opencode_cli().is_some() {
                return Ok(StatusCode::OK);
            }
            match pick(config.opencode_api_key) {
                Some(key) => match translate_tools::detect_opencode_models(Some(&key)).await {
                    Ok(models) => match models.iter().find(|model| model.free) {
                        Some(model) => translate_tools::test_opencode_key(&key, &model.id)
                            .await
                            .map_err(|e| e.to_string()),
                        None => Err("OpenCode Zen lists no free chat model right now".to_string()),
                    },
                    Err(e) => Err(e.to_string()),
                },
                None => Err("No OpenCode Zen API key configured".to_string()),
            }
        }
        "gemini" => match pick(config.gemini_api_key) {
            Some(key) => translate_tools::test_gemini_key(&key)
                .await
                .map_err(|e| e.to_string()),
            None => Err("No Gemini API key configured".to_string()),
        },
        "google" => match pick(config.google_translate_api_key) {
            Some(key) => translate_tools::test_google_key(&key)
                .await
                .map_err(|e| e.to_string()),
            None => Err("No Google Translate API key configured".to_string()),
        },
        "opensubtitles" => {
            test_opensubtitles(
                req.api_key.clone(),
                req.username.clone(),
                req.password.clone(),
                &config,
            )
            .await
        }
        "subsource" => test_subsource(req.api_key.clone(), &config).await,
        other => Err(format!("Unknown provider: {other}")),
    };

    result
        .map(|_| StatusCode::OK)
        .map_err(|e| (StatusCode::BAD_GATEWAY, e))
}
