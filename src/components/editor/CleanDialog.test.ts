import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../../i18n";
import CleanDialog from "./CleanDialog.vue";

function hit(index: number, overrides: Record<string, unknown> = {}) {
  return {
    index,
    startMs: 61_500,
    endMs: 63_000,
    text: "Subtitles by someone",
    rule: "credit",
    selected: true,
    replacement: "Subtitles by someone",
    ...overrides,
  };
}

function mountDialog(overrides: Record<string, unknown> = {}) {
  return mount(CleanDialog, {
    props: {
      hits: [hit(0), hit(1, { selected: false, text: "Visit site", replacement: "Visit site" })],
      busy: false,
      ...overrides,
    },
    global: { plugins: [i18n] },
  });
}

const button = (w: ReturnType<typeof mountDialog>, text: string) =>
  w.findAll("button").find((b) => b.text().trim() === text)!;

describe("CleanDialog", () => {
  it("renders the hits, progress and time labels", () => {
    const w = mountDialog();
    expect(w.text()).toContain("1 / 2");
    expect(w.text()).toContain("Subtitles by someone");
    expect(w.text()).toContain("00:01:01.500");
  });

  it("emits select-all, hit edits, close and apply", async () => {
    const w = mountDialog();
    await button(w, "Select all").trigger("click");
    await button(w, "Clear selection").trigger("click");
    expect(w.emitted("select-all")).toEqual([[true], [false]]);

    await w.findAll('input[type="checkbox"]')[0].setValue(false);
    expect(w.emitted("toggle-hit")).toEqual([[0, false]]);

    await w.findAll("tbody input:not([type='checkbox'])")[0].setValue("Cleaned");
    expect(w.emitted("update-replacement")).toEqual([[0, "Cleaned"]]);

    await button(w, "Cancel").trigger("click");
    await button(w, "Apply").trigger("click");
    expect(w.emitted("close")).toHaveLength(1);
    expect(w.emitted("apply")).toHaveLength(1);
  });

  it("disables Apply while busy and shows the spinner instead of the empty state", () => {
    const w = mountDialog({ busy: true });
    expect(button(w, "Apply").attributes("disabled")).toBeDefined();
    expect(w.text()).not.toContain("No credit or advertisement cue matched.");
  });

  it("shows the empty state when there are no hits", () => {
    const w = mountDialog({ hits: [], busy: false });
    expect(w.text()).toContain("No credit or advertisement cue matched.");
    expect(button(w, "Apply").attributes("disabled")).toBeUndefined();
  });
});
