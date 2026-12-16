<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { RefreshCw } from "lucide-vue-next";
import Modal from "./Modal.vue";
import { useBatchStore } from "../stores/batchStore";
import { useAppStore } from "../stores/appStore";
import { useBatchJobsStore, type BatchJob, type BatchStage } from "../stores/batchJobsStore";
import { useSubtitleSourcesStore } from "../stores/subtitleSourcesStore";
import { useTranslateStore, type EngineType } from "../stores/translateStore";
import { isDeeplSupported } from "../utils/languageNames";
import {
  AlertTriangle,
  CheckCircle2,
  XCircle,
  Loader2,
  Pause,
  Play,
  Square,
} from "lucide-vue-next";

const { t } = useI18n();

const props = defineProps<{
  open: boolean;
  files: string[];
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const batchStore = useBatchStore();
const batchJobsStore = useBatchJobsStore();
const subtitleSourcesStore = useSubtitleSourcesStore();
const translateStore = useTranslateStore();
const appStore = useAppStore();

const languageOptions = [
  { code: "en", label: "English" },
  { code: "ar", label: "Arabic" },
  { code: "es", label: "Spanish" },
  { code: "fr", label: "French" },
  { code: "de", label: "German" },
  { code: "ja", label: "Japanese" },
  { code: "ko", label: "Korean" },
  { code: "zh", label: "Chinese" },
  { code: "ru", label: "Russian" },
  { code: "pt", label: "Portuguese" },
  { code: "it", label: "Italian" },
  { code: "tr", label: "Turkish" },
  { code: "hi", label: "Hindi" },
  { code: "fa", label: "Persian" },
  { code: "ur", label: "Urdu" },
];

// mkvmerge reports track languages as ISO 639-2 codes (e.g. "ita"), not the
// ISO 639-1 codes used in the language dropdown (e.g. "it") — map each
// dropdown code to every 639-2 variant mkvmerge might report so track
// matching actually honors the user's chosen source language.
const LANG_ALIASES: Record<string, string[]> = {
  en: ["en", "eng"],
  ar: ["ar", "ara"],
  es: ["es", "spa"],
  fr: ["fr", "fre", "fra"],
  de: ["de", "ger", "deu"],
  ja: ["ja", "jpn"],
  ko: ["ko", "kor"],
  zh: ["zh", "chi", "zho"],
  ru: ["ru", "rus"],
  pt: ["pt", "por"],
  it: ["it", "ita"],
  tr: ["tr", "tur"],
  hi: ["hi", "hin"],
  fa: ["fa", "per", "fas"],
  ur: ["ur", "urd"],
};

const sourceLang = ref("en");
const targetLangs = ref<string[]>(["ar"]);
const autoMerge = ref(true);
const deleteOriginal = ref(false);
const setDefaultSubtitle = ref(false);
const provider = ref<EngineType>("ollama");
const starting = ref(false);
const ollamaAvailable = ref(false);
const libreAvailable = ref(false);
const probed = ref(false);

// path -> chosen track id, only used when a file has more than one subtitle
// track matching the chosen source language (see `ambiguousFiles`).
const selectedTrackId = reactive<Record<string, number>>({});

const providerOptions = computed(() => {
  const list: { id: EngineType; label: string }[] = [];
  // Always list Ollama so the user can select it and see why it is unavailable.
  list.push({ id: "ollama", label: "Ollama" });
  if (libreAvailable.value) list.push({ id: "libretranslate", label: "LibreTranslate" });
  // Cloud providers stay selectable without a key: their key field is in this
  // dialog, so a wrong/missing key can be fixed here instead of sending the
  // user to Settings and back.
  list.push({ id: "deepl", label: "DeepL" });
  list.push({ id: "openai", label: "OpenAI" });
  list.push({ id: "opencode", label: "OpenCode Zen" });
  list.push({ id: "gemini", label: "Google Gemini" });
  list.push({ id: "google", label: "Google Translate" });
  return list;
});

const ollamaUnavailable = computed(
  () => probed.value && provider.value === "ollama" && !ollamaAvailable.value
);

const missingApiKey = computed(() => {
  switch (provider.value) {
    case "ollama":
      return ollamaUnavailable.value;
    case "deepl":
      return !translateStore.deeplKey.trim();
    case "openai":
      return !translateStore.openaiKey.trim();
    case "google":
      return !translateStore.googleApiKey.trim();
    case "opencode":
      // The CLI is the key-less route to the free models; the API needs a key.
      return !translateStore.opencodeCli && !translateStore.opencodeKey.trim();
    case "gemini":
      return !translateStore.geminiKey.trim();
    default:
      return false;
  }
});

const running = computed(() => batchJobsStore.running);
const overallProgress = computed(() => batchJobsStore.overallProgress);

interface TrackCandidate {
  id: number;
  label: string;
}

function trackLabel(tr: {
  id: number;
  properties?: { track_name?: string; forced_track?: boolean; hearing_impaired?: boolean };
}): string {
  const parts: string[] = [`#${tr.id}`];
  if (tr.properties?.track_name) parts.push(tr.properties.track_name);
  if (tr.properties?.forced_track) parts.push(t("autoTranslate.forced"));
  if (tr.properties?.hearing_impaired) parts.push(t("autoTranslate.sdh"));
  return parts.join(" — ");
}

interface RankableTrack {
  id: number;
  properties?: {
    track_name?: string;
    forced_track?: boolean;
    hearing_impaired?: boolean;
    default_track?: boolean;
  };
}

// Which kind of track is best to translate from: the full-dialogue one.
// SDH tracks add sound descriptions ("[door slams]") and forced tracks only
// carry signs/foreign-language lines, so both rank after a plain track.
function trackKindRank(tr: RankableTrack): number {
  const name = tr.properties?.track_name ?? "";
  if (tr.properties?.forced_track || /\bforced\b/i.test(name)) return 2;
  if (tr.properties?.hearing_impaired || /\b(sdh|cc|hearing[ -]impaired)\b/i.test(name)) return 1;
  return 0;
}

// Best candidates first: lowest kind rank, then the file's default track.
function bestFirst<T extends RankableTrack>(tracks: T[]): T[] {
  return [...tracks].sort(
    (a, b) =>
      trackKindRank(a) - trackKindRank(b) ||
      Number(b.properties?.default_track ?? false) - Number(a.properties?.default_track ?? false)
  );
}

// Files where several tracks match the chosen source language *and* are the
// same kind (e.g. two plain English tracks) — only then does the user need
// to choose. A regular track next to an SDH/forced one is resolved silently
// in favour of the regular one.
const ambiguousFiles = computed(() => {
  const result: { path: string; name: string; candidates: TrackCandidate[] }[] = [];
  const aliases = LANG_ALIASES[sourceLang.value] ?? [sourceLang.value];
  for (const path of props.files) {
    const file = batchStore.scannedFiles.find((f) => f.path === path);
    if (!file) continue;
    const matches = file.tracks.filter(
      (tr) =>
        tr.track_type === "subtitles" &&
        aliases.includes((tr.properties?.language || "").toLowerCase())
    );
    const ranked = bestFirst(matches);
    const bestRank = ranked.length > 0 ? trackKindRank(ranked[0]) : 0;
    const tied = ranked.filter((tr) => trackKindRank(tr) === bestRank);
    if (tied.length > 1) {
      result.push({
        path,
        name: file.name,
        candidates: tied.map((tr) => ({ id: tr.id, label: trackLabel(tr) })),
      });
    }
  }
  return result;
});

watch(ambiguousFiles, (files) => {
  for (const f of files) {
    if (selectedTrackId[f.path] == null) {
      selectedTrackId[f.path] = f.candidates[0].id;
    }
  }
});

watch(
  () => provider.value,
  (newProvider) => {
    // When switching to deepl, uncheck any target languages it doesn't support
    if (newProvider === "deepl") {
      targetLangs.value = targetLangs.value.filter((lang) => isDeeplSupported(lang));
    }
    if (newProvider === "opencode" && translateStore.opencodeModels.length === 0) {
      void translateStore.detectOpencodeModels();
    }
    if (newProvider === "gemini" && translateStore.geminiKey && translateStore.geminiModels.length === 0) {
      void translateStore.detectGeminiModels();
    }
  }
);

const showSetDefaultSubtitle = computed(() =>
  props.files.some(
    (path) => (batchStore.scannedFiles.find((f) => f.path === path)?.subtitle_count ?? 0) > 0
  )
);

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) return;
    probed.value = false;
    for (const key of Object.keys(selectedTrackId)) delete selectedTrackId[key];

    sourceLang.value = appStore.config?.default_source_lang || "en";
    targetLangs.value = appStore.config?.default_target_langs?.length
      ? [...appStore.config.default_target_langs]
      : ["ar"];

    const [ollama, libre] = await Promise.all([
      translateStore.detectOllama(),
      translateStore.detectLibreTranslate(),
      translateStore.refreshOpencodeCli(),
    ]);
    ollamaAvailable.value = ollama;
    libreAvailable.value = libre;
    probed.value = true;

    const preferred = appStore.config?.default_engine as EngineType | undefined;
    if (preferred && providerOptions.value.some((p) => p.id === preferred)) {
      provider.value = preferred;
    } else if (providerOptions.value.length > 0) {
      provider.value = providerOptions.value[0].id;
    }
    if (provider.value === "opencode" && translateStore.opencodeModels.length === 0) {
      void translateStore.detectOpencodeModels();
    }
    if (provider.value === "gemini" && translateStore.geminiKey && translateStore.geminiModels.length === 0) {
      void translateStore.detectGeminiModels();
    }
  },
  { immediate: true }
);

