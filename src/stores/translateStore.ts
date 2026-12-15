import { defineStore } from "pinia";
import { apiInvoke } from "../api/client";
import { ref, watch } from "vue";
import { useJobQueue } from "../composables/useJobQueue";
import { useAppStore } from "./appStore";
import { i18n } from "../i18n";
import { englishName } from "../utils/languageNames";

export interface OllamaInfo {
  available: boolean;
  models: string[];
}

export interface LibreLanguage {
  code: string;
  name: string;
}

export interface LibreInfo {
  available: boolean;
  languages: LibreLanguage[];
}

export interface GeminiModel {
  id: string;
  name: string;
  free: boolean;
  context?: number | null;
}

export interface ZenModel {
  id: string;
  name: string;
  free: boolean;
  context?: number | null;
}

/** The locally installed OpenCode CLI, which is allowed to use free models. */
export interface OpencodeCli {
  path: string;
  version?: string | null;
}

export type EngineType = "ollama" | "libretranslate" | "deepl" | "openai" | "opencode" | "gemini" | "google";

/**
 * Maps stable, locale-agnostic error codes emitted by the Rust backend (e.g.
 * "connect_failed") to a friendly, localized message. Used everywhere a job's
 * raw error message is surfaced to the user, not just the Settings/Detect
 * probes — a real translation job failing to reach Ollama mid-batch must show
 * the same friendly message as the Test Connection button.
 */
/// Errors no amount of retrying fixes, so the rest of a batch is pointless.
export function isFatalEngineError(message: string): boolean {
  return (
    message.startsWith("out_of_memory:") ||
    message === "connect_failed" ||
    // A bad Zen key or a chosen-model failure repeats for every file.
    message.startsWith("opencode_auth:") ||
    message.startsWith("opencode_model_required:") ||
    message.startsWith("opencode_rate_limited:") ||
    message.startsWith("opencode_cli_failed:") ||
    message.startsWith("gemini_auth:") ||
    message.startsWith("gemini_model_required:") ||
    message.startsWith("gemini_rate_limited:") ||
    message.startsWith("gemini_busy:")
  );
}

export function mapJobErrorMessage(message?: string): string | undefined {
  if (message === "connect_failed") {
    return i18n.global.t("translate.errorOllamaUnreachable");
  }
  // The engine could not get GPU memory. Retrying cannot help, so the batch stops and this
  // message is what the user sees instead of a page of llama.cpp stderr.
  if (message?.startsWith("out_of_memory:")) {
    return i18n.global.t("translate.errorOutOfMemory");
  }
  if (message?.startsWith("deepl_unsupported_lang:")) {
    const code = message.substring("deepl_unsupported_lang:".length);
    const langName = englishName(code) ?? code;
    return i18n.global.t("translate.errorDeeplUnsupported", { lang: langName });
  }
  // OpenCode Zen failures carry stable prefixes so the wording is localized
  // here instead of leaking an HTTP body into the job list.
  if (message?.startsWith("opencode_auth:")) {
    return i18n.global.t("translate.errorOpencodeAuth");
  }
  if (message?.startsWith("opencode_rate_limited:")) {
    return i18n.global.t("translate.errorOpencodeRateLimited");
  }
  if (message?.startsWith("opencode_model_required:")) {
    return i18n.global.t("translate.errorOpencodeModelRequired");
  }
  if (message?.startsWith("opencode_empty:")) {
    return i18n.global.t("translate.errorOpencodeEmpty");
  }
  if (message?.startsWith("opencode_cli_failed:")) {
    const detail = message.substring("opencode_cli_failed:".length).trim();
    return i18n.global.t("translate.errorOpencodeCliFailed", { detail });
  }
  if (message?.startsWith("gemini_auth:")) {
    return i18n.global.t("translate.errorGeminiAuth");
  }
  if (message?.startsWith("gemini_rate_limited:")) {
    return i18n.global.t("translate.errorGeminiRateLimited");
  }
  if (message?.startsWith("gemini_busy:")) {
    return i18n.global.t("translate.errorGeminiBusy");
  }
  if (message?.startsWith("gemini_model_required:")) {
    return i18n.global.t("translate.errorGeminiModelRequired");
  }
  if (message?.startsWith("gemini_empty:")) {
    return i18n.global.t("translate.errorGeminiEmpty");
  }
  return message;
}

