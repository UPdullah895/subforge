<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore, type ViewName } from "../stores/appStore";
import { isTerminalStage, useBatchJobsStore } from "../stores/batchJobsStore";
import {
  House,
  Clapperboard,
  Subtitles,
  Music,
  Mic,
  Languages,
  Settings,
  PanelLeftClose,
  PanelLeftOpen,
  FolderSync,
  ChevronDown,
  ChevronRight,
  Loader2,
  ListChecks,
} from "lucide-vue-next";

const props = defineProps<{
  current: string;
}>();

const emit = defineEmits<{
  (e: "navigate", view: ViewName): void;
}>();

const app = useAppStore();
const batchJobsStore = useBatchJobsStore();
const { t } = useI18n();

const activeBatchCount = computed(
  () => batchJobsStore.jobs.filter((job) => !isTerminalStage(job.stage)).length
);

const primaryItems = computed(() => [
  { id: "home" as const, label: t("nav.home"), icon: House, active: true },
  { id: "editor" as const, label: t("nav.editor"), icon: Clapperboard, active: true },
]);

const toolItems = computed(() => [
  { id: "subtitle" as const, label: t("nav.subtitles"), icon: Subtitles, active: true },
  { id: "audio" as const, label: t("nav.audio"), icon: Music, active: true },
  { id: "transcribe" as const, label: t("nav.speechToText"), icon: Mic, active: true },
  { id: "translate" as const, label: t("nav.translate"), icon: Languages, active: true },
  { id: "batch" as const, label: t("nav.batch"), icon: FolderSync, active: true },
]);
</script>

