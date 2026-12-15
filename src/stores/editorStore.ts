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
    return { cues: cloneCues(cues.value), selectedId: selectedId.value };
  }

  function pushHistory(): void {
    undoStack.value.push(snapshot());
    if (undoStack.value.length > 100) undoStack.value.shift();
    redoStack.value = [];
  }

  function restore(state: Snapshot): void {
    cues.value = cloneCues(state.cues);
    selectedId.value = state.selectedId;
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
    if (patch.timeMs !== undefined) chapter.timeMs = Math.max(0, Math.round(patch.timeMs));
    if (patch.endMs !== undefined) chapter.endMs = Math.max(chapter.timeMs, Math.round(patch.endMs));
    if (patch.title !== undefined) chapter.title = patch.title;
    chapters.value.sort((a, b) => a.timeMs - b.timeMs);
  }

  function replaceChapters(next: Array<Omit<EditorChapter, "id">>): void {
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
    chapters.value = chapters.value.filter((chapter) => chapter.id !== id);
  }

  function addMarker(timeMs = currentMs.value, label?: string): EditorMarker {
    const marker: EditorMarker = {
      id: `marker-${nextId++}`,
      timeMs: Math.max(0, Math.round(timeMs)),
      label: label ?? `Marker ${markers.value.length + 1}`,
    };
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
    if (patch.timeMs !== undefined) marker.timeMs = Math.max(0, Math.round(patch.timeMs));
    if (patch.label !== undefined) marker.label = patch.label;
    markers.value.sort((a, b) => a.timeMs - b.timeMs);
  }

  function removeMarker(id: string): void {
    markers.value = markers.value.filter((marker) => marker.id !== id);
  }

  function clearMarkers(): void {
    markers.value = [];
  }

  function convertMarkerToChapter(id: string): void {
    const marker = markers.value.find((entry) => entry.id === id);
    if (!marker) return;
    const start = Math.max(0, Math.round(marker.timeMs));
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
    if (chapter) chapter.title = title;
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
    pushHistory();
    if (patch.startMs !== undefined) cue.startMs = Math.max(0, Math.round(patch.startMs));
    if (patch.endMs !== undefined) cue.endMs = Math.max(0, Math.round(patch.endMs));
    if (cue.endMs < cue.startMs) cue.endMs = cue.startMs;
    if (patch.text !== undefined) cue.text = patch.text;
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

  function undo(): void {
    const state = undoStack.value.pop();
    if (!state) return;
    redoStack.value.push(snapshot());
    restore(state);
  }

  function redo(): void {
    const state = redoStack.value.pop();
    if (!state) return;
    undoStack.value.push(snapshot());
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
    addChapter,
    updateChapter,
    replaceChapters,
    removeChapter,
    renameChapter,
    addMarker,
    updateMarker,
    removeMarker,
    clearMarkers,
    convertMarkerToChapter,
    undo,
    redo,
    resetDocument,
  };
});
