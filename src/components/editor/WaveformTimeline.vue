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
  videoTitle?: string;
}>();

const emit = defineEmits<{
  (e: "seek", ms: number): void;
  (e: "select", id: string): void;
  (e: "update-cue", payload: { id: string; startMs: number; endMs: number }): void;
}>();

const host = ref<HTMLElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
const hostWidth = ref(600);
const viewStart = ref(0);
const gutter = 54;
const height = 330;
const ruler = 24;
const subtitleTop = ruler;
const subtitleHeight = 66;
const videoTop = subtitleTop + subtitleHeight;
const videoHeight = 30;
const audioTop = videoTop + videoHeight;

const visibleMs = computed(() =>
  Math.max(1000, ((hostWidth.value - gutter) / Math.max(0.1, props.zoom)) * 1000)
);
const maxViewStart = computed(() => Math.max(0, props.durationMs - visibleMs.value));
const peakScale = computed(() => {
  let max = 0;
  for (const value of props.peaks) max = Math.max(max, Math.abs(value));
  return max > 0.0001 ? 1 / max : 1;
});

let observer: ResizeObserver | null = null;
let drag:
  | { id: string; edge: "start" | "end"; startMs: number; endMs: number }
  | null = null;
let scrubbing = false;

function xFor(ms: number): number {
  return gutter + ((ms - viewStart.value) / 1000) * props.zoom;
}

function msFor(x: number): number {
  return Math.round(viewStart.value + ((x - gutter) / props.zoom) * 1000);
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

function cueForDraw(cue: Cue): Cue {
  if (drag && drag.id === cue.id) {
    return { ...cue, startMs: drag.startMs, endMs: drag.endMs };
  }
  return cue;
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
  const end = viewStart.value + visibleMs.value;

  ctx.fillStyle = "rgba(255,255,255,0.02)";
  ctx.fillRect(gutter, subtitleTop, width - gutter, subtitleHeight);
  ctx.fillStyle = "rgba(255,255,255,0.035)";
  ctx.fillRect(gutter, videoTop, width - gutter, videoHeight);
  ctx.fillStyle = "rgba(255,255,255,0.015)";
  ctx.fillRect(gutter, audioTop, width - gutter, height - audioTop);

  ctx.fillStyle = muted;
  ctx.font = "9px system-ui, sans-serif";
  ctx.textBaseline = "middle";
  ctx.textAlign = "left";
  ctx.fillText("SUB", 5, subtitleTop + subtitleHeight / 2);
  ctx.fillText("VIDEO", 5, videoTop + videoHeight / 2);
  ctx.fillText("AUDIO", 5, audioTop + 16);
  ctx.strokeStyle = border;
  ctx.beginPath();
  ctx.moveTo(gutter - 5, 0);
  ctx.lineTo(gutter - 5, height);
  ctx.stroke();

  const target = 90 / props.zoom;
  const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300];
  const step = steps.find((s) => s >= target) ?? 600;
  ctx.strokeStyle = border;
  ctx.fillStyle = muted;
  ctx.lineWidth = 1;
  ctx.font = "10px system-ui, sans-serif";
  ctx.textBaseline = "top";
  const firstTick = Math.floor(viewStart.value / 1000 / step) * step;
  for (let sec = firstTick; sec * 1000 <= end; sec += step) {
    const x = xFor(sec * 1000);
    if (x < gutter) continue;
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

  // Subtitle track: text inside the blue cue block, clipped to its beginning.
  for (const rawCue of props.cues) {
    const cue = cueForDraw(rawCue);
    const x1 = xFor(cue.startMs);
    const x2 = xFor(cue.endMs);
    if (x2 < gutter || x1 > width) continue;
    const selected = cue.id === props.selectedId || drag?.id === cue.id;
    const left = Math.max(gutter, x1 + 1);
    const right = Math.min(width, Math.max(left + 2, x2 - 1));
    const blockWidth = right - left;
    ctx.fillStyle = selected ? "rgba(99,102,241,0.65)" : "rgba(99,102,241,0.24)";
    ctx.strokeStyle = selected ? accent : "rgba(99,102,241,0.45)";
    ctx.lineWidth = selected ? 2 : 1;
    ctx.beginPath();
    ctx.roundRect(left, subtitleTop + 6, blockWidth, subtitleHeight - 12, 4);
    ctx.fill();
    ctx.stroke();

    const text = plainText(cue.text ?? "");
    if (text && blockWidth > 28) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(left + 4, subtitleTop + 9, Math.max(1, blockWidth - 8), subtitleHeight - 18);
      ctx.clip();
      ctx.fillStyle = selected ? "#ffffff" : foreground;
      ctx.font = "11px \"Noto Sans Arabic\", system-ui, sans-serif";
      ctx.textBaseline = "middle";
      const rtl = /[\u0600-\u06ff]/.test(text);
      ctx.direction = rtl ? "rtl" : "ltr";
      ctx.textAlign = rtl ? "right" : "left";
      const textX = rtl ? right - 5 : left + 5;
      // Beginning only: maxWidth clips the rest for narrow cue blocks.
      ctx.fillText(text, textX, subtitleTop + subtitleHeight / 2, Math.max(1, blockWidth - 10));
      ctx.restore();
    }
  }
  ctx.textAlign = "start";
  ctx.direction = "ltr";

  // Video track: a filmstrip-style lane for the selected video.
  ctx.fillStyle = "rgba(255,255,255,0.10)";
  ctx.fillRect(gutter, videoTop + 5, width - gutter, videoHeight - 10);
  ctx.strokeStyle = border;
  ctx.strokeRect(gutter + 0.5, videoTop + 5.5, width - gutter - 1, videoHeight - 11);
  for (let x = gutter + 8; x < width; x += 38) {
    ctx.fillStyle = "rgba(0,0,0,0.28)";
    ctx.fillRect(x, videoTop + 10, 7, videoHeight - 20);
    ctx.fillRect(x + 21, videoTop + 10, 7, videoHeight - 20);
  }
  if (props.videoTitle) {
    ctx.fillStyle = muted;
    ctx.font = "9px system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.fillText(props.videoTitle, gutter + 6, videoTop + videoHeight / 2);
  }

  // Audio track: waveform, normalised so quiet dialogue remains visible.
  const audioHeight = height - audioTop;
  const mid = audioTop + audioHeight / 2;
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
      if (x < gutter || x > width) continue;
      const min = (props.peaks[index] ?? 0) * peakScale.value;
      const max = (props.peaks[index + 1] ?? 0) * peakScale.value;
      ctx.moveTo(x, mid + min * (audioHeight / 2 - 4));
      ctx.lineTo(x, mid + max * (audioHeight / 2 - 4));
    }
    ctx.stroke();
    ctx.globalAlpha = 1;
  } else {
    ctx.fillStyle = muted;
    ctx.font = "11px system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.fillText("No waveform yet", gutter + 10, audioTop + 22);
  }

  for (const chapter of props.chapters ?? []) {
    const x = xFor(chapter.timeMs);
    if (x < gutter || x > width) continue;
    ctx.strokeStyle = "rgba(250,204,21,0.8)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(x, ruler);
    ctx.lineTo(x, height);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = "rgba(250,204,21,0.9)";
    ctx.font = "9px system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.fillText(chapter.title, Math.min(width - 50, x + 3), ruler + 8);
  }

  const playX = xFor(props.currentMs);
  if (playX >= gutter && playX <= width) {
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
  return clampMs(msFor(Math.max(gutter, event.clientX - (rect?.left ?? 0))));
}

