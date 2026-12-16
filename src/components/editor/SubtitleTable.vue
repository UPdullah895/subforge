<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown, Check, Save, Trash2 } from "lucide-vue-next";
import { useEditorStore, type EditorCue } from "../../stores/editorStore";

const props = defineProps<{
  selectedSubtitle: string;
  subtitleLanguage?: string | null;
  tableHeight?: number;
  compact?: boolean;
}>();

const emit = defineEmits<{
  (e: "change-subtitle", value: string): void;
  (e: "save-as"): void;
}>();

const { t } = useI18n();
const editor = useEditorStore();
const selectedRows = ref<Set<string>>(new Set());
const selectionAnchor = ref<string | null>(null);
const rowMenu = ref<{ x: number; y: number } | null>(null);
const page = ref(0);
const collapsed = ref(false);
const pageSize = 100;
const pageCount = computed(() => Math.max(1, Math.ceil(editor.cues.length / pageSize)));
const pageCues = computed(() =>
  editor.cues.slice(page.value * pageSize, (page.value + 1) * pageSize)
);

const subtitleStreams = computed(() =>
  editor.media.streams.filter((stream) => stream.kind === "subtitle")
);

function languageName(code: string | null | undefined, fallback?: string | null): string {
  const raw = (code ?? "").toLowerCase();
  const keys: Record<string, string> = {
    ar: "arabic", ara: "arabic", en: "english", eng: "english",
    fa: "persian", per: "persian", fr: "french", fre: "french",
    de: "german", ger: "german", es: "spanish", spa: "spanish",
    it: "italian", ita: "italian", pt: "portuguese", por: "portuguese",
    tr: "turkish", tur: "turkish", ru: "russian", rus: "russian",
    ja: "japanese", jpn: "japanese", ko: "korean", kor: "korean",
    zh: "chinese", chi: "chinese", hi: "hindi", hin: "hindi",
    ur: "urdu", urd: "urdu",
  };
  return keys[raw] ? t(`languages.${keys[raw]}`) : fallback || t("editor.subtitleFile");
}

function languageKey(code: string | null | undefined): string {
  const raw = (code ?? "").toLowerCase();
  const aliases: Record<string, string> = { ara: "ar", eng: "en", per: "fa", fre: "fr", ger: "de", spa: "es", ita: "it", por: "pt", tur: "tr", rus: "ru", jpn: "ja", kor: "ko", chi: "zh", hin: "hi", urd: "ur" };
  return aliases[raw] ?? raw;
}

const choices = computed(() => {
  const result: Array<{ value: string; label: string }> = [
    { value: "none", label: t("editor.noSubtitleTrack") },
  ];
  if (editor.subtitlePath) {
    result.push({ value: "file", label: languageName(props.subtitleLanguage) });
  }
  const seen = new Set<string>();
  if (props.subtitleLanguage) seen.add(languageKey(props.subtitleLanguage));
  for (const stream of subtitleStreams.value) {
    const key = languageKey(stream.language || stream.title || `#${stream.index}`);
    if (seen.has(key)) continue;
    seen.add(key);
    result.push({
      value: `stream:${stream.index}`,
      label: languageName(stream.language, stream.title),
    });
  }
  return result;
});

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
    if (!/^\d+(\.\d+)?$/.test(text)) return null;
    millis = Math.round(Number(text) * 1000);
  }
  return Number.isFinite(millis) ? Math.max(0, millis) : null;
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

function displayText(cue: EditorCue): string {
  return cue.text
    .replace(/\{[^}]*\}/g, "")
    .replace(/<[^>]+>/g, "")
    .replace(/\\N/gi, "\n")
    .trim();
}

function isArabic(text: string): boolean {
  return /[\u0600-\u06ff]/.test(text);
}

function selectedCueIds(): string[] {
  return [...selectedRows.value].filter((id) => editor.cues.some((cue) => cue.id === id));
}

function onRowMouseDown(event: MouseEvent): void {
  if (event.shiftKey) {
    event.preventDefault();
    window.getSelection()?.removeAllRanges();
  }
}

