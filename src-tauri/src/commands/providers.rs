use crate::config::AppConfig;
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
        SourceError::NotFound => ("bad_request", String::new()),
        SourceError::FileTooSmall => ("bad_request", "file too small to hash".to_string()),
        SourceError::Io(e) => ("unreachable", e.to_string()),
        SourceError::Zip(message) => ("server_error", message.clone()),
    };
    format!("{code}: {detail}")
}

#[tauri::command]
pub async fn test_provider_config(
    credential_store: tauri::State<'_, std::sync::Arc<dyn crate::credentials::CredentialStore>>,
    provider: String,
    api_key: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<(), String> {
    let config = AppConfig::load();
    // Test the value currently in the form, not just whatever was last saved.
    let typed = api_key.clone().filter(|k| !k.trim().is_empty());
    let pick = |stored: Option<String>| typed.clone().or(stored).filter(|k| !k.trim().is_empty());
    match provider.as_str() {
        "tmdb" => {
            let key = pick(config.tmdb_api_key)
                .ok_or_else(|| "No TMDB API key configured".to_string())?;
            TmdbClient::new(key)
                .test_key()
                .await
                .map_err(|e| e.to_string())
        }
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
        "deepl" => {
            let key = pick(config.deepl_api_key)
                .ok_or_else(|| "No DeepL API key configured".to_string())?;
            translate_tools::test_deepl_key(&key)
                .await
                .map_err(|e| e.to_string())
        }
        "openai" => {
            let key = pick(config.openai_api_key)
                .ok_or_else(|| "No OpenAI API key configured".to_string())?;
            translate_tools::test_openai_key(&key)
                .await
                .map_err(|e| e.to_string())
        }
        "opencode" => {
            // A local CLI needs no key at all: it is the OpenCode client, and
            // it is the only route to the free models.
            if translate_tools::find_opencode_cli().is_some() {
                return Ok(());
            }
            let key = pick(config.opencode_api_key)
                .ok_or_else(|| "No OpenCode Zen API key configured".to_string())?;
            // `/models` is public, so fetching it proves nothing about the key.
            // Probe the first free chat model instead, which is what a
            // translation would use anyway.
            let models = translate_tools::detect_opencode_models(Some(&key))
                .await
                .map_err(|e| e.to_string())?;
            match models.iter().find(|model| model.free) {
                Some(model) => translate_tools::test_opencode_key(&key, &model.id)
                    .await
                    .map_err(|e| e.to_string()),
                None => Err("OpenCode Zen lists no free chat model right now".to_string()),
            }
        }
        "gemini" => {
            let key = pick(config.gemini_api_key)
                .ok_or_else(|| "No Gemini API key configured".to_string())?;
            translate_tools::test_gemini_key(&key)
                .await
                .map_err(|e| e.to_string())
        }
        "google" => {
            let key = pick(config.google_translate_api_key)
                .ok_or_else(|| "No Google Translate API key configured".to_string())?;
            translate_tools::test_google_key(&key)
                .await
                .map_err(|e| e.to_string())
        }
        "opensubtitles" => {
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
                _ => credential_store.get()?,
            }
            .ok_or_else(|| {
                "not_configured: No OpenSubtitles credentials configured".to_string()
            })?;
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
        "subsource" => {
            let key = api_key
                .filter(|k| !k.trim().is_empty())
                .unwrap_or_else(crate::commands::subtitle_sources::resolve_subsource_key);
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
        other => Err(format!("Unknown provider: {other}")),
    }
}