function cueAt(ms: number): Cue | null {
  const tolerance = Math.max(60, 500 / props.zoom);
  for (const cue of props.cues) {
    if (ms >= cue.startMs - tolerance && ms <= cue.endMs + tolerance) return cue;
  }
  return null;
}

function onPointerDown(event: PointerEvent): void {
  if (!canvas.value) return;
  canvas.value.setPointerCapture(event.pointerId);
  const rect = canvas.value.getBoundingClientRect();
  const y = event.clientY - rect.top;
  const ms = timeAt(event);
  // Only the SUB lane retimes cues; clicking the video or audio lanes is a
  // seek, so the playhead cannot jump while the user is aiming at the audio.
  const inSubtitleLane = y >= subtitleTop && y < videoTop;
  const cue = inSubtitleLane ? cueAt(ms) : null;
  if (cue) {
    const edge =
      Math.abs(cue.startMs - ms) <= Math.abs(cue.endMs - ms) ? "start" : "end";
    drag = { id: cue.id, edge, startMs: cue.startMs, endMs: cue.endMs };
    emit("select", cue.id);
    draw();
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
    draw();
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
    draw();
  }
  scrubbing = false;
}

function onDoubleClick(event: MouseEvent): void {
  if (!canvas.value) return;
  const rect = canvas.value.getBoundingClientRect();
  const ms = clampMs(msFor(Math.max(gutter, event.clientX - rect.left)));
  const cue = cueAt(ms);
  if (cue) emit("seek", Math.max(0, cue.startMs - 2000));
  else emit("seek", ms);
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
        @dblclick="onDoubleClick"
        @wheel="onWheel"
      />
    </div>
  </div>
</template>
