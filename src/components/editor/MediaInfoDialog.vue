<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { Info, X } from "lucide-vue-next";
import { useEditorStore } from "../../stores/editorStore";

const { t } = useI18n();
const editor = useEditorStore();
const emit = defineEmits<{ (e: "close"): void }>();

const info = computed(() => editor.media);

function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[unit]}`;
}

function timeLabel(ms: number): string {
  const total = Math.max(0, Math.round(ms));
  const h = Math.floor(total / 3_600_000);
  const m = Math.floor((total % 3_600_000) / 60_000);
  const s = Math.floor((total % 60_000) / 1000);
  const millis = total % 1000;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}.${String(millis).padStart(3, "0")}`;
}
</script>

<template>
  <div class="fixed inset-0 z-[100] flex items-center justify-center bg-black/60 p-3" @click.self="emit('close')">
    <div class="flex max-h-[88vh] w-[min(820px,96vw)] flex-col overflow-hidden rounded-xl border border-border bg-bg-primary shadow-2xl">
      <header class="flex items-center justify-between border-b border-border px-4 py-3">
        <h2 class="flex items-center gap-2 text-sm font-semibold text-text-primary">
          <Info class="h-4 w-4 text-accent" />
          {{ t("editor.mediaInfo") }}
        </h2>
        <button class="rounded p-1 text-text-muted hover:bg-bg-hover hover:text-text-primary" @click="emit('close')">
          <X class="h-4 w-4" />
        </button>
      </header>
      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto p-4 text-xs">
        <p v-if="!info.path" class="text-text-muted">{{ t("editor.noVideo") }}</p>
        <template v-else>
          <p class="break-all rounded-md border border-border bg-bg-secondary px-3 py-2 font-mono text-[11px] text-text-secondary" dir="auto">
            {{ info.path }}
          </p>
          <dl class="grid grid-cols-[minmax(130px,auto)_1fr] gap-x-4 gap-y-2 rounded-lg border border-border bg-bg-secondary p-3">
            <dt class="text-text-muted">{{ t("editor.format") }}</dt>
            <dd class="break-all text-text-primary">{{ info.format || "—" }}</dd>
            <dt class="text-text-muted">{{ t("editor.duration") }}</dt>
            <dd class="text-text-primary" dir="ltr">{{ timeLabel(editor.durationMs) }}</dd>
            <dt class="text-text-muted">{{ t("editor.fileSize") }}</dt>
            <dd class="text-text-primary">{{ formatBytes(info.sizeBytes) }}</dd>
            <dt class="text-text-muted">{{ t("editor.bitRate") }}</dt>
            <dd class="text-text-primary" dir="ltr">{{ info.bitRate ? `${Math.round(info.bitRate / 1000)} kb/s` : "—" }}</dd>
            <dt class="text-text-muted">{{ t("editor.videoCodec") }}</dt>
            <dd class="text-text-primary">{{ info.videoCodec || "—" }}</dd>
            <dt class="text-text-muted">{{ t("editor.resolution") }}</dt>
            <dd class="text-text-primary" dir="ltr">{{ info.width && info.height ? `${info.width}×${info.height}` : "—" }}</dd>
            <dt class="text-text-muted">{{ t("editor.audioCodec") }}</dt>
            <dd class="text-text-primary">{{ info.audioCodec || "—" }}</dd>
            <dt class="text-text-muted">{{ t("editor.subtitleEncoding") }}</dt>
            <dd class="text-text-primary">{{ editor.encoding || "—" }}</dd>
          </dl>

          <section>
            <h3 class="mb-2 text-xs font-semibold text-text-primary">{{ t("editor.allStreams") }} ({{ info.streams.length }})</h3>
            <div class="overflow-x-auto rounded-lg border border-border">
              <table class="w-full min-w-[520px] text-start text-[11px]">
                <thead class="border-b border-border bg-bg-secondary text-text-muted">
                  <tr>
                    <th class="px-2 py-1.5 text-start font-medium">#</th>
                    <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.streamType") }}</th>
                    <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.streamCodec") }}</th>
                    <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.language") }}</th>
                    <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.trackName") }}</th>
                    <th class="px-2 py-1.5 text-start font-medium">{{ t("editor.defaultTrack") }}</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="stream in info.streams" :key="stream.index" class="border-b border-border/60 last:border-0">
                    <td class="px-2 py-1.5 font-mono text-text-muted">{{ stream.index }}</td>
                    <td class="px-2 py-1.5 text-text-primary">{{ stream.kind }}</td>
                    <td class="px-2 py-1.5 font-mono text-text-secondary">{{ stream.codec || "—" }}</td>
                    <td class="px-2 py-1.5 text-text-secondary" dir="auto">{{ stream.language || "—" }}</td>
                    <td class="px-2 py-1.5 text-text-secondary" dir="auto">{{ stream.title || "—" }}</td>
                    <td class="px-2 py-1.5 text-text-secondary">{{ stream.default ? "✓" : "—" }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>
        </template>
      </div>
    </div>
  </div>
</template>
