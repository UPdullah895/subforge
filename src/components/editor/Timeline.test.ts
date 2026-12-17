import { afterEach, beforeEach, describe, it, expect, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { i18n } from "../../i18n";
import { visibleRange } from "../../utils/timelineMath";
import Timeline from "./Timeline.vue";

vi.mock("../../utils/timelineMath", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../utils/timelineMath")>();
  return { ...actual, visibleRange: vi.fn(actual.visibleRange) };
});

const baseProps = {
  peaks: [] as number[],
  sampleMs: 20,
  durationMs: 20_000,
  cues: [
    { id: "cue-a", startMs: 1000, endMs: 2000, text: "Hello" },
    { id: "cue-b", startMs: 8000, endMs: 9000, text: "World" },
  ],
  chapters: [{ id: "ch-1", timeMs: 5000, title: "Intro" }],
  markers: [{ id: "mk-1", timeMs: 5000, label: "Mark" }],
  currentMs: 0,
  selectedId: null as string | null,
  zoom: 100,
  videoTitle: "clip.mp4",
  tool: "select" as "select" | "razor",
  snapping: true,
};

function mountTimeline(overrides: Record<string, unknown> = {}) {
  return mount(Timeline, {
    props: { ...baseProps, ...overrides },
    global: { plugins: [i18n] },
  });
}

function fire(target: EventTarget, type: string, init: MouseEventInit = {}) {
  target.dispatchEvent(new MouseEvent(type, { bubbles: true, ...init }));
}

