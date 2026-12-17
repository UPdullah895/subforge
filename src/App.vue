<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "./stores/appStore";
import { useToastStore } from "./stores/toastStore";
import { mapJobErrorMessage } from "./stores/translateStore";
import { useStatsStore } from "./stores/statsStore";
import { useNotificationStore } from "./stores/notificationStore";
import { useUpdateStore } from "./stores/updateStore";
import { apiListen } from "./api/events";
import { baseName } from "./utils/subtitleNaming";
import TitleBar from "./components/TitleBar.vue";
import ToastHost from "./components/ToastHost.vue";
import { useDepsStore } from "./stores/depsStore";
import DependencyDialog from "./components/DependencyDialog.vue";
import DependencyBanner from "./components/DependencyBanner.vue";
import UpdateBanner from "./components/UpdateBanner.vue";
import WebFilePicker from "./components/WebFilePicker.vue";
import ResizeHandles from "./components/ResizeHandles.vue";
import BatchJobsPanel from "./components/BatchJobsPanel.vue";
import AppSidebar from "./components/AppSidebar.vue";
import ContextMenu from "./components/ContextMenu.vue";
import HomeView from "./views/HomeView.vue";
import EditorView from "./views/EditorView.vue";
import SubtitleView from "./views/SubtitleView.vue";
import AudioView from "./views/AudioView.vue";
import BatchView from "./views/BatchView.vue";
import TranscribeView from "./views/TranscribeView.vue";
import TranslateView from "./views/TranslateView.vue";
import SettingsView from "./views/SettingsView.vue";

const appStore = useAppStore();
const { locale, t } = useI18n();
// The view lives in the store so a failed translation can send the user to
// Speech to Text with the file already selected.
const currentView = computed(() => appStore.view);

// style.css themes via a [data-theme="light"] selector on the root element —
// this is the only place that attribute gets set from app state.
watch(
  () => appStore.resolvedTheme,
  (theme) => {
    document.documentElement.dataset.theme = theme;
  },
  { immediate: true }
);

watch(
  () => appStore.language,
  (language) => {
    locale.value = language;
    document.documentElement.dir = language === "ar" ? "rtl" : "ltr";
    document.documentElement.lang = language;
  },
  { immediate: true }
);

const toastStore = useToastStore();
const depsStore = useDepsStore();
const statsStore = useStatsStore();
const notifications = useNotificationStore();
const updateStore = useUpdateStore();
let unlistenDeps: (() => void) | null = null;
let unlistenJobs: (() => void) | null = null;
const appMenu = ref<{ x: number; y: number } | null>(null);

function onAppContextMenu(event: MouseEvent): void {
  if (event.defaultPrevented) return;
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea, select, [contenteditable='true']")) return;
  event.preventDefault();
  appMenu.value = { x: event.clientX, y: event.clientY };
}

function selectAppMenu(id: string): void {
  if (id === "reload") window.location.reload();
}

interface JobCompletedPayload {
  job_id: string;
  kind?: string;
  status?: string;
  message?: string;
  details?: string | null;
  output_path?: string;
}

onMounted(async () => {
  window.addEventListener("contextmenu", onAppContextMenu);
  appStore.loadConfig();
  statsStore.load();
  depsStore.check();
  depsStore.listen().then((u) => (unlistenDeps = u)).catch(() => {});
  // Background jobs finish off-screen (the result often sits below the fold
  // or on another tab), so surface every outcome as a toast.
  try {
    unlistenJobs = await apiListen<JobCompletedPayload>("job-completed", (p) => {
      statsStore.load();

      const jobKind = p.kind === "transcribe" ? "transcribe" : p.kind === "translate" ? "translate" : null;
      const shouldNotify =
        jobKind !== null &&
        (appStore.view !== jobKind || !document.hasFocus()) &&
        (p.status === "completed" || p.status === "failed" || p.status === "cancelled");
      if (shouldNotify) {
        notifications.queueJob({
          jobId: p.job_id,
          file: p.output_path ? baseName(p.output_path) : p.message || "",
          status: p.status ?? "completed",
          kind: jobKind,
          message: p.message,
        });
      }

      // The bell is the persistent record for off-page results; the toast is
      // the immediate feedback only while the user is looking at the page.
      if (shouldNotify) return;
      if (p.status === "completed") {
        toastStore.success(t("toast.jobDone"), p.output_path ? baseName(p.output_path) : p.message);
      } else if (p.status === "failed") {
        toastStore.error(t("toast.jobFailed"), mapJobErrorMessage(p.message), p.details);
      } else if (p.status === "cancelled") {
        toastStore.info(t("toast.jobCancelled"));
      }
    });
  } catch {
    // No live channel (server not reachable yet); views still show job state.
  }
});

watch(
  () => updateStore.available,
  (available) => {
    if (available) notifications.notifyUpdate(available.version);
  }
);

onUnmounted(() => {
  window.removeEventListener("contextmenu", onAppContextMenu);
  unlistenJobs?.();
  unlistenDeps?.();
});
</script>

<template>
  <div class="flex flex-col h-full bg-bg-primary">
    <ResizeHandles />
    <ContextMenu
      v-if="appMenu"
      :x="appMenu.x"
      :y="appMenu.y"
      :items="[{ id: 'reload', label: t('app.reloadPage') }]"
      @select="selectAppMenu"
      @close="appMenu = null"
    />
    <WebFilePicker />
    <ToastHost />
    <TitleBar />
    <DependencyBanner />
    <UpdateBanner />
    <DependencyDialog />
    <BatchJobsPanel />
    <div class="flex flex-1 min-h-0">
      <AppSidebar :current="currentView" @navigate="appStore.navigate($event)" />
      <main class="flex-1 min-w-0 overflow-hidden">
        <HomeView v-if="currentView === 'home'" />
        <EditorView v-else-if="currentView === 'editor'" />
        <SubtitleView v-else-if="currentView === 'subtitle'" />
        <AudioView v-else-if="currentView === 'audio'" />
        <BatchView v-else-if="currentView === 'batch'" />
        <TranscribeView v-else-if="currentView === 'transcribe'" />
        <TranslateView v-else-if="currentView === 'translate'" />
        <SettingsView v-else-if="currentView === 'settings'" />
        <div v-else class="flex flex-col items-center justify-center h-full text-center">
          <div
            class="w-16 h-16 rounded-2xl bg-bg-secondary border border-border flex items-center justify-center mb-4"
          >
            <span class="text-2xl">🚧</span>
          </div>
          <h2 class="text-lg font-medium text-text-primary">{{ t('app.comingSoon') }}</h2>
          <p class="text-sm text-text-secondary mt-1">{{ t('app.comingSoonHint') }}</p>
        </div>
      </main>
    </div>
  </div>
</template>
