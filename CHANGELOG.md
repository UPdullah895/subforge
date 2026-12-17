# Changelog

All notable changes to this project are documented here. Format based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## [0.5.0] - 2026-12-17

### Added
- Subtitle track properties panel and full track table in the editor.
- Merge presets, attachment preservation, timed splitting, pause/resume and idle start.
- GPU/NVENC, AV1 and CPU-percent controls; metadata-only edit with mkvpropedit.
- Batch video preview player, drag-and-drop videos/subtitles, per-video draft autosave.
- System notifications toggle, shortcut search and last-folder memory.

### Fixed
- Subtitle rows, long merge dialog text, checkbox alignment and resizable layout issues.
- External subtitle opt-in, embedded subtitle preview, fullscreen and Arabic rendering.
- Undo/redo capture, external-player ACL, batch rename tooltips and Hyprland accent.

## [0.4.6] - 2026-12-15

### Added
- **Unified editor workspace.** A full editing page with a local video preview, live subtitle overlay, waveform/timeline, editable cue table, embedded subtitle extraction, sidecar discovery, atomic save with `.orig` backup, undo/redo, timing offset and media information.
- **Three-track timeline.** Subtitle, video and audio tracks with separate headers, ruler, playhead, zoom, horizontal pan, cue drag/trim, double-click cue seek, chapter markers and a Timeline/Classic layout switch.
- **Fast cue editing.** Click a cue to open the Selected Cue inspector: edit its text and start/end times, nudge timing, set edges at the playhead, delete, or add a new cue. The cue table supports Shift range selection, right-click actions and pagination.
- **Subtitle tools.** Grouped language selection, embedded track extraction, Auto Sync, Clean credits/ads review, and a glossary file that can be created, edited and applied to subtitles or translation.
- **Media tools.** Speech to Text and Translate modals auto-fill the current editor video/subtitle; chapters support start/end ranges, Episode/Movie templates and embedding into MKV without re-encoding.
- **Player controls.** ±10s seek, overlay toggle, mute/volume, speed, fullscreen theater mode, keyboard shortcuts, and accurate Arabic subtitle rendering.
- **Linux video safety.** Detect missing GStreamer audio sinks instead of crashing WebKit; offer an external player fallback and declare GStreamer dependencies in Linux packages.

### Fixed
- Timeline divider now resizes only the video preview and never changes the subtitle table.
- Selecting cues no longer redraws the waveform or shifts the viewport; timeline renders only visible cues and the cue table is paginated.
- Preview fallback remuxes/transcodes when WebKit rejects a container or codec; source files are never modified.

### Notes
- Video playback on Linux needs the asset GStreamer plugin; the release bundles it, while a development run needs Tauri's cached plugin on `GST_PLUGIN_PATH`.
- The editor is desktop-only; the browser server shows an explicit notice.

## [0.4.5] - 2026-12-07

### Added
- **A Home dashboard is now the first screen.** It shows the words you translated, AI tokens (exact when the provider reports them, estimated otherwise), completed/failed/cancelled jobs, a rotating tip, recent activity, and the last five releases from this changelog.
- **Updates from inside the app.** Home checks for a signed update, shows the release notes, downloads and installs it with progress, and offers a restart. Package-managed installs (deb/rpm/AUR) open the release page instead.
- **A notification bell in the title bar.** It records an available update and translation/transcription jobs that finish, fail or are cancelled while you are on another page or the window is unfocused. Notifications persist locally, deduplicate update versions, group job bursts and expire after 30 days.

### Fixed
- **Gemini 503 "model is experiencing high demand" no longer fails the file immediately.** Transient 500/502/503/504 responses are retried three times with backoff on the same batch instead of being split into more requests; only then does the job fail with an actionable message.
- **Gemini's free-tier limits are explained in the app.** A 429 now says the tier allows 5 requests/minute and 20/day for that model, instead of a generic rate-limit error. The per-request batch is larger (80 cues), so a normal episode needs fewer requests.
- **Gemini setup links are clickable.** The API-key page is rendered as an underlined link with an external-link icon in Settings, the translation page and the setup instructions, and opens the system browser; it is no longer text you have to copy.
- **Clearing notifications no longer opens a native confirmation dialog.** One click clears the list.
- **The engine-picker grid no longer nests a button inside a button.** The help button is now inside an accessible `div role="button"` with keyboard support, removing the Vue/HTML validation warning.

