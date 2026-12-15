<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

interface Cue {
  id: string;
  startMs: number;
  endMs: number;
  text?: string;
}

interface Chapter {
  id: string;
  timeMs: number;
  title: string;
}

const props = withDefaults(
  defineProps<{
    peaks: number[];
    sampleMs: number;
    durationMs: number;
    cues: Cue[];
    chapters?: Chapter[];
    currentMs: number;
    selectedId: string | null;
    zoom: number;
    videoTitle?: string;
    seekLeadMs?: number;
    theme?: string;
  }>(),
  {
    chapters: () => [],
    videoTitle: "",
    seekLeadMs: 500,
    theme: "dark",
  }
);

const emit = defineEmits<{
  (e: "seek", ms: number): void;
  (e: "select", id: string): void;
  (e: "update-cue", payload: { id: string; startMs: number; endMs: number }): void;
}>();

const { t } = useI18n();
const host = ref<HTMLElement | null>(null);
const ruler = ref<HTMLElement | null>(null);
const tracks = ref<HTMLElement | null>(null);
const audioCanvas = ref<HTMLCanvasElement | null>(null);
let themeObserver: MutationObserver | null = null;
const hostWidth = ref(700);
const viewStart = ref(0);
const headerWidth = 104;
const subHeight = 74;
const videoHeight = 62;
const audioHeight = 104;

const trackWidth = computed(() => Math.max(80, hostWidth.value - headerWidth));
const visibleMs = computed(() =>
  Math.max(1000, (trackWidth.value / Math.max(0.1, props.zoom)) * 1000)
);
const maxViewStart = computed(() => Math.max(0, props.durationMs - visibleMs.value));
const endMs = computed(() => viewStart.value + visibleMs.value);
const visibleCues = computed(() =>
  props.cues.filter(
    (cue) => cue.endMs >= viewStart.value && cue.startMs <= endMs.value
  )
);
const peakScale = computed(() => {
  let max = 0;
  for (const value of props.peaks) max = Math.max(max, Math.abs(value));
  return max > 0.0001 ? 1 / max : 1;
});

const ticks = computed(() => {
  const target = 90 / props.zoom;
  const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300];
  const step = steps.find((value) => value >= target) ?? 600;
  const result: Array<{ ms: number; label: string }> = [];
  const first = Math.floor(viewStart.value / 1000 / step) * step;
  for (let sec = first; sec * 1000 <= endMs.value; sec += step) {
    const ms = sec * 1000;
    if (ms < viewStart.value - step * 1000) continue;
    const label =
      step >= 60
        ? `${Math.floor(sec / 60)}:${String(Math.round(sec % 60)).padStart(2, "0")}`
        : `${sec}s`;
    result.push({ ms, label });
  }
  return result;
});

const MIN_CLIP_MS = 50;

let observer: ResizeObserver | null = null;
const drag = ref<{
  id: string;
  mode: "move" | "start" | "end";
  originClientX: number;
  startMs: number;
  endMs: number;
} | null>(null);
const preview = ref<{ startMs: number; endMs: number } | null>(null);
let scrubbing = false;

function xFor(ms: number): number {
  return ((ms - viewStart.value) / 1000) * props.zoom;
}

function msFor(x: number): number {
  return Math.round(viewStart.value + (x / props.zoom) * 1000);
}

function clampView(value: number): number {
  return Math.max(0, Math.min(value, maxViewStart.value));
}

function clampMs(value: number): number {
  return Math.max(0, Math.min(value, props.durationMs || value));
}

function plainText(text: string): string {
  return text
    .replace(/\{[^}]*\}/g, "")
    .replace(/\\N/gi, " ")
    .replace(/<[^>]+>/g, "")
    .trim();
}

function cueStyle(cue: Cue): Record<string, string> {
  const previewCue = drag.value?.id === cue.id ? preview.value : null;
  const startMs = previewCue?.startMs ?? cue.startMs;
  const cueEnd = previewCue?.endMs ?? cue.endMs;
  const left = xFor(startMs);
  const width = Math.max(3, xFor(cueEnd) - left);
  return {
    left: `${Math.max(-2, left)}px`,
    width: `${Math.max(3, Math.min(trackWidth.value, width))}px`,
  };
}

