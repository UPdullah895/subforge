import { describe, expect, it } from "vitest";
import {
  SHORTCUTS,
  bindingFromEvent,
  findConflicts,
  matchesBinding,
  resolveBindings,
} from "./shortcuts";

function keyEvent(key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent("keydown", { key, ...init });
}

describe("shortcuts", () => {
  it("builds a canonical binding from a keyboard event", () => {
    expect(bindingFromEvent(keyEvent("s", { ctrlKey: true }))).toBe("Ctrl+S");
    expect(bindingFromEvent(keyEvent("z", { ctrlKey: true, shiftKey: true }))).toBe(
      "Ctrl+Shift+Z"
    );
    expect(bindingFromEvent(keyEvent("ArrowLeft", { altKey: true }))).toBe("Alt+ArrowLeft");
    expect(bindingFromEvent(keyEvent("Delete", { shiftKey: true }))).toBe("Shift+Delete");
    expect(bindingFromEvent(keyEvent(" "))).toBe("Space");
    expect(bindingFromEvent(keyEvent("0", { ctrlKey: true }))).toBe("Ctrl+0");
  });

  it("treats Cmd as Ctrl and ignores bare modifier keys", () => {
    expect(bindingFromEvent(keyEvent("k", { metaKey: true }))).toBe("Ctrl+K");
    expect(bindingFromEvent(keyEvent("Shift", { shiftKey: true }))).toBeNull();
    expect(bindingFromEvent(keyEvent("Control", { ctrlKey: true }))).toBeNull();
    expect(bindingFromEvent(keyEvent("Alt", { altKey: true }))).toBeNull();
    expect(bindingFromEvent(keyEvent("Meta", { metaKey: true }))).toBeNull();
  });

  it("matches bindings with Ctrl/Alt/Shift order and case-insensitive letters", () => {
    expect(matchesBinding(keyEvent("s", { ctrlKey: true }), "Ctrl+S")).toBe(true);
    expect(matchesBinding(keyEvent("s", { metaKey: true }), "Ctrl+S")).toBe(true);
    expect(matchesBinding(keyEvent("s", { ctrlKey: true, shiftKey: true }), "Ctrl+S")).toBe(
      false
    );
    expect(matchesBinding(keyEvent("ArrowRight", { altKey: true }), "Alt+ArrowRight")).toBe(
      true
    );
    expect(matchesBinding(keyEvent("Shift", { shiftKey: true }), "Shift")).toBe(false);
  });

  it("resolves defaults and drops overrides equal to the default", () => {
    const defaults = resolveBindings({});
    expect(defaults.get("editor.save")).toBe("Ctrl+S");
    expect(defaults.get("video.playPause")).toBe("Space");
    expect(defaults.size).toBe(SHORTCUTS.length);

    const overridden = resolveBindings({
      "editor.save": "Ctrl+U",
      "editor.undo": "Ctrl+Z",
      "unknown.id": "Ctrl+Q",
    });
    expect(overridden.get("editor.save")).toBe("Ctrl+U");
    expect(overridden.get("editor.undo")).toBe("Ctrl+Z");
    expect(overridden.has("unknown.id")).toBe(false);
  });

  it("finds every pair of ids sharing a binding", () => {
    const bindings = resolveBindings({ "editor.redoAlt": "Ctrl+Shift+Z" });
    expect(findConflicts(bindings)).toEqual([["editor.redo", "editor.redoAlt"]]);

    const triple = new Map([
      ["a", "Ctrl+Q"],
      ["b", "Ctrl+Q"],
      ["c", "Ctrl+Q"],
      ["d", "Ctrl+W"],
    ]);
    expect(findConflicts(triple)).toEqual([
      ["a", "b"],
      ["a", "c"],
      ["b", "c"],
    ]);
    expect(findConflicts(new Map([["a", "Ctrl+Q"]]))).toEqual([]);
  });

  it("seeds exactly the editor bindings with unique ids", () => {
    expect(new Set(SHORTCUTS.map((entry) => entry.id)).size).toBe(SHORTCUTS.length);
    expect(findConflicts(resolveBindings({}))).toEqual([]);
    expect(SHORTCUTS.find((entry) => entry.id === "timeline.splitAtPlayhead")?.defaultBinding).toBe(
      "Ctrl+K"
    );
  });

  it("includes the task 6 actions with their defaults and groups", () => {
    const expected: Array<[string, string, string]> = [
      ["editor.addCue", "editor", "Ctrl+Enter"],
      ["editor.nudgeBack", "editor", "Alt+Shift+ArrowLeft"],
      ["editor.nudgeForward", "editor", "Alt+Shift+ArrowRight"],
      ["editor.setStartAtPlayhead", "editor", "["],
      ["editor.setEndAtPlayhead", "editor", "]"],
      ["editor.mergeWithNext", "editor", "Ctrl+M"],
      ["editor.prevCue", "editor", "PageUp"],
      ["editor.nextCue", "editor", "PageDown"],
      ["timeline.zoomIn", "timeline", "Ctrl+="],
      ["timeline.zoomOut", "timeline", "Ctrl+-"],
      ["general.openSettings", "general", "Ctrl+,"],
    ];
    for (const [id, group, binding] of expected) {
      const definition = SHORTCUTS.find((entry) => entry.id === id);
      expect(definition?.group).toBe(group);
      expect(definition?.defaultBinding).toBe(binding);
    }
    expect(SHORTCUTS.filter((entry) => entry.id === "editor.delete")).toHaveLength(1);
    expect(SHORTCUTS.some((entry) => entry.id === "editor.findReplace")).toBe(false);
  });

  it("builds bindings for punctuation and paging keys", () => {
    expect(bindingFromEvent(keyEvent("[", { altKey: true }))).toBe("Alt+[");
    expect(bindingFromEvent(keyEvent("PageDown"))).toBe("PageDown");
    expect(bindingFromEvent(keyEvent("=", { ctrlKey: true }))).toBe("Ctrl+=");
    expect(matchesBinding(keyEvent(",", { ctrlKey: true }), "Ctrl+,")).toBe(true);
  });

  it("flags a new action that reuses an existing binding", () => {
    const bindings = resolveBindings({ "editor.save": "Ctrl+Z" });
    expect(findConflicts(bindings)).toEqual([["editor.save", "editor.undo"]]);
  });
});
