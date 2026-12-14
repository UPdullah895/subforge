import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../../i18n";
import SyncDialog from "./SyncDialog.vue";

function result(overrides: Record<string, unknown> = {}) {
  return {
    check: {
      verdict: "good",
      cue_count: 10,
      suggested_shift_ms: null,
      suggested_fix: null,
      issues: [],
      ...(overrides.check as Record<string, unknown> | undefined),
    },
    deep: (overrides.deep as unknown) ?? null,
    model: (overrides.model as unknown) ?? null,
  };
}

function mountDialog(overrides: Record<string, unknown> = {}) {
  return mount(SyncDialog, {
    props: {
      busy: false,
      error: null,
      result: null,
      ...overrides,
    },
    global: { plugins: [i18n] },
  });
}

const button = (w: ReturnType<typeof mountDialog>, text: string) =>
  w.findAll("button").find((b) => b.text().trim() === text)!;

describe("SyncDialog", () => {
  it("emits close and run and disables Apply when there is no fix", async () => {
    const w = mountDialog({ result: result() });
    expect(button(w, "Apply fix").attributes("disabled")).toBeDefined();
    await button(w, "Cancel").trigger("click");
    await button(w, "Analyze").trigger("click");
    expect(w.emitted("close")).toHaveLength(1);
    expect(w.emitted("run")).toHaveLength(1);
    expect(w.emitted("apply")).toBeUndefined();
  });

  it("enables Apply when the result suggests a shift or frame-rate fix", async () => {
    const w = mountDialog({
      result: result({
        check: { suggested_shift_ms: -2000, suggested_fix: { from: 25, to: 23.976 } },
      }),
    });
    expect(w.text()).toContain("-2000 ms");
    expect(w.text()).toContain("25 → 23.976");
    expect(button(w, "Apply fix").attributes("disabled")).toBeUndefined();
    await button(w, "Apply fix").trigger("click");
    expect(w.emitted("apply")).toHaveLength(1);
  });

  it("disables every action while busy and shows the running state", () => {
    const w = mountDialog({ busy: true });
    expect(button(w, "Cancel").attributes("disabled")).toBeDefined();
    expect(button(w, "Analyze").attributes("disabled")).toBeDefined();
    expect(button(w, "Apply fix").attributes("disabled")).toBeDefined();
    expect(w.text()).toContain("Analyzing audio and subtitles");
  });

  it("renders the error text", () => {
    const w = mountDialog({ error: "Open a video and a saved subtitle first." });
    expect(w.text()).toContain("Open a video and a saved subtitle first.");
  });
});