function onRowClick(cue: EditorCue, event: MouseEvent): void {
  if (event.shiftKey) window.getSelection()?.removeAllRanges();
  if (event.shiftKey && selectionAnchor.value) {
    const ids = editor.cues.map((entry) => entry.id);
    const from = ids.indexOf(selectionAnchor.value);
    const to = ids.indexOf(cue.id);
    if (from >= 0 && to >= 0) {
      const start = Math.min(from, to);
      const end = Math.max(from, to);
      selectedRows.value = new Set(ids.slice(start, end + 1));
    }
  } else {
    selectedRows.value = new Set([cue.id]);
    selectionAnchor.value = cue.id;
  }
  editor.select(cue.id);
  rowMenu.value = null;
}

function openRowMenu(event: MouseEvent, cue: EditorCue): void {
  event.preventDefault();
  if (!selectedRows.value.has(cue.id)) {
    selectedRows.value = new Set([cue.id]);
    selectionAnchor.value = cue.id;
  }
  editor.select(cue.id);
  rowMenu.value = {
    x: Math.min(event.clientX, window.innerWidth - 230),
    y: Math.min(event.clientY, window.innerHeight - 280),
  };
}

function deleteSelected(): void {
  const ids = selectedCueIds();
  if (!ids.length && editor.selectedId) ids.push(editor.selectedId);
  for (const id of ids) editor.deleteCue(id);
  selectedRows.value = new Set();
  selectionAnchor.value = null;
  rowMenu.value = null;
}

function shiftSelected(ms: number): void {
  for (const id of selectedCueIds()) {
    const cue = editor.cues.find((entry) => entry.id === id);
    if (cue) {
      editor.editCue(id, {
        startMs: Math.max(0, cue.startMs + ms),
        endMs: Math.max(0, cue.endMs + ms),
      });
    }
  }
  rowMenu.value = null;
}

function setSelectedEdge(edge: "start" | "end"): void {
  for (const id of selectedCueIds()) editor.setCueFromPlayhead(id, edge);
  rowMenu.value = null;
}

function selectAllRows(): void {
  selectedRows.value = new Set(editor.cues.map((cue) => cue.id));
  selectionAnchor.value = editor.cues[0]?.id ?? null;
  rowMenu.value = null;
}

watch(
  () => editor.selectedId,
  (id) => {
    if (!id) return;
    const index = editor.cues.findIndex((cue) => cue.id === id);
    if (index >= 0) page.value = Math.floor(index / pageSize);
  }
);
watch(
  () => editor.cues.length,
  () => {
    page.value = Math.min(page.value, pageCount.value - 1);
  }
);

function autoSizeTextarea(el: HTMLTextAreaElement): void {
  el.style.height = "auto";
  const max = 96;
  el.style.height = `${Math.min(el.scrollHeight, max)}px`;
  el.style.overflowY = el.scrollHeight > max ? "auto" : "hidden";
}

function onTextInput(event: Event): void {
  autoSizeTextarea(event.target as HTMLTextAreaElement);
}

async function resizeAllTextareas(): Promise<void> {
  await nextTick();
  document
    .querySelectorAll<HTMLTextAreaElement>(".subtitle-table-text")
    .forEach(autoSizeTextarea);
}

watch(
  () => [editor.cues, page.value],
  () => {
    void resizeAllTextareas();
  },
  { deep: true }
);

function onLanguageChange(event: Event): void {
  emit("change-subtitle", (event.target as HTMLSelectElement).value);
}
</script>

