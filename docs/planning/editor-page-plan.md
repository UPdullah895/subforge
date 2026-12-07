# Editor page — plan rev 2 (branch `feat/editor`, no release until «نزل»)

Status: **reviewed by MiniMax M4 — verdict «تحتاج تعديلات»; the 14 mandatory fixes are folded
in below.** No code has been written for the editor. The five scoping questions timed out, so
the recommended defaults are treated as a **working contract** the owner can veto before the
first commit.

## 0. Working contract (defaults; owner may change)

1. Name: **Editor / المحرر**.
2. Old pages: Editor is additive; Subtitles, Audio, Speech to Text and Translate remain visible.
3. v1 scope: open a video + subtitle, play with subtitle overlay, edit cues, save, sync, translate
   and transcribe. ASS style authoring/OCR/blank-document authoring are v2.
4. Video: native HTML5 first; try remux, then H.264/AAC proxy when playback fails.
5. Waveform: real peaks, seek, zoom, drag cue boundaries.

## 1. Goal

One workspace for a subtitle file and its video: preview + subtitle overlay on the left, waveform
and cue lanes, editable cue table under the video, and translation/transcription in place. The
four file-oriented pages stay as fallbacks until the owner approves replacement.

## 2. Layout

```
┌────────────────────────────────────────────────────────────────────────────┐
│ Toolbar: Open video | Open subtitle | Save | Undo/Redo | Play | Translate   │
│          Transcribe | Sync | Zoom | Inspector                              │
├──────────────────────────────────────────────┬─────────────────────────────┤
│ Video + subtitle overlay (cues from memory)  │ Waveform + cue lanes        │
│                                              │ ruler / playhead / zoom     │
├──────────────────────────────────────────────┤                             │
│ Cue table (virtualised)                      │ Cue inspector               │
│ # | Start | End | Dur | Text                 │ times, style, warnings      │
├──────────────────────────────────────────────┴─────────────────────────────┤
│ Status: 00:12:34.567 · cue 42 · CPS 4.1 · dirty/saved                      │
└────────────────────────────────────────────────────────────────────────────┘
```

- **The subtitle overlay is mandatory in phase 1.** Embedded MKV subtitle tracks are not rendered
  by WebKit; drawing the cues from the document is the only preview that matches what is edited.
- Waveform is horizontal inside the right panel (the KDE reference uses a vertical strip). Time is
  always LTR, even in the Arabic UI; text follows Arabic direction rules.
- Table sits under the video, not under the waveform, so text keeps a readable width.
- Splitter is resizable; right panel collapses. Empty state is a drop zone and two buttons.
- RTL: labels/text RTL; time cells LTR; numeric locale formatting is **not** used in time cells.

## 3. Document model

```ts
interface EditorCue {
  id: string;
  startMs: number;
  endMs: number;
  text: string;
  originalText?: string;   // translation session only; not serialized
  style?: string;          // ASS style name
  actor?: string;
  layer?: string;
  effect?: string;
}

interface EditorDocument {
  videoPath: string | null;
  subtitlePath: string | null;
  format: "srt" | "ass" | "ssa" | "vtt";
  encoding: "utf-8" | "utf-8-bom" | "cp1256" | "iso-8859-6" | string;
  bom: boolean;
  lineEnding: "lf" | "crlf";
  assHeaderRaw: string | null;   // [Script Info], [V4+ Styles], etc., preserved verbatim
  vttHeaderRaw: string | null;   // STYLE/NOTE/REGION blocks
  cues: EditorCue[];
  durationMs: number;
  sourceFingerprint: { size: number; mtimeMs: number; hash?: string };
  warnings: string[];
}
```

- Selection is **view state**, not part of the document/history: `Set<id>` plus anchor/focus.
- Playback, zoom, scroll and panel layout are view state.
- History is a patch/undo stack with a **saved checkpoint** and a per-cue content hash. `dirty`
  is derived (`currentHash != savedHash`), so undoing back to the saved point clears it.
- Gesture IDs, not a 500 ms timer, coalesce drags/typing; typing breaks at blur, selection change,
  save and undo. Cap history by bytes as well as entries.
