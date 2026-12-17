import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { i18n } from "../i18n";

vi.mock("../api/client", () => ({
  isTauri: () => true,
  apiInvoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../api/events", () => ({
  apiListen: vi.fn().mockResolvedValue(() => {}),
}));

import EditorView from "./EditorView.vue";
import { useEditorStore } from "../stores/editorStore";

describe("EditorView", () => {
  let canvasSpy: ReturnType<typeof vi.spyOn>;
  let loadSpy: ReturnType<typeof vi.spyOn>;
  let playSpy: ReturnType<typeof vi.spyOn>;
  let pauseSpy: ReturnType<typeof vi.spyOn>;
  let errorSpy: ReturnType<typeof vi.spyOn>;
  let warnSpy: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    setActivePinia(createPinia());
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      convertFileSrc: (path: string) => path,
    };
    canvasSpy = vi
      .spyOn(HTMLCanvasElement.prototype, "getContext")
      .mockReturnValue(null);
    loadSpy = vi
      .spyOn(HTMLMediaElement.prototype, "load")
      .mockImplementation(() => undefined);
    playSpy = vi
      .spyOn(HTMLMediaElement.prototype, "play")
      .mockResolvedValue(undefined);
    pauseSpy = vi
      .spyOn(HTMLMediaElement.prototype, "pause")
      .mockImplementation(() => undefined);
    errorSpy = vi.spyOn(console, "error").mockImplementation(() => undefined);
    warnSpy = vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    canvasSpy.mockRestore();
    loadSpy.mockRestore();
    playSpy.mockRestore();
    pauseSpy.mockRestore();
    errorSpy.mockRestore();
    warnSpy.mockRestore();
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("mounts the timeline without warnings and unmounts cleanly", async () => {
    const store = useEditorStore();
    store.videoPath = "/tmp/episode.mkv";
    store.durationMs = 10_000;
    store.cues = [
      { id: "cue-1", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "Hello", comment: false },
      { id: "cue-2", sourceIndex: 1, startMs: 4000, endMs: 5500, text: "World", comment: false },
    ];
    store.selectedId = "cue-1";

    const wrapper = mount(EditorView, {
      global: { plugins: [i18n] },
    });
    await flushPromises();
    await nextTick();

    expect(wrapper.find(".timeline-shell").exists()).toBe(true);
    expect(wrapper.findAll(".subtitle-clip").length).toBeGreaterThan(0);
    expect(errorSpy).not.toHaveBeenCalled();
    expect(warnSpy).not.toHaveBeenCalled();

    expect(() => wrapper.unmount()).not.toThrow();
    expect(errorSpy).not.toHaveBeenCalled();
    expect(warnSpy).not.toHaveBeenCalled();
  });

  it("dispatches editor shortcuts from the registry", async () => {
    const store = useEditorStore();
    store.videoPath = "/tmp/episode.mkv";
    store.durationMs = 10_000;
    store.cues = [
      { id: "cue-1", sourceIndex: 0, startMs: 1000, endMs: 2000, text: "Hello", comment: false },
      { id: "cue-2", sourceIndex: 1, startMs: 4000, endMs: 5500, text: "World", comment: false },
    ];
    store.selectedId = "cue-1";

    const wrapper = mount(EditorView, {
      global: { plugins: [i18n] },
    });
    await flushPromises();
    await nextTick();

    store.editCue("cue-1", { text: "Changed" });
    expect(store.cues[0].text).toBe("Changed");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "z", ctrlKey: true }));
    await nextTick();
    expect(store.cues[0].text).toBe("Hello");
    expect(store.canUndo).toBe(false);

    store.setCurrent(1500);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true }));
    await nextTick();
    expect(store.cues).toHaveLength(3);
    expect(store.canUndo).toBe(true);
    expect(errorSpy).not.toHaveBeenCalled();
    expect(warnSpy).not.toHaveBeenCalled();

    wrapper.unmount();
    expect(errorSpy).not.toHaveBeenCalled();
    expect(warnSpy).not.toHaveBeenCalled();
  });
});
