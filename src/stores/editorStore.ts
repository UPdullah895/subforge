import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { apiInvoke } from "../api/client";
import { splitText } from "../utils/timelineMath";

export interface EditorStream {
  index: number;
  kind: string;
  codec: string;
  language?: string | null;
  title?: string | null;
  default: boolean;
}

export interface EditorMedia {
  path: string;
  durationMs: number;
  format: string;
  videoCodec?: string | null;
  audioCodec?: string | null;
  width?: number | null;
  height?: number | null;
  sizeBytes?: number | null;
  bitRate?: number | null;
  streams: EditorStream[];
  playable: boolean;
  videoSafe?: boolean;
  reason?: string | null;
}

export interface EditorCue {
  id: string;
  sourceIndex: number | null;
  startMs: number;
  endMs: number;
  text: string;
  comment: boolean;
}

export interface EditorSubtitleResponse {
  path: string;
  format: string;
  encoding: string;
  bom: boolean;
  cues: EditorCue[];
  warnings: string[];
}

export interface EditorChapter {
  id: string;
  timeMs: number;
  endMs: number;
  title: string;
}

export interface EditorMarker {
  id: string;
  timeMs: number;
  label: string;
}

export interface EditorWaveform {
  sampleMs: number;
  peaks: number[];
}

interface Snapshot {
  cues: EditorCue[];
  selectedId: string | null;
  markers: EditorMarker[];
  chapters: EditorChapter[];
}

const EMPTY_MEDIA: EditorMedia = {
  path: "",
  durationMs: 0,
  format: "",
  videoCodec: null,
  audioCodec: null,
  width: null,
  height: null,
  streams: [],
  playable: false,
  videoSafe: true,
  reason: null,
};

let nextId = 1;

function cloneCues(cues: EditorCue[]): EditorCue[] {
  return cues.map((cue) => ({ ...cue }));
}

function cloneMarkers(markers: EditorMarker[]): EditorMarker[] {
  return markers.map((marker) => ({ ...marker }));
}

function cloneChapters(chapters: EditorChapter[]): EditorChapter[] {
  return chapters.map((chapter) => ({ ...chapter }));
}

function cueJson(cues: EditorCue[]): string {
  return JSON.stringify(
    cues.map((cue) => [
      cue.sourceIndex,
      cue.startMs,
      cue.endMs,
      cue.text,
      cue.comment,
    ])
  );
}

