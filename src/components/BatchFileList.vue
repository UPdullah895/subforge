<script setup lang="ts">
import EditorPlayer from "./EditorPlayer.vue";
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
const previewError = ref("");
const previewSubtitlePath = ref<string | null>(null);
const previewTracks = ref<Array<{ id: string; label: string }>>([]);
const previewExternalPath = ref<string | null>(null);
const previewExternalCues = ref<Array<{ startMs: number; endMs: number; text: string }>>([]);

async function openPreview(path: string): Promise<void> {
  previewPath.value = path;
  previewError.value = "";
  previewCues.value = [];
  previewSubtitlePath.value = null;
  previewTracks.value = [];
  previewExternalPath.value = null;
  previewExternalCues.value = [];
  previewSrc.value = isTauri() ? convertFileSrc(path) : path;
  try {
    const sidecar = await apiInvoke<string | null>("editor_find_sidecar", { video: path });
    previewExternalPath.value = sidecar;
    if (sidecar) {
      const loaded = await apiInvoke<{ cues: Array<{ start_ms?: number; end_ms?: number; startMs?: number; endMs?: number; text: string }> }>("editor_load_subtitle", { path: sidecar });
      previewExternalCues.value = (loaded.cues ?? []).map((cue) => ({
        startMs: cue.startMs ?? cue.start_ms ?? 0,
        endMs: cue.endMs ?? cue.end_ms ?? 0,
        text: cue.text ?? "",
      }));
      previewTracks.value.push({ id: "external", label: `${sidecar.split(/[\\/]/).pop()}` });
    }
    try {
      const media = await apiInvoke<{ streams: Array<{ kind: string; index: number; language?: string | null; title?: string | null; codec?: string }> }>("editor_probe", { path });
      for (const stream of media.streams.filter((item) => item.kind === "subtitle")) {
        previewTracks.value.push({
          id: `stream:${stream.index}`,
          label: `${stream.language || "und"} · ${stream.codec || "subtitle"} #${stream.index}${stream.title ? ` · ${stream.title}` : ""}`,
        });
      }
    } catch {
      // Embedded-probe failure leaves external subtitles available.
    }
  } catch (e) {
    previewError.value = e instanceof Error ? e.message : String(e);
  }
}

async function selectPreviewTrack(id: string): Promise<void> {
  previewError.value = "";
  if (id === "off") {
    previewCues.value = [];
    return;
  }
  if (id === "external") {
    previewCues.value = previewExternalCues.value;
    previewSubtitlePath.value = previewExternalPath.value;
    return;
  }
  if (!id.startsWith("stream:") || !previewPath.value) return;
  const streamIndex = Number(id.slice("stream:".length));
  try {
    const track = previewTracks.value.find((item) => item.id === id);
    const path = await apiInvoke<string>("editor_extract_subtitle", {
      video: previewPath.value,
      streamIndex,
      language: track?.label.split(" · ")[0] ?? null,
    });
    const loaded = await apiInvoke<{ cues: Array<{ start_ms?: number; end_ms?: number; startMs?: number; endMs?: number; text: string }> }>("editor_load_subtitle", { path });
    previewCues.value = (loaded.cues ?? []).map((cue) => ({
      startMs: cue.startMs ?? cue.start_ms ?? 0,
      endMs: cue.endMs ?? cue.end_ms ?? 0,
      text: cue.text ?? "",
    }));
    previewSubtitlePath.value = path;
  } catch (e) {
    previewError.value = e instanceof Error ? e.message : String(e);
  }
}

function closePreview(): void {
  previewPath.value = null;
  previewSrc.value = "";
  previewCues.value = [];
  previewError.value = "";
}

function previewSubtitleLabel(): string {
  const path = previewSubtitlePath.value ?? "";
  const name = path.split(/[\\/]/).pop() ?? "";
  return name || path;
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
      <div class="bg-bg-primary p-3">
        <EditorPlayer :src="previewSrc" :cues="previewCues" :subtitle-name="previewSubtitleLabel()" :tracks="previewTracks" @select-track="selectPreviewTrack" />
        <p v-if="previewError" class="mt-1 text-[11px] text-error">{{ previewError }}</p>
      </div>
    </div>
  </div>
</template>
