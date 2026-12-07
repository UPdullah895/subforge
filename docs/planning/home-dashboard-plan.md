# Home dashboard — implementation plan (branch `feat/home-dashboard`)

Status: draft for review · Target: SubForge 0.4.5 (not released until the owner tests) · No release/tag in this task.

## 1. Goal

Make **Home** the first screen and the app's default view. It answers three questions in one glance:

1. What have I done? (words translated, AI tokens, files/jobs, activity)
2. What can I do next? (three rotating tips, quick actions)
3. Is the app current? (release notes + check/install update)

Plus a top-bar bell for **update available** and **job finished/failed while the user was on another page**.

## 2. Decisions taken (from the owner)

- Stats are **local per installation** and start at zero on the first job after the update (the owner skipped the scope question; this is the privacy-preserving default, no backfill).
- **Words** = source words of **successful** translation jobs only.
- **Tokens** = exact when the provider reports usage, estimated otherwise; UI labels estimates.
- **Release history** = bundled `CHANGELOG.md` (offline) + GitHub check for the newest release; install button uses the existing signed updater, download button for package-managed installs.
- **Notifications** = update available + translation/transcription job completed **or failed**, with bell and unread count.
- **Home** = default view and first sidebar item.

## 3. UX

### 3.1 Home layout (top → bottom)

1. **Header**: "مرحباً" + current version + primary quick actions (Translate, Transcribe, Batch) using `appStore.navigate`.
2. **Stats cards** (responsive grid, 2×2 on narrow):
   - Words translated (source words, successful jobs).
   - AI tokens (input + output; badge "مقدّر" if any estimate).
   - Files/jobs completed (translation + transcription).
   - Success rate (completed / (completed + failed)) with last-activity date.
   - Optional small 7-day sparkline of words (inline SVG, no chart dependency).
3. **Tip strip**: one card, rotating every 8s with fade; 3 tips only:
   - "جرّب الترجمة التلقائية لمعالجة حلقة كاملة بنقرة."
   - "افحص التزامن قبل الدمج لتجنّب الإصلاح اليدوي."
   - "OpenCode CLI يفعّل النماذج المجانية دون مفتاح API."
   Pause on hover/focus; dots to switch; dismiss for the session (not permanently).
4. **Updates**:
   - Current version + last check time + **Check now** button.
   - If an update is available: version, size if known, **Install/Download** button, progress bar, restart button.
   - Release list: latest 5 versions from bundled changelog, each with date + 2–4 bullet highlights; "عرض السجل الكامل" link.
5. **Recent activity** (suggested extra): last 5 jobs with status, file name, engine, time; click navigates to the relevant page. Makes Home useful after the first run.
6. **System health** (suggested extra, small): ffmpeg/mkvmerge/whisper model status; "كل الأدوات جاهزة" or a link to Settings. Reuses `appStore.toolStatus`/`depsStore`.

Empty state: zeros with a single CTA "ترجم أول ملف" and a one-line explanation; no fake numbers.

### 3.2 Top bar

- `TitleBar.vue`: bell icon left of window controls, unread badge (max 9+), dropdown panel anchored to the bell.
- Panel: list (newest first), icon per kind (update/download, success/check, failure/alert), title, body, relative time, unread dot; click marks read and navigates (Home updates for update, Translate/Transcribe for jobs); "تحديد الكل كمقروء" and "مسح".
- Notifications persist in `localStorage` (max 50, dedupe by key).
- Job notification only when the user is **not** on the relevant page (`translate`/`transcribe`), as requested. Update notification once per version.
- Toast remains for immediate feedback; bell is the persistent record.

## 4. Data and backend

### 4.1 Stats store

New `src-tauri/src/stats.rs`:

```rust
#[derive(Serialize, Deserialize, Default)]
pub struct HomeStats {
    pub version: u32,
    pub words: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub estimated_tokens: u64,
    pub jobs_completed: u64,
    pub jobs_failed: u64,
    pub files: u64,
    pub transcribed_minutes: f64,
    pub by_engine: BTreeMap<String, EngineStats>,
    pub daily: BTreeMap<String, DailyStats>, // YYYY-MM-DD, last 30 days
    pub recent_jobs: Vec<String>,            // dedupe, last 100
    pub updated_at: String,
}
```