function toggleTargetLang(code: string) {
  const idx = targetLangs.value.indexOf(code);
  if (idx >= 0) targetLangs.value.splice(idx, 1);
  else targetLangs.value.push(code);
}

/** A subtitle-less file cannot be translated; send it where it can be fixed. */
function sendToTranscribe(job: BatchJob) {
  appStore.openInTranscribe(job.path);
  close();
}

async function persistDefaults() {
  if (!appStore.config) return;
  appStore.config.default_engine = provider.value;
  appStore.config.default_source_lang = sourceLang.value;
  appStore.config.default_target_langs = [...targetLangs.value];
  await appStore.saveConfig();
}

async function startPipeline() {
  starting.value = true;
  try {
    await persistDefaults();
    subtitleSourcesStore.clearDownloadReports();
    await batchJobsStore.start(
      {
        provider: provider.value,
        sourceLang: sourceLang.value,
        targetLangs: [...targetLangs.value],
        autoMerge: autoMerge.value,
        deleteOriginal: deleteOriginal.value,
        setDefaultSubtitle: setDefaultSubtitle.value,
        trackIds: { ...selectedTrackId },
      },
      props.files
    );
  } finally {
    starting.value = false;
  }
}

function close() {
  emit("close");
}

function stageLabel(stage: BatchStage): string {
  return t(`autoTranslate.stage.${stage}`);
}

