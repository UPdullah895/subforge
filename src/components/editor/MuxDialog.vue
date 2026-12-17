<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { FolderOpen, Loader2, Scissors, X, HelpCircle } from "lucide-vue-next";
import type { EditorStream } from "../../stores/editorStore";
import { save as saveDialog } from "../../utils/dialog";

import type { MuxStartPayload, MuxTrackSpec } from "./mux";
import { apiInvoke } from "../../api/client";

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
  subtitleLanguage?: string | null;
  subtitleMeta?: Partial<MuxTrackSpec>;
  initialOutput: string;
  videoStream: number | null;
  running: boolean;
  paused: boolean;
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
  (e: "pause"): void;
}>();

const outputPath = ref(props.initialOutput);
const tracks = ref<MuxTrackSpec[]>([
  ...props.audioStreams.map((stream) => ({
    key: `audio-${stream.index}`,
    source: "embedded" as const,
    kind: "audio" as const,
    index: stream.index,
    codec: stream.codec,
    enabled: true,
    language: stream.language || "und",
    name: stream.title || "",
    default: stream.default,
    forced: false,
    hearingImpaired: false,
    visualImpaired: false,
    commentary: false,
    originalLanguage: false,
    textDescriptions: false,
  })),
  ...props.subtitleStreams.map((stream) => ({
    key: `subtitle-${stream.index}`,
    source: "embedded" as const,
    kind: "subtitle" as const,
    index: stream.index,
    codec: stream.codec,
    enabled: true,
    language: stream.language || "und",
    name: stream.title || "",
    default: stream.default,
    forced: false,
    hearingImpaired: false,
    visualImpaired: false,
    commentary: false,
    originalLanguage: false,
    textDescriptions: false,
  })),
  {
    key: "current-subtitle",
    source: "current" as const,
    kind: "subtitle" as const,
    index: null,
    codec: "subtitle",
    enabled: true,
    language: props.subtitleMeta?.language || props.subtitleLanguage || "und",
    name: props.subtitleMeta?.name ?? "",
    default: props.subtitleMeta?.default ?? false,
    forced: props.subtitleMeta?.forced ?? false,
    hearingImpaired: props.subtitleMeta?.hearingImpaired ?? false,
    visualImpaired: props.subtitleMeta?.visualImpaired ?? false,
    commentary: props.subtitleMeta?.commentary ?? false,
    originalLanguage: props.subtitleMeta?.originalLanguage ?? false,
    textDescriptions: props.subtitleMeta?.textDescriptions ?? false,
  },
]);
watch(
  () => props.subtitleMeta,
  (meta) => {
    if (!meta || props.running) return;
    tracks.value = tracks.value.map((track) =>
      track.source === "current" ? { ...track, ...meta } : track
    );
  },
  { deep: true }
);
const selectedKey = ref<string | null>(tracks.value[0]?.key ?? null);
const selectedTrack = computed(() => tracks.value.find((track) => track.key === selectedKey.value) ?? null);
const advancedFlags = [
  { key: "hearingImpaired", labelKey: "editor.muxFlagHearing" },
  { key: "visualImpaired", labelKey: "editor.muxFlagVisual" },
  { key: "commentary", labelKey: "editor.muxFlagCommentary" },
  { key: "originalLanguage", labelKey: "editor.muxFlagOriginal" },
  { key: "textDescriptions", labelKey: "editor.muxFlagDescriptions" },
] as const;
const compressEnabled = ref(false);
const encoder = ref<"h264" | "h265" | "av1" | "av2">("h264");
const crf = ref(22);
const preset = ref("medium");
const useGpu = ref(false);
const cpuPercent = ref(100);
const keepAttachments = ref(true);
const splitEnabled = ref(false);
const splitMinutes = ref(10);
const startPaused = ref(false);
const metadataOnly = ref(false);
const mode = ref<"simple" | "advanced">("simple");
const idleMode = ref(false);
const capabilities = ref<{ cpuCores: number; gpuName: string | null; encoders: string[] } | null>(null);

interface SavedPreset {
  name: string;
  compression: {
    enabled: boolean;
    encoder: string;
    crf: number;
    preset: string;
    useGpu: boolean;
    cpuPercent: number;
  };
  tracks: MuxTrackSpec[];
}

const PRESET_KEY = "subforge.muxPresets";
const presets = ref<SavedPreset[]>([]);
const presetName = ref("");

