import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../../i18n";
import EditorToolbar from "./EditorToolbar.vue";

function mountToolbar(overrides: Record<string, unknown> = {}) {
  return mount(EditorToolbar, {
    props: {
      canSave: false,
      canUndo: false,
      canRedo: false,
      canAddCue: false,
      hasSelection: false,
      canMerge: false,
      openMenu: null,
      panels: { video: true, waveform: true, sync: true, chapters: true, markers: true },
      layoutMode: "timeline",
      ...overrides,
    },
    global: { plugins: [i18n] },
  });
}

const byText = (w: ReturnType<typeof mountToolbar>, text: string) =>
  w.findAll("button").find((b) => b.text().trim() === text)!;

describe("EditorToolbar", () => {
  it("disables the editing actions when there is nothing to act on", () => {
    const w = mountToolbar();
    expect(w.get('[data-testid="tool-editor.save"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.undo"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.redo"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.addCue"]').attributes("disabled")).toBeDefined();
    const deleteButton = w.get('[data-testid="tool-editor.delete"]');
    expect(deleteButton.attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.setStartAtPlayhead"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.setEndAtPlayhead"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.mergeVideo"]').attributes("disabled")).toBeDefined();
  });

  it("enables the actions and emits their events when state allows them", async () => {
    const w = mountToolbar({
      canSave: true,
      canUndo: true,
      canRedo: true,
      canAddCue: true,
      hasSelection: true,
      canMerge: true,
    });
    expect(w.get('[data-testid="tool-editor.save"]').attributes("disabled")).toBeUndefined();
    await w.get('[data-testid="tool-editor.openVideo"]').trigger("click");
    await w.get('[data-testid="tool-editor.openSubtitle"]').trigger("click");
    await w.get('[data-testid="tool-editor.save"]').trigger("click");
    await w.get('[data-testid="tool-editor.undo"]').trigger("click");
    await w.get('[data-testid="tool-editor.redo"]').trigger("click");
    await w.get('[data-testid="tool-editor.addCue"]').trigger("click");
    const deleteButton = w.get('[data-testid="tool-editor.delete"]');
    await deleteButton.trigger("click");
    await w.get('[data-testid="tool-editor.setStartAtPlayhead"]').trigger("click");
    await w.get('[data-testid="tool-editor.setEndAtPlayhead"]').trigger("click");
    await w.get('[data-testid="tool-editor.mergeVideo"]').trigger("click");

    expect(w.emitted("open-video")).toHaveLength(1);
    expect(w.emitted("open-subtitle")).toHaveLength(1);
    expect(w.emitted("save")).toHaveLength(1);
    expect(w.emitted("undo")).toHaveLength(1);
    expect(w.emitted("redo")).toHaveLength(1);
    expect(w.emitted("add-cue")).toHaveLength(1);
    expect(w.emitted("delete-selected")).toHaveLength(1);
    expect(w.emitted("set-from-playhead")).toEqual([["start"], ["end"]]);
    expect(w.emitted("mux")).toHaveLength(1);
  });

  it("opens the menus and emits the menu actions", async () => {
    const w = mountToolbar({ openMenu: "subtitles" });
    await byText(w, "Subtitles").trigger("click");
    expect(w.emitted("open-panel")).toEqual([["subtitles"]]);
    await w.findAll("button").find((b) => b.text().includes("Auto Sync"))!.trigger("click");
    await w.findAll("button").find((b) => b.text().includes("Clean credits & ads"))!.trigger("click");
    await w.findAll("button").find((b) => b.text().includes("Glossary"))!.trigger("click");
    await w.findAll("button").find((b) => b.text().includes("Translate"))!.trigger("click");
    expect(w.emitted("open-sync")).toHaveLength(1);
    expect(w.emitted("open-clean")).toHaveLength(1);
    expect(w.emitted("open-glossary")).toHaveLength(1);
    expect(w.emitted("open-translate")).toHaveLength(1);
  });

  it("emits panel, layout and close events from the view menu", async () => {
    const w = mountToolbar({ openMenu: "view", layoutMode: "timeline" });
    const firstCheckbox = w.findAll('input[type="checkbox"]')[0];
    await firstCheckbox.setValue(false);
    expect(w.emitted("update:panel")).toEqual([["video", false]]);
    await byText(w, "Classic").trigger("click");
    expect(w.emitted("update:layout-mode")).toEqual([["classic"]]);
    await w.get(".fixed.inset-0.z-30").trigger("click");
    expect(w.emitted("close-menu")).toHaveLength(1);
  });

  it("emits open-transcribe from the audio menu", async () => {
    const w = mountToolbar({ openMenu: "audio" });
    await w.findAll("button").find((b) => b.text().includes("Speech to Text"))!.trigger("click");
    expect(w.emitted("open-transcribe")).toHaveLength(1);
  });

  it("emits the timeline tool actions and reflects active state", async () => {
    const w = mountToolbar({
      tool: "razor",
      snapping: false,
      canSplit: true,
      canRippleDelete: true,
      canAddCue: true,
    });
    expect(w.get('[data-testid="tool-timeline.razor"]').attributes("aria-pressed")).toBe("true");
    expect(w.get('[data-testid="tool-timeline.select"]').attributes("aria-pressed")).toBe("false");
    expect(w.get('[data-testid="tool-timeline.snapping"]').attributes("aria-pressed")).toBe("false");
    await w.get('[data-testid="tool-timeline.select"]').trigger("click");
    await w.get('[data-testid="tool-timeline.razor"]').trigger("click");
    await w.get('[data-testid="tool-timeline.snapping"]').trigger("click");
    await w.get('[data-testid="tool-timeline.splitAtPlayhead"]').trigger("click");
    await w.get('[data-testid="tool-editor.rippleDelete"]').trigger("click");
    await w.get('[data-testid="tool-timeline.addMarker"]').trigger("click");
    expect(w.emitted("update:tool")).toEqual([["select"], ["razor"]]);
    expect(w.emitted("toggle-snapping")).toHaveLength(1);
    expect(w.emitted("split-at-playhead")).toHaveLength(1);
    expect(w.emitted("ripple-delete")).toHaveLength(1);
    expect(w.emitted("add-marker")).toHaveLength(1);
  });

  it("disables the timeline editing actions when there is nothing to act on", () => {
    const w = mountToolbar();
    expect(w.get('[data-testid="tool-timeline.snapping"]').attributes("aria-pressed")).toBe("true");
    expect(w.get('[data-testid="tool-timeline.splitAtPlayhead"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-editor.rippleDelete"]').attributes("disabled")).toBeDefined();
    expect(w.get('[data-testid="tool-timeline.addMarker"]').attributes("disabled")).toBeDefined();
  });
});
