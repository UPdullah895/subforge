<script setup lang="ts">
import { onMounted } from "vue";
import { useI18n } from "vue-i18n";
import { Download, RotateCw, X } from "lucide-vue-next";
import { useUpdateStore } from "../stores/updateStore";

const { t } = useI18n();
const update = useUpdateStore();

// Fire and forget: a failed or slow check must never delay the window. Force it
// once per launch: the daily throttle is for re-checks, not for startup.
onMounted(() => {
  void update.check(true);
});
</script>

<template>
  <div
    v-if="update.available"
    data-testid="update-banner"
    class="border-b border-accent/40 bg-accent/15 px-4 py-2 text-xs text-text-primary"
    :title="update.available.url"
  >
    <div class="flex items-center justify-between gap-3">
      <div class="flex min-w-0 flex-1 items-center gap-2">
        <Download :size="14" class="shrink-0 text-accent" />
        <span class="truncate">
          <template v-if="update.phase === 'downloading'">
            {{ t("update.downloading") }}
            <span v-if="update.progress !== null" class="font-semibold">{{ update.progress }}%</span>
          </template>
          <template v-else-if="update.phase === 'installing'">{{ t("update.installing") }}</template>
          <template v-else-if="update.phase === 'ready'">{{ t("update.restartHint") }}</template>
          <template v-else>{{ t("update.available", { version: update.available.version }) }}</template>
        </span>
        <div
          v-if="update.phase === 'downloading'"
          class="h-1.5 w-32 shrink-0 overflow-hidden rounded-full bg-bg-tertiary"
        >
          <div
            class="h-full rounded-full bg-accent transition-all duration-300"
            :style="{ width: `${update.progress ?? 5}%` }"
          />
        </div>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <button
          v-if="update.phase === 'ready'"
          data-testid="update-restart"
          class="flex items-center gap-1.5 rounded-md bg-accent px-3 py-1 font-medium text-white transition-opacity hover:opacity-90"
          @click="update.restart()"
        >
          <RotateCw :size="13" />
          {{ t("update.restartNow") }}
        </button>
        <button
          v-else
          data-testid="update-open"
          class="flex items-center gap-1.5 rounded-md bg-accent px-3 py-1 font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-60"
          :disabled="update.phase !== 'idle'"
          @click="update.install()"
        >
          <Download :size="13" />
          {{ update.available.mode === "download" ? t("update.open") : t("update.install") }}
        </button>
        <button
          v-if="update.phase === 'idle'"
          data-testid="update-dismiss"
          class="rounded-md p-1 text-text-secondary transition-colors hover:bg-bg-secondary hover:text-text-primary"
          :aria-label="t('update.dismiss')"
          :title="t('update.dismiss')"
          @click="update.dismiss()"
        >
          <X :size="14" />
        </button>
      </div>
    </div>
    <p v-if="update.lastError" class="mt-1 text-error">
      {{ t("update.failed", { error: update.lastError }) }}
    </p>
  </div>
</template>
