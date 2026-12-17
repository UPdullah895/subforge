import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { apiInvoke } from "../api/client";
import { apiListen } from "../api/events";
import { useJobQueue } from "../composables/useJobQueue";
import { useBatchStore } from "./batchStore";
import { useSubtitleSourcesStore } from "./subtitleSourcesStore";
import {
  useTranslateStore,
  type EngineType,
  isFatalEngineError,
  mapJobErrorMessage,
} from "./translateStore";
import { i18n } from "../i18n";

export type BatchStage =
  | "queued"
  | "searching"
  | "extracting"
  | "translating"
  | "merging"
  | "done"
  | "error"
  | "cancelled"
  | "skipped";

export interface BatchJobParams {
  provider: EngineType;
  sourceLang: string;
  targetLang: string;
  autoMerge: boolean;
  deleteOriginal: boolean;
  setDefaultSubtitle: boolean;
  trackId?: number;
}

export interface BatchJob {
  id: string;
  path: string;
  name: string;
  lang: string;
  jobId?: string;
  stage: BatchStage;
  progress: number;
  message?: string;
  paused: boolean;
  needsTranscription?: boolean;
  outputPath?: string;
  params: BatchJobParams;
}

export interface BatchStartParams {
  provider: EngineType;
  sourceLang: string;
  targetLang?: string;
  targetLangs?: string[];
  autoMerge: boolean;
  deleteOriginal?: boolean;
  setDefaultSubtitle: boolean;
  trackIds?: Record<string, number>;
}

const TERMINAL_STAGES: BatchStage[] = ["done", "error", "cancelled", "skipped"];

export function isTerminalStage(stage: BatchStage): boolean {
  return TERMINAL_STAGES.includes(stage);
}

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

interface RankableTrack {
  id: number;
  track_type: string;
  codec: string;
  properties?: {
    language?: string;
    track_name?: string;
    default_track?: boolean;
    forced_track?: boolean;
    hearing_impaired?: boolean;
  };
}

function trackKindRank(tr: RankableTrack): number {
  const name = tr.properties?.track_name ?? "";
  if (tr.properties?.forced_track || /\bforced\b/i.test(name)) return 2;
  if (tr.properties?.hearing_impaired || /\b(sdh|cc|hearing[ -]impaired)\b/i.test(name)) return 1;
  return 0;
}

function bestFirst<T extends RankableTrack>(tracks: T[]): T[] {
  return [...tracks].sort(
    (a, b) =>
      trackKindRank(a) - trackKindRank(b) ||
      Number(b.properties?.default_track ?? false) - Number(a.properties?.default_track ?? false)
  );
}