- File: `app_config_dir()/stats.json` (Tauri path API; server has its own later).
- Atomic write: temp file + rename; create dir if needed; tolerate corrupt JSON (start fresh, keep a `.bak`).
- `record_translation(job_id, words, engine, usage: Option<EngineUsage>, estimated: bool)`; skip if job_id in `recent_jobs`.
- `record_transcription(job_id, minutes)` optional (job duration from payload if available).
- Commands: `home_stats`, `reset_home_stats`.
- Words counted from `SubtitleLine.text.split_whitespace()` in the translate command before batching; only on success.
- Estimated tokens when provider reports none: `chars / 4` for input (source text) and output (translated text), marked as estimated.

### 4.2 Exact token usage (where available)

Add to `subforge-core`:

```rust
#[derive(Clone, Copy, Default)]
pub struct EngineUsage { pub input: u64, pub output: u64 }
```

Capture in each provider response:
- OpenAI: `usage.prompt_tokens` / `completion_tokens`.
- Gemini: `usageMetadata.promptTokenCount` / `candidatesTokenCount`.
- Ollama: `prompt_eval_count` / `eval_count`.
- OpenCode CLI: `step_finish.tokens.input` / `output`.
- OpenCode HTTP: `usage`.
- DeepL/Google/LibreTranslate: none → estimate.

To avoid breaking every caller, add `*_reported` variants returning `(Vec<String>, Option<EngineUsage>)` and keep the current functions as thin wrappers. The desktop translate commands call the `_reported` variants and pass usage to stats; the server/pipeline can adopt later. Batch functions accumulate usage via an `Arc<Mutex<EngineUsage>>` captured by the existing `translate_resilient` closure (no signature change).

Scope guard: if this refactor grows beyond ~1 day, ship Home with **estimates only** in v1 and keep exact usage as a follow-up; the UI already distinguishes estimated.

### 4.3 Job events

- Add `"kind": "translate" | "transcribe" | "subtitle" | "batch"` and `"output_path"` to `job-completed` payloads (translate/transcribe at minimum).
- App.vue's existing `job-completed` listener also calls `notificationStore.push(...)` and `stats` is recorded by the backend, not the frontend.
- No event schema break: extra fields are optional.

## 5. Frontend

- `src/views/HomeView.vue` — page composition.
- `src/components/home/StatsCards.vue`, `TipCarousel.vue`, `ReleaseNotes.vue`, `RecentActivity.vue` (small, testable).
- `src/stores/statsStore.ts` — load/reset stats, format helpers.
- `src/stores/notificationStore.ts` — Pinia + localStorage; `push`, `markRead`, `markAllRead`, `clear`, unread getter, dedupe.
- `src/components/NotificationBell.vue` — bell + dropdown, outside-click/Escape close, focus trap minimal.
- `src/utils/changelog.ts` — parse `CHANGELOG.md?raw` into `{version, date, sections:[{title, items[]}]}`; tolerate malformed entries; skip `[Unreleased]`.
- `appStore`: `ViewName` + default `"home"`; `navigate` accepts home; sidebar first item `Home` (lucide `House`).
- `App.vue`: render `HomeView`, initialize notification listeners, pass current view to store.
- `TitleBar.vue`: insert `NotificationBell`; keep drag region behavior.
- i18n: `home.*`, `notifications.*`, `nav.home` in EN + AR; RTL verified.
- Design: reuse existing cards/colors/typography; no new dependencies; responsive 1280×800 and 900×700.

## 6. Updates section details

- `import changelogRaw from "../../CHANGELOG.md?raw"` (Vite raw import; add `src/types/raw.d.ts` if TS complains).
- Parse `## [0.4.4] - 2026-12-07` headings and bullet lines; strip markdown links for display or render as plain text.
- Show latest 5; current version highlighted; "full changelog" opens GitHub.
- `updateStore.check(true)` for the button; `update.install()` for install/download; show `phase`, `progress`, `lastError`; restart button when `ready`.
- If offline: list still renders; check shows a non-blocking error with retry.

## 7. Tests and acceptance

- Rust: stats load/save atomicity, dedupe job ids, daily rollup, corrupt file recovery; usage parsing for OpenAI/Gemini/OpenCode/Ollama.
- Vitest: changelog parser, stats formatting, notification store (dedupe, unread, persistence), Home empty/populated states, bell open/close/click navigation.
- `vue-tsc`, `lint`, `build`, all existing tests.
- Manual: 1280×800 + 900×700, AR/EN, RTL, dark/light; update check with no network; job completion on another page shows bell; clicking navigates; stats increment once per job.
- No version bump, no tag, no release until owner says "نزل".

