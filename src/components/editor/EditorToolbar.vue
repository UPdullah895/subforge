<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { SHORTCUTS, resolveBindings } from "../../utils/shortcuts";
import {
  Check,
  ChevronDown,
  FileText,
  Flag,
  Info,
  Languages,
  Magnet,
  Mic,
  MousePointer2,
  Package,
  Plus,
  Redo2,
  Save,
  Scissors,
  Settings2,
  Slice,
  SplitSquareHorizontal,
  Trash2,
  Undo2,
  Video,
  Wand2,
} from "lucide-vue-next";

type PanelKey = "video" | "waveform" | "sync" | "chapters" | "markers";

const props = withDefaults(
  defineProps<{
    canSave: boolean;
    canUndo: boolean;
    canRedo: boolean;
    canAddCue: boolean;
    hasSelection: boolean;
    canMerge: boolean;
    openMenu: "subtitles" | "audio" | "view" | null;
    panels: Record<PanelKey, boolean>;
    layoutMode: "timeline" | "classic";
    tool?: "select" | "razor";
    snapping?: boolean;
    canSplit?: boolean;
    canRippleDelete?: boolean;
    /** Saved shortcut overrides, so tooltips show what the user actually bound. */
    overrides?: Record<string, string>;
  }>(),
  {
    tool: "select",
    snapping: true,
    canSplit: false,
    canRippleDelete: false,
    overrides: () => ({}),
  }
);

const emit = defineEmits<{
  (e: "open-video"): void;
  (e: "open-subtitle"): void;
  (e: "save"): void;
  (e: "undo"): void;
  (e: "redo"): void;
  (e: "add-cue"): void;
  (e: "delete-selected"): void;
  (e: "set-from-playhead", edge: "start" | "end"): void;
  (e: "open-panel", menu: "subtitles" | "audio" | "view"): void;
  (e: "close-menu"): void;
  (e: "open-sync"): void;
  (e: "open-clean"): void;
  (e: "open-glossary"): void;
  (e: "open-translate"): void;
  (e: "open-transcribe"): void;
  (e: "update:panel", key: PanelKey, value: boolean): void;
  (e: "update:layout-mode", mode: "timeline" | "classic"): void;
  (e: "mux"): void;
  (e: "update:tool", tool: "select" | "razor"): void;
  (e: "toggle-snapping"): void;
  (e: "split-at-playhead"): void;
  (e: "ripple-delete"): void;
  (e: "add-marker"): void;
  (e: "open-media-info"): void;
}>();

const { t } = useI18n();
const bindings = computed(() => resolveBindings(props.overrides ?? {}));
const shortcutById = new Map(SHORTCUTS.map((entry) => [entry.id, entry]));

function tooltip(id: string): string {
  const definition = shortcutById.get(id);
  if (!definition) return "";
  const label = t(definition.labelKey);
  const binding = bindings.value.get(id) ?? definition.defaultBinding;
  return binding ? `${label} (${binding})` : label;
}
</script>