export const useTranslateStore = defineStore("translate", () => {
  const appStore = useAppStore();

  const selectedEngine = ref<EngineType>("ollama");
  const ollamaHost = ref(import.meta.env.VITE_OLLAMA_HOST ?? "http://localhost:11434");
  const ollamaModels = ref<string[]>([]);
  const ollamaDetecting = ref(false);
  const selectedOllamaModel = ref("");
  const libreHost = ref(import.meta.env.VITE_LIBRE_HOST ?? "http://localhost:5000");
  const libreLanguages = ref<LibreLanguage[]>([]);
  const sourceLang = ref("en");
  const targetLang = ref("ar");
  const glossaryPath = ref<string | null>(null);
  // Persisted via appStore.config (see hydrate/persist watchers below), not
  // held only for the session anymore — previously these reset every restart.
  const deeplKey = ref("");
  const deeplPro = ref(false);
  const openaiKey = ref("");
  const openaiModel = ref("gpt-4o-mini");
  const opencodeKey = ref("");
  const opencodeModel = ref("");
  const opencodeModels = ref<ZenModel[]>([]);
  const opencodeDetecting = ref(false);
  const opencodeCli = ref<OpencodeCli | null>(null);
  const geminiKey = ref("");
  const geminiModel = ref("");
  const geminiModels = ref<GeminiModel[]>([]);
  const geminiDetecting = ref(false);
  const googleApiKey = ref("");
  const {
    jobs,
    addJob,
    updateJobProgress,
    completeJob,
    clearCompleted,
    cancelJob,
    pauseJob,
    resumeJob,
  } = useJobQueue();
  const error = ref<string | null>(null);
  const previewOriginal = ref<string[]>([]);
  const previewTranslated = ref<string[]>([]);

  let hydrating = false;

  watch(
    () => appStore.config,
    (cfg) => {
      if (!cfg) return;
      hydrating = true;
      if (cfg.ollama_base_url) ollamaHost.value = cfg.ollama_base_url;
      selectedOllamaModel.value = cfg.ollama_model ?? "";
      if (cfg.libretranslate_base_url) libreHost.value = cfg.libretranslate_base_url;
      if (cfg.deepl_api_key) deeplKey.value = cfg.deepl_api_key;
      deeplPro.value = cfg.deepl_pro ?? false;
      if (cfg.openai_api_key) openaiKey.value = cfg.openai_api_key;
      if (cfg.openai_model) openaiModel.value = cfg.openai_model;
      if (cfg.opencode_api_key) opencodeKey.value = cfg.opencode_api_key;
      if (cfg.opencode_model) opencodeModel.value = cfg.opencode_model;
      if (cfg.gemini_api_key) geminiKey.value = cfg.gemini_api_key;
      if (cfg.gemini_model) geminiModel.value = cfg.gemini_model;
      if (cfg.google_translate_api_key) googleApiKey.value = cfg.google_translate_api_key;
      hydrating = false;
    },
    { immediate: true }
  );

  watch(
    [
      ollamaHost,
      selectedOllamaModel,
      libreHost,
      deeplKey,
      deeplPro,
      openaiKey,
      openaiModel,
      opencodeKey,
      opencodeModel,
      geminiKey,
      geminiModel,
      googleApiKey,
    ],
    async () => {
      if (hydrating || !appStore.config) return;
      appStore.config.ollama_base_url = ollamaHost.value;
      appStore.config.ollama_model = selectedOllamaModel.value || undefined;
      appStore.config.libretranslate_base_url = libreHost.value;
      appStore.config.deepl_api_key = deeplKey.value;
      appStore.config.deepl_pro = deeplPro.value;
      appStore.config.openai_api_key = openaiKey.value;
      appStore.config.openai_model = openaiModel.value;
      appStore.config.opencode_api_key = opencodeKey.value;
      appStore.config.opencode_model = opencodeModel.value;
      appStore.config.gemini_api_key = geminiKey.value;
      appStore.config.gemini_model = geminiModel.value;
      appStore.config.google_translate_api_key = googleApiKey.value;
      await appStore.saveConfig();
    }
  );

  async function detectOllama() {
    error.value = null;
    ollamaDetecting.value = true;
    try {
      const info = await apiInvoke<OllamaInfo>("detect_ollama", {
        host: ollamaHost.value,
      });
      ollamaModels.value = info.models;
      if (info.models.length > 0 && !selectedOllamaModel.value) {
        selectedOllamaModel.value = info.models[0];
      }
      return info.available;
    } catch (e) {
      ollamaModels.value = [];
      const msg = e instanceof Error ? e.message : String(e);
      error.value =
        msg === "connect_failed"
          ? mapJobErrorMessage(msg)!
          : `Cannot reach Ollama at ${ollamaHost.value}: ${msg}`;
      return false;
    } finally {
      ollamaDetecting.value = false;
    }
  }

  async function detectLibreTranslate() {
    error.value = null;
    try {
      const info = await apiInvoke<LibreInfo>("detect_libretranslate", {
        host: libreHost.value,
      });
      libreLanguages.value = info.languages;
      return info.available;
    } catch (e) {
      libreLanguages.value = [];
      error.value = `Cannot reach LibreTranslate at ${libreHost.value}: ${e instanceof Error ? e.message : String(e)}`;
      return false;
    }
  }

  async function refreshOpencodeCli() {
    try {
      opencodeCli.value = await apiInvoke<OpencodeCli | null>("detect_opencode_cli");
    } catch {
      opencodeCli.value = null;
    }
    return opencodeCli.value;
  }

  async function detectOpencodeModels() {
    error.value = null;
    opencodeDetecting.value = true;
    try {
      // The CLI decides whether the free models can be used at all: OpenCode
      // only lets its own client call them, so the HTTP API serves paid models.
      await refreshOpencodeCli();
      const models = await apiInvoke<ZenModel[]>("detect_opencode_models", {
        apiKey: opencodeKey.value || null,
      });
      opencodeModels.value = models;
      // Keep the saved choice when it still exists; otherwise prefer a free
      // model through the CLI, a paid one through the API.
      if (!models.some((model) => model.id === opencodeModel.value)) {
        const preferred = opencodeCli.value
          ? models.find((model) => model.free)
          : models.find((model) => !model.free);
        opencodeModel.value = (preferred ?? models[0])?.id ?? "";
      }
      return models.length > 0;
    } catch (e) {
      opencodeModels.value = [];
      const msg = e instanceof Error ? e.message : String(e);
      error.value = `${i18n.global.t("translate.opencodeListFailed")}: ${msg}`;
      return false;
    } finally {
      opencodeDetecting.value = false;
    }
  }

  async function detectGeminiModels() {
    error.value = null;
    geminiDetecting.value = true;
    try {
      const models = await apiInvoke<GeminiModel[]>("detect_gemini_models", {
        apiKey: geminiKey.value || null,
      });
      geminiModels.value = models;
      if (!models.some((model) => model.id === geminiModel.value)) {
        // Flash-Lite is the translation-optimized free tier; fall back to the
        // first free model, then to anything the key can reach.
        const preferred =
          models.find((model) => model.id === "gemini-3.5-flash-lite") ??
          models.find((model) => model.free) ??
          models[0];
        geminiModel.value = preferred?.id ?? "";
      }
      return models.length > 0;
    } catch (e) {
      geminiModels.value = [];
      const msg = e instanceof Error ? e.message : String(e);
      error.value = `${i18n.global.t("translate.geminiListFailed")}: ${msg}`;
      return false;
    } finally {
      geminiDetecting.value = false;
    }
  }

  async function startTranslation(input: string, output: string) {
    const options: Record<string, unknown> = {
      engine: selectedEngine.value,
      input,
      output,
      source_lang: sourceLang.value,
      target_lang: targetLang.value,
    };
    if (glossaryPath.value) options.glossary = glossaryPath.value;

    if (selectedEngine.value === "ollama") {
      options.host = ollamaHost.value;
      options.model = selectedOllamaModel.value || null;
    } else if (selectedEngine.value === "libretranslate") {
      options.host = libreHost.value;
    } else if (selectedEngine.value === "deepl") {
      options.api_key = deeplKey.value;
    } else if (selectedEngine.value === "openai") {
      options.api_key = openaiKey.value;
      options.model = openaiModel.value;
    } else if (selectedEngine.value === "opencode") {
      options.api_key = opencodeKey.value;
      options.model = opencodeModel.value;
    } else if (selectedEngine.value === "gemini") {
      options.api_key = geminiKey.value;
      options.model = geminiModel.value;
    } else if (selectedEngine.value === "google") {
      options.api_key = googleApiKey.value;
    }

    error.value = null;
    try {
      const jobId = await apiInvoke<string>("translate_subtitles", {
        request: options,
      });
      addJob(jobId, input);
      return jobId;
    } catch (e) {
      error.value = `Failed to start translation: ${e instanceof Error ? e.message : String(e)}`;
      return null;
    }
  }

  function setPreview(original: string[], translated: string[]) {
    previewOriginal.value = original;
    previewTranslated.value = translated;
  }

  return {
    selectedEngine,
    ollamaHost,
    ollamaModels,
    ollamaDetecting,
    selectedOllamaModel,
    libreHost,
    libreLanguages,
    sourceLang,
    targetLang,
    glossaryPath,
    deeplKey,
    deeplPro,
    openaiKey,
    openaiModel,
    opencodeKey,
    opencodeModel,
    opencodeModels,
    opencodeDetecting,
    opencodeCli,
    geminiKey,
    geminiModel,
    geminiModels,
    geminiDetecting,
    detectGeminiModels,
    googleApiKey,
    error,
    jobs,
    previewOriginal,
    previewTranslated,
    detectOllama,
    detectLibreTranslate,
    detectOpencodeModels,
    refreshOpencodeCli,
    startTranslation,
    updateJobProgress,
    completeJob,
    clearCompleted,
    cancelJob,
    pauseJob,
    resumeJob,
    setPreview,
  };
});
