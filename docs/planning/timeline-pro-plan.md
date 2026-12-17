# Pro editing timeline (branch `feat/timeline-pro` off `fix/editor-timeline-teleport`)

Status: plan for an AI implementer, reviewed by the orchestrating agent. **No release, no tag, no
merge to `main`, no push until the owner says «نزل».**

Goal: the Editor's default **Timeline** layout becomes a real editing timeline for episodic work —
select/razor tools, split, edge trim and move with snapping, ripple delete, markers, J/K/L shuttle,
zoom to fit and to selection, a minimap, undo for every document edit, and rendering that stays
smooth on a two-hour episode with thousands of cues.

The **Classic** layout keeps its current waveform panel and behaviour. Nothing about it changes.

---

## 0. Ground rules

| Rule | Detail |
|---|---|
| Repository | `/home/updullah/Documents/Projects/subforge`. Never work in `/home/updullah/Projects/subforge` (a stale checkout). |
| Branch | `feat/timeline-pro`, created from `fix/editor-timeline-teleport` (commit `103bc21`). Never commit on `main`, `feat/editor` or `feat/ia-restructure`. |
| Never push | No push, no PR, no merge, no tag, no version bump, no release. |
| Untouchable | `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/Cargo.toml.bak.2026-12-13-portal` are the owner's uncommitted portal work. Never stage, commit, edit or revert them. Never run `cargo` or `tauri build`. |
| No backend | Nothing under `src-tauri/`, `crates/`, `server/`, `scripts/`. The subtitle file format, encoding handling and save path stay exactly as they are. |
| No dependencies | No `package.json` / `package-lock.json` change. |
| No Teleport | **Never use `<Teleport>` with a target rendered by the same component.** That caused the "cannot leave the Editor" regression. Conditional rendering must use `v-if`. |
| Existing tests | Never change or delete an existing assertion. You may **append** new `it(...)` blocks to `src/stores/editorStore.test.ts`. |
| No drive-by fixes | Leave unrelated code alone and list what you noticed. |
| i18n parity | Every new key goes into **both** `src/i18n/en.json` and `src/i18n/ar.json`, with the Arabic strings given below. |
| RTL | Logical utilities only (`ms-`, `me-`, `ps-`, `pe-`, `start-`, `end-`, `border-s`, `border-e`). Time values stay `dir="ltr"` with ASCII digits, as today. |
| Design tokens | Reuse existing classes and tokens. No new colours or fonts beyond what the timeline needs, and keep the existing track colours. |

### Verification after every commit

```bash
npx vue-tsc --noEmit   # clean
npm run lint           # clean
npm test               # 194 existing tests pass; new tests may be added
npm run build          # succeeds
grep -n "Teleport" src/views/EditorView.vue src/components/editor/Timeline.vue   # no output
```

---

## 1. What exists today

`src/components/editor/WaveformTimeline.vue` (621 lines) renders a ruler, three tracks (Subtitle,
Video, Audio) with headers, subtitle clips with text and draggable edges, chapter markers, a playhead
and a footer range slider. It supports wheel pan, zoom through the `zoom` prop, edge trim and move
committed once on pointer-up, and double-click seek. It renders only cues inside the viewport, but
finds them with a linear `filter` and redraws the audio canvas from a `deep` watch on `cues`.

`src/stores/editorStore.ts` has `editCue`, `addCue`, `deleteCue`, `offset`, `retime`,
`setCueFromPlayhead`, `select`, `setCurrent`, `fitZoom`, `zoom`, `maxZoom`, `chapters` with
add/update/remove/rename/replace, and a snapshot undo stack capped at 100 entries. It has **no**
split, ripple delete, snapping or markers.

`src/views/EditorView.vue` owns selection sets, the row context menu, playback (`seek`, `togglePlay`,
`playbackRate`) and the keyboard handler at `onKeydown`, which already covers `Ctrl/Cmd+S`, `Space`,
`T`, `Ctrl/Cmd+Z`, `Ctrl/Cmd+Y`, `Delete`/`Backspace` and the arrow keys, and which suppresses
single-key shortcuts while typing or while a modal is open.

---

## 2. Files

| File | Change |
|---|---|
| `src/utils/timelineMath.ts` | **new** — pure helpers: snap resolution, visible-range search, split-text rule |
| `src/utils/timelineMath.test.ts` | **new** |
| `src/stores/editorStore.ts` | add `splitCue`, `rippleDelete`, `markers` + CRUD, `convertMarkerToChapter` |
| `src/stores/editorStore.test.ts` | **append** new cases only |
| `src/components/editor/Timeline.vue` | **new** — the pro timeline |
| `src/components/editor/Timeline.test.ts` | **new** |
| `src/components/editor/EditorToolbar.vue` | add tool buttons; append to `EditorToolbar.test.ts` |
| `src/views/EditorView.vue` | render `Timeline` in the Timeline layout, wire events, add shortcuts, markers panel |
| `src/components/editor/WaveformTimeline.vue` | **do not touch** — the Classic layout keeps it |
| `src/i18n/en.json`, `src/i18n/ar.json` | new `editor.*` keys |

