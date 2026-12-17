<script setup lang="ts">
import { ref, computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { apiInvoke, isTauri } from "../api/client";
import { useI18n } from "vue-i18n";
import { FileVideo, ChevronDown, ChevronRight, Pencil, Languages, Combine, Clapperboard, Eye } from "lucide-vue-next";
import type { ExternalSub, VideoFileInfo } from "../stores/batchStore";

const { t } = useI18n();
const previewPath = ref<string | null>(null);
const previewSrc = ref("");
const previewCues = ref<Array<{ startMs: number; endMs: number; text: string }>>([]);
const previewText = ref("");
const previewVideo = ref<HTMLVideoElement | null>(null);
const previewError = ref("");

async function openPreview(path: string): Promise<void> {
  previewPath.value = path;
  previewError.value = "";
  previewText.value = "";
  previewCues.value = [];
  previewSrc.value = isTauri() ? convertFileSrc(path) : path;
  try {
    const sidecar = await apiInvoke<string | null>("editor_find_sidecar", { video: path });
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
  const cue = previewCues.value.find((item) => ms >= item.startMs && ms <= item.endMs);
  previewText.value = cue?.text ?? "";
}

function closePreview(): void {
  previewVideo.value?.pause();
  previewPath.value = null;
  previewSrc.value = "";
  previewCues.value = [];
  previewText.value = "";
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
        <button class="editor-tool" :title="t('common.close')" @click="closePreview">✕</button>
      </div>
      <div class="relative bg-black">
        <video ref="previewVideo" :src="previewSrc" controls autoplay class="max-h-[76vh] w-full" @timeupdate="onPreviewTime" />
        <div v-if="previewText" class="pointer-events-none absolute inset-x-4 bottom-16 text-center">
          <span class="inline-block rounded bg-black/70 px-2 py-1 text-lg font-medium text-white" dir="auto">{{ previewText }}</span>
        </div>
      </div>
      <div class="flex items-center justify-between gap-2 border-t border-border px-4 py-2 text-[11px] text-text-muted">
        <span>{{ previewCues.length ? t("batch.previewSubtitles", { count: previewCues.length }) : t("batch.previewNoSubtitles") }}</span>
        <span v-if="previewError" class="text-error">{{ previewError }}</span>
      </div>
    </div>
  </div>
</template>
