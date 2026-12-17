<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown, ChevronLeft, ChevronRight, Plus, Trash2 } from "lucide-vue-next";
import { useEditorStore } from "../../stores/editorStore";

const { t } = useI18n();
const editor = useEditorStore();
const textArea = ref<HTMLTextAreaElement | null>(null);
const collapsed = ref(false);
const cue = computed(() => editor.selectedCue);
const cueIndex = computed(() =>
  cue.value ? editor.cues.findIndex((item) => item.id === cue.value?.id) + 1 : 0
);

function seekCue(): void {
  if (cue.value) editor.setCurrent(cue.value.startMs);
}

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
  const parts = text.split(":");
  if (parts.length !== 3 || parts.some((part) => !/^\d+(\.\d+)?$/.test(part))) return null;
  const total = Number(parts[0]) * 3600 + Number(parts[1]) * 60 + Number(parts[2]);
  return Number.isFinite(total) ? Math.max(0, Math.round(total * 1000)) : null;
}

function displayText(): string {
  return (cue.value?.text ?? "")
    .replace(/\{[^}]*\}/g, "")
    .replace(/<[^>]+>/g, "")
    .replace(/\\N/gi, "\n")
    .trim();
}

function isArabic(): boolean {
  return /[\u0600-\u06ff]/.test(cue.value?.text ?? "");
}

async function addCue(): Promise<void> {
  editor.addCue(editor.currentMs);
  await nextTick();
  textArea.value?.focus();
}

function commitTime(edge: "start" | "end", event: Event): void {
  if (!cue.value) return;
  const parsed = parseTime((event.target as HTMLInputElement).value);
  if (parsed === null) {
    (event.target as HTMLInputElement).value = timeLabel(
      edge === "start" ? cue.value.startMs : cue.value.endMs
    );
    return;
  }
  editor.editCue(cue.value.id, edge === "start" ? { startMs: parsed } : { endMs: parsed });
}

function commitText(event: Event): void {
  if (!cue.value) return;
  const value = (event.target as HTMLTextAreaElement).value.replace(/\r?\n/g, "\\N");
  editor.editCue(cue.value.id, { text: value });
}

function nudge(ms: number): void {
  if (!cue.value) return;
  editor.editCue(cue.value.id, {
    startMs: Math.max(0, cue.value.startMs + ms),
    endMs: Math.max(0, cue.value.endMs + ms),
  });
}

function remove(): void {
  if (cue.value) editor.deleteCue(cue.value.id);
}
</script>

<template>
  <div class="min-w-0 rounded-lg border border-border bg-bg-secondary p-3">
    <div class="mb-2 flex min-w-0 flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 items-center gap-2">
        <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.cueInspector") }}</h2>
        <span v-if="cue" class="rounded bg-accent/15 px-1.5 py-0.5 text-[10px] text-accent">
          {{ t("editor.cueNumber", { n: cueIndex }) }}
        </span>
      </div>
      <div class="flex min-w-0 flex-wrap items-center gap-1">
        <button class="editor-secondary shrink-0" :disabled="!cue" @click="nudge(-100)">−100ms</button>
        <button class="editor-secondary" :disabled="!cue" @click="nudge(100)">+100ms</button>
        <button class="editor-secondary" @click="addCue"><Plus class="h-3.5 w-3.5" /> {{ t("editor.addCue") }}</button>
      </div>
    </div>

    <div v-if="cue" v-show="!collapsed" class="space-y-2">
      <div class="flex flex-wrap items-center gap-1.5 text-[10px] text-text-muted">
        <span class="inline-flex min-w-0 items-center gap-1">
          <span class="shrink-0">{{ t("editor.start") }}</span>
          <input class="editor-time !w-[92px] max-w-full" dir="ltr" :value="timeLabel(cue.startMs)" @change="commitTime('start', $event)" />
        </span>
        <span class="inline-flex min-w-0 items-center gap-1">
          <span class="shrink-0">{{ t("editor.end") }}</span>
          <input class="editor-time !w-[92px] max-w-full" dir="ltr" :value="timeLabel(cue.endMs)" @change="commitTime('end', $event)" />
        </span>
        <button class="editor-secondary min-w-0 max-w-full truncate" @click="editor.setCueFromPlayhead(cue.id, 'start')">{{ t("editor.startAtPlayhead") }}</button>
        <button class="editor-secondary min-w-0 max-w-full truncate" @click="editor.setCueFromPlayhead(cue.id, 'end')">{{ t("editor.endAtPlayhead") }}</button>
        <button class="editor-tool ms-auto !h-7 !px-1 text-error" @click="remove"><Trash2 class="h-3.5 w-3.5" /></button>
        <button class="editor-tool !h-7 !px-1" :title="t('editor.collapseSection')" :aria-expanded="!collapsed" @click="collapsed = !collapsed">
          <ChevronDown class="h-3.5 w-3.5 transition-transform" :class="{ '-rotate-90': collapsed }" />
        </button>
      </div>
      <textarea
        ref="textArea"
        class="editor-text min-h-16"
        rows="3"
        :value="displayText()"
        :dir="isArabic() ? 'rtl' : 'auto'"
        :placeholder="t('editor.cueTextPlaceholder')"
        @change="commitText"
      />
      <div class="flex items-center gap-1 text-[10px] text-text-muted">
        <button class="editor-tool !h-6 !px-1" :title="t('editor.seekToCue')" @click="seekCue">
          <ChevronLeft class="h-3.5 w-3.5" />
        </button>
        <span>{{ t("editor.selectedCueHint") }}</span>
        <button class="editor-tool ms-auto !h-6 !px-1" :title="t('editor.seekToCue')" @click="seekCue">
          <ChevronRight class="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
    <p v-else v-show="!collapsed" class="text-[11px] text-text-muted">{{ t("editor.selectCueHint") }}</p>
  </div>
</template>

<style scoped>
@reference "../../style.css";
.editor-secondary {
  @apply inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[10px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:opacity-40;
}
@media (max-width: 520px) {
  .editor-secondary {
    padding-inline: 0.4rem;
    max-width: 100%;
  }
}
.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.editor-time {
  @apply rounded border border-border bg-bg-primary px-1 py-0.5 font-mono text-[10px] text-text-primary outline-none focus:border-accent;
  font-variant-numeric: tabular-nums;
}
.editor-text {
  @apply w-full resize-y rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary outline-none focus:border-accent;
  unicode-bidi: plaintext;
  font-family: "Noto Sans Arabic", "Noto Sans Arabic", var(--font-sans, sans-serif);
}
</style>