function contentMs(event: PointerEvent | MouseEvent, element: HTMLElement): number {
  const rect = element.getBoundingClientRect();
  return clampMs(msFor(Math.max(0, Math.min(trackWidth.value, event.clientX - rect.left))));
}

function revealPlayhead(): void {
  const start = viewStart.value;
  const end = start + visibleMs.value;
  if (props.currentMs < start || props.currentMs > end) {
    viewStart.value = clampView(props.currentMs - visibleMs.value / 2);
  } else if (props.currentMs > start + visibleMs.value * 0.82) {
    viewStart.value = clampView(props.currentMs - visibleMs.value * 0.55);
  }
}

function onWheel(event: WheelEvent): void {
  event.preventDefault();
  const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
  viewStart.value = clampView(viewStart.value + (delta / props.zoom) * 1000);
  drawAudio();
}

function onRulerDown(event: PointerEvent): void {
  if (!ruler.value) return;
  ruler.value.setPointerCapture(event.pointerId);
  scrubbing = true;
  emit("seek", contentMs(event, ruler.value));
}

function onRulerMove(event: PointerEvent): void {
  if (scrubbing && ruler.value) emit("seek", contentMs(event, ruler.value));
}

function onRulerUp(event: PointerEvent): void {
  if (ruler.value?.hasPointerCapture(event.pointerId)) ruler.value.releasePointerCapture(event.pointerId);
  scrubbing = false;
}

function onTrackDown(event: PointerEvent): void {
  const element = event.currentTarget as HTMLElement;
  element.setPointerCapture(event.pointerId);
  scrubbing = true;
  emit("seek", contentMs(event, element));
}

function onTrackMove(event: PointerEvent): void {
  if (scrubbing) emit("seek", contentMs(event, event.currentTarget as HTMLElement));
}

function onTrackUp(event: PointerEvent): void {
  const element = event.currentTarget as HTMLElement;
  if (element.hasPointerCapture(event.pointerId)) element.releasePointerCapture(event.pointerId);
  scrubbing = false;
}

function onCueDown(event: PointerEvent, cue: Cue, mode: "move" | "start" | "end"): void {
  event.stopPropagation();
  event.preventDefault();
  emit("select", cue.id);
  const element = event.currentTarget as HTMLElement;
  element.setPointerCapture(event.pointerId);
  const parent = element.closest(".track-content") as HTMLElement | null;
  if (!parent) return;
  drag.value = {
    id: cue.id,
    mode,
    originClientX: event.clientX,
    startMs: cue.startMs,
    endMs: cue.endMs,
  };
  preview.value = null;
  window.addEventListener("pointermove", onDragMove);
  window.addEventListener("pointerup", onDragUp, { once: true });
}

function onDragMove(event: PointerEvent): void {
  if (!drag.value) return;
  const deltaMs =
    ((event.clientX - drag.value.originClientX) / Math.max(0.1, props.zoom)) * 1000;
  const maxEnd = props.durationMs > 0 ? props.durationMs : Number.POSITIVE_INFINITY;
  let startMs = drag.value.startMs;
  let endMs = drag.value.endMs;
  if (drag.value.mode === "move") {
    const length = drag.value.endMs - drag.value.startMs;
    startMs = Math.max(
      0,
      Math.min(drag.value.startMs + deltaMs, Math.max(0, maxEnd - length))
    );
    endMs = startMs + length;
  } else if (drag.value.mode === "start") {
    startMs = Math.max(
      0,
      Math.min(drag.value.startMs + deltaMs, drag.value.endMs - MIN_CLIP_MS)
    );
    endMs = drag.value.endMs;
  } else {
    const minEnd = drag.value.startMs + MIN_CLIP_MS;
    endMs = Math.max(minEnd, Math.min(drag.value.endMs + deltaMs, maxEnd));
    startMs = drag.value.startMs;
  }
  preview.value = { startMs, endMs };
}