describe("Timeline", () => {
  let canvasSpy: ReturnType<typeof vi.spyOn>;
  beforeEach(() => {
    canvasSpy = vi
      .spyOn(HTMLCanvasElement.prototype, "getContext")
      .mockReturnValue(null);
  });
  afterEach(() => canvasSpy.mockRestore());

  it("renders only the cues inside the viewport", () => {
    const w = mountTimeline({ zoom: 200 });
    expect(w.findAll(".subtitle-clip")).toHaveLength(1);
    expect(w.find(".subtitle-clip").text()).toContain("Hello");
  });

  it("razor clicks emit split-cue at the click position", async () => {
    const w = mountTimeline({ tool: "razor" });
    expect(w.find(".razor-tool").exists()).toBe(true);
    fire(w.get(".subtitle-clip").element, "pointerdown", { clientX: 150 });
    await nextTick();
    expect(w.emitted("split-cue")).toEqual([[{ id: "cue-a", atMs: 1500 }]]);
  });

  it("snaps a moved clip to the playhead and shows a guide, unless Alt is held", async () => {
    const w = mountTimeline({ currentMs: 3000 });
    fire(w.get(".subtitle-clip").element, "pointerdown", { clientX: 100 });
    await nextTick();
    fire(window, "pointermove", { clientX: 295 });
    await nextTick();
    expect(w.find(".snap-guide").exists()).toBe(true);
    fire(window, "pointerup");
    await nextTick();
    expect(w.find(".snap-guide").exists()).toBe(false);
    expect(w.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 3000, endMs: 4000 }],
    ]);

    const w2 = mountTimeline({ currentMs: 3000 });
    fire(w2.get(".subtitle-clip").element, "pointerdown", { clientX: 100 });
    fire(window, "pointermove", { clientX: 295, altKey: true });
    await nextTick();
    expect(w2.find(".snap-guide").exists()).toBe(false);
    fire(window, "pointerup");
    await nextTick();
    expect(w2.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 2950, endMs: 3950 }],
    ]);
  });

  it("emits add-marker on ruler double-click and seeks when a marker flag is clicked", async () => {
    const w = mountTimeline();
    fire(w.get(".ruler").element, "dblclick", { clientX: 120 });
    await nextTick();
    expect(w.emitted("add-marker")).toEqual([[1200]]);
    fire(w.get(".marker-flag").element, "pointerdown", { clientX: 0 });
    await nextTick();
    expect(w.emitted("seek")).toEqual([[5000]]);
  });

  it("moves the viewport from the minimap and emits viewport-change", async () => {
    const w = mountTimeline();
    const minimap = w.get(".minimap");
    Object.defineProperty(minimap.element, "getBoundingClientRect", {
      value: () => ({
        left: 0,
        width: 1000,
        top: 0,
        height: 30,
        right: 1000,
        bottom: 30,
        x: 0,
        y: 0,
        toJSON: () => ({}),
      }),
    });
    fire(minimap.element, "pointerdown", { clientX: 800 });
    await nextTick();
    const changes = w.emitted("viewport-change") as Array<[{ startMs: number; endMs: number }]>;
    expect(changes.length).toBeGreaterThan(0);
    expect(changes[changes.length - 1][0].startMs).toBeGreaterThan(0);
  });

  it("zooms at the pointer with Ctrl+wheel and emits zoom-to-selection", async () => {
    const w = mountTimeline({ selectedId: "cue-a" });
    w.get(".ruler").element.dispatchEvent(
      new WheelEvent("wheel", { deltaY: -100, ctrlKey: true, clientX: 300, bubbles: true })
    );
    await nextTick();
    const zoomEvents = w.emitted("update:zoom") as Array<[number]>;
    expect(zoomEvents).toHaveLength(1);
    expect(zoomEvents[0][0]).toBeGreaterThan(100);
    await w.find(".zoom-to-selection").trigger("click");
    expect(w.emitted("zoom-to-selection")).toHaveLength(1);
  });

  it("keeps the render path bounded with 3000 cues and calls visibleRange", async () => {
    const cues = Array.from({ length: 3000 }, (_, index) => {
      const startMs = Math.round((index / 3000) * 7_200_000);
      return {
        id: `cue-${index}`,
        startMs,
        endMs: startMs + 1200,
        text: `Cue ${index}`,
      };
    });
    vi.mocked(visibleRange).mockClear();
    const filterSpy = vi.spyOn(Array.prototype, "filter");
    const w = mountTimeline({
      cues,
      durationMs: 7_200_000,
      currentMs: 3_600_000,
      zoom: 45,
    });
    await nextTick();
    expect(w.findAll(".subtitle-clip").length).toBeLessThan(200);
    expect(vi.mocked(visibleRange)).toHaveBeenCalled();
    const largeFilter = filterSpy.mock.contexts.some(
      (context) => Array.isArray(context) && context.length >= 3000
    );
    expect(largeFilter).toBe(false);
    filterSpy.mockRestore();
    w.unmount();
  });

  it("caps the minimap marks for a long episode", async () => {
    const cues = Array.from({ length: 3000 }, (_, index) => {
      const startMs = Math.round((index / 3000) * 7_200_000);
      return { id: `cue-${index}`, startMs, endMs: startMs + 1200, text: `Cue ${index}` };
    });
    const w = mountTimeline({
      cues,
      durationMs: 7_200_000,
      currentMs: 0,
      zoom: 45,
    });
    await nextTick();
    expect(w.findAll(".minimap-tick.cue-tick").length).toBeLessThanOrEqual(240);
    w.unmount();
  });

  it("keeps a drag stable across several pointer moves", async () => {
    const w = mountTimeline({ currentMs: 0 });
    fire(w.get(".subtitle-clip").element, "pointerdown", { clientX: 100 });
    await nextTick();
    fire(window, "pointermove", { clientX: 150 });
    fire(window, "pointermove", { clientX: 220 });
    fire(window, "pointermove", { clientX: 295 });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();

    const w2 = mountTimeline({ currentMs: 0 });
    fire(w2.get(".subtitle-clip").element, "pointerdown", { clientX: 100 });
    fire(window, "pointermove", { clientX: 295 });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();

    expect(w.emitted("update-cue")).toHaveLength(1);
    expect(w.emitted("update-cue")).toEqual(w2.emitted("update-cue"));
    expect(w.emitted("update-cue")).toEqual([[{ id: "cue-a", startMs: 2950, endMs: 3950 }]]);
  });

  it("clamps resized clips to a 50 ms minimum length", async () => {
    const w = mountTimeline({ snapping: false });
    fire(w.get(".clip-edge.start").element, "pointerdown", { clientX: 0 });
    fire(window, "pointermove", { clientX: 2000 });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();
    expect(w.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 1950, endMs: 2000 }],
    ]);

    const w2 = mountTimeline({ snapping: false });
    fire(w2.get(".clip-edge.end").element, "pointerdown", { clientX: 200 });
    fire(window, "pointermove", { clientX: -2000 });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();
    expect(w2.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 1000, endMs: 1050 }],
    ]);
  });

  it("bypasses snapping while resizing when Alt is held", async () => {
    const w = mountTimeline();
    fire(w.get(".clip-edge.end").element, "pointerdown", { clientX: 200 });
    fire(window, "pointermove", { clientX: 795 });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();
    expect(w.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 1000, endMs: 8000 }],
    ]);

    const w2 = mountTimeline();
    fire(w2.get(".clip-edge.end").element, "pointerdown", { clientX: 200 });
    fire(window, "pointermove", { clientX: 795, altKey: true });
    await nextTick();
    fire(window, "pointerup");
    await nextTick();
    expect(w2.emitted("update-cue")).toEqual([
      [{ id: "cue-a", startMs: 1000, endMs: 7950 }],
    ]);
  });

  it("emits remove-marker on a marker context menu", async () => {
    const w = mountTimeline();
    await w.get(".marker-flag").trigger("contextmenu");
    expect(w.emitted("remove-marker")).toEqual([["mk-1"]]);
  });

  it("uses the configured seek lead-in and never seeks below zero", async () => {
    const w = mountTimeline();
    await w.get(".subtitle-clip").trigger("dblclick");
    expect(w.emitted("seek")).toEqual([[500]]);

    const w2 = mountTimeline({ seekLeadMs: 1000 });
    await w2.get(".subtitle-clip").trigger("dblclick");
    expect(w2.emitted("seek")).toEqual([[0]]);
  });
});

