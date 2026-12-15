import { defineStore } from "pinia";
import { apiInvoke } from "../api/client";
import { ref } from "vue";


export type Language = "en" | "ar";

export interface AppConfig {
  theme: string;
  language: Language;
  mkvmerge_path?: string;
  mkvextract_path?: string;
  mkvpropedit_path?: string;
  config_version?: number;
  ffmpeg_path?: string;
  ffprobe_path?: string;
  default_engine?: string;
  default_source_lang?: string;
  default_target_lang?: string;
  default_target_langs?: string[];
  default_output_dir?: string;
  tmdb_api_key?: string;
  deepl_api_key?: string;
  deepl_pro?: boolean;
  openai_api_key?: string;
  openai_model?: string;
  opencode_api_key?: string;
  opencode_model?: string;
  gemini_api_key?: string;
  gemini_model?: string;
  google_translate_api_key?: string;
  subsource_api_key?: string;
  ollama_base_url?: string;
  ollama_model?: string;
  libretranslate_base_url?: string;
  search_online_before_translate?: boolean;
  fix_rtl_punctuation?: boolean;
  mcp_enabled?: boolean;
  mcp_transport?: string;
  mcp_port?: number;
  mcp_binary_path?: string;
  editor_seek_lead_ms?: number;
  clean_patterns?: string[];
  clean_disabled_rules?: string[];
  shortcuts?: Record<string, string>;
}

export interface ToolInfo {
  name: string;
  path?: string;
  version?: string;
  available: boolean;
}

export interface ToolStatus {
  id: "ffmpeg" | "ffprobe" | "mkvmerge" | "mkvextract" | "mkvpropedit";
  source: "custom" | "bundled" | "system" | null;
  path?: string | null;
  version?: string | null;
  error?: string | null;
}

export interface ToolRegistry {
  mkvmerge: ToolInfo;
  mkvextract: ToolInfo;
  ffmpeg: ToolInfo;
  ffprobe: ToolInfo;
}

export type ViewName = "home" | "editor" | "subtitle" | "audio" | "batch" | "transcribe" | "translate" | "settings";

export const useAppStore = defineStore("app", () => {
  const theme = ref("dark");
  const language = ref<Language>("en");
  const sidebarCollapsed = ref(false);
  const toolsGroupOpen = ref(true);
  /** The view being shown; lives here so a failure on one page can send the
   * user to the page that fixes it (e.g. a subtitle-less file → transcribe). */
  const view = ref<ViewName>("home");
  /** A file another view asked the transcribe page to open. */
  const pendingTranscribeFile = ref<string | null>(null);
  const toolRegistry = ref<ToolRegistry | null>(null);
  const toolStatus = ref<ToolStatus[]>([]);
  const config = ref<AppConfig | null>(null);
  const error = ref<string | null>(null);
  /** Last settings-save failure; rendered in Settings so it is never silent. */
  const saveError = ref<string | null>(null);

  async function loadConfig() {
    try {
      config.value = await apiInvoke<AppConfig>("load_config");
      theme.value = config.value.theme;
      language.value = config.value.language ?? "en";
    } catch {
      config.value = { theme: "dark", language: "en" };
      theme.value = "dark";
      language.value = "en";
    }
  }

  async function saveConfig(): Promise<boolean> {
    if (!config.value) return false;
    try {
      await apiInvoke("save_config", { config: config.value });
      saveError.value = null;
      return true;
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      saveError.value = message;
      error.value = `Failed to save settings: ${message}`;
      return false;
    }
  }

  async function discoverTools() {
    try {
      toolRegistry.value = await apiInvoke<ToolRegistry>("get_tool_registry");
    } catch (e) {
      error.value = `Failed to detect tools: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function loadToolStatus() {
    try {
      toolStatus.value = await apiInvoke<ToolStatus[]>("get_tool_status");
    } catch (e) {
      error.value = `Failed to detect tools: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function toggleTheme() {
    theme.value = theme.value === "dark" ? "light" : "dark";
    if (config.value) {
      config.value.theme = theme.value;
      await saveConfig();
    }
  }

  async function setLanguage(next: Language) {
    language.value = next;
    if (config.value) {
      config.value.language = next;
      await saveConfig();
    }
  }

  function toggleSidebar() {
    sidebarCollapsed.value = !sidebarCollapsed.value;
  }

  function toggleToolsGroup() {
    toolsGroupOpen.value = !toolsGroupOpen.value;
  }

  function navigate(next: ViewName) {
    view.value = next;
  }

  /** Sends a video to Speech to Text, which is what a subtitle-less file needs. */
  function openInTranscribe(path: string) {
    pendingTranscribeFile.value = path;
    view.value = "transcribe";
  }

  return {
    theme,
    language,
    sidebarCollapsed,
    toolsGroupOpen,
    view,
    pendingTranscribeFile,
    toolRegistry,
    toolStatus,
    config,
    error,
    saveError,
    loadConfig,
    saveConfig,
    discoverTools,
    loadToolStatus,
    toggleTheme,
    setLanguage,
    toggleSidebar,
    toggleToolsGroup,
    navigate,
    openInTranscribe,
  };
});