function loadPresets(): void {
  try {
    const raw = localStorage.getItem(PRESET_KEY);
    presets.value = raw ? (JSON.parse(raw) as SavedPreset[]) : [];
  } catch {
    presets.value = [];
  }
}

function persistPresets(): void {
  try {
    localStorage.setItem(PRESET_KEY, JSON.stringify(presets.value));
  } catch {
    // Storage may be unavailable in a restricted environment.
  }
}

function savePreset(): void {
  const name = presetName.value.trim();
  if (!name) return;
  const entry: SavedPreset = {
    name,
    compression: {
      enabled: compressEnabled.value,
      encoder: encoder.value,
      crf: crf.value,
      preset: preset.value,
      useGpu: useGpu.value,
      cpuPercent: cpuPercent.value,
    },
    tracks: tracks.value.map((track) => ({ ...track })),
  };
  const existing = presets.value.findIndex((item) => item.name === name);
  if (existing >= 0) presets.value[existing] = entry;
  else presets.value.push(entry);
  persistPresets();
  presetName.value = "";
}

function applyPreset(name: string): void {
  const entry = presets.value.find((item) => item.name === name);
  if (!entry) return;
  compressEnabled.value = entry.compression.enabled;
  encoder.value = entry.compression.encoder as typeof encoder.value;
  crf.value = entry.compression.crf;
  preset.value = entry.compression.preset;
  useGpu.value = entry.compression.useGpu;
  cpuPercent.value = entry.compression.cpuPercent;
  tracks.value = tracks.value.map((track) => {
    const saved = entry.tracks.find(
      (item) => item.key === track.key || (item.kind === track.kind && item.index === track.index && item.source === track.source)
    );
    if (!saved) return track;
    return {
      ...track,
      enabled: saved.enabled,
      language: saved.language,
      name: saved.name,
      default: saved.default,
      forced: saved.forced,
      hearingImpaired: saved.hearingImpaired,
      visualImpaired: saved.visualImpaired,
      commentary: saved.commentary,
      originalLanguage: saved.originalLanguage,
      textDescriptions: saved.textDescriptions,
    };
  });
}

function deletePreset(name: string): void {
  presets.value = presets.value.filter((item) => item.name !== name);
  persistPresets();
}

onMounted(async () => {
  loadPresets();
  try {
    capabilities.value = await apiInvoke("mux_capabilities");
  } catch {
    capabilities.value = null;
  }
});



function moveTrack(index: number, delta: number): void {
  const target = index + delta;
  if (target < 0 || target >= tracks.value.length) return;
  const next = [...tracks.value];
  const [item] = next.splice(index, 1);
  next.splice(target, 0, item);
  tracks.value = next;
}

function setAllTracks(kind: "audio" | "subtitle", enabled: boolean): void {
  tracks.value = tracks.value.map((track) =>
    track.kind === kind && track.source === "embedded" ? { ...track, enabled } : track
  );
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
    : encoder.value === "av1" || encoder.value === "av2"
      ? [[20, 0.55], [24, 0.43], [28, 0.34], [32, 0.27], [36, 0.21], [40, 0.16]]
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
    keepAttachments: keepAttachments.value,
    splitMinutes: splitEnabled.value && splitMinutes.value > 0 ? splitMinutes.value : null,
    startPaused: startPaused.value,
    metadataOnly: metadataOnly.value,
    idleMode: idleMode.value,
    tracks: tracks.value.map((track) => ({ ...track })),
    compress: {
      enabled: compressEnabled.value,
      encoder: encoder.value,
      crf: crf.value,
      preset: preset.value,
      threads: 0,
      useGpu: useGpu.value,
      cpuPercent: cpuPercent.value,
    },
  });
}

function close(): void {
  if (props.running) return;
  emit("close");
}

</script>

