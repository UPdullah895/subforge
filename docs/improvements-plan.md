# SubForge improvements — implementation plan (branch `feat/improvements`)

Executor: an AI agent. **Do not push. Commit locally after each task. Run `git status` at the end of
every session.** No release, no tag, no merge to `main` until the owner says «نزل».

Every path below is relative to the repository root. Line numbers are from commit `493c404` and are
guides, not contracts — re-read the file before editing.

---

## 0. How to work

### 0.1 Ground rules

| Rule | Detail |
|---|---|
| Branch | `feat/improvements`, already checked out. Do not create branches or worktrees. |
| Never push | No `git push`, no PR, no tag, no version bump, no release. |
| Untouched files | `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock` carry the owner's uncommitted xdg-portal work. **Never edit them and never add a crate or npm dependency.** If a task seems to need one, stop and report. Always pass `--locked` to cargo. |
| No Teleport | Never use `<Teleport>` with a target rendered by the same component. Use `v-if`. A Teleport like that once made the Editor impossible to leave. |
| i18n parity | Every new key goes into **both** `src/i18n/en.json` and `src/i18n/ar.json`. Use the Arabic strings given in each task. The two files are currently in exact parity (847 keys each). |
| RTL | In new markup use logical utilities only (`ms-`, `me-`, `ps-`, `pe-`, `start-`, `end-`, `border-s`, `border-e`). Time values stay `dir="ltr"` with ASCII digits. |
| Existing tests | Never weaken or delete an existing assertion. A task that says a test **must** change says so explicitly; those are deliberate. Otherwise append new `it(...)` blocks or add a new test file. |
| No drive-by fixes | Do not reformat, rename or "improve" code you were not asked to touch. List what you noticed in your report instead. |
| No behaviour change outside the task | Same default view, same view ids, same store logic, same backend commands, same localStorage keys, unless the task says otherwise. |
| Scope of each task | Only the files listed in that task's **Files** table may change. If a task cannot be finished inside that list, stop and report rather than widening it. |

### 0.2 Baseline (verified on `493c404`)

`npx vue-tsc --noEmit` clean · `npm run lint` clean · `npm test` → **35 files, 220 tests, all
passing** · `npm run build` succeeds · working tree clean.

### 0.3 Verify after every commit

```bash
npx vue-tsc --noEmit                      # must be clean
npm run lint                              # must be clean
npm test                                  # 220 existing tests must still pass; new ones may be added
npm run build                             # must succeed
# only for tasks that touch Rust:
cd src-tauri && cargo test --lib --locked --offline
cd ../crates/subforge-core && cargo test --locked --offline
cd ../crates/subforge-subtitle-sources && cargo test --locked --offline
git status --short src-tauri/Cargo.toml src-tauri/Cargo.lock   # must print nothing
```

### 0.4 Report after each task

1. `git log --oneline -1` and `git diff --stat HEAD~1..HEAD`.
2. The tail of each verification command.
3. Anything skipped and why; anything noticed but deliberately not changed.
4. For Rust work: confirmation that `Cargo.toml` and `Cargo.lock` are unmodified.

---

## 1. Priority order and why

| # | Task | Why here |
|---|---|---|
| 1 | UI text must not be selectable | Visible on every screen; small, global, low risk. |
| 2 | Subtitle providers: OpenSubtitles.com and Subsource | A feature is broken right now (login fails with a misleading error) and has no test button or help. |
| 3 | Editor fixes | Dragging is broken, markers cannot be undone, undo is incomplete. Blocks real editing work. |
| 4 | Batch Operations: Ollama model + persistent jobs | A missing control and lost progress on every batch run. |
| 5 | Subtitle download tools | Large feature set, but nothing is broken; split into six small sub-tasks. |
| 6 | Keyboard shortcuts settings | Builds on the shortcut registry created in task 3. |
| 7 | System theme | Explicitly the lowest priority. |

---

## 2. Assumptions I could not verify in the code

Mark these in your report if a task depends on one.

1. **OpenSubtitles.com error semantics.** The code discards the response body, so nothing in the
   repo says which status means "bad API key" versus "bad username/password" versus "quota". Task 2
   therefore surfaces the API's own message instead of inventing meanings, and maps statuses
   conservatively. The real cause of the reported `HTTP 400` must be read from the response body at
   runtime — do not hard-code a guess.
2. **OpenSubtitles login `base_url` shape.** The existing test fixture returns a bare host
   (`"api.opensubtitles.com"`). The API may return a full URL for some accounts. Task 2 handles both.
3. **Free-tier limits** for OpenSubtitles.com and Subsource (downloads per day, requests per minute)
   are not in the repo. The help text must say that limits exist and that the app shows the
   provider's own message — **never invent numbers**.
4. **`prefers-color-scheme` inside WebKitGTK/Tauri.** Not used anywhere in the repo today. Task 7
   assumes `window.matchMedia("(prefers-color-scheme: light)")` works and changes live; verify on a
   real desktop build and fall back to a one-time read if it does not.
5. **Hyprland / GTK / Qt theme sources.** The app has no GTK, Qt or gsettings dependency and none
   may be added, so reading a desktop theme directly is not possible. Task 7 proposes a palette file
   as the minimum viable approach; the file format is our own.
6. **Whether the app is also used in browser/server mode.** Several commands have server twins under
   `server/`. Where a task changes a command's shape, the server twin is listed; if a server file is
   not listed, leave it and note the divergence in your report.

---

## Task 1 — UI text must not be selectable

**Goal.** Text in the app behaves like a native desktop app: only real fields and a few copyable
areas can be selected. Buttons, labels, headings, sidebar items and menu items are click targets, not
text.

### Files

| File | Change |
|---|---|
| `src/style.css` | add the global rule and the cursor rule |
| `src/components/DependencyList.vue` | make the install-log `<pre>` selectable |
| `src/views/SettingsView.vue` | make the two MCP `<pre>` blocks selectable |
| `src/components/ToastHost.vue` | make the toast body selectable |

### Steps

1. In `src/style.css`, after the existing `html, body, #app { … }` block (lines 35–39), add:

   ```css
   /* Text is not selectable unless it is an editable field or an explicitly
      copyable area, so labels, headings, buttons and menus behave like native
      controls instead of like a web page. */
   html,
   body,
   #app {
     -webkit-user-select: none;
     user-select: none;
   }

   input,
   textarea,
   [contenteditable=""],
   [contenteditable="true"] {
     -webkit-user-select: text;
     user-select: text;
   }

   button,
   [role="button"],
   summary,
   a,
   select {
     cursor: pointer;
   }

   button:disabled,
   [aria-disabled="true"] {
     cursor: not-allowed;
   }
   ```

2. Do **not** add a rule for `::selection` and do not touch the existing scoped `user-select: none`
   rules in `EditorView.vue` (1828, 1834, 1838), `Timeline.vue` (884) and `WaveformTimeline.vue`
   (517) — they are still correct.
3. `src/components/DependencyList.vue` — the install-command `<code>` already has `select-all`
   (line 92). Add the Tailwind class `select-text` to the `<pre>` inside the `<details>` at lines
   136–139 so install logs stay copyable.
4. `src/views/SettingsView.vue` — add `select-text` to `<pre data-testid="mcp-stdio-command">`
   (line 1181) and `<pre ref="mcpConfigBlock" data-testid="mcp-client-config">` (lines 1213–1217).
   The Copy fallback at lines 466–483 selects the block with `window.getSelection()`; without
   `select-text` that fallback stops working.
5. `src/components/ToastHost.vue` — add `select-text` to the toast body/detail element (lines
   36–42) so an error message can be copied out of a toast.
6. Leave every `<input>` and `<textarea>` alone: the global rule already re-enables them. The three
   subtitle textareas (`EditorView.vue:1461`, `SubtitleTable.vue:311`, `CueInspector.vue:111`) and
   the `editor-time` inputs are covered by the `input, textarea` rule.

### Edge cases

- `user-select` is inherited, so the rule on `html, body, #app` covers every descendant; a
  descendant that sets `user-select: text` (Tailwind `select-text`, or the `input`/`textarea` rule)
  wins because it is set on the element itself.
- Do not add `user-select: none` to `select` elements' options; leave selects untouched apart from
  the cursor rule.
- The Editor clears the selection with `window.getSelection()?.removeAllRanges()` in
  `EditorView.vue:446,452` and `SubtitleTable.vue:145,150`. That still works.
- Range sliders (`input[type="range"]`) contain no text; nothing to do.

### Acceptance criteria

1. With the app running: dragging across the sidebar, the Settings headings, the Settings rail, any
   button, a menu item or a table header selects nothing.
2. Selection still works in: every Settings input and `SecretField`, the tool-path fields, the
   subtitle textareas and time inputs in the Editor, the Rename and Glossary dialogs, the
   dependency install logs, both MCP `<pre>` blocks, and a toast body.
3. Copy/paste inside a subtitle textarea still works, and the MCP "Copy" button still copies when
   the clipboard API is unavailable (selection fallback).
4. Every button shows a pointer cursor; a disabled button shows `not-allowed`.
5. `npx vue-tsc --noEmit`, `npm run lint`, `npm test` (220) and `npm run build` all pass.

### Commit

`fix(ui): make app text unselectable outside real fields`

---

## Task 2 — Subtitle providers: OpenSubtitles.com and Subsource

**Goal.** Find and fix the cause of `unauthorized: HTTP 400 Bad Request` on OpenSubtitles.com, make
every provider error specific, add a **Test** button and a **(?)** help button to both source cards,
and rewrite their help text.

