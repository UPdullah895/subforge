<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";

interface Cue {
  id: string;
  startMs: number;
  endMs: number;
}

const props = defineProps<{
  peaks: number[];
  sampleMs: number;
  durationMs: number;
  cues: Cue[];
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
const height = 190;

const timelineWidth = computed(() =>
  Math.max(hostWidth.value, (props.durationMs / 1000) * props.zoom)
);

let observer: ResizeObserver | null = null;
let drag: { id: string; edge: "start" | "end"; startMs: number; endMs: number } | null =
  null;
let scrubbing = false;

function xFor(ms: number): number {
  return (ms / 1000) * props.zoom;
}

function msFor(x: number): number {
  return Math.round((x / props.zoom) * 1000);
}

function clamp(value: number): number {
  return Math.max(0, Math.min(value, props.durationMs || value));
}

function draw(): void {
  const el = canvas.value;
  if (!el) return;
  const width = timelineWidth.value;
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
  const textMuted = css("--color-text-muted", css("--muted-foreground", "#888"));
  const accent = css("--color-accent", css("--accent", "#6366f1"));
  const foreground = css("--color-text-primary", css("--foreground", "#ddd"));

  const ruler = 24;
  const lane = 34;
  const waveTop = ruler + lane;
  const waveHeight = height - waveTop;
  const mid = waveTop + waveHeight / 2;

  ctx.fillStyle = "rgba(255,255,255,0.02)";
  ctx.fillRect(0, ruler, width, lane);
  ctx.fillRect(0, waveTop, width, waveHeight);

  // Ruler: choose a tick every 1/5/10/30/60 seconds depending on zoom.
  const target = 90 / props.zoom;
  const steps = [1, 5, 10, 30, 60, 300, 600];
  const step = steps.find((s) => s >= target) ?? 600;
  ctx.strokeStyle = border;
  ctx.fillStyle = textMuted;
  ctx.lineWidth = 1;
  ctx.font = "10px system-ui, sans-serif";
  ctx.textBaseline = "top";
  for (let sec = 0; sec * 1000 <= props.durationMs; sec += step) {
    const x = xFor(sec * 1000);
    if (x > width) break;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, ruler);
    ctx.stroke();
    const label =
      step >= 60
        ? `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, "0")}`
        : `${sec}s`;
    ctx.fillText(label, x + 3, 4);
  }

  // Waveform: aggregate min/max into one column per pixel while zoomed out.
  if (props.peaks.length >= 2 && props.durationMs > 0) {
    ctx.strokeStyle = accent;
    ctx.globalAlpha = 0.9;
    ctx.beginPath();
    const bucketMs = Math.max(props.sampleMs, 1000 / props.zoom);
    for (let ms = 0; ms < props.durationMs; ms += bucketMs) {
      const index = Math.min(
        props.peaks.length - 2,
        Math.floor(ms / Math.max(props.sampleMs, 1)) * 2
      );
      const min = props.peaks[index] ?? 0;
      const max = props.peaks[index + 1] ?? 0;
      const x = xFor(ms);
      ctx.moveTo(x, mid + min * (waveHeight / 2 - 4));
      ctx.lineTo(x, mid + max * (waveHeight / 2 - 4));
    }
    ctx.stroke();
    ctx.globalAlpha = 1;
  } else {
    ctx.fillStyle = textMuted;
    ctx.font = "12px system-ui, sans-serif";
    ctx.fillText("No waveform yet", 12, waveTop + 18);
  }

  // Cue blocks.
  for (const cue of props.cues) {
    const x1 = xFor(cue.startMs);
    const x2 = xFor(cue.endMs);
    if (x2 < 0 || x1 > width) continue;
    const selected = cue.id === props.selectedId;
    ctx.fillStyle = selected ? "rgba(124,108,255,0.55)" : "rgba(124,108,255,0.18)";
    ctx.strokeStyle = selected ? accent : "rgba(124,108,255,0.45)";
    ctx.lineWidth = selected ? 2 : 1;
    ctx.beginPath();
    ctx.roundRect(x1 + 1, ruler + 4, Math.max(2, x2 - x1 - 2), lane - 8, 3);
    ctx.fill();
    ctx.stroke();
  }

  // Playhead.
  const playX = xFor(props.currentMs);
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

function timeAt(event: PointerEvent): number {
  const rect = canvas.value?.getBoundingClientRect();
  return clamp(msFor(Math.max(0, event.clientX - (rect?.left ?? 0))));
}

function cueAt(ms: number): Cue | null {
  const tolerance = Math.max(80, 600 / props.zoom);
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

onMounted(() => {
  if (host.value) {
    hostWidth.value = host.value.clientWidth;
    observer = new ResizeObserver((entries) => {
      hostWidth.value = entries[0]?.contentRect.width ?? hostWidth.value;
      draw();
    });
    observer.observe(host.value);
  }
  draw();
});

onUnmounted(() => {
  observer?.disconnect();
});

watch(() => props.peaks, draw);
watch(
  () => [props.cues, props.selectedId],
  draw,
  { deep: true }
);
watch(() => [props.currentMs, props.zoom, props.durationMs], draw);
watch(timelineWidth, draw);
</script>

<template>
  <div ref="host" class="min-w-0">
    <div class="overflow-x-auto overflow-y-hidden rounded-lg border border-border bg-bg-secondary">
      <canvas
        ref="canvas"
        class="block max-w-none touch-none select-none"
        :style="{ width: `${timelineWidth}px`, height: `${height}px` }"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
      />
    </div>
  </div>
</template>
