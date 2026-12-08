<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { FilePlus2, FolderOpen, Plus, Save, Trash2, X } from "lucide-vue-next";
import { open, save as saveDialog } from "../../utils/dialog";
import { useEditorStore } from "../../stores/editorStore";
import { useGlossaryStore } from "../../stores/glossaryStore";
import { useToastStore } from "../../stores/toastStore";

const emit = defineEmits<{ (e: "close"): void }>();
const { t } = useI18n();
const glossary = useGlossaryStore();
const editor = useEditorStore();
const toast = useToastStore();
const busy = ref(false);

async function newFile(): Promise<void> {
  const path = await saveDialog({
    title: t("glossary.createTitle"),
    defaultPath: "glossary.tsv",
    filters: [{ name: "TSV / CSV", extensions: ["tsv", "csv", "txt"] }],
  });
  if (!path) return;
  glossary.entries = [];
  glossary.addEntry();
  const saved = await glossary.save(path);
  if (saved) toast.success(t("glossary.created"), saved);
}

async function openFile(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    title: t("glossary.openTitle"),
    filters: [{ name: "TSV / CSV", extensions: ["tsv", "csv", "txt"] }],
  });
  if (typeof path !== "string") return;
  busy.value = true;
  try {
    await glossary.load(path);
    toast.success(t("glossary.loaded"), path);
  } catch (e) {
    toast.error(t("glossary.loadFailed"), e instanceof Error ? e.message : String(e));
  } finally {
    busy.value = false;
  }
}

async function saveFile(saveAs = false): Promise<void> {
  let path: string | null | undefined = glossary.path;
  if (!path || saveAs) {
    path = await saveDialog({
      title: t("glossary.saveTitle"),
      defaultPath: glossary.path ?? "glossary.tsv",
      filters: [{ name: "TSV / CSV", extensions: ["tsv", "csv", "txt"] }],
    });
    if (!path) return;
  }
  busy.value = true;
  try {
    const saved = await glossary.save(path);
    if (saved) toast.success(t("glossary.saved"), saved);
  } finally {
    busy.value = false;
  }
}

function applyToEditor(): void {
  if (!glossary.enabled || !glossary.entries.length) {
    toast.info(t("glossary.nothingToApply"));
    return;
  }
  let changed = 0;
  for (const cue of editor.cues) {
    const next = glossary.apply(cue.text);
    if (next !== cue.text) {
      editor.editCue(cue.id, { text: next });
      changed += 1;
    }
  }
  toast.success(changed ? t("glossary.applied") : t("glossary.noMatches"), String(changed));
}
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden">
    <div class="flex flex-wrap items-center gap-2 border-b border-border px-3 py-2">
      <button class="editor-secondary" :disabled="busy" @click="newFile">
        <FilePlus2 class="h-3.5 w-3.5" /> {{ t("glossary.new") }}
      </button>
      <button class="editor-secondary" :disabled="busy" @click="openFile">
        <FolderOpen class="h-3.5 w-3.5" /> {{ t("glossary.open") }}
      </button>
      <button class="editor-secondary" :disabled="busy || !glossary.entries.length" @click="saveFile(false)">
        <Save class="h-3.5 w-3.5" /> {{ t("glossary.save") }}
      </button>
      <button class="editor-secondary" :disabled="busy" @click="saveFile(true)">{{ t("editor.saveAs") }}</button>
      <button class="editor-primary ms-auto" :disabled="busy || !editor.cues.length" @click="applyToEditor">
        {{ t("glossary.applyToSubtitle") }}
      </button>
      <button class="editor-tool" @click="emit('close')"><X class="h-4 w-4" /></button>
    </div>

    <div class="flex flex-wrap items-center gap-3 border-b border-border/60 px-3 py-2 text-xs">
      <label class="flex items-center gap-1.5">
        <input :checked="glossary.enabled" type="checkbox" @change="glossary.setEnabled(($event.target as HTMLInputElement).checked)" />
        {{ t("glossary.useGlossary") }}
      </label>
      <span class="min-w-0 flex-1 truncate text-text-muted" :title="glossary.path ?? ''">
        {{ glossary.path ?? t("glossary.noFile") }}
      </span>
    </div>

    <p class="px-3 py-2 text-[11px] text-text-muted">{{ t("glossary.hint") }}</p>

    <div class="min-h-0 flex-1 overflow-auto px-3">
      <table class="w-full table-fixed text-xs">
        <thead class="sticky top-0 bg-bg-tertiary text-[11px] text-text-muted">
          <tr>
            <th class="w-10 px-2 py-1">#</th>
            <th class="px-2 py-1 text-start">{{ t("glossary.source") }}</th>
            <th class="px-2 py-1 text-start">{{ t("glossary.target") }}</th>
            <th class="w-10 px-2 py-1"> </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(entry, index) in glossary.entries" :key="index" class="border-t border-border/60">
            <td class="px-2 py-1 text-text-muted">{{ index + 1 }}</td>
            <td class="px-1 py-1">
              <input v-model="entry.source" class="glossary-input" dir="auto" />
            </td>
            <td class="px-1 py-1">
              <input v-model="entry.target" class="glossary-input" dir="auto" />
            </td>
            <td class="px-1 py-1">
              <button class="editor-tool !h-6 !px-1" @click="glossary.removeEntry(index)">
                <Trash2 class="h-3 w-3" />
              </button>
            </td>
          </tr>
          <tr v-if="!glossary.entries.length">
            <td colspan="4" class="px-3 py-10 text-center text-text-muted">{{ t("glossary.empty") }}</td>
          </tr>
        </tbody>
      </table>
    </div>

    <div class="flex items-center justify-between border-t border-border px-3 py-2">
      <button class="editor-secondary" @click="glossary.addEntry()">
        <Plus class="h-3.5 w-3.5" /> {{ t("glossary.addRow") }}
      </button>
      <span class="text-[11px] text-text-muted">{{ glossary.entries.length }} {{ t("glossary.rows") }}</span>
    </div>
  </div>
</template>

<style scoped>
@reference "../../style.css";
.editor-secondary {
  @apply inline-flex items-center gap-1 rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:opacity-40;
}
.editor-primary {
  @apply inline-flex items-center rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white disabled:opacity-40;
}
.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.glossary-input {
  @apply w-full rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  unicode-bidi: plaintext;
}
</style>