- Time invariants: sorted by start with a stable tie-break, end ≥ start, no negatives; out-of-media
  cues are flagged. Offsets below zero clamp with a visible warning, never silently drop cues.

## 4. Backend and security

**No command accepts a free path from the renderer.** A Rust-side path registry is populated only
by native dialogs/drop events the app initiated; commands take a registry token. Canonicalise,
reject non-regular files, cap the registry, and `forbid_file` on close.

New `src-tauri/src/commands/editor.rs`:

| Command | Notes |
|---|---|
| `editor_pick_video` / `editor_pick_subtitle` | native dialog in Rust; register path, return token + metadata |
| `editor_register_drop(path)` | only for a path from a Tauri drop event the app initiated; canonicalise |
| `editor_probe(token)` | ffprobe with bounded probesize/analyzeduration; duration, codecs, tracks, start_time |
| `editor_media_url(token)` | allow exactly the registered file/proxy in the asset scope |
| `editor_prepare_preview(token)` | remux first; transcode only if needed; progress + cancellable |
| `editor_waveform(token, audio_track, lod)` | ffmpeg → raw peaks (no JSON floats); cached |
| `editor_load_subtitle(token)` | core parser + encoding/BOM/line-ending/header raw + warnings |
| `editor_save_subtitle(token, format, cues, encoding, …)` | validate, backup, atomic write |
| `editor_translate_cues(texts, options)` | reuse core; strip inline tags before sending; validate every batch |
| `editor_transcribe(token, audio_track, options)` | reuse the job pipeline; return cues, not a side file |

Security:
- ffmpeg gets `-protocol_whitelist file,pipe`, absolute regular-file paths, and never shell text.
- Reject playlist/concat inputs and non-regular files.
- Every ffmpeg child is tracked in a central registry, killed on cancel/exit; partial cache files
  are removed.
- Asset scope: no `**`; only registered files. Verify Range/seek on WebKitGTK with a multi-GB file
  and the real CSP (`media-src asset: http://asset.localhost`). If Range fails, use a custom URI
  scheme with Range + allow-list instead of the asset protocol.
- The server/web build shows a clear “editor is desktop-only” notice; it must not render a broken
  player or call missing Tauri commands.

## 5. Media and timeline

- **Probe is a hint, not a guarantee.** Playability is (container × codec × platform). Try native
  playback; on `error` or a short timeout fall back. H.264/AAC is the baseline, not a promise.
- Order: (1) native; (2) **remux** `-c copy` to MP4; (3) transcode proxy with H.264/AAC, short GOP
  (`-g 48`), `+faststart`, explicit resolution/bitrate, progress/ETA; (4) “continue without video”
  after a clear warning.
- One canonical timeline. ffmpeg outputs start at 0 while the source `start_time` may not; store the
  offset explicitly and map PTS → editor time → cue time. Never mix both bases.
- Cache proxy/peaks under `~/.cache/subforge/preview/<sha256(path+size+mtime+decoder-version)>`;
  purge at 30 days/2 GB; concurrent requests share one job.

## 6. Waveform

- Decode to mono 8 kHz s16le (speech-oriented; note the 4 kHz ceiling), stream buckets in Rust.
- Return **raw bytes** (`Int16Array` via `tauri::ipc::Response`), not JSON floats.
- Pyramid: 20/100/500 ms buckets; draw O(pixels) at every zoom.
- Zoom defined in **pixels/second**, max ≥ 200; fit-to-window; scroll with wheel/Shift+wheel.
- Canvas has two layers: cached waveform bitmap + overlay (playhead, cue blocks, drag preview).
  Rebuild the bitmap only on zoom/scroll/resize; overlay updates coalesced in rAF; do not re-render
  the table during a drag.
- Add RMS so silence can be detected and cues can snap to speech edges (at least a v1.1 hook).
- Cache key includes container size, mtime, track and decoder version; binary cache + cleanup.

## 7. Table and keyboard

- Virtualised rows; fixed row height with two text lines, expansion while editing (chosen now).
- Focus survives row recycling; commit on unmount; Escape cancels; IME composition is never
  committed mid-composition.
- Keys: Enter = commit cue, Ctrl+Enter = newline in text, Tab = next cell, Escape = cancel,
  Delete only deletes cues when no cell editor is active.