### Notes
- Statistics are local to this installation, start at zero on the first job, and never leave the machine. There is no account, telemetry or cloud sync.
- Free-tier AI engines may use prompts to improve their services; do not send confidential subtitles to them.

## [0.4.4] - 2026-12-07

### Fixed
- **Windows: OpenCode CLI translations failed with `exit code 1: no error output`.** The multi-line JSON prompt was passed as a command-line argument to the `opencode.cmd` shim, which `cmd.exe` truncates at the first newline and mangles around quotes/percent signs; the CLI then exited 1 without printing to stderr. The prompt now goes over **stdin**, which is byte-exact on every platform and avoids the Windows command-line limit.
- CLI failures now include **stdout**, where OpenCode prints its errors as JSON events; when both streams are empty the message tells the user to run `opencode auth login`, and a new `opencode_cli_failed` job error is localized in Arabic/English.
- The CLI search now covers npm, pnpm, bun and the official installer under `USERPROFILE`, `APPDATA` and `LOCALAPPDATA`, so a GUI process that does not inherit the shell PATH still finds `opencode`.
- A transient `ETXTBSY`/Windows sharing violation while a package manager replaces the CLI is retried instead of failing the batch.

## [0.4.3] - 2026-12-06

### Fixed
- **Windows opened a console window for every OpenCode CLI batch.** The CLI is a `.cmd` shim, so each spawn created a black cmd window (dozens per episode). The child is now started with `CREATE_NO_WINDOW`, and the CLI batch size is 40 cues instead of 20, so a full episode also spawns far fewer processes.
- The Gemini engine is registered in the desktop app, the HTTP server and the pipeline.

### Added
- **Google Gemini provider (Generative Language API).** The model list is fetched with the user's AI Studio key (which also validates it), free-tier Flash/Flash-Lite models are marked, and the default is the translation-optimized `gemini-3.5-flash-lite`. The key and model live in Settings, the translation page and the auto-translate dialog. The UI states that free-tier prompts may be used to improve Google's products.
- Gemini key and model are stored in the OS keyring like every other secret, and the HTTP server accepts `engine: "gemini"`.

## [0.4.2] - 2026-12-06

### Fixed
- **The batch dialog hid the provider key.** DeepL (and OpenAI, Google, OpenCode) now always appear in the auto-translate provider list, with their API key field in the dialog itself; a wrong or missing key can be entered and corrected there instead of sending the user to Settings. Start stays disabled with a clear hint until a key is present (an installed OpenCode CLI needs none).
- The `checksums` release job resolves the repository explicitly (`-R`), so it no longer fails with `not a git repository` after the script changes into its temp directory; `SHA256SUMS.txt` is published by CI again.

## [0.4.1] - 2026-12-06

### Fixed
- **OpenCode Zen free models were unusable through the API.** OpenCode's docs are explicit: "free-tier chat models require OpenCode; use paid models or Go from other clients." Every free model therefore answered 429 no matter which one was picked. SubForge now runs free-model batches through the locally installed `opencode` CLI (auto-detected in `PATH`, mise, bun/npm and the official installer paths), which is the OpenCode client and needs no API key; the HTTP API stays for paid models with a key. Free models are marked **needs the OpenCode CLI** and cannot be selected when it is absent, so the picker no longer offers a route that is guaranteed to fail.
- **No model choice in the batch wizard.** The auto-translate dialog now has a model selector next to the provider for OpenCode (the live catalog) and OpenAI (model name), and remembers the choice.
- **A subtitle-less video dead-ended the batch wizard.** It now says the file is audio-only and offers **Open in Speech to Text**, which closes the dialog and opens the transcribe page with that video already selected — the workflow that actually produces a subtitle to translate. The earlier `No subtitle track found` message remains for direct API users.
- The 429 message no longer calls the API restriction a temporary rate limit; it explains that free models run through the OpenCode client and points at the CLI or a paid model.

