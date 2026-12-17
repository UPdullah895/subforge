import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { useAppStore, type ViewName } from "./appStore";
import { i18n } from "../i18n";

export type NotificationKind =
  | "update"
  | "job_completed"
  | "job_failed"
  | "job_cancelled";

export interface AppNotification {
  id: string;
  key: string;
  kind: NotificationKind;
  title: string;
  body?: string;
  createdAt: number;
  read: boolean;
  route?: ViewName;
}

export interface JobNotice {
  jobId: string;
  file: string;
  status: "completed" | "failed" | "cancelled" | string;
  kind: "translate" | "transcribe" | string;
  message?: string;
}

const STORAGE_KEY = "subforge.notifications.v1";
const MAX_ITEMS = 50;
const TTL_MS = 30 * 24 * 60 * 60 * 1000;
const GROUP_WINDOW_MS = 1500;

function newId(): string {
  try {
    return crypto.randomUUID();
  } catch {
    return `${Date.now()}-${Math.random().toString(36).slice(2)}`;
  }
}

function validItem(value: unknown): value is AppNotification {
  if (!value || typeof value !== "object") return false;
  const item = value as Record<string, unknown>;
  return (
    typeof item.id === "string" &&
    typeof item.key === "string" &&
    typeof item.kind === "string" &&
    typeof item.title === "string" &&
    typeof item.createdAt === "number" &&
    typeof item.read === "boolean"
  );
}

function loadItems(): AppNotification[] {
  try {
    const raw = globalThis.localStorage?.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    const cutoff = Date.now() - TTL_MS;
    return parsed
      .filter(validItem)
      .filter((item) => item.createdAt >= cutoff)
      .slice(0, MAX_ITEMS);
  } catch {
    return [];
  }
}

export const useNotificationStore = defineStore("notifications", () => {
  const items = ref<AppNotification[]>(loadItems());
  const unread = computed(() => items.value.filter((item) => !item.read).length);

  let pending: JobNotice[] = [];
  let flushTimer: number | null = null;

  function persist(): void {
    try {
      globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(items.value));
    } catch {
      // Private mode / sandboxed webview: notifications stay in memory.
    }
  }

  function push(item: Omit<AppNotification, "id" | "createdAt" | "read">): void {
    if (items.value.some((existing) => existing.key === item.key)) return;
    items.value.unshift({
      ...item,
      id: newId(),
      createdAt: Date.now(),
      read: false,
    });
    items.value = items.value.slice(0, MAX_ITEMS);
    persist();
    try {
      const app = useAppStore();
      if (app.config?.system_notifications !== false && typeof Notification !== "undefined" && Notification.permission === "granted") {
        new Notification(item.title ?? "SubForge", { body: item.body ?? "" });
      }
    } catch {
      // Native notifications are best-effort.
    }
  }

  function markRead(id: string): void {
    const item = items.value.find((entry) => entry.id === id);
    if (!item) return;
    item.read = true;
    persist();
  }

  function markAllRead(): void {
    items.value.forEach((item) => {
      item.read = true;
    });
    persist();
  }

  function clear(): void {
    items.value = [];
    persist();
  }

  function notifyUpdate(version: string): void {
    push({
      key: `update-${version}`,
      kind: "update",
      title: i18n.global.t("notifications.updateTitle", { version }),
      body: i18n.global.t("notifications.updateBody"),
      route: "home",
    });
  }

  function jobTitle(notice: JobNotice): { title: string; route: ViewName; kind: NotificationKind } {
    const translate = notice.kind !== "transcribe";
    const route: ViewName = translate ? "translate" : "transcribe";
    if (notice.status === "completed") {
      return {
        title: i18n.global.t(translate ? "notifications.jobCompleted" : "notifications.transcribeCompleted"),
        route,
        kind: "job_completed",
      };
    }
    if (notice.status === "cancelled") {
      return {
        title: i18n.global.t(translate ? "notifications.jobCancelled" : "notifications.transcribeCancelled"),
        route,
        kind: "job_cancelled",
      };
    }
    return {
      title: i18n.global.t(translate ? "notifications.jobFailed" : "notifications.transcribeFailed"),
      route,
      kind: "job_failed",
    };
  }

  function flushJobs(): void {
    flushTimer = null;
    const jobs = pending;
    pending = [];
    if (jobs.length === 0) return;
    if (jobs.length === 1) {
      const job = jobs[0];
      const { title, route, kind } = jobTitle(job);
      const detail = job.message && job.message !== job.file ? ` · ${job.message}` : "";
      push({
        key: `job-${job.jobId}`,
        kind,
        title,
        body: `${job.file}${detail}`,
        route,
      });
      return;
    }
    const failed = jobs.filter((job) => job.status === "failed").length;
    const cancelled = jobs.filter((job) => job.status === "cancelled").length;
    const done = jobs.length - failed - cancelled;
    const parts = [i18n.global.t("notifications.completedCount", { count: done })];
    if (failed) parts.push(i18n.global.t("notifications.failedCount", { count: failed }));
    if (cancelled) parts.push(i18n.global.t("notifications.cancelledCount", { count: cancelled }));
    push({
      key: `jobs-${jobs.map((job) => job.jobId).sort().join(",")}`,
      kind: failed ? "job_failed" : "job_completed",
      title: i18n.global.t("notifications.jobsSummary", { count: jobs.length }),
      body: parts.join(" · "),
      route: jobs[0].kind === "transcribe" ? "transcribe" : "translate",
    });
  }

  /**
   * A 50-file batch produces 50 events; hold them briefly and show one summary
   * instead of flooding the bell.
   */
  function queueJob(notice: JobNotice): void {
    if (pending.some((job) => job.jobId === notice.jobId)) return;
    pending.push(notice);
    if (flushTimer !== null) window.clearTimeout(flushTimer);
    flushTimer = window.setTimeout(flushJobs, GROUP_WINDOW_MS);
  }

  return {
    items,
    unread,
    push,
    markRead,
    markAllRead,
    clear,
    notifyUpdate,
    queueJob,
  };
});
