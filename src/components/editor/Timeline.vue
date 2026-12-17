<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { prefixMaxEnd, resolveSnap, visibleRange } from "../../utils/timelineMath";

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

interface Marker {
  id: string;
  timeMs: number;
  label: string;
}

const props = withDefaults(
  defineProps<{
    peaks: number[];
    sampleMs: number;
    durationMs: number;
    cues: Cue[];
    chapters?: Chapter[];
    markers?: Marker[];
    currentMs: number;
    selectedId: string | null;
    zoom: number;
    videoTitle?: string;
    tool?: "select" | "razor";
    snapping?: boolean;
    seekLeadMs?: number;
    theme?: string;
  }>(),
  {
    chapters: () => [],
    markers: () => [],
    videoTitle: "",
    tool: "select",
    snapping: true,
    seekLeadMs: 500,
    theme: "dark",
  }
);

const emit = defineEmits<{
  (e: "seek", ms: number): void;
  (e: "select", id: string): void;
  (e: "update-cue", payload: { id: string; startMs: number; endMs: number }): void;
  (e: "split-cue", payload: { id: string; atMs: number }): void;
  (e: "add-marker", timeMs: number): void;
  (e: "remove-marker", id: string): void;
  (e: "update:zoom", zoom: number): void;
  (e: "zoom-to-selection"): void;
  (e: "viewport-change", payload: { startMs: number; endMs: number }): void;
}>();

const { t } = useI18n();
const host = ref<HTMLElement | null>(null);
const ruler = ref<HTMLElement | null>(null);
const tracks = ref<HTMLElement | null>(null);
const audioCanvas = ref<HTMLCanvasElement | null>(null);
let themeObserver: MutationObserver | null = null;
const minimap = ref<HTMLElement | null>(null);
const hostWidth = ref(700);
const viewStart = ref(0);
const snapGuideMs = ref<number | null>(null);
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

const sortedCues = computed(() =>
  [...props.cues].sort((a, b) => a.startMs - b.startMs || a.endMs - b.endMs)
);
const cuePrefix = computed(() => prefixMaxEnd(sortedCues.value));

const visibleCues = computed(() => {
  const [first, last] = visibleRange(
    sortedCues.value,
    viewStart.value,
    endMs.value,
    cuePrefix.value
  );
  if (first > last) return [];
  return sortedCues.value.slice(first, last + 1);
});

/**
 * Minimap cue marks, capped so a long episode does not put thousands of nodes
 * in the overview. Up to `MINIMAP_MAX_TICKS`; beyond that the cues are merged
 * into that many occupied buckets.
 */
const MINIMAP_MAX_TICKS = 240;
const minimapCueTicks = computed(() => {
  const total = Math.max(1, props.durationMs);
  const cues = sortedCues.value;
  if (cues.length <= MINIMAP_MAX_TICKS) {
    return cues.map((cue) => ({
      key: cue.id,
      left: Math.min(100, (cue.startMs / total) * 100),
      width: Math.max(0.15, ((cue.endMs - cue.startMs) / total) * 100),
    }));
  }
  const occupied = new Array<boolean>(MINIMAP_MAX_TICKS).fill(false);
  for (const cue of cues) {
    const from = Math.max(0, Math.min(MINIMAP_MAX_TICKS - 1, Math.floor((cue.startMs / total) * MINIMAP_MAX_TICKS)));
    const to = Math.max(from, Math.min(MINIMAP_MAX_TICKS - 1, Math.floor((cue.endMs / total) * MINIMAP_MAX_TICKS)));
    for (let bucket = from; bucket <= to; bucket += 1) occupied[bucket] = true;
  }
  const ticks: Array<{ key: string; left: number; width: number }> = [];
  for (let bucket = 0; bucket < MINIMAP_MAX_TICKS; bucket += 1) {
    if (!occupied[bucket]) continue;
    ticks.push({
      key: `bucket-${bucket}`,
      left: (bucket / MINIMAP_MAX_TICKS) * 100,
      width: 100 / MINIMAP_MAX_TICKS,
    });
  }
  return ticks;
});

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