## [0.4.0] - 2026-12-05

### Added
- **OpenCode Zen as a translation engine** — the Translate page and Settings can use OpenCode's model gateway with your own Zen API key. The model list is read live from `GET https://opencode.ai/zen/v1/models`: free (`$0`) chat models come first and are marked **Free**, and only models whose recommended API is `chat/completions` are offered, because the others need `/responses`, `/messages` or a proprietary endpoint. A rejected key, a rate limit, an empty answer and a missing model each map to a localized message instead of an HTTP body in the job list, and a 401 stops the batch instead of being retried cue by cue. Works in the desktop app, the auto-translate wizard and the unattended server pipeline (`"engine": "opencode"` plus `opencode_model`). Verified against the real catalog: 9 free chat-completions models at the time of writing, all requiring a key.
- **Updates from inside the app** — Tauri's signed updater is configured (`createUpdaterArtifacts`, a Minisign public key in `tauri.conf.json`, and `releases/latest/download/latest.json` as the endpoint). The banner and the new **Settings → Updates** section show the version, download progress, install, and a restart button; an interrupted download changes nothing because the bundle is only installed after its signature verifies. `update_support` tells the frontend whether this install may replace itself: Windows, macOS and the AppImage can; deb/rpm/AUR open the release page instead, so the package manager's database stays truthful. The GitHub REST check remains as the fallback for the server-served web UI.
- **One `latest.json` for every platform** — `scripts/release-latest-json.mjs` runs after the build matrix, pairs each installer with its `.sig` and publishes a single file. tauri-action's per-job JSON would have left every platform but the last without an update.
- **Three MCP tools at the altitude of intent** — `plan_policy` (what an unattended run would do to this file, step by step, without touching it), `library_audit` (walk a folder and report which files miss which languages) and `lint_subtitle` (report against Netflix/BBC rules, optionally rewrite into another file). None of them needs a model, a GPU or an API key, so an agent can plan and check a whole library before anything is allowed to run. `tools/list` now advertises 10 tools.
- **The \*arr is told when the work is done** — after a successful mux the server asks Sonarr (`RescanSeries`) or Radarr (`RescanMovie`) to rescan that series/movie, so the new subtitle shows up in the *arr's own UI instead of only on disk. The reference comes from the webhook payload's `series.id`/`movie.id`, or from the history row's `seriesId`/`movieId` on the SignalR path. A refused rescan is logged and swallowed: the episode is already correct, and a courtesy call must not turn a finished job into a failed one.
- **The search step is real** — `engines::searcher` builds a provider query from the file name (title from the folder when the file is `S17E46.mkv`, season/episode from the file), asks OpenSubtitles by **hash first** then by title, then SubSource, and keeps the result only if `subtitle::sync` says it belongs to this file: a frame-rate mismatch or a subtitle running past the end of the video is discarded so the translation path runs instead. With no provider key configured it answers "nothing found" instead of failing — translation is the fallback, as documented. `SubtitleSearchResult::Found` now carries `text` rather than a field misleadingly called `downloaded_path`: the crate never wrote a file, the caller does.
- **\*arr webhooks with an early exit** — `POST /api/hooks/sonarr` and `/radarr` take the whole payload instead of Bazarr's id-only design, so a first-contact install works and an episode whose `mediaInfo.subtitles` already contains the target language is acknowledged and skipped before any mkvmerge, whisper or GPU work. Unknown fields from newer *arr versions are ignored rather than rejected. 10 unit tests plus 4 that drive the real router.
- **`docs/pipeline.md`** — the `pipeline.json` reference: the three triggers, the policy fields and their defaults, the step list you should expect, the environment variables, a Docker Compose example, and the three failure notes that cost an evening (GPU out of memory, a model that collapses cues, and a transcript that found no speech).
- **Transcription is wired, so a file with no subtitle track at all is handled** — `engines::transcriber` picks the policy's model, then `SUBFORGE_WHISPER_MODEL`, then the largest model already downloaded (never a download behind the user's back), runs whisper.cpp, and an empty transcript (silence, music, wrong audio stream) is a named failure instead of an empty subtitle track. Two executor bugs surfaced while proving it: a transcription carries the *audio* language while the block it serves is the *target* language, and the executor treated those as two blocks and dropped the transcript; and a plan without target languages resolved its block to nothing. Both are now covered by tests that name the failure.
- **A GPU out-of-memory is now an explanation, not a wall of stderr** — Ollama reports a model that does not fit as HTTP 500 with llama.cpp's log inside. `TranslateError::OutOfMemory` classifies it (it used to be retried batch-by-batch, which cannot help), names the model and the megabytes it asked for, and says what to do; the auto-translate wizard stops the batch at the first one and marks the rest `skipped` instead of repeating the same paragraph per file. 5 core tests use the exact body a user hit.
- **Live execution through the scheduler** — `dry_run: false` is now allowed: the folder watcher and the *arr feed each hand a file to the scheduler's heavy slot (`JobType::BatchOperation`, source `automation`), which is what makes a season unpack one-at-a-time instead of ten transcriptions at once. `server/src/pipeline/run.rs` plans, executes with `CoreRunner` + the configured translation engine, and the job's status/message are written to the queue so `GET /api/jobs` is an honest audit trail (`failed` with the reason, not a silent `completed`). A failed step leaves the episode byte-identical: verified on a real file after a translation failure and after a mux that fails verification.
- **\*arr integration over SignalR** — `server/src/pipeline/arr.rs` follows Sonarr/Radarr the way Bazarr does: one outbound WebSocket to `<arr>/signalr/messages?access_token=…`, the JSON handshake, `\u{1e}`-delimited frames, keep-alive handling, and reconnect with exponential backoff (2 s → 5 min). The hub payload is used as a *clock*; the file paths come from `GET /api/v3/history` plus `episodefile/{id}` (Radarr: `moviefile/{id}`), so a changed event shape costs one lookup instead of a missed episode. History is swept again after every reconnect, because the hub does not replay. `pipeline.json` gains an `arr: [{kind, url, api_key}]` array; `/api/pipeline/config` reports instances with the key masked.
- **`Step::Lint` and a rules engine** — `crates/subforge-pipeline/src/rules.rs` implements the published readability rules (Netflix: 42 chars/line, 2 lines, 20 cps adult / 17 kids, 5/6–7 s, 2-frame gaps; BBC: 37 chars, 15 cps, 1 s gaps) as a `rule_profile` on the policy. It reports every violation, then fixes only what cannot change meaning: re-wrap without breaking words, split a cue that cannot fit in two lines, extend short cues, trim long ones, close sub-2-frame flashes — and it re-lints its own output so the report never claims a clean file when a cue is still too fast. SRT only: an ASS/VTT file is reported as skipped rather than parsed badly.
- **Automation shell in the server** — `pipeline.json` (watch folders + policy, dry run on by default), a `notify`-based watcher that ignores partial downloads (`*.part`, `*.tmp`, `*.crdownload`, `*.!qb`, hidden files) and waits for a file to settle before planning it, plus `GET /api/pipeline/config` and `POST /api/pipeline/plan`. A policy that asks for `dry_run: false` is refused with a clear message until the engines are wired — the watcher never half-applies a policy.
- **`subforge-pipeline`** — planning, execution and the real runner behind it. `CoreRunner` muxes through MKVToolNix, publishes atomically (original aside, mux in place) and restores the original byte-for-byte when the verify step fails, so an episode is never left half-rewritten; search/transcribe/translate are injected, because they depend on keys and models this crate must not own. CI installs MKVToolNix so those mux/verify/restore tests run for real. Planning *and* execution: the executor walks the plan through a `StepRunner` seam (so search/transcribe/translate can be faked in tests or wired to the real engines in the server), stops a language at its first failure, and never lets the cleanup step run when the verify step failed; a `DryRun` runner records the whole plan without touching a file. The planning half: a `Policy` (target languages, search-before-translate, delete-source-after-mux, dry-run), a normalised `Inventory` of a file's subtitle/audio languages (ISO 639-2 ↔ 639-1, region suffixes, `und`), and `plan(file, inventory, policy)` which returns the ordered steps *search → translate/transcribe → mux → verify → cleanup*. No file is touched: the whole decision is testable, and can be shown as a dry run before anything is written.
- **`subforge-mcp`** — a Model Context Protocol server (stdio **and** streamable HTTP, `--http ADDR`), so an agent can drive SubForge: seven tools (`list_tracks`, `find_missing_languages`, `extract_subtitles`, `merge_subtitles`, `convert_subtitle`, `shift_subtitle`, `probe_media`), each mapped onto the shared core. Verified with a real MCP client: initialise, list, extract, convert, retime, mux, and re-read the merged file to confirm the new track's language and name.
- **Job scheduler for server mode.** One heavy job at a time by default (transcription, translation, batch, model download) — `SUBFORGE_MAX_HEAVY_JOBS`/`SUBFORGE_MAX_LIGHT_JOBS` change the budgets — with user jobs ranked ahead of automation jobs, one writer per input file, and every transition appended to `<config dir>/server/jobs.jsonl`. A restart now leaves an honest history: jobs that were running come back as `failed` with "interrupted", instead of disappearing. `GET /api/jobs` lists the queue with each job's `class`, `source` and `stage` (`queued`, `waiting_for_file`, `waiting_for_slot`, `running`, `done`).
- `scripts/install-appimage.sh`: installs the Linux AppImage for the current user — copies it to `~/.local/bin/subforge`, adds the menu entry and the icons, and supports `--uninstall`. An AppImage installs none of that by itself, so a user who is not a developer previously had no launcher icon and no `subforge` command.
- The release workflow publishes `SHA256SUMS.txt` for the installers of every release, so a download can be verified with `sha256sum -c` before it is run.
- An update notice: the app asks GitHub once a day whether a newer release exists and shows a bar with a link when there is one (dismissible per version, no download). The version comes from `package.json` through a Vite define, so the web UI served by `server/` shows it too.
- **macOS builds.** The release workflow now also produces an unsigned arm64 `.dmg` for Apple Silicon (no Vulkan there: speech-to-text uses the CPU, and FFmpeg/MKVToolNix come from Homebrew rather than the bundle). CI compiles `src-tauri` on macOS on every PR so it cannot rot.