### What is wrong today (verified)

- `crates/subforge-subtitle-sources/src/opensubtitles.rs:174-183` (`check_status`) maps **every**
  non-2xx, non-429, non-401 status to `SourceError::Unauthorized(format!("HTTP {other}"))`, and
  `SourceError::Unauthorized` prints as `unauthorized: {0}` (`lib.rs:13-14`). A 400 therefore
  renders as `unauthorized: HTTP 400 Bad Request`.
- `check_status` takes `&reqwest::Response` and returns **before the body is read**, so the API's own
  explanation is thrown away.
- The login response's `base_url` field is ignored (`LoginResult` only parses `token`,
  `opensubtitles.rs:40-43`); every later request keeps using the constant `DEFAULT_BASE_URL`.
- The temporary download link is fetched with **no headers at all** (`opensubtitles.rs:169`).
- No `Accept` header is sent on any OpenSubtitles request; Subsource sends **no `User-Agent`**
  (`subsource.rs:59-64, 85-94, 110-114`).
- `crates/subforge-subtitle-sources/src/lib.rs:109-171` (`try_opensubtitles`) swallows every error
  with `.ok()?`, so a failing provider silently degrades to "not found".
- `src-tauri/src/commands/providers.rs:98-112` (the `opensubtitles` arm) reads **only** the stored
  keyring credentials and ignores the values typed in the form; there is no `subsource` arm at all.

### Files

| File | Change |
|---|---|
| `crates/subforge-subtitle-sources/src/lib.rs` | error variants, `NotFound { reason }`, richer orchestration |
| `crates/subforge-subtitle-sources/src/opensubtitles.rs` | response-body error mapping, `Accept`, login `base_url`, UA on the download link |
| `crates/subforge-subtitle-sources/src/subsource.rs` | `User-Agent`, response-body error mapping |
| `src-tauri/src/commands/providers.rs` | typed credentials for `opensubtitles`, new `subsource` arm, timeouts |
| `src-tauri/src/commands/subtitle_sources.rs` | use the new result shape, `User-Agent` on the Subsource probe |
| `server/src/routes/providers.rs` | mirror the two arms |
| `server/src/routes/subtitle_sources.rs` | mirror the new result shape |
| `src/stores/subtitleSourcesStore.ts` | two test actions, error hints, re-check status after saving a key |
| `src/views/SettingsView.vue` | Test buttons, (?) buttons, help panels in the Sources section |
| `src/api/schemas.ts` | accept the new `reason` field on `search_online_subtitle` |
| `src/components/AutoTranslateWizard.vue` | show the reason when a search fails |
| `src/i18n/en.json`, `src/i18n/ar.json` | new `settings.sourceHelp.*` and `settings.sourceErrors.*` keys |
| `src/views/SettingsSources.test.ts` | append new cases only |

### Steps

**A. Error taxonomy (`lib.rs`)**

1. Keep the existing variants `Http`, `RateLimited`, `Unauthorized(String)`, `NotFound`,
   `FileTooSmall`, `Io`, `Zip` — the existing tests assert `Unauthorized` for 401 and `RateLimited`
   for 429. Add:
   ```rust
   #[error("bad request: {0}")]
   BadRequest(String),
   #[error("forbidden: {0}")]
   Forbidden(String),
   #[error("provider error {0}: {1}")]
   Server(u16, String),
   ```
2. Add a shared helper in `lib.rs` and use it from both clients:
   ```rust
   /// Read the body, pull a human message out of it, and map the status.
   pub async fn error_from_response(resp: reqwest::Response) -> SourceError
   ```
   It must: take ownership of the response, read `resp.text().await.unwrap_or_default()`, extract a
   message (try JSON keys `message`, `errors[0]`, `error`, `detail`; otherwise the first 300
   characters, trimmed and single-line), then map:
   400 → `BadRequest(msg)`, 401 → `Unauthorized(msg)`, 403 → `Forbidden(msg)`, 404 → `NotFound`,
   429 → `RateLimited`, 500–599 → `Server(status, msg)`, anything else → `Server(status, msg)`.
   `RateLimited` keeps its current Display; the message is logged with `eprintln!` so a quota
   message is not lost.
3. Change `SubtitleSearchResult::NotFound` to `NotFound { #[serde(default, skip_serializing_if = "Option::is_none")] reason: Option<String> }`.
   Update every construction and match in `lib.rs`, `src-tauri/src/commands/subtitle_sources.rs` and
   `server/src/routes/subtitle_sources.rs`.

**B. OpenSubtitles client (`opensubtitles.rs`)**

4. Replace `check_status(&resp)?` with `let resp = error_from_response(resp).await?`-style handling
   in `login`, `download` (both calls) and `parse_search_response`. Keep the function names; change
   `check_status` to consume the response and return `Result<reqwest::Response, SourceError>`.