function isJobActive(job: BatchJob): boolean {
  return !!job.jobId && !["done", "error", "cancelled", "skipped"].includes(job.stage);
}

const UNPARSED_WARNING = "could not parse the subtitle; saved unchanged";

function downloadNotices(job: BatchJob): string[] {
  if (job.stage !== "done") return [];
  const report = subtitleSourcesStore.downloadReportFor(job.path, job.lang);
  if (!report) return [];
  const notices: string[] = [];
  if (report.encoding && report.encoding.toLowerCase() !== "utf-8") {
    notices.push(
      t("autoTranslate.encodingConverted", { encoding: report.encoding })
    );
  }
  if (report.warnings.length > 0) {
    notices.push(
      t("autoTranslate.downloadWarnings", { count: report.warnings.length })
    );
    for (const warning of report.warnings) {
      notices.push(
        warning === UNPARSED_WARNING ? t("autoTranslate.unparsed") : warning
      );
    }
  }
  return notices;
}

interface SyncWarning {
  verdict: string | null;
  verdictLabel: string;
  issues: string[];
  releaseMismatch: string | null;
}

function syncWarning(job: BatchJob): SyncWarning | null {
  if (job.stage !== "done") return null;
  const report = subtitleSourcesStore.downloadReportFor(job.path, job.lang);
  if (!report) return null;
  const verdict = report.sync_verdict ?? null;
  const issues = report.sync_issues.map((issue) => issue.message);
  const releaseMismatch = report.release_mismatch ?? null;
  const hasProblem =
    (verdict !== null && verdict !== "good") ||
    issues.length > 0 ||
    releaseMismatch !== null;
  if (!hasProblem) return null;
  return {
    verdict,
    verdictLabel: verdict
      ? t(`subtitle.sync.verdict_${verdict}`)
      : t("subtitle.sync.verdict_uncertain"),
    issues,
    releaseMismatch,
  };
}

