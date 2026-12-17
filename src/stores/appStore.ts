import { defineStore } from "pinia";
import { apiInvoke } from "../api/client";
import { computed, ref } from "vue";


export type Language = "en" | "ar";
export type ThemeMode = "dark" | "light" | "system";

export interface ThemePalette {
  background: string;
  foreground: string;
  surface: string;
  accent: string;
}

const THEME_STYLE_KEYS = [
  "--color-bg-primary",
  "--color-bg-secondary",
  "--color-bg-tertiary",
  "--color-text-primary",
  "--color-text-secondary",
  "--color-accent",
];

function normalizeTheme(value: string | undefined): ThemeMode {
  return value === "dark" || value === "light" ? value : "system";
}

function applyPaletteStyles(palette: ThemePalette | null): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement.style;
  if (!palette) {
    for (const key of THEME_STYLE_KEYS) root.removeProperty(key);
    return;
  }
  root.setProperty("--color-bg-primary", palette.background);
  root.setProperty("--color-bg-secondary", palette.surface);
  root.setProperty("--color-bg-tertiary", palette.surface);
  root.setProperty("--color-text-primary", palette.foreground);
  root.setProperty("--color-text-secondary", palette.foreground);
  root.setProperty("--color-accent", palette.accent);
}

export interface AppConfig {
  theme: ThemeMode;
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
  theme_palette_path?: string;
  system_notifications?: boolean;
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
  async function applySystemAccent(): Promise<void> {
    if (typeof document === "undefined") return;
    const root = document.documentElement.style;
    if (theme.value !== "system" || config.value?.theme_palette_path) {
      root.removeProperty("--color-accent");
      root.removeProperty("--color-accent-hover");
      root.removeProperty("--color-accent-active");
      return;
    }
    try {
      const accent = await apiInvoke<string | null>("system_theme_accent");
      if (accent) {
        root.setProperty("--color-accent", accent);
        root.setProperty("--color-accent-hover", accent);
        root.setProperty("--color-accent-active", accent);
      }
    } catch {
      // Not running under Hyprland: keep the built-in accent.
    }
  }

  const theme = ref<ThemeMode>("system");
  const systemPrefersLight = ref(false);
  if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
    const media = window.matchMedia("(prefers-color-scheme: light)");
    systemPrefersLight.value = media.matches;
    const onChange = (event: MediaQueryListEvent) => {
      systemPrefersLight.value = event.matches;
    };
    if (typeof media.addEventListener === "function") {
      media.addEventListener("change", onChange);
    } else if (typeof media.addListener === "function") {
      media.addListener(onChange);
    }
  }
  const resolvedTheme = computed<"dark" | "light">(() =>
    theme.value === "system" ? (systemPrefersLight.value ? "light" : "dark") : theme.value
  );
  const language = ref<Language>("en");
  const sidebarCollapsed = ref(false);
  const toolsGroupOpen = ref(true);
  /** The view being shown; lives here so a failure on one page can send the
   * user to the page that fixes it (e.g. a subtitle-less file → transcribe). */
  const view = ref<ViewName>("home");
  /** A file another view asked the transcribe page to open. */
  const pendingTranscribeFile = ref<string | null>(null);
  /** A file handed to the editor from Batch (video + optional subtitle). */
  const pendingEditorVideo = ref<string | null>(null);
  const pendingEditorSubtitle = ref<string | null>(null);
  const toolRegistry = ref<ToolRegistry | null>(null);
  const toolStatus = ref<ToolStatus[]>([]);
  const config = ref<AppConfig | null>(null);
  const error = ref<string | null>(null);
  /** Last settings-save failure; rendered in Settings so it is never silent. */
  const saveError = ref<string | null>(null);

  async function loadConfig() {
    try {
      config.value = await apiInvoke<AppConfig>("load_config");
      config.value.theme = normalizeTheme(config.value.theme);
      theme.value = config.value.theme;
      language.value = config.value.language ?? "en";
      if (config.value.theme_palette_path) {
        await applyThemePalette(config.value.theme_palette_path);
      } else {
        applyPaletteStyles(null);
      }
      await applySystemAccent();
    } catch {
      config.value = { theme: "system", language: "en" };
      theme.value = "system";
      language.value = "en";
      applyPaletteStyles(null);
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

  async function setSystemNotifications(enabled: boolean): Promise<void> {
    if (config.value) config.value.system_notifications = enabled;
    try { await apiInvoke("set_config", { config: config.value }); } catch { /* keep local state */ }
  }

  async function setTheme(mode: ThemeMode) {
    theme.value = mode;
    if (config.value) {
      config.value.theme = mode;
      await saveConfig();
    }
    await applySystemAccent();
  }

  async function toggleTheme() {
    await setTheme(resolvedTheme.value === "dark" ? "light" : "dark");
  }

  let paletteRequest = 0;

  async function applyThemePalette(path: string | null): Promise<boolean> {
    if (!path) {
      paletteRequest += 1;
      applyPaletteStyles(null);
      return true;
    }
    const request = ++paletteRequest;
    try {
      const palette = await apiInvoke<ThemePalette>("read_theme_palette", { path });
      if (request === paletteRequest) applyPaletteStyles(palette);
      return true;
    } catch {
      return false;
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

  function openInEditor(videoPath: string, subtitlePath: string | null = null) {
    pendingEditorVideo.value = videoPath;
    pendingEditorSubtitle.value = subtitlePath;
    view.value = "editor";
  }

  /** Sends a video to Speech to Text, which is what a subtitle-less file needs. */
  function openInTranscribe(path: string) {
    pendingTranscribeFile.value = path;
    view.value = "transcribe";
  }

  return {
    theme,
    systemPrefersLight,
    resolvedTheme,
    language,
    sidebarCollapsed,
    toolsGroupOpen,
    view,
    pendingTranscribeFile,
    pendingEditorVideo,
    pendingEditorSubtitle,
    toolRegistry,
    toolStatus,
    config,
    error,
    saveError,
    loadConfig,
    saveConfig,
    discoverTools,
    loadToolStatus,
    setTheme,
    setSystemNotifications,
    toggleTheme,
    applyThemePalette,
    setLanguage,
    toggleSidebar,
    toggleToolsGroup,
    navigate,
    openInEditor,
    openInTranscribe,
  };
});