5. Add `.header("Accept", "application/json")` to all four API requests.
6. Parse `base_url` in `LoginResult` (`#[serde(default)] base_url: Option<String>`) and add:
   ```rust
   /// `api.opensubtitles.com` or `https://api.opensubtitles.com/api/v1` → `https://…/api/v1`.
   pub fn api_root_from_login(field: &str) -> Option<String>
   ```
   `try_opensubtitles` in `lib.rs` must use the returned root for the hash search, the title search
   and the download call, falling back to the injected base URL when the field is absent or empty.
7. Send `.header("User-Agent", user_agent)` on the temporary-link `GET` at line 169. That requires
   `download` to take `user_agent`; thread it through from `try_opensubtitles`.
8. Do not change the request paths, the query parameters or the JSON bodies.

**C. Subsource client (`subsource.rs`)**

9. Add a `user_agent: &str` parameter to `search_movies`, `search_subtitles` and `download`, and
   send `.header("User-Agent", user_agent)` on each. Thread it from `try_subsource` in `lib.rs` and
   from `check_subsource_status` in both `src-tauri` and `server`.
10. Replace `check_status` with the shared `error_from_response` mapping.

**D. Orchestration (`lib.rs`)**

11. `try_opensubtitles` and `try_subsource` must stop discarding errors. Collect the first failure as
    a string and, when both providers fail, return `SubtitleSearchResult::NotFound { reason:
    Some("opensubtitles: …; subsource: …") }`. When one provider fails and the other finds nothing,
    return that provider's reason. Never change `Found`.
12. `find_subtitle` gains no new parameters; `find_subtitle_with_base_urls` keeps its signature so the
    existing orchestration tests still compile.

**E. Tauri commands**

13. `src-tauri/src/commands/providers.rs`:
    - Change `test_provider_config` to accept three more optional arguments: `username: Option<String>`,
      `password: Option<String>` (Tauri expects camelCase from the frontend: `apiKey`, `username`,
      `password`). Do not add `rename_all`.
    - `opensubtitles` arm: if `api_key`, `username` and `password` are all present and non-blank,
      test **those** values without saving them; otherwise fall back to the stored keyring
      credentials. Return `Err` strings prefixed with a stable code so the UI can localise a hint:
      `invalid_key: …`, `invalid_credentials: …`, `rate_limited: …`, `unreachable: …`, `bad_request: …`,
      `server_error: …`, `not_configured: …`. Derive the code from the `SourceError` variant, and
      append the provider's own message after the code and a colon.
    - New `subsource` arm: key = typed `api_key` or `AppConfig::load().subsource_api_key` (reuse the
      `resolve_subsource_key` logic from `commands/subtitle_sources.rs`); probe
      `GET {DEFAULT_BASE_URL}/movies/search?searchType=text&q=ping` with `X-API-Key` and the
      `User-Agent`; map 2xx → `Ok(())`, 401/403 → `invalid_key: …`, 429 → `rate_limited: …`,
      anything else or a transport error → `unreachable: …`.
    - Give both new arms a 15-second client timeout (`reqwest::Client::builder().timeout(...)`).
14. `src-tauri/src/commands/subtitle_sources.rs`: update the `NotFound` match, pass the `User-Agent`
    into `check_subsource_status`'s probe, and surface the `reason` in the response.

**F. Frontend**

15. `src/stores/subtitleSourcesStore.ts`:
    - `testOpenSubtitlesConnection(credentials?)` → `apiInvoke("test_provider_config", { provider: "opensubtitles", apiKey, username, password })` when credentials are given, else the current call. Keep `testStatus` and `testError`.
    - New `testSubsourceConnection()` → `apiInvoke("test_provider_config", { provider: "subsource", apiKey: appStore.config?.subsource_api_key ?? null })`, with its own `subsourceTestStatus` / `subsourceTestError` refs.
    - New helper `sourceErrorHint(message: string): { hintKey: string; detail: string }` that splits
      `"<code>: <detail>"` and maps the code to an i18n key; unknown codes fall back to a generic key.
    - `setOpenSubtitlesCredentials` already calls `loadStatus()`; add `await loadStatus()` to
      `setSearchEnabled` is **not** needed. Add a `refreshStatus()` call after a successful Subsource
      key save (the Settings autosave path) so the badge updates without a reload.
16. `src/views/SettingsView.vue`, Sources section (lines 918–1011):
    - Subsource card: add a **Test** button and status spans in the card header, using the exact
      markup and classes of the provider Test button at lines 729–737 (button) and 721–728 (status
      spans). Add `data-testid="subsource-test"`.
    - OpenSubtitles card: add the same Test button next to Save/Clear, with
      `data-testid="opensubtitles-test"`. It must test the values currently in the form
      (`subtitleSourcesStore.opensubtitlesApiKey`, the username input, `osPassword`); if the password
      field is blank, test with the stored credentials.
    - Add a **(?)** button after each card title, identical in markup to the provider help button at
      lines 712–718 (`HelpCircle` icon, `text-text-muted hover:text-text-secondary`, `:title`).
      Add `data-testid="subsource-help"` and `data-testid="opensubtitles-help"`.
    - Add a new state `showSourceHelp = ref<"subsource" | "opensubtitles" | null>(null)` and a
      `sourceHelpContent(id)` returning `{ title, what, setup, security }` from the new i18n keys.
      Render `<SetupInstructions v-if="showSourceHelp === 'subsource'" v-bind="sourceHelpContent('subsource')" @close="showSourceHelp = null" />` inside the Subsource card, and the same for
      OpenSubtitles. Do **not** reuse `showSetupFor`; it is typed to `ProviderId`.
    - **Keep the section order.** The existing test picks the *first* button whose text includes
      "Test" and expects the TMDB provider button, so no "Test" button may appear before the
      Providers section in the DOM.
17. `src/components/AutoTranslateWizard.vue`: when `searchOnlineSubtitle` returns `status:
    "not_found"` with a `reason`, set `job.message` to that reason instead of the generic
    "No subtitle track found" text.
18. `src/api/schemas.ts`: extend the `search_online_subtitle` schema (lines 215–224) with an optional
    `reason: z.string().optional()` on the not-found branch.

**G. i18n** — add to both files:

| Key | EN | AR |
|---|---|---|
| `settings.sourceHelp.subsource.title` | About Subsource | عن Subsource |
| `settings.sourceHelp.subsource.what` | Subsource is a subtitle search service. SubForge uses it to find an existing subtitle before spending time translating. | Subsource خدمة للبحث عن الترجمات. يستخدمها SubForge لإيجاد ترجمة جاهزة قبل قضاء الوقت في الترجمة. |
| `settings.sourceHelp.subsource.setup` | 1. Create an account at https://subsource.net.\n2. Copy your API key from your account settings.\n3. Paste it here and press Test. | 1. أنشئ حساباً على https://subsource.net.\n2. انسخ مفتاح API من إعدادات حسابك.\n3. ألصقه هنا واضغط اختبار. |
| `settings.sourceHelp.subsource.security` | Cloud service — the file name and language you search for are sent to Subsource over HTTPS. Your key is stored in your system keyring. | خدمة سحابية — يُرسل اسم الملف واللغة المطلوبة إلى Subsource عبر HTTPS. يُحفظ مفتاحك في حلقة مفاتيح النظام. |
| `settings.sourceHelp.opensubtitles.title` | About OpenSubtitles.com | عن OpenSubtitles.com |
| `settings.sourceHelp.opensubtitles.what` | OpenSubtitles.com matches subtitles by file hash, so the timing fits your exact release. Without it SubForge falls back to a title search, which can be out of sync. | يطابق OpenSubtitles.com الترجمات عبر بصمة الملف، فيكون التوقيت مطابقاً لنسختك بالضبط. بدونه يلجأ SubForge إلى البحث بالعنوان، وقد يكون التوقيت غير متطابق. |
| `settings.sourceHelp.opensubtitles.setup` | 1. Register a free account at https://www.opensubtitles.com.\n2. Open your profile → API and create a key.\n3. Enter the API key, your username and your password, then press Save.\nAll three fields are required. | 1. سجّل حساباً مجانياً على https://www.opensubtitles.com.\n2. افتح ملفك الشخصي ← API وأنشئ مفتاحاً.\n3. أدخل مفتاح API واسم المستخدم وكلمة المرور، ثم اضغط حفظ.\nالحقول الثلاثة كلها مطلوبة. |
| `settings.sourceHelp.opensubtitles.security` | Cloud service — the file hash, title and language are sent over HTTPS. The key, username and password are stored in your system keyring and are never written to the config file. | خدمة سحابية — تُرسل بصمة الملف والعنوان واللغة عبر HTTPS. يُحفظ المفتاح واسم المستخدم وكلمة المرور في حلقة مفاتيح النظام ولا تُكتب في ملف الإعدادات. |
| `settings.sourceHelp.limits` | Free accounts have daily request and download limits. When you hit one, SubForge shows the message the provider returned. | للحسابات المجانية حدود يومية للطلبات والتنزيلات. عند تجاوزها يعرض SubForge الرسالة التي أرسلها المزوّد. |
| `settings.sourceErrors.invalid_key` | The API key was rejected. | تم رفض مفتاح API. |
| `settings.sourceErrors.invalid_credentials` | The username or password was rejected. | تم رفض اسم المستخدم أو كلمة المرور. |
| `settings.sourceErrors.bad_request` | The provider rejected the request. | رفض المزوّد الطلب. |
| `settings.sourceErrors.rate_limited` | Too many requests — wait a few minutes and try again. | طلبات كثيرة جداً — انتظر بضع دقائق ثم أعد المحاولة. |
| `settings.sourceErrors.unreachable` | Could not reach the provider. Check your connection. | تعذّر الوصول إلى المزوّد. تحقق من اتصالك. |
| `settings.sourceErrors.server_error` | The provider returned an error. | أعاد المزوّد خطأً. |
| `settings.sourceErrors.not_configured` | Nothing is configured yet. | لا يوجد إعداد بعد. |
| `settings.sourceErrors.generic` | The request failed. | فشل الطلب. |

Append the limits line to both `setup` texts is **not** needed; render `settings.sourceHelp.limits`
as a fourth line under each help panel.

### Edge cases

- The login body must stay JSON `{"username":…,"password":…}`; only headers and error handling change.
- A blank password in the form means "keep the stored one" everywhere else in the app, so the Test
  button must fall back to stored credentials rather than sending an empty password.
- `SourceError::NotFound` is still returned by `extract_srt_from_zip` when a zip has no `.srt`; do
  not turn that into a `reason` string.
- `error_from_response` must not panic on a non-UTF-8 body or on JSON that is not an object.
- Do not add a timeout to the shared search client in `lib.rs` (it would change orchestration
  tests); timeouts belong on the two new test probes only.

### Acceptance criteria

1. With a wrong API key, Settings shows a specific hint plus the provider's own message — never
   `unauthorized: HTTP 400 Bad Request` alone.
2. With correct credentials, Test reports **Connected** for both OpenSubtitles.com and Subsource.
3. With the network blocked, Test reports the "could not reach" hint within 15 seconds.
4. Both source cards have a (?) button that opens a help panel with the four lines, in English and
   in Arabic.
5. New Rust tests cover: 400 with a JSON error body → `BadRequest` carrying the body's message; 403 →
   `Forbidden`; 500 → `Server`; `api_root_from_login` for a bare host and for a full URL; a Subsource
   request carrying the `User-Agent` header. Existing tests still pass.
6. `SettingsSources.test.ts` keeps all five existing cases; appended cases assert that the two new
   Test buttons call `test_provider_config` with the right provider and typed key.
7. The full verification block in §0.3 passes, including the three cargo suites, and
   `git status --short src-tauri/Cargo.toml src-tauri/Cargo.lock` prints nothing.

### Commit

`fix(sources): surface real provider errors and add test and help for both sources`

---

## Task 3 — Editor fixes

**Goal.** Icon-only toolbar with shortcut tooltips, a timeline that follows the pointer, snapping on
move and resize with a modifier to bypass it, removable and undoable markers, undo/redo that covers
every editor action, and a configurable double-click lead-in.

### Files

| File | Change |
|---|---|
| `src/utils/shortcuts.ts` | **new** — the shortcut registry (task 6 extends it) |
| `src/utils/shortcuts.test.ts` | **new** |
| `src/components/editor/EditorToolbar.vue` | icon-only bar, tooltips from the registry |
| `src/components/editor/EditorToolbar.test.ts` | update the lookups this task invalidates |
| `src/components/editor/Timeline.vue` | drag maths, snapping, marker removal, `seekLeadMs` prop |
| `src/components/editor/Timeline.test.ts` | append new cases |
| `src/components/editor/WaveformTimeline.vue` | same drag fix and `seekLeadMs` prop |
| `src/views/EditorView.vue` | registry-driven key handling, batched actions, marker delete, pass the lead-in |
| `src/views/EditorView.test.ts` | append a key-dispatch case |
| `src/stores/editorStore.ts` | markers and chapters in history, batched actions, merge, no-op guard |
| `src/stores/editorStore.test.ts` | update the marker-history case, append new ones |
| `src/views/SettingsView.vue` | the double-click lead-in setting |
| `src/stores/appStore.ts` | mirror the new config field |
| `src-tauri/src/config.rs` | `editor_seek_lead_ms` with a default |
| `src/i18n/en.json`, `src/i18n/ar.json` | new keys |

### Steps

**A. Shortcut registry (`src/utils/shortcuts.ts`) — do this first**

1. Create the registry with these exports:
   ```ts
   export type ShortcutGroup = "general" | "editor" | "timeline" | "video";
   export interface ShortcutDef { id: string; group: ShortcutGroup; labelKey: string; defaultBinding: string; }
   export const SHORTCUTS: ShortcutDef[];
   export function bindingFromEvent(event: KeyboardEvent): string | null;
   export function matchesBinding(event: KeyboardEvent, binding: string): boolean;
   export function resolveBindings(overrides: Record<string, string>): Map<string, string>;
   export function findConflicts(bindings: Map<string, string>): Array<[string, string]>;
   ```
2. Binding format: modifiers in the fixed order `Ctrl`, `Alt`, `Shift`, then the key. `Ctrl` covers
   both `ctrlKey` and `metaKey`. Keys are `event.key` lower-cased for letters and digits, and the
   literal names for everything else (`ArrowLeft`, `Delete`, `Backspace`, `Space`, `Escape`,
   `Enter`). Examples: `Ctrl+S`, `Ctrl+Shift+Z`, `Ctrl+Y`, `Ctrl+K`, `Ctrl+0`, `Alt+ArrowLeft`,
   `Shift+Delete`, `Delete`, `Space`, `V`, `C`, `N`, `M`, `J`, `K`, `L`, `T`.
   `bindingFromEvent` returns `null` for a bare modifier key (`Control`, `Shift`, `Alt`, `Meta`).
3. Seed the registry with exactly the bindings the Editor handles today (task 6 adds more):

   | id | group | default |
   |---|---|---|
   | `editor.save` | editor | `Ctrl+S` |
   | `editor.undo` | editor | `Ctrl+Z` |
   | `editor.redo` | editor | `Ctrl+Shift+Z` |
   | `editor.redoAlt` | editor | `Ctrl+Y` |
   | `editor.delete` | editor | `Delete` |
   | `editor.rippleDelete` | editor | `Shift+Delete` |
   | `timeline.select` | timeline | `V` |
   | `timeline.razor` | timeline | `C` |
   | `timeline.snapping` | timeline | `N` |
   | `timeline.splitAtPlayhead` | timeline | `Ctrl+K` |
   | `timeline.addMarker` | timeline | `M` |
   | `timeline.prevMarker` | timeline | `Alt+ArrowLeft` |
   | `timeline.nextMarker` | timeline | `Alt+ArrowRight` |
   | `timeline.zoomFit` | timeline | `Ctrl+0` |
   | `video.playPause` | video | `Space` |
   | `video.shuttleBack` | video | `J` |
   | `video.shuttleStop` | video | `K` |
   | `video.shuttleForward` | video | `L` |
   | `video.seekBack` | video | `ArrowLeft` |
   | `video.seekForward` | video | `ArrowRight` |
   | `video.seekBackFar` | video | `Shift+ArrowLeft` |
   | `video.seekForwardFar` | video | `Shift+ArrowRight` |
   | `video.volumeUp` | video | `ArrowUp` |
   | `video.volumeDown` | video | `ArrowDown` |
   | `video.toggleOverlay` | video | `T` |

   `labelKey` is `editor.*` or `video.*`; add the missing keys in step F.
4. `resolveBindings` starts from the defaults and applies overrides by id; an override equal to the
   default is dropped. `findConflicts` returns every pair of ids that share a binding.
5. Unit-test `bindingFromEvent` (modifiers, Cmd-as-Ctrl, bare modifier → null), `matchesBinding`,
   `resolveBindings` and `findConflicts`.

**B. Toolbar (`EditorToolbar.vue`)**

6. Make every button in the bar icon-only: remove the `<span class="hidden …:inline">label</span>`
   children at lines 84–173 and 284. Keep the three dropdown **triggers** (Subtitles, Audio, View)
   and every dropdown **menu item** with their text — those are menus, not toolbar buttons.
7. Give every bar button `:title` and `:aria-label` built from the registry:
   `tooltip(id)` = `t(labelKey) + " (" + binding + ")"`, e.g. `Split at playhead (Ctrl+K)`. Add
   `data-testid="tool-<id>"` to each, e.g. `tool-timeline.splitAtPlayhead`. Buttons that have no
   registry entry yet (add cue, start at playhead, end at playhead, open video, open subtitle, merge)
   get a title with the name alone; task 6 adds entries for the first three.
8. Group the bar with `<span class="mx-1 h-5 w-px bg-border" />` separators into: file
   (open video, open subtitle, save) · history (undo, redo) · cue editing (add, delete, start at
   playhead, end at playhead) · timeline tools (select, razor, snapping, split, ripple delete, add
   marker). Keep the right-hand group (menus + merge) where it is.
9. Update `EditorToolbar.test.ts`: every lookup that used button **text** for a bar button must use
   `[data-testid="tool-…"]`; the delete button lookup (`text === "" && !title`) must become
   `[data-testid="tool-editor.delete"]`. Keep every emitted-payload assertion and the
   `aria-pressed` assertions, and keep the menu-item text lookups ("Auto Sync", "Clean credits &
   ads", "Glossary", "Translate", "Speech to Text", "Subtitles", "Classic").

**C. Timeline drag (`Timeline.vue`, and the same fix in `WaveformTimeline.vue`)**

10. The bug: `onDragMove` (lines 339–396) computes `delta = ms - drag.value.originMs` from the
    pointer-down position, but lines 394–395 overwrite `drag.value.startMs/endMs` with the preview
    on every move, so the next move adds the whole delta again and the clip runs away.
    Fix by keeping the grab point and the original cue times immutable and deriving everything from
    them:
    ```ts
    const drag = ref<{ id: string; mode: "move"|"start"|"end";
                       originClientX: number; startMs: number; endMs: number } | null>(null);
    // onCueDown: originClientX = event.clientX, startMs/endMs = cue.startMs/cue.endMs
    // onDragMove:
    const deltaMs = ((event.clientX - drag.value.originClientX) / Math.max(0.1, props.zoom)) * 1000;
    ```
    Using a **pixel** delta removes every dependence on `viewStart` and on `contentMs` clamping, so
    a viewport change mid-drag can no longer shift the result. Never mutate `drag.value.startMs` or
    `drag.value.endMs`; keep a separate local preview (`previewStartMs`, `previewEndMs`) and read it
    in `cueStyle`.
11. Suppress auto-scroll during a drag: in the watcher at lines 532–538 skip `revealPlayhead()` when
    `drag.value !== null`.
12. Apply the same snapping rules to move, start-edge and end-edge drags (they already run; keep
    them), using the corrected preview. Keep `Alt` as the modifier that disables snapping for the
    current gesture, keep the 8 px threshold, keep the pink guide. Extend `snapCandidates` to
    include `props.currentMs`, every other cue's start and end, chapters and markers (already the
    case) — do not add the dragged cue itself.
13. Clamp **after** snapping: start edge `0 <= start <= end - MIN_CLIP_MS`, end edge
    `start + MIN_CLIP_MS <= end <= durationMs`, with `MIN_CLIP_MS = 50`. Emit `update-cue` once on
    pointer-up with the final preview.
14. Markers: add `@contextmenu.prevent="emit('remove-marker', marker.id)"` to the marker flag
    (line 597) and a `remove-marker` emit. Keep the existing click-to-seek and the `@dblclick.stop`.
15. Double-click: replace the literal `2000` at line 415 with a `seekLeadMs` prop (default `500`),
    `emit("seek", Math.max(0, cue.startMs - props.seekLeadMs))`. Do the same at
    `WaveformTimeline.vue:238`.

**D. Store history (`editorStore.ts`)**

16. Extend the snapshot: `interface Snapshot { cues: EditorCue[]; selectedId: string | null;
    markers: EditorMarker[]; chapters: EditorChapter[]; }` and include both in `snapshot()` and
    `restore()`.
17. Make these actions push exactly one history entry before mutating: `addMarker`, `updateMarker`,
    `removeMarker`, `clearMarkers`, `convertMarkerToChapter`, `addChapter`, `updateChapter`,
    `removeChapter`, `renameChapter`, `replaceChapters`. `select`, `setCurrent`, `fitZoom` and the
    load/save actions still do not.
18. Add batched actions so a multi-cue operation is one undo step:
    `deleteCues(ids: string[])`, `shiftCues(ids: string[], ms: number)`,
    `setCuesEdgeFromPlayhead(ids: string[], edge: "start" | "end")`,
    `applyCleanEdits(edits: Array<{ id: string; text: string | null }>)`,
    `retimeAndOffset(fromFps: number | null, toFps: number | null, ms: number)`, and
    `mergeWithNext(id: string)` (merges the cue with the next one by start time: end = next end,
    text = first + `\N` + second). Each pushes history once and returns early when it would change
    nothing.
19. `editCue` must not push history when the patch changes nothing (compare the clamped values with
    the current ones first).
20. `undo`/`redo` keep their shape; the redo push must respect the 100-entry cap.

**E. EditorView wiring**

21. Replace the `else if` chain in `onKeydown` (lines 1042–1106) with a registry dispatch. Keep the
    three early returns (Ctrl/Cmd+S before the guards, Escape for theater, Escape for a modal) and
    the `if (typing || modal.value) return;` guard exactly as they are. After the guard:
    ```ts
    const binding = bindingFromEvent(event);
    const action = binding ? actionByBinding.get(binding) : undefined;
    if (!action) return;
    event.preventDefault();
    ACTIONS[action]?.();
    ```
    `actionByBinding` is a computed map from the resolved bindings (defaults only until task 6 adds
    overrides). `ACTIONS` maps every registry id to the existing handler; ids added in step A.3
    without a binding are simply absent from the map.
22. Use the batched store actions: `deleteSelected` → `editor.deleteCues(ids)`, `shiftSelected` →
    `editor.shiftCues(ids, ms)`, `setSelectedEdge` → `editor.setCuesEdgeFromPlayhead(ids, edge)`,
    `applyClean` → `editor.applyCleanEdits(edits)` (descending by cue index), `applySync` →
    `editor.retimeAndOffset(...)`. After each, clear `selectedRows` / `selectionAnchor` / `rowMenu`
    as today.
23. Marker deletion: handle the Timeline's `remove-marker` (`editor.removeMarker(id)`), and add a
    keyboard path — `Delete` while a marker is within 500 ms of the playhead and no cue row is
    selected removes that marker instead of deleting a cue. Add a store helper
    `removeMarkerNear(timeMs, toleranceMs)`.
24. Pass `:seek-lead-ms="appStore.config?.editor_seek_lead_ms ?? 500"` to `<Timeline>` and
    `<WaveformTimeline>`.

**F. Settings and config**

25. `src-tauri/src/config.rs`: add
    ```rust
    #[serde(default = "default_editor_seek_lead_ms")]
    pub editor_seek_lead_ms: u32,
    ```
    with `fn default_editor_seek_lead_ms() -> u32 { 500 }`, and the same value in `impl Default`.
    Do not add it to `secret_slots()`.
26. `src/stores/appStore.ts`: add `editor_seek_lead_ms?: number` to the `AppConfig` interface.
27. `src/views/SettingsView.vue`, General section: add a row in the Appearance card (or a new card
    directly under it) with a `<select>` bound to `appStore.config.editor_seek_lead_ms` and three
    options — 250, 500, 1000 — saving through `appStore.saveConfig()`. Label and hint from the new
    i18n keys.
28. i18n keys (both files):

   | Key | EN | AR |
   |---|---|---|
   | `editor.seekLead` | Double-click lead-in | التقديم عند النقر المزدوج |
   | `editor.seekLeadDesc` | How far before a subtitle the player jumps when you double-click it. | كم يسبق المشغّل بداية الترجمة عند النقر المزدوج عليها. |
   | `editor.seekLead250` | 0.25 seconds | 0.25 ثانية |
   | `editor.seekLead500` | 0.5 seconds | 0.5 ثانية |
   | `editor.seekLead1000` | 1 second | ثانية واحدة |
   | `editor.removeMarker` | Remove marker | إزالة العلامة |
   | `editor.mergeWithNext` | Merge with next | دمج مع التالي |

**G. Tests**

29. `editorStore.test.ts`: **change** the case "manages session markers without touching the undo
    stack" (lines 222–246) — markers must now push history. Replace it with cases asserting: adding
    a marker makes `canUndo` true and undo removes it; removing a marker is undoable; converting a
    marker to a chapter and undoing restores the marker and removes the chapter; each batched action
    produces exactly one undo entry; `editCue` with an unchanged patch adds no entry; `mergeWithNext`
    is one entry and undo restores both cues.
30. `Timeline.test.ts`: append a case that fires **three** `pointermove` events and asserts the
    final `update-cue` equals the result of a single move to the same final position (this is the
    regression test for the runaway drag); a case for the 50 ms minimum clip; a case that Alt
    disables snapping while resizing; a case that a marker context-menu emits `remove-marker`.
31. `EditorView.test.ts`: append a case that dispatches `keydown` events for `Ctrl+Z` and `Ctrl+K`
    with the store seeded and asserts the store changed — the existing smoke test must keep
    passing with no console warnings.
32. `EditorToolbar.test.ts`: updated per step 9.

### Edge cases

- A drag that starts on a clip and ends outside the timeline must still commit once and must not
  seek.
- Snapping must never move the **opposite** edge of the clip while resizing.
- Undo after a batched delete restores every cue and the previous selection.
- Markers are session-only: they are still never written to the subtitle file and never affect
  `dirty`.
- Ctrl+Z while typing in a cue textarea must keep the browser's native text undo — the `typing`
  guard stays.
- The registry must treat Cmd as Ctrl so macOS keeps working.

### Acceptance criteria

1. Dragging a clip or an edge follows the pointer exactly, at any zoom, including three or more
   moves in one gesture and a viewport scroll mid-drag.
2. With snapping on, a moved or resized clip lands exactly on the playhead, a neighbouring edge, a
   chapter or a marker; holding Alt bypasses it.
3. A marker can be removed from the timeline (right-click) and from the panel, and both add and
   remove are undoable and redoable.
4. Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y work when focus is not in a text field; every editor action
   (text edit, move, resize, split, merge, delete, clean, sync, markers, chapters) is one undo step.
5. Double-clicking a clip seeks 0.5 s before it by default, and the Settings value changes it; a
   lead-in never seeks below 0.
6. Every toolbar button is icon-only with a tooltip naming the action and its shortcut.
7. All 220 existing tests pass except the ones this task deliberately rewrites, and the full
   verification block in §0.3 passes.

### Commit

`fix(editor): pointer-accurate timeline, undoable markers and a shortcut registry`

---

## Task 4 — Batch Operations: Ollama translation

**Goal.** An Ollama model selector beside the Provider control, and batch progress that survives
closing the dialog.

### Files

| File | Change |
|---|---|
| `src/components/AutoTranslateWizard.vue` | Ollama panel; read progress from the new store |
| `src/stores/batchJobsStore.ts` | **new** — the pipeline loop, progress state and listeners |
| `src/stores/batchJobsStore.test.ts` | **new** |
| `src/components/BatchJobsPanel.vue` | **new** — the persistent panel |
| `src/components/BatchJobsPanel.test.ts` | **new** |
| `src/components/AppSidebar.vue` | a jobs button in the footer |
| `src/App.vue` | mount the panel once |
| `src/components/AutoTranslateWizard.test.ts` | **new** |
| `src/stores/translateStore.ts` | persist the selected Ollama model |
| `src/stores/appStore.ts` | mirror `ollama_model` |
| `src-tauri/src/config.rs` | `ollama_model` with a default |
| `src/i18n/en.json`, `src/i18n/ar.json` | new keys |

### Steps

**A. Persist the Ollama model**

1. `src-tauri/src/config.rs`: add `#[serde(default)] pub ollama_model: Option<String>` and
   `ollama_model: None` in `impl Default`. Not a secret.
