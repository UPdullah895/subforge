pub mod opensubtitles;
pub mod subsource;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("rate limited")]
    RateLimited,
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("not found")]
    NotFound,
    #[error("provider error {0}: {1}")]
    Server(u16, String),
    #[error("file too small to hash")]
    FileTooSmall,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(String),
}

/// Read the body, pull a human message out of it, and map the status.
pub async fn error_from_response(resp: reqwest::Response) -> SourceError {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let message = extract_error_message(&body);
    match status.as_u16() {
        400 => SourceError::BadRequest(message),
        401 => SourceError::Unauthorized(message),
        403 => SourceError::Forbidden(message),
        404 => SourceError::NotFound,
        429 => {
            if !message.is_empty() {
                eprintln!("Subtitle provider rate limited: {message}");
            }
            SourceError::RateLimited
        }
        500..=599 => SourceError::Server(status.as_u16(), message),
        code => SourceError::Server(code, message),
    }
}

fn single_line_trimmed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_error_message(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(obj) = value.as_object() {
            if let Some(message) = obj.get("message").and_then(|v| v.as_str()) {
                let message = single_line_trimmed(message);
                if !message.is_empty() {
                    return message;
                }
            }
            if let Some(message) = obj
                .get("errors")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
            {
                let message = single_line_trimmed(message);
                if !message.is_empty() {
                    return message;
                }
            }
            for key in ["error", "detail"] {
                if let Some(message) = obj.get(key).and_then(|v| v.as_str()) {
                    let message = single_line_trimmed(message);
                    if !message.is_empty() {
                        return message;
                    }
                }
            }
        }
    }
    single_line_trimmed(body).chars().take(300).collect()
}

