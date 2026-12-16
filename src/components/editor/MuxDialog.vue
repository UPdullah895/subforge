<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { FolderOpen, Loader2, Scissors, X } from "lucide-vue-next";
import type { EditorStream } from "../../stores/editorStore";
import { save as saveDialog } from "../../utils/dialog";

import type { MuxStartPayload } from "./mux";

const { t } = useI18n();
const props = defineProps<{
  videoPath: string;
  videoName: string;
  subtitleName: string;
  durationMs: number;
  sizeBytes?: number | null;
  bitRate?: number | null;
  audioStreams: EditorStream[];
  subtitleStreams: EditorStream[];
  initialOutput: string;
  videoStream: number | null;
  running: boolean;
  progress: number;
  message: string;
  error: string | null;
  resultOutput: string | null;
  resultSize: number | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "start", payload: MuxStartPayload): void;
  (e: "cancel"): void;
}>();

const outputPath = ref(props.initialOutput);
const selectedAudio = ref<Set<number>>(new Set(props.audioStreams.map((s) => s.index)));
const selectedSubs = ref<Set<number>>(new Set(props.subtitleStreams.map((s) => s.index)));
const compressEnabled = ref(false);
const encoder = ref<"h264" | "h265">("h264");
const crf = ref(22);
const preset = ref("medium");
const threads = ref(0);



function toggle(set: Set<number>, index: number): Set<number> {
  const next = new Set(set);
  if (next.has(index)) next.delete(index);
  else next.add(index);
  return next;
}

function toggleAudio(index: number): void {
  selectedAudio.value = toggle(selectedAudio.value, index);
}
function toggleSub(index: number): void {
  selectedSubs.value = toggle(selectedSubs.value, index);
}
function selectAll(set: "audio" | "subs", on: boolean): void {
  if (set === "audio") {
    selectedAudio.value = on ? new Set(props.audioStreams.map((s) => s.index)) : new Set();
  } else {
    selectedSubs.value = on ? new Set(props.subtitleStreams.map((s) => s.index)) : new Set();
  }
}

function applySuggestion(kind: "high" | "balanced" | "small"): void {
  compressEnabled.value = true;
  if (kind === "high") {
    encoder.value = "h264";
    crf.value = 18;
    preset.value = "slow";
  } else if (kind === "small") {
    encoder.value = "h265";
    crf.value = 24;
    preset.value = "medium";
  } else {
    encoder.value = "h264";
    crf.value = 22;
    preset.value = "medium";
  }
}

async function browseOutput(): Promise<void> {
  const selected = await saveDialog({
    title: t("editor.muxOutput"),
    defaultPath: outputPath.value,
    filters: [{ name: "MKV", extensions: ["mkv"] }],
  });
  if (typeof selected === "string" && selected) outputPath.value = selected;
}

function number(value: number): string {
  return new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(value);
}