2. `src/stores/appStore.ts`: add `ollama_model?: string` to `AppConfig`.
3. `src/stores/translateStore.ts`: in the hydrate watcher (lines 165–184) set
   `selectedOllamaModel.value = cfg.ollama_model ?? ""`; in the persist watcher (186–215) write
   `appStore.config.ollama_model = selectedOllamaModel.value || undefined` next to the existing
   `ollama_base_url` write. Keep `detectOllama()`'s "first model if none selected" behaviour.

**B. Ollama model selector**

4. In `AutoTranslateWizard.vue`, in the row that holds the Provider `<select>` (lines 552–563), add
   a second grid cell in the **same row**, to the right of the Provider select, visible only when
   `provider === 'ollama'`:
   - a label `t("translate.modelLabel")`;
   - `<select v-model="translateStore.selectedOllamaModel" data-testid="batch-ollama-model">` with
     `<option v-for="m in translateStore.ollamaModels" :key="m" :value="m">{{ m }}</option>`;
   - a refresh button with `RefreshCw` (spinning while `translateStore.ollamaDetecting`) that calls
     `translateStore.detectOllama()`, `data-testid="batch-ollama-refresh"`, `:title="t('translate.autoDetect')"`;
   - three mutually exclusive hints under it: detecting (`translate.detectingModels`), no models
     (`translate.noModels`), and not running (new key `autoTranslate.ollamaDown`).
   Copy the markup shape from the Gemini panel (lines 636–672) and from
   `TranslateView.vue:388-421`.
