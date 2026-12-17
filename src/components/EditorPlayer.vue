<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown, ChevronLeft, ChevronRight, Maximize, Pause, Play, Volume2, VolumeX } from "lucide-vue-next";
import ContextMenu from "./ContextMenu.vue";

interface PreviewCue {
  startMs: number;
  endMs: number;
  text: string;
}

const props = defineProps<{
  src: string;
  cues: PreviewCue[];
  subtitleName?: string | null;
  tracks?: Array<{ id: string; label: string }>;
}>();
const emit = defineEmits<{ (e: "select-track", id: string): void }>();
const { t } = useI18n();
const video = ref<HTMLVideoElement | null>(null);
const shell = ref<HTMLElement | null>(null);
const playing = ref(false);
const currentMs = ref(0);
const durationMs = ref(0);
const volume = ref(1);
const muted = ref(false);
const speed = ref(1);
const showOverlay = ref(false);
const subtitleEnabled = ref(false);
const trackMenuOpen = ref(false);
const videoMenu = ref<{ x: number; y: number } | null>(null);

const activeText = computed(() => {
  if (!subtitleEnabled.value) return "";
  const cue = props.cues.find((item) => currentMs.value >= item.startMs && currentMs.value <= item.endMs);
  return cue?.text ?? "";
});

function shortTime(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}

function togglePlay(): void {
  const el = video.value;
  if (!el) return;
  if (el.paused) void el.play();
  else el.pause();
}
function seek(ms: number): void {
  if (!video.value) return;
  video.value.currentTime = Math.max(0, Math.min(durationMs.value || ms, ms)) / 1000;
  currentMs.value = video.value.currentTime * 1000;
}
function onScrub(event: Event): void { seek(Number((event.target as HTMLInputElement).value)); }
function onVolume(event: Event): void {
  if (!video.value) return;
  volume.value = Number((event.target as HTMLInputElement).value);
  video.value.volume = volume.value;
  muted.value = volume.value === 0;
  video.value.muted = muted.value;
}
function toggleMute(): void {
  const el = video.value;
  if (!el) return;
  el.muted = !el.muted;
  muted.value = el.muted;
}
function toggleOverlay(): void {
  if (!subtitleEnabled.value) { subtitleEnabled.value = true; showOverlay.value = true; return; }
  showOverlay.value = !showOverlay.value;
}
function chooseSubtitle(on: boolean): void {
  if (!on) {
    subtitleEnabled.value = false;
    showOverlay.value = false;
    emit("select-track", "off");
  }
  trackMenuOpen.value = false;
}

function chooseTrack(id: string): void {
  trackMenuOpen.value = false;
  if (id === "off") {
    subtitleEnabled.value = false;
    showOverlay.value = false;
    emit("select-track", "off");
    return;
  }
  subtitleEnabled.value = true;
  showOverlay.value = true;
  emit("select-track", id);
}

const isArabic = computed(() => /[\u0600-\u06FF]/.test(activeText.value));

function openVideoMenu(event: MouseEvent): void {
  trackMenuOpen.value = false;
  videoMenu.value = { x: event.clientX, y: event.clientY };
}

const videoMenuItems = computed(() => [
  { id: "play", label: playing.value ? t("editor.pause") : t("editor.play") },
  { id: "mute", label: muted.value ? t("editor.unmute") : t("editor.mute") },
  { id: "overlay", label: subtitleEnabled.value && showOverlay.value ? t("editor.noSubtitleTrack") : t("editor.subtitleFile") },
  { id: "skipback", label: `−10s (${t("editor.skipBack")})` },
  { id: "skipforward", label: `+10s (${t("editor.skipForward")})` },
  { id: "fullscreen", label: t("editor.fullscreen") },
]);