---

## 3. Phase T1 — store operations and pure helpers

Commit: `feat(editor): add split, ripple delete and markers to the editor store`

1. `src/utils/timelineMath.ts`, pure and framework-free:
   - `visibleRange(sorted, viewStartMs, viewEndMs)`: binary search over cues sorted by `startMs`,
     returning `[firstIndex, lastIndex]` of cues that overlap the window, including one cue on each
     side for partially visible clips.
   - `resolveSnap(targetMs, candidates, thresholdMs)`: returns `{ ms, snapped }` for the nearest
     candidate within the threshold, otherwise `{ ms: targetMs, snapped: false }`.
   - `splitText(text, ratio)`: splits at the whitespace boundary nearest to `ratio` of the character
     count; returns `[first, second]`. With no whitespace it returns `[text, ""]`. It never drops or
     reorders characters.
2. `editorStore.ts`:
   - `splitCue(id, atMs)`: one history entry. The cue becomes two cues, `sourceIndex` preserved on
     both, first ends at `atMs`, second starts at `atMs`, second inherits `comment`. Text is divided
     with `splitText` at the time ratio. Rejects `atMs` outside `(startMs, endMs)` by returning
     `null` and changing nothing.
   - `rippleDelete(ids)`: one history entry. Deletes the cues, then shifts every cue that starts at
     or after the earliest deleted `startMs` earlier by the **sum of the deleted durations**, clamped
     at 0. Returns the number of cues removed.
   - `markers`: `ref<Array<{ id: string; timeMs: number; label: string }>>`, session only, never
     written to the subtitle file and never part of the undo history. Add `addMarker(timeMs, label?)`,
     `updateMarker(id, patch)`, `removeMarker(id)`, `clearMarkers()`.
   - `convertMarkerToChapter(id)`: creates a chapter at the marker's time and removes the marker.
   - `resetDocument()` clears markers too.
3. Tests: split inside/outside a cue, text split with and without whitespace, undo restoring the
   original cue exactly, ripple delete shifting later cues and clamping at zero, markers CRUD
   leaving the undo stack untouched, convert-marker-to-chapter.

---

## 4. Phase T2 — the `Timeline.vue` component

Commit: `feat(editor): build the pro timeline component`

`Timeline.vue` replaces `WaveformTimeline` **in the Timeline layout only**. It keeps the visual
language of the current timeline (same track colours, header width, ruler, playhead, clip styling)
and adds:

1. **Rendering.** Find visible cues with `visibleRange`, never a linear filter. Redraw the audio
   canvas only when `peaks`, `sampleMs`, `zoom`, the viewport start or the host width change — never
   from a deep watch on `cues`. Keep the ResizeObserver.
2. **Snapping.** While trimming or moving a clip, snap to the playhead, to other cue edges, and to
   chapter and marker times, within 8 px converted to milliseconds at the current zoom. Show a
   vertical guide at the snapped position. Holding `Alt` disables snapping for that gesture.