## 8. Out of scope (v1)

- Cloud/shared stats, accounts, telemetry.
- Server-mode Home aggregation.
- Charts beyond a 7-day sparkline.
- Editing tips from Settings.
- Notification center history across devices.
- Exact token usage for engines that do not report it (estimate is labeled).

## 9. Risks

- **Token refactor sprawl** → timebox; fall back to estimates.
- **Duplicate update UI** (banner + Home + bell) → keep banner for active install progress, Home for context; revisit after testing.
- **Notification noise** → only completion/failure, dedupe, max 50, quiet when on the page.
- **CHANGELOG parse drift** → parser tolerant; test fixture.
- **Stats double count** on retries/resume → job-id dedupe.
- **RTL layout** → test Arabic first; use logical properties where possible.

## 10. Suggested extras (owner can drop)

- Recent activity list (high value, low cost).
- System health card (reuses existing status).
- Weekly goal ("هدف الأسبوع: 5 حلقات") — motivational, but needs a settings field; defer.
- "Time saved" estimate — misleading; skip.
- Quick actions row — included.

## 11. Branch and delivery

- Branch: `feat/home-dashboard` from `main`.
- Commits: stats backend, usage capture, Home UI, notifications, changelog, tests/i18n.
- Build locally (`npm run build`, `cargo test`, `npm test`), run the app for the owner to test.
- **No version bump, no tag, no GitHub release** until the owner explicitly says "نزل".


## 12. Implementation status (branch `feat/home-dashboard`)

Implemented and locally verified:

- **Home is the default view** and the first sidebar item (`House` icon); no view persistence, so every launch starts on Home.
- **Local stats backend** `src-tauri/src/stats.rs`: versioned `stats.json` next to `config.json`, mutex-serialised, atomic temp+rename, corrupt-file recovery, 30-day daily rollup, 100-job dedupe, `home_stats`/`reset_home_stats` commands. No network and no telemetry.
- **Words** are counted from source cues after stripping ASS overrides/HTML entities and excluding punctuation-only cues; the card labels the value as approximate.
- **Tokens**: exact usage captured from OpenAI, Gemini and the OpenCode CLI (`step_finish`); estimates for engines that do not report; DeepL/Google/LibreTranslate report zero AI tokens. The UI keeps exact and estimated values visually distinct and shows "—" before any AI usage.
- **Job events**: `kind` and `output_path` on translation/transcription completion and failure/cancellation, so failed and cancelled jobs are not silently ignored. Stats record terminal failures/cancellations once per job id.
- **Notifications**: bell in the title bar, localStorage-backed, max 50, 30-day expiry, dedupe by key, job bursts grouped over a 1.5s window, update notification once per version. Jobs notify when the user is on another page **or the window is unfocused**; the toast is suppressed when the bell records the same event.
- **Tips**: three tips, rotates every 12s and on "Next tip" (daily offset as the starting point).
- **Updates**: current version, last check, Check now, install/download progress and restart, plus the last five bundled changelog releases with 2–4 bullets each and a full-changelog link.
- **Recent activity**: last five local jobs with status and relative time.
- **Missing tools**: a small card appears when `appStore.toolStatus` reports an unavailable dependency; Settings remains the place to fix it.
- **Tests**: `cargo test` for stats idempotency/concurrency/word cleaning/terminal events and OpenAI/Gemini usage parsing; Vitest for the changelog parser and notification store; `vue-tsc`, `lint`, `build` clean.

Deviations from the draft:

- The stats file uses `AppConfig::config_dir()` (same directory as `config.json`) rather than `app_config_dir()`, so users find one config folder.
- Transcription minutes are not shown yet; the field exists but is not filled from a reliable audio duration.
- "Time saved" and the weekly goal were dropped (misleading/no settings field).
- System notifications (when the app is unfocused) are **not** OS notifications yet; the in-app bell is the persistent record. This is a deliberate v1 boundary.
- Server-mode Home has no aggregation in v1; the desktop app hides stats errors when the Tauri bridge is absent.

Still manual-only before release: install/update on a real higher version, bell click navigation in both languages, and the 900×700 RTL layout.
