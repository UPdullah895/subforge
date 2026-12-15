<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { apiInvoke } from "../api/client";
import { open } from "../utils/dialog";
import { baseName } from "../utils/subtitleNaming";
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  FileVideo,
  FolderOpen,
  Loader2,
  Mic,
  Wand2,
} from "lucide-vue-next";

const { t } = useI18n();

const props = defineProps<{
  initialSubtitle?: string | null;
  initialVideo?: string | null;
}>();

interface FpsFix {
  from: number;
  to: number;
}
interface SyncIssue {
  kind: string;
  message: string;
}
interface SyncCheck {
  verdict: "good" | "offset" | "framerate" | "truncated" | "uncertain";
  cue_count: number;
  subtitle_start_ms: number;
  subtitle_end_ms: number;
  video_duration_ms: number | null;
  video_fps: number | null;
  suggested_fix: FpsFix | null;
  suggested_shift_ms: number | null;
  issues: SyncIssue[];
}
interface DeepCheck {
  verdict: SyncCheck["verdict"];
  matches: {
    subtitle_start_ms: number;
    asr_start_ms: number;
    offset_ms: number;
    score: number;
    subtitle_text: string;
  }[];
  offset_ms: number | null;
  suggested_shift_ms: number | null;
  suggested_fix: FpsFix | null;
  reason: string;
}
interface SyncResponse {
  check: SyncCheck;
  deep: DeepCheck | null;
  model: string | null;
}
interface RetimeSample {
  before: number;
  after: number;
}
interface RetimePreview {
  cue_count: number;
  first_start_ms: number;
  last_end_ms: number;
  first_start_after_ms: number;
  last_end_after_ms: number;
  samples: RetimeSample[];
}

// Frame rates the subtitle/video pair most often disagree on.
const FPS_PRESETS = [23.976, 24, 25, 29.97, 30];

const subtitlePath = ref(props.initialSubtitle ?? "");
const videoPath = ref(props.initialVideo ?? "");
const checking = ref(false);
const deepening = ref(false);
const error = ref<string | null>(null);
const result = ref<SyncResponse | null>(null);
const overwrite = ref(false);
const fixing = ref(false);
const fixedPath = ref<string | null>(null);
const manualOffset = ref(0);
const manualFromFps = ref(23.976);
const manualToFps = ref(23.976);
const manualPreviewing = ref(false);
const manualFixing = ref(false);
const manualPreview = ref<RetimePreview | null>(null);

watch(
  () => props.initialSubtitle,
  (value) => {
    if (!value) return;
    subtitlePath.value = value;
    result.value = null;
    fixedPath.value = null;
    manualPreview.value = null;
  }
);

watch(
  () => props.initialVideo,
  (value) => {
    if (!value) return;
    videoPath.value = value;
    result.value = null;
    fixedPath.value = null;
  }
);

const manualFpsChanged = computed(() => manualFromFps.value !== manualToFps.value);
const manualHasChange = computed(
  () => (Number(manualOffset.value) || 0) !== 0 || manualFpsChanged.value
);

const verdictLabel = computed(() => {
  const verdict = result.value?.deep?.verdict ?? result.value?.check.verdict;
  return verdict ? t(`subtitle.sync.verdict_${verdict}`) : "";
});

const suggested = computed(() => {
  const deep = result.value?.deep;
  const check = result.value?.check;
  const fix = deep?.suggested_fix ?? check?.suggested_fix;
  const shift = deep?.suggested_shift_ms ?? check?.suggested_shift_ms;
  return {
    from: fix?.from ?? null,
    to: fix?.to ?? null,
    shift: shift ?? null,
  };
});

const hasFix = computed(
  () => suggested.value.shift !== null || (suggested.value.from !== null && suggested.value.to !== null)
);

const verdictTone = computed(() => {
  const verdict = result.value?.deep?.verdict ?? result.value?.check.verdict;
  if (verdict === "good") return "text-success";
  if (verdict === "uncertain") return "text-text-secondary";
  return "text-warning";
});

function seconds(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return "—";
  return `${(ms / 1000).toFixed(1)} s`;
}

async function pickSubtitle() {
  const selected = await open({
    multiple: false,
    title: t("subtitle.clean.pickFile"),
    filters: [{ name: "Subtitles", extensions: ["srt", "ass", "ssa", "vtt"] }],
  });
  if (typeof selected === "string") {
    subtitlePath.value = selected;
    result.value = null;
    fixedPath.value = null;
    manualPreview.value = null;
  }
}

