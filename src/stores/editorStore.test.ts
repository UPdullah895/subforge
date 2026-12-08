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
});