- Time cells: LTR, ASCII, tabular numbers, no locale digit shaping. Text cells: direction by the
  dominant script, not blindly `dir="auto"` per row.
- Quality checks per cue: CPS (defined character count after stripping tags/whitespace), CPL,
  max lines, min/max duration, overlaps and gaps. CPS/CPL are v1; the rest can follow.
- Auto-follow playback does not scroll while a cell is being edited; use
  `requestVideoFrameCallback` for the active cue.

## 8. Open / save

- Detect encoding: BOM → strict UTF-8 → CP1256/ISO-8859-6 fallback with a prompt. Preserve BOM and
  original line endings; state any encoding change.
- ASS/SSA: preserve `[Script Info]`, `[V4+ Styles]`, comment events, Layer/Margin/Effect fields and
  the raw header. VTT: preserve STYLE/NOTE/REGION blocks and cue settings. Round-trip tests are a
  phase-1 exit gate.
- ASS centiseconds have a defined rounding rule and tests; warn that 1 ms is not representable.
- Save: validate invariants, refuse the video file or an unexpected extension, check external
  mtime/size/hash changes and ask, write a temp file in the same directory, fsync file + directory,
  rename, keep a `.orig` first copy and a `.bak` previous save, preserve permissions, handle
  symlinks explicitly.
- Unsaved guard: intercept window CloseRequested, prevent close, show an in-app modal; keep an
  autosave draft in the cache so a crash does not lose work.
- Sidecar discovery: on opening a video, look for `<stem>.<lang>.srt/ass/vtt` next to it and offer
  it. Recent files list, missing-file cleanup.
- If the old Subtitles page edits the same file, force a re-read on activation or share one document
  store; never let two in-memory copies silently overwrite each other.

## 9. Translation and transcription

- Strip `<i>`, `<font>`, `{\an8}` and `\N` before sending; restore/validate tags per batch.
- Verify count, order and tags on every response; retry a bad batch; never merge silently.
- Apply batch-by-batch with one undo entry, cancellation, concurrency limit, backoff, and a
  character/cost estimate before starting.
- `originalText` lives for the session only. After save/reopen the source toggle is empty; say so,
  or add a bilingual export in a later version. Define whether a second pass skips manually edited
  cues.
- Translation changes line length: re-wrap and warn on CPS/CPL; timings stay.
- Transcription inserts cues as one undo entry; “replace all” on a dirty document asks first;
  “append” past the media duration is flagged. Never write keys to events/logs.

## 10. Phases (revised)

| Phase | Deliverable | Exit gate |
|---|---|---|
| 0 | plan + M4 review + owner confirmation | no code before this |
| 1 | registry + dialogs, probe, open/load, table, native playback, **subtitle overlay**, save with encoding/headers/atomic write/unsaved guard/autosave draft, sidecar discovery | round-trip corpus + edit/save a real SRT/ASS |
| 2 | waveform peaks/cache/LOD, seek, zoom, drag boundaries, active cue | sync a mis-timed file on a real episode |
| 3 | remux/proxy fallback, embedded track picker, audio picker, Range proof | open an HEVC/MKV file |
| 4 | translation | translate a real file with Gemini/OpenCode |
| 5 | transcription | transcribe a short clip |
| 6 | keyboard/RTL/quality checks/recent/performance | 900×700 + 1080p, AR/EN, 2000 cues |
| 7 | sidebar/default-route change only on owner approval | old pages removed/hid only then |

Track picking moves ahead of waveform (phase 2/3 order is explicit), and probe data is passed to
the waveform command so no second selection is needed.

## 11. Tests

- Rust: probe classification, canonical timeline offsets, peak bucket math, cache key/cleanup,
  cancellation kills children and removes partials, save atomicity/backup/symlink/external change,
  path registry rejection.
- Corpus round-trip: SRT (BOM/CRLF/CP1256), ASS (styles/comments/tags), VTT (settings/NOTE/
  STYLE); malformed input does not panic; proptest for time parse/format and ASS rounding.
- Vue: cue operations, offset/clamp, dirty saved checkpoint, gesture coalescing, patch undo,
  selection outside document, time parsing, waveform pixel mapping, quality checks.