### Changed
- **Windows ships the NSIS `-setup.exe` only** (`tauri.windows.conf.json`). Tauri's updater installs NSIS bundles; keeping the MSI would have made "Update now" overwrite an MSI install with an NSIS one. The e2e job still builds and unpacks an MSI explicitly, so that path stays tested.
- **The update bar installs instead of linking.** The old bar promised "no download"; the same bar now shows progress and a restart button on platforms that can self-update, and keeps a plain download link where they cannot.
- The AUR `PKGBUILD`s are bumped to 0.4.0 with `SKIP` checksums until `updpkgsums` runs against the published release (the same two-step flow 0.3.0 used).
- README: the Linux section states the real runtime requirements (glibc 2.35+, FUSE 2, with the `--appimage-extract-and-run` fallback), how to get a launcher, and how to update; the old "any distro / nothing else installed" claim was wrong for older distributions.
- Releases attach the GPL/LGPL corresponding sources as one `third-party-sources.tar.xz` instead of eleven loose archives, so the page shows the installers first.

### Fixed
- **Speech to text crashed on CPUs without AVX-512.** whisper.cpp's ggml defaults to `-march=native`, so the release inherited the AVX-512 support of the CI runner and died with `SIGILL` inside `ggml_cpu` while loading a model — on a Ryzen 5000 or any Intel 12th–14th gen, the Speech to Text page was unusable and the app could not say why. The build now pins a portable baseline (`packaging/ci/ggml-portable.cmake`: AVX2/FMA/F16C, no AVX-512), CI asserts `GGML_NATIVE=OFF` in whisper's CMake cache, and `scripts/ci/check-no-avx512.mjs` fails the build if ggml/whisper code contains any AVX-512 instruction.
- The AUR `PKGBUILD`s carry real `sha256sum`s instead of `SKIP`, so `subforge-bin` and `subforge` can be built and submitted (`makepkg --verifysource` passes for v0.3.0).
- The desktop entry uses a single main category (`AudioVideo;`) and sets `StartupWMClass`, so `desktop-file-validate` is clean and the window groups under its own launcher icon. Same fix in `scripts/install-desktop-launcher.sh`, which writes the entry for source checkouts.