const duration = computed(() => Math.max(1, props.durationMs));
const viewportLeftPct = computed(() =>
  Math.max(0, Math.min(100, (viewStart.value / duration.value) * 100))
);
const viewportWidthPct = computed(() =>
  Math.max(0.5, Math.min(100, (visibleMs.value / duration.value) * 100))
);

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
let minimapDrag: {
  offsetMs: number;
  left: number;
  width: number;
} | null = null;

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
    left: `${left}px`,
    width: `${Math.max(3, Math.min(trackWidth.value * 2, width))}px`,
  };
}

function contentMs(event: PointerEvent | MouseEvent, element: HTMLElement): number {
  const rect = element.getBoundingClientRect();
  return clampMs(msFor(Math.max(0, Math.min(trackWidth.value, event.clientX - rect.left))));
}

function capture(element: HTMLElement, pointerId: number): void {
  element.setPointerCapture?.(pointerId);
}

function release(element: HTMLElement | null, pointerId: number): void {
  if (element?.hasPointerCapture?.(pointerId)) element.releasePointerCapture(pointerId);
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
  if (event.ctrlKey || event.metaKey) {
    const track = event.currentTarget as HTMLElement;
    const rect = track.getBoundingClientRect();
    const x = Math.max(0, Math.min(trackWidth.value, event.clientX - rect.left));
    const pointerMs = viewStart.value + (x / Math.max(0.1, props.zoom)) * 1000;
    const factor = Math.exp(-event.deltaY * 0.0015);
    const nextZoom = Math.max(0.1, Math.min(400, props.zoom * factor));
    viewStart.value = clampView(pointerMs - (x / nextZoom) * 1000);
    emit("update:zoom", nextZoom);
    return;
  }
  const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
  viewStart.value = clampView(viewStart.value + (delta / props.zoom) * 1000);
}

function onRulerDown(event: PointerEvent): void {
  if (!ruler.value) return;
  capture(ruler.value, event.pointerId);
  scrubbing = true;
  emit("seek", contentMs(event, ruler.value));
}

function onRulerMove(event: PointerEvent): void {
  if (scrubbing && ruler.value && event.currentTarget === ruler.value) {
    emit("seek", contentMs(event, ruler.value));
  }
}

function onRulerUp(event: PointerEvent): void {
  if (ruler.value) release(ruler.value, event.pointerId);
  scrubbing = false;
}

function onRulerDoubleClick(event: MouseEvent): void {
  if (!ruler.value) return;
  emit("add-marker", contentMs(event, ruler.value));
}

function onMarkerClick(marker: Marker): void {
  emit("seek", marker.timeMs);
}

function onTrackDown(event: PointerEvent): void {
  const element = event.currentTarget as HTMLElement;
  capture(element, event.pointerId);
  scrubbing = true;
  emit("seek", contentMs(event, element));
}

function onTrackMove(event: PointerEvent): void {
  if (scrubbing) emit("seek", contentMs(event, event.currentTarget as HTMLElement));
}

function onTrackUp(event: PointerEvent): void {
  const element = event.currentTarget as HTMLElement;
  release(element, event.pointerId);
  scrubbing = false;
}

function snapCandidates(excludeId: string): number[] {
  const candidates: number[] = [props.currentMs];
  for (const cue of props.cues) {
    if (cue.id === excludeId) continue;
    candidates.push(cue.startMs, cue.endMs);
  }
  for (const chapter of props.chapters) candidates.push(chapter.timeMs);
  for (const marker of props.markers) candidates.push(marker.timeMs);
  return candidates;
}