function onDragUp(): void {
  window.removeEventListener("pointermove", onDragMove);
  if (drag.value) {
    const current = drag.value;
    const final = preview.value ?? { startMs: current.startMs, endMs: current.endMs };
    const next = {
      id: current.id,
      startMs: final.startMs,
      endMs: final.endMs,
    };
    // The preview is only local; commit exactly once, never seek.
    emit("update-cue", next);
  }
  drag.value = null;
  preview.value = null;
}

function onCueDoubleClick(event: MouseEvent, cue: Cue): void {
  event.stopPropagation();
  emit("seek", Math.max(0, cue.startMs - props.seekLeadMs));
}

function drawAudio(): void {
  const canvas = audioCanvas.value;
  if (!canvas) return;
  const width = trackWidth.value;
  const height = audioHeight;
  const dpr = window.devicePixelRatio || 1;
  if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);
  const styles = getComputedStyle(canvas);
  const accent = styles.getPropertyValue("--color-accent").trim() || "#6366f1";
  const muted = styles.getPropertyValue("--color-text-muted").trim() || "#888";
  const mid = height / 2;

  if (props.peaks.length >= 2) {
    ctx.strokeStyle = accent;
    ctx.globalAlpha = 0.9;
    ctx.beginPath();
    const startBucket = Math.floor(viewStart.value / Math.max(props.sampleMs, 1)) * 2;
    const endBucket = Math.min(
      props.peaks.length,
      Math.ceil(endMs.value / Math.max(props.sampleMs, 1)) * 2
    );
    for (let index = startBucket; index < endBucket; index += 2) {
      const x = xFor((index / 2) * props.sampleMs);
      if (x < 0 || x > width) continue;
      const min = (props.peaks[index] ?? 0) * peakScale.value;
      const max = (props.peaks[index + 1] ?? 0) * peakScale.value;
      ctx.moveTo(x, mid + min * (height / 2 - 5));
      ctx.lineTo(x, mid + max * (height / 2 - 5));
    }
    ctx.stroke();
    ctx.globalAlpha = 1;
  } else {
    ctx.fillStyle = muted;
    ctx.font = "11px system-ui, sans-serif";
    ctx.fillText(t("editor.noWaveformYet"), 12, mid);
  }
}

function onResize(): void {
  if (!host.value) return;
  hostWidth.value = host.value.clientWidth;
  viewStart.value = clampView(viewStart.value);
  drawAudio();
}

onMounted(() => {
  if (host.value) {
    hostWidth.value = host.value.clientWidth;
    observer = new ResizeObserver(onResize);
    observer.observe(host.value);
  }
  viewStart.value = clampView(props.currentMs - visibleMs.value / 2);
  drawAudio();
  if (typeof MutationObserver !== "undefined") {
    themeObserver = new MutationObserver(drawAudio);
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme", "style"],
    });
  }
});

onBeforeUnmount(() => {
  observer?.disconnect();
  themeObserver?.disconnect();
  window.removeEventListener("pointermove", onDragMove);
});

watch(
  () => [props.chapters, props.currentMs, props.durationMs],
  () => {
    viewStart.value = clampView(viewStart.value);
    if (drag.value === null) revealPlayhead();
  }
);
watch(
  () => [props.cues, props.zoom, props.durationMs],
  () => {
    viewStart.value = clampView(viewStart.value);
    drawAudio();
  },
  { deep: true }
);
watch(() => [props.peaks, props.sampleMs], drawAudio, { deep: true });
watch(viewStart, drawAudio);
watch(() => props.theme, drawAudio);
</script>