<template>
  <div class="fixed inset-0 z-[100] flex items-center justify-center bg-black/65 p-3" @click.self="close">
    <div
      class="flex max-h-[95vh] flex-col overflow-hidden rounded-xl border border-border bg-bg-primary shadow-2xl"
      :class="mode === 'simple' ? 'w-[min(740px,96vw)]' : 'w-[min(1020px,97vw)]'"
    >
      <header class="flex items-center justify-between border-b border-border px-4 py-3">
        <div class="min-w-0">
          <h2 class="flex items-center gap-2 text-sm font-semibold text-text-primary">
            <Scissors class="h-4 w-4 text-accent" />
            {{ t("editor.muxTitle") }}
          </h2>
          <p class="mt-0.5 truncate text-[11px] text-text-muted" dir="auto">{{ videoName }}</p>
        </div>
        <div class="flex items-center gap-2">
          <div class="inline-flex rounded-md border border-border p-0.5 text-[11px]">
            <button
              class="rounded px-2 py-1 transition-colors"
              :class="mode === 'simple' ? 'bg-accent text-white' : 'text-text-secondary hover:bg-bg-hover'"
              data-testid="mux-mode-simple"
              @click="mode = 'simple'"
            >
              {{ t("editor.muxSimple") }}
            </button>
            <button
              class="rounded px-2 py-1 transition-colors"
              :class="mode === 'advanced' ? 'bg-accent text-white' : 'text-text-secondary hover:bg-bg-hover'"
              data-testid="mux-mode-advanced"
              @click="mode = 'advanced'"
            >
              {{ t("editor.muxAdvanced") }}
            </button>
          </div>
          <button class="editor-tool" :disabled="running" @click="close">
            <X class="h-4 w-4" />
          </button>
        </div>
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
          <div class="flex flex-wrap items-center gap-4 text-[11px] text-text-secondary">
            <label v-if="mode === 'advanced'" class="flex items-center gap-2">
              <input v-model="keepAttachments" type="checkbox" :disabled="running" data-testid="mux-keep-attachments" />
              {{ t("editor.muxKeepAttachments") }}
            </label>
            <label v-if="mode === 'advanced'" class="flex items-center gap-2">
              <input v-model="splitEnabled" type="checkbox" :disabled="running" data-testid="mux-split-enabled" />
              {{ t("editor.muxSplit") }}
            </label>
            <label v-if="mode === 'advanced' && splitEnabled" class="flex items-center gap-1.5">
              <input v-model.number="splitMinutes" type="number" min="1" max="600" :disabled="running" class="w-16 rounded border border-border bg-bg-primary px-1.5 py-0.5 text-center text-xs text-text-primary" />
              {{ t("editor.muxSplitMinutes") }}
            </label>
            <label v-if="mode === 'advanced'" class="flex items-center gap-2">
              <input v-model="startPaused" type="checkbox" :disabled="running" data-testid="mux-start-paused" />
              {{ t("editor.muxStartPaused") }}
            </label>
            <label v-if="mode === 'advanced'" class="flex items-center gap-2">
              <input v-model="idleMode" type="checkbox" :disabled="running" data-testid="mux-idle-mode" />
              {{ t("editor.muxIdleMode") }}
            </label>
          </div>
        </div>

        <section v-if="mode === 'advanced'" class="rounded-lg border border-border bg-bg-secondary p-3">
          <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
            <h3 class="text-xs font-semibold text-text-primary">{{ t("editor.muxPresets") }}</h3>
            <span class="text-text-muted" :title="t('editor.muxPresetsHint')"><HelpCircle class="h-3.5 w-3.5" /></span>
          </div>
          <div class="flex flex-wrap items-center gap-2 text-[11px]">
            <select
              class="min-w-40 rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary"
              :disabled="running || !presets.length"
              data-testid="mux-preset-select"
              @change="applyPreset(($event.target as HTMLSelectElement).value); ($event.target as HTMLSelectElement).value = ''"
            >
              <option value="">{{ t("editor.muxApplyPreset") }}</option>
              <option v-for="item in presets" :key="item.name" :value="item.name">{{ item.name }}</option>
            </select>
            <input
              v-model="presetName"
              :disabled="running"
              :placeholder="t('editor.muxPresetName')"
              class="min-w-32 flex-1 rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary outline-none focus:border-accent"
            />
            <button class="editor-secondary !py-1" :disabled="running || !presetName.trim()" @click="savePreset">
              {{ t("editor.muxSavePreset") }}
            </button>
            <button
              v-for="item in presets"
              :key="`del-${item.name}`"
              class="rounded px-1.5 py-1 text-[10px] text-text-muted hover:bg-error/10 hover:text-error"
              :title="`${t('editor.muxDeletePreset')}: ${item.name}`"
              :disabled="running"
              @click="deletePreset(item.name)"
            >
              ×
            </button>
          </div>
        </section>

        <section class="rounded-lg border border-border bg-bg-secondary p-3">
          <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 class="flex items-center gap-1.5 text-xs font-semibold text-text-primary">
                {{ t("editor.muxTracks") }} ({{ tracks.filter((track) => track.enabled).length }}/{{ tracks.length }})
                <span class="font-normal text-text-muted" :title="t('editor.muxTracksHint')"><HelpCircle class="h-3.5 w-3.5" /></span>
              </h3>
            </div>
            <div class="flex flex-wrap items-center gap-1 text-[10px]">
              <button class="text-accent hover:underline" @click="setAllTracks('audio', true)">{{ t("editor.muxAllAudio") }}</button>
              <span class="text-text-muted">·</span>
              <button class="text-accent hover:underline" @click="setAllTracks('audio', false)">{{ t("editor.muxNoAudio") }}</button>
              <span class="text-text-muted">|</span>
              <button class="text-accent hover:underline" @click="setAllTracks('subtitle', true)">{{ t("editor.muxAllSubtitles") }}</button>
              <span class="text-text-muted">·</span>
              <button class="text-accent hover:underline" @click="setAllTracks('subtitle', false)">{{ t("editor.muxNoSubtitles") }}</button>
            </div>
          </div>
          <div class="overflow-x-auto rounded-md border border-border bg-bg-primary">
            <table class="w-full text-[11px]" :class="mode === 'advanced' ? 'min-w-[900px]' : 'min-w-[480px]'">
              <thead class="border-b border-border text-text-muted">
                <tr>
                  <th v-if="mode === 'advanced'" class="px-2 py-1.5 text-start font-medium">{{ t("editor.muxOrder") }}</th>
                  <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.streamType") }}</th>
                  <th v-if="mode === 'advanced'" class="px-2 py-1.5 text-start font-medium">{{ t("editor.streamCodec") }}</th>
                  <th class="px-2 py-1.5 text-center font-medium">{{ t("editor.muxInclude") }}</th>
                  <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.language") }}</th>
                  <th v-if="mode === 'advanced'" class="px-2 py-1.5 text-start font-medium">{{ t("editor.trackName") }}</th>
                  <th class="px-2 py-1.5 text-center font-medium">{{ t("editor.defaultTrack") }}</th>
                  <th v-if="mode === 'advanced'" class="px-2 py-1.5 text-center font-medium">{{ t("editor.muxForced") }}</th>
                </tr>
              </thead>
              <tbody>
                <template v-for="(track, index) in tracks" :key="track.key">
                <tr
                  v-if="track.source !== 'current'"
                  class="cursor-pointer border-b border-border/60 last:border-0"
                  :class="{ 'opacity-45': !track.enabled, 'bg-accent/10': selectedKey === track.key }"
                  @click="selectedKey = track.key"
                >
                  <td v-if="mode === 'advanced'" class="px-1 py-1">
                    <div class="flex items-center gap-0.5">
                      <span class="w-5 font-mono text-text-muted">{{ index + 1 }}</span>
                      <button class="rounded p-0.5 text-text-muted hover:bg-bg-hover hover:text-text-primary disabled:opacity-20" :disabled="running || index === 0" :title="t('editor.muxMoveUp')" @click="moveTrack(index, -1)">↑</button>
                      <button class="rounded p-0.5 text-text-muted hover:bg-bg-hover hover:text-text-primary disabled:opacity-20" :disabled="running || index === tracks.length - 1" :title="t('editor.muxMoveDown')" @click="moveTrack(index, 1)">↓</button>
                    </div>
                  </td>
                  <td class="px-2 py-1">
                    <span class="rounded bg-bg-secondary px-1.5 py-0.5 text-[10px] text-text-secondary" :title="track.source === 'current' ? t('editor.subtitlePropsInEditor') : undefined">
                      {{ track.source === "current" ? t("editor.muxCurrentSub") : t(track.kind === "audio" ? "editor.muxAudio" : "editor.muxSubtitles") }}
                    </span>
                  </td>
                  <td v-if="mode === 'advanced'" class="px-2 py-1 font-mono text-[10px] text-text-muted">
                    {{ track.source === "current" ? "sidecar" : `#${track.index} · ${track.codec}` }}
                  </td>
                  <td class="px-2 py-1 text-center">
                    <input v-model="track.enabled" type="checkbox" :disabled="running" :data-testid="`mux-track-enabled-${track.key}`" />
                  </td>
                  <td v-if="track.source !== 'current'" class="px-1 py-1">
                    <input
                      v-model="track.language"
                      :disabled="running || !track.enabled"
                      list="mux-language-codes"
                      :placeholder="t('editor.muxLanguagePlaceholder')"
                      :data-testid="`mux-track-language-${track.key}`"
                      class="w-20 rounded border border-border bg-bg-primary px-1.5 py-1 font-mono text-[11px] text-text-primary outline-none focus:border-accent disabled:opacity-50"
                    />
                  </td>
                  <td v-else class="px-2 py-1 text-text-muted" :title="t('editor.subtitlePropsInEditor')">—</td>
                  <td v-if="mode === 'advanced' && track.source !== 'current'" class="px-1 py-1">
                    <input
                      v-model="track.name"
                      :disabled="running || !track.enabled"
                      :placeholder="t('editor.muxNamePlaceholder')"
                      :data-testid="`mux-track-name-${track.key}`"
                      class="w-full min-w-32 rounded border border-border bg-bg-primary px-1.5 py-1 text-[11px] text-text-primary outline-none focus:border-accent disabled:opacity-50"
                      dir="auto"
                    />
                  </td>
                  <td v-else-if="mode === 'advanced'" class="px-2 py-1 text-text-muted" :title="t('editor.subtitlePropsInEditor')">—</td>
                  <td v-if="track.source !== 'current'" class="px-2 py-1 text-center">
                    <input v-model="track.default" type="checkbox" :disabled="running || !track.enabled" :data-testid="`mux-track-default-${track.key}`" />
                  </td>
                  <td v-else class="px-2 py-1 text-center text-text-muted" :title="t('editor.subtitlePropsInEditor')">—</td>
                  <td v-if="mode === 'advanced' && track.source !== 'current'" class="px-2 py-1 text-center">
                    <input v-model="track.forced" type="checkbox" :disabled="running || !track.enabled || track.kind === 'audio'" :data-testid="`mux-track-forced-${track.key}`" />
                  </td>
                  <td v-else-if="mode === 'advanced'" class="px-2 py-1 text-center text-text-muted" :title="t('editor.subtitlePropsInEditor')">—</td>
                </tr>
              </tbody>
            </table>
          </div>
          <div v-if="mode === 'advanced' && selectedTrack && selectedTrack.source !== 'current'" class="mt-2 rounded-md border border-border bg-bg-primary p-2.5">
            <div class="mb-1.5 flex flex-wrap items-center gap-2 text-[11px]">
              <span class="font-semibold text-text-primary">{{ t("editor.muxAdvancedFlags") }}</span>
              <span class="text-text-muted">#{{ selectedTrack.index ?? "current" }} · {{ selectedTrack.codec }} · {{ selectedTrack.kind }}</span>
            </div>
            <div class="flex flex-wrap gap-x-4 gap-y-1.5 text-[11px] text-text-secondary">
              <label v-for="flag in advancedFlags" :key="flag.key" class="inline-flex cursor-pointer items-center gap-1.5">
                <input
                  v-model="selectedTrack[flag.key]"
                  type="checkbox"
                  :disabled="running || !selectedTrack.enabled || (flag.key === 'textDescriptions' && selectedTrack.kind === 'audio')"
                  :data-testid="`mux-track-${flag.key}`"
                />
                {{ t(flag.labelKey) }}
              </label>
            </div>
          </div>
          <datalist id="mux-language-codes">
            <option v-for="code in ['ara', 'eng', 'fre', 'ger', 'spa', 'ita', 'por', 'tur', 'rus', 'jpn', 'kor', 'chi', 'hin', 'urd', 'per']" :key="code" :value="code" />
          </datalist>
        </section>

        <section v-if="mode === 'advanced'" class="space-y-3 rounded-lg border border-border bg-bg-secondary p-3">
          <label class="flex items-start gap-2 text-xs font-medium text-text-primary">
            <input v-model="metadataOnly" type="checkbox" class="mt-0.5 accent-accent" :disabled="running" data-testid="mux-metadata-only" />
            <span>
              <span class="inline-flex items-center gap-1">{{ t("editor.muxMetadataOnly") }}<span class="font-normal text-text-muted" :title="t('editor.muxMetadataOnlyHint')"><HelpCircle class="h-3.5 w-3.5" /></span></span>
            </span>
          </label>
          <label class="flex items-start gap-2 text-xs font-medium text-text-primary">
            <input v-model="compressEnabled" type="checkbox" class="mt-0.5 accent-accent" :disabled="running || metadataOnly" data-testid="mux-compress" />
            <span>
              <span class="inline-flex items-center gap-1">{{ t("editor.muxCompress") }}<span class="font-normal text-text-muted" :title="t('editor.muxCompressHint')"><HelpCircle class="h-3.5 w-3.5" /></span></span>
            </span>
          </label>

          <div class="flex flex-wrap items-center gap-1.5 text-[10px]">
            <span class="text-text-muted">{{ t("editor.muxSuggest") }}</span>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('high')">{{ t("editor.muxSuggestHigh") }}</button>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('balanced')">{{ t("editor.muxSuggestBalanced") }}</button>
            <button class="editor-secondary !py-1" :disabled="running" @click="applySuggestion('small')">{{ t("editor.muxSuggestSmall") }}</button>
          </div>
          <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-[10px] text-text-muted">
            <span v-if="capabilities?.gpuName" class="text-success">GPU: {{ capabilities.gpuName }}</span>
            <span v-else>{{ t("editor.muxNoGpu") }}</span>
            <label v-if="capabilities?.gpuName" class="inline-flex cursor-pointer items-center gap-1.5 text-text-secondary">
              <input v-model="useGpu" type="checkbox" :disabled="running" />
              {{ t("editor.muxUseGpu") }}
            </label>
            <span v-if="capabilities">CPU: {{ capabilities.cpuCores }} cores</span>
          </div>

          <div v-if="compressEnabled" class="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxCodec") }}
              <select v-model="encoder" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary">
                <option value="h264">H.264</option>
                <option value="h265">HEVC</option>
                <option value="av1">AV1 (SVT-AV1 / NVENC)</option>
                <option value="av2" disabled>AV2 (no encoder yet)</option>
              </select>
            </label>
            <label class="text-[11px] text-text-secondary">
              CRF
              <input v-model.number="crf" type="number" min="16" max="32" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" />
              <span class="ms-1 inline-block align-middle text-text-muted" :title="t('editor.muxCrfHint')"><HelpCircle class="h-3 w-3" /></span>
            </label>
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxPreset") }}
              <select v-model="preset" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary">
                <option v-for="p in ['veryfast', 'fast', 'medium', 'slow', 'veryslow']" :key="p" :value="p">{{ p }}</option>
              </select>
            </label>
            <label class="text-[11px] text-text-secondary">
              {{ t("editor.muxCpuPercent") }}
              <input v-model.number="cpuPercent" type="number" min="10" max="100" :disabled="running" class="mt-1 w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" />
              <span class="ms-1 inline-block align-middle text-text-muted" :title="t('editor.muxCpuPercentHint')"><HelpCircle class="h-3 w-3" /></span>
            </label>
          </div>
        </section>

        <div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg-secondary px-3 py-2 text-xs">
          <span class="text-text-secondary">
            {{ compressEnabled ? t("editor.muxEstimateCompressed") : t("editor.muxEstimateCopy") }}:
            <strong class="text-text-primary">≈ {{ formatBytes(estimatedBytes) }}</strong>
          </span>
          <span class="text-text-muted" :title="t('editor.muxEstimateNote')"><HelpCircle class="h-3.5 w-3.5" /></span>
        </div>

        <div v-if="running" class="space-y-1.5">
          <div class="flex items-center justify-between text-[11px] text-text-secondary">
            <span class="inline-flex items-center gap-1.5"><Loader2 class="h-3.5 w-3.5 animate-spin text-accent" /> {{ paused ? t("editor.muxPaused") : t("editor.muxRunning") }}</span>
            <span class="font-mono">{{ Math.round(progress) }}%</span>
          </div>
          <div class="h-2 overflow-hidden rounded-full bg-bg-tertiary">
            <div class="h-full rounded-full bg-accent transition-all" :style="{ width: `${progress}%` }" />
          </div>
        </div>
      </div>

      <footer class="flex items-center justify-end gap-2 border-t border-border px-4 py-3">
        <button v-if="running" class="editor-secondary" data-testid="mux-pause" @click="emit('pause')">
          {{ paused ? t("editor.muxResume") : t("editor.muxPause") }}
        </button>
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
