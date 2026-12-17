<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { localizedLanguageName, TRANSLATE_LANG_CODES } from "../utils/languageNames";
import { useAppStore, type ThemeMode } from "../stores/appStore";
import { useTranslateStore } from "../stores/translateStore";
import { useSubtitleSourcesStore } from "../stores/subtitleSourcesStore";
import { useUpdateStore } from "../stores/updateStore";
import { apiInvoke } from "../api/client";
import SetupInstructions from "../components/SetupInstructions.vue";
import LinkifiedText from "../components/LinkifiedText.vue";
import DependenciesPanel from "../components/DependenciesPanel.vue";
import ToolPathField from "../components/ToolPathField.vue";
import SecretField from "../components/SecretField.vue";
import {
  Palette,
  Languages,
  FolderOpen,
  Wrench,
  Info,
  Save,
  RotateCcw,
  Search,
  KeyRound,
  RefreshCw,
  CheckCircle2,
  XCircle,
  Loader2,
  HelpCircle,
  Server,
  Copy,
  Keyboard,
} from "lucide-vue-next";
import { open as openDialog } from "../utils/dialog";
import {
  SHORTCUTS,
  bindingFromEvent,
  findConflicts,
  resolveBindings,
  type ShortcutGroup,
} from "../utils/shortcuts";

const { t, locale } = useI18n();

const appStore = useAppStore();
const translateStore = useTranslateStore();
const subtitleSourcesStore = useSubtitleSourcesStore();
const updateStore = useUpdateStore();

// The API key and username are hydrated from the store (which reads the
// keyring on the desktop). The password is write-only: a blank box means
// "keep the stored one".
const osPassword = ref("");
const osSaved = ref(false);
const osSaving = ref(false);
const osError = ref<string | null>(null);

// API keys autosave so leaving Settings never loses one. `ready` stays false
// until the stored config has been applied, so hydration does not trigger a
// write.
const ready = ref(false);
const autoSaved = ref(false);
let autoSaveTimer: ReturnType<typeof setTimeout> | undefined;
let autoSavedTimer: ReturnType<typeof setTimeout> | undefined;
let refreshSubsourceOnSave = false;

function scheduleAutosave() {
  if (!ready.value) return;
  if (autoSaveTimer) clearTimeout(autoSaveTimer);
  autoSaveTimer = setTimeout(async () => {
    const ok = await appStore.saveConfig();
    if (!ok) return;
    if (refreshSubsourceOnSave) {
      refreshSubsourceOnSave = false;
      await subtitleSourcesStore.refreshStatus();
    }
    autoSaved.value = true;
    if (autoSavedTimer) clearTimeout(autoSavedTimer);
    autoSavedTimer = setTimeout(() => (autoSaved.value = false), 1800);
  }, 600);
}

watch(() => appStore.config?.tmdb_api_key, scheduleAutosave);
watch(
  () => appStore.config?.subsource_api_key,
  () => {
    if (!ready.value) return;
    refreshSubsourceOnSave = true;
    scheduleAutosave();
  }
);

onBeforeUnmount(() => {
  if (autoSaveTimer) clearTimeout(autoSaveTimer);
  if (autoSavedTimer) clearTimeout(autoSavedTimer);
  stopRecordingShortcut();
});

async function setEditorSeekLead(event: Event): Promise<void> {
  if (!appStore.config) return;
  appStore.config.editor_seek_lead_ms = Number((event.target as HTMLSelectElement).value);
  await appStore.saveConfig();
}

function setThemeMode(event: Event): void {
  void appStore.setTheme((event.target as HTMLSelectElement).value as ThemeMode);
}

const palettePath = ref(appStore.config?.theme_palette_path ?? "");
const paletteError = ref(false);
const paletteEnabled = computed(() => !!appStore.config?.theme_palette_path);

watch(
  () => appStore.config?.theme_palette_path,
  (path) => {
    if (path) palettePath.value = path;
  }
);

async function commitPalettePath(path: string): Promise<void> {
  const ok = await appStore.applyThemePalette(path);
  if (!ok) {
    paletteError.value = true;
    palettePath.value = appStore.config?.theme_palette_path ?? "";
    return;
  }
  paletteError.value = false;
  if (appStore.config) {
    appStore.config.theme_palette_path = path;
    await appStore.saveConfig();
  }
}

async function onPalettePathChange(event: Event): Promise<void> {
  const value = (event.target as HTMLInputElement).value.trim();
  palettePath.value = value;
  if (!paletteEnabled.value) {
    paletteError.value = false;
    return;
  }
  if (!value) {
    paletteError.value = true;
    palettePath.value = appStore.config?.theme_palette_path ?? "";
    return;
  }
  await commitPalettePath(value);
}

