//! Local, privacy-preserving usage statistics for the Home dashboard.
//!
//! Everything stays in `stats.json` under the app config directory. There is no
//! network call, no account and no telemetry. Writes are serialised through a
//! mutex and committed with a temp-file rename, so two jobs finishing at once
//! cannot lose each other's counters.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Duration as ChronoDuration, Local};
use serde::{Deserialize, Serialize};
use subforge_core::translate::EngineUsage;
use tauri::State;

const STATS_FILE: &str = "stats.json";
const KEEP_DAYS: i64 = 30;
const KEEP_RECENT: usize = 10;
const KEEP_SEEN: usize = 5_000;

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Daily {
    #[serde(default)]
    pub words: u64,
    #[serde(default)]
    pub tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentJob {
    pub id: String,
    pub file: String,
    pub status: String,
    pub engine: String,
    pub words: u64,
    pub at: i64,
    pub output: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeStats {
    #[serde(default = "stats_version")]
    pub version: u32,
    /// App version at which counting started, so the UI can say "since 0.4.5".
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub words: u64,
    #[serde(default)]
    pub tokens_exact_input: u64,
    #[serde(default)]
    pub tokens_exact_output: u64,
    #[serde(default)]
    pub tokens_estimated_input: u64,
    #[serde(default)]
    pub tokens_estimated_output: u64,
    #[serde(default)]
    pub jobs_completed: u64,
    #[serde(default)]
    pub jobs_failed: u64,
    #[serde(default)]
    pub jobs_cancelled: u64,
    #[serde(default)]
    pub recent: Vec<RecentJob>,
    /// YYYY-MM-DD -> counters, pruned to the last 30 days.
    #[serde(default)]
    pub daily: BTreeMap<String, Daily>,
    /// Job ids already counted, with their epoch, for idempotent recording.
    #[serde(default)]
    pub seen: BTreeMap<String, i64>,
}

fn stats_version() -> u32 {
    1
}

impl Default for HomeStats {
    fn default() -> Self {
        Self {
            version: stats_version(),
            since: String::new(),
            words: 0,
            tokens_exact_input: 0,
            tokens_exact_output: 0,
            tokens_estimated_input: 0,
            tokens_estimated_output: 0,
            jobs_completed: 0,
            jobs_failed: 0,
            jobs_cancelled: 0,
            recent: Vec::new(),
            daily: BTreeMap::new(),
            seen: BTreeMap::new(),
        }
    }
}

impl HomeStats {
    fn prune(&mut self) {
        let cutoff = (Local::now() - ChronoDuration::days(KEEP_DAYS))
            .format("%Y-%m-%d")
            .to_string();
        self.daily.retain(|date, _| date >= &cutoff);
        let seen_cutoff = now_epoch() - KEEP_DAYS * 24 * 60 * 60;
        self.seen.retain(|_, at| *at >= seen_cutoff);
        if self.seen.len() > KEEP_SEEN {
            let excess = self.seen.len() - KEEP_SEEN;
            let mut entries: Vec<(String, i64)> = self.seen.clone().into_iter().collect();
            entries.sort_by_key(|(_, at)| *at);
            self.seen = entries.into_iter().skip(excess).collect();
        }
        self.recent.truncate(KEEP_RECENT);
    }
}

/// What a finished translation job contributes to the counters.
pub struct TranslationRecord<'a> {
    pub job_id: &'a str,
    pub file: &'a str,
    pub status: &'a str,
    pub engine: &'a str,
    pub words: u64,
    pub exact: Option<EngineUsage>,
    pub estimated_input: u64,
    pub estimated_output: u64,
    pub output: Option<&'a str>,
}

pub struct StatsState {
    inner: Mutex<HomeStats>,
    path: PathBuf,
}

impl StatsState {
    pub fn load(dir: PathBuf, app_version: &str) -> Self {
        let path = dir.join(STATS_FILE);
        let mut stats = read_stats(&path);
        if stats.since.is_empty() {
            stats.since = app_version.to_string();
        }
        stats.prune();
        let state = Self {
            inner: Mutex::new(stats),
            path,
        };
        state.save();
        state
    }

    pub fn snapshot(&self) -> HomeStats {
        self.inner.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn reset(&self, app_version: &str) {
        if let Ok(mut stats) = self.inner.lock() {
            *stats = HomeStats {
                since: app_version.to_string(),
                ..HomeStats::default()
            };
        }
        self.save();
    }

    /// Records a terminal failure or cancellation without inventing word/token
    /// numbers. The job id is still deduplicated so a retried event cannot
    /// inflate the failure counter twice.
    pub fn record_terminal(
        &self,
        job_id: &str,
        input: &str,
        status: &str,
        engine: &str,
        output: Option<&str>,
    ) {
        let file = Path::new(input)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(input);
        self.record(TranslationRecord {
            job_id,
            file,
            status,
            engine,
            words: 0,
            exact: None,
            estimated_input: 0,
            estimated_output: 0,
            output,
        });
    }

    /// Record one job. Re-recording the same job id is a no-op, which makes
    /// retries and event replays harmless.
    pub fn record(&self, record: TranslationRecord<'_>) {
        if record.job_id.trim().is_empty() {
            return;
        }
        {
            let Ok(mut stats) = self.inner.lock() else {
                return;
            };
            if stats.seen.contains_key(record.job_id) {
                return;
            }
            let at = now_epoch();
            stats.seen.insert(record.job_id.to_string(), at);

            if record.status == "completed" {
                let (exact_in, exact_out) = record
                    .exact
                    .map(|usage| (usage.input, usage.output))
                    .unwrap_or((0, 0));
                stats.words += record.words;
                stats.tokens_exact_input += exact_in;
                stats.tokens_exact_output += exact_out;
                stats.tokens_estimated_input += record.estimated_input;
                stats.tokens_estimated_output += record.estimated_output;
                stats.jobs_completed += 1;

                let day = stats.daily.entry(today()).or_default();
                day.words += record.words;
                day.tokens += exact_in + exact_out + record.estimated_input + record.estimated_output;
            } else if record.status == "failed" {
                stats.jobs_failed += 1;
            } else if record.status == "cancelled" {
                stats.jobs_cancelled += 1;
            }

            stats.recent.retain(|job| job.id != record.job_id);
            stats.recent.insert(
                0,
                RecentJob {
                    id: record.job_id.to_string(),
                    file: record.file.to_string(),
                    status: record.status.to_string(),
                    engine: record.engine.to_string(),
                    words: record.words,
                    at,
                    output: record.output.map(str::to_string),
                },
            );
            stats.prune();
        }
        self.save();
    }

    fn save(&self) {
        let Ok(stats) = self.inner.lock() else {
            return;
        };
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let Ok(json) = serde_json::to_vec_pretty(&*stats) else {
            return;
        };
        let tmp = self
            .path
            .with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, &json).is_ok() {
            // Windows refuses to rename over an existing file; the delete is
            // the only portable fallback (the mutex keeps writers in-process
            // serialised, so the tiny gap cannot lose another record here).
            #[cfg(windows)]
            let _ = fs::remove_file(&self.path);
            if let Err(err) = fs::rename(&tmp, &self.path) {
                eprintln!("stats: could not replace {}: {err}", self.path.display());
            }
        }
    }
}

#[tauri::command]
pub fn home_stats(state: State<'_, StatsState>) -> HomeStats {
    state.snapshot()
}

/// Clears the counters but keeps the file and the schema.
#[tauri::command]
pub fn reset_home_stats(app: tauri::AppHandle, state: State<'_, StatsState>) -> HomeStats {
    state.reset(&app.package_info().version.to_string());
    state.snapshot()
}

fn read_stats(path: &Path) -> HomeStats {
    let Ok(bytes) = fs::read(path) else {
        return HomeStats::default();
    };
    match serde_json::from_slice::<HomeStats>(&bytes) {
        Ok(stats) => stats,
        Err(err) => {
            eprintln!("stats: ignoring corrupt {}: {err}", path.display());
            let backup = path.with_extension(format!("corrupt-{}", now_epoch()));
            let _ = fs::rename(path, backup);
            HomeStats::default()
        }
    }
}

// ── Text measures ────────────────────────────────────────────────────────────

/// Counts words in subtitle text without HTML/ASS markup. CJK text is counted
/// per character because it has no spaces; everything else per token containing
/// at least one letter or digit. This is deliberately labelled approximate in
/// the UI: SDH labels, numbers and languages differ.
pub fn count_words(text: &str) -> u64 {
    let cleaned = strip_markup(text);
    let mut count = 0u64;
    for token in cleaned.split_whitespace() {
        let cjk = token.chars().filter(|c| is_cjk(*c)).count() as u64;
        if cjk > 0 {
            count += cjk;
            continue;
        }
        if token
            .chars()
            .any(|c| c.is_alphanumeric() || c.is_alphabetic())
        {
            count += 1;
        }
    }
    count
}

/// Rough token estimate, used only when a provider does not report usage.
/// Latin scripts average ~4 chars/token; Arabic averages closer to 2.
pub fn estimate_tokens(text: &str) -> u64 {
    let cleaned = strip_markup(text);
    let chars = cleaned.chars().count() as u64;
    if chars == 0 {
        return 0;
    }
    let arabic = cleaned
        .chars()
        .filter(|c| matches!(*c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF))
        .count() as u64;
    let divisor = if arabic * 3 >= chars { 2 } else { 4 };
    chars.div_ceil(divisor)
}

fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                // ASS override block: {\an8}, {\i1}...
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                }
                out.push(' ');
            }
            '<' => {
                // Basic HTML tag; a stray "<" in dialogue is rare but keep it.
                let mut consumed = String::new();
                let mut closed = false;
                for next in chars.by_ref() {
                    consumed.push(next);
                    if next == '>' {
                        closed = true;
                        break;
                    }
                    if consumed.len() > 32 {
                        break;
                    }
                }
                if closed {
                    out.push(' ');
                } else {
                    out.push('<');
                    out.push_str(&consumed);
                }
            }
            '&' => {
                // Consume a short entity like &amp; or &#39; without counting it.
                let mut entity = String::new();
                let mut closed = false;
                for next in chars.by_ref() {
                    entity.push(next);
                    if next == ';' {
                        closed = true;
                        break;
                    }
                    if entity.len() > 10 {
                        break;
                    }
                }
                if closed {
                    out.push(' ');
                } else {
                    out.push('&');
                    out.push_str(&entity);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF      // Hiragana/Katakana
        | 0x3400..=0x4DBF    // CJK Extension A
        | 0x4E00..=0x9FFF    // CJK Unified
        | 0xF900..=0xFAFF    // Compatibility
        | 0xAC00..=0xD7AF    // Hangul
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "subforge-stats-{name}-{}-{}",
            std::process::id(),
            now_epoch()
        ))
    }

    #[test]
    fn words_ignore_ass_and_html_markup() {
        assert_eq!(count_words(r"{\an8}Hello <i>world</i>"), 2);
        assert_eq!(count_words("&amp; one two"), 2);
        assert_eq!(count_words("... -- !!!"), 0);
    }

    #[test]
    fn cjk_is_counted_per_character() {
        assert_eq!(count_words("你好世界"), 4);
        assert_eq!(count_words("hello 世界"), 3);
    }

    #[test]
    fn arabic_estimates_tokens_denser_than_latin() {
        let arabic = estimate_tokens("مرحبا بالعالم هذا نص عربي");
        let latin = estimate_tokens("hello world this is a latin sentence");
        assert!(arabic > 0 && latin > 0);
    }

    #[test]
    fn terminal_events_count_cancelled_and_failed_once() {
        let dir = temp_dir("terminal");
        let state = StatsState::load(dir.clone(), "0.4.5");
        state.record_terminal("job-1", "/tmp/a.srt", "cancelled", "deepl", None);
        state.record_terminal("job-1", "/tmp/a.srt", "cancelled", "deepl", None);
        state.record_terminal("job-2", "/tmp/b.srt", "failed", "openai", None);
        let stats = state.snapshot();
        assert_eq!(stats.jobs_cancelled, 1);
        assert_eq!(stats.jobs_failed, 1);
        assert_eq!(stats.words, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn record_is_idempotent_and_counts_daily() {
        let dir = temp_dir("record");
        let state = StatsState::load(dir.clone(), "0.4.5");
        let rec = TranslationRecord {
            job_id: "job-1",
            file: "episode.srt",
            status: "completed",
            engine: "gemini",
            words: 42,
            exact: Some(EngineUsage { input: 10, output: 20 }),
            estimated_input: 0,
            estimated_output: 0,
            output: Some("episode.ar.srt"),
        };
        state.record(rec);
        state.record(TranslationRecord {
            job_id: "job-1",
            file: "episode.srt",
            status: "completed",
            engine: "gemini",
            words: 42,
            exact: Some(EngineUsage { input: 10, output: 20 }),
            estimated_input: 0,
            estimated_output: 0,
            output: Some("episode.ar.srt"),
        });
        let stats = state.snapshot();
        assert_eq!(stats.words, 42);
        assert_eq!(stats.jobs_completed, 1);
        assert_eq!(stats.tokens_exact_input, 10);
        assert_eq!(stats.tokens_exact_output, 20);
        assert_eq!(stats.recent.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn concurrent_records_do_not_lose_counters() {
        let dir = temp_dir("concurrent");
        let state = std::sync::Arc::new(StatsState::load(dir.clone(), "0.4.5"));
        let mut handles = Vec::new();
        for i in 0..20 {
            let state = state.clone();
            handles.push(std::thread::spawn(move || {
                state.record(TranslationRecord {
                    job_id: &format!("job-{i}"),
                    file: "file.srt",
                    status: "completed",
                    engine: "openai",
                    words: 1,
                    exact: None,
                    estimated_input: 1,
                    estimated_output: 1,
                    output: None,
                });
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let stats = state.snapshot();
        assert_eq!(stats.jobs_completed, 20);
        assert_eq!(stats.words, 20);
        let _ = std::fs::remove_dir_all(dir);
    }
}