<template>
  <aside
    :class="[
      'flex flex-col bg-bg-secondary border-r border-border transition-all duration-300',
      app.sidebarCollapsed ? 'w-16' : 'w-60',
    ]"
  >
    <!-- Header -->
    <div class="flex items-center h-14 px-4 border-b border-border">
      <div class="flex items-center gap-3 overflow-hidden">
        <div class="w-8 h-8 rounded-lg bg-accent flex items-center justify-center shrink-0">
          <Subtitles class="w-5 h-5 text-white" />
        </div>
        <span
          :class="[
            'font-bold text-lg text-text-primary whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          {{ t("app.title") }}
        </span>
      </div>
    </div>

    <!-- Nav -->
    <nav class="flex-1 py-3 px-2 space-y-1">
      <button
        v-for="item in primaryItems"
        :key="item.id"
        :class="[
          'flex items-center gap-3 w-full px-3 py-2.5 rounded-lg text-sm font-medium transition-colors',
          props.current === item.id
            ? 'bg-accent/10 text-accent'
            : item.active
              ? 'text-text-secondary hover:bg-bg-hover hover:text-text-primary'
              : 'text-text-muted cursor-not-allowed opacity-60',
        ]"
        :title="app.sidebarCollapsed ? item.label : undefined"
        @click="item.active ? emit('navigate', item.id) : undefined"
      >
        <component :is="item.icon" class="w-5 h-5 shrink-0" />
        <span
          :class="[
            'whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          {{ item.label }}
        </span>
        <span
          v-if="!item.active && !app.sidebarCollapsed"
          class="ms-auto text-xs px-1.5 py-0.5 rounded bg-bg-tertiary text-text-muted"
        >
          {{ t("nav.soon") }}
        </span>
      </button>

      <button
        v-if="!app.sidebarCollapsed"
        type="button"
        :aria-expanded="app.toolsGroupOpen"
        class="flex items-center gap-2 w-full px-3 py-2 rounded-lg text-sm font-medium text-text-secondary hover:bg-bg-hover hover:text-text-primary transition-colors"
        @click="app.toggleToolsGroup"
      >
        <ChevronDown v-if="app.toolsGroupOpen" class="w-4 h-4 shrink-0" />
        <ChevronRight v-else class="w-4 h-4 shrink-0" />
        <span>{{ t("nav.tools") }}</span>
      </button>
      <div v-else class="border-t border-border my-2" />

      <button
        v-for="item in toolItems"
        v-show="app.toolsGroupOpen || app.sidebarCollapsed"
        :key="item.id"
        :class="[
          'flex items-center gap-3 w-full px-3 py-2.5 rounded-lg text-sm font-medium transition-colors',
          props.current === item.id
            ? 'bg-accent/10 text-accent'
            : item.active
              ? 'text-text-secondary hover:bg-bg-hover hover:text-text-primary'
              : 'text-text-muted cursor-not-allowed opacity-60',
        ]"
        :title="app.sidebarCollapsed ? item.label : undefined"
        @click="item.active ? emit('navigate', item.id) : undefined"
      >
        <component :is="item.icon" class="w-5 h-5 shrink-0" />
        <span
          :class="[
            'whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          {{ item.label }}
        </span>
        <span
          v-if="!item.active && !app.sidebarCollapsed"
          class="ms-auto text-xs px-1.5 py-0.5 rounded bg-bg-tertiary text-text-muted"
        >
          {{ t("nav.soon") }}
        </span>
      </button>
    </nav>

    <!-- Footer -->
    <div class="p-2 border-t border-border space-y-1">
      <button
        v-if="batchJobsStore.jobs.length > 0"
        type="button"
        data-testid="batch-jobs-button"
        :class="[
          'flex items-center gap-3 w-full px-3 py-2.5 rounded-lg text-sm font-medium transition-colors',
          batchJobsStore.panelOpen
            ? 'bg-accent/10 text-accent'
            : 'text-text-secondary hover:bg-bg-hover hover:text-text-primary',
        ]"
        :title="app.sidebarCollapsed ? t('batchJobs.open') : undefined"
        @click="batchJobsStore.setPanelOpen(!batchJobsStore.panelOpen)"
      >
        <Loader2
          v-if="batchJobsStore.running"
          class="w-5 h-5 shrink-0 animate-spin"
        />
        <ListChecks v-else class="w-5 h-5 shrink-0" />
        <span
          :class="[
            'flex items-center gap-2 whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          <span v-if="batchJobsStore.running">
            {{ t("batchJobs.activeCount", { count: activeBatchCount }) }}
          </span>
          <span v-else>{{ t("batchJobs.open") }}</span>
          <span
            v-if="!batchJobsStore.running"
            class="ms-auto text-xs px-1.5 py-0.5 rounded bg-bg-tertiary text-text-muted"
          >
            {{ batchJobsStore.jobs.length }}
          </span>
        </span>
      </button>
      <button
        class="flex items-center gap-3 w-full px-3 py-2.5 rounded-lg text-sm font-medium text-text-secondary hover:bg-bg-hover hover:text-text-primary transition-colors"
        :title="app.sidebarCollapsed ? t('nav.expand') : t('nav.collapse')"
        @click="app.toggleSidebar"
      >
        <PanelLeftClose v-if="!app.sidebarCollapsed" class="w-5 h-5 shrink-0" />
        <PanelLeftOpen v-else class="w-5 h-5 shrink-0" />
        <span
          :class="[
            'whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          {{ t("nav.collapse") }}
        </span>
      </button>
      <button
        :class="[
          'flex items-center gap-3 w-full px-3 py-2.5 rounded-lg text-sm font-medium transition-colors',
          props.current === 'settings'
            ? 'bg-accent/10 text-accent'
            : 'text-text-secondary hover:bg-bg-hover hover:text-text-primary',
        ]"
        :title="app.sidebarCollapsed ? t('nav.settings') : undefined"
        @click="emit('navigate', 'settings')"
      >
        <Settings class="w-5 h-5 shrink-0" />
        <span
          :class="[
            'whitespace-nowrap transition-opacity',
            app.sidebarCollapsed ? 'opacity-0 w-0' : 'opacity-100',
          ]"
        >
          {{ t("nav.settings") }}
        </span>
      </button>
    </div>
  </aside>
</template>