5. Always list Ollama in `providerOptions` (lines 130–143) so the user can select it and see why it
   is unavailable. When `probed && !ollamaAvailable`, set a new computed
   `ollamaUnavailable = provider === 'ollama' && !ollamaAvailable` and add it to the Start button's
   disabled condition and to `missingApiKey`'s message path.
6. `startPipeline` already sends `request.model = translateStore.selectedOllamaModel || null`
   (line 469). Do not change the request shape.

**C. Progress outside the dialog**

7. Create `src/stores/batchJobsStore.ts` with Pinia:
   ```ts
   export type BatchStage = "queued" | "searching" | "extracting" | "translating" | "merging"
                          | "done" | "error" | "cancelled" | "skipped";
   export interface BatchJob { id: string; path: string; name: string; lang: string;
     jobId?: string; stage: BatchStage; progress: number; message?: string; paused: boolean;
     needsTranscription?: boolean; params: BatchJobParams; }
   export interface BatchJobParams { provider: EngineType; sourceLang: string; targetLang: string;
     autoMerge: boolean; setDefaultSubtitle: boolean; trackId?: number; }
   ```
   State: `jobs`, `running` (any job not in a terminal stage), `overallProgress` (mean of
   per-job progress), `panelOpen`. Actions: `start(params, files)`, `retry(id)`, `cancel(id)`,
   `cancelAll()`, `togglePause(id)`, `clearFinished()`, `setPanelOpen(v)`, plus the internal
   `ensureListeners()` that registers `job-progress` and `job-completed` **once** per store
   instance and updates jobs by `job_id`.
8. Move the pipeline loop out of `AutoTranslateWizard.vue:340-504` into
   `batchJobsStore.start`. Keep the exact per-file logic: online search first when
   `subtitleSourcesStore.searchEnabled()`, `findSubtitleTrack`, `run_translation_pipeline`,
   `batchStore.registerPipelineJob`, fatal-error skip of the remaining jobs. Keep calling
   `batchStore.upsertExternalSub` so the External Subs column keeps working.
