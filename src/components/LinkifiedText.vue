<script setup lang="ts">
import { computed } from "vue";
import { ExternalLink } from "lucide-vue-next";
import { openExternal } from "../utils/openExternal";

const props = defineProps<{ text: string }>();

// Only linkify real URLs or well-known bare domains. Keeping the allow-list
// narrow stops file names such as "subtitle.srt" from becoming fake links.
const URL_PATTERN =
  /(https?:\/\/[^\s<>"']+|(?:[a-z0-9-]+\.)+(?:com|dev|org|io|ai|app|google)(?:\/[^\s<>"']*)?)/gi;

interface Part {
  text: string;
  url?: string;
}

const parts = computed<Part[]>(() => {
  const out: Part[] = [];
  let last = 0;
  for (const match of props.text.matchAll(URL_PATTERN)) {
    const index = match.index ?? 0;
    const raw = match[0];
    // Sentence punctuation after a URL is not part of it.
    const trimmed = raw.replace(/[.,;:!?)\]]+$/, "");
    const suffix = raw.slice(trimmed.length);
    if (index > last) out.push({ text: props.text.slice(last, index) });
    const url = /^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`;
    out.push({ text: trimmed, url });
    if (suffix) out.push({ text: suffix });
    last = index + raw.length;
  }
  if (last < props.text.length) out.push({ text: props.text.slice(last) });
  return out;
});

async function open(url: string): Promise<void> {
  await openExternal(url);
}
</script>

<template>
  <span class="whitespace-pre-line">
    <template v-for="(part, index) in parts" :key="index">
      <a
        v-if="part.url"
        :href="part.url"
        :title="part.url"
        target="_blank"
        rel="noopener noreferrer"
        class="inline-flex items-center gap-0.5 text-accent underline underline-offset-2 hover:opacity-80"
        @click.prevent="open(part.url)"
      >
        {{ part.text }}
        <ExternalLink class="inline h-3 w-3 shrink-0" aria-hidden="true" />
      </a>
      <template v-else>{{ part.text }}</template>
    </template>
  </span>
</template>