function onCueDown(event: PointerEvent, cue: Cue, mode: "move" | "start" | "end"): void {
  event.stopPropagation();
  event.preventDefault();
  emit("select", cue.id);
  const element = event.currentTarget as HTMLElement;
  const parent = element.closest(".track-content") as HTMLElement | null;
  if (!parent) return;
  if (props.tool === "razor") {
    const parentRect = parent.getBoundingClientRect();
    const x = Math.max(0, Math.min(trackWidth.value, event.clientX - parentRect.left));
    const atMs = msFor(x);
    if (atMs > cue.startMs && atMs < cue.endMs) {
      emit("split-cue", { id: cue.id, atMs });
    }
    return;
  }
  capture(element, event.pointerId);
  drag.value = {
    id: cue.id,
    mode,
    originClientX: event.clientX,
    startMs: cue.startMs,
    endMs: cue.endMs,
  };
  preview.value = null;
  snapGuideMs.value = null;
  window.addEventListener("pointermove", onDragMove);
  window.addEventListener("pointerup", onDragUp, { once: true });
  window.addEventListener("pointercancel", onDragUp, { once: true });
}

function onDragMove(event: PointerEvent): void {
  if (!drag.value) return;
  const deltaMs =
    ((event.clientX - drag.value.originClientX) / Math.max(0.1, props.zoom)) * 1000;
  let startMs = drag.value.startMs;
  let endMs = drag.value.endMs;
  if (drag.value.mode === "move") {
    startMs = drag.value.startMs + deltaMs;
    endMs = drag.value.endMs + deltaMs;
  } else if (drag.value.mode === "start") {
    startMs = drag.value.startMs + deltaMs;
  } else {
    endMs = drag.value.endMs + deltaMs;
  }

  const snappingAllowed = props.snapping && !event.altKey;
  if (snappingAllowed) {
    const thresholdMs = (8 / Math.max(0.1, props.zoom)) * 1000;
    const candidates = snapCandidates(drag.value.id);
    if (drag.value.mode === "move") {
      const snappedStart = resolveSnap(startMs, candidates, thresholdMs);
      const snappedEnd = resolveSnap(endMs, candidates, thresholdMs);
      const startDelta = snappedStart.snapped ? snappedStart.ms - startMs : Infinity;
      const endDelta = snappedEnd.snapped ? snappedEnd.ms - endMs : Infinity;
      if (Math.abs(startDelta) <= Math.abs(endDelta) && snappedStart.snapped) {
        const shift = snappedStart.ms - startMs;
        startMs = snappedStart.ms;
        endMs += shift;
        snapGuideMs.value = startMs;
      } else if (snappedEnd.snapped) {
        const shift = snappedEnd.ms - endMs;
        startMs += shift;
        endMs = snappedEnd.ms;
        snapGuideMs.value = endMs;
      } else {
        snapGuideMs.value = null;
      }
    } else if (drag.value.mode === "start") {
      const snapped = resolveSnap(startMs, candidates, thresholdMs);
      startMs = snapped.snapped ? snapped.ms : startMs;
      snapGuideMs.value = snapped.snapped ? startMs : null;
    } else {
      const snapped = resolveSnap(endMs, candidates, thresholdMs);
      endMs = snapped.snapped ? snapped.ms : endMs;
      snapGuideMs.value = snapped.snapped ? endMs : null;
    }
  } else {
    snapGuideMs.value = null;
  }

  const maxEnd = props.durationMs > 0 ? props.durationMs : Number.POSITIVE_INFINITY;
  if (drag.value.mode === "move") {
    const length = drag.value.endMs - drag.value.startMs;
    startMs = Math.max(0, Math.min(startMs, Math.max(0, maxEnd - length)));
    endMs = startMs + length;
  } else if (drag.value.mode === "start") {
    startMs = Math.max(0, Math.min(startMs, drag.value.endMs - MIN_CLIP_MS));
    endMs = drag.value.endMs;
  } else {
    const minEnd = drag.value.startMs + MIN_CLIP_MS;
    endMs = Math.max(minEnd, Math.min(endMs, maxEnd));
    startMs = drag.value.startMs;
  }
  preview.value = { startMs, endMs };
}

