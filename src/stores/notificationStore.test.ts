import { beforeEach, afterEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useNotificationStore } from "./notificationStore";

function memoryStorage(): Storage {
  const data = new Map<string, string>();
  return {
    get length() {
      return data.size;
    },
    clear: () => data.clear(),
    getItem: (key: string) => data.get(key) ?? null,
    key: (index: number) => Array.from(data.keys())[index] ?? null,
    removeItem: (key: string) => void data.delete(key),
    setItem: (key: string, value: string) => void data.set(key, value),
  } as Storage;
}

describe("notification store", () => {
  beforeEach(() => {
    vi.stubGlobal("localStorage", memoryStorage());
    setActivePinia(createPinia());
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("deduplicates by key and tracks unread", () => {
    const store = useNotificationStore();
    store.push({ key: "update-0.4.5", kind: "update", title: "Update", route: "home" });
    store.push({ key: "update-0.4.5", kind: "update", title: "Update again", route: "home" });
    expect(store.items).toHaveLength(1);
    expect(store.unread).toBe(1);
    store.markRead(store.items[0].id);
    expect(store.unread).toBe(0);
  });

  it("groups a burst of jobs into one notification", () => {
    const store = useNotificationStore();
    store.queueJob({ jobId: "1", file: "a.srt", status: "completed", kind: "translate" });
    store.queueJob({ jobId: "2", file: "b.srt", status: "failed", kind: "translate" });
    expect(store.items).toHaveLength(0);
    vi.advanceTimersByTime(1600);
    expect(store.items).toHaveLength(1);
    expect(store.items[0].title).toContain("2");
    expect(store.items[0].kind).toBe("job_failed");
  });

  it("persists and prunes expired items", () => {
    const store = useNotificationStore();
    store.push({ key: "one", kind: "job_completed", title: "Done" });
    const saved = JSON.parse(localStorage.getItem("subforge.notifications.v1") || "[]");
    expect(saved).toHaveLength(1);

    const old = Date.now() - 40 * 24 * 60 * 60 * 1000;
    localStorage.setItem(
      "subforge.notifications.v1",
      JSON.stringify([{ id: "old", key: "old", kind: "update", title: "Old", createdAt: old, read: false }])
    );
    setActivePinia(createPinia());
    const fresh = useNotificationStore();
    expect(fresh.items).toHaveLength(0);
  });
});
