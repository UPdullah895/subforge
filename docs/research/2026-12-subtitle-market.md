# Subtitle tooling: market, user pain and technical research (December 2026)

This appendix records the evidence behind [ROADMAP.md](../ROADMAP.md). It is not a link dump: each claim is either sourced, marked as an estimate, or flagged as unverified. Prices were read in December 2026 in USD; they change.

## 1. Method and corrections

Four research streams ran in parallel:

1. **Competitive landscape** — 23 products across desktop editors, local ASR, cloud platforms and self-hosted automation.
2. **User pain** — 46 recurring issues from Reddit, GitHub issues, vendor forums and pricing pages, each with a verbatim quote and URL where available.
3. **Technical survey** — ASR runtimes, VAD, diarization, alignment/sync, subtitle standards/QC, OCR, LLM translation, audio processing and Tauri packaging.
4. **Arabic market and business** — market sizing, Arabic ASR quality, RTL failures, GPL-compatible business models, distribution and pricing.

**Corrections found during verification:**

- **Lada** (`ladaapp/lada`) is an adult-video restoration tool, not a subtitle tool. It was removed from the competitor set.
- **SubPlacer** does not exist; the actual project is **SubPlz** (`kanjieater/SubPlz`).
- **Subtitle Edit licensing** is inconsistent: the GitHub repository says MIT, the product site says GPL. Verify before copying code.
- **Bazarr issue #2598** (Arabic SRTs blanked after sync) was a 2024 beta regression that was fixed; it is cited as evidence of the *failure mode*, not as a current defect.
- Reddit and GitHub are over-represented because VideoHelp/Doom9 now block automated reading; frequency judgements are qualitative, not statistical.

**Confidence labels used below:** `[verified]` = fetched and read the primary page; `[reported]` = vendor/community claim seen in a source but not independently reproduced; `[estimate]` = calculated or inferred.

---

## 2. Competitive landscape

### 2.1 Desktop editors

