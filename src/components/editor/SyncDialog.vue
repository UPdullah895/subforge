<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { Loader2 } from "lucide-vue-next";

interface SyncCheckResult {
  check: {
    verdict: string;
    cue_count: number;
    suggested_shift_ms: number | null;
    suggested_fix: { from: number; to: number } | null;
    issues: Array<{ kind: string; message: string }>;
  };
  deep: {
    verdict: string;
    reason: string;
    offset_ms: number | null;
    suggested_shift_ms: number | null;
    suggested_fix: { from: number; to: number } | null;
    matches: unknown[];
  } | null;
  model: string | null;
}

const props = defineProps<{
  busy: boolean;
  error: string | null;
  result: SyncCheckResult | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "run"): void;
  (e: "apply"): void;
}>();

const { t } = useI18n();

function syncShift(): number | null {
  return (
    props.result?.deep?.suggested_shift_ms ??
    props.result?.check.suggested_shift_ms ??
    null
  );
}

function syncFps(): { from: number; to: number } | null {
  return (
    props.result?.deep?.suggested_fix ??
    props.result?.check.suggested_fix ??
    null
  );
}
</script>

<template>
  <div class="flex h-full flex-col gap-3 overflow-auto p-4 text-xs">
    <p class="text-text-muted">{{ t("editor.autoSyncHint") }}</p>
    <p class="text-[11px] text-text-muted">{{ t("editor.autoSyncSaveHint") }}</p>
    <div v-if="props.busy" class="flex items-center gap-2 rounded border border-border bg-bg-secondary p-3">
      <Loader2 class="h-4 w-4 animate-spin text-accent" />
      <span>{{ t("editor.syncRunning") }}</span>
    </div>
    <div v-if="props.error" class="rounded border border-warning/40 bg-warning/10 p-3 text-warning">
      {{ props.error }}
    </div>
    <div v-if="props.result" class="space-y-2 rounded border border-border bg-bg-secondary p-3">
      <div class="flex flex-wrap gap-3">
        <span>{{ t("editor.verdict") }}: <b>{{ props.result.deep?.verdict ?? props.result.check.verdict }}</b></span>
        <span v-if="syncShift() !== null">{{ t("editor.suggestedShift") }}: <b dir="ltr">{{ syncShift() }} ms</b></span>
        <span v-if="syncFps()">{{ t("editor.suggestedFps") }}: <b dir="ltr">{{ syncFps()?.from }} → {{ syncFps()?.to }}</b></span>
        <span v-if="props.result.deep">{{ t("editor.matches") }}: {{ props.result.deep.matches.length }}</span>
      </div>
      <p v-if="props.result.deep" class="text-[11px] text-text-muted">{{ props.result.deep.reason }}</p>
      <ul v-if="props.result.check.issues.length" class="list-disc ps-4 text-[11px] text-text-muted">
        <li v-for="issue in props.result.check.issues.slice(0, 6)" :key="issue.kind">{{ issue.message }}</li>
      </ul>
    </div>
    <div class="mt-auto flex flex-wrap justify-end gap-2">
      <button class="editor-secondary" :disabled="props.busy" @click="emit('close')">{{ t("editor.cancel") }}</button>
      <button class="editor-primary" :disabled="props.busy" @click="emit('run')">{{ t("editor.runSync") }}</button>
      <button class="editor-primary" :disabled="props.busy || (!syncShift() && !syncFps())" @click="emit('apply')">{{ t("editor.applySync") }}</button>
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