## [0.3.0] - 2026-10-26

### Added
- **Sync** tab: checks a subtitle against its video. The instant check compares the cue span with the real duration and detects a 25/23.976 (or 24/23.976, 25/24, 30/29.97) frame-rate mismatch, with a one-click fix; it also reports bad timings, overlaps and a subtitle that runs past the end of the video. The optional deep check transcribes three short speech windows with the built-in engine, matches the words to nearby cues and reports a constant delay, growing drift or a likely wrong episode, with the shift/frame-rate fix to apply.
- Online subtitle search returns a timing verdict, so the auto-translate wizard warns when a found subtitle does not fit the video, and an existing same-named subtitle is no longer overwritten (the download is written as `{name}.{lang}.found.srt`).
- **Drag and drop** in the desktop app: drop videos on the Subtitle, Audio or Transcribe pages, a folder on Batch, or a subtitle file on the Convert/Clean tabs. A dropped folder is recognised as a folder (it has no extension) and explained instead of being passed to mkvmerge as a video; Batch no longer scans a whole folder when a single file is dropped.
- **Clean** tab for subtitles: removes translator credits, social-media handles, links and channel advertisements from SRT, ASS, SSA and VTT. Every match is previewed first with the reason it matched, any line can be kept, and overwriting the original keeps a `.bak` copy. ASS styles, `[Fonts]`, `[Graphics]` and drawings are left untouched.
- Subsource search can use your own API key from **Settings → Subtitle Sources**; a key set there takes precedence over the one (if any) built into the app.
- The Windows installer and the AppImage bundle FFmpeg 9.0.2 and MKVToolNix 103.0 (plus the Vulkan loader), so they work without installing anything else. The `.deb`, `.rpm` and AUR packages keep using the system packages. Licences are installed in `licenses/`; see `THIRD_PARTY_NOTICES.md`.
- GPU speech-to-text through Vulkan (NVIDIA, AMD and Intel). Device **Auto** uses a GPU when one is found and falls back to the CPU otherwise, including on machines with no GPU or no Vulkan driver; **GPU** and **CPU** can also be chosen explicitly.
- Licence and source compliance for the bundled programs: every bundled component's licence text ships in `licenses/`, each release attaches the corresponding GPL/LGPL source archives, and `THIRD_PARTY_NOTICES.md` includes a written offer for the rest.
- Hidden `subforge --self-test <fixtures_dir> <out_dir> [--whisper-cache <dir>]` mode that runs the core operations against the installed build and writes `selftest.json` (used by CI).
- End-to-end CI on Windows and Linux: every pull request builds the Windows installer and the AppImage the way releases are built, installs the Windows build silently into a folder with a space, runs the self-test on a runner without a GPU (test files under Arabic folder names; FFmpeg/MKVToolNix must come from the bundle; transcription must fall back to the CPU), and checks that the app window opens. The Linux job also checks the `.rpm` dependencies.

