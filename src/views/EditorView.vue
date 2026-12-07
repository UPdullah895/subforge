<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  FileText,
  Languages,
  Loader2,
  Mic,
  Pause,
  Play,
  Plus,
  Redo2,
  Save,
  Scissors,
  Trash2,
  Undo2,
  Video,
  ZoomIn,
  ZoomOut,
} from "lucide-vue-next";
import { apiInvoke, isTauri } from "../api/client";
import { open, save as saveDialog } from "../utils/dialog";
import { useAppStore } from "../stores/appStore";
import { useEditorStore, type EditorCue, type EditorStream } from "../stores/editorStore";
import { useToastStore } from "../stores/toastStore";
import { openPath } from "../utils/openExternal";
import WaveformTimeline from "../components/editor/WaveformTimeline.vue";

const { t } = useI18n();
const app = useAppStore();
const editor = useEditorStore();
const toast = useToastStore();

const video = ref<HTMLVideoElement | null>(null);
const videoSrc = ref("");
const previewTried = ref(false);
const videoError = ref<string | null>(null);
const offsetMs = ref(0);
const showOverlay = ref(true);
const audioTrack = ref<number | null>(null);
let raf = 0;

const mediaTitle = computed(() => {
  if (!editor.videoPath) return "";
  return editor.videoPath.split(/[\\/]/).pop() ?? editor.videoPath;
});

const subtitleName = computed(() => {
  if (!editor.subtitlePath) return t("editor.noSubtitle");
  return editor.subtitlePath.split(/[\\/]/).pop() ?? editor.subtitlePath;
});

const activeText = computed(() =>
  editor.activeCue ? editor.activeCue.text.replace(/\\N/gi, "\n") : ""
);

const canRenderVideo = computed(() => editor.media.videoSafe !== false);

const encodingLabel = computed(() => (editor.encoding || "utf-8").toUpperCase());

function displayText(cue: EditorCue): string {
  return cue.text.replace(/\\N/gi, "\n");
}

function onTimeUpdate(event: Event): void {
  const el = event.target as HTMLVideoElement;
  editor.setCurrent(el.currentTime * 1000);
}

const audioStreams = computed(() =>
  editor.media.streams.filter((stream) => stream.kind === "audio")
);
const subtitleStreams = computed(() =>
  editor.media.streams.filter((stream) => stream.kind === "subtitle")
);

