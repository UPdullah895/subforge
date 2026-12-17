<script setup lang="ts">
import { ref, computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { apiInvoke, isTauri } from "../api/client";
import { useI18n } from "vue-i18n";
import { FileVideo, ChevronDown, ChevronRight, Pencil, Languages, Combine, Clapperboard, Eye, Play, Pause, Volume2, VolumeX, Maximize } from "lucide-vue-next";
import type { ExternalSub, VideoFileInfo } from "../stores/batchStore";

const { t } = useI18n();
const previewPath = ref<string | null>(null);
const previewSrc = ref("");
const previewCues = ref<Array<{ startMs: number; endMs: number; text: string }>>([]);
const previewText = ref("");
const previewVideo = ref<HTMLVideoElement | null>(null);
const previewError = ref("");
const previewSubtitlePath = ref<string | null>(null);
const previewSubtitleOn = ref(false);
const previewPlaying = ref(false);
const previewCurrent = ref(0);
const previewDuration = ref(0);
const previewMuted = ref(false);
const previewShell = ref<HTMLElement | null>(null);

async function openPreview(path: string): Promise<void> {
  previewPath.value = path;
  previewError.value = "";
  previewText.value = "";
  previewCues.value = [];
  previewSubtitlePath.value = null;
  previewSubtitleOn.value = false;
  previewPlaying.value = false;
  previewCurrent.value = 0;
  previewDuration.value = 0;
  previewMuted.value = false;
  previewSrc.value = isTauri() ? convertFileSrc(path) : path;
  try {
    const sidecar = await apiInvoke<string | null>("editor_find_sidecar", { video: path });
    previewSubtitlePath.value = sidecar;
    if (sidecar) {
      const loaded = await apiInvoke<{ cues: Array<{ start_ms?: number; end_ms?: number; startMs?: number; endMs?: number; text: string }> }>("editor_load_subtitle", { path: sidecar });
      previewCues.value = (loaded.cues ?? []).map((cue) => ({
        startMs: cue.startMs ?? cue.start_ms ?? 0,
        endMs: cue.endMs ?? cue.end_ms ?? 0,
        text: cue.text ?? "",
      }));
    }
  } catch (e) {
    previewError.value = e instanceof Error ? e.message : String(e);
  }
}

function onPreviewTime(): void {
  const ms = (previewVideo.value?.currentTime ?? 0) * 1000;
  previewCurrent.value = ms;
  const cue = previewSubtitleOn.value
    ? previewCues.value.find((item) => ms >= item.startMs && ms <= item.endMs)
    : undefined;
  previewText.value = cue?.text ?? "";
}

function togglePreview(): void {
  const el = previewVideo.value;
  if (!el) return;
  if (el.paused) void el.play();
  else el.pause();
}

function onPreviewMeta(): void {
  previewDuration.value = (previewVideo.value?.duration ?? 0) * 1000;
}

function seekPreview(event: Event): void {
  const ms = Number((event.target as HTMLInputElement).value);
  if (previewVideo.value) previewVideo.value.currentTime = ms / 1000;
  previewCurrent.value = ms;
}

function togglePreviewMute(): void {
  const el = previewVideo.value;
  if (!el) return;
  el.muted = !el.muted;
  previewMuted.value = el.muted;
}

async function fullscreenPreview(): Promise<void> {
  const target = previewShell.value;
  if (!target) return;
  if (document.fullscreenElement) await document.exitFullscreen();
  else await target.requestFullscreen?.();
}

function previewTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

function previewSubtitleLabel(): string {
  const path = previewSubtitlePath.value ?? "";
  const name = path.split(/[\\/]/).pop() ?? "";
  return name || path;
}

function closePreview(): void {
  previewVideo.value?.pause();
  previewPath.value = null;
  previewSrc.value = "";
  previewCues.value = [];
  previewText.value = "";
  previewSubtitlePath.value = null;
  previewSubtitleOn.value = false;
}

const props = defineProps<{
  files: VideoFileInfo[];
  selected: Set<string>;
}>();

const emit = defineEmits<{
  (e: "toggle", path: string): void;
  (e: "toggleAll"): void;
  (e: "rename", path: string): void;
  (e: "autoTranslate", path: string): void;
  (e: "mergeSubs", path: string): void;
  (e: "openEditor", path: string): void;
}>();

const expanded = ref<Set<string>>(new Set());

function toggleExpand(path: string) {
  if (expanded.value.has(path)) {
    expanded.value.delete(path);
  } else {
    expanded.value.add(path);
  }
}

const allSelected = computed(() => {
  return props.files.length > 0 && props.files.every((f) => props.selected.has(f.path));
});

function toggleAll() {
  emit("toggleAll");
}

function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1);
}

function hasError(file: VideoFileInfo): boolean {
  return file.external_subs.some((s) => s.status === "error");
}

function badgeClass(status: ExternalSub["status"]): string {
  if (status === "ok") return "bg-success/10 text-success border-success/20";
  if (status === "error") return "bg-error/10 text-error border-error/20";
  return "bg-warning/10 text-warning border-warning/20 animate-pulse";
}
</script>