<template>
  <div ref="host" class="min-w-0">
    <div class="timeline-shell">
      <!-- Ruler -->
      <div class="timeline-ruler-row" @wheel="onWheel">
        <div class="track-gutter ruler-gutter">{{ t("editor.timeline") }}</div>
        <div
          ref="ruler"
          class="ruler"
          @pointerdown="onRulerDown"
          @pointermove="onRulerMove"
          @pointerup="onRulerUp"
          @pointercancel="onRulerUp"
        >
          <span
            v-for="tick in ticks"
            :key="tick.ms"
            class="ruler-tick"
            :style="{ left: `${xFor(tick.ms)}px` }"
          >{{ tick.label }}</span>
        </div>
      </div>

      <!-- Track rows -->
      <div ref="tracks" class="timeline-tracks" @wheel="onWheel">
        <div class="track-row sub-track" :style="{ height: `${subHeight}px` }">
          <div class="track-header">
            <span class="track-kind track-sub">{{ t("editor.trackSub") }}</span>
            <span class="track-meta">{{ props.cues.length }}</span>
          </div>
          <div class="track-content" @pointerdown="onTrackDown" @pointermove="onTrackMove" @pointerup="onTrackUp">
            <div
              v-for="cue in visibleCues"
              :key="cue.id"
              class="subtitle-clip"
              :class="{ selected: cue.id === props.selectedId }"
              :style="cueStyle(cue)"
              dir="auto"
              @pointerdown.stop="onCueDown($event, cue, 'move')"
              @dblclick="onCueDoubleClick($event, cue)"
            >
              <span class="clip-text">{{ plainText(cue.text ?? "") }}</span>
              <span class="clip-edge start" @pointerdown.stop="onCueDown($event, cue, 'start')" />
              <span class="clip-edge end" @pointerdown.stop="onCueDown($event, cue, 'end')" />
            </div>
          </div>
        </div>

        <div class="track-row video-track" :style="{ height: `${videoHeight}px` }">
          <div class="track-header">
            <span class="track-kind track-video">{{ t("editor.trackVideo") }}</span>
            <span class="track-meta">{{ props.videoTitle ? "1" : "0" }}</span>
          </div>
          <div class="track-content" @pointerdown="onTrackDown" @pointermove="onTrackMove" @pointerup="onTrackUp">
            <div v-if="props.videoTitle" class="video-clip" :title="props.videoTitle">
              <span>{{ props.videoTitle }}</span>
            </div>
            <div v-else class="empty-track">{{ t("editor.noVideo") }}</div>
          </div>
        </div>

        <div class="track-row audio-track" :style="{ height: `${audioHeight}px` }">
          <div class="track-header">
            <span class="track-kind track-audio">{{ t("editor.trackAudio") }}</span>
            <span class="track-meta">waveform</span>
          </div>
          <div class="track-content" @pointerdown="onTrackDown" @pointermove="onTrackMove" @pointerup="onTrackUp">
            <canvas ref="audioCanvas" class="audio-canvas" :style="{ height: `${audioHeight}px` }" />
          </div>
        </div>

        <!-- Chapter markers across the three tracks -->
        <div
          v-for="chapter in props.chapters ?? []"
          :key="chapter.id"
          class="chapter-marker"
          :style="{ left: `${headerWidth + xFor(chapter.timeMs)}px` }"
          :title="chapter.title"
        >
          <span>{{ chapter.title }}</span>
        </div>

        <!-- Playhead -->
        <div
          class="playhead"
          :style="{ left: `${headerWidth + xFor(props.currentMs)}px` }"
        >
          <span class="playhead-cap" />
        </div>
      </div>

      <div class="timeline-footer">
        <span>{{ t("editor.timelineHint") }}</span>
        <input
          class="timeline-scroll"
          type="range"
          min="0"
          :max="Math.max(1, maxViewStart)"
          :value="viewStart"
          @input="viewStart = clampView(Number(($event.target as HTMLInputElement).value))"
        />
      </div>
    </div>
  </div>
</template>

<style scoped>
@reference "../../style.css";

