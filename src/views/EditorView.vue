<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, type CSSProperties } from "vue";
import { useI18n } from "vue-i18n";
import { lastDirectory, rememberPath } from "../utils/lastDir";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  FileText,
  Info,
  Loader2,
  Maximize,
  Pause,
  Play,
  Plus,
  Save,
  Scissors,
  Trash2,
  Video,
  Volume2,
  VolumeX,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-vue-next";
import { apiInvoke, isTauri } from "../api/client";
import { apiListen } from "../api/events";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { open, save as saveDialog } from "../utils/dialog";
import { useEditorStore, type EditorCue, type EditorStream } from "../stores/editorStore";
import { useToastStore } from "../stores/toastStore";
import { useAppStore } from "../stores/appStore";
import { openPath } from "../utils/openExternal";
import { SHORTCUTS, bindingFromEvent, resolveBindings } from "../utils/shortcuts";
import WaveformTimeline from "../components/editor/WaveformTimeline.vue";
import Timeline from "../components/editor/Timeline.vue";
import SubtitleTable from "../components/editor/SubtitleTable.vue";
import GlossaryDialog from "../components/editor/GlossaryDialog.vue";
import CueInspector from "../components/editor/CueInspector.vue";
import EditorToolbar from "../components/editor/EditorToolbar.vue";
import CleanDialog from "../components/editor/CleanDialog.vue";
import SyncDialog from "../components/editor/SyncDialog.vue";
import TranslateView from "./TranslateView.vue";
import TranscribeView from "./TranscribeView.vue";
import MuxDialog from "../components/editor/MuxDialog.vue";
import MediaInfoDialog from "../components/editor/MediaInfoDialog.vue";
import ContextMenu from "../components/ContextMenu.vue";
import SubtitleTrackPanel from "../components/editor/SubtitleTrackPanel.vue";
import { useFileDrop } from "../composables/useFileDrop";
import type { MuxStartPayload } from "../components/editor/mux";

const { t } = useI18n();
const editor = useEditorStore();
const toast = useToastStore();
const appStore = useAppStore();

const video = ref<HTMLVideoElement | null>(null);
const videoSrc = ref("");
const previewTried = ref(false);
const videoError = ref<string | null>(null);
const offsetMs = ref(0);
const showOverlay = ref(true);
const overlayTrackMenuOpen = ref(false);
const controlsVisible = ref(true);
let controlsHideTimer: ReturnType<typeof setTimeout> | null = null;
let appLeaveTimer: ReturnType<typeof setTimeout> | null = null;
const audioTrack = ref<number | null>(null);
const selectedSubtitle = ref("none");
const subtitleLanguage = ref<string | null>(null);
const detectedSidecarPath = ref<string | null>(null);
const subtitleMeta = reactive({
  language: "und",
  name: "",
  default: false,
  forced: false,
  hearingImpaired: false,
  visualImpaired: false,
  commentary: false,
  originalLanguage: false,
  textDescriptions: false,
});
function onSubtitleMetaChange(key: keyof typeof subtitleMeta, value: string | boolean): void {
  (subtitleMeta as Record<string, string | boolean>)[key] = value;
}

watch(subtitleLanguage, (value) => {
  subtitleMeta.language = value || "und";
}, { immediate: true });
const subtitleLoading = ref(false);
const selectedRows = ref<Set<string>>(new Set());
const selectionAnchor = ref<string | null>(null);
const rowMenu = ref<{ x: number; y: number } | null>(null);
const volume = ref(1);
const muted = ref(false);
const playbackRate = ref(1);
const videoHeight = ref(420);
const theater = ref(false);
const layoutMode = ref<"timeline" | "classic">("timeline");
const timelineTool = ref<"select" | "razor">("select");
const snapping = ref(true);
const timelineViewport = ref<{ startMs: number; endMs: number } | null>(null);
let shuttleRate = 1;
let reverseStepMs = 1000;
const openMenu = ref<"subtitles" | "audio" | "view" | null>(null);
const modal = ref<"translate" | "transcribe" | "clean" | "sync" | "glossary" | null>(null);
const rightWidth = ref(38);
const tableHeight = ref(300);
const workspace = ref<HTMLElement | null>(null);
const panels = reactive({
  video: true,
  waveform: true,
  sync: true,
  chapters: true,
  markers: true,
});
const mediaInfoOpen = ref(false);
const collapsed = reactive({ sync: false, chapters: false });
const videoMenu = ref<{ x: number; y: number } | null>(null);

const cleanHits = ref<
  Array<{
    index: number;
    startMs: number;
    endMs: number;
    text: string;
    rule: string;
    selected: boolean;
    replacement: string;
  }>
>([]);
const cleanBusy = ref(false);
const syncBusy = ref(false);
const syncResult = ref<SyncCheckResponse | null>(null);
const syncError = ref<string | null>(null);
// Advanced merge dialog state
const muxDialogOpen = ref(false);
const muxRunning = ref(false);
const muxPaused = ref(false);
const muxJobId = ref<string | null>(null);
const muxProgress = ref(0);
const muxMessage = ref("");
const muxError = ref<string | null>(null);
const muxOutput = ref("");
const muxPending = ref<MuxStartPayload | null>(null);
let idleStartTimer: ReturnType<typeof setTimeout> | null = null;
const muxResultOutput = ref<string | null>(null);
const muxResultSize = ref<number | null>(null);
const muxDefaultOutput = ref("");
let unlistenMuxProgress: UnlistenFn | null = null;
let unlistenMuxComplete: UnlistenFn | null = null;
const loadWarnings = ref<string[]>([]);
let warningRequest = 0;
let raf = 0;
let rightDragging = false;
let tableDragging = false;
let tableStartY = 0;
let videoStartHeight = 0;

interface SyncCheckResponse {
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

function warningLabel(warning: string): string {
  const prefix = "Decoded from ";
  if (warning.startsWith(prefix)) {
    return t("editor.warningEncoding", { encoding: warning.slice(prefix.length) });
  }
  if (warning === "The file starts with a byte-order mark") return t("editor.warningBom");
  if (warning === "Windows line endings were normalised") return t("editor.warningCrlf");
  return warning;
}

watch(
  () => editor.subtitlePath,
  async (path) => {
    const request = ++warningRequest;
    if (!path) {
      loadWarnings.value = [];
      return;
    }
    try {
      const loaded = await apiInvoke<{ warnings?: string[] }>("editor_load_subtitle", {
        path,
      });
      if (request === warningRequest) loadWarnings.value = loaded?.warnings ?? [];
    } catch {
      if (request === warningRequest) loadWarnings.value = [];
    }
  }
);

function languageFromPath(path: string | null | undefined): string | null {
  if (!path) return null;
  const extracted = path.match(/extracted-.*-(\d+)\.(?:srt|ass|ssa|vtt)$/i);
  if (extracted) {
    const stream = editor.media.streams.find((entry) => entry.index === Number(extracted[1]));
    if (stream?.language) return stream.language;
  }
  const lower = path.toLowerCase();
  const match = lower.match(/\.(ar|ara|en|eng|fa|per|fr|fre|de|ger|es|spa|it|ita|pt|por|tr|tur|ru|rus|ja|jpn|ko|kor|zh|chi|hi|hin|ur|urd)\./);
  if (match) return match[1];
  const token = lower.match(/(?:^|[._\-\s])(arabic|english|persian|french|german|spanish|italian|portuguese|turkish|russian|japanese|korean|chinese|hindi|urdu|ar|ara|en|eng|fa|per|fr|fre|de|ger|es|spa|it|ita|pt|por|tr|tur|ru|rus|ja|jpn|ko|kor|zh|chi|hi|hin|ur|urd)(?=[._\-\s]|$)/);
  if (token) {
    const words: Record<string, string> = { arabic: "ara", english: "eng", persian: "per", french: "fre", german: "ger", spanish: "spa", italian: "ita", portuguese: "por", turkish: "tur", russian: "rus", japanese: "jpn", korean: "kor", chinese: "chi", hindi: "hin", urdu: "urd" };
    return words[token[1]] ?? token[1];
  }
  return null;
}

function inferLanguageFromCues(): string | null {
  const sample = editor.cues.slice(0, 40).map((cue) => cue.text).join(" ");
  if (!sample.trim()) return null;
  if (/[\u0600-\u06FF]/.test(sample)) return "ara";
  if (/[\u0590-\u05FF]/.test(sample)) return "heb";
  if (/[\u4E00-\u9FFF]/.test(sample)) return "chi";
  if (/[\u3040-\u30FF]/.test(sample)) return "jpn";
  if (/[\uAC00-\uD7AF]/.test(sample)) return "kor";
  if (/[\u0400-\u04FF]/.test(sample)) return "rus";
  return "eng";
}

function languageLabel(code: string | null | undefined, fallback?: string | null): string {
  const raw = (code ?? "").toLowerCase();
  const keys: Record<string, string> = {
    ar: "arabic", ara: "arabic",
    en: "english", eng: "english",
    fa: "persian", per: "persian",
    fr: "french", fre: "french",
    de: "german", ger: "german",
    es: "spanish", spa: "spanish",
    it: "italian", ita: "italian",
    pt: "portuguese", por: "portuguese",
    tr: "turkish", tur: "turkish",
    ru: "russian", rus: "russian",
    ja: "japanese", jpn: "japanese",
    ko: "korean", kor: "korean",
    zh: "chinese", chi: "chinese",
    hi: "hindi", hin: "hindi",
    ur: "urdu", urd: "urdu",
  };
  if (keys[raw]) return t(`languages.${keys[raw]}`);
  return fallback || t("editor.subtitleFile");
}

const videoLabel = computed(() => {
  if (!editor.videoPath) return "";
  return editor.videoPath.split(/[\\/]/).pop() ?? "";
});

function languageKey(code: string | null | undefined): string {
  const raw = (code ?? "").toLowerCase();
  const aliases: Record<string, string> = { ara: "ar", eng: "en", per: "fa", fre: "fr", ger: "de", spa: "es", ita: "it", por: "pt", tur: "tr", rus: "ru", jpn: "ja", kor: "ko", chi: "zh", hin: "hi", urd: "ur" };
  return aliases[raw] ?? raw;
}

const subtitleChoices = computed(() => {
  const choices: Array<{ value: string; label: string }> = [
    { value: "none", label: t("editor.noSubtitleTrack") },
  ];
  if (editor.subtitlePath) {
    choices.push({ value: "file", label: languageLabel(subtitleLanguage.value) });
  } else if (detectedSidecarPath.value) {
    const name = detectedSidecarPath.value.split(/[\\/]/).pop() ?? detectedSidecarPath.value;
    const lang = languageLabel(languageFromPath(detectedSidecarPath.value), t("editor.subtitleFile"));
    choices.push({ value: "sidecar", label: `${lang} · ${name}` });
  }
  const seen = new Set<string>();
  if (subtitleLanguage.value) seen.add(languageKey(subtitleLanguage.value));
  for (const stream of subtitleStreams.value) {
    const key = languageKey(stream.language || stream.title || `#${stream.index}`);
    if (seen.has(key)) continue;
    seen.add(key);
    choices.push({
      value: `stream:${stream.index}`,
      label: languageLabel(stream.language, stream.title),
    });
  }
  return choices;
});

const audioStreams = computed(() =>
  editor.media.streams.filter((stream) => stream.kind === "audio")
);

const subtitleStreams = computed(() =>
  editor.media.streams.filter((stream) => stream.kind === "subtitle")
);

const canRenderVideo = computed(() => editor.media.videoSafe !== false);

const videoFrameStyle = computed(() => (theater.value ? {} : { height: `${videoHeight.value}px` }));

function isArabicText(text: string): boolean {
  return /[\u0600-\u06ff]/.test(text);
}

function stripSubtitleMarkup(text: string): string {
  return text
    .replace(/\{[^}]*\}/g, "")
    .replace(/<[^>]+>/g, "")
    .replace(/\\N/gi, "\n")
    .replace(/\\n/gi, "\n")
    .trim();
}

const activeText = computed(() =>
  editor.activeCue ? stripSubtitleMarkup(editor.activeCue.text) : ""
);

