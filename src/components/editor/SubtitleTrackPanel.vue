<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown, HelpCircle } from "lucide-vue-next";

const props = defineProps<{
  meta: {
    language: string;
    name: string;
    default: boolean;
    forced: boolean;
    hearingImpaired: boolean;
    visualImpaired: boolean;
    commentary: boolean;
    originalLanguage: boolean;
    textDescriptions: boolean;
  };
}>();
const { t } = useI18n();
const emit = defineEmits<{ (e: "change", key: keyof typeof props.meta, value: string | boolean): void }>();
const collapsed = ref(true);
const flags = [
  { key: "hearingImpaired", labelKey: "editor.muxFlagHearing" },
  { key: "visualImpaired", labelKey: "editor.muxFlagVisual" },
  { key: "commentary", labelKey: "editor.muxFlagCommentary" },
  { key: "originalLanguage", labelKey: "editor.muxFlagOriginal" },
  { key: "textDescriptions", labelKey: "editor.muxFlagDescriptions" },
] as const;
</script>

<template>
  <section class="rounded-lg border border-border bg-bg-secondary p-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="flex items-center gap-1.5 text-sm font-semibold text-text-primary">
        {{ t("editor.subtitleTrackProperties") }}
        <span class="font-normal text-text-muted" :title="t('editor.subtitleTrackPropertiesHint')"><HelpCircle class="h-3.5 w-3.5" /></span>
      </h2>
      <button class="editor-tool !h-7 !px-1" :title="t('editor.collapseSection')" :aria-expanded="!collapsed" @click="collapsed = !collapsed">
        <ChevronDown class="h-3.5 w-3.5 transition-transform" :class="{ '-rotate-90': collapsed }" />
      </button>
    </div>
    <div v-show="!collapsed" class="mt-3 space-y-2.5 text-[11px]">
      <div class="grid grid-cols-2 gap-2">
        <label class="space-y-1 text-text-secondary">
          <span>{{ t("editor.language") }}</span>
          <input :value="props.meta.language" class="w-full rounded border border-border bg-bg-primary px-2 py-1 font-mono text-xs text-text-primary outline-none focus:border-accent" list="subtitle-track-languages" placeholder="ara" @input="emit('change', 'language', ($event.target as HTMLInputElement).value)" />
        </label>
        <label class="space-y-1 text-text-secondary">
          <span>{{ t("editor.trackName") }}</span>
          <input :value="props.meta.name" class="w-full rounded border border-border bg-bg-primary px-2 py-1 text-xs text-text-primary outline-none focus:border-accent" dir="auto" @input="emit('change', 'name', ($event.target as HTMLInputElement).value)" />
        </label>
      </div>
      <div class="flex flex-wrap gap-x-4 gap-y-1.5 text-text-secondary">
        <label class="inline-flex items-center gap-1.5"><input :checked="props.meta.default" type="checkbox" @change="emit('change', 'default', ($event.target as HTMLInputElement).checked)" /> {{ t("editor.defaultTrack") }}</label>
        <label class="inline-flex items-center gap-1.5"><input :checked="props.meta.forced" type="checkbox" @change="emit('change', 'forced', ($event.target as HTMLInputElement).checked)" /> {{ t("editor.muxForced") }}</label>
        <label v-for="flag in flags" :key="flag.key" class="inline-flex items-center gap-1.5">
          <input :checked="props.meta[flag.key]" type="checkbox" @change="emit('change', flag.key, ($event.target as HTMLInputElement).checked)" />
          {{ t(flag.labelKey) }}
        </label>
      </div>
    </div>
    <datalist id="subtitle-track-languages">
      <option v-for="code in ['ara', 'eng', 'fre', 'ger', 'spa', 'ita', 'por', 'tur', 'rus', 'jpn', 'kor', 'chi', 'hin', 'urd', 'per']" :key="code" :value="code" />
    </datalist>
  </section>
</template>

<style scoped>
@reference "../../style.css";
.editor-tool {
  @apply inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-xs text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary disabled:pointer-events-none disabled:opacity-40;
}
</style>