async function browsePalette(): Promise<void> {
  const selected = await openDialog({
    multiple: false,
    directory: false,
    title: t("settings.palette.path"),
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (typeof selected !== "string" || !selected) return;
  palettePath.value = selected;
  if (!paletteEnabled.value) {
    paletteError.value = false;
    return;
  }
  await commitPalettePath(selected);
}

async function onPaletteToggle(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement;
  if (input.checked) {
    const value = palettePath.value.trim();
    if (!value) {
      paletteError.value = true;
      input.checked = false;
      return;
    }
    const ok = await appStore.applyThemePalette(value);
    if (!ok) {
      paletteError.value = true;
      input.checked = false;
      return;
    }
    paletteError.value = false;
    if (appStore.config) {
      appStore.config.theme_palette_path = value;
      await appStore.saveConfig();
    }
  } else {
    paletteError.value = false;
    await appStore.applyThemePalette(null);
    if (appStore.config) {
      appStore.config.theme_palette_path = undefined;
      await appStore.saveConfig();
    }
  }
}

type ProviderId = "tmdb" | "tvmaze" | "deepl" | "openai" | "opencode" | "gemini" | "google" | "ollama";

const providers: { id: ProviderId; label: string; hasKey: boolean }[] = [
  { id: "tmdb", label: "TMDB", hasKey: true },
  { id: "tvmaze", label: "TVmaze", hasKey: false },
  { id: "deepl", label: "DeepL", hasKey: true },
  { id: "openai", label: "OpenAI", hasKey: true },
  { id: "opencode", label: "OpenCode Zen", hasKey: true },
  { id: "gemini", label: "Google Gemini", hasKey: true },
  { id: "google", label: "Google Translate", hasKey: true },
  { id: "ollama", label: "Ollama", hasKey: false },
];

const testStatus = reactive<Record<ProviderId, "idle" | "testing" | "success" | "error">>({
  tmdb: "idle",
  tvmaze: "idle",
  deepl: "idle",
  openai: "idle",
  opencode: "idle",
  gemini: "idle",
  google: "idle",
  ollama: "idle",
});

const showSetupFor = ref<ProviderId | null>(null);
const showSourceHelp = ref<"subsource" | "opensubtitles" | null>(null);

function providerKey(provider: ProviderId): string | undefined {
  switch (provider) {
    case "tmdb":
      return appStore.config?.tmdb_api_key;
    case "deepl":
      return translateStore.deeplKey;
    case "openai":
      return translateStore.openaiKey;
    case "opencode":
      return translateStore.opencodeKey;
    case "gemini":
      return translateStore.geminiKey;
    case "google":
      return translateStore.googleApiKey;
    default:
      return undefined;
  }
}

async function testProvider(provider: ProviderId) {
  testStatus[provider] = "testing";
  try {
    // Test the value in the form so it works before Save/autosave completes.
    await apiInvoke("test_provider_config", { provider, apiKey: providerKey(provider) });
    testStatus[provider] = "success";
  } catch {
    testStatus[provider] = "error";
  }
}

async function saveOpenSubtitles() {
  osError.value = null;
  osSaved.value = false;
  // Validate here too so an empty form cannot overwrite a working setup even
  // if the backend guard is bypassed (server mode, older backend).
  if (
    !subtitleSourcesStore.opensubtitlesApiKey.trim() ||
    !subtitleSourcesStore.opensubtitlesUsername.trim()
  ) {
    osError.value = t("settings.openSubtitlesMissing");
    return;
  }
  if (!osPassword.value && !subtitleSourcesStore.opensubtitlesPasswordSet) {
    osError.value = t("settings.openSubtitlesPasswordMissing");
    return;
  }
  osSaving.value = true;
  try {
    await subtitleSourcesStore.setOpenSubtitlesCredentials({
      api_key: subtitleSourcesStore.opensubtitlesApiKey,
      username: subtitleSourcesStore.opensubtitlesUsername,
      password: osPassword.value,
    });
    osPassword.value = "";
    osSaved.value = true;
    setTimeout(() => (osSaved.value = false), 2000);
    await subtitleSourcesStore.testOpenSubtitlesConnection();
  } catch (e) {
    osError.value = e instanceof Error ? e.message : String(e);
  } finally {
    osSaving.value = false;
  }
}

async function testOpenSubtitlesFromForm() {
  if (osPassword.value.trim()) {
    await subtitleSourcesStore.testOpenSubtitlesConnection({
      apiKey: subtitleSourcesStore.opensubtitlesApiKey,
      username: subtitleSourcesStore.opensubtitlesUsername,
      password: osPassword.value,
    });
  } else {
    await subtitleSourcesStore.testOpenSubtitlesConnection();
  }
}

function sourceErrorText(message: string | null): string {
  if (!message) return t("settings.sourceErrors.generic");
  const { hintKey, detail } = subtitleSourcesStore.sourceErrorHint(message);
  const hint = t(hintKey);
  return detail ? `${hint}: ${detail}` : hint;
}

const subsourceLabel = computed(() => {
  const status = subtitleSourcesStore.subsourceStatus;
  if (!status || status.reason === "not_configured") {
    return { text: t("settings.subsourceNotConfigured"), cls: "text-text-muted" };
  }
  switch (status.reason) {
    case "ok":
      return { text: t("settings.subsourceReachable"), cls: "text-success" };
    case "rate_limited":
      return { text: t("settings.subsourceRateLimited"), cls: "text-warning" };
    case "invalid_key":
      return { text: t("settings.subsourceInvalidKey"), cls: "text-error" };
    default:
      return { text: t("settings.subsourceUnreachable"), cls: "text-error" };
  }
});

const engines = [
  { id: "ollama", label: "Ollama" },
  { id: "libretranslate", label: "LibreTranslate" },
  { id: "deepl", label: "DeepL" },
  { id: "openai", label: "OpenAI" },
  { id: "opencode", label: "OpenCode Zen" },
  { id: "gemini", label: "Google Gemini" },
  { id: "google", label: "Google Translate" },
];

const languageOptions = computed(() => [
  { code: "auto", label: t("translate.autoDetectLanguage") },
  ...TRANSLATE_LANG_CODES.map((code) => ({ code, label: localizedLanguageName(code, locale.value) })),
]);
// "Auto-detect" only makes sense for the source language.
const targetLanguageOptions = computed(() => languageOptions.value.filter((l) => l.code !== "auto"));

const saved = ref(false);

type SettingsSection = "general" | "translation" | "providers" | "sources" | "tools" | "shortcuts" | "mcp" | "updates";

const sectionItems: { id: SettingsSection; labelKey: string }[] = [
  { id: "general", labelKey: "settings.sections.general" },
  { id: "translation", labelKey: "settings.sections.translation" },
  { id: "providers", labelKey: "settings.sections.providers" },
  { id: "sources", labelKey: "settings.sections.sources" },
  { id: "tools", labelKey: "settings.sections.tools" },
  { id: "mcp", labelKey: "settings.sections.mcp" },
  { id: "shortcuts", labelKey: "settings.sections.shortcuts" },
  { id: "updates", labelKey: "settings.sections.updates" },
];
const section = ref<SettingsSection>("general");

const SHORTCUT_GROUPS: ShortcutGroup[] = ["general", "editor", "timeline", "video"];
const shortcutGroups = computed(() =>
  SHORTCUT_GROUPS.map((group) => ({
    id: group,
    items: SHORTCUTS.filter((entry) => entry.group === group),
  }))
);
const resolvedShortcuts = computed(() => resolveBindings(appStore.config?.shortcuts ?? {}));
const shortcutConflicts = computed(() => findConflicts(resolvedShortcuts.value));
const shortcutSearch = ref("");
const filteredShortcutGroups = computed(() => {
  const query = shortcutSearch.value.trim().toLowerCase();
  return shortcutGroups.value
    .map((group) => ({
      ...group,
      items: query
        ? group.items.filter((entry) => {
            const label = t(entry.labelKey).toLowerCase();
            const binding = (resolvedShortcuts.value.get(entry.id) ?? entry.defaultBinding).toLowerCase();
            return label.includes(query) || binding.includes(query) || entry.id.toLowerCase().includes(query);
          })
        : group.items,
    }))
    .filter((group) => group.items.length > 0);
});
const recordingShortcutId = ref<string | null>(null);

function shortcutLabel(id: string): string {
  const definition = SHORTCUTS.find((entry) => entry.id === id);
  return definition ? t(definition.labelKey) : id;
}

function shortcutConflictPartners(id: string): string[] {
  const partners: string[] = [];
  for (const [first, second] of shortcutConflicts.value) {
    if (first === id) partners.push(second);
    else if (second === id) partners.push(first);
  }
  return partners;
}

function stopRecordingShortcut(): void {
  if (recordingShortcutId.value === null) return;
  recordingShortcutId.value = null;
  window.removeEventListener("keydown", onShortcutKeydown, true);
}

function onShortcutKeydown(event: KeyboardEvent): void {
  if (!recordingShortcutId.value) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    stopRecordingShortcut();
    return;
  }
  const binding = bindingFromEvent(event);
  if (!binding) return;
  const id = recordingShortcutId.value;
  stopRecordingShortcut();
  void setShortcut(id, binding);
}

function startRecordingShortcut(id: string): void {
  if (recordingShortcutId.value === id) {
    stopRecordingShortcut();
    return;
  }
  stopRecordingShortcut();
  recordingShortcutId.value = id;
  window.addEventListener("keydown", onShortcutKeydown, true);
}

async function setShortcut(id: string, binding: string): Promise<void> {
  if (!appStore.config) return;
  const definition = SHORTCUTS.find((entry) => entry.id === id);
  if (!definition) return;
  const next = { ...(appStore.config.shortcuts ?? {}) };
  if (binding === definition.defaultBinding) {
    delete next[id];
  } else {
    next[id] = binding;
  }
  appStore.config.shortcuts = next;
  await appStore.saveConfig();
}

async function resetShortcut(id: string): Promise<void> {
  stopRecordingShortcut();
  if (!appStore.config) return;
  const current = appStore.config.shortcuts ?? {};
  if (!(id in current)) return;
  const next = { ...current };
  delete next[id];
  appStore.config.shortcuts = next;
  await appStore.saveConfig();
}

async function resetAllShortcuts(): Promise<void> {
  stopRecordingShortcut();
  if (!appStore.config) return;
  appStore.config.shortcuts = {};
  await appStore.saveConfig();
}

const updateStatus = computed(() => {
  if (updateStore.checking) return t("update.checking");
  if (updateStore.available) {
    return t("update.availableShort", { version: updateStore.available.version });
  }
  if (updateStore.lastError) return t("update.failed", { error: updateStore.lastError });
  return updateStore.checkedAt ? t("update.upToDate") : "";
});

async function pickOutputDir() {
  const selected = await openDialog({
    multiple: false,
    directory: true,
    title: t("settings.defaultOutputDirectory"),
  });
  if (selected && typeof selected === "string") {
    appStore.config!.default_output_dir = selected;
  }
}

// Only refreshes what is shown; it never writes paths into the config (a
// PATH-equal custom path would shadow the bundled tools).
async function autoDetectTools() {
  await appStore.loadToolStatus();
}

const TOOL_IDS = ["mkvmerge", "mkvextract", "mkvpropedit", "ffmpeg", "ffprobe"] as const;
type ToolId = (typeof TOOL_IDS)[number];

function statusFor(id: ToolId) {
  return appStore.toolStatus.find((s) => s.id === id) ?? null;
}

function setToolPath(id: ToolId, value: string | undefined) {
  if (appStore.config) appStore.config[`${id}_path` as const] = value;
}

async function onToolPathChange() {
  await appStore.saveConfig();
  await appStore.loadToolStatus();
}

async function saveSettings() {
  await appStore.saveConfig();
  saved.value = true;
  setTimeout(() => (saved.value = false), 2000);
  await appStore.loadToolStatus();
}

function resetDefaults() {
  // Reset preferences only; keep API keys, provider URLs and credentials so
  // pressing Save afterwards doesn't silently wipe them.
  appStore.config = {
    ...appStore.config,
    theme: "system",
    language: "en",
    default_engine: "ollama",
    default_source_lang: "en",
    default_target_lang: "ar",
    default_output_dir: undefined,
    mkvmerge_path: undefined,
    mkvextract_path: undefined,
    mkvpropedit_path: undefined,
    ffmpeg_path: undefined,
    ffprobe_path: undefined,
  };
  // Unsaved: the backend still reports the persisted config, so hide the
  // badges until Save reloads them instead of showing stale sources.
  appStore.toolStatus = [];
}

interface McpStatus {
  state: "stopped" | "running" | "error" | "not_found";
  source: string;
  binary: string | null;
  version: string | null;
  transport: string;
  endpoint: string | null;
  port: number;
  error: string | null;
  bundled_dir?: string | null;
}

interface McpTool {
  name: string;
  description: string;
}

const mcpStatus = ref<McpStatus | null>(null);
const mcpTools = ref<McpTool[]>([]);
const mcpToolsError = ref(false);
const mcpBusy = ref(false);
const mcpActionError = ref<string | null>(null);
const mcpCopied = ref(false);
const mcpConfigBlock = ref<HTMLElement | null>(null);
let mcpCopiedTimer: ReturnType<typeof setTimeout> | undefined;
let mcpLoaded = false;

const mcpTransport = computed(() => appStore.config?.mcp_transport ?? "http");
const isHttp = computed(() => mcpTransport.value !== "stdio");
const mcpPort = computed(() => {
  const raw = Number(appStore.config?.mcp_port ?? 8091);
  return Number.isFinite(raw) && raw >= 1 && raw <= 65535 ? Math.trunc(raw) : 8091;
});
const mcpEndpoint = computed(() => `http://127.0.0.1:${mcpPort.value}/mcp`);
const mcpBinary = computed(
  () => mcpStatus.value?.binary || appStore.config?.mcp_binary_path?.trim() || "subforge-mcp"
);

// The app's own bundled tools directory, reported by the backend. A client
// that launches the server itself needs it to find the same ffmpeg/mkvtoolnix.
const mcpBundledDir = computed(() => mcpStatus.value?.bundled_dir ?? "");

const mcpClientConfig = computed(() => {
  if (mcpTransport.value === "stdio") {
    return JSON.stringify(
      {
        mcpServers: {
          subforge: {
            command: mcpBinary.value,
            env: { SUBFORGE_BUNDLED_DIR: mcpBundledDir.value },
          },
        },
      },
      null,
      2
    );
  }
  return JSON.stringify(
    {
      mcpServers: {
        subforge: { type: "http", url: mcpEndpoint.value },
      },
    },
    null,
    2
  );
});

const mcpStdioCommand = computed(() => {
  const env = mcpBundledDir.value ? `SUBFORGE_BUNDLED_DIR="${mcpBundledDir.value}" ` : "";
  return `${env}"${mcpBinary.value}"`;
});

const mcpStateLabel = computed(() => {
  switch (mcpStatus.value?.state) {
    case "running":
      return t("settings.mcp.running");
    case "not_found":
      return t("settings.mcp.notFound");
    case "error":
      return t("settings.mcp.error");
    default:
      return t("settings.mcp.stopped");
  }
});

async function loadMcpStatus() {
  try {
    mcpStatus.value = await apiInvoke<McpStatus>("mcp_status");
  } catch (e) {
    mcpStatus.value = null;
    mcpActionError.value = e instanceof Error ? e.message : String(e);
  }
}

async function loadMcpTools() {
  mcpToolsError.value = false;
  try {
    mcpTools.value = await apiInvoke<McpTool[]>("mcp_tools");
  } catch {
    mcpTools.value = [];
    mcpToolsError.value = true;
  }
}

async function ensureMcpLoaded() {
  if (mcpLoaded) return;
  mcpLoaded = true;
  await Promise.all([loadMcpStatus(), loadMcpTools()]);
}

async function saveMcpConfig() {
  await appStore.saveConfig();
  mcpActionError.value = null;
  await loadMcpStatus();
}

async function onMcpConfigChange() {
  await saveMcpConfig();
}

async function onMcpPortChange() {
  if (!appStore.config) return;
  const raw = Number(appStore.config.mcp_port);
  const port = Number.isFinite(raw) ? Math.min(65535, Math.max(1, Math.trunc(raw))) : 8091;
  appStore.config.mcp_port = port;
  await saveMcpConfig();
}

function onMcpBinaryInput(event: Event) {
  if (!appStore.config) return;
  const value = (event.target as HTMLInputElement).value;
  appStore.config.mcp_binary_path = value.trim() ? value : undefined;
}

async function locateMcpBinary() {
  const selected = await openDialog({
    multiple: false,
    directory: false,
    title: t("settings.mcp.binary"),
  });
  if (selected && typeof selected === "string" && appStore.config) {
    appStore.config.mcp_binary_path = selected;
    await saveMcpConfig();
  }
}

async function startMcp() {
  if (mcpBusy.value) return;
  mcpBusy.value = true;
  mcpActionError.value = null;
  try {
    await appStore.saveConfig();
    mcpStatus.value = await apiInvoke<McpStatus>("mcp_start");
  } catch (e) {
    mcpActionError.value = e instanceof Error ? e.message : String(e);
    await loadMcpStatus();
  } finally {
    mcpBusy.value = false;
  }
}

async function stopMcp() {
  if (mcpBusy.value) return;
  mcpBusy.value = true;
  mcpActionError.value = null;
  try {
    mcpStatus.value = await apiInvoke<McpStatus>("mcp_stop");
  } catch (e) {
    mcpActionError.value = e instanceof Error ? e.message : String(e);
    await loadMcpStatus();
  } finally {
    mcpBusy.value = false;
  }
}

async function copyMcpConfig() {
  try {
    if (!navigator.clipboard?.writeText) throw new Error("clipboard unavailable");
    await navigator.clipboard.writeText(mcpClientConfig.value);
    mcpCopied.value = true;
    if (mcpCopiedTimer) clearTimeout(mcpCopiedTimer);
    mcpCopiedTimer = setTimeout(() => (mcpCopied.value = false), 1500);
  } catch {
    const block = mcpConfigBlock.value;
    const selection = window.getSelection?.();
    if (block && selection && typeof document.createRange === "function") {
      const range = document.createRange();
      range.selectNodeContents(block);
      selection.removeAllRanges();
      selection.addRange(range);
    }
  }
}

watch(section, (next) => {
  if (next === "mcp") void ensureMcpLoaded();
});

onBeforeUnmount(() => {
  if (mcpCopiedTimer) clearTimeout(mcpCopiedTimer);
});

function setupContentFor(id: ProviderId) {
  if (id === "tmdb" || id === "tvmaze") {
    return {
      what: t(`settings.${id}Desc`),
      setup: t(`settings.${id}Setup`),
      security: t(`settings.${id}Security`),
    };
  }
  return {
    what: t(`translate.${id}Desc`),
    setup: t(`translate.${id}Setup`),
    security: t(`translate.${id}Security`),
  };
}

function sourceHelpContent(id: "subsource" | "opensubtitles") {
  return {
    title: t(`settings.sourceHelp.${id}.title`),
    what: t(`settings.sourceHelp.${id}.what`),
    setup: t(`settings.sourceHelp.${id}.setup`),
    security: t(`settings.sourceHelp.${id}.security`),
  };
}

const CLEAN_RULES = ["link", "email", "handle", "credit"] as const;

function isCleanRuleEnabled(rule: string): boolean {
  return !(appStore.config?.clean_disabled_rules ?? []).includes(rule);
}

async function setCleanRule(rule: string, enabled: boolean): Promise<void> {
  if (!appStore.config) return;
  const disabled = new Set(appStore.config.clean_disabled_rules ?? []);
  if (enabled) disabled.delete(rule);
  else disabled.add(rule);
  appStore.config.clean_disabled_rules = CLEAN_RULES.filter((name) => disabled.has(name));
  await appStore.saveConfig();
}

async function saveCleanPatterns(text: string): Promise<void> {
  if (!appStore.config) return;
  appStore.config.clean_patterns = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  await appStore.saveConfig();
}

onMounted(async () => {
  await appStore.loadConfig();
  // Let the autosave watcher run once against the hydrated config first.
  await nextTick();
  ready.value = true;
  appStore.loadToolStatus();
  subtitleSourcesStore.loadStatus();
});
</script>

<template>
  <div class="flex flex-col h-full">
    <!-- Header -->
    <div class="flex items-center justify-between px-6 py-4 border-b border-border">
      <div class="flex items-center gap-2">
        <h1 class="text-xl font-semibold text-text-primary">{{ t("settings.title") }}</h1>
        <span
          class="text-text-muted hover:text-text-secondary cursor-help"
          :title="t('settings.tooltip')"
        >
          <Info class="w-4 h-4" />
        </span>
      </div>
      <div class="flex items-center gap-2">
        <button
          class="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
          @click="resetDefaults"
        >
          <RotateCcw class="w-3.5 h-3.5" />
          {{ t("settings.reset") }}
        </button>
        <button
          class="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-accent text-white text-xs font-medium hover:bg-accent-hover active:bg-accent-active transition-colors"
          @click="saveSettings"
        >
          <Save class="w-3.5 h-3.5" />
          {{ saved ? t("settings.saved") : t("settings.save") }}
        </button>
      </div>
    </div>

    <!-- A failed save must never be silent: the user would otherwise think the
         settings stuck when they did not. -->
    <div
      v-if="appStore.saveError"
      class="mx-6 mt-3 rounded-lg border border-error/40 bg-error/10 px-4 py-2 text-xs text-error"
      data-testid="save-error"
    >
      {{ t("settings.saveFailed", { error: appStore.saveError }) }}
    </div>

    <!-- Content -->
    <div v-if="appStore.config" class="flex-1 min-h-0 flex flex-col md:flex-row">
      <nav
        class="shrink-0 w-full md:w-56 border-b md:border-b-0 md:border-e border-border flex flex-row md:flex-col gap-1 p-2 overflow-x-auto md:overflow-y-auto"
        :aria-label="t('settings.sectionsLabel')"
      >
        <button
          v-for="item in sectionItems"
          :key="item.id"
          type="button"
          :aria-current="section === item.id ? 'page' : undefined"
          :class="[
            'flex items-center gap-2 px-3 py-2 rounded-lg text-sm font-medium whitespace-nowrap transition-colors',
            section === item.id
              ? 'bg-accent/10 text-accent'
              : 'text-text-secondary hover:bg-bg-hover',
          ]"
          @click="section = item.id"
        >
          {{ t(item.labelKey) }}
        </button>
      </nav>

      <div class="min-w-0 flex-1 overflow-auto p-6 space-y-8">
        <section v-show="section === 'general'" class="space-y-8">
      <!-- Appearance -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <Palette class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.appearance") }}</h2>
        </div>
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-4">
          <div class="flex items-center justify-between">
            <div>
              <p class="text-sm font-medium text-text-primary">{{ t("settings.theme") }}</p>
              <p class="text-xs text-text-muted">{{ t("settings.themeDesc") }}</p>
            </div>
            <select
              :value="appStore.theme"
              data-testid="theme-select"
              class="px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-medium border border-border focus:outline-none focus:border-accent"
              @change="setThemeMode"
            >
              <option value="dark">{{ t("settings.dark") }}</option>
              <option value="light">{{ t("settings.light") }}</option>
              <option value="system">{{ t("settings.system") }}</option>
            </select>
          </div>
          <div class="border-t border-border pt-4 flex items-center justify-between gap-4">
            <div>
              <p class="text-sm font-medium text-text-primary">{{ t("settings.systemNotifications") }}</p>
              <p class="text-xs text-text-muted">{{ t("settings.systemNotificationsDesc") }}</p>
            </div>
            <input
              type="checkbox"
              data-testid="system-notifications-toggle"
              :checked="appStore.config.system_notifications !== false"
              class="accent-accent"
              @change="appStore.setSystemNotifications(($event.target as HTMLInputElement).checked)"
            />
          </div>
          <div class="border-t border-border pt-4 flex items-center justify-between">
            <div>
              <p class="text-sm font-medium text-text-primary">{{ t("settings.language") }}</p>
              <p class="text-xs text-text-muted">{{ t("settings.languageDesc") }}</p>
            </div>
            <select
              :value="appStore.language"
              class="px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-medium border border-border focus:outline-none focus:border-accent"
              @change="(e) => appStore.setLanguage((e.target as HTMLSelectElement).value as 'en' | 'ar')"
            >
              <option value="en">English</option>
              <option value="ar">العربية</option>
            </select>
          </div>
          <div class="border-t border-border pt-4 flex items-center justify-between">
            <div>
              <p class="text-sm font-medium text-text-primary">{{ t("editor.seekLead") }}</p>
              <p class="text-xs text-text-muted">{{ t("editor.seekLeadDesc") }}</p>
            </div>
            <select
              :value="appStore.config.editor_seek_lead_ms ?? 500"
              class="px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-medium border border-border focus:outline-none focus:border-accent"
              @change="setEditorSeekLead"
            >
              <option :value="250">{{ t("editor.seekLead250") }}</option>
              <option :value="500">{{ t("editor.seekLead500") }}</option>
              <option :value="1000">{{ t("editor.seekLead1000") }}</option>
            </select>
          </div>
        </div>
      </section>
      <!-- Custom palette -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <Palette class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.palette.title") }}</h2>
        </div>
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-4">
          <p class="text-xs text-text-muted">{{ t("settings.palette.desc") }}</p>
          <label class="flex items-center gap-2 text-xs font-medium text-text-secondary">
            <input
              type="checkbox"
              data-testid="palette-enable"
              :checked="paletteEnabled"
              @change="onPaletteToggle"
            />
            {{ t("settings.palette.enable") }}
          </label>
          <div>
            <label for="palette-path" class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.palette.path") }}</label>
            <div class="flex gap-2">
              <input
                id="palette-path"
                v-model="palettePath"
                data-testid="palette-path"
                type="text"
                class="flex-1 min-w-0 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary placeholder-text-muted focus:outline-none focus:border-accent"
                @change="onPalettePathChange"
              />
              <button
                type="button"
                data-testid="palette-browse"
                class="inline-flex items-center gap-1.5 px-3 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
                @click="browsePalette"
              >
                <FolderOpen class="w-3.5 h-3.5" />
                {{ t("common.browse") }}
              </button>
            </div>
            <p v-if="paletteError" data-testid="palette-invalid" class="mt-1 text-xs text-red-500">{{ t("settings.palette.invalid") }}</p>
          </div>
        </div>
      </section>
        </section>

        <section v-show="section === 'translation'" class="space-y-8">
      <!-- Translation Defaults -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <Languages class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.translationDefaults") }}</h2>
        </div>
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-4">
          <div>
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.defaultEngine") }}</label>
            <select
              v-model="appStore.config.default_engine"
              class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
            >
              <option v-for="e in engines" :key="e.id" :value="e.id">{{ e.label }}</option>
            </select>
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.defaultSourceLanguage") }}</label>
              <select
                v-model="appStore.config.default_source_lang"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
              >
                <option v-for="lang in languageOptions" :key="lang.code" :value="lang.code">
                  {{ lang.label }}
                </option>
              </select>
            </div>
            <div>
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.defaultTargetLanguage") }}</label>
              <select
                v-model="appStore.config.default_target_lang"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
              >
                <option v-for="lang in targetLanguageOptions" :key="lang.code" :value="lang.code">
                  {{ lang.label }}
                </option>
              </select>
            </div>
          </div>
          <div>
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.defaultOutputDirectory") }}</label>
            <div class="flex items-center gap-2">
              <input
                :value="appStore.config.default_output_dir || t('settings.sameAsInputFile')"
                readonly
                class="flex-1 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary cursor-default"
              />
              <button
                class="inline-flex items-center gap-1.5 px-3 py-2.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors shrink-0"
                @click="pickOutputDir"
              >
                <FolderOpen class="w-3.5 h-3.5" />
                {{ t("common.browse") }}
              </button>
            </div>
          </div>
          <label class="flex items-start gap-2 cursor-pointer">
            <input
              type="checkbox"
              class="mt-0.5 accent-accent"
              :checked="appStore.config.fix_rtl_punctuation !== false"
              @change="appStore.config.fix_rtl_punctuation = ($event.target as HTMLInputElement).checked"
            />
            <span>
              <span class="block text-sm text-text-primary">{{ t("settings.fixRtlPunctuation") }}</span>
              <span class="block text-xs text-text-muted">{{ t("settings.fixRtlPunctuationHint") }}</span>
            </span>
          </label>
        </div>
      </section>
        </section>

        <section v-show="section === 'providers'" class="space-y-8">
      <!-- API & Providers -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <KeyRound class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.apiProviders") }}</h2>
        </div>
        <p class="text-xs text-text-muted -mt-1">{{ t("settings.apiProvidersDesc") }}</p>
        <div class="space-y-3">
          <div
            v-for="provider in providers"
            :key="provider.id"
            class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3"
          >
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2">
                <p class="text-sm font-medium text-text-primary">{{ provider.label }}</p>
                <button
                  class="text-text-muted hover:text-text-secondary transition-colors"
                  :title="t('settings.setupInstructions')"
                  @click="showSetupFor = showSetupFor === provider.id ? null : provider.id"
                >
                  <HelpCircle class="w-3.5 h-3.5" />
                </button>
              </div>
              <div class="flex items-center gap-2">
                <span v-if="testStatus[provider.id] === 'success'" class="inline-flex items-center gap-1 text-xs text-success">
                  <CheckCircle2 class="w-3.5 h-3.5" />
                  {{ t("settings.testSuccess") }}
                </span>
                <span v-else-if="testStatus[provider.id] === 'error'" class="inline-flex items-center gap-1 text-xs text-error">
                  <XCircle class="w-3.5 h-3.5" />
                  {{ t("settings.testFailed") }}
                </span>
                <button
                  class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors disabled:opacity-50"
                  :disabled="testStatus[provider.id] === 'testing'"
                  @click="testProvider(provider.id)"
                >
                  <Loader2 v-if="testStatus[provider.id] === 'testing'" class="w-3.5 h-3.5 animate-spin" />
                  {{ testStatus[provider.id] === "testing" ? t("settings.testing") : t("settings.testConnection") }}
                </button>
              </div>
            </div>

            <!-- TMDB -->
            <div v-if="provider.id === 'tmdb' && appStore.config">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.tmdbApiKey") }}</label>
              <SecretField
                v-model="appStore.config.tmdb_api_key"
                testid="input-tmdb-key"
                :placeholder="t('settings.tmdbPlaceholder')"
                :saved="autoSaved"
                :saved-label="t('settings.autosaved')"
              />
            </div>

            <!-- TVmaze -->
            <p v-else-if="provider.id === 'tvmaze'" class="text-xs text-text-muted">
              {{ t("settings.tvmazeNoKey") }}
            </p>

            <!-- DeepL -->
            <div v-else-if="provider.id === 'deepl'" class="space-y-3">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <SecretField
                  v-model="translateStore.deeplKey"
                  testid="input-deepl-key"
                  :placeholder="t('translate.deeplPlaceholder')"
                />
              </div>
              <label class="flex items-center gap-2 text-xs text-text-secondary">
                <input v-model="translateStore.deeplPro" type="checkbox" class="accent-accent" />
                {{ t("translate.proAccount") }}
              </label>
            </div>

            <!-- OpenAI -->
            <div v-else-if="provider.id === 'openai'" class="space-y-3">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <SecretField
                  v-model="translateStore.openaiKey"
                  testid="input-openai-key"
                  :placeholder="t('translate.openaiPlaceholder')"
                />
              </div>
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelName") }}</label>
                <input
                  v-model="translateStore.openaiModel"
                  type="text"
                  class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                />
              </div>
            </div>

            <!-- OpenCode Zen -->
            <div v-else-if="provider.id === 'opencode'" class="space-y-3">
              <div
                v-if="translateStore.opencodeCli"
                class="p-3 rounded-lg bg-success/10 border border-success/25 text-xs text-text-primary"
              >
                {{ t("translate.opencodeCliReady", { version: translateStore.opencodeCli.version || "" }) }}
              </div>
              <div v-else>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <SecretField
                  v-model="translateStore.opencodeKey"
                  testid="input-opencode-key"
                  :placeholder="t('translate.opencodePlaceholder')"
                />
                <p class="mt-1 text-xs text-text-muted">{{ t("translate.opencodeKeyHint") }}</p>
                <p class="mt-1 text-xs text-warning">{{ t("translate.opencodeCliMissing") }}</p>
              </div>
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelLabel") }}</label>
                <div class="flex items-center gap-2">
                  <select
                    v-model="translateStore.opencodeModel"
                    data-testid="select-opencode-model"
                    class="flex-1 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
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
                  <button
                    class="inline-flex items-center gap-1.5 px-3 py-2.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors shrink-0"
                    :disabled="translateStore.opencodeDetecting"
                    @click="translateStore.detectOpencodeModels"
                  >
                    <Loader2 v-if="translateStore.opencodeDetecting" class="w-3.5 h-3.5 animate-spin" />
                    {{ t("translate.opencodeRefresh") }}
                  </button>
                </div>
                <p class="mt-1 text-xs text-text-muted">{{ t("translate.opencodePrivacy") }}</p>
              </div>
            </div>

            <!-- Google Gemini -->
            <div v-else-if="provider.id === 'gemini'" class="space-y-3">
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
                <SecretField
                  v-model="translateStore.geminiKey"
                  testid="input-gemini-key"
                  :placeholder="t('translate.geminiPlaceholder')"
                />
                <p class="mt-1 text-xs text-text-muted"><LinkifiedText :text="t('translate.geminiKeyHint')" /></p>
              </div>
              <div>
                <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.modelLabel") }}</label>
                <div class="flex items-center gap-2">
                  <select
                    v-model="translateStore.geminiModel"
                    data-testid="select-gemini-model"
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
                    class="inline-flex items-center gap-1.5 px-3 py-2.5 rounded-lg bg-bg-tertiary text-text-primary text-xs hover:bg-bg-hover transition-colors disabled:opacity-50"
                    :disabled="translateStore.geminiDetecting"
                    @click="translateStore.detectGeminiModels"
                  >
                    <Loader2 v-if="translateStore.geminiDetecting" class="w-3.5 h-3.5 animate-spin" />
                    {{ t("translate.geminiRefresh") }}
                  </button>
                </div>
                <p class="mt-1 text-xs text-text-muted">{{ t("translate.geminiPrivacy") }}</p>
              </div>
            </div>

            <!-- Google Translate -->
            <div v-else-if="provider.id === 'google'">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.apiKey") }}</label>
              <SecretField
                v-model="translateStore.googleApiKey"
                testid="input-google-key"
                :placeholder="t('translate.googlePlaceholder')"
              />
            </div>

            <!-- Ollama -->
            <div v-else-if="provider.id === 'ollama'">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("translate.hostUrl") }}</label>
              <input
                v-model="translateStore.ollamaHost"
                type="text"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
              />
            </div>

            <SetupInstructions
              v-if="showSetupFor === provider.id"
              :title="t('translate.about', { engine: provider.label })"
              v-bind="setupContentFor(provider.id)"
              @close="showSetupFor = null"
            />
          </div>
        </div>
      </section>
        </section>

        <section v-show="section === 'sources'" class="space-y-8">
      <!-- Subtitle Sources -->
      <section>
        <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.subtitleSources") }}</h2>
        <p class="text-xs text-text-muted mt-1 mb-4">{{ t("settings.subtitleSourcesDesc") }}</p>

        <label class="flex items-center gap-2 text-sm text-text-secondary mb-4">
          <input
            type="checkbox"
            class="accent-accent"
            :checked="subtitleSourcesStore.searchEnabled()"
            @change="subtitleSourcesStore.setSearchEnabled(($event.target as HTMLInputElement).checked)"
          />
          {{ t("settings.searchOnlineToggle") }}
        </label>

        <div class="px-3 py-2 rounded-lg bg-bg-primary border border-border mb-3 space-y-2">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <span class="text-sm text-text-primary">{{ t("settings.subsourceStatus") }}</span>
              <button
                class="text-text-muted hover:text-text-secondary transition-colors"
                :title="t('settings.setupInstructions')"
                data-testid="subsource-help"
                @click="showSourceHelp = showSourceHelp === 'subsource' ? null : 'subsource'"
              >
                <HelpCircle class="w-3.5 h-3.5" />
              </button>
            </div>
            <div class="flex items-center gap-2">
              <span :class="subsourceLabel.cls" class="text-xs" data-testid="subsource-status">
                {{ subsourceLabel.text }}
              </span>
              <span v-if="subtitleSourcesStore.subsourceTestStatus === 'success'" class="inline-flex items-center gap-1 text-xs text-success">
                <CheckCircle2 class="w-3.5 h-3.5" />
                {{ t("settings.testSuccess") }}
              </span>
              <span v-else-if="subtitleSourcesStore.subsourceTestStatus === 'error'" class="inline-flex items-center gap-1 text-xs text-error">
                <XCircle class="w-3.5 h-3.5" />
                {{ t("settings.testFailed") }}
              </span>
              <button
                class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors disabled:opacity-50"
                :disabled="subtitleSourcesStore.subsourceTestStatus === 'testing'"
                data-testid="subsource-test"
                @click="subtitleSourcesStore.testSubsourceConnection()"
              >
                <Loader2 v-if="subtitleSourcesStore.subsourceTestStatus === 'testing'" class="w-3.5 h-3.5 animate-spin" />
                {{ subtitleSourcesStore.subsourceTestStatus === "testing" ? t("settings.testing") : t("settings.testConnection") }}
              </button>
            </div>
          </div>
          <div>
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.subsourceApiKey") }}</label>
            <SecretField
              v-if="appStore.config"
              v-model="appStore.config.subsource_api_key"
              testid="input-subsource-key"
              :placeholder="t('settings.subsourceKeyPlaceholder')"
            />
            <p class="mt-1 text-xs text-text-muted">{{ t("settings.subsourceKeyHelp") }}</p>
          </div>
          <p v-if="subtitleSourcesStore.subsourceTestStatus === 'error'" class="text-xs text-error" data-testid="subsource-test-error">
            {{ sourceErrorText(subtitleSourcesStore.subsourceTestError) }}
          </p>
          <SetupInstructions
            v-if="showSourceHelp === 'subsource'"
            v-bind="sourceHelpContent('subsource')"
            @close="showSourceHelp = null"
          />
          <p v-if="showSourceHelp === 'subsource'" class="text-xs text-text-muted">
            {{ t("settings.sourceHelp.limits") }}
          </p>
        </div>

        <div class="p-3 rounded-lg bg-bg-secondary border border-border space-y-2">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2">
              <span class="text-sm text-text-primary">{{ t("settings.openSubtitlesTitle") }}</span>
              <button
                class="text-text-muted hover:text-text-secondary transition-colors"
                :title="t('settings.setupInstructions')"
                data-testid="opensubtitles-help"
                @click="showSourceHelp = showSourceHelp === 'opensubtitles' ? null : 'opensubtitles'"
              >
                <HelpCircle class="w-3.5 h-3.5" />
              </button>
            </div>
            <span v-if="subtitleSourcesStore.opensubtitlesConfigured" class="text-xs text-success">
              {{ t("settings.openSubtitlesConfigured") }}
            </span>
          </div>
          <p class="text-xs text-text-muted">
            {{ t("settings.openSubtitlesHelp") }}
            <a href="https://www.opensubtitles.com" target="_blank" rel="noopener" class="text-accent hover:underline">{{ t("settings.openSubtitlesRegisterLink") }}</a>
            &middot;
            <a href="https://opensubtitles.stoplight.io" target="_blank" rel="noopener" class="text-accent hover:underline">{{ t("settings.openSubtitlesDocsLink") }}</a>
          </p>
          <SecretField
            v-model="subtitleSourcesStore.opensubtitlesApiKey"
            testid="input-opensubtitles-key"
            :placeholder="t('settings.openSubtitlesApiKey')"
          />
          <input
            v-model="subtitleSourcesStore.opensubtitlesUsername"
            type="text"
            autocomplete="off"
            :placeholder="t('settings.openSubtitlesUsername')"
            data-testid="input-opensubtitles-username"
            class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
          />
          <SecretField
            v-model="osPassword"
            testid="input-opensubtitles-password"
            :placeholder="
              subtitleSourcesStore.opensubtitlesPasswordSet
                ? t('settings.openSubtitlesPasswordSaved')
                : t('settings.openSubtitlesPassword')
            "
          />
          <div class="flex items-center gap-2">
            <button
              class="px-3 py-1.5 rounded-md bg-accent text-white text-xs font-medium hover:bg-accent-hover transition-colors disabled:opacity-50"
              :disabled="osSaving"
              data-testid="opensubtitles-save"
              @click="saveOpenSubtitles"
            >
              {{ t("settings.openSubtitlesSave") }}
            </button>
            <button
              v-if="subtitleSourcesStore.opensubtitlesConfigured"
              class="px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
              @click="subtitleSourcesStore.clearOpenSubtitlesCredentials"
            >
              {{ t("settings.openSubtitlesClear") }}
            </button>
            <button
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors disabled:opacity-50"
              :disabled="subtitleSourcesStore.testStatus === 'testing'"
              data-testid="opensubtitles-test"
              @click="testOpenSubtitlesFromForm"
            >
              <Loader2 v-if="subtitleSourcesStore.testStatus === 'testing'" class="w-3.5 h-3.5 animate-spin" />
              {{ subtitleSourcesStore.testStatus === "testing" ? t("settings.testing") : t("settings.testConnection") }}
            </button>
            <span v-if="osSaved" class="text-xs text-success">{{ t("settings.saved") }}</span>
            <span v-if="osError" class="text-xs text-error">{{ osError }}</span>
            <span v-else-if="subtitleSourcesStore.testStatus === 'success'" class="text-xs text-success">{{ t("settings.testSuccess") }}</span>
            <span v-else-if="subtitleSourcesStore.testStatus === 'error'" class="text-xs text-error">{{ sourceErrorText(subtitleSourcesStore.testError) }}</span>
          </div>
          <SetupInstructions
            v-if="showSourceHelp === 'opensubtitles'"
            v-bind="sourceHelpContent('opensubtitles')"
            @close="showSourceHelp = null"
          />
          <p v-if="showSourceHelp === 'opensubtitles'" class="text-xs text-text-muted">
            {{ t("settings.sourceHelp.limits") }}
          </p>
        </div>
      </section>

      <!-- Cleanup rules -->
      <section data-testid="settings-cleanup">
        <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.cleanup.title") }}</h2>
        <p class="text-xs text-text-muted mt-1 mb-4">{{ t("settings.cleanup.desc") }}</p>
        <div class="p-3 rounded-lg bg-bg-secondary border border-border space-y-3">
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
            <label v-for="rule in CLEAN_RULES" :key="rule" class="flex items-center gap-2 text-sm text-text-secondary">
              <input
                type="checkbox"
                class="accent-accent"
                :checked="isCleanRuleEnabled(rule)"
                :data-testid="`clean-rule-${rule}`"
                @change="setCleanRule(rule, ($event.target as HTMLInputElement).checked)"
              />
              {{ t(`subtitle.clean.rule_${rule}`) }}
            </label>
          </div>
          <div>
            <label class="block text-xs font-medium text-text-secondary mb-1.5" for="clean-custom-patterns">{{ t("settings.cleanup.custom") }}</label>
            <textarea
              id="clean-custom-patterns"
              rows="4"
              class="w-full px-3 py-2 rounded-lg bg-bg-primary border border-border text-sm text-text-primary font-mono focus:outline-none focus:border-accent"
              :value="(appStore.config.clean_patterns ?? []).join('\n')"
              data-testid="clean-custom-patterns"
              @change="saveCleanPatterns(($event.target as HTMLTextAreaElement).value)"
            />
          </div>
        </div>
      </section>
        </section>

        <section v-show="section === 'tools'" class="space-y-8">
      <DependenciesPanel />

      <!-- Tool Paths -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <Wrench class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.toolPaths") }}</h2>
        </div>
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3">
          <div class="flex items-center justify-between gap-3">
            <p class="text-xs text-text-muted">
              {{ t("settings.toolPathsDesc") }}
            </p>
            <button
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors shrink-0"
              @click="autoDetectTools"
            >
              <Search class="w-3.5 h-3.5" />
              {{ t("settings.autoDetect") }}
            </button>
          </div>
          <ToolPathField
            v-for="id in TOOL_IDS"
            :key="id"
            :tool-id="id"
            :model-value="appStore.config[`${id}_path` as const]"
            :status="statusFor(id)"
            @update:model-value="setToolPath(id, $event)"
            @change="onToolPathChange"
          />
        </div>
      </section>
        </section>

        <section v-show="section === 'shortcuts'" class="space-y-8" data-testid="settings-shortcuts">
      <section class="space-y-3">
        <div class="flex items-center justify-between gap-3">
          <div class="flex items-center gap-2">
            <Keyboard class="w-4 h-4 text-accent" />
            <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.shortcuts.title") }}</h2>
          </div>
          <button
            type="button"
            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
            data-testid="shortcuts-reset-all"
            @click="resetAllShortcuts"
          >
            <RotateCcw class="w-3.5 h-3.5" />
            {{ t("settings.shortcuts.resetAll") }}
          </button>
        </div>
        <p class="text-xs text-text-muted -mt-1">{{ t("settings.shortcuts.desc") }}</p>
        <div class="relative max-w-sm">
          <Search class="pointer-events-none absolute start-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-text-muted" />
          <input
            v-model="shortcutSearch"
            type="search"
            :placeholder="t('settings.shortcuts.search')"
            data-testid="shortcuts-search"
            class="w-full rounded-lg border border-border bg-bg-primary py-2 pe-3 ps-9 text-xs text-text-primary outline-none focus:border-accent"
          />
        </div>
        <p v-if="!filteredShortcutGroups.length" class="text-xs text-text-muted">{{ t("settings.shortcuts.noResults") }}</p>
        <section
          v-for="group in filteredShortcutGroups"
          :key="group.id"
          class="space-y-2"
          :data-testid="`shortcuts-group-${group.id}`"
        >
          <h3 class="text-xs font-semibold text-text-secondary uppercase tracking-wide">
            {{ t(`settings.shortcuts.group.${group.id}`) }}
          </h3>
          <div class="p-2 rounded-lg bg-bg-secondary border border-border divide-y divide-border">
            <div
              v-for="entry in group.items"
              :key="entry.id"
              class="flex items-start justify-between gap-3 py-2"
            >
              <div class="min-w-0">
                <p class="text-sm text-text-primary">{{ t(entry.labelKey) }}</p>
                <p
                  v-for="other in shortcutConflictPartners(entry.id)"
                  :key="other"
                  class="text-xs text-error"
                  data-testid="shortcut-conflict"
                >
                  {{ t("settings.shortcuts.conflict", { action: shortcutLabel(other) }) }}
                </p>
              </div>
              <div class="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  class="min-w-24 px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-mono font-medium hover:bg-bg-hover transition-colors border"
                  :class="
                    recordingShortcutId === entry.id
                      ? 'border-accent text-accent'
                      : 'border-border'
                  "
                  :data-testid="`shortcut-${entry.id}`"
                  :aria-pressed="recordingShortcutId === entry.id"
                  @click="startRecordingShortcut(entry.id)"
                >
                  {{
                    recordingShortcutId === entry.id
                      ? t("settings.shortcuts.record")
                      : resolvedShortcuts.get(entry.id)
                  }}
                </button>
                <button
                  type="button"
                  class="px-3 py-1.5 rounded-md bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
                  :data-testid="`shortcut-reset-${entry.id}`"
                  @click="resetShortcut(entry.id)"
                >
                  {{ t("settings.shortcuts.reset") }}
                </button>
              </div>
            </div>
          </div>
        </section>
      </section>
        </section>

        <section v-show="section === 'mcp'" class="space-y-8">
      <!-- MCP server -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <Server class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("settings.mcp.title") }}</h2>
        </div>
        <p class="text-xs text-text-muted -mt-1">{{ t("settings.mcp.desc") }}</p>

        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3" data-testid="mcp-server-card">
          <label class="flex items-center gap-2 text-sm text-text-secondary cursor-pointer">
            <input
              v-model="appStore.config.mcp_enabled"
              type="checkbox"
              class="accent-accent"
              data-testid="mcp-enabled"
              @change="onMcpConfigChange"
            />
            {{ t("settings.mcp.enable") }}
          </label>
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.mcp.transport") }}</label>
              <select
                v-model="appStore.config.mcp_transport"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                data-testid="mcp-transport"
                @change="onMcpConfigChange"
              >
                <option value="http">{{ t("settings.mcp.transportHttp") }}</option>
                <option value="stdio">{{ t("settings.mcp.transportStdio") }}</option>
              </select>
            </div>
            <div v-if="isHttp">
              <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.mcp.port") }}</label>
              <input
                v-model.number="appStore.config.mcp_port"
                type="number"
                min="1"
                max="65535"
                class="w-full px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                data-testid="mcp-port"
                @change="onMcpPortChange"
              />
            </div>
          </div>
          <div>
            <label class="block text-xs font-medium text-text-secondary mb-1.5">{{ t("settings.mcp.binary") }}</label>
            <div class="flex items-center gap-2">
              <input
                :value="appStore.config.mcp_binary_path ?? ''"
                type="text"
                class="flex-1 min-w-0 px-4 py-2.5 rounded-lg bg-bg-primary border border-border text-sm text-text-primary focus:outline-none focus:border-accent"
                data-testid="mcp-binary"
                @input="onMcpBinaryInput"
                @change="onMcpConfigChange"
              />
              <button
                type="button"
                class="inline-flex items-center gap-1.5 px-3 py-2.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors shrink-0"
                data-testid="mcp-locate"
                @click="locateMcpBinary"
              >
                <FolderOpen class="w-3.5 h-3.5" />
                {{ t("settings.mcp.locate") }}
              </button>
            </div>
            <p v-if="mcpStatus" class="mt-1.5 text-xs text-text-muted" data-testid="mcp-source">
              {{ mcpStatus.source }}
              <span v-if="mcpStatus.binary" class="ms-2 font-mono break-all">{{ mcpStatus.binary }}</span>
            </p>
          </div>
          <div v-if="isHttp" class="flex items-center gap-2">
            <button
              type="button"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-accent text-white text-xs font-medium hover:bg-accent-hover transition-colors disabled:opacity-50"
              :disabled="mcpBusy || mcpStatus?.state === 'running'"
              data-testid="mcp-start"
              @click="startMcp"
            >
              {{ t("settings.mcp.start") }}
            </button>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors disabled:opacity-50"
              :disabled="mcpBusy || mcpStatus?.state !== 'running'"
              data-testid="mcp-stop"
              @click="stopMcp"
            >
              {{ t("settings.mcp.stop") }}
            </button>
          </div>
        </div>

        <!-- Status -->
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3" data-testid="mcp-status-card">
          <h3 class="text-sm font-medium text-text-primary">{{ t("settings.mcp.status") }}</h3>
          <dl class="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
            <div>
              <dt class="text-text-muted mb-1">{{ t("settings.mcp.status") }}</dt>
              <dd
                data-testid="mcp-state"
                :class="
                  mcpStatus?.state === 'running'
                    ? 'text-success'
                    : mcpStatus?.state === 'error'
                      ? 'text-error'
                      : mcpStatus?.state === 'not_found'
                        ? 'text-warning'
                        : 'text-text-secondary'
                "
              >
                {{ mcpStateLabel }}
                <span
                  v-if="mcpStatus?.version"
                  class="ms-2 font-mono text-text-muted"
                  data-testid="mcp-version"
                >{{ mcpStatus.version }}</span>
              </dd>
            </div>
            <div v-if="isHttp">
              <dt class="text-text-muted mb-1">{{ t("settings.mcp.endpoint") }}</dt>
              <dd class="font-mono break-all" data-testid="mcp-endpoint">{{ mcpEndpoint }}</dd>
            </div>
          </dl>
          <div v-if="mcpActionError || mcpStatus?.error">
            <p class="text-xs text-text-muted mb-1">{{ t("settings.mcp.error") }}</p>
            <p class="text-xs text-error break-words" data-testid="mcp-error">
              {{ mcpActionError || mcpStatus?.error }}
            </p>
          </div>
          <div v-if="!isHttp" class="space-y-2 rounded-md bg-bg-primary border border-border p-3">
            <p class="text-xs text-text-muted">{{ t("settings.mcp.stdioHint") }}</p>
            <pre class="text-xs text-text-secondary overflow-auto select-text" data-testid="mcp-stdio-command">{{ mcpStdioCommand }}</pre>
          </div>
        </div>

        <!-- Tools -->
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3" data-testid="mcp-tools-card">
          <h3 class="text-sm font-medium text-text-primary">{{ t("settings.mcp.tools") }}</h3>
          <p v-if="mcpToolsError" class="text-xs text-error" data-testid="mcp-tools-error">
            {{ t("settings.mcp.toolsError") }}
          </p>
          <ul v-else class="space-y-2" data-testid="mcp-tools">
            <li v-for="tool in mcpTools" :key="tool.name">
              <p class="text-xs font-mono text-text-primary">{{ tool.name }}</p>
              <p class="text-xs text-text-muted">{{ tool.description }}</p>
            </li>
          </ul>
        </div>

        <!-- Client configuration -->
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3" data-testid="mcp-config-card">
          <div class="flex items-center justify-between gap-2">
            <h3 class="text-sm font-medium text-text-primary">{{ t("settings.mcp.clientConfig") }}</h3>
            <button
              type="button"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors"
              data-testid="mcp-copy"
              @click="copyMcpConfig"
            >
              <Copy class="w-3.5 h-3.5" />
              {{ mcpCopied ? t("settings.mcp.copied") : t("settings.mcp.copy") }}
            </button>
          </div>
          <pre
            ref="mcpConfigBlock"
            class="p-3 rounded-md bg-bg-primary border border-border text-xs text-text-secondary overflow-auto select-text"
            data-testid="mcp-client-config"
          >{{ mcpClientConfig }}</pre>
        </div>

        <div
          v-if="isHttp"
          class="p-4 rounded-lg bg-warning/10 border border-warning/30 text-xs text-warning"
          data-testid="mcp-security-note"
        >
          {{ t("settings.mcp.securityNote") }}
        </div>
      </section>
        </section>

        <section v-show="section === 'updates'" class="space-y-8">
      <!-- Updates -->
      <section class="space-y-3">
        <div class="flex items-center gap-2">
          <RefreshCw class="w-4 h-4 text-accent" />
          <h2 class="text-sm font-semibold text-text-primary uppercase tracking-wide">{{ t("update.settingsTitle") }}</h2>
        </div>
        <div class="p-4 rounded-lg bg-bg-secondary border border-border space-y-3">
          <div class="flex items-center justify-between gap-4">
            <div class="min-w-0">
              <p class="text-sm font-medium text-text-primary">{{ t("update.current", { version: updateStore.currentVersion }) }}</p>
              <p v-if="updateStatus" class="text-xs text-text-secondary" data-testid="update-status">{{ updateStatus }}</p>
              <p class="text-xs text-text-muted mt-1">{{ t("update.settingsDesc") }}</p>
            </div>
            <button
              v-if="updateStore.available && updateStore.phase === 'idle'"
              class="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-accent text-white text-xs font-medium hover:bg-accent-hover transition-colors shrink-0"
              data-testid="update-install"
              @click="updateStore.install()"
            >
              {{ updateStore.available.mode === "download" ? t("update.open") : t("update.install") }}
            </button>
            <button
              class="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-bg-tertiary text-text-secondary text-xs font-medium hover:bg-bg-hover transition-colors disabled:opacity-50 shrink-0"
              :disabled="updateStore.checking"
              data-testid="update-check"
              @click="updateStore.check(true)"
            >
              <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': updateStore.checking }" />
              {{ updateStore.checking ? t("update.checking") : t("update.check") }}
            </button>
          </div>
          <div v-if="updateStore.phase !== 'idle'" class="space-y-2">
            <div class="h-1.5 w-full bg-bg-tertiary rounded-full overflow-hidden">
              <div class="h-full rounded-full bg-accent transition-all duration-300" :style="{ width: `${updateStore.progress ?? 5}%` }" />
            </div>
            <button
              v-if="updateStore.phase === 'ready'"
              class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-accent text-white text-xs font-medium hover:bg-accent-hover transition-colors"
              @click="updateStore.restart()"
            >
              {{ t("update.restartNow") }}
            </button>
          </div>
        </div>
      </section>
        </section>
      </div>
    </div>
  </div>
</template>