function onDragUp(): void {
  window.removeEventListener("pointermove", onDragMove);
  snapGuideMs.value = null;
  if (drag.value) {
    const current = drag.value;
    const final = preview.value ?? { startMs: current.startMs, endMs: current.endMs };
    emit("update-cue", {
      id: current.id,
      startMs: final.startMs,
      endMs: final.endMs,
    });
  }
  drag.value = null;
  preview.value = null;
}

function onCueDoubleClick(event: MouseEvent, cue: Cue): void {
  if (props.tool === "razor") return;
  event.stopPropagation();
  emit("seek", Math.max(0, cue.startMs - props.seekLeadMs));
}

function onMinimapDown(event: PointerEvent): void {
  if (!minimap.value) return;
  event.preventDefault();
  const rect = minimap.value.getBoundingClientRect();
  const width = rect.width || 1;
  const fraction = Math.max(0, Math.min(1, (event.clientX - rect.left) / width));
  const targetMs = fraction * duration.value;
  const windowMs = Math.min(duration.value, visibleMs.value);
  const startFraction = viewStart.value / duration.value;
  const endFraction = (viewStart.value + windowMs) / duration.value;
  const inside = fraction >= startFraction && fraction <= endFraction;
  const offsetMs = inside
    ? (fraction - startFraction) * duration.value
    : windowMs / 2;
  minimapDrag = { offsetMs, left: rect.left, width };
  viewStart.value = clampView(targetMs - offsetMs);
  minimap.value.setPointerCapture?.(event.pointerId);
  window.addEventListener("pointermove", onMinimapMove);
  window.addEventListener("pointerup", onMinimapUp, { once: true });
  window.addEventListener("pointercancel", onMinimapUp, { once: true });
}

function onMinimapMove(event: PointerEvent): void {
  if (!minimapDrag) return;
  const fraction = Math.max(
    0,
    Math.min(1, (event.clientX - minimapDrag.left) / minimapDrag.width)
  );
  const targetMs = fraction * duration.value;
  viewStart.value = clampView(targetMs - minimapDrag.offsetMs);
}

function onMinimapUp(): void {
  window.removeEventListener("pointermove", onMinimapMove);
  if (minimapDrag && minimap.value) {
    if (minimap.value.hasPointerCapture?.(1)) minimap.value.releasePointerCapture(1);
  }
  minimapDrag = null;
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
  if (host.value.clientWidth > 0) hostWidth.value = host.value.clientWidth;
  viewStart.value = clampView(viewStart.value);
  drawAudio();
}