function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${number(value)} ${units[unit]}`;
}

const videoFactor = computed(() => {
  // Conservative CRF -> relative bitrate heuristic for a rough size preview.
  const table = encoder.value === "h265"
    ? [[18, 0.68], [20, 0.55], [22, 0.45], [24, 0.37], [26, 0.30], [28, 0.25], [32, 0.18]]
    : [[16, 0.95], [18, 0.72], [20, 0.60], [22, 0.50], [24, 0.41], [26, 0.34], [30, 0.24]];
  const value = Math.max(0, Math.min(40, crf.value));
  let factor = table[table.length - 1][1];
  for (let i = 0; i < table.length - 1; i += 1) {
    const [x1, y1] = table[i];
    const [x2, y2] = table[i + 1];
    if (value >= x1 && value <= x2) {
      factor = y1 + ((value - x1) / (x2 - x1)) * (y2 - y1);
      break;
    }
  }
  if (value < table[0][0]) factor = table[0][1];
  if (["slow", "slower", "veryslow"].includes(preset.value)) factor *= 0.94;
  if (["fast", "faster", "veryfast", "superfast", "ultrafast"].includes(preset.value)) factor *= 1.09;
  return factor;
});

const estimatedBytes = computed(() => {
  if (!props.sizeBytes || props.sizeBytes <= 0) return null;
  if (!compressEnabled.value) return props.sizeBytes;
  // Approximate: keep audio+overhead around 12% and scale the video share.
  return Math.round(props.sizeBytes * (0.12 + 0.88 * videoFactor.value));
});

function start(): void {
  if (!outputPath.value.trim() || props.running) return;
  emit("start", {
    outputPath: outputPath.value.trim(),
    videoStream: props.videoStream,
    audioStreams: Array.from(selectedAudio.value),
    subtitleStreams: Array.from(selectedSubs.value),
    compress: {
      enabled: compressEnabled.value,
      encoder: encoder.value,
      crf: crf.value,
      preset: preset.value,
      threads: threads.value,
    },
  });
}

function close(): void {
  if (props.running) return;
  emit("close");
}

function streamLabel(stream: EditorStream): string {
  const parts = [stream.language || "und", stream.codec];
  if (stream.title) parts.push(stream.title);
  if (stream.default) parts.push("default");
  return parts.join(" · ");
}
</script>

<template>
  <div class="fixed inset-0 z-[100] flex items-center justify-center bg-black/65 p-3" @click.self="close">
    <div class="flex max-h-[92vh] w-[min(760px,96vw)] flex-col overflow-hidden rounded-xl border border-border bg-bg-primary shadow-2xl">
      <header class="flex items-center justify-between border-b border-border px-4 py-3">
        <div class="min-w-0">
          <h2 class="flex items-center gap-2 text-sm font-semibold text-text-primary">
            <Scissors class="h-4 w-4 text-accent" />
            {{ t("editor.muxTitle") }}
          </h2>
          <p class="mt-0.5 truncate text-[11px] text-text-muted" dir="auto">{{ videoName }}</p>
        </div>
        <button class="editor-tool" :disabled="running" @click="close">
          <X class="h-4 w-4" />
        </button>
      </header>

      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto p-4">
        <p v-if="error" class="rounded-md border border-error/30 bg-error/10 px-3 py-2 text-xs text-error">{{ error }}</p>
        <p v-if="running" class="text-xs text-text-secondary">{{ message || t("editor.muxRunning") }}</p>

        <div v-if="!!resultOutput" class="rounded-lg border border-success/30 bg-success/10 p-3 text-xs text-success">
          <p class="font-medium">{{ t("editor.muxComplete") }}</p>
          <p class="mt-1 break-all font-mono text-[11px]">{{ resultOutput }}</p>
          <p v-if="resultSize" class="mt-1">{{ t("editor.muxResultSize", { size: formatBytes(resultSize) }) }}</p>
        </div>

        <div class="space-y-2 rounded-lg border border-border bg-bg-secondary p-3">
          <label class="block text-[11px] font-medium text-text-secondary">{{ t("editor.muxOutput") }}</label>
          <div class="flex items-center gap-2">
            <input
              v-model="outputPath"
              data-testid="mux-output"
              class="min-w-0 flex-1 rounded-md border border-border bg-bg-primary px-2.5 py-1.5 font-mono text-[11px] text-text-primary outline-none focus:border-accent"
            />
            <button class="editor-secondary whitespace-nowrap" :disabled="running" @click="browseOutput">
              <FolderOpen class="h-3.5 w-3.5" /> {{ t("common.browse") }}
            </button>
          </div>
        </div>

        <div class="grid gap-3 md:grid-cols-2">
          <section class="rounded-lg border border-border bg-bg-secondary p-3">
            <div class="mb-2 flex items-center justify-between gap-2">
              <h3 class="text-xs font-semibold text-text-primary">{{ t("editor.muxAudio") }} ({{ selectedAudio.size }}/{{ audioStreams.length }})</h3>
              <div class="flex gap-1 text-[10px]">
                <button class="text-accent hover:underline" @click="selectAll('audio', true)">{{ t("editor.muxAll") }}</button>
                <span class="text-text-muted">·</span>
                <button class="text-accent hover:underline" @click="selectAll('audio', false)">{{ t("editor.muxNone") }}</button>
              </div>
            </div>
            <p v-if="audioStreams.length === 0" class="text-[11px] text-text-muted">—</p>
            <div class="max-h-40 space-y-1 overflow-y-auto pe-1">
              <label v-for="stream in audioStreams" :key="stream.index" class="flex cursor-pointer items-center gap-2 rounded px-1 py-1 text-[11px] text-text-secondary hover:bg-bg-hover">
                <input type="checkbox" class="accent-accent" :checked="selectedAudio.has(stream.index)" :disabled="running" @change="toggleAudio(stream.index)" />
                <span class="font-mono text-text-muted">#{{ stream.index }}</span>
                <span class="min-w-0 truncate">{{ streamLabel(stream) }}</span>
              </label>
            </div>
          </section>

          <section class="rounded-lg border border-border bg-bg-secondary p-3">
            <div class="mb-2 flex items-center justify-between gap-2">
              <h3 class="text-xs font-semibold text-text-primary">{{ t("editor.muxSubtitles") }} ({{ selectedSubs.size }})</h3>
              <div class="flex gap-1 text-[10px]">
                <button class="text-accent hover:underline" @click="selectAll('subs', true)">{{ t("editor.muxAll") }}</button>
                <span class="text-text-muted">·</span>
                <button class="text-accent hover:underline" @click="selectAll('subs', false)">{{ t("editor.muxNone") }}</button>
              </div>
            </div>
            <p class="mb-2 flex items-center gap-2 rounded bg-accent/10 px-2 py-1 text-[11px] text-accent">
              <span class="shrink-0">✓</span>
              <span class="min-w-0 truncate" dir="auto">{{ subtitleName }}</span>
              <span class="ms-auto shrink-0 text-[9px]">{{ t("editor.muxCurrentSub") }}</span>
            </p>
            <p v-if="subtitleStreams.length === 0" class="text-[11px] text-text-muted">{{ t("editor.muxNoEmbeddedSubs") }}</p>
            <div class="max-h-40 space-y-1 overflow-y-auto pe-1">
              <label v-for="stream in subtitleStreams" :key="stream.index" class="flex cursor-pointer items-center gap-2 rounded px-1 py-1 text-[11px] text-text-secondary hover:bg-bg-hover">
                <input type="checkbox" class="accent-accent" :checked="selectedSubs.has(stream.index)" :disabled="running" @change="toggleSub(stream.index)" />
                <span class="font-mono text-text-muted">#{{ stream.index }}</span>
                <span class="min-w-0 truncate">{{ streamLabel(stream) }}</span>
              </label>
            </div>
          </section>
        </div>

        <section class="space-y-3 rounded-lg border border-border bg-bg-secondary p-3">
          <label class="flex items-start gap-2 text-xs font-medium text-text-primary">
            <input v-model="compressEnabled" type="checkbox" class="mt-0.5 accent-accent" :disabled="running" data-testid="mux-compress" />
            <span>
              {{ t("editor.muxCompress") }}
              <small class="mt-0.5 block text-[10px] font-normal text-text-muted">{{ t("editor.muxCompressHint") }}</small>
            </span>
          </label>

          <div class="flex flex-wrap items-center gap-1.5 text-[10px]">
            <span class="text-text-muted">{{ t("editor.muxSuggest") }}</span>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('high')">{{ t("editor.muxSuggestHigh") }}</button>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('balanced')">{{ t("editor.muxSuggestBalanced") }}</button>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('small')">{{ t("editor.muxSuggestSmall") }}</button>
          </div>

          <div v-if="compressEnabled" class="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxCodec") }}
              <select v-model="encoder" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary">
                <option value="h264">H.264 (x264)</option>
                <option value="h265">HEVC (x265)</option>
              </select>
            </label>
            <label class="text-[11px] text-text-secondary">
              CRF
              <input v-model.number="crf" type="number" min="16" max="32" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" />
              <small class="mt-0.5 block text-[9px] text-text-muted">{{ t("editor.muxCrfHint") }}</small>
            </label>
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxPreset") }}
              <select v-model="preset" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary">
                <option v-for="p in ['veryfast', 'fast', 'medium', 'slow', 'veryslow']" :key="p" :value="p">{{ p }}</option>
              </select>
            </label>
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxThreads") }}
              <input v-model.number="threads" type="number" min="0" max="64" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" />
              <small class="mt-0.5 block text-[9px] text-text-muted">{{ t("editor.muxThreadsHint") }}</small>
            </label>
          </div>
        </section>

        <div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg-secondary px-3 py-2 text-xs">
          <span class="text-text-secondary">
            {{ compressEnabled ? t("editor.muxEstimateCompressed") : t("editor.muxEstimateCopy") }}:
            <strong class="text-text-primary">≈ {{ formatBytes(estimatedBytes) }}</strong>
          </span>
          <span class="text-[10px] text-text-muted">{{ t("editor.muxEstimateNote") }}</span>
        </div>

        <div v-if="running" class="space-y-1.5">
          <div class="flex items-center justify-between text-[11px] text-text-secondary">
            <span class="inline-flex items-center gap-1.5"><Loader2 class="h-3.5 w-3.5 animate-spin text-accent" /> {{ t("editor.muxRunning") }}</span>
            <span class="font-mono">{{ Math.round(progress) }}%</span>
          </div>
          <div class="h-2 overflow-hidden rounded-full bg-bg-tertiary">
            <div class="h-full rounded-full bg-accent transition-all" :style="{ width: `${progress}%` }" />
          </div>
        </div>
      </div>

      <footer class="flex items-center justify-end gap-2 border-t border-border px-4 py-3">
        <button v-if="running" class="rounded-md border border-error/40 px-3 py-1.5 text-xs text-error hover:bg-error/10" @click="emit('cancel')">
          {{ t("editor.muxCancel") }}
        </button>
        <button class="editor-secondary" :disabled="running" @click="close">{{ t("common.close") }}</button>
        <button
          v-if="!resultOutput"
          class="rounded-md bg-accent px-4 py-1.5 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"
          :disabled="running || !outputPath.trim()"
          data-testid="mux-start"
          @click="start"
        >
          {{ running ? t("editor.muxRunning") : t("editor.muxStart") }}
        </button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
@reference "../../style.css";
.editor-secondary {
  @apply inline-flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:opacity-40;
}
.editor-tool {
  @apply inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:opacity-40;
}
</style>
