<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { Loader2 } from "lucide-vue-next";

interface CleanHit {
  index: number;
  startMs: number;
  endMs: number;
  text: string;
  rule: string;
  selected: boolean;
  replacement: string;
}

const props = defineProps<{
  hits: CleanHit[];
  busy: boolean;
}>();

const emit = defineEmits<{
  (e: "select-all", value: boolean): void;
  (e: "toggle-hit", index: number, selected: boolean): void;
  (e: "update-replacement", index: number, replacement: string): void;
  (e: "close"): void;
  (e: "apply"): void;
}>();

const { t } = useI18n();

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
  <div class="flex h-full flex-col overflow-hidden p-3">
    <p class="mb-2 text-xs text-text-muted">{{ t("editor.cleanHint") }}</p>
    <div class="mb-2 flex flex-wrap items-center gap-2">
      <button class="editor-secondary" @click="emit('select-all', true)">{{ t("editor.selectAll") }}</button>
      <button class="editor-secondary" @click="emit('select-all', false)">{{ t("editor.clearSelection") }}</button>
      <span class="text-[11px] text-text-muted">{{ props.hits.filter((h) => h.selected).length }} / {{ props.hits.length }}</span>
    </div>
    <div class="min-h-0 flex-1 overflow-auto rounded border border-border">
      <table class="w-full table-fixed text-xs">
        <thead class="sticky top-0 bg-bg-tertiary text-[11px] text-text-muted">
          <tr>
            <th class="w-8 px-2 py-1"> </th>
            <th class="w-28 px-1 py-1 text-start">{{ t("editor.start") }}</th>
            <th class="w-1/3 px-2 py-1 text-start">{{ t("editor.originalText") }}</th>
            <th class="px-2 py-1 text-start">{{ t("editor.replacement") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="hit in props.hits" :key="`${hit.index}-${hit.rule}`" class="border-t border-border/60 align-top">
            <td class="px-2 py-1">
              <input
                type="checkbox"
                :checked="hit.selected"
                @change="emit('toggle-hit', hit.index, ($event.target as HTMLInputElement).checked)"
              />
            </td>
            <td class="px-1 py-1 text-text-muted" dir="ltr">{{ timeLabel(hit.startMs) }}</td>
            <td class="px-2 py-1" dir="auto">{{ hit.text }}</td>
            <td class="px-2 py-1">
              <input
                class="w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs"
                dir="auto"
                :value="hit.replacement"
                @input="emit('update-replacement', hit.index, ($event.target as HTMLInputElement).value)"
              />
            </td>
          </tr>
          <tr v-if="props.busy">
            <td colspan="4" class="px-3 py-8 text-center text-text-muted"><Loader2 class="mx-auto h-4 w-4 animate-spin" /></td>
          </tr>
          <tr v-else-if="!props.hits.length">
            <td colspan="4" class="px-3 py-8 text-center text-text-muted">{{ t("editor.cleanEmpty") }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <p class="mt-2 text-[11px] text-text-muted">{{ t("editor.cleanReplaceHint") }}</p>
    <div class="mt-2 flex justify-end gap-2">
      <button class="editor-secondary" @click="emit('close')">{{ t("editor.cancel") }}</button>
      <button class="editor-primary" :disabled="props.busy" @click="emit('apply')">{{ t("editor.confirm") }}</button>
    </div>
  </div>
</template>

<style scoped>
@reference "../../style.css";

.editor-primary {
  @apply inline-flex items-center gap-1.5 rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40;
}
.editor-secondary {
  @apply inline-flex items-center rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary;
}
</style>