export const useEditorStore = defineStore("editor", () => {
  const videoPath = ref<string | null>(null);
  const media = ref<EditorMedia>({ ...EMPTY_MEDIA });
  const subtitlePath = ref<string | null>(null);
  const subtitleFormat = ref("srt");
  const encoding = ref("utf-8");
  const cues = ref<EditorCue[]>([]);
  const selectedId = ref<string | null>(null);
  const currentMs = ref(0);
  const durationMs = ref(0);
  const zoom = ref(45);
  const maxZoom = computed(() => 200);
  const previewPath = ref<string | null>(null);
  const waveform = ref<EditorWaveform | null>(null);
  const chapters = ref<EditorChapter[]>([]);
  const markers = ref<EditorMarker[]>([]);
  const waveformLoading = ref(false);
  const loading = ref(false);
  const error = ref<string | null>(null);
  const savedJson = ref<string>("[]");
  const undoStack = ref<Snapshot[]>([]);
  const redoStack = ref<Snapshot[]>([]);

  const dirty = computed(() => cueJson(cues.value) !== savedJson.value);
  const canUndo = computed(() => undoStack.value.length > 0);
  const canRedo = computed(() => redoStack.value.length > 0);
  const selectedCue = computed(
    () => cues.value.find((cue) => cue.id === selectedId.value) ?? null
  );
  const activeCue = computed(
    () =>
      cues.value.find(
        (cue) => currentMs.value >= cue.startMs && currentMs.value < cue.endMs
      ) ?? null
  );

  function fail(e: unknown): void {
    error.value = e instanceof Error ? e.message : String(e);
  }

  function snapshot(): Snapshot {
    return {
      cues: cloneCues(cues.value),
      selectedId: selectedId.value,
      markers: cloneMarkers(markers.value),
      chapters: cloneChapters(chapters.value),
    };
  }

  function pushHistory(): void {
    undoStack.value.push(snapshot());
    if (undoStack.value.length > 100) undoStack.value.shift();
    redoStack.value = [];
  }

  function restore(state: Snapshot): void {
    cues.value = cloneCues(state.cues);
    selectedId.value = state.selectedId;
    markers.value = cloneMarkers(state.markers);
    chapters.value = cloneChapters(state.chapters);
  }

  async function openVideo(path: string): Promise<void> {
    loading.value = true;
    error.value = null;
    const previousVideo = videoPath.value;
    try {
      const info = await apiInvoke<EditorMedia>("editor_probe", { path });
      videoPath.value = info.path;
      media.value = info;
      durationMs.value = info.durationMs;
      zoom.value = info.durationMs > 45_000 ? 45 : Math.max(0.1, Math.min(200, 900 / Math.max(1, info.durationMs / 1000)));
      previewPath.value = null;
      if (previousVideo && previousVideo !== info.path) {
        clearSubtitles();
        chapters.value = [];
      }
      // A sidecar subtitle is the common case; do not overwrite one already open.
      if (!subtitlePath.value) {
        try {
          const sidecar = await apiInvoke<string | null>("editor_find_sidecar", {
            video: info.path,
          });
          if (sidecar) await openSubtitle(sidecar);
        } catch {
          // Sidecar discovery is a convenience, never a failure.
        }
      }
    } catch (e) {
      fail(e);
    } finally {
      loading.value = false;
    }
  }

  async function openSubtitle(path: string): Promise<void> {
    error.value = null;
    try {
      const loaded = await apiInvoke<EditorSubtitleResponse>("editor_load_subtitle", {
        path,
      });
      subtitlePath.value = loaded.path;
      subtitleFormat.value = loaded.format;
      encoding.value = loaded.encoding;
      cues.value = loaded.cues;
      savedJson.value = cueJson(cues.value);
      selectedId.value = cues.value[0]?.id ?? null;
      undoStack.value = [];
      redoStack.value = [];
    } catch (e) {
      fail(e);
      throw e;
    }
  }

  async function save(path?: string): Promise<EditorSubtitleResponse | null> {
    const target = path ?? subtitlePath.value;
    if (!target) {
      error.value = "choose a subtitle path before saving";
      return null;
    }
    error.value = null;
    try {
      const ordered = [...cues.value].sort((a, b) => a.startMs - b.startMs || a.endMs - b.endMs);
      const saved = await apiInvoke<EditorSubtitleResponse>("editor_save_subtitle", {
        request: {
          path: target,
          sourcePath: subtitlePath.value,
          format: subtitleFormat.value,
          videoPath: videoPath.value,
          cues: ordered.map((cue) => ({
            id: cue.id,
            sourceIndex: cue.sourceIndex,
            startMs: cue.startMs,
            endMs: cue.endMs,
            text: cue.text,
            comment: cue.comment,
          })),
        },
      });
      subtitlePath.value = saved.path;
      subtitleFormat.value = saved.format;
      cues.value = saved.cues;
      savedJson.value = cueJson(cues.value);
      return saved;
    } catch (e) {
      fail(e);
      return null;
    }
  }

  async function loadWaveform(path?: string, audioTrack?: number): Promise<void> {
    const source = path ?? videoPath.value;
    if (!source) return;
    waveformLoading.value = true;
    error.value = null;
    try {
      const result = await apiInvoke<EditorWaveform>("editor_waveform", {
        path: source,
        audioTrack,
      });
      waveform.value = result;
    } catch (e) {
      waveform.value = null;
      fail(e);
    } finally {
      waveformLoading.value = false;
    }
  }

  async function preparePreview(force = false): Promise<string | null> {
    if (!videoPath.value) return null;
    loading.value = true;
    error.value = null;
    try {
      const result = await apiInvoke<{ path: string; mode: string }>(
        "editor_prepare_preview",
        { path: videoPath.value, force }
      );
      previewPath.value = result.path;
      return result.path;
    } catch (e) {
      fail(e);
      return null;
    } finally {
      loading.value = false;
    }
  }

  function replaceCues(next: EditorCue[]): void {
    cues.value = cloneCues(next);
  }

  function clearSubtitles(): void {
    subtitlePath.value = null;
    cues.value = [];
    selectedId.value = null;
    savedJson.value = "[]";
    undoStack.value = [];
    redoStack.value = [];
  }

  function addChapter(timeMs = currentMs.value, endMs = timeMs + 5000): void {
    const start = Math.max(0, Math.round(timeMs));
    const end = Math.max(start, Math.round(endMs));
    pushHistory();
    chapters.value.push({
      id: `chapter-${nextId++}`,
      timeMs: start,
      endMs: end,
      title: `Chapter ${chapters.value.length + 1}`,
    });
    chapters.value.sort((a, b) => a.timeMs - b.timeMs);
  }

  function updateChapter(
    id: string,
    patch: Partial<Pick<EditorChapter, "timeMs" | "endMs" | "title">>
  ): void {
    const chapter = chapters.value.find((entry) => entry.id === id);
    if (!chapter) return;
    const timeMs =
      patch.timeMs !== undefined ? Math.max(0, Math.round(patch.timeMs)) : chapter.timeMs;
    const endMs =
      patch.endMs !== undefined
        ? Math.max(timeMs, Math.round(patch.endMs))
        : chapter.endMs;
    const title = patch.title !== undefined ? patch.title : chapter.title;
    if (timeMs === chapter.timeMs && endMs === chapter.endMs && title === chapter.title) return;
    pushHistory();
    chapter.timeMs = timeMs;
    chapter.endMs = endMs;
    chapter.title = title;
    chapters.value.sort((a, b) => a.timeMs - b.timeMs);
  }

  function replaceChapters(next: Array<Omit<EditorChapter, "id">>): void {
    pushHistory();
    chapters.value = next
      .map((chapter) => ({
        ...chapter,
        id: `chapter-${nextId++}`,
        timeMs: Math.max(0, Math.round(chapter.timeMs)),
        endMs: Math.max(0, Math.round(chapter.endMs)),
      }))
      .sort((a, b) => a.timeMs - b.timeMs);
  }

  function removeChapter(id: string): void {
    if (!chapters.value.some((chapter) => chapter.id === id)) return;
    pushHistory();
    chapters.value = chapters.value.filter((chapter) => chapter.id !== id);
  }

  function addMarker(timeMs = currentMs.value, label?: string): EditorMarker {
    const marker: EditorMarker = {
      id: `marker-${nextId++}`,
      timeMs: Math.max(0, Math.round(timeMs)),
      label: label ?? `Marker ${markers.value.length + 1}`,
    };
    pushHistory();
    markers.value.push(marker);
    markers.value.sort((a, b) => a.timeMs - b.timeMs);
    return marker;
  }

  function updateMarker(
    id: string,
    patch: Partial<Pick<EditorMarker, "timeMs" | "label">>
  ): void {
    const marker = markers.value.find((entry) => entry.id === id);
    if (!marker) return;
    const timeMs =
      patch.timeMs !== undefined ? Math.max(0, Math.round(patch.timeMs)) : marker.timeMs;
    const label = patch.label !== undefined ? patch.label : marker.label;
    if (timeMs === marker.timeMs && label === marker.label) return;
    pushHistory();
    marker.timeMs = timeMs;
    marker.label = label;
    markers.value.sort((a, b) => a.timeMs - b.timeMs);
  }

  function removeMarker(id: string): void {
    if (!markers.value.some((marker) => marker.id === id)) return;
    pushHistory();
    markers.value = markers.value.filter((marker) => marker.id !== id);
  }

  function removeMarkerNear(timeMs: number, toleranceMs = 500): boolean {
    let closest: EditorMarker | null = null;
    let bestDistance = Number.POSITIVE_INFINITY;
    for (const marker of markers.value) {
      const distance = Math.abs(marker.timeMs - timeMs);
      if (distance <= toleranceMs && distance < bestDistance) {
        closest = marker;
        bestDistance = distance;
      }
    }
    if (!closest) return false;
    removeMarker(closest.id);
    return true;
  }

  function clearMarkers(): void {
    if (!markers.value.length) return;
    pushHistory();
    markers.value = [];
  }

  function convertMarkerToChapter(id: string): void {
    const marker = markers.value.find((entry) => entry.id === id);
    if (!marker) return;
    const start = Math.max(0, Math.round(marker.timeMs));
    pushHistory();
    chapters.value.push({
      id: `chapter-${nextId++}`,
      timeMs: start,
      endMs: start + 5000,
      title: marker.label || `Chapter ${chapters.value.length + 1}`,
    });
    chapters.value.sort((a, b) => a.timeMs - b.timeMs);
    markers.value = markers.value.filter((entry) => entry.id !== id);
  }

  function renameChapter(id: string, title: string): void {
    const chapter = chapters.value.find((entry) => entry.id === id);
    if (!chapter || chapter.title === title) return;
    pushHistory();
    chapter.title = title;
  }

  function retime(fromFps: number, toFps: number): void {
    if (!(fromFps > 0) || !(toFps > 0)) return;
    pushHistory();
    const scale = fromFps / toFps;
    cues.value.forEach((cue) => {
      cue.startMs = Math.max(0, Math.round(cue.startMs * scale));
      cue.endMs = Math.max(cue.startMs, Math.round(cue.endMs * scale));
    });
  }

  function select(id: string | null): void {
    selectedId.value = id;
  }

  function setCurrent(ms: number): void {
    currentMs.value = Math.max(0, Math.min(ms, durationMs.value || ms));
  }

  function fitZoom(): void {
    const seconds = durationMs.value / 1000;
    if (!seconds) {
      zoom.value = 30;
      return;
    }
    zoom.value = Math.max(0.1, Math.min(maxZoom.value, 900 / seconds));
  }

  function editCue(
    id: string,
    patch: Partial<Pick<EditorCue, "startMs" | "endMs" | "text">>
  ): void {
    const cue = cues.value.find((entry) => entry.id === id);
    if (!cue) return;
    const startMs =
      patch.startMs !== undefined ? Math.max(0, Math.round(patch.startMs)) : cue.startMs;
    let endMs =
      patch.endMs !== undefined ? Math.max(0, Math.round(patch.endMs)) : cue.endMs;
    if (endMs < startMs) endMs = startMs;
    const text = patch.text !== undefined ? patch.text : cue.text;
    if (startMs === cue.startMs && endMs === cue.endMs && text === cue.text) {
      selectedId.value = id;
      return;
    }
    pushHistory();
    cue.startMs = startMs;
    cue.endMs = endMs;
    cue.text = text;
    selectedId.value = id;
  }

  function addCue(startMs = currentMs.value): EditorCue {
    pushHistory();
    const start = Math.max(0, Math.round(startMs));
    const previous = cues.value.find((cue) => cue.startMs <= start && cue.endMs > start);
    const cue: EditorCue = {
      id: `new-${nextId++}`,
      sourceIndex: null,
      startMs: start,
      endMs: start + (previous ? Math.max(500, previous.endMs - previous.startMs) : 2000),
      text: "",
      comment: false,
    };
    cues.value.push(cue);
    cues.value.sort((a, b) => a.startMs - b.startMs || a.endMs - b.endMs);
    selectedId.value = cue.id;
    return cue;
  }

  function deleteCue(id: string): void {
    const index = cues.value.findIndex((cue) => cue.id === id);
    if (index < 0) return;
    pushHistory();
    cues.value.splice(index, 1);
    if (selectedId.value === id) {
      selectedId.value = cues.value[Math.min(index, cues.value.length - 1)]?.id ?? null;
    }
  }

  function splitCue(id: string, atMs: number): EditorCue | null {
    const cue = cues.value.find((entry) => entry.id === id);
    if (!cue) return null;
    const at = Math.round(atMs);
    if (!(atMs > cue.startMs && atMs < cue.endMs)) return null;
    if (!(at > cue.startMs && at < cue.endMs)) return null;
    const ratio = (at - cue.startMs) / (cue.endMs - cue.startMs);
    const [firstText, secondText] = splitText(cue.text, ratio);
    pushHistory();
    const originalEnd = cue.endMs;
    const index = cues.value.indexOf(cue);
    const second: EditorCue = {
      id: `split-${nextId++}`,
      sourceIndex: cue.sourceIndex,
      startMs: at,
      endMs: originalEnd,
      text: secondText,
      comment: cue.comment,
    };
    cue.endMs = at;
    cue.text = firstText;
    cues.value.splice(index + 1, 0, second);
    return second;
  }

  function rippleDelete(ids: string[]): number {
    const unique = new Set(ids);
    const removed = cues.value.filter((cue) => unique.has(cue.id));
    if (!removed.length) return 0;
    pushHistory();
    const earliestStart = Math.min(...removed.map((cue) => cue.startMs));
    const totalDuration = removed.reduce(
      (sum, cue) => sum + Math.max(0, cue.endMs - cue.startMs),
      0
    );
    const removedIds = new Set(removed.map((cue) => cue.id));
    const remaining: EditorCue[] = [];
    for (const cue of cues.value) {
      if (removedIds.has(cue.id)) continue;
      if (cue.startMs >= earliestStart) {
        const shift = totalDuration;
        cue.startMs = Math.max(0, cue.startMs - shift);
        cue.endMs = Math.max(cue.startMs, cue.endMs - shift);
      }
      remaining.push(cue);
    }
    cues.value = remaining;
    if (selectedId.value && removedIds.has(selectedId.value)) {
      selectedId.value = remaining[0]?.id ?? null;
    }
    return removed.length;
  }

  function offset(ms: number): void {
    if (!Number.isFinite(ms) || ms === 0) return;
    pushHistory();
    cues.value.forEach((cue) => {
      cue.startMs = Math.max(0, cue.startMs + ms);
      cue.endMs = Math.max(cue.startMs, cue.endMs + ms);
    });
  }

  function setCueFromPlayhead(id: string, edge: "start" | "end"): void {
    const cue = cues.value.find((entry) => entry.id === id);
    if (!cue) return;
    pushHistory();
    if (edge === "start") {
      cue.startMs = Math.min(Math.round(currentMs.value), cue.endMs);
    } else {
      cue.endMs = Math.max(Math.round(currentMs.value), cue.startMs);
    }
  }

  function deleteCues(ids: string[]): void {
    const wanted = new Set(ids);
    const firstIndex = cues.value.findIndex((cue) => wanted.has(cue.id));
    if (firstIndex < 0) return;
    pushHistory();
    const remaining = cues.value.filter((cue) => !wanted.has(cue.id));
    cues.value = remaining;
    if (selectedId.value && wanted.has(selectedId.value)) {
      selectedId.value =
        remaining[Math.min(firstIndex, remaining.length - 1)]?.id ?? null;
    }
  }

  function shiftCues(ids: string[], ms: number): void {
    const delta = Math.round(ms);
    if (!Number.isFinite(delta) || delta === 0) return;
    const wanted = new Set(ids);
    const targets = cues.value.filter((cue) => wanted.has(cue.id));
    if (!targets.length) return;
    const changes = targets.some((cue) => {
      const startMs = Math.max(0, cue.startMs + delta);
      const endMs = Math.max(startMs, cue.endMs + delta);
      return startMs !== cue.startMs || endMs !== cue.endMs;
    });
    if (!changes) return;
    pushHistory();
    for (const cue of targets) {
      cue.startMs = Math.max(0, cue.startMs + delta);
      cue.endMs = Math.max(cue.startMs, cue.endMs + delta);
    }
  }

  function setCuesEdgeFromPlayhead(ids: string[], edge: "start" | "end"): void {
    const targetMs = Math.round(currentMs.value);
    const wanted = new Set(ids);
    const targets = cues.value.filter((cue) => wanted.has(cue.id));
    if (!targets.length) return;
    const changes = targets.some((cue) => {
      if (edge === "start") return cue.startMs !== Math.min(targetMs, cue.endMs);
      return cue.endMs !== Math.max(targetMs, cue.startMs);
    });
    if (!changes) return;
    pushHistory();
    for (const cue of targets) {
      if (edge === "start") {
        cue.startMs = Math.min(targetMs, cue.endMs);
      } else {
        cue.endMs = Math.max(targetMs, cue.startMs);
      }
    }
  }

  function applyCleanEdits(edits: Array<{ id: string; text: string | null }>): void {
    const byId = new Map<string, string | null>();
    for (const edit of edits) {
      if (!cues.value.some((cue) => cue.id === edit.id)) continue;
      byId.set(edit.id, edit.text);
    }
    const targets = cues.value.filter((cue) => byId.has(cue.id));
    if (!targets.length) return;
    const changes = targets.some((cue) => {
      const next = byId.get(cue.id);
      return next === null || next !== cue.text;
    });
    if (!changes) return;
    const firstRemovedIndex = cues.value.findIndex((cue) => byId.get(cue.id) === null);
    pushHistory();
    const removedIds = new Set<string>();
    for (const cue of cues.value) {
      if (!byId.has(cue.id)) continue;
      const next = byId.get(cue.id);
      if (next === null || next === undefined) {
        removedIds.add(cue.id);
      } else {
        cue.text = next;
      }
    }
    if (!removedIds.size) return;
    const remaining = cues.value.filter((cue) => !removedIds.has(cue.id));
    cues.value = remaining;
    if (selectedId.value && removedIds.has(selectedId.value)) {
      selectedId.value =
        remaining[Math.min(Math.max(firstRemovedIndex, 0), remaining.length - 1)]?.id ??
        null;
    }
  }

  function retimeAndOffset(
    fromFps: number | null,
    toFps: number | null,
    ms: number
  ): void {
    const hasRetime =
      fromFps !== null &&
      toFps !== null &&
      Number.isFinite(fromFps) &&
      Number.isFinite(toFps) &&
      fromFps > 0 &&
      toFps > 0;
    const scale = hasRetime ? (fromFps as number) / (toFps as number) : 1;
    const shift = Number.isFinite(ms) ? ms : 0;
    if (!hasRetime && shift === 0) return;
    const planned = cues.value.map((cue) => {
      let startMs = cue.startMs;
      let endMs = cue.endMs;
      if (hasRetime) {
        startMs = Math.max(0, Math.round(startMs * scale));
        endMs = Math.max(startMs, Math.round(endMs * scale));
      }
      if (shift !== 0) {
        startMs = Math.max(0, startMs + shift);
        endMs = Math.max(startMs, endMs + shift);
      }
      return { startMs, endMs };
    });
    const changes = planned.some(
      (value, index) =>
        value.startMs !== cues.value[index].startMs ||
        value.endMs !== cues.value[index].endMs
    );
    if (!changes) return;
    pushHistory();
    cues.value.forEach((cue, index) => {
      cue.startMs = planned[index].startMs;
      cue.endMs = planned[index].endMs;
    });
  }

  function mergeWithNext(id: string): void {
    const cue = cues.value.find((entry) => entry.id === id);
    if (!cue) return;
    const sorted = [...cues.value].sort(
      (a, b) => a.startMs - b.startMs || a.endMs - b.endMs
    );
    const position = sorted.findIndex((entry) => entry.id === id);
    const next = position >= 0 ? sorted[position + 1] : undefined;
    if (!next) return;
    pushHistory();
    cue.endMs = next.endMs;
    cue.text = `${cue.text}\\N${next.text}`;
    cues.value = cues.value.filter((entry) => entry.id !== next.id);
    if (selectedId.value === next.id) selectedId.value = cue.id;
  }

  function undo(): void {
    const state = undoStack.value.pop();
    if (!state) return;
    redoStack.value.push(snapshot());
    if (redoStack.value.length > 100) redoStack.value.shift();
    restore(state);
  }

  function redo(): void {
    const state = redoStack.value.pop();
    if (!state) return;
    undoStack.value.push(snapshot());
    if (undoStack.value.length > 100) undoStack.value.shift();
    restore(state);
  }

  function resetDocument(): void {
    videoPath.value = null;
    media.value = { ...EMPTY_MEDIA };
    subtitlePath.value = null;
    cues.value = [];
    selectedId.value = null;
    currentMs.value = 0;
    durationMs.value = 0;
    waveform.value = null;
    previewPath.value = null;
    chapters.value = [];
    markers.value = [];
    savedJson.value = "[]";
    undoStack.value = [];
    redoStack.value = [];
    error.value = null;
  }

  return {
    videoPath,
    media,
    subtitlePath,
    subtitleFormat,
    encoding,
    cues,
    selectedId,
    currentMs,
    durationMs,
    chapters,
    markers,
    zoom,
    maxZoom,
    previewPath,
    waveform,
    waveformLoading,
    loading,
    error,
    dirty,
    canUndo,
    canRedo,
    selectedCue,
    activeCue,
    openVideo,
    openSubtitle,
    clearSubtitles,
    replaceCues,
    save,
    loadWaveform,
    preparePreview,
    select,
    setCurrent,
    fitZoom,
    editCue,
    addCue,
    deleteCue,
    splitCue,
    rippleDelete,
    offset,
    retime,
    setCueFromPlayhead,
    deleteCues,
    shiftCues,
    setCuesEdgeFromPlayhead,
    applyCleanEdits,
    retimeAndOffset,
    mergeWithNext,
    addChapter,
    updateChapter,
    replaceChapters,
    removeChapter,
    renameChapter,
    addMarker,
    updateMarker,
    removeMarker,
    removeMarkerNear,
    clearMarkers,
    convertMarkerToChapter,
    undo,
    redo,
    resetDocument,
  };
});