onMounted(() => {
  if (host.value) {
    if (host.value.clientWidth > 0) hostWidth.value = host.value.clientWidth;
    if (typeof ResizeObserver !== "undefined") {
      observer = new ResizeObserver(onResize);
      observer.observe(host.value);
    }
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
  window.removeEventListener("pointerup", onDragUp);
  window.removeEventListener("pointercancel", onDragUp);
  window.removeEventListener("pointermove", onMinimapMove);
  window.removeEventListener("pointerup", onMinimapUp);
  window.removeEventListener("pointercancel", onMinimapUp);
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
  }
);
// The audio canvas depends on the waveform, zoom, viewport and width only:
// never redraw on cue edits.
watch(
  () => [props.peaks, props.sampleMs, props.zoom, viewStart.value, hostWidth.value],
  drawAudio
);
watch(() => props.theme, drawAudio);
watch(
  () => [viewStart.value, visibleMs.value],
  () => {
    emit("viewport-change", {
      startMs: viewStart.value,
      endMs: viewStart.value + visibleMs.value,
    });
  }
);
</script>

<template>
  <div
    ref="host"
    class="min-w-0"
    :class="{ 'razor-tool': props.tool === 'razor' }"
    :data-tool="props.tool"
  >
    <div class="timeline-shell">
      <!-- Ruler -->
      <div class="timeline-ruler-row" @wheel="onWheel">
        <div class="track-gutter ruler-gutter">{{ t("editor.timeline") }}</div>
        <div
          ref="ruler"
          class="ruler"
          dir="ltr"
          @pointerdown="onRulerDown"
          @pointermove="onRulerMove"
          @pointerup="onRulerUp"
          @pointercancel="onRulerUp"
          @dblclick="onRulerDoubleClick"
        >
          <span
            v-for="tick in ticks"
            :key="tick.ms"
            class="ruler-tick"
            :style="{ left: `${xFor(tick.ms)}px` }"
          >{{ tick.label }}</span>
          <button
            v-for="marker in props.markers"
            :key="marker.id"
            type="button"
            class="marker-flag"
            :style="{ left: `${xFor(marker.timeMs)}px` }"
            :title="marker.label"
            :aria-label="marker.label"
            @pointerdown.stop.prevent="onMarkerClick(marker)"
            @dblclick.stop
            @contextmenu.prevent="emit('remove-marker', marker.id)"
          >
            <span class="marker-pole" />
            <span class="marker-flag-body" />
          </button>
        </div>
      </div>

      <!-- Track rows -->
      <div ref="tracks" class="timeline-tracks" dir="ltr" @wheel="onWheel">
        <div class="track-row sub-track" :style="{ height: `${subHeight}px` }">
          <div class="track-header">
            <span class="track-kind track-sub">{{ t("editor.trackSub") }}</span>
            <span class="track-meta">{{ props.cues.length }}</span>
          </div>
          <div
            class="track-content"
            @pointerdown="onTrackDown"
            @pointermove="onTrackMove"
            @pointerup="onTrackUp"
            @pointercancel="onTrackUp"
          >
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
              <span
                v-if="props.tool !== 'razor'"
                class="clip-edge start"
                @pointerdown.stop="onCueDown($event, cue, 'start')"
              />
              <span
                v-if="props.tool !== 'razor'"
                class="clip-edge end"
                @pointerdown.stop="onCueDown($event, cue, 'end')"
              />
            </div>
          </div>
        </div>

        <div class="track-row video-track" :style="{ height: `${videoHeight}px` }">
          <div class="track-header">
            <span class="track-kind track-video">{{ t("editor.trackVideo") }}</span>
            <span class="track-meta">{{ props.videoTitle ? "1" : "0" }}</span>
          </div>
          <div
            class="track-content"
            @pointerdown="onTrackDown"
            @pointermove="onTrackMove"
            @pointerup="onTrackUp"
            @pointercancel="onTrackUp"
          >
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
          <div
            class="track-content"
            @pointerdown="onTrackDown"
            @pointermove="onTrackMove"
            @pointerup="onTrackUp"
            @pointercancel="onTrackUp"
          >
            <canvas ref="audioCanvas" class="audio-canvas" :style="{ height: `${audioHeight}px` }" />
          </div>
        </div>

        <!-- Chapter markers across the three tracks -->
        <div
          v-for="chapter in props.chapters"
          :key="chapter.id"
          class="chapter-marker"
          :style="{ left: `${headerWidth + xFor(chapter.timeMs)}px` }"
          :title="chapter.title"
        >
          <span>{{ chapter.title }}</span>
        </div>

        <!-- Snap guide -->
        <div
          v-if="snapGuideMs !== null"
          class="snap-guide"
          :style="{ left: `${headerWidth + xFor(snapGuideMs)}px` }"
        />

        <!-- Playhead -->
        <div class="playhead" :style="{ left: `${headerWidth + xFor(props.currentMs)}px` }">
          <span class="playhead-cap" />
        </div>
      </div>

      <!-- Minimap overview -->
      <div class="minimap-row">
        <div class="track-gutter minimap-gutter">{{ t("editor.minimap") }}</div>
        <div
          ref="minimap"
          class="minimap"
          dir="ltr"
          role="slider"
          :aria-label="t('editor.minimap')"
          :aria-valuemin="0"
          :aria-valuemax="Math.max(1, Math.round(props.durationMs))"
          :aria-valuenow="Math.round(props.currentMs)"
          @pointerdown="onMinimapDown"
          @pointermove="onMinimapMove"
          @pointerup="onMinimapUp"
          @pointercancel="onMinimapUp"
        >
          <span
            v-for="tick in minimapCueTicks"
            :key="tick.key"
            class="minimap-tick cue-tick"
            :style="{
              left: `${tick.left}%`,
              width: `${tick.width}%`,
            }"
          />
          <span
            v-for="chapter in props.chapters"
            :key="`map-${chapter.id}`"
            class="minimap-tick chapter-tick"
            :style="{ left: `${Math.min(100, (chapter.timeMs / duration) * 100)}%` }"
          />
          <span
            v-for="marker in props.markers"
            :key="`map-${marker.id}`"
            class="minimap-tick marker-tick"
            :style="{ left: `${Math.min(100, (marker.timeMs / duration) * 100)}%` }"
          />
          <div
            class="minimap-viewport"
            :style="{
              left: `${viewportLeftPct}%`,
              width: `${viewportWidthPct}%`,
            }"
          />
          <span
            class="minimap-playhead"
            :style="{ left: `${Math.min(100, (props.currentMs / duration) * 100)}%` }"
          />
        </div>
      </div>

      <div class="timeline-footer">
        <span>{{ t("editor.timelineToolsHint") }}</span>
        <button
          type="button"
          class="zoom-to-selection"
          :disabled="!props.selectedId"
          :title="t('editor.zoomToSelection')"
          @click="emit('zoom-to-selection')"
        >
          {{ t("editor.zoomToSelection") }}
        </button>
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
.marker-flag {
  position: absolute;
  top: 0;
  z-index: 3;
  width: 10px;
  height: 26px;
  cursor: pointer;
  border: 0;
  padding: 0;
  background: transparent;
}
.marker-pole {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  width: 1px;
  background: #f472b6;
}
.marker-flag-body {
  position: absolute;
  top: 2px;
  left: 1px;
  width: 8px;
  height: 8px;
  clip-path: polygon(0 0, 100% 50%, 0 100%);
  background: #f472b6;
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
.razor-tool .track-content {
  cursor: default;
}
.razor-tool .subtitle-clip {
  cursor: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24' fill='none' stroke='%23ffffff' stroke-width='2'%3E%3Cpath d='M9 3L5 21M9 3l10 18M9 3L3 9'/%3E%3C/svg%3E")
      12 12,
    crosshair;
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
.snap-guide {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 5;
  width: 0;
  border-left: 1px solid #f472b6;
  pointer-events: none;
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
.minimap-row {
  display: grid;
  grid-template-columns: 104px minmax(0, 1fr);
  height: 30px;
  border-bottom: 1px solid var(--color-border, #333);
}
.minimap-gutter {
  @apply bg-bg-tertiary text-[9px];
}
.minimap {
  position: relative;
  overflow: hidden;
  cursor: pointer;
  background: var(--color-bg-tertiary, #222);
  touch-action: none;
}
.minimap-tick {
  position: absolute;
  pointer-events: none;
}
.cue-tick {
  top: 50%;
  height: 6px;
  border-radius: 1px;
  background: rgba(165, 180, 252, 0.55);
}
.chapter-tick {
  top: 0;
  bottom: 0;
  width: 1px;
  background: rgba(250, 204, 21, 0.8);
}
.marker-tick {
  top: 0;
  bottom: 0;
  width: 1px;
  background: rgba(244, 114, 182, 0.85);
}
.minimap-viewport {
  position: absolute;
  top: 0;
  bottom: 0;
  border-inline: 1px solid var(--color-accent, #6366f1);
  background: rgba(99, 102, 241, 0.22);
  cursor: grab;
}
.minimap-playhead {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 1px;
  background: var(--color-text-primary, #fff);
  pointer-events: none;
}
.timeline-footer {
  @apply flex flex-wrap items-center gap-2 border-t border-border px-2 py-1.5 text-[9px] text-text-muted;
}
.timeline-footer span {
  @apply min-w-40 flex-1;
}
.zoom-to-selection {
  @apply rounded border border-border px-2 py-0.5 text-[10px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
</style>