function assAlign(text: string): number {
  const match = text.match(/\\an([1-9])/i);
  return match ? Number(match[1]) : 2;
}

const overlayStyle = computed(() => {
  const align = assAlign(editor.activeCue?.text ?? "");
  const vertical = align >= 7 ? "flex-start" : align >= 4 && align <= 6 ? "center" : "flex-end";
  return {
    alignItems: vertical,
    justifyContent: "center",
  };
});

const overlayTextStyle = computed<CSSProperties>(() => {
  const align = assAlign(editor.activeCue?.text ?? "");
  const textAlign: CSSProperties["textAlign"] =
    align === 1 || align === 4 || align === 7
      ? "left"
      : align === 3 || align === 6 || align === 9
        ? "right"
        : "center";
  return { textAlign, maxWidth: "92%" };
});


function displayText(cue: EditorCue): string {
  return stripSubtitleMarkup(cue.text);
}

function timeLabel(ms: number): string {
  const total = Math.max(0, Math.round(ms));
  const h = Math.floor(total / 3_600_000);
  const m = Math.floor((total % 3_600_000) / 60_000);
  const s = Math.floor((total % 60_000) / 1000);
  const millis = total % 1000;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}.${String(millis).padStart(3, "0")}`;
}

function shortTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}

function parseTime(value: string): number | null {
  const text = value.trim().replace(",", ".");
  if (!text) return null;
  const parts = text.split(":");
  if (parts.length > 3 || parts.some((part) => part === "")) return null;
  let millis = 0;
  if (parts.length === 3) {
    const [h, m, s] = parts;
    if ([h, m, s].some((part) => !/^\d+(\.\d+)?$/.test(part))) return null;
    millis = Math.round((Number(h) * 3600 + Number(m) * 60 + Number(s)) * 1000);
  } else if (parts.length === 2) {
    const [m, s] = parts;
    if (!/^\d+(\.\d+)?$/.test(m) || !/^\d+(\.\d+)?$/.test(s)) return null;
    millis = Math.round((Number(m) * 60 + Number(s)) * 1000);
  } else {
    if (!/^\d+(\.\d+)?$/.test(text)) return null;
    millis = Math.round(Number(text) * 1000);
  }
  return Number.isFinite(millis) ? Math.max(0, millis) : null;
}

function beforeUnload(event: BeforeUnloadEvent): void {
  if (!editor.dirty) return;
  event.preventDefault();
  event.returnValue = "";
}

async function openVideo(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    defaultPath: lastDirectory(),
    title: t("editor.openVideo"),
    filters: [
      {
        name: t("editor.videoFiles"),
        extensions: ["mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts"],
      },
    ],
  });
  if (typeof path !== "string") return;
  rememberPath(path);
  await loadVideo(path);
}

async function loadVideo(path: string): Promise<void> {
  if (editor.videoPath && editor.videoPath !== path && editor.dirty) {
    const proceed = window.confirm(t("editor.confirmReplaceVideo"));
    if (!proceed) return;
  }
  await editor.openVideo(path);
  if (editor.error) return;
  detectedSidecarPath.value = null;
  if (editor.subtitlePath) {
    detectedSidecarPath.value = editor.subtitlePath;
    editor.clearSubtitles();
    subtitleLanguage.value = null;
    selectedSubtitle.value = "none";
  }
  panels.video = true;
  videoError.value = null;
  previewTried.value = false;
  videoSrc.value = isTauri() ? convertFileSrc(editor.previewPath || editor.videoPath || path) : path;
  selectedSubtitle.value = editor.subtitlePath ? "file" : "none";
  subtitleLanguage.value = languageFromPath(editor.subtitlePath) ?? inferLanguageFromCues();
  await nextTick();
  video.value?.load();
  if (video.value && editor.currentMs > 0) video.value.currentTime = editor.currentMs / 1000;
  audioTrack.value = audioStreams.value.length ? 0 : null;
  await editor.loadWaveform();
  bindVideo();
  await restoreDraftIfAny(path);
}

async function openSubtitle(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    defaultPath: lastDirectory(),
    title: t("editor.openSubtitle"),
    filters: [
      { name: t("editor.subtitleFiles"), extensions: ["srt", "ass", "ssa", "vtt"] },
    ],
  });
  if (typeof path !== "string") return;
  rememberPath(path);
  await editor.openSubtitle(path);
  subtitleLanguage.value = languageFromPath(path) ?? inferLanguageFromCues();
  selectedRows.value = new Set();
  selectionAnchor.value = null;
  selectedSubtitle.value = "file";
  if (!editor.videoPath) panels.video = false;
}

async function saveCurrent(forceDialog = false): Promise<string | null> {
  let target = editor.subtitlePath;
  if (!target || forceDialog) {
    target = await saveDialog({
      title: t("editor.saveSubtitle"),
      defaultPath: editor.subtitlePath ?? "subtitle.srt",
      filters: [
        { name: t("editor.subtitleFiles"), extensions: ["srt", "ass", "ssa", "vtt"] },
      ],
    });
    if (!target) return null;
  }
  const result = await editor.save(target ?? undefined);
  if (result) toast.success(t("editor.saved"), result.path);
  return result?.path ?? null;
}

function seek(ms: number): void {
  const target = Math.max(0, Math.min(ms, editor.durationMs || ms));
  editor.setCurrent(target);
  if (video.value) video.value.currentTime = target / 1000;
}

function togglePlay(): void {
  const el = video.value;
  if (!el) return;
  if (el.paused) void el.play();
  else el.pause();
}

function onScrub(event: Event): void {
  seek(Number((event.target as HTMLInputElement).value));
}

function onTimeUpdate(event: Event): void {
  const el = event.target as HTMLVideoElement;
  editor.setCurrent(el.currentTime * 1000);
}

function applyVolume(): void {
  if (!video.value) return;
  video.value.volume = Math.min(1, Math.max(0, volume.value));
  video.value.muted = muted.value;
  video.value.playbackRate = playbackRate.value;
}

function onVolume(event: Event): void {
  volume.value = Number((event.target as HTMLInputElement).value);
  if (volume.value > 0) muted.value = false;
  applyVolume();
}

function toggleMute(): void {
  muted.value = !muted.value;
  applyVolume();
}

function applyVolumeStep(delta: number): void {
  volume.value = Math.max(0, Math.min(1, volume.value + delta));
  if (volume.value > 0) muted.value = false;
  applyVolume();
}

function clearControlsTimers(): void {
  if (controlsHideTimer) {
    clearTimeout(controlsHideTimer);
    controlsHideTimer = null;
  }
}

function armControlsHide(): void {
  clearControlsTimers();
  if (!theater.value) {
    controlsVisible.value = true;
    return;
  }
  if (video.value && !video.value.paused) {
    controlsHideTimer = setTimeout(() => {
      controlsVisible.value = false;
    }, 2500);
  } else {
    controlsVisible.value = true;
  }
}

function wakeControls(): void {
  controlsVisible.value = true;
  armControlsHide();
}

function onVideoPointerMove(): void {
  if (theater.value) wakeControls();
}

function onAppMouseLeave(): void {
  if (!theater.value) return;
  if (appLeaveTimer) clearTimeout(appLeaveTimer);
  appLeaveTimer = setTimeout(() => {
    controlsVisible.value = false;
  }, 3000);
}

function onAppMouseMove(): void {
  if (!theater.value) return;
  if (appLeaveTimer) {
    clearTimeout(appLeaveTimer);
    appLeaveTimer = null;
  }
  wakeControls();
}

function toggleFullscreen(): void {
  // Use an in-app theater shell instead of WebKit's native fullscreen: on
  // WebKitGTK the native transition can leave a black video surface.
  if (!editor.videoPath) return;
  theater.value = !theater.value;
  overlayTrackMenuOpen.value = false;
  if (theater.value) wakeControls();
  else {
    clearControlsTimers();
    controlsVisible.value = true;
  }
}

async function chooseOverlayTrack(value: string): Promise<void> {
  overlayTrackMenuOpen.value = false;
  if (value === "off") {
    showOverlay.value = false;
    return;
  }
  showOverlay.value = true;
  if (value === "file") return;
  await changeSubtitle(value);
}

function openVideoContextMenu(event: MouseEvent): void {
  videoMenu.value = { x: event.clientX, y: event.clientY };
}

const videoMenuItems = computed(() => [
  { id: "play", label: video.value && !video.value.paused ? t("editor.pause") : t("editor.play") },
  { id: "mute", label: muted.value ? t("editor.unmute") : t("editor.mute") },
  { id: "overlay", label: t("editor.overlayHint") },
  { id: "info", label: t("editor.mediaInfo") },
  { id: "external", label: t("editor.openExternalPlayer"), disabled: !editor.videoPath },
  { id: "fullscreen", label: t("editor.fullscreen") },
]);

function selectVideoMenu(id: string): void {
  if (id === "play") togglePlay();
  else if (id === "mute") toggleMute();
  else if (id === "overlay") showOverlay.value = !showOverlay.value;
  else if (id === "info") mediaInfoOpen.value = true;
  else if (id === "external") void openInPlayer();
  else if (id === "fullscreen") toggleFullscreen();
}

function commitTime(cue: EditorCue, edge: "start" | "end", event: Event): void {
  const input = event.target as HTMLInputElement;
  const parsed = parseTime(input.value);
  if (parsed === null) {
    input.value = timeLabel(edge === "start" ? cue.startMs : cue.endMs);
    return;
  }
  editor.editCue(cue.id, edge === "start" ? { startMs: parsed } : { endMs: parsed });
  const current = editor.cues.find((entry) => entry.id === cue.id);
  input.value = timeLabel(
    current ? (edge === "start" ? current.startMs : current.endMs) : parsed
  );
}

function commitText(cue: EditorCue, event: Event): void {
  const value = (event.target as HTMLTextAreaElement).value.replace(/\r?\n/g, "\\N");
  editor.editCue(cue.id, { text: value });
}

function addCue(): void {
  editor.addCue(editor.currentMs);
}

function selectedCueIds(): string[] {
  return [...selectedRows.value].filter((id) => editor.cues.some((cue) => cue.id === id));
}

function onRowMouseDown(event: MouseEvent): void {
  if (event.shiftKey) {
    event.preventDefault();
    window.getSelection()?.removeAllRanges();
  }
}

function onRowClick(cue: EditorCue, event: MouseEvent): void {
  if (event.shiftKey) {
    window.getSelection()?.removeAllRanges();
  }
  if (event.shiftKey && selectionAnchor.value) {
    const ids = editor.cues.map((entry) => entry.id);
    const from = ids.indexOf(selectionAnchor.value);
    const to = ids.indexOf(cue.id);
    if (from >= 0 && to >= 0) {
      const start = Math.min(from, to);
      const end = Math.max(from, to);
      selectedRows.value = new Set(ids.slice(start, end + 1));
    }
  } else {
    selectedRows.value = new Set([cue.id]);
    selectionAnchor.value = cue.id;
  }
  editor.select(cue.id);
  rowMenu.value = null;
}

function openRowMenu(event: MouseEvent, cue: EditorCue): void {
  event.preventDefault();
  if (!selectedRows.value.has(cue.id)) {
    selectedRows.value = new Set([cue.id]);
    selectionAnchor.value = cue.id;
  }
  editor.select(cue.id);
  rowMenu.value = {
    x: Math.min(event.clientX, window.innerWidth - 230),
    y: Math.min(event.clientY, window.innerHeight - 260),
  };
}

function deleteSelected(): void {
  const ids = selectedCueIds();
  if (!ids.length && editor.selectedId) ids.push(editor.selectedId);
  editor.deleteCues(ids);
  selectedRows.value = new Set();
  selectionAnchor.value = null;
  rowMenu.value = null;
}

function shiftSelected(ms: number): void {
  const ids = selectedCueIds();
  if (ids.length) editor.shiftCues(ids, ms);
  rowMenu.value = null;
}

function setSelectedEdge(edge: "start" | "end"): void {
  const ids = selectedCueIds();
  if (ids.length) editor.setCuesEdgeFromPlayhead(ids, edge);
  rowMenu.value = null;
}

function deleteAction(): void {
  if (!selectedRows.value.size && editor.removeMarkerNear(editor.currentMs, 500)) return;
  deleteSelected();
}

function selectAllRows(): void {
  selectedRows.value = new Set(editor.cues.map((cue) => cue.id));
  selectionAnchor.value = editor.cues[0]?.id ?? null;
  rowMenu.value = null;
}

function applyOffset(): void {
  const value = Number(offsetMs.value);
  if (!Number.isFinite(value) || value === 0) return;
  editor.offset(Math.round(value));
  offsetMs.value = 0;
}

function nudge(ms: number): void {
  editor.offset(ms);
}

function setFromPlayhead(edge: "start" | "end"): void {
  if (editor.selectedId) editor.setCueFromPlayhead(editor.selectedId, edge);
}

function fitZoom(): void {
  editor.fitZoom();
}

async function openInPlayer(): Promise<void> {
  if (!editor.videoPath) return;
  try {
    await openPath(editor.videoPath);
  } catch (e) {
    toast.error(t("editor.videoUnsupported"), e instanceof Error ? e.message : String(e));
  }
}

async function onVideoError(): Promise<void> {
  if (previewTried.value || !editor.videoPath) return;
  previewTried.value = true;
  videoError.value = t("editor.preparingPreview");
  const preview = await editor.preparePreview(true);
  if (!preview) {
    videoError.value = editor.error || t("editor.videoUnsupported");
    return;
  }
  videoSrc.value = isTauri() ? convertFileSrc(preview) : preview;
  videoError.value = null;
  await nextTick();
  video.value?.load();
}

function onMetadata(): void {
  if (!video.value) return;
  if (Number.isFinite(video.value.duration)) {
    editor.durationMs = Math.max(editor.durationMs, video.value.duration * 1000);
  }
  applyVolume();
}

function updateClock(): void {
  if (!video.value) return;
  editor.setCurrent(video.value.currentTime * 1000);
  if (!video.value.paused) raf = requestAnimationFrame(updateClock);
}

function onPlay(): void {
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(updateClock);
  armControlsHide();
}

function onPause(): void {
  cancelAnimationFrame(raf);
  updateClock();
  clearControlsTimers();
  controlsVisible.value = true;
}

function bindVideo(): void {
  if (video.value) {
    editor.setCurrent(video.value.currentTime * 1000);
    applyVolume();
  }
}

async function extractTrack(stream: EditorStream): Promise<void> {
  if (!editor.videoPath) return;
  subtitleLoading.value = true;
  try {
    const path = await apiInvoke<string>("editor_extract_subtitle", {
      video: editor.videoPath,
      streamIndex: stream.index,
      language: stream.language ?? null,
    });
    await editor.openSubtitle(path);
    subtitleLanguage.value = stream.language ?? null;
    selectedRows.value = new Set();
    selectionAnchor.value = null;
    selectedSubtitle.value = "file";
    toast.success(t("editor.extracted"), path);
  } catch (e) {
    selectedSubtitle.value = editor.subtitlePath ? "file" : "none";
    toast.error(t("editor.extractFailed"), e instanceof Error ? e.message : String(e));
  } finally {
    subtitleLoading.value = false;
  }
}

async function changeSubtitle(value: string): Promise<void> {
  if (value === "none") {
    editor.clearSubtitles();
    subtitleLanguage.value = null;
    selectedSubtitle.value = "none";
    return;
  }
  if (value === "sidecar" && detectedSidecarPath.value) {
    await editor.openSubtitle(detectedSidecarPath.value);
    subtitleLanguage.value = languageFromPath(detectedSidecarPath.value) ?? inferLanguageFromCues();
    selectedSubtitle.value = "file";
    return;
  }
  if (value === "file") return;
  const stream = subtitleStreams.value.find((entry) => `stream:${entry.index}` === value);
  if (stream) await extractTrack(stream);
}

async function onSubtitleChoice(event: Event): Promise<void> {
  const value = (event.target as HTMLSelectElement).value;
  if (value === "none") {
    editor.clearSubtitles();
    subtitleLanguage.value = null;
    selectedSubtitle.value = "none";
    return;
  }
  if (value === "file") return;
  const stream = subtitleStreams.value.find((entry) => `stream:${entry.index}` === value);
  if (stream) await extractTrack(stream);
}

async function chooseAudio(value: number | null): Promise<void> {
  audioTrack.value = value;
  await editor.loadWaveform(undefined, value ?? undefined);
}

function onAudioChoice(event: Event): void {
  const raw = (event.target as HTMLSelectElement).value;
  void chooseAudio(raw === "" ? null : Number(raw));
}

function openPanel(menu: "subtitles" | "audio" | "view"): void {
  openMenu.value = openMenu.value === menu ? null : menu;
}

async function openTranslate(): Promise<void> {
  openMenu.value = null;
  // If the editor already has a video but no sidecar, use its first embedded
  // subtitle track instead of making the user pick the same file again.
  if (!editor.subtitlePath && editor.videoPath && subtitleStreams.value.length) {
    await extractTrack(subtitleStreams.value[0]);
  }
  // Translate reads the saved document; flush editor edits first so it does
  // not translate a stale copy while the table shows newer cues.
  if (editor.subtitlePath && editor.dirty) {
    try {
      await editor.save();
    } catch (e) {
      toast.error(t("editor.translateSaveFailed"), e instanceof Error ? e.message : String(e));
      return;
    }
  }
  modal.value = "translate";
}

async function onTranscribed(output: string): Promise<void> {
  await onTranslated(output, "editor.transcriptionLoaded");
}

async function onTranslated(output: string, successKey = "editor.translationLoaded"): Promise<void> {
  if (!output) return;
  try {
    await editor.openSubtitle(output);
    await nextTick();
    subtitleLanguage.value = languageFromPath(output);
    selectedRows.value = new Set();
    selectionAnchor.value = null;
    selectedSubtitle.value = "file";
    modal.value = null;
    toast.success(t(successKey), output);
  } catch (e) {
    toast.error(t("editor.translationLoadFailed"), e instanceof Error ? e.message : String(e));
  }
}

function openTranscribe(): void {
  openMenu.value = null;
  if (editor.videoPath) appStore.pendingTranscribeFile = editor.videoPath;
  modal.value = "transcribe";
}

function closeModal(): void {
  if (cleanBusy.value || syncBusy.value) return;
  modal.value = null;
  syncResult.value = null;
  syncError.value = null;
}

function addChapter(): void {
  editor.addChapter(editor.currentMs, Math.min(editor.durationMs || editor.currentMs + 5000, editor.currentMs + 5000));
}

function commitChapterTime(
  chapter: { id: string; timeMs: number; endMs: number },
  edge: "start" | "end",
  event: Event
): void {
  const parsed = parseTime((event.target as HTMLInputElement).value);
  if (parsed === null) return;
  editor.updateChapter(
    chapter.id,
    edge === "start" ? { timeMs: parsed } : { endMs: parsed }
  );
}

function applyChapterTemplate(kind: "episode" | "movie"): void {
  const total = editor.durationMs;
  if (!total) {
    toast.info(t("editor.chapterNeedsVideo"));
    return;
  }
  if (editor.chapters.length && !window.confirm(t("editor.chapterReplaceConfirm"))) return;
  let ranges: Array<{ title: string; timeMs: number; endMs: number }>;
  if (kind === "episode") {
    const intro = Math.min(total, 60_000);
    const opening = Math.min(total, 120_000);
    const ending = Math.max(opening, total - 90_000);
    ranges = [
      { title: t("editor.chapterIntro"), timeMs: 0, endMs: intro },
      { title: t("editor.chapterOpening"), timeMs: intro, endMs: opening },
      { title: t("editor.chapterEpisode"), timeMs: opening, endMs: ending },
      { title: t("editor.chapterEnding"), timeMs: ending, endMs: total },
    ];
  } else {
    const intro = Math.min(total, 120_000);
    const credits = Math.max(intro, total - 120_000);
    const names = Math.max(credits, total - 60_000);
    ranges = [
      { title: t("editor.chapterIntro"), timeMs: 0, endMs: intro },
      { title: t("editor.chapterMovie"), timeMs: intro, endMs: credits },
      { title: t("editor.chapterCredits"), timeMs: credits, endMs: names },
      { title: t("editor.chapterPostCredits"), timeMs: names, endMs: total },
    ];
  }
  editor.replaceChapters(ranges);
  toast.success(t("editor.chapterTemplateApplied"));
}

function startRightResize(event: PointerEvent): void {
  rightDragging = true;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function moveRightResize(event: PointerEvent): void {
  if (!rightDragging || !workspace.value) return;
  const rect = workspace.value.getBoundingClientRect();
  const pct = ((rect.right - event.clientX) / rect.width) * 100;
  rightWidth.value = Math.max(20, Math.min(70, Math.round(pct)));
}

function endRightResize(event: PointerEvent): void {
  rightDragging = false;
  const el = event.currentTarget as HTMLElement;
  if (el.hasPointerCapture(event.pointerId)) el.releasePointerCapture(event.pointerId);
}

function startTableResize(event: PointerEvent): void {
  tableDragging = true;
  tableStartY = event.clientY;
  videoStartHeight = videoHeight.value;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function moveTableResize(event: PointerEvent): void {
  if (!tableDragging) return;
  const delta = event.clientY - tableStartY;
  // This divider owns only the video height. The subtitle table keeps its
  // own height, especially in the timeline workspace.
  videoHeight.value = Math.max(150, Math.min(720, videoStartHeight + delta));
}

function endTableResize(event: PointerEvent): void {
  tableDragging = false;
  const el = event.currentTarget as HTMLElement;
  if (el.hasPointerCapture(event.pointerId)) el.releasePointerCapture(event.pointerId);
}

function openSync(): void {
  openMenu.value = null;
  modal.value = "sync";
  syncResult.value = null;
  syncError.value = null;
  void nextTick(runSync);
}

async function openClean(): Promise<void> {
  openMenu.value = null;
  modal.value = "clean";
  cleanHits.value = [];
  cleanBusy.value = true;
  try {
    const hits = await apiInvoke<
      Array<{ index: number; startMs: number; endMs: number; text: string; rule: string }>
    >("editor_clean_preview", {
      cues: editor.cues.map((cue) => ({
        startMs: cue.startMs,
        endMs: cue.endMs,
        text: cue.text,
        comment: cue.comment,
      })),
      options: {
        patterns: appStore.config?.clean_patterns ?? [],
        disabled_rules: appStore.config?.clean_disabled_rules ?? [],
      },
    });
    cleanHits.value = hits.map((hit) => ({
      ...hit,
      selected: true,
      replacement: hit.text,
    }));
  } catch (e) {
    toast.error(t("editor.cleanFailed"), e instanceof Error ? e.message : String(e));
    modal.value = null;
  } finally {
    cleanBusy.value = false;
  }
}

function selectAllClean(value: boolean): void {
  cleanHits.value.forEach((hit) => (hit.selected = value));
}

function setCleanSelected(index: number, selected: boolean): void {
  const hit = cleanHits.value.find((entry) => entry.index === index);
  if (hit) hit.selected = selected;
}

function setCleanReplacement(index: number, replacement: string): void {
  const hit = cleanHits.value.find((entry) => entry.index === index);
  if (hit) hit.replacement = replacement;
}

function setPanel(key: keyof typeof panels, value: boolean): void {
  panels[key] = value;
}

function applyClean(): void {
  const selected = cleanHits.value
    .filter((hit) => hit.selected)
    .sort((a, b) => b.index - a.index);
  const edits: Array<{ id: string; text: string | null }> = [];
  for (const hit of selected) {
    const cue = editor.cues[hit.index];
    if (!cue) continue;
    const replacement = hit.replacement.trim();
    edits.push({ id: cue.id, text: replacement || null });
  }
  if (edits.length) editor.applyCleanEdits(edits);
  if (selected.length) toast.success(t("editor.cleanApplied"), String(selected.length));
  cleanHits.value = [];
  modal.value = null;
}

async function runSync(): Promise<void> {
  if (!editor.videoPath) {
    syncError.value = t("editor.syncNeedsFile");
    return;
  }
  if (editor.dirty || !editor.subtitlePath) {
    const saved = await saveCurrent(false);
    if (!saved) {
      syncError.value = t("editor.syncNeedsFile");
      return;
    }
  }
  syncBusy.value = true;
  syncError.value = null;
  syncResult.value = null;
  try {
    syncResult.value = await apiInvoke<SyncCheckResponse>("check_subtitle_sync", {
      request: {
        subtitle: editor.subtitlePath,
        video: editor.videoPath,
        deep: true,
        model: null,
      },
    });
  } catch (e) {
    // A missing Whisper model should not make Auto Sync useless: the shallow
    // check can still spot duration and frame-rate problems.
    const message = e instanceof Error ? e.message : String(e);
    try {
      syncResult.value = await apiInvoke<SyncCheckResponse>("check_subtitle_sync", {
        request: {
          subtitle: editor.subtitlePath,
          video: editor.videoPath,
          deep: false,
          model: null,
        },
      });
      syncError.value = `${t("editor.deepUnavailable")} ${message}`;
    } catch (inner) {
      syncError.value = inner instanceof Error ? inner.message : String(inner);
    }
  } finally {
    syncBusy.value = false;
  }
}

function syncShift(): number | null {
  return (
    syncResult.value?.deep?.suggested_shift_ms ??
    syncResult.value?.check.suggested_shift_ms ??
    null
  );
}

function syncFps(): { from: number; to: number } | null {
  return (
    syncResult.value?.deep?.suggested_fix ??
    syncResult.value?.check.suggested_fix ??
    null
  );
}

function applySync(): void {
  const fps = syncFps();
  const shift = syncShift();
  editor.retimeAndOffset(fps?.from ?? null, fps?.to ?? null, shift ?? 0);
  toast.success(t("editor.syncApplied"));
  modal.value = null;
  syncResult.value = null;
}

async function muxSubtitle(): Promise<void> {
  if (!editor.videoPath || !editor.cues.length) return;
  if (editor.dirty || !editor.subtitlePath) {
    const saved = await saveCurrent(false);
    if (!saved) return;
  }
  muxDefaultOutput.value = editor.videoPath.replace(/\.[^.]+$/, ".muxed.mkv");
  muxProgress.value = 0;
  muxMessage.value = "";
  muxError.value = null;
  muxOutput.value = "";
  muxResultOutput.value = null;
  muxResultSize.value = null;
  muxDialogOpen.value = true;
}

function clearIdleWatcher(): void {
  if (idleStartTimer) {
    clearInterval(idleStartTimer as unknown as ReturnType<typeof setInterval>);
    idleStartTimer = null;
  }
  window.removeEventListener("pointermove", wakeIdleWatcher);
  window.removeEventListener("keydown", wakeIdleWatcher);
  window.removeEventListener("pointerdown", wakeIdleWatcher);
}

async function checkSystemIdle(): Promise<void> {
  if (!muxPending.value) return;
  try {
    const idleSeconds = await apiInvoke<number>("system_idle_seconds");
    if (idleSeconds >= 120 && muxPending.value) {
      const pending = muxPending.value;
      clearIdleWatcher();
      muxPending.value = null;
      await launchMux(pending);
    }
  } catch {
    // Keep polling; the fallback command may be temporarily unavailable.
  }
}

function wakeIdleWatcher(): void {
  void checkSystemIdle();
}

function armIdleWatcher(): void {
  if (idleStartTimer) clearTimeout(idleStartTimer);
  void checkSystemIdle();
  idleStartTimer = setInterval(() => void checkSystemIdle(), 5000) as unknown as ReturnType<typeof setTimeout>;
}

async function startMux(payload: MuxStartPayload): Promise<void> {
  if (!editor.videoPath || !editor.subtitlePath) return;
  if (payload.idleMode) {
    muxPending.value = payload;
    muxRunning.value = true;
    muxPaused.value = false;
    muxProgress.value = 0;
    muxMessage.value = t("editor.muxWaitingIdle");
    muxError.value = null;
    window.addEventListener("pointermove", wakeIdleWatcher);
    window.addEventListener("keydown", wakeIdleWatcher);
    window.addEventListener("pointerdown", wakeIdleWatcher);
    armIdleWatcher();
    return;
  }
  await launchMux(payload);
}

async function launchMux(payload: MuxStartPayload): Promise<void> {
  muxPending.value = null;
  if (!editor.videoPath || !editor.subtitlePath) return;
  if (payload.metadataOnly) {
    muxRunning.value = true;
    muxError.value = null;
    try {
      await apiInvoke<string>("apply_mux_metadata", {
        videoPath: editor.videoPath,
        tracks: payload.tracks,
      });
      muxResultOutput.value = editor.videoPath;
      muxResultSize.value = editor.media.sizeBytes ?? null;
      muxDialogOpen.value = false;
      toast.success(t("editor.muxMetadataApplied"));
    } catch (e) {
      muxError.value = e instanceof Error ? e.message : String(e);
      toast.error(t("editor.muxMetadataFailed"), muxError.value ?? "");
    } finally {
      muxRunning.value = false;
    }
    return;
  }
  muxRunning.value = true;
  muxPaused.value = payload.startPaused;
  muxProgress.value = 0;
  muxError.value = null;
  muxMessage.value = t("editor.muxRunning");
  muxOutput.value = payload.outputPath;
  muxResultOutput.value = null;
  muxResultSize.value = null;
  try {
    const jobId = await apiInvoke<string>("mux_video_advanced", {
      request: {
        videoPath: editor.videoPath,
        subtitlePath: editor.subtitlePath,
        outputPath: payload.outputPath,
        language: subtitleLanguage.value ?? null,
        durationMs: editor.durationMs,
        videoStream: payload.videoStream,
        keepAttachments: payload.keepAttachments,
        splitMinutes: payload.splitMinutes,
        startPaused: payload.startPaused,
        tracks: payload.tracks.map((track) =>
          track.source === "current" ? { ...track, ...subtitleMeta } : track
        ),
        compress: payload.compress,
        chapters: editor.chapters.map((chapter) => ({
          startMs: chapter.timeMs,
          endMs: chapter.endMs,
          title: chapter.title,
        })),
      },
    });
    muxJobId.value = jobId;
  } catch (e) {
    muxRunning.value = false;
    muxError.value = e instanceof Error ? e.message : String(e);
  }
}

async function togglePauseMux(): Promise<void> {
  if (!muxJobId.value || muxPending.value) return;
  try {
    const command = muxPaused.value ? "resume_job" : "pause_job";
    await apiInvoke(command, { request: { job_id: muxJobId.value } });
    muxPaused.value = !muxPaused.value;
    muxMessage.value = t(muxPaused.value ? "editor.muxPaused" : "editor.muxRunning");
  } catch (e) {
    muxError.value = e instanceof Error ? e.message : String(e);
  }
}

async function cancelMux(): Promise<void> {
  if (muxPending.value) {
    clearIdleWatcher();
    muxPending.value = null;
    muxRunning.value = false;
    muxMessage.value = t("editor.muxCancelled");
    return;
  }
  if (!muxJobId.value) return;
  try {
    await apiInvoke("cancel_job", { request: { job_id: muxJobId.value } });
    muxMessage.value = t("editor.muxCancelling");
  } catch (e) {
    muxError.value = e instanceof Error ? e.message : String(e);
  }
}

function splitAtPlayhead(): void {
  const target = editor.selectedCue ?? editor.activeCue;
  if (!target) return;
  editor.splitCue(target.id, editor.currentMs);
}

function rippleSelected(): void {
  const ids = selectedCueIds();
  if (!ids.length && editor.selectedId) ids.push(editor.selectedId);
  if (!ids.length) return;
  editor.rippleDelete(ids);
  selectedRows.value = new Set();
  selectionAnchor.value = null;
  rowMenu.value = null;
}

function addMarkerAtPlayhead(): void {
  editor.addMarker(editor.currentMs);
}

function jumpMarker(direction: -1 | 1): void {
  const markers = [...editor.markers].sort((a, b) => a.timeMs - b.timeMs);
  const target =
    direction < 0
      ? [...markers].reverse().find((marker) => marker.timeMs < editor.currentMs)
      : markers.find((marker) => marker.timeMs > editor.currentMs);
  if (target) seek(target.timeMs);
}

function stepCue(direction: -1 | 1): void {
  const sorted = [...editor.cues].sort(
    (a, b) => a.startMs - b.startMs || a.endMs - b.endMs
  );
  if (!sorted.length) return;
  const selectedIndex = editor.selectedId
    ? sorted.findIndex((cue) => cue.id === editor.selectedId)
    : -1;
  let target: EditorCue | undefined;
  if (selectedIndex >= 0) {
    target = sorted[selectedIndex + direction];
  } else if (direction < 0) {
    target = [...sorted].reverse().find((cue) => cue.startMs < editor.currentMs);
  } else {
    target = sorted.find((cue) => cue.startMs > editor.currentMs);
  }
  if (!target) return;
  editor.select(target.id);
  const leadIn = appStore.config?.editor_seek_lead_ms ?? 500;
  seek(Math.max(0, target.startMs - leadIn));
}

function pauseShuttle(): void {
  shuttleRate = 1;
  reverseStepMs = 1000;
  video.value?.pause();
}

function shuttleForward(): void {
  const el = video.value;
  if (!el) return;
  reverseStepMs = 1000;
  if (el.paused) {
    shuttleRate = 1;
    void el.play();
  } else {
    shuttleRate = shuttleRate >= 4 ? 1 : shuttleRate * 2;
  }
  playbackRate.value = shuttleRate;
  applyVolume();
}

function shuttleBackward(): void {
  const el = video.value;
  if (!el) return;
  el.pause();
  shuttleRate = 1;
  const step = reverseStepMs;
  reverseStepMs = reverseStepMs >= 4000 ? 1000 : reverseStepMs * 2;
  seek(editor.currentMs - step);
}

function onTimelineZoom(value: number): void {
  editor.zoom = Math.max(0.1, Math.min(editor.maxZoom, value));
}

function onTimelineViewport(payload: { startMs: number; endMs: number }): void {
  timelineViewport.value = payload;
}

function zoomToSelection(): void {
  const cue = editor.selectedCue;
  if (!cue) return;
  const span = Math.max(500, cue.endMs - cue.startMs);
  const visibleSpan = timelineViewport.value
    ? Math.max(1000, timelineViewport.value.endMs - timelineViewport.value.startMs)
    : (900 / Math.max(0.1, editor.zoom)) * 1000;
  editor.zoom = Math.max(
    0.1,
    Math.min(editor.maxZoom, editor.zoom * (visibleSpan / span))
  );
}

const actionByBinding = computed(() => {
  const bindings = resolveBindings(appStore.config?.shortcuts ?? {});
  const map = new Map<string, string>();
  for (const definition of SHORTCUTS) {
    const binding = bindings.get(definition.id);
    if (binding && !map.has(binding)) map.set(binding, definition.id);
  }
  return map;
});

const ACTIONS: Record<string, () => void> = {
  "editor.save": () => {
    void saveCurrent();
  },
  "editor.undo": () => editor.undo(),
  "editor.redo": () => editor.redo(),
  "editor.redoAlt": () => editor.redo(),
  "editor.delete": deleteAction,
  "editor.rippleDelete": rippleSelected,
  "editor.addCue": addCue,
  "editor.nudgeBack": () => {
    if (editor.selectedId) editor.shiftCues([editor.selectedId], -100);
  },
  "editor.nudgeForward": () => {
    if (editor.selectedId) editor.shiftCues([editor.selectedId], 100);
  },
  "editor.setStartAtPlayhead": () => setFromPlayhead("start"),
  "editor.setEndAtPlayhead": () => setFromPlayhead("end"),
  "editor.mergeWithNext": () => {
    if (editor.selectedId) editor.mergeWithNext(editor.selectedId);
  },
  "editor.prevCue": () => stepCue(-1),
  "editor.nextCue": () => stepCue(1),
  "timeline.select": () => {
    timelineTool.value = "select";
  },
  "timeline.razor": () => {
    timelineTool.value = "razor";
  },
  "timeline.snapping": () => {
    snapping.value = !snapping.value;
  },
  "timeline.splitAtPlayhead": splitAtPlayhead,
  "timeline.addMarker": addMarkerAtPlayhead,
  "timeline.prevMarker": () => jumpMarker(-1),
  "timeline.nextMarker": () => jumpMarker(1),
  "timeline.zoomFit": fitZoom,
  "timeline.zoomIn": () => {
    editor.zoom = Math.min(editor.maxZoom, editor.zoom * 1.5);
  },
  "timeline.zoomOut": () => {
    editor.zoom = Math.max(0.1, editor.zoom / 1.5);
  },
  "video.playPause": togglePlay,
  "video.shuttleBack": shuttleBackward,
  "video.shuttleStop": pauseShuttle,
  "video.shuttleForward": shuttleForward,
  "video.seekBack": () => {
    if (video.value) seek(Math.max(0, editor.currentMs - 10000));
  },
  "video.seekForward": () => {
    if (video.value) seek(Math.min(editor.durationMs, editor.currentMs + 10000));
  },
  "video.seekBackFar": () => {
    if (video.value) seek(Math.max(0, editor.currentMs - 30000));
  },
  "video.seekForwardFar": () => {
    if (video.value) seek(Math.min(editor.durationMs, editor.currentMs + 30000));
  },
  "video.volumeUp": () => applyVolumeStep(0.05),
  "video.volumeDown": () => applyVolumeStep(-0.05),
  "video.toggleOverlay": () => {
    showOverlay.value = !showOverlay.value;
  },
  "general.openSettings": () => appStore.navigate("settings"),
};

function onKeydown(event: KeyboardEvent): void {
  const target = event.target as HTMLElement | null;
  const typing =
    target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.isContentEditable);
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
    event.preventDefault();
    void saveCurrent();
    return;
  }
  if (event.key === "Escape" && theater.value) {
    theater.value = false;
    return;
  }
  if (event.key === "Escape" && modal.value && !cleanBusy.value && !syncBusy.value) {
    closeModal();
    return;
  }
  if (!modal.value && (event.ctrlKey || event.metaKey) && !event.altKey) {
    const key = event.key.toLowerCase();
    if (key === "z" && !event.shiftKey) {
      event.preventDefault();
      editor.undo();
      return;
    }
    if ((key === "z" && event.shiftKey) || key === "y") {
      event.preventDefault();
      editor.redo();
      return;
    }
  }
  const binding = bindingFromEvent(event);
  const action = binding ? actionByBinding.value.get(binding) : undefined;
  // Undo/redo must work even while focus is inside a cue textarea/input:
  // otherwise the browser does a local input undo and the editor history
  // (which owns move/resize/markers too) never sees the shortcut.
  if (!modal.value && action && (
    action === "editor.undo" ||
    action === "editor.redo" ||
    action === "editor.redoAlt"
  )) {
    event.preventDefault();
    ACTIONS[action]?.();
    return;
  }
  if (typing || modal.value) return;
  if (!action) return;
  event.preventDefault();
  ACTIONS[action]?.();
}

function loadUiState(): void {
  try {
    const raw = localStorage.getItem("subforge.editor.ui");
    if (!raw) return;
    const state = JSON.parse(raw) as {
      rightWidth?: number;
      tableHeight?: number;
      videoHeight?: number;
      layoutMode?: "timeline" | "classic";
      panels?: Partial<typeof panels>;
    };
    if (typeof state.rightWidth === "number") rightWidth.value = Math.max(20, Math.min(70, state.rightWidth));
    if (typeof state.tableHeight === "number") tableHeight.value = Math.max(130, Math.min(700, state.tableHeight));
    if (typeof state.videoHeight === "number") videoHeight.value = Math.max(150, Math.min(720, state.videoHeight));
    if (state.layoutMode === "classic" || state.layoutMode === "timeline") layoutMode.value = state.layoutMode;
    if (state.panels) Object.assign(panels, state.panels);
  } catch {
    // A corrupt preference must never block the editor.
  }
}

function saveUiState(): void {
  try {
    localStorage.setItem(
      "subforge.editor.ui",
      JSON.stringify({ rightWidth: rightWidth.value, tableHeight: tableHeight.value, videoHeight: videoHeight.value, layoutMode: layoutMode.value, panels })
    );
  } catch {
    // Storage is optional.
  }
}

const DRAFTS_KEY = "subforge.editor.drafts";
let draftTimer: ReturnType<typeof setTimeout> | null = null;

interface EditorDraft {
  subtitlePath: string | null;
  cues: EditorCue[];
  updatedAt: number;
}

function readDrafts(): Record<string, EditorDraft> {
  try {
    const raw = localStorage.getItem(DRAFTS_KEY);
    return raw ? (JSON.parse(raw) as Record<string, EditorDraft>) : {};
  } catch {
    return {};
  }
}

function persistDraft(): void {
  if (!editor.videoPath || !editor.subtitlePath || !editor.dirty) return;
  try {
    const drafts = readDrafts();
    drafts[editor.videoPath] = {
      subtitlePath: editor.subtitlePath,
      cues: JSON.parse(JSON.stringify(editor.cues)) as EditorCue[],
      updatedAt: Date.now(),
    };
    const entries = Object.entries(drafts)
      .sort((a, b) => b[1].updatedAt - a[1].updatedAt)
      .slice(0, 10);
    localStorage.setItem(DRAFTS_KEY, JSON.stringify(Object.fromEntries(entries)));
  } catch {
    // Draft autosave is best-effort.
  }
}

function scheduleDraftSave(): void {
  if (draftTimer) clearTimeout(draftTimer);
  draftTimer = setTimeout(persistDraft, 500);
}

async function restoreDraftIfAny(videoPath: string): Promise<void> {
  const draft = readDrafts()[videoPath];
  if (!draft || !Array.isArray(draft.cues) || !draft.cues.length) return;
  const when = new Date(draft.updatedAt).toLocaleString();
  if (!window.confirm(t("editor.restoreDraftConfirm", { time: when }))) return;
  if (draft.subtitlePath && !editor.subtitlePath) {
    await editor.openSubtitle(draft.subtitlePath).catch(() => undefined);
  }
  editor.replaceCues(draft.cues);
  subtitleLanguage.value = languageFromPath(editor.subtitlePath) ?? inferLanguageFromCues();
  toast.success(t("editor.draftRestored"));
}

watch(
  () => [editor.videoPath, editor.subtitlePath, editor.cues] as const,
  () => scheduleDraftSave(),
  { deep: true }
);

const VIDEO_EXTS = ["mkv", "mp4", "m4v", "mov", "webm", "avi", "ts", "m2ts"];
const SUBTITLE_EXTS = ["srt", "ass", "ssa", "vtt"];

function fileExt(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? "";
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
}

async function openDroppedSubtitle(path: string): Promise<void> {
  await editor.openSubtitle(path);
  rememberPath(path);
  detectedSidecarPath.value = null;
  subtitleLanguage.value = languageFromPath(path) ?? inferLanguageFromCues();
  selectedSubtitle.value = "file";
  selectedRows.value = new Set();
  selectionAnchor.value = null;
  toast.success(t("editor.subtitleLoaded"), path);
}

const { dragging: dropDragging } = useFileDrop({
  onDrop: (paths) => {
    void (async () => {
      for (const path of paths) {
        const ext = fileExt(path);
        if (VIDEO_EXTS.includes(ext)) {
          await loadVideo(path);
        } else if (SUBTITLE_EXTS.includes(ext)) {
          if (!editor.videoPath) {
            toast.info(t("editor.dropVideoFirst"));
            continue;
          }
          await openDroppedSubtitle(path);
        }
      }
    })();
  },
});

onMounted(async () => {
  loadUiState();
  window.addEventListener("keydown", onKeydown, true);
  window.addEventListener("beforeunload", beforeUnload);
  window.addEventListener("beforeunload", persistDraft);
  document.addEventListener("mouseleave", onAppMouseLeave);
  window.addEventListener("mousemove", onAppMouseMove);
  if (isTauri()) {
  try {
    unlistenMuxProgress = await apiListen<{ job_id: string; progress: number; message?: string }>(
      "job-progress",
      ({ job_id, progress, message }) => {
        if (job_id !== muxJobId.value) return;
        muxProgress.value = Math.max(0, Math.min(100, progress));
        if (message) muxMessage.value = message;
      }
    );
    unlistenMuxComplete = await apiListen<{
      job_id: string;
      status: string;
      message?: string;
      details?: string | null;
      output_path?: string;
      output_size?: number | null;
    }>("job-completed", ({ job_id, status, message, output_path, output_size }) => {
      if (job_id !== muxJobId.value) return;
      muxRunning.value = false;
      muxPaused.value = false;
      muxJobId.value = null;
      if (status === "completed") {
        muxProgress.value = 100;
        muxResultOutput.value = output_path ?? muxOutput.value;
        muxResultSize.value = output_size ?? null;
        toast.success(t("editor.muxComplete"), output_path ?? muxOutput.value);
      } else if (status === "cancelled") {
        muxMessage.value = t("editor.muxCancelled");
        muxError.value = null;
      } else {
        muxError.value = message || t("editor.muxFailed");
        toast.error(t("editor.muxFailed"), message ?? "");
      }
    });
  } catch {
    // Browser/no event channel: the dialog still works, completion is reported by invoke errors.
  }
  }
  const pendingVideo = appStore.pendingEditorVideo;
  const pendingSubtitle = appStore.pendingEditorSubtitle;
  appStore.pendingEditorVideo = null;
  appStore.pendingEditorSubtitle = null;
  if (pendingVideo) {
    await loadVideo(pendingVideo);
    if (pendingSubtitle && editor.subtitlePath !== pendingSubtitle) {
      try {
        await editor.openSubtitle(pendingSubtitle);
        subtitleLanguage.value = languageFromPath(pendingSubtitle) ?? inferLanguageFromCues();
        selectedSubtitle.value = "file";
        selectedRows.value = new Set();
      } catch {
        // The video is already open; the sidecar failure is shown by openVideo.
      }
    }
    return;
  }
  if (pendingSubtitle) {
    try {
      await editor.openSubtitle(pendingSubtitle);
      subtitleLanguage.value = languageFromPath(pendingSubtitle) ?? inferLanguageFromCues();
      selectedSubtitle.value = "file";
    } catch {
      // Leave the empty editor usable.
    }
    return;
  }
  if (editor.videoPath) {
    videoSrc.value = isTauri()
      ? convertFileSrc(editor.previewPath || editor.videoPath)
      : editor.videoPath;
    selectedSubtitle.value = editor.subtitlePath ? "file" : "none";
    subtitleLanguage.value = languageFromPath(editor.subtitlePath) ?? inferLanguageFromCues();
    audioTrack.value = audioStreams.value.length ? 0 : null;
    await nextTick();
    video.value?.load();
    if (video.value && editor.currentMs > 0) video.value.currentTime = editor.currentMs / 1000;
    bindVideo();
  } else if (editor.cues.length) {
    panels.video = false;
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown, true);
  window.removeEventListener("beforeunload", beforeUnload);
  window.removeEventListener("beforeunload", persistDraft);
  if (draftTimer) clearTimeout(draftTimer);
  persistDraft();
  document.removeEventListener("mouseleave", onAppMouseLeave);
  window.removeEventListener("mousemove", onAppMouseMove);
  clearControlsTimers();
  if (appLeaveTimer) clearTimeout(appLeaveTimer);
  clearIdleWatcher();
  unlistenMuxProgress?.();
  unlistenMuxComplete?.();
  cancelAnimationFrame(raf);
  saveUiState();
});

watch([volume, muted, playbackRate], applyVolume);
watch([rightWidth, tableHeight, videoHeight, layoutMode, panels], saveUiState, { deep: true });

watch(
  () => [editor.videoPath, editor.cues.length],
  () => {
    if (!editor.videoPath && editor.cues.length) panels.video = false;
  }
);

watch(
  () => panels.video,
  async (visible) => {
    if (!visible) return;
    await nextTick();
    video.value?.load();
    if (video.value && editor.currentMs > 0) video.value.currentTime = editor.currentMs / 1000;
    bindVideo();
  }
);
</script>

<template>
  <div v-if="dropDragging" class="pointer-events-none fixed inset-0 z-[120] flex items-center justify-center bg-accent/15 backdrop-blur-sm">
    <div class="rounded-xl border-2 border-dashed border-accent bg-bg-secondary/95 px-6 py-4 text-sm font-medium text-text-primary shadow-2xl">
      {{ t("editor.dropHint") }}
    </div>
  </div>
  <div class="flex h-full flex-col overflow-hidden">
    <div v-if="!isTauri()" class="m-6 rounded-lg border border-warning/40 bg-warning/10 p-4 text-sm text-text-primary">
      {{ t("editor.desktopOnly") }}
    </div>

    <template v-else>
      <EditorToolbar
        :can-save="Boolean(editor.subtitlePath || editor.cues.length)"
        :can-undo="editor.canUndo"
        :can-redo="editor.canRedo"
        :can-add-cue="Boolean(editor.videoPath || editor.cues.length)"
        :has-selection="Boolean(editor.selectedId)"
        :can-merge="Boolean(editor.videoPath && editor.cues.length)"
        :open-menu="openMenu"
        :panels="panels"
        :layout-mode="layoutMode"
        :tool="timelineTool"
        :snapping="snapping"
        :can-split="Boolean(editor.selectedCue || editor.activeCue)"
        :can-ripple-delete="Boolean(editor.selectedId || selectedRows.size)"
        :overrides="appStore.config?.shortcuts ?? {}"
        @open-video="openVideo"
        @open-subtitle="openSubtitle"
        @save="saveCurrent()"
        @undo="editor.undo"
        @redo="editor.redo"
        @add-cue="addCue"
        @delete-selected="deleteSelected"
        @set-from-playhead="setFromPlayhead"
        @open-panel="openPanel"
        @close-menu="openMenu = null"
        @open-sync="openSync"
        @open-clean="openClean"
        @open-glossary="openMenu = null; modal = 'glossary'"
        @open-translate="openTranslate"
        @open-transcribe="openTranscribe"
        @update:panel="setPanel"
        @update:layout-mode="(mode) => (layoutMode = mode)"
        @mux="muxSubtitle"
        @update:tool="(tool) => (timelineTool = tool)"
        @toggle-snapping="snapping = !snapping"
        @split-at-playhead="splitAtPlayhead"
        @ripple-delete="rippleSelected"
        @add-marker="addMarkerAtPlayhead"
        @open-media-info="mediaInfoOpen = true"
      />

      <div v-if="editor.error" class="flex items-center gap-2 border-b border-error/30 bg-error/10 px-4 py-2 text-xs text-error">
        <AlertTriangle class="h-4 w-4 shrink-0" />
        <span class="min-w-0 flex-1">{{ editor.error }}</span>
      </div>

      <div
        v-if="loadWarnings.length"
        data-testid="editor-load-warnings"
        class="flex items-start gap-2 border-b border-accent/30 bg-accent/10 px-4 py-2 text-xs text-text-secondary"
      >
        <Info class="mt-0.5 h-4 w-4 shrink-0 text-accent" />
        <div class="min-w-0 flex-1 select-text">
          <p class="font-medium text-text-primary">
            {{ t("editor.loadWarnings", { count: loadWarnings.length }) }}
          </p>
          <ul class="mt-1 list-disc space-y-0.5 ps-4">
            <li v-for="(warning, index) in loadWarnings" :key="index">
              {{ warningLabel(warning) }}
            </li>
          </ul>
        </div>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto p-4">
        <div
          v-if="!editor.videoPath && !editor.cues.length"
          class="flex min-h-[360px] flex-col items-center justify-center rounded-xl border border-dashed border-border bg-bg-secondary p-8 text-center"
        >
          <Video class="mb-3 h-10 w-10 text-accent" />
          <h2 class="text-lg font-semibold text-text-primary">{{ t("editor.emptyTitle") }}</h2>
          <p class="mt-1 max-w-md text-sm text-text-secondary">{{ t("editor.emptyHint") }}</p>
          <div class="mt-4 flex gap-2">
            <button class="editor-primary" @click="openVideo">
              <Video class="h-4 w-4" /> {{ t("editor.openVideo") }}
            </button>
            <button class="editor-secondary" @click="openSubtitle">
              <FileText class="h-4 w-4" /> {{ t("editor.openSubtitle") }}
            </button>
          </div>
        </div>

        <div
          v-else
          ref="workspace"
          class="editor-workspace grid grid-cols-1 gap-3"
          :style="{ gridTemplateColumns: `minmax(0, 1fr) 6px minmax(220px, ${rightWidth}%)` }"
        >
          <section class="min-w-0 space-y-3">
            <!-- Video (hideable and resizable) -->
            <div
              v-if="panels.video"
              class="video-shell"
              :class="{ 'theater-shell': theater, 'controls-hidden': theater && !controlsVisible }"
              @pointermove="onVideoPointerMove"

            >
            <div
              class="video-frame relative overflow-hidden rounded-lg border border-border bg-black"
              :style="videoFrameStyle"
              @contextmenu.prevent.stop="openVideoContextMenu"
            >
              <video
                v-if="videoSrc && canRenderVideo"
                ref="video"
                :src="videoSrc"
                class="h-full w-full bg-black object-contain"
                preload="metadata"
                @click="togglePlay"
                @loadedmetadata="onMetadata"
                @timeupdate="onTimeUpdate"
                @play="onPlay"
                @pause="onPause"
                @error="onVideoError"
              />
              <div v-else class="flex aspect-video flex-col items-center justify-center gap-2 p-4 text-center text-sm text-text-muted">
                <template v-if="videoSrc && !canRenderVideo">
                  <AlertTriangle class="h-6 w-6 text-warning" />
                  <p class="max-w-md text-warning">{{ t("editor.videoUnsafe") }}</p>
                  <button class="editor-secondary" @click="openInPlayer">
                    {{ t("editor.openExternalPlayer") }}
                  </button>
                </template>
                <template v-else>{{ t("editor.noVideo") }}</template>
              </div>
              <div
                v-if="showOverlay && activeText"
                class="pointer-events-none absolute inset-0 flex px-6 py-6"
                :style="overlayStyle"
              >
                <p
                  class="subtitle-overlay whitespace-pre-line text-lg font-medium leading-snug text-white [text-shadow:0_2px_4px_rgba(0,0,0,0.9)]"
                  :dir="isArabicText(editor.activeCue?.text ?? '') ? 'rtl' : 'auto'"
                  :style="overlayTextStyle"
                >
                  {{ activeText }}
                </p>
              </div>
              <div v-if="videoError" class="absolute inset-x-0 bottom-0 flex flex-wrap items-center gap-2 bg-black/80 px-3 py-2 text-xs text-warning">
                <span class="min-w-0 flex-1">{{ videoError }}</span>
                <button class="rounded border border-warning/50 px-2 py-1 text-warning hover:bg-warning/10" @click="openInPlayer">
                  {{ t("editor.openExternalPlayer") }}
                </button>
              </div>
            </div>

            <!-- Logical controls live directly below the picture. -->
            <div class="video-controls relative mt-2 flex flex-wrap items-center gap-1.5 rounded-lg border border-border bg-bg-secondary px-2 py-1.5">
              <button class="editor-tool !h-7 !px-1.5" :title="video && !video.paused ? t('editor.pause') : t('editor.play')" @click="togglePlay">
                <Pause v-if="video && !video.paused" class="h-4 w-4" />
                <Play v-else class="h-4 w-4" />
              </button>
              <button class="editor-tool !h-7 !px-1" :title="t('editor.skipBack')" @click="seek(editor.currentMs - 10000)">
                <ChevronLeft class="h-4 w-4" /><span class="text-[10px]">10</span>
              </button>
              <span class="tabular-nums text-[11px] text-text-muted" dir="ltr">
                {{ shortTime(editor.currentMs) }} / {{ shortTime(editor.durationMs) }}
              </span>
              <button class="editor-tool !h-7 !px-1" :title="t('editor.skipForward')" @click="seek(editor.currentMs + 10000)">
                <span class="text-[10px]">10</span><ChevronRight class="h-4 w-4" />
              </button>
              <input
                class="editor-scrub min-w-16 flex-1"
                type="range"
                min="0"
                :max="Math.max(1, editor.durationMs)"
                :value="editor.currentMs"
                dir="ltr"
                @input="onScrub"
              />
              <div class="relative inline-flex">
                <button
                  class="editor-tool !h-7 !rounded-e-none !px-1.5"
                  :class="showOverlay ? 'bg-accent text-white shadow-sm' : 'bg-bg-primary text-text-muted'"
                  :title="t('editor.overlayHint')"
                  :aria-pressed="showOverlay"
                  @click="showOverlay = !showOverlay"
                >
                  <b>T</b>
                </button>
                <button
                  class="editor-tool !h-7 !rounded-s-none !border-s !border-border !px-1"
                  :class="showOverlay ? 'bg-accent text-white shadow-sm' : 'bg-bg-primary text-text-muted'"
                  :title="t('editor.overlayHint')"
                  :aria-label="t('editor.overlayHint')"
                  :aria-expanded="overlayTrackMenuOpen"
                  @click.stop="overlayTrackMenuOpen = !overlayTrackMenuOpen"
                >
                  <ChevronDown class="h-3.5 w-3.5" />
                </button>
                <div v-if="overlayTrackMenuOpen" class="editor-menu bottom-full end-0 mb-1 w-52">
                  <button class="editor-menu-item" @click="chooseOverlayTrack('off')">
                    {{ t("editor.noSubtitleTrack") }}
                  </button>
                  <button
                    v-for="choice in subtitleChoices.filter((item) => item.value !== 'none')"
                    :key="choice.value"
                    class="editor-menu-item"
                    @click="chooseOverlayTrack(choice.value)"
                  >
                    {{ choice.label }}
                  </button>
                </div>
              </div>
              <button class="editor-tool !h-7 !px-1.5" :title="muted ? t('editor.unmute') : t('editor.mute')" @click="toggleMute">
                <VolumeX v-if="muted || volume === 0" class="h-4 w-4" />
                <Volume2 v-else class="h-4 w-4" />
              </button>
              <input
                class="editor-volume w-16"
                type="range"
                min="0"
                max="1"
                step="0.05"
                :value="muted ? 0 : volume"
                :title="t('editor.volume')"
                @input="onVolume"
              />
              <select v-model.number="playbackRate" class="editor-select !h-7" :title="t('editor.speed')" @change="applyVolume">
                <option :value="0.5">0.5×</option>
                <option :value="0.75">0.75×</option>
                <option :value="1">1×</option>
                <option :value="1.25">1.25×</option>
                <option :value="1.5">1.5×</option>
                <option :value="2">2×</option>
              </select>
              <button class="editor-tool !h-7 !px-1.5" :title="t('editor.fullscreen')" @click="toggleFullscreen">
                <Maximize class="h-4 w-4" />
              </button>
            </div>
            <div v-if="!canRenderVideo && !theater" class="px-1 text-[11px] text-warning">
              {{ t("editor.videoUnsafeShort") }}
            </div>
            </div>

            <!-- Resizer between picture area and subtitle table. -->
            <div
              class="editor-row-resizer"
              :title="t('editor.videoResizeHint')"
              @pointerdown="startTableResize"
              @pointermove="moveTableResize"
              @pointerup="endTableResize"
              @pointercancel="endTableResize"
            />

            <!-- Classic subtitle table -->
            <div v-if="layoutMode === 'classic'" class="overflow-hidden rounded-lg border border-border bg-bg-secondary">
              <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2">
                <div class="flex min-w-0 items-center gap-2">
                  <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.subtitleTable") }}</h2>
                  <span v-if="selectedRows.size > 1" class="rounded bg-accent/20 px-1.5 py-0.5 text-[10px] text-accent">{{ selectedRows.size }} {{ t("editor.selectedRows") }}</span>
                  <Loader2 v-if="subtitleLoading" class="h-3.5 w-3.5 animate-spin text-text-muted" />
                </div>
                <div class="flex min-w-0 items-center gap-1.5">
                  <span class="text-[11px] text-text-muted">{{ t("editor.language") }}</span>
                  <select
                    v-model="selectedSubtitle"
                    class="editor-select max-w-[230px] border-accent/50"
                    :title="t('editor.subtitleTrackHint')"
                    @change="onSubtitleChoice"
                  >
                    <option
                      v-for="choice in subtitleChoices"
                      :key="choice.value"
                      :value="choice.value"
                    >
                      {{ choice.label }}
                    </option>
                  </select>
                  <button class="editor-tool" :disabled="!editor.subtitlePath && !editor.cues.length" @click="saveCurrent(true)">
                    <Save class="h-3.5 w-3.5" />
                    <span class="hidden sm:inline">{{ t("editor.saveAs") }}</span>
                  </button>
                </div>
              </div>
              <div class="editor-table-wrap overflow-auto" :style="{ height: `${tableHeight}px` }">
                <table class="w-full table-fixed border-collapse text-xs">
                  <thead class="sticky top-0 z-10 bg-bg-tertiary text-[11px] text-text-muted">
                    <tr>
                      <th class="w-12 px-2 py-1.5 text-start">#</th>
                      <th class="w-32 px-1 py-1.5 text-start">{{ t("editor.start") }}</th>
                      <th class="w-32 px-1 py-1.5 text-start">{{ t("editor.end") }}</th>
                      <th class="w-16 px-1 py-1.5 text-start">{{ t("editor.duration") }}</th>
                      <th class="px-2 py-1.5 text-start">{{ t("editor.text") }}</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr
                      v-for="(cue, index) in editor.cues"
                      :key="cue.id"
                      :class="[
                        'border-t border-border/60 align-top',
                        selectedRows.has(cue.id)
                          ? 'bg-accent/15'
                          : cue.id === editor.selectedId
                            ? 'bg-accent/10'
                            : 'hover:bg-bg-hover',
                      ]"
                      @mousedown="onRowMouseDown"
                      @click="onRowClick(cue, $event)"
                      @contextmenu.prevent="openRowMenu($event, cue)"
                    >
                      <td class="px-2 py-1 text-text-muted">{{ index + 1 }}</td>
                      <td class="px-1 py-1">
                        <input class="editor-time" :value="timeLabel(cue.startMs)" dir="ltr" @click.stop @change="commitTime(cue, 'start', $event)" />
                      </td>
                      <td class="px-1 py-1">
                        <input class="editor-time" :value="timeLabel(cue.endMs)" dir="ltr" @click.stop @change="commitTime(cue, 'end', $event)" />
                      </td>
                      <td class="px-1 py-1 text-text-muted tabular-nums" dir="ltr">
                        {{ ((cue.endMs - cue.startMs) / 1000).toFixed(2) }}
                      </td>
                      <td class="px-2 py-1" dir="auto">
                        <textarea
                          class="editor-text"
                          rows="2"
                          :value="displayText(cue)"
                          :dir="isArabicText(cue.text) ? 'rtl' : 'auto'"
                          @click.stop
                          @change="commitText(cue, $event)"
                        />
                      </td>
                    </tr>
                    <tr v-if="!editor.cues.length">
                      <td colspan="5" class="px-3 py-8 text-center text-text-muted">{{ t("editor.noCues") }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>

            <!-- Timeline workspace: subtitle, video and audio tracks -->
            <div v-if="layoutMode !== 'classic'" class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.timeline") }}</h2>
                <div class="flex items-center gap-1">
                  <select
                    v-if="audioStreams.length"
                    class="editor-select max-w-[145px] !text-[11px]"
                    :value="audioTrack ?? ''"
                    :title="t('editor.audioLanguageHint')"
                    @change="onAudioChoice"
                  >
                    <option value="">{{ t("editor.noAudioTrack") }}</option>
                    <option v-for="(stream, index) in audioStreams" :key="stream.index" :value="index">
                      {{ languageLabel(stream.language, stream.title) }}
                    </option>
                  </select>
                  <button class="editor-tool" :title="t('editor.zoomOut')" @click="editor.zoom = Math.max(0.1, editor.zoom / 1.5)">
                    <ZoomOut class="h-3.5 w-3.5" />
                  </button>
                  <button class="editor-tool" :title="t('editor.fit')" @click="fitZoom">{{ t("editor.fit") }}</button>
                  <button class="editor-tool" :title="t('editor.zoomIn')" @click="editor.zoom = Math.min(editor.maxZoom, editor.zoom * 1.5)">
                    <ZoomIn class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
              <Timeline
                v-if="editor.videoPath"
                :peaks="editor.waveform?.peaks ?? []"
                :sample-ms="editor.waveform?.sampleMs ?? 20"
                :duration-ms="editor.durationMs"
                :cues="editor.cues"
                :chapters="panels.chapters ? editor.chapters : []"
                :markers="panels.markers ? editor.markers : []"
                :current-ms="editor.currentMs"
                :selected-id="editor.selectedId"
                :zoom="editor.zoom"
                :video-title="videoLabel"
                :tool="timelineTool"
                :snapping="snapping"
                :seek-lead-ms="appStore.config?.editor_seek_lead_ms ?? 500"
                @seek="seek"
                @select="editor.select"
                @update-cue="editor.editCue($event.id, { startMs: $event.startMs, endMs: $event.endMs })"
                @split-cue="editor.splitCue($event.id, $event.atMs)"
                @add-marker="editor.addMarker($event)"
                @remove-marker="editor.removeMarker"
                @update:zoom="onTimelineZoom"
                @zoom-to-selection="zoomToSelection"
                @viewport-change="onTimelineViewport"
              />
              <div v-else class="p-6 text-center text-xs text-text-muted">{{ t("editor.noVideo") }}</div>
              <p class="mt-2 text-[10px] text-text-muted">{{ t("editor.waveformHint") }}</p>
              <p v-if="editor.waveformLoading" class="mt-1 flex items-center gap-1.5 text-[11px] text-text-muted">
                <Loader2 class="h-3 w-3 animate-spin" /> {{ t("editor.readingWaveform") }}
              </p>
            </div>
          </section>

          <div
            class="editor-col-resizer"
            :title="t('editor.resizeHint')"
            @pointerdown="startRightResize"
            @pointermove="moveRightResize"
            @pointerup="endRightResize"
            @pointercancel="endRightResize"
          />

          <aside class="min-w-0 space-y-3">
            <CueInspector />
            <SubtitleTable
              v-if="layoutMode === 'timeline'"
              :selected-subtitle="selectedSubtitle"
              :subtitle-language="subtitleLanguage"
              :table-height="tableHeight"
              compact
              @change-subtitle="changeSubtitle"
              @add-subtitle="openSubtitle"
              @save-as="saveCurrent(true)"
            />
            <SubtitleTrackPanel :meta="subtitleMeta" @change="onSubtitleMetaChange" />
            <!-- Waveform -->
            <div v-if="layoutMode === 'classic' && panels.waveform" class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.waveform") }}</h2>
                <div class="flex items-center gap-1">
                  <select
                    v-if="audioStreams.length"
                    class="editor-select max-w-[145px] !text-[11px]"
                    :value="audioTrack ?? ''"
                    :title="t('editor.audioLanguageHint')"
                    @change="onAudioChoice"
                  >
                    <option value="">{{ t("editor.noAudioTrack") }}</option>
                    <option v-for="(stream, index) in audioStreams" :key="stream.index" :value="index">
                      {{ languageLabel(stream.language, stream.title) }}
                    </option>
                  </select>
                  <button class="editor-tool" :title="t('editor.zoomOut')" @click="editor.zoom = Math.max(0.1, editor.zoom / 1.5)">
                    <ZoomOut class="h-3.5 w-3.5" />
                  </button>
                  <button class="editor-tool" :title="t('editor.fit')" @click="fitZoom">{{ t("editor.fit") }}</button>
                  <button class="editor-tool" :title="t('editor.zoomIn')" @click="editor.zoom = Math.min(editor.maxZoom, editor.zoom * 1.5)">
                    <ZoomIn class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
              <WaveformTimeline
                v-if="editor.videoPath"
                :peaks="editor.waveform?.peaks ?? []"
                :sample-ms="editor.waveform?.sampleMs ?? 20"
                :duration-ms="editor.durationMs"
                :cues="editor.cues"
                :chapters="panels.chapters ? editor.chapters : []"
                :current-ms="editor.currentMs"
                :selected-id="editor.selectedId"
                :zoom="editor.zoom"
                :video-title="videoLabel"
                :seek-lead-ms="appStore.config?.editor_seek_lead_ms ?? 500"
                @seek="seek"
                @select="editor.select"
                @update-cue="editor.editCue($event.id, { startMs: $event.startMs, endMs: $event.endMs })"
              />
              <div v-else class="p-6 text-center text-xs text-text-muted">{{ t("editor.noVideo") }}</div>
              <p class="mt-2 text-[10px] text-text-muted">{{ t("editor.waveformHint") }}</p>
              <p v-if="editor.waveformLoading" class="mt-1 flex items-center gap-1.5 text-[11px] text-text-muted">
                <Loader2 class="h-3 w-3 animate-spin" /> {{ t("editor.readingWaveform") }}
              </p>
            </div>

            <!-- Manual sync -->
            <div v-if="panels.sync" class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.sync") }}</h2>
                <button class="editor-tool !h-7 !px-1" :title="t('editor.collapseSection')" @click="collapsed.sync = !collapsed.sync">
                  <ChevronDown class="h-3.5 w-3.5 transition-transform" :class="{ '-rotate-90': collapsed.sync }" />
                </button>
              </div>
              <div v-show="!collapsed.sync" class="flex flex-wrap items-center gap-1.5">
                <button class="editor-secondary" @click="nudge(-100)">−100ms</button>
                <button class="editor-secondary" @click="nudge(-10)">−10ms</button>
                <input v-model.number="offsetMs" type="number" class="w-24 rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary" dir="ltr" />
                <button class="editor-secondary" @click="nudge(10)">+10ms</button>
                <button class="editor-secondary" @click="nudge(100)">+100ms</button>
                <button class="editor-primary" @click="applyOffset">{{ t("editor.apply") }}</button>
              </div>
              <p v-show="!collapsed.sync" class="mt-2 text-[11px] text-text-muted">{{ t("editor.syncHint") }}</p>
            </div>

            <!-- Chapters -->
            <div v-if="panels.chapters" class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.chapters") }}</h2>
                <div class="flex items-center gap-1">
                  <button class="editor-tool !h-7" :disabled="!editor.videoPath" @click="addChapter">
                    <Plus class="h-3.5 w-3.5" /> {{ t("editor.addChapter") }}
                  </button>
                  <button class="editor-tool !h-7 !px-1" :title="t('editor.collapseSection')" @click="collapsed.chapters = !collapsed.chapters">
                    <ChevronDown class="h-3.5 w-3.5 transition-transform" :class="{ '-rotate-90': collapsed.chapters }" />
                  </button>
                </div>
              </div>
              <div v-show="!collapsed.chapters" class="mb-2 flex flex-wrap gap-1.5">
                <button class="editor-secondary" @click="applyChapterTemplate('episode')">{{ t("editor.chapterTemplateEpisode") }}</button>
                <button class="editor-secondary" @click="applyChapterTemplate('movie')">{{ t("editor.chapterTemplateMovie") }}</button>
              </div>
              <div v-if="editor.chapters.length" v-show="!collapsed.chapters" class="max-h-56 space-y-1 overflow-auto">
                <div v-for="chapter in editor.chapters" :key="chapter.id" class="rounded border border-border/60 p-1">
                  <div class="flex items-center gap-1.5">
                    <input
                      class="min-w-0 flex-1 rounded border border-transparent bg-transparent px-1 py-0.5 text-[11px] font-medium text-text-primary outline-none focus:border-accent"
                      :value="chapter.title"
                      @change="editor.renameChapter(chapter.id, ($event.target as HTMLInputElement).value)"
                    />
                    <button class="editor-tool !h-6 !px-1" @click="editor.removeChapter(chapter.id)">
                      <X class="h-3 w-3" />
                    </button>
                  </div>
                  <div class="mt-1 flex items-center gap-1 text-[10px] text-text-muted">
                    <span>{{ t("editor.start") }}</span>
                    <input class="editor-time !w-[92px]" :value="timeLabel(chapter.timeMs)" dir="ltr" @change="commitChapterTime(chapter, 'start', $event)" />
                    <span>{{ t("editor.end") }}</span>
                    <input class="editor-time !w-[92px]" :value="timeLabel(chapter.endMs)" dir="ltr" @change="commitChapterTime(chapter, 'end', $event)" />
                    <button class="ms-auto text-accent hover:underline" @click="seek(chapter.timeMs)">{{ t("editor.go") }}</button>
                  </div>
                </div>
              </div>
              <p v-else class="text-[11px] text-text-muted">{{ t("editor.noChapters") }}</p>
            </div>

            <!-- Markers -->
            <div class="rounded-lg border border-border bg-bg-secondary p-3">
              <div class="mb-2 flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold text-text-primary">{{ t("editor.markers") }}</h2>
                <button class="editor-tool !h-7" :disabled="!editor.videoPath && !editor.cues.length" @click="addMarkerAtPlayhead">
                  <Plus class="h-3.5 w-3.5" /> {{ t("editor.addMarker") }}
                </button>
              </div>
              <div v-if="editor.markers.length" class="max-h-56 space-y-1 overflow-auto">
                <div v-for="marker in editor.markers" :key="marker.id" class="rounded border border-border/60 p-1">
                  <div class="flex items-center gap-1.5">
                    <input
                      class="min-w-0 flex-1 rounded border border-transparent bg-transparent px-1 py-0.5 text-[11px] font-medium text-text-primary outline-none focus:border-accent"
                      :value="marker.label"
                      :placeholder="t('editor.markerName')"
                      @change="editor.updateMarker(marker.id, { label: ($event.target as HTMLInputElement).value })"
                    />
                    <button class="editor-tool !h-6 !px-1" :title="t('editor.deleteSelected')" @click="editor.removeMarker(marker.id)">
                      <X class="h-3 w-3" />
                    </button>
                  </div>
                  <div class="mt-1 flex items-center gap-1 text-[10px] text-text-muted">
                    <span dir="ltr">{{ timeLabel(marker.timeMs) }}</span>
                    <button class="ms-auto text-accent hover:underline" @click="seek(marker.timeMs)">{{ t("editor.go") }}</button>
                    <button class="ms-2 text-accent hover:underline" @click="editor.convertMarkerToChapter(marker.id)">{{ t("editor.convertToChapter") }}</button>
                  </div>
                </div>
              </div>
            </div>

          </aside>

        </div>
      </div>
    </template>

    <MediaInfoDialog v-if="mediaInfoOpen" @close="mediaInfoOpen = false" />

    <ContextMenu
      v-if="videoMenu"
      :x="videoMenu.x"
      :y="videoMenu.y"
      :items="videoMenuItems"
      @select="selectVideoMenu"
      @close="videoMenu = null"
    />

    <MuxDialog
      v-if="muxDialogOpen"
      :video-path="editor.videoPath ?? ''"
      :video-name="editor.videoPath?.split(/[/\\]/).pop() ?? ''"
      :subtitle-name="editor.subtitlePath?.split(/[/\\]/).pop() ?? ''"
      :duration-ms="editor.durationMs"
      :size-bytes="editor.media.sizeBytes"
      :bit-rate="editor.media.bitRate"
      :audio-streams="audioStreams"
      :subtitle-streams="subtitleStreams"
      :subtitle-language="subtitleLanguage"
      :video-stream="editor.media.streams.find((stream) => stream.kind === 'video')?.index ?? null"
      :initial-output="muxDefaultOutput"
      :running="muxRunning"
      :paused="muxPaused"
      :progress="muxProgress"
      :message="muxMessage"
      :error="muxError"
      :result-output="muxResultOutput"
      :result-size="muxResultSize"
      @close="muxDialogOpen = false"
      @start="startMux"
      @cancel="cancelMux"
      @pause="togglePauseMux"
    />

    <!-- Modal workspace: translate, speech-to-text, clean, auto sync -->
    <div v-if="modal" class="fixed inset-0 z-[80] flex items-center justify-center bg-black/60 p-3" @click.self="closeModal">
      <div class="flex h-[88vh] w-[min(1180px,96vw)] flex-col overflow-hidden rounded-xl border border-border bg-bg-primary shadow-2xl">
        <header class="flex items-center justify-between border-b border-border px-4 py-2.5">
          <h2 class="text-sm font-semibold text-text-primary">
            <template v-if="modal === 'translate'">{{ t("editor.translate") }}</template>
            <template v-else-if="modal === 'transcribe'">{{ t("editor.speechToText") }}</template>
            <template v-else-if="modal === 'clean'">{{ t("editor.cleanTitle") }}</template>
            <template v-else-if="modal === 'glossary'">{{ t("glossary.title") }}</template>
            <template v-else>{{ t("editor.autoSync") }}</template>
          </h2>
          <button class="editor-tool" :disabled="cleanBusy || syncBusy" @click="closeModal">
            <X class="h-4 w-4" />
          </button>
        </header>
        <div class="min-h-0 flex-1 overflow-hidden">
          <TranslateView
            v-if="modal === 'translate'"
            :initial-input="editor.subtitlePath || editor.videoPath"
            @translated="onTranslated"
          />
          <TranscribeView v-else-if="modal === 'transcribe'" @transcribed="onTranscribed" />
          <GlossaryDialog v-else-if="modal === 'glossary'" @close="modal = null" />

          <CleanDialog
            v-else-if="modal === 'clean'"
            :hits="cleanHits"
            :busy="cleanBusy"
            @select-all="selectAllClean"
            @toggle-hit="setCleanSelected"
            @update-replacement="setCleanReplacement"
            @close="closeModal"
            @apply="applyClean"
          />

          <SyncDialog
            v-else-if="modal === 'sync'"
            :busy="syncBusy"
            :error="syncError"
            :result="syncResult"
            @close="closeModal"
            @run="runSync"
            @apply="applySync"
          />
        </div>
      </div>
    </div>

    <div v-if="rowMenu" class="fixed inset-0 z-[90]" @click="rowMenu = null" @contextmenu.prevent="rowMenu = null">
      <div
        class="absolute w-56 rounded-lg border border-border bg-bg-secondary p-1 text-xs shadow-2xl"
        :style="{ left: `${rowMenu.x}px`, top: `${rowMenu.y}px` }"
        @click.stop
      >
        <p class="px-2 py-1 text-[10px] text-text-muted">
          {{ selectedRows.size }} {{ t("editor.selectedRows") }}
        </p>
        <button class="editor-menu-item" @click="deleteSelected">
          <Trash2 class="h-3.5 w-3.5" /> {{ t("editor.deleteSelected") }}
        </button>
        <div class="my-1 grid grid-cols-2 gap-1 px-1">
          <button class="editor-secondary justify-center" @click="shiftSelected(-1000)">−1s</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(1000)">+1s</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(-100)">−100ms</button>
          <button class="editor-secondary justify-center" @click="shiftSelected(100)">+100ms</button>
        </div>
        <button class="editor-menu-item" @click="setSelectedEdge('start')">
          <Scissors class="h-3.5 w-3.5" /> {{ t("editor.startAtPlayhead") }}
        </button>
        <button class="editor-menu-item" @click="setSelectedEdge('end')">
          <Scissors class="h-3.5 w-3.5 rotate-180" /> {{ t("editor.endAtPlayhead") }}
        </button>
        <button class="editor-menu-item" @click="selectAllRows">
          <Check class="h-3.5 w-3.5" /> {{ t("editor.selectAll") }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
@reference "../style.css";

.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.editor-primary {
  @apply inline-flex items-center gap-1.5 rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40;
}
.editor-secondary {
  @apply inline-flex items-center rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary;
}
.editor-time {
  @apply w-full rounded border border-transparent bg-transparent px-1 py-0.5 font-mono text-[11px] text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  font-variant-numeric: tabular-nums;
}
.editor-text {
  @apply w-full resize-y rounded border border-transparent bg-transparent px-1 py-0.5 text-xs text-text-primary outline-none focus:border-accent focus:bg-bg-primary;
  unicode-bidi: plaintext;
  font-family: "Noto Sans Arabic", "Noto Naskh Arabic", var(--font-sans, sans-serif);
}
.editor-menu {
  @apply absolute z-50 rounded-lg border border-border bg-bg-secondary p-1 shadow-xl;
}
.editor-menu-item {
  @apply flex w-full items-start gap-2 rounded-md px-2 py-2 text-start text-xs text-text-secondary hover:bg-bg-hover hover:text-text-primary;
}
.editor-menu-item span {
  @apply flex min-w-0 flex-col gap-0.5;
}
.editor-menu-item b {
  @apply font-medium text-text-primary;
}
.editor-menu-item small {
  @apply text-[10px] leading-snug text-text-muted;
}
.editor-menu-check {
  @apply flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-xs text-text-secondary hover:bg-bg-hover;
}
.editor-select {
  @apply h-7 max-w-full rounded border border-border bg-bg-primary px-1.5 text-[11px] text-text-primary outline-none focus:border-accent;
}
.editor-scrub,
.editor-volume {
  @apply h-1.5 cursor-pointer accent-accent;
}
.subtitle-overlay {
  unicode-bidi: plaintext;
  text-wrap: balance;
  user-select: none;
  pointer-events: none;
  font-family: "Noto Sans Arabic", "Noto Naskh Arabic", var(--font-sans, sans-serif);
}
.video-shell {
  min-width: 0;
  user-select: none;
}
.video-shell video,
.video-frame {
  user-select: none;
}

.video-frame video {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.theater-shell {
  position: fixed;
  inset: 0;
  z-index: 60;
  max-width: none !important;
  display: flex;
  flex-direction: column;
  justify-content: center;
  background: #000;
}
.theater-shell .video-frame {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  border: 0;
  border-radius: 0;
}
.theater-shell .video-frame video {
  width: 100%;
  height: 100%;
  max-height: 100%;
  object-fit: contain;
  aspect-ratio: auto;
}
.theater-shell .video-controls {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 12px;
  z-index: 5;
  margin-top: 0;
  background: rgba(0, 0, 0, 0.72);
  border-color: rgba(255, 255, 255, 0.14);
  backdrop-filter: blur(8px);
  transition: opacity 180ms ease, transform 180ms ease;
}
.theater-shell.controls-hidden .video-controls {
  opacity: 0;
  pointer-events: none;
  transform: translateY(6px);
}
.theater-shell.controls-hidden {
  cursor: none;
}
.theater-shell .video-frame {
  height: 100%;
}
.theater-shell .subtitle-overlay {
  font-size: clamp(20px, 3vw, 42px);
}
.editor-workspace {
  align-items: start;
}
.editor-col-resizer {
  @apply mx-0.5 h-full min-h-[420px] cursor-col-resize rounded-full bg-border/40 transition-colors hover:bg-accent/60;
}
.editor-row-resizer {
  @apply relative flex h-3 cursor-row-resize items-center justify-center bg-transparent text-text-muted transition-colors hover:text-accent;
}
.editor-row-resizer::after {
  content: "";
  width: 30px;
  height: 12px;
  background-image: radial-gradient(circle, currentColor 1.4px, transparent 1.6px);
  background-size: 10px 10px;
  background-position: center;
  background-repeat: repeat-x;
  opacity: 0.75;
}
@media (max-width: 900px) {
  .editor-workspace {
    grid-template-columns: minmax(0, 1fr) !important;
  }
  .editor-col-resizer {
    display: none;
  }
}
</style>
