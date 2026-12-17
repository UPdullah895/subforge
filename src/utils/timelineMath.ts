export interface TimelineSpan {
  startMs: number;
  endMs: number;
}

/**
 * Running maximum of `endMs` over `sorted`. It is non-decreasing, so it can be
 * binary-searched: index `i` is the first cue that can possibly reach a point
 * when `prefix[i] >= thatPoint`.
 */
export function prefixMaxEnd(sorted: ReadonlyArray<TimelineSpan>): number[] {
  const prefix: number[] = new Array(sorted.length);
  let max = -Infinity;
  for (let index = 0; index < sorted.length; index += 1) {
    if (sorted[index].endMs > max) max = sorted[index].endMs;
    prefix[index] = max;
  }
  return prefix;
}

/**
 * Find the inclusive index range of cues that overlap [viewStartMs, viewEndMs].
 * `sorted` must be sorted by startMs ascending. Uses binary search so a large
 * document only touches the cues near the viewport.
 *
 * Pass `prefix` (from `prefixMaxEnd`) to make the left edge exact when cues
 * overlap: without it a long cue that reaches the viewport past a shorter cue
 * in between would be missed.
 */
export function visibleRange(
  sorted: ReadonlyArray<TimelineSpan>,
  viewStartMs: number,
  viewEndMs: number,
  prefix?: ReadonlyArray<number>
): [number, number] {
  const count = sorted.length;
  if (!count) return [0, -1];

  let first: number;
  if (prefix && prefix.length === count) {
    // First index whose running maximum end reaches the viewport start.
    let low = 0;
    let high = count;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if (prefix[mid] < viewStartMs) low = mid + 1;
      else high = mid;
    }
    first = low;
  } else {
    // First cue whose start is at or after the viewport start.
    let low = 0;
    let high = count;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if (sorted[mid].startMs < viewStartMs) low = mid + 1;
      else high = mid;
    }

    // Walk back over cues that begin before the viewport but still reach it.
    first = Math.min(low, count - 1);
    while (first > 0 && sorted[first - 1].endMs >= viewStartMs) first -= 1;
  }

  // Binary search for the last cue that starts at or before the viewport end.
  let low = 0;
  let high = count;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (sorted[mid].startMs <= viewEndMs) low = mid + 1;
    else high = mid;
  }
  let last = low - 1;

  // Skip cues that end before the viewport start (clamped to the first
  // overlapping cue on the right so partially visible clips are included).
  while (first <= last && sorted[first].endMs < viewStartMs) first += 1;
  if (first > last) {
    // No overlap: keep the insertion point so callers render nothing.
    return [first, first - 1];
  }
  while (last > first && sorted[last].startMs > viewEndMs) last -= 1;

  return [first, last];
}

export interface SnapResult {
  ms: number;
  snapped: boolean;
}

/** Snap targetMs to the nearest candidate within thresholdMs. */
export function resolveSnap(
  targetMs: number,
  candidates: ReadonlyArray<number>,
  thresholdMs: number
): SnapResult {
  let best: number | null = null;
  let bestDistance = Infinity;
  for (const candidate of candidates) {
    if (!Number.isFinite(candidate)) continue;
    const distance = Math.abs(candidate - targetMs);
    if (distance <= thresholdMs && distance < bestDistance) {
      best = candidate;
      bestDistance = distance;
    }
  }
  if (best === null) return { ms: targetMs, snapped: false };
  return { ms: best, snapped: true };
}

/**
 * Split subtitle text at the whitespace boundary nearest to `ratio` of its
 * length. Every character is preserved in order; text with no whitespace
 * stays whole in the first half.
 */
export function splitText(text: string, ratio: number): [string, string] {
  const target = Math.max(0, Math.min(1, ratio)) * text.length;
  let bestIndex = -1;
  let bestDistance = Infinity;
  for (let index = 0; index < text.length; index += 1) {
    if (!/\s/.test(text[index])) continue;
    const distance = Math.abs(index - target);
    if (distance < bestDistance) {
      bestDistance = distance;
      bestIndex = index;
    }
  }
  if (bestIndex < 0) return [text, ""];
  return [text.slice(0, bestIndex), text.slice(bestIndex)];
}