3. **Tools.** `tool` prop: `"select"` (move, trim, double-click seek — today's behaviour) or
   `"razor"` (clicking a clip emits `split-cue` at the click position; the cursor shows a blade).
4. **Markers.** Render marker flags on the ruler; clicking one seeks. Emit `add-marker` on
   double-click of the ruler.
5. **Minimap.** A row under the tracks showing the whole duration: cue ticks, chapter and marker
   ticks, the current viewport as a draggable window, and the playhead. Clicking or dragging moves
   the viewport. It replaces the footer range slider in this component.
6. **Zoom.** Emit `update:zoom` for `Ctrl/Cmd+wheel` zoom anchored at the pointer, and emit
   `zoom-to-selection` from a footer button. `fit` stays available.

Props: `peaks`, `sampleMs`, `durationMs`, `cues`, `chapters`, `markers`, `currentMs`, `selectedId`,
`zoom`, `videoTitle`, `tool`, `snapping`.
Emits: `seek`, `select`, `update-cue` (once per gesture, as today), `split-cue`, `add-marker`,
`update:zoom`, `zoom-to-selection`, `viewport-change`.

The component is a single root element, with no Teleport and no portal.

---

## 5. Phase T3 — wiring, tools, shortcuts, markers panel

Commit: `feat(editor): wire the timeline tools, shortcuts and markers`

1. `EditorView.vue`: render `<Timeline>` in the Timeline-layout block (where `WaveformTimeline`
   currently sits, still `v-if="layoutMode !== 'classic'"`); keep the Classic block on
   `WaveformTimeline` unchanged. Handle the new events: `split-cue` → `editor.splitCue`, `add-marker`
   → `editor.addMarker`, `update:zoom` → clamp to `editor.maxZoom`, `zoom-to-selection` → zoom so the
   selected cue fills the viewport.
2. `EditorToolbar.vue`: add tool buttons — Select, Razor, Snapping (with active state), Split at
   playhead, Ripple delete, Add marker. They emit events; state stays in `EditorView`.
3. Shortcuts in `onKeydown`, all suppressed while typing or while a modal is open, exactly like the
   existing single-key shortcuts:

   | Key | Action |
   |---|---|
   | `V` / `C` | Select tool / Razor tool |
   | `Ctrl/Cmd+K` | Split at playhead: the selected cue, else the cue under the playhead |
   | `Shift+Delete` | Ripple delete the selected rows |
   | `N` | Toggle snapping |
   | `M` | Add a marker at the playhead |
   | `Alt+Left` / `Alt+Right` | Jump to the previous / next marker |
   | `J` / `K` / `L` | Shuttle: `K` pauses, `L` plays forward and cycles 1× → 2× → 4×, `J` steps backward at increasing speed |
   | `Ctrl/Cmd+0` | Zoom to fit |

   `Delete` without `Shift` keeps its current plain-delete behaviour.
4. A **Markers** panel in the right aside, next to Chapters: list with label, time, rename, delete,
   and "Convert to chapter".
5. i18n keys, EN / AR:

   | Key | EN | AR |
   |---|---|---|
   | `editor.toolSelect` | Select | تحديد |
   | `editor.toolRazor` | Razor | شفرة |
   | `editor.splitAtPlayhead` | Split at playhead | تقسيم عند المؤشر |
   | `editor.rippleDelete` | Ripple delete | حذف مع إغلاق الفجوة |
   | `editor.snapping` | Snapping | التقاط مغناطيسي |
   | `editor.snappingOn` | Snapping on | التقاط مغناطيسي مفعّل |
   | `editor.snappingOff` | Snapping off | التقاط مغناطيسي متوقّف |
   | `editor.markers` | Markers | العلامات |
   | `editor.addMarker` | Add marker | أضف علامة |
   | `editor.markerName` | Marker name | اسم العلامة |
   | `editor.convertToChapter` | Convert to chapter | تحويل إلى فصل |
   | `editor.zoomToSelection` | Zoom to selection | تكبير على التحديد |
   | `editor.minimap` | Overview | نظرة عامة |
   | `editor.timelineToolsHint` | V select · C razor · Ctrl+K split · Shift+Del ripple · N snapping · M marker · J K L shuttle | V تحديد · C شفرة · Ctrl+K تقسيم · Shift+Del حذف مع إغلاق الفجوة · N التقاط · M علامة · J K L تقديم وتأخير |

---

## 6. Phase T4 — regression guard and scale

Commit: `test(editor): guard the editor mount and timeline scale`

1. **Mount/unmount smoke test.** Add `src/views/EditorView.test.ts` that mounts `EditorView` with
   `../api/client` mocked (`isTauri: () => true`, `apiInvoke` stubbed) and the editor store seeded
   with a video path, a duration and cues. Assert that it mounts without console errors or Vue
   warnings, that the timeline renders, and that `wrapper.unmount()` completes without throwing.
   This is the guard for the "cannot leave the Editor" class of bug.
2. **Scale test.** In `Timeline.test.ts`, mount with 3,000 synthetic cues over two hours and assert
   the number of rendered `.subtitle-clip` elements stays under 200, and that `visibleRange` is used
   (no full-array filter in the render path).
3. Re-run the full verification.

---

## 7. Out of scope — do not implement

- Video or audio clip editing, reordering or cutting on their own tracks.
- Writing markers into the subtitle file or into the MKV.
- Changing the cue model, the save path, encoding handling or the Rust commands.
- Changing the Classic layout or `WaveformTimeline.vue`.
- Track mute, lock, solo or keyframes.
- Drag-and-drop of files onto the Editor.

---

## 8. Report back

1. `git log --oneline fix/editor-timeline-teleport..HEAD` and `git diff --stat`.
2. The tail of each verification command, including the Teleport grep.
3. Anything skipped and why; anything noticed but deliberately not changed.
4. Confirmation that only the files in §2 changed, that no existing test assertion was modified, and
   that the three `src-tauri` entries are still uncommitted and untouched.