function selectVideoMenu(id: string): void {
  if (id === "play") togglePlay();
  else if (id === "mute") toggleMute();
  else if (id === "overlay") {
    if (subtitleEnabled.value && showOverlay.value) chooseSubtitle(false);
    else { subtitleEnabled.value = true; showOverlay.value = true; }
  } else if (id === "skipback") seek(currentMs.value - 10000);
  else if (id === "skipforward") seek(currentMs.value + 10000);
  else if (id === "fullscreen") void fullscreen();
  videoMenu.value = null;
}
function onSpeed(): void {
  if (video.value) video.value.playbackRate = speed.value;
}
async function fullscreen(): Promise<void> {
  if (!shell.value) return;
  if (document.fullscreenElement) await document.exitFullscreen();
  else await shell.value.requestFullscreen?.();
}
function onTime(): void { currentMs.value = (video.value?.currentTime ?? 0) * 1000; }
function onMeta(): void { durationMs.value = (video.value?.duration ?? 0) * 1000; }
function onKey(event: KeyboardEvent): void {
  if (event.key === " " && event.target === document.body) { event.preventDefault(); togglePlay(); }
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div ref="shell" class="video-shell bg-bg-primary">
    <div class="video-frame relative overflow-hidden rounded-lg border border-border bg-black" @contextmenu.prevent.stop="openVideoMenu">
      <video
        ref="video"
        :src="src"
        class="max-h-[74vh] w-full bg-black object-contain"
        @click="togglePlay"
        @timeupdate="onTime"
        @loadedmetadata="onMeta"
        @play="playing = true"
        @pause="playing = false"
        @dblclick="fullscreen"
      />
      <div v-if="showOverlay && activeText" class="pointer-events-none absolute inset-0 flex items-end justify-center px-6 py-6">
        <p class="subtitle-overlay whitespace-pre-line text-center text-lg font-medium leading-snug text-white [text-shadow:0_2px_4px_rgba(0,0,0,0.9)]" :dir="isArabic ? 'rtl' : 'auto'">{{ activeText }}</p>
      </div>
    </div>

    <div class="video-controls relative mt-2 flex flex-wrap items-center gap-1.5 rounded-lg border border-border bg-bg-secondary px-2 py-1.5">
      <button class="editor-tool !h-7 !px-1.5" :title="playing ? t('editor.pause') : t('editor.play')" @click="togglePlay">
        <Pause v-if="playing" class="h-4 w-4" />
        <Play v-else class="h-4 w-4" />
      </button>
      <button class="editor-tool !h-7 !px-1" :title="t('editor.skipBack')" @click="seek(currentMs - 10000)">
        <ChevronLeft class="h-4 w-4" /><span class="text-[10px]">10</span>
      </button>
      <span class="tabular-nums text-[11px] text-text-muted" dir="ltr">{{ shortTime(currentMs) }} / {{ shortTime(durationMs) }}</span>
      <button class="editor-tool !h-7 !px-1" :title="t('editor.skipForward')" @click="seek(currentMs + 10000)">
        <span class="text-[10px]">10</span><ChevronRight class="h-4 w-4" />
      </button>
      <input class="editor-scrub min-w-16 flex-1" type="range" min="0" :max="Math.max(1, durationMs)" :value="currentMs" dir="ltr" @input="onScrub" />
      <div class="relative inline-flex">
        <button class="editor-tool !h-7 !rounded-e-none !px-1.5" :class="showOverlay ? 'bg-accent text-white shadow-sm' : 'bg-bg-primary text-text-muted'" :title="t('editor.overlayHint')" :aria-pressed="showOverlay" @click="toggleOverlay"><b>T</b></button>
        <button class="editor-tool !h-7 !rounded-s-none !border-s !border-border !px-1" :class="showOverlay ? 'bg-accent text-white shadow-sm' : 'bg-bg-primary text-text-muted'" :title="t('editor.overlayHint')" @click.stop="trackMenuOpen = !trackMenuOpen"><ChevronDown class="h-3.5 w-3.5" /></button>
        <div v-if="trackMenuOpen" class="absolute bottom-full end-0 z-50 mb-1 w-52 rounded-lg border border-border bg-bg-secondary p-1 text-[11px] text-text-primary shadow-2xl" @click.stop>
          <button class="flex w-full items-center rounded-md px-2 py-1.5 text-start hover:bg-bg-hover" @click="chooseTrack('off')">{{ t("editor.noSubtitleTrack") }}</button>
          <button
            v-for="track in tracks ?? []"
            :key="track.id"
            class="flex w-full items-center rounded-md px-2 py-1.5 text-start hover:bg-bg-hover"
            :class="{ 'bg-accent/15 text-accent': subtitleEnabled && subtitleName === track.label }"
            @click="chooseTrack(track.id)"
          >
            {{ track.label }}
          </button>
        </div>
      </div>
      <button class="editor-tool !h-7 !px-1.5" :title="muted ? t('editor.unmute') : t('editor.mute')" @click="toggleMute">
        <VolumeX v-if="muted || volume === 0" class="h-4 w-4" />
        <Volume2 v-else class="h-4 w-4" />
      </button>
      <input class="editor-volume w-16" type="range" min="0" max="1" step="0.05" :value="muted ? 0 : volume" :title="t('editor.volume')" @input="onVolume" />
      <select v-model.number="speed" class="editor-tool !h-7 !px-1.5 text-[10px]" :title="t('editor.speed')" @change="onSpeed">
        <option v-for="rate in [0.5, 0.75, 1, 1.25, 1.5, 2]" :key="rate" :value="rate">{{ rate }}×</option>
      </select>
      <button class="editor-tool !h-7 !px-1.5" :title="t('editor.fullscreen')" @click="fullscreen"><Maximize class="h-4 w-4" /></button>
    </div>
    <div class="mt-1 flex items-center justify-between gap-2 px-1 text-[10px] text-text-muted">
      <span v-if="cues.length">{{ t("batch.previewSubtitles", { count: cues.length }) }}</span>
      <span v-else>{{ t("batch.previewNoSubtitles") }}</span>
      <span v-if="subtitleEnabled" class="max-w-64 truncate" :title="subtitleName ?? ''">{{ subtitleName }}</span>
    </div>
    <ContextMenu
      v-if="videoMenu"
      :x="videoMenu.x"
      :y="videoMenu.y"
      :items="videoMenuItems"
      @select="selectVideoMenu"
      @close="videoMenu = null"
    />
  </div>
</template>

<style scoped>
@reference "../style.css";
.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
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
  font-family: "Noto Sans Arabic", "Noto Naskh Arabic", "DejaVu Sans", "Segoe UI", var(--font-sans, sans-serif);
}
.video-shell:fullscreen {
  display: flex;
  width: 100vw;
  height: 100vh;
  flex-direction: column;
  justify-content: center;
  background: #000;
  padding: 0;
}
.video-shell:fullscreen .video-frame {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 0;
}
.video-shell:fullscreen .video-frame video {
  max-height: 100%;
  width: 100%;
  height: 100%;
}
.video-shell:fullscreen .video-controls {
  width: 100%;
  margin: 0;
  border-radius: 0;
  border-inline: 0;
  border-bottom: 0;
}
.video-shell:fullscreen > .mt-1 {
  padding: 0.35rem 1rem;
  background: var(--bg-secondary, #111);
}
.video-frame {
  user-select: none;
}
.video-frame video {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
</style>
