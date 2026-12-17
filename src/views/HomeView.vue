<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  ArrowRight,
  CheckCircle2,
  Clapperboard,
  Coins,
  Download,
  FileText,
  FolderOpen,
  Languages,
  Lightbulb,
  Mic,
  RefreshCw,
  RotateCw,
  Sparkles,
  XCircle,
} from "lucide-vue-next";
import { useAppStore } from "../stores/appStore";
import { useStatsStore } from "../stores/statsStore";
import { useUpdateStore } from "../stores/updateStore";
import { apiListen } from "../api/events";
import { openExternal, revealPath } from "../utils/openExternal";
import { recentReleases } from "../utils/changelog";
import { useToastStore } from "../stores/toastStore";

const { t, locale } = useI18n();
const app = useAppStore();
const stats = useStatsStore();
const update = useUpdateStore();

const releases = recentReleases(20);
const visibleReleases = computed(() =>
  showAllReleases.value ? releases : releases.slice(0, 3)
);
const showAllReleases = ref(false);
const showAllRecent = ref(false);
const visibleRecent = computed(() =>
  showAllRecent.value ? stats.stats.recent : stats.stats.recent.slice(0, 3)
);
const toast = useToastStore();
const fullChangelog = "https://github.com/UPdullah895/subforge/blob/main/CHANGELOG.md";
const tipOffset = ref(0);
const dayIndex = Math.floor(Date.now() / 86_400_000);
const tips = computed(() => [t("home.tip1"), t("home.tip2"), t("home.tip3")]);
const currentTip = computed(() => tips.value[(dayIndex + tipOffset.value) % tips.value.length]);

let unlisten: (() => void) | null = null;
let tipTimer: ReturnType<typeof setInterval> | null = null;

const number = computed(() => new Intl.NumberFormat(locale.value));
const relative = computed(
  () => new Intl.RelativeTimeFormat(locale.value, { numeric: "auto" })
);

function fmt(value: number): string {
  return number.value.format(value);
}

function exactLabel(): string {
  return `${fmt(stats.exactTokens)}`;
}

function estimatedLabel(): string {
  return `~${fmt(stats.estimatedTokens)}`;
}

function sinceLabel(): string {
  return stats.stats.since ? t("home.since", { version: stats.stats.since }) : "";
}

function displayFile(file: string): string {
  // Older builds saved extracted subtitles as `extracted-<hash>-N.srt`.
  // Keep those history rows readable; new extractions use Work.lang.N.srt.
  const legacy = /^extracted-[0-9a-f]+-(\d+)\.(?:srt|ass|ssa|vtt)$/i.exec(file);
  if (legacy) return t("home.extractedLegacyLabel", { n: legacy[1] });
  return file;
}

function relativeTime(epoch: number): string {
  const seconds = Math.round(epoch - Date.now() / 1000);
  const abs = Math.abs(seconds);
  if (abs < 60) return relative.value.format(seconds, "second");
  if (abs < 3600) return relative.value.format(Math.round(seconds / 60), "minute");
  if (abs < 86400) return relative.value.format(Math.round(seconds / 3600), "hour");
  return relative.value.format(Math.round(seconds / 86400), "day");
}

function statusIcon(status: string) {
  if (status === "completed") return CheckCircle2;
  if (status === "cancelled") return RefreshCw;
  return XCircle;
}

function statusClass(status: string): string {
  if (status === "completed") return "text-success";
  if (status === "cancelled") return "text-text-muted";
  return "text-error";
}

function nextTip(): void {
  tipOffset.value += 1;
}

function openRecent(): void {
  app.navigate("translate");
}

async function revealRecent(job: { output?: string | null }): Promise<void> {
  if (!job.output) return;
  try {
    await revealPath(job.output);
  } catch (e) {
    toast.error(t("home.openLocationFailed"), e instanceof Error ? e.message : String(e));
  }
}

async function checkNow(): Promise<void> {
  await update.check(true);
}

async function installUpdate(): Promise<void> {
  const needsRestart = await update.install();
  if (needsRestart) await update.restart();
}