function timeLabel(ms: number): string {
  const total = Math.max(0, Math.round(ms));
  const h = Math.floor(total / 3_600_000);
  const m = Math.floor((total % 3_600_000) / 60_000);
  const s = Math.floor((total % 60_000) / 1000);
  const millis = total % 1000;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}.${String(millis).padStart(3, "0")}`;
}

function parseTime(value: string): number | null {
  const text = value.trim().replace(",", ".");
  if (!text) return null;
  const parts = text.split(":");
  if (parts.length > 3 || parts.some((part) => part === "")) return null;
  let millis = 0;
  if (parts.length === 3) {
    const [h, m, s] = parts;
    if ([h, m, s].some((part) => !/^\d+(\.\d+)?$/.test(part))) return null;
    millis = Math.round((Number(h) * 3600 + Number(m) * 60 + Number(s)) * 1000);
  } else if (parts.length === 2) {
    const [m, s] = parts;
    if (!/^\d+(\.\d+)?$/.test(m) || !/^\d+(\.\d+)?$/.test(s)) return null;
    millis = Math.round((Number(m) * 60 + Number(s)) * 1000);
  } else {
    if (!/^\d+(\.\d+)?$/.test(text as string)) return null;
    millis = Math.round(Number(text) * 1000);
  }
  return Number.isFinite(millis) ? Math.max(0, millis) : null;
}

function beforeUnload(event: BeforeUnloadEvent): void {
  if (!editor.dirty) return;
  event.preventDefault();
  event.returnValue = "";
}

async function openVideo(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    title: t("editor.openVideo"),
    filters: [
      {
        name: t("editor.videoFiles"),
        extensions: ["mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts"],
      },
    ],
  });
  if (typeof path !== "string") return;
  await loadVideo(path);
}

async function loadVideo(path: string): Promise<void> {
  await editor.openVideo(path);
  if (editor.error) return;
  videoError.value = null;
  previewTried.value = false;
  videoSrc.value = isTauri() ? convertFileSrc(editor.videoPath || path) : path;
  await nextTick();
  video.value?.load();
  audioTrack.value = null;
  void editor.loadWaveform();
  bindVideo();
}

async function openSubtitle(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    title: t("editor.openSubtitle"),
    filters: [
      { name: t("editor.subtitleFiles"), extensions: ["srt", "ass", "ssa", "vtt"] },
    ],
  });
  if (typeof path !== "string") return;
  await editor.openSubtitle(path);
}

async function saveCurrent(forceDialog = false): Promise<void> {
  if (!editor.subtitlePath || forceDialog) {
    const path = await saveDialog({
      title: t("editor.saveSubtitle"),
      defaultPath: editor.subtitlePath ?? "subtitle.srt",
      filters: [
        { name: t("editor.subtitleFiles"), extensions: ["srt", "ass", "ssa", "vtt"] },
      ],
    });
    if (!path) return;
    const result = await editor.save(path);
    if (result) toast.success(t("editor.saved"), result.path);
    return;
  }
  const result = await editor.save();
  if (result) toast.success(t("editor.saved"), result.path);
}

function seek(ms: number): void {
  editor.setCurrent(ms);
  if (video.value) video.value.currentTime = ms / 1000;
}

function togglePlay(): void {
  const el = video.value;
  if (!el) return;
  if (el.paused) void el.play();
  else el.pause();
}

function commitTime(cue: EditorCue, edge: "start" | "end", event: Event): void {
  const input = event.target as HTMLInputElement;
  const parsed = parseTime(input.value);
  if (parsed === null) {
    input.value = timeLabel(edge === "start" ? cue.startMs : cue.endMs);
    return;
  }
  editor.editCue(cue.id, edge === "start" ? { startMs: parsed } : { endMs: parsed });
  const current = editor.cues.find((entry) => entry.id === cue.id);
  input.value = timeLabel(
    current ? (edge === "start" ? current.startMs : current.endMs) : parsed
  );
}

function commitText(cue: EditorCue, event: Event): void {
  const value = (event.target as HTMLTextAreaElement).value.replace(/\r?\n/g, "\\N");
  editor.editCue(cue.id, { text: value });
}

function addCue(): void {
  editor.addCue(editor.currentMs);
}

function deleteSelected(): void {
  if (editor.selectedId) editor.deleteCue(editor.selectedId);
}

function applyOffset(): void {
  const value = Number(offsetMs.value);
  if (!Number.isFinite(value) || value === 0) return;
  editor.offset(Math.round(value));
  offsetMs.value = 0;
}

function nudge(ms: number): void {
  editor.offset(ms);
}

function setFromPlayhead(edge: "start" | "end"): void {
  if (editor.selectedId) editor.setCueFromPlayhead(editor.selectedId, edge);
}

function fitZoom(): void {
  editor.fitZoom();
}

async function openInPlayer(): Promise<void> {
  if (!editor.videoPath) return;
  try {
    await openPath(editor.videoPath);
  } catch (e) {
    toast.error(t("editor.videoUnsupported"), e instanceof Error ? e.message : String(e));
  }
}

function onVideoError(): void {
  if (previewTried.value || !editor.videoPath) return;
  previewTried.value = true;
  videoError.value = t("editor.preparingPreview");
  void (async () => {
    const preview = await editor.preparePreview(true);
    if (!preview) {
      videoError.value = editor.error || t("editor.videoUnsupported");
      return;
    }
    videoSrc.value = isTauri() ? convertFileSrc(preview) : preview;
    videoError.value = null;
    await nextTick();
    video.value?.load();
  })();
}

function onMetadata(): void {
  if (!video.value) return;
  if (Number.isFinite(video.value.duration)) {
    editor.durationMs = Math.max(editor.durationMs, video.value.duration * 1000);
    if (editor.zoom > editor.maxZoom) editor.fitZoom();
  }
}

function updateClock(): void {
  if (!video.value) return;
  editor.setCurrent(video.value.currentTime * 1000);
  if (!video.value.paused) raf = requestAnimationFrame(updateClock);
}

function onPlay(): void {
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(updateClock);
}

function onPause(): void {
  cancelAnimationFrame(raf);
  updateClock();
}

function bindVideo(): void {
  // The listeners live in the template; this just normalises the clock after
  // a source swap.
  if (video.value) editor.setCurrent(video.value.currentTime * 1000);
}

async function extractTrack(stream: EditorStream): Promise<void> {
  if (!editor.videoPath) return;
  try {
    const path = await apiInvoke<string>("editor_extract_subtitle", {
      video: editor.videoPath,
      streamIndex: stream.index,
    });
    await editor.openSubtitle(path);
    toast.success(t("editor.extracted"), path);
  } catch (e) {
    toast.error(t("editor.extractFailed"), e instanceof Error ? e.message : String(e));
  }
}

async function chooseAudio(ordinal: number): Promise<void> {
  audioTrack.value = ordinal;
  await editor.loadWaveform(undefined, ordinal);
}

function goLegacy(view: "translate" | "transcribe"): void {
  toast.info(t("editor.legacyPage"));
  app.navigate(view);
}

function onKeydown(event: KeyboardEvent): void {
  const target = event.target as HTMLElement | null;
  const typing =
    target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.isContentEditable);
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
    event.preventDefault();
    void saveCurrent();
    return;
  }
  if (typing) return;
  if (event.code === "Space") {
    event.preventDefault();
    togglePlay();
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
    event.preventDefault();
    if (event.shiftKey) editor.redo();
    else editor.undo();
  } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "y") {
    event.preventDefault();
    editor.redo();
  } else if (event.key === "Delete" || event.key === "Backspace") {
    event.preventDefault();
    deleteSelected();
  } else if (event.key === "ArrowLeft" && video.value) {
    event.preventDefault();
    seek(Math.max(0, editor.currentMs - (event.shiftKey ? 5000 : 1000)));
  } else if (event.key === "ArrowRight" && video.value) {
    event.preventDefault();
    seek(Math.min(editor.durationMs, editor.currentMs + (event.shiftKey ? 5000 : 1000)));
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("beforeunload", beforeUnload);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("beforeunload", beforeUnload);
  cancelAnimationFrame(raf);
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden">
    <div v-if="!isTauri()" class="m-6 rounded-lg border border-warning/40 bg-warning/10 p-4 text-sm text-text-primary">
      {{ t("editor.desktopOnly") }}
    </div>

    <template v-else>
      <!-- Compact toolbar -->
      <div class="flex flex-wrap items-center gap-1.5 border-b border-border bg-bg-secondary px-3 py-2">
        <button class="editor-tool" :title="t('editor.openVideo')" @click="openVideo">
          <Video class="h-4 w-4" />
          <span class="hidden sm:inline">{{ t("editor.openVideo") }}</span>
        </button>
        <button class="editor-tool" :title="t('editor.openSubtitle')" @click="openSubtitle">
          <FileText class="h-4 w-4" />
          <span class="hidden sm:inline">{{ t("editor.openSubtitle") }}</span>
        </button>
        <button
          class="editor-tool"
          :title="t('editor.save')"
          :disabled="!editor.subtitlePath && !editor.cues.length"
          @click="saveCurrent()"
        >
          <Save class="h-4 w-4" />
          <span class="hidden sm:inline">{{ t("editor.save") }}</span>
        </button>
        <span class="mx-1 h-5 w-px bg-border" />
        <button class="editor-tool" :disabled="!editor.canUndo" @click="editor.undo">
          <Undo2 class="h-4 w-4" />
        </button>
        <button class="editor-tool" :disabled="!editor.canRedo" @click="editor.redo">
          <Redo2 class="h-4 w-4" />
        </button>
        <button class="editor-tool" :disabled="!video" @click="togglePlay">
          <Pause v-if="video && !video.paused" class="h-4 w-4" />
          <Play v-else class="h-4 w-4" />
        </button>
        <span class="mx-1 h-5 w-px bg-border" />
        <button class="editor-tool" :disabled="!editor.videoPath && !editor.cues.length" @click="addCue">
          <Plus class="h-4 w-4" />
          <span class="hidden sm:inline">{{ t("editor.addCue") }}</span>
        </button>
        <button class="editor-tool" :disabled="!editor.selectedId" @click="deleteSelected">
          <Trash2 class="h-4 w-4" />
        </button>
        <button class="editor-tool" :disabled="!editor.selectedId" @click="setFromPlayhead('start')">
          <Scissors class="h-3.5 w-3.5" />
          <span class="hidden md:inline">{{ t("editor.startAtPlayhead") }}</span>
        </button>
        <button class="editor-tool" :disabled="!editor.selectedId" @click="setFromPlayhead('end')">
          <Scissors class="h-3.5 w-3.5 rotate-180" />
          <span class="hidden md:inline">{{ t("editor.endAtPlayhead") }}</span>
        </button>
        <div class="ms-auto flex items-center gap-1.5">
          <button class="editor-tool" :title="t('editor.translate')" @click="goLegacy('translate')">
            <Languages class="h-4 w-4" />
            <span class="hidden lg:inline">{{ t("editor.translate") }}</span>
          </button>
          <button class="editor-tool" :title="t('editor.transcribe')" @click="goLegacy('transcribe')">
            <Mic class="h-4 w-4" />
            <span class="hidden lg:inline">{{ t("editor.transcribe") }}</span>
          </button>
        </div>
      </div>

      <div v-if="editor.error" class="flex items-center gap-2 border-b border-error/30 bg-error/10 px-4 py-2 text-xs text-error">
        <AlertTriangle class="h-4 w-4 shrink-0" />
        <span class="min-w-0 flex-1">{{ editor.error }}</span>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto p-4">
        <div
          v-if="!editor.videoPath && !editor.cues.length"
          class="flex min-h-[360px] flex-col items-center justify-center rounded-xl border border-dashed border-border bg-bg-secondary p-8 text-center"
        >
          <Video class="mb-3 h-10 w-10 text-accent" />
          <h2 class="text-lg font-semibold text-text-primary">{{ t("editor.emptyTitle") }}</h2>
          <p class="mt-1 max-w-md text-sm text-text-secondary">{{ t("editor.emptyHint") }}</p>
          <div class="mt-4 flex gap-2">
            <button class="editor-primary" @click="openVideo">
              <Video class="h-4 w-4" /> {{ t("editor.openVideo") }}
            </button>
            <button class="editor-secondary" @click="openSubtitle">
              <FileText class="h-4 w-4" /> {{ t("editor.openSubtitle") }}
            </button>
          </div>
        </div>

        <div v-else class="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.55fr)_minmax(340px,1fr)]">
          <section class="min-w-0 space-y-3">
            <!-- Video and the in-memory subtitle overlay -->
            <div class="relative overflow-hidden rounded-lg border border-border bg-black">
              <video
                v-if="videoSrc && canRenderVideo"
                ref="video"
                :src="videoSrc"
                class="aspect-video w-full bg-black"
                preload="metadata"
                @loadedmetadata="onMetadata"
                @timeupdate="onTimeUpdate"
                @play="onPlay"
                @pause="onPause"
                @error="onVideoError"
              />
              <div v-else class="flex aspect-video flex-col items-center justify-center gap-2 p-4 text-center text-sm text-text-muted">
                <template v-if="videoSrc && !canRenderVideo">
                  <AlertTriangle class="h-6 w-6 text-warning" />
                  <p class="max-w-md text-warning">{{ t("editor.videoUnsafe") }}</p>
                  <button class="editor-secondary" @click="openInPlayer">
                    {{ t("editor.openExternalPlayer") }}
                  </button>
                </template>
                <template v-else>{{ t("editor.noVideo") }}</template>
              </div>
              <div
                v-if="showOverlay && activeText"
                class="pointer-events-none absolute inset-x-4 bottom-14 text-center text-lg font-medium leading-snug text-white [text-shadow:0_2px_4px_rgba(0,0,0,0.9)]"
                dir="auto"
              >
                {{ activeText }}
              </div>
              <div v-if="videoError" class="absolute inset-x-0 bottom-0 flex flex-wrap items-center gap-2 bg-black/80 px-3 py-2 text-xs text-warning">
                <span class="min-w-0 flex-1">{{ videoError }}</span>
                <button class="rounded border border-warning/50 px-2 py-1 text-warning hover:bg-warning/10" @click="openInPlayer">
                  {{ t("editor.openExternalPlayer") }}
                </button>
              </div>
            </div>

            <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-text-muted">
              <span class="min-w-0 truncate">{{ mediaTitle || t("editor.noVideo") }}</span>
              <label class="flex items-center gap-1.5">
                <input v-model="showOverlay" type="checkbox" class="accent-accent" />
                {{ t("editor.showOverlay") }}
              </label>
              <span class="tabular-nums" dir="ltr">{{ timeLabel(editor.currentMs) }} / {{ timeLabel(editor.durationMs) }}</span>
            </div>

            <!-- Subtitle table directly under the video -->
            <div class="overflow-hidden rounded-lg border border-border bg-bg-secondary">
              <div class="flex items-center justify-between border-b border-border px-3 py-2">
                <div class="min-w-0">
                  <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.subtitleTable") }}</h2>
                  <p class="mt-0.5 truncate text-[11px] text-text-muted">
                    {{ subtitleName }} · {{ editor.cues.length }} {{ t("editor.cues") }}
                    <span v-if="editor.dirty" class="text-warning">• {{ t("editor.unsaved") }}</span>
                  </p>
                </div>
                <div class="flex items-center gap-1">
                  <button class="editor-tool" :disabled="!editor.subtitlePath && !editor.cues.length" @click="saveCurrent(true)">
                    <Save class="h-3.5 w-3.5" />
                    <span class="hidden sm:inline">{{ t("editor.saveAs") }}</span>
                  </button>
                </div>
              </div>
              <div class="max-h-[360px] overflow-auto">
                <table class="w-full table-fixed border-collapse text-xs">
                  <thead class="sticky top-0 z-10 bg-bg-tertiary text-[11px] text-text-muted">
                    <tr>
                      <th class="w-12 px-2 py-1.5 text-start">#</th>
                      <th class="w-32 px-1 py-1.5 text-start">{{ t("editor.start") }}</th>
                      <th class="w-32 px-1 py-1.5 text-start">{{ t("editor.end") }}</th>
                      <th class="w-16 px-1 py-1.5 text-start">{{ t("editor.duration") }}</th>
                      <th class="px-2 py-1.5 text-start">{{ t("editor.text") }}</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr
                      v-for="(cue, index) in editor.cues"
                      :key="cue.id"
                      :class="[
                        'border-t border-border/60 align-top',
                        cue.id === editor.selectedId ? 'bg-accent/10' : 'hover:bg-bg-hover',
                      ]"
                      @click="editor.select(cue.id)"
                    >
                      <td class="px-2 py-1 text-text-muted">{{ index + 1 }}</td>
                      <td class="px-1 py-1">
                        <input
                          class="editor-time"
                          :value="timeLabel(cue.startMs)"
                          dir="ltr"
                          @click.stop
                          @change="commitTime(cue, 'start', $event)"
                        />
                      </td>
                      <td class="px-1 py-1">
                        <input
                          class="editor-time"
                          :value="timeLabel(cue.endMs)"
                          dir="ltr"
                          @click.stop
                          @change="commitTime(cue, 'end', $event)"
                        />
                      </td>
                      <td class="px-1 py-1 text-text-muted tabular-nums" dir="ltr">
                        {{ ((cue.endMs - cue.startMs) / 1000).toFixed(2) }}
                      </td>
                      <td class="px-2 py-1">
                        <textarea
                          class="editor-text"
                          rows="2"
                          :value="displayText(cue)"
                          dir="auto"
                          @click.stop
                          @change="commitText(cue, $event)"
                        />
                      </td>
                    </tr>
                    <tr v-if="!editor.cues.length">
                      <td colspan="5" class="px-3 py-8 text-center text-text-muted">{{ t("editor.noCues") }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>
          </section>

          <aside class="min-w-0 space-y-3">
            <!-- Waveform and cue lanes -->
            <div class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.waveform") }}</h2>
                <div class="flex items-center gap-1">
                  <button class="editor-tool" :title="t('editor.zoomOut')" @click="editor.zoom = Math.max(0.05, editor.zoom / 1.5)">
                    <ZoomOut class="h-3.5 w-3.5" />
                  </button>
                  <button class="editor-tool" :title="t('editor.fit')" @click="fitZoom">{{ t("editor.fit") }}</button>
                  <button class="editor-tool" :title="t('editor.zoomIn')" @click="editor.zoom = Math.min(editor.maxZoom, editor.zoom * 1.5)">
                    <ZoomIn class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
              <WaveformTimeline
                v-if="editor.videoPath"
                :peaks="editor.waveform?.peaks ?? []"
                :sample-ms="editor.waveform?.sampleMs ?? 20"
                :duration-ms="editor.durationMs"
                :cues="editor.cues"
                :current-ms="editor.currentMs"
                :selected-id="editor.selectedId"
                :zoom="editor.zoom"
                @seek="seek"
                @update-cue="editor.editCue($event.id, { startMs: $event.startMs, endMs: $event.endMs })"
              />
              <div v-else class="p-6 text-center text-xs text-text-muted">{{ t("editor.noVideo") }}</div>
              <p v-if="editor.waveformLoading" class="mt-2 flex items-center gap-1.5 text-[11px] text-text-muted">
                <Loader2 class="h-3 w-3 animate-spin" /> {{ t("editor.readingWaveform") }}
              </p>
            </div>

            <!-- Selected cue / sync tools -->
            <div class="rounded-lg border border-border bg-bg-secondary p-3">
              <h2 class="mb-2 text-sm font-semibold text-text-primary">{{ t("editor.sync") }}</h2>
              <div class="flex flex-wrap items-center gap-1.5">
                <button class="editor-secondary" @click="nudge(-100)">−100ms</button>
                <button class="editor-secondary" @click="nudge(-10)">−10ms</button>
                <input v-model.number="offsetMs" type="number" class="w-24 rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" dir="ltr" />
                <button class="editor-secondary" @click="nudge(10)">+10ms</button>
                <button class="editor-secondary" @click="nudge(100)">+100ms</button>
                <button class="editor-primary" @click="applyOffset">{{ t("editor.apply") }}</button>
              </div>
              <p class="mt-2 text-[11px] text-text-muted">{{ t("editor.syncHint") }}</p>
            </div>

            <!-- Media facts and embedded tracks -->
            <div v-if="editor.media.path" class="rounded-lg border border-border bg-bg-secondary p-3 text-xs text-text-secondary">
              <h2 class="mb-2 text-sm font-semibold text-text-primary">{{ t("editor.mediaInfo") }}</h2>
              <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
                <dt class="text-text-muted">{{ t("editor.format") }}</dt><dd>{{ editor.media.format || "—" }}</dd>
                <dt class="text-text-muted">{{ t("editor.videoCodec") }}</dt><dd>{{ editor.media.videoCodec || "—" }}</dd>
                <dt class="text-text-muted">{{ t("editor.audioCodec") }}</dt><dd>{{ editor.media.audioCodec || "—" }}</dd>
                <dt class="text-text-muted">{{ t("editor.subtitleEncoding") }}</dt><dd>{{ encodingLabel }}</dd>
              </dl>
              <div v-if="audioStreams.length > 1" class="mt-2">
                <p class="mb-1 text-text-muted">{{ t("editor.audioTrack") }}</p>
                <button
                  v-for="(stream, audioIndex) in audioStreams"
                  :key="stream.index"
                  class="me-1 rounded border px-2 py-1 text-[11px]"
                  :class="audioTrack === audioIndex ? 'border-accent text-accent' : 'border-border text-text-muted'"
                  @click="chooseAudio(audioIndex)"
                >
                  {{ stream.language || stream.title || `#${stream.index}` }}
                </button>
              </div>
              <div v-if="subtitleStreams.length" class="mt-3">
                <p class="mb-1 text-text-muted">{{ t("editor.embeddedTracks") }}</p>
                <button
                  v-for="stream in subtitleStreams"
                  :key="stream.index"
                  class="me-1 rounded border border-border px-2 py-1 text-[11px] text-accent"
                  @click="extractTrack(stream)"
                >
                  {{ stream.language || stream.title || `#${stream.index}` }} · {{ stream.codec }}
                </button>
              </div>
            </div>

            <p class="px-1 text-[11px] leading-relaxed text-text-muted">{{ t("editor.legacyHint") }}</p>
          </aside>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
@reference "../style.css";

.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.editor-primary {
  @apply inline-flex items-center gap-1.5 rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90;
}
.editor-secondary {
  @apply inline-flex items-center rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary;
}
.editor-time {
  @apply w-full rounded border border-transparent bg-transparent px-1 py-0.5 font-mono text-[11px] text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  font-variant-numeric: tabular-nums;
}
.editor-text {
  @apply w-full resize-y rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
}
</style>