### Fixed
- OpenSubtitles settings show the saved API key and username when you return to the page (the password stays write-only), the key is masked with a reveal button, and clicking **Save** on an empty form no longer wipes a working configuration.
- TMDB and Subsource API keys save automatically and **Test** checks the value currently in the form, so neither has to be saved first. Save failures are shown instead of being silently dropped.
- Subsource reports **Not configured** when there is no key, instead of the misleading **Unreachable**; an invalid key and rate limiting get their own messages.
- The "Required Programs" dialog no longer appears on installs that bundle FFmpeg and MKVToolNix. It now uses the same lookup as every tool call (custom path, then bundled, then system), shows where each tool was found, and appears when a custom tool path in Settings is broken.
- Only one transcription runs at a time; others wait with a "Queued" status and can be cancelled while waiting (several at once could run out of memory and crash the app).
- Translating an ASS/SSA track keeps it ASS/SSA (`{video}.{lang}.ass`) with its styles, instead of writing ASS text into a `.srt` file.
- SRT files with a blank line inside a subtitle, or stray text between subtitles, load instead of being rejected (same result as pysubs2).
- MKVToolNix errors show the actual reason instead of the version banner, and an unreadable or unrecognised file is reported as an error instead of "no tracks". The raw tool output is available under "Details" in error messages.
- Settings shows an error when a custom tool path does not answer its version command, and version checks give up after 10 seconds instead of hanging.
- Model downloads show the downloaded size and speed.
- Linux: MKVToolNix calls no longer fail on paths with non-ASCII characters (e.g. Arabic folder names) when SubForge runs under a non-UTF-8 locale such as `C`/`POSIX`.