async function pickVideo() {
  const selected = await open({
    multiple: false,
    title: t("subtitle.openVideos"),
    filters: [{ name: "Video", extensions: ["mkv", "mp4", "avi", "mov", "wmv", "flv", "webm"] }],
  });
  if (typeof selected === "string") {
    videoPath.value = selected;
    result.value = null;
    fixedPath.value = null;
  }
}

async function run(deep: boolean) {
  if (!subtitlePath.value || !videoPath.value) return;
  const flag = deep ? deepening : checking;
  flag.value = true;
  error.value = null;
  fixedPath.value = null;
  try {
    result.value = await apiInvoke<SyncResponse>("check_subtitle_sync", {
      request: { subtitle: subtitlePath.value, video: videoPath.value, deep },
    });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    flag.value = false;
  }
}

async function applyFix() {
  if (!result.value || !hasFix.value) return;
  fixing.value = true;
  error.value = null;
  try {
    const response = await apiInvoke<{ output_path: string }>("fix_subtitle_sync", {
      request: {
        input: subtitlePath.value,
        output: null,
        from_fps: suggested.value.from,
        to_fps: suggested.value.to,
        shift_ms: suggested.value.shift,
        overwrite: overwrite.value,
      },
    });
    fixedPath.value = response.output_path;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    fixing.value = false;
  }
}

function adjustManualOffset(delta: number) {
  manualOffset.value = (Number(manualOffset.value) || 0) + delta;
}

async function runManualPreview() {
  if (!subtitlePath.value) return;
  manualPreviewing.value = true;
  error.value = null;
  try {
    manualPreview.value = await apiInvoke<RetimePreview>("preview_subtitle_retime", {
      input: subtitlePath.value,
      milliseconds: Number(manualOffset.value) || 0,
      fromFps: manualFpsChanged.value ? manualFromFps.value : null,
      toFps: manualFpsChanged.value ? manualToFps.value : null,
    });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    manualPreviewing.value = false;
  }
}

async function applyManualFix() {
  if (!subtitlePath.value || !manualHasChange.value) return;
  manualFixing.value = true;
  error.value = null;
  try {
    const response = await apiInvoke<{ output_path: string }>("fix_subtitle_sync", {
      request: {
        input: subtitlePath.value,
        output: null,
        from_fps: manualFpsChanged.value ? manualFromFps.value : null,
        to_fps: manualFpsChanged.value ? manualToFps.value : null,
        shift_ms: Number(manualOffset.value) || 0,
        overwrite: overwrite.value,
      },
    });
    fixedPath.value = response.output_path;
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    manualFixing.value = false;
  }
}
</script>

