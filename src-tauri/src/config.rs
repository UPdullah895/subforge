use crate::secrets::{self, SecretId};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use subforge_deps::{find_executable, SearchEnv};

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_language() -> String {
    "en".to_string()
}

fn default_target_langs() -> Vec<String> {
    vec!["ar".to_string()]
}

fn default_search_online_before_translate() -> bool {
    true
}

fn default_mcp_transport() -> String {
    "http".to_string()
}

fn default_mcp_port() -> u16 {
    8091
}

fn default_editor_seek_lead_ms() -> u32 {
    500
}

/// Version written into freshly created configs; older files deserialise as 0.
pub const CURRENT_CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Optional JSON palette file applied over the active theme.
    #[serde(default)]
    pub theme_palette_path: Option<String>,
    #[serde(default = "default_true")]
    pub system_notifications: bool,
    // Falls back to "en" for config files saved before this field existed.
    #[serde(default = "default_language")]
    pub language: String,
    pub mkvmerge_path: Option<String>,
    pub mkvextract_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    #[serde(default)]
    pub mkvpropedit_path: Option<String>,
    /// Bumped by one-time config migrations (see src-tauri `config::migrate`).
    #[serde(default)]
    pub config_version: u32,
    pub default_engine: Option<String>,
    pub default_source_lang: Option<String>,
    pub default_target_lang: Option<String>,
    // Remembers the last set of target languages used in the Auto-Translate
    // wizard's multi-language batch mode, separately from the single
    // `default_target_lang` used by the plain Translate page.
    #[serde(default = "default_target_langs")]
    pub default_target_langs: Vec<String>,
    pub default_output_dir: Option<String>,
    pub tmdb_api_key: Option<String>,
    pub deepl_api_key: Option<String>,
    #[serde(default)]
    pub deepl_pro: bool,
    pub openai_api_key: Option<String>,
    pub openai_model: Option<String>,
    /// OpenCode Zen: subscription/API-key access to OpenCode's model catalog,
    /// including its free models. The model id is remembered between runs.
    #[serde(default)]
    pub opencode_api_key: Option<String>,
    #[serde(default)]
    pub opencode_model: Option<String>,
    /// Google Gemini via the Generative Language API (free tier available).
    #[serde(default)]
    pub gemini_api_key: Option<String>,
    #[serde(default)]
    pub gemini_model: Option<String>,
    pub google_translate_api_key: Option<String>,
    /// Optional user-supplied Subsource key. Falls back to the key compiled in
    /// at build time (if any).
    #[serde(default)]
    pub subsource_api_key: Option<String>,
    pub ollama_base_url: Option<String>,
    #[serde(default)]
    pub ollama_model: Option<String>,
    pub libretranslate_base_url: Option<String>,
    #[serde(default = "default_search_online_before_translate")]
    pub search_online_before_translate: bool,
    // Wrap right-to-left (Arabic/Hebrew/Persian) subtitle lines in an RTL
    // embedding so players put punctuation on the correct side.
    #[serde(default = "default_true")]
    pub fix_rtl_punctuation: bool,
    /// Whether the MCP server may start with the app. Off by default.
    #[serde(default)]
    pub mcp_enabled: bool,
    /// "http" (started by the app) or "stdio" (launched by the MCP client).
    #[serde(default = "default_mcp_transport")]
    pub mcp_transport: String,
    #[serde(default = "default_mcp_port")]
    pub mcp_port: u16,
    #[serde(default)]
    pub mcp_binary_path: Option<String>,
    #[serde(default = "default_editor_seek_lead_ms")]
    pub editor_seek_lead_ms: u32,
    /// Extra case-insensitive regexes the subtitle cleaner treats as credits/ads.
    #[serde(default)]
    pub clean_patterns: Vec<String>,
    /// Cleaner rule names to skip: link, email, handle, credit, custom.
    #[serde(default)]
    pub clean_disabled_rules: Vec<String>,
    /// Keyboard shortcut overrides: action id -> key binding.
    #[serde(default)]
    pub shortcuts: std::collections::BTreeMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            theme_palette_path: None,
            system_notifications: true,
            language: default_language(),
            mkvmerge_path: None,
            mkvextract_path: None,
            ffmpeg_path: None,
            ffprobe_path: None,
            mkvpropedit_path: None,
            config_version: CURRENT_CONFIG_VERSION,
            default_engine: Some("ollama".to_string()),
            default_source_lang: Some("en".to_string()),
            default_target_lang: Some("ar".to_string()),
            default_target_langs: default_target_langs(),
            default_output_dir: None,
            tmdb_api_key: None,
            deepl_api_key: None,
            deepl_pro: false,
            openai_api_key: None,
            openai_model: None,
            opencode_api_key: None,
            opencode_model: None,
            gemini_api_key: None,
            gemini_model: None,
            google_translate_api_key: None,
            subsource_api_key: None,
            ollama_base_url: None,
            ollama_model: None,
            libretranslate_base_url: None,
            search_online_before_translate: default_search_online_before_translate(),
            fix_rtl_punctuation: true,
            mcp_enabled: false,
            mcp_transport: default_mcp_transport(),
            mcp_port: default_mcp_port(),
            mcp_binary_path: None,
            editor_seek_lead_ms: default_editor_seek_lead_ms(),
            clean_patterns: Vec::new(),
            clean_disabled_rules: Vec::new(),
            shortcuts: std::collections::BTreeMap::new(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> anyhow::Result<PathBuf> {
        let dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not find config directory"))?
            .join("subforge");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn config_path() -> anyhow::Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.json"))
    }

    /// The config exactly as stored on disk, without touching the keyring.
    fn read_raw() -> Option<Self> {
        match Self::config_path() {
            Ok(path) => {
                let contents = std::fs::read_to_string(&path).ok()?;
                serde_json::from_str(&contents).ok()
            }
            Err(e) => {
                eprintln!("Failed to get config path: {}", e);
                None
            }
        }
    }

    /// The saved config, or `None` when it is missing or unreadable. API keys
    /// are filled in from the OS keyring.
    pub fn try_load() -> Option<Self> {
        let mut cfg = Self::read_raw()?;
        cfg.apply_secrets();
        Some(cfg)
    }

    pub fn load() -> Self {
        Self::try_load().unwrap_or_default()
    }

    /// Every API key field, paired with the keyring entry that owns it.
    fn secret_slots(&mut self) -> [(SecretId, &mut Option<String>); 7] {
        [
            (SecretId::TmdbApiKey, &mut self.tmdb_api_key),
            (SecretId::DeeplApiKey, &mut self.deepl_api_key),
            (SecretId::OpenAiApiKey, &mut self.openai_api_key),
            (
                SecretId::GoogleTranslateApiKey,
                &mut self.google_translate_api_key,
            ),
            (SecretId::SubsourceApiKey, &mut self.subsource_api_key),
            (SecretId::OpencodeApiKey, &mut self.opencode_api_key),
            (SecretId::GeminiApiKey, &mut self.gemini_api_key),
        ]
    }

    /// True when the file itself still contains key material (pre-migration).
    fn has_stored_secrets(&self) -> bool {
        [
            &self.tmdb_api_key,
            &self.deepl_api_key,
            &self.openai_api_key,
            &self.google_translate_api_key,
            &self.subsource_api_key,
            &self.opencode_api_key,
            &self.gemini_api_key,
        ]
        .iter()
        .any(|slot| slot.as_deref().is_some_and(|v| !v.is_empty()))
    }

    /// Fill key fields from the keyring. Values found on disk are kept when the
    /// keyring has nothing yet, so an upgrade never loses a key.
    fn apply_secrets(&mut self) {
        for (id, slot) in self.secret_slots() {
            if let Some(value) = secrets::get(id) {
                *slot = Some(value);
            }
        }
    }

    /// Move the keys into the keyring and clear them from `self`. Returns
    /// whether anything changed. A failed write leaves the value in place.
    fn store_secrets(&mut self) -> bool {
        self.store_secrets_with(secrets::get, secrets::set)
    }

    /// Testable core of [`Self::store_secrets`].
    fn store_secrets_with(
        &mut self,
        mut get: impl FnMut(SecretId) -> Option<String>,
        mut set: impl FnMut(SecretId, &str) -> Result<(), String>,
    ) -> bool {
        let mut changed = false;
        for (id, slot) in self.secret_slots() {
            // `None` means "no opinion" (the keyring may well have a value);
            // only an empty string is an explicit "remove this key", which is
            // what the settings form sends after the user clears the field.
            let Some(value) = slot.clone() else {
                continue;
            };
            if value.is_empty() {
                match set(id, "") {
                    Ok(()) => {
                        *slot = None;
                        changed = true;
                    }
                    Err(e) => eprintln!(
                        "SubForge: could not remove {} from the OS keyring ({e})",
                        id.account()
                    ),
                }
                continue;
            }
            if get(id).as_deref() == Some(value.as_str()) {
                // Already in the keyring: just keep it out of the file.
                *slot = None;
                changed = true;
                continue;
            }
            match set(id, &value) {
                Ok(()) => {
                    *slot = None;
                    changed = true;
                }
                Err(e) => eprintln!(
                    "SubForge: could not save {} to the OS keyring ({e}); keeping it in config.json",
                    id.account()
                ),
            }
        }
        changed
    }

    pub fn save(&self) -> anyhow::Result<()> {
        // Keys live in the keyring, never in the file (unless the keyring is
        // unavailable, in which case `store_secrets` leaves them alone).
        let mut stored = self.clone();
        stored.store_secrets();
        let path = Self::config_path()?;
        let contents = serde_json::to_string_pretty(&stored)?;
        std::fs::write(&path, contents)?;
        restrict_permissions(&path);
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemePalette {
    pub background: String,
    pub foreground: String,
    pub surface: String,
    pub accent: String,
}

fn palette_color(value: &serde_json::Value, field: &str) -> Result<String, String> {
    let Some(text) = value.as_str() else {
        return Err(format!("palette field {field} must be a #rrggbb colour"));
    };
    if text.len() == 7
        && text.starts_with('#')
        && text[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        Ok(text.to_ascii_lowercase())
    } else {
        Err(format!("palette field {field} must be a #rrggbb colour"))
    }
}

/// Parse a custom palette from our own `{ background, foreground, surface,
/// accent }` shape, or map a pywal-style `colors` object when those keys exist.
pub fn parse_theme_palette(contents: &str) -> Result<ThemePalette, String> {
    let value: serde_json::Value =
        serde_json::from_str(contents).map_err(|e| format!("invalid palette JSON: {e}"))?;
    let root = value
        .as_object()
        .ok_or_else(|| "palette must be a JSON object".to_string())?;

    if let Some(serde_json::Value::Object(colors)) = root.get("colors") {
        if colors.contains_key("background")
            && colors.contains_key("foreground")
            && colors.contains_key("color4")
        {
            let get = |key: &str| {
                colors
                    .get(key)
                    .ok_or_else(|| format!("missing palette field colors.{key}"))
            };
            let background = palette_color(get("background")?, "colors.background")?;
            let foreground = palette_color(get("foreground")?, "colors.foreground")?;
            let accent = palette_color(get("color4")?, "colors.color4")?;
            let surface = match colors.get("surface").or_else(|| colors.get("color0")) {
                Some(value) => palette_color(value, "colors.surface")?,
                None => background.clone(),
            };
            return Ok(ThemePalette {
                background,
                foreground,
                surface,
                accent,
            });
        }
    }

    let get = |key: &str| {
        root.get(key)
            .ok_or_else(|| format!("missing palette field {key}"))
    };
    Ok(ThemePalette {
        background: palette_color(get("background")?, "background")?,
        foreground: palette_color(get("foreground")?, "foreground")?,
        surface: palette_color(get("surface")?, "surface")?,
        accent: palette_color(get("accent")?, "accent")?,
    })
}

#[tauri::command]
pub fn read_theme_palette(path: String) -> Result<ThemePalette, String> {
    let contents = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    parse_theme_palette(&contents)
}

/// The config file only ever contains paths and preferences now, but make it
/// owner-only anyway: it can still hold a key when the keyring is unavailable.
fn restrict_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// One-time migration (`config_version` 0 -> 1). Earlier versions stored the
/// auto-detected tool locations in the config; those would now shadow the
/// bundled copies, so any stored path that is just what a `PATH` search finds
/// is cleared. Hand-picked paths are kept. Returns whether anything changed.
pub fn migrate(cfg: &mut AppConfig, env: &SearchEnv) -> bool {
    if cfg.config_version >= 1 {
        return false;
    }
    let slots: [(&str, &mut Option<String>); 5] = [
        ("mkvmerge", &mut cfg.mkvmerge_path),
        ("mkvextract", &mut cfg.mkvextract_path),
        ("mkvpropedit", &mut cfg.mkvpropedit_path),
        ("ffmpeg", &mut cfg.ffmpeg_path),
        ("ffprobe", &mut cfg.ffprobe_path),
    ];
    for (name, slot) in slots {
        let Some(stored) = slot.as_deref().filter(|p| !p.is_empty()) else {
            continue;
        };
        if find_executable(name, env).is_some_and(|found| same_file(Path::new(stored), &found)) {
            *slot = None;
        }
    }
    cfg.config_version = 1;
    true
}

fn same_file(a: &Path, b: &Path) -> bool {
    let a = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let b = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Startup hook: migrates the saved config in place (tool paths, then API keys
/// into the OS keyring). A missing or corrupt config is left alone (never
/// overwritten with defaults).
pub fn migrate_saved_config() {
    let Some(mut cfg) = AppConfig::read_raw() else {
        return;
    };
    // `read_raw` skips keyring hydration, so this sees the plaintext file as it
    // is on disk.
    let mut changed = migrate(&mut cfg, &SearchEnv::from_process());

    // Older versions kept API keys in the file. Move them into the keyring;
    // `store_secrets` only clears a field after the keyring write succeeded.
    let had_plaintext = cfg.has_stored_secrets();
    cfg.apply_secrets();
    changed |= cfg.store_secrets();

    if changed || had_plaintext {
        if let Err(e) = cfg.save() {
            eprintln!("Failed to save migrated config: {e}");
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use subforge_deps::Os;

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("subforge_cfg_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_exe(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn env_with(dir: &Path) -> SearchEnv {
        SearchEnv {
            dirs: vec![dir.to_path_buf()],
            os: Os::current(),
        }
    }

    fn legacy() -> AppConfig {
        AppConfig {
            config_version: 0,
            ..AppConfig::default()
        }
    }

    #[test]
    fn migrate_clears_autodetected_paths() {
        let sys = temp_dir();
        let found = fake_exe(&sys, "mkvmerge");
        // Same file reached through a symlink: canonicalisation must see through it.
        let alias_dir = temp_dir();
        let alias = alias_dir.join("mkvmerge-link");
        std::os::unix::fs::symlink(&found, &alias).unwrap();
        fake_exe(&sys, "ffmpeg");

        let mut cfg = legacy();
        cfg.mkvmerge_path = Some(alias.to_string_lossy().into());
        cfg.ffmpeg_path = Some(sys.join("ffmpeg").to_string_lossy().into());

        assert!(migrate(&mut cfg, &env_with(&sys)));
        assert_eq!(cfg.mkvmerge_path, None);
        assert_eq!(cfg.ffmpeg_path, None);
        assert_eq!(cfg.config_version, 1);
    }

    #[test]
    fn migrate_keeps_hand_picked_paths() {
        let sys = temp_dir();
        fake_exe(&sys, "mkvmerge");
        let mine = temp_dir();
        let picked = fake_exe(&mine, "mkvmerge");
        // Nothing on the search path for ffprobe, so its stored path is hand-picked too.
        let other = fake_exe(&mine, "ffprobe");

        let mut cfg = legacy();
        cfg.mkvmerge_path = Some(picked.to_string_lossy().into());
        cfg.ffprobe_path = Some(other.to_string_lossy().into());

        assert!(migrate(&mut cfg, &env_with(&sys)));
        assert_eq!(cfg.mkvmerge_path.as_deref(), Some(picked.to_str().unwrap()));
        assert_eq!(cfg.ffprobe_path.as_deref(), Some(other.to_str().unwrap()));
        assert_eq!(cfg.config_version, 1);
    }

    #[test]
    fn migrate_runs_once() {
        let sys = temp_dir();
        let found = fake_exe(&sys, "mkvmerge");

        let mut cfg = legacy();
        assert!(migrate(&mut cfg, &env_with(&sys)));
        assert_eq!(cfg.config_version, 1);

        // A path chosen after the migration is never touched, even if it equals PATH's.
        cfg.mkvmerge_path = Some(found.to_string_lossy().into());
        assert!(!migrate(&mut cfg, &env_with(&sys)));
        assert!(cfg.mkvmerge_path.is_some());
    }

    #[test]
    fn old_config_without_new_fields_loads_as_version_zero() {
        let cfg: AppConfig = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(cfg.config_version, 0);
        assert_eq!(cfg.mkvpropedit_path, None);
        assert_eq!(cfg.subsource_api_key, None);
    }

    #[test]
    fn secrets_move_out_of_the_file_once_the_keyring_accepts_them() {
        let mut cfg = AppConfig {
            tmdb_api_key: Some("tmdb-secret".into()),
            subsource_api_key: Some("sub-secret".into()),
            // An empty string is not a secret (see the assertion below).
            openai_api_key: Some(String::new()),
            ..AppConfig::default()
        };

        let stored = std::cell::RefCell::new(std::collections::HashMap::new());
        let changed = cfg.store_secrets_with(
            |id| stored.borrow().get(&id).cloned(),
            |id, value| {
                if value.is_empty() {
                    stored.borrow_mut().remove(&id);
                } else {
                    stored.borrow_mut().insert(id, value.to_string());
                }
                Ok(())
            },
        );

        assert!(changed);
        let stored = stored.into_inner();
        assert_eq!(
            stored.get(&SecretId::TmdbApiKey).map(String::as_str),
            Some("tmdb-secret")
        );
        assert_eq!(
            stored.get(&SecretId::SubsourceApiKey).map(String::as_str),
            Some("sub-secret")
        );
        assert_eq!(cfg.tmdb_api_key, None);
        assert_eq!(cfg.subsource_api_key, None);
        // An empty string is not a secret: it is dropped, not stored.
        assert_eq!(cfg.openai_api_key, None);
        assert!(!stored.contains_key(&SecretId::OpenAiApiKey));
    }

    #[test]
    fn a_key_that_is_already_in_the_keyring_is_not_rewritten() {
        let mut cfg = AppConfig {
            deepl_api_key: Some("same".into()),
            ..AppConfig::default()
        };
        let mut writes = 0;
        cfg.store_secrets_with(
            |_| Some("same".into()),
            |_, _| {
                writes += 1;
                Ok(())
            },
        );
        assert_eq!(writes, 0);
        assert_eq!(cfg.deepl_api_key, None);
    }

    #[test]
    fn a_keyring_failure_keeps_the_key_in_the_file() {
        let mut cfg = AppConfig {
            google_translate_api_key: Some("keep-me".into()),
            ..AppConfig::default()
        };
        cfg.store_secrets_with(|_| None, |_, _| Err("no secret service".into()));
        // Never lose the only copy of a key.
        assert_eq!(cfg.google_translate_api_key.as_deref(), Some("keep-me"));
    }

    #[test]
    fn has_stored_secrets_ignores_empty_strings() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.has_stored_secrets());
        cfg.openai_api_key = Some(String::new());
        assert!(!cfg.has_stored_secrets());
        cfg.openai_api_key = Some("x".into());
        assert!(cfg.has_stored_secrets());
    }
    #[test]
    fn clearing_a_key_removes_it_from_the_keyring() {
        let mut cfg = AppConfig {
            tmdb_api_key: Some(String::new()),
            ..AppConfig::default()
        };
        let stored = std::cell::RefCell::new(std::collections::HashMap::from([(
            SecretId::TmdbApiKey,
            "old".to_string(),
        )]));
        cfg.store_secrets_with(
            |id| stored.borrow().get(&id).cloned(),
            |id, value| {
                if value.is_empty() {
                    stored.borrow_mut().remove(&id);
                } else {
                    stored.borrow_mut().insert(id, value.to_string());
                }
                Ok(())
            },
        );
        assert!(!stored.borrow().contains_key(&SecretId::TmdbApiKey));
        assert_eq!(cfg.tmdb_api_key, None);
    }

    #[test]
    fn none_means_no_opinion_and_leaves_the_keyring_alone() {
        let mut cfg = AppConfig::default();
        let mut writes = 0;
        cfg.store_secrets_with(
            |_| Some("stored".into()),
            |_, _| {
                writes += 1;
                Ok(())
            },
        );
        assert_eq!(writes, 0);
    }

    #[test]
    fn cleanup_rules_round_trip_through_the_config() {
        let cfg: AppConfig = serde_json::from_str(
            r#"{"theme":"dark","clean_patterns":["teaser:","www\\."],"clean_disabled_rules":["link"]}"#,
        )
        .unwrap();
        assert_eq!(cfg.clean_patterns, vec!["teaser:", "www\\."]);
        assert_eq!(cfg.clean_disabled_rules, vec!["link"]);
        let old: AppConfig = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert!(old.clean_patterns.is_empty());
        assert!(old.clean_disabled_rules.is_empty());
    }

    #[test]
    fn shortcuts_round_trip_through_the_config() {
        let mut cfg = AppConfig::default();
        assert!(cfg.shortcuts.is_empty());
        cfg.shortcuts
            .insert("editor.save".into(), "Ctrl+U".into());
        let json = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.shortcuts.get("editor.save").map(String::as_str),
            Some("Ctrl+U")
        );
        let old: AppConfig = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert!(old.shortcuts.is_empty());
    }

    #[test]
    fn theme_defaults_to_system_for_old_configs() {
        let old: AppConfig = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(old.theme, "dark");
        let missing: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.theme, "system");
        assert_eq!(missing.theme_palette_path, None);
        assert_eq!(AppConfig::default().theme, "system");
    }

    #[test]
    fn palette_path_round_trips_through_the_config() {
        let mut cfg = AppConfig::default();
        cfg.theme_palette_path = Some("/tmp/palette.json".into());
        let json = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme_palette_path.as_deref(), Some("/tmp/palette.json"));
    }

    #[test]
    fn parses_our_palette_and_rejects_invalid_colours() {
        let palette = parse_theme_palette(
            r##"{"background":"#101010","foreground":"#F0F0F0","surface":"#202020","accent":"#6366f1"}"##,
        )
        .unwrap();
        assert_eq!(
            palette,
            ThemePalette {
                background: "#101010".into(),
                foreground: "#f0f0f0".into(),
                surface: "#202020".into(),
                accent: "#6366f1".into(),
            }
        );
        assert!(parse_theme_palette(
            r##"{"background":"#101010","foreground":"#f0f0f0","surface":"#202020","accent":"red"}"##
        )
        .is_err());
        assert!(parse_theme_palette(
            r##"{"background":"#101010","foreground":"#f0f0f0","surface":"#202020"}"##
        )
        .is_err());
        assert!(parse_theme_palette("[]").is_err());
    }

    #[test]
    fn parses_a_pywal_style_palette() {
        let palette = parse_theme_palette(
            r##"{"colors":{"background":"#282a36","foreground":"#f8f8f2","color4":"#bd93f9"}}"##,
        )
        .unwrap();
        assert_eq!(palette.background, "#282a36");
        assert_eq!(palette.foreground, "#f8f8f2");
        assert_eq!(palette.accent, "#bd93f9");
        assert_eq!(palette.surface, "#282a36");
    }
}
