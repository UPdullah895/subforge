<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  CheckCircle2,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  Square,
  XCircle,
} from "lucide-vue-next";
import {
  isTerminalStage,
  useBatchJobsStore,
  type BatchJob,
} from "../stores/batchJobsStore";
import { useAppStore } from "../stores/appStore";

const { t } = useI18n();
const batchJobsStore = useBatchJobsStore();
const appStore = useAppStore();

const activeCount = computed(
  () => batchJobsStore.jobs.filter((job) => !isTerminalStage(job.stage)).length
);

function stageLabel(job: BatchJob): string {
  return t(`autoTranslate.stage.${job.stage}`);
}

function isJobActive(job: BatchJob): boolean {
  return !!job.jobId && !isTerminalStage(job.stage);
}

function canRetry(job: BatchJob): boolean {
  return isTerminalStage(job.stage) && job.stage !== "done";
}

function openInTranscribe(job: BatchJob) {
  appStore.openInTranscribe(job.path);
  batchJobsStore.setPanelOpen(false);
}

function openInEditor(job: BatchJob) {
  if (job.outputPath && job.params.autoMerge) {
    appStore.openInEditor(job.outputPath);
  } else if (job.outputPath) {
    appStore.openInEditor(job.path, job.outputPath);
  } else {
    appStore.openInEditor(job.path);
  }
  batchJobsStore.setPanelOpen(false);
}
</script>

<template>
  <div
    v-if="batchJobsStore.panelOpen"
    data-testid="batch-jobs-panel"
    class="fixed bottom-4 end-4 z-40 w-96 max-w-[calc(100vw-2rem)] rounded-xl border border-border bg-bg-secondary shadow-xl"
  >
    <div class="flex items-center justify-between gap-2 px-4 py-3 border-b border-border">
      <h2 class="text-sm font-semibold text-text-primary">
        {{ t("batchJobs.title") }}
      </h2>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          data-testid="batch-jobs-cancel-all"
          class="rounded-md px-2 py-1 text-xs font-medium text-text-secondary hover:bg-bg-hover hover:text-text-primary transition-colors"
          @click="batchJobsStore.cancelAll()"
        >
          {{ t("batchJobs.cancelAll") }}
        </button>
        <button
          type="button"
          data-testid="batch-jobs-clear-finished"
          class="rounded-md px-2 py-1 text-xs font-medium text-text-secondary hover:bg-bg-hover hover:text-text-primary transition-colors"
          @click="batchJobsStore.clearFinished()"
        >
          {{ t("batchJobs.clearFinished") }}
        </button>
      </div>
    </div>

    <div
      v-if="batchJobsStore.jobs.length === 0"
      class="px-4 py-6 text-center text-xs text-text-muted"
    >
      {{ t("batchJobs.none") }}
    </div>

    <template v-else>
      <div class="px-4 py-3 border-b border-border">
        <div class="flex items-center justify-between text-xs text-text-secondary">
          <span>{{ t("batchJobs.overall") }}</span>
          <span class="tabular-nums">{{ Math.round(batchJobsStore.overallProgress) }}%</span>
        </div>
        <div class="mt-1.5 h-1.5 rounded-full bg-bg-tertiary overflow-hidden">
          <div
            class="h-full bg-accent transition-all"
            :style="{ width: `${batchJobsStore.overallProgress}%` }"
          />
        </div>
        <p v-if="batchJobsStore.running" class="mt-1.5 text-[11px] text-text-muted">
          {{ t("batchJobs.activeCount", { count: activeCount }) }}
        </p>
      </div>

      <div class="max-h-80 overflow-auto divide-y divide-border">
        <div
          v-for="job in batchJobsStore.jobs"
          :key="job.id"
          class="p-3"
          :data-testid="`batch-job-${job.id}`"
        >
          <div class="flex items-center justify-between gap-2">
            <span class="text-sm text-text-primary truncate">{{ job.name }}</span>
            <span class="inline-flex items-center gap-1.5 text-xs shrink-0">
              <CheckCircle2 v-if="job.stage === 'done'" class="w-3.5 h-3.5 text-success" />
              <XCircle
                v-else-if="job.stage === 'error' || job.stage === 'cancelled'"
                class="w-3.5 h-3.5 text-error"
              />
              <Loader2
                v-else-if="!isTerminalStage(job.stage)"
                class="w-3.5 h-3.5 text-accent animate-spin"
              />
              <span
                :class="
                  job.stage === 'error' || job.stage === 'cancelled'
                    ? 'text-error'
                    : 'text-text-secondary'
                "
              >
                {{ stageLabel(job) }}
              </span>
              <template v-if="isJobActive(job)">
                <button
                  type="button"
                  class="p-1 rounded hover:bg-bg-hover text-text-secondary transition-colors"
                  :data-testid="`batch-job-pause-${job.id}`"
                  :title="job.paused ? t('jobMonitor.resume') : t('jobMonitor.pause')"
                  @click="batchJobsStore.togglePause(job.id)"
                >
                  <Play v-if="job.paused" class="w-3 h-3" />
                  <Pause v-else class="w-3 h-3" />
                </button>
                <button
                  type="button"
                  class="p-1 rounded hover:bg-bg-hover text-text-secondary transition-colors"
                  :data-testid="`batch-job-cancel-${job.id}`"
                  :title="t('jobMonitor.stop')"
                  @click="batchJobsStore.cancel(job.id)"
                >
                  <Square class="w-3 h-3" />
                </button>
              </template>
              <button
                v-if="canRetry(job)"
                type="button"
                class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-xs text-text-secondary hover:bg-bg-hover hover:text-text-primary transition-colors"
                :data-testid="`batch-job-retry-${job.id}`"
                :title="t('batchJobs.retry')"
                @click="batchJobsStore.retry(job.id)"
              >
                <RotateCcw class="w-3 h-3" />
                {{ t("batchJobs.retry") }}
              </button>
            </span>
          </div>
          <div class="mt-2 h-1.5 rounded-full bg-bg-tertiary overflow-hidden">
            <div
              class="h-full bg-accent transition-all"
              :class="{ 'bg-error': job.stage === 'error' || job.stage === 'cancelled' }"
              :style="{ width: `${job.progress}%` }"
            />
          </div>
          <p v-if="job.message" class="text-xs text-text-muted mt-1.5">{{ job.message }}</p>
          <button
            v-if="job.stage === 'done'"
            type="button"
            class="mt-2 inline-flex items-center gap-1.5 rounded-md border border-border px-3 py-1.5 text-xs font-medium text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary"
            data-testid="batch-job-open-editor"
            @click="openInEditor(job)"
          >
            {{ t("batchJobs.openInEditor") }}
          </button>
          <button
            v-if="job.needsTranscription"
            type="button"
            class="mt-2 inline-flex items-center gap-1.5 rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90"
            data-testid="batch-job-transcribe"
            @click="openInTranscribe(job)"
          >
            {{ t("autoTranslate.openInTranscribe") }}
          </button>
        </div>
      </div>
    </template>
  </div>
</template>
