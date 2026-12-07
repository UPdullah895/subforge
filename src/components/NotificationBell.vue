<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  AlertTriangle,
  Bell,
  CheckCircle2,
  Download,
  RefreshCw,
  X,
} from "lucide-vue-next";
import { useNotificationStore, type AppNotification } from "../stores/notificationStore";
import { useAppStore } from "../stores/appStore";

const { t, locale } = useI18n();
const notifications = useNotificationStore();
const app = useAppStore();

const open = ref(false);
const root = ref<HTMLElement | null>(null);
const button = ref<HTMLButtonElement | null>(null);

function iconFor(kind: AppNotification["kind"]) {
  if (kind === "update") return Download;
  if (kind === "job_failed") return AlertTriangle;
  if (kind === "job_cancelled") return RefreshCw;
  return CheckCircle2;
}

function toneFor(kind: AppNotification["kind"]): string {
  if (kind === "update") return "text-accent";
  if (kind === "job_failed") return "text-error";
  if (kind === "job_cancelled") return "text-text-muted";
  return "text-success";
}

function relativeTime(epoch: number): string {
  const seconds = Math.round(epoch / 1000 - Date.now() / 1000);
  const abs = Math.abs(seconds);
  const formatter = new Intl.RelativeTimeFormat(locale.value, { numeric: "auto" });
  if (abs < 60) return formatter.format(seconds, "second");
  if (abs < 3600) return formatter.format(Math.round(seconds / 60), "minute");
  if (abs < 86400) return formatter.format(Math.round(seconds / 3600), "hour");
  return formatter.format(Math.round(seconds / 86400), "day");
}

function toggle(): void {
  open.value = !open.value;
}

function close(returnFocus = false): void {
  open.value = false;
  if (returnFocus) button.value?.focus();
}

function select(item: AppNotification): void {
  notifications.markRead(item.id);
  if (item.route) app.navigate(item.route);
  close(true);
}

function markAll(): void {
  notifications.markAllRead();
}

function clearAll(): void {
  if (!confirm(t("notifications.clearConfirm"))) return;
  notifications.clear();
}

function onDocumentClick(event: MouseEvent): void {
  if (!open.value) return;
  if (root.value && !root.value.contains(event.target as Node)) close();
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape" && open.value) close(true);
}

onMounted(() => {
  document.addEventListener("mousedown", onDocumentClick);
  document.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  document.removeEventListener("mousedown", onDocumentClick);
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div ref="root" class="relative flex items-center">
    <button
      ref="button"
      class="relative flex h-full w-10 items-center justify-center text-text-secondary transition-colors hover:bg-bg-hover hover:text-text-primary"
      :aria-label="t('notifications.bell', { count: notifications.unread })"
      :aria-expanded="open"
      aria-haspopup="menu"
      @click="toggle"
    >
      <Bell class="h-4 w-4" />
      <span
        v-if="notifications.unread > 0"
        class="absolute end-1 top-1 flex min-w-[15px] items-center justify-center rounded-full bg-accent px-1 text-[9px] font-semibold leading-4 text-white"
      >
        {{ notifications.unread > 9 ? "9+" : notifications.unread }}
      </span>
    </button>

    <div
      v-if="open"
      class="absolute top-full right-0 z-50 mt-1 w-80 overflow-hidden rounded-lg border border-border bg-bg-secondary shadow-xl"
      role="menu"
    >
      <div class="flex items-center justify-between border-b border-border px-3 py-2">
        <span class="text-xs font-semibold text-text-primary">{{ t("notifications.title") }}</span>
        <div class="flex items-center gap-2">
          <button
            v-if="notifications.unread > 0"
            class="text-[11px] text-accent hover:underline"
            @click="markAll"
          >
            {{ t("notifications.markAll") }}
          </button>
          <button
            v-if="notifications.items.length > 0"
            class="text-[11px] text-text-muted hover:text-text-primary"
            @click="clearAll"
          >
            {{ t("notifications.clear") }}
          </button>
        </div>
      </div>

      <p v-if="notifications.items.length === 0" class="px-3 py-8 text-center text-xs text-text-muted">
        {{ t("notifications.empty") }}
      </p>

      <ul v-else class="max-h-96 divide-y divide-border overflow-y-auto" role="list">
        <li v-for="item in notifications.items" :key="item.id">
          <button
            class="flex w-full items-start gap-2.5 px-3 py-2.5 text-start transition-colors hover:bg-bg-hover"
            role="menuitem"
            @click="select(item)"
          >
            <component :is="iconFor(item.kind)" :class="['mt-0.5 h-4 w-4 shrink-0', toneFor(item.kind)]" />
            <span class="min-w-0 flex-1">
              <span class="flex items-center gap-1.5">
                <span class="truncate text-xs font-medium text-text-primary">{{ item.title }}</span>
                <span v-if="!item.read" class="h-1.5 w-1.5 shrink-0 rounded-full bg-accent" />
              </span>
              <span v-if="item.body" class="mt-0.5 block truncate text-[11px] text-text-secondary" dir="auto">
                {{ item.body }}
              </span>
              <span class="mt-0.5 block text-[10px] text-text-muted">{{ relativeTime(item.createdAt) }}</span>
            </span>
          </button>
        </li>
      </ul>

      <button
        class="flex w-full items-center justify-center gap-1 border-t border-border px-3 py-2 text-[11px] text-text-muted transition-colors hover:bg-bg-hover hover:text-text-primary"
        @click="close(true)"
      >
        <X class="h-3 w-3" />
        {{ t("notifications.close") }}
      </button>
    </div>
  </div>
</template>
