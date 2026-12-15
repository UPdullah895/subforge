import { describe, it, expect, vi, beforeEach } from "vitest";
import { setActivePinia, createPinia } from "pinia";
import { useAppStore } from "./appStore";

vi.mock("../api/client", () => ({
  apiInvoke: vi.fn(),
}));

import { apiInvoke } from "../api/client";

describe("appStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("loadConfig falls back to dark theme when backend fails", async () => {
    vi.mocked(apiInvoke).mockRejectedValue(new Error("backend unavailable"));
    const store = useAppStore();
    await store.loadConfig();
    expect(store.config).toEqual({ theme: "system", language: "en" });
    expect(store.theme).toBe("system");
    expect(store.error).toBeNull();
  });

  it("loadConfig applies theme from backend", async () => {
    vi.mocked(apiInvoke).mockResolvedValue({ theme: "light" });
    const store = useAppStore();
    await store.loadConfig();
    expect(store.theme).toBe("light");
  });

  it("saveConfig sets error when backend fails", async () => {
    vi.mocked(apiInvoke)
      .mockResolvedValueOnce({ theme: "dark" }) // loadConfig
      .mockRejectedValueOnce(new Error("disk full")); // saveConfig
    const store = useAppStore();
    await store.loadConfig();
    await store.saveConfig();
    expect(store.error).toMatch(/Failed to save settings/);
  });

  it("toggleTheme switches between dark and light", async () => {
    vi.mocked(apiInvoke).mockResolvedValue({ theme: "dark" });
    const store = useAppStore();
    await store.loadConfig();
    await store.toggleTheme();
    expect(store.theme).toBe("light");
    await store.toggleTheme();
    expect(store.theme).toBe("dark");
  });

  it("loadToolStatus stores the statuses from get_tool_status", async () => {
    const rows = [{ id: "ffmpeg", source: "bundled", path: "/x", version: "7", error: null }];
    vi.mocked(apiInvoke).mockResolvedValue(rows);
    const store = useAppStore();
    await store.loadToolStatus();
    expect(apiInvoke).toHaveBeenCalledWith("get_tool_status");
    expect(store.toolStatus).toEqual(rows);
  });

  function stubSystemTheme(matches: boolean) {
    let listener: ((event: MediaQueryListEvent) => void) | undefined;
    const media = {
      matches,
      addEventListener: vi.fn(
        (_event: string, callback: (event: MediaQueryListEvent) => void) => {
          listener = callback;
        }
      ),
      removeEventListener: vi.fn(),
    };
    vi.stubGlobal("matchMedia", vi.fn(() => media));
    return {
      fire(next: boolean) {
        listener?.({ matches: next } as MediaQueryListEvent);
      },
    };
  }

  it("resolvedTheme follows a light system preference by default", () => {
    stubSystemTheme(true);
    try {
      const store = useAppStore();
      expect(store.theme).toBe("system");
      expect(store.resolvedTheme).toBe("light");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("resolvedTheme follows a dark system preference by default", () => {
    stubSystemTheme(false);
    try {
      const store = useAppStore();
      expect(store.theme).toBe("system");
      expect(store.resolvedTheme).toBe("dark");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("resolvedTheme updates live when the system preference changes", () => {
    const media = stubSystemTheme(false);
    try {
      const store = useAppStore();
      expect(store.resolvedTheme).toBe("dark");
      media.fire(true);
      expect(store.resolvedTheme).toBe("light");
      media.fire(false);
      expect(store.resolvedTheme).toBe("dark");
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