/// Already-resolved search metadata for one video — from the rename step's
/// TMDB/TVmaze match when available, or a best-effort filename-parser guess
/// otherwise. `language` is the ISO 639-1 target language code.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub title: String,
    pub year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSubtitlesCredentials {
    pub api_key: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SubtitleSearchResult {
    Found {
        /// The subtitle file's raw **bytes**. The caller decides how to decode and where it goes
        /// — this crate never writes to disk, so the pipeline can put it in its work directory
        /// and the desktop can put it beside the video.
        #[serde(skip)]
        bytes: Vec<u8>,
        file_name: Option<String>,
        source: String,
        matched_via: String,
    },
    NotFound {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

/// Public entry point — uses the real OpenSubtitles/Subsource hosts.
pub async fn find_subtitle(
    request: &SearchRequest,
    video_path: &std::path::Path,
    opensubtitles_creds: Option<&OpenSubtitlesCredentials>,
    subsource_api_key: &str,
    user_agent: &str,
) -> SubtitleSearchResult {
    find_subtitle_with_base_urls(
        request,
        video_path,
        opensubtitles_creds,
        subsource_api_key,
        user_agent,
        opensubtitles::DEFAULT_BASE_URL,
        subsource::DEFAULT_BASE_URL,
    )
    .await
}

/// Same as `find_subtitle` but with injectable base URLs, so tests can point
/// at a mock server instead of the real APIs.
#[allow(clippy::too_many_arguments)]
async fn find_subtitle_with_base_urls(
    request: &SearchRequest,
    video_path: &std::path::Path,
    opensubtitles_creds: Option<&OpenSubtitlesCredentials>,
    subsource_api_key: &str,
    user_agent: &str,
    opensubtitles_base_url: &str,
    subsource_base_url: &str,
) -> SubtitleSearchResult {
    let client = reqwest::Client::new();

    let mut reasons: Vec<String> = Vec::new();

    if let Some(creds) = opensubtitles_creds {
        match try_opensubtitles(
            &client,
            request,
            video_path,
            creds,
            user_agent,
            opensubtitles_base_url,
        )
        .await
        {
            Ok(Some(found)) => return found,
            Ok(None) | Err(SourceError::NotFound) => {}
            Err(e) => reasons.push(format!("opensubtitles: {e}")),
        }
    }

    match try_subsource(&client, request, subsource_api_key, user_agent, subsource_base_url).await {
        Ok(Some(found)) => return found,
        Ok(None) | Err(SourceError::NotFound) => {}
        Err(e) => reasons.push(format!("subsource: {e}")),
    }

    SubtitleSearchResult::NotFound {
        reason: if reasons.is_empty() {
            None
        } else {
            Some(reasons.join("; "))
        },
    }
}

async fn try_opensubtitles(
    client: &reqwest::Client,
    request: &SearchRequest,
    video_path: &std::path::Path,
    creds: &OpenSubtitlesCredentials,
    user_agent: &str,
    base_url: &str,
) -> Result<Option<SubtitleSearchResult>, SourceError> {
    let login = opensubtitles::login(client, base_url, creds, user_agent).await?;
    let api_root = login
        .base_url
        .as_deref()
        .and_then(opensubtitles::api_root_from_login)
        .unwrap_or_else(|| base_url.trim_end_matches('/').to_string());

    let mut hash_error: Option<SourceError> = None;
    let hash_match = match opensubtitles::compute_hash(video_path) {
        Ok((hash, _)) => match opensubtitles::search_by_hash(
            client,
            &api_root,
            &creds.api_key,
            user_agent,
            &hash,
            &request.language,
        )
        .await
        {
            Ok(matches) => matches.into_iter().next().map(|m| (m, "hash")),
            Err(e) => {
                hash_error = Some(e);
                None
            }
        },
        Err(_) => None,
    };

    let (matched, matched_via) = match hash_match {
        Some((m, via)) => (m, via),
        None => {
            let title_matches = match opensubtitles::search_by_title(
                client,
                &api_root,
                &creds.api_key,
                user_agent,
                &request.title,
                request.season,
                request.episode,
                request.year,
                &request.language,
            )
            .await
            {
                Ok(matches) => matches,
                Err(e) => return Err(hash_error.unwrap_or(e)),
            };
            match title_matches.into_iter().next() {
                Some(m) => (m, "title"),
                None => {
                    return match hash_error {
                        Some(e) => Err(e),
                        None => Ok(None),
                    }
                }
            }
        }
    };

    let file_name = matched.file_name.clone();
    let bytes = opensubtitles::download(
        client,
        &api_root,
        &creds.api_key,
        &login.token,
        user_agent,
        matched.file_id,
    )
    .await?;

    Ok(Some(SubtitleSearchResult::Found {
        bytes,
        file_name,
        source: "opensubtitles".to_string(),
        matched_via: matched_via.to_string(),
    }))
}

async fn try_subsource(
    client: &reqwest::Client,
    request: &SearchRequest,
    api_key: &str,
    user_agent: &str,
    base_url: &str,
) -> Result<Option<SubtitleSearchResult>, SourceError> {
    let movies = subsource::search_movies(
        client,
        base_url,
        api_key,
        user_agent,
        &request.title,
        request.year,
        request.season,
    )
    .await?;
    let movie = match movies.into_iter().next() {
        Some(movie) => movie,
        None => return Ok(None),
    };

    let subtitles = subsource::search_subtitles(
        client,
        base_url,
        api_key,
        user_agent,
        movie.movie_id,
        &request.language,
    )
    .await?;
    let subtitle = match subtitles.into_iter().next() {
        Some(subtitle) => subtitle,
        None => return Ok(None),
    };

    let bytes = subsource::download(client, base_url, api_key, user_agent, subtitle.subtitle_id)
        .await?;

    Ok(Some(SubtitleSearchResult::Found {
        bytes,
        file_name: None,
        source: "subsource".to_string(),
        matched_via: "title".to_string(),
    }))
}

#[cfg(test)]
mod orchestration_tests {
    use super::*;
    use std::io::Write;

    fn test_request() -> SearchRequest {
        SearchRequest {
            title: "Example Show".into(),
            year: Some(2020),
            season: Some(1),
            episode: Some(2),
            language: "ar".into(),
        }
    }

    fn make_video_file(size: usize) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&vec![0u8; size]).unwrap();
        f
    }

    #[tokio::test]
    async fn no_opensubtitles_creds_uses_subsource_only() {
        let mut server = mockito::Server::new_async().await;
        let _movies = server
            .mock("GET", "/movies/search")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"success":true,"data":[{"movieId":1}]}"#)
            .create_async()
            .await;
        let _subs = server
            .mock("GET", "/subtitles")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"success":true,"data":[{"subtitleId":42}]}"#)
            .create_async()
            .await;
        let mut zip_bytes = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            writer.start_file::<_, ()>("a.srt", zip::write::FileOptions::default()).unwrap();
            writer.write_all(b"hi").unwrap();
            writer.finish().unwrap();
        }
        let _download = server
            .mock("GET", "/subtitles/42/download")
            .with_status(200)
            .with_body(zip_bytes)
            .create_async()
            .await;

        let video = make_video_file(200_000);
        let result = find_subtitle_with_base_urls(
            &test_request(),
            video.path(),
            None,
            "subsource-key",
            "SubForge v0.1",
            "http://unused.invalid",
            &server.url(),
        )
        .await;

        match result {
            SubtitleSearchResult::Found { bytes, source, matched_via, .. } => {
                assert_eq!(source, "subsource");
                assert_eq!(matched_via, "title");
                assert_eq!(bytes, b"hi");
            }
            SubtitleSearchResult::NotFound { .. } => panic!("expected a match"),
        }
    }

    #[tokio::test]
    async fn both_sources_miss_falls_through_to_not_found() {
        let mut server = mockito::Server::new_async().await;
        let _movies = server
            .mock("GET", "/movies/search")
            .match_query(mockito::Matcher::Any)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"success":true,"data":[]}"#)
            .create_async()
            .await;

        let video = make_video_file(200_000);
        let result = find_subtitle_with_base_urls(
            &test_request(),
            video.path(),
            None,
            "subsource-key",
            "SubForge v0.1",
            "http://unused.invalid",
            &server.url(),
        )
        .await;

        assert!(matches!(result, SubtitleSearchResult::NotFound { reason: None }));
    }

    #[tokio::test]
    async fn subsource_network_error_falls_through_to_not_found() {
        // Deliberately point at a port nothing listens on.
        let video = make_video_file(200_000);
        let result = find_subtitle_with_base_urls(
            &test_request(),
            video.path(),
            None,
            "subsource-key",
            "SubForge v0.1",
            "http://unused.invalid",
            "http://127.0.0.1:1",
        )
        .await;

        match result {
            SubtitleSearchResult::NotFound { reason } => {
                let reason = reason.expect("a failed provider should be reported");
                assert!(reason.contains("subsource:"), "{reason}");
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn both_provider_errors_are_reported() {
        let mut server = mockito::Server::new_async().await;
        let _login = server
            .mock("POST", "/login")
            .with_status(400)
            .with_header("content-type", "application/json")
            .with_body(r#"{"message":"Invalid API key"}"#)
            .create_async()
            .await;
        let _movies = server
            .mock("GET", "/movies/search")
            .match_query(mockito::Matcher::Any)
            .with_status(500)
            .with_body("upstream down")
            .create_async()
            .await;

        let video = make_video_file(200_000);
        let creds = OpenSubtitlesCredentials {
            api_key: "bad-key".into(),
            username: "user".into(),
            password: "pass".into(),
        };
        let result = find_subtitle_with_base_urls(
            &test_request(),
            video.path(),
            Some(&creds),
            "subsource-key",
            "SubForge v0.1",
            &server.url(),
            &server.url(),
        )
        .await;

        match result {
            SubtitleSearchResult::NotFound { reason } => {
                let reason = reason.expect("both failures should be reported");
                assert!(reason.contains("opensubtitles: bad request: Invalid API key"), "{reason}");
                assert!(reason.contains("subsource: provider error 500: upstream down"), "{reason}");
            }
            other => panic!("expected NotFound, got {other:?}"),
        }
    }
}