<template>
  <div class="max-w-3xl space-y-6">
    <div class="space-y-1">
      <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">
        {{ t("subtitle.sync.title") }}
      </h2>
      <p class="text-xs text-text-muted">{{ t("subtitle.sync.desc") }}</p>
    </div>

    <div class="space-y-3">
      <div>
        <label class="block text-xs font-medium text-text-secondary mb-1.5">
          {{ t("subtitle.subtitleFileLabel") }}
        </label>
        <button
          class="flex items-center gap-2 w-full px-4 py-2.5 rounded-lg bg-bg-secondary border border-border text-sm text-text-primary hover:bg-bg-hover transition-colors text-left"
          data-testid="sync-pick-subtitle"
          @click="pickSubtitle"
        >
          <FolderOpen class="w-4 h-4 text-text-muted" />
          <span class="truncate" dir="auto" :title="subtitlePath">
            {{ subtitlePath ? baseName(subtitlePath) : t("subtitle.clean.pickFile") }}
          </span>
        </button>
      </div>
      <div>
        <label class="block text-xs font-medium text-text-secondary mb-1.5">
          {{ t("subtitle.sync.videoFile") }}
        </label>
        <button
          class="flex items-center gap-2 w-full px-4 py-2.5 rounded-lg bg-bg-secondary border border-border text-sm text-text-primary hover:bg-bg-hover transition-colors text-left"
          data-testid="sync-pick-video"
          @click="pickVideo"
        >
          <FileVideo class="w-4 h-4 text-text-muted" />
          <span class="truncate" dir="auto" :title="videoPath">
            {{ videoPath ? baseName(videoPath) : t("subtitle.sync.pickVideo") }}
          </span>
        </button>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <button
        :disabled="!subtitlePath || !videoPath || checking"
        class="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-accent text-white text-sm font-medium hover:bg-accent-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        data-testid="sync-check"
        @click="run(false)"
      >
        <Loader2 v-if="checking" class="w-4 h-4 animate-spin" />
        <Clock v-else class="w-4 h-4" />
        {{ checking ? t("subtitle.sync.checking") : t("subtitle.sync.check") }}
      </button>
      <button
        :disabled="!subtitlePath || !videoPath || deepening"
        class="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-bg-tertiary text-text-primary text-sm font-medium hover:bg-bg-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        data-testid="sync-deep"
        :title="t('subtitle.sync.deepHint')"
        @click="run(true)"
      >
        <Loader2 v-if="deepening" class="w-4 h-4 animate-spin" />
        <Mic v-else class="w-4 h-4" />
        {{ deepening ? t("subtitle.sync.listening") : t("subtitle.sync.deep") }}
      </button>
    </div>
    <p class="text-xs text-text-muted -mt-3">{{ t("subtitle.sync.deepHint") }}</p>

    <div v-if="result" class="rounded-lg border border-border bg-bg-secondary p-4 space-y-3" data-testid="sync-result">
      <div class="flex items-center justify-between">
        <span class="text-sm font-medium" :class="verdictTone">{{ verdictLabel }}</span>
        <span class="text-xs text-text-muted">
          {{ t("subtitle.sync.range", {
            start: seconds(result.check.subtitle_start_ms),
            end: seconds(result.check.subtitle_end_ms),
            duration: seconds(result.check.video_duration_ms),
          }) }}
        </span>
      </div>

      <ul v-if="result.check.issues.length" class="space-y-1">
        <li
          v-for="issue in result.check.issues"
          :key="issue.kind"
          class="flex items-start gap-2 text-xs text-text-secondary"
        >
          <AlertTriangle class="w-3.5 h-3.5 text-warning shrink-0 mt-0.5" />
          <span dir="auto">{{ issue.message }}</span>
        </li>
      </ul>

      <div v-if="result.deep" class="border-t border-border pt-3 space-y-2">
        <p class="text-xs text-text-secondary">
          {{ t("subtitle.sync.deepResult", {
            model: result.model,
            count: result.deep.matches.length,
            offset: seconds(result.deep.offset_ms),
          }) }}
        </p>
        <table v-if="result.deep.matches.length" class="w-full text-xs">
          <tbody>
            <tr v-for="match in result.deep.matches.slice(0, 5)" :key="match.subtitle_start_ms">
              <td class="py-1 pr-3 text-text-muted whitespace-nowrap">
                {{ seconds(match.subtitle_start_ms) }}
              </td>
              <td class="py-1 pr-3 text-text-primary" dir="auto">{{ match.subtitle_text }}</td>
              <td class="py-1 text-right" :class="Math.abs(match.offset_ms) < 400 ? 'text-success' : 'text-warning'">
                {{ match.offset_ms > 0 ? "+" : "" }}{{ seconds(match.offset_ms) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div v-if="hasFix" class="border-t border-border pt-3 space-y-3">
        <p class="text-xs text-text-secondary">
          {{ t("subtitle.sync.fixSummary", {
            fps: suggested.from && suggested.to ? `${suggested.from} → ${suggested.to} fps` : "—",
            shift: seconds(suggested.shift),
          }) }}
        </p>
        <label class="flex items-center gap-2 text-xs text-text-secondary">
          <input v-model="overwrite" type="checkbox" class="accent-accent" />
          {{ t("subtitle.sync.overwrite") }}
        </label>
        <button
          :disabled="fixing"
          class="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-bg-tertiary text-text-primary text-sm font-medium hover:bg-bg-hover transition-colors disabled:opacity-50"
          data-testid="sync-apply"
          @click="applyFix"
        >
          <Loader2 v-if="fixing" class="w-4 h-4 animate-spin" />
          <Wand2 v-else class="w-4 h-4" />
          {{ fixing ? t("subtitle.sync.applying") : t("subtitle.sync.apply") }}
        </button>
      </div>
    </div>

    <div class="rounded-lg border border-border bg-bg-secondary p-4 space-y-4" data-testid="sync-manual">
      <h3 class="text-sm font-medium text-text-primary">{{ t("subtitle.sync.manualTitle") }}</h3>
      <div class="space-y-2">
        <label
          for="sync-manual-offset"
          class="block text-xs font-medium text-text-secondary"
        >
          {{ t("subtitle.sync.offsetMs") }}
        </label>
        <div class="flex flex-wrap items-center gap-2">
          <input
            id="sync-manual-offset"
            v-model.number="manualOffset"
            type="number"
            step="100"
            dir="ltr"
            data-testid="sync-manual-offset"
            class="w-32 px-3 py-2 rounded-lg bg-bg-tertiary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
          />
          <button
            v-for="step in [-1000, -100, 100, 1000]"
            :key="step"
            type="button"
            class="px-2.5 py-2 rounded-lg bg-bg-tertiary text-xs text-text-primary hover:bg-bg-hover transition-colors"
            :data-testid="`sync-manual-step-${step}`"
            @click="adjustManualOffset(step)"
          >
            <span dir="ltr">{{ step > 0 ? "+" : "−" }}{{ Math.abs(step) === 1000 ? `${Math.abs(step) / 1000} s` : `${Math.abs(step)} ms` }}</span>
          </button>
        </div>
      </div>
      <div class="grid grid-cols-2 gap-3">
        <div>
          <label
            for="sync-manual-from"
            class="block text-xs font-medium text-text-secondary mb-1.5"
          >
            {{ t("subtitle.fpsFrom") }}
          </label>
          <select
            id="sync-manual-from"
            v-model.number="manualFromFps"
            data-testid="sync-manual-from"
            class="w-full px-3 py-2 rounded-lg bg-bg-tertiary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
          >
            <option v-for="fps in FPS_PRESETS" :key="fps" :value="fps">{{ fps }} fps</option>
          </select>
        </div>
        <div>
          <label
            for="sync-manual-to"
            class="block text-xs font-medium text-text-secondary mb-1.5"
          >
            {{ t("subtitle.fpsTo") }}
          </label>
          <select
            id="sync-manual-to"
            v-model.number="manualToFps"
            data-testid="sync-manual-to"
            class="w-full px-3 py-2 rounded-lg bg-bg-tertiary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
          >
            <option v-for="fps in FPS_PRESETS" :key="fps" :value="fps">{{ fps }} fps</option>
          </select>
        </div>
      </div>
      <label class="flex items-center gap-2 text-xs text-text-secondary">
        <input v-model="overwrite" type="checkbox" class="accent-accent" />
        {{ t("subtitle.sync.overwrite") }}
      </label>
      <div class="flex flex-wrap items-center gap-3">
        <button
          :disabled="!subtitlePath || manualPreviewing"
          class="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-bg-tertiary text-text-primary text-sm font-medium hover:bg-bg-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
          data-testid="sync-manual-preview-button"
          @click="runManualPreview"
        >
          <Loader2 v-if="manualPreviewing" class="w-4 h-4 animate-spin" />
          <Clock v-else class="w-4 h-4" />
          {{ t("subtitle.sync.preview") }}
        </button>
        <button
          :disabled="!subtitlePath || !manualHasChange || manualFixing"
          class="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-accent text-white text-sm font-medium hover:bg-accent-hover transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
          data-testid="sync-manual-apply"
          @click="applyManualFix"
        >
          <Loader2 v-if="manualFixing" class="w-4 h-4 animate-spin" />
          <Wand2 v-else class="w-4 h-4" />
          {{ manualFixing ? t("subtitle.sync.applying") : t("subtitle.sync.apply") }}
        </button>
        <span
          v-if="subtitlePath && !manualHasChange"
          class="text-xs text-text-muted"
          data-testid="sync-manual-nothing"
        >
          {{ t("subtitle.sync.nothingToApply") }}
        </span>
      </div>
      <div
        v-if="manualPreview"
        class="border-t border-border pt-3 space-y-2"
        data-testid="sync-manual-preview-result"
      >
        <p class="text-xs text-text-secondary">
          {{ t("subtitle.sync.previewResult", {
            count: manualPreview.cue_count,
            before: seconds(manualPreview.first_start_ms),
            after: seconds(manualPreview.first_start_after_ms),
            before2: seconds(manualPreview.last_end_ms),
            after2: seconds(manualPreview.last_end_after_ms),
          }) }}
        </p>
        <table v-if="manualPreview.samples.length" class="w-full text-xs" dir="ltr">
          <tbody>
            <tr
              v-for="(sample, i) in manualPreview.samples"
              :key="i"
              data-testid="sync-manual-sample"
            >
              <td class="py-1 text-text-muted whitespace-nowrap">
                {{ seconds(sample.before) }} → {{ seconds(sample.after) }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div
      v-if="fixedPath"
      class="flex items-start gap-3 px-4 py-3 rounded-lg bg-success/10 border border-success/20"
      data-testid="sync-done"
    >
      <CheckCircle2 class="w-4 h-4 text-success shrink-0 mt-0.5" />
      <p class="text-xs text-success">{{ t("subtitle.sync.done", { path: fixedPath }) }}</p>
    </div>

    <div
      v-if="error"
      class="flex items-start gap-3 px-4 py-3 rounded-lg bg-error/10 border border-error/20"
    >
      <AlertTriangle class="w-4 h-4 text-error shrink-0 mt-0.5" />
      <p class="text-xs text-error whitespace-pre-wrap">{{ error }}</p>
    </div>
  </div>
</template>
