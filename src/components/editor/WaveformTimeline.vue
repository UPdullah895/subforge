<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";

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

const props = defineProps<{
  peaks: number[];
  sampleMs: number;
  durationMs: number;
  cues: Cue[];
  chapters?: Chapter[];
  currentMs: number;
  selectedId: string | null;
  zoom: number;
}>();

const emit = defineEmits<{
  (e: "seek", ms: number): void;
  (e: "update-cue", payload: { id: string; startMs: number; endMs: number }): void;
}>();

const host = ref<HTMLElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
const hostWidth = ref(600);
const viewStart = ref(0);
const height = 230;

const visibleMs = computed(() =>
  Math.max(1000, (hostWidth.value / Math.max(0.1, props.zoom)) * 1000)
);
const maxViewStart = computed(() => Math.max(0, props.durationMs - visibleMs.value));
const peakScale = computed(() => {
  let max = 0;
  for (const value of props.peaks) max = Math.max(max, Math.abs(value));
  return max > 0.0001 ? 1 / max : 1;
});

let observer: ResizeObserver | null = null;
let drag: { id: string; edge: "start" | "end"; startMs: number; endMs: number } | null =
  null;
let scrubbing = false;

function xFor(ms: number): number {
  return ((ms - viewStart.value) / 1000) * props.zoom;
}

function msFor(x: number): number {
  return Math.round(viewStart.value + (x / props.zoom) * 1000);
}

function clampMs(value: number): number {
  return Math.max(0, Math.min(value, props.durationMs || value));
}

function clampView(value: number): number {
  return Math.max(0, Math.min(value, maxViewStart.value));
}

function plainText(text: string): string {
  return text
    .replace(/\{[^}]*\}/g, "")
    .replace(/\\N/gi, " ")
    .replace(/<[^>]+>/g, "")
    .trim();
}

function draw(): void {
  const el = canvas.value;
  if (!el) return;
  const width = hostWidth.value;
  const dpr = window.devicePixelRatio || 1;
  if (el.width !== Math.round(width * dpr) || el.height !== Math.round(height * dpr)) {
    el.width = Math.round(width * dpr);
    el.height = Math.round(height * dpr);
  }
  const ctx = el.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, width, height);

  const styles = getComputedStyle(el);
  const css = (name: string, fallback: string) =>
    styles.getPropertyValue(name).trim() || fallback;
  const border = css("--color-border", css("--border", "#333"));
  const muted = css("--color-text-muted", css("--muted-foreground", "#888"));
  const accent = css("--color-accent", css("--accent", "#6366f1"));
  const foreground = css("--color-text-primary", css("--foreground", "#ddd"));

  const ruler = 24;
  const textLane = 30;
  const cueLane = 28;
  const lane = textLane + cueLane;
  const waveTop = ruler + lane;
  const waveHeight = height - waveTop;
  const mid = waveTop + waveHeight / 2;
  const end = viewStart.value + visibleMs.value;

  ctx.fillStyle = "rgba(255,255,255,0.02)";
  ctx.fillRect(0, ruler, width, lane);
  ctx.fillRect(0, waveTop, width, waveHeight);

  // Ruler: choose a tick every 0.5/1/2/5/10/30/60 seconds depending on zoom.
  const target = 90 / props.zoom;
  const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300];
  const step = steps.find((s) => s >= target) ?? 600;
  ctx.strokeStyle = border;
  ctx.fillStyle = muted;
  ctx.lineWidth = 1;
  ctx.font = "10px \"Noto Sans Arabic\", system-ui, sans-serif";
  ctx.textBaseline = "top";
  const firstTick = Math.floor(viewStart.value / 1000 / step) * step;
  for (let sec = firstTick; sec * 1000 <= end; sec += step) {
    const x = xFor(sec * 1000);
    if (x < 0) continue;
    if (x > width) break;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, ruler);
    ctx.stroke();
    const label =
      step >= 60
        ? `${Math.floor(sec / 60)}:${String(Math.round(sec % 60)).padStart(2, "0")}`
        : `${sec}s`;
    ctx.fillText(label, x + 3, 4);
  }

  // Waveform: aggregate into one column per pixel in the visible range.
  if (props.peaks.length >= 2 && props.durationMs > 0) {
    ctx.strokeStyle = accent;
    ctx.globalAlpha = 0.9;
    ctx.beginPath();
    const startBucket = Math.floor(viewStart.value / Math.max(props.sampleMs, 1)) * 2;
    const endBucket = Math.min(
      props.peaks.length,
      Math.ceil(end / Math.max(props.sampleMs, 1)) * 2
    );
    for (let index = startBucket; index < endBucket; index += 2) {
      const ms = (index / 2) * props.sampleMs;
      const x = xFor(ms);
      if (x < 0 || x > width) continue;
      const min = (props.peaks[index] ?? 0) * peakScale.value;
      const max = (props.peaks[index + 1] ?? 0) * peakScale.value;
      ctx.moveTo(x, mid + min * (waveHeight / 2 - 4));
      ctx.lineTo(x, mid + max * (waveHeight / 2 - 4));
    }
    ctx.stroke();
    ctx.globalAlpha = 1;
  } else {
    ctx.fillStyle = muted;
    ctx.font = "12px system-ui, sans-serif";
    ctx.fillText("No waveform yet", 12, waveTop + 18);
  }

  // Text lives in its own lane above the waveform. Only the start of the text
  // is drawn and clipped to the cue width, so a tiny cue still tells the user
  // what it contains without forcing the whole line into the block.
  ctx.textBaseline = "middle";
  for (const cue of props.cues) {
    const x1 = xFor(cue.startMs);
    const x2 = xFor(cue.endMs);
    if (x2 < 0 || x1 > width) continue;
    const selected = cue.id === props.selectedId;
    const left = Math.max(-4, x1 + 1);
    const right = Math.min(width + 4, x2 - 1);
    const blockWidth = Math.max(2, right - left);

    const text = plainText(cue.text ?? "");
    if (text && blockWidth > 18) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(left + 2, ruler, Math.max(1, blockWidth - 4), textLane);
      ctx.clip();
      ctx.fillStyle = selected ? "#ffffff" : foreground;
      ctx.font = "10px \"Noto Sans Arabic\", system-ui, sans-serif";
      const rtl = /[\u0600-\u06ff]/.test(text);
      ctx.direction = rtl ? "rtl" : "ltr";
      ctx.textAlign = rtl ? "right" : "left";
      const textX = rtl ? right - 3 : left + 4;
      ctx.fillText(text, textX, ruler + textLane / 2, Math.max(1, blockWidth - 6));
      ctx.restore();
    }

    ctx.fillStyle = selected ? "rgba(99,102,241,0.55)" : "rgba(99,102,241,0.20)";
    ctx.strokeStyle = selected ? accent : "rgba(99,102,241,0.45)";
    ctx.lineWidth = selected ? 2 : 1;
    ctx.beginPath();
    ctx.roundRect(left, ruler + textLane + 2, blockWidth, cueLane - 4, 3);
    ctx.fill();
    ctx.stroke();
  }
  ctx.textAlign = "start";
  ctx.direction = "ltr";

  // Chapter markers.
  for (const chapter of props.chapters ?? []) {
    const x = xFor(chapter.timeMs);
    if (x < 0 || x > width) continue;
    ctx.strokeStyle = "rgba(250,204,21,0.8)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(x, ruler);
    ctx.lineTo(x, height);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = "rgba(250,204,21,0.9)";
    ctx.font = "9px system-ui, sans-serif";
    ctx.fillText(chapter.title, Math.min(width - 50, x + 3), ruler + 8);
  }

  // Playhead.
  const playX = xFor(props.currentMs);
  if (playX >= 0 && playX <= width) {
    ctx.strokeStyle = foreground;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(playX, 0);
    ctx.lineTo(playX, height);
    ctx.stroke();
    ctx.fillStyle = foreground;
    ctx.beginPath();
    ctx.moveTo(playX - 4, 0);
    ctx.lineTo(playX + 4, 0);
    ctx.lineTo(playX, 6);
    ctx.closePath();
    ctx.fill();
  }
}