export const useBatchJobsStore = defineStore("batchJobs", () => {
  const batchStore = useBatchStore();
  const subtitleSourcesStore = useSubtitleSourcesStore();
  const translateStore = useTranslateStore();
  const { cancelJob, pauseJob, resumeJob } = useJobQueue();

  const jobs = ref<BatchJob[]>([]);
  const panelOpen = ref(false);

  let nextJobNumber = 1;
  let listenersPromise: Promise<void> | null = null;

  const running = computed(() => jobs.value.some((job) => !isTerminalStage(job.stage)));

  const overallProgress = computed(() => {
    if (jobs.value.length === 0) return 0;
    return jobs.value.reduce((sum, job) => sum + job.progress, 0) / jobs.value.length;
  });

  function nextId(): string {
    return `batch-job-${nextJobNumber++}`;
  }

  async function registerListeners() {
    await apiListen<{
      job_id: string;
      stage?: string;
      progress: number;
      message?: string;
    }>("job-progress", ({ job_id, stage, progress, message }) => {
      const job = jobs.value.find((f) => f.jobId === job_id);
      if (job) {
        if (stage) job.stage = stage as BatchStage;
        job.progress = progress;
        if (message) job.message = message;
      }
    });

    await apiListen<{
      job_id: string;
      status: string;
      stage?: string;
      message?: string;
      output_path?: string;
    }>("job-completed", ({ job_id, status, message, output_path }) => {
      const job = jobs.value.find((f) => f.jobId === job_id);
      if (job) {
        if (output_path) job.outputPath = output_path;
        job.stage = status === "completed" ? "done" : status === "cancelled" ? "cancelled" : "error";
        job.progress = 100;
        if (status === "cancelled") {
          job.message = message;
        } else {
          const mapped = mapJobErrorMessage(message);
          if (mapped) job.message = mapped;
        }
      }
    });
  }

  function ensureListeners(): Promise<void> {
    if (!listenersPromise) {
      listenersPromise = registerListeners().catch((error) => {
        listenersPromise = null;
        throw error;
      });
    }
    return listenersPromise;
  }

  function findSubtitleTrack(path: string, sourceLang: string, preferred?: number): number | null {
    if (preferred != null) return preferred;
    const file = batchStore.scannedFiles.find((f) => f.path === path);
    if (!file) return null;
    const subs = file.tracks.filter((tr) => tr.track_type === "subtitles");
    if (subs.length === 0) return null;
    const aliases = LANG_ALIASES[sourceLang] ?? [sourceLang];
    const matching = bestFirst(
      subs.filter((tr) => aliases.includes((tr.properties?.language || "").toLowerCase()))
    )[0];
    return (matching ?? subs[0]).id;
  }

  function buildRequest(job: BatchJob, trackId: number): Record<string, unknown> {
    const request: Record<string, unknown> = {
      video_path: job.path,
      track_id: trackId,
      engine: job.params.provider,
      source_lang: job.params.sourceLang,
      target_lang: job.lang,
      auto_merge: job.params.autoMerge,
      set_default_subtitle: job.params.autoMerge && job.params.setDefaultSubtitle,
      delete_original_after_merge: job.params.autoMerge && job.params.deleteOriginal,
    };
    if (job.params.provider === "ollama") {
      request.host = translateStore.ollamaHost;
      request.model = translateStore.selectedOllamaModel || null;
    } else if (job.params.provider === "libretranslate") request.host = translateStore.libreHost;
    else if (job.params.provider === "deepl") request.api_key = translateStore.deeplKey;
    else if (job.params.provider === "openai") {
      request.api_key = translateStore.openaiKey;
      request.model = translateStore.openaiModel;
    } else if (job.params.provider === "opencode") {
      request.api_key = translateStore.opencodeKey;
      request.model = translateStore.opencodeModel;
    } else if (job.params.provider === "gemini") {
      request.api_key = translateStore.geminiKey;
      request.model = translateStore.geminiModel;
    } else if (job.params.provider === "google") request.api_key = translateStore.googleApiKey;
    return request;
  }

  async function runJob(job: BatchJob): Promise<boolean> {
    let searchFailureReason: string | undefined;
    if (subtitleSourcesStore.searchEnabled()) {
      job.stage = "searching";
      const metadata = batchStore.resolvedMetadata[job.path];
      let title: string | undefined = metadata?.title;
      const year = metadata?.year;
      let season = metadata?.season;
      let episode = metadata?.episode;

      if (!title) {
        try {
          const fileName = job.path.split(/[/\\]/).pop() || job.path;
          const parsed = await apiInvoke<{
            series_guess: string;
            season?: number;
            episode?: number;
          }>("parse_filename", { name: fileName });
          title = parsed.series_guess;
          season = parsed.season;
          episode = parsed.episode;
        } catch {
          title = undefined;
        }
      }

      if (title) {
        try {
          const result = await subtitleSourcesStore.searchOnlineSubtitle({
            video_path: job.path,
            title,
            year,
            season,
            episode,
            language: job.lang,
          });
          if (result.status === "found") {
            job.stage = "done";
            job.progress = 100;
            // Flag a release that probably does not match this file instead of
            // silently using it.
            const timing = result.sync_verdict && result.sync_verdict !== "good";
            job.message = timing
              ? i18n.global.t("autoTranslate.foundOnlineTiming", {
                  source: result.source,
                  verdict: i18n.global.t(`subtitle.sync.verdict_${result.sync_verdict}`),
                })
              : i18n.global.t("autoTranslate.foundOnline", { source: result.source });
            batchStore.upsertExternalSub(job.path, job.lang, "ok");
            return false;
          }
          if (result.status === "not_found" && result.reason) {
            searchFailureReason = result.reason;
          }
        } catch {
          // Search failures fall through to translation — never block the
          // pipeline on a source being down.
        }
      }
    }

    const trackId = findSubtitleTrack(job.path, job.params.sourceLang, job.params.trackId);
    if (trackId === null) {
      job.stage = "error";
      job.message = searchFailureReason ?? i18n.global.t("autoTranslate.noSubtitleTrackUseTranscribe");
      job.needsTranscription = true;
      return false;
    }
    job.params.trackId = trackId;

    const request = buildRequest(job, trackId);

    try {
      const jobId = await apiInvoke<string>("run_translation_pipeline", { request });
      job.jobId = jobId;
      job.stage = "extracting";
      await batchStore.registerPipelineJob(jobId, job.path, job.lang);
      return false;
    } catch (e) {
      const raw = e instanceof Error ? e.message : String(e);
      job.stage = "error";
      job.message = mapJobErrorMessage(raw);
      // A GPU that is out of memory will stay out of memory: the next file fails the same way,
      // so say it once instead of filling the list with the same paragraph.
      return isFatalEngineError(raw);
    }
  }

  async function runJobs(list: BatchJob[]): Promise<void> {
    for (let index = 0; index < list.length; index += 1) {
      const job = list[index];
      const fatal = await runJob(job);
      if (fatal) {
        for (const remaining of list.slice(index + 1)) {
          remaining.stage = "skipped";
          remaining.progress = 0;
          remaining.message = i18n.global.t("autoTranslate.skippedAfterFatal");
        }
        break;
      }
    }
  }

  async function start(params: BatchStartParams, files: string[]): Promise<void> {
    await ensureListeners();
    const targetLangs = params.targetLangs?.length
      ? params.targetLangs
      : params.targetLang
        ? [params.targetLang]
        : [];
    const firstNewIndex = jobs.value.length;
    for (const path of files) {
      const file = batchStore.scannedFiles.find((f) => f.path === path);
      for (const lang of targetLangs) {
        jobs.value.push({
          id: nextId(),
          path,
          lang,
          name: `${file?.name ?? path} → ${lang.toUpperCase()}`,
          stage: "queued",
          progress: 0,
          paused: false,
          needsTranscription: false,
          params: {
            provider: params.provider,
            sourceLang: params.sourceLang,
            targetLang: lang,
            autoMerge: params.autoMerge,
            deleteOriginal: params.autoMerge && !!params.deleteOriginal,
            setDefaultSubtitle: params.setDefaultSubtitle,
            trackId: params.trackIds?.[path],
          },
        });
      }
    }
    const created = jobs.value.slice(firstNewIndex);
    await runJobs(created);
  }

  async function retry(id: string): Promise<void> {
    const job = jobs.value.find((f) => f.id === id);
    if (!job || !isTerminalStage(job.stage)) return;
    await ensureListeners();
    job.jobId = undefined;
    job.stage = "queued";
    job.progress = 0;
    job.message = undefined;
    job.paused = false;
    job.needsTranscription = false;
    await runJobs([job]);
  }

  async function cancel(id: string): Promise<void> {
    const job = jobs.value.find((f) => f.id === id);
    if (!job || !job.jobId) return;
    await cancelJob(job.jobId);
  }

  async function cancelAll(): Promise<void> {
    const targets = jobs.value.filter((job) => job.jobId && !isTerminalStage(job.stage));
    await Promise.all(targets.map((job) => cancelJob(job.jobId!)));
  }

  async function togglePause(id: string): Promise<void> {
    const job = jobs.value.find((f) => f.id === id);
    if (!job || !job.jobId) return;
    if (job.paused) {
      await resumeJob(job.jobId);
      job.paused = false;
    } else {
      await pauseJob(job.jobId);
      job.paused = true;
    }
  }

  function clearFinished(): void {
    jobs.value = jobs.value.filter((job) => !isTerminalStage(job.stage));
  }

  function setPanelOpen(value: boolean): void {
    panelOpen.value = value;
  }

  return {
    jobs,
    running,
    overallProgress,
    panelOpen,
    start,
    retry,
    cancel,
    cancelAll,
    togglePause,
    clearFinished,
    setPanelOpen,
  };
});
