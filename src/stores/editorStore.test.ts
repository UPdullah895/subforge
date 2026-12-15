import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

const invoke = vi.fn();

vi.mock("../api/client", () => ({
  apiInvoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));

import { useEditorStore } from "./editorStore";

const subtitle = {
  path: "/tmp/movie.ar.srt",
  format: "srt",
  encoding: "utf-8",
  bom: false,
  warnings: [],
  cues: [
    { id: "cue-0", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "Hello", comment: false },
    { id: "cue-1", sourceIndex: 1, startMs: 3000, endMs: 4500, text: "World", comment: false },
  ],
};

describe("editor store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invoke.mockReset();
  });

  it("loads a subtitle and tracks dirty state from the saved checkpoint", async () => {
    invoke.mockResolvedValueOnce(subtitle);
    const store = useEditorStore();
    await store.openSubtitle("/tmp/movie.ar.srt");
    expect(store.cues).toHaveLength(2);
    expect(store.subtitleFormat).toBe("srt");
    expect(store.dirty).toBe(false);
    store.editCue("cue-0", { text: "Hi" });
    expect(store.dirty).toBe(true);
    store.undo();
    expect(store.dirty).toBe(false);
    expect(store.cues[0].text).toBe("Hello");
  });

  it("clamps negative offsets and keeps cue order", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 100, endMs: 300, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 400, endMs: 600, text: "b", comment: false },
    ];
    store.offset(-250);
    expect(store.cues[0].startMs).toBe(0);
    expect(store.cues[0].endMs).toBe(50);
    expect(store.cues[1].startMs).toBe(150);
    store.undo();
    expect(store.cues[0].startMs).toBe(100);
  });

  it("adds and deletes cues with undo", () => {
    const store = useEditorStore();
    store.setCurrent(5000);
    const cue = store.addCue();
    expect(store.cues).toHaveLength(1);
    expect(cue.startMs).toBe(5000);
    expect(store.selectedId).toBe(cue.id);
    store.deleteCue(cue.id);
    expect(store.cues).toHaveLength(0);
    store.undo();
    expect(store.cues).toHaveLength(1);
  });

  it("retimes cues for a frame-rate correction and can clear the document", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "a", comment: false },
    ];
    store.retime(25, 23.976);
    expect(store.cues[0].startMs).toBe(1043);
    expect(store.cues[0].endMs).toBe(2085);
    store.clearSubtitles();
    expect(store.cues).toHaveLength(0);
    expect(store.subtitlePath).toBeNull();
  });

  it("adds, renames and removes chapters", () => {
    const store = useEditorStore();
    store.setCurrent(12_000);
    store.addChapter();
    expect(store.chapters).toHaveLength(1);
    expect(store.chapters[0].timeMs).toBe(12_000);
    store.renameChapter(store.chapters[0].id, "Intro");
    expect(store.chapters[0].title).toBe("Intro");
    store.removeChapter(store.chapters[0].id);
    expect(store.chapters).toHaveLength(0);
  });

  it("saves ordered cues and clears dirty", async () => {
    const store = useEditorStore();
    store.subtitlePath = "/tmp/movie.ar.srt";
    store.cues = [
      { id: "b", sourceIndex: 1, startMs: 4000, endMs: 5000, text: "b", comment: false },
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "a", comment: false },
    ];
    invoke.mockImplementationOnce(async (_cmd: string, args: Record<string, unknown>) => {
      const request = args.request as Record<string, unknown>;
      return {
        path: request.path,
        format: request.format,
        encoding: "utf-8",
        bom: false,
        warnings: [],
        cues: (request.cues as Array<Record<string, unknown>>).map((cue, index) => ({
          id: String(cue.id),
          sourceIndex: index,
          startMs: cue.startMs,
          endMs: cue.endMs,
          text: cue.text,
          comment: false,
        })),
      };
    });
    await store.save();
    const request = invoke.mock.calls[0][1].request as Record<string, unknown>;
    expect((request.cues as Array<{ startMs: number }>)[0].startMs).toBe(1000);
    expect(store.dirty).toBe(false);
  });

  it("splits a cue at the playhead with one undo entry", () => {
    const store = useEditorStore();
    store.cues = [
      {
        id: "cue-a",
        sourceIndex: 7,
        startMs: 1000,
        endMs: 5000,
        text: "Hello brave world",
        comment: true,
      },
    ];
    const second = store.splitCue("cue-a", 3000);
    expect(second).not.toBeNull();
    expect(store.cues).toHaveLength(2);
    expect(store.cues[0]).toMatchObject({
      id: "cue-a",
      sourceIndex: 7,
      startMs: 1000,
      endMs: 3000,
      text: "Hello brave",
      comment: true,
    });
    expect(store.cues[1]).toMatchObject({
      sourceIndex: 7,
      startMs: 3000,
      endMs: 5000,
      text: " world",
      comment: true,
    });
    store.undo();
    expect(store.cues).toEqual([
      {
        id: "cue-a",
        sourceIndex: 7,
        startMs: 1000,
        endMs: 5000,
        text: "Hello brave world",
        comment: true,
      },
    ]);
  });

  it("rejects a split outside a cue and keeps text without whitespace whole", () => {
    const store = useEditorStore();
    store.cues = [
      {
        id: "cue-a",
        sourceIndex: 0,
        startMs: 1000,
        endMs: 2000,
        text: "Hello",
        comment: false,
      },
    ];
    expect(store.splitCue("cue-a", 1000)).toBeNull();
    expect(store.splitCue("cue-a", 2000)).toBeNull();
    expect(store.splitCue("cue-a", 2500)).toBeNull();
    expect(store.splitCue("missing", 1500)).toBeNull();
    expect(store.cues).toHaveLength(1);
    expect(store.canUndo).toBe(false);
    expect(store.splitCue("cue-a", 1500)).not.toBeNull();
    expect(store.cues[0].text).toBe("Hello");
    expect(store.cues[1].text).toBe("");
  });

  it("ripple deletes cues and closes the gap on later cues, clamped at zero", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 0, endMs: 1000, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 1000, endMs: 2000, text: "b", comment: false },
      { id: "c", sourceIndex: 2, startMs: 2500, endMs: 3000, text: "c", comment: false },
    ];
    const removed = store.rippleDelete(["a", "b"]);
    expect(removed).toBe(2);
    expect(store.cues).toHaveLength(1);
    expect(store.cues[0]).toMatchObject({ id: "c", startMs: 500, endMs: 1000 });
    store.undo();
    expect(store.cues.map((cue) => cue.startMs)).toEqual([0, 1000, 2500]);
    expect(store.rippleDelete([])).toBe(0);
    expect(store.cues[0]).toMatchObject({ startMs: 0, endMs: 1000 });
  });

  it("ripple delete clamps shifted cues at zero", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 1500, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 1200, endMs: 1800, text: "b", comment: false },
      { id: "c", sourceIndex: 2, startMs: 1900, endMs: 2200, text: "c", comment: false },
    ];
    expect(store.rippleDelete(["a"])).toBe(1);
    expect(store.cues[0]).toMatchObject({ id: "b", startMs: 700, endMs: 1300 });
    expect(store.cues[1]).toMatchObject({ id: "c", startMs: 1400, endMs: 1700 });
  });

  it("adds markers with undo and removes them undoably", () => {
    const store = useEditorStore();
    store.addMarker(4000);
    store.addMarker(1000, "Intro");
    expect(store.markers.map((marker) => marker.timeMs)).toEqual([1000, 4000]);
    expect(store.markers[0].label).toBe("Intro");
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.markers.map((marker) => marker.timeMs)).toEqual([4000]);
    store.undo();
    expect(store.markers).toHaveLength(0);
    expect(store.canUndo).toBe(false);

    const id = store.addMarker(2500, "Opening").id;
    store.removeMarker(id);
    expect(store.markers).toHaveLength(0);
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.markers).toHaveLength(1);
    expect(store.markers[0]).toMatchObject({ timeMs: 2500, label: "Opening" });
  });

  it("converts a marker to a chapter as one undoable step", () => {
    const store = useEditorStore();
    const marker = store.addMarker(6000, "End");
    store.convertMarkerToChapter(marker.id);
    expect(store.markers).toHaveLength(0);
    expect(store.chapters).toHaveLength(1);
    expect(store.chapters[0]).toMatchObject({ timeMs: 6000, title: "End" });
    store.undo();
    expect(store.markers).toHaveLength(1);
    expect(store.markers[0]).toMatchObject({ timeMs: 6000, label: "End" });
    expect(store.chapters).toHaveLength(0);
  });

  it("deletes many cues with one undo entry and restores the selection", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 0, endMs: 1000, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 1000, endMs: 2000, text: "b", comment: false },
      { id: "c", sourceIndex: 2, startMs: 2000, endMs: 3000, text: "c", comment: false },
    ];
    store.select("b");
    store.deleteCues(["a", "b"]);
    expect(store.cues.map((cue) => cue.id)).toEqual(["c"]);
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues.map((cue) => cue.id)).toEqual(["a", "b", "c"]);
    expect(store.selectedId).toBe("b");
    expect(store.canUndo).toBe(false);
  });

  it("shifts many cues with one undo entry and ignores a no-op shift", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 100, endMs: 300, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 400, endMs: 600, text: "b", comment: false },
    ];
    store.shiftCues(["a", "b"], -200);
    expect(store.cues[0]).toMatchObject({ startMs: 0, endMs: 100 });
    expect(store.cues[1]).toMatchObject({ startMs: 200, endMs: 400 });
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues.map((cue) => cue.startMs)).toEqual([100, 400]);
    expect(store.canUndo).toBe(false);
    store.shiftCues(["a"], 0);
    expect(store.canUndo).toBe(false);
  });

  it("sets selected cue edges from the playhead with one undo entry", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "a", comment: false },
      { id: "b", sourceIndex: 1, startMs: 3000, endMs: 4000, text: "b", comment: false },
    ];
    store.setCurrent(1500);
    store.setCuesEdgeFromPlayhead(["a", "b"], "start");
    expect(store.cues.map((cue) => cue.startMs)).toEqual([1500, 1500]);
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues.map((cue) => cue.startMs)).toEqual([1000, 3000]);
    expect(store.canUndo).toBe(false);
  });

  it("applies clean edits in one undo entry", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 0, endMs: 1000, text: "Hello", comment: false },
      { id: "b", sourceIndex: 1, startMs: 1000, endMs: 2000, text: "World", comment: false },
    ];
    store.select("b");
    store.applyCleanEdits([
      { id: "a", text: "Hi" },
      { id: "b", text: null },
    ]);
    expect(store.cues).toHaveLength(1);
    expect(store.cues[0]).toMatchObject({ id: "a", text: "Hi" });
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues.map((cue) => cue.text)).toEqual(["Hello", "World"]);
    expect(store.selectedId).toBe("b");
    expect(store.canUndo).toBe(false);
  });

  it("retimes and offsets in one undo entry", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "a", comment: false },
    ];
    store.retimeAndOffset(25, 23.976, 500);
    expect(store.cues[0]).toMatchObject({ startMs: 1543, endMs: 2585 });
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues[0]).toMatchObject({ startMs: 1000, endMs: 2000 });
    expect(store.canUndo).toBe(false);
    store.retimeAndOffset(null, null, 0);
    expect(store.canUndo).toBe(false);
  });

  it("merges a cue with the next one as one undo entry", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "A", comment: false },
      { id: "b", sourceIndex: 1, startMs: 3000, endMs: 4500, text: "B", comment: false },
    ];
    store.mergeWithNext("a");
    expect(store.cues).toHaveLength(1);
    expect(store.cues[0]).toMatchObject({
      id: "a",
      startMs: 1000,
      endMs: 4500,
      text: "A\\NB",
    });
    expect(store.canUndo).toBe(true);
    store.undo();
    expect(store.cues).toHaveLength(2);
    expect(store.cues[0]).toMatchObject({ id: "a", endMs: 2000, text: "A" });
    expect(store.cues[1]).toMatchObject({ id: "b", startMs: 3000, endMs: 4500, text: "B" });
    expect(store.canUndo).toBe(false);
    store.mergeWithNext("b");
    expect(store.canUndo).toBe(false);
  });

  it("does not add history when editCue changes nothing", () => {
    const store = useEditorStore();
    store.cues = [
      { id: "a", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "Hello", comment: false },
    ];
    store.editCue("a", { text: "Hello" });
    store.editCue("a", { startMs: 1000, endMs: 2000 });
    expect(store.canUndo).toBe(false);
    store.editCue("a", { text: "Changed" });
    expect(store.canUndo).toBe(true);
  });
});