<template>
  <div class="overflow-x-auto rounded-lg border border-border">
    <table class="w-full text-sm">
      <thead>
        <tr class="bg-bg-tertiary text-text-secondary text-left">
          <th class="px-4 py-3 w-10">
            <input
              type="checkbox"
              :checked="allSelected"
              class="rounded border-border bg-bg-primary text-accent focus:ring-accent"
              @change="toggleAll"
            />
          </th>
          <th class="px-4 py-3 font-medium">{{ t("batchFileList.file") }}</th>
          <th class="px-4 py-3 font-medium text-center">{{ t("batchFileList.video") }}</th>
          <th class="px-4 py-3 font-medium text-center">{{ t("batchFileList.audio") }}</th>
          <th class="px-4 py-3 font-medium text-center">{{ t("batchFileList.subs") }}</th>
          <th class="px-4 py-3 font-medium">{{ t("batchFileList.externalSubs") }}</th>
          <th class="px-4 py-3 font-medium w-10"></th>
        </tr>
      </thead>
      <tbody class="divide-y divide-border">
        <template v-for="file in props.files" :key="file.path">
          <tr class="hover:bg-bg-hover transition-colors">
            <td class="px-4 py-3">
              <input
                type="checkbox"
                :checked="props.selected.has(file.path)"
                class="rounded border-border bg-bg-primary text-accent focus:ring-accent"
                @change="emit('toggle', file.path)"
              />
            </td>
            <td class="px-4 py-3">
              <div class="flex items-center gap-2">
                <FileVideo class="w-4 h-4 text-text-muted shrink-0" />
                <span class="text-text-primary truncate max-w-xs">{{ file.name }}</span>
              </div>
            </td>
            <td class="px-4 py-3 text-center text-text-muted">{{ file.video_count }}</td>
            <td class="px-4 py-3 text-center text-text-muted">{{ file.audio_count }}</td>
            <td class="px-4 py-3 text-center text-text-muted">{{ file.subtitle_count }}</td>
            <td class="px-4 py-3">
              <div class="flex flex-wrap gap-1">
                <span
                  v-for="sub in file.external_subs"
                  :key="sub.path"
                  class="px-1.5 py-0.5 rounded border text-[10px] font-medium uppercase"
                  :class="badgeClass(sub.status)"
                  :title="sub.status === 'error' ? sub.error_message : baseName(sub.path)"
                >
                  {{ sub.lang }}<template v-if="sub.flavor"> · {{ sub.flavor }}</template>
                </span>
                <span v-if="file.external_subs.length === 0" class="text-xs text-text-muted">—</span>
              </div>
            </td>
            <td class="px-4 py-3">
              <div class="flex items-center gap-1">
                <button
                  class="rounded p-1 text-text-muted transition-colors hover:bg-bg-hover hover:text-accent"
                  :title="t('batch.previewInEditor')"
                  :aria-label="t('batch.previewInEditor')"
                  data-testid="batch-preview-editor"
                  @click="openPreview(file.path)"
                >
                  <Eye class="w-4 h-4" />
                </button>
                <button
                  class="rounded p-1 text-text-muted transition-colors hover:bg-bg-hover hover:text-accent"
                  :title="t('batch.openInEditor')"
                  :aria-label="t('batch.openInEditor')"
                  data-testid="batch-open-editor"
                  @click="emit('openEditor', file.path)"
                >
                  <Clapperboard class="w-4 h-4" />
                </button>
                <button
                  class="text-text-muted hover:text-text-primary"
                  :title="t('batchFileList.details')"
                  @click="toggleExpand(file.path)"
                >
                  <ChevronDown v-if="expanded.has(file.path)" class="w-4 h-4" />
                  <ChevronRight v-else class="w-4 h-4" />
                </button>
              </div>
            </td>
          </tr>
          <tr v-if="hasError(file)" class="bg-error/5">
            <td colspan="7" class="px-4 py-2">
              <div class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-error">
                <span v-for="sub in file.external_subs.filter((s) => s.status === 'error')" :key="sub.path">
                  <strong class="uppercase">{{ sub.lang }}</strong>: {{ sub.error_message || t("batchFileList.externalSubError") }}
                </span>
              </div>
            </td>
          </tr>
          <tr v-if="expanded.has(file.path)" class="bg-bg-secondary">
            <td colspan="7" class="px-4 py-3">
              <div class="text-xs text-text-secondary space-y-1">
                <p class="font-mono text-text-muted">{{ file.path }}</p>
                <div class="flex items-center justify-between mt-2">
                  <div class="flex flex-wrap gap-2">
                    <span
                      v-for="track in file.tracks"
                      :key="track.id"
                      class="px-2 py-0.5 rounded bg-bg-tertiary text-text-secondary"
                    >
                      #{{ track.id }} {{ track.track_type }} · {{ track.codec }}
                      <span v-if="track.properties?.language">· {{ track.properties.language }}</span>
                    </span>
                  </div>
                  <div class="flex items-center gap-2 shrink-0">
                    <button
                      class="inline-flex items-center gap-1.5 px-2 py-1 rounded bg-bg-tertiary text-text-secondary hover:bg-bg-hover transition-colors"
                      @click="emit('rename', file.path)"
                    >
                      <Pencil class="w-3 h-3" />
                      {{ t("batch.rename") }}
                    </button>
                    <button
                      :disabled="file.subtitle_count === 0"
                      class="inline-flex items-center gap-1.5 px-2 py-1 rounded bg-bg-tertiary text-text-secondary hover:bg-bg-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                      @click="emit('autoTranslate', file.path)"
                    >
                      <Languages class="w-3 h-3" />
                      {{ t("batch.autoTranslate") }}
                    </button>
                    <button
                      :disabled="!file.external_subs.some((s) => s.status === 'ok')"
                      class="inline-flex items-center gap-1.5 px-2 py-1 rounded bg-bg-tertiary text-text-secondary hover:bg-bg-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                      @click="emit('mergeSubs', file.path)"
                    >
                      <Combine class="w-3 h-3" />
                      {{ t("batch.mergeSubs") }}
                    </button>
                  </div>
                </div>
              </div>
            </td>
          </tr>
        </template>
        <tr v-if="props.files.length === 0">
          <td colspan="7" class="px-4 py-8 text-center text-text-muted">
            {{ t("batchFileList.empty") }}
          </td>
        </tr>
      </tbody>
    </table>
  </div>

  <div v-if="previewPath" class="fixed inset-0 z-[130] flex items-center justify-center bg-black/80 p-4" @click.self="closePreview">
    <div class="flex max-h-[94vh] w-[min(1000px,96vw)] flex-col overflow-hidden rounded-xl border border-border bg-bg-primary shadow-2xl">
      <div class="flex items-center justify-between border-b border-border px-4 py-3">
        <p class="truncate text-xs font-medium text-text-primary" dir="auto">{{ previewPath.split(/[\\/]/).pop() }}</p>
        <button class="rounded-md p-1 text-text-muted hover:bg-bg-hover hover:text-text-primary" :title="t('common.close')" @click="closePreview">✕</button>
      </div>
      <div ref="previewShell" class="space-y-2 bg-bg-primary p-3">
        <div class="relative overflow-hidden rounded-lg border border-border bg-black">
          <video
            ref="previewVideo"
            :src="previewSrc"
            class="max-h-[74vh] w-full"
            @click="togglePreview"
            @timeupdate="onPreviewTime"
            @loadedmetadata="onPreviewMeta"
            @play="previewPlaying = true"
            @pause="previewPlaying = false"
            @dblclick="fullscreenPreview"
          />
          <div v-if="previewSubtitleOn && previewText" class="pointer-events-none absolute inset-x-4 bottom-4 text-center">
            <span class="inline-block rounded bg-black/75 px-2 py-1 text-lg font-medium text-white" dir="auto">{{ previewText }}</span>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-1.5 rounded-lg border border-border bg-bg-secondary px-2 py-1.5">
          <button class="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary hover:bg-bg-hover hover:text-text-primary" :title="previewPlaying ? t('editor.pause') : t('editor.play')" @click="togglePreview">
            <Pause v-if="previewPlaying" class="h-4 w-4" />
            <Play v-else class="h-4 w-4" />
          </button>
          <span class="font-mono text-[11px] text-text-muted">{{ previewTime(previewCurrent) }} / {{ previewTime(previewDuration) }}</span>
          <input
            type="range"
            min="0"
            :max="Math.max(1, previewDuration)"
            :value="previewCurrent"
            class="h-1 min-w-24 flex-1 accent-accent"
            @input="seekPreview"
          />
          <button class="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary hover:bg-bg-hover" :title="t('editor.mute')" @click="togglePreviewMute">
            <VolumeX v-if="previewMuted" class="h-4 w-4" />
            <Volume2 v-else class="h-4 w-4" />
          </button>
          <button class="inline-flex h-8 w-8 items-center justify-center rounded-md text-text-secondary hover:bg-bg-hover" :title="t('editor.fullscreen')" @click="fullscreenPreview">
            <Maximize class="h-4 w-4" />
          </button>
          <label class="ms-auto inline-flex items-center gap-1.5 rounded-md border border-border bg-bg-primary px-2 py-1 text-[11px] text-text-secondary">
            <input v-model="previewSubtitleOn" type="checkbox" :disabled="!previewCues.length" data-testid="batch-preview-subtitle-toggle" />
            <span class="max-w-52 truncate" :title="previewSubtitleLabel()">{{ previewSubtitlePath ? previewSubtitleLabel() : t("editor.noSubtitleTrack") }}</span>
          </label>
        </div>
        <div class="flex items-center justify-between gap-2 text-[11px] text-text-muted">
          <span v-if="previewSubtitleOn && previewCues.length">{{ t("batch.previewSubtitles", { count: previewCues.length }) }}</span>
          <span v-else-if="previewSubtitlePath && !previewSubtitleOn">{{ t("batch.previewSubtitlesOff") }}</span>
          <span v-else>{{ t("batch.previewNoSubtitles") }}</span>
          <span v-if="previewError" class="text-error">{{ previewError }}</span>
        </div>
      </div>
    </div>
  </div>
</template>
