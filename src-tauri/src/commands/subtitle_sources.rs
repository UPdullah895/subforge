use crate::config::AppConfig;
use crate::credentials::CredentialStore;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use subforge_subtitle_sources::{
    find_subtitle, OpenSubtitlesCredentials, SearchRequest, SubtitleSearchResult,
};
use tauri::State;

// Fallback only: a key compiled in at build time (release builds). Users can
// set their own key in Settings → Subtitle Sources, which takes precedence.
// Without either, Subsource search is skipped rather than failing the build.
const SUBSOURCE_API_KEY: &str = match option_env!("SUBFORGE_SUBSOURCE_API_KEY") {
    Some(key) => key,
    None => "",
};
const USER_AGENT: &str = concat!("SubForge v", env!("CARGO_PKG_VERSION"));

/// The user's Subsource key when set, otherwise the build-time fallback.
pub(crate) fn resolve_subsource_key() -> String {
    AppConfig::load()
        .subsource_api_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| (!SUBSOURCE_API_KEY.is_empty()).then(|| SUBSOURCE_API_KEY.to_string()))
        .unwrap_or_default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineSubtitleSearchRequest {
    pub video_path: String,
    pub title: String,
    pub year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum OnlineSubtitleSearchResponse {
    Found {
        subtitle_path: String,
        source: String,
        matched_via: String,
        /// Instant timing verdict, so a mismatched release is obvious before
        /// it is used. Omitted when the check could not run.
        #[serde(skip_serializing_if = "Option::is_none")]
        sync_verdict: Option<String>,
        #[serde(default)]
        sync_issues: Vec<subforge_core::subtitle::sync::SyncIssue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        encoding: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        release_mismatch: Option<String>,
        #[serde(default)]
        warnings: Vec<String>,
    },
    NotFound {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

#[tauri::command(rename_all = "snake_case")]
pub async fn search_online_subtitle(
    credential_store: State<'_, Arc<dyn CredentialStore>>,
    request: OnlineSubtitleSearchRequest,
) -> Result<OnlineSubtitleSearchResponse, String> {
    // Credential-store read errors are treated as "not configured" to degrade gracefully (never fail loudly).
    let opensubtitles_creds: Option<OpenSubtitlesCredentials> =
        credential_store.get().unwrap_or(None);

    let search_request = SearchRequest {
        title: request.title,
        year: request.year,
        season: request.season,
        episode: request.episode,
        language: request.language.clone(),
    };

    let video_path = PathBuf::from(&request.video_path);
    let subsource_key = resolve_subsource_key();
    let result = find_subtitle(
        &search_request,
        &video_path,
        opensubtitles_creds.as_ref(),
        &subsource_key,
        USER_AGENT,
    )
    .await;

    match result {
        SubtitleSearchResult::Found {
            bytes,
            file_name,
            source,
            matched_via,
        } => {
            let written = write_subtitle_next_to_video(&video_path, &request.language, &bytes)
                .map_err(|e| e.to_string())?;
            let check = sync_check_for(&video_path, Path::new(&written.subtitle_path));
            let sync_verdict = check
                .as_ref()
                .map(|check| format!("{:?}", check.verdict).to_lowercase());
            let sync_issues = check.map(|check| check.issues).unwrap_or_default();
            let release_mismatch = file_name.as_deref().and_then(|subtitle_name| {
                let video_name = video_path.file_name()?.to_str()?;
                subforge_core::subtitle::release::release_mismatch(video_name, subtitle_name)
            });
            Ok(OnlineSubtitleSearchResponse::Found {
                subtitle_path: written.subtitle_path,
                source,
                matched_via,
                sync_verdict,
                sync_issues,
                encoding: written.encoding,
                release_mismatch,
                warnings: written.warnings,
            })
        }
        SubtitleSearchResult::NotFound { reason } => {
            Ok(OnlineSubtitleSearchResponse::NotFound { reason })
        }
    }
}

const PARSE_WARNING: &str = "could not parse the subtitle; saved unchanged";

struct WrittenSubtitle {
    subtitle_path: String,
    encoding: Option<String>,
    warnings: Vec<String>,
}

/// Writes downloaded subtitle bytes next to the video using the same
/// `{video_stem}.{lang}.{ext}` convention `extract_all_subtitles` already
/// writes and `detect_external_subs` (`commands/batch.rs`) already reads
/// back, so a subtitle found online is indistinguishable from one extracted
/// locally on a later scan.
fn write_subtitle_next_to_video(
    video_path: &Path,
    lang: &str,
    bytes: &[u8],
) -> std::io::Result<WrittenSubtitle> {
    let stem = video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let dir = video_path.parent().unwrap_or_else(|| Path::new("."));
    let default = dir.join(format!("{stem}.{lang}.srt"));
    // Never replace a subtitle the user already has: keep both, and say which
    // file was written in the response.
    let out_path = if default.exists() {
        dir.join(format!("{stem}.{lang}.found.srt"))
    } else {
        default
    };

    let (_, detected) = subforge_core::subtitle::encoding::decode(bytes);
    let mut warnings = Vec::new();
    let output = match subforge_core::subtitle::SubtitleDoc::parse(
        bytes,
        Some(subforge_core::subtitle::Format::Srt),
    ) {
        Ok(doc) => normalize_lf(&doc.to_bytes()),
        Err(_) => {
            warnings.push(PARSE_WARNING.to_string());
            bytes.to_vec()
        }
    };
    std::fs::write(&out_path, output)?;
    Ok(WrittenSubtitle {
        subtitle_path: out_path.to_string_lossy().to_string(),
        encoding: Some(detected.name.to_string()),
        warnings,
    })
}

fn normalize_lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\r' && bytes.get(index + 1) == Some(&b'\n') {
            out.push(b'\n');
            index += 2;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    out
}

/// Run the instant timing check on a downloaded subtitle. Any failure is
/// reported as "unknown" rather than failing the whole search.
fn sync_check_for(
    video: &Path,
    subtitle: &Path,
) -> Option<subforge_core::subtitle::sync::SyncCheck> {
    let paths = crate::tools::tool_paths();
    subforge_core::subtitle::sync::quick_check(&paths, video, subtitle).ok()
}

/// Validates a form submission and keeps the stored password when the box was
/// left blank. Separate from the command so it can be tested without Tauri.
fn prepare_credentials(
    incoming: OpenSubtitlesCredentials,
    existing: Option<OpenSubtitlesCredentials>,
) -> Result<OpenSubtitlesCredentials, String> {
    // Clicking Save with an untouched (empty) form must never wipe a working
    // configuration.
    let api_key = incoming.api_key.trim().to_string();
    let username = incoming.username.trim().to_string();
    if api_key.is_empty() || username.is_empty() {
        return Err("Enter both the OpenSubtitles API key and username.".to_string());
    }

    // The password is write-only in the UI. A blank box means "keep the stored
    // one" so the form can be re-saved after editing the key or username.
    let password = if incoming.password.is_empty() {
        existing.map(|c| c.password).unwrap_or_default()
    } else {
        incoming.password
    };
    if password.is_empty() {
        return Err("Enter the OpenSubtitles password.".to_string());
    }

    Ok(OpenSubtitlesCredentials {
        api_key,
        username,
        password,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_opensubtitles_credentials(
    credential_store: State<'_, Arc<dyn CredentialStore>>,
    credentials: OpenSubtitlesCredentials,
) -> Result<(), String> {
    let existing = credential_store.get().unwrap_or(None);
    let prepared = prepare_credentials(credentials, existing)?;
    credential_store.set(&prepared)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn clear_opensubtitles_credentials(
    credential_store: State<'_, Arc<dyn CredentialStore>>,
) -> Result<(), String> {
    credential_store.clear()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenSubtitlesStatus {
    pub configured: bool,
    /// Filled in so the Settings form shows what is stored. The password is
    /// never returned; `password_set` only says whether one exists.
    pub username: Option<String>,
    pub api_key: Option<String>,
    pub password_set: bool,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_opensubtitles_status(
    credential_store: State<'_, Arc<dyn CredentialStore>>,
) -> Result<OpenSubtitlesStatus, String> {
    // Credential-store read errors are treated as "not configured" to degrade gracefully (never fail loudly).
    let creds = credential_store.get().unwrap_or(None);
    Ok(match creds {
        Some(c) => OpenSubtitlesStatus {
            configured: true,
            username: Some(c.username),
            api_key: Some(c.api_key),
            password_set: !c.password.is_empty(),
        },
        None => OpenSubtitlesStatus {
            configured: false,
            username: None,
            api_key: None,
            password_set: false,
        },
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsourceStatus {
    pub configured: bool,
    pub reachable: bool,
    /// Machine-readable reason: `ok`, `rate_limited`, `invalid_key`,
    /// `unreachable` or `not_configured`. The UI maps it to a localised label.
    pub reason: String,
}

impl SubsourceStatus {
    fn new(configured: bool, reachable: bool, reason: &str) -> Self {
        Self {
            configured,
            reachable,
            reason: reason.to_string(),
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_subsource_status() -> Result<SubsourceStatus, String> {
    let key = resolve_subsource_key();
    if key.is_empty() {
        // "Not configured" is a different thing from "the site is down", and
        // the Settings card must say which one it is.
        return Ok(SubsourceStatus::new(false, false, "not_configured"));
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return Ok(SubsourceStatus::new(true, false, "unreachable"));
    };
    let response = client
        .get(format!(
            "{}/movies/search",
            subforge_subtitle_sources::subsource::DEFAULT_BASE_URL
        ))
        .header("X-API-Key", &key)
        .header("User-Agent", USER_AGENT)
        .query(&[("searchType", "text"), ("q", "ping")])
        .send()
        .await;
    Ok(match response {
        Ok(resp) if resp.status().is_success() => SubsourceStatus::new(true, true, "ok"),
        Ok(resp) if resp.status().as_u16() == 429 => {
            SubsourceStatus::new(true, true, "rate_limited")
        }
        Ok(resp) if matches!(resp.status().as_u16(), 401 | 403) => {
            SubsourceStatus::new(true, false, "invalid_key")
        }
        _ => SubsourceStatus::new(true, false, "unreachable"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creds(api_key: &str, username: &str, password: &str) -> OpenSubtitlesCredentials {
        OpenSubtitlesCredentials {
            api_key: api_key.into(),
            username: username.into(),
            password: password.into(),
        }
    }

    #[test]
    fn empty_form_is_rejected_instead_of_clearing_credentials() {
        let err = prepare_credentials(creds("", "", ""), Some(creds("k", "u", "p"))).unwrap_err();
        assert!(err.contains("API key"), "{err}");
    }

    #[test]
    fn blank_password_keeps_the_stored_one() {
        let prepared =
            prepare_credentials(creds(" new-key ", " updullah ", ""), Some(creds("k", "u", "old")))
                .unwrap();
        assert_eq!(prepared.api_key, "new-key");
        assert_eq!(prepared.username, "updullah");
        assert_eq!(prepared.password, "old");
    }

    #[test]
    fn a_new_password_replaces_the_stored_one() {
        let prepared =
            prepare_credentials(creds("k", "u", "new"), Some(creds("k", "u", "old"))).unwrap();
        assert_eq!(prepared.password, "new");
    }

    #[test]
    fn first_time_save_requires_a_password() {
        let err = prepare_credentials(creds("k", "u", ""), None).unwrap_err();
        assert!(err.contains("password"), "{err}");
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "subforge-subtitle-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cp1256_download_is_written_as_utf8_with_lf_endings() {
        let dir = temp_dir("cp1256");
        let bytes = b"1\r\n00:00:01,000 --> 00:00:02,000\r\n\xe3\xd1\xcd\xc8\xc7\xf0 \xc8\xdf\xe3 \xdd\xed \xe5\xd0\xc7 \xc7\xe1\xdd\xed\xcf\xed\xe6 \xc7\xe1\xca\xda\xe1\xed\xe3\xed\r\n\r\n2\r\n00:00:03,000 --> 00:00:05,000\r\n\xe5\xd0\xe5 \xca\xd1\xcc\xe3\xc9 \xda\xd1\xc8\xed\xc9 \xc8\xca\xd1\xe3\xed\xd2 \xe6\xed\xe4\xcf\xe6\xd2\r\n";
        let written =
            write_subtitle_next_to_video(&dir.join("video.mkv"), "ar", bytes).unwrap();
        let saved = std::fs::read(&written.subtitle_path).unwrap();
        assert!(std::str::from_utf8(&saved).is_ok());
        assert!(!saved.contains(&b'\r'));
        let text = String::from_utf8(saved).unwrap();
        assert!(text.contains("مرحباً بكم في هذا الفيديو التعليمي"), "{text}");
        assert_eq!(written.encoding.as_deref(), Some("windows-1256"));
        assert!(written.warnings.is_empty(), "{:?}", written.warnings);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unparsable_download_is_saved_unchanged_with_a_warning() {
        let dir = temp_dir("broken");
        let bytes = b"1\r\nthis is not a subtitle timing line\r\n";
        let written =
            write_subtitle_next_to_video(&dir.join("video.mkv"), "ar", bytes).unwrap();
        let saved = std::fs::read(&written.subtitle_path).unwrap();
        assert_eq!(saved, bytes);
        assert_eq!(written.warnings, vec![PARSE_WARNING.to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn utf8_bom_is_kept_and_crlf_is_normalised() {
        let dir = temp_dir("bom");
        let bytes = b"\xef\xbb\xbf1\r\n00:00:01,000 --> 00:00:02,000\r\nHello\r\n";
        let written =
            write_subtitle_next_to_video(&dir.join("video.mkv"), "en", bytes).unwrap();
        let saved = std::fs::read(&written.subtitle_path).unwrap();
        assert!(saved.starts_with(b"\xef\xbb\xbf"));
        assert!(!saved.contains(&b'\r'));
        assert!(std::str::from_utf8(&saved[3..]).unwrap().contains("Hello"));
        assert!(written.warnings.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