function timeAt(event: PointerEvent): number {
  const rect = canvas.value?.getBoundingClientRect();
  return clampMs(msFor(Math.max(0, event.clientX - (rect?.left ?? 0))));
}

function cueAt(ms: number): Cue | null {
  const tolerance = Math.max(80, 700 / props.zoom);
  for (const cue of props.cues) {
    if (Math.abs(cue.startMs - ms) <= tolerance) return cue;
    if (Math.abs(cue.endMs - ms) <= tolerance) return cue;
  }
  return null;
}

function onPointerDown(event: PointerEvent): void {
  if (!canvas.value) return;
  canvas.value.setPointerCapture(event.pointerId);
  const ms = timeAt(event);
  const cue = cueAt(ms);
  if (cue) {
    const edge =
      Math.abs(cue.startMs - ms) <= Math.abs(cue.endMs - ms) ? "start" : "end";
    drag = { id: cue.id, edge, startMs: cue.startMs, endMs: cue.endMs };
    emit("seek", edge === "start" ? cue.startMs : cue.endMs);
  } else {
    scrubbing = true;
    emit("seek", ms);
  }
}

function onPointerMove(event: PointerEvent): void {
  if (!canvas.value) return;
  if (drag) {
    const ms = timeAt(event);
    if (drag.edge === "start") drag.startMs = Math.min(ms, drag.endMs);
    else drag.endMs = Math.max(ms, drag.startMs);
    return;
  }
  if (scrubbing) emit("seek", timeAt(event));
}

function onPointerUp(event: PointerEvent): void {
  if (canvas.value?.hasPointerCapture(event.pointerId)) {
    canvas.value.releasePointerCapture(event.pointerId);
  }
  if (drag) {
    emit("update-cue", {
      id: drag.id,
      startMs: drag.startMs,
      endMs: drag.endMs,
    });
    drag = null;
  }
  scrubbing = false;
}

function onWheel(event: WheelEvent): void {
  event.preventDefault();
  const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
  viewStart.value = clampView(viewStart.value + (delta / props.zoom) * 1000);
  draw();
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

onMounted(() => {
  if (host.value) {
    hostWidth.value = host.value.clientWidth;
    observer = new ResizeObserver((entries) => {
      hostWidth.value = entries[0]?.contentRect.width ?? hostWidth.value;
      viewStart.value = clampView(viewStart.value);
      draw();
    });
    observer.observe(host.value);
  }
  viewStart.value = clampView(props.currentMs - visibleMs.value / 2);
  draw();
});

onUnmounted(() => {
  observer?.disconnect();
});

watch(
  () => [props.cues, props.chapters, props.selectedId, props.currentMs, props.zoom, props.durationMs],
  () => {
    viewStart.value = clampView(viewStart.value);
    revealPlayhead();
    draw();
  },
  { deep: true }
);
</script>

<template>
  <div ref="host" class="min-w-0">
    <div class="overflow-hidden rounded-lg border border-border bg-bg-secondary">
      <canvas
        ref="canvas"
        class="block w-full touch-none select-none"
        :style="{ height: `${height}px` }"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
        @wheel="onWheel"
      />
    </div>
  </div>
</template>