<template>
  <div class="overflow-hidden rounded-lg border border-border bg-bg-secondary">
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2">
      <div class="flex min-w-0 items-center gap-2">
        <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.subtitleTable") }}</h2>
        <span v-if="selectedRows.size > 1" class="rounded bg-accent/20 px-1.5 py-0.5 text-[10px] text-accent">
          {{ selectedRows.size }} {{ t("editor.selectedRows") }}
        </span>
      </div>
      <div class="flex min-w-0 items-center gap-1.5">
        <span class="text-[11px] text-text-muted">{{ t("editor.language") }}</span>
        <select
          class="editor-select max-w-[220px] border-accent/50"
          :value="selectedSubtitle"
          :title="t('editor.subtitleTrackHint')"
          @change="onLanguageChange"
        >
          <option v-for="choice in choices" :key="choice.value" :value="choice.value">
            {{ choice.label }}
          </option>
        </select>
        <button class="editor-tool" :disabled="!editor.subtitlePath && !editor.cues.length" @click="emit('save-as')">
          <Save class="h-3.5 w-3.5" />
          <span class="hidden sm:inline">{{ t("editor.saveAs") }}</span>
        </button>
        <button class="editor-tool !px-1.5" :title="t('editor.collapseSection')" :aria-expanded="!collapsed" @click="collapsed = !collapsed">
          <ChevronDown class="h-3.5 w-3.5 transition-transform" :class="{ '-rotate-90': collapsed }" />
        </button>
      </div>
    </div>
    <div v-show="!collapsed" class="overflow-auto" :style="{ height: `${tableHeight ?? (compact ? 270 : 300)}px` }">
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
            v-for="(cue, index) in pageCues"
            :key="cue.id"
            :class="[
              'border-t border-border/60 align-top',
              selectedRows.has(cue.id)
                ? 'bg-accent/15'
                : cue.id === editor.selectedId
                  ? 'bg-accent/10'
                  : 'hover:bg-bg-hover',
            ]"
            @mousedown="onRowMouseDown"
            @click="onRowClick(cue, $event)"
            @contextmenu.prevent="openRowMenu($event, cue)"
          >
            <td class="px-2 py-1 text-text-muted">{{ page * pageSize + index + 1 }}</td>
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
            <td class="px-2 py-0.5 align-top" dir="auto">
              <textarea
                class="editor-text subtitle-table-text"
                rows="1"
                :value="displayText(cue)"
                :dir="isArabic(cue.text) ? 'rtl' : 'auto'"
                @click.stop
                @input="onTextInput($event)"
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
    <div v-if="pageCount > 1" v-show="!collapsed" class="flex items-center justify-between border-t border-border px-2 py-1 text-[10px] text-text-muted">
      <button class="editor-secondary" :disabled="page === 0" @click="page = Math.max(0, page - 1)">‹</button>
      <span>{{ page + 1 }} / {{ pageCount }}</span>
      <button class="editor-secondary" :disabled="page >= pageCount - 1" @click="page = Math.min(pageCount - 1, page + 1)">›</button>
    </div>

    <div v-if="rowMenu" class="fixed inset-0 z-[90]" @click="rowMenu = null" @contextmenu.prevent="rowMenu = null">
      <div
        class="absolute w-56 rounded-lg border border-border bg-bg-secondary p-1 text-xs shadow-2xl"
        :style="{ left: `${rowMenu.x}px`, top: `${rowMenu.y}px` }"
        @click.stop
      >
        <p class="px-2 py-1 text-[10px] text-text-muted">{{ selectedRows.size }} {{ t("editor.selectedRows") }}</p>
        <button class="editor-menu-item" @click="deleteSelected">
          <Trash2 class="h-3.5 w-3.5" /> {{ t("editor.deleteSelected") }}
        </button>
        <div class="my-1 grid grid-cols-2 gap-1 px-1">
          <button class="editor-secondary justify-center" @click="shiftSelected(-1000)">−1s</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(1000)">+1s</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(-100)">−100ms</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(100)">+100ms</button>
        </div>
        <button class="editor-menu-item" @click="setSelectedEdge('start')">
          <Check class="h-3.5 w-3.5" /> {{ t("editor.startAtPlayhead") }}
        </button>
        <button class="editor-menu-item" @click="setSelectedEdge('end')">
          <Check class="h-3.5 w-3.5" /> {{ t("editor.endAtPlayhead") }}
        </button>
        <button class="editor-menu-item" @click="selectAllRows">
          <Check class="h-3.5 w-3.5" /> {{ t("editor.selectAll") }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
@reference "../../style.css";
.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.editor-secondary {
  @apply inline-flex items-center rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary;
}
.editor-menu-item {
  @apply flex w-full items-start gap-2 rounded-md px-2 py-2 text-start text-xs text-text-secondary hover:bg-bg-hover hover:text-text-primary;
}
.editor-select {
  @apply h-7 max-w-full rounded border border-border bg-bg-primary px-1.5 text-[11px] text-text-primary outline-none focus:border-accent;
}
.editor-time {
  @apply w-full rounded border border-transparent bg-transparent px-1 py-0.5 font-mono text-[11px] text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  font-variant-numeric: tabular-nums;
}
.editor-text {
  @apply w-full resize-none rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  unicode-bidi: plaintext;
  line-height: 1.4;
  min-height: 22px;
  max-height: 96px;
  overflow-y: hidden;
  font-family: "Noto Sans Arabic", "Noto Naskh Arabic", var(--font-sans, sans-serif);
}
</style>
