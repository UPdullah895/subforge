import { describe, expect, it, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { i18n } from "../i18n";

vi.mock("../api/client", () => ({ apiInvoke: vi.fn(), isTauri: () => false }));
vi.mock("../utils/dialog", () => ({ open: vi.fn() }));

import { apiInvoke } from "../api/client";
import SettingsView from "./SettingsView.vue";
import { useAppStore } from "../stores/appStore";

function setup(config: Record<string, unknown> = {}) {
  setActivePinia(createPinia());
  vi.mocked(apiInvoke).mockImplementation(async (cmd: string) => {
    if (cmd === "load_config") return { theme: "dark", language: "en", ...config };
    if (cmd === "get_tool_status") return [];
    return undefined;
  });
  return mount(SettingsView, {
    global: {
      plugins: [i18n],
      stubs: { DependenciesPanel: true, SetupInstructions: true },
    },
  });
}

async function openShortcuts(w: ReturnType<typeof setup>) {
  const nav = w.findAll("nav button").find((button) => button.text().trim() === "Shortcuts");
  expect(nav).toBeTruthy();
  await nav!.trigger("click");
  await nextTick();
}

async function record(
  w: ReturnType<typeof setup>,
  id: string,
  init: KeyboardEventInit
) {
  await w.get(`[data-testid="shortcut-${id}"]`).trigger("click");
  await nextTick();
  window.dispatchEvent(new KeyboardEvent("keydown", init));
  await flushPromises();
}

describe("SettingsView shortcuts", () => {
  beforeEach(() => vi.clearAllMocks());

  it("lists every shortcut grouped by area with its current binding", async () => {
    const w = setup({ shortcuts: { "editor.save": "Ctrl+U" } });
    await flushPromises();
    await openShortcuts(w);

    expect(w.get('[data-testid="shortcuts-group-general"]').text()).toContain("Open settings");
    expect(w.get('[data-testid="shortcuts-group-editor"]').text()).toContain("Save");
    expect(w.get('[data-testid="shortcuts-group-timeline"]').text()).toContain("Split at playhead");
    expect(w.get('[data-testid="shortcuts-group-video"]').text()).toContain("Play / Pause");
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Ctrl+U");
    expect(w.get('[data-testid="shortcut-editor.addCue"]').text()).toBe("Ctrl+Enter");
    expect(w.get('[data-testid="shortcut-timeline.zoomIn"]').text()).toBe("Ctrl+=");
    expect(w.get('[data-testid="shortcut-general.openSettings"]').text()).toBe("Ctrl+,");
  });

  it("records a new binding and saves it through the config", async () => {
    const w = setup();
    await flushPromises();
    await openShortcuts(w);
    const store = useAppStore();
    vi.mocked(apiInvoke).mockClear();

    await w.get('[data-testid="shortcut-editor.save"]').trigger("click");
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Press keys…");
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "j", ctrlKey: true, shiftKey: true })
    );
    await flushPromises();

    expect(store.config?.shortcuts?.["editor.save"]).toBe("Ctrl+Shift+J");
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Ctrl+Shift+J");
    expect(apiInvoke).toHaveBeenCalledWith(
      "save_config",
      expect.objectContaining({
        config: expect.objectContaining({
          shortcuts: { "editor.save": "Ctrl+Shift+J" },
        }),
      })
    );
  });

  it("ignores bare modifiers while recording and cancels on Escape", async () => {
    const w = setup();
    await flushPromises();
    await openShortcuts(w);
    const store = useAppStore();

    await w.get('[data-testid="shortcut-editor.save"]').trigger("click");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", shiftKey: true }));
    await nextTick();
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Press keys…");

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await flushPromises();
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Ctrl+S");
    expect(store.config?.shortcuts?.["editor.save"]).toBeUndefined();
  });

  it("saves a conflicting binding and names the other action inline", async () => {
    const w = setup();
    await flushPromises();
    await openShortcuts(w);
    const store = useAppStore();

    await record(w, "editor.save", { key: "z", ctrlKey: true });

    expect(store.config?.shortcuts?.["editor.save"]).toBe("Ctrl+Z");
    const editorGroup = w.get('[data-testid="shortcuts-group-editor"]');
    expect(editorGroup.text()).toContain("Already used by Undo");
    expect(editorGroup.findAll('[data-testid="shortcut-conflict"]').length).toBeGreaterThan(0);
  });

  it("resets one shortcut and resets all shortcuts", async () => {
    const w = setup({
      shortcuts: { "editor.save": "Ctrl+U", "editor.addCue": "Alt+A" },
    });
    await flushPromises();
    await openShortcuts(w);
    const store = useAppStore();

    await w.get('[data-testid="shortcut-reset-editor.save"]').trigger("click");
    await flushPromises();
    expect(store.config?.shortcuts?.["editor.save"]).toBeUndefined();
    expect(store.config?.shortcuts?.["editor.addCue"]).toBe("Alt+A");
    expect(w.get('[data-testid="shortcut-editor.save"]').text()).toBe("Ctrl+S");

    await w.get('[data-testid="shortcuts-reset-all"]').trigger("click");
    await flushPromises();
    expect(store.config?.shortcuts).toEqual({});
    expect(w.get('[data-testid="shortcut-editor.addCue"]').text()).toBe("Ctrl+Enter");
    expect(apiInvoke).toHaveBeenCalledWith(
      "save_config",
      expect.objectContaining({
        config: expect.objectContaining({ shortcuts: {} }),
      })
    );
  });
});