- Component: table focus/keyboard/IME, waveform drag/snap, toolbar disabled, unsaved modal.
- Integration: generated SRT + tiny MP4, edit/save/reopen; Range seek on a large file; 2,000 cues.
- `editorStore` must not import `@tauri-apps/api` directly; inject a command layer so headless
  tests do not need mocks everywhere.
- CI: existing suites + headless editor store; no GUI test in the required gate.

## 12. Performance budgets

- Probe < 2 s (bounded probesize/analyzeduration) for a 2-hour local file.
- First frame < 1.5 s for a playable MP4, measured on Linux/WebKitGTK; proxy generation has
  progress, ETA and cancel.
- Waveform cache hit < 300 ms; generation incremental and cancellable.
- 60 fps drag/scroll with 2,000 cues; canvas bitmap not rebuilt on pointermove.
- Memory < 350 MB for a two-hour file with waveform.

## 13. Risks

| Risk | Mitigation |
|---|---|
| Codec/container surprise | trial playback, remux before transcode, proxy fallback, clear status |
| Arbitrary file read via paths | Rust dialog registry, canonicalise, no free path args, no `**` scope |
| Range not supported | prove on WebKitGTK; custom URI scheme fallback |
| ASS/VTT corruption | preserve raw headers + round-trip corpus before phase 1 exits |
| Long-file waveform | raw bytes + LOD + binary cache + downsampled canvas |
| Lost work | saved checkpoint, autosave draft, CloseRequested guard, external-change check |
| Old/new pages overwrite each other | one document store or forced reload on activation |
| Translation destroys tags/order | strip/restore, per-batch validation, retry, undo |

## 14. MiniMax M4 review

Verdict: **«تحتاج تعديلات»**. The 14 mandatory changes are incorporated in the sections above:
path registry/security and ffmpeg whitelist; Range/CSP proof; trial playback + remux + proxy
params + canonical timeline; subtitle overlay; encoding/headers/round-trip; save hardening +
guard + autosave; dirty checkpoint + selection split + patch history; raw waveform bytes + LOD +
px/s zoom; process registry/cache key; time-cell direction/rounding; table keyboard contract;
translation tag validation/cost/originalText lifetime; CPS/CPL; phase-0 contract and phase order.

## 15. Open questions still needing the owner

1. Name: Editor / Tools / Workspace?
2. Old pages: visible, under “Legacy”, or replaced?
3. v1 scope: editing + sync + translate + transcribe, or also full ASS styles/OCR?
4. Video: native + remux/proxy, native only, or mpv?
5. Waveform: dragging boundaries, display only, or none?

The plan is ready to execute once these are confirmed; until then, no editor code, no version
bump, no tag/release.


## 16. Implementation status (branch `feat/editor`)

Implemented in the first working slice:

- Sidebar entry **Editor** (old pages remain visible) and a compact toolbar.
- Video probe, native `<video>` playback, subtitle overlay from the in-memory cues, and an
  automatic preview fallback command (remux first, transcode only when needed).
- Waveform peaks from ffmpeg, canvas ruler/cue lanes/playhead, click-to-seek, zoom and
  dragging cue boundaries.
- Virtualised-agnostic table for now (all rows; virtualisation remains a phase-6 optimisation),
  inline start/end/text editing, add/delete, set start/end from playhead, undo/redo, offset.
- Subtitle load/save through the core document model; existing cues are cloned by source index so
  ASS style/actor fields survive editing; new cues use format defaults. Atomic write and `.orig`
  backup are **not** all in this slice yet.
- Sidecar discovery (`movie.ar.srt`), audio-track picker for the waveform, embedded subtitle
  track extraction.
- Translate and Transcribe currently open the old pages (the editor panels are phase 4/5).
- Asset protocol enabled with an explicit scope and `bundleMediaFramework`; the Linux dev build
  needs `GST_PLUGIN_PATH` or the Tauri-fetched asset GStreamer plugin.
- Tests: editor store (4), editor backend (5), plus the existing suites; `vue-tsc`, lint and
  production build pass.

Known gaps against the M4 checklist that remain before release: path-token registry, Range/CSP
proof, raw waveform binary transport, ASS/VTT round-trip corpus, full save hardening/unsaved
modal, translation tag validation, and 2,000-cue virtualisation.