9. `retry(id)` re-runs one job with its stored `params`; `cancel`/`togglePause` use the
   `useJobQueue` helpers with `job.jobId`. Never cancel a job that has not started.
10. `AutoTranslateWizard.vue` becomes a thin view: it reads `batchJobsStore.jobs`, `running` and
    `overallProgress`, calls `start` on Start, and `close()` only emits `close` — it must no longer
    clear `fileJobs`, unsubscribe listeners or reset progress. Remove the now-unused local refs and
    the `unlisten*` handles. Add `onUnmounted` cleanup **only** for anything the component itself
    still registers (nothing, if step 8 is complete).
11. Create `src/components/BatchJobsPanel.vue`: a floating panel (bottom-right, `z-40`) with an
    overall progress bar, a list of jobs (name, stage label from `autoTranslate.stage.*`, per-job
    bar, message, pause/resume/cancel/retry buttons), a "Cancel all" button and a "Clear finished"
    button. It renders nothing when there are no jobs and the panel is closed.
12. `src/components/AppSidebar.vue`: add a footer button above the collapse button showing a
    spinner and the active-job count when `batchJobsStore.running`, otherwise hidden; clicking it
    toggles `panelOpen`. Add `data-testid="batch-jobs-button"`.
13. `src/App.vue`: mount `<BatchJobsPanel />` next to the other global components (lines 130–136) so
    it survives view switches.

**D. i18n** — add to both files:

| Key | EN | AR |
|---|---|---|
| `autoTranslate.ollamaDown` | Ollama is not running at {host}. Start it and press refresh. | Ollama لا يعمل على {host}. شغّله ثم اضغط تحديث. |
| `batchJobs.title` | Batch jobs | المهام الجماعية |
| `batchJobs.overall` | Overall progress | التقدّم الإجمالي |
| `batchJobs.cancelAll` | Cancel all | إلغاء الكل |
| `batchJobs.clearFinished` | Clear finished | مسح المكتملة |
| `batchJobs.retry` | Retry | إعادة المحاولة |
| `batchJobs.open` | Batch jobs | المهام الجماعية |
| `batchJobs.none` | No batch jobs yet. | لا توجد مهام جماعية بعد. |
| `batchJobs.activeCount` | {count} running | {count} قيد التنفيذ |

### Edge cases

- Closing the dialog while jobs run must not stop them and must not lose their progress.
- Leaving the Batch view must not stop them either; the store is app-scoped.
- Listeners must be registered once; a second `start` must not double-subscribe.
- A job with no `jobId` yet cannot be paused or cancelled — hide those buttons.
- When the panel is closed and a job finishes or fails, the sidebar button must still show the
  count until the user clears finished jobs.
- `retry` on a job that failed because the file has no subtitle track must keep
  `needsTranscription` and the "Open in Speech to Text" action.
- Do not break `batchStore`'s public API: `batchStore.test.ts` must keep passing unchanged.

### Acceptance criteria

1. With Ollama running, choosing Ollama shows a model list next to Provider, defaults to the model
   saved in Settings, refreshes on demand, and the chosen model is the one sent to
   `run_translation_pipeline`.
2. With Ollama stopped, the panel says so with the host, and Start is disabled.
3. After Start, closing the dialog leaves the jobs running; the sidebar button shows the count; the
   panel reopens from anywhere and shows per-file and overall progress, status, errors, and working
   cancel, pause, resume and retry.
4. `AutoTranslateWizard.test.ts` covers the model list, the refresh call and the down message;
   `batchJobsStore.test.ts` covers listener registration once, progress updates, completion,
   retry and cancel; `BatchJobsPanel.test.ts` covers rendering and the emitted actions.
5. The full verification block in §0.3 passes.

### Commit

`feat(batch): ollama model picker and persistent batch jobs`

---

## Task 5 — Subtitle download tools

**Goal.** Downloaded subtitles become safe and usable: correct encoding and line endings, a
mismatch warning, sync tools with a preview, and configurable cleanup of injected ads and credits.

Six independent sub-tasks, one commit each. Do them in order.

### 5.1 Download path safety

**Files:** `crates/subforge-subtitle-sources/src/opensubtitles.rs`,
`crates/subforge-subtitle-sources/src/subsource.rs`,
`crates/subforge-subtitle-sources/src/lib.rs`,
`src-tauri/src/commands/subtitle_sources.rs`, `server/src/routes/subtitle_sources.rs`,
`src/api/schemas.ts`, `src/stores/subtitleSourcesStore.ts`,
`src/components/AutoTranslateWizard.vue`, `src/i18n/{en,ar}.json`, Rust tests in the two crates.

1. Return **bytes**, not `String`, from both providers: `opensubtitles.rs:169-171` must use
   `srt_resp.bytes().await?`, and `subsource.rs:120-132` must read the zip entry as bytes
   (`file.read_to_end`) instead of `read_to_string`. `SubtitleSearchResult::Found` gains
   `#[serde(skip)] bytes: Vec<u8>` and `file_name: Option<String>` (the OpenSubtitles
   `attributes.files[].file_name`, already parsed into `SubtitleMatch`), and **loses** `text`.
   Before editing, run `grep -rn "SubtitleSearchResult::Found\|find_subtitle" src-tauri crates server`
   and update **every** consumer — the server pipeline in `server/src/pipeline/engines.rs` also
   calls this crate, so it is in scope for this sub-task even though it is not in the Files table
   above. The decode-and-normalise pipeline in step 2 runs in `src-tauri`; the server consumer only
   needs to compile and keep its behaviour (decode with `encoding::decode` where it needs text).
2. In `src-tauri/src/commands/subtitle_sources.rs`, replace the raw write with a pipeline:
   decode with `subforge_core::subtitle::encoding::decode` (BOM → UTF-8 → chardetng) and record the
   detected encoding; parse with `SubtitleDoc::parse(bytes, Some(Format::Srt))`; on success write
   `doc.to_bytes()` (always UTF-8; keep a BOM only if the source had one) and normalise line
   endings to LF; on a parse error write the original bytes and add the warning
   `"could not parse the subtitle; saved unchanged"`.
3. Add a pure helper in `subforge-core` (new file `src/subtitle/release.rs`, exported from
   `subtitle/mod.rs`):
   ```rust
   /// Heuristic: do the video and the subtitle file name agree on resolution, codec and group?
   pub fn release_mismatch(video_name: &str, subtitle_name: &str) -> Option<String>
   ```
   Compare lower-cased tokens for resolution (`2160p`, `1080p`, `720p`, `480p`), codec (`x264`,
   `x265`, `h264`, `h265`, `hevc`, `av1`) and the release group (text after the last `-` before the
   extension). Return `Some("resolution: 1080p vs 720p")`-style text for the first disagreement, or
   `None`. Unit-test it with agreeing and disagreeing pairs.
4. Replace `sync_verdict_for` with a function returning the whole `SyncCheck` and pass it through:
   the response gains `sync_issues: Vec<{kind, message}>`, `encoding: Option<String>`,
   `release_mismatch: Option<String>` and `warnings: Vec<String>` alongside the existing
   `sync_verdict`. Keep every existing field.
5. Update `src/api/schemas.ts` (lines 215–224), the store type, and
   `AutoTranslateWizard.vue:428-442` so the job message lists the warnings and offers the sync
   tools. New i18n keys:

   | Key | EN | AR |
   |---|---|---|
   | `autoTranslate.downloadWarnings` | {count} warning(s) on the downloaded subtitle | {count} تحذير(ات) على الترجمة المنزّلة |
   | `autoTranslate.releaseMismatch` | The subtitle release does not match the video: {detail} | إصدار الترجمة لا يطابق الفيديو: {detail} |
   | `autoTranslate.encodingConverted` | Converted from {encoding} to UTF-8 | تم التحويل من {encoding} إلى UTF-8 |
   | `autoTranslate.unparsed` | The subtitle could not be parsed and was saved unchanged. | تعذّرت قراءة الترجمة وحُفظت كما هي. |

**Acceptance:** a CP1256 download lands on disk as valid UTF-8 with LF endings; a deliberately
broken file is saved unchanged with a warning; the response carries encoding, sync issues and any
release mismatch; existing provider tests still pass.

**Commit:** `feat(sources): decode, normalise and report downloaded subtitles`

### 5.2 Sync tools with a preview

**Files:** `src-tauri/src/commands/subtitle.rs`, `src/components/SyncCheckPanel.vue`,
`src/components/SyncCheckPanel.test.ts` (append), `src/i18n/{en,ar}.json`.

1. Add a command that previews a shift and a frame-rate change **without writing**:
   ```rust
   #[tauri::command]
   pub async fn preview_subtitle_retime(input: String, milliseconds: i64,
       from_fps: Option<f64>, to_fps: Option<f64>) -> Result<RetimePreview, String>
   ```
   `RetimePreview { cue_count, first_start_ms, last_end_ms, first_start_after_ms, last_end_after_ms,
   samples: Vec<{ before: i64, after: i64 }> }` with up to five samples spread across the file.
   Implement it by loading the doc, applying `stretch` then `shift` to a clone, and reading the
   values. Register it in `src-tauri/src/lib.rs` beside `fix_subtitle_sync`.