| Product | Platform / license | Price | What it owns | Weak spot |
|---|---|---|---|---|
| **Subtitle Edit** | Windows-first; macOS/Linux builds; repo MIT, site GPL | Free | 300+ formats, OCR (Tesseract/nOCR/Apple Vision/LLM), Netflix QC, Whisper ASR, batch, `seconv` CLI | Linux video playback is broken in open reports ([#11317](https://github.com/SubtitleEdit/subtitleedit/issues/11317), [#11657](https://github.com/SubtitleEdit/subtitleedit/issues/11657)); no headless service |
| **Aegisub** | Windows/macOS binaries, Linux source; BSD-3 | Free | ASS/SSA typesetting, karaoke, Lua automation | No Linux binary ([downloads](https://aegisub.org/downloads/)); no ASR ([#293](https://github.com/TypesettingTools/Aegisub/issues/293)); 3.5.1 released Oct 2026 |
| **Tero Subtitler** | Win/mac/Linux; MPL-2.0 | Free | 45+ formats, Whisper, TM/terminology, validation, dubbing | ~477 stars; thin docs; Linux needs glibc 2.39+/libmpv |
| **Subtitle Workshop Classic** | Windows/Wine; GPL-3.0 | Free | 60+ formats, CPS checks, Hunspell, Whisper/Argos in 6.3.8 | Windows-only, dated UX, limited ASS depth |

**Why this matters:** the best free editor is Windows-first and its Linux player is broken; Aegisub has no Linux binary; Tero is small. A Linux-native, container-aware workstation is a real gap—but competing on "another editor" is unwinnable. SubForge should own the pipeline and offer a review surface.

### 2.2 Local ASR and transcription

| Product | License | Strength | Limitation |
|---|---|---|---|
| **Buzz** | MIT | Offline Whisper, live mic, speaker ID, watch folders, CLI | No timeline/QC/translation targets |
| **Whisper Desktop** | MPL-2.0 | DirectCompute GPU Whisper on Windows | Unmaintained since 2023 (author's note) |
| **AutoSubs** | MIT | On-device captions, speaker labels, Resolve/Premiere integration | Translation failures reported ([#1109](https://github.com/tmoroney/auto-subs/issues/1109)); no target language |
| **VideoCaptioner** | GPL-3.0 | ASR + LLM translation + dubbing + burn-in + CLI | Chinese-first; cloud LLM dependency; no broadcast QC |
| **Vibe** | MIT | Whisper/Parakeet/Nemotron, diarization, local server | Translation English-only ([#729](https://github.com/thewh1teagle/vibe/issues/729)); one job at a time ([server README](https://github.com/thewh1teagle/vibe/blob/main/server/README.md)) |
| **WhisperX** | BSD-2 | 70× realtime, word alignment, diarization | Python library; no GUI/format/QC |
| **SubPlz** | MIT | Batch sync/generate, Bazarr integration | Japanese-first; Docker GPU setup "challenging" |

### 2.3 Cloud platforms

| Product | Price | Strength | Weakness |
|---|---|---|---|
| **Happy Scribe** | $17/mo (120 min), $0.20/min extra; human from $2/min | 150+ languages, editor, broadcast CPS/CPL | Cloud-only; film-length cost |
| **Sonix** | $10/hour; $25–$80/mo | Word timing, SRT/VTT/TTML, API | Cloud-only; ~$600 per 60 hours |
| **Maestra** | $12/60 credits; from ~$23/mo | 125+ languages, dubbing, lip-sync | 3.4/5 Trustpilot; cancellation complaints |
| **Veed** | Free 10 min/mo; $25/$45 | Social captions, templates | Credit limits; performance complaints |
| **Submagic** | $19–$69/mo; 2/5/30-minute caps | Short-form captions | Unusable for features |
| **Descript** | $16–$50/person/mo | Transcript-based editing, dubbing | Arabic absent from its 25 languages; media-hour caps |
| **Kapwing** | Free; $16/$50 | Browser editing, 100+ styles | Watermarks/crashes reported |

### 2.4 Self-hosted automation

| Product | License | Strength | Weakness |
|---|---|---|---|
| **Bazarr** | GPL-3.0 | De facto Sonarr/Radarr subtitle manager, 184 languages, scoring, history | Whisper path translates **only into English** `[verified]` ([wiki](https://wiki.bazarr.media/Additional-Configuration/Whisper-Provider/)); no QC/editor; LLM translator brittle for RTL |
| **Subgen** | MIT | Webhook Whisper for Jellyfin/Plex/Emby, Vulkan/CUDA/CPU, queue restart-safe | `TRANSCRIBE_OR_TRANSLATE=translate` outputs **English** `[verified]` ([README](https://github.com/McCloudS/subgen)); no target choice, editor or QC |
| **Sublarr** | GPL-3.0 | Bazarr alternative with Ollama translation, ASS-first scoring, waveform editor | Docker-only, 52 stars, new |
| **Whisper-WebUI** | Apache-2.0 | Gradio ASR, VAD, diarization, NLLB/DeepL | Last release Oct 2025; 156 open issues; no ASS/QC |
| **LLM-Subtrans** | MIT | Context batching, speaker ID, GUI/CLI, many providers | No Linux package; no server/library automation |
| **chatgpt-subtitle-translator** | MIT | Token-efficient SRT translation, structured output, resume | SRT-only; Node 20+; no ASR/timing/QC |

**The gap `[verified across sources]`:** no free/open product owns extract → transcribe → sync → translate (any target language) → QC → mux → verify. Bazarr/Subgen stop at English translation; LLM-Subtrans stops at translation; Subtitle Edit stops at the desktop; Submagic/Kapwing stop at short-form social captions.

### 2.5 The five best-fit gaps for SubForge

1. **Linux-first, container-aware workstation** — open a real MKV, inspect every track, transcribe/translate/QC, write it back, on Linux with GPU acceleration.
2. **The missing *arr brain** — arbitrary target languages, sync, QC, mux and rollback in one auditable job beside Bazarr.
3. **RTL/Arabic + ASS-faithful translation** — no vendor surveyed markets bidi QA; Bazarr has RTL JSON bugs; ASS is usually flattened.
4. **MCP/agent-native subtitle operations** — Submagic/Kapwing have MCP; no open-source subtitle tool does.
5. **OCR-to-translation for legacy libraries** — Subtitle Edit/Tero OCR on the desktop; no automation pipeline does it headlessly.

---

## 3. User pain points

The top 12 by severity × frequency (full list: 46 items in the research log).

### 3.1 Sync drift is the #1 complaint

- "More than often from old to new movies the subtitles are always out of sync." — [r/Stremio](https://www.reddit.com/r/Stremio/comments/1h6orzw/subtitles_almost_always_out_of_sync/)
- "I paid for OpenSubtitles ... like 95% of all my subtitles are off by seconds." — [r/jellyfin](https://www.reddit.com/r/jellyfin/comments/1q8znjw/subtitles_being_way_off/)
- "Most of my media comes with subtitles already but ... 80% of the time it's never in sync." — [r/PleX](https://www.reddit.com/r/PleX/comments/1rhybi6/seriously_how_do_you_guys_do_subtitles_out_of_sync/)
- Workaround: download, sync in Subtitle Edit, remux. "Sadly I cant find something similar for an automated process. Would kill for it." — same thread.
- **Silent failure:** ffsubsync can return a ~60 s offset with a negative score for an in-sync file. — [ffsubsync #238](https://github.com/smacke/ffsubsync/issues/238)

**Product response:** a sync engine that fits to the exact file, reports confidence, previews the result, and never silently overwrites.

### 3.2 Whisper hallucination, repetition and timestamps

- Silence/music produces fabricated text — [whisper.cpp #1724](https://github.com/ggml-org/whisper.cpp/issues/1724).
- Repetition loops — [whisper.cpp #1507](https://github.com/ggml-org/whisper.cpp/issues/1507); "freezes and keeps repeating the same word" — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1p3xsy8/how_can_i_improve_whisper_ais_accuracy_for/).
- Word/segment timestamps "completely off" — [r/OpenAIDev](https://www.reddit.com/r/OpenAIDev/comments/1fab61k/someone_else_experiencing_whisper_timestamps/).
- Daily one-word nudging — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1vp4i63/whisper_speech_to_text_constantly_one_word_out_of/).
- Cloud ASR can return one continuous block with no speech boundaries — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1u1ymf8/best_method_for_transcribing_long_audio_files_1hr/).

**Product response:** VAD gating, repetition/silence/credit filters, per-cue confidence, CPS-aware re-segmentation, optional forced alignment.

### 3.3 Translation loses context and structure

- "It does a bad job because it doesn't take the preceding/following lines into context." — [r/LocalLLaMA](https://www.reddit.com/r/LocalLLaMA/comments/1tiphgk/translate_long_subtitle_files/)
- "Current tools ... translate line by line, producing mostly nonsense." — [r/subtitles](https://www.reddit.com/r/subtitles/comments/1occ79l/best_tool_to_translate_meaningfully/)
- Names drift across an episode — [r/nottheonion](https://www.reddit.com/r/nottheonion/comments/1lph61z/crunchyroll_accidentally_reveals_theyve_been/)
- LLMs renumber cues/merge lines — [r/LocalLLaMA](https://www.reddit.com/r/LocalLLaMA/comments/1o3s74i/how_should_i_translate_movie_subtitles/)
- Japanese pairs judged "terrible", "doubly so with subtitles" — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1rf4wrt/i_havent_seen_any_review_on_how_most_auto/)

**Product response:** overlapping context windows, cue-ID JSON contract, glossary/termbase, structure validation (cue count/IDs/timestamps unchanged), QA pass, fail loudly.

### 3.4 Arabic and RTL: the deepest structural gap

- Arabic letters shown disconnected/reversed in the edit box — [Subtitle Edit #5397](https://github.com/SubtitleEdit/subtitleedit/issues/5397), [#10212](https://github.com/SubtitleEdit/subtitleedit/issues/10212) (open; author worked around by disabling colour tags).
- Cursor/End key misbehaves in RTL — [Subtitle Edit #16424](https://github.com/SubtitleEdit/subtitleedit/issues/16424).
- Punctuation in the wrong order per player — [Jellyfin #4179](https://github.com/jellyfin/jellyfin-web/issues/4179); [r/Nuvio](https://www.reddit.com/r/Nuvio/comments/1wudanu/arabic_subtitles_are_rendered_incorrectly_in/).
- SUP/burn-in bidi not WYSIWYG — [Subtitle Edit #14224](https://github.com/SubtitleEdit/subtitleedit/issues/14224), [#16831](https://github.com/SubtitleEdit/subtitleedit/issues/16831).
- Encoding ritual: "You need to change the file unicode" — [r/PleX](https://www.reddit.com/r/PleX/comments/owhgtm/sometimes_the_arabic_subtitles_doesnt_get/).
- Burn-in boxes — [r/shutterencoder](https://www.reddit.com/r/shutterencoder/comments/1bpmshl/a_problem_with_burning_arabic_subtitles/).
- MSA subtitles over dialect audio — [r/learn_arabic](https://www.reddit.com/r/learn_arabic/comments/146zrts/does_netflix_sub_in_msa/).
- Arabic misclassified as HI — [Bazarr #2612](https://github.com/morpheus65535/bazarr/issues/2612).
- Arabic SRTs blanked by sync (fixed beta bug) — [Bazarr #2598](https://github.com/morpheus65535/bazarr/issues/2598).
- Karaoke highlights left-to-right for Hebrew — [Subtitle Edit #12271](https://github.com/SubtitleEdit/subtitleedit/issues/12271).

**Product response:** a product line, not a locale: bidi preview, isolate insertion, Arabic punctuation rules, encoding rescue, MSA/dialect register, RTL-aware CPS, Arabic ASS fonts, screenshot tests.

### 3.5 Fansubbing and ASS

- Typesetting is skilled, slow and tool-bound — [r/anime](https://www.reddit.com/r/anime/comments/hlsw09/how_fansubbers_typesetted_a_complicated_sign_in/).
- Fonts become blocks without attachment — [Plex forum](https://forums.plex.tv/t/arabic-subtitles-displayed-incorrectly-after-the-ssa-support-update-possibly-most-rtl-langs-too/805638).
- Large embedded fonts freeze Aegisub — [#429](https://github.com/TypesettingTools/Aegisub/issues/429).
- Burn-in ≠ preview — [r/ffmpeg](https://www.reddit.com/r/ffmpeg/comments/12vcv3r/how_to_hardcode_ass_subs_with_fonts_and_styles).

**Product response:** parse and translate text only; preserve styles/tags/fonts; libass preview; font subsetting/attachment; no flattening to SRT.

### 3.6 OCR and bitmap subtitles

- OCR quality regressed (Tesseract+LSTM removed) — [Subtitle Edit #11703](https://github.com/SubtitleEdit/subtitleedit/issues/11703).
- Libraries trapped in PGS/VobSub — [r/PleX](https://www.reddit.com/r/PleX/comments/1ckh74c/subscenes_gone_i_just_discovered_i_hate_the_site/).
- Hardsubs need frame extraction + manual correction — [r/VIDEOENGINEERING](https://www.reddit.com/r/VIDEOENGINEERING/comments/1g20itg/any_way_to_ocr_and_extract_hardcoded_subtitles/).

**Product response:** server OCR pipeline, dedupe, retime, review; do not promise perfect OCR.

### 3.7 Automation reliability and hardware

- Bazarr hangs on scanning, queue backs up — [#3078](https://github.com/morpheus65535/bazarr/issues/3078).
- Sync can make files worse — [r/bazarr](https://www.reddit.com/r/bazarr/comments/120e045/just_got_bazarr_yesterday_let_it_do_its_thing_and/).
- Bulk conversion OOM after hours — [Subtitle Edit #9689](https://github.com/SubtitleEdit/subtitleedit/issues/9689).
- CPU-only: "1-hour file takes way too long" — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1u1ymf8/best_method_for_transcribing_long_audio_files_1hr/).
- GPU compatibility lottery — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1kiwnjz/subtitle_edit_not_working_with_gpu/).
- Apple Silicon: 2h08m on M4 takes ~50 min — [Subtitle Edit #12210](https://github.com/SubtitleEdit/subtitleedit/issues/12210).
- Small models fail quietly (missing cues) — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1kxsw3j/what_is_the_best_whisper_model_for_good_accuracy/).

**Product response:** checkpoint/resume, bounded concurrency, clear diagnostics, CPU fallback, Vulkan-first Linux, model manager.

### 3.8 Installation, vocabulary and pricing

- ffmpeg/Python setup defeats users — [ffsubsync #8](https://github.com/smacke/ffsubsync/issues/8).
- "sorry not sure what transcoding is" — [r/PleX](https://www.reddit.com/r/PleX/comments/j3f8pd/arabic_subtitles_on_samsung_tv_are_showing_the/).
- Non-Latin files crash the Linux build — [r/SubtitleEdit](https://www.reddit.com/r/SubtitleEdit/comments/1ub0ki0/ytdlp_downloaded_subs_cause_se_for_linux_to_core/).
- Rev human Arabic: $10.49/min — [Rev](https://support.rev.com/hc/en-us/articles/18825646424845-Rev-Human-and-Premium-Services); Happy Scribe extra minutes $0.20/min.
- Privacy: "some footage just shouldn't leave the machine" — [r/software](https://www.reddit.com/r/software/comments/1wu6uyt/sablate_the_subtitle_app_i_built_because_caption/).
- Supply contraction: Subscene shut down; OpenSubtitles.org "slowly closing" — [OpenSubtitles support](https://www.opensubtitles.org/en/support).

**Product response:** one installer, bundled tools, model manager, plain-language presets, BYOK/local, no per-minute meter.

---

## 4. Technical landscape

### 4.1 ASR `[verified from model cards/repos]`

- **whisper.cpp** (MIT): CPU/CUDA/Vulkan/Metal/Core ML/OpenVINO; `large-v3-turbo` is the right default (809M, 4 decoder layers, much faster, small degradation; weaker Thai/Cantonese).
- **faster-whisper** (MIT): CTranslate2, up to 4× faster, 8-bit, batched; Python-first.
- **Parakeet TDT 0.6B v3** (CC-BY-4.0): 25 European languages, punctuation, timestamps, up to 24 min/pass.
- **Canary 1B v2** (CC-BY-4.0): ASR + speech translation for 25/24 languages.
- **Nemotron 3.5 ASR** (OpenMDW-1.1): 0.6B, 40 locales, streaming; **NeMo-Speech.cpp** (Apache-2.0) is a native C++/ggml runtime with Parakeet, Nemotron, Sortformer diarization and VAD.
- **Moonshine** (MIT for current models): low-end/streaming English; 34M model for previews.
- **Kyutai STT** (CC-BY-4.0 weights, Apache-2.0 code): 500 ms–2.5 s streaming, production Rust server; batch not its focus.

**Implication:** keep whisper.cpp as the default; add a native sidecar for Parakeet/Nemotron only after Phase 2; avoid Python in the core.

### 4.2 VAD, diarization, alignment

- **Silero VAD v6** (MIT): fewer errors than v5; weakness on music; already partly present in SubForge (v5.1.2 model).
- **pyannote community-1** (MIT code, CC-BY-4.0 gated weights): best offline diarization, exclusive mode, 2026 release.
- **Nemotron 3 Diarization** (OpenMDW-1.1): 99M, up to 8 speakers, streaming, native via NeMo-Speech.cpp; best fit for a GPL desktop app.
- **sherpa-onnx** (Apache-2.0): portable diarization/ASR/VAD; easier packaging, lower accuracy than pyannote.
- **ffsubsync** (MIT): VAD speech masks + FFT cross-correlation + framerate search; the algorithm to reimplement.
- **Sushi** (MIT, Python 2.7, 2022): per-line audio matching; reimplement the idea, not the code.
- **forced-alignment-rs** (Apache-2.0): wav2vec2 CTC via candle, word timings/scores, English-only today.
- **stable-ts** archived May 2026; **aeneas** AGPL-3.0 and stale—avoid linking.

### 4.3 Subtitle standards and QC

- **Netflix TTSG**: 42 chars/line (Arabic), max 2 lines, 5/6 s min, 7 s max, 20 CPS adult/17 kids, 2-frame gaps; December 2025 update moved some guides to 42 and revised SDH/speaker ID.
- **BBC**: 160–180 wpm, ~37 chars/line broadcast, 68% frame width online, ~0.3 s/word.
- **IMSC 1.1** (W3C REC 2018) widely deployed; **IMSC 1.3** became a REC in May 2026; **EBU-TT-D** (Tech 3380) for online distribution.
- **libass** (ISC) reference ASS renderer; **JASSUB** (MIT) for browser; **imscJS** (BSD-2) for IMSC preview.
- Deterministic QC first; LLM review only as a flagging layer.

### 4.4 OCR `[verified repos]`

- **PaddleOCR 3.3 / PP-OCRv5** (Apache-2.0): 109 languages, strong multilingual recognition; PaddleOCR-VL is overkill for frames.
- **VideOCR** is Tesseract-based in practice and slow (README: 3 min for a 20 s video on a dual-core laptop); a warning about frame sampling, not a design.
- Subtitle Edit's OCR stack (Tesseract/nOCR/Apple Vision/LLM + Blu-ray/VobSub/PGS) is the product reference.
- Hardcoded extraction is a pipeline: detect text regions → crop/upscale → OCR → dedupe frames → reconstruct timings → spellcheck/review.

### 4.5 LLM translation quality

- Context beats model size: movie metadata (title, synopsis, genre) improved subtitle translation across GPT-3.5/4o/LLaMA-3 in a 2025 ACL study ([ACL SRW 2025](https://aclanthology.org/2025.acl-srw.22/)).
- Pipeline: term extraction/glossary → context-window batching with stable IDs → constrained JSON output → deterministic QA → optional LLM review → consistency memory across episodes.
- Local models: Qwen3 4B/8B (Apache-2.0) fit ~3–4/5–6 GB VRAM quantized; good enough for privacy-sensitive drafts.
- Avoid: cue-by-cue prompts, whole-episode dumps, back-translation as the only metric.

### 4.6 Audio and packaging

- EBU R128 loudness (`loudnorm`) before ASR/export; dialogue-weighted 5:1 downmix via `pan` (center channel carries dialogue) instead of naive `-ac 2`.
- Tauri 2.13 updater supports signed static JSON + GitHub Releases (already used); sidecars isolate FFmpeg/whisper/NeMo crashes; model manager needs resumable downloads, SHA-256, disk checks, CPU fallback.
- Windows code signing (~$129/yr OV, ~$349/yr EV) and macOS notarization ($99/yr) are trust costs, not features.

---

## 5. Arabic market and economics

### 5.1 Market `[reported, with estimates]`

- 348M internet users in the Arab world, 70.2% penetration, 62.8% under 35 ([Bayt report](https://baytmagazine.com/report-arab-world-hits-record-348m-internet-users-in-2024)).
- MENA streaming $1.5B in 2025, 27M SVOD subscriptions; Shahid 4.4M, Netflix 3.0M, StarzPlay 2.3M ([Omdia](https://omdia.tech.informa.com/pr/2025/may/svod-growth-to-drive-mena-streaming-market-past-1point5-billion-dollars-in-2025)).
- Saudi Arabia: 43% piracy, 35% account sharing ([Senal News](https://senalnews.com/en/data/saudi-arabias-streaming-boom-undermined-by-piracy-and-account-sharing)).
- Media localization buyer spend $2.97B in 2022, +11% ([Slator](https://slator.com/resources/how-big-is-the-market-for-subtitling/)).
- Arabic share of localization is an estimate (~3–5% → $90–150M), not a published figure.

### 5.2 Why Arabic is hard `[verified guides/papers]`

- Netflix mandates MSA and 42 chars/line ([Arabic TTSG](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215517947)); viewers complain that dialect audio is neutralized.
- Whisper Arabic WER: ~16–18% on broadcast/Common Voice, ~34.6% on noisy MASC, ~56% on Saudi SADA ([study](https://arxiv.org/html/2412.13788v1)); older models ~83% on Moroccan MGB-5.
- RTL failures: reversed letters, unjoined glyphs, misplaced punctuation, numbers at the wrong end, left alignment; encoding (Windows-1256/ANSI) and burn-in boxes.
- Subscene shut down in May 2024 (~90 GB, ~700k files), scattering the largest Arabic archive ([Al-Araby](https://www.alaraby.co.uk/entertainment_media/%D9%85%D9%88%D9%82%D8%B9-subscene-%D9%88%D8%AF%D8%A7%D8%B9%D8%A7%D9%8B-%D9%84%D9%8090-%D8%BA%D9%8A%D8%BA%D8%A7-%D8%A8%D8%A7%D9%8A%D8%AA-%D9%85%D9%86-%D8%A7%D9%84%D8%AA%D8%B1%D8%AC%D9%85%D8%A7%D8%AA)).

### 5.3 Pricing benchmarks

| Product | Arabic | Price |
|---|---|---|
| Otter Pro | "coming soon" | $16.99/mo, $8.33/mo annual |
| Descript | No (25 languages) | $16–$50/person/mo |
| Rev | AI yes; human from English | From $25.49/seat/mo; Arabic human $10.49/min |
| Sonix | Yes | $10/hour; $25/mo for 5 hours |
| Happy Scribe | Yes | $17/mo (120 min); extra $0.20/min; human Arabic $2.80/min |
| Sutoor (Saudi) | Yes | SAR 19.99/mo (~$5.33) for 10 hours |
| Sada (Saudi, on-device) | Yes | SAR 12.99/week or SAR 179.99 once (~$48) |
| OpenAI Whisper API | Yes | $0.003–$0.006/min |

**Conclusion:** retail AI transcription is priced 30–70× API cost; human Arabic 400–500×. SubForge should sell **draft + QA + privacy**, not "replace humans".

### 5.4 GPL-compatible business

- Sell hosted convenience, support, setup and team/audit services; the desktop remains free.
- GPL's SaaS gap permits a proprietary hosted service (AGPL would not); do not dual-license without a CLA and clean IP (MKVToolNix/FFmpeg GPL components block it).
- Distribution: AUR/Flathub/winget are free; Microsoft Store allows GPL; Apple App Store is incompatible with GPLv3 DRM (ship notarized DMG).
- Payments: Paddle 5% + $0.50; Stripe unavailable in Saudi/Egypt (2026); use a merchant of record with Mada/Fawry/STC Pay.
- Model licences: bundle only MIT/Apache-2.0; Llama has a 700M-MAU clause; Gemma has use restrictions; avoid CC-BY-NC diarization weights in a GPL distribution.

---

## 6. What the evidence implies

1. **Sync, not transcription, is the wedge.** Every community converges on timing; a confident, auditable fit is worth more than another Whisper wrapper.
2. **Treat ASR as a draft with known defects.** Detection and diff views matter more than a bigger model.
3. **Structure-preserving translation is non-negotiable.** Validate IDs/counts/timestamps; glossary; fail loudly.
4. **RTL is a product line.** Shaping, bidi, punctuation, encoding, preview, CPS and fonts are all missing in incumbents.
5. **Dialect handling is unserved.** MSA-only is an industry convention users complain about; a register option is novel.
6. **Automation must be auditable.** Hanging queues, blank files and silent offsets are the failure modes to design against.
7. **One installer wins.** The dependency wall (ffmpeg + Python + CUDA) is where non-technical users leave.
8. **Price against $10.49/minute.** Local-first, no meter, BYOK is defensible for indie filmmakers, Arabic creators and homelab users.

---

## 7. Open research questions

- Which Arabic dialect pairs have the best cost/quality trade-off with current LLMs? (Need a licensed eval set.)
- Does libass rendering match mpv/Plex/Jellyfin closely enough for a WYSIWYG promise? (Screenshot matrix needed.)
- Can Nemotron diarization run acceptably on CPU for 2–4 speakers? (Benchmark on 8-core/16 GB.)
- What is the real manual-fix rate for current SubForge output vs. Bazarr/Subgen? (Instrument a 50-episode benchmark.)
- Will *arr users accept a second service beside Bazarr, or does SubForge need a Bazarr provider plugin? (Interview 10 users.)
- Is Flathub viable with bundled FFmpeg/MKVToolNix and model downloads? (Test sandbox/portals.)

---

*Sources are inline. Prices, model names and licences change; re-verify before publishing claims or shipping bundles.*
