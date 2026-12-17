import { describe, expect, it } from "vitest";
import { prefixMaxEnd, resolveSnap, splitText, visibleRange } from "./timelineMath";

const cues = [
  { startMs: 0, endMs: 500 },
  { startMs: 1000, endMs: 1500 },
  { startMs: 2000, endMs: 2500 },
  { startMs: 3000, endMs: 3500 },
  { startMs: 4000, endMs: 4500 },
];

describe("timelineMath", () => {
  it("finds the visible cue range with a binary search", () => {
    expect(visibleRange(cues, 1200, 2200)).toEqual([1, 2]);
    expect(visibleRange(cues, 0, 500)).toEqual([0, 0]);
    expect(visibleRange(cues, 600, 900)).toEqual([1, 0]);
    expect(visibleRange(cues, 4500, 6000)).toEqual([4, 4]);
    expect(visibleRange([], 0, 1000)).toEqual([0, -1]);
  });

  it("includes a cue that starts before the viewport but overlaps it", () => {
    const spans = [
      { startMs: 0, endMs: 2000 },
      { startMs: 3000, endMs: 4000 },
    ];
    expect(visibleRange(spans, 1000, 3500)).toEqual([0, 1]);
  });

  it("finds a long cue that reaches the viewport past a shorter cue in between", () => {
    const spans = [
      { startMs: 0, endMs: 60_000 },
      { startMs: 5_000, endMs: 6_000 },
      { startMs: 31_000, endMs: 32_000 },
    ];
    const prefix = prefixMaxEnd(spans);
    expect(visibleRange(spans, 30_000, 35_000, prefix)).toEqual([0, 2]);
    // Without the running maximum the long cue is skipped.
    expect(visibleRange(spans, 30_000, 35_000)).toEqual([2, 2]);
  });

  it("snaps to the nearest candidate within the threshold", () => {
    expect(resolveSnap(1040, [1000, 1500], 50)).toEqual({ ms: 1000, snapped: true });
    expect(resolveSnap(1040, [1000, 1500], 20)).toEqual({ ms: 1040, snapped: false });
    expect(resolveSnap(1040, [], 50)).toEqual({ ms: 1040, snapped: false });
  });

  it("splits text at the nearest whitespace boundary preserving every character", () => {
    expect(splitText("Hello brave world", 0.3)).toEqual(["Hello", " brave world"]);
    expect(splitText("Hello brave world", 0.5)).toEqual(["Hello brave", " world"]);
    const [first, second] = splitText("Hello brave world", 0.4);
    expect(first + second).toBe("Hello brave world");
  });

  it("keeps text without whitespace in the first half", () => {
    expect(splitText("Hello", 0.5)).toEqual(["Hello", ""]);
    expect(splitText("", 0.5)).toEqual(["", ""]);
  });
});
