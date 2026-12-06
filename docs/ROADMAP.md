# SubForge Roadmap 2026–2027

**Status:** research-backed plan · **Baseline:** v0.4.3 (December 2026) · **Owner:** solo maintainer · **License:** GPL-3.0-only

This document is the product and engineering plan for the next 18 months. It is deliberately narrow: SubForge cannot out-feature Subtitle Edit or out-spend the cloud vendors, so it must own a workflow they do not serve. The research behind it (competitors, 46 user pain points, technical survey, Arabic market) is summarised in [the market research appendix](research/2026-12-subtitle-market.md).

---

## 0. Executive summary

**The opportunity.** The subtitle market is crowded at the edges and empty in the middle:

- Desktop editors are Windows-first (Subtitle Edit's Linux video playback is broken in open issues), fansub-first (Aegisub has no Linux binary and no ASR), or small (Tero, <500 stars).
- Local ASR tools transcribe well but stop at a text file: no timeline, no QC, no arbitrary-language translation, no library automation.
- Cloud tools are polished but price per minute (Sonix $10/hour, Happy Scribe $0.20/minute, Rev Arabic human subtitles $10.49/minute) and require uploading the media.
- Self-hosted automation is the closest match, but Bazarr's Whisper path can only translate into English, Subgen's translate mode outputs English, and neither edits, QCs or reports.

**The empty middle is an end-to-end, headless, RTL-native subtitle operations platform:** find or create a subtitle, sync it to the exact release, translate into any language, QC it against broadcast rules, mux it back, and expose the whole thing to a scheduler, a webhook or an AI agent.

**SubForge already has most of the skeleton** (Rust/Tauri, whisper.cpp + Vulkan, seven translation engines, MKV/FFmpeg orchestration, Sonarr/Radarr pipeline, MCP server, Axum mode, signed updater). What it lacks is distribution, a sharp identity, and the last mile of editorial quality.

**Five bets, in order:**

1. **Distribution before features.** AUR, Flathub, winget, Docker, a landing page, a two-minute demo, and an Arabic README. Zero stars and no package-manager presence is the real bottleneck.
2. **QC as the differentiator.** Turn the existing SRT-only readability rules into a deterministic, headless QC engine (SRT/ASS/VTT, Netflix/BBC/Arabic profiles, HTML report, one-click fixes) that competitors do not have outside a desktop dialog.
3. **Arabic/RTL as a product line, not a locale.** Shaping-safe preview, bidi punctuation, legacy encoding repair, MSA vs. dialect register, Arabic CPS/CPL rules, ASS fonts. This is the deepest unserved gap and the maintainer's native advantage.
4. **The missing brain for the *arr stack.** Arbitrary target languages, transcription, sync, QC, mux and rollback in one auditable job—beside Bazarr, not against its UI.
5. **Agent-native operations.** Full MCP tools for transcribe/translate/QC/sync/pipeline. No open-source subtitle tool surveyed exposes this; SubForge already ships a basic MCP server.

**The first 90 days are not about new models.** They are: ship on three package channels, publish a demo, productise QC and Arabic/RTL, and get 100 real files through the pipeline with measured manual-fix rates.

**Success at 12 months (self-imposed, realistic):** 2,000 downloads, 300 monthly active installs, 100 QC reports generated per month, 300 GitHub stars, 10 paying hosted/support customers, and a public Arabic benchmark that no competitor can match. If those do not materialise by month 9, the kill criteria in §4.5 apply.

---

## 1. Where SubForge stands

### 1.1 What exists (verified against the v0.4.3 tree)

| Area | Today |
|---|---|
| Desktop | Tauri 2.13 + Vue 3 + Pinia, dark UI, English/Arabic, drag-and-drop, signed in-app updater (Windows/AppImage/macOS) |
| Containers | MKV/MP4 track inspection, extract, mux, remove, audio extract/merge/transcode via MKVToolNix/FFmpeg, bundled on Windows/AppImage |
| Subtitles | SRT/ASS/SSA/VTT conversion, shift/stretch, credit & ad cleanup, sync **check** (not auto-fit), encoding detection, ASS style preservation on conversion |
| Speech | whisper.cpp, tiny→large-v3-turbo (including q5), Silero VAD, Vulkan/CPU, model download with progress, SRT/VTT output |
| Translation | Ollama, LibreTranslate, DeepL, OpenAI, OpenCode Zen (free models through the CLI), Google Gemini, Google Translate; batched context, retry, keyring/BYOK |
| Sources | Subsource + OpenSubtitles search before translating, hash matching, timing sanity check |
| Automation | `subforge-server` with Sonarr/Radarr SignalR, *arr webhooks, folder watcher, dry-run, policy file, readability lint (SRT only), mux + verify + optional sidecar cleanup |
| Interfaces | Tauri IPC and Axum REST/WS share the same Rust core; MCP server exposes `list_tracks`, `extract_subtitles`, `merge_subtitles`, `convert_subtitle`, `shift_subtitle`, `probe_media` |
| Quality | 3 Rust test suites (~190 tests), 169 frontend tests, tsc/lint clean, CI release for three platforms, updater signatures |

### 1.2 What is missing (the honest list)

- **No distribution**: not on the AUR yet, no Flathub, no winget, no Docker image, no website/demo. README says the AUR packages are "being set up".
- **No QC product**: the rules engine is SRT-only, pipeline-internal, has no UI, CLI, HTML report, ASS/VTT support, RTL rules, or per-cue diff.
- **No auto-sync**: `deep_check` detects a constant offset; it does not fit a subtitle to a release or refine per segment.
- **No diarization**: speaker labels are not produced; ASS/SRT exports cannot carry them.
- **No OCR**: PGS/VobSub/hardsubs are unreadable to the pipeline.
- **No TTML/IMSC/EBU-TT**: no broadcast/OTT delivery path.
- **No visual editor**: no timeline, waveform, video preview, style editor or side-by-side review; `SubtitleView` is an operations page.
- **No translation memory/glossary**: names drift across episodes; no termbase, no consistency check.
- **No headless CLI**: automation requires the HTTP server; no `subforge qc` for CI.
- **No crash/quality telemetry** (by design) and no opt-in benchmark program.
- **No community infrastructure**: no Discord/Telegram, no good-first-issues, no contributor docs beyond CONTRIBUTING, 0 stars.

### 1.3 SWOT

| Strengths | Weaknesses |
|---|---|
| Rust core, one binary, no Python; desktop + server + MCP from one codebase | Broad but shallow; no single feature is best-in-class yet |
| Local-first, BYOK, no telemetry; free models via OpenCode/Gemini | Invisible: no packages, no site, no demo, no users |
| Arabic UI and an Arabic-speaking maintainer | No Arabic-specific QA, dialect handling or RTL preview |
| Already has the full mux/transcribe/translate pipeline | Rules engine limited to SRT; no auto-sync/diarization/OCR |
| | Solo maintainer, GPL, limited marketing budget |

| Opportunities | Threats |
|---|---|
| Bazarr/Subgen are English-only on the translate path; *arr users need arbitrary languages | Bazarr adds LLM translation (Sublarr already did); Subtitle Edit adds features |
| No open-source subtitle MCP; agents are a new interface | Cloud tools add Arabic; Otter lists Arabic as "coming soon" |
| Arabic/RTL quality is unserved by every tool surveyed | Price sensitivity, piracy, and a small ARPU in MENA |
| Linux desktop gap (Subtitle Edit's player is broken, Aegisub has no binary) | Maintainer burnout; scope creep; model/API licensing changes |

### 1.4 The identity problem

The README describes a toolkit with eleven capabilities. Users do not adopt toolkits; they adopt a solution to one painful job. SubForge needs a sentence a stranger can repeat:

> **"SubForge finishes subtitles for your library—transcribe, translate, QC and mux into any language, on your own machine or server, with Arabic done right."**

Short form: **"Subtitles, forged locally."**
Arabic: **«ترجمة تُصنع عندك.»**

Everything that does not serve that sentence moves to "later" or "no".

---

## 2. Market map

Prices read December 2026 in USD; regional pricing varies. Full product notes and sources: [research appendix](research/2026-12-subtitle-market.md).

| Product | Segment | Price | Strength | Exploitable weakness |
|---|---|---|---|---|
| **Subtitle Edit** | Desktop editor | Free | 300+ formats, OCR, Netflix QC, ASR, CLI | Windows-first; Linux video playback broken ([#11317](https://github.com/SubtitleEdit/subtitleedit/issues/11317), [#11657](https://github.com/SubtitleEdit/subtitleedit/issues/11657)); no service mode |
| **Aegisub** | Fansub editor | Free | ASS/SSA typesetting, karaoke, Lua | No Linux binary, no ASR ([#293](https://github.com/TypesettingTools/Aegisub/issues/293)) |
| **Tero Subtitler** | Pro editor | Free | TM/terminology, validation, dubbing, 45+ formats | <500 stars; thin docs; Linux glibc/libmpv pain |
| **Subtitle Workshop** | Legacy editor | Free | 60+ formats, CPS, Hunspell | Windows-only; dated UX |
| **Buzz** | Local ASR | Free | Offline Whisper, diarization, watch folders | No timeline/QC/translation targets |
| **Vibe** | Local ASR | Free | Whisper/Parakeet, diarization, local server | Translation English-only ([#729](https://github.com/thewh1teagle/vibe/issues/729)); one job at a time |
| **AutoSubs** | NLE captions | Free | Resolve/Premiere integration, speaker labels | No translation targets; issue backlog |
| **VideoCaptioner** | LLM pipeline | Free | ASR + LLM translation + dubbing + burn-in | Chinese-first; cloud LLM dependency |
| **WhisperX** | ASR library | Free | 70× realtime, alignment, diarization | Python, no GUI/QC/format handling |
| **SubPlz** | Library automation | Free | Batch sync/generate, Bazarr integration | Niche (Japanese), Docker GPU setup |
| **Bazarr** | *arr subtitles | Free | De facto library manager, 184 languages, scoring | Whisper translates **only to English** ([wiki](https://wiki.bazarr.media/Additional-Configuration/Whisper-Provider/)); no QC/editor |
| **Subgen** | On-ingest ASR | Free | whisper.cpp on any GPU/CPU, queue survives restarts | Translate mode outputs **English**; no target choice ([README](https://github.com/McCloudS/subgen)) |
| **Sublarr** | Bazarr alternative | Free | Ollama translation, ASS-first, waveform editor | Docker-only, new (52 stars) |
| **Whisper-WebUI** | Self-hosted ASR | Free | Gradio, VAD, diarization, NLLB/DeepL | Last release Oct 2025; no ASS/QC |
| **LLM-Subtrans** | LLM translation | Free + API | Context batching, speaker ID, GUI/CLI | No Linux package, no server/library automation |
| **Happy Scribe** | Cloud | $17–$89/mo, $0.20/min extra | Human + AI, 150+ languages, CPS/CPL | Cloud-only; film-length cost |
| **Sonix** | Cloud | $10/hour or $25–$80/mo | Polished editor, TTML, API | Cloud-only; ~$600 per 60 hours |
| **Maestra** | Cloud | $12/60 credits; from ~$23/mo | 125+ languages, dubbing, lip-sync | 3.4/5 Trustpilot; cancellation complaints |
| **Veed / Submagic / Kapwing** | Creator captions | $16–$69/mo | Fast social captions, templates | Short-form caps, watermarks, credit systems |
| **Descript** | Transcript editing | $16–$50/person/mo | Text-based editing, dubbing | 25 languages, Arabic absent; media-hour caps |

### 2.1 Segments, in priority order

1. **Self-hosters with *arr + Jellyfin/Plex** (highest willingness to run software). They already run Bazarr/Subgen; they need arbitrary target languages, QC, auditability, and a way to fix failures without SSH archaeology.
2. **Arabic creators, translators and fansub groups** (highest differentiation). They suffer MSA/dialect mismatch, bidi bugs, encoding problems, and tools that treat Arabic as an afterthought.
3. **Indie filmmakers and agencies** (highest willingness to pay). They need delivery-grade QC, TTML/IMSC, reports and confidentiality—not another web upload.
4. **Language learners and educators** (large but low ARPU). Bilingual subtitles, transcripts, vocabulary; later.

### 2.2 Why SubForge can win the middle

- **Workflow ownership**: competitors own one step (edit, transcribe, download, translate). SubForge owns the chain and can guarantee the output.
- **Trust**: local-first, no telemetry, BYOK, GPL, auditable Rust. Cloud tools cannot match the confidentiality story.
- **RTL depth**: every competitor surveyed has open RTL bugs; none markets bidi QA. This is a defensible niche with a global diaspora.
- **Headless + agent**: Bazarr is a UI-first companion; SubForge can be a job engine behind *arr, a CLI in CI, and an MCP server for agents.
- **Linux-native**: the best free editor's Linux player is broken; Aegisub has no Linux binary. A polished Linux-first workstation is a real wedge for homelab users.

### 2.3 What SubForge should **not** try to win

- 300-format conversion (Subtitle Edit owns it).
- Frame-accurate typesetting and karaoke authoring (Aegisub owns it).
- Live meeting transcription (Otter/Descript own it).
- Social-video caption templates (Submagic/Kapwing own it).
- A full NLE or dubbing/lip-sync (out of scope for a solo maintainer).

---

## 3. The evidence: 12 pains worth building for

Quotes and URLs are from the research appendix; they are real user reports, not marketing.

| # | Pain | Evidence | Current workaround | SubForge answer |
|---|---|---|---|---|
| 1 | **Subtitle drift / wrong release** | "95% of all my subtitles are off by seconds" ([r/jellyfin](https://www.reddit.com/r/jellyfin/comments/1q8znjw/subtitles_being_way_off/)); "80% of the time it's never in sync" ([r/PleX](https://www.reddit.com/r/PleX/comments/1rhybi6/seriously_how_do_you_guys_do_subtitles_out_of_sync/)) | Manual offset in Subtitle Edit/VLC; ffsubsync | Auto-fit with VAD/FFT, framerate search, confidence, backup, per-file report |
| 2 | **Whisper hallucination & loops** | whisper.cpp [#1724](https://github.com/ggml-org/whisper.cpp/issues/1724), [#1507](https://github.com/ggml-org/whisper.cpp/issues/1507) | VAD, retry, manual deletion | VAD-gated ASR, repetition/silence/credit filters, confidence flags, diff view |
| 3 | **Line-by-line translation loses context** | "doesn't take the preceding/following lines into context" ([r/LocalLLaMA](https://www.reddit.com/r/LocalLLaMA/comments/1tiphgk/translate_long_subtitle_files/)) | Paste chunks into ChatGPT | Overlapping context windows, cue-ID contract, glossary, structure validation |
| 4 | **Whisper timestamps unusable as subtitles** | "timestamps ... completely off" ([r/OpenAIDev](https://www.reddit.com/r/OpenAIDev/comments/1fab61k/someone_else_experiencing_whisper_timestamps/)); "one word too early or too late ... infuriating" ([r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1vp4i63/whisper_speech_to_text_constantly_one_word_out_of/)) | Manual nudging; re-segmentation | CPS-aware splitting, pause-based boundaries, optional forced alignment |
| 5 | **RTL/bidi broken per player** | Subtitle Edit [#10212](https://github.com/SubtitleEdit/subtitleedit/issues/10212); Jellyfin [#4179](https://github.com/jellyfin/jellyfin-web/issues/4179); Arabic misclassified as HI ([Bazarr #2612](https://github.com/morpheus65535/bazarr/issues/2612)) | Change player, toggle tags, edit by hand | Bidi-aware preview, isolate insertion, punctuation rules, encoding repair, RTL QA |
| 6 | **CPU-only transcription too slow** | "1-hour file takes way too long" ([r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1u1ymf8/best_method_for_transcribing_long_audio_files_1hr/)) | Buy GPU; use cloud | Turbo default, Vulkan/CUDA/Metal probe, CPU fallback, chunked queue |
| 7 | **Batch automation corrupts silently** | Bazarr blanked Arabic SRTs ([#2598](https://github.com/morpheus65535/bazarr/issues/2598), fixed); ffsubsync writes a 60 s offset with success ([#238](https://github.com/smacke/ffsubsync/issues/238)) | Backups, manual checks | Dry-run, checkpoint/resume, per-file logs, confidence gate, never overwrite without backup |
| 8 | **ASS fonts/styles don't survive** | Fonts become blocks without attachment ([Plex forum](https://forums.plex.tv/t/arabic-subtitles-displayed-incorrectly-after-the-ssa-support-update-possibly-most-rtl-langs-too/805638)); Aegisub freezes on large fonts ([#429](https://github.com/TypesettingTools/Aegisub/issues/429)) | Attach fonts; subset manually | Parse/translate only text, preserve tags/styles, libass preview, font subsetting |
| 9 | **OCR of PGS/VobSub/hardsubs** | "hate to OCR and clean up every PGS/VobSub" ([r/PleX](https://www.reddit.com/r/PleX/comments/1ckh74c/subscenes_gone_i_just_discovered_i_hate_the_site/)) | Subtitle Edit OCR, manual fixes | Server OCR pipeline (PP-OCRv5), dedupe, retime, review UI |
| 10 | **Arabic dialect vs. MSA** | "subtitles use MSA" while audio is Lebanese ([r/learn_arabic](https://www.reddit.com/r/learn_arabic/comments/146zrts/does_netflix_sub_in_msa/)); Whisper 56% WER on Saudi TV (SADA) | Watch without subs; fan translation | Dialect-aware ASR packs, MSA/dialect register, dual-track compare |
| 11 | **Install/dependency wall** | ffmpeg/Python/CUDA setup; "it outputs ... and does nothing" ([ffsubsync #8](https://github.com/smacke/ffsubsync/issues/8)) | Docker images, tutorials | One installer, bundled tools, model manager, no Python, clear diagnostics |
| 12 | **Per-minute pricing & privacy** | Sonix $10/hour; Happy Scribe $0.20/min; Rev Arabic $10.49/min ([Rev](https://support.rev.com/hc/en-us/articles/18825646424845-Rev-Human-and-Premium-Services)) | Pay; or pirate/avoid | Local-first, BYOK, free tiers, no meter; hosted only for convenience |

**What this means:** the product should be judged by **manual fixes per episode**, not by transcription speed. Every phase below must move that number down.

---

## 4. Strategy

### 4.1 Positioning

> For people who own their media, SubForge is the open-source subtitle operations platform that turns any episode into a timed, translated, quality-checked track—locally or on your server—without uploading it or paying per minute.

### 4.2 Principles

1. **Pipeline over editor.** The value is the guaranteed output; the editor is a review surface.
2. **Deterministic before generative.** Rules decide validity; LLMs draft and suggest, never silently rewrite.
3. **Local-first, BYOK, no telemetry.** The privacy story is a feature, not a constraint.
4. **Arabic is the flagship, not the ceiling.** Arabic rules make the engine better for every RTL language; the core stays global.
5. **Headless-first.** Every capability ships as a library/CLI/API before it gets a button.
6. **Interoperate.** Open in Subtitle Edit/Aegisub, export SRT/ASS/VTT/TTML; do not trap users.

### 4.3 The three wedges

- **Wedge A — "Finish my library"** (self-hosters): one job per episode, arbitrary target languages, QC, mux, report, rollback. Sell against Bazarr/Subgen's English-only translate path.
- **Wedge B — "Arabic done right"** (creators/fansubbers): RTL preview, bidi QA, dialect register, encoding repair, ASS fidelity. Sell against every tool's open RTL bugs.
- **Wedge C — "Agent-native subtitles"** (power users/agencies): MCP tools + API + CLI; let Claude/Cursor/scripts drive the pipeline. Sell against manual clicking.

### 4.4 Non-goals (for the next 18 months)

- Full NLE, video editing, color, audio mixing.
- Dubbing, lip-sync, voice cloning.
- Mobile apps.
- Cloud rendering/streaming.
- Bundling non-free models.
- Ads, telemetry, feature gating.
- Windows-only or macOS-only features.
- A plugin marketplace (revisit after 1.0).

### 4.5 Stage gates and kill criteria

| Gate | When | Pass | If fail |
|---|---|---|---|
| G0 | End of Phase 0 | 3 package channels live; 500 downloads; 10 external issues | Stop feature work; fix distribution/onboarding |
| G1 | End of Phase 1 | 100 files QC'd; 30 users; 5 Arabic users report a fix | Narrow to Arabic QC CLI; drop editor ambitions |
| G2 | End of Phase 2 | 50 episodes unattended; manual-fix rate <10%; 100 MAU | Re-scope to *arr-only pipeline |
| G3 | End of Phase 3 | 10 fansub/creator users; ASS fidelity tests pass | Skip editor; focus on API/MCP |
| G4 | Month 12 | 2,000 downloads; 300 MAU; 10 paying | Keep as portfolio/Oss; no full-time bet |

---

## 5. Roadmap

Effort assumes one maintainer at ~20 focused hours/week, with AI assistance. Dates are targets, not promises; every phase ends with a release and a public write-up.

### Phase 0 — Distribution and proof (weeks 1–6) → v0.5

**Objective:** a stranger can install SubForge in under five minutes and see why it exists.

Must:
- Publish **AUR** (`subforge-bin`, `subforge`) and **winget** manifests; fix the README's "being set up" note.
- Ship a **Docker image + compose** for server mode (CPU; optional GPU profile), with a healthcheck and a documented volume layout.
- **Flathub** submission (sandbox, portals for file access; bundle ffmpeg/mkvtoolnix or document the runtime). If Flathub blocks, ship a Flatpak bundle on GitHub.
- **Landing page** (single static page, Arabic/English): one-sentence pitch, 30-second GIF, install commands, 3 screenshots, privacy statement, roadmap link.
- **2-minute demo video** (real episode: open MKV → transcribe → translate → QC → mux).
- README rewrite: hero GIF, "Why SubForge", comparison table, 60-second quickstart, Arabic README.
- Issue templates, Discussions, `good first issue` labels, SECURITY, a public roadmap board.
- **Sample project** (`samples/`) with a 2-minute clip, SRT, ASS and expected outputs; a `bench/` page with measured times on CPU/GPU.

Should:
- Microsoft Store listing (GPL is allowed; own commerce) — only if signing is solved.
- Homebrew cask for macOS; notarized DMG if budget allows ($99/year).
- `subforge --version` CLI stub and a `doctor` command that prints tool/model/GPU status.

Technical notes:
- Docker: multi-stage Rust build; `SUBFORGE_ALLOW_INSTALL=0`; mount `/media` and `/config`; non-root user; GPU profile with `nvidia-container-toolkit`; whisper models in a volume.
- Flathub: Tauri/WebKitGTK runtime; test `--filesystem=home` vs. portals; models downloaded to a writable cache.
- Landing page: static HTML in `site/`, deployed to GitHub Pages/Cloudflare Pages; no analytics or privacy-friendly aggregate only.

Exit criteria: AUR + winget + Docker live; landing page + video; 500 downloads; 10 external issues; install time <5 min on a clean VM.

---

### Phase 1 — QC and Arabic/RTL (weeks 7–16) → v0.6

**Objective:** the best free subtitle QC engine, headless and Arabic-aware.

The codebase already has a readability engine (`crates/subforge-pipeline/src/rules.rs`) with Netflix adult/kids and BBC profiles, SRT parsing and safe fixes. Productise it; do not rewrite it.

Must:
- New `subforge-qc` crate (or promote `rules`): rich cue model (text runs, style, speaker, region), rules, severity, report, fixes.
- Formats: **SRT, ASS/SSA, WebVTT**; preserve ASS styles/tags when fixing; refuse to mangle what it cannot parse.
- Rules: duration min/max, CPS, CPL, max lines, gaps, overlaps, empty/duplicate cues, punctuation, ellipsis, italics balance, ALL CAPS, speaker-label consistency, glossary terms, OCR garbage, forced-narrative markers.
- **Arabic/RTL preset**: 42 chars/line, ~17 CPS, bidi ordering, mixed-direction lines, punctuation placement, tatweel/diacritics, encoding (UTF-8/UTF-16/Windows-1256), MSA/dialect register hints, Arabic-Indic digits.
- **One-click fixes**: split/merge cues, clamp duration, fix gaps/overlaps, normalize punctuation, convert encoding, wrap bidi isolates; never change meaning.
- **Report**: JSON + standalone HTML (shareable) + Markdown; score, issue counts by rule, worst cues, before/after.
- **CLI**: `subforge qc file.srt --profile netflix-ar --report out.html --fix`.
- **Server**: `POST /qc`, job artifacts, pipeline step.
- **UI**: new QC tab: score, filterable issues, jump-to-cue, diff, apply fixes, export report; drag-and-drop.
- **Encoding rescue**: detect + convert + mojibake repair; test with real Windows-1256 Arabic SRTs.
- **RTL preview**: bidi-correct HTML preview with Arabic font; later libass.
- Docs: "Arabic subtitles: the 12 checks", "QC profiles explained".

Should:
- Custom profiles (JSON) and per-project overrides.
- Batch QC across a directory; CSV summary.
- Git-style diff of two subtitle versions.

Technical notes:
- Keep the internal model richer than any one format; exporters serialize.
- Deterministic only; LLM review comes in Phase 2 as *suggestions*, not pass/fail.
- Property tests: parsing→writing round-trip for SRT/ASS/VTT; no cue loss; timestamps stable.
- Arabic bidi: use Unicode isolates (U+2066–2069) at render time, never insert invisible characters into the stored text unless the user opts in.

Exit criteria: 100 real files (mixed languages) QC'd; Arabic test corpus of 20 files; report generated from CLI and UI; 30 users; at least 5 external Arabic bug reports fixed.

---

### Phase 2 — Sync, ASR quality, diarization (weeks 17–30) → v0.7

**Objective:** make the draft trustworthy; cut manual fixes per episode.

Must:
- **Auto-sync engine** (`subforge-align`): VAD masks (Silero), FFT cross-correlation for global offset, framerate ratio search, optional per-segment refinement; confidence score; refuse low-confidence fits; backup + diff.
- **ASR hardening**: default `large-v3-turbo`; VAD gating; repetition/loop filter; silence/music hallucination filter; credit-pattern filter; per-cue confidence; "suspect" flags in UI.
- **CPS-aware segmentation**: split on pauses, max chars/lines, min duration; no mid-word splits.
- **Diarization**: 2–8 speakers via a native sidecar (Nemotron 3 / NeMo-Speech.cpp or sherpa-onnx); labels into ASS styles (`Speaker 1`) and SRT `[Speaker]`; manual reassignment.
- **Pipeline reliability**: checkpoint/resume per file; per-file logs; dry-run plan; rollback on failed mux; bounded concurrency (VRAM/RAM); notifications (Telegram/Discord/webhook); queue survives restart.
- **Docker GPU** docs and a one-command benchmark; CPU fallback when the GPU probe fails.
- **Glossary/termbase v1**: project glossary, inject into translation, validate terms, persist across episodes; UI editor.
- **Translation QA pass**: deterministic checks (cue count/IDs unchanged, empty/duplicated, glossary violations, length/CPS) + optional LLM review with rubric; flag, don't rewrite.

Should:
- Forced alignment (wav2vec2 CTC, English first) for existing transcripts.
- Loudness normalization (EBU R128) and dialogue-weighted 5.1 downmix before ASR.
- Model manager: resumable downloads, SHA-256, disk checks, offline mirror.
- "Explain this failure" panel: raw error, likely cause, next action.

Technical notes:
- Do not silently write a sync result; show offset, ratio, confidence and a 10-second preview.
- Sidecars isolate crashes and GPU builds; supervise with restart limits and timeouts.
- Diarization licenses: avoid CC-BY-NC weights in a GPL distribution; prefer OpenMDW-1.1/Apache-2.0 models.
- Store job state in SQLite (WAL) for resumability; artifacts on disk with a manifest.

Exit criteria: 50 episodes unattended; sync success >95% on a 30-file benchmark; manual-fix rate <10%; 100 MAU; a public benchmark page (CPU vs. Vulkan vs. CUDA).

---

### Phase 3 — ASS/fansub fidelity and review editor (weeks 31–44) → v0.8

**Objective:** earn the fansub/creator segment without becoming a full editor.

Must:
- **ASS-preserving translation**: parse styles/events, translate only text, preserve override tags, `\N`, karaoke timing, drawings, fonts; protect names via glossary; round-trip tests.
- **libass preview**: render with libass (or JASSUB in the webview) so preview matches mux; show font substitutions; warn on missing glyphs.
- **Font handling**: attach/subset fonts (mkvmerge `--attachment-mime-type`), detect missing fonts, offer Google Fonts/Noto Arabic.
- **Review editor-lite**: video preview + waveform + cue table; drag timing; split/merge; find/replace; spellcheck (Hunspell); undo/redo; keyboard shortcuts; source/target diff.
- **ASS style editor-lite**: font, size, primary/outline colors, margins, alignment; not a full typesetting suite.
- **TTML/IMSC import/export** (text profile) + WebVTT cue settings; validation.
- **MCP expansion**: `qc`, `transcribe`, `translate`, `sync`, `pipeline`, `status`, `cancel` tools with job handles; resources for files.
- **RC/1.0 readiness**: crash-free, docs, migration, backup.

Should:
- Karaoke timing assist (from ASR word timings).
- Speaker-aware styling presets.
- Compare two translations side-by-side and merge.

Technical notes:
- Do not rewrite ASS to SRT internally; keep events and styles.
- Use `libass` for preview only; final mux via mkvmerge/ffmpeg.
- Font subsetting can break complex scripts; test Arabic/Devanagari/Thai shaping.

Exit criteria: 10 fansub/creator users; ASS fidelity suite passes (tags, fonts, positioning, karaoke); MCP tools used by 3 external agents; 300 stars.

---

### Phase 4 — Agent/API, standards, OCR (weeks 45–58) → v1.0

**Objective:** become infrastructure, not just an app.

Must:
- **Stable API**: OpenAPI, tokens, job queue, SSE/WS progress, artifacts, idempotency, cancellation; rate limits.
- **MCP v2**: full subtitle operations, resources, prompts/recipes ("translate this folder to Arabic with Netflix rules and report"), auth for HTTP transport.
- **CLI**: `subforge qc|translate|sync|transcribe|pipeline|doctor`, JSON output, exit codes for CI.
- **OCR pipeline**: detect image-only tracks (PGS/VobSub/hardsub flag), frame sampling, PP-OCRv5 (ONNX), dedupe, retime, review; server job; confidence.
- **Standards**: TTML/IMSC validation, EBU-TT-D, Netflix/BBC delivery reports; XML profile checks.
- **Integrations**: Sonarr/Radarr coverage audit, Bazarr coexistence, Jellyfin/Plex notifications, webhook recipes.
- **Hosted beta**: upload → job → download; GPU queue; pricing experiment.

Should:
- Plugin/recipe system for custom pipelines (TOML/JSON).
- Webhooks for job lifecycle; signed payloads.
- Multi-user server (auth, quotas, audit log).

Technical notes:
- Keep desktop and server on the same core; feature parity by trait, not copy-paste.
- Avoid GPL/AGPL contamination: do not link AGPL aeneas; use ffsubsync-style algorithms reimplemented in Rust.
- OCR models: Apache-2.0; do not bundle restricted weights.

Exit criteria: 5 agent integrations; 3 agencies using reports; 1,000 downloads; 1.0 release.

---

### Phase 5 — Sustainability (months 12–18)

- Hosted "SubForge Cloud" (separate service; GPL does not require disclosing server-side modifications—AGPL would).
- Paid support/setup for agencies and universities.
- Team server licence (support/SSO/audit), not desktop feature gating.
- Regional pricing and local payment methods (Paddle/MoR; Mada/Fawry/STC Pay via provider).
- Community: monthly release notes, Arabic Discord/Telegram, office hours, bounties.
- Human review marketplace only after 1.0 and only with vetted partners.

---

## 6. Backlog and prioritisation (RICE)

Scale 1–5; score = (Reach × Impact × Confidence) / Effort. "Reach" is relative to the target segments, not all users.

| # | Item | Phase | R | I | C | E | Score |
|---|---|---|---|---|---|---|---|
| 1 | AUR + winget packages | 0 | 5 | 5 | 5 | 1 | 125 |
| 2 | Docker image + compose | 0 | 5 | 5 | 5 | 2 | 62.5 |
| 3 | Landing page + demo video | 0 | 5 | 4 | 5 | 2 | 50 |
| 4 | QC engine productisation (SRT/ASS/VTT) | 1 | 5 | 5 | 4 | 4 | 25 |
| 5 | Arabic/RTL rules + encoding repair | 1 | 3 | 5 | 4 | 3 | 20 |
| 6 | QC CLI + HTML report | 1 | 3 | 4 | 5 | 2 | 30 |
| 7 | QC UI tab + jump-to-cue | 1 | 4 | 4 | 4 | 3 | 21 |
| 8 | Auto-sync engine | 2 | 5 | 5 | 3 | 5 | 15 |
| 9 | Hallucination/loop filters | 2 | 5 | 4 | 4 | 2 | 40 |
| 10 | CPS-aware segmentation | 2 | 5 | 4 | 4 | 3 | 26.7 |
| 11 | Diarization sidecar | 2 | 4 | 3 | 3 | 4 | 9 |
| 12 | Glossary/termbase | 2 | 4 | 4 | 4 | 3 | 21.3 |
| 13 | Translation QA pass | 2 | 4 | 4 | 3 | 3 | 16 |
| 14 | Pipeline resume/rollback | 2 | 4 | 5 | 4 | 3 | 26.7 |
| 15 | ASS-preserving translation | 3 | 3 | 5 | 3 | 4 | 11.3 |
| 16 | libass preview | 3 | 3 | 3 | 3 | 4 | 6.8 |
| 17 | Review editor-lite | 3 | 3 | 4 | 2 | 5 | 4.8 |
| 18 | TTML/IMSC export | 3 | 2 | 4 | 3 | 4 | 6 |
| 19 | MCP v2 + recipes | 3 | 3 | 4 | 3 | 3 | 12 |
| 20 | CLI (`qc/translate/sync`) | 1/4 | 3 | 5 | 5 | 2 | 37.5 |
| 21 | OCR pipeline | 4 | 3 | 4 | 2 | 5 | 4.8 |
| 22 | API auth/OpenAPI | 4 | 3 | 4 | 4 | 3 | 16 |
| 23 | Hosted beta | 4/5 | 3 | 4 | 2 | 4 | 6 |
| 24 | Translation memory | 3 | 3 | 4 | 3 | 3 | 12 |
| 25 | Loudness/5.1 downmix | 2 | 3 | 3 | 4 | 2 | 18 |
| 26 | Forced alignment | 2 | 2 | 3 | 3 | 4 | 4.5 |
| 27 | Model manager improvements | 2 | 4 | 3 | 4 | 2 | 24 |
| 28 | Notifications | 2 | 3 | 3 | 4 | 1 | 36 |
| 29 | Arabic docs/tutorials | 1 | 3 | 4 | 4 | 2 | 24 |
| 30 | Benchmark corpus/page | 1 | 3 | 4 | 4 | 2 | 24 |

**Sequence rule:** never start a Phase N+1 item while a Phase N "must" is red. The backlog is a menu, not a commitment.

---

## 7. Arabic-first plan

### 7.1 Why it is a wedge, not a niche

- Arabic has 348M internet users and a young population; MENA streaming is a $1.5B market with 27M subscriptions (Omdia, 2025).
- Netflix mandates MSA; viewers complain that dialogue is dialect. Whisper's WER jumps from ~16% on broadcast Arabic to ~56% on Saudi TV (SADA), and ~83% on Moroccan MGB-5 for older models.
- Every tool surveyed has open RTL/encoding bugs; none sells bidi QA. Subscene's shutdown (2024) scattered the largest Arabic subtitle archive.
- Arabic creators and agencies pay $5–$11/month for mobile transcription apps and $2.50–$10.49/minute for human subtitles—yet no desktop pipeline serves them.

### 7.2 Features

1. **RTL preview** with bidi isolation, Arabic shaping, mixed English/numbers, punctuation; screenshot tests against mpv/VLC/Plex.
2. **Arabic QC preset**: 42 chars/line, ~17 CPS, 2 lines, MSA/dialect register, gender/formality hints, Arabic-Indic digits, tatweel/diacritics, punctuation.
3. **Dialect register**: MSA (default, platform-safe), Egyptian, Levantine, Gulf, Iraqi, Maghrebi; "preserve dialect" vs. "neutralize to MSA" with a diff.
4. **Encoding rescue**: Windows-1256/ANSI → UTF-8, mojibake repair, BOM handling, batch conversion.
5. **ASS Arabic**: font fallback (Noto Naskh/Kufi), shaping test, karaoke order right-to-left, font attachment.
6. **Glossary for names/honorifics**: transliteration policy, consistency across episodes, Netflix-style KNP table.
7. **Arabic docs and videos**: install, first subtitle, QC, dialect choices; Arabic UI audit.
8. **Public benchmark**: a licensed 20-file Arabic set (MSA + 3 dialects), WER, CPS pass rate, human preference; publish methodology.
9. **Community**: Arabic Discord/Telegram, fansub group outreach, university/media contacts; contribute back to Whisper/whisper.cpp with dialect data where licenses allow.

### 7.3 Guardrails

- Do not claim "human quality"; claim "faster draft with measurable QA".
- Do not auto-publish dialect subtitles where the platform requires MSA; warn.
- Do not train on user media; no telemetry; benchmark data must be licensed.

---

## 8. Architecture evolution

### 8.1 Crates and boundaries

```
subforge-core        cue model, formats, encoding, translation providers, whisper
subforge-qc          rules, profiles (Netflix/BBC/Arabic), fixes, reports   [new]
subforge-align       VAD, global offset, framerate search, refinement     [new]
subforge-asr         runtime trait: whisper.cpp, NeMo-Speech.cpp, sidecar  [new]
subforge-media       FFmpeg/MKVToolNix, loudness, downmix, mux/verify
subforge-pipeline    jobs, policy, arr hooks, lint integration
subforge-server      Axum API, auth, queue, artifacts
subforge-mcp         tools/resources/prompts
src-tauri            commands, sidecar supervision, updater, GPU probe
```

### 8.2 Data model

- Cue: id, start/end (ms), lines with style runs, speaker, region, confidence, provenance (human/ASR/MT/OCR), flags.
- Project: media path, language pairs, glossary, profile, jobs, versions.
- Report: rule, severity, cue, measured value, suggested fix, applied?
- Store projects in SQLite (WAL); artifacts on disk with a manifest; never store secrets.

### 8.3 Job engine

- States: queued → extracting → transcribing → translating → qc → muxing → verifying → done/failed/cancelled.
- Per-file checkpoint; resume from last successful step; idempotent artifacts; bounded concurrency.
- Dry-run produces a plan (operations, estimated time/cost) without touching files.
- Every mutation writes a backup and a log line with the exact command/args (secrets redacted).

### 8.4 Testing and benchmarks

- Golden files for SRT/ASS/VTT/TTML round-trips.
- Arabic bidi screenshot tests (Playwright) at 3 player-like renderers.
- Sync benchmark: 30 files with known offsets/ratios; measure false positives.
- ASR benchmark: 10 public/licensed clips per language; WER + timestamp drift; CPU/Vulkan/CUDA.
- Fuzz parsing (cargo-fuzz) for malformed subtitles; never panic.

### 8.5 Performance budgets

- UI stays responsive during 2-hour jobs (IPC carries paths/IDs, not audio).
- 1-hour episode: transcription <15 min on RTX 3070 (Vulkan), <45 min on 8-core CPU (turbo q5); translation <5 min via API; QC <2 s.
- Memory <1.5 GB desktop idle; models memory-mapped.
- Cancellation within 2 s; no orphan processes (Windows `CREATE_NO_WINDOW` already fixed).

---

## 9. Distribution and growth

### 9.1 Channels

| Channel | Why | Effort |
|---|---|---|
| AUR (`subforge-bin`, `subforge`) | Arch/CachyOS/Manjaro users are the core Linux homelab audience | Low |
| winget | Windows users expect `winget install`; NSIS already exists | Low |
| Flathub | Discoverability and sandboxed trust on Linux | Med |
| Docker Hub/GHCR + compose | Self-hosters/*arr; the server is a differentiator | Low |
| Microsoft Store | Optional; GPL allowed, own commerce | Med |
| Homebrew cask + notarized DMG | macOS credibility | Med |
| GitHub Releases | Direct downloads; already working | Done |

### 9.2 Launch sequence

1. **Quiet beta** (Phase 0): 20 hand-picked *arr/Arabic users; collect logs; fix onboarding.
2. **Show HN + r/selfhosted + r/DataHoarder**: "I built an open-source Bazarr companion that translates to any language and QCs the result".
3. **r/SubtitleEdit + r/VideoEditing + r/arabic**: focus on Linux/macOS and Arabic RTL; ask for test files.
4. **Arabic creator YouTube/Twitter**: 3 short demos (RTL fix, dialect, ASS).
5. ***arr ecosystem**: Bazarr/Subgen/Sublarr discussions, Jellyfin/Plex forums, TRaSH guides (if allowed); do not spam.
6. **Content moat**: monthly engineering posts with numbers ("We QC'd 1,000 Arabic subtitle files; here's what breaks"), benchmarks, teardown of a competitor's bug (respectfully).

### 9.3 Community

- Discord or Telegram (Arabic/English channels), weekly office hours.
- `good first issue` curated; a `docs/` contribution path; translation of UI (Arabic first, then Spanish/French).
- Public roadmap board with "upvoted" issues; monthly changelog.
- Code of conduct; security policy; no tolerance for piracy requests (the tool is for owned media).

### 9.4 Trust

- Reproducible builds (documented), signed Windows/macOS binaries, SHA256SUMS (already).
- Privacy page: no telemetry, what leaves the machine, which provider sees what.
- GPL compliance: source archives, third-party notices, no non-free model bundling.
- Independent security review before 1.0 (at least a public audit checklist).

---

## 10. Business model

### 10.1 What is sellable under GPL-3.0

- **Hosted convenience** (upload, queue, GPU, storage, team): GPL's SaaS gap means server-side modifications need not be published; the desktop stays free.
- **Support/setup** for agencies, universities, media teams: $500–$2,000 setup, $50–$150/hour.
- **Team server** features (SSO, audit, quotas) as a separate service, not desktop gating.
- **Donations/bounties** (GitHub Sponsors, Polar) as a complement, not a plan.

Not sellable/enforceable: per-seat desktop licences, "lifetime" licences, feature gates in the GPL binary, dual licensing without a CLA and clean IP (MKVToolNix/FFmpeg GPL components block it).

### 10.2 Pricing ladder (estimate, test it)

| Tier | Price | Includes |
|---|---|---|
| Desktop | Free | Everything local; BYOK; no limits |
| Supporter | $3.99/mo or $29/yr | Priority issues, supporter badge, early builds |
| Cloud Pro | $7.99/mo or $59/yr | 10 hosted hours/mo, GPU queue, 50 GB, glossary sync |
| Team | $19/seat/mo | Shared projects, SSO, audit, 100 hours pooled |
| Support | $500+ | Setup, training, custom pipeline |

Regional pricing: ~$2.99/mo Egypt, $7.99–9.99 Gulf; annual first (Paddle fees: 5% + $0.50 vs. 15% at $5/mo). Use a merchant of record with Mada/Fawry/STC Pay support; Stripe is not available in Saudi/Egypt as of 2026.

### 10.3 Unit economics (rough)

- GPU: RTX 4090 rent ~$0.34–$0.89/hour; whisper turbo at ~0.1 RTF → ~$0.03–$0.09 per audio hour; storage/egress small.
- Cloud Pro at $7.99 for 10 hours → healthy margin if queue utilization >30%; cap hours to avoid abuse.
- Support is the highest-margin early revenue; do not underprice it.
- Model/API costs are passed through (BYOK) on desktop; hosted uses cheaper local models first.

### 10.4 Candid expectation

A GPL desktop tool with 0 stars is unlikely to become a venture-scale business. The realistic outcomes are: (a) a respected open-source project that pays for its infrastructure and some support income; (b) a credibility asset for contract work/games; (c) a small hosted business if the Arabic/*arr niche lands. Plan for (a)/(b), and only invest in (c) after Gate G3.

---

## 11. Metrics

No telemetry by default. Use opt-in, aggregate, and public sources.

| Layer | Metric | Source | Target (12 mo) |
|---|---|---|---|
| Reach | Downloads | GitHub, AUR votes, Flathub, Docker pulls | 2,000 |
| Activation | First successful job | Opt-in survey / issue reports | 40% of installs |
| Engagement | Monthly active installs | Opt-in update check (anonymous, aggregate) | 300 |
| Quality | Manual-fix rate per episode | In-app "fixed after QC" counter (local, opt-in share) | <10% |
| Quality | QC pass rate | Report artifacts | >70% first pass |
| Arabic | Arabic files QC'd | Public benchmark + opt-in | 1,000 |
| Community | Stars / contributors / Discord | GitHub/Discord | 300 / 10 / 100 |
| Support | Median first response | Issues | <72 h |
| Business | MRR / paying users | Billing | $500 / 10 |

Privacy rule: any in-app metric is off by default, aggregated, and documented; never include filenames, text or keys.

---

## 12. Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Solo maintainer burnout | High | High | Narrow scope, monthly cadence, automate tests, say no, recruit 2–3 co-maintainers |
| Scope creep (editor/NLE/dubbing) | High | High | Non-goals; stage gates; "pipeline over editor" |
| Subtitle Edit/Bazarr close the gap | Med | High | Move faster on Arabic/QC/headless; interoperate; own the workflow |
| Arabic market too small/low ARPU | Med | Med | Global QC + *arr first; Arabic as flagship, diaspora/agencies for revenue |
| Model/tool licences | Med | High | Legal review; bundle only MIT/Apache; avoid CC-BY-NC; source archives |
| GPU/driver fragmentation | High | Med | CPU fallback, Vulkan default on Linux, clear diagnostics, no CUDA-only features |
| Windows/macOS signing costs | Med | Med | Budget OV cert ($129/yr), Apple ($99/yr); warn until signed |
| API costs/free-tier changes | High | Med | BYOK, local models, provider fallback, cost estimator |
| Piracy/support burden | High | Med | Scope to owned media; FAQ; no piracy support; community moderation |
| Data loss from automation | Low | High | Dry-run, backups, checkpoint, confidence gates, never silent overwrite |
| Security (server exposure) | Med | High | Auth by default, no install endpoint, CSRF/CORS, rate limits, audit |

---

## 13. 30 / 60 / 90 days

### Days 1–30
- AUR + winget manifests; Docker image/compose; landing page skeleton.
- README hero + GIF; sample project; demo script.
- QC crate skeleton: move `rules`, add SRT/ASS/VTT parsing, JSON report, CLI.
- Arabic corpus: collect 20 legally usable files; define 12 rules.

### Days 31–60
- QC profiles (Netflix adult/kids, BBC, Arabic), fixes, HTML report, UI tab.
- Encoding repair + RTL preview; 5 Arabic bug fixes.
- Landing page + 2-minute video live; first 20 beta users.
- Docker GPU docs; one-command benchmark.

### Days 61–90
- Auto-sync spike: VAD + FFT offset + confidence; benchmark 30 files.
- Hallucination/loop filters; CPS segmentation.
- Release v0.6; publish "What breaks in Arabic subtitles" with numbers.
- Recruit 3 beta testers (1 *arr, 1 Arabic creator, 1 fansub); decide Gate G1.

---

## 14. Open questions

1. Is the primary identity "Arabic subtitle workbench" or "library automation"? Recommendation: Arabic is the flagship feature, *arr is the primary distribution.
2. Can we afford Windows OV signing and Apple notarization in year one? If not, document the warnings and prioritize Linux/*arr.
3. Is a hosted service acceptable given the maintainer's time? If not, focus on support/consulting and keep the server self-hosted.
4. Which Arabic dialect(s) first? Recommendation: Egyptian and Gulf (largest media volume), then Levantine.
5. Do we partner with Bazarr/Sublarr or compete? Recommendation: coexist (API/webhook), differentiate on translation/QC.
6. How much editor is enough? Recommendation: review-only (timeline, waveform, diff, fixes), not typesetting.

---

## Appendix A — Research method and confidence

- Four parallel research streams (December 2026): competitive landscape (23 products), user pain points (46 issues with quotes/URLs), technical survey (ASR/sync/QC/OCR/standards), Arabic market and business.
- Primary sources: product sites/pricing, GitHub issues, Reddit threads, official guides (Netflix/BBC/W3C/EBU), model cards.
- Spot checks: Bazarr's Whisper page ("can only translate ... into English"), Subtitle Edit Linux issues (#11317, #11657), Netflix Arabic guide (42 chars/line), Bazarr Arabic blank-SRT issue (#2598, fixed), Subgen translate mode (English output).
- Corrections: "Lada" is an adult-video restoration tool, not a subtitle tool; "SubPlacer" does not exist (SubPlz does); Subtitle Edit's repo license is MIT while its site says GPL—verify before reusing code.
- Numbers marked "estimate" are calculations, not published statistics. Prices change; re-check before quoting.

## Appendix B — Source highlights

Competitors: [Subtitle Edit](https://nikse.dk/subtitleedit/) · [Aegisub](https://aegisub.org/) · [Tero](https://uruworks.net/) · [Buzz](https://github.com/chidiwilliams/buzz) · [Vibe](https://github.com/thewh1teagle/vibe) · [AutoSubs](https://github.com/tmoroney/auto-subs) · [VideoCaptioner](https://github.com/WEIFENG2333/VideoCaptioner) · [WhisperX](https://github.com/m-bain/whisperX) · [SubPlz](https://github.com/kanjieater/SubPlz) · [Bazarr](https://github.com/morpheus65535/bazarr) · [Subgen](https://github.com/McCloudS/subgen) · [Sublarr](https://github.com/Abrechen2/sublarr) · [Whisper-WebUI](https://github.com/jhj0517/Whisper-WebUI) · [LLM-Subtrans](https://github.com/machinewrapped/llm-subtrans)

Pricing: [Happy Scribe](https://www.happyscribe.com/pricing) · [Sonix](https://sonix.ai/pricing) · [Maestra](https://maestra.ai/pricing) · [Veed](https://veed.io/pricing) · [Submagic](https://www.submagic.co/pricing) · [Descript](https://www.descript.com/pricing) · [Kapwing](https://www.kapwing.com/pricing)

Standards: [Netflix general requirements](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617) · [Netflix Arabic guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215517947) · [BBC subtitles](https://www.bbc.co.uk/accessibility/forproducts/guides/subtitles) · [IMSC 1.1](https://www.w3.org/TR/ttml-imsc1.1/) · [WebVTT](https://www.w3.org/TR/webvtt1/) · [EBU Tech 3380](https://tech.ebu.ch/publications/tech3380)

Technical: [whisper.cpp](https://github.com/ggml-org/whisper.cpp) · [large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) · [Parakeet TDT v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) · [NeMo-Speech.cpp](https://github.com/NVIDIA/NeMo-Speech.cpp) · [Silero VAD](https://github.com/snakers4/silero-vad) · [pyannote community-1](https://huggingface.co/pyannote/speaker-diarization-community-1) · [ffsubsync](https://github.com/smacke/ffsubsync) · [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) · [libass](https://github.com/libass/libass) · [Tauri updater](https://v2.tauri.app/plugin/updater/)

Arabic/market: [Omdia MENA streaming](https://omdia.tech.informa.com/pr/2025/may/svod-growth-to-drive-mena-streaming-market-past-1point5-billion-dollars-in-2025) · [Netflix Arabic guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215517947) · [Whisper Arabic WER study](https://arxiv.org/html/2412.13788v1) · [Subscene shutdown](https://www.alaraby.co.uk/entertainment_media/%D9%85%D9%88%D9%82%D8%B9-subscene-%D9%88%D8%AF%D8%A7%D8%B9%D8%A7%D9%8B-%D9%84%D9%8090-%D8%BA%D9%8A%D8%BA%D8%A7-%D8%A8%D8%A7%D9%8A%D8%AA-%D9%85%D9%86-%D8%A7%D9%84%D8%AA%D8%B1%D8%AC%D9%85%D8%A7%D8%AA) · [Maintainer burnout](https://www.sonarsource.com/the-2024-tidelift-maintainer-impact-report.pdf)

---

*This plan is a living document. Update it after every phase gate; record what was learned, what was cut, and why.*