.timeline-shell {
  @apply overflow-hidden rounded-lg border border-border bg-bg-secondary;
}
.timeline-ruler-row {
  display: grid;
  grid-template-columns: 104px minmax(0, 1fr);
  height: 26px;
  border-bottom: 1px solid var(--color-border, #333);
}
.track-gutter {
  @apply flex items-center border-e border-border px-2 text-[10px] font-semibold uppercase tracking-wide text-text-muted;
}
.ruler-gutter {
  @apply bg-bg-tertiary;
}
.ruler {
  position: relative;
  cursor: ew-resize;
  background: var(--color-bg-tertiary, #222);
  overflow: hidden;
}
.ruler-tick {
  position: absolute;
  top: 4px;
  border-left: 1px solid var(--color-border, #444);
  padding-left: 4px;
  font: 9px system-ui, sans-serif;
  color: var(--color-text-muted, #888);
  white-space: nowrap;
}
.timeline-tracks {
  position: relative;
  overflow: hidden;
}
.track-row {
  display: grid;
  grid-template-columns: 104px minmax(0, 1fr);
  border-bottom: 1px solid var(--color-border, #333);
}
.track-header {
  @apply flex flex-col justify-center gap-1 border-e border-border bg-bg-tertiary px-2;
}
.track-kind {
  @apply text-[10px] font-semibold uppercase tracking-wider;
}
.track-sub {
  color: #a5b4fc;
}
.track-video {
  color: #7dd3fc;
}
.track-audio {
  color: #86efac;
}
.track-meta {
  @apply text-[9px] text-text-muted;
}
.track-content {
  position: relative;
  overflow: hidden;
  background: var(--color-bg-primary, #111);
  cursor: crosshair;
}
.sub-track .track-content {
  background: rgba(99, 102, 241, 0.04);
}
.video-track .track-content {
  background: rgba(56, 189, 248, 0.035);
}
.audio-track .track-content {
  background: rgba(34, 197, 94, 0.025);
}
.subtitle-clip {
  position: absolute;
  top: 8px;
  bottom: 8px;
  overflow: hidden;
  border: 1px solid rgba(99, 102, 241, 0.55);
  border-radius: 4px;
  background: rgba(99, 102, 241, 0.25);
  cursor: grab;
  user-select: none;
}
.subtitle-clip.selected {
  border-color: var(--color-accent, #6366f1);
  background: rgba(99, 102, 241, 0.55);
}
.clip-text {
  display: block;
  overflow: hidden;
  padding: 5px 8px;
  color: var(--color-text-primary, #ddd);
  font: 11px "Noto Sans Arabic", system-ui, sans-serif;
  white-space: nowrap;
  text-overflow: clip;
  unicode-bidi: plaintext;
}
.clip-edge {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 6px;
  cursor: ew-resize;
  background: rgba(255, 255, 255, 0.18);
}
.clip-edge.start {
  left: 0;
}
.clip-edge.end {
  right: 0;
}
.video-clip {
  position: absolute;
  inset: 7px 0;
  display: flex;
  align-items: center;
  overflow: hidden;
  border: 1px solid rgba(56, 189, 248, 0.45);
  border-radius: 4px;
  background:
    repeating-linear-gradient(90deg, rgba(255, 255, 255, 0.12) 0 2px, transparent 2px 8px),
    linear-gradient(90deg, #27384a, #36546b 55%, #27384a);
  color: #dbeafe;
  font: 10px system-ui, sans-serif;
  padding-left: 9px;
  white-space: nowrap;
}
.video-clip span {
  overflow: hidden;
  text-overflow: ellipsis;
}
.empty-track {
  @apply p-3 text-[10px] text-text-muted;
}
.audio-canvas {
  display: block;
  width: 100%;
}
.chapter-marker {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 4;
  width: 0;
  border-left: 1px dashed rgba(250, 204, 21, 0.8);
  pointer-events: none;
}
.chapter-marker span {
  position: absolute;
  top: 2px;
  left: 3px;
  padding: 1px 3px;
  border-radius: 2px;
  background: rgba(0, 0, 0, 0.55);
  color: #facc15;
  font: 9px system-ui, sans-serif;
  white-space: nowrap;
}
.playhead {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 6;
  width: 1px;
  background: var(--color-text-primary, #fff);
  pointer-events: none;
}
.playhead-cap {
  position: absolute;
  top: 0;
  left: -4px;
  width: 9px;
  height: 7px;
  background: var(--color-text-primary, #fff);
  clip-path: polygon(0 0, 100% 0, 50% 100%);
}
.timeline-footer {
  @apply flex flex-wrap items-center gap-2 border-t border-border px-2 py-1.5 text-[9px] text-text-muted;
}
.timeline-footer span {
  @apply min-w-40 flex-1;
}
.timeline-scroll {
  @apply h-1 w-48 cursor-pointer accent-accent;
}
</style>