async function resetStats(): Promise<void> {
  if (!confirm(t("home.resetConfirm"))) return;
  await stats.reset();
}

const missingTools = computed(() =>
  app.toolStatus.filter((tool) => !tool.path).map((tool) => tool.id)
);

onMounted(async () => {
  await stats.load();
  // UpdateBanner also checks on mount; whoever gets there first performs the
  // forced startup check and the other call returns immediately.
  if (update.checkedAt === null) void update.check(true);
  try {
    unlisten = await apiListen("job-completed", () => {
      void stats.load();
    });
  } catch {
    // No live channel (e.g. the browser server is not reachable).
  }
  window.addEventListener("focus", onFocus);
  tipTimer = setInterval(() => {
    tipOffset.value += 1;
  }, 12_000);
});

onUnmounted(() => {
  unlisten?.();
  if (tipTimer !== null) clearInterval(tipTimer);
  window.removeEventListener("focus", onFocus);
});

function onFocus(): void {
  void stats.load();
}
</script>

<template>
  <div class="h-full overflow-y-auto">
    <div class="mx-auto max-w-7xl space-y-6 p-6">
      <!-- Header -->
      <header class="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 class="text-2xl font-semibold text-text-primary">{{ t("home.title") }}</h1>
          <p class="mt-1 text-sm text-text-secondary">
            {{ t("home.subtitle") }}
            <span v-if="sinceLabel()" class="text-text-muted"> · {{ sinceLabel() }}</span>
          </p>
        </div>
        <div class="flex items-center gap-2 text-xs text-text-muted">
          <span>{{ t("update.current", { version: update.currentVersion }) }}</span>
        </div>
      </header>

      <!-- Quick actions -->
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-4">
        <button
          class="flex items-center gap-3 rounded-lg border border-accent bg-accent p-4 text-start text-white transition-opacity hover:opacity-90"
          @click="app.navigate('editor')"
        >
          <Clapperboard class="h-5 w-5 text-white" />
          <span class="text-sm font-medium text-white">{{ t("home.quickEditor") }}</span>
          <ArrowRight class="ms-auto h-4 w-4 text-white rtl:rotate-180" />
        </button>
        <button
          class="flex items-center gap-3 rounded-lg border border-border bg-bg-secondary p-4 text-start transition-colors hover:border-accent/50 hover:bg-bg-hover"
          @click="app.navigate('translate')"
        >
          <Languages class="h-5 w-5 text-accent" />
          <span class="text-sm font-medium text-text-primary">{{ t("home.quickTranslate") }}</span>
          <ArrowRight class="ms-auto h-4 w-4 text-text-muted rtl:rotate-180" />
        </button>
        <button
          class="flex items-center gap-3 rounded-lg border border-border bg-bg-secondary p-4 text-start transition-colors hover:border-accent/50 hover:bg-bg-hover"
          @click="app.navigate('transcribe')"
        >
          <Mic class="h-5 w-5 text-accent" />
          <span class="text-sm font-medium text-text-primary">{{ t("home.quickTranscribe") }}</span>
          <ArrowRight class="ms-auto h-4 w-4 text-text-muted rtl:rotate-180" />
        </button>
        <button
          class="flex items-center gap-3 rounded-lg border border-border bg-bg-secondary p-4 text-start transition-colors hover:border-accent/50 hover:bg-bg-hover"
          @click="app.navigate('batch')"
        >
          <Sparkles class="h-5 w-5 text-accent" />
          <span class="text-sm font-medium text-text-primary">{{ t("home.quickBatch") }}</span>
          <ArrowRight class="ms-auto h-4 w-4 text-text-muted rtl:rotate-180" />
        </button>
      </div>

      <!-- Stats -->
      <section>
        <div class="mb-2 flex items-center justify-between">
          <h2 class="text-sm font-semibold uppercase tracking-wide text-text-primary">
            {{ t("home.statsTitle") }}
          </h2>
          <button
            class="text-xs text-text-muted transition-colors hover:text-text-primary"
            @click="resetStats"
          >
            {{ t("home.reset") }}
          </button>
        </div>
        <p v-if="stats.error" class="mb-2 text-xs text-error">{{ stats.error }}</p>
        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <div class="rounded-lg border border-border bg-bg-secondary p-4">
            <div class="flex items-center gap-2 text-text-muted">
              <FileText class="h-4 w-4" />
              <span class="text-xs">{{ t("home.words") }}</span>
            </div>
            <p class="mt-2 text-2xl font-semibold text-text-primary">{{ fmt(stats.stats.words) }}</p>
            <p class="mt-1 text-[11px] text-text-muted">{{ t("home.wordsHint") }}</p>
          </div>
          <div class="rounded-lg border border-border bg-bg-secondary p-4">
            <div class="flex items-center gap-2 text-text-muted">
              <Coins class="h-4 w-4" />
              <span class="text-xs">{{ t("home.tokens") }}</span>
            </div>
            <p class="mt-2 text-2xl font-semibold text-text-primary">
              <template v-if="stats.hasEstimated && stats.exactTokens === 0">{{ estimatedLabel() }}</template>
              <template v-else-if="stats.totalTokens > 0">{{ fmt(stats.totalTokens) }}</template>
              <template v-else>—</template>
            </p>
            <p class="mt-1 text-[11px] text-text-muted">
              <template v-if="stats.exactTokens > 0 && stats.estimatedTokens > 0">
                {{ t("home.tokensMixed", { exact: exactLabel(), estimated: estimatedLabel() }) }}
              </template>
              <template v-else-if="stats.estimatedTokens > 0">{{ t("home.tokensEstimatedHint") }}</template>
              <template v-else>{{ t("home.tokensNone") }}</template>
            </p>
          </div>
          <div class="rounded-lg border border-border bg-bg-secondary p-4">
            <div class="flex items-center gap-2 text-text-muted">
              <CheckCircle2 class="h-4 w-4" />
              <span class="text-xs">{{ t("home.jobs") }}</span>
            </div>
            <p class="mt-2 text-2xl font-semibold text-text-primary">
              {{ fmt(stats.stats.jobs_completed) }}
            </p>
            <p class="mt-1 text-[11px] text-text-muted">
              {{ t("home.jobsFailedShort", { count: fmt(stats.stats.jobs_failed) }) }}
              <span v-if="stats.successRate !== null"> · {{ t("home.successRate", { rate: stats.successRate }) }}</span>
            </p>
          </div>
          <div class="rounded-lg border border-border bg-bg-secondary p-4">
            <div class="flex items-center gap-2 text-text-muted">
              <RefreshCw class="h-4 w-4" />
              <span class="text-xs">{{ t("home.cancelled") }}</span>
            </div>
            <p class="mt-2 text-2xl font-semibold text-text-primary">{{ fmt(stats.stats.jobs_cancelled) }}</p>
            <p class="mt-1 text-[11px] text-text-muted">{{ t("home.cancelledHint") }}</p>
          </div>
        </div>
      </section>

      <!-- Empty state -->
      <section
        v-if="stats.stats.jobs_completed === 0 && !stats.loading"
        class="flex flex-wrap items-center justify-between gap-4 rounded-lg border border-accent/30 bg-accent/10 p-5"
      >
        <div>
          <h3 class="text-sm font-semibold text-text-primary">{{ t("home.emptyTitle") }}</h3>
          <p class="mt-1 text-xs text-text-secondary">{{ t("home.emptyHint") }}</p>
        </div>
        <button
          class="rounded-lg bg-accent px-4 py-2 text-sm font-medium text-white transition-opacity hover:opacity-90"
          @click="app.navigate('translate')"
        >
          {{ t("home.emptyAction") }}
        </button>
      </section>

      <!-- Daily tip -->
      <section class="flex items-start gap-3 rounded-lg border border-border bg-bg-secondary p-4">
        <Lightbulb class="mt-0.5 h-5 w-5 shrink-0 text-warning" />
        <div class="min-w-0 flex-1">
          <p class="text-xs font-medium uppercase tracking-wide text-text-muted">{{ t("home.tipTitle") }}</p>
          <p class="mt-1 text-sm text-text-primary" dir="auto">{{ currentTip }}</p>
        </div>
        <button
          class="shrink-0 rounded-md border border-border px-2 py-1 text-xs text-text-secondary hover:bg-bg-hover"
          :aria-label="t('home.nextTip')"
          @click="nextTip"
        >
          {{ t("home.nextTip") }}
        </button>
      </section>

      <!-- Recent activity -->
      <section v-if="stats.stats.recent.length > 0">
        <div class="mb-2 flex items-center justify-between">
          <h2 class="text-sm font-semibold uppercase tracking-wide text-text-primary">
            {{ t("home.recentTitle") }}
          </h2>
          <button class="text-xs text-text-muted hover:text-text-primary" @click="openRecent">
            {{ t("home.openTranslate") }}
          </button>
        </div>
        <ul class="divide-y divide-border overflow-hidden rounded-lg border border-border bg-bg-secondary">
          <li v-for="job in visibleRecent" :key="job.id" class="flex items-center">
            <button
              class="flex min-w-0 flex-1 items-center gap-3 px-4 py-3 text-start transition-colors hover:bg-bg-hover"
              @click="openRecent"
            >
              <component :is="statusIcon(job.status)" :class="['h-4 w-4 shrink-0', statusClass(job.status)]" />
              <span class="min-w-0 flex-1 truncate text-sm text-text-primary" dir="auto">{{ displayFile(job.file) }}</span>
              <span class="hidden text-xs text-text-muted sm:inline">{{ job.engine }}</span>
              <span class="text-xs text-text-muted">{{ fmt(job.words) }} {{ t("home.wordsShort") }}</span>
              <span class="hidden text-xs text-text-muted md:inline">{{ relativeTime(job.at) }}</span>
            </button>
            <button
              v-if="job.output"
              class="me-2 shrink-0 rounded-md p-2 text-text-muted transition-colors hover:bg-bg-hover hover:text-text-primary"
              :title="t('home.openLocation')"
              :aria-label="t('home.openLocation')"
              @click="revealRecent(job)"
            >
              <FolderOpen class="h-4 w-4" />
            </button>
          </li>
        </ul>
        <button
          v-if="stats.stats.recent.length > 3"
          class="mt-2 w-full rounded-lg border border-border bg-bg-secondary px-3 py-2 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary"
          @click="showAllRecent = !showAllRecent"
        >
          {{ showAllRecent ? t("home.showLess") : t("home.showAllFiles", { count: stats.stats.recent.length }) }}
        </button>
      </section>

      <!-- Updates -->
      <section class="rounded-lg border border-border bg-bg-secondary">
        <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3">
          <div>
            <h2 class="text-sm font-semibold uppercase tracking-wide text-text-primary">
              {{ t("home.updatesTitle") }}
            </h2>
            <p class="mt-1 text-xs text-text-muted">
              <template v-if="update.checkedAt">{{ t("home.lastChecked", { time: relativeTime(update.checkedAt / 1000) }) }}</template>
              <template v-else>{{ t("home.neverChecked") }}</template>
            </p>
          </div>
          <button
            class="inline-flex items-center gap-2 rounded-lg border border-border px-3 py-2 text-xs text-text-primary transition-colors hover:bg-bg-hover disabled:opacity-50"
            :disabled="update.checking"
            @click="checkNow"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': update.checking }" />
            {{ update.checking ? t("update.checking") : t("update.check") }}
          </button>
        </div>

        <div v-if="update.available" class="space-y-3 border-b border-border px-4 py-4">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex items-center gap-2">
              <Download class="h-4 w-4 text-accent" />
              <span class="text-sm font-semibold text-text-primary">
                {{ t("update.available", { version: update.available.version }) }}
              </span>
            </div>
            <div class="flex items-center gap-2">
              <button
                v-if="update.phase === 'ready'"
                class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-2 text-xs font-medium text-white hover:opacity-90"
                @click="update.restart()"
              >
                <RotateCw class="h-3.5 w-3.5" />
                {{ t("update.restartNow") }}
              </button>
              <button
                v-else
                class="inline-flex items-center gap-1.5 rounded-lg bg-accent px-3 py-2 text-xs font-medium text-white hover:opacity-90 disabled:opacity-60"
                :disabled="update.phase !== 'idle'"
                @click="installUpdate"
              >
                <Download class="h-3.5 w-3.5" />
                {{ update.available.mode === "download" ? t("update.open") : t("update.install") }}
              </button>
            </div>
          </div>
          <p v-if="update.available.notes" class="max-h-40 overflow-y-auto whitespace-pre-wrap text-xs text-text-secondary" dir="auto">
            {{ update.available.notes }}
          </p>
          <div v-if="update.phase === 'downloading'" class="space-y-1">
            <div
              class="h-1.5 overflow-hidden rounded-full bg-bg-tertiary"
              role="progressbar"
              :aria-valuenow="update.progress ?? 0"
              aria-valuemin="0"
              aria-valuemax="100"
            >
              <div class="h-full rounded-full bg-accent transition-all" :style="{ width: `${update.progress ?? 5}%` }" />
            </div>
            <p class="text-[11px] text-text-muted">
              {{ t("update.downloading") }}
              <span v-if="update.progress !== null">{{ update.progress }}%</span>
            </p>
          </div>
          <p v-else-if="update.phase === 'installing'" class="text-xs text-text-secondary">{{ t("update.installing") }}</p>
          <p v-if="update.lastError" class="text-xs text-error">{{ t("update.failed", { error: update.lastError }) }}</p>
        </div>

        <p v-else-if="update.lastError" class="border-b border-border px-4 py-3 text-xs text-error">
          {{ t("update.failed", { error: update.lastError }) }}
        </p>
        <p v-else-if="update.checkedAt && !update.checking" class="border-b border-border px-4 py-3 text-xs text-success">
          {{ t("update.upToDate") }}
        </p>

        <div class="px-4 py-4">
          <div class="mb-2 flex items-center justify-between">
            <h3 class="text-xs font-medium uppercase tracking-wide text-text-muted">{{ t("home.releaseHistory") }}</h3>
            <button class="text-xs text-accent hover:underline" @click="openExternal(fullChangelog)">
              {{ t("home.fullChangelog") }}
            </button>
          </div>
          <p v-if="releases.length === 0" class="text-xs text-text-muted">{{ t("home.noReleases") }}</p>
          <ul v-else class="space-y-3">
            <li v-for="release in visibleReleases" :key="release.version" class="rounded-md border border-border/70 p-3">
              <div class="flex flex-wrap items-center gap-2">
                <span class="text-xs font-semibold text-text-primary">v{{ release.version }}</span>
                <span
                  v-if="release.version === update.currentVersion"
                  class="rounded bg-accent/15 px-1.5 py-0.5 text-[10px] text-accent"
                >
                  {{ t("home.currentBadge") }}
                </span>
                <span v-if="release.date" class="text-[11px] text-text-muted">{{ release.date }}</span>
              </div>
              <ul class="mt-1.5 space-y-1">
                <li
                  v-for="(item, index) in release.items.slice(0, 3)"
                  :key="index"
                  class="text-xs leading-relaxed text-text-secondary"
                  dir="auto"
                >
                  • {{ item }}
                </li>
              </ul>
            </li>
          </ul>
          <button
            v-if="releases.length > 3"
            class="mt-2 w-full rounded-lg border border-border px-3 py-2 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary"
            @click="showAllReleases = !showAllReleases"
          >
            {{ showAllReleases ? t("home.showLess") : t("home.showAllUpdates", { count: releases.length }) }}
          </button>
        </div>
      </section>

      <!-- Only show system health when something is actually missing. -->
      <section
        v-if="missingTools.length > 0"
        class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-warning/40 bg-warning/10 p-4"
      >
        <p class="text-xs text-text-primary">
          {{ t("home.missingTools", { tools: missingTools.join(", ") }) }}
        </p>
        <button class="text-xs text-accent hover:underline" @click="app.navigate('settings')">
          {{ t("home.openSettings") }}
        </button>
      </section>
    </div>
  </div>
</template>