function withoutExtension(path: string): string {
  const slash = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  const dot = path.lastIndexOf(".");
  return dot > slash ? path.slice(0, dot) : path;
}

function downloadedSubtitlePath(job: BatchJob): string {
  const file = batchStore.scannedFiles.find((entry) => entry.path === job.path);
  const external = file?.external_subs.find((entry) => entry.lang === job.lang);
  if (external?.path) return external.path;
  return `${withoutExtension(job.path)}.${job.lang}.srt`;
}

function openSyncTools(job: BatchJob) {
  const subtitle = downloadedSubtitlePath(job);
  const store = appStore as unknown as {
    pendingSyncTools?: { subtitle: string; video: string } | null;
  };
  store.pendingSyncTools = { subtitle, video: job.path };
  appStore.navigate("subtitle");
  close();
}
</script>

<template>
  <Modal :open="open" :title="t('autoTranslate.title')" @close="close">
    <div class="space-y-5">
      <div v-if="!running">
        <div
          v-if="probed && providerOptions.length === 0"
          class="p-3 rounded-lg bg-warning/10 border border-warning/20 text-xs text-warning"
        >
          {{ t("autoTranslate.noProviders") }}
        </div>
        <template v-else>
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{
                t("autoTranslate.provider")
              }}</label>
              <select
                v-model="provider"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
              >
                <option v-for="p in providerOptions" :key="p.id" :value="p.id">{{ p.label }}</option>
              </select>
            </div>
            <div v-if="provider === 'ollama'" class="space-y-2">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{
                  t("translate.modelLabel")
                }}</label>
                <div class="flex items-center gap-2">
                  <select
                    v-model="translateStore.selectedOllamaModel"
                    data-testid="batch-ollama-model"
                    class="flex-1 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                  >
                    <option v-for="m in translateStore.ollamaModels" :key="m" :value="m">
                      {{ m }}
                    </option>
                  </select>
                  <button
                    type="button"
                    class="inline-flex items-center justify-center w-10 h-10 rounded-lg bg-bg-tertiary text-text-primary hover:bg-bg-hover transition-colors shrink-0"
                    data-testid="batch-ollama-refresh"
                    :title="t('translate.autoDetect')"
                    @click="translateStore.detectOllama"
                  >
                    <RefreshCw
                      class="w-4 h-4"
                      :class="{ 'animate-spin': translateStore.ollamaDetecting }"
                    />
                  </button>
                </div>
              </div>
              <p
                v-if="translateStore.ollamaDetecting"
                class="text-xs text-text-secondary"
              >
                {{ t("translate.detectingModels") }}
              </p>
              <p
                v-else-if="ollamaUnavailable"
                class="text-xs text-warning"
                data-testid="batch-ollama-down"
              >
                {{ t("autoTranslate.ollamaDown", { host: translateStore.ollamaHost }) }}
              </p>
              <p
                v-else-if="translateStore.ollamaModels.length === 0"
                class="text-xs text-warning"
              >
                {{ t("translate.noModels") }}
              </p>
            </div>
            <div v-if="provider === 'deepl'">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
              <input
                v-model="translateStore.deeplKey"
                type="password"
                data-testid="batch-deepl-key"
                :placeholder="t('translate.deeplPlaceholder')"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
              />
            </div>
            <div v-else-if="provider === 'openai'" class="space-y-2">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <input
                  v-model="translateStore.openaiKey"
                  type="password"
                  :placeholder="t('translate.openaiPlaceholder')"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
                />
              </div>
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelName") }}</label>
                <input
                  v-model="translateStore.openaiModel"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                />
              </div>
            </div>
            <div v-else-if="provider === 'opencode'" class="space-y-2">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelLabel") }}</label>
                <select
                  v-model="translateStore.opencodeModel"
                  data-testid="batch-opencode-model"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                >
                  <option v-if="translateStore.opencodeModels.length === 0" value="">
                    {{ t("translate.opencodePickModel") }}
                  </option>
                  <option
                    v-for="model in translateStore.opencodeModels"
                    :key="model.id"
                    :value="model.id"
                    :disabled="model.free && !translateStore.opencodeCli"
                  >
                    {{ model.name }}{{ model.free ? ` · ${t("translate.opencodeFree")}` : "" }}{{
                      model.free && !translateStore.opencodeCli
                        ? ` · ${t("translate.opencodeFreeNeedsCli")}`
                        : ""
                    }}
                  </option>
                </select>
              </div>
              <div v-if="!translateStore.opencodeCli">
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <input
                  v-model="translateStore.opencodeKey"
                  type="password"
                  :placeholder="t('translate.opencodePlaceholder')"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
                />
              </div>
              <p class="text-xs text-text-muted">
                {{
                  translateStore.opencodeCli
                    ? t("translate.opencodeCliReady", {
                        version: translateStore.opencodeCli.version || "",
                      })
                    : t("translate.opencodeCliMissing")
                }}
              </p>
            </div>
            <div v-else-if="provider === 'gemini'" class="space-y-2">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <input
                  v-model="translateStore.geminiKey"
                  type="password"
                  data-testid="batch-gemini-key"
                  :placeholder="t('translate.geminiPlaceholder')"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
                />
              </div>
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelLabel") }}</label>
                <div class="flex items-center gap-2">
                  <select
                    v-model="translateStore.geminiModel"
                    data-testid="batch-gemini-model"
                    class="flex-1 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                  >
                    <option v-if="translateStore.geminiModels.length === 0" value="">
                      {{ t("translate.geminiPickModel") }}
                    </option>
                    <option v-for="model in translateStore.geminiModels" :key="model.id" :value="model.id">
                      {{ model.name }}{{ model.free ? ` · ${t("translate.geminiFree")}` : "" }}
                    </option>
                  </select>
                  <button
                    type="button"
                    class="inline-flex items-center justify-center w-10 h-10 rounded-lg bg-bg-tertiary text-text-primary hover:bg-bg-hover transition-colors shrink-0"
                    :title="t('translate.geminiRefresh')"
                    @click="translateStore.detectGeminiModels"
                  >
                    <RefreshCw class="w-4 h-4" :class="{ 'animate-spin': translateStore.geminiDetecting }" />
                  </button>
                </div>
              </div>
            </div>
            <div v-else-if="provider === 'google'">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
              <input
                v-model="translateStore.googleApiKey"
                type="password"
                :placeholder="t('translate.googlePlaceholder')"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
              />
            </div>
          </div>

          <p v-if="missingApiKey" class="mt-2 text-xs text-warning">
            {{
              provider === "ollama" && ollamaUnavailable
                ? t("autoTranslate.ollamaDown", { host: translateStore.ollamaHost })
                : t("autoTranslate.enterApiKey")
            }}
          </p>

          <div class="mt-4">
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{
              t("translate.source")
            }}</label>
            <select
              v-model="sourceLang"
              class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
            >
              <option
                v-for="lang in languageOptions"
                :key="lang.code"
                :value="lang.code"
                :disabled="provider === 'deepl' && !isDeeplSupported(lang.code)"
              >
                {{ lang.label }}
                {{
                  provider === "deepl" && !isDeeplSupported(lang.code)
                    ? t("translate.deeplUnsupportedSuffix")
                    : ""
                }}
              </option>
            </select>
          </div>

          <div class="mt-4">
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{
              t("autoTranslate.targetLanguages")
            }}</label>
            <div class="grid grid-cols-3 gap-1.5">
              <label
                v-for="lang in languageOptions"
                :key="lang.code"
                :class="[
                  'flex items-center gap-1.5 px-2 py-1.5 rounded-md border border-border text-xs cursor-pointer',
                  provider === 'deepl' && !isDeeplSupported(lang.code)
                    ? 'bg-bg-tertiary text-text-muted opacity-50 cursor-not-allowed'
                    : 'bg-bg-primary text-text-secondary',
                ]"
              >
                <input
                  type="checkbox"
                  class="accent-accent"
                  :checked="targetLangs.includes(lang.code)"
                  :disabled="provider === 'deepl' && !isDeeplSupported(lang.code)"
                  @change="toggleTargetLang(lang.code)"
                />
                {{ lang.label }}
                {{
                  provider === "deepl" && !isDeeplSupported(lang.code)
                    ? t("translate.deeplUnsupportedSuffix")
                    : ""
                }}
              </label>
            </div>
          </div>

          <div v-if="ambiguousFiles.length > 0" class="mt-4 space-y-2">
            <div
              class="flex items-center gap-2 p-2.5 rounded-lg bg-warning/10 border border-warning/20 text-xs text-warning"
            >
              <AlertTriangle class="w-3.5 h-3.5 shrink-0" />
              {{ t("autoTranslate.ambiguousTrack", { count: ambiguousFiles.length }) }}
            </div>
            <div
              v-for="f in ambiguousFiles"
              :key="f.path"
              class="p-2.5 rounded-lg bg-bg-secondary border border-border"
            >
              <p class="flex items-center gap-1.5 text-xs text-text-primary truncate mb-1">
                <AlertTriangle class="w-3 h-3 text-warning shrink-0" />
                {{ f.name }}
              </p>
              <select
                v-model="selectedTrackId[f.path]"
                class="w-full px-3 py-1.5 rounded-md bg-bg-primary border border-border text-xs text-text-primary focus:outline-none focus:border-accent"
              >
                <option v-for="c in f.candidates" :key="c.id" :value="c.id">{{ c.label }}</option>
              </select>
            </div>
          </div>

          <label class="flex items-center gap-2 text-xs text-text-secondary mt-4">
            <input v-model="autoMerge" type="checkbox" class="accent-accent" />
            {{ t("autoTranslate.autoMerge") }}
          </label>
          <label
            v-if="autoMerge"
            class="flex items-start gap-2 text-xs text-text-secondary mt-2"
          >
            <input
              v-model="deleteOriginal"
              type="checkbox"
              class="accent-accent mt-0.5"
              data-testid="batch-delete-original"
            />
            <span>
              {{ t("autoTranslate.deleteOriginal") }}
              <small class="block text-[10px] text-text-muted mt-0.5">{{ t("autoTranslate.deleteOriginalHint") }}</small>
            </span>
          </label>
          <label
            v-if="autoMerge && showSetDefaultSubtitle"
            class="flex items-center gap-2 text-xs text-text-secondary mt-2"
          >
            <input v-model="setDefaultSubtitle" type="checkbox" class="accent-accent" />
            {{ t("autoTranslate.setDefaultSubtitle") }}
          </label>

          <p class="text-xs text-text-muted mt-3">
            {{ t("autoTranslate.filesCount", { count: files.length * targetLangs.length }) }}
          </p>
        </template>
      </div>

      <div v-else class="space-y-2">
        <div class="h-1.5 rounded-full bg-bg-tertiary overflow-hidden">
          <div
            class="h-full bg-accent transition-all"
            :style="{ width: `${overallProgress}%` }"
          />
        </div>
        <div
          v-for="job in batchJobsStore.jobs"
          :key="job.id"
          class="p-3 rounded-lg bg-bg-secondary border border-border"
        >
          <div class="flex items-center justify-between gap-2">
            <span class="text-sm text-text-primary truncate">{{ job.name }}</span>
            <span class="inline-flex items-center gap-1.5 text-xs shrink-0">
              <CheckCircle2 v-if="job.stage === 'done'" class="w-3.5 h-3.5 text-success" />
              <XCircle
                v-else-if="job.stage === 'error' || job.stage === 'cancelled'"
                class="w-3.5 h-3.5 text-error"
              />
              <Loader2 v-else class="w-3.5 h-3.5 text-accent animate-spin" />
              <span
                :class="
                  job.stage === 'error' || job.stage === 'cancelled'
                    ? 'text-error'
                    : 'text-text-secondary'
                "
              >
                {{ stageLabel(job.stage) }}
              </span>
              <template v-if="isJobActive(job)">
                <button
                  class="p-1 rounded hover:bg-bg-hover text-text-secondary transition-colors"
                  :title="job.paused ? t('jobMonitor.resume') : t('jobMonitor.pause')"
                  @click="batchJobsStore.togglePause(job.id)"
                >
                  <Play v-if="job.paused" class="w-3 h-3" />
                  <Pause v-else class="w-3 h-3" />
                </button>
                <button
                  class="p-1 rounded hover:bg-bg-hover text-text-secondary transition-colors"
                  :title="t('jobMonitor.stop')"
                  @click="batchJobsStore.cancel(job.id)"
                >
                  <Square class="w-3 h-3" />
                </button>
              </template>
            </span>
          </div>
          <div class="mt-2 h-1.5 rounded-full bg-bg-tertiary overflow-hidden">
            <div
              class="h-full bg-accent transition-all"
              :class="{ 'bg-error': job.stage === 'error' || job.stage === 'cancelled' }"
              :style="{ width: `${job.progress}%` }"
            />
          </div>
          <p v-if="job.message" class="text-xs text-text-muted mt-1.5">{{ job.message }}</p>
          <div
            v-if="syncWarning(job)"
            data-testid="download-sync-warning"
            class="mt-2 rounded-md border border-warning/30 bg-warning/10 px-3 py-2 text-xs text-warning space-y-1"
          >
            <div class="flex items-start gap-2">
              <AlertTriangle class="w-3.5 h-3.5 shrink-0 mt-0.5" />
              <div class="min-w-0 flex-1 space-y-1">
                <p class="font-medium">{{ syncWarning(job)?.verdictLabel }}</p>
                <p v-if="syncWarning(job)?.releaseMismatch">
                  {{
                    t("autoTranslate.releaseMismatch", {
                      detail: syncWarning(job)?.releaseMismatch,
                    })
                  }}
                </p>
                <ul v-if="syncWarning(job)?.issues.length" class="list-disc ps-4 space-y-0.5">
                  <li
                    v-for="(issue, index) in syncWarning(job)?.issues"
                    :key="index"
                    dir="auto"
                  >
                    {{ issue }}
                  </li>
                </ul>
              </div>
            </div>
            <button
              type="button"
              data-testid="open-sync-tools"
              class="inline-flex items-center gap-1.5 rounded-md bg-warning/20 px-2.5 py-1 text-xs font-medium text-warning hover:bg-warning/30 transition-colors"
              @click="openSyncTools(job)"
            >
              {{ t("autoTranslate.openSyncTools") }}
            </button>
          </div>
          <p
            v-for="(notice, index) in downloadNotices(job)"
            :key="index"
            class="text-xs text-warning mt-1"
          >
            {{ notice }}
          </p>
          <button
            v-if="job.needsTranscription"
            class="mt-2 inline-flex items-center gap-1.5 rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
            @click="sendToTranscribe(job)"
          >
            {{ t("autoTranslate.openInTranscribe") }}
          </button>
        </div>
      </div>
    </div>

    <template #footer>
      <button
        class="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
        @click="close"
      >
        {{ running ? t("common.close") : t("common.cancel") }}
      </button>
      <button
        v-if="!running"
        :disabled="
          starting ||
          providerOptions.length === 0 ||
          files.length === 0 ||
          targetLangs.length === 0 ||
          missingApiKey ||
          ollamaUnavailable
        "
        class="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-accent text-white text-xs font-medium hover:bg-accent-hover active:bg-accent-active transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
        @click="startPipeline"
      >
        {{ t("autoTranslate.start") }}
      </button>
    </template>
  </Modal>
</template>