<template>
  <!-- Compact toolbar -->
  <div class="relative z-40 flex flex-wrap items-center gap-1.5 border-b border-border bg-bg-secondary px-3 py-2">
    <button
      class="editor-tool"
      data-testid="tool-editor.openVideo"
      :title="t('editor.openVideo')"
      :aria-label="t('editor.openVideo')"
      @click="emit('open-video')"
    >
      <Video class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.openSubtitle"
      :title="t('editor.openSubtitle')"
      :aria-label="t('editor.openSubtitle')"
      @click="emit('open-subtitle')"
    >
      <FileText class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.mediaInfo"
      :title="t('editor.mediaInfo')"
      :aria-label="t('editor.mediaInfo')"
      @click="emit('open-media-info')"
    >
      <Info class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.save"
      :title="tooltip('editor.save')"
      :aria-label="tooltip('editor.save')"
      :disabled="!props.canSave"
      @click="emit('save')"
    >
      <Save class="h-4 w-4" />
    </button>
    <span class="mx-1 h-5 w-px bg-border" />
    <button
      class="editor-tool"
      data-testid="tool-editor.undo"
      :disabled="!props.canUndo"
      :title="tooltip('editor.undo')"
      :aria-label="tooltip('editor.undo')"
      @click="emit('undo')"
    >
      <Undo2 class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.redo"
      :disabled="!props.canRedo"
      :title="tooltip('editor.redo')"
      :aria-label="tooltip('editor.redo')"
      @click="emit('redo')"
    >
      <Redo2 class="h-4 w-4" />
    </button>
    <span class="mx-1 h-5 w-px bg-border" />
    <button
      class="editor-tool"
      data-testid="tool-editor.addCue"
      :disabled="!props.canAddCue"
      :title="t('editor.addCue')"
      :aria-label="t('editor.addCue')"
      @click="emit('add-cue')"
    >
      <Plus class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.delete"
      :disabled="!props.hasSelection"
      :title="tooltip('editor.delete')"
      :aria-label="tooltip('editor.delete')"
      @click="emit('delete-selected')"
    >
      <Trash2 class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.setStartAtPlayhead"
      :disabled="!props.hasSelection"
      :title="t('editor.startAtPlayhead')"
      :aria-label="t('editor.startAtPlayhead')"
      @click="emit('set-from-playhead', 'start')"
    >
      <Scissors class="h-3.5 w-3.5" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.setEndAtPlayhead"
      :disabled="!props.hasSelection"
      :title="t('editor.endAtPlayhead')"
      :aria-label="t('editor.endAtPlayhead')"
      @click="emit('set-from-playhead', 'end')"
    >
      <Scissors class="h-3.5 w-3.5 rotate-180" />
    </button>
    <span class="mx-1 h-5 w-px bg-border" />
    <button
      class="editor-tool"
      data-testid="tool-timeline.select"
      :class="props.tool === 'select' ? 'bg-bg-hover text-text-primary' : ''"
      :title="tooltip('timeline.select')"
      :aria-label="tooltip('timeline.select')"
      :aria-pressed="props.tool === 'select'"
      @click="emit('update:tool', 'select')"
    >
      <MousePointer2 class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-timeline.razor"
      :class="props.tool === 'razor' ? 'bg-bg-hover text-text-primary' : ''"
      :title="tooltip('timeline.razor')"
      :aria-label="tooltip('timeline.razor')"
      :aria-pressed="props.tool === 'razor'"
      @click="emit('update:tool', 'razor')"
    >
      <Slice class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-timeline.snapping"
      :class="props.snapping ? 'bg-bg-hover text-text-primary' : ''"
      :title="tooltip('timeline.snapping')"
      :aria-label="tooltip('timeline.snapping')"
      :aria-pressed="props.snapping"
      @click="emit('toggle-snapping')"
    >
      <Magnet class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-timeline.splitAtPlayhead"
      :disabled="!props.canSplit"
      :title="tooltip('timeline.splitAtPlayhead')"
      :aria-label="tooltip('timeline.splitAtPlayhead')"
      @click="emit('split-at-playhead')"
    >
      <SplitSquareHorizontal class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-editor.rippleDelete"
      :disabled="!props.canRippleDelete"
      :title="tooltip('editor.rippleDelete')"
      :aria-label="tooltip('editor.rippleDelete')"
      @click="emit('ripple-delete')"
    >
      <Trash2 class="h-4 w-4" />
    </button>
    <button
      class="editor-tool"
      data-testid="tool-timeline.addMarker"
      :disabled="!props.canAddCue"
      :title="tooltip('timeline.addMarker')"
      :aria-label="tooltip('timeline.addMarker')"
      @click="emit('add-marker')"
    >
      <Flag class="h-4 w-4" />
    </button>

    <div class="ms-auto flex items-center gap-1.5">
      <!-- Subtitles tools -->
      <div class="relative">
        <button class="editor-tool" :class="{ 'bg-bg-hover text-text-primary': props.openMenu === 'subtitles' }" @click.stop="emit('open-panel', 'subtitles')">
          <FileText class="h-4 w-4" />
          {{ t("editor.subtitlesMenu") }}
          <ChevronDown class="h-3 w-3" />
        </button>
        <div v-if="props.openMenu === 'subtitles'" class="editor-menu end-0 top-full mt-1 w-56">
          <button class="editor-menu-item" @click="emit('open-sync')">
            <Wand2 class="h-4 w-4" />
            <span><b>{{ t("editor.autoSync") }}</b><small>{{ t("editor.autoSyncHint") }}</small></span>
          </button>
          <button class="editor-menu-item" @click="emit('open-clean')">
            <Check class="h-4 w-4" />
            <span><b>{{ t("editor.clean") }}</b><small>{{ t("editor.cleanHint") }}</small></span>
          </button>
          <button class="editor-menu-item" @click="emit('open-glossary')">
            <Check class="h-4 w-4" />
            <span><b>{{ t("glossary.title") }}</b><small>{{ t("glossary.hint") }}</small></span>
          </button>
          <button class="editor-menu-item" @click="emit('open-translate')">
            <Languages class="h-4 w-4" />
            <span><b>{{ t("editor.translate") }}</b><small>{{ t("editor.translateHint") }}</small></span>
          </button>
        </div>
      </div>

      <!-- Audio tools -->
      <div class="relative">
        <button class="editor-tool" :class="{ 'bg-bg-hover text-text-primary': props.openMenu === 'audio' }" @click.stop="emit('open-panel', 'audio')">
          <Mic class="h-4 w-4" />
          {{ t("editor.audioMenu") }}
          <ChevronDown class="h-3 w-3" />
        </button>
        <div v-if="props.openMenu === 'audio'" class="editor-menu end-0 top-full mt-1 w-60">
          <button class="editor-menu-item" @click="emit('open-transcribe')">
            <Mic class="h-4 w-4" />
            <span><b>{{ t("editor.speechToText") }}</b><small>{{ t("editor.speechToTextHint") }}</small></span>
          </button>
        </div>
      </div>

      <!-- View tools -->
      <div class="relative">
        <button class="editor-tool" :class="{ 'bg-bg-hover text-text-primary': props.openMenu === 'view' }" @click.stop="emit('open-panel', 'view')">
          <Settings2 class="h-4 w-4" />
          {{ t("editor.viewMenu") }}
          <ChevronDown class="h-3 w-3" />
        </button>
        <div v-if="props.openMenu === 'view'" class="editor-menu end-0 top-full mt-1 w-56">
          <label class="editor-menu-check">
            <input
              type="checkbox"
              :checked="props.panels.video"
              @change="emit('update:panel', 'video', ($event.target as HTMLInputElement).checked)"
            />
            {{ t("editor.panelVideo") }}
          </label>
          <label class="editor-menu-check">
            <input
              type="checkbox"
              :checked="props.panels.waveform"
              @change="emit('update:panel', 'waveform', ($event.target as HTMLInputElement).checked)"
            />
            {{ t("editor.panelWaveform") }}
          </label>
          <label class="editor-menu-check">
            <input
              type="checkbox"
              :checked="props.panels.sync"
              @change="emit('update:panel', 'sync', ($event.target as HTMLInputElement).checked)"
            />
            {{ t("editor.panelSync") }}
          </label>
          <label class="editor-menu-check">
            <input
              type="checkbox"
              :checked="props.panels.markers"
              @change="emit('update:panel', 'markers', ($event.target as HTMLInputElement).checked)"
            />
            {{ t("editor.panelMarkers") }}
          </label>
          <label class="editor-menu-check">
            <input
              type="checkbox"
              :checked="props.panels.chapters"
              @change="emit('update:panel', 'chapters', ($event.target as HTMLInputElement).checked)"
            />
            {{ t("editor.panelChapters") }}
          </label>
          <div class="mt-1 border-t border-border/60 px-2 py-1.5">
            <p class="mb-1 text-[10px] text-text-muted">{{ t("editor.layoutMode") }}</p>
            <div class="grid grid-cols-2 gap-1">
              <button class="editor-secondary justify-center" :class="props.layoutMode === 'timeline' ? 'border-accent text-accent' : ''" @click="emit('update:layout-mode', 'timeline')">{{ t("editor.timeline") }}</button>
              <button class="editor-secondary justify-center" :class="props.layoutMode === 'classic' ? 'border-accent text-accent' : ''" @click="emit('update:layout-mode', 'classic')">{{ t("editor.classic") }}</button>
            </div>
          </div>
        </div>
      </div>

      <button
        class="editor-tool"
        data-testid="tool-editor.mergeVideo"
        :disabled="!props.canMerge"
        :title="t('editor.mergeVideo')"
        :aria-label="t('editor.mergeVideo')"
        @click="emit('mux')"
      >
        <Package class="h-4 w-4" />
      </button>
    </div>
  </div>
  <div v-if="props.openMenu" class="fixed inset-0 z-30" @click="emit('close-menu')" />
</template>

<style scoped>
@reference "../../style.css";

.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
.editor-secondary {
  @apply inline-flex items-center rounded-md border border-border px-2 py-1 text-[11px] text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary;
}
.editor-menu {
  @apply absolute z-50 rounded-lg border border-border bg-bg-secondary p-1 shadow-xl;
}
.editor-menu-item {
  @apply flex w-full items-start gap-2 rounded-md px-2 py-2 text-start text-xs text-text-secondary hover:bg-bg-hover hover:text-text-primary;
}
.editor-menu-item span {
  @apply flex min-w-0 flex-col gap-0.5;
}
.editor-menu-item b {
  @apply font-medium text-text-primary;
}
.editor-menu-item small {
  @apply text-[10px] leading-snug text-text-muted;
}
.editor-menu-check {
  @apply flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-xs text-text-secondary hover:bg-bg-hover;
}
</style>