### Security
- API keys (TMDB, DeepL, OpenAI, Google Translate, Subsource) are stored in the OS keyring instead of `config.json`, and existing keys are migrated on first launch (a key stays in the file if the keyring is unavailable, so nothing is lost). `config.json` is now owner-only (`0600`). Server mode has no keychain and keeps its keys in `config.json`; running both modes on one machine means entering them again in the other mode.

### Removed
- **No Python required.** Speech-to-text is the built-in whisper.cpp engine, and the subtitle conversion, retiming and translation helpers are native. SubForge no longer detects, installs or bundles Python, `pysubs2` or `faster-whisper`.
- The old virtual environment at `~/.local/share/subforge/venv` (`%LOCALAPPDATA%\subforge\venv` on Windows) is no longer used and can be deleted.

### Migration
- **Whisper models must be re-downloaded.** Models use the new GGML format; the old cache can be deleted from the Speech to Text page.
- Speech to Text no longer downloads a model automatically on first use. Download it first (with progress and a cancel button).

### Intentional differences
- Comment lines in ASS/SSA are no longer sent for translation; untouched cues and the ASS header/sections/spacing are preserved byte-for-byte (pysubs2 rewrote them).
- WebVTT NOTE/STYLE/REGION blocks are dropped on write; on edited cues, inline `<c>`, `<lang>`, ruby and timestamp tags are dropped (speaker `<v>` labels are kept).
- ASS drawing detection: `{\p1 }`/`{\p1abc}` are not treated as drawings and `{\p01}` is (pysubs2 regex differed in these rare cases).
- Server API: convert/shift/stretch return a readable error body; converting to an unknown format returns 400 instead of 500; track removal now actually removes the selected tracks; new `GET /api/tools/status`; the tool registry includes mkvpropedit.

### Changed
- Server API: tool failures answer `{"error": "...", "details": "..."}` with status 422 (tool failed) or 503 (tool missing or custom path broken) instead of a bare status code.
- Speech-to-text runs on the built-in whisper.cpp engine instead of Python faster-whisper. Models are GGML files in `<cache>/subforge/whisper-ggml`; the old faster-whisper models can be deleted from the Speech to Text page.
- Model downloads run as background jobs with a progress bar and a cancel button; the app no longer freezes while a model downloads.
- Model list: `large-v1` and `large-v2` are gone; `large-v3-turbo` and `large-v3-turbo-q5_0` are new.
- The Device choice is Auto / CPU / GPU; a saved `cuda` value is treated as Auto.
- The `.rpm` accepts either `ffmpeg` or `ffmpeg-free`, so it installs on stock Fedora.

## [0.2.0] - 2026-10-05

### Added
- Startup dependency check with install guidance (MKVToolNix, FFmpeg, Python, pysubs2, faster-whisper).
- One-click install via winget (Windows), the system package manager through pkexec (Linux), Homebrew (macOS), and a private virtualenv for Python packages.
- "Required Programs" panel in Settings and a banner when something required is missing.
- AUR package recipes `subforge` and `subforge-bin` (in `packaging/aur/`); `.deb`/`.rpm` now declare their dependencies.
- Windows CI jobs.

### Changed
- Tools are located in well-known install folders as well as `PATH` (fixes detection right after `winget install` on Windows).
- Child processes no longer flash a console window on Windows.
- Helper scripts are found in standard Linux package locations.

## [0.1.0] - 2026-08-02
- Initial release.
