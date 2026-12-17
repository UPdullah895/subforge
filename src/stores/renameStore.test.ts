import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useRenameStore } from "./renameStore";

describe("renameStore manual season ranges", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it("detects episode-only names and adds a season from the range", async () => {
    const store = useRenameStore();
    await store.suggestManualSetup([
      "/tv/Show - 01.mkv",
      "/tv/Show - 02.mkv",
    ]);
    expect(store.manualInputPattern).toBe("- {e} -");

    store.manualPatternName = "Show";
    store.manualSeasonRules = [
      { season: 1, from: 1, to: 120, start: 1 },
      { season: 2, from: 121, to: 200, start: 1 },
    ];
    await store.applyManualPattern([
      "/tv/Show - 01.mkv",
      "/tv/Show - 121.mkv",
    ]);

    expect(store.manualNames["/tv/Show - 01.mkv"]).toBe("Show - S01E01");
    expect(store.manualNames["/tv/Show - 121.mkv"]).toBe("Show - S02E01");
  });

  it("renumbers a season range from its configured start", async () => {
    const store = useRenameStore();
    store.manualPatternName = "Show";
    store.manualInputPattern = "S{s}E{e}";
    store.manualSeasonRules = [
      { season: 1, from: 1, to: 12, start: 1 },
      { season: 2, from: 1, to: 24, start: 101 },
    ];

    await store.applyManualPattern([
      "/tv/Show.S02E03.mkv",
      "/tv/Show.S01E05.mkv",
    ]);

    expect(store.manualNames["/tv/Show.S02E03.mkv"]).toBe("Show - S02E103");
    expect(store.manualNames["/tv/Show.S01E05.mkv"]).toBe("Show - S01E05");
  });

  it("falls back to sequential numbering for names without an episode", async () => {
    const store = useRenameStore();
    store.manualPatternName = "Show";
    store.manualInputPattern = "auto";
    store.manualFallbackStart = 5;
    store.manualSeasonRules = [{ season: 1, from: 5, to: 6, start: 1 }];

    await store.applyManualPattern(["/tv/part-a.mkv", "/tv/part-b.mkv"]);

    expect(store.manualNames["/tv/part-a.mkv"]).toBe("Show - S01E01");
    expect(store.manualNames["/tv/part-b.mkv"]).toBe("Show - S01E02");
  });
});
