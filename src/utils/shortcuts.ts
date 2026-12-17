export type ShortcutGroup = "general" | "editor" | "timeline" | "video";

export interface ShortcutDef {
  id: string;
  group: ShortcutGroup;
  labelKey: string;
  defaultBinding: string;
}

export const SHORTCUTS: ShortcutDef[] = [
  { id: "editor.save", group: "editor", labelKey: "editor.save", defaultBinding: "Ctrl+S" },
  { id: "editor.undo", group: "editor", labelKey: "editor.undo", defaultBinding: "Ctrl+Z" },
  { id: "editor.redo", group: "editor", labelKey: "editor.redo", defaultBinding: "Ctrl+Shift+Z" },
  { id: "editor.redoAlt", group: "editor", labelKey: "editor.redo", defaultBinding: "Ctrl+Y" },
  { id: "editor.delete", group: "editor", labelKey: "editor.deleteSelected", defaultBinding: "Delete" },
  { id: "editor.rippleDelete", group: "editor", labelKey: "editor.rippleDelete", defaultBinding: "Shift+Delete" },
  { id: "editor.addCue", group: "editor", labelKey: "editor.addCue", defaultBinding: "Ctrl+Enter" },
  { id: "editor.nudgeBack", group: "editor", labelKey: "editor.nudgeBack", defaultBinding: "Alt+Shift+ArrowLeft" },
  { id: "editor.nudgeForward", group: "editor", labelKey: "editor.nudgeForward", defaultBinding: "Alt+Shift+ArrowRight" },
  { id: "editor.setStartAtPlayhead", group: "editor", labelKey: "editor.setStartAtPlayhead", defaultBinding: "[" },
  { id: "editor.setEndAtPlayhead", group: "editor", labelKey: "editor.setEndAtPlayhead", defaultBinding: "]" },
  { id: "editor.mergeWithNext", group: "editor", labelKey: "editor.mergeWithNext", defaultBinding: "Ctrl+M" },
  { id: "editor.prevCue", group: "editor", labelKey: "editor.prevCue", defaultBinding: "PageUp" },
  { id: "editor.nextCue", group: "editor", labelKey: "editor.nextCue", defaultBinding: "PageDown" },
  { id: "timeline.select", group: "timeline", labelKey: "editor.toolSelect", defaultBinding: "V" },
  { id: "timeline.razor", group: "timeline", labelKey: "editor.toolRazor", defaultBinding: "C" },
  { id: "timeline.snapping", group: "timeline", labelKey: "editor.snapping", defaultBinding: "N" },
  { id: "timeline.splitAtPlayhead", group: "timeline", labelKey: "editor.splitAtPlayhead", defaultBinding: "Ctrl+K" },
  { id: "timeline.addMarker", group: "timeline", labelKey: "editor.addMarker", defaultBinding: "M" },
  { id: "timeline.prevMarker", group: "timeline", labelKey: "editor.prevMarker", defaultBinding: "Alt+ArrowLeft" },
  { id: "timeline.nextMarker", group: "timeline", labelKey: "editor.nextMarker", defaultBinding: "Alt+ArrowRight" },
  { id: "timeline.zoomFit", group: "timeline", labelKey: "editor.fit", defaultBinding: "Ctrl+0" },
  { id: "timeline.zoomIn", group: "timeline", labelKey: "editor.zoomIn", defaultBinding: "Ctrl+=" },
  { id: "timeline.zoomOut", group: "timeline", labelKey: "editor.zoomOut", defaultBinding: "Ctrl+-" },
  { id: "video.playPause", group: "video", labelKey: "video.playPause", defaultBinding: "Space" },
  { id: "video.shuttleBack", group: "video", labelKey: "video.shuttleBack", defaultBinding: "J" },
  { id: "video.shuttleStop", group: "video", labelKey: "video.shuttleStop", defaultBinding: "K" },
  { id: "video.shuttleForward", group: "video", labelKey: "video.shuttleForward", defaultBinding: "L" },
  { id: "video.seekBack", group: "video", labelKey: "video.seekBack", defaultBinding: "ArrowLeft" },
  { id: "video.seekForward", group: "video", labelKey: "video.seekForward", defaultBinding: "ArrowRight" },
  { id: "video.seekBackFar", group: "video", labelKey: "video.seekBackFar", defaultBinding: "Shift+ArrowLeft" },
  { id: "video.seekForwardFar", group: "video", labelKey: "video.seekForwardFar", defaultBinding: "Shift+ArrowRight" },
  { id: "video.volumeUp", group: "video", labelKey: "video.volumeUp", defaultBinding: "ArrowUp" },
  { id: "video.volumeDown", group: "video", labelKey: "video.volumeDown", defaultBinding: "ArrowDown" },
  { id: "video.toggleOverlay", group: "video", labelKey: "video.toggleOverlay", defaultBinding: "T" },
  { id: "general.openSettings", group: "general", labelKey: "editor.openSettings", defaultBinding: "Ctrl+," },
];