2. In `SyncCheckPanel.vue`, under the existing result card, add a **Manual adjustment** block:
   a number input in milliseconds with quick buttons (−1 s, −100 ms, +100 ms, +1 s), two frame-rate
   selects built from `[23.976, 24, 25, 29.97, 30]` (reuse the `FPS_PRESETS` values from
   `SubtitleView.vue:326-329`), a **Preview** button that calls `preview_subtitle_retime` and shows
   before → after for the first and last cue plus the sample rows, and an **Apply** button that
   calls the existing `fix_subtitle_sync` with `shift_ms`, `from_fps` and `to_fps` (all already
   supported by the command). Disable Apply when nothing would change.
3. Keep the automatic check/deep-check/apply flow exactly as it is; the manual block is additive.
4. New i18n keys: `subtitle.sync.manualTitle` ("Manual adjustment" / "ضبط يدوي"),
   `subtitle.sync.offsetMs` ("Offset (ms)" / "الإزاحة (مللي ثانية)"),
   `subtitle.sync.preview` ("Preview" / "معاينة"),
   `subtitle.sync.previewResult` ("{count} cues: first {before} → {after}, last {before2} → {after2}" /
   "{count} مقطع: الأول {before} ← {after}، الأخير {before2} ← {after2}"),
   `subtitle.sync.nothingToApply` ("Nothing to apply" / "لا شيء لتطبيقه").

**Acceptance:** typing an offset and pressing Preview shows the shifted first and last cue without
touching the file; Apply writes `{stem}.synced.{ext}` (or overwrites with a `.bak` when the box is
ticked) exactly as the automatic flow does; the existing `SyncCheckPanel.test.ts` cases still pass.

**Commit:** `feat(sync): manual offset and frame-rate preview`

### 5.3 Configurable cleanup

**Files:** `crates/subforge-core/src/subtitle/clean.rs`, `crates/subforge-core/tests/clean.rs`
(append), `src-tauri/src/commands/subtitle.rs`, `src-tauri/src/editor.rs`,
`src-tauri/src/config.rs`, `src/components/CleanSubtitlePanel.vue`,
`src/components/editor/CleanDialog.vue`, `src/views/EditorView.vue`,
`src/views/SettingsView.vue`, `src/stores/appStore.ts`, `src/i18n/{en,ar}.json`.

1. `CleanOptions` gains `#[serde(default)] pub patterns: Vec<String>` (extra case-insensitive
   regexes, rule name `"custom"`) and `#[serde(default)] pub disabled_rules: Vec<String>` (rule
   names to skip: `link`, `email`, `handle`, `credit`, `custom`). `rule_for` consults
   `disabled_rules` and, after the built-ins, tries each custom pattern; an invalid regex is skipped
   silently (never panics). Extend `CREDIT_PHRASES` with `"advertise your product"`,
   `"advertise your"`, `"visit our website"`, `"watch online at"` and the Arabic
   `"Advertise your product"` equivalents already present stay. Keep every existing rule and test.
2. `clean_subtitle` (`commands/subtitle.rs:347-402`) and `editor_clean_preview`
   (`editor.rs:47-71`) accept the new options; `editor_clean_preview` takes
   `options: Option<CleanOptions>` instead of hard-coding `CleanOptions::default()`.
3. `src-tauri/src/config.rs`: `#[serde(default)] pub clean_patterns: Vec<String>` and
   `#[serde(default)] pub clean_disabled_rules: Vec<String>`; both empty in `impl Default`; not
   secrets. Mirror both in `appStore.ts`.
4. `CleanSubtitlePanel.vue` and the Editor's `openClean` pass the stored options. Add an **Undo last
   clean** button to the panel that appears when `backup_path` is set and restores the `.bak` over
   the output with a confirmation.
5. Settings → Sources section: a **Cleanup rules** card with a checkbox per built-in rule and a
   textarea (one pattern per line) for custom patterns, saved through `appStore.saveConfig()`.
6. i18n: `settings.cleanup.title` ("Cleanup rules" / "قواعد التنظيف"),
   `settings.cleanup.desc` ("Choose which injected lines the cleaner may remove, and add your own patterns." /
   "اختر أي سطور مضافة يُسمح للمنظّف بإزالتها، وأضف أنماطك الخاصة."),
   `settings.cleanup.custom` ("Custom patterns (one per line)" / "أنماط مخصصة (نمط في كل سطر)"),
   `subtitle.clean.rule_custom` ("Custom" / "مخصص"),
   `subtitle.clean.undo` ("Undo last clean" / "التراجع عن آخر تنظيف"),
   `subtitle.clean.undoConfirm` ("Restore the backup over the cleaned file?" / "استعادة النسخة الاحتياطية فوق الملف المنظَّف؟").

**Acceptance:** a custom pattern removes a line the built-ins miss; a disabled rule keeps its lines;
an invalid regex does not break the scan; the preview still lists exactly what would be removed and
the per-row keep checkboxes still work; undo restores the original bytes.

**Commit:** `feat(clean): configurable cleanup patterns with undo`

### 5.4 Encoding and format report

**Files:** `src-tauri/src/editor.rs`, `src/views/EditorView.vue`,
`src/views/SubtitleView.vue`, `src/i18n/{en,ar}.json`.

1. `editor_load_subtitle` must fill the existing `warnings: Vec<String>` (currently always empty at
   `editor.rs:635`) with: the detected encoding when it is not UTF-8, a BOM notice, CRLF line
   endings, and any parse tolerance it had to apply. Never fail the load because of a warning.
2. Show the warnings in the Editor's error strip area as an info row, and in the Subtitles page
   after a load, with `select-text` so they can be copied.
3. New i18n keys: `editor.loadWarnings` ("{count} note(s) about this file" / "{count} ملاحظة حول هذا الملف"),
   `editor.warningEncoding` ("Decoded from {encoding}" / "تم فك التشفير من {encoding}"),
   `editor.warningBom` ("The file starts with a byte-order mark" / "يبدأ الملف بعلامة ترتيب البايت"),
   `editor.warningCrlf` ("Windows line endings were normalised" / "تم توحيد نهايات الأسطر من ويندوز").

**Acceptance:** opening a CP1256 file shows "Decoded from windows-1256" and the text renders
correctly; opening a CRLF file shows the line-ending note; a clean UTF-8 file shows nothing.

**Commit:** `feat(editor): report encoding and format notes on load`

### 5.5 Mismatch warning in the UI

**Files:** `src/components/AutoTranslateWizard.vue`, `src/components/SyncCheckPanel.vue`,
`src/i18n/{en,ar}.json`.

1. When a downloaded subtitle has `sync_verdict` other than `good`, or any `sync_issues`, or a
   `release_mismatch`, show a warning row in the wizard job card with the verdict label
   (`subtitle.sync.verdict_*`), the issue messages, and a button **Open sync tools** that navigates
   to the Subtitles page, Sync tab, with the subtitle and video pre-filled.
2. Reuse the existing `subtitle.sync.*` keys; add `autoTranslate.openSyncTools`
   ("Open sync tools" / "افتح أدوات المزامنة").

**Acceptance:** a deliberately offset download shows the warning and the button opens the Sync tab
with both paths filled in.

**Commit:** `feat(sources): warn about mismatched downloads`

### 5.6 Optional extras — implement only if the owner asks

Clearly optional; do **not** implement as part of 5.1–5.5.

- Hearing-impaired tag removal (`[SDH]`, `{\an8}`-only cues, leading `- ` speaker dashes), behind a
  separate toggle, never applied silently.
- Duplicate and empty cue cleanup.
- Ranking OpenSubtitles results by release match instead of taking the first file.
- A preview of the first cues before saving a download.

---

## Task 6 — Keyboard shortcuts settings

**Goal.** A Shortcuts section in Settings listing every shortcut, rebindable, with conflict
detection and reset, persisted in the config, and the Editor reading its bindings from the same
registry.

### Files

| File | Change |
|---|---|
| `src/utils/shortcuts.ts` | extend the registry with groups, labels and the new actions |
| `src/utils/shortcuts.test.ts` | extend |
| `src/views/SettingsView.vue` | new `shortcuts` section |
| `src/views/SettingsShortcuts.test.ts` | **new** |
| `src/views/EditorView.vue` | read overrides, add the new actions |
| `src/stores/editorStore.ts` | `nudgeCue`, `mergeWithNext` already added in task 3 |
| `src/stores/appStore.ts` | mirror `shortcuts` |
| `src-tauri/src/config.rs` | `shortcuts` map with a default |
| `src/i18n/en.json`, `src/i18n/ar.json` | `settings.shortcuts.*` and `editor.*` labels |

### Steps

1. Extend `SHORTCUTS` with a `group` label and add the new actions, all with **unbound** defaults
   except where noted:

   | id | group | default |
   |---|---|---|
   | `editor.addCue` | editor | `Ctrl+Enter` |
   | `editor.nudgeBack` | editor | `Alt+Shift+ArrowLeft` |
   | `editor.nudgeForward` | editor | `Alt+Shift+ArrowRight` |
   | `editor.setStartAtPlayhead` | editor | `[` |
   | `editor.setEndAtPlayhead` | editor | `]` |
   | `editor.mergeWithNext` | editor | `Ctrl+M` |
   | `editor.prevCue` | editor | `PageUp` |
   | `editor.nextCue` | editor | `PageDown` |
   | `editor.findReplace` | editor | `Ctrl+F` |
   | `timeline.zoomIn` | timeline | `Ctrl+=` |
   | `timeline.zoomOut` | timeline | `Ctrl+-` |
   | `general.openSettings` | general | `Ctrl+,` |

   `editor.delete` already exists from task 3 — do not add a second delete entry.
   `editor.findReplace` is **optional**: it needs a find/replace dialog in the Editor. If you do not
   implement the dialog, leave the entry out of the registry rather than binding a shortcut that
   does nothing.
2. `src-tauri/src/config.rs`:
   ```rust
   #[serde(default)]
   pub shortcuts: std::collections::BTreeMap<String, String>,
   ```
   empty in `impl Default`, not a secret. Mirror as `shortcuts?: Record<string, string>` in
   `appStore.ts`.
3. Settings: add `"shortcuts"` to `SettingsSection` and `{ id: "shortcuts", labelKey:
   "settings.sections.shortcuts" }` to `sectionItems`, after `tools`. The section renders one card
   per group (General, Editor, Timeline, Video playback). Each row: the action label, a button
   showing the current binding, and a per-row **Reset** button. Clicking the binding button enters
   recording mode: the next `keydown` becomes the binding (Escape cancels, a bare modifier is
   ignored). Conflicts are shown inline in `text-error` naming the other action. A **Reset all**
   button restores every default. Changes save through `appStore.saveConfig()`.
4. `EditorView.vue`: build `actionByBinding` from `resolveBindings(appStore.config?.shortcuts ??
   {})` instead of the defaults, and implement the new actions:
   - `editor.prevCue` / `editor.nextCue`: select the previous/next cue by start time and seek to its
     start minus the lead-in.
   - `editor.nudgeBack` / `editor.nudgeForward`: `editor.shiftCues([selectedId], ∓100)`.
   - `editor.setStartAtPlayhead` / `editor.setEndAtPlayhead`: the existing `setFromPlayhead`.
   - `editor.mergeWithNext`: `editor.mergeWithNext(selectedId)`.
   - `timeline.zoomIn` / `timeline.zoomOut`: the existing zoom buttons' maths.
   - `general.openSettings`: `appStore.navigate("settings")`.
5. i18n (both files): `settings.sections.shortcuts` ("Shortcuts" / "الاختصارات"),
   `settings.shortcuts.title` ("Keyboard shortcuts" / "اختصارات لوحة المفاتيح"),
   `settings.shortcuts.desc` ("Click a shortcut, then press the new key combination." /
   "اضغط على اختصار ثم اضغط المجموعة الجديدة."),
   `settings.shortcuts.record` ("Press keys…" / "اضغط المفاتيح…"),
   `settings.shortcuts.reset` ("Reset" / "إعادة تعيين"),
   `settings.shortcuts.resetAll` ("Reset all" / "إعادة تعيين الكل"),
   `settings.shortcuts.conflict` ("Already used by {action}" / "مستخدم بالفعل لـ {action}"),
   `settings.shortcuts.group.general` ("General" / "عام"),
   `settings.shortcuts.group.editor` ("Editor" / "المحرر"),
   `settings.shortcuts.group.timeline` ("Timeline" / "الخط الزمني"),
   `settings.shortcuts.group.video` ("Video playback" / "تشغيل الفيديو"),
   plus an `editor.*` label for every new action id.

### Edge cases

- An override that duplicates another action's binding must still be saved but must show the
  conflict; the Editor uses the first id in registry order and the conflict is visible in Settings.
- Recording must ignore the key that opened recording mode.
- Clearing a binding (recording only `Backspace`?) is not supported; use Reset instead.
- A rebind must not break the Ctrl/Cmd+S early return or the Escape handling.

### Acceptance criteria

1. Settings → Shortcuts lists every shortcut grouped by area, and the Editor tooltips show the same
   bindings.
2. Rebinding a shortcut changes the Editor's behaviour after a reload, and Reset restores the
   default.
3. Two actions with the same binding show a conflict naming the other action.
4. `settings.shortcuts` round-trips through `save_config` / `load_config`.
5. The full verification block in §0.3 passes, including `cargo test --lib --locked --offline`.

### Commit

`feat(settings): rebindable keyboard shortcuts`

---

## Task 7 — System theme (lowest priority)

**Goal.** A **System** theme that follows the OS preference live, a first-launch default of System,
and a minimal custom-palette option.

### Files

| File | Change |
|---|---|
| `src/stores/appStore.ts` | `ThemeMode`, `resolvedTheme`, media listener |
| `src/stores/appStore.test.ts` | update the two theme assertions, append new ones |
| `src/App.vue` | set `data-theme` from the resolved theme |
| `src/style.css` | a `[data-theme="system"]` note is not needed; see step 3 |
| `src/views/SettingsView.vue` | three-way theme control, palette card |
| `src/components/editor/Timeline.vue`, `src/components/editor/WaveformTimeline.vue` | redraw the canvas on theme change |
| `src-tauri/src/config.rs` | `theme` default and `serde` default, `theme_palette_path` |
| `server/src/config.rs` | mirror the `theme` default |
| `src/api/schemas.ts` | no change needed (`theme` stays a string) |
| `src/i18n/en.json`, `src/i18n/ar.json` | `settings.system`, palette keys |

### Steps

1. `appStore.ts`: `export type ThemeMode = "dark" | "light" | "system";`. `theme` holds the mode
   (default `"system"`). Add:
   ```ts
   const systemPrefersLight = ref(false);
   const resolvedTheme = computed<"dark" | "light">(() =>
     theme.value === "system" ? (systemPrefersLight.value ? "light" : "dark") : theme.value);
   ```
   Register `window.matchMedia("(prefers-color-scheme: light)")` once, set the ref from `.matches`,
   and subscribe to its `change` event (use `addEventListener`, falling back to `addListener`).
   `toggleTheme` becomes `setTheme(mode: ThemeMode)`, which writes `config.theme` and saves.
2. `App.vue`: the watcher at lines 36–44 sets `document.documentElement.dataset.theme =
   appStore.resolvedTheme` (only `"dark"` or `"light"` ever reach the DOM, so `style.css` needs no
   change).
3. `src-tauri/src/config.rs`: `theme` currently has **no** `#[serde(default)]` (line 35), so an old
   config without it fails to deserialise and silently falls back to defaults. Add
   `#[serde(default = "default_theme")]` with `fn default_theme() -> String { "system".to_string() }`
   and change `impl Default` to `"system"`. Do the same in `server/src/config.rs:25,80`.
4. `SettingsView.vue`: replace the theme toggle button (lines 596–601) with a `<select>` or three
   segmented buttons for Dark / Light / System bound to `appStore.setTheme`. `resetDefaults`
   (line 273) writes `"system"` instead of `"dark"`.
5. `appStore.test.ts`: **change** the two assertions that expect `"dark"` (the fallback config and
   `store.theme`) to expect `"system"`, keep the `"light"` case, and append cases for
   `resolvedTheme` with a stubbed `matchMedia` (light, dark, and a live change event).
6. Canvas redraw: `Timeline.vue` and `WaveformTimeline.vue` read `--color-accent` and
   `--color-text-muted` inside `drawAudio` but never redraw on a theme change. Add a `theme` prop
   (the resolved theme string) passed from `EditorView`, and `watch(() => props.theme, drawAudio)`.
7. Custom palette (minimum viable, no new dependency): add
   `#[serde(default)] pub theme_palette_path: Option<String>` to `AppConfig`, a Tauri command
   `read_theme_palette()` that reads a JSON file and returns `{ background, foreground, surface,
   accent }` as `#rrggbb` strings (reject anything else), and a Settings card **Custom palette** with
   a path field, a Browse button and an enable toggle. When enabled, the frontend sets
   `--color-bg-primary`, `--color-bg-secondary`, `--color-bg-tertiary`, `--color-text-primary`,
   `--color-text-secondary`, `--color-accent` as inline styles on `document.documentElement`, and
   clears them when disabled. Support a pywal-style file by mapping `colors.background`,
   `colors.foreground` and `colors.color4` when those keys exist.
8. i18n: `settings.system` ("System" / "النظام"),
   `settings.themeDesc` rewritten ("Follow the system, or pick dark or light." /
   "اتبع النظام، أو اختر الوضع الداكن أو الفاتح."),
   `settings.palette.title` ("Custom palette" / "لوحة ألوان مخصصة"),
   `settings.palette.desc` ("Apply colours from a JSON palette file." / "تطبيق ألوان من ملف لوحة ألوان JSON."),
   `settings.palette.path` ("Palette file" / "ملف لوحة الألوان"),
   `settings.palette.enable` ("Use the custom palette" / "استخدام لوحة الألوان المخصصة"),
   `settings.palette.invalid` ("That file is not a valid palette." / "هذا الملف ليس لوحة ألوان صالحة.").

### Edge cases

- The first paint uses the store default before `load_config` resolves; with `"system"` that is the
  OS preference, so a light desktop never flashes dark for long — do not add a loading gate.
- A config written by an older version contains `"dark"` or `"light"`; both must keep working.
- `server/src/config.rs` must stay a superset-compatible subset of the desktop struct.
- Clearing the palette must remove the inline styles, not set them to empty strings.
- If `matchMedia` is unavailable (jsdom), `systemPrefersLight` stays `false` and nothing throws.

### Acceptance criteria

1. A fresh install starts in System and matches the OS; switching the OS between light and dark
   changes the app live, with no restart.
2. Choosing Dark or Light overrides the OS and persists across restarts.
3. The timeline waveform redraws in the new colours after a theme change.
4. A palette file with valid colours recolours the app; an invalid file shows the error and changes
   nothing.
5. `cargo test --lib --locked --offline` and the full frontend verification pass, and
   `Cargo.toml` / `Cargo.lock` are unmodified.

### Commit

`feat(theme): follow the system theme and support a palette file`