const BARE_MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta"]);

function normalizeKey(key: string): string {
  if (key === " " || key.toLowerCase() === "space" || key === "Spacebar") return "Space";
  if (/^[a-z0-9]$/i.test(key)) return key.toUpperCase();
  return key;
}

function canonicalBinding(binding: string): string {
  const parts = binding
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  let ctrl = false;
  let alt = false;
  let shift = false;
  let key = "";
  for (const part of parts) {
    const lower = part.toLowerCase();
    if (lower === "ctrl" || lower === "control" || lower === "meta" || lower === "cmd" || lower === "command") {
      ctrl = true;
    } else if (lower === "alt" || lower === "option") {
      alt = true;
    } else if (lower === "shift") {
      shift = true;
    } else {
      key = normalizeKey(part);
    }
  }
  const tokens: string[] = [];
  if (ctrl) tokens.push("Ctrl");
  if (alt) tokens.push("Alt");
  if (shift) tokens.push("Shift");
  if (key) tokens.push(key);
  return tokens.join("+");
}

export function bindingFromEvent(event: KeyboardEvent): string | null {
  const key = event.key;
  if (!key || BARE_MODIFIERS.has(key)) return null;
  const tokens: string[] = [];
  if (event.ctrlKey || event.metaKey) tokens.push("Ctrl");
  if (event.altKey) tokens.push("Alt");
  if (event.shiftKey) tokens.push("Shift");
  tokens.push(normalizeKey(key));
  return tokens.join("+");
}

export function matchesBinding(event: KeyboardEvent, binding: string): boolean {
  const fromEvent = bindingFromEvent(event);
  if (!fromEvent) return false;
  return canonicalBinding(fromEvent) === canonicalBinding(binding);
}

export function resolveBindings(overrides: Record<string, string>): Map<string, string> {
  const resolved = new Map<string, string>();
  for (const def of SHORTCUTS) resolved.set(def.id, def.defaultBinding);
  for (const [id, value] of Object.entries(overrides)) {
    const def = SHORTCUTS.find((entry) => entry.id === id);
    if (!def || !value) continue;
    if (canonicalBinding(value) === canonicalBinding(def.defaultBinding)) continue;
    resolved.set(id, value);
  }
  return resolved;
}

export function findConflicts(bindings: Map<string, string>): Array<[string, string]> {
  const groups = new Map<string, string[]>();
  for (const [id, binding] of bindings) {
    if (!binding) continue;
    const key = canonicalBinding(binding);
    const ids = groups.get(key) ?? [];
    ids.push(id);
    groups.set(key, ids);
  }
  const conflicts: Array<[string, string]> = [];
  for (const ids of groups.values()) {
    for (let first = 0; first < ids.length; first += 1) {
      for (let second = first + 1; second < ids.length; second += 1) {
        conflicts.push([ids[first], ids[second]]);
      }
    }
  }
  return conflicts;
}
